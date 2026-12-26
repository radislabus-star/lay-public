import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import {test} from 'node:test';

// Evaluate the actual bridge with GI imports replaced at the platform boundary.
const source = readFileSync(new URL('../../extension/lay@radislabus-star.github.io/dbus_service.js', import.meta.url), 'utf8')
    .replace(/^import .*;\n/gm, '')
    .replace(/^export /gm, '');

function bridge(stage, Clutter) {
    const events = [];
    const context = vm.createContext({
        global: {stage}, Clutter,
        Gio: {DBus: {session: 'session'}, DBusExportedObject: {wrapJSObject: () => ({
            export: () => events.push('export'), unexport: () => events.push('unexport'),
        })}},
    });
    vm.runInContext(source + '\nthis.service = new LayDaemonService();', context);
    return {service: context.service, events, context};
}

test('Alt+Shift checks the current input mode, the Mutter mask and the second XKB key', () => {
    const {service, context} = bridge({}, {});
    let created = 0;
    let options = [];
    let symbol = 'EN';
    const mode = {get_key: () => 'InputMode', get_symbol: () => ({get_text: () => symbol})};
    context.getInputSourceManager = () => ({
        currentSource: {id: 'lay-ime-ru', properties: {get: i => i === 0 ? mode : null}},
    });
    context.Gio.Settings = class {
        constructor({schema_id}) {
            assert.equal(schema_id, 'org.gnome.desktop.input-sources');
            created += 1;
        }
        get_strv(key) {
            assert.equal(key, 'xkb-options');
            return options;
        }
    };
    for (const [groups, leftShiftSecond, leftAltSecond, rightShiftSecond, rightAltSecond] of [
        [[], false, false, false, false],
        [['grp:alt_shift_toggle'], true, true, true, true],
        [['grp:lalt_lshift_toggle'], true, true, false, false],
        [['grp:ralt_rshift_toggle'], false, false, false, false],
        [['grp:alt_shift_toggle_bidir'], false, false, false, false],
        [['grp:ctrl_shift_toggle'], false, false, false, false],
        [['grp:ctrl_shift_toggle', 'grp:alt_shift_toggle'], false, true, false, true],
        [['grp:lctrl_lshift_toggle', 'grp:alt_shift_toggle'], false, true, false, true],
        [['grp:rctrl_rshift_toggle', 'grp:alt_shift_toggle'], false, true, false, true],
        [['grp:shifts_toggle', 'grp:alt_shift_toggle'], false, true, false, true],
        [['grp:shift_caps_toggle', 'grp:alt_shift_toggle'], false, true, false, true],
        [['grp:ctrl_alt_toggle', 'grp:alt_shift_toggle'], true, false, true, false],
        [['grp:alt_caps_toggle', 'grp:alt_shift_toggle'], true, false, true, false],
        [['grp:alt_space_toggle', 'grp:alt_shift_toggle'], true, false, true, false],
        [['grp:ctrl_shift_toggle', 'grp:ralt_rshift_toggle'], false, false, false, true],
        [['grp:ctrl_shift_toggle', 'grp:alt_shift_toggle_bidir'], false, false, false, true],
        [['grp:ralt_rshift_toggle', 'grp:alt_shift_toggle'], false, false, false, false],
        [['compose:menu', 'grp:lalt_lshift_toggle', 'grp:alt_shift_toggle'], true, true, true, true],
        // The first option selects the Mutter mask. The evdev rule order selects the symbol.
        [['grp:alt_shift_toggle', 'grp:alt_shift_toggle_bidir'], false, false, true, true],
        [['grp:alt_shift_toggle_bidir', 'grp:alt_shift_toggle'], false, false, false, false],
        [['grp:alt_shift_toggle', 'grp:ctrl_shift_toggle'], false, true, false, true],
        [['grp:alt_shift_toggle', 'grp:ctrl_alt_toggle'], true, false, true, false],
        [['grp:alt_shift_toggle', 'grp:ctrl_shift_toggle_bidir'], false, true, false, true],
        [['grp:alt_shift_toggle', 'grp:ctrl_alt_toggle_bidir'], true, false, true, false],
        [['grp:alt_shift_toggle', 'grp:lctrl_lshift_toggle'], false, true, true, true],
        [['grp:alt_shift_toggle', 'grp:rctrl_rshift_toggle'], true, true, true, true],
        [['grp:alt_shift_toggle', 'grp:lctrl_lalt_toggle'], true, false, true, true],
        [['grp:alt_shift_toggle', 'grp:rctrl_ralt_toggle'], true, true, true, false],
        [['grp:alt_shift_toggle', 'grp:alt_shift_toggle_bidir', 'grp:lalt_lshift_toggle'], true, true, true, true],
        [['grp:alt_shift_toggle', 'grp:lalt_lshift_toggle', 'grp:ctrl_shift_toggle'], true, true, false, true],
        [['grp:alt_shift_toggle', 'grp:ralt_rshift_toggle', 'grp:ctrl_shift_toggle'], false, true, true, true],
        [['grp:alt_shift_toggle', 'grp:ralt_rshift_toggle', 'grp:rctrl_ralt_toggle'], true, true, true, false],
    ]) {
        options = groups;
        symbol = 'EN';
        assert.deepEqual([...service.AltShiftContext(false, false, true)], ['us', leftShiftSecond], `${groups}, left Shift second`);
        assert.deepEqual([...service.AltShiftContext(false, false, false)], ['us', leftAltSecond], `${groups}, left Alt second`);
        symbol = 'RU';
        assert.deepEqual([...service.AltShiftContext(true, true, true)], ['ru', rightShiftSecond], `${groups}, right Shift second`);
        assert.deepEqual([...service.AltShiftContext(true, true, false)], ['ru', rightAltSecond], `${groups}, right Alt second`);
    }
    for (const [remap, remappedAltRight] of [['grp:lswitch', false], ['grp:switch', true]]) {
        options = ['grp:alt_shift_toggle', remap];
        for (const altRight of [false, true]) {
            for (const shiftRight of [false, true]) {
                for (const shiftSecond of [false, true]) {
                    assert.deepEqual([...service.AltShiftContext(altRight, shiftRight, shiftSecond)],
                        ['ru', altRight !== remappedAltRight],
                        `${remap}, altRight=${altRight}, shiftRight=${shiftRight}, shiftSecond=${shiftSecond}`);
                }
            }
        }
    }
    const altShift = 'grp:alt_shift_toggle';
    for (const [groupOptions, remapsLeftAlt, remapsRightAlt] of [
        [[altShift, 'lv3:lalt_switch'], true, false],
        [['lv3:lalt_switch', altShift], true, false],
        [[altShift, 'lv3:ralt_switch'], false, true],
        [['lv3:ralt_switch', altShift], false, true],
        [[altShift, 'lv3:alt_switch'], true, true],
        [['lv3:alt_switch', altShift], true, true],
        [[altShift, 'lv3:caps_switch'], false, false],
    ]) {
        options = groupOptions;
        for (const altRight of [false, true]) {
            const altRemapped = altRight ? remapsRightAlt : remapsLeftAlt;
            for (const shiftRight of [false, true]) {
                for (const shiftSecond of [false, true]) {
                    assert.deepEqual([...service.AltShiftContext(altRight, shiftRight, shiftSecond)],
                        ['ru', !altRemapped],
                        `${options}, altRight=${altRight}, shiftRight=${shiftRight}, shiftSecond=${shiftSecond}`);
                }
            }
        }
    }
    assert.equal(created, 1);
    service.disable();
    service.AltShiftContext(false, false, true);
    assert.equal(created, 2);
});

function seat() {
    return {create_virtual_device: kind => ({kind})};
}

test('GNOME 51 creates the keyboard through the stage context without the removed API', () => {
    const {service, events} = bridge({context: {get_backend: () => ({get_default_seat: seat})}},
        {InputDeviceType: {KEYBOARD_DEVICE: 1}});
    service.enable();
    assert.equal(service._vdev.kind, 1);
    assert.deepEqual(events, ['export']);
    service.disable();
    assert.deepEqual(events, ['export', 'unexport']);
    assert.equal(service._vdev, null);
});

test('older supported Shell keeps its existing Clutter backend', () => {
    const {service, events} = bridge({}, {
        get_default_backend: () => ({get_default_seat: seat}),
        InputDeviceType: {KEYBOARD_DEVICE: 1},
    });
    service.enable();
    assert.equal(service._vdev.kind, 1);
    assert.deepEqual(events, ['export']);
});

test('when both APIs exist the context owns the keyboard and is not bypassed', () => {
    const {service} = bridge({context: {get_backend: () => ({get_default_seat: seat})}}, {
        get_default_backend: () => { throw new Error('obsolete backend used'); },
        InputDeviceType: {KEYBOARD_DEVICE: 1},
    });
    service.enable();
    assert.equal(service._vdev.kind, 1);
});

test('missing keyboard backend fails before exporting a working-looking endpoint', () => {
    const {service, events} = bridge({}, {InputDeviceType: {KEYBOARD_DEVICE: 1}});
    assert.throws(() => service.enable());
    assert.deepEqual(events, []);
});

for (const modern of [false, true]) {
    test(`recent-action layout supports ${modern ? 'GNOME 51 orientation' : 'older vertical property'}`, () => {
        let box;
        const recent = readFileSync(new URL('../../extension/lay@radislabus-star.github.io/recent_actions_menu.js', import.meta.url), 'utf8')
            .replace(/^import[\s\S]*?;\n/gm, '').replace(/^export /gm, '');
        const context = vm.createContext({
            St: {
                BoxLayout: class {
                    constructor(props) {
                        assert.equal('vertical' in props, false);
                        if (modern) this.orientation = 0;
                        box = this;
                    }
                    add_child() {}
                },
                Label: class { clutter_text = {}; },
            },
            Clutter: {Orientation: {VERTICAL: 1}},
            Pango: {WrapMode: {WORD_CHAR: 1}},
            PopupMenu: {PopupBaseMenuItem: class { add_child() {} }},
            COMPACT_SUBTITLE_STYLE: '',
        });
        vm.runInContext(recent, context);
        context.recentActionRow({_actionKindLabel: () => '', _shortActionText: () => ''}, {});
        assert.equal(modern ? box.orientation : box.vertical, modern ? 1 : true);
    });
}
