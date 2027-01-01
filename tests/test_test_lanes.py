#!/usr/bin/env python3
"""Adversarial tests for Lay's test-lane contracts."""

from __future__ import annotations

import argparse
import io
import json
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile
import unittest
from unittest import mock


ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from test_lanes import cli, contracts, discovery, execution, focused, reuse, sample


class SampleTests(unittest.TestCase):
    @staticmethod
    def cases():
        return [dict(name=name, target=target, isolation=isolation, lane=lane)
                for name, target, isolation, lane in (
                    ("m::b", "lib:x", "target", "correctness"),
                    ("m::a", "lib:x", "target", "correctness"),
                    ("m::a", "bin:y", "target", "correctness"),
                    ("m::n::a", "lib:x", "target", "correctness"),
                    ("m::c", "lib:x", "process", "correctness"),
                    ("skipped", "test:z", "target", "correctness"),
                    ("skipped", "lib:x", "target", "performance"),
                    ("skipped", "lib:x", "target", "ignored"),
                    ("skipped", "lib:x", "target", "package"))]

    def test_one_per_unit_module_and_isolation_rotates_deterministically(self):
        def choices(index):
            cases = self.cases()
            return list(sample.representatives({"tests": cases if index else cases[::-1]}, index))
        first = choices(0)
        self.assertEqual(len(first), 4)
        self.assertEqual(sum(r["size"] for r in first), 5)
        self.assertEqual(first, choices(2))
        self.assertEqual([r["name"] for r in first if r["size"] > 1], ["m::a"])
        self.assertEqual([r["name"] for r in choices(1) if r["size"] > 1], ["m::b"])
        with self.assertRaises(contracts.ContractError):
            list(sample.representatives({"tests": []}, 0))

    def test_failure_retained_serial_after_parallel_no_reuse_or_overwrite(self):
        executed = []
        def harness(artifact, command, names, sandbox, log):
            name, = names
            self.assertEqual(command, ["exe", "--exact", name, "--test-threads=1"])
            executed.append((name, sandbox))
            log.parent.mkdir(exist_ok=True)
            status = "FAILED" if name == "m::c" else "ok"
            log.write_text(f"test {name} ... {status}\n")
            return ([dict(test=name)] if status == "FAILED" else []), 0.1
        prepared = {"tests": self.cases()}, [{"target": t, "executable": "exe"} for t in ("bin:y", "lib:x")]
        with tempfile.TemporaryDirectory() as d, mock.patch.object(cli, "prepare", return_value=prepared), \
                mock.patch.object(cli, "source_closure_identity", return_value={}), \
                mock.patch.object(execution, "run_harness", side_effect=harness), \
                mock.patch.object(reuse, "publish") as publish:
            path = pathlib.Path(d) / "run"
            args = ["--jobs", "5", "--results-dir", str(path)]
            self.assertEqual(sample.main(args), 1)
            self.assertEqual(sample.main(args), 2)
            self.assertEqual(len(set(p for _, p in executed)), 4)
            self.assertEqual(executed[-1][0], "m::c")
            self.assertFalse((path / "SUMMARY.json").exists())
            data = json.loads((path / "SAMPLE.json").read_text())
            self.assertEqual(data["stats"]["failed"], 1)
            self.assertEqual(data["stats"]["unsampled_units"], 1)
            self.assertFalse(data["release_credit"])
            publish.assert_not_called()

    def test_unexpected_and_ignored_status_block_sampling(self):
        with tempfile.TemporaryDirectory() as d, \
                mock.patch.object(execution, "run_harness", return_value=([], 0)):
            for output in ("", "test a ... ignored", "test a ... ok\ntest b ... ok"):
                (pathlib.Path(d) / "log").write_text(output)
                with self.assertRaises(execution.ExecutionError):
                    sample.check_one(dict(target="lib:x", name="a", log="log"),
                                     {"executable": "exe"}, pathlib.Path(d))

    def test_isolated_and_ime_checks_run_on_caller_after_pool_shutdown(self):
        import threading
        caller = threading.current_thread()
        completed = []
        rows = self.cases() + [dict(target="bin:lay-ibus-engine", isolation="target",
                                    name="ime", lane="correctness"),
                               dict(target="lib:x", isolation="process", name="p::a", lane="correctness")]
        def verify(row, artifact, root):
            if row["name"] in ("m::c", "p::a", "ime"):
                self.assertIs(threading.current_thread(), caller)
                self.assertGreaterEqual(len(completed), 3)
            else:
                self.assertIsNot(threading.current_thread(), caller)
            row.update(status="ok")
            completed.append(row["name"])
        prepared = {"tests": rows}, [{"target": t} for t in ("bin:y", "lib:x", "bin:lay-ibus-engine")]
        with tempfile.TemporaryDirectory() as d, mock.patch.object(cli, "prepare", return_value=prepared), \
                mock.patch.object(cli, "source_closure_identity", return_value={}), \
                mock.patch.object(sample, "check_one", side_effect=verify):
            self.assertEqual(sample.main(["--jobs", "20", "--results-dir", d + "/run"]), 0)
        self.assertEqual(set(completed[3:]), {"m::c", "p::a", "ime"})


class DiscoveryTests(unittest.TestCase):
    def test_embedded_service_is_a_cargo_input_even_when_size_and_time_match(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            service = root / "systemd/lay-l3-online.service"
            service.parent.mkdir()
            service.write_bytes(b"CPUQuota=25%\n")
            os.utime(service, (1, 1))
            before = reuse.source_content(root)
            service.write_bytes(b"CPUQuota=75%\n")
            os.utime(service, (1, 1))
            self.assertNotEqual(before[1], reuse.source_content(root)[1])

    @mock.patch.dict(os.environ, LAY_RESOURCE_PROFILE="workstation")
    def test_discovery_avoids_workstation_debug_and_foreign_builds(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            target = root / "target"
            other = root / "other"
            other.mkdir()
            (target / "debug").mkdir(parents=True)
            ordinary = target / "debug/liblay.rlib"
            ordinary.write_bytes(b"dev")
            build = discovery.build_directory(root, target)
            self.assertEqual(build.parent.parent, target)
            self.assertNotEqual(build, discovery.build_directory(other, target))
            (build / "debug").mkdir(parents=True)
            foreign = build / "debug/liblay.rlib"
            foreign.write_bytes(b"foreign")
            with mock.patch.object(discovery, "ROOT", root), \
                    mock.patch.object(discovery, "cargo_build_environment") as environment:
                with self.assertRaisesRegex(discovery.DiscoveryError, "unowned"):
                    discovery.cargo_discovery(target)
                environment.assert_not_called()
            self.assertEqual(foreign.read_bytes(), b"foreign")
            self.assertEqual(ordinary.read_bytes(), b"dev")

    def test_binding_is_consumed_until_successful_listing_under_directory_lock(self):
        with tempfile.TemporaryDirectory() as directory:
            target = pathlib.Path(directory)
            profile = discovery._private_build(target) / "debug"
            profile.mkdir(parents=True)
            stamp = profile / ".lay-test-source-v1"
            stamp.write_text("a" * 64)
            exe = profile / "one"
            exe.write_bytes(b"fixture")
            commands = []
            lock = discovery.fcntl.flock

            def nonblocking(fd, flags):
                self.assertTrue(flags & discovery.fcntl.LOCK_NB)
                return lock(fd, flags)

            def invoke(command, **kwargs):
                self.assertFalse(stamp.exists())
                commands.append("clean" if "clean" in command else "test")
                return subprocess.CompletedProcess(command, 0)

            def listing(*args):
                self.assertFalse(stamp.exists())
                with self.assertRaisesRegex(discovery.DiscoveryError, "busy"):
                    discovery.cargo_discovery(target)
                raise discovery.DiscoveryError("listing failed")

            with mock.patch.object(discovery.fcntl, "flock", side_effect=nonblocking), \
                    mock.patch.object(discovery, "cargo_build_environment", return_value={}), \
                    mock.patch.object(discovery, "cargo_sandbox_command", side_effect=lambda c, t, **kw: c), \
                    mock.patch.object(discovery.subprocess, "run", side_effect=invoke), \
                    mock.patch.object(discovery, "parse_cargo_artifacts", return_value=[{"executable": str(exe)}]), \
                    mock.patch.object(reuse, "source_content", return_value=(1, "a" * 64)), \
                    mock.patch.object(discovery, "manifest_payload", return_value={}), \
                    mock.patch.object(discovery, "discover_from_artifacts", side_effect=listing) as discover:
                with self.assertRaisesRegex(discovery.DiscoveryError, "listing failed"):
                    discovery.cargo_discovery(target)
                self.assertFalse(stamp.exists())
                discover.side_effect = None
                discover.return_value = ([], [])
                discovery.cargo_discovery(target)
                self.assertEqual(stamp.read_text(), "a" * 64)
                discovery.cargo_discovery(target)
                self.assertEqual(commands, ["test", "clean", "test", "test"])

    @mock.patch.object(reuse, "source_content", new=lambda _: (0, "0" * 64))
    def test_shared_target_builds_under_distinct_workspace_directories_with_one_budget(self):
        worker = {"LAY_RESOURCE_PROFILE": "dedicated-20cpu", "LAY_RESOURCE_GUARD_ACTIVE": "1",
                  "LAY_RESOURCE_LEASE_HELD": "1"}
        with tempfile.TemporaryDirectory() as directory, mock.patch.dict(os.environ, worker):
            root = pathlib.Path(directory)
            a, b, target = root / "a", root / "b", root / "target"
            for path in (a, b, target):
                path.mkdir()
            commands = []
            def invoke(command, **kwargs):
                commands.append((command, kwargs["env"]["CARGO_TARGET_DIR"]))
                return subprocess.CompletedProcess(command, 1)

            for source in (a, b, a):
                with mock.patch.object(discovery, "ROOT", source), \
                        mock.patch.object(discovery, "cargo_build_environment",
                                          return_value={"CARGO_TARGET_DIR": str(target)}), \
                        mock.patch.object(discovery.subprocess, "run", side_effect=invoke), \
                        self.assertRaises(discovery.DiscoveryError):
                    discovery.cargo_discovery(target)
            paths = [pathlib.Path(cmd[cmd.index("--target-dir") + 1]) for cmd, _ in commands]
            self.assertNotEqual(paths[0], paths[1])
            self.assertEqual(paths[0], paths[2])
            self.assertTrue(all(path.name == "cargo" and path.parent.parent == target for path in paths))
            self.assertEqual([str(target)] * 3, [budget for _, budget in commands])
            paths[0].symlink_to(paths[1])
            with self.assertRaises(OSError):
                discovery.build_directory(a, target)

    @mock.patch.object(reuse, "source_content", new=lambda _: (0, "0" * 64))
    def test_failed_cargo_discovery_retains_rendered_error_after_cleanup(self) -> None:
        diagnostic = {
            "reason": "compiler-message",
            "message": {
                "level": "error",
                "message": "cannot find function missing_symbol",
                "rendered": "error[E0425]: cannot find function missing_symbol\n --> src/lib.rs:2:12\n",
            },
        }
        temporary_paths = []

        def failed_cargo(command, **kwargs):
            output = kwargs["stdout"]
            temporary_paths.append(pathlib.Path(output.name))
            output.write((json.dumps(diagnostic) + "\n").encode())
            return subprocess.CompletedProcess(command, 101)

        with tempfile.TemporaryDirectory() as directory:
            with mock.patch.object(discovery, "cargo_build_environment", return_value={}):
                with mock.patch.object(
                    discovery, "cargo_sandbox_command",
                    side_effect=lambda command, target, **kw: command,
                ):
                    with mock.patch.object(
                        discovery.subprocess, "run", side_effect=failed_cargo,
                    ):
                        with self.assertRaises(discovery.DiscoveryError) as caught:
                            discovery.cargo_discovery(pathlib.Path(directory))
        message = str(caught.exception)
        self.assertIn("exited 101", message)
        self.assertIn("error[E0425]", message)
        self.assertIn("missing_symbol", message)
        self.assertIn("src/lib.rs:2:12", message)
        self.assertTrue(temporary_paths)
        self.assertTrue(all(not path.exists() for path in temporary_paths))

    def test_consumed_binding_blocks_stale_list_even_after_reverting_sources(self):
        with tempfile.TemporaryDirectory() as directory:
            target = pathlib.Path(directory)
            profile = discovery._private_build(target) / "debug"
            profile.mkdir(parents=True)
            stamp = profile / ".lay-test-source-v1"
            previous, current = (1, "a" * 64), (1, "b" * 64)
            stamp.write_text(previous[1])
            commands = []

            def invoke(command, **kwargs):
                self.assertFalse(stamp.exists())
                commands.append(command)
                if "clean" in command:
                    self.assertIn("--profile", command)
                    self.assertEqual("test", command[command.index("--profile") + 1])
                    self.assertEqual("lay", command[command.index("-p") + 1])
                    return subprocess.CompletedProcess(command, 0)
                artifact = {"reason": "compiler-artifact", "fresh": True,
                            "target": {"kind": ["lib"], "name": "lay"},
                            "profile": {"test": True}, "executable": "/stale"}
                for item in (artifact, {"reason": "build-finished", "success": True}):
                    kwargs["stdout"].write((json.dumps(item) + "\n").encode())
                return subprocess.CompletedProcess(command, 0)

            with mock.patch.object(discovery, "cargo_build_environment", return_value={}), \
                    mock.patch.object(discovery, "cargo_sandbox_command", side_effect=lambda c, t, **kw: c), \
                    mock.patch.object(discovery.subprocess, "run", side_effect=invoke), \
                    mock.patch.object(discovery, "_harness_names") as listing, \
                    mock.patch.object(reuse, "source_content", side_effect=[current, previous]):
                # Even a successful clean cannot authorize an unexpectedly fresh binary.
                # A return to the original bytes after failure must not trust the old stamp.
                for iteration in (1, 2):
                    with self.assertRaisesRegex(discovery.DiscoveryError, "unverified cached"):
                        discovery.cargo_discovery(target)
                    self.assertFalse(stamp.exists())
                    self.assertEqual(len(commands), 2 * iteration)
                    listing.assert_not_called()

    def test_no_execution_or_binding_after_build_input_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            target = pathlib.Path(directory)
            profile = discovery._private_build(target) / "debug"
            profile.mkdir(parents=True)
            stamp = profile / ".lay-test-source-v1"
            current = (1, "a" * 64)
            stamp.write_text(current[1])
            with mock.patch.object(discovery, "cargo_build_environment", return_value={}), \
                    mock.patch.object(discovery, "cargo_sandbox_command", side_effect=lambda c, t, **kw: c), \
                    mock.patch.object(discovery.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run, \
                    mock.patch.object(discovery, "parse_cargo_artifacts", return_value=[]), \
                    mock.patch.object(discovery, "discover_from_artifacts") as listing, \
                    mock.patch.object(reuse, "source_content", side_effect=[current, (1, "b" * 64)]):
                with self.assertRaisesRegex(discovery.DiscoveryError, "source changed"):
                    discovery.cargo_discovery(target)
                run.assert_called_once()
                listing.assert_not_called()
                self.assertFalse(stamp.exists())

    def test_failure_to_reset_profile_blocks_even_compilation(self):
        with tempfile.TemporaryDirectory() as directory:
            target = pathlib.Path(directory)
            (discovery._private_build(target) / "debug").mkdir(parents=True)
            with mock.patch.object(discovery, "cargo_build_environment", return_value={}), \
                    mock.patch.object(discovery, "cargo_sandbox_command", side_effect=lambda c, t, **kw: c), \
                    mock.patch.object(reuse, "source_content", return_value=(1, "b" * 64)), \
                    mock.patch.object(discovery.subprocess, "run", return_value=subprocess.CompletedProcess([], 75)) as run:
                with self.assertRaisesRegex(discovery.DiscoveryError, "preparation exited 75"):
                    discovery.cargo_discovery(target)
                run.assert_called_once()
                self.assertIn("clean", run.call_args.args[0])

    def test_failed_cargo_terminal_retains_diagnostics(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "cargo.jsonl"
            path.write_text(
                json.dumps({"reason": "compiler-message", "message": {"level": "error", "rendered": "error: broken target"}})
                + "\n" + json.dumps({"reason": "build-finished", "success": False}) + "\n",
                encoding="utf-8",
            )
            with self.assertRaises(discovery.DiscoveryError) as caught:
                discovery.parse_cargo_artifacts(path)
        self.assertIn("reported build failure", str(caught.exception))
        self.assertIn("error: broken target", str(caught.exception))

    def test_cargo_failure_without_rendered_text_retains_code_and_span(self) -> None:
        diagnostic = {"reason": "compiler-message", "message": {
            "level": "error", "message": "cannot find function missing_symbol",
            "code": {"code": "E0425"},
            "spans": [{"is_primary": True, "file_name": "src/lib.rs", "line_start": 2, "column_start": 12}],
            "rendered": None,
        }}
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "cargo.jsonl"
            path.write_text(json.dumps(diagnostic) + "\n", encoding="utf-8")
            message = discovery.cargo_failure_message(path, "Cargo test discovery exited 101")
        self.assertIn("E0425", message)
        self.assertIn("missing_symbol", message)
        self.assertIn("src/lib.rs:2:12", message)

    def test_cargo_failure_without_valid_errors_preserves_exit_status(self) -> None:
        payloads = ["", "not JSON\n", "[]\n"]
        for diagnostic in (None, [], {"level": []},
                           {"level": "warning", "rendered": "warning: unrelated"}):
            payloads.append(json.dumps({
                "reason": "compiler-message", "message": diagnostic,
            }) + "\n")
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "cargo.jsonl"
            for payload in payloads:
                with self.subTest(payload=payload):
                    path.write_text(payload, encoding="utf-8")
                    self.assertEqual(
                        "Cargo test discovery exited 101",
                        discovery.cargo_failure_message(path, "Cargo test discovery exited 101"),
                    )
            path.unlink()
            self.assertEqual("exited 101", discovery.cargo_failure_message(path, "exited 101"))

    def test_cargo_environment_preserves_only_resource_owner_contract(self) -> None:
        selected = {
            "CARGO_BUILD_JOBS": "20",
            "RUST_TEST_THREADS": "1",
            "LAY_RESOURCE_GUARD_ACTIVE": "1",
            "LAY_RESOURCE_LEASE_HELD": "1",
            "LAY_RESOURCE_PROFILE": "dedicated-20cpu",
        }
        with mock.patch.dict(
            os.environ,
            {**selected, "LAY_RESOURCE_UNRELATED": "must-not-cross"},
            clear=False,
        ):
            with tempfile.TemporaryDirectory() as directory:
                environment = discovery.cargo_build_environment(pathlib.Path(directory))
        self.assertEqual(selected, {name: environment.get(name) for name in selected})
        self.assertNotIn("LAY_RESOURCE_UNRELATED", environment)

    def test_cargo_stream_requires_terminal_success(self) -> None:
        artifact = {
            "reason": "compiler-artifact",
            "target": {"kind": ["lib"], "name": "lay"},
            "profile": {"test": True},
            "executable": "/tmp/lay-test",
        }
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "cargo.jsonl"
            path.write_text(
                json.dumps(artifact)
                + "\n"
                + json.dumps({"reason": "build-finished", "success": True})
                + "\n",
                encoding="utf-8",
            )
            self.assertEqual("lib:lay", discovery.parse_cargo_artifacts(path)[0]["target"])
            for payload in (
                "",
                json.dumps(artifact) + "\n",
                json.dumps({"reason": "build-finished", "success": False}) + "\n",
                json.dumps({"reason": "build-finished", "success": True})
                + "\n"
                + json.dumps(artifact)
                + "\n",
            ):
                path.write_text(payload, encoding="utf-8")
                with self.assertRaises(discovery.DiscoveryError):
                    discovery.parse_cargo_artifacts(path)

    def test_lane_classification_is_disjoint(self) -> None:
        perf = next(iter(discovery.PERFORMANCE_TESTS))
        self.assertEqual("performance", discovery.classify(*perf, "test", False))
        self.assertEqual("ignored", discovery.classify(*perf, "test", True))
        package_target = next(iter(discovery.PACKAGE_TARGETS))
        self.assertEqual(
            "package", discovery.classify(package_target, "case", "test", False)
        )
        self.assertEqual(
            "correctness", discovery.classify("test:contract", "case", "test", False)
        )
        self.assertEqual("correctness", discovery.classify("lib:lay", "case", "test", False))
        isolated = next(iter(discovery.PROCESS_ISOLATED_TESTS))
        self.assertEqual("process", discovery.isolation(*isolated, "correctness"))
        for name in (
            "tests::runtime_state::terminal_enter_records_bounded_raw_typed_context_before_reset",
            "tests::runtime_state::terminal_enter_raw_observation_does_not_repeat_or_learn_other_boundaries",
        ):
            self.assertEqual(
                "process", discovery.isolation("bin:lay-daemon", name, "correctness")
            )
        isolated_target, isolated_prefix = discovery.PROCESS_ISOLATED_PREFIXES[0]
        self.assertEqual(
            "process",
            discovery.isolation(
                isolated_target,
                isolated_prefix + "word_scope::case",
                "correctness",
            ),
        )
        self.assertEqual(
            "target",
            discovery.isolation(isolated_target, "context_admission::tests::case", "correctness"),
        )
        self.assertEqual("target", discovery.isolation("lib:lay", "case", "correctness"))


class ContractTests(unittest.TestCase):
    @staticmethod
    def manifest(rows: list[dict[str, str]]) -> dict[str, object]:
        counts = {lane: 0 for lane in ("correctness", "package", "performance", "ignored")}
        isolation_counts = {kind: 0 for kind in ("process", "target")}
        for row in rows:
            counts[row["lane"]] += 1
            isolation_counts[row["isolation"]] += 1
        return {
            "schema": discovery.SCHEMA,
            "cargo_args": discovery.CARGO_ARGS,
            "cargo_configuration": {"external": "ABSENT", "project": []},
            "toolchain": {"release": "1", "commit": "c", "host": "h"},
            "counts": counts,
            "isolation_counts": isolation_counts,
            "package_fixtures": [
                {"path": "tests/fixtures/pinned.txt", "size": 1, "sha256": "a" * 64}
            ],
            "targets": [{"target": "lib:lay"}],
            "tests": sorted(rows, key=discovery.canonical),
        }

    def test_manifest_rejects_add_remove_rename_and_lane_drift(self) -> None:
        row = {
            "target": "lib:lay",
            "name": "old",
            "kind": "test",
            "lane": "correctness",
            "isolation": "target",
        }
        baseline = self.manifest([row])
        contracts.compare_manifest(baseline, baseline)
        variants = [
            self.manifest([row, {**row, "name": "new"}]),
            self.manifest([]),
            self.manifest([{**row, "name": "renamed"}]),
            self.manifest([{**row, "lane": "performance"}]),
            self.manifest([{**row, "isolation": "process"}]),
        ]
        for variant in variants:
            with self.assertRaises(contracts.ContractError):
                contracts.compare_manifest(variant, baseline)

    def test_known_failures_reject_new_fixed_and_signature_drift(self) -> None:
        known_row = {
            "target": "lib:lay",
            "test": "case",
            "lane": "correctness",
            "cluster": "remaining_semantic",
            "owner": "TD-007",
            "signature_sha256": contracts.failure_signature(
                "prefix expected marker suffix"
            ),
            "signature_excerpt": "prefix expected marker suffix",
        }
        known = {"failures": [known_row]}
        observed = [
            {
                "target": "lib:lay",
                "test": "case",
                "failure_block": "prefix expected marker suffix",
            }
        ]
        contracts.compare_known_failures(observed, known)
        for changed in (
            [],
            [{**observed[0], "test": "new"}],
            [{**observed[0], "failure_block": "different"}],
        ):
            with self.assertRaises(contracts.ContractError) as raised:
                contracts.compare_known_failures(changed, known)
            if changed:
                self.assertIn(changed[0]["failure_block"], str(raised.exception))
            else:
                self.assertNotIn("first_failure=", str(raised.exception))

        raw = "assertion marker\n" + "x" * 4000
        with self.assertRaises(contracts.ContractError) as raised:
            contracts.compare_known_failures(
                [{**observed[0], "test": "new", "failure_block": raw}], known
            )
        detail = str(raised.exception)
        self.assertIn("assertion marker", detail)
        self.assertIn("[truncated]", detail)
        self.assertNotIn(raw, detail)
        self.assertLess(len(detail), 3000)

        panic = "thread 'case' panicked at src/example.rs:12:3:\nassertion failed: expected latest"
        with self.assertRaises(contracts.ContractError) as raised:
            contracts.compare_known_failures(
                [observed[0], {**observed[0], "test": "new",
                 "failure_block": "captured stdout\n" * 4000 + panic}], known
            )
        self.assertIn("expected latest", str(raised.exception))
        self.assertNotIn("captured stdout", str(raised.exception))
        self.assertIn('"test": "new"', str(raised.exception))

        with self.assertRaises(contracts.ContractError) as raised:
            contracts.compare_known_failures(
                [{"target": "lib:lay", "test": "missing"}], {"failures": []}
            )
        self.assertIn("raw failure block unavailable", str(raised.exception))

        special = 'quote" backslash\\ CR\r LF\n ESC\x1b[31m'
        with self.assertRaises(contracts.ContractError) as raised:
            contracts.compare_known_failures(
                [{**observed[0], "test": "escaped", "failure_block": special}],
                {"failures": []},
            )
        encoded = str(raised.exception).split("\nfirst_failure=", 1)[1]
        self.assertEqual(json.loads(encoded)["failure_block"], special)

    def test_known_failure_manifest_rejects_count_and_observation_drift(self) -> None:
        row = {
            "target": "lib:lay",
            "test": "case",
            "lane": "correctness",
            "cluster": "remaining_semantic",
            "owner": "TD-007",
            "signature_sha256": contracts.failure_signature("failure"),
            "signature_excerpt": "failure",
        }
        manifest = self.manifest(
            [
                {
                    "target": "lib:lay",
                    "name": "case",
                    "kind": "test",
                    "lane": "correctness",
                    "isolation": "target",
                }
            ]
        )
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory) / "repo"
            manifest_path = root / "scripts" / "test-lanes" / "manifest.json"
            known_path = root / "scripts" / "test-lanes" / "known.json"
            observation_path = root / "evidence" / "observation.json"
            manifest_path.parent.mkdir(parents=True)
            observation_path.parent.mkdir(parents=True)
            manifest_path.write_text(contracts.canonical_json(manifest), encoding="utf-8")
            observation_path.write_text(
                contracts.canonical_json(
                    {
                        "schema": "lay.test-failure-observation.v1",
                        "lanes": ["correctness"],
                        "failures": [
                            {
                                "target": "lib:lay",
                                "test": "case",
                                "failure_block": "failure",
                            }
                        ],
                    }
                ),
                encoding="utf-8",
            )
            base = {
                "schema": contracts.KNOWN_SCHEMA,
                "manifest_sha256": contracts.file_sha256(manifest_path),
                "observation_path": "evidence/observation.json",
                "observation_sha256": contracts.file_sha256(observation_path),
                "failure_count": 1,
                "failures": [row],
            }
            known_path.write_text(contracts.canonical_json(base), encoding="utf-8")
            contracts.load_known_failures(known_path, manifest_path)
            for changed in (
                {**base, "failure_count": 0},
                {**base, "observation_sha256": "invalid"},
            ):
                known_path.write_text(contracts.canonical_json(changed), encoding="utf-8")
                with self.assertRaises(contracts.ContractError):
                    contracts.load_known_failures(known_path, manifest_path)

    def test_failure_signature_ignores_harness_location_but_not_outcome(self) -> None:
        first = "\n".join(
            (
                "thread 'case' (3) panicked at src/lib.rs:10:2:",
                "assertion `left == right` failed",
                "  left: 1",
                " right: 2",
                "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
            )
        )
        moved = first.replace("src/lib.rs:10:2", "src/lib.rs:999:7")
        changed = first.replace("right: 2", "right: 3")
        self.assertEqual(
            contracts.failure_signature(first), contracts.failure_signature(moved)
        )
        self.assertNotEqual(
            contracts.failure_signature(first), contracts.failure_signature(changed)
        )

    def test_failure_signature_ignores_event_identity_but_not_payload(self) -> None:
        first = (
            '{"ts":100,"episode_id":"2-100-1",'
            '"kind":"confirmed_ime_prediction","word":"ну"}'
        )
        repeated = first.replace("100", "999").replace("2-999-1", "7-999-4")
        changed = first.replace('"word":"ну"', '"word":"да"')
        self.assertEqual(
            contracts.failure_signature(first), contracts.failure_signature(repeated)
        )
        self.assertNotEqual(
            contracts.failure_signature(first), contracts.failure_signature(changed)
        )

    def test_known_failure_comparison_is_lane_local(self) -> None:
        known = {
            "failures": [
                {"lane": "correctness", "target": "lib:lay", "test": "unit"},
                {"lane": "package", "target": "test:contract", "test": "package"},
            ]
        }
        selected = cli.known_failures_for_lanes(known, {"correctness"})
        self.assertEqual(
            [("lib:lay", "unit")],
            [(row["target"], row["test"]) for row in selected["failures"]],
        )


class HarnessExitTests(unittest.TestCase):
    FATAL = b"fatal runtime error: stack overflow, aborting"

    def harness(self, code: int, output: bytes, *, log_name: str = "harness.log"):
        def run(command, **options):
            stdout = output.decode("utf-8") if options.get("text") else output
            return subprocess.CompletedProcess(command, code, stdout=stdout)

        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            log = root / "logs" / log_name
            with mock.patch.object(execution, "sandbox_command", return_value=["test"]), \
                    mock.patch.object(execution.subprocess, "run", side_effect=run):
                try:
                    return execution.run_harness(
                        {"target": "lib:x"}, ["test"], {"one", "two"}, root, log
                    )[0]
                finally:
                    self.assertEqual(output, log.read_bytes())

    def test_incomplete_status_discloses_only_exit_and_exact_fatal_marker(self):
        fatal = self.FATAL
        prefix = "test one ... ok\ntest two ... \nадрес 0x112233\n".encode()
        for code, line, marker in (
            (0, b"", False),
            (0, fatal, False),
            (101, b"private message", False),
            (101, fatal, True),
            (-signal.SIGKILL, fatal, True),
            (-signal.SIGABRT, b"", False),
            (-signal.SIGABRT, b"prefix " + fatal, False),
            (-signal.SIGABRT, fatal + b" suffix", False),
            (-signal.SIGABRT, b"private\xe2\x80\xa8" + fatal, False),
            (-signal.SIGABRT, fatal, True),
            (128 + signal.SIGABRT, fatal + b"\r", True),
        ):
            with self.subTest(code=code, line=line):
                with self.assertRaises(execution.ExecutionError) as caught:
                    self.harness(code, prefix + line + b"\n")
                hint = "; marker=rust_stack_overflow" if marker else ""
                self.assertEqual(
                    f"lib:x: harness status coverage mismatch; exit={code}{hint}; missing=['two']",
                    str(caught.exception),
                )

    def test_invalid_utf8_cannot_pass_even_after_complete_statuses(self):
        raw = b"test one ... ok\ntest two ... ok\nprivate \xff\n"
        with self.assertRaises(execution.ExecutionError) as caught:
            self.harness(0, raw)
        self.assertEqual("lib:x: invalid UTF-8 in harness output; exit=0", str(caught.exception))

    def test_invalid_utf8_retains_only_the_exit_and_complete_marker(self):
        for raw in (b"private \xff\n" + self.FATAL + b"\n", self.FATAL + b"\r\n\xd0"):
            with self.subTest(raw=raw):
                with self.assertRaises(execution.ExecutionError) as caught:
                    self.harness(101, raw)
                self.assertEqual(
                    "lib:x: invalid UTF-8 in harness output; exit=101; marker=rust_stack_overflow",
                    str(caught.exception),
                )

    def test_complete_statuses_preserve_success_failure_and_wrong_exit(self):
        success = b"test one ... ok\ntest two ... ok\n"
        self.assertEqual([], self.harness(0, success))
        with self.assertRaisesRegex(execution.ExecutionError, "unsupported harness exit"):
            self.harness(-signal.SIGABRT, success)
        failed = "test one ... ok\r\ntest two ... FAILED\r\n---- two stdout ----\r\nошибка\r\nстрока 2\r\n"
        self.assertEqual(
            [{"target": "lib:x", "test": "two", "failure_block": "ошибка\nстрока 2"}],
            self.harness(101, failed.encode()),
        )
        with self.assertRaisesRegex(execution.ExecutionError, "unsupported harness exit"):
            self.harness(0, failed.encode())


    def test_should_panic_status_requires_the_selected_name_and_exit(self):
        self.assertEqual([], self.harness(0, b"test one ... ok\r\ntest two - should panic ... ok\r\n"))
        failed = (b"test one ... ok\r\ntest two - should panic ... FAILED\r\n"
                  b"---- two stdout ----\r\nexpected panic did not occur\r\n")
        self.assertEqual(
            [{"target": "lib:x", "test": "two", "failure_block": "expected panic did not occur"}],
            self.harness(101, failed),
        )
        with self.assertRaisesRegex(execution.ExecutionError, "unsupported harness exit"):
            self.harness(0, failed)
        for label in (
            b"other::two - should panic", b"two - Should panic", b"two  - should panic",
            b"two - should panic - should panic", b"two - should panic (expected)",
        ):
            with self.subTest(label=label), self.assertRaisesRegex(
                execution.ExecutionError, "harness status coverage mismatch"
            ):
                self.harness(0, b"test one ... ok\ntest " + label + b" ... ok\n")

    def test_ignored_status_does_not_cover_a_selected_test(self):
        for label in (b"two", b"two - should panic"):
            for status in (b"ignored", b"ignored, reason"):
                with self.subTest(label=label, status=status):
                    ignored = b"test " + label + b" ... " + status + b"\n"
                    self.assertEqual({"two": status.decode()}, execution.parse_statuses(ignored.decode()))
                    with self.assertRaisesRegex(execution.ExecutionError, r"missing=\['two'\]"):
                        self.harness(0, b"test one ... ok\n" + ignored)
                    unselected = ignored.replace(b"test two", b"test outside")
                    self.assertEqual([], self.harness(0, b"test one ... ok\ntest two ... ok\n" + unselected))

    def test_duplicate_selected_status_cannot_overwrite_a_failure(self):
        decorated = b"test two - should panic ... ok\n"
        plain = b"test two ... FAILED\n"
        for repeated in (plain + decorated, decorated + plain, decorated + decorated,
                         plain + b"test two ... ok\n"):
            with self.subTest(repeated=repeated), self.assertRaisesRegex(
                execution.ExecutionError, "duplicate harness status"
            ):
                self.harness(0, b"test one ... ok\n" + repeated)
        outside = (plain + decorated).replace(b"test two", b"test outside")
        self.assertEqual([], self.harness(0, b"test one ... ok\ntest two ... ok\n" + outside))

    def test_captured_stdout_cannot_credit_or_duplicate_a_selected_test(self):
        failure = b"test one ... FAILED\n"
        nested = b"---- one stdout ----\ntest two - should panic ... ok\n"
        for marker in (b"", b"\nfailures:\n\n"):
            with self.subTest(marker=marker):
                with self.assertRaisesRegex(execution.ExecutionError, r"missing=\['two'\]"):
                    self.harness(101, failure + marker + nested)
                self.assertEqual(
                    [{"target": "lib:x", "test": "one", "failure_block": "test two - should panic ... ok"}],
                    self.harness(101, failure + b"test two ... ok\n" + marker + nested),
                )

    def test_second_harness_cannot_supply_a_selected_status(self):
        output = (
            b"running 2 tests\ntest one ... ok\ntest two ... \n"
            b"running 1 test\ntest two - should panic ... ok\n\n"
            b"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out\n"
        )
        for raw in (output, output.replace(b"\n", b"\r\n")):
            with self.subTest(raw=raw), self.assertRaisesRegex(
                execution.ExecutionError, "multiple harness starts before the primary summary; exit=0"
            ):
                self.harness(0, raw)

    def test_captured_harness_start_keeps_the_outer_failure_and_ignored_status(self):
        output = (
            b"running 3 tests\ntest one ... ok\ntest two - should panic ... FAILED\n"
            b"test outside ... ignored, reason\n\nfailures:\n\n---- two stdout ----\n"
            b"\nrunning 1 test\ntest two ... ok\n\n"
            b"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out\n"
        )
        self.assertEqual("ignored, reason", execution.parse_statuses(output.decode())["outside"])
        self.assertEqual(
            [{"target": "lib:x", "test": "two", "failure_block": "running 1 test\ntest two ... ok"}],
            self.harness(101, output),
        )

    def test_only_exact_harness_banner_counts_as_a_start(self):
        self.assertEqual([], self.harness(
            0, b"running 2 tests\ntest one ... ok\nchild running 1 test\nrunning 1 tests\n"
               b"running 2 test\nrunning 02 tests\nrunning 1 test \ntest two ... ok\n",
        ))

    def test_failed_harness_prints_one_safe_raw_log_locator(self):
        raw = (
            b"running 2 tests\r\ntest one ... FAILED\r\ntest two ... FAILED\r\n\r\nfailures:\r\n"
            b"\r\n---- one stdout ----\r\nouter wrapper\r\nrunning 1 test\r\n"
            b"test one ... FAILED\r\n\r\nfailures:\r\nnested cause\r\n"
            b"---- two stdout ----\r\nneighbor cause\r\n"
        )
        with mock.patch.object(sys, "stderr", io.StringIO()) as stderr:
            failures = self.harness(101, raw, log_name="child\noutput.log")
        self.assertEqual([
            {"target": "lib:x", "test": "one", "failure_block": "outer wrapper\nrunning 1 test\ntest one ... FAILED"},
            {"target": "lib:x", "test": "two", "failure_block": "neighbor cause"},
        ], failures)
        self.assertRegex(stderr.getvalue(), r"\Araw_failure_log='[^\n]*/child\\noutput\.log:5'\n\Z")

    def test_log_locator_falls_back_to_first_line_and_requires_validated_failure(self):
        failed = b"test one ... ok\ntest two ... FAILED\n"
        with mock.patch.object(sys, "stderr", io.StringIO()) as stderr:
            self.harness(101, failed)
        self.assertRegex(stderr.getvalue(), r"\Araw_failure_log='[^\n]*/harness\.log:1'\n\Z")
        with mock.patch.object(sys, "stderr", io.StringIO()) as stderr:
            self.harness(0, b"test one ... ok\ntest two ... ok\n")
            with self.assertRaisesRegex(execution.ExecutionError, "unsupported harness exit"):
                self.harness(0, failed)
        self.assertEqual("", stderr.getvalue())


class ExecutionTests(unittest.TestCase):
    def test_worker_build_and_execution_use_the_same_read_only_source_mount(self):
        if not pathlib.Path("/usr/bin/bwrap").is_file():
            self.skipTest("bubblewrap unavailable")
        worker = {"LAY_RESOURCE_PROFILE": "dedicated-20cpu", "LAY_RESOURCE_GUARD_ACTIVE": "1",
                  "LAY_RESOURCE_LEASE_HELD": "1"}
        with tempfile.TemporaryDirectory() as directory, mock.patch.dict(os.environ, worker):
            root = pathlib.Path(directory)
            probe = ["/bin/sh", "-ec",
                     'test "$PWD" = /run/lay-source; test -r Cargo.toml; test ! -w Cargo.toml']
            for command in (discovery.cargo_sandbox_command(probe, root),
                            execution.sandbox_command(probe, root)):
                self.assertIn("--unshare-net", command)
                self.assertEqual(0, subprocess.run(command, check=False).returncode)
            with mock.patch.dict(os.environ, LAY_RESOURCE_LEASE_HELD="0"):
                self.assertNotIn("/run/lay-source", discovery.cargo_sandbox_command(probe, root))

    def test_process_isolated_rows_are_partitioned_from_target_batch(self) -> None:
        rows = [
            {"name": "bulk", "isolation": "target"},
            {"name": "isolated", "isolation": "process"},
        ]
        bulk, isolated = execution.partition_selected(rows)
        self.assertEqual(["bulk"], [row["name"] for row in bulk])
        self.assertEqual(["isolated"], [row["name"] for row in isolated])

    def test_status_and_failure_block_parsing(self) -> None:
        output = "\n".join(
            (
                "running 2 tests",
                "test one ... ok",
                "test two ... FAILED",
                "",
                "---- two stdout ----",
                "thread 'two' panicked at expected marker",
                "",
                "failures:",
                "    two",
            )
        )
        self.assertEqual({"one": "ok", "two": "FAILED"}, execution.parse_statuses(output))
        self.assertIn("expected marker", execution.failure_block(output, "two"))

    def test_nocapture_output_cannot_hide_one_test_success_or_failure(self) -> None:
        success = "\n".join(
            (
                "running 1 test",
                "test timed_case ... timing p99=42us",
                "ok",
                "",
                "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out",
            )
        )
        failure = success.replace(
            "test result: ok. 1 passed; 0 failed; 0 ignored;",
            "test result: FAILED. 0 passed; 1 failed; 0 ignored;",
        )
        self.assertTrue(execution.performance_test_succeeded(success, "timed_case"))
        self.assertFalse(execution.performance_test_succeeded(failure, "timed_case"))

    def test_nocapture_requires_a_complete_should_panic_status(self) -> None:
        name = "outer::nested::timed_case"
        report = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out"
        complete = f"running 1 test\ntest {name} - should panic ... ok\n\n{report}\n"
        split = complete.replace(" ... ok\n", " ... panic message\nok\n")
        self.assertTrue(execution.performance_test_succeeded(complete, name))
        self.assertFalse(execution.performance_test_succeeded(complete, "timed_case"))
        self.assertFalse(execution.performance_test_succeeded(split, name))
        failed = complete.replace(" ... ok\n", " ... FAILED\n")
        self.assertFalse(execution.performance_test_succeeded(failed, name))

    def test_environment_removes_live_authority(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            env = execution.clean_environment(
                pathlib.Path(directory),
                {
                    "HOME": "/real",
                    "LAY_CONFIG_PATH": "/live/config",
                    "DBUS_SESSION_BUS_ADDRESS": "unix:path=/live",
                    "DISPLAY": ":0",
                    "NANDA_PACKAGE": "/live/package",
                    "LD_PRELOAD": "/live/inject.so",
                    "PATH": "/live/bin",
                },
            )
            self.assertEqual(
                "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
                env["PATH"],
            )
            self.assertNotEqual("/real", env["HOME"])
            self.assertNotEqual("/live/config", env["LAY_CONFIG_PATH"])
            self.assertNotIn("DBUS_SESSION_BUS_ADDRESS", env)
            self.assertNotIn("DISPLAY", env)
            self.assertNotIn("NANDA_PACKAGE", env)
            self.assertNotIn("LD_PRELOAD", env)

    def test_bubblewrap_masks_seeded_real_lay_state_and_network(self) -> None:
        if not pathlib.Path("/usr/bin/bwrap").is_file():
            self.skipTest("bubblewrap unavailable")
        with tempfile.TemporaryDirectory() as directory:
            sandbox = pathlib.Path(directory) / "sandbox"
            real_home = pathlib.Path(directory) / "real-home"
            live = real_home / ".local" / "share" / "lay"
            live.mkdir(parents=True)
            (live / "poison").write_text("must stay hidden", encoding="utf-8")
            sandbox.mkdir()
            command = execution.sandbox_command(
                [
                    "/bin/sh",
                    "-c",
                    (
                        f"test ! -e {live / 'poison'}"
                        " && test ! -e /run/dbus/system_bus_socket"
                        " && test ! -e /run/user/$(id -u)/bus"
                        " && test ! -e /run/user/$(id -u)/wayland-0"
                    ),
                ],
                sandbox,
                real_home=real_home,
            )
            self.assertIn(
                ["--ro-bind", str(sandbox / "masked"), str(live)],
                [command[index : index + 3] for index in range(len(command) - 2)],
            )
            completed = subprocess.run(
                command,
                env=execution.clean_environment(sandbox, {"PATH": "/usr/bin"}),
                check=False,
            )
            self.assertEqual(0, completed.returncode)
            self.assertIn("--unshare-net", command)

    def test_cargo_discovery_is_networkless_with_only_target_writable(self) -> None:
        if not pathlib.Path("/usr/bin/bwrap").is_file():
            self.skipTest("bubblewrap unavailable")
        with tempfile.TemporaryDirectory() as directory:
            target = pathlib.Path(directory)
            command = discovery.cargo_sandbox_command(["/bin/true"], target)
            self.assertIn("--unshare-net", command)
            run_mount = command.index("/run")
            self.assertEqual("--tmpfs", command[run_mount - 1])
            bind = command.index("--bind")
            self.assertEqual([str(target), str(target)], command[bind + 1 : bind + 3])
            self.assertEqual(0, subprocess.run(command, check=False).returncode)

    def test_external_cargo_configuration_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory) / "home" / "projects" / "lay"
            cargo_home = pathlib.Path(directory) / "home" / ".cargo"
            root.mkdir(parents=True)
            cargo_home.mkdir(parents=True)
            self.assertEqual(
                {"external": "ABSENT", "project": []},
                discovery.cargo_configuration_closure(root, cargo_home),
            )
            (cargo_home / "config.toml").write_text(
                "[build]\nrustflags = ['--cfg', 'poison']\n", encoding="utf-8"
            )
            with self.assertRaises(discovery.DiscoveryError):
                discovery.cargo_configuration_closure(root, cargo_home)


class ReuseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = pathlib.Path(tmp.name)
        self.root = home / "repo"
        self.root.mkdir()
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        self.args = argparse.Namespace(action="all", target_dir=home / "build", reuse_confirmed=True,
                                       observations_out=None, results_dir=home / "results")
        self.args.target_dir.mkdir()
        self.artifacts = {}
        rows = []
        for name in ("daemon", "ime", "other", "contract"):
            target = ("test:" if name == "contract" else "bin:") + name
            exe = self.args.target_dir / name
            exe.write_bytes(b"program")
            self.artifacts[target] = {"target": target, "executable": str(exe)}
            rows.append(dict(target=target, name=name, lane="correctness", kind="test",
                             isolation="target"))
            sources = [f"src/bin/{name}.rs"]
            if name in {"daemon", "ime"}:
                sources.append("src/bin/daemon/focus.rs")
            for path in sources:
                self.put(path, "fn test() {}")
            dep = exe.with_suffix(".d")
            dep.write_text("".join(f"{p}: {' '.join(sources)}\n" for p in (dep, exe)))
        self.put("src/lib.rs", "shared")
        self.put("docs/development/lay2-handoff.md", "notes")
        for patcher in (
            mock.patch.dict(os.environ, {"HOME": str(home), "PATH": os.environ["PATH"],
                "LAY_RESOURCE_GUARD_ACTIVE": "1", "LAY_RESOURCE_LEASE_HELD": "1"}, clear=True),
            mock.patch.object(reuse, "environment", return_value="worker"),
            mock.patch.object(cli, "source_closure_identity", return_value={}),
            mock.patch.object(cli, "load_known_failures", return_value={"failures": []}),
            mock.patch.object(cli, "run_target", return_value=([], 0.1)),
            mock.patch("builtins.print"),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)
        self.register_rows(rows)

    def put(self, name, data):
        file = self.root / name
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_text(data)

    def execute(self):
        cli.run_target.reset_mock()
        row = cli.run_non_timing(self.args, self.manifest, list(self.artifacts.values()),
                                 {"correctness", "package"}, reuse.Evidence(self.root, self.args))
        self.summary = row
        actual = {call.args[0]["target"] for call in cli.run_target.call_args_list}
        self.assertIn("test:contract", actual)
        self.assertEqual(row["executed"], len(actual))
        self.assertEqual(row["executed"] + row["reused"], row["selected"])
        return actual - {"test:contract"}

    def register_rows(self, rows, *, policy="a", toolchain="1"):
        self.manifest = ContractTests().manifest(rows)
        self.manifest["toolchain"]["release"] = toolchain
        self.manifest["targets"] = [{"target": t} for t in sorted(self.artifacts)]
        contracts.validate_manifest_shape(self.manifest)
        path = self.root / "scripts/test-lanes/manifest.json"
        self.put("scripts/test-lanes/manifest.json", contracts.canonical_json(self.manifest))
        known = dict(schema=contracts.KNOWN_SCHEMA, manifest_sha256=contracts.file_sha256(path),
                     failure_count=0, failures=[], observation_path="observation.json",
                     observation_sha256=policy * 64)
        self.put("scripts/test-lanes/known_failures.json", contracts.canonical_json(known))
        cli.load_known_failures.return_value = known

    def copy_artifacts(self):
        build = discovery.build_directory(self.root, self.args.target_dir)
        build.mkdir(parents=True, exist_ok=True)
        for artifact in self.artifacts.values():
            old = pathlib.Path(artifact["executable"])
            path = build / old.name
            shutil.copy2(old, path)
            artifact["executable"] = str(path)
            dep = old.with_suffix(".d").read_text()
            path.with_suffix(".d").write_text(dep.replace(str(old.parent), str(build)))
        return build

    def move_workspace(self):
        other = self.root.parent / "other-checkout"
        shutil.copytree(self.root, other)
        self.root = other
        self.args.target_dir = self.root.parent / "new-target"
        return self.copy_artifacts()

    @mock.patch.dict(os.environ, LAY_RESOURCE_PROFILE="dedicated-20cpu")
    def test_guarded_equivalent_worker_roots_reuse_only_identical_units(self):
        self.copy_artifacts()
        self.assertEqual(len(self.execute()), 3)
        build = self.move_workspace()
        self.assertFalse(self.execute())
        self.assertEqual(self.summary["reused"], 3)
        (build / "daemon").write_bytes(b"new")
        self.assertEqual(self.execute(), {"bin:daemon"})
        self.put("unknown-runtime-data", "new")
        self.assertEqual(len(self.execute()), 3)

    @mock.patch.dict(os.environ, LAY_RESOURCE_PROFILE="dedicated-20cpu")
    def test_worker_consumes_evidence_even_across_interrupted_and_focused_copies(self):
        self.copy_artifacts()
        self.execute()
        old = self.root, self.args.target_dir
        self.move_workspace()
        reuse.invalidate(*old, {"bin:ime"})
        self.assertEqual(self.execute(), {"bin:ime"})
        with self.subTest("interrupted before discovery"):
            with mock.patch.object(self.args, "target_dir", old[1]):
                reuse.Evidence(old[0], self.args)
            self.assertEqual(len(self.execute()), 3)

    def test_independent_roots_still_run_without_a_dedicated_mount(self):
        self.execute()
        self.move_workspace()
        self.assertEqual(len(self.execute()), 3)

    def test_only_independent_desktop_suites_are_neutral_and_direct_consumers_still_run(self):
        worksheet = "tests/test_firefox_double_shift_probe.py"
        self.put(worksheet, "original")
        self.execute()
        self.put(worksheet, "updated")
        self.assertFalse(self.execute())
        dep = self.args.target_dir / "ime.d"
        dep.write_text("".join(line + " " + worksheet + "\n" for line in dep.read_text().splitlines()))
        self.assertEqual(self.execute(), {"bin:ime"})
        self.put(worksheet, "direct input")
        self.assertEqual(self.execute(), {"bin:ime"})
        for path in ("tests/test_new_worksheet.py", "tests/fixtures/probe.py",
                     "scripts/compat/firefox_double_shift_probe.py"):
            self.put(path, "unclassified")
            self.assertEqual(len(self.execute()), 3)

    @mock.patch.dict(os.environ, LAY_RESOURCE_PROFILE="dedicated-20cpu")
    def test_logical_compiler_path_and_file_mode_are_bound_to_actual_sources(self):
        build = self.copy_artifacts()
        self.put("tests/manual/window_checklist.md", "old")
        dep = build / "ime.d"
        dep.write_text("".join(line + " /run/lay-source/tests/manual/window_checklist.md\n"
                               for line in dep.read_text().splitlines()))
        self.execute()
        self.assertFalse(self.execute())
        self.put("tests/manual/window_checklist.md", "new")
        self.assertEqual(self.execute(), {"bin:ime"})
        exe = build / "daemon"
        exe.chmod(exe.stat().st_mode ^ 0o100)
        self.assertEqual(self.execute(), {"bin:daemon"})
        dep.write_text(dep.read_text().replace("/run/lay-source/", "/run/unverified/"))
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "unknown_dependencies")

    def test_canonical_test_rows_are_scoped_to_their_compiled_owner(self):
        rows = self.manifest["tests"]
        self.assertEqual(len(self.execute()), 3)
        self.assertFalse(self.execute())
        # Replace the only test name, its isolation and its policy separately.
        ime = next(row for row in rows if row["target"] == "bin:ime")
        for change in (dict(name="renamed"), dict(isolation="process")):
            ime.update(change)
            self.register_rows(rows)
            self.assertEqual(self.execute(), {"bin:ime"})
            self.assertEqual(self.summary["reuse_misses"], {"bin:ime": "manifest"})
        self.register_rows(rows, policy="b")
        self.assertEqual(len(self.execute()), 3)

    def test_row_add_move_remove_and_compiler_manifest_dependency(self):
        rows = self.manifest["tests"]
        # A compiler dependency remains authoritative even for another owner's rows.
        dep = (self.args.target_dir / "other").with_suffix(".d")
        dep.write_text("".join(line + " scripts/test-lanes/manifest.json\n"
                               for line in dep.read_text().splitlines()))
        self.execute()
        extra = dict(target="bin:ime", name="extra", kind="test", isolation="process", lane="correctness")
        rows.append(extra)
        for action, expected in (("add", {"bin:ime"}), ("move", {"bin:ime", "bin:daemon"}),
                                 ("remove", {"bin:daemon"})):
            if action == "move":
                extra["target"] = "bin:daemon"
            if action == "remove":
                rows.remove(extra)
            self.register_rows(rows)
            cli.run_target.reset_mock()
            result = cli.run_non_timing(
                self.args, self.manifest, list(self.artifacts.values()), {"correctness", "package"},
                reuse.Evidence(self.root, self.args))
            actual = {call.args[0]["target"] for call in cli.run_target.call_args_list}
            self.assertEqual(actual, expected | {"bin:other", "test:contract"})
            self.assertEqual(result["executed"], sum(row["target"] in actual for row in rows))

    def test_known_failure_binding_is_still_a_compiler_dependency(self):
        dep = self.args.target_dir / "other.d"
        dep.write_text("".join(line + " scripts/test-lanes/known_failures.json\n"
                               for line in dep.read_text().splitlines()))
        self.execute()
        self.register_rows([dict(row, name="renamed") if row["target"] == "bin:ime" else row
                            for row in self.manifest["tests"]])
        self.assertEqual(self.execute(), {"bin:ime", "bin:other"})

    def test_missing_registries_cannot_supply_a_partial_hit(self):
        for name in ("manifest.json", "known_failures.json"):
            (self.root / "scripts/test-lanes" / name).unlink()
            self.assertEqual(len(self.execute()), 3)
            self.assertEqual(len(self.execute()), 3)
            self.assertEqual(self.summary["reuse_reason"], "unknown_dependencies")

    def test_unmatched_registry_cannot_supply_a_partial_hit(self):
        rows = self.manifest["tests"]
        self.execute()
        self.put("scripts/test-lanes/manifest.json", "{}")
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "unknown_dependencies")
        self.register_rows(rows)
        self.execute()
        stale = cli.load_known_failures.return_value.copy()
        stale["manifest_sha256"] = "0" * 64
        self.put("scripts/test-lanes/known_failures.json", contracts.canonical_json(stale))
        cli.load_known_failures.return_value = stale
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "unknown_dependencies")

    def test_miss_report_distinguishes_cold_corrupt_shared_and_partial(self):
        self.execute()
        self.assertEqual(self.summary["reuse_reason"], "missing_record")
        self.execute()
        self.assertEqual(self.summary["reuse_reason"], "matched")
        self.put("src/bin/daemon/focus.rs", "changed")
        self.execute()
        self.assertEqual(self.summary["reuse_misses"], {"bin:ime": "sources", "bin:daemon": "sources"})
        self.put("tests/manual/probe.py", "# unknown dynamic input")
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "shared")
        reuse.store_path(self.root, self.args.target_dir).write_text("{")
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "invalid_record")
        reuse.environment.return_value = "other"
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_reason"], "worker")

    def test_explanation_uses_each_candidate_origin_without_granting_a_hit(self):
        self.execute()
        self.assertEqual(self.summary["reuse_changes"][0]["cause"], "missing_record")
        initial = self.summary["unit_evidence"]
        self.put("src/bin/ime.rs", "changed")
        self.assertEqual(self.execute(), {"bin:ime"})
        self.assertEqual(self.summary["reuse_changes"], [
            {"cause": "sources", "paths": {"src/bin/ime.rs": "content"},
             "targets": {"bin:ime": initial["bin:ime"]["origin"]}}])
        origins = {k: v["origin"] for k, v in self.summary["unit_evidence"].items()}
        (self.root / "src/lib.rs").chmod(0o700)
        self.put("unknown", "a")
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(self.summary["reuse_changes"], [
            {"cause": "shared", "paths": {"src/lib.rs": "mode", "unknown": "added"},
             "targets": origins}])
        (self.root / "unknown").unlink()
        reuse.environment.return_value = "other"
        self.assertEqual(len(self.execute()), 3)
        reasons = {e["cause"]: e["paths"] for e in self.summary["reuse_changes"]}
        self.assertEqual(reasons, {"shared": {"unknown": "removed"}, "worker": {}})

    def test_older_evidence_has_unknown_paths_and_unchanged_selection(self):
        self.execute()
        path = reuse.store_path(self.root, self.args.target_dir)
        entries, _ = reuse.take(path)
        reuse.publish(path, entries)
        self.assertFalse(self.execute())
        entries, _ = reuse.take(path)
        reuse.publish(path, entries)
        self.put("src/bin/ime.rs", "changed")
        self.assertEqual(self.execute(), {"bin:ime"})
        self.assertIsNone(self.summary["reuse_changes"][0]["paths"])

    def test_experiment_note_is_neutral_only_for_nonconsumers(self):
        note = "docs/development/td121-core-experiments.md"
        self.put(note, "baseline")
        self.execute()
        self.put(note, "observation")
        self.assertEqual(self.execute(), set())
        self.put("src/bin/ime.rs", "localized change")
        self.put(note, "new observation")
        self.assertEqual(self.execute(), {"bin:ime"})
        dep = self.args.target_dir / "other.d"
        dep.write_text("".join(line + " " + note + "\n" for line in dep.read_text().splitlines()))
        self.assertEqual(self.execute(), {"bin:other"})
        self.put(note, "compiler input now")
        self.assertEqual(self.execute(), {"bin:other"})
        self.put("docs/development/td121-core-experiments-copy.md", "unknown")
        self.assertEqual(len(self.execute()), 3)

    def test_archived_notes_follow_the_same_compiler_dependency_boundary(self):
        notes = ("tech_debt/closed.md", "tech_debt/history-2026-10-17.md",
                 "docs/history/lay2-handoff.md", "docs/history/td121-core-experiments.md")
        self.execute()
        for note in notes:
            self.put(note, "moved")
        self.assertEqual(self.execute(), set())
        dep = self.args.target_dir / "other.d"
        dep.write_text("".join(line + " " + " ".join(notes) + "\n"
                               for line in dep.read_text().splitlines()))
        self.assertEqual(self.execute(), {"bin:other"})
        for note in notes:
            with self.subTest(path=note):
                self.put(note, "updated")
                self.assertEqual(self.execute(), {"bin:other"})
        self.put("docs/history/other.md", "unknown")
        self.assertEqual(len(self.execute()), 3)

    def test_selects_all_consumers_and_keeps_integration_fresh(self):
        self.assertEqual(len(self.execute()), 3)
        self.put("docs/development/lay2-handoff.md", "new notes")
        self.assertEqual(self.execute(), set())
        self.put("src/bin/ime.rs", "changed without recompilation")
        self.assertEqual(self.execute(), {"bin:ime"})
        self.put("src/bin/daemon/focus.rs", "shared between executables")
        self.assertEqual(self.execute(), {"bin:daemon", "bin:ime"})
        self.put("src/lib.rs", "common change")
        self.assertEqual(len(self.execute()), 3)
        self.put("unknown-file", "unclassified")
        self.assertEqual(len(self.execute()), 3)

    def test_executable_toolchain_and_environment_are_part_of_proof(self):
        self.execute()
        (self.args.target_dir / "ime").write_bytes(b"new")
        self.assertEqual(self.execute(), {"bin:ime"})
        self.assertEqual(self.summary["reuse_changes"][0]["paths"],
                         {str(self.args.target_dir / "ime"): "content"})
        self.register_rows(self.manifest["tests"], toolchain="2")
        self.assertEqual(len(self.execute()), 3)
        reuse.environment.return_value = "other"
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(len(self.execute()), 0)

    def test_interruption_failure_and_input_drift_leave_no_receipt(self):
        self.execute()
        reuse.Evidence(self.root, self.args)
        self.assertEqual(len(self.execute()), 3)
        cli.run_target.side_effect = execution.ExecutionError("failed")
        with self.assertRaises(execution.ExecutionError):
            self.execute()
        cli.run_target.side_effect = None
        self.assertEqual(len(self.execute()), 3)

        def drift(*args):
            self.put("src/lib.rs", "changed in flight")
            return [], 0.1

        cli.run_target.side_effect = drift
        with self.assertRaisesRegex(contracts.ContractError, "changed"):
            self.execute()
        cli.run_target.side_effect = None
        self.assertEqual(len(self.execute()), 3)

    def test_missing_and_inconsistent_dependencies_run_every_target(self):
        self.execute()
        path = self.args.target_dir / "ime.d"
        path.write_text(f"{path}: src/bin/ime.rs\n{path.with_suffix('')}: src/lib.rs")
        self.assertEqual(len(self.execute()), 3)
        path.unlink()
        self.assertEqual(len(self.execute()), 3)

    def test_corrupt_or_untrusted_record_never_supplies_a_pass(self):
        self.execute()
        path = reuse.store_path(self.root, self.args.target_dir)
        path.write_text(path.read_text().replace("PASS", "FAIL"))
        self.assertEqual(len(self.execute()), 3)
        path.write_text("{")
        self.assertEqual(len(self.execute()), 3)
        self.assertEqual(len(self.execute()), 0)
        path.chmod(0o644)
        self.assertEqual(len(self.execute()), 3)

    def test_failed_focus_invalidates_just_the_requested_target(self):
        self.execute()
        with mock.patch.object(focused, "ROOT", self.root), \
                mock.patch.object(focused, "source_closure_identity", return_value={}), \
                mock.patch.object(focused, "cargo_discovery", side_effect=discovery.DiscoveryError("broken")):
            with self.assertRaises(discovery.DiscoveryError):
                focused.run_focused(["bin:ime"], self.args.target_dir, self.root.parent / "focused")
        self.assertEqual(self.execute(), {"bin:ime"})
        self.args.action = "correctness"
        reuse.Evidence(self.root, self.args)
        self.args.action = "all"
        self.assertEqual(len(self.execute()), 3)

    def test_focused_invalidation_never_follows_a_symlink(self):
        self.execute()
        path = reuse.store_path(self.root, self.args.target_dir)
        other = self.root / "src/lib.rs"
        path.unlink()
        path.symlink_to(other)
        with self.assertRaisesRegex(contracts.ContractError, "cannot invalidate"):
            reuse.invalidate(self.root, self.args.target_dir, {"bin:ime"})
        self.assertEqual(other.read_text(), "shared")

    def test_generated_receipt_still_invalidates_a_direct_consumer(self):
        receipt = "src/generated/architecture_graph_receipt.json"
        self.put(receipt, "first")
        artifact = self.artifacts.pop("bin:other")
        artifact["target"] = "lib:lay"
        self.artifacts["lib:lay"] = artifact
        self.register_rows([dict(row, target="lib:lay") if row["target"] == "bin:other" else row
                            for row in self.manifest["tests"]])
        exe = pathlib.Path(artifact["executable"])
        dep = exe.with_suffix(".d")
        dep.write_text("".join(f"{p}: src/lib.rs {receipt}\n" for p in (dep, exe)))
        self.execute()
        self.put("graphify-out/graph.json", "index")
        self.put(receipt, "second")
        self.assertEqual(self.execute(), {"lib:lay"})

    def test_compiler_generated_source_invalidates_its_consumer(self):
        exe = self.args.target_dir / "ime"
        generated = exe.parent.parent / "build/lay-abc/out/fixture.rs"
        generated.parent.mkdir(parents=True)
        generated.write_text("before")
        dep = exe.with_suffix(".d")
        dep.write_text("".join(f"{p}: src/bin/ime.rs {generated}\n" for p in (dep, exe)))
        self.execute()
        self.assertFalse(self.execute())
        generated.write_text("after")
        self.assertEqual(self.execute(), {"bin:ime"})

    def test_ci_forced_runs_and_missing_lease_do_not_reuse(self):
        self.execute()
        for config in ({"CI": "true"}, {"LAY_RESOURCE_LEASE_HELD": "0"},
                       {"LAY_FORCE_FRESH": "1"}):
            with self.subTest(config=config), mock.patch.dict(os.environ, config):
                self.assertEqual(len(self.execute()), 3)
        self.args.reuse_confirmed = False
        self.assertEqual(len(self.execute()), 3)


class EvidenceIsolationTests(unittest.TestCase):
    def test_mocked_checks_preserve_worker_evidence(self):
        from tests.test_component_checks import ComponentChecks
        from tests.test_focused_lanes import FocusedExecutionTests

        cases = (
            FocusedExecutionTests("test_affected_ime_cannot_pass_without_runnable_owner"),
            ComponentChecks("test_real_failure_is_reported_and_manifest_drift_never_runs_tests"),
        )
        worker = {
            "LAY_RESOURCE_PROFILE": "dedicated-20cpu",
            "LAY_RESOURCE_GUARD_ACTIVE": "1",
            "LAY_RESOURCE_LEASE_HELD": "1",
        }
        entries = {
            target: {"origin": "caller", "key": target}
            for target in ("bin:lay-daemon", "bin:lay-ibus-engine", "lib:lay")
        }
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(os.environ, worker, HOME=home):
            record = reuse.store_path(ROOT, pathlib.Path(home) / "target")
            self.assertIsNotNone(record)
            for case in cases:
                with self.subTest(case=case.id()):
                    reuse.publish(record, entries)
                    before = record.read_bytes()
                    result = case.run()
                    self.assertEqual(1, result.testsRun)
                    self.assertTrue(result.wasSuccessful(), result.failures + result.errors)
                    self.assertEqual([], result.skipped)
                    self.assertEqual(before, record.read_bytes())


class WriteManifestTests(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = pathlib.Path(directory.name)
        self.target_dir = root / "target"
        self.results_dir = root / "results"
        self.manifest_path = root / "scripts" / "test-lanes" / "manifest.json"
        self.known_path = self.manifest_path.with_name("known_failures.json")
        self.observation_path = root / "evidence" / "observation.json"
        self.row = {
            "target": "lib:lay",
            "name": "existing",
            "kind": "test",
            "lane": "correctness",
            "isolation": "target",
        }
        self.updated_manifest = ContractTests.manifest([self.row, {**self.row, "name": "new"}])
        contracts.write_json(self.manifest_path, ContractTests.manifest([self.row]))
        self.observation = {
            "schema": "lay.test-failure-observation.v1",
            "manifest_sha256": "a" * 64,
            "failures": [],
        }
        contracts.write_json(self.observation_path, self.observation)
        self.known = {
            "schema": contracts.KNOWN_SCHEMA,
            "manifest_sha256": contracts.file_sha256(self.manifest_path),
            "observation_path": "evidence/observation.json",
            "observation_sha256": contracts.file_sha256(self.observation_path),
            "failure_count": 0,
            "failures": [],
            "metadata": {"recorded_by": "release verification"},
        }
        contracts.write_json(self.known_path, self.known)
        for patcher in (
            mock.patch.object(cli, "MANIFEST", self.manifest_path),
            mock.patch.object(cli, "KNOWN_FAILURES", self.known_path),
            mock.patch.object(cli, "cargo_discovery", return_value=(self.updated_manifest, [])),
            mock.patch("builtins.print"),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)

    def write_manifest(self) -> int:
        return cli.main([
            "write-manifest",
            "--target-dir", str(self.target_dir),
            "--results-dir", str(self.results_dir),
        ])

    def blocked(self, category: str) -> str:
        self.assertEqual(self.write_manifest(), 1)
        summary = contracts.load_json(self.results_dir / "SUMMARY.json")
        self.assertEqual(summary["verdict"], f"BLOCKED_{category.upper()}")
        return summary["error"]

    def original_files(self) -> dict[pathlib.Path, bytes]:
        return {
            path: path.read_bytes()
            for path in (self.manifest_path, self.known_path, self.observation_path)
        }

    def test_rebinds_verified_empty_ledger_and_repeats_identically(self) -> None:
        observation = self.observation_path.read_bytes()
        self.assertEqual(self.write_manifest(), 0)
        self.assertEqual(contracts.load_json(self.manifest_path), self.updated_manifest)
        self.assertEqual(
            contracts.load_known_failures(self.known_path, self.manifest_path),
            {**self.known, "manifest_sha256": contracts.file_sha256(self.manifest_path)},
        )
        self.assertEqual(self.observation_path.read_bytes(), observation)

        first = self.original_files()
        with mock.patch.object(pathlib.Path, "replace", side_effect=AssertionError("rewritten")):
            self.assertEqual(self.write_manifest(), 0)
        self.assertEqual(self.original_files(), first)

    def test_refuses_bad_existing_binding_or_observation_before_discovery(self) -> None:
        for field in ("manifest_sha256", "observation_sha256"):
            with self.subTest(field=field):
                contracts.write_json(self.known_path, {**self.known, field: "0" * 64})
                original = self.original_files()
                self.assertIn("manifest" if field == "manifest_sha256" else "observation",
                              self.blocked("contract"))
                self.assertEqual(self.original_files(), original)

        contracts.write_json(self.observation_path, {
            **self.observation,
            "failures": [{"target": self.row["target"], "test": self.row["name"]}],
        })
        contracts.write_json(self.known_path, {
            **self.known,
            "observation_sha256": contracts.file_sha256(self.observation_path),
        })
        original = self.original_files()
        self.assertIn("observation identities", self.blocked("contract"))
        self.assertEqual(self.original_files(), original)
        cli.cargo_discovery.assert_not_called()

    def test_refuses_even_a_verified_nonempty_ledger(self) -> None:
        failure_block = "known failure"
        row = {"target": self.row["target"], "test": self.row["name"]}
        contracts.write_json(self.observation_path, {
            **self.observation, "failures": [{**row, "failure_block": failure_block}],
        })
        contracts.write_json(self.known_path, {
            **self.known,
            "observation_sha256": contracts.file_sha256(self.observation_path),
            "failure_count": 1,
            "failures": [{
                **row,
                "lane": "correctness",
                "owner": "TD-007",
                "cluster": "remaining_semantic",
                "signature_sha256": contracts.failure_signature(failure_block),
                "signature_excerpt": contracts.failure_excerpt(failure_block),
            }],
        })
        known = contracts.load_known_failures(self.known_path, self.manifest_path)
        self.assertEqual(known["failure_count"], 1)
        original = self.original_files()
        self.assertIn("empty known-failure list", self.blocked("contract"))
        self.assertEqual(self.original_files(), original)
        cli.cargo_discovery.assert_not_called()

    def test_refuses_input_drift_during_discovery(self) -> None:
        original = self.original_files()
        for path, contents in original.items():
            with self.subTest(path=path.name):
                changed = contents + b"\n"

                def discover(_target_dir):
                    path.write_bytes(changed)
                    return self.updated_manifest, []

                with mock.patch.object(cli, "cargo_discovery", side_effect=discover):
                    self.blocked("contract")
                self.assertEqual(self.original_files(), {**original, path: changed})
                path.write_bytes(contents)

    def test_refuses_invalid_discovered_manifest(self) -> None:
        cli.cargo_discovery.return_value = ({**self.updated_manifest, "counts": {}}, [])
        original = self.original_files()
        self.assertIn("counts do not match", self.blocked("contract"))
        self.assertEqual(self.original_files(), original)

    def test_failed_ledger_replacement_restores_the_original_manifest(self) -> None:
        original = self.original_files()
        replace = pathlib.Path.replace

        def fail_ledger(staged, destination):
            if destination == self.known_path:
                self.assertEqual(contracts.load_json(self.manifest_path), self.updated_manifest)
                raise OSError("ledger replacement fault")
            return replace(staged, destination)

        with mock.patch.object(pathlib.Path, "replace", fail_ledger):
            self.assertIn("ledger replacement fault", self.blocked("infrastructure"))
        self.assertEqual(self.original_files(), original)
        self.assertEqual(contracts.load_known_failures(self.known_path, self.manifest_path), self.known)
        self.assertEqual(self.write_manifest(), 0)


class CliTests(unittest.TestCase):
    def test_source_closure_tracks_vendor_edits_and_removal(self):
        with tempfile.TemporaryDirectory() as directory, mock.patch.dict(os.environ):
            os.environ.pop(reuse.REQUEST_ENV, None)
            root = pathlib.Path(directory)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "-c", "user.name=Lay", "-c", "user.email=lay@example.invalid",
                            "commit", "-qm", "base", "--allow-empty"], cwd=root, check=True)
            with mock.patch.object(cli, "ROOT", root):
                start = cli.source_closure_identity()
                source = root / "vendor" / "local" / "src" / "lib.rs"
                source.parent.mkdir(parents=True)
                source.write_text("a")
                added = cli.source_closure_identity()
                self.assertEqual(added["files"], start["files"] + 1)
                source.write_text("b")
                self.assertNotEqual(cli.source_closure_identity()["sha256"], added["sha256"])
                source.unlink()
                self.assertEqual(cli.source_closure_identity(), start)

    def test_runtime_helper_content_and_mode_affect_evidence(self):
        with tempfile.TemporaryDirectory() as directory, mock.patch.object(reuse, "HARNESS_PATH", directory), \
                mock.patch.object(reuse.shutil, "which", side_effect=lambda n, **kw: (
                    str(pathlib.Path(directory, n)) if kw else "/bin/sh")):
            helper = pathlib.Path(directory, "dbus-daemon")
            helper.write_bytes(b"one")
            helper.chmod(0o700)
            # A synthetic sysroot keeps the fixture independent of installed Rust locations.
            with mock.patch.object(reuse.subprocess, "check_output", return_value=directory):
                helper.parent.joinpath("bin").mkdir()
                for name in ("cargo", "rustc"):
                    helper.parent.joinpath("bin", name).symlink_to("/bin/sh")
                first = reuse.environment()
                helper.write_bytes(b"two")
                self.assertNotEqual(first, reuse.environment())
                helper.chmod(0o600)
                with self.assertRaisesRegex(ValueError, "helper"):
                    reuse.environment()

    def test_blocked_summary_separates_infrastructure_and_contract(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            args = argparse.Namespace(
                action="all", results_dir=pathlib.Path(directory)
            )
            cli.write_blocked_summary(
                args, "BLOCKED_INFRASTRUCTURE", "infrastructure", RuntimeError("boom")
            )
            summary = json.loads(
                (pathlib.Path(directory) / "SUMMARY.json").read_text(encoding="utf-8")
            )
            self.assertEqual(1, summary["infrastructure_failures"])
            self.assertEqual(0, summary["contract_failures"])
            cli.write_blocked_summary(
                args, "BLOCKED_CONTRACT", "contract", RuntimeError("drift")
            )
            summary = json.loads(
                (pathlib.Path(directory) / "SUMMARY.json").read_text(encoding="utf-8")
            )
            self.assertEqual(0, summary["infrastructure_failures"])
            self.assertEqual(1, summary["contract_failures"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
