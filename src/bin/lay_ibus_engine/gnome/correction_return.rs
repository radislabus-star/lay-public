//! GNOME browsers and stock GTK report edits through IBus. Keep a spelling inverse
//! in the existing undo slot only after observing the exact result. Firefox
//! can omit a callback when undo leaves the caret at the same offset.
use super::super::{desktop, OutcomeProof};
use super::{
    bounded, bus, firefox_hint_geometry::is_firefox_process, AdmissionToken, FocusedWindow,
    LayIbusEngine, NativeFieldIdentity, SurroundingTextSnapshot, OBSERVATION_BUDGET,
};
use crate::protocol::PendingImeAutoUndo;
use lay::desktop::LayoutBackend;
use lay::text_edit::VisibleTailSource;
use lay::typing_cpu::ObservedSystemTransition;
use std::time::Instant;

// The previous field is evidence of identity only. A GTK inverse always
// needs a new, independently confirmed range. Only Firefox may probe a
// missing same-length response or carry its observation across a Reset.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SpellingField {
    Firefox(NativeFieldIdentity),
    Gtk(NativeFieldIdentity),
}

#[derive(Clone, Debug)]
pub(crate) struct GnomeSpelling {
    token: AdmissionToken,
    window: FocusedWindow,
    field: Option<SpellingField>,
    reset: bool,
    focus: u64,
    lease: u64,
    layout: u64,
    epoch: u64,
    revision: u64,
}

// Called by the shared undo validator with SharedState already locked.
// Check the shared replay scope separately before probing the browser.
fn document_client(engine: &LayIbusEngine) -> bool {
    let c = &engine.client_context;
    engine.config.active_layout_backend() == LayoutBackend::Gnome
        && engine.config.trigger == "double-lshift"
        && c.surrounding_text_supported
        && c.surrounding_text_callback_observed
        && !c.exact_surrounding_refresh_available
        && c.native_document_binding.is_none()
        && !engine.context_handoff_sealed
        && !engine.content_is_sensitive()
        && !engine.uses_native_terminal_input()
        && !engine.atomic.active
        && !engine.atomic.speculation
        && !engine.exact_replay_tail_change_quarantined
}

fn document(engine: &LayIbusEngine) -> bool {
    document_client(engine) && !engine.has_live_composition_state()
}

fn eligible(engine: &LayIbusEngine, record: &PendingImeAutoUndo) -> bool {
    let ru = engine.layout_gesture.layout_is_ru;
    let words = if record.boundary_forward_action.is_some() {
        2
    } else {
        1
    };
    document(engine)
        && record.transition == ObservedSystemTransition::Correction
        && record.recorded_boundary_precondition.is_none()
        && !record.atomic_submission_proven
        && record.kde_repeat.is_none()
        && !engine.exact_replay_quarantine_active()
        && [&record.original, &record.replacement].iter().all(|text| {
            text.split_whitespace().count() == words
                && lay::keyboard::preferred_layout_for_text(text, ru) == ru
        })
        && engine.current_external_snapshot_agrees_with_owned_tail()
}

impl GnomeSpelling {
    fn firefox_field(&self) -> Option<&NativeFieldIdentity> {
        match &self.field {
            Some(SpellingField::Firefox(field)) => Some(field),
            _ => None,
        }
    }

    fn capture(
        engine: &LayIbusEngine,
        record: &PendingImeAutoUndo,
        window: FocusedWindow,
        field: Option<SpellingField>,
    ) -> Option<Box<Self>> {
        if !eligible(engine, record)
            || field.as_ref().is_some_and(|id| match id {
                SpellingField::Firefox(id) | SpellingField::Gtk(id) => id.desktop != window,
            })
        {
            return None;
        }
        Some(Box::new(Self {
            token: engine.live_context_token()?,
            window,
            field,
            reset: false,
            focus: engine.client_context.focus_serial,
            lease: engine.client_context.runtime_owner_lease_identity,
            layout: engine.layout_gesture.layout_generation,
            epoch: engine.committed_tail.epoch,
            revision: engine.client_context.surrounding_observation_revision,
        }))
    }

    fn same_field(&self, engine: &LayIbusEngine) -> bool {
        document(engine)
            && self.focus == engine.client_context.focus_serial
            && self.lease == engine.client_context.runtime_owner_lease_identity
            && self.layout == engine.layout_gesture.layout_generation
            && engine.live_context_token().as_ref() == Some(&self.token)
    }

    pub(crate) fn is_current(&self, engine: &LayIbusEngine) -> bool {
        self.same_field(engine)
            && self.epoch == engine.committed_tail.epoch
            && self.revision == engine.client_context.surrounding_observation_revision
    }
}

async fn foreground(deadline: Instant) -> Option<FocusedWindow> {
    desktop::focused_window_until(LayoutBackend::Gnome, deadline).await
}

impl LayIbusEngine {
    // Gecko uses GTK's input module for its own editor. A program label
    // can only exclude the new GtkEntry presentation. It cannot grant an
    // edit or establish the identity of an application or a document.
    pub(crate) fn gnome_gtk_document_prefix(program: &str) -> bool {
        program.contains('/') || !is_firefox_process(std::path::Path::new(program))
    }

    // Native GTK can confirm a completed word including the separator.
    pub(crate) fn gnome_gtk_completed_word(&self) -> bool {
        document(self) && self.committed_tail.buffer.ends_with(' ')
    }

    // A visible continuation can accompany a word already in the document.
    // Ask for the same independent GTK range as after Tab. An IBus echo
    // remains insufficient. The one-gesture pin survives clearing the hint.
    pub(crate) fn gnome_gtk_prediction_word(&self, program: &str) -> bool {
        document_client(self)
            && self.config.nanda_precognition
            && Self::gnome_gtk_document_prefix(program)
            && !self.is_writer_gtk_client()
            && !self.fragment_manual_return_has_mode_origin()
            && !self.composition.legacy_word_preedit_active
            && self.composition.buffer.is_empty()
            && !self.committed_tail.buffer.ends_with(char::is_whitespace)
            && (self.client_context.gtk_word_range.is_some()
                || (self.composition.preedit_visible
                    && !self.composition.preedit_suffix.is_empty()))
    }

    pub(crate) fn gnome_gtk_fragment_return(&self) -> bool {
        // A fragment can select a decoder without replacing the desktop
        // engine. Only the exact closed-word gesture can finish this mode.
        self.fragment_manual_return_has_mode_origin() && self.gtk_word_range_current()
    }

    fn gnome_gtk_spelling_client(&self, record: &PendingImeAutoUndo) -> bool {
        record.boundary_forward_action.is_none()
            && self.stock_gtk3_input_method()
            && self.client_context.managed_input
            && self.client_context.preedit_text_supported
            && !self.has_proven_terminal_input()
            && self.gtk_word_range_current()
            && record.gnome_repeat.as_ref().is_none_or(|old| {
                matches!(&old.field, Some(SpellingField::Gtk(field))
                    if self.client_context.gtk_word_range.as_deref() == Some(field))
            })
            && eligible(self, record)
    }

    // The metadata read may have followed focus to a different editor.
    // Only the original field can be passed on to the full text read.
    fn primed_gnome_pair_field(
        &self,
        token: &AdmissionToken,
        original: &NativeFieldIdentity,
        primed: NativeFieldIdentity,
    ) -> Option<NativeFieldIdentity> {
        (primed.same_receipt_as(original) && self.live_context_token().as_ref() == Some(token))
            .then_some(primed)
    }

    // Equal-width replacements may have no IBus callback in Firefox.
    // On the explicit gesture only, check the unchanged admission and the
    // entire field against the recorded action before using an observation.
    pub(crate) async fn observe_missing_gnome_pair(&mut self) -> zbus::fdo::Result<()> {
        if !document(self) || self.exact_replay_quarantine_active() {
            return Ok(());
        }
        let Some(token) = self.live_context_token() else {
            return Ok(());
        };
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let Some(window) = foreground(deadline).await else {
            return Ok(());
        };
        if !std::fs::read_link(format!("/proc/{}/exe", window.pid))
            .is_ok_and(|exe| is_firefox_process(&exe))
        {
            return Ok(());
        }
        let changed = || zbus::fdo::Error::Failed("Firefox boundary field changed".into());
        let Ok(field) = bounded(deadline, bus::focused_document_identity(window.clone())).await
        else {
            return Ok(());
        };
        // On first use Gecko may expose an empty accessibility cache with
        // caret -1. Prime the text interface, then require a fresh read of
        // the pinned field. The initial count never authorizes a replacement.
        let primed = bounded(deadline, bus::firefox_pair_identity(window.clone()))
            .await
            .map_err(|_| changed())?;
        let field = self
            .primed_gnome_pair_field(&token, &field, primed)
            .ok_or_else(changed)?;
        let (current, actual) = bounded(deadline, bus::read_same_document(window.clone(), &field))
            .await
            .map_err(|_| changed())?;
        if !actual.snapshot.unselected_end()
            || !current.same_receipt_as(&field)
            || foreground(deadline).await.as_ref() != Some(&window)
            || self.live_context_token().as_ref() != Some(&token)
            || self.current_recorded_boundary_precondition().is_none()
            || !self.shared.lock().ok().is_some_and(|state| {
                state
                    .pending_auto_undo
                    .as_ref()
                    .is_some_and(|record| self.observed_pair_matches(record, &actual.snapshot))
            })
        {
            return Err(changed());
        }
        self.observe_document_snapshot(Some(actual.snapshot));
        if self.committed_tail.pending_visible_postcondition.is_some() {
            self.observe_visible_postcondition();
        }
        Ok(())
    }

    pub(crate) async fn gnome_spelling_origin(
        &self,
        record: &PendingImeAutoUndo,
    ) -> Option<Box<GnomeSpelling>> {
        if !eligible(self, record)
            || (record
                .gnome_repeat
                .as_ref()
                .is_some_and(|old| matches!(&old.field, Some(SpellingField::Gtk(_))))
                && !self.gnome_gtk_spelling_client(record))
        {
            return None;
        }
        let token = self.live_context_token()?;
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let window = foreground(deadline).await?;
        let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid)).ok()?;
        let firefox = is_firefox_process(&exe);
        let field = if firefox {
            let field = match record
                .gnome_repeat
                .as_ref()
                .and_then(|pin| pin.firefox_field())
            {
                Some(id) => {
                    if id.desktop != window {
                        return None;
                    }
                    let (current, actual) =
                        bounded(deadline, bus::read_same_document(window.clone(), id))
                            .await
                            .ok()?;
                    if !current.same_receipt_as(id)
                        || self.client_context.surrounding_text_snapshot.as_ref()
                            != Some(&actual.snapshot)
                    {
                        return None;
                    }
                    Some(current)
                }
                None => bounded(deadline, bus::focused_document_identity(window.clone()))
                    .await
                    .ok(),
            };
            if foreground(deadline).await? != window {
                return None;
            }
            field.map(SpellingField::Firefox)
        } else if exe.file_name().is_some_and(|name| name == "chrome") {
            None
        } else if self.gnome_gtk_spelling_client(record) {
            Some(SpellingField::Gtk(
                self.client_context.gtk_word_range.as_deref()?.clone(),
            ))
        } else {
            return None;
        };
        if self.live_context_token().as_ref() != Some(&token)
            || record.gnome_repeat.as_ref().is_some_and(|old| {
                !old.is_current(self) || old.window != window || old.field != field
            })
        {
            return None;
        }
        GnomeSpelling::capture(self, record, window, field)
    }

    pub(crate) fn stage_gnome_spelling(
        &mut self,
        mut record: PendingImeAutoUndo,
        mut origin: Box<GnomeSpelling>,
    ) {
        if !origin.same_field(self) {
            return;
        }
        let Some(dispatch) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return;
        };
        let Some(prefix) = record.visible_tail.strip_suffix(&record.replacement) else {
            return;
        };
        // A pair always carries the sealed forward action. Its manual
        // inverse is not a second autocorrection to learn from.
        let pair = record.boundary_forward_action.is_some();
        let matching_action = dispatch
            .feedback
            .as_ref()
            .is_some_and(|f| f.original == record.replacement && f.replacement == record.original);
        if dispatch.snapshot.source != VisibleTailSource::ImeCommittedTail
            || dispatch.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || dispatch.dispatched_epoch != self.committed_tail.epoch
            || dispatch.expected_suffix.strip_suffix(&record.original) != Some(prefix)
            || dispatch
                .expected_external_snapshot
                .as_ref()
                .is_none_or(|s| s.has_selection())
            || dispatch.native_document.is_some()
            || (if pair {
                !matching_action
            } else {
                dispatch.feedback.is_some()
            })
            || dispatch.space_boundary_commit.is_some()
        {
            return;
        }
        dispatch.feedback = None;
        std::mem::swap(&mut record.original, &mut record.replacement);
        record.visible_tail.clone_from(&dispatch.expected_suffix);
        origin.epoch = dispatch.dispatched_epoch;
        origin.revision = self.client_context.surrounding_observation_revision;
        record.gnome_repeat = Some(origin);
        dispatch.gnome_spelling_return = Some(Box::new(record));
    }

    pub(crate) fn confirm_gnome_spelling(&self, mut record: PendingImeAutoUndo) {
        let Some(pin) = record.gnome_repeat.as_mut() else {
            return;
        };
        // Only the very next observation may confirm this spelling. An
        // intermediate selection or foreign prefix permanently breaks the pin.
        if !pin.same_field(self)
            || pin.revision.checked_add(1)
                != Some(self.client_context.surrounding_observation_revision)
            || !self.current_external_snapshot_agrees_with_owned_tail()
        {
            return;
        }
        // The successful observation can republish the tail during layout sync.
        pin.epoch = self.committed_tail.epoch;
        pin.revision = self.client_context.surrounding_observation_revision;
        self.restore_pending_ime_auto_undo(record);
    }

    // Called only for a matched IBus Reset with the same owner, focus and
    // lease. The successor remains UnknownStart. Only a pinned Firefox
    // document can carry the in-flight result across one such Reset.
    pub(crate) fn record_gnome_spelling_reset(&mut self, current: &AdmissionToken) {
        let Some(record) = self
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .and_then(|p| p.gnome_spelling_return.as_mut())
        else {
            return;
        };
        let Some(pin) = record.gnome_repeat.as_mut() else {
            return;
        };
        if pin.reset
            || pin.firefox_field().is_none()
            || pin.epoch != self.committed_tail.epoch
            || pin.revision != self.client_context.surrounding_observation_revision
            || !current.shares_input_activation(&pin.token)
            || current == &pin.token
        {
            record.gnome_repeat = None;
            return;
        }
        pin.token = current.clone();
        pin.reset = true;
    }

    pub(crate) fn gnome_spelling_inverse_is_current(&self) -> bool {
        if !document(self)
            || self.committed_tail.pending_visible_postcondition.is_some()
            || !self.current_external_snapshot_agrees_with_owned_tail()
            || self.exact_replay_quarantine_active()
        {
            return false;
        }
        self.shared.lock().is_ok_and(|state| {
            self.owns_shared_context_state(&state)
                && state.pending_auto_undo_retry.is_none()
                && state.handoff_tail_epoch == self.committed_tail.epoch
                && state.handoff_tail_buffer == self.committed_tail.buffer
                && state.pending_auto_undo.as_ref().is_some_and(|record| {
                    record
                        .gnome_repeat
                        .as_ref()
                        .is_some_and(|pin| pin.firefox_field().is_some())
                        && crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, record)
                            .is_none()
                })
        })
    }

    pub(crate) fn has_gnome_repeat(&self) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Gnome
            && self.shared.lock().is_ok_and(|state| {
                self.owns_shared_context_state(&state)
                    && state
                        .pending_auto_undo
                        .as_ref()
                        .is_some_and(|r| r.gnome_repeat.is_some())
            })
    }

    async fn read_gnome_spelling(
        &self,
        pin: &GnomeSpelling,
        field: &NativeFieldIdentity,
        record: &PendingImeAutoUndo,
        expected: &SurroundingTextSnapshot,
    ) -> super::NativeResult<SurroundingTextSnapshot> {
        if !pin.is_current(self) || self.exact_replay_quarantine_active() {
            return Err("stale_origin");
        }
        let end = expected
            .text
            .char_indices()
            .nth(expected.cursor_pos as usize)
            .map_or(expected.text.len(), |(offset, _)| offset);
        let (left, right) = expected.text.split_at(end);
        let prefix = left
            .strip_suffix(&record.replacement)
            .ok_or("foreign_range")?;
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let window = foreground(deadline).await.ok_or("no_window")?;
        if window != pin.window {
            return Err("changed_window");
        }
        // The application can still be displaying the exact source or its
        // just-erased range. Observe only, under a single transport deadline.
        // No read may follow a foreign value, selection or changed field.
        let mut first = true;
        while Instant::now() < deadline {
            let (identity, actual) =
                match bounded(deadline, bus::read_same_document(window.clone(), field)).await {
                    Ok(result) => result,
                    Err("native_document_changed") if first => {
                        first = false;
                        continue;
                    }
                    Err(reason) => return Err(reason),
                };
            first = false;
            if !identity.same_receipt_as(field)
                || !pin.is_current(self)
                || foreground(deadline).await.as_ref() != Some(&pin.window)
            {
                return Err("changed_origin");
            }
            let actual = actual.snapshot;
            if actual == *expected {
                return Ok(actual);
            }
            let middle = actual
                .text
                .strip_prefix(prefix)
                .and_then(|s| s.strip_suffix(right))
                .ok_or("foreign_text")?;
            if actual.has_selection()
                || !(middle.is_empty() || middle == record.original)
                || actual.cursor_pos as usize != prefix.chars().count() + middle.chars().count()
            {
                return Err("foreign_range");
            }
            async_io::Timer::at(
                (Instant::now() + std::time::Duration::from_millis(1)).min(deadline),
            )
            .await;
        }
        Err("native_deadline")
    }

    fn retire_gnome_spelling(&mut self) {
        // Keep the fence on this dispatch, but never resurrect a failed pin.
        if let Some(record) = self
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .and_then(|p| p.gnome_spelling_return.as_mut())
        {
            record.gnome_repeat = None;
        }
    }

    pub(crate) async fn observe_pending_gnome_spelling(&mut self) -> bool {
        if !Box::pin(self.observe_gnome_result()).await {
            self.retire_gnome_spelling();
            return false;
        }
        true
    }

    // On a same-length Firefox edit, look for a real result inside the
    // postcondition deadline even if the user's next gesture is much later.
    // Missing evidence leaves the original IBus postcondition untouched.
    pub(crate) async fn observe_gnome_result(&mut self) -> bool {
        let Some(dispatch) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            return false;
        };
        let (Some(record), Some(expected)) = (
            dispatch.gnome_spelling_return.as_ref(),
            dispatch.expected_external_snapshot.as_ref(),
        ) else {
            return false;
        };
        let Some(pin) = record.gnome_repeat.as_ref() else {
            return false;
        };
        let Some(field) = pin.firefox_field() else {
            return false;
        };
        if record.original.chars().count() != record.replacement.chars().count()
            || (record.boundary_forward_action.is_some() && !expected.unselected_end())
        {
            return false;
        }
        let result = Box::pin(self.read_gnome_spelling(pin, field, record, expected)).await;
        self.finish_gnome_observation(result)
    }

    fn finish_gnome_observation(
        &mut self,
        result: super::NativeResult<SurroundingTextSnapshot>,
    ) -> bool {
        let actual = match result {
            Ok(actual) => actual,
            Err(reason) => {
                if crate::trace::enabled() {
                    crate::trace::record(serde_json::json!({"kind":"ibus_gnome_spelling","stage":"read_refused","reason":reason}).to_string());
                }
                // AT-SPI can reject a selection before producing a snapshot.
                // Only an expired read budget leaves the IBus result pending.
                if reason != "native_deadline" {
                    self.retire_gnome_spelling();
                }
                return false;
            }
        };
        self.observe_document_snapshot(Some(actual));
        self.observe_visible_postcondition() == OutcomeProof::ExistingPostconditionConfirmed
            && self.has_gnome_repeat()
    }
}

#[cfg(test)]
#[path = "correction_return/tests.rs"]
mod tests;
