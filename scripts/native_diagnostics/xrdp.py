"""Offline triage of private XRDP actors. Never promotes a recorded result."""
import ast
import base64
import collections
import gzip
import io
import json
import math
from pathlib import Path
import re
import sys
import zlib

from .receipts import MAX_BYTES, STATUSES, require, safe_label, sha
from .route import _json as _strict_json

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
    spans = []
    budget = MAX_BYTES
    with path.open("rb") as stream:
        for line in stream:
            if line.startswith(b"RDPSRC "):
                clients.append(int(line.split(maxsplit=1)[1]))
            elif line.startswith(b"RESULT "):
                rows.append(json.loads(line[7:]))
            elif line.startswith(b"LAY END "):
                ends.append(line.decode().strip())
            elif line.startswith(b"LAY-SPAN "):
                _, category, start, end = line.decode().split()
                spans.append((category, float(start), float(end)))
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
    return rows, traces, ends, None, spans


def _load(path):
    if path.suffix != ".json":
        return (*_log(path), None)
    require(path.stat().st_size <= MAX_BYTES, "receipt exceeds 32 MiB")
    data = _strict_json(path.read_bytes())
    require(isinstance(data, dict) and isinstance(data.get("counts"), dict), "missing XRDP counts")
    # TD-272 private terminal captures used "results" and later "rows".
    if "results" in data or isinstance(data.get("rows"), list):
        require(len(data.keys() & {"results", "rows", "cases", "groups"}) == 1,
                "ambiguous terminal receipt")
        rows = data.get("results", data.get("rows"))
        require(sha(data.get("sha256")) and isinstance(rows, list) and len(rows) == 1
                and isinstance(rows[0], dict) and rows[0].get("name") == "DS04"
                and "typo" in rows[0], "invalid DS04 terminal receipt")
        finding = _ds04_pair(rows[0], data["sha256"], data.get("ds04_stages"))
        return rows, {}, [], data["counts"], [], finding
    if isinstance(data.get("cases"), list):
        require(isinstance(data.get("sha256"), dict) and isinstance(data.get("ends"), list),
                "missing XRDP proof metadata")
        return data["cases"], {}, data["ends"], data["counts"], [], None
    groups = data.get("groups")
    require(isinstance(groups, dict) and groups, "unsupported XRDP summary")
    rows = []
    for group in groups.values():
        require(isinstance(group, dict) and sha(group.get("log_sha256"))
                and isinstance(group.get("rows"), list), "invalid XRDP group")
        rows.extend(group["rows"])
    return rows, {}, [], data["counts"], [], None


def stage_times(rows, spans):
    """Union intervals within a single actor clock. Never add nested stages."""
    grouped = {k: [] for k in ("guard", "profile", "launch", "focus", "exercise",
                               "gesture", "observation", "cleanup")}
    expected, unknown_plan = 0, False
    sources = collections.Counter()

    def add(name, start, end):
        require(name in grouped and all(type(t) in (float, int) and math.isfinite(t)
                                        for t in (start, end)) and 0 <= start <= end,
                "invalid stage interval")
        grouped[name].append((start, end))
    for name, start, end in spans:
        add(name, start, end)
    for row in rows:
        for stage in ("focus", "exercise"):
            span = row.get(stage + "_span")
            if span is not None:
                require(isinstance(span, list) and len(span) == 2, "invalid actor span")
                add(stage, *span)
        starts, ends, steps = (row.get(k) if isinstance(row.get(k), list) else []
                               for k in ("gesture_starts", "releases", "steps"))
        burst = row.get("latencies_ms")
        planned = row.get("planned_gestures")
        if row.get("name") in {"probe-eight", "rapid-eight"}:
            planned = 8
        if type(planned) is int and planned > 0:
            expected += planned
        else:
            unknown_plan = True
        for i, (start, end) in enumerate(zip(starts, ends)):
            if not all(type(t) in (float, int) and math.isfinite(t) for t in (start, end)) or not 0 <= start <= end:
                continue
            add("gesture", start, end)
            if row.get("name") == "rapid-eight":
                ms = burst[i] if isinstance(burst, list) and i < len(burst) else None
                source = "mapped_dom_event"
            else:
                ms = steps[i].get("ms") if i < len(steps) and isinstance(steps[i], dict) else None
                source = "matched_field"
            if type(ms) in (float, int) and math.isfinite(ms) and ms >= 0:
                add("observation", end, end + ms / 1000)
                sources[source] += 1

    def duration(intervals):
        total = right = 0
        for start, end in sorted(intervals):
            total += max(0, end - max(start, right))
            right = max(right, end)
        return round(total * 1000, 3) if intervals else None
    return dict(stages_ms={k: duration(v) for k, v in grouped.items()},
                measured_union_ms=duration([span for values in grouped.values() for span in values]),
                stage_coverage=dict(rows=len(rows), focus=len(grouped["focus"]),
                                    exercise=len(grouped["exercise"]),
                                    expected_gestures=None if unknown_plan else expected or None,
                                    gestures=len(grouped["gesture"]), observations=len(grouped["observation"]),
                                    observation_sources=dict(sources)))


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
    expected, text = _observed_pair(row)
    if isinstance(expected, str) and isinstance(text, str) and text != expected:
        return "FIELD_MISMATCH", phase, "target", "different"
    return "UNKNOWN", phase, "verified transition", "unresolved"


def _observed_pair(row):
    expected, actual = row.get("expected"), row.get("observed_at_failure", row.get("actual"))
    error = row.get("error")
    if not expected and isinstance(error, str) and error.startswith("{'expected':") and len(error) <= 8192:
        try:
            old = ast.literal_eval(error)
            expected, actual = old["expected"], old["actual"]
        except (ValueError, SyntaxError, TypeError, KeyError, RecursionError):
            pass
    return expected, actual.get("raw_text", actual.get("text")) if isinstance(actual, dict) else None


def _field_markers(row, events):
    """Lengths only. A surrounding-text sample is an observation, never a causal verdict."""
    expected, value = _observed_pair(row)
    marks = {"expected_chars": len(expected) if isinstance(expected, str) else None,
             "observed_chars": len(value) if isinstance(value, str) else None}
    if not events or row.get("native_trace_complete") is not True:
        return marks
    # Do not mistake a prefix seen during typing for a later deletion. Keep
    # only snapshots between the final two recorded manual responses.
    stops = [i for i, event in enumerate(events) if event["kind"] == "ibus_manual_toggle_rpc"]
    if len(stops) >= 2:
        marks["between_last_two_replies"] = [
            [i + 1, event["text_chars"], event["cursor_pos"]]
            for i, event in enumerate(events) if stops[-2] < i < stops[-1]
            and event["kind"] == "ibus_surrounding_text"
            and all(type(event.get(k)) is int and event[k] >= 0 for k in ("text_chars", "cursor_pos"))]
    return marks


def _ds04_line(step, count, status):
    """Summarize one line's counters without inferring visible intermediate text."""
    events = step.get("events")
    if not isinstance(events, dict):
        events = {}
    authorized = events.get("ibus_space_autocorrect///authorized", 0)
    rank_skip = events.get("ibus_space_autocorrect/rank//full_no_apply", 0)
    undo_events = events.get("double_shift_auto_undo", 0) if events else None
    if type(undo_events) is not int or undo_events < 0:
        undo_events = None

    expected, actual = step.get("expected"), step.get("text")
    final_matches = None
    if isinstance(expected, str) and expected and isinstance(actual, str):
        final_matches = actual == expected
    mode = step.get("mode")
    mode_matches = None
    if isinstance(mode, list) and len(mode) == count and all(
        isinstance(sample, list) and len(sample) == 2
        and all(isinstance(value, str) for value in sample) for sample in mode
    ):
        mode_matches = all(sample == ["1", "lay-ime-ru"] for sample in mode)

    # A rank skip can describe an earlier word. The counters have no ordering.
    if (type(rank_skip) is int and rank_skip > 0 and type(authorized) is int and authorized == 0
            and not (count == 0 and final_matches)):
        finding = "MISSING_INITIAL_CORRECTION"
    elif (type(authorized) is not int or authorized != 1 or type(rank_skip) is not int
          or rank_skip != 0 or undo_events is None or final_matches is None):
        finding = "MISSING_EVIDENCE"
    elif status == "PASS" and count == 2 and undo_events == 0 and final_matches:
        finding = "MISSING_INTERMEDIATE_TRANSITION"
    elif mode_matches is None:
        finding = "MISSING_EVIDENCE"
    elif undo_events == count and mode_matches and final_matches:
        finding = "EVENTS_CONSISTENT"
    else:
        finding = "INCONSISTENT_EVIDENCE"
    return dict(count=count, finding=finding, undo_events=undo_events,
                final_matches=final_matches, ru_mode_preserved=mode_matches if count else None)


def _ds04_pair(row, digest, stages):
    """Match one fresh 0/1 or 0/2 Bash trial. Keep replies and frames independent."""
    steps = row.get("steps")
    if not isinstance(steps, list) or len(steps) != 2 or not all(isinstance(s, dict) for s in steps):
        return ["DS04_INCOMPLETE_TRIAL"]
    start, last = steps
    turns = last.get("count")
    if (type(start.get("count")) is not int or start["count"] != 0
            or type(turns) is not int or turns not in (1, 2)):
        return ["DS04_INCOMPLETE_TRIAL"]

    # Compare each line with its own trace scope. Totals alone cannot
    # identify the turn that failed, even when the last word looks right.
    issues = []
    for step in steps:
        events = step.get("events")
        if not isinstance(events, dict):
            issues.append("DS04_MISSING_EVIDENCE")
            continue
        rpc = {k: v for k, v in events.items() if k.startswith("ibus_manual_toggle_rpc/")}
        if any(type(n) is not int or n < 0 for n in rpc.values()):
            issues.append("DS04_MISSING_EVIDENCE")
        elif any(n and k != "ibus_manual_toggle_rpc/complete//1" for k, n in rpc.items()):
            issues.append("DS04_RPC_CONFLICT")
        elif rpc.get("ibus_manual_toggle_rpc/complete//1", 0) != step["count"]:
            issues.append("DS04_RPC_COUNT_MISMATCH")
        line = _ds04_line(step, step["count"], row.get("status"))
        if line["finding"] != "EVENTS_CONSISTENT":
            issues.append("DS04_" + line["finding"])

    typo, initial = row.get("typo"), start.get("text")
    if (not isinstance(typo, str) or not typo.isalpha() or not isinstance(initial, str)
            or not initial.endswith(" ") or not initial[:-1].isalpha() or typo == initial[:-1]):
        return issues + ["DS04_INVALID_SEED"]
    fixed = initial[:-1]
    if last.get("text") != (fixed if turns == 2 else typo) + " я":
        issues.append("DS04_ENDPOINT_MISMATCH")
    if not isinstance(stages, dict) or stages.get("log") != digest:
        return issues + ["DS04_MISSING_STAGES"]
    replies = stages.get("gesture")
    if (not isinstance(replies, list) or len(replies) != turns
            or any(type(reply) is not int or reply != 1 for reply in replies)):
        issues.append("DS04_RPC_CONFLICT")
    visible = stages.get("visible")
    if not isinstance(visible, list) or len(visible) != turns + 1:
        issues.append("DS04_MISSING_STAGES")
    else:
        for index, word in enumerate(visible):
            if word != (typo if index == 1 else fixed):
                issues.append(f"DS04_VISIBLE_MISMATCH_AT_{index}")
    for verdict in (row.get("status"), stages.get("status"), stages.get("endpoint")):
        if verdict not in STATUSES:
            issues.append("DS04_MISSING_VERDICT")
        elif verdict != "PASS":
            issues.append("DS04_ORIGINAL_NONPASS")
    return issues


def _ds04_terminal_evidence(row):
    steps = row.get("steps")
    if row.get("name") != "DS04" or not isinstance(steps, list):
        return []
    lines = []
    for step in steps:
        if not isinstance(step, dict):
            continue
        count = step.get("count")
        if type(count) is int and count in (0, 1, 2):
            lines.append(_ds04_line(step, count, row["status"]))
    return lines


def report(path):
    rows, traces, ends, declared, spans, trial = _load(path)
    require(rows, "no XRDP rows")
    observed = collections.Counter()
    groups, observations, ds04_evidence = {}, {}, {}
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
        terminal_lines = _ds04_terminal_evidence(row)
        if terminal_lines:
            ds04_evidence[i] = terminal_lines
        if status not in ("BLOCKED", "FAIL"):
            continue
        assertion, phase, expected, actual = _first(row, traces.get(i))
        markers = _field_markers(row, traces.get(i))
        observations[i] = markers
        key = status, assertion, phase, expected, actual
        if key not in groups:
            groups[key] = dict(status=status, assertion=assertion, phase=phase, expected=expected,
                               actual=actual, first_row=i, field=safe_label(row.get("field")),
                               scenario=safe_label(row.get("name", row.get("case"))), count=0,
                               rows=[], confidence="unknown" if assertion in (
                                   "UNKNOWN", "OBSERVATION_BLOCKED", "FOCUS_UNCONFIRMED")
                               else "observed", first_observation=markers)
        groups[key]["count"] += 1
        groups[key]["rows"].append(i)
    counts = {s: observed[s] for s in STATUSES}
    if declared is not None:
        require(set(declared) <= set(STATUSES) and all(type(v) is int for v in declared.values())
                and all(declared.get(k, 0) == v for k, v in counts.items()), "counts disagree with rows")
    if gaps:
        warnings.append("UNKNOWN_TRACE_ROWS=" + str(gaps))
    pairing = {}
    if trial is not None:
        warnings.extend(dict.fromkeys(trial) if trial else ["DS04_STAGES_CONSISTENT"])
        pairing["pairing"] = "INCOMPLETE" if trial else "COMPLETE"
    if counts["NOT_TESTED"]:
        warnings.append("INCOMPLETE_MATRIX")
    return dict(schema="lay.xrdp.diagnostic.v1", coverage={"rows": len(rows),
                "expected": sum(counts.values()) if ends else None}, counts=counts, warnings=warnings,
                causal_evidence="REQUIRES_REVIEW", rapid_timing=None, source=str(path),
                observations=observations, groups=list(groups.values()), **pairing,
                **({"ds04_terminal_evidence": ds04_evidence} if ds04_evidence else {}),
                **(stage_times(rows, spans) if path.suffix != ".json" else
                   dict(stages_ms=None, measured_union_ms=None, stage_coverage=None)))
