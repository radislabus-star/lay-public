#!/usr/bin/env python3
"""Measure open-word completion through the production gate on pinned UD splits.

Give the predictor only the preceding context and the literal prefix. Process
each (split, executable) in an independent, offline test home. This is a gate
benchmark, not an assessment of typing delay or rendering in an application.
"""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
from typing import NamedTuple
import math
import re
import subprocess
import sys

from package import DEFAULT, verified_v10_membership

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from test_lanes.execution import clean_environment, sandbox_command  # noqa: E402

EVALUATION = {
    "ru_gsd-ud-dev.conllu": "e3e3d4e8d1d7544e531b2b81ae64257efacc97f93276ce6d2ce52fd1de052fa2",
    "ru_gsd-ud-test.conllu": "f26e022329162a1c6306f76644d06f770f1572501755421165387137fe63138d",
    "ru_taiga-ud-dev.conllu": "91e8be6f74afd91623500d73954c5595db51a2eb3c7b0e02e38fb3b2508b1b6f",
    "ru_taiga-ud-test.conllu": "14183d7f002557e9e26b85e212dc54fe3f7929a7d72491615c50b9b3145e6278",
}
LETTERS = re.compile("[а-яё]+")
# Stable report labels allow comparison with historical summaries. Only a
# separate archived executable understands the original control argument.
CURRENT = 100
REFERENCE = 0


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sentences(path, expected):
    if digest(path) != expected:
        raise ValueError(f"unrecognized data {path.name}")
    tokens = []
    with path.open(encoding="utf-8") as file:
        for line in file:
            if not line.strip():
                if tokens:
                    yield tokens
                    tokens = []
                continue
            fields = line.rstrip("\n").split("\t")
            if fields[0].isdigit():
                tokens.append((fields[1].casefold(), fields[2].casefold(), fields[3], fields[5]))
    if tokens:
        yield tokens


def events(sentence):
    previous = []
    for form, lemma, pos, features in sentence:
        if LETTERS.fullmatch(form):
            yield tuple(previous), form, lemma, pos, features
            previous = [*previous[-2:], form]
        elif any(char in ".!?" for char in form):
            previous.clear()


def sentence_key(sentence):
    # Compare complete sentences without using tags or lemma annotations.
    return hashlib.sha256("\x1f".join(row[0] for row in sentence).encode()).digest()


def inventory(folder, manifest):
    seen, pairs, forms, lemmas = set(), set(), set(), set()
    for name, checksum in manifest["inputs"]["ud"].items():
        for sentence in sentences(folder / name, checksum):
            seen.add(sentence_key(sentence))
            for context, form, lemma, _, _ in events(sentence):
                forms.add(form)
                lemmas.add(lemma)
                if context:
                    pairs.add((context[-1], form))
    return seen, pairs, forms, lemmas


class Request(NamedTuple):
    context: str
    prefix: str
    target: str
    groups: tuple
    axes: tuple
    lemma: str
    role: str

    def labels(self):
        for axis in self.axes:
            yield axis, axis
            for group in self.groups:
                yield axis, axis + "/" + group
            if axis == "ending":
                yield axis, axis + "/hidden_" + str(len(self.target) - len(self.prefix))
                # Preserve actual intersections. Their counts cannot be inferred
                # from separate totals for part of speech and ambiguity.
                ambiguity = "ambiguous" if "ambiguous" in self.groups else "unambiguous"
                strata = [ambiguity]
                if "independent" in self.groups:
                    yield axis, axis + "/independent/" + ambiguity
                    strata.extend(("independent", "independent/" + ambiguity))
                for group in self.groups:
                    if group.startswith(("pos_", "verb/", "person/", "Pres/", "Fut/",
                                         "NOUN/", "ADJ/", "case/", "case_any")):
                        for stratum in strata:
                            yield axis, f"{axis}/{stratum}/{group}"


def cases(path, trained, endings=None, *, development=None, counted=None):
    seen, pairs, forms, lemmas = trained
    rows = []
    excluded = Counter()
    for sentence in sentences(path, EVALUATION[path.name]):
        key = sentence_key(sentence)
        if key in seen:
            excluded["train_sentence"] += 1
            continue
        excluded["used_sentence"] += 1
        independent = False
        if development is not None:
            # Retain the historical population. Count each unique test
            # sentence unseen in both training and development once, in
            # GSD-then-Taiga order, for a second, disjoint measurement.
            in_dev, repeated = key in development, key in counted
            independent = not in_dev and not repeated
            counted.add(key)
            excluded["dev_overlap"] += in_dev
            excluded["test_repeat"] += repeated
            excluded["independent"] += independent
        for context, form, lemma, pos, features in events(sentence):
            groups = ["pos_" + pos, "has_context" if context else "start"]
            if independent:
                groups.append("independent")
            if form not in forms:
                groups.append("unseen_form" if lemma in lemmas else "unseen_lemma")
            if context and (context[-1], form) not in pairs:
                groups.append("unseen_pair")
            if "ё" in form:
                groups.append("yo")
            if endings is not None:
                from schema import groups_for, reading, tail_masks
                masks, reason = tail_masks(form, lemma, pos, features, endings)
                excluded[reason] += 1
                excluded[reason + "/" + pos] += 1
                groups.extend(groups_for(pos, features))
                role = reading(pos, features)
            else:
                masks = {form[:k]: ["k" + str(k)] for k in (2, 3, 4) if k < len(form) <= 32}
                role = ""
            for prefix, axes in masks.items():
                labels = list(groups)
                if len(form) - len(prefix) > 16:
                    labels.append("outside_tail_limit")
                if "ending" in axes:
                    parses = {(base, tag) for base, tag, _ in endings(form)}
                    labels.append("unambiguous" if len(parses) == 1 else "ambiguous")
                rows.append(Request(" ".join(context), prefix, form, tuple(labels),
                                    tuple(axes), lemma, role))
    return rows, dict(excluded)


def sample(rows, count):
    if not count:
        return rows
    if len(rows) < count:
        raise ValueError("sample exceeds the available rows")
    # Keep duplicates and original order. Do not select by model response.
    return [rows[(2 * i + 1) * len(rows) // (2 * count)] for i in range(count)]


def quantiles(ns):
    series = sorted(ns)
    return {f"p{q}": series[math.ceil(q / 100 * len(series)) - 1] for q in (50, 95, 99)}


def run_probe(executable, label, rows, directory, v10, endings=None):
    directory.mkdir()
    sandbox = directory / "sandbox"
    environment = clean_environment(sandbox)
    message = "".join(f"{r.context}\t{r.prefix}\n" for r in rows)
    command = [str(executable)]
    if label == REFERENCE:
        command.append("0")
    run = subprocess.run(sandbox_command(command, sandbox),
                         env=environment, input=message, capture_output=True, text=True,
                         check=False, timeout=1800)
    if run.returncode:
        raise RuntimeError(f"probe failed ({run.returncode}) {run.stderr[-480:]}")
    profile = [json.loads(line[6:]) for line in run.stderr.splitlines() if line.startswith("probe ")]
    if len(profile) != 2 or profile[1]["count"] != len(rows):
        raise ValueError("missing probe receipt")
    if label == CURRENT:
        if profile[0].get("predictor") != "V10L22" or "share" in profile[0]:
            raise ValueError("the candidate must be a single-provider executable")
    elif label != REFERENCE or profile[0].get("share") != REFERENCE:
        raise ValueError("unexpected reference profile")
    if label == CURRENT and profile[1].get("model_sha256") != digest(DEFAULT):
        raise ValueError("the executable carries a different prediction package")
    details = {}
    timings, uncached = [], []
    counters = defaultdict(Counter)
    labels = bytearray()
    projections = hashlib.sha256()
    outputs = hashlib.sha256()
    endings_digest = hashlib.sha256()
    for request, line in zip(rows, run.stdout.splitlines(), strict=True):
        prefix, target = request.prefix, request.target
        ns, hit, producers, l11, v90, choices, *display = json.loads(line)
        if label == CURRENT and (producers or l11 or v90 or any(
                name != "V10L22Completion" for _, name in choices)):
            raise ValueError("unexpected producer in release")
        if label == REFERENCE and any(name in ("V10L22Completion", "JointWordCompletion")
                              for _, name in choices):
            raise ValueError("unexpected producer in original mode")
        candidates = [surface for surface, _ in choices]
        if len(set(candidates)) != len(choices) or len(choices) > 12:
            raise ValueError("duplicate or excess projected word")
        if not all(word.startswith(prefix) and 1 <= len(word) - len(prefix) <= 16
                   for word in candidates):
            raise ValueError("not a literal extension")
        timings.append(ns)
        if not hit:
            uncached.append(ns)
        # No personal history is present in the isolated benchmark.
        if label == CURRENT and any(not v10(word) for word in candidates):
            raise ValueError("completion outside the verified V10 inventory")
        rank = candidates.index(target) + 1 if target in candidates else 0
        labels.append(rank)
        outputs.update(json.dumps(choices, ensure_ascii=False).encode() + b"\n")
        stats = {"n": 1, "v10_known": v10(target),
                 "offered": bool(choices), "top1": rank == 1,
                 "top3": 0 < rank <= 3, "top12": rank != 0, "cache_hit": hit}
        if label == CURRENT:
            projected, = display
            selected = [s for s, _ in projected]
            if (selected[:1] != candidates[:1] or len(set(selected)) != len(selected)
                    or any(pair not in choices for pair in projected)):
                raise ValueError("unexpected fresh-frame projection")
            projections.update(json.dumps(projected, ensure_ascii=False).encode() + b"\n")
            stats.update(frame_top1=target in selected[:1], frame_top3=target in selected[:3],
                         frame_top12=target in selected, frame_changed=choices != projected)
        form_stats = None
        if "ending" in request.axes:
            from schema import form_outcome
            endings_digest.update(json.dumps(choices, ensure_ascii=False).encode() + b"\n")
            form_stats = {**stats, **form_outcome(target, request.lemma, request.role,
                                                prefix, candidates, endings)}
            form_stats["v10_with_lemma"] = stats["v10_known"] and form_stats["lemma_in_list"]
        for axis, key in request.labels():
            counters[key].update(form_stats if axis == "ending" else stats)
    details["profile"] = profile
    if label == CURRENT:
        details["frame_sha256"] = projections.hexdigest()
    details["outputs_sha256"] = outputs.hexdigest()
    details["inputs_sha256"] = hashlib.sha256(message.encode()).hexdigest()
    if endings is not None:
        details["ending_outputs_sha256"] = endings_digest.hexdigest()
    details["counts"] = dict(counters)
    details["rows"] = len(rows)
    if not timings or not uncached:
        raise ValueError("no measurements")
    details["ns"] = quantiles(timings)
    details["uncached_ns"] = quantiles(uncached)
    return details, labels


def paired_changes(rows, baseline, observed):
    """Compare the first answer at each identical masked position."""
    changes = defaultdict(Counter)
    for row, old, new in zip(rows, baseline, observed, strict=True):
        kind = ("gain" if new == 1 else "loss") if (old == 1) != (new == 1) else "same"
        for _, key in row.labels():
            changes[key][kind] += 1
    return changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--probe", type=Path, required=True)
    parser.add_argument("--train", type=Path, required=True)
    parser.add_argument("--gsd", type=Path, required=True)
    parser.add_argument("--taiga", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--per-split", type=int, default=0, help="even sample, 0 means all")
    parser.add_argument("--workers", type=int, default=1, help="parallel only for quality")
    parser.add_argument("--splits", nargs="+", choices=("dev", "test"), default=("dev",))
    parser.add_argument("--reference", type=Path,
                        help="optional separate archived measurement program; never shipped")
    parser.add_argument("--ending-dictionary", type=Path,
                        help="hide 1–4 letters and, separately, a changing tail from the pinned dictionary")
    contexts = parser.add_mutually_exclusive_group()
    contexts.add_argument("--without-context", action="store_true",
                          help="repeat the same positions and prefixes with no earlier words")
    contexts.add_argument("--paired-context", action="store_true",
                          help="measure the same predictor on matched rows with earlier words removed")
    args = parser.parse_args()
    if args.per_split < 0 or not 1 <= args.workers <= 16:
        parser.error("invalid sample or worker count")
    probe = args.probe.resolve(strict=True)
    executables = {}
    if args.reference:
        old_probe = args.reference.resolve(strict=True)
        if old_probe.samefile(probe) or digest(old_probe) == digest(probe):
            parser.error("reference must be a distinct archived executable")
        executables[REFERENCE] = old_probe
    executables[CURRENT] = probe
    output = args.output.resolve()
    output.mkdir(mode=0o700)
    manifest = json.loads(DEFAULT.with_suffix(".json").read_text())
    v10 = verified_v10_membership(DEFAULT.read_bytes(), manifest)
    report = {"probe_sha256": digest(probe), "model_sha256": manifest["payload"]["sha256"],
              "per_split": args.per_split, "workers": args.workers, "evaluation": EVALUATION,
              "serial_latency": args.workers == 1, "splits": args.splits, "sets": {}}
    if args.reference:
        report["reference_sha256"] = digest(old_probe)
    trained = inventory(args.train, manifest)
    endings = None
    if args.ending_dictionary:
        from schema import analyses_from

        endings = analyses_from(args.ending_dictionary, manifest["inputs"])
        report["mask"] = "last1..4+k3+opencorpora"
        report["dictionary"] = manifest["inputs"]["dictionary_hash_list_sha256"]
    if args.without_context:
        report["without_context"] = True
    if args.paired_context:
        report["paired_context"] = True
    def source(name):
        return (args.gsd if name.startswith("ru_gsd") else args.taiga) / name

    development = set()
    if "test" in args.splits:
        for name, checksum in EVALUATION.items():
            if name.endswith("-dev.conllu"):
                development.update(sentence_key(s) for s in sentences(source(name), checksum))
    counted = set()
    batches = {}
    for name in EVALUATION:
        label = name.split(".")[0]
        if label.rsplit("-", 1)[-1] not in args.splits:
            continue
        audit = {"development": development, "counted": counted} if label.endswith("-test") else {}
        rows, retained = cases(source(name), trained, endings, **audit)
        selected = sample(rows, args.per_split)
        # Bind the original ordered cohort before the context ablation.
        cohort = hashlib.sha256()
        for row in selected:
            cohort.update(json.dumps(row, ensure_ascii=False).encode() + b"\n")
        if args.without_context:
            selected = [row._replace(context="") for row in selected]
        batches[label] = selected
        report["sets"][label] = {"sentences": retained, "population": len(rows),
                                "cohort_sha256": cohort.hexdigest(),
                                "modes": {}, "changes_vs_0": {}}
    del trained
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        jobs = {(label, mode): pool.submit(run_probe, executable, mode, rows,
                                           output / f"{label}_{mode}", v10, endings)
                for label, rows in batches.items() for mode, executable in executables.items()}
        controls = {}
        if args.paired_context:
            for label, rows in batches.items():
                masked = [row._replace(context="") for row in rows]
                controls[label] = pool.submit(run_probe, probe, CURRENT, masked,
                                              output / f"{label}_plain", v10, endings)
        for label, rows in batches.items():
            group = report["sets"][label]
            reference = jobs[label, REFERENCE].result()[1] if args.reference else None
            for mode in executables:
                results, ranks = jobs[label, mode].result()
                group["modes"][mode] = results
                if mode == CURRENT and reference is not None:
                    group["changes_vs_0"][mode] = paired_changes(rows, reference, ranks)
                if mode == CURRENT and args.paired_context:
                    control, plain = controls[label].result()
                    if args.workers > 1:
                        control.pop("ns")
                        control.pop("uncached_ns")
                    group["no_context_modes"] = {mode: control}
                    group["changes_vs_no_context"] = {mode: paired_changes(rows, plain, ranks)}
                if args.workers > 1:
                    results.pop("ns")
                    results.pop("uncached_ns")
    if digest(probe) != report["probe_sha256"]:
        raise ValueError("probe changed during measurement")
    if args.reference and digest(executables[REFERENCE]) != report["reference_sha256"]:
        raise ValueError("reference changed during measurement")
    if digest(DEFAULT) != report["model_sha256"]:
        raise ValueError("package changed during measurement")
    (output / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    for label, group in report["sets"].items():
        label_key = "ending" if endings is not None else "k3"
        print(label, *[f"{'release' if mode == CURRENT else 'reference'} {label_key} {v['counts'].get(label_key, {}).get('top1', 0)}/{v['counts'].get(label_key, {}).get('n', 0)}"
                       for mode, v in group["modes"].items()])


if __name__ == "__main__":
    main()
