"""Private series summary. Outcome labels are declarations, never release evidence."""
from collections import Counter, defaultdict
import importlib.util
import json
from pathlib import Path
import re

from lay_usage import intervals, label

ROOT = Path(__file__).resolve().parents[1]
STATUSES = {"accepted", "reopened", "rejected", "pending"}
OUTCOME_FIELDS = {"class", "status", "returns", "reinvestigations"}
OUTCOME_LABEL = re.compile(r"[a-z][a-z0-9_-]{0,39}")


def _unique(items):
    values = dict(items)
    if len(values) != len(items):
        raise ValueError("duplicate outcome key")
    return values


def _outcomes(path, tasks):
    """An optional cause slug links TDs with the same independently verified cause."""
    if path is None:
        return {}
    rows = json.loads(path.read_text(), object_pairs_hook=_unique)
    if not isinstance(rows, dict) or set(rows) - tasks:
        raise ValueError("outcome outside observed TD series")
    for item in rows.values():
        if (not isinstance(item, dict) or item.keys() - {"cause"} != OUTCOME_FIELDS
                or not isinstance(item["class"], str)
                or not OUTCOME_LABEL.fullmatch(item["class"])
                or not isinstance(item["status"], str) or item["status"] not in STATUSES
                or any(type(item[k]) is not int or item[k] < 0 for k in ("returns", "reinvestigations"))):
            raise ValueError("expected class, status, nonnegative returns and reinvestigations")
        if "cause" in item and (not isinstance(item["cause"], str)
                                or not OUTCOME_LABEL.fullmatch(item["cause"])):
            raise ValueError("expected cause as a lowercase label")
    return rows


def _checks(runs):
    if not runs:
        return None
    # Reuse the canonical verifier. Do not equate copied result files with separate runs.
    spec = importlib.util.spec_from_file_location("dev_check", ROOT / "scripts/dev-check.py")
    dev = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(dev)
    identities = set()
    counts = Counter()
    for path in runs:
        dev.verified_run(path, ROOT)
        transport = json.loads((path / "transport.json").read_text())
        key = (transport["remote"], transport["remote_run"])
        if not all(isinstance(s, str) and s for s in key) or key in identities:
            raise ValueError("missing or duplicate worker identity")
        identities.add(key)
        stats = json.loads((path / "RESULT.json").read_text())["tests"]
        counts.update({k: stats[k] for k in ("selected", "executed", "reused")})
    return dict(counts, runs=len(identities), reuse_percent=round(100 * counts["reused"] / counts["selected"], 2))


def _quality(declared, gaps, priced, per_task, warnings):
    classes = defaultdict(Counter)
    cause_of = {td: item.get("cause", td) for td, item in declared.items()}
    members = defaultdict(list)
    for td, item in declared.items():
        members[cause_of[td]].append(td)
        group = classes[item["class"]]
        group[item["status"]] += 1
        group["returns"] += item["returns"]
        group["reinvestigations"] += item["reinvestigations"]
        if item["status"] == "accepted" and item["returns"] == 0:
            group["accepted_first_time"] += 1
    causes = {}
    uncertain_acceptance = set()
    for cause, tasks in members.items():
        kinds = {declared[td]["class"] for td in tasks}
        statuses = {declared[td]["status"] for td in tasks}
        kind = next(iter(kinds)) if len(kinds) == 1 else None
        has_acceptance = "accepted" in statuses
        open_sibling = has_acceptance and bool(statuses & {"reopened", "pending"})
        if kind is None:
            warnings.add("conflicting_cause_classes")
        if open_sibling:
            warnings.add("ambiguous_cause_status")
        if kind is None or open_sibling:
            uncertain_acceptance.update(kinds)
        accepted = None
        if kind is not None and not open_sibling and not gaps:
            accepted = has_acceptance and kind != "release"
            classes[kind]["accepted_causes"] += accepted
        causes[cause] = {"tasks": sorted(tasks), "class": kind, "accepted": accepted,
                         "credits": None}

    # Charge each interval once at each level that has a unique owner.
    mixed_classes, mixed_causes = set(), set()
    cause_credits = Counter()
    if priced and not gaps:
        for name, counts in per_task.items():
            if name == "unassigned" or "credits" not in counts:
                continue
            tasks = name.split("+")
            kinds = {declared[td]["class"] for td in tasks}
            owners = {cause_of[td] for td in tasks}
            if len(kinds) == 1:
                classes[kinds.pop()]["credits"] += counts["credits"]
            else:
                mixed_classes.update(kinds)
            if len(owners) == 1:
                cause_credits[owners.pop()] += counts["credits"]
            else:
                mixed_causes.update(owners)
    for cause, row in causes.items():
        if row["class"] is not None and cause not in mixed_causes:
            row["credits"] = cause_credits.get(cause)
    for name, group in classes.items():
        if name in mixed_classes:
            group.pop("credits", None)
        accepted = None if gaps or name in uncertain_acceptance else group["accepted_causes"]
        group["accepted_causes"] = accepted
        group["credits_per_accepted"] = group["credits"] / accepted if "credits" in group and accepted else None
    if mixed_classes:
        warnings.add("shared_class_cost_unknown")
    if mixed_causes:
        warnings.add("shared_cause_cost_unknown")
    return dict(classes), causes


def summary(usage, ledger, outcomes, runs):
    times, labels = intervals(ledger)
    seconds = Counter()
    for name, start, end in zip(labels, times, times[1:]):
        seconds[name] += (end - start).total_seconds()
    known = {td for name in labels[:-1] if name not in ("unassigned", "pause")
             for td in label(name).split("+")}
    pricing = usage.get("pricing")
    priced = bool(pricing and pricing["complete"] and usage["complete"])
    warnings = set(usage["warnings"] + (pricing["warnings"] if pricing else []))
    per_task = defaultdict(Counter)
    roles = defaultdict(Counter)
    for key, counts in usage["rows"].items():
        role, name = key.split("/", 1)
        if name != "unassigned":
            known.update(label(name).split("+"))
        if counts["calls"] is None:
            for bucket in (roles[role], per_task[name]):
                bucket["compactions"] += counts["compactions"]
            continue
        for bucket in (roles[role], per_task[name]):
            bucket.update(counts)
            if priced:
                bucket["credits"] += sum(row["credits"] for row in usage["models"][key].values())
    declared = _outcomes(outcomes, known)
    gaps = sorted(known - declared.keys())
    classes, causes = _quality(declared, gaps, priced, per_task, warnings)
    outcomes_complete = not gaps if outcomes is not None else None
    return dict(scope="observed_series_only", outcomes_complete=outcomes_complete,
                complete=usage["complete"] and (not pricing or priced) and outcomes_complete is not False,
                warnings=sorted(warnings), total=usage["total"], roles=dict(roles),
                pricing=pricing, main_context=usage.get("main_context"),
                time_seconds={key: round(v, 3) for key, v in seconds.items()},
                by_task=dict(per_task), missing_outcomes=gaps, declared_quality=classes, by_cause=causes,
                checks=_checks(runs))
