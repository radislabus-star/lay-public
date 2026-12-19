"""An explicit Plasma XRDP launch must not rewrite the desktop environment."""
from pathlib import Path
import subprocess
import tempfile
import unittest

LAUNCH = Path(__file__).resolve().parents[1] / "scripts/compat/lay-gtk4-kde-xrdp"
SESSION = dict(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
               DISPLAY=":98", GTK_IM_MODULE="ibus", XRDP_SESSION="1")


class Gtk4Xrdp(unittest.TestCase):
    def run_launcher(self, *args, cwd=None, **changes):
        return subprocess.run([LAUNCH, *args], cwd=cwd, env={**SESSION, **changes},
                              text=True, capture_output=True, timeout=3, check=False)

    def test_only_forced_async_is_removed_in_the_child(self):
        for value in (None, "", "0", "1", "other"):
            with self.subTest(value=value):
                env = {} if value is None else {"IBUS_ENABLE_SYNC_MODE": value}
                child = self.run_launcher(
                    "/bin/sh", "-c",
                    'printf "%s|%s|%s|%s" "${IBUS_ENABLE_SYNC_MODE-unset}" "$GTK_IM_MODULE" "$1" "$2"; exit 42',
                    "probe", "a b $c", "--entry", **env)
                self.assertEqual(child.returncode, 42, child.stderr)
                expected = "unset" if value in (None, "0") else value
                self.assertEqual(child.stdout, expected + "|ibus|a b $c|--entry")

    def test_other_sessions_cannot_start_an_application(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "unexpected"
            for changes in (dict(XDG_CURRENT_DESKTOP="GNOME"),
                            dict(XDG_SESSION_TYPE="wayland"), dict(DISPLAY=""),
                            dict(XRDP_SESSION=""), dict(GTK_IM_MODULE="other"),
                            dict(WAYLAND_DISPLAY="wayland-0")):
                with self.subTest(changes=changes):
                    child = self.run_launcher("/usr/bin/touch", marker, **changes)
                    self.assertEqual(child.returncode, 1)
                    self.assertFalse(marker.exists())

    def test_non_executable_and_unqualified_paths_are_refused(self):
        for args in ((), ("true",), ("-c",), ("/",), ("/proc/version",)):
            with self.subTest(args=args):
                self.assertEqual(self.run_launcher(*args).returncode, 2)
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "probe").symlink_to("/usr/bin/touch")
            child = self.run_launcher("./probe", "unexpected", cwd=tmp)
            self.assertEqual(child.returncode, 2)
            self.assertFalse((Path(tmp) / "unexpected").exists())


if __name__ == "__main__":
    unittest.main()
