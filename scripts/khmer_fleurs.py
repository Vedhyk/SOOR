"""Prepare a reproducible sample from the pinned Google FLEURS km_kh dev split."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tarfile

DIGESTS = {
    "dev.tsv": "68533bcb1204150931aa4625d4eaa113d5c2854ab66923d6b07f6bb067e198dc",
    "dev.tar.gz": "59854dbc8ad21b041919125ea53260a57f061eec6c73f52cbcc03531afe646b6",
}


def select(lines, count):
    rows = []
    for line in lines:
        _, name, raw, _, _, frames, _ = line.rstrip("\n").split("\t")
        if not re.fullmatch(r"[0-9]+\.wav", name) or not raw.strip():
            raise ValueError("Invalid FLEURS entry")
        if 0 < int(frames) <= 480000:
            rows.append({"wav": name, "reference": raw})
    if len({r["wav"] for r in rows}) != len(rows) or not 1 <= count <= len(rows):
        raise ValueError("Duplicate filename or invalid sample count")
    rows.sort(key=lambda row: hashlib.sha256(row["wav"].encode()).digest())
    return rows[:count]


def write_once(path, data):
    if path.is_symlink():
        raise ValueError("Refusing output symlink")
    if path.exists():
        if not path.is_file() or path.read_bytes() != data:
            raise ValueError("Choose a fresh directory for a different sample")
        return
    with path.open("xb") as output:
        output.write(data)


def prepare(folder, count, noisy):
    if not 0 <= noisy <= count:
        raise ValueError("Noise subset exceeds corpus size")
    for name, expected in DIGESTS.items():
        with (folder / name).open("rb") as file:
            if hashlib.file_digest(file, "sha256").hexdigest() != expected:
                raise ValueError(f"Unexpected digest for {name}")
    rows = select((folder / "dev.tsv").read_text(encoding="utf-8").splitlines(), count)
    wanted = {r["wav"] for r in rows}
    with tarfile.open(folder / "dev.tar.gz", "r|gz") as archive:
        for item in archive:
            name = Path(item.name).name
            if name in wanted and item.name == "dev/" + name and item.isfile():
                if item.size > 2_000_000:
                    raise ValueError("Oversized WAV")
                write_once(folder / name, archive.extractfile(item).read())
                wanted.remove(name)
    if wanted:
        raise ValueError("Missing WAVs")
    variants = [dict(row, noisy=True) for row in rows[:noisy]]
    manifests = {"smoke": rows[:2], "original": rows, "paired": rows + variants}
    if noisy:
        manifests["noise-check"] = rows[:noisy] + variants
    for name, sample in manifests.items():
        write_once(folder / (name + ".json"), json.dumps(sample, ensure_ascii=False).encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--count", type=int, default=100)
    parser.add_argument("--noisy", type=int, default=10)
    args=parser.parse_args()
    prepare(args.folder,args.count,args.noisy)
