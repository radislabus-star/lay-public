"""Exercise install/remove in a disposable user profile, without desktop input."""
import hashlib
import io
import json
import importlib.util
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/lay-ime-client-setup.py"
DESKTOP = '[Desktop Entry]\nType=Application\nName=Kitty\nExec=kitty --title "my terminal"\nIcon=kitty\n'


class ClientSetupTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.home = Path(self.temp.name)
        self.data = self.home / "user data"
        self.config = self.home / "config"
        self.system = self.home / "system share"
        tools = self.home / "tools"
        tools.mkdir()
        (tools / "python3").symlink_to(sys.executable)
        (tools / "sh").symlink_to("/bin/sh")
        self.env = dict(os.environ, HOME=str(self.home),
                        XDG_CONFIG_HOME=str(self.config),
                        XDG_DATA_HOME=str(self.data), XDG_DATA_DIRS=str(self.system),
                        PATH=str(tools))
        self.env.pop("GLFW_IM_MODULE", None)
        for key in ("GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS"):
            self.env.pop(key, None)
        self.source = self.system / "applications/kitty.desktop"
        self.source.parent.mkdir(parents=True)
        self.source.write_text(DESKTOP)
        self.desktop = self.data / "applications/kitty.desktop"

    def run_setup(self, *args, ok=True):
        result = subprocess.run(["python3", str(SCRIPT), *args], env=self.env,
                                text=True, capture_output=True)
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return result

    def command_fixture(self, existing_link=False):
        binary = self.home / "Kitty's install" / "kitty"
        binary.parent.mkdir()
        binary.write_text('#!/usr/bin/python3\nimport json,os,sys\n'
                          'print(json.dumps([os.getenv("GLFW_IM_MODULE"),sys.argv[1:]]))\n')
        binary.chmod(0o755)
        command = self.home / ".local/bin/kitty"
        command.parent.mkdir(parents=True)
        if existing_link:
            command.symlink_to(os.path.relpath(binary, command.parent))
        self.env["PATH"] = os.pathsep.join((str(command.parent), str(binary.parent), self.env["PATH"]))
        return command, binary

    def test_owned_kitty_command_after_package_move(self):
        command, old = self.command_fixture()
        self.run_setup()
        original = command.read_bytes()
        new = self.home / "other package" / "kitty"
        new.parent.mkdir()
        old.rename(new)
        self.run_setup(ok=False)
        self.assertEqual(command.read_bytes(), original)
        alias = self.home / "other bin"
        alias.mkdir()
        (alias / "kitty").symlink_to(command)
        self.env["PATH"] += os.pathsep + str(alias) + os.pathsep + str(new.parent)
        self.run_setup()
        result = subprocess.run([command, "--title", "туда и обратно"], env=self.env,
                                text=True, capture_output=True, check=True, timeout=3)
        self.assertEqual(json.loads(result.stdout), ["ibus", ["--title", "туда и обратно"]])
        self.assertTrue(json.loads(self.run_setup('--json').stdout)["kitty_command_configured"])
        self.run_setup("--remove")
        self.assertFalse(command.exists())
        self.assertTrue(new.is_file())

    def test_moved_package_updates_only_its_original_absolute_launcher(self):
        self.check_moved_package("")

    def test_moved_package_updates_absolute_try_exec(self):
        self.check_moved_package("TryExec={}\n")

    def test_remove_immediately_after_package_move(self):
        self.check_moved_package("", remove_only=True)

    def test_remove_immediately_after_try_exec_move(self):
        self.check_moved_package("TryExec={}\n", remove_only=True)

    def check_moved_package(self, extra, *, remove_only=False):
        command, old = self.command_fixture()
        new = self.home / "other package" / "kitty"
        new.parent.mkdir()
        self.env["PATH"] += os.pathsep + str(new.parent)
        original = DESKTOP.replace("Exec=kitty", f'Exec="{old}"') + extra.format(old)
        self.source.write_text(original)
        self.run_setup()
        old.rename(new)
        self.source.write_text(original.replace(str(old), str(new)))
        if remove_only:
            self.run_setup("--remove")
            self.assertFalse(self.desktop.exists())
            self.assertFalse(command.exists())
            self.assertTrue(new.is_file())
            self.assertEqual(self.source.read_text(), original.replace(str(old), str(new)))
            return
        self.assertFalse(json.loads(self.run_setup('--json').stdout)["kitty_launcher_configured"])
        self.run_setup()
        report = json.loads(self.run_setup('--json').stdout)
        self.assertTrue(report["kitty_launcher_configured"] and report["kitty_command_configured"])
        argv = next(line[5:] for line in self.desktop.read_text().splitlines() if line.startswith("Exec="))
        result = subprocess.run(shlex.split(argv), env=self.env, text=True,
                                capture_output=True, check=True, timeout=3)
        self.assertEqual(json.loads(result.stdout), ["ibus", ["--title", "my terminal"]])
        self.run_setup("--remove")
        self.assertFalse(self.desktop.exists())
        self.assertFalse(command.exists())

    def test_moved_package_does_not_replace_custom_arguments(self):
        command, old = self.command_fixture()
        new = self.home / "tools" / "kitty"
        self.source.write_text(DESKTOP.replace("Exec=kitty", f'Exec="{old}"'))
        self.run_setup()
        original = command.read_bytes()
        custom = self.desktop.read_text().replace("my terminal", "personal")
        self.desktop.write_text(custom)
        old.rename(new)
        self.source.write_text(self.source.read_text().replace(str(old), str(new)))
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), custom)
        self.assertEqual(command.read_bytes(), original)
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), DESKTOP.replace("Exec=kitty", f'Exec="{old}"')
                         .replace("my terminal", "personal"))

    def test_owned_kitty_command_refuses_new_relative_target(self):
        command, old = self.command_fixture()
        self.run_setup()
        original = command.read_bytes()
        new = self.home / "local folder" / "kitty"
        new.parent.mkdir()
        old.rename(new)
        self.env["PATH"] += os.pathsep + new.parent.name
        result = subprocess.run([sys.executable, str(SCRIPT)], cwd=self.home, env=self.env,
                                text=True, capture_output=True, timeout=3)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("relative", result.stderr)
        self.assertEqual(command.read_bytes(), original)

    def test_lost_target_of_user_link_does_not_authorize_another_package(self):
        command, old = self.command_fixture(existing_link=True)
        self.run_setup()
        original = command.read_bytes()
        old.rename(self.home / 'tools' / 'kitty')
        self.run_setup(ok=False)
        self.assertEqual(command.read_bytes(), original)
        self.run_setup("--remove")
        self.assertTrue(command.is_symlink())
        self.assertEqual(command.resolve(), old)

    def test_package_launcher_not_shadowed_after_removal_with_duplicate_data_root(self):
        self.env["XDG_DATA_DIRS"] = os.pathsep.join((str(self.data), str(self.system)))
        self.run_setup()
        self.run_setup()
        self.run_setup("--remove")
        self.assertFalse(self.desktop.exists())
        self.assertEqual(self.source.read_text(), DESKTOP)
        self.desktop.write_text(DESKTOP)
        self.run_setup()
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), DESKTOP)

    def test_release_regression_private_wrapper_recovers_user_execute_permission(self):
        command, _ = self.command_fixture()
        self.run_setup()
        command.chmod(0o600)
        self.desktop.write_text(self.desktop.read_text() + "TryExec=kitty\n")
        self.env["PATH"] = os.pathsep.join((str(command.parent), str(self.home / 'tools')))
        self.run_setup()
        self.assertEqual(command.stat().st_mode & 0o777, 0o700)
        self.assertTrue(json.loads(self.run_setup('--json').stdout)["kitty_command_configured"])

    def test_release_regression_target_tracks_upgraded_symlink(self):
        command, binary = self.command_fixture(existing_link=True)
        original_link = os.readlink(command)
        old = binary.with_name("kitty-old")
        binary.rename(old)
        binary.symlink_to(old)
        self.run_setup()
        binary.unlink()
        binary.write_text("#!/bin/sh\nprintf '%s' \"$GLFW_IM_MODULE-current\"\n")
        binary.chmod(0o755)
        old.unlink()
        result = subprocess.run([command], env=self.env, text=True, capture_output=True)
        self.assertEqual((result.returncode, result.stdout), (0, "ibus-current"))
        self.run_setup("--remove")
        self.assertEqual(os.readlink(command), original_link)

    def test_release_regression_desktop_hardlink_is_not_detached(self):
        self.desktop.parent.mkdir(parents=True)
        os.link(self.source, self.desktop)
        self.run_setup(ok=False)
        self.assertTrue(self.desktop.samefile(self.source))
        self.assertFalse(self.config.exists())

    def test_release_regression_desktop_preserves_original_line_endings(self):
        self.desktop.parent.mkdir(parents=True)
        original = (DESKTOP.replace("\n", "\r\n") + "# local\n# last").encode()
        self.desktop.write_bytes(original)
        self.run_setup()
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_bytes(), original)

    def test_release_regression_missing_tryexec_suppresses_menu_entry(self):
        self.source.write_text(DESKTOP + "TryExec=/absent/kitty\n")
        self.run_setup(ok=False)
        self.assertFalse(self.desktop.exists())
        self.source.write_text(DESKTOP + "TryExec=sh\n")
        self.run_setup()
        self.desktop.write_text(self.desktop.read_text().replace("TryExec=sh", "TryExec=missing"))
        self.assertFalse(json.loads(self.run_setup("--json").stdout)["kitty_launcher_configured"])

    def test_release_regression_excluded_desktop_not_reported_ready(self):
        self.env["XDG_CURRENT_DESKTOP"] = "KDE"
        for rule in ("NoDisplay=true", "OnlyShowIn=GNOME;", "NotShowIn=KDE;"):
            with self.subTest(rule=rule):
                self.source.write_text(DESKTOP + rule + "\n")
                self.run_setup(ok=False)
                self.assertFalse(self.desktop.exists())
        self.source.write_text(DESKTOP + "OnlyShowIn=KDE;GNOME;\n")
        self.run_setup()
        self.assertTrue(json.loads(self.run_setup("--json").stdout)["kitty_launcher_configured"])

    def test_release_regression_non_application_entry_lacks_mandatory_keys(self):
        for missing in ("Type=Application\n", "Name=Kitty\n"):
            with self.subTest(missing=missing):
                self.source.write_text(DESKTOP.replace(missing, ""))
                self.run_setup(ok=False)
                self.assertFalse(self.desktop.exists())

    def test_release_regression_unwritable_second_config_restores_entire_profile(self):
        self.desktop.parent.mkdir(parents=True)
        self.desktop.write_text(DESKTOP)
        self.config.mkdir()
        obstruction = self.config / "plasma-workspace"
        obstruction.write_text("existing")
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), DESKTOP)
        self.assertFalse((self.config / "environment.d/90-lay-glfw-ime.conf").exists())
        self.assertEqual(obstruction.read_text(), "existing")

    def test_release_regression_command_from_cwd_not_saved_in_profile(self):
        command, binary = self.command_fixture()
        self.env["PATH"] = os.pathsep.join((str(command.parent), ".", str(self.home / 'tools')))
        result = subprocess.run([sys.executable, SCRIPT], env=self.env, cwd=binary.parent,
                                text=True, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(command.exists())
        self.assertFalse(self.desktop.exists())

    def test_setup_only_tracks_launcher_and_desktop_actions(self):
        extra = "[X-KDE-Private]\nExec=custom --do-not-run\n"
        self.source.write_text(DESKTOP + "[Desktop Action New]\nExec=kitty --detach\n" + extra)
        self.run_setup()
        self.assertTrue(self.desktop.read_text().endswith(extra))
        self.assertEqual(self.desktop.read_text().count("GLFW_IM_MODULE=ibus "), 2)
        self.assertTrue(json.loads(self.run_setup("--json").stdout)["kitty_launcher_configured"])
        self.run_setup("--remove")
        self.assertFalse(self.desktop.exists())

    def test_inactive_or_dbus_launcher_does_not_confirm_exec_setup(self):
        self.desktop.parent.mkdir(parents=True)
        for setting in ("Hidden=true", "DBusActivatable=true", "Type=Link"):
            with self.subTest(setting=setting):
                launcher = DESKTOP.replace("Type=Application", setting)
                self.desktop.write_text(launcher)
                self.run_setup(ok=False)
                self.assertEqual(self.desktop.read_text(), launcher)
                self.assertFalse(self.config.exists())
        self.desktop.write_text(DESKTOP + "Hidden=false\nDBusActivatable=false\n")
        self.run_setup()
        self.desktop.write_text(self.desktop.read_text().replace("Hidden=false", "Hidden=true"))
        self.assertFalse(json.loads(self.run_setup("--json").stdout)["kitty_launcher_configured"])

    def test_setup_round_trips_header_spacing_and_ignores_header_inside_comment(self):
        self.desktop.parent.mkdir(parents=True)
        text = "# Previous [Desktop Entry]\n" + DESKTOP.replace("[Desktop Entry]", "[Desktop Entry]  ")
        self.desktop.write_text(text)
        self.run_setup()
        self.assertTrue(self.desktop.read_text().startswith("# Previous [Desktop Entry]\n[Desktop Entry]  \n"))
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), text)

    def test_setup_rejects_ambiguous_desktop_action_before_writing(self):
        for suffix in ("Exec=kitty --title other\n", "[Desktop Action New]\nExec=kitty\n"):
            self.source.write_text(DESKTOP + "[Desktop Action New]\nExec=kitty\n" + suffix)
            self.run_setup(ok=False)
            self.assertFalse(self.desktop.exists())
            self.assertFalse(self.config.exists())

    def test_remove_preflights_the_whole_profile_before_unlinking_the_command(self):
        command, _ = self.command_fixture(existing_link=True)
        self.run_setup()
        wrapper = command.read_bytes()
        files = [self.config / "environment.d/90-lay-glfw-ime.conf",
                 self.config / "plasma-workspace/env/lay-glfw-ime.sh", self.desktop]
        for damaged in reversed(files):
            original = damaged.read_bytes()
            damaged.write_bytes(b"\xff")
            self.run_setup("--remove", ok=False)
            self.assertEqual(command.read_bytes(), wrapper)
            self.assertTrue(all(path.is_file() for path in files))
            self.assertEqual(damaged.read_bytes(), b"\xff")
            damaged.write_bytes(original)
        self.run_setup("--remove")
        self.assertTrue(command.is_symlink())

    def test_repeated_setup_preserves_private_command_and_environment_file_modes(self):
        command, _ = self.command_fixture()
        self.run_setup()
        managed = {self.config / "environment.d/90-lay-glfw-ime.conf": 0o600,
                   self.config / "plasma-workspace/env/lay-glfw-ime.sh": 0o700,
                   command: 0o700}
        for path, mode in managed.items():
            path.chmod(mode)
        self.run_setup()
        self.assertEqual({p: p.stat().st_mode & 0o777 for p in managed}, managed)

    def test_status_distinguishes_login_sessions_but_accepts_the_default_screen(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.kitty_process(root, 31, DISPLAY=":10", XDG_SESSION_ID="c1")
            self.kitty_process(root, 32, DISPLAY=":10.0", XDG_SESSION_ID="c2")
            self.kitty_process(root, 33, DISPLAY=":10.0", WAYLAND_DISPLAY="wayland-7")
            self.kitty_process(root, 34, DISPLAY=":10.0", GLFW_IM_MODULE="ibus")
            self.kitty_process(root, 35, DISPLAY=":10.1")
            self.kitty_process(root, 36, WAYLAND_DISPLAY="wayland-6")
            self.kitty_process(root, 37, WAYLAND_DISPLAY="wayland-7")
            self.kitty_process(root, 38)
            self.assertEqual(self.report_with_processes(root, DISPLAY=":10.0", XDG_SESSION_ID="c1")
                             ["kitty_without_ibus"], [31])
            self.assertEqual(self.report_with_processes(root, WAYLAND_DISPLAY="wayland-6")
                             ["kitty_without_ibus"], [36])
            self.assertFalse(self.report_with_processes(root)["kitty_without_ibus"])

    def test_kitty_report_survives_upgraded_binary_and_unrelated_undecodable_variable(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.kitty_process(root, 71, DISPLAY=":10")
            self.kitty_process(root, 72, DISPLAY=":10")
            (root / "71/exe").unlink()
            (root / "71/exe").symlink_to(root / "old/kitty (deleted)")
            with (root / "72/environ").open("ab") as out:
                out.write(b"OTHER=\xff\x00")
            report = self.report_with_processes(root, DISPLAY=":10")
            self.assertEqual(report["kitty_without_ibus"], [71, 72])
            self.assertFalse(any("не подключён" in p for p in report["problems"]))
            self.assertEqual(report["client_acceptance"], "NOT_TESTED")

    def kitty_process(self, root, number, **settings):
        directory = root / str(number)
        directory.mkdir()
        (root / "kitty").touch()
        (directory / "exe").symlink_to(root / "kitty")
        (directory / "environ").write_bytes(b"".join(os.fsencode(k + "=" + v) + b"\0"
            for k, v in dict(HOME=str(self.home), **settings).items()))

    def report_with_processes(self, root, **session):
        spec = importlib.util.spec_from_file_location("lay_setup", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        env = dict(self.env)
        for key in ("DISPLAY", "WAYLAND_DISPLAY", "XDG_SESSION_ID"):
            env.pop(key, None)
        with patch.dict(os.environ, dict(env, **session), clear=True), \
                patch.object(Path, "glob", return_value=list(root.glob("[0-9]*"))):
            return module.status()

    def test_read_only_request_cannot_be_combined_with_profile_removal(self):
        self.run_setup()
        reply = self.run_setup("--json", "--remove", ok=False)
        self.assertEqual(reply.returncode, 2)
        self.assertTrue(self.desktop.exists())


    def test_plain_command_connects_and_restores_existing_relative_symlink(self):
        command, binary = self.command_fixture(existing_link=True)
        previous = os.readlink(command)
        self.run_setup()
        args = [str(command), "argument with spaces", "$HOME", "--title=normal"]
        result = subprocess.run(args, env=self.env, text=True, capture_output=True, check=True)
        self.assertEqual(json.loads(result.stdout), ["ibus", args[1:]])
        installed = command.read_bytes()
        self.run_setup()
        self.assertEqual(command.read_bytes(), installed)
        explicit = subprocess.run(args, env=dict(self.env, GLFW_IM_MODULE="fcitx"),
                                  text=True, capture_output=True, check=True)
        self.assertEqual(json.loads(explicit.stdout), ["fcitx", args[1:]])
        self.run_setup("--remove")
        self.assertTrue(command.is_symlink())
        self.assertEqual(os.readlink(command), previous)
        self.assertEqual(command.resolve(), binary)

    def test_plain_command_is_created_and_only_owned_command_is_removed(self):
        command, _binary = self.command_fixture()
        self.run_setup()
        self.assertTrue(command.is_file())
        result = subprocess.run([str(command), "one"], env=self.env, text=True,
                                capture_output=True, check=True)
        self.assertEqual(json.loads(result.stdout), ["ibus", ["one"]])
        self.run_setup("--remove")
        self.assertFalse(command.exists())

    def test_custom_plain_command_is_preserved_before_setup_writes(self):
        command, _binary = self.command_fixture()
        original = '#!/bin/sh\n# My launcher\nexit 0\n'
        command.write_text(original)
        command.chmod(0o755)
        self.run_setup(ok=False)
        self.assertEqual(command.read_text(), original)
        self.assertFalse(self.config.exists())
        self.assertFalse(self.desktop.exists())

    def test_user_change_to_managed_plain_command_survives_remove(self):
        command, _binary = self.command_fixture(existing_link=True)
        self.run_setup()
        self.assertFalse(command.is_symlink())
        changed = command.read_text() + '# My later change\n'
        command.write_text(changed)
        self.run_setup("--remove")
        self.assertEqual(command.read_text(), changed)

    def test_saved_target_cannot_become_a_symlink_back_to_command(self):
        command, binary = self.command_fixture(existing_link=True)
        self.run_setup()
        binary.unlink()
        binary.symlink_to(command)
        before = command.read_bytes()
        self.run_setup(ok=False)
        self.assertEqual(command.read_bytes(), before)
        self.assertEqual(subprocess.run([command], env=self.env, timeout=2).returncode, 126)
        self.assertFalse(json.loads(self.run_setup('--json').stdout)["kitty_command_configured"])

    def test_existing_crlf_markers_round_trip_after_user_edit(self):
        self.run_setup()
        self.desktop.write_bytes(self.desktop.read_bytes().replace(b'\n', b'\r\n'))
        self.run_setup()
        self.assertEqual(self.desktop.read_bytes().count(b"X-Lay-IBus-Launcher=true"), 1)
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_bytes(), DESKTOP.replace("\n", "\r\n").encode())

    def test_shadowed_command_is_not_reported_as_configured(self):
        _command, binary = self.command_fixture(existing_link=True)
        self.run_setup()
        self.env["PATH"] = str(binary.parent) + os.pathsep + self.env["PATH"]
        report = json.loads(self.run_setup("--json").stdout)
        self.assertFalse(report["kitty_command_configured"])

    def test_setup_does_not_claim_success_when_path_bypasses_command(self):
        command, binary = self.command_fixture()
        for path in (str(binary.parent) + os.pathsep + self.env["PATH"],
                     str(binary.parent) + os.pathsep + "/usr/bin:/bin"):
            with self.subTest(path=path):
                self.env["PATH"] = path
                result = self.run_setup(ok=False)
                self.assertIn("PATH", result.stderr)
                actual = subprocess.run(["kitty", "one"], env=self.env, text=True,
                                        capture_output=True, check=True)
                self.assertEqual(json.loads(actual.stdout), [None, ["one"]])
                self.assertTrue(command.is_file())
        self.env["PATH"] = str(command.parent) + os.pathsep + self.env["PATH"]
        self.run_setup()
        actual = subprocess.run(["kitty", "one"], env=self.env, text=True,
                                capture_output=True, check=True)
        self.assertEqual(json.loads(actual.stdout), ["ibus", ["one"]])

    def test_preexisting_explicit_ibus_desktop_command_survives_remove(self):
        self.desktop.parent.mkdir(parents=True)
        original = DESKTOP.replace("Exec=kitty", "Exec=/usr/bin/env GLFW_IM_MODULE=ibus kitty")
        original += '\n[Desktop Action New]\nName=New\nExec=kitty -e bash\n'
        self.desktop.write_text(original)
        self.run_setup()
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), original)

    def test_menu_launch_connects_without_test_environment_and_remove_roundtrip(self):
        self.run_setup()
        first = self.desktop.read_text()
        self.run_setup()
        self.assertEqual(self.desktop.read_text(), first)
        fake_bin = self.home / "bin"
        fake_bin.mkdir()
        kitty = fake_bin / "kitty"
        kitty.write_text('#!/usr/bin/python3\nimport json,os,sys\n'
                         'print(json.dumps([os.getenv("GLFW_IM_MODULE"),sys.argv[1:]]))\n')
        kitty.chmod(0o755)
        command = next(s[5:] for s in first.splitlines() if s.startswith("Exec="))
        env = dict(self.env, PATH=str(fake_bin) + os.pathsep + self.env["PATH"])
        result = subprocess.run(shlex.split(command), env=env, text=True,
                                capture_output=True, check=True)
        self.assertEqual(json.loads(result.stdout), ["ibus", ["--title", "my terminal"]])
        self.run_setup("--remove")
        self.assertFalse(self.desktop.exists())
        self.assertEqual(self.source.read_text(), DESKTOP)
        self.assertFalse((self.config / "environment.d/90-lay-glfw-ime.conf").exists())

    def test_custom_launcher_and_later_user_edit_survive(self):
        self.desktop.parent.mkdir(parents=True)
        original = DESKTOP + '\n[Desktop Action New]\nName=New\nExec=kitty -e bash\n'
        self.desktop.write_text(original)
        self.run_setup()
        self.desktop.write_text(self.desktop.read_text().replace("Name=Kitty", "Name=My Kitty"))
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), original.replace("Name=Kitty", "Name=My Kitty"))

    def test_explicit_other_input_method_is_preserved_before_any_write(self):
        self.desktop.parent.mkdir(parents=True)
        original = DESKTOP.replace("Exec=kitty", "Exec=env GLFW_IM_MODULE=fcitx kitty")
        self.desktop.write_text(original)
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), original)
        self.assertFalse(self.config.exists())

    def test_session_scripts_preserve_explicit_input_method(self):
        self.run_setup()
        script = self.config / "plasma-workspace/env/lay-glfw-ime.sh"
        for value, expected in [(None, "ibus"), ("fcitx", "fcitx")]:
            env = dict(self.env)
            if value:
                env["GLFW_IM_MODULE"] = value
            result = subprocess.run(["sh", "-c", '. "$1"; printf %s "$GLFW_IM_MODULE"',
                                     "sh", str(script)], env=env, text=True,
                                    capture_output=True, check=True)
            self.assertEqual(result.stdout, expected)

    def test_kde_gtk_and_qt_defaults_apply_at_login(self):
        self.run_setup()
        script = self.config / "plasma-workspace/env/lay-glfw-ime.sh"
        env = {k: v for k, v in self.env.items()
               if k not in ("GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS")}
        result = subprocess.run(
            ["sh", "-c", '. "$1"; printf "%s|%s|%s" "$GTK_IM_MODULE" '
             '"$QT_IM_MODULE" "$XMODIFIERS"', "sh", str(script)],
            env=env, text=True, capture_output=True, check=True)
        self.assertEqual(result.stdout, "ibus|ibus|@im=ibus")

    def test_other_toolkit_input_method_is_preserved_without_partial_setup(self):
        self.env["QT_IM_MODULE"] = "fcitx"
        self.run_setup(ok=False)
        self.assertFalse(self.desktop.exists())
        self.assertFalse(self.config.exists())

    def test_generic_session_setup_also_works_without_kitty_installed(self):
        self.source.unlink()
        self.run_setup()
        self.assertFalse(self.desktop.exists())
        self.assertIn("QT_IM_MODULE=${QT_IM_MODULE:-ibus}",
                      (self.config / "environment.d/90-lay-glfw-ime.conf").read_text())
        self.run_setup("--remove")
        self.assertFalse((self.config / "environment.d/90-lay-glfw-ime.conf").exists())

    def test_previous_owned_glfw_only_setup_migrates_and_custom_content_survives(self):
        path = self.config / "environment.d/90-lay-glfw-ime.conf"
        path.parent.mkdir(parents=True)
        path.write_text("# Managed by Lay: GLFW IBus client\nGLFW_IM_MODULE=${GLFW_IM_MODULE:-ibus}\n")
        self.run_setup()
        self.assertIn("QT_IM_MODULE", path.read_text())
        custom = path.read_text() + "# my change\n"
        path.write_text(custom)
        self.run_setup(ok=False)
        self.run_setup("--remove")
        self.assertEqual(path.read_text(), custom)

    def test_read_only_diagnostic_reports_other_ime_and_never_claims_client_pass(self):
        binary = self.home / "bin"
        binary.mkdir()
        ibus = binary / "ibus"
        ibus.write_text('#!/bin/sh\nprintf "%s\\n" lay-ime-ru\n')
        ibus.chmod(0o755)
        self.env["PATH"] = str(binary) + os.pathsep + self.env["PATH"]
        self.env["QT_IM_MODULE"] = "fcitx"
        report = json.loads(self.run_setup("--json").stdout)
        self.assertEqual(report["engine"], "lay-ime-ru")
        self.assertEqual(report["conflicts"], ["QT_IM_MODULE"])
        self.assertEqual(report["client_acceptance"], "NOT_TESTED")
        self.assertFalse(self.config.exists())
        self.assertFalse(self.desktop.exists())

    def test_preexisting_user_copy_identical_to_package_survives_setup_removal(self):
        self.desktop.parent.mkdir(parents=True)
        self.desktop.write_text(DESKTOP)
        self.run_setup()
        self.run_setup()
        self.run_setup("--remove")
        self.assertEqual(self.desktop.read_text(), DESKTOP)

    def test_user_links_are_not_detached_by_an_atomic_write(self):
        self.desktop.parent.mkdir(parents=True)
        self.desktop.symlink_to(self.source)
        self.run_setup(ok=False)
        self.assertTrue(self.desktop.is_symlink())
        self.assertEqual(self.source.read_text(), DESKTOP)
        self.assertFalse(self.config.exists())

    def test_malformed_desktop_is_never_left_partially_managed(self):
        invalid = "Name=Kitty\nExec=kitty\n"
        self.desktop.parent.mkdir(parents=True)
        self.desktop.write_text(invalid)
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), invalid)
        self.assertFalse(self.config.exists())

    def test_damaged_user_launcher_does_not_hide_status(self):
        self.desktop.parent.mkdir(parents=True)
        self.desktop.write_bytes(b"Bad UTF-8: \xff")
        report = json.loads(self.run_setup("--json").stdout)
        self.assertFalse(report["kitty_launcher_configured"])
        self.assertTrue(any("kitty.desktop" in item for item in report["problems"]))

    def test_existing_marker_is_not_a_proof_for_a_changed_kitty_exec(self):
        self.run_setup()
        path = self.desktop
        path.write_text(path.read_text().replace("/usr/bin/env GLFW_IM_MODULE=ibus ", ""))
        report = json.loads(self.run_setup("--json").stdout)
        self.assertFalse(report["kitty_launcher_configured"])

    def test_incomplete_xdg_variables_never_turn_cwd_into_a_profile(self):
        for value in ("", "relative"):
            with self.subTest(value=value), tempfile.TemporaryDirectory() as working:
                env = dict(self.env, XDG_DATA_HOME=value, XDG_CONFIG_HOME=value)
                result = subprocess.run(["python3", str(SCRIPT)], cwd=working, env=env,
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(list(Path(working).iterdir()), [])
                self.assertTrue((self.home / ".config/environment.d/90-lay-glfw-ime.conf").is_file())
                self.assertTrue((self.home / ".local/share/applications/kitty.desktop").is_file())

    def test_plasma_session_aliases_and_explicit_gnome_keep_separate_setup_decisions(self):
        spec = importlib.util.spec_from_file_location("lay_setup", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        report = dict(engine="lay-ime-ru", conflicts=[], modules=dict(module.MODULES, QT_IM_MODULE=None))
        for key in ("XDG_SESSION_DESKTOP", "DESKTOP_SESSION", "XDG_CURRENT_DESKTOP"):
            with patch.dict(os.environ, {key:"plasmax11", "XDG_SESSION_TYPE":"x11"}, clear=True):
                self.assertTrue(module.needs_setup(report))
                os.environ["XDG_CURRENT_DESKTOP"] = "GNOME"
                self.assertFalse(module.needs_setup(report))
    def test_action_only_launcher_is_not_a_valid_main_entry(self):
        self.desktop.parent.mkdir(parents=True)
        invalid = "[Desktop Entry]\nName=Kitty\n[Desktop Action New]\nExec=kitty\n"
        self.desktop.write_text(invalid)
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), invalid)
        self.assertFalse(self.config.exists())

    def test_command_argument_is_not_an_environment_assignment(self):
        self.run_setup()
        original = self.desktop.read_text().replace("/usr/bin/env GLFW_IM_MODULE=ibus kitty",
                                                    "kitty -e echo GLFW_IM_MODULE=ibus")
        self.desktop.write_text(original)
        self.assertFalse(json.loads(self.run_setup("--json").stdout)["kitty_launcher_configured"])
        self.run_setup(ok=False)
        self.assertEqual(self.desktop.read_text(), original)

    def test_setup_will_not_certify_an_ineffective_or_invalid_command(self):
        self.desktop.parent.mkdir(parents=True)
        for command in ('env -i kitty', 'env GLFW_IM_MODULE=ibus env GLFW_IM_MODULE=fcitx kitty',
                        'kitty "unterminated', 'env GLFW_IM_MODULE=ibus /bin/false'):
            with self.subTest(command=command):
                original = "[Desktop Entry]\nType=Application\nName=Kitty\nExec=" + command + "\n"
                self.desktop.write_text(original)
                self.run_setup(ok=False)
                self.assertEqual(self.desktop.read_text(), original)
                self.assertFalse(self.config.exists())

    def test_custom_launcher_permissions_survive_setup_and_removal(self):
        self.desktop.parent.mkdir(parents=True)
        for mode in (0o600, 0o755):
            with self.subTest(mode=mode):
                self.desktop.write_text(DESKTOP)
                self.desktop.chmod(mode)
                self.run_setup()
                self.assertEqual(self.desktop.stat().st_mode & 0o777, mode)
                self.run_setup('--remove')
                self.assertEqual(self.desktop.stat().st_mode & 0o777, mode)

    @unittest.skipUnless(os.environ.get('DISPLAY'), 'requires an isolated X server')
    def test_plasma_dialog_updates_its_own_menu_cache(self):
        self.exercise_plasma_dialog(0)

    @unittest.skipUnless(os.environ.get('DISPLAY'), 'requires an isolated X server')
    def test_release_regression_plasma_cache_failure_remains_visible(self):
        self.exercise_plasma_dialog(2)

    def exercise_plasma_dialog(self, result):
        try:
            import gi
            gi.require_version('Gtk', '3.0')
            from gi.repository import GLib, Gtk
        except (ImportError, ValueError):
            self.skipTest("GTK3 unavailable")
        spec = importlib.util.spec_from_file_location('lay_setup', SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)

        messages = []
        def activate():
            for window in Gtk.Window.list_toplevels():
                if window.get_title() == 'Подсказки Lay':
                    for child in window.get_child().get_children():
                        if isinstance(child, Gtk.Button) and child.get_label().startswith('Настроить'):
                            child.clicked()
                    messages.extend(child.get_text() for child in window.get_child().get_children()
                                    if isinstance(child, Gtk.Label))
                    window.destroy()
                    return False
            Gtk.main_quit()
            return False

        env = dict(self.env, XDG_DATA_HOME='relative', XDG_CURRENT_DESKTOP='KDE',
                   KDE_SESSION_VERSION='6', DISPLAY=os.environ['DISPLAY'])
        with patch.dict(os.environ, env, clear=True), patch.object(module, 'configure'), \
                patch.object(Gtk.Window, 'show_all'), \
                patch.object(module, 'status', return_value={'problems': []}), \
                patch.object(module.shutil, 'which', side_effect=lambda command: command), \
                patch.object(module.subprocess, 'run') as invoke:
            GLib.idle_add(activate)
            invoke.return_value = subprocess.CompletedProcess([], result)
            module.show_dialog()
        if result:
            self.assertIn('kbuildsycoca6', '\n'.join(messages))
            self.assertNotIn('Настройки сохранены.', '\n'.join(messages))
        self.assertEqual([call.args[0] for call in invoke.call_args_list],
                         [['update-desktop-database', str(self.home / '.local/share/applications')],
                          ['kbuildsycoca6', '--noincremental']])

    def test_installed_setup_link_is_executable(self):
        shortcut = self.home / "lay-ime-setup"
        shortcut.symlink_to(SCRIPT)
        self.assertTrue(os.access(shortcut, os.X_OK))
        result = subprocess.run([shortcut, "--json"], env=self.env, text=True, capture_output=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)["hint_status"], "unknown")
        self.assertFalse(self.config.exists())

    def test_ime_selected_does_not_hide_disabled_completions(self):
        binary = self.home / '.local/bin'
        binary.mkdir(parents=True)
        self.env.update(PATH=str(binary) + os.pathsep + self.env['PATH'],
                        GTK_IM_MODULE='ibus', QT_IM_MODULE='ibus', XMODIFIERS='@im=ibus',
                        GLFW_IM_MODULE='ibus')
        ibus = binary / 'ibus'
        ibus.write_text('#!/bin/sh\necho lay-ime-us\n')
        ibus.chmod(0o755)
        lay = binary / 'lay'
        lay.write_text('#!/bin/sh\ntest "$1" = --hint-status || exit 1\necho "$VERDICT"\n')
        lay.chmod(0o755)
        for reason, message in [('fast-input', 'Быстрый ввод'), ('prediction-off', 'выключены'),
                                ('weights-zero', 'L2'), ('enabled', ''), ('invalid', 'проверить')]:
            with self.subTest(reason=reason):
                self.env['VERDICT'] = reason
                report = json.loads(self.run_setup('--json').stdout)
                self.assertEqual(report['client_acceptance'], 'NOT_TESTED')
                self.assertEqual(report['engine'], 'lay-ime-us')
                self.assertEqual(report['hint_status'], reason if reason != 'invalid' else 'unknown')
                if message:
                    self.assertIn(message, '\n'.join(report['problems']))
                else:
                    self.assertFalse(any('выключены' in item or 'Быстрый ввод' in item
                                         or 'проверить настройки' in item for item in report['problems']))
        self.assertFalse(self.config.exists())

    def wezterm_diagnostic_fixture(self):
        spec = importlib.util.spec_from_file_location("lay_setup", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        binary = self.home / "wezterm-gui"
        stock = b"stock WezTerm executable fixture"
        binary.write_bytes(stock)
        binary.chmod(0o755)
        package = patch.multiple(module, WEZTERM_GUI=binary,
                                 WEZTERM_XIM_AFFECTED_SIZE=len(stock),
                                 WEZTERM_XIM_AFFECTED_SHA256=hashlib.sha256(stock).hexdigest())
        package.start()
        self.addCleanup(package.stop)
        env = dict(self.env, **module.MODULES, XDG_CURRENT_DESKTOP="KDE",
                   XDG_SESSION_TYPE="x11", DISPLAY=":11", WAYLAND_DISPLAY="")
        return module, binary, env

    def test_explicit_diagnostics_show_wezterm_xim_advice_once_and_keep_acceptance_unknown(self):
        module, _binary, env = self.wezterm_diagnostic_fixture()
        with patch.dict(os.environ, env, clear=True), \
                patch.object(module, "hint_status", return_value="enabled"), \
                patch.object(module, "kitty_without_ibus", return_value=[]), \
                patch.object(module.subprocess, "run", return_value=subprocess.CompletedProcess(
                    [], 0, stdout="lay-ime-ru\n")) as invoke, \
                patch.object(hashlib, "sha256", wraps=hashlib.sha256) as checksum, \
                patch.object(module, "show_dialog") as dialog:
            with patch.object(sys, "argv", [str(SCRIPT), "--json"]), \
                    patch.object(sys, "stdout", new_callable=io.StringIO) as stdout:
                module.main()
            report = json.loads(stdout.getvalue())
            self.assertEqual(report["client_acceptance"], "NOT_TESTED")
            self.assertEqual(len(report["problems"]), 1)
            advice = report["problems"][0]
            for value in ("20240203-110809-5046fc22", "wezterm/wezterm#5125", "20261218-131945-e832d45d"):
                self.assertIn(value, advice)
            self.assertEqual(checksum.call_count, 1)

            with patch.object(sys, "argv", [str(SCRIPT), "--gui"]):
                module.main()
            dialog.assert_called_once_with(wezterm_advisory=advice)
            self.assertEqual(checksum.call_count, 2)

            dialog.reset_mock()
            with patch.object(sys, "argv", [str(SCRIPT), "--show-if-needed"]):
                module.main()
                dialog.assert_not_called()
                with patch.object(module, "needs_setup", return_value=True):
                    module.main()
            dialog.assert_called_once_with()
            self.assertEqual(checksum.call_count, 2)
            self.assertTrue(all(call.args[0] == ["ibus", "engine"] for call in invoke.call_args_list))

    def test_wezterm_advice_skips_other_sessions_and_unknown_builds(self):
        module, binary, env = self.wezterm_diagnostic_fixture()
        for session in ({"XDG_CURRENT_DESKTOP": "GNOME"}, {"XDG_SESSION_TYPE": "wayland"},
                        {"DISPLAY": ""}, {"WAYLAND_DISPLAY": "wayland-0"}):
            with self.subTest(session=session), patch.dict(os.environ, dict(env, **session), clear=True), \
                    patch("builtins.open", side_effect=AssertionError("unexpected executable probe")):
                self.assertIsNone(module.wezterm_xim_advisory())

        with patch.dict(os.environ, env, clear=True):
            binary.write_bytes(b"!" * binary.stat().st_size)
            self.assertIsNone(module.wezterm_xim_advisory())
            binary.write_bytes(b"different package size")
            with patch.object(hashlib, "sha256", side_effect=AssertionError("unexpected checksum")):
                self.assertIsNone(module.wezterm_xim_advisory())
            binary.unlink()
            self.assertIsNone(module.wezterm_xim_advisory())

    def test_wezterm_advice_discards_a_package_replaced_during_diagnostics(self):
        module, binary, env = self.wezterm_diagnostic_fixture()
        replacement = binary.with_name("new-package")
        replacement.write_bytes(binary.read_bytes())
        replacement.chmod(0o755)
        digest = hashlib.sha256()

        def finish_checksum():
            replacement.replace(binary)
            return digest.hexdigest()

        checksum = Mock(wraps=digest)
        checksum.hexdigest.side_effect = finish_checksum
        with patch.dict(os.environ, env, clear=True), patch.object(hashlib, "sha256", return_value=checksum):
            self.assertIsNone(module.wezterm_xim_advisory())

    def test_automatic_setup_does_not_mistake_native_session_defaults_for_failure(self):
        spec = importlib.util.spec_from_file_location("lay_ime_client_setup", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        report = dict(engine="lay-ime-ru", conflicts=[], modules=dict.fromkeys(module.MODULES))
        for desktop, session, expected in [("GNOME", "x11", False),
                                           ("GNOME", "wayland", False),
                                           ("KDE", "wayland", False),
                                           ("KDE", "x11", True)]:
            with patch.dict(os.environ, {"XDG_CURRENT_DESKTOP": desktop,
                                         "XDG_SESSION_TYPE": session}):
                self.assertEqual(module.needs_setup(report), expected, (desktop, session))
        with patch.dict(os.environ, {"XDG_CURRENT_DESKTOP": "GNOME",
                                     "XDG_SESSION_TYPE": "wayland"}):
            self.assertTrue(module.needs_setup(dict(report, engine="")))
            self.assertTrue(module.needs_setup(dict(report, engine="other")))
            self.assertTrue(module.needs_setup(dict(report, conflicts=["QT_IM_MODULE"])))

    def test_kde_startup_reports_missing_plain_command_with_toolkit_defaults_present(self):
        spec = importlib.util.spec_from_file_location("lay_ime_client_setup", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        report = dict(engine="lay-ime-ru", conflicts=[], modules=module.MODULES,
                      kitty_command_needed=True, kitty_command_configured=False)
        with patch.dict(os.environ, {"XDG_CURRENT_DESKTOP": "KDE", "XDG_SESSION_TYPE": "x11"}):
            self.assertTrue(module.needs_setup(report))
            self.assertFalse(module.needs_setup(dict(report, kitty_command_configured=True)))
        with patch.dict(os.environ, {"XDG_CURRENT_DESKTOP": "GNOME", "XDG_SESSION_TYPE": "x11"}):
            self.assertFalse(module.needs_setup(report))


if __name__ == "__main__":
    unittest.main()
