"""Development orchestration contracts; subprocesses are mocked, never live."""
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/dev-check.py"
SPEC = importlib.util.spec_from_file_location("lay_dev_check", SCRIPT)
dev = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(dev)


class PlannerTests(unittest.TestCase):
    def test_sample_is_explicit_and_never_uses_changed_or_full_selection(self):
        with mock.patch.object(dev, "git", return_value="head"), \
                mock.patch.object(dev, "changed_paths", return_value=[]), \
                mock.patch.object(dev, "run_remote", return_value=0) as remote, \
                mock.patch("sys.stdout", new=io.StringIO()):
            for args in (["sample"], ["sample", "--jobs", "20", "--round", "4"]):
                self.assertEqual(dev.main(args), 0)
                plan = remote.call_args.args[1]
                self.assertEqual(plan["mode"], "sample")
                self.assertEqual((plan["jobs"], plan["round"]), (5, 0) if len(args) == 1 else (20, 4))
            for args in (["sample", "--jobs", "0"], ["sample", "--jobs", "21"],
                         ["sample", "--round", "-1"], ["sample", "--target", "lib:lay"],
                         ["sample", "--since-pass", "anything"], ["check", "--jobs", "5"]):
                self.assertNotEqual(dev.main(args), 0)
            self.assertEqual(remote.call_count, 2)

    def test_sample_report_is_bound_to_named_representatives_and_counts(self):
        registry = self.root / "scripts/test-lanes/manifest.json"
        registry.parent.mkdir(parents=True)
        registry.write_text(json.dumps({"tests": [
            dict(target="lib:x", name="module::" + name, lane="correctness", isolation="target")
            for name in ("first", "second")]}))
        path = self.root / "SAMPLE.json"
        plan = dict(jobs=5, round=1)
        group = dict(target="lib:x", module="module", isolation="target", name="module::second",
                     size=2, status="ok")
        body = dict(schema="lay.development-sample.v1", release_credit=False, groups=[group],
                    manifest_sha256=dev.digest(registry),
                    stats=dict(**plan, eligible=2, unsampled_units=1, selected=1, passed=1, failed=0, serial=0))
        with mock.patch.object(dev, "ROOT", self.root):
            path.write_text(json.dumps(body))
            self.assertEqual(dev.read_sample(path, plan), (body["stats"], []))
            for delta in (dict(groups=[]), dict(groups=[dict(group, name="module::first")]),
                          dict(release_credit=True), dict(stats=dict(body["stats"], passed=2))):
                path.write_text(json.dumps(dict(body, **delta)))
                with self.assertRaises(ValueError):
                    dev.read_sample(path, plan)

    def test_full_selection_can_force_fresh_execution_on_worker(self):
        for flags, ci, fresh in (([], "", False), (["--fresh"], "", True), ([], "true", True)):
            with mock.patch.object(dev, "git", return_value="head"), \
                    mock.patch.object(dev, "changed_paths", return_value=["src/lib.rs"]), \
                    mock.patch.object(dev, "run_remote", return_value=0) as remote, \
                    mock.patch.dict(dev.os.environ, {"LAY_FORCE_FRESH": "", "CI": ci, "GITHUB_ACTIONS": ""}):
                self.assertEqual(dev.main(["check", *flags]), 0)
                self.assertEqual(remote.call_args.args[1]["fresh"], fresh)

    def test_tooling_only_selection_respects_explicit_overrides(self):
        cases = (([], "", "tooling"), (["--fresh"], "", "all"), (["--no-tooling"], "", "all"),
                 ([], "1", "all"), (["--base", "HEAD"], "", "all"),
                 (["--since-pass", str(self.root)], "", "all"),
                 (["--target", "lib:lay"], "", "focused"))
        with mock.patch.object(dev, "git", return_value="head"), \
                mock.patch.object(dev, "changed_paths", return_value=["tests/test_lay_work.py"]), \
                mock.patch.object(dev.tooling, "worktree_only", return_value=True), \
                mock.patch.object(dev, "run_remote", return_value=0) as remote:
            for args, force_fresh, mode in cases:
                with self.subTest(args=args, force_fresh=force_fresh), \
                        mock.patch.dict(dev.os.environ, {"LAY_FORCE_FRESH": force_fresh,
                                                         "CI": "", "GITHUB_ACTIONS": ""}):
                    self.assertEqual(dev.main(["check", *args]), 0)
                    selected = remote.call_args.args[1]
                    self.assertEqual(selected["mode"], mode)
                    if args == ["--no-tooling"]:
                        self.assertFalse(selected["fresh"])
                        self.assertEqual(selected["execution"], "resolve_after_cargo_discovery")

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / "src/bin/lay_ibus_engine").mkdir(parents=True)
        (self.root / "tests").mkdir()
        (self.root / "Cargo.toml").write_text('[package]\nname="lay"\n')
        (self.root / "tests/one.rs").write_text("#[test] fn one() {}")
        (self.root / "tests/dynamic.rs").write_text("// dynamic source contract")

    def test_worker_zero_exit_without_evidence_cannot_pass(self):
        (self.root / ".git").mkdir()
        request = self.root / "request.json"
        request.write_text(json.dumps(dict(origin_machine_id="other", target_dir="cache",
            plan=dict(mode="all", changed=[]), action="check", source_head="a", archive_sha256="b", files=[])))
        env = dict(LAY_RESOURCE_GUARD_ACTIVE="1", LAY_RESOURCE_LEASE_HELD="1",
                   LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20",
                   RUST_TEST_THREADS="1", CARGO_TARGET_DIR="cache")
        registry = self.root / "scripts/test-lanes/manifest.json"
        registry.parent.mkdir(parents=True)
        registry.write_text('{"tests":[]}')
        with mock.patch.object(dev, "ROOT", self.root), mock.patch.dict(dev.os.environ, env), \
                mock.patch.object(dev, "assert_remote"), mock.patch.object(dev, "prepare_workspace"), \
                mock.patch.object(dev, "verify_snapshot_receipt"), \
                mock.patch.object(dev.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)):
            self.assertEqual(dev.worker(request), 1)
        saved = json.loads((self.root / "RESULT.json").read_text())
        self.assertEqual(saved["verdict"], "FAIL")
        self.assertIn("invalid summary", saved["error"])

    def test_tooling_worker_completes_only_the_frozen_python_checks(self):
        (self.root / ".git").mkdir()
        registry = "scripts/test-lanes/manifest.json"
        paths = ["scripts/native_diagnostics/gnome.py", "tests/test_lay_work.py"]
        members = []
        for name in [registry, *paths]:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("{}\n")
            members.append(dict(path=name, sha256=dev.digest(path), mode=path.stat().st_mode & 0o777))
        plan = dict(mode="tooling", scope="development_tooling_only", release_credit=False,
                    changed=paths, targets=[])
        data = dict(schema="lay.development-snapshot.v1", action="check", source_head="a",
                    archive_sha256="b", target_dir="cache", origin_machine_id="other",
                    plan=plan, files=members)
        request = self.root / "request.json"
        request.write_text(json.dumps(data))
        (self.root / "transport.json").write_text(json.dumps(dict(result_fetched=True, returncode=0)))
        env = dict(LAY_RESOURCE_GUARD_ACTIVE="1", LAY_RESOURCE_LEASE_HELD="1",
                   LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20",
                   RUST_TEST_THREADS="1", CARGO_TARGET_DIR="cache")
        with mock.patch.object(dev, "ROOT", self.root), mock.patch.dict(dev.os.environ, env), \
                mock.patch.object(dev, "assert_remote"), mock.patch.object(dev, "prepare_workspace"), \
                mock.patch.object(dev, "verify_snapshot_receipt"), \
                mock.patch.object(dev.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            self.assertEqual(dev.worker(request), 0)
            bad = self.root / "missing"
            bad.mkdir()
            incomplete = {**data, "files": members[:-1]}
            (bad / "request.json").write_text(json.dumps(incomplete))
            with self.assertRaisesRegex(ValueError, "unproven tooling selection"):
                dev.worker(bad / "request.json")
        self.assertEqual([call.args[0] for call in run.call_args_list], [
            ["python3", "-m", "py_compile", *paths],
            ["scripts/check-lay-tests.sh", "self-test"],
            ["python3", "-m", "unittest", "tests.test_native_diagnostics_suite",
             "tests.test_xrdp_diagnostics"],
        ])
        result = json.loads((self.root / "RESULT.json").read_text())
        self.assertEqual(result["scope"], "development_tooling_only")
        self.assertIs(result["release_credit"], False)
        dev.check_tooling(result, data)
        with self.assertRaisesRegex(ValueError, "incomplete tooling completion"):
            dev.check_tooling(dict(result, commands=result["commands"][:-1]), data)
        with self.assertRaisesRegex(ValueError, "missing completed all-target evidence"):
            dev.verified_run(self.root, self.root)

    def test_desktop_checks_follow_changed_reviewed_and_prior_inputs_once_before_rust(self):
        firefox = "tests/test_firefox_double_shift_probe.py"
        kde = "tests/test_kde_ime_startup.py"
        plan = dict(changed=[firefox], review=dict(basis="verify_dependencies",
                    changes={firefox: "mode", kde: "content"}, prior_changes=["tests/test_ime_client_setup.py"]))
        expected = ["python3", "-m", "unittest", "tests.test_firefox_double_shift_probe",
                    "tests.test_ime_client_setup", "tests.test_kde_ime_startup"]
        commands = dev.all_commands(plan)
        self.assertEqual(commands.count(expected), 1)
        self.assertLess(commands.index(expected), commands.index(["scripts/check-lay-tests.sh", "self-test"]))
        self.assertNotIn(expected, dev.all_commands(dict(changed=["src/lib.rs"])))
        unknown = dev.all_commands(dict(changed=[], review=dict(basis="unknown", changes=None)))
        self.assertEqual(unknown[0], ["python3", "-m", "unittest",
                                     *[p[:-3].replace("/", ".") for p in sorted(dev.reuse.DESKTOP_SUITES)]])
        # A caller cannot drop those independent tests and claim a passing all-run.
        with self.assertRaisesRegex(ValueError, "incomplete command sequence"):
            dev.check_all(dict(plan=plan, commands=[dict(argv=c, returncode=0)
                                                   for c in commands if c != expected]), {})

    def test_all_worker_and_receipt_require_affected_diagnostics(self):
        (self.root / ".git").mkdir()
        registry = self.root / "scripts/test-lanes/manifest.json"
        registry.parent.mkdir(parents=True)
        registry.write_text(json.dumps({"tests": [dict(target="lib:lay", lane="correctness")]}))
        rows = [dict(path=registry.relative_to(self.root).as_posix(), sha256=dev.digest(registry),
                     mode=registry.stat().st_mode & 0o777)]
        summary = dict(verdict="PASS", infrastructure_failures=0, selected_by_lane={"correctness": 1},
                       reused_by_target={}, elapsed_by_target_seconds={"lib:lay": 0.1},
                       selected=1, executed=1, passed=1, failed=0, reused=0)
        env = dict(LAY_RESOURCE_GUARD_ACTIVE="1", LAY_RESOURCE_LEASE_HELD="1",
                   LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20",
                   RUST_TEST_THREADS="1", CARGO_TARGET_DIR="cache")
        gnome = "scripts/native_diagnostics/gnome.py"
        xrdp = "tests/test_xrdp_diagnostics.py"
        cases = (
            ("mixed", dict(changed=[gnome, "src/lib.rs"]), [gnome, "src/lib.rs"]),
            ("fresh", dict(changed=[xrdp], fresh=True), [xrdp]),
            ("committed_delta", dict(changed=[], review=dict(basis="verify_dependencies",
                                                             changes={gnome: "content"}, prior_changes=[])), [gnome]),
            ("prior_delta", dict(changed=[], review=dict(basis="unchanged", changes={}, prior_changes=[xrdp])),
             [xrdp]),
        )
        for name, selected, affected in cases:
            with self.subTest(name=name):
                run = self.root / name
                (run / "tests").mkdir(parents=True)
                (run / "tests/SUMMARY.json").write_text(json.dumps(summary))
                request = run / "request.json"
                request.write_text(json.dumps(dict(schema="lay.development-snapshot.v1", action="check",
                    source_head="a", archive_sha256="b", target_dir="cache", origin_machine_id="other",
                    plan=dict(mode="all", **selected), files=rows)))
                (run / "transport.json").write_text(json.dumps(dict(result_fetched=True, returncode=0)))
                with mock.patch.object(dev, "ROOT", self.root), mock.patch.dict(dev.os.environ, env), \
                        mock.patch.object(dev, "assert_remote"), mock.patch.object(dev, "prepare_workspace"), \
                        mock.patch.object(dev, "verify_snapshot_receipt"), \
                        mock.patch.object(dev.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as child:
                    self.assertEqual(dev.worker(request), 0)
                diagnostics = ["python3", "-m", "unittest", "tests.test_native_diagnostics_suite",
                               "tests.test_xrdp_diagnostics"]
                self.assertEqual([call.args[0] for call in child.call_args_list], [
                    ["scripts/cargo-guard.sh", "fmt", "--all", "--check"],
                    ["scripts/check-lay-tests.sh", "self-test"], diagnostics,
                    ["scripts/check-lay-tests.sh", "all",
                     "--no-reuse-confirmed" if selected.get("fresh") else "--reuse-confirmed",
                     "--target-dir", "cache", "--results-dir", str(run / "tests")],
                ])
                _, proven_paths = dev.verified_run(run, self.root)
                self.assertEqual(proven_paths, affected)
                result_file = run / "RESULT.json"
                saved = json.loads(result_file.read_text())
                recorded = saved["commands"]
                for incomplete in (recorded[:2] + recorded[3:],
                                   [*recorded[:2], dict(recorded[2], argv=diagnostics[:-1]), recorded[3]]):
                    result_file.write_text(json.dumps(dict(saved, commands=incomplete)))
                    with self.assertRaisesRegex(ValueError, "incomplete command sequence"):
                        dev.verified_run(run, self.root)

    def test_worker_dispatches_and_reports_affected_ime_omissions(self):
        (self.root / ".git").mkdir()
        owner = "bin:lay-ibus-engine"
        omitted = {"test:audit": "ignored_only", "test:feature_gated": "empty_harness"}
        plan = dict(mode="focused", selection="affected_ime", targets=[owner, *omitted], changed=[])
        env = dict(LAY_RESOURCE_GUARD_ACTIVE="1", LAY_RESOURCE_LEASE_HELD="1",
                   LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20",
                   RUST_TEST_THREADS="1", CARGO_TARGET_DIR="cache")
        complete = dict(schema="lay.focused-test-run.v1", selection="affected_ime",
                        scope="development-only-not-release", runtime_authority_changed=False,
                        release_receipt=False, requested_targets=plan["targets"], verdict="PASS",
                        elapsed_by_target_seconds={owner: 0.1}, omitted_targets=omitted,
                        selected=2, executed=2, passed=2, failed=0)
        for name, summary in (("complete", complete), ("missing", None),
                              ("incomplete", dict(complete, omitted_targets={"test:audit": "ignored_only"}))):
            with self.subTest(name=name):
                run = self.root / name
                (run / "tests").mkdir(parents=True)
                request = run / "request.json"
                request.write_text(json.dumps(dict(origin_machine_id="other", target_dir="cache",
                    plan=plan, action="check", source_head="a", archive_sha256="b", files=[])))
                if summary is not None:
                    (run / "tests/SUMMARY.json").write_text(json.dumps(summary))
                with mock.patch.object(dev, "ROOT", self.root), mock.patch.dict(dev.os.environ, env), \
                        mock.patch.object(dev, "assert_remote"), mock.patch.object(dev, "prepare_workspace"), \
                        mock.patch.object(dev, "verify_snapshot_receipt"), \
                        mock.patch.object(dev.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as command:
                    self.assertEqual(0 if name == "complete" else 1, dev.worker(request))
                self.assertEqual(command.call_args.args[0], [
                    "scripts/check-lay-tests.sh", "focused", "--affected-ime-target", owner,
                    "--affected-ime-target", "test:audit", "--affected-ime-target", "test:feature_gated",
                    "--target-dir", "cache", "--results-dir", str(run / "tests"),
                ])
                saved = json.loads((run / "RESULT.json").read_text())
                if name == "complete":
                    self.assertEqual("PASS", saved["verdict"])
                    self.assertEqual(dict(executed_targets=[owner], omitted_targets=omitted), saved["coverage"])
                else:
                    self.assertEqual("FAIL", saved["verdict"])
                    self.assertIn("invalid summary", saved["error"])

    def test_worker_registers_verified_ignored_files_for_reuse_and_source_closure(self):
        from test_lanes import cli

        workspace = self.root / "workspace"
        (workspace / "src").mkdir(parents=True)
        (self.root / ".workspace-owner").write_text("lay-development-snapshot-v1\n")
        (workspace / ".gitignore").write_text("*.fixture\n")
        (workspace / "src/lib.rs").write_text("// ordinary source\n")
        ignored = "src/runtime[1]\ninput.fixture"
        neighbour = "src/runtime1\ninput.fixture"
        (workspace / ignored).write_bytes(b"first\n")
        (workspace / ignored).chmod(0o751)
        (workspace / neighbour).write_bytes(b"not delivered\n")
        ordinary = [".gitignore", "src/lib.rs"]
        env = dict(LAY_RESOURCE_GUARD_ACTIVE="1", LAY_RESOURCE_LEASE_HELD="1",
                   LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20",
                   RUST_TEST_THREADS="1", CARGO_TARGET_DIR="cache")
        real_run = subprocess.run

        def observe(run, paths, *, regenerate=False):
            request = self.root / run / "request.json"
            request.parent.mkdir()
            rows = [dict(path=name, sha256=dev.digest(workspace / name),
                         mode=(workspace / name).stat().st_mode & 0o777) for name in paths]
            request.write_text(json.dumps(dict(origin_machine_id="other", target_dir="cache",
                workspace_dir=str(workspace), plan=dict(mode="self-test", changed=[]),
                action="self-test", source_head="a", archive_sha256="b", files=rows)))
            observed = {}

            def dispatch(command, **kwargs):
                if command[0] == "git":
                    return real_run(command, **kwargs)
                self.assertEqual(["python3", "-m", "unittest", "-v", *dev.SELF_TESTS], command)
                if regenerate:
                    (workspace / ignored).write_bytes(b"generated by the check\n")
                with mock.patch.dict(dev.os.environ, kwargs.get("env", {})):
                    observed.update(inputs=dev.reuse.inputs(workspace), closure=cli.source_closure_identity())
                return subprocess.CompletedProcess(command, 0)

            with mock.patch.object(dev, "ROOT", workspace), mock.patch.object(cli, "ROOT", workspace), \
                    mock.patch.dict(dev.os.environ, env), mock.patch.object(dev, "assert_remote"), \
                    mock.patch.object(subprocess, "run", side_effect=dispatch):
                self.assertEqual(0, dev.worker(request))
            self.assertEqual(set(paths), set(observed["inputs"]))
            return observed

        first = observe("first", [*ordinary, ignored])
        self.assertEqual(2, first["closure"]["files"])
        self.assertEqual(0o751, (workspace / ignored).stat().st_mode & 0o777)
        self.assertEqual(b"first\n", (workspace / ignored).read_bytes())
        (workspace / ignored).write_bytes(b"changed\n")
        # Some established workers already have Git history and staged data.
        def git(*args):
            return subprocess.check_output(["git", "-c", "user.name=Lay test", "-c",
                                            "user.email=lay-test@invalid", "-c", "commit.gpgsign=false",
                                            *args], cwd=workspace)

        git("add", "--", "src/lib.rs")
        git("commit", "-qm", "worker history")
        git("add", "--", ".gitignore")
        original_index = (workspace / ".git/index").read_bytes()
        original_head = git("rev-parse", "HEAD")
        changed = observe("changed", [*ordinary, ignored])
        self.assertNotEqual(first["inputs"][ignored], changed["inputs"][ignored])
        self.assertNotEqual(first["closure"]["sha256"], changed["closure"]["sha256"])
        (workspace / ignored).unlink()
        removed = observe("removed", ordinary, regenerate=True)
        self.assertEqual(1, removed["closure"]["files"])
        self.assertNotEqual(changed["closure"]["sha256"], removed["closure"]["sha256"])
        self.assertEqual(original_index, (workspace / ".git/index").read_bytes())
        self.assertEqual(original_head, git("rev-parse", "HEAD"))

    def test_replacing_with_older_source_does_not_restore_stale_cargo_mtime(self):
        folder = self.root / "mirror"
        request = folder / "run/request.json"
        workspace = folder / "workspace"
        request.parent.mkdir(parents=True)
        source = request.parent / "source"
        source.mkdir()
        file = source / "test.rs"
        dest = workspace / file.name
        req = {"workspace_dir": str(workspace)}
        with mock.patch.object(dev, "ROOT", source), mock.patch.object(dev.os, "execv"):
            file.write_text("assert!(true);")
            dev.prepare_workspace(req, request)
            dev.os.utime(dest, (100, 100))
            dev.prepare_workspace(req, request)
            self.assertEqual(100, dest.stat().st_mtime)
            file.write_text("assert!(false);")
            dev.os.utime(file, (10, 10))
            dev.prepare_workspace(req, request)
            self.assertGreater(dest.stat().st_mtime, 100)
            self.assertEqual(file.read_bytes(), dest.read_bytes())

    def test_check_default_is_one_record_with_explicit_verbose_opt_out(self):
        for args, compact in (([], True), (["--compact"], True), (["--verbose"], False)):
            with self.subTest(args=args), mock.patch.object(dev, "git", return_value="abc"), \
                    mock.patch.object(dev, "changed_paths", return_value=["Cargo.toml"]), \
                    mock.patch.object(dev, "run_remote", return_value=0) as remote:
                self.assertEqual(dev.main(["check", *args]), 0)
                self.assertEqual(remote.call_args.args[0].compact, compact)

    def test_clean_or_blocked_development_returns_one_json_record(self):
        with mock.patch.object(dev, "git", return_value="abc"), \
                mock.patch.object(dev, "changed_paths", return_value=[]), \
                mock.patch("sys.stdout", new_callable=io.StringIO) as out:
            self.assertEqual(dev.main(["check"]), 0)
            self.assertEqual(json.loads(out.getvalue())["status"], "NO_CHANGES")
        failure = subprocess.CalledProcessError(1, ["ssh", "private-argv"], stderr=b"bad host")
        with mock.patch.object(dev, "git", side_effect=failure), \
                mock.patch("sys.stdout", new_callable=io.StringIO) as out:
            self.assertEqual(dev.main(["check"]), 1)
            self.assertEqual(json.loads(out.getvalue())["status"], "BLOCKED")
            self.assertNotIn("private-argv", out.getvalue())

    def test_short_error_retains_cause_not_previous_stage_or_repeated_output(self):
        log = self.root / "run.log"
        log.write_text("error: earlier step\n== affected tests ==\ntest_blocked_summary ... ok\nerror: real failure\n"
                       + ("repeated output " * 400 + "\n") * 5)
        result = dev.diagnostic(log)
        self.assertIn("real failure", result)
        self.assertNotIn("earlier step", result)
        self.assertLessEqual(len(result), 720)

    def test_ime_includes_every_integration_consumer_not_only_literal_matches(self):
        result = dev.plan(["src/bin/lay_ibus_engine/engine.rs"], self.root)
        self.assertEqual("focused", result["mode"])
        self.assertEqual("affected_ime", result["selection"])
        self.assertEqual(["bin:lay-ibus-engine", "test:dynamic", "test:one"], result["targets"])

    def test_batch_tooling_override_preserves_affected_ime_selection(self):
        with mock.patch.object(dev, "ROOT", self.root), mock.patch.object(dev, "git", return_value="head"), \
                mock.patch.object(dev, "changed_paths", return_value=["src/bin/lay_ibus_engine/engine.rs"]), \
                mock.patch.object(dev, "run_remote", return_value=0) as remote:
            self.assertEqual(dev.main(["check", "--no-tooling"]), 0)
        selected = remote.call_args.args[1]
        self.assertEqual((selected["mode"], selected["selection"]), ("focused", "affected_ime"))
        self.assertEqual(selected["targets"], ["bin:lay-ibus-engine", "test:dynamic", "test:one"])

    def test_explicit_targets_drop_the_affected_ime_selection(self):
        implicit = dev.plan(["src/bin/lay_ibus_engine/engine.rs"], self.root)
        with mock.patch.object(dev, "git", return_value="head"), \
                mock.patch.object(dev, "changed_paths", return_value=implicit["changed"]), \
                mock.patch.object(dev, "plan", return_value=implicit), \
                mock.patch.object(dev, "run_remote", return_value=0) as remote:
            self.assertEqual(0, dev.main(["check", "--target", "test:one"]))
        explicit = remote.call_args.args[1]
        self.assertEqual("focused", explicit["mode"])
        self.assertEqual(["test:one"], explicit["targets"])
        self.assertNotIn("selection", explicit)

    def test_ime_deletion_keeps_owner_and_contracts(self):
        self.assertEqual("focused", dev.plan(["src/bin/lay_ibus_engine/deleted.rs"], self.root)["mode"])

    def test_shared_manifest_unknown_and_mixed_paths_broaden(self):
        for paths in (["src/lib.rs"], ["Cargo.toml"], ["tests/deleted.rs"],
                      ["some-new-tool"], ["src/bin/lay_ibus_engine.rs", "src/shared.rs"]):
            with self.subTest(paths=paths):
                self.assertEqual("all", dev.plan(paths, self.root)["mode"])

    def test_tooling_planner_checks_exact_paths_and_git_status(self):
        work = "tests/test_lay_work.py"
        graph = "graphify-out/graph.json"
        gnome = "scripts/native_diagnostics/gnome.py"
        receipt = "src/generated/architecture_graph_receipt.json"
        self.assertEqual(dev.plan([work], self.root)["mode"], "all")
        for path in (work, graph, gnome, receipt):
            dest = self.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.touch()
        for args in (["init", "-q"], ["add", "--", work], ["-c", "user.name=Lay", "-c",
                     "user.email=lay@example.invalid", "commit", "-qm", "tooling baseline"]):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)
        for paths in ([work], [work, graph], [gnome]):
            with self.subTest(paths=paths):
                result = dev.plan(paths, self.root)
                self.assertEqual((result["mode"], result["scope"]), ("tooling", "development_tooling_only"))
                self.assertIs(result["release_credit"], False)
        for mixed in (receipt, "graphify-out/unknown.json", "tests/one.rs"):
            with self.subTest(mixed=mixed):
                self.assertEqual(dev.plan([work, mixed], self.root)["mode"], "all")

        renamed = "tests/test_lay_report.py"
        subprocess.run(["git", "mv", work, renamed], cwd=self.root, check=True, capture_output=True)
        (self.root / work).touch()
        self.assertEqual(dev.plan([work, renamed], self.root)["mode"], "all")

    def test_cross_binary_source_import_broadens(self):
        (self.root / "src/bin/other.rs").write_text('#[path="lay_ibus_engine/state.rs"] mod state;')
        self.assertEqual("all", dev.plan(["src/bin/lay_ibus_engine/state.rs"], self.root)["mode"])

    def test_dynamic_source_include_broadens(self):
        (self.root / "src/lib.rs").write_text('include!(concat!(env!("OUT_DIR"), "/code.rs"));')
        self.assertEqual("all", dev.plan(["src/bin/lay_ibus_engine/state.rs"], self.root)["mode"])

    def test_no_changes_is_not_a_test_pass(self):
        self.assertEqual("none", dev.plan([], self.root)["mode"])

    def test_since_pass_requires_success_and_compares_bytes_modes_and_renames(self):
        names = ["tests/one.rs", "tests/dynamic.rs", "Cargo.toml", "DEVELOPMENT.md"]
        (self.root / names[-1]).write_text("first")
        registry = self.root / "scripts/test-lanes/manifest.json"
        registry.parent.mkdir(parents=True)
        registry.write_text(json.dumps(dict(tests=[
            dict(target="test:one", lane="package"), dict(target="lib:lay", lane="correctness")])))
        names.append(str(registry.relative_to(self.root)))
        rows = [dict(path=n, mode=(self.root / n).stat().st_mode & 0o777,
                     sha256=dev.digest(self.root / n)) for n in names]
        identity = dict(source_head="a" * 40, archive_sha256="b" * 64,
                        plan=dict(mode="all", changed=["src/one.rs"], review={
                            "prior_changes": ["src/two.rs"], "changes": {"src/three.rs": "content"}}))
        def save(name, value):
            (self.root / (name + ".json")).write_text(json.dumps(value))
        save("request", dict(**identity, schema="lay.development-snapshot.v1", action="check", files=rows))
        save("transport", dict(returncode=0, result_fetched=True))
        commands = [["scripts/cargo-guard.sh", "fmt", "--all", "--check"],
                    ["scripts/check-lay-tests.sh", "self-test"],
                    ["scripts/check-lay-tests.sh", "all", "--reuse-confirmed"]]
        coverage = dict(verdict="PASS", infrastructure_failures=0, selected_by_lane=dict(correctness=1, package=1),
                        reused_by_target={"lib:lay": 1}, executed_targets=["test:one"])
        receipt = dict(**identity, inventory_sha256=dev.reuse.digest(rows), verdict="PASS", coverage=coverage,
                       commands=[dict(argv=cmd, returncode=0) for cmd in commands],
                       tests=dict(selected=2, executed=1, passed=1, failed=0, reused=1), returncode=0)
        with mock.patch.object(dev, "file_list", return_value=names):
            def compare():
                return dev.after_review(self.root, self.root)
            self.assertEqual(compare()["basis"], "unknown")
            save("RESULT", receipt)
            self.assertEqual(compare()["basis"], "unchanged")
            self.assertEqual(compare()["prior_changes"], ["src/one.rs", "src/three.rs", "src/two.rs"])
            (self.root / "DEVELOPMENT.md").write_text("second")
            self.assertEqual(compare()["basis"], "notes")
            (self.root / "Cargo.toml").chmod(0o700)
            (self.root / "tests/dynamic.rs").write_text("v2")
            (self.root / "tests/one.rs").rename(self.root / "tests/two.rs")
            names[0] = "tests/two.rs"
            delta = compare()
            self.assertEqual(delta["basis"], "verify_dependencies")
            self.assertEqual(delta["changes"], {"DEVELOPMENT.md": "content",
                "tests/one.rs": "removed", "tests/two.rs": "added",
                "tests/dynamic.rs": "content", "Cargo.toml": "mode"})
            for change in (dict(verdict="FAIL"), dict(inventory_sha256="x"), dict(commands=[]),
                           dict(coverage=None), dict(coverage=dict(coverage, executed_targets=[])),
                           dict(coverage=dict(coverage, verdict="PASS_WITH_EXACT_KNOWN_FAILURES")),
                           dict(coverage=dict(coverage, reused_by_target={"test:one": 1},
                                              executed_targets=["lib:lay"])),
                           dict(tests=dict(selected=1, executed=0, passed=0, reused=1, failed=0)),
                           dict(tests=dict(receipt["tests"], selected=3))):
                save("RESULT", {**receipt, **change})
                self.assertEqual(compare()["basis"], "unknown")
            save("RESULT", receipt)
            registry.write_text("{}")
            self.assertEqual(compare()["basis"], "unknown")

    def test_failed_prior_broadens_even_a_private_edit_to_a_fresh_check(self):
        with mock.patch.object(dev, "git", return_value="head"), \
                mock.patch.object(dev, "plan", return_value=dict(mode="focused", targets=["bin:x"],
                                                                changed=["src/bin/lay_ibus_engine/engine.rs"],
                                                                selection="affected_ime")), \
                mock.patch.object(dev, "run_remote", return_value=0) as remote:
            self.assertEqual(dev.main(["check", "--since-pass", str(self.root)]), 0)
        selected = remote.call_args.args[1]
        self.assertEqual(selected["mode"], "all")
        self.assertTrue(selected["fresh"])
        self.assertFalse(selected["targets"])
        self.assertNotIn("selection", selected)
        self.assertEqual(selected["review"], {"basis": "unknown", "changes": None})
        self.assertEqual(dev.all_commands(selected), [
            ["python3", "-m", "unittest", "tests.test_firefox_compat_adapter",
             "tests.test_firefox_double_shift_probe", "tests.test_ime_client_setup",
             "tests.test_kde_ime_startup"],
            ["scripts/cargo-guard.sh", "fmt", "--all", "--check"],
            ["scripts/check-lay-tests.sh", "self-test"],
            ["scripts/check-lay-tests.sh", "all", "--no-reuse-confirmed"],
        ])

    def test_git_change_detection_preserves_both_sides_and_nul_names(self):
        with mock.patch.object(dev, "git", side_effect=["old.rs\0new.rs\0", "with\nnewline.rs\0",
                                                       "added.rs\0"]) as call:
            self.assertEqual(["added.rs", "new.rs", "old.rs", "with\nnewline.rs"], dev.changed_paths(self.root))
        self.assertIn("--cached", call.call_args_list[0].args)
        for command in call.call_args_list[:2]:
            self.assertIn("--no-renames", command.args)
            self.assertNotIn("--diff-filter=ACMRTUXB", command.args)

    def test_snapshot_is_complete_and_sha_matches_extracted_bytes(self):
        names = ["Cargo.toml", "tests/one.rs", "tests/dynamic.rs"]
        archive = self.root / "source.tar"
        with mock.patch.object(dev, "file_list", return_value=names), mock.patch.object(dev, "git", return_value="abc123\n"), mock.patch.object(dev, "changed_paths", return_value=[]):
            receipt = dev.snapshot(self.root, archive, {"mode": "all", "source_head": "abc123", "changed": []})
        self.assertEqual(dev.digest(archive), receipt["archive_sha256"])
        with tarfile.open(archive) as bundle:
            self.assertEqual(names, bundle.getnames())
        self.assertEqual("abc123", receipt["source_head"])

    def test_worker_bootstrap_preserves_checked_permissions_in_private_tree(self):
        archive = self.root / "source.tar"
        names = ["Cargo.toml", "tests/one.rs"]
        for name, mode in zip(names, (0o664, 0o775)):
            (self.root / name).chmod(mode)
        with mock.patch.object(dev, "file_list", return_value=names), \
                mock.patch.object(dev, "git", return_value="abc"), \
                mock.patch.object(dev, "changed_paths", return_value=[]):
            req = dev.snapshot(self.root, archive, {"source_head": "abc", "changed": []})
        (self.root / "request.json").write_text(json.dumps(req))
        subprocess.run([dev.sys.executable, "-B", "-c", dev.BOOTSTRAP, str(self.root)], check=True)
        dest = self.root / "source"
        self.assertEqual(dest.stat().st_mode & 0o777, 0o700)
        for row in req["files"]:
            f = dest / row["path"]
            self.assertEqual((dev.digest(f), f.stat().st_mode & 0o777), (row["sha256"], row["mode"]))

    def test_snapshot_rejects_symlink_even_inside_repo(self):
        (self.root / "link").symlink_to("Cargo.toml")
        with mock.patch.object(dev, "file_list", return_value=["link"]), mock.patch.object(dev, "git", return_value="abc"), mock.patch.object(dev, "changed_paths", return_value=[]):
            with self.assertRaisesRegex(ValueError, "unsupported snapshot"):
                dev.snapshot(self.root, self.root / "source.tar", {"source_head": "abc", "changed": []})

    def test_snapshot_refuses_source_drift(self):
        with mock.patch.object(dev, "file_list", return_value=["Cargo.toml"]), mock.patch.object(dev, "digest", return_value="changed"), mock.patch.object(dev, "git", return_value="abc"), mock.patch.object(dev, "changed_paths", return_value=[]):
            with self.assertRaisesRegex(ValueError, "source changed"):
                dev.snapshot(self.root, self.root / "source.tar", {"source_head": "abc", "changed": []})

    def test_tooling_snapshot_rechecks_status_before_archiving(self):
        paths = ["tests/test_lay_work.py"]
        archive = self.root / "source.tar"
        with mock.patch.object(dev, "git", return_value="abc"), \
                mock.patch.object(dev, "changed_paths", return_value=paths), \
                mock.patch.object(dev.tooling, "worktree_only", return_value=False):
            with self.assertRaisesRegex(ValueError, "tooling paths changed type or status"):
                dev.snapshot(self.root, archive, dict(mode="tooling", source_head="abc", changed=paths))
        self.assertFalse(archive.exists())

    def test_new_shared_edit_after_planning_refuses_before_archiving(self):
        with mock.patch.object(dev, "git", return_value="abc"), mock.patch.object(dev, "changed_paths", return_value=["src/lib.rs"]):
            with self.assertRaisesRegex(ValueError, "planning inputs changed"):
                dev.snapshot(self.root, self.root / "source.tar", {"source_head": "abc", "changed": []})
        self.assertFalse((self.root / "source.tar").exists())

    def test_head_change_after_planning_is_not_misattributed(self):
        with mock.patch.object(dev, "git", return_value="new-head"):
            with self.assertRaisesRegex(ValueError, "planning inputs changed"):
                dev.snapshot(self.root, self.root / "source.tar", {"source_head": "old-head", "changed": []})

    def test_changed_path_set_drift_during_snapshot_is_rejected(self):
        with mock.patch.object(dev, "git", return_value="abc"), mock.patch.object(dev, "changed_paths", side_effect=[[], ["new-shared.rs"]]), mock.patch.object(dev, "file_list", return_value=[]):
            with self.assertRaisesRegex(ValueError, "planning inputs changed"):
                dev.snapshot(self.root, self.root / "source.tar", {"source_head": "abc", "changed": []})

    def test_configuration_rejects_shell_options_and_broad_paths(self):
        config = self.root / "config.json"
        base = {"remote": "e@worker", "runs_dir": "/home/e/projects/lay-dev", "target_dir": "/home/e/projects/lay/target"}
        config.write_text(json.dumps(base))
        self.assertEqual(base, dev.load_config(config))
        for key, value in (("remote", "-oProxyCommand=bad"), ("remote", "host;touch bad"),
                           ("runs_dir", "/"), ("target_dir", "/home/e/../target"),
                           ("runs_dir", "/home/e/.cache/lay/development"),
                           ("target_dir", "/home/e/.local/share/lay/target")):
            config.write_text(json.dumps({**base, key: value}))
            with self.assertRaises(ValueError):
                dev.load_config(config)

    def test_same_machine_is_refused_before_execution(self):
        with mock.patch.object(Path, "read_text", return_value="machine\n"):
            with self.assertRaisesRegex(ValueError, "refusing local"):
                dev.assert_remote("machine")

    def test_worker_without_resource_guard_cannot_execute(self):
        request = self.root / "request.json"
        request.write_text(json.dumps({"origin_machine_id": "remote-origin", "target_dir": "/some/target"}))
        with mock.patch.object(dev, "assert_remote"), mock.patch.dict(dev.os.environ, {}, clear=True), mock.patch.object(subprocess, "run") as run:
            with self.assertRaisesRegex(ValueError, "resource guard"):
                dev.worker(request)
            run.assert_not_called()

    def test_existing_result_is_never_overwritten(self):
        output = self.root / "result.json"
        dev.write_json(output, {"first": True})
        with self.assertRaises(FileExistsError):
            dev.write_json(output, {"second": True})
        self.assertEqual({"first": True}, json.loads(output.read_text()))

    def test_existing_unowned_workspace_is_never_synced(self):
        run = self.root / "run-123"
        run.mkdir()
        workspace = self.root / "workspace"
        workspace.mkdir()
        with mock.patch.object(subprocess, "run") as command:
            with self.assertRaisesRegex(ValueError, "unowned"):
                dev.prepare_workspace({"workspace_dir": str(workspace)}, run / "request.json")
            command.assert_not_called()

    def test_ssh_uses_argument_array_and_quotes_remote_arguments(self):
        with mock.patch.object(subprocess, "run") as run:
            dev.ssh("e@worker", ["python3", "path with spaces", "x; echo unsafe"])
        argv = run.call_args.args[0]
        self.assertEqual("e@worker", argv[-2])
        self.assertIn("'x; echo unsafe'", argv[-1])
        self.assertNotIn("shell", run.call_args.kwargs)


if __name__ == "__main__":
    unittest.main()
