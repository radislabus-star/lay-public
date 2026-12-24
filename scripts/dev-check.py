#!/usr/bin/env python3
"""One remote-only development check; existing release gates are unchanged."""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts"))
from field_integration_scope import build_receipt, verify_snapshot_receipt
from test_lanes.compact import diagnostic
from test_lanes.contracts import ContractError
from test_lanes import focused, reuse, sample, tooling
CONFIG = Path.home() / ".config/lay/development.json"
SAFE_REMOTE = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_.@-]*\Z")
SAFE_PATH = re.compile(r"/[A-Za-z0-9_./-]+\Z")
SNAPSHOT_EXCLUDES = ("graphify-out/memory/", "graphify-out/reflections/")
SELF_TESTS = ["tests.test_dev_check", "tests.test_focused_lanes",
              "tests.test_ime_client_harness", "tests.test_test_lanes",
              "tests.test_resource_guard", "tests.test_field_integration_scope",
              "tests.test_component_checks", "tests.test_lay_work", "tests.test_lay_cost",
              "tests.test_lay_cards", "tests.test_lay_batch", "tests.test_lay_report"]


def git(*args: str, root: Path = ROOT) -> str:
    return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.PIPE).decode()


def changed_paths(root: Path, base: str | None = None) -> list[str]:
    # --no-renames preserves both deletion and addition; NUL is filename-safe.
    paths = set(git("diff", "--name-only", "--no-renames", "-z", "--cached", "--",
                    root=root).split("\0"))
    paths.update(git("diff", "--name-only", "--no-renames", "-z", "--", root=root).split("\0"))
    if base:
        commit = git("rev-parse", "--verify", "--end-of-options", f"{base}^{{commit}}", root=root).strip()
        paths.update(git("diff", "--name-only", "--no-renames", "-z", commit,
                         "HEAD", "--", root=root).split("\0"))
    paths.update(git("ls-files", "--others", "--exclude-standard", "-z",
                     root=root).split("\0"))
    return sorted(paths - {""})


def targets_in(root: Path) -> list[str]:
    cargo = (root / "Cargo.toml").read_text()
    if re.search(r"^\s*(?:\[\[test\]\]|autotests\s*=)", cargo, re.MULTILINE):
        raise ValueError("custom Cargo integration layout requires broad verification")
    targets = {f"test:{path.stem}" for path in (root / "tests").glob("*.rs")}
    targets.update(f"test:{path.parent.name}" for path in (root / "tests").glob("*/main.rs"))
    return sorted(targets)


def plan(paths: list[str], root: Path = ROOT, *, allow_tooling: bool = True) -> dict:
    common = {"scope": "development_only_not_release", "changed": paths,
              "runtime_authority_changed": False}
    if not paths:
        return {**common, "mode": "none", "targets": [], "reason": "no changes"}
    if allow_tooling and tooling.worktree_only(root, paths):
        return {**common, "mode": "tooling", "scope": tooling.SCOPE, "targets": [],
                "reason": "known offline Python tooling paths", "release_credit": False}
    ime = "src/bin/lay_ibus_engine"
    if all(path == ime + ".rs" or path.startswith(ime + "/") for path in paths):
        # Other binary/library imports would invalidate the private-owner rule.
        for path in (root / "src").rglob("*.rs"):
            relative = path.relative_to(root).as_posix()
            if relative == ime + ".rs" or relative.startswith(ime + "/"):
                continue
            source = path.read_text()
            if "lay_ibus_engine" in source or re.search(r"include!\s*\(\s*concat!", source):
                return {**common, "mode": "all", "targets": [],
                        "reason": f"uncertain cross-owner source dependency: {relative}"}
        try:
            integration = targets_in(root)
        except ValueError as error:
            return {**common, "mode": "all", "targets": [], "reason": str(error)}
        return {**common, "mode": "focused",
                "selection": focused.AFFECTED_IME,
                "targets": [focused.IME_TARGET, *integration],
                "reason": "private IME owner plus all integration contracts"}
    return {**common, "mode": "all", "targets": [],
            "reason": "verify full manifest, select execution by worker dependencies and confirmed results"}


def file_list(root: Path) -> list[str]:
    names = set(git("ls-files", "-co", "--exclude-standard", "-z", root=root).split("\0"))
    return sorted(name for name in names if name and os.path.lexists(root / name)
                  and not name.startswith(SNAPSHOT_EXCLUDES)
                  and name not in {"graphify-out/.graphify_python", "graphify-out/.vocab.txt",
                                   "graphify-out/.graphify_learning.json"})


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


def write_json(path: Path, payload: dict) -> None:
    with path.open("x") as stream:
        json.dump(payload, stream, indent=2, sort_keys=True)
        stream.write("\n")


def inventory(rows):
    result = {}
    for row in rows:
        name, mode, fingerprint = row["path"], row["mode"], row["sha256"]
        if (not isinstance(name, str) or not name or name in result
                or type(mode) is not int or not 0 <= mode <= 0o777
                or not re.fullmatch("[0-9a-f]{64}", fingerprint)):
            raise ValueError("invalid input inventory")
        result[name] = f"{mode}:{fingerprint}"
    if not result:
        raise ValueError("empty input inventory")
    return result


def affected_paths(plan):
    """Validate and join the current, prior and review-delta paths."""
    review = plan.get("review", {})
    prior = review.get("prior_changes", [])
    diff = review.get("changes", {})
    if diff is None and review.get("basis") == "unknown":
        diff = {}
    if not isinstance(diff, dict):
        raise ValueError("invalid review delta")
    for paths in (plan["changed"], prior, list(diff)):
        if not isinstance(paths, list) or not all(isinstance(p, str) and p for p in paths):
            raise ValueError("invalid scope in completed check")
    return sorted(set(plan["changed"]) | set(prior) | set(diff))


def all_commands(plan):
    mode = "--no-reuse-confirmed" if plan.get("fresh") else "--reuse-confirmed"
    paths = affected_paths(plan)
    suites = reuse.DESKTOP_SUITES
    if plan.get("review", {}).get("basis") != "unknown":
        suites = suites.intersection(paths)
    modules = [path[:-3].replace("/", ".") for path in sorted(suites)]
    checks = [["python3", "-m", "unittest", *modules]] if modules else []
    return [*checks, ["scripts/cargo-guard.sh", "fmt", "--all", "--check"],
            ["scripts/check-lay-tests.sh", "self-test"],
            *tooling.diagnostics_commands(paths),
            ["scripts/check-lay-tests.sh", "all", mode]]


def check_all(result, registry):
    """Require the exact commands and Rust manifest partition."""
    commands = result["commands"]
    expected = all_commands(result["plan"])
    lane = expected[-1]
    if (len(commands) != len(expected) or any(row["returncode"] != 0 for row in commands)
            or [row["argv"] for row in commands[:-1]] != expected[:-1]
            or commands[-1]["argv"][:len(lane)] != lane):
        raise ValueError("incomplete command sequence")
    selected = [t for t in registry["tests"] if t["lane"] in ("correctness", "package")]
    counts = Counter(t["target"] for t in selected)
    units = Counter(t["target"] for t in selected if t["lane"] == "correctness"
                    and t["target"].startswith(("bin:", "lib:")))
    coverage, tests = result["coverage"], result["tests"]
    reused = coverage["reused_by_target"]
    ran = coverage["executed_targets"]
    if (not selected or coverage["verdict"] != "PASS" or coverage["infrastructure_failures"] != 0
            or coverage["selected_by_lane"] != dict(Counter(t["lane"] for t in selected))
            or not isinstance(reused, dict) or ran != sorted(set(counts) - set(reused))
            or any(type(n) is not int or n <= 0 or n != units[t] or n != counts[t]
                   for t, n in reused.items())
            or (result["plan"].get("fresh") and reused)
            or not all(type(tests[k]) is int for k in ("selected", "passed", "executed", "reused", "failed"))
            or tests["selected"] != len(selected) or tests["failed"] != 0
            or tests["reused"] != sum(reused.values()) or tests["passed"] != tests["executed"]
            or tests["executed"] != len(selected) - sum(reused.values())):
        raise ValueError("incomplete or inconsistent test coverage")


def check_tooling(result, request):
    """Bind a tooling completion to the frozen inputs and exact Python commands."""
    commands = result["commands"]
    if (result["scope"] != tooling.SCOPE or result["release_credit"] is not False
            or result["runtime_authority_changed"] is not False
            or result["plan"] != request["plan"] or result["source_head"] != request["source_head"]
            or result["archive_sha256"] != request["archive_sha256"]
            or result["inventory_sha256"] != reuse.digest(request["files"])
            or result["returncode"] != 0 or result["verdict"] != "PASS"
            or {"coverage", "reuse_changes", "tests"} & result.keys()
            or [row["argv"] for row in commands] != tooling.commands(request["plan"]["changed"])
            or any(row["returncode"] != 0 for row in commands)):
        raise ValueError("incomplete tooling completion")


def affected_ime_coverage(summary, plan, status):
    if (not summary or summary["schema"] != focused.SUMMARY_SCHEMA
            or summary["scope"] != "development-only-not-release"
            or summary["selection"] != focused.AFFECTED_IME
            or summary["release_receipt"] is not False
            or summary["runtime_authority_changed"] is not False
            or summary["requested_targets"] != sorted(plan["targets"])
            or summary["verdict"] not in {"PASS", "FAIL"}
            or (not status and summary["verdict"] != "PASS")):
        raise ValueError("missing completed affected IME evidence")
    timings = summary["elapsed_by_target_seconds"]
    omitted = summary["omitted_targets"]
    if (not isinstance(timings, dict) or not isinstance(omitted, dict)
            or focused.IME_TARGET not in timings
            or sorted([*timings, *omitted]) != sorted(plan["targets"])
            or any(not target.startswith("test:")
                   or reason not in {focused.IGNORED_ONLY, focused.EMPTY_HARNESS}
                   for target, reason in omitted.items())
            or not all(type(summary[k]) is int for k in ("selected", "executed", "passed", "failed"))
            or not 0 < summary["executed"] == summary["selected"]
            or summary["passed"] < 0 or summary["failed"] < 0
            or summary["passed"] + summary["failed"] != summary["executed"]
            or (summary["verdict"] == "PASS") != (summary["failed"] == 0)):
        raise ValueError("incomplete or inconsistent affected IME coverage")
    return {"executed_targets": sorted(timings), "omitted_targets": omitted}


def verified_run(directory, root):
    request, result, transport = [json.loads((directory / f"{name}.json").read_text())
                                  for name in ("request", "RESULT", "transport")]
    files = inventory(request["files"])
    path = "scripts/test-lanes/manifest.json"
    registry = (root / path).read_bytes()
    if (request["schema"] != "lay.development-snapshot.v1" or request["action"] != "check"
            or request["plan"]["mode"] != "all" or result["plan"] != request["plan"]
            or request["source_head"] != result["source_head"]
            or request["archive_sha256"] != result["archive_sha256"]
            or result["inventory_sha256"] != reuse.digest(request["files"])
            or transport["result_fetched"] is not True or transport["returncode"] != 0
            or result["returncode"] != 0 or result["verdict"] != "PASS"
            or files[path].split(":")[1] != hashlib.sha256(registry).hexdigest()):
        raise ValueError("missing completed all-target evidence")
    check_all(result, json.loads(registry))
    return files, affected_paths(request["plan"])


def read_sample(path, plan):
    """Validate the selected identities. A diagnostic never qualifies for --since-pass."""
    data = json.loads(path.read_bytes())
    stats = data["stats"]
    registry = ROOT / "scripts/test-lanes/manifest.json"
    expected = list(sample.representatives(json.loads(registry.read_bytes()), plan["round"]))
    rows = data["groups"]
    if (data["schema"] != "lay.development-sample.v1" or data["release_credit"] is not False
            or data["manifest_sha256"] != digest(registry)
            or stats["jobs"] != plan["jobs"] or stats["round"] != plan["round"]
            or len(rows) != len(expected) or len(rows) != stats["selected"]
            or any(r["status"] not in ("ok", "FAILED") or any(r[k] != v for k, v in e.items())
                   for r, e in zip(rows, expected))):
        raise ValueError("unexpected sample scope")
    failures = [dict(target=r["target"], test=r["name"]) for r in rows if r["status"] == "FAILED"]
    if (len(failures) != stats["failed"] or len(rows) - len(failures) != stats["passed"]
            or stats["eligible"] != sum(r["size"] for r in expected)
            or stats["unsampled_units"] != stats["eligible"] - len(rows)
            or stats["serial"] != sum(map(sample.serial, expected))):
        raise ValueError("inconsistent sample counts")
    return stats, failures


def after_review(root, directory):
    """Only choose how to *ask* the worker. Never use a local report to grant a hit."""
    try:
        before, prior = verified_run(directory, root)
    except (OSError, AttributeError, KeyError, TypeError, ValueError):
        return {"basis": "unknown", "changes": None}
    current = {}
    for name in file_list(root):
        path = root / name
        if path.is_symlink() or not path.is_file():
            raise ValueError("unsupported snapshot member")
        current[name] = f"{path.stat().st_mode & 0o777}:{digest(path)}"
    changes = reuse.input_diff(before, current)
    basis = ("unchanged" if not changes else "notes" if changes.keys() <= reuse.NOTES
             else "verify_dependencies")
    return {"basis": basis, "changes": changes, "prior_changes": prior, "inventory": reuse.digest(current)}


def snapshot(root: Path, archive: Path, selected: dict) -> dict:
    def assert_plan_current():
        if (git("rev-parse", "HEAD", root=root).strip() != selected["source_head"]
                or changed_paths(root, selected.get("base")) != selected["changed"]):
            raise ValueError("planning inputs changed before/during snapshot; replan before executing")
        if selected.get("mode") == "tooling" and not tooling.worktree_only(root, selected["changed"]):
            raise ValueError("tooling paths changed type or status; replan before executing")

    assert_plan_current()
    field_scope = build_receipt(root, selected["source_head"], changed_paths)
    names = file_list(root)
    rows = []
    with tarfile.open(archive, "w") as bundle:
        for name in names:
            path = root / name
            if path.is_symlink() or not path.is_file() or ".git" in Path(name).parts:
                raise ValueError(f"unsupported snapshot member: {name}")
            data = path.read_bytes()
            info = tarfile.TarInfo(name)
            metadata = path.stat()
            info.size, info.mode = len(data), metadata.st_mode & 0o777
            info.mtime = metadata.st_mtime
            info.pax_headers["mtime"] = f"{metadata.st_mtime_ns // 1000000000}.{metadata.st_mtime_ns % 1000000000:09d}"
            bundle.addfile(info, io.BytesIO(data))
            rows.append({"path": name, "sha256": hashlib.sha256(data).hexdigest(),
                         "mode": info.mode})
        # Reject concurrent edits rather than attribute a mixed snapshot to HEAD.
        if names != file_list(root) or any(digest(root / row["path"]) != row["sha256"]
                                          or (root / row["path"]).stat().st_mode & 0o777 != row["mode"]
                                          for row in rows):
            raise ValueError("source changed during snapshot; do not execute this archive")
        assert_plan_current()
        review = selected.get("review")
        if review and review["changes"] is not None and review["inventory"] != reuse.digest(inventory(rows)):
            raise ValueError("source changed after review planning")
    provenance = {"schema": "lay.development-snapshot.v1", "source_head": selected["source_head"],
                  "archive_sha256": digest(archive), "files": rows, "plan": selected}
    if field_scope is not None:
        provenance["field_integration_scope"] = field_scope
    verify_snapshot_receipt(provenance, root)
    return provenance


def load_config(path: Path) -> dict:
    config = json.loads(path.read_text())
    remote = config["remote"]
    if not isinstance(remote, str) or not SAFE_REMOTE.fullmatch(remote):
        raise ValueError("remote must be a plain SSH host or user@host, never options")
    for key in ("runs_dir", "target_dir"):
        value = config[key]
        if (not isinstance(value, str) or not SAFE_PATH.fullmatch(value)
                or ".." in Path(value).parts or len(Path(value).parts) < 4):
            raise ValueError(f"{key} must be an explicit scoped absolute path")
        if any(mask in value + "/" for mask in
               ("/.cache/lay/", "/.config/lay/", "/.local/share/lay/")):
            raise ValueError(f"{key} is masked by the existing test sandbox; use a projects directory")
    return config


def ssh(remote: str, argv: list[str], **kwargs):
    kwargs.setdefault("capture_output", True)
    return subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10",
                           "--", remote, shlex.join(argv)], check=True, **kwargs)


def assert_remote(origin: str) -> None:
    if not origin or Path("/etc/machine-id").read_text().strip() == origin:
        raise ValueError("refusing local build/test execution: distinct remote machine required")


BOOTSTRAP = """import hashlib,json,pathlib,tarfile
p=pathlib.Path(__import__('sys').argv[1]); req=json.loads((p/'request.json').read_text())
h=hashlib.sha256()
with (p/'source.tar').open('rb') as f:
 for chunk in iter(lambda:f.read(1048576),b''): h.update(chunk)
if h.hexdigest()!=req['archive_sha256']:raise ValueError('snapshot checksum mismatch')
with tarfile.open(p/'source.tar') as t:
 names=t.getnames()
 if len(names)!=len(set(names)):raise ValueError('duplicate snapshot members')
 if not all(m.isfile() and not pathlib.PurePosixPath(m.name).is_absolute() and '..' not in pathlib.PurePosixPath(m.name).parts and '.git' not in pathlib.PurePosixPath(m.name).parts for m in t):raise ValueError('unsafe archive member')
 root=p/'source'
 root.mkdir(mode=0o700)
 t.extractall(root, filter='data')
 # The data filter removes group write and some execute bits. The worker
 # verifies the original permissions as well as hashes before using this tree.
 for m in t:
  (root/m.name).chmod(m.mode & 0o777)
"""


def run_remote(args, selected: dict) -> int:
    config = load_config(args.config)
    origin = Path("/etc/machine-id").read_text().strip()
    remote_id = ssh(config["remote"], ["cat", "/etc/machine-id"],
                    capture_output=True, text=True).stdout.strip()
    if not remote_id or remote_id == origin:
        raise ValueError("SSH destination is the local machine; no tests started")
    cache = Path.home() / ".cache/lay/development"
    cache.mkdir(parents=True, exist_ok=True)
    result = Path(tempfile.mkdtemp(prefix="run-", dir=cache))
    started = time.monotonic()
    archive = result / "source.tar"
    provenance = snapshot(ROOT, archive, selected)
    provenance.update(action=args.action, origin_machine_id=origin,
                      remote_machine_id=remote_id, target_dir=config["target_dir"],
                      client_config=args.client_config,
                      workspace_dir=config["runs_dir"] + "/workspace")
    write_json(result / "request.json", provenance)
    ssh(config["remote"], ["mkdir", "-p", config["runs_dir"]])
    remote_run = ssh(config["remote"], ["mktemp", "-d", config["runs_dir"] + "/run-XXXXXX"],
                     capture_output=True, text=True).stdout.strip()
    if not remote_run.startswith(config["runs_dir"] + "/run-") or not SAFE_PATH.fullmatch(remote_run):
        raise ValueError("unexpected remote staging path")
    subprocess.run(["scp", "-q", "--", str(archive), str(result / "request.json"),
                    f"{config['remote']}:{remote_run}/"], check=True, capture_output=True)
    ssh(config["remote"], ["python3", "-c", BOOTSTRAP, remote_run])
    command = ["env", "LAY_RESOURCE_PROFILE=dedicated-20cpu", "CARGO_BUILD_JOBS=20",
               "RUST_TEST_THREADS=1", "CARGO_TARGET_DIR=" + config["target_dir"],
               remote_run + "/source/scripts/lay-resource-guard.sh", "--", "python3",
               remote_run + "/source/scripts/dev-check.py", "_worker", "--request",
               remote_run + "/request.json"]
    with (result / "run.log").open("x") as log:
        completed = subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10",
                                    "--", config["remote"], shlex.join(command)],
                                   stdout=log, stderr=subprocess.STDOUT)
    # Artifacts stay remote; fetch only the compact authoritative completion.
    fetched = subprocess.run(["scp", "-q", "--", f"{config['remote']}:{remote_run}/RESULT.json",
                              str(result / "RESULT.json")], capture_output=True)
    write_json(result / "transport.json", {"remote_run": remote_run,
               "remote": config["remote"], "returncode": completed.returncode,
               "result_fetched": fetched.returncode == 0,
               "elapsed_seconds": time.monotonic() - started})
    receipt = json.loads((result / "RESULT.json").read_text()) if fetched.returncode == 0 else None
    if (args.action == "check" and selected["mode"] in {"all", "tooling"} and completed.returncode == 0
            and receipt and receipt.get("verdict") == "PASS"):
        completion = "all-target" if selected["mode"] == "all" else "tooling"
        try:
            if selected["mode"] == "all":
                verified_run(result, ROOT)
            else:
                check_tooling(receipt, provenance)
        except (OSError, AttributeError, KeyError, TypeError, ValueError):
            receipt = dict(receipt, verdict="BLOCKED", error=f"unable to verify {completion} completion")
    if args.compact:
        status = (receipt.get("verdict", "FAIL") if completed.returncode == 0 else "FAIL") if receipt else "BLOCKED"
        summary = {"status": status, "scope": "development_only_not_release",
                   "tests": receipt.get("tests") if receipt else None,
                   "seconds": round(time.monotonic() - started, 1),
                   "report": str(result / "RESULT.json"), "log": str(result / "run.log")}
        if args.action == "check" and selected["mode"] == "tooling":
            summary.update(scope=tooling.SCOPE, release_credit=False, tests=None)
            if status == "PASS":
                summary["rust"] = "NOT_RUN"
        else:
            coverage = receipt.get("coverage", {}) if receipt else {}
            if isinstance(coverage, dict) and "omitted_targets" in coverage:
                summary["omitted_targets"] = coverage["omitted_targets"]
        if args.action == "sample":
            summary.update(scope="unit_sample_only", release_credit=False,
                           sample=remote_run + "/tests/SAMPLE.json")
        if args.action == "self-test" and status == "PASS":
            with (result / "run.log").open("rb") as log:
                log.seek(max(0, log.seek(0, os.SEEK_END) - 1024))
                total = re.search(rb"Ran (\d+) tests? in [^\n]+\s+OK(?: \(skipped=(\d+)\))?", log.read())
            if total:
                summary["tests"] = {"run": int(total[1]), "skipped": int(total[2] or 0)}
        if status != "PASS":
            failed = next((item["argv"] for item in (receipt or {}).get("commands", [])
                           if item.get("returncode")), [])
            summary["failed_step"] = failed[:2]
            summary["failures"] = [
                {key: str(row[key])[:180] for key in ("target", "test") if key in row}
                if isinstance(row, dict) else str(row)[:180]
                for row in (receipt or {}).get("test_failures", [])[:3]
            ]
            summary["error"] = str((receipt or {}).get("error") or (
                "remote result unavailable" if receipt is None else ""))[:240]
            summary["diagnostic"] = diagnostic(result / "run.log")
        print(json.dumps(summary, ensure_ascii=False, separators=(",", ":")), flush=True)
    else:
        print(f"development_check rc={completed.returncode} local={result} remote={remote_run}", flush=True)
    if receipt is not None and not args.compact:
        print(json.dumps({key: receipt.get(key) for key in
                          ("verdict", "scope", "elapsed_seconds", "commands", "error")}, indent=2))
    return completed.returncode or (0 if receipt and receipt.get("verdict") == "PASS" else 1)


def prepare_workspace(req: dict, request_path: Path) -> None:
    """Reuse one Cargo source path, exclusively inside the existing heavy lease."""
    workspace = Path(req["workspace_dir"])
    expected = request_path.parent.parent / "workspace"
    if workspace != expected or workspace.is_symlink():
        raise ValueError("workspace must be the runner-owned sibling of this run")
    marker = workspace.parent / ".workspace-owner"
    owner = "lay-development-snapshot-v1\n"
    if not marker.exists():
        if workspace.exists():
            raise ValueError("refusing an existing unowned workspace")
        with marker.open("x") as stream:
            stream.write(owner)
    if marker.is_symlink() or marker.read_text() != owner:
        raise ValueError("invalid workspace ownership marker")
    if ROOT == workspace:
        return
    workspace.mkdir(exist_ok=True)
    # This is a disposable owned mirror, NOT a user checkout. Prior source
    # archives stay in sibling run directories for recovery and attribution.
    # An older snapshot can have new contents. Cargo must see worker mtimes
    # on changed files. Unchanged files keep their local timestamps.
    subprocess.run(["rsync", "-a", "--no-times", "--checksum", "--delete", "--exclude=.git", "--",
                    str(ROOT) + "/", str(workspace) + "/"], check=True)
    os.execv(sys.executable, [sys.executable, str(workspace / "scripts/dev-check.py"),
                             "_worker", "--request", str(request_path)])


def worker(request_path: Path) -> int:
    req = json.loads(request_path.read_text())
    assert_remote(req["origin_machine_id"])
    if any(os.environ.get(key) != value for key, value in {
        "LAY_RESOURCE_GUARD_ACTIVE": "1", "LAY_RESOURCE_LEASE_HELD": "1",
        "LAY_RESOURCE_PROFILE": "dedicated-20cpu", "CARGO_BUILD_JOBS": "20",
        "RUST_TEST_THREADS": "1", "CARGO_TARGET_DIR": req["target_dir"],
    }.items()):
        raise ValueError("remote resource guard contract missing")
    run = request_path.parent
    if (run / "RESULT.json").exists():
        raise ValueError("run already completed; create a fresh run")
    for row in req["files"]:
        path = ROOT / row["path"]
        if digest(path) != row["sha256"] or path.stat().st_mode & 0o777 != row["mode"]:
            raise ValueError(f"remote snapshot drift: {row['path']}")
    verify_snapshot_receipt(req, ROOT)
    prepare_workspace(req, request_path)
    with (run / "EXECUTION_STARTED").open("x") as stream:
        stream.write("single execution; a failed run is never retried in place\n")
    # Existing lane provenance needs a Git root. This empty metadata commit is
    # explicitly NOT the source commit; canonical source identity is in request.
    if not (ROOT / ".git").exists():
        subprocess.run(["git", "init", "-q", str(ROOT)], check=True)
        subprocess.run(["git", "-c", "user.name=Lay development snapshot", "-c",
                        "user.email=lay-snapshot@invalid", "-c", "commit.gpgsign=false",
                        "commit", "--allow-empty", "-qm", "Snapshot metadata; source identity in request.json"],
                       cwd=ROOT, check=True)
    selected = req["plan"]
    affected_ime = (req["action"] == "check" and selected["mode"] == "focused"
                    and selected.get("selection") == focused.AFFECTED_IME)
    tooling_check = req["action"] == "check" and selected["mode"] == "tooling"
    result = {"scope": "development_only_not_release", "source_head": req["source_head"],
              "inventory_sha256": reuse.digest(req["files"]),
              "archive_sha256": req["archive_sha256"], "plan": selected,
              "runtime_authority_changed": False, "commands": []}
    started = time.monotonic()
    if req["action"] == "self-test":
        commands = [["python3", "-m", "unittest", "-v", *SELF_TESTS]]
    elif req["action"] == "sample":
        commands = [["scripts/check-lay-tests.sh", "sample", "--jobs", str(selected["jobs"]),
                     "--round", str(selected["round"]), "--target-dir", req["target_dir"],
                     "--results-dir", str(run / "tests")]]
        result.update(scope="unit_sample_only", release_credit=False)
    elif req["action"] == "client":
        commands = [["python3", "scripts/proof/ime-client/run.py", "--remote-worker", "--config",
                     req["client_config"], "--output", str(run / "client")]]
    elif tooling_check:
        paths = selected["changed"]
        if (selected["scope"] != tooling.SCOPE or selected["release_credit"] is not False
                or selected.get("base") or selected.get("targets") != [] or selected.get("fresh")
                or "review" in selected or not tooling.files_only(ROOT, paths)
                or set(paths) - inventory(req["files"]).keys()):
            raise ValueError("unproven tooling selection in frozen snapshot")
        commands = tooling.commands(paths)
        result.update(scope=tooling.SCOPE, release_credit=False)
    else:
        if selected["mode"] == "focused":
            target_option = focused.AFFECTED_IME_TARGET_OPTION if affected_ime else "--target"
            command = ["scripts/check-lay-tests.sh", "focused"]
            for target in selected["targets"]:
                command += [target_option, target]
            commands = [["scripts/cargo-guard.sh", "fmt", "--all", "--check"], command]
        else:
            commands = all_commands(selected)
        commands[-1].extend(["--target-dir", req["target_dir"], "--results-dir", str(run / "tests")])
    status = 0
    try:
        for command in commands:
            tick = time.monotonic()
            print("development_command=" + shlex.join(command), flush=True)
            status = subprocess.run(command, cwd=ROOT,
                                    env={**os.environ, reuse.REQUEST_ENV: str(request_path)}).returncode
            result["commands"].append({"argv": command, "returncode": status,
                                       "elapsed_seconds": time.monotonic() - tick})
            if status:
                break
        for row in req["files"]:
            path = ROOT / row["path"]
            if (path.is_symlink() or digest(path) != row["sha256"]
                    or path.stat().st_mode & 0o777 != row["mode"]):
                raise ValueError(f"source changed during execution: {row['path']}")
    except (OSError, ValueError) as error:
        result["error"] = str(error)
        status = 1
    result.update(returncode=status, verdict="PASS" if status == 0 else "FAIL",
                  elapsed_seconds=time.monotonic() - started)
    summary_path = run / "tests/SUMMARY.json"
    summary = None
    try:
        if req["action"] == "sample":
            stats, failures = read_sample(run / "tests/SAMPLE.json", selected)
            result.update(tests=stats, test_failures=failures[:8])
            if failures and not status:
                raise ValueError("sample failures despite zero exit")
        elif not tooling_check and summary_path.is_file():
            summary = json.loads(summary_path.read_text())
            result["tests"] = {key: summary[key] for key in
                               ("selected", "executed", "reused", "passed", "failed")
                               if type(summary.get(key)) is int}
            result["test_failures"] = summary.get("failures", [])[:8]
            if isinstance(summary.get("reuse_reason"), str):
                result["tests"]["reuse_reason"] = summary["reuse_reason"]
            if "reuse_changes" in summary:
                result["reuse_changes"] = summary["reuse_changes"]
            if req["action"] == "check" and selected["mode"] == "all" and not status:
                result["coverage"] = {k: summary[k] for k in (
                    "verdict", "infrastructure_failures", "selected_by_lane", "reused_by_target")}
                result["coverage"]["executed_targets"] = sorted(summary["elapsed_by_target_seconds"])
        if req["action"] == "check" and selected["mode"] == "all" and not status:
            check_all(result, json.loads((ROOT / "scripts/test-lanes/manifest.json").read_bytes()))
        if affected_ime and (not status or (summary and "omitted_targets" in summary)):
            result["coverage"] = affected_ime_coverage(summary, selected, status)
    except (OSError, AttributeError, KeyError, TypeError, ValueError, ContractError) as error:
        status = status or 1
        result.update(returncode=status, verdict="FAIL", error=f"invalid summary: {error}")
    write_json(run / "RESULT.json", result)
    return status


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["plan", "check", "sample", "self-test", "client", "_worker"])
    parser.add_argument("--jobs", type=int, help="sample only: 1..20 sandbox processes")
    parser.add_argument("--round", type=int, help="sample only: zero-based rotation")
    parser.add_argument("--config", type=Path, default=CONFIG)
    parser.add_argument("--base", help="also include committed changes since this Git ref")
    parser.add_argument("--fresh", action="store_true", help="execute all selected Rust tests again")
    parser.add_argument("--since-pass", type=Path, help="compare a completed run and recheck via Cargo")
    parser.add_argument("--target", action="append", default=[], help="explicit development scope, not affected-closure proof")
    parser.add_argument("--no-tooling", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--client-config", help="absolute configuration path on the remote host")
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--compact", action="store_true", default=True,
                        help="one JSON completion line (default); full logs stay on disk")
    output.add_argument("--verbose", dest="compact", action="store_false",
                        help="also print the command list and remote execution details")
    parser.add_argument("--request", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    try:
        if args.action == "_worker":
            return worker(args.request)
        head = git("rev-parse", "HEAD").strip()
        force_fresh = any(os.environ.get(key) for key in ("LAY_FORCE_FRESH", "CI", "GITHUB_ACTIONS"))
        allow_tooling = (args.action in {"check", "plan"}
                         and not (args.base or args.target or args.since_pass or args.no_tooling
                                  or args.fresh or force_fresh))
        selected = plan(changed_paths(ROOT, args.base), ROOT, allow_tooling=allow_tooling)
        if head != git("rev-parse", "HEAD").strip():
            raise ValueError("HEAD changed during planning")
        selected.update(source_head=head, base=args.base)
        if args.action == "sample":
            jobs = sample.DEFAULT_JOBS if args.jobs is None else args.jobs
            if (args.target or args.since_pass or args.fresh or args.client_config
                    or not 1 <= jobs <= 20 or (args.round or 0) < 0):
                raise ValueError("sample accepts --jobs 1..20 and --round >= 0 only for selection")
            selected.update(mode="sample", targets=[], jobs=jobs, round=args.round or 0,
                            reason="one unit test per target, module and isolation, no release credit")
        elif args.jobs is not None or args.round is not None:
            raise ValueError("--jobs and --round are sample options")
        if args.since_pass:
            if args.target or args.action not in {"check", "plan"}:
                raise ValueError("--since-pass requires a complete check or plan without --target")
            comparison = after_review(ROOT, args.since_pass)
            selected.update(mode="all", targets=[], review=comparison,
                            reason="verify review delta against actual worker dependencies")
            args.fresh |= comparison["basis"] == "unknown"
        if selected["mode"] == "all":
            selected["fresh"] = args.fresh or force_fresh
            selected["execution"] = "fresh" if selected["fresh"] else "resolve_after_cargo_discovery"
        if args.target:
            if any(not re.fullmatch(r"(?:bin|lib|test):[A-Za-z0-9_-]+", item) for item in args.target):
                raise ValueError("invalid target identity")
            selected.update(mode="focused", targets=sorted(set(args.target)),
                            reason="explicit user-selected scope; not full affected-closure coverage")
        if args.target or selected["mode"] != "focused":
            selected.pop("selection", None)
        if args.action == "plan":
            print(json.dumps(selected, indent=2))
            return 0
        if args.action == "client" and (not args.client_config or not SAFE_PATH.fullmatch(args.client_config)):
            raise ValueError("client requires --client-config with an absolute remote path")
        if args.action == "check" and selected["mode"] == "none":
            if args.compact:
                print(json.dumps({"status": "NO_CHANGES", "tests": None, "scope": selected["scope"]}))
            else:
                print("NO_CHANGES: no tests executed; use --target or --base for an explicit scope")
            return 0
        return run_remote(args, selected)
    except subprocess.CalledProcessError as error:
        # Never paste the SSH bootstrap command or all of its arguments.
        detail = error.stderr or ""
        if isinstance(detail, bytes):
            detail = detail.decode(errors="replace")
        message = f"{error.cmd[0]} rc={error.returncode} {detail.strip()[-320:]}"
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        message = str(error)[:400]
    if args.compact and args.action != "_worker":
        print(json.dumps({"status": "BLOCKED", "error": message}, ensure_ascii=False))
    else:
        print(f"development_check=BLOCKED error={message}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
