"""Contract of the explicit, isolated Ptyxis GTK4 launcher."""
from pathlib import Path
import subprocess
import tempfile
import unittest


LAUNCH = Path(__file__).resolve().parents[1] / "scripts/compat/lay-ptyxis-kde-xrdp"
SESSION = dict(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
               XRDP_SESSION="9000", GTK_IM_MODULE="ibus", SHELL="/bin/sh")


class PtyxisXrdp(unittest.TestCase):
    def run_launcher(self, *args, **changes):
        with tempfile.TemporaryDirectory() as work:
            app = Path(work) / "ptyxis"
            app.write_text("""#!/bin/sh
set -eu
test "$IBUS_ENABLE_SYNC_MODE" = 1 && test "$1" = --standalone && test "$2" = -- || exit 3
shift 2
exec "$@"
""")
            app.chmod(0o700)
            source = LAUNCH.read_text()
            self.assertEqual(source.count("/usr/bin/ptyxis"), 1)
            return subprocess.run(
                ["/bin/sh", "-c", source.replace("/usr/bin/ptyxis", str(app)), "lay", *args],
                env={**SESSION, **changes}, cwd=work, text=True, capture_output=True,
                timeout=3, check=False)

    def test_scoped_environment_and_quoted_arguments(self):
        for env, expected in (({}, "unset"), ({"IBUS_ENABLE_SYNC_MODE": "0"}, "0"),
                              ({"IBUS_ENABLE_SYNC_MODE": ""}, "")):
            with self.subTest(env=env):
                child = self.run_launcher(
                    "--", "/bin/sh", "-c",
                    'printf "%s|%s" "${IBUS_ENABLE_SYNC_MODE-unset}" "$1"',
                    "child", "a b $c", **env)
                self.assertEqual(child.returncode, 0, child.stderr)
                self.assertEqual(child.stdout, expected + "|a b $c")

    def test_unrelated_sessions_do_not_start_the_adapter(self):
        for changes in (dict(XDG_CURRENT_DESKTOP="GNOME"), dict(XDG_SESSION_TYPE="wayland"),
                        dict(XRDP_SESSION=""), dict(GTK_IM_MODULE="other"),
                        dict(WAYLAND_DISPLAY="wayland-0")):
            with self.subTest(changes=changes):
                self.assertEqual(self.run_launcher("/bin/true", **changes).returncode, 1)


if __name__ == "__main__":
    unittest.main()
