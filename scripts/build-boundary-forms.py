"""Reproduce the exact, case-tagged technical noun inventory from Russian Wiktionary."""

import argparse
import gzip
import hashlib
import json
import re
from pathlib import Path


SOURCE_SHA256 = "27f3424d94d37a7103b7704e265b3e6bc1f39909cfe5903b855886ad5c2226e9"
TOPIC = "Термины информатики и компьютерных технологий/ru"
WORD = re.compile("[а-яё]{4,}")
CASES = {"nominative", "genitive", "dative", "accusative", "instrumental", "prepositional"}


def paradigm(entry):
    if (entry.get("lang_code") != "ru" or entry.get("pos") != "noun"
            or "inanimate" not in entry.get("tags", [])):
        return set()
    categories = set(entry.get("categories", []))
    for sense in entry.get("senses", []):
        categories.update(sense.get("categories", []))
    lemma = entry["word"]
    if TOPIC not in categories or not WORD.fullmatch(lemma):
        return set()
    found = {"nominative"}
    words = {lemma}
    for item in entry.get("forms", []):
        tags = set(item.get("tags", []))
        form = item["form"].replace("\u0301", "")
        if "singular" in tags and len(tags) == 2 and tags & CASES and WORD.fullmatch(form):
            found.update(tags & CASES)
            words.add(form)
    return words if found == CASES else set()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.archive.open("rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != SOURCE_SHA256:
            parser.error("unrecognized compressed Wiktextract snapshot")
    words, lemmas = set(), set()
    marker = TOPIC.encode()
    with gzip.open(args.archive) as source:
        for line in source:
            if marker not in line:
                continue
            entry = json.loads(line)
            forms = paradigm(entry)
            if forms:
                lemmas.add(entry["word"])
                words.update(forms)
    if not words:
        parser.error("no complete paradigms")
    words |= {surface.replace("ё", "е") for surface in words if "ё" in surface}
    args.output.write_text(
        "# Russian Wiktionary contributors via Wiktextract, CC BY-SA 4.0. See README.md.\n"
        + "\n".join(sorted(words)) + "\n", encoding="utf-8"
    )
    print(f"lemmas={len(lemmas)} surfaces={len(words)}")


if __name__ == "__main__":
    main()
