"""Private series summary. Outcome labels are declarations, never release evidence."""
from collections import Counter, defaultdict
import importlib.util
import json
from pathlib import Path
import re

from lay_usage import intervals, label

ROOT = Path(__file__).resolve().parents[1]
STATUSES = {"accepted", "reopened", "rejected", "pending"}


def _unique(items):
    values = dict(items)
    if len(values) != len(items):
        raise ValueError("duplicate outcome key")
    return values


def _outcomes(path, tasks):
    if path is None:
        return {}
    rows = json.loads(path.read_text(), object_pairs_hook=_unique)
    if not isinstance(rows, dict) or set(rows) - tasks:
        raise ValueError("outcome outside observed TD series")
    for item in rows.values():
        if (not isinstance(item, dict) or set(item) != {"class", "status", "returns", "reinvestigations"}
                or not isinstance(item["class"], str)
                or not re.fullmatch(r"[a-z][a-z0-9_-]{0,39}", item["class"])
                or item["status"] not in STATUSES
                or any(type(item[k]) is not int or item[k] < 0 for k in ("returns", "reinvestigations"))):
            raise ValueError("expected class, status, nonnegative returns and reinvestigations")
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
    # A joint interval is charged once. Never divide it arbitrarily across classes.
    classes = defaultdict(Counter)
    for item in declared.values():
        group = classes[item["class"]]
        group[item["status"]] += 1
        group["returns"] += item["returns"]
        group["reinvestigations"] += item["reinvestigations"]
        if item["status"] == "accepted" and item["returns"] == 0:
            group["accepted_first_time"] += 1
    gaps = sorted(known - declared.keys())
    mixed = set()
    if priced and not gaps:
        for name, counts in per_task.items():
            if name == "unassigned" or "credits" not in counts:
                continue
            kinds = {declared[td]["class"] for td in name.split("+")}
            if len(kinds) == 1:
                classes[kinds.pop()]["credits"] += counts["credits"]
            else:
                mixed.update(kinds)
    for name, group in classes.items():
        # Include the cost of unsuccessful attempts and review, excluding unassigned time.
        if name in mixed:
            group.pop("credits", None)
        group["credits_per_accepted"] = (group["credits"] / group["accepted"]
            if "credits" in group and group["accepted"] and name != "release" else None)
    if mixed:
        warnings.add("shared_class_cost_unknown")
    outcomes_complete = not gaps if outcomes is not None else None
    return dict(scope="observed_series_only", outcomes_complete=outcomes_complete,
                complete=usage["complete"] and (not pricing or priced) and outcomes_complete is not False,
                warnings=sorted(warnings), total=usage["total"], roles=dict(roles),
                pricing=pricing, main_context=usage.get("main_context"),
                time_seconds={key: round(v, 3) for key, v in seconds.items()},
                by_task=dict(per_task), missing_outcomes=gaps, declared_quality=dict(classes),
                checks=_checks(runs))
