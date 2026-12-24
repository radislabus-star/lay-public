import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';
import GLib from 'gi://GLib';

import {
    APP_ICON_NAME,
    drawLayWave,
    APP_RELEASE_DATE,
    APP_URL,
    APP_VERSION,
    FORCE_KEY_OPTIONS,
    INPUT_MODE_OPTIONS,
    LAYOUT_BACKEND_OPTIONS,
    SAFETY_OPTIONS,
    TRIGGER_OPTIONS,
    applyInputChannel,
    isPlasmaDesktop,
    layIcon,
    loadConfig,
    openDiagnosticsLog,
    openUri,
    restartDaemon,
    saveSettingsChanges,
} from './tray_support.js';

const UNKNOWN_STATUS = {code: -1, text: ''};

function spawnStatusCommand(args) {
    return Gio.Subprocess.new(['/usr/bin/timeout', '-k', '0.2s', '1s', ...args],
        Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
}

function commandStatus(process, stdout) {
    return {
        code: process.get_if_exited() ? process.get_exit_status() : -1,
        text: process.get_successful() ? String(stdout ?? '').trim() : '',
    };
}

function runStatusCommand(args) {
    try {
        const process = spawnStatusCommand(args);
        const [, stdout] = process.communicate_utf8(null, null);
        return commandStatus(process, stdout);
    } catch (_e) {
        return UNKNOWN_STATUS;
    }
}

function runStatusCommandAsync(args) {
    return new Promise(resolve => {
        try {
            const process = spawnStatusCommand(args);
            process.communicate_utf8_async(null, null, (child, result) => {
                try {
                    const [, stdout] = child.communicate_utf8_finish(result);
                    resolve(commandStatus(child, stdout));
                } catch (_e) {
                    resolve(UNKNOWN_STATUS);
                }
            });
        } catch (_e) {
            resolve(UNKNOWN_STATUS);
        }
    });
}

async function runtimeStatus() {
    const controller = GLib.get_home_dir() + '/.local/bin/lay-runtime-control';
    const [daemon, engine] = await Promise.all([
        runStatusCommandAsync([controller, 'daemon-is-active']),
        runStatusCommandAsync(['ibus', 'engine']),
    ]);
    const label = daemon.code === 0 ? 'Демон работает'
        : daemon.code === 3 ? 'Демон остановлен' : 'Состояние демона неизвестно';
    return {
        text: `${label} · ${engine.text || 'Движок IBus неизвестен'}`,
        complete: (daemon.code === 0 || daemon.code === 3) && Boolean(engine.text),
    };
}

const ROW_ICONS = {
    text_backend: 'input', typing_assist: 'assist', auto_replace: 'replace',
    correction_safety: 'shield', auto_switch_layout: 'follow',
    fragment_layout_autoflip: 'fragments', learning_log: 'learn',
    ime_bracket_candidates: 'brackets', trigger: 'shortcut', undo_on_backspace: 'history',
    tap_max_ms: 'keyboard', shift_window_ms: 'history', force_ru_key: 'language',
    force_en_key: 'language', force_layout_hotkeys: 'keyboard', layout_backend: 'display', debug_action_log: 'log',
};

function glyph(name, size = 20) {
    return new Gtk.Image({
        gicon: layIcon(name), pixel_size: size, css_classes: ['lay-glyph'],
    });
}

const REFRESH_TURN_MS = 480;
const REFRESH_SPIN_CLASS = 'lay-refresh-spinning';
const REFRESH_MOTION_CSS = `
    @keyframes lay-settings-refresh-turn {
        from { -gtk-icon-transform: rotate(0deg); }
        to { -gtk-icon-transform: rotate(360deg); }
    }
    .lay-settings image.${REFRESH_SPIN_CLASS} {
        animation: lay-settings-refresh-turn ${REFRESH_TURN_MS}ms linear infinite;
    }
`;

// Scope every selector to this preferences page, including in the shared
// GNOME Extensions preferences process. Remove the provider on unmap.
function stylePage(page) {
    page.add_css_class('lay-settings');
    const provider = new Gtk.CssProvider();
    const manager = Adw.StyleManager.get_for_display(page.get_display());
    const setCss = css => {
        if (provider.load_from_string)
            provider.load_from_string(css);
        else
            provider.load_from_data(css, -1);
    };
    const apply = () => {
        if (manager.high_contrast) {
            setCss(REFRESH_MOTION_CSS);
            return;
        }
        const [paper, ink, accent, rule, hover, tile] = manager.dark
            ? ['#0a1d34', '#f1f6fd', '#8bfae1', '#476280', '#244b61', '#102944']
            : ['#f9f9f6', '#142339', '#214fde', '#b9c9db', '#dce7ff', '#ffffff'];
        setCss(`
            .lay-settings { background-color: ${paper}; color: ${ink}; }
            .lay-settings .lay-glyph, .lay-settings .heading { color: ${accent}; }
            .lay-settings .subtitle, .lay-settings .dim-label {
                color: ${manager.dark ? '#b6c7e0' : '#53657b'}; opacity: 1;
            }
            .lay-settings .lay-title { font-size: 1.65em; font-weight: 600; }
            .lay-settings .lay-version { font-size: 0.94em; font-weight: 500; }
            .lay-settings .boxed-list {
                background-color: ${tile}; color: ${ink}; border-radius: 14px;
                box-shadow: 0 0 0 1px alpha(${rule}, .7);
            }
            .lay-settings .boxed-list > row:hover { background-color: alpha(${hover}, .7); }
            .lay-settings switch:checked { background-color: ${accent}; }
            .lay-settings switch:checked slider { background: ${tile}; }
            .lay-settings .lay-command { background-color: ${hover}; border-radius: 10px; }
            .lay-settings .lay-command:hover { background-color: alpha(${accent}, .22); }
            ${REFRESH_MOTION_CSS}
        `);
    };
    let subscriptions = [];
    page.connect('map', () => {
        apply();
        Gtk.StyleContext.add_provider_for_display(page.get_display(), provider,
            Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);
        subscriptions = ['notify::dark', 'notify::high-contrast'].map(s => manager.connect(s, apply));
    });
    page.connect('unmap', () => {
        subscriptions.forEach(id => manager.disconnect(id));
        Gtk.StyleContext.remove_provider_for_display(page.get_display(), provider);
    });
}

function refreshIconMotion(page, icon) {
    const isGnome = /(^|:)gnome(:|$)/i.test(GLib.getenv('XDG_CURRENT_DESKTOP') ?? '');
    const reducedMotion = isGnome ? Gtk.ReducedMotion : null;
    let settings = null;
    let settingsChanged = [];
    let cleanupSource = 0;
    let keepSpinningUntil = 0;
    let turnProvider = null;
    let turnTick = 0;
    const cancelCleanup = () => {
        if (cleanupSource) {
            GLib.Source.remove(cleanupSource);
            cleanupSource = 0;
        }
    };
    const stop = () => {
        cancelCleanup();
        keepSpinningUntil = 0;
        if (turnTick) {
            icon.remove_tick_callback(turnTick);
            turnTick = 0;
        }
        if (turnProvider) {
            icon.get_style_context().remove_provider(turnProvider);
            turnProvider = null;
        }
        icon.remove_css_class(REFRESH_SPIN_CLASS);
    };
    page.connect('map', () => {
        settings = page.get_settings();
        settingsChanged = [settings.connect('notify::gtk-enable-animations', () => {
            if (!settings.gtk_enable_animations || turnTick)
                stop();
        })];
        if (reducedMotion) {
            settingsChanged.push(settings.connect('notify::gtk-interface-reduced-motion', () => {
                if (settings.gtk_interface_reduced_motion === reducedMotion.REDUCE || turnTick)
                    stop();
            }));
        }
    });
    page.connect('unmap', () => {
        settingsChanged.forEach(id => settings.disconnect(id));
        settings = null;
        stop();
    });
    return {
        start(manual) {
            cancelCleanup();
            const preference = reducedMotion && settings.gtk_interface_reduced_motion;
            if (reducedMotion && preference === reducedMotion.REDUCE) {
                stop();
                return;
            }
            if (!settings.gtk_enable_animations) {
                if (!manual || !reducedMotion || preference !== reducedMotion.NO_PREFERENCE)
                    return;
                // GTK disables CSS keyframes here, so set the icon angle for one turn.
                stop();
                turnProvider = new Gtk.CssProvider();
                icon.get_style_context().add_provider(turnProvider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);
                let startTime = null;
                turnTick = icon.add_tick_callback((_icon, clock) => {
                    const time = clock.get_frame_time();
                    startTime ??= time;
                    const progress = (time - startTime) / (REFRESH_TURN_MS * 1000);
                    if (progress >= 1) {
                        turnTick = 0;
                        stop();
                        return GLib.SOURCE_REMOVE;
                    }
                    turnProvider.load_from_string(`image { -gtk-icon-transform: rotate(${(360 * progress).toFixed(2)}deg); }`);
                    return GLib.SOURCE_CONTINUE;
                });
                return;
            }
            if (manual) {
                // Allow GTK a frame to start the animation even when the probes finish immediately.
                keepSpinningUntil = GLib.get_monotonic_time() + (REFRESH_TURN_MS + 40) * 1000;
            }
            icon.add_css_class(REFRESH_SPIN_CLASS);
        },
        finish() {
            if (turnTick)
                return;
            const remainingMs = Math.ceil((keepSpinningUntil - GLib.get_monotonic_time()) / 1000);
            if (remainingMs <= 0) {
                stop();
                return;
            }
            cleanupSource = GLib.timeout_add(GLib.PRIORITY_DEFAULT, remainingMs, () => {
                cleanupSource = 0;
                stop();
                return GLib.SOURCE_REMOVE;
            });
        },
    };
}

function brandHeader() {
    const group = new Adw.PreferencesGroup();
    const row = new Gtk.Box({spacing: 8, valign: Gtk.Align.CENTER});
    row.append(glyph('lay', 31));
    row.append(new Gtk.Label({label: 'Lay', css_classes: ['lay-title']}));
    const ribbon = new Gtk.DrawingArea({hexpand: true, height_request: 32, margin_start: 12, margin_end: 12});
    ribbon.add_css_class('lay-glyph');
    ribbon.set_draw_func((area, cr, w, h) => {
        const color = area.get_style_context().get_color();
        drawLayWave(cr, w, h, color.red, color.green, color.blue);
        cr.$dispose();
    });
    row.append(ribbon);
    row.append(new Gtk.Label({label: APP_VERSION, css_classes: ['lay-version']}));
    group.add(row);
    return group;
}

function addSuffixButton(row, label, iconName, callback) {
    const button = new Gtk.Button({
        child: glyph(iconName, 18),
        tooltip_text: label,
        valign: Gtk.Align.CENTER,
        css_classes: ['flat', 'lay-command'],
    });
    button.connect('clicked', callback);
    row.add_suffix(button);
    row.activatable_widget = button;
    return button;
}

export class LaySettingsView {
    constructor() {
        this.cfg = loadConfig();
        this.page = new Adw.PreferencesPage({
            title: 'Lay',
            icon_name: APP_ICON_NAME,
        });
        stylePage(this.page);
        this.page.add(brandHeader());
        this.saved = {...this.cfg};
        this._buildInputGroup();
        this._buildShortcutsGroup();
        this._buildCompatibilityGroup();
        this._buildDiagnosticsGroup();
        this._buildAboutGroup();
    }

    _save(key, {restart = false, channel = null} = {}) {
        const patch = {[key]: this.cfg[key]};
        if (key === 'text_backend')
            patch.nanda_precognition = this.cfg.nanda_precognition;
        if (key === 'debug_action_log') {
            patch.nanda_trace = this.cfg.nanda_trace;
            patch.nanda_trace_text = this.cfg.nanda_trace_text;
        }
        try {
            saveSettingsChanges(patch);
        } catch (e) {
            this.cfg = {...this.saved};
            this.errorRow.subtitle = e.message;
            this.errorRow.visible = true;
            return false;
        }
        this.saved = {...this.cfg};
        this.errorRow.visible = false;
        if (channel)
            applyInputChannel(channel);
        else if (restart)
            restartDaemon();
        return true;
    }

    _switchRow(title, subtitle, key, options = {}, onChanged = null) {
        const row = new Adw.ActionRow({title, subtitle});
        row.add_prefix(glyph(ROW_ICONS[key]));
        const toggle = new Gtk.Switch({
            active: !!this.cfg[key],
            valign: Gtk.Align.CENTER,
        });
        row.add_suffix(toggle);
        row.activatable_widget = toggle;
        toggle.connect('notify::active', () => {
            if (toggle.active === this.cfg[key])
                return;
            this.cfg[key] = toggle.active;
            onChanged?.(toggle.active);
            if (!this._save(key, options)) {
                toggle.active = this.cfg[key];
                onChanged?.(toggle.active);
            }
        });
        return row;
    }

    _debugLogRow() {
        return this._switchRow(
            'Подробный журнал действий',
            'Записывать решения и данные диагностики',
            'debug_action_log',
            {},
            active => {
                this.cfg.nanda_trace = active;
                this.cfg.nanda_trace_text = active;
            }
        );
    }

    _comboRow(title, subtitle, key, options, saveOptions = {}) {
        const model = Gtk.StringList.new(options.map(([, label]) => label));
        const row = new Adw.ComboRow({title, subtitle, model});
        row.add_prefix(glyph(ROW_ICONS[key]));
        const selected = Math.max(0, options.findIndex(([id]) => id === this.cfg[key]));
        row.selected = selected;
        if (key === 'text_backend' && isPlasmaDesktop()) {
            const controller = GLib.get_home_dir() + '/.local/bin/lay-runtime-control';
            const session = runStatusCommand([controller, 'session-kind']);
            if (session.text === 'xrdp' || session.code === 75) {
                row.subtitle = 'Временный сеанс XRDP задаёт режим ввода при входе';
                row.sensitive = false;
                return row;
            }
        }
        row.connect('notify::selected', () => {
            const id = options[row.selected]?.[0];
            if (!id || id === this.cfg[key])
                return;
            this.cfg[key] = id;
            if (key === 'text_backend')
                this.cfg.nanda_precognition = id === 'ime';
            if (!this._save(key, {...saveOptions, channel: key === 'text_backend' ? id : null}))
                row.selected = options.findIndex(([value]) => value === this.cfg[key]);
        });
        return row;
    }

    _timingRow(title, subtitle, key, minimum, maximum, step) {
        const row = new Adw.ActionRow({title, subtitle});
        row.add_prefix(glyph(ROW_ICONS[key]));
        const spin = Gtk.SpinButton.new_with_range(minimum, maximum, step);
        spin.valign = Gtk.Align.CENTER;
        spin.numeric = true;
        spin.value = this.cfg[key];
        row.add_suffix(spin);
        row.activatable_widget = spin;
        spin.connect('value-changed', () => {
            const value = Math.round(spin.value);
            if (value === this.cfg[key])
                return;
            this.cfg[key] = value;
            if (!this._save(key, {restart: true}))
                spin.value = this.cfg[key];
        });
        return row;
    }

    _buildInputGroup() {
        const group = new Adw.PreferencesGroup({
            title: 'Ввод',
            description: 'Подсказки и автоматические исправления.',
        });
        this.errorRow = new Adw.ActionRow({
            title: 'Параметр не сохранён', visible: false, use_markup: false,
        });
        this.errorRow.add_prefix(glyph('info'));
        group.add(this.errorRow);
        group.add(this._comboRow(
            'Режим ввода',
            'Быстрый ввод или подсказки в строке',
            'text_backend',
            INPUT_MODE_OPTIONS
        ));
        group.add(this._switchRow(
            'Помощь при наборе',
            'Предлагать продолжения и исправления во время ввода',
            'typing_assist',
            {restart: true}
        ));
        group.add(this._switchRow(
            'Автозамена',
            'Применять доказанные исправления после пробела',
            'auto_replace',
            {restart: true}
        ));
        group.add(this._comboRow(
            'Осторожность',
            'Сколько подтверждений нужно для замены',
            'correction_safety',
            SAFETY_OPTIONS,
            {restart: true}
        ));
        group.add(this._switchRow(
            'Следовать языку исправления',
            'Оставлять раскладку исправленного текста активной',
            'auto_switch_layout',
            {restart: true}
        ));
        group.add(this._switchRow(
            'Автопереворот по фрагментам',
            'Менять раскладку по мере набора букв',
            'fragment_layout_autoflip',
            {restart: true}
        ));
        group.add(this._switchRow(
            'Запоминать ручные правки',
            'Использовать принятые и отклонённые варианты для локального обучения',
            'learning_log'
        ));
        group.add(this._switchRow(
            'Показывать хвост в скобках',
            'Например, при[вет]',
            'ime_bracket_candidates',
            {restart: true}
        ));
        this.page.add(group);
    }

    _buildShortcutsGroup() {
        const group = new Adw.PreferencesGroup({
            title: 'Клавиши',
            description: 'Ручное исправление и прямой выбор языка.',
        });
        group.add(this._comboRow(
            'Исправить последнее слово',
            'Двойной пробел оставляет пробелы. Другие сочетания также отменяют автозамену',
            'trigger',
            TRIGGER_OPTIONS,
            {restart: true}
        ));
        group.add(this._switchRow(
            'Отмена автозамены по Backspace',
            'Возвращать исходный текст после автозамены в режиме IME',
            'undo_on_backspace',
            {restart: true}
        ));
        group.add(this._timingRow(
            'Длительность одиночной клавиши',
            'Для Shift, Ctrl и Alt. На двойной Shift не влияет',
            'tap_max_ms',
            100,
            800,
            25
        ));
        group.add(this._timingRow(
            'Интервал двойного нажатия',
            'Максимальная пауза между двумя нажатиями, мс',
            'shift_window_ms',
            150,
            1000,
            25
        ));
        const ruKey = this._comboRow('Русский', '', 'force_ru_key', FORCE_KEY_OPTIONS, {restart: true});
        const enKey = this._comboRow('Английский', '', 'force_en_key', FORCE_KEY_OPTIONS, {restart: true});
        const syncSensitivity = () => {
            ruKey.sensitive = !!this.cfg.force_layout_hotkeys;
            enKey.sensitive = !!this.cfg.force_layout_hotkeys;
        };
        const forceSwitch = this._switchRow(
            'Отдельные клавиши RU / EN',
            'Включить прямое переключение на русский и английский',
            'force_layout_hotkeys',
            {restart: true},
            syncSensitivity
        );
        syncSensitivity();
        group.add(forceSwitch);
        group.add(ruKey);
        group.add(enKey);
        this.page.add(group);
    }

    _buildCompatibilityGroup() {
        const group = new Adw.PreferencesGroup({
            title: 'Совместимость',
            description: 'Обычно эти параметры определяются автоматически.',
        });
        group.add(this._comboRow(
            'Среда переключения раскладки',
            'Оставьте автовыбор, если раскладка меняется',
            'layout_backend',
            LAYOUT_BACKEND_OPTIONS,
            {restart: true}
        ));
        this.page.add(group);
    }

    _buildDiagnosticsGroup() {
        const group = new Adw.PreferencesGroup({
            title: 'Диагностика',
            description: 'Включайте журнал только на время разбора проблемы.',
        });
        group.add(this._debugLogRow());

        const statusRow = new Adw.ActionRow({
            title: 'Состояние служб',
            subtitle: 'Проверяем состояние…',
            use_markup: false,
        });
        statusRow.add_prefix(glyph('diagnostics'));
        let mapToken = null;
        let checking = false;
        let previousSecond = null;
        let checksThisSecond = 0;
        const refreshStatus = async (manual) => {
            if (checking || !mapToken)
                return;
            const startedOn = mapToken;
            checking = true;
            refreshButton.sensitive = false;
            statusRow.subtitle = 'Проверяем состояние…';
            motion.start(manual);
            const {text, complete} = await runtimeStatus();
            if (mapToken !== startedOn) {
                checking = false;
                if (mapToken)
                    refreshStatus(false);
                return;
            }
            if (manual) {
                const now = GLib.DateTime.new_now_local();
                const second = now.to_unix();
                checksThisSecond = second === previousSecond ? checksThisSecond + 1 : 1;
                previousSecond = second;
                const repeat = checksThisSecond > 1 ? ` (×${checksThisSecond})` : '';
                const result = complete ? 'Обновлено' : 'Ошибка проверки';
                statusRow.subtitle = `${text} · ${result} ${now.format('%H:%M:%S')}${repeat}`;
            } else {
                statusRow.subtitle = text;
            }
            motion.finish();
            checking = false;
            refreshButton.sensitive = true;
        };
        const refreshButton = addSuffixButton(statusRow, 'Обновить состояние', 'refresh',
            () => refreshStatus(true));
        const motion = refreshIconMotion(this.page, refreshButton.get_child());
        refreshButton.sensitive = false;
        this.page.connect('map', () => {
            mapToken = {};
            if (!refreshButton.sensitive)
                refreshStatus(false);
        });
        this.page.connect('unmap', () => {
            mapToken = null;
        });
        group.add(statusRow);

        const logsRow = new Adw.ActionRow({
            title: 'Журнал Lay',
            subtitle: 'Последние сообщения служб Lay',
        });
        logsRow.add_prefix(glyph('log'));
        addSuffixButton(logsRow, 'Открыть журнал', 'right', () => openDiagnosticsLog());
        group.add(logsRow);
        this.page.add(group);
    }

    _buildAboutGroup() {
        const group = new Adw.PreferencesGroup({title: 'О программе'});
        const row = new Adw.ActionRow({
            title: `Lay ${APP_VERSION}`,
            subtitle: `Версия от ${APP_RELEASE_DATE}`,
        });
        row.add_prefix(glyph('lay'));
        addSuffixButton(row, 'Открыть GitHub', 'link', () => openUri(APP_URL));
        group.add(row);
        this.page.add(group);
    }
}

export function createSettingsPage() {
    return new LaySettingsView().page;
}
