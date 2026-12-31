#!/usr/bin/env python3
"""Exercise the public build entrypoint without compiling or installing a desktop."""

import fcntl
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import tempfile
import time
import unittest


ROOT = Path(__file__).resolve().parents[1]
BUILDER = ROOT / "scripts/build-release-binaries.sh"
INSTALLER = ROOT / "scripts/install-release-binaries.sh"
EXPECTED_BINARIES = {
    "lay", "lay-daemon", "lay-nanda-wave-eval", "lay-nanda-wave-train",
    "lay-test-input", "lay-ngram-corpus", "lay-ibus-engine", "lay-memory-report",
    "lay-l11-restore", "lay-l11-serve",
}


class PublicReleaseBuildTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="lay-public-build-")
        self.addCleanup(self.temporary.cleanup)
        self.work = Path(self.temporary.name)
        self.fake = self.work / "commands"
        self.fake.mkdir()
        self.env = dict(os.environ)
        self.env.update(
            PATH=str(self.fake) + os.pathsep + self.env["PATH"],
            XDG_STATE_HOME=str(self.work / "state"),
            CARGO_TARGET_DIR=str(self.work / "target"),
            LAY_TEST_BUILD_RECORD=str(self.work / "cargo.json"),
            LAY_TEST_BUILD_RC="0",
            LAY_L2_OFFLINE="1",
            LAY_L2_PACKAGE_SOURCE=str(self.work / "absent-model.bin"),
            LAY_RESOURCE_GUARD_ACTIVE="0",
            LAY_RESOURCE_LEASE_HELD="0",
            LAY_RESOURCE_PROFILE="workstation",
            CARGO_BUILD_JOBS="2",
            LAY_RESOURCE_LOCK_PATH=str(self.work / "guard.lock"),
            LAY_RUST_TOOLCHAIN="",
        )
        # The Cargo guard checks the compiler before launching Cargo.
        rustc = self.fake / "rustc"
        rustc.write_text(
            "#!/bin/sh\n"
            "test \"$#\" -eq 1 && test \"$1\" = --version || exit 2\n"
            "printf '%s\\n' 'rustc 1.97.1 (public build fixture)'\n"
        )
        rustc.chmod(0o755)
        cargo = self.fake / "cargo"
        cargo.write_text(
            "#!/usr/bin/env python3\n"
            "import json, os, pathlib, signal, subprocess, sys, time\n"
            "pathlib.Path(os.environ['LAY_TEST_BUILD_RECORD']).write_text(\n"
            "    json.dumps({'args': sys.argv[1:], 'cwd': os.getcwd(),\n"
            "                'color': os.environ.get('CARGO_TERM_COLOR')}))\n"
            "print('Compiling public build fixture', file=sys.stderr, flush=True)\n"
            "print('warning: preserved diagnostic', file=sys.stderr, flush=True)\n"
            "print('  --> fixture.rs:1:1', file=sys.stderr, flush=True)\n"
            "print('  | warning source context', file=sys.stderr, flush=True)\n"
            "if os.environ.get('LAY_TEST_BUILD_QUIET'):\n"
            "    print('Chec', file=sys.stderr, flush=True, end='')\n"
            "    time.sleep(1.3)\n"
            "    print('king next crate', file=sys.stderr, flush=True)\n"
            "if os.environ.get('LAY_TEST_BUILD_WAIT'):\n"
            "    child = subprocess.Popen(['sleep', '30'])\n"
            "    record = pathlib.Path(os.environ['LAY_TEST_BUILD_WAIT'])\n"
            "    record.write_text(json.dumps([os.getpid(), child.pid]))\n"
            "    child.wait()\n"
            "if os.environ.get('LAY_TEST_BUILD_SIGNAL'):\n"
            "    os.kill(os.getpid(), signal.SIGTERM)\n"
            "code = int(os.environ['LAY_TEST_BUILD_RC'])\n"
            "print('Finished fixture' if code == 0 else 'error: compiler fixture',\n"
            "      file=sys.stderr, flush=True)\n"
            "sys.exit(code)\n"
        )
        cargo.chmod(0o755)

    def build(self):
        # The same fail-fast shell contract as install.sh; a failed build must
        # not allow the following installation stage to run.
        return subprocess.run(
            ["bash", "-c", 'set -e; "$1"; touch "$2"', "_",
             str(BUILDER), str(self.work / "next-install-stage")],
            cwd=self.work, env=self.env, text=True, capture_output=True, timeout=30,
        )

    def transcript(self):
        logs = list((self.work / "state/lay").glob("build-release-*.log"))
        self.assertEqual(len(logs), 1)
        return logs[0], logs[0].read_text()

    def dedicated_scope(self):
        def command(name, body):
            script = self.fake / name
            script.write_text("#!/bin/sh\nset -eu\n" + body)
            script.chmod(0o755)
            return str(script)

        meminfo = self.work / "meminfo"
        meminfo.write_text("MemAvailable: 33554432 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n")
        pressure = self.work / "pressure"
        pressure.write_text("full avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
        command("nproc", "echo 20\n")
        scope_log = self.work / "systemd-scope"
        self.env.update(
            LAY_RESOURCE_PROFILE="dedicated-20cpu",
            CARGO_BUILD_JOBS="20",
            RUST_TEST_THREADS="1",
            LAY_RESOURCE_GUARD_MODE="scope",
            LAY_RESOURCE_MEMINFO_PATH=str(meminfo),
            LAY_RESOURCE_MEMORY_PRESSURE_PATH=str(pressure),
            LAY_RESOURCE_IO_PRESSURE_PATH=str(pressure),
            LAY_TEST_SCOPE_LOG=str(scope_log),
            LAY_RESOURCE_SYSTEMD_RUN=command("systemd-run", (
                'status=0\nflock -n -E 75 "$LAY_RESOURCE_LOCK_PATH" true || status=$?\n'
                'test "$status" -eq 75\n'
                'echo scope >> "$LAY_TEST_SCOPE_LOG"\n'
                'while [ "$2" != --inside ]; do shift; done\n'
                'exec "$@"\n'
            )),
            LAY_RESOURCE_SYSTEMCTL=command("systemctl", "exit 3\n"),
        )
        return scope_log

    def assert_waits_for_lease_and_builds_once(self):
        with (self.work / "guard.lock").open("a") as lease:
            fcntl.flock(lease, fcntl.LOCK_EX)
            with subprocess.Popen([str(BUILDER)], cwd=self.work, env=self.env,
                                  text=True, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT) as process:
                try:
                    deadline = time.monotonic() + 5
                    output = b""
                    while "Ожидаю".encode() not in output and time.monotonic() < deadline:
                        if select.select([process.stdout], [], [], 0.1)[0]:
                            line = os.read(process.stdout.fileno(), 4096)
                            if not line:
                                break
                            output += line
                    self.assertIn("Ожидаю", output.decode())
                    self.assertIsNone(process.poll())
                    self.assertFalse((self.work / "cargo.json").exists())
                finally:
                    fcntl.flock(lease, fcntl.LOCK_UN)
                    tail, _ = process.communicate(timeout=6)
            self.assertEqual(0, process.returncode, tail)
            self.assertEqual(1, self.transcript()[1].count("Compiling public build fixture"))
            self.assertIn("Сборка продолжена", tail)

    def test_release_build_waits_for_actual_lease_and_resumes_once(self):
        self.assert_waits_for_lease_and_builds_once()

    def test_dedicated_release_build_waits_for_actual_lease_and_resumes_once(self):
        scope_log = self.dedicated_scope()
        self.assert_waits_for_lease_and_builds_once()
        self.assertEqual(["scope"], scope_log.read_text().splitlines())

    def assert_busy_release_times_out_without_compiling(self):
        self.env["LAY_RELEASE_LOCK_WAIT_SECONDS"] = "1"
        with (self.work / "guard.lock").open("a") as lease:
            fcntl.flock(lease, fcntl.LOCK_EX)
            lease.write("owner")
            lease.flush()
            result = self.build()
            self.assertEqual(75, result.returncode, result.stdout + result.stderr)
            self.assertEqual("owner", (self.work / "guard.lock").read_text())
            self.assertIn("reason=lock_busy", result.stderr)
            self.assertIn("Ожидаю", result.stdout)
            self.assertIn("Время ожидания", result.stderr)
            self.assertFalse((self.work / "cargo.json").exists())
            self.assertFalse((self.work / "next-install-stage").exists())
            with (self.work / "guard.lock").open("a") as other:
                with self.assertRaises(BlockingIOError):
                    fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def test_busy_release_timeout_never_compiles_or_steals_the_lease(self):
        self.assert_busy_release_times_out_without_compiling()

    def test_busy_dedicated_release_times_out_before_scope(self):
        scope_log = self.dedicated_scope()
        self.assert_busy_release_times_out_without_compiling()
        self.assertFalse(scope_log.exists())

    def assert_cancelled_wait_cannot_start_a_late_build(self):
        with (self.work / "guard.lock").open("a") as lease:
            fcntl.flock(lease, fcntl.LOCK_EX)
            with subprocess.Popen([str(BUILDER)], cwd=self.work, env=self.env,
                                  text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
                try:
                    deadline = time.monotonic() + 5
                    while time.monotonic() < deadline and process.poll() is None:
                        if any("Ожидаю" in p.read_text() for p in (self.work / "state/lay").glob("*.log")):
                            break
                        time.sleep(.02)
                    self.assertIn("Ожидаю", self.transcript()[1])
                    process.terminate()
                    process.communicate(timeout=5)
                finally:
                    if process.poll() is None:
                        process.kill()
                        process.communicate(timeout=5)
            self.assertEqual(143, process.returncode)
        self.assertFalse((self.work / "cargo.json").exists())

    def test_cancel_during_lock_wait_cannot_start_a_late_build(self):
        self.assert_cancelled_wait_cannot_start_a_late_build()

    def test_cancel_during_dedicated_lock_wait_never_starts_scope(self):
        scope_log = self.dedicated_scope()
        self.assert_cancelled_wait_cannot_start_a_late_build()
        self.assertFalse(scope_log.exists())

    def test_dedicated_memory_pressure_does_not_wait(self):
        scope_log = self.dedicated_scope()
        self.env["LAY_RESOURCE_MAX_MEMORY_FULL_AVG10"] = "1.0"
        (self.work / "pressure").write_text("full avg10=2.00 avg60=0.00 avg300=0.00 total=0\n")
        result = self.build()
        self.assertEqual(75, result.returncode, result.stdout + result.stderr)
        self.assertIn("reason=memory_pressure", result.stderr)
        self.assertNotIn("Ожидаю", self.transcript()[1])
        self.assertFalse(scope_log.exists())
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_dedicated_lock_error_does_not_wait(self):
        scope_log = self.dedicated_scope()
        (self.work / "guard.lock").mkdir()
        result = self.build()
        self.assertEqual(75, result.returncode, result.stdout + result.stderr)
        self.assertIn("reason=lock_error", result.stderr)
        self.assertNotIn("Ожидаю", self.transcript()[1])
        self.assertFalse(scope_log.exists())
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_dedicated_compiler_exit_75_does_not_repeat_build(self):
        scope_log = self.dedicated_scope()
        self.env["LAY_TEST_BUILD_RC"] = "75"
        result = self.build()
        self.assertEqual(75, result.returncode, result.stdout + result.stderr)
        self.assertIn("error: compiler fixture", result.stderr)
        self.assertNotIn("Ожидаю", self.transcript()[1])
        self.assertEqual(["scope"], scope_log.read_text().splitlines())
        self.assertEqual(1, self.transcript()[1].count("Compiling public build fixture"))
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_success_reports_warning_count_without_dumping_diagnostics(self):
        self.env['CARGO_TERM_COLOR'] = 'always'
        result = self.build()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        _, content = self.transcript()
        self.assertIn('warning: preserved diagnostic', content)
        self.assertIn('warning source context', content)
        self.assertNotIn('preserved diagnostic', result.stdout + result.stderr)
        self.assertNotIn('warning source context', result.stdout + result.stderr)
        self.assertIn('Предупреждений компилятора: 1', result.stdout)
        self.assertEqual(json.loads((self.work / 'cargo.json').read_text())['color'], 'never')

    def test_only_the_complete_installed_binary_set_is_built_with_progress(self):
        result = self.build()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        record = json.loads((self.work / "cargo.json").read_text())
        arguments = record["args"]
        selected = [arguments[i + 1] for i, value in enumerate(arguments) if value == "--bin"]
        self.assertEqual(set(selected), EXPECTED_BINARIES)
        self.assertEqual(len(selected), len(EXPECTED_BINARIES))
        self.assertIn("--release", arguments)
        self.assertIn("--locked", arguments)
        self.assertEqual(arguments[arguments.index("--features") + 1], "research-tools")
        self.assertNotIn("--quiet", arguments)
        self.assertNotIn("--bins", arguments)
        self.assertEqual(record["cwd"], str(ROOT))
        log, content = self.transcript()
        self.assertIn("Compiling public build fixture", result.stdout)
        self.assertIn("Finished fixture", result.stdout)
        self.assertIn("warning: preserved diagnostic", content)
        self.assertIn(str(log), result.stdout)
        self.assertTrue((self.work / "next-install-stage").exists())

    def test_quiet_compiler_reports_elapsed_time_and_preserves_partial_lines(self):
        self.env.update(LAY_TEST_BUILD_QUIET="1", LAY_BUILD_PROGRESS_SECONDS="1")
        result = self.build()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        _, content = self.transcript()
        self.assertIn("Checking next crate\n", content)
        self.assertIn("Checking next crate\n", result.stdout)
        self.assertRegex(result.stdout, r"Сборка Lay продолжается.*\d+ с")
        self.assertNotIn("Сборка Lay продолжается", content)
        self.assertLess(result.stdout.index("Сборка Lay продолжается"), result.stdout.index("Finished fixture"))

    def test_explicit_dedicated_build_uses_guard_and_propagates_refusal(self):
        self.env.update(LAY_RESOURCE_PROFILE="dedicated-20cpu", CARGO_BUILD_JOBS="20")
        scripts = self.work / "scripts"
        scripts.mkdir()
        for path in (BUILDER, INSTALLER, ROOT / "scripts/cargo-guard.sh", ROOT / "scripts/l2-package-contract.sh"):
            (scripts / path.name).write_bytes(path.read_bytes())
            (scripts / path.name).chmod(0o755)
        guard = scripts / "lay-resource-guard.sh"
        guard.write_text('#!/bin/bash\nprintf "%s\\n" "$@" > "$LAY_TEST_BUILD_RECORD.guard"\nexit 75\n')
        guard.chmod(0o755)
        result = subprocess.run([str(scripts / BUILDER.name)], env=self.env, cwd=self.work,
                                capture_output=True, timeout=5)
        self.assertEqual(result.returncode, 75, result.stdout + result.stderr)
        self.assertFalse((self.work / "cargo.json").exists())
        request = self.work / "cargo.json.guard"
        self.assertTrue(request.exists(), result.stderr)
        self.assertEqual(request.read_text().splitlines()[:4],
                         ["--wait-for-lock", self.env.get("LAY_RELEASE_LOCK_WAIT_SECONDS") or "900",
                          "--", str(scripts / "cargo-guard.sh")])

    def test_compiler_failure_keeps_diagnostic_exit_status_and_stops_install(self):
        self.env["LAY_TEST_BUILD_RC"] = "101"
        result = self.build()
        self.assertEqual(result.returncode, 101, result.stdout + result.stderr)
        log, content = self.transcript()
        self.assertIn("error: compiler fixture", content)
        self.assertIn("error: compiler fixture", result.stderr)
        self.assertIn("warning source context", result.stderr)
        self.assertIn("101", result.stderr)
        self.assertIn(str(log), result.stderr)
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_terminated_compiler_is_reported_and_stops_install(self):
        self.env["LAY_TEST_BUILD_SIGNAL"] = "TERM"
        result = self.build()
        self.assertEqual(result.returncode, 143, result.stdout + result.stderr)
        log, content = self.transcript()
        self.assertIn("warning: preserved diagnostic", content)
        self.assertIn("143", result.stderr)
        self.assertIn(str(log), result.stderr)
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_transcript_write_failure_is_not_a_successful_install(self):
        tee = self.fake / "tee"
        tee.write_text(
            "#!/usr/bin/env python3\n"
            "import sys\n"
            "sys.stdout.write(sys.stdin.read())\n"
            "sys.exit(74)\n"
        )
        tee.chmod(0o755)
        result = self.build()
        self.assertEqual(result.returncode, 74, result.stdout + result.stderr)
        self.assertIn("Не удалось сохранить журнал", result.stderr)
        self.assertFalse((self.work / "next-install-stage").exists())

    def test_wrapper_cancellation_stops_compiler_descendants_and_releases_lease(self):
        def foreground_signals():
            # A guarded test runner can inherit ignored SIGINT. A terminal
            # foreground job starts with its default signal disposition.
            signal.signal(signal.SIGINT, signal.SIG_DFL)

        def running(pid):
            try:
                # An exited child awaiting its external reaper has no remaining
                # execution or open descriptors; do not mistake it for a worker.
                return Path(f"/proc/{pid}/stat").read_text().split(") ", 1)[1][0] != "Z"
            except FileNotFoundError:
                return False

        for cancellation, whole_group in [(signal.SIGTERM, False),
                                           (signal.SIGHUP, False),
                                           (signal.SIGINT, True)]:
            with self.subTest(signal=cancellation, whole_group=whole_group):
                ready = self.work / f"workers-{cancellation}.json"
                env = {**self.env, "LAY_TEST_BUILD_WAIT": str(ready)}
                process = subprocess.Popen(
                    [str(BUILDER)], cwd=self.work, env=env, text=True,
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                    start_new_session=True,
                    preexec_fn=foreground_signals,
                )
                workers = []
                try:
                    deadline = time.monotonic() + 5
                    while time.monotonic() < deadline:
                        if ready.exists() and ready.stat().st_size:
                            workers = json.loads(ready.read_text())
                            break
                        time.sleep(0.02)
                    self.assertEqual(len(workers), 2, "compiler and child must reach readiness")
                    with (self.work / "guard.lock").open("a") as lease:
                        with self.assertRaises(BlockingIOError):
                            fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    if whole_group:
                        os.killpg(process.pid, cancellation)
                    else:
                        process.send_signal(cancellation)
                    stdout, stderr = process.communicate(timeout=6)
                    self.assertEqual(process.returncode, 128 + cancellation, stdout + stderr)
                    self.assertFalse(any(running(pid) for pid in workers), workers)
                    with (self.work / "guard.lock").open("a") as lease:
                        fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    self.assertIn("Журнал:", stderr)
                    self.assertTrue(any("warning: preserved diagnostic" in path.read_text()
                                        for path in (self.work / "state/lay").glob("*.log")))
                finally:
                    # This also makes a failing baseline test safe: the real
                    # guard deliberately places Cargo in a separate session.
                    for pgid in [process.pid, *workers[:1]]:
                        try:
                            os.killpg(pgid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                    process.communicate(timeout=5)

    def test_binary_listing_does_not_resolve_models_or_install_files(self):
        self.env.update(
            LAY_INSTALL_LIBEXEC_DIR=str(self.work / "installed"),
            LAY_INSTALL_BIN_DIR=str(self.work / "links"),
            LAY_L2_MODEL_DIR=str(self.work / "models"),
        )
        result = subprocess.run(
            [str(INSTALLER), "--list-source-binaries"], cwd=self.work,
            env=self.env, text=True, capture_output=True, timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(set(result.stdout.splitlines()), EXPECTED_BINARIES)
        for name in ["installed", "links", "models", "cargo.json"]:
            self.assertFalse((self.work / name).exists())

    def test_apt_requires_polkit_daemon_and_privilege_helper(self):
        env = {**self.env, "LAY_PACKAGE_MANAGER_OVERRIDE": "apt"}
        result = subprocess.run(
            ["bash", str(ROOT / "install.sh"), "--check-platform"],
            env=env, text=True, capture_output=True, timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        packages = next(line.partition("=")[2].split()
                        for line in result.stdout.splitlines()
                        if line.startswith("base_packages="))
        # Ubuntu26.04 removed the transitional binary. Both actual components
        # are required: polkitd alone would leave Lay's pkexec dialog unavailable.
        self.assertNotIn("policykit-1", packages)
        self.assertTrue({"pkexec", "polkitd"}.issubset(packages), packages)

    def test_required_json_tool_is_declared_for_each_package_manager(self):
        for manager in ["apt", "pacman", "rpm-ostree", "dnf", "yum"]:
            with self.subTest(manager=manager):
                env = {**self.env, "LAY_PACKAGE_MANAGER_OVERRIDE": manager}
                result = subprocess.run(
                    ["bash", str(ROOT / "install.sh"), "--check-platform"],
                    env=env, text=True, capture_output=True, timeout=10,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                packages = next(line for line in result.stdout.splitlines()
                                if line.startswith("base_packages="))
                self.assertIn("jq", packages.partition("=")[2].split())

    def test_bootstrap_requests_json_tool_before_checkout_on_clean_systems(self):
        source = (ROOT / "scripts/install-remote.sh").read_text()
        self.assertTrue(source.endswith('main "$@"\n'))
        # Source the actual bootstrap functions; replace the external package
        # manager boundary so these tests never invoke sudo or install packages.
        definitions = source.removesuffix('main "$@"\n')
        script = definitions + '''
sudo() { printf '%s\n' "$*" >> "$LAY_TEST_PACKAGE_CALLS"; }
kde_available() { return 1; }
rpm_ostree_dependencies_available() { return 1; }
install_system_packages
'''
        for manager in ["apt", "pacman", "rpm-ostree", "dnf", "yum"]:
            with self.subTest(manager=manager):
                calls = self.work / ("packages-" + manager)
                env = {**self.env, "LAY_PACKAGE_MANAGER_OVERRIDE": manager,
                       "LAY_TEST_PACKAGE_CALLS": str(calls)}
                result = subprocess.run(
                    ["bash", "-c", script], env=env, text=True,
                    capture_output=True, timeout=10,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("jq", calls.read_text().split())

    def test_kde_apt_dependencies_match_available_qt_in_both_installers(self):
        apt_cache = self.fake / "apt-cache"
        apt_cache.write_text(
            '#!/bin/sh\n'
            'test "$1" = show || exit 99\n'
            'for package in $LAY_TEST_APT_PACKAGES; do\n'
            '    test "$2" != "$package" || exit 0\n'
            'done\n'
            'exit 100\n'
        )
        apt_cache.chmod(0o755)
        source = (ROOT / "scripts/install-remote.sh").read_text()
        self.assertTrue(source.endswith('main "$@"\n'))
        script = source.removesuffix('main "$@"\n') + '''
sudo() { printf '%s\n' "$*" >> "$LAY_TEST_PACKAGE_CALLS"; }
kde_available() { return 0; }
install_system_packages
'''
        for qdbus, binding, available in [
            ("qdbus-qt6", "python3-pyqt6", "qdbus-qt6 python3-pyqt6 python3-pyqt5"),
            ("qdbus6", "python3-pyqt6", "qdbus6 python3-pyqt6"),
            ("qdbus", "python3-pyqt5", "qdbus python3-pyqt5"),
        ]:
            with self.subTest(qdbus=qdbus, binding=binding):
                calls = self.work / ("kde-packages-" + qdbus)
                env = {**self.env, "LAY_PACKAGE_MANAGER_OVERRIDE": "apt",
                       "LAY_TEST_APT_PACKAGES": available,
                       "LAY_TEST_PACKAGE_CALLS": str(calls)}
                result = subprocess.run(
                    ["bash", str(ROOT / "install.sh"), "--check-platform"],
                    env=env, text=True, capture_output=True, timeout=10,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                packages = next(line.partition("=")[2].split()
                                for line in result.stdout.splitlines()
                                if line.startswith("kde_packages="))
                self.assertEqual(packages, [qdbus, binding, "libxcb-cursor0"])
                result = subprocess.run(["bash", "-c", script], env=env, text=True,
                                        capture_output=True, timeout=10)
                self.assertEqual(result.returncode, 0, result.stderr)
                install_args = calls.read_text().splitlines()[-1].split()
                self.assertEqual(install_args[:3], ["apt-get", "install", "-y"])
                self.assertEqual(install_args[-3:], packages)


if __name__ == "__main__":
    unittest.main(verbosity=2)
