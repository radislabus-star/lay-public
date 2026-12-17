#!/usr/bin/env python3
"""Reproduce the two-letter reference and emit independent Space proof rows.

Run at the repo root with --reference or --rows, redirecting stdout to a file.
This uses only the dictionaries in the standard verification image. Never read
the user's protected words, actions or model state.
"""

import argparse
import hashlib
from pathlib import Path
import string
import sys


def load(path, digest=None):
    raw = Path(path).read_bytes()
    actual = hashlib.sha256(raw).hexdigest()
    if digest and digest != actual:
        raise ValueError(f"{path} differs from the frozen source")
    print(actual, path, file=sys.stderr)
    return {s.strip() for s in raw.decode().splitlines() if s.strip() and not s.startswith("#")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--reference", action="store_true")
    action.add_argument("--rows", action="store_true")
    args = parser.parse_args()
    words = load("/usr/share/dict/words",
                 "9e66281f7e51445eab6857488ff6e3d768afffadb7fb1adbef5e4617bee4a53b")
    hunspell = load("/usr/share/hunspell/en_US.dic",
                    "829a043cf078d1e80e886289a13823454977f442a239a859d2133ea61944aa60")
    words.update(line.partition("/")[0] for line in hunspell)
    folded = {word.lower() for word in words}
    if args.reference:
        # Row = first letter a..z, column = second letter a..z.
        alphabet = string.ascii_lowercase
        for a in alphabet:
            print("".join("L" if a+b in words else "C" if a+b in folded else "." for b in alphabet))
        return

    technical = load("data/lexicon/common_en_technical.txt")
    short = load("data/lexicon/ru_short_function.txt")
    keys = str.maketrans("йцукенгшщзфывапролдячсмить", "qwertyuiopasdfghjklzxcvbnm")
    print("#lay-v27-exact-layout-oracle-rows-v1")
    print("#class\toperation\tinput\ttarget\texpected\tprofile\tdecoder\tactive\treplace\tswitch\tcontext\tsnapshot")
    for ru in sorted(w for w in short if len(w) == 2):
        us = ru.translate(keys)
        for context in ("first", "ru", "ascii", "punct"):
            for form in (str.lower, str.title, str.upper):
                block = (us in technical or us in words or form is str.upper or
                         (us in folded and (context in ("ascii", "punct") or form is not str.lower)))
                print("short_case_v1", "certificate", form(us), form(ru),
                      "no_apply" if block else "apply", "us_qwerty", "us",
                      1, 1, 1, context, "current", sep="\t")


if __name__ == "__main__":
    main()
