#!/usr/bin/env python3
"""Exercise the real shared GTK settings with an isolated config and commands."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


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
            # The private bus also needs its own portal and VFS sockets.
            env = dict(os.environ, HOME=directory, XDG_RUNTIME_DIR=directory,
                       XDG_CURRENT_DESKTOP='KDE',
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
XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_DESKTOP=gnome DESKTOP_SESSION=gnome open_settings old default
open_settings old default
open_settings c1 default
open_settings c1 second
XDG_SESSION_ID=c1 LAY_CONFIG_PATH="$HOME/second.json" timeout 4 gjs -m "$module"
xdotool search --onlyvisible --all --pid "$child" --name '^Настройки Lay$'
"""
            # D-Bus helpers can outlive the private bus and inherit its output
            # descriptors. Wait for the process, without waiting for pipe EOF.
            with tempfile.TemporaryFile(mode='w+') as out, tempfile.TemporaryFile(mode='w+') as err:
                result = subprocess.run(['dbus-run-session', '--', 'bash', '-c', case, 'case', module],
                                        env=env, stdout=out, stderr=err, timeout=22)
                out.seek(0)
                err.seek(0)
                self.assertEqual(result.returncode, 0, err.read())
                self.assertRegex(out.read(), r'\A[1-9][0-9]*\n\Z')

    def check_widget(self, body, *, before='{}', linked=False, hung=False, transient=False):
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
            commands = {
                'systemctl': 'exit 1',
                'ibus': 'exec sleep 12' if hung else 'echo lay-ime-ru',
                'lay-runtime-control': 'if [ "$1" = daemon-is-active ]; then exit 0; fi\n'
                                       'echo "$*" >>"$HOME/actions"',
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
            script.write_text('''
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {LaySettingsView} from MODULE;
Adw.init();
const view = new LaySettingsView();
const file = Gio.File.new_for_path(GLib.getenv('LAY_CONFIG_PATH'));
function read() { return JSON.parse(new TextDecoder().decode(file.load_contents(null)[1])); }
function find(widget, title) {
    if (widget instanceof Adw.ActionRow && widget.title === title) return widget;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling()) {
        const found = find(child, title);
        if (found) return found;
    }
    return null;
}
function row(title) {
    const found = find(view.page, title);
    if (!found) throw new Error('Missing setting: ' + title);
    return found;
}
const learn = row('Запоминать ручные правки').activatable_widget;
function check(condition, message) { if (!condition) throw new Error(message); }
'''.replace('MODULE', json.dumps(module)) + body + '\nprint("verified");\n')
            env = dict(os.environ, HOME=str(home), LAY_CONFIG_PATH=str(selected),
                       PATH=str(fake) + os.pathsep + os.environ['PATH'])
            if transient:
                env['XDG_CURRENT_DESKTOP'] = 'KDE'
            try:
                result = subprocess.run(['gjs', '-m', str(script)], env=env, text=True,
                                        capture_output=True, timeout=5)
            except subprocess.TimeoutExpired:
                self.fail('Settings blocked on an unresponsive helper')
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(result.stdout.strip(), "verified")
            if linked:
                self.assertTrue(selected.is_symlink())
                self.assertEqual(original.read_text(), before)
            if before == '{bad' or linked:
                self.assertEqual(selected.read_text(), before)
                self.assertFalse((home / 'actions').exists())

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

    def test_bad_profile_is_preserved_and_switch_reverted(self):
        self.check_widget('''
const toggle = row('Автозамена').activatable_widget;
toggle.active = true;
check(!toggle.active && !view.cfg.auto_replace, 'False enabled state after failed write');
const mode = row('Режим ввода');
const initial = mode.selected;
mode.selected = 1 - initial;
check(mode.selected === initial, 'Rejected input mode still selected');
const spin = row('Длительность одиночной клавиши').activatable_widget;
spin.value = 300;
check(spin.value === 200, 'Rejected timing still selected');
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
const status = row('Состояние служб').subtitle;
check(status.includes('Демон работает') && status.includes('lay-ime-ru'), status);
''')

    def test_slow_engine_does_not_block_settings(self):
        self.check_widget("check(learn.sensitive, 'Settings not usable');", hung=True)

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
function findRow(widget, title) {
    if (widget instanceof Adw.ActionRow && widget.title === title)
        return widget;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling()) {
        const found = findRow(child, title);
        if (found) return found;
    }
    return null;
}
function row(title) {
    const found = findRow(view.page, title);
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
// Drive the three buttons against private command and URI witnesses.
const events = [];
const spawn = Gio.Subprocess.new;
const launch = Gio.AppInfo.launch_default_for_uri;
try {
    Gio.Subprocess.new = argv => {
        events.push(argv.join(' '));
        return spawn(['/bin/true'], Gio.SubprocessFlags.STDOUT_PIPE);
    };
    Gio.AppInfo.launch_default_for_uri = uri => { events.push(uri); return true; };
    for (const [title, expected] of [['Состояние служб', 'daemon-is-active'],
        ['Журнал Lay', 'open-logs'], ['Lay ' + APP_VERSION, 'https://github.com/radislabus-star/lay-public']]) {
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
const timing = row('Длительность одиночной клавиши').activatable_widget;
if (!(timing instanceof Gtk.SpinButton)) throw new Error('No timing control');
timing.value = 275;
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
