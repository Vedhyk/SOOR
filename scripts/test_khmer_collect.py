from collections import Counter
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import unittest
import wave

import khmer_collect
import khmer_native


def write_sample_wav(path: Path, step: int = 1, frames: int = 16000) -> None:
    samples = [((i * step) % 2400) - 1200 for i in range(frames)]
    with wave.open(str(path), "wb") as audio:
        audio.setnchannels(1)
        audio.setsampwidth(2)
        audio.setframerate(16000)
        audio.writeframes(struct.pack(f"<{len(samples)}h", *samples))


class KhmerCollectTests(unittest.TestCase):
    def test_prompts_catalog_is_balanced_and_valid(self):
        prompts = khmer_collect.load_prompts(khmer_collect.DEFAULT_PROMPTS)
        self.assertEqual(len(prompts), 120)
        ids = [p["id"] for p in prompts]
        self.assertEqual(len(ids), len(set(ids)))

        counts = Counter(p["domain"] for p in prompts)
        for domain in khmer_native.DOMAINS:
            self.assertEqual(counts[domain], 20, f"Expected 20 prompts for {domain}")

        for p in prompts:
            text = khmer_native.canonical(p["text"])
            self.assertTrue(re.search(r"[\u1780-\u17b3]", text), p["id"])
            if p["domain"] == "mixed":
                self.assertTrue(re.search(r"[a-zA-Z]", text), p["id"])
            focus = khmer_native.canonical(p.get("focus", ""))
            if p["domain"] in ("name", "address", "business", "number"):
                self.assertTrue(focus and focus in text, p["id"])

    def test_corpus_cannot_live_inside_repository(self):
        with self.assertRaisesRegex(ValueError, "outside"):
            khmer_collect.ensure_private_corpus(khmer_collect.REPO_ROOT / "target" / "private-test")

    def test_end_to_end_consent_import_review_and_native_audit(self):
        prompts = {p["id"]: p for p in khmer_collect.load_prompts(khmer_collect.DEFAULT_PROMPTS)}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            corpus = root / "corpus"
            src = root / "incoming"
            src.mkdir()

            for speaker, accent in [("s01", 1), ("s02", 2), ("s03", 1)]:
                khmer_collect.register_speaker(corpus, speaker, "dev", accent, yes=True)

            # Changing a registered speaker's split must fail.
            with self.assertRaisesRegex(ValueError, "already registered"):
                khmer_collect.register_speaker(corpus, "s01", "holdout", 1, yes=True)

            assignments = [
                ("s01", "conv-01", 1),
                ("s01", "mix-01", 2),
                ("s02", "name-01", 3),
                ("s02", "addr-01", 4),
                ("s03", "biz-01", 5),
                ("s03", "num-01", 6),
            ]
            for speaker, pid, step in assignments:
                wav = src / f"{speaker}-{pid}.wav"
                write_sample_wav(wav, step=step)
                p = prompts[pid]
                khmer_collect.import_clip(
                    corpus, speaker, wav, p["text"], p["domain"], p["focus"], pid
                )

            # Duplicate PCM import must be rejected.
            dup = src / "dup.wav"
            write_sample_wav(dup, step=1)
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                khmer_collect.import_clip(
                    corpus, "s02", dup, prompts["conv-02"]["text"], "conversation", "", "conv-02"
                )

            manifest_path = corpus / "manifest.json"
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

            # Self-review must be rejected.
            with self.assertRaisesRegex(ValueError, "differ"):
                khmer_collect.review_clip(manifest[0], "s01", manifest[0]["reference"])

            # Independent reviewer verifies every clip.
            for row in manifest:
                khmer_collect.review_clip(row, "r01", row["reference"])
            khmer_collect.write_private_json(manifest_path, manifest)

            status = khmer_collect.corpus_status(corpus)
            self.assertTrue(status["splits"]["dev"]["ready_for_native_audit"])

            # Run the real khmer_validation.py --native --audit CLI against this corpus.
            validator = Path(__file__).resolve().parent / "khmer_validation.py"
            proc = subprocess.run(
                [sys.executable, str(validator), str(manifest_path), "--split", "dev", "--native", "--audit"],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr)
            report = json.loads(proc.stdout)
            self.assertEqual(report["clips"], 6)
            self.assertEqual(report["speakers"], 3)
            self.assertTrue(report["minimum_speakers_met"])
            self.assertEqual(report["missing_domains"], [])
            self.assertEqual(report["clips_with_targets"], 4)


if __name__ == "__main__":
    unittest.main()
