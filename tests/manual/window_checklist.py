"""Print a blank Lay field worksheet. Never send input or infer a verdict."""
import argparse
import csv
from pathlib import Path
import re
import sys


HERE = Path(__file__).resolve().parent


def cases(full):
    seen = set()
    for line in (HERE / "window_checklist.md").read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith(("| ID |", "| ---")):
            continue
        name, level, action, expected = (s.strip() for s in line.strip("|").split("|"))
        if not re.fullmatch(r"[A-Z]+[0-9]{2}", name) or name in seen:
            raise ValueError(f"Invalid or duplicate case {name!r}")
        if level not in ("старт", "полный") or not action or not expected:
            raise ValueError(f"Invalid case {name!r}")
        seen.add(name)
        if full or level == "старт":
            yield name, action.replace("`", ""), expected.replace("`", "")


def targets(args):
    for target in args.target:
        yield target, "", ""
    if args.browser:
        html = (HERE / "firefox_double_shift.html").read_text(encoding="utf-8")
        fields = re.findall(r'data-field="([^"]+)"', html)
        if len(set(fields)) != 10 or len(fields) != 10:
            raise ValueError("Expected ten distinct browser fields")
        modes = ("normal", "private", "fullscreen") if args.full else ("normal",)
        for browser in args.browser:
            for mode in modes:
                for field in fields:
                    yield browser, mode, field
            yield browser, "application", "whatsapp-web-draft"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--session", required=True, help="Desktop, display protocol and login type")
    parser.add_argument("--target", action="append", default=[], help="Application and editor or shell")
    parser.add_argument("--browser", choices=("Firefox", "Chrome"), action="append", default=[])
    parser.add_argument("--full", action="store_true", help="Include extended checks and browser modes")
    args = parser.parse_args()
    if not args.session.strip() or any(not item.strip() for item in args.target):
        parser.error("Provide a non-empty session and target")
    windows, checks = list(targets(args)), list(cases(args.full))
    if not windows or len(set(windows)) != len(windows):
        parser.error("Provide distinct targets with --target or --browser")
    if not checks or checks[0][0] != "DS01":
        parser.error("Expected Double Shift first")
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    observations = ("focus", "caret_selection", "committed", "typed_ime", "suggestion",
                    "actual", "layout_next_key", "latency_ms", "first_failure", "evidence")
    out.writerow(("session", "target", "mode", "field", "case", "action", "expected",
                  "status", *observations))
    empty = ("",) * len(observations)
    for window in windows:
        for check in checks:
            out.writerow((args.session, *window, *check, "NOT_TESTED", *empty))


if __name__ == "__main__":
    main()
