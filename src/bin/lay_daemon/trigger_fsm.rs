use evdev::KeyCode;
use lay::keyboard::is_typing_key;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AltShiftChord {
    pub(super) alt_right: bool,
    pub(super) shift_right: bool,
    pub(super) shift_second: bool,
}

#[derive(Default)]
pub(super) struct ShiftState {
    left: bool,
    right: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    left_alt: bool,
    right_alt: bool,
    left_meta: bool,
    right_meta: bool,
    // Occupied non-modifier positions only. An earlier command may still
    // be held at the first modifier. No text or past key order is retained.
    held_other: evdev::AttributeSet<KeyCode>,
    alt_shift_interrupted: bool,
}
impl ShiftState {
    pub(super) fn update(&mut self, key: KeyCode, value: i32) {
        let pressed = value != 0;
        match key {
            KeyCode::KEY_LEFTSHIFT => self.left = pressed,
            KeyCode::KEY_RIGHTSHIFT => self.right = pressed,
            KeyCode::KEY_LEFTCTRL => self.left_ctrl = pressed,
            KeyCode::KEY_RIGHTCTRL => self.right_ctrl = pressed,
            KeyCode::KEY_LEFTALT => self.left_alt = pressed,
            KeyCode::KEY_RIGHTALT => self.right_alt = pressed,
            KeyCode::KEY_LEFTMETA => self.left_meta = pressed,
            KeyCode::KEY_RIGHTMETA => self.right_meta = pressed,
            _ => {
                // Linux input-event-codes.h KEY_MAX. Synthetic input may
                // also contain unmapped keycodes outside this range.
                if key.code() <= 0x2ff {
                    if pressed {
                        self.held_other.insert(key);
                    } else {
                        self.held_other.remove(key);
                    }
                }
            }
        }
        if !self.any() && !self.alt_active() {
            self.alt_shift_interrupted = false;
        } else if !matches!(
            key,
            KeyCode::KEY_LEFTALT
                | KeyCode::KEY_RIGHTALT
                | KeyCode::KEY_LEFTSHIFT
                | KeyCode::KEY_RIGHTSHIFT
        ) {
            self.alt_shift_interrupted = true;
        }
    }

    // Called after update() has recorded the current press. No key order
    // or text is retained beyond the existing occupied positions.
    pub(super) fn only_pressed_key(&self, key: KeyCode) -> bool {
        (!self.left || key == KeyCode::KEY_LEFTSHIFT)
            && (!self.right || key == KeyCode::KEY_RIGHTSHIFT)
            && (!self.left_ctrl || key == KeyCode::KEY_LEFTCTRL)
            && (!self.right_ctrl || key == KeyCode::KEY_RIGHTCTRL)
            && (!self.left_alt || key == KeyCode::KEY_LEFTALT)
            && (!self.right_alt || key == KeyCode::KEY_RIGHTALT)
            && !self.meta_active()
            && self.held_other.iter().all(|pressed| pressed == key)
    }

    pub(super) fn plain_alt_shift(&self) -> bool {
        !self.alt_shift_interrupted
            && !self.ctrl_active()
            && !self.meta_active()
            && self.held_other.iter().next().is_none()
    }

    pub(super) fn alt_shift_chord(&self, second_key: KeyCode) -> Option<AltShiftChord> {
        (self.left != self.right && self.left_alt != self.right_alt).then_some(AltShiftChord {
            alt_right: self.right_alt,
            shift_right: self.right,
            shift_second: matches!(second_key, KeyCode::KEY_LEFTSHIFT | KeyCode::KEY_RIGHTSHIFT),
        })
    }

    pub(super) fn clear_shifts(&mut self) {
        self.left = false;
        self.right = false;
        if !self.alt_active() {
            self.alt_shift_interrupted = false;
        }
    }

    pub(super) fn any(&self) -> bool {
        self.left || self.right
    }

    pub(super) fn shortcut_active(&self) -> bool {
        self.left_ctrl
            || self.right_ctrl
            || self.left_alt
            || self.right_alt
            || self.left_meta
            || self.right_meta
    }

    pub(super) fn ctrl_active(&self) -> bool {
        self.left_ctrl || self.right_ctrl
    }

    pub(super) fn alt_active(&self) -> bool {
        self.left_alt || self.right_alt
    }

    pub(super) fn meta_active(&self) -> bool {
        self.left_meta || self.right_meta
    }

    pub(super) fn any_modifier_active(&self) -> bool {
        self.any() || self.shortcut_active()
    }
}

pub(super) fn single_hotkey_keycode(id: &str) -> Option<KeyCode> {
    match id {
        "single-lshift" => Some(KeyCode::KEY_LEFTSHIFT),
        "single-rshift" => Some(KeyCode::KEY_RIGHTSHIFT),
        "single-lctrl" => Some(KeyCode::KEY_LEFTCTRL),
        "single-rctrl" => Some(KeyCode::KEY_RIGHTCTRL),
        "single-lalt" => Some(KeyCode::KEY_LEFTALT),
        "single-ralt" => Some(KeyCode::KEY_RIGHTALT),
        "single-pause" => Some(KeyCode::KEY_PAUSE),
        "caps-lock" => Some(KeyCode::KEY_CAPSLOCK),
        _ => None,
    }
}

/// FSM for an exact press-release-press-release trigger sequence.
///
/// Hold duration is irrelevant. Another key press cancels the sequence, which
/// keeps Shift+letter and other modifier uses out of the manual-toggle route.
/// The second release returns the machine to Idle immediately. Every next
/// complete press-release-press-release sequence is another toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DShiftState {
    Idle,
    FirstPress,
    WaitingSecond { first_release: Instant },
    SecondPress,
    AdditionalPress,
    CancelledUntilRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DShiftRelease {
    None,
    Double,
    Additional,
}

impl DShiftState {
    pub(super) fn trigger_press(&mut self, now: Instant, window: std::time::Duration) {
        *self = match *self {
            Self::Idle => Self::FirstPress,
            Self::WaitingSecond { first_release }
                if now.duration_since(first_release) <= window =>
            {
                Self::SecondPress
            }
            Self::WaitingSecond { .. } => Self::FirstPress,
            state => state,
        };
    }

    pub(super) fn trigger_release(&mut self, now: Instant) -> DShiftRelease {
        match *self {
            Self::FirstPress => {
                *self = Self::WaitingSecond { first_release: now };
                DShiftRelease::None
            }
            Self::SecondPress => {
                *self = Self::Idle;
                DShiftRelease::Double
            }
            Self::AdditionalPress => {
                *self = Self::Idle;
                DShiftRelease::Additional
            }
            _ => {
                *self = Self::Idle;
                DShiftRelease::None
            }
        }
    }

    pub(super) fn begin_additional_press(&mut self) {
        *self = Self::AdditionalPress;
    }

    pub(super) fn cancel(&mut self) {
        *self = Self::Idle;
    }

    pub(super) fn cancel_until_release(&mut self) {
        *self = Self::CancelledUntilRelease;
    }

    pub(super) fn is_idle(self) -> bool {
        self == Self::Idle
    }
}

/// Ordinary Space is delivered/accounted by its existing caller. This only
/// observes complete physical taps in the same FSM, including grab queues.
pub(super) fn observe_double_space(
    state: &mut DShiftState,
    key: KeyCode,
    value: i32,
    modifiers_active: bool,
    now: Instant,
    window: std::time::Duration,
) -> bool {
    if key != KeyCode::KEY_SPACE || modifiers_active {
        if value != 0 || modifiers_active {
            if matches!(
                state,
                DShiftState::FirstPress
                    | DShiftState::SecondPress
                    | DShiftState::CancelledUntilRelease
            ) {
                state.cancel_until_release();
            } else {
                state.cancel();
            }
        }
        return false;
    }
    match value {
        1 => state.trigger_press(now, window),
        2 => state.cancel_until_release(),
        0 => return state.trigger_release(now) == DShiftRelease::Double,
        _ => {}
    }
    false
}

#[cfg(test)]
mod double_space_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn complete_space_pairs_fire_once_per_pair_without_a_delay() {
        for taps in [1, 2, 4, 10] {
            let mut state = DShiftState::Idle;
            let start = Instant::now();
            let mut commands = 0;
            for tap in 0..taps {
                assert!(!observe_double_space(
                    &mut state,
                    KeyCode::KEY_SPACE,
                    1,
                    false,
                    start + Duration::from_millis(tap * 20),
                    Duration::from_millis(250)
                ));
                commands += usize::from(observe_double_space(
                    &mut state,
                    KeyCode::KEY_SPACE,
                    0,
                    false,
                    start + Duration::from_millis(tap * 20 + 10),
                    Duration::from_millis(250),
                ));
                assert_eq!(commands, (tap as usize).div_ceil(2));
            }
            assert_eq!(commands, taps as usize / 2);
        }
    }

    #[test]
    fn repeat_modifiers_interleaving_and_timeout_cancel_only_the_space_gesture() {
        for interrupted in [0, 1, 2, 3] {
            let mut state = DShiftState::Idle;
            let now = Instant::now();
            let window = Duration::from_millis(250);
            assert!(!observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                1,
                false,
                now,
                window
            ));
            if interrupted == 0 {
                assert!(!observe_double_space(
                    &mut state,
                    KeyCode::KEY_SPACE,
                    2,
                    false,
                    now,
                    window
                ));
                assert!(!observe_double_space(
                    &mut state,
                    KeyCode::KEY_SPACE,
                    1,
                    false,
                    now,
                    window
                ));
            }
            assert!(!observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                0,
                false,
                now,
                window
            ));
            if interrupted == 1 {
                assert!(!observe_double_space(
                    &mut state,
                    KeyCode::KEY_A,
                    1,
                    false,
                    now,
                    window
                ));
            }
            if interrupted == 2 {
                assert!(!observe_double_space(
                    &mut state,
                    KeyCode::KEY_LEFTSHIFT,
                    1,
                    true,
                    now,
                    window
                ));
            }
            let later = now + Duration::from_millis(if interrupted == 3 { 251 } else { 20 });
            assert!(!observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                1,
                false,
                later,
                window
            ));
            assert!(!observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                0,
                false,
                later,
                window
            ));
            assert!(!observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                1,
                false,
                later,
                window
            ));
            assert!(observe_double_space(
                &mut state,
                KeyCode::KEY_SPACE,
                0,
                false,
                later,
                window
            ));
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MultiTapPending {
    pub(super) tap_count: u8,
    pub(super) last_release: Instant,
}

pub(super) fn multi_tap_scope_for_taps(taps: u8) -> Option<usize> {
    match taps {
        0 | 1 => None,
        2 => Some(1),
        3 => Some(2),
        _ => Some(3),
    }
}

// ─── Word boundary детекция ─────────────────────────────────

pub(super) fn is_hard_boundary(key: KeyCode) -> bool {
    use KeyCode as K;
    matches!(
        key,
        K::KEY_ENTER
            | K::KEY_TAB
            | K::KEY_ESC
            | K::KEY_LEFT
            | K::KEY_RIGHT
            | K::KEY_UP
            | K::KEY_DOWN
            | K::KEY_HOME
            | K::KEY_END
            | K::KEY_PAGEUP
            | K::KEY_PAGEDOWN
            | K::KEY_BACKSPACE
            | K::KEY_DELETE
    )
}

pub(super) fn should_ignore_buffer_key(key: KeyCode, modifiers: &ShiftState) -> bool {
    modifiers.shortcut_active() && is_typing_key(key)
}

pub(super) fn should_schedule_typing_assist_after_space(
    active: bool,
    suppress_once: &mut bool,
) -> bool {
    if !active {
        return false;
    }
    if *suppress_once {
        *suppress_once = false;
        return false;
    }
    true
}

pub(super) fn should_run_typing_assist_on_space_release(
    pending: bool,
    active: bool,
    shift_active: bool,
    buffer_empty: bool,
) -> bool {
    pending && active && !shift_active && !buffer_empty
}

pub(super) fn should_run_deferred_typing_assist_after_space(
    pending: bool,
    active: bool,
    shift_active: bool,
) -> bool {
    pending && active && !shift_active
}
