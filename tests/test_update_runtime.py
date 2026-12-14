"""Loaded-file verification without contacting the user's D-Bus or IBus."""
import hashlib
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import lay_update_runtime as runtime
sys.path.pop(0)


class RuntimeTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.bin = self.root / "lib/lay/bin"
        self.bin.mkdir(parents=True)
        (self.root / "bin").mkdir()
        for change in (patch.object(runtime, "BIN", self.bin),
                       patch.object(runtime, "LOCAL", self.root),
                       patch.dict(os.environ, HOME=temp.name, WAYLAND_DISPLAY="isolated",
                                  DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent")):
            change.start()
            self.addCleanup(change.stop)

    def binaries(self):
        manifest = self.bin / ".release-sha256"
        for name in sorted(runtime.NAMES):
            binary = self.bin / name
            binary.write_text(f"#!/bin/sh\necho {name} 1.0.165\n")
            binary.chmod(0o755)
            (self.root / "bin" / name).symlink_to(binary)
            with manifest.open("a") as out:
                out.write(hashlib.sha256(binary.read_bytes()).hexdigest() + "  " + name + "\n")
        return manifest

    def test_complete_installation_and_same_version_tampering(self):
        self.binaries()
        self.assertEqual("1.0.165", runtime.identify())
        runtime.verify_files("1.0.165")
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.164")
        (self.bin / runtime.ENGINE).write_text("#!/bin/sh\necho lay-ibus-engine 1.0.165\n#wrong\n")
        with self.assertRaisesRegex(RuntimeError, runtime.ENGINE):
            runtime.verify_files("1.0.165")

    def test_bad_cli_requires_two_matching_witnesses_before_repair(self):
        self.binaries()
        marker = self.root / "must-not-run"
        cli = self.bin / "lay"
        cli.write_text(f"#!/bin/sh\ntouch '{marker}'\necho lay 5.0.0\n")
        self.assertEqual("1.0.165", runtime.identify())
        self.assertFalse(marker.exists())
        cli.unlink()
        self.assertEqual("1.0.165", runtime.identify())
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.165")
        with patch.object(runtime, "output", side_effect=["lay-daemon 1.0.165", "lay-ibus-engine 1.0.166"]), \
                self.assertRaisesRegex(RuntimeError, "невозможно"):
            runtime.identify()
        (self.bin / runtime.ENGINE).unlink()
        with self.assertRaises(RuntimeError):
            runtime.identify()

    def test_missing_duplicate_and_unexpected_files(self):
        manifest = self.binaries()
        lines = manifest.read_text().splitlines(True)
        for subset in (lines[1:], lines + lines[:1], lines + ["a" * 64 + "  ../outside\n"]):
            manifest.write_text("".join(subset))
            with self.assertRaises(RuntimeError):
                runtime.verify_files("1.0.165")

    def test_launcher_must_select_exact_binary(self):
        self.binaries()
        link = self.root / "bin" / runtime.ENGINE
        link.unlink()
        link.symlink_to(self.bin / "lay")
        with self.assertRaisesRegex(RuntimeError, runtime.ENGINE):
            runtime.verify_files("1.0.165")

    def test_deleted_executable_same_name_and_foreign_session(self):
        binary = self.bin / runtime.ENGINE
        shutil.copy2(sys.executable, binary)
        with subprocess.Popen([binary, "-c", "import time;print('ready',flush=True);time.sleep(15)"],
                              stdout=subprocess.PIPE) as child:
            try:
                self.assertEqual(b"ready\n", child.stdout.readline())
                self.assertTrue(runtime.loaded(child.pid, runtime.ENGINE))
                binary.unlink()
                shutil.copy2(sys.executable, binary)
                self.assertFalse(runtime.loaded(child.pid, runtime.ENGINE))
                for env in ({"WAYLAND_DISPLAY": "other"}, {"LAY_CONFIG_PATH": "/elsewhere"}):
                    with patch.dict(os.environ, env), self.assertRaises(RuntimeError):
                        runtime.retire(child.pid, runtime.ENGINE, lambda: True)
                with self.assertRaises(RuntimeError):
                    runtime.retire(child.pid, runtime.ENGINE, lambda: False)
                self.assertIsNone(child.poll())
                runtime.retire(child.pid, runtime.ENGINE, lambda: True)
                self.assertEqual(-signal.SIGTERM, child.wait(timeout=2))
            finally:
                if child.poll() is None:
                    child.terminate()

    def test_stubborn_reader_escalates_only_after_pin_and_recheck(self):
        binary = self.bin / runtime.SERVER
        shutil.copy2(sys.executable, binary)
        with subprocess.Popen([binary, "-c", "import signal,time; signal.signal(signal.SIGTERM,"
                              "signal.SIG_IGN);print('ready',flush=True);time.sleep(15)"],
                              stdout=subprocess.PIPE) as child:
            try:
                self.assertEqual(b"ready\n", child.stdout.readline())
                binary.unlink()
                shutil.copy2(sys.executable, binary)
                checks = []
                runtime.retire(child.pid, runtime.SERVER, lambda: not checks.append(True))
                self.assertEqual([True, True], checks)
                self.assertEqual(-signal.SIGKILL, child.wait(timeout=2))
            finally:
                if child.poll() is None:
                    child.kill()

    def test_clean_or_stopped_services_are_never_started(self):
        with patch.object(runtime, "snapshot", return_value=({"lay-daemon": (8, True)}, "xkb:us::eng")), \
                patch.object(runtime, "refresh_unit") as change, patch.object(runtime, "switch") as select:
            runtime.verify_runtime(True)
            change.assert_not_called()
            select.assert_not_called()

    def test_check_does_not_change_runtime_and_owned_input_defers_repairs(self):
        state = ({runtime.ENGINE: (8, False), runtime.SERVER: (9, False)}, "lay-ime-ru")
        with patch.object(runtime, "snapshot", return_value=state), \
                patch.object(runtime, "engine_pid", side_effect=RuntimeError("busy")) as owner, \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "switch") as select:
            with self.assertRaisesRegex(RuntimeError, "старые"):
                runtime.verify_runtime(False)
            owner.assert_not_called()
            with self.assertRaisesRegex(RuntimeError, "busy"):
                runtime.verify_runtime(True)
            retire.assert_not_called()
            select.assert_not_called()

    def test_same_language_handoff_restores_ibus_even_when_retire_fails(self):
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-ru", "xkb:ru::rus", "xkb:ru::rus"]), \
                patch.object(runtime, "switch", side_effect=["xkb:ru::rus", "lay-ime-ru"]) as change, \
                patch.object(runtime, "retire", side_effect=RuntimeError("fail")):
            with self.assertRaisesRegex(RuntimeError, "fail"):
                runtime.refresh_engine(8, "lay-ime-ru")
            self.assertEqual(change.call_args_list, [call("lay-ime-ru", fallback=True), call("lay-ime-ru")])

    def test_controller_maps_both_languages_and_reads_back_without_real_ibus(self):
        stub = self.root / "ibus"
        stub.write_text('#!/bin/sh\nif [ -n "$2" ]; then echo "$2" > "$HOME/engine"; fi\n'
                        'cat "$HOME/engine"\n')
        stub.chmod(0o755)
        with patch.dict(os.environ, PATH=f"{self.root}:/usr/bin"):
            for name, xkb in [("lay-ime-us", "xkb:us::eng"), ("lay-ime-ru", "xkb:ru::rus")]:
                self.assertEqual(xkb, runtime.switch(name, fallback=True))
                self.assertEqual(name, runtime.switch(name))

    def test_ime_requires_new_owner_and_same_layout(self):
        with patch.object(runtime, "engine_pid", side_effect=[8, 8, 8, 12]) as owner, \
                patch.object(runtime, "engine", side_effect=["lay-ime-us", "xkb:us::eng",
                                                             "xkb:us::eng", "xkb:us::eng", "lay-ime-us"]), \
                patch.object(runtime, "switch", side_effect=["xkb:us::eng", "lay-ime-us"]), \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "loaded", return_value=True) as verify:
            retire.side_effect = lambda pid, name, same_owner: self.assertTrue(same_owner())
            runtime.refresh_engine(8, "lay-ime-us")
            self.assertEqual(retire.call_args.args[:2], (8, runtime.ENGINE))
            self.assertEqual(owner.call_args_list, [call(idle=True), call(), call(), call()])
            verify.assert_called_once_with(12, runtime.ENGINE)

    def test_external_layout_change_is_not_overwritten(self):
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-us", "other", "other"]), \
                patch.object(runtime, "switch", return_value="xkb:us::eng") as change, \
                patch.object(runtime, "retire") as retire, self.assertRaises(RuntimeError):
            try:
                runtime.refresh_engine(8, "lay-ime-us")
            finally:
                change.assert_called_once_with("lay-ime-us", fallback=True)
                retire.assert_not_called()

    def test_dedicated_check_requires_both_files_and_the_ibus_owner(self):
        with patch.dict(sys.modules, {}), patch.object(sys, "path", [str(Path(runtime.__file__).parent), *sys.path]):
            from compat import lay_xrdp_refresh as xrdp
            with patch.object(xrdp, "session_units", return_value={"d": "lay-daemon", "i": runtime.ENGINE}), \
                    patch.object(xrdp, "inspect_unit") as inspect, patch.object(xrdp, "ime_ready") as ready:
                for states in ([(8, True), (9, False)], [None], [(8, True), (9, True)]):
                    inspect.side_effect = states
                    ready.return_value = False
                    with self.assertRaises(RuntimeError):
                        runtime.verify_xrdp()
                inspect.side_effect = [(8, True), (9, True)]
                ready.return_value = True
                runtime.verify_xrdp()

    def test_daemon_restart_exit_zero_needs_process_evidence(self):
        with patch.object(runtime, "output", return_value="") as manager, \
                patch.object(runtime, "unit_pid", return_value=80), patch.object(runtime, "loaded", return_value=False):
            with self.assertRaisesRegex(RuntimeError, "прежний"):
                runtime.refresh_unit("lay-daemon", 80)
            self.assertEqual([cmd.args[2] for cmd in manager.call_args_list], ["try-restart", "restart"])

    def test_manager_can_report_a_pid_before_exec_finishes(self):
        with patch.object(runtime, "output", return_value="") as manager, \
                patch.object(runtime, "unit_pid", side_effect=[80, 81, 81]), \
                patch.object(runtime, "loaded", side_effect=[False, PermissionError(), True]):
            runtime.refresh_unit("lay-daemon", 80)
            manager.assert_called_once_with("systemctl", "--user", "try-restart", "lay-daemon.service")

    def test_stale_workers_repaired_independently_of_current_daemon(self):
        current = {"lay-daemon": (5, True)}
        stale = {**current, runtime.SERVER: (7, False), "lay-nanda-wave-train": (8, False)}
        after = {**current, "lay-nanda-wave-train": (9, True)}
        with patch.object(runtime, "snapshot", side_effect=[(stale, None), (after, None)]), \
                patch.object(runtime, "retire") as retire, patch.object(runtime, "refresh_unit") as services:
            runtime.verify_runtime(True)
            self.assertEqual(retire.call_args.args[:2], (7, runtime.SERVER))
            services.assert_called_once_with("lay-nanda-wave-train", 8)

    def test_missing_daemon_after_refresh_is_not_success(self):
        with patch.object(runtime, "snapshot", side_effect=[({"lay-daemon": (5, False)}, None), ({}, None)]), \
                patch.object(runtime, "refresh_unit"):
            with self.assertRaisesRegex(RuntimeError, "подтверждена"):
                runtime.verify_runtime(True)

    def test_learner_must_not_reenable_stopped_daemon(self):
        with patch.object(runtime, "unit_pid", side_effect=[5, None]), patch.object(runtime, "loaded", return_value=False), \
                patch.object(runtime, "output") as manager, self.assertRaisesRegex(RuntimeError, "L3"):
            runtime.refresh_unit("lay-nanda-wave-train", 5)
        manager.assert_not_called()

    def test_interrupted_handoff_is_not_a_disabled_engine(self):
        state = dict(pid=8, layout="lay-ime-ru")

        def switch(name, *, fallback=False):
            if fallback:
                state.update(pid=None, layout="xkb:ru::rus")
                return state["layout"]
            if not state.get("can_restore"):
                raise RuntimeError("interrupted restore")
            state.update(pid=109, layout=name)
            return name

        with patch.dict(os.environ, XDG_RUNTIME_DIR=str(self.root)), patch.multiple(
                runtime, unit_pid=lambda unit: None, loaded_files=lambda *a: {},
                engine_pid=lambda **kw: state["pid"], engine=lambda: state["layout"],
                server_pid=lambda: None, loaded=lambda pid, name: pid == 109, switch=switch):
            with self.assertRaisesRegex(RuntimeError, "interrupted restore"):
                runtime.verify_runtime(True)
            state["can_restore"] = True
            with self.assertRaises(RuntimeError):
                runtime.verify_runtime(False)
            with patch.dict(os.environ, LAY_CONFIG_PATH="different-profile"):
                runtime.verify_runtime(True)
                self.assertIsNone(state["pid"])
            with patch.dict(os.environ, WAYLAND_DISPLAY="another"):
                runtime.verify_runtime(True)
                self.assertIsNone(state["pid"])
            runtime.verify_runtime(True)
            self.assertEqual((state["layout"], state["pid"]), ("lay-ime-ru", 109))
            state.update(pid=None, layout="xkb:ru::rus")
            runtime.verify_runtime(True)
            self.assertIsNone(state["pid"])
            state.update(pid=8, layout="lay-ime-ru", can_restore=False)
            with self.assertRaisesRegex(RuntimeError, "interrupted restore"):
                runtime.verify_runtime(True)
            state["layout"] = "xkb:us::eng"
            runtime.verify_runtime(True)
            self.assertEqual(state["layout"], "xkb:us::eng")
            self.assertIsNone(state["pid"])

    def test_custom_lexical_server_socket_is_the_only_one_contacted(self):
        with socket.socket(socket.AF_UNIX) as server:
            path = str(self.root / "private.sock")
            server.bind(path)
            server.listen()
            with patch.dict(os.environ, LAY_L11_SOCKET=path, XDG_RUNTIME_DIR=str(self.root)):
                self.assertEqual(runtime.server_pid(), os.getpid())
        with patch.dict(os.environ, XDG_RUNTIME_DIR=str(self.root)):
            self.assertIsNone(runtime.server_pid())

    def test_returned_engine_after_retire_failure_does_not_override_a_later_stop(self):
        record = self.root / "handoff"
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", side_effect=["lay-ime-ru", "xkb:ru::rus",
                                                            "xkb:ru::rus", "lay-ime-ru"]), \
                patch.object(runtime, "switch", side_effect=["xkb:ru::rus", "lay-ime-ru"]), \
                patch.object(runtime, "retire", side_effect=RuntimeError("busy")):
            with self.assertRaisesRegex(RuntimeError, "busy"):
                runtime.refresh_engine(8, "lay-ime-ru", record)
        self.assertFalse(record.exists())

    def test_failed_switch_before_handoff_leaves_no_recovery_claim(self):
        record = self.root / "handoff"
        with patch.object(runtime, "engine_pid", return_value=8), \
                patch.object(runtime, "engine", return_value="lay-ime-us"), \
                patch.object(runtime, "switch", side_effect=RuntimeError("unchanged")), \
                self.assertRaisesRegex(RuntimeError, "unchanged"):
            runtime.refresh_engine(8, "lay-ime-us", record)
        self.assertFalse(record.exists())

    def test_missing_service_does_not_count_as_deliberately_stopped(self):
        for state in ("not-found", "error"):
            result = f"Id=lay-daemon.service\nLoadState={state}\nActiveState=inactive\nMainPID=0"
            with patch.object(runtime, "output", return_value=result), self.assertRaises(RuntimeError):
                runtime.unit_pid("lay-daemon.service")
        for state in ("loaded", "masked"):
            result = f"Id=lay-daemon.service\nLoadState={state}\nActiveState=inactive\nMainPID=0"
            with patch.object(runtime, "output", return_value=result):
                self.assertIsNone(runtime.unit_pid("lay-daemon.service"))

    def test_daemon_already_replaced_learner_before_its_turn(self):
        with patch.object(runtime, "unit_pid", return_value=91), \
                patch.object(runtime, "loaded", return_value=True) as verify, \
                patch.object(runtime, "output") as manager:
            runtime.refresh_unit("lay-nanda-wave-train", 80)
            verify.assert_called_once_with(91, "lay-nanda-wave-train")
            manager.assert_not_called()
            verify.return_value = False
            with self.assertRaises(RuntimeError):
                runtime.refresh_unit("lay-nanda-wave-train", 80)
            manager.assert_not_called()

    def test_interruption_after_binary_promotion_can_identify_but_never_confirm(self):
        current = self.binaries()
        previous = current.read_bytes()
        (self.bin / ".next-release-sha256").write_bytes(previous)
        current.write_text("0" * 64 + "  lay\n")
        self.assertEqual(runtime.identify(), "1.0.165")
        with self.assertRaises(RuntimeError):
            runtime.verify_files("1.0.165")
        (self.bin / "lay").write_text("#!/bin/sh\nexit 1\n")
        self.assertEqual(runtime.identify(), "1.0.165")
        (self.bin / runtime.ENGINE).unlink()
        with self.assertRaises(RuntimeError):
            runtime.identify()

    def installed_assets(self):
        self.binaries()
        lib = self.bin.parent
        models = self.root / "models"
        models.mkdir()
        env = patch.dict(os.environ, LAY_L2_MODEL_DIR=str(models))
        env.start()
        self.addCleanup(env.stop)
        for folder, manifest, names in (
                (models, self.bin / ".release-l2-sha256", ["v13.bin", "v13.dafsa"]),
                (lib, lib / ".release-helpers-sha256",
                 ["verify/lay_session.py", "verify/lay-runtime-control.sh",
                  "verify/compat/lay_xrdp_refresh.py", "verify/lay_update_runtime.py", "update.sh"])):
            with manifest.open("w") as out:
                for name in names:
                    file = folder / name
                    file.parent.mkdir(parents=True, exist_ok=True)
                    file.write_bytes(name.encode())
                    out.write(hashlib.sha256(file.read_bytes()).hexdigest() + "  " + name + "\n")
        (lib / "update.sh").chmod(0o755)
        (self.root / "bin/lay-update").symlink_to(lib / "update.sh")
        runtime.main("files", "1.0.165")
        return models

    def test_maintenance_helper_corruption_requires_repair(self):
        self.installed_assets()
        (self.bin.parent / "verify/lay-runtime-control.sh").unlink()
        with self.assertRaisesRegex(RuntimeError, "lay-runtime-control"):
            runtime.main("files", "1.0.165")

    def test_empty_model_directory_uses_the_installer_default(self):
        models = self.installed_assets()
        default = self.root / "share/lay/nanda_wave/l2"
        default.parent.mkdir(parents=True)
        models.rename(default)
        with patch.dict(os.environ, LAY_L2_MODEL_DIR=""):
            runtime.main("files", "1.0.165")

    def test_model_and_compiled_index_are_both_part_of_installation(self):
        models = self.installed_assets()
        for name in ("v13.bin", "v13.dafsa"):
            (models / name).write_bytes(b"corrupt")
            with self.assertRaisesRegex(RuntimeError, name):
                runtime.main("files", "1.0.165")
            (models / name).write_bytes(name.encode())
