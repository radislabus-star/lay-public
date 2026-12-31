#!/usr/bin/env python3
"""Hermetic contracts for Lay's host-wide verification resource guard."""

from __future__ import annotations

import fcntl
import json
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from unittest import mock


ROOT = pathlib.Path(__file__).resolve().parents[1]
RESOURCE_GUARD = ROOT / "scripts" / "lay-resource-guard.sh"
CARGO_GUARD = ROOT / "scripts" / "cargo-guard.sh"


class ResourceGuardTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="lay-resource-guard-test-")
        self.root = pathlib.Path(self.temporary.name)
        self.meminfo = self.root / "meminfo"
        self.memory_pressure = self.root / "memory.pressure"
        self.io_pressure = self.root / "io.pressure"
        self.lock_path = self.root / "lay-verification.lock"
        self.systemd_capture = self.root / "systemd-argv.txt"
        self.fake_systemd = self.root / "systemd-run"
        self.fake_systemd.write_text(
            """#!/usr/bin/env bash
set -euo pipefail
printf '%s\\n' "$@" > "$LAY_RESOURCE_TEST_SYSTEMD_CAPTURE"
while [[ "$#" -gt 0 ]]; do
  case "$1" in
    --user|--scope|--quiet|--collect|--unit=*) shift ;;
    -p|--property) shift 2 ;;
    *) exec "$@" ;;
  esac
done
exit 64
""",
            encoding="utf-8",
        )
        self.fake_systemd.chmod(0o755)
        # This launcher runs --inside but never registers a unit. Query the
        # same test double at teardown, independent of the caller's user bus.
        self.systemctl_capture = self.root / "systemctl.log"
        self.fake_systemctl = self.root / "systemctl"
        self.fake_systemctl.write_text(
            """#!/usr/bin/env bash
set -euo pipefail
unit=$(sed -n 's/^--unit=//p' "$LAY_RESOURCE_TEST_SYSTEMD_CAPTURE")
[[ -n "$unit" ]] || exit 64
printf '%s\\n' "$*" >> "$LAY_RESOURCE_TEST_SYSTEMCTL_CAPTURE"
case "$*" in
  "--user is-active --quiet $unit.scope") exit "${LAY_RESOURCE_TEST_SCOPE_STATUS:-4}" ;;
  "--user kill --signal=TERM --kill-whom=all $unit.scope") exit 0 ;;
  "--user kill --signal=KILL --kill-whom=all $unit.scope") exit 0 ;;
  *) exit 64 ;;
esac
""",
            encoding="utf-8",
        )
        self.fake_systemctl.chmod(0o755)
        self.base_nice = os.getpriority(os.PRIO_PROCESS, 0)
        self.write_host_state()

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def write_host_state(
        self,
        *,
        available_kib: int = 16 * 1024 * 1024,
        swap_total_kib: int = 40 * 1024 * 1024,
        swap_free_kib: int = 30 * 1024 * 1024,
        memory_full_avg10: float = 0.0,
        io_full_avg10: float = 0.0,
    ) -> None:
        self.meminfo.write_text(
            "\n".join(
                (
                    "MemTotal:       31457280 kB",
                    f"MemAvailable:  {available_kib} kB",
                    f"SwapTotal:     {swap_total_kib} kB",
                    f"SwapFree:      {swap_free_kib} kB",
                    "",
                )
            ),
            encoding="utf-8",
        )
        self.memory_pressure.write_text(
            "some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n"
            f"full avg10={memory_full_avg10:.2f} avg60=0.00 avg300=0.00 total=0\n",
            encoding="utf-8",
        )
        self.io_pressure.write_text(
            "some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n"
            f"full avg10={io_full_avg10:.2f} avg60=0.00 avg300=0.00 total=0\n",
            encoding="utf-8",
        )

    def guard_environment(self) -> dict[str, str]:
        environment = {
            **{
                name: value
                for name, value in os.environ.items()
                if not name.startswith("LAY_RESOURCE_")
                and name not in {"CARGO_BUILD_JOBS", "RUST_TEST_THREADS", "CI"}
            },
            "LAY_RESOURCE_MEMINFO_PATH": str(self.meminfo),
            "LAY_RESOURCE_MEMORY_PRESSURE_PATH": str(self.memory_pressure),
            "LAY_RESOURCE_IO_PRESSURE_PATH": str(self.io_pressure),
            "LAY_RESOURCE_LOCK_PATH": str(self.lock_path),
            "LAY_RESOURCE_SYSTEMD_RUN": str(self.fake_systemd),
            "LAY_RESOURCE_SYSTEMCTL": str(self.fake_systemctl),
            "LAY_RESOURCE_TEST_SYSTEMCTL_CAPTURE": str(self.systemctl_capture),
            "LAY_RESOURCE_TEST_SYSTEMD_CAPTURE": str(self.systemd_capture),
            "LAY_RESOURCE_TERM_GRACE_TICKS": "4",
            "LAY_RESOURCE_TERM_GRACE_SLEEP": "0.02",
        }
        return environment

    def run_guard(
        self,
        command: list[str],
        *,
        environment: dict[str, str] | None = None,
        timeout: float = 10,
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(RESOURCE_GUARD), "--", *command],
            cwd=ROOT,
            env=environment or self.guard_environment(),
            capture_output=True,
            text=True,
            check=False,
            timeout=timeout,
        )

    def test_pressure_preflight_fails_closed_before_spawn(self) -> None:
        cases = (
            (
                "memory_available",
                {"available_kib": 2 * 1024 * 1024},
                "reason=memory_available",
            ),
            (
                "swap_free",
                {"swap_total_kib": 8 * 1024 * 1024, "swap_free_kib": 512 * 1024},
                "reason=swap_free",
            ),
            (
                "memory_pressure",
                {"memory_full_avg10": 9.0},
                "reason=memory_pressure",
            ),
            (
                "io_pressure",
                {"io_full_avg10": 25.0},
                "reason=io_pressure",
            ),
        )
        for label, values, expected in cases:
            with self.subTest(label=label):
                self.systemd_capture.unlink(missing_ok=True)
                self.write_host_state(**values)
                marker = self.root / f"child-{label}"
                completed = self.run_guard(
                    ["/usr/bin/python3", "-c", "import pathlib,sys; pathlib.Path(sys.argv[1]).touch()", str(marker)]
                )
                self.assertEqual(75, completed.returncode, completed.stderr)
                self.assertIn(expected, completed.stderr)
                self.assertFalse(marker.exists())
                self.assertFalse(self.systemd_capture.exists())

    def test_swapless_host_does_not_fail_swap_preflight(self) -> None:
        self.write_host_state(swap_total_kib=0, swap_free_kib=0)
        completed = self.run_guard(["/usr/bin/true"])
        self.assertEqual(0, completed.returncode, completed.stderr)

    def test_preheld_host_lease_rejects_before_spawn(self) -> None:
        with self.lock_path.open("w", encoding="utf-8") as lease:
            fcntl.flock(lease.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            completed = self.run_guard(["/usr/bin/true"])
        self.assertEqual(75, completed.returncode, completed.stderr)
        self.assertIn("reason=lock_busy", completed.stderr)
        self.assertFalse(self.systemd_capture.exists())

    def test_scope_has_complete_limits_and_child_environment(self) -> None:
        observed = self.root / "observed.json"
        program = """
import json, os, pathlib, sys
pathlib.Path(sys.argv[1]).write_text(json.dumps({
    'active': os.environ.get('LAY_RESOURCE_GUARD_ACTIVE'),
    'lease': os.environ.get('LAY_RESOURCE_LEASE_HELD'),
    'jobs': os.environ.get('CARGO_BUILD_JOBS'),
    'threads': os.environ.get('RUST_TEST_THREADS'),
    'nice': os.getpriority(os.PRIO_PROCESS, 0),
}), encoding='utf-8')
"""
        completed = self.run_guard(
            ["/usr/bin/python3", "-c", program, str(observed)]
        )
        self.assertEqual(0, completed.returncode, completed.stderr)
        payload = json.loads(observed.read_text(encoding="utf-8"))
        self.assertEqual(
            {
                "active": "1",
                "lease": "1",
                "jobs": "2",
                "threads": "1",
                "nice": min(19, self.base_nice + 10),
            },
            payload,
        )
        arguments = self.systemd_capture.read_text(encoding="utf-8").splitlines()
        for expected in (
            "CPUQuota=200%",
            "CPUWeight=10",
            "MemoryHigh=4G",
            "MemoryMax=6G",
            "MemorySwapMax=1G",
            "TasksMax=128",
            "IOWeight=10",
            "KillMode=control-group",
        ):
            self.assertIn(expected, arguments)
        # OOMPolicy is a service-unit setting. systemd 249 rejects every value
        # of that property for the transient scope used here.
        self.assertFalse(
            [argument for argument in arguments if argument.startswith("OOMPolicy=")],
            arguments,
        )
        self.assertIn("--scope", arguments)
        self.assertIn("--collect", arguments)
        self.assertIn("--inside", arguments)

    def test_scope_cleanup_requires_confirmed_inactivity(self) -> None:
        for status in (3, 4, 1, 124, 0):
            with self.subTest(is_active=status):
                self.systemctl_capture.unlink(missing_ok=True)
                environment = self.guard_environment()
                environment["LAY_RESOURCE_TEST_SCOPE_STATUS"] = str(status)
                environment["LAY_RESOURCE_TERM_GRACE_TICKS"] = "1"
                completed = self.run_guard(["/usr/bin/true"], environment=environment)
                args = self.systemd_capture.read_text(encoding="utf-8").splitlines()
                unit, = [a.removeprefix("--unit=") for a in args if a.startswith("--unit=")]
                query = f"--user is-active --quiet {unit}.scope"
                expected = [query]
                if status == 0:  # Even after TERM and KILL the scope is still active.
                    for sig in ("TERM", "KILL"):
                        expected.extend([f"--user kill --signal={sig} --kill-whom=all {unit}.scope", query])
                self.assertEqual(expected, self.systemctl_capture.read_text(encoding="utf-8").splitlines())
                if status in (3, 4):
                    self.assertEqual(0, completed.returncode, completed.stderr)
                else:
                    self.assertEqual(75, completed.returncode, completed.stderr)
                    self.assertIn(f"reason=descendant_cleanup unit={unit}.scope", completed.stderr)

    def test_ci_marker_does_not_disable_cgroup_scope(self) -> None:
        environment = self.guard_environment()
        environment["CI"] = "true"
        completed = self.run_guard(["/usr/bin/true"], environment=environment)
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertIn("mode=scope", completed.stderr)
        self.assertTrue(self.systemd_capture.exists())

    def test_workstation_profile_rejects_twenty_jobs(self) -> None:
        environment = self.guard_environment()
        environment["CARGO_BUILD_JOBS"] = "20"
        completed = self.run_guard(["/usr/bin/true"], environment=environment)
        self.assertEqual(75, completed.returncode, completed.stderr)
        self.assertIn("reason=profile_jobs", completed.stderr)
        self.assertFalse(self.systemd_capture.exists())

    def test_dedicated_profile_scales_jobs_and_cgroup_together(self) -> None:
        fake_bin = self.root / "bin"
        fake_bin.mkdir()
        fake_nproc = fake_bin / "nproc"
        fake_nproc.write_text("#!/usr/bin/env bash\nprintf '20\\n'\n", encoding="utf-8")
        fake_nproc.chmod(0o755)
        environment = self.guard_environment()
        environment["PATH"] = f"{fake_bin}:{environment['PATH']}"
        environment["LAY_RESOURCE_PROFILE"] = "dedicated-20cpu"
        observed = self.root / "dedicated.json"
        program = (
            "import json,os,pathlib,sys; "
            "pathlib.Path(sys.argv[1]).write_text(json.dumps({"
            "'jobs':os.environ.get('CARGO_BUILD_JOBS'),"
            "'profile':os.environ.get('LAY_RESOURCE_PROFILE'),"
            "'nice':os.getpriority(os.PRIO_PROCESS,0)}),encoding='utf-8')"
        )
        completed = self.run_guard(
            ["/usr/bin/python3", "-c", program, str(observed)],
            environment=environment,
        )
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertEqual(
            {"jobs": "20", "profile": "dedicated-20cpu", "nice": self.base_nice},
            json.loads(observed.read_text(encoding="utf-8")),
        )
        arguments = self.systemd_capture.read_text(encoding="utf-8").splitlines()
        for expected in (
            "CPUQuota=2000%",
            "CPUWeight=100",
            "MemoryHigh=24G",
            "MemoryMax=28G",
            "MemorySwapMax=1G",
            "TasksMax=512",
            "IOWeight=100",
        ):
            self.assertIn(expected, arguments)

    def test_normal_child_exit_status_is_preserved(self) -> None:
        completed = self.run_guard(["/usr/bin/python3", "-c", "raise SystemExit(37)"])
        self.assertEqual(37, completed.returncode, completed.stderr)

    def test_normal_leader_exit_cleans_leftover_descendant_group(self) -> None:
        descendant_pid_path = self.root / "descendant.pid"
        spawner = self.root / "spawner.sh"
        spawner.write_text(
            "#!/usr/bin/env bash\n"
            "sleep 60 &\n"
            "printf '%s\\n' \"$!\" > \"$1\"\n",
            encoding="utf-8",
        )
        spawner.chmod(0o755)
        completed = self.run_guard([str(spawner), str(descendant_pid_path)])
        self.assertEqual(0, completed.returncode, completed.stderr)
        descendant_pid = int(descendant_pid_path.read_text(encoding="utf-8"))
        deadline = time.monotonic() + 1.0
        while pathlib.Path(f"/proc/{descendant_pid}").exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertFalse(pathlib.Path(f"/proc/{descendant_pid}").exists())

    def test_direct_mode_keeps_lease_jobs_and_priority_without_systemd(self) -> None:
        observed = self.root / "direct.json"
        environment = self.guard_environment()
        environment["LAY_RESOURCE_GUARD_MODE"] = "direct"
        program = """
import json, os, pathlib, sys
pathlib.Path(sys.argv[1]).write_text(json.dumps({
    'active': os.environ.get('LAY_RESOURCE_GUARD_ACTIVE'),
    'lease': os.environ.get('LAY_RESOURCE_LEASE_HELD'),
    'jobs': os.environ.get('CARGO_BUILD_JOBS'),
    'nice': os.getpriority(os.PRIO_PROCESS, 0),
}), encoding='utf-8')
"""
        completed = self.run_guard(
            ["/usr/bin/python3", "-c", program, str(observed)],
            environment=environment,
        )
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertEqual(
            {
                "active": "1",
                "lease": "1",
                "jobs": "2",
                "nice": min(19, self.base_nice + 10),
            },
            json.loads(observed.read_text(encoding="utf-8")),
        )
        self.assertFalse(self.systemd_capture.exists())

    def test_signal_terminates_descendant_group_and_releases_lease(self) -> None:
        leader_pid_path = self.root / "leader.pid"
        descendant_pid_path = self.root / "signal-descendant.pid"
        spawner = self.root / "signal-spawner.sh"
        spawner.write_text(
            "#!/usr/bin/env bash\n"
            "printf '%s\\n' \"$$\" > \"$1\"\n"
            "sleep 60 &\n"
            "printf '%s\\n' \"$!\" > \"$2\"\n"
            "wait\n",
            encoding="utf-8",
        )
        spawner.chmod(0o755)
        process = subprocess.Popen(
            [str(RESOURCE_GUARD), "--", str(spawner), str(leader_pid_path), str(descendant_pid_path)],
            cwd=ROOT,
            env=self.guard_environment(),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        deadline = time.monotonic() + 3.0
        while not descendant_pid_path.exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertTrue(descendant_pid_path.exists(), "synthetic descendant did not start")
        process.send_signal(signal.SIGTERM)
        _, stderr = process.communicate(timeout=5)
        self.assertEqual(143, process.returncode, stderr)
        pids = (
            int(leader_pid_path.read_text(encoding="utf-8")),
            int(descendant_pid_path.read_text(encoding="utf-8")),
        )
        deadline = time.monotonic() + 1.0
        while any(pathlib.Path(f"/proc/{pid}").exists() for pid in pids) and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertFalse([pid for pid in pids if pathlib.Path(f"/proc/{pid}").exists()])
        completed = self.run_guard(["/usr/bin/true"])
        self.assertEqual(0, completed.returncode, completed.stderr)

    @unittest.skipUnless(
        os.environ.get("LAY_RESOURCE_REAL_CGROUP_TEST") == "1",
        "explicit real user-cgroup integration only",
    )
    def test_real_cgroup_kills_new_session_descendant(self) -> None:
        descendant_pid_path = self.root / "escaped-descendant.pid"
        spawner = self.root / "escaped-spawner.sh"
        spawner.write_text(
            "#!/usr/bin/env bash\n"
            "setsid sleep 60 >/dev/null 2>&1 &\n"
            "printf '%s\\n' \"$!\" > \"$1\"\n",
            encoding="utf-8",
        )
        spawner.chmod(0o755)
        # Keep the caller's profile paired with its job count, including on dedicated workers.
        profile = os.environ.get("LAY_RESOURCE_PROFILE") or "workstation"
        environment = {**os.environ, "LAY_RESOURCE_LOCK_PATH": str(self.lock_path)}
        for name in (
            "CI",
            "LAY_RESOURCE_GUARD_MODE",
            "LAY_RESOURCE_SYSTEMD_RUN",
            "LAY_RESOURCE_SYSTEMCTL",
        ):
            environment.pop(name, None)
        completed = self.run_guard(
            [str(spawner), str(descendant_pid_path)],
            environment=environment,
        )
        self.assertFalse(self.systemd_capture.exists())
        self.assertFalse(self.systemctl_capture.exists())
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertIn(f"mode=scope profile={profile} ", completed.stderr)
        descendant_pid = int(descendant_pid_path.read_text(encoding="utf-8"))
        deadline = time.monotonic() + 2.0
        while pathlib.Path(f"/proc/{descendant_pid}").exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertFalse(pathlib.Path(f"/proc/{descendant_pid}").exists())


class CargoGuardResourceTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="lay-cargo-guard-test-")
        self.root = pathlib.Path(self.temporary.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.marker = self.root / "cargo.json"
        self.lock_path = self.root / "lay-verification.lock"
        cargo = self.bin / "cargo"
        cargo.write_text(
            "#!/usr/bin/env bash\n"
            "if [[ -n \"${FAKE_CARGO_DESCENDANT_PID:-}\" ]]; then\n"
            "  sleep 30 </dev/null >/dev/null 2>&1 &\n"
            "  printf '%s\\n' \"$!\" > \"$FAKE_CARGO_DESCENDANT_PID\"\n"
            "  exit 0\n"
            "fi\n"
            "if [[ -n \"${FAKE_CARGO_HOLD_SECONDS:-}\" ]]; then\n"
            "  /usr/bin/sleep \"$FAKE_CARGO_HOLD_SECONDS\"\n"
            "fi\n"
            "python3 -c 'import json,os,pathlib; pathlib.Path(os.environ[\"FAKE_CARGO_MARKER\"]).write_text(json.dumps({\"jobs\": os.environ.get(\"CARGO_BUILD_JOBS\"), \"argv\": os.sys.argv[1:]}), encoding=\"utf-8\")' \"$@\"\n",
            encoding="utf-8",
        )
        cargo.chmod(0o755)
        sleep = self.bin / "sleep"
        sleep.write_text(
            "#!/usr/bin/env bash\n"
            "if [[ -n \"${FAKE_MONITOR_SLEEP_PID:-}\" ]] "
            "&& [[ \"${1:-}\" == \"${LAY_CARGO_TARGET_POLL_SECONDS:-}\" ]]; then\n"
            "  printf '%s\\n' \"$$\" > \"$FAKE_MONITOR_SLEEP_PID\"\n"
            "  if [[ -e /proc/$$/fd/8 ]]; then\n"
            "    printf 'open\\n' > \"$FAKE_MONITOR_SLEEP_FD8_STATE\"\n"
            "  else\n"
            "    printf 'closed\\n' > \"$FAKE_MONITOR_SLEEP_FD8_STATE\"\n"
            "  fi\n"
            "fi\n"
            "exec /usr/bin/sleep \"$@\" </dev/null >/dev/null 2>&1\n",
            encoding="utf-8",
        )
        sleep.chmod(0o755)

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def environment(self) -> dict[str, str]:
        environment = {
            **{
                name: value
                for name, value in os.environ.items()
                if not name.startswith("LAY_RESOURCE_")
                and name not in {"CARGO_BUILD_JOBS", "RUST_TEST_THREADS", "CI", "LAY_CARGO_LOCK_WAIT_SECONDS"}
            },
            "PATH": f"{self.bin}:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
            "CARGO_TARGET_DIR": str(self.root / "target"),
            "FAKE_CARGO_MARKER": str(self.marker),
            "LAY_RESOURCE_LOCK_PATH": str(self.lock_path),
            "LAY_CARGO_TARGET_POLL_SECONDS": "0.02",
            "LAY_RUST_TOOLCHAIN": "",
        }
        return environment

    def run_cargo_guard(
        self,
        environment: dict[str, str],
        arguments: list[str] | None = None,
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(CARGO_GUARD), *(arguments or ["check", "--locked"])],
            cwd=ROOT,
            env=environment,
            capture_output=True,
            text=True,
            check=False,
            timeout=10,
        )

    def terminate_and_wait(self, pid: int | None) -> None:
        if pid is None:
            return
        process_path = pathlib.Path(f"/proc/{pid}")
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            return
        deadline = time.monotonic() + 2.0
        while process_path.exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        if process_path.exists():
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                return
            deadline = time.monotonic() + 2.0
            while process_path.exists() and time.monotonic() < deadline:
                time.sleep(0.01)
        self.assertFalse(
            process_path.exists(),
            f"synthetic descendant {pid} survived cleanup",
        )

    def test_cargo_guard_defaults_to_two_jobs(self) -> None:
        environment = self.environment()
        environment.pop("CARGO_BUILD_JOBS", None)
        completed = self.run_cargo_guard(environment)
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertEqual("2", json.loads(self.marker.read_text(encoding="utf-8"))["jobs"])

    def test_cargo_guard_preserves_explicit_dedicated_host_jobs(self) -> None:
        environment = self.environment()
        environment["CARGO_BUILD_JOBS"] = "20"
        environment["LAY_RESOURCE_PROFILE"] = "dedicated-20cpu"
        environment["LAY_RESOURCE_GUARD_ACTIVE"] = "1"
        environment["LAY_RESOURCE_LEASE_HELD"] = "1"
        completed = self.run_cargo_guard(environment)
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertEqual("20", json.loads(self.marker.read_text(encoding="utf-8"))["jobs"])

    def test_cargo_guard_rejects_unscoped_twenty_job_override(self) -> None:
        environment = self.environment()
        environment["CARGO_BUILD_JOBS"] = "20"
        completed = self.run_cargo_guard(environment)
        self.assertEqual(75, completed.returncode, completed.stderr)
        self.assertIn("reason=profile_jobs", completed.stderr)
        self.assertFalse(self.marker.exists())

    def test_cargo_guard_rejects_cli_job_ceiling_bypasses(self) -> None:
        for arguments in (
            ["check", "-j20"],
            ["check", "-j", "20"],
            ["check", "--jobs=20"],
            ["check", "--jobs", "20"],
            ["check", "--config", "build.jobs=20"],
            ["check", "--config=build.jobs=20"],
        ):
            with self.subTest(arguments=arguments):
                self.marker.unlink(missing_ok=True)
                completed = self.run_cargo_guard(self.environment(), arguments)
                self.assertEqual(75, completed.returncode, completed.stderr)
                self.assertFalse(self.marker.exists())

    def test_cargo_guard_uses_same_host_lease_and_fails_before_cargo(self) -> None:
        with mock.patch.dict(os.environ, LAY_CARGO_LOCK_WAIT_SECONDS="180"):
            environment = self.environment()
        self.assertNotIn("LAY_CARGO_LOCK_WAIT_SECONDS", environment)
        with self.lock_path.open("w", encoding="utf-8") as lease:
            fcntl.flock(lease.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            completed = self.run_cargo_guard(environment)
        self.assertEqual(75, completed.returncode, completed.stderr)
        self.assertIn("reason=lock_busy", completed.stderr)
        self.assertFalse(self.marker.exists())

    def test_cargo_descendants_cannot_inherit_the_host_lease(self) -> None:
        descendant_pid_path = self.root / "descendant.pid"
        environment = self.environment()
        environment["FAKE_CARGO_DESCENDANT_PID"] = str(descendant_pid_path)

        descendant_pid = None
        try:
            completed = self.run_cargo_guard(environment)
            self.assertEqual(0, completed.returncode, completed.stderr)
            descendant_pid = int(descendant_pid_path.read_text(encoding="utf-8"))
            with self.lock_path.open("w", encoding="utf-8") as lease:
                fcntl.flock(lease.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        finally:
            if descendant_pid is None and descendant_pid_path.exists():
                descendant_pid = int(descendant_pid_path.read_text(encoding="utf-8"))
            self.terminate_and_wait(descendant_pid)

    def test_budget_monitor_descendants_cannot_inherit_the_host_lease(self) -> None:
        monitor_sleep_pid_path = self.root / "monitor-sleep.pid"
        monitor_sleep_fd8_state_path = self.root / "monitor-sleep-fd8-state"
        environment = self.environment()
        environment["FAKE_CARGO_HOLD_SECONDS"] = "0.2"
        environment["FAKE_MONITOR_SLEEP_PID"] = str(monitor_sleep_pid_path)
        environment["FAKE_MONITOR_SLEEP_FD8_STATE"] = str(
            monitor_sleep_fd8_state_path
        )
        environment["LAY_CARGO_TARGET_POLL_SECONDS"] = "30"

        monitor_sleep_pid = None
        try:
            completed = self.run_cargo_guard(environment)
            self.assertEqual(0, completed.returncode, completed.stderr)
            monitor_sleep_pid = int(
                monitor_sleep_pid_path.read_text(encoding="utf-8")
            )
            self.assertEqual(
                "closed",
                monitor_sleep_fd8_state_path.read_text(encoding="utf-8").strip(),
            )
            with self.lock_path.open("w", encoding="utf-8") as lease:
                fcntl.flock(lease.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        finally:
            if monitor_sleep_pid is None and monitor_sleep_pid_path.exists():
                monitor_sleep_pid = int(
                    monitor_sleep_pid_path.read_text(encoding="utf-8")
                )
            self.terminate_and_wait(monitor_sleep_pid)


class CombinedReleaseTests(unittest.TestCase):
    """Use the real entrypoints, recording each expensive child instead of compiling."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        scripts = self.root / "scripts"
        shutil.copytree(ROOT / "scripts/test_lanes", scripts / "test_lanes",
                        ignore=shutil.ignore_patterns("__pycache__"))
        for name in ("check-lay-changed.sh", "check-lay-full.sh"):
            src = ROOT / "scripts" / name
            if src.exists():
                (scripts / name).write_bytes(src.read_bytes())
                (scripts / name).chmod(0o700)
        for name in ("install.sh", "update.sh", "dev-reload.sh", "scripts/example.py", "scripts/install-remote.sh"):
            (self.root / name).touch()
        self.env = dict(os.environ, XDG_CACHE_HOME=str(self.root / ".git/cache"),
                        XDG_DATA_HOME=str(self.root / ".git/data"), LAY_RESOURCE_GUARD_ACTIVE="1",
                        PATH=str(scripts) + os.pathsep + os.environ["PATH"])
        # Reproduce standalone defaults even when this test runs inside the release audit.
        for key in ("LAY_AUDIT_50", "LAY_CHECK_PERFORMANCE", "LAY_CHECK_NGRAM",
                    "LAY_CHANGED_PERFORMANCE", "LAY_CHANGED_RELEASE", "LAY_CHANGED_CLIPPY",
                    "LAY_RUNTIME_SMOKE", "CI", "GITHUB_ACTIONS", "LAY_FORCE_FRESH"):
            self.env.pop(key, None)
        # The real audit invokes the architecture and formatting checks.
        for name in ("check-lay-tests.sh", "check-lay-lints.sh", "check-lay-audit-50.sh",
                     "check-architecture.sh", "cargo-guard.sh", "test-public-issues.sh",
                     "test-install-release-binaries.sh", "node", "python3"):
            f = scripts / name
            f.write_text("""#!/bin/bash
if [[ $1 == -B ]]; then exec /usr/bin/python3 "$@"; fi
echo "${0##*/} $*" >> .git/calls
if [[ "$*" == "$BREAK_AT" && -n "$BREAK_AT" ]]; then
    echo "error: deliberate failure" >&2
    exit 23
fi
if [[ $1 == all ]]; then
    echo 'test_evidence executed=12 reused=5 reason=matched'
    echo 'test_lanes=correctness,package selected=17 known_semantic_failures=0 infrastructure_failures=0 verdict=PASS'
fi
if [[ $1 == run ]]; then echo 'confidence: 1';fi
""")
            f.chmod(0o700)
        bash = scripts / "bash"
        bash.write_text("""#!/bin/bash
if [[ ${1:-} == -n ]]; then echo "bash $*" >> .git/calls; fi
exec /bin/bash "$@"
""")
        bash.chmod(0o700)
        for args in (["init", "-q"], ["add", "."], ["-c", "user.name=Lay", "-c",
                     "user.email=lay@example.invalid", "commit", "-qm", "base"], ["tag", "v1.0.0"]):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    def invoke(self, *args, failure="", entry="changed"):
        return subprocess.run([f"scripts/check-lay-{entry}.sh", *args], cwd=self.root,
                              env=dict(self.env, BREAK_AT=failure), text=True, capture_output=True)

    def add_path(self, name):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
        return path

    def add_recent_actions(self):
        journal = pathlib.Path(self.env["XDG_DATA_HOME"]) / "lay/recent_actions.jsonl"
        journal.parent.mkdir(parents=True, exist_ok=True)
        journal.write_text("{}\n")

    def assert_prechecks_once_before(self, calls, next_call="check-lay-tests.sh fetch"):
        extension = "extension/lay@radislabus-star.github.io"
        scripts = self.root / "scripts"
        python_files = " ".join(str(path.relative_to(self.root))
                                for path in sorted(scripts.glob("*.py")))
        shell_files = ("install.sh", "update.sh", "dev-reload.sh",
                       *(str(path.relative_to(self.root)) for path in sorted(scripts.glob("*.sh"))))
        prechecks = (
            f"python3 -m json.tool {extension}/metadata.json",
            f"node --check {extension}/lay-impl.js",
            f"node --check {extension}/extension.js",
            f"python3 -m py_compile {python_files}",
            *(f"bash -n {path}" for path in shell_files),
            "python3 -m unittest tests.test_firefox_compat_adapter tests.test_firefox_double_shift_probe",
            "python3 -m unittest tests.test_kde_ime_startup",
            "python3 -m unittest tests.test_ime_client_setup",
        )
        prior_calls = calls[:calls.index(next_call)]
        for check in prechecks:
            self.assertEqual(calls.count(check), 1, check)
            self.assertIn(check, prior_calls)

    def test_release_runs_shared_gates_once_and_preserves_changed_only_work(self):
        self.add_path("tests/test_kde_ime_startup.py")
        self.add_path("tests/test_firefox_double_shift_probe.py")
        self.add_path("scripts/dev-check.py")
        self.add_recent_actions()
        p = self.invoke("--release")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        result = json.loads(p.stdout)
        self.assertEqual((result["status"], result["selected"]), ("PASS", 17))
        self.assertEqual((result["executed"], result["reused"]), (12, 5))
        calls = (self.root / ".git/calls").read_text().splitlines()
        for call in ("check-lay-tests.sh all", "check-lay-tests.sh self-test",
                     "check-lay-tests.sh performance",
                     "check-lay-lints.sh ", "check-lay-audit-50.sh "):
            self.assertEqual(calls.count(call), 1, call)
        change_checks = [
            "cargo-guard.sh check --lib --bins",
            "cargo-guard.sh run --quiet --bin lay-debug-actions -- --transition-replay",
            "cargo-guard.sh run --quiet --bin lay-debug-actions -- --unsafe-gate",
        ]
        self.assertEqual([call for call in calls if call in change_checks], change_checks)
        self.assert_prechecks_once_before(calls, change_checks[0])
        self.assertLess(calls.index(change_checks[-1]), calls.index("check-lay-tests.sh fetch"))
        self.assertEqual(len(p.stdout.splitlines()), 1)
        self.assertIn("lay full check OK", pathlib.Path(result["log"]).read_text())

    def test_service_input_selects_both_routes_across_git_ranges(self):
        def git(*args):
            subprocess.run(["git", "-c", "user.name=Lay", "-c", "user.email=lay@example.invalid",
                            *args], cwd=self.root, check=True, capture_output=True)

        def verify(change, ordinary=True):
            for mode in ("--compact", "--release"):
                with self.subTest(change=change, mode=mode):
                    log = self.root / ".git/calls"
                    log.unlink(missing_ok=True)
                    p = self.invoke(mode, *(["HEAD"] if mode == "--release" else []))
                    self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
                    calls = log.read_text().splitlines()
                    lanes = "check-lay-tests.sh all"
                    check = "cargo-guard.sh check --lib --bins"
                    self.assertEqual(calls.count(lanes), int(ordinary or mode == "--release"))
                    self.assertEqual(calls.count(check), int(ordinary))
                    for action in ("--transition-replay", "--unsafe-gate"):
                        replay = "cargo-guard.sh run --quiet --bin lay-debug-actions -- " + action
                        self.assertEqual(calls.count(replay), int(ordinary))
                        if ordinary:
                            self.assertLess(calls.index(check), calls.index(replay))
                            self.assertEqual(calls.index(replay) < calls.index(lanes), mode == "--release")

        self.add_recent_actions()
        unit = self.add_path("systemd/lay-l3-online.service")
        unit.write_text("CPUQuota=25%\n")
        verify("untracked")
        git("add", "--", "systemd")
        git("commit", "-qm", "service")
        old = unit.stat().st_mtime_ns
        unit.write_text("CPUQuota=26%\n")
        os.utime(unit, ns=(old, old))
        self.assertEqual(unit.stat().st_mtime_ns, old)
        verify("same size and mtime")
        p = self.invoke("--compact", failure="all")
        self.assertEqual(p.returncode, 23)
        self.assertEqual(json.loads(p.stdout)["status"], "FAIL")
        unit.unlink()
        verify("deleted")
        git("restore", "--", "systemd")
        git("mv", "systemd/lay-l3-online.service", "moved.md")
        verify("renamed out")
        git("commit", "-qm", "moved")
        # Worktree is clean. Release must still see the removed name since the base.
        log = self.root / ".git/calls"
        log.unlink()
        p = self.invoke("--release", "HEAD^")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        self.assertIn("cargo-guard.sh check --lib --bins", log.read_text().splitlines())
        git("mv", "moved.md", "systemd/lay-l3-online.service")
        verify("renamed in")
        git("commit", "-qm", "returned")
        self.add_path("docs/usage.md")
        verify("docs only", ordinary=False)
        foreign = self.add_path("outside/unknown.input")
        verify("unknown plus docs")
        foreign.unlink()
        self.add_path("systemd/README.md")
        verify("markdown under an input root")

    def test_source_roots_take_precedence_and_invalid_plan_cannot_skip_rust(self):
        # Extend only the fixture's source plan in a clean commit. No production
        # path list belongs here. The old, pre-TD-536 plan lived in cli.
        drivers = self.root / "scripts/test_lanes"
        source = drivers / "reuse.py"
        if "SOURCE_ROOTS = (" not in source.read_text():
            source = drivers / "cli.py"
        with source.open("a") as out:
            out.write('\nSOURCE_ROOTS += ("docs",)\n')
        subprocess.run(["git", "-c", "user.name=Lay", "-c", "user.email=lay@example.invalid",
                        "commit", "-qam", "extend fixture roots"], cwd=self.root, check=True)
        self.add_path("docs/example.md")
        p = self.invoke("--compact")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        self.assertIn("check-lay-tests.sh all", (self.root / ".git/calls").read_text().splitlines())
        with source.open("a") as out:
            out.write("\nSOURCE_ROOTS = ()\n")
        for mode in ("--compact", "--release"):
            with self.subTest(mode=mode):
                p = self.invoke(mode)
                self.assertNotEqual(p.returncode, 0)
                self.assertIn("invalid test source roots", json.loads(p.stdout)["diagnostic"])

    def test_vendored_dependency_alone_runs_rust_and_release_replay(self):
        self.add_recent_actions()
        calls = self.root / ".git/calls"
        for name, mode in (("vendor/local/src/lib.rs", "--compact"),
                           ("vendor/local/Cargo.toml", "--release"),
                           ("LICENSE", "--compact")):
            with self.subTest(path=name):
                changed = self.add_path(name)
                calls.unlink(missing_ok=True)
                result = self.invoke(mode)
                changed.unlink()
                self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
                recorded = calls.read_text().splitlines()
                self.assertEqual(recorded.count("cargo-guard.sh check --lib --bins"), 1)
                for action in ("--transition-replay", "--unsafe-gate"):
                    command = "cargo-guard.sh run --quiet --bin lay-debug-actions -- " + action
                    self.assertEqual(recorded.count(command), 1)
                self.assertEqual(recorded.count("check-lay-tests.sh all"), 1)

    def test_release_checks_stale_xrdp_pair_even_without_installer_changes(self):
        p = self.invoke("--release")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        calls = (self.root / ".git/calls").read_text().splitlines()
        checks = [line for line in calls if line.startswith("python3 tests/test_update_menu.py ")]
        self.assertEqual(len(checks), 1)
        self.assertIn("UpdateMenuTests.test_xrdp_new_tag_repairs_only_existing_stale_pair_before_checkout",
                      checks[0].split())
        self.assertIn("UpdateMenuTests.test_xrdp_new_tag_stops_if_pair_stays_stale_or_owner_changes_during_repair",
                      checks[0].split())
        p = self.invoke("--release", failure=checks[0].removeprefix("python3 "))
        self.assertEqual(p.returncode, 23, p.stderr + p.stdout)
        self.assertEqual(json.loads(p.stdout)["status"], "FAIL")

    def test_inconsistent_or_missing_reuse_counts_do_not_pass(self):
        script = self.root / "scripts/check-lay-tests.sh"
        code = script.read_text()
        for replacement in ("test_evidence executed=17 reused=5 ", "no_counts "):
            script.write_text(code.replace("test_evidence executed=12 reused=5 ", replacement))
            result = self.invoke("--release")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("executed/reused", json.loads(result.stdout)["diagnostic"])

    def test_clean_commit_and_deleted_path_select_installer_tests(self):
        for args in (["rm", "-q", "scripts/install-remote.sh"], ["-c", "user.name=Lay", "-c",
                     "user.email=lay@example.invalid", "commit", "-qm", "removed updater"]):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)
        p = self.invoke("--release")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        self.assertEqual((self.root / ".git/calls").read_text().count("test-public-issues.sh "), 1)
        self.assertNotIn("tests/test_update_menu.py", (self.root / ".git/calls").read_text())

    def test_release_checks_committed_whitespace_before_heavy_work(self):
        (self.root / "example.txt").write_text("trailing spaces  \n")
        for args in (["add", "example.txt"], ["-c", "user.name=Lay", "-c",
                     "user.email=lay@example.invalid", "commit", "-qm", "trailing spaces"]):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)
        p = self.invoke("--release", "v1.0.0")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("example.txt", json.loads(p.stdout)["diagnostic"])
        self.assertFalse((self.root / ".git/calls").exists())

    def test_full_python_failure_stops_before_rust_in_both_entrypoints(self):
        self.add_path("src/change.rs")
        self.add_recent_actions()
        call_log = self.root / ".git/calls"
        for entry, mode, failure in (
            ("full", "--compact", "-m unittest tests.test_kde_ime_startup"),
            ("changed", "--release",
             "-m unittest tests.test_firefox_compat_adapter tests.test_firefox_double_shift_probe"),
        ):
            with self.subTest(entry=entry):
                call_log.unlink(missing_ok=True)
                p = self.invoke(mode, entry=entry, failure=failure)
                self.assertEqual(p.returncode, 23, p.stderr + p.stdout)
                result = json.loads(p.stdout)
                self.assertEqual(result["status"], "FAIL")
                self.assertIn("deliberate failure", result["diagnostic"])
                calls = call_log.read_text().splitlines()
                self.assertEqual(calls[-1], f"python3 {failure}")
                self.assertFalse(any(call.startswith("check-lay-tests.sh ") for call in calls), calls)
                self.assertNotIn("cargo-guard.sh check --lib --bins", calls)
                self.assertFalse(any("--bin lay-debug-actions" in call for call in calls), calls)

    def test_release_replay_failure_stops_before_rust_lanes(self):
        self.add_path("src/change.rs")
        self.add_recent_actions()
        failure = "run --quiet --bin lay-debug-actions -- --unsafe-gate"
        p = self.invoke("--release", failure=failure)
        self.assertEqual(p.returncode, 23, p.stderr + p.stdout)
        result = json.loads(p.stdout)
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("deliberate failure", result["diagnostic"])
        calls = (self.root / ".git/calls").read_text().splitlines()
        self.assert_prechecks_once_before(calls, "cargo-guard.sh check --lib --bins")
        self.assertEqual(calls[-1], f"cargo-guard.sh {failure}")
        self.assertFalse(any(call.startswith("check-lay-tests.sh ") for call in calls), calls)

    def test_clean_release_and_failed_child_cannot_be_reported_as_pass(self):
        p = self.invoke("--release", failure="all")
        self.assertEqual(p.returncode, 23, p.stderr + p.stdout)
        result = json.loads(p.stdout)
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("deliberate failure", result["diagnostic"])
        calls = (self.root / ".git/calls").read_text().splitlines()
        self.assert_prechecks_once_before(calls)
        self.assertEqual(calls[-1], "check-lay-tests.sh all")
        self.assertNotIn("check-lay-lints.sh ", calls)

    def test_standalone_changed_checks_second_shell_file(self):
        (self.root / "a.sh").touch()
        (self.root / "b.sh").write_text("if then\n")
        p = self.invoke("--compact")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("b.sh", json.loads(p.stdout)["diagnostic"])

    def test_clean_changed_run_does_not_claim_rust_execution(self):
        p = self.invoke("--compact")
        self.assertEqual(p.returncode, 0)
        self.assertEqual(json.loads(p.stdout)["status"], "NO_CHANGES")
        self.assertNotIn("tests/test_update_menu.py", (self.root / ".git/calls").read_text())
        self.assertNotIn("check-lay-tests.sh all", (self.root / ".git/calls").read_text())

    def test_lay_work_changes_run_self_test_with_or_without_graph_indexes(self):
        self.add_path("tests/test_lay_work.py")
        call_log = self.root / ".git/calls"
        for with_graph in (False, True):
            with self.subTest(with_graph=with_graph):
                if with_graph:
                    self.add_path("graphify-out/graph.json")
                    self.add_path("graphify-out/source_graph_binding.json")
                call_log.unlink(missing_ok=True)
                p = self.invoke("--compact")
                self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
                result = json.loads(p.stdout)
                self.assertEqual((result["status"], result["rust"]), ("PASS", "NOT_RUN"))
                calls = call_log.read_text().splitlines()
                self.assertEqual(calls.count("check-lay-tests.sh self-test"), 1)
                self.assertIn("python3 -m py_compile tests/test_lay_work.py", calls)
                self.assertNotIn("check-lay-tests.sh all", calls)
                self.assertFalse(any(call.startswith("cargo-guard.sh ") for call in calls))

        p = self.invoke("--compact", failure="self-test")
        self.assertEqual(p.returncode, 23, p.stderr + p.stdout)
        self.assertEqual(json.loads(p.stdout)["status"], "FAIL")

    def test_native_diagnostic_changes_run_offline_tests(self):
        self.add_path("scripts/native_diagnostics/xrdp.py")
        self.add_path("tests/test_xrdp_diagnostics.py")
        p = self.invoke("--compact")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        result = json.loads(p.stdout)
        self.assertEqual((result["status"], result["rust"]), ("PASS", "NOT_RUN"))
        calls = (self.root / ".git/calls").read_text().splitlines()
        self.assertIn("python3 -m unittest tests.test_native_diagnostics_suite tests.test_xrdp_diagnostics",
                      calls)
        self.assertNotIn("check-lay-tests.sh all", calls)
        self.assertFalse(any(call.startswith("cargo-guard.sh ") for call in calls))

    def test_tooling_mixed_with_rust_unknown_paths_or_compiled_receipt_keeps_rust(self):
        self.add_path("scripts/lay-work.py")
        call_log = self.root / ".git/calls"
        for name in ("src/input.rs", "tests/test_unknown.py", "graphify-out/unknown.json",
                     "src/generated/architecture_graph_receipt.json"):
            with self.subTest(name=name):
                mixed = self.add_path(name)
                call_log.unlink(missing_ok=True)
                p = self.invoke("--compact")
                mixed.unlink()
                self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
                calls = call_log.read_text().splitlines()
                self.assertIn("check-lay-tests.sh self-test", calls)
                self.assertIn("check-lay-tests.sh all", calls)
                self.assertIn("cargo-guard.sh check --lib --bins", calls)

    def test_renamed_tooling_path_keeps_rust_even_with_recreated_old_name(self):
        original = self.add_path("tests/test_lay_work.py")
        renamed = original.with_name("test_lay_report.py")
        for args in (["add", "--", "tests"], ["-c", "user.name=Lay", "-c",
                     "user.email=lay@example.invalid", "commit", "-qm", "tooling baseline"],
                     ["mv", str(original.relative_to(self.root)), str(renamed.relative_to(self.root))]):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

        call_log = self.root / ".git/calls"
        for recreated in (False, True):
            with self.subTest(recreated=recreated):
                if recreated:
                    original.touch()
                call_log.unlink(missing_ok=True)
                p = self.invoke("--compact")
                self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
                self.assertIn("check-lay-tests.sh all", call_log.read_text().splitlines())

    def test_tooling_only_change_keeps_release_and_requested_rust_checks(self):
        self.add_path("tests/test_lay_work.py")
        call_log = self.root / ".git/calls"
        p = self.invoke("--release")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        self.assertEqual(json.loads(p.stdout)["scope"], "full_source")
        calls = call_log.read_text().splitlines()
        self.assertEqual(calls.count("check-lay-tests.sh all"), 1)
        self.assertIn("check-lay-audit-50.sh ", calls)

        call_log.unlink()
        self.add_recent_actions()
        self.env["LAY_CHANGED_PERFORMANCE"] = "1"
        self.env["LAY_CHANGED_CLIPPY"] = "1"
        self.env["LAY_CHANGED_RELEASE"] = "1"
        p = self.invoke("--compact")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        calls = call_log.read_text().splitlines()
        self.assertIn("check-lay-tests.sh performance", calls)
        self.assertIn("check-lay-lints.sh ", calls)
        self.assertIn("cargo-guard.sh build --release --bins --features research-tools", calls)
        self.assertEqual(calls.count("cargo-guard.sh check --lib --bins"), 1)
        self.assertEqual(calls.count("cargo-guard.sh run --quiet --bin lay-debug-actions -- --transition-replay"), 1)
        self.assertEqual(calls.count("cargo-guard.sh run --quiet --bin lay-debug-actions -- --unsafe-gate"), 1)

    def test_ci_and_forced_fresh_tooling_changes_keep_rust_checks(self):
        self.add_path("tests/test_lay_work.py")
        call_log = self.root / ".git/calls"
        for key, value in (("CI", "true"), ("GITHUB_ACTIONS", "1"), ("LAY_FORCE_FRESH", "1")):
            with self.subTest(key=key):
                call_log.unlink(missing_ok=True)
                self.env[key] = value
                try:
                    p = self.invoke("--compact")
                finally:
                    del self.env[key]
                self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
                calls = call_log.read_text().splitlines()
                self.assertIn("check-lay-tests.sh all", calls)
                self.assertIn("cargo-guard.sh check --lib --bins", calls)

    def test_full_alone_keeps_all_tests(self):
        self.add_recent_actions()
        p = self.invoke("--compact", entry="full")
        self.assertEqual(p.returncode, 0, p.stderr + p.stdout)
        self.assertEqual(json.loads(p.stdout)["selected"], 17)
        calls = (self.root / ".git/calls").read_text().splitlines()
        self.assertEqual(calls.count("check-architecture.sh "), 1)
        self.assertEqual(calls.count("cargo-guard.sh fmt --all --check"), 1)
        self.assertNotIn("check-lay-audit-50.sh ", calls)
        self.assertNotIn("check-lay-tests.sh performance", calls)
        self.assertNotIn("cargo-guard.sh check --lib --bins", calls)
        self.assertFalse(any("--bin lay-debug-actions" in call for call in calls), calls)
        self.assert_prechecks_once_before(calls)


class ResourceEntrypointContractTests(unittest.TestCase):
    def test_heavy_entrypoints_enter_one_resource_owner(self) -> None:
        changed = (ROOT / "scripts" / "check-lay-changed.sh").read_text(encoding="utf-8")
        full = (ROOT / "scripts" / "check-lay-full.sh").read_text(encoding="utf-8")
        lanes = (ROOT / "scripts" / "check-lay-tests.sh").read_text(encoding="utf-8")
        for source in (changed, full, lanes):
            self.assertIn("LAY_RESOURCE_GUARD_ACTIVE", source)
            self.assertIn("lay-resource-guard.sh", source)
        self.assertIn("self-test)", lanes)
        self.assertIn("live)", lanes)

    def test_changed_and_full_semantic_commands_remain_present(self) -> None:
        changed = (ROOT / "scripts" / "check-lay-changed.sh").read_text(encoding="utf-8")
        full = (ROOT / "scripts" / "check-lay-full.sh").read_text(encoding="utf-8")
        for marker in (
            "scripts/check-lay-tests.sh all",
            "cargo check --lib --bins",
            "--transition-replay",
            "--unsafe-gate",
            "check_cargo_and_replay",
            "finish --with-check-and-replay",
        ):
            self.assertIn(marker, changed)
        self.assertIn(
            'if "$with_check_and_replay"; then\n'
            '  source "$ROOT/scripts/check-lay-changed.sh"\n'
            '  check_cargo_and_replay\n'
            'fi',
            full,
        )
        self.assertEqual(full.count("check_cargo_and_replay"), 1)
        for marker in (
            "scripts/check-lay-tests.sh all",
            "scripts/check-lay-lints.sh",
            "cargo build --release --bins --features research-tools",
        ):
            self.assertIn(marker, full)

    def test_guard_changes_run_resource_tests_and_ci_direct_mode_is_explicit(self) -> None:
        changed = (ROOT / "scripts" / "check-lay-changed.sh").read_text(encoding="utf-8")
        workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        for marker in (
            "lay-resource-guard",
            "cargo-guard",
            "resource_guard",
            "scripts/check-lay-tests.sh self-test",
        ):
            self.assertIn(marker, changed)
        self.assertIn("LAY_RESOURCE_GUARD_MODE: direct", workflow)

    def test_changed_shell_files_have_valid_syntax(self) -> None:
        completed = subprocess.run(
            [
                "bash",
                "-n",
                str(RESOURCE_GUARD),
                str(CARGO_GUARD),
                str(ROOT / "scripts" / "check-lay-changed.sh"),
                str(ROOT / "scripts" / "check-lay-full.sh"),
                str(ROOT / "scripts" / "check-lay-tests.sh"),
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(0, completed.returncode, completed.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
