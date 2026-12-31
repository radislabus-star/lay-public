use super::*;
use std::time::Instant;

fn enabled() -> DaemonLoopState {
    let cfg = LayConfig {
        force_layout_hotkeys: true,
        force_ru_key: "single-rctrl".into(),
        force_en_key: "single-ralt".into(),
        ..LayConfig::default()
    };
    DaemonLoopState::new(&cfg, false, false)
}

// Exercise the normal owner order. Never deliver an armed release to a
// desktop backend, even if a future regression fails to revoke the press.
fn edge(state: &mut DaemonLoopState, key: KeyCode, value: i32) {
    state.shift_state.update(key, value);
    if alt_shift_edge(key, value, state, |before, _| Ok(Some(!before))) {
        return;
    }
    if value == 0 {
        assert!(!state.force_layout_hotkeys.tap_pending());
    }
    state.force_layout_hotkeys.handle_event(
        key,
        value,
        ForceLayoutHotkeyContext {
            buffer: &mut state.buffer,
            virtual_kbd: &Arc::new(Mutex::new(None)),
            executing: &mut state.executing,
            current_layout_is_ru: &mut state.current_layout_is_ru,
            last_layout_poll: &mut state.last_layout_poll,
            shift_state: &mut state.shift_state,
            dshift_state: &mut state.dshift_state,
            pending_multi_tap: &mut state.pending_multi_tap,
            single_pressed_at: &mut state.single_pressed_at,
            last_double_at: &mut state.last_double_at,
            clear_on_next_typing: &mut state.clear_on_next_typing,
            shift_tap_max: state.shift_tap_max,
            debounce_window: state.debounce_window,
        },
    );
}

#[test]
fn td610_direct_language_requires_a_single_key() {
    use KeyCode as K;
    for other in [K::KEY_A, K::KEY_LEFTCTRL, K::KEY_LEFTMETA, K::KEY_RIGHTALT] {
        for (first, second) in [(other, K::KEY_RIGHTCTRL), (K::KEY_RIGHTCTRL, other)] {
            let mut state = enabled();
            edge(&mut state, first, 1);
            edge(&mut state, second, 1);
            assert!(!state.force_layout_hotkeys.tap_pending());
            edge(&mut state, first, 0);
            edge(&mut state, second, 0);
            assert!(state.last_double_at.is_none());
            assert!(!state.clear_on_next_typing);
            edge(&mut state, K::KEY_RIGHTCTRL, 1);
            assert!(state.force_layout_hotkeys.tap_pending());
        }
    }
}

#[test]
fn td610_alt_shift_owns_the_chord_even_when_alt_has_a_direct_binding() {
    use KeyCode as K;
    for (first, last) in [
        (K::KEY_RIGHTALT, K::KEY_LEFTSHIFT),
        (K::KEY_LEFTSHIFT, K::KEY_RIGHTALT),
    ] {
        let mut state = enabled();
        let initial = state.current_layout_is_ru;
        edge(&mut state, K::KEY_RIGHTALT, 1);
        assert!(state.force_layout_hotkeys.tap_pending());
        edge(&mut state, K::KEY_LEFTSHIFT, 1);
        assert!(!state.force_layout_hotkeys.tap_pending());
        edge(&mut state, first, 0);
        edge(&mut state, last, 0);
        assert_ne!(state.current_layout_is_ru, initial);
        assert!(state.last_double_at.is_none());
    }
}

#[test]
fn td610_intervening_direct_key_ends_unfinished_manual_taps() {
    let mut state = enabled();
    state.single_pressed_at = Some(Instant::now());
    state.dshift_state = DShiftState::FirstPress;
    edge(&mut state, KeyCode::KEY_RIGHTCTRL, 1);
    assert!(state.single_pressed_at.is_none());
    assert_eq!(state.dshift_state, DShiftState::Idle);
    assert!(state.force_layout_hotkeys.tap_pending());
}

#[test]
fn td610_context_change_revokes_an_actually_armed_press() {
    let mut state = enabled();
    edge(&mut state, KeyCode::KEY_RIGHTCTRL, 1);
    assert!(state.force_layout_hotkeys.tap_pending());
    let epoch = AtomicU64::new(state.field_context_epoch.wrapping_add(1));
    sync_field_context_epoch(&epoch, &mut state);
    assert!(!state.force_layout_hotkeys.tap_pending());
    assert!(state.shift_state.ctrl_active());
    edge(&mut state, KeyCode::KEY_RIGHTCTRL, 0);
    assert!(!state.shift_state.ctrl_active());
    assert!(state.last_double_at.is_none());
}
