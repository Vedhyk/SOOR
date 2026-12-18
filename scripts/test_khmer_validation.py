import json
from pathlib import Path
import tempfile
import unittest
from types import SimpleNamespace

from khmer_fleurs import select
from khmer_validation import beta_split, evaluation_options, prepare


def clip(name="1.wav", speaker="a", split="dev"):
    return dict(wav=name, reference="សួស្តី", speaker=speaker, split=split, consent=True)


class ValidationTests(unittest.TestCase):
    def test_conversation_does_not_implicitly_load_a_personal_dictionary(self):
        args = SimpleNamespace(short_windows=False, conversation=False, retry=False, hints=False,
                               enhance=False, vocabulary=None)
        self.assertTrue(all(v is None for v in evaluation_options(args).values()))
        args.conversation = True
        options = evaluation_options(args)
        self.assertEqual(options["SOOR_VALIDATE_CONVERSATION"], "1")
        self.assertIsNone(options["SOOR_VALIDATE_CSV"])
        self.assertIsNone(options["SOOR_VALIDATE_RETRY"])

    def test_personal_comparison_requires_explicit_conversation_mode(self):
        args = SimpleNamespace(short_windows=False, conversation=False, retry=False, hints=False,
                               enhance=False, vocabulary=Path("review.csv"))
        with self.assertRaisesRegex(ValueError, "requires"):
            evaluation_options(args)
        args.conversation = True
        self.assertEqual(evaluation_options(args)["SOOR_VALIDATE_CSV"],
                         str(args.vocabulary.resolve()))

    def test_only_explicit_consent_and_no_speaker_export(self):
        rows = [clip(), dict(clip("2.wav"), consent=1), dict(clip("3.wav"), consent=False)]
        self.assertEqual(beta_split(rows, "dev"), [
            dict(wav="1.wav", reference="សួស្តី", accent=0)
        ])
        with self.assertRaises(ValueError):
            beta_split(rows, "holdout")

    def test_split_checks_all_rows(self):
        for second in [clip("2.wav", split="holdout"), clip(speaker="b"),
                       dict(clip("2.wav"), accent="location")]:
            with self.assertRaises(ValueError):
                beta_split([clip(), second], "dev")

    def test_participant_rows_cannot_be_treated_as_public(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "manifest.json"
            path.write_text(json.dumps([clip()]))
            (path.parent / "1.wav").write_bytes(bytes(64))
            with self.assertRaises(ValueError):
                prepare(path, None)
            self.assertEqual(len(prepare(path, "dev")), 1)
            path.write_text(json.dumps([clip(str(path.parent / "1.wav"))]))
            with self.assertRaisesRegex(ValueError, "relative"):
                prepare(path, "dev")
            path.write_text(json.dumps([clip("../other.wav")]))
            with self.assertRaises(ValueError):
                prepare(path, "dev")

    def test_duplicate_content_and_excluded_audio(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "manifest.json"
            for name in ["1.wav", "2.wav"]:
                (path.parent / name).write_bytes(bytes(128))
            second = clip("2.wav", "b", "holdout")
            path.write_text(json.dumps([clip(), second]))
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                prepare(path, "dev")
            path.write_text(json.dumps([clip(), dict(second, consent=False, wav="missing.wav")]))
            self.assertEqual(len(prepare(path, "dev")), 1)

    def test_public_sample_is_stable_and_excludes_long_audio(self):
        def row(filename, frames=12345):
            return f"1\t{filename}\tឃ្លា\tother\tcharacters\t{frames}\tgroup"
        lines = [row("1.wav"), row("2.wav"), row("3.wav", 480001)]
        self.assertEqual(select(lines, 2), select(reversed(lines), 2))
        with self.assertRaises(ValueError):
            select(lines, 3)
        for invalid in [[row("1.wav")]*2, [row("../1.wav")]]:
            with self.assertRaises(ValueError):
                select(invalid, 1)


if __name__ == "__main__":
    unittest.main()
