"""XRDP lifecycle regressions. All processes, login data and files are private fixtures."""

from contextlib import ExitStack, nullcontext
import hashlib
from io import StringIO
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
        ready = {install.ENGINE: (82, True), install.DAEMON: (81, True)}
        self.mock("confirm", return_value=ready)
        self.mock("inspect_unit", side_effect=lambda unit, name: ready[name])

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

    def test_existing_pair_recovery_never_installs_missing_units(self):
        replace = self.mock("replace_session", return_value=True)
        with patch.object(refresh, "inspect_unit", side_effect=[(71, False), None]):
            with self.assertRaises(refresh.IncompletePair):
                refresh.run(install=False, existing_only=True)
        replace.assert_not_called()

    def daemon_recovery(self):
        self.input_state = "passive:no-focus"
        self.owns_active_text = False
        self.ime_bus_pid = 72

        def ready(pid, *, idle, updater_focused=False):
            return self.ime_bus_pid == pid and (not idle or (not self.owns_active_text and
                    (self.input_state == "passive:no-focus" or
                     (updater_focused and self.input_state == "passive:daemon-word-buffer"))))

        def bus_reply(*args):
            method = args[args.index("--method") + 1].rsplit(".", 1)[-1]
            if not self.ime_bus_pid:
                raise subprocess.CalledProcessError(1, args)
            return {"GetNameOwner": "(':1.34',)", "GetConnectionUnixProcessID": f"(uint32 {self.ime_bus_pid},)",
                    "InputState": f"('{self.input_state}',)",
                    "OwnsActiveText": f"({str(self.owns_active_text).lower()},)"}[method]

        self.mock("verify_session", return_value=(12, 21))
        self.mock("ime_ready", side_effect=ready)
        self.mock("output", side_effect=bus_reply)
        started = self.mock("start")
        self.mock("stop")
        self.mock("select_engine")
        self.mock("install_files")
        self.mock("installer_focused", return_value=False)
        self.mock("inspect_unit", side_effect=lambda unit, name:
                  (72, True) if unit == self.ime else (81, True) if started.called else None)
        return started

    def daemon_process(self, display):
        process = self.proc / "87"
        process.mkdir()
        (process / "exe").symlink_to(self.old)
        (process / "cmdline").write_bytes(os.fsencode(self.old) + b"\0")
        env = dict(self.env, DISPLAY=display)
        (process / "environ").write_bytes(b"\0".join(os.fsencode(k + "=" + v) for k, v in env.items()))

    def test_explicit_recovery_starts_only_the_absent_transient_daemon(self):
        started = self.daemon_recovery()
        self.daemon_process(":27.0")
        install.recover_daemon(self.daemon, self.ime)
        started.assert_called_once_with(self.daemon, install.DAEMON)
        self.assertIn(72, [probe.args[0] for probe in install.ime_ready.call_args_list])
        install.stop.assert_not_called()
        install.select_engine.assert_not_called()
        install.install_files.assert_not_called()
        self.assertEqual(self.settings.read_text(), "private settings")

    def test_explicit_recovery_refuses_a_competing_direct_daemon(self):
        started = self.daemon_recovery()
        self.daemon_process(self.env["DISPLAY"])
        with self.assertRaises(RuntimeError):
            install.recover_daemon(self.daemon, self.ime)
        started.assert_not_called()
        install.stop.assert_not_called()

    def test_explicit_recovery_requires_current_ime_bytes_and_owner(self):
        started = self.daemon_recovery()
        for ime_file, bus_owner in ((False, True), (True, False)):
            with self.subTest(ime_file=ime_file, bus_owner=bus_owner):
                install.inspect_unit.side_effect = lambda unit, name: (72, ime_file) if unit == self.ime else None
                self.ime_bus_pid = 72 if bus_owner else None
                with self.assertRaises(RuntimeError):
                    install.recover_daemon(self.daemon, self.ime)
        started.assert_not_called()

    def test_explicit_recovery_preserves_passive_buffer_without_owned_text(self):
        started = self.daemon_recovery()
        self.input_state = "passive:daemon-word-buffer"
        install.recover_daemon(self.daemon, self.ime)
        started.assert_called_once_with(self.daemon, install.DAEMON)
        install.stop.assert_not_called()
        install.select_engine.assert_not_called()

    def test_explicit_recovery_refuses_owned_text_or_unrecognized_input_state(self):
        started = self.daemon_recovery()
        for state, owned in (("passive:daemon-word-buffer", True), ("other", False)):
            with self.subTest(state=state, owned=owned):
                self.input_state = state
                self.owns_active_text = owned
                with self.assertRaises(RuntimeError):
                    install.recover_daemon(self.daemon, self.ime)
        started.assert_not_called()

    def test_explicit_recovery_refuses_an_ime_or_login_change_before_start(self):
        started = self.daemon_recovery()
        install.verify_session.side_effect = [(12, 21), (12, 22)]
        with self.assertRaises(RuntimeError):
            install.recover_daemon(self.daemon, self.ime)
        started.assert_not_called()

    def test_simultaneous_daemon_controls_do_not_enter_the_mutating_path(self):
        os.environ["XDG_RUNTIME_DIR"] = str(self.home)
        restart = self.mock("restart_daemon")
        recover = self.mock("recover_daemon")
        with install.locked_file(self.home / f".lay-control-{self.daemon}"):
            for action in ("--restart-daemon", "--recover-daemon"):
                with self.subTest(action=action), self.assertRaises(BlockingIOError):
                    install.control_daemon(action, self.daemon)
        restart.assert_not_called()
        recover.assert_not_called()

    def test_active_and_missing_daemon_controls_refuse_busy_installer(self):
        os.environ["XDG_RUNTIME_DIR"] = str(self.home)
        restart = self.mock("restart_daemon")
        recover = self.mock("recover_daemon")
        with install.locked_file(self.bin.parent / ".xrdp-install.lock"):
            for action in ("--restart-daemon", "--recover-daemon"):
                with self.subTest(action=action), self.assertRaises(BlockingIOError):
                    install.control_daemon(action, self.daemon)
        restart.assert_not_called()
        recover.assert_not_called()

    def test_daemon_control_holds_installer_lock_through_the_operation(self):
        os.environ["XDG_RUNTIME_DIR"] = str(self.home)

        def verify_lock(*args):
            with self.assertRaises(BlockingIOError):
                with install.locked_file(self.bin.parent / ".xrdp-install.lock"):
                    self.fail("installer lock was released before the daemon operation")

        restart = self.mock("restart_daemon", side_effect=verify_lock)
        recover = self.mock("recover_daemon", side_effect=verify_lock)
        for action in ("--restart-daemon", "--recover-daemon"):
            with self.subTest(action=action):
                install.control_daemon(action, self.daemon)
        restart.assert_called_once()
        recover.assert_called_once_with(self.daemon, self.ime)

    def test_try_restart_requires_a_new_pid_with_current_bytes(self):
        inspect = self.mock("inspect_unit")
        manager = self.mock("manager", return_value="")
        self.mock("start_limit", return_value=(10_000_000, 5))
        for after in ((71, True), (81, False), None):
            with self.subTest(after=after):
                inspect.side_effect = [(71, True), after]
                with self.assertRaises(RuntimeError):
                    install.restart_daemon(self.daemon, StringIO())
        self.assertEqual(manager.call_args_list, [call("try-restart", self.daemon)] * 3)

    def test_try_restart_accepts_current_bytes_after_replacing_a_stale_daemon(self):
        inspect = self.mock("inspect_unit", side_effect=[(71, False), (81, True)])
        manager = self.mock("manager", return_value="")
        self.mock("start_limit", return_value=(10_000_000, 5))
        install.restart_daemon(self.daemon, StringIO())
        self.assertEqual(inspect.call_args_list, [call(self.daemon, install.DAEMON)] * 2)
        manager.assert_called_once_with("try-restart", self.daemon)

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

    def test_late_confirmation_failure_restores_model_before_previous_ime_start(self):
        self.lifecycle()
        models = self.home / ".local/share/lay/nanda_wave/l2"
        models.mkdir(parents=True)
        base = b"fixture"
        (models / "LAY-L2-RU-FULL-v13.bin").write_bytes(base)
        os.environ.update(LAY_L2_OFFLINE="1", LAY_L2_PACKAGE_BYTES=str(len(base)),
                          LAY_L2_PACKAGE_SHA256=hashlib.sha256(base).hexdigest())
        model = models / "LAY-L2-PRODUCTIVE-PARADIGM-v90.p2m"
        recovery = model.with_suffix(".p2r")
        model.write_bytes(b"old")
        recovery.write_bytes(b"old-index")
        previous = (model.stat().st_ino, recovery.stat().st_ino)

        def pin(path):
            data = (ROOT / "data/l2" / path.name).read_bytes()
            return f"{len(data)}:{hashlib.sha256(data).hexdigest()}"

        def observe(unit, name):
            if name == install.ENGINE:
                seen.append((self.old.read_text(), (model.stat().st_ino, recovery.stat().st_ino),
                             model.read_bytes()[:3], recovery.read_bytes()[:9]))

        seen = []
        self.mock("prepare", return_value=[(self.new, self.old)])
        install.start.side_effect = observe
        install.confirm.side_effect = [install.confirm.return_value, RuntimeError("late failure")]
        with patch.object(sys, "path", [str(ROOT / "scripts/compat"), *sys.path]):
            with self.assertRaisesRegex(RuntimeError, "late failure"):
                refresh.run(install=True, repair_v90=(model.name, pin(model), pin(recovery)))
        self.assertEqual(len(seen), 2)
        self.assertEqual(seen[0][0], "new")
        for new_inode, original in zip(seen[0][1], previous):
            self.assertNotEqual(new_inode, original)
        self.assertEqual(seen[1], ("old", previous, b"old", b"old-index"))
        self.assertEqual(install.confirm.call_count, 2)
        self.assertEqual(self.settings.read_text(), "private settings")

    def test_failed_stage_never_stops_the_old_runtime(self):
        self.mock("prepare", side_effect=subprocess.CalledProcessError(1, ["install"]))
        stop = self.mock("stop")
        with self.assertRaises(subprocess.CalledProcessError):
            install.replace_session(self.units, install=True)
        stop.assert_not_called()
        self.assertEqual(self.old.read_text(), "old")
        self.assertFalse(list(self.bin.parent.glob(".install-*")))

    def stage_fixture(self):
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
        return stage, release

    def test_real_packager_stages_links_and_preserves_identical_installed_files(self):
        stage, release = self.stage_fixture()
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

    def test_release_regression_empty_model_directory_keeps_default_target(self):
        stage, _ = self.stage_fixture()
        os.environ["LAY_L2_MODEL_DIR"] = ""
        targets = {dest for _, dest in install.prepare(stage)}
        self.assertIn(self.home / ".local/share/lay/nanda_wave/l2/test.bin", targets)
        self.assertTrue(all(dest.is_absolute() for dest in targets))

    def test_release_regression_special_destination_must_survive_update(self):
        stage, _ = self.stage_fixture()
        pipe = self.bin / "lay"
        os.mkfifo(pipe)
        with self.assertRaises(RuntimeError):
            install.prepare(stage)
        self.assertTrue(pipe.is_fifo())

    def test_release_regression_redirected_lock_never_authorizes_activation(self):
        target = self.home / "foreign-file"
        target.write_text("unchanged")
        (self.bin.parent / ".xrdp-install.lock").symlink_to(target)
        activate = self.mock("activate")
        with self.assertRaises((OSError, RuntimeError)):
            install.replace_session(self.units, install=False)
        activate.assert_not_called()
        self.assertEqual(target.read_text(), "unchanged")

    def test_release_regression_start_inherits_session_model_and_cache_locations(self):
        os.environ.update(LAY_L2_MODEL_DIR=str(self.home / "language models"),
                          XDG_DATA_HOME=str(self.home / "data"), LAY_L11_SOCKET="private.sock")
        os.environ.pop("XDG_CACHE_HOME", None)
        with patch.object(install.subprocess, "run") as run:
            install.start(self.ime, install.ENGINE)
        args = run.call_args.args[0]
        for key in ("LAY_L2_MODEL_DIR", "XDG_DATA_HOME", "LAY_L11_SOCKET"):
            self.assertIn(f"--setenv={key}={os.environ[key]}", args)
        self.assertIn("XDG_CACHE_HOME", next(v for v in args if "UnsetEnvironment" in v).split())

    def test_release_regression_readiness_requires_consecutive_observations(self):
        self.mock("time")
        pair = [(71, True), (72, True)]
        inspect = self.mock("inspect_unit", side_effect=[*pair, install.UnitStarting(), *pair, *pair])
        self.mock("ime_ready", return_value=True)
        install.confirm(self.units)
        self.assertEqual(inspect.call_count, 7)

    def test_release_regression_rollback_waits_for_verified_replacement(self):
        self.mock("time")
        inspect = self.mock("inspect_unit", side_effect=[install.UnitStarting(), (74, True)])
        manager = self.mock("manager")
        install.stop_replacement(self.ime, install.ENGINE)
        manager.assert_called_once_with("stop", self.ime)
        manager.reset_mock()
        inspect.side_effect = [install.UnitStarting(), (75, False)]
        install.stop_replacement(self.ime, install.ENGINE)
        manager.assert_not_called()

    def test_release_regression_installer_focus_changed_during_ancestry_walk(self):
        self.mock("output", side_effect=["window id # 0x20", "pid = 175", "window id # 0x30"])
        self.mock("process_environment", return_value=self.env)
        with patch.object(os, "isatty", return_value=True), patch.object(os, "getppid", return_value=175), \
                patch.object(os, "tcgetpgrp", return_value=os.getpgrp()):
            self.assertFalse(install.installer_focused())

    def test_release_regression_ibus_daemon_from_another_login_rejected(self):
        current = dict(Remote="yes", Type="x11", Service="xrdp-sesman", Active="yes", Display=":17")
        self.mock("login", side_effect=[current, current, current,
                                        dict(Type="tty", Service="sshd", State="closing")])
        self.mock("output", side_effect=["(uint32 48,)", "unix:path=/private/bus"] * 2)
        self.mock("peer", side_effect=[self.env, dict(self.env, XDG_SESSION_ID="other")] * 2)
        with patch.object(install.socket, "socket") as sock:
            sock.return_value.__enter__.return_value.getsockopt.return_value = install.struct.pack(
                "3i", 49, os.getuid(), os.getgid())
            with self.assertRaises(RuntimeError):
                install.verify_session()
            self.assertEqual(install.verify_session(), (48, 49))

    def test_release_regression_refresh_cannot_confirm_departed_daemon(self):
        manager = self.enter(patch.object(refresh, "manager"))
        self.enter(patch.object(refresh, "ime_ready", return_value=True))
        inspect = self.enter(patch.object(refresh, "inspect_unit", side_effect=[
            (71, True), (72, True), None, (72, True)]))
        with self.assertRaises(RuntimeError):
            refresh.refresh()
        self.assertEqual(inspect.call_count, 4)
        manager.assert_not_called()

    def stale_ime(self, engine="lay-ime-us"):
        self.active_engine = engine
        self.restart_calls = []
        self.selection_calls = []
        self.session = (12, 21)

        def loaded(unit, name):
            if unit == self.daemon:
                return 71, True
            return (82, True) if self.restart_calls else (72, False)

        def restart(command, *units):
            self.restart_calls.append((command, *units))
            if self.active_engine in install.HANDOFF:
                self.active_engine = None  # The old Lay service has just left the bus.

        def select(name):
            self.selection_calls.append(name)
            self.active_engine = name

        self.mock("verify_session", side_effect=lambda: self.session)
        self.mock("installer_focused", return_value=True)
        self.mock("output", side_effect=lambda *args: self.active_engine)
        self.mock("select_engine", side_effect=select)
        self.enter(patch.object(refresh, "inspect_unit", side_effect=loaded))
        self.enter(patch.object(refresh, "manager", side_effect=restart))
        self.enter(patch.object(refresh, "time"))
        self.enter(patch.object(refresh, "ime_ready", return_value=True))

    def test_stale_ime_refresh_preserves_original_language_and_healthy_daemon(self):
        self.stale_ime()
        def ready(pid, *, idle, updater_focused=False):
            # The old field token is not valid while XKB owns the input.
            if idle and self.active_engine in install.HANDOFF.values():
                self.fail("idle queried after handoff")
            return not idle or updater_focused
        refresh.ime_ready.side_effect = ready
        for language in ("lay-ime-us", "lay-ime-ru", "xkb:de::ger"):
            with self.subTest(language=language):
                self.active_engine = language
                self.restart_calls.clear()
                self.selection_calls.clear()
                self.assertTrue(refresh.run(install=False))
                self.assertEqual(self.active_engine, language)
                self.assertEqual(self.restart_calls, [("try-restart", self.ime)])
                expected = [install.HANDOFF[language], language] if language in install.HANDOFF else []
                self.assertEqual(self.selection_calls, expected)

    def test_stale_ime_refresh_never_restores_into_a_different_session(self):
        self.stale_ime()
        def switched(*args):
            self.restart_calls.append(args)
            self.session = (12, 22)
        refresh.manager.side_effect = switched
        with self.assertRaises(RuntimeError):
            refresh.run(install=False)
        self.assertEqual(self.selection_calls, ["xkb:us::eng"])

    def test_stale_ime_refresh_requires_idle_input_before_handoff(self):
        self.stale_ime()
        refresh.ime_ready.return_value = False
        with self.assertRaises(RuntimeError):
            refresh.run(install=False)
        self.assertEqual((self.restart_calls, self.selection_calls), ([], []))

    def test_stale_ime_refresh_rechecks_input_before_selecting_xkb(self):
        self.stale_ime()
        refresh.ime_ready.side_effect = [True, False, False]
        with self.assertRaises(RuntimeError):
            refresh.run(install=False, existing_only=True)
        self.assertEqual((self.restart_calls, self.selection_calls), ([], []))

    def test_stale_ime_refresh_does_not_override_an_intervening_language(self):
        self.stale_ime()
        def switched(*args):
            self.restart_calls.append(args)
            self.active_engine = "xkb:de::ger"
        refresh.manager.side_effect = switched
        with self.assertRaises(RuntimeError):
            refresh.run(install=False, existing_only=True)
        self.assertEqual(self.selection_calls, ["xkb:us::eng"])
        self.assertEqual(self.active_engine, "xkb:de::ger")

    def test_stale_ime_refresh_rechecks_language_after_restart_failure(self):
        self.stale_ime("lay-ime-ru")
        refresh.manager.side_effect = RuntimeError("failed restart")
        with self.assertRaisesRegex(RuntimeError, "failed restart"):
            refresh.run(install=False)
        self.assertEqual(self.selection_calls, ["xkb:ru::rus", "lay-ime-ru"])

    def test_release_regression_changed_bus_does_not_receive_rollback_language(self):
        self.lifecycle()
        install.verify_session.side_effect = [(12, 21)] * 2 + [(12, 25)] * 4
        with self.assertRaisesRegex(RuntimeError, "изменился"):
            install.activate(self.units, [(self.new, self.old)])
        self.assertEqual([x[1] for x in self.events if x[0] == "select"], ["xkb:ru::rus"])
        self.assertNotIn(("start", self.daemon, "old"), self.events)
        self.assertNotIn(("start", self.ime, "old"), self.events)
        self.assertEqual(self.old.read_text(), "old")

    def test_bus_changes_during_final_confirmation(self):
        self.lifecycle()
        install.verify_session.side_effect = [(12, 21)] * 3 + [(13, 25)] * 4
        with self.assertRaisesRegex(RuntimeError, "изменился"):
            install.activate(self.units, [(self.new, self.old)])
        self.assertEqual(self.old.read_text(), "old")
        self.assertEqual([x[1] for x in self.events if x[0] == "select"], ["xkb:ru::rus", "lay-ime-ru"])

    def test_disappearing_process_during_last_bus_check_rolls_back_files(self):
        self.lifecycle()
        install.inspect_unit.side_effect = [None, (82, True)]
        with self.assertRaisesRegex(RuntimeError, "состав служб"):
            install.activate(self.units, [(self.new, self.old)])
        self.assertEqual(self.old.read_text(), "old")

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
