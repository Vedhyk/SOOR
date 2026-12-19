#!/usr/bin/env python3
"""Local CLI for collecting and reviewing consented Khmer native-speaker recordings."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys

import khmer_native

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_PROMPTS = REPO_ROOT / "docs" / "khmer-collection" / "prompts.json"
DEFAULT_CORPUS = Path.home() / "soor-native-corpus"


def ensure_private_corpus(corpus: Path) -> Path:
    resolved = corpus.expanduser().resolve()
    try:
        resolved.relative_to(REPO_ROOT.resolve())
    except ValueError:
        pass
    else:
        raise ValueError("Store participant audio outside the git repository")
    resolved.mkdir(parents=True, exist_ok=True, mode=0o700)
    os.chmod(resolved, 0o700)
    return resolved


def write_private_json(path: Path, payload) -> None:
    tmp = path.with_suffix(path.suffix + ".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
    except Exception:
        tmp.unlink(missing_ok=True)
        raise
    os.replace(tmp, path)


def load_json(path: Path, default):
    if not path.exists():
        return default
    return json.loads(path.read_text(encoding="utf-8"))


def load_prompts(path: Path) -> list[dict]:
    rows = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(rows, list) or not rows:
        raise ValueError("Prompts file must contain a non-empty JSON list")
    return rows


def register_speaker(corpus: Path, speaker: str, split: str, accent: int, yes: bool) -> dict:
    if not khmer_native.CODE.fullmatch(speaker):
        raise ValueError("Speaker code must match [a-z0-9_-]{1,32}")
    if split not in ("dev", "holdout"):
        raise ValueError("Split must be 'dev' or 'holdout'")
    if type(accent) is not int or not 0 <= accent <= 255:
        raise ValueError("Accent code must be an integer between 0 and 255")

    corpus = ensure_private_corpus(corpus)
    speakers_path = corpus / "speakers.json"
    speakers = load_json(speakers_path, {})
    if speaker in speakers:
        existing = speakers[speaker]
        if existing["split"] != split or existing["accent"] != accent:
            raise ValueError(
                f"Speaker '{speaker}' already registered with split={existing['split']} accent={existing['accent']}"
            )
        return existing

    if not yes:
        print(
            "\nការយល់ព្រម / Informed Consent:\n"
            "- សំឡេងនេះនឹងត្រូវប្រើសម្រាប់វាយតម្លៃ និងកែលម្អគុណភាព SOOR ក្នុងម៉ាស៊ីននេះតែប៉ុណ្ណោះ។\n"
            "- Recordings stay local for SOOR evaluation and are reviewed by a second native Khmer speaker.\n"
            "- Participants may withdraw at any time; no real personal data or payment details should be spoken.\n"
        )
        ans = input(f"Confirm adult native Khmer speaker '{speaker}' gave explicit consent? [yes/NO]: ").strip().lower()
        if ans != "yes":
            raise ValueError("Explicit consent ('yes') is required before recording")

    record = {
        "speaker": speaker,
        "split": split,
        "accent": accent,
        "native_khmer": True,
        "consent": True,
        "consented_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
    }
    speakers[speaker] = record
    write_private_json(speakers_path, speakers)
    return record


def existing_digests(corpus: Path, manifest: list[dict]) -> set[bytes]:
    digests = set()
    for row in manifest:
        wav_path = corpus / row["wav"]
        if wav_path.exists():
            try:
                digests.add(khmer_native.pcm_digest(wav_path))
            except ValueError:
                pass
    return digests


def build_manifest_row(speaker_rec: dict, wav_rel: str, reference: str, domain: str, focus: str) -> dict:
    ref = khmer_native.canonical(reference)
    foc = khmer_native.canonical(focus)
    if domain not in khmer_native.DOMAINS:
        raise ValueError(f"Invalid domain '{domain}'")
    return {
        "wav": wav_rel,
        "reference": ref,
        "review_reference": "",
        "speaker": speaker_rec["speaker"],
        "reviewer": "",
        "native_khmer": True,
        "reviewed": False,
        "consent": True,
        "accent": speaker_rec["accent"],
        "domain": domain,
        "focus": foc,
        "split": speaker_rec["split"],
    }


def convert_to_pcm_wav(source: Path, dest: Path) -> None:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise ValueError("ffmpeg is required to convert audio to 16 kHz mono 16-bit PCM WAV")
    dest.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    proc = subprocess.run(
        [
            ffmpeg, "-y", "-hide_banner", "-loglevel", "error",
            "-i", str(source), "-ac", "1", "-ar", "16000", "-sample_fmt", "s16",
            str(dest),
        ],
        capture_output=True, text=True, check=False,
    )
    if proc.returncode != 0:
        dest.unlink(missing_ok=True)
        raise ValueError(f"ffmpeg conversion failed: {proc.stderr.strip()}")


def record_from_mic(dest: Path, device: str = ":default") -> None:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise ValueError("ffmpeg is required for microphone recording on macOS")
    dest.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    cmd = [
        ffmpeg, "-y", "-hide_banner", "-loglevel", "error",
        "-f", "avfoundation", "-i", device,
        "-ac", "1", "-ar", "16000", "-sample_fmt", "s16",
        "-t", "29", str(dest),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    try:
        input("  [Recording... press Enter to stop]")
    finally:
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


def play_wav(path: Path) -> None:
    player = shutil.which("afplay")
    if player:
        subprocess.run([player, str(path)], check=False)


def cmd_record(args) -> None:
    corpus = ensure_private_corpus(args.corpus)
    speakers = load_json(corpus / "speakers.json", {})
    if args.speaker not in speakers:
        raise ValueError(f"Register speaker '{args.speaker}' first with the 'consent' command")
    speaker_rec = speakers[args.speaker]

    prompts = load_prompts(args.prompts)
    if args.domain:
        prompts = [p for p in prompts if p["domain"] == args.domain]

    manifest_path = corpus / "manifest.json"
    manifest = load_json(manifest_path, [])
    done_refs = {
        khmer_native.canonical(r["reference"])
        for r in manifest
        if r.get("speaker") == args.speaker and r.get("consent") is True
    }
    pending = [p for p in prompts if khmer_native.canonical(p["text"]) not in done_refs]
    if args.limit:
        pending = pending[: args.limit]
    if not pending:
        print("No remaining prompts for this speaker.")
        return

    digests = existing_digests(corpus, manifest)
    audio_dir = corpus / "audio" / args.speaker
    audio_dir.mkdir(parents=True, exist_ok=True, mode=0o700)

    recorded = 0
    for idx, prompt in enumerate(pending, start=1):
        wav_rel = f"audio/{args.speaker}/{prompt['id']}.wav"
        wav_path = corpus / wav_rel
        print(f"\n[{idx}/{len(pending)}] ({prompt['domain']}) {prompt['id']}")
        print(f"  ឃ្លា / Text : {prompt['text']}")
        if prompt.get("focus"):
            print(f"  ពាក្យគោលដៅ / Focus: {prompt['focus']}")

        while True:
            cmd = input("  Press Enter to start recording, [s]kip, or [q]uit: ").strip().lower()
            if cmd == "q":
                print(f"Saved {recorded} recordings.")
                return
            if cmd == "s":
                break

            record_from_mic(wav_path, device=args.device)
            try:
                digest = khmer_native.pcm_digest(wav_path)
            except ValueError as err:
                print(f"  Invalid recording ({err}). Please try again.")
                wav_path.unlink(missing_ok=True)
                continue
            if digest in digests:
                print("  Duplicate audio detected. Please re-record.")
                wav_path.unlink(missing_ok=True)
                continue

            while True:
                action = input("  [k]eep, [p]lay, [r]e-record, [s]kip, [q]uit [k]: ").strip().lower() or "k"
                if action == "p":
                    play_wav(wav_path)
                    continue
                if action == "r":
                    wav_path.unlink(missing_ok=True)
                    break
                if action == "s":
                    wav_path.unlink(missing_ok=True)
                    action = "skip_prompt"
                    break
                if action == "q":
                    wav_path.unlink(missing_ok=True)
                    print(f"Saved {recorded} recordings.")
                    return
                if action == "k":
                    manifest.append(
                        build_manifest_row(
                            speaker_rec, wav_rel, prompt["text"], prompt["domain"], prompt.get("focus", "")
                        )
                    )
                    write_private_json(manifest_path, manifest)
                    digests.add(digest)
                    recorded += 1
                    action = "done"
                    break
            if action in ("done", "skip_prompt"):
                break

    print(f"\nDone. Saved {recorded} new recordings to {manifest_path}.")


def import_clip(
    corpus: Path,
    speaker: str,
    audio_path: Path,
    reference: str,
    domain: str,
    focus: str,
    clip_id: str,
) -> dict:
    corpus = ensure_private_corpus(corpus)
    speakers = load_json(corpus / "speakers.json", {})
    if speaker not in speakers:
        raise ValueError(f"Register speaker '{speaker}' first with the 'consent' command")
    speaker_rec = speakers[speaker]

    if not audio_path.exists():
        raise ValueError(f"Audio file not found: {audio_path}")

    manifest_path = corpus / "manifest.json"
    manifest = load_json(manifest_path, [])
    digests = existing_digests(corpus, manifest)

    wav_rel = f"audio/{speaker}/{clip_id}.wav"
    wav_path = corpus / wav_rel
    if wav_path.exists():
        raise ValueError(f"Clip '{wav_rel}' already exists")

    try:
        khmer_native.pcm_digest(audio_path)
        wav_path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        shutil.copyfile(audio_path, wav_path)
    except ValueError:
        convert_to_pcm_wav(audio_path, wav_path)

    try:
        digest = khmer_native.pcm_digest(wav_path)
        if digest in digests:
            raise ValueError("Duplicate PCM audio already exists in corpus")
    except Exception:
        wav_path.unlink(missing_ok=True)
        raise

    row = build_manifest_row(speaker_rec, wav_rel, reference, domain, focus)
    manifest.append(row)
    write_private_json(manifest_path, manifest)
    return row


def review_clip(row: dict, reviewer: str, verified_reference: str) -> dict:
    if not khmer_native.CODE.fullmatch(reviewer):
        raise ValueError("Reviewer code must match [a-z0-9_-]{1,32}")
    if reviewer == row.get("speaker"):
        raise ValueError("Independent reviewer must differ from speaker")
    canonical_ref = khmer_native.canonical(verified_reference)
    if not canonical_ref:
        raise ValueError("Verified reference cannot be empty")
    row["reference"] = canonical_ref
    row["review_reference"] = canonical_ref
    row["reviewer"] = reviewer
    row["reviewed"] = True
    return row


def cmd_review(args) -> None:
    if not khmer_native.CODE.fullmatch(args.reviewer):
        raise ValueError("Reviewer code must match [a-z0-9_-]{1,32}")
    corpus = ensure_private_corpus(args.corpus)
    manifest_path = corpus / "manifest.json"
    manifest = load_json(manifest_path, [])

    pending = [
        (i, row)
        for i, row in enumerate(manifest)
        if row.get("consent") is True
        and row.get("reviewed") is not True
        and row.get("speaker") != args.reviewer
    ]
    if not pending:
        print("No unreviewed clips available for this reviewer.")
        return

    reviewed_count = 0
    for pos, (idx, row) in enumerate(pending, start=1):
        wav_path = corpus / row["wav"]
        print(f"\n[{pos}/{len(pending)}] {row['wav']} (domain={row['domain']}, split={row['split']})")
        print(f"  Reference: {row['reference']}")
        if row.get("focus"):
            print(f"  Focus    : {row['focus']}")
        play_wav(wav_path)

        while True:
            cmd = input("  [a]ccept, [e]dit text, [p]lay again, [s]kip, [q]uit [a]: ").strip().lower() or "a"
            if cmd == "p":
                play_wav(wav_path)
                continue
            if cmd == "q":
                print(f"Reviewed {reviewed_count} clips.")
                return
            if cmd == "s":
                break
            if cmd == "a":
                review_clip(manifest[idx], args.reviewer, row["reference"])
                write_private_json(manifest_path, manifest)
                reviewed_count += 1
                break
            if cmd == "e":
                edited = input("  Enter exact spoken Khmer reference: ").strip()
                if edited:
                    review_clip(manifest[idx], args.reviewer, edited)
                    write_private_json(manifest_path, manifest)
                    reviewed_count += 1
                    break
    print(f"\nDone. Reviewed {reviewed_count} clips.")


def corpus_status(corpus: Path) -> dict:
    corpus = ensure_private_corpus(corpus)
    manifest = load_json(corpus / "manifest.json", [])
    speakers = load_json(corpus / "speakers.json", {})
    by_split = {}
    for split in ("dev", "holdout"):
        rows = [r for r in manifest if r.get("split") == split and r.get("consent") is True]
        rev = [r for r in rows if r.get("reviewed") is True]
        rev_speakers = {r["speaker"] for r in rev}
        by_split[split] = {
            "clips": len(rows),
            "reviewed": len(rev),
            "reviewed_speakers": len(rev_speakers),
            "domains": dict(Counter(r["domain"] for r in rev)),
            "ready_for_native_audit": len(rev) > 0 and len(rev_speakers) >= khmer_native.MIN_SPEAKERS,
        }
    return {
        "corpus": str(corpus),
        "registered_speakers": len(speakers),
        "total_clips": len(manifest),
        "splits": by_split,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Collect and review consented Khmer native-speaker recordings.")
    sub = parser.add_subparsers(dest="command", required=True)

    p_consent = sub.add_parser("consent", help="Register an adult native Khmer speaker with informed consent")
    p_consent.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    p_consent.add_argument("--speaker", required=True)
    p_consent.add_argument("--split", choices=("dev", "holdout"), required=True)
    p_consent.add_argument("--accent", type=int, default=0)
    p_consent.add_argument("--yes", action="store_true", help="Non-interactive consent confirmation")

    p_rec = sub.add_parser("record", help="Record prompts interactively from the microphone")
    p_rec.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    p_rec.add_argument("--speaker", required=True)
    p_rec.add_argument("--prompts", type=Path, default=DEFAULT_PROMPTS)
    p_rec.add_argument("--domain", choices=khmer_native.DOMAINS)
    p_rec.add_argument("--limit", type=int)
    p_rec.add_argument("--device", default=":default", help="macOS avfoundation audio input device")

    p_imp = sub.add_parser("import", help="Import and convert an external recording")
    p_imp.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    p_imp.add_argument("--speaker", required=True)
    p_imp.add_argument("--audio", type=Path, required=True)
    p_imp.add_argument("--prompts", type=Path, default=DEFAULT_PROMPTS)
    p_imp.add_argument("--prompt-id", help="Prompt ID from prompts.json")
    p_imp.add_argument("--reference", help="Custom Khmer reference text")
    p_imp.add_argument("--domain", choices=khmer_native.DOMAINS)
    p_imp.add_argument("--focus", default="")

    p_rev = sub.add_parser("review", help="Independently review unreviewed clips (reviewer != speaker)")
    p_rev.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    p_rev.add_argument("--reviewer", required=True)

    p_stat = sub.add_parser("status", help="Show local collection progress per split")
    p_stat.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)

    args = parser.parse_args()
    try:
        if args.command == "consent":
            rec = register_speaker(args.corpus, args.speaker, args.split, args.accent, args.yes)
            print(json.dumps(rec, indent=2))
        elif args.command == "record":
            cmd_record(args)
        elif args.command == "import":
            if args.prompt_id:
                prompts = {p["id"]: p for p in load_prompts(args.prompts)}
                if args.prompt_id not in prompts:
                    raise ValueError(f"Unknown prompt ID '{args.prompt_id}'")
                prompt = prompts[args.prompt_id]
                row = import_clip(
                    args.corpus, args.speaker, args.audio,
                    prompt["text"], prompt["domain"], prompt.get("focus", ""), args.prompt_id,
                )
            else:
                if not args.reference or not args.domain:
                    raise ValueError("Provide either --prompt-id or both --reference and --domain")
                clip_id = args.audio.stem
                row = import_clip(
                    args.corpus, args.speaker, args.audio,
                    args.reference, args.domain, args.focus, clip_id,
                )
            print(json.dumps(row, ensure_ascii=False, indent=2))
        elif args.command == "review":
            cmd_review(args)
        elif args.command == "status":
            print(json.dumps(corpus_status(args.corpus), indent=2))
    except ValueError as err:
        parser.error(str(err))


if __name__ == "__main__":
    main()
