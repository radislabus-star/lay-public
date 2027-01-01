"""KDE tray failure controls. Never contact an active session bus."""
import errno
import importlib.util
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch


ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("tray_fixture", ROOT / "scripts/lay-kde-tray.py")
tray = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(tray)


class TrayActions(unittest.TestCase):
    def test_release_regression_lock_never_truncates_link_target(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {}, clear=True):
            folder = Path(tmp)
            owner, lock = folder / "important", folder / "tray.lock"
            owner.write_text("keep")
            lock.symlink_to(owner)
            with patch.object(tray, "STATE_DIR", folder), patch.object(tray, "TRAY_LOCK_PATH", lock):
                with self.assertRaises(OSError):
                    with tray.acquire_single_instance_lock():
                        pass
            self.assertEqual(owner.read_text(), "keep")

    def test_release_regression_explicit_empty_profile_cannot_edit_the_default(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, HOME=tmp, LAY_CONFIG_PATH=""):
            fresh = importlib.util.module_from_spec(SPEC)
            SPEC.loader.exec_module(fresh)
            with self.assertRaises((ValueError, OSError)):
                fresh.save_config({"typing_assist": True})
            self.assertFalse((Path(tmp) / ".config/lay/config.json").exists())

    def test_release_regression_ambiguous_json_does_not_override_settings(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config"
            for value in ('{"typing_assist":true,"typing_assist":false}', '{"gain":NaN}',
                          '{"gain":1e500}', '{"label":"\\ud800"}'):
                path.write_text(value)
                with self.subTest(value=value), self.assertRaises(ValueError):
                    tray.read_settings(path)
                self.assertEqual(path.read_text(), value)

    def test_release_regression_profile_changed_during_save_keeps_external_edits(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config"
            path.write_text('{"typing_assist":true}')
            create = tempfile.NamedTemporaryFile

            def external_save(**kwargs):
                path.write_text('{"typing_assist":true,"new_option":42}')
                return create(**kwargs)

            with patch.object(tray, "CONFIG_PATH", path), \
                    patch.object(tray.tempfile, "NamedTemporaryFile", side_effect=external_save):
                with self.assertRaises(OSError):
                    tray.save_config({"typing_assist": False})
            self.assertIn("new_option", path.read_text())
            self.assertEqual(list(path.parent.iterdir()), [path])

            path.write_text('{"custom":true}')
            old = tray.read_settings(path)
            path.write_text('{"custom":1}')
            with patch.object(tray, "CONFIG_PATH", path), self.assertRaises(OSError):
                tray.save_config({**old, "typing_assist": False}, previous=old)
            self.assertEqual(path.read_text(), '{"custom":1}')

    def test_release_regression_pipe_never_blocks_menu(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "profile"
            os.mkfifo(path)
            code = ("import runpy,sys; from pathlib import Path\n"
                    "tray=runpy.run_path(sys.argv[1])\n"
                    "try: tray['read_settings'](Path(sys.argv[2]))\n"
                    "except (OSError,ValueError): sys.exit(0)\n"
                    "sys.exit(1)\n")
            result = subprocess.run([sys.executable, "-I", "-c", code, SPEC.origin, str(path)], timeout=2)
            self.assertEqual(result.returncode, 0)

    def test_release_regression_xrdp_control_failure_does_not_unlock_ordinary_actions(self):
        reply = subprocess.CompletedProcess([], 1, "", "controller unavailable")
        with patch.dict(os.environ, XRDP_SESSION="c1", XDG_SESSION_ID="c1"), \
                patch.object(tray.subprocess, "run", return_value=reply):
            self.assertTrue(tray.temporary_session())

    def test_release_regression_settings_immediate_exit_is_visible(self):
        with patch.object(tray, "settings_script", return_value=Path(SPEC.origin)), \
                patch.object(tray, "start_gtk_dialog") as launch:
            launch.return_value.poll.return_value = 1
            process, diagnostics = tray.open_settings()
            launches = [(process, diagnostics)]
            self.assertEqual(tray.poll_settings_launches(launches), ["GJS завершился с кодом 1."])
            self.assertEqual(launches, [])
            self.assertTrue(diagnostics.closed)
            process.wait.assert_not_called()

    def test_settings_late_loader_error_and_completed_reactivation(self):
        slow = Mock()
        slow.poll.side_effect = [None, 7]
        diagnostics = io.BytesIO(
            b"Typelib file for namespace 'Adw' not found\nRuntime trace with private markers")
        repeated = Mock()
        repeated.poll.return_value = 0
        repeat_diagnostics = io.BytesIO(b"Some harmless startup warning")
        launches = [(slow, diagnostics), (repeated, repeat_diagnostics)]
        self.assertEqual(tray.poll_settings_launches(launches), [])
        self.assertEqual(launches, [(slow, diagnostics)])
        self.assertTrue(repeat_diagnostics.closed)
        self.assertFalse(diagnostics.closed)
        self.assertEqual(tray.poll_settings_launches(launches), [
            "GJS завершился с кодом 7.\nНе найдена библиотека интерфейса GObject (typelib)."])
        self.assertEqual(tray.poll_settings_launches(launches), [])
        self.assertTrue(diagnostics.closed)
        slow.wait.assert_not_called()

    def test_settings_spawn_error_distinguishes_missing_executable_and_permission(self):
        for error, message in ((FileNotFoundError(errno.ENOENT, "fixture"), "Команда gjs недоступна"),
                               (PermissionError(errno.EACCES, "fixture"), "системный код 13")):
            with self.subTest(error=error), \
                    patch.object(tray, "settings_script", return_value=Path(SPEC.origin)), \
                    patch.object(tray, "start_gtk_dialog", side_effect=error), \
                    patch.object(tray.tempfile, "TemporaryFile", return_value=io.BytesIO()) as capture:
                with self.assertRaisesRegex(tray.SettingsLaunchError, message):
                    tray.open_settings()
                self.assertTrue(capture.return_value.closed)

    def test_settings_stderr_read_failure_preserves_exit_code_and_releases_launch(self):
        process = Mock(poll=Mock(return_value=4))
        diagnostics = io.BytesIO()
        launches = [(process, diagnostics)]
        with patch.object(diagnostics, "read", side_effect=OSError("read failed")):
            self.assertEqual(tray.poll_settings_launches(launches), ["GJS завершился с кодом 4."])
        self.assertEqual(launches, [])
        self.assertTrue(diagnostics.closed)

    def test_release_regression_failed_enable_does_not_silently_acknowledge_disabled(self):
        reply = subprocess.CompletedProcess([], 0, "disabled\n", "")
        with patch.object(tray.subprocess, "run", return_value=reply):
            state, message = tray.auto_update_control("--auto-enable")
            self.assertIsNone(state)
            self.assertTrue(message)
            self.assertEqual(tray.auto_update_control("--auto-status"), (False, ""))

    def test_release_regression_broken_extension_directory_does_not_shadow_settings(self):
        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(tray, 'INSTALLED_SETTINGS_JS', Path(tmp)):
            self.assertTrue(tray.settings_script().is_file())

    def test_release_regression_large_history_record_cannot_fill_the_menu(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "recent_actions.jsonl"
            path.write_bytes(b'{"kind":"' + b'x' * 300000 + b'"}\n{"n":1}\n')
            with patch.object(tray, "RECENT_ACTIONS_PATH", path):
                self.assertEqual(tray.load_recent_actions(), [{"n": 1}])
                row = b'{"kind":"' + b'x' * 100000 + b'","to":"ok"}\n'
                path.write_bytes(b'{}\n' + row.ljust(256 * 1024, b'\n'))
                item, = tray.load_recent_actions()
                label = tray.recent_action_label(item)
                self.assertLess(len(label), 160)
                self.assertIn("ok", label)

    def switch(self, languages, current, expected, *, accepted=True, observed=True, changed=False):
        requests = []

        def dbus(cmd):
            operation = cmd[cmd.index("/Layouts") + 1]
            if operation == "getLayoutsList":
                self.assertIn("--literal", cmd)
                names = ["us", "de"] if changed and requests else languages
                rows = (f'[Argument: (sss) "{name}", "", "display"]' for name in names)
                answer = "[Argument: a(sss) {" + ", ".join(rows) + "}]"
            elif operation == "getLayout":
                answer = str(requests[-1] if requests and observed else current)
            else:
                self.assertEqual(operation, "setLayout")
                requests.append(int(cmd[-1]))
                answer = "true" if accepted else "false"
            return subprocess.CompletedProcess(cmd, 0, answer + "\n", "")

        with patch.object(tray.shutil, "which", return_value="qdbus6"), \
                patch.object(tray, "run_cmd", side_effect=dbus):
            result = tray.switch_kde_layout()
        self.assertEqual(requests, [] if expected is None else [expected])
        self.assertEqual(result, expected is not None and accepted and observed and not changed)

    def test_russian_english_pair_uses_actual_group_ids(self):
        self.switch(["de", "us", "ru"], 1, 2)
        self.switch(["ru", "de", "us"], 0, 2)
        self.switch(["us", "ru"], 1, 0)

    def test_incomplete_or_unrecognized_layout_is_not_a_valid_target(self):
        for names, index in [(["ru"], 0), (["us", "de"], 0), (["us", "ru"], -1),
                             (["us", "ru"], 9), (["us", "de", "ru"], 1)]:
            with self.subTest(names=names, index=index):
                self.switch(names, index, None)

    def test_successful_process_does_not_imply_layout_changed(self):
        self.switch(["us", "ru"], 0, 1, accepted=False)
        self.switch(["us", "ru"], 0, 1, observed=False)

    def test_does_not_guess_between_duplicate_languages_or_confirm_a_changed_list(self):
        self.switch(["us", "ru", "ru"], 0, None)
        self.switch(["us", "ru"], 0, 1, changed=True)

    def test_invalid_helper_output_does_not_escape_into_qt(self):
        error = UnicodeDecodeError("utf-8", b"\xff", 0, 1, "invalid")
        with patch.object(tray.subprocess, "run", side_effect=error):
            self.assertIsNone(tray.auto_update_control("--auto-status")[0])
            self.assertIsNone(tray.daemon_active())
            self.assertFalse(tray.runtime_control("restart"))

    def test_missing_engine_and_controller_do_not_kill_tray(self):
        with patch.object(tray.subprocess, "run", side_effect=FileNotFoundError()):
            self.assertIn("недоступен", tray.lay_version())
            self.assertIsNone(tray.daemon_active())
            self.assertIn("недоступ", tray.status_text())

    def test_unresponsive_status_helpers_have_a_deadline(self):
        def timeout(cmd, **kwargs):
            self.assertTrue(0 < kwargs.get("timeout", 0) <= 5)
            raise subprocess.TimeoutExpired(cmd, kwargs["timeout"])

        with patch.object(tray.subprocess, "run", side_effect=timeout):
            self.assertIn("недоступен", tray.lay_version())
            self.assertIsNone(tray.daemon_active())

    def test_recent_history_survives_a_partial_utf8_write_and_bad_rows(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "actions"
            path.write_bytes(b'{"n":1}\n{"n":2}\nbad\n[1]\n{"n":3}\n{"n":"\xd0')
            with patch.object(tray, "RECENT_ACTIONS_PATH", path):
                self.assertEqual(tray.load_recent_actions(2), [{"n": 3}, {"n": 2}])
                self.assertEqual(tray.load_recent_actions(0), [])

    def test_missing_settings_script_is_reported_before_spawning_gjs(self):
        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(tray, "settings_script", return_value=Path(tmp) / "missing.js"), \
                patch.object(tray.subprocess, "Popen") as start:
            with self.assertRaisesRegex(tray.SettingsLaunchError, "settings.js не найден"):
                tray.open_settings()
            start.assert_not_called()


class TrayVisuals(unittest.TestCase):
    def test_only_confirmed_qt5_plasma_x11_uses_context_without_registration(self):
        cases = (
            (5, "xcb", "KDE", "x11", True, True),
            (5, "xcb", "KDE", "x11", False, False),
            (6, "xcb", "KDE", "x11", True, False),
            (5, "wayland", "KDE", "x11", True, False),
            (5, "xcb", "KDE", "wayland", True, False),
            (5, "xcb", "GNOME", "x11", True, False),
            (5, "xcb", "", "x11", True, False),
        )
        for version, platform, desktop, session, ready, expected in cases:
            with self.subTest(qt=version, platform=platform, desktop=desktop, session=session, ready=ready), \
                    patch.dict(os.environ, XDG_CURRENT_DESKTOP=desktop, XDG_SESSION_TYPE=session,
                               XDG_SESSION_DESKTOP="", DESKTOP_SESSION=""):
                host = Mock(return_value=ready)
                self.assertIs(tray.use_plasma_context_signal(version, platform, host), expected)
                if (version, platform, desktop, session) == (5, "xcb", "KDE", "x11"):
                    host.assert_called_once_with()
                else:
                    host.assert_not_called()

    def test_status_notifier_requires_both_owners_and_a_registered_host(self):
        bus, message = Mock(), Mock()
        message.MessageType = SimpleNamespace(ReplyMessage=2)
        request = message.createMethodCall.return_value
        reply = bus.call.return_value
        reply.type.return_value = 2
        api = bus.interface.return_value
        watcher, shell = "org.kde.StatusNotifierWatcher", "org.kde.plasmashell"

        def service_owner(name):
            value = owners.get(name, "")
            return SimpleNamespace(value=lambda: value, isValid=lambda: bool(value))

        api.serviceOwner.side_effect = service_owner
        owners = {watcher: ":1.10", shell: ":1.11"}
        reply.arguments.return_value = [SimpleNamespace(variant=lambda: True)]
        self.assertTrue(tray.plasma_notifier_host_ready(bus, message, "block"))
        message.createMethodCall.assert_called_once_with(
            ":1.10", "/StatusNotifierWatcher", "org.freedesktop.DBus.Properties", "Get")
        request.setArguments.assert_called_once_with([watcher, "IsStatusNotifierHostRegistered"])
        bus.call.assert_called_once_with(request, "block", 500)

        for missing in (watcher, shell):
            with self.subTest(missing=missing):
                owner = owners.pop(missing)
                bus.call.reset_mock()
                self.assertFalse(tray.plasma_notifier_host_ready(bus, message, "block"))
                bus.call.assert_not_called()
                owners[missing] = owner
        for unsupported in ([False], ["true"], [], [True, False]):
            with self.subTest(reply=unsupported):
                reply.arguments.return_value = unsupported
                self.assertFalse(tray.plasma_notifier_host_ready(bus, message, "block"))
        reply.arguments.return_value = [True]
        reply.type.return_value = 3
        self.assertFalse(tray.plasma_notifier_host_ready(bus, message, "block"))

    def test_symbolic_art_uses_checkout_then_installed_extension(self):
        with tempfile.TemporaryDirectory() as temporary:
            project = Path(temporary) / "checkout"
            installed = Path(temporary) / "installed"
            source = project / "extension" / "lay@radislabus-star.github.io"
            filename = "lay-settings-symbolic.svg"
            for root, content in ((source, b"checkout"), (installed, b"installed")):
                (root / "icons").mkdir(parents=True)
                (root / "icons" / filename).write_bytes(content)
            with patch.object(tray, "PROJECT_DIR", project), \
                    patch.object(tray, "INSTALLED_SETTINGS_JS", installed / "settings.js"):
                self.assertEqual(tray.symbolic_icon_source("settings"), b"checkout")
                (source / "icons" / filename).unlink()
                self.assertEqual(tray.symbolic_icon_source("settings"), b"installed")
                self.assertEqual(tray.symbolic_icon_source("no-such-icon"), b"")

    def test_qt_menu_and_panel_in_both_palettes(self):
        bindings = [name for name in ("PyQt6", "PyQt5") if importlib.util.find_spec(name)]
        if not bindings or not shutil.which("dbus-run-session"):
            self.skipTest("requires PyQt and a private D-Bus session")
        for binding in bindings:
            with self.subTest(binding=binding), tempfile.TemporaryDirectory(prefix="lay-tray-visual-") as temporary:
                env = dict(os.environ, HOME=temporary, XDG_RUNTIME_DIR=temporary,
                           QT_QPA_PLATFORM="offscreen", QT_QPA_PLATFORMTHEME="", QT_SCALE_FACTOR="1")
                env.pop("QT_SCREEN_SCALE_FACTORS", None)
                run = subprocess.run(["dbus-run-session", "--", sys.executable, "-B", str(Path(__file__).resolve()),
                                      "--qt-visual", binding], env=env, text=True, capture_output=True, timeout=30)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def _exercise_visuals(self, binding):
        if binding == "PyQt5":
            from PyQt5 import QtCore, QtDBus, QtGui, QtWidgets
        else:
            from PyQt6 import QtCore, QtDBus, QtGui, QtWidgets

        app = QtWidgets.QApplication(["lay-tray-visual"])
        active = [True]
        auto_update_enabled = [False]
        failures = []
        screenshot_dir = os.environ.get("LAY_TEST_TRAY_SCREENSHOTS")
        groups = [
            ["Установлено lay 1.0.177"],
            ["Lay включён", "Полный перезапуск Lay", "Демон Lay"],
            ["Переключить раскладку RU / EN", "Режим ввода: Быстрый ввод"],
            ["Помощь при наборе", "Подсказки Lay при открытом списке поиска Chrome",
             "Автозамена", "Автопереворот по фрагментам"],
            ["Настройки", "Проверить обновления", "Автообновление", "Диагностика"],
        ]

        def verify_icons(menu):
            for action in menu.actions():
                if not action.isSeparator():
                    self.assertFalse(action.icon().isNull(), action.text())
                if action.menu() is not None:
                    self.assertIs(action.menu().style(), menu.style())
                    verify_icons(action.menu())

        def auto_update(command):
            if command != "--auto-status":
                auto_update_enabled[0] = command == "--auto-enable"
            return auto_update_enabled[0], ""

        def verify_toggle(menu):
            switch = next(item for item in menu.actions() if item.text() == "Автообновление")
            menu.setActiveAction(switch)
            key = getattr(QtCore.Qt, "Key", QtCore.Qt).Key_Space
            modifier = getattr(QtCore.Qt, "KeyboardModifier", QtCore.Qt).NoModifier
            event_type = getattr(QtCore.QEvent, "Type", QtCore.QEvent).KeyPress
            for checked in (True, False):
                app.sendEvent(menu, QtGui.QKeyEvent(event_type, key, modifier))
                self.assertTrue(menu.isVisible())
                self.assertIs(switch.isChecked(), checked)
                self.assertIs(auto_update_enabled[0], checked)

        def copy_menu(source, parent=None, drop_separators=False):
            projected = QtWidgets.QMenu(parent)
            for action in source.actions():
                if action.isSeparator():
                    if not drop_separators:
                        projected.addSeparator()
                elif action.menu() is not None:
                    submenu = copy_menu(action.menu(), projected)
                    submenu.setTitle(action.text())
                    submenu.setIcon(action.icon())
                    projected.addMenu(submenu)
                else:
                    proxy = type(action)(action.icon(), action.text(), projected)
                    proxy.setCheckable(action.isCheckable())
                    proxy.setChecked(action.isChecked())
                    proxy.setEnabled(action.isEnabled())
                    proxy.triggered.connect(lambda _checked, original=action: original.trigger())
                    action.toggled.connect(proxy.setChecked)
                    projected.addAction(proxy)
            return projected

        def verify_projection(source, background):
            other_menu = copy_menu(source, drop_separators=True)
            projection = copy_menu(source)
            area = app.primaryScreen().availableGeometry()
            for menu in (other_menu, projection):
                menu.popup(area.bottomRight())
                app.processEvents()
                self.assertTrue(menu.isVisible())
                if menu is other_menu:
                    self.assertIsNot(menu.style(), source.style())
                else:
                    self.assertIs(menu.style(), source.style())
                    self.assertEqual(menu.property("layVersionTitle"), source.actions()[0].text())
                    self.assertEqual(menu.size(), source.sizeHint())
                    self.assertTrue(area.contains(menu.geometry()))
                    self.assertEqual(menu.grab().toImage().pixelColor(4, 4), QtGui.QColor(background))
                    verify_toggle(menu)
                    mode = next(action.menu() for action in menu.actions() if action.text().startswith("Режим ввода:"))
                    mode.popup(area.bottomRight())
                    app.processEvents()
                    self.assertTrue(mode.isVisible())
                    self.assertIs(mode.style(), source.style())
                    self.assertEqual(mode.property("layExclusiveActions"), ["Быстрый ввод", "IME-подсказки"])
                    self.assertEqual(mode.size(), mode.sizeHint())
                    self.assertTrue(area.contains(mode.geometry()))
                    # The platform copy omits QActionGroup. Exercise native
                    # dismissal without running the live mode-switch command.
                    target = mode.actions()[1]
                    self.assertIsNone(target.actionGroup())
                    target.triggered.disconnect()
                    chosen = []
                    target.triggered.connect(lambda _checked: chosen.append(target.text()))
                    qt = QtCore.Qt
                    kind = QtCore.QEvent.Type
                    modifier = qt.KeyboardModifier.NoModifier
                    for activation in ("Enter", "click"):
                        if not mode.isVisible():
                            mode.popup(area.bottomRight())
                            app.processEvents()
                        mode.setActiveAction(target)
                        if activation == "Enter":
                            app.sendEvent(mode, QtGui.QKeyEvent(kind.KeyPress, qt.Key.Key_Return, modifier))
                        else:
                            point = mode.actionGeometry(target).center()
                            button = qt.MouseButton.LeftButton
                            for event, down in ((kind.MouseButtonPress, button),
                                                (kind.MouseButtonRelease, qt.MouseButton.NoButton)):
                                app.sendEvent(mode, QtGui.QMouseEvent(
                                    event, QtCore.QPointF(point), QtCore.QPointF(mode.mapToGlobal(point)),
                                    button, down, modifier))
                        app.processEvents()
                        self.assertFalse(mode.isVisible(), activation)
                        self.assertEqual(chosen, [target.text()], activation)
                        chosen.clear()
                menu.close()

        def exercise():
            try:
                (system_tray,) = app.findChildren(QtWidgets.QSystemTrayIcon)
                menu = system_tray.contextMenu()
                self.assertIsInstance(menu, QtWidgets.QMenu)
                trigger = getattr(QtWidgets.QSystemTrayIcon, "ActivationReason", QtWidgets.QSystemTrayIcon).Trigger
                window = getattr(QtGui.QPalette, "ColorRole", QtGui.QPalette).Window
                self.assertIsNot(QtWidgets.QMessageBox().style(), menu.style())
                for dark, background in ((False, "#F9F9F6"), (True, "#0A1D34")):
                    palette = app.palette()
                    palette.setColor(window, QtGui.QColor(background))
                    app.setPalette(palette)
                    states = {size: set() for size in (16, 22, 32, 48)}
                    for daemon_state in (True, False, None):
                        active[0] = daemon_state
                        system_tray.activated.emit(trigger)
                        app.processEvents()
                        self.assertTrue(menu.isVisible())
                        self.assertLess(menu.sizeHint().height(), 680)
                        rows = [[]]
                        for item in menu.actions():
                            if item.isSeparator():
                                rows.append([])
                            else:
                                rows[-1].append(item.text())
                        self.assertEqual(rows, groups)
                        settings = next(item for item in menu.actions() if item.text() == "Настройки")
                        with patch.object(tray, "open_settings") as launch:
                            process = Mock()
                            process.poll.return_value = 0
                            launch.return_value = process, io.BytesIO()
                            settings.trigger()
                            launch.assert_called_once_with()
                        enable = next(item for item in menu.actions() if item.text() == "Lay включён")
                        self.assertTrue(enable.isCheckable())
                        self.assertIs(enable.isChecked(), daemon_state is True)
                        self.assertIs(enable.isEnabled(), daemon_state is not None)
                        verify_icons(menu)
                        snapshot = menu.grab().toImage()
                        surface = QtGui.QColor(background)
                        self.assertEqual(snapshot.pixelColor(4, 4), surface)
                        for item in menu.actions():
                            if item.isSeparator():
                                rect = menu.actionGeometry(item)
                                self.assertGreaterEqual(rect.height(), 8)
                                self.assertEqual(snapshot.pixelColor(rect.center()),
                                                 QtGui.QColor(tray.MENU_PALETTES[dark]["rule"]))
                        title = menu.actionGeometry(menu.actions()[0])
                        self.assertTrue(any(snapshot.pixelColor(title.center().x(), y) != surface
                                            for y in range(title.top() + 4, title.bottom() - 3)))
                        if screenshot_dir:
                            name = f"{binding}-{'dark' if dark else 'light'}-{daemon_state}.png"
                            self.assertTrue(snapshot.save(str(Path(screenshot_dir) / name)))
                        icon = system_tray.icon()
                        self.assertEqual({(s.width(), s.height()) for s in icon.availableSizes()},
                                         {(s, s) for s in states})
                        for size, signatures in states.items():
                            image = icon.pixmap(size, size).toImage()
                            self.assertFalse(image.isNull())
                            signatures.add(tuple(image.pixel(x, y) for y in range(size) for x in range(size)))
                            if screenshot_dir and size == 16:
                                self.assertTrue(image.save(str(Path(screenshot_dir) / f"panel-16-{name}")))
                        if daemon_state is True:
                            chrome = next(item for item in menu.actions() if "Chrome" in item.text())
                            rect = menu.actionGeometry(chrome)
                            label_width = menu.fontMetrics().horizontalAdvance(chrome.text())
                            self.assertGreaterEqual(rect.width() - 42 - label_width - 42, 14)
                            verify_toggle(menu)
                        menu.close()
                    self.assertTrue(all(len(signatures) == 3 for signatures in states.values()))
                    if binding == "PyQt6":
                        verify_projection(menu, background)
            except BaseException as error:
                failures.append(error)
            finally:
                for widget in app.topLevelWidgets():
                    widget.close()
                app.quit()

        def release_source_menu():
            from PyQt6 import sip
            # close() only hides the source menu. Release its submenus
            # and actions before QApplication starts tearing down Qt.
            (icon,) = app.findChildren(QtWidgets.QSystemTrayIcon)
            menu = icon.contextMenu()
            self.assertIsInstance(menu, QtWidgets.QMenu)
            icon.setContextMenu(None)
            actions = menu.findChildren(QtGui.QAction)
            menu.deleteLater()
            QtCore.QCoreApplication.sendPostedEvents(menu, QtCore.QEvent.Type.DeferredDelete)
            self.assertTrue(sip.isdeleted(menu), "source menu survived visual teardown")
            self.assertTrue(actions)
            self.assertTrue(all(sip.isdeleted(action) for action in actions))

        no_qt6 = {"PyQt6": None} if binding == "PyQt5" else {}
        with patch.dict(sys.modules, no_qt6), \
                patch.object(QtWidgets, "QApplication", return_value=app), \
                patch.object(QtWidgets.QSystemTrayIcon, "show"), \
                patch.object(tray, "acquire_single_instance_lock", return_value=object()), \
                patch.object(tray, "load_config", return_value=tray.DEFAULTS.copy()), \
                patch.object(tray, "daemon_active", side_effect=lambda: active[0]), \
                patch.object(tray, "auto_update_control", side_effect=auto_update), \
                patch.object(tray, "lay_version", return_value="lay 1.0.177"), \
                patch.object(tray, "load_recent_actions", return_value=[]), \
                patch.object(tray, "temporary_session", return_value=False), \
                patch.object(sys, "argv", ["lay-kde-tray"]):
            QtCore.QTimer.singleShot(0, exercise)
            self.assertEqual(tray.main(), 0)
            try:
                if binding == "PyQt6":
                    release_source_menu()
            finally:
                # Keep the first visual failure visible if cleanup fails too.
                if failures:
                    raise failures[0]
        self.assertIs(sys.modules.get(binding + ".QtDBus"), QtDBus, "QtDBus lost after tray.main")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--qt-visual":
        TrayVisuals("_exercise_visuals")._exercise_visuals(sys.argv[2])
    else:
        unittest.main()
