use evdev::{AttributeSet, EventType, InputEvent, KeyCode};
use std::os::fd::{AsRawFd, RawFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use super::layout_controller::{call_voice_gesture, voice_gesture_connection};
use super::{DShiftRelease, DShiftState, Device, ForceLayoutHotkeys, ShiftState};

#[path = "voice_peers.rs"]
mod voice_peers;
use voice_peers::VoiceKeyboards;
pub(super) use voice_peers::VoicePeer;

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

#[derive(Default)]
struct GestureFieldContext {
    revision: AtomicU64,
    focus: Mutex<Option<(Option<String>, bool)>>,
}

impl GestureFieldContext {
    fn observe_focus(&self, identity: Option<&str>, ignored: bool) {
        let Ok(mut focus) = self.focus.lock() else {
            self.invalidate();
            return;
        };
        if focus
            .as_ref()
            .is_some_and(|(previous, previously_ignored)| {
                previous.as_deref() == identity && *previously_ignored == ignored
            })
        {
            return;
        }
        // Every input listener receives the same desktop focus separately.
        // Consecutive identical receipts describe one transition for voice.
        self.invalidate();
        *focus = Some((identity.map(str::to_owned), ignored));
    }

    fn invalidate(&self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
    }

    fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
}

struct GestureSession {
    keyboards: VoiceKeyboards,
    field: GestureFieldContext,
}

impl GestureSession {
    fn scope(&self) -> GestureScope {
        GestureScope {
            source: self.keyboards.revision(),
            field: self.field.revision(),
        }
    }
}

struct GestureRequest {
    owner: Arc<VoicePeer>,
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
    pub(super) fn start() -> std::io::Result<Self> {
        let (requests, receiver) = mpsc::sync_channel(4);
        let session = Arc::new(GestureSession {
            keyboards: VoiceKeyboards::default(),
            field: GestureFieldContext::default(),
        });
        let worker_session = Arc::clone(&session);
        std::thread::Builder::new()
            .name("lay-voice-gesture".into())
            .spawn(move || dispatch_requests(receiver, worker_session))?;
        Ok(Self { requests, session })
    }

    pub(super) fn set_keyboards(&self, keyboards: Vec<Arc<VoicePeer>>) {
        self.session.keyboards.set(keyboards);
    }

    pub(super) fn observe_focus(&self, identity: Option<&str>, ignored: bool) {
        self.session.field.observe_focus(identity, ignored);
    }

    pub(super) fn invalidate_field(&self) {
        self.session.field.invalidate();
    }

    fn submit(
        &self,
        owner: &Arc<VoicePeer>,
        action: GestureAction,
        attempt: u64,
        scope: GestureScope,
    ) {
        let _ = self.requests.try_send(GestureRequest {
            owner: Arc::clone(owner),
            action,
            attempt,
            scope,
        });
    }
}

struct PendingGesture {
    attempt: u64,
    owner: Arc<VoicePeer>,
    connection: zbus::Connection,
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
                && session
                    .keyboards
                    .admits(request.scope.source, &request.owner, id)
                && request.scope == session.scope()
        };
        match request.action {
            GestureAction::Begin(trigger) => {
                if scope_current() {
                    cancel_pending(pending.take());
                    if let Ok(connection) = voice_gesture_connection() {
                        let prepared = PendingGesture {
                            attempt: id,
                            owner: Arc::clone(&request.owner),
                            connection,
                        };
                        if scope_current() {
                            match call_voice_gesture(
                                &prepared.connection,
                                trigger.begin_action(),
                                id,
                            ) {
                                Ok(true) => pending = Some(prepared),
                                Ok(false) => {}
                                Err(_) => cancel_pending(Some(prepared)),
                            }
                        }
                    }
                }
            }
            GestureAction::Confirm | GestureAction::Cancel => {
                let Some(prepared) = pending.take_if(|active| {
                    active.attempt == id && Arc::ptr_eq(&active.owner, &request.owner)
                }) else {
                    continue;
                };
                if request.action == GestureAction::Confirm && scope_current() {
                    let _ = call_voice_gesture(&prepared.connection, "confirm", id);
                } else {
                    cancel_pending(Some(prepared));
                }
            }
        }
    }
    cancel_pending(pending);
}

fn cancel_pending(pending: Option<PendingGesture>) {
    if let Some(pending) = pending {
        let _ = call_voice_gesture(&pending.connection, "cancel", pending.attempt);
    }
}

pub(super) struct VoiceGestureInput {
    dispatch: VoiceGestureDispatch,
    peer: Arc<VoicePeer>,
    peer_activity: Option<u64>,
    peer_needs_stamp: bool,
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
        peer: Arc<VoicePeer>,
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
        let clock_origin = (Instant::now(), monotonic_micros()?);
        let initially_held = device.get_key_state().ok();
        peer.activate();
        Some(Self {
            scope: dispatch.session.scope(),
            dispatch,
            peer,
            peer_activity: None,
            peer_needs_stamp: true,
            permitted,
            sequence: VoiceSequence::default(),
            clock_origin,
            last_timestamp: 0,
            initially_held,
        })
    }

    pub(super) fn begin_read(&self) {
        self.peer.busy();
    }

    pub(super) fn note_activity(&mut self) {
        self.peer_needs_stamp = true;
    }

    pub(super) fn settle_peer(&mut self, device: &Device) {
        if self.peer_needs_stamp {
            self.peer_activity = monotonic_micros();
            self.peer_needs_stamp = self.peer_activity.is_none();
        }
        // evdev tracks occupied keys through the normal reader. Also require
        // the initial key snapshot to be known and its keys released.
        let Device::Evdev(device) = device else {
            return;
        };
        let initial_clear = self
            .initially_held
            .as_ref()
            .is_some_and(|held| held.iter().next().is_none());
        let clear = initial_clear
            && device
                .cached_state()
                .key_vals()
                .is_some_and(|keys| keys.iter().next().is_none());
        self.peer.idle(self.peer_activity.filter(|_| clear));
    }

    fn invalidate(&mut self) {
        let scope = self.scope;
        let dispatch = &self.dispatch;
        self.sequence
            .cancel(|action, attempt| dispatch.submit(&self.peer, action, attempt, scope));
    }

    pub(super) fn reset(&mut self, device: &Device) {
        self.peer.busy();
        self.note_activity();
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
                dispatch.submit(&self.peer, action, attempt, scope);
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
        self.peer.deactivate();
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
    fn td659_peer_focus_receipt_preserves_the_pending_pair() {
        use std::os::unix::net::UnixStream;

        let (keyboard_fd, _keyboard_events) = UnixStream::pair().unwrap();
        let (receiver_fd, _receiver_events) = UnixStream::pair().unwrap();
        let keyboard = Arc::new(VoicePeer::new(&keyboard_fd).unwrap());
        let receiver = Arc::new(VoicePeer::new(&receiver_fd).unwrap());
        keyboard.activate();
        receiver.activate();
        receiver.idle(Some(0));
        let session = GestureSession {
            keyboards: VoiceKeyboards::default(),
            field: GestureFieldContext::default(),
        };
        session.keyboards.set(vec![Arc::clone(&keyboard), receiver]);
        session.field.observe_focus(Some("previous-window"), false);
        session.field.observe_focus(Some("focused-window"), false);
        let armed = session.scope();
        assert!(armed.available());
        assert!(session.keyboards.admits(armed.source, &keyboard, 1));
        let mut sequence = VoiceSequence::default();
        let mut actions = Vec::new();
        let start = Instant::now();
        for (millis, value) in [(0, 1), (20, 0), (40, 1), (60, 0)] {
            if millis == 40 {
                // The idle receiver reaches the same focus after the first tap.
                session.field.observe_focus(Some("focused-window"), false);
                assert!(session.scope() == armed);
                assert!(session.keyboards.admits(armed.source, &keyboard, 1));
            }
            sequence.observe(
                LEFT,
                Some(VoiceTrigger::Ctrl),
                value,
                true,
                (start + Duration::from_millis(millis), 1 + millis * 1_000),
                |action, attempt| actions.push((action, attempt)),
            );
        }
        assert_eq!(
            actions,
            [
                (GestureAction::Begin(VoiceTrigger::Ctrl), 1),
                (GestureAction::Confirm, 1),
            ]
        );
    }

    #[test]
    fn td659_real_focus_changes_and_other_field_invalidations_revoke_voice_scope() {
        let field = GestureFieldContext::default();
        field.observe_focus(Some("a"), false);
        let original = field.revision();
        field.observe_focus(Some("b"), false);
        let second = field.revision();
        assert_eq!(second, original + 1);
        field.observe_focus(Some("a"), false);
        let returned = field.revision();
        assert_eq!(returned, second + 1);
        field.observe_focus(Some("a"), true);
        let ignored = field.revision();
        assert_eq!(ignored, returned + 1);
        field.observe_focus(Some("a"), true);
        assert_eq!(field.revision(), ignored);
        field.invalidate();
        assert_eq!(field.revision(), ignored + 1);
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
    fn td656_right_ctrl_does_not_claim_a_voice_pair() {
        let right = [
            (0, RIGHT, 1),
            (20, RIGHT, 0),
            (40, RIGHT, 1),
            (60, RIGHT, 0),
        ];
        assert!(actions(&right).is_empty());
    }

    #[test]
    fn td659_taps_on_separate_keyboards_never_complete_one_sequence() {
        let first = actions(&[(0, LEFT, 1), (20, LEFT, 0)]);
        let second = actions(&[(40, LEFT, 1), (60, LEFT, 0)]);
        assert_eq!(first, [(GestureAction::Begin(VoiceTrigger::Ctrl), 1)]);
        assert_eq!(second, [(GestureAction::Begin(VoiceTrigger::Ctrl), 40_001)]);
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
