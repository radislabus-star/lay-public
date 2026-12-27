use super::output::EngineOutput;
use lay::config::LayConfig;
use lay::text_edit::{
    decide_text_transition, EditAction, LatentTextTransitionCandidate, TextEditBackend,
    TextTransitionDecision, TextTransitionIntent, VisibleFieldState, VisibleTailSnapshot,
    VisibleTailSource,
};
use std::time::{Duration, Instant};
use zbus::fdo;

use super::engine::{
    ClientContextState, CommittedTailState, CompositionState, LayIbusEngine, LayoutGestureState,
    PendingSystemOutcomeFeedback, RecentCommittedTailReplace, SurroundingTextSnapshot,
};
use super::protocol::{Shared, KEY_LEFT, KEY_RIGHT, RELEASE_MASK};
use super::text::make_ibus_text;
use super::trace;
use super::window_interaction::{LocalEffectProgress, LocalExecutionFailure, TextTargetEditRoute};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommittedTailReplaceRequest {
    pub(crate) source: VisibleTailSource,
    pub(crate) backspaces: u32,
    pub(crate) text: String,
    pub(crate) intent: TextTransitionIntent,
    pub(crate) suppress_next_autocorrect: bool,
    pub(crate) expected_tail: Option<VisibleTailSnapshot>,
    /// Exact widget state projected from an observed managed word boundary and
    /// its uninterrupted local CommitText chain. It is scoped to this one edit
    /// request and never becomes a client observation.
    proved_managed_external_snapshot: Option<SurroundingTextSnapshot>,
    boundary_elided_external_snapshot: bool,
    causal_precondition_external_snapshot: Option<String>,
    recorded_boundary_precondition: Option<super::protocol::RecordedBoundaryPrecondition>,
    /// Authority selected before this adapter boundary. When present, the
    /// committed-tail backend must preserve this exact action after structural
    /// verification instead of reconstructing a replacement from strings.
    winner_action: Option<EditAction>,
    outcome_feedback: Option<PendingSystemOutcomeFeedback>,
    layout_postcondition_owner: LayoutPostconditionOwner,
    space_pair_scope: Option<super::engine::SpaceBoundaryPairScope>,
    pub(crate) document_pair_range: Option<Box<crate::kde::correction_return::DocumentReturn>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutPostconditionOwner {
    Caller,
    Ime,
    ImeProjectionReturn,
}

impl CommittedTailReplaceRequest {
    pub(crate) fn ime_autocorrect(backspaces: u32, text: String) -> Self {
        Self {
            source: VisibleTailSource::ImeCommittedTail,
            backspaces,
            text,
            intent: TextTransitionIntent::ImeAutocorrect,
            suppress_next_autocorrect: false,
            expected_tail: None,
            proved_managed_external_snapshot: None,
            boundary_elided_external_snapshot: false,
            causal_precondition_external_snapshot: None,
            recorded_boundary_precondition: None,
            winner_action: None,
            outcome_feedback: None,
            layout_postcondition_owner: LayoutPostconditionOwner::Ime,
            space_pair_scope: None,
            document_pair_range: None,
        }
    }

    pub(crate) fn ime_manual_toggle(
        backspaces: u32,
        text: String,
        suppress_next_autocorrect: bool,
    ) -> Self {
        Self {
            source: VisibleTailSource::ImeCommittedTail,
            backspaces,
            text,
            intent: TextTransitionIntent::ImeManualToggle,
            suppress_next_autocorrect,
            expected_tail: None,
            proved_managed_external_snapshot: None,
            boundary_elided_external_snapshot: false,
            causal_precondition_external_snapshot: None,
            recorded_boundary_precondition: None,
            winner_action: None,
            outcome_feedback: None,
            layout_postcondition_owner: LayoutPostconditionOwner::Ime,
            space_pair_scope: None,
            document_pair_range: None,
        }
    }

    pub(crate) fn ime_auto_undo(backspaces: u32, text: String) -> Self {
        Self {
            source: VisibleTailSource::ImeCommittedTail,
            backspaces,
            text,
            intent: TextTransitionIntent::ImeAutoUndo,
            suppress_next_autocorrect: true,
            expected_tail: None,
            proved_managed_external_snapshot: None,
            boundary_elided_external_snapshot: false,
            causal_precondition_external_snapshot: None,
            recorded_boundary_precondition: None,
            winner_action: None,
            outcome_feedback: None,
            layout_postcondition_owner: LayoutPostconditionOwner::Ime,
            space_pair_scope: None,
            document_pair_range: None,
        }
    }

    pub(crate) fn ime_candidate_accept(backspaces: u32, text: String) -> Self {
        Self {
            source: VisibleTailSource::ImeCommittedTail,
            backspaces,
            text,
            intent: TextTransitionIntent::ImeCandidateAccept,
            suppress_next_autocorrect: true,
            expected_tail: None,
            proved_managed_external_snapshot: None,
            boundary_elided_external_snapshot: false,
            causal_precondition_external_snapshot: None,
            recorded_boundary_precondition: None,
            winner_action: None,
            outcome_feedback: None,
            layout_postcondition_owner: LayoutPostconditionOwner::Ime,
            space_pair_scope: None,
            document_pair_range: None,
        }
    }

    pub(crate) fn daemon_bridge(
        backspaces: u32,
        text: String,
        suppress_next_autocorrect: bool,
    ) -> Self {
        Self {
            source: VisibleTailSource::DaemonWordBuffer,
            backspaces,
            text,
            intent: TextTransitionIntent::DaemonBridge,
            suppress_next_autocorrect,
            expected_tail: None,
            proved_managed_external_snapshot: None,
            boundary_elided_external_snapshot: false,
            causal_precondition_external_snapshot: None,
            recorded_boundary_precondition: None,
            winner_action: None,
            outcome_feedback: None,
            layout_postcondition_owner: LayoutPostconditionOwner::Caller,
            space_pair_scope: None,
            document_pair_range: None,
        }
    }

    pub(crate) fn with_expected_tail(mut self, expected_tail: VisibleTailSnapshot) -> Self {
        self.expected_tail = Some(expected_tail);
        self
    }

    pub(crate) fn with_proved_managed_external_snapshot(
        mut self,
        snapshot: Option<SurroundingTextSnapshot>,
    ) -> Self {
        self.proved_managed_external_snapshot = snapshot;
        self
    }

    pub(crate) fn with_boundary_elided_external_snapshot(mut self, allowed: bool) -> Self {
        self.boundary_elided_external_snapshot = allowed;
        self
    }

    pub(crate) fn with_causal_precondition_external_snapshot(
        mut self,
        precondition: String,
    ) -> Self {
        self.causal_precondition_external_snapshot = Some(precondition);
        self
    }

    pub(crate) fn with_recorded_boundary_precondition(
        mut self,
        receipt: Option<super::protocol::RecordedBoundaryPrecondition>,
    ) -> Self {
        self.recorded_boundary_precondition = receipt;
        self
    }

    pub(crate) fn with_winner_action(mut self, winner_action: EditAction) -> Self {
        self.winner_action = Some(winner_action);
        self
    }

    pub(crate) fn with_caller_layout_postcondition(mut self) -> Self {
        self.layout_postcondition_owner = LayoutPostconditionOwner::Caller;
        self
    }

    pub(crate) fn with_space_pair_scope(
        mut self,
        scope: Option<super::engine::SpaceBoundaryPairScope>,
    ) -> Self {
        self.space_pair_scope = scope;
        self
    }

    pub(crate) fn with_outcome_feedback(
        mut self,
        outcome_feedback: PendingSystemOutcomeFeedback,
    ) -> Self {
        self.outcome_feedback = Some(outcome_feedback);
        self
    }

    fn is_noop(&self) -> bool {
        self.backspaces == 0 && self.text.is_empty()
    }

    pub(super) fn with_ime_projection_return(mut self) -> Self {
        self.layout_postcondition_owner = LayoutPostconditionOwner::ImeProjectionReturn;
        self
    }

    fn ime_owns_layout_postcondition(&self) -> bool {
        self.layout_postcondition_owner != LayoutPostconditionOwner::Caller
    }
}

impl LayIbusEngine {
    pub(crate) fn can_replace_committed_tail(&self, backspaces: u32) -> bool {
        self.text_target_edit_route(backspaces).can_execute()
    }

    #[cfg(test)]
    pub(crate) fn new(
        path: String,
        shared: Shared,
        layout_is_ru: bool,
        managed_input: bool,
        config: LayConfig,
    ) -> Self {
        let profile = if layout_is_ru {
            lay::exact_layout_authority::FactoryEngineProfile::Ru
        } else {
            lay::exact_layout_authority::FactoryEngineProfile::UsQwerty
        };
        Self::new_with_factory_profile(path, shared, false, None, profile, managed_input, config)
    }

    pub(crate) fn new_from_component(
        path: String,
        shared: Shared,
        admission: Option<super::context_admission::ContextAdmissionAdapter>,
        component_name: &str,
        managed_input: bool,
        config: LayConfig,
    ) -> Self {
        Self::new_with_factory_profile(
            path,
            shared,
            true,
            admission,
            lay::exact_layout_authority::FactoryEngineProfile::from_component_name(component_name),
            managed_input,
            config,
        )
    }

    fn new_with_factory_profile(
        path: String,
        shared: Shared,
        context_admission_required: bool,
        context_admission: Option<super::context_admission::ContextAdmissionAdapter>,
        factory_engine_profile: lay::exact_layout_authority::FactoryEngineProfile,
        managed_input: bool,
        config: LayConfig,
    ) -> Self {
        warm_runtime(&config);
        let (mut handoff_tail_buffer, handoff_tail_epoch, handoff_focus_receipt) = {
            let state = shared.lock().expect("lay ime state poisoned");
            (
                state.handoff_tail_buffer.clone(),
                state.handoff_tail_epoch,
                state.handoff_focus_receipt.clone(),
            )
        };
        if context_admission_required {
            handoff_tail_buffer.clear();
        }
        let mut engine = Self {
            path,
            shared,
            context_admission_required,
            context_admission,
            context_owner: None,
            context_word_scope: None,
            context_token: None,
            context_callback_entered: None,
            context_bridge_token: None,
            context_handoff_sealed: false,
            context_reset_rereceipt: None,
            exact_replay_tail_change_quarantined: false,
            exact_manual_target_snapshot: None,
            composition: CompositionState::default(),
            committed_tail: CommittedTailState::new(handoff_tail_buffer, handoff_tail_epoch),
            client_context: ClientContextState::new(
                handoff_focus_receipt,
                factory_engine_profile,
                managed_input,
            ),
            layout_gesture: LayoutGestureState::new(
                factory_engine_profile.initial_layout_is_ru(),
                super::engine::next_input_identity(),
            ),
            config,
            atomic: Default::default(),
        };
        engine.rebuild_preedit_fast_from_tail();
        engine
    }

    pub(super) fn reset_for_ibus_focus_change(&mut self) {
        self.invalidate_input_frame_background_work();
        self.set_layout_is_ru(
            self.client_context
                .factory_engine_profile
                .initial_layout_is_ru(),
        );
        self.client_context.managed_word_start = None;
        self.context_reset_rereceipt = None;
        self.committed_tail.pending_completion_learning = None;
        let discarded_owned_preedit = self.strip_legacy_word_preedit_mirror();
        if discarded_owned_preedit {
            // A seal over the mirrored preedit suffix describes text that the
            // client never committed. It cannot survive cancellation.
            self.context_handoff_sealed = false;
            if self.context_admission_required {
                self.revoke_context_word();
            }
        }
        let preserve_tail = self.context_handoff_sealed
            || !self.context_admission_required
                && (self.should_preserve_focus_handoff() || self.shared_active_path_preserved());
        self.composition.buffer.clear();
        self.composition.cursor = 0;
        self.composition.legacy_word_preedit_active = false;
        self.composition.preedit_visible = false;
        self.composition.auxiliary_visible = false;
        self.composition.preedit_suffix.clear();
        self.composition.preedit_candidates.clear();
        self.composition.preedit_replacement_targets.clear();
        self.composition.preedit_candidate_index = 0;
        self.composition.preedit_display_only_pending = false;
        self.composition.preedit_fast.clear_candidate_tracking();
        self.composition.preedit_dirty = false;
        self.composition.pending_display_frame = None;
        self.composition.pending_passthrough_preedit_clear = false;
        self.layout_gesture.shift_pressed_at = None;
        self.layout_gesture.last_shift_release_at = None;
        self.layout_gesture.space_pressed = false;
        self.layout_gesture.space_cancelled = false;
        self.layout_gesture.last_space_release_at = None;
        if !preserve_tail {
            self.committed_tail.last_input_at = None;
            self.committed_tail.recent_replace = None;
            self.composition.word_input_mode = None;
            self.clear_autocorrect_suppression_handoff();
        }
        self.layout_gesture.shift_active = false;
        self.layout_gesture.shift_used_as_modifier = false;
        self.layout_gesture.alt_completion_active = false;
        self.layout_gesture.alt_used_as_modifier = false;
        self.layout_gesture.handled_press_keycodes.clear();
        self.layout_gesture.native_letter_release_focus.clear();
        if !preserve_tail {
            self.committed_tail.buffer.clear();
            self.composition.preedit_fast.reset();
            self.publish_tail_handoff();
        } else if discarded_owned_preedit {
            self.publish_tail_handoff();
        }
        self.client_context.surrounding_text_snapshot = None;
        self.layout_gesture.pending_manual_toggle = false;
        self.layout_gesture.pending_manual_refresh_at = None;
    }

    pub(super) fn should_preserve_focus_handoff(&self) -> bool {
        let now = Instant::now();
        self.committed_tail
            .last_commit_at
            .is_some_and(|at| now.duration_since(at) <= Duration::from_millis(700))
            || self
                .committed_tail
                .last_input_at
                .is_some_and(|at| now.duration_since(at) <= Duration::from_millis(700))
    }

    pub(super) fn reset_for_ibus_soft_reset(&mut self) {
        self.reset_for_ibus_soft_reset_retiring_owned_source(None);
    }

    /// Only the matched Reset callback may supply its actual preedit source.
    /// An unobserved reset retains the existing broad revocation behavior.
    pub(super) fn reset_for_ibus_soft_reset_retiring_owned_source(
        &mut self,
        owned_source: Option<&super::context_admission::AdmissionToken>,
    ) -> bool {
        let retires_observed_owned_source = owned_source.is_some_and(|source| {
            self.context_admission_required
                && !self.context_handoff_sealed
                && !self.atomic.active
                && !self.content_is_sensitive()
                && self.composition.legacy_word_preedit_active
                && !self.composition.buffer.is_empty()
                && self
                    .committed_tail
                    .buffer
                    .ends_with(&self.composition.buffer)
                && self.live_context_token().is_some()
                && self.context_admission.as_ref().is_some_and(|admission| {
                    admission.exact_replay_reset_provenance_is_current(source)
                })
        });
        let preserves_exact_replay = self.exact_replay_quarantine_active();
        let preserves_pending_manual_refresh = self.layout_gesture.pending_manual_toggle
            && self
                .layout_gesture
                .pending_manual_refresh_at
                .is_some_and(|queued| queued.elapsed() <= std::time::Duration::from_millis(700))
            && self.context_reset_rereceipt_computation_allowed();
        // A Reset that immediately echoes our own managed CommitText does not
        // alter the observed word boundary. Its one-use ticket is tied to the
        // exact tail epoch and can retain only that word's prepared Space work.
        let preserves_managed_commit_reset = self.take_managed_commit_reset_echo();
        // Revocation temporarily unconfirms the retained client receipt. Keep
        // its stable predecessor frame before the managed echo can select an
        // independent surrounding-revision frame; restoration grants no new
        // computation identity and cannot recover an already retired slot.
        let preserved_space_frame = self.capture_pending_reset_space_frame().or_else(|| {
            preserves_managed_commit_reset
                .then(|| self.capture_space_autocorrect_frame_identity())
                .flatten()
        });
        self.cancel_precognition_display_generation();
        if let Some(identity) = preserved_space_frame.as_ref() {
            self.retain_space_autocorrect_across_reset(identity);
        } else {
            self.invalidate_space_autocorrect_path();
        }
        let discarded_owned_preedit = self.strip_legacy_word_preedit_mirror();
        if discarded_owned_preedit {
            self.set_layout_is_ru(
                self.client_context
                    .factory_engine_profile
                    .initial_layout_is_ru(),
            );
            self.context_handoff_sealed = false;
            self.context_reset_rereceipt = None;
            if self.context_admission_required {
                if retires_observed_owned_source {
                    // No old committed prefix may become the new field's
                    // manual source. Reset already revoked its word lineage.
                    self.committed_tail.buffer.clear();
                } else {
                    self.revoke_context_word();
                }
            }
        }
        // GTK resets the IBus context after an unhandled committed-tail
        // Backspace. Keep only an edit trajectory that was armed immediately
        // before that Backspace; focus changes still clear it unconditionally.
        if !self
            .committed_tail
            .pending_completion_learning
            .as_ref()
            .is_some_and(|pending| pending.editing)
        {
            self.committed_tail.pending_completion_learning = None;
        }
        self.composition.buffer.clear();
        self.composition.cursor = 0;
        self.composition.legacy_word_preedit_active = false;
        self.composition.preedit_visible = false;
        self.composition.auxiliary_visible = false;
        self.composition.preedit_suffix.clear();
        self.composition.preedit_candidates.clear();
        self.composition.preedit_replacement_targets.clear();
        self.composition.preedit_candidate_index = 0;
        self.composition.preedit_display_only_pending = false;
        self.composition.preedit_fast.reset();
        self.composition.preedit_dirty = false;
        self.composition.pending_display_frame = None;
        self.composition.pending_passthrough_preedit_clear = false;
        self.layout_gesture.shift_pressed_at = None;
        self.layout_gesture.last_shift_release_at = None;
        self.layout_gesture.space_pressed = false;
        self.layout_gesture.space_cancelled = false;
        self.layout_gesture.last_space_release_at = None;
        self.committed_tail.recent_replace = None;
        self.layout_gesture.shift_active = false;
        self.layout_gesture.shift_used_as_modifier = false;
        self.layout_gesture.alt_completion_active = false;
        self.layout_gesture.alt_used_as_modifier = false;
        // A client may Reset immediately on our CommitText, before sending
        // the release for that handled press. Keep its release receipt across
        // this one-use owned echo so it cannot escape as client input.
        if !preserves_managed_commit_reset {
            self.layout_gesture.handled_press_keycodes.clear();
        }
        self.layout_gesture.native_letter_release_focus.clear();
        self.client_context.surrounding_text_snapshot = None;
        if !preserves_pending_manual_refresh {
            self.revoke_pending_fresh_manual_source();
            self.layout_gesture.pending_manual_toggle = false;
            self.layout_gesture.pending_manual_refresh_at = None;
        }
        self.rebuild_preedit_fast_from_tail();
        // A verified FocusOut already sealed this exact tail epoch in the
        // admission reducer. The ordinary following Disable is cleanup only;
        // republishing here would advance the epoch and invalidate the seal.
        let preserves_admission_seal =
            self.context_admission_required && self.context_handoff_sealed;
        let preserves_reset_rereceipt = self.context_reset_rereceipt.is_some();
        // A client may Reset after our authorized DeleteSurroundingText +
        // CommitText, before publishing the final surrounding snapshot. The
        // shared tail was already published by that edit. Keep only its exact
        // pending postcondition at the same epoch; the next client snapshot
        // must still match before feedback or layout sync can proceed.
        let preserves_exact_postcondition = self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .is_some_and(|pending| {
                pending.expected_external_snapshot.is_some()
                    && pending.dispatched_epoch == self.committed_tail.epoch
                    && pending.dispatched_at.elapsed() <= Duration::from_millis(500)
                    && pending.expected_suffix == self.committed_tail.buffer
                    && pending.snapshot.focus_id.as_deref() == Some(self.path.as_str())
            });
        if discarded_owned_preedit
            || !preserves_admission_seal
                && !preserves_reset_rereceipt
                && !preserves_managed_commit_reset
                && !preserves_exact_postcondition
                && !self.exact_manual_toggle_handoff_is_live()
                && !preserves_exact_replay
        {
            self.publish_tail_handoff();
        }
        discarded_owned_preedit && retires_observed_owned_source
    }

    /// Replaces text that has already been committed into the focused client.
    ///
    /// Keep this route separate from active composition commits in
    /// `managed.rs`: committed text can be deleted with surrounding-text APIs
    /// or terminal erase before `CommitText`, while live preedit composition
    /// has different client-side caret semantics.
    pub(crate) async fn replace_committed_tail(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        request: CommittedTailReplaceRequest,
    ) -> fdo::Result<bool> {
        self.replace_committed_tail_with_effect_progress(emitter, request)
            .await
            .map_err(Into::into)
    }

    pub(crate) async fn replace_committed_tail_with_effect_progress(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        request: CommittedTailReplaceRequest,
    ) -> Result<bool, LocalExecutionFailure> {
        if request.is_noop() {
            return Ok(false);
        }
        self.cancel_native_autocorrection_restoration();
        let source = request.source;
        let backspaces = request.backspaces;
        let intent = request.intent;
        let pair_scope = request.space_pair_scope.as_ref();
        if let Some(scope) = pair_scope {
            let exact = self.capture_space_boundary_pair_scope().as_ref() == Some(scope)
                && !matches!(
                    scope.provenance,
                    super::engine::SpaceBoundaryPairProvenance::OwnedPreedit { .. }
                )
                && intent == TextTransitionIntent::ImeAutocorrect
                && request.winner_action.as_ref().is_some_and(|action| {
                    action.from_text() == scope.text
                        && action.transition().operator()
                            == Some(lay::text_edit::TransitionOperator::BoundaryShift)
                        && action.transition().changed_tokens() == Some(2)
                });
            if !exact {
                return Ok(false);
            }
        }
        let boundary_elided_external_snapshot = request.boundary_elided_external_snapshot;
        let causal_precondition_external_snapshot =
            request.causal_precondition_external_snapshot.clone();
        let proved_managed_external_snapshot = request.proved_managed_external_snapshot.clone();
        // This is a prior *observed* full client precondition of the recorded
        // boundary action, never a new client snapshot or a mirrored target.
        // A present observation always wins; only the exact equal-length
        // recorded inverse in the unchanged lease may use it causally.
        let recorded_precondition =
            request
                .recorded_boundary_precondition
                .as_ref()
                .filter(|receipt| {
                    intent == TextTransitionIntent::ImeAutoUndo
                        && self.client_context.surrounding_text_snapshot.is_none()
                        && self.input_frame_authority_matches(&receipt.frame)
                        && !receipt.snapshot.has_selection()
                        && causal_precondition_external_snapshot
                            .as_ref()
                            .is_some_and(|original| {
                                original == &request.text
                                    && original.chars().count() == backspaces as usize
                                    && original.len()
                                        == lay::text_edit::tail_chars(
                                            &self.committed_tail.buffer,
                                            backspaces as usize,
                                        )
                                        .len()
                                    && receipt
                                        .snapshot
                                        .suffix_before_cursor(backspaces as usize)
                                        .as_deref()
                                        == Some(original.as_str())
                            })
                        && request.winner_action.as_ref().is_some_and(|action| {
                            action.allow_apply()
                                && action.transition().operator()
                                    == Some(lay::text_edit::TransitionOperator::Undo)
                                && action.transition().proof()
                                    == Some(lay::text_edit::TransitionProof::UndoRecord)
                        })
                });
        let pair_range = request.document_pair_range.as_deref();
        // A corroborating Writer view and the range request are inseparable.
        // No other operation may use this projected caret as an IBus offset.
        if self.client_context.writer_pair_view.as_deref()
            != pair_range
                .filter(|pin| pin.client == crate::kde::correction_return::ReturnClient::Writer)
        {
            return Ok(false);
        }
        if pair_range.is_some()
            && (intent != TextTransitionIntent::ImeAutoUndo
                || backspaces == 0
                || request.winner_action.is_none())
        {
            return Ok(false);
        }
        if self.client_context.gtk_word_range.is_some()
            && (pair_range.is_some()
                || !self.gtk_word_range_current()
                || !matches!(
                    intent,
                    TextTransitionIntent::ImeManualToggle | TextTransitionIntent::ImeAutoUndo
                )
                || backspaces == 0)
        {
            return Ok(false);
        }
        let text_target_decision = self.text_target_for_replacement(backspaces, pair_range);
        let output_profile = text_target_decision.route;
        let external_snapshot = self
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .or(proved_managed_external_snapshot.as_ref())
            .or(recorded_precondition.map(|receipt| &receipt.snapshot));
        if !matches!(
            intent,
            TextTransitionIntent::ImeAutocorrect | TextTransitionIntent::ImeAutoUndo
        ) {
            self.clear_pending_ime_auto_undo("non_undo_committed_tail_replace");
        }
        let suppress_next_autocorrect = request.suppress_next_autocorrect;
        let ime_owns_layout_postcondition = request.ime_owns_layout_postcondition();
        let winner_action = request.winner_action.clone();
        let outcome_feedback = request.outcome_feedback.clone().or_else(|| {
            winner_action
                .as_ref()
                .map(|action| PendingSystemOutcomeFeedback::from_winner(source, action))
        });
        let mut visible_state = VisibleFieldState::committed_tail(
            self.committed_tail.buffer.clone(),
            Some(self.path.clone()),
        )
        .with_epoch(self.committed_tail.epoch);
        if let Some(observation) = committed_tail_external_observation(
            source,
            intent,
            external_snapshot,
            &self.committed_tail.buffer,
            backspaces as usize,
            boundary_elided_external_snapshot,
            causal_precondition_external_snapshot.as_deref(),
        ) {
            let editable_selection =
                observation.has_selection && output_profile.external_selection_is_editable();
            visible_state = if observation.trailing_boundary_elided {
                visible_state.with_boundary_elided_external_tail_before_cursor(
                    observation.tail_before_cursor,
                    editable_selection,
                )
            } else {
                visible_state.with_external_tail_before_cursor(
                    observation.tail_before_cursor,
                    editable_selection,
                )
            };
        }
        let transition_candidate = LatentTextTransitionCandidate::new(
            source,
            backspaces,
            request.text,
            intent,
            request.expected_tail,
        );
        let transition_candidate = if let Some(winner_action) = winner_action {
            transition_candidate.with_selected_action(winner_action)
        } else {
            transition_candidate
        };
        let (plan, edit_action) = match decide_text_transition(&visible_state, transition_candidate)
        {
            TextTransitionDecision::AlreadyApplied => {
                self.trace_committed_tail_replace(
                    source,
                    "target_state_already_observed",
                    backspaces,
                    "",
                );
                return Ok(true);
            }
            TextTransitionDecision::Apply { plan, action } => (plan, action),
            TextTransitionDecision::Reject { rejection, action } => {
                if let Some(action) = action.as_ref() {
                    if self.content_allows_personalization() {
                        lay::action_log::record_candidate_edit_action_before_apply(
                            action,
                            lay::action_log::MutationLogRoute::IME_COMMITTED_TAIL,
                            None,
                        );
                    }
                    self.trace_committed_tail_replace(
                        source,
                        rejection.reason(),
                        backspaces,
                        action.to_text(),
                    );
                } else if rejection.reason() != "noop_transition" {
                    self.trace_committed_tail_replace_guard(
                        source,
                        rejection.reason(),
                        backspaces,
                        rejection.expected(),
                        rejection.actual(),
                    );
                }
                return Ok(false);
            }
        };
        let logical_text = edit_action.to_text().to_string();
        if self.content_allows_personalization() {
            lay::action_log::record_candidate_edit_action_before_apply(
                &edit_action,
                lay::action_log::MutationLogRoute::IME_COMMITTED_TAIL,
                None,
            );
        }
        let backend_action =
            lay::text_edit::authorize_backend_edit(TextEditBackend::Ime, edit_action.clone());
        let backend_reason = backend_action.reason;
        let Some(authorized_edit) = backend_action.into_authorized() else {
            self.trace_committed_tail_replace(
                source,
                backend_reason,
                backspaces,
                edit_action.to_text(),
            );
            return Ok(false);
        };
        let Some(authorized_plan) = authorized_edit.action().plan() else {
            self.trace_committed_tail_replace(
                source,
                "authorized_edit_without_plan",
                backspaces,
                "",
            );
            return Ok(false);
        };
        let physical_backspaces = authorized_plan.backspaces;
        if authorized_plan != &plan {
            self.trace_committed_tail_replace(
                source,
                "authorized_edit_plan_mismatch",
                backspaces,
                "",
            );
            return Ok(false);
        }
        // An advertised capability is not a postcondition channel for the
        // separately qualified native terminal executor. Waiting for a
        // snapshot here would strand both layout sync and the next toggle.
        let surrounding_postcondition_available =
            self.client_context.surrounding_text_supported && !output_profile.uses_terminal_erase();
        if !output_profile.can_execute() {
            self.trace_committed_tail_replace_guard(
                source,
                output_profile.output_route(),
                backspaces,
                text_target_decision.reason.as_str(),
                "unavailable",
            );
            return Ok(false);
        }
        if output_profile.uses_terminal_erase()
            && emitter.is_legacy()
            && external_snapshot.is_none()
            && physical_backspaces == backspaces
            && self.terminal_span_contradicts_erase(physical_backspaces)
        {
            self.trace_committed_tail_replace(
                source,
                "terminal_span_mismatch",
                physical_backspaces,
                "",
            );
            return Ok(false);
        }
        if (authorized_plan.move_left != 0 || authorized_plan.move_right != 0)
            && output_profile != TextTargetEditRoute::ExactSurroundingText
        {
            self.trace_committed_tail_replace(
                source,
                "cursor_plan_requires_surrounding_text",
                backspaces,
                &logical_text,
            );
            return Ok(false);
        }
        let text = authorized_plan.insert.clone();
        let exact_final_snapshot = if matches!(
            output_profile,
            TextTargetEditRoute::ExactSurroundingText | TextTargetEditRoute::NativeRangeCommit
        ) && emitter.is_legacy()
            && authorized_plan.move_left == 0
            && authorized_plan.move_right == 0
            && authorized_plan.backspaces > 0
            && !text.is_empty()
        {
            let Some(snapshot) = surrounding_replacement_final_snapshot(
                external_snapshot,
                physical_backspaces,
                &text,
            ) else {
                self.trace_committed_tail_replace_guard(
                    source,
                    "exact_surrounding_snapshot_unavailable",
                    backspaces,
                    "exact_unselected_snapshot",
                    "unavailable",
                );
                return Ok(false);
            };
            Some(snapshot)
        } else {
            None
        };
        let native_source = (output_profile == TextTargetEditRoute::NativeRangeCommit)
            .then(|| external_snapshot.cloned())
            .flatten();
        if output_profile == TextTargetEditRoute::NativeRangeCommit
            && (native_source.is_none() || exact_final_snapshot.is_none())
        {
            return Ok(false);
        }
        // A refused field observation has no commit, suppression or
        // handoff effect. The XIM witness also excludes visible preedit,
        // so the normal clear below dispatches no intermediate operation.
        let manual_prefix = if self.has_manual_terminal_line() {
            if !output_profile.uses_terminal_erase()
                || !emitter.is_legacy()
                || authorized_plan.move_left != 0
            {
                return Ok(false);
            }
            let Some(prefix) = self
                .verified_manual_erase_prefix(intent, physical_backspaces, &text)
                .await
            else {
                return Ok(false);
            };
            Some(prefix)
        } else if output_profile.uses_terminal_erase()
            && emitter.is_legacy()
            && intent == TextTransitionIntent::ImeManualToggle
        {
            let Ok(prefix) = self.terminal_editor_prefix(physical_backspaces).await else {
                return Ok(false);
            };
            prefix
        } else {
            None
        };
        let now = Instant::now();
        self.committed_tail.last_commit_at = Some(now);
        self.publish_active_path_preserve_handoff(now + Duration::from_millis(700));
        if self.should_skip_duplicate_committed_tail_replace(backspaces, &logical_text, now) {
            self.trace_committed_tail_replace(source, "duplicate_skip", backspaces, &logical_text);
            return Ok(true);
        }
        let total_started = Instant::now();
        let clear_started = Instant::now();
        let mut effect_progress = LocalEffectProgress::CursorOrPreedit;
        let mut selected_context = None;
        self.clear_preedit(emitter)
            .await
            .map_err(|source| LocalExecutionFailure::new(effect_progress, source))?;
        let clear_us = clear_started.elapsed().as_micros();
        let output_route = if proved_managed_external_snapshot.is_some() {
            "managed_word_start_delete_commit"
        } else if output_profile == TextTargetEditRoute::NativeRangeCommit {
            "native_exact_range_commit"
        } else if exact_final_snapshot.is_some() {
            "surrounding_text_immediate_delete_commit"
        } else {
            output_profile.output_route()
        };
        self.trace_committed_tail_replace(
            source,
            output_route,
            authorized_plan.backspaces,
            &logical_text,
        );
        let mut delete_us = 0;
        let commit_text = if output_profile.uses_terminal_erase() {
            // The request covers the logical old token; execute only the verified physical edit.
            let prefix =
                manual_prefix.unwrap_or_else(|| terminal_erase_prefix(physical_backspaces));
            prefix + &text
        } else if output_profile == TextTargetEditRoute::NativeRangeCommit {
            let selected_at = Instant::now();
            // This is one phase of the verifier-issued AuthorizedEdit above.
            // Even a rejected/failed selection can have changed the client.
            let expected = native_source.as_ref().expect("native source checked above");
            if let Some(pin) = pair_range {
                Box::pin(self.select_document_pair_range(pin, expected, physical_backspaces))
                    .await
                    .map(|current| selected_context = Some(current))
            } else if let Some(gtk) = self.client_context.gtk_word_range.as_deref() {
                Box::pin(self.select_gtk_word_range(gtk, expected, physical_backspaces))
                    .await
                    .map(|reset| selected_context = reset)
            } else {
                self.select_native_document_range(expected, physical_backspaces)
                    .await
            }
            .map_err(|reason| {
                LocalExecutionFailure::new(
                    LocalEffectProgress::CursorOrPreedit,
                    fdo::Error::Failed(reason.into()),
                )
            })?;
            delete_us = selected_at.elapsed().as_micros();
            text.clone()
        } else {
            forward_cursor_steps(emitter, KEY_LEFT, authorized_plan.move_left)
                .await
                .map_err(|source| {
                    LocalExecutionFailure::new(LocalEffectProgress::CursorOrPreedit, source)
                })?;
            let delete_started = Instant::now();
            if physical_backspaces > 0 {
                emitter
                    .delete_surrounding_text(-(physical_backspaces as i32), physical_backspaces)
                    .await
                    .map_err(|source| {
                        LocalExecutionFailure::new(LocalEffectProgress::DeleteDispatched, source)
                    })?;
                effect_progress = LocalEffectProgress::DeleteDispatched;
            }
            delete_us = delete_started.elapsed().as_micros();
            text.clone()
        };
        let commit_started = Instant::now();
        if !commit_text.is_empty() {
            emitter
                .commit_text(make_ibus_text(commit_text))
                .await
                .map_err(|source| LocalExecutionFailure::new(effect_progress, source))?;
            effect_progress = LocalEffectProgress::CommitDispatched;
        }
        forward_cursor_steps(emitter, KEY_RIGHT, authorized_plan.move_right)
            .await
            .map_err(|source| LocalExecutionFailure::new(effect_progress, source))?;
        let commit_us = commit_started.elapsed().as_micros();
        let state_started = Instant::now();
        for _ in 0..backspaces {
            self.committed_tail.buffer.pop();
            self.composition.preedit_fast.backspace();
        }
        self.context_reset_rereceipt = None;
        self.client_context.surrounding_text_snapshot = None;
        self.client_context.managed_word_start = None;
        self.committed_tail.buffer.push_str(&logical_text);
        self.composition.preedit_fast.reset();
        for ch in logical_text.chars() {
            self.composition.preedit_fast.push(ch);
        }
        if logical_text.chars().last().is_some_and(char::is_whitespace) {
            self.composition.word_input_mode = None;
        }
        if let Some(current) = selected_context {
            if let Some(pin) = pair_range {
                self.settle_pair_range_dispatch(pin, current);
            } else {
                self.settle_gtk4_selection_reset(current);
            }
        }
        self.publish_tail_handoff();
        self.composition.buffer.clear();
        self.composition.cursor = 0;
        self.composition.legacy_word_preedit_active = false;
        self.clear_preedit_completion_state();
        // In an exact legacy autocorrect, the verifier authorized the edit
        // against this field's pre-dispatch snapshot. Firefox may report only
        // the intermediate delete state and never answer the final read-only
        // request. Treat the selected next-key mode as forward input intent;
        // keep outcome feedback pending until the exact final state is seen.
        // A verified manual return can have the same missing final callback.
        // Set only the next-key mode. The pending exact result below is mandatory.
        let forward_inverse = intent == TextTransitionIntent::ImeAutoUndo
            && request.layout_postcondition_owner == LayoutPostconditionOwner::ImeProjectionReturn
            && output_profile == TextTargetEditRoute::ExactSurroundingText
            && exact_final_snapshot.is_some();
        let forward_autocorrect_layout = ime_owns_layout_postcondition
            && intent == TextTransitionIntent::ImeAutocorrect
            && exact_final_snapshot.is_some();
        let deferred_layout_sync_text = (ime_owns_layout_postcondition
            && surrounding_postcondition_available
            && !forward_autocorrect_layout
            && !forward_inverse)
            .then(|| logical_text.clone());
        trace::record(format!(
            r#"{{"kind":"ibus_layout_postcondition_route","intent":"{intent:?}","surrounding_dispatch":{surrounding_postcondition_available},"deferred":{}}}"#,
            deferred_layout_sync_text.is_some(),
        ));
        if ime_owns_layout_postcondition && deferred_layout_sync_text.is_none() {
            self.sync_layout_after_committed_text(
                &logical_text,
                if forward_inverse {
                    "authorized_surrounding_inverse_forward_mode"
                } else if forward_autocorrect_layout {
                    "authorized_surrounding_autocorrect_forward_mode"
                } else {
                    "committed_tail_immediate"
                },
            );
        }
        let state_us = state_started.elapsed().as_micros();
        trace::record_committed_tail_replace_timing(
            source,
            output_route,
            clear_us,
            delete_us,
            commit_us,
            state_us,
            total_started.elapsed().as_micros(),
        );
        self.committed_tail.recent_replace = Some(RecentCommittedTailReplace {
            backspaces,
            text: logical_text,
            at: now,
        });
        if suppress_next_autocorrect {
            self.arm_current_word_autocorrect_suppression();
        }
        if let Some(expected_final_snapshot) = exact_final_snapshot {
            self.arm_exact_visible_postcondition_from_surrounding_dispatch(
                now,
                outcome_feedback,
                deferred_layout_sync_text,
                expected_final_snapshot,
            );
            trace::record(
                r#"{"kind":"ibus_surrounding_replace","stage":"delete_commit_dispatched_waiting_exact_final"}"#,
            );
            // Firefox can publish the intermediate post-delete snapshot and
            // omit the post-commit one. Ask for a fresh client observation
            // after CommitText; only the exact receipt can confirm the edit
            // and release the pending layout transition.
            if emitter.is_legacy() {
                let stage = if emitter.require_surrounding_text().await.is_ok() {
                    "requested_final_snapshot"
                } else {
                    "final_snapshot_request_failed"
                };
                trace::record(format!(
                    r#"{{"kind":"ibus_surrounding_replace","stage":"{stage}"}}"#
                ));
            }
            if intent == TextTransitionIntent::ImeManualToggle
                && self.client_context.gtk_word_range.is_some()
                && self.is_writer_gtk_client()
            {
                Box::pin(self.observe_writer_manual_result()).await;
            }
        } else if surrounding_postcondition_available {
            self.arm_visible_postcondition_from_surrounding_dispatch(
                now,
                outcome_feedback,
                deferred_layout_sync_text,
            );
        } else if output_profile.uses_terminal_erase() && emitter.is_legacy() {
            // Successful emission retains an origin only. Actual subsequent
            // native edits may evidence preference, never a client outcome.
            self.arm_native_autocorrection_learning(outcome_feedback.as_ref());
        }
        Ok(true)
    }

    fn should_skip_duplicate_committed_tail_replace(
        &self,
        backspaces: u32,
        text: &str,
        now: Instant,
    ) -> bool {
        const DUPLICATE_REPLACE_WINDOW: Duration = Duration::from_millis(900);
        self.committed_tail
            .recent_replace
            .as_ref()
            .is_some_and(|recent| {
                recent.backspaces == backspaces
                    && recent.text == text
                    && now.duration_since(recent.at) <= DUPLICATE_REPLACE_WINDOW
                    && self.committed_tail.buffer.ends_with(text)
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CommittedTailExternalObservation {
    tail_before_cursor: Option<String>,
    has_selection: bool,
    trailing_boundary_elided: bool,
}

fn committed_tail_external_observation(
    source: VisibleTailSource,
    intent: TextTransitionIntent,
    snapshot: Option<&SurroundingTextSnapshot>,
    visible_tail: &str,
    backspaces: usize,
    allow_trailing_boundary_elision: bool,
    causal_precondition: Option<&str>,
) -> Option<CommittedTailExternalObservation> {
    let snapshot = snapshot?;
    if intent == TextTransitionIntent::ImeAutoUndo
        && !snapshot.has_selection()
        && causal_precondition.is_some_and(|precondition| {
            matches!(
                surrounding_snapshot_match_for_suffix(snapshot, precondition),
                ExternalSuffixMatch::Exact | ExternalSuffixMatch::TrailingBoundaryElided
            )
        })
    {
        trace::record(
            r#"{"kind":"ibus_auto_undo_authority","evidence":"causal_precondition_snapshot"}"#,
        );
        return None;
    }
    if source == VisibleTailSource::ImeCommittedTail
        && snapshot.text.is_empty()
        && !snapshot.has_selection()
    {
        return None;
    }

    if allow_trailing_boundary_elision
        && source == VisibleTailSource::ImeCommittedTail
        && intent == TextTransitionIntent::ImeAutoUndo
        && !snapshot.has_selection()
    {
        let without_boundary = visible_tail.trim_end_matches(char::is_whitespace);
        let boundary_chars = visible_tail
            .chars()
            .count()
            .saturating_sub(without_boundary.chars().count());
        if boundary_chars > 0
            && backspaces > boundary_chars
            && snapshot
                .suffix_before_cursor(without_boundary.chars().count())
                .as_deref()
                == Some(without_boundary)
        {
            return Some(CommittedTailExternalObservation {
                tail_before_cursor: snapshot.suffix_before_cursor(backspaces - boundary_chars),
                has_selection: false,
                trailing_boundary_elided: true,
            });
        }
    }

    Some(CommittedTailExternalObservation {
        tail_before_cursor: snapshot.suffix_before_cursor(backspaces),
        has_selection: snapshot.has_selection(),
        trailing_boundary_elided: false,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExternalSuffixMatch {
    Exact,
    TrailingBoundaryElided,
    Missing,
}

fn surrounding_snapshot_match_for_suffix(
    snapshot: &SurroundingTextSnapshot,
    expected_suffix: &str,
) -> ExternalSuffixMatch {
    if snapshot
        .suffix_before_cursor(expected_suffix.chars().count())
        .as_deref()
        == Some(expected_suffix)
    {
        return ExternalSuffixMatch::Exact;
    }
    let without_boundary = expected_suffix.trim_end_matches(char::is_whitespace);
    if without_boundary.len() != expected_suffix.len()
        && !without_boundary.is_empty()
        && snapshot
            .suffix_before_cursor(without_boundary.chars().count())
            .as_deref()
            == Some(without_boundary)
    {
        ExternalSuffixMatch::TrailingBoundaryElided
    } else {
        ExternalSuffixMatch::Missing
    }
}

pub(super) fn surrounding_replacement_final_snapshot(
    snapshot: Option<&SurroundingTextSnapshot>,
    backspaces: u32,
    insert: &str,
) -> Option<SurroundingTextSnapshot> {
    let snapshot = snapshot?;
    if snapshot.has_selection() {
        return None;
    }
    let cursor = snapshot.cursor_pos as usize;
    let backspaces = backspaces as usize;
    let source: Vec<char> = snapshot.text.chars().collect();
    if cursor > source.len() || backspaces > cursor {
        return None;
    }

    let delete_start = cursor - backspaces;
    let mut deleted = Vec::with_capacity(source.len() - backspaces);
    deleted.extend_from_slice(&source[..delete_start]);
    deleted.extend_from_slice(&source[cursor..]);
    let insert_chars: Vec<char> = insert.chars().collect();
    let mut final_state = Vec::with_capacity(deleted.len() + insert_chars.len());
    final_state.extend_from_slice(&deleted[..delete_start]);
    final_state.extend_from_slice(&insert_chars);
    final_state.extend_from_slice(&deleted[delete_start..]);
    let final_cursor = u32::try_from(delete_start.checked_add(insert_chars.len())?).ok()?;

    Some(SurroundingTextSnapshot::new(
        final_state.into_iter().collect(),
        final_cursor,
        final_cursor,
    ))
}

async fn forward_cursor_steps(
    emitter: &mut EngineOutput<'_, '_>,
    keyval: u32,
    count: u32,
) -> fdo::Result<()> {
    for _ in 0..count {
        emitter
            .forward_key_event(keyval, 0, 0)
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        emitter
            .forward_key_event(keyval, 0, RELEASE_MASK)
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
    }
    Ok(())
}

fn warm_runtime(config: &LayConfig) {
    lay::config::publish_runtime_config(config);
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    #[cfg(not(test))]
    {
        if config.active_text_backend().should_try_ime() {
            lay::typing_cpu::TypingCpu::ensure_ime_warmup_started();
            lay::typing_cpu::TypingCpu::warm_word_prediction(config);
        } else {
            lay::lexicon::warm_up();
        }
        if !config.active_text_backend().should_try_ime()
            && (config.auto_replace || config.typing_assist || config.auto_switch_layout)
        {
            lay::typing_assist::warm_up();
            std::thread::spawn(lay::typing_cpu::TypingCpu::warm_all);
        }
    }
}

fn terminal_erase_prefix(count: u32) -> String {
    "\u{7f}".repeat(count as usize)
}

#[cfg(test)]
mod tests {
    use super::{
        committed_tail_external_observation, surrounding_replacement_final_snapshot,
        CommittedTailExternalObservation, CommittedTailReplaceRequest, LayIbusEngine,
        RecentCommittedTailReplace, SurroundingTextSnapshot,
    };
    use crate::engine::{PendingSystemOutcomeFeedback, SystemOutcomeKind};
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::TextTargetEditRoute;
    use crate::window_interaction::{
        IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH, IBUS_CAP_SURROUNDING_TEXT,
    };
    use lay::config::LayConfig;
    use lay::manual_toggle::VisibleTailSource;
    use lay::text_edit::TextTransitionIntent;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn engine() -> LayIbusEngine {
        LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        )
    }

    #[test]
    fn qualified_terminal_autocorrect_and_undo_do_not_wait_for_display_line_outcome() {
        for caps in [9, 41] {
            for legacy_transport in [false, true] {
                for fail_commit in [false, true] {
                    let mut engine = engine();
                    engine.config.auto_switch_layout = true;
                    engine.layout_gesture.layout_is_ru = false;
                    engine.set_client_capabilities(caps);
                    engine.client_context.cursor_cell_width = 8;
                    engine.client_context.focus_receipt = Some("terminal-field".into());
                    assert!(engine.finish_terminal_focus_probe(Some("terminal-field"), true));
                    engine.committed_tail.buffer = "ghbdtn ".into();
                    if caps == 41 {
                        engine.client_context.surrounding_text_snapshot =
                            Some(SurroundingTextSnapshot::new("ghbdtn ".into(), 7, 0));
                    }
                    let mut output = TestEngineOutput {
                        legacy_transport,
                        fail_commit,
                        ..Default::default()
                    };
                    let result = zbus::block_on(
                        engine.replace_committed_tail(
                            &mut EngineOutput::test(&mut output),
                            CommittedTailReplaceRequest::ime_autocorrect(7, "привет ".into())
                                .with_outcome_feedback(PendingSystemOutcomeFeedback {
                                    original: "ghbdtn ".into(),
                                    replacement: "привет ".into(),
                                    source: VisibleTailSource::ImeCommittedTail,
                                    kind: SystemOutcomeKind::LayoutProjection,
                                }),
                        ),
                    );
                    assert!(output.surrounding_deletes.is_empty());
                    assert!(engine
                        .committed_tail
                        .pending_visible_postcondition
                        .is_none());
                    assert!(engine.committed_tail.pending_completion_learning.is_none());
                    // TestEngineOutput retains the attempted payload even
                    // when CommitText fails; emission is not an outcome.
                    assert_eq!(output.committed_texts, ["\u{7f}".repeat(7) + "привет "]);
                    if fail_commit {
                        assert!(result.is_err());
                        assert_eq!(engine.committed_tail.buffer, "ghbdtn ");
                        assert!(!engine.layout_gesture.layout_is_ru);
                        continue;
                    }
                    assert!(result.unwrap());
                    assert_eq!(engine.committed_tail.buffer, "привет ");
                    assert!(engine.layout_gesture.layout_is_ru);
                    if caps == 41 {
                        engine.client_context.surrounding_text_snapshot =
                            Some(SurroundingTextSnapshot::new("привет ".into(), 7, 0));
                    }
                    assert!(zbus::block_on(engine.replace_committed_tail(
                        &mut EngineOutput::test(&mut output),
                        CommittedTailReplaceRequest::ime_auto_undo(7, "ghbdtn ".into()),
                    ))
                    .unwrap());
                    assert_eq!(output.committed_texts[1], "\u{7f}".repeat(7) + "ghbdtn ");
                    assert_eq!(engine.committed_tail.buffer, "ghbdtn ");
                    assert!(engine
                        .committed_tail
                        .pending_visible_postcondition
                        .is_none());
                    assert!(engine.committed_tail.pending_completion_learning.is_none());
                    assert!(!engine.layout_gesture.layout_is_ru);
                }
            }
        }
    }

    #[test]
    fn exact_layout_return_changes_mode_but_still_requires_the_final_field() {
        use crate::window_interaction::OutcomeProof;
        for forward in [true, false] {
            let mut engine = engine();
            engine.config.layout_backend = "kde".into();
            engine.config.auto_switch_layout = true;
            engine.set_client_capabilities(41);
            engine.committed_tail.buffer = "привет ".into();
            engine.client_context.surrounding_text_snapshot =
                Some(SurroundingTextSnapshot::new("привет ".into(), 7, 7));
            let mut effects = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let mut request = CommittedTailReplaceRequest::ime_auto_undo(7, "ghbdtn ".into());
            if forward {
                request = request.with_ime_projection_return();
            }
            assert!(zbus::block_on(
                engine.replace_committed_tail(&mut EngineOutput::test(&mut effects), request,)
            )
            .unwrap());
            assert_eq!(effects.surrounding_deletes, [(-7, 7)]);
            assert_eq!(effects.committed_texts, ["ghbdtn "]);
            assert_eq!(engine.layout_gesture.layout_is_ru, !forward);
            let pending = engine
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .unwrap();
            assert_eq!(pending.layout_sync_text.is_none(), forward);
            assert!(engine.client_context.surrounding_text_snapshot.is_none());
            engine.client_context.surrounding_text_snapshot =
                Some(SurroundingTextSnapshot::new("xghbdtn ".into(), 8, 8));
            assert_eq!(
                engine.observe_visible_postcondition(),
                OutcomeProof::ExistingPostconditionPending
            );
            assert_eq!(engine.layout_gesture.layout_is_ru, !forward);
            engine.client_context.surrounding_text_snapshot =
                Some(SurroundingTextSnapshot::new("ghbdtn ".into(), 7, 7));
            assert_eq!(
                engine.observe_visible_postcondition(),
                OutcomeProof::ExistingPostconditionConfirmed
            );
            assert!(!engine.layout_gesture.layout_is_ru);
            assert!(engine
                .committed_tail
                .pending_visible_postcondition
                .is_none());
        }
    }

    #[test]
    fn exact_legacy_autocorrect_selects_next_mode_before_missing_final_receipt() {
        let mut engine = engine();
        engine.config.auto_switch_layout = true;
        engine.set_client_capabilities(
            IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.committed_tail.buffer = "дфн".to_string();
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("дфн".to_string(), 3, 3));
        let mut effects = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };

        let applied = zbus::block_on(
            engine.replace_committed_tail(
                &mut EngineOutput::test(&mut effects),
                CommittedTailReplaceRequest::ime_autocorrect(3, "lay ".to_string())
                    .with_outcome_feedback(PendingSystemOutcomeFeedback {
                        original: "дфн".to_string(),
                        replacement: "lay ".to_string(),
                        source: VisibleTailSource::ImeCommittedTail,
                        kind: SystemOutcomeKind::LayoutProjection,
                    }),
            ),
        )
        .expect("authorized legacy replacement");

        assert!(applied);
        assert_eq!(effects.surrounding_deletes, [(-3, 3)]);
        assert_eq!(effects.committed_texts, ["lay "]);
        assert!(!engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .is_some_and(|pending| {
                pending.feedback.is_some()
                    && pending.layout_sync_text.is_none()
                    && pending.expected_external_snapshot.is_some()
            }));
    }

    #[test]
    fn daemon_bridge_request_is_not_confused_with_ime_sources() {
        let request = CommittedTailReplaceRequest::daemon_bridge(6, "привет".to_string(), true);

        assert_eq!(request.source, VisibleTailSource::DaemonWordBuffer);
        assert_eq!(request.backspaces, 6);
        assert_eq!(request.text, "привет");
        assert_eq!(request.intent, TextTransitionIntent::DaemonBridge);
        assert!(request.suppress_next_autocorrect);
        assert!(request.expected_tail.is_none());
        assert!(!request.ime_owns_layout_postcondition());
    }

    #[test]
    fn ime_manual_toggle_request_keeps_ime_committed_tail_source() {
        let request = CommittedTailReplaceRequest::ime_manual_toggle(4, "djn ".to_string(), true);

        assert_eq!(request.source, VisibleTailSource::ImeCommittedTail);
        assert_eq!(request.backspaces, 4);
        assert_eq!(request.text, "djn ");
        assert_eq!(request.intent, TextTransitionIntent::ImeManualToggle);
        assert!(request.suppress_next_autocorrect);
        assert!(request.expected_tail.is_none());
        assert!(request.ime_owns_layout_postcondition());
    }

    #[test]
    fn ime_auto_undo_request_keeps_recorded_undo_transition() {
        let request = CommittedTailReplaceRequest::ime_auto_undo(9, "проверрка ".to_string());

        assert_eq!(request.source, VisibleTailSource::ImeCommittedTail);
        assert_eq!(request.intent, TextTransitionIntent::ImeAutoUndo);
        assert!(request.suppress_next_autocorrect);
    }

    #[test]
    fn empty_surrounding_text_is_optional_for_ime_owned_manual_toggle() {
        let snapshot = SurroundingTextSnapshot::new(String::new(), 0, 0);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeManualToggle,
                Some(&snapshot),
                "abc",
                3,
                false,
                None,
            ),
            None
        );
    }

    #[test]
    fn empty_surrounding_text_still_guards_daemon_bridge_edits() {
        let snapshot = SurroundingTextSnapshot::new(String::new(), 0, 0);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::DaemonWordBuffer,
                TextTransitionIntent::DaemonBridge,
                Some(&snapshot),
                "abc",
                3,
                false,
                None,
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: None,
                has_selection: false,
                trailing_boundary_elided: false,
            })
        );
    }

    #[test]
    fn recorded_undo_classifies_an_exact_full_tail_boundary_elision() {
        let snapshot = SurroundingTextSnapshot::new("собака".to_string(), 6, 6);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutoUndo,
                Some(&snapshot),
                "собака ",
                7,
                true,
                None,
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: Some("собака".to_string()),
                has_selection: false,
                trailing_boundary_elided: true,
            })
        );
    }

    #[test]
    fn recorded_undo_classifies_boundary_elision_after_sentence_context() {
        let snapshot = SurroundingTextSnapshot::new("до собака".to_string(), 9, 9);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutoUndo,
                Some(&snapshot),
                "собака ",
                7,
                true,
                None,
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: Some("собака".to_string()),
                has_selection: false,
                trailing_boundary_elided: true,
            })
        );
    }

    #[test]
    fn automatic_correction_cannot_claim_boundary_elision() {
        let snapshot = SurroundingTextSnapshot::new("собака".to_string(), 6, 6);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutocorrect,
                Some(&snapshot),
                "собака ",
                7,
                true,
                None,
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: None,
                has_selection: false,
                trailing_boundary_elided: false,
            })
        );
    }

    #[test]
    fn recorded_undo_accepts_exact_causal_precondition_from_a_lagging_client() {
        let snapshot = SurroundingTextSnapshot::new("до cj,frf".to_string(), 9, 9);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutoUndo,
                Some(&snapshot),
                "до собака ",
                7,
                false,
                Some("cj,frf "),
            ),
            None
        );
    }

    #[test]
    fn non_undo_edits_cannot_claim_causal_precondition_authority() {
        let snapshot = SurroundingTextSnapshot::new("cj,frf".to_string(), 6, 6);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutocorrect,
                Some(&snapshot),
                "собака ",
                7,
                false,
                Some("cj,frf "),
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: None,
                has_selection: false,
                trailing_boundary_elided: false,
            })
        );
    }

    #[test]
    fn unrelated_snapshot_cannot_claim_causal_precondition_authority() {
        let snapshot = SurroundingTextSnapshot::new("другой текст".to_string(), 12, 12);

        assert_eq!(
            committed_tail_external_observation(
                VisibleTailSource::ImeCommittedTail,
                TextTransitionIntent::ImeAutoUndo,
                Some(&snapshot),
                "собака ",
                7,
                false,
                Some("cj,frf "),
            ),
            Some(CommittedTailExternalObservation {
                tail_before_cursor: Some("й текст".to_string()),
                has_selection: false,
                trailing_boundary_elided: false,
            })
        );
    }

    #[test]
    fn committed_tail_noop_requires_empty_delete_and_empty_insert() {
        assert!(CommittedTailReplaceRequest::ime_manual_toggle(0, String::new(), false).is_noop());
        assert!(!CommittedTailReplaceRequest::ime_manual_toggle(1, String::new(), false).is_noop());
        assert!(
            !CommittedTailReplaceRequest::ime_manual_toggle(0, "x".to_string(), false).is_noop()
        );
    }

    #[test]
    fn terminal_erase_prefix_is_delete_control_run_only() {
        assert_eq!(super::terminal_erase_prefix(3), "\u{7f}\u{7f}\u{7f}");
    }

    #[test]
    fn terminal_profile_keeps_existing_erase_route() {
        let profile = TextTargetEditRoute::select(7, false, true);

        assert_eq!(profile, TextTargetEditRoute::TerminalErase);
        assert_eq!(profile.output_route(), "terminal_erase_commit");
        assert!(profile.uses_terminal_erase());
    }

    #[test]
    fn proven_surrounding_text_precedes_terminal_erase() {
        let profile = TextTargetEditRoute::select(7, true, true);

        assert_eq!(profile, TextTargetEditRoute::ExactSurroundingText);
        assert_eq!(profile.output_route(), "surrounding_text_delete_commit");
        assert!(!profile.uses_terminal_erase());
    }

    #[test]
    fn unproven_generic_delete_backend_is_unavailable() {
        let profile = TextTargetEditRoute::select(7, false, false);

        assert_eq!(profile, TextTargetEditRoute::Unsupported);
        assert!(!profile.can_execute());
    }

    #[test]
    fn chromium_style_engine_without_delete_capability_rejects_bridge_preflight() {
        let mut engine = engine();
        engine.client_context.cursor_cell_width = 0;
        engine.client_context.surrounding_text_supported = false;

        assert!(!engine.can_replace_committed_tail(7));
        assert!(engine.can_replace_committed_tail(0));
    }

    #[test]
    fn surrounding_text_capability_admits_bridge_preflight() {
        let mut engine = engine();
        engine.client_context.cursor_cell_width = 0;
        engine.client_context.surrounding_text_supported = true;

        assert!(engine.can_replace_committed_tail(7));
    }

    #[test]
    fn advertised_surrounding_text_proves_the_delete_backend() {
        let profile = TextTargetEditRoute::select(7, true, true);

        assert_eq!(profile, TextTargetEditRoute::ExactSurroundingText);
        assert!(profile.can_execute());
    }

    #[test]
    fn plain_commits_do_not_select_delete_profile() {
        let profile = TextTargetEditRoute::select(0, false, true);

        assert_eq!(profile, TextTargetEditRoute::CommitOnly);
        assert_eq!(profile.output_route(), "commit");
        assert!(!profile.uses_terminal_erase());
    }

    #[test]
    fn exact_surrounding_final_snapshot_preserves_context_and_cursor_geometry() {
        let snapshot = SurroundingTextSnapshot::new("prefix ghbdtn suffix".to_string(), 13, 13);

        let final_snapshot = surrounding_replacement_final_snapshot(Some(&snapshot), 6, "привет")
            .expect("exact final replacement snapshot");

        assert_eq!(
            final_snapshot,
            SurroundingTextSnapshot::new("prefix привет suffix".to_string(), 13, 13)
        );
    }

    #[test]
    fn exact_surrounding_final_snapshot_rejects_selection_and_invalid_cursor() {
        let selected = SurroundingTextSnapshot::new("ghbdtn".to_string(), 6, 0);
        let invalid = SurroundingTextSnapshot::new("ghbdtn".to_string(), 9, 9);

        assert!(surrounding_replacement_final_snapshot(Some(&selected), 6, "привет").is_none());
        assert!(surrounding_replacement_final_snapshot(Some(&invalid), 6, "привет").is_none());
    }

    #[test]
    fn duplicate_replace_gate_skips_same_recent_visible_result() {
        let now = Instant::now();
        let mut engine = engine();
        engine.committed_tail.buffer = "ладно ".to_string();
        engine.committed_tail.recent_replace = Some(RecentCommittedTailReplace {
            backspaces: 6,
            text: "ладно ".to_string(),
            at: now,
        });

        assert!(engine.should_skip_duplicate_committed_tail_replace(6, "ладно ", now));
    }

    #[test]
    fn duplicate_replace_gate_allows_same_edit_for_new_original_tail() {
        let now = Instant::now();
        let mut engine = engine();
        engine.committed_tail.buffer = "ладно kflyj ".to_string();
        engine.committed_tail.recent_replace = Some(RecentCommittedTailReplace {
            backspaces: 6,
            text: "ладно ".to_string(),
            at: now,
        });

        assert!(!engine.should_skip_duplicate_committed_tail_replace(6, "ладно ", now));
    }

    #[test]
    fn duplicate_replace_gate_expires_quickly() {
        let now = Instant::now();
        let mut engine = engine();
        engine.committed_tail.buffer = "ладно ".to_string();
        engine.committed_tail.recent_replace = Some(RecentCommittedTailReplace {
            backspaces: 6,
            text: "ладно ".to_string(),
            at: now - Duration::from_millis(901),
        });

        assert!(!engine.should_skip_duplicate_committed_tail_replace(6, "ладно ", now));
    }

    #[test]
    fn committed_tail_replace_state_sync_clears_stale_preedit_suffix() {
        let mut engine = engine();
        engine.composition.preedit_suffix = "а".to_string();
        engine.composition.preedit_candidates = vec!["а".to_string()];
        engine.composition.preedit_candidate_index = 0;
        engine.composition.preedit_dirty = true;

        engine.clear_preedit_completion_state();

        assert!(engine.composition.preedit_suffix.is_empty());
        assert!(engine.composition.preedit_candidates.is_empty());
        assert_eq!(engine.composition.preedit_candidate_index, 0);
        assert!(!engine.composition.preedit_dirty);
    }
}
