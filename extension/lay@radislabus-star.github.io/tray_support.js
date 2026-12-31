import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export const CONFIG_PATH = GLib.getenv('LAY_CONFIG_PATH')
    || GLib.get_home_dir() + '/.config/lay/config.json';
export const RECENT_ACTIONS_PATH = GLib.get_home_dir() + '/.local/share/lay/recent_actions.jsonl';
export const PROJECT_DIR = GLib.get_home_dir() + '/projects/lay';
export const APP_VERSION = '1.0.187';
export const APP_RELEASE_DATE = '2026-12-31';
export const APP_URL = 'https://github.com/radislabus-star/lay-public';
export const APP_ICON_NAME = 'io.github.radislabus_star.LaySettings';
export const PANEL_ICON_SIZE = 18;
export const MENU_WIDTH = 358;
export const COMPACT_SUBTITLE_STYLE = 'font-weight:normal; font-size:88%; opacity:215;';

export const IME_HINT_BRACKETS = Object.freeze(['[]', '‹›', '()', '{}', '']);
export const IME_HINT_STYLE_DEFAULTS = Object.freeze({
    brackets: '‹›', light: '#214fde', dark: '#8bfae1', background: null, underline: false,
});

function isHintColor(value) {
    return typeof value === 'string' && value.length === 7 && /^#[\da-f]{6}$/i.test(value);
}

export function normalizeImeHintStyle(value) {
    if (!value || typeof value !== 'object' || Array.isArray(value) ||
        !['brackets', 'contrast', 'custom'].includes(value.mode))
        return null;

    const {mode, brackets, light, dark, background, underline, dark_theme} = {
        ...IME_HINT_STYLE_DEFAULTS, ...value,
    };
    if (!IME_HINT_BRACKETS.includes(brackets) || !isHintColor(light) || !isHintColor(dark) ||
        (background !== null && !isHintColor(background)) || typeof underline !== 'boolean' ||
        (dark_theme !== undefined && typeof dark_theme !== 'boolean'))
        return null;

    const style = {mode, brackets, light, dark, background, underline};
    if (dark_theme !== undefined)
        style.dark_theme = dark_theme;
    return style;
}

// Shell stages its JS modules in a fresh cache directory on every enable.
// Preferences are also launched directly from the installed extension.
let artwork = Gio.File.new_for_uri(import.meta.url).get_parent().get_child('icons');

export function useExtensionArtwork(directory) {
    artwork = directory.get_child('icons');
}

export function layIcon(name) {
    return Gio.FileIcon.new(artwork.get_child(`lay-${name}-symbolic.svg`));
}

export function drawLayWave(cr, w, h, red, green, blue) {
    cr.setSourceRGBA(red, green, blue, 0.52);
    cr.setLineWidth(0.7);
    for (let i = 0; i < 7; i++) {
        cr.moveTo(0, h * (0.15 + i * 0.081));
        cr.curveTo(w * 0.33, h * (1.75 - 0.105 * i),
            w * 0.65, h * (-0.64 + 0.17 * i), w, h * (0.89 - 0.105 * i));
        cr.stroke();
    }
}

export function importImeHintStyle(implementationUri) {
    const target = Gio.File.new_for_uri(implementationUri).get_parent().get_child('ime_hint_style.js');
    if (!target.query_exists(null)) {
        const installed = Gio.File.new_for_path(GLib.get_home_dir()
            + '/.local/share/gnome-shell/extensions/lay@radislabus-star.github.io/ime_hint_style.js');
        installed.copy(target, Gio.FileCopyFlags.NONE, null, null);
    }
    // The per-enable implementation directory also gives this module a fresh URI.
    return import(target.get_uri());
}

export async function importVoiceIndicator(implementationUri) {
    const directory = Gio.File.new_for_uri(implementationUri).get_parent();
    const installed = Gio.File.new_for_path(GLib.get_home_dir()
        + '/.local/share/gnome-shell/extensions/lay@radislabus-star.github.io');
    const staged = [];
    try {
        for (const name of ['voice_state.js', 'voice_indicator.js']) {
            const target = directory.get_child(name);
            if (!target.query_exists(null)) {
                installed.get_child(name).copy(target, Gio.FileCopyFlags.NONE, null, null);
                staged.push(target);
            }
        }
        return await import(directory.get_child('voice_indicator.js').get_uri());
    } finally {
        // The cached loader only removes the files it staged itself.
        for (const file of staged) {
            try { file.delete(null); } catch { /* a concurrent loader disable may remove the staging directory */ }
        }
    }
}

export const INPUT_MODE_OPTIONS = [
    ['uinput', 'Быстрый ввод'],
    ['ime', 'IME-подсказки'],
];
export const SAFETY_OPTIONS = [
    ['strict', 'Осторожно'],
    ['normal', 'Норма'],
    ['experimental', 'Смелее'],
];
export const TRIGGER_OPTIONS = [
    ['double-lshift', 'Двойной Shift'],
    ['double-space', 'Двойной пробел'],
    ['double-ctrl', 'Двойной Ctrl'],
    ['double-alt', 'Двойной Alt'],
    ['caps-lock', 'CapsLock'],
    ['single-rshift', 'Правый Shift'],
    ['single-rctrl', 'Правый Ctrl'],
    ['single-ralt', 'Правый Alt'],
    ['single-pause', 'Pause'],
];
export const FORCE_KEY_OPTIONS = [
    ['single-rctrl', 'Правый Ctrl'],
    ['single-ralt', 'Правый Alt'],
    ['single-rshift', 'Правый Shift'],
    ['single-pause', 'Pause'],
    ['caps-lock', 'CapsLock'],
];
export const VOICE_TRIGGER_OPTIONS = [
    ['double-ctrl', 'Двойной левый Ctrl'],
    ['double-alt', 'Двойной левый Alt'],
    ['none', 'Только кнопка на панели'],
];
export const LAYOUT_BACKEND_OPTIONS = [
    ['auto', 'Автоматически'],
    ['gnome', 'GNOME'],
    ['kde', 'KDE / Plasma'],
    ['x11', 'X11'],
    ['niri', 'Niri'],
];

const DEFAULTS = {
    layout_backend: 'auto',
    text_backend: 'uinput',
    trigger: 'double-lshift',
    undo_on_backspace: false,
    force_layout_hotkeys: false,
    force_ru_key: 'single-rctrl',
    force_en_key: 'single-ralt',
    tap_max_ms: 200,
    shift_window_ms: 250,
    auto_replace: false,
    typing_assist: false,
    correction_safety: 'normal',
    auto_switch_layout: true,
    fragment_layout_autoflip: false,
    debug_action_log: false,
    learning_log: false,
    nanda_trace: false,
    nanda_trace_text: false,
    nanda_precognition: false,
    ime_bracket_candidates: false,
    voice_enabled: false,
    voice_trigger: 'double-ctrl',
    voice_language: 'ru',
};

function readConfigSnapshot() {
    try {
        const [, bytes, etag] = Gio.File.new_for_path(CONFIG_PATH).load_contents(null);
        const data = JSON.parse(new TextDecoder('utf-8', {fatal: true}).decode(bytes));
        if (!data || typeof data !== 'object' || Array.isArray(data))
            throw new Error('В файле настроек должен быть объект JSON');
        return {data, etag, bytes};
    } catch (e) {
        if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND))
            return {data: {}, etag: null, bytes: null};
        throw e;
    }
}

function readConfigObject() {
    return readConfigSnapshot().data;
}

export function normalizeChoice(value, options, fallback) {
    const allowed = options.map(([id]) => id);
    return allowed.includes(value) ? value : fallback;
}

function normalizeBoundedInteger(value, fallback, minimum, maximum) {
    const number = Number(value);
    if (!Number.isFinite(number))
        return fallback;
    return Math.min(maximum, Math.max(minimum, Math.round(number)));
}

export function normalizeConfig(input) {
    const cfg = {...DEFAULTS, ...(input ?? {})};
    cfg.undo_on_backspace = cfg.undo_on_backspace === true;
    cfg.ime_bracket_candidates = cfg.ime_bracket_candidates === true;
    cfg.voice_enabled = cfg.voice_enabled === true;
    cfg.voice_trigger = normalizeChoice(cfg.voice_trigger, VOICE_TRIGGER_OPTIONS, 'none');
    if (!['ru', 'en', 'uk'].includes(cfg.voice_language))
        cfg.voice_language = DEFAULTS.voice_language;
    // TextBackendPreference trims Unicode whitespace and compares ASCII spellings.
    // The menu groups the legacy Auto preference with IME.
    const textBackend = typeof cfg.text_backend === 'string'
        ? cfg.text_backend.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '')
        : '';
    cfg.text_backend = /^(ime|ibus|input-method|auto)$/i.test(textBackend) ? 'ime' : DEFAULTS.text_backend;
    cfg.layout_backend = normalizeChoice(cfg.layout_backend, LAYOUT_BACKEND_OPTIONS, DEFAULTS.layout_backend);
    cfg.trigger = normalizeChoice(cfg.trigger, TRIGGER_OPTIONS, DEFAULTS.trigger);
    cfg.correction_safety = normalizeChoice(cfg.correction_safety, SAFETY_OPTIONS, DEFAULTS.correction_safety);
    cfg.tap_max_ms = normalizeBoundedInteger(cfg.tap_max_ms, DEFAULTS.tap_max_ms, 100, 800);
    cfg.shift_window_ms = normalizeBoundedInteger(
        cfg.shift_window_ms, DEFAULTS.shift_window_ms, 150, 1000);

    cfg.force_ru_key = normalizeChoice(cfg.force_ru_key, FORCE_KEY_OPTIONS, DEFAULTS.force_ru_key);
    cfg.force_en_key = normalizeChoice(cfg.force_en_key, FORCE_KEY_OPTIONS, DEFAULTS.force_en_key);
    if (cfg.force_en_key === cfg.force_ru_key)
        cfg.force_en_key = cfg.force_ru_key === DEFAULTS.force_en_key ? DEFAULTS.force_ru_key : DEFAULTS.force_en_key;

    for (const key of [
        'force_layout_hotkeys',
        'auto_replace',
        'typing_assist',
        'auto_switch_layout',
        'fragment_layout_autoflip',
        'debug_action_log',
        'learning_log',
        'nanda_trace',
        'nanda_trace_text',
        'nanda_precognition',
    ])
        cfg[key] = !!cfg[key];
    return cfg;
}

export function loadConfig() {
    try {
        return normalizeConfig(readConfigObject());
    } catch (e) {
        // Keep the UI accessible, but never use a failed read as a write base.
        return normalizeConfig({});
    }
}

export function watchVoiceSettings(onChanged) {
    const signature = () => {
        const {voice_enabled, voice_language, voice_trigger} = loadConfig();
        return JSON.stringify([voice_enabled, voice_language, voice_trigger]);
    };
    try {
        const file = Gio.File.new_for_path(CONFIG_PATH);
        const monitor = file.monitor_file(Gio.FileMonitorFlags.WATCH_MOVES, null);
        monitor.set_rate_limit(0);
        let previous = signature();
        const signal = monitor.connect('changed', () => {
            const current = signature();
            if (previous !== current) {
                previous = current;
                onChanged();
            }
        });
        return () => {
            monitor.disconnect(signal);
            monitor.cancel();
        };
    } catch {
        // Settings written by the dialog also notify the running Shell directly.
        return null;
    }
}

export function notifyVoiceSettingsChanged() {
    try {
        Gio.DBus.session.call('org.gnome.Shell', '/io/github/radislabus_star/LayDaemon',
            'io.github.radislabus_star.LayDaemon', 'VoiceSettingsChangedV1', null,
            new GLib.VariantType('()'), Gio.DBusCallFlags.NO_AUTO_START, 1000, null,
            (connection, result) => {
                try { connection.call_finish(result); } catch { /* settings are already saved */ }
            });
    } catch { /* the Shell may be absent from this session */ }
}

export function saveConfig(cfg) {
    const merged = normalizeConfig({...readConfigObject(), ...cfg});
    writeConfig(merged);
}

function writeConfig(merged, etag) {
    const bytes = new TextEncoder().encode(JSON.stringify(merged, null, 2) + '\n');
    const file = Gio.File.new_for_path(CONFIG_PATH);
    if (file.query_file_type(Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null) === Gio.FileType.SYMBOLIC_LINK)
        throw new Error('Путь настроек указывает на символическую ссылку');
    try {
        file.get_parent().make_directory_with_parents(null);
    } catch (e) {
        if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.EXISTS))
            throw e;
    }
    if (etag === null) {
        // This profile did not exist when the editor read it. Never overwrite
        // a profile another window has created since that read.
        const first = file.get_parent().get_child('.lay-' + GLib.uuid_string_random());
        first.replace_contents(bytes, null, false, Gio.FileCreateFlags.PRIVATE, null);
        try {
            first.move(file, Gio.FileCopyFlags.NONE, null, null);
        } catch (e) {
            first.delete(null);
            throw e;
        }
    } else {
        file.replace_contents(bytes, etag ?? null, false, Gio.FileCreateFlags.REPLACE_DESTINATION, null);
    }
    return bytes;
}

function setImeHintStyle(config, value) {
    const style = normalizeImeHintStyle(value);
    if (!style)
        throw new Error('Проверьте параметры вида подсказки');
    config.ime_hint_style = style;
    config.ime_bracket_candidates = style.mode === 'brackets' ||
        (style.mode === 'custom' && style.brackets === '[]');
}

// A preferences window can outlive a tray edit. Apply only its changed control
// and dependent flags to the current raw profile, including legacy modes.
export function saveSettingsChanges(patch) {
    const {data, etag} = readConfigSnapshot();
    const merged = {...data, ...patch};
    if (Object.hasOwn(patch, 'ime_hint_style'))
        setImeHintStyle(merged, patch.ime_hint_style);
    if (patch.force_layout_hotkeys || patch.force_ru_key || patch.force_en_key) {
        const current = normalizeConfig(data);
        merged.force_ru_key = patch.force_ru_key ?? current.force_ru_key;
        merged.force_en_key = patch.force_en_key ?? current.force_en_key;
        if (merged.force_ru_key === merged.force_en_key)
            throw new Error('Выберите разные клавиши для русского и английского языков');
    }
    writeConfig(merged, etag);
    return merged;
}

function hintAppearanceIdentity(data) {
    return JSON.stringify([normalizeImeHintStyle(data.ime_hint_style), data.ime_bracket_candidates === true]);
}

function configDigest(bytes) {
    return GLib.compute_checksum_for_bytes(GLib.ChecksumType.SHA256, new GLib.Bytes(bytes));
}

export function saveHintAppearance(style) {
    const {data, etag} = readConfigSnapshot();
    const merged = {...data};
    if (style === null) {
        delete merged.ime_hint_style;
        if (Object.hasOwn(data, 'ime_bracket_candidates'))
            merged.ime_bracket_candidates = DEFAULTS.ime_bracket_candidates;
    } else if (style.themeFor) {
        // The user requested only the new fallback. Another window may have changed the style.
        if (hintAppearanceIdentity(data) !== hintAppearanceIdentity(style.themeFor))
            throw new Error('Вид изменён в другом окне. Откройте настройки заново.');
        merged.ime_hint_style = {...data.ime_hint_style, dark_theme: style.dark_theme};
    } else {
        setImeHintStyle(merged, style);
    }
    const appearance = hintAppearanceIdentity(merged);
    const changed = (style === null && Object.hasOwn(data, 'ime_hint_style')) ||
        data.ime_bracket_candidates !== merged.ime_bracket_candidates ||
        hintAppearanceIdentity(data) !== appearance;
    const digest = changed ? configDigest(writeConfig(merged, etag)) : null;
    return {data: merged, appearance, digest};
}

export function currentHintAppearanceDigest(appearance) {
    const {data, bytes} = readConfigSnapshot();
    return bytes && hintAppearanceIdentity(data) === appearance ? configDigest(bytes) : null;
}

export function refreshHintAppearance(digest) {
    const service = 'io.github.radislabus_star.LayIme';
    return new Promise((resolve, reject) => {
        Gio.DBus.session.call(service, '/io/github/radislabus_star/LayIme', service, 'RefreshHintAppearanceV1',
            new GLib.Variant('(s)', [digest]), new GLib.VariantType('(s)'), Gio.DBusCallFlags.NO_AUTO_START,
            1500, null, (connection, result) => {
                try {
                    resolve(connection.call_finish(result).deep_unpack()[0]);
                } catch (e) {
                    reject(e);
                }
            });
    });
}

export function loadRecentActions(limit = 5) {
    if (!Number.isSafeInteger(limit) || limit <= 0)
        return [];
    try {
        const [, bytes] = Gio.File.new_for_path(RECENT_ACTIONS_PATH).load_contents(null);
        const lines = new TextDecoder().decode(bytes).split('\n');
        const actions = [];
        for (let index = lines.length - 1; index >= 0 && actions.length < limit; index--) {
            if (!lines[index].trim())
                continue;
            try {
                const action = JSON.parse(lines[index]);
                if (action !== null && typeof action === 'object' && !Array.isArray(action))
                    actions.push(action);
            } catch (_) {
                // A partial or damaged record does not consume one of the visible entries.
            }
        }
        return actions;
    } catch (_) {
        return [];
    }
}

export function clearRecentActions() {
    return new Promise(resolve => {
        try {
            const lay = GLib.get_home_dir() + '/.local/lib/lay/bin/lay';
            const child = Gio.Subprocess.new([lay, '--clear-recent-actions'],
                Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
            child.wait_check_async(null, (process, result) => {
                try { resolve(process.wait_check_finish(result)); }
                catch (_) { resolve(false); }
            });
        } catch (_) {
            resolve(false);
        }
    });
}

export function summarizeRecentActions(actions) {
    if (actions.length === 0)
        return 'нет действий';
    const counts = new Map();
    let elapsed = 0;
    let undo = 0;
    for (const action of actions) {
        const kind = String(action.kind ?? 'action');
        counts.set(kind, (counts.get(kind) ?? 0) + 1);
        elapsed += Number(action.elapsed_ms ?? 0);
        if (action.undo_available)
            undo += 1;
    }
    const top = [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 3)
        .map(([kind, count]) => `${actionKindLabel(kind)}:${count}`).join(' · ');
    return `${actions.length} действий · среднее ${Math.round(elapsed / actions.length)}мс · undo ${undo} · ${top}`;
}

export function actionKindLabel(kind) {
    return {
        'layout-replay': 'Двойной Shift',
        'smart-text': 'Умная замена',
        'auto-replace': 'Автозамена',
        'typing-assist': 'Помощь',
        'enter-autocorrect': 'Enter',
        'layout-text-fallback': 'Резерв',
        'auto-undo': 'Откат',
    }[kind] ?? String(kind ?? 'action');
}

function runtimeControl(action, argument = null) {
    const args = [GLib.get_home_dir() + '/.local/bin/lay-runtime-control', action];
    if (argument)
        args.push(argument);
    try { return Gio.Subprocess.new(args, Gio.SubprocessFlags.NONE); } catch(e) {}
    return null;
}

export function fullRestart() {
    return runtimeControl('full-restart');
}

export function restartDaemon() {
    runtimeControl('restart');
}

export function startDaemon() {
    runtimeControl('start');
}

export function stopDaemon() {
    runtimeControl('stop');
}

export function applyInputChannel(channel) {
    if (['ime', 'uinput'].includes(channel))
        runtimeControl('channel', channel);
}

export function openUri(uri) {
    try {
        Gio.AppInfo.launch_default_for_uri(uri, null);
    } catch(e) {
        try { Gio.Subprocess.new(['xdg-open', uri], Gio.SubprocessFlags.NONE); } catch(_e) {}
    }
}

export function openPreferences() {
    const installed = `${GLib.get_home_dir()}/.local/share/gnome-shell/extensions/lay@radislabus-star.github.io/settings.js`;
    const project = `${PROJECT_DIR}/extension/lay@radislabus-star.github.io/settings.js`;
    const script = GLib.file_test(installed, GLib.FileTest.EXISTS) ? installed : project;
    try { Gio.Subprocess.new(['gjs', '-m', script], Gio.SubprocessFlags.NONE); } catch(e) {}
}

export function openDictationSettings(onError) {
    const script = GLib.get_home_dir()
        + '/.local/share/gnome-shell/extensions/lay@radislabus-star.github.io/dictation.js';
    try {
        const child = Gio.Subprocess.new(['gjs', '-m', script, '--settings'], Gio.SubprocessFlags.NONE);
        child.wait_check_async(null, (process, result) => {
            try { process.wait_check_finish(result); } catch { onError(); }
        });
    } catch {
        onError();
    }
}

export function openUpdateCheck(onError) {
    const updater = `${GLib.get_home_dir()}/.local/bin/lay-update`;
    try {
        if (!GLib.file_test(updater, GLib.FileTest.IS_EXECUTABLE))
            throw new Error('Не найден lay-update. Переустанови Lay.');
        const child = Gio.Subprocess.new([updater, '--menu'], Gio.SubprocessFlags.NONE);
        child.wait_check_async(null, (process, result) => {
            try { process.wait_check_finish(result); }
            catch (error) { onError('Не удалось выполнить обновление или открыть терминал. Запусти lay-update в терминале.'); }
        });
    } catch (error) {
        onError(error.message);
    }
}

export function openInputAccess(onError, imeSetup = false) {
    const command = `${GLib.get_home_dir()}/.local/bin/${imeSetup ? 'lay-ime-setup' : 'lay-input-access'}`;
    try {
        const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
        if (isPlasmaX11())
            launcher.setenv('GDK_BACKEND', 'x11', true);
        const child = launcher.spawnv(imeSetup ? [command, '--gui'] : [command]);
        child.wait_check_async(null, (process, result) => {
            try { process.wait_check_finish(result); }
            catch (error) { onError('Не удалось открыть диагностику Lay. Повтори установку Lay.'); }
        });
    } catch (error) { onError(error.message); }
}

export function autoUpdateControl(action, onDone, onError) {
    const updater = GLib.get_home_dir() + '/.local/bin/lay-update';
    try {
        const child = Gio.Subprocess.new(
            [updater, action],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE);
        child.communicate_utf8_async(null, null, (process, result) => {
            try {
                const [, stdout, stderr] = process.communicate_utf8_finish(result);
                if (!process.get_successful())
                    throw new Error(stderr.trim() || 'Не удалось изменить автообновление.');
                const state = stdout.trim();
                if (state !== 'enabled' && state !== 'disabled')
                    throw new Error('Не удалось прочитать состояние автообновления.');
                onDone(state === 'enabled');
            } catch (error) { onError(error.message); }
        });
    } catch (error) { onError(error.message); }
}

export function isPlasmaDesktop() {
    return ['XDG_CURRENT_DESKTOP', 'XDG_SESSION_DESKTOP', 'DESKTOP_SESSION']
        .some(key => /kde|plasma/i.test(GLib.getenv(key) || ''));
}

export function isPlasmaX11() {
    return isPlasmaDesktop() && GLib.getenv('XDG_SESSION_TYPE') === 'x11'
        && !!GLib.getenv('DISPLAY') && !GLib.getenv('WAYLAND_DISPLAY');
}

export function openDiagnosticsLog() {
    if (isPlasmaDesktop())
        return runtimeControl('open-logs') !== null;
    const command = 'journalctl --user -u lay-daemon.service -u lay-l3-online.service '
        + '-u lay-l2-online.service -n 250 --no-pager; '
        + 'printf "\\nНажми Enter, чтобы закрыть окно..."; read -r';
    for (const [binary, args] of [
        ['gnome-terminal', ['--', 'bash', '-lc', command]],
        ['kgx', ['--', 'bash', '-lc', command]],
        ['konsole', ['-e', 'bash', '-lc', command]],
        ['xterm', ['-e', 'bash', '-lc', command]],
    ]) {
        if (!GLib.find_program_in_path(binary))
            continue;
        try {
            Gio.Subprocess.new([binary, ...args], Gio.SubprocessFlags.NONE);
            return true;
        } catch(e) {}
    }
    return false;
}
