"""Exercise the V90 update resolver with isolated homes and pinned fixtures."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
MODEL = "LAY-L2-PRODUCTIVE-PARADIGM-v90.p2m"
RECOVERY = Path(MODEL).with_suffix(".p2r").name
PAIR = {MODEL: b"new V90 model\n", RECOVERY: b"new V90 index\n"}
OLD_PAIR = {name: data.replace(b"new", b"old") for name, data in PAIR.items()}
REPAIR = "--repair-installed-v90"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def file_state(path, *, include_ctime=False):
    info = path.lstat()
    contents = path.readlink() if path.is_symlink() else path.read_bytes()
    ctime = info.st_ctime_ns if include_ctime else None
    return contents, info.st_mode, info.st_ino, info.st_mtime_ns, ctime


def directory_state(directory):
    info = directory.stat()
    files = {path.name: file_state(path, include_ctime=True) for path in directory.iterdir()}
    return info.st_ino, info.st_mtime_ns, info.st_ctime_ns, files


class ProductiveRepairTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="lay-v90-repair-")
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        home = self.base / "home"
        self.env = {"HOME": str(home), "PATH": os.environ["PATH"], "LAY_L2_OFFLINE": "1"}
        wave = home / ".local/share/lay/nanda_wave"
        self.installed = wave / "l2"
        self.installed.mkdir(parents=True)
        self.neighbor = self.installed / "personal.json"
        self.neighbor.write_bytes(b'{"manual_corrections": 3}')

        self.canonical = self.installed / "LAY-L2-RU-FULL-v13.bin"
        v13 = b"verified canonical V13 fixture\n"
        self.canonical.write_bytes(v13)
        v9 = b"verified lexical V9 fixture\n"
        self.lexical = wave / "l1.1/V9.bin"
        self.lexical.parent.mkdir()
        self.lexical.write_bytes(v9)
        self.receipt = self.lexical.parent / "active.installed.json"
        self.receipt.write_text(json.dumps({
            "schema": "lay.l11.installed-package.v1",
            "format": "V9",
            "installed_artifact": str(self.lexical),
            "artifact_bytes": len(v9),
            "artifact_sha256": sha256(v9),
        }))

        scripts = self.base / "release/scripts"
        (scripts / "compat").mkdir(parents=True)
        for name in ("resolve-l2-package.sh", "l2-package-contract.sh", "compat/lay_l2_repair.py"):
            shutil.copy2(ROOT / "scripts" / name, scripts / name)
        with (scripts / "l2-package-contract.sh").open("a") as contract:
            contract.write(f'\nLAY_CANONICAL_L2_PACKAGE_BYTES="{len(v13)}"\n')
            contract.write(f'LAY_CANONICAL_L2_PACKAGE_SHA256="{sha256(v13)}"\n')
            for name, data in (("LAY_PRODUCTIVE_V90", PAIR[MODEL]),
                               ("LAY_RECOVERY_V90", PAIR[RECOVERY]), ("LAY_LEXICAL_V9", v9)):
                contract.write(f'{name}="{len(data)}:{sha256(data)}"\n')
        self.resolver = scripts / "resolve-l2-package.sh"
        self.bundled = scripts.parent / "data/l2"
        self.bundled.mkdir(parents=True)
        self.write_pair(self.bundled, PAIR)

    def write_pair(self, directory, payloads):
        for name in PAIR:
            path = directory / name
            if name in payloads:
                path.write_bytes(payloads[name])
            else:
                path.unlink(missing_ok=True)

    def resolve(self, *args, **overrides):
        return subprocess.run(
            ["bash", self.resolver, *args], env=dict(self.env, **overrides),
            capture_output=True, text=True, timeout=15,
        )

    def assert_resolves(self, *args):
        result = self.resolve(*args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), str(self.canonical))

    def assert_refuses_without_writes(self, *args, **overrides):
        before = directory_state(self.installed)
        result = self.resolve(*args, **overrides)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertEqual(directory_state(self.installed), before, result.stderr)
        return result.stderr

    def test_strict_refusal_and_update_repair_of_invalid_pair(self):
        neighbor = file_state(self.neighbor)
        for installed in (
                OLD_PAIR, {MODEL: PAIR[MODEL]}, {RECOVERY: PAIR[RECOVERY]},
                {**PAIR, MODEL: OLD_PAIR[MODEL]}, {**PAIR, RECOVERY: OLD_PAIR[RECOVERY]}):
            with self.subTest(installed=installed):
                self.write_pair(self.installed, installed)
                self.assertIn("V90", self.assert_refuses_without_writes())
                self.assert_resolves(REPAIR)
                for name, data in PAIR.items():
                    self.assertEqual((self.installed / name).read_bytes(), data, name)
                # The atomic exchange preserves the file by linking it into the new directory.
                self.assertEqual(file_state(self.neighbor), neighbor)

                installed_after_repair = directory_state(self.installed)
                self.assert_resolves(REPAIR)
                self.assertEqual(directory_state(self.installed), installed_after_repair)

    def test_missing_optional_generation_stays_absent(self):
        self.receipt.unlink()
        self.lexical.unlink()
        before = directory_state(self.installed)
        self.assert_resolves(REPAIR)
        self.assertEqual(directory_state(self.installed), before)

    def test_incomplete_lexical_installation_stops_before_writing(self):
        self.write_pair(self.installed, OLD_PAIR)
        self.receipt.unlink()
        self.assert_refuses_without_writes("--plan-installed-v90")
        self.assert_refuses_without_writes(REPAIR)

    def test_symlink_above_model_directory_is_not_an_install_target(self):
        self.write_pair(self.installed, OLD_PAIR)
        root = self.installed.parents[1]
        original = self.base / "other"
        root.rename(original)
        root.symlink_to(original, target_is_directory=True)
        self.assert_refuses_without_writes(REPAIR)

    def test_lexical_verification_failure_after_exchange_rolls_back(self):
        self.write_pair(self.installed, OLD_PAIR)
        original = self.installed.stat().st_ino
        jq = self.base / "jq"
        jq.write_text(
            '#!/bin/sh\ntest ! -f "$HOME/read" || exit 81\ntouch "$HOME/read"\n'
            f'exec "{shutil.which("jq")}" "$@"\n'
        )
        jq.chmod(0o755)
        result = self.resolve(REPAIR, PATH=str(self.base) + os.pathsep + self.env["PATH"])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("V9", result.stderr)
        self.assertEqual(self.installed.stat().st_ino, original)
        for name, old in OLD_PAIR.items():
            self.assertEqual((self.installed / name).read_bytes(), old)

    def test_receipt_vanishing_after_jq_prevents_activation(self):
        self.write_pair(self.installed, OLD_PAIR)
        original = self.installed.stat().st_ino
        jq = self.base / "jq"
        jq.write_text(
            f'#!/bin/sh\n"{shutil.which("jq")}" "$@" || exit 81\n'
            f'rm -f "{self.receipt}"\n'
        )
        jq.chmod(0o755)
        marker = self.base / "activated"
        result = self.resolve(REPAIR, "touch", str(marker),
                              PATH=str(self.base) + os.pathsep + self.env["PATH"])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("V9", result.stderr)
        self.assertFalse(marker.exists())
        self.assertFalse(self.receipt.exists())
        self.assertEqual(self.installed.stat().st_ino, original)
        for name, old in OLD_PAIR.items():
            self.assertEqual((self.installed / name).read_bytes(), old)

    def test_failed_live_verification_restores_original_directory(self):
        self.write_pair(self.installed, OLD_PAIR)
        original = self.installed.stat().st_ino
        spec = importlib.util.spec_from_file_location(
            "repair", self.resolver.parent / "compat/lay_l2_repair.py"
        )
        helper = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(helper)
        verify = helper.verify

        def fail_after_exchange(path, pin):
            verify(path, pin)
            if path == self.installed / RECOVERY:
                self.assertNotEqual(self.installed.stat().st_ino, original)
                raise OSError("injected post-install failure")

        pins = [f"{len(data)}:{sha256(data)}" for data in PAIR.values()]
        with mock.patch.dict(os.environ, self.env, clear=True), \
                mock.patch.object(helper, "verify", fail_after_exchange):
            with self.assertRaisesRegex(OSError, "injected post-install failure"):
                with helper.repair(MODEL, *pins):
                    self.fail("activation started with invalid files")
        self.assertEqual(self.installed.stat().st_ino, original)
        for name, old in OLD_PAIR.items():
            self.assertEqual((self.installed / name).read_bytes(), old)
        self.assertFalse(list(self.installed.parent.glob(".v90-*")))

    def test_bad_release_inputs_or_dependencies_do_not_replace_either_member(self):
        self.write_pair(self.installed, OLD_PAIR)
        for path in (self.bundled / MODEL, self.bundled / RECOVERY, self.lexical, self.canonical):
            with self.subTest(path=path):
                data = path.read_bytes()
                path.write_bytes(b"!" + data[1:])
                try:
                    self.assert_refuses_without_writes(REPAIR)
                finally:
                    path.write_bytes(data)

    def test_explicit_model_paths_are_read_only(self):
        self.write_pair(self.installed, OLD_PAIR)
        external = self.base / "explicit"
        external.mkdir()
        shutil.copy2(self.canonical, external / self.canonical.name)
        self.write_pair(external, OLD_PAIR)
        external_before = directory_state(external)
        for directory in (self.installed, external):
            for setting, path in (("LAY_L2_MODEL_DIR", directory),
                                  ("LAY_L2_PRODUCTIVE_V1_PACKAGE", directory / MODEL)):
                with self.subTest(setting=setting, path=path):
                    error = self.assert_refuses_without_writes(REPAIR, **{setting: str(path)})
                    self.assertIn("V90", error)
                    self.assertEqual(directory_state(external), external_before)

    def test_refuses_symlink_for_either_destination_member(self):
        for name, data in PAIR.items():
            with self.subTest(name=name):
                self.write_pair(self.installed, OLD_PAIR)
                outside = self.base / name
                outside.write_bytes(data)
                outside_before = file_state(outside)
                target = self.installed / name
                target.unlink()
                target.symlink_to(outside)
                try:
                    self.assert_refuses_without_writes(REPAIR)
                    self.assertEqual(file_state(outside), outside_before)
                finally:
                    target.unlink()


if __name__ == "__main__":
    unittest.main()
