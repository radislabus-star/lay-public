"""Select offline Python checks for exact development-tooling paths."""

import os
from pathlib import Path
import subprocess
import sys

from . import reuse
from .reuse import GRAPH_OUTPUTS


SCOPE = "development_tooling_only"
LAY_WORK = {
    "scripts/lay-work.py", "scripts/lay_batch.py", "scripts/lay_cards.py",
    "scripts/lay_cost.py", "scripts/lay_progress.py", "scripts/lay_report.py",
    "scripts/lay_usage.py",
    "tests/test_lay_batch.py", "tests/test_lay_cards.py", "tests/test_lay_cost.py",
    "tests/test_lay_report.py", "tests/test_lay_work.py",
}
NATIVE_DIAGNOSTICS = {
    "scripts/lay-diagnose.py", "scripts/native_diagnostics/__init__.py",
    "scripts/native_diagnostics/gnome.py", "scripts/native_diagnostics/receipts.py",
    "scripts/native_diagnostics/wire.py", "scripts/native_diagnostics/xrdp.py",
    "scripts/tests/test_native_diagnostics.py", "tests/test_native_diagnostics_suite.py",
    "tests/test_xrdp_diagnostics.py",
}


def files_only(root: Path, paths: list[str]) -> bool:
    # The receipt under src/ is a compiler input. GRAPH_OUTPUTS holds the indexes.
    tool_paths = LAY_WORK | NATIVE_DIAGNOSTICS
    allowed_paths = tool_paths | GRAPH_OUTPUTS
    return bool(tool_paths.intersection(paths)) and all(
        name in allowed_paths and (root / name).is_file() and not (root / name).is_symlink()
        for name in paths
    )


def worktree_only(root: Path, paths: list[str]) -> bool:
    # Check index status even when a deleted path has a replacement on disk.
    return files_only(root, paths) and all(
        subprocess.run(["git", "diff", "--quiet", "--no-renames", "--diff-filter=BDTUX",
                        *flags, "--"], cwd=root).returncode == 0
        for flags in (["--cached"], [])
    )


def diagnostics_commands(paths: list[str]) -> list[list[str]]:
    if NATIVE_DIAGNOSTICS.intersection(paths):
        return [["python3", "-m", "unittest", "tests.test_native_diagnostics_suite",
                 "tests.test_xrdp_diagnostics"]]
    return []


def commands(paths: list[str]) -> list[list[str]]:
    changed = set(paths)
    checks = [["python3", "-m", "py_compile", *sorted(name for name in changed if name.endswith(".py"))]]
    if changed & LAY_WORK:
        checks.append(["scripts/check-lay-tests.sh", "self-test"])
    checks.extend(diagnostics_commands(paths))
    return checks


def needs_rust(paths: list[str]) -> bool:
    # TD-536 moves the existing closure from cli to reuse. Before that move,
    # an unclassified input (including systemd) also requires the broad gate.
    if hasattr(reuse, "SOURCE_ROOTS"):
        roots = reuse.SOURCE_ROOTS
    else:
        from .cli import SOURCE_ROOTS as roots
    if not roots or not isinstance(roots, tuple) or not all(
        isinstance(root, str) and root and "/" not in root for root in roots
    ):
        raise ValueError("invalid test source roots")
    for name in paths:
        top, sep, _ = name.partition("/")
        if top in roots:
            return True
        if name in GRAPH_OUTPUTS or name in reuse.NOTES:
            continue
        if name.endswith(".md") and (not sep or top == "docs"):
            continue
        return True
    return False


if __name__ == "__main__":
    _, path_file, release = sys.argv
    names = os.fsdecode(Path(path_file).read_bytes()).split("\0")
    if release not in ("true", "false") or names.pop() or not names or not all(names):
        raise ValueError("invalid changed input list or mode")
    changed = set(names)
    development = release == "false"
    print(int(development and bool(changed & LAY_WORK)),
          int(development and bool(changed & NATIVE_DIAGNOSTICS)),
          int(development and worktree_only(Path.cwd(), names)),
          int(needs_rust(names)))
