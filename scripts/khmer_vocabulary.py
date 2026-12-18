"""Build a reviewable SOOR vocabulary CSV from user-supplied correction pairs."""
import argparse
import csv
import json
import os
from pathlib import Path
import re
import unicodedata
from collections import Counter, defaultdict

HEADER = ["Term (required)", "Sounds like", "Long form of the term (for acronyms)", "Definition and context"]
KHMER = re.compile(r"[\u1780-\u17b3][\u1780-\u17d3\u17dd]{1,63}")
TERM = re.compile(r"[A-Za-z][A-Za-z0-9.+-]*(?: [A-Za-z0-9][A-Za-z0-9.+-]*){0,2}")


KHMER_WORD = re.compile(r"[\u1780-\u17b3][\u1780-\u17d3\u17dd]*")
LATIN_WORD = re.compile(r"[A-Za-z0-9][A-Za-z0-9.+-]*")


def valid_term(term):
    if not 2 <= len(term) <= 64:
        return False
    if TERM.fullmatch(term):
        return True
    words = term.split(" ")
    return (len(words) <= 3 and not term[0].isdigit()
            and any(KHMER_WORD.fullmatch(w) for w in words)
            and all((KHMER_WORD.fullmatch(w) and not w.endswith("\u17d2"))
                    or LATIN_WORD.fullmatch(w) for w in words))


def suggestions(rows):
    """Require two observations and reject every ambiguous spelling."""
    if not isinstance(rows, list) or len(rows) > 10000:
        raise ValueError("Expected at most 10000 correction pairs")
    counts = defaultdict(Counter)
    protected = set()
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError("Expected a correction object")
        term, heard, count = row.get("term"), row.get("misheard"), row.get("count", 1)
        if not isinstance(term, str) or not isinstance(heard, str) or type(count) is not int or count < 1:
            raise ValueError("Expected term, misheard and optional positive integer count")
        alias = unicodedata.normalize("NFC", heard.replace(" ", "").replace("\u200b", ""))
        term = unicodedata.normalize("NFC", term)
        if not valid_term(term):
            continue
        protected.add(term.replace(" ", ""))
        if KHMER.fullmatch(alias) and not alias.endswith("\u17d2"):
            counts[alias][term] += count
    for alias, terms in sorted(counts.items()):
        if len(terms) == 1 and alias not in protected:
            term, count = terms.most_common(1)[0]
            if count >= 2:
                yield [term, alias, "", f"{count} corrections"]


def export(source, target):
    with source.open("rb") as stream:
        data = stream.read(1024 * 1024 + 1)
    if len(data) > 1024 * 1024:
        raise ValueError("Input exceeds 1 MiB")
    rows = list(suggestions(json.loads(data)))
    with open(target, "x", encoding="utf-8", newline="",
              opener=lambda path, flags: os.open(path, flags, 0o600)) as output:
        writer = csv.writer(output)
        writer.writerow(HEADER)
        writer.writerows(rows)
    return len(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corrections", type=Path)
    parser.add_argument("review_csv", type=Path)
    args = parser.parse_args()
    try:
        print(f"{export(args.corrections, args.review_csv)} suggestions ready for review")
    except (OSError, ValueError):
        parser.error("Check the correction file and choose a new writable output path")
