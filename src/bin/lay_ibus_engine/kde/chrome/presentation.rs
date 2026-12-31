//! Native Chrome presentation of already authorized output on KDE.
//! The common tail owner and final result verifier retain their contracts.
use super::{LayIbusEngine, SurroundingTextSnapshot};
use crate::engine::SystemOutcomeKind;
use lay::text_edit::VisibleTailSource;

impl LayIbusEngine {
    /// Chrome reports no surrounding text on the new engine after a Space
    /// projection. Only a fresh whole-field sample may witness its separator.
    /// A stale layout inverse must never fall back to ordinary space reflow.
    pub(super) fn chrome_closed_projection(
        &self,
    ) -> Result<Option<crate::protocol::PendingImeAutoUndo>, ()> {
        let shared = self.shared.lock().map_err(|_| ())?;
        let Some(undo) = shared.pending_auto_undo.as_ref().filter(|u| {
            u.transition == lay::typing_cpu::ObservedSystemTransition::LayoutProjection
        }) else {
            return Ok(None);
        };
        if !self.owns_shared_context_state(&shared)
            || shared.active_path.as_deref() != Some(self.path.as_str())
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
            || shared.pending_auto_undo_retry.is_some()
            || shared.autocorrect_suppression.is_some()
            || crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, undo).is_some()
            || undo.kde_projection.is_some()
            || undo.kde_repeat.is_some()
            || undo.atomic_submission_proven
            || undo.boundary_forward_action.is_some()
            || undo.recorded_boundary_precondition.is_some()
            || undo.replacement != undo.visible_tail
        {
            return Err(());
        }
        let undo = undo.clone();
        // The quarantine check also reads shared state.
        drop(shared);
        let original = undo.original.strip_suffix(' ').ok_or(())?;
        let result = undo.replacement.strip_suffix([' ', '\u{a0}']).ok_or(())?;
        let ru = self.layout_gesture.layout_is_ru;
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.client_context.surrounding_text_supported
            || self.client_context.surrounding_text_callback_observed
            || self.client_context.exact_surrounding_refresh_available
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.atomic.active
            || self.atomic.speculation
            || self.context_handoff_sealed
            || !self.context_word_is_known()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || self.committed_tail.pending_visible_postcondition.is_some()
            || original.is_empty()
            || original.contains(char::is_whitespace)
            || original == result
            || self.live_context_token().is_none()
            || lay::keyboard::preferred_layout_for_text(original, ru) == ru
            || lay::keyboard::preferred_layout_for_text(result, !ru) != ru
            || lay::dict::convert(original, lay::dict::detect_direction(original)) != result
        {
            return Err(());
        }
        Ok(Some(undo))
    }

    pub(super) fn chrome_projection_continues(
        &self,
        record: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        matches!(self.chrome_closed_projection(), Ok(Some(current))
            if current.recorded_at == record.recorded_at && current.original == record.original)
    }

    pub(super) fn acknowledge_chrome_projection_separator(
        &mut self,
        record: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        let Some(actual) = self.client_context.surrounding_text_snapshot.clone() else {
            return false;
        };
        let Some(word) = record.original.strip_suffix(' ') else {
            return false;
        };
        self.native_document_is_current()
            && Self::chrome_inverse_matches_field(&actual, record)
            && self
                .install_projected_space_presentation(&actual.text, word, &record.replacement)
                .is_ok()
    }

    /// The field is the read witness. The two sides of the edit contain
    /// just the final word and its delimiter, even on a repeated gesture.
    pub(crate) fn chrome_spelling_extent(undo: &crate::protocol::PendingImeAutoUndo) -> bool {
        undo.visible_tail
            .strip_suffix(&undo.replacement)
            .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with([' ', '\u{a0}']))
    }

    /// With no IBus callback, a spelling receipt can only be joined to
    /// the first complete result observed for the same owned word.
    pub(super) fn chrome_spelling_dispatch(&self) -> Option<crate::protocol::PendingImeAutoUndo> {
        self.spelling_dispatch_for_observation(false)
    }

    pub(super) fn chrome_native_spelling_dispatch(
        &self,
    ) -> Option<crate::protocol::PendingImeAutoUndo> {
        self.spelling_dispatch_for_observation(true)
    }

    fn spelling_dispatch_for_observation(
        &self,
        native: bool,
    ) -> Option<crate::protocol::PendingImeAutoUndo> {
        let pending = self.committed_tail.pending_visible_postcondition.as_ref()?;
        let feedback = pending.feedback.as_ref()?;
        let undo = self.owned_spelling_record()?;
        let original = undo.original.strip_suffix(' ')?;
        let result = undo.replacement.strip_suffix(' ')?;
        let ru = self.layout_gesture.layout_is_ru;
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.client_context.surrounding_text_supported
            || self.client_context.surrounding_text_callback_observed
            || self.client_context.exact_surrounding_refresh_available
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.atomic.active
            || self.atomic.speculation
            || self.context_handoff_sealed
            || !self.context_word_is_known()
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || self.live_context_token().is_none()
            || undo.kde_repeat.is_some()
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.dispatched_at.elapsed() > std::time::Duration::from_millis(1500)
            || pending.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || pending.snapshot.source != VisibleTailSource::ImeActiveComposition
            || pending.native_document.is_some()
            || pending.expected_external_snapshot.is_some()
            || pending.space_boundary_commit.is_some()
            || pending.expected_suffix != undo.visible_tail
            || !Self::chrome_spelling_extent(&undo)
            || !matches!(feedback.kind, SystemOutcomeKind::Correction)
            || feedback.source != pending.snapshot.source
            || feedback.original != original
            || feedback.replacement != undo.replacement
        {
            return None;
        }
        let word_ok = |word: &str| {
            !word.is_empty()
                && !word.contains(char::is_whitespace)
                && lay::keyboard::preferred_layout_for_text(word, ru) == ru
        };
        if !word_ok(original) {
            return None;
        }
        if let Some(record) = undo.split_forward_action.as_deref() {
            // A split may request the native full-field observation only.
            // Neither two words nor a matching suffix prove the source edit.
            let (left, right) = result.split_once(' ')?;
            if !native
                || undo.visible_tail != undo.replacement
                || !word_ok(left)
                || !word_ok(right)
                || original.strip_prefix(left) != Some(right)
                || !record.action.is_single_token_space_split()
                || record.action.from_text() != original
                || record.action.to_text() != undo.replacement
            {
                return None;
            }
        } else if !word_ok(result) {
            return None;
        }
        Some(undo)
    }

    pub(super) fn chrome_inverse_matches_field(
        observed: &SurroundingTextSnapshot,
        undo: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        if undo.split_forward_action.is_some() {
            return observed.unselected_end()
                && observed.text == undo.replacement
                && observed.text == undo.visible_tail;
        }
        let Some(body) = observed.text.strip_suffix([' ', '\u{a0}']) else {
            return false;
        };
        // A retry after observing NBSP must see that same literal result.
        !observed.has_selection()
            && observed.cursor_pos as usize == observed.text.chars().count()
            && (observed.text == undo.visible_tail
                || undo.visible_tail.strip_suffix(' ') == Some(body))
    }

    pub(super) fn acknowledge_chrome_spelling(
        &mut self,
        undo: &crate::protocol::PendingImeAutoUndo,
    ) -> bool {
        let Some(binding) = self
            .client_context
            .native_document_binding
            .as_ref()
            .filter(|binding| binding.closed_manual && binding.is_current(self))
            .map(|binding| binding.for_result(self))
        else {
            return false;
        };
        let Some(observed) = self.client_context.surrounding_text_snapshot.clone() else {
            return false;
        };
        if !self.native_document_is_current()
            || !Self::chrome_inverse_matches_field(&observed, undo)
            || self
                .chrome_native_spelling_dispatch()
                .is_none_or(|current| current.recorded_at != undo.recorded_at)
            || self
                .install_spelling_space_presentation(&observed.text, undo)
                .is_err()
        {
            return false;
        }
        let Some(pending) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return false;
        };
        pending.expected_suffix.clone_from(&observed.text);
        pending.expected_external_snapshot = Some(observed);
        pending.native_document = Some(binding);
        true
    }

    /// A literal append can make Chrome render the preceding NBSP as ASCII.
    /// Validate the full observed field and the existing local append; this
    /// acknowledges presentation, without projecting an observation or edit.
    pub(super) fn acknowledge_native_word_separator_reflow(
        &mut self,
        actual: &SurroundingTextSnapshot,
    ) -> bool {
        if crate::trace::enabled() {
            crate::trace::record(serde_json::json!({
                "kind": "ibus_native_document", "stage": "word_separator_observation",
                "preparation_chain_refusal": self.managed_word_start_chain_invalid_reason(false),
                "native_preparation": self.native_word_preparation_identity().is_some(),
                "native_binding_current": self.client_context.native_document_binding.as_ref().is_some_and(|binding| binding.is_current(self)),
                "native_document_current": self.native_document_is_current(),
                "actual_cursor": actual.cursor_pos,
                "tail_chars": self.committed_tail.buffer.chars().count(),
                "tail_epoch": self.committed_tail.epoch,
            }).to_string());
        }
        if !self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|binding| binding.is_current(self))
            || self.context_handoff_sealed
            || !self.client_context.managed_input
            || self.composition.word_input_mode != Some(crate::engine::WordInputMode::ManagedCommit)
            || !self.composition.buffer.is_empty()
            || actual.has_selection()
            || actual.cursor_pos as usize > actual.text.chars().count()
            || self.native_word_preparation_identity().is_none()
        {
            return false;
        }
        let Some(effect) = self.client_context.managed_commit_snapshot_floor else {
            return false;
        };
        if effect.focus_serial != self.client_context.focus_serial
            || effect.runtime_owner_lease_identity
                != self.client_context.runtime_owner_lease_identity
            || effect.layout_generation != self.layout_gesture.layout_generation
            || effect.tail_epoch != self.committed_tail.epoch
            || effect.observation_revision > self.client_context.surrounding_observation_revision
        {
            return false;
        }
        let token = self.last_tail_token_text();
        if token.is_empty() || !token.chars().all(char::is_alphabetic) {
            return false;
        }
        let Some(prefix) = self
            .committed_tail
            .buffer
            .strip_suffix(&token)
            .and_then(|prefix| prefix.strip_suffix('\u{a0}'))
        else {
            return false;
        };
        let Some(projected) = self.managed_word_start_preparation_snapshot() else {
            return false;
        };
        let Some(slot) = projected
            .cursor_pos
            .checked_sub(token.chars().count() as u32 + 1)
        else {
            return false;
        };
        if projected.text.chars().nth(slot as usize) != Some('\u{a0}') {
            return false;
        }
        let prefix_before_space: String = projected.text.chars().take(slot as usize).collect();
        let observed_prefix: String = actual
            .text
            .chars()
            .take(actual.cursor_pos as usize)
            .collect();
        let Some(observed_word) = observed_prefix.strip_prefix(&format!("{prefix_before_space} "))
        else {
            return false;
        };
        let witness = self.client_context.managed_word_start.as_ref().unwrap();
        if !token.starts_with(observed_word)
            || (observed_word.chars().count() as u64) < witness.anchored_token_chars()
            || !actual
                .text
                .chars()
                .skip(actual.cursor_pos as usize)
                .eq(projected.text.chars().skip(projected.cursor_pos as usize))
        {
            return false;
        }
        let actual_tail = format!("{prefix} {token}");
        if !self.acknowledge_managed_word_separator_presentation(&actual_tail) {
            return false;
        }
        self.invalidate_space_autocorrect_path();
        crate::trace::record(
            r#"{"kind":"ibus_native_document","stage":"word_separator_presentation_acknowledged","sent":160,"observed":32}"#,
        );
        true
    }

    /// An owned closing Space can reach Chrome through literal input rather
    /// than a pending edit. Recognize only that tail slot; keep all earlier
    /// owned characters exact and leave scope, epoch and layout unchanged.
    pub(super) fn acknowledge_native_closing_space(&mut self) -> bool {
        if !self.native_document_is_current()
            || self.context_handoff_sealed
            || self.committed_tail.pending_visible_postcondition.is_some()
        {
            return false;
        }
        let Some(body) = self.committed_tail.buffer.strip_suffix(' ') else {
            return false;
        };
        let actual_tail = format!("{body}\u{a0}");
        if !self
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|actual| {
                !actual.has_selection()
                    && actual
                        .suffix_before_cursor(self.committed_tail.buffer.chars().count())
                        .as_deref()
                        == Some(actual_tail.as_str())
            })
        {
            return false;
        }
        if self
            .acknowledge_owned_space_tail(&actual_tail, None)
            .is_err()
        {
            return false;
        }
        self.arm_native_observed_word_boundary();
        crate::trace::record(
            r#"{"kind":"ibus_native_document","stage":"closing_space_presentation_acknowledged","sent":32,"observed":160}"#,
        );
        true
    }

    /// Chrome can render a layout edit's newly emitted final Space as NBSP.
    /// Compare the complete field, caret and selection; only that emitted slot
    /// may differ. Then reuse the tail owner's existing presentation receipt.
    pub(super) fn acknowledge_native_layout_space(&mut self) -> bool {
        let Some(pending) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            return false;
        };
        if !self.native_document_is_current()
            || self.context_handoff_sealed
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.snapshot.source != VisibleTailSource::ImeCommittedTail
            || pending.expected_suffix != self.committed_tail.buffer
            || pending.feedback.as_ref().is_some_and(|feedback| {
                !matches!(feedback.kind, SystemOutcomeKind::LayoutProjection)
            })
            || !pending.native_document.as_ref().is_some_and(|expected| {
                expected.is_current(self)
                    && self
                        .client_context
                        .native_document_binding
                        .as_ref()
                        .is_some_and(|actual| actual.identity == expected.identity)
            })
        {
            return false;
        }
        // A spelling undo has no deferred layout action. Use its recorded
        // emitted word only for an exact, same-field native return.
        let spelling = pending.kde_correction_return.as_ref().filter(|record| {
            self.pending_closed_manual_return()
                && record.visible_tail == pending.expected_suffix
                && Self::chrome_spelling_extent(record)
                && pending
                    .expected_external_snapshot
                    .as_ref()
                    .is_some_and(|s| {
                        s.text == record.visible_tail
                            && s.cursor_pos as usize == s.text.chars().count()
                    })
        });
        let (Some(expected), Some(body), Some(sent)) = (
            pending.expected_external_snapshot.as_ref(),
            pending.expected_suffix.strip_suffix(' '),
            pending
                .layout_sync_text
                .as_deref()
                .or_else(|| spelling.map(|record| record.replacement.as_str()))
                .filter(|sent| sent.ends_with(' ')),
        ) else {
            return false;
        };
        if expected.has_selection()
            || expected
                .suffix_before_cursor(sent.chars().count())
                .as_deref()
                != Some(sent)
        {
            return false;
        }
        let Some(slot) = expected.cursor_pos.checked_sub(1).map(|p| p as usize) else {
            return false;
        };
        let mut text: Vec<_> = expected.text.chars().collect();
        if text.get(slot) != Some(&' ') {
            return false;
        }
        text[slot] = '\u{a0}';
        let observed = SurroundingTextSnapshot::new(
            text.into_iter().collect(),
            expected.cursor_pos,
            expected.anchor_pos,
        );
        if self.client_context.surrounding_text_snapshot.as_ref() != Some(&observed) {
            return false;
        }
        let actual_tail = format!("{body}\u{a0}");
        let aligns_spelling = spelling.is_some();
        if self
            .acknowledge_owned_space_tail(&actual_tail, None)
            .is_err()
        {
            return false;
        }
        // The owner call above retains the pending result under this exclusive
        // engine borrow. Its original deadline, feedback and scope stay intact.
        if let Some(pending) = self.committed_tail.pending_visible_postcondition.as_mut() {
            if aligns_spelling {
                if let Some(record) = pending.kde_correction_return.as_mut() {
                    record.replacement.pop();
                    record.replacement.push('\u{a0}');
                    record.visible_tail.clone_from(&actual_tail);
                }
            }
            pending.expected_suffix = actual_tail;
            pending.expected_external_snapshot = Some(observed);
        }
        crate::trace::record(
            r#"{"kind":"ibus_native_document","stage":"layout_space_presentation_acknowledged","sent":32,"observed":160}"#,
        );
        true
    }
}
