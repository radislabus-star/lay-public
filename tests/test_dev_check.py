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
    def test_full_selection_can_force_fresh_execution_on_worker(self):
        for flags, ci, fresh in (([], "", False), (["--fresh"], "", True), ([], "true", True)):
            with mock.patch.object(dev, "git", return_value="head"), \
                    mock.patch.object(dev, "changed_paths", return_value=["src/lib.rs"]), \
                    mock.patch.object(dev, "run_remote", return_value=0) as remote, \
                    mock.patch.dict(dev.os.environ, {"LAY_FORCE_FRESH": "", "CI": ci, "GITHUB_ACTIONS": ""}):
                self.assertEqual(dev.main(["check", *flags]), 0)
                self.assertEqual(remote.call_args.args[1]["fresh"], fresh)

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / "src/bin/lay_ibus_engine").mkdir(parents=True)
        (self.root / "tests").mkdir()
        (self.root / "Cargo.toml").write_text('[package]\nname="lay"\n')
        (self.root / "tests/one.rs").write_text("#[test] fn one() {}")
        (self.root / "tests/dynamic.rs").write_text("// dynamic source contract")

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
        self.assertEqual(["bin:lay-ibus-engine", "test:dynamic", "test:one"], result["targets"])

    def test_ime_deletion_keeps_owner_and_contracts(self):
        self.assertEqual("focused", dev.plan(["src/bin/lay_ibus_engine/deleted.rs"], self.root)["mode"])

    def test_shared_manifest_unknown_and_mixed_paths_broaden(self):
        for paths in (["src/lib.rs"], ["Cargo.toml"], ["tests/deleted.rs"],
                      ["some-new-tool"], ["src/bin/lay_ibus_engine.rs", "src/shared.rs"]):
            with self.subTest(paths=paths):
                self.assertEqual("all", dev.plan(paths, self.root)["mode"])

    def test_cross_binary_source_import_broadens(self):
        (self.root / "src/bin/other.rs").write_text('#[path="lay_ibus_engine/state.rs"] mod state;')
        self.assertEqual("all", dev.plan(["src/bin/lay_ibus_engine/state.rs"], self.root)["mode"])

    def test_dynamic_source_include_broadens(self):
        (self.root / "src/lib.rs").write_text('include!(concat!(env!("OUT_DIR"), "/code.rs"));')
        self.assertEqual("all", dev.plan(["src/bin/lay_ibus_engine/state.rs"], self.root)["mode"])

    def test_no_changes_is_not_a_test_pass(self):
        self.assertEqual("none", dev.plan([], self.root)["mode"])

    def test_git_change_detection_preserves_both_sides_and_nul_names(self):
        with mock.patch.object(dev, "git", side_effect=["old.rs\0new.rs\0with\nnewline.rs\0", "added.rs\0"] ) as call:
            self.assertEqual(["added.rs", "new.rs", "old.rs", "with\nnewline.rs"], dev.changed_paths(self.root))
        self.assertIn("--no-renames", call.call_args_list[0].args)
        self.assertNotIn("--diff-filter=ACMRTUXB", call.call_args_list[0].args)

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
