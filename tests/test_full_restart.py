"""Complete recovery executes the existing controller against isolated peers."""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("full_restart_startup_peers", ROOT / "tests/test_kde_ime_startup.py")
peers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(peers)
# Reuse the existing desktop peers; extend only lifecycle operations.
STUB = peers.STUB.replace("if name == 'systemctl' else", "if name in ('systemctl', 'systemd-run') else")
STUB = STUB.replace("if name == 'systemctl': sys.exit(0)", r'''
if name == 'systemd-run': sys.exit(state.get('launch_status', 0))
if name == 'notify-send': sys.exit(0)
if name == 'gnome-extensions':
    if args == ['list', '--enabled'] and state['extension_enabled']:
        print('lay@radislabus-star.github.io')
    if args[0] == 'enable' and state.get('extension_failure'): sys.exit(7)
    sys.exit(0)
if name == 'systemctl':
    operation = args[1]
    if operation == 'show-environment':
        print(state.get('manager_environment', ''))
        sys.exit(0)
    unit = args[-1]
    if operation == 'show' and '--property=ActiveState' in args and unit == 'lay-daemon.service':
        print(state.get('initial_daemon', 'inactive'))
        sys.exit(state.get('lookup_status', 0))
    if operation == 'show' and unit == 'lay-ibus-engine.service':
        print(state.get('engine_unit_pid', 0))
        sys.exit(0)
    if operation == 'show': print('loaded' if state['gnome_unit_loaded'] else 'not-found')
    if unit == 'lay-daemon.service':
        if operation == 'is-active':
            if state.get('daemon_check_error'): sys.exit(1)
            if state.get('started_dead') or 'initial_daemon' in state: sys.exit(3)
        if operation in ('start', 'restart') and 'initial_daemon' in state:
            state.pop('initial_daemon')
            p.write_text(json.dumps(state))
        if operation == 'start' and state.get('daemon_died'):
            state['started_dead'] = True
            p.write_text(json.dumps(state))
    if operation in ('is-active', 'is-enabled'):
        if unit == 'lay-l3-online.service':
            active = state.get('l3_enabled', state['l3_active']) if operation == 'is-enabled' else state['l3_active']
            sys.exit(0 if active else 3)
        if unit == 'lay-kde-tray.service': sys.exit(0 if state.get('tray_active') else 3)
    if operation == 'restart' and unit == state.get('fail_unit'): sys.exit(7)
    if operation == 'restart' and unit == 'lay-kde-tray.service' and state.get('died_at_tray'):
        state['started_dead'] = True
        p.write_text(json.dumps(state))
    if operation == 'restart' and unit == 'org.freedesktop.IBus.session.GNOME.service':
        state['engine'] = ''; state['restarted'] = True; p.write_text(json.dumps(state))
    sys.exit(0)
''')
STUB = STUB.replace("if name == 'ibus':", """if name == 'ibus' and args == ['restart']:
    state['engine'] = ''; state['restarted'] = True; p.write_text(json.dumps(state)); sys.exit(0)
if (name == 'ibus' and args == ['engine'] and state.get('change_on_confirmation')
        and state.get('restarted') and state['engine'].startswith('lay-ime-')):
    state['confirmations'] = state.get('confirmations', 0) + 1
    if state['confirmations'] == 2:
        state['index'] = 1 - state['index']
    p.write_text(json.dumps(state))
if name == 'ibus' and state.get('restarted') and os.environ.get('IBUS_ADDRESS'):
    sys.exit(89)
if name == 'ibus':""")


class FullRestartTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="lay-full-restart-")
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        self.bin = self.home / 'bin'
        self.bin.mkdir()
        for command in ('systemctl', 'systemd-run', 'ibus', 'gdbus', 'gsettings',
                        'pgrep', 'gnome-extensions', 'notify-send'):
            path = self.bin / command
            path.write_text(STUB)
            path.chmod(0o755)
        self.state = self.home / 'state.json'
        self.log = self.home / 'commands.jsonl'
        # The daemon uses HOME/.config, even with a distinct XDG_CONFIG_HOME.
        self.config = self.home / '.config/lay/config.json'
        self.config.parent.mkdir(parents=True)
        self.env = dict(os.environ, HOME=str(self.home), PATH=f'{self.bin}:/usr/bin:/bin',
                        XDG_CONFIG_HOME=str(self.home), XDG_RUNTIME_DIR=str(self.home),
                        DISPLAY=':999', WAYLAND_DISPLAY='', XDG_CURRENT_DESKTOP='GNOME',
                        XDG_SESSION_DESKTOP='', DESKTOP_SESSION='',
                        DBUS_SESSION_BUS_ADDRESS='unix:path=/nonexistent-isolated-bus',
                        STUB_STATE=str(self.state), STUB_LOG=str(self.log))
        self.env.pop('LAY_CONFIG_PATH', None)  # Only an explicit test profile may override the fixture.

    def run_worker(self, *, kde=False, index=1, backend='ime', worker=None, **extra):
        state = dict(kde=kde, index=index, layouts=[['us', 'English', ''], ['ru', 'Russian', '']],
                     engine='lay-ime-ru' if index else 'lay-ime-us', system_map=True,
                     l3_active=True, extension_enabled=True, gnome_unit_loaded=True)
        state.update(extra)
        self.state.write_text(json.dumps(state))
        self.config.write_text(json.dumps(dict(text_backend=backend)))
        self.env['XDG_CURRENT_DESKTOP'] = 'KDE' if kde else 'GNOME'
        result = subprocess.run(['bash', str(worker or ROOT / 'scripts/lay-full-restart.sh')],
                                env=self.env, capture_output=True, text=True, timeout=20)
        return result, json.loads(self.state.read_text()), self.commands()

    def commands(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def run_control(self, *args, kde=False):
        self.log.unlink(missing_ok=True)
        self.state.write_text(json.dumps(dict(kde=kde, index=1, engine='lay-ime-us', system_map=False,
                                              layouts=[['us', 'English', ''], ['ru', 'Russian', '']])))
        env = dict(self.env, XDG_CURRENT_DESKTOP='KDE' if kde else 'GNOME')
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), *args],
                                env=env, cwd=self.home, capture_output=True, text=True, timeout=12)
        return result, json.loads(self.state.read_text()), self.commands() if self.log.exists() else []

    def test_td620_channel_reads_the_same_profile_as_the_daemon(self):
        xdg = Path(self.env['XDG_CONFIG_HOME']) / 'lay/config.json'
        xdg.parent.mkdir()
        for kde in (False, True):
            for expected, unrelated in (('ime', None), ('ime', 'uinput'), ('uinput', 'ime')):
                with self.subTest(kde=kde, backend=expected, xdg=unrelated):
                    self.config.write_text(json.dumps(dict(text_backend=expected, voice_enabled=True)))
                    if unrelated is None:
                        xdg.unlink(missing_ok=True)
                    else:
                        xdg.write_text(json.dumps(dict(text_backend=unrelated)))
                    result, state, _ = self.run_control('channel', kde=kde)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    target = 'lay-ime-ru' if kde else 'lay-ime-us'
                    self.assertEqual(state['engine'], target if expected == 'ime' else 'xkb:us::eng')

    def test_td622_empty_override_cannot_select_another_profile(self):
        self.env['LAY_CONFIG_PATH'] = ''
        self.config.write_text('{"text_backend": "ime"}')
        for action in ('channel', 'start', 'stop', 'restart', 'full-restart'):
            with self.subTest(action=action):
                result, state, calls = self.run_control(action)
                self.assertEqual(result.returncode, 75, result.stderr)
                self.assertIn('LAY_CONFIG_PATH', result.stderr)
                self.assertEqual(state['engine'], 'lay-ime-us')
                self.assertTrue(all(c[:3] == ['systemctl', '--user', 'show-environment'] for c in calls))
        self.log.unlink(missing_ok=True)
        result, _, calls = self.run_worker()
        self.assertEqual(result.returncode, 75, result.stderr)
        self.assertTrue(all(c[:3] == ['systemctl', '--user', 'show-environment'] for c in calls))

    def test_only_the_calling_desktop_engine_is_counted_stopped_and_awaited(self):
        executable = self.home / 'lay-ibus-engine'
        shutil.copy2('/bin/bash', executable)
        with subprocess.Popen([executable], stdin=subprocess.PIPE, env=self.env) as own, \
                subprocess.Popen([executable], stdin=subprocess.PIPE, env=dict(self.env, DISPLAY=':401')) as other, \
                subprocess.Popen([executable], stdin=subprocess.PIPE,
                                 env=dict(self.env, DBUS_SESSION_BUS_ADDRESS='unix:path=/another')) as private:
            try:
                self.state.write_text(json.dumps(dict(kde=False, index=0, engine='lay-ime-us',
                                                      engine_unit_pid=other.pid)))
                finder = self.bin / 'pgrep'
                finder.write_text(f'#!/bin/sh\nif [ "$1" = -c ]; then echo 3; exit 0; fi\n'
                                  f'echo {own.pid}\necho {other.pid}\necho {private.pid}\n')
                self.assertTrue(all(child.poll() is None for child in (own, other, private)))
                controller = str(ROOT / 'scripts/lay-runtime-control.sh')
                status = subprocess.run(['bash', controller, 'status'], env=self.env,
                                        text=True, capture_output=True, timeout=5)
                self.assertEqual(status.returncode, 0, status.stderr)
                self.assertIn('ime_processes=1\n', status.stdout)
                result = subprocess.run(['bash', '-ec', 'source "$1"\nstop_lay_ibus_engine\nwait_lay_ibus_engine_stopped',
                                         'test', controller], env=self.env, text=True, capture_output=True, timeout=6)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(own.wait(timeout=2), -signal.SIGTERM)
                self.assertNotIn(['systemctl', '--user', 'stop', 'lay-ibus-engine.service'], self.commands())
                self.assertIsNone(other.poll())
                self.assertIsNone(private.poll())
            finally:
                for child in (own, other, private):
                    child.terminate()

    def test_td619_full_restart_requires_confirmed_inactivity(self):
        for kde in (False, True):
            for initial, status in (('failed', 0), ('activating', 0), ('', 0),
                                    ('inactive', 1), ('active', 0), ('inactive', 0)):
                with self.subTest(kde=kde, initial=initial, status=status):
                    self.log.unlink(missing_ok=True)
                    result, _, calls = self.run_worker(
                        kde=kde, initial_daemon=initial, lookup_status=status)
                    if initial == 'inactive' and status == 0:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertIn(['systemctl', '--user', 'show', '--property=ActiveState',
                                       '--value', 'lay-daemon.service'], calls)
                        continue
                    self.assertEqual(result.returncode, 75, result.stderr)
                    for call in calls:
                        self.assertNotIn(call[0], ('ibus', 'gsettings', 'gnome-extensions'))
                        if call[0] == 'systemctl':
                            self.assertIn(call[2], ('show-environment', 'is-active', 'show'))

    def test_td622_full_restart_checks_engine_before_mutation(self):
        # Keep the real controller and its sibling lookup. The private stub
        # refuses an occupied endpoint without touching any running process.
        for script in ('lay-full-restart.sh', 'lay-runtime-control.sh'):
            shutil.copyfile(ROOT / 'scripts' / script, self.home / script)
        (self.home / 'lay_session.py').write_text(
            "import sys\nassert sys.argv[1:] == ['list', '86']\n"
            "sys.exit('another profile occupies this desktop')\n")
        for backend in ('ime', ' input-method '):
            for kde in (False, True):
                for response in ("exit 2", "echo 86"):
                    with self.subTest(backend=backend, kde=kde, response=response):
                        self.log.unlink(missing_ok=True)
                        (self.bin / 'pgrep').write_text(
                            '#!/bin/sh\necho \'["pgrep"]\' >>"$STUB_LOG"\n' + response + '\n')
                        result, state, calls = self.run_worker(
                            kde=kde, backend=backend, worker=self.home / 'lay-full-restart.sh')
                        self.assertNotEqual(result.returncode, 0)
                        self.assertIn(['pgrep'], calls)
                        if response == "echo 86":
                            self.assertIn("another profile", result.stderr)
                        self.assertEqual(state['engine'], 'lay-ime-ru')
                        for call in calls:
                            if call[0] == 'systemctl':
                                self.assertIn(call[2], ('show-environment', 'is-active', 'show'))
                            else:
                                self.assertIn(call[0], ('notify-send', 'pgrep'))

    def test_both_desktops_restore_both_languages_after_fresh_global_engine(self):
        for kde in (False, True):
            for index in (0, 1):
                with self.subTest(kde=kde, index=index):
                    self.log.unlink(missing_ok=True)
                    result, state, calls = self.run_worker(kde=kde, index=index)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(state['engine'], 'lay-ime-ru' if index else 'lay-ime-us')
                    restart = (['ibus', 'restart'] if kde else
                               ['systemctl', '--user', 'restart', 'org.freedesktop.IBus.session.GNOME.service'])
                    pos = calls.index(restart)
                    first_engine = next(c for c in calls[pos + 1:] if c[:2] == ['ibus', 'engine'] and len(c) == 3)
                    self.assertEqual(first_engine[2], 'xkb:ru::rus' if index else 'xkb:us::eng')
                    self.assertLess(calls.index(['systemctl', '--user', 'stop', 'lay-daemon.service']), pos)
                    self.assertIn(['systemctl', '--user', 'restart', 'lay-l3-online.service'], calls)
                    self.assertIn(['systemctl', '--user', 'start', 'lay-daemon.service'], calls)
                    self.assertEqual(state['index'], index)
                    if kde:
                        self.assertFalse(any(c[0] == 'gnome-extensions' for c in calls))
                        self.assertFalse(any('org.freedesktop.IBus.session.GNOME.service' in c for c in calls))
                    else:
                        self.assertIn(['gnome-extensions', 'enable', 'lay@radislabus-star.github.io'], calls)

    def test_non_ime_mode_preserves_global_ibus(self):
        result, _, calls = self.run_worker(backend='uinput')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(any(c[0] == 'ibus' for c in calls))
        self.assertFalse(any('lay-ibus-engine.service' in c for c in calls))
        self.assertFalse(any('org.freedesktop.IBus.session.GNOME.service' in c for c in calls))

    def test_old_ibus_socket_address_is_discarded_after_restart(self):
        self.env['IBUS_ADDRESS'] = 'unix:path=/retired-ibus-socket'
        result, state, _ = self.run_worker()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-ru')

    def test_inactive_optional_services_are_not_started(self):
        result, _, calls = self.run_worker(kde=True, l3_active=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(['systemctl', '--user', 'restart', 'lay-l3-online.service'], calls)
        self.assertNotIn(['systemctl', '--user', 'restart', 'lay-kde-tray.service'], calls)

    def test_failed_ibus_restart_reports_failure_and_restores_previously_active_daemon(self):
        result, _, calls = self.run_worker(fail_unit='org.freedesktop.IBus.session.GNOME.service')
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('полный перезапуск завершён', result.stdout)
        self.assertIn(['systemctl', '--user', 'start', 'lay-daemon.service'], calls)
        self.assertIn('полный перезапуск не завершён', result.stderr)

    def test_failed_but_enabled_l3_service_is_recovered(self):
        result, _, calls = self.run_worker(l3_active=False, l3_enabled=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(['systemctl', '--user', 'restart', 'lay-l3-online.service'], calls)

    def test_foreign_socket_peer_is_never_terminated(self):
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
            server.bind(str(self.home / 'lay-l11.sock'))
            server.listen(1)
            result, _, calls = self.run_worker()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('foreign L1.1 socket peer', result.stderr)
        self.assertNotIn(['systemctl', '--user', 'restart', 'org.freedesktop.IBus.session.GNOME.service'], calls)

    def test_launcher_is_detached_and_keeps_gui_bus_distinct_from_manager_bus(self):
        self.state.write_text(json.dumps(dict(launch_status=0)))
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), 'full-restart'],
                                env=self.env, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        command = self.commands()[-1]
        self.assertEqual(command[0], 'systemd-run')
        self.assertIn('--unit=lay-full-restart.service', command)
        self.assertIn('--no-block', command)
        self.assertIn('--setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent-isolated-bus', command)
        self.assertEqual(command[-1], str(ROOT / 'scripts/lay-full-restart.sh'))

    def test_remote_x11_restart_does_not_inherit_the_managers_wayland_session(self):
        manager = 'DISPLAY=:0\nWAYLAND_DISPLAY=wayland-0\nXAUTHORITY=/other/authority'
        self.state.write_text(json.dumps(dict(manager_environment=manager)))
        self.env.update(XDG_CURRENT_DESKTOP='KDE', XDG_SESSION_TYPE='x11', DISPLAY=':10.0')
        self.env.pop('WAYLAND_DISPLAY', None)
        self.env.pop('XAUTHORITY', None)
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), 'full-restart'],
                                env=self.env, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        command = self.commands()[-1]
        self.assertIn('--setenv=DISPLAY=:10.0', command)
        self.assertIn('--setenv=XDG_SESSION_TYPE=x11', command)
        absent = next(arg.split('=', 2)[2].split() for arg in command
                      if arg.startswith('--property=UnsetEnvironment='))
        for key in ('WAYLAND_DISPLAY', 'XAUTHORITY'):
            self.assertFalse(any(arg.startswith(f'--setenv={key}=') for arg in command))
            self.assertIn(key, absent)
        self.assertNotIn('DISPLAY', absent)

    def test_headless_restart_inherits_the_managers_display_pair(self):
        manager = 'DISPLAY=:0\nWAYLAND_DISPLAY=wayland-0\nXAUTHORITY=/local/authority'
        self.state.write_text(json.dumps(dict(manager_environment=manager)))
        self.env['XDG_SESSION_TYPE'] = 'tty'
        for key in ('DISPLAY', 'WAYLAND_DISPLAY', 'XAUTHORITY'):
            self.env.pop(key, None)
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), 'full-restart'],
                                env=self.env, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn('--setenv=XDG_SESSION_TYPE=tty', self.commands()[-1])
        for assignment in manager.splitlines():
            self.assertIn(f'--setenv={assignment}', self.commands()[-1])

    def launch_restart(self):
        self.state.write_text("{}")
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), 'full-restart'],
                                env=self.env, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        command = self.commands()[-1]
        self.assertEqual(command[0], 'systemd-run')
        return command

    def test_detached_restart_keeps_the_callers_session_profile(self):
        profile = self.home / "Plasma X11.json"
        self.env['LAY_CONFIG_PATH'] = str(profile)
        self.assertIn(f'--setenv=LAY_CONFIG_PATH={profile}', self.launch_restart())
        profile.write_text('{"text_backend":"ime"}')
        self.config.write_text('{"text_backend":"uinput"}')
        self.env['LAY_CONFIG_PATH'] = profile.name
        result, state, _ = self.run_control('channel', kde=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-ru')
        result, _, calls = self.run_control('full-restart')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f'--setenv=LAY_CONFIG_PATH={profile.resolve()}', calls[-1])
        self.env.pop('LAY_CONFIG_PATH')
        self.assertTrue(any('LAY_CONFIG_PATH' in a.split('=', 2)[-1].split()
                            for a in self.launch_restart() if a.startswith('--property=UnsetEnvironment=')))

    def test_detached_worker_never_borrows_another_sessions_ibus_socket(self):
        self.env.update(DISPLAY=':10.0', XDG_CURRENT_DESKTOP='KDE')
        for key in ('XDG_SESSION_TYPE', 'IBUS_ADDRESS', 'WAYLAND_DISPLAY'):
            self.env.pop(key, None)
        absent = next(a.split('=', 2)[-1].split() for a in self.launch_restart()
                      if a.startswith('--property=UnsetEnvironment='))
        for key in ('IBUS_ADDRESS', 'XDG_SESSION_TYPE', 'WAYLAND_DISPLAY'):
            self.assertIn(key, absent)
        self.env['IBUS_ADDRESS'] = 'unix:path=/private/ibus'
        command = self.launch_restart()
        self.assertIn('--setenv=IBUS_ADDRESS=unix:path=/private/ibus', command)
        self.assertFalse(any('IBUS_ADDRESS' in a for a in command
                             if a.startswith('--property=UnsetEnvironment=')))

    def test_manager_error_is_not_an_inactive_daemon(self):
        result, _, calls = self.run_worker(kde=True, daemon_check_error=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any(c[:3] == ['systemctl', '--user', 'stop'] for c in calls))
        self.assertFalse(any(c[0] in ('ibus', 'gsettings') for c in calls))

    def test_full_restart_verifies_actual_daemon_before_notifying(self):
        result, _, _ = self.run_worker(kde=True, daemon_died=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('полный перезапуск завершён', result.stdout)

    def test_kde_layout_change_during_final_ibus_readback_fails_confirmation(self):
        result, state, _ = self.run_worker(kde=True, change_on_confirmation=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('полный перезапуск завершён', result.stdout)
        self.assertEqual(state['index'], 0)

    def test_daemon_exit_during_tray_restart_cannot_report_success(self):
        result, _, calls = self.run_worker(kde=True, tray_active=True, died_at_tray=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('полный перезапуск завершён', result.stdout)
        self.assertEqual(calls.count(['systemctl', '--user', 'start', 'lay-daemon.service']), 1)
        self.assertEqual(calls.count(['ibus', 'engine', 'lay-ime-ru']), 1)

    def test_late_tray_failure_does_not_repeat_keyboard_activation(self):
        result, _, calls = self.run_worker(kde=True, tray_active=True, fail_unit='lay-kde-tray.service')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(calls.count(['systemctl', '--user', 'start', 'lay-daemon.service']), 1)
        self.assertEqual(calls.count(['ibus', 'engine', 'lay-ime-ru']), 1)

    def test_launcher_failure_is_propagated(self):
        self.state.write_text(json.dumps(dict(launch_status=7)))
        result = subprocess.run(['bash', str(ROOT / 'scripts/lay-runtime-control.sh'), 'full-restart'],
                                env=self.env, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 7, result.stderr)


if __name__ == '__main__':
    unittest.main()
