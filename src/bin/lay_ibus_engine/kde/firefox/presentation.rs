//! Firefox rich editors reflow the separator preceding an owned word.
//! The existing postcondition and tail owner validate and retain actual text.
use super::{
    firefox_hint_geometry::is_firefox_process, LayIbusEngine, SurroundingTextSnapshot, IO_BUDGET,
};
use crate::engine::PendingVisiblePostcondition;
use lay::{desktop::LayoutBackend, text_edit::VisibleTailSource};
use std::time::Instant;

impl LayIbusEngine {
    // A native replay may finish while Firefox withholds its first complete
    // field until another key arrives. Remember only an on-time completion.
    pub(crate) fn kde_completed_space_deadline(
        &self,
        token: &str,
        carried: Option<&crate::protocol::ExactManualToggleSuppression>,
    ) -> Option<Instant> {
        if !self.stock_pair_client()
            || self.layout_gesture.pending_manual_toggle
            || self.committed_tail.pending_visible_postcondition.is_some()
        {
            return None;
        }
        let scope = self.exact_replay_reset_provenance(true)?;
        (scope.replacement == token
            && carried.is_none_or(|prior| prior == &scope)
            && scope.held_boundary.is_none()
            && scope.native_press_count
                == scope.original_suffix.chars().count() + token.chars().count())
        .then_some(scope.expires_at)
    }

    pub(crate) fn kde_delayed_space_candidate(&self, snapshot: &SurroundingTextSnapshot) -> bool {
        let Some(pending) = self.context_reset_rereceipt.as_ref() else {
            return false;
        };
        let Some(delivery) = pending.delivered_space else {
            return false;
        };
        if Instant::now() <= delivery.deadline
            || pending.confirmed
            || pending.tail_epoch != self.committed_tail.epoch
            || self.layout_gesture.pending_manual_toggle
            || self.committed_tail.pending_visible_postcondition.is_some()
            || !self.stock_pair_client()
            || snapshot.has_selection()
            || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return false;
        }
        let Some(body) = pending.token_text.strip_suffix(' ') else {
            return false;
        };
        // This shape only warrants a Firefox identity probe. It does not
        // authenticate a word or restore a missing replay receipt.
        !body.is_empty()
            && body.chars().all(char::is_alphabetic)
            && snapshot
                .text
                .strip_suffix('\u{a0}')
                .is_some_and(|text| text.ends_with(body))
    }

    pub(crate) fn kde_observed_delayed_space(
        &self,
        previous_revision: u64,
        previous: Option<&SurroundingTextSnapshot>,
    ) -> Option<crate::protocol::ExactManualToggleSuppression> {
        let p = self.context_reset_rereceipt.as_ref()?;
        if p.armed_revision != previous_revision
            || previous_revision.checked_add(1)
                != Some(self.client_context.surrounding_observation_revision)
            || !self.kde_delayed_space_candidate(
                self.client_context.surrounding_text_snapshot.as_ref()?,
            )
        {
            return None;
        }
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return None;
        };
        let snapshot = self.client_context.surrounding_text_snapshot.as_ref()?;
        let delivery = p.delivered_space?;
        let original_revision = delivery.original_revision;
        if original_revision != previous_revision {
            // Firefox can first show exactly the deletion of the old
            // closing Space. No other observation may move this boundary.
            let prior = previous?;
            let old = local.original_suffix.strip_suffix([' ', '\u{a0}'])?;
            if original_revision.checked_add(1) != Some(previous_revision)
                || old.is_empty()
                || !old.chars().all(char::is_alphabetic)
                || prior.cursor_pos as usize != prior.text.chars().count()
                || !self.exact_replay_contains_prior_snapshot(prior)
                || prior
                    .text
                    .strip_prefix(local.observed_external_prefix.as_deref()?)?
                    .strip_prefix(&local.unchanged_prefix)?
                    != old
            {
                return None;
            }
        }
        if local != shared
            || delivery.deadline != local.expires_at
            || p.token_text != local.replacement
            || snapshot
                .text
                .strip_prefix(local.observed_external_prefix.as_deref()?)?
                .strip_prefix(&local.unchanged_prefix)?
                .strip_suffix('\u{a0}')?
                != local.replacement.strip_suffix(' ')?
            || local.held_boundary.is_some()
            || local.native_press_count
                != local.original_suffix.chars().count() + local.replacement.chars().count()
            || local.epoch.checked_add(local.native_press_count as u64)
                != Some(self.committed_tail.epoch)
            || !self.exact_replay_scope_is_current_except_expiry(&local)
            || !self
                .context_admission
                .as_ref()?
                .exact_replay_reset_provenance_is_current(local.source_token.as_deref()?)
        {
            return None;
        }
        Some(local)
    }

    /// A factory receiver has no sender-side pending postcondition. Its
    /// first whole-field callback can still witness this exact separator.
    pub(crate) fn observe_transferred_projection_space(&mut self) {
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || !self.committed_tail.buffer.ends_with(' ')
        {
            return;
        }
        let Some(actual) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return;
        };
        if actual.has_selection()
            || actual.text.strip_suffix('\u{a0}') != self.committed_tail.buffer.strip_suffix(' ')
            || actual.cursor_pos as usize != actual.text.chars().count()
        {
            return;
        }
        let Some(undo) = self.transferred_kde_inverse(false) else {
            return;
        };
        let Some(word) = undo.original.strip_suffix(' ') else {
            return;
        };
        let observed = actual.text.clone();
        let _ = self.install_projected_space_presentation(&observed, word, &undo.replacement);
    }

    pub(crate) fn reset_projection_inverse_is_current(&self) -> bool {
        self.transferred_kde_inverse(true)
            .is_some_and(|undo| self.stock_projection_inverse_visible(&undo))
    }

    /// This is a timing choice for a previously recorded layout inverse.
    /// It cannot certify delivery or grant permission to edit the field.
    pub(crate) fn stock_projection_inverse_visible(
        &self,
        undo: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Kde
            && undo.transition == lay::typing_cpu::ObservedSystemTransition::LayoutProjection
            && undo.boundary_forward_action.is_none()
            && undo.recorded_boundary_precondition.is_none()
            && !undo.atomic_submission_proven
            && !self.atomic.active
            && !self.context_handoff_sealed
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
            && self.client_context.native_document_binding.is_none()
            && !self.client_context.exact_surrounding_refresh_available
            && self.committed_tail.pending_visible_postcondition.is_none()
            && self.composition.buffer.is_empty()
            && undo.visible_tail == undo.replacement
            && self.committed_tail.buffer == undo.replacement
            && undo.replacement.split_whitespace().count() == 1
            && undo.original.ends_with(' ')
            && self.current_external_snapshot_agrees_with_owned_tail()
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|s| s.text == undo.replacement)
    }

    pub(crate) fn kde_firefox_projection_inverse_mode(
        &self,
        undo: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        self.config.auto_switch_layout
            && self.stock_projection_inverse_visible(undo)
            && self.kde_firefox_xrdp_projection_client()
    }

    pub(crate) fn kde_firefox_xrdp_projection_client(&self) -> bool {
        std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
            && self.kde_firefox_preedit_echo_client_is_current()
    }

    /// The first committed letter makes a trailing NBSP internal. This only
    /// selects a potential observation. The Reset owner still has to confirm
    /// the very next snapshot and the same live Firefox client.
    pub(crate) fn kde_firefox_first_append_reflows_space(
        &self,
        actual: &SurroundingTextSnapshot,
    ) -> bool {
        let Some(pending) = self.context_reset_rereceipt.as_ref() else {
            return false;
        };
        if pending.confirmed
            || pending.observed_suffix_chars != 1
            || pending.tail_epoch != self.committed_tail.epoch
            || self.config.active_layout_backend() != LayoutBackend::Kde
            || self.client_context.exact_surrounding_refresh_available
            || !self.client_context.surrounding_text_supported
            || self.client_context.native_document_binding.is_some()
            || self.content_is_sensitive()
            || self.atomic.active
            || self.context_handoff_sealed
            || actual.has_selection()
            || self.uses_native_terminal_input()
        {
            return false;
        }
        let letter = pending.token_text.as_str();
        let Some(prefix) = self
            .committed_tail
            .buffer
            .strip_suffix(letter)
            .and_then(|s| s.strip_suffix('\u{a0}'))
        else {
            return false;
        };
        !prefix.is_empty()
            && !prefix.ends_with(char::is_whitespace)
            && letter.chars().count() == 1
            && letter.chars().all(char::is_alphabetic)
            && actual
                .text
                .strip_prefix(prefix)
                .and_then(|s| s.strip_prefix(' '))
                == Some(letter)
            && actual.cursor_pos as usize == actual.text.chars().count()
    }

    pub(crate) fn acknowledge_kde_firefox_first_append(&mut self) {
        let Some(actual) = self
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .filter(|s| self.kde_firefox_first_append_reflows_space(s))
            .map(|s| s.text.clone())
        else {
            return;
        };
        if self.acknowledge_tail_word_separator_presentation(&actual) {
            self.invalidate_space_autocorrect_path();
            crate::trace::record(
                r#"{"kind":"ibus_owned_space_boundary","stage":"client_acknowledged","source":"kde_firefox_first_append","sent":160,"observed":32}"#,
            );
        }
    }

    // A repeat may outlive a soft Reset, never a different observed field.
    // The existing undo slot has already checked its own epoch, owner, TTL,
    // revision and visible tail. Grant only that inverse, not KnownStart.
    pub(crate) fn stock_spelling_repeat_is_current(&self) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Kde
            && self.client_context.surrounding_text_supported
            && !self.client_context.exact_surrounding_refresh_available
            && self.client_context.native_document_binding.is_none()
            && !self.context_handoff_sealed
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
            && !self.atomic.active
            && !self.atomic.speculation
            && self.composition.buffer.is_empty()
            && self.live_context_token().is_some()
            && self.committed_tail.pending_visible_postcondition.is_none()
            && !self.exact_replay_quarantine_active()
            && !self.exact_replay_tail_change_quarantined
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|field| {
                    !field.has_selection()
                        && field.text == self.committed_tail.buffer
                        && field.cursor_pos as usize == field.text.chars().count()
                })
            && self
                .owned_spelling_inverse()
                .is_some_and(|undo| undo.kde_repeat.is_some())
    }

    fn acknowledge_spelling_return_space(
        &mut self,
        pending: &mut PendingVisiblePostcondition,
    ) -> bool {
        let (Some(record), Some(expected), Some(observed)) = (
            pending.kde_correction_return.as_ref(),
            pending.expected_external_snapshot.as_ref(),
            self.client_context.surrounding_text_snapshot.as_ref(),
        ) else {
            return false;
        };
        let Some(body) = pending.expected_suffix.strip_suffix(' ') else {
            return false;
        };
        if pending.snapshot.source != VisibleTailSource::ImeCommittedTail
            || pending.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.feedback.is_some()
            || pending.space_boundary_commit.is_some()
            || pending.native_document.is_some()
            || self.client_context.native_document_binding.is_some()
            || !self.client_context.surrounding_text_supported
            || self.client_context.exact_surrounding_refresh_available
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.atomic.active
            || self.context_handoff_sealed
            || self.live_context_token().is_none()
            || !record
                .kde_repeat
                .as_ref()
                .is_some_and(|receipt| receipt.awaits_stock_result(self))
            || record.replacement != pending.expected_suffix
            || record.visible_tail != pending.expected_suffix
            || self.committed_tail.buffer != pending.expected_suffix
            || expected.text != pending.expected_suffix
            || body.is_empty()
            || body.contains(char::is_whitespace)
            || expected.has_selection()
            || expected.cursor_pos as usize != expected.text.chars().count()
            || observed.has_selection()
            || observed.cursor_pos != expected.cursor_pos
            || observed.text.strip_suffix('\u{a0}') != Some(body)
        {
            return false;
        }
        let actual = observed.clone();
        if self
            .acknowledge_owned_space_tail(&actual.text, None)
            .is_err()
        {
            return false;
        }
        if let Some(record) = pending.kde_correction_return.as_mut() {
            record.replacement.clone_from(&actual.text);
            record.visible_tail.clone_from(&actual.text);
        }
        pending.expected_suffix.clone_from(&actual.text);
        pending.expected_external_snapshot = Some(actual);
        true
    }

    // The whole corrected or projected field must attest this one emitted slot.
    fn acknowledge_autocorrect_space(&mut self, pending: &mut PendingVisiblePostcondition) -> bool {
        let Some(feedback) = pending.feedback.as_ref() else {
            return false;
        };
        if feedback.source != VisibleTailSource::ImeActiveComposition
            || pending.snapshot.source != feedback.source
            || pending.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.expected_external_snapshot.is_some()
            || pending.expected_suffix != feedback.replacement
            || pending.expected_suffix != self.committed_tail.buffer
            || pending.space_boundary_commit.is_some()
            || pending.native_document.is_some()
            || self.client_context.native_document_binding.is_some()
            || self.client_context.exact_surrounding_refresh_available
            || !self.client_context.surrounding_text_supported
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.atomic.active
            || self.context_handoff_sealed
            || self.live_context_token().is_none()
        {
            return false;
        }
        let Some(body) = pending.expected_suffix.strip_suffix(' ') else {
            return false;
        };
        let Some(actual) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return false;
        };
        if body.is_empty()
            || body.contains(char::is_whitespace)
            || actual.has_selection()
            || actual.text.strip_suffix('\u{a0}') != Some(body)
            || actual.cursor_pos as usize != actual.text.chars().count()
        {
            return false;
        }
        let observed = actual.clone();
        let installed = match feedback.kind {
            crate::engine::SystemOutcomeKind::LayoutProjection => self
                .install_projected_space_presentation(
                    &observed.text,
                    &feedback.original,
                    &feedback.replacement,
                ),
            crate::engine::SystemOutcomeKind::Correction => self.install_observed_correction_space(
                &observed.text,
                &feedback.original,
                &feedback.replacement,
            ),
        };
        if installed.is_err() {
            return false;
        }
        pending.expected_suffix.clone_from(&observed.text);
        pending.expected_external_snapshot = Some(observed);
        true
    }

    pub(crate) fn acknowledge_kde_firefox_preedit_space_postcondition(
        &mut self,
        pending: &mut PendingVisiblePostcondition,
    ) -> bool {
        if self.config.active_layout_backend() == LayoutBackend::Kde {
            if pending.kde_correction_return.is_some() {
                return self.acknowledge_spelling_return_space(pending);
            }
            if pending.feedback.is_some() {
                return self.acknowledge_autocorrect_space(pending);
            }
        }
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || !self.client_context.exact_surrounding_refresh_available
            || self.content_is_sensitive()
            || self.atomic.active
            || self.context_handoff_sealed
            || pending.snapshot.source != VisibleTailSource::ImeActiveComposition
            || !pending
                .expected_external_snapshot
                .as_ref()
                .is_some_and(|expected| {
                    expected.text.ends_with(' ') && expected.text.contains('\u{a0}')
                })
            || !self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|actual| actual.text.ends_with('\u{a0}'))
        {
            return false;
        }
        let Some(token) = self.live_context_token() else {
            return false;
        };
        // Use the canonical desktop provider, as the adjacent Firefox geometry
        // reader does. This read selects presentation only, never edit rights.
        let deadline = Instant::now() + IO_BUDGET;
        let Ok(focused) = super::super::desktop::kde::observe_focused_window_until(deadline) else {
            return false;
        };
        let Ok(exe) = std::fs::read_link(format!("/proc/{}/exe", focused.pid)) else {
            return false;
        };
        if Instant::now() >= deadline
            || !is_firefox_process(&exe)
            || self.live_context_token().as_ref() != Some(&token)
            || !self.acknowledge_owned_preedit_space_reflow(pending)
        {
            return false;
        }
        crate::trace::record(
            r#"{"kind":"ibus_owned_space_boundary","stage":"client_acknowledged","source":"kde_firefox_preedit_reflow","preceding_sent":160,"preceding_observed":32,"closing_sent":32,"closing_observed":160}"#,
        );
        true
    }
}
