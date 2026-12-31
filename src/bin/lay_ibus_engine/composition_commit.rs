use super::output::EngineOutput;
use std::time::Instant;
use zbus::fdo;

use super::engine::LayIbusEngine;
use super::text::make_ibus_text;
use super::trace;
use lay::text_edit::AuthorizedEdit;

enum ActiveCompositionAuthority {
    UserInput,
    VerifiedEdit(Box<AuthorizedEdit>),
}

pub(super) struct ActiveCompositionCommit {
    with_space: bool,
    suffix: String,
    sync_layout: bool,
    autocorrect: bool,
}

impl ActiveCompositionCommit {
    pub(super) fn plain() -> Self {
        Self {
            with_space: false,
            suffix: String::new(),
            sync_layout: false,
            autocorrect: false,
        }
    }

    pub(super) fn with_space() -> Self {
        Self {
            with_space: true,
            suffix: String::new(),
            sync_layout: true,
            // Space only finalizes active IME composition. The verified
            // autocorrect route is committed-tail Space, while IME candidates
            // are accepted explicitly through Tab/Alt.
            autocorrect: false,
        }
    }

    pub(super) fn with_space_in_current_layout() -> Self {
        Self {
            sync_layout: false,
            ..Self::with_space()
        }
    }
}

impl LayIbusEngine {
    pub(super) async fn commit_verified_active_composition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        authorized_edit: AuthorizedEdit,
        protect_current_word: bool,
    ) -> fdo::Result<()> {
        let text = authorized_edit.action().to_text().to_string();
        self.commit_authorized_active_composition_text(
            emitter,
            text,
            false,
            false,
            protect_current_word,
            ActiveCompositionAuthority::VerifiedEdit(Box::new(authorized_edit)),
        )
        .await
    }

    pub(super) async fn commit_active_composition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        request: ActiveCompositionCommit,
    ) -> fdo::Result<()> {
        self.commit_active_composition_with_suffix(
            emitter,
            request.with_space,
            &request.suffix,
            request.sync_layout,
            request.autocorrect,
            false,
            ActiveCompositionAuthority::UserInput,
        )
        .await
    }

    pub(super) async fn accept_completion(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        with_space: bool,
    ) -> fdo::Result<bool> {
        let transient_append_suffix = if with_space {
            self.context_reset_rereceipt_visible_append_suffix()
        } else {
            None
        };
        if !self.context_word_is_known()
            && !(self.context_observed_suffix_readout_is_current()
                && (self.composition.preedit_visible || self.composition.auxiliary_visible)
                && self.selected_precognition_replacement().is_none())
            && !self.context_owns_active_preedit_append_completion()
            && transient_append_suffix.is_none()
        {
            self.clear_preedit_completion_state();
            return Ok(false);
        }
        if transient_append_suffix.is_none() && self.retire_pending_precognition(emitter).await? {
            return Ok(false);
        }
        if let Err(revision) = self.check_kde_hint_visibility() {
            self.withdraw_competing_hint();
            self.composition.auxiliary_visible = false;
            Box::pin(self.withdraw_departed_inline_offer(revision)).await?;
            return Ok(false);
        }
        if self.composition.buffer.is_empty() {
            if self
                .accept_stuck_tail(emitter, with_space, transient_append_suffix)
                .await?
            {
                return Ok(true);
            }
            return Ok(false);
        }

        let replacement = self
            .selected_precognition_replacement()
            .map(ToOwned::to_owned);
        let suffix = self.selected_visible_completion_suffix();
        if replacement.is_none() && suffix.is_empty() {
            return Ok(false);
        }

        let accepted_word =
            replacement.unwrap_or_else(|| format!("{}{}", self.composition.buffer, suffix));
        let typed_prefix = self.composition.buffer.clone();
        let accepted_text = if with_space {
            format!("{accepted_word} ")
        } else {
            accepted_word.clone()
        };
        let action = lay::text_edit::plan_ime_candidate_accept_edit(
            "ibus-active-composition-candidate-accept",
            900,
            self.composition.buffer.clone(),
            accepted_text.clone(),
        );
        lay::action_log::record_candidate_edit_action_before_apply(
            &action,
            lay::action_log::MutationLogRoute::IME_ACTIVE_COMPOSITION,
            None,
        );
        let backend_action =
            lay::text_edit::authorize_backend_edit(lay::text_edit::TextEditBackend::Ime, action);
        let Some(authorized_edit) = backend_action.into_authorized() else {
            trace::record(r#"{"kind":"ibus_completion_accept_blocked"}"#);
            return Ok(false);
        };
        let context_tail = self
            .committed_tail
            .buffer
            .strip_suffix(&typed_prefix)
            .unwrap_or(self.committed_tail.buffer.as_str())
            .trim_end()
            .to_string();
        trace::record_completion_accept(
            "active_composition",
            accepted_word
                .chars()
                .count()
                .saturating_sub(self.composition.buffer.chars().count()),
            with_space,
        );
        self.commit_authorized_active_composition_text(
            emitter,
            accepted_text,
            false,
            false,
            !with_space,
            ActiveCompositionAuthority::VerifiedEdit(Box::new(authorized_edit)),
        )
        .await?;
        self.arm_pending_ime_completion_learning(
            context_tail,
            typed_prefix,
            accepted_word,
            with_space,
        );
        Ok(true)
    }

    pub(super) async fn accept_completion_with_space(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        let handled = self.accept_completion(emitter, true).await?;
        self.trace_key("alt_accept", 0, 0, handled, None);
        Ok(handled)
    }

    pub(super) async fn commit_managed_passthrough_char(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        ch: char,
        keycode: u32,
    ) -> fdo::Result<()> {
        if !ch.is_whitespace() {
            self.rebind_managed_word_start_before_first_commit();
        }
        let prior_suffix_frame = ch
            .is_alphabetic()
            .then(|| self.capture_managed_inline_suffix_before_literal(emitter))
            .flatten();
        let withdrew_prior_suffix = if let Some(frame) = prior_suffix_frame {
            let current = |engine: &Self| engine.precognition_identity_matches(&frame);
            let withdrawal = Box::pin(self.withdraw_retired_prediction(emitter, &current)).await;
            if !current(self) {
                return Err(fdo::Error::Failed(
                    "managed literal field changed before CommitText".into(),
                ));
            }
            // Keep normal literal delivery independent of presentation errors.
            withdrawal.is_ok() && !self.composition.preedit_visible
        } else {
            false
        };
        let observed_boundary_source = self.capture_stock_observed_boundary_source(ch);
        let diagnostic_started = trace::diagnostics_enabled_cached().then(Instant::now);
        self.trace_client_output_metadata(
            "commit",
            "before",
            diagnostic_started,
            None,
            Some(ch == ' '),
            None,
        );
        let result = emitter.commit_text(make_ibus_text(ch.to_string())).await;
        self.trace_client_output_metadata(
            "commit",
            "after",
            diagnostic_started,
            Some(result.is_ok()),
            Some(ch == ' '),
            None,
        );
        result.map_err(|e| fdo::Error::Failed(e.to_string()))?;
        // The actual CommitText has succeeded. Register its existing release
        // pairing before synchronous display refresh, never before the effect.
        let press_was_held = self
            .layout_gesture
            .handled_press_keycodes
            .contains(&keycode);
        self.remember_handled_press(keycode, true);
        self.committed_tail.last_commit_at = Some(Instant::now());
        self.push_tail_char(ch);
        self.committed_tail.observed_boundary_source = observed_boundary_source;
        self.client_context.managed_commit_snapshot_floor = (!ch.is_whitespace()).then_some(
            super::window_interaction::ManagedCommitSnapshotFloor {
                focus_serial: self.client_context.focus_serial,
                runtime_owner_lease_identity: self.client_context.runtime_owner_lease_identity,
                layout_generation: self.layout_gesture.layout_generation,
                tail_epoch: self.committed_tail.epoch,
                observation_revision: self.client_context.surrounding_observation_revision,
                keycode,
                reset_echo_available: true,
            },
        );
        if !ch.is_whitespace() {
            self.arm_managed_commit_reset_echo();
        }
        let display_frame = self.capture_input_frame_identity();
        if !ch.is_whitespace() {
            let correction_frame = self.capture_space_autocorrect_frame_identity();
            if let Some(identity) = correction_frame.as_ref() {
                self.schedule_space_autocorrect_prefetch(identity);
            } else {
                let reason = self
                    .managed_word_start_invalid_reason()
                    .unwrap_or("other_frame");
                super::trace::record(format!(
                    r#"{{"kind":"ibus_managed_word_start","stage":"space_frame_absent","reason":"{reason}","tail_epoch":{},"tail_chars":{}}}"#,
                    self.committed_tail.epoch,
                    self.committed_tail.buffer.chars().count(),
                ));
            }
        } else {
            self.invalidate_space_autocorrect_path();
        }
        let refresh = if withdrew_prior_suffix
            && display_frame.is_none()
            && self.defer_inactive_completion_until_release(emitter)
        {
            // The real post-commit snapshot may still be in flight. Preserve
            // the remembered target in the existing inactive release fence.
            Ok(())
        } else {
            self.refresh_precognition_after_visible_input(emitter, display_frame)
                .await
        };
        if refresh.is_err() && !press_was_held {
            self.consume_handled_release(keycode);
        }
        refresh?;
        Ok(())
    }

    pub(super) async fn observe_terminal_passthrough_char(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        ch: char,
    ) -> fdo::Result<()> {
        self.begin_terminal_span(ch);
        if self.gnome_terminal_suffix_view() {
            self.prepare_gnome_terminal_cell(ch);
        } else {
            self.observe_kde_native_terminal_input_mode(ch);
        }
        self.observe_native_restoration_letter(ch);
        self.push_tail_char(ch);
        let frame = self
            .capture_input_frame_identity()
            .or_else(|| self.capture_observed_suffix_display_frame());
        // The same observation closes an ordinary Legacy Space boundary.
        // Its local tail is not a client receipt or an owned text append.
        if ch.is_whitespace() {
            self.invalidate_space_autocorrect_path();
        }
        self.refresh_precognition_after_visible_input(emitter, frame)
            .await
    }

    /// Finalizes the currently active IME preedit composition.
    ///
    /// This is intentionally separate from `replace_committed_tail()`: this
    /// path commits text that the client still treats as live preedit, while
    /// committed-tail replacement edits text that is already in the widget.
    #[expect(
        clippy::too_many_arguments,
        reason = "keep the reviewed composition options and explicit word authority separate"
    )]
    async fn commit_active_composition_with_suffix(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        with_space: bool,
        suffix: &str,
        sync_layout: bool,
        autocorrect: bool,
        protect_current_word: bool,
        authority: ActiveCompositionAuthority,
    ) -> fdo::Result<()> {
        let mut text = self.composition.buffer.clone();
        text.push_str(suffix);
        if with_space {
            text.push(' ');
        }
        self.commit_authorized_active_composition_text(
            emitter,
            text,
            sync_layout,
            autocorrect,
            protect_current_word,
            authority,
        )
        .await
    }

    async fn commit_authorized_active_composition_text(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        mut text: String,
        sync_layout: bool,
        autocorrect: bool,
        protect_current_word: bool,
        mut authority: ActiveCompositionAuthority,
    ) -> fdo::Result<()> {
        let started_at = Instant::now();
        if !authority.matches_text(&text) {
            trace::record(r#"{"kind":"ibus_active_composition_authorized_text_mismatch"}"#);
            return Ok(());
        }
        let decision_started_at = Instant::now();
        if autocorrect {
            if let Some(decision) = self.decide_active_composition_autocorrect(&text) {
                lay::action_log::record_candidate_edit_action_before_apply(
                    &decision.action,
                    lay::action_log::MutationLogRoute::IME_ACTIVE_COMPOSITION,
                    decision.input_gate.clone(),
                );
                let backend_action = lay::text_edit::authorize_backend_edit(
                    lay::text_edit::TextEditBackend::Ime,
                    decision.action,
                );
                if let Some(edit) = backend_action.into_authorized() {
                    text = edit.action().to_text().to_string();
                    authority = ActiveCompositionAuthority::VerifiedEdit(Box::new(edit));
                } else {
                    trace::record(r#"{"kind":"ibus_active_composition_autocorrect_blocked"}"#);
                }
            }
        }
        let decision_ms = decision_started_at.elapsed().as_micros() as u64;
        if !authority.matches_text(&text) {
            trace::record(r#"{"kind":"ibus_active_composition_authorized_text_mismatch"}"#);
            return Ok(());
        }
        let verified_edit = match &authority {
            ActiveCompositionAuthority::UserInput => None,
            ActiveCompositionAuthority::VerifiedEdit(edit) => Some(edit.as_ref()),
        };
        let owned_space_expectation =
            self.owned_preedit_space_commit_expectation(&text, verified_edit);
        let output_started_at = Instant::now();
        if let Err(error) = emitter.commit_text(make_ibus_text(text.clone())).await {
            let _ = self.update_composition_preedit(emitter).await;
            return Err(fdo::Error::Failed(error.to_string()));
        }
        let output_ms = output_started_at.elapsed().as_micros() as u64;
        // CommitText must finish the live composition before its presentation
        // is retired. A later clear failure must not retain already sent text.
        let clear_started_at = Instant::now();
        let clear_result = self.clear_preedit(emitter).await;
        let clear_us = clear_started_at.elapsed().as_micros() as u64;
        if sync_layout
            || self.layout_gesture.layout_is_ru
                != self
                    .client_context
                    .factory_engine_profile
                    .initial_layout_is_ru()
        {
            self.sync_layout_after_committed_text(&text, "active_composition");
        }
        self.sync_tail_after_active_composition_commit(&text);
        self.composition.buffer.clear();
        self.composition.cursor = 0;
        if protect_current_word {
            self.arm_current_word_autocorrect_suppression();
        }
        if let Some(expected) = owned_space_expectation {
            self.arm_owned_preedit_space_visible_postcondition(Instant::now(), expected);
        } else {
            self.arm_visible_postcondition(Instant::now());
        }
        if text.ends_with(char::is_whitespace) {
            self.close_precognition_word_boundary();
            self.retire_current_word_autocorrect_suppression();
        }
        self.committed_tail.last_commit_at = Some(Instant::now());
        trace::record_ime_commit(
            decision_ms,
            clear_us,
            output_ms,
            started_at.elapsed().as_micros() as u64,
        );
        clear_result
    }

    fn decide_active_composition_autocorrect(
        &self,
        text: &str,
    ) -> Option<lay::ime_correction::ActiveCompositionAutocorrectDecision> {
        let lexical_authority_frame = self
            .capture_input_frame_identity()
            .map(|identity| identity.lexical_authority_frame());
        lay::ime_correction::decide_active_composition_autocorrect(
            lay::ime_correction::ActiveCompositionAutocorrectRequest {
                text,
                committed_tail: &self.committed_tail.buffer,
                config: &self.config,
                lexical_authority_frame: lexical_authority_frame.as_ref(),
                active_layout_is_ru: Some(self.layout_gesture.layout_is_ru),
            },
        )
    }

    fn sync_tail_after_active_composition_commit(&mut self, text: &str) {
        self.sync_tail_after_composition_commit(text);
    }
}

impl ActiveCompositionAuthority {
    fn matches_text(&self, text: &str) -> bool {
        match self {
            Self::VerifiedEdit(edit) => {
                edit.backend() == lay::text_edit::TextEditBackend::Ime
                    && edit.action().to_text() == text
            }
            Self::UserInput => true,
        }
    }
}

#[cfg(test)]
mod active_composition_output_tests {
    use super::*;
    use crate::output::{AtomicEffectBuilder, TestEngineOutput};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};

    fn visible_engine() -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test/commit-order".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        engine.composition.buffer = "пример".into();
        engine.composition.cursor = 6;
        engine.composition.preedit_visible = true;
        engine
    }

    #[test]
    fn td159_active_commit_ends_visible_preedit_before_retirement() {
        for with_space in [false, true] {
            let mut engine = visible_engine();
            let mut output = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let request = if with_space {
                ActiveCompositionCommit::with_space_in_current_layout()
            } else {
                ActiveCompositionCommit::plain()
            };
            zbus::block_on(
                engine.commit_active_composition(&mut EngineOutput::test(&mut output), request),
            )
            .unwrap();
            assert_eq!(
                output.effects,
                ["commit", "update-preedit", "hide-preedit"],
                "CommitText must finish the live composition before presentation is retired"
            );
            assert_eq!(
                output.committed_texts,
                [if with_space {
                    "пример "
                } else {
                    "пример"
                }]
            );
            assert!(output.surrounding_deletes.is_empty());
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.preedit_visible);
        }
    }

    #[test]
    fn td159_active_commit_failure_keeps_original_preedit() {
        let mut engine = visible_engine();
        let mut output = TestEngineOutput {
            legacy_transport: true,
            fail_commit: true,
            ..Default::default()
        };
        assert!(zbus::block_on(engine.commit_active_composition(
            &mut EngineOutput::test(&mut output),
            ActiveCompositionCommit::plain(),
        ))
        .is_err());
        assert_eq!(engine.composition.buffer, "пример");
        assert!(engine.composition.preedit_visible);
        assert_eq!(output.effects.first(), Some(&"commit"));
        assert!(!output.effects.contains(&"hide-preedit"));
        assert!(output
            .preedit_updates
            .iter()
            .all(|(_, _, visible, _)| *visible));
        assert!(output.surrounding_deletes.is_empty());
    }

    #[test]
    fn td159_active_commit_clear_failure_cannot_replay_text() {
        let mut engine = visible_engine();
        let mut output = TestEngineOutput {
            legacy_transport: true,
            fail_preedit_publication: true,
            ..Default::default()
        };
        assert!(zbus::block_on(engine.commit_active_composition(
            &mut EngineOutput::test(&mut output),
            ActiveCompositionCommit::with_space_in_current_layout(),
        ))
        .is_err());
        assert_eq!(output.committed_texts, ["пример "]);
        assert!(engine.composition.buffer.is_empty());
        assert!(engine.composition.preedit_visible);
        assert!(engine.committed_tail.last_commit_at.is_some());
        output.fail_preedit_publication = false;
        zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut output))).unwrap();
        assert_eq!(output.committed_texts, ["пример "]);
        assert!(!engine.composition.preedit_visible);
        assert!(output.surrounding_deletes.is_empty());
    }

    #[test]
    fn td159_active_commit_auxiliary_failure_cannot_replay_text() {
        let mut engine = visible_engine();
        engine.composition.auxiliary_visible = true;
        let mut output = TestEngineOutput {
            legacy_transport: true,
            fail_auxiliary_publication: true,
            ..Default::default()
        };
        assert!(zbus::block_on(engine.commit_active_composition(
            &mut EngineOutput::test(&mut output),
            ActiveCompositionCommit::plain(),
        ))
        .is_err());
        assert_eq!(output.committed_texts, ["пример"]);
        assert!(engine.composition.buffer.is_empty());
        assert!(engine.composition.auxiliary_visible);
        assert!(!engine.composition.preedit_visible);
        output.fail_auxiliary_publication = false;
        zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut output))).unwrap();
        assert_eq!(output.committed_texts, ["пример"]);
        assert!(!engine.composition.auxiliary_visible);
        assert!(output.surrounding_deletes.is_empty());
    }

    #[test]
    fn td159_active_commit_atomic_proposal_preserves_effects() {
        let mut engine = visible_engine();
        let mut builder = AtomicEffectBuilder::default();
        zbus::block_on(engine.commit_active_composition(
            &mut EngineOutput::atomic(&mut builder),
            ActiveCompositionCommit::plain(),
        ))
        .unwrap();
        let proposal = builder.finish(true);
        assert_eq!(proposal.0, crate::output::PROPOSAL_FRAME_READY);
        assert_eq!(
            proposal.1.iter().map(|effect| effect.0).collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(String::try_from(proposal.1[0].1.clone()).unwrap(), "пример");
        assert!(!bool::try_from(proposal.1[1].1.clone()).unwrap());
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.preedit_visible);
    }
}

#[cfg(test)]
mod active_composition_route_contract {
    #[test]
    fn active_composition_decision_lives_in_shared_ime_correction_module() {
        let source = include_str!("composition_commit.rs");
        let direct_gate_call = ["decide", "_input_gate("].concat();
        let direct_gate_request = ["InputGate", "Request {"].concat();
        assert!(
            !source.contains(&direct_gate_call) && !source.contains(&direct_gate_request),
            "composition_commit.rs must call lay::ime_correction instead of owning InputGate construction"
        );
    }

    #[test]
    fn completion_accept_uses_edit_action_contract() {
        let source = include_str!("composition_commit.rs");
        assert!(
            source.contains("plan_ime_candidate_accept_edit("),
            "Tab/IME candidate accept must enter the shared typed edit plan"
        );
        assert!(
            source.contains("ActiveCompositionAuthority::VerifiedEdit(Box::new(authorized_edit))")
                && source.contains("authority.matches_text"),
            "accepted completion must hold AuthorizedEdit until CommitText"
        );
    }

    #[test]
    fn space_correction_is_scheduled_before_display_projection() {
        let source = include_str!("composition_commit.rs");
        let route = source
            .split("pub(super) async fn commit_managed_passthrough_char")
            .nth(1)
            .expect("managed passthrough route")
            .split("pub(super) async fn observe_terminal_passthrough_char")
            .next()
            .expect("single route body");
        let prefetch = route
            .find("schedule_space_autocorrect_prefetch")
            .expect("Space prefetch schedule");
        let refresh = route
            .find("refresh_precognition_after_visible_input")
            .expect("visible field refresh");

        assert!(
            prefetch < refresh,
            "Space correction must receive the shared frame before display projection"
        );
        assert_eq!(
            route.matches("capture_input_frame_identity").count(),
            1,
            "one printable event must capture one display identity"
        );
        assert_eq!(
            route
                .matches("capture_space_autocorrect_frame_identity")
                .count(),
            1,
            "one printable event must revalidate one correction identity"
        );
        assert!(
            route.contains("schedule_space_autocorrect_prefetch(identity)")
                && route
                    .contains("refresh_precognition_after_visible_input(emitter, display_frame)"),
            "correction and display must keep their distinct authority frames"
        );
        assert!(
            !route.contains("refresh_precognition_candidates("),
            "visible input must not materialize the field synchronously"
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn completion_with_space_does_not_trigger_autocorrect() {
        let completion = super::ActiveCompositionCommit {
            with_space: true,
            suffix: "ерка".to_string(),
            sync_layout: false,
            autocorrect: false,
        };
        assert!(completion.with_space);
        assert_eq!(completion.suffix, "ерка");
        assert!(!completion.autocorrect);

        let real_space = super::ActiveCompositionCommit::with_space();
        assert!(real_space.with_space);
        assert!(!real_space.autocorrect);
    }
}
