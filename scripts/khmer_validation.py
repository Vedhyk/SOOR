"""Run SOOR's local Khmer comparison sequentially, one model per process."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

import khmer_native

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def beta_split(rows, split):
    """Only include explicitly consented clips. Reject cross-split leakage."""
    seen, recordings, selected = {}, set(), []
    for index, row in enumerate(rows):
        if row.get("consent") is not True:
            continue
        speaker = row.get("speaker")
        cohort = row.get("split")
        if not isinstance(speaker, str) or not re.fullmatch(r"[a-z0-9_-]{1,32}", speaker):
            raise ValueError(f"Invalid anonymous speaker code at row {index}")
        if cohort not in ("dev", "holdout") or seen.setdefault(speaker, cohort) != cohort:
            raise ValueError(f"Invalid split or shared speaker at row {index}")
        if row["wav"] in recordings:
            raise ValueError(f"Repeated recording at row {index}")
        recordings.add(row["wav"])
        if cohort == split:
            accent = row.get("accent", 0)
            if type(accent) is not int or not 0 <= accent <= 255:
                raise ValueError(f"Expected numeric accent group at row {index}")
            selected.append(dict(wav=row["wav"], reference=row["reference"], accent=accent))
    if not selected:
        raise ValueError("No consented clips for this split")
    return selected


def checked_path(base, wav):
    if not isinstance(wav, str) or Path(wav).is_absolute():
        raise ValueError("Expected a relative WAV path")
    path = (base / wav).resolve()
    if (not path.is_relative_to(base) or path.suffix.lower() != ".wav"
            or not path.is_file() or not 44 <= path.stat().st_size <= 32 * 1024 * 1024):
        raise ValueError("Invalid local WAV path or size")
    return path


def prepare(manifest, split, native=False):
    if native and split not in ("dev", "holdout"):
        raise ValueError("Native review requires --split")
    if manifest.stat().st_size > 16 * 1024 * 1024:
        raise ValueError("Manifest exceeds 16 MiB")
    rows = json.loads(manifest.read_text(encoding="utf-8"))
    if not isinstance(rows, list) or not rows or not all(isinstance(r, dict) for r in rows):
        raise ValueError("Expected nonempty manifest")
    base = manifest.resolve().parent
    if split:
        # Catch duplicate audio even when filenames, speaker codes, or splits differ.
        seen = set()
        for row in rows:
            if row.get("consent") is not True:
                continue
            source = checked_path(base, row["wav"])
            fingerprint = khmer_native.pcm_digest(source) if native else digest(source)
            if fingerprint in seen:
                raise ValueError("Duplicate participant audio")
            seen.add(fingerprint)
        selected = beta_split(rows, split)
        rows = khmer_native.reviewed(rows, split, selected) if native else selected
    elif any(set(row) - {"wav", "reference", "noisy"} for row in rows):
        raise ValueError("Use --split for participant manifests")
    for index, row in enumerate(rows):
        if (not isinstance(row["reference"], str) or not 0 < len(row["reference"].strip()) <= 2048
                or type(row.get("noisy", False)) is not bool):
            raise ValueError(f"Invalid label at row {index}")
        row["wav"] = str(checked_path(base, row["wav"]))
    return rows


def evaluation_options(args):
    if args.vocabulary and not args.conversation:
        raise ValueError("Personal vocabulary requires --conversation")
    return {
        "SOOR_VALIDATE_CSV": str(args.vocabulary.resolve()) if args.vocabulary else None,
        "SOOR_VALIDATE_CONVERSATION": "1" if args.conversation else None,
        "SOOR_VALIDATE_SHORT_WINDOWS": "1" if args.short_windows else None,
        "SOOR_VALIDATE_RETRY": "1" if args.retry else None,
        "SOOR_VALIDATE_HINTS": "1" if args.hints else None,
        "SOOR_VALIDATE_ENHANCE": "1" if args.enhance else None,
    }


def run(args):
    rows = prepare(args.manifest, args.split, args.native)
    if args.native:
        overview = khmer_native.summary(rows)
        if args.audit:
            print(json.dumps(overview, indent=2))
            return
        if not overview["minimum_speakers_met"]:
            raise ValueError("At least three reviewed speakers required for a native report")
    if args.output.exists():
        raise FileExistsError("Use a new report path")
    command = ["scripts/check", "khmer_validation_run"]
    if shutil.which("cargo-nextest"):
        command.extend(["--run-ignored", "only", "--no-capture"])
    else:
        command.extend(["--ignored", "--nocapture"])
    reports = []
    with tempfile.TemporaryDirectory() as tmp:
        manifest = Path(tmp) / "clips.json"
        manifest.write_text(json.dumps(rows), encoding="utf-8")
        for index, model in enumerate(args.models):
            result = Path(tmp) / f"result-{index}.json"
            env = dict(os.environ, SOOR_VALIDATION=str(manifest),
                       SOOR_VALIDATION_RESULT=str(result), SOOR_BENCH_MODEL=str(model.resolve()))
            for name, value in evaluation_options(args).items():
                env.pop(name, None)
                if value is not None:
                    env[name] = value
            checkpoint = digest(model)
            subprocess.run(command, cwd=ROOT, env=env, check=True)
            report = json.loads(result.read_text())
            report["model_sha256"] = checkpoint
            if args.native and not report["groups"].get("original", {}).get("speakers"):
                raise ValueError("Missing native speaker metrics")
            reports.append(report)
    with open(args.output, "x", encoding="utf-8",
              opener=lambda path, flags: os.open(path, flags, 0o600)) as output:
        json.dump({"split": args.split or "public", "native_review": args.native, "models": reports}, output, indent=2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("models", nargs="*", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--native", action="store_true", help="Require independent native corpus review")
    parser.add_argument("--audit", action="store_true", help="Check a native manifest without loading a model")
    parser.add_argument("--short-windows", action="store_true", help="Use the previous Khmer window planner")
    parser.add_argument("--hints", action="store_true")
    parser.add_argument("--enhance", action="store_true")
    parser.add_argument("--conversation", action="store_true")
    parser.add_argument("--vocabulary", type=Path, help="Explicit local review CSV for --conversation")
    parser.add_argument("--retry", action="store_true")
    parser.add_argument("--split", choices=["dev", "holdout"])
    args = parser.parse_args()
    if args.audit and (not args.native or args.models or args.output):
        parser.error("--audit requires --native and runs without models or output files")
    if not args.audit and (not args.models or not args.output):
        parser.error("Specify at least one model and --output")
    if args.short_windows and not args.conversation:
        parser.error("--short-windows requires --conversation")
    try:
        run(args)
    except (ValueError, OSError, KeyError, TypeError) as error:
        if isinstance(error, ValueError) and type(error) is ValueError:
            parser.error(str(error))
        parser.error("Check the local input files, manifest fields and report path")
