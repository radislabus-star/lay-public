"""One completion record. The original process owns the verdict and the full log."""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ERROR = re.compile(r"^(?:first_failure=|error(?:\[|:)|FAIL:|ERROR:|.*syntax error|lay_resource_guard=BLOCKED_)", re.I)


def diagnostic(log: Path) -> str:
    """Prefer a useful failure to the final unittest/cargo bookkeeping lines."""
    tail = []
    first = ""
    with log.open(errors="replace") as stream:
        for line in stream:
            if line.startswith("first_failure=") and "Failed to query AppArmor policy: Read-only file system" in line:
                return "D-Bus fixture: AppArmor policy query failed (read-only filesystem). Check TD-204."
            line = line.strip()[:360]
            if not line:
                continue
            if line.startswith("== "):
                first = ""
                tail = []
            if not first and not line.endswith(" ... ok") and ERROR.match(line):
                first = line
            tail = [*tail[-2:], line]
    return " | ".join(dict.fromkeys(filter(None, [first, *tail])))[:720]


def run(argv: list[str]) -> int:
    cache = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "lay/development"
    cache.mkdir(parents=True, exist_ok=True)
    log = Path(tempfile.mkdtemp(prefix="check-", dir=cache)) / "check.log"
    with log.open("xb") as out:
        rc = subprocess.run(argv, stdout=out, stderr=subprocess.STDOUT).returncode
    full = Path(argv[0]).name == "check-lay-full.sh" or "--release-verbose" in argv
    result = {"status": "PASS" if rc == 0 else "FAIL", "scope": "full_source" if full else "changed",
              "log": str(log)}
    lane_count = 0
    counts = []
    clean = False
    with log.open(errors="replace") as stream:
        for line in stream:
            if line.startswith("== "):
                clean |= line.strip() == "== no modified files =="
                result["step"] = line.strip("= \n")[:140]
            match = re.match(r"^test_evidence executed=(\d+) reused=(\d+) ", line)
            if match:
                counts.append(tuple(map(int, match.groups())))
                reason = re.search(r"\breason=([a-z_+,]+)\b", line)
                if reason:
                    result["reuse_reason"] = reason[1]
            if line.startswith("test_lanes=correctness,package "):
                lane_count += 1
                selected = re.search(r"\bselected=(\d+)\b", line)
                if selected:
                    result["selected"] = int(selected[1])
            if "lay_resource_guard=BLOCKED_" in line:
                result["status"] = "BLOCKED"
    if rc:
        result["diagnostic"] = diagnostic(log)
    elif full:
        if lane_count != 1 or not result.get("selected"):
            result.update(status="FAIL", diagnostic=f"Expected one nonempty Rust lane summary, found {lane_count}")
            rc = 1
    elif lane_count == 0:
        result["rust"] = "NOT_RUN"
        if result.get("step") == "lay changed check OK" and clean:
            result["status"] = "NO_CHANGES"
    if not rc and lane_count:
        if lane_count != 1 or len(counts) != 1 or sum(counts[0]) != result.get("selected"):
            result.update(status="FAIL", diagnostic="Missing or inconsistent executed/reused Rust counts")
            rc = 1
        else:
            result.update(executed=counts[0][0], reused=counts[0][1])
    print(json.dumps(result, ensure_ascii=False, separators=(",", ":")))
    return 128 - rc if rc < 0 else rc


if __name__ == "__main__":
    sys.exit(run(sys.argv[1:]))
