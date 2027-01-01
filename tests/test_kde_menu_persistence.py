"""Exercise the real Qt tray menu with private config and controller fixtures."""

from contextlib import ExitStack
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


ROOT = Path(__file__).resolve().parents[1]


@unittest.skipUnless(os.environ.get("DISPLAY") or os.environ.get("QT_QPA_PLATFORM") in ("offscreen", "minimal"),
                     "requires an isolated graphical session")
class KdeCheckboxMenuTests(unittest.TestCase):
    def test_settings_follow_the_x11_tray_without_changing_wayland(self):
        spec = importlib.util.spec_from_file_location("lay_tray_dialog", ROOT / "scripts/lay-kde-tray.py")
        tray = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tray)
        for session, display, wayland, backend in (("x11", ":10.0", "", "x11"),
                                                   ("wayland", ":1", "wayland-0", "wayland,x11"),
                                                   ("x11", "", "", "wayland,x11")):
            with patch.dict(os.environ, XDG_SESSION_TYPE=session, DISPLAY=display,
                            WAYLAND_DISPLAY=wayland, GDK_BACKEND="wayland,x11"), \
                    patch.object(subprocess, "Popen") as start:
                process, diagnostics = tray.open_settings()
                with diagnostics:
                    self.assertIs(process, start.return_value)
                    start.assert_called_once_with(
                        ["gjs", "-m", str(tray.settings_script())],
                        env=dict(os.environ, GDK_BACKEND=backend), stderr=diagnostics,
                        start_new_session=True)
                    process.wait.assert_not_called()
                self.assertEqual(os.environ["GDK_BACKEND"], "wayland,x11")

    def test_journal_uses_the_same_session_controller_as_settings(self):
        spec = importlib.util.spec_from_file_location("lay_tray_logs", ROOT / "scripts/lay-kde-tray.py")
        tray = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tray)
        with patch.object(subprocess, "Popen") as start:
            start.return_value.wait.side_effect = subprocess.TimeoutExpired("terminal", 0.15)
            self.assertTrue(tray.open_logs())
            start.assert_called_once_with(
                [str(Path.home() / ".local/bin/lay-runtime-control"), "open-logs"],
                start_new_session=True)
            start.return_value.wait.side_effect = None
            start.return_value.wait.return_value = 75
            self.assertFalse(tray.open_logs())

    def test_real_pointer_keyboard_state_and_dismissal(self):
        if not any(importlib.util.find_spec(name) for name in ("PyQt6", "PyQt5")):
            self.skipTest("requires PyQt5 or PyQt6")
        # QApplication owns process-wide native state; do not share it with
        # the existing daemon-menu fixture or later DBus/GJS tests.
        run = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--qt-case"],
                             text=True, capture_output=True, timeout=30)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_retired_submenus_are_released_in_both_bindings(self):
        bindings = [name for name in ("PyQt6", "PyQt5") if importlib.util.find_spec(name)]
        if not bindings:
            self.skipTest("requires PyQt5 or PyQt6")
        for binding in bindings:
            with self.subTest(binding=binding):
                run = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--qt-rebuild", binding],
                                     env={**os.environ, "QT_QPA_PLATFORM": "offscreen", "QT_QPA_PLATFORMTHEME": ""},
                                     text=True, capture_output=True, timeout=30)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def _exercise_rebuild(self, binding):
        if binding == "PyQt5":
            # This child exits after exercising just this binding.
            sys.modules["PyQt6"] = None
            from PyQt5 import QtCore, QtTest, QtWidgets, sip
            action_type = QtWidgets.QAction
        else:
            from PyQt6 import QtCore, QtGui, QtTest, QtWidgets, sip
            action_type = QtGui.QAction
        spec = importlib.util.spec_from_file_location("rebuild_menu_tray", ROOT / "scripts/lay-kde-tray.py")
        tray = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tray)
        app = QtWidgets.QApplication(["lay-tray-rebuild"])
        activation = getattr(QtWidgets.QSystemTrayIcon, "ActivationReason", QtWidgets.QSystemTrayIcon)
        deferred = getattr(QtCore.QEvent, "Type", QtCore.QEvent).DeferredDelete
        left = getattr(QtCore.Qt, "MouseButton", QtCore.Qt).LeftButton
        failures = []

        def exercise():
            try:
                (icon,) = app.findChildren(QtWidgets.QSystemTrayIcon)
                root = icon.contextMenu()
                self.assertIsInstance(root, QtWidgets.QMenu)

                def children(menu):
                    return [x.menu() for x in menu.actions() if x.menu() is not None]

                def inspect(stage):
                    app.sendPostedEvents(None, deferred)
                    direct = children(root)
                    live = direct + [nested for child in direct for nested in children(child)]
                    owned = root.findChildren(QtWidgets.QMenu)
                    actions = root.findChildren(action_type)
                    print("TREE", json.dumps([binding, stage, len(live), len(owned), len(actions)]), flush=True)
                    self.assertEqual(len(live), 4)
                    self.assertCountEqual(owned, live, "obsolete QMenu retained after DeferredDelete")
                    self.assertTrue(all(not sip.isdeleted(x) for x in actions))
                    return owned, actions

                old, actions = inspect("initial")
                initial = len(actions)
                external = QtWidgets.QMenu("separate owner")
                external_action = external.addAction("keep")
                root.addMenu(external)
                for n in range(12):
                    icon.activated.emit(activation.Context if n % 2 else activation.Trigger)
                    app.processEvents()
                    self.assertIs(icon.contextMenu(), root)
                    self.assertTrue(root.isVisible())
                    previous = old
                    old, actions = inspect(n+1)
                    self.assertTrue(all(sip.isdeleted(x) for x in previous))
                    self.assertEqual(len(actions), initial)
                    self.assertFalse(sip.isdeleted(external_action))
                    self.assertEqual(external.actions(), [external_action])
                    diagnostics = children(root)[-1]
                    history, = children(diagnostics)
                    self.assertTrue(history.actions())
                    root.close()
                mode = children(root)[1]
                mode.popup(root.pos())
                app.processEvents()
                self.assertTrue(mode.isVisible())
                change = mode.actions()[1]
                QtTest.QTest.mouseClick(mode, left, pos=mode.actionGeometry(change).center())
                controller.assert_called_once_with("channel", "ime")
                previous = old
                old, actions = inspect("mode")
                self.assertTrue(all(sip.isdeleted(x) for x in previous))
                self.assertTrue(sip.isdeleted(change))
                self.assertTrue(children(root)[1].actions()[1].isChecked())
                self.assertEqual(len(actions), initial)
                self.assertEqual(tray.load_config()["text_backend"], "ime")
                root.close()
                inspect("closed")
            except BaseException as error:
                failures.append(error)
            finally:
                for widget in app.topLevelWidgets():
                    widget.close()
                app.quit()

        with tempfile.TemporaryDirectory(prefix="lay-rebuild-") as tmp, ExitStack() as stack:
            stack.enter_context(patch.object(tray, "CONFIG_PATH", Path(tmp) / "config.json"))
            tray.save_config(dict(tray.DEFAULTS, text_backend="uinput"))
            controller = stack.enter_context(patch.object(tray, "runtime_control", return_value=True))
            for obj, name, value in ((QtWidgets, "QApplication", app),
                                     (QtWidgets.QSystemTrayIcon, "show", None),
                                     (tray, "acquire_single_instance_lock", object()),
                                     (tray, "daemon_active", True),
                                     (tray, "auto_update_control", (False, "")),
                                     (tray, "lay_version", "isolated"),
                                     (tray, "load_recent_actions", []),
                                     (tray, "temporary_session", False)):
                stack.enter_context(patch.object(obj, name, return_value=value))
            stack.enter_context(patch.object(sys, "argv", ["lay-kde-tray"]))
            QtCore.QTimer.singleShot(0, exercise)
            self.assertEqual(tray.main(), 0)
            (icon,) = app.findChildren(QtWidgets.QSystemTrayIcon)
            root = icon.contextMenu()
            icon.setContextMenu(None)
            root.deleteLater()
            app.sendPostedEvents(root, deferred)
            self.assertTrue(sip.isdeleted(root))
        if failures:
            raise failures[0]

    def _exercise_real_menu(self):
        try:
            from PyQt6 import QtCore, QtGui, QtTest, QtWidgets
        except ImportError:
            try:
                from PyQt5 import QtCore, QtGui, QtTest, QtWidgets
            except ImportError:
                self.skipTest("requires PyQt5 or PyQt6")
        spec = importlib.util.spec_from_file_location("checkbox_menu_tray", ROOT / "scripts/lay-kde-tray.py")
        tray = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tray)
        app = QtWidgets.QApplication.instance() or QtWidgets.QApplication(["lay-isolated-checkbox-menu"])
        key = getattr(QtCore.Qt, "Key", QtCore.Qt)
        button = getattr(QtCore.Qt, "MouseButton", QtCore.Qt)
        commands, failures, opened = [], [], []
        active, auto_update = [True], [False]

        def open_settings():
            opened.append("settings")
            return Mock(poll=Mock(return_value=0)), io.BytesIO()

        def control(operation):
            commands.append(operation)
            if operation in ("start", "stop"):
                active[0] = operation == "start"
            return True

        def updates(operation):
            if operation in ("--auto-enable", "--auto-disable"):
                commands.append(operation)
                auto_update[0] = operation == "--auto-enable"
            return auto_update[0], ""

        def exercise():
            try:
                (system_tray,) = app.findChildren(QtWidgets.QSystemTrayIcon)
                menu = system_tray.contextMenu()
                self.assertIsInstance(menu, QtWidgets.QMenu)
                self.assertEqual(os.environ.get("KSNI_NO_DBUSMENU"), "1")
                activation = getattr(QtWidgets.QSystemTrayIcon, "ActivationReason", QtWidgets.QSystemTrayIcon)

                def action(label):
                    return next(item for item in menu.actions() if item.text() == label)

                def click(label):
                    QtTest.QTest.mouseClick(menu, button.LeftButton,
                                           pos=menu.actionGeometry(action(label)).center())
                    app.processEvents()

                def popup(reason=activation.Context):
                    nonlocal menu
                    system_tray.activated.emit(reason)
                    app.processEvents()
                    menu = system_tray.contextMenu()
                    self.assertIsInstance(menu, QtWidgets.QMenu)
                    self.assertTrue(menu.isVisible())

                self.assertTrue(action("Помощь при наборе").isCheckable())
                popup(activation.Trigger)
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                popup()
                batch_start = len(commands)
                for label, config_key in (("Помощь при наборе", "typing_assist"),
                                          ("Автозамена", "auto_replace"),
                                          ("Автопереворот по фрагментам", "fragment_layout_autoflip")):
                    before = len(commands)
                    click(label)
                    self.assertTrue(menu.isVisible(), "checkbox selection must keep the same menu visible")
                    self.assertEqual(commands[before:], [], "settings apply once when the menu closes")
                    self.assertTrue(json.loads(tray.CONFIG_PATH.read_text())[config_key])
                    self.assertTrue(action(label).isChecked())
                click("Автопереворот по фрагментам")
                self.assertFalse(tray.load_config()["fragment_layout_autoflip"])
                self.assertTrue(menu.isVisible())

                menu.setActiveAction(action("Помощь при наборе"))
                before = len(commands)
                QtTest.QTest.keyClick(menu, key.Key_Space)
                app.processEvents()
                self.assertFalse(tray.load_config()["typing_assist"])
                self.assertEqual(commands[before:], [])
                self.assertTrue(menu.isVisible())
                menu.setActiveAction(action("Помощь при наборе"))
                QtTest.QTest.keyClick(menu, key.Key_Return)
                app.processEvents()
                self.assertTrue(tray.load_config()["typing_assist"])
                self.assertTrue(menu.isVisible())
                before = list(commands)
                event_type = getattr(QtCore.QEvent, "Type", QtCore.QEvent)
                modifier = getattr(QtCore.Qt, "KeyboardModifier", QtCore.Qt)
                repeat = QtGui.QKeyEvent(event_type.KeyPress, key.Key_Space,
                                         modifier.NoModifier, " ", True, 1)
                app.sendEvent(menu, repeat)
                self.assertEqual(commands, before, "held-key autorepeat must not toggle again")
                self.assertTrue(menu.isVisible())
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                app.processEvents()
                self.assertFalse(menu.isVisible())
                self.assertEqual(commands[batch_start:], ["restart"], "six toggles require one apply")
                popup()

                for label, expected in (("Lay включён", "stop"), ("Lay включён", "start"),
                                         ("Автообновление", "--auto-enable"),
                                         ("Автообновление", "--auto-disable")):
                    before = len(commands)
                    click(label)
                    self.assertEqual(commands[before:], [expected])
                    self.assertTrue(menu.isVisible())
                self.assertTrue(action("Lay включён").isChecked())
                self.assertFalse(action("Автообновление").isChecked())
                with patch.object(tray, "runtime_control", return_value=False) as failed_stop, \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    click("Lay включён")
                    failed_stop.assert_called_once_with("stop")
                    warning.assert_called_once()
                    self.assertTrue(action("Lay включён").isChecked(), "failed stop must show actual state")
                with patch.object(tray, "auto_update_control", side_effect=[(None, "isolated failure"), (False, "")]), \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    click("Автообновление")
                    warning.assert_called_once()
                    self.assertFalse(action("Автообновление").isChecked())
                    self.assertTrue(action("Автообновление").isEnabled())

                before = list(commands)
                title = menu.actions()[0]
                self.assertFalse(title.isEnabled())
                QtTest.QTest.mouseClick(menu, button.LeftButton, pos=menu.actionGeometry(title).center())
                self.assertEqual(commands, before)
                self.assertTrue(menu.isVisible())
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                app.processEvents()
                self.assertFalse(menu.isVisible())

                popup()
                QtTest.QTest.mouseClick(menu, button.LeftButton, pos=QtCore.QPoint(-5, -5))
                app.processEvents()
                self.assertFalse(menu.isVisible(), "outside click must retain normal Qt dismissal")

                popup()
                mode = next(item.menu() for item in menu.actions() if item.text().startswith("Режим ввода:"))
                group = mode.actions()[0].actionGroup()
                radio = type(action("Автозамена"))("isolated radio control", menu)
                radio.setCheckable(True)
                radio.setActionGroup(group)
                radios = []
                radio.triggered.connect(lambda checked: radios.append(checked))
                menu.addAction(radio)
                app.processEvents()
                click("isolated radio control")
                self.assertEqual(radios, [True])
                self.assertFalse(menu.isVisible(), "exclusive radio actions keep normal Qt behavior")

                popup()
                self.assertTrue(action("Автозамена").isChecked())
                click("Настройки")
                self.assertEqual(opened, ["settings"])
                self.assertFalse(menu.isVisible(), "ordinary actions must still close the menu")

                # KDE's platform theme presents another QMenu with bridged
                # actions. Exercise that widget type as well as our menu.
                projection = QtWidgets.QMenu()
                source = action("Автозамена")
                proxy = type(source)(source.text(), projection)
                proxy.setCheckable(True)
                proxy.setChecked(source.isChecked())
                proxy.triggered.connect(lambda checked: source.trigger())
                source.toggled.connect(proxy.setChecked)
                projection.addAction(proxy)
                projection.popup(QtCore.QPoint(60, 60))
                app.processEvents()
                before = len(commands)
                QtTest.QTest.mouseClick(projection, button.LeftButton,
                                       pos=projection.actionGeometry(proxy).center())
                app.processEvents()
                self.assertTrue(projection.isVisible(), "platform-projected checkboxes must remain open")
                self.assertFalse(tray.load_config()["auto_replace"])
                self.assertEqual(commands[before:], [])
                projection.setActiveAction(proxy)
                before = len(commands)
                QtTest.QTest.keyClick(projection, key.Key_Space)
                app.processEvents()
                self.assertTrue(projection.isVisible())
                self.assertTrue(tray.load_config()["auto_replace"])
                self.assertEqual(commands[before:], [])
                QtTest.QTest.keyClick(projection, key.Key_Escape)
                app.processEvents()
                self.assertFalse(projection.isVisible())
                self.assertEqual(commands[before:], ["restart"])

                popup()
                before = len(commands)
                click("Автозамена")
                click("Lay включён")
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                app.processEvents()
                self.assertEqual(commands[before:], ["stop"], "explicit stop cancels pending reload")

                popup()
                click("Автозамена")
                with patch.object(tray, "runtime_control", return_value=False) as failed_apply, \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    QtTest.QTest.keyClick(menu, key.Key_Escape)
                    app.processEvents()
                    failed_apply.assert_called_once_with("restart")
                    warning.assert_called_once()
                    self.assertFalse(menu.isVisible())

                def modes():
                    return next(item.menu() for item in menu.actions() if item.text().startswith("Режим ввода:"))

                def concurrent_change(operation, target):
                    self.assertEqual((operation, target), ("channel", "ime"))
                    changed = tray.load_config()
                    self.assertTrue(changed["nanda_precognition"])
                    changed["custom_setting"] = "preserved"
                    tray.save_config(changed)
                    return False

                with patch.object(tray, "runtime_control", side_effect=concurrent_change) as failed, \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    modes().actions()[1].trigger()
                    app.processEvents()
                    failed.assert_called_once_with("channel", "ime")
                    warning.assert_called_once()
                    cfg = tray.load_config()
                    self.assertEqual(cfg["text_backend"], "uinput")
                    self.assertFalse(cfg["nanda_precognition"])
                    self.assertEqual(cfg["custom_setting"], "preserved")
                    self.assertTrue(modes().actions()[0].isChecked())

                with patch.object(tray, "runtime_control", return_value=True) as succeeded:
                    modes().actions()[1].trigger()
                    app.processEvents()
                    succeeded.assert_called_once_with("channel", "ime")
                    self.assertTrue(modes().actions()[1].isChecked())
                    self.assertTrue(tray.load_config()["nanda_precognition"])

                def concurrent_mode_change(*args):
                    tray.save_config(dict(text_backend="auto", nanda_precognition=False))
                    return False

                with patch.object(tray, "runtime_control", side_effect=concurrent_mode_change), \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    modes().actions()[0].trigger()
                    app.processEvents()
                    warning.assert_called_once()
                    self.assertEqual(json.loads(tray.CONFIG_PATH.read_text())["text_backend"], "auto")
                    self.assertFalse(tray.load_config()["nanda_precognition"])

                chrome_hints = "Подсказки Lay при открытом списке поиска Chrome"
                chrome_hints_key = "kde_allow_competing_hints"
                legacy_profile = {"text_backend": "auto", "custom": 31,
                                  "ime_l22_share_percent": 50, "ime_hint_style": {"mode": "brackets"}}
                tray.save_config(legacy_profile)
                for enabled in (True, False):
                    popup()
                    self.assertNotIn("Прогноз L2.2", [item.text() for item in menu.actions()])
                    checkbox = action(chrome_hints)
                    self.assertTrue(checkbox.isCheckable())
                    self.assertIs(checkbox.isChecked(), not enabled)
                    before = len(commands)
                    click(chrome_hints)
                    self.assertIs(checkbox.isChecked(), enabled)
                    profile = json.loads(tray.CONFIG_PATH.read_text())
                    self.assertIs(profile.pop(chrome_hints_key), enabled)
                    self.assertEqual(profile, legacy_profile)
                    self.assertTrue(menu.isVisible())
                    self.assertEqual(commands[before:], [])
                    QtTest.QTest.keyClick(menu, key.Key_Escape)
                    app.processEvents()
                    self.assertEqual(commands[before:], ["restart"])

                popup()
                self.assertFalse(action(chrome_hints).isChecked())
                click("Автозамена")
                self.assertEqual(json.loads(tray.CONFIG_PATH.read_text()),
                                 {**legacy_profile, chrome_hints_key: False, "auto_replace": True})
                with patch.object(tray, "runtime_control", return_value=False), \
                        patch.object(QtWidgets.QMessageBox, "warning"):
                    click("Lay включён")
                before = len(commands)
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                app.processEvents()
                self.assertEqual(commands[before:], ["restart"], "failed control lost saved changes")

                for label, invalid_profile in (
                    ("Автозамена", "{bad"),
                    (chrome_hints, json.dumps({chrome_hints_key: "false"})),
                ):
                    tray.CONFIG_PATH.write_text(invalid_profile)
                    popup()
                    before = len(commands)
                    with patch.object(QtWidgets.QMessageBox, "warning") as warn:
                        click(label)
                        warn.assert_called_once()
                        self.assertFalse(action(label).isChecked())
                    self.assertEqual(tray.CONFIG_PATH.read_text(), invalid_profile)
                    QtTest.QTest.keyClick(menu, key.Key_Escape)
                    app.processEvents()
                    self.assertEqual(commands[before:], [])
                tray.save_config({"typing_assist": True})
                popup()
                with patch.object(tray, "save_config", side_effect=PermissionError("read-only")), \
                        patch.object(QtWidgets.QMessageBox, "warning") as warn:
                    click("Помощь при наборе")
                    warn.assert_called_once()
                    self.assertTrue(action("Помощь при наборе").isChecked())
                QtTest.QTest.keyClick(menu, key.Key_Escape)
                app.processEvents()
                tray.CONFIG_PATH.write_text("{bad")
                with patch.object(tray, "runtime_control") as unchanged, \
                        patch.object(QtWidgets.QMessageBox, "warning") as warning:
                    modes().actions()[0].trigger()
                    app.processEvents()
                    warning.assert_called_once()
                    unchanged.assert_not_called()
                    self.assertEqual(tray.CONFIG_PATH.read_text(), "{bad")
                with patch.object(tray, "temporary_session", return_value=True):
                    popup()
                    self.assertFalse(modes().isEnabled())
                    self.assertFalse(action("Полный перезапуск Lay").isEnabled())
                    self.assertFalse(action("Lay включён").isEnabled())
                    self.assertTrue(action("Настройки").isEnabled())
                    for observation in (None, False, "xrdp-missing", True):
                        active[0] = observation
                        menu.hide()
                        popup()
                        daemon_menu = next(item.menu() for item in menu.actions()
                                           if item.menu() and item.menu().title() == "Демон Lay")
                        enable, stop, restart = daemon_menu.actions()
                        self.assertFalse(enable.isEnabled() or stop.isEnabled())
                        self.assertFalse(action("Lay включён").isEnabled())
                        self.assertEqual(action("Lay включён").isChecked(), observation is True)
                        self.assertEqual(restart.isEnabled(), observation in (True, "xrdp-missing"))
                        if observation in (True, "xrdp-missing"):
                            missing = observation == "xrdp-missing"
                            self.assertEqual(restart.text(), "Восстановить демон" if missing
                                             else "Перезапустить демон")
                            before = len(commands)
                            with patch.object(tray.subprocess, "Popen") as start:
                                start.return_value.poll.return_value = None
                                restart.trigger()
                                self.assertEqual(start.call_args.args[0], [
                                    str(Path.home() / ".local/bin/lay-runtime-control"),
                                    "daemon-restart", "--missing-only" if missing else "--active-only",
                                ])
                                self.assertFalse(restart.isEnabled())
                                menu.hide()
                                popup()
                                item = next(item.menu() for item in menu.actions()
                                            if item.menu() and item.menu().title() == "Демон Lay")
                                self.assertFalse(item.actions()[-1].isEnabled())
                                self.assertEqual(start.call_count, 1)
                                start.return_value.poll.return_value = 75
                                menu.hide()
                                with patch.object(QtWidgets.QMessageBox, "warning") as warn:
                                    popup()
                                    warn.assert_called_once()
                            self.assertEqual(commands[before:], [])
                        else:
                            self.assertEqual(restart.text(), "Перезапустить демон")
                # A confirmed temporary menu must not start controlling the other
                # desktop if its last marker disappears before the menu closes.
                tray.save_config(dict(tray.DEFAULTS))
                active[0] = True
                before = len(commands)
                with patch.object(tray, "temporary_session", return_value=True):
                    popup()
                    click("Автозамена")
                with patch.object(tray, "temporary_session", return_value=False), \
                        patch.object(tray.subprocess, "Popen") as start:
                    start.return_value.poll.return_value = None
                    QtTest.QTest.keyClick(menu, key.Key_Escape)
                    app.processEvents()
                    self.assertEqual(commands[before:], [])
                    self.assertEqual(start.call_args.args[0][-2:], ["daemon-restart", "--active-only"])
                    start.return_value.poll.return_value = 0
                    popup()
                    self.assertFalse(action("Lay включён").isEnabled())
                    self.assertFalse(modes().isEnabled())
                    self.assertFalse(action("Полный перезапуск Lay").isEnabled())
                    menu.hide()
                active[0] = "xrdp-missing"
                menu.hide()
                with patch.object(tray, "temporary_session", return_value=False):
                    popup()
                    self.assertFalse(action("Lay включён").isEnabled())
            except BaseException as error:
                failures.append(error)
            finally:
                for widget in app.topLevelWidgets():
                    widget.close()
                app.quit()

        with tempfile.TemporaryDirectory(prefix="lay-checkbox-menu-") as temporary, ExitStack() as stack:
            stack.enter_context(patch.object(tray, "CONFIG_PATH", Path(temporary) / "config.json"))
            tray.save_config(dict(tray.DEFAULTS))
            for owner, name, kwargs in (
                    (QtWidgets, "QApplication", {"return_value": app}),
                    (QtWidgets.QSystemTrayIcon, "show", {}),
                    (tray, "acquire_single_instance_lock", {"return_value": object()}),
                    (tray, "daemon_active", {"side_effect": lambda: active[0]}),
                    (tray, "runtime_control", {"side_effect": control}),
                    (tray, "auto_update_control", {"side_effect": updates}),
                    (tray, "lay_version", {"return_value": "lay isolated checkbox fixture"}),
                    (tray, "load_recent_actions", {"return_value": []}),
                    (tray, "open_settings", {"side_effect": open_settings}),
                    (sys, "argv", {"new": ["lay-kde-tray"]})):
                stack.enter_context(patch.object(owner, name, **kwargs))
            QtCore.QTimer.singleShot(0, exercise)
            self.assertEqual(tray.main(), 0)
        if failures:
            raise failures[0]


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--qt-rebuild":
        KdeCheckboxMenuTests("_exercise_rebuild")._exercise_rebuild(sys.argv[2])
    elif sys.argv[1:] == ["--qt-case"]:
        KdeCheckboxMenuTests("_exercise_real_menu")._exercise_real_menu()
    else:
        unittest.main()
