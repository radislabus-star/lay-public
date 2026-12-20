"""An explicit, single development dispatch. Never execute commands in a card or a log."""
import json
from pathlib import Path
import subprocess
import sys

from lay_progress import guide

SCOPE = "development_only_not_release"


def _same(before, after):
    return all(before[k] == after[k] for k in ("head", "branch", "worktree"))


def dispatch(root, state, advice, runs, resume, *, config=None):
    """Stop at a pending decision. A zero exit or a success line alone grants nothing."""
    task = advice["task"]
    result = dict(task=task, status="BLOCKED", scope=SCOPE, next=advice["next"],
                  dispatched=False, warnings=advice.get("warnings", []))
    if advice["next"] == "independent_review" and len(runs) == 1:
        return dict(result, status="ALREADY_CHECKED", report=str(runs[0] / "RESULT.json"))
    if advice["next"] != "affected_check" or len(runs) > 1:
        return result
    if advice.get("register_status") in {"Закрыт", "Отложен", "Пауза", "Проверено", "Проверен"}:
        return dict(result, next="inspect_register")

    # Rebuild a fixed argv. The normal worker owns selection, admission and the lease.
    cmd = [sys.executable, "-B", str(root / "scripts/dev-check.py"), "check"]
    if config is not None:
        cmd.extend(["--config", str(config.resolve())])
    if runs:
        cmd.extend(["--since-pass", str(runs[0])])
    completed = subprocess.run(cmd, cwd=root, capture_output=True, text=True)
    result.update(dispatched=True, next="inspect_transport")
    try:
        packet = json.loads(completed.stdout)
    except ValueError:
        return dict(result, error="No valid dev-check completion", returncode=completed.returncode)
    if not isinstance(packet, dict):
        return result
    for name in ("log", "report", "seconds"):
        if name in packet:
            result[name] = packet[name]
    if completed.returncode or packet.get("status") != "PASS":
        result.update(status="FAIL" if packet.get("status") == "FAIL" else "BLOCKED",
                      returncode=completed.returncode, next="inspect_first_failure")
        for name in ("failed_step", "failures", "diagnostic", "error"):
            if name in packet:
                result[name] = packet[name]
        return result

    result["next"] = "unverified_completion"
    if (packet.get("scope") != SCOPE or not isinstance(packet.get("report"), str)
            or not isinstance(packet.get("tests"), dict)):
        return result
    report = Path(packet["report"])
    if report.name != "RESULT.json" or not report.is_absolute():
        return result
    if not _same(state, resume()):
        return dict(result, next="inspect_drift")
    # plan --since-pass checks the original worker sequence, exact manifest partition
    # and the full inventory against the current files. No polling or second dispatch.
    try:
        proof = guide(root, task, state, [report.parent], False, False)
    except (OSError, ValueError, TypeError, KeyError, subprocess.CalledProcessError):
        return dict(result, error="Could not verify completed snapshot")
    if not _same(state, resume()):
        return dict(result, next="inspect_drift")
    if proof["next"] != "independent_review":
        return dict(result, next=proof["next"])
    return dict(result, status="PASS", next="independent_review", tests=packet["tests"])
