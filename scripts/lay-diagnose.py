#!/usr/bin/env python3
"""Offline native receipt analysis. Never types, installs, connects or retries."""
import argparse
import json
from pathlib import Path
import re
import time

from native_diagnostics import gnome, receipts, route, wire


_DEVICE_MARKER = re.compile(rb"^(?:" + gnome.DEVICE_MARKER + rb"|(RDPSRC))(?=[ \t\r\n]|$)",
                            re.MULTILINE)
_INDENTED_ACTOR_RECORD = re.compile(
    rb"^[^\S\n]+(?:" + gnome.DEVICE_MARKER + rb"|RDPSRC|RESULT|FINISHED|LAY[ \t]+END|LAY-SPAN|QA-EVENTS)"
    rb"(?=\s|$)", re.MULTILINE,
)


def _report_source(path):
    if path.is_dir():
        return "receipt", None
    receipts.require(path.is_file(), "report input must be a regular file or run directory")
    with path.open("rb") as stream:
        log = stream.read(receipts.MAX_BYTES + 1)
    receipts.require(len(log) <= receipts.MAX_BYTES, "report input exceeds 32 MiB")
    receipts.require(not _INDENTED_ACTOR_RECORD.search(log), "indented private actor record")
    markers = _DEVICE_MARKER.finditer(log)
    marker = next(markers, None)
    structured = log.lstrip().startswith(b"{")
    if marker is None:
        return ("receipt" if structured else None), None
    receipts.require(not structured and next(markers, None) is None,
                     "ambiguous or mixed private actor evidence")
    if marker[1] == b"RDPSRC":
        receipts.require(not gnome.FINISHED_MARKER.search(log), "conflicting private actor records")
        return "xrdp", None
    return "gnome", log


def _case_report(args):
    detected, log = _report_source(args.input)
    source = args.transport or detected
    if source == "xrdp":
        from native_diagnostics import xrdp
        receipts.require(detected != "gnome", "missing or ambiguous XRDP device")
        receipts.require(not args.compare, "XRDP counts are diagnostic only. Compare the original cases.")
        return xrdp.report(args.input)
    if source == "gnome":
        receipts.require(detected == "gnome", "missing or ambiguous private GNOME device")
        receipts.require(not args.compare, "GNOME counts are diagnostic only. Compare the original cases.")
        return gnome.report(log)
    receipts.require(source == "receipt", "unverified private actor transport")
    data = receipts.summarize(receipts.load_bundle(args.input))
    if args.compare:
        previous = receipts.summarize(receipts.load_bundle(args.compare))
        data["comparison"] = receipts.compare(previous, data)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    report = sub.add_parser("report", help="validate/group a saved matrix; optionally compare a prior receipt")
    report.add_argument("input", type=Path, help="native receipt JSON, one-browser run directory or private actor log")
    report.add_argument("--compare", type=Path, help="previous receipt, in the same supported formats")
    transport = report.add_mutually_exclusive_group()
    transport.add_argument("--xrdp", dest="transport", action="store_const", const="xrdp",
                           help="private XRDP actor log or summary, diagnostic only")
    transport.add_argument("--gnome", dest="transport", action="store_const", const="gnome",
                           help="private GNOME evdev actor log, diagnostic only")
    report.add_argument("--output", type=Path, required=True, help="new output directory (never overwritten)")
    timeline = sub.add_parser("wire", help="pair sanitized event JSONL and export a Perfetto timeline")
    timeline.add_argument("input", type=Path)
    timeline.add_argument("--compare", type=Path, help="previous sanitized wire capture")
    timeline.add_argument("--output", type=Path, required=True)
    transition = sub.add_parser("route", help="compare ordered steps from two saved actor runs")
    transition.add_argument("input", type=Path, help="later private actor log or .fields array")
    transition.add_argument("--compare", type=Path, required=True, help="earlier paired actor run")
    transition.add_argument("--output", type=Path, required=True, help="new private output directory")
    args = parser.parse_args()
    started = time.perf_counter()
    try:
        if args.command == "report":
            data = _case_report(args)
            artifacts = {"report.json": data}
        elif args.command == "route":
            data = route.compare(route.load(args.compare), route.load(args.input))
            artifacts = {"report.json": data}
        else:
            data, trace = wire.analyze(wire.load_events(args.input))
            if args.compare:
                previous, _ = wire.analyze(wire.load_events(args.compare))
                data["comparison"] = wire.compare(previous, data)
            artifacts = {"report.json": data, "trace.perfetto.json": trace}
        if args.command != "route":
            data["analysis_elapsed_ms"] = (time.perf_counter() - started) * 1000
        args.output.mkdir(parents=True, exist_ok=False, mode=0o700)
        for name, value in artifacts.items():
            path = args.output / name
            path.write_text(json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False) + "\n")
            path.chmod(0o600)
        if args.command == "report":
            compact = {k: data[k] for k in ("schema", "coverage", "counts", "warnings",
                       "causal_evidence", "rapid_timing", "analysis_elapsed_ms")}
            compact.update(receipts.compact_groups(data))
            if "stages_ms" in data:
                compact.update({k: data[k] for k in ("stages_ms", "stage_coverage", "measured_union_ms")})
            if data["schema"] == gnome.SCHEMA:
                compact.update(browser=data["browser"], window=data["window"])
        elif args.command == "route":
            compact = {k: data[k] for k in ("schema", "scope", "counts")}
        else:
            compact = {k: v for k, v in data.items() if k != "comparison"}
        if "comparison" in data:
            compact["comparison"] = {k: v for k, v in data["comparison"].items() if k != "changed_cases"}
        compact["report"] = ("report.json" if args.command == "route" or data["schema"] == gnome.SCHEMA
                             else str(args.output / "report.json"))
        print(json.dumps(compact, ensure_ascii=False, separators=(",", ":")))
        return 3 if data.get("pairing") == "INCOMPLETE" or data.get("comparison", {}).get("pairing_complete") is False else 0
    except route.IncompletePairing as error:
        print(json.dumps({"status": "INCOMPLETE_PAIRING", "error": str(error)}))
        return 3
    except (OSError, ValueError) as error:
        if isinstance(error, receipts.EvidenceError):
            message = str(error)
        elif isinstance(error, OSError):
            message = "cannot read evidence or write a new report"
        else:
            message = "invalid evidence value"
        print(json.dumps({"status": "INVALID_EVIDENCE_OR_OUTPUT", "error": message}))
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
