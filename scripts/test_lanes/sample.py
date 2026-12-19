"""Sample one Rust unit test per group for development. Never publish evidence."""
from __future__ import annotations

import argparse
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
import time

from . import cli, contracts, discovery, execution, focused

DEFAULT_JOBS = 5


def serial(row):
    return row["isolation"] == "process" or row["target"] == "bin:lay-ibus-engine"


def representatives(manifest, index):
    groups = defaultdict(list)
    for row in manifest["tests"]:
        target = row["target"]
        if row["lane"] == "correctness" and target.startswith(("bin:", "lib:")):
            module = row["name"].rpartition("::")[0]
            groups[target, module, row["isolation"]].append(row["name"])
    if not groups:
        raise contracts.ContractError("no Rust unit tests to sample")
    for (target, module, isolation), names in sorted(groups.items()):
        yield dict(target=target, module=module, isolation=isolation, size=len(names),
                   name=sorted(names)[index % len(names)])


def check_one(row, artifact, root):
    name = row["name"]
    log = root / row["log"]
    failed, elapsed = execution.run_harness(
        artifact, [artifact["executable"], "--exact", name, "--test-threads=1"],
        {name}, root / "sandboxes" / log.stem, log)
    status = "FAILED" if failed else "ok"
    if execution.parse_statuses(log.read_text()) != {name: status}:
        raise execution.ExecutionError(f"unexpected statuses for {row['target']}::{name}")
    row.update(status=status, seconds=round(elapsed, 4))


def run(args):
    started = time.monotonic()
    original = cli.source_closure_identity()
    manifest, artifacts = cli.prepare(args)
    by_target = cli.artifact_map(artifacts)
    rows = list(representatives(manifest, args.round))
    for number, row in enumerate(rows):
        row["log"] = f"logs/{number:04}.log"
    ready = time.monotonic()

    def check(row):
        check_one(row, by_target[row["target"]], args.results_dir)

    # A separate namespace protects files, but concurrent load can still
    # reorder timing-sensitive protocol observations. Drain parallel work first.
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        list(pool.map(check, (row for row in rows if not serial(row))))
    drained = time.monotonic()
    for row in rows:
        if serial(row):
            check(row)
    finished = time.monotonic()
    if cli.source_closure_identity() != original:
        raise contracts.ContractError("sources changed during sampling")
    failed = [row for row in rows if row["status"] == "FAILED"]
    eligible = sum(row["size"] for row in rows)
    stats = dict(jobs=args.jobs, round=args.round, eligible=eligible, selected=len(rows),
                 serial=sum(map(serial, rows)),
                 passed=len(rows) - len(failed), failed=len(failed),
                 unsampled_units=eligible - len(rows),
                 prepare_s=round(ready - started, 3), parallel_s=round(drained - ready, 3),
                 serial_s=round(finished - drained, 3), total_s=round(time.monotonic() - started, 3))
    contracts.write_json(args.results_dir / "SAMPLE.json", {
        "schema": "lay.development-sample.v1", "release_credit": False, "source": original,
        "manifest_sha256": contracts.file_sha256(cli.MANIFEST), "stats": stats, "groups": rows})
    print("sample_only", *(f"{key}={value}" for key, value in stats.items()))
    for row in failed[:5]:
        print(f"FAILED {row['target']}::{row['name']} {args.results_dir / row['log']}")
    return int(bool(failed))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, default=cli.DEFAULT_TARGET)
    parser.add_argument("--results-dir", type=Path, required=True, help="new directory")
    parser.add_argument("--jobs", type=int, default=DEFAULT_JOBS, help="parallel sandbox limit (1..20)")
    parser.add_argument("--round", type=int, default=0, help="zero-based rotation within each group")
    args = parser.parse_args(argv)
    args.results_dir = args.results_dir.resolve()
    args.target_dir = args.target_dir.resolve()
    if not 1 <= args.jobs <= 20 or args.round < 0:
        parser.error("require 1 <= jobs <= 20 and round >= 0")
    if args.target_dir.is_relative_to(args.results_dir) or args.results_dir.is_relative_to(args.target_dir):
        parser.error("target and sample results must be separate")
    try:
        focused.reserve_results(args.results_dir)
    except (OSError, focused.FocusedError) as error:
        print(f"sample directory unavailable: {error}", file=sys.stderr)
        return 2
    try:
        return run(args)
    except (contracts.ContractError, discovery.DiscoveryError, execution.ExecutionError,
            OSError, subprocess.SubprocessError) as error:
        print(f"sample blocked: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
