"""Bounded task declarations and an overlap check for simultaneous work."""

from itertools import combinations
import json
from pathlib import Path
import re
import stat


ROOT = Path(__file__).resolve().parents[1]
MAX_PLAN_BYTES = 16 * 1024
MAX_ITEMS = 32
TD = re.compile(r"TD-[1-9][0-9]*")
COMMIT = re.compile(r"[0-9a-f]{40}(?:[0-9a-f]{24})?")
WORKTREE = re.compile(r"[0-9a-f]{64}")
RESOURCE = re.compile(r"[a-z][a-z0-9_-]*:[a-z0-9][a-z0-9._-]*(?:/[a-z0-9][a-z0-9._-]*)*")
CONTROL = re.compile(r"[\x00-\x1f\x7f-\x9f\u2028\u2029\ud800-\udfff]")
TEXT_FIELDS = ("implementer", "reviewer", "first_failure", "next_step")
LIST_FIELDS = {
    "allowed_files": 0, "read_files": 0, "depends_on": 0, "resources": 0,
    "controls": 2, "invariants": 1, "acceptance": 1, "evidence": 1,
}
DETAILS = {
    "rejected_hypotheses": ("hypothesis", "evidence", "revisit_when"),
    "feedback": ("finding", "evidence", "required_check"),
}
DRIFT = {"CHANGED_SINCE_SNAPSHOT", "BRANCH_CHANGED", "BASE_NOT_ANCESTOR", "MISSING_BASELINE"}
SNAPSHOT_FIELDS = ("checkout", "branch", "head", "worktree")


def _unique_object(pairs):
    record = {}
    for key, value in pairs:
        if key in record:
            raise ValueError(f"duplicate JSON key {key[:80]!r}")
        record[key] = value
    return record


def _invalid_constant(value):
    raise ValueError(f"invalid JSON constant {value}")


def load_plan(path: Path):
    """Read a bounded private JSON object with unique keys at every level."""
    if not path.is_file():
        raise ValueError("a plan must be a regular file")
    with path.open("rb") as stream:
        raw = stream.read(MAX_PLAN_BYTES + 1)
    if len(raw) > MAX_PLAN_BYTES:
        raise ValueError(f"a plan may contain at most {MAX_PLAN_BYTES} bytes")
    try:
        plan = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_object,
                          parse_constant=_invalid_constant)
    except RecursionError as exc:
        raise ValueError("JSON plan is nested too deeply") from exc
    if not isinstance(plan, dict):
        raise ValueError("a plan must be a JSON object")
    return plan


def _checkout_root(name):
    root = Path(name)
    try:
        canonical = str(root) == name and root.is_absolute() and root.resolve() == root and root.is_dir()
    except (OSError, RuntimeError) as exc:
        raise ValueError("could not resolve the checkout directory") from exc
    if not canonical:
        raise ValueError("the checkout path must be a canonical directory")
    return root


def template(task: str, state: dict):
    """Prepare private plan fields from the caller's current checkout snapshot."""
    checkout = _checkout_root(state.get("checkout", str(ROOT)))
    return dict(task=task, checkout=str(checkout), branch=state["branch"],
                head=state["head"], worktree=state["worktree"],
                **{name: "" for name in TEXT_FIELDS},
                **{name: [] for name in (*LIST_FIELDS, *DETAILS)})


def _text(value, label):
    if (not isinstance(value, str) or not value or value.strip() != value
            or len(value) > 512 or CONTROL.search(value)):
        raise ValueError(f"{label} must be a nonempty single line of up to 512 characters")
    return value


def _strings(items, label, minimum=0):
    if not isinstance(items, list) or not minimum <= len(items) <= MAX_ITEMS:
        raise ValueError(f"{label} must be an array of {minimum} to {MAX_ITEMS} entries")
    values = [_text(value, label) for value in items]
    if len(set(values)) != len(values):
        raise ValueError(f"{label} contains duplicate entries")
    return values


def _details(value, name, fields):
    if not isinstance(value, list) or len(value) > MAX_ITEMS:
        raise ValueError(f"{name} must be an array of up to {MAX_ITEMS} entries")
    rows = []
    for index, row in enumerate(value):
        label = f"{name}[{index}]"
        keys = set(row) if isinstance(row, dict) else set()
        required = set(fields)
        allowed = required | {"fix_evidence"} if name == "feedback" else required
        if not required <= keys <= allowed:
            raise ValueError(f"{label} must supply {', '.join(fields)}")
        record = {field: _text(row[field], f"{label}.{field}") for field in fields}
        if "fix_evidence" in row:
            record["fix_evidence"] = _strings(row["fix_evidence"], f"{label}.fix_evidence")
        rows.append(record)
    return rows


def _path(root, name):
    parts = name.split("/")
    if (any(part in {"", ".", ".."} or part.casefold() == ".git" for part in parts)
            or any(symbol in name for symbol in "*?[]{}\\:$") or name.startswith("~")):
        raise ValueError(f"scope must use exact checkout-relative files, found {name!r}")
    path = root.joinpath(*parts)
    try:
        if path.resolve() != path:
            raise ValueError(f"scope contains a symlink alias {name!r}")
        metadata = path.stat()
    except FileNotFoundError:
        return
    except (OSError, RuntimeError) as exc:
        raise ValueError(f"could not resolve scoped file {name!r}") from exc
    if not stat.S_ISREG(metadata.st_mode) or metadata.st_nlink != 1:
        raise ValueError(f"scope must use ordinary files without aliases, found {name!r}")


def _overlap(left, right):
    return left == right or left.startswith(right + "/") or right.startswith(left + "/")


def _assignment(plan, number, state):
    if not isinstance(plan, dict):
        raise ValueError("a plan must be a JSON object")
    required = {"task", *SNAPSHOT_FIELDS, *TEXT_FIELDS, *LIST_FIELDS}
    missing = required - plan.keys()
    if missing:
        raise ValueError("the plan is missing " + ", ".join(sorted(missing)))
    if plan.keys() - required - DETAILS.keys():
        raise ValueError("the plan contains unknown fields")
    if plan["task"] != number:
        raise ValueError("the plan names a different task")
    changed = [key for key in SNAPSHOT_FIELDS if plan[key] != state[key]]
    if changed:
        raise ValueError(f"the plan is stale against the current snapshot ({', '.join(changed)})")
    root = _checkout_root(state["checkout"])
    assignment = {key: plan[key] for key in ("task", *SNAPSHOT_FIELDS)}
    assignment.update((key, _text(plan[key], key)) for key in TEXT_FIELDS)
    assignment.update((key, _strings(plan[key], key, minimum))
                      for key, minimum in LIST_FIELDS.items())
    assignment.update((key, _details(plan.get(key, []), key, fields))
                      for key, fields in DETAILS.items())
    if (assignment["implementer"].casefold().split() == assignment["reviewer"].casefold().split()):
        raise ValueError("the implementer and reviewer must be distinct")
    paths = sorted(set(assignment["allowed_files"]) | set(assignment["read_files"]))
    for path in paths:
        _path(root, path)
    if any(_overlap(left, right) for left, right in combinations(paths, 2)):
        raise ValueError("the plan claims a file and a path beneath that file")
    for dependency in assignment["depends_on"]:
        if not TD.fullmatch(dependency) or dependency == number:
            raise ValueError(f"invalid task dependency {dependency!r}")
    for resource in assignment["resources"]:
        if (not RESOURCE.fullmatch(resource) or
                (resource.startswith("gui:") and resource.count("/") != 1)):
            raise ValueError(f"invalid exclusive resource {resource!r}")
    return assignment


def _excerpt(text, maximum):
    return text if len(text) <= maximum else text[:maximum - 1] + "…"


def _context(task):
    context = {key: task[key] for key in ("section_count", "map_base", "recheck_count") if key in task}
    for key, sections, lines in (("handoff", 1, 5), ("history", 2, 3)):
        context[key] = [dict(file=note["file"], line=note["line"], title=_excerpt(note["title"], 180),
                             excerpt=[_excerpt(line, 180) for line in note["excerpt"][:lines]])
                        for note in task.get(key, [])[:sections]]
    for key in ("inspect_first", "recheck_paths"):
        if key in task:
            context[key] = task[key][:12]
    return context


def card(task, state, plan=None):
    """Keep the registry row and source excerpts distinct from a private plan."""
    number = task["task"]
    checkout = state.get("checkout", str(ROOT))
    result = dict(task=number, register=_excerpt(task["register"], 768),
                  checkout=checkout, branch=state["branch"], head=state["head"],
                  worktree=state["worktree"], warnings=list(state["warnings"]),
                  context=_context(task), assignment=None, return_to=None, ready=False, blockers=[])
    if "register_source" in task:
        result["register_source"] = task["register_source"]
    blockers = result["blockers"]
    if plan is None:
        blockers.append("a private plan was not supplied")
        return result
    if not COMMIT.fullmatch(state["head"]) or not WORKTREE.fullmatch(state["worktree"]):
        blockers.append("the checkout snapshot is incomplete")
    blockers.extend(f"checkout warning {warning}" for warning in result["warnings"] if warning in DRIFT)
    try:
        assignment = _assignment(plan, number, result)
    except ValueError as exc:
        blockers.append(str(exc))
        return result
    result["assignment"] = assignment
    result["ready"] = not blockers
    if result["ready"] and any(not item.get("fix_evidence") for item in assignment["feedback"]):
        result["return_to"] = assignment["implementer"]
    return result


def _file_conflicts(left, right):
    return sorted({a if a == b else f"{a} <> {b}"
                   for a in left for b in right if _overlap(a, b)})


def parallel(cards):
    """Compare complete declarations bound to one supplied checkout snapshot."""
    tasks = [item["task"] for item in cards]
    blockers = []
    if len(cards) < 2:
        blockers.append("supply at least two task cards")
    if len(set(tasks)) != len(tasks):
        blockers.append("a task appears more than once")
    snapshots = {tuple(item[key] for key in SNAPSHOT_FIELDS) for item in cards}
    if len(snapshots) > 1:
        blockers.append("the cards come from different checkout snapshots")
    for item in cards:
        if not item["ready"]:
            blockers.extend(f"{item['task']} is blocked by {reason}" for reason in item["blockers"])
    if len(snapshots) > 1:
        return dict(compatible=False, tasks=tasks, blockers=blockers)
    scopes = [item["assignment"] for item in cards if item["ready"]]
    for left, right in combinations(scopes, 2):
        a, b = left["task"], right["task"]
        if b in left["depends_on"]:
            blockers.append(f"{a} depends on {b}")
        if a in right["depends_on"]:
            blockers.append(f"{b} depends on {a}")
        resources = sorted(set(left["resources"]) & set(right["resources"]))
        if resources:
            blockers.append(f"{a} and {b} both claim " + ", ".join(resources))
        for lhs, rhs, field in ((left, right, "allowed_files"), (left, right, "read_files"),
                                (right, left, "read_files")):
            paths = _file_conflicts(lhs["allowed_files"], rhs[field])
            if paths:
                action = "writes" if field == "allowed_files" else "reads"
                blockers.append(f"{lhs['task']} writes files that {rhs['task']} {action} ({', '.join(paths)})")
    return dict(compatible=not blockers, tasks=tasks, blockers=blockers)
