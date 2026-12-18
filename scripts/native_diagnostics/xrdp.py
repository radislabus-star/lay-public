"""Offline triage of private XRDP actors. Never promotes a recorded result."""
import ast
import base64
import collections
import gzip
import io
import json
from pathlib import Path
import re
import sys
import zlib

from .receipts import MAX_BYTES, STATUSES, read_json, require, safe_label, sha

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/manual"))
import browser_ime_kde_layout as observer


def _events(encoded, budget):
    raw = base64.b64decode(encoded, validate=True)
    with gzip.GzipFile(fileobj=io.BytesIO(raw)) as stream:
        data = stream.read(budget + 1)
    require(len(data) <= budget, "expanded traces exceed limit")
    events = [json.loads(line) for line in data.splitlines() if line.strip()]
    require(all(isinstance(e, dict) and isinstance(e.get("kind"), str) for e in events),
            "invalid event")
    return events, len(data)


def _log(path):
    require(path.stat().st_size <= MAX_BYTES, "log exceeds limit")
    rows, traces, ends, clients = [], {}, [], []
    budget = MAX_BYTES
    with path.open("rb") as stream:
        for line in stream:
            if line.startswith(b"RDPSRC "):
                clients.append(int(line.split(maxsplit=1)[1]))
            elif line.startswith(b"RESULT "):
                rows.append(json.loads(line[7:]))
            elif line.startswith(b"LAY END "):
                ends.append(line.decode().strip())
            elif line.startswith(b"QA-EVENTS "):
                _, number, payload = line.split()
                number = int(number)
                require(0 < number <= len(rows) and number not in traces, "unpaired trace")
                try:
                    traces[number], used = _events(payload, budget)
                except (EOFError, zlib.error, gzip.BadGzipFile) as error:
                    raise ValueError("invalid compressed trace") from error
                budget -= used
    require(len(clients) == 1 and clients[0] > 1, "missing or ambiguous XRDP device")
    return rows, traces, ends, None


def _load(path):
    if path.suffix != ".json":
        return _log(path)
    data = read_json(path)
    require(isinstance(data, dict) and isinstance(data.get("counts"), dict), "missing XRDP counts")
    if isinstance(data.get("cases"), list):
        require(isinstance(data.get("sha256"), dict) and isinstance(data.get("ends"), list),
                "missing XRDP proof metadata")
        return data["cases"], {}, data["ends"], data["counts"]
    groups = data.get("groups")
    require(isinstance(groups, dict) and groups, "unsupported XRDP summary")
    rows = []
    for group in groups.values():
        require(isinstance(group, dict) and sha(group.get("log_sha256"))
                and isinstance(group.get("rows"), list), "invalid XRDP group")
        rows.extend(group["rows"])
    return rows, {}, [], data["counts"]


def _first(row, events):
    """Report observable disagreement. Without a trusted trace the cause is unknown."""
    phase = safe_label(row.get("phase", "unknown"))
    if row["status"] == "BLOCKED":
        return "OBSERVATION_BLOCKED", phase, "complete observation", "blocked"
    if not events or row.get("native_trace_complete") is not True:
        return "UNKNOWN", phase, "complete trace", "missing"
    if row.get("name") == "probe-eight":
        try:
            receipts = list(observer._gesture_routes(events))
            count = len(row["releases"])
            if not (1 <= count <= 8 and len(receipts) == count == len(row["gesture_starts"])):
                raise ValueError("unpaired gesture")
            for i, receipt in enumerate(receipts):
                observer._route(receipt, "ru" if i % 2 else "us")
            phase = f"gesture-{count}"
        except (ValueError, KeyError, TypeError, IndexError, AssertionError, AttributeError):
            return "UNKNOWN", phase, "paired probes", "incomplete"
    if row.get("name") == "rapid-eight":
        try:
            observed = row["observations"]
            targets = row["matched_targets"]
            gestures = list(observer._gesture_routes(events))
            layouts = row["before_probe"][0][0]
            starts, releases = row["gesture_starts"], row["releases"]
            if not all(len(sequence) == 8 for sequence in (observed, targets, gestures, starts, releases)):
                raise ValueError("partial burst")
            legacy = row.get("error") == repr(observed)
            for i, (state, target, gesture) in enumerate(zip(observed, targets, gestures)):
                step = f"gesture-{i + 1}"
                if state.get("focused") is not True:
                    return "FOCUS_UNCONFIRMED", step, "focused", "unknown"
                if state["text"] != target["text"]:
                    return "FIELD_MISMATCH", step, "target", "different"
                if ("caret" in state and state["caret"] != len(state["text"])) or state.get("selection"):
                    return "CARET_MISMATCH", step, "end without selection", "different"
                layout = "ru" if i % 2 else "us"
                route = observer._route(gesture, layout)
                if layouts.count(layout) != 1 or state["mode"][0] != str(layouts.index(layout)):
                    return "GROUP_MISMATCH", step, layout, "different"
                if not starts[i] < releases[i] < state["ts"] or (i < 7 and state["ts"] >= starts[i + 1]):
                    return "UNKNOWN", step, "paired timing", "incomplete"
                legacy &= (route == "ime_active_composition" and state["mode"][1] == "lay-ime-ru"
                           and "caret" not in state and "selection" not in state)
            # Old actors asserted the engine using the entire observation list.
            # No claim about caret or mode acceptance in this diagnostic.
            if legacy and row["word"] == "active":
                return "CHECK_ENGINE_EXPECTATION", "gesture-1", "retain composing engine", "retained"
        except (ValueError, KeyError, TypeError, IndexError, AssertionError, AttributeError):
            return "UNKNOWN", phase, "paired gesture", "incomplete"
    expected, actual = row.get("expected"), row.get("observed_at_failure", row.get("actual"))
    error = row.get("error")
    if not expected and isinstance(error, str) and error.startswith("{'expected':") and len(error) <= 8192:
        try:
            old = ast.literal_eval(error)
            expected, actual = old["expected"], old["actual"]
        except (ValueError, SyntaxError, TypeError, KeyError, RecursionError):
            pass
    if isinstance(expected, str) and isinstance(actual, dict):
        text = actual.get("raw_text", actual.get("text"))
        if isinstance(text, str) and text != expected:
            return "FIELD_MISMATCH", phase, "target", "different"
    return "UNKNOWN", phase, "verified transition", "unresolved"


def report(path):
    rows, traces, ends, declared = _load(path)
    require(rows, "no XRDP rows")
    observed = collections.Counter()
    groups = {}
    warnings = ["DIAGNOSTIC_ONLY_ORIGINAL_VERDICTS_RETAINED"]
    if ends:
        require(len(ends) == 1 and isinstance(ends[0], str), "multiple XRDP endings")
        match = re.fullmatch(r"LAY END (\d+) (\d+) \[\]", ends[0])
        require(match and int(match[1]) == len(rows) <= int(match[2]), "inconsistent end or held keys")
        observed["NOT_TESTED"] += int(match[2]) - len(rows)
    else:
        warnings.append("MISSING_END_UNKNOWN_COVERAGE")
    gaps = 0
    for i, row in enumerate(rows, 1):
        require(isinstance(row, dict) and row.get("status") in STATUSES, "invalid XRDP row")
        status = row["status"]
        observed[status] += 1
        gaps += not traces.get(i) or row.get("native_trace_complete") is not True
        if status not in ("BLOCKED", "FAIL"):
            continue
        assertion, phase, expected, actual = _first(row, traces.get(i))
        key = status, assertion, phase, expected, actual
        if key not in groups:
            groups[key] = dict(status=status, assertion=assertion, phase=phase, expected=expected,
                               actual=actual, first_row=i, field=safe_label(row.get("field")),
                               scenario=safe_label(row.get("name", row.get("case"))), count=0)
        groups[key]["count"] += 1
    counts = {s: observed[s] for s in STATUSES}
    if declared is not None:
        require(set(declared) <= set(STATUSES) and all(type(v) is int for v in declared.values())
                and all(declared.get(k, 0) == v for k, v in counts.items()), "counts disagree with rows")
    if gaps:
        warnings.append("UNKNOWN_TRACE_ROWS=" + str(gaps))
    if counts["NOT_TESTED"]:
        warnings.append("INCOMPLETE_MATRIX")
    return dict(schema="lay.xrdp.diagnostic.v1", coverage={"rows": len(rows),
                "expected": sum(counts.values()) if ends else None}, counts=counts, warnings=warnings,
                causal_evidence="REQUIRES_REVIEW", rapid_timing=None, source=str(path),
                groups=list(groups.values()))
