//! Actual document observations for widgets without an IBus text callback.
//!
//! This adapter owns transport resources only. The existing admission token,
//! desktop adapter, transition verifier and local executor retain authority.
#[path = "native_document/bus.rs"]
mod bus;
#[path = "chrome/completion_list.rs"]
mod chrome_completion_list;
#[path = "chrome/line_break.rs"]
mod chrome_line_break;
#[path = "chrome/observation.rs"]
mod client_observation;
#[path = "chrome/presentation.rs"]
mod client_presentation;
#[path = "firefox/hint_geometry.rs"]
mod firefox_hint_geometry;
#[path = "firefox/preedit_echo.rs"]
mod firefox_preedit_echo;
#[path = "firefox/presentation.rs"]
mod firefox_presentation;
#[path = "firefox/spelling_return.rs"]
mod firefox_spelling_return;
#[path = "../gnome/correction_return.rs"]
pub(super) mod gnome_correction_return;
#[path = "../window_interaction/gtk_manual.rs"]
mod gtk_manual;
#[path = "native_document/observer.rs"]
mod observer;
#[path = "native_document/pair.rs"]
mod pair;
#[path = "native_document/preparation.rs"]
mod preparation;
#[path = "native_document/wezterm.rs"]
mod wezterm;
#[path = "native_document/writer.rs"]
mod writer;
pub(super) use wezterm::ManualLine;
pub(crate) use wezterm::{XimPair, XimSpellingReturn};
#[cfg(test)]
#[path = "native_document/tests.rs"]
mod tests;

#[cfg(test)]
impl crate::engine::LayIbusEngine {
    pub(crate) fn fragment_reply_test_fixture() -> (Self, zbus::Connection) {
        let (engine, binding) = tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        (engine, binding.connection)
    }
}

use super::desktop::FocusedWindow;
use super::SurroundingTextSnapshot;
use crate::context_admission::AdmissionToken;
use crate::engine::LayIbusEngine;
use client_observation::read_with_owned_append_resampling;
use std::future::{poll_fn, Future};
use std::task::Poll;
use std::time::{Duration, Instant};

// Equal to the existing bridge admission I/O budget. It is an adapter deadline,
// not a second admission timeout, retry loop or authority lifetime.
const IO_BUDGET: Duration = Duration::from_millis(20);
// Actual Chrome document observations include two canonical KWin reads and
// multiple native text round trips. Cold same-field traces have valid character
// bounds followed by two40ms deadline failures. Give that complete read80ms;
// this is a maximum wait, independent of admission and selection lifetimes.
const OBSERVATION_BUDGET: Duration = Duration::from_millis(80);
// Chrome may accept AddSelection before the exact range is observable. Native
// burst traces exceed 20 ms in that acknowledgement phase. Retain the complete
// range and foreground proof, with a separate bound; never retry a partial edit.
const SELECTION_BUDGET: Duration = Duration::from_millis(40);
const MAX_DOCUMENT_CHARS: i32 = 4096;
const MAX_APPLICATIONS: usize = 128;
type NativeResult<T> = Result<T, &'static str>;

#[path = "plasma_desktop.rs"]
mod plasma_desktop;

/// A blank GTK entry may not repeat an empty callback. Plasma Desktop
/// has no editable field at all. Neither observation authorizes an edit.
pub(super) async fn kde_confirm_layout_only(
    idle: bool,
    terminal_purpose: Option<u32>,
    writer_only: bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_millis(80);
    let result = bounded(deadline, async {
        let desktop = super::desktop::kde::observe_focused_window_until(deadline)?;
        let writer = terminal_purpose != Some(crate::engine::IBUS_INPUT_PURPOSE_TERMINAL)
            && writer::matches_writer_window(&desktop, deadline);
        if writer_only && !writer {
            return Err("writer_window_mismatch");
        }
        if writer {
            Box::pin(bus::confirm_empty_writer(desktop.clone())).await?;
        } else if let Some(class) = plasma_desktop::terminal_class(desktop.pid, terminal_purpose) {
            let pid = desktop.pid;
            if !blocking::unblock(move || plasma_desktop::terminal_focused(pid, class)).await {
                return Err("native_terminal_mismatch");
            }
        } else if terminal_purpose == Some(crate::engine::IBUS_INPUT_PURPOSE_TERMINAL) {
            // A terminal purpose is not proof of an editable document.
            return Err("native_terminal_unverified");
        } else if plasma_desktop::is_shell(desktop.pid) {
            let pid = desktop.pid;
            if !idle || !blocking::unblock(move || plasma_desktop::focused(pid)).await {
                return Err("native_not_idle_desktop");
            }
        } else {
            bus::confirm_empty_field(desktop.clone()).await?;
        }
        let current = super::desktop::kde::observe_focused_window_until(deadline)?;
        if !super::desktop::kde::same_native_window(&desktop, &current) {
            return Err("native_field_changed");
        }
        Ok(())
    })
    .await;
    if crate::trace::enabled() {
        crate::trace::record(format!(
            r#"{{"kind":"ibus_manual_toggle_empty","status":"{}"}}"#,
            result.as_ref().err().copied().unwrap_or("confirmed")
        ));
    }
    result.is_ok()
}

/// The caller binds and rechecks GNOME focus across the metadata read.
pub(super) async fn confirm_gnome_empty_field(
    desktop: FocusedWindow,
    line_break: bool,
) -> NativeResult<()> {
    bus::gnome_empty::confirm(desktop, line_break).await
}

pub(super) use bus::{VoiceEntry, VoiceRegistry, VoiceWatch, VoiceWitness};

/// Use the same focused editable object checks for a voice insertion. A
/// fresh accessibility read can corroborate an IBus activation, never grant it.
pub(super) async fn voice_entry(
    desktop: FocusedWindow,
    subscribe: bool,
    witness: Option<VoiceWitness>,
    registry: &VoiceRegistry,
) -> NativeResult<VoiceEntry> {
    bus::voice_entry(desktop, subscribe, witness, registry).await
}

pub(super) async fn voice_witness(
    desktop: FocusedWindow,
    registry: &VoiceRegistry,
) -> NativeResult<VoiceWitness> {
    bus::voice_witness(desktop, registry).await
}

pub(super) async fn verify_manual_selection(
    desktop: FocusedWindow,
    expected: &SurroundingTextSnapshot,
) -> NativeResult<Option<(u32, u32)>> {
    bus::verify_manual_selection(desktop, expected).await
}

impl LayIbusEngine {
    /// Just like an idle Enter, retire old evidence without asserting that
    /// the client inserted a newline. No text is sent by this observation.
    pub(crate) fn finish_kde_line_after_commit(&mut self) {
        if self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.composition.buffer.is_empty()
            && (self.uses_native_terminal_input() || self.kde_legacy_enter_retires_tail())
        {
            self.close_committed_tail_field();
        }
    }

    fn kde_legacy_enter_retires_tail(&self) -> bool {
        let context = &self.client_context;
        if !context.preedit_text_supported
            || context.content_purpose != 0
            || self.content_is_sensitive()
            || self.committed_tail.buffer.is_empty()
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
        {
            return false;
        }
        let Some(token) = self.live_context_token() else {
            return false;
        };
        // A terminal can commit preedit before KWin supplies cell geometry.
        let legacy_terminal = !context.surrounding_text_supported
            && !context.exact_surrounding_refresh_available
            && context.cursor_cell_width == 0
            && context.native_document_binding.is_none()
            && !context.surrounding_text_callback_observed
            && context.surrounding_text_snapshot.is_none();
        // Firefox sends its first callback only *after* the committed
        // Return. As with idle Return, retire stale history here. The
        // subsequent callback still owns the new field boundary.
        let browser = context.surrounding_text_supported
            && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
            && !self.atomic.active
            && !self.context_handoff_sealed
            && !context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|s| s.has_selection());
        if !legacy_terminal && !browser {
            return false;
        }
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let Ok(current) = crate::kde_focus::read_with_deadline(deadline, false) else {
            return false;
        };
        let Ok(info) = serde_json::from_str::<serde_json::Value>(&current.info) else {
            return false;
        };
        if current.identity.is_empty() {
            return false;
        }
        let Some(pid) = info["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()) else {
            return false;
        };
        if info["wmClass"].as_str() == Some("org.wezfurlong.wezterm") {
            return legacy_terminal
                && matches!(info["appId"].as_str(), Some("" | "org.wezfurlong.wezterm"))
                && plasma_desktop::terminal_class(pid, Some(0)).is_some();
        }
        if !browser {
            return false;
        }
        let Some(window) = FocusedWindow::from_info(current.identity, &current.info) else {
            return false;
        };
        std::fs::read_link(format!("/proc/{}/exe", window.pid)).is_ok_and(|exe| {
            Instant::now() < deadline && self.committed_enter_browser(&token, &window, &exe)
        })
    }

    // Gecko uses GTK's input module for its own editor. A label may
    // retain normal preedit admission but cannot authenticate a field.
    pub(crate) fn kde_gtk_document_prefix(program: &str) -> bool {
        program.contains('/')
            || !firefox_hint_geometry::is_firefox_process(std::path::Path::new(program))
    }

    fn committed_enter_browser(
        &self,
        token: &AdmissionToken,
        window: &FocusedWindow,
        exe: &std::path::Path,
    ) -> bool {
        firefox_hint_geometry::is_firefox_process(exe)
            && self.live_context_token().as_ref() == Some(token)
            && self.browser_binding_matches(window)
    }

    fn browser_binding_matches(&self, window: &FocusedWindow) -> bool {
        self.client_context
            .native_document_binding
            .as_ref()
            .is_none_or(|binding| {
                binding.is_current(self)
                    && super::desktop::kde::native_window_continues(
                        &binding.identity.desktop,
                        window,
                    )
            })
    }

    pub(crate) async fn kde_chrome_activation_deadline(
        backend: lay::desktop::LayoutBackend,
    ) -> Option<Instant> {
        if backend != lay::desktop::LayoutBackend::Kde {
            return None;
        }
        // A fresh canonical window and its actual process select timing only.
        // They never substitute for the IBus context/marker admission proof.
        let focused =
            super::desktop::focused_window_until(backend, Instant::now() + IO_BUDGET).await?;
        crate::kde::chrome::activation_deadline(focused.pid, Instant::now())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct NativeFieldIdentity {
    desktop: FocusedWindow,
    bus: String,
    owner: String,
    application: zbus::OwnedObjectPath,
    field: zbus::OwnedObjectPath,
}

// A physical client field is independent of the local KWin query transport.
// Receipt freshness remains explicit at installation; notification ownership
// keeps the exact receipt, rather than weakening canonical word/edit leases.
impl PartialEq for NativeFieldIdentity {
    fn eq(&self, other: &Self) -> bool {
        super::desktop::kde::same_native_window(&self.desktop, &other.desktop)
            && self.bus == other.bus
            && self.owner == other.owner
            && self.application == other.application
            && self.field == other.field
    }
}

impl Eq for NativeFieldIdentity {}

impl NativeFieldIdentity {
    fn same_receipt_as(&self, other: &Self) -> bool {
        self == other && self.desktop == other.desktop
    }

    pub(crate) fn continues_from(&self, previous: &Self) -> bool {
        self == previous
            && super::desktop::kde::native_window_continues(&previous.desktop, &self.desktop)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct NativeDocumentBinding {
    identity: NativeFieldIdentity,
    connection: zbus::Connection,
    token: AdmissionToken,
    focus_serial: u64,
    owner_lease: u64,
    layout_generation: u64,
    tail_epoch: u64,
    // Transport scope only. This read must never become an IBus capability.
    closed_manual: bool,
    // Transport for one already proven adjacent pair, including its
    // observed result. Never confers an IBus capability.
    preedit_pair: bool,
    observer: Option<std::sync::Arc<observer::Subscription>>,
    // Coalesce display requests only. This never witnesses a document edit.
    last_display_frame: Option<crate::engine::InputFrameIdentity>,
    // Read-only character bounds travel with the actual document they describe.
    // Reusing a transport for another tail must never reuse its old geometry.
    hint_geometry: Option<NativeHintGeometry>,
}

#[derive(Clone, Debug)]
struct NativeHintGeometry {
    snapshot: SurroundingTextSnapshot,
    rect: [i32; 4],
}

pub(super) struct NativeSnapshot {
    snapshot: SurroundingTextSnapshot,
    hint_rect: Option<[i32; 4]>,
}

pub(crate) struct Observation {
    binding: NativeDocumentBinding,
    pub(super) snapshot: SurroundingTextSnapshot,
}

/// Callback-local continuation of one dispatched result, never an edit grant.
pub(crate) struct FragmentNativeModeContinuation {
    source: NativeDocumentBinding,
    pending: crate::engine::PendingVisiblePostcondition,
    intent: crate::context_admission::LayoutIntentToken,
    source_is_ru: bool,
    target_is_ru: bool,
}

impl LayIbusEngine {
    pub(crate) fn capture_fragment_native_mode_continuation(
        &self,
        target_is_ru: bool,
    ) -> NativeResult<Option<FragmentNativeModeContinuation>> {
        let Some(pending) = self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .filter(|pending| pending.native_document.is_some())
        else {
            return Ok(None);
        };
        let source = self
            .client_context
            .native_document_binding
            .as_ref()
            .ok_or("fragment_native_source_missing")?;
        let expected = pending.native_document.as_ref().unwrap();
        let intent = self
            .live_layout_intent_token()
            .ok_or("fragment_native_intent_missing")?;
        if !self.config.fragment_layout_autoflip
            || !self.config.auto_switch_layout
            || self.context_handoff_sealed
            || !source.observation_owner_is_current(self)
            || !observer::current(self, source)
            || !source.same_observation_owner(expected)
            || !expected.is_current(self)
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending
                .expected_external_snapshot
                .as_ref()
                .is_none_or(|s| s.has_selection() || s.cursor_pos as usize > s.text.chars().count())
            || pending.snapshot.selection.is_some()
            || pending.space_boundary_commit.is_some()
            || pending.layout_sync_text.is_some()
        {
            return Err("fragment_native_result_changed");
        }
        Ok(Some(FragmentNativeModeContinuation {
            source: source.clone(),
            pending: pending.clone(),
            intent,
            source_is_ru: self.layout_gesture.layout_is_ru,
            target_is_ru,
        }))
    }

    /// Call only after the caller's InputMode and group operation succeeded.
    /// Recheck before promoting mode so no unrelated generation can be carried.
    pub(crate) fn finish_fragment_native_mode_continuation(
        &mut self,
        ticket: FragmentNativeModeContinuation,
    ) -> NativeResult<()> {
        let current = self
            .capture_fragment_native_mode_continuation(ticket.target_is_ru)?
            .ok_or("fragment_native_result_missing")?;
        if current.intent != ticket.intent
            || !current.source.same_observation_owner(&ticket.source)
            || current.source.token != ticket.source.token
            || current.source.tail_epoch != ticket.source.tail_epoch
            || current.source_is_ru != ticket.source_is_ru
            || current.pending.snapshot != ticket.pending.snapshot
            || current.pending.dispatched_epoch != ticket.pending.dispatched_epoch
            || current.pending.dispatched_at != ticket.pending.dispatched_at
            || current.pending.expected_suffix != ticket.pending.expected_suffix
            || current.pending.expected_external_snapshot
                != ticket.pending.expected_external_snapshot
        {
            return Err("fragment_native_continuation_stale");
        }
        // This is the existing mode promotion, after its own successful group
        // operation. No await or other owner runs between validation and carry.
        self.set_layout_is_ru(ticket.target_is_ru);
        let mut binding = current.source.for_result(self);
        binding.observer = None;
        binding.last_display_frame = None;
        self.client_context.native_document_binding = Some(binding.clone());
        self.client_context.surrounding_text_snapshot = None;
        self.committed_tail
            .pending_visible_postcondition
            .as_mut()
            .unwrap()
            .native_document = Some(binding);
        // Expected text, snapshot identity, dispatch time and feedback stay on
        // the same original receipt. Only an actual read can confirm it.
        Ok(())
    }

    pub(crate) async fn arm_fragment_native_mode_observer(
        &mut self,
        output: &crate::output::EngineOutput<'_, '_>,
    ) {
        observer::arm(self, output).await;
    }
}

impl NativeDocumentBinding {
    // A transport subscription survives ordinary keys, not a field, focus,
    // lease or layout change. It never carries an edit or word-scope grant.
    fn same_observation_owner(&self, other: &Self) -> bool {
        self.identity.same_receipt_as(&other.identity)
            && self.focus_serial == other.focus_serial
            && self.owner_lease == other.owner_lease
            && self.layout_generation == other.layout_generation
    }

    pub(crate) fn identity(&self) -> &NativeFieldIdentity {
        &self.identity
    }

    pub(crate) fn is_current(&self, engine: &LayIbusEngine) -> bool {
        self.observation_owner_is_current(engine) && engine.committed_tail.epoch == self.tail_epoch
    }

    fn observation_owner_is_current(&self, engine: &LayIbusEngine) -> bool {
        self.observation_owner_is_current_for_token(engine, &self.token)
    }

    /// Keep the original field/focus coordinates while the pending Space
    /// adapter separately proves its single canonical word-token transition.
    fn observation_owner_is_current_for_token(
        &self,
        engine: &LayIbusEngine,
        token: &AdmissionToken,
    ) -> bool {
        engine.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && !engine.atomic.active
            && !engine.content_is_sensitive()
            && !engine.uses_native_terminal_input()
            && engine.context_token.as_ref() == Some(token)
            && engine
                .context_word_scope
                .as_ref()
                .is_some_and(|scope| token.matches_word_scope(scope))
            && engine
                .context_admission
                .as_ref()
                .is_some_and(|a| a.revalidate(token))
            && engine.client_context.focus_serial == self.focus_serial
            && engine.client_context.runtime_owner_lease_identity == self.owner_lease
            && engine.layout_gesture.layout_generation == self.layout_generation
    }

    pub(crate) fn for_result(&self, engine: &LayIbusEngine) -> Self {
        let mut result = self.clone();
        result.hint_geometry = None;
        result.tail_epoch = engine.committed_tail.epoch;
        result.layout_generation = engine.layout_gesture.layout_generation;
        result
    }
}

pub(super) fn bounded<T>(
    deadline: Instant,
    work: impl Future<Output = NativeResult<T>>,
) -> impl Future<Output = NativeResult<T>> {
    // Allocate before constructing the returned future. Boxing inside an
    // async fn still leaves its unpolled transport argument in that future,
    // propagating the large D-Bus frame into enclosing key/focus operations.
    let mut work = Box::pin(work);
    async move {
        if Instant::now() >= deadline {
            return Err("native_deadline");
        }
        let mut timer = std::pin::pin!(async_io::Timer::at(deadline));
        poll_fn(|cx| {
            if Instant::now() >= deadline {
                return Poll::Ready(Err("native_deadline"));
            }
            if let Poll::Ready(result) = work.as_mut().poll(cx) {
                return Poll::Ready(if Instant::now() < deadline {
                    result
                } else {
                    Err("native_deadline")
                });
            }
            if timer.as_mut().poll(cx).is_ready() {
                return Poll::Ready(Err("native_deadline"));
            }
            Poll::Pending
        })
        .await
    }
}

/// Native coordinates are Unicode scalars, never byte or UTF-16 offsets.
fn checked_snapshot(
    text: String,
    count: i32,
    caret: i32,
    selections: i32,
) -> NativeResult<SurroundingTextSnapshot> {
    if !(0..=MAX_DOCUMENT_CHARS).contains(&count)
        || text.chars().count() != count as usize
        || !(0..=count).contains(&caret)
        || selections != 0
    {
        return Err("native_document_shape");
    }
    Ok(SurroundingTextSnapshot::new(
        text,
        caret as u32,
        caret as u32,
    ))
}

fn exact_range(snapshot: &SurroundingTextSnapshot, backspaces: u32) -> NativeResult<(i32, i32)> {
    if snapshot.has_selection()
        || backspaces == 0
        || snapshot.cursor_pos as usize > snapshot.text.chars().count()
    {
        return Err("native_range_shape");
    }
    let start = snapshot
        .cursor_pos
        .checked_sub(backspaces)
        .ok_or("native_range_start")?;
    Ok((
        i32::try_from(start).map_err(|_| "native_range_start")?,
        i32::try_from(snapshot.cursor_pos).map_err(|_| "native_range_end")?,
    ))
}

impl LayIbusEngine {
    pub(crate) async fn refresh_native_document_precognition(
        &mut self,
        output: &mut crate::output::EngineOutput<'_, '_>,
    ) -> zbus::fdo::Result<()> {
        if !self.native_document_is_current()
            || self.context_handoff_sealed
            || !self.composition.buffer.is_empty()
        {
            return Ok(());
        }
        // The actual native receipt can complete the canonical Space frame
        // after the key callback. Queue that independent correction proof even
        // when display recovery below must retain an UnknownStart suffix.
        let space_frame = self.capture_space_autocorrect_frame_identity();
        if crate::trace::enabled() {
            let prepared = self.managed_word_start_preparation_snapshot();
            crate::trace::record(serde_json::json!({
                "kind": "ibus_native_document", "stage": "space_preparation",
                "frame_available": space_frame.is_some(),
                "pair_in_frame": space_frame.as_ref().is_some_and(|frame| frame.space_boundary_pair.is_some()),
                "pair_live": self.capture_space_boundary_pair_scope().is_some(),
                "native_preparation": self.native_word_preparation_identity().is_some(),
                "managed_identity_in_frame": space_frame.as_ref().is_some_and(|frame| frame.space_autocorrect_managed_start_identity.is_some()),
                "prepared_tail_matches": prepared.as_ref().map(|snapshot| snapshot.suffix_before_cursor(self.committed_tail.buffer.chars().count()).as_deref() == Some(self.committed_tail.buffer.as_str())),
                "manual_word_current": self.native_manual_word_is_current(),
                "actual_revision": self.client_context.surrounding_observation_revision,
                "commit_revision": self.client_context.managed_commit_snapshot_floor.map(|floor| floor.observation_revision),
                "tail_epoch": self.committed_tail.epoch,
            }).to_string());
        }
        if let Some(frame) = space_frame {
            self.schedule_space_autocorrect_prefetch(&frame);
        }
        // A complete current-word proof is independent of permission over
        // older field text. Keep the existing manual/display scope below.
        if !self.native_manual_word_is_current() {
            return Ok(());
        }
        if !self.context_word_is_known() {
            return self.refresh_observed_suffix_precognition(output).await;
        }
        // An actual read can arrive after literal-preedit transfer cancelled
        // its old display task. KnownStart then needs the ordinary canonical
        // input frame, rather than the common suffix-only recovery branch.
        let Some(frame) = self
            .capture_input_frame_identity()
            .filter(|frame| self.input_frame_identity_matches(frame))
        else {
            return Ok(());
        };
        if self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|binding| binding.last_display_frame.as_ref() == Some(&frame))
        {
            return Ok(());
        }
        self.refresh_precognition_after_visible_input(output, Some(frame.clone()))
            .await?;
        if let Some(binding) = self.client_context.native_document_binding.as_mut() {
            binding.last_display_frame = Some(frame);
        }
        Ok(())
    }

    pub(crate) fn document_source_provenance(
        &self,
    ) -> crate::context_admission::ExactManualSourceProvenance {
        if self.client_context.native_document_binding.is_some() {
            crate::context_admission::ExactManualSourceProvenance::NativeDocument
        } else {
            crate::context_admission::ExactManualSourceProvenance::ClientSnapshot
        }
    }

    pub(crate) fn native_document_is_current(&self) -> bool {
        self.client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|binding| binding.is_current(self))
            && self.client_context.surrounding_text_snapshot.is_some()
    }

    /// Some(None) suppresses an old IBus rectangle for a native Chrome field.
    /// Geometry is presentation only; it never supplies a document/edit proof.
    pub(crate) fn native_document_hint_rect(&self) -> Option<Option<[i32; 4]>> {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde {
            return None;
        }
        let binding = self.client_context.native_document_binding.as_ref()?;
        Some(binding.hint_geometry.as_ref().and_then(|geometry| {
            ((self.native_manual_word_is_current() || self.native_managed_readout_is_current())
                && self.client_context.surrounding_text_snapshot.as_ref()
                    == Some(&geometry.snapshot))
            .then_some(geometry.rect)
        }))
    }

    fn native_display_observation_needed(&self) -> bool {
        self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && (!self.context_observed_suffix_readout_is_current()
                || self.native_document_hint_rect() == Some(None))
    }

    /// A complete actual document range can witness an explicit manual edit
    /// without upgrading UnknownStart to a known word for autocorrection.
    pub(crate) fn native_manual_word_is_current(&self) -> bool {
        self.native_document_is_current()
            && !self.context_handoff_sealed
            && (self.current_external_snapshot_agrees_with_owned_tail()
                || self.known_native_active_word_agrees()
                || self.confirmed_native_pair()
                || self.closed_manual_document_agrees())
    }

    pub(crate) fn current_closed_manual_document(&self) -> bool {
        self.native_document_is_current()
            && !self.context_handoff_sealed
            && self.closed_manual_document_agrees()
    }

    pub(crate) fn closed_chrome_field_matches(&self, identity: &NativeFieldIdentity) -> bool {
        self.current_closed_manual_document()
            && self
                .client_context
                .native_document_binding
                .as_ref()
                .is_some_and(|binding| binding.identity.continues_from(identity))
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|field| {
                    field.text == self.committed_tail.buffer
                        && field.cursor_pos as usize == field.text.chars().count()
                })
    }

    pub(crate) fn pending_closed_manual_return(&self) -> bool {
        self.committed_tail
            .pending_visible_postcondition
            .as_ref()
            .and_then(|pending| pending.native_document.as_ref())
            .is_some_and(|binding| binding.closed_manual && binding.is_current(self))
    }

    fn closed_manual_document_agrees(&self) -> bool {
        let context = &self.client_context;
        !context.surrounding_text_supported
            && context
                .native_document_binding
                .as_ref()
                .is_some_and(|b| b.closed_manual)
            && !context.surrounding_text_callback_observed
            && !context.exact_surrounding_refresh_available
            && self.context_word_is_known()
            && context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|snapshot| {
                    client_observation::closed_word_matches(snapshot, &self.committed_tail.buffer)
                })
    }

    /// Chrome can advertise capability 9 even after accepting a complete
    /// word. Reuse its native reader for this explicit gesture only. The
    /// reader authenticates the foreground PID, field, privacy and token.
    pub(super) async fn kde_observe_closed_manual_word(
        &mut self,
        output: &crate::output::EngineOutput<'_, '_>,
        xim_spelling: &mut Option<wezterm::SpellingRequest>,
    ) -> bool {
        if self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.client_context.surrounding_text_supported
            && !self.committed_tail.buffer.is_empty()
        {
            if let Some((record, origin)) = self.take_firefox_projection_repeat() {
                return Box::pin(self.read_firefox_projection_return(record, *origin)).await;
            }
            if !self.observe_writer_separator().await {
                return false;
            }
            if self.client_context.writer_pair_view.is_some() {
                return true;
            }
            self.pin_projection_source(Self::firefox_spelling_origin);
        }
        if let Some(origin) = self.pending_firefox_field().cloned() {
            return Box::pin(self.read_firefox_spelling_return(origin)).await;
        }
        let context = &self.client_context;
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.config.trigger != "double-lshift"
            || context.surrounding_text_supported
            || context.surrounding_text_callback_observed
            || context.exact_surrounding_refresh_available
            || context.native_document_binding.is_some()
            || context.surrounding_text_snapshot.is_some()
            || !context.preedit_text_supported
            || self.uses_native_terminal_input()
            || self.atomic.active
            || self.atomic.speculation
            || self.content_is_sensitive()
            || self.context_handoff_sealed
            || !self.context_word_is_known()
            || self.has_live_composition_state()
            || self.composition.legacy_word_preedit_active
            || self.layout_gesture.pending_manual_toggle
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
            || std::env::var_os("XRDP_SESSION").is_none_or(|id| id.is_empty())
        {
            return true;
        }
        self.observe_xrdp_closed_word(output, xim_spelling).await
    }

    async fn observe_xrdp_closed_word(
        &mut self,
        output: &crate::output::EngineOutput<'_, '_>,
        xim_spelling: &mut Option<wezterm::SpellingRequest>,
    ) -> bool {
        let pending = self.committed_tail.pending_visible_postcondition.is_some();
        let (inverse, spelling, repeat, xim_repeat) = {
            let Ok(s) = self.shared.lock() else {
                return false;
            };
            let undo = s.pending_auto_undo.as_ref();
            let spelling = undo.is_some_and(|u| {
                u.transition == lay::typing_cpu::ObservedSystemTransition::Correction
                    && u.visible_tail == self.committed_tail.buffer
                    && Self::chrome_spelling_extent(u)
                    && !u.atomic_submission_proven
                    && u.recorded_boundary_precondition.is_none()
                    && u.boundary_forward_action.is_none()
            });
            let repeat = spelling
                && !pending
                && undo
                    .and_then(|u| u.kde_repeat.as_ref())
                    .is_some_and(|r| r.can_reobserve_chrome(self));
            let xim_repeat = spelling
                && !pending
                && undo
                    .and_then(|u| u.kde_repeat.as_ref())
                    .is_some_and(|r| r.xim_spelling().is_some());
            (undo.is_some(), spelling, repeat, xim_repeat)
        };
        let projection = if (pending || inverse) && !spelling {
            let Ok(Some(record)) = self.chrome_closed_projection() else {
                return true;
            };
            Some(record)
        } else {
            None
        };
        if !self.committed_tail.buffer.ends_with(' ')
            && !((repeat || projection.is_some()) && self.committed_tail.buffer.ends_with('\u{a0}'))
        {
            return !spelling;
        }
        let split_observation = if spelling && !repeat && !xim_repeat {
            let Some(undo) = self.chrome_native_spelling_dispatch() else {
                crate::trace::record(
                    r#"{"kind":"ibus_native_document","stage":"closed_manual","reason":"spelling_dispatch"}"#,
                );
                return false;
            };
            undo.split_forward_action.is_some()
        } else {
            false
        };
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let Ok(start) = super::desktop::kde::observe_focused_window_until(deadline) else {
            return !spelling;
        };
        if !crate::kde::chrome::supports_native_prefix(start.pid) {
            if !spelling {
                return true;
            }
            // The bridge is not open yet. Carry no line or edit authority
            // across this point. Only the guarded observation can acquire it.
            if !repeat && !split_observation {
                *xim_spelling = self.xim_spelling_request(start, deadline);
            }
            crate::trace::record(if xim_spelling.is_some() {
                r#"{"kind":"ibus_manual_terminal","stage":"spelling","reason":"awaiting_bridge"}"#
            } else {
                r#"{"kind":"ibus_manual_terminal","stage":"spelling","reason":"unproved_origin"}"#
            });
            return xim_spelling.is_some();
        }
        if xim_repeat {
            return false;
        }
        let read = Box::pin(
            self.read_native_document_until(deadline, bus::DocumentRead::ChromeClosedWord),
        )
        .await;
        crate::trace::record(format!(
            r#"{{"kind":"ibus_native_document","stage":"closed_manual","reason":"{}"}}"#,
            read.as_ref().err().copied().unwrap_or("observed"),
        ));
        let Ok(mut observation) = read else {
            return false;
        };
        observation.binding.closed_manual = true;
        if let Some(record) = projection.as_ref() {
            if !Self::chrome_inverse_matches_field(&observation.snapshot, record)
                || !self.chrome_projection_continues(record)
            {
                return false;
            }
        }
        if !super::desktop::kde::native_window_continues(
            &start,
            &observation.binding.identity.desktop,
        ) || !self.install_native_document(observation)
        {
            return false;
        }
        observer::arm(self, output).await;
        let acquired = self.native_manual_word_is_current()
            && (!spelling || self.owned_spelling_inverse().is_some())
            && projection
                .as_ref()
                .is_none_or(|record| self.chrome_projection_continues(record))
            && self
                .client_context
                .native_document_binding
                .as_ref()
                .is_some_and(|binding| {
                    observer::current(self, binding) && !observer::needs_subscription(self, binding)
                });
        if !acquired {
            self.client_context.native_document_binding = None;
            self.client_context.surrounding_text_snapshot = None;
        }
        acquired
    }

    fn known_native_active_word_agrees(&self) -> bool {
        // A KnownStart owns this active word, including after its verified
        // layout handoff. Older model text is outside the manual edit span.
        // Keep UnknownStart and closed-word permissions on their old proof.
        if !self.context_word_is_known()
            || self.committed_tail.buffer.ends_with(char::is_whitespace)
        {
            return false;
        }
        let token = self.last_tail_token_text();
        let chars = token.chars().count();
        let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return false;
        };
        if chars == 0
            || snapshot.has_selection()
            || snapshot.suffix_before_cursor(chars).as_deref() != Some(token.as_str())
        {
            return false;
        }
        let start = snapshot.cursor_pos as usize - chars;
        (start == 0
            || snapshot
                .text
                .chars()
                .nth(start - 1)
                .is_some_and(crate::preedit::is_observed_word_boundary))
            && snapshot
                .text
                .chars()
                .nth(snapshot.cursor_pos as usize)
                .is_none_or(crate::preedit::is_observed_word_boundary)
    }

    /// A fresh post-CommitText Chrome observation can prove display/append of
    /// an acquisition-retained suffix without inventing its missing key history.
    /// UnknownStart, observed counts and whole-word authority remain unchanged.
    pub(crate) fn native_managed_readout_is_current(&self) -> bool {
        // Display and explicit append need the current locally committed word,
        // not authority over older field text. Chrome may normalize an older
        // separator while that word and its fresh receipt remain exact.
        self.native_document_is_current()
            && !self.context_handoff_sealed
            && self.exact_managed_surrounding_word_is_current()
    }

    /// This observation cannot set an IBus capability or callback-observed bit.
    pub(crate) fn read_native_document(
        &self,
    ) -> impl Future<Output = NativeResult<Observation>> + '_ {
        Box::pin(async move {
            let deadline = Instant::now() + OBSERVATION_BUDGET;
            let pair_selection = self.pending_native_pair_selection();
            // All source reads retain the original deadline and field checks;
            // projected append data never becomes an actual source receipt.
            read_with_owned_append_resampling(
                deadline,
                |deadline, geometry| {
                    let read = match pair_selection {
                        Some(selection) => bus::DocumentRead::PairResult {
                            selection,
                            with_hint_geometry: geometry,
                        },
                        None => bus::DocumentRead::ordinary(geometry),
                    };
                    self.read_native_document_until(deadline, read)
                },
                |snapshot| self.native_owned_append_observation_is_pending(snapshot),
                self.native_owned_append_preparation_is_current(),
            )
            .await
        })
    }

    /// Chrome can turn off surrounding callbacks while the caret moves.
    /// Inspect its actual neighbors once, before the first letter. Never
    /// install this observation or use it to authorize an edit.
    pub(crate) fn kde_cursor_joins_word(&self) -> impl Future<Output = bool> + '_ {
        // Keep the native read out of the enclosing key handler's stack frame.
        Box::pin(async move {
            let start = Instant::now();
            let observed = self
                .read_native_document_until(start + OBSERVATION_BUDGET, bus::DocumentRead::Text)
                .await;
            // Early size and selection failures do not revalidate the
            // focused field. Only a fully verified observation can veto.
            let joins = observed
                .as_ref()
                .is_ok_and(|document| !document.snapshot.at_preedit_boundary());
            if crate::trace::enabled() && !self.content_is_sensitive() {
                crate::trace::record(format!(
                    r#"{{"kind":"ibus_native_document","stage":"cursor_word_boundary","ok":{},"elapsed_us":{},"reason":"{}","joins_word":{joins}}}"#,
                    observed.is_ok(),
                    start.elapsed().as_micros(),
                    observed.err().unwrap_or("actual_document"),
                ));
            }
            joins
        })
    }

    async fn read_native_document_until(
        &self,
        deadline: Instant,
        read: bus::DocumentRead<'_>,
    ) -> NativeResult<Observation> {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.atomic.active
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.client_context.exact_surrounding_refresh_available
            || self.client_context.surrounding_text_callback_observed
        {
            return Err("native_not_eligible");
        }
        let token = self
            .context_token
            .clone()
            .filter(|t| {
                self.context_admission
                    .as_ref()
                    .is_some_and(|a| a.revalidate(t))
            })
            .ok_or("native_no_admission")?;
        bounded(deadline, async {
            let desktop = super::desktop::kde::observe_focused_window_until(deadline)?;
            if !crate::kde::chrome::supports_native_prefix(desktop.pid) {
                return Err("native_not_chrome");
            }
            if matches!(read, bus::DocumentRead::InheritedLine)
                && !self.browser_binding_matches(&desktop)
            {
                return Err("native_field_changed");
            }
            // Keep native transport frames out of enclosing key/focus futures.
            // Cancellation still drops the same bounded operation and resources.
            let reusable = self
                .client_context
                .native_document_binding
                .as_ref()
                .filter(|binding| {
                    super::desktop::kde::native_window_continues(
                        &binding.identity.desktop,
                        &desktop,
                    ) && binding.focus_serial == self.client_context.focus_serial
                        && binding.owner_lease == self.client_context.runtime_owner_lease_identity
                        && binding.layout_generation == self.layout_gesture.layout_generation
                });
            let (connection, mut identity, snapshot) = if let Some(binding) = reusable {
                let bound_read = match read {
                    bus::DocumentRead::Hint | bus::DocumentRead::PairResult { .. } => read,
                    _ => bus::DocumentRead::Text,
                };
                let snapshot =
                    match bus::read_bound_for(&binding.connection, &binding.identity, bound_read)
                        .await
                    {
                        Err(reason) if reason != pair::EXECUTOR_SELECTION_ECHO => {
                            return Err(reason)
                        }
                        result => result,
                    };
                (
                    binding.connection.clone(),
                    binding.identity.clone(),
                    snapshot,
                )
            } else {
                let read = match read {
                    bus::DocumentRead::PairResult {
                        with_hint_geometry, ..
                    } => bus::DocumentRead::ordinary(with_hint_geometry),
                    _ => read,
                };
                let (connection, identity, snapshot) =
                    Box::pin(bus::read_focused_for(desktop.clone(), read)).await?;
                (connection, identity, Ok(snapshot))
            };
            let final_desktop = super::desktop::kde::observe_focused_window_until(deadline)?;
            if !super::desktop::kde::native_window_continues(&desktop, &final_desktop) {
                return Err("native_desktop_changed");
            }
            // The final authenticated window observation owns this receipt.
            identity.desktop = final_desktop;
            let NativeSnapshot {
                snapshot,
                hint_rect,
            } = snapshot?;
            let hint_geometry = hint_rect.map(|rect| NativeHintGeometry {
                snapshot: snapshot.clone(),
                rect,
            });
            let binding = NativeDocumentBinding {
                identity,
                connection,
                token,
                focus_serial: self.client_context.focus_serial,
                owner_lease: self.client_context.runtime_owner_lease_identity,
                layout_generation: self.layout_gesture.layout_generation,
                tail_epoch: self.committed_tail.epoch,
                closed_manual: false,
                preedit_pair: false,
                observer: None,
                last_display_frame: None,
                hint_geometry,
            };
            if !binding.is_current(self) {
                return Err("native_admission_changed");
            }
            Ok(Observation { binding, snapshot })
        })
        .await
    }

    pub(crate) fn install_native_document(&mut self, mut observation: Observation) -> bool {
        if !observation.binding.is_current(self) {
            crate::trace::record(
                serde_json::json!({
                    "kind": "ibus_native_document",
                    "stage": "install_refused",
                    "reason": "admission_changed",
                    "token_matches": self.context_token.as_ref() == Some(&observation.binding.token),
                    "scope_matches": self.context_word_scope.as_ref().is_some_and(|scope| observation.binding.token.matches_word_scope(scope)),
                    "admitted": self.context_admission.as_ref().is_some_and(|admission| admission.revalidate(&observation.binding.token)),
                    "focus_matches": self.client_context.focus_serial == observation.binding.focus_serial,
                    "lease_matches": self.client_context.runtime_owner_lease_identity == observation.binding.owner_lease,
                    "layout_matches": self.layout_gesture.layout_generation == observation.binding.layout_generation,
                    "tail_matches": self.committed_tail.epoch == observation.binding.tail_epoch,
                })
                .to_string(),
            );
            return false;
        }
        if self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|previous| {
                !observation
                    .binding
                    .identity
                    .continues_from(&previous.identity)
            })
        {
            let previous = self
                .client_context
                .native_document_binding
                .as_ref()
                .unwrap();
            if previous.identity == observation.binding.identity {
                // An older receipt is not a different field. Discard that
                // completion without revoking the newer installed owner.
                crate::trace::record(
                    r#"{"kind":"ibus_native_document","stage":"install_refused","reason":"stale_window_receipt"}"#,
                );
                return false;
            }
            crate::trace::record(
                serde_json::json!({
                    "kind": "ibus_native_document",
                    "stage": "install_refused",
                    "reason": "field_identity_changed",
                    "desktop_matches": previous.identity.desktop == observation.binding.identity.desktop,
                    "bus_matches": previous.identity.bus == observation.binding.identity.bus,
                    "owner_matches": previous.identity.owner == observation.binding.identity.owner,
                    "application_matches": previous.identity.application == observation.binding.identity.application,
                    "field_matches": previous.identity.field == observation.binding.identity.field,
                })
                .to_string(),
            );
            // Reuse canonical revocation; a matching string/path on a later
            // A-B-A visit cannot resurrect the old input lease.
            self.client_context.native_document_binding = None;
            self.client_context.surrounding_text_snapshot = None;
            self.revoke_context_word();
            return false;
        }
        if self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|previous| {
                !previous
                    .identity
                    .same_receipt_as(&observation.binding.identity)
            })
        {
            crate::trace::record(
                r#"{"kind":"ibus_native_document","stage":"field_receipt_rebound","same_physical_field":true,"forward_provider_lifetime":true}"#,
            );
        }
        let unchanged_snapshot = self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|previous| {
                previous.is_current(self)
                    && previous.same_observation_owner(&observation.binding)
                    && self.client_context.surrounding_text_snapshot.as_ref()
                        == Some(&observation.snapshot)
            });
        if let Some(previous) = self.client_context.native_document_binding.as_ref() {
            if previous.same_observation_owner(&observation.binding) {
                observation.binding.observer = previous.observer.clone();
                if previous.token == observation.binding.token {
                    observation.binding.last_display_frame = previous.last_display_frame.clone();
                }
            }
        }
        // Data preparation follows an already admitted physical field across
        // a forward provider reconnect. Subscription/cache reuse above still
        // requires the exact transport receipt through same_observation_owner.
        let same_native_input_owner = self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|previous| {
                observation
                    .binding
                    .identity
                    .continues_from(&previous.identity)
                    && previous.focus_serial == observation.binding.focus_serial
                    && previous.owner_lease == observation.binding.owner_lease
                    && previous.layout_generation == observation.binding.layout_generation
            });
        let spelling = if observation.binding.closed_manual
            && self.client_context.native_document_binding.is_none()
            && self.committed_tail.pending_visible_postcondition.is_some()
        {
            let Some(undo) = self
                .chrome_native_spelling_dispatch()
                .filter(|undo| Self::chrome_inverse_matches_field(&observation.snapshot, undo))
            else {
                return false;
            };
            Some(undo)
        } else {
            None
        };
        let closed_request = observation.binding.closed_manual
            && self.client_context.native_document_binding.is_none()
            && self.committed_tail.pending_visible_postcondition.is_none();
        let projection = if closed_request {
            match self.chrome_closed_projection() {
                Ok(Some(record))
                    if Self::chrome_inverse_matches_field(&observation.snapshot, &record) =>
                {
                    Some(record)
                }
                Ok(None) => None,
                _ => return false,
            }
        } else {
            None
        };
        let reflow = closed_request
            && client_observation::closed_space_reflow(
                &observation.snapshot,
                &self.committed_tail.buffer,
            );
        if closed_request
            && !reflow
            && !client_observation::closed_word_matches(
                &observation.snapshot,
                &self.committed_tail.buffer,
            )
        {
            crate::trace::record(
                r#"{"kind":"ibus_native_document","stage":"closed_manual","reason":"surface_mismatch"}"#,
            );
            return false;
        }
        self.client_context.native_document_binding = Some(observation.binding);
        if same_native_input_owner {
            self.acknowledge_native_word_separator_reflow(&observation.snapshot);
        }
        // Re-reading one current document is not another input receipt. A new
        // revision would invalidate the displayed word's pair frame and start
        // pending prediction again just before Tab. Still replace the binding
        // and geometry; changed input/owner/text/caret keeps the ordinary path.
        if !unchanged_snapshot {
            self.observe_document_snapshot(Some(observation.snapshot));
        }
        if let Some(undo) = spelling {
            if self.acknowledge_chrome_spelling(&undo)
                && self.observe_native_document_postcondition()
                    == super::OutcomeProof::ExistingPostconditionConfirmed
                && self.current_closed_manual_document()
                && self.owned_spelling_inverse().is_some()
            {
                return true;
            }
            self.client_context.native_document_binding = None;
            self.client_context.surrounding_text_snapshot = None;
            return false;
        }
        let separator_confirmed = !reflow
            || match projection {
                Some(record) => self.acknowledge_chrome_projection_separator(&record),
                None => self.acknowledge_native_closing_space(),
            };
        if !separator_confirmed {
            self.client_context.native_document_binding = None;
            self.client_context.surrounding_text_snapshot = None;
            crate::trace::record(
                r#"{"kind":"ibus_native_document","stage":"closed_manual","reason":"unconfirmed_space"}"#,
            );
            return false;
        }
        if same_native_input_owner {
            self.acknowledge_native_closing_space();
            self.arm_native_observed_word_boundary();
            self.arm_native_observed_first_append_boundary();
        }
        true
    }

    fn observe_native_document_postcondition(&mut self) -> super::OutcomeProof {
        if self.space_boundary_is_pending() {
            return super::OutcomeProof::ExistingPostconditionPending;
        }
        self.acknowledge_native_closing_space();
        self.acknowledge_native_layout_space();
        let native_result = self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .is_some_and(|pending| pending.native_document.is_some());
        let token = (native_result
            && self.context_bridge_token.is_none()
            && self.native_document_is_current())
        .then(|| self.live_context_token())
        .flatten();
        if let Some(token) = token {
            // The original RPC has returned; its actual native result is now
            // observed under the same live owner. Keep the canonical result
            // verifier and settle its deferred layout publication in admission.
            let mut bridge = self.begin_context_bridge_output(Some(&token));
            let outcome = bridge.observe_visible_postcondition();
            bridge.complete();
            outcome
        } else {
            self.observe_visible_postcondition()
        }
    }

    fn settle_native_literal_input_mode(&mut self) {
        // Ready may preserve a literal preedit consumed during acquisition,
        // while resetting its per-word mode. This owned legacy preedit could
        // only start through ManagedCommit. Rejoin that same transport after
        // a fresh native observation confirms the entire owned tail; do not
        // migrate an established mode or manufacture any document/edit proof.
        if self.composition.word_input_mode.is_none()
            && self.native_document_is_current()
            && self.exact_owned_legacy_preedit_is_current()
            && self.current_external_snapshot_agrees_with_owned_tail()
            && self.initial_word_input_mode() == crate::engine::WordInputMode::ManagedCommit
        {
            self.composition.word_input_mode = Some(crate::engine::WordInputMode::ManagedCommit);
        }
    }

    // A caps-9 manual edit can change the decoder before Chrome publishes
    // the replacement. The source subscription is then stale. It cannot
    // confirm anything, but its delayed selection is not a new input owner.
    fn closed_manual_selection_in_flight(&self, source: &NativeDocumentBinding) -> bool {
        let Some(pending) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            return false;
        };
        let Some(result) = pending.native_document.as_ref() else {
            return false;
        };
        // The immediate layout path republishes the same committed tail
        // before arming the result. A second publication is only a reason
        // to keep waiting if that exact handoff still belongs to this edit.
        let first = source.tail_epoch.wrapping_add(1);
        let republished =
            self.config.auto_switch_layout && first.wrapping_add(1) == result.tail_epoch;
        source.closed_manual
            && result.closed_manual
            && !self.client_context.surrounding_text_supported
            && !self.client_context.surrounding_text_callback_observed
            && !self.client_context.exact_surrounding_refresh_available
            && source.layout_generation != result.layout_generation
            && (first == result.tail_epoch || republished)
            && source.token == result.token
            && source.for_result(self).same_observation_owner(result)
            && pending.expected_suffix == self.committed_tail.buffer
            && pending.layout_sync_text.is_none()
            && pending.space_boundary_commit.is_none()
            && pending.dispatched_at.elapsed() <= OBSERVATION_BUDGET
            && self
                .committed_tail
                .recent_replace
                .as_ref()
                .is_some_and(|edit| {
                    edit.at == pending.dispatched_at
                        && edit.backspaces > 0
                        && !edit.text.is_empty()
                        && pending.expected_suffix.ends_with(&edit.text)
                })
            && self.shared.lock().is_ok_and(|s| {
                s.active_path.as_deref() == Some(self.path.as_str())
                    && (!republished
                        || (s.handoff_tail_epoch == result.tail_epoch
                            && s.handoff_tail_buffer == pending.expected_suffix))
            })
    }

    fn native_observation_failed(&mut self, reason: &str) -> bool {
        // AddSelection and CommitText are observed asynchronously. While an
        // exact native result is already pending for this owner and field,
        // its intermediate selection is not another input owner. It supplies
        // no edit proof: discard the snapshot and await the unchanged final
        // verifier, which still requires the full actual unselected document.
        let executor_selection = reason == pair::EXECUTOR_SELECTION_ECHO
            && self.pending_native_pair_selection().is_some();
        let awaiting_native_selection = (reason == "native_selection_present"
            || executor_selection)
            && self
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .is_some_and(|pending| {
                    pending.dispatched_epoch == self.committed_tail.epoch
                        && pending.expected_external_snapshot.is_some()
                        && pending.native_document.as_ref().is_some_and(|expected| {
                            expected.is_current(self)
                                && self
                                    .client_context
                                    .native_document_binding
                                    .as_ref()
                                    .is_some_and(|actual| actual.identity == expected.identity)
                        })
                });
        // An unavailable native observation is not an input gap for the same
        // canonical IBus owner. Discard every document-derived edit proof,
        // but let the existing admitted key path continue literal input and
        // the bound observer await real text. It must authenticate the full
        // document again before any edit.
        let transient_read = matches!(
            reason,
            "native_deadline"
                | "native_document_changed"
                | "native_document_shape"
                | "native_desktop_unobserved"
        ) || awaiting_native_selection;
        let mut refused_at = "error_class";
        let waiting_for_observation = transient_read
            && {
                refused_at = "handoff";
                !self.context_handoff_sealed
            }
            && {
                refused_at = "admission_token";
                self.live_context_token().is_some_and(|token| {
                    refused_at = "word_scope";
                    self.context_word_scope
                        .as_ref()
                        .is_some_and(|scope| token.matches_word_scope(scope))
                })
            }
            && {
                refused_at = "native_binding";
                self.client_context
                    .native_document_binding
                    .as_ref()
                    .is_some_and(|binding| {
                        refused_at = "notification_owner";
                        observer::current(self, binding)
                            || (awaiting_native_selection
                                && self.closed_manual_selection_in_flight(binding))
                    })
            };
        if crate::trace::enabled() && transient_read {
            let binding = self.client_context.native_document_binding.as_ref();
            crate::trace::record(serde_json::json!({
                "kind": "ibus_native_document",
                "stage": "transient_input_gate",
                "reason": reason,
                "allowed": waiting_for_observation,
                "refused_at": (!waiting_for_observation).then_some(refused_at),
                "callback_entered": self.context_callback_entered.is_some(),
                "word_scope_present": self.context_word_scope.is_some(),
                "tail_chars": self.committed_tail.buffer.chars().count(),
                "focus_matches": binding.map(|b| b.focus_serial == self.client_context.focus_serial),
                "lease_matches": binding.map(|b| b.owner_lease == self.client_context.runtime_owner_lease_identity),
                "layout_matches": binding.map(|b| b.layout_generation == self.layout_gesture.layout_generation),
                "active_path_matches": self.shared.lock().is_ok_and(|s| s.active_path.as_deref() == Some(self.path.as_str())),
            }).to_string());
        }
        if waiting_for_observation {
            // Keep only append provenance for this same notification owner.
            // The ordinary observation still invalidates every actual edit
            // proof; a new complete matching document is mandatory to edit.
            let preparation = self.client_context.managed_word_start.clone();
            let previous_revision = self.client_context.surrounding_observation_revision;
            self.observe_document_snapshot(None);
            if executor_selection {
                self.advance_native_pair_selection_receipt(previous_revision);
            }
            if self
                .client_context
                .native_document_binding
                .as_ref()
                .is_some_and(|binding| observer::current(self, binding))
            {
                self.client_context.managed_word_start = preparation;
            }
            return true;
        }
        self.client_context.native_document_binding = None;
        self.client_context.surrounding_text_snapshot = None;
        self.revoke_context_word();
        false
    }

    /// Called only by the existing AuthorizedEdit executor. The caller marks
    /// CursorOrPreedit before entering: selection errors are partial effects.
    pub(crate) fn select_native_document_range<'a>(
        &'a self,
        expected: &'a SurroundingTextSnapshot,
        backspaces: u32,
    ) -> impl Future<Output = NativeResult<()>> + 'a {
        Box::pin(async move {
            let binding = self
                .client_context
                .native_document_binding
                .as_ref()
                .filter(|b| b.is_current(self))
                .ok_or("native_stale_binding")?;
            let range = exact_range(expected, backspaces)?;
            // A source observation has its own bounded I/O phase. Consuming
            // that time must not leave an accepted asynchronous selection
            // without its existing acknowledgement budget.
            let fresh = self
                .read_native_document_until(
                    Instant::now() + OBSERVATION_BUDGET,
                    bus::DocumentRead::Text,
                )
                .await?;
            if !fresh.binding.identity.continues_from(&binding.identity)
                || &fresh.snapshot != expected
                || !binding.is_current(self)
            {
                return Err("native_source_changed");
            }
            let deadline = Instant::now() + SELECTION_BUDGET;
            bounded(deadline, async {
                // Presentation I/O must never become a prerequisite for an
                // exact edit, including this outer source preflight.
                Box::pin(bus::select_exact(
                    &binding.connection,
                    &binding.identity,
                    expected,
                    range,
                ))
                .await?;
                if !binding.is_current(self)
                    || super::desktop::focused_window_until(
                        self.config.active_layout_backend(),
                        deadline,
                    )
                    .await
                    .as_ref()
                        != Some(&binding.identity.desktop)
                {
                    return Err("native_selected_target_changed");
                }
                Ok(())
            })
            .await
        })
    }
}

impl super::WindowInteraction {
    /// Cursor and completed-readout callbacks can wake an actual Chrome read.
    /// Neither callback proves text: the adapter authenticates the document.
    /// A current binding alone does not mean its suffix already matches input.
    pub(crate) async fn refresh_native_document_for_display(
        engine: &mut LayIbusEngine,
        output: &mut crate::output::EngineOutput<'_, '_>,
    ) -> zbus::fdo::Result<()> {
        Box::pin(async move {
            if !engine.native_display_observation_needed() {
                return Ok(());
            }
            // A key-time read may miss Chrome's first focused field or time
            // out before it publishes the composition. The subsequent real
            // cursor callback must also be able to establish the first binding;
            // requiring one here otherwise strands the literal preedit.
            // The full bounded read below still authenticates Chrome, field,
            // privacy, focus, admission and actual document text.
            if Self::refresh_native_document(engine, output).await?
                && engine.native_document_is_current()
            {
                engine.refresh_native_document_precognition(output).await?;
            }
            Ok(())
        })
        .await
    }

    /// False means an already-native field lost its current observation.
    /// Ordinary input may pass to the app; stale edits and retries may not.
    pub(crate) async fn refresh_native_document(
        engine: &mut LayIbusEngine,
        output: &mut crate::output::EngineOutput<'_, '_>,
    ) -> zbus::fdo::Result<bool> {
        // Bound the entire observation/transfer frame, including the existing
        // literal-commit helper, before it enters enclosing focus/key futures.
        Box::pin(async move {
        let closing_manual = !engine.client_context.surrounding_text_supported
            && engine.client_context.native_document_binding.as_ref().is_some_and(|b| b.closed_manual)
            && engine.committed_tail.pending_visible_postcondition.as_ref()
                .is_some_and(|pending| pending.native_document.as_ref().is_some_and(|b| b.closed_manual));
        let closing_pair = engine.has_native_pair_transport();
        if engine.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || engine.atomic.active
            || engine.content_is_sensitive()
            || engine.uses_native_terminal_input()
            || (!engine.client_context.surrounding_text_supported && !closing_manual && !closing_pair)
            || engine.client_context.exact_surrounding_refresh_available
            || engine.client_context.surrounding_text_callback_observed
        {
            if engine.client_context.native_document_binding.take().is_some() {
                engine.client_context.surrounding_text_snapshot = None;
                engine.revoke_context_word();
            }
            return Ok(true);
        }
        let was_native = engine.client_context.native_document_binding.is_some();
        let started = Instant::now();
        let observation = engine.read_native_document().await;
        crate::trace::record(format!(
            r#"{{"kind":"ibus_native_document","stage":"source_read","ok":{},"elapsed_us":{},"reason":"{}"}}"#,
            observation.is_ok(),
            started.elapsed().as_micros(),
            observation
                .as_ref()
                .err()
                .copied()
                .unwrap_or("actual_document"),
        ));
        match observation {
            Ok(mut observation) => {
                if closing_pair {
                    match engine.check_native_pair_observation(&observation) {
                        pair::PairObservation::Echo => return Ok(true),
                        pair::PairObservation::Conflict => {
                            engine.retire_native_pair_transport();
                            engine.revoke_context_word();
                            return Ok(false);
                        }
                        pair::PairObservation::Current => observation.binding.preedit_pair = true,
                    }
                }
                observation.binding.closed_manual = closing_manual;
                if !engine.install_native_document(observation) {
                    return Ok(false);
                }
                if closing_manual {
                    engine.observe_native_document_postcondition();
                    if engine.committed_tail.pending_visible_postcondition.is_none() {
                        engine.client_context.native_document_binding = None;
                        engine.client_context.surrounding_text_snapshot = None;
                    }
                    return Ok(true);
                }
                let boundary_applied = engine.apply_space_boundary_after_client_commit(output).await?;
                if !boundary_applied {
                    engine.observe_native_document_postcondition();
                }
                observer::arm(engine, output).await;
                if closing_pair {
                    return Ok(true);
                }
                engine.settle_native_literal_input_mode();
                if crate::trace::enabled() && !engine.composition.buffer.is_empty() {
                    crate::trace::record(serde_json::json!({
                        "kind": "ibus_native_document", "stage": "literal_transfer_ready",
                        "composition_chars": engine.composition.buffer.chars().count(),
                        "owned": engine.exact_owned_legacy_preedit_is_current(),
                        "visible": engine.composition.preedit_visible,
                        "dirty": engine.composition.preedit_dirty,
                        "at_end": engine.composition.cursor == engine.composition.buffer.chars().count(),
                        "managed": engine.composition.word_input_mode == Some(crate::engine::WordInputMode::ManagedCommit),
                        "sealed": engine.context_handoff_sealed,
                        "native_current": engine.native_document_is_current(),
                        "scope_current": engine.context_word_scope.as_ref().is_some_and(|scope| engine.live_context_token().is_some_and(|token| token.matches_word_scope(scope))),
                        "tail_agrees": engine.current_external_snapshot_agrees_with_owned_tail(),
                        "known": engine.context_word_is_known(),
                        "pending": engine.composition.preedit_display_only_pending,
                    }).to_string());
                }
                let transferred = engine.commit_observed_literal_preedit(output).await?;
                if crate::trace::enabled() {
                crate::trace::record(serde_json::json!({
                    "kind": "ibus_native_document", "stage": "refresh_complete",
                    "transferred": transferred,
                    "known": engine.context_word_is_known(),
                    "pending": engine.composition.preedit_display_only_pending,
                    "exact_managed": engine.exact_managed_surrounding_word_is_current(),
                    "frame_available": engine.capture_input_frame_identity().is_some(),
                    "suffix_readout": engine.context_observed_suffix_readout_is_current(),
                    "observed_suffix_chars": engine.context_word_scope.map(|scope| scope.lineage().observed_suffix_chars),
                    "tail_token_chars": engine.last_tail_token_text().chars().count(),
                    "composition_chars": engine.composition.buffer.chars().count(),
                }).to_string());
                }
                Ok(true)
            }
            Err(reason) if was_native => Ok(engine.native_observation_failed(reason)),
            Err(_) => Ok(true),
        }
        })
        .await
    }
}
