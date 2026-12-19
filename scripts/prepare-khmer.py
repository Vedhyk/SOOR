#!/usr/bin/env python3
"""Build SOOR's local bilingual Whisper model with Cargo's transcribe.cpp."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from huggingface_hub import hf_hub_download
from safetensors.torch import load_file, save_file

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target/khmer"
REPO = "Thareah/Tha-ASR"
REV = "49ea399576d363256daa55251b69c8ee6d1ab6b0"
BASE = "openai/whisper-small"
BASE_REV = "973afd24965f72e36ca33b3055d56a652f456b4d"
DIGEST = "845a8052e70375ce19e9f87a3aa39219a30cd1eb88b7e121b1254df7073f5220"


def prepare():
    cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    converter = next((cargo / "git/checkouts").glob(
        "transcribe.cpp-*/e5570b1/scripts/convert-whisper.py"), None)
    if not converter:
        sys.exit("Run cargo fetch --locked first to obtain the pinned converter")
    source = OUT / "tha-asr-v2"
    source.mkdir(parents=True, exist_ok=True)
    # Restore openai/whisper-small's generation_config.json when a fine-tune
    # omits lang_to_id so transcribe.cpp keeps matching km/en prompt tokens.
    for filename in ("tokenizer.json", "generation_config.json", "config.json",
                     "preprocessor_config.json", "model.safetensors"):
        if filename == "model.safetensors" and (source / filename).is_file():
            continue
        parent = filename == "generation_config.json"
        hf_hub_download(BASE if parent else REPO, filename,
                        revision=BASE_REV if parent else REV, local_dir=source)
    weights = source / "model.safetensors"
    with weights.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != DIGEST:
            sys.exit(f"Unexpected checkpoint digest. Check {weights} before retrying.")
    model = OUT / "soor-khmer.gguf"
    with TemporaryDirectory(dir=OUT) as stage:
        directory = Path(stage)
        for config in source.glob("*.json"):
            (directory / config.name).write_bytes(config.read_bytes())
        # Preserve existing 'model.' prefixes (e.g. Tha-ASR) and add one only
        # when a raw WhisperModel export omits it. FP16 halves resident weights.
        tensors = load_file(weights)
        save_file(
            {
                (key if key.startswith("model.") else f"model.{key}"): tensor.half()
                for key, tensor in tensors.items()
            },
            directory / weights.name,
            metadata={"format": "pt"},
        )
        temporary = directory / "soor-khmer.gguf"
        subprocess.run([sys.executable, str(converter), str(directory), str(temporary),
                        "--repo-id", REPO, "--variant", "whisper-small"], check=True)
        temporary.replace(model)
    return model


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", type=Path, metavar="SOOR_BINARY",
                        help="also import the verified GGUF into this user's SOOR profile")
    args = parser.parse_args()
    result = prepare()
    print(result, flush=True)
    if args.install:
        subprocess.run([str(args.install.resolve()), "model", "import", str(result),
                        "--name", "SOOR Khmer"], check=True)
