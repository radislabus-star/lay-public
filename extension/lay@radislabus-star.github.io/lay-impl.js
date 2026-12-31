/* lay-impl.js — реализация extension (меняется свободно, без logout)
 * Загружается через loader в extension.js с уникальным URL → нет кэша GJS.
 */

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {getIBusManager} from 'resource:///org/gnome/shell/misc/ibusManager.js';
import {getInputSourceManager} from 'resource:///org/gnome/shell/ui/status/keyboard.js';

import {
    LayDaemonService,
    activateLayoutId,
    currentLayoutKind,
    currentInputModeKind,
} from './dbus_service.js';
import {
    createRecentActionsMenu,
    populateRecentActionsMenu,
    refreshRecentActions,
} from './recent_actions_menu.js';

// ─── Tray support ──────────────────────────────────────────

import {
    layIcon,
    drawLayWave,
    useExtensionArtwork,
    APP_VERSION,
    COMPACT_SUBTITLE_STYLE,
    MENU_WIDTH,
    PANEL_ICON_SIZE,
    actionKindLabel,
    autoUpdateControl,
    importImeHintStyle,
    importVoiceIndicator,
    loadConfig,
    normalizeConfig,
    openDictationSettings,
    openPreferences,
    openUpdateCheck,
    openDiagnosticsLog,
    openInputAccess,
    applyInputChannel,
    fullRestart,
    restartDaemon,
    saveSettingsChanges,
    startDaemon,
    stopDaemon,
    watchVoiceSettings,
} from './tray_support.js';

// An already-loaded pre-1.0.92 entrypoint stages only the original four modules.
const {ImeHintStyle, InlineHintView} = await importImeHintStyle(import.meta.url);
const voiceModule = await importVoiceIndicator(import.meta.url).catch(error => {
    logError(error, 'Не удалось загрузить индикатор диктовки Lay');
    return null;
});

// Leave the native switch, its accessible label and its event target intact.
function withIcon(item, name) {
    item.insert_child_below(new St.Icon({
        gicon: layIcon(name),
        style_class: 'popup-menu-icon',
        y_align: Clutter.ActorAlign.CENTER,
    }), item.label);
    return item;
}

function persistentSwitchItem(label, active, icon) {
    const item = withIcon(new PopupMenu.PopupSwitchMenuItem(label, active), icon);
    item.activate = function() {
        this.toggle();
    };
    return item;
}

// ─── Tray Indicator ────────────────────────────────────────
// Уникальный GTypeName предотвращает ошибку "already registered"
// при повторном disable→enable в одной сессии.

const _uid = Date.now();

const LayIndicator = GObject.registerClass(
{GTypeName: `LayIndicator_${_uid}`},
class LayIndicator extends PanelMenu.Button {

    _init(service = null) {
        super._init(0.0, 'lay');
        this._service = service;
        this._cfg = normalizeConfig(loadConfig());

        this._panelBox = new St.BoxLayout({
            style_class: 'lay-panel',
        });
        this._panelIcon = new St.Icon({
            gicon: layIcon('lay'),
            icon_size: PANEL_ICON_SIZE,
            style_class: 'system-status-icon',
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._label = new St.Label({
            text: '--',
            y_align: Clutter.ActorAlign.CENTER,
            style_class: 'lay-layout',
        });
        this._panelBox.add_child(this._panelIcon);
        this._panelBox.add_child(this._label);
        this.add_child(this._panelBox);

        this._buildMenu();
        this.menu.connect('open-state-changed', (_menu, isOpen) => {
            if (isOpen) {
                this._cfg = normalizeConfig(loadConfig());
                this._refreshSelections();
                this._refreshStatus();
                this._refreshRecentActions();
                this._refreshAutoUpdate();
            }
        });

        this._mgr = getInputSourceManager();
        this._srcId = this._mgr.connect('current-source-changed', () => {
            this._refreshLayout();
        });
        this._refreshLayout();
    }

    _styleMenu() {
        this.menu.box.style = `min-width:${MENU_WIDTH}px;`;
        this.menu.box.add_style_class_name('lay-menu');
        // A Shell theme can be light even if applications prefer dark.
        this.menu.box.connect('notify::mapped', box => {
            box.remove_style_class_name('lay-light');
            box.remove_style_class_name('lay-dark');
            if (!box.mapped || St.Settings.get().high_contrast)
                return;
            const fg = box.get_theme_node().get_foreground_color();
            box.add_style_class_name(fg.red + fg.green + fg.blue < 384 ? 'lay-light' : 'lay-dark');
        });
    }

    _buildMenu() {
        this._styleMenu();
        this._statusRefreshIds = [];
        this._configSwitches = new Map();
        this._inputModeRows = new Map();

        this._statusItem = this._headerItem();
        this.menu.addMenuItem(this._statusItem);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        this.menu.addMenuItem(this._enabledSwitchItem());
        this.menu.addAction('Полный перезапуск Lay', () => this._fullRestart(), layIcon('restart'));
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addMenuItem(this._layoutSwitchItem());
        this.menu.addMenuItem(this._inputModeMenu());
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addMenuItem(this._quickSwitchItem('Помощь при наборе', 'typing_assist', true));
        this.menu.addMenuItem(this._quickSwitchItem('Автопереворот по фрагментам', 'fragment_layout_autoflip', true));
        this.menu.addMenuItem(this._quickSwitchItem('Автозамена', 'auto_replace', true));
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addMenuItem(this._dictationItem());
        this.menu.addMenuItem(this._dictationSettingsItem());
        this.menu.addMenuItem(this._preferencesItem());
        this.menu.addMenuItem(this._updateItem());
        this.menu.addMenuItem(this._autoUpdateItem());
        this.menu.addMenuItem(this._diagnosticsMenu());
        this.menu.addMenuItem(this._recentActionsMenu());

        this._refreshSelections();
        this._refreshStatus();
    }

    _fullRestart() {
        const process = fullRestart();
        if (!process) {
            Main.notifyError('Lay', 'Не удалось запустить полный перезапуск');
            return;
        }
        process.wait_check_async(null, (child, result) => {
            try { child.wait_check_finish(result); }
            catch (error) { Main.notifyError('Lay: ошибка перезапуска', String(error)); }
        });
    }

    _headerItem() {
        const item = new PopupMenu.PopupBaseMenuItem({activate: false, reactive: false, can_focus: false});
        item.reactive = false;
        item.can_focus = false;
        item.add_style_class_name('lay-header');
        const row = new St.BoxLayout({
            x_expand: true,
            style: 'spacing:8px;',
        });
        const titleBox = new St.BoxLayout({style: 'spacing:6px;'});
        const title = new St.Label({
            text: 'Lay',
            y_align: Clutter.ActorAlign.CENTER,
            style_class: 'lay-title',
        });
        this._statusLabel = new St.Label({
            text: 'проверка...',
            y_align: Clutter.ActorAlign.CENTER,
            style: COMPACT_SUBTITLE_STYLE,
        });
        this._statusDot = new St.Label({
            text: '●',
            y_align: Clutter.ActorAlign.CENTER,
            style_class: 'lay-waiting',
        });
        titleBox.add_child(new St.Icon({
            gicon: layIcon('lay'), style_class: 'lay-mark',
            y_align: Clutter.ActorAlign.CENTER,
        }));
        titleBox.add_child(title);
        titleBox.add_child(new St.Label({
            text: APP_VERSION, style_class: 'lay-version',
            y_align: Clutter.ActorAlign.CENTER,
        }));
        const ribbon = new St.DrawingArea({
            x_expand: true, style_class: 'lay-mark',
            y_align: Clutter.ActorAlign.CENTER, height: 14,
        });
        ribbon.connect('repaint', area => {
            const cr = area.get_context();
            const [w, h] = area.get_surface_size();
            const c = area.get_theme_node().get_foreground_color();
            drawLayWave(cr, w, h, c.red / 255, c.green / 255, c.blue / 255);
            cr.$dispose();
        });
        row.add_child(titleBox);
        row.add_child(ribbon);
        row.add_child(this._statusDot);
        row.add_child(this._statusLabel);
        item.add_child(row);
        return item;
    }

    _recentActionsMenu() {
        return createRecentActionsMenu(this);
    }

    _layoutSwitchItem() {
        const item = new PopupMenu.PopupImageMenuItem('Раскладка: --', layIcon('layout'));
        item.connect('activate', () => {
            const target = currentInputModeKind() === 'ru' ? 'us' : 'ru';
            if (activateLayoutId(target))
                this._refreshLayout();
        });
        this._layoutSwitch = item;
        return item;
    }

    _enabledSwitchItem() {
        const item = persistentSwitchItem('Lay включён', false, 'power');
        item.connect('toggled', (_item, state) => {
            if (this._updatingEnabledSwitch)
                return;
            this._statusGeneration = (this._statusGeneration ?? 0) + 1;
            // The command requests a transition. A later status confirms it.
            if (state)
                startDaemon();
            else
                stopDaemon();
            this._scheduleStatusRefreshes();
        });
        this._enabledSwitch = item;
        return item;
    }

    _inputModeMenu() {
        const item = withIcon(new PopupMenu.PopupSubMenuMenuItem(`Режим ввода: ${this._inputModeLabel()}`, false), 'input');
        for (const [id, label] of [
            ['uinput', 'Быстрый ввод'],
            ['ime', 'IME-подсказки'],
        ]) {
            const row = new PopupMenu.PopupImageMenuItem(label, layIcon(id === 'ime' ? 'hint' : 'keyboard'));
            row.connect('activate', () => this._setInputMode(id));
            item.menu.addMenuItem(row);
            this._inputModeRows.set(id, row);
        }
        this._inputModeItem = item;
        return item;
    }

    _restoreAfterSaveError(error) {
        this._cfg = loadConfig();
        this._refreshSelections();
        this._notify('Параметр не сохранён', error.message, true);
    }

    _setInputMode(id) {
        if (!['uinput', 'ime'].includes(id))
            return;
        try {
            saveSettingsChanges({text_backend: id, nanda_precognition: id !== 'uinput'});
        } catch (e) {
            this._restoreAfterSaveError(e);
            return;
        }
        this._cfg = loadConfig();
        applyInputChannel(id);
        this._refreshSelections();
    }

    _quickSwitchItem(label, key, needsRestart) {
        const item = persistentSwitchItem(label, !!this._cfg[key], {
            typing_assist: 'assist', fragment_layout_autoflip: 'fragments', auto_replace: 'replace',
        }[key]);
        item.connect('toggled', (_item, state) => {
            if (this._updatingConfigSwitches)
                return;
            try {
                saveSettingsChanges({[key]: state});
            } catch (e) {
                this._restoreAfterSaveError(e);
                return;
            }
            this._cfg = loadConfig();
            if (needsRestart)
                restartDaemon();
            this._refreshSelections();
            if (needsRestart)
                this._scheduleStatusRefreshes();
        });
        this._configSwitches.set(key, item);
        return item;
    }

    _populateRecentActionsMenu(item) {
        populateRecentActionsMenu(this, item);
    }

    _refreshRecentActions() {
        refreshRecentActions(this);
    }

    _mutedTextRow(text) {
        const item = new PopupMenu.PopupBaseMenuItem({activate: false, reactive: false, can_focus: false});
        item.reactive = false;
        item.can_focus = false;
        item.style = 'padding:3px 8px;';
        const label = new St.Label({
            text,
            style: COMPACT_SUBTITLE_STYLE,
        });
        item.add_child(label);
        item._layLabel = label;
        return item;
    }

    _diagnosticsMenu() {
        const item = withIcon(new PopupMenu.PopupSubMenuMenuItem('Диагностика', false), 'diagnostics');
        this._diagnosticsStatusItem = this._mutedTextRow('проверка служб...');
        item.menu.addMenuItem(this._diagnosticsStatusItem);
        const access = new PopupMenu.PopupImageMenuItem('Доступ к клавиатуре…', layIcon('access'));
        access.connect('activate', () => openInputAccess(message => this._notify('Доступ к клавиатуре', message, true)));
        item.menu.addMenuItem(access);
        const imeSetup = new PopupMenu.PopupImageMenuItem('Настроить подсказки…', layIcon('hint'));
        imeSetup.connect('activate', () => openInputAccess(message => this._notify('Подсказки Lay', message, true), true));
        item.menu.addMenuItem(imeSetup);
        const logs = new PopupMenu.PopupImageMenuItem('Открыть журнал', layIcon('log'));
        logs.connect('activate', () => {
            if (!openDiagnosticsLog())
                this._notify('Журнал не открыт', 'Не найден терминал для journalctl', true);
        });
        item.menu.addMenuItem(logs);
        return item;
    }

    _dictationItem() {
        const item = new PopupMenu.PopupImageMenuItem('Диктовка…', layIcon('microphone'));
        item.connect('activate', () => {
            const command = GLib.get_home_dir() + '/.local/lib/lay/bin/lay';
            const failed = () => this._notify('Диктовка Lay', 'Не удалось открыть окно диктовки', true);
            try {
                const child = Gio.Subprocess.new([command, '--dictate'], Gio.SubprocessFlags.NONE);
                child.wait_check_async(null, (process, result) => {
                    try { process.wait_check_finish(result); } catch (e) { failed(); }
                });
            } catch (e) {
                failed();
            }
        });
        return item;
    }

    _dictationSettingsItem() {
        const item = new PopupMenu.PopupImageMenuItem('Настройки голосового ввода…', layIcon('microphone'));
        item.connect('activate', () => openDictationSettings(() =>
            this._notify('Диктовка Lay', 'Не удалось открыть настройки голосового ввода', true)));
        return item;
    }

    _preferencesItem() {
        const item = new PopupMenu.PopupImageMenuItem('Настройки', layIcon('settings'));
        item.connect('activate', () => openPreferences());
        return item;
    }

    _updateItem() {
        const item = new PopupMenu.PopupImageMenuItem('Проверить обновления', layIcon('update'));
        item.connect('activate', () => openUpdateCheck(message => this._notify('Обновление Lay', message, true)));
        return item;
    }

    _autoUpdateItem() {
        const item = persistentSwitchItem('Автообновление', false, 'auto-update');
        this._autoUpdateSwitch = item;
        item.connect('toggled', (_item, enabled) => {
            if (this._updatingAutoUpdate || this._autoUpdatePending)
                return;
            this._refreshAutoUpdate(enabled ? '--auto-enable' : '--auto-disable');
        });
        this._refreshAutoUpdate();
        return item;
    }

    _refreshAutoUpdate(action = '--auto-status') {
        if (this._autoUpdatePending || this._destroyed)
            return;
        this._autoUpdatePending = true;
        this._autoUpdateSwitch.setSensitive(false);
        const finish = enabled => {
            if (this._destroyed)
                return;
            this._autoUpdatePending = false;
            this._updatingAutoUpdate = true;
            this._autoUpdateSwitch.setToggleState(enabled);
            this._updatingAutoUpdate = false;
            this._autoUpdateSwitch.setSensitive(true);
        };
        const previous = this._autoUpdateEnabled ?? false;
        autoUpdateControl(action, enabled => {
            this._autoUpdateEnabled = enabled;
            finish(enabled);
        }, message => {
            finish(previous);
            if (!this._destroyed)
                this._notify('Автообновление Lay', message, true);
        });
    }

    _refreshSelections() {
        this._cfg = normalizeConfig(this._cfg);
        if (this._inputModeItem?.label)
            this._inputModeItem.label.text = `Режим ввода: ${this._inputModeLabel()}`;
        for (const [id, row] of this._inputModeRows ?? [])
            row.setOrnament(id === this._cfg.text_backend ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);

        this._updatingConfigSwitches = true;
        for (const [key, item] of this._configSwitches ?? [])
            item.setToggleState(!!this._cfg[key]);
        this._updatingConfigSwitches = false;
    }

    _notify(title, message, isError = false) {
        try {
            if (isError && Main.notifyError)
                Main.notifyError('lay', `${title}\n${message}`);
            else
                Main.notify('lay', `${title}\n${message}`);
        } catch(e) {
            log(`[lay-extension] ${title}: ${message}`);
        }
    }

    _actionKindLabel(kind) {
        return actionKindLabel(kind);
    }

    _shortActionText(value) {
        const text = String(value ?? '').replace(/\s+/g, ' ').trim();
        if (text.length <= 46)
            return text;
        return `${text.slice(0, 43)}...`;
    }

    _inputModeLabel() {
        if (this._cfg.text_backend === 'ime')
            return 'IME-подсказки';
        return 'Быстрый ввод';
    }

    _refreshLayout() {
        try {
            const isRu = currentInputModeKind() === 'ru';
            this._label.text = isRu ? 'RU' : 'EN';
            if (this._layoutSwitch?.label)
                this._layoutSwitch.label.text = `Раскладка: ${isRu ? 'RU' : 'EN'} → ${isRu ? 'EN' : 'RU'}`;
        } catch(e) { this._label.text = '--'; }
    }

    _refreshStatus() {
        const generation = (this._statusGeneration ?? 0) + 1;
        this._statusGeneration = generation;
        try {
            const controller = GLib.get_home_dir() + '/.local/bin/lay-runtime-control';
            const p = Gio.Subprocess.new([controller, 'daemon-is-active'], Gio.SubprocessFlags.NONE);
            p.wait_async(null, (proc, res) => {
                let active = null;
                try {
                    if (proc.wait_finish(res) && proc.get_if_exited()) {
                        const status = proc.get_exit_status();
                        if (status === 0 || status === 3)
                            active = status === 0;
                    }
                } catch (e) {}
                if (this._destroyed || generation !== this._statusGeneration)
                    return;
                this._applyDaemonStatus(active);
            });
        } catch (e) {
            this._applyDaemonStatus(null);
        }
    }

    _applyDaemonStatus(active) {
        if (active === null) {
            // An unavailable manager gives no evidence of a stop or a new start.
            if (typeof this._daemonActive === 'boolean' &&
                this._enabledSwitch?.state === !this._daemonActive)
                this._showEnabledSwitch(this._daemonActive);
            if (this._statusLabel)
                this._statusLabel.text = 'состояние неизвестно';
            if (this._diagnosticsStatusItem?._layLabel)
                this._diagnosticsStatusItem._layLabel.text = 'Службы: состояние неизвестно';
            if (this._statusDot)
                this._statusDot.style_class = 'lay-waiting';
            return;
        }
        // This status describes the unit. The controller applies the input channel.
        this._daemonActive = active;
        if (this._statusLabel)
            this._statusLabel.text = active ? 'демон работает' : 'демон остановлен';
        if (this._diagnosticsStatusItem?._layLabel)
            this._diagnosticsStatusItem._layLabel.text = active ? 'Службы: работают' : 'Службы: демон остановлен';
        this._showEnabledSwitch(active);
        this._setDaemonStatus(active);
    }

    _showEnabledSwitch(active) {
        if (!this._enabledSwitch?.setToggleState)
            return;
        this._updatingEnabledSwitch = true;
        try {
            this._enabledSwitch.setToggleState(active);
        } finally {
            this._updatingEnabledSwitch = false;
        }
    }

    _scheduleStatusRefreshes() {
        this._clearStatusRefreshes();
        for (const delay of [700, 1500, 3000]) {
            const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, delay, () => {
                this._statusRefreshIds = this._statusRefreshIds.filter(existing => existing !== id);
                this._refreshStatus();
                return false;
            });
            this._statusRefreshIds.push(id);
        }
    }

    _clearStatusRefreshes() {
        for (const id of this._statusRefreshIds ?? [])
            GLib.Source.remove(id);
        this._statusRefreshIds = [];
    }

    _setDaemonStatus(active) {
        if (!this._statusDot)
            return;

        if (active) {
            this._statusDot.style_class = 'lay-running';
            this._statusDot.opacity = 255;
        } else {
            this._statusDot.opacity = 255;
            this._statusDot.style_class = 'lay-stopped';
        }
    }

    destroy() {
        this._destroyed = true;
        this._clearStatusRefreshes();
        if (this._srcId) { this._mgr.disconnect(this._srcId); this._srcId = 0; }
        super.destroy();
    }
});

// ─── Entry point ───────────────────────────────────────────

export class LayImpl {
    constructor(extension) {
        useExtensionArtwork(extension.dir);
    }

    enable() {
        this._hintStyle = new ImeHintStyle(getIBusManager());
        this._inlineHint = new InlineHintView({Gio, GLib, St, Main, display: global.display});
        this._service = new LayDaemonService();
        this._service.enable();
        this._indicator = new LayIndicator(this._service);
        Main.panel.addToStatusArea('lay', this._indicator, 0, 'right');
        if (voiceModule) {
            this._voice = new voiceModule.VoiceIndicator({Clutter, Gio, GLib, St, Main, PanelMenu,
                desktop: global, icon: layIcon, watchSettings: watchVoiceSettings});
            this._service.voiceSurface = this._voice;
        }
    }

    disable() {
        if (this._service)
            this._service.voiceSurface = null;
        this._voice?.destroy(); this._voice = null;
        this._inlineHint?.destroy(); this._inlineHint = null;
        this._hintStyle?.destroy(); this._hintStyle = null;
        this._indicator?.destroy(); this._indicator = null;
        this._service?.disable();   this._service   = null;
    }
}
