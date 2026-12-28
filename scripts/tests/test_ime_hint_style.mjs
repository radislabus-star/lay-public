import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';

const source = readFileSync(new URL('../../extension/lay@radislabus-star.github.io/ime_hint_style.js', import.meta.url));
const {ImeHintStyle, InlineHintProjection, InlineHintView} = await import(`data:text/javascript;base64,${source.toString('base64')}`);

test('inline projection preserves owner/revision and Unicode for the shared protocol', () => {
    const projection = new InlineHintProjection();
    const cases = JSON.parse(readFileSync(new URL('./fixtures/inline-hint-frames-v1.json', import.meta.url)));
    for (const item of cases) {
        if ('owner' in item) {
            projection.reset(item.owner);
            continue;
        }
        const result = projection.apply(JSON.stringify(item.frame));
        assert.equal(result.accepted, item.accepted, JSON.stringify(item));
        if (result.accepted) {
            assert.equal(result.frame !== null, item.visible);
            if (result.frame)
                assert.equal(result.frame.text, item.frame.text);
        }
    }
});

test('invalid inline data cannot consume a revision', () => {
    const projection = new InlineHintProjection();
    projection.reset(':1.8');
    for (const raw of ['null', '[]', '{', 'x'.repeat(16385),
        JSON.stringify({version: 1, stream: ':1.8', revision: '9'.repeat(21)})])
        assert.equal(projection.apply(raw).accepted, false);
    assert.equal(projection.revision, -1n);
});

class Signals {
    callbacks = new Map();
    connect(name, callback) {
        const id = (this.nextId ?? 0) + 1;
        this.nextId = id;
        this.callbacks.set(id, {name, callback});
        return id;
    }
    disconnect(id) { assert.equal(this.callbacks.delete(id), true); }
    emit(name, ...args) {
        for (const item of this.callbacks.values()) {
            if (item.name === name)
                item.callback(this, ...args);
        }
    }
}

function inlineViewFixture({height = 24, width = 0, monospace = true, paint} = {}) {
    const display = new Signals();
    const overview = Object.assign(new Signals(), {visible: false});
    const sessionMode = Object.assign(new Signals(), {isLocked: false});
    let label, appeared, vanished, signal;
    const pending = [];
    let callCount = 0;
    const connection = {
        signal_subscribe(...args) { signal = args.at(-1); return 1; },
        signal_unsubscribe() {},
        call(...args) { callCount++; pending.push(args.at(-1)); },
        call_finish(raw) {
            if (raw instanceof Error) throw raw;
            return {deep_unpack: () => [raw]};
        },
    };
    const Gio = {
        BusType: {SESSION: 0}, BusNameWatcherFlags: {NONE: 0},
        DBusSignalFlags: {NONE: 0}, DBusCallFlags: {NONE: 0},
        bus_watch_name(...args) { [appeared, vanished] = args.slice(-2); return 1; },
        bus_unwatch_name() {},
    };
    const St = {Label: class {
        constructor() { label = this; this.visible = false; }
        hide() { this.visible = false; }
        show() { this.visible = true; }
        set_position(x, y) { this.position = [x, y]; }
        ensure_style() { this.measuredStyle = this.style; }
        get_preferred_height() {
            if (!this.visible && this.style?.includes('font-size:') && this.measuredStyle !== this.style)
                return [22, 22];
            return [16, 16];
        }
        set_clip() {}
        destroy() { this.visible = false; }
    }};
    const Main = {uiGroup: {add_child() {}}, overview, sessionMode,
        layoutManager: {monitors: [{x: 0, y: 0, width: 1000, height: 1000}]}};
    const GLib = {VariantType: class {}, markup_escape_text: (s, length) => {
        assert.equal(length, -1);
        return s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    }};
    const view = new InlineHintView({Gio, GLib, St, Main, display});
    appeared(connection, 'service', ':1.8');
    const frame = (revision = '1') => JSON.stringify({version: 1, stream: ':1.8', revision,
        owner: '/field', text: 'ерка', rect: [10, 20, width, height], monospace, paint});
    return {view, label, display, overview, sessionMode,
        finish: (revision = '1') => {
            assert.ok(pending.length > 0, 'expected a real pending snapshot call');
            pending.shift()(connection, revision instanceof Error ? revision : frame(revision));
        },
        signal: (revision = '1', changes = {}) => signal(null, null, null, null, null,
            {deep_unpack: () => [JSON.stringify({...JSON.parse(frame(revision)), ...changes})]}),
        pendingCount: () => pending.length,
        callCount: () => callCount,
        vanished: () => vanished()};
}

test('line-sized cursor retains inline font sizing without dimming', () => {
    const f = inlineViewFixture();
    f.finish();
    assert.match(f.label.style, /color: #000000; background-color: #ffffff;/);
    assert.match(f.label.style, /font-size: 18px;/);
    assert.match(f.label.style, /font-family: monospace;/);
    assert.doesNotMatch(f.label.style, /opacity/);
    assert.deepEqual(f.label.position, [10, 20]);
    f.view.destroy();
});

test('one terminal cell covers the full caret without moving the suffix', () => {
    const f = inlineViewFixture({width: 10, height: 22});
    f.finish();
    assert.match(f.label.style, /font-size: 16px;/);
    assert.match(f.label.measuredStyle, /font-size: 16px;/);
    assert.match(f.label.style, /padding-top: 3px; padding-bottom: 3px;/);
    assert.deepEqual(f.label.position, [10, 20]);

    f.signal('2', {rect: [12, 19, 10, 21]});
    assert.match(f.label.style, /padding-top: 3px; padding-bottom: 2px;/);
    assert.deepEqual(f.label.position, [12, 19]);
    for (const [i, change] of [
        {monospace: false}, {rect: [10, 20, 0, 22]}, {rect: [10, 20, 90, 22]},
        {rect: [10, 20, 10, 360]}, {rect: [10, 20, 1, 22]},
    ].entries()) {
        f.signal(String(3 + i), change);
        assert.doesNotMatch(f.label.style, /padding-top|padding-bottom/);
    }
    f.view.destroy();
});

test('tall input rectangle uses the theme font centered beside entered text', () => {
    const f = inlineViewFixture({height: 360, monospace: false});
    f.finish();
    assert.equal(f.label.visible, true);
    assert.doesNotMatch(f.label.style, /font-size|font-family|opacity/);
    assert.deepEqual(f.label.position, [10, 192]);
    f.view.destroy();
});

test('queued positive signal cannot repaint after focus or session invalidation', () => {
    for (const [object, event] of [['display', 'notify::focus-window'],
        ['overview', 'showing'], ['sessionMode', 'updated']]) {
        const f = inlineViewFixture();
        f[object].emit(event);
        f.signal('2');
        assert.equal(f.label.visible, false, 'old queued positive must stay hidden');
        f.finish();
        assert.equal(f.label.visible, false, event);
        assert.equal(f.pendingCount(), 1, 'latest focus needs its own revision barrier');
        f.signal('3');
        assert.equal(f.label.visible, false, 'signals remain hidden until the barrier replies');
        f.finish('3');
        f.signal('2');
        assert.equal(f.label.visible, false, 'positive older than barrier remains rejected');
        f.signal('4');
        assert.equal(f.label.visible, true, 'fresh engine signal remains usable');
        f.view.destroy();
        assert.equal(f.display.callbacks.size + f.overview.callbacks.size + f.sessionMode.callbacks.size, 0);
    }
});

test('focus bursts coalesce revision barriers instead of accumulating calls', () => {
    const f = inlineViewFixture();
    f.finish();
    assert.equal(f.label.visible, true);
    f.display.emit('notify::focus-window');
    f.display.emit('notify::focus-window');
    assert.equal(f.pendingCount(), 1);
    assert.equal(f.callCount(), 2);
    f.finish('2');
    assert.equal(f.pendingCount(), 1, 'one barrier for the final focus');
    f.signal('3');
    assert.equal(f.label.visible, false);
    f.finish('3');
    assert.equal(f.pendingCount(), 0);
    f.signal('4');
    assert.equal(f.label.visible, true);
    f.view.destroy();
});

test('failed focus barrier stays hidden without retries and recovers on a new focus', () => {
    const f = inlineViewFixture();
    f.finish();
    f.display.emit('notify::focus-window');
    f.finish(new Error('bus failure'));
    f.signal('2');
    assert.equal(f.label.visible, false);
    assert.equal(f.pendingCount(), 0);
    assert.equal(f.callCount(), 2);
    f.display.emit('notify::focus-window');
    f.finish('2');
    f.signal('3');
    assert.equal(f.label.visible, true);
    f.view.destroy();
});

test('current inline snapshot paints but owner loss or destruction rejects late replies', () => {
    const current = inlineViewFixture();
    current.finish();
    assert.equal(current.label.visible, true);
    assert.equal(current.label.text, 'ерка');
    current.view.destroy();
    for (const action of ['vanished', 'destroy']) {
        const f = inlineViewFixture();
        if (action === 'destroy') f.view.destroy(); else f.vanished();
        f.finish();
        assert.equal(f.label.visible, false, action);
        if (action !== 'destroy') f.view.destroy();
    }
});

function fixture(engine, opacity = 255) {
    const label = new Signals();
    label.opacity = opacity;
    label.style = 'color: system-theme; font-size: 14px;';
    const bus = new Signals();
    const manager = {_candidatePopup: {_auxText: label}, _ibus: bus, _currentEngineName: engine};
    return {label, bus, manager, hint: new ImeHintStyle(manager)};
}

test('both Lay engines use black on white only on the hint and retain other styles', () => {
    const f = fixture('lay-ime-ru');
    assert.equal(f.label.opacity, 255);
    assert.match(f.label.style, /font-size: 14px;.*color: #000000; background-color: #ffffff;$/);
    f.bus.emit('global-engine-changed', 'lay-ime-us');
    assert.equal(f.label.opacity, 255);
    assert.match(f.label.style, /color: #000000; background-color: #ffffff;$/);
    f.hint.destroy();
    assert.equal(f.label.opacity, 255);
    assert.equal(f.label.style, 'color: system-theme; font-size: 14px;');
    assert.equal(f.bus.callbacks.size, 0);
    assert.equal(f.label.callbacks.size, 0);
});

test('engine switch immediately restores other IMEs, even before manager cache updates', () => {
    const f = fixture('lay-ime-ru');
    for (const other of ['xkb:ru::rus', 'pinyin', 'lay-ime-ru-other', null]) {
        f.bus.emit('global-engine-changed', other);
        assert.equal(f.label.opacity, 255);
        assert.equal(f.label.style, 'color: system-theme; font-size: 14px;');
        f.bus.emit('global-engine-changed', 'lay-ime-us');
        assert.equal(f.label.opacity, 255);
        assert.match(f.label.style, /color: #000000; background-color: #ffffff;$/);
    }
    f.hint.destroy();
});

test('non-Lay engine remains unchanged and late discovery styles the next hint', () => {
    const f = fixture(null);
    assert.equal(f.label.opacity, 255);
    f.manager._currentEngineName = 'lay-ime-ru';
    f.label.emit('notify::text');
    assert.equal(f.label.opacity, 255);
    assert.match(f.label.style, /color: #000000; background-color: #ffffff;$/);
    f.bus.emit('disconnected');
    assert.equal(f.label.opacity, 255);
    assert.equal(f.label.style, 'color: system-theme; font-size: 14px;');
    f.hint.destroy();
});

test('disable preserves a later style and opacity owned by another extension', () => {
    const f = fixture('lay-ime-us');
    f.label.opacity = 200;
    f.label.style = 'color: red;';
    f.hint.destroy();
    f.hint.destroy();
    assert.equal(f.label.opacity, 200);
    assert.equal(f.label.style, 'color: red;');
});

test('hint colors do not change opacity provided by another owner', () => {
    const f = fixture('lay-ime-ru', 80);
    assert.equal(f.label.opacity, 80);
    assert.match(f.label.style, /color: #000000; background-color: #ffffff;$/);
    f.hint.destroy();
    assert.equal(f.label.opacity, 80);
});

test('missing Shell display internals leave the extension usable', () => {
    for (const manager of [null, {}, {_candidatePopup: {}}, {_ibus: new Signals()}])
        new ImeHintStyle(manager).destroy();
});

test('bad paint cannot advance a revision or install a stylesheet', () => {
    const p = new InlineHintProjection();
    p.reset(':1.8');
    const offer = {version: 1, stream: ':1.8', owner: '/field', text: '[вет]', revision: '2',
        rect: [10, 20, 0, 20], monospace: false};
    const valid = {light: 0x214fde, dark: 0x8bfae1, background: null, underline: false};
    for (const change of [{light: -1}, {dark: 1.5}, {background: '#f00'}, {underline: 1},
        {light: true}, {light: null}, {dark: 0x1000000}, {dark: null, light: null, underline: true}])
        assert.equal(p.apply(JSON.stringify({...offer, paint: {...valid, ...change}})).accepted, false);
    assert.equal(p.apply(JSON.stringify({...offer, paint: valid})).accepted, true);
    assert.equal(p.apply(JSON.stringify(offer)).accepted, false);
});

test('shell paints only the offered text and restores plain delimiters', () => {
    const light = 0x214fde;
    const dark = 0x8bfae1;
    const f = inlineViewFixture({paint: {light, dark, background: 0x01010a, underline: false}});
    f.finish();
    assert.match(f.label.style, /color: #8bfae1; background-color: #01010a;/);
    assert.equal(f.label.text, 'ерка');
    f.view.destroy();
    const plain = inlineViewFixture({paint: {light: null, dark: null, background: null, underline: false}});
    plain.finish();
    assert.match(plain.label.style, /background-color: transparent;/);
    assert.doesNotMatch(plain.label.style, /#[0-9a-f]{6}/);
    plain.view.destroy();
});

test('custom underline escapes hint data and is cleared by the next plain offer', () => {
    const f = inlineViewFixture({paint: {light: 0x112233, dark: 0xcdcdef, background: null, underline: true}});
    f.label.clutter_text = {set_markup(value) { this.value = value; this.use_markup = true; }};
    f.finish();
    assert.equal(f.label.clutter_text.value, '<u>ерка</u>');
    f.signal('2', {text: '‹<&>›'});
    assert.equal(f.label.clutter_text.value, '<u>‹&lt;&amp;&gt;›</u>');
    f.signal('3', {paint: {light: null, dark: null, background: null, underline: false}, text: '[вет]'});
    assert.equal(f.label.clutter_text.use_markup, false);
    assert.equal(f.label.text, '[вет]');
    f.view.destroy();
});
