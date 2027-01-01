use evdev::{AttributeSet, EventType, InputEvent, KeyCode};
use std::os::fd::{AsRawFd, RawFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::layout_controller::{call_voice_gesture, voice_gesture_connection};
use super::{DShiftRelease, DShiftState, Device, ForceLayoutHotkeys, ShiftState};

const TAP_MAX: Duration = Duration::from_millis(200);
const SECOND_TAP_WINDOW: Duration = Duration::from_millis(250);
const MAX_DISPATCH_AGE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VoiceTrigger {
    Ctrl,
    Alt,
}

impl VoiceTrigger {
    fn key(self) -> KeyCode {
        match self {
            Self::Ctrl => KeyCode::KEY_LEFTCTRL,
            Self::Alt => KeyCode::KEY_LEFTALT,
        }
    }

    fn begin_action(self) -> &'static str {
        match self {
            Self::Ctrl => "begin-double-ctrl",
            Self::Alt => "begin-double-alt",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GestureAction {
    Begin(VoiceTrigger),
    Confirm,
    Cancel,
}

struct VoiceSequence {
    taps: DShiftState,
    trigger: Option<VoiceTrigger>,
    attempt: Option<u64>,
    pressed_at: Option<Instant>,
}

impl Default for VoiceSequence {
    fn default() -> Self {
        Self {
            taps: DShiftState::Idle,
            trigger: None,
            attempt: None,
            pressed_at: None,
        }
    }
}

impl VoiceSequence {
    fn cancel(&mut self, mut emit: impl FnMut(GestureAction, u64)) {
        if let Some(attempt) = self.attempt.take() {
            emit(GestureAction::Cancel, attempt);
        }
        self.pressed_at = None;
        match self.taps {
            DShiftState::FirstPress
            | DShiftState::SecondPress
            | DShiftState::CancelledUntilRelease => {
                self.taps.cancel_until_release();
            }
            _ => *self = Self::default(),
        }
    }

    fn observe(
        &mut self,
        key: KeyCode,
        trigger: Option<VoiceTrigger>,
        value: i32,
        standalone: bool,
        (at, timestamp): (Instant, u64),
        mut emit: impl FnMut(GestureAction, u64),
    ) {
        if self.trigger.is_some_and(|active| active.key() != key) {
            self.cancel(&mut emit);
            if !self.taps.is_idle() {
                return;
            }
        }
        let Some(trigger) = trigger else {
            return;
        };

        match value {
            1 if standalone
                && self.pressed_at.is_none()
                && self.taps != DShiftState::CancelledUntilRelease =>
            {
                self.taps.trigger_press(at, SECOND_TAP_WINDOW);
                if self.taps == DShiftState::FirstPress {
                    if let Some(previous) = self.attempt.replace(timestamp) {
                        emit(GestureAction::Cancel, previous);
                    }
                    self.trigger = Some(trigger);
                    emit(GestureAction::Begin(trigger), timestamp);
                }
                self.pressed_at = Some(at);
            }
            0 => {
                let short_tap = self
                    .pressed_at
                    .take()
                    .and_then(|press| at.checked_duration_since(press))
                    .is_some_and(|held| held <= TAP_MAX);
                if standalone && short_tap {
                    if self.taps.trigger_release(at) == DShiftRelease::Double {
                        if let Some(attempt) = self.attempt {
                            emit(GestureAction::Confirm, attempt);
                        }
                        *self = Self::default();
                    }
                } else {
                    self.cancel(&mut emit);
                    *self = Self::default();
                }
            }
            _ => {
                self.cancel(&mut emit);
                self.trigger = Some(trigger);
                self.taps.cancel_until_release();
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GestureScope {
    source: u64,
    field: u64,
}

impl GestureScope {
    fn available(self) -> bool {
        self.source % 2 == 1
    }
}

struct GestureSession {
    source: AtomicU64,
    field: Arc<AtomicU64>,
}

impl GestureSession {
    fn scope(&self) -> GestureScope {
        GestureScope {
            source: self.source.load(Ordering::Acquire),
            field: self.field.load(Ordering::Acquire),
        }
    }
}

struct GestureRequest {
    action: GestureAction,
    attempt: u64,
    scope: GestureScope,
}

#[derive(Clone)]
pub(super) struct VoiceGestureDispatch {
    requests: SyncSender<GestureRequest>,
    session: Arc<GestureSession>,
}

impl VoiceGestureDispatch {
    pub(super) fn start(field_context_epoch: Arc<AtomicU64>) -> std::io::Result<Self> {
        let (requests, receiver) = mpsc::sync_channel(4);
        let session = Arc::new(GestureSession {
            source: AtomicU64::new(0),
            field: field_context_epoch,
        });
        let worker_session = Arc::clone(&session);
        std::thread::Builder::new()
            .name("lay-voice-gesture".into())
            .spawn(move || dispatch_requests(receiver, worker_session))?;
        Ok(Self { requests, session })
    }

    // Independent evdev listener queues cannot attest one ordered keyboard stream.
    // The device supervisor is the sole writer and bumps the revision on each change.
    pub(super) fn set_single_keyboard(&self, available: bool) {
        let source = self.session.source.load(Ordering::Relaxed);
        if (source % 2 == 1) != available {
            self.session
                .source
                .store(source.wrapping_add(1), Ordering::Release);
        }
    }

    fn submit(&self, action: GestureAction, attempt: u64, scope: GestureScope) {
        let _ = self.requests.try_send(GestureRequest {
            action,
            attempt,
            scope,
        });
    }
}

fn dispatch_requests(receiver: Receiver<GestureRequest>, session: Arc<GestureSession>) {
    let mut pending = None;
    while let Ok(request) = receiver.recv() {
        let id = request.attempt;
        let scope_current = || {
            request.scope.available()
                && request.scope == session.scope()
                && monotonic_micros()
                    .and_then(|now| now.checked_sub(id))
                    .is_some_and(|age| Duration::from_micros(age) <= MAX_DISPATCH_AGE)
        };
        match request.action {
            GestureAction::Begin(trigger) => {
                cancel_pending(pending.take());
                if scope_current() {
                    if let Ok(connection) = voice_gesture_connection() {
                        match call_voice_gesture(&connection, trigger.begin_action(), id) {
                            Ok(true) => pending = Some((id, connection)),
                            Ok(false) => {}
                            Err(_) => cancel_pending(Some((id, connection))),
                        }
                    }
                }
            }
            GestureAction::Confirm | GestureAction::Cancel => {
                let Some((id, connection)) = pending.take_if(|(active, _)| *active == id) else {
                    continue;
                };
                if request.action == GestureAction::Confirm && scope_current() {
                    let _ = call_voice_gesture(&connection, "confirm", id);
                } else {
                    cancel_pending(Some((id, connection)));
                }
            }
        }
    }
    cancel_pending(pending);
}

fn cancel_pending(pending: Option<(u64, zbus::Connection)>) {
    if let Some((id, connection)) = pending {
        let _ = call_voice_gesture(&connection, "cancel", id);
    }
}

pub(super) struct VoiceGestureInput {
    dispatch: VoiceGestureDispatch,
    scope: GestureScope,
    permitted: [Option<VoiceTrigger>; 2],
    sequence: VoiceSequence,
    clock_origin: (Instant, u64),
    last_timestamp: u64,
    initially_held: Option<AttributeSet<KeyCode>>,
}

impl VoiceGestureInput {
    pub(super) fn new(
        dispatch: VoiceGestureDispatch,
        device: &Device,
        manual_trigger: KeyCode,
        force_hotkeys: &ForceLayoutHotkeys,
    ) -> Option<Self> {
        let permitted = [VoiceTrigger::Ctrl, VoiceTrigger::Alt].map(|trigger| {
            (trigger.key() != manual_trigger && !force_hotkeys.claims_key(trigger.key()))
                .then_some(trigger)
        });
        if permitted == [None, None] || !use_monotonic_evdev_clock(device.as_raw_fd()) {
            return None;
        }
        Some(Self {
            scope: dispatch.session.scope(),
            dispatch,
            permitted,
            sequence: VoiceSequence::default(),
            clock_origin: (Instant::now(), monotonic_micros()?),
            last_timestamp: 0,
            initially_held: device.get_key_state().ok(),
        })
    }

    fn invalidate(&mut self) {
        let scope = self.scope;
        let dispatch = &self.dispatch;
        self.sequence
            .cancel(|action, attempt| dispatch.submit(action, attempt, scope));
    }

    pub(super) fn reset(&mut self, device: &Device) {
        self.invalidate();
        self.sequence = VoiceSequence::default();
        if let Some(now) = monotonic_micros() {
            self.last_timestamp = now;
        }
        self.initially_held = device.get_key_state().ok();
    }

    pub(super) fn sync_scope(&mut self) {
        let scope = self.dispatch.session.scope();
        if scope != self.scope {
            self.invalidate();
            self.scope = scope;
        }
    }

    pub(super) fn observe(&mut self, event: &InputEvent, device: &Device, shifts: &ShiftState) {
        let is_key = event.event_type() == EventType::KEY;
        let value = event.value();
        let key = KeyCode::new(event.code());
        let trigger = self
            .permitted
            .iter()
            .flatten()
            .copied()
            .find(|tap| is_key && tap.key() == key);
        let releases_initial_key = is_key
            && value == 0
            && self
                .initially_held
                .as_ref()
                .is_some_and(|held| held.contains(key));
        if self.sequence.trigger.is_none()
            && !releases_initial_key
            && (trigger.is_none() || value != 1)
        {
            return;
        }
        self.sync_scope();
        let Some(stamp) = self
            .event_time(event)
            .filter(|(_, stamp)| *stamp >= self.last_timestamp)
        else {
            // evdev emits wall-clock compensation after a SYN_DROPPED.
            self.reset(device);
            return;
        };
        self.last_timestamp = stamp.1;
        if let Some(held) = self
            .initially_held
            .as_mut()
            .filter(|_| releases_initial_key)
        {
            held.remove(key);
        }
        if !is_key {
            return;
        }
        let standalone = self.scope.available()
            && shifts.only_pressed_key(key)
            && self
                .initially_held
                .as_ref()
                .is_some_and(|held| held.iter().all(|pressed| pressed == key));
        let scope = self.scope;
        let dispatch = &self.dispatch;
        self.sequence
            .observe(key, trigger, value, standalone, stamp, |action, attempt| {
                dispatch.submit(action, attempt, scope);
            });
    }

    fn event_time(&self, event: &InputEvent) -> Option<(Instant, u64)> {
        let since_epoch = event
            .timestamp()
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?;
        let timestamp = u64::try_from(since_epoch.as_micros()).ok()?;
        let (origin, origin_timestamp) = self.clock_origin;
        let offset = Duration::from_micros(timestamp.checked_sub(origin_timestamp)?);
        let at = origin.checked_add(offset)?;
        let age = Instant::now().checked_duration_since(at)?;
        (age <= MAX_DISPATCH_AGE).then_some((at, timestamp))
    }
}

impl Drop for VoiceGestureInput {
    fn drop(&mut self) {
        self.invalidate();
    }
}

fn use_monotonic_evdev_clock(fd: RawFd) -> bool {
    const EVIOCSCLOCKID: libc::Ioctl = libc::_IOW::<libc::c_int>(b'E' as u32, 0xA0);
    let clock = libc::CLOCK_MONOTONIC;
    // The ioctl changes this reader's timestamp encoding; existing callers use key/value only.
    (unsafe { libc::ioctl(fd, EVIOCSCLOCKID, &clock as *const libc::c_int) }) == 0
}

fn monotonic_micros() -> Option<u64> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // CLOCK_MONOTONIC shares the evdev and GLib monotonic timebase.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
        return None;
    }
    let seconds = u64::try_from(time.tv_sec).ok()?;
    let micros = u64::try_from(time.tv_nsec).ok()? / 1_000;
    Some(seconds * 1_000_000 + micros)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: KeyCode = KeyCode::KEY_LEFTCTRL;
    const RIGHT: KeyCode = KeyCode::KEY_RIGHTCTRL;
    const ALT: KeyCode = KeyCode::KEY_LEFTALT;

    fn actions(events: &[(u64, KeyCode, i32)]) -> Vec<(GestureAction, u64)> {
        let start = Instant::now();
        let mut sequence = VoiceSequence::default();
        let mut shifts = ShiftState::default();
        let mut actions = Vec::new();
        for &(millis, key, value) in events {
            shifts.update(key, value);
            let trigger = match key {
                LEFT => Some(VoiceTrigger::Ctrl),
                ALT => Some(VoiceTrigger::Alt),
                _ => None,
            };
            sequence.observe(
                key,
                trigger,
                value,
                shifts.only_pressed_key(key),
                (start + Duration::from_millis(millis), 1 + millis * 1_000),
                |action, attempt| actions.push((action, attempt)),
            );
        }
        actions
    }

    #[test]
    fn td626_each_pair_is_consumed_on_the_second_release() {
        let taps = [
            (0, LEFT, 1),
            (20, LEFT, 0),
            (40, LEFT, 1),
            (60, LEFT, 0),
            (80, LEFT, 1),
            (100, LEFT, 0),
            (120, LEFT, 1),
            (140, LEFT, 0),
        ];
        let first = (GestureAction::Begin(VoiceTrigger::Ctrl), 1);
        let second = (GestureAction::Begin(VoiceTrigger::Ctrl), 80_001);
        assert_eq!(actions(&taps[..3]), [first]);
        assert_eq!(
            actions(&taps[..6]),
            [first, (GestureAction::Confirm, 1), second]
        );
        assert_eq!(
            actions(&taps),
            [
                first,
                (GestureAction::Confirm, 1),
                second,
                (GestureAction::Confirm, 80_001)
            ]
        );
    }

    #[test]
    fn td626_hold_and_gap_thresholds_are_inclusive() {
        for (first, gap, second) in [
            (199, 249, 199),
            (200, 250, 200),
            (201, 250, 200),
            (200, 251, 200),
            (200, 250, 201),
        ] {
            let taps = [
                (0, LEFT, 1),
                (first, LEFT, 0),
                (first + gap, LEFT, 1),
                (first + gap + second, LEFT, 0),
            ];
            assert_eq!(
                actions(&taps)
                    .iter()
                    .any(|(action, _)| *action == GestureAction::Confirm),
                first <= 200 && gap <= 250 && second <= 200,
                "first={first}, gap={gap}, second={second}"
            );
        }
    }

    #[test]
    fn td626_shortcuts_repeats_and_other_modifiers_cannot_complete_a_pair() {
        let c = KeyCode::KEY_C;
        let v = KeyCode::KEY_V;
        let shift = KeyCode::KEY_LEFTSHIFT;
        for invalid in [
            vec![
                (0, LEFT, 1),
                (10, c, 1),
                (20, c, 0),
                (30, LEFT, 0),
                (40, LEFT, 1),
                (50, v, 1),
                (60, v, 0),
                (70, LEFT, 0),
            ],
            vec![
                (0, shift, 1),
                (10, LEFT, 1),
                (20, LEFT, 0),
                (30, shift, 0),
                (40, LEFT, 1),
                (50, LEFT, 0),
            ],
            vec![
                (0, LEFT, 1),
                (10, LEFT, 2),
                (20, LEFT, 0),
                (30, LEFT, 1),
                (40, LEFT, 0),
            ],
            vec![
                (0, LEFT, 1),
                (10, LEFT, 0),
                (20, RIGHT, 1),
                (30, RIGHT, 0),
                (40, LEFT, 1),
                (50, LEFT, 0),
            ],
            vec![
                (0, LEFT, 1),
                (10, LEFT, 0),
                (20, LEFT, 1),
                (30, shift, 1),
                (40, v, 1),
                (50, v, 0),
                (60, shift, 0),
                (70, LEFT, 0),
            ],
            vec![
                (0, LEFT, 1),
                (10, LEFT, 0),
                (20, LEFT, 1),
                (30, ALT, 1),
                (40, ALT, 0),
                (50, LEFT, 0),
            ],
        ] {
            assert!(actions(&invalid)
                .iter()
                .all(|(action, _)| *action != GestureAction::Confirm));
        }
        assert_eq!(
            actions(&[(0, ALT, 1), (30, ALT, 0), (60, ALT, 1), (90, ALT, 0)]),
            [
                (GestureAction::Begin(VoiceTrigger::Alt), 1),
                (GestureAction::Confirm, 1),
            ]
        );
    }

    #[test]
    fn td626_scope_loss_cancels_the_matching_attempt_and_requires_release() {
        let start = Instant::now();
        let mut sequence = VoiceSequence::default();
        let mut actions = Vec::new();
        let mut emit = |action, attempt| actions.push((action, attempt));
        sequence.observe(
            LEFT,
            Some(VoiceTrigger::Ctrl),
            1,
            true,
            (start, 1),
            &mut emit,
        );
        sequence.cancel(&mut emit);
        for (millis, value) in [(10, 1), (20, 0), (30, 1), (40, 0), (50, 1), (60, 0)] {
            sequence.observe(
                LEFT,
                Some(VoiceTrigger::Ctrl),
                value,
                true,
                (start + Duration::from_millis(millis), 1 + millis * 1_000),
                &mut emit,
            );
        }
        assert_eq!(
            actions,
            [
                (GestureAction::Begin(VoiceTrigger::Ctrl), 1),
                (GestureAction::Cancel, 1),
                (GestureAction::Begin(VoiceTrigger::Ctrl), 30_001),
                (GestureAction::Confirm, 30_001),
            ]
        );
    }
}
