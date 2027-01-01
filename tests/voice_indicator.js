import assert from 'node:assert/strict';
import test from 'node:test';
import {VoiceIndicator} from '../extension/lay@radislabus-star.github.io/voice_indicator.js';
import {placeVoiceCaret, readVoiceState, voicePanelText} from '../extension/lay@radislabus-star.github.io/voice_state.js';

const LEFT = {x: -1280, y: 0, width: 1280, height: 800};
const RIGHT = {x: 0, y: 0, width: 1280, height: 800};
const WINDOW = {x: 50, y: 80, width: 800, height: 640};
const CARET = [840, 240, 1, 21];
const IDLE = {phase: 'idle', rect: null, reason: null, enabled: true, gesture_enabled: true, elapsed_ms: 0};
const RECORDING = {...IDLE, phase: 'recording', rect: CARET, elapsed_ms: 2300};

test('caret uses the right monitor and leaves the text inside the window clear', () => {
    assert.deepEqual(placeVoiceCaret(CARET, [LEFT, RIGHT], WINDOW), {marker: [840, 240, 3, 9], badge: [853, 240]});
    assert.deepEqual(placeVoiceCaret([-1278, 780, 0, 20], [LEFT, RIGHT], LEFT),
        {marker: [-1278, 780, 3, 9], badge: null});
    assert.deepEqual(placeVoiceCaret([1279, 790, 0, 9], [LEFT, RIGHT], RIGHT),
        {marker: [1279, 790, 1, 9], badge: null});
    assert.deepEqual(placeVoiceCaret(CARET, [LEFT, {...RIGHT, width: 880}], WINDOW, [44, 44]),
        {marker: [840, 240, 3, 9], badge: null});
    assert.equal(placeVoiceCaret([410, 200, 1, 21], [LEFT, RIGHT], WINDOW).badge, null);
    assert.equal(placeVoiceCaret([850, 200, 1, 21], [LEFT, RIGHT], WINDOW), null);
    assert.equal(placeVoiceCaret([840, 780, 1, 21], [LEFT, RIGHT], RIGHT), null);
    assert.equal(placeVoiceCaret([841, 240, 1, 129], [LEFT, RIGHT], WINDOW), null);
});

test('malformed bus frames and arbitrary bus text cannot become controls', () => {
    assert.deepEqual(readVoiceState(JSON.stringify(RECORDING)), RECORDING);
    assert.deepEqual(readVoiceState(JSON.stringify({...IDLE, rect: [0, 0, 0, 0]})), IDLE);
    for (const invalid of [{...RECORDING, enabled: 'true'}, {...RECORDING, rect: [1, 2, 0, 0]},
        {...RECORDING, elapsed_ms: -1}, {...RECORDING, phase: 'armed'}, {...RECORDING, reason: {}}])
        assert.equal(readVoiceState(JSON.stringify(invalid)), null);
    assert.equal(voicePanelText({...IDLE, reason: 'sensitive transcript'}, 0), 'Голосовой ввод недоступен');
    assert.equal(voicePanelText({...IDLE, reason: 'toString'}, 0), 'Голосовой ввод недоступен');
    assert.equal(voicePanelText(RECORDING, 62000), '1:02 · Стоп');
});

test('field admission reasons are described without exposing raw bus text', () => {
    const reasons = {
        'purpose-or-route': 'Тип поля или способ ввода не поддерживает диктовку',
        'unsupported-desktop': 'Прямая диктовка доступна в GNOME Wayland',
        'unverified-route': 'Lay не подтвердил способ ввода в это поле',
        'unsupported-atomic-route': 'Текущий режим ввода не поддерживает диктовку',
        'private-field': 'Диктовка отключена в защищённых полях',
        'unsupported-terminal': 'Диктовка в терминале отключена',
        'unsupported-purpose': 'Тип активного поля не поддерживает диктовку',
        'unverified-content-type': 'Lay не подтвердил тип активного поля',
        'surrounding-text-unavailable': 'Приложение не предоставляет текст вокруг каретки',
        'unsupported-toolkit': 'Способ ввода этого приложения не поддерживает диктовку',
        'field-too-long': 'Лимит диктовки — 4096 символов',
        'unverified-editable-field': 'Lay не подтвердил доступность поля для редактирования',
        'private-or-terminal-field': 'Диктовка отключена в защищённых полях и терминалах',
        'focused-window': 'Lay не подтвердил активное окно',
    };
    for (const [reason, expected] of Object.entries(reasons))
        assert.equal(voicePanelText({...IDLE, phase: 'error', reason}, 0), expected, reason);
});

class EventSource {
    handlers = new Map();
    serial = 0;

    connect(signal, callback) {
        const id = ++this.serial;
        this.handlers.set(id, [signal, callback]);
        return id;
    }

    disconnect(id) {
        this.handlers.delete(id);
    }

    emit(signal, arg) {
        return [...this.handlers.values()].filter(([name]) => name === signal)
            .map(([, callback]) => callback(this, arg));
    }
}

class Actor extends EventSource {
    children = [];
    classes = new Set();
    mapped = true;
    visible = true;

    constructor(properties) {
        super();
        Object.assign(this, properties);
    }

    add_child(child) { this.children.push(child); }
    set_child(child) { this.add_child(child); }
    add_style_class_name(name) { this.classes.add(name); }
    remove_style_class_name(name) { this.classes.delete(name); }
    set_position(...position) { this.position = position; }
    set_size(...size) { this.size = size; }
    get_preferred_width() { return [22, 22]; }
    get_preferred_height() { return [22, 22]; }
    contains(target) { return this === target || this.children.some(child => child.contains(target)); }
    show() { this.visible = true; }
    hide() { this.visible = false; }
    destroy() { this.destroyed = true; }
}

function fixture() {
    const calls = [];
    let subscribed;
    let appeared;
    let vanished;
    let now = 100000;
    let mask = 0;
    let settingsChanged;
    const EventType = {
        BUTTON_PRESS: 1, BUTTON_RELEASE: 2, SCROLL: 3, TOUCH_BEGIN: 4, TOUCH_UPDATE: 5, TOUCH_END: 6,
        TOUCH_CANCEL: 7, TOUCHPAD_PINCH: 8, TOUCHPAD_SWIPE: 9, TOUCHPAD_HOLD: 10, KEY_PRESS: 11,
    };
    const win = Object.assign(new EventSource(), {get_frame_rect: () => WINDOW});
    const display = Object.assign(new EventSource(), {focus_window: win});
    const stage = Object.assign(new EventSource(), {get_event_actor: event => event.target});
    const layoutManager = Object.assign(new EventSource(), {monitors: [LEFT, RIGHT]});
    const sessionMode = Object.assign(new EventSource(), {isLocked: false, isGreeter: false});
    const Main = {
        layoutManager, sessionMode, overview: new EventSource(), uiGroup: new Actor(),
        panel: {addToStatusArea(name, actor) { this[name] = actor; }},
    };
    const connection = {
        call(owner, _path, _interface, member, payload, _reply, _flags, _timeout, _cancellable, callback) {
            assert.equal(member, 'ControlVoiceV1');
            calls.push([payload[0], owner, callback]);
        },
        signal_subscribe(owner, _interface, member, _path, _args, _flags, callback) {
            assert.equal(member, 'VoiceStateV1');
            subscribed = {owner, callback};
            return 1;
        },
        signal_unsubscribe() { subscribed = null; },
        call_finish(value) { return {deep_unpack: () => [JSON.stringify(value)]}; },
    };
    const Gio = {
        BusType: {}, BusNameWatcherFlags: {}, DBusSignalFlags: {}, DBusCallFlags: {},
        bus_watch_name(_type, _service, _flags, nameAppeared, nameVanished) {
            appeared = nameAppeared;
            vanished = nameVanished;
            return 1;
        },
        bus_unwatch_name() {},
    };
    const GLib = {
        get_monotonic_time: () => now,
        timeout_add: () => 1,
        Source: {remove() {}},
        Variant: class { constructor(_signature, value) { return value; } },
        VariantType: class {},
    };
    const PanelMenu = {Button: class extends Actor {
        constructor(_alignment, _name, noMenu) {
            super();
            assert.equal(noMenu, true);
        }
    }};
    const Clutter = {
        EventType, ModifierType: {BUTTON1_MASK: 1 << 8}, ActorAlign: {}, EVENT_PROPAGATE: false,
    };
    const view = new VoiceIndicator({
        Gio, GLib, PanelMenu, Clutter, Main,
        St: {Widget: Actor, BoxLayout: Actor, Icon: Actor, Label: Actor, Button: Actor},
        desktop: {stage, display, get_pointer: () => [5, 5, mask]}, icon: name => name,
        watchSettings: callback => {
            settingsChanged = callback;
            return () => { settingsChanged = null; };
        },
    });
    const commands = () => calls.map(([action]) => action);
    const reply = (action, state) => {
        const index = calls.findIndex(([pending]) => pending === action);
        assert.ok(index >= 0, `missing call ${action}`);
        calls.splice(index, 1)[0][2](connection, state);
    };
    const signal = (state, owner = subscribed.owner) =>
        subscribed.callback(connection, owner, '', '', '', {deep_unpack: () => [JSON.stringify(state)]});
    assert.equal(view.surfaceReady(CARET), false);
    appeared(connection, '', ':1.23');
    reply('status', IDLE);
    return {
        view, Main, display, win, commands, reply, signal,
        event: (name, target = null) =>
            stage.emit('captured-event', {type: () => EventType[name], get_button: () => 1, target}),
        clock: value => { now = value; }, mask: value => { mask = value; }, vanished: () => vanished(),
        changeSettings: () => settingsChanged?.(),
    };
}

test('panel interaction keeps the focused window and paints only confirmed recording', () => {
    const {view, display, win, commands, reply, signal, clock} = fixture();
    assert.equal(view.surfaceReady(CARET), true);
    assert.equal(view.surfaceReady([0, 0, 0, 12]), false);
    assert.equal(view._toggle.can_focus, false);
    assert.equal(view._cancel.can_focus, false);
    assert.equal(view._marker.reactive, false);
    assert.equal(view._badge.reactive, false);
    clock(200123);
    view._toggle.emit('clicked');
    clock(300456);
    view._toggle.emit('clicked');
    assert.deepEqual(commands(), ['toggle@200123']);
    assert.equal(display.focus_window, win);
    assert.equal(view._marker.visible, false);
    signal(RECORDING, ':1.51');
    assert.equal(view._marker.visible, false);
    signal({...RECORDING, phase: 'preparing'});
    assert.equal(view._marker.visible, false);
    signal(RECORDING);
    reply('toggle@200123', IDLE);
    assert.equal(view._marker.visible, true);
    assert.equal(view._badge.visible, true);
    assert.equal(view._panelText.text, '0:02 · Стоп');
    view._toggle.emit('clicked');
    assert.deepEqual(commands(), ['stop']);
    signal({...RECORDING, phase: 'finishing'});
    reply('stop', RECORDING);
    assert.equal(view._mic.visible, false);
    assert.equal(view._badge.visible, false);
    assert.equal(view._marker.visible, true);
    view._toggle.emit('clicked');
    view._cancel.emit('clicked');
    assert.deepEqual(commands(), ['cancel']);
    reply('cancel', IDLE);
    assert.equal(view._marker.visible, false);
    assert.equal(display.focus_window, win);
    view.destroy();
});

test('a refused in-place microphone request shows its reason without recording', () => {
    const {view, display, win, commands, reply, clock} = fixture();
    clock(200123);
    view._toggle.emit('clicked');
    assert.deepEqual(commands(), ['toggle@200123']);
    reply('toggle@200123', {...IDLE, phase: 'error', reason: 'private-field'});
    assert.equal(view._panelText.text, 'Диктовка отключена в защищённых полях');
    assert.equal(view._toggle.accessible_name, view._panelText.text);
    assert.equal(view._marker.visible, false);
    assert.equal(view._cancel.visible, false);
    assert.equal(display.focus_window, win);
    view.destroy();
});

test('native Wayland field coordinates start at the buffer origin', () => {
    const {view, win} = fixture();
    win.get_client_type = () => 'wayland';
    win.get_buffer_rect = () => ({x: 259, y: 277, width: 850, height: 480});
    win.get_frame_rect = () => ({x: 285, y: 300, width: 800, height: 440});
    assert.deepEqual(view.windowCaret([87, 147, 1, 17], 'wayland'), [true, 346, 424, 1, 17]);
    assert.deepEqual(view.windowCaret([0, 0, 1, 17], 'wayland'), [false, 0, 0, 0, 0]);
    assert.deepEqual(view.windowCaret([87, 475, 1, 17], 'wayland'), [false, 0, 0, 0, 0]);
    assert.deepEqual(view.windowCaret([-1, 147, 1, 17], 'wayland'), [false, 0, 0, 0, 0]);
    win.get_client_type = () => 'x11';
    assert.deepEqual(view.windowCaret([87, 147, 1, 17], 'wayland'), [false, 0, 0, 0, 0]);
    view.destroy();
});

test('pointer mutations, focus return and lock invalidate pending or active voice input', () => {
    const {view, Main, win, display, clock, mask, event, signal, reply, commands, vanished} = fixture();
    assert.deepEqual(view.pointerState(), [true, 0, 100000]);
    mask(1 << 8);
    assert.deepEqual(view.pointerState(), [false, 0, 100000]);
    mask(0);
    clock(200000);
    assert.deepEqual(event('BUTTON_PRESS'), [false]);
    assert.deepEqual(view.pointerState(), [false, 1, 200000]);
    clock(300000);
    assert.deepEqual(event('BUTTON_RELEASE'), [false]);
    assert.deepEqual(view.pointerState(), [true, 2, 300000]);
    assert.deepEqual(event('SCROLL'), [false]);
    assert.deepEqual(event('KEY_PRESS'), [false]);
    assert.deepEqual(view.pointerState(), [true, 3, 300000]);
    reply('invalidate-gesture', IDLE);
    signal(RECORDING);
    display.focus_window = null;
    display.emit('notify::focus-window');
    display.focus_window = win;
    display.emit('notify::focus-window');
    assert.deepEqual(commands(), ['revoke']);
    assert.deepEqual(view.pointerState(), [false, 5, 300000]);
    assert.equal(view._marker.visible, false);
    signal(RECORDING);
    assert.equal(view._marker.visible, false);
    reply('revoke', IDLE);
    assert.deepEqual(view.pointerState(), [true, 5, 300000]);
    signal(RECORDING);
    Main.sessionMode.isLocked = true;
    Main.sessionMode.emit('updated');
    assert.equal(view._marker.visible, false);
    reply('revoke', IDLE);
    assert.equal(view.surfaceReady(CARET), false);
    vanished();
    assert.equal(view.surfaceReady(CARET), false);
    view.destroy();
});

test('a late signal cannot restore a previous capture', () => {
    const {view, signal} = fixture();
    signal({...RECORDING, revision: '4'});
    assert.equal(view._marker.visible, true);
    signal({...IDLE, revision: '6'});
    signal({...RECORDING, revision: '5'});
    signal(RECORDING);
    assert.equal(view._marker.visible, false);
    signal({...RECORDING, revision: 7});
    assert.equal(view._marker.visible, true);
    view.destroy();
});

test('settings changes revoke the current session even if immediately reversed', () => {
    const {view, signal, reply, changeSettings, commands} = fixture();
    signal(RECORDING);
    changeSettings();
    changeSettings();
    assert.deepEqual(commands(), ['revoke']);
    assert.equal(view._marker.visible, false);
    assert.equal(view.surfaceReady(CARET), false);
    signal(RECORDING);
    assert.equal(view._marker.visible, false);
    reply('revoke', IDLE);
    assert.equal(view.surfaceReady(CARET), true);
    view.destroy();
});

test('mouse input in the editor revokes recording or finishing but panel stop and cancel stay usable', () => {
    const {view, signal, reply, event, commands} = fixture();
    signal(RECORDING);
    assert.deepEqual(event('BUTTON_PRESS', view._mic), [false]);
    assert.deepEqual(event('BUTTON_RELEASE', view._mic), [false]);
    reply('invalidate-gesture', IDLE);
    view._toggle.emit('clicked');
    assert.deepEqual(commands(), ['stop']);
    reply('stop', {...RECORDING, phase: 'finishing'});
    assert.deepEqual(event('BUTTON_PRESS', view._cancel), [false]);
    assert.deepEqual(event('BUTTON_RELEASE', view._cancel), [false]);
    reply('invalidate-gesture', IDLE);
    assert.deepEqual(event('SCROLL'), [false]);
    assert.deepEqual(commands(), ['revoke']);
    assert.equal(view._marker.visible, false);
    reply('revoke', IDLE);
    signal(RECORDING);
    assert.deepEqual(event('BUTTON_PRESS'), [false]);
    assert.deepEqual(commands(), ['revoke']);
    view.destroy();
});

test('single-line badge stays within measured free space and clears text at either edge', () => {
    const place = (x, gap) => placeVoiceCaret([x, 240, 1, 21], [LEFT, RIGHT], WINDOW, [22, 22], gap);
    assert.deepEqual(place(410, [32, 54, 72]).badge, [399, 215]);
    assert.deepEqual(place(410, [1, 28, 72]).badge, [412, 215]);
    assert.deepEqual(place(410, [32, 54, 2]).badge, [387, 215]);
    assert.equal(place(410, [32, 27, 72]).badge, null);
    assert.equal(place(410, [10, 54, 15]).badge, null);
    assert.equal(place(410, [-2, 54, 72]).badge, null);
});

test('first icon has full clearance, changing chat in one window irrevocably cancels', () => {
    const {view, win, signal, commands} = fixture();
    view._badge.get_preferred_width = () => [4, 4];
    view._badge.get_preferred_height = () => [4, 4];
    signal({...RECORDING, rect: [410, 240, 1, 21], clearance: [40, 50, 200]});
    assert.deepEqual(view._badge.position, [399, 215]);
    win.emit('notify::title');
    win.emit('notify::title');
    assert.deepEqual(commands(), ['revoke']);
    assert.equal(view._marker.visible, false);
    assert.equal(view._badge.visible, false);
    view.destroy();
});
