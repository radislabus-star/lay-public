"""Compare ordered observations in one pair of saved actor runs."""

from collections import Counter
import io
import json
import re

from .gnome import DEVICE_MARKER
from .receipts import EvidenceError, MAX_BYTES, STATUSES, require

SCHEMA = "lay.route.comparison.v1"
_ACTOR_RECORD = re.compile(
    rb"(?:(?P<result>RESULT)|(?P<start>RDPSRC|" + DEVICE_MARKER + rb")|"
    rb"(?P<end>FINISHED|LAY[ \t]+END|LAY-GTK-END))"
    rb"(?=[ \t]|$)"
)
_LAY_END = re.compile(rb"([0-9]+)[ \t]+([0-9]+)[ \t]+\[\]")
_FINISHED = re.compile(rb"[a-zA-Z][a-zA-Z0-9_-]*(?:[ \t]+[a-zA-Z][a-zA-Z0-9_-]*)?(?:[ \t]+([0-9]+))?")
_JSON_START = re.compile(rb"[ \t\r\n]*(?:\{|\[[ \t\r\n]*[{\]])")
_MODE_SOURCE = r"(?:lay-ime-[a-zA-Z0-9_-]{1,48}|xkb:[a-zA-Z0-9_:+-]{1,48})"
_MODE_TRIPLE = re.compile(
    rf"""\[[ \t]*(['"]){_MODE_SOURCE}\1[ \t]*,[ \t]*(['"]){_MODE_SOURCE}\2[ \t]*,[ \t]*(['"])[A-Za-z]{{2}}\3[ \t]*\]"""
)
_DIMENSIONS = (
    ("text", ("text",)),
    ("caret", ("caret",)),
    ("selection", ("selection",)),
    ("raw_preedit", ("raw_text", "raw", "pre", "preedit")),
    ("focus", ("focus", "focused")),
    ("layout_mode", ("layout", "mode")),
    ("outcome", ("status", "outcome")),
)


class IncompletePairing(EvidenceError):
    pass


def _require_pair(condition, message):
    if not condition:
        raise IncompletePairing(message)


def _unique_pairs(pairs):
    fields = dict(pairs)
    require(len(fields) == len(pairs), "duplicate route JSON key")
    return fields


def _reject_constant(_):
    raise EvidenceError("non-finite route JSON value")


def _json(payload):
    try:
        return json.loads(payload.decode("utf-8"), object_pairs_hook=_unique_pairs,
                          parse_constant=_reject_constant)
    except (ValueError, RecursionError):
        raise EvidenceError("invalid route JSON record") from None


def _log_rows(log):
    rows = []
    started = None
    ended = False
    for raw in io.BytesIO(log):
        line = raw.rstrip(b"\r\n")
        record = _ACTOR_RECORD.match(line.lstrip(b" \t"))
        if record is None:
            continue
        require(not line.startswith((b" ", b"\t")), "indented route actor record")
        kind = record.lastgroup
        tag, payload = record[0], line[record.end():].strip(b" \t")
        _require_pair(not ended, "route record follows actor completion")
        if kind == "result":
            rows.append(_json(payload))
        elif kind == "start":
            _require_pair(not started and not rows, "multiple or misplaced route actor starts")
            require(payload.isdigit(), "invalid route actor start")
            started = tag
        else:
            _require_pair(rows, "route completion precedes results")
            if started == b"RDPSRC":
                _require_pair(tag.startswith((b"LAY ", b"LAY\t")), "conflicting route actor records")
            elif started is not None:
                _require_pair(tag == b"FINISHED", "conflicting route actor records")
            declared_rows = str(len(rows)).encode("ascii")
            if tag == b"FINISHED":
                finished = _FINISHED.fullmatch(payload)
                require(finished is not None, "invalid route actor completion")
                _require_pair(finished[1] == declared_rows, "incomplete route actor count")
            else:
                counts = _LAY_END.fullmatch(payload)
                require(counts is not None, "invalid route actor completion")
                _require_pair(counts.groups() == (declared_rows, declared_rows), "incomplete route actor count")
            ended = True
    _require_pair(not rows or ended, "missing route actor completion")
    return rows


def _label(value):
    return isinstance(value, str) and bool(value.strip())


def load(path):
    require(path.is_file(), "route input must be a regular file")
    with path.open("rb") as stream:
        contents = stream.read(MAX_BYTES + 1)
    require(len(contents) <= MAX_BYTES, "route input exceeds 32 MiB")
    structured = path.suffix == ".fields" or _JSON_START.match(contents)
    rows = _json(contents) if structured else _log_rows(contents)
    require(isinstance(rows, list) and rows, "route input contains no results")
    return rows


def _keys(rows):
    keys, seen = [], set()
    for row in rows:
        require(isinstance(row, dict), "invalid route case")
        field, name = row.get("field"), row.get("name")
        require(_label(field) and _label(name) and row.get("status") in STATUSES,
                "invalid route case identity or status")
        require(isinstance(row.get("steps"), list), "invalid route steps")
        key = field, name
        _require_pair(key not in seen, "repeated route case")
        seen.add(key)
        keys.append(key)
    return keys


def _mode_tuple(value):
    return (isinstance(value, list) and len(value) in (2, 3) and
            all(type(part) is int or _label(part) for part in value))


def _observed_value(key, value):
    """Keep only the stable value shapes used by the actor observations."""
    if value is None:
        return False
    if key in ("focus", "focused"):
        valid = type(value) is bool
    elif key == "caret":
        valid = type(value) is int
    elif key == "selection":
        valid = type(value) in (bool, int) or (isinstance(value, list) and all(
            type(part) is int or (isinstance(part, list) and all(type(offset) is int for offset in part))
            for part in value
        ))
    elif key in ("layout", "mode"):
        if value == []:
            return False
        valid = (_label(value) or _mode_tuple(value) or
                 (isinstance(value, list) and all(_mode_tuple(pair) for pair in value)))
    elif key in ("pre", "preedit"):
        valid = isinstance(value, str) or (isinstance(value, list) and all(isinstance(part, str) for part in value))
    elif key == "status":
        valid = value in STATUSES
    elif key == "outcome":
        valid = type(value) is bool or _label(value)
    else:
        valid = isinstance(value, str)
    require(valid, "invalid route observation")
    return True


def _step(step):
    require(isinstance(step, dict), "invalid route step")
    phase = step.get("phase")
    require(phase is None or _label(phase), "invalid route step phase")
    # Keep top-level and nested readings as distinct observations of a step.
    actual = step.get("actual")
    states = (step, actual if isinstance(actual, dict) else {})
    dimensions = {}
    for dimension, keys in _DIMENSIONS:
        observations = {}
        for source, state in enumerate(states):
            for key in keys:
                value = state.get(key)
                if _observed_value(key, value):
                    observations[(source, key)] = (type(value), value)
        dimensions[dimension] = observations
    return phase, dimensions


def _difference(step, dimension):
    return {"step": step, "dimension": dimension}


def _compare_steps(before, after):
    old_phases = [phase for phase, _ in before]
    new_phases = [phase for phase, _ in after]
    fewer, more = sorted((old_phases, new_phases), key=len)
    extra = len(more) - len(fewer)
    comparable = False
    first = None
    missing_observation = None
    for index, ((old_phase, old), (new_phase, new)) in enumerate(zip(before, after)):
        if first is None and old_phase != new_phase:
            # A matching labelled suffix identifies a missing intermediate step.
            missing = extra and all(fewer[index:]) and fewer[index:] == more[index + extra:]
            first = _difference(index + 1, "missing_step" if missing else "phase")
        observed = False
        for dimension in old:
            if old[dimension].keys() & new[dimension].keys():
                observed = True
            if first is None and old[dimension] != new[dimension]:
                first = _difference(index + 1, dimension)
        if observed:
            comparable = True
        elif missing_observation is None:
            missing_observation = index + 1
    if first is None and extra:
        first = _difference(len(fewer) + 1, "missing_step")
    return comparable, first, missing_observation


def _unstepped_mode_observed(row):
    error = row.get("error")
    return (not row["steps"] and row["status"] == "FAIL" and isinstance(error, str) and
            len(error) <= 200 and _MODE_TRIPLE.fullmatch(error) is not None)


def compare(before, after):
    """Return only fixed diagnostic tags and ordinals for a complete row pairing."""
    old_keys, new_keys = _keys(before), _keys(after)
    _require_pair(old_keys == new_keys, "route cases do not pair in recorded order")
    cases = []
    for index, (previous, current) in enumerate(zip(before, after), 1):
        comparable, first, missing_observation = _compare_steps(
            [_step(value) for value in previous["steps"]], [_step(value) for value in current["steps"]],
        )
        if comparable and first:
            step_comparison = "CHANGED"
        elif not comparable or missing_observation is not None:
            step_comparison = "MISSING_EVIDENCE"
        else:
            step_comparison = "MATCHED"
        status_changed = previous["status"] != current["status"]
        unstepped = [side for side, row in (("before", previous), ("after", current)) if _unstepped_mode_observed(row)]
        if first is None and status_changed:
            first = _difference(None, "outcome")
        case = dict(row=index, step_comparison=step_comparison, status_changed=status_changed,
                    first_difference=first)
        if unstepped:
            case["mode_observed_without_step"] = unstepped
        if missing_observation is not None:
            case["first_missing_evidence_step"] = missing_observation
        cases.append(case)

    states = Counter(case["step_comparison"] for case in cases)
    return dict(schema=SCHEMA, scope="DIAGNOSTIC_ONLY", cases=cases,
                counts=dict(paired=len(cases), step_changes=states["CHANGED"], step_matches=states["MATCHED"],
                            missing_evidence=sum(case["step_comparison"] == "MISSING_EVIDENCE" or
                                                 "first_missing_evidence_step" in case for case in cases),
                            status_changes=sum(case["status_changed"] for case in cases)))
