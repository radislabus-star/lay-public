"""Profile and loaded-file checks without access to any live session."""
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


def module(file):
    spec = spec_from_file_location(file.stem, file)
    obj = module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj


SCRIPTS = Path(__file__).resolve().parents[1] / "scripts"
tray = module(SCRIPTS / "lay-kde-tray.py")
session = module(SCRIPTS / "lay_session.py")


class ProfileReport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.cfg = self.root / "profile.json"
        setting = patch.object(tray, "CONFIG_PATH", self.cfg)
        setting.start()
        self.addCleanup(setting.stop)

    def test_change_keeps_relative_profile_link(self):
        real = self.root / "profiles" / "work.json"
        real.parent.mkdir()
        real.write_text('{"tag":7}')
        self.cfg.symlink_to("profiles/work.json")
        tray.save_config({**tray.read_settings(), "typing_assist": True})
        self.assertTrue(self.cfg.is_symlink())
        self.assertEqual(json.loads(real.read_text()), {"tag": 7, "typing_assist": True})
        real.unlink()
        with self.assertRaises(OSError):
            tray.save_config({"typing_assist": False})
        self.assertTrue(self.cfg.is_symlink())
        self.assertFalse(real.exists())

    def test_edited_target_never_follows_a_profile_change(self):
        old = self.root / "old.json"
        new = self.root / "next.json"
        old.write_text('{"tag":1}')
        new.write_text('{"tag":2}')
        self.cfg.symlink_to(old)
        source = self.cfg.resolve()
        profile = tray.read_settings()
        self.cfg.unlink()
        self.cfg.symlink_to(new)
        with self.assertRaises(OSError):
            tray.save_config({**profile, "auto_replace": True}, source)
        self.assertEqual(new.read_text(), '{"tag":2}')
        self.assertEqual(old.read_text(), '{"tag":1}')
        self.assertEqual(self.cfg.resolve(), new)

    def test_status_uses_menu_projection_and_reports_broken_links(self):
        with patch.object(tray, "daemon_active", return_value=True), \
                patch.object(tray, "lay_version", return_value="lay 1.0.158"), \
                patch.object(tray, "run_cmd", side_effect=FileNotFoundError):
            for raw in [" iBUS \n", "legacy", "input-method"]:
                self.cfg.write_text(json.dumps({"text_backend": raw}))
                lines = tray.status_text().splitlines()
                self.assertIn("режим_ввода=" + tray.load_config()["text_backend"], lines)
            self.cfg.unlink()
            self.cfg.symlink_to("missing")
            self.assertIn("ошибка", tray.status_text().lower())
            self.assertTrue(self.cfg.is_symlink())

    def test_invalid_switch_must_not_look_enabled(self):
        for value in ('"false"', '[]', '1', 'null'):
            with self.subTest(value=value):
                original = '{"typing_assist":' + value + '}'
                self.cfg.write_text(original)
                self.assertIs(tray.load_config()["typing_assist"], False)
                with self.assertRaises(ValueError):
                    tray.read_settings()
                self.assertEqual(self.cfg.read_text(), original)

    def test_preference_matches_rust_without_rewriting_source(self):
        for raw, expected in (("  IBus ", "ime"), ("INPUT-METHOD", "ime"),
                              (" Auto\n", "ime"), ("\x85IME\xa0", "ime"), ("uinput", "uinput"),
                              ("\x1cime", "uinput"), ("ime\x1d", "uinput"), ("\x1eauto", "uinput"),
                              ("IBUS\x1f", "uinput"), ("\ufeffime", "uinput"), ("legacy", "uinput")):
            with self.subTest(raw=raw):
                self.cfg.write_text(json.dumps({"text_backend": raw}))
                self.assertEqual(tray.load_config()["text_backend"], expected)
                self.assertEqual(tray.read_settings()["text_backend"], raw)

    def test_broken_profile_is_reported_instead_of_healthy_defaults(self):
        self.cfg.write_text("{bad")
        with patch.object(tray, "daemon_active", return_value=True), \
                patch.object(tray, "lay_version", return_value="lay 1.0.158"), \
                patch.object(tray, "run_cmd", side_effect=FileNotFoundError):
            text = tray.status_text()
            self.assertIn("ошибка", text.lower())
            self.assertNotIn("автозамена=False", text)

    def test_nesting_limit_does_not_break_menu_construction(self):
        self.cfg.write_text("{}")
        with patch.object(tray.json, "loads", side_effect=RecursionError("nested input")):
            self.assertEqual(tray.load_config(), tray.DEFAULTS)
            with self.assertRaises(ValueError):
                tray.read_settings()
        with patch.object(tray.json, "dumps", side_effect=RecursionError("nested output")):
            with self.assertRaises(ValueError):
                tray.save_config({})
        self.assertEqual(self.cfg.read_text(), "{}")

    def test_invalid_version_output_cannot_be_a_tray_title(self):
        for text in ("lay-ibus-engine \n", "lay-ibus-engine 1.2.3\nother",
                     "lay-ibus-engine missing", "lay-ibus-engine 1.2.3\x00junk"):
            with patch.object(tray, "run_cmd", return_value=subprocess.CompletedProcess([], 0, text)):
                self.assertIn("недоступен", tray.lay_version())
        with patch.object(tray, "run_cmd", return_value=subprocess.CompletedProcess(
                [], 0, "lay-ibus-engine 1.0.158\n")):
            self.assertEqual(tray.lay_version(), "lay 1.0.158")

    def test_menu_preserves_literal_ampersand_in_user_text(self):
        label = tray.recent_action_label({"kind": "layout-replay", "from": "a&b", "to": "c&d"})
        self.assertIn("a&&b → c&&d", label)

    def test_command_never_selects_another_profile_on_the_same_desktop(self):
        env = dict(HOME=str(self.root), DISPLAY=":77", DBUS_SESSION_BUS_ADDRESS="unix:path=/dummy")
        proc = self.root / "81"
        proc.mkdir()
        launcher = self.root / ".local/bin/lay-kde-tray"
        launcher.parent.mkdir(parents=True)
        launcher.touch()
        (proc / "cmdline").write_bytes(b"python3\0" + os.fsencode(launcher) + b"\0")

        def fixture(path):
            return self.root if path == "/proc" else Path(path)

        fixture.home = lambda: self.root
        for action in ("list", "stop", "stop-tray"):
            exe = "python3" if action == "stop-tray" else "lay-ibus-engine"
            with self.subTest(action=action), patch.dict(os.environ, env, clear=True), \
                    patch.object(session, "Path", fixture), patch.object(os, "readlink", return_value="/unit/" + exe), \
                    patch.object(os, "pidfd_open", return_value=57), patch.object(os, "close") as close, \
                    patch.object(session.signal, "pidfd_send_signal") as signal, \
                    patch.object(session.select, "poll") as poll, patch("builtins.print") as announce:
                poll.return_value.poll.return_value = [(57, 1)]
                for profile in ("/other.json", ""):
                    peer = dict(env, DISPLAY=":77.0", LAY_CONFIG_PATH=profile)
                    with patch.object(session, "process_environment", return_value=peer):
                        with self.assertRaisesRegex(SystemExit, "профил"):
                            session.session_processes(action, ["81"])
                signal.assert_not_called()
                announce.assert_not_called()
                self.assertEqual(close.call_count, 2)

    def test_td622_unreadable_candidate_does_not_count_as_absent(self):
        (self.root / "86").mkdir()
        for action in ("list", "stop"):
            for reason in ("executable", "environment"):
                with self.subTest(action=action, reason=reason), \
                        patch.object(session, "Path", lambda path: self.root if path == "/proc" else Path(path)), \
                        patch.object(os, "readlink", return_value="/unit/lay-ibus-engine",
                                     side_effect=PermissionError() if reason == "executable" else None), \
                        patch.object(os, "pidfd_open", return_value=57), patch.object(os, "close") as close, \
                        patch.object(session, "process_environment", side_effect=PermissionError()), \
                        patch.object(session.signal, "pidfd_send_signal") as signal, patch("builtins.print") as announce:
                    with self.assertRaises(SystemExit) as failure:
                        session.session_processes(action, ["86"])
                    self.assertTrue(failure.exception.code)
                    close.assert_called_once_with(57)
                    signal.assert_not_called()
                    announce.assert_not_called()
        with patch.object(os, "pidfd_open", side_effect=ProcessLookupError()):
            session.session_processes("list", ["86"])

    def test_commands_accept_the_same_profile_only_on_the_selected_desktop(self):
        default = str(self.root / ".config/lay/config.json")
        env = dict(HOME=str(self.root), DISPLAY=":77", DBUS_SESSION_BUS_ADDRESS="unix:path=/dummy")
        (self.root / "81").mkdir()
        for active, matching in (({}, default), ({"LAY_CONFIG_PATH": "/custom"}, "/custom")):
            with self.subTest(profile=matching), patch.dict(os.environ, {**env, **active}, clear=True), \
                    patch.object(session, "Path", lambda path: self.root if path == "/proc" else Path(path)), \
                    patch.object(os, "readlink", return_value="/unit/lay-ibus-engine"), \
                    patch.object(os, "pidfd_open", return_value=57), patch.object(os, "close"), \
                    patch.object(session.signal, "pidfd_send_signal") as signal, patch("builtins.print") as announce:
                peer = dict(env, LAY_CONFIG_PATH=matching)
                with patch.object(session, "process_environment", return_value=dict(peer, DISPLAY=":78")):
                    session.session_processes("stop", ["81"])
                    signal.assert_not_called()
                with patch.object(session, "process_environment", return_value=dict(peer, DISPLAY=":77.0")):
                    session.session_processes("list", ["81"])
                    announce.assert_called_once_with(81)
                    session.session_processes("stop", ["81"])
                    signal.assert_called_once_with(57, session.signal.SIGTERM)


    def test_session_readback_compares_loaded_files_without_touching_peers(self):
        here = {"DISPLAY": ":10", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/private"}
        other = dict(here, DISPLAY=":0")
        procs = self.root / "proc"
        installed = self.root / "bin"
        installed.mkdir()

        def create(pid, name, env, actual):
            proc = procs / str(pid)
            proc.mkdir(parents=True)
            file = installed / name
            file.touch()
            if not actual:
                file = proc / name
                file.touch()
            (proc / "exe").symlink_to(file)
            (proc / "comm").write_text(name + "\n")
            (proc / "environ").write_bytes(b"".join(
                f"{k}={v}\0".encode() for k, v in env.items()))

        create(21, "lay-daemon", other, True)
        create(31, "lay-ibus-engine", here, True)
        create(42, "lay-daemon", dict(here, DISPLAY=":10.0"), False)
        with patch.dict(os.environ, here, clear=True), \
                patch.object(session.signal, "pidfd_send_signal", side_effect=AssertionError):
            self.assertEqual(session.loaded_files(procs, installed),
                             {"lay-daemon": ["другой файл"], "lay-ibus-engine": ["установленный файл"]})
            (procs / "42" / "exe").unlink()
            self.assertFalse(session.loaded_files(procs, installed)["lay-daemon"])
            create(43, "lay-daemon", here, True)
            self.assertEqual(session.loaded_files(procs, installed)["lay-daemon"], ["установленный файл"])
            with patch.dict(os.environ, {"LAY_CONFIG_PATH": "/session/active.json"}):
                observed = session.loaded_files(procs, installed)
                self.assertIn("другой профиль", observed["lay-ibus-engine"][0])
                self.assertIn("установленный файл", observed["lay-ibus-engine"][0])
                self.assertNotIn("/session/", str(observed))


if __name__ == "__main__":
    unittest.main()
