"""Select offline Python checks for exact development-tooling paths."""

import os
from pathlib import Path
import subprocess
import sys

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


if __name__ == "__main__":
    paths = os.fsdecode(Path(sys.argv[1]).read_bytes()).rstrip("\0").split("\0")
    changed = set(paths)
    print(int(bool(changed & LAY_WORK)), int(bool(changed & NATIVE_DIAGNOSTICS)),
          int(worktree_only(Path.cwd(), paths)))
