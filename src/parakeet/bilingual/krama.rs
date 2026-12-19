//! Hybrid Offline pure-Khmer fast path backed by a warm Krama ONNX INT8 worker.
//!
//! When `smart_cleanup.hybrid_offline` is enabled and local VoxLingua107 detects
//! no English spans in a Khmer clip, this worker transcribes the clip via
//! `krama_onnx.py` (Beam-5 ONNX INT8, ~120 ms on CPU, ~5.5% CER). Any clip with
//! English speech — or any failure/missing install — falls back transparently to
//! the local bilingual `Tha-ASR v2` GGUF session.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::{LazyLock, Mutex};

use crate::transcription::Heard;

const WORKER_SCRIPT: &str = r#"
import json, sys
from pathlib import Path

model_dir = Path(sys.argv[1])
sys.path.insert(0, str(model_dir))
import krama_onnx

model, tokens = krama_onnx.load_model(model_dir, load_decoder=True)
sys.stdout.write(json.dumps({"ready": True}) + "\n")
sys.stdout.flush()

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        req = json.loads(line)
        wav = req["wav"]
        text = krama_onnx.transcribe(model, tokens, wav, use_decoder=True, beam_size=5)
        sys.stdout.write(json.dumps({"text": text}, ensure_ascii=False) + "\n")
    except Exception as exc:
        sys.stdout.write(json.dumps({"error": str(exc)}) + "\n")
    sys.stdout.flush()
"#;

struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

static WORKER: LazyLock<Mutex<Option<Worker>>> = LazyLock::new(|| Mutex::new(None));

fn krama_model_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(models_dir) = crate::app_paths::models_dir() {
        candidates.push(models_dir.join("krama-onnx"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("krama-onnx"));
        candidates.push(dir.join("../Resources/krama-onnx"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("target/khmer/krama-onnx"));
    }
    candidates
        .into_iter()
        .find(|dir| dir.join("encoder.int8.onnx").is_file() && dir.join("krama_onnx.py").is_file())
}

fn find_python3() -> Option<PathBuf> {
    if let Some(py) = std::env::var_os("SOOR_PYTHON3") {
        let path = PathBuf::from(py);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join(".pyenv/shims/python3"));
    }
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/python3"),
        PathBuf::from("/usr/local/bin/python3"),
        PathBuf::from("/usr/bin/python3"),
    ]);
    candidates.into_iter().find(|p| p.is_file())
}

fn spawn_worker(model_dir: &Path) -> Option<Worker> {
    let python = find_python3()?;
    let mut child = crate::desktop::background_process::command(python)
        .args(["-u", "-c", WORKER_SCRIPT])
        .arg(model_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    let mut stdout = BufReader::new(child.stdout.take()?);
    let mut ready = String::new();
    if stdout.read_line(&mut ready).ok()? == 0 || !ready.contains("\"ready\"") {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    Some(Worker {
        child,
        stdin,
        stdout,
    })
}

struct TempWav(PathBuf);

impl Drop for TempWav {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn write_temp_wav(samples: &[f32]) -> Option<TempWav> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let path = std::env::temp_dir().join(format!("soor-krama-{}-{stamp}.wav", std::process::id()));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = std::io::Cursor::new(Vec::with_capacity(samples.len() * 2 + 64));
    {
        let mut writer = hound::WavWriter::new(&mut bytes, spec).ok()?;
        for &s in samples {
            let clamped = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
            writer.write_sample(clamped).ok()?;
        }
        writer.finalize().ok()?;
    }
    crate::durable::write_private(&path, &bytes.into_inner()).ok()?;
    Some(TempWav(path))
}

fn is_pure_khmer(samples: &[f32]) -> bool {
    if samples.len() < 1_600 {
        return false;
    }
    let spans = crate::transcription::bilingual_audio::spans(samples, true);
    !spans.is_empty() && spans.iter().all(|(_, english)| !english)
}

/// Attempts fast pure-Khmer transcription via Krama ONNX INT8 when Hybrid
/// Offline is enabled and no English span is detected. Returns `None` to fall
/// back cleanly to the bilingual `Tha-ASR v2` GGUF model.
pub(super) fn try_transcribe_pure_khmer(samples: &[f32], hint: Option<&str>) -> Option<Heard> {
    if hint != Some("km") || !crate::smart_cleanup::hybrid_offline_enabled() {
        return None;
    }
    if !is_pure_khmer(samples) {
        return None;
    }
    let model_dir = krama_model_dir()?;
    let wav = write_temp_wav(samples)?;

    let mut guard = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = spawn_worker(&model_dir);
    }
    let worker = guard.as_mut()?;
    let request = serde_json::json!({ "wav": wav.0 }).to_string();
    if writeln!(worker.stdin, "{request}").is_err() || worker.stdin.flush().is_err() {
        *guard = None;
        return None;
    }
    let mut line = String::new();
    if worker.stdout.read_line(&mut line).ok().unwrap_or(0) == 0 {
        *guard = None;
        return None;
    }
    let parsed: serde_json::Value = serde_json::from_str(&line).ok()?;
    let text = parsed.get("text")?.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    Some(Heard::new(text.to_owned(), Some("km".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_non_khmer_hints_and_short_clips() {
        assert!(try_transcribe_pure_khmer(&[0.0; 16_000], Some("en")).is_none());
        assert!(try_transcribe_pure_khmer(&[0.0; 16_000], None).is_none());
        assert!(!is_pure_khmer(&[0.0; 800]));
    }
}
