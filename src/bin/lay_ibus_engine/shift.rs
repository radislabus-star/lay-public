use zbus::fdo;

use lay::manual_toggle::{plan_manual_toggle, ManualToggleRequest};
use lay::text_edit::{
    authorize_backend_edit, plan_ime_manual_toggle_edit, plan_text_replacement, TextEditBackend,
    VisibleTail,
};

use super::engine::{LayIbusEngine, ManualToggleAuthority};
use super::output::EngineOutput;
use super::trace;
use super::window_interaction::{ExecutionReceipt, LocalEffectProgress, LocalExecutionFailure};

#[derive(Clone, Copy)]
pub(super) enum WordLayoutOrigin<'a> {
    Manual,
    Fragment(&'a lay::layout_fragments::FragmentLayoutRequest),
}

impl WordLayoutOrigin<'_> {
    pub(super) fn is_manual(self) -> bool {
        matches!(self, Self::Manual)
    }

    pub(super) fn matches_plan(self, plan: &lay::manual_toggle::ManualTogglePlan) -> bool {
        match self {
            Self::Manual => true,
            Self::Fragment(request) => {
                request.action().from_text() == plan.edit.original_token
                    && request.action().to_text() == plan.replacement
                    && request.target_layout_is_ru() == plan.target_layout_is_ru
            }
        }
    }
}

impl LayIbusEngine {
    pub(super) async fn manual_toggle_active_text_target(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<Option<bool>> {
        self.manual_toggle_active_text_target_with_disposition(emitter)
            .await
            .map(|(target, _)| target)
            .map_err(Into::into)
    }

    pub(super) fn manual_toggle_active_text_target_with_disposition<'a, 'out, 'bus>(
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
        // As in native_document's async boundary, keep the operation state out
        // of every enclosing input/protocol future; allocate only for a flip.
        Box::pin(self.request_word_layout_flip(emitter, WordLayoutOrigin::Manual))
    }

    pub(super) async fn request_word_layout_flip(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        origin: WordLayoutOrigin<'_>,
    ) -> Result<(Option<bool>, ExecutionReceipt), LocalExecutionFailure> {
        let owned_preedit_at_entry = self.context_owns_active_preedit_manual_toggle();
        if !origin.is_manual()
            && (!self.config.fragment_layout_autoflip
                || !self.config.auto_switch_layout
                || !self.content_allows_text_assistance()
                || self.committed_tail.autocorrect_suppression.is_some()
                || self.capture_fragment_layout_frame().is_none())
        {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        if !owned_preedit_at_entry && !self.composition.buffer.is_empty() && trace::enabled() {
            self.trace_marked_preedit_binding_refusal("manual_entry");
            trace::record(format!(
                "{{\"kind\":\"ibus_owned_preedit_manual_refusal\",\"sealed\":{},\"atomic\":{},\"sensitive\":{},\"exact_refresh\":{},\"selection\":{},\"legacy_owner\":{},\"exact_mirror\":{},\"visible\":{},\"dirty\":{},\"display_pending\":{},\"cursor_at_end\":{},\"replacement_selected\":{},\"scope_present\":{},\"token_present\":{},\"admission_present\":{},\"token_matches_scope\":{},\"token_current\":{}}}",
                self.context_handoff_sealed,
                self.atomic.active,
                self.content_is_sensitive(),
                self.client_context.exact_surrounding_refresh_available,
                self.client_context.surrounding_text_snapshot.as_ref().is_some_and(|snapshot| snapshot.has_selection()),
                self.composition.legacy_word_preedit_active,
                self.exact_owned_legacy_preedit_is_current(),
                self.composition.preedit_visible,
                self.composition.preedit_dirty,
                self.composition.preedit_display_only_pending,
                self.composition.cursor == self.composition.buffer.chars().count(),
                self.selected_precognition_replacement().is_some(),
                self.context_word_scope.is_some(),
                self.context_token.is_some(),
                self.context_admission.is_some(),
                self.context_word_scope.as_ref().zip(self.context_token.as_ref()).is_some_and(|(scope, token)| token.matches_word_scope(scope)),
                self.context_admission.as_ref().zip(self.context_token.as_ref()).is_some_and(|(admission, token)| admission.revalidate(token)),
            ));
        }
        if origin.is_manual()
            && self
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .is_some_and(|p| p.gnome_spelling_return.is_some())
            && !Box::pin(self.observe_pending_gnome_spelling()).await
        {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        // A staged KDE spelling return owns its result until observed.
        // A missing snapshot, selection or focus timeout never authorizes
        // a second edit through the old word buffer or an exact-tail handoff.
        if origin.is_manual()
            && self
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .is_some_and(|p| p.kde_correction_return.is_some())
        {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        // Deferral may discard a stale spelling record. That must never
        // reinterpret the very same gesture as a layout conversion.
        let gnome_spelling_only = origin.is_manual() && self.has_gnome_repeat();
        let unknown_manual =
            origin.is_manual() && !self.context_word_is_known() && !owned_preedit_at_entry;
        if unknown_manual && gnome_spelling_only && !self.gnome_spelling_inverse_is_current() {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        let inverse_only = unknown_manual
            && (self.reset_projection_inverse_is_current()
                || self.stock_spelling_repeat_is_current()
                || self.stock_boundary_inverse_is_current());
        if inverse_only && !self.kde_firefox_xrdp_projection_client() {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        if unknown_manual && !inverse_only && !gnome_spelling_only {
            self.clear_preedit_completion_state();
            if self.context_allows_manual_toggle() {
                // An explicit request uses a proved terminal suffix or a
                // complete actual native range. Neither grants KnownStart or
                // enters auto-undo, active composition or daemon delegation.
                trace::record(if self.native_manual_word_is_current() {
                    r#"{"kind":"ibus_manual_toggle_dispatch","source":"native_document","executor":"native_exact_range_commit"}"#
                } else {
                    r#"{"kind":"ibus_manual_toggle_dispatch","source":"observed_terminal_suffix","executor":"terminal_erase_commit"}"#
                });
                return self
                    .toggle_committed_tail_target_with_disposition(emitter)
                    .await;
            }
            if self.context_reset_rereceipt_manual_wait_allowed()
                && self.client_context.surrounding_text_supported
                && self.client_context.surrounding_text_snapshot.is_none()
            {
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_pending","stage":"browser_reset_waiting_exact_snapshot"}"#,
                );
                return self
                    .toggle_committed_tail_target_with_disposition(emitter)
                    .await;
            }
            if self.gtk_word_range_current() {
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_dispatch","source":"observed_suffix_ime_committed_tail","executor":"native_exact_range_commit"}"#,
                );
                return self
                    .toggle_committed_tail_target_with_disposition(emitter)
                    .await;
            }
            let reset_rereceipt_bound =
                self.consume_context_reset_rereceipt_for_exact_manual_handoff();
            let exact_manual_snapshot = self.exact_snapshot_manual_source_is_current();
            if (reset_rereceipt_bound
                || self.context_observed_suffix_exact_manual_handoff_allowed()
                || exact_manual_snapshot)
                && self.manual_toggle_authority() == ManualToggleAuthority::ImeCommittedTail
            {
                let delete_chars = self.last_tail_token_text().chars().count() as u32;
                if self.text_target_edit_route(delete_chars)
                    == super::window_interaction::TextTargetEditRoute::ExactSurroundingText
                {
                    if !exact_manual_snapshot {
                        self.prepare_exact_manual_toggle_layout_handoff();
                    }
                    if !self.exact_manual_toggle_handoff_is_live() {
                        return Ok((None, ExecutionReceipt::Rejected));
                    }
                    trace::record(
                        r#"{"kind":"ibus_manual_toggle_delegation","source":"observed_suffix_ime_committed_tail"}"#,
                    );
                    self.trace_key(
                        "double_shift_defer_exact_observed_ime_tail",
                        0,
                        0,
                        false,
                        None,
                    );
                    return Ok((None, ExecutionReceipt::DelegatedExactImeTail));
                }
            }
            return Ok((None, ExecutionReceipt::Rejected));
        }
        // PROTECTED USER CONTRACT: an immediate double Shift after autocorrect
        // restores the exact recorded input before any layout/manual toggle.
        // Keep this first; typing_transition_authority_contract enforces order.
        let transferred_only = origin.is_manual() && self.has_transferred_kde_inverse();
        if origin.is_manual() && self.defer_pending_ime_auto_undo_until_visible() {
            trace::record_auto_undo_retry("requested_exact_snapshot");
            if let Some(connection) = emitter.connection() {
                connection
                    .emit_signal(
                        None::<&str>,
                        self.path.as_str(),
                        "org.freedesktop.IBus.Engine",
                        "RequireSurroundingText",
                        &(),
                    )
                    .await
                    .map_err(|error| {
                        LocalExecutionFailure::new(
                            LocalEffectProgress::SurroundingTextRequested,
                            fdo::Error::Failed(error.to_string()),
                        )
                    })?;
            } else {
                trace::record_auto_undo_retry("atomic_waiting_exact_snapshot");
            }
            // The IME owns the pending rollback. Keep the daemon from replaying
            // a second route while SetSurroundingText confirms the exact tail.
            return Ok((
                Some(self.layout_gesture.layout_is_ru),
                ExecutionReceipt::LocalPending,
            ));
        }
        let spelling_only = origin.is_manual()
            && (gnome_spelling_only
                || self.has_manual_spelling_line()
                || (self.current_closed_manual_document()
                    && self.owned_spelling_inverse().is_some()));
        if origin.is_manual() {
            if let Some(target_layout_is_ru) = self
                .undo_last_ime_autocorrect_with_effect_progress(emitter)
                .await?
            {
                return Ok((Some(target_layout_is_ru), ExecutionReceipt::LocalComplete));
            }
        }
        if inverse_only
            || transferred_only
            || spelling_only
            || self.client_context.writer_pair_view.is_some()
        {
            // Only the recorded inverse is authorized by this receipt.
            // Failure must not fall through to a newly inferred edit.
            return Ok((None, ExecutionReceipt::Rejected));
        }
        let authority = self.manual_toggle_authority();
        match authority {
            ManualToggleAuthority::ImeCommittedTail => {
                if origin.is_manual() && self.gtk_word_range_current() {
                    trace::record(
                        r#"{"kind":"ibus_manual_toggle_dispatch","source":"ime_committed_tail","executor":"native_exact_range_commit"}"#,
                    );
                    return self
                        .toggle_committed_tail_target_with_disposition(emitter)
                        .await;
                }
                if self.terminal_committed_tail_executor_available()
                    || self.native_manual_word_is_current()
                    || self.atomic.speculation && !emitter.is_legacy()
                    || !origin.is_manual()
                {
                    trace::record(if !origin.is_manual() {
                        r#"{"kind":"ibus_fragment_layout_dispatch","source":"ime_committed_tail","executor":"existing_automatic_tail_operation"}"#
                    } else if self.atomic.speculation {
                        r#"{"kind":"ibus_manual_toggle_dispatch","source":"ime_committed_tail","executor":"atomic_frame"}"#
                    } else if self.native_manual_word_is_current() {
                        r#"{"kind":"ibus_manual_toggle_dispatch","source":"ime_committed_tail","executor":"native_exact_range_commit"}"#
                    } else {
                        r#"{"kind":"ibus_manual_toggle_dispatch","source":"ime_committed_tail","executor":"terminal_erase_commit"}"#
                    });
                    return if origin.is_manual() {
                        self.toggle_committed_tail_target_with_disposition(emitter)
                            .await
                    } else {
                        self.toggle_committed_tail_target_from(emitter, origin)
                            .await
                    };
                }
                self.prepare_exact_manual_toggle_layout_handoff();
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_delegation","source":"ime_committed_tail"}"#,
                );
                self.trace_key("double_shift_defer_exact_ime_tail", 0, 0, false, None);
                return Ok((None, ExecutionReceipt::DelegatedExactImeTail));
            }
            ManualToggleAuthority::DaemonWordBuffer => {
                if !origin.is_manual() {
                    return Ok((None, ExecutionReceipt::Rejected));
                }
                self.defer_committed_tail_manual_toggle_to_daemon();
                trace::record(
                    r#"{"kind":"ibus_manual_toggle_delegation","source":"daemon_word_buffer"}"#,
                );
                self.trace_key("double_shift_defer_to_daemon", 0, 0, false, None);
                return Ok((None, ExecutionReceipt::DelegatedDaemonBuffer));
            }
            ManualToggleAuthority::ImeActiveComposition => {}
        }
        let Some(mut plan) = plan_manual_toggle(ManualToggleRequest {
            visible_tail: VisibleTail::ime_active_composition(&self.composition.buffer),
            current_layout_is_ru: self.layout_gesture.layout_is_ru,
            preserve_trailing_whitespace: false,
        }) else {
            return Ok((None, ExecutionReceipt::Rejected));
        };
        if !origin.matches_plan(&plan) {
            return Ok((None, ExecutionReceipt::Rejected));
        }
        plan.suppress_next_autocorrect = origin.is_manual();
        if !origin.is_manual()
            && !owned_preedit_at_entry
            && self.layout_gesture.layout_is_ru
                != self
                    .client_context
                    .factory_engine_profile
                    .initial_layout_is_ru()
        {
            // This legacy commit would itself finish a previous mode by
            // switching engines. Do not dispatch it from an open-word trigger.
            return Ok((None, ExecutionReceipt::Rejected));
        }
        if origin.is_manual() && self.content_allows_personalization() {
            trace::record_manual_toggle_plan(&plan);
        }
        let original = self.composition.buffer.clone();
        let Some(replacement_plan) = plan_text_replacement(&original, &plan.replacement) else {
            return Ok((None, ExecutionReceipt::Rejected));
        };
        let action = match origin {
            WordLayoutOrigin::Manual => {
                plan_ime_manual_toggle_edit(&original, &plan.replacement, replacement_plan)
            }
            WordLayoutOrigin::Fragment(request) => request.action().clone(),
        };
        if self.content_allows_personalization() {
            lay::action_log::record_candidate_edit_action_before_apply(
                &action,
                lay::action_log::MutationLogRoute::IME_ACTIVE_COMPOSITION,
                None,
            );
        }
        let Some(authorized_edit) =
            authorize_backend_edit(TextEditBackend::Ime, action).into_authorized()
        else {
            trace::record(r#"{"kind":"ibus_manual_toggle_authorization_blocked"}"#);
            return Ok((None, ExecutionReceipt::Rejected));
        };
        if owned_preedit_at_entry && !self.context_owns_active_preedit_manual_toggle() {
            trace::record(r#"{"kind":"ibus_manual_toggle_owned_preedit_stale"}"#);
            return Ok((None, ExecutionReceipt::Rejected));
        }
        if self.config.auto_switch_layout && owned_preedit_at_entry {
            self.replace_verified_owned_preedit(
                emitter,
                authorized_edit,
                plan.target_layout_is_ru,
                plan.suppress_next_autocorrect,
            )
            .await
            .map_err(|source| {
                LocalExecutionFailure::new(LocalEffectProgress::CursorOrPreedit, source)
            })?;
            self.trace_key(
                if origin.is_manual() {
                    "double_shift_owned_preedit_input_mode"
                } else {
                    "letter_fragment_owned_preedit_input_mode"
                },
                0,
                0,
                true,
                None,
            );
            return Ok((
                Some(plan.target_layout_is_ru),
                ExecutionReceipt::LocalComplete,
            ));
        }
        self.commit_verified_active_composition(
            emitter,
            authorized_edit,
            plan.suppress_next_autocorrect,
        )
        .await
        .map_err(|source| {
            LocalExecutionFailure::new(LocalEffectProgress::CursorOrPreedit, source)
        })?;
        self.retire_legacy_word_preedit_ownership_if_empty();
        if origin.is_manual() {
            self.sync_layout_after_manual_toggle(&plan.replacement);
        } else {
            Box::pin(self.complete_fragment_word_mode(emitter, plan.target_layout_is_ru))
                .await
                .map_err(|source| {
                    LocalExecutionFailure::new(LocalEffectProgress::CommitDispatched, source)
                })?;
        }
        if origin.is_manual() {
            self.trace_key("double_shift_commit", 0, 0, true, None);
        } else {
            self.trace_key("letter_fragment_commit", 0, 0, true, None);
        }
        Ok((
            Some(plan.target_layout_is_ru),
            ExecutionReceipt::LocalComplete,
        ))
    }

    fn defer_committed_tail_manual_toggle_to_daemon(&mut self) {
        self.arm_local_legacy_replay_autocorrect_suppression();
    }
}

#[cfg(test)]
mod tests {
    use super::LayIbusEngine;
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};

    #[test]
    fn deferring_committed_tail_toggle_suppresses_next_boundary_autocorrect() {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );

        engine.defer_committed_tail_manual_toggle_to_daemon();

        assert!(matches!(
            engine.committed_tail.autocorrect_suppression.as_ref(),
            Some(crate::protocol::AutocorrectSuppression::LegacyReplayV1)
        ));
    }

    #[test]
    fn pending_undo_precedes_unproven_committed_tail_delegation() {
        let source = include_str!("shift.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let delegation = production
            .find("ManualToggleAuthority::DaemonWordBuffer =>")
            .expect("proven-output delegation");
        let pending_undo = production
            .find("defer_pending_ime_auto_undo_until_visible")
            .expect("pending undo route");

        assert!(pending_undo < delegation);
    }

    #[test]
    fn physical_double_shift_splits_terminal_commit_from_surrounding_text_replay() {
        let source = include_str!("shift.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let committed_tail_arm = production
            .split("ManualToggleAuthority::ImeCommittedTail =>")
            .nth(1)
            .expect("IME committed-tail authority arm")
            .split("ManualToggleAuthority::DaemonWordBuffer =>")
            .next()
            .expect("daemon authority arm follows committed-tail arm");

        assert!(committed_tail_arm.contains("terminal_committed_tail_executor_available"));
        assert!(
            committed_tail_arm.contains("toggle_committed_tail_target_with_disposition(emitter)")
        );
        assert!(committed_tail_arm.contains("prepare_exact_manual_toggle_layout_handoff"));
        assert!(!committed_tail_arm.contains("defer_committed_tail_manual_toggle_to_daemon"));
        assert!(committed_tail_arm.contains("ime_committed_tail"));
    }

    #[test]
    fn terminal_committed_tail_double_shift_uses_one_ime_output_frame() {
        let mut engine = LayIbusEngine::new(
            "/test/terminal".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        engine.client_context.content_purpose = 10;
        engine.client_context.cursor_cell_width = 11;
        engine.client_context.surrounding_text_supported = false;
        engine.committed_tail.buffer = "rjvvbn".to_string();

        let mut builder = AtomicEffectBuilder::default();
        let mut output = EngineOutput::atomic(&mut builder);
        let target_is_ru = zbus::block_on(engine.manual_toggle_active_text_target(&mut output))
            .expect("terminal Double Shift");
        let (status, effects) = builder.finish(true);

        assert_eq!(target_is_ru, Some(true));
        assert_eq!(status, PROPOSAL_FRAME_READY);
        assert_eq!(
            effects.len(),
            1,
            "terminal replacement must be one commit frame"
        );
        assert_eq!(engine.committed_tail.buffer, "коммит");
        assert!(engine.layout_gesture.layout_is_ru);
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }

    #[test]
    fn terminal_committed_tail_double_shift_round_trips_and_preserves_boundary() {
        let mut engine = LayIbusEngine::new(
            "/test/terminal-round-trip".to_string(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            LayConfig::default(),
        );
        engine.client_context.content_purpose = 10;
        engine.client_context.cursor_cell_width = 11;
        engine.client_context.surrounding_text_supported = false;
        engine.committed_tail.buffer = "rjvvbn ".to_string();

        for (expected_text, expected_layout_is_ru) in [("коммит ", true), ("rjvvbn ", false)]
        {
            let mut builder = AtomicEffectBuilder::default();
            let mut output = EngineOutput::atomic(&mut builder);
            let target_is_ru = zbus::block_on(engine.manual_toggle_active_text_target(&mut output))
                .expect("terminal Double Shift round trip");
            let (status, effects) = builder.finish(true);

            assert_eq!(target_is_ru, Some(expected_layout_is_ru));
            assert_eq!(status, PROPOSAL_FRAME_READY);
            assert_eq!(effects.len(), 1);
            assert_eq!(engine.committed_tail.buffer, expected_text);
            assert_eq!(engine.layout_gesture.layout_is_ru, expected_layout_is_ru);
        }
    }

    #[test]
    fn active_composition_toggle_defers_state_mutation_to_commit_owner() {
        let source = include_str!("shift.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("self.composition.buffer = plan.replacement"));
        assert!(!production.contains("replace_last_tail_token_text(&plan.replacement"));
        assert!(production.contains("commit_verified_active_composition("));
    }

    #[test]
    fn active_composition_toggle_uses_one_typed_ime_authority() {
        let plan = lay::text_edit::plan_text_replacement("ghbdtn", "привет")
            .expect("manual toggle replacement plan");
        let action = lay::text_edit::plan_ime_manual_toggle_edit("ghbdtn", "привет", plan);
        let edit =
            lay::text_edit::authorize_backend_edit(lay::text_edit::TextEditBackend::Ime, action)
                .into_authorized()
                .expect("manual toggle must be authorized");

        assert_eq!(edit.backend(), lay::text_edit::TextEditBackend::Ime);
        assert_eq!(edit.action().from_text(), "ghbdtn");
        assert_eq!(edit.action().to_text(), "привет");
    }
}
