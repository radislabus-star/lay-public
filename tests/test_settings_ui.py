#!/usr/bin/env python3
"""Exercise the real shared GTK settings with an isolated config and commands."""
from contextlib import ExitStack, contextmanager, suppress
from io import BytesIO
import json
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
REOPEN_TIMEOUT = ('timeout', '--foreground', '-k', '1s', '4')


def _wait_for_runtime_unmount(runtime_dir):
    root = (os.fsencode(runtime_dir)
            .replace(b'\\', b'\\134').replace(b' ', b'\\040')
            .replace(b'\t', b'\\011').replace(b'\n', b'\\012'))
    prefix = root + b'/'
    deadline = time.monotonic() + 2
    with open('/proc/self/mountinfo', 'rb') as mountinfo:
        changes = select.poll()
        changes.register(mountinfo, select.POLLPRI)
        while True:
            mountinfo.seek(0)
            paths = (row.split(b' ', 5)[4] for row in mountinfo)
            mounted = next((path for path in paths if path == root or path.startswith(prefix)), None)
            if mounted is None:
                return
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise RuntimeError(f'Mount still active in {runtime_dir}: {os.fsdecode(mounted)}')
            changes.poll(remaining * 1000)


@contextmanager
def _private_runtime_dir():
    # Keep the mount outside the home fixture so a teardown failure cannot
    # make TemporaryDirectory recurse into the portal filesystem.
    runtime_dir = Path(tempfile.mkdtemp(prefix='lay-settings-runtime-')).resolve()
    body_error = None
    try:
        yield runtime_dir
    except BaseException as error:
        body_error = error
        raise
    finally:
        try:
            _wait_for_runtime_unmount(runtime_dir)
            shutil.rmtree(runtime_dir)
        except (OSError, RuntimeError) as cleanup_error:
            if body_error is not None:
                raise body_error from cleanup_error
            raise


def _captured_text(file):
    # Activated helpers can still write. Read without moving their offset.
    fd = file.fileno()
    limit = 64 * 1024
    size = os.fstat(fd).st_size
    captured = os.pread(fd, min(size, limit), 0)
    if size > limit:
        captured += b'\n[settings output truncated]\n'
    return captured.decode('utf-8', errors='replace')


def _run_settings(command, *, env, timeout, private_bus=False):
    env = dict(env, LP_NUM_THREADS='2')
    with ExitStack() as stack:
        if private_bus:
            env.update(XDG_RUNTIME_DIR=str(stack.enter_context(_private_runtime_dir())),
                       GIO_USE_VFS='local')
            command = ['dbus-run-session', '--', *command]
        # Activated helpers can hold open stdout and stderr after GJS has
        # exited. Regular files let us finish without waiting for pipe EOF.
        out = stack.enter_context(tempfile.TemporaryFile())
        err = stack.enter_context(tempfile.TemporaryFile())
        process = stack.enter_context(subprocess.Popen(
            command, env=env, stdout=out, stderr=err, start_new_session=True))
        try:
            process.wait(timeout=timeout)
        except subprocess.TimeoutExpired as error:
            with suppress(ProcessLookupError):
                os.killpg(process.pid, signal.SIGKILL)
            process.wait()
            error.output = _captured_text(out)
            error.stderr = _captured_text(err)
            raise
        return subprocess.CompletedProcess(command, process.returncode,
                                           _captured_text(out), _captured_text(err))


class SettingsFixtureTests(unittest.TestCase):
    def test_process_exits_before_inherited_outputs_close(self):
        with tempfile.TemporaryDirectory() as directory:
            pidfile = Path(directory) / 'child.pid'
            try:
                result = _run_settings(
                    ['sh', '-c', 'sleep 30 & echo "$!" >"$1"; echo verified', 'fixture', pidfile],
                    env=os.environ, timeout=2)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout, 'verified\n')
            finally:
                if pidfile.exists():
                    with suppress(ProcessLookupError):
                        os.kill(int(pidfile.read_text()), signal.SIGTERM)

    @unittest.skipUnless(shutil.which('dbus-run-session') and shutil.which('timeout'),
                         'requires a private session bus and timeout')
    def test_printing_verified_does_not_hide_stuck_process(self):
        with tempfile.TemporaryDirectory() as directory:
            witness = Path(directory) / 'running'
            release = Path(directory) / 'release'
            os.mkfifo(witness)
            os.mkfifo(release)
            child = r'''
trap '' TERM
exec 3>"$1" 4<"$2"
echo verified
echo blocked >&2
read -r line <&4
'''
            # Closing the release pipe also frees the child if a regression
            # lets it escape the outer process group.
            with ExitStack() as stack:
                running = os.open(witness, os.O_RDONLY | os.O_NONBLOCK)
                stack.callback(os.close, running)
                stack.enter_context(open(release, 'rb+', buffering=0))
                with self.assertRaises(subprocess.TimeoutExpired) as raised:
                    _run_settings([*REOPEN_TIMEOUT, 'sh', '-c', child, 'fixture', witness, release],
                                  env=os.environ, timeout=2, private_bus=True)
                self.assertEqual(raised.exception.stdout, 'verified\n')
                self.assertEqual(raised.exception.stderr, 'blocked\n')
                events = select.poll()
                events.register(running, select.POLLHUP)
                self.assertEqual(events.poll(1000), [(running, select.POLLHUP)],
                                 'The nested settings process outlived the outer timeout')

    def test_keeps_exit_status_and_limits_mesa_workers_in_child(self):
        env = dict(os.environ, LP_NUM_THREADS='8')
        result = _run_settings(
            ['sh', '-c', 'echo "$LP_NUM_THREADS"; echo failed >&2; exit 7'],
            env=env, timeout=2)
        self.assertEqual(result.returncode, 7)
        self.assertEqual(result.stdout, '2\n')
        self.assertEqual(result.stderr, 'failed\n')
        self.assertEqual(env['LP_NUM_THREADS'], '8')

    def test_private_runtime_cleanup_respects_mount_boundaries(self):
        runtime = Path('/lay test\rruntime\vdir')
        for suffix in ('', '/doc', '/gvfs/nested', '-other'):
            with self.subTest(suffix=suffix):
                row = f'27 23 0:21 / /lay\\040test\rruntime\vdir{suffix} rw - fuse.portal portal rw\n'
                with (
                    mock.patch.object(tempfile, 'mkdtemp', return_value=str(runtime)),
                    mock.patch(f'{__name__}.open', return_value=BytesIO(row.encode()), create=True),
                    mock.patch.object(select, 'poll'),
                    mock.patch.object(time, 'monotonic', side_effect=(0, 3)),
                    mock.patch.object(shutil, 'rmtree') as remove,
                ):
                    if suffix == '-other':
                        with _private_runtime_dir():
                            pass
                        remove.assert_called_once_with(runtime)
                    else:
                        timeout = subprocess.TimeoutExpired(['gjs'], 5, 'verified\n', 'blocked\n')
                        with self.assertRaises(subprocess.TimeoutExpired) as raised:
                            with _private_runtime_dir():
                                raise timeout
                        self.assertIs(raised.exception, timeout)
                        self.assertIsInstance(timeout.__cause__, RuntimeError)
                        remove.assert_not_called()


@unittest.skipUnless(shutil.which('gjs'), 'requires GJS')
class TrayProfileTests(unittest.TestCase):
    def test_voice_settings_action_opens_only_the_settings_window(self):
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        source = (extension / 'lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        support = (extension / 'tray_support.js').read_text()
        start = support.index('function openDictationSettings(')
        launcher = support[start:support.index('\n}', start) + 2]
        probe = '''
const PanelMenu = {Button: class {}};
const GLib = {get_home_dir: () => '/tmp/test home'};
const layIcon = name => name;
const PopupMenu = {
    PopupSeparatorMenuItem: class {},
    PopupImageMenuItem: class {
        constructor(label, icon) { Object.assign(this, {label, icon}); }
        connect(signal, callback) {
            if (signal !== 'activate') throw Error('wrong signal');
            this.activate = callback;
        }
    },
};
const launches = [];
let mode = 'ok', errors = 0;
const Gio = {
    SubprocessFlags: {NONE: 0},
    Subprocess: {new(args) {
        launches.push(args);
        if (mode === 'absent') throw Error('absent');
        return {
            wait_check_async(_cancel, done) { done(this, null); },
            wait_check_finish() { if (mode === 'exit') throw Error('failed'); },
        };
    }},
};
''' + launcher + '\n' + indicator + '''
const instance = new LayIndicator();
const items = [];
instance.menu = {
    addMenuItem: item => items.push(item),
    addAction: (label, activate) => items.push({label, activate}),
};
for (const name of ['_styleMenu', '_headerItem', '_enabledSwitchItem', '_layoutSwitchItem',
    '_inputModeMenu', '_quickSwitchItem', '_preferencesItem', '_updateItem', '_autoUpdateItem',
    '_diagnosticsMenu', '_recentActionsMenu', '_refreshSelections', '_refreshStatus'])
    instance[name] = () => ({});
instance._notify = () => errors++;
instance._buildMenu();
if (items.some(item => item.label === 'Диктовка…')) throw Error('standalone editor in menu');
const settings = items.find(item => item.label === 'Настройки голосового ввода…');
if (settings?.icon !== 'microphone') throw Error('missing voice settings action');
if (launches.length || errors) throw Error('premature launch');
settings.activate();
if (launches.length !== 1 || errors) throw Error('settings launch');
const script = '/tmp/test home/.local/share/gnome-shell/extensions/lay@radislabus-star.github.io/dictation.js';
if (JSON.stringify(launches[0]) !== JSON.stringify(['gjs', '-m', script, '--settings']))
    throw Error('action did not request settings mode');
mode = 'exit';
settings.activate();
mode = 'absent';
settings.activate();
if (launches.length !== 3 || errors !== 2) throw Error('failed settings launch went unnoticed');
'''
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory) / 'launch.js'
            fixture.write_text(probe)
            result = subprocess.run(['gjs', '-m', fixture], cwd=directory, text=True,
                                    capture_output=True, timeout=5)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_td616_clear_recent_actions_confirms_an_empty_file_or_reports_failure(self):
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        support = (extension / 'tray_support.js').as_uri()
        menu = (extension / 'recent_actions_menu.js').read_text()
        menu_callback = menu[menu.index('function clearRecentActionsItem'):]
        probe = r'''
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {clearRecentActions, loadRecentActions, RECENT_ACTIONS_PATH} from SUPPORT;
const home = Gio.File.new_for_path(GLib.get_home_dir());
const journal = Gio.File.new_for_path(RECENT_ACTIONS_PATH);
const lay = home.resolve_relative_path('.local/lib/lay/bin/lay');
const before = '{"n":1}\n';
const flags = Gio.FileCreateFlags.PRIVATE;
function check(condition, message) { if (!condition) throw Error(message); }
function write(file, text) {
    check(file.replace_contents(new TextEncoder().encode(text), null, false, flags, null)[0],
        'fixture write failed');
}
function read() { return new TextDecoder().decode(journal.load_contents(null)[1]); }
const notices = [];
let refreshes = 0;
const pendingClears = new WeakSet();
const indicator = {_notify(...args) { notices.push(args); }};
function layIcon(name) { return name; }
const PopupMenu = {PopupImageMenuItem: class {
    connect(signal, callback) {
        check(signal === 'activate', 'unexpected menu action');
        this.activate = callback;
    }
}};
function refreshRecentActions() {
    check(read() === '' && loadRecentActions(5).length === 0, 'refresh preceded clear');
    refreshes++;
}
const delay = () => new Promise(resolve => {
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 10, () => {
        resolve();
        return GLib.SOURCE_REMOVE;
    });
});
''' + menu_callback + r'''
journal.get_parent().make_directory_with_parents(null);
write(journal, before);
write(home.get_child('mode'), 'success');
const cleared = clearRecentActionsItem(indicator).activate();
const started = home.get_child('started');
for (let checks = 0; !started.query_exists(null) && checks < 200; checks++)
    await delay();
check(started.query_exists(null), 'real subprocess did not start or blocked the GJS loop');
check(notices.length === 0 && refreshes === 0 && read() === before,
    'clear was acknowledged while child was still waiting');
await clearRecentActionsItem(indicator).activate();
write(home.get_child('release'), 'yes');
await cleared;
check(refreshes === 1 && notices.length === 1 && notices[0][0] === 'Журнал очищен',
    'successful clear did not refresh and acknowledge exactly once');
check(await clearRecentActions() && read() === '', 'second clear did not leave zero bytes');
for (const mode of ['busy', 'old-cli', 'absent']) {
    write(journal, before);
    write(home.get_child('mode'), mode);
    if (mode === 'absent')
        lay.delete(null);
    await clearRecentActionsItem(indicator).activate();
    check(refreshes === 1 && notices.at(-1)[0] === 'Не удалось очистить' &&
        notices.at(-1)[2] === true && read() === before && loadRecentActions(5)[0]?.n === 1,
        'failure acknowledged as success or history changed: ' + mode);
}
check(notices.length === 4, 'unexpected duplicate notification');
'''
        with tempfile.TemporaryDirectory(prefix='lay-td616-menu-') as directory:
            home = Path(directory)
            executable = home / '.local/lib/lay/bin/lay'
            executable.parent.mkdir(parents=True)
            executable.write_text(r'''#!/bin/sh
[ "$#" -eq 1 ] && [ "$1" = "--clear-recent-actions" ] || exit 3
case "$(cat "$HOME/mode")" in
    busy) exit 1 ;;
    old-cli)
        if [ -n "$LAY_TD616_OLD_LAY" ]; then exec "$LAY_TD616_OLD_LAY" "$@"; fi
        exit 2 ;;
    success)
        touch "$HOME/started"
        attempts=0
        while [ ! -e "$HOME/release" ] && [ "$attempts" -lt 150 ]; do
            sleep .02
            attempts=$((attempts + 1))
        done
        [ -e "$HOME/release" ] || exit 4
        if [ -n "$LAY_TD616_FIXTURE_LAY" ]; then exec "$LAY_TD616_FIXTURE_LAY" "$@"; fi
        : >"$HOME/.local/share/lay/recent_actions.jsonl" ;;
    *) exit 5 ;;
esac
''')
            executable.chmod(0o700)
            fixture = home / 'clear.mjs'
            fixture.write_text(probe.replace('SUPPORT', json.dumps(support)))
            result = _run_settings(['gjs', '-m', fixture], env=dict(os.environ, HOME=str(home)), timeout=5)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_td619_status_preserves_last_confirmed_transition(self):
        source = (ROOT / 'extension/lay@radislabus-star.github.io/lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        probe = '''
import GLib from 'gi://GLib';
const PanelMenu = {Button: class {}};
const pending = [];
const commands = [];
function startDaemon() { commands.push('start'); }
function stopDaemon() { commands.push('stop'); }
function persistentSwitchItem(_label, state) {
    return {
        state, connect(signal, callback) {
            if (signal !== 'toggled') throw new Error('bad signal');
            this.changed = callback;
        },
        setToggleState(next) {
            this.state = next;
            this.changed(this, next);
        },
    };
}
let syncs = 0, reject = false;
function syncIbusEngineForCurrentLayout() { syncs++; }
const Gio = {
    SubprocessFlags: {NONE: 0},
    Subprocess: {new(args) {
        if (reject) throw new Error('launcher unavailable');
        const queue = (_cancel, done) => pending.push({args, done});
        return {wait_async: queue, wait_check_async: queue};
    }},
};
''' + indicator + '''
const tray = new LayIndicator();
tray._cfg = {text_backend: 'ime'};
tray._diagnosticsStatusItem = {_layLabel: {}};
tray._statusLabel = {};
tray._statusDot = {};
const toggles = [];
tray._enabledSwitch = {setToggleState(state) { toggles.push(state); }};
const failures = [];
function reply(status, index = 0) {
    const {args, done} = pending.splice(index, 1)[0];
    if (args.length !== 2 || args[1] !== 'daemon-is-active' ||
        args[0] !== GLib.get_home_dir() + '/.local/bin/lay-runtime-control')
        failures.push('wrong session controller');
    done({
        wait_check_finish() { if (status !== 0) throw new Error('failure'); return true; },
        wait_finish() { if (status === 'err') throw new Error('wait'); return true; },
        get_if_exited() { return status !== 'signal'; },
        get_exit_status() { return status; },
    }, {});
}
function check(active, state, count, label) {
    if (tray._daemonActive !== active || tray._statusDot.style_class !== state ||
        toggles.length !== count || toggles[count - 1] !== active ||
        (state === 'lay-waiting' && (!tray._statusLabel.text.includes('неизвестно') ||
         !tray._diagnosticsStatusItem._layLabel.text.includes('неизвестно'))))
        failures.push(label);
}
tray._refreshStatus(); reply(0);
check(true, 'lay-running', 1, 'enabled');
for (const status of [75, 4, 1, 'err', 'signal']) {
    tray._refreshStatus(); reply(status);
    check(true, 'lay-waiting', 1, 'unconfirmed ' + status);
}
reject = true; tray._refreshStatus(); reject = false;
check(true, 'lay-waiting', 1, 'launcher');
tray._refreshStatus(); tray._refreshStatus(); reply(0, 1); reply(3);
check(true, 'lay-running', 2, 'late inactive');
tray._refreshStatus(); reply(3); check(false, 'lay-stopped', 3, 'inactive');
tray._refreshStatus(); reply(75); check(false, 'lay-waiting', 3, 'unknown after stop');
tray._refreshStatus(); reply(0); check(true, 'lay-running', 4, 'restarted');
tray._refreshStatus(); tray._destroyed = true; reply(3);
check(true, 'lay-running', 4, 'destroyed');
if (syncs || pending.length || failures.length)
    throw new Error('TD-619 ' + JSON.stringify({syncs, toggles, failures}));
const another = new LayIndicator();
let scheduled = 0;
another._cfg = {text_backend: 'ime'};
another._scheduleStatusRefreshes = () => scheduled++;
const power = another._enabledSwitchItem();
another._applyDaemonStatus(true);
function expectConfirmed(active, calls) {
    if (another._daemonActive !== active || power.state !== active || syncs ||
        commands.join(',') !== calls || scheduled !== commands.length)
        throw new Error('TD-619 toggle ' + JSON.stringify({syncs, commands, scheduled,
            active: another._daemonActive, shown: power.state}));
}
another._refreshStatus();
power.setToggleState(false);
reply(3); // A query from before the click cannot confirm that click.
another._applyDaemonStatus(null);
expectConfirmed(true, 'stop');
another._applyDaemonStatus(true);
expectConfirmed(true, 'stop');
power.setToggleState(false);
another._applyDaemonStatus(false);
expectConfirmed(false, 'stop,stop');
power.setToggleState(true);
another._applyDaemonStatus(null);
expectConfirmed(false, 'stop,stop,start');
another._applyDaemonStatus(false);
expectConfirmed(false, 'stop,stop,start');
power.setToggleState(true);
if (syncs || another._daemonActive !== false)
    throw new Error('TD-619 premature activation');
another._applyDaemonStatus(true);
another._applyDaemonStatus(true);
expectConfirmed(true, 'stop,stop,start,start');
'''
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory) / 'probe.mjs'
            fixture.write_text(probe)
            result = subprocess.run(
                ['gjs', '-m', fixture], cwd=directory, encoding='utf-8', capture_output=True, timeout=5,
                env={'HOME': directory, 'PATH': '/usr/bin:/bin', 'LC_ALL': 'C.UTF-8'})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_td619_status_cannot_interrupt_starting_channel(self):
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        source = (extension / 'lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        source = (extension / 'tray_support.js').read_text()
        controller = source[source.index('function runtimeControl('):source.index('export function openUri(')]
        sync = ''
        if 'syncIbusEngineForCurrentLayout(' in indicator:
            source = (extension / 'dbus_service.js').read_text()
            start = source.index('function imeEngineForLayoutKind(')
            sync = source[start:source.index('export function activateLayoutId(', start)]
        probe = '''
const PanelMenu = {Button: class {}};
const timers = new Map(), pendingStatus = [], actions = [], engineWrites = [];
const controllerPath = '/private-td619/.local/bin/lay-runtime-control';
const safeXkb = 'xkb:ru::rus', preferred = 'lay-ime-ru';
let timerId = 0, engine = preferred;
const GLib = {
    PRIORITY_DEFAULT: 0,
    SOURCE_REMOVE: false,
    get_home_dir() { return '/private-td619'; },
    timeout_add(_priority, delay, run) {
        timers.set(++timerId, {delay, run});
        return timerId;
    },
    Source: {remove(id) { timers.delete(id); }},
};
function fire(delay) {
    for (const [id, timer] of timers) {
        if (timer.delay !== delay)
            continue;
        timers.delete(id);
        timer.run();
        return true;
    }
    return false;
}
function currentLayoutKind() { return 'ru'; }
function selectEngine(owner, next) {
    engineWrites.push([owner, next]);
    engine = next;
}
const Gio = {
    SubprocessFlags: {NONE: 0, STDERR_PIPE: 4},
    Subprocess: {new(args) {
        const [program, action, argument] = args;
        if (program === 'ibus' && action === 'engine') {
            selectEngine('indicator', argument);
            return {
                wait_check_async(_cancel, done) { done(this, {}); },
                wait_check_finish() { return true; },
            };
        }
        if (program !== controllerPath || args.length !== 2)
            throw new Error('Unrecognized command ' + JSON.stringify(args));
        actions.push(action);
        if (action === 'start')
            return {};
        if (action !== 'daemon-is-active')
            throw new Error('Unrecognized action ' + action);
        return {wait_async(_cancel, done) { pendingStatus.push(done); }};
    }},
};
function persistentSwitchItem(_label, state) {
    return {
        state, connect(_signal, callback) { this.changed = callback; },
        setToggleState(next) { this.state = next; this.changed(this, next); },
    };
}
function reply(status) {
    const done = pendingStatus.shift();
    done({wait_finish() { return true; }, get_if_exited() { return true; },
        get_exit_status() { return status; }}, {});
    fire(0); // Any deferred IBus command runs before the controller resumes.
}
''' + controller + sync + indicator + '''
function indicatorForIme() {
    const tray = new LayIndicator();
    tray._cfg = {text_backend: 'ime'};
    tray._statusDot = {};
    tray._enabledSwitchItem();
    return tray;
}
function expectActive(tray, wantedEngine, writes, label) {
    if (tray._daemonActive !== true || tray._enabledSwitch.state !== true ||
        tray._statusDot.style_class !== 'lay-running' || engine !== wantedEngine ||
        engineWrites.length !== writes)
        throw new Error('TD-619 ' + label + ' ' + JSON.stringify({engine, engineWrites}));
}

const starting = indicatorForIme();
starting._refreshStatus();
reply(3);
starting._enabledSwitch.setToggleState(true);
selectEngine('controller safe_xkb', safeXkb);
if (!fire(700)) throw new Error('Missing first daemon status timer');
reply(0); // The unit is active, with start_ime paused before stop_lay_ibus_engine.
expectActive(starting, safeXkb, 1, 'channel still in flight');

selectEngine('controller preferred', preferred);
if (!fire(1500)) throw new Error('Missing second daemon status timer');
reply(0);
expectActive(starting, preferred, 2, 'channel completed');

selectEngine('controller failed channel', safeXkb);
const reopened = indicatorForIme();
reopened._refreshStatus();
reply(0); // An already active unit does not grant a retry to a new indicator.
expectActive(reopened, safeXkb, 3, 'channel failed');
if (pendingStatus.length ||
    actions.join() !== 'daemon-is-active,start,daemon-is-active,daemon-is-active,daemon-is-active')
    throw new Error('Unexpected controller calls ' + JSON.stringify(actions));
'''
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory) / 'channel-race.mjs'
            fixture.write_text(probe)
            result = subprocess.run(
                ['gjs', '-m', fixture], cwd=directory, encoding='utf-8', capture_output=True, timeout=5,
                env={'HOME': directory, 'PATH': '/usr/bin:/bin', 'LC_ALL': 'C.UTF-8'})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_td620_gnome_mode_menu_matches_backend_aliases(self):
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        source = (extension / 'lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        probe = '''
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {loadConfig, normalizeConfig} from SUPPORT;
const PanelMenu = {Button: class {}};
const PopupMenu = {Ornament: {CHECK: 'check', NONE: 'none'}};
'''.replace('SUPPORT', json.dumps((extension / 'tray_support.js').as_uri())) + indicator + '''
const cases = [
    ['uinput', 'uinput'], [' UINPUT ', 'uinput'], ['ime', 'ime'], ['auto', 'ime'],
    ['IBUS', 'ime'], [' input-method ', 'ime'], [' ImE ', 'ime'], [' AUTO ', 'ime'],
    ['\\u0085IBUS\\u0085', 'ime'], ['\\u00a0input-method\\u00a0', 'ime'],
    ['', 'uinput'], ['unrecognised', 'uinput'], ['ime extra', 'uinput'],
    ['\\u001cime', 'uinput'], ['ime\\u001d', 'uinput'],
    ['\\u001eauto', 'uinput'], ['IBUS\\u001f', 'uinput'],
    ['\\ufeffime', 'uinput'], ['ime\\u200b', 'uinput'],
    [null, 'uinput'], [17, 'uinput'], [false, 'uinput'], [{mode: 'ime'}, 'uinput'],
];
const file = Gio.File.new_for_path(GLib.getenv('LAY_CONFIG_PATH'));
const differences = [];
for (const [input, expected] of cases) {
    const original = JSON.stringify({text_backend: input, auto_replace: true, nanda_precognition: false});
    file.replace_contents(new TextEncoder().encode(original), null, false,
        Gio.FileCreateFlags.NONE, null);
    const tray = new LayIndicator();
    tray._cfg = loadConfig();
    const loaded = tray._cfg.text_backend;
    tray._inputModeItem = {label: {}};
    const ornaments = {};
    tray._inputModeRows = new Map(['ime', 'uinput'].map(id =>
        [id, {setOrnament: value => { ornaments[id] = value; }}]));
    tray._refreshSelections();
    const label = expected === 'ime' ? 'IME-подсказки' : 'Быстрый ввод';
    const unchanged = new TextDecoder().decode(file.load_contents(null)[1]) === original;
    if (loaded !== expected || tray._cfg.text_backend !== expected ||
        tray._inputModeItem.label.text !== 'Режим ввода: ' + label ||
        ornaments.ime !== (expected === 'ime' ? 'check' : 'none') ||
        ornaments.uinput !== (expected === 'uinput' ? 'check' : 'none') ||
        tray._cfg.auto_replace !== true || tray._cfg.nanda_precognition !== false || !unchanged)
        differences.push({input, expected, loaded, label: tray._inputModeItem.label.text,
            ornaments, unchanged});
}
if (loadConfig().text_backend !== 'uinput' || normalizeConfig({}).text_backend !== 'uinput')
    differences.push({error: 'invalid or omitted backend default'});
if (differences.length > 0)
    throw new Error('TD-620 menu mismatch ' + JSON.stringify(differences));
print('TD-620 menu cases: ' + cases.length);
'''
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory) / 'probe.mjs'
            fixture.write_text(probe)
            result = subprocess.run(
                ['gjs', '-m', fixture], cwd=directory, encoding='utf-8', capture_output=True, timeout=5,
                env={'HOME': directory, 'XDG_RUNTIME_DIR': directory, 'PATH': '/usr/bin:/bin',
                     'LC_ALL': 'C.UTF-8', 'GIO_USE_VFS': 'local',
                     'LAY_CONFIG_PATH': str(Path(directory) / 'config.json')})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('TD-620 menu cases: 23', result.stdout)


@unittest.skipUnless(shutil.which('gjs') and os.environ.get('DISPLAY'),
                     'requires GJS, libadwaita and an X display')
class SettingsUiTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which('xdotool') and shutil.which('dbus-run-session'),
                         'requires private D-Bus and X11 window probes')
    def test_plasma_settings_are_unique_per_session_and_profile(self):
        # A settings process can stay registered on the shared user bus.
        # Measure actual mapped windows rather than just the child exit code.
        module = ROOT / 'extension/lay@radislabus-star.github.io/settings.js'
        with tempfile.TemporaryDirectory() as directory:
            env = dict(os.environ, HOME=directory, XDG_CURRENT_DESKTOP='KDE',
                       XDG_SESSION_TYPE='x11', GSK_RENDERER='cairo', GTK_A11Y='none')
            env.pop('GDK_BACKEND', None)
            env.pop('WAYLAND_DISPLAY', None)
            case = r"""
set -eu
trap 'for pid in ${pids:-}; do kill "$pid" 2>/dev/null || true; done; wait' EXIT
open_settings() {
    XDG_SESSION_ID=$1 LAY_CONFIG_PATH="$HOME/$2.json" gjs -m "$module" &
    child=$!
    pids="${pids:-} $child"
    for retry in {1..80}; do
        if xdotool search --onlyvisible --all --pid "$child" --name '^Настройки Lay$' >/dev/null; then
            return 0
        fi
        kill -0 "$child" || return 1
        sleep 0.05
    done
    return 1
}
module=$1
shift
XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_DESKTOP=gnome DESKTOP_SESSION=gnome open_settings old default
open_settings old default
open_settings c1 default
open_settings c1 second
XDG_SESSION_ID=c1 LAY_CONFIG_PATH="$HOME/second.json" "$@" gjs -m "$module"
xdotool search --onlyvisible --all --pid "$child" --name '^Настройки Lay$'
"""
            result = _run_settings(['bash', '-c', case, 'case', module, *REOPEN_TIMEOUT],
                                   env=env, timeout=22, private_bus=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertRegex(result.stdout, r'\A[1-9][0-9]*\n\Z')

    def check_widget(self, body, *, before='{}', linked=False, hung=False, transient=False,
                     desktop=None, session_type=None, hint_bus=False):
        if hint_bus and not shutil.which('dbus-run-session'):
            self.skipTest('requires a private session bus')
        with tempfile.TemporaryDirectory(prefix='lay-preferences-') as directory:
            home = Path(directory)
            selected = home / 'profile' / 'config.json'
            if before is not None:
                selected.parent.mkdir()
                if linked:
                    original = home / 'original.json'
                    original.write_text(before)
                    selected.symlink_to(original)
                else:
                    selected.write_text(before)
            fake = home / '.local/bin'
            fake.mkdir(parents=True)
            if hung:
                (home / 'hung-engine').touch()
            commands = {
                'systemctl': 'exit 1',
                'ibus': r'''
pause_engine=no
if [ -e "$HOME/hung-engine" ]; then pause_engine=yes; fi
printf '%s\n' "$*" >>"$HOME/engine-probes"
if [ "$*" != engine ]; then exit 2; fi
if [ "$pause_engine" = yes ]; then exec sleep 12; fi
if [ -f "$HOME/engine-response" ]; then cat "$HOME/engine-response"; else echo lay-ime-ru; fi
if [ -f "$HOME/engine-exit" ]; then exit "$(cat "$HOME/engine-exit")"; fi
''',
                'lay-runtime-control': r'''
if [ "$*" = daemon-is-active ]; then
    printf '%s\n' "$*" >>"$HOME/daemon-probes"
    if [ -f "$HOME/daemon-exit" ]; then exit "$(cat "$HOME/daemon-exit")"; fi
    exit 0
fi
echo "$*" >>"$HOME/actions"
''',
            }
            kind = 'xrdp' if transient else 'standard'
            commands['lay-runtime-control'] = (
                f'if [ "$1" = session-kind ]; then echo {kind}; exit 0; fi\n'
                + commands['lay-runtime-control'])
            for name, program in commands.items():
                path = fake / name
                path.write_text('#!/bin/sh\n' + program + '\n')
                path.chmod(0o755)
            script = home / 'check.mjs'
            module = (ROOT / 'extension/lay@radislabus-star.github.io/settings_view.js').as_uri()
            script.write_text(r'''
import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';
import {LaySettingsView} from MODULE;
const traySupportUri = MODULE.replace('settings_view.js', 'tray_support.js');
Adw.init();
const view = new LaySettingsView();
const file = Gio.File.new_for_path(GLib.getenv('LAY_CONFIG_PATH'));
const home = Gio.File.new_for_path(GLib.get_home_dir());
function readText(source) { return new TextDecoder().decode(source.load_contents(null)[1]); }
function read() { return JSON.parse(readText(file)); }
function fixture(name, text) {
    const [saved] = home.get_child(name).replace_contents(new TextEncoder().encode(text), null,
        false, Gio.FileCreateFlags.NONE, null);
    check(saved, 'Failed to prepare fixture: ' + name);
}
function probes(name) {
    const log = home.get_child(name + '-probes');
    return log.query_exists(null) ? readText(log).trim().split('\n').filter(Boolean) : [];
}
function find(widget, matches) {
    if (matches(widget)) return widget;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling()) {
        const found = find(child, matches);
        if (found) return found;
    }
    return null;
}
function row(title, settings = view) {
    const found = find(settings.page, widget => widget instanceof Adw.ActionRow && widget.title === title);
    if (!found) throw new Error('Missing setting: ' + title);
    return found;
}
const learn = row('Запоминать ручные правки').activatable_widget;
function check(condition, message) { if (!condition) throw new Error(message); }
function timingControls(title, settings = view) {
    const setting = row(title, settings);
    const stepButton = symbol => find(setting, widget => widget instanceof Gtk.Button && widget.label === symbol);
    const decrease = stepButton('−');
    const increase = stepButton('+');
    const value = decrease?.get_next_sibling();
    check(increase && value instanceof Gtk.Label && value.get_next_sibling() === increase,
        'Missing read-only timing control: ' + title);
    return {decrease, value, increase};
}
function hintWidget(cssClass, settings = view) {
    const widget = find(settings.page, node => node.has_css_class(cssClass));
    check(widget, 'Missing hint widget: ' + cssClass);
    return widget;
}
function hintApply(settings = view) {
    const button = find(settings.page, widget => widget instanceof Gtk.Button && widget.label === 'Применить вид');
    check(button, 'Missing style Apply button');
    return button;
}
function hintReset(settings = view) {
    const button = find(settings.page,
        widget => widget instanceof Gtk.Button && widget.label === 'Вернуть по умолчанию');
    check(button, 'Missing style Reset button');
    return button;
}
function hintDelivery(settings = view) {
    return hintWidget('lay-hint-load-status', settings).label;
}
function hintRetry(settings = view) {
    const button = find(settings.page,
        widget => widget instanceof Gtk.Button && widget.label === 'Повторить загрузку');
    check(button, 'Missing style load retry button');
    return button;
}
function hintDigest() {
    return GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256, readText(file), -1);
}
function hintReply(invocation, result) {
    invocation.return_value(new GLib.Variant('(s)', [result]));
}
function hintPeer(respond = invocation => hintReply(invocation, 'applied')) {
    const name = 'io.github.radislabus_star.LayIme';
    const connection = Gio.DBusConnection.new_for_address_sync(GLib.getenv('DBUS_SESSION_BUS_ADDRESS'),
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, null, null);
    const digests = [];
    const object = Gio.DBusExportedObject.wrapJSObject(`<node><interface name="${name}">
        <method name="RefreshHintAppearanceV1"><arg type="s" direction="in"/><arg type="s" direction="out"/>
        </method></interface></node>`, {
        RefreshHintAppearanceV1Async([digest], invocation) {
            digests.push(digest);
            respond(invocation, digests.length);
        },
    });
    object.export(connection, '/io/github/radislabus_star/LayIme');
    const [ownership] = connection.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus',
        'org.freedesktop.DBus', 'RequestName', new GLib.Variant('(su)', [name, Gio.BusNameOwnerFlags.DO_NOT_QUEUE]),
        new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, 1000, null).deep_unpack();
    check(ownership === 1, 'The fixture could not own the private LayIme name');
    return {digests, object};
}
function setColor(button, color) {
    const rgba = new Gdk.RGBA();
    check(rgba.parse(color), 'Invalid fixture color: ' + color);
    button.rgba = rgba;
}
function runtimeActions() {
    const log = home.get_child('actions');
    return log.query_exists(null) ? readText(log).trim().split('\n').filter(Boolean) : [];
}
function showPreferences(settings = view) {
    const window = new Adw.PreferencesWindow({default_width: 640, default_height: 780});
    window.add(settings.page);
    window.present();
    return window;
}
function delay(milliseconds) {
    return new Promise(resolve => {
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, milliseconds, () => {
            resolve();
            return GLib.SOURCE_REMOVE;
        });
    });
}
async function waitFor(condition, message) {
    const deadline = GLib.get_monotonic_time() + 2_500_000;
    while (!condition()) {
        check(GLib.get_monotonic_time() < deadline, message);
        await delay(10);
    }
}
function refreshSpinning(button) {
    return button.get_child().has_css_class('lay-refresh-spinning');
}
'''.replace('MODULE', json.dumps(module)) + body + '\nprint("verified");\n')
            env = dict(os.environ, HOME=str(home), LAY_CONFIG_PATH=str(selected),
                       PATH=str(fake) + os.pathsep + os.environ['PATH'])
            if transient:
                env['XDG_CURRENT_DESKTOP'] = 'KDE'
            if desktop:
                env.update(XDG_CURRENT_DESKTOP=desktop, XDG_SESSION_DESKTOP=desktop, DESKTOP_SESSION=desktop)
            if session_type:
                env['XDG_SESSION_TYPE'] = session_type
            command = ['gjs', '-m', str(script)]
            if hint_bus:
                data = home / 'data'
                services = data / 'dbus-1/services'
                services.mkdir(parents=True)
                activation = fake / 'hint-activation'
                activation.write_text('#!/bin/sh\ntouch "$HOME/hint-activated"\nexit 1\n')
                activation.chmod(0o755)
                (services / 'io.github.radislabus_star.LayIme.service').write_text(
                    '[D-BUS Service]\nName=io.github.radislabus_star.LayIme\n'
                    f'Exec={activation}\n')
                env['XDG_DATA_HOME'] = str(data)
            try:
                result = _run_settings(command, env=env, timeout=5, private_bus=hint_bus)
            except subprocess.TimeoutExpired as error:
                self.fail(f'Settings blocked on an unresponsive helper\n{error.stdout}{error.stderr}')
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(result.stdout.strip(), "verified")
            if hint_bus:
                self.assertFalse((home / 'hint-activated').exists(), 'Refresh tried to auto-start LayIme')
            if linked:
                self.assertTrue(selected.is_symlink())
                self.assertEqual(original.read_text(), before)
            if before == '{bad' or linked:
                self.assertEqual(selected.read_text(), before)
                self.assertFalse((home / 'actions').exists())

    def test_explicit_reapply_after_transparent_theme_flip(self):
        profile = {'ime_hint_style': {
            'mode': 'custom', 'background': None, 'dark_theme': False, 'brackets': '',
            'light': '#214fde', 'dark': '#8bfae1', 'underline': False,
        }, 'ime_bracket_candidates': False, 'other': 123}
        self.check_widget(r"""
const peer = hintPeer();
const manager = Adw.StyleManager.get_for_display(view.page.get_display());
const original = readText(file);
const theme = async dark => {
    manager.color_scheme = dark ? Adw.ColorScheme.FORCE_DARK : Adw.ColorScheme.FORCE_LIGHT;
    await waitFor(() => manager.dark === dark, 'Could not change the panel theme');
};
const window = showPreferences();
await waitFor(() => view.page.get_mapped(), 'Missing panel');
await theme(false);
check(!hintApply().sensitive, 'Already applied theme can be saved again');
await theme(true);
const sensitive = hintApply().sensitive;
await theme(false);
check(!hintApply().sensitive, 'Back to original theme');
await theme(true);
let closed = false;
view.page.connect('unmap', () => { closed = true; });
window.close();
await waitFor(() => closed, 'Panel did not close');
const reopened = new LaySettingsView();
const current = showPreferences(reopened);
await waitFor(() => reopened.page.get_mapped(), 'Missing reopened panel');
const apply = hintApply(reopened);
check(readText(file) === original && peer.digests.length === 0 && !runtimeActions().length,
    'Opening, changing theme or closing applied user settings');
check(sensitive && apply.sensitive,
    'Transparent theme refresh unavailable. Mapped=' + sensitive + ' reopened=' + apply.sensitive +
    ' dark=' + manager.dark + ' saved=' + read().ime_hint_style.dark_theme);
for (const dark of [true, false]) {
    await theme(dark);
    check(apply.sensitive, 'Missing explicit theme action');
    const before = read();
    before.ime_hint_style.dark_theme = dark;
    const count = peer.digests.length;
    apply.emit('clicked');
    await waitFor(() => peer.digests.length === count + 1 &&
        hintDelivery(reopened).includes('загружен для следующей подсказки'), 'Missing saved theme');
    const after = read();
    check(after.other === 123 && after.ime_bracket_candidates === false &&
        Object.keys(after).length === Object.keys(before).length &&
        Object.keys(after.ime_hint_style).length === Object.keys(before.ime_hint_style).length &&
        Object.entries(before.ime_hint_style).every(([k, v]) => v === after.ime_hint_style[k]),
        'Changing the theme changed a custom preference');
    const digest = hintDigest();
    check(!apply.sensitive && peer.digests[count] === digest, 'Theme was not loaded exactly once');
    apply.emit('clicked');
    await delay(30);
    check(hintDigest() === digest && peer.digests.length === count + 1 && !runtimeActions().length,
        'Repeated activation changed saved appearance');
}
current.close();
""", before=json.dumps(profile), hint_bus=True)

    def test_theme_only_apply_preserves_a_newer_profile(self):
        self.check_widget(r"""
const peer = hintPeer();
const manager = Adw.StyleManager.get_for_display(view.page.get_display());
const original = read();
manager.color_scheme = Adw.ColorScheme.FORCE_DARK;
const window = showPreferences();
await waitFor(() => view.page.get_mapped() && manager.dark, 'No dark panel');
const apply = hintApply();
check(apply.sensitive, 'Cannot reapply transparent custom theme');
const edited = read();
edited.ime_hint_style.dark = '#cccccc';
file.replace_contents(new TextEncoder().encode(JSON.stringify(edited)), null, false, Gio.FileCreateFlags.NONE, null);
const snapshot = readText(file);
apply.emit('clicked');
check(hintWidget('lay-hint-error').visible && readText(file) === snapshot &&
    apply.sensitive && peer.digests.length === 0, 'Stale theme action replaced another choice');
original.unknown = 42;
original.ime_hint_style.unknown = 'keep';
file.replace_contents(new TextEncoder().encode(JSON.stringify(original)), null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'Missing saved theme');
const saved = read();
check(saved.unknown === 42 && saved.ime_hint_style.unknown === 'keep' &&
    saved.ime_hint_style.dark_theme && !Object.hasOwn(saved, 'ime_bracket_candidates') &&
    peer.digests.length === 1 && peer.digests[0] === hintDigest() &&
    !hintWidget('lay-hint-error').visible && !apply.sensitive && !runtimeActions().length,
    'Lost unrelated settings or sent another action');
window.close();
""", before='{"ime_hint_style":{"mode":"custom","dark_theme":false}}', hint_bus=True)

    def test_theme_only_apply_needs_two_distinct_transparent_colors(self):
        self.check_widget(r"""
const peer = hintPeer();
const manager = Adw.StyleManager.get_for_display(view.page.get_display());
manager.color_scheme = Adw.ColorScheme.FORCE_DARK;
await waitFor(() => manager.dark, 'No dark panel');
for (const style of [{mode: 'custom', background: '#202830'},
    {mode: 'custom', light: '#AABBCC', dark: '#aabbcc'}, {mode: 'brackets'}, {mode: 'contrast'}]) {
    const bytes = JSON.stringify({ime_hint_style: {...style, dark_theme: false}});
    file.replace_contents(new TextEncoder().encode(bytes), null, false, Gio.FileCreateFlags.NONE, null);
    const panel = new LaySettingsView();
    const apply = hintApply(panel);
    check(!apply.sensitive, 'Theme offered an irrelevant change');
    apply.emit('clicked');
    check(readText(file) === bytes && !peer.digests.length && !runtimeActions().length, 'Unneeded save');
}
""", hint_bus=True)

    def test_theme_change_keeps_legacy_draft_and_delayed_load_separate(self):
        self.check_widget(r"""
let delayed;
const peer = hintPeer((invocation, n) => {
    if (n === 1)
        delayed = invocation;
    else
        hintReply(invocation, 'applied');
});
const original = readText(file);
const manager = Adw.StyleManager.get_for_display(view.page.get_display());
const theme = async dark => {
    manager.color_scheme = dark ? Adw.ColorScheme.FORCE_DARK : Adw.ColorScheme.FORCE_LIGHT;
    await waitFor(() => manager.dark === dark, 'Could not change the panel theme');
};
await theme(false);
const window = showPreferences();
await waitFor(() => view.page.get_mapped(), 'Missing panel');
const apply = hintApply();
const underline = row('Подчеркнуть окончание').activatable_widget;
check(!apply.sensitive, 'Missing dark_theme already means light');
underline.active = true;
for (const dark of [true, false]) {
    await theme(dark);
    check(apply.sensitive && underline.active && readText(file) === original && !peer.digests.length,
        'Theme change discarded or applied the draft');
}
underline.active = false;
check(!apply.sensitive, 'Returning to original light appearance retained a change');
await theme(true);
check(apply.sensitive && readText(file) === original, 'Missing explicit legacy theme action');
apply.emit('clicked');
await waitFor(() => delayed, 'No request for legacy theme');
const first = hintDigest();
check(read().ime_hint_style.dark_theme === true && peer.digests[0] === first, 'Wrong saved theme');
await theme(false);
check(!apply.sensitive && hintDigest() === first && peer.digests.length === 1, 'Reentered pending load');
hintReply(delayed, 'applied');
await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'Missing reply');
check(apply.sensitive && hintDigest() === first && peer.digests.length === 1 && !hintRetry().visible,
    'Reply consumed the newer theme');
apply.emit('clicked');
await waitFor(() => peer.digests.length === 2 &&
    hintDelivery().includes('загружен для следующей подсказки'), 'Missing light theme reply');
check(!apply.sensitive && peer.digests[1] === hintDigest() && read().ime_hint_style.dark_theme === false &&
    !runtimeActions().length, 'Final theme was not acknowledged exactly once');
window.close();
""", before='{"ime_hint_style":{"mode":"custom"}}', hint_bus=True)

    def test_temporary_input_mode_cannot_change_the_selected_profile(self):
        self.check_widget("""
const mode = row('Режим ввода');
check(!mode.sensitive && mode.subtitle.includes('XRDP'), 'Missing XRDP scope');
mode.selected = 0;
check(read().text_backend === 'ime', 'Session mode was rewritten');
""", before='{"text_backend":"ime"}', transient=True)

    def test_create_selected_profile_on_first_save(self):
        self.check_widget("learn.active = true; check(read().learning_log, 'First write failed');",
                          before=None)

    def test_settings_change_preserves_an_external_edit_after_opening(self):
        self.check_widget('''
file.replace_contents(new TextEncoder().encode('{"revision":42,"auto_replace":true}'),
    null, false, Gio.FileCreateFlags.NONE, null);
learn.active = true;
const cfg = read();
check(cfg.revision === 42 && cfg.auto_replace && cfg.learning_log, 'Stale settings overwrite');
''', before='{"revision":21,"auto_replace":false}')

    def test_unrelated_preference_does_not_rewrite_raw_auto_mode(self):
        self.check_widget("learn.active = true; check(read().text_backend === 'auto', 'Lost auto');",
                          before='{"text_backend":"auto"}')

    def test_hint_style_legacy_default_remains_unspecified(self):
        for desktop, session_type, old_flag, foreground, background in (
            ('GNOME', 'x11', '{}', '#888888', None),
            ('KDE', 'wayland', '{"ime_bracket_candidates":false}', '#000000', '#ffffff'),
            ('niri', 'wayland', '{}', '#000000', '#ffffff'),
            ('Xfce', 'x11', '{}', '#000000', '#ffffff'),
            ('Unknown', 'wayland', '{}', '#888888', None),
        ):
            with self.subTest(desktop=desktop, session_type=session_type):
                self.check_widget(r'''
const modes = ['В скобках', 'Выделение', 'Свой стиль'];
check(modes.every(title => !row(title).activatable_widget.active), 'Legacy style was mapped to a new choice');
const group = find(view.page, widget => widget instanceof Adw.PreferencesGroup && widget.title === 'Вид подсказки');
check(group.description.includes('без скобок'), 'Missing current legacy appearance');
check(!hintApply().sensitive && !row('Скобки').visible, 'Unchanged legacy profile is editable');
for (const tone of ['light', 'dark']) {
    const word = hintWidget('lay-hint-word-' + tone);
    check(word.get_text() === 'привет' && word.label.includes('foreground="' + FOREGROUND + '"'), 'Wrong legacy sample');
    check(BACKGROUND ? word.label.includes('background="' + BACKGROUND + '"')
        : word.label.includes('underline="single"') && !word.label.includes('background='), 'Wrong legacy decoration');
}
check(readText(file) === BEFORE, 'Opening styles wrote a profile');
check(runtimeActions().length === 0, 'Opening styles called the runtime');
'''.replace('FOREGROUND', json.dumps(foreground)).replace('BACKGROUND', json.dumps(background))
                   .replace('BEFORE', json.dumps(old_flag)), before=old_flag, desktop=desktop,
                                  session_type=session_type)

    def test_td614_tray_input_mode_preserves_an_unrelated_concurrent_edit(self):
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        source = (extension / 'lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        self.check_widget('''
import * as support from SUPPORT;
let injected = false;
const inject = () => {
    if (!injected) {
        injected = true;
        support.saveSettingsChanges({auto_replace: true, revision: 'other window'});
    }
};
const loadConfig = () => { const before = support.loadConfig(); inject(); return before; };
const saveConfig = support.saveConfig;
const saveSettingsChanges = patch => { inject(); return support.saveSettingsChanges(patch); };
const applications = [];
const applyInputChannel = id => applications.push(id);
const PanelMenu = {Button: class {}};
'''.replace('SUPPORT', json.dumps((extension / 'tray_support.js').as_uri())) + indicator + '''
const tray = new LayIndicator();
tray._refreshSelections = () => {};
tray._setInputMode('ime');
const cfg = read();
check(cfg.text_backend === 'ime' && cfg.nanda_precognition && cfg.auto_replace &&
    cfg.revision === 'other window' && applications.join(',') === 'ime',
    'The tray mode write lost an unrelated edit or changed its activation');
''', before='{"text_backend":"auto","auto_replace":false,"revision":"before"}')

    def test_hint_style_legacy_preview_tracks_saved_backend(self):
        self.check_widget(r'''
const backend = row('Среда переключения раскладки');
const labels = Array.from({length: backend.model.get_n_items()}, (_, i) => backend.model.get_string(i));
const gnome = 'при<span foreground="#888888" underline="single">вет</span>';
const kde = 'при<span foreground="#000000" background="#ffffff">вет</span>';
function checkSamples(expected) {
    for (const tone of ['light', 'dark'])
        check(hintWidget('lay-hint-word-' + tone).label === expected, 'Stale legacy sample: ' + tone);
    check(!hintApply().sensitive, 'Backend change staged a style');
}
checkSamples(gnome);
const calls = [];
const spawn = Gio.Subprocess.new;
Gio.Subprocess.new = (argv, flags) => {
    calls.push(argv.slice(1).join(' '));
    return spawn(argv, flags);
};
try {
    for (const [label, id, expected] of [['KDE / Plasma', 'kde', kde],
        ['GNOME', 'gnome', gnome], ['Автоматически', 'auto', gnome]]) {
        backend.selected = labels.indexOf(label);
        checkSamples(expected);
        const config = read();
        check(config.layout_backend === id && config.keep === 42 &&
            config.ime_bracket_candidates === false && !Object.hasOwn(config, 'ime_hint_style'),
            'Backend save modified the hint profile');
    }
    file.replace_contents(new TextEncoder().encode('{bad'), null, false, Gio.FileCreateFlags.NONE, null);
    backend.selected = labels.indexOf('KDE / Plasma');
    check(backend.selected === labels.indexOf('Автоматически') && readText(file) === '{bad',
        'Failed backend save did not revert');
    checkSamples(gnome);
    check(calls.join(',') === 'restart,restart,restart', 'Backend selection added a runtime command');
} finally {
    Gio.Subprocess.new = spawn;
}
''', before='{"layout_backend":"gnome","ime_bracket_candidates":false,"keep":42}', desktop='GNOME')

    def test_hint_style_backend_does_not_change_explicit_appearance(self):
        self.check_widget(r'''
const backend = row('Среда переключения раскладки');
const light = hintWidget('lay-hint-word-light');
const dark = hintWidget('lay-hint-word-dark');
const style = JSON.stringify(read().ime_hint_style);
check(light.label === 'при<span foreground="#214fde">‹вет›</span>' &&
    dark.label === 'при<span foreground="#8bfae1">‹вет›</span>', 'Missing saved custom appearance');
row('В скобках').activatable_widget.active = true;
const position = Array.from({length: backend.model.get_n_items()}, (_, i) => backend.model.get_string(i))
    .indexOf('KDE / Plasma');
backend.selected = position;
check(light.label === 'при[вет]' && dark.label === 'при[вет]' && hintApply().sensitive,
    'Backend change discarded a staged style');
check(read().layout_backend === 'kde' && JSON.stringify(read().ime_hint_style) === style,
    'Backend change wrote the staged profile');
''', before='{"layout_backend":"gnome","ime_hint_style":{"mode":"custom"}}', desktop='GNOME')

    def test_hint_style_invalid_profile_falls_back_to_plain_square_brackets(self):
        self.check_widget(r'''
const {normalizeImeHintStyle, saveSettingsChanges} = await import(traySupportUri);
check(row('В скобках').activatable_widget.active && !hintApply().sensitive, 'Lost old square bracket choice');
check(hintWidget('lay-hint-word-light').label === 'при[вет]', 'Invalid settings reached Pango');
const before = readText(file);
for (const invalid of [
    {mode: 'missing'}, {mode: 'custom', brackets: '<>'}, {mode: 'custom', dark: '#fff'},
    {mode: 'custom', light: '#214fde\n'}, {mode: 'custom', background: 'transparent'},
    {mode: 'custom', underline: 'true'}, {mode: 'custom', dark_theme: null},
]) {
    check(normalizeImeHintStyle(invalid) === null, 'Accepted an invalid style field');
    let failed = false;
    try { saveSettingsChanges({ime_hint_style: invalid}); } catch (_) { failed = true; }
    check(failed, 'Invalid style was accepted at write time');
}
check(readText(file) === before && runtimeActions().length === 0, 'Validation mutated settings');
learn.active = true;
check(read().ime_hint_style.light === '<b>unsafe</b>' && read().ime_bracket_candidates,
    'An unrelated control rewrote the raw style');
''', before='{"ime_bracket_candidates":true,"ime_hint_style":{"mode":"custom","light":"<b>unsafe</b>"}}')

    def test_hint_style_previews_then_applies_one_compatible_patch(self):
        self.check_widget(r'''
const peer = hintPeer();
const apply = hintApply();
const light = hintWidget('lay-hint-word-light');
const dark = hintWidget('lay-hint-word-dark');
const warning = hintWidget('lay-hint-warning');
const square = row('В скобках').activatable_widget;
const contrast = row('Выделение').activatable_widget;
const custom = row('Свой стиль').activatable_widget;
const brackets = row('Скобки');
const original = readText(file);
square.active = true;
check(light.label === 'при[вет]' && dark.label === 'при[вет]', 'Brackets changed the field style');
contrast.active = true;
const highContrast = 'при<span foreground="#000000" background="#ffffff">вет</span>';
check(!square.active && light.label === highContrast && dark.label === highContrast, 'Wrong contrast style');
custom.active = true;
check(!contrast.active && brackets.visible && brackets.selected === 1, 'Custom defaults were not shown');
check(light.label === 'при<span foreground="#214fde">‹вет›</span>' &&
    dark.label === 'при<span foreground="#8bfae1">‹вет›</span>', 'Custom colors crossed themes');
brackets.selected = 4;
check(light.get_text() === 'привет', 'Cannot omit custom brackets');
brackets.selected = 0;
setColor(row('Цвет в светлом поле').activatable_widget, '#132f48');
setColor(row('Цвет в тёмном поле').activatable_widget, '#dce7ff');
const background = row('Цветной фон');
const backgroundPicker = find(background, widget => widget instanceof Gtk.ColorButton);
background.activatable_widget.active = true;
setColor(backgroundPicker, '#102039');
check(light.label.includes('foreground="#dce7ff"') && dark.label.includes('foreground="#dce7ff"'),
    'Dark custom paper must use dark-field ink in both samples');
setColor(row('Цвет в тёмном поле').activatable_widget, '#102039');
check(warning.visible, 'Missing low-contrast feedback');
setColor(row('Цвет в тёмном поле').activatable_widget, '#dce7ff');
setColor(backgroundPicker, '#fff1b3');
row('Подчеркнуть окончание').activatable_widget.active = true;
const own = 'при<span foreground="#132f48" background="#fff1b3" underline="single">[вет]</span>';
check(!warning.visible && light.label === own && dark.label === own, 'Incorrect styled suffix on light custom paper');
contrast.active = true;
custom.active = true;
check(light.label === own && dark.label === own, 'Mode change discarded custom style');
check(readText(file) === original && peer.digests.length === 0 && runtimeActions().length === 0,
    'Staging modified the runtime or config');

file.replace_contents(new TextEncoder().encode('{"text_backend":"auto","revision":42,"unknown":{"keep":"профиль"}}'),
    null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
apply.emit('clicked');
const cfg = read();
check(cfg.revision === 42 && cfg.unknown.keep === 'профиль' && cfg.text_backend === 'auto', 'Lost external settings');
check(cfg.ime_bracket_candidates === true && !apply.sensitive, 'Square bracket compatibility was not saved');
const style = cfg.ime_hint_style;
check(style.mode === 'custom' && style.brackets === '[]' && style.light === '#132f48' &&
    style.dark === '#dce7ff' && style.background === '#fff1b3' && style.underline === true &&
    style.dark_theme === Adw.StyleManager.get_default().dark, 'Saved profile differs from the preview');
await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'No applied confirmation');
check(peer.digests.length === 1 && peer.digests[0] === hintDigest() && /^[a-f0-9]{64}$/.test(peer.digests[0]) &&
    readText(file).endsWith('\n') && runtimeActions().length === 0, 'Expected one request for the exact saved bytes');

const reopened = new LaySettingsView();
check(row('Свой стиль', reopened).activatable_widget.active && !hintApply(reopened).sensitive &&
    hintWidget('lay-hint-word-light', reopened).label === own, 'Saved style was not restored');
row('Выделение', reopened).activatable_widget.active = true;
hintApply(reopened).emit('clicked');
const saved = read();
check(saved.ime_hint_style.mode === 'contrast' && saved.ime_bracket_candidates === false &&
    saved.ime_hint_style.dark === style.dark && saved.ime_hint_style.background === style.background,
    'Contrast did not clear the legacy switch or retain customization');
await waitFor(() => hintDelivery(reopened).includes('загружен для следующей подсказки'), 'No second applied confirmation');
check(peer.digests.length === 2 && peer.digests[1] === hintDigest() && runtimeActions().length === 0,
    'Expected one request per saved style');

const etag = file.load_contents(null)[2];
contrast.active = true;
check(apply.sensitive, 'The first window did not stage its local change');
apply.emit('clicked');
await delay(60);
check(file.load_contents(null)[2] === etag && peer.digests.length === 2 && !apply.sensitive,
    'Apply rewrote the identical profile from the other window');
''', before='{"text_backend":"auto","revision":1}', desktop='KDE', hint_bus=True)

    def test_hint_style_can_retry_a_rejected_save(self):
        self.check_widget(r'''
const peer = hintPeer();
const apply = hintApply();
const error = hintWidget('lay-hint-error');
const status = hintWidget('lay-hint-load-status');
const viewWord = hintWidget('lay-hint-word-light');
row('В скобках').activatable_widget.active = true;
apply.emit('clicked');
await waitFor(() => status.visible && hintDelivery().includes('загружен для следующей подсказки'),
    'Missing prior applied confirmation');
check(peer.digests.length === 1 && peer.digests[0] === hintDigest(), 'Wrong prior saved revision');

row('Выделение').activatable_widget.active = true;
const staged = viewWord.label;
file.replace_contents(new TextEncoder().encode('{bad'), null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
check(error.visible && apply.sensitive && viewWord.label === staged, 'Failure discarded the preview or retry');
check(!status.visible, 'The previous load confirmation remained visible after a failed save');
check(readText(file) === '{bad' && peer.digests.length === 1 && runtimeActions().length === 0,
    'Rejected Apply wrote settings or requested a load');
file.replace_contents(new TextEncoder().encode('{"keep":true}'), null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
check(read().keep && read().ime_hint_style.mode === 'contrast' && !error.visible && !apply.sensitive,
    'Retry did not commit the staged style');
await waitFor(() => status.visible && hintDelivery().includes('загружен для следующей подсказки'),
    'No applied confirmation after recovery');
check(peer.digests.length === 2 && peer.digests[1] === hintDigest() && runtimeActions().length === 0,
    'Rejected Apply reached the runtime');
''', desktop='GNOME', hint_bus=True)

    def test_hint_style_reset_reloads_current_profile(self):
        for desktop, session_type, markup in (
            ('GNOME', 'wayland', 'при<span foreground="#888888" underline="single">вет</span>'),
            ('KDE', 'x11', 'при<span foreground="#000000" background="#ffffff">вет</span>'),
        ):
            with self.subTest(desktop=desktop):
                self.check_widget(r'''
const peer = hintPeer((invocation, n) => hintReply(invocation, n === 1 ? 'applied' : 'next_focus'));
const reset = hintReset();
const apply = hintApply();
const custom = row('Свой стиль').activatable_widget;
const brackets = row('Скобки');
const lightColor = row('Цвет в светлом поле').activatable_widget;
const darkColor = row('Цвет в тёмном поле').activatable_widget;
const background = row('Цветной фон');
const backgroundColor = find(background, widget => widget instanceof Gtk.ColorButton);
const underline = row('Подчеркнуть окончание').activatable_widget;
function checkDefault(settings) {
    for (const title of ['В скобках', 'Выделение', 'Свой стиль'])
        check(!row(title, settings).activatable_widget.active, 'An explicit style remained selected');
    for (const tone of ['light', 'dark'])
        check(hintWidget('lay-hint-word-' + tone, settings).label === MARKUP, 'Wrong desktop default');
    check(!row('Скобки', settings).visible && !hintApply(settings).sensitive &&
        !hintWidget('lay-hint-warning', settings).visible, 'Default still shows a staged style');
}
check(reset.sensitive && reset.get_parent() === apply.get_parent(), 'Reset must be available next to Apply');
reset.emit('clicked');
checkDefault(view);
check(hintDelivery().includes('уже выбран стандартный вид') && !file.get_parent().query_exists(null),
    'An empty reset lacks feedback or created the missing profile directory');

const other = new LaySettingsView();
row('Свой стиль', other).activatable_widget.active = true;
row('Скобки', other).selected = 0;
hintApply(other).emit('clicked');
await waitFor(() => hintDelivery(other).includes('загружен для следующей подсказки'), 'Missing confirmation in the other window');
check(peer.digests.length === 1 && peer.digests[0] === hintDigest(), 'Wrong appearance revision from the other window');
const external = {...read(), revision: 42, unknown: {keep: true}, text_backend: 'auto'};
file.replace_contents(new TextEncoder().encode(JSON.stringify(external)), null,
    false, Gio.FileCreateFlags.NONE, null);
check(external.ime_hint_style.mode === 'custom' && external.ime_bracket_candidates === true,
    'The other window did not save both appearance settings');

// The first window still has a default preview. Reset must read the new disk state.
checkDefault(view);
reset.emit('clicked');
const expected = {...external, ime_bracket_candidates: false};
delete expected.ime_hint_style;
check(JSON.stringify(read()) === JSON.stringify(expected), 'Reset lost an unrelated preference or kept a profile');
checkDefault(view);
checkDefault(new LaySettingsView());
await waitFor(() => hintDelivery().includes('при следующем фокусе'), 'Reset did not report next_focus');
check(peer.digests.length === 2 && peer.digests[1] === hintDigest(), 'Wrong restored appearance revision');

custom.active = true;
brackets.selected = 2;
setColor(lightColor, '#102039');
setColor(darkColor, '#102039');
background.activatable_widget.active = true;
setColor(backgroundColor, '#102039');
underline.active = true;
check(hintWidget('lay-hint-warning').visible && apply.sensitive, 'Missing staged custom style');
const snapshot = file.load_contents(null)[2];
reset.emit('clicked');
checkDefault(view);
custom.active = true;
check(brackets.selected === 1 && !background.activatable_widget.active && !underline.active &&
    hintWidget('lay-hint-word-light').label === 'при<span foreground="#214fde">‹вет›</span>' &&
    hintWidget('lay-hint-word-dark').label === 'при<span foreground="#8bfae1">‹вет›</span>',
    'Reset did not clear the whole custom draft');
background.activatable_widget.active = true;
check(hintWidget('lay-hint-word-light').label.includes('background="#fff1b3"'),
    'Reset retained the inactive background color');
reset.emit('clicked');
checkDefault(view);
await delay(60);
check(file.load_contents(null)[2] === snapshot && peer.digests.length === 2 && runtimeActions().length === 0,
    'A repeated or draft-only reset wrote or requested a load');
'''.replace('MARKUP', json.dumps(markup)), before=None, desktop=desktop, session_type=session_type,
                                  hint_bus=True)

    def test_hint_style_reset_retries_a_concurrent_write(self):
        self.check_widget(r'''
const peer = hintPeer();
const reset = hintReset();
const error = hintWidget('lay-hint-error');
const word = hintWidget('lay-hint-word-light');
check(word.label === 'при[вет]', 'Missing legacy bracket fixture');
row('Выделение').activatable_widget.active = true;
const staged = word.label;
const originalNewFile = Gio.File.new_for_path;
const concurrent = '{"ime_bracket_candidates":true,"revision":42}\n';
let writes = 0;
Gio.File.new_for_path = path => {
    const target = originalNewFile(path);
    if (path === file.get_path()) {
        const replace = target.replace_contents.bind(target);
        target.replace_contents = (bytes, etag, ...options) => {
            writes++;
            if (writes === 1)
                file.replace_contents(new TextEncoder().encode(concurrent), null, false, Gio.FileCreateFlags.NONE, null);
            return replace(bytes, etag, ...options);
        };
    }
    return target;
};
try {
    reset.emit('clicked');
    check(writes === 1 && error.visible && reset.sensitive && hintApply().sensitive && word.label === staged,
        'The conflicting write did not retain the draft and report the failure');
    check(readText(file) === concurrent && peer.digests.length === 0 && runtimeActions().length === 0,
        'Reset lost the competing edit or requested a load');
    reset.emit('clicked');
    check(writes === 2 && !error.visible && !hintApply().sensitive && read().revision === 42 &&
        read().ime_bracket_candidates === false && !Object.hasOwn(read(), 'ime_hint_style'),
        'Retry did not reset the legacy profile from the latest file');
    await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'No confirmation after retry');
    check(peer.digests.length === 1 && peer.digests[0] === hintDigest() && runtimeActions().length === 0,
        'Failed reset reached the runtime');
} finally {
    Gio.File.new_for_path = originalNewFile;
}
''', before='{"ime_bracket_candidates":true,"revision":21}', desktop='GNOME', session_type='wayland', hint_bus=True)

    def test_hint_reset_retries_loading_without_rewriting(self):
        self.check_widget(r'''
const reset = hintReset();
const retry = hintRetry();
const contrast = row('Выделение').activatable_widget;
const unconfirmed = () => hintDelivery().includes('сохранён, загрузка не подтверждена');
reset.emit('clicked');
await waitFor(() => retry.visible, 'Missing retry after the private bus had no owner');
check(unconfirmed() && !Object.hasOwn(read(), 'ime_hint_style') && read().ime_bracket_candidates === false,
    'Unavailable service was reported as having loaded the reset');
const etag = file.load_contents(null)[2];
const digest = hintDigest();
reset.emit('clicked');
check(unconfirmed() && retry.visible && file.load_contents(null)[2] === etag,
    'An empty reset hid the refused load or rewrote the profile');

const peer = hintPeer((invocation, n) => {
    if (n === 1)
        hintReply(invocation, 'retry');
    else if (n === 2)
        invocation.return_dbus_error('io.github.radislabus_star.LayIme.Rejected', 'Fixture exception');
    else
        hintReply(invocation, 'applied');
});
contrast.active = true;
for (const n of [1, 2]) {
    retry.emit('clicked');
    retry.emit('clicked');
    await waitFor(() => retry.visible, 'A refused attempt did not offer another retry');
    check(unconfirmed() && peer.digests.length === n && peer.digests[n - 1] === digest &&
        file.load_contents(null)[2] === etag, 'Retry changed the saved revision or falsely confirmed it');
}
const unrelated = JSON.stringify({...read(), other_panel: true}) + '\n';
file.replace_contents(new TextEncoder().encode(unrelated), null, false, Gio.FileCreateFlags.NONE, null);
const latest = hintDigest();
retry.emit('clicked');
await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'Retry was not confirmed');
check(peer.digests.length === 3 && peer.digests[2] === latest && latest !== digest && !retry.visible &&
    readText(file) === unrelated && contrast.active && hintApply().sensitive && runtimeActions().length === 0,
    'Retry discarded the staged edit, changed the newer file or restarted');
''', before='{"ime_hint_style":{"mode":"custom"},"ime_bracket_candidates":true}', desktop='GNOME', hint_bus=True)

    def test_hint_load_rejects_an_obsolete_reply_without_rewriting(self):
        self.check_widget(r'''
let delayedReply;
const peer = hintPeer(invocation => delayedReply = invocation);
const apply = hintApply();
const reset = hintReset();
const retry = hintRetry();
row('Выделение').activatable_widget.active = true;
apply.emit('clicked');
const first = hintDigest();
const etag = file.load_contents(null)[2];
row('Свой стиль').activatable_widget.active = true;
const preview = hintWidget('lay-hint-word-light').label;
apply.emit('clicked');
reset.emit('clicked');
await waitFor(() => delayedReply, 'Missing delayed appearance request');
check(peer.digests.length === 1 && peer.digests[0] === first && file.load_contents(null)[2] === etag &&
    !apply.sensitive && !reset.sensitive, 'Click during a load wrote a second appearance');

const external = {...read(), ime_bracket_candidates: false, other_panel: true};
delete external.ime_hint_style;
const newer = JSON.stringify(external) + '\n';
file.replace_contents(new TextEncoder().encode(newer), null, false, Gio.FileCreateFlags.NONE, null);
const newerEtag = file.load_contents(null)[2];
hintReply(delayedReply, 'applied');
await waitFor(() => retry.visible, 'An obsolete confirmation was accepted');
check(hintDelivery().includes('профиль изменился') && hintWidget('lay-hint-word-light').label === preview &&
    apply.sensitive, 'A stale reply changed the preview or falsely confirmed the saved style');
retry.emit('clicked');
await delay(60);
check(peer.digests.length === 1 && readText(file) === newer && file.load_contents(null)[2] === newerEtag &&
    runtimeActions().length === 0,
    'Retry reached the engine for a newer appearance, overwrote it or restarted');

const newerDigest = hintDigest();
reset.emit('clicked');
await delay(60);
check(peer.digests.length === 1 && retry.visible && hintDelivery().includes('загрузка не подтверждена') &&
    !row('Свой стиль').activatable_widget.active && !apply.sensitive && file.load_contents(null)[2] === newerEtag,
    'Empty Reset should adopt the selected standard appearance only for an explicit retry');
retry.emit('clicked');
await waitFor(() => peer.digests.length === 2, 'Retry did not request the explicitly selected standard appearance');
check(peer.digests[1] === newerDigest, 'Retry sent the previously rejected appearance');
hintReply(delayedReply, 'applied');
await waitFor(() => hintDelivery().includes('загружен для следующей подсказки'), 'Missing confirmation after retry');
check(!retry.visible && readText(file) === newer && file.load_contents(null)[2] === newerEtag &&
    runtimeActions().length === 0, 'Retry rewrote or restarted the standard appearance');
''', desktop='KDE', hint_bus=True)

    def test_retired_prediction_share_has_no_control_or_default(self):
        for desktop in ('GNOME', 'KDE'):
            with self.subTest(desktop=desktop):
                self.check_widget(r'''
const {normalizeConfig} = await import(traySupportUri);
const key = 'ime_l22_share_percent';
check(!Object.hasOwn(normalizeConfig({}), key), 'Missing share got a default');
check(!find(view.page, node => node instanceof Adw.ActionRow && node.title === 'Прогноз L2.2'),
    'Retired prediction row is still visible');
check(!find(view.page, node => node instanceof Gtk.ToggleButton &&
    ['0%', '10%', '50%', '100%'].includes(node.label)), 'Retired percentage buttons are still present');
check(row('Помощь при наборе') && row('Автозамена'), 'Lost unrelated typing controls');
check(readText(file) === '{"revision":1}', 'Opening a profile rewrote it');
learn.active = true;
check(!Object.hasOwn(read(), key) && read().learning_log, 'A normal save introduced a prediction share');
''', before='{"revision":1}', desktop=desktop)

    def test_settings_open_with_opaque_retired_prediction_share(self):
        before = json.dumps({'ime_l22_share_percent': 50, 'learning_log': False, 'text_backend': 'auto',
                             'nanda_l2_weight_percent': 7, 'nanda_l3_weight_percent': 3,
                             'ime_hint_style': {'mode': 'brackets'}, 'custom': {'preserve': True}})
        for desktop in ('GNOME', 'KDE'):
            with self.subTest(desktop=desktop):
                self.check_widget(r'''
const peer = hintPeer();
const original = BEFORE;
check(readText(file) === original && row('В скобках').activatable_widget.active,
    'Opening the old profile lost its style or changed the file');
check(!find(view.page, node => node instanceof Adw.ActionRow && node.title === 'Прогноз L2.2'),
    'Old profile restored the prediction selector');
await delay(100);
check(!runtimeActions().length && !peer.digests.length, 'Opening settings changed input or style');
learn.active = true;
check(JSON.stringify(read()) === JSON.stringify({...JSON.parse(original), learning_log: true}),
    'An unrelated edit changed the old profile');
'''.replace('BEFORE', json.dumps(before)), before=before, desktop=desktop, hint_bus=True)

    def test_timing_buttons_change_only_the_focused_setting_by_25_ms(self):
        for desktop in ('GNOME', 'KDE'):
            with self.subTest(desktop=desktop):
                self.check_widget(r'''
const tapTitle = 'Длительность одиночной клавиши';
const windowTitle = 'Интервал двойного нажатия';
const tap = timingControls(tapTitle);
const double = timingControls(windowTitle);
for (const [title, {decrease, value, increase}, initial] of [[tapTitle, tap, '200'], [windowTitle, double, '250']]) {
    check(value.label === initial && !value.selectable && !value.focusable, 'Timing value is editable: ' + title);
    check(row(title).activatable_widget === null && decrease.focusable && increase.focusable &&
        decrease.tooltip_text.includes(title) && increase.tooltip_text.includes(title),
        'Expected named buttons as the timing actions: ' + title);
    for (const widget of [decrease, value, increase, value.get_parent()]) {
        const controllers = widget.observe_controllers();
        for (let i = 0; i < controllers.get_n_items(); i++)
            check(!(controllers.get_item(i) instanceof Gtk.EventControllerScroll), 'Timing control captures scrolling');
    }
}
const latest = {revision: 42, text_backend: 'auto', extra: {preserve: true}};
file.replace_contents(new TextEncoder().encode(JSON.stringify(latest)), null, false, Gio.FileCreateFlags.NONE, null);
function checkSaved(expected) {
    check(JSON.stringify(read()) === JSON.stringify({...latest, ...expected}), 'Timing action changed other settings');
}
tap.increase.emit('clicked');
check(tap.value.label === '225' && double.value.label === '250', 'Unexpected increase in tap duration');
checkSaved({tap_max_ms: 225});
double.decrease.emit('clicked');
check(tap.value.label === '225' && double.value.label === '225', 'Unexpected decrease in double-click interval');
checkSaved({tap_max_ms: 225, shift_window_ms: 225});
const reopened = new LaySettingsView();
check(timingControls(tapTitle, reopened).value.label === '225' &&
    timingControls(windowTitle, reopened).value.label === '225', 'Timing did not survive reopening');
tap.decrease.emit('clicked');
double.increase.emit('clicked');
check(tap.value.label === '200' && double.value.label === '250', 'Opposite buttons did not reverse the steps');
checkSaved({tap_max_ms: 200, shift_window_ms: 250});
await waitFor(() => runtimeActions().length >= 4, 'A saved timing action did not restart');
check(runtimeActions().join(',') === 'restart,restart,restart,restart', 'Unexpected timing runtime commands');
''', before='{"revision":1}', desktop=desktop)

    def test_timing_buttons_clamp_to_existing_limits(self):
        for direction, initial, expected in (
            ('decrease', (103, 151), (100, 150)),
            ('increase', (798, 991), (800, 1000)),
        ):
            with self.subTest(direction=direction):
                before = json.dumps(dict(zip(('tap_max_ms', 'shift_window_ms'), initial)))
                self.check_widget(r'''
const direction = DIRECTION;
const fields = [
    ['Длительность одиночной клавиши', 'tap_max_ms'],
    ['Интервал двойного нажатия', 'shift_window_ms'],
];
const expected = EXPECTED;
for (const [index, [title, key]] of fields.entries()) {
    const controls = timingControls(title);
    const button = controls[direction];
    check(button.sensitive, 'Cannot reach the timing limit: ' + title);
    button.emit('clicked');
    check(controls.value.label === String(expected[index]) && read()[key] === expected[index] && !button.sensitive,
        'Timing did not clamp at the limit: ' + title);
    const etag = file.load_contents(null)[2];
    button.emit('clicked');
    check(file.load_contents(null)[2] === etag, 'Writing continued at the timing limit: ' + title);
}
await waitFor(() => runtimeActions().length >= 2, 'A change to the limit did not restart');
check(runtimeActions().join(',') === 'restart,restart', 'A timing click at the limit restarted');
'''.replace('DIRECTION', json.dumps(direction)).replace('EXPECTED', json.dumps(expected)), before=before)

    def test_bad_profile_is_preserved_and_switch_reverted(self):
        self.check_widget('''
const tap = timingControls('Длительность одиночной клавиши');
const double = timingControls('Интервал двойного нажатия');
tap.increase.emit('clicked');
check(tap.value.label === '200' && view.cfg.tap_max_ms === 200, 'Rejected tap duration still selected');
check(row('Параметр не сохранён').visible, 'Missing timing save error');
double.decrease.emit('clicked');
check(double.value.label === '250' && view.cfg.shift_window_ms === 250, 'Rejected interval still selected');
const toggle = row('Автозамена').activatable_widget;
toggle.active = true;
check(!toggle.active && !view.cfg.auto_replace, 'False enabled state after failed write');
const mode = row('Режим ввода');
const initial = mode.selected;
mode.selected = 1 - initial;
check(mode.selected === initial, 'Rejected input mode still selected');
check(row('Параметр не сохранён').visible, 'Missing error message');
''', before='{bad')

    def test_preserve_linked_profile(self):
        self.check_widget('''
learn.active = true;
check(!learn.active && row('Параметр не сохранён').visible, 'Lost linked profile');
''', linked=True)

    def test_language_hotkey_collision_is_visible_without_a_false_choice(self):
        self.check_widget('''
const ru = row('Русский');
const en = row('Английский');
const original = ru.selected;
ru.selected = en.selected;
check(ru.selected === original && en.selected !== original, 'Duplicate selection');
check(row('Параметр не сохранён').visible, 'No collision feedback');
''', before='{"force_layout_hotkeys":true}')

    def test_private_session_uses_the_runtime_controller_to_check_daemon(self):
        self.check_widget('''
const window = showPreferences();
const status = row('Состояние служб');
await waitFor(() => status.activatable_widget.sensitive, 'Initial status never arrived');
check(status.subtitle.includes('Демон работает') && status.subtitle.includes('lay-ime-ru'),
    status.subtitle);
check(probes('daemon').join() === 'daemon-is-active' && probes('engine').join() === 'engine',
    'Initial status did not use both runtime probes once');
window.close();
''')

    def test_diagnostics_refresh_confirms_identical_status_twice_in_one_second(self):
        self.check_widget('''
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
check(refresh instanceof Gtk.Button, 'Missing refresh button');
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
const initial = status.subtitle;
const now = GLib.DateTime.new_now_local;
try {
    let previous = initial;
    for (const [second, suffix] of [[30, ''], [30, ' (×2)'], [31, '']]) {
        GLib.DateTime.new_now_local = () => GLib.DateTime.new_local(2026, 12, 24, 10, 20, second);
        refresh.emit('clicked');
        check(!refresh.sensitive && status.subtitle !== previous && status.subtitle.includes('Провер'),
            'Identical status refresh gave no visible progress');
        await waitFor(() => refresh.sensitive, 'Refresh never finished');
        const updated = status.subtitle;
        check(updated.includes(initial) && updated.includes('Обновлено') &&
            updated.endsWith('10:20:' + second + suffix) && updated !== previous,
            'Refresh did not visibly confirm identical status: ' + updated);
        previous = updated;
    }
    check(probes('daemon').length === 4 && probes('engine').length === 4,
        'Each completed refresh must query both services once');
} finally {
    GLib.DateTime.new_now_local = now;
    window.close();
}
''')

    def test_slow_engine_does_not_block_settings(self):
        self.check_widget('''
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
check(!refresh.sensitive && status.subtitle.includes('Провер'), 'Initial status did not report progress');
await waitFor(() => probes('engine').length === 1, 'Initial engine probe never started');
check(learn.sensitive && !refresh.sensitive, 'Settings are not usable during the initial probe');
learn.active = true;
check(read().learning_log, 'Independent preference did not respond during the probe');
await waitFor(() => refresh.sensitive, 'Initial engine probe was not bounded');
check(status.subtitle.includes('Демон работает') && status.subtitle.includes('Движок IBus неизвестен'),
    status.subtitle);
window.close();
''', hung=True)

    def test_diagnostics_refresh_ignores_extra_clicks_while_the_engine_times_out(self):
        self.check_widget('''
Gtk.Settings.get_default().gtk_enable_animations = true;
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
check(!refreshSpinning(refresh), 'Refresh icon is spinning at rest');
fixture('hung-engine', 'yes');
refresh.emit('clicked');
await waitFor(() => probes('engine').length === 2, 'Manual engine probe never started');
for (let click = 0; click < 5; click++) refresh.emit('clicked');
check(!refresh.sensitive && refreshSpinning(refresh) && status.subtitle.includes('Провер'),
    'Busy check or its rotation was interrupted');
await waitFor(() => refresh.sensitive, 'Manual engine probe was not bounded');
check(status.subtitle.includes('Демон работает') && status.subtitle.includes('Движок IBus неизвестен') &&
    status.subtitle.includes('Ошибка проверки') && !status.subtitle.includes('Обновлено'), status.subtitle);
check(!refreshSpinning(refresh), 'Timed-out refresh kept spinning');
await delay(50);
check(probes('daemon').length === 2 && probes('engine').length === 2 && refresh.sensitive,
    'Repeated clicks started extra or queued probes');
window.close();
''')

    def test_diagnostics_fast_refresh_finishes_while_its_icon_is_still_rotating(self):
        self.check_widget('''
Gtk.Settings.get_default().gtk_enable_animations = true;
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
check(!refreshSpinning(refresh), 'Refresh icon is spinning before the click');
for (let click = 0; click < 2; click++) {
    refresh.emit('clicked');
    check(!refresh.sensitive && refreshSpinning(refresh), 'Manual check did not start rotating');
    await waitFor(() => refresh.sensitive, 'Fast status never arrived');
    check(refreshSpinning(refresh) && status.subtitle.includes('Обновлено'),
        'Status or next click waited for the animation, or the animation ended too soon');
}
await waitFor(() => !refreshSpinning(refresh), 'Refresh icon never stopped');
check(refresh.sensitive && probes('daemon').length === 3 && probes('engine').length === 3,
    'Visual feedback affected the refresh button or repeated a probe');
refresh.emit('clicked');
await waitFor(() => refresh.sensitive, 'Fast status never arrived before close');
check(refreshSpinning(refresh), 'No visual feedback to clean up on close');
window.remove(view.page);
check(!refreshSpinning(refresh), 'Refresh icon still spinning after unmap');
window.close();
''')

    def test_diagnostics_refresh_respects_reduced_motion(self):
        self.check_widget('''
const settings = Gtk.Settings.get_default();
settings.gtk_enable_animations = false;
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
check(!refreshSpinning(refresh), 'Initial check ignored disabled animations');
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
refresh.emit('clicked');
check(!refresh.sensitive && !refreshSpinning(refresh), 'Manual check ignored disabled animations');
await waitFor(() => refresh.sensitive, 'Refresh never finished with animations disabled');
check(!refreshSpinning(refresh) && status.subtitle.includes('Обновлено'),
    'Reduced motion hid the result or delayed the rotation');
settings.gtk_enable_animations = true;
refresh.emit('clicked');
check(refreshSpinning(refresh), 'Refresh icon did not resume animation after enabling it');
settings.gtk_enable_animations = false;
check(!refreshSpinning(refresh), 'Disabling animations did not stop the rotation');
await waitFor(() => refresh.sensitive, 'Refresh never finished after disabling animations');
check(!refreshSpinning(refresh) && status.subtitle.includes('Обновлено'),
    'Rotation resumed during a check with animations disabled');
window.close();
''')

    def test_diagnostics_refresh_reports_changed_status_and_failed_probes(self):
        self.check_widget('''
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
async function update() {
    refresh.emit('clicked');
    await waitFor(() => refresh.sensitive, 'Refresh never finished');
    return status.subtitle;
}
function labelContains(widget, text) {
    if (widget instanceof Gtk.Label && widget.get_text().includes(text)) return true;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling())
        if (labelContains(child, text)) return true;
    return false;
}
const engine = '<b>lay-ime-en</b> &';
fixture('daemon-exit', '3');
fixture('engine-response', engine);
let updated = await update();
check(updated.includes('Демон остановлен') && updated.includes('Обновлено') &&
    labelContains(status, engine), 'Changed status was not rendered as plain text: ' + updated);
fixture('daemon-exit', '4');
updated = await update();
check(updated.includes('Состояние демона неизвестно') && labelContains(status, engine) &&
    updated.includes('Ошибка проверки') && !updated.includes('Обновлено'), updated);
fixture('daemon-exit', '0');
fixture('engine-exit', '1');
updated = await update();
check(updated.includes('Демон работает') && updated.includes('Движок IBus неизвестен') &&
    !labelContains(status, engine) && updated.includes('Ошибка проверки') &&
    !updated.includes('Обновлено'), updated);
window.close();
''')

    def test_td615_diagnostics_rechecks_after_a_completed_probe_and_remap(self):
        self.check_widget('''
const window = showPreferences();
const status = row('Состояние служб');
await waitFor(() => status.activatable_widget.sensitive, 'Initial status never arrived');
check(status.subtitle.includes('lay-ime-ru'), status.subtitle);
window.remove(view.page);
window.close();
fixture('engine-response', 'lay-ime-en');
fixture('daemon-exit', '3');
const reopened = showPreferences(view);
await waitFor(() => status.subtitle.includes('lay-ime-en') && status.activatable_widget.sensitive,
    'A previously completed status was kept after reopening');
check(status.subtitle.includes('Демон остановлен') && !status.subtitle.includes('Обновлено') &&
    probes('engine').length === 2 && probes('daemon').length === 2, status.subtitle);
reopened.close();
''')

    def test_diagnostics_close_and_reopen_while_refresh_is_pending(self):
        for reuse_page in (False, True):
            with self.subTest(reuse_page=reuse_page):
                self.check_widget('''
const reusePage = REUSE_PAGE;
const window = showPreferences();
const status = row('Состояние служб');
const refresh = status.activatable_widget;
await waitFor(() => refresh.sensitive, 'Initial status never arrived');
fixture('hung-engine', 'yes');
refresh.emit('clicked');
await waitFor(() => probes('engine').length === 2, 'Old refresh never started');
const pending = status.subtitle;
window.remove(view.page);
window.close();
home.get_child('hung-engine').delete(null);
fixture('engine-response', 'lay-ime-en');
const reopenedView = reusePage ? view : new LaySettingsView();
const reopened = showPreferences(reopenedView);
const newStatus = row('Состояние служб', reopenedView);
await waitFor(() => newStatus.activatable_widget.sensitive, 'Reopened status never arrived');
const current = newStatus.subtitle;
check(current.includes('lay-ime-en') && !current.includes('Обновлено'), current);
await delay(1_300);
check((reusePage || status.subtitle === pending) && newStatus.subtitle === current &&
    probes('engine').length === 3 && probes('daemon').length === 3,
    'Old refresh changed a closed or reopened page or retriggered the probes');
reopened.close();
'''.replace('REUSE_PAGE', json.dumps(reuse_page)))

    def test_td613_recent_action_limit_counts_valid_objects(self):
        support = (ROOT / 'extension/lay@radislabus-star.github.io/tray_support.js').as_uri()
        self.check_widget('''
const {loadRecentActions} = await import(SUPPORT);
const actions = Gio.File.new_for_path(GLib.get_home_dir() + '/.local/share/lay/recent_actions.jsonl');
actions.get_parent().make_directory_with_parents(null);
const records = new TextEncoder().encode('{"n":1}\\n{"n":2}\\n[1]\\ntrue\\n{"partial":"');
actions.replace_contents(new Uint8Array([...records, 0xD0]), null, false,
    Gio.FileCreateFlags.NONE, null);
check(JSON.stringify(loadRecentActions(2)) === '[{"n":2},{"n":1}]',
    'Invalid tail must not hide valid recent actions');
check(loadRecentActions(0).length === 0, 'A zero limit must display no actions');
'''.replace('SUPPORT', json.dumps(support)))

    def test_enable_force_keys_persists_two_distinct_keys(self):
        self.check_widget('''
row('Отдельные клавиши RU / EN').activatable_widget.active = true;
const cfg = read();
check(cfg.force_layout_hotkeys && cfg.force_ru_key === 'single-ralt' &&
    cfg.force_en_key === 'single-rctrl', 'Invalid pair on disk');
''', before='{"force_ru_key":"single-ralt","force_layout_hotkeys":false}')

    def test_tray_recovers_from_failed_mode_and_toggle_without_replaying_them(self):
        # Use the actual indicator methods and settings writer without GNOME Shell.
        extension = ROOT / 'extension/lay@radislabus-star.github.io'
        source = (extension / 'lay-impl.js').read_text()
        start = source.index('class LayIndicator extends PanelMenu.Button {')
        indicator = source[start:source.index('\n});', start)] + '\n}'
        self.check_widget('''
import * as support from SUPPORT;
const {loadConfig, normalizeConfig, saveConfig, saveSettingsChanges} = support;
const PanelMenu = {Button: class {}};
const persistentSwitchItem = () => ({
    connect(name, cb) { this.toggle = state => { this.state = state; cb(this, state); }; },
    setToggleState(state) { this.state = state; },
});
let actions = 0;
const applyInputChannel = () => actions++;
const restartDaemon = () => actions++;
'''.replace('SUPPORT', json.dumps((extension / 'tray_support.js').as_uri())) + indicator + '''
const tray = new LayIndicator();
tray._cfg = loadConfig();
tray._configSwitches = new Map();
let notices = 0;
tray._notify = () => notices++;
tray._scheduleStatusRefreshes = () => {};
const item = tray._quickSwitchItem('test', 'auto_replace', true);
const replace = text => file.replace_contents(new TextEncoder().encode(text), null,
    false, Gio.FileCreateFlags.NONE, null);
replace('{bad');
item.toggle(true);
tray._setInputMode('ime');
check(notices === 2 && actions === 0 && !item.state && !tray._cfg.auto_replace &&
    tray._cfg.text_backend === 'uinput', 'Failed tray write changed state');
replace('{"revision":42,"auto_replace":false,"text_backend":"auto"}');
tray._quickSwitchItem('test', 'typing_assist', true).toggle(true);
const cfg = read();
check(actions === 1 && cfg.typing_assist && !cfg.auto_replace &&
    cfg.text_backend === 'auto' && cfg.revision === 42, 'Failed settings replayed');
''', before='{"revision":21}')


    def test_real_widgets_save_to_runtime_config_and_keep_default_config(self):
        with tempfile.TemporaryDirectory(prefix='lay-settings-ui-') as directory:
            home = Path(directory)
            default = home / '.config/lay/config.json'
            default.parent.mkdir(parents=True)
            default.write_text('{"preserve": "default"}\n')
            selected = home / 'session/config.json'
            selected.parent.mkdir()
            selected.write_text('{"preserve": "session", "tap_max_ms": 200}\n')
            fake = home / '.local/bin'
            fake.mkdir(parents=True)
            for name in ('systemctl', 'ibus', 'lay-runtime-control'):
                path = fake / name
                path.write_text('#!/bin/sh\nexit 0\n')
                path.chmod(0o755)
            script = home / 'check.mjs'
            script.write_text('''
import Adw from 'gi://Adw';
import Gtk from 'gi://Gtk';
import Gio from 'gi://Gio';
const {APP_VERSION} = await import(MODULE.replace('settings_view.js', 'tray_support.js'));
import {LaySettingsView} from MODULE;
Adw.init();
const view = new LaySettingsView();
function find(widget, matches) {
    if (matches(widget)) return widget;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling()) {
        const found = find(child, matches);
        if (found) return found;
    }
    return null;
}
function row(title) {
    const found = find(view.page, widget => widget instanceof Adw.ActionRow && widget.title === title);
    if (!found) throw new Error('Missing setting: ' + title);
    return found;
}
// The launcher and GNOME preferences share this widget tree. Check every
// exposed row, including commands hidden below the initial viewport.
function visit(widget) {
    if (widget instanceof Gtk.Image && widget.has_css_class('lay-glyph')) {
        const file = widget.gicon.get_file();
        if (!file.query_exists(null)) throw Error('Missing artwork: ' + file.get_basename());
        return 1;
    }
    let count = 0;
    for (let c = widget.get_first_child(); c; c = c.get_next_sibling()) count += visit(c);
    if (widget instanceof Adw.ActionRow && count < 1)
        throw Error('Missing row icon: ' + widget.title);
    if (widget.has_css_class('lay-command') && (!count || !widget.tooltip_text))
        throw Error('Unlabelled command');
    return count;
}
if (visit(view.page) < 20) throw Error('Unexpected artwork inventory');
// Keep the neighboring log and project buttons routed through their commands.
const events = [];
const spawn = Gio.Subprocess.new;
const launch = Gio.AppInfo.launch_default_for_uri;
try {
    Gio.Subprocess.new = argv => {
        events.push(argv.join(' '));
        return spawn(['/bin/true'], Gio.SubprocessFlags.STDOUT_PIPE);
    };
    Gio.AppInfo.launch_default_for_uri = uri => { events.push(uri); return true; };
    for (const [title, expected] of [['Журнал Lay', 'open-logs'],
        ['Lay ' + APP_VERSION, 'https://github.com/radislabus-star/lay-public']]) {
        events.length = 0;
        const button = row(title).activatable_widget;
        if (!(button instanceof Gtk.Button)) throw Error(title);
        button.emit('clicked');
        if (!events.some(cmd => cmd.endsWith(expected))) throw Error(title + ' disconnected');
    }
} finally {
    Gio.Subprocess.new = spawn;
    Gio.AppInfo.launch_default_for_uri = launch;
}
const learn = row('Запоминать ручные правки').activatable_widget;
if (!(learn instanceof Gtk.Switch)) throw new Error('No learning switch');
learn.active = true;
row('Подробный журнал действий').activatable_widget.active = true;
const ru = row('Русский');
const en = row('Английский');
if (ru.sensitive || en.sensitive) throw new Error('Force keys initially enabled');
const force = row('Отдельные клавиши RU / EN').activatable_widget;
force.active = true;
if (!ru.sensitive || !en.sensitive) throw new Error('Force keys not enabled');
force.active = false;
if (ru.sensitive || en.sensitive) throw new Error('Force keys not disabled');
const timing = row('Длительность одиночной клавиши');
const increase = find(timing, widget => widget instanceof Gtk.Button && widget.label === '+');
if (!increase) throw new Error('No timing increase button');
for (let clicks = 0; clicks < 3; clicks++) increase.emit('clicked');
if (view.cfg.tap_max_ms !== 275) throw new Error('Timing not saved');
print(JSON.stringify({adwaita: Adw.get_major_version() + '.' + Adw.get_minor_version()}));
'''.replace('MODULE', json.dumps((ROOT / 'extension/lay@radislabus-star.github.io/settings_view.js').as_uri())))
            env = dict(os.environ, HOME=str(home), LAY_CONFIG_PATH=str(selected),
                       XDG_CURRENT_DESKTOP='KDE', PATH=str(fake) + os.pathsep + os.environ['PATH'])
            result = subprocess.run(['gjs', '-m', str(script)], env=env,
                                    text=True, capture_output=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('adwaita', json.loads(result.stdout.strip()))
            saved = json.loads(selected.read_text())
            self.assertEqual(saved['preserve'], 'session')
            self.assertTrue(saved['learning_log'])
            self.assertTrue(saved['debug_action_log'])
            self.assertTrue(saved['nanda_trace'])
            self.assertTrue(saved['nanda_trace_text'])
            self.assertFalse(saved['force_layout_hotkeys'])
            self.assertEqual(saved['tap_max_ms'], 275)
            self.assertEqual(default.read_text(), '{"preserve": "default"}\n')


if __name__ == '__main__':
    unittest.main()
