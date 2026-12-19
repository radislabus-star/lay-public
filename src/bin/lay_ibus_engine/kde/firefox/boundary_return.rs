//! A matched Firefox Reset can clear the start while a verified pair
//! correction is still waiting for its exact result. Keep its only inverse
//! in the existing undo slot. Never reconstruct a pair from observed text.
use crate::{
    context_admission::AdmissionToken,
    engine::{LayIbusEngine, PendingVisiblePostcondition, SystemOutcomeKind},
};
use lay::{desktop::LayoutBackend, text_edit::VisibleTailSource};

#[derive(Clone, Debug)]
pub(crate) struct PairReceipt {
    token: AdmissionToken,
    epoch: u64,
    focus: u64,
    lease: u64,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Dispatched,
    Reset,
    Cleared,
    Observed(u64),
}

impl PairReceipt {
    pub(crate) fn capture(
        engine: &LayIbusEngine,
        original: &str,
        replacement: &str,
    ) -> Option<Box<Self>> {
        let pending = engine
            .committed_tail
            .pending_visible_postcondition
            .as_ref()?;
        let feedback = pending.feedback.as_ref()?;
        let expected = pending.expected_external_snapshot.as_ref()?;
        if !engine.stock_pair_client()
            || pending.snapshot.focus_id.as_deref() != Some(&engine.path)
            || pending.snapshot.source != VisibleTailSource::ImeCommittedTail
            || pending.native_document.is_some()
            || pending.space_boundary_commit.is_some()
            || pending.dispatched_epoch != engine.committed_tail.epoch
            || feedback.source != pending.snapshot.source
            || !matches!(feedback.kind, SystemOutcomeKind::Correction)
            || original.strip_suffix(' ') != Some(&feedback.original)
            || feedback.replacement != replacement
            || expected.has_selection()
            || expected.text != pending.expected_suffix
            || expected.text != engine.committed_tail.buffer
            || !expected.text.ends_with(replacement)
            || expected.cursor_pos as usize != expected.text.chars().count()
        {
            return None;
        }
        let token = engine.live_context_token()?;
        crate::trace::record(r#"{"kind":"ibus_pair_undo","stage":"dispatch_bound"}"#);
        Some(Box::new(Self {
            token,
            epoch: pending.dispatched_epoch,
            focus: engine.client_context.focus_serial,
            lease: engine.client_context.runtime_owner_lease_identity,
            phase: Phase::Dispatched,
        }))
    }

    pub(crate) fn matched_reset(&mut self, current: &AdmissionToken, epoch: u64) -> bool {
        if self.phase != Phase::Dispatched
            || self.epoch != epoch
            || !current.shares_input_activation(&self.token)
            || current == &self.token
        {
            return false;
        }
        self.token = current.clone();
        crate::trace::record(r#"{"kind":"ibus_pair_undo","stage":"reset_bound"}"#);
        self.phase = Phase::Reset;
        true
    }

    fn same_field(&self, engine: &LayIbusEngine, token: &AdmissionToken) -> bool {
        self.token == *token
            && self.epoch == engine.committed_tail.epoch
            && self.focus == engine.client_context.focus_serial
            && self.lease == engine.client_context.runtime_owner_lease_identity
    }
}

impl LayIbusEngine {
    fn stock_pair_client(&self) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Kde
            && self.client_context.surrounding_text_supported
            && !self.client_context.exact_surrounding_refresh_available
            && self.client_context.native_document_binding.is_none()
            && !self.atomic.active
            && !self.atomic.speculation
            && !self.content_is_sensitive()
            && !self.context_handoff_sealed
            && !self.uses_native_terminal_input()
    }

    // Only the observed postcondition of the original dispatch may bind
    // this receipt. One empty sentinel can precede the actual Firefox text.
    pub(crate) fn observe_pair_result(&self, pending: &PendingVisiblePostcondition, exact: bool) {
        if !pending.feedback.as_ref().is_some_and(|f| {
            f.source == VisibleTailSource::ImeCommittedTail
                && matches!(f.kind, SystemOutcomeKind::Correction)
                && f.original.contains(char::is_whitespace)
        }) || !self.stock_pair_client()
        {
            return;
        }
        let Some(token) = self.live_context_token() else {
            return;
        };
        let Ok(mut shared) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&shared) {
            return;
        }
        let Some(undo) = shared.pending_auto_undo.as_mut() else {
            return;
        };
        let Some(mut proof) = undo.kde_pair.take() else {
            return;
        };
        let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return;
        };
        if !proof.same_field(self, &token)
            || proof.epoch != pending.dispatched_epoch
            || pending.expected_suffix != undo.visible_tail
            || snapshot.has_selection()
            || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return;
        }
        proof.phase = match proof.phase {
            Phase::Reset if snapshot.text.is_empty() => Phase::Cleared,
            Phase::Reset | Phase::Cleared
                if exact
                    && snapshot.text == undo.visible_tail
                    && pending.expected_external_snapshot.as_ref() == Some(snapshot) =>
            {
                Phase::Observed(self.client_context.surrounding_observation_revision)
            }
            _ => return,
        };
        if matches!(proof.phase, Phase::Observed(_)) {
            crate::trace::record(r#"{"kind":"ibus_pair_undo","stage":"observed"}"#);
        }
        undo.kde_pair = Some(proof);
    }

    pub(crate) fn stock_boundary_inverse_is_current(&self) -> bool {
        if !self.stock_pair_client()
            || self.committed_tail.pending_visible_postcondition.is_some()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || !self.composition.buffer.is_empty()
            || !self.current_external_snapshot_agrees_with_owned_tail()
        {
            return false;
        }
        let Some(token) = self.live_context_token() else {
            return false;
        };
        let Ok(shared) = self.shared.lock() else {
            return false;
        };
        let Some(undo) = shared.pending_auto_undo.as_ref() else {
            return false;
        };
        undo.kde_pair.as_deref().is_some_and(|p| {
            p.same_field(self, &token)
                && p.phase == Phase::Observed(self.client_context.surrounding_observation_revision)
        }) && self.owns_shared_context_state(&shared)
            && shared.handoff_tail_epoch == self.committed_tail.epoch
            && shared.handoff_tail_buffer == self.committed_tail.buffer
            && shared.pending_auto_undo_retry.is_none()
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|s| {
                    !s.has_selection()
                        && s.text == undo.visible_tail
                        && s.cursor_pos as usize == s.text.chars().count()
                })
            && !undo.atomic_submission_proven
            && undo.recorded_boundary_precondition.is_none()
            && undo.boundary_forward_action.is_some()
            && crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, undo).is_none()
    }
}
