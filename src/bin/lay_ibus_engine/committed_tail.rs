use super::output::EngineOutput;
use std::time::{Duration, Instant};
use zbus::fdo;

use super::engine::{
    InputFrameIdentity, LayIbusEngine, PendingSystemOutcomeFeedback, SystemOutcomeKind,
};
use super::space_autocorrect_prefetch::{
    self, PreparedNoApplyStage, SpaceAutocorrectLookup, SpaceAutocorrectLookupReceipt,
    SpaceAutocorrectWork,
};
use super::state::CommittedTailReplaceRequest;
use super::text::make_ibus_text;
use super::trace::{self, SpaceCorrectionLeaseOutcome};
use super::window_interaction::{
    ExecutionReceipt, LocalEffectProgress, LocalExecutionFailure, TextTargetEditRoute,
};
use lay::manual_toggle::{plan_manual_toggle, ManualToggleRequest, VisibleTail};
use lay::text_edit::{VisibleTailSnapshot, VisibleTailSource};

struct AdmittedSpaceAutocorrect {
    decision: lay::ime_correction::ActiveCompositionAutocorrectDecision,
    decision_us: u128,
    lookup_wait_us: u128,
    worker_generation: u64,
    layout_transition: bool,
}

impl super::engine::PendingSpaceBoundaryCommit {
    /// Full field equality except the two already owned physical Space slots.
    /// A suffix-only observation or an unrelated NBSP is insufficient.
    pub(super) fn observed_pair_commit(
        &self,
        actual: &super::engine::SurroundingTextSnapshot,
    ) -> Option<String> {
        if actual.cursor_pos != self.after_commit.cursor_pos
            || actual.anchor_pos != self.after_commit.anchor_pos
            || actual.has_selection()
        {
            return None;
        }
        let pair = &self.frame.space_boundary_pair.as_ref()?.text;
        let (left, _, right) = lay::text_edit::split_observed_space_pair(pair)?;
        let cursor = self.after_commit.cursor_pos as usize;
        let internal = cursor.checked_sub(right.chars().count() + 2)?;
        let final_space = cursor.checked_sub(1)?;
        let expected: Vec<_> = self.after_commit.text.chars().collect();
        let observed: Vec<_> = actual.text.chars().collect();
        if expected.len() != observed.len()
            || final_space >= expected.len()
            || expected
                .get(internal)
                .is_none_or(|c| !matches!(c, ' ' | '\u{a0}'))
            || expected[final_space] != ' '
            || !expected
                .iter()
                .zip(&observed)
                .enumerate()
                .all(|(index, (old, new))| {
                    if index == internal || index == final_space {
                        matches!(new, ' ' | '\u{a0}')
                    } else {
                        old == new
                    }
                })
        {
            return None;
        }
        let original_len = left.chars().count() + right.chars().count() + 2;
        let raw = actual.suffix_before_cursor(original_len)?;
        let raw_pair = raw.trim_end_matches([' ', '\u{a0}']);
        let (actual_left, _, actual_right) = lay::text_edit::split_observed_space_pair(raw_pair)?;
        (actual_left == left && actual_right == right).then_some(raw)
    }
}

impl LayIbusEngine {
    pub(super) fn schedule_space_autocorrect_prefetch(&self, identity: &InputFrameIdentity) {
        if !self.config.auto_replace || !self.content_allows_text_assistance() {
            return;
        }
        if !self.space_autocorrect_computation_identity_matches(identity) {
            return;
        }
        let token = self.last_tail_token_text();
        if token.is_empty() {
            return;
        }
        space_autocorrect_prefetch::schedule(SpaceAutocorrectWork {
            identity: identity.clone(),
            config: self.config.clone(),
        });
    }

    fn space_autocorrect_identity_matches(&self, expected: &InputFrameIdentity) -> bool {
        if let Some(witness_identity) = expected.space_autocorrect_managed_start_identity {
            expected.display_suffix_token.is_none()
                && expected.space_autocorrect_suffix_token.is_none()
                && expected.space_autocorrect_surrounding_revision.is_none()
                && self
                    .client_context
                    .managed_word_start
                    .as_ref()
                    .is_some_and(|witness| witness.identity == witness_identity)
                && (self.managed_word_start_is_current()
                    || self.native_word_preparation_edit_is_current())
                && self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected)
        } else if let Some(revision) = expected.space_autocorrect_surrounding_revision {
            expected.display_suffix_token.is_none()
                && expected.space_autocorrect_suffix_token.is_none()
                && expected.space_autocorrect_managed_start_identity.is_none()
                && self.client_context.surrounding_observation_revision == revision
                && self.exact_managed_surrounding_word_is_current()
                && self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected)
        } else if expected.space_autocorrect_suffix_token.is_some() {
            expected.display_suffix_token.is_none()
                && expected.space_autocorrect_managed_start_identity.is_none()
                && (self.uses_native_terminal_input()
                    || self.exact_marked_surrounding_suffix_is_current()
                    || self.exact_owned_legacy_preedit_is_current())
                && self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected)
        } else {
            expected.display_suffix_token.is_none()
                && self.context_word_is_known()
                && self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected)
        }
    }

    fn space_autocorrect_computation_identity_matches(
        &self,
        expected: &InputFrameIdentity,
    ) -> bool {
        self.space_autocorrect_identity_matches(expected)
            || (expected.space_autocorrect_managed_start_identity.is_some()
                && self.native_word_preparation_identity()
                    == expected.space_autocorrect_managed_start_identity
                && expected.display_suffix_token.is_none()
                && expected.space_autocorrect_suffix_token.is_none()
                && expected.space_autocorrect_surrounding_revision.is_none()
                && self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected))
            || (expected.space_autocorrect_suffix_token.is_some()
                && expected.space_autocorrect_surrounding_revision.is_none()
                && expected.space_autocorrect_managed_start_identity.is_none()
                && expected.display_suffix_token.is_none()
                && self.input_frame_authority_matches(expected)
                && self.capture_pending_reset_space_frame().as_ref() == Some(expected))
    }

    pub(super) fn take_space_autocorrect_lease(
        &self,
        identity: &InputFrameIdentity,
    ) -> SpaceAutocorrectLookupReceipt {
        // A fresh field receipt can first seal this word during Space.
        // Re-registering an existing request under contention would revoke
        // the very generation we are about to read.
        if self.has_unfinished_us_managed_input()
            && space_autocorrect_prefetch::needs_space_preparation(identity)
        {
            self.schedule_space_autocorrect_prefetch(identity);
        }
        let budget = self
            .context_callback_entered
            .map_or(Duration::from_micros(3_500), |entered| {
                super::context_admission::remaining_space_wait_budget(entered.elapsed())
            });
        if (self.composition.legacy_word_preedit_active
            && identity.space_boundary_pair.as_ref().is_some_and(|pair| {
                matches!(
                    pair.provenance,
                    super::engine::SpaceBoundaryPairProvenance::OwnedPreedit { .. }
                )
            }))
            || self.native_space_boundary_continuation_is_current(identity)
        {
            space_autocorrect_prefetch::take_boundary_with_budget(identity, budget)
        } else {
            space_autocorrect_prefetch::take_with_budget(identity, budget)
        }
    }

    pub(super) fn invalidate_space_autocorrect_lease(&self, identity: &InputFrameIdentity) {
        space_autocorrect_prefetch::invalidate(identity);
    }

    pub(super) fn invalidate_space_autocorrect_path(&self) {
        space_autocorrect_prefetch::invalidate_path(&self.path);
    }

    pub(super) fn retain_space_autocorrect_across_reset(&self, identity: &InputFrameIdentity) {
        space_autocorrect_prefetch::retain_current_or_invalidate(identity);
    }

    pub(super) fn space_boundary_is_pending(&self) -> bool {
        self.committed_tail
            .pending_visible_postcondition
            .as_ref()
            .is_some_and(|receipt| receipt.space_boundary_commit.is_some())
    }

    pub(super) fn space_boundary_calculation_is_retained(&self) -> bool {
        self.committed_tail
            .pending_visible_postcondition
            .as_ref()
            .and_then(|receipt| receipt.space_boundary_commit.as_ref())
            .is_some_and(|pending| {
                matches!(
                    pending.selection,
                    super::engine::PendingSpaceBoundarySelection::Computing { .. }
                )
            })
    }

    fn admit_space_autocorrect_lease(
        &self,
        identity: &InputFrameIdentity,
        lookup: SpaceAutocorrectLookupReceipt,
        total_started: Instant,
    ) -> Option<AdmittedSpaceAutocorrect> {
        if !self.config.auto_replace || !self.content_allows_text_assistance() {
            return None;
        }
        let lookup_wait_us = lookup.wait_us;
        let worker_generation = lookup.worker_generation;
        let lease = match lookup.lookup {
            SpaceAutocorrectLookup::Ready(lease) => lease,
            SpaceAutocorrectLookup::NoApply(stage) => {
                let stage_name = match stage {
                    PreparedNoApplyStage::Rank => "rank",
                    PreparedNoApplyStage::Verifier => "verifier",
                    PreparedNoApplyStage::Infrastructure => "infrastructure",
                };
                trace::record(format!(
                    r#"{{"kind":"ibus_space_autocorrect","status":"full_no_apply","stage":"{stage_name}"}}"#,
                ));
                trace::record_space_autocorrect_timing(
                    "full_no_apply",
                    0,
                    0,
                    total_started.elapsed().as_micros(),
                );
                trace::record_space_correction_lease_outcome(
                    SpaceCorrectionLeaseOutcome::ReadyNoApply,
                    worker_generation,
                    identity,
                    lookup_wait_us,
                );
                return None;
            }
            SpaceAutocorrectLookup::NotReady => {
                trace::record(r#"{"kind":"ibus_space_autocorrect","status":"prefetch_not_ready"}"#);
                trace::record_space_autocorrect_timing(
                    "prefetch_not_ready",
                    0,
                    0,
                    total_started.elapsed().as_micros(),
                );
                trace::record_space_correction_lease_outcome(
                    SpaceCorrectionLeaseOutcome::NotReady,
                    worker_generation,
                    identity,
                    lookup_wait_us,
                );
                return None;
            }
            SpaceAutocorrectLookup::Stale => {
                trace::record(r#"{"kind":"ibus_space_autocorrect","status":"stale_lease"}"#);
                trace::record_space_autocorrect_timing(
                    "stale_lease",
                    0,
                    0,
                    total_started.elapsed().as_micros(),
                );
                trace::record_space_correction_lease_outcome(
                    SpaceCorrectionLeaseOutcome::Stale,
                    worker_generation,
                    identity,
                    lookup_wait_us,
                );
                return None;
            }
        };
        let decision_us = lease.decision_us;
        if lease.identity != *identity
            || lease.material_generation != lay::nanda_wave::candidate_material_generation()
            || lease
                .exact_certificate
                .as_ref()
                .is_some_and(|certificate| !identity.certificate_matches(certificate))
            || !self.space_autocorrect_identity_matches(identity)
        {
            trace::record(r#"{"kind":"ibus_space_autocorrect","status":"identity_mismatch"}"#);
            trace::record_space_autocorrect_timing(
                "identity_mismatch",
                decision_us,
                0,
                total_started.elapsed().as_micros(),
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Stale,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return None;
        }
        let decision = lease.decision;
        let layout_transition = decision
            .input_gate
            .as_ref()
            .and_then(|trace| trace.selected_error_class.as_deref())
            == Some("wrong_layout");
        if !committed_tail_autocorrect_decision_is_authorized(&decision) {
            trace::record(format!(
                r#"{{"kind":"ibus_space_autocorrect","status":"not_authorized","allow_apply":{}}}"#,
                decision.action.allow_apply(),
            ));
            trace::record_space_autocorrect_timing(
                "not_authorized",
                decision_us,
                0,
                total_started.elapsed().as_micros(),
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Unauthorized,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return None;
        }
        if !autocorrect_replacement_has_one_trailing_space(&decision.replacement) {
            trace::record(r#"{"kind":"ibus_space_autocorrect","status":"invalid_space_boundary"}"#);
            trace::record_space_autocorrect_timing(
                "invalid_space_boundary",
                decision_us,
                0,
                total_started.elapsed().as_micros(),
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Unauthorized,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return None;
        }
        trace::record(r#"{"kind":"ibus_space_autocorrect","status":"authorized"}"#);
        Some(AdmittedSpaceAutocorrect {
            decision,
            decision_us,
            lookup_wait_us,
            worker_generation,
            layout_transition,
        })
    }

    /// Applies only a verified current-token correction after Space.
    ///
    /// This is the autocorrect route, not the IME/preedit route:
    /// `BoundaryCell32 + shared L2/L3/L4/Bayes signals -> DecisionCore ->
    /// AuthorizedEdit`.
    /// Completion acceptance remains in `accept_stuck_tail()` and is never
    /// routed here.
    pub(super) async fn autocorrect_committed_token_on_space(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        identity: &InputFrameIdentity,
        lookup: SpaceAutocorrectLookupReceipt,
    ) -> fdo::Result<bool> {
        let total_started = Instant::now();
        let token = self.last_tail_token_text();
        if token.is_empty() {
            return Ok(false);
        }
        if emitter.is_legacy()
            && matches!(lookup.lookup, SpaceAutocorrectLookup::NotReady)
            && lookup.worker_generation != 0
            && self.native_space_boundary_continuation_is_current(identity)
        {
            if let Some(connection) = emitter.connection().cloned() {
                if let Some(pending) = self.prepare_space_boundary_continuation(
                    identity,
                    super::engine::PendingSpaceBoundarySelection::Computing {
                        identity: Box::new(identity.clone()),
                        worker_generation: lookup.worker_generation,
                    },
                ) {
                    if space_autocorrect_prefetch::arm_boundary_completion(
                        identity,
                        lookup.worker_generation,
                        connection,
                    ) {
                        return self
                            .commit_space_boundary_continuation(emitter, pending)
                            .await;
                    }
                }
            }
        }
        let Some(admitted) = self.admit_space_autocorrect_lease(identity, lookup, total_started)
        else {
            return Ok(false);
        };
        let AdmittedSpaceAutocorrect {
            decision,
            decision_us,
            lookup_wait_us,
            worker_generation,
            layout_transition,
        } = admitted;
        let original = decision.action.from_text().to_string();
        let is_pair = decision.action.transition().operator()
            == Some(lay::text_edit::TransitionOperator::BoundaryShift);
        let pair_scope = is_pair
            .then(|| identity.space_boundary_pair.clone())
            .flatten();
        if (is_pair
            && pair_scope
                .as_ref()
                .is_none_or(|scope| scope.text != original))
            || (!is_pair && original != token)
        {
            return Ok(false);
        }
        let boundary_text = format!("{original} ");
        let boundary_forward = is_pair.then(|| decision.action.clone());

        lay::action_log::record_candidate_edit_action_before_apply(
            &decision.action,
            lay::action_log::MutationLogRoute::IME_COMMITTED_TAIL,
            decision.input_gate,
        );
        let replacement = decision.replacement;
        let proved_managed_external_snapshot = pair_scope
            .as_ref()
            .and_then(|scope| match &scope.provenance {
                super::engine::SpaceBoundaryPairProvenance::Client { .. }
                | super::engine::SpaceBoundaryPairProvenance::NativePrepared { .. } => {
                    self.space_pair_client_snapshot(scope)
                }
                _ => None,
            })
            .or_else(|| {
                identity
                    .space_autocorrect_managed_start_identity
                    .and_then(|_| self.managed_word_start_projected_snapshot())
            });
        let split = if layout_transition {
            None
        } else {
            super::tail_memory::RecordedSplit::capture(
                &decision.action,
                proved_managed_external_snapshot
                    .as_ref()
                    .or(self.client_context.surrounding_text_snapshot.as_ref()),
                &original,
            )
        };
        let expected_tail = VisibleTailSnapshot::new(
            VisibleTailSource::ImeCommittedTail,
            original.clone(),
            Some(self.path.clone()),
            self.committed_tail.epoch,
        );
        let replacement_started = Instant::now();
        let handled = self
            .replace_committed_tail(
                emitter,
                CommittedTailReplaceRequest::ime_autocorrect(
                    original.chars().count() as u32,
                    replacement.clone(),
                )
                .with_expected_tail(expected_tail)
                .with_space_pair_scope(pair_scope)
                .with_proved_managed_external_snapshot(proved_managed_external_snapshot)
                .with_winner_action(decision.action)
                .with_outcome_feedback(PendingSystemOutcomeFeedback {
                    original: original.clone(),
                    replacement: replacement.clone(),
                    source: VisibleTailSource::ImeCommittedTail,
                    kind: if layout_transition {
                        SystemOutcomeKind::LayoutProjection
                    } else {
                        SystemOutcomeKind::Correction
                    },
                }),
            )
            .await?;
        let replacement_us = replacement_started.elapsed().as_micros();
        trace::record_space_autocorrect_timing(
            if handled { "applied" } else { "not_applied" },
            decision_us,
            replacement_us,
            total_started.elapsed().as_micros(),
        );
        trace::record_space_correction_lease_outcome(
            if handled {
                SpaceCorrectionLeaseOutcome::Applied
            } else {
                SpaceCorrectionLeaseOutcome::Unauthorized
            },
            worker_generation,
            identity,
            lookup_wait_us,
        );
        if handled {
            let transition = if layout_transition {
                lay::typing_cpu::ObservedSystemTransition::LayoutProjection
            } else {
                lay::typing_cpu::ObservedSystemTransition::Correction
            };
            if let Some(forward) = boundary_forward {
                self.remember_pending_ime_boundary_undo(forward);
            } else {
                self.remember_space_correction(boundary_text, replacement, transition, split);
            }
        }
        Ok(handled)
    }

    pub(super) fn prepare_space_boundary_continuation(
        &self,
        identity: &InputFrameIdentity,
        selection: super::engine::PendingSpaceBoundarySelection,
    ) -> Option<super::engine::PendingSpaceBoundaryCommit> {
        let scope = identity.space_boundary_pair.as_ref()?;
        let owned_preedit = self.composition.legacy_word_preedit_active
            && matches!(
                scope.provenance,
                super::engine::SpaceBoundaryPairProvenance::OwnedPreedit { .. }
            );
        if !self.config.auto_replace
            || !self.content_allows_text_assistance()
            || !(owned_preedit || self.native_space_boundary_continuation_is_current(identity))
            || !self.space_autocorrect_identity_matches(identity)
        {
            return None;
        }
        let before_commit = self.space_pair_client_snapshot(scope)?;
        let cursor = before_commit.cursor_pos as usize;
        let input = format!("{} ", self.composition.buffer);
        let after_text = before_commit.text.chars().take(cursor).collect::<String>()
            + &input
            + &before_commit.text.chars().skip(cursor).collect::<String>();
        let after_cursor = before_commit
            .cursor_pos
            .checked_add(input.chars().count() as u32)?;
        Some(super::engine::PendingSpaceBoundaryCommit {
            xim: self
                .composition
                .legacy_preedit_start_boundary
                .as_ref()
                .filter(|_| owned_preedit)
                .and_then(|w| w.xim_pair.clone()),
            frame: identity.clone(),
            material_generation: lay::nanda_wave::candidate_material_generation(),
            before_commit,
            after_commit: super::engine::SurroundingTextSnapshot::new(
                after_text,
                after_cursor,
                after_cursor,
            ),
            selection,
        })
    }

    /// Continue the already-selected pair only after the client has completed
    /// the ordinary Space commit. This runs outside ProcessKeyEvent, through
    /// the same committed-tail executor and the existing postcondition lease.
    pub(crate) async fn apply_space_boundary_after_client_commit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        let Some(receipt) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return Ok(false);
        };
        let deadline = receipt.dispatched_at + Duration::from_millis(1500);
        let expired = Instant::now() > deadline;
        let native_document = receipt.native_document.clone();
        if receipt
            .space_boundary_commit
            .as_mut()
            .and_then(|pending| pending.xim.as_mut())
            .is_some_and(|pin| pin.defer_until_release())
            && !expired
        {
            return Ok(false);
        }
        let Some(mut pending) = receipt.space_boundary_commit.take() else {
            return Ok(false);
        };
        if pending.xim.is_some() {
            self.committed_tail.pending_visible_postcondition = None;
        }
        let native = native_document
            .as_ref()
            .is_some_and(|b| b.is_preedit_pair())
            || pending
                .frame
                .space_boundary_pair
                .as_ref()
                .is_some_and(|pair| {
                    matches!(
                        pair.provenance,
                        super::engine::SpaceBoundaryPairProvenance::NativePrepared { .. }
                    )
                });
        if expired
            || !emitter.is_legacy()
            || !self.composition.buffer.is_empty()
            || self.content_is_sensitive()
            || (native
                && !self.native_space_boundary_owner_is_current(
                    native_document.as_ref(),
                    &pending.frame,
                ))
            || !self.input_frame_authority_matches(&pending.frame)
            || pending.material_generation != lay::nanda_wave::candidate_material_generation()
            || pending.frame.exact_authority_snapshot
                != lay::exact_layout_authority::exact_authority_snapshot_if_warm(
                    pending.frame.factory_engine_profile,
                    lay::exact_layout_authority::ActiveDecoderLayout::from_layout_is_ru(
                        self.layout_gesture.layout_is_ru,
                    ),
                )
        {
            if let super::engine::PendingSpaceBoundarySelection::Computing { identity, .. } =
                &pending.selection
            {
                space_autocorrect_prefetch::invalidate(identity);
            }
            return Ok(false);
        }
        let xim = if pending.xim.is_some() {
            // The one-shot receipt has been consumed. A missing or changed
            // Bash row cannot fall back to an IBus snapshot.
            let Some(observation) = Box::pin(self.observe_xim_commit(&pending, deadline)).await
            else {
                return Ok(false);
            };
            if !self.input_frame_authority_matches(&pending.frame)
                || pending.material_generation != lay::nanda_wave::candidate_material_generation()
            {
                return Ok(false);
            }
            Some(observation)
        } else {
            None
        };
        let actual = xim
            .as_ref()
            .map(|(_, obs)| obs)
            .or(self.client_context.surrounding_text_snapshot.as_ref());
        if actual.is_none()
            || actual == Some(&pending.before_commit)
            || (native && !self.native_document_is_current())
        {
            // A pre-commit echo grants no edit authority. The same receipt may
            // still observe its exact final state within its original deadline.
            if let Some(receipt) = self.committed_tail.pending_visible_postcondition.as_mut() {
                receipt.space_boundary_commit = Some(pending);
            }
            return Ok(false);
        }
        let Some(observed_pair) = actual.and_then(|actual| pending.observed_pair_commit(actual))
        else {
            if let super::engine::PendingSpaceBoundarySelection::Computing { identity, .. } =
                &pending.selection
            {
                space_autocorrect_prefetch::invalidate(identity);
            }
            return Ok(false);
        };
        let actual_commit = actual.expect("bounded actual pair checked above").clone();
        let forward = match pending.selection.clone() {
            super::engine::PendingSpaceBoundarySelection::Selected(action) => *action,
            super::engine::PendingSpaceBoundarySelection::Computing {
                identity,
                worker_generation,
            } => {
                let lookup = space_autocorrect_prefetch::take_boundary_with_budget(
                    &identity,
                    Duration::ZERO,
                );
                if matches!(lookup.lookup, SpaceAutocorrectLookup::NotReady)
                    && lookup.worker_generation == worker_generation
                {
                    if let Some(receipt) =
                        self.committed_tail.pending_visible_postcondition.as_mut()
                    {
                        receipt.space_boundary_commit = Some(pending);
                    }
                    return Ok(false);
                }
                let SpaceAutocorrectLookup::Ready(lease) = lookup.lookup else {
                    return Ok(false);
                };
                if lease.identity != *identity
                    || lease.worker_generation != worker_generation
                    || lease.material_generation != pending.material_generation
                    || lease.kind != space_autocorrect_prefetch::PreparedLeaseKind::Full
                    || lease
                        .exact_certificate
                        .as_ref()
                        .is_some_and(|certificate| !identity.certificate_matches(certificate))
                    || !committed_tail_autocorrect_decision_is_authorized(&lease.decision)
                    || !autocorrect_replacement_has_one_trailing_space(&lease.decision.replacement)
                    || lease.decision.action.transition().operator()
                        != Some(lay::text_edit::TransitionOperator::BoundaryShift)
                    || identity
                        .space_boundary_pair
                        .as_ref()
                        .is_none_or(|pair| pair.text != lease.decision.action.from_text())
                {
                    return Ok(false);
                }
                pending.selection = super::engine::PendingSpaceBoundarySelection::Selected(
                    Box::new(lease.decision.action.clone()),
                );
                lease.decision.action
            }
        };
        let Some(forward) = forward.with_observed_boundary_space(&observed_pair) else {
            return Ok(false);
        };
        let Some(action) = forward.clone().with_committed_boundary_space() else {
            return Ok(false);
        };
        if !self.acknowledge_space_pair_client_presentation(
            &pending,
            &actual_commit,
            &observed_pair,
            xim.as_ref().map(|(pin, _)| pin),
        ) {
            return Ok(false);
        }
        let original = action.from_text().to_string();
        let replacement = action.to_text().to_string();
        let expected = VisibleTailSnapshot::new(
            VisibleTailSource::ImeCommittedTail,
            original.clone(),
            Some(self.path.clone()),
            self.committed_tail.epoch,
        );
        // The continuation was consumed above. Partial or refused execution
        // can never requeue it or fall back to a second mutation.
        let request = CommittedTailReplaceRequest::ime_autocorrect(
            original.chars().count() as u32,
            replacement.clone(),
        )
        .with_expected_tail(expected)
        .with_winner_action(action)
        .with_outcome_feedback(PendingSystemOutcomeFeedback {
            original: original.clone(),
            replacement: replacement.clone(),
            source: VisibleTailSource::ImeCommittedTail,
            kind: SystemOutcomeKind::Correction,
        });
        if let Some((pin, _)) = xim {
            let mut output = self.begin_context_bridge_output(Some(pin.token()));
            if !output.bind_xim_boundary(
                &pin,
                &original,
                &replacement,
                deadline,
                pending.material_generation,
            ) {
                output.complete();
                return Ok(false);
            }
            let handled = output.replace_committed_tail(emitter, request).await?;
            if handled {
                output.remember_xim_boundary(forward, &original, &replacement);
            }
            output.complete();
            return Ok(handled);
        }
        let handled = self.replace_committed_tail(emitter, request).await?;
        if handled {
            self.remember_pending_ime_boundary_undo(forward);
            let mut frame = pending.frame;
            frame.tail_epoch = self.committed_tail.epoch;
            frame.committed_tail = self.committed_tail.buffer.clone();
            if let Ok(mut state) = self.shared.lock() {
                if let Some(undo) = state.pending_auto_undo.as_mut() {
                    undo.recorded_boundary_precondition =
                        Some(super::protocol::RecordedBoundaryPrecondition {
                            frame,
                            snapshot: actual_commit,
                        });
                }
            }
        }
        trace::record(format!(
            r#"{{"kind":"ibus_space_boundary_client_commit","applied":{handled}}}"#
        ));
        Ok(handled)
    }

    pub(super) async fn autocorrect_active_composition_on_space(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        identity: &InputFrameIdentity,
        lookup: SpaceAutocorrectLookupReceipt,
    ) -> fdo::Result<bool> {
        let total_started = Instant::now();
        if !self.composition.legacy_word_preedit_active {
            return Ok(false);
        }
        let token = self.composition.buffer.clone();
        if token.is_empty() || self.last_tail_token_text() != token {
            return Ok(false);
        }
        let boundary_text = format!("{token} ");
        if emitter.is_legacy()
            && matches!(lookup.lookup, SpaceAutocorrectLookup::NotReady)
            && lookup.worker_generation != 0
        {
            if let Some(connection) = emitter.connection().cloned() {
                if let Some(pending) = self.prepare_space_boundary_continuation(
                    identity,
                    super::engine::PendingSpaceBoundarySelection::Computing {
                        identity: Box::new(identity.clone()),
                        worker_generation: lookup.worker_generation,
                    },
                ) {
                    if space_autocorrect_prefetch::arm_boundary_completion(
                        identity,
                        lookup.worker_generation,
                        connection,
                    ) {
                        return self
                            .commit_space_boundary_continuation(emitter, pending)
                            .await;
                    }
                }
            }
        }
        let Some(admitted) = self.admit_space_autocorrect_lease(identity, lookup, total_started)
        else {
            return Ok(false);
        };
        let AdmittedSpaceAutocorrect {
            decision,
            decision_us,
            lookup_wait_us,
            worker_generation,
            layout_transition,
        } = admitted;
        if decision.action.transition().operator()
            == Some(lay::text_edit::TransitionOperator::BoundaryShift)
        {
            if !emitter.is_legacy() {
                return Ok(false);
            }
            let Some(scope) = identity.space_boundary_pair.as_ref() else {
                return Ok(false);
            };
            if decision.action.from_text() != scope.text
                || !matches!(
                    scope.provenance,
                    super::engine::SpaceBoundaryPairProvenance::OwnedPreedit { .. }
                )
            {
                return Ok(false);
            }
            // Verify the coordinate projection before any user-input output.
            if decision
                .action
                .clone()
                .with_committed_boundary_space()
                .is_none()
            {
                return Ok(false);
            }
            let Some(pending) = self.prepare_space_boundary_continuation(
                identity,
                super::engine::PendingSpaceBoundarySelection::Selected(Box::new(decision.action)),
            ) else {
                return Ok(false);
            };
            let handled = self
                .commit_space_boundary_continuation(emitter, pending)
                .await?;
            trace::record_space_autocorrect_timing(
                "active_pair_waiting_committed_snapshot",
                decision_us,
                0,
                total_started.elapsed().as_micros(),
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Ready,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return Ok(handled);
        }
        if decision.action.to_text() != decision.replacement {
            trace::record(
                r#"{"kind":"ibus_space_autocorrect","status":"authorized_text_mismatch"}"#,
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Unauthorized,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return Ok(false);
        }
        lay::action_log::record_candidate_edit_action_before_apply(
            &decision.action,
            lay::action_log::MutationLogRoute::IME_ACTIVE_COMPOSITION,
            decision.input_gate,
        );
        let split = if layout_transition {
            None
        } else {
            // The composed token has never been committed to the client's text.
            super::tail_memory::RecordedSplit::capture(
                &decision.action,
                self.client_context.surrounding_text_snapshot.as_ref(),
                "",
            )
        };
        let replacement = decision.replacement;
        let backend_action = lay::text_edit::authorize_backend_edit(
            lay::text_edit::TextEditBackend::Ime,
            decision.action,
        );
        let Some(authorized_edit) = backend_action.into_authorized() else {
            trace::record(
                r#"{"kind":"ibus_space_autocorrect","status":"backend_authorization_blocked"}"#,
            );
            trace::record_space_correction_lease_outcome(
                SpaceCorrectionLeaseOutcome::Unauthorized,
                worker_generation,
                identity,
                lookup_wait_us,
            );
            return Ok(false);
        };
        let feedback = PendingSystemOutcomeFeedback {
            original: token,
            replacement: replacement.clone(),
            source: VisibleTailSource::ImeActiveComposition,
            kind: if layout_transition {
                SystemOutcomeKind::LayoutProjection
            } else {
                SystemOutcomeKind::Correction
            },
        };
        let replacement_started = Instant::now();
        self.commit_verified_active_composition(emitter, authorized_edit, false)
            .await?;
        self.retire_legacy_word_preedit_ownership_if_empty();
        // The verified edit of an IME-owned word also chooses the decoder for
        // the next key. This is forward input intent, not positive evidence
        // that the client displayed CommitText: feedback still waits for the
        // visible postcondition below. Perform one layout operation here so
        // clients that Reset before reporting surrounding text can keep typing.
        self.sync_layout_after_committed_text(
            &replacement,
            "authorized_owned_preedit_forward_mode",
        );
        self.arm_active_composition_visible_postcondition_with_effects(
            Instant::now(),
            Some(feedback),
            None,
        );
        if self.client_context.surrounding_text_supported {
            let stage = if emitter.require_surrounding_text().await.is_ok() {
                "requested_after_owned_preedit_commit"
            } else {
                "owned_preedit_commit_request_failed"
            };
            trace::record(format!(
                r#"{{"kind":"ibus_surrounding_refresh","stage":"{stage}"}}"#
            ));
        }
        let replacement_us = replacement_started.elapsed().as_micros();
        trace::record_space_autocorrect_timing(
            "active_composition_applied",
            decision_us,
            replacement_us,
            total_started.elapsed().as_micros(),
        );
        trace::record_space_correction_lease_outcome(
            SpaceCorrectionLeaseOutcome::Applied,
            worker_generation,
            identity,
            lookup_wait_us,
        );
        let transition = if layout_transition {
            lay::typing_cpu::ObservedSystemTransition::LayoutProjection
        } else {
            lay::typing_cpu::ObservedSystemTransition::Correction
        };
        self.remember_space_correction(boundary_text, replacement, transition, split);
        Ok(true)
    }

    pub(super) async fn accept_stuck_tail(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        with_space: bool,
        transient_append_suffix: Option<String>,
    ) -> fdo::Result<bool> {
        let complete_word = self.context_word_is_known();
        if self.committed_tail.buffer.trim().is_empty() {
            return Ok(false);
        }
        if let Some(replacement) = self
            .selected_precognition_replacement()
            .map(ToOwned::to_owned)
        {
            return self
                .accept_stuck_tail_replacement(emitter, replacement, with_space)
                .await;
        }
        let mut committed_suffix =
            transient_append_suffix.unwrap_or_else(|| self.selected_visible_completion_suffix());
        if committed_suffix.is_empty() {
            return Ok(false);
        }
        let tail_token = self.last_tail_token_text();
        if tail_token.is_empty() {
            return Ok(false);
        }
        let context_tail = self
            .committed_tail
            .buffer
            .strip_suffix(&tail_token)
            .unwrap_or_default()
            .trim_end()
            .to_string();
        let typed_prefix = tail_token.clone();
        let suffix_chars = committed_suffix.chars().count();
        trace::record_completion_accept("stuck_tail", suffix_chars, with_space);
        let mut accepted_text = format!("{}{}", tail_token, committed_suffix.trim());
        if with_space {
            committed_suffix.push(' ');
            accepted_text.push(' ');
        }
        let action = lay::text_edit::plan_ime_candidate_accept_edit(
            "ibus-committed-tail-completion",
            900,
            tail_token,
            accepted_text.clone(),
        );
        lay::action_log::record_candidate_edit_action_before_apply(
            &action,
            lay::action_log::MutationLogRoute::IME_COMMITTED_TAIL,
            None,
        );
        let authorization =
            lay::text_edit::authorize_backend_edit(lay::text_edit::TextEditBackend::Ime, action);
        let Some(authorized_edit) = authorization.into_authorized() else {
            trace::record(r#"{"kind":"ibus_stuck_completion_blocked"}"#);
            return Ok(false);
        };
        if authorized_edit.action().to_text() != accepted_text {
            trace::record(r#"{"kind":"ibus_stuck_completion_authorized_text_mismatch"}"#);
            return Ok(false);
        }
        let Some(authorized_plan) = authorized_edit.action().plan() else {
            trace::record(r#"{"kind":"ibus_stuck_completion_authorized_plan_missing"}"#);
            return Ok(false);
        };
        if authorized_plan.backspaces != 0
            || authorized_plan.move_left != 0
            || authorized_plan.move_right != 0
            || authorized_plan.insert != committed_suffix
        {
            trace::record(r#"{"kind":"ibus_stuck_completion_authorized_plan_mismatch"}"#);
            return Ok(false);
        }
        self.cancel_precognition_display_generation();
        self.clear_preedit(emitter).await?;
        emitter
            .commit_text(make_ibus_text(authorized_plan.insert.clone()))
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        if complete_word {
            self.arm_pending_ime_completion_learning(
                context_tail,
                typed_prefix,
                accepted_text.trim().to_string(),
                with_space,
            );
        }
        if with_space {
            // The committed separator belongs to the accepted suffix. Retire
            // the visible offer before replay so it cannot also count as typed.
            self.composition.preedit_fast.clear_candidate_tracking();
        }
        self.sync_tail_after_stuck_completion(&committed_suffix);
        self.arm_current_word_autocorrect_suppression();
        Ok(true)
    }

    async fn accept_stuck_tail_replacement(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        replacement: String,
        with_space: bool,
    ) -> fdo::Result<bool> {
        let tail_token = self.last_tail_token_text();
        if tail_token.is_empty() || replacement.eq_ignore_ascii_case(&tail_token) {
            return Ok(false);
        }
        let accepted_text = if with_space {
            format!("{replacement} ")
        } else {
            replacement.clone()
        };
        let expected_tail = VisibleTailSnapshot::new(
            VisibleTailSource::ImeCommittedTail,
            tail_token.clone(),
            Some(self.path.clone()),
            self.committed_tail.epoch,
        );
        let handled = self
            .replace_committed_tail(
                emitter,
                CommittedTailReplaceRequest::ime_candidate_accept(
                    tail_token.chars().count() as u32,
                    accepted_text.clone(),
                )
                .with_expected_tail(expected_tail),
            )
            .await?;
        if handled {
            let context_tail = self
                .committed_tail
                .buffer
                .strip_suffix(&accepted_text)
                .unwrap_or_default()
                .trim_end()
                .to_string();
            self.arm_pending_ime_completion_learning(
                context_tail,
                tail_token,
                replacement,
                with_space,
            );
        }
        Ok(handled)
    }

    fn sync_tail_after_stuck_completion(&mut self, text: &str) {
        for ch in text.chars() {
            self.push_tail_char(ch);
        }
    }

    pub(super) async fn toggle_committed_tail_target(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<Option<bool>> {
        self.toggle_committed_tail_target_with_disposition(emitter)
            .await
            .map(|(target, _)| target)
            .map_err(Into::into)
    }

    pub(super) fn toggle_committed_tail_target_with_disposition<'a, 'out, 'bus>(
        &'a mut self,
        emitter: &'a mut EngineOutput<'out, 'bus>,
    ) -> impl std::future::Future<
        Output = Result<(Option<bool>, ExecutionReceipt), LocalExecutionFailure>,
    >
           + 'a
           + use<'a, 'out, 'bus>
    where
        'out: 'a,
        'bus: 'a,
    {
        Box::pin(
            self.toggle_committed_tail_target_from(emitter, super::shift::WordLayoutOrigin::Manual),
        )
    }

    pub(super) async fn toggle_committed_tail_target_from(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        origin: super::shift::WordLayoutOrigin<'_>,
    ) -> Result<(Option<bool>, ExecutionReceipt), LocalExecutionFailure> {
        let Some(mut plan) = self.committed_tail_toggle_plan() else {
            return Ok((None, ExecutionReceipt::Rejected));
        };
        if !origin.matches_plan(&plan) {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        plan.suppress_next_autocorrect = origin.is_manual();
        // Native terminal keys follow the desktop layout. Settle the writer's
        // tail before the desktop changes IBus factories so the next letter
        // continues the same word, including its already converted prefix.
        let backend = self.config.active_layout_backend();
        let native_desktop_terminal = matches!(
            backend,
            lay::desktop::LayoutBackend::Gnome | lay::desktop::LayoutBackend::Kde
        ) && self.uses_native_terminal_input();
        let fragment_word_mode = (!origin.is_manual()
            || self.fragment_word_mode_return_needed()
            || self.gnome_gtk_fragment_return())
            && !native_desktop_terminal;
        let exact_legacy_document = emitter.is_legacy()
            && self.text_target_edit_route(plan.backspaces)
                == TextTargetEditRoute::ExactSurroundingText;
        if exact_legacy_document && self.client_context.surrounding_text_snapshot.is_none() {
            if !origin.is_manual() {
                return Ok((None, ExecutionReceipt::Rejected));
            }
            self.layout_gesture.pending_manual_toggle = !self.layout_gesture.pending_manual_toggle;
            let (stage, receipt) = if self.layout_gesture.pending_manual_toggle {
                emitter.require_surrounding_text().await.map_err(|source| {
                    LocalExecutionFailure::new(
                        LocalEffectProgress::SurroundingTextRequested,
                        source,
                    )
                })?;
                (
                    "queued_waiting_exact_snapshot",
                    ExecutionReceipt::LocalPending,
                )
            } else {
                self.layout_gesture.pending_manual_refresh_at = None;
                ("cancelled_even_pair", ExecutionReceipt::LocalCancelled)
            };
            trace::record(format!(
                r#"{{"kind":"ibus_manual_toggle_pending","stage":"{stage}","tail_chars":{}}}"#,
                self.committed_tail.buffer.chars().count(),
            ));
            return Ok((Some(self.layout_gesture.layout_is_ru), receipt));
        }
        if origin.is_manual() && self.content_allows_personalization() {
            trace::record_manual_toggle_plan(&plan);
        }
        let request = match origin {
            super::shift::WordLayoutOrigin::Manual => {
                let request = CommittedTailReplaceRequest::ime_manual_toggle(
                    plan.backspaces,
                    plan.replacement.clone(),
                    plan.suppress_next_autocorrect,
                );
                if fragment_word_mode {
                    request.with_caller_layout_postcondition()
                } else {
                    request
                }
            }
            super::shift::WordLayoutOrigin::Fragment(fragment) => {
                let request = CommittedTailReplaceRequest::ime_autocorrect(
                    plan.backspaces,
                    plan.replacement.clone(),
                )
                .with_winner_action(fragment.action().clone())
                .with_expected_tail(VisibleTailSnapshot::new(
                    VisibleTailSource::ImeCommittedTail,
                    fragment.action().from_text().to_owned(),
                    Some(self.path.clone()),
                    self.committed_tail.epoch,
                ));
                if fragment_word_mode {
                    request.with_caller_layout_postcondition()
                } else {
                    request
                }
            }
        };
        let kde_document = backend == lay::desktop::LayoutBackend::Kde
            && exact_legacy_document
            && self.context_admission_required
            && !self.atomic.active;
        let handled = if !origin.is_manual()
            && (native_desktop_terminal || kde_document)
            && self.context_bridge_token.is_none()
        {
            // This letter's key callback has already settled. Reuse the
            // existing output scope so the writer's new tail epoch also
            // reaches admission before the layout handoff seals its source.
            let token = self.live_context_token();
            if self.context_admission_required
                && !token.as_ref().is_some_and(|token| {
                    self.context_admission
                        .as_ref()
                        .is_some_and(|admission| admission.revalidate_bridge(token))
                })
            {
                return Ok((None, ExecutionReceipt::Rejected));
            }
            let mut output_scope = self.begin_context_bridge_output(token.as_ref());
            let handled = output_scope
                .replace_committed_tail_with_effect_progress(emitter, request)
                .await?;
            output_scope.complete();
            handled
        } else {
            self.replace_committed_tail_with_effect_progress(emitter, request)
                .await?
        };
        if handled {
            if fragment_word_mode {
                Box::pin(self.complete_fragment_word_mode(emitter, plan.target_layout_is_ru))
                    .await
                    .map_err(|source| {
                        LocalExecutionFailure::new(LocalEffectProgress::CommitDispatched, source)
                    })?;
                // GNOME may have received UpdateProperty without a registered
                // list. Only re-offer a completed automatic mode on its live
                // owner. Manual gestures keep their existing signal sequence.
                if !origin.is_manual()
                    && backend == lay::desktop::LayoutBackend::Gnome
                    && self.live_context_token().is_some()
                    && self.layout_gesture.layout_is_ru == plan.target_layout_is_ru
                {
                    emitter
                        .register_fragment_properties(crate::display::InputModeLabel::for_backend(
                            self.layout_gesture.layout_is_ru,
                            backend,
                        ))
                        .await;
                }
            }
            if origin.is_manual() {
                self.trace_key("double_shift_committed_tail", 0, 0, true, None);
            } else {
                self.trace_key("letter_fragment_committed_tail", 0, 0, true, None);
            }
        }
        Ok((
            handled.then_some(plan.target_layout_is_ru),
            if handled {
                ExecutionReceipt::LocalComplete
            } else {
                ExecutionReceipt::Rejected
            },
        ))
    }

    pub(super) async fn apply_pending_manual_toggle_after_surrounding_snapshot(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        if !self.layout_gesture.pending_manual_toggle {
            return Ok(false);
        }
        if let Some(queued_at) = self.layout_gesture.pending_manual_refresh_at {
            if queued_at.elapsed() > Duration::from_millis(700)
                || !(self.context_reset_rereceipt_manual_wait_allowed()
                    || self.fresh_exact_manual_source_read_allowed())
            {
                self.revoke_pending_fresh_manual_source();
                self.layout_gesture.pending_manual_toggle = false;
                self.layout_gesture.pending_manual_refresh_at = None;
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_refresh","stage":"cancelled_identity_or_expired"}"#,
                );
                return Ok(true);
            }
            if !(self.context_reset_rereceipt_exact_manual_handoff_allowed()
                || self.fresh_exact_manual_refresh_ready())
            {
                // Firefox may first echo the retired display-only preedit.
                // The reducer keeps only an owned, inert publication; wait
                // for its exact receipt before touching client text.
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_refresh","stage":"waiting_exact_after_transient"}"#,
                );
                return Ok(true);
            }
            trace::record(
                r#"{"kind":"ibus_manual_toggle_refresh","stage":"exact_ready_for_daemon_handoff"}"#,
            );
            // The daemon owns this same gesture. A follow-up ManualToggleV3
            // consumes its exact-tail handoff; this callback never sends a
            // second IME Delete/Commit route.
            return Ok(true);
        }
        let Some(plan) = self.committed_tail_toggle_plan() else {
            self.layout_gesture.pending_manual_toggle = false;
            self.layout_gesture.pending_manual_refresh_at = None;
            trace::record(r#"{"kind":"ibus_manual_toggle_pending","stage":"cancelled_no_plan"}"#);
            return Ok(true);
        };
        let Some(snapshot) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return Ok(true);
        };
        if snapshot.text.is_empty() && !self.committed_tail.buffer.is_empty() {
            trace::record(
                r#"{"kind":"ibus_manual_toggle_pending","stage":"waiting_nonempty_snapshot"}"#,
            );
            return Ok(true);
        }
        let expected =
            lay::text_edit::tail_chars(&self.committed_tail.buffer, plan.backspaces as usize);
        if snapshot.has_selection()
            || snapshot
                .suffix_before_cursor(plan.backspaces as usize)
                .as_deref()
                != Some(expected.as_str())
        {
            self.layout_gesture.pending_manual_toggle = false;
            self.layout_gesture.pending_manual_refresh_at = None;
            trace::record(
                r#"{"kind":"ibus_manual_toggle_pending","stage":"cancelled_snapshot_mismatch"}"#,
            );
            return Ok(true);
        }

        self.layout_gesture.pending_manual_toggle = false;
        self.layout_gesture.pending_manual_refresh_at = None;
        trace::record(r#"{"kind":"ibus_manual_toggle_pending","stage":"released_exact_snapshot"}"#);
        let _ = self.toggle_committed_tail_target(emitter).await?;
        Ok(true)
    }

    pub(super) async fn undo_last_ime_autocorrect(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<Option<bool>> {
        self.undo_last_ime_autocorrect_with_effect_progress(emitter)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn undo_last_ime_autocorrect_with_effect_progress(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> Result<Option<bool>, LocalExecutionFailure> {
        // The inverse can contain an asynchronous browser observation.
        // Keep its frame out of the enclosing IBus handoff state machine.
        Box::pin(self.undo_recorded_ime_autocorrect(
            emitter,
            false,
            Self::probe_firefox_spelling_origin,
        ))
        .await
    }

    pub(super) fn finish_ime_auto_undo_on_input(&mut self) {
        let Some(pending) = self.retire_pending_ime_auto_undo_on_input() else {
            return;
        };
        if self.confirmed_chrome_spelling_rejection(&pending) {
            // The staged inverse already exchanged original and replacement.
            let (restored, rejected) = ime_auto_undo_contexts(
                &pending.visible_tail,
                &pending.original,
                &pending.replacement,
            );
            self.record_reverted_system_apply(&restored, &rejected, pending.transition);
        }
    }

    pub(super) async fn undo_ime_autocorrect_on_backspace(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> Result<Option<bool>, LocalExecutionFailure> {
        Box::pin(self.undo_recorded_ime_autocorrect(
            emitter,
            true,
            Self::probe_firefox_spelling_origin,
        ))
        .await
    }

    pub(crate) fn recorded_pair_repeat_action(
        record: &crate::protocol::PendingImeAutoUndo,
    ) -> Option<lay::text_edit::EditAction> {
        let forward = record.boundary_forward_action.as_ref()?;
        if forward.recorded_boundary_source()? == record.replacement {
            forward.clone().with_committed_boundary_space()
        } else {
            lay::text_edit::plan_recorded_boundary_inverse(forward)
        }
    }

    // The literal-Space continuation supplies its old observation solely
    // for clients which omit the corrected field. A current, exact image of
    // that edit supersedes the fallback. Never transfer it to a manual turn.
    pub(crate) fn observed_pair_matches(
        &self,
        record: &crate::protocol::PendingImeAutoUndo,
        actual: &super::engine::SurroundingTextSnapshot,
    ) -> bool {
        let Some(prior) = record.recorded_boundary_precondition.as_ref() else {
            return false;
        };
        let len = record.original.chars().count();
        record.boundary_forward_action.is_some()
            && self.committed_tail.buffer == record.visible_tail
            && prior.snapshot.suffix_before_cursor(len).as_deref() == Some(&record.original)
            && super::state::surrounding_replacement_final_snapshot(
                Some(&prior.snapshot),
                len as u32,
                &record.replacement,
            )
            .as_ref()
                == Some(actual)
    }

    pub(crate) fn pair_result_observed(
        &self,
        record: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        self.committed_tail.pending_visible_postcondition.is_none()
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|actual| self.observed_pair_matches(record, actual))
    }

    pub(super) async fn undo_recorded_ime_autocorrect(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        complete_manual_layout: bool,
        read_pair_origin: impl FnOnce(
            &Self,
            &crate::protocol::PendingImeAutoUndo,
        ) -> Result<
            Option<Box<crate::kde::correction_return::DocumentReturn>>,
            &'static str,
        >,
    ) -> Result<Option<bool>, LocalExecutionFailure> {
        let fragment_word_mode = self.fragment_word_mode_return_needed();
        if let Some(prior) = self.current_recorded_boundary_precondition() {
            // An old snapshot cannot prove the live deletion endpoint
            // before a suffix. Require an actual IBus result there.
            if !prior.snapshot.unselected_end() {
                return Err(zbus::fdo::Error::Failed("Unconfirmed boundary caret".into()).into());
            }
            if !complete_manual_layout
                && !fragment_word_mode
                && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Gnome
            {
                Box::pin(self.observe_missing_gnome_pair()).await?;
            }
        }
        let boundary_elided_snapshot = self.pending_ime_auto_undo_uses_boundary_elided_snapshot();
        let causal_precondition_snapshot =
            self.pending_ime_auto_undo_uses_causal_precondition_snapshot();
        let recorded_precondition = self.current_recorded_boundary_precondition();
        let Some(mut pending) = self.take_pending_ime_auto_undo() else {
            return Ok(None);
        };
        if self.pair_result_observed(&pending) {
            pending.recorded_boundary_precondition = None;
        }
        // Backspace can undo the original correction, never a manual gesture.
        if complete_manual_layout
            && (pending.kde_repeat.is_some() || pending.gnome_repeat.is_some())
        {
            return Ok(None);
        }
        let (rejected_context, accepted_context) = ime_auto_undo_contexts(
            &self.committed_tail.buffer,
            &pending.original,
            &pending.replacement,
        );
        let target_layout_is_ru = lay::keyboard::preferred_layout_for_text(
            &pending.original,
            self.layout_gesture.layout_is_ru,
        );
        let expected_tail = VisibleTailSnapshot::new(
            VisibleTailSource::ImeCommittedTail,
            pending.replacement.clone(),
            Some(self.path.clone()),
            self.committed_tail.epoch,
        );
        let mut request = CommittedTailReplaceRequest::ime_auto_undo(
            pending.replacement.chars().count() as u32,
            pending.original.clone(),
        )
        .with_expected_tail(expected_tail)
        .with_boundary_elided_external_snapshot(boundary_elided_snapshot)
        .with_recorded_boundary_precondition(recorded_precondition);
        if complete_manual_layout || fragment_word_mode {
            request = request.with_caller_layout_postcondition();
        } else if !causal_precondition_snapshot
            && !boundary_elided_snapshot
            && self.kde_firefox_projection_inverse_mode(&pending)
        {
            request = request.with_ime_projection_return();
        }
        let split = pending.split_forward_action.as_deref();
        if let Some(forward) = split {
            // Only a Double Shift can use this one-shot inverse. After a
            // successful restore the usual manual toggle owns the next gesture.
            if complete_manual_layout
                || fragment_word_mode
                || boundary_elided_snapshot
                || causal_precondition_snapshot
                || pending.transition != lay::typing_cpu::ObservedSystemTransition::Correction
                || pending.boundary_forward_action.is_some()
            {
                return Ok(None);
            }
            let Some(action) = forward.action.recorded_split_inverse() else {
                return Ok(None);
            };
            if action.from_text() != pending.replacement || action.to_text() != pending.original {
                return Ok(None);
            }
            request = request.with_winner_action(action);
        }
        let mut pair_origin = None;
        if let Some(forward) = pending.boundary_forward_action.as_ref() {
            let action = if pending.gnome_repeat.is_some() {
                // The live GNOME pin is re-read below, before any write.
                Self::recorded_pair_repeat_action(&pending)
            } else if pending.kde_repeat.is_some() {
                self.confirmed_pair_repeat_action(&pending)
            } else {
                lay::text_edit::plan_recorded_boundary_inverse(forward)
            };
            let Some(action) = action else {
                return Ok(None);
            };
            if action.from_text() != pending.replacement || action.to_text() != pending.original {
                return Ok(None);
            }
            request = request.with_winner_action(action);
            // Capture the existing field identity before the first write can
            // cause a Reset. This is not permission to execute the request.
            if !complete_manual_layout && !fragment_word_mode && self.stock_pair_client() {
                let writer = self.client_context.writer_pair_view.as_ref();
                pair_origin = self.checked_pair_return_origin(&pending, |engine, record| {
                    if let Some(pin) = writer {
                        return Ok(Some(pin.clone()));
                    }
                    read_pair_origin(engine, record)
                })?;
                if writer.is_some() {
                    request.document_pair_range = pair_origin.clone();
                } else if let Some(pin) = pending
                    .kde_repeat
                    .as_ref()
                    .and_then(|r| r.document_origin_at_current_revision(self))
                    .filter(|pin| pin.range_only)
                {
                    // The pin just matched a fresh observation above. Only
                    // this recorded inverse may consume its absolute range.
                    request.document_pair_range = Some(Box::new(pin.clone()));
                    if let Some(origin) = pair_origin.as_mut() {
                        origin.range_only = true;
                    }
                }
            }
        }
        if causal_precondition_snapshot {
            request = request.with_causal_precondition_external_snapshot(pending.original.clone());
        }
        let gnome_origin = if !complete_manual_layout
            && split.is_none()
            && !fragment_word_mode
            && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Gnome
        {
            Box::pin(self.gnome_spelling_origin(&pending)).await
        } else {
            None
        };
        if pending.gnome_repeat.is_some() && gnome_origin.is_none() {
            return Ok(None);
        }
        let handled = match self
            .replace_committed_tail_with_effect_progress(emitter, request)
            .await
        {
            Ok(handled) => handled,
            Err(error) => {
                if (pending.boundary_forward_action.is_some() || split.is_some())
                    && error.receipt() == ExecutionReceipt::LocalIndeterminatePartial
                {
                    self.clear_pending_ime_auto_undo("paired_undo_indeterminate_partial");
                } else {
                    self.restore_pending_ime_auto_undo(pending);
                }
                return Err(error);
            }
        };
        if handled {
            if fragment_word_mode {
                Box::pin(self.complete_fragment_word_mode(emitter, target_layout_is_ru))
                    .await
                    .map_err(|source| {
                        LocalExecutionFailure::new(LocalEffectProgress::CommitDispatched, source)
                    })?;
            } else if complete_manual_layout {
                self.sync_layout_after_manual_toggle(&pending.original);
            }
            if pending
                .kde_repeat
                .as_ref()
                .is_none_or(|r| r.xim_spelling().is_some_and(|pin| pin.automatic))
                && pending.gnome_repeat.is_none()
                && (complete_manual_layout
                    || fragment_word_mode
                    || !self.defers_chrome_spelling_rejection(&pending))
            {
                self.record_reverted_system_apply(
                    &accepted_context,
                    &rejected_context,
                    pending.transition,
                );
            }
            if let Some(pin) = gnome_origin {
                self.stage_gnome_spelling(pending, pin);
                Box::pin(self.observe_gnome_result()).await;
            } else if !complete_manual_layout && !fragment_word_mode && split.is_none() {
                self.stage_kde_correction_return(pending, pair_origin);
            }
            trace::record(r#"{"kind":"ibus_auto_undo","status":"restored_exact_original"}"#);
            self.trace_key("double_shift_auto_undo", 0, 0, true, None);
            return Ok(Some(target_layout_is_ru));
        }
        self.restore_pending_ime_auto_undo(pending);
        Ok(None)
    }

    fn committed_tail_toggle_plan(&self) -> Option<lay::manual_toggle::ManualTogglePlan> {
        plan_manual_toggle(ManualToggleRequest {
            visible_tail: VisibleTail::ime_committed_tail(&self.committed_tail.buffer),
            current_layout_is_ru: self.layout_gesture.layout_is_ru,
            preserve_trailing_whitespace: true,
        })
    }

    pub(super) fn take_manual_toggle_autocorrect_suppression(&mut self) -> bool {
        use super::protocol::AutocorrectSuppression;

        let local = self.committed_tail.autocorrect_suppression.take();
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        let active_owner = state.active_path.as_deref() == Some(self.path.as_str());
        let now = std::time::Instant::now();
        let shared = state.autocorrect_suppression.clone();
        let suppress = match shared.as_ref() {
            Some(AutocorrectSuppression::CurrentWord(current_word)) => {
                let exact_local_match = local.as_ref() == shared.as_ref();
                active_owner
                    && exact_local_match
                    && current_word.owner_lease_identity
                        == self.client_context.runtime_owner_lease_identity
            }
            Some(AutocorrectSuppression::LegacyReplayV1) => active_owner,
            Some(AutocorrectSuppression::ExactReplay(identity)) => {
                active_owner && identity.path == self.path && now <= identity.expires_at
            }
            None => {
                active_owner
                    && matches!(local.as_ref(), Some(AutocorrectSuppression::LegacyReplayV1))
                    || active_owner
                        && matches!(
                            local.as_ref(),
                            Some(AutocorrectSuppression::ExactReplay(identity))
                                if identity.path == self.path && now <= identity.expires_at
                        )
            }
        };
        let must_clear_shared = match shared.as_ref() {
            Some(AutocorrectSuppression::CurrentWord(_)) => suppress,
            Some(AutocorrectSuppression::LegacyReplayV1) => active_owner,
            Some(AutocorrectSuppression::ExactReplay(identity)) => {
                active_owner && identity.path == self.path
            }
            None => false,
        };
        if must_clear_shared {
            state.autocorrect_suppression = None;
            state.suppression_revision = state.suppression_revision.wrapping_add(1);
        } else if suppress {
            state.suppression_revision = state.suppression_revision.wrapping_add(1);
        }
        suppress
    }
}

fn ime_auto_undo_contexts(
    visible_tail: &str,
    original: &str,
    replacement: &str,
) -> (String, String) {
    let rejected = visible_tail.to_string();
    let accepted = rejected
        .strip_suffix(replacement)
        .map(|prefix| format!("{prefix}{original}"))
        .unwrap_or_else(|| original.to_string());
    (rejected, accepted)
}

#[cfg(test)]
mod auto_undo_feedback_tests {
    use super::ime_auto_undo_contexts;

    #[test]
    fn undo_feedback_keeps_phrase_context_and_restores_only_tail() {
        let (rejected, accepted) =
            ime_auto_undo_contexts("обновлять модель по ход ", "ходу ", "ход ");
        assert_eq!(rejected, "обновлять модель по ход ");
        assert_eq!(accepted, "обновлять модель по ходу ");
    }
}

fn committed_tail_autocorrect_decision_is_authorized(
    decision: &lay::ime_correction::ActiveCompositionAutocorrectDecision,
) -> bool {
    decision.action.allow_apply()
}

fn autocorrect_replacement_has_one_trailing_space(replacement: &str) -> bool {
    let Some(stem) = replacement.strip_suffix(' ') else {
        return false;
    };
    !stem.is_empty() && !stem.ends_with(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::{
        autocorrect_replacement_has_one_trailing_space,
        committed_tail_autocorrect_decision_is_authorized, LayIbusEngine,
    };
    use crate::engine::SurroundingTextSnapshot;
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};
    use crate::protocol::{AutocorrectSuppression, ExactManualToggleSuppression};
    use lay::config::LayConfig;
    use lay::ime_correction::{
        decide_active_composition_autocorrect, ActiveCompositionAutocorrectRequest,
    };
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn engine() -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                auto_replace: true,
                typing_assist: true,
                auto_switch_layout: true,
                correction_safety: "experimental".to_string(),
                nanda_autocorrect: true,
                nanda_precognition: true,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        engine
    }

    #[test]
    fn space_autocorrect_requires_exactly_one_committed_boundary() {
        assert!(autocorrect_replacement_has_one_trailing_space("документы "));
        assert!(!autocorrect_replacement_has_one_trailing_space("документы"));
        assert!(!autocorrect_replacement_has_one_trailing_space(
            "документы  "
        ));
        assert!(!autocorrect_replacement_has_one_trailing_space(
            "документы\t "
        ));
    }

    #[test]
    fn stuck_completion_appends_suffix_to_tail_memory() {
        let mut engine = engine();
        for ch in "пров".chars() {
            engine.push_tail_char(ch);
        }

        engine.sync_tail_after_stuck_completion("ерка ");

        assert_eq!(engine.committed_tail.buffer, "проверка ");
        assert_eq!(engine.composition.preedit_fast.token(), "");
    }

    #[test]
    fn stuck_completion_is_an_authorized_ime_edit() {
        let source = include_str!("committed_tail.rs");
        assert!(
            source.contains("ibus-committed-tail-completion")
                && source.contains("accepted_text.clone()")
                && source.contains("make_ibus_text(committed_suffix.clone())"),
            "the proof must cover full token completion while CommitText emits only its suffix"
        );
    }

    #[test]
    fn manual_toggle_suppresses_next_boundary_autocorrect_once() {
        let mut engine = engine();
        engine.push_tail_char('x');
        assert!(engine.arm_current_word_autocorrect_suppression());

        assert!(engine.take_manual_toggle_autocorrect_suppression());
        assert!(!engine.take_manual_toggle_autocorrect_suppression());
    }

    #[test]
    fn manual_toggle_suppression_survives_engine_handoff() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine_a = LayIbusEngine::new(
            "/test/a".to_string(),
            Arc::clone(&shared),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        );
        assert!(engine_a.bind_focus_path());
        engine_a.push_tail_char('x');
        engine_a.publish_active_path_preserve_handoff(Instant::now() + Duration::from_millis(700));
        assert!(engine_a.arm_current_word_autocorrect_suppression());

        let mut engine_b = LayIbusEngine::new(
            "/test/b".to_string(),
            shared,
            false,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        );
        assert!(engine_b.bind_focus_path());

        assert!(engine_b.take_manual_toggle_autocorrect_suppression());
        assert!(!engine_b.take_manual_toggle_autocorrect_suppression());
    }

    #[test]
    fn expired_exact_manual_toggle_suppression_cannot_reach_a_later_space() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test/expired".to_string(),
            Arc::clone(&shared),
            true,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        let expired = ExactManualToggleSuppression {
            source_token: None,
            source_provenance: None,
            path: engine.path.clone(),
            epoch: 7,
            expires_at: Instant::now() - Duration::from_millis(1),
            owner_lease_identity: engine.client_context.runtime_owner_lease_identity,
            delivery_lease_identity: None,
            target_layout_is_ru: engine.layout_gesture.layout_is_ru,
            native_press_count: 0,
            held_boundary: None,
            original_tail: "x".to_string(),
            original_suffix: "x".to_string(),
            unchanged_prefix: String::new(),
            observed_external_prefix: None,
            replacement: "ч".to_string(),
        };
        engine.committed_tail.autocorrect_suppression =
            Some(AutocorrectSuppression::ExactReplay(expired.clone()));
        {
            let mut state = shared.lock().expect("lay ime state poisoned");
            state.autocorrect_suppression = Some(AutocorrectSuppression::ExactReplay(expired));
            state.suppression_revision = state.suppression_revision.wrapping_add(1);
        }

        assert!(!engine.take_manual_toggle_autocorrect_suppression());
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
        let state = shared.lock().expect("lay ime state poisoned");
        assert!(state.autocorrect_suppression.is_none());
    }

    #[test]
    fn committed_tail_toggle_plan_uses_visible_ime_tail_not_old_daemon_buffer() {
        let mut engine = engine();
        engine.committed_tail.buffer.push_str("вот ");
        engine.layout_gesture.layout_is_ru = true;

        let plan = engine.committed_tail_toggle_plan().expect("toggle plan");

        assert_eq!(plan.replacement, "djn ");
        assert_eq!(plan.backspaces, 4);
    }

    #[test]
    fn physical_double_shift_owner_committed_tail_waits_for_visible_postcondition() {
        let mut engine = engine();
        engine.layout_gesture.layout_is_ru = false;
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "ghjdthrf".to_string();
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ghjdthrf".to_string(), 8, 8));

        let mut builder = AtomicEffectBuilder::default();
        let mut output = EngineOutput::atomic(&mut builder);
        let target_is_ru = zbus::block_on(engine.toggle_committed_tail_target(&mut output))
            .expect("committed-tail manual toggle");

        assert_eq!(target_is_ru, Some(true));
        assert_eq!(builder.finish(true).0, PROPOSAL_FRAME_READY);
        assert_eq!(engine.committed_tail.buffer, "проверка");
        assert!(
            !engine.layout_gesture.layout_is_ru,
            "layout changed before client ACK"
        );
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ghjdthrf".to_string(), 8, 8));
        engine.observe_visible_postcondition();
        assert!(
            !engine.layout_gesture.layout_is_ru,
            "stale client text switched layout"
        );
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_some());

        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("проверка".to_string(), 8, 8));
        engine.observe_visible_postcondition();
        assert!(
            engine.layout_gesture.layout_is_ru,
            "confirmed replacement did not switch layout"
        );
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }

    #[test]
    fn pending_double_shift_releases_once_on_exact_new_engine_snapshot() {
        let mut engine = engine();
        engine.layout_gesture.layout_is_ru = false;
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "ghbdtn".to_string();
        engine.layout_gesture.pending_manual_toggle = true;
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ghbdtn".to_string(), 6, 6));
        let mut builder = AtomicEffectBuilder::default();
        let mut output = EngineOutput::atomic(&mut builder);

        assert!(zbus::block_on(
            engine.apply_pending_manual_toggle_after_surrounding_snapshot(&mut output)
        )
        .expect("pending toggle"));

        assert!(!engine.layout_gesture.pending_manual_toggle);
        assert_eq!(engine.committed_tail.buffer, "привет");
        assert_eq!(builder.finish(true).0, PROPOSAL_FRAME_READY);
    }

    #[test]
    fn pending_double_shift_cancels_on_unrelated_nonempty_snapshot() {
        let mut engine = engine();
        engine.layout_gesture.layout_is_ru = false;
        engine.client_context.surrounding_text_supported = true;
        engine.committed_tail.buffer = "ghbdtn".to_string();
        engine.layout_gesture.pending_manual_toggle = true;
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("другое".to_string(), 6, 6));
        let mut builder = AtomicEffectBuilder::default();
        let mut output = EngineOutput::atomic(&mut builder);

        assert!(zbus::block_on(
            engine.apply_pending_manual_toggle_after_surrounding_snapshot(&mut output)
        )
        .expect("mismatched pending toggle"));

        assert!(!engine.layout_gesture.pending_manual_toggle);
        assert_eq!(engine.committed_tail.buffer, "ghbdtn");
    }

    #[test]
    fn focus_reset_cancels_pending_double_shift() {
        let mut engine = engine();
        engine.layout_gesture.pending_manual_toggle = true;

        engine.reset_for_ibus_focus_change();

        assert!(!engine.layout_gesture.pending_manual_toggle);
    }

    #[test]
    fn committed_tail_preserves_winner_action_across_backend_boundary() {
        let source = include_str!("committed_tail.rs");

        assert!(
            source.contains("with_winner_action(decision.action)")
                && source.contains("with_expected_tail(expected_tail)"),
            "the IBus backend must carry the decision winner and its snapshot lease"
        );
    }

    #[test]
    fn committed_tail_space_autocorrect_keeps_decision_core_authority() {
        let cfg = LayConfig {
            text_backend: "ime".to_string(),
            auto_replace: true,
            typing_assist: true,
            auto_switch_layout: true,
            correction_safety: "experimental".to_string(),
            nanda_autocorrect: false,
            nanda_precognition: true,
            // This test owns the IBus/DecisionCore authority boundary, not the
            // availability or contents of the separately tested live L2 field.
            nanda_l2_phase_apply: false,
            ..LayConfig::default()
        };
        let config_identity =
            lay::lexical_authority_frame::LexicalAuthorityConfigIdentityV1::from_config(&cfg);
        let cursor = u32::try_from("прохоил".chars().count()).expect("test token length");
        let coordinates = lay::lexical_authority_frame::LexicalAuthorityCoordinatesV1::new(
            17,
            [19, 23],
            29,
            "прохоил".to_string(),
            String::new(),
            cursor,
            (cursor, cursor),
            "прохоил".to_string(),
            cursor,
            31,
            config_identity.identity_fingerprint(),
        );
        let frame = lay::lexical_authority_frame::LexicalAuthorityFrameV1::from_exact_parts(
            "/test".to_string(),
            Some("committed-tail-authority".to_string()),
            7,
            "прохоил".to_string(),
            String::new(),
            "прохоил".to_string(),
            true,
            true,
            lay::exact_layout_authority::FactoryEngineProfile::Ru,
            None,
            11,
            13,
            config_identity,
        )
        .with_coordinates(coordinates);
        let decision = decide_active_composition_autocorrect(ActiveCompositionAutocorrectRequest {
            text: "прохоил ",
            committed_tail: "прохоил",
            config: &cfg,
            lexical_authority_frame: Some(&frame),
            active_layout_is_ru: Some(true),
        })
        .expect("shared decision");

        assert_eq!(decision.replacement, "проходил ");
        assert!(
            committed_tail_autocorrect_decision_is_authorized(&decision),
            "Space autocorrect must not locally narrow DecisionCore authority to boundary/layout only"
        );
        assert_eq!(
            decision.action.transition().operator(),
            Some(lay::text_edit::TransitionOperator::ReplaceCurrentWord)
        );
        assert_eq!(decision.action.transition().verified(), Some(true));
        assert_eq!(decision.action.transition().changed_tokens(), Some(1));
        assert_eq!(
            decision.action.transition().left_context_changed(),
            Some(false)
        );
    }
}
