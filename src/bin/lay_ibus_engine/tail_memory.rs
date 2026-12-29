use super::engine::{LayIbusEngine, PendingImeCompletionLearning};
use super::protocol::{
    AutocorrectSuppression, CurrentWordSuppression, ExactManualToggleSuppression,
    PendingImeAutoUndo, PendingImeAutoUndoRetry, SharedState, ShiftGestureHandoff,
};
use lay::manual_toggle::{plan_manual_toggle, ManualToggleRequest, VisibleTail};
use std::time::{Duration, Instant};

/// A verified split is reversible only at the insertion site of this edit.
/// Keep scalar coordinates and a bounded neighbourhood on each side.
#[derive(Clone)]
pub(crate) struct RecordedSplit {
    pub(super) action: lay::text_edit::EditAction,
    site: SplitSite,
}

impl std::fmt::Debug for RecordedSplit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordedSplit").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
enum SplitSite {
    Observed {
        start: usize,
        left: String,
        right: String,
        remaining: usize,
    },
    WithoutSnapshot,
    Unproven,
}

impl SplitSite {
    // Remove the affected range on each side of the edit, then compare the
    // unchanged neighbours. The old token and new pair have different lengths.
    fn around(snapshot: Option<&super::engine::SurroundingTextSnapshot>, range: &str) -> Self {
        use super::preedit::PREEDIT_TAIL_LIMIT;
        let Some(snapshot) = snapshot else {
            return Self::WithoutSnapshot;
        };
        let cursor = snapshot.cursor_pos as usize;
        let mut rest = snapshot.text.chars();
        if snapshot.has_selection() || (cursor > 0 && rest.nth(cursor - 1).is_none()) {
            return Self::Unproven;
        }
        let left = &snapshot.text[..snapshot.text.len() - rest.as_str().len()];
        let Some(prefix) = left.strip_suffix(range) else {
            return Self::Unproven;
        };
        let start = cursor - range.chars().count();
        let remaining = rest.clone().count();
        Self::Observed {
            start,
            left: prefix
                .chars()
                .skip(start.saturating_sub(PREEDIT_TAIL_LIMIT))
                .collect(),
            right: rest.take(PREEDIT_TAIL_LIMIT).collect(),
            remaining,
        }
    }

    fn admits(&self, actual: &super::engine::SurroundingTextSnapshot, replacement: &str) -> bool {
        match self {
            Self::Observed { .. } => Self::around(Some(actual), replacement) == *self,
            // With no starting snapshot, no suffix can prove an arbitrary offset.
            Self::WithoutSnapshot => actual.unselected_end() && actual.text == replacement,
            Self::Unproven => false,
        }
    }
}

impl RecordedSplit {
    pub(super) fn capture(
        action: &lay::text_edit::EditAction,
        before: Option<&super::engine::SurroundingTextSnapshot>,
        removed: &str,
    ) -> Option<Box<Self>> {
        action.is_single_token_space_split().then(|| {
            Box::new(Self {
                action: action.clone(),
                site: SplitSite::around(before, removed),
            })
        })
    }
}

#[path = "tail_memory/held_replay_boundary.rs"]
mod held_replay_boundary;

#[cfg(test)]
std::thread_local! {
    static ACCEPTED_COMPLETION_FEEDBACK: std::cell::RefCell<Vec<(String, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static OBSERVED_RESTORATION_FEEDBACK: std::cell::RefCell<Option<Vec<(String, String)>>> =
        const { std::cell::RefCell::new(None) };
    static NATIVE_RESTORATION_FEEDBACK: std::cell::RefCell<Vec<(String, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn publish_accepted_completion_feedback(context_tail: &str, accepted_word: &str) {
    lay::typing_cpu::TypingCpu::record_accepted_completion(context_tail, accepted_word);
    #[cfg(test)]
    ACCEPTED_COMPLETION_FEEDBACK.with(|feedback| {
        feedback
            .borrow_mut()
            .push((context_tail.to_string(), accepted_word.to_string()));
    });
}

#[cfg(test)]
pub(crate) fn take_accepted_completion_feedback() -> Vec<(String, String)> {
    ACCEPTED_COMPLETION_FEEDBACK.with(|feedback| std::mem::take(&mut *feedback.borrow_mut()))
}

#[cfg(test)]
pub(crate) fn take_native_restoration_feedback() -> Vec<(String, String)> {
    NATIVE_RESTORATION_FEEDBACK.with(|feedback| std::mem::take(&mut *feedback.borrow_mut()))
}

pub(super) const IME_AUTO_UNDO_MAX_AGE: Duration = Duration::from_secs(30);
const IME_AUTO_UNDO_RETRY_MAX_AGE: Duration = Duration::from_secs(5);
const IME_LAYOUT_HANDOFF_MAX_AGE: Duration = Duration::from_millis(700);

fn advance_suppression_revision(state: &mut SharedState) {
    state.suppression_revision = state.suppression_revision.wrapping_add(1);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurroundingSnapshotMatch {
    Exact,
    AtomicSubmission,
    TrailingBoundaryElided,
    CausalPrecondition,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExactReplayPress {
    Inactive,
    Native,
    HeldBoundary,
    Rejected,
}

impl LayIbusEngine {
    pub(super) fn owns_shared_context_state(&self, state: &SharedState) -> bool {
        !self.context_admission_required
            || state.active_path.as_deref() == Some(self.path.as_str())
                && match self.context_owner.as_ref() {
                    Some(owner) => state.context_owner_generation == Some(owner.generation.0),
                    None => state.context_owner_generation.is_none(),
                }
    }

    #[cfg(test)]
    pub(super) fn remember_pending_ime_auto_undo(
        &self,
        original: String,
        replacement: String,
        transition: lay::typing_cpu::ObservedSystemTransition,
    ) {
        self.remember_space_correction(original, replacement, transition, None);
    }

    pub(super) fn remember_space_correction(
        &self,
        original: String,
        replacement: String,
        transition: lay::typing_cpu::ObservedSystemTransition,
        mut split: Option<Box<RecordedSplit>>,
    ) {
        if let Some(record) = split.as_mut() {
            // Exact dispatch already projected the result using its verified range.
            if let Some(expected) = self
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .and_then(|pending| pending.expected_external_snapshot.as_ref())
            {
                record.site = SplitSite::around(Some(expected), &replacement);
            }
        }
        self.remember_pending_ime_auto_undo_with_action(
            original,
            replacement,
            transition,
            None,
            None,
            split,
        );
    }

    pub(super) fn remember_pending_ime_boundary_undo(&self, forward: lay::text_edit::EditAction) {
        let Some(inverse) = lay::text_edit::plan_recorded_boundary_inverse(&forward) else {
            return;
        };
        self.remember_pending_ime_auto_undo_with_action(
            inverse.to_text().to_string(),
            forward.to_text().to_string(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
            Some(forward),
            None,
            None,
        );
    }

    pub(super) fn remember_xim_boundary(
        &mut self,
        forward: lay::text_edit::EditAction,
        original: &str,
        replacement: &str,
    ) {
        let Some(pin) = self.xim_spelling_return(original, replacement) else {
            return;
        };
        let Some(inverse) = lay::text_edit::plan_recorded_boundary_inverse(&forward) else {
            return;
        };
        if inverse.to_text() != original || forward.to_text() != replacement {
            return;
        }
        self.remember_pending_ime_auto_undo_with_action(
            original.into(),
            replacement.into(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
            Some(forward),
            Some(crate::kde::correction_return::FieldReceipt::for_xim(
                self, pin,
            )),
            None,
        );
    }

    fn remember_pending_ime_auto_undo_with_action(
        &self,
        original: String,
        replacement: String,
        transition: lay::typing_cpu::ObservedSystemTransition,
        boundary_forward_action: Option<lay::text_edit::EditAction>,
        kde_repeat: Option<crate::kde::correction_return::FieldReceipt>,
        split_forward_action: Option<Box<RecordedSplit>>,
    ) {
        let kde_pair = boundary_forward_action.as_ref().and_then(|_| {
            crate::kde::correction_return::boundary_return::PairReceipt::capture(
                self,
                &original,
                &replacement,
            )
        });
        let kde_projection = if transition
            == lay::typing_cpu::ObservedSystemTransition::LayoutProjection
        {
            crate::kde::correction_return::ProjectionReceipt::capture(self, &original, &replacement)
        } else {
            None
        };
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        state.shift_gesture_handoff = None;
        state.pending_auto_undo_retry = None;
        state.pending_auto_undo = (original != replacement
            && !original.trim().is_empty()
            && !replacement.trim().is_empty())
        .then_some(PendingImeAutoUndo {
            kde_pair,
            kde_projection,
            kde_repeat,
            gnome_repeat: None,
            original,
            replacement,
            visible_tail: self.committed_tail.buffer.clone(),
            transition,
            recorded_at: Instant::now(),
            atomic_submission_proven: false,
            boundary_forward_action,
            split_forward_action,
            recorded_boundary_precondition: None,
        });
        if super::trace::enabled()
            && transition == lay::typing_cpu::ObservedSystemTransition::LayoutProjection
        {
            record_pending_ime_auto_undo_lifecycle(
                self,
                &state,
                "projection_source",
                if state
                    .pending_auto_undo
                    .as_ref()
                    .is_some_and(|p| p.kde_projection.is_some())
                {
                    "whole_field"
                } else {
                    "no_transfer_receipt"
                },
            );
        }
        record_pending_ime_auto_undo_lifecycle(
            self,
            &state,
            "remember",
            if state.pending_auto_undo.is_some() {
                "stored"
            } else {
                "rejected"
            },
        );
    }

    pub(crate) fn record_kde_autocorrection_reset(
        &self,
        current: &crate::context_admission::AdmissionToken,
    ) {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde {
            return;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&shared) {
            return;
        }
        if let Some(undo) = shared.pending_auto_undo.as_mut() {
            undo.kde_pair = undo.kde_pair.take().and_then(|mut proof| {
                proof
                    .matched_reset(current, self.committed_tail.epoch)
                    .then_some(proof)
            });
            undo.kde_projection = undo.kde_projection.take().and_then(|mut proof| {
                (proof.revoke_if_transferred()
                    || proof.matched_reset(current, self.committed_tail.epoch))
                .then_some(proof)
            });
        }
    }

    pub(crate) fn transferred_kde_inverse(
        &self,
        require_reset: bool,
    ) -> Option<PendingImeAutoUndo> {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.atomic.active
            || self.context_handoff_sealed
            || self.content_is_sensitive()
            || self.client_context.exact_surrounding_refresh_available
            || self.client_context.native_document_binding.is_some()
            || !self.client_context.surrounding_text_supported
            || self.committed_tail.pending_visible_postcondition.is_some()
            || !self.composition.buffer.is_empty()
            || self.uses_native_terminal_input()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
        {
            return None;
        }
        let undo = {
            let shared = self.shared.lock().ok()?;
            let undo = shared.pending_auto_undo.as_ref()?;
            undo.kde_projection.as_ref()?;
            if !self.owns_shared_context_state(&shared)
                || shared.handoff_tail_epoch != self.committed_tail.epoch
                || shared.handoff_tail_buffer != self.committed_tail.buffer
                || shared.pending_auto_undo_retry.is_some()
                || shared.autocorrect_suppression.is_some()
                || pending_ime_auto_undo_invalid_reason(self, undo).is_some()
                || undo.replacement != undo.visible_tail
            {
                return None;
            }
            undo.clone()
        };
        undo.kde_projection
            .as_ref()?
            .current(self, require_reset)
            .then_some(undo)
    }

    pub(crate) fn has_transferred_kde_inverse(&self) -> bool {
        self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.shared.lock().is_ok_and(|state| {
                self.owns_shared_context_state(&state)
                    && state
                        .pending_auto_undo
                        .as_ref()
                        .and_then(|u| u.kde_projection.as_ref())
                        .is_some_and(|p| p.transferred())
            })
    }

    pub(super) fn take_pending_ime_auto_undo(&self) -> Option<PendingImeAutoUndo> {
        let Ok(mut state) = self.shared.lock() else {
            return None;
        };
        let Some(pending) = state.pending_auto_undo.take() else {
            state.shift_gesture_handoff = None;
            record_pending_ime_auto_undo_lifecycle(self, &state, "take", "missing");
            return None;
        };
        state.shift_gesture_handoff = None;
        state.pending_auto_undo_retry = None;
        if let Some(reason) = pending_ime_auto_undo_invalid_reason(self, &pending) {
            record_detached_ime_auto_undo_lifecycle(self, &state, &pending, "take", reason);
            return None;
        }
        // A transfer can present NBSP first. Validate the final aligned
        // surface at consumption, including Backspace and a KnownStart owner.
        if pending
            .kde_projection
            .as_ref()
            .is_some_and(|proof| !proof.can_consume(self, &pending))
        {
            record_detached_ime_auto_undo_lifecycle(
                self,
                &state,
                &pending,
                "take",
                "changed_projection_field",
            );
            return None;
        }
        record_detached_ime_auto_undo_lifecycle(self, &state, &pending, "take", "released");
        Some(pending)
    }

    pub(super) fn restore_pending_ime_auto_undo(&self, pending: PendingImeAutoUndo) {
        if let Some(reason) = pending_ime_auto_undo_invalid_reason(self, &pending) {
            if let Ok(state) = self.shared.lock() {
                record_detached_ime_auto_undo_lifecycle(self, &state, &pending, "restore", reason);
            }
            return;
        }
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        state.shift_gesture_handoff = None;
        state.pending_auto_undo_retry = None;
        state.pending_auto_undo = Some(pending);
        record_pending_ime_auto_undo_lifecycle(self, &state, "restore", "stored");
    }

    pub(super) fn clear_pending_ime_auto_undo(&self, reason: &'static str) {
        if let Ok(mut state) = self.shared.lock() {
            self.clear_pending_ime_auto_undo_locked(&mut state, reason);
        }
    }

    fn clear_pending_ime_auto_undo_locked(
        &self,
        state: &mut SharedState,
        reason: &'static str,
    ) -> Option<PendingImeAutoUndo> {
        record_pending_ime_auto_undo_lifecycle(self, state, "clear", reason);
        state.shift_gesture_handoff = None;
        state.pending_auto_undo_retry = None;
        state.pending_auto_undo.take()
    }

    pub(super) fn retire_pending_ime_auto_undo_on_input(&self) -> Option<PendingImeAutoUndo> {
        let mut state = self.shared.lock().ok()?;
        let chrome = state
            .pending_auto_undo
            .as_ref()
            .and_then(|u| u.kde_repeat.as_ref())
            .is_some_and(|r| r.is_chrome_spelling());
        let current = chrome
            && state.active_path.as_deref() == Some(self.path.as_str())
            && self.owns_shared_context_state(&state);
        // A delayed key from a previous engine must leave the new owner's
        // confirmed return and its handoff together.
        if chrome && !current && state.active_path.is_some() {
            return None;
        }
        let pending = self.clear_pending_ime_auto_undo_locked(&mut state, "next_pressed_key")?;
        (current
            && state.handoff_tail_epoch == self.committed_tail.epoch
            && state.handoff_tail_buffer == self.committed_tail.buffer)
            .then_some(pending)
    }

    /// Records exact user intent while the client publishes the post-edit
    /// surrounding text. A client that keeps returning the exact precondition
    /// may use the recorded transition as authority; unrelated snapshots never
    /// release the undo.
    pub(super) fn defer_pending_ime_auto_undo_until_visible(&self) -> bool {
        if !self.client_context.surrounding_text_supported
            || self.kde_terminal_can_use_observed_keys()
        {
            if let Ok(state) = self.shared.lock() {
                record_pending_ime_auto_undo_lifecycle(
                    self,
                    &state,
                    "defer",
                    "surrounding_text_unsupported",
                );
            }
            return false;
        }
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        let Some(pending) = state.pending_auto_undo.as_ref() else {
            state.pending_auto_undo_retry = None;
            record_pending_ime_auto_undo_lifecycle(self, &state, "defer", "missing");
            return false;
        };
        if let Some(reason) = pending_ime_auto_undo_invalid_reason(self, pending) {
            record_pending_ime_auto_undo_lifecycle(self, &state, "defer", reason);
            state.shift_gesture_handoff = None;
            state.pending_auto_undo = None;
            state.pending_auto_undo_retry = None;
            return false;
        }
        let snapshot_match = self.pending_ime_auto_undo_snapshot_match_for(pending, &state);
        if matches!(
            snapshot_match,
            SurroundingSnapshotMatch::Exact | SurroundingSnapshotMatch::AtomicSubmission
        ) {
            state.pending_auto_undo_retry = None;
            record_pending_ime_auto_undo_lifecycle(self, &state, "defer", "exact_snapshot_ready");
            return false;
        }
        let undo_recorded_at = pending.recorded_at;
        let requested_at = Instant::now();
        state.pending_auto_undo_retry = Some(PendingImeAutoUndoRetry {
            undo_recorded_at,
            requested_at,
        });
        state.preserve_active_path_until = Some(requested_at + IME_AUTO_UNDO_RETRY_MAX_AGE);
        match snapshot_match {
            SurroundingSnapshotMatch::TrailingBoundaryElided => {
                record_pending_ime_auto_undo_lifecycle(
                    self,
                    &state,
                    "defer",
                    "boundary_elided_snapshot_ready",
                );
                false
            }
            SurroundingSnapshotMatch::CausalPrecondition => {
                record_pending_ime_auto_undo_lifecycle(
                    self,
                    &state,
                    "defer",
                    "causal_precondition_snapshot_ready",
                );
                false
            }
            SurroundingSnapshotMatch::Missing => {
                record_pending_ime_auto_undo_lifecycle(
                    self,
                    &state,
                    "defer",
                    "waiting_exact_snapshot",
                );
                true
            }
            SurroundingSnapshotMatch::Exact | SurroundingSnapshotMatch::AtomicSubmission => false,
        }
    }

    pub(super) fn pending_ime_auto_undo_retry_status(&self) -> &'static str {
        let Ok(mut state) = self.shared.lock() else {
            return "state_unavailable";
        };
        let Some(retry) = state.pending_auto_undo_retry else {
            return "none";
        };
        if retry.requested_at.elapsed() > IME_AUTO_UNDO_RETRY_MAX_AGE {
            record_pending_ime_auto_undo_lifecycle(self, &state, "retry", "expired");
            state.pending_auto_undo_retry = None;
            return "expired";
        }
        let Some(pending) = state.pending_auto_undo.as_ref() else {
            record_pending_ime_auto_undo_lifecycle(self, &state, "retry", "missing_undo");
            state.shift_gesture_handoff = None;
            state.pending_auto_undo_retry = None;
            return "missing_undo";
        };
        if retry.undo_recorded_at != pending.recorded_at {
            record_pending_ime_auto_undo_lifecycle(self, &state, "retry", "superseded");
            state.pending_auto_undo_retry = None;
            return "superseded";
        }
        if state.active_path.as_deref() != Some(self.path.as_str()) {
            return "inactive_engine";
        }
        if let Some(reason) = pending_ime_auto_undo_invalid_reason(self, pending) {
            record_pending_ime_auto_undo_lifecycle(self, &state, "retry", reason);
            state.shift_gesture_handoff = None;
            state.pending_auto_undo = None;
            state.pending_auto_undo_retry = None;
            return "invalidated";
        }
        match self.pending_ime_auto_undo_snapshot_match_for(pending, &state) {
            SurroundingSnapshotMatch::Exact | SurroundingSnapshotMatch::AtomicSubmission => "ready",
            SurroundingSnapshotMatch::TrailingBoundaryElided => "ready_boundary_elided",
            SurroundingSnapshotMatch::CausalPrecondition => "ready_causal_precondition",
            SurroundingSnapshotMatch::Missing => "waiting_exact_snapshot",
        }
    }

    pub(super) fn pending_ime_auto_undo_uses_boundary_elided_snapshot(&self) -> bool {
        self.pending_ime_auto_undo_snapshot_match()
            == SurroundingSnapshotMatch::TrailingBoundaryElided
    }

    pub(super) fn pending_ime_auto_undo_uses_causal_precondition_snapshot(&self) -> bool {
        self.pending_ime_auto_undo_snapshot_match() == SurroundingSnapshotMatch::CausalPrecondition
    }

    fn pending_ime_auto_undo_snapshot_match(&self) -> SurroundingSnapshotMatch {
        let Ok(state) = self.shared.lock() else {
            return SurroundingSnapshotMatch::Missing;
        };
        let Some(pending) = state.pending_auto_undo.as_ref() else {
            return SurroundingSnapshotMatch::Missing;
        };
        self.pending_ime_auto_undo_snapshot_match_for(pending, &state)
    }

    fn pending_ime_auto_undo_snapshot_match_for(
        &self,
        pending: &PendingImeAutoUndo,
        state: &SharedState,
    ) -> SurroundingSnapshotMatch {
        let observed = pending_ime_auto_undo_snapshot_match(
            self.client_context.surrounding_text_snapshot.as_ref(),
            pending,
        );
        if observed == SurroundingSnapshotMatch::Missing
            && self.client_context.surrounding_text_snapshot.is_none()
            && pending
                .recorded_boundary_precondition
                .as_ref()
                .is_some_and(|receipt| {
                    self.owns_shared_context_state(state)
                        && state.active_path.as_deref() == Some(self.path.as_str())
                        && self.input_frame_local_authority_matches(&receipt.frame)
                        && receipt
                            .snapshot
                            .suffix_before_cursor(pending.original.chars().count())
                            .as_deref()
                            == Some(pending.original.as_str())
                        && pending.original.chars().count() == pending.replacement.chars().count()
                        && pending.original.len() == pending.replacement.len()
                })
        {
            SurroundingSnapshotMatch::CausalPrecondition
        } else {
            observed
        }
    }

    pub(super) fn current_recorded_boundary_precondition(
        &self,
    ) -> Option<super::protocol::RecordedBoundaryPrecondition> {
        if self.client_context.surrounding_text_snapshot.is_some() {
            return None;
        }
        let state = self.shared.lock().ok()?;
        let pending = state.pending_auto_undo.as_ref()?;
        if pending_ime_auto_undo_invalid_reason(self, pending).is_some()
            || self.pending_ime_auto_undo_snapshot_match_for(pending, &state)
                != SurroundingSnapshotMatch::CausalPrecondition
        {
            return None;
        }
        pending.recorded_boundary_precondition.clone()
    }

    pub(super) fn arm_pending_ime_completion_learning(
        &mut self,
        context_tail: String,
        typed_prefix: String,
        accepted_word: String,
        with_space: bool,
    ) {
        if !self.context_word_is_known() || !self.content_allows_personalization() {
            self.committed_tail.pending_completion_learning = None;
            return;
        }
        self.committed_tail.pending_completion_learning =
            with_space.then_some(PendingImeCompletionLearning {
                context_tail,
                typed_prefix,
                accepted_word,
                editing: false,
                autocorrection: None,
            });
    }

    /// Client-observed and native-intent origins share the existing trajectory.
    pub(super) fn arm_observed_autocorrection_learning(&mut self, original: &str, proposal: &str) {
        self.arm_autocorrection_learning(original, proposal, false);
    }

    pub(super) fn arm_native_autocorrection_learning(
        &mut self,
        feedback: Option<&super::engine::PendingSystemOutcomeFeedback>,
    ) {
        let Some(feedback) = feedback
            .filter(|feedback| feedback.kind == super::engine::SystemOutcomeKind::Correction)
        else {
            return;
        };
        if self.native_restoration_context_is_current() {
            self.arm_autocorrection_learning(&feedback.original, &feedback.replacement, true);
        }
    }

    fn arm_autocorrection_learning(&mut self, original: &str, proposal: &str, native: bool) {
        if !self.content_allows_personalization() {
            return;
        }
        let original = original.trim_end_matches(char::is_whitespace);
        let proposal = proposal.trim_end_matches(char::is_whitespace);
        let (Some((from_start, _)), Some((to_start, _))) = (
            last_tail_token_range(original),
            last_tail_token_range(proposal),
        ) else {
            return;
        };
        let from = &original[from_start..];
        let to = &proposal[to_start..];
        if from == to
            || original[..from_start] != proposal[..to_start]
            || !from.chars().all(char::is_alphabetic)
            || !to.chars().all(char::is_alphabetic)
        {
            return;
        }
        let Some(prefix) = self
            .committed_tail
            .buffer
            .trim_end_matches(char::is_whitespace)
            .strip_suffix(proposal)
        else {
            return;
        };
        let observed_edit = if native {
            None
        } else {
            crate::kde::observed_restoration::ObservedRestoration::at_observed_correction(
                self,
                prefix.len() + to_start,
            )
        };
        if observed_edit.is_none() && !self.context_word_is_known() {
            return;
        }
        let restored_tail = format!("{prefix}{original}");
        let native_edit = native.then(|| super::engine::NativeRestorationKeys {
            expected_tail: self.committed_tail.buffer.clone(),
            word_start: prefix.len() + from_start,
            layout_is_ru: self.layout_gesture.layout_is_ru,
            backspace_observed: false,
            letter_observed: false,
        });
        self.committed_tail.pending_completion_learning = Some(PendingImeCompletionLearning {
            context_tail: original[..from_start].trim_end().to_string(),
            typed_prefix: from.to_string(),
            accepted_word: to.to_string(),
            editing: false,
            autocorrection: Some(super::engine::PendingAutocorrectionRestoration {
                original: original.to_string(),
                proposal: proposal.to_string(),
                restored_tail,
                owner_lease_identity: self.client_context.runtime_owner_lease_identity,
                started_at: Instant::now(),
                requested: false,
                native_edit,
                observed_edit,
            }),
        });
    }

    fn native_restoration_context_is_current(&self) -> bool {
        self.uses_native_terminal_input()
            && !self.atomic.speculation
            && self.client_context.content_purpose == super::engine::IBUS_INPUT_PURPOSE_TERMINAL
            && self.composition.buffer.is_empty()
            && (!self.context_admission_required || self.live_context_token().is_some())
            && self.content_allows_personalization()
    }

    /// A temporary key trajectory grants no word-edit authority. Deleting the
    /// first separator may legitimately leave the reducer at UnknownStart.
    fn native_restoration_intent_matches(
        &self,
        pending: &super::engine::PendingAutocorrectionRestoration,
        tail: &str,
    ) -> bool {
        self.native_restoration_context_is_current()
            && pending.owner_lease_identity == self.client_context.runtime_owner_lease_identity
            && pending.started_at.elapsed() <= IME_AUTO_UNDO_MAX_AGE
            && tail == pending.restored_tail
            && pending.native_edit.as_ref().is_some_and(|native| {
                native.backspace_observed
                    && native.letter_observed
                    && native.layout_is_ru == self.layout_gesture.layout_is_ru
                    && native.expected_tail.trim_end_matches(char::is_whitespace) == tail
            })
    }

    pub(super) fn has_native_autocorrection_restoration(&self) -> bool {
        self.committed_tail
            .pending_completion_learning
            .as_ref()
            .and_then(|pending| pending.autocorrection.as_ref())
            .is_some_and(|pending| pending.native_edit.is_some())
    }

    pub(super) fn cancel_native_autocorrection_restoration(&mut self) {
        if self.has_native_autocorrection_restoration() {
            self.committed_tail.pending_completion_learning = None;
        }
    }

    /// Admit only contiguous native text keys. This is no caret/client receipt.
    pub(super) fn prepare_native_restoration_key(
        &mut self,
        keyval: u32,
        keycode: u32,
        state: u32,
        legacy: bool,
    ) {
        if !super::protocol::is_key_press(state) {
            return;
        }
        let valid = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .and_then(|pending| pending.autocorrection.as_ref())
            .and_then(|pending| pending.native_edit.as_ref().map(|native| (pending, native)))
            .is_none_or(|(pending, native)| {
                legacy
                    && self.native_restoration_context_is_current()
                    && pending.owner_lease_identity
                        == self.client_context.runtime_owner_lease_identity
                    && pending.started_at.elapsed() <= IME_AUTO_UNDO_MAX_AGE
                    && native.layout_is_ru == self.layout_gesture.layout_is_ru
                    && native.expected_tail == self.committed_tail.buffer
                    && !super::protocol::has_command_modifier(state)
                    && (matches!(
                        keyval,
                        super::protocol::KEY_BACKSPACE
                            | super::protocol::KEY_SPACE
                            | super::protocol::KEY_ENTER
                            | super::protocol::KEY_KP_ENTER
                    ) || super::protocol::is_shift_key(keyval)
                        || self
                            .passthrough_visible_char(keyval, keycode)
                            .is_some_and(char::is_alphabetic))
            });
        if !valid {
            self.cancel_native_autocorrection_restoration();
        }
    }

    pub(super) fn observe_native_restoration_backspace(&mut self, handled: bool) {
        if !self.has_native_autocorrection_restoration() {
            return;
        }
        let native_route = !handled && self.native_restoration_context_is_current();
        let Some(native) = self
            .committed_tail
            .pending_completion_learning
            .as_mut()
            .and_then(|pending| pending.autocorrection.as_mut())
            .and_then(|pending| pending.native_edit.as_mut())
        else {
            return;
        };
        if !native_route || native.expected_tail.len() <= native.word_start {
            self.cancel_native_autocorrection_restoration();
            return;
        }
        native.expected_tail.pop();
        native.backspace_observed = true;
        native.letter_observed = false;
        if native.expected_tail != self.committed_tail.buffer {
            self.cancel_native_autocorrection_restoration();
        }
    }

    pub(super) fn observe_native_restoration_letter(&mut self, ch: char) {
        if !self.has_native_autocorrection_restoration() {
            return;
        }
        let native_route = self.native_restoration_context_is_current();
        let Some(pending) = self
            .committed_tail
            .pending_completion_learning
            .as_mut()
            .and_then(|pending| pending.autocorrection.as_mut())
        else {
            return;
        };
        let Some(native) = pending.native_edit.as_mut() else {
            return;
        };
        let restored_boundary = ch == ' '
            && pending.requested
            && native.letter_observed
            && native.expected_tail == pending.restored_tail;
        if !native_route
            || !native.backspace_observed
            || !(ch.is_alphabetic() || restored_boundary)
            || native.expected_tail != self.committed_tail.buffer
        {
            self.cancel_native_autocorrection_restoration();
            return;
        }
        native.expected_tail.push(ch);
        native.letter_observed = true;
    }

    /// Observe user intent before Space can select another automatic edit.
    /// The existing suppression owns the ordinary Space delivery unchanged.
    pub(super) fn preserve_manual_autocorrection_restoration(&mut self) -> bool {
        let Some(restoration) = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .filter(|pending| pending.editing)
            .and_then(|pending| pending.autocorrection.as_ref())
            .filter(|pending| {
                !pending.requested
                    && if pending.native_edit.is_some() {
                        self.native_restoration_intent_matches(pending, &self.committed_tail.buffer)
                    } else {
                        self.autocorrection_restoration_matches(
                            pending,
                            &self.committed_tail.buffer,
                        )
                    }
            })
        else {
            return false;
        };
        // Deleting a final separator and a letter need not cause Reset. In
        // that case the fast token stays empty. Only an observed restoration
        // above proves the exact word independently of the preedit cache.
        let open_chars = if restoration.observed_edit.is_some() {
            super::preedit::uncapped_open_token_chars(&self.committed_tail.buffer)
        } else {
            self.current_open_token_chars()
        };
        if !self.arm_current_word_suppression_for(open_chars) {
            return false;
        }
        if let Some(pending) = self
            .committed_tail
            .pending_completion_learning
            .as_mut()
            .and_then(|pending| pending.autocorrection.as_mut())
        {
            pending.requested = true;
        }
        // A local preedit/mirror is intent, not a visible client result.
        self.confirm_manual_autocorrection_restoration();
        true
    }

    pub(super) fn confirm_manual_autocorrection_restoration(&mut self) {
        let native_confirmed = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .and_then(|pending| pending.autocorrection.as_ref())
            .is_some_and(|pending| {
                pending.requested
                    && self.native_restoration_context_is_current()
                    && self.autocorrection_restoration_matches(
                        pending,
                        self.committed_tail
                            .buffer
                            .trim_end_matches(char::is_whitespace),
                    )
                    && pending.native_edit.as_ref().is_some_and(|native| {
                        native.backspace_observed
                            && native.letter_observed
                            && native.expected_tail == self.committed_tail.buffer
                            && native.layout_is_ru == self.layout_gesture.layout_is_ru
                    })
            });
        if native_confirmed {
            let pending = self
                .committed_tail
                .pending_completion_learning
                .take()
                .and_then(|pending| pending.autocorrection)
                .expect("native restoration intent");
            lay::typing_cpu::TypingCpu::record_user_correction(
                &pending.original,
                &pending.proposal,
                &pending.original,
                "replacement",
            );
            #[cfg(test)]
            NATIVE_RESTORATION_FEEDBACK.with(|feedback| {
                feedback
                    .borrow_mut()
                    .push((pending.original, pending.proposal))
            });
            return;
        }
        let confirmed = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .and_then(|pending| pending.autocorrection.as_ref())
            .filter(|pending| pending.requested && pending.native_edit.is_none())
            .is_some_and(|pending| {
                if !self.composition.buffer.is_empty()
                    || !self.autocorrection_restoration_matches(
                        pending,
                        self.committed_tail
                            .buffer
                            .trim_end_matches(char::is_whitespace),
                    )
                {
                    return false;
                }
                let Some(snapshot) = self
                    .client_context
                    .surrounding_text_snapshot
                    .as_ref()
                    .filter(|snapshot| !snapshot.has_selection())
                else {
                    return false;
                };
                let chars = pending.restored_tail.chars().count();
                let exact = snapshot.suffix_before_cursor(chars).as_deref()
                    == Some(pending.restored_tail.as_str());
                let after_boundary = snapshot
                    .suffix_before_cursor(chars + 1)
                    .is_some_and(|tail| {
                        tail.chars().last().is_some_and(char::is_whitespace)
                            && tail.trim_end_matches(char::is_whitespace) == pending.restored_tail
                    });
                after_boundary
                    || exact
                        && snapshot
                            .text
                            .chars()
                            .nth(snapshot.cursor_pos as usize)
                            .is_none_or(super::preedit::is_observed_word_boundary)
            });
        if !confirmed {
            return;
        }
        let pending = self
            .committed_tail
            .pending_completion_learning
            .take()
            .and_then(|pending| pending.autocorrection)
            .expect("confirmed restoration");
        #[cfg(test)]
        if OBSERVED_RESTORATION_FEEDBACK.with(|sink| {
            let mut slot = sink.borrow_mut();
            if let Some(events) = slot.as_mut() {
                events.push((pending.original.clone(), pending.proposal.clone()));
                return true;
            }
            false
        }) {
            return;
        }
        self.record_observed_manual_restoration(&pending.original, &pending.proposal);
    }

    fn autocorrection_restoration_matches(
        &self,
        pending: &super::engine::PendingAutocorrectionRestoration,
        tail: &str,
    ) -> bool {
        pending.observed_edit.as_ref().map_or_else(
            || self.context_word_is_known(),
            |edit| edit.confirmed(self, pending),
        ) && self.content_allows_personalization()
            && pending.owner_lease_identity == self.client_context.runtime_owner_lease_identity
            && pending.started_at.elapsed() <= IME_AUTO_UNDO_MAX_AGE
            && tail == pending.restored_tail
    }

    pub(super) fn begin_pending_ime_completion_edit_before_backspace(&mut self) {
        let Some(pending) = self.committed_tail.pending_completion_learning.as_mut() else {
            return;
        };
        if pending.editing {
            // The first Backspace removes the space inserted by Tab. A later
            // one on a separator moves past the start of this word. Automatic
            // restoration has its own validated trajectory.
            if pending.autocorrection.is_none()
                && self.committed_tail.buffer.ends_with(char::is_whitespace)
            {
                self.committed_tail.pending_completion_learning = None;
            }
            return;
        }
        let accepted_tail = format!("{} ", pending.accepted_word);
        if self.committed_tail.buffer.ends_with(&accepted_tail) {
            pending.editing = true;
        } else {
            self.committed_tail.pending_completion_learning = None;
        }
    }

    /// A later word or terminal punctuation confirms that the explicitly
    /// accepted completion remained useful. This does not alter visible text.
    pub(super) fn confirm_pending_ime_completion_at_stable_boundary(&mut self) {
        if self.observed_letter_awaits_client() {
            return;
        }
        if self.has_native_autocorrection_restoration()
            && self.native_restoration_context_is_current()
            && self
                .committed_tail
                .pending_completion_learning
                .as_ref()
                .is_some_and(|pending| {
                    pending.editing
                        && pending.autocorrection.as_ref().is_some_and(|pending| {
                            pending.native_edit.as_ref().is_some_and(|native| {
                                native.expected_tail == self.committed_tail.buffer
                            })
                        })
                })
        {
            return;
        }
        if !self.context_word_is_known() || !self.content_allows_personalization() {
            self.committed_tail.pending_completion_learning = None;
            return;
        }
        if self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .is_some_and(|pending| pending.editing)
        {
            return;
        }
        let Some(pending) = self.committed_tail.pending_completion_learning.take() else {
            return;
        };
        if pending.autocorrection.is_some() {
            // An unchanged automatic output is not a user acceptance.
            return;
        }
        let accepted_tail = format!("{} ", pending.accepted_word);
        if self.committed_tail.buffer.ends_with(&accepted_tail) {
            publish_accepted_completion_feedback(&pending.context_tail, &pending.accepted_word);
        }
    }

    pub(super) fn finalize_pending_ime_completion_edit(
        &mut self,
        tail_before_boundary: &str,
    ) -> bool {
        let retain_native_intent = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .filter(|pending| pending.editing)
            .and_then(|pending| pending.autocorrection.as_ref())
            .is_some_and(|pending| {
                pending.requested
                    && self.native_restoration_intent_matches(pending, tail_before_boundary)
            });
        if retain_native_intent {
            // A literal native boundary will settle through the normal owner
            // reducer. Keep intent pending; never manufacture KnownStart here.
            return true;
        }
        if !self.context_word_is_known() || !self.content_allows_personalization() {
            self.committed_tail.pending_completion_learning = None;
            return false;
        }
        let is_editing = self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .is_some_and(|pending| pending.editing);
        if !is_editing {
            return false;
        }
        let pending = self
            .committed_tail
            .pending_completion_learning
            .take()
            .expect("editing completion must remain pending");
        if let Some(correction) = pending.autocorrection.as_ref() {
            if correction.requested
                && self.autocorrection_restoration_matches(correction, tail_before_boundary)
            {
                self.committed_tail.pending_completion_learning = Some(pending);
            }
            return true;
        }
        // Preserve the empty final segment. Tokenizing the whole tail would
        // skip it and credit a preceding word, even an identical one.
        let current = tail_before_boundary
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let final_word = lay::nanda_wave::llmwave::tokenize(current)
            .into_iter()
            .next();
        match final_word {
            // Tokenization lowercases its input. Removing just the separator
            // also preserves an exact, case-sensitive acceptance.
            Some(final_word)
                if current == pending.accepted_word || final_word == pending.accepted_word =>
            {
                publish_accepted_completion_feedback(&pending.context_tail, &pending.accepted_word);
                super::trace::record(
                    r#"{"kind":"ibus_completion_edit","status":"accepted_unchanged"}"#,
                );
            }
            Some(final_word) => {
                lay::typing_cpu::TypingCpu::record_edited_completion(
                    &pending.context_tail,
                    &pending.typed_prefix,
                    &pending.accepted_word,
                    &final_word,
                );
                super::trace::record(format!(
                    r#"{{"kind":"ibus_completion_edit","status":"finalized","suggested":{},"final":{}}}"#,
                    serde_json::to_string(&pending.accepted_word)
                        .unwrap_or_else(|_| "\"\"".to_string()),
                    serde_json::to_string(&final_word).unwrap_or_else(|_| "\"\"".to_string()),
                ));
            }
            None => {
                lay::typing_cpu::TypingCpu::record_rejected_completion(
                    &pending.context_tail,
                    &pending.accepted_word,
                );
                super::trace::record(
                    r#"{"kind":"ibus_completion_edit","status":"deleted_without_target"}"#,
                );
            }
        }
        true
    }

    pub(super) fn selected_visible_completion_suffix(&self) -> String {
        if self.selected_precognition_replacement().is_some() {
            return String::new();
        }
        self.visible_case_completion_suffix(visible_completion_suffix(
            self.selected_precognition_suffix(),
        ))
    }

    pub(super) fn last_tail_token_text(&self) -> String {
        last_tail_token(&self.committed_tail.buffer)
    }

    pub(super) fn sync_tail_after_composition_commit(&mut self, text: &str) {
        self.client_context.surrounding_text_snapshot = None;
        let trailing_ws = lay::word_reader::trailing_whitespace_char_count(text);
        let committed = text.trim_end_matches(char::is_whitespace);
        if !committed.is_empty() {
            self.replace_last_tail_token_text(committed, self.composition.buffer.chars().count());
        }
        for _ in 0..trailing_ws {
            self.committed_tail.buffer.push(' ');
        }
        if trailing_ws > 0 {
            self.composition.preedit_fast.reset();
        } else {
            self.rebuild_preedit_fast_from_tail();
        }
        crate::preedit::trim_tail_buffer(&mut self.committed_tail.buffer);
        self.publish_tail_handoff();
    }

    pub(super) fn replace_last_tail_token_text(&mut self, replacement: &str, fallback_len: usize) {
        let Some((start, end)) = last_tail_token_range(&self.committed_tail.buffer) else {
            self.committed_tail.buffer.push_str(replacement);
            return;
        };
        let range_len = self.committed_tail.buffer[start..end].chars().count();
        if fallback_len > 0 && range_len != fallback_len {
            self.committed_tail.buffer.push_str(replacement);
            return;
        }
        self.committed_tail
            .buffer
            .replace_range(start..end, replacement);
    }

    pub(super) fn rebuild_preedit_fast_from_tail(&mut self) {
        self.composition.preedit_fast.reset();
        if self.committed_tail.buffer.ends_with(char::is_whitespace) {
            return;
        }
        for ch in self.last_tail_token_text().chars() {
            self.composition.preedit_fast.push(ch);
        }
    }

    pub(super) fn publish_tail_handoff(&mut self) -> bool {
        let next_epoch = self.committed_tail.epoch.wrapping_add(1);
        self.publish_tail_handoff_at_epoch(next_epoch) && self.settle_context_bridge_output()
    }

    fn publish_tail_handoff_at_epoch(&mut self, epoch: u64) -> bool {
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if !self.owns_shared_context_state(&state) {
            return false;
        }
        self.committed_tail.epoch = epoch;
        state.handoff_tail_buffer = self.committed_tail.buffer.clone();
        state.handoff_tail_epoch = self.committed_tail.epoch;
        state.handoff_focus_receipt = self.client_context.focus_receipt.clone();
        let had_exact_epoch = state.exact_manual_toggle_handoff_epoch.take().is_some();
        let had_exact_path = state.exact_manual_toggle_handoff_path.take().is_some();
        if had_exact_epoch || had_exact_path {
            advance_suppression_revision(&mut state);
        }
        true
    }

    pub(super) fn fresh_exact_manual_source_read_allowed(&self) -> bool {
        if !self.context_admission_required
            || self.context_handoff_sealed
            || self.atomic.active
            || self.content_is_sensitive()
            || !self.composition.buffer.is_empty()
            || self.composition.legacy_word_preedit_active
            || !self.committed_tail.buffer.is_empty()
            || self.completed_native_replay_awaits_exact_receipt()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || !self.client_context.surrounding_text_supported
        {
            return false;
        }
        self.context_token.as_ref().is_some_and(|token| {
            self.context_admission
                .as_ref()
                .is_some_and(|admission| admission.fresh_exact_manual_source_allowed(token))
        })
    }

    fn fresh_exact_manual_source_tail(&self) -> Option<String> {
        if !self.fresh_exact_manual_source_read_allowed()
            || !self.client_context.surrounding_text_callback_observed
        {
            return None;
        }
        let snapshot = self.client_context.surrounding_text_snapshot.as_ref()?;
        if snapshot.has_selection() || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return None;
        }
        let (start, _) = last_tail_token_range(&snapshot.text)?;
        let tail = &snapshot.text[start..];
        if tail.chars().count() > crate::preedit::PREEDIT_TAIL_LIMIT {
            return None;
        }
        plan_manual_toggle(ManualToggleRequest {
            visible_tail: VisibleTail::ime_committed_tail(tail),
            current_layout_is_ru: self.layout_gesture.layout_is_ru,
            preserve_trailing_whitespace: true,
        })?;
        Some(tail.to_owned())
    }

    pub(super) fn can_acquire_fresh_exact_manual_source(&self) -> bool {
        !self.layout_gesture.pending_manual_toggle
            && self.fresh_exact_manual_source_tail().is_some()
    }

    pub(super) fn fresh_exact_manual_refresh_ready(&self) -> bool {
        self.layout_gesture.pending_manual_toggle
            && self
                .layout_gesture
                .pending_manual_refresh_at
                .is_some_and(|queued| queued.elapsed() <= std::time::Duration::from_millis(700))
            && self.fresh_exact_manual_source_tail().is_some()
    }

    pub(super) fn revoke_pending_fresh_manual_source(&mut self) {
        if self.layout_gesture.pending_manual_refresh_at.is_some() {
            // Cancellation spends this queued source admission, including a
            // completed replay's nonempty tail. The daemon's same-gesture
            // follow-up must not regain authority after the queue is cleared.
            self.revoke_context_word();
        }
    }

    pub(super) fn acquire_fresh_exact_manual_source(&mut self) -> bool {
        if self.layout_gesture.pending_manual_toggle {
            return false;
        }
        let Some(tail) = self.fresh_exact_manual_source_tail() else {
            return false;
        };
        self.committed_tail.buffer = tail;
        self.prepare_exact_manual_toggle_layout_handoff();
        self.exact_snapshot_manual_source_is_current()
    }

    pub(super) fn exact_snapshot_manual_source_is_current(&self) -> bool {
        if self.context_handoff_sealed
            || self.atomic.active
            || self.content_is_sensitive()
            || !self.composition.buffer.is_empty()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || !self.exact_manual_toggle_handoff_is_live()
        {
            return false;
        }
        let Some(scope) = self.context_word_scope.as_ref() else {
            return false;
        };
        if scope.lineage().completeness != super::context_admission::WordCompleteness::UnknownStart
            || scope.lineage().observed_suffix_chars != 0
        {
            return false;
        }
        let (Some(admission), Some(token)) =
            (self.context_admission.as_ref(), self.context_token.as_ref())
        else {
            return false;
        };
        admission.revalidate_bridge(token)
            && ((self.current_external_snapshot_agrees_with_owned_tail()
                && admission.exact_manual_snapshot_is_current(
                    token,
                    self.committed_tail.epoch,
                    &self.committed_tail.buffer,
                    self.client_context.surrounding_observation_revision,
                ))
                || self.inherited_exact_manual_snapshot_agrees_with_owned_tail())
    }

    pub(super) fn current_exact_manual_source_snapshot(
        &self,
    ) -> Option<super::context_admission::ExactManualSourceSnapshotReceipt> {
        // The existing seal keeps its source path when the reducer transfers
        // ownership. Only the receiver may refresh; a later source callback
        // still consumes the original source observation.
        let received_handoff = self.shared.lock().is_ok_and(|state| {
            state
                .exact_manual_toggle_handoff_path
                .as_deref()
                .is_some_and(|path| path != self.path.as_str())
        });
        if !received_handoff || !self.exact_snapshot_manual_source_is_current() {
            return None;
        }
        if self.inherited_exact_manual_snapshot_agrees_with_owned_tail() {
            return self
                .exact_manual_target_snapshot
                .as_ref()
                .map(|receipt| receipt.source.clone());
        }
        self.context_admission
            .as_ref()?
            .current_exact_manual_snapshot(
                self.context_token.as_ref()?,
                self.committed_tail.epoch,
                &self.committed_tail.buffer,
                self.client_context.surrounding_observation_revision,
            )
    }

    pub(super) fn prepare_exact_manual_toggle_layout_handoff(&mut self) {
        let source_snapshot_is_exact = self.current_external_snapshot_agrees_with_owned_tail();
        let observed_boundary_source_is_current =
            self.client_context.surrounding_text_callback_observed
                && self.context_stock_owned_manual_source_is_current();
        let observed_boundary_source = observed_boundary_source_is_current
            .then(|| self.committed_tail.observed_boundary_source.clone())
            .flatten();
        let source_token = self.context_token.clone();
        let source_observation_revision = self.client_context.surrounding_observation_revision;
        if let Some(AutocorrectSuppression::ExactReplay(scope)) =
            self.committed_tail.autocorrect_suppression.clone()
        {
            if self.exact_replay_scope_is_completed(&scope) {
                self.retire_completed_exact_replay(&scope);
            }
        }
        if !self.publish_tail_handoff() {
            return;
        }
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&state) {
            return;
        }
        let expires_at = Instant::now() + IME_LAYOUT_HANDOFF_MAX_AGE;
        state.preserve_active_path_until = Some(expires_at);
        state.exact_manual_toggle_handoff_epoch = Some(self.committed_tail.epoch);
        state.exact_manual_toggle_handoff_path = Some(self.path.clone());
        advance_suppression_revision(&mut state);
        drop(state);
        // This existing authenticated handoff republishes the identical tail
        // at a new epoch. Carry only its already-current manual source; never
        // publish an exact client snapshot or acknowledge replay delivery.
        if observed_boundary_source_is_current {
            if let Some(source) = self.committed_tail.observed_boundary_source.as_mut() {
                source.tail_epoch = self.committed_tail.epoch;
            }
        }
        if source_snapshot_is_exact || observed_boundary_source.is_some() {
            use super::context_admission::ExactManualSourceProvenance;
            let (prefix, provenance) = if source_snapshot_is_exact {
                (
                    self.current_full_external_prefix(),
                    self.document_source_provenance(),
                )
            } else {
                (
                    observed_boundary_source.and_then(|source| source.observed_external_prefix),
                    ExactManualSourceProvenance::ObservedWordAndLocalSpace,
                )
            };
            if let (Some(admission), Some(token)) =
                (self.context_admission.as_ref(), source_token.as_ref())
            {
                let _ = admission.publish_exact_manual_snapshot(
                    token,
                    self.committed_tail.epoch,
                    self.committed_tail.buffer.clone(),
                    prefix,
                    source_observation_revision,
                    expires_at,
                    provenance,
                );
            }
        }
    }

    pub(super) fn exact_manual_toggle_handoff_is_live(&self) -> bool {
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if !self.owns_shared_context_state(&state) {
            return false;
        }
        let now = Instant::now();
        let live = state
            .preserve_active_path_until
            .is_some_and(|until| now <= until)
            && state.exact_manual_toggle_handoff_epoch == Some(self.committed_tail.epoch)
            && state.handoff_tail_epoch == self.committed_tail.epoch
            && state.handoff_tail_buffer == self.committed_tail.buffer;
        if !live {
            let had_exact_epoch = state.exact_manual_toggle_handoff_epoch.take().is_some();
            let had_exact_path = state.exact_manual_toggle_handoff_path.take().is_some();
            if had_exact_epoch || had_exact_path {
                state.preserve_active_path_until = None;
                advance_suppression_revision(&mut state);
            }
        }
        live
    }

    pub(super) fn exact_manual_toggle_handoff_is_bound_to_current_owner(&self) -> bool {
        let Ok(state) = self.shared.lock() else {
            return false;
        };
        self.owns_shared_context_state(&state)
            && state.exact_manual_toggle_handoff_epoch.is_some()
            && state.exact_manual_toggle_handoff_path.is_some()
    }

    pub(super) fn current_external_snapshot_agrees_with_owned_tail(&self) -> bool {
        if !self.client_context.surrounding_text_supported || self.committed_tail.buffer.is_empty()
        {
            return false;
        }
        let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return false;
        };
        let owned_tail_chars = self.committed_tail.buffer.chars().count();
        if snapshot.has_selection()
            || snapshot.suffix_before_cursor(owned_tail_chars).as_deref()
                != Some(self.committed_tail.buffer.as_str())
        {
            return false;
        }
        let Some((token_start, token_end)) = last_tail_token_range(&self.committed_tail.buffer)
        else {
            return false;
        };
        let token_chars = self.committed_tail.buffer[token_start..token_end]
            .chars()
            .count();
        let trailing_chars = self.committed_tail.buffer[token_end..].chars().count();
        let cursor = snapshot.cursor_pos as usize;
        let Some(external_token_end) = cursor.checked_sub(trailing_chars) else {
            return false;
        };
        let Some(external_token_start) = external_token_end.checked_sub(token_chars) else {
            return false;
        };
        let left_is_boundary = external_token_start == 0
            || snapshot
                .text
                .chars()
                .nth(external_token_start - 1)
                .is_some_and(super::preedit::is_observed_word_boundary);
        let right_is_boundary = snapshot
            .text
            .chars()
            .nth(external_token_end)
            .is_none_or(super::preedit::is_observed_word_boundary);
        left_is_boundary && right_is_boundary
    }

    pub(super) fn inherited_exact_manual_snapshot_agrees_with_owned_tail(&self) -> bool {
        let Some(receipt) = self.exact_manual_target_snapshot.as_ref() else {
            return false;
        };
        receipt.target_epoch == self.committed_tail.epoch
            && receipt.source.tail_epoch == self.committed_tail.epoch
            && receipt.source.tail == self.committed_tail.buffer
            && receipt.source.expires_at > Instant::now()
            && receipt.target_observation_revision
                == self.client_context.surrounding_observation_revision
            && self.client_context.surrounding_text_supported
            && !self.client_context.surrounding_text_callback_observed
            && !self.content_is_sensitive()
            && self.context_token.as_ref() == Some(&receipt.target_token)
            && self
                .context_admission
                .as_ref()
                .is_some_and(|admission| admission.revalidate(&receipt.target_token))
    }

    pub(super) fn current_full_external_prefix(&self) -> Option<String> {
        self.client_context
            .surrounding_text_snapshot
            .as_ref()
            .filter(|snapshot| {
                !snapshot.has_selection()
                    && snapshot.cursor_pos as usize == snapshot.text.chars().count()
            })
            .and_then(|snapshot| snapshot.text.strip_suffix(&self.committed_tail.buffer))
            .map(str::to_owned)
    }

    pub(super) fn clear_identity_bound_exact_manual_toggle_authority(&mut self) {
        self.exact_manual_target_snapshot = None;
        let epoch = self.committed_tail.epoch;
        let path = self.path.as_str();
        let local_suppression_is_current = self
            .committed_tail
            .autocorrect_suppression
            .as_ref()
            .is_some_and(|suppression| {
                matches!(suppression, AutocorrectSuppression::ExactReplay(scope)
                    if scope.path == path && scope.epoch == epoch)
            });
        let Ok(mut state) = self.shared.lock() else {
            if local_suppression_is_current {
                self.committed_tail.autocorrect_suppression = None;
            }
            return;
        };
        let owns_shared_state = self.owns_shared_context_state(&state);
        let handoff_is_current = owns_shared_state
            && state.exact_manual_toggle_handoff_epoch == Some(epoch)
            && state.exact_manual_toggle_handoff_path.is_some()
            && state.handoff_tail_epoch == epoch;
        if handoff_is_current {
            state.preserve_active_path_until = None;
            state.exact_manual_toggle_handoff_epoch = None;
            state.exact_manual_toggle_handoff_path = None;
            advance_suppression_revision(&mut state);
        }
        if owns_shared_state
            && local_suppression_is_current
            && state.autocorrect_suppression.as_ref()
                == self.committed_tail.autocorrect_suppression.as_ref()
        {
            state.autocorrect_suppression = match state.autocorrect_suppression.clone() {
                Some(AutocorrectSuppression::ExactReplay(mut scope))
                    if self.exact_replay_delivery_is_current(&scope) =>
                {
                    scope.source_token = None;
                    scope.observed_external_prefix = None;
                    Some(AutocorrectSuppression::ExactReplay(scope))
                }
                _ => None,
            };
            advance_suppression_revision(&mut state);
        }
        if local_suppression_is_current {
            self.committed_tail.autocorrect_suppression = None;
        }
    }

    #[cfg(test)]
    pub(super) fn consume_exact_manual_toggle_handoff(&self) {
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        let had_preserve = state.preserve_active_path_until.take().is_some();
        let had_exact_epoch = state.exact_manual_toggle_handoff_epoch.take().is_some();
        let had_exact_path = state.exact_manual_toggle_handoff_path.take().is_some();
        if had_preserve || had_exact_epoch || had_exact_path {
            advance_suppression_revision(&mut state);
        }
    }

    pub(super) fn arm_exact_manual_toggle_autocorrect_suppression(
        &mut self,
        expected_suffix: &str,
        expected_epoch: u64,
        expected_path: &str,
        expected_layout_is_ru: bool,
    ) -> bool {
        let exact_tail_suffix = last_tail_token_range(&self.committed_tail.buffer)
            .map(|(start, _)| &self.committed_tail.buffer[start..]);
        let plan = plan_manual_toggle(ManualToggleRequest {
            visible_tail: VisibleTail::ime_committed_tail(&self.committed_tail.buffer),
            current_layout_is_ru: !expected_layout_is_ru,
            preserve_trailing_whitespace: true,
        });
        if expected_suffix.is_empty()
            || exact_tail_suffix != Some(expected_suffix)
            || self.path != expected_path
            || self.layout_gesture.layout_is_ru != expected_layout_is_ru
            || self.committed_tail.epoch != expected_epoch
            || !self.committed_tail.buffer.ends_with(expected_suffix)
            || plan.as_ref().is_none_or(|plan| {
                plan.target_layout_is_ru != expected_layout_is_ru
                    || plan.backspaces as usize != expected_suffix.chars().count()
            })
        {
            return false;
        }
        let current_snapshot_is_exact = self.current_external_snapshot_agrees_with_owned_tail();
        use super::context_admission::ExactManualSourceProvenance;
        let source_provenance = if current_snapshot_is_exact {
            Some(self.document_source_provenance())
        } else if self.inherited_exact_manual_snapshot_agrees_with_owned_tail() {
            self.exact_manual_target_snapshot
                .as_ref()
                .map(|receipt| receipt.source.provenance.clone())
        } else if self.context_stock_owned_manual_source_is_current() {
            Some(ExactManualSourceProvenance::ObservedWordAndLocalSpace)
        } else {
            None
        };
        if source_provenance.is_none() {
            self.clear_identity_bound_exact_manual_toggle_authority();
            return false;
        }
        // Retain the full external context from the same validated source
        // proof. An inherited receipt is consumed below without fabricating
        // a target SSI or changing its observation revision.
        let observed_external_prefix = if current_snapshot_is_exact {
            self.current_full_external_prefix()
        } else {
            self.exact_manual_target_snapshot
                .as_ref()
                .and_then(|receipt| receipt.source.observed_external_prefix.clone())
        };
        let source_token = self
            .context_admission
            .as_ref()
            .and_then(|admission| {
                self.context_token
                    .as_ref()
                    .and_then(|token| admission.exact_replay_source_token(token, expected_epoch))
            })
            .map(Box::new);
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        let live = state.active_path.as_deref() == Some(expected_path)
            && state
                .preserve_active_path_until
                .is_some_and(|until| Instant::now() <= until)
            && state.exact_manual_toggle_handoff_epoch == Some(expected_epoch)
            && state.exact_manual_toggle_handoff_path.is_some()
            && state.handoff_tail_epoch == expected_epoch
            && state.handoff_tail_buffer == self.committed_tail.buffer;
        if !live {
            drop(state);
            self.clear_identity_bound_exact_manual_toggle_authority();
            return false;
        }

        state.preserve_active_path_until = None;
        state.exact_manual_toggle_handoff_epoch = None;
        state.exact_manual_toggle_handoff_path = None;
        let plan = plan.expect("validated exact manual-toggle projection");
        let unchanged_prefix = self
            .committed_tail
            .buffer
            .strip_suffix(expected_suffix)
            .expect("validated exact suffix")
            .to_string();
        let suppression = AutocorrectSuppression::ExactReplay(ExactManualToggleSuppression {
            source_token,
            source_provenance,
            path: expected_path.to_string(),
            epoch: expected_epoch,
            expires_at: Instant::now() + IME_LAYOUT_HANDOFF_MAX_AGE,
            owner_lease_identity: self.client_context.runtime_owner_lease_identity,
            delivery_lease_identity: None,
            target_layout_is_ru: expected_layout_is_ru,
            native_press_count: 0,
            held_boundary: None,
            original_tail: self.committed_tail.buffer.clone(),
            original_suffix: expected_suffix.to_string(),
            unchanged_prefix,
            observed_external_prefix,
            replacement: plan.replacement,
        });
        state.autocorrect_suppression = Some(suppression.clone());
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression = Some(suppression);
        self.exact_manual_target_snapshot = None;
        self.client_context.native_replay_progress = None;
        drop(state);
        self.invalidate_input_frame_background_work();
        self.committed_tail.pending_completion_learning = None;
        self.client_context.surrounding_text_snapshot = None;
        self.composition.pending_passthrough_preedit_clear =
            self.composition.suggestion_display_visible();
        self.clear_preedit_completion_state();
        self.composition.preedit_fast.reset();
        true
    }

    pub(super) fn exact_replay_scope_pair(
        &self,
    ) -> (
        Option<ExactManualToggleSuppression>,
        Option<ExactManualToggleSuppression>,
    ) {
        let local = match self.committed_tail.autocorrect_suppression.as_ref() {
            Some(AutocorrectSuppression::ExactReplay(scope)) => Some(scope.clone()),
            _ => None,
        };
        let shared = self.shared.lock().ok().and_then(|state| {
            (state.active_path.as_deref() == Some(self.path.as_str()))
                .then(|| match state.autocorrect_suppression.as_ref() {
                    Some(AutocorrectSuppression::ExactReplay(scope)) => Some(scope.clone()),
                    _ => None,
                })
                .flatten()
        });
        (local, shared)
    }

    /// The client reflowed exactly the separator before this committed preedit
    /// and its newly emitted closing Space. A whole-field result is required;
    /// this cannot establish a new word scope or authorize any text output.
    pub(super) fn acknowledge_owned_preedit_space_reflow(
        &mut self,
        pending: &mut super::engine::PendingVisiblePostcondition,
    ) -> bool {
        use lay::text_edit::VisibleTailSource;
        if self.context_handoff_sealed
            || self.atomic.active
            || self.content_is_sensitive()
            || self.live_context_token().is_none()
            || pending.snapshot.source != VisibleTailSource::ImeActiveComposition
            || pending.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.expected_suffix != self.committed_tail.buffer
            || pending.feedback.is_some()
            || pending.native_document.is_some()
            || pending.space_boundary_commit.is_some()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || matches!(
                self.committed_tail.autocorrect_suppression,
                Some(AutocorrectSuppression::ExactReplay(_))
            )
        {
            return false;
        }
        let (Some(expected), Some(actual)) = (
            pending.expected_external_snapshot.as_ref(),
            self.client_context.surrounding_text_snapshot.as_ref(),
        ) else {
            return false;
        };
        if expected.has_selection()
            || expected.cursor_pos as usize != expected.text.chars().count()
            || !expected.text.ends_with(&pending.expected_suffix)
            || actual.cursor_pos != expected.cursor_pos
            || actual.anchor_pos != expected.anchor_pos
        {
            return false;
        }
        let mut chars: Vec<_> = expected.text.chars().collect();
        let Some(final_slot) = chars.len().checked_sub(1) else {
            return false;
        };
        let Some(prior_slot) = chars[..final_slot]
            .iter()
            .rposition(|ch| ch.is_whitespace())
        else {
            return false;
        };
        if chars[final_slot] != ' ' || chars[prior_slot] != '\u{a0}' || prior_slot + 1 == final_slot
        {
            return false;
        }
        chars[prior_slot] = ' ';
        chars[final_slot] = '\u{a0}';
        if !actual.text.chars().eq(chars) {
            return false;
        }
        let actual = actual.clone();
        let Some(actual_tail) =
            actual.suffix_before_cursor(pending.expected_suffix.chars().count())
        else {
            return false;
        };
        // The complete original field above proves both presentation slots.
        // Keep one common owner/epoch; there is no new edit or replay receipt.
        if self
            .install_owned_tail_presentation(&actual_tail, None, None, None)
            .is_err()
        {
            return false;
        }
        pending.expected_suffix = actual_tail;
        pending.expected_external_snapshot = Some(actual);
        true
    }

    pub(super) fn acknowledge_owned_space_tail(
        &mut self,
        actual_tail: &str,
        replay: Option<&ExactManualToggleSuppression>,
    ) -> Result<Option<ExactManualToggleSuppression>, ()> {
        if !self.committed_tail.buffer.ends_with(' ')
            || replay.is_some_and(|scope| {
                self.exact_replay_reset_provenance(true).as_ref() != Some(scope)
                    && self.completed_exact_replay_boundary_provenance().as_ref() != Some(scope)
                    && !self.delivered_space_observation_is_current(scope)
            })
        {
            return Err(());
        }
        let acknowledged_replay = if let Some(scope) = replay {
            let word = scope.replacement.trim_end_matches(' ');
            let spaces = scope.replacement.chars().count() - word.chars().count();
            let Some(replacement) = actual_tail.strip_prefix(&scope.unchanged_prefix) else {
                return Err(());
            };
            let Some(boundaries) = replacement.strip_prefix(word) else {
                return Err(());
            };
            if spaces == 0
                || replacement == scope.replacement
                || boundaries.chars().count() != spaces
                || !boundaries.chars().all(|ch| matches!(ch, ' ' | '\u{a0}'))
            {
                return Err(());
            }
            let mut acknowledged = scope.clone();
            acknowledged.replacement = replacement.to_string();
            let Some(prefix) = scope.observed_external_prefix.as_deref() else {
                return Err(());
            };
            let expected = format!(
                "{prefix}{}{}",
                scope.unchanged_prefix, acknowledged.replacement
            );
            if !self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|snapshot| {
                    snapshot.text == expected
                        && !snapshot.has_selection()
                        && snapshot.cursor_pos as usize == expected.chars().count()
                })
            {
                return Err(());
            }
            Some(acknowledged)
        } else {
            let word = self.committed_tail.buffer.strip_suffix(' ').ok_or(())?;
            if actual_tail != format!("{word}\u{a0}") {
                return Err(());
            }
            None
        };
        self.install_owned_tail_presentation(actual_tail, replay, acknowledged_replay, None)
    }

    // The existing undo slot is the only spelling record. A native reader
    // must not infer the original spelling from a layout or daemon buffer.
    pub(crate) fn owned_spelling_inverse(&self) -> Option<PendingImeAutoUndo> {
        self.owned_spelling_record().filter(|undo| {
            undo.visible_tail == undo.replacement
                || (self.current_closed_manual_document() && Self::chrome_spelling_extent(undo))
        })
    }

    pub(crate) fn owned_spelling_record(&self) -> Option<PendingImeAutoUndo> {
        self.owned_correction_record()
            .filter(|undo| undo.boundary_forward_action.is_none())
    }

    pub(crate) fn owned_xim_boundary_record(&self) -> Result<Option<PendingImeAutoUndo>, ()> {
        let shared = self.shared.lock().map_err(|_| ())?;
        let Some(undo) = shared.pending_auto_undo.as_ref().filter(|u| {
            u.boundary_forward_action.is_some()
                && u.kde_repeat
                    .as_ref()
                    .is_some_and(|r| r.xim_spelling().is_some())
        }) else {
            return Ok(None);
        };
        // A stale two-word pin must never turn into a single-word fallback.
        self.owns_correction_record(&shared, undo)
            .then(|| Some(undo.clone()))
            .ok_or(())
    }

    fn owned_correction_record(&self) -> Option<PendingImeAutoUndo> {
        let shared = self.shared.lock().ok()?;
        let undo = shared.pending_auto_undo.as_ref()?;
        self.owns_correction_record(&shared, undo)
            .then(|| undo.clone())
    }

    fn owns_correction_record(&self, shared: &SharedState, undo: &PendingImeAutoUndo) -> bool {
        self.owns_shared_context_state(shared)
            && shared.active_path.as_deref() == Some(self.path.as_str())
            && shared.handoff_tail_epoch == self.committed_tail.epoch
            && shared.handoff_tail_buffer == self.committed_tail.buffer
            && shared.pending_auto_undo_retry.is_none()
            && pending_ime_auto_undo_invalid_reason(self, undo).is_none()
            && undo.transition == lay::typing_cpu::ObservedSystemTransition::Correction
            && !undo.atomic_submission_proven
            && undo.recorded_boundary_precondition.is_none()
    }

    pub(crate) fn install_spelling_space_presentation(
        &mut self,
        observed: &str,
        undo: &PendingImeAutoUndo,
    ) -> Result<(), ()> {
        let original = undo.original.strip_suffix(' ').ok_or(())?;
        self.install_correction_presentation(
            observed,
            original,
            &undo.replacement,
            &undo.visible_tail,
        )
    }

    /// The stock callback may fulfill a queued gesture. The locked owner
    /// checks both the exact original record and the existing retry deadline.
    pub(crate) fn install_observed_correction_space(
        &mut self,
        observed: &str,
        original: &str,
        replacement: &str,
    ) -> Result<(), ()> {
        self.install_correction_presentation(observed, original, replacement, replacement)
    }

    fn install_correction_presentation(
        &mut self,
        observed: &str,
        original: &str,
        replacement: &str,
        visible_tail: &str,
    ) -> Result<(), ()> {
        if original.is_empty()
            || original.contains(char::is_whitespace)
            || self.committed_tail.buffer != visible_tail
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || matches!(
                self.committed_tail.autocorrect_suppression,
                Some(AutocorrectSuppression::ExactReplay(_))
            )
        {
            return Err(());
        }
        self.install_owned_tail_presentation(
            observed,
            None,
            None,
            Some((
                original,
                replacement,
                lay::typing_cpu::ObservedSystemTransition::Correction,
            )),
        )?;
        Ok(())
    }

    /// Update the existing inverse and the two copies of the displayed
    /// tail together. The original keystrokes, expiry and epoch stay fixed.
    pub(crate) fn install_projected_space_presentation(
        &mut self,
        observed: &str,
        original: &str,
        replacement: &str,
    ) -> Result<(), ()> {
        if self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || matches!(
                self.committed_tail.autocorrect_suppression,
                Some(AutocorrectSuppression::ExactReplay(_))
            )
        {
            return Err(());
        }
        self.install_owned_tail_presentation(
            observed,
            None,
            None,
            Some((
                original,
                replacement,
                lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
            )),
        )?;
        Ok(())
    }

    fn install_owned_tail_presentation(
        &mut self,
        actual_tail: &str,
        replay: Option<&ExactManualToggleSuppression>,
        acknowledged_replay: Option<ExactManualToggleSuppression>,
        presentation: Option<(&str, &str, lay::typing_cpu::ObservedSystemTransition)>,
    ) -> Result<Option<ExactManualToggleSuppression>, ()> {
        let Ok(mut shared) = self.shared.lock() else {
            return Err(());
        };
        if !self.owns_shared_context_state(&shared)
            || shared.active_path.as_deref() != Some(self.path.as_str())
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
            || replay.is_some_and(|scope| {
                shared.autocorrect_suppression.as_ref()
                    != Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
            })
        {
            return Err(());
        }
        if let Some((original, replacement, transition)) = presentation {
            let undo = shared.pending_auto_undo.as_ref().ok_or(())?;
            if shared.pending_auto_undo_retry.is_some_and(|retry| {
                retry.undo_recorded_at != undo.recorded_at
                    || retry.requested_at.elapsed() > IME_AUTO_UNDO_RETRY_MAX_AGE
            }) || pending_ime_auto_undo_invalid_reason(self, undo).is_some()
                || undo.transition != transition
                || undo.original.strip_suffix(' ') != Some(original)
                || undo.replacement != replacement
                || undo.kde_repeat.is_some()
                || undo.gnome_repeat.is_some()
                || undo.atomic_submission_proven
                || undo.boundary_forward_action.is_some()
                || undo.recorded_boundary_precondition.is_some()
            {
                return Err(());
            }
            // Preserve the recorded edit extent. A rendered delimiter
            // may change, but preceding text must be byte-for-byte equal.
            let prefix = undo.visible_tail.strip_suffix(replacement).ok_or(())?;
            let actual_word = actual_tail.strip_prefix(prefix).ok_or(())?.to_owned();
            let undo = shared.pending_auto_undo.as_mut().ok_or(())?;
            undo.replacement = actual_word;
            undo.visible_tail = actual_tail.to_owned();
        }
        // Each caller has proved its precise presentation slots against the
        // current observation. Retain the same sole owner and input epoch;
        // replay callers must update both copies of their existing scope.
        self.committed_tail.buffer = actual_tail.to_string();
        shared
            .handoff_tail_buffer
            .clone_from(&self.committed_tail.buffer);
        if let Some(acknowledged) = acknowledged_replay.as_ref() {
            shared.autocorrect_suppression =
                Some(AutocorrectSuppression::ExactReplay(acknowledged.clone()));
            self.committed_tail.autocorrect_suppression =
                Some(AutocorrectSuppression::ExactReplay(acknowledged.clone()));
            advance_suppression_revision(&mut shared);
        }
        Ok(acknowledged_replay)
    }

    /// A native observer proved one delimiter's presentation after an owned
    /// append. Keep the sole shared tail owner and its input epoch unchanged.
    pub(super) fn acknowledge_tail_word_separator_presentation(&mut self, actual: &str) -> bool {
        if self.context_handoff_sealed
            || self.content_is_sensitive()
            || self.atomic.active
            || self.committed_tail.pending_visible_postcondition.is_some()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || matches!(
                self.committed_tail.autocorrect_suppression,
                Some(AutocorrectSuppression::ExactReplay(_))
            )
        {
            return false;
        }
        let token = self.last_tail_token_text();
        let Some(prefix) = self
            .committed_tail
            .buffer
            .strip_suffix(&token)
            .and_then(|prefix| prefix.strip_suffix([' ', '\u{a0}']))
        else {
            return false;
        };
        let separator = actual
            .strip_suffix(&token)
            .and_then(|observed| observed.strip_prefix(prefix));
        if token.is_empty() || !matches!(separator, Some(" " | "\u{a0}")) {
            return false;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return false;
        };
        if !self.owns_shared_context_state(&shared)
            || shared.active_path.as_deref() != Some(self.path.as_str())
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
        {
            return false;
        }
        self.committed_tail.buffer = actual.to_string();
        shared
            .handoff_tail_buffer
            .clone_from(&self.committed_tail.buffer);
        true
    }

    /// Same ordinary client commit and same epoch; update only its observed
    /// pair separator presentation after the full snapshot and sealed decision
    /// have been checked by the existing continuation.
    pub(super) fn acknowledge_space_pair_client_presentation(
        &mut self,
        pending: &super::engine::PendingSpaceBoundaryCommit,
        actual: &super::engine::SurroundingTextSnapshot,
        observed_pair: &str,
        xim: Option<&crate::window_interaction::XimPair>,
    ) -> bool {
        if !self.input_frame_authority_matches(&pending.frame)
            || match (&pending.xim, xim) {
                (Some(_), Some(pin)) => !pin.current(self) || actual != &pending.after_commit,
                (None, None) => {
                    self.client_context.surrounding_text_snapshot.as_ref() != Some(actual)
                }
                _ => true,
            }
            || pending.observed_pair_commit(actual).as_deref() != Some(observed_pair)
        {
            return false;
        }
        let Some(scope) = pending.frame.space_boundary_pair.as_ref() else {
            return false;
        };
        let Some(prefix) = self
            .committed_tail
            .buffer
            .strip_suffix(&format!("{} ", scope.text))
        else {
            return false;
        };
        let tail = format!("{prefix}{observed_pair}");
        if actual.suffix_before_cursor(tail.chars().count()).as_deref() != Some(tail.as_str()) {
            return false;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return false;
        };
        if !self.owns_shared_context_state(&shared)
            || shared.active_path.as_deref() != Some(self.path.as_str())
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
        {
            return false;
        }
        self.committed_tail.buffer = tail;
        shared
            .handoff_tail_buffer
            .clone_from(&self.committed_tail.buffer);
        true
    }

    pub(super) fn bind_exact_replay_external_prefix_from_snapshot(&mut self) {
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return;
        };
        if local != shared
            || local.observed_external_prefix.is_some()
            || self.committed_tail.epoch != local.epoch
            || !self.exact_replay_scope_is_current(&local)
        {
            return;
        }
        let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return;
        };
        if snapshot.has_selection() || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return;
        }
        let Some(external_prefix) = snapshot.text.strip_suffix(&local.original_tail) else {
            return;
        };
        let mut bound = local.clone();
        bound.observed_external_prefix = Some(external_prefix.to_string());
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if state.autocorrect_suppression.as_ref()
            != Some(&AutocorrectSuppression::ExactReplay(local.clone()))
        {
            return;
        }
        state.autocorrect_suppression = Some(AutocorrectSuppression::ExactReplay(bound.clone()));
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression =
            Some(AutocorrectSuppression::ExactReplay(bound));
    }

    fn exact_replay_expected_tail(
        scope: &ExactManualToggleSuppression,
        distance: usize,
    ) -> Option<String> {
        let delete_chars = scope.original_suffix.chars().count();
        let replacement_chars = scope.replacement.chars().count();
        if distance > delete_chars.saturating_add(replacement_chars) {
            return None;
        }
        if distance <= delete_chars {
            let retained = scope.original_tail.chars().count().checked_sub(distance)?;
            return Some(scope.original_tail.chars().take(retained).collect());
        }
        let inserted = distance - delete_chars;
        Some(format!(
            "{}{}",
            scope.unchanged_prefix,
            scope.replacement.chars().take(inserted).collect::<String>()
        ))
    }

    pub(super) fn exact_replay_scope_is_current_except_expiry(
        &self,
        scope: &ExactManualToggleSuppression,
    ) -> bool {
        if scope.path != self.path
            || scope.owner_lease_identity != self.client_context.runtime_owner_lease_identity
            || scope.target_layout_is_ru != self.layout_gesture.layout_is_ru
            || !self.live_composition_enabled()
            || !self.client_context.surrounding_text_supported
            || self.content_is_sensitive()
            || !self.composition.buffer.is_empty()
            || self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.has_selection())
        {
            return false;
        }
        let distance = self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize;
        if Self::exact_replay_expected_tail(scope, distance).as_deref()
            != Some(self.committed_tail.buffer.as_str())
        {
            return false;
        }
        let Ok(state) = self.shared.lock() else {
            return false;
        };
        self.owns_shared_context_state(&state)
            && state.active_path.as_deref() == Some(self.path.as_str())
            && state.autocorrect_suppression.as_ref()
                == Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
            && state.handoff_tail_epoch == self.committed_tail.epoch
            && state.handoff_tail_buffer == self.committed_tail.buffer
    }

    fn exact_replay_scope_is_current(&self, scope: &ExactManualToggleSuppression) -> bool {
        Instant::now() <= scope.expires_at
            && self.exact_replay_scope_is_current_except_expiry(scope)
    }

    /// Only native delivery is preserved across Reset. This predicate does not
    /// consult or grant lexical ownership and must not be used to admit a word.
    pub(crate) fn exact_replay_delivery_is_current(
        &self,
        scope: &ExactManualToggleSuppression,
    ) -> bool {
        scope.path == self.path
            && scope
                .delivery_lease_identity
                .unwrap_or(scope.owner_lease_identity)
                == self.client_context.runtime_owner_lease_identity
            && scope.target_layout_is_ru == self.layout_gesture.layout_is_ru
            && Instant::now() <= scope.expires_at
            && !self.content_is_sensitive()
            && !self.atomic.active
            && self.composition.buffer.is_empty()
            && scope.native_press_count
                < scope.original_suffix.chars().count() + scope.replacement.chars().count()
    }

    fn advance_exact_replay_delivery(
        &mut self,
        scope: &ExactManualToggleSuppression,
        mirror: bool,
    ) -> bool {
        let mut next = scope.clone();
        next.native_press_count += 1;
        if !mirror {
            next.source_token = None;
            next.observed_external_prefix = None;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return false;
        };
        if shared.active_path.as_deref() != Some(self.path.as_str())
            || scope.path != self.path
            || scope
                .delivery_lease_identity
                .unwrap_or(scope.owner_lease_identity)
                != self.client_context.runtime_owner_lease_identity
            || shared.autocorrect_suppression.as_ref()
                != Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
        {
            return false;
        }
        shared.autocorrect_suppression = Some(AutocorrectSuppression::ExactReplay(next.clone()));
        advance_suppression_revision(&mut shared);
        if mirror {
            self.committed_tail.autocorrect_suppression =
                Some(AutocorrectSuppression::ExactReplay(next.clone()));
            if let Some(receipt) = self.client_context.native_replay_progress.as_mut() {
                if receipt.scope == *scope {
                    receipt.scope = next.clone();
                }
            }
        }
        true
    }

    // Failure-only metadata: this cannot admit or preserve a replay. Call before
    // revocation, after the existing predicate has already rejected the event.
    fn trace_exact_replay_rejection(&self, scope: &ExactManualToggleSuppression, reason: &str) {
        if !super::trace::enabled() {
            return;
        }
        let distance = self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize;
        let shared = self.shared.lock().ok().map(|state| {
            (
                self.owns_shared_context_state(&state),
                state.active_path.as_deref() == Some(self.path.as_str()),
                state.autocorrect_suppression.as_ref()
                    == Some(&AutocorrectSuppression::ExactReplay(scope.clone())),
                state.handoff_tail_epoch == self.committed_tail.epoch,
                state.handoff_tail_buffer == self.committed_tail.buffer,
            )
        });
        super::trace::record(format!(
            "{{\"kind\":\"ibus_exact_replay_rejection\",\"reason\":\"{reason}\",\"distance\":{distance},\"delete_chars\":{},\"target_chars\":{},\"source_token_present\":{},\"expires_current\":{},\"path_matches\":{},\"lease_matches\":{},\"layout_matches\":{},\"live_composition\":{},\"surrounding_supported\":{},\"sensitive\":{},\"composition_empty\":{},\"selection\":{},\"tail_matches\":{},\"shared_lock\":{},\"shared_owner\":{},\"shared_path\":{},\"shared_scope\":{},\"shared_epoch\":{},\"shared_tail\":{}}}",
            scope.original_suffix.chars().count(),
            scope.replacement.chars().count(),
            scope.source_token.is_some(),
            Instant::now() <= scope.expires_at,
            scope.path == self.path,
            scope.owner_lease_identity == self.client_context.runtime_owner_lease_identity,
            scope.target_layout_is_ru == self.layout_gesture.layout_is_ru,
            self.live_composition_enabled(),
            self.client_context.surrounding_text_supported,
            self.content_is_sensitive(),
            self.composition.buffer.is_empty(),
            self.client_context.surrounding_text_snapshot.as_ref().is_some_and(|snapshot| snapshot.has_selection()),
            Self::exact_replay_expected_tail(scope, distance).as_deref() == Some(self.committed_tail.buffer.as_str()),
            shared.is_some(),
            shared.is_some_and(|state| state.0),
            shared.is_some_and(|state| state.1),
            shared.is_some_and(|state| state.2),
            shared.is_some_and(|state| state.3),
            shared.is_some_and(|state| state.4),
        ));
    }

    fn revoke_exact_replay_scope(&mut self, scope: &ExactManualToggleSuppression) {
        self.client_context.native_replay_progress = None;
        self.invalidate_input_frame_background_work();
        self.committed_tail.pending_completion_learning = None;
        self.client_context.surrounding_text_snapshot = None;
        self.clear_preedit_completion_state();
        if self.committed_tail.autocorrect_suppression.as_ref()
            == Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
        {
            self.committed_tail.autocorrect_suppression = None;
        }
        if let Ok(mut state) = self.shared.lock() {
            // Retiring this exact inert marker grants no edit authority.
            // Its word owner may already have been revoked by Reset/FocusOut;
            // requiring that owner here would leave an orphaned input veto.
            if state.active_path.as_deref() == Some(self.path.as_str())
                && scope.path == self.path
                && scope
                    .delivery_lease_identity
                    .unwrap_or(scope.owner_lease_identity)
                    == self.client_context.runtime_owner_lease_identity
                && state.autocorrect_suppression.as_ref()
                    == Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
            {
                state.autocorrect_suppression = None;
                advance_suppression_revision(&mut state);
            }
        }
    }

    fn exact_replay_mirror_transition(
        &mut self,
        scope: &ExactManualToggleSuppression,
        append: Option<char>,
    ) -> bool {
        if let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() {
            let deletes = scope.original_suffix.chars().count() as u64;
            self.client_context.native_replay_progress =
                (self.committed_tail.epoch.wrapping_sub(scope.epoch) >= deletes
                    && self.exact_replay_contains_prior_snapshot(snapshot))
                .then(|| crate::window_interaction::NativeReplayProgressReceipt {
                    scope: scope.clone(),
                    snapshot: snapshot.clone(),
                    observation_revision: self.client_context.surrounding_observation_revision,
                    focus_serial: self.client_context.focus_serial,
                    layout_generation: self.layout_gesture.layout_generation,
                });
        }
        self.invalidate_input_frame_background_work();
        self.committed_tail.pending_completion_learning = None;
        self.client_context.surrounding_text_snapshot = None;
        self.clear_preedit_completion_state();
        match append {
            Some(ch) => self.committed_tail.buffer.push(ch),
            None => {
                self.committed_tail.buffer.pop();
            }
        }
        self.exact_replay_tail_change_quarantined = true;
        if !self.publish_tail_handoff() || !self.exact_replay_scope_is_current(scope) {
            self.trace_exact_replay_rejection(scope, "mirror_transition");
            self.revoke_exact_replay_scope(scope);
            return false;
        }
        true
    }

    fn exact_replay_scope_is_completed(&self, scope: &ExactManualToggleSuppression) -> bool {
        self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize
            == scope
                .original_suffix
                .chars()
                .count()
                .saturating_add(scope.replacement.chars().count())
            && self.exact_replay_scope_is_current_except_expiry(scope)
    }

    /// Processed native presses are not a client-visible result or an edit
    /// permission. This read only bounds post-output result-provenance cleanup.
    pub(super) fn native_replay_processed(
        &self,
        expected_epoch: u64,
        expected_path: &str,
        expected_layout_is_ru: bool,
    ) -> bool {
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return false;
        };
        if local != shared
            || local.epoch != expected_epoch
            || local.path != expected_path
            || local.target_layout_is_ru != expected_layout_is_ru
            || local.held_boundary.is_some()
            || local.native_press_count
                != local.original_suffix.chars().count() + local.replacement.chars().count()
            || !self.exact_replay_scope_is_current(&local)
            || !self.exact_replay_scope_is_completed(&local)
        {
            return false;
        }
        true
    }

    pub(super) fn spent_completed_exact_replay_scope_is_current(&self) -> bool {
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return false;
        };
        local == shared
            && local.source_token.is_none()
            && local.observed_external_prefix.is_some()
            && self.exact_replay_scope_is_current(&local)
            && self.exact_replay_scope_is_completed(&local)
    }

    pub(super) fn exact_replay_reset_provenance(
        &self,
        require_completed: bool,
    ) -> Option<ExactManualToggleSuppression> {
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return None;
        };
        let source = local.source_token.as_deref()?;
        if local != shared
            || !self.exact_replay_scope_is_current(&local)
            || local.observed_external_prefix.is_none()
            || (require_completed && !self.exact_replay_scope_is_completed(&local))
            || !self
                .context_admission
                .as_ref()?
                .exact_replay_reset_provenance_is_current(source)
        {
            return None;
        }
        Some(local)
    }

    pub(super) fn completed_exact_replay_boundary_provenance(
        &self,
    ) -> Option<ExactManualToggleSuppression> {
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return None;
        };
        let source = local.source_token.as_deref()?;
        if local != shared
            || local.observed_external_prefix.is_none()
            || !self.exact_replay_scope_is_current(&local)
            || !self.exact_replay_scope_is_completed(&local)
            || !self
                .context_admission
                .as_ref()?
                .completed_exact_replay_boundary_is_current(
                    source,
                    self.context_token.as_ref()?,
                    local.epoch,
                    self.committed_tail.epoch,
                    local.original_suffix.chars().count() + local.replacement.chars().count(),
                )
        {
            return None;
        }
        Some(local)
    }

    pub(super) fn exact_replay_target_advances(
        &self,
        previous: &super::engine::SurroundingTextSnapshot,
        current: &super::engine::SurroundingTextSnapshot,
    ) -> bool {
        let Some(replay) = self
            .completed_exact_replay_boundary_provenance()
            .or_else(|| self.exact_replay_reset_provenance(false))
        else {
            return false;
        };
        let Some(external_prefix) = replay.observed_external_prefix.as_deref() else {
            return false;
        };
        let prefix = format!("{external_prefix}{}", replay.unchanged_prefix);
        let expected = format!("{prefix}{}", replay.replacement);
        let prefix_chars = prefix.chars().count();
        let Some(observed_replacement_chars) =
            (self.committed_tail.epoch.wrapping_sub(replay.epoch) as usize)
                .checked_sub(replay.original_suffix.chars().count())
        else {
            return false;
        };
        let is_target_surface = |surface: &super::engine::SurroundingTextSnapshot| {
            !surface.has_selection()
                && surface.text.chars().count() <= prefix_chars + observed_replacement_chars
                && surface.text.starts_with(&prefix)
                && expected.starts_with(&surface.text)
                && surface.cursor_pos as usize >= prefix_chars
                && surface.cursor_pos as usize <= surface.text.chars().count()
        };
        // Two actual adjacent observations can explain text overtaking its
        // caret, including while replacement keys are still arriving. Only
        // already observed presses may explain a surface. An unchanged body
        // or a backwards caret supplies no such proof. This recognizes only
        // inert progress, never a final receipt or range.
        is_target_surface(previous)
            && is_target_surface(current)
            && current.text.len() > previous.text.len()
            && current.text.starts_with(&previous.text)
            && current.cursor_pos >= previous.cursor_pos
    }

    pub(super) fn consume_exact_replay_reset_provenance(
        &mut self,
        scope: &ExactManualToggleSuppression,
    ) -> bool {
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if !self.owns_shared_context_state(&state)
            || state.active_path.as_deref() != Some(self.path.as_str())
            || self.committed_tail.autocorrect_suppression.as_ref()
                != Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
            || state.autocorrect_suppression.as_ref()
                != self.committed_tail.autocorrect_suppression.as_ref()
        {
            return false;
        }
        let mut spent = scope.clone();
        spent.source_token = None;
        let spent = AutocorrectSuppression::ExactReplay(spent);
        state.autocorrect_suppression = Some(spent.clone());
        self.committed_tail.autocorrect_suppression = Some(spent);
        self.client_context.native_replay_progress = None;
        advance_suppression_revision(&mut state);
        true
    }

    fn retire_completed_exact_replay(&mut self, scope: &ExactManualToggleSuppression) {
        self.client_context.native_replay_progress = None;
        if self.committed_tail.autocorrect_suppression.as_ref()
            == Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
        {
            self.committed_tail.autocorrect_suppression = None;
        }
        if let Ok(mut state) = self.shared.lock() {
            if self.owns_shared_context_state(&state)
                && state.active_path.as_deref() == Some(self.path.as_str())
                && scope.path == self.path
                && scope.owner_lease_identity == self.client_context.runtime_owner_lease_identity
                && state.autocorrect_suppression.as_ref()
                    == Some(&AutocorrectSuppression::ExactReplay(scope.clone()))
            {
                state.autocorrect_suppression = None;
                advance_suppression_revision(&mut state);
            }
        }
        self.rebuild_preedit_fast_from_tail();
        if !self.committed_tail.buffer.ends_with(char::is_whitespace) {
            self.arm_current_word_autocorrect_suppression();
        }
    }

    pub(super) fn exact_replay_quarantine_active(&self) -> bool {
        let (local, shared) = self.exact_replay_scope_pair();
        matches!((local, shared), (Some(ref local), Some(ref shared))
            if local == shared
                && (self.exact_replay_scope_is_current(local)
                    || self.exact_replay_scope_is_current_except_expiry(local)
                        && self.committed_tail.epoch.wrapping_sub(local.epoch)
                            == local.original_suffix.chars().count() as u64
                                + local.replacement.chars().count() as u64))
    }

    pub(super) fn exact_replay_contains_prior_snapshot(
        &self,
        snapshot: &super::engine::SurroundingTextSnapshot,
    ) -> bool {
        let Some(AutocorrectSuppression::ExactReplay(scope)) =
            self.committed_tail.autocorrect_suppression.as_ref()
        else {
            return false;
        };
        let deletes = scope.original_suffix.chars().count();
        let replacements = scope.replacement.chars().count();
        let distance = self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize;
        let complete_distance = deletes.saturating_add(replacements);
        if snapshot.has_selection()
            || distance > complete_distance
            || (distance < complete_distance && Instant::now() > scope.expires_at)
            || !self.exact_replay_scope_is_current_except_expiry(scope)
        {
            return false;
        }
        // Only already observed delete/replay progress can explain a delayed
        // surface. Future prefixes and foreign content cannot retain provenance.
        // This remains inert until a fresh exact client receipt arrives.
        let Some(relative_text) = scope
            .observed_external_prefix
            .as_deref()
            .map_or(Some(snapshot.text.as_str()), |prefix| {
                snapshot.text.strip_prefix(prefix)
            })
        else {
            return false;
        };
        let raw_chars = snapshot.text.chars().count();
        if snapshot.cursor_pos as usize != raw_chars {
            // Firefox can expose the last already observed replacement
            // character before advancing its caret. Keep only inert replay
            // provenance, never a word or an edit range. The character on the
            // right must belong to replacement, not original/external text.
            return distance > deletes
                && scope.observed_external_prefix.is_some()
                && snapshot.cursor_pos.checked_add(1).map(|n| n as usize) == Some(raw_chars)
                && relative_text
                    .strip_prefix(&scope.unchanged_prefix)
                    .is_some_and(|suffix| {
                        !suffix.is_empty()
                            && suffix.chars().count() <= distance - deletes
                            && scope.replacement.starts_with(suffix)
                    });
        }
        let relative_chars = relative_text.chars().count();
        let shortest_source = scope.original_tail.chars().count() - distance.min(deletes);
        relative_text.starts_with(&scope.unchanged_prefix)
            && ((relative_chars >= shortest_source
                && scope.original_tail.starts_with(relative_text))
                || (distance >= deletes
                    && relative_text
                        .strip_prefix(&scope.unchanged_prefix)
                        .is_some_and(|suffix| {
                            suffix.chars().count() <= distance - deletes
                                && scope.replacement.starts_with(suffix)
                        })))
    }

    pub(super) fn process_exact_replay_press(
        &mut self,
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> ExactReplayPress {
        let (local, shared) = self.exact_replay_scope_pair();
        let Some(scope) = local.clone().or(shared.clone()) else {
            return ExactReplayPress::Inactive;
        };
        if scope.held_boundary.is_some() {
            // The original Space was consumed. A later key belongs to the
            // caller; it cannot complete or revive this delayed output.
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Inactive;
        }
        if local.is_none()
            && shared.as_ref() == Some(&scope)
            && scope.path == self.path
            && scope
                .delivery_lease_identity
                .unwrap_or(scope.owner_lease_identity)
                == self.client_context.runtime_owner_lease_identity
            && scope.native_press_count
                == scope.original_suffix.chars().count() + scope.replacement.chars().count()
        {
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Inactive;
        }
        let delivery_only = local.is_none()
            && shared.as_ref() == Some(&scope)
            && self.context_admission_required
            && (self.context_owner.is_none()
                || (scope.source_token.is_none() && scope.observed_external_prefix.is_none()))
            && self.exact_replay_delivery_is_current(&scope);
        if (local.as_ref() != Some(&scope) || shared.as_ref() != Some(&scope)) && !delivery_only {
            self.trace_exact_replay_rejection(&scope, "scope_pair");
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Rejected;
        }

        let delete_chars = scope.original_suffix.chars().count();
        let distance = if delivery_only {
            scope.native_press_count
        } else {
            self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize
        };
        if !delivery_only && self.exact_replay_scope_is_completed(&scope) {
            self.retire_completed_exact_replay(&scope);
            return ExactReplayPress::Inactive;
        }
        if !delivery_only
            && (!self.exact_replay_scope_is_current(&scope) || scope.native_press_count != distance)
        {
            self.trace_exact_replay_rejection(&scope, "scope_current");
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Rejected;
        }

        if super::protocol::has_command_modifier(state) {
            self.trace_exact_replay_rejection(&scope, "command_modifier");
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Rejected;
        }

        let append = if distance < delete_chars {
            (keyval == super::protocol::KEY_BACKSPACE).then_some(None)
        } else {
            let inserted = distance - delete_chars;
            let expected = scope.replacement.chars().nth(inserted);
            (self.passthrough_visible_char(keyval, keycode) == expected)
                .then_some(expected)
                .flatten()
                .map(Some)
        };
        let Some(append) = append else {
            self.trace_exact_replay_rejection(&scope, "unexpected_key");
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Rejected;
        };
        if !delivery_only && append == Some(' ') && self.hold_exact_replay_boundary(&scope) {
            return ExactReplayPress::HeldBoundary;
        }
        if !delivery_only && !self.exact_replay_mirror_transition(&scope, append) {
            return ExactReplayPress::Rejected;
        }
        if !self.advance_exact_replay_delivery(&scope, !delivery_only) {
            self.revoke_exact_replay_scope(&scope);
            return ExactReplayPress::Rejected;
        }
        ExactReplayPress::Native
    }

    pub(super) fn revoke_exact_manual_toggle_autocorrect_suppression(
        &mut self,
        expected_epoch: u64,
        expected_path: &str,
    ) -> bool {
        if self.path != expected_path {
            return false;
        }
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        let matches = state.autocorrect_suppression.as_ref().is_some_and(|scope| {
            matches!(scope, AutocorrectSuppression::ExactReplay(identity) if
                identity.path == expected_path && identity.epoch == expected_epoch
            )
        });
        if !matches {
            return false;
        }
        state.autocorrect_suppression = None;
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression = None;
        true
    }

    pub(super) fn arm_current_word_autocorrect_suppression(&mut self) -> bool {
        self.arm_current_word_suppression_for(self.current_open_token_chars())
    }

    fn arm_current_word_suppression_for(&mut self, open_token_chars: usize) -> bool {
        if open_token_chars == 0 {
            self.retire_current_word_autocorrect_suppression();
            return false;
        }
        let suppression = AutocorrectSuppression::CurrentWord(CurrentWordSuppression {
            incarnation: super::engine::next_input_identity(),
            owner_lease_identity: self.client_context.runtime_owner_lease_identity,
            open_token_chars,
        });
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if state.active_path.as_deref() != Some(self.path.as_str()) {
            return false;
        }
        state.autocorrect_suppression = Some(suppression.clone());
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression = Some(suppression);
        true
    }

    pub(super) fn arm_legacy_replay_autocorrect_suppression(&mut self) -> bool {
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if state.active_path.as_deref() != Some(self.path.as_str()) {
            return false;
        }
        state.autocorrect_suppression = Some(AutocorrectSuppression::LegacyReplayV1);
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression = Some(AutocorrectSuppression::LegacyReplayV1);
        true
    }

    pub(super) fn arm_local_legacy_replay_autocorrect_suppression(&mut self) {
        self.committed_tail.autocorrect_suppression = Some(AutocorrectSuppression::LegacyReplayV1);
        if let Ok(mut state) = self.shared.lock() {
            if state.active_path.as_deref() == Some(self.path.as_str()) {
                advance_suppression_revision(&mut state);
            }
        }
    }

    pub(super) fn refresh_current_word_autocorrect_suppression(&mut self) {
        let open_token_chars = self.current_open_token_chars();
        if open_token_chars == 0 {
            self.retire_current_word_autocorrect_suppression();
            return;
        }
        let Some(AutocorrectSuppression::CurrentWord(mut local)) =
            self.committed_tail.autocorrect_suppression.clone()
        else {
            return;
        };
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if state.autocorrect_suppression.as_ref()
            != Some(&AutocorrectSuppression::CurrentWord(local))
        {
            self.committed_tail.autocorrect_suppression = None;
            return;
        }
        if local.owner_lease_identity != self.client_context.runtime_owner_lease_identity {
            self.committed_tail.autocorrect_suppression = None;
            return;
        }
        if local.open_token_chars != open_token_chars {
            local.open_token_chars = open_token_chars;
            let suppression = AutocorrectSuppression::CurrentWord(local);
            state.autocorrect_suppression = Some(suppression.clone());
            advance_suppression_revision(&mut state);
            self.committed_tail.autocorrect_suppression = Some(suppression);
        }
    }

    pub(super) fn backspace_current_word_autocorrect_suppression(&mut self) {
        let Some(AutocorrectSuppression::CurrentWord(mut local)) =
            self.committed_tail.autocorrect_suppression.clone()
        else {
            return;
        };
        if local.open_token_chars <= 1 {
            self.retire_current_word_autocorrect_suppression();
            return;
        }
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if state.autocorrect_suppression.as_ref()
            != Some(&AutocorrectSuppression::CurrentWord(local))
            || local.owner_lease_identity != self.client_context.runtime_owner_lease_identity
        {
            self.committed_tail.autocorrect_suppression = None;
            return;
        }
        local.open_token_chars -= 1;
        let suppression = AutocorrectSuppression::CurrentWord(local);
        state.autocorrect_suppression = Some(suppression.clone());
        advance_suppression_revision(&mut state);
        self.committed_tail.autocorrect_suppression = Some(suppression);
    }

    pub(super) fn retire_current_word_autocorrect_suppression(&mut self) {
        if !matches!(
            self.committed_tail.autocorrect_suppression.as_ref(),
            Some(AutocorrectSuppression::CurrentWord(_))
        ) {
            return;
        }
        let local = self
            .committed_tail
            .autocorrect_suppression
            .take()
            .expect("CurrentWord checked above");
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if state.autocorrect_suppression.as_ref() == Some(&local) {
            state.autocorrect_suppression = None;
            advance_suppression_revision(&mut state);
        }
    }

    fn current_open_token_chars(&self) -> usize {
        if !self.composition.preedit_fast.has_open_token() {
            return 0;
        }
        super::preedit::uncapped_open_token_chars(&self.committed_tail.buffer)
    }

    pub(super) fn close_committed_tail_field(&mut self) {
        self.revoke_pending_fresh_manual_source();
        self.client_context.native_replay_progress = None;
        if let Some(scope) = self.context_word_scope.as_mut() {
            scope.forget_observed_first_word();
        }
        self.committed_tail.pending_completion_learning = None;
        self.client_context.managed_word_start = None;
        self.committed_tail.buffer.clear();
        self.composition.preedit_fast.reset();
        let local_suppression = self.committed_tail.autocorrect_suppression.take();
        self.composition.word_input_mode = None;
        self.committed_tail.last_input_at = None;
        self.committed_tail.last_commit_at = None;
        self.committed_tail.observed_boundary_source = None;
        self.committed_tail.recent_replace = None;
        self.layout_gesture.pending_manual_toggle = false;
        self.layout_gesture.pending_manual_refresh_at = None;
        self.committed_tail.pending_visible_postcondition = None;
        self.committed_tail.epoch = self.committed_tail.epoch.wrapping_add(1);
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&state) {
            return;
        }
        record_pending_ime_auto_undo_lifecycle(self, &state, "clear", "close_committed_tail_field");
        state.handoff_tail_buffer.clear();
        state.handoff_tail_epoch = self.committed_tail.epoch;
        state.handoff_focus_receipt = None;
        let active_owner = state.active_path.as_deref() == Some(self.path.as_str());
        let cleared_shared = active_owner
            && (local_suppression.is_none()
                || state.autocorrect_suppression.as_ref() == local_suppression.as_ref())
            && state.autocorrect_suppression.take().is_some();
        if cleared_shared || active_owner && local_suppression.is_some() {
            advance_suppression_revision(&mut state);
        }
        state.preserve_active_path_until = None;
        state.exact_manual_toggle_handoff_epoch = None;
        state.exact_manual_toggle_handoff_path = None;
        state.pending_auto_undo = None;
        state.pending_auto_undo_retry = None;
        state.shift_gesture_handoff = None;
    }

    pub(crate) fn quarantine_visible_postcondition_mismatch(&mut self) {
        let shared = self.shared.clone();
        self.composition.buffer.clear();
        self.composition.cursor = 0;
        self.composition.legacy_word_preedit_active = false;
        self.committed_tail.buffer.clear();
        self.composition.preedit_fast.reset();
        self.clear_preedit_completion_state();
        self.composition.word_input_mode = None;
        self.committed_tail.last_input_at = None;
        self.committed_tail.recent_replace = None;
        self.layout_gesture.pending_manual_toggle = false;
        self.layout_gesture.pending_manual_refresh_at = None;
        let local_suppression = self.committed_tail.autocorrect_suppression.take();
        self.committed_tail.epoch = self.committed_tail.epoch.wrapping_add(1);
        if let Ok(mut state) = shared.lock() {
            if !self.owns_shared_context_state(&state) {
                return;
            }
            record_pending_ime_auto_undo_lifecycle(
                self,
                &state,
                "clear",
                "visible_postcondition_mismatch",
            );
            state.handoff_tail_buffer.clear();
            state.handoff_tail_epoch = self.committed_tail.epoch;
            state.handoff_focus_receipt = None;
            let active_owner = state.active_path.as_deref() == Some(self.path.as_str());
            let cleared_shared = active_owner
                && (local_suppression.is_none()
                    || state.autocorrect_suppression.as_ref() == local_suppression.as_ref())
                && state.autocorrect_suppression.take().is_some();
            if cleared_shared || active_owner && local_suppression.is_some() {
                advance_suppression_revision(&mut state);
            }
            state.preserve_active_path_until = None;
            state.exact_manual_toggle_handoff_epoch = None;
            state.exact_manual_toggle_handoff_path = None;
            state.pending_auto_undo = None;
            state.pending_auto_undo_retry = None;
            state.shift_gesture_handoff = None;
        };
    }

    pub(super) fn refresh_empty_tail_from_handoff(&mut self) {
        if !self.committed_tail.buffer.is_empty() {
            return;
        }
        let Ok(state) = self.shared.lock() else {
            return;
        };
        if state.handoff_tail_buffer.is_empty() {
            return;
        }
        self.committed_tail
            .buffer
            .clone_from(&state.handoff_tail_buffer);
        self.committed_tail.epoch = state.handoff_tail_epoch;
        drop(state);
        self.rebuild_preedit_fast_from_tail();
    }

    pub(super) fn clear_autocorrect_suppression_handoff(&mut self) {
        self.client_context.native_replay_progress = None;
        let local_suppression = self.committed_tail.autocorrect_suppression.take();
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&state) {
            return;
        }
        let active_owner = state.active_path.as_deref() == Some(self.path.as_str());
        let cleared_shared = active_owner
            && (local_suppression.is_none()
                || state.autocorrect_suppression.as_ref() == local_suppression.as_ref())
            && state.autocorrect_suppression.take().is_some();
        if cleared_shared || active_owner && local_suppression.is_some() {
            advance_suppression_revision(&mut state);
        }
    }

    pub(super) fn publish_active_path_preserve_handoff(&self, until: Instant) {
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        state.preserve_active_path_until = Some(until);
        advance_suppression_revision(&mut state);
    }

    pub(super) fn shared_active_path_preserved(&self) -> bool {
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        let Some(until) = state.preserve_active_path_until else {
            return false;
        };
        if Instant::now() <= until {
            return true;
        }
        state.preserve_active_path_until = None;
        state.exact_manual_toggle_handoff_epoch = None;
        state.exact_manual_toggle_handoff_path = None;
        state.shift_gesture_handoff = None;
        advance_suppression_revision(&mut state);
        false
    }

    pub(super) fn publish_shift_gesture_handoff(&self) {
        let Ok(mut state) = self.shared.lock() else {
            return;
        };
        let now = Instant::now();
        let lease_is_live = state
            .preserve_active_path_until
            .is_some_and(|until| now <= until);
        if !lease_is_live || state.pending_auto_undo.is_none() {
            state.shift_gesture_handoff = None;
            return;
        }
        if state.active_path.as_deref() != Some(self.path.as_str()) {
            return;
        }
        state.shift_gesture_handoff = Some(ShiftGestureHandoff {
            source_path: self.path.clone(),
            shift_active: self.layout_gesture.shift_active,
            shift_pressed_at: self.layout_gesture.shift_pressed_at,
            shift_used_as_modifier: self.layout_gesture.shift_used_as_modifier,
            last_shift_release_at: self.layout_gesture.last_shift_release_at,
            space_pressed: self.layout_gesture.space_pressed,
            space_cancelled: self.layout_gesture.space_cancelled,
            last_space_release_at: self.layout_gesture.last_space_release_at,
        });
        super::trace::record(format!(
            r#"{{"kind":"ibus_shift_gesture_handoff","stage":"publish","source":"{}","shift_active":{},"used_as_modifier":{}}}"#,
            self.path, self.layout_gesture.shift_active, self.layout_gesture.shift_used_as_modifier,
        ));
    }

    pub(super) fn consume_shift_gesture_handoff(&mut self) {
        let handoff = {
            let Ok(mut state) = self.shared.lock() else {
                return;
            };
            let now = Instant::now();
            let lease_is_live = state
                .preserve_active_path_until
                .is_some_and(|until| now <= until);
            if !lease_is_live || state.pending_auto_undo.is_none() {
                state.shift_gesture_handoff = None;
                return;
            }
            if state.active_path.as_deref() != Some(self.path.as_str()) {
                return;
            }
            let Some(gesture) = state.shift_gesture_handoff.as_ref() else {
                return;
            };
            if gesture.source_path == self.path {
                return;
            }
            state.shift_gesture_handoff.take()
        };
        let Some(handoff) = handoff else {
            return;
        };
        let source_path = handoff.source_path.clone();
        self.layout_gesture.shift_active = handoff.shift_active;
        self.layout_gesture.shift_pressed_at = handoff.shift_pressed_at;
        self.layout_gesture.shift_used_as_modifier = handoff.shift_used_as_modifier;
        self.layout_gesture.last_shift_release_at = handoff.last_shift_release_at;
        self.layout_gesture.space_pressed = handoff.space_pressed;
        self.layout_gesture.space_cancelled = handoff.space_cancelled;
        self.layout_gesture.last_space_release_at = handoff.last_space_release_at;
        super::trace::record(format!(
            r#"{{"kind":"ibus_shift_gesture_handoff","stage":"consume","source":"{}","target":"{}","shift_active":{},"used_as_modifier":{}}}"#,
            source_path,
            self.path,
            self.layout_gesture.shift_active,
            self.layout_gesture.shift_used_as_modifier,
        ));
    }
}

pub(crate) fn surrounding_snapshot_match(
    snapshot: Option<&super::engine::SurroundingTextSnapshot>,
    expected_suffix: &str,
) -> SurroundingSnapshotMatch {
    let Some(snapshot) = snapshot else {
        return SurroundingSnapshotMatch::Missing;
    };
    if snapshot.has_selection() {
        return SurroundingSnapshotMatch::Missing;
    }
    if snapshot
        .suffix_before_cursor(expected_suffix.chars().count())
        .as_deref()
        == Some(expected_suffix)
    {
        return SurroundingSnapshotMatch::Exact;
    }

    let without_boundary = expected_suffix.trim_end_matches(char::is_whitespace);
    if without_boundary.len() == expected_suffix.len() || without_boundary.is_empty() {
        return SurroundingSnapshotMatch::Missing;
    }
    if snapshot
        .suffix_before_cursor(without_boundary.chars().count())
        .as_deref()
        == Some(without_boundary)
    {
        SurroundingSnapshotMatch::TrailingBoundaryElided
    } else {
        SurroundingSnapshotMatch::Missing
    }
}

fn pending_ime_auto_undo_snapshot_match(
    snapshot: Option<&super::engine::SurroundingTextSnapshot>,
    pending: &PendingImeAutoUndo,
) -> SurroundingSnapshotMatch {
    // A split has inserted one more character than its source. Its stale
    // precondition cannot locate the start of the resulting pair. Keep the
    // existing retry until a client reporting surrounding text sees the pair.
    if let Some(split) = pending.split_forward_action.as_ref() {
        let Some(actual) = snapshot else {
            return if matches!(split.site, SplitSite::WithoutSnapshot)
                && pending.atomic_submission_proven
            {
                SurroundingSnapshotMatch::AtomicSubmission
            } else {
                SurroundingSnapshotMatch::Missing
            };
        };
        if !split.site.admits(actual, &pending.replacement) {
            return SurroundingSnapshotMatch::Missing;
        }
        // A matching suffix inside an unrelated token is not this pair.
        // Match the word reader's boundary, including combining characters.
        let start = actual.cursor_pos as usize - pending.replacement.chars().count();
        if start > 0
            && !actual
                .text
                .chars()
                .nth(start - 1)
                .is_some_and(char::is_whitespace)
        {
            return SurroundingSnapshotMatch::Missing;
        }
        return SurroundingSnapshotMatch::Exact;
    }
    if pending.atomic_submission_proven {
        return SurroundingSnapshotMatch::AtomicSubmission;
    }
    let replacement = surrounding_snapshot_match(snapshot, &pending.replacement);
    if replacement != SurroundingSnapshotMatch::Missing {
        return replacement;
    }
    if matches!(
        surrounding_snapshot_match(snapshot, &pending.original),
        SurroundingSnapshotMatch::Exact | SurroundingSnapshotMatch::TrailingBoundaryElided
    ) {
        SurroundingSnapshotMatch::CausalPrecondition
    } else {
        SurroundingSnapshotMatch::Missing
    }
}

pub(crate) fn pending_ime_auto_undo_invalid_reason(
    engine: &LayIbusEngine,
    pending: &PendingImeAutoUndo,
) -> Option<&'static str> {
    if pending.recorded_at.elapsed() > IME_AUTO_UNDO_MAX_AGE {
        return Some("expired");
    }
    if pending
        .kde_repeat
        .as_ref()
        .is_some_and(|receipt| !receipt.is_current(engine))
        || pending
            .gnome_repeat
            .as_ref()
            .is_some_and(|receipt| !receipt.is_current(engine))
    {
        return Some("changed_correction_field");
    }
    if pending.visible_tail != engine.committed_tail.buffer {
        return Some("visible_tail_changed");
    }
    if !pending.visible_tail.ends_with(&pending.replacement) {
        return Some("replacement_not_tail_suffix");
    }
    None
}

fn record_pending_ime_auto_undo_lifecycle(
    engine: &LayIbusEngine,
    state: &SharedState,
    stage: &'static str,
    reason: &'static str,
) {
    let (pending_tail_chars, replacement_chars) = state
        .pending_auto_undo
        .as_ref()
        .map(|pending| {
            (
                pending.visible_tail.chars().count(),
                pending.replacement.chars().count(),
            )
        })
        .unwrap_or_default();
    super::trace::record_auto_undo_lifecycle(
        stage,
        reason,
        &engine.path,
        state.active_path.as_deref() == Some(engine.path.as_str()),
        state.pending_auto_undo.is_some(),
        state.pending_auto_undo_retry.is_some(),
        engine.committed_tail.buffer.chars().count(),
        pending_tail_chars,
        replacement_chars,
        engine
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.text.chars().count()),
    );
}

fn record_detached_ime_auto_undo_lifecycle(
    engine: &LayIbusEngine,
    state: &SharedState,
    pending: &PendingImeAutoUndo,
    stage: &'static str,
    reason: &'static str,
) {
    super::trace::record_auto_undo_lifecycle(
        stage,
        reason,
        &engine.path,
        state.active_path.as_deref() == Some(engine.path.as_str()),
        true,
        state.pending_auto_undo_retry.is_some(),
        engine.committed_tail.buffer.chars().count(),
        pending.visible_tail.chars().count(),
        pending.replacement.chars().count(),
        engine
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.text.chars().count()),
    );
}

pub(crate) fn record_causal_outcome(
    outcome: &str,
    pending: &super::engine::PendingVisiblePostcondition,
    observed_epoch: u64,
) {
    super::trace::record(format!(
        r#"{{"kind":"ibus_causal_outcome","outcome":"{outcome}","source":"{}","snapshot_epoch":{},"observed_epoch":{},"tail_hash":"{:016x}"}}"#,
        pending.snapshot.source.source_id(),
        pending.snapshot.revision,
        observed_epoch,
        pending.snapshot.visible_tail_hash,
    ));
}

fn visible_completion_suffix(suffix: Option<String>) -> String {
    suffix.filter(|suffix| suffix != "*").unwrap_or_default()
}

fn last_tail_token(tail: &str) -> String {
    last_tail_token_range(tail)
        .map(|(start, end)| tail[start..end].to_string())
        .unwrap_or_default()
}

fn last_tail_token_range(tail: &str) -> Option<(usize, usize)> {
    let end = tail
        .char_indices()
        .rev()
        .find_map(|(idx, ch)| (!ch.is_whitespace()).then_some(idx + ch.len_utf8()))?;
    let start = tail[..end]
        .char_indices()
        .rev()
        .find_map(|(idx, ch)| ch.is_whitespace().then_some(idx + ch.len_utf8()))
        .unwrap_or(0);
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::{last_tail_token_range, LayIbusEngine};
    use crate::context_admission::{EngineOwner, EnginePath, OwnerGeneration};
    use crate::engine::{
        ManualToggleAuthority, PendingSystemOutcomeFeedback, SurroundingTextSnapshot,
        SystemOutcomeKind, WordInputMode,
    };
    use crate::protocol::{AutocorrectSuppression, CurrentWordSuppression};
    use lay::config::LayConfig;
    use lay::text_edit::{
        decide_text_transition, LatentTextTransitionCandidate, TextTransitionDecision,
        TextTransitionIntent, TextTransitionRejection, VisibleFieldState, VisibleTailSnapshot,
        VisibleTailSource,
    };
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn native_restoration_origin(prefix: &str) -> LayIbusEngine {
        let config = LayConfig {
            text_backend: "ime".into(),
            nanda_precognition: false,
            nanda_autocorrect: true,
            ..LayConfig::default()
        };
        let mut engine = LayIbusEngine::new(
            "/test/native-restoration".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            config,
        );
        engine.set_content_type_state(10, 0);
        engine.client_context.cursor_cell_width = 8;
        assert!(engine.bind_focus_path());
        assert!(!engine.client_context.surrounding_text_supported);
        assert!(engine.uses_native_terminal_input());
        engine.committed_tail.buffer = format!("{prefix}криптой");
        engine.rebuild_preedit_fast_from_tail();
        engine
    }

    fn native_restoration_request() -> crate::state::CommittedTailReplaceRequest {
        crate::state::CommittedTailReplaceRequest::ime_autocorrect(7, "криптон ".into())
            .with_outcome_feedback(PendingSystemOutcomeFeedback {
                original: "криптой".into(),
                replacement: "криптон ".into(),
                source: VisibleTailSource::ImeCommittedTail,
                kind: SystemOutcomeKind::Correction,
            })
    }

    fn emit_native_restoration_origin(engine: &mut LayIbusEngine) {
        use crate::output::{EngineOutput, TestEngineOutput};
        let mut correction_output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(zbus::block_on(engine.replace_committed_tail(
            &mut EngineOutput::test(&mut correction_output),
            native_restoration_request(),
        ))
        .expect("authorized terminal correction emission"));
        assert_eq!(
            correction_output.committed_texts,
            ["\u{7f}".repeat(7) + "криптон "]
        );
        assert!(correction_output.surrounding_deletes.is_empty());
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        assert!(
            engine.committed_tail.pending_completion_learning.is_some(),
            "native correction origin lost before manual editing"
        );
        assert!(engine.client_context.surrounding_text_snapshot.is_none());
        super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| assert!(feedback.borrow().is_empty()));
    }

    fn restore_native_word(
        engine: &mut LayIbusEngine,
        output: &mut crate::output::EngineOutput<'_, '_>,
    ) {
        for _ in 0..2 {
            assert!(!zbus::block_on(engine.process_key_event_with_output(
                output,
                crate::protocol::KEY_BACKSPACE,
                14,
                0,
            ))
            .expect("native Backspace observation"));
        }
        assert!(
            !zbus::block_on(engine.process_key_event_with_output(output, 0x06ca, 16, 0,))
                .expect("native restoration character")
        );
        assert!(
            engine.committed_tail.buffer.ends_with("криптой"),
            "actual native edit must reach the original word"
        );
    }

    #[test]
    fn native_terminal_restoration_retains_user_intent_without_a_client_snapshot() {
        use crate::output::{EngineOutput, TestEngineOutput};
        for prefix in ["плачу ", ""] {
            super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| feedback.borrow_mut().clear());
            let mut engine = native_restoration_origin(prefix);
            emit_native_restoration_origin(&mut engine);
            let mut recorded = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let mut output = EngineOutput::test(&mut recorded);
            restore_native_word(&mut engine, &mut output);
            assert_eq!(engine.committed_tail.buffer, format!("{prefix}криптой"));
            super::NATIVE_RESTORATION_FEEDBACK
                .with(|feedback| assert!(feedback.borrow().is_empty()));
            assert!(!zbus::block_on(engine.process_key_event_with_output(
                &mut output,
                crate::protocol::KEY_SPACE,
                57,
                0,
            ))
            .expect("native restored boundary"));
            assert_eq!(engine.committed_tail.buffer, format!("{prefix}криптой "));
            assert!(recorded.committed_texts.is_empty());
            assert!(recorded.surrounding_deletes.is_empty());
            assert!(!engine.take_manual_toggle_autocorrect_suppression());
            assert!(!engine.preserve_manual_autocorrection_restoration());
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| {
                assert_eq!(
                    *feedback.borrow(),
                    [("криптой".to_string(), "криптон".to_string())],
                )
            });
        }
    }

    #[test]
    fn native_restoration_requires_actual_successful_legacy_correction_emission() {
        use crate::output::{EngineOutput, TestEngineOutput};
        for variant in 0..6 {
            super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| feedback.borrow_mut().clear());
            let mut engine = native_restoration_origin("плачу ");
            let mut output = TestEngineOutput {
                legacy_transport: variant != 0,
                fail_commit: variant == 1,
                ..Default::default()
            };
            let mut request = native_restoration_request();
            match variant {
                2 => engine.client_context.cursor_cell_width = 0,
                3 => engine.atomic.speculation = true,
                4 => {
                    request = crate::state::CommittedTailReplaceRequest::ime_manual_toggle(
                        7,
                        "криптон ".into(),
                        false,
                    )
                }
                5 => engine.set_content_type_state(10, 2112),
                _ => {}
            }
            let _ = zbus::block_on(
                engine.replace_committed_tail(&mut EngineOutput::test(&mut output), request),
            );
            assert!(
                engine.committed_tail.pending_completion_learning.is_none(),
                "variant={variant}"
            );
            super::NATIVE_RESTORATION_FEEDBACK
                .with(|feedback| assert!(feedback.borrow().is_empty()));
        }
    }

    #[test]
    fn native_restoration_rejects_interrupted_or_mirror_only_edits() {
        use crate::output::{EngineOutput, TestEngineOutput};
        use crate::protocol::{KEY_BACKSPACE, KEY_LEFT, KEY_SPACE};
        for variant in 0..13 {
            super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| feedback.borrow_mut().clear());
            let mut engine = native_restoration_origin("плачу ");
            emit_native_restoration_origin(&mut engine);
            let mut recorded = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let mut output = EngineOutput::test(&mut recorded);
            restore_native_word(&mut engine, &mut output);
            match variant {
                0 => {
                    zbus::block_on(engine.process_key_event_with_output(
                        &mut output,
                        KEY_LEFT,
                        105,
                        0,
                    ))
                    .unwrap();
                }
                1 => {
                    zbus::block_on(engine.process_key_event_with_output(
                        &mut output,
                        'v' as u32,
                        47,
                        4,
                    ))
                    .unwrap();
                }
                2 => engine.set_content_type_state(10, 2112),
                3 => {
                    engine.set_content_type_state(0, 0);
                    engine.set_content_type_state(10, 0);
                }
                4 => {
                    engine.set_client_capabilities(1 << 5);
                    engine.set_client_capabilities(0);
                }
                5 => engine.client_context.runtime_owner_lease_identity += 1,
                6 => {
                    engine
                        .committed_tail
                        .pending_completion_learning
                        .as_mut()
                        .unwrap()
                        .autocorrection
                        .as_mut()
                        .unwrap()
                        .started_at = Instant::now() - Duration::from_secs(31)
                }
                7 => {
                    engine.committed_tail.buffer = "плачу иной".into();
                    engine.prepare_native_restoration_key(KEY_SPACE, 57, 0, true);
                }
                8 => engine.atomic.speculation = true,
                9 => engine.atomic.active = true,
                10 => {
                    for _ in 0..8 {
                        zbus::block_on(engine.process_key_event_with_output(
                            &mut output,
                            KEY_BACKSPACE,
                            14,
                            0,
                        ))
                        .unwrap();
                    }
                }
                11 => engine.close_committed_tail_field(),
                12 => {
                    engine
                        .committed_tail
                        .pending_completion_learning
                        .as_mut()
                        .unwrap()
                        .autocorrection
                        .as_mut()
                        .unwrap()
                        .native_edit
                        .as_mut()
                        .unwrap()
                        .letter_observed = false;
                }
                _ => unreachable!(),
            }
            // Even restoring the mirror after the interruption cannot revive intent.
            engine.committed_tail.buffer = "плачу криптой".into();
            engine.rebuild_preedit_fast_from_tail();
            engine.prepare_native_restoration_key(KEY_SPACE, 57, 0, true);
            assert!(
                !engine.preserve_manual_autocorrection_restoration(),
                "variant={variant}"
            );
            super::NATIVE_RESTORATION_FEEDBACK
                .with(|feedback| assert!(feedback.borrow().is_empty(), "variant={variant}"));
        }
    }

    #[test]
    fn native_restoration_does_not_learn_from_generic_tail_retyping() {
        for native_backspace in [false, true] {
            super::NATIVE_RESTORATION_FEEDBACK.with(|feedback| feedback.borrow_mut().clear());
            let mut engine = native_restoration_origin("плачу ");
            emit_native_restoration_origin(&mut engine);
            if native_backspace {
                let mut recorded = crate::output::TestEngineOutput {
                    legacy_transport: true,
                    ..Default::default()
                };
                for _ in 0..2 {
                    zbus::block_on(engine.process_key_event_with_output(
                        &mut crate::output::EngineOutput::test(&mut recorded),
                        crate::protocol::KEY_BACKSPACE,
                        14,
                        0,
                    ))
                    .unwrap();
                }
                engine.push_tail_char('й');
            } else {
                engine.committed_tail.buffer = "плачу криптой".into();
                engine.rebuild_preedit_fast_from_tail();
            }
            assert!(!engine.preserve_manual_autocorrection_restoration());
            super::NATIVE_RESTORATION_FEEDBACK
                .with(|feedback| assert!(feedback.borrow().is_empty()));
        }
    }

    #[test]
    fn observed_autocorrection_keeps_a_manual_restoration_trajectory() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.set_content_type_state(0, 0);
        engine.committed_tail.buffer = "Хунту ".to_string();
        engine.record_observed_system_outcome(Some(&PendingSystemOutcomeFeedback {
            original: "Хунлу ".to_string(),
            replacement: "Хунту ".to_string(),
            source: VisibleTailSource::ImeCommittedTail,
            kind: SystemOutcomeKind::Correction,
        }));

        engine.begin_pending_ime_completion_edit_before_backspace();
        assert!(engine
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .is_some_and(|pending| pending.editing));
    }

    fn restoration_engine() -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.set_content_type_state(0, 0);
        assert!(engine.bind_focus_path());
        engine.committed_tail.buffer = "ООО Хунту ".into();
        engine.record_observed_system_outcome(Some(&PendingSystemOutcomeFeedback {
            original: "Хунлу".into(),
            replacement: "Хунту ".into(),
            source: VisibleTailSource::ImeCommittedTail,
            kind: SystemOutcomeKind::Correction,
        }));
        for _ in 0..3 {
            engine.begin_pending_ime_completion_edit_before_backspace();
            engine.backspace_committed_tail_only();
        }
        engine.push_tail_char('л');
        engine.push_tail_char('у');
        assert_eq!(engine.committed_tail.buffer, "ООО Хунлу");
        engine.atomic.speculation = true;
        engine
    }

    #[test]
    fn manual_restoration_suppresses_next_correction_and_records_one_deferred_vote() {
        let mut engine = restoration_engine();
        assert!(engine.preserve_manual_autocorrection_restoration());
        assert!(!engine.preserve_manual_autocorrection_restoration());
        assert!(engine.atomic.deferred_learning_actions.is_empty());
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "ООО Хунлу".into(),
            9,
            9,
        )));
        assert!(engine.committed_tail.pending_completion_learning.is_none());
        assert_eq!(engine.atomic.deferred_learning_actions.len(), 1);
        let super::super::engine::DeferredLearningAction::RevertedSystemApply {
            original,
            rejected,
            transition,
            restoration_observed,
        } = &engine.atomic.deferred_learning_actions[0];
        assert_eq!(original, "Хунлу");
        assert_eq!(rejected, "Хунту");
        assert!(*restoration_observed);
        assert_eq!(
            *transition,
            lay::typing_cpu::ObservedSystemTransition::Correction
        );
        assert!(engine.take_manual_toggle_autocorrect_suppression());
        assert!(!engine.take_manual_toggle_autocorrect_suppression());
    }

    #[test]
    fn manual_restoration_waits_for_real_target_without_active_preedit_or_selection() {
        for variant in 0..4 {
            let mut engine = restoration_engine();
            assert!(engine.preserve_manual_autocorrection_restoration());
            match variant {
                0 => engine.observe_external_surrounding_text(None),
                1 => engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                    "ООО Хунту".into(),
                    9,
                    9,
                ))),
                2 => {
                    engine.composition.buffer = "Хунлу".into();
                    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                        "ООО Хунлу".into(),
                        9,
                        9,
                    )));
                }
                _ => engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                    "ООО Хунлу".into(),
                    9,
                    4,
                ))),
            }
            assert!(
                engine.atomic.deferred_learning_actions.is_empty(),
                "variant {variant}"
            );
        }
    }

    #[test]
    fn manual_restoration_survives_boundary_until_exact_client_confirmation() {
        let mut engine = restoration_engine();
        assert!(engine.preserve_manual_autocorrection_restoration());
        engine.push_tail_char(' ');
        assert!(engine.atomic.deferred_learning_actions.is_empty());
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "ООО Хунлу ".into(),
            10,
            10,
        )));
        assert_eq!(engine.atomic.deferred_learning_actions.len(), 1);
    }

    #[test]
    fn manual_restoration_never_learns_changed_context_expired_owner_or_private_text() {
        for variant in 0..5 {
            let mut engine = restoration_engine();
            match variant {
                0 => engine.committed_tail.buffer = "другой Хунлу".into(),
                1 => engine.client_context.runtime_owner_lease_identity += 1,
                2 => {
                    let pending = engine
                        .committed_tail
                        .pending_completion_learning
                        .as_mut()
                        .unwrap()
                        .autocorrection
                        .as_mut()
                        .unwrap();
                    pending.started_at = Instant::now() - Duration::from_secs(31);
                }
                3 => engine.set_content_type_state(0, 2112),
                _ => engine.reset_for_ibus_focus_change(),
            }
            assert!(
                !engine.preserve_manual_autocorrection_restoration(),
                "variant {variant}"
            );
            assert!(
                engine.atomic.deferred_learning_actions.is_empty(),
                "variant {variant}"
            );
        }
    }

    #[test]
    fn committed_tail_range_keeps_separator_outside_token() {
        let tail = "file проверка ";
        let (start, end) = last_tail_token_range(tail).expect("last token");
        assert_eq!(&tail[start..end], "проверка");
        assert_eq!(lay::word_reader::trailing_whitespace_char_count(tail), 1);
    }

    #[test]
    fn visible_postcondition_is_consumed_only_for_same_epoch() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "проверка ".to_string();
        engine.publish_tail_handoff();
        let epoch = engine.committed_tail.epoch;
        engine.arm_visible_postcondition(Instant::now());
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("проверка ".to_string(), 9, 9),
        );

        engine.observe_visible_postcondition();

        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        assert_eq!(engine.committed_tail.buffer, "проверка ");
        assert_eq!(engine.committed_tail.epoch, epoch);
        let state = shared.lock().expect("lay ime state poisoned");
        assert_eq!(state.handoff_tail_buffer, "проверка ");
        assert_eq!(state.handoff_tail_epoch, epoch);
    }

    #[test]
    fn visible_postcondition_accepts_a_client_elided_trailing_boundary() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared,
            true,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "собака ".to_string();
        engine.publish_tail_handoff();
        engine.arm_visible_postcondition(Instant::now());
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("собака".to_string(), 6, 6),
        );

        engine.observe_visible_postcondition();

        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        assert_eq!(engine.committed_tail.buffer, "собака ");
    }

    #[test]
    fn layout_sync_waits_for_the_committed_text_postcondition() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        // The output plan captured SurroundingText authority before dispatch;
        // a transient capability update cannot erase that causal receipt.
        engine.client_context.surrounding_text_supported = false;
        engine.committed_tail.buffer = "собака ".to_string();
        engine.publish_tail_handoff();
        engine.arm_visible_postcondition_from_surrounding_dispatch(
            Instant::now(),
            None,
            Some("собака ".to_string()),
        );

        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("cj,frf".to_string(), 6, 6),
        );
        engine.observe_visible_postcondition();
        assert!(!engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("собака".to_string(), 6, 6),
        );
        engine.observe_visible_postcondition();
        assert!(engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }

    #[test]
    fn exact_postcommit_reset_keeps_one_pending_receipt_until_final_snapshot() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.client_context.surrounding_text_supported = true;
        engine.client_context.exact_surrounding_refresh_available = true;
        engine.committed_tail.buffer = "lay мир ".to_string();
        engine.publish_tail_handoff();
        let dispatched_epoch = engine.committed_tail.epoch;
        engine.arm_exact_visible_postcondition_from_surrounding_dispatch(
            Instant::now(),
            None,
            Some("мир ".to_string()),
            SurroundingTextSnapshot::new("lay мир ".to_string(), 8, 8),
        );

        engine.reset_for_ibus_soft_reset();
        assert_eq!(engine.committed_tail.epoch, dispatched_epoch);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("lay ".to_string(), 4, 4));
        engine.observe_visible_postcondition();
        assert!(!engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("lay мир ".to_string(), 8, 8));
        engine.observe_visible_postcondition();
        assert!(engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }

    #[test]
    fn exact_postcondition_rejects_the_transient_appended_replacement() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "привет".to_string();
        engine.publish_tail_handoff();
        engine.arm_exact_visible_postcondition_from_surrounding_dispatch(
            Instant::now(),
            None,
            Some("привет".to_string()),
            super::super::engine::SurroundingTextSnapshot::new("привет".to_string(), 6, 6),
        );

        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("ghbdtnпривет".to_string(), 12, 12),
        );
        engine.observe_visible_postcondition();

        assert!(!engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("привет".to_string(), 6, 6),
        );
        engine.observe_visible_postcondition();

        assert!(engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }

    #[test]
    fn pending_system_feedback_waits_for_visible_postcondition() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "давай ".to_string();
        engine.publish_tail_handoff();
        engine.arm_visible_postcondition_from_surrounding_dispatch(
            Instant::now(),
            Some(PendingSystemOutcomeFeedback {
                original: "lfdfq".to_string(),
                replacement: "давай".to_string(),
                source: VisibleTailSource::ImeCommittedTail,
                kind: SystemOutcomeKind::LayoutProjection,
            }),
            None,
        );

        let pending = engine
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .expect("feedback must wait for observation");
        assert_eq!(
            pending
                .feedback
                .as_ref()
                .map(|item| item.replacement.as_str()),
            Some("давай")
        );
        assert_eq!(pending.snapshot.source, VisibleTailSource::ImeCommittedTail);
        assert_eq!(pending.snapshot.revision, engine.committed_tail.epoch);
        assert_ne!(pending.snapshot.visible_tail_hash, 0);
    }

    #[test]
    fn visible_postcondition_mismatch_quarantines_tail_and_composition_authority() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.client_context.surrounding_text_supported = true;
        engine.composition.buffer = "stale".to_string();
        engine.composition.cursor = 5;
        engine.committed_tail.buffer = "ghbdtn".to_string();
        engine.rebuild_preedit_fast_from_tail();
        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        engine.publish_tail_handoff();
        assert!(engine.arm_current_word_autocorrect_suppression());
        let epoch = engine.committed_tail.epoch;
        engine.arm_visible_postcondition(Instant::now() - Duration::from_millis(501));
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("ghjdt! ".to_string(), 7, 7),
        );

        engine.observe_visible_postcondition();

        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        assert!(engine.composition.buffer.is_empty());
        assert_eq!(engine.composition.cursor, 0);
        assert!(engine.committed_tail.buffer.is_empty());
        assert_eq!(engine.composition.preedit_fast.token(), "");
        assert_eq!(engine.composition.word_input_mode, None);
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
        assert_eq!(
            engine.manual_toggle_authority(),
            ManualToggleAuthority::DaemonWordBuffer
        );
        assert_eq!(engine.committed_tail.epoch, epoch.wrapping_add(1));
        let state = shared.lock().expect("lay ime state poisoned");
        assert!(state.handoff_tail_buffer.is_empty());
        assert_eq!(state.handoff_tail_epoch, engine.committed_tail.epoch);
        assert!(state.autocorrect_suppression.is_none());
    }

    #[test]
    fn visible_postcondition_mismatch_blocks_repeated_stale_receipt() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "ghbdtn ".to_string();
        engine.publish_tail_handoff();
        let stale_epoch = engine.committed_tail.epoch;
        engine.arm_visible_postcondition(Instant::now() - Duration::from_millis(501));
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("ghjdt! ".to_string(), 7, 7),
        );

        engine.observe_visible_postcondition();

        let state = VisibleFieldState::committed_tail(
            engine.committed_tail.buffer.clone(),
            Some(engine.path.clone()),
        )
        .with_epoch(engine.committed_tail.epoch);
        let stale_request = LatentTextTransitionCandidate::new(
            VisibleTailSource::ImeCommittedTail,
            7,
            "привет ",
            TextTransitionIntent::ImeManualToggle,
            Some(VisibleTailSnapshot::new(
                VisibleTailSource::ImeCommittedTail,
                "ghbdtn ",
                Some(engine.path.clone()),
                stale_epoch,
            )),
        );

        assert!(matches!(
            decide_text_transition(&state, stale_request),
            TextTransitionDecision::Reject {
                rejection: TextTransitionRejection::StaleVisibleRevision { expected, actual },
                action: None
            } if expected == stale_epoch && actual == engine.committed_tail.epoch
        ));
    }

    #[test]
    fn early_stale_postcondition_waits_for_committed_surrounding_text() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "вот ".to_string();
        engine.publish_tail_handoff();
        let epoch = engine.committed_tail.epoch;
        engine.arm_visible_postcondition(Instant::now());
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("djn".to_string(), 3, 3),
        );

        engine.observe_visible_postcondition();

        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());
        assert_eq!(engine.committed_tail.buffer, "вот ");
        assert_eq!(engine.committed_tail.epoch, epoch);
        assert_eq!(
            shared
                .lock()
                .expect("lay ime state poisoned")
                .handoff_tail_buffer,
            "вот "
        );

        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("вот ".to_string(), 4, 4),
        );
        engine.observe_visible_postcondition();

        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        assert_eq!(engine.committed_tail.buffer, "вот ");
        assert_eq!(engine.committed_tail.epoch, epoch);
    }

    #[test]
    fn pending_ime_auto_undo_restores_exact_original_surface() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = "проверка ".to_string();
        engine.remember_pending_ime_auto_undo(
            "проверрка ".to_string(),
            "проверка ".to_string(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
        );

        let pending = engine
            .take_pending_ime_auto_undo()
            .expect("exact autocorrect undo");

        assert_eq!(pending.original, "проверрка ");
        assert_eq!(pending.replacement, "проверка ");
    }

    #[test]
    fn pending_ime_auto_undo_accepts_exact_causal_precondition_snapshot() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.committed_tail.buffer = "собака ".to_string();
        engine.publish_tail_handoff();
        engine.remember_pending_ime_auto_undo(
            "cj,frf ".to_string(),
            "собака ".to_string(),
            lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
        );
        engine.client_context.surrounding_text_supported = true;
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("cj,frf".to_string(), 6, 6),
        );

        assert!(!engine.defer_pending_ime_auto_undo_until_visible());
        assert!(engine.pending_ime_auto_undo_uses_causal_precondition_snapshot());
        assert_eq!(
            engine.pending_ime_auto_undo_retry_status(),
            "ready_causal_precondition"
        );
    }

    #[test]
    fn pending_ime_auto_undo_rejects_unrelated_surrounding_snapshot() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.committed_tail.buffer = "собака ".to_string();
        engine.publish_tail_handoff();
        engine.remember_pending_ime_auto_undo(
            "cj,frf ".to_string(),
            "собака ".to_string(),
            lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
        );
        engine.client_context.surrounding_text_supported = true;
        engine.client_context.surrounding_text_snapshot = Some(
            super::super::engine::SurroundingTextSnapshot::new("другой".to_string(), 6, 6),
        );

        assert!(engine.defer_pending_ime_auto_undo_until_visible());
        assert!(!engine.pending_ime_auto_undo_uses_causal_precondition_snapshot());
        assert_eq!(
            engine.pending_ime_auto_undo_retry_status(),
            "waiting_exact_snapshot"
        );
    }

    #[test]
    fn pending_ime_auto_undo_rejects_a_changed_visible_tail() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = "проверка дальше".to_string();
        engine.remember_pending_ime_auto_undo(
            "проверрка ".to_string(),
            "проверка ".to_string(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
        );

        assert!(engine.take_pending_ime_auto_undo().is_none());
    }

    #[test]
    fn committed_space_keeps_next_word_separated_in_tail_memory() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        for ch in "печатаетт".chars() {
            engine.insert_composition_char(ch);
        }
        engine.sync_tail_after_composition_commit("печатается ");
        engine.insert_composition_char('т');
        engine.insert_composition_char('ы');
        assert_eq!(engine.committed_tail.buffer, "печатается ты");
        assert_eq!(engine.composition.preedit_fast.token(), "ты");
    }

    #[test]
    fn focus_reset_preserves_just_typed_passthrough_tail() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.push_tail_char('g');
        engine.reset_for_ibus_focus_change();

        assert_eq!(engine.committed_tail.buffer, "g");
        assert_eq!(engine.composition.preedit_fast.token(), "g");
    }

    #[test]
    fn focus_reset_clears_stale_passthrough_tail() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.push_tail_char('g');
        engine.committed_tail.last_input_at = Some(Instant::now() - Duration::from_millis(900));
        engine.reset_for_ibus_focus_change();

        assert!(engine.committed_tail.buffer.is_empty());
        assert_eq!(engine.composition.preedit_fast.token(), "");
    }

    #[test]
    fn ibus_soft_reset_preserves_tail_for_manual_toggle() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        for ch in "ghbdtn".chars() {
            engine.push_tail_char(ch);
        }
        engine.reset_for_ibus_soft_reset();

        assert_eq!(engine.committed_tail.buffer, "ghbdtn");
        assert_eq!(engine.composition.preedit_fast.token(), "ghbdtn");
        assert_eq!(
            engine.composition.word_input_mode,
            Some(WordInputMode::ManagedCommit)
        );
    }

    #[test]
    fn tab_completion_learning_stays_pending_until_the_next_word() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );

        engine.arm_pending_ime_completion_learning(
            "ну".to_string(),
            "д".to_string(),
            "да".to_string(),
            true,
        );

        let pending = engine
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .expect("Tab completion must remain provisional");
        assert_eq!(pending.context_tail, "ну");
        assert_eq!(pending.typed_prefix, "д");
        assert_eq!(pending.accepted_word, "да");
        assert!(!pending.editing);
    }

    #[test]
    fn backspace_turns_tab_completion_into_an_edit_trajectory() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = "это было прекрасный ".to_string();
        engine.arm_pending_ime_completion_learning(
            "это было".to_string(),
            "прек".to_string(),
            "прекрасный".to_string(),
            true,
        );

        engine.begin_pending_ime_completion_edit_before_backspace();
        engine.backspace_committed_tail_only();
        engine.begin_pending_ime_completion_edit_before_backspace();

        let pending = engine
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .expect("edited completion must survive every Backspace until a boundary");
        assert!(pending.editing);
        assert_eq!(pending.typed_prefix, "прек");
        assert_eq!(pending.accepted_word, "прекрасный");
        assert_eq!(engine.committed_tail.buffer, "это было прекрасный");

        engine.backspace_committed_tail_only();
        engine.backspace_committed_tail_only();
        engine.push_tail_char('о');
        engine.push_tail_char(' ');

        assert_eq!(engine.committed_tail.buffer, "это было прекрасно ");
        assert!(engine.committed_tail.pending_completion_learning.is_none());
    }

    #[test]
    fn gtk_soft_resets_preserve_only_an_active_completion_edit() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = "это было прекрасный ".to_string();
        engine.arm_pending_ime_completion_learning(
            "это было".to_string(),
            "прек".to_string(),
            "прекрасный".to_string(),
            true,
        );

        engine.reset_for_ibus_soft_reset();
        assert!(engine.committed_tail.pending_completion_learning.is_none());

        engine.arm_pending_ime_completion_learning(
            "это было".to_string(),
            "прек".to_string(),
            "прекрасный".to_string(),
            true,
        );
        for _ in 0..3 {
            engine.begin_pending_ime_completion_edit_before_backspace();
            engine.backspace_committed_tail_only();
            engine.reset_for_ibus_soft_reset();
            assert!(engine
                .committed_tail
                .pending_completion_learning
                .as_ref()
                .is_some_and(|pending| pending.editing));
        }

        engine.push_tail_char('о');
        engine.push_tail_char(' ');

        assert_eq!(engine.committed_tail.buffer, "это было прекрасно ");
        assert!(engine.committed_tail.pending_completion_learning.is_none());
    }

    #[test]
    fn focus_reset_discards_pending_tab_completion_without_learning() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.arm_pending_ime_completion_learning(
            "ну".to_string(),
            "д".to_string(),
            "да".to_string(),
            true,
        );

        engine.reset_for_ibus_focus_change();

        assert!(engine.committed_tail.pending_completion_learning.is_none());
    }

    #[test]
    fn ibus_soft_reset_preserves_manual_toggle_autocorrect_suppression() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.push_tail_char('x');
        assert!(engine.arm_current_word_autocorrect_suppression());
        engine.reset_for_ibus_soft_reset();

        assert!(matches!(
            engine.committed_tail.autocorrect_suppression.as_ref(),
            Some(AutocorrectSuppression::CurrentWord(_))
        ));
    }

    #[test]
    fn focus_reset_without_preserve_clears_shared_autocorrect_suppression() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.push_tail_char('x');
        assert!(engine.arm_current_word_autocorrect_suppression());
        engine.committed_tail.last_input_at = None;
        engine.committed_tail.last_commit_at = None;

        engine.reset_for_ibus_focus_change();

        let state = shared.lock().expect("lay ime state poisoned");
        assert!(state.autocorrect_suppression.is_none());
    }

    #[test]
    fn close_committed_tail_field_clears_shared_tail_and_preserve_window() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = "file проверка".to_string();
        engine.publish_tail_handoff();
        engine.publish_active_path_preserve_handoff(Instant::now() + Duration::from_millis(100));

        engine.close_committed_tail_field();

        let state = shared.lock().expect("lay ime state poisoned");
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(state.handoff_tail_buffer.is_empty());
        assert!(state.preserve_active_path_until.is_none());
    }

    #[test]
    fn active_path_preserve_handoff_is_shared_between_engine_objects() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let publisher = LayIbusEngine::new(
            "/publisher".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        let reader = LayIbusEngine::new(
            "/reader".to_string(),
            shared,
            false,
            true,
            LayConfig::default(),
        );

        publisher.publish_active_path_preserve_handoff(Instant::now() + Duration::from_millis(100));

        assert!(reader.shared_active_path_preserved());
    }

    #[test]
    fn exact_manual_toggle_handoff_preserves_tail_and_epoch_for_target_engine() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut source = LayIbusEngine::new(
            "/engine/us".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        assert!(source.bind_focus_path());
        source.committed_tail.buffer = "ghbdtn".to_string();
        source.prepare_exact_manual_toggle_layout_handoff();
        let leased_epoch = source.committed_tail.epoch;
        source.reset_for_ibus_soft_reset();
        assert_eq!(source.committed_tail.epoch, leased_epoch);

        let mut target = LayIbusEngine::new(
            "/engine/ru".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        assert!(target.bind_focus_path());
        target.reset_for_ibus_soft_reset();

        assert_eq!(target.committed_tail.buffer, "ghbdtn");
        assert_eq!(target.committed_tail.epoch, leased_epoch);
        assert!(target.committed_tail.autocorrect_suppression.is_none());
        assert!(shared
            .lock()
            .expect("lay ime state poisoned")
            .autocorrect_suppression
            .is_none());

        target.consume_exact_manual_toggle_handoff();
        target.reset_for_ibus_soft_reset();
        assert_eq!(target.committed_tail.epoch, leased_epoch.wrapping_add(1));
    }

    fn native_processed_fixture() -> (LayIbusEngine, u64) {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut source = LayIbusEngine::new(
            "/engine/ru".into(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        assert!(source.bind_focus_path());
        source.committed_tail.buffer = "привет".into();
        source.prepare_exact_manual_toggle_layout_handoff();
        let epoch = source.committed_tail.epoch;
        let mut target = LayIbusEngine::new(
            "/engine/us".into(),
            shared,
            false,
            true,
            LayConfig::default(),
        );
        assert!(target.bind_focus_path());
        target.reset_for_ibus_soft_reset();
        target.set_client_capabilities(1 << 5);
        target.client_context.managed_input = true;
        target.config.text_backend = "ime".into();
        target.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("привет".into(), 6, 6));
        assert!(target.arm_exact_manual_toggle_autocorrect_suppression(
            "привет",
            epoch,
            "/engine/us",
            false
        ));
        (target, epoch)
    }

    fn process_fixture_native_replay(target: &mut LayIbusEngine, epoch: u64, check_last: bool) {
        for _ in 0..6 {
            assert_eq!(
                target.process_exact_replay_press(crate::protocol::KEY_BACKSPACE, 14, 0),
                super::ExactReplayPress::Native
            );
            assert!(!target.native_replay_processed(epoch, "/engine/us", false));
        }
        for (index, (ch, keycode)) in [
            ('g', 34),
            ('h', 35),
            ('b', 48),
            ('d', 32),
            ('t', 20),
            ('n', 49),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                target.process_exact_replay_press(ch as u32, keycode, 0),
                super::ExactReplayPress::Native
            );
            if index < 5 {
                assert!(!target.native_replay_processed(epoch, "/engine/us", false));
            } else if check_last {
                assert!(
                    target.native_replay_processed(epoch, "/engine/us", false),
                    "native presses complete without a client receipt"
                );
            }
        }
    }

    #[test]
    fn native_replay_processed_is_read_only_and_distinct_from_client_confirmation() {
        let (mut target, epoch) = native_processed_fixture();
        process_fixture_native_replay(&mut target, epoch, true);
        assert_eq!(target.committed_tail.buffer, "ghbdtn");
        assert!(target.client_context.surrounding_text_snapshot.is_none());
        let before = (
            target.committed_tail.buffer.clone(),
            target.committed_tail.epoch,
            target.committed_tail.autocorrect_suppression.clone(),
        );
        assert!(target.native_replay_processed(epoch, "/engine/us", false));
        assert_eq!(
            before,
            (
                target.committed_tail.buffer.clone(),
                target.committed_tail.epoch,
                target.committed_tail.autocorrect_suppression.clone()
            )
        );
        assert!(target.revoke_exact_manual_toggle_autocorrect_suppression(epoch, "/engine/us"));
        assert!(!target.native_replay_processed(epoch, "/engine/us", false));
    }

    #[test]
    fn native_replay_processed_refuses_stale_or_unprocessed_effects() {
        for invalid in [
            "epoch",
            "path",
            "layout",
            "owner",
            "count",
            "expiry",
            "selection",
            "tail",
        ] {
            let (mut target, epoch) = native_processed_fixture();
            process_fixture_native_replay(&mut target, epoch, false);
            let mut requested_epoch = epoch;
            let mut path = "/engine/us";
            let mut layout = false;
            match invalid {
                "epoch" => requested_epoch += 1,
                "path" => path = "/engine/other",
                "layout" => layout = true,
                "owner" => target.shared.lock().unwrap().active_path = Some("/engine/other".into()),
                "selection" => {
                    target.client_context.surrounding_text_snapshot =
                        Some(SurroundingTextSnapshot::new("ghbdtn".into(), 6, 5))
                }
                "tail" => target.committed_tail.buffer.push('x'),
                "count" | "expiry" => {
                    let Some(AutocorrectSuppression::ExactReplay(mut scope)) =
                        target.committed_tail.autocorrect_suppression.clone()
                    else {
                        panic!("scope")
                    };
                    if invalid == "count" {
                        scope.native_press_count -= 1;
                    } else {
                        scope.expires_at = Instant::now() - std::time::Duration::from_secs(1);
                    }
                    target.committed_tail.autocorrect_suppression =
                        Some(AutocorrectSuppression::ExactReplay(scope.clone()));
                    target.shared.lock().unwrap().autocorrect_suppression =
                        Some(AutocorrectSuppression::ExactReplay(scope));
                }
                _ => unreachable!(),
            }
            assert!(
                !target.native_replay_processed(requested_epoch, path, layout),
                "{invalid}"
            );
        }
    }

    #[test]
    fn exact_manual_toggle_suppression_requires_and_consumes_the_exact_handoff() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut source = LayIbusEngine::new(
            "/engine/us".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        assert!(source.bind_focus_path());
        source.committed_tail.buffer = "ghbdtn".to_string();
        source.prepare_exact_manual_toggle_layout_handoff();
        let leased_epoch = source.committed_tail.epoch;

        let mut target = LayIbusEngine::new(
            "/engine/ru".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        assert!(target.bind_focus_path());
        target.reset_for_ibus_soft_reset();
        target.set_client_capabilities(1 << 5);
        target.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ghbdtn".to_string(), 6, 6));

        assert!(!target.arm_exact_manual_toggle_autocorrect_suppression(
            "hbdtn",
            leased_epoch,
            "/engine/ru",
            true,
        ));
        assert!(!target.arm_exact_manual_toggle_autocorrect_suppression(
            "ghbdtn",
            leased_epoch.wrapping_add(1),
            "/engine/ru",
            true,
        ));
        assert!(!target.arm_exact_manual_toggle_autocorrect_suppression(
            "ghbdtn",
            leased_epoch,
            "/engine/us",
            true,
        ));
        assert!(!target.arm_exact_manual_toggle_autocorrect_suppression(
            "ghbdtn",
            leased_epoch,
            "/engine/ru",
            false,
        ));
        assert!(target.arm_exact_manual_toggle_autocorrect_suppression(
            "ghbdtn",
            leased_epoch,
            "/engine/ru",
            true,
        ));

        let state = shared.lock().expect("lay ime state poisoned");
        assert!(matches!(
            target.committed_tail.autocorrect_suppression.as_ref(),
            Some(AutocorrectSuppression::ExactReplay(_))
        ));
        assert!(matches!(
            state.autocorrect_suppression.as_ref(),
            Some(AutocorrectSuppression::ExactReplay(_))
        ));
        assert!(state.preserve_active_path_until.is_none());
        assert!(state.exact_manual_toggle_handoff_epoch.is_none());
        let Some(AutocorrectSuppression::ExactReplay(suppression)) =
            state.autocorrect_suppression.as_ref()
        else {
            panic!("expected exact suppression");
        };
        assert_eq!(suppression.path, "/engine/ru");
        assert_eq!(suppression.epoch, leased_epoch);
        assert!(suppression.expires_at > Instant::now());
        drop(state);

        assert!(!target.revoke_exact_manual_toggle_autocorrect_suppression(
            leased_epoch.wrapping_add(1),
            "/engine/ru",
        ));
        assert!(
            !target.revoke_exact_manual_toggle_autocorrect_suppression(leased_epoch, "/engine/us",)
        );
        assert!(
            target.revoke_exact_manual_toggle_autocorrect_suppression(leased_epoch, "/engine/ru",)
        );
        assert!(target.committed_tail.autocorrect_suppression.is_none());
        let state = shared.lock().expect("lay ime state poisoned");
        assert!(state.autocorrect_suppression.is_none());
    }

    #[test]
    fn focus_engine_can_refresh_empty_tail_from_shared_handoff() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut publisher = LayIbusEngine::new(
            "/publisher".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        publisher.committed_tail.buffer = "вот ".to_string();
        publisher.publish_tail_handoff();
        let published_epoch = publisher.committed_tail.epoch;
        let mut reader = LayIbusEngine::new(
            "/reader".to_string(),
            shared,
            true,
            true,
            LayConfig::default(),
        );
        reader.committed_tail.buffer.clear();

        reader.refresh_empty_tail_from_handoff();

        assert_eq!(reader.committed_tail.buffer, "вот ");
        assert_eq!(reader.committed_tail.epoch, published_epoch);
        assert_eq!(reader.last_tail_token_text(), "вот");
        assert_eq!(reader.composition.preedit_fast.token(), "");
        assert!(!reader.composition.preedit_fast.has_open_token());
        assert_eq!(
            reader.manual_toggle_authority(),
            ManualToggleAuthority::DaemonWordBuffer
        );

        reader.set_client_capabilities(1 << 5);
        reader.push_tail_char('д');
        assert_eq!(reader.committed_tail.buffer, "вот д");
        assert_eq!(reader.composition.preedit_fast.token(), "д");
        assert!(reader.composition.preedit_fast.has_open_token());
        assert_eq!(
            reader.manual_toggle_authority(),
            ManualToggleAuthority::ImeCommittedTail
        );
    }

    #[test]
    fn stale_source_exact_cleanup_cannot_clear_target_current_word_scope() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut source = LayIbusEngine::new_from_component(
            "/stale/source".to_string(),
            shared.clone(),
            None,
            "lay-ime-us",
            true,
            LayConfig::default(),
        );
        source.context_owner = Some(EngineOwner {
            path: EnginePath::new(source.path.clone()).unwrap(),
            generation: OwnerGeneration(1),
        });
        source.committed_tail.buffer = "a".to_string();
        source.committed_tail.epoch = 41;

        let mut target = LayIbusEngine::new_from_component(
            "/current/target".to_string(),
            shared.clone(),
            None,
            "lay-ime-ru",
            true,
            LayConfig::default(),
        );
        target.context_owner = Some(EngineOwner {
            path: EnginePath::new(target.path.clone()).unwrap(),
            generation: OwnerGeneration(2),
        });
        target.committed_tail.buffer = source.committed_tail.buffer.clone();
        target.committed_tail.epoch = source.committed_tail.epoch;
        let target_lease = target.client_context.runtime_owner_lease_identity;
        source.client_context.runtime_owner_lease_identity = target_lease;
        let current_scope = AutocorrectSuppression::CurrentWord(CurrentWordSuppression {
            incarnation: 73,
            owner_lease_identity: target_lease,
            open_token_chars: 1,
        });
        source.committed_tail.autocorrect_suppression = Some(current_scope.clone());
        target.committed_tail.autocorrect_suppression = Some(current_scope.clone());
        {
            let mut state = shared.lock().unwrap();
            state.active_path = Some(target.path.clone());
            state.context_owner_generation = Some(2);
            state.handoff_tail_buffer = "a".to_string();
            state.handoff_tail_epoch = 41;
            state.preserve_active_path_until = Some(Instant::now() + Duration::from_secs(1));
            state.exact_manual_toggle_handoff_epoch = Some(41);
            state.exact_manual_toggle_handoff_path = Some(source.path.clone());
            state.autocorrect_suppression = Some(current_scope.clone());
        }

        source.clear_identity_bound_exact_manual_toggle_authority();

        assert_eq!(
            source.committed_tail.autocorrect_suppression,
            Some(current_scope.clone())
        );
        assert_eq!(
            target.committed_tail.autocorrect_suppression,
            Some(current_scope.clone())
        );
        {
            let state = shared.lock().unwrap();
            assert_eq!(state.autocorrect_suppression, Some(current_scope.clone()));
            assert_eq!(state.exact_manual_toggle_handoff_epoch, Some(41));
            assert_eq!(
                state.exact_manual_toggle_handoff_path.as_deref(),
                Some(source.path.as_str())
            );
        }

        target.clear_identity_bound_exact_manual_toggle_authority();

        assert_eq!(
            target.committed_tail.autocorrect_suppression,
            Some(current_scope.clone())
        );
        let state = shared.lock().unwrap();
        assert_eq!(state.autocorrect_suppression, Some(current_scope));
        assert!(state.exact_manual_toggle_handoff_epoch.is_none());
        assert!(state.exact_manual_toggle_handoff_path.is_none());
    }

    #[test]
    fn empty_focus_reset_does_not_overwrite_preserved_shared_tail() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut publisher = LayIbusEngine::new(
            "/publisher".to_string(),
            shared.clone(),
            false,
            true,
            LayConfig::default(),
        );
        publisher.committed_tail.buffer = "вот ".to_string();
        publisher.publish_tail_handoff();
        publisher.publish_active_path_preserve_handoff(Instant::now() + Duration::from_millis(100));
        let mut empty_engine = LayIbusEngine::new(
            "/empty".to_string(),
            shared.clone(),
            true,
            true,
            LayConfig::default(),
        );
        empty_engine.committed_tail.buffer.clear();

        empty_engine.reset_for_ibus_focus_change();

        let state = shared.lock().expect("lay ime state poisoned");
        assert_eq!(state.handoff_tail_buffer, "вот ");
    }

    #[test]
    fn whitespace_closes_current_word_input_mode() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        engine.push_tail_char('a');
        engine.push_tail_char(' ');

        assert_eq!(engine.composition.word_input_mode, None);
    }

    #[test]
    fn fresh_focus_reset_preserves_current_word_input_mode() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        engine.push_tail_char('f');
        engine.reset_for_ibus_focus_change();

        assert_eq!(engine.committed_tail.buffer, "f");
        assert_eq!(
            engine.composition.word_input_mode,
            Some(WordInputMode::ManagedCommit)
        );
    }
}
