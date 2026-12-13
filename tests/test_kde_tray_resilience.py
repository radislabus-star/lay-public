"""KDE tray failure controls. Never contact an active session bus."""
import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("tray_fixture", ROOT / "scripts/lay-kde-tray.py")
tray = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(tray)


class TrayActions(unittest.TestCase):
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
