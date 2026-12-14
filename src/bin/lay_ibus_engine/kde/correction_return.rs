//! Repeated Double Shift on a confirmed, single-word spelling correction.
use crate::engine::LayIbusEngine;
use crate::protocol::PendingImeAutoUndo;
use lay::desktop::LayoutBackend;
use lay::typing_cpu::ObservedSystemTransition;

#[derive(Clone, Debug)]
pub(crate) struct FieldReceipt {
    focus: u64,
    lease: u64,
    epoch: u64,
    revision: u64,
}

impl FieldReceipt {
    fn same_field(&self, engine: &LayIbusEngine) -> bool {
        engine.config.active_layout_backend() == LayoutBackend::Kde
            && self.focus == engine.client_context.focus_serial
            && self.lease == engine.client_context.runtime_owner_lease_identity
            && !engine.atomic.active
            && !engine.content_is_sensitive()
    }

    pub(crate) fn is_current(&self, engine: &LayIbusEngine) -> bool {
        self.same_field(engine)
            && self.epoch == engine.committed_tail.epoch
            && self.revision == engine.client_context.surrounding_observation_revision
            && engine.current_external_snapshot_agrees_with_owned_tail()
    }
}

impl LayIbusEngine {
    /// Keep the inverse inert until the client confirms the exact post-edit
    /// document. Preserve the first correction's expiry across every turn.
    pub(crate) fn stage_kde_correction_return(&mut self, mut record: PendingImeAutoUndo) {
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || self.atomic.active
            || self.uses_native_terminal_input()
            || record.transition != ObservedSystemTransition::Correction
            || record.boundary_forward_action.is_some()
            || record.recorded_boundary_precondition.is_some()
            || record.atomic_submission_proven
        {
            return;
        }
        let Some(dispatch) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return;
        };
        if dispatch.expected_external_snapshot.is_none() || dispatch.native_document.is_some() {
            return;
        }
        let ru = self.layout_gesture.layout_is_ru;
        if [&record.original, &record.replacement].iter().any(|text| {
            text.split_whitespace().count() != 1
                || lay::keyboard::preferred_layout_for_text(text, ru) != ru
        }) {
            return;
        }
        std::mem::swap(&mut record.original, &mut record.replacement);
        record.visible_tail.clone_from(&dispatch.expected_suffix);
        record.kde_repeat = Some(FieldReceipt {
            focus: self.client_context.focus_serial,
            lease: self.client_context.runtime_owner_lease_identity,
            epoch: dispatch.dispatched_epoch,
            revision: self.client_context.surrounding_observation_revision,
        });
        dispatch.kde_correction_return = Some(Box::new(record));
    }

    pub(crate) fn confirm_kde_correction_return(&self, mut record: PendingImeAutoUndo) {
        let Some(receipt) = record.kde_repeat.as_mut() else {
            return;
        };
        if !receipt.same_field(self)
            || receipt.revision >= self.client_context.surrounding_observation_revision
        {
            return;
        }
        // The postcondition checked the dispatch epoch. Its layout sync can
        // publish the confirmed tail once more, even in the current layout.
        receipt.epoch = self.committed_tail.epoch;
        receipt.revision = self.client_context.surrounding_observation_revision;
        self.restore_pending_ime_auto_undo(record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::SurroundingTextSnapshot;
    use crate::output::{EngineOutput, TestEngineOutput};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};

    fn observed(engine: &mut LayIbusEngine, word: &str) {
        let cursor = 4 + word.chars().count() as u32;
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            format!("MID {word}END"),
            cursor,
            cursor,
        )));
        engine.observe_visible_postcondition();
    }

    fn corrected(backend: LayoutBackend) -> LayIbusEngine {
        let mut engine = LayIbusEngine::new(
            "/test/repeat".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".into(),
                layout_backend: backend.label().into(),
                auto_replace: true,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(41);
        for ch in "которое ".chars() {
            engine.push_tail_char(ch);
        }
        observed(&mut engine, "которое ");
        engine.remember_pending_ime_auto_undo(
            "кторое ".into(),
            "которое ".into(),
            ObservedSystemTransition::Correction,
        );
        engine
    }

    fn toggle(engine: &mut LayIbusEngine, expected: &str) {
        let mut out = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert_eq!(
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut out)))
                .unwrap(),
            Some(true),
            "{expected}"
        );
        assert_eq!(out.committed_texts, [expected]);
        assert_eq!(engine.committed_tail.buffer, expected);
        assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    }

    #[test]
    fn repeat_requires_confirmed_spelling_in_the_same_field() {
        let mut engine = corrected(LayoutBackend::Kde);
        for word in ["кторое ", "которое ", "кторое ", "которое "] {
            toggle(&mut engine, word);
            let dispatch = engine
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .unwrap();
            assert!(
                dispatch.kde_correction_return.is_some(),
                "not staged {dispatch:?}"
            );
            observed(&mut engine, word);
            assert!(engine.shared.lock().unwrap().pending_auto_undo.is_some());
        }
        let mut other = corrected(LayoutBackend::Gnome);
        toggle(&mut other, "кторое ");
        observed(&mut other, "кторое ");
        assert!(other.take_pending_ime_auto_undo().is_none());
        for change in [
            "wrong_text",
            "focus",
            "caret",
            "expired",
            "epoch",
            "backspace",
        ] {
            let mut engine = corrected(LayoutBackend::Kde);
            toggle(&mut engine, "кторое ");
            if change == "focus" {
                engine.client_context.focus_serial += 1;
            }
            observed(
                &mut engine,
                if change == "wrong_text" {
                    "другое "
                } else {
                    "кторое "
                },
            );
            match change {
                "caret" => observed(&mut engine, "кторое"),
                "expired" => {
                    let mut state = engine.shared.lock().unwrap();
                    state.pending_auto_undo.as_mut().unwrap().recorded_at -=
                        std::time::Duration::from_secs(31);
                }
                "epoch" => engine.committed_tail.epoch += 1,
                "backspace" => {
                    let mut out = TestEngineOutput {
                        legacy_transport: true,
                        ..Default::default()
                    };
                    assert!(zbus::block_on(
                        engine.undo_ime_autocorrect_on_backspace(&mut EngineOutput::test(&mut out))
                    )
                    .unwrap()
                    .is_none());
                    assert!(out.committed_texts.is_empty() && out.surrounding_deletes.is_empty());
                }
                _ => {}
            }
            assert!(engine.take_pending_ime_auto_undo().is_none(), "{change}");
        }
    }
}
