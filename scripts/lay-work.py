#!/usr/bin/env python3
"""Compact Lay workflow. Only the explicit run action may dispatch a remote check."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from test_lanes.reuse import GRAPH_OUTPUTS

ROOT = Path(__file__).resolve().parents[1]
GENERATED = GRAPH_OUTPUTS | {"src/generated/architecture_graph_receipt.json"}
HANDOFF = "docs/development/lay2-handoff.md"
HISTORY = "docs/development/td121-core-experiments.md"
REGISTER = "tech_debt/README.md"
ARCHIVED_HANDOFF = "docs/history/lay2-handoff.md"
ARCHIVED_HISTORY = "docs/history/td121-core-experiments.md"
CLOSED_REGISTER = "tech_debt/closed.md"
HISTORY_SPLIT_MARKER = "<!-- lay-history-split:v1 -->"
HISTORY_BATCH_PREFIX = "<!-- lay-history-batch:"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode(errors="surrogateescape")


def revision(ref):
    return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").strip()


def review(base, tip=None, patch=False):
    """The filter is presentation-only. Never pass it to the verification planner."""
    refs = [revision(base)] + ([revision(tip)] if tip else [])
    args = ["diff", "--no-ext-diff", "--no-textconv", "--no-renames"]
    rows = {"authored": [], "generated": []}
    for record in git(*args, "--numstat", "-z", *refs, "--").split("\0"):
        if not record:
            continue
        plus, minus, name = record.split("\t", 2)
        group = "generated" if name in GENERATED else "authored"
        rows[group].append([name, plus, minus])
    untracked = [] if tip else sorted(filter(None, git("ls-files", "-oz", "--exclude-standard").split("\0")))
    for name in untracked:
        rows["authored"].append([name, "untracked", "-"])
    if patch:
        # A new, unclassified path is reviewable even before git add.
        for path in untracked:
            print("untracked", json.dumps(path, ensure_ascii=False), flush=True)
            new = subprocess.run(["git", *args, "--no-index", "--", "/dev/null", path], cwd=ROOT)
            if new.returncode not in (0, 1):
                new.check_returncode()
        subprocess.run(["git", *args, *refs, "--", ".",
                        *[":(exclude,literal)" + p for p in sorted(GENERATED)]], cwd=ROOT, check=True)
        return
    return {key: {"paths": group, "files": len(group),
                  "lines": sum(int(n) for row in group for n in row[1:] if n.isdecimal())}
            for key, group in rows.items()}


def section_batches(path, td, limit, *, archived=False):
    """Retain empty batches, and read maps through the excerpt limit."""
    found = []
    batches = [found]
    level = None
    in_map = False
    with (ROOT / path).open() as stream:
        for i, line in enumerate(stream, 1):
            stripped = line.strip()
            if archived and stripped.startswith(HISTORY_BATCH_PREFIX):
                expected = f"{HISTORY_BATCH_PREFIX}{len(batches)} -->"
                if stripped != expected:
                    raise ValueError(f"{path}:{i}: expected history marker {expected}")
                found = []
                batches.append(found)
                level = None
                in_map = False
                continue
            title = re.match(r"^(#{2,5}) (.+)", line)
            if title and level and len(title[1]) <= level:
                level = None
                in_map = False
            if title and re.search(rf"\b{td}\b", title[2]):
                level = len(title[1])
                found.append({"file": path, "line": i, "title": title[2], "excerpt": [], "_map": []})
            if level and line.startswith("Map @"):
                in_map = True
            if not stripped:
                in_map = False
            if level and in_map:
                found[-1]["_map"].append(line)
            if level and stripped and len(found[-1]["excerpt"]) < limit:
                found[-1]["excerpt"].append(line.rstrip()[:220])
    return batches


def register_rows(path, td):
    rows = []
    split = False
    with (ROOT / path).open() as stream:
        for line_number, line in enumerate(stream, 1):
            row = line.strip()
            if row == "## Архив":
                break
            if row == HISTORY_SPLIT_MARKER:
                split = True
            if not line.startswith("|"):
                continue
            cell, separator, _ = line[1:].partition("|")
            cell = cell.strip()
            if separator and (cell == td or re.fullmatch(rf"\[{td}\]\([^|()]+\)", cell)):
                rows.append((path, line_number, row))
    return rows, split


def inspect_task(td, index=False, *, compact=False):
    if not re.fullmatch(r"TD-[0-9]+", td):
        raise ValueError("use a TD number, e.g. TD-171")
    rows, split = register_rows(REGISTER, td)
    split = split or (ROOT / "docs/history").exists() or (ROOT / CLOSED_REGISTER).exists()
    if split:
        closed, _ = register_rows(CLOSED_REGISTER, td)
        rows += closed
    if not rows and not (index and split):
        raise ValueError("unknown task " + td)
    if len(rows) > 1:
        sources = ", ".join(f"{path}:{line}" for path, line, _ in rows)
        raise ValueError(f"ambiguous task {td}: {sources}")

    note_limit, history_limit = (0, 0) if compact or index else (7, 4)
    current_notes = section_batches(HANDOFF, td, note_limit)
    current_history = section_batches(HISTORY, td, history_limit)
    note_batches = []
    history_batches = []
    if split:
        note_batches = section_batches(ARCHIVED_HANDOFF, td, note_limit, archived=True)
        history_batches = section_batches(ARCHIVED_HISTORY, td, history_limit, archived=True)
        if len(note_batches) != len(history_batches):
            raise ValueError(f"history batch mismatch between {ARCHIVED_HANDOFF} ({len(note_batches) - 1}) "
                             f"and {ARCHIVED_HISTORY} ({len(history_batches) - 1})")
    note_batches.extend(current_notes)
    history_batches.extend(current_history)
    notes = [item for batch in reversed(note_batches) for item in batch]
    history = [item for batch in history_batches for item in batch]
    if index:
        if not (rows or notes or history):
            raise ValueError("unknown task " + td)
        return [{"file": item["file"], "line": item["line"], "title": item["title"]}
                for item in notes + history]

    path, line, row = rows[0]
    source = dict(file=path, line=line)
    # Keep the original snapshot's map order. Later handoffs are newest first in each batch.
    map_order = []
    for batch, (batch_notes, batch_history) in enumerate(zip(note_batches, history_batches)):
        map_order.extend(reversed(batch_notes) if batch else batch_notes)
        map_order.extend(batch_history)
    summary = next(("".join(item["_map"]) for item in reversed(map_order) if item["_map"]), "")
    for item in notes + history:
        item.pop("_map")
    count = len(notes) + len(history)
    if compact:
        cells = row.split("|", 4)
        register = dict(source, status=cells[2].strip()[:80],
                        summary=cells[3].strip()[:160] if len(cells) > 3 else "")
        evidence = [{"file": item["file"], "line": item["line"]} for item in notes[:1] + history[-2:]]
        result = dict(task=td, register=register, evidence=evidence, section_count=count)
    else:
        result = dict(task=td, register=row, register_source=source, handoff=notes[:1],
                      history=history[-2:], section_count=count)
    # Maps live beside the original experiment. They guide reading only.
    if summary:
        paths = {word.strip(".,`()") for word in summary.split()}
        match = re.search(r"^Map @([0-9a-f]{8,40}) ", summary, re.M)
        if match:
            baseline = revision(match[1])
            changes = git("diff", "--name-only", "--no-renames", "-z", baseline, "--").split("\0")
            changes += git("ls-files", "-oz", "--exclude-standard").split("\0")
            relevant = sorted({p for p in changes if p and (p in paths or
                               (p not in GENERATED and not p.endswith(".md")))})
            result.update(map_base=baseline, recheck_count=len(relevant))
            if not compact:
                result["recheck_paths"] = relevant[:12]
            result["inspect_first"] = [p for p in relevant if p in paths]
    return result


def resume(previous=None, show_all=False):
    with (ROOT / HANDOFF).open() as stream:
        first = stream.readline()
        note = [first.rstrip()]
        for line in stream:
            if line.startswith("## ") or len(note) >= 14:
                break
            if line.strip():
                note.append(line.rstrip()[:220])
    head = revision("HEAD")
    branch = git("branch", "--show-current").strip()
    changes = git("--no-optional-locks", "status", "--porcelain=v1", "-z", "--no-renames",
                  "--untracked-files=all").split("\0")[:-1]
    state = hashlib.sha256(git("diff", "--cached", "--raw", "--no-abbrev", "-z").encode(errors="surrogateescape"))
    for entry in changes:
        path = ROOT / entry[3:]
        state.update(os.fsencode(entry) + b"\0")
        if path.is_symlink():
            state.update(os.fsencode(os.readlink(path)))
        elif path.is_file():
            state.update(str(path.stat().st_mode).encode())
            state.update(git("hash-object", "--no-filters", "--", entry[3:]).encode())
    recorded = re.search(r"^Branch (\S+) base ([a-f0-9]{8,40})(?: in /[^\n]+)?$", "\n".join(note), re.M)
    warnings = []
    if previous:
        saved = json.loads(previous.read_text())
        if [saved["head"], saved["branch"], saved["worktree"]] != [head, branch, state.hexdigest()]:
            warnings.append("CHANGED_SINCE_SNAPSHOT")
    if not recorded:
        warnings.append("MISSING_BASELINE")
    else:
        if branch != recorded[1]:
            warnings.append("BRANCH_CHANGED")
        if subprocess.run(["git", "merge-base", "--is-ancestor", recorded[2], head],
                          cwd=ROOT, stderr=subprocess.DEVNULL).returncode:
            warnings.append("BASE_NOT_ANCESTOR")
    if git("log", "-1", "--format=%H", "--", HANDOFF).strip() != head:
        warnings.append("HEAD_MOVED_SINCE_HANDOFF")
    if changes:
        warnings.append("DIRTY_CHECKOUT")
    return dict(branch=branch, head=head, changes=changes if show_all else changes[:12],
                worktree=state.hexdigest(), changed=len(changes),
                warnings=warnings, note=note)


def brief_run(directory):
    from lay_progress import run_state

    directory = directory.resolve()
    report = directory / "RESULT.json"
    result = dict(status=run_state(directory), report=str(report))
    if result["status"] not in {"compare", "failed"}:
        return result
    try:
        data = json.loads(report.read_text())
        if not isinstance(data, dict):
            raise ValueError("expected a result object")
    except (OSError, ValueError):
        return dict(result, status="incomplete")

    stats = data.get("tests")
    if isinstance(stats, dict):
        result["counts"] = {key: stats[key] for key in ("selected", "executed", "reused", "passed", "failed")
                            if type(stats.get(key)) is int and stats[key] >= 0}
    failures = data.get("test_failures")
    if isinstance(failures, list) and failures and isinstance(failures[0], dict):
        first = {key: "".join(c for c in value[:160] if c.isprintable())
                 for key in ("target", "test")
                 if isinstance(value := failures[0].get(key), str)}
        if any(first.values()):
            return dict(result, first_failure=first)
    if result["status"] == "failed":
        commands = data.get("commands")
        if isinstance(commands, list):
            for index, command in enumerate(commands, 1):
                if isinstance(command, dict) and type(code := command.get("returncode")) is int and code:
                    return dict(result, first_failure=dict(command=index, returncode=code))
        if "error" in data:
            result["first_failure"] = {"field": "error"}
    return result


def brief(td, previous=None, run=None):
    from lay_cards import SNAPSHOT_FIELDS

    state = resume(show_all=True)
    result = inspect_task(td, compact=True)
    result.update(checkout=str(ROOT), branch=state["branch"], head=state["head"],
                  worktree=state["worktree"], warnings=state["warnings"])
    heading = state["note"][0]
    result["handoff"] = dict(file=HANDOFF, line=1, title=heading[:160])
    if (any(line.startswith(("ПАУЗА", "PAUSED")) for line in state["note"])
            or re.search(rf"\b{td}\b", heading) and re.search(r"\b(?:пауза|paused)\b", heading, re.I)):
        result["warnings"].append("PAUSED")
    authored = [entry[3:] for entry in state["changes"] if entry[3:] not in GENERATED]
    result["changes"] = dict(authored=len(authored), generated=state["changed"] - len(authored))
    result["inspect_first"] = list(dict.fromkeys(result.get("inspect_first", []) + authored))[:12]
    if run is not None:
        result["run"] = brief_run(run)
    if previous is not None:
        saved = json.loads(previous.read_text())
        if (not isinstance(saved, dict) or saved.get("task") != td
                or not all(isinstance(saved.get(key), str) for key in SNAPSHOT_FIELDS)):
            raise ValueError("compare expects a previous brief for " + td)
        drift = [key for key in SNAPSHOT_FIELDS if saved[key] != result[key]]
        if drift:
            result["warnings"].append("CHANGED_SINCE_SNAPSHOT")
        if saved.get("run") != result.get("run"):
            drift.append("run")
        result["drift"] = drift
        if not drift:
            for key in ("register", "evidence", "handoff", "inspect_first", "map_base"):
                result.pop(key, None)
    final = resume()
    if any(state[key] != final[key] for key in ("head", "branch", "worktree")):
        raise ValueError("checkout changed during brief preparation")
    return result


def cards(args):
    from lay_cards import card, load_plan, parallel, template

    state = dict(resume(), checkout=str(ROOT))
    if args.action == "parallel":
        if not 2 <= len(args.plans) <= 16:
            raise ValueError("compare 2 to 16 task plans at once")
        plans = [load_plan(path) for path in args.plans]
        if any(not isinstance(plan.get("task"), str) for plan in plans):
            raise ValueError("each plan must name a TD")
        result = parallel([card(inspect_task(plan["task"]), state, plan) for plan in plans])
    else:
        current = inspect_task(args.number)
        if args.draft:
            return template(current["task"], state)
        result = card(current, state, load_plan(args.plan) if args.plan else None)
    # Never authorize parallel work from a moving registry or file tree.
    final = resume()
    if any(state[key] != final[key] for key in ("head", "branch", "worktree")):
        raise ValueError("checkout changed during card preparation")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    view = sub.add_parser("review", help="show tracked changes and untracked paths, or two commits")
    view.add_argument("base", nargs="?", default="HEAD")
    view.add_argument("tip", nargs="?")
    view.add_argument("--patch", action="store_true")
    saved = sub.add_parser("resume")
    saved.add_argument("--compare", type=Path)
    saved.add_argument("--all", action="store_true")
    task = sub.add_parser("task")
    task.add_argument("number")
    task.add_argument("--index", action="store_true")
    brief_cmd = sub.add_parser("brief", help="read-only task pointers, checkout drift and optional check status")
    brief_cmd.add_argument("number")
    brief_cmd.add_argument("--compare", type=Path, help="previous brief saved outside the checkout")
    brief_cmd.add_argument("--run", type=Path, action="append", default=[], help="one existing dev-check directory")
    packet = sub.add_parser("card", help="small current TD brief or private assignment")
    packet.add_argument("number")
    mode = packet.add_mutually_exclusive_group()
    mode.add_argument("--draft", action="store_true")
    mode.add_argument("--plan", type=Path)
    sub.add_parser("parallel", help="compare explicit plans without starting agents").add_argument(
        "plans", type=Path, nargs="+")
    for action, help_text in (("next", "read-only next check, never starts a test"),
                              ("run", "dispatch one eligible dev-check and wait for checked evidence")):
        guide_cmd = sub.add_parser(action, help=help_text)
        guide_cmd.add_argument("number")
        guide_cmd.add_argument("--compare", type=Path)
        guide_cmd.add_argument("--run", type=Path, action="append", default=[], help="specific dev-check directory")
        guide_cmd.add_argument("--paused", action="store_true")
        guide_cmd.add_argument("--review-fix", action="store_true")
        if action == "run":
            guide_cmd.add_argument("--config", type=Path, help="existing private dev-check worker configuration")
    mark = sub.add_parser("mark", help="emit one local task boundary for a private JSONL ledger")
    mark.add_argument("number")
    for action in ("usage", "report"):
        usage = sub.add_parser(action, help="rollout counters" if action == "usage" else "cost and quality summary")
        usage.add_argument("ledger", type=Path)
        usage.add_argument("main", type=Path)
        usage.add_argument("--review", action="append", default=[], metavar="TD-N=FILE")
        usage.add_argument("--implementation", action="append", default=[], metavar="TD-N=FILE")
        usage.add_argument("--rates", type=Path, help="private model rates per million tokens")
        if action == "report":
            usage.add_argument("--outcomes", type=Path, help="declared TD outcomes for this series")
            usage.add_argument("--run", type=Path, action="append", default=[], help="completed dev-check directory")
    args = parser.parse_args()
    ok = True
    if args.action == "review":
        result = review(args.base, args.tip, args.patch)
    elif args.action == "task":
        result = inspect_task(args.number, args.index)
    elif args.action == "brief":
        if len(args.run) > 1:
            parser.error("brief accepts one --run directory")
        result = brief(args.number, args.compare, args.run[0] if args.run else None)
    elif args.action in {"card", "parallel"}:
        result = cards(args)
        if args.action == "parallel":
            ok = result["compatible"]
        elif args.plan:
            ok = result["ready"]
    elif args.action in {"next", "run"}:
        from lay_progress import guide
        current = inspect_task(args.number)
        state = resume(args.compare)
        runs = [directory.resolve() for directory in args.run]
        result = guide(ROOT, current["task"], state, runs, args.paused, args.review_fix)
        after = resume()
        if any(state[k] != after[k] for k in ("head", "branch", "worktree")):
            result = dict(task=current["task"], next="inspect_drift", command=None, host=None,
                          completed=[], warnings=after["warnings"] + ["CHANGED_DURING_PLAN"])
        result["register_status"] = current["register"].split("|")[2].strip()
        if args.action == "run":
            from lay_batch import dispatch
            result = dispatch(ROOT, state, result, runs, resume, config=args.config)
            ok = result["status"] in {"PASS", "ALREADY_CHECKED"}
    elif args.action == "mark":
        from datetime import datetime, timezone
        from lay_usage import label
        if args.number not in {"end", "pause", "unassigned"}:
            for name in label(args.number).split("+"):
                inspect_task(name)
        result = dict(task=args.number, at=datetime.now(timezone.utc).isoformat(),
                      head=revision("HEAD"))
    elif args.action in {"usage", "report"}:
        if args.rates:
            from lay_cost import priced
            result = priced(args.ledger, args.main, args.review, args.implementation, args.rates)
            ok = result["pricing"]["complete"]
        else:
            from lay_usage import aggregate
            result = aggregate(args.ledger, args.main, args.review, implementations=args.implementation)
        if args.action == "report":
            from lay_report import summary
            result = summary(result, args.ledger, args.outcomes, args.run)
            ok = ok and result["complete"]
    else:
        result = resume(args.compare, args.all)
    if result is not None:
        print(json.dumps(result, ensure_ascii=False, separators=(",", ":")))
    if not ok:
        raise SystemExit(1)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
