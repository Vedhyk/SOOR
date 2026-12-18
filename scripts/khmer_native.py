"""Offline checks for separately consented, independently reviewed Khmer recordings."""
from collections import Counter
import hashlib
import re
import unicodedata
import wave

DOMAINS = ("conversation", "mixed", "name", "address", "business", "number")
CODE = re.compile(r"[a-z0-9_-]{1,32}")
MIN_SPEAKERS = 3


def pcm_digest(path):
    """Ignore RIFF metadata so retagging a recording cannot move it across splits."""
    try:
        with wave.open(str(path), "rb") as audio:
            frames = audio.getnframes()
            if (audio.getnchannels(), audio.getsampwidth(), audio.getframerate()) != (1, 2, 16000):
                raise ValueError("Use mono 16-bit PCM WAV at 16 kHz")
            if not 16000 <= frames <= 480000:
                raise ValueError("Use clips between 1 and 30 seconds")
            pcm = audio.readframes(frames)
            if len(pcm) != frames * 2 or len(set(pcm)) <= 1:
                raise ValueError("Truncated or silent recording")
    except (wave.Error, EOFError) as error:
        raise ValueError("Invalid WAV recording") from error
    return hashlib.sha256(pcm).digest()


def canonical(text):
    if not isinstance(text, str):
        raise ValueError("Expected a transcription")
    return " ".join(unicodedata.normalize("NFC", text).split())


def reviewed(rows, split, selected):
    """The caller has already enforced unique speaker splits and recordings."""
    ids, accents, items = {}, {}, {}
    for index, row in enumerate(rows):
        if row.get("consent") is not True:
            continue
        speaker = row["speaker"]
        reviewer = row.get("reviewer")
        if (row.get("native_khmer") is not True or row.get("reviewed") is not True
                or not isinstance(reviewer, str) or not CODE.fullmatch(reviewer)
                or reviewer == speaker):
            raise ValueError(f"Missing native speaker declaration or independent review at row {index}")
        reference = canonical(row["reference"])
        if (not re.search(r"[\u1780-\u17b3]", reference) or len(reference) > 2048
                or canonical(row.get("review_reference")) != reference):
            raise ValueError(f"Resolve the reference disagreement at row {index}")
        accent = row.get("accent", 0)
        if (type(accent) is not int or not 0 <= accent <= 255
                or accents.setdefault(speaker, accent) != accent):
            raise ValueError(f"Inconsistent accent at row {index}")
        domain = row.get("domain")
        if domain not in DOMAINS or (domain == "mixed" and not re.search("[a-zA-Z]", reference)):
            raise ValueError(f"Invalid domain at row {index}")
        focus = canonical(row.get("focus", ""))
        if (not focus and domain in ("name", "address", "business", "number")) or (
                focus and (focus not in reference or len(focus) > 64
                           or not any(c.isalnum() for c in focus))):
            raise ValueError(f"Invalid focus phrase at row {index}")
        if row["split"] == split:
            items[row["wav"]] = dict(participant=ids.setdefault(speaker, len(ids)),
                                     domain=domain, focus=focus or None)
    for row in selected:
        row.update(items[row["wav"]])
    return selected


def summary(rows):
    speakers = {row["participant"] for row in rows}
    domains = Counter(row["domain"] for row in rows)
    return {"clips": len(rows), "speakers": len(speakers),
            "minimum_speakers_met": len(speakers) >= MIN_SPEAKERS,
            "missing_domains": [d for d in DOMAINS if not domains[d]],
            "clips_with_targets": sum(bool(row["focus"]) for row in rows)}
