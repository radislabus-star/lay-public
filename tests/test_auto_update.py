"""Isolated update-mode install and actual frontend command adapters."""
import configparser
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
UUID = "lay@radislabus-star.github.io"


class AutoUpdateResourceTests(unittest.TestCase):
    def test_build_can_use_its_existing_bounded_memory_budget(self):
        unit = configparser.ConfigParser(interpolation=None, strict=False)
        unit.read(ROOT / "systemd/lay-auto-update.service")
        service = unit["Service"]
        # A 3GiB soft ceiling made the actual compiler reclaim continuously
        # while its unchanged 4GiB hard budget still had room.
        self.assertIn(service.get("MemoryHigh", "infinity"),
                      ("infinity", service["MemoryMax"]))
        self.assertEqual(service["MemoryMax"], "4G")
        self.assertEqual(service["MemorySwapMax"], "256M")
        self.assertEqual(service["CPUQuota"], "100%")


class UpdateInstallTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="lay-update-install-")
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.home = self.base / "home"
        self.bin = self.home / ".local/bin"
        self.bin.mkdir(parents=True)
        self.source = self.base / "source"
        self.source.mkdir()
        self.env = dict(os.environ, HOME=str(self.home),
                        PATH=str(self.bin) + os.pathsep + os.environ["PATH"])
        shutil.copy2(ROOT / "install.sh", self.source / "install.sh")
        shutil.copy2(ROOT / "update.sh", self.source / "update.sh")
        shutil.copy2(ROOT / "Cargo.toml", self.source / "Cargo.toml")
        self.shell(self.bin / "cargo", "exit 0")
        for name in ("RUSTC", "CARGO_BUILD_RUSTC", "LAY_RUST_TOOLCHAIN"):
            self.env.pop(name, None)
        self.shell(self.bin / "rustc", "echo rustc 1.89.0")
        self.shell(self.bin / "systemctl",
                   'test "$*" = "--user daemon-reload" || exit 93\necho reload >> "$HOME/calls"')
        self.shell(self.bin / "update-desktop-database", "exit 0")
        for forbidden in ("sudo", "ibus", "gnome-extensions"):
            self.shell(self.bin / forbidden, 'echo forbidden >> "$HOME/forbidden"; exit 94')
        scripts = {
            "resolve-l2-package.sh": (
                'test "$#" = 1 && test "$1" = --plan-installed-v90 || exit 95\n'
                'echo resolve >> "$HOME/calls"; echo unused-package'
            ),
            "build-release-binaries.sh": 'echo build >> "$HOME/calls"; mkdir -p target/release; touch target/release/lay target/release/lay-daemon',
            "install-l2-transition-phase.sh": 'echo transition >> "$HOME/calls"',
            "install-l2-lexical-phase.sh": 'echo lexical >> "$HOME/calls"',
            "install-l3-context-phase.sh": 'echo context >> "$HOME/calls"',
            "install-release-binaries.sh": 'echo binaries >> "$HOME/calls"',
            "install-session-services.sh": 'test "$1" = --update; echo session-services >> "$HOME/calls"',
        }
        for name, body in scripts.items():
            self.shell(self.source / "scripts" / name, body)
        shutil.copy2(ROOT / "scripts/cargo-guard.sh", self.source / "scripts")
        shutil.copy2(ROOT / "scripts/lay_session.py", self.source / "scripts")
        (self.source / "scripts/compat").mkdir()
        shutil.copy2(ROOT / "scripts/compat/lay_xrdp_refresh.py", self.source / "scripts/compat")
        (self.source / "scripts/lay_update_runtime.py").write_text(
            'from pathlib import Path\nimport sys\n'
            '(Path.home() / "verified").write_text(sys.argv[1])\n')
        for name in ("lay-runtime-control.sh", "lay-kde-tray.py", "lay-host-vm-guard.sh"):
            self.shell(self.source / "scripts" / name, "exit 0")
        for name in ("lay-auto-update.service", "lay-auto-update.timer"):
            path = self.source / "systemd" / name
            path.parent.mkdir(exist_ok=True)
            shutil.copy2(ROOT / "systemd" / name, path)
        extension = self.source / "extension" / UUID
        extension.mkdir(parents=True)
        shutil.copytree(ROOT / "extension" / UUID / "icons", extension / "icons")
        shutil.copy2(ROOT / "extension" / UUID / "stylesheet.css", extension)
        (extension / "metadata.json").write_text("{}")
        (extension / "extension.js").write_text("// entry")
        (extension / "tray_support.js").write_text("// helper")
        shutil.copy2(ROOT / "extension/lay-settings.desktop", self.source / "extension")
        self.personal = self.home / ".local/share/lay/personal.json"
        self.personal.parent.mkdir(parents=True)
        self.personal.write_text('{"manual_corrections": 3}')

    def shell(self, path, body):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#!/bin/bash\n" + body + "\n")
        path.chmod(0o755)

    def install(self):
        return subprocess.run(["bash", str(self.source / "install.sh"), "--update"],
                              env=self.env, text=True, capture_output=True, timeout=15)

    @unittest.skipUnless(shutil.which("gio"), "requires a desktop entry launcher")
    def test_desktop_entries_preserve_a_literal_home(self):
        home = self.base / 'Иван & 100%u | $USER "Lab"'
        self.home.rename(home)
        commands = home / ".local/bin"
        self.env.update(HOME=str(home), PATH=str(commands) + os.pathsep + os.environ["PATH"],
                        XDG_DATA_HOME=str(home / ".local/share"),
                        DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(self.base / "no-bus"))
        self.env.pop("DISPLAY", None)
        self.env.pop("WAYLAND_DISPLAY", None)
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        settings = home / ".local/share/applications/io.github.radislabus_star.LaySettings.desktop"
        module = home / ".local/share/gnome-shell/extensions" / UUID / "settings.js"
        self.shell(commands / "gjs", 'printf "%s\\n" "$@" > "$HOME/argv"')
        self.assert_desktop_command(settings, ["-m", str(module)])
        icon = "io.github.radislabus_star.LaySettings"
        self.assertIn("Icon=" + icon, settings.read_text().splitlines())
        installed = home / ".local/share/icons/hicolor/scalable/apps" / (icon + ".svg")
        source = ROOT / "extension" / UUID
        self.assertEqual(installed.read_bytes(), (source / "icons/lay.svg").read_bytes())
        for path in [source / "stylesheet.css", *(source / "icons").glob("*.svg")]:
            self.assertEqual((module.parent / path.relative_to(source)).read_bytes(), path.read_bytes())

        result = self.autostart()
        self.assertEqual(result.returncode, 0, result.stderr)
        entry = home / ".config/autostart/lay-kde-tray.desktop"
        self.shell(self.source / "scripts/lay-kde-tray.py",
                   'printf "%s\\n" "$0" "$#" > "$HOME/argv"')
        self.assert_desktop_command(entry, [str(commands / "lay-kde-tray"), "0"])

    def test_update_refreshes_only_existing_default_lay_icons(self):
        entry = self.home / ".config/autostart/lay-kde-tray.desktop"
        component = self.home / ".local/share/ibus/component/lay-ime.xml"
        for path in (entry, component):
            path.parent.mkdir(parents=True, exist_ok=True)
        desktop = b"[Desktop Entry]\r\nIcon=input-keyboard\r\nHidden=true\r\n[Desktop Action other]\r\nIcon=input-keyboard\r\n"
        xml = (b"<component><name>org.freedesktop.IBus.Lay</name><engines>"
               b"<engine><name>lay-ime-us</name><icon>input-keyboard</icon></engine>"
               b"<engine><name>lay-ime-ru</name><icon>input-keyboard</icon></engine>"
               b"<engine><name>other</name><icon>input-keyboard</icon></engine></engines></component>")
        entry.write_bytes(desktop)
        component.write_bytes(xml)
        component.chmod(0o600)
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stderr)
        icon = b"io.github.radislabus_star.LaySettings"
        self.assertEqual(entry.read_bytes(), desktop.replace(b"input-keyboard", icon, 1))
        self.assertEqual(component.read_bytes(), xml.replace(b"input-keyboard", icon, 2))
        self.assertEqual(component.stat().st_mode & 0o777, 0o600)

        entry.unlink()
        custom = xml.replace(b"input-keyboard", b"user-icon")
        component.write_bytes(custom)
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(entry.exists())
        self.assertEqual(component.read_bytes(), custom)

    def autostart(self):
        # Use the actual Plasma autostart writer without the fresh install
        # operations on system packages, IBus and session services.
        installer = (self.source / "install.sh").read_text()
        writer = installer[:installer.index("detect_package_manager()")]
        script = self.source / "autostart.sh"
        script.write_text(writer + "\ninstall_kde_autostart\n")
        return subprocess.run(["bash", script], env=self.env, timeout=5,
                              capture_output=True, text=True)

    def test_desktop_entries_preserve_linked_files(self):
        for entry, action in (
                (".local/share/applications/io.github.radislabus_star.LaySettings.desktop", self.install),
                (".config/autostart/lay-kde-tray.desktop", self.autostart)):
            dest = self.home / entry
            dest.parent.mkdir(parents=True, exist_ok=True)
            for link in ("symlink", "hardlink"):
                with self.subTest(entry=entry, link=link):
                    target = self.base / "untouched"
                    target.write_text("original")
                    if link == "symlink":
                        dest.symlink_to(target)
                    else:
                        os.link(target, dest)
                    try:
                        result = action()
                        self.assertEqual(target.read_text(), "original")
                        self.assertTrue(dest.samefile(target))
                        self.assertNotEqual(result.returncode, 0)
                    finally:
                        dest.unlink()

            dest.write_text("previous")
            dest.chmod(0o600)
            result = action()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(dest.stat().st_mode & 0o777, 0o600)
            self.assertIn("[Desktop Entry]", dest.read_text())

    def assert_desktop_command(self, desktop, expected):
        path = Path(self.env["HOME"]) / "argv"
        path.unlink(missing_ok=True)
        result = subprocess.run(["gio", "launch", desktop], env=self.env, timeout=5,
                                text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        deadline = time.monotonic() + 2
        while time.monotonic() < deadline and (not path.exists() or path.stat().st_size == 0):
            time.sleep(0.01)
        self.assertTrue(path.is_file(), desktop)
        self.assertEqual(path.read_text().splitlines(), expected)

    def test_update_reuses_install_owners_without_initial_setup_or_learning_cleanup(self):
        result = self.install()
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertEqual(["resolve", "reload", "build", "transition", "lexical", "context", "binaries", "session-services"],
                         (self.home / "calls").read_text().splitlines())
        self.assertFalse((self.home / "forbidden").exists())
        self.assertFalse((self.home / ".local/share/ibus").exists())
        self.assertEqual('{"manual_corrections": 3}', self.personal.read_text())
        owner = self.home / ".local/lib/lay/update.sh"
        self.assertTrue(owner.is_file())
        self.assertFalse(owner.is_symlink())
        self.assertEqual(owner, (self.bin / "lay-update").resolve())
        self.assertEqual((ROOT / "update.sh").read_bytes(), owner.read_bytes())
        self.assertEqual('repair', (self.home / "verified").read_text())
        self.assertTrue((self.home / ".config/systemd/user/lay-auto-update.timer").exists())

    def test_model_mismatch_preserves_timer_and_service_before_reload(self):
        units = self.home / ".config/systemd/user"
        units.mkdir(parents=True, exist_ok=True)
        paths = [units / ("lay-auto-update." + ext) for ext in ("timer", "service")]
        for path in paths:
            path.write_text("previous " + path.name)
        self.shell(self.source / "scripts/resolve-l2-package.sh",
                   'echo resolve >> "$HOME/calls"; exit 55')
        result = self.install()
        self.assertEqual(55, result.returncode, result.stderr)
        self.assertEqual(["resolve"], (self.home / "calls").read_text().splitlines())
        for path in paths:
            self.assertEqual("previous " + path.name, path.read_text())

    def test_v90_repair_survives_build_and_component_retries(self):
        scripts = self.source / "scripts"
        for name in ("resolve-l2-package.sh", "l2-package-contract.sh", "compat/lay_l2_repair.py"):
            shutil.copy2(ROOT / "scripts" / name, scripts / name)
        shutil.copytree(ROOT / "data/l2", self.source / "data/l2")
        for name in list(self.env):
            if name.startswith(("LAY_L2_", "LAY_L11_")):
                del self.env[name]
        models = self.personal.parent / "nanda_wave/l2"
        models.mkdir(parents=True)
        base = b"fixture"
        (models / "LAY-L2-RU-FULL-v13.bin").write_bytes(base)
        self.env.update(LAY_L2_OFFLINE="1", LAY_L2_PACKAGE_BYTES=str(len(base)),
                        LAY_L2_PACKAGE_SHA256=hashlib.sha256(base).hexdigest())
        model = models / "LAY-L2-PRODUCTIVE-PARADIGM-v90.p2m"
        model.write_bytes(b"old")
        previous = models.stat().st_ino
        build = scripts / "build-release-binaries.sh"
        original = build.read_bytes()
        self.shell(build, "exit 68")
        self.assertEqual(self.install().returncode, 68)
        self.assertEqual(models.stat().st_ino, previous)
        build.write_bytes(original)
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XRDP_SESSION="5012",
                        XDG_SESSION_ID="c12", XDG_SESSION_TYPE="x11", DISPLAY=":22")
        (scripts / "compat/lay_xrdp_refresh.py").write_text(
            "import sys\nfrom pathlib import Path\nfrom lay_l2_repair import repair\n"
            "assert sys.argv[1:3] == ['--install', '--repair-v90']\n"
            f"assert Path({str(model)!r}).read_bytes() == b'old'\n"
            "with repair(*sys.argv[3:]):\n"
            f"    assert Path({str(model)!r}).read_bytes() != b'old'\n"
            "    raise SystemExit(75)\n"
        )
        self.assertEqual(self.install().returncode, 75)
        self.assertEqual(models.stat().st_ino, previous)
        self.assertEqual(model.read_bytes(), b"old")
        self.assertFalse(model.with_suffix(".p2r").exists())
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", XRDP_SESSION="")
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stderr)
        for path in (model, model.with_suffix(".p2r")):
            self.assertEqual(path.read_bytes(), (ROOT / "data/l2" / path.name).read_bytes())
        self.assertEqual(self.personal.read_text(), '{"manual_corrections": 3}')

    def test_directory_at_menu_command_refuses_install_before_replacing_binaries(self):
        destination = self.bin / "lay-update"
        destination.mkdir()
        result = self.install()
        self.assertNotEqual(0, result.returncode)
        self.assertIn("lay-update", result.stderr)
        self.assertEqual([], list(destination.iterdir()))
        self.assertNotIn("binaries", (self.home / "calls").read_text())

    def test_xrdp_installer_prepares_before_cutover_and_stops_on_failed_activation(self):
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XRDP_SESSION="5012",
                        XDG_SESSION_ID="c12", XDG_SESSION_TYPE="x11", DISPLAY=":22")
        helper = self.source / "scripts/compat/lay_xrdp_refresh.py"
        helper.parent.mkdir(exist_ok=True)
        helper.write_text(
            "import sys, pathlib\n"
            "assert sys.argv[1:] == ['--install']\n"
            "with (pathlib.Path.home() / 'calls').open('a') as f: f.write('cutover\\n')\n"
            "sys.exit(75)\n")
        result = self.install()
        self.assertEqual(result.returncode, 75, result.stdout + result.stderr)
        calls = (self.home / 'calls').read_text().splitlines()
        self.assertEqual(calls[-1], "cutover")
        self.assertIn("build", calls)
        self.assertNotIn("binaries", calls)
        self.assertNotIn("session-services", calls)
        self.assertEqual('{"manual_corrections": 3}', self.personal.read_text())

    def test_legacy_soft_budget_is_replaced_before_compilation(self):
        old = self.home / '.config/systemd/user/lay-auto-update.service'
        old.parent.mkdir(parents=True)
        old.write_text((self.source / 'systemd/lay-auto-update.service').read_text()
                       + '\nMemoryHigh=3G\n')
        policy = {'MemoryHigh': '3G', 'MemoryMax': '4G',
                  'MemorySwapMax': '256M', 'CPUQuota': '100%'}
        (self.home / 'live-budget.json').write_text(json.dumps(policy))
        self.shell(self.bin / 'systemctl', '''set -e
test "$*" = "--user daemon-reload" || exit 93
python3 - "$HOME/.config/systemd/user/lay-auto-update.service" "$HOME/live-budget.json" <<'UNIT_BUDGET_PY'
import configparser,json,sys
unit=configparser.ConfigParser(interpolation=None,strict=False)
unit.read(sys.argv[1]);service=unit['Service']
keys=('MemoryHigh','MemoryMax','MemorySwapMax','CPUQuota')
with open(sys.argv[2],'w') as stream:
    json.dump({key:service.get(key,'infinity') for key in keys},stream)
UNIT_BUDGET_PY
echo reload >> "$HOME/calls"
''')
        self.shell(self.source / 'scripts/build-release-binaries.sh', '''set -e
python3 - "$HOME/live-budget.json" <<'BUILD_BUDGET_PY'
import json,sys
with open(sys.argv[1]) as stream:budget=json.load(stream)
assert budget['MemoryHigh'] in ('infinity','4G'), 'legacy soft limit still active before compilation'
assert budget['MemoryMax']=='4G'
assert budget['MemorySwapMax']=='256M'
assert budget['CPUQuota']=='100%'
BUILD_BUDGET_PY
echo build >> "$HOME/calls"
mkdir -p target/release
touch target/release/lay target/release/lay-daemon
''')
        result = self.install()
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertFalse((self.home / 'forbidden').exists())
        self.assertEqual('{"manual_corrections": 3}', self.personal.read_text())
        calls = (self.home / 'calls').read_text().splitlines()
        self.assertLess(calls.index('reload'), calls.index('build'))

    def test_existing_rustup_environment_precedes_system_cargo(self):
        self.shell(self.home / ".cargo/bin/cargo", "exit 0")
        self.shell(self.home / ".cargo/bin/rustc", 'echo "rustc 1.97.1 (rustup-existing)"')
        (self.home / ".cargo/env").write_text(
            'export PATH="$HOME/.cargo/bin:$PATH"\n')
        self.shell(self.source / "scripts/build-release-binaries.sh", '''set -e
if [ "$(command -v cargo)" != "$HOME/.cargo/bin/cargo" ]; then
    echo 'existing rustup environment not loaded before compiler' >&2
    exit 92
fi
test "$(rustc --version)" = "rustc 1.97.1 (rustup-existing)"
echo build >> "$HOME/calls"
mkdir -p target/release
touch target/release/lay target/release/lay-daemon
''')
        result = self.install()
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertFalse((self.home / "forbidden").exists())
        self.assertEqual('{"manual_corrections": 3}', self.personal.read_text())

    def test_selected_rust_is_checked_before_update_side_effects(self):
        self.env.pop("RUSTUP_AUTO_INSTALL", None)
        self.shell(self.bin / "cargo", """
test "${RUSTUP_AUTO_INSTALL-unset}" = "${EXPECTED_AUTO_INSTALL-unset}" || exit 91
case "$*" in
    --version|"+new --version"|"+broken --version") echo cargo 1.100.0 ;;
    *) exit 92 ;;
esac""")
        self.shell(self.bin / "rustc", """
test "${RUSTUP_AUTO_INSTALL-unset}" = "${EXPECTED_AUTO_INSTALL-unset}" || exit 91
case "$*" in
    --version) echo rustc 1.88.0 ;;
    "+new --version"|"+missing --version") echo rustc 1.100.0 ;;
    "+broken --version") echo unreadable ;;
    *) exit 92 ;;
esac""")
        old = self.home / "compiler override"
        self.shell(old, 'test "$*" = --version || exit 93; echo rustc 1.88.1')
        self.shell(self.source / "scripts/resolve-l2-package.sh", 'echo resolve >> "$HOME/calls"; exit 55')
        prior = self.home / ".config/systemd/user/lay-auto-update.service"
        prior.parent.mkdir(parents=True)
        prior.write_text("unchanged")
        for selected, override in (("", {}), ("missing", {}), ("broken", {}),
                                   ("new", {"RUSTC": str(old)}), ("new", {"CARGO_BUILD_RUSTC": str(old)})):
            with self.subTest(selected=selected, override=override):
                with patch.dict(self.env, LAY_RUST_TOOLCHAIN=selected, **override):
                    result = self.install()
                self.assertEqual(1, result.returncode, result.stderr)
                self.assertIn("1.89", result.stderr)
                self.assertFalse((self.home / "calls").exists())
                self.assertEqual("unchanged", prior.read_text())
        self.env["LAY_RUST_TOOLCHAIN"] = "new"
        for policy in (None, "0"):
            with self.subTest(auto_install=policy):
                if policy is not None:
                    self.env.update(RUSTUP_AUTO_INSTALL=policy, EXPECTED_AUTO_INSTALL=policy)
                result = self.install()
                self.assertEqual(55, result.returncode, result.stderr)
                calls = self.home / "calls"
                self.assertEqual(["resolve"], calls.read_text().splitlines())
                calls.unlink()

    def test_build_failure_precedes_binary_and_updater_replacement(self):
        self.shell(self.source / "scripts/build-release-binaries.sh", "exit 44")
        result = self.install()
        self.assertEqual(44, result.returncode, result.stdout + result.stderr)
        self.assertFalse((self.home / ".local/lib/lay/update.sh").exists())
        self.assertNotIn("binaries", (self.home / "calls").read_text())
        self.assertFalse((self.home / "forbidden").exists())


class LoadedExtensionTests(unittest.TestCase):
    def check(self, mode, reload=False, probe=False):
        with tempfile.TemporaryDirectory(prefix="lay-loaded-menu-") as directory:
            home = Path(directory)
            extension = ROOT / "extension" / UUID
            installed = home / ".local/share/gnome-shell/extensions" / UUID
            shutil.copytree(extension, installed)
            commands = home / "bin"
            commands.mkdir()
            version = json.loads((extension / "metadata.json").read_text())["version-name"]
            stubs = {
                "gnome-extensions": (
                    'case "$*" in\n'
                    '  "list --enabled") test "$TEST_ENDPOINT" = disabled || echo "$UUID";;\n'
                    '  "list --disabled") if test "$TEST_ENDPOINT" = disabled || test -e "$HOME/off"; then echo "$UUID"; fi;;\n'
                    '  "help reload") exit 1;;\n'
                    '  disable*) touch "$HOME/toggled" "$HOME/off";;\n'
                    '  enable*) test "$TEST_ENDPOINT" != interrupted || exit 17; rm -f "$HOME/off";;\n'
                    '  *) touch "$HOME/toggled";;\n'
                    'esac'
                ),
                "gsettings": "echo false",
                "sleep": "exit 0",
                "gdbus": (
                    'if [[ "$*" == *"ScreenSaver.GetActive"* ]]; then\n'
                    '  [[ "$TEST_ENDPOINT" == headless* ]] && exit 1\n'
                    '  if test "$TEST_ENDPOINT" = ambiguous; then echo "(true,)"; exit 1; fi\n'
                    '  if test "$TEST_ENDPOINT" = malformed; then echo "(true, false)"; exit 0; fi\n'
                    '  if test "$TEST_ENDPOINT" = pending-off; then echo "(true,)"; exit 0; fi\n'
                    '  if test "$TEST_ENDPOINT" = locked; then echo "(true,)"; else echo "(false,)"; fi\n'
                    '  exit 0\nfi\n'
                    'n=$(cat "$HOME/probes" 2>/dev/null || echo 0); n=$((n+1)); '
                    'echo "$n" > "$HOME/probes"\n'
                    'case "$TEST_ENDPOINT" in\n'
                    'missing|headless-inactive) exit 1;;\n'
                    'delayed) test "$n" -ge 3 || exit 1;;\n'
                    'wrong) echo "(\x271.0.0\x27,)"; exit 0;;\n'
                    'esac\nprintf "(\x27%s\x27,)\\n" "$TEST_VERSION"'
                ),
            }
            for name, body in stubs.items():
                path = commands / name
                path.write_text("#!/bin/bash\n" + body + "\n")
                path.chmod(0o755)
            if mode == "pending-off":
                marker = home / "state/lay/gnome-reload-pending"
                marker.parent.mkdir(parents=True)
                marker.touch()
            args = ["--check-locked"] if probe else (["--reload"] if reload else [])
            result = subprocess.run(
                ["bash", str(ROOT / "scripts/check-gnome-extension-runtime.sh"), *args],
                env=dict(os.environ, HOME=str(home), XDG_STATE_HOME=str(home / "state"), TEST_ENDPOINT=mode, UUID=UUID,
                         TEST_VERSION=version, PATH=str(commands) + os.pathsep + os.environ["PATH"]),
                text=True, capture_output=True, timeout=15)
            if probe:
                self.assertFalse((home / "probes").exists())
                if mode == "pending-off":
                    self.assertTrue(marker.exists())
            if probe or mode in ("locked", "disabled", "headless-inactive"):
                self.assertFalse((home / "toggled").exists())
            if mode == "interrupted":
                self.assertNotEqual(result.returncode, 0)
                self.assertTrue((home / "off").is_file())
                result = subprocess.run(result.args, env=dict(
                    os.environ, HOME=str(home), XDG_STATE_HOME=str(home / "state"), TEST_ENDPOINT=mode, UUID=UUID,
                    TEST_VERSION=version, PATH=str(commands) + os.pathsep + os.environ["PATH"]),
                    text=True, capture_output=True, timeout=15)
            return result

    def test_missing_loaded_endpoint_is_failure_even_when_files_match(self):
        for reload in (False, True):
            with self.subTest(reload=reload):
                result = self.check("missing", reload=reload)
                self.assertNotEqual(0, result.returncode, result.stdout + result.stderr)
                self.assertIn("DBus endpoint did not respond", result.stderr)
                self.assertNotIn("runtime: OK", result.stdout)

    def test_async_reload_waits_for_loaded_version(self):
        result = self.check("delayed", reload=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("runtime: OK", result.stdout)

    def test_lock_probe_needs_unambiguous_lock_and_no_interrupted_reload(self):
        for mode in ("locked", "ready", "headless-inactive", "ambiguous", "malformed", "pending-off"):
            with self.subTest(mode=mode):
                result = self.check(mode, probe=True)
                self.assertEqual(result.returncode, 0 if mode == "locked" else 1)
                self.assertEqual(result.stdout.strip(), "locked" if mode == "locked" else "")

    def test_locked_gnome_defers_refresh_without_toggling_extension(self):
        result = self.check("locked", reload=True)
        self.assertEqual(75, result.returncode, result.stdout + result.stderr)
        self.assertNotIn("runtime: OK", result.stdout)

    def test_deliberately_disabled_extension_stays_disabled(self):
        result = self.check("disabled", reload=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("disabled", result.stdout)
        self.assertNotIn("runtime: OK", result.stdout)

    def test_interrupted_reload_cannot_be_mistaken_for_a_disabled_extension(self):
        result = self.check("interrupted", reload=True)
        self.assertNotEqual(0, result.returncode)
        self.assertNotIn("runtime: OK", result.stdout)

    def test_headless_reload_requires_a_responding_extension(self):
        self.assertEqual(0, self.check("headless", reload=True).returncode)
        self.assertEqual(75, self.check("headless-inactive", reload=True).returncode)

    def test_stale_loaded_version_is_failure(self):
        result = self.check("wrong", reload=True)
        self.assertNotEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("loaded extension version drift", result.stderr)


class FrontendAdapters(unittest.TestCase):
    @unittest.skipUnless(shutil.which("gjs"), "requires GJS on the remote test host")
    def test_old_cached_loader_imports_missing_hint_and_each_generation_is_fresh(self):
        with tempfile.TemporaryDirectory(prefix="lay-old-loader-") as directory:
            home = Path(directory)
            installed = home / ".local/share/gnome-shell/extensions" / UUID / "ime_hint_style.js"
            installed.parent.mkdir(parents=True)
            installed.write_text("export const marker = 'one';\n")
            first, second = home / "first", home / "second"
            first.mkdir()
            second.mkdir()
            for name in ("lay-impl.js", "tray_support.js", "dbus_service.js", "recent_actions_menu.js"):
                (first / name).write_text("// original loader stages this module\n")
            (second / "lay-impl.js").touch()
            module = (ROOT / "extension" / UUID / "tray_support.js").as_uri()
            script = home / "check.js"
            script.write_text(
                "import Gio from 'gi://Gio';\n"
                f"import {{importImeHintStyle}} from {json.dumps(module)};\n"
                f"const first = {json.dumps((first / 'lay-impl.js').as_uri())};\n"
                f"const second = {json.dumps((second / 'lay-impl.js').as_uri())};\n"
                "const values = [(await importImeHintStyle(first)).marker];\n"
                f"Gio.File.new_for_path({json.dumps(str(installed))}).replace_contents(\n"
                "new TextEncoder().encode(\"export const marker = 'two';\\n\"),\n"
                "null, false, Gio.FileCreateFlags.REPLACE_DESTINATION, null);\n"
                "values.push((await importImeHintStyle(first)).marker);\n"
                "values.push((await importImeHintStyle(second)).marker);\n"
                "print(JSON.stringify(values));\n")
            result = subprocess.run(["gjs", "-m", str(script)],
                                    env=dict(os.environ, HOME=str(home)),
                                    text=True, capture_output=True, timeout=15)
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            self.assertEqual(["one", "one", "two"], json.loads(result.stdout))
            self.assertEqual("export const marker = 'one';\n", (first / "ime_hint_style.js").read_text())

    def test_kde_adapter_executes_one_installed_owner_and_propagates_errors(self):
        spec = importlib.util.spec_from_file_location("lay_kde_update", ROOT / "scripts/lay-kde-tray.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        for action, output, error, code, expected in (
            ("--auto-status", "enabled\n", "", 0, True),
            ("--auto-disable", "disabled\n", "", 0, False),
            ("--auto-enable", "", "bus failed", 1, None),
            ("--auto-status", "unexpected", "", 0, None),
        ):
            with self.subTest(action=action, output=output):
                result = subprocess.CompletedProcess([], code, output, error)
                with patch.object(module.subprocess, "run", return_value=result) as run:
                    state, message = module.auto_update_control(action)
                    self.assertIs(state, expected)
                    self.assertEqual([str(Path.home() / ".local/bin/lay-update"), action],
                                     run.call_args.args[0])
                    self.assertEqual(5, run.call_args.kwargs["timeout"])
                    if expected is None:
                        self.assertTrue(message)

    @unittest.skipUnless(shutil.which("gjs"), "requires GJS on the remote test host")
    def test_gnome_async_adapter_executes_installed_owner_and_propagates_errors(self):
        with tempfile.TemporaryDirectory(prefix="lay-gnome-update-") as directory:
            home = Path(directory)
            updater = home / ".local/bin/lay-update"
            updater.parent.mkdir(parents=True)
            updater.write_text('#!/bin/bash\ncase "$1" in\n'
                               '--auto-status) echo enabled ;;\n'
                               '--auto-disable) echo disabled ;;\n'
                               '--auto-enable) echo "bus failed" >&2; exit 1 ;;\n'
                               '*) echo invalid ;;\nesac\n')
            updater.chmod(0o755)
            module = (ROOT / "extension" / UUID / "tray_support.js").as_uri()
            script = home / "check.js"
            script.write_text(
                "import GLib from 'gi://GLib';\n"
                f"import {{autoUpdateControl}} from {json.dumps(module)};\n"
                "const results = []; const loop = GLib.MainLoop.new(null, false);\n"
                "const actions = ['--auto-status', '--auto-disable', '--auto-enable', '--invalid'];\n"
                "function next() { if (!actions.length) { print(JSON.stringify(results)); loop.quit(); return; }\n"
                "autoUpdateControl(actions.shift(), state => {results.push(state); next();},\n"
                "error => {results.push(error); next();}); }\nnext(); loop.run();\n")
            result = subprocess.run(["gjs", "-m", str(script)],
                                    env=dict(os.environ, HOME=str(home)),
                                    text=True, capture_output=True, timeout=15)
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            states = json.loads(result.stdout)
            self.assertEqual([True, False], states[:2])
            self.assertIn("bus failed", states[2])
            self.assertTrue(states[3])


if __name__ == "__main__":
    unittest.main()
