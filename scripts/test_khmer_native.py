import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
import wave

import khmer_native
from khmer_validation import evaluation_options, prepare


def write_wav(path, frames=16000, rate=16000, channels=1, silent=False, step=1, extra_chunk=b""):
    samples = [0] * (frames * channels) if silent else [((i * step) % 2000) - 1000 for i in range(frames * channels)]
    with wave.open(str(path), "wb") as audio:
        audio.setnchannels(channels)
        audio.setsampwidth(2)
        audio.setframerate(rate)
        audio.writeframes(struct.pack(f"<{len(samples)}h", *samples))
    if extra_chunk:
        raw = bytearray(path.read_bytes())
        raw.extend(extra_chunk)
        struct.pack_into("<I", raw, 4, len(raw) - 8)
        path.write_bytes(bytes(raw))


def native_row(wav="1.wav", speaker="s01", reviewer="r01", split="dev", **overrides):
    row = dict(
        wav=wav,
        reference="ខ្ញុំទៅ ភ្នំពេញ ថ្ងៃនេះ",
        review_reference="ខ្ញុំទៅ ភ្នំពេញ ថ្ងៃនេះ",
        speaker=speaker,
        reviewer=reviewer,
        native_khmer=True,
        reviewed=True,
        consent=True,
        accent=1,
        domain="address",
        focus="ភ្នំពេញ",
        split=split,
    )
    row.update(overrides)
    return row


class NativeValidationTests(unittest.TestCase):
    def test_pcm_digest_ignores_metadata_and_rejects_invalid_audio(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            plain = root / "a.wav"
            tagged = root / "b.wav"
            write_wav(plain)
            write_wav(tagged, extra_chunk=b"JUNK\x04\x00\x00\x00note")
            self.assertEqual(khmer_native.pcm_digest(plain), khmer_native.pcm_digest(tagged))

            cases = [
                ("stereo.wav", dict(channels=2)),
                ("rate.wav", dict(rate=8000)),
                ("short.wav", dict(frames=8000)),
                ("silent.wav", dict(silent=True)),
            ]
            for name, kwargs in cases:
                bad = root / name
                write_wav(bad, **kwargs)
                with self.assertRaises(ValueError):
                    khmer_native.pcm_digest(bad)

            corrupt = root / "bad.wav"
            corrupt.write_bytes(b"not a wav")
            with self.assertRaises(ValueError):
                khmer_native.pcm_digest(corrupt)

    def test_reviewed_enforces_independent_review_domains_and_focus(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            rows = [
                native_row("1.wav", "s01", "r01", domain="address", focus="ភ្នំពេញ"),
                native_row("2.wav", "s02", "r01", domain="mixed", reference="ផ្ញើ invoice ឱ្យ",
                           review_reference="ផ្ញើ   invoice ឱ្យ", focus=""),
                native_row("3.wav", "s03", "r02", domain="conversation", reference="សួស្តី បង",
                           review_reference="សួស្តី បង", focus=""),
            ]
            for idx, row in enumerate(rows, start=1):
                write_wav(root / row["wav"], step=idx)
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps(rows))

            selected = prepare(manifest, "dev", native=True)
            self.assertEqual(len(selected), 3)
            self.assertEqual({r["participant"] for r in selected}, {0, 1, 2})
            self.assertTrue(all("speaker" not in r for r in selected))

            overview = khmer_native.summary(selected)
            self.assertTrue(overview["minimum_speakers_met"])
            self.assertEqual(overview["clips_with_targets"], 1)
            self.assertEqual(overview["missing_domains"], ["name", "business", "number"])

    def test_native_rejects_self_review_disagreement_and_retagged_duplicates(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            write_wav(root / "1.wav", step=1)
            write_wav(root / "2.wav", step=1, extra_chunk=b"JUNK\x04\x00\x00\x00dup!")
            manifest = root / "manifest.json"

            # Retagged duplicate PCM across splits must be rejected.
            manifest.write_text(json.dumps([
                native_row("1.wav", "s01", "r01", split="dev"),
                native_row("2.wav", "s02", "r02", split="holdout"),
            ]))
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                prepare(manifest, "dev", native=True)

            # Native mode requires an explicit split.
            manifest.write_text(json.dumps([native_row("1.wav")]))
            with self.assertRaisesRegex(ValueError, "--split"):
                prepare(manifest, None, native=True)

            # Reject self-review, review disagreement, inconsistent accent, missing focus, bad mixed.
            bad_rows = [
                [native_row("1.wav", speaker="s01", reviewer="s01")],
                [native_row("1.wav", review_reference="ខុសគ្នា")],
                [native_row("1.wav", domain="mixed", reference="សុទ្ធតែខ្មែរ", review_reference="សុទ្ធតែខ្មែរ", focus="")],
                [native_row("1.wav", domain="business", focus="")],
                [native_row("1.wav", domain="address", focus="កំពត")],
                [native_row("1.wav", accent=True)],
            ]
            for rows in bad_rows:
                manifest.write_text(json.dumps(rows))
                with self.assertRaises(ValueError):
                    prepare(manifest, "dev", native=True)

    def test_audit_cli_and_short_windows_flag(self):
        args = SimpleNamespace(short_windows=True, conversation=True, retry=False, hints=False,
                               enhance=False, vocabulary=None)
        self.assertEqual(evaluation_options(args)["SOOR_VALIDATE_SHORT_WINDOWS"], "1")

        script = Path(__file__).resolve().parent / "khmer_validation.py"
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            write_wav(root / "1.wav", step=1)
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps([native_row("1.wav")]))

            proc = subprocess.run(
                [sys.executable, str(script), str(manifest), "--split", "dev", "--native", "--audit"],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr)
            report = json.loads(proc.stdout)
            self.assertEqual(report["clips"], 1)
            self.assertFalse(report["minimum_speakers_met"])

            bad = subprocess.run(
                [sys.executable, str(script), str(manifest), "model.gguf",
                 "--short-windows", "--output", str(root / "out.json")],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(bad.returncode, 0)


if __name__ == "__main__":
    unittest.main()
