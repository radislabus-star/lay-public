use super::execution::ExecutionReceipt;
use super::{TextTargetAuthority, WindowInteraction, WindowRejectReason};

#[path = "fragment_word_mode.rs"]
mod fragment_word_mode;
#[path = "../gnome/empty_layout.rs"]
mod gnome_empty_layout;

/// Shared output-backend capability selector for committed-text targets.
///
/// GUI targets must expose SurroundingText and an exact current snapshot before
/// deletion. Terminal targets use their separately proven erase executor. All
/// other targets remain read-only for edits that delete committed text.
/// Request-specific selection, sensitive-content, snapshot, path, owner and
/// epoch authority stays with the existing route executors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextTargetEditRoute {
    CommitOnly,
    ExactSurroundingText,
    NativeRangeCommit,
    TerminalErase,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextTargetDecisionReason {
    AppendNeedsNoDelete,
    SurroundingTextDelete,
    QualifiedNativeRange,
    ProvenTerminalErase,
    MissingProvenDelete,
}

impl TextTargetDecisionReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::AppendNeedsNoDelete => "append_needs_no_delete_capability",
            Self::SurroundingTextDelete => "surrounding_text_delete_capability",
            Self::QualifiedNativeRange => "current_native_document_range",
            Self::ProvenTerminalErase => "proven_terminal_erase_capability",
            Self::MissingProvenDelete => "missing_proven_delete_capability",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextTargetCapabilityFacts {
    pub(crate) backspaces: u32,
    pub(crate) surrounding_text_supported: bool,
    pub(crate) native_range_supported: bool,
    pub(crate) terminal_erase_supported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextTargetDecision {
    pub(crate) route: TextTargetEditRoute,
    pub(crate) reason: TextTargetDecisionReason,
}

impl TextTargetDecision {
    pub(crate) fn from_facts(facts: TextTargetCapabilityFacts) -> Self {
        if facts.backspaces == 0 {
            return Self {
                route: TextTargetEditRoute::CommitOnly,
                reason: TextTargetDecisionReason::AppendNeedsNoDelete,
            };
        }
        if facts.native_range_supported {
            return Self {
                route: TextTargetEditRoute::NativeRangeCommit,
                reason: TextTargetDecisionReason::QualifiedNativeRange,
            };
        }
        if facts.surrounding_text_supported {
            return Self {
                route: TextTargetEditRoute::ExactSurroundingText,
                reason: TextTargetDecisionReason::SurroundingTextDelete,
            };
        }
        if facts.terminal_erase_supported {
            return Self {
                route: TextTargetEditRoute::TerminalErase,
                reason: TextTargetDecisionReason::ProvenTerminalErase,
            };
        }
        Self {
            route: TextTargetEditRoute::Unsupported,
            reason: TextTargetDecisionReason::MissingProvenDelete,
        }
    }
}

impl TextTargetEditRoute {
    #[cfg(test)]
    pub(crate) fn select(
        backspaces: u32,
        surrounding_text_supported: bool,
        terminal_erase_supported: bool,
    ) -> Self {
        TextTargetDecision::from_facts(TextTargetCapabilityFacts {
            backspaces,
            surrounding_text_supported,
            native_range_supported: false,
            terminal_erase_supported,
        })
        .route
    }

    pub(crate) fn output_route(self) -> &'static str {
        match self {
            Self::CommitOnly => "commit",
            Self::ExactSurroundingText => "surrounding_text_delete_commit",
            Self::NativeRangeCommit => "native_exact_range_commit",
            Self::TerminalErase => "terminal_erase_commit",
            Self::Unsupported => "no_proven_delete_backend",
        }
    }

    pub(crate) fn uses_terminal_erase(self) -> bool {
        matches!(self, Self::TerminalErase)
    }

    pub(crate) fn external_selection_is_editable(self) -> bool {
        // The qualified PTY executor observes a terminal display line. Its
        // cursor/anchor metadata is not an editable-document selection.
        // Keep the text/cursor as contradiction evidence in either domain.
        !self.uses_terminal_erase()
    }

    pub(crate) fn can_execute(self) -> bool {
        !matches!(self, Self::Unsupported)
    }
}

use std::time::{Duration, Instant};
use zbus::fdo;

use crate::bridge::LayImeBridge;
use crate::context_admission::{AdapterError, AdmissionToken};
use crate::engine::{LayIbusEngine, ManualToggleAuthority};
use crate::output::EngineOutput;
use crate::state::CommittedTailReplaceRequest;
use lay::manual_toggle::ImeManualToggleOutcome;
use lay::text_edit::{VisibleTailSnapshot, VisibleTailSource};

enum BridgeAdmissionError {
    Unavailable,
    Adapter(AdapterError),
}

impl BridgeAdmissionError {
    fn into_fdo(self) -> fdo::Error {
        match self {
            Self::Unavailable => fdo::Error::Failed("context admission unavailable".to_string()),
            Self::Adapter(error) => fdo::Error::Failed(error.to_string()),
        }
    }
}

impl LayIbusEngine {
    // Enter can commit preedit and then let the client clear the widget.
    // No layout action can finish or consume a pending edit.
    pub(crate) fn manual_layout_state_settled(&self) -> bool {
        self.context_admission_required
            && !self.context_handoff_sealed
            && self.live_context_token().is_some()
            && !self.content_is_sensitive()
            && !self.atomic.active
            && !self.has_live_composition_state()
            && !self.composition.legacy_word_preedit_active
            && (self.committed_tail.buffer.is_empty()
                || self.committed_tail.last_commit_at.is_some())
            && self.committed_tail.pending_visible_postcondition.is_none()
            && self.committed_tail.recent_replace.is_none()
            && !self.completed_native_replay_awaits_exact_receipt()
            && !self.exact_replay_quarantine_active()
            && !self.exact_replay_tail_change_quarantined
            && self
                .shared
                .lock()
                .is_ok_and(|s| s.pending_auto_undo.is_none())
    }
}

impl LayImeBridge {
    async fn bridge_admission_token_result(
        &self,
    ) -> Result<Option<AdmissionToken>, BridgeAdmissionError> {
        if !self.context_admission_required {
            return Ok(None);
        }
        let admission = self
            .admission
            .as_ref()
            .ok_or(BridgeAdmissionError::Unavailable)?;
        let fence = admission
            .begin_bridge_fence()
            .await
            .map_err(BridgeAdmissionError::Adapter)?;
        admission
            .complete_bridge_fence(fence)
            .await
            .map(Some)
            .map_err(BridgeAdmissionError::Adapter)
    }

    pub(crate) async fn bridge_admission_token(&self) -> fdo::Result<Option<AdmissionToken>> {
        self.bridge_admission_token_result()
            .await
            .map_err(BridgeAdmissionError::into_fdo)
    }

    pub(crate) fn bridge_token_is_live(
        &self,
        engine: &LayIbusEngine,
        token: Option<&AdmissionToken>,
    ) -> bool {
        if !self.context_admission_required {
            return true;
        }
        let (Some(admission), Some(token)) = (self.admission.as_ref(), token) else {
            return false;
        };
        admission.revalidate_bridge(token)
            && engine
                .live_context_token()
                .as_ref()
                .is_some_and(|live| live == token)
    }

    pub(crate) fn active_path(&self) -> Option<String> {
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .active_path
            .clone()
    }

    fn bridge_engine_path(&self, token: Option<&AdmissionToken>) -> Option<String> {
        if self.context_admission_required {
            return token.map(|token| token.owner_path().to_string());
        }
        self.active_path()
    }

    fn shared_active_path_matches(&self, expected_path: &str) -> bool {
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .active_path
            .as_deref()
            == Some(expected_path)
    }

    pub(crate) async fn input_state_inner(&self) -> fdo::Result<String> {
        let token = self.bridge_admission_token().await?;
        let Some(path) = self.active_path() else {
            return Ok("passive:no-focus".to_string());
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let engine = iface_ref.get().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) {
            return Ok("passive:unknown-context".to_string());
        }
        Ok(tail_source_for_authority(engine.manual_toggle_authority())
            .bridge_state()
            .to_string())
    }

    pub(crate) async fn visible_tail_v1_inner(&self) -> fdo::Result<(String, String, bool)> {
        let (state, text, layout, _, _) = self.visible_tail_v2_inner().await?;
        Ok((state, text, layout))
    }

    pub(crate) async fn visible_tail_v2_inner(
        &self,
    ) -> fdo::Result<(String, String, bool, u64, String)> {
        let (state, text, layout, epoch, path, _) = self.visible_tail_v3_inner().await?;
        Ok((state, text, layout, epoch, path))
    }

    pub(crate) async fn visible_tail_v3_inner(
        &self,
    ) -> fdo::Result<(String, String, bool, u64, String, String)> {
        let (state, text, layout, epoch, path, field, may_retain) =
            self.visible_tail_v4_inner().await?;
        // Older clients cannot bind a retention fact to their lease. Preserve
        // their public readout and their previous private-content refusal.
        if !may_retain && !text.is_empty() {
            return Ok((
                "passive:unknown-context".to_string(),
                String::new(),
                layout,
                epoch,
                path,
                String::new(),
            ));
        }
        Ok((state, text, layout, epoch, path, field))
    }

    pub(crate) async fn visible_tail_v4_inner(
        &self,
    ) -> fdo::Result<(String, String, bool, u64, String, String, bool)> {
        let token = match self.bridge_admission_token_result().await {
            Ok(token) => token,
            Err(BridgeAdmissionError::Adapter(AdapterError::Denied)) => {
                return Ok((
                    "passive:unknown-context".to_string(),
                    String::new(),
                    false,
                    0,
                    String::new(),
                    String::new(),
                    false,
                ));
            }
            Err(error) => return Err(error.into_fdo()),
        };
        let Some(path) = self.bridge_engine_path(token.as_ref()) else {
            return Ok((
                "passive:no-focus".to_string(),
                String::new(),
                false,
                0,
                String::new(),
                String::new(),
                false,
            ));
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let mut engine = iface_ref.get_mut().await;
        if self.context_admission_required {
            engine.try_install_pending_context_activation();
        }
        // Validation below may retire an expired handoff. Remember that this
        // read began under it so retirement cannot turn a refusal into a fresh
        // unbound read of the same stale source.
        let exact_handoff_was_bound =
            engine.exact_manual_toggle_handoff_is_bound_to_current_owner();
        let word_is_known = engine.context_word_is_known();
        let bounded_unknown_suffix = engine.context_exact_manual_handoff_bounds_unknown_suffix();
        let observed_exact_suffix = engine.context_observed_suffix_exact_manual_handoff_allowed();
        let reset_rereceipt = engine.context_reset_rereceipt_exact_manual_handoff_allowed();
        let exact_manual_snapshot = engine.exact_snapshot_manual_source_is_current();
        let bridge_live = self.shared_active_path_matches(&path)
            && self.bridge_token_is_live(&engine, token.as_ref());
        let held_boundary_pending = engine.held_replay_boundary_awaits_source();
        let replay_pending =
            held_boundary_pending || engine.completed_native_replay_awaits_exact_receipt();
        let focus_receipt = if self.context_admission_required {
            token
                .as_ref()
                .map(AdmissionToken::exact_field_receipt)
                .unwrap_or_default()
        } else {
            engine
                .client_context
                .focus_receipt
                .clone()
                .unwrap_or_default()
        };
        if !bridge_live
            || replay_pending
            || !(word_is_known
                || bounded_unknown_suffix
                || observed_exact_suffix
                || reset_rereceipt
                || exact_manual_snapshot)
        {
            // Pending native delivery with a complete current paired proof
            // retains field identity and its actual privacy policy for
            // settlement, never a text receipt or learning acknowledgement.
            // Returning an empty identity would cancel the replay before the
            // actual client observation can arrive.
            let pending_identity_proven = bridge_live
                && replay_pending
                && (held_boundary_pending
                    || engine
                        .completed_exact_replay_boundary_provenance()
                        .is_some()
                    || engine.exact_replay_reset_provenance(true).is_some());
            let pending_personalization =
                pending_identity_proven && engine.content_allows_personalization();
            let pending_focus_receipt = if pending_identity_proven {
                focus_receipt
            } else {
                String::new()
            };
            return Ok((
                "passive:unknown-context".to_string(),
                String::new(),
                engine.layout_gesture.layout_is_ru,
                engine.committed_tail.epoch,
                path,
                pending_focus_receipt,
                pending_personalization,
            ));
        }
        engine.refresh_empty_tail_from_handoff();
        let source = tail_source_for_authority(engine.manual_toggle_authority());
        if source == VisibleTailSource::ImeCommittedTail
            && exact_handoff_was_bound
            && (!engine.exact_manual_toggle_handoff_is_live()
                || !(engine.current_external_snapshot_agrees_with_owned_tail()
                    || engine.inherited_exact_manual_snapshot_agrees_with_owned_tail()
                    || engine.context_stock_owned_manual_source_is_current()))
        {
            engine.clear_identity_bound_exact_manual_toggle_authority();
            return Ok((
                "passive:unknown-context".to_string(),
                String::new(),
                engine.layout_gesture.layout_is_ru,
                engine.committed_tail.epoch,
                path,
                String::new(),
                false,
            ));
        }
        let text = visible_text_for_source(
            source,
            &engine.composition.buffer,
            &engine.committed_tail.buffer,
        );
        Ok((
            source.bridge_state().to_string(),
            text,
            engine.layout_gesture.layout_is_ru,
            engine.committed_tail.epoch,
            path,
            focus_receipt,
            engine.content_allows_personalization(),
        ))
    }

    pub(crate) async fn owns_active_text_inner(&self) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        let Some(path) = self.active_path() else {
            return Ok(false);
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let engine = iface_ref.get().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) {
            return Ok(false);
        }
        Ok(engine.manual_toggle_authority() == ManualToggleAuthority::ImeActiveComposition)
    }

    pub(crate) async fn can_replace_committed_tail_inner(
        &self,
        backspaces: u32,
    ) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        let Some(path) = self.active_path() else {
            return Ok(false);
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let engine = iface_ref.get().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) || !engine.context_word_is_known() {
            return Ok(false);
        }
        Ok(engine.can_replace_committed_tail(backspaces))
    }

    pub(crate) async fn suppress_next_autocorrect_inner(&self) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        let Some(path) = self.active_path() else {
            return Ok(false);
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let mut engine = iface_ref.get_mut().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) || !engine.context_word_is_known() {
            return Ok(false);
        }
        // The selected IBus engine may not have activated yet. Consuming the
        // existing bounded handoff here makes that activation clear the shared
        // replay suppression before the queued replay reaches Space. Preserve
        // its original deadline; unrelated/expired focus still clears it.
        if !engine.arm_legacy_replay_autocorrect_suppression() {
            return Ok(false);
        }
        crate::trace::record(r#"{"kind":"ibus_suppress_next_autocorrect","source":"daemon"}"#);
        Ok(true)
    }

    pub(crate) async fn suppress_next_autocorrect_v2_inner(
        &self,
        expected_suffix: String,
        expected_epoch: u64,
        expected_path: String,
        expected_layout_is_ru: bool,
    ) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        let Some(path) = self.bridge_engine_path(token.as_ref()) else {
            return Ok(false);
        };
        if expected_path.is_empty() || path != expected_path {
            return Ok(false);
        }
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let mut engine = iface_ref.get_mut().await;
        if self.context_admission_required {
            engine.try_install_pending_context_activation();
        }
        let word_is_known = engine.context_word_is_known();
        let bounded_unknown_suffix = engine.context_exact_manual_handoff_bounds_unknown_suffix();
        if !self.shared_active_path_matches(&path)
            || !self.bridge_token_is_live(&engine, token.as_ref())
            || !(word_is_known
                || bounded_unknown_suffix
                || engine.exact_snapshot_manual_source_is_current())
        {
            return Ok(false);
        }
        let accepted = engine.arm_exact_manual_toggle_autocorrect_suppression(
            &expected_suffix,
            expected_epoch,
            &expected_path,
            expected_layout_is_ru,
        );
        crate::trace::record(format!(
            r#"{{"kind":"ibus_suppress_next_autocorrect","source":"daemon_exact","status":"{}","epoch":{},"path":{:?}}}"#,
            if accepted { "accepted" } else { "rejected" },
            expected_epoch,
            expected_path,
        ));
        Ok(accepted)
    }

    pub(crate) async fn cancel_exact_manual_toggle_handoff_v2_inner(
        &self,
        expected_epoch: u64,
        expected_path: String,
    ) -> bool {
        let Ok(token) = self.bridge_admission_token().await else {
            return false;
        };
        if self.context_admission_required {
            let Some(path) = self.active_path() else {
                return false;
            };
            let Ok(iface_ref) = self
                .ibus_connection
                .object_server()
                .interface::<_, LayIbusEngine>(path.as_str())
                .await
            else {
                return false;
            };
            let engine = iface_ref.get().await;
            if !self.bridge_token_is_live(&engine, token.as_ref()) {
                return false;
            }
        }
        let Ok(mut state) = self.shared.lock() else {
            return false;
        };
        if !cancel_exact_manual_toggle_handoff_state(&mut state, expected_epoch, &expected_path) {
            return false;
        }
        crate::trace::record(format!(
            r#"{{"kind":"ibus_exact_manual_toggle_handoff","status":"cancelled_exact","epoch":{},"path":{:?}}}"#,
            expected_epoch, expected_path,
        ));
        true
    }

    /// A text-free observation of processed input, never a client receipt.
    pub(crate) async fn native_replay_processed_v1_inner(
        &self,
        expected_epoch: u64,
        expected_path: String,
        expected_layout_is_ru: bool,
    ) -> fdo::Result<bool> {
        // As with VisibleTailV4, an unsettled key can deny the read fence.
        // No proof means not processed, just as when the token goes stale
        // below. Propagating denial as a transport failure would cancel the
        // remaining callbacks of an already issued native batch.
        let token = match self.bridge_admission_token_result().await {
            Ok(token) => token,
            Err(BridgeAdmissionError::Adapter(AdapterError::Denied)) => return Ok(false),
            Err(error) => return Err(error.into_fdo()),
        };
        if expected_path.is_empty() || !self.shared_active_path_matches(&expected_path) {
            return Ok(false);
        }
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(expected_path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let engine = iface_ref.get().await;
        let processed = self.bridge_token_is_live(&engine, token.as_ref())
            && engine.native_replay_processed(
                expected_epoch,
                &expected_path,
                expected_layout_is_ru,
            );
        crate::trace::record(format!(
            r#"{{"kind":"ibus_native_replay_processed","processed":{processed},"epoch":{expected_epoch},"target_layout_is_ru":{expected_layout_is_ru}}}"#
        ));
        Ok(processed)
    }

    pub(crate) async fn cancel_exact_manual_toggle_suppression_v2_inner(
        &self,
        expected_epoch: u64,
        expected_path: String,
    ) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        if expected_path.is_empty() {
            return Ok(false);
        }
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(expected_path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let mut engine = iface_ref.get_mut().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) {
            return Ok(false);
        }
        let cancelled = engine
            .revoke_exact_manual_toggle_autocorrect_suppression(expected_epoch, &expected_path);
        crate::trace::record(format!(
            r#"{{"kind":"ibus_suppress_next_autocorrect","source":"daemon_exact","status":"{}","epoch":{},"path":{:?}}}"#,
            if cancelled {
                "cancelled"
            } else {
                "cancel_rejected"
            },
            expected_epoch,
            expected_path,
        ));
        Ok(cancelled)
    }

    pub(crate) async fn replace_tail_inner(
        &self,
        backspaces: u32,
        text: String,
        suppress_next_autocorrect: bool,
        expected_original_tail: Option<String>,
        expected_revision: Option<(u64, String)>,
    ) -> fdo::Result<bool> {
        let token = self.bridge_admission_token().await?;
        if backspaces == 0 && text.is_empty() {
            return Ok(false);
        }
        let Some(path) = self.active_path() else {
            return Ok(false);
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let emitter = iface_ref.signal_emitter();
        let mut engine = iface_ref.get_mut().await;
        if !self.bridge_token_is_live(&engine, token.as_ref()) || !engine.context_word_is_known() {
            return Ok(false);
        }
        if engine.atomic.active {
            return Ok(false);
        }
        let expected_tail = expected_original_tail.map(|expected| {
            let (epoch, focus) = expected_revision
                .clone()
                .unwrap_or_else(|| (engine.committed_tail.epoch, path.clone()));
            VisibleTailSnapshot::new(
                VisibleTailSource::DaemonWordBuffer,
                expected,
                Some(focus),
                epoch,
            )
        });
        let mut request =
            CommittedTailReplaceRequest::daemon_bridge(backspaces, text, suppress_next_autocorrect);
        if let Some(expected_tail) = expected_tail {
            request = request.with_expected_tail(expected_tail);
        }
        let authority = WindowInteraction::admit_replace(&engine, backspaces);
        let mut engine = engine.begin_context_bridge_output(token.as_ref());
        let mut output = EngineOutput::legacy(emitter);
        let result =
            match WindowInteraction::execute_local(&mut engine, authority, request, &mut output)
                .await
            {
                Ok(ExecutionReceipt::LocalComplete) => true,
                Ok(ExecutionReceipt::Rejected) => false,
                Ok(_) => false,
                Err(failure) => {
                    let receipt = failure.receipt();
                    crate::trace::record(format!(
                        r#"{{"kind":"window_interaction_execution","receipt":"{receipt:?}"}}"#
                    ));
                    debug_assert!(matches!(
                        receipt,
                        ExecutionReceipt::LocalIndeterminatePartial
                            | ExecutionReceipt::LocalErrorBeforeMutation
                    ));
                    return Err(failure.into());
                }
            };
        engine.complete();
        Ok(result)
    }

    pub(crate) async fn manual_toggle_inner(&self) -> fdo::Result<bool> {
        Ok(self.manual_toggle_v2_inner().await?.0)
    }

    pub(crate) async fn manual_toggle_v2_inner(&self) -> fdo::Result<(bool, bool)> {
        Ok(self
            .manual_toggle_outcome_inner(false)
            .await?
            .as_legacy_v2())
    }

    pub(crate) async fn manual_toggle_v3_inner(&self) -> fdo::Result<(u8, bool)> {
        Ok(self.manual_toggle_outcome_inner(true).await?.as_v3())
    }

    async fn manual_toggle_outcome_inner(
        &self,
        accept_editable_selection: bool,
    ) -> fdo::Result<ImeManualToggleOutcome> {
        let token = match self.bridge_admission_token().await {
            Ok(token) => token,
            Err(error) => {
                crate::trace::record(
                    r#"{"kind":"ibus_manual_toggle_rpc","stage":"rejected","reason":"bridge_admission"}"#,
                );
                return Err(error);
            }
        };
        let Some(path) = self.active_path() else {
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_rpc","stage":"not_handled","reason":"no_active_path"}"#,
            );
            return Ok(ImeManualToggleOutcome::NotHandled);
        };
        let iface_ref = self
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        let emitter = iface_ref.signal_emitter();
        let mut engine = iface_ref.get_mut().await;
        let mut blank_observed = false;
        let mut blank_probe_started = None;
        if accept_editable_selection && self.bridge_token_is_live(&engine, token.as_ref()) {
            engine.kde_refresh_idle_terminal_for_layout().await;
            if let Some(initial) = engine.kde_blank_field_probe() {
                // Charge the accessibility read to this gesture's existing
                // refresh budget so the daemon cannot expire before the IME.
                blank_probe_started = Some(Instant::now());
                let idle = engine.kde_no_field_state();
                drop(engine);
                let confirmed = super::native_document::kde_confirm_layout_only(
                    idle && initial.allow_desktop,
                    initial.terminal_purpose,
                    initial.writer_only,
                )
                .await;
                engine = iface_ref.get_mut().await;
                if self.active_path().as_deref() != Some(path.as_str())
                    || !self.bridge_token_is_live(&engine, token.as_ref())
                    || engine.kde_blank_field_probe() != Some(initial)
                    || engine.kde_no_field_state() != idle
                {
                    // A gesture admitted for the old field must never fall
                    // through to word acquisition on a new observation.
                    return Ok(ImeManualToggleOutcome::NotHandled);
                }
                blank_observed = confirmed;
            } else if let Some(initial) = gnome_empty_layout::Probe::capture(&engine) {
                blank_probe_started = Some(Instant::now());
                drop(engine);
                let confirmed = match initial.confirm().await {
                    gnome_empty_layout::Observation::Blank => true,
                    gnome_empty_layout::Observation::NoProof => false,
                    // Native focus loss can precede the IBus notification.
                    // Never start a word read for that obsolete target.
                    gnome_empty_layout::Observation::Invalidated => {
                        return Ok(ImeManualToggleOutcome::NotHandled);
                    }
                };
                engine = iface_ref.get_mut().await;
                if self.active_path().as_deref() != Some(path.as_str())
                    || !self.bridge_token_is_live(&engine, token.as_ref())
                    || gnome_empty_layout::Probe::capture(&engine).as_ref() != Some(&initial)
                {
                    return Ok(ImeManualToggleOutcome::NotHandled);
                }
                blank_observed = confirmed;
            }
        }
        // Only the live V3 gesture consumes this layout-only receipt.
        // A missing or rejected word cannot issue an edit or a second dispatch.
        if accept_editable_selection
            && engine.layout_gesture.pending_manual_toggle
                == engine.layout_gesture.pending_manual_refresh_at.is_some()
            && engine
                .layout_gesture
                .pending_manual_refresh_at
                .is_none_or(|t| t.elapsed() <= Duration::from_millis(700))
            && (blank_observed || engine.kde_layout_only_requested())
            && self.bridge_token_is_live(&engine, token.as_ref())
        {
            engine.layout_gesture.pending_manual_toggle = false;
            engine.layout_gesture.pending_manual_refresh_at = None;
            let mut engine = engine.begin_context_bridge_output(token.as_ref());
            let ok = engine.toggle_layout_with_blank_receipt(blank_observed);
            let target_layout_is_ru = engine.layout_gesture.layout_is_ru;
            engine.complete();
            return Ok(if ok {
                ImeManualToggleOutcome::Handled {
                    target_layout_is_ru,
                }
            } else {
                ImeManualToggleOutcome::NotHandled
            });
        }
        if let Some(queued_at) = engine.layout_gesture.pending_manual_refresh_at {
            if queued_at.elapsed() > Duration::from_millis(700)
                || !(engine.context_reset_rereceipt_manual_wait_allowed()
                    || engine.fresh_exact_manual_source_read_allowed())
            {
                engine.revoke_pending_fresh_manual_source();
                engine.layout_gesture.pending_manual_toggle = false;
                engine.layout_gesture.pending_manual_refresh_at = None;
                crate::trace::record(
                    r#"{"kind":"ibus_manual_toggle_refresh","stage":"cancelled_before_resume"}"#,
                );
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
            if !(engine.context_reset_rereceipt_exact_manual_handoff_allowed()
                || engine.fresh_exact_manual_refresh_ready())
            {
                return Ok(ImeManualToggleOutcome::AwaitingExactSnapshot);
            }
            // The daemon is still servicing the same physical gesture. Its
            // follow-up may now use the ordinary exact-tail handoff path.
            engine.layout_gesture.pending_manual_toggle = false;
            engine.layout_gesture.pending_manual_refresh_at = None;
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_refresh","stage":"exact_ready_for_same_gesture"}"#,
            );
        }
        if accept_editable_selection && super::manual_selection::has_document_snapshot(&engine) {
            let cached_selection = engine
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.has_selection());
            if let Some(observation) =
                super::manual_selection::ManualSelectionObservation::capture(&engine)
                    .filter(|_| self.bridge_token_is_live(&engine, token.as_ref()))
            {
                // GTK can be waiting synchronously on the final Shift callback
                // before it can answer the accessibility read.
                drop(engine);
                let selection = observation.read().await;
                engine = iface_ref.get_mut().await;
                if self.active_path().as_deref() != Some(path.as_str())
                    || !self.bridge_token_is_live(&engine, token.as_ref())
                    || !observation.is_current(&engine)
                {
                    crate::trace::record(
                        r#"{"kind":"ibus_manual_selection","stage":"rejected","reason":"source_changed_during_read"}"#,
                    );
                    return Ok(ImeManualToggleOutcome::NotHandled);
                }
                if let Some(selection) = selection {
                    let mut output = EngineOutput::legacy(emitter);
                    return super::manual_selection::dispatch(
                        &mut engine,
                        token.as_ref(),
                        selection,
                        &mut output,
                    )
                    .await;
                }
            }
            if cached_selection {
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
        }
        // Stock GTK4 can still be waiting on the last Shift release here.
        // Let it finish before answering AT-SPI. Drop no mutation guard and
        // discard even an equal reply from a different owner or revision.
        let mut gtk4_read = None;
        if accept_editable_selection && self.bridge_token_is_live(&engine, token.as_ref()) {
            if let Some(view) = engine.prepare_gtk4_word_read(token.as_ref()) {
                drop(engine);
                let Ok(field) = Box::pin(view.read()).await else {
                    return Ok(ImeManualToggleOutcome::NotHandled);
                };
                engine = iface_ref.get_mut().await;
                if self.active_path().as_deref() != Some(path.as_str())
                    || !self.bridge_token_is_live(&engine, token.as_ref())
                    || !view.is_current(&engine, token.as_ref())
                {
                    return Ok(ImeManualToggleOutcome::NotHandled);
                }
                gtk4_read = Some((view, field));
            }
        }
        // A layout handoff can deliver cursor geometry before admission Ready.
        // Qualify the current field before testing UnknownStart eligibility;
        // otherwise an active terminal word is rejected before its probe runs.
        engine.refresh_terminal_focus_if_ready().await;
        let mut xim_spelling = None;
        let pair_view = engine.manual_pair_view();
        let engine = &mut *pair_view.engine;
        {
            let mut output = EngineOutput::legacy(emitter);
            if !WindowInteraction::refresh_native_document(engine, &mut output).await? {
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
            if accept_editable_selection
                && self.bridge_token_is_live(engine, token.as_ref())
                && !engine
                    .kde_observe_closed_manual_word(&output, &mut xim_spelling)
                    .await
            {
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
        }
        // Preserve the ordinary reset-computation path. Completed replay is
        // quarantined from that path and starts a stock refresh only from a
        // validated prior full surface, under the existing gesture deadline.
        let reset_snapshot_pending = engine.context_reset_rereceipt_manual_wait_allowed()
            && (engine.context_reset_rereceipt_computation_allowed()
                || engine.client_context.exact_surrounding_refresh_available
                || engine.layout_gesture.pending_manual_refresh_at.is_some())
            && engine.client_context.surrounding_text_supported
            && engine.client_context.surrounding_text_snapshot.is_none();
        let mut manual_toggle_allowed = !engine.completed_native_replay_awaits_exact_receipt()
            && (engine.context_allows_manual_toggle()
                || engine.context_owns_active_preedit_manual_toggle()
                || engine.context_observed_suffix_exact_manual_handoff_allowed()
                || engine.context_reset_rereceipt_exact_manual_handoff_allowed()
                || engine.native_cursor_manual_source_is_current()
                || reset_snapshot_pending
                || engine.reset_projection_inverse_is_current()
                || engine.stock_spelling_repeat_is_current()
                || engine.stock_boundary_inverse_is_current());
        let bridge_token_live = self.bridge_token_is_live(engine, token.as_ref());
        let acquire_fresh_manual_source = bridge_token_live
            && !manual_toggle_allowed
            && engine.can_acquire_fresh_exact_manual_source();
        manual_toggle_allowed |= acquire_fresh_manual_source;
        let fresh_manual_read_allowed = bridge_token_live
            && !manual_toggle_allowed
            && !engine.layout_gesture.pending_manual_toggle
            && engine.client_context.surrounding_text_snapshot.is_none()
            && engine.fresh_exact_manual_source_read_allowed();
        manual_toggle_allowed |= fresh_manual_read_allowed;
        let manual_refresh_allowed = bridge_token_live
            && !manual_toggle_allowed
            && engine.context_reset_rereceipt_manual_refresh_allowed();
        if manual_refresh_allowed {
            // Firefox may deliver SetSurroundingText only after this RPC
            // returns. The existing pending-manual-toggle path owns the one
            // gesture until an exact receipt arrives; the old display-only
            // preedit and sentinel never authorize a text edit.
            engine.client_context.surrounding_text_snapshot = None;
            engine.cancel_precognition_display_generation();
            let mut output = EngineOutput::legacy(emitter);
            engine.clear_preedit(&mut output).await?;
            manual_toggle_allowed = engine.context_reset_rereceipt_manual_wait_allowed()
                && engine.client_context.surrounding_text_supported
                && engine.client_context.surrounding_text_snapshot.is_none();
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_refresh","stage":"prepared_deferred_snapshot"}"#,
            );
        }
        if !bridge_token_live || !manual_toggle_allowed {
            if bridge_token_live && !manual_toggle_allowed {
                engine.trace_marked_preedit_binding_refusal("bridge_context_authority");
            }
            // An explicit gesture at an unproved/interior caret spends the
            // inert cursor phase. A later SSI cannot revive that attempt.
            engine.discard_native_cursor_manual_source();
            crate::trace::record(format!(
                r#"{{"kind":"ibus_manual_toggle_rpc","stage":"not_handled","reason":"context_authority","bridge_token_live":{bridge_token_live},"manual_toggle_allowed":{manual_toggle_allowed},"manual_refresh_allowed":{manual_refresh_allowed}}}"#,
            ));
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        let atomic_route_active = engine.atomic.active;
        if atomic_route_active {
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_rpc","stage":"not_handled","reason":"atomic_route"}"#,
            );
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        let mut engine = engine.begin_context_bridge_output(token.as_ref());
        if fresh_manual_read_allowed {
            // No old text is a source here. The existing same-gesture lease
            // owns one read; only a new exact callback can prepare a handoff.
            engine.layout_gesture.pending_manual_toggle = true;
            engine.layout_gesture.pending_manual_refresh_at =
                Some(blank_probe_started.unwrap_or_else(Instant::now));
            let mut output = EngineOutput::legacy(emitter);
            if let Err(error) = output.require_surrounding_text().await {
                engine.layout_gesture.pending_manual_toggle = false;
                engine.layout_gesture.pending_manual_refresh_at = None;
                return Err(error);
            }
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_refresh","stage":"queued_new_current_field_read"}"#,
            );
            engine.complete();
            return Ok(ImeManualToggleOutcome::AwaitingExactSnapshot);
        }
        if let Some((view, _)) = &gtk4_read {
            if !view.acquisition_matches(acquire_fresh_manual_source)
                || !view.is_current(&engine, token.as_ref())
            {
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
        }
        if acquire_fresh_manual_source && !engine.acquire_fresh_exact_manual_source() {
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        if engine.native_cursor_manual_source_is_current()
            && !engine.consume_native_cursor_manual_source()
        {
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        engine.refresh_empty_tail_from_handoff();
        if accept_editable_selection && !engine.observe_kde_manual_line(xim_spelling).await {
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        if let Some((view, field)) = gtk4_read {
            if !view.can_pin(&engine) {
                return Ok(ImeManualToggleOutcome::NotHandled);
            }
            engine.client_context.gtk_word_range = Some(field);
        } else if accept_editable_selection
            && engine.manual_toggle_authority() == ManualToggleAuthority::ImeCommittedTail
            && Box::pin(engine.pin_gtk_word_range()).await.is_err()
        {
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        let target_authority = WindowInteraction::admit_manual_toggle(&engine);
        if matches!(
            target_authority,
            TextTargetAuthority::AtomicOwned | TextTargetAuthority::Reject(_)
        ) {
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_rpc","stage":"not_handled","reason":"target_authority"}"#,
            );
            return Ok(ImeManualToggleOutcome::NotHandled);
        }
        let mut output = EngineOutput::legacy(emitter);
        let (target_layout_is_ru, execution) =
            WindowInteraction::execute_manual_toggle(&mut engine, target_authority, &mut output)
                .await
                .map_err(fdo::Error::from)?;
        let outcome = if manual_refresh_allowed && execution == ExecutionReceipt::LocalPending {
            engine.layout_gesture.pending_manual_refresh_at =
                Some(blank_probe_started.unwrap_or_else(Instant::now));
            crate::trace::record(
                r#"{"kind":"ibus_manual_toggle_refresh","stage":"queued_waiting_exact_snapshot"}"#,
            );
            ImeManualToggleOutcome::AwaitingExactSnapshot
        } else {
            manual_toggle_outcome_from_execution(target_layout_is_ru, execution)
        };
        let outcome = if outcome == ImeManualToggleOutcome::DelegateExactImeTail
            && engine.fragment_manual_return_has_mode_origin()
        {
            ImeManualToggleOutcome::DelegateExactImeTailWordMode
        } else {
            outcome
        };
        let (status, target_layout_is_ru) = outcome.as_v3();
        crate::trace::record(format!(
            r#"{{"kind":"ibus_manual_toggle_rpc","stage":"complete","status":{status},"target_layout_is_ru":{target_layout_is_ru}}}"#,
        ));
        engine.complete();
        Ok(outcome)
    }
}

pub(crate) fn cancel_exact_manual_toggle_handoff_state(
    state: &mut crate::protocol::SharedState,
    expected_epoch: u64,
    expected_path: &str,
) -> bool {
    if state.exact_manual_toggle_handoff_epoch != Some(expected_epoch)
        || state.exact_manual_toggle_handoff_path.as_deref() != Some(expected_path)
    {
        return false;
    }
    state.preserve_active_path_until = None;
    state.exact_manual_toggle_handoff_epoch = None;
    state.exact_manual_toggle_handoff_path = None;
    state.handoff_tail_buffer.clear();
    state.handoff_focus_receipt = None;
    state.suppression_revision = state.suppression_revision.wrapping_add(1);
    true
}

fn manual_toggle_outcome_from_execution(
    target_layout_is_ru: Option<bool>,
    execution: ExecutionReceipt,
) -> ImeManualToggleOutcome {
    match execution {
        ExecutionReceipt::LocalComplete
        | ExecutionReceipt::LocalPending
        | ExecutionReceipt::LocalCancelled => target_layout_is_ru
            .map(ImeManualToggleOutcome::handled)
            .unwrap_or(ImeManualToggleOutcome::NotHandled),
        ExecutionReceipt::DelegatedExactImeTail => ImeManualToggleOutcome::DelegateExactImeTail,
        ExecutionReceipt::DelegatedDaemonBuffer => ImeManualToggleOutcome::DelegateDaemon,
        ExecutionReceipt::LocalIndeterminatePartial
        | ExecutionReceipt::LocalErrorBeforeMutation
        | ExecutionReceipt::Rejected => ImeManualToggleOutcome::NotHandled,
    }
}

fn tail_source_for_authority(authority: ManualToggleAuthority) -> VisibleTailSource {
    match authority {
        ManualToggleAuthority::ImeActiveComposition => VisibleTailSource::ImeActiveComposition,
        ManualToggleAuthority::ImeCommittedTail => VisibleTailSource::ImeCommittedTail,
        ManualToggleAuthority::DaemonWordBuffer => VisibleTailSource::DaemonWordBuffer,
    }
}

fn visible_text_for_source(
    source: VisibleTailSource,
    active_composition: &str,
    committed_tail: &str,
) -> String {
    match source {
        VisibleTailSource::ImeActiveComposition => active_composition.to_string(),
        VisibleTailSource::ImeCommittedTail | VisibleTailSource::DaemonWordBuffer => {
            committed_tail.to_string()
        }
    }
}

impl LayIbusEngine {
    pub(crate) fn manual_toggle_authority(&self) -> ManualToggleAuthority {
        if !self.composition.buffer.is_empty() {
            return ManualToggleAuthority::ImeActiveComposition;
        }
        let committed_tail_chars = self.last_tail_token_text().chars().count() as u32;
        // Generic cursor geometry is not proof that CommitText control
        // characters can delete client text. An explicit terminal purpose plus
        // an executable terminal-erase profile is such proof for terminals
        // that do not expose SurroundingText (notably Kitty).
        let terminal_erase_supported = self.terminal_committed_tail_executor_available();
        if committed_tail_chars > 0
            && (self.client_context.surrounding_text_supported
                || terminal_erase_supported
                || self.native_document_is_current())
        {
            return ManualToggleAuthority::ImeCommittedTail;
        }
        ManualToggleAuthority::DaemonWordBuffer
    }
    pub(crate) fn text_target_edit_route(&self, backspaces: u32) -> TextTargetEditRoute {
        self.text_target_decision(backspaces).route
    }
    pub(crate) fn text_target_decision(&self, backspaces: u32) -> TextTargetDecision {
        self.text_target_for_replacement(backspaces, None)
    }

    pub(crate) fn text_target_for_replacement(
        &self,
        backspaces: u32,
        pair_range: Option<&crate::kde::correction_return::DocumentReturn>,
    ) -> TextTargetDecision {
        TextTargetDecision::from_facts(TextTargetCapabilityFacts {
            backspaces,
            // A qualified native terminal can advertise SurroundingText without
            // implementing it. Keep its existing executor consistent with its
            // ordinary input mode. An explicit exact-refresh contract prevents
            // native qualification and retains the surrounding-text route.
            surrounding_text_supported: self.client_context.surrounding_text_supported
                && !self.uses_native_terminal_input()
                && self.client_context.native_document_binding.is_none(),
            // A stale request must fail in the range executor. It cannot
            // fall through to a relative deletion at an unknown caret.
            native_range_supported: pair_range.is_some()
                || self.client_context.gtk_word_range.is_some()
                || self.native_document_is_current(),
            terminal_erase_supported: (self.has_proven_terminal_input()
                && self.client_context.cursor_cell_width > 0)
                // Pin the chosen executor even on expiry. A stale receipt
                // rejects the edit below, never delegating to the daemon.
                || self.has_manual_terminal_line(),
        })
    }
    pub(crate) fn terminal_committed_tail_executor_available(&self) -> bool {
        let committed_tail_chars = self.last_tail_token_text().chars().count() as u32;
        committed_tail_chars > 0
            && self.text_target_edit_route(committed_tail_chars)
                == TextTargetEditRoute::TerminalErase
    }
}

impl WindowInteraction {
    pub(crate) fn admit_manual_toggle(engine: &LayIbusEngine) -> TextTargetAuthority {
        if engine.atomic.active {
            return TextTargetAuthority::AtomicOwned;
        }
        if engine.content_is_sensitive() {
            return TextTargetAuthority::Reject(WindowRejectReason::SensitiveContent);
        }
        if engine.client_context.gtk_word_range.is_some() && !engine.gtk_word_range_current() {
            return TextTargetAuthority::Reject(WindowRejectReason::MissingProvenDeleteCapability);
        }
        if engine.has_manual_terminal_line() && !engine.manual_terminal_line_is_current() {
            return TextTargetAuthority::Reject(WindowRejectReason::MissingProvenDeleteCapability);
        }
        match engine.manual_toggle_authority() {
            ManualToggleAuthority::ImeActiveComposition => {
                TextTargetAuthority::ActiveCompositionOwned
            }
            ManualToggleAuthority::ImeCommittedTail if engine.native_document_is_current() => {
                TextTargetAuthority::LocalNativeRangeCommit
            }
            ManualToggleAuthority::ImeCommittedTail
                if engine.terminal_committed_tail_executor_available() =>
            {
                TextTargetAuthority::LocalTerminalErase
            }
            ManualToggleAuthority::ImeCommittedTail if engine.gtk_word_range_current() => {
                TextTargetAuthority::LocalNativeRangeCommit
            }
            ManualToggleAuthority::ImeCommittedTail => TextTargetAuthority::DelegateExactImeTail,
            ManualToggleAuthority::DaemonWordBuffer => TextTargetAuthority::DelegateDaemonBuffer,
        }
    }

    pub(crate) fn admit_replace(engine: &LayIbusEngine, backspaces: u32) -> TextTargetAuthority {
        if engine.atomic.active {
            return TextTargetAuthority::AtomicOwned;
        }
        if !engine.content_allows_text_assistance() {
            return TextTargetAuthority::Reject(WindowRejectReason::SensitiveContent);
        }
        if engine
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.has_selection())
        {
            return TextTargetAuthority::Reject(WindowRejectReason::SelectionPresent);
        }
        match engine.text_target_edit_route(backspaces) {
            TextTargetEditRoute::NativeRangeCommit => TextTargetAuthority::LocalNativeRangeCommit,
            TextTargetEditRoute::ExactSurroundingText | TextTargetEditRoute::CommitOnly => {
                TextTargetAuthority::LocalSurroundingDeleteCommit
            }
            TextTargetEditRoute::TerminalErase => TextTargetAuthority::LocalTerminalErase,
            TextTargetEditRoute::Unsupported => {
                TextTargetAuthority::Reject(WindowRejectReason::MissingProvenDeleteCapability)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn manual_toggle_projects_only_the_actual_execution_disposition() {
        assert_eq!(
            manual_toggle_outcome_from_execution(None, ExecutionReceipt::DelegatedDaemonBuffer),
            ImeManualToggleOutcome::DelegateDaemon
        );
        assert_eq!(
            manual_toggle_outcome_from_execution(None, ExecutionReceipt::DelegatedExactImeTail),
            ImeManualToggleOutcome::DelegateExactImeTail
        );
        for execution in [
            ExecutionReceipt::Rejected,
            ExecutionReceipt::LocalErrorBeforeMutation,
            ExecutionReceipt::LocalIndeterminatePartial,
        ] {
            assert_eq!(
                manual_toggle_outcome_from_execution(None, execution),
                ImeManualToggleOutcome::NotHandled
            );
        }
        assert_eq!(
            manual_toggle_outcome_from_execution(Some(true), ExecutionReceipt::LocalPending,),
            ImeManualToggleOutcome::handled(true)
        );
        assert_eq!(
            manual_toggle_outcome_from_execution(Some(false), ExecutionReceipt::LocalCancelled,),
            ImeManualToggleOutcome::handled(false)
        );
    }

    #[test]
    fn daemon_authority_exposes_its_typed_ime_observation_without_claiming_ime_ownership() {
        assert_eq!(
            visible_text_for_source(
                VisibleTailSource::DaemonWordBuffer,
                "ignored-composition",
                "prefix ytn",
            ),
            "prefix ytn"
        );
        assert_eq!(
            VisibleTailSource::DaemonWordBuffer.bridge_state(),
            "passive:daemon-word-buffer"
        );
    }

    #[test]
    fn exact_handoff_cancellation_requires_matching_path_and_epoch() {
        let mut state = crate::protocol::SharedState {
            handoff_tail_buffer: "ghbdtn".to_string(),
            handoff_tail_epoch: 17,
            handoff_focus_receipt: Some("focus".to_string()),
            preserve_active_path_until: Some(Instant::now() + Duration::from_secs(1)),
            exact_manual_toggle_handoff_epoch: Some(17),
            exact_manual_toggle_handoff_path: Some("/engine/us".to_string()),
            ..Default::default()
        };

        assert!(!cancel_exact_manual_toggle_handoff_state(
            &mut state,
            18,
            "/engine/us"
        ));
        assert!(!cancel_exact_manual_toggle_handoff_state(
            &mut state,
            17,
            "/engine/ru"
        ));
        assert_eq!(state.handoff_tail_buffer, "ghbdtn");
        assert!(cancel_exact_manual_toggle_handoff_state(
            &mut state,
            17,
            "/engine/us"
        ));
        assert!(state.handoff_tail_buffer.is_empty());
        assert!(state.exact_manual_toggle_handoff_epoch.is_none());
        assert!(state.exact_manual_toggle_handoff_path.is_none());
    }
}
