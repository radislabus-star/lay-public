"""Read the installed status interface without changing any input state."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import unittest


SCRIPTS = Path(__file__).resolve().parents[1] / "scripts"


class LayoutStatus(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.cmd = self.root / "lay-runtime-control.sh"
        shutil.copyfile(SCRIPTS / self.cmd.name, self.cmd)
        for name, body in {
            "systemctl": '[[ $2 == is-active ]] && echo active',
            "pgrep": 'echo 86',
            "ibus": '[[ $* == engine ]] && echo lay-ime-us',
            "gdbus": """case "$*" in
                *CurrentLayout) echo "('lay-ime-ru',)" ;;
                *getLayoutsList) echo "([('ru','ru','Russian'),('us','us','English')],)" ;;
                *getLayout) echo "(uint32 1,)" ;;
                *) exit 88 ;;
            esac""",
        }.items():
            self.stub(name, body)
        (self.root / "lay_session.py").write_text("print(86)\n")

    def stub(self, name, body):
        path = self.root / name
        path.write_text('#!/bin/bash\necho "$0 $*" >> "$HOME/calls"\n' + body + '\n')
        path.chmod(0o700)

    def xrdp_env(self):
        env = dict(os.environ, HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="KDE",
                   XDG_SESSION_TYPE="x11", DISPLAY=":10.0", WAYLAND_DISPLAY="",
                   XDG_SESSION_ID="c1", XRDP_SESSION="",
                   DBUS_SESSION_BUS_ADDRESS="unix:path=/private-fixture-bus")
        units = self.root / "systemd/transient"
        units.mkdir(parents=True)
        (units / "lay-xrdp-c1-layout.service").touch()
        return env

    def copy_xrdp_helpers(self, env):
        compat = self.root / "compat"
        compat.mkdir()
        for helper in ("lay_session.py", "compat/lay_xrdp_install.py",
                       "compat/lay_xrdp_refresh.py", "compat/lay_xrdp_xkb.py"):
            shutil.copyfile(SCRIPTS / helper, self.root / helper)
        helper = compat / "lay_xrdp_install.py"
        copied = helper.with_name("xrdp_install_fixture.py")
        helper.rename(copied)
        helper.write_text("import runpy\nfrom pathlib import Path\nimport lay_xrdp_refresh\n"
                          "fixture = Path(__file__).resolve().parents[1]\n"
                          "lay_xrdp_refresh.PROC = fixture / 'proc'\n"
                          "runpy.run_path(str(Path(__file__).with_name('xrdp_install_fixture.py')), "
                          "run_name='__main__')\n")
        target = self.root / ".local/bin/lay-daemon"
        target.parent.mkdir(parents=True)
        target.touch()
        (self.root / ".local/lib/lay").mkdir(parents=True)
        environment = b"\0".join(os.fsencode(k + "=" + v) for k, v in env.items())
        for pid in (87, 88, 89):
            process = self.root / "proc" / str(pid)
            process.mkdir(parents=True)
            (process / "exe").symlink_to(target)
            (process / "environ").write_bytes(environment)
            (process / "cgroup").write_text("0::/fixture/lay-xrdp-c1-daemon.service\n")

    def xrdp_manager(self):
        self.stub("systemctl", """case "$2" in
            show-environment) exit 0 ;;
            is-active)
                if [[ -f $HOME/lost ]]; then exit 4; fi
                if [[ -f $HOME/stopped ]]; then exit 3; fi
                if [[ $3 != --quiet ]]; then echo active; fi ;;
            show)
                load=loaded
                if [[ -f $HOME/lost ]]; then load=not-found; fi
                if [[ $* == *--value* ]]; then echo "$load"; exit 0; fi
                count=$(cat "$HOME/restarts" 2>/dev/null || echo 0)
                printf '%s\\n' Id=lay-xrdp-c1-daemon.service Transient=yes LoadState="$load" \\
                    ActiveState=active SubState=running MainPID="$((87+count))" \\
                    StartLimitIntervalUSec=10s StartLimitBurst=5 InactiveExitTimestampMonotonic=1 ;;
            try-restart)
                count=$(cat "$HOME/restarts" 2>/dev/null || echo 0)
                echo "$((count+1))" > "$HOME/restarts"
                if (( count >= 4 )); then touch "$HOME/lost"; exit 1; fi ;;
            *) exit 88 ;;
        esac""")
        self.stub("busctl", "printf '%s\\n' 't 10000000' 'u 5'")

    def control(self, action, env, *args):
        return subprocess.run(["bash", self.cmd, action, *args], env=env, text=True,
                              capture_output=True, timeout=5)

    def report(self, desktop="KDE"):
        env = dict(os.environ, HOME=str(self.root), PATH=str(self.root)+os.pathsep+os.environ["PATH"],
                   XDG_CURRENT_DESKTOP=desktop, DESKTOP_SESSION="", XDG_SESSION_DESKTOP="")
        p = subprocess.run(["bash", self.cmd, "status"], env=env, text=True, capture_output=True, timeout=6)
        self.returncode = p.returncode
        self.calls = (self.root / "calls").read_text()
        self.assertNotIn("setLayout", self.calls)
        self.assertNotIn("ActivateLayout", self.calls)
        return p.stdout.splitlines()

    def test_td619_unknown_service_or_failed_stop_never_selects_an_input_engine(self):
        env = dict(HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="GNOME")
        self.stub("pgrep", "exit 1")
        self.stub("systemctl", """case "$2" in
            is-active) exit "$ACTIVE_STATUS" ;;
            show) echo "$STATE" ;;
            stop) exit 7 ;;
        esac""")
        self.stub("ibus", "echo xkb:us::eng")
        for action, status, state in (
            ("restart", 1, "inactive"), ("channel", 4, "inactive"),
            ("restart", 3, "activating"), ("channel", 3, "failed"), ("stop", 0, "active"),
        ):
            with self.subTest(action=action, status=status):
                (self.root / "calls").write_text("")
                result = self.control(action, dict(env, ACTIVE_STATUS=str(status), STATE=state))
                self.assertNotEqual(result.returncode, 0)
                calls = (self.root / "calls").read_text()
                self.assertNotIn("/ibus ", calls)
                self.assertNotIn("/pgrep ", calls)
        for action in ("restart", "channel"):
            result = self.control(action, dict(env, ACTIVE_STATUS="3", STATE="inactive"))
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_xrdp_diagnostics_use_the_same_session_as_the_tray(self):
        transient = self.root / "systemd/transient"
        transient.mkdir(parents=True)
        (transient / "lay-xrdp-c1-daemon.service").touch()
        self.stub("konsole", 'test "$1" = -e && shift && exec "$@"')
        self.stub("journalctl", "exit 0")
        env = dict(os.environ, HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="KDE",
                   XDG_SESSION_TYPE="x11", DISPLAY=":10.0", WAYLAND_DISPLAY="", XRDP_SESSION="")
        for session, expected in (("c1", "lay-xrdp-c1-daemon.service"),
                                  ("c2", "lay-daemon.service"),
                                  ("c1;false", "lay-daemon.service")):
            with self.subTest(session=session):
                (self.root / "calls").write_text("")
                for action in ("daemon-is-active", "status", "open-logs"):
                    result = subprocess.run(["bash", self.cmd, action], input="\n", text=True,
                                            env=dict(env, XDG_SESSION_ID=session),
                                            capture_output=True, timeout=5)
                    self.assertEqual(result.returncode, 0, result.stderr)
                lines = (self.root / "calls").read_text().splitlines()
                status = [s for s in lines if "systemctl --user is-active " in s]
                self.assertEqual(len(status), 2)
                self.assertTrue(all(s.endswith(" " + expected) for s in status), status)
                logs = [s for s in lines if "/journalctl --user " in s]
                self.assertEqual(len(logs), 1)
                self.assertIn("-u " + expected, logs[0])
                if session == "c1":
                    self.assertIn("-u lay-xrdp-c1-ime.service", logs[0])
                    self.assertNotIn("-u lay-daemon.service", logs[0])
                else:
                    self.assertNotIn("lay-xrdp-", logs[0])

    def test_xrdp_never_controls_the_other_login(self):
        env = self.xrdp_env()
        units = self.root / "systemd/transient"
        self.copy_xrdp_helpers(env)
        self.xrdp_manager()

        def control(action, **overrides):
            return self.control(action, dict(env, **overrides)).returncode

        self.assertEqual(control("daemon-is-active"), 0)
        self.assertIn("is-active --quiet lay-xrdp-c1-daemon.service",
                      (self.root / "calls").read_text())
        self.assertEqual(control("status", XRDP_SESSION="1", XDG_SESSION_ID="../bad"), 75)
        for action in ("start", "stop", "daemon-stop", "daemon-start", "full-restart", "channel"):
            self.assertEqual(control(action), 75, action)
        (units / "lay-xrdp-c1-daemon.service").touch()
        for action in ("daemon-restart", "restart"):
            self.assertEqual(control(action), 0)
        calls = (self.root / "calls").read_text()
        self.assertNotIn(" lay-daemon.service", calls)
        self.assertEqual(calls.count("try-restart lay-xrdp-c1-daemon.service"), 2)
        self.assertNotIn("ibus ", calls)

    def test_xrdp_burst_keeps_the_transient_unit_running(self):
        env = self.xrdp_env()
        self.copy_xrdp_helpers(env)
        self.xrdp_manager()
        for action in ("daemon-restart", "restart"):
            result = self.control(action, env)
            self.assertEqual(result.returncode, 0, result.stderr)
        for _ in range(5):
            result = self.control("daemon-restart", env)
            self.assertEqual(result.returncode, 75, result.stderr)
        self.assertEqual(self.control("daemon-is-active", env).returncode, 0)
        self.assertEqual((self.root / "restarts").read_text().strip(), "2")

    def test_active_only_restarts_a_running_xrdp_daemon(self):
        env = self.xrdp_env()
        self.copy_xrdp_helpers(env)
        self.xrdp_manager()
        result = self.control("daemon-restart", env, "--active-only")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "restarts").read_text().strip(), "1")

    def test_xrdp_does_not_restart_the_login_inherited_from_another_display(self):
        env = self.xrdp_env()
        self.copy_xrdp_helpers(env)
        self.xrdp_manager()
        result = self.control("daemon-restart", dict(env, DISPLAY=":11.0"))
        self.assertEqual(result.returncode, 75, result.stderr)
        self.assertFalse((self.root / "restarts").exists())

    def test_xrdp_missing_status_is_proven_by_the_manager(self):
        env = self.xrdp_env()
        self.xrdp_manager()
        (self.root / "lost").touch()
        missing = self.control("daemon-is-active", env)
        self.assertEqual((missing.returncode, missing.stdout), (4, "xrdp-missing\n"))
        self.stub("systemctl", "exit 4")
        unavailable = self.control("daemon-is-active", env)
        self.assertNotIn(unavailable.returncode, (0, 3, 4))
        self.assertEqual(unavailable.stdout, "")

    def test_only_explicit_daemon_restart_requests_missing_unit_recovery(self):
        env = self.xrdp_env()
        self.xrdp_manager()
        (self.root / "lost").touch()
        (self.root / "compat").mkdir()
        (self.root / "compat/lay_xrdp_install.py").write_text(
            "import sys\nfrom pathlib import Path\n"
            "print(' '.join(sys.argv[1:]), file=(Path.home() / 'recover').open('a'))\n")
        formerly_active = self.control("daemon-restart", env, "--active-only")
        self.assertEqual(formerly_active.returncode, 75, formerly_active.stderr)
        self.assertFalse((self.root / "recover").exists())
        generic = self.control("restart", env)
        self.assertNotEqual(generic.returncode, 0)
        self.assertFalse((self.root / "recover").exists())
        explicit = self.control("daemon-restart", env)
        self.assertEqual(explicit.returncode, 0, explicit.stderr)
        missing_only = self.control("daemon-restart", env, "--missing-only")
        self.assertEqual(missing_only.returncode, 0, missing_only.stderr)
        self.assertEqual((self.root / "recover").read_text().splitlines(),
                         ["--recover-daemon lay-xrdp-c1-daemon.service"] * 2)

    def test_temporary_daemon_flags_refuse_standard_after_xrdp_markers_disappear(self):
        env = self.xrdp_env()
        (self.root / "systemd/transient/lay-xrdp-c1-layout.service").unlink()
        self.xrdp_manager()
        for state in ("running", "stopped"):
            if state == "stopped":
                (self.root / "stopped").touch()
            for mode in ("--active-only", "--missing-only"):
                with self.subTest(state=state, mode=mode):
                    (self.root / "calls").write_text("")
                    result = self.control("daemon-restart", env, mode)
                    self.assertEqual(result.returncode, 75, result.stderr)
                    self.assertNotIn(" lay-daemon.service", (self.root / "calls").read_text())
        self.assertFalse((self.root / "restarts").exists())

    def test_missing_only_does_not_restart_a_daemon_that_came_back(self):
        env = self.xrdp_env()
        self.copy_xrdp_helpers(env)
        self.xrdp_manager()
        self.assertEqual(self.control("daemon-restart", env, "--missing-only").returncode, 75)
        self.assertEqual(self.control("daemon-restart", dict(env, XDG_SESSION_ID="c2"),
                                      "--missing-only").returncode, 75)
        (self.root / "stopped").touch()
        self.assertEqual(self.control("daemon-restart", env).returncode, 3)
        self.assertEqual(self.control("restart", env).returncode, 3)
        self.assertNotIn("try-restart", (self.root / "calls").read_text())
        self.assertNotIn(" lay-daemon.service", (self.root / "calls").read_text())
        self.assertFalse((self.root / "restarts").exists())

    def test_td621_leave_ime_in_the_same_language_and_keep_other_selections(self):
        env = dict(HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="GNOME")
        self.stub("pgrep", "exit 1")
        self.stub("ibus", """if [[ $# == 1 ]]; then cat "$HOME/current"; else
            echo "$2" >> "$HOME/changes"
            echo "$2" > "$HOME/current"
        fi""")
        for before, after in (("lay-ime-us", "xkb:us::eng"), ("lay-ime-ru", "xkb:ru::rus"),
                              ("xkb:de::ger", "xkb:de::ger"), ("other-ime", "other-ime")):
            with self.subTest(engine=before):
                (self.root / "current").write_text(before)
                (self.root / "changes").write_text("")
                result = self.control("channel", env, "uinput")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual((self.root / "current").read_text().strip(), after)
                self.assertEqual((self.root / "changes").read_text().splitlines(),
                                 [after] if before != after else [])

    def test_td621_failed_transfer_preserves_the_active_engine_process(self):
        env = dict(HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="GNOME")
        (self.root / "lay_session.py").write_text(
            "import sys, pathlib\n"
            "if sys.argv[1] == 'stop': (pathlib.Path.home() / 'stopped').touch()\n"
            "else: print(86)\n")
        for read in ("echo lay-ime-us", "exit 1"):
            with self.subTest(read=read):
                self.stub("ibus", 'if [[ $# == 1 ]]; then ' + read + '; fi')
                result = self.control("channel", env, "uinput")
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((self.root / "stopped").exists())
        self.stub("pgrep", "exit 1")
        result = self.control("channel", env, "uinput")
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_plasma_reports_its_own_layout_even_when_gnome_is_running(self):
        self.assertIn("kde_layout=lay-ime-us", self.report())
        self.assertNotIn("CurrentLayout", self.calls)

    def test_gnome_keeps_existing_format(self):
        self.assertEqual(self.report("ubuntu:GNOME"), ["daemon=active", "ime_processes=1",
                                                      "gnome_layout=lay-ime-ru", "ibus_engine=lay-ime-us"])
        self.assertNotIn("org.kde.keyboard", self.calls)

    def test_failed_layout_cannot_swallow_the_next_field(self):
        self.stub("gdbus", "exit 1")
        lines = self.report("GNOME")
        self.assertIn("gnome_layout=unknown", lines)
        self.assertIn("ibus_engine=lay-ime-us", lines)

    def test_failed_process_enumeration_is_not_zero_or_a_truncated_report(self):
        (self.root / "lay_session.py").write_text("raise SystemExit(4)\n")
        lines = self.report()
        self.assertIn("ime_processes=unknown", lines)
        self.assertIn("ibus_engine=lay-ime-us", lines)

        self.assertNotEqual(self.returncode, 0)

    def test_td622_lookup_failure_or_an_unowned_ime_blocks_the_first_switch(self):
        env = dict(HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="GNOME")
        self.stub("ibus", """if [[ $# == 1 ]]; then cat "$HOME/current"; else
            echo "$2" >> "$HOME/changes"
            echo "$2" > "$HOME/current"
        fi""")
        (self.root / "lay_session.py").write_text("raise SystemExit(4)\n")
        for channel in ("ime", "uinput"):
            for search in ("exit 2", "exit 3", "echo 86", "exit 1"):
                with self.subTest(channel=channel, search=search):
                    self.stub("pgrep", search)
                    (self.root / "current").write_text("lay-ime-us")
                    (self.root / "changes").write_text("")
                    result = self.control("channel", env, channel)
                    changes = (self.root / "changes").read_text().splitlines()
                    if search == "exit 1":
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertTrue(changes)
                    else:
                        self.assertEqual(changes, [])
                        self.assertNotEqual(result.returncode, 0)
                        self.assertEqual((self.root / "current").read_text(), "lay-ime-us")

    def test_no_engine_is_distinct_from_a_failed_process_search(self):
        for status, value in ((1, "0"), (2, "unknown"), (3, "unknown")):
            with self.subTest(status=status):
                self.stub("pgrep", f"exit {status}")
                lines = self.report()
                self.assertIn(f"ime_processes={value}", lines)
                self.assertEqual(self.returncode == 0, status == 1)
                self.assertIn("ibus_engine=lay-ime-us", lines)

    def test_failed_services_do_not_become_a_successful_status(self):
        self.stub("systemctl", "exit 1")
        self.stub("ibus", "echo partial; exit 1")
        lines = self.report()
        self.assertIn("daemon=unknown", lines)
        self.assertIn("ibus_engine=unknown", lines)
