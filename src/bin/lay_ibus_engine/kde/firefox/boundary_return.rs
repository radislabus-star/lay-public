//! A matched Firefox Reset can clear the start while a verified pair
//! correction is still waiting for its exact result. Keep its only inverse
//! in the existing undo slot. Never reconstruct a pair from observed text.
use crate::{
    context_admission::AdmissionToken,
    engine::{
        LayIbusEngine, PendingVisiblePostcondition, SurroundingTextSnapshot, SystemOutcomeKind,
    },
    protocol::PendingImeAutoUndo,
};
use lay::{desktop::LayoutBackend, text_edit::VisibleTailSource};

impl SurroundingTextSnapshot {
    // A verified edit can start after earlier text that Lay never owned.
    // Compare both outside ranges while keeping them outside the edit.
    pub(crate) fn pair_neighbors(&self, tail: &str) -> Option<(&str, &str)> {
        if self.has_selection() {
            return None;
        }
        let cursor = self.cursor_pos as usize;
        let pos = match self.text.char_indices().nth(cursor) {
            Some((n, _)) => n,
            None if cursor == self.text.chars().count() => self.text.len(),
            None => return None,
        };
        let (before, after) = self.text.split_at(pos);
        let prior = before.strip_suffix(tail)?;
        prior
            .chars()
            .next_back()
            .is_none_or(crate::preedit::is_observed_word_boundary)
            .then_some((prior, after))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PairReceipt {
    token: AdmissionToken,
    epoch: u64,
    focus: u64,
    lease: u64,
    phase: Phase,
    firefox_prefix: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Dispatched,
    WriterAwaitingParagraph,
    Reset,
    Cleared,
    SelectionStart,
    SelectionEnd,
    Observed(u64),
}

impl Phase {
    // GTK may publish both endpoints of the executor's selection with
    // identical cursor and anchor. These intermediate views cannot grant
    // another edit. Reject any other source, order or caret.
    fn selected_pair_echo(
        self,
        original: &str,
        replacement: &str,
        expected: Option<&SurroundingTextSnapshot>,
        actual: &SurroundingTextSnapshot,
    ) -> Option<Self> {
        let expected = expected?;
        if expected.unselected_end()
            || actual.has_selection()
            || expected
                .suffix_before_cursor(replacement.chars().count())
                .as_deref()
                != Some(replacement)
            || original.chars().count() != replacement.chars().count()
        {
            return None;
        }
        let source = crate::state::surrounding_replacement_final_snapshot(
            Some(expected),
            replacement.chars().count() as u32,
            original,
        )?;
        if source.text != actual.text {
            return None;
        }
        match self {
            Self::Reset
                if actual
                    .cursor_pos
                    .checked_add(original.chars().count() as u32)
                    == Some(source.cursor_pos) =>
            {
                Some(Self::SelectionStart)
            }
            Self::SelectionStart if actual.cursor_pos == source.cursor_pos => {
                Some(Self::SelectionEnd)
            }
            _ => None,
        }
    }
}

#[test]
fn firefox_pair_selection_echo_requires_exact_endpoints_and_both_neighbors() {
    let original = "должн ыбыть ";
    let replacement = "должны быть ";
    for (prefix, suffix) in [("", " далее"), ("тут ", " справа\nещё")] {
        let start = prefix.chars().count() as u32;
        let end = start + original.chars().count() as u32;
        let target =
            SurroundingTextSnapshot::new(format!("{prefix}{replacement}{suffix}"), end, end);
        let source =
            |pos| SurroundingTextSnapshot::new(format!("{prefix}{original}{suffix}"), pos, pos);
        let check = |phase: Phase, actual: &SurroundingTextSnapshot| {
            phase.selected_pair_echo(original, replacement, Some(&target), actual)
        };
        assert_eq!(
            check(Phase::Reset, &source(start)),
            Some(Phase::SelectionStart)
        );
        assert_eq!(
            check(Phase::SelectionStart, &source(end)),
            Some(Phase::SelectionEnd)
        );
        for (phase, pos) in [
            (Phase::Dispatched, start),
            (Phase::Reset, start + 1),
            (Phase::Reset, end),
            (Phase::SelectionStart, start),
            (Phase::SelectionEnd, start),
            (Phase::SelectionEnd, end),
        ] {
            assert_eq!(check(phase, &source(pos)), None);
        }
        for (phase, pos) in [(Phase::Reset, start), (Phase::SelectionStart, end)] {
            let mut selected = source(pos);
            selected.anchor_pos += 1;
            let mut changed = source(pos);
            changed.text.push('!');
            let mut before = source(pos);
            before.text.insert(0, 'x');
            for other in [selected, changed, before, target.clone()] {
                assert_eq!(check(phase, &other), None);
            }
        }
    }
}

impl PairReceipt {
    pub(crate) fn capture(
        engine: &LayIbusEngine,
        original: &str,
        replacement: &str,
    ) -> Option<Box<Self>> {
        Self::capture_for_client(
            engine,
            original,
            replacement,
            LayIbusEngine::kde_firefox_xrdp_projection_client,
        )
    }

    pub(crate) fn capture_for_client(
        engine: &LayIbusEngine,
        original: &str,
        replacement: &str,
        firefox_xrdp: impl FnOnce(&LayIbusEngine) -> bool,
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
            || expected.pair_neighbors(&pending.expected_suffix).is_none()
            || pending.expected_suffix != engine.committed_tail.buffer
            || !pending.expected_suffix.ends_with(replacement)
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
            firefox_prefix: expected.text != replacement && firefox_xrdp(engine),
        }))
    }

    pub(super) fn manual(receipt: &super::FieldReceipt) -> Option<Box<Self>> {
        let super::FieldSource::Surrounding(Some(origin)) = &receipt.source else {
            return None;
        };
        Some(Box::new(Self {
            token: origin.token.clone(),
            epoch: receipt.epoch,
            focus: receipt.focus,
            lease: receipt.lease,
            phase: Phase::Dispatched,
            firefox_prefix: true,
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
    pub(crate) fn stock_pair_client(&self) -> bool {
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
    // this receipt. Firefox may report the untouched prefix after deletion
    // and before CommitText. This intermediate state never authorizes undo.
    pub(crate) fn observe_pair_result(
        &self,
        pending: &mut PendingVisiblePostcondition,
        exact: bool,
    ) {
        if let Some(record) = pending
            .kde_correction_return
            .as_mut()
            .filter(|r| r.boundary_forward_action.is_some())
        {
            if !self.observe_manual_pair_result(
                record,
                pending.dispatched_epoch,
                exact,
                pending.expected_external_snapshot.as_ref(),
            ) {
                // Preserve the pending dispatch barrier in shift.rs while
                // permanently retiring its right to repeat the pair.
                record.kde_pair = None;
                record.kde_repeat = None;
            }
            return;
        }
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
        {
            return;
        }
        let Some(rest) = pending
            .expected_external_snapshot
            .as_ref()
            .and_then(|s| s.pair_neighbors(&undo.visible_tail))
        else {
            return;
        };
        proof.phase = match proof.phase {
            Phase::Reset
                if (rest == ("", "") || undo.visible_tail == undo.replacement)
                    && snapshot.pair_neighbors("") == Some(rest) =>
            {
                Phase::Cleared
            }
            Phase::Reset
                if proof.firefox_prefix
                    && undo
                        .visible_tail
                        .strip_suffix(&undo.replacement)
                        .and_then(|p| snapshot.pair_neighbors(p))
                        == Some(rest) =>
            {
                Phase::Cleared
            }
            Phase::Reset | Phase::Cleared
                if exact && pending.expected_external_snapshot.as_ref() == Some(snapshot) =>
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

    // A matched Reset is the only way to carry the already pinned manual
    // dispatch across one token revocation. A second Reset consumes it.
    pub(crate) fn record_firefox_pair_reset(&mut self, current: &AdmissionToken) {
        let Some(pending) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return;
        };
        let Some(record) = pending.kde_correction_return.as_mut() else {
            return;
        };
        if record.boundary_forward_action.is_some()
            && !record
                .kde_pair
                .as_mut()
                .is_some_and(|p| p.matched_reset(current, self.committed_tail.epoch))
        {
            record.kde_pair = None;
            record.kde_repeat = None;
        }
    }

    // Only the already pinned Firefox pair can survive a delete callback.
    // The generic 500 ms settle window must not revive a contradicted return.
    fn observe_manual_pair_result(
        &self,
        record: &mut PendingImeAutoUndo,
        epoch: u64,
        exact: bool,
        expected: Option<&SurroundingTextSnapshot>,
    ) -> bool {
        if let Some(receipt) = record.kde_repeat.as_ref() {
            if let super::FieldSource::NativePair { field, .. } = &receipt.source {
                return exact
                    && receipt.epoch == epoch
                    && receipt.revision.checked_add(1)
                        == Some(self.client_context.surrounding_observation_revision)
                    && self.committed_tail.buffer == record.visible_tail
                    && receipt.matches_native_pair(self, field);
            }
        }
        let (Some(proof), Some(receipt), Some(token), Some(snapshot)) = (
            record.kde_pair.as_mut(),
            record.kde_repeat.as_mut(),
            self.live_context_token(),
            self.client_context.surrounding_text_snapshot.as_ref(),
        ) else {
            return false;
        };
        let super::FieldSource::Surrounding(Some(origin)) = &mut receipt.source else {
            return false;
        };
        let offset = match proof.phase {
            Phase::Cleared | Phase::SelectionStart => 2,
            Phase::SelectionEnd => 3,
            _ => 1,
        };
        if !self.stock_pair_client()
            || !proof.same_field(self, &token)
            || proof.epoch != epoch
            || receipt.revision.checked_add(offset)
                != Some(self.client_context.surrounding_observation_revision)
            || origin.layout != self.layout_gesture.layout_generation
            || snapshot.has_selection()
        {
            return false;
        }
        let Some(rest) = expected.and_then(|s| s.pair_neighbors(&record.visible_tail)) else {
            return false;
        };
        if exact && expected == Some(snapshot) {
            origin.token = token;
            // A result confirmed from accessibility without the Reset
            // callback must still force the absolute selection executor.
            if proof.phase != Phase::Dispatched && origin.client != super::ReturnClient::Writer {
                origin.range_only = false;
            }
            record.kde_pair = None;
            return true;
        }
        if origin.client == super::ReturnClient::Writer {
            // The one elided echo is inert. Keep the staged dispatch bound
            // until the very next observation of the same full paragraph.
            if !matches!(proof.phase, Phase::Dispatched | Phase::Reset)
                || !origin.range_only
                || !expected.is_some_and(|full| self.writer_pair_echo_matches(snapshot, full))
            {
                return false;
            }
            proof.phase = Phase::WriterAwaitingParagraph;
            receipt.revision = self.client_context.surrounding_observation_revision;
            origin.token = token;
            return true;
        }
        if origin.range_only {
            let Some(phase) = proof.phase.selected_pair_echo(
                record.original.as_str(),
                record.replacement.as_str(),
                expected,
                snapshot,
            ) else {
                return false;
            };
            proof.phase = phase;
            return true;
        }
        // A pinned editor may publish the exact deletion before the
        // insertion without a Firefox Reset. Never accept a second gap.
        if (proof.phase == Phase::Reset
            || (proof.phase == Phase::Dispatched
                && origin.client == crate::kde::correction_return::ReturnClient::Editor))
            && record
                .visible_tail
                .strip_suffix(&record.replacement)
                .and_then(|p| snapshot.pair_neighbors(p))
                == Some(rest)
        {
            proof.phase = Phase::Cleared;
            return true;
        }
        false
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
        let reset = undo.kde_pair.as_deref().is_some_and(|p| {
            p.same_field(self, &token)
                && p.phase == Phase::Observed(self.client_context.surrounding_observation_revision)
        });
        (reset || self.bound_pair_repeat(undo))
            && self.owns_shared_context_state(&shared)
            && shared.handoff_tail_epoch == self.committed_tail.epoch
            && shared.handoff_tail_buffer == self.committed_tail.buffer
            && shared.pending_auto_undo_retry.is_none()
            && self.observed_pair_tail(undo)
            && !undo.atomic_submission_proven
            && undo.recorded_boundary_precondition.is_none()
            && undo.boundary_forward_action.is_some()
            && crate::tail_memory::pending_ime_auto_undo_invalid_reason(self, undo).is_none()
    }

    fn bound_pair_repeat(&self, record: &PendingImeAutoUndo) -> bool {
        record.boundary_forward_action.is_some()
            && record
                .kde_repeat
                .as_ref()
                .is_some_and(|receipt| receipt.document_origin_at_current_revision(self).is_some())
    }

    fn observed_pair_tail(&self, record: &PendingImeAutoUndo) -> bool {
        self.client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|s| s.pair_neighbors(&record.visible_tail).is_some())
    }

    // The ordinary inverse always uses plan_recorded_boundary_inverse.
    // Only an observed manual return may also consume the sealed forward
    // action, with the original pending Space now physically present.
    pub(crate) fn document_pair_repeat_action(
        &self,
        record: &PendingImeAutoUndo,
    ) -> Option<lay::text_edit::EditAction> {
        if !self.stock_pair_client()
            || !self.bound_pair_repeat(record)
            || !self.observed_pair_tail(record)
        {
            return None;
        }
        Self::recorded_pair_repeat_action(record)
    }
}
