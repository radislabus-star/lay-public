"""Layout list and session repair independently of the input dispatcher."""
import os
import subprocess
import sys
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from scripts.compat import lay_kde_layouts as setup


class LayoutSetup(unittest.TestCase):
    def test_existing_ru_is_not_replaced_or_reordered(self):
        self.assertEqual(setup.plan(["ru"], ["phonetic"], ["ru"]),
                         (["ru", "us"], ["phonetic", ""]))

    def test_fresh_session_preserves_current_keyboards(self):
        self.assertEqual(setup.plan([], [], ["de", "us"]),
                         (["de", "us", "ru"], ["", "", ""]))

    def test_keep_non_lay_variants_and_add_only_missing_language(self):
        self.assertEqual(setup.plan(["de", "us"], ["nodeadkeys"], ["us"]),
                         (["de", "us", "ru"], ["nodeadkeys", "", ""]))

    def test_dont_drop_a_live_keyboard_missing_in_config(self):
        self.assertEqual(setup.plan(["us"], [], ["fr"]), (["us", "fr", "ru"], ["", "", ""]))

    def test_no_destructive_repair_when_ambiguous_or_full(self):
        for layouts in (["us", "us"], ["ru", "ru"], ["de", "fr", "it"], ["us", ""]):
            with self.subTest(layouts=layouts), self.assertRaises(ValueError):
                setup.plan(layouts, [], ["us"])

    def test_recover_single_group_with_stale_index(self):
        self.assertEqual(setup.selected(["ru"], 1), "ru")
        with self.assertRaises(ValueError):
            setup.selected(["us", "ru"], 2)

    def test_other_desktop_never_touches_kde_or_ibus(self):
        with patch.dict(os.environ, {"XDG_CURRENT_DESKTOP": "ubuntu:GNOME",
                                     "DESKTOP_SESSION": "plasma"}, clear=True), \
                patch.object(setup, "repair") as repair:
            self.assertEqual(setup.main(), 0)
            repair.assert_not_called()

    def test_existing_session_files_not_replaced_on_error(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            orig = folder / "original"
            orig.write_text("[Layout]\nUse=false\n")
            file = folder / "kxkbrc"
            file.symlink_to(orig)
            with self.assertRaises(ValueError):
                setup.write_profile(file, ["us", "ru"], ["", ""], orig.read_bytes(), lambda: True)
            self.assertTrue(file.is_symlink())
            self.assertEqual(orig.read_text(), "[Layout]\nUse=false\n")

    def test_install_and_update_call_same_kde_setup(self):
        script = (Path(__file__).resolve().parents[1] / "install.sh").read_text()
        self.assertIn("lay_kde_layouts.py", script)
        self.assertLess(script.index("lay_kde_layouts.py"), script.rindex('if [ "$UPDATE_EXISTING" = 1 ]'))


class LayoutRepair(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "kxkbrc"
        self.original = b"[Layout]\nUse=true\nLayoutList=ru\nVariantList=phonetic\n"
        self.path.write_bytes(self.original)
        self.bus = Mock()
        self.bus.call_sync.side_effect = self.call
        self.bus.emit_signal.side_effect = self.reload
        self.live, self.current = ["ru"], 0
        self.busy = False
        self.switches = []

    def call(self, service, obj, interface, method, args, *_):
        if method == "setLayout":
            self.current, = args.unpack()
            self.switches.append(self.current)
        reply = Mock()
        reply.unpack.return_value = ({"NameHasOwner": True, "OwnsActiveText": self.busy,
            "getLayoutsList": [(name, name, "") for name in self.live],
            "getLayout": self.current, "setLayout": True}[method],)
        return reply

    def reload(self, *args):
        self.live = setup.read_profile(self.path)[1]
        self.current = 0

    def test_user_change_during_read_wins_over_the_plan(self):
        newer = b"[Layout]\nUse=true\nLayoutList=de,ru,us\n"
        read = setup.read_profile

        def edit(path):
            profile = read(path)
            if path == self.path:
                path.write_bytes(newer)
            return profile

        with patch.object(setup, "read_profile", side_effect=edit):
            self.assertEqual(setup.repair(self.bus, self.path), 75)
        self.assertEqual(self.path.read_bytes(), newer)
        self.bus.emit_signal.assert_not_called()

    def test_recheck_text_and_live_groups_after_staging_before_commit(self):
        invoke = setup.config_command
        for change in ("typing", "group-list", "language"):
            self.live, self.current, self.busy = ["ru", "de"], 0, False

            def concurrent(op, path, key, *args):
                result = invoke(op, path, key, *args)
                if op == "write":
                    if change == "typing":
                        self.busy = True
                    elif change == "group-list":
                        self.live = ["ru", "fr"]
                    else:
                        self.current = 1
                return result

            with self.subTest(change=change), patch.object(setup, "config_command", side_effect=concurrent):
                self.assertEqual(setup.repair(self.bus, self.path), 75)
                self.assertEqual(self.path.read_bytes(), self.original)
                self.bus.emit_signal.assert_not_called()

    def test_restore_pair_without_rewriting_profile_or_changing_language(self):
        self.path.write_bytes(b"[Layout]\nUse=true\nLayoutList=us,ru\n")
        original = self.path.stat().st_mtime_ns
        self.busy = True
        self.assertEqual(setup.repair(self.bus, self.path, restore_only=True), 75)
        self.bus.emit_signal.assert_not_called()
        self.busy = False
        self.assertEqual(setup.repair(self.bus, self.path, restore_only=True), 0)
        self.assertEqual(self.live, ["us", "ru"])
        self.assertEqual(self.switches, [1])
        self.assertEqual(self.path.stat().st_mtime_ns, original)

    def test_new_word_during_reload_keeps_its_language_without_delayed_switch(self):
        self.path.write_bytes(b"[Layout]\nUse=true\nLayoutList=us,ru\n")

        def start_word(*args):
            self.reload()
            self.busy = True

        self.bus.emit_signal.side_effect = start_word
        with self.assertRaisesRegex(ValueError, "начался ввод"):
            setup.repair(self.bus, self.path, restore_only=True)
        self.assertEqual(self.live, ["us", "ru"])
        self.assertEqual(self.switches, [])
        self.busy = False
        self.assertEqual(setup.repair(self.bus, self.path, restore_only=True), 0)
        self.assertEqual(self.switches, [])

    def test_observer_respects_deliberate_removal_of_language(self):
        self.assertEqual(setup.repair(self.bus, self.path, restore_only=True), 0)
        self.bus.emit_signal.assert_not_called()
        self.assertEqual(self.path.read_bytes(), self.original)

    def test_repair_from_english_keeps_language_and_adds_russian(self):
        self.path.write_bytes(b"[Layout]\nUse=true\nLayoutList=us\n")
        self.live = ["us"]
        self.assertEqual(setup.repair(self.bus, self.path), 0)
        self.assertEqual(setup.read_profile(self.path), (True, ["us", "ru"], ["", ""]))
        self.assertEqual(self.live, ["us", "ru"])
        self.assertEqual(self.switches, [])


class LayoutInstall(unittest.TestCase):
    def test_missing_layout_data_uses_the_desktop_package_manager(self):
        installer = Path(__file__).resolve().parents[1] / "install.sh"
        for manager, package in (("apt", "xkb-data"), ("pacman", "xkeyboard-config"),
                                 ("dnf", "xkeyboard-config"), ("rpm-ostree", "xkeyboard-config"),
                                 ("yum", "xkeyboard-config"), ("none", "")):
            with self.subTest(manager=manager):
                result = subprocess.check_output(
                    ["bash", str(installer), "--check-platform"], text=True,
                    env=dict(os.environ, LAY_PACKAGE_MANAGER_OVERRIDE=manager), timeout=10)
                self.assertIn(f"kde_layout_data={package}", result.splitlines())

    def test_update_dispatches_only_for_plasma(self):
        from tests.test_auto_update import UpdateInstallTests

        case = UpdateInstallTests()
        self.addCleanup(case.doCleanups)
        case.setUp()
        marker = case.home / "layout-checked"
        helper = case.source / "scripts/compat/lay_kde_layouts.py"
        helper.parent.mkdir(parents=True, exist_ok=True)
        helper.write_text('from pathlib import Path\n(Path.home() / "layout-checked").touch()\n')
        for desktop in ("ubuntu:GNOME", "KDE"):
            with self.subTest(desktop=desktop):
                case.env["XDG_CURRENT_DESKTOP"] = desktop
                result = case.install()
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertEqual(marker.exists(), desktop == "KDE")


@unittest.skipUnless(os.environ.get("DISPLAY") or os.environ.get("QT_QPA_PLATFORM") == "offscreen",
                     "requires isolated graphical session")
class LayoutWatchTests(unittest.TestCase):
    def test_long_active_word_does_not_consume_last_retry(self):
        # The daemon menu fixture also owns a QApplication. A second one can
        # crash SIP during garbage collection, even in a later unrelated test.
        run = subprocess.run(
            [sys.executable, "-c",
             "from tests.test_kde_layout_setup import LayoutWatchTests; "
             "LayoutWatchTests('_exercise_watch')._exercise_watch()"],
            cwd=Path(__file__).resolve().parents[1], capture_output=True,
            text=True, timeout=30,
        )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def _exercise_watch(self):
        from tests.test_kde_daemon_control import load_tray
        try:
            from PyQt6 import QtCore, QtWidgets
        except ImportError:
            from PyQt5 import QtCore, QtWidgets
        tray = load_tray()
        app = QtWidgets.QApplication(["lay-layout-watch-test"])
        delays = []

        def exercise():
            try:
                watch = next(obj for obj in app.children() if type(obj).__name__ == "LayoutWatch")
                for _ in range(8):
                    watch.timer.stop()
                    watch.finished(75, None)
                    delays.append(watch.timer.remainingTime())
                watch.timer.stop()
                watch.finished(0, None)
                delays.append(watch.timer.remainingTime())
            except Exception:
                delays.append(None)
            finally:
                app.quit()

        with patch.object(QtWidgets, "QApplication", return_value=app), \
                patch.object(tray, "acquire_single_instance_lock", return_value=object()), \
                patch.object(tray, "daemon_active", return_value=True), \
                patch.object(tray, "lay_version", return_value="lay isolated fixture"), \
                patch.object(tray, "auto_update_control", return_value=(False, "")), \
                patch.object(tray, "load_config", return_value=dict(tray.DEFAULTS)), \
                patch.object(tray, "load_recent_actions", return_value=[]), \
                patch.object(sys, "argv", ["lay-kde-tray"]):
            QtCore.QTimer.singleShot(0, exercise)
            self.assertEqual(tray.main(), 0)
        self.assertEqual(len(delays), 9, delays)
        self.assertTrue(all(0 < delay < 32000 for delay in delays[:-1]), delays)
        self.assertEqual(delays[-1], -1)
