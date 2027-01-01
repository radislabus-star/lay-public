#!/usr/bin/env python3
"""Build a sparse genitive-plural support set with a singular veto for TD-666."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREDICTION = HERE.parents[2] / "data/prediction"
EXCLUSIONS = HERE / "continuation_exclusions.sha256"


def sentences(text):
    rows = []
    for line in text.splitlines():
        if not line:
            if rows:
                yield rows
                rows = []
        elif line.partition("\t")[0].isdigit():
            row = line.split("\t")
            if len(row) != 10:
                raise ValueError("Malformed integer CoNLL-U row")
            rows.append(row)
    if rows:
        yield rows


def signature(rows):
    words = "\x1f".join(row[1].casefold() for row in rows)
    return hashlib.sha256(words.encode()).hexdigest()


def train(rows, known, seen):
    key = signature(rows)
    if key in seen or int.from_bytes(bytes.fromhex(key[:8]), "little") % 10 == 0:
        return False
    seen.add(key)
    return key not in known


def relations(rows):
    for head, child in zip(rows, rows[1:]):
        if not (head[3] == child[3] == "NOUN" and head[0] == child[6] and child[7] == "nmod"):
            continue
        if any("Typo=Yes" in row[5] or "CorrectForm=" in row[9] for row in (head, child)):
            continue
        feats = child[5].split("|")
        if "Case=Gen" not in feats or ("Number=Plur" in feats) == ("Number=Sing" in feats):
            continue
        if "_" in (head[1], head[2], child[2]):
            continue
        yield head[1].casefold(), head[2].casefold(), child[2].casefold(), "Number=Plur" in feats


def governed_number_observed(plural, n, population_plural, population):
    # Reject marked scarcity relative to the overall number distribution.
    # This two-standard-deviation heuristic uses exact integer arithmetic.
    deficit = n * population_plural - plural * population
    return deficit <= 0 or deficit**2 <= 4 * n * population_plural * (population - population_plural)


def count_genitives(rows, counts):
    for row in rows:
        if row[3] != "NOUN" or row[2] == "_" or "CorrectForm=" in row[9]:
            continue
        feats = row[5].split("|")
        if "Case=Gen" not in feats or "Typo=Yes" in feats:
            continue
        if ("Number=Plur" in feats) != ("Number=Sing" in feats):
            counts[row[2].casefold()]["Number=Plur" in feats] += 1


def compile_keys(relations_in, genitives):
    # Each role needs plural evidence across distinct partner LEMMAS.
    # Marginal evidence alone cannot overrule an attested singular relation.
    forms = defaultdict(set)
    singular = set()
    head_total = Counter()
    head_plural = Counter()
    partners = defaultdict(set)
    for surface, governor, dependent, plural in relations_in:
        head_total[surface] += 1
        forms[surface].add(governor)
        if plural:
            head_plural[surface] += 1
            partners[(b"G", surface)].add(dependent)
            partners[(b"D", dependent)].add(governor)
        else:
            singular.add((governor, dependent))
    gen_total = sum(sum(c.values()) for c in genitives.values())
    gen_plural = sum(c[True] for c in genitives.values())
    total, pl = sum(head_total.values()), sum(head_plural.values())
    keys = []
    counts = Counter()
    governors, dependents = set(), set()
    for (role, word), distinct in partners.items():
        if len(distinct) < 2:
            continue
        if role == b"G":
            if not governed_number_observed(head_plural[word], head_total[word], pl, total):
                continue
            if len(forms[word]) != 1:
                continue
            lemma = next(iter(forms[word]))
            governors.add(lemma)
            data = word.encode() + b"\0" + lemma.encode()
        else:
            observed = genitives.get(word)
            if not observed or not governed_number_observed(
                observed[True], sum(observed.values()), gen_plural, gen_total
            ):
                continue
            dependents.add(word)
            data = word.encode()
        keys.append(hashlib.sha256(role + b"\0" + data).digest())
        counts[role.decode()] += 1
    # Keep only reachable vetoes. A pair can never add a proposal.
    for governor, dependent in singular:
        if governor in governors and dependent in dependents:
            pair = b"S\0" + governor.encode() + b"\0" + dependent.encode()
            keys.append(hashlib.sha256(pair).digest())
            counts["S"] += 1
    if len(set(keys)) != len(keys):
        raise ValueError("Duplicate role digest")
    stats = dict(counts, relations=total, plural=pl, genitives=gen_total, genitive_plural=gen_plural)
    return b"".join(sorted(keys)), stats


def build(base, inputs, known):
    seen = set()
    genitives = defaultdict(Counter)

    def training():
        for name, checksum in sorted(inputs.items()):
            if Path(name).name != name or "-ud-train" not in name:
                raise ValueError("Expected a training partition")
            data = (base / name).read_bytes()
            if hashlib.sha256(data).hexdigest() != checksum:
                raise ValueError(f"{name} checksum mismatch")
            for rows in sentences(data.decode()):
                if train(rows, known, seen):
                    count_genitives(rows, genitives)
                    yield from relations(rows)

    payload, stats = compile_keys(training(), genitives)
    if not known <= seen:
        raise ValueError("Exclusions do not match the training partition")
    return payload, dict(stats, sentences=len(seen - known), excluded=len(known))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("train", type=Path, help="directory with the six pinned CoNLL-U files")
    parser.add_argument("output", type=Path, help="new file, never overwritten")
    args = parser.parse_args()
    inputs = json.loads((PREDICTION / "ru-v1.json").read_text())["inputs"]["ud"]
    exclusions = EXCLUSIONS.read_bytes()
    if hashlib.sha256(exclusions).hexdigest() != "68020a366d5a2c2c13466dd63bed96fa337276bc42d82f1ebaee1bdcd64fb5d1":
        raise ValueError("Incorrect overlap exclusions")
    payload, stats = build(args.train, inputs, set(exclusions.decode().splitlines()))
    if len(inputs) != 6 or not stats.get("G") or not stats.get("D") or not stats.get("S"):
        raise ValueError("Missing partition or role")
    with args.output.open("xb") as file:
        file.write(payload)
    print(json.dumps(dict(stats, size=len(payload), sha256=hashlib.sha256(payload).hexdigest()), sort_keys=True))


if __name__ == "__main__":
    main()
