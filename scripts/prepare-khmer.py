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
REPO = "seanghay/whisper-small-khmer-v2"
REV = "1072fe2cbb1d239f7fd5df6d59f96c3ea8122ac6"
BASE = "openai/whisper-small"
BASE_REV = "973afd24965f72e36ca33b3055d56a652f456b4d"
DIGEST = "6430fa68304112c2e18cb628b39d297328c634b178c339bfd4df1680dff655c0"


def prepare():
    cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    converter = next((cargo / "git/checkouts").glob(
        "transcribe.cpp-*/e5570b1/scripts/convert-whisper.py"), None)
    if not converter:
        sys.exit("Run cargo fetch --locked first to obtain the pinned converter")
    source = OUT / "whisper-small"
    source.mkdir(parents=True, exist_ok=True)
    # The fine-tune's generation config omits lang_to_id. Restore the
    # multilingual parent's tokenizer and matching km/en prompt tokens.
    for filename in ("tokenizer.json", "generation_config.json", "config.json",
                     "preprocessor_config.json", "model.safetensors"):
        if filename == "model.safetensors" and (source / filename).is_file():
            continue
        parent = filename in ("tokenizer.json", "generation_config.json")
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
        # WhisperModel exports lack the 'model.' prefix expected by
        # WhisperForConditionalGeneration. FP16 halves the resident weights.
        save_file({"model." + key: tensor.half() for key, tensor in load_file(weights).items()},
                  directory / weights.name, metadata={"format": "pt"})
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
