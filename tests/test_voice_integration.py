"""Local dictation and license checks. No real desktop, microphone or downloads."""
from __future__ import annotations

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
PACK = "en-ru-uk-fd84d0d9"
WEIGHTS = ("en-ru-uk.tzf.gz", "silero_vad.onnx.gz")
UI = ROOT / "extension/lay@radislabus-star.github.io/dictation.js"
HAS_WINDOW = all(shutil.which(x) for x in ("dbus-run-session", "xvfb-run", "gjs"))


def isolated_session(home, *args):
    env = dict(PATH=os.environ["PATH"], HOME=home, XDG_RUNTIME_DIR=home,
               LAY_TEST_DICTATION_ISOLATED="1", LANG="C.UTF-8", GTK_A11Y="none",
               GSETTINGS_BACKEND="memory", GDK_BACKEND="x11", GSK_RENDERER="cairo",
               GIO_USE_VFS="local")
    return subprocess.run(["xvfb-run", "-a", "dbus-run-session", "--", *args],
                          cwd=ROOT, env=env, timeout=35, text=True, capture_output=True)


class VoiceContract(unittest.TestCase):
    def test_license_metadata_agrees_with_manifest(self):
        package = (ROOT / "Cargo.toml").read_text().split("\n[", 1)[0].splitlines()
        identifier = "GPL-3.0-or-later"
        self.assertIn(f'license = "{identifier}"', package)
        self.assertFalse(any(line.startswith("license-file") for line in package))
        self.assertEqual(
            hashlib.sha256((ROOT / "LICENSE").read_bytes()).hexdigest(),
            "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986",
        )
        for name in ("README.md", "README.en.md"):
            doc = (ROOT / name).read_text()
            self.assertIn(identifier, doc)
            self.assertIn("data/prediction/LICENSE.txt", doc)
            self.assertIn("vendor/zbus_utils/LICENSE", doc)
        xml = ET.parse(ROOT / "scripts/proof/ime-client/component/lay.xml.template")
        self.assertEqual([x.text for x in xml.iter("license")], [identifier] * 3)

    @unittest.skipUnless(HAS_WINDOW, "requires GJS and an isolated X server")
    def test_installed_entry_finishes_status_and_honors_sigterm(self):
        # Entering app.run() from a top-level await can starve subprocess callbacks
        # in GJS. An import of the window alone cannot exercise this path.
        with tempfile.TemporaryDirectory() as home:
            cli = Path(home) / ".local/lib/lay/bin/lay"
            cli.parent.mkdir(parents=True)
            cli.write_text('#!/bin/sh\n[ "$1" = --voice-status ] || exit 1\necho ready\n: > "$HOME/checked"\n')
            cli.chmod(0o700)
            probe = """
import pathlib, subprocess, sys, time
with subprocess.Popen(["gjs", "-m", sys.argv[1]]) as proc:
    try:
        for _ in range(250):
            if (pathlib.Path.home() / "checked").exists():
                break
            time.sleep(.02)
        else:
            raise RuntimeError("no local model check")
        time.sleep(.15)
        proc.terminate()
        if proc.wait(timeout=4) != 143:
            raise RuntimeError("unclean exit")
    finally:
        if proc.poll() is None:
            proc.kill()
"""
            result = isolated_session(home, sys.executable, "-c", probe, UI)
            self.assertEqual(result.returncode, 0, result.stderr[-1800:])

    @unittest.skipUnless(HAS_WINDOW, "requires GJS and an isolated X server")
    def test_isolated_dialog(self):
        # Only the test's synthetic subprocess factory can provide audio.
        with tempfile.TemporaryDirectory() as home:
            for mode in ("pipewire", "signal", "legacy"):
                with self.subTest(mode=mode):
                    result = isolated_session(home, "gjs", "-m", "tests/dictation_ui.js", mode)
                    self.assertEqual(result.returncode, 0, result.stderr[-2500:])
                    self.assertIn("Dictation UI checks passed", result.stdout)

    @unittest.skipUnless(os.environ.get("LAY_TEST_DICTATION_BIN"), "provide the isolated CLI binary")
    def test_offline_cli(self):
        cli = Path(os.environ["LAY_TEST_DICTATION_BIN"]).resolve(strict=True)
        with tempfile.TemporaryDirectory() as home:
            def invoke(*args, audio=b"", ok=True):
                result = subprocess.run([cli, *args], input=audio, capture_output=True,
                                        env={"HOME": home, "LANG": "C.UTF-8"}, timeout=10)
                self.assertEqual(result.returncode == 0, ok, result.stderr)
                return result.stdout.decode().strip()

            self.assertEqual(invoke("--voice-status"), "missing")
            invoke("--voice-stream", "ru", audio=b"\0" * 640, ok=False)
            invoke("--voice-stream", "en", audio=b"\0", ok=False)
            invoke("--voice-status", "--clipboard", ok=False)
            self.assertEqual(list(Path(home).iterdir()), [])
            cache = Path(home) / ".local/share/lay/tinyasr" / PACK
            cache.mkdir(parents=True)
            blob = cache / WEIGHTS[0]
            blob.write_bytes(b"unfinished")
            self.assertEqual(invoke("--voice-status"), "damaged")
            blob.unlink()
            blob.symlink_to("/dev/zero")
            invoke("--voice-status", ok=False)
            blob.unlink()
            os.mkfifo(blob)
            invoke("--voice-status", ok=False)
            self.assertEqual(invoke("ghbdtn"), "привет")


if __name__ == "__main__":
    unittest.main()
