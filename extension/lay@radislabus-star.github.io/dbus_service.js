import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {getInputSourceManager} from 'resource:///org/gnome/shell/ui/status/keyboard.js';

import {APP_VERSION} from './tray_support.js';

export function normalizeLayoutKind(id) {
    const value = String(id ?? '').trim().toLowerCase();
    if (!value)
        return '';
    if (value === 'ru' || value === 'lay-ime-ru' || value.includes(':ru') || value.includes('russian') || value.includes('rus'))
        return 'ru';
    if (value === 'us' || value === 'en' || value === 'lay-ime-us' || value.includes(':us') || value.includes('english') || value.includes('eng'))
        return 'us';
    return value;
}

export function currentLayoutKind() {
    try {
        return normalizeLayoutKind(getInputSourceManager().currentSource?.id ?? '');
    } catch(e) {
        return '';
    }
}

export function currentInputModeKind() {
    try {
        const source = getInputSourceManager().currentSource;
        const sourceKind = normalizeLayoutKind(source?.id ?? '');
        if (!String(source?.id ?? '').startsWith('lay-ime-'))
            return sourceKind;
        const properties = source?.properties;
        for (let i = 0; properties?.get(i) != null; i++) {
            const property = properties.get(i);
            if (property.get_key() !== 'InputMode')
                continue;
            const symbol = String(property.get_symbol()?.get_text() ?? '').toUpperCase();
            if (symbol === 'RU')
                return 'ru';
            if (symbol === 'EN')
                return 'us';
        }
        return sourceKind;
    } catch(e) {
        return currentLayoutKind();
    }
}

function imeEngineForLayoutKind(kind) {
    if (kind === 'ru')
        return 'lay-ime-ru';
    if (kind === 'us')
        return 'lay-ime-us';
    return '';
}

let _ibusSyncGeneration = 0;
const IBUS_SYNC_RETRY_MS = [0, 100, 300, 700, 1500];

function scheduleIbusEngineAttempt(engine, generation, attempt) {
    if (generation !== _ibusSyncGeneration || attempt >= IBUS_SYNC_RETRY_MS.length)
        return;

    GLib.timeout_add(GLib.PRIORITY_DEFAULT, IBUS_SYNC_RETRY_MS[attempt], () => {
        if (generation !== _ibusSyncGeneration)
            return GLib.SOURCE_REMOVE;
        try {
            const process = Gio.Subprocess.new(
                ['ibus', 'engine', engine],
                Gio.SubprocessFlags.STDERR_PIPE);
            process.wait_check_async(null, (_source, result) => {
                if (generation !== _ibusSyncGeneration)
                    return;
                try {
                    if (process.wait_check_finish(result))
                        return;
                } catch(e) {
                    if (attempt + 1 === IBUS_SYNC_RETRY_MS.length)
                        log(`[lay-extension] IBus engine sync failed for ${engine}: ${e}`);
                }
                scheduleIbusEngineAttempt(engine, generation, attempt + 1);
            });
        } catch(e) {
            if (attempt + 1 === IBUS_SYNC_RETRY_MS.length)
                log(`[lay-extension] IBus engine sync failed for ${engine}: ${e}`);
            scheduleIbusEngineAttempt(engine, generation, attempt + 1);
        }
        return GLib.SOURCE_REMOVE;
    });
}

function syncIbusEngineForLayoutKind(kind) {
    const engine = imeEngineForLayoutKind(kind);
    if (!engine)
        return false;
    _ibusSyncGeneration += 1;
    scheduleIbusEngineAttempt(engine, _ibusSyncGeneration, 0);
    return true;
}

export function syncIbusEngineForCurrentLayout() {
    return syncIbusEngineForLayoutKind(currentLayoutKind());
}

export function activateLayoutId(id) {
    try {
        const mgr = getInputSourceManager();
        for (const i in mgr.inputSources)
            if (mgr.inputSources[i].id === id) {
                mgr.inputSources[i].activate();
                return true;
            }

        const targetKind = normalizeLayoutKind(id);
        for (const i in mgr.inputSources)
            if (normalizeLayoutKind(mgr.inputSources[i].id) === targetKind) {
                mgr.inputSources[i].activate();
                return true;
            }
    } catch(e) {}
    return false;
}

function focusedWindow() {
    try {
        return global.display.focus_window ?? global.display.get_focus_window?.() ?? null;
    } catch(e) {
        return null;
    }
}

export function focusedWindowInfo() {
    const win = focusedWindow();
    if (!win)
        return null;

    let app = null;
    try { app = Shell.WindowTracker.get_default().get_window_app(win); } catch(e) {}
    const windowId = String(win.get_id?.() ?? '').trim();
    const stableSequence = String(win.get_stable_sequence?.() ?? '').trim();
    const pid = String(win.get_pid?.() ?? '').trim();
    const description = String(win.get_description?.() ?? '').trim();
    const appId = String(app?.get_id?.() ?? '').trim();
    const appName = String(app?.get_name?.() ?? '').trim();
    const wmClass = String(win.get_wm_class?.() ?? '').trim();
    const wmClassInstance = String(win.get_wm_class_instance?.() ?? '').trim();
    const title = String(win.get_title?.() ?? '').trim();

    if (appId)
        return {kind: 'app_id', value: appId, label: appName || appId, windowId, stableSequence, pid, description, appId, wmClass, wmClassInstance, title};
    if (wmClass)
        return {kind: 'wm_class', value: wmClass, label: wmClass, windowId, stableSequence, pid, description, appId, wmClass, wmClassInstance, title};
    if (wmClassInstance)
        return {kind: 'wm_class_instance', value: wmClassInstance, label: wmClassInstance, windowId, stableSequence, pid, description, appId, wmClass, wmClassInstance, title};
    return null;
}

const DBUS_XML = `
<node>
  <interface name="io.github.radislabus_star.LayDaemon">
    <method name="Ping"><arg name="reply" direction="out" type="s"/></method>
    <method name="Version"><arg name="version" direction="out" type="s"/></method>
    <method name="TypeText"><arg name="text" direction="in" type="s"/></method>
    <method name="ReplaceText">
      <arg name="move_left" direction="in" type="u"/>
      <arg name="backspaces" direction="in" type="u"/>
      <arg name="text" direction="in" type="s"/>
      <arg name="move_right" direction="in" type="u"/>
      <arg name="layout_id" direction="in" type="s"/>
      <arg name="success" direction="out" type="b"/>
    </method>
    <method name="ActivateLayout">
      <arg name="id" direction="in" type="s"/>
      <arg name="success" direction="out" type="b"/>
    </method>
    <method name="CurrentLayout"><arg name="id" direction="out" type="s"/></method>
    <method name="CurrentInputMode"><arg name="mode" direction="out" type="s"/></method>
    <method name="AltShiftContext">
      <arg name="altRight" direction="in" type="b"/>
      <arg name="shiftRight" direction="in" type="b"/>
      <arg name="shiftSecond" direction="in" type="b"/>
      <arg name="mode" direction="out" type="s"/>
      <arg name="systemShortcut" direction="out" type="b"/>
    </method>
    <method name="NextLayout"><arg name="success" direction="out" type="b"/></method>
    <method name="ListLayouts"><arg name="layouts" direction="out" type="s"/></method>
    <method name="FocusedWindowInfo"><arg name="json" direction="out" type="s"/></method>
    <method name="VoiceSurfaceReadyV1">
      <arg name="x" direction="in" type="i"/>
      <arg name="y" direction="in" type="i"/>
      <arg name="width" direction="in" type="i"/>
      <arg name="height" direction="in" type="i"/>
      <arg name="ready" direction="out" type="b"/>
    </method>
    <method name="VoicePointerV1">
      <arg name="allowed" direction="out" type="b"/>
      <arg name="epoch" direction="out" type="t"/>
      <arg name="monotonic_usec" direction="out" type="t"/>
    </method>
    <method name="VoiceSettingsChangedV1"/>
    <method name="VoiceSessionV1">
      <arg name="session" direction="out" type="s"/>
      <arg name="wayland_display" direction="out" type="s"/>
    </method>
    <method name="VoiceCaretV1">
      <arg name="local_x" direction="in" type="i"/>
      <arg name="local_y" direction="in" type="i"/>
      <arg name="width" direction="in" type="i"/>
      <arg name="height" direction="in" type="i"/>
      <arg name="ready" direction="out" type="b"/>
      <arg name="stage_x" direction="out" type="i"/>
      <arg name="stage_y" direction="out" type="i"/>
      <arg name="stage_width" direction="out" type="i"/>
      <arg name="stage_height" direction="out" type="i"/>
    </method>
  </interface>
</node>`;

const DBUS_PATH = '/io/github/radislabus_star/LayDaemon';

export class LayDaemonService {
    enable() {
        // GNOME 51 removed Clutter.get_default_backend(). Older supported
        // Shells retain that entrypoint; both resolve the existing virtual seat.
        const backend = global.stage?.context?.get_backend?.() ?? Clutter.get_default_backend?.();
        const seat = backend.get_default_seat();
        this._vdev = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._dbus = Gio.DBusExportedObject.wrapJSObject(DBUS_XML, this);
        this._dbus.export(Gio.DBus.session, DBUS_PATH);
    }

    disable() {
        this._dbus?.unexport();
        this._dbus = null;
        this._inputSources = null;
        this._vdev = null;
    }

    Ping() {
        return 'pong from lay-extension';
    }

    Version() {
        return APP_VERSION;
    }

    TypeText(text) {
        if (Main.inputMethod?.commit) {
            try {
                Main.inputMethod.commit(text);
                return;
            } catch(e) {}
        }
        this._typeTextByKeyvals(text);
    }

    ReplaceText(moveLeft, backspaces, text, moveRight, layoutId) {
        try {
            this._tapKeyval(Clutter.KEY_Left, Number(moveLeft));
            this._tapKeyval(Clutter.KEY_BackSpace, Number(backspaces));
            if (layoutId)
                activateLayoutId(layoutId);
            this.TypeText(text);
            this._tapKeyval(Clutter.KEY_Right, Number(moveRight));
            return true;
        } catch(e) {
            log(`[lay-extension] ReplaceText failed: ${e}`);
            return false;
        }
    }

    _tapKeyval(keyval, count) {
        for (let i = 0; i < count; i++) {
            this._vdev?.notify_keyval(Clutter.CURRENT_TIME, keyval, Clutter.KeyState.PRESSED);
            this._vdev?.notify_keyval(Clutter.CURRENT_TIME, keyval, Clutter.KeyState.RELEASED);
        }
    }

    _typeTextByKeyvals(text) {
        for (const ch of text) {
            const kv = Clutter.unicode_to_keysym(ch.codePointAt(0));
            if (!kv)
                continue;
            this._tapKeyval(kv, 1);
        }
    }

    ActivateLayout(id) {
        return activateLayoutId(id);
    }

    CurrentLayout() {
        try {
            return getInputSourceManager().currentSource?.id ?? '';
        } catch(e) {
            return '';
        }
    }

    CurrentInputMode() {
        return currentInputModeKind();
    }

    // Called only on completion of a plain chord. A group action is on
    // the second key, which can be on the other side of the keyboard.
    AltShiftContext(altRight, shiftRight, shiftSecond) {
        this._inputSources ??= new Gio.Settings({schema_id: 'org.gnome.desktop.input-sources'});
        const options = this._inputSources.get_strv('xkb-options');
        const right = shiftSecond ? shiftRight : altRight;
        // A temporary group switch or level-three selector remaps Alt in either key order.
        const altRemapped = options.includes(altRight ? 'grp:switch' : 'grp:lswitch') ||
            options.includes(altRight ? 'lv3:ralt_switch' : 'lv3:lalt_switch') ||
            options.includes('lv3:alt_switch');
        // Mutter 50.1 takes its held-modifier mask from the first group option.
        // XKB can supply ISO_Next_Group on the second key through another option.
        const firstGroup = options.find(option => option.startsWith('grp:'));
        const groupsForHeldModifier = shiftSecond
            ? ['grp:ctrl_alt_toggle', 'grp:alt_caps_toggle', 'grp:alt_space_toggle']
            : ['grp:ctrl_shift_toggle', 'grp:lctrl_lshift_toggle', 'grp:rctrl_rshift_toggle',
                'grp:shifts_toggle', 'grp:shift_caps_toggle'];
        const matchesMask = firstGroup === 'grp:alt_shift_toggle' ||
            firstGroup === 'grp:lalt_lshift_toggle' || groupsForHeldModifier.includes(firstGroup);

        function nextGroupOnSecondKey() {
            const hasGroup = option => options.includes(`grp:${option}`);
            // Check the later evdev symbol rules first. The per-layout
            // rctrl_rshift_toggle comes before the global Alt+Shift rules.
            if (right) {
                if (!shiftSecond && hasGroup('rctrl_ralt_toggle'))
                    return false;
                if (hasGroup('ralt_rshift_toggle'))
                    return true;
            } else {
                if (hasGroup(shiftSecond ? 'lctrl_lshift_toggle' : 'lctrl_lalt_toggle'))
                    return false;
                if (hasGroup('lalt_lshift_toggle'))
                    return true;
            }

            const controlToggle = shiftSecond ? 'ctrl_shift_toggle' : 'ctrl_alt_toggle';
            if (hasGroup(controlToggle) || hasGroup(`${controlToggle}_bidir`))
                return false;
            if (hasGroup('alt_shift_toggle_bidir'))
                return right;
            return hasGroup('alt_shift_toggle');
        }

        return [currentInputModeKind(), !altRemapped && matchesMask && nextGroupOnSecondKey()];
    }

    NextLayout() {
        try {
            const mgr = getInputSourceManager();
            const ids = Object.keys(mgr.inputSources).sort((a, b) => a - b);
            const cur = ids.findIndex(i => mgr.inputSources[i].id === mgr.currentSource.id);
            mgr.inputSources[ids[(cur + 1) % ids.length]].activate();
            return true;
        } catch(e) {
            return false;
        }
    }

    ListLayouts() {
        try {
            const mgr = getInputSourceManager();
            return Object.keys(mgr.inputSources).sort((a, b) => a - b)
                .map(i => `${i}:${mgr.inputSources[i].type}:${mgr.inputSources[i].id}${mgr.inputSources[i].id === mgr.currentSource.id ? '*' : ''}`)
                .join(',');
        } catch(e) {
            return 'error:' + e;
        }
    }

    FocusedWindowInfo() {
        try {
            return JSON.stringify(focusedWindowInfo() ?? {});
        } catch(e) {
            return '{}';
        }
    }

    VoiceSurfaceReadyV1(x, y, width, height) {
        return this.voiceSurface?.surfaceReady([x, y, width, height]) ?? false;
    }

    VoicePointerV1() {
        return this.voiceSurface?.pointerState() ?? [false, 0, 0];
    }

    VoiceSettingsChangedV1() {
        this.voiceSurface?.settingsChanged();
    }

    VoiceSessionV1() {
        if (GLib.getenv('XDG_SESSION_TYPE') !== 'wayland' || GLib.getenv('XRDP_SESSION'))
            return ['', ''];
        return [GLib.getenv('XDG_SESSION_ID') || '', GLib.getenv('WAYLAND_DISPLAY') || ''];
    }

    VoiceCaretV1(x, y, width, height) {
        return this.voiceSurface?.windowCaret([x, y, width, height], Meta.WindowClientType.WAYLAND)
            ?? [false, 0, 0, 0, 0];
    }
}
