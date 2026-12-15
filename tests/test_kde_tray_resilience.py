"""KDE tray failure controls. Never contact an active session bus."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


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
            launch.return_value.wait.return_value = 1
            self.assertFalse(tray.open_settings())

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
            self.assertFalse(tray.open_settings())
            start.assert_not_called()


if __name__ == "__main__":
    unittest.main()
