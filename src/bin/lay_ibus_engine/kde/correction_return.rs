//! Confirmed corrections and transferred layout inverses in KDE.
use crate::engine::LayIbusEngine;
use crate::protocol::PendingImeAutoUndo;
use lay::desktop::LayoutBackend;
use lay::typing_cpu::ObservedSystemTransition;

/// Provenance for one already-recorded whole-field layout inverse. A
/// factory transfer invalidates the old token even for the same document.
/// Keep this in the existing undo slot, never as independent word authority.
#[derive(Clone, Debug)]
pub(crate) struct ProjectionReceipt {
    token: crate::context_admission::AdmissionToken,
    epoch: u64,
    reset: bool,
    target: ProjectionTarget,
    firefox_field: Option<Box<crate::window_interaction::NativeFieldIdentity>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProjectionTarget {
    Awaiting,
    Returning(std::time::Instant),
    Bound(u64),
    Revoked,
}

impl ProjectionReceipt {
    pub(crate) fn capture(
        engine: &LayIbusEngine,
        original: &str,
        replacement: &str,
    ) -> Option<Box<Self>> {
        use crate::engine::SystemOutcomeKind;
        use lay::text_edit::VisibleTailSource;
        let dispatch = engine
            .committed_tail
            .pending_visible_postcondition
            .as_ref()?;
        let feedback = dispatch.feedback.as_ref()?;
        let expected = dispatch.expected_external_snapshot.as_ref()?;
        let word = original.strip_suffix(' ')?;
        let result = replacement.strip_suffix(' ')?;
        if engine.config.active_layout_backend() != LayoutBackend::Kde
            || !engine.client_context.surrounding_text_supported
            || engine.client_context.exact_surrounding_refresh_available
            || engine.content_is_sensitive()
            || engine.uses_native_terminal_input()
            || engine.atomic.active
            || engine.context_handoff_sealed
            || dispatch.snapshot.source != VisibleTailSource::ImeCommittedTail
            || dispatch.snapshot.focus_id.as_deref() != Some(&engine.path)
            || feedback.source != dispatch.snapshot.source
            || !matches!(feedback.kind, SystemOutcomeKind::LayoutProjection)
            || word.is_empty()
            || word.contains(char::is_whitespace)
            || result.is_empty()
            || result.contains(char::is_whitespace)
            || feedback.original != word
            || feedback.replacement != replacement
            || dispatch.native_document.is_some()
            || dispatch.space_boundary_commit.is_some()
            || dispatch.expected_suffix != replacement
            || engine.committed_tail.buffer != replacement
            || expected.has_selection()
            || expected.text != replacement
            || expected.cursor_pos as usize != replacement.chars().count()
            || dispatch.dispatched_epoch != engine.committed_tail.epoch
        {
            return None;
        }
        Some(Box::new(Self {
            token: engine.live_context_token()?,
            epoch: dispatch.dispatched_epoch,
            reset: false,
            target: ProjectionTarget::Awaiting,
            firefox_field: None,
        }))
    }

    pub(crate) fn matched_reset(
        &mut self,
        current: &crate::context_admission::AdmissionToken,
        epoch: u64,
    ) -> bool {
        if self.reset
            || self.transferred()
            || self.epoch != epoch
            || !current.shares_input_activation(&self.token)
            || current == &self.token
        {
            return false;
        }
        self.token = current.clone();
        self.reset = true;
        true
    }

    pub(crate) fn bind(
        &mut self,
        grant: &crate::context_admission::TransferGrant,
        target: &crate::context_admission::AdmissionToken,
        revision: u64,
    ) -> bool {
        use crate::context_admission::{WordCompleteness, WordScope};
        if self.transferred()
            || self.epoch != grant.source_tail_epoch
            || !self.token.matches_owner(&grant.source_owner)
            || !target.matches_owner(&grant.target_owner)
            || self.token.exact_field_receipt() != target.exact_field_receipt()
            || (self.reset
                && !self
                    .token
                    .matches_word_scope(&WordScope::new(grant.lineage)))
            || self.reset != (grant.lineage.completeness == WordCompleteness::UnknownStart)
        {
            return false;
        }
        self.token = target.clone();
        let Some(next) = revision.checked_add(1) else {
            return false;
        };
        self.target = ProjectionTarget::Bound(next);
        true
    }

    pub(crate) fn transferred(&self) -> bool {
        matches!(
            self.target,
            ProjectionTarget::Bound(_) | ProjectionTarget::Revoked
        )
    }

    // Only the transfer is timed from its own dispatch. The original undo
    // timestamp still bounds every use, including a long series of returns.
    pub(crate) fn transfer_start(&self, original: std::time::Instant) -> std::time::Instant {
        match self.target {
            ProjectionTarget::Returning(dispatched) => dispatched,
            _ => original,
        }
    }

    // Losing an already restricted receipt must not make the original
    // spelling available through an ordinary matching-suffix edit.
    pub(crate) fn revoke_if_transferred(&mut self) -> bool {
        if !self.transferred() {
            return false;
        }
        self.target = ProjectionTarget::Revoked;
        true
    }

    pub(crate) fn can_consume(&self, engine: &LayIbusEngine, undo: &PendingImeAutoUndo) -> bool {
        !self.transferred()
            || (self.current(engine, false)
                && undo.visible_tail == undo.replacement
                && engine
                    .client_context
                    .surrounding_text_snapshot
                    .as_ref()
                    .is_some_and(|s| {
                        !s.has_selection()
                            && s.text == undo.replacement
                            && s.cursor_pos as usize == s.text.chars().count()
                    }))
    }

    pub(crate) fn current(&self, engine: &LayIbusEngine, require_reset: bool) -> bool {
        (!require_reset || self.reset)
            && self.target
                == ProjectionTarget::Bound(engine.client_context.surrounding_observation_revision)
            && self.epoch == engine.committed_tail.epoch
            && engine.live_context_token().as_ref() == Some(&self.token)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FieldReceipt {
    focus: u64,
    lease: u64,
    epoch: u64,
    revision: u64,
    source: FieldSource,
}

#[derive(Clone, Debug)]
enum FieldSource {
    Terminal(TerminalField),
    NativePair {
        field: Box<crate::window_interaction::NativeFieldIdentity>,
    },
    Xim(Box<crate::window_interaction::XimSpellingReturn>),
    Surrounding(Option<Box<DocumentReturn>>),
    // A transfer can carry this identity, never an editable snapshot.
    PendingProjection,
    Chrome {
        identity: Box<crate::window_interaction::NativeFieldIdentity>,
        choice: ChromeSpellingChoice,
    },
}

// A repeat is an inverse of the last *confirmed* surface. The original
// correction and its manual reapplication are not negative evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ChromeSpellingChoice {
    Original,
    Correction,
    NoLearning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReturnClient {
    Firefox,
    Editor,
    Writer,
}

/// Extra identity for a missing notification only. A real IBus result
/// continues through the ordinary surrounding-text receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DocumentReturn {
    pub(crate) token: crate::context_admission::AdmissionToken,
    pub(crate) layout: u64,
    pub(crate) field: crate::window_interaction::NativeFieldIdentity,
    pub(crate) client: ReturnClient,
    // The field confirmed the last change without an IBus caret callback.
    // Its position must never seed a relative DeleteSurroundingText.
    pub(crate) range_only: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TerminalField {
    field: String,
    cell_width: i32,
    layout: u64,
    ru: bool,
}

impl TerminalField {
    fn capture(engine: &LayIbusEngine) -> Option<Self> {
        if !engine.uses_native_terminal_input()
            || !engine.terminal_committed_tail_executor_available()
            || engine
                .committed_tail
                .pending_visible_postcondition
                .is_some()
            || engine.client_context.native_document_binding.is_some()
            || engine.context_handoff_sealed
            || engine.content_is_sensitive()
        {
            return None;
        }
        let field = engine.terminal_input_focus_receipt()?;
        (!field.is_empty()).then_some(Self {
            field,
            cell_width: engine.client_context.cursor_cell_width,
            layout: engine.layout_gesture.layout_generation,
            ru: engine.layout_gesture.layout_is_ru,
        })
    }
}

impl FieldReceipt {
    pub(crate) fn for_xim(
        engine: &LayIbusEngine,
        pin: Box<crate::window_interaction::XimSpellingReturn>,
    ) -> Self {
        Self {
            focus: engine.client_context.focus_serial,
            lease: engine.client_context.runtime_owner_lease_identity,
            epoch: engine.committed_tail.epoch,
            revision: engine.client_context.surrounding_observation_revision,
            source: FieldSource::Xim(pin),
        }
    }
    pub(crate) fn xim_spelling(&self) -> Option<&crate::window_interaction::XimSpellingReturn> {
        match &self.source {
            FieldSource::Xim(pin) => Some(pin),
            _ => None,
        }
    }

    fn same_field(&self, engine: &LayIbusEngine) -> bool {
        engine.config.active_layout_backend() == LayoutBackend::Kde
            && self.focus == engine.client_context.focus_serial
            && self.lease == engine.client_context.runtime_owner_lease_identity
            && !engine.atomic.active
            && !engine.content_is_sensitive()
    }

    pub(crate) fn awaits_stock_result(&self, engine: &LayIbusEngine) -> bool {
        matches!(self.source, FieldSource::Surrounding(_))
            && self.same_field(engine)
            && self.epoch == engine.committed_tail.epoch
            && self.revision < engine.client_context.surrounding_observation_revision
    }

    pub(crate) fn document_origin_at_current_revision(
        &self,
        engine: &LayIbusEngine,
    ) -> Option<&DocumentReturn> {
        let FieldSource::Surrounding(Some(origin)) = &self.source else {
            return None;
        };
        (self.same_field(engine)
            && self.epoch == engine.committed_tail.epoch
            && self.revision == engine.client_context.surrounding_observation_revision
            && origin.layout == engine.layout_gesture.layout_generation
            && engine.live_context_token().as_ref() == Some(&origin.token))
        .then_some(origin)
    }

    pub(crate) fn require_firefox_range(&mut self) -> bool {
        let FieldSource::Surrounding(Some(origin)) = &mut self.source else {
            return false;
        };
        if origin.client != ReturnClient::Firefox {
            return false;
        }
        origin.range_only = true;
        true
    }

    pub(crate) fn is_chrome_spelling(&self) -> bool {
        matches!(self.source, FieldSource::Chrome { .. })
    }

    pub(crate) fn can_reobserve_chrome(&self, engine: &LayIbusEngine) -> bool {
        self.is_chrome_spelling()
            && self.same_field(engine)
            && self.epoch == engine.committed_tail.epoch
            && self.revision == engine.client_context.surrounding_observation_revision
    }

    pub(crate) fn is_current(&self, engine: &LayIbusEngine) -> bool {
        if !self.same_field(engine) || self.epoch != engine.committed_tail.epoch {
            return false;
        }
        let revision = engine.client_context.surrounding_observation_revision;
        match &self.source {
            FieldSource::PendingProjection => false,
            FieldSource::Terminal(field) => {
                self.revision == revision && TerminalField::capture(engine).as_ref() == Some(field)
            }
            FieldSource::NativePair { field, .. } => {
                self.revision == revision && self.matches_native_pair(engine, field)
            }
            FieldSource::Xim(pin) => self.revision == revision && pin.current(engine),
            FieldSource::Surrounding(_) => {
                self.revision == revision
                    && engine.current_external_snapshot_agrees_with_owned_tail()
            }
            // The observer drops its connection after confirmation. The
            // next explicit gesture must read this same physical field again.
            FieldSource::Chrome { identity, .. } => {
                (self.revision == revision || self.revision.checked_add(1) == Some(revision))
                    && engine.closed_chrome_field_matches(identity)
            }
        }
    }

    fn matches_native_pair(
        &self,
        engine: &LayIbusEngine,
        field: &crate::window_interaction::NativeFieldIdentity,
    ) -> bool {
        self.same_field(engine)
            && engine.confirmed_native_pair()
            && engine
                .client_context
                .native_document_binding
                .as_ref()
                .is_some_and(|b| b.identity().continues_from(field))
    }
}

impl LayIbusEngine {
    pub(crate) fn native_pair_awaiting_selection(&self) -> Option<&PendingImeAutoUndo> {
        let pending = self.committed_tail.pending_visible_postcondition.as_ref()?;
        let record = pending.kde_correction_return.as_deref()?;
        let receipt = record.kde_repeat.as_ref()?;
        let FieldSource::NativePair { field } = &receipt.source else {
            return None;
        };
        (receipt.same_field(self)
            && receipt.epoch == pending.dispatched_epoch
            && receipt.revision == self.client_context.surrounding_observation_revision
            && pending.native_document.as_ref().is_some_and(|binding| {
                binding.is_preedit_pair() && binding.identity().continues_from(field)
            }))
        .then_some(record)
    }

    pub(crate) fn advance_native_pair_selection_receipt(&mut self, previous_revision: u64) {
        let revision = self.client_context.surrounding_observation_revision;
        if previous_revision.checked_add(1) != Some(revision) {
            return;
        }
        let Some(receipt) = self
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .and_then(|pending| pending.kde_correction_return.as_mut())
            .and_then(|record| record.kde_repeat.as_mut())
        else {
            return;
        };
        if matches!(receipt.source, FieldSource::NativePair { .. })
            && receipt.revision == previous_revision
        {
            // Each verified selection can advance one adjacent revision.
            // The exact unselected result still has to confirm the inverse.
            receipt.revision = revision;
        }
    }

    /// Only a recorded two-word operation may be repeated. The live
    /// transport witnesses the same field, never an inferred replacement.
    pub(crate) fn confirmed_pair_repeat_action(
        &self,
        record: &PendingImeAutoUndo,
    ) -> Option<lay::text_edit::EditAction> {
        let receipt = record.kde_repeat.as_ref()?;
        if !matches!(
            receipt.source,
            FieldSource::Terminal(_) | FieldSource::NativePair { .. } | FieldSource::Xim(_)
        ) {
            return self.document_pair_repeat_action(record);
        }
        if !receipt.is_current(self)
            || self.committed_tail.pending_visible_postcondition.is_some()
            || self.committed_tail.buffer != record.visible_tail
            || !record.visible_tail.ends_with(&record.replacement)
            || self.context_handoff_sealed
            || !self.composition.buffer.is_empty()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
        {
            return None;
        }
        Self::recorded_pair_repeat_action(record)
    }

    // A completed composition may have no sender-side field snapshot.
    // A known receiver can pin the already recorded projection only after
    // stock IBus has reported its entire result. Never recreate a lost
    // Reset proof, or infer an original from the observed text.
    fn known_projection_source(&self) -> Option<PendingImeAutoUndo> {
        let state = self.shared.lock().ok()?;
        let record = state.pending_auto_undo.as_ref()?;
        if record.transition != ObservedSystemTransition::LayoutProjection
            || record.kde_projection.is_some()
            || record.kde_repeat.is_some()
            || state.pending_auto_undo_retry.is_some()
            || state.autocorrect_suppression.is_some()
            || !self.owns_shared_context_state(&state)
            || state.handoff_tail_epoch != self.committed_tail.epoch
            || state.handoff_tail_buffer != record.visible_tail
            || crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, record).is_some()
        {
            return None;
        }
        let original = record.original.strip_suffix(' ')?;
        let result = record.replacement.strip_suffix([' ', '\u{a0}'])?;
        if original.is_empty()
            || original.contains(char::is_whitespace)
            || original == result
            || lay::dict::convert(original, lay::dict::detect_direction(original)) != result
        {
            return None;
        }
        Some(record.clone())
    }

    // Pin before dispatch. The inverse remains inert across the next
    // transfer until the same field reports the exact full result.
    pub(crate) fn pin_projection_source(
        &self,
        origin: impl FnOnce(&Self, &PendingImeAutoUndo) -> Option<Box<DocumentReturn>>,
    ) {
        let known = self.context_word_is_known();
        if known && !self.config.auto_switch_layout {
            return;
        }
        let record = self.transferred_kde_inverse(!known).or_else(|| {
            if known {
                self.known_projection_source()
            } else {
                None
            }
        });
        let Some(record) = record else {
            return;
        };
        if record.kde_repeat.is_some() || !self.stock_projection_inverse_visible(&record) {
            return;
        }
        let Some(origin) = origin(self, &record) else {
            return;
        };
        if self.live_context_token().as_ref() != Some(&origin.token)
            || self.layout_gesture.layout_generation != origin.layout
        {
            return;
        }
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&state)
            || state.pending_auto_undo_retry.is_some()
            || state.autocorrect_suppression.is_some()
            || state.handoff_tail_epoch != self.committed_tail.epoch
            || state.handoff_tail_buffer != record.visible_tail
        {
            return;
        }
        let Some(pending) = state.pending_auto_undo.as_mut() else {
            return;
        };
        if pending.recorded_at != record.recorded_at
            || pending.original != record.original
            || pending.replacement != record.replacement
            || pending.visible_tail != record.visible_tail
            || pending.transition != record.transition
            || pending.kde_projection.is_some() != record.kde_projection.is_some()
            || pending.recorded_boundary_precondition.is_some()
            || pending.boundary_forward_action.is_some()
            || pending.atomic_submission_proven
            || pending.kde_repeat.is_some()
            || crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, pending).is_some()
        {
            return;
        }
        if known && pending.kde_projection.is_none() {
            pending.kde_projection = Some(Box::new(ProjectionReceipt {
                token: origin.token,
                epoch: self.committed_tail.epoch,
                reset: false,
                target: ProjectionTarget::Bound(
                    self.client_context.surrounding_observation_revision,
                ),
                firefox_field: Some(Box::new(origin.field)),
            }));
        } else if let Some(proof) = pending.kde_projection.as_deref_mut() {
            if proof.reset != known && proof.token == origin.token && proof.current(self, !known) {
                proof.firefox_field = Some(Box::new(origin.field));
            }
        }
    }

    fn stage_firefox_projection_repeat(&self, mut record: PendingImeAutoUndo) {
        let Some(proof) = record.kde_projection.as_deref() else {
            return;
        };
        let Some(dispatch) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            return;
        };
        let Some(expected) = dispatch.expected_external_snapshot.as_ref() else {
            return;
        };
        // The returning record must keep the original word completeness.
        if proof.reset == self.context_word_is_known()
            || !matches!(proof.target, ProjectionTarget::Bound(_))
            || self.config.active_layout_backend() != LayoutBackend::Kde
            || self.atomic.active
            || self.content_is_sensitive()
            || record.recorded_boundary_precondition.is_some()
            || record.boundary_forward_action.is_some()
            || record.atomic_submission_proven
            || record.visible_tail != record.replacement
            || dispatch.snapshot.source != lay::text_edit::VisibleTailSource::ImeCommittedTail
            || dispatch.snapshot.focus_id.as_deref() != Some(&self.path)
            || dispatch.dispatched_epoch != self.committed_tail.epoch
            || dispatch.feedback.is_some()
            || dispatch.space_boundary_commit.is_some()
            || dispatch.native_document.is_some()
            || dispatch.layout_sync_text.is_some()
            || dispatch.expected_suffix != record.original
            || expected.text != record.original
            || expected.has_selection()
            || expected.cursor_pos as usize != expected.text.chars().count()
            || self.committed_tail.buffer != record.original
        {
            return;
        }
        // The source is captured before sending any text. Never look up
        // a new origin from the window that happens to be active afterwards.
        if proof.firefox_field.is_none() || self.live_context_token().as_ref() != Some(&proof.token)
        {
            return;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&shared)
            || shared.handoff_tail_epoch != dispatch.dispatched_epoch
            || shared.handoff_tail_buffer != expected.text
            || shared.pending_auto_undo.is_some()
            || shared.pending_auto_undo_retry.is_some()
            || shared.autocorrect_suppression.is_some()
        {
            return;
        }
        std::mem::swap(&mut record.original, &mut record.replacement);
        // Keep the emitted separator for the next dispatch. Firefox can
        // render that one slot as NBSP again on the new observation.
        if record.original.ends_with('\u{a0}') {
            record.original.pop();
            record.original.push(' ');
        }
        record.visible_tail.clone_from(&record.replacement);
        let Some(proof) = record.kde_projection.as_deref_mut() else {
            return;
        };
        proof.epoch = dispatch.dispatched_epoch;
        proof.target = ProjectionTarget::Returning(dispatch.dispatched_at);
        record.kde_repeat = Some(FieldReceipt {
            focus: self.client_context.focus_serial,
            lease: self.client_context.runtime_owner_lease_identity,
            epoch: dispatch.dispatched_epoch,
            revision: self.client_context.surrounding_observation_revision,
            source: FieldSource::PendingProjection,
        });
        shared.pending_auto_undo = Some(record);
    }

    pub(crate) fn take_firefox_projection_repeat(
        &self,
    ) -> Option<(
        PendingImeAutoUndo,
        Box<crate::window_interaction::NativeFieldIdentity>,
    )> {
        let mut state = self.shared.lock().ok()?;
        if !self.owns_shared_context_state(&state) {
            return None;
        }
        let receipt = state.pending_auto_undo.as_ref()?.kde_repeat.as_ref()?;
        if !matches!(receipt.source, FieldSource::PendingProjection) {
            return None;
        }
        let record = state.pending_auto_undo.take()?;
        let field = record.kde_projection.as_ref()?.firefox_field.clone()?;
        if state.handoff_tail_epoch != self.committed_tail.epoch
            || state.handoff_tail_buffer != self.committed_tail.buffer
            || state.pending_auto_undo_retry.is_some()
            || state.autocorrect_suppression.is_some()
            || record.visible_tail != self.committed_tail.buffer
        {
            return None;
        }
        Some((record, field))
    }

    pub(crate) fn firefox_projection_read_allowed(&self, record: &PendingImeAutoUndo) -> bool {
        let Some(proof) = record.kde_projection.as_deref() else {
            return false;
        };
        self.config.active_layout_backend() == LayoutBackend::Kde
            && self.config.trigger == "double-lshift"
            && proof.reset != self.context_word_is_known()
            && (proof.reset || self.config.auto_switch_layout)
            && proof.firefox_field.is_some()
            && proof.epoch == self.committed_tail.epoch
            && self.live_context_token().as_ref() == Some(&proof.token)
            && match self.client_context.surrounding_text_snapshot.as_ref() {
                None => self
                    .client_context
                    .surrounding_observation_revision
                    .checked_add(1)
                    .is_some_and(|n| proof.target == ProjectionTarget::Bound(n)),
                Some(observed) => {
                    proof.current(self, false)
                        && self.client_context.surrounding_text_callback_observed
                        && !observed.has_selection()
                        && observed.cursor_pos as usize == observed.text.chars().count()
                        && (observed.text == record.replacement
                            || observed.text.strip_suffix('\u{a0}').is_some_and(|word| {
                                record.replacement.strip_suffix(' ') == Some(word)
                            }))
                }
            }
            && self.committed_tail.pending_visible_postcondition.is_none()
            && self.committed_tail.buffer == record.replacement
            && record.recorded_at.elapsed() <= crate::tail_memory::IME_AUTO_UNDO_MAX_AGE
    }

    pub(crate) fn confirm_firefox_projection_repeat(&self, mut record: PendingImeAutoUndo) -> bool {
        if !record.kde_projection.as_ref().is_some_and(|proof| {
            proof.reset != self.context_word_is_known() && proof.current(self, false)
        }) || !self.stock_projection_inverse_visible(&record)
        {
            return false;
        }
        record.kde_repeat = Some(FieldReceipt {
            focus: self.client_context.focus_serial,
            lease: self.client_context.runtime_owner_lease_identity,
            epoch: self.committed_tail.epoch,
            revision: self.client_context.surrounding_observation_revision,
            source: FieldSource::Surrounding(None),
        });
        {
            let Ok(mut state) = self.shared.lock() else {
                return false;
            };
            if !self.owns_shared_context_state(&state)
                || state.pending_auto_undo.is_some()
                || state.pending_auto_undo_retry.is_some()
                || state.autocorrect_suppression.is_some()
                || state.handoff_tail_epoch != self.committed_tail.epoch
                || state.handoff_tail_buffer != record.visible_tail
            {
                return false;
            }
            state.pending_auto_undo = Some(record);
        }
        self.transferred_kde_inverse(!self.context_word_is_known())
            .is_some_and(|undo| self.stock_projection_inverse_visible(&undo))
    }

    pub(crate) fn defers_chrome_spelling_rejection(&self, record: &PendingImeAutoUndo) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Kde
            && record.transition == ObservedSystemTransition::Correction
            && record.boundary_forward_action.is_none()
            && record.recorded_boundary_precondition.is_none()
            && !record.atomic_submission_proven
            && !self.atomic.active
            && self.pending_closed_manual_return()
    }

    pub(crate) fn confirmed_chrome_spelling_rejection(&self, record: &PendingImeAutoUndo) -> bool {
        let Some(receipt) = record.kde_repeat.as_ref() else {
            return false;
        };
        let FieldSource::Chrome {
            identity,
            choice: ChromeSpellingChoice::Original,
        } = &receipt.source
        else {
            return false;
        };
        // The native reader releases both handles after confirmation. A new
        // observation must never lend its field identity to the old receipt.
        receipt.can_reobserve_chrome(self)
            && !self.context_handoff_sealed
            && self.content_allows_personalization()
            && self.committed_tail.pending_visible_postcondition.is_none()
            && record.transition == ObservedSystemTransition::Correction
            && record.recorded_at.elapsed() <= crate::tail_memory::IME_AUTO_UNDO_MAX_AGE
            && record.visible_tail == self.committed_tail.buffer
            && record.visible_tail.ends_with(&record.replacement)
            && self.context_word_is_known()
            && if self.client_context.native_document_binding.is_some() {
                self.closed_chrome_field_matches(identity)
            } else {
                self.client_context.surrounding_text_snapshot.is_none()
            }
    }

    /// AT-SPI can yield to the observer. Check edit authority on both sides
    /// of the read, including a FocusOut waiting for its transfer callback.
    pub(crate) fn checked_pair_return_origin(
        &self,
        record: &PendingImeAutoUndo,
        read: impl FnOnce(
            &Self,
            &PendingImeAutoUndo,
        ) -> Result<Option<Box<DocumentReturn>>, &'static str>,
    ) -> zbus::fdo::Result<Option<Box<DocumentReturn>>> {
        let changed = || zbus::fdo::Error::Failed("Firefox correction field changed".into());
        let token = self.context_token.as_ref().ok_or_else(changed)?;
        let admission = self.context_admission.as_ref().ok_or_else(changed)?;
        if !admission.revalidate_bridge(token) {
            return Err(changed());
        }
        let pin = read(self, record).map_err(|_| changed())?;
        if !admission.revalidate_bridge(token)
            || (record.kde_repeat.is_some() && pin.is_none())
            || pin.as_ref().is_some_and(|p| {
                &p.token != token
                    || p.layout != self.layout_gesture.layout_generation
                    || record.kde_repeat.as_ref().is_some_and(|r| {
                        r.document_origin_at_current_revision(self)
                            .is_none_or(|old| old.field != p.field || old.client != p.client)
                    })
            })
        {
            return Err(changed());
        }
        Ok(pin)
    }

    /// Preserve the first correction's expiry across every turn. Document
    /// clients still need a separate exact post-edit observation.
    pub(crate) fn stage_kde_correction_return(
        &mut self,
        record: PendingImeAutoUndo,
        pair_origin: Option<Box<DocumentReturn>>,
    ) {
        self.stage_kde_return_with_origin(record, |engine, record| {
            if record.boundary_forward_action.is_none() {
                return engine.firefox_spelling_origin(record);
            }
            // The observer can already have received the Reset generated
            // by our edit. Stage only the exact old field. The callback
            // must still match that activation and the client must report
            // the complete replacement before another gesture is allowed.
            pair_origin.filter(|pin| {
                (engine.context_token.as_ref() == Some(&pin.token)
                    || engine.same_pair_range_dispatch(pin))
                    && engine.layout_gesture.layout_generation == pin.layout
            })
        });
    }

    pub(crate) fn stage_kde_return_with_origin(
        &mut self,
        mut record: PendingImeAutoUndo,
        origin: impl FnOnce(&Self, &PendingImeAutoUndo) -> Option<Box<DocumentReturn>>,
    ) {
        if record.transition == ObservedSystemTransition::LayoutProjection {
            self.stage_firefox_projection_repeat(record);
            return;
        }
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || self.atomic.active
            || record.transition != ObservedSystemTransition::Correction
            || record.recorded_boundary_precondition.is_some()
            || record.atomic_submission_proven
        {
            return;
        }
        let pair = record.boundary_forward_action.is_some();
        // Suppress duplicate learning for a matching manual replay even
        // when the next field pin is no longer available.
        let manual_feedback = pair
            && record.kde_repeat.is_some()
            && self
                .committed_tail
                .pending_visible_postcondition
                .as_mut()
                .is_some_and(|d| {
                    d.feedback
                        .take_if(|f| {
                            f.original == record.replacement && f.replacement == record.original
                        })
                        .is_some()
                });
        let native_pair = pair && self.has_native_pair_transport();
        let xim_pair = self.has_manual_spelling_line()
            && record
                .kde_repeat
                .as_ref()
                .is_some_and(|r| r.xim_spelling().is_some());
        if pair
            && !self.stock_pair_client()
            && !native_pair
            && !self.uses_native_terminal_input()
            && !xim_pair
        {
            return;
        }
        let expected_words = if pair { 2 } else { 1 };
        let ru = self.layout_gesture.layout_is_ru;
        if [&record.original, &record.replacement].iter().any(|text| {
            text.split_whitespace().count() != expected_words
                || lay::keyboard::preferred_layout_for_text(text, ru) != ru
        }) {
            return;
        }
        std::mem::swap(&mut record.original, &mut record.replacement);
        if self.uses_native_terminal_input() || self.has_manual_spelling_line() {
            // The one-frame terminal erase already completed locally. Keep
            // only its inverse for the same owned line, never a document
            // observation or evidence that the client accepted the edit.
            let Some(prefix) = record.visible_tail.strip_suffix(&record.original) else {
                return;
            };
            if self.committed_tail.buffer.strip_suffix(&record.replacement) != Some(prefix) {
                return;
            }
            let source = if self.has_manual_spelling_line() {
                let Some(pin) = self.xim_spelling_return(&record.original, &record.replacement)
                else {
                    return;
                };
                FieldSource::Xim(pin)
            } else {
                let Some(terminal) = TerminalField::capture(self) else {
                    return;
                };
                FieldSource::Terminal(terminal)
            };
            record.visible_tail.clone_from(&self.committed_tail.buffer);
            record.kde_repeat = Some(FieldReceipt {
                focus: self.client_context.focus_serial,
                lease: self.client_context.runtime_owner_lease_identity,
                epoch: self.committed_tail.epoch,
                revision: self.client_context.surrounding_observation_revision,
                source,
            });
            self.restore_pending_ime_auto_undo(record);
            return;
        }
        let closed = self.pending_closed_manual_return();
        let choice = if closed && self.content_allows_personalization() {
            match record.kde_repeat.as_ref().map(|r| &r.source) {
                None => ChromeSpellingChoice::Original,
                Some(FieldSource::Chrome {
                    choice: ChromeSpellingChoice::Original,
                    ..
                }) => ChromeSpellingChoice::Correction,
                Some(FieldSource::Chrome {
                    choice: ChromeSpellingChoice::Correction,
                    ..
                }) => ChromeSpellingChoice::Original,
                _ => ChromeSpellingChoice::NoLearning,
            }
        } else {
            ChromeSpellingChoice::NoLearning
        };
        let firefox = origin(self, &record);
        let Some(dispatch) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return;
        };
        if dispatch.expected_external_snapshot.is_none()
            || (dispatch.native_document.is_some() && !closed && !native_pair)
        {
            return;
        }
        if native_pair {
            let Some(binding) = dispatch
                .native_document
                .as_ref()
                .filter(|b| b.is_preedit_pair())
            else {
                return;
            };
            let Some(prefix) = record.visible_tail.strip_suffix(&record.original) else {
                return;
            };
            if dispatch.space_boundary_commit.is_some()
                || dispatch.expected_suffix.strip_suffix(&record.replacement) != Some(prefix)
                || record.kde_repeat.as_ref().is_some_and(|receipt| {
                    !matches!(&receipt.source, FieldSource::NativePair { field: previous, .. }
                        if binding.identity().continues_from(previous))
                })
                || (!manual_feedback
                    && !dispatch.feedback.as_ref().is_some_and(|feedback| {
                        feedback.original == record.original
                            && feedback.replacement == record.replacement
                    }))
            {
                return;
            }
            dispatch.feedback = None;
        } else if pair {
            let Some(prefix) = record.visible_tail.strip_suffix(&record.original) else {
                return;
            };
            let Some(current) = firefox.as_deref() else {
                return;
            };
            if record.kde_repeat.as_ref().is_some_and(|receipt| {
                !matches!(&receipt.source, FieldSource::Surrounding(Some(previous))
                    if previous.field == current.field && previous.token == current.token
                        && previous.layout == current.layout)
            }) || dispatch.native_document.is_some()
                || dispatch
                    .expected_external_snapshot
                    .as_ref()
                    .is_none_or(|s| s.pair_neighbors(&dispatch.expected_suffix).is_none())
                || dispatch.space_boundary_commit.is_some()
                || dispatch.expected_suffix.strip_suffix(&record.replacement) != Some(prefix)
                || (!manual_feedback
                    && !dispatch.feedback.as_ref().is_some_and(|feedback| {
                        feedback.original == record.original
                            && feedback.replacement == record.replacement
                    }))
            {
                return;
            }
            // A manual repetition has no new automatic correction to learn.
            dispatch.feedback = None;
        }
        record.visible_tail.clone_from(&dispatch.expected_suffix);
        record.kde_repeat = Some(FieldReceipt {
            focus: self.client_context.focus_serial,
            lease: self.client_context.runtime_owner_lease_identity,
            epoch: dispatch.dispatched_epoch,
            revision: self.client_context.surrounding_observation_revision,
            source: match dispatch.native_document.as_ref() {
                Some(binding) if native_pair => FieldSource::NativePair {
                    field: Box::new(binding.identity().clone()),
                },
                Some(binding) => FieldSource::Chrome {
                    identity: Box::new(binding.identity().clone()),
                    choice,
                },
                None => FieldSource::Surrounding(firefox),
            },
        });
        if pair {
            record.kde_pair = record
                .kde_repeat
                .as_ref()
                .and_then(boundary_return::PairReceipt::manual);
        }
        dispatch.kde_correction_return = Some(Box::new(record));
    }

    pub(crate) fn confirm_kde_correction_return(&self, mut record: PendingImeAutoUndo) {
        let Some(receipt) = record.kde_repeat.as_mut() else {
            return;
        };
        if !receipt.same_field(self)
            || receipt.revision >= self.client_context.surrounding_observation_revision
        {
            return;
        }
        // The postcondition checked the dispatch epoch. Its layout sync can
        // publish the confirmed tail once more, even in the current layout.
        receipt.epoch = self.committed_tail.epoch;
        receipt.revision = self.client_context.surrounding_observation_revision;
        if let FieldSource::Chrome { choice, .. } = &mut receipt.source {
            if !self.content_allows_personalization() {
                *choice = ChromeSpellingChoice::NoLearning;
            }
        }
        self.restore_pending_ime_auto_undo(record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::SurroundingTextSnapshot;
    use crate::output::{EngineOutput, TestEngineOutput};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};

    fn observed(engine: &mut LayIbusEngine, word: &str) {
        let cursor = 4 + word.chars().count() as u32;
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            format!("MID {word}END"),
            cursor,
            cursor,
        )));
        engine.observe_visible_postcondition();
    }

    fn corrected(backend: LayoutBackend) -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test/repeat".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".into(),
                layout_backend: backend.label().into(),
                auto_replace: true,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(41);
        for ch in "которое ".chars() {
            engine.push_tail_char(ch);
        }
        observed(&mut engine, "которое ");
        engine.remember_pending_ime_auto_undo(
            "кторое ".into(),
            "которое ".into(),
            ObservedSystemTransition::Correction,
        );
        engine
    }

    fn terminal_correction() -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test/terminal-return".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".into(),
                layout_backend: LayoutBackend::Kde.label().into(),
                auto_replace: true,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(9);
        engine.client_context.content_purpose = crate::engine::IBUS_INPUT_PURPOSE_TERMINAL;
        engine.client_context.cursor_cell_width = 10;
        engine.client_context.focus_receipt = Some("terminal-field".into());
        for ch in "MID которое ".chars() {
            engine.push_tail_char(ch);
        }
        engine.remember_pending_ime_auto_undo(
            "кторое ".into(),
            "которое ".into(),
            ObservedSystemTransition::Correction,
        );
        engine
    }

    fn terminal_turn(engine: &mut LayIbusEngine, before: &str, after: &str) {
        let mut out = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert_eq!(
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut out)))
                .unwrap(),
            Some(true),
            "{before:?} -> {after:?}"
        );
        let expected = "\u{7f}".repeat(before.chars().count()) + after;
        assert_eq!(out.committed_texts, [expected]);
        assert!(out.surrounding_deletes.is_empty());
        assert_eq!(engine.committed_tail.buffer, format!("MID {after}"));
    }

    #[test]
    fn terminal_pair_repeats_the_entire_recorded_change_only_in_its_field() {
        let name = "kde::correction_return::tests::terminal_pair_repeats_the_entire_recorded_change_only_in_its_field";
        if !crate::space_boundary_pair_tests::isolated_case(name) {
            return;
        }
        let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
        let mut engine = terminal_correction();
        engine.committed_tail.buffer = "MID должны быть ".into();
        engine.remember_pending_ime_boundary_undo(forward);
        terminal_turn(&mut engine, "должны быть ", "должн ыбыть ");
        terminal_turn(&mut engine, "должн ыбыть ", "должны быть ");
        terminal_turn(&mut engine, "должны быть ", "должн ыбыть ");
        engine.client_context.focus_receipt = Some("different-terminal-field".into());
        let mut out = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert_eq!(
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut out)))
                .unwrap(),
            None
        );
        assert!(out.committed_texts.is_empty());
        assert!(out.surrounding_deletes.is_empty());
    }

    #[test]
    fn terminal_repeat_is_bound_to_the_same_native_erase_field() {
        let mut engine = terminal_correction();
        terminal_turn(&mut engine, "которое ", "кторое ");
        terminal_turn(&mut engine, "кторое ", "которое ");
        terminal_turn(&mut engine, "которое ", "кторое ");

        for change in [
            "focus",
            "lease",
            "epoch",
            "field",
            "width",
            "opaque",
            "layout",
            "revision",
            "expiry",
            "typing",
            "desktop",
            "backspace",
        ] {
            let mut engine = terminal_correction();
            terminal_turn(&mut engine, "которое ", "кторое ");
            assert!(engine.shared.lock().unwrap().pending_auto_undo.is_some());
            match change {
                "focus" => engine.client_context.focus_serial += 1,
                "lease" => engine.client_context.runtime_owner_lease_identity += 1,
                "epoch" => engine.committed_tail.epoch += 1,
                "field" => engine.client_context.focus_receipt = Some("different".into()),
                "width" => engine.client_context.cursor_cell_width = 11,
                "opaque" => engine.client_context.content_purpose = 0,
                "layout" => engine.layout_gesture.layout_generation += 1,
                "revision" => engine.client_context.surrounding_observation_revision += 1,
                "expiry" => {
                    engine
                        .shared
                        .lock()
                        .unwrap()
                        .pending_auto_undo
                        .as_mut()
                        .unwrap()
                        .recorded_at -= std::time::Duration::from_secs(31)
                }
                "typing" => engine.push_tail_char('x'),
                "desktop" => engine.config.layout_backend = LayoutBackend::Gnome.label().into(),
                "backspace" => {
                    let mut out = TestEngineOutput {
                        legacy_transport: true,
                        ..Default::default()
                    };
                    assert!(zbus::block_on(
                        engine.undo_ime_autocorrect_on_backspace(&mut EngineOutput::test(&mut out))
                    )
                    .unwrap()
                    .is_none());
                    assert!(out.committed_texts.is_empty() && out.surrounding_deletes.is_empty());
                }
                _ => unreachable!(),
            }
            assert!(engine.take_pending_ime_auto_undo().is_none(), "{change}");
        }
    }

    fn toggle(engine: &mut LayIbusEngine, expected: &str) {
        let mut out = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert_eq!(
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut out)))
                .unwrap(),
            Some(true),
            "{expected}"
        );
        assert_eq!(out.committed_texts, [expected]);
        assert_eq!(engine.committed_tail.buffer, expected);
        assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    }

    #[test]
    fn repeat_requires_confirmed_spelling_in_the_same_field() {
        let mut engine = corrected(LayoutBackend::Kde);
        for word in ["кторое ", "которое ", "кторое ", "которое "] {
            toggle(&mut engine, word);
            let dispatch = engine
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .unwrap();
            assert!(
                dispatch.kde_correction_return.is_some(),
                "not staged {dispatch:?}"
            );
            observed(&mut engine, word);
            assert!(engine.shared.lock().unwrap().pending_auto_undo.is_some());
        }
        let mut other = corrected(LayoutBackend::Gnome);
        toggle(&mut other, "кторое ");
        observed(&mut other, "кторое ");
        assert!(other.take_pending_ime_auto_undo().is_none());
        for change in [
            "wrong_text",
            "focus",
            "caret",
            "expired",
            "epoch",
            "backspace",
        ] {
            let mut engine = corrected(LayoutBackend::Kde);
            toggle(&mut engine, "кторое ");
            if change == "focus" {
                engine.client_context.focus_serial += 1;
            }
            observed(
                &mut engine,
                if change == "wrong_text" {
                    "другое "
                } else {
                    "кторое "
                },
            );
            match change {
                "caret" => observed(&mut engine, "кторое"),
                "expired" => {
                    let mut state = engine.shared.lock().unwrap();
                    state.pending_auto_undo.as_mut().unwrap().recorded_at -=
                        std::time::Duration::from_secs(31);
                }
                "epoch" => engine.committed_tail.epoch += 1,
                "backspace" => {
                    let mut out = TestEngineOutput {
                        legacy_transport: true,
                        ..Default::default()
                    };
                    assert!(zbus::block_on(
                        engine.undo_ime_autocorrect_on_backspace(&mut EngineOutput::test(&mut out))
                    )
                    .unwrap()
                    .is_none());
                    assert!(out.committed_texts.is_empty() && out.surrounding_deletes.is_empty());
                }
                _ => {}
            }
            assert!(engine.take_pending_ime_auto_undo().is_none(), "{change}");
        }
    }
}

#[path = "firefox/boundary_return.rs"]
pub(crate) mod boundary_return;
