//! A confirmed blank field can request a layout change, never a text edit.
use crate::engine::LayIbusEngine;
use crate::window_interaction::SurroundingTextSnapshot;
use lay::desktop::LayoutBackend;

fn empty_receipt(callback: bool, snapshot: Option<&SurroundingTextSnapshot>) -> bool {
    callback
        && snapshot.is_some_and(|s| s.text.is_empty() && s.cursor_pos == 0 && s.anchor_pos == 0)
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct EmptyFieldObservation {
    pub(crate) allow_desktop: bool,
    pub(crate) terminal_purpose: Option<u32>,
    focus_serial: u64,
    owner_lease: u64,
    observation_revision: u64,
    layout_generation: u64,
    tail_epoch: u64,
}

impl LayIbusEngine {
    fn kde_manual_layout_eligible(&self) -> bool {
        self.config.trigger == "double-lshift"
            && self.config.active_layout_backend() == LayoutBackend::Kde
            && !self.atomic.speculation
            && self.live_layout_intent_token().is_some()
            && self.kde_layout_state_settled()
    }

    pub(crate) async fn kde_refresh_idle_terminal_for_layout(&mut self) {
        if self.kde_manual_layout_eligible()
            && self.committed_tail.buffer.is_empty()
            && !self.layout_gesture.pending_manual_toggle
            && self.client_context.surrounding_text_snapshot.is_none()
        {
            // The first gesture can precede the terminal receipt after handoff.
            // Reuse the ordinary once-per-focus probe before testing eligibility.
            self.refresh_terminal_focus_if_ready().await;
        }
    }

    // Enter can commit preedit and then let the client clear the widget.
    // No layout action can finish or consume a pending edit.
    fn kde_layout_state_settled(&self) -> bool {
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

    pub(crate) fn kde_blank_field_probe(&self) -> Option<EmptyFieldObservation> {
        let context = &self.client_context;
        let callback = context.surrounding_text_callback_observed;
        let snapshot = context.surrounding_text_snapshot.as_ref();
        if !self.kde_manual_layout_eligible()
            || context.native_document_binding.is_some()
            || self.layout_gesture.pending_manual_toggle
            || self.layout_gesture.pending_manual_refresh_at.is_some()
        {
            return None;
        }
        // A terminal without a cursor cell cannot acquire the native key
        // route. Only ask for a separate, layout-only X11 observation.
        let terminal_purpose = (self.kde_no_field_state()
            && context.preedit_text_supported
            && !context.exact_surrounding_refresh_available
            && context.terminal_focus_receipt.is_none()
            && match context.content_purpose {
                crate::engine::IBUS_INPUT_PURPOSE_TERMINAL => {
                    !context.surrounding_text_supported
                        && (5..=32).contains(&context.cursor_cell_width)
                }
                // XIM can start with capability 41 before any field callback.
                // The X server and KWin must still both identify WezTerm.
                0 => context.cursor_cell_width == 0,
                _ => false,
            })
        .then_some(context.content_purpose);
        if self.uses_native_terminal_input() && terminal_purpose.is_none() {
            return None;
        }
        let fresh = self.fresh_exact_manual_source_read_allowed();
        let eligible = if callback || snapshot.is_some() {
            // After a client has cleared the field, its observed empty state
            // can disagree with either the old mirror or its word lineage.
            // Verify that claim independently instead of projecting the word.
            empty_receipt(callback, snapshot) && !fresh && context.surrounding_text_supported
        } else {
            // A client without a fresh word read can still prove an empty
            // control. No local text is evidence for requesting the probe
            // only. Never extend the Plasma desktop exception to this case.
            fresh || self.kde_no_field_state()
        };
        if !eligible {
            return None;
        }
        Some(EmptyFieldObservation {
            allow_desktop: fresh,
            terminal_purpose,
            focus_serial: context.focus_serial,
            owner_lease: context.runtime_owner_lease_identity,
            observation_revision: context.surrounding_observation_revision,
            layout_generation: self.layout_gesture.layout_generation,
            tail_epoch: self.committed_tail.epoch,
        })
    }

    pub(crate) fn kde_no_field_state(&self) -> bool {
        let context = &self.client_context;
        self.committed_tail.buffer.is_empty()
            && !context.surrounding_text_callback_observed
            && context.surrounding_text_snapshot.is_none()
            && self
                .live_context_token()
                .is_some_and(|token| token.word_scope().lineage().observed_suffix_chars == 0)
    }

    pub(crate) fn kde_layout_only_requested(&self) -> bool {
        if !self.kde_manual_layout_eligible() || !self.committed_tail.buffer.is_empty() {
            return false;
        }
        let context = &self.client_context;
        let callback = context.surrounding_text_callback_observed;
        let snapshot = context.surrounding_text_snapshot.as_ref();
        if crate::trace::enabled() {
            crate::trace::record(
                serde_json::json!({
                    "kind":"ibus_manual_toggle_source",
                    "pty":self.uses_native_terminal_input(),
                    "focus":context.terminal_focus_receipt.is_some(),
                    "suffix":self.live_context_token().map(|t|t.word_scope().lineage().observed_suffix_chars),
                    "exact":context.exact_surrounding_refresh_available,
                    "same":context.terminal_focus_receipt==self.terminal_input_focus_receipt(),
                    "ready":self.kde_layout_state_settled(),
                    "fresh":self.fresh_exact_manual_source_read_allowed(),
                    "callback":callback,
                    "snapshot":snapshot.is_some(),
                    "empty":empty_receipt(callback,snapshot),
                    "bound":context.native_document_binding.is_some(),
                })
                .to_string(),
            );
        }
        if self.uses_native_terminal_input() {
            // Terminal focus proves the recipient of a layout command only.
            // Never interpret a PTY screen as editable text or a blank line.
            return context.terminal_focus_receipt.is_some()
                && context.terminal_focus_receipt == self.terminal_input_focus_receipt()
                && !callback
                && snapshot.is_none()
                && context.native_document_binding.is_none()
                && !context.exact_surrounding_refresh_available
                && !self.layout_gesture.pending_manual_toggle
                && self
                    .live_context_token()
                    .is_some_and(|token| token.word_scope().lineage().observed_suffix_chars == 0);
        }
        empty_receipt(callback, snapshot) && self.fresh_exact_manual_source_read_allowed()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_current_empty_receipt_confirms_a_blank_field() {
        let empty = SurroundingTextSnapshot::new(String::new(), 0, 0);
        assert!(empty_receipt(true, Some(&empty)));
        assert!(!empty_receipt(false, Some(&empty)));
        assert!(!empty_receipt(true, None));
        for (text, cursor, anchor) in [
            ("", 1, 0),
            ("", 0, 1),
            ("", 1, 1),
            (" ", 1, 1),
            ("word", 0, 0),
            ("word", 4, 4),
            ("word", 4, 0),
        ] {
            let snapshot = SurroundingTextSnapshot::new(text.into(), cursor, anchor);
            assert!(!empty_receipt(true, Some(&snapshot)));
        }
    }

    fn idle_engine() -> LayIbusEngine {
        use crate::context_admission::{
            ActivationOutcome, ContextAdmissionAdapter, WordCompleteness,
        };
        use std::sync::{Arc, Mutex};

        let path = "/test/terminal_layout_only";
        let (adapter, grant, _peer) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_pty_layout",
            WordCompleteness::UnknownStart,
            17,
        );
        let mut engine = LayIbusEngine::new_from_component(
            path.into(),
            Arc::new(Mutex::new(Default::default())),
            Some(adapter),
            "lay-ime-us",
            true,
            lay::config::LayConfig {
                layout_backend: "kde".into(),
                trigger: "double-lshift".into(),
                ..Default::default()
            },
        );
        assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
        engine.shared.lock().unwrap().active_path = Some(path.into());
        engine
    }

    #[test]
    fn idle_field_without_surrounding_support_can_only_request_observation() {
        let mut engine = idle_engine();
        engine.client_context.surrounding_text_supported = false;
        engine.client_context.exact_surrounding_refresh_available = false;
        assert!(!engine.fresh_exact_manual_source_read_allowed());
        assert!(!engine.kde_layout_only_requested());
        let before = engine.kde_blank_field_probe().expect("check actual field");
        assert!(!before.allow_desktop);
        engine.client_context.surrounding_observation_revision += 1;
        assert_ne!(engine.kde_blank_field_probe(), Some(before));
        engine.client_context.surrounding_text_callback_observed = true;
        assert!(engine.kde_blank_field_probe().is_none());
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("x".into(), 1, 0));
        assert!(engine.kde_blank_field_probe().is_none());
        engine.client_context.surrounding_text_callback_observed = false;
        assert!(engine.kde_blank_field_probe().is_none());
        engine.client_context.surrounding_text_snapshot = None;
        engine.committed_tail.buffer = "x".into();
        assert!(engine.kde_blank_field_probe().is_none());
        engine.committed_tail.buffer.clear();
        engine.layout_gesture.pending_manual_toggle = true;
        assert!(engine.kde_blank_field_probe().is_none());
        engine.layout_gesture.pending_manual_toggle = false;
        engine.composition.buffer = "x".into();
        assert!(engine.kde_blank_field_probe().is_none());
        engine.composition.buffer.clear();
        engine.config.layout_backend = "gnome".into();
        assert!(engine.kde_blank_field_probe().is_none());
        engine.config.layout_backend = "kde".into();
        engine.client_context.content_purpose =
            crate::window_interaction::IBUS_INPUT_PURPOSE_PASSWORD;
        assert!(engine.kde_blank_field_probe().is_none());
    }

    #[test]
    fn terminal_layout_command_requires_live_idle_field_without_text_or_selection() {
        use crate::engine::IBUS_INPUT_PURPOSE_TERMINAL;
        let mut engine = idle_engine();
        engine.client_context.preedit_text_supported = true;
        engine.client_context.surrounding_text_supported = true;
        engine.client_context.exact_surrounding_refresh_available = false;
        engine.client_context.content_purpose = 0;
        engine.client_context.cursor_cell_width = 0;
        assert_eq!(
            engine.kde_blank_field_probe().unwrap().terminal_purpose,
            Some(0)
        );
        engine.client_context.surrounding_text_callback_observed = true;
        assert!(engine.kde_blank_field_probe().is_none());
        engine.client_context.surrounding_text_callback_observed = false;
        engine.client_context.preedit_text_supported = false;
        engine.client_context.content_purpose = IBUS_INPUT_PURPOSE_TERMINAL;
        engine.client_context.surrounding_text_supported = false;
        engine.client_context.exact_surrounding_refresh_available = false;
        assert!(engine.kde_blank_field_probe().is_none());
        assert!(!engine.kde_layout_only_requested());
        engine.client_context.preedit_text_supported = true;
        engine.client_context.cursor_cell_width = 8;
        let probe = engine
            .kde_blank_field_probe()
            .expect("verify terminal through X11");
        assert_eq!(probe.terminal_purpose, Some(IBUS_INPUT_PURPOSE_TERMINAL));
        assert!(!engine.kde_layout_only_requested());
        assert!(engine.client_context.terminal_focus_receipt.is_none());
        engine.committed_tail.buffer = "typed".into();
        assert!(engine.kde_blank_field_probe().is_none());
        engine.committed_tail.buffer.clear();
        engine.client_context.terminal_focus_receipt = Some("old field".into());
        assert!(engine.kde_blank_field_probe().is_none());
        assert!(!engine.kde_layout_only_requested());
        engine.client_context.terminal_focus_receipt = engine.terminal_input_focus_receipt();
        assert!(!engine.fresh_exact_manual_source_read_allowed());
        assert!(engine.kde_no_field_state());
        engine.client_context.surrounding_text_callback_observed = true;
        assert!(!engine.kde_no_field_state());
        engine.client_context.surrounding_text_callback_observed = false;
        assert!(engine.kde_layout_only_requested());
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("x".into(), 1, 0));
        assert!(!engine.kde_no_field_state());
        assert!(!engine.kde_layout_only_requested());
        engine.client_context.surrounding_text_snapshot = None;
        engine.composition.buffer = "x".into();
        assert!(!engine.kde_layout_only_requested());
        engine.composition.buffer.clear();
        engine.composition.preedit_visible = true;
        assert!(!engine.kde_layout_only_requested());
        engine.composition.preedit_visible = false;
        engine.committed_tail.buffer = "x".into();
        assert!(!engine.kde_no_field_state());
        assert!(!engine.kde_layout_only_requested());
        engine.committed_tail.buffer.clear();
        engine.layout_gesture.pending_manual_toggle = true;
        assert!(!engine.kde_layout_only_requested());
        engine.layout_gesture.pending_manual_toggle = false;
        assert!(engine.kde_layout_only_requested());
        engine.config.layout_backend = "gnome".into();
        assert!(!engine.kde_layout_only_requested());
        engine.config.layout_backend = "kde".into();
        engine.context_handoff_sealed = true;
        assert!(!engine.kde_layout_only_requested());
    }
}
