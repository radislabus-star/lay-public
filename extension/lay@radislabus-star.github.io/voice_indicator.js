import {placeVoiceCaret, readVoiceState, voiceBusy, voicePanelText} from './voice_state.js';

const SERVICE = 'io.github.radislabus_star.LayIme';
const PATH = '/io/github/radislabus_star/LayIme';
const UNAVAILABLE = {phase: 'error', reason: 'unavailable'};
const REVOKING = 'Остановка…';
const NO_CARET = [false, 0, 0, 0, 0];

export class VoiceIndicator {
    constructor({Clutter, Gio, GLib, St, Main, PanelMenu, desktop, icon, watchSettings}) {
        Object.assign(this, {Clutter, Gio, GLib, St, Main, desktop});
        this._owner = '';
        this._ownerGeneration = 0;
        this._revision = -1n;
        this._connections = [];
        this._windowConnections = [];
        this._pointerEpoch = 0;
        this._pointerAt = GLib.get_monotonic_time();
        this._buttons = new Map();
        this._contacts = 0;
        this._signalSerial = 0;
        this._callSerial = 0;

        const panel = new PanelMenu.Button(0.0, 'Голосовой ввод Lay', true);
        this._panel = panel;
        panel.name = 'lay-voice-panel';
        panel.can_focus = false;
        const controls = new St.BoxLayout({style_class: 'lay-voice-controls'});
        this._toggle = new St.Button({
            name: 'lay-voice-toggle', style_class: 'lay-voice-button',
            reactive: true, can_focus: false, track_hover: true,
        });
        const contents = new St.BoxLayout({style_class: 'lay-voice-controls'});
        this._mic = new St.Icon({
            gicon: icon('microphone'), icon_size: 18, y_align: Clutter.ActorAlign.CENTER,
        });
        this._panelText = new St.Label({y_align: Clutter.ActorAlign.CENTER});
        contents.add_child(this._mic);
        contents.add_child(this._panelText);
        this._toggle.set_child(contents);
        this._toggle.connect('clicked', () => this._toggleCapture());
        controls.add_child(this._toggle);
        this._cancel = new St.Button({
            name: 'lay-voice-cancel', style_class: 'lay-voice-button',
            label: 'Отменить', accessible_name: 'Отменить диктовку Lay',
            reactive: true, can_focus: false, track_hover: true, visible: false,
        });
        this._cancel.connect('clicked', () => this._call('cancel'));
        controls.add_child(this._cancel);
        panel.add_child(controls);
        Main.panel.addToStatusArea('lay-voice', panel, 1, 'right');

        this._marker = new St.Widget({
            name: 'lay-voice-caret-marker', style_class: 'lay-voice-marker',
            reactive: false, can_focus: false, visible: false,
        });
        this._badge = new St.Icon({
            name: 'lay-voice-caret-icon', style_class: 'lay-voice-badge',
            gicon: icon('microphone'), icon_size: 18,
            reactive: false, can_focus: false, visible: false,
        });
        Main.uiGroup.add_child(this._marker);
        Main.uiGroup.add_child(this._badge);
        this._renderPanel();

        const invalidate = () => this._invalidateSurface();
        this._connect(desktop.stage, 'captured-event', (_stage, event) => this._pointerEvent(event));
        this._connect(desktop.display, 'notify::focus-window', () => {
            this._watchWindow();
            invalidate();
        });
        this._connect(Main.overview, 'showing', invalidate);
        this._connect(Main.layoutManager, 'monitors-changed', invalidate);
        this._connect(Main.sessionMode, 'updated', invalidate);
        this._connect(panel, 'notify::mapped', invalidate);
        this._watchWindow();
        this._unwatchSettings = watchSettings(() => this.settingsChanged());

        this._watchId = Gio.bus_watch_name(Gio.BusType.SESSION, SERVICE,
            Gio.BusNameWatcherFlags.NONE, (connection, _name, owner) => {
                this._clearOwner();
                this._connection = connection;
                this._owner = owner;
                const generation = this._ownerGeneration;
                this._signalId = connection.signal_subscribe(owner, SERVICE, 'VoiceStateV1',
                    PATH, null, Gio.DBusSignalFlags.NONE,
                    (_c, sender, _path, _iface, _member, parameters) => {
                        if (this._destroyed || sender !== this._owner || generation !== this._ownerGeneration)
                            return;
                        this._signalSerial++;
                        this._receive(parameters.deep_unpack()[0]);
                    });
                this._call('status');
            }, () => this._clearOwner());
    }

    _connect(object, signal, callback, connections = this._connections) {
        connections.push([object, object.connect(signal, callback)]);
    }

    _watchWindow() {
        for (const [object, id] of this._windowConnections)
            object.disconnect(id);
        this._windowConnections = [];
        const window = this.desktop.display.focus_window;
        if (window) {
            for (const signal of ['position-changed', 'size-changed', 'notify::title'])
                this._connect(window, signal, () => this._invalidateSurface(), this._windowConnections);
        }
    }

    _usable() {
        const {Main, desktop} = this;
        return Boolean(!this._destroyed && this._confirmedStatus && this._owner && !this._revokeWaiting &&
            this._panel.mapped && !Main.sessionMode.isLocked && !Main.sessionMode.isGreeter &&
            !Main.overview.visible && !Main.modalCount && desktop.display.focus_window);
    }

    _placement(rect, clearance) {
        const window = this.desktop.display.focus_window;
        const layout = this.Main.layoutManager;
        const monitors = layout.monitors.map((monitor, index) => layout.getWorkAreaForMonitor?.(index) ?? monitor);
        const [, width] = this._badge.get_preferred_width(-1);
        const [, height] = this._badge.get_preferred_height(-1);
        // Before the icon maps for the first time, St may include only
        // padding and borders in its size. Reserve the full icon now.
        const scale = this.St.ThemeContext?.get_for_stage(this.desktop.stage)?.scale_factor ?? 1;
        const minimum = 22 * Math.max(1, scale);
        return placeVoiceCaret(rect, monitors, window?.get_frame_rect(),
            [Math.max(minimum, Math.ceil(width)), Math.max(minimum, Math.ceil(height))], clearance);
    }

    surfaceReady(rect) {
        return this._usable() && Boolean(this._placement(rect));
    }

    windowCaret(local, waylandClientType) {
        if (!this._usable())
            return NO_CARET;
        const window = this.desktop.display.focus_window;
        if (window.get_client_type?.() !== waylandClientType)
            return NO_CARET;
        const buffer = window.get_buffer_rect?.();
        const [x, y, width, height] = local;
        if (!buffer || !local.every(Number.isInteger) || x < 0 || y < 0 || width < 0 || height <= 0 ||
            x >= buffer.width || x + width > buffer.width || y + height > buffer.height)
            return NO_CARET;
        const rect = [buffer.x + x, buffer.y + y, width, height];
        return this._placement(rect) ? [true, ...rect] : NO_CARET;
    }

    pointerState() {
        const {BUTTON1_MASK, BUTTON2_MASK, BUTTON3_MASK, BUTTON4_MASK, BUTTON5_MASK} =
            this.Clutter.ModifierType;
        const buttons = BUTTON1_MASK | BUTTON2_MASK | BUTTON3_MASK | BUTTON4_MASK | BUTTON5_MASK;
        let allowed = false;
        if (buttons && this._usable() && !this._buttons.size && !this._contacts) {
            const [, , mask] = this.desktop.get_pointer();
            allowed = Number.isInteger(mask) && !(mask & buttons);
        }
        return [allowed, this._pointerEpoch, this._pointerAt];
    }

    _pointerChanged() {
        this._pointerEpoch++;
        this._pointerAt = this.GLib.get_monotonic_time();
    }

    _pointerEvent(event) {
        const {Clutter} = this;
        const type = event.type();
        let interruptsCapture = true;
        switch (type) {
        case Clutter.EventType.BUTTON_PRESS: {
            const button = event.get_button();
            this._buttons.set(button, (this._buttons.get(button) ?? 0) + 1);
            break;
        }
        case Clutter.EventType.BUTTON_RELEASE: {
            interruptsCapture = false;
            const button = event.get_button();
            const count = this._buttons.get(button) ?? 0;
            if (count > 1)
                this._buttons.set(button, count - 1);
            else
                this._buttons.delete(button);
            break;
        }
        case Clutter.EventType.TOUCH_BEGIN:
            this._contacts++;
            break;
        case Clutter.EventType.TOUCH_END:
        case Clutter.EventType.TOUCH_CANCEL:
            interruptsCapture = false;
            this._contacts = Math.max(0, this._contacts - 1);
            break;
        case Clutter.EventType.TOUCH_UPDATE:
            interruptsCapture = false;
            break;
        case Clutter.EventType.SCROLL:
        case Clutter.EventType.TOUCHPAD_PINCH:
        case Clutter.EventType.TOUCHPAD_SWIPE:
        case Clutter.EventType.TOUCHPAD_HOLD:
            break;
        default:
            return Clutter.EVENT_PROPAGATE;
        }
        this._pointerChanged();
        if (interruptsCapture && (voiceBusy(this._state) || this._startPending) &&
            !this._voiceControlEvent(event))
            this._requestRevoke();
        else
            this._call('invalidate-gesture', false);
        return Clutter.EVENT_PROPAGATE;
    }

    _voiceControlEvent(event) {
        const target = this.desktop.stage.get_event_actor?.(event) ?? event.get_source?.();
        return target && (this._toggle.contains(target) || this._cancel.contains(target));
    }

    _toggleCapture() {
        const when = this.GLib.get_monotonic_time();
        if (this._state?.phase === 'preparing' || this._state?.phase === 'recording')
            this._call('stop');
        else if (!voiceBusy(this._state) && !this._startPending && !this._revokeWaiting)
            this._call(`toggle@${when}`);
    }

    _invalidateSurface() {
        this._pointerChanged();
        this._requestRevoke();
    }

    settingsChanged() {
        this._invalidateSurface();
    }

    _requestRevoke() {
        this._hideCaret();
        if (this._owner && this._confirmedStatus && !this._revokeWaiting) {
            this._revokeWaiting = true;
            this._renderPanel();
            this._call('revoke');
        }
    }

    _call(action, present = true) {
        const owner = this._owner;
        const starting = action.startsWith('toggle@');
        if (!owner) {
            if (starting) {
                this._state = UNAVAILABLE;
                this._renderPanel();
            }
            return;
        }
        if (!present && this._pointerRequest)
            return;
        const {Gio, GLib} = this;
        const generation = this._ownerGeneration;
        const serial = present ? ++this._callSerial : this._callSerial;
        const signal = this._signalSerial;
        if (!present)
            this._pointerRequest = true;
        if (starting)
            this._startPending = true;
        this._connection.call(owner, PATH, SERVICE, 'ControlVoiceV1', new GLib.Variant('(s)', [action]),
            new GLib.VariantType('(s)'), Gio.DBusCallFlags.NO_AUTO_START, 2000, null,
            (connection, result) => {
                let raw;
                try { raw = connection.call_finish(result).deep_unpack()[0]; } catch { /* owner can exit */ }
                if (this._destroyed || owner !== this._owner || generation !== this._ownerGeneration)
                    return;
                if (!present) {
                    this._pointerRequest = false;
                    return;
                }
                if (starting)
                    this._startPending = false;
                if (serial !== this._callSerial || (action !== 'revoke' && signal !== this._signalSerial))
                    return;
                if (raw !== undefined)
                    this._receive(raw);
                else if (starting && !voiceBusy(this._state)) {
                    this._state = UNAVAILABLE;
                    this._renderPanel();
                }
            });
    }

    _receive(raw) {
        const state = readVoiceState(raw);
        if (!state) {
            this._invalidateSurface();
            this._confirmedStatus = false;
            return;
        }
        if (state.revision === undefined) {
            if (this._revision >= 0n)
                return;
        } else {
            const revision = BigInt(state.revision);
            if (revision <= this._revision)
                return;
            this._revision = revision;
        }
        if (this._revokeWaiting && voiceBusy(state))
            return;
        this._confirmedStatus = true;
        this._revokeWaiting = false;
        this._state = state;
        this._elapsedSample = this.GLib.get_monotonic_time();
        const {phase} = state;
        this._hideCaret();
        if (phase === 'recording' || phase === 'finishing') {
            const placement = this._usable() && this._placement(state.rect, state.clearance);
            if (!placement) {
                this._invalidateSurface();
                return;
            }
            const [x, y, width, height] = placement.marker;
            this._marker.set_position(x, y);
            this._marker.set_size(width, height);
            this._marker[phase === 'finishing' ? 'add_style_class_name' : 'remove_style_class_name']('lay-voice-finishing');
            this._marker.show();
            if (phase === 'recording' && placement.badge) {
                this._badge.set_position(...placement.badge);
                this._badge.show();
            }
        }
        this._renderPanel();
        if (phase === 'recording' && !this._timer) {
            this._timer = this.GLib.timeout_add(this.GLib.PRIORITY_DEFAULT, 1000, () => {
                this._renderPanel();
                return this.GLib.SOURCE_CONTINUE;
            });
        } else if (phase !== 'recording') {
            this._clearTimer();
        }
    }

    _renderPanel() {
        const state = this._state;
        const phase = state?.phase;
        const recording = phase === 'recording';
        const elapsed = recording ? state.elapsed_ms +
            (this.GLib.get_monotonic_time() - this._elapsedSample) / 1000 : 0;
        const text = this._revokeWaiting && voiceBusy(state) ? REVOKING : voicePanelText(state, elapsed);
        this._panelText.text = text;
        this._panelText.visible = Boolean(text);
        this._toggle.accessible_name = text || 'Начать диктовку Lay';
        this._cancel.visible = voiceBusy(state);
        this._mic.visible = phase !== 'finishing';
        this._mic[recording ? 'add_style_class_name' : 'remove_style_class_name']('lay-voice-recording');
    }

    _hideCaret() {
        this._marker.hide();
        this._badge.hide();
    }

    _clearTimer() {
        if (this._timer) {
            this.GLib.Source.remove(this._timer);
            this._timer = 0;
        }
    }

    _clearOwner() {
        if (this._signalId)
            this._connection.signal_unsubscribe(this._signalId);
        this._signalId = 0;
        this._owner = '';
        this._ownerGeneration++;
        this._revision = -1n;
        this._confirmedStatus = false;
        this._state = null;
        this._startPending = false;
        this._pointerRequest = false;
        this._revokeWaiting = false;
        this._hideCaret();
        this._clearTimer();
        this._renderPanel();
    }

    destroy() {
        this._call('revoke');
        this._destroyed = true;
        this._unwatchSettings?.();
        this.Gio.bus_unwatch_name(this._watchId);
        this._clearOwner();
        for (const [object, id] of [...this._connections, ...this._windowConnections])
            object.disconnect(id);
        this._marker.destroy();
        this._badge.destroy();
        this._panel.destroy();
    }
}
