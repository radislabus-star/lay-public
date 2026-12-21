"""Summarize saved private GNOME evdev actor records without their payloads."""
from collections import Counter
import io
import json
import re

from .receipts import EvidenceError, STATUSES, require

SCHEMA = "lay.gnome.diagnostic.v1"
DEVICE_MARKER = rb"PRIVATE[ \t]+EVDEV"
FINISHED_MARKER = re.compile(rb"^FINISHED(?=[ \t\r\n]|$)", re.MULTILINE)
_DEVICE = re.compile(DEVICE_MARKER + rb"[ \t]+[0-9]+[ \t]*")
_RESULT_MARKER = re.compile(rb"RESULT(?=[ \t]|$)")
_FINISHED = re.compile(rb"FINISHED (firefox|chrome)(?: (normal|private|fullscreen) ([0-9]+))?")


def _unique_pairs(pairs):
    fields = dict(pairs)
    require(len(fields) == len(pairs), "duplicate GNOME result key")
    return fields


def _reject_constant(_):
    raise EvidenceError("non-finite GNOME result value")


def _result_status(payload):
    try:
        row = json.loads(payload.decode("utf-8"), object_pairs_hook=_unique_pairs,
                         parse_constant=_reject_constant)
    except (ValueError, RecursionError):
        raise EvidenceError("invalid GNOME result record") from None
    require(isinstance(row, dict) and row.get("status") in STATUSES, "invalid GNOME result status")
    return row["status"]


def report(log):
    """Keep only the actor's row ordinals, verdicts and fixed footer labels."""
    device = False
    finished = None
    statuses = []
    for line in io.BytesIO(log):
        line = line.rstrip(b"\r\n")
        if _DEVICE.fullmatch(line):
            require(not device and not statuses and finished is None, "misplaced GNOME device marker")
            device = True
        elif _RESULT_MARKER.match(line):
            require(device and finished is None, "GNOME result outside the actor run")
            statuses.append(_result_status(line[len(b"RESULT "):]))
        elif FINISHED_MARKER.match(line):
            require(device and statuses and finished is None, "unexpected GNOME completion record")
            finished = _FINISHED.fullmatch(line.rstrip(b" \t"))
            require(finished, "invalid GNOME completion record")
        elif line.startswith(b"LAY END "):
            raise EvidenceError("conflicting private actor records")
    require(device, "missing or invalid private GNOME device")
    require(finished is not None, "missing GNOME completion record")

    browser, window, declared = finished.groups()
    # The footer counts recorded results. The planned matrix is unknown.
    require(declared is None or declared == str(len(statuses)).encode("ascii"),
            "GNOME completion count disagrees with results")
    observed = Counter(statuses)
    counts = {status: observed[status] for status in STATUSES}
    warnings = ["DIAGNOSTIC_ONLY_ORIGINAL_VERDICTS_RETAINED", "UNKNOWN_PLANNED_COVERAGE"]
    if declared is None:
        warnings.append("FINISHED_COUNT_NOT_RECORDED")
    cases = [dict(row=index, status=status) for index, status in enumerate(statuses, 1)]
    groups = []
    for status, assertion in (("FAIL", "UNKNOWN"), ("BLOCKED", "OBSERVATION_BLOCKED")):
        if counts[status]:
            rows = [case["row"] for case in cases if case["status"] == status]
            groups.append(dict(status=status, assertion=assertion, count=len(rows), rows=rows))
    return dict(schema=SCHEMA, browser=browser.decode("ascii"),
                window=window.decode("ascii") if window else None,
                coverage=dict(rows=len(statuses), expected=None,
                              declared_rows=len(statuses) if declared is not None else None),
                counts=counts, warnings=warnings, causal_evidence="REQUIRES_REVIEW",
                rapid_timing=None, groups=groups, cases=cases)
