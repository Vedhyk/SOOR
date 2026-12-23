//! Live ONNX Runtime adapter for SOOR's streaming Khmer transducer engine.
//!
//! Reads the streaming encoder's custom metadata (`T`, `decode_chunk_len`) and
//! cached-state tensor shapes directly via `onnx_meta::read_onnx_info`, so no
//! layer counts or hidden dimensions are hardcoded. Gated behind
//! `feature = "onnx-benchmark"` so default builds stay unchanged.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use ort::session::Session;
use ort::value::{DynValue, Tensor};

use super::dsp::NUM_MEL;
use super::onnx_meta::{Dim, ValueInfo, read_onnx_info};
use super::transducer::{TransducerBackend, TransducerConfig};

pub(crate) struct StateSpec {
    name: String,
    is_i64: bool,
    dims: Vec<usize>,
}

pub(crate) struct OrtTransducerBackend {
    encoder: Mutex<Session>,
    decoder: Mutex<Session>,
    joiner: Mutex<Session>,
    state_specs: Vec<StateSpec>,
    encoder_output_names: Vec<String>,
    pub(crate) chunk_frames: usize,
    pub(crate) chunk_shift: usize,
    pub(crate) context_size: usize,
}

impl OrtTransducerBackend {
    /// Loads `encoder`, `decoder`, and `joiner` ONNX files from `model_dir`.
    /// When `int8` is true, loads `*.int8.onnx`; otherwise loads `*.onnx`.
    pub(crate) fn from_dir(model_dir: &Path, int8: bool, threads: usize) -> Result<Self, String> {
        let suffix = if int8 { ".int8.onnx" } else { ".onnx" };
        let enc_path = model_dir.join(format!("encoder{suffix}"));
        let dec_path = model_dir.join(format!("decoder{suffix}"));
        let joi_path = model_dir.join(format!("joiner{suffix}"));
        Self::from_files(&enc_path, &dec_path, &joi_path, threads)
    }

    pub(crate) fn from_files(
        encoder_path: &Path,
        decoder_path: &Path,
        joiner_path: &Path,
        threads: usize,
    ) -> Result<Self, String> {
        let enc_bytes = std::fs::read(encoder_path)
            .map_err(|e| format!("failed to read {}: {e}", encoder_path.display()))?;
        let dec_bytes = std::fs::read(decoder_path)
            .map_err(|e| format!("failed to read {}: {e}", decoder_path.display()))?;
        let enc_info = read_onnx_info(&enc_bytes)?;
        let dec_info = read_onnx_info(&dec_bytes)?;

        let chunk_frames = enc_info
            .metadata
            .get("T")
            .ok_or("encoder ONNX missing metadata key 'T'")?
            .parse::<usize>()
            .map_err(|_| "encoder ONNX metadata 'T' is not an integer")?;
        let chunk_shift = enc_info
            .metadata
            .get("decode_chunk_len")
            .ok_or("encoder ONNX missing metadata key 'decode_chunk_len'")?
            .parse::<usize>()
            .map_err(|_| "encoder ONNX metadata 'decode_chunk_len' is not an integer")?;
        let context_size = match dec_info.inputs.first().and_then(|i| i.shape.get(1)) {
            Some(Dim::Value(v)) if *v > 0 => *v as usize,
            _ => return Err("cannot determine decoder context_size from input shape".into()),
        };

        let state_specs = enc_info
            .inputs
            .iter()
            .filter(|i| i.name != "x")
            .map(spec_from_info)
            .collect();
        let encoder_output_names = enc_info.outputs.iter().map(|o| o.name.clone()).collect();

        let n_threads = threads.max(1);
        let encoder = build_session(encoder_path, n_threads)?;
        let decoder = build_session(decoder_path, n_threads)?;
        let joiner = build_session(joiner_path, n_threads)?;

        Ok(Self {
            encoder: Mutex::new(encoder),
            decoder: Mutex::new(decoder),
            joiner: Mutex::new(joiner),
            state_specs,
            encoder_output_names,
            chunk_frames,
            chunk_shift,
            context_size,
        })
    }

    pub(crate) fn default_config(&self) -> TransducerConfig {
        TransducerConfig {
            chunk_frames: self.chunk_frames,
            chunk_shift: self.chunk_shift,
            context_size: self.context_size,
            ..TransducerConfig::default()
        }
    }
}

fn spec_from_info(info: &ValueInfo) -> StateSpec {
    let dims = info
        .shape
        .iter()
        .map(|d| match d {
            Dim::Value(v) if *v > 0 => *v as usize,
            _ => 1,
        })
        .collect();
    StateSpec {
        name: info.name.clone(),
        is_i64: info.elem_type.contains("int64"),
        dims,
    }
}

fn build_session(path: &Path, threads: usize) -> Result<Session, String> {
    Session::builder()
        .map_err(|e| format!("ort builder failed: {e}"))?
        .with_intra_threads(threads)
        .map_err(|e| format!("ort intra_threads failed: {e}"))?
        .commit_from_file(path)
        .map_err(|e| format!("ort failed to load {}: {e}", path.display()))
}

impl TransducerBackend for OrtTransducerBackend {
    type State = HashMap<String, DynValue>;

    fn initial_state(&self) -> Self::State {
        let mut states = HashMap::with_capacity(self.state_specs.len());
        for spec in &self.state_specs {
            let total: usize = spec.dims.iter().product();
            let val: DynValue = if spec.is_i64 {
                Tensor::from_array((spec.dims.clone(), vec![0_i64; total]))
                    .expect("valid i64 state tensor")
                    .into_dyn()
            } else {
                Tensor::from_array((spec.dims.clone(), vec![0.0_f32; total]))
                    .expect("valid f32 state tensor")
                    .into_dyn()
            };
            states.insert(spec.name.clone(), val);
        }
        states
    }

    fn run_encoder(
        &self,
        state: &mut Self::State,
        features: &[f32],
        chunk_frames: usize,
    ) -> Result<(usize, usize, Vec<f32>), String> {
        let x = Tensor::from_array(([1usize, chunk_frames, NUM_MEL], features.to_vec()))
            .map_err(|e| format!("encoder input tensor failed: {e}"))?
            .into_dyn();

        let mut inputs: Vec<(String, DynValue)> = Vec::with_capacity(state.len() + 1);
        inputs.push(("x".to_owned(), x));
        for (name, val) in state.drain() {
            inputs.push((name, val));
        }

        let mut enc = self.encoder.lock().unwrap_or_else(|e| e.into_inner());
        let mut outputs = enc
            .run(inputs)
            .map_err(|e| format!("encoder run failed: {e}"))?;

        let (shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("encoder output extract failed: {e}"))?;
        let num_frames = shape.get(1).copied().unwrap_or(0) as usize;
        let dim = shape.get(2).copied().unwrap_or(0) as usize;
        let enc_out = data.to_vec();

        // Update cached state tensors from `new_<name>` outputs.
        let mut next_states = HashMap::with_capacity(self.state_specs.len());
        for out_name in self.encoder_output_names.iter().skip(1) {
            if let Some(state_name) = out_name.strip_prefix("new_")
                && let Some(val) = outputs.remove(out_name.as_str())
            {
                next_states.insert(state_name.to_owned(), val);
            }
        }
        *state = next_states;
        Ok((num_frames, dim, enc_out))
    }

    fn run_decoder(&self, context: &[i32]) -> Result<Vec<f32>, String> {
        let ctx_i64: Vec<i64> = context.iter().map(|&t| i64::from(t)).collect();
        let y = Tensor::from_array(([1usize, ctx_i64.len()], ctx_i64))
            .map_err(|e| format!("decoder input tensor failed: {e}"))?;
        let mut dec = self.decoder.lock().unwrap_or_else(|e| e.into_inner());
        let outputs = dec
            .run(ort::inputs![y])
            .map_err(|e| format!("decoder run failed: {e}"))?;
        let (_shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("decoder output extract failed: {e}"))?;
        Ok(data.to_vec())
    }

    fn run_joiner(
        &self,
        enc_frame: &[f32],
        dec_vectors: &[Vec<f32>],
    ) -> Result<(usize, Vec<f32>), String> {
        let batch = dec_vectors.len();
        let enc_dim = enc_frame.len();
        let dec_dim = dec_vectors.first().map_or(0, Vec::len);
        let mut enc_batch = Vec::with_capacity(batch * enc_dim);
        let mut dec_batch = Vec::with_capacity(batch * dec_dim);
        for dv in dec_vectors {
            enc_batch.extend_from_slice(enc_frame);
            dec_batch.extend_from_slice(dv);
        }
        let enc_t = Tensor::from_array(([batch, enc_dim], enc_batch))
            .map_err(|e| format!("joiner encoder_out tensor failed: {e}"))?;
        let dec_t = Tensor::from_array(([batch, dec_dim], dec_batch))
            .map_err(|e| format!("joiner decoder_out tensor failed: {e}"))?;
        let mut joi = self.joiner.lock().unwrap_or_else(|e| e.into_inner());
        let outputs = joi
            .run(ort::inputs![enc_t, dec_t])
            .map_err(|e| format!("joiner run failed: {e}"))?;
        let (shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("joiner output extract failed: {e}"))?;
        let vocab = shape.last().copied().unwrap_or(0) as usize;
        Ok((vocab, data.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::khmer_stream::transducer::{StreamSession, load_tokens};

    #[test]
    fn transcribes_real_khmer_wav_end_to_end_when_model_present() {
        let model_dir = Path::new(".agents/scratch/soor-asr-bench/model-int8");
        let wav = Path::new(".agents/scratch/soor-asr-bench/ref-js/test/fixtures/wav/km_0056.wav");
        if !model_dir.join("encoder.int8.onnx").is_file() || !wav.is_file() {
            return;
        }
        let backend = OrtTransducerBackend::from_dir(model_dir, true, 4).unwrap();
        let tokens_txt = std::fs::read_to_string(model_dir.join("tokens.txt")).unwrap();
        let tokens = load_tokens(&tokens_txt).unwrap();
        let mut reader = hound::WavReader::open(wav).unwrap();
        let sr = reader.spec().sample_rate;
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| s.unwrap() as f32 / 32768.0)
            .collect();

        let mut session = StreamSession::new(&backend, backend.default_config(), &tokens, None);
        session.accept_waveform(sr, &samples);
        session.accept_waveform(sr, &vec![0.0_f32; (sr as f32 * 0.66) as usize]);
        session.input_finished();
        session.decode_ready().unwrap();

        let text = session.text();
        let words = session.words(0.0, samples.len() as f64 / f64::from(sr));
        eprintln!("[SOOR live ORT test] text={text:?} words={}", words.len());
        assert!(!text.is_empty(), "expected non-empty Khmer transcript");
        assert!(text.contains("អាកាសធាតុ"), "unexpected transcript: {text}");
        assert!(!words.is_empty());
    }
}
