"""Read the installed status interface without changing any input state."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import unittest


class LayoutStatus(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.cmd = self.root / "lay-runtime-control.sh"
        shutil.copyfile(Path(__file__).resolve().parents[1] / "scripts" / self.cmd.name, self.cmd)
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

    def report(self, desktop="KDE"):
        env = dict(os.environ, HOME=str(self.root), PATH=str(self.root)+os.pathsep+os.environ["PATH"],
                   XDG_CURRENT_DESKTOP=desktop, DESKTOP_SESSION="", XDG_SESSION_DESKTOP="")
        p = subprocess.run(["bash", self.cmd, "status"], env=env, text=True, capture_output=True, timeout=6)
        self.returncode = p.returncode
        self.calls = (self.root / "calls").read_text()
        self.assertNotIn("setLayout", self.calls)
        self.assertNotIn("ActivateLayout", self.calls)
        return p.stdout.splitlines()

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
        env = dict(os.environ, HOME=str(self.root), PATH=str(self.root) + ":/usr/bin",
                   XDG_RUNTIME_DIR=str(self.root), XDG_CURRENT_DESKTOP="KDE",
                   XDG_SESSION_TYPE="x11", DISPLAY=":10.0", WAYLAND_DISPLAY="",
                   XDG_SESSION_ID="c1", XRDP_SESSION="")
        units = self.root / "systemd/transient"
        units.mkdir(parents=True)
        (units / "lay-xrdp-c1-layout.service").touch()
        self.stub("systemctl", "exit 0")

        def control(action, **overrides):
            return subprocess.run(["bash", self.cmd, action], env=dict(env, **overrides),
                                  text=True, capture_output=True, timeout=5).returncode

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
