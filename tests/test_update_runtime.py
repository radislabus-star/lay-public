"""Loaded-file verification without contacting the user's D-Bus or IBus."""
from contextlib import redirect_stderr, redirect_stdout
import hashlib
from io import StringIO
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import lay_update_runtime as runtime
sys.path.pop(0)


class RuntimeTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.bin = self.root / "lib/lay/bin"
        self.bin.mkdir(parents=True)
        (self.root / "bin").mkdir()
        for change in (patch.object(runtime, "BIN", self.bin),
                       patch.object(runtime, "LOCAL", self.root),
                       patch.dict(os.environ, HOME=temp.name, WAYLAND_DISPLAY="isolated",
                                  DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent")):
            change.start()
            self.addCleanup(change.stop)

    def binaries(self):
        manifest = self.bin / ".release-sha256"
        for name in sorted(runtime.NAMES):
            binary = self.bin / name
            binary.write_text(f"#!/bin/sh\necho {name} 1.0.165\n")
            binary.chmod(0o755)
            (self.root / "bin" / name).symlink_to(binary)
            with manifest.open("a") as out:
                out.write(hashlib.sha256(binary.read_bytes()).hexdigest() + "  " + name + "\n")
        return manifest

    def xrdp_fixture(self):
        self.binaries()
        self.cg, self.proc = self.root / "cg", self.root / "proc"
        uid = os.getuid()
        self.manager = self.cg / f"user.slice/user-{uid}.slice/user@{uid}.service"
        readlink = os.readlink

        def proc_link(path, **kwargs):
            # A real unlinked fd supplies the inode and the kernel's deleted
            # path. Model only the absent process's /proc/PID/exe indirection.
            target = readlink(path, **kwargs)
            if Path(path).parent.parent == self.proc and str(target).startswith("/proc/self/fd/"):
                return readlink(target)
            return target

        for change in (patch.object(runtime, "CGROUP", self.cg, create=True),
                       patch.object(runtime, "PROC", self.proc),
                       patch.object(os, "readlink", side_effect=proc_link)):
            change.start()
            self.addCleanup(change.stop)

    def xrdp_service(self, pid, session, role, *, old=True, service=None, location=None):
        group = self.manager / "app.slice" / (service or f"lay-xrdp-{session}-{role}.service")
        group.mkdir(parents=True)
        (group / "cgroup.procs").write_text(f"{pid}\n")
        process = self.proc / str(pid)
        process.mkdir(parents=True)
        (process / "cgroup").write_text(f"0::/{group.relative_to(self.cg)}\n")
        binary = (location or self.bin) / ("lay-daemon" if role == "daemon" else runtime.ENGINE)
        binary.parent.mkdir(parents=True, exist_ok=True)
        if old:
            saved = binary.read_bytes() if binary.exists() else b"current"
            binary.write_bytes(b"old")
            previous = binary.open("rb")
            self.addCleanup(previous.close)
            binary.unlink()
            binary.write_bytes(saved)
            binary.chmod(0o755)
            (process / "exe").symlink_to(f"/proc/self/fd/{previous.fileno()}")
        else:
            (process / "exe").symlink_to(binary)
        return process, group

    def discovery_report(self, mode="--check"):
        out, err = StringIO(), StringIO()
        with patch.dict(os.environ, LAY_UPDATE_DISCOVERY_MODE=mode), \
                redirect_stdout(out), redirect_stderr(err):
            runtime.main("identify")
        self.assertEqual(out.getvalue(), "lay 1.0.165\n")
        return err.getvalue()

    def test_discovery_separates_replaced_xrdp_files_from_available_release(self):
        self.xrdp_fixture()
        for i, session in enumerate(("c1", "21255", "third")):
            for j, role in enumerate(("daemon", "ime")):
                self.xrdp_service(30 + 2 * i + j, session, role, old=i < 2)
        self.xrdp_service(36, "", "daemon", service="lay-daemon.service")
        for mode in ("--check", "--interactive"):
            report = self.discovery_report(mode)
            self.assertIn("XRDP", report)
            self.assertIn("сеансов — 2, демонов — 2, IME — 2", report)
            self.assertEqual(report.count("Служба lay-daemon.service ещё использует заменённый файл Lay"), 1)
            self.assertIn("Продолжите обновление в её графическом сеансе", report)
            self.assertIn("lay-update --interactive, если обновление ещё не запущено", report)
            for private in ("c1", "21255", "third", str(self.root), "1.0.165"):
                self.assertNotIn(private, report)
        for mode in ("", "--automatic", "--resume"):
            self.assertEqual(self.discovery_report(mode), "")
        (self.proc / "30/exe").unlink()
        (self.proc / "33/exe").unlink()
        self.assertIn("сеансов — 2, демонов — 1, IME — 1", self.discovery_report())
        (self.bin / ".next-release-sha256").touch()
        self.assertEqual(self.discovery_report(), "")

    def test_discovery_requires_the_exact_ordinary_unit_and_detached_executable(self):
        self.xrdp_fixture()
        self.xrdp_service(60, "", "daemon", service="lay-daemon-extra.service")
        process, group = self.xrdp_service(61, "", "daemon", service="lay-daemon.service")
        self.assertIn("Служба lay-daemon.service", self.discovery_report())
        with patch.object(runtime.os, "getuid", return_value=os.getuid() + 1):
            self.assertEqual(self.discovery_report(), "")
        membership = process / "cgroup"
        original = membership.read_text()
        observe = runtime.replaced_unit_file

        def move_after_sample(*args):
            sample = observe(*args)
            membership.write_text("0::/another/app.slice/lay-daemon.service\n")
            return sample

        with patch.object(runtime, "replaced_unit_file", side_effect=move_after_sample):
            self.assertEqual(self.discovery_report(), "")
        membership.write_text(original)
        outside = group.rename(self.manager / group.name)
        self.assertEqual(self.discovery_report(), "")
        outside.rename(group)
        (process / "exe").unlink()
        (process / "exe").symlink_to(self.bin / "lay-daemon")
        self.assertEqual(self.discovery_report(), "")

    def test_discovery_ignores_foreign_unavailable_and_current_xrdp_files(self):
        self.xrdp_fixture()
        self.xrdp_service(50, "c1", "ime", old=False)
        self.xrdp_service(51, "c2", "ime", service="other-lay-xrdp-c2-ime.service")
        self.xrdp_service(52, "c3", "daemon", service="lay-xrdp-c3-daemon-extra.service")
        self.xrdp_service(53, "c4", "ime", location=self.root / "unrelated")
        process, _ = self.xrdp_service(54, "c5", "daemon")
        (process / "cgroup").write_text("0::/other/lay-xrdp-c5-daemon.service\n")
        process, _ = self.xrdp_service(55, "c6", "ime")
        (process / "exe").unlink()
        process, group = self.xrdp_service(56, "c7", "ime")
        (group / "cgroup.procs").write_text("9876\n")
        self.assertEqual(self.discovery_report(), "")
        self.xrdp_service(57, "c8", "ime")
        self.assertIn("IME — 1", self.discovery_report())
        with patch.object(Path, "iterdir", side_effect=PermissionError()):
            self.assertEqual(self.discovery_report(), "")

    def test_discovery_keeps_live_member_after_another_pid_exits(self):
        self.xrdp_fixture()
        _, group = self.xrdp_service(82, "c1", "ime")
        (group / "cgroup.procs").write_text("81\n82\n")
        self.assertIn("сеансов — 1, демонов — 0, IME — 1", self.discovery_report())

    def test_discovery_rejects_an_in_place_manifest_change(self):
        self.xrdp_fixture()
        self.xrdp_service(63, "", "daemon", service="lay-daemon.service")
        self.assertIn("Служба lay-daemon.service", self.discovery_report())
        manifest = self.bin / ".release-sha256"
        before = manifest.stat()
        content = manifest.read_bytes()
        observe = runtime.replaced_unit_file

        def rewrite(*args):
            sample = observe(*args)
            if sample and manifest.read_bytes() == content:
                manifest.write_bytes((b"1" if content.startswith(b"0") else b"0") + content[1:])
                os.utime(manifest, ns=(before.st_atime_ns, before.st_mtime_ns))
            return sample

        with patch.object(runtime, "replaced_unit_file", side_effect=rewrite):
            self.assertEqual(self.discovery_report(), "")
        self.assertNotEqual(manifest.read_bytes(), content)
        self.assertTrue(os.path.samestat(before, manifest.stat()))

    def test_discovery_discards_reused_pid_and_racing_file_or_manifest(self):
        self.xrdp_fixture()
        process, _ = self.xrdp_service(61, "c1", "daemon")
        observe = runtime.replaced_unit_file
        for path in (process, self.bin / "lay-daemon", self.bin / ".release-sha256"):
            with self.subTest(path=path.name):
                self.assertIn("демонов — 1", self.discovery_report())
                saved = path.with_name(path.name + ".saved")

                def replace_once(*args):
                    sample = observe(*args)
                    if sample and not saved.exists():
                        path.rename(saved)
                        if path == process:
                            # Keep the original /proc/self/fd indirection intact.
                            # Only the PID directory gets a new identity.
                            path.mkdir()
                            for child in saved.iterdir():
                                child.rename(path / child.name)
                        else:
                            shutil.copy2(saved, path)
                    return sample

                with patch.object(runtime, "replaced_unit_file", side_effect=replace_once):
                    self.assertEqual(self.discovery_report(), "")
                self.assertTrue(saved.exists())
                self.assertIn("демонов — 1", self.discovery_report())

    def test_xrdp_completion_observes_only_after_successful_pair_check(self):
        self.xrdp_fixture()
        self.assertEqual(self.discovery_report(), "")

        def replace_file():
            self.xrdp_service(65, "", "daemon", service="lay-daemon.service")

        report = StringIO()
        with patch.object(runtime, "verify_files"), patch.object(runtime, "verify_assets"), \
                patch.object(runtime, "verify_xrdp", side_effect=replace_file) as check, \
                patch.dict(os.environ, LAY_UPDATE_XRDP_COMPLETION="1"), redirect_stderr(report):
            runtime.main("xrdp-check", "1.0.165")
            check.assert_called_once_with()
            warning = report.getvalue()
            self.assertIn("Служба lay-daemon.service", warning)
            check.side_effect = RuntimeError("unconfirmed pair")
            with self.assertRaisesRegex(RuntimeError, "unconfirmed pair"):
                runtime.main("xrdp-check", "1.0.165")
            self.assertEqual(report.getvalue(), warning)

    def test_report_marker_keeps_daemon_and_xrdp_identities_independent(self):
        self.xrdp_fixture()
        _, group = self.xrdp_service(67, "", "daemon", service="lay-daemon.service")
        member, _ = self.xrdp_service(72, "other", "daemon")
        (member / "cgroup").write_text((self.proc / "67/cgroup").read_text())
        (group / "cgroup.procs").write_text("67\n72\n")
        _, xrdp_group = self.xrdp_service(68, "c1", "daemon")
        self.xrdp_service(69, "c1", "ime")
        out, first = StringIO(), StringIO()
        with patch.dict(os.environ, LAY_UPDATE_DISCOVERY_MODE="--interactive", LAY_UPDATE_DISCOVERY_FD="3"), \
                patch.object(os, "write") as send, redirect_stdout(out), redirect_stderr(first):
            runtime.main("identify")
        self.assertEqual(out.getvalue(), "lay 1.0.165\n")
        self.assertIn("Служба lay-daemon.service", first.getvalue())
        self.assertIn("сеансов — 1, демонов — 1, IME — 1", first.getvalue())
        send.assert_called_once()
        descriptor, marker = send.call_args.args
        self.assertEqual(descriptor, 3)
        self.assertRegex(marker, rb"\ALAY_UPDATE_REPORTED_FILES=[0-9a-f]{64}:[0-9a-f]{64}\n\Z")
        reported = marker.decode("ascii").strip().split("=", 1)[1]

        binary = self.bin / "lay-daemon"
        replacement = binary.with_name("new-daemon")
        shutil.copy2(binary, replacement)
        replacement.replace(binary)
        (group / "cgroup.procs").write_text("72\n67\n")
        groups = list(group.parent.iterdir())
        after = StringIO()
        with patch.object(Path, "iterdir", return_value=reversed(groups)), redirect_stderr(after):
            self.assertIsNone(runtime.report_replaced_files(reported_files=reported))
        self.assertEqual(after.getvalue(), "")

        shutil.rmtree(group)
        self.xrdp_service(70, "", "daemon", service="lay-daemon.service")
        with redirect_stderr(after):
            changed_daemon = runtime.report_replaced_files(reported_files=reported)
        self.assertRegex(changed_daemon, r"\A[0-9a-f]{64}:-\Z")
        self.assertIn("Служба lay-daemon.service", after.getvalue())
        self.assertNotIn("В XRDP", after.getvalue())

        member, _ = self.xrdp_service(71, "unused", "daemon")
        (member / "cgroup").write_text((self.proc / "68/cgroup").read_text())
        (xrdp_group / "cgroup.procs").write_text("68\n71\n")
        prior_xrdp = reported.split(":")[1]
        earlier = f"{changed_daemon.split(':')[0]}:{prior_xrdp}"
        xrdp = StringIO()
        with redirect_stderr(xrdp):
            changed_xrdp = runtime.report_replaced_files(reported_files=earlier)
        self.assertRegex(changed_xrdp, r"\A-:[0-9a-f]{64}\Z")
        self.assertIn("сеансов — 1, демонов — 1, IME — 1", xrdp.getvalue())
        self.assertNotIn("Служба lay-daemon.service", xrdp.getvalue())
        self.assertNotEqual(changed_xrdp.split(":")[1], prior_xrdp)

        with patch.object(runtime, "discovery_warning", side_effect=[True, False]):
            partial = runtime.report_replaced_files()
        self.assertEqual(partial, changed_daemon)
        with redirect_stderr(StringIO()):
            self.assertEqual(runtime.report_replaced_files(reported_files=partial), changed_xrdp)

    def test_identify_preserves_version_with_unavailable_warning_sink(self):
        self.xrdp_fixture()
        self.xrdp_service(69, "", "daemon", service="lay-daemon.service")
        self.xrdp_service(70, "c1", "ime")
        (self.bin / "lay").unlink()
        reader, writer = os.pipe()
        os.close(reader)
        with os.fdopen(writer, "w", encoding="utf-8") as broken:
            for sink in (None, broken):
                with self.subTest(sink=sink):
                    out = StringIO()
                    with patch.dict(os.environ, LAY_UPDATE_DISCOVERY_MODE="--check"), \
                            redirect_stdout(out), redirect_stderr(sink):
                        runtime.main("identify")
                    self.assertEqual(out.getvalue(), "lay 1.0.165\n")

    def test_complete_installation_and_same_version_tampering(self):
        self.binaries()
        self.assertEqual("1.0.165", runtime.identify())
        runtime.verify_files("1.0.165")
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.164")
        (self.bin / runtime.ENGINE).write_text("#!/bin/sh\necho lay-ibus-engine 1.0.165\n#wrong\n")
        with self.assertRaisesRegex(RuntimeError, runtime.ENGINE):
            runtime.verify_files("1.0.165")

    def test_identify_uses_independent_manifests_without_confirming_a_partial_install(self):
        final = self.binaries()
        pending = self.bin / ".next-release-sha256"
        valid = final.read_bytes()
        for bad, good in ((pending, final), (final, pending)):
            with self.subTest(damaged=bad.name):
                bad.write_bytes(b"\xff")
                good.write_bytes(valid)
                self.assertEqual(runtime.identify(), "1.0.165")
                with self.assertRaises(RuntimeError):
                    runtime.verify_files("1.0.165")
                self.assertEqual(bad.read_bytes(), b"\xff")
                self.assertEqual(good.read_bytes(), valid)
        (self.bin / "lay").unlink()
        with redirect_stderr(StringIO()):
            self.assertEqual(runtime.identify(), "1.0.165")
        (self.bin / runtime.ENGINE).unlink()
        with self.assertRaises(RuntimeError):
            runtime.identify()

    def test_unreadable_inventory_never_authenticates_an_executable(self):
        manifest = self.binaries()
        manifest.write_bytes(manifest.read_bytes() + b"\xff\n")
        with patch.object(runtime, "output") as execute, self.assertRaises(RuntimeError):
            runtime.identify()
        execute.assert_not_called()

    def test_bad_cli_requires_two_matching_witnesses_before_repair(self):
        self.binaries()
        marker = self.root / "must-not-run"
        cli = self.bin / "lay"
        cli.write_text(f"#!/bin/sh\ntouch '{marker}'\necho lay 5.0.0\n")
        self.assertEqual("1.0.165", runtime.identify())
        self.assertFalse(marker.exists())
        cli.unlink()
        self.assertEqual("1.0.165", runtime.identify())
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.165")
        with patch.object(runtime, "output", side_effect=["lay-daemon 1.0.165", "lay-ibus-engine 1.0.166"]), \
                self.assertRaisesRegex(RuntimeError, "невозможно"):
            runtime.identify()
        (self.bin / runtime.ENGINE).unlink()
        with self.assertRaises(RuntimeError):
            runtime.identify()

    def test_missing_duplicate_and_unexpected_files(self):
        manifest = self.binaries()
        lines = manifest.read_text().splitlines(True)
        for subset in (lines[1:], lines + lines[:1], lines + ["a" * 64 + "  ../outside\n"]):
            manifest.write_text("".join(subset))
            with self.assertRaises(RuntimeError):
                runtime.verify_files("1.0.165")

    def test_launcher_must_select_exact_binary(self):
        self.binaries()
        link = self.root / "bin" / runtime.ENGINE
        link.unlink()
        link.symlink_to(self.bin / "lay")
        with self.assertRaisesRegex(RuntimeError, runtime.ENGINE):
            runtime.verify_files("1.0.165")

    def test_deleted_executable_same_name_and_foreign_session(self):
        binary = self.bin / runtime.ENGINE
        shutil.copy2(sys.executable, binary)
        with subprocess.Popen([binary, "-c", "import time;print('ready',flush=True);time.sleep(15)"],
                              stdout=subprocess.PIPE) as child:
            try:
                self.assertEqual(b"ready\n", child.stdout.readline())
                self.assertTrue(runtime.loaded(child.pid, runtime.ENGINE))
                binary.unlink()
                shutil.copy2(sys.executable, binary)
                self.assertFalse(runtime.loaded(child.pid, runtime.ENGINE))
                for env in ({"WAYLAND_DISPLAY": "other"}, {"LAY_CONFIG_PATH": "/elsewhere"}):
                    with patch.dict(os.environ, env), self.assertRaises(RuntimeError):
                        runtime.retire(child.pid, runtime.ENGINE, lambda: True)
                with self.assertRaises(RuntimeError):
                    runtime.retire(child.pid, runtime.ENGINE, lambda: False)
                self.assertIsNone(child.poll())
                runtime.retire(child.pid, runtime.ENGINE, lambda: True)
                self.assertEqual(-signal.SIGTERM, child.wait(timeout=2))
            finally:
                if child.poll() is None:
                    child.terminate()

    def test_stubborn_reader_escalates_only_after_pin_and_recheck(self):
        binary = self.bin / runtime.SERVER
        shutil.copy2(sys.executable, binary)
        with subprocess.Popen([binary, "-c", "import signal,time; signal.signal(signal.SIGTERM,"
                              "signal.SIG_IGN);print('ready',flush=True);time.sleep(15)"],
                              stdout=subprocess.PIPE) as child:
            try:
                self.assertEqual(b"ready\n", child.stdout.readline())
                binary.unlink()
                shutil.copy2(sys.executable, binary)
                checks = []
                runtime.retire(child.pid, runtime.SERVER, lambda: not checks.append(True))
                self.assertEqual([True, True], checks)
                self.assertEqual(-signal.SIGKILL, child.wait(timeout=2))
            finally:
                if child.poll() is None:
                    child.kill()

    def test_clean_or_stopped_services_are_never_started(self):
        with patch.object(runtime, "snapshot", return_value=({"lay-daemon": (8, True)}, "xkb:us::eng")), \
                patch.object(runtime, "refresh_unit") as change, patch.object(runtime, "switch") as select:
            runtime.verify_runtime(True)
            change.assert_not_called()
            select.assert_not_called()

    def test_check_does_not_change_runtime_and_owned_input_defers_repairs(self):
        state = ({runtime.ENGINE: (8, False), runtime.SERVER: (9, False)}, "lay-ime-ru")
        with patch.object(runtime, "snapshot", return_value=state), \
                patch.object(runtime, "engine_pid", side_effect=RuntimeError("busy")) as owner, \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "switch") as select:
            with self.assertRaisesRegex(RuntimeError, "старые"):
                runtime.verify_runtime(False)
            owner.assert_not_called()
            with self.assertRaisesRegex(RuntimeError, "busy"):
                runtime.verify_runtime(True)
            retire.assert_not_called()
            select.assert_not_called()

    def test_same_language_handoff_restores_ibus_even_when_retire_fails(self):
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-ru", "xkb:ru::rus", "xkb:ru::rus"]), \
                patch.object(runtime, "switch", side_effect=["xkb:ru::rus", "lay-ime-ru"]) as change, \
                patch.object(runtime, "retire", side_effect=RuntimeError("fail")):
            with self.assertRaisesRegex(RuntimeError, "fail"):
                runtime.refresh_engine(8, "lay-ime-ru")
            self.assertEqual(change.call_args_list, [call("lay-ime-ru", fallback=True), call("lay-ime-ru")])

    def test_controller_maps_both_languages_and_reads_back_without_real_ibus(self):
        stub = self.root / "ibus"
        stub.write_text('#!/bin/sh\nif [ -n "$2" ]; then echo "$2" > "$HOME/engine"; fi\n'
                        'cat "$HOME/engine"\n')
        stub.chmod(0o755)
        with patch.dict(os.environ, PATH=f"{self.root}:/usr/bin"):
            for name, xkb in [("lay-ime-us", "xkb:us::eng"), ("lay-ime-ru", "xkb:ru::rus")]:
                self.assertEqual(xkb, runtime.switch(name, fallback=True))
                self.assertEqual(name, runtime.switch(name))

    def test_ime_requires_new_owner_and_same_layout(self):
        with patch.object(runtime, "engine_pid", side_effect=[8, 8, 8, 12]) as owner, \
                patch.object(runtime, "engine", side_effect=["lay-ime-us", "xkb:us::eng",
                                                             "xkb:us::eng", "xkb:us::eng", "lay-ime-us"]), \
                patch.object(runtime, "switch", side_effect=["xkb:us::eng", "lay-ime-us"]), \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "loaded", return_value=True) as verify:
            retire.side_effect = lambda pid, name, same_owner: self.assertTrue(same_owner())
            runtime.refresh_engine(8, "lay-ime-us")
            self.assertEqual(retire.call_args.args[:2], (8, runtime.ENGINE))
            self.assertEqual(owner.call_args_list, [call(idle=True), call(), call(), call()])
            verify.assert_called_once_with(12, runtime.ENGINE)

    def test_external_layout_change_is_not_overwritten(self):
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-us", "other", "other"]), \
                patch.object(runtime, "switch", return_value="xkb:us::eng") as change, \
                patch.object(runtime, "retire") as retire, self.assertRaises(RuntimeError):
            try:
                runtime.refresh_engine(8, "lay-ime-us")
            finally:
                change.assert_called_once_with("lay-ime-us", fallback=True)
                retire.assert_not_called()

    def test_dedicated_check_requires_both_files_and_the_ibus_owner(self):
        with patch.dict(sys.modules, {}), patch.object(sys, "path", [str(Path(runtime.__file__).parent), *sys.path]):
            from compat import lay_xrdp_refresh as xrdp
            with patch.object(xrdp, "session_units", return_value={"d": "lay-daemon", "i": runtime.ENGINE}), \
                    patch.object(xrdp, "inspect_unit") as inspect, patch.object(xrdp, "ime_ready") as ready:
                for states in ([(8, True), (9, False)], [None], [(8, True), (9, True)]):
                    inspect.side_effect = states
                    ready.return_value = False
                    with self.assertRaises(RuntimeError):
                        runtime.verify_xrdp()
                inspect.side_effect = [(8, True), (9, True)]
                ready.return_value = True
                runtime.verify_xrdp()

    def test_daemon_restart_exit_zero_needs_process_evidence(self):
        with patch.object(runtime, "output", return_value="") as manager, \
                patch.object(runtime, "unit_pid", return_value=80), patch.object(runtime, "loaded", return_value=False):
            with self.assertRaisesRegex(RuntimeError, "прежний"):
                runtime.refresh_unit("lay-daemon", 80)
            self.assertEqual([cmd.args[2] for cmd in manager.call_args_list], ["try-restart", "restart"])

    def test_manager_can_report_a_pid_before_exec_finishes(self):
        with patch.object(runtime, "output", return_value="") as manager, \
                patch.object(runtime, "unit_pid", side_effect=[80, 81, 81]), \
                patch.object(runtime, "loaded", side_effect=[False, PermissionError(), True]):
            runtime.refresh_unit("lay-daemon", 80)
            manager.assert_called_once_with("systemctl", "--user", "try-restart", "lay-daemon.service")

    def test_stale_workers_repaired_independently_of_current_daemon(self):
        current = {"lay-daemon": (5, True)}
        stale = {**current, runtime.SERVER: (7, False), "lay-nanda-wave-train": (8, False)}
        after = {**current, "lay-nanda-wave-train": (9, True)}
        with patch.object(runtime, "snapshot", side_effect=[(stale, None), (after, None)]), \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "refresh_unit") as services:
            runtime.verify_runtime(True)
            self.assertEqual(retire.call_args.args[:2], (7, runtime.SERVER))
            services.assert_called_once_with("lay-nanda-wave-train", 8)

    def test_missing_daemon_after_refresh_is_not_success(self):
        with patch.object(runtime, "snapshot", side_effect=[({"lay-daemon": (5, False)}, None), ({}, None)]), \
                patch.object(runtime, "refresh_unit"):
            with self.assertRaisesRegex(RuntimeError, "подтверждена"):
                runtime.verify_runtime(True)

    def test_learner_fallback_rechecks_the_daemon_after_an_inconclusive_restart(self):
        learner = "lay-nanda-wave-train"
        for stopped in (True, False):
            attempts = []

            def unit_pid(unit):
                if unit == runtime.UNITS["lay-daemon"]:
                    return None if attempts and stopped else 17
                self.assertEqual(unit, runtime.UNITS[learner])
                return 31 if len(attempts) == 2 else 29

            def manager(*args):
                self.assertEqual(args[-1], runtime.UNITS[learner])
                attempts.append(args[-2])

            with self.subTest(stopped=stopped), patch.multiple(
                    runtime, unit_pid=unit_pid, output=manager, loaded=lambda pid, name: pid == 31):
                if stopped:
                    with self.assertRaisesRegex(RuntimeError, "L3"):
                        runtime.refresh_unit(learner, 29)
                    self.assertEqual(attempts, ["try-restart"])
                else:
                    runtime.refresh_unit(learner, 29)
                    self.assertEqual(attempts, ["try-restart", "restart"])

    def test_learner_must_not_reenable_stopped_daemon(self):
        with patch.object(runtime, "unit_pid", side_effect=[5, None]), patch.object(runtime, "loaded", return_value=False), \
                patch.object(runtime, "output") as manager, self.assertRaisesRegex(RuntimeError, "L3"):
            runtime.refresh_unit("lay-nanda-wave-train", 5)
        manager.assert_not_called()

    def test_same_endpoint_recovery_recognizes_previous_screen_zero_and_default_profile(self):
        base = dict(HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root), XDG_SESSION_ID="q7",
                    DISPLAY=":77", DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent")
        default = str(self.root / ".config/lay/config.json")
        previous, temporary = "lay-ime-ru", "xkb:ru::rus"
        for display, profile in ((":77.0", ""), (":77", default), (":77.0", default)):
            # An interrupted transfer from the previous release used this exact name.
            raw = "\0".join(("q7", "", display, base["DBUS_SESSION_BUS_ADDRESS"], profile))
            record = self.root / (".lay-ime-transfer-" + hashlib.sha256(os.fsencode(raw)).hexdigest())
            record.write_text(previous)
            with self.subTest(display=display, profile=profile), patch.dict(os.environ, base, clear=True), \
                    patch.object(runtime, "snapshot", return_value=({}, temporary)) as snapshot, \
                    patch.object(runtime, "output", return_value=temporary), \
                    patch.object(runtime, "engine", return_value=temporary), \
                    patch.object(runtime, "switch") as select:
                for other in ({"DISPLAY": ":78"}, {"DISPLAY": ":77.1"}, {"WAYLAND_DISPLAY": "other"},
                              {"XDG_SESSION_ID": "q8"}, {"LAY_CONFIG_PATH": "/private/profile"},
                              {"LAY_CONFIG_PATH": ""},
                              {"DBUS_SESSION_BUS_ADDRESS": "unix:path=/different"}):
                    with patch.dict(os.environ, other):
                        runtime.verify_runtime(True)
                self.assertTrue(record.exists())
                with self.assertRaisesRegex(RuntimeError, "не завершено"):
                    runtime.verify_runtime(False)
                select.assert_not_called()
                self.assertEqual(record.read_text(), previous)
                snapshot.side_effect = [({}, temporary), ({runtime.ENGINE: (29, True)}, previous)]
                runtime.verify_runtime(True)
                select.assert_called_once_with(previous)
                self.assertFalse(record.exists())

    def test_td609_missing_engine_observation_keeps_recovery_for_retry(self):
        env = dict(HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root), XDG_SESSION_ID="q7",
                   DISPLAY=":77.0", DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent",
                   LAY_CONFIG_PATH=str(self.root / ".config/lay/config.json"))
        raw = "\0".join(("q7", "", ":77", env["DBUS_SESSION_BUS_ADDRESS"], ""))
        marker = self.root / (".lay-ime-transfer-" + hashlib.sha256(os.fsencode(raw)).hexdigest())
        marker.write_text("lay-ime-ru")
        temporary = "xkb:ru::rus"
        with patch.dict(os.environ, env, clear=True), patch.object(runtime, "snapshot") as snapshot, \
                patch.object(runtime, "output") as output, patch.object(runtime, "switch") as select:
            for current, fallback in (("", temporary), (None, temporary), (" ", temporary),
                                      (temporary, ""), ("other", " ")):
                for repair in (False, True):
                    with self.subTest(current=current, fallback=fallback, repair=repair):
                        snapshot.return_value = ({}, current)
                        output.return_value = fallback
                        with self.assertRaisesRegex(RuntimeError, "определить IME"):
                            runtime.verify_runtime(repair)
                        self.assertEqual(marker.read_text(), "lay-ime-ru")
                        select.assert_not_called()
            output.return_value = temporary
            snapshot.side_effect = [({}, temporary), ({runtime.ENGINE: (29, True)}, "lay-ime-ru")]
            runtime.verify_runtime(True)
            select.assert_called_once_with("lay-ime-ru")
            self.assertFalse(marker.exists())
            snapshot.side_effect = None
            snapshot.return_value = ({}, None)
            runtime.verify_runtime(False)
            select.assert_called_once_with("lay-ime-ru")

    def test_default_profile_and_screen_alias_never_override_a_new_user_selection(self):
        env = dict(HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root), XDG_SESSION_ID="q7",
                   DISPLAY=":77.0", DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent",
                   LAY_CONFIG_PATH=str(self.root / ".config/lay/config.json"))
        raw = "\0".join(("q7", "", ":77", env["DBUS_SESSION_BUS_ADDRESS"], ""))
        marker = self.root / (".lay-ime-transfer-" + hashlib.sha256(os.fsencode(raw)).hexdigest())
        marker.write_text("lay-ime-ru")
        with patch.dict(os.environ, env, clear=True), patch.object(runtime, "snapshot", return_value=({}, "other")), \
                patch.object(runtime, "output", return_value="xkb:ru::rus"), patch.object(runtime, "switch") as select:
            runtime.verify_runtime(False)
            self.assertTrue(marker.exists())
            runtime.verify_runtime(True)
            self.assertFalse(marker.exists())
            select.assert_not_called()

    def test_conflicting_transfer_records_do_not_choose_a_language(self):
        env = dict(HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root), XDG_SESSION_ID="q7",
                   DISPLAY=":77", DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent")
        for display, layout in ((":77", "lay-ime-us"), (":77.0", "lay-ime-ru")):
            raw = "\0".join(("q7", "", display, env["DBUS_SESSION_BUS_ADDRESS"], ""))
            name = ".lay-ime-transfer-" + hashlib.sha256(os.fsencode(raw)).hexdigest()
            (self.root / name).write_text(layout)
        with patch.dict(os.environ, env, clear=True), patch.object(runtime, "snapshot", return_value=({}, "other")), \
                patch.object(runtime, "output", return_value="xkb:us::eng"), patch.object(runtime, "switch") as select:
            with self.assertRaises(RuntimeError):
                runtime.verify_runtime(True)
            select.assert_not_called()
            self.assertEqual(len(list(self.root.glob(".lay-ime-transfer-*"))), 2)

    def test_interrupted_handoff_is_not_a_disabled_engine(self):
        state = dict(pid=8, layout="lay-ime-ru")

        def switch(name, *, fallback=False):
            if fallback:
                state.update(pid=None, layout="xkb:ru::rus")
                return state["layout"]
            if not state.get("can_restore"):
                raise RuntimeError("interrupted restore")
            state.update(pid=109, layout=name)
            return name

        with patch.dict(os.environ, XDG_RUNTIME_DIR=str(self.root)), patch.multiple(
                runtime, unit_pid=lambda unit: None, loaded_files=lambda *a: {},
                engine_pid=lambda **kw: state["pid"], engine=lambda: state["layout"],
                server_pid=lambda: None, loaded=lambda pid, name: pid == 109, switch=switch):
            with self.assertRaisesRegex(RuntimeError, "interrupted restore"):
                runtime.verify_runtime(True)
            state["can_restore"] = True
            with self.assertRaises(RuntimeError):
                runtime.verify_runtime(False)
            with patch.dict(os.environ, LAY_CONFIG_PATH="different-profile"):
                runtime.verify_runtime(True)
                self.assertIsNone(state["pid"])
            with patch.dict(os.environ, WAYLAND_DISPLAY="another"):
                runtime.verify_runtime(True)
                self.assertIsNone(state["pid"])
            runtime.verify_runtime(True)
            self.assertEqual((state["layout"], state["pid"]), ("lay-ime-ru", 109))
            state.update(pid=None, layout="xkb:ru::rus")
            runtime.verify_runtime(True)
            self.assertIsNone(state["pid"])
            state.update(pid=8, layout="lay-ime-ru", can_restore=False)
            with self.assertRaisesRegex(RuntimeError, "interrupted restore"):
                runtime.verify_runtime(True)
            state["layout"] = "xkb:us::eng"
            runtime.verify_runtime(True)
            self.assertEqual(state["layout"], "xkb:us::eng")
            self.assertIsNone(state["pid"])

    def test_custom_lexical_server_socket_is_the_only_one_contacted(self):
        with socket.socket(socket.AF_UNIX) as server:
            path = str(self.root / "private.sock")
            server.bind(path)
            server.listen()
            with patch.dict(os.environ, LAY_L11_SOCKET=path, XDG_RUNTIME_DIR=str(self.root)):
                self.assertEqual(runtime.server_pid(), os.getpid())
        with patch.dict(os.environ, XDG_RUNTIME_DIR=str(self.root)):
            self.assertIsNone(runtime.server_pid())

    def test_returned_engine_after_retire_failure_does_not_override_a_later_stop(self):
        record = self.root / "handoff"
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-ru", "xkb:ru::rus",
                                                            "xkb:ru::rus", "lay-ime-ru"]), \
                patch.object(runtime, "switch", side_effect=["xkb:ru::rus", "lay-ime-ru"]), \
                patch.object(runtime, "retire", side_effect=RuntimeError("busy")):
            with self.assertRaisesRegex(RuntimeError, "busy"):
                runtime.refresh_engine(8, "lay-ime-ru", record)
        self.assertFalse(record.exists())

    def test_failed_switch_before_handoff_leaves_no_recovery_claim(self):
        record = self.root / "handoff"
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", return_value="lay-ime-us"), \
                patch.object(runtime, "switch", side_effect=RuntimeError("unchanged")), \
                self.assertRaisesRegex(RuntimeError, "unchanged"):
            runtime.refresh_engine(8, "lay-ime-us", record)
        self.assertFalse(record.exists())

    def test_missing_service_does_not_count_as_deliberately_stopped(self):
        for state in ("not-found", "error"):
            result = f"Id=lay-daemon.service\nLoadState={state}\nActiveState=inactive\nMainPID=0"
            with patch.object(runtime, "output", return_value=result), self.assertRaises(RuntimeError):
                runtime.unit_pid("lay-daemon.service")
        for state in ("loaded", "masked"):
            result = f"Id=lay-daemon.service\nLoadState={state}\nActiveState=inactive\nMainPID=0"
            with patch.object(runtime, "output", return_value=result):
                self.assertIsNone(runtime.unit_pid("lay-daemon.service"))

    def test_daemon_already_replaced_learner_before_its_turn(self):
        with patch.object(runtime, "unit_pid", return_value=91), \
                patch.object(runtime, "loaded", return_value=True) as verify, \
                patch.object(runtime, "output") as manager:
            runtime.refresh_unit("lay-nanda-wave-train", 80)
            verify.assert_called_once_with(91, "lay-nanda-wave-train")
            manager.assert_not_called()
            verify.return_value = False
            with self.assertRaises(RuntimeError):
                runtime.refresh_unit("lay-nanda-wave-train", 80)
            manager.assert_not_called()

    def test_interruption_after_binary_promotion_can_identify_but_never_confirm(self):
        current = self.binaries()
        previous = current.read_bytes()
        (self.bin / ".next-release-sha256").write_bytes(previous)
        current.write_text("0" * 64 + "  lay\n")
        self.assertEqual(runtime.identify(), "1.0.165")
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.165")
        (self.bin / "lay").write_text("#!/bin/sh\nexit 1\n")
        self.assertEqual(runtime.identify(), "1.0.165")
        (self.bin / runtime.ENGINE).unlink()
        with self.assertRaises(RuntimeError):
            runtime.identify()

    def installed_assets(self):
        self.binaries()
        lib = self.bin.parent
        models = self.root / "models"
        models.mkdir()
        env = patch.dict(os.environ, LAY_L2_MODEL_DIR=str(models), LAY_L2_PACKAGE_NAME="v13.bin",
                         LAY_EXACT_V13_SIDECAR_NAME="v13.dafsa", LAY_SKIP_EXACT_V13_SIDECAR="0")
        env.start()
        self.addCleanup(env.stop)
        for folder, manifest, names in (
                (models, self.bin / ".release-l2-sha256", ["v13.bin", "v13.dafsa"]),
                (lib, lib / ".release-helpers-sha256",
                 ["verify/lay_session.py", "verify/lay-runtime-control.sh",
                  "verify/compat/lay_xrdp_refresh.py", "verify/lay_update_runtime.py", "update.sh"])):
            with manifest.open("w") as out:
                for name in names:
                    file = folder / name
                    file.parent.mkdir(parents=True, exist_ok=True)
                    file.write_bytes(name.encode())
                    out.write(hashlib.sha256(file.read_bytes()).hexdigest() + "  " + name + "\n")
        (lib / "update.sh").chmod(0o755)
        (self.root / "bin/lay-update").symlink_to(lib / "update.sh")
        runtime.main("files", "1.0.165")
        return models

    def test_asset_receipt_requires_the_selected_model_and_index_by_name(self):
        models = self.installed_assets()
        manifest = self.bin / ".release-l2-sha256"
        original = manifest.read_text()
        for name in ("v13.bin", "v13.dafsa"):
            with self.subTest(component=name):
                alternate = models / ("old-" + name)
                (models / name).rename(alternate)
                manifest.write_text(original.replace("  " + name, "  " + alternate.name))
                try:
                    with self.assertRaisesRegex(RuntimeError, "L2"):
                        runtime.verify_assets()
                finally:
                    alternate.rename(models / name)
                    manifest.write_text(original)
        runtime.verify_assets()

    def test_asset_inventory_respects_installer_defaults_and_explicit_single_model(self):
        models = self.installed_assets()
        manifest = self.bin / ".release-l2-sha256"
        package = "LAY-L2-RU-FULL-v13.bin"
        sidecar = "LAY-L2-RU-FULL-v13.dafsa"
        original = manifest.read_text()
        with patch.dict(os.environ, LAY_L2_PACKAGE_NAME="", LAY_EXACT_V13_SIDECAR_NAME=""):
            with self.assertRaisesRegex(RuntimeError, "L2"):
                runtime.verify_assets()
            for old, new in (("v13.bin", package), ("v13.dafsa", sidecar)):
                (models / old).rename(models / new)
            manifest.write_text(original.replace("  v13.bin", "  " + package)
                                .replace("  v13.dafsa", "  " + sidecar))
            runtime.verify_assets()
            model, index = manifest.read_text().splitlines(keepends=True)
            with patch.dict(os.environ, LAY_SKIP_EXACT_V13_SIDECAR="1"):
                manifest.write_text(index)
                with self.assertRaisesRegex(RuntimeError, "L2"):
                    runtime.verify_assets()
                manifest.write_text(model)
                runtime.verify_assets()
            with patch.dict(os.environ, LAY_EXACT_V13_SIDECAR_NAME=package):
                with self.assertRaisesRegex(RuntimeError, "L2"):
                    runtime.verify_assets()

    def test_asset_names_follow_installer_rules_in_either_mode(self):
        models = self.installed_assets()
        manifest = self.bin / ".release-l2-sha256"
        receipt = manifest.read_text().replace("  v13.bin", "  update.sh")
        (models / "v13.bin").rename(models / "update.sh")
        with patch.dict(os.environ, LAY_L2_PACKAGE_NAME="update.sh"):
            manifest.write_text(receipt)
            runtime.verify_assets()
            with patch.dict(os.environ, LAY_SKIP_EXACT_V13_SIDECAR="1"):
                manifest.write_text(receipt.splitlines(keepends=True)[0])
                runtime.verify_assets()
                for invalid in ("update.sh", "../other", "dir/index"):
                    with self.subTest(sidecar=invalid), patch.dict(os.environ, LAY_EXACT_V13_SIDECAR_NAME=invalid):
                        with self.assertRaisesRegex(RuntimeError, "L2"):
                            runtime.verify_assets()

    def test_maintenance_helper_corruption_requires_repair(self):
        self.installed_assets()
        (self.bin.parent / "verify/lay-runtime-control.sh").unlink()
        with self.assertRaisesRegex(RuntimeError, "lay-runtime-control"):
            runtime.main("files", "1.0.165")

    def test_empty_model_directory_uses_the_installer_default(self):
        models = self.installed_assets()
        default = self.root / "share/lay/nanda_wave/l2"
        default.parent.mkdir(parents=True)
        models.rename(default)
        with patch.dict(os.environ, LAY_L2_MODEL_DIR=""):
            runtime.main("files", "1.0.165")

    def test_model_and_compiled_index_are_both_part_of_installation(self):
        models = self.installed_assets()
        for name in ("v13.bin", "v13.dafsa"):
            (models / name).write_bytes(b"corrupt")
            with self.assertRaisesRegex(RuntimeError, name):
                runtime.main("files", "1.0.165")
            (models / name).write_bytes(name.encode())
