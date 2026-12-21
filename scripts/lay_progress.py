"""Read-only handoff. No command from a receipt is executed."""
import json
import re
import subprocess
import sys

from test_lanes.reuse import NOTES


DEV = ["python3", "-B", "scripts/dev-check.py"]


def selection_options(runs):
    if runs:
        return ["--since-pass", str(runs[0])]
    return ["--no-tooling"]


def run_state(directory):
    if not (directory / "request.json").is_file():
        return "missing_request"
    if not (directory / "transport.json").is_file():
        return "running_or_interrupted"
    try:
        transport = json.loads((directory / "transport.json").read_text())
        if transport["result_fetched"] is not True:
            return "connection_lost"
        result = json.loads((directory / "RESULT.json").read_text())
        if transport["returncode"] or result["returncode"] or result["verdict"] != "PASS":
            return "failed"
    except (OSError, KeyError, TypeError, ValueError):
        return "incomplete"
    return "compare"


def next_step(task, state, plan, runs, paused=False, feedback=False):
    """Report the earliest unresolved check. Never treat a suggestion as proof."""
    answer = dict(task=task, completed=["resume", "register"], run_ids=[p.name for p in runs],
                  command=None, warnings=state["warnings"], evidence=[str(p) for p in runs])

    def step(reason, command=None, host=None):
        return dict(answer, next=reason, command=command, host=host)

    if paused:
        return step("paused")
    if len(runs) > 1:
        return step("ambiguous_runs")
    if runs:
        status = run_state(runs[0])
        if status != "compare":
            return step(status)
    if set(state["warnings"]) & {"CHANGED_SINCE_SNAPSHOT", "BRANCH_CHANGED", "BASE_NOT_ANCESTOR",
                                 "HEAD_MOVED_SINCE_HANDOFF", "MISSING_BASELINE"}:
        return step("inspect_drift", ["python3", "-B", "scripts/lay-work.py", "review", "HEAD"], "local")
    if not plan:
        return step("unverified_completion")
    answer["completed"].append("plan")
    delta = plan.get("review", {})
    if runs and delta.get("basis", "unknown") == "unknown":
        return step("unverified_completion")
    changes = set(plan["changed"])
    pending = set(delta.get("changes") or {})
    affected = changes | pending | set(delta.get("prior_changes", []))
    if feedback and not pending:
        return step("resolve_review")
    if not changes and not runs:
        return step("no_dirty_changes_check_base")
    # Only the existing changed-file route in a real Git checkout can avoid
    # a Rust lane for a note. Never apply this to a mixed or synthetic tree.
    if changes and affected <= NOTES and delta.get("basis") != "unchanged":
        return step("check_notes", ["scripts/check-lay-changed.sh", "--compact"], "mini_git_checkout")
    affected.discard("src/generated/architecture_graph_receipt.json")
    if any(p.startswith(("src/", "data/", "extension/")) or p in {"Cargo.toml", "Cargo.lock", "build.rs"}
           for p in affected):
        answer["required_before_review"] = ["active-word", "original_failure_and_controls", "affected_scope"]
        return step("verify_input_evidence", ["scripts/check-lay-component.sh", "active-word"], "mini")
    if runs and delta["basis"] == "unchanged":
        answer["completed"].append("all_target_source_check")
        return step("independent_review")
    return step("affected_check", DEV + ["check", *selection_options(runs)], "local_dispatch_to_mini")


def guide(root, task, state, runs, paused, feedback):
    # The only automatic transition is planning. Neither re-run nor override a
    # paused, interrupted or ambiguous operation, even after losing its SSH link.
    note = state["note"]
    heading = note[0] if note else ""
    suspended = paused or any(line.startswith(("ПАУЗА", "PAUSED")) for line in note)
    if re.search(rf"\b{re.escape(task)}\b", heading) and re.search(r"\b(?:пауза|paused)\b", heading, re.I):
        suspended = True
    plan = {}
    if not suspended and (not runs or len(runs) == 1 and run_state(runs[0]) == "compare"):
        cmd = [sys.executable, "-B", str(root / "scripts/dev-check.py"), "plan", *selection_options(runs)]
        plan = json.loads(subprocess.check_output(cmd, cwd=root))
    return next_step(task, state, plan, runs, suspended, feedback)
