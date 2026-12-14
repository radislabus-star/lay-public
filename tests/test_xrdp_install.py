"""XRDP lifecycle regressions. All processes, login data and files are private fixtures."""

from contextlib import ExitStack, nullcontext
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import call, patch

ROOT = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(ROOT / "scripts/compat"), *sys.path]):
    import lay_xrdp_install as install
    import lay_xrdp_refresh as refresh


class XrdpInstallTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.enter = stack.enter_context
        self.home = Path(self.enter(tempfile.TemporaryDirectory()))
        self.profile = str(self.home / ".config/lay/xrdp.json")
        self.env = dict(HOME=str(self.home), DISPLAY=":17.0", XDG_SESSION_ID="c9",
                        XDG_SESSION_TYPE="x11", XDG_CURRENT_DESKTOP="KDE",
                        DBUS_SESSION_BUS_ADDRESS="unix:path=/tmp/private-test-bus",
                        LAY_CONFIG_PATH=self.profile, XRDP_SESSION="5012")
        self.enter(patch.dict(os.environ, self.env, clear=True))
        self.units = refresh.session_units()
        self.daemon, self.ime = self.units
        self.proc = self.home / "proc"
        self.proc.mkdir()
        self.enter(patch.object(install, "PROC", self.proc))
        self.bin = self.home / ".local/lib/lay/bin"
        self.bin.mkdir(parents=True)
        self.old = self.bin / install.DAEMON
        self.old.write_text("old")
        self.new = self.home / "candidate"
        self.new.write_text("new")
        self.settings = Path(self.profile)
        self.settings.parent.mkdir(parents=True)
        self.settings.write_text("private settings")
        self.before = {install.DAEMON: (71, self.daemon), install.ENGINE: (72, None)}

    def mock(self, name, **kwargs):
        return self.enter(patch.object(install, name, **kwargs))

    def action(self, name):
        return lambda *args: self.events.append((name, args[0], self.old.read_text()))

    def lifecycle(self):
        self.events = []
        self.mock("verify_session", return_value=(12, 21))
        self.mock("snapshot", return_value=self.before)
        self.mock("replay_repeat", side_effect=nullcontext)
        self.mock("stop", side_effect=self.action("stop"))
        self.mock("start", side_effect=self.action("start"))
        self.mock("stop_replacement", side_effect=self.action("undo"))
        self.mock("output", side_effect=["lay-ime-ru", "lay-ime-ru", "xkb:ru::rus"])
        self.mock("select_engine", side_effect=self.action("select"))
        self.mock("confirm")

    def test_partial_pair_and_orphan_are_retired_before_installing_and_verified_twice(self):
        self.lifecycle()
        install.activate(self.units, [(self.new, self.old)])
        self.assertEqual(self.events, [
            ("select", "xkb:ru::rus", "old"), ("stop", install.DAEMON, "old"),
            ("stop", install.ENGINE, "old"), ("start", self.ime, "new"),
            ("start", self.daemon, "new"), ("select", "lay-ime-ru", "new")])
        self.assertEqual(install.confirm.call_args_list, [call(self.units), call(self.units)])
        self.assertEqual(self.settings.read_text(), "private settings")

    def test_first_install_starts_both_without_stopping_a_global_service(self):
        self.lifecycle()
        install.snapshot.return_value = dict.fromkeys(self.before)
        install.output.side_effect = ["xkb:us::eng"] * 3
        install.activate(self.units, [(self.new, self.old)])
        self.assertEqual(self.events, [("start", self.ime, "new"), ("start", self.daemon, "new")])

    def test_missing_ime_unit_is_recovered_by_the_actual_refresh_entrypoint(self):
        self.lifecycle()
        self.before[install.ENGINE] = None
        install.output.side_effect = ["xkb:us::eng"] * 3
        with patch.object(refresh, "inspect_unit", side_effect=[(71, False), None]):
            self.assertTrue(refresh.run(install=False))
        self.assertEqual(self.events, [("stop", install.DAEMON, "old"),
                                      ("start", self.ime, "old"), ("start", self.daemon, "old")])

    def test_failed_activation_restores_files_links_language_and_previous_services(self):
        self.lifecycle()
        install.confirm.side_effect = RuntimeError("no IME owner")
        link, new_link = self.home / "link", self.home / "new-link"
        link.symlink_to("old-target")
        new_link.symlink_to("new-target")
        added = self.bin / "new-only"
        another = self.home / "another"
        another.write_text("new")
        with self.assertRaisesRegex(RuntimeError, "no IME"):
            install.activate(self.units, [(self.new, self.old), (new_link, link), (another, added)])
        self.assertEqual(self.old.read_text(), "old")
        self.assertEqual(link.readlink(), Path("old-target"))
        self.assertFalse(added.exists())
        self.assertEqual(self.events[-5:], [
            ("undo", self.daemon, "new"), ("undo", self.ime, "new"),
            ("start", self.ime, "old"), ("start", self.daemon, "old"),
            ("select", "lay-ime-ru", "old")])
        self.assertEqual(self.settings.read_text(), "private settings")

    def test_failed_stage_never_stops_the_old_runtime(self):
        self.mock("prepare", side_effect=subprocess.CalledProcessError(1, ["install"]))
        stop = self.mock("stop")
        with self.assertRaises(subprocess.CalledProcessError):
            install.replace_session(self.units, install=True)
        stop.assert_not_called()
        self.assertEqual(self.old.read_text(), "old")
        self.assertFalse(list(self.bin.parent.glob(".install-*")))

    def test_real_packager_stages_links_and_preserves_identical_installed_files(self):
        release = self.home / "release"
        release.mkdir()
        package = self.home / "package"
        package.write_bytes(b"abc")
        for name in install.output(install.SCRIPTS / "install-release-binaries.sh",
                                   "--list-source-binaries").splitlines():
            path = release / name
            path.write_text(f"#!/bin/sh\necho '{name} 1.0.163'\n")
            path.chmod(0o755)
        os.environ.update(LAY_RELEASE_SOURCE_DIR=str(release), LAY_L2_PACKAGE_SOURCE=str(package),
                          LAY_L2_OFFLINE="1", LAY_SKIP_EXACT_V13_SIDECAR="1",
                          LAY_L2_PACKAGE_NAME="test.bin", LAY_L2_PACKAGE_BYTES="3",
                          LAY_L2_PACKAGE_SHA256="ba7816bf8f01cfea414140de5dae2223"
                                               "b00361a396177a9cb410ff61f20015ad")
        stage = self.home / "stage"
        stage.mkdir()
        files = install.prepare(stage)
        self.assertEqual(self.old.read_text(), "old")
        with ExitStack() as rollback:
            install.install_files(files, rollback)
            self.assertEqual((self.home / ".local/bin/lay-daemon").readlink(), self.old)
            self.assertEqual(self.old.read_bytes(), (release / install.DAEMON).read_bytes())
            self.assertEqual(install.prepare(self.home / "another-stage"), [])
        self.assertEqual(self.old.read_text(), "old")
        self.assertFalse((self.home / ".local/bin/lay-daemon").is_symlink())
        (release / install.ENGINE).write_text("#!/bin/sh\necho 'lay-ibus-engine 1.0.150'\n")
        with self.assertRaisesRegex(RuntimeError, "версия"):
            install.prepare(self.home / "mixed-stage")

    def test_unrelated_window_is_not_the_installers_foreground_terminal(self):
        self.mock("output", side_effect=["window id # 0x200000", "pid = 175"])
        self.mock("parent", return_value=1)
        with patch.object(os, "isatty", return_value=True), patch.object(os, "tcgetpgrp",
                                                                        return_value=os.getpgrp()):
            self.assertFalse(install.installer_focused())

    def test_session_change_is_detected_before_any_stop(self):
        self.lifecycle()
        install.verify_session.side_effect = [(12, 21), (12, 27)]
        with self.assertRaisesRegex(RuntimeError, "изменился"):
            install.activate(self.units, [(self.new, self.old)])
        self.assertEqual(self.events, [])
        self.assertEqual(self.old.read_text(), "old")

    def test_foreign_login_is_rejected_before_switching_or_stopping(self):
        data = dict(Id="c9", User=str(os.getuid()), Remote="yes", Type="x11",
                    Service="xrdp-sesman", Active="yes", Display=":17")
        for key, value in (("Display", ":18"), ("Remote", "no"), ("Type", "wayland"),
                           ("Service", "gdm"), ("Active", "no"), ("Id", "c8"), ("User", "-1")):
            with self.subTest(key=key), patch.object(install, "output", return_value="\n".join(
                    f"{k}={v}" for k, v in {**data, key: value}.items())):
                with self.assertRaises(RuntimeError):
                    install.verify_session()

    def process(self, pid, name, env):
        proc = self.proc / str(pid)
        proc.mkdir()
        (proc / "exe").symlink_to(str(self.bin / name) + " (deleted)")
        (proc / "environ").write_bytes(b"".join(f"{k}={v}\0".encode() for k, v in env.items()))
        (proc / "cmdline").write_bytes(name.encode() + (b"\0--ibus\0--managed" if name == install.ENGINE else b""))
        (proc / "stat").write_text(f"{pid} (a process) S 21 99")

    def test_unmanaged_ime_requires_same_bus_owner_and_closing_ssh_parent(self):
        old = {**self.env, "XDG_SESSION_ID": "34"}
        del old["LAY_CONFIG_PATH"]
        self.process(72, install.ENGINE, old)
        self.process(73, install.ENGINE, {**old, "DISPLAY": ":0"})
        self.mock("inspect_unit", return_value=None)
        self.mock("login", return_value=dict(Service="sshd", Type="tty", State="closing"))
        owner = self.mock("ime_ready", return_value=True)
        self.mock("installer_focused", return_value=False)
        self.assertEqual(install.snapshot(self.units, 21)[install.ENGINE], (72, None))
        owner.assert_called_once_with(72, idle=True, updater_focused=False)
        with self.assertRaises(RuntimeError):
            install.snapshot(self.units, 99)
        install.login.return_value["State"] = "active"
        with self.assertRaises(RuntimeError):
            install.snapshot(self.units, 21)
        install.login.return_value["State"] = "closing"
        owner.return_value = False
        with self.assertRaisesRegex(RuntimeError, "занят"):
            install.snapshot(self.units, 21)
        self.process(74, install.DAEMON, {**self.env, "LAY_CONFIG_PATH": "/other"})
        with self.assertRaises(RuntimeError):
            install.direct_process(74, install.DAEMON, 21)

    def test_recheck_pid_before_stopping_and_reject_duplicate_process(self):
        self.mock("inspect_unit", return_value=(81, True))
        manager = self.mock("manager")
        with self.assertRaises(RuntimeError):
            install.stop(install.DAEMON, (71, self.daemon), 21)
        manager.assert_not_called()
        self.process(71, install.DAEMON, self.env)
        with self.assertRaisesRegex(RuntimeError, "несколько"):
            install.snapshot(self.units, 21)

    def test_start_passes_private_bus_to_child_and_manager_bus_only_to_systemd(self):
        with patch.object(install.subprocess, "run") as run:
            install.start(self.ime, install.ENGINE)
        args, kwargs = run.call_args
        self.assertIn("--unit=" + self.ime, args[0])
        self.assertIn("--setenv=DBUS_SESSION_BUS_ADDRESS=" + self.env["DBUS_SESSION_BUS_ADDRESS"], args[0])
        self.assertIn("--setenv=LAY_CONFIG_PATH=" + self.profile, args[0])
        self.assertEqual(args[0][-2:], ["--ibus", "--managed"])
        self.assertEqual(kwargs["env"]["DBUS_SESSION_BUS_ADDRESS"], f"unix:path=/run/user/{os.getuid()}/bus")

    def test_exec_is_not_a_ready_signal(self):
        self.mock("time")
        self.mock("inspect_unit", return_value=(99, True))
        self.mock("ime_ready", return_value=False)
        with self.assertRaises(RuntimeError):
            install.confirm(self.units)
        install.ime_ready.side_effect = [True, False, True, True]
        install.confirm(self.units)
        self.assertEqual(install.ime_ready.call_count, 29)


if __name__ == "__main__":
    unittest.main()
