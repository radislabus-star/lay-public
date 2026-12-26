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

    def check_widget(self, body, *, before='{}', linked=False, hung=False, transient=False,
                     desktop=None, session_type=None):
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
check(readText(file) === original && runtimeActions().length === 0, 'Staging modified the runtime or config');

file.replace_contents(new TextEncoder().encode('{"text_backend":"auto","revision":42,"unknown":{"keep":true}}'),
    null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
apply.emit('clicked');
const cfg = read();
check(cfg.revision === 42 && cfg.unknown.keep && cfg.text_backend === 'auto', 'Lost external settings');
check(cfg.ime_bracket_candidates === true && !apply.sensitive, 'Square bracket compatibility was not saved');
const style = cfg.ime_hint_style;
check(style.mode === 'custom' && style.brackets === '[]' && style.light === '#132f48' &&
    style.dark === '#dce7ff' && style.background === '#fff1b3' && style.underline === true &&
    style.dark_theme === Adw.StyleManager.get_default().dark, 'Saved profile differs from the preview');
await waitFor(() => runtimeActions().length >= 1, 'No runtime restart');
check(runtimeActions().join(',') === 'restart', 'Unexpected runtime commands');

const reopened = new LaySettingsView();
check(row('Свой стиль', reopened).activatable_widget.active && !hintApply(reopened).sensitive &&
    hintWidget('lay-hint-word-light', reopened).label === own, 'Saved style was not restored');
row('Выделение', reopened).activatable_widget.active = true;
hintApply(reopened).emit('clicked');
const saved = read();
check(saved.ime_hint_style.mode === 'contrast' && saved.ime_bracket_candidates === false &&
    saved.ime_hint_style.dark === style.dark && saved.ime_hint_style.background === style.background,
    'Contrast did not clear the legacy switch or retain customization');
await waitFor(() => runtimeActions().length >= 2, 'No restart after second Apply');
check(runtimeActions().join(',') === 'restart,restart', 'Expected one restart per saved style');
''', before='{"text_backend":"auto","revision":1}', desktop='KDE')

    def test_hint_style_can_retry_a_rejected_save(self):
        self.check_widget(r'''
const apply = hintApply();
const error = hintWidget('lay-hint-error');
const viewWord = hintWidget('lay-hint-word-light');
row('Выделение').activatable_widget.active = true;
const staged = viewWord.label;
file.replace_contents(new TextEncoder().encode('{bad'), null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
check(error.visible && apply.sensitive && viewWord.label === staged, 'Failure discarded the preview or retry');
check(readText(file) === '{bad' && runtimeActions().length === 0, 'Rejected Apply wrote settings or restarted');
file.replace_contents(new TextEncoder().encode('{"keep":true}'), null, false, Gio.FileCreateFlags.NONE, null);
apply.emit('clicked');
check(read().keep && read().ime_hint_style.mode === 'contrast' && !error.visible && !apply.sensitive,
    'Retry did not commit the staged style');
await waitFor(() => runtimeActions().length >= 1, 'No restart after recovery');
check(runtimeActions().join(',') === 'restart', 'Rejected Apply reached the runtime');
''', desktop='GNOME')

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
