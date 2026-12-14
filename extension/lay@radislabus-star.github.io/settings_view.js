import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';
import GLib from 'gi://GLib';

import {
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
    loadConfig,
    openDiagnosticsLog,
    openUri,
    restartDaemon,
    saveSettingsChanges,
} from './tray_support.js';

function runStatusCommand(args) {
    try {
        const process = Gio.Subprocess.new(['/usr/bin/timeout', '-k', '0.2s', '1s', ...args],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
        const [, stdout] = process.communicate_utf8(null, null);
        return {code: process.get_if_exited() ? process.get_exit_status() : -1,
            text: process.get_successful() ? String(stdout ?? '').trim() : ''};
    } catch (e) {
        return {code: -1, text: ''};
    }
}

function runtimeStatus() {
    const controller = GLib.get_home_dir() + '/.local/bin/lay-runtime-control';
    const daemon = runStatusCommand([controller, 'daemon-is-active']);
    const engine = runStatusCommand(['ibus', 'engine']).text;
    const label = daemon.code === 0 ? 'Демон работает'
        : daemon.code === 3 ? 'Демон остановлен' : 'Состояние демона неизвестно';
    return engine ? `${label} · ${engine}` : label;
}

function addSuffixButton(row, label, iconName, callback) {
    const button = new Gtk.Button({
        icon_name: iconName,
        tooltip_text: label,
        valign: Gtk.Align.CENTER,
        css_classes: ['flat'],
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
            icon_name: 'input-keyboard-symbolic',
        });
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
            'Записывать решения, backend и NANDA trace',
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
        group.add(this.errorRow);
        group.add(this._comboRow(
            'Режим ввода',
            'Быстрый ввод или подсказки внутри строки',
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
            'Сколько независимых доказательств нужно для замены',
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
            'Отдельный компактный метод выбора русской или английской раскладки слова',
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
            'Форматировать IME-продолжение как [хвост]',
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
            'Двойной пробел меняет раскладку и оставляет оба пробела; другие сочетания также отменяют автозамену',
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
            'Лимит для одиночных Shift/Ctrl/Alt; Double Shift от удержания не зависит',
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
            'Менять только при неверном автоматическом определении среды',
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
            subtitle: runtimeStatus(),
        });
        addSuffixButton(statusRow, 'Обновить состояние', 'view-refresh-symbolic', () => {
            statusRow.subtitle = runtimeStatus();
        });
        group.add(statusRow);

        const logsRow = new Adw.ActionRow({
            title: 'Журнал Lay',
            subtitle: 'Последние сообщения daemon и онлайн-полей',
        });
        addSuffixButton(logsRow, 'Открыть журнал', 'utilities-terminal-symbolic', () => openDiagnosticsLog());
        group.add(logsRow);
        this.page.add(group);
    }

    _buildAboutGroup() {
        const group = new Adw.PreferencesGroup({title: 'О программе'});
        const row = new Adw.ActionRow({
            title: `Lay ${APP_VERSION}`,
            subtitle: `Версия от ${APP_RELEASE_DATE}`,
        });
        addSuffixButton(row, 'Открыть GitHub', 'web-browser-symbolic', () => openUri(APP_URL));
        group.add(row);
        this.page.add(group);
    }
}

export function createSettingsPage() {
    return new LaySettingsView().page;
}
