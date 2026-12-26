//! Evidence of a manual restoration in a stock KDE field. The system result
//! and each edit must be observed in the client. A Reset never proves text.
use crate::engine::{
    LayIbusEngine, PendingAutocorrectionRestoration, PendingImeCompletionLearning,
};
use crate::protocol::{
    has_input_modifier, is_key_press, KEY_BACKSPACE, KEY_ENTER, KEY_KP_ENTER, KEY_SPACE,
};
use crate::tail_memory::IME_AUTO_UNDO_MAX_AGE;

const FIELD_BYTES: usize = 256;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Confirmed,
    AwaitingField,
    AfterReset,
}

#[derive(Clone, Debug)]
pub(crate) struct ObservedRestoration {
    owner: u64,
    focus: u64,
    layout: u64,
    revision: u64,
    expected: String,
    word_start: usize,
    step: Step,
    appending: bool,
}

impl ObservedRestoration {
    fn owner(engine: &LayIbusEngine) -> Option<u64> {
        let c = &engine.client_context;
        if !engine.stock_pair_client()
            || !engine.context_admission_required
            || !c.managed_input
            || c.content_purpose == crate::engine::IBUS_INPUT_PURPOSE_TERMINAL
            || !engine.content_allows_personalization()
            || !engine.composition.buffer.is_empty()
            || engine.composition.legacy_word_preedit_active
            || engine.exact_replay_quarantine_active()
            || engine.exact_replay_tail_change_quarantined
        {
            return None;
        }
        let owner = engine.context_owner.as_ref()?;
        engine
            .live_context_token()?
            .matches_owner(owner)
            .then_some(owner.generation.0)
    }

    fn exact(engine: &LayIbusEngine) -> bool {
        engine
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|field| {
                field.text == engine.committed_tail.buffer && field.unselected_end()
            })
    }

    pub(crate) fn at_observed_correction(
        engine: &LayIbusEngine,
        word_start: usize,
    ) -> Option<Box<Self>> {
        let tail = &engine.committed_tail.buffer;
        if tail.len() > FIELD_BYTES
            || !tail.ends_with(' ')
            || !Self::exact(engine)
            || (word_start > 0 && !tail[..word_start].ends_with(char::is_whitespace))
        {
            return None;
        }
        Some(Box::new(Self {
            owner: Self::owner(engine)?,
            focus: engine.client_context.focus_serial,
            layout: engine.layout_gesture.layout_generation,
            revision: engine.client_context.surrounding_observation_revision,
            expected: tail.clone(),
            word_start,
            step: Step::Confirmed,
            appending: false,
        }))
    }

    fn current(&self, engine: &LayIbusEngine, receipt: &PendingAutocorrectionRestoration) -> bool {
        receipt.owner_lease_identity == engine.client_context.runtime_owner_lease_identity
            && receipt.started_at.elapsed() <= IME_AUTO_UNDO_MAX_AGE
            && self.focus == engine.client_context.focus_serial
            && self.layout == engine.layout_gesture.layout_generation
            && self.expected == engine.committed_tail.buffer
            && Self::owner(engine) == Some(self.owner)
    }

    fn before_key(&mut self, engine: &LayIbusEngine, editing: bool, key: u32, code: u32) -> bool {
        if self.step != Step::Confirmed
            || self.revision != engine.client_context.surrounding_observation_revision
            || !Self::exact(engine)
        {
            return false;
        }
        match key {
            KEY_BACKSPACE if self.expected.len() > self.word_start => {
                self.expected.pop();
                self.appending = false;
            }
            KEY_SPACE | KEY_ENTER | KEY_KP_ENTER if editing => return true,
            _ if editing => {
                let Some(ch) = engine
                    .passthrough_visible_char(key, code)
                    .filter(|ch| ch.is_alphabetic())
                else {
                    return false;
                };
                if self.expected.len() + ch.len_utf8() > FIELD_BYTES {
                    return false;
                }
                self.expected.push(ch);
                self.appending = true;
            }
            _ => return false,
        }
        self.step = Step::AwaitingField;
        true
    }

    pub(crate) fn confirmed(
        &self,
        engine: &LayIbusEngine,
        receipt: &PendingAutocorrectionRestoration,
    ) -> bool {
        self.step == Step::Confirmed
            && self.revision == engine.client_context.surrounding_observation_revision
            && self.current(engine, receipt)
            && Self::exact(engine)
    }
}

impl LayIbusEngine {
    // All non-eligible clients keep their existing PendingImeCompletionLearning.
    fn has_observed_restoration(&self) -> bool {
        self.committed_tail
            .pending_completion_learning
            .as_ref()
            .and_then(|p| p.autocorrection.as_ref())
            .is_some_and(|p| p.observed_edit.is_some())
    }

    // Detach the receipt while comparing it with the live client. Only the
    // requested step may return it. No other completion or native intent moves.
    fn advance_observed_edit(
        &mut self,
        step: impl FnOnce(&Self, &mut ObservedRestoration, bool) -> bool,
    ) {
        if !self.has_observed_restoration() {
            return;
        }
        let Some(mut pending) = self.committed_tail.pending_completion_learning.take() else {
            return;
        };
        let Some(receipt) = pending.autocorrection.as_mut() else {
            return;
        };
        let Some(mut edit) = receipt.observed_edit.take() else {
            return;
        };
        if edit.current(self, receipt) && step(self, &mut edit, pending.editing) {
            receipt.observed_edit = Some(edit);
            self.committed_tail.pending_completion_learning = Some(pending);
        }
    }

    pub(crate) fn prepare_observed_restoration_key(
        &mut self,
        key: u32,
        code: u32,
        state: u32,
        legacy: bool,
    ) {
        if is_key_press(state) {
            self.advance_observed_edit(|e, edit, editing| {
                legacy && !has_input_modifier(state) && edit.before_key(e, editing, key, code)
            });
        }
    }

    pub(crate) fn observed_letter_awaits_client(&self) -> bool {
        self.committed_tail
            .pending_completion_learning
            .as_ref()
            .filter(|p| p.editing)
            .and_then(|p| p.autocorrection.as_ref())
            .and_then(|p| p.observed_edit.as_ref())
            .is_some_and(|e| e.step == Step::AwaitingField && e.appending)
    }

    pub(crate) fn observed_edit_before_reset(&self) -> Option<PendingImeCompletionLearning> {
        let pending = self.committed_tail.pending_completion_learning.as_ref()?;
        let edit = pending.autocorrection.as_ref()?.observed_edit.as_ref()?;
        (pending.editing
            && edit.step == Step::AwaitingField
            && edit.expected == self.committed_tail.buffer
            && edit.revision == self.client_context.surrounding_observation_revision)
            .then(|| pending.clone())
    }

    pub(crate) fn retain_observed_edit_after_reset(
        &mut self,
        mut pending: PendingImeCompletionLearning,
    ) {
        let Some(receipt) = pending.autocorrection.as_mut() else {
            return;
        };
        let Some(mut edit) = receipt.observed_edit.take() else {
            return;
        };
        if edit.step == Step::AwaitingField
            && edit.current(self, receipt)
            && self.committed_tail.pending_completion_learning.is_none()
            && edit.revision == self.client_context.surrounding_observation_revision
        {
            edit.step = Step::AfterReset;
            receipt.observed_edit = Some(edit);
            self.committed_tail.pending_completion_learning = Some(pending);
        }
    }

    pub(crate) fn observe_restoration_field(&mut self) {
        self.advance_observed_edit(|e, edit, _| {
            let revision = e.client_context.surrounding_observation_revision;
            if edit.revision.checked_add(1) != Some(revision) || !ObservedRestoration::exact(e) {
                return false;
            }
            edit.step = Step::Confirmed;
            edit.revision = revision;
            true
        });
    }
}
