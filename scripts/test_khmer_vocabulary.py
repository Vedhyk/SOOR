import csv
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from khmer_vocabulary import export, suggestions


class KhmerVocabularyTests(unittest.TestCase):
    def test_repeated_and_ambiguous(self):
        pair = {"term": "ABA", "misheard": "អេប៊ីអេ"}
        rows = [pair, dict(pair, misheard="អេ ប៊ី អេ")]
        self.assertEqual(list(suggestions([pair])), [])
        self.assertEqual(list(suggestions(rows)), [["ABA", "អេប៊ីអេ", "", "2 corrections"]])
        self.assertEqual(list(suggestions(rows + [dict(pair, term="Other")])), [])

    def test_unsafe_and_invalid_fields(self):
        for term in ["=1+2", "+SUM", "a@b.com", "A\nB", "X" * 65]:
            self.assertEqual(list(suggestions([{"term": term, "misheard": "អេប៊ីអេ", "count": 3}])), [])
        with self.assertRaises(ValueError):
            list(suggestions([{"term": "ABA", "misheard": "អេប៊ីអេ", "count": True}]))

    def test_khmer_names_mixed_terms_and_preferred_forms(self):
        name = {"term": "សុខា", "misheard": "សុ ខី", "count": 2}
        mixed = {"term": "ក្រុម SOOR", "misheard": "ក្រុមសួរ", "count": 2}
        self.assertEqual({r[0] for r in suggestions([name, mixed])}, {"សុខា", "ក្រុម SOOR"})
        collision = {"term": "Other", "misheard": "សុ\u200bខា", "count": 3}
        self.assertEqual(list(suggestions([name, collision])), list(suggestions([name])))
        self.assertEqual(list(suggestions([name, dict(name, term="Sokha")])), [])

    def test_unsafe_khmer_terms_are_not_exported(self):
        pair = {"term": "សុខា", "misheard": "សុខី", "count": 2}
        for bad in ["សុខ្", "សុខា =SUM", "សុខា\nABC", "\u200bសុខា", "សុខា/ឈ្មោះ"]:
            self.assertEqual(list(suggestions([dict(pair, term=bad)])), [])
        self.assertEqual(list(suggestions([dict(pair, misheard="សុខ្")])), [])
        self.assertEqual(list(suggestions([dict(pair, misheard="សុខា")])), [])

    def test_private_and_exclusive(self):
        with TemporaryDirectory() as folder:
            source, target = Path(folder)/"pairs.json", Path(folder)/"review.csv"
            source.write_text(json.dumps([{"term":"ABA","misheard":"អេប៊ីអេ","count":3}]))
            self.assertEqual(export(source, target), 1)
            with target.open(encoding="utf-8") as stream:
                self.assertEqual(list(csv.reader(stream))[1][:2], ["ABA","អេប៊ីអេ"])
            if os.name == "posix":
                self.assertEqual(target.stat().st_mode & 0o077, 0)
            with self.assertRaises(FileExistsError):
                export(source, target)


if __name__ == "__main__":
    unittest.main()
