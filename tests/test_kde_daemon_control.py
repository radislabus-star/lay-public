"""Daemon-only KDE controls: real shell dispatch and real Qt action wiring."""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]


def load_tray():
    spec = importlib.util.spec_from_file_location("daemon_control_tray", ROOT / "scripts/lay-kde-tray.py")
    tray = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tray)
    return tray


class DaemonControllerTests(unittest.TestCase):
    def test_tray_lock_follows_the_desktop_and_keeps_the_first_pid(self):
        tray = load_tray()
        with tempfile.TemporaryDirectory() as temporary, \
                patch.object(tray, 'STATE_DIR', Path(temporary)), \
                patch.object(tray, 'TRAY_LOCK_PATH', Path(temporary) / 'kde-tray.lock'), \
                patch.dict(os.environ, {'DISPLAY': ':10.0', 'WAYLAND_DISPLAY': ''}):
            with tray.acquire_single_instance_lock() as original:
                self.assertIsNone(tray.acquire_single_instance_lock())
                self.assertEqual(Path(original.name).read_text(), str(os.getpid()))
                os.environ['DISPLAY'] = ':10'
                self.assertIsNone(tray.acquire_single_instance_lock())
                os.environ['DISPLAY'] = ':11'
                with tray.acquire_single_instance_lock() as second:
                    self.assertNotEqual(second.name, original.name)
                os.environ['WAYLAND_DISPLAY'] = 'wayland-7'
                with tray.acquire_single_instance_lock() as native:
                    os.environ['DISPLAY'] = ':12'
                    self.assertIsNone(tray.acquire_single_instance_lock())
                    os.environ['WAYLAND_DISPLAY'] = 'wayland-8'
                    with tray.acquire_single_instance_lock() as other:
                        self.assertNotEqual(other.name, native.name)

    def test_installer_does_not_infer_the_current_session_from_a_second_plasma(self):
        script = (ROOT / 'install.sh').read_text()
        detection = script[script.index('is_kde_session()'):script.index('is_kde_available()')]
        for desktop, fallback, expected in [('ubuntu:GNOME', 0, 1), ('KDE', 1, 0), ('', 0, 0),
                                            ('plasmawayland', 1, 0), ('plasmax11', 1, 0),
                                            ('', 1, 1), ('XFCE', 0, 1)]:
            with self.subTest(desktop=desktop, fallback=fallback):
                result = subprocess.run(['bash', '-c', detection + '\npgrep() { return "$PGREP_RET"; }\nis_kde_session'],
                                        env=dict(PATH='/usr/bin:/bin', XDG_CURRENT_DESKTOP=desktop,
                                                 PGREP_RET=str(fallback)), timeout=3)
                self.assertEqual(result.returncode, expected)

    def test_status_uses_the_same_runtime_controller_as_menu_commands(self):
        tray = load_tray()
        for code in (0, 3):
            with self.subTest(code=code), patch.object(tray, "run_cmd") as run:
                run.return_value = subprocess.CompletedProcess([], code, "", "")
                self.assertEqual(tray.daemon_active(), code == 0)
                run.assert_called_once_with([
                    str(Path.home() / ".local/bin/lay-runtime-control"), "daemon-is-active",
                ])

    def test_only_confirmed_missing_xrdp_daemon_has_recovery_status(self):
        tray = load_tray()
        for code, output, expected in ((4, "xrdp-missing\n", "xrdp-missing"),
                                       (4, "", None), (4, "xrdp-missing-extra", None),
                                       (1, "xrdp-missing\n", None), (3, "", False)):
            response = subprocess.CompletedProcess([], code, output, "")
            with self.subTest(code=code, output=output), patch.object(tray, "run_cmd", return_value=response):
                self.assertEqual(tray.daemon_active(), expected)

    def test_daemon_commands_have_a_bounded_wait(self):
        tray = load_tray()
        for operation in ("start", "stop", "restart"):
            with self.subTest(operation=operation), patch.object(tray.subprocess, "run") as run:
                run.return_value = subprocess.CompletedProcess([], 0, "", "")
                self.assertTrue(tray.runtime_control(f"daemon-{operation}"))
                self.assertEqual(run.call_args.kwargs.get("timeout"), 5)

    def test_daemon_failure_keeps_controller_diagnostic(self):
        tray = load_tray()
        with patch.object(tray.subprocess, "run", return_value=subprocess.CompletedProcess([], 7, "", "isolated manager failure")):
            with self.assertRaisesRegex(RuntimeError, "isolated manager failure"):
                tray.runtime_control("daemon-stop")

    def test_full_runtime_commands_keep_existing_dispatch(self):
        tray = load_tray()
        for operation in ("start", "stop", "restart"):
            with self.subTest(operation=operation), patch.object(tray, "run_cmd") as run:
                run.return_value = subprocess.CompletedProcess([], 0, "", "")
                self.assertTrue(tray.runtime_control(operation))
                run.assert_called_once_with([str(Path.home() / ".local/bin/lay-runtime-control"), operation])


class DaemonDispatchTests(unittest.TestCase):
    def dispatch(self, action, exit_code=0, state="inactive", lookup=0):
        with tempfile.TemporaryDirectory(prefix="lay-daemon-control-") as temporary:
            home = Path(temporary)
            commands = home / "commands.jsonl"
            binary_dir = home / "bin"
            binary_dir.mkdir()
            stub = """#!/usr/bin/python3
import json, os, sys
from pathlib import Path
with Path(os.environ['COMMAND_LOG']).open('a') as stream:
    stream.write(json.dumps([Path(sys.argv[0]).name, *sys.argv[1:]]) + '\\n')
if Path(sys.argv[0]).name == 'systemctl':
    expected = 'unix:path=' + os.environ['XDG_RUNTIME_DIR'] + '/bus'
    if os.environ.get('DBUS_SESSION_BUS_ADDRESS') != expected:
        raise SystemExit(88)
if sys.argv[1:] == ['--user', 'show-environment']:
    raise SystemExit(0)
if Path(sys.argv[0]).name == 'pgrep':
    raise SystemExit(1)
if sys.argv[1:] == ['--user', 'show', '--property=ActiveState', '--value', 'lay-daemon.service']:
    print(os.environ['ACTIVE_STATE'])
    raise SystemExit(int(os.environ['LOOKUP']))
raise SystemExit(int(os.environ['ACTION_EXIT']))
"""
            for name in ("systemctl", "ibus", "gdbus", "pgrep"):
                executable = binary_dir / name
                executable.write_text(stub)
                executable.chmod(0o755)
            environment = dict(os.environ, HOME=str(home), COMMAND_LOG=str(commands),
                               ACTION_EXIT=str(exit_code), ACTIVE_STATE=state, LOOKUP=str(lookup), DISPLAY=":999",
                               XAUTHORITY=str(home / "authority"), XDG_RUNTIME_DIR=str(home),
                               DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent-isolated-bus",
                               PATH=f"{binary_dir}:/usr/bin:/bin")
            result = subprocess.run(["bash", str(ROOT / "scripts/lay-runtime-control.sh"), action],
                                    env=environment, capture_output=True, text=True, timeout=5)
            return result, [json.loads(line) for line in commands.read_text().splitlines()]

    def test_actions_control_only_the_daemon_unit(self):
        for operation in ("start", "stop", "restart"):
            with self.subTest(operation=operation):
                result, commands = self.dispatch(f"daemon-{operation}")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(commands, [["systemctl", "--user", "show-environment"],
                                            ["systemctl", "--user", operation, "lay-daemon.service"]])

    def test_systemctl_failure_is_not_hidden(self):
        result, commands = self.dispatch("daemon-stop", exit_code=7)
        self.assertEqual(result.returncode, 7)
        self.assertEqual(commands[-1], ["systemctl", "--user", "stop", "lay-daemon.service"])

    def test_status_propagates_active_and_inactive_without_touching_ime(self):
        for code in (0, 3):
            with self.subTest(code=code):
                result, commands = self.dispatch("daemon-is-active", exit_code=code)
                self.assertEqual(result.returncode, code, result.stderr)
                expected = [
                    ["systemctl", "--user", "show-environment"],
                    ["systemctl", "--user", "is-active", "--quiet", "lay-daemon.service"],
                ]
                if code == 3:
                    expected.append(["systemctl", "--user", "show", "--property=ActiveState",
                                     "--value", "lay-daemon.service"])
                self.assertEqual(commands, expected)

    def test_td619_transition_and_lookup_failure_are_not_inactive(self):
        for state, lookup in (('activating', 0), ('failed', 0), ('', 0), ('inactive', 1)):
            for operation in ('daemon-is-active', 'channel', 'restart'):
                with self.subTest(operation=operation, state=state, lookup=lookup):
                    result, commands = self.dispatch(operation, 3, state, lookup)
                    self.assertEqual(result.returncode, 75, result.stderr)
                    self.assertEqual(commands, [
                        ["systemctl", "--user", "show-environment"],
                        ["systemctl", "--user", "is-active", "--quiet", "lay-daemon.service"],
                        ["systemctl", "--user", "show", "--property=ActiveState",
                         "--value", "lay-daemon.service"],
                    ])

    def test_channel_and_restart_never_start_a_stopped_daemon(self):
        for operation in ('channel', 'restart'):
            with self.subTest(operation=operation):
                result, commands = self.dispatch(operation, exit_code=3)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(['systemctl', '--user', 'is-active', '--quiet', 'lay-daemon.service'], commands)
                mutations = [command for command in commands if command[0] == 'systemctl'
                             and 'lay-daemon.service' in command and 'is-active' not in command
                             and command[2:5] != ['show', '--property=ActiveState', '--value']]
                self.assertEqual(mutations, [], commands)


@unittest.skipUnless(os.environ.get("DISPLAY") or os.environ.get("QT_QPA_PLATFORM") in ("offscreen", "minimal"),
                     "requires isolated graphical session")
class KdeDaemonMenuTests(unittest.TestCase):
    def test_actual_menu_dispatch_state_and_errors(self):
        # Like the layout and checkbox fixtures, keep QApplication and its
        # pending status callbacks out of the next test's GTK main loop.
        run = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--qt-case"],
                             text=True, capture_output=True, timeout=30)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def _exercise_menu(self):
        try:
            from PyQt6 import QtCore, QtWidgets
        except ImportError:
            from PyQt5 import QtCore, QtWidgets
        tray = load_tray()
        app = QtWidgets.QApplication(["lay-isolated-daemon-menu"])
        active = [False]
        calls, warnings, failures = [], [], []
        timer_type, timers = QtCore.QTimer, []

        def timer():
            value = timer_type()
            timers.append(value)
            return value

        def control(action):
            calls.append(action)
            if action in ("start", "daemon-start"):
                active[0] = True
            elif action in ("stop", "daemon-stop"):
                active[0] = False
            return True

        def exercise():
            try:
                (system_tray,) = app.findChildren(QtWidgets.QSystemTrayIcon)
                context_menu = system_tray.contextMenu()
                self.assertIsInstance(context_menu, QtWidgets.QMenu)

                def menu_action(menu, label):
                    matches = [item for item in menu.actions() if item.text() == label]
                    self.assertEqual(len(matches), 1,
                                     f"Expected one {label!r} action in {menu.title() or 'tray context menu'}")
                    return matches[0]

                daemon_menu = menu_action(context_menu, "Демон Lay").menu()
                self.assertIsInstance(daemon_menu, QtWidgets.QMenu)
                start, stop, restart = daemon_menu.actions()
                master = menu_action(context_menu, "Lay включён")
                self.assertEqual([item.text() for item in daemon_menu.actions()],
                                 ["Запустить демон", "Остановить демон", "Перезапустить демон"])
                self.assertEqual([item.isEnabled() for item in daemon_menu.actions()], [True, False, False])
                self.assertFalse(master.isChecked())
                start.trigger()
                self.assertEqual([item.isEnabled() for item in daemon_menu.actions()], [False, True, True])
                self.assertTrue(master.isChecked())
                restart.trigger()
                with patch.object(tray, "runtime_control", return_value=False):
                    stop.trigger()
                self.assertEqual(len(warnings), 1)
                self.assertTrue(stop.isEnabled())
                with patch.object(tray, "runtime_control", side_effect=FileNotFoundError("isolated controller missing")):
                    stop.trigger()
                self.assertEqual(len(warnings), 2)
                self.assertIn("isolated controller missing", warnings[-1])
                with patch.object(tray, "runtime_control", side_effect=subprocess.TimeoutExpired("daemon-stop", 5)):
                    stop.trigger()
                self.assertEqual(len(warnings), 3)
                self.assertIn("5", warnings[-1])
                self.assertTrue(master.isChecked())
                self.assertTrue(stop.isEnabled())
                stop.trigger()
                self.assertEqual([item.isEnabled() for item in daemon_menu.actions()], [True, False, False])
                self.assertFalse(master.isChecked())
                self.assertEqual(calls, ["daemon-start", "daemon-restart", "daemon-stop"])
                active[0] = True
                timers[0].timeout.emit()
                self.assertTrue(master.isChecked())
                self.assertFalse(start.isEnabled())
                active[0] = False
                timers[0].timeout.emit()
                self.assertFalse(master.isChecked())
                self.assertTrue(start.isEnabled())
                master.trigger()
                self.assertTrue(active[0])
                # Opening the tray menu rebuilds its actions from controller state.
                activation = getattr(QtWidgets.QSystemTrayIcon, "ActivationReason", QtWidgets.QSystemTrayIcon)
                system_tray.activated.emit(activation.Context)
                context_menu = system_tray.contextMenu()
                self.assertIsInstance(context_menu, QtWidgets.QMenu)
                context_menu.hide()
                rebuilt_master = menu_action(context_menu, "Lay включён")
                self.assertIsNot(rebuilt_master, master)
                self.assertTrue(rebuilt_master.isChecked())
                daemon_menu = menu_action(context_menu, "Демон Lay").menu()
                self.assertIsInstance(daemon_menu, QtWidgets.QMenu)
                self.assertEqual([item.isEnabled() for item in daemon_menu.actions()], [False, True, True])
                rebuilt_master.trigger()
                self.assertFalse(active[0])
                self.assertFalse(rebuilt_master.isChecked())
                self.assertEqual([item.isEnabled() for item in daemon_menu.actions()], [True, False, False])
                self.assertEqual(calls[-2:], ["start", "stop"])
                diagnostics_menu = menu_action(context_menu, "Диагностика").menu()
                self.assertIsInstance(diagnostics_menu, QtWidgets.QMenu, "Диагностика must have a submenu")
                setup = menu_action(diagnostics_menu, "Настроить подсказки…")
                with patch.object(tray.subprocess, "Popen") as launch:
                    with patch.dict(os.environ, XDG_SESSION_TYPE="x11", DISPLAY=":10.0",
                                    WAYLAND_DISPLAY="", GDK_BACKEND="wayland,x11"):
                        setup.trigger()
                        launch.assert_called_once_with(
                            [str(Path.home() / ".local/bin/lay-ime-setup"), "--gui"],
                            env=dict(os.environ, GDK_BACKEND="x11"),
                            stderr=None, start_new_session=True)
                        self.assertEqual(os.environ["GDK_BACKEND"], "wayland,x11")
                with patch.object(tray.subprocess, "Popen", side_effect=FileNotFoundError("isolated helper missing")):
                    setup.trigger()
                self.assertEqual(len(warnings), 4)
                self.assertIn("настройку подсказок", warnings[-1])
            except Exception as error:
                failures.append(error)
            finally:
                app.quit()

        with patch.object(QtWidgets, "QApplication", return_value=app), \
                patch.object(QtWidgets.QMessageBox, "warning", side_effect=lambda *args: warnings.append(args[-1])), \
                patch.object(tray, "acquire_single_instance_lock", return_value=object()), \
                patch.object(tray, "daemon_active", side_effect=lambda: active[0]), \
                patch.object(tray, "runtime_control", side_effect=control), \
                patch.object(tray, "lay_version", return_value="lay isolated fixture"), \
                patch.object(tray, "auto_update_control", return_value=(False, "")), \
                patch.object(tray, "load_config", return_value=dict(tray.DEFAULTS)), \
                patch.object(tray, "load_recent_actions", return_value=[]), \
                patch.object(QtCore, "QTimer", side_effect=timer), \
                patch.object(sys, "argv", ["lay-kde-tray"]):
            timer_type.singleShot(0, exercise)
            self.assertEqual(tray.main(), 0)
        if failures:
            raise failures[0]


if __name__ == "__main__":
    if sys.argv[1:] == ["--qt-case"]:
        KdeDaemonMenuTests("_exercise_menu")._exercise_menu()
    else:
        unittest.main()
