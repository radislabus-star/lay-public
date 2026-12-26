//! Real callback admission, with a client snapshot after every edit. Persistent
//! learning is checked only by the private browser scenario, outside this binary.
use super::*;
use crate::engine::{PendingSystemOutcomeFeedback, SystemOutcomeKind};
use crate::protocol::KEY_BACKSPACE;
use lay::text_edit::VisibleTailSource;

async fn corrected(h: &mut Harness, input: &str, output: &str) -> LayIbusEngine {
    confirmed_after(h, input, output, false).await
}

async fn confirmed_after(
    h: &mut Harness,
    input: &str,
    output: &str,
    reset_before: bool,
) -> LayIbusEngine {
    let mut e = known_engine(h).await;
    e.config.layout_backend = "kde".into();
    e.config.auto_replace = false;
    e.config.typing_assist = false;
    e.config.nanda_precognition = false;
    e.client_context.content_purpose = 0;
    e.client_context.cursor_cell_width = 0;
    e.client_context.surrounding_text_supported = true;
    if reset_before {
        actual_reset(h, &mut e, 105_988, false).await;
        assert!(!e.context_word_is_known());
    }
    e.committed_tail.buffer = output.into();
    exact_surrounding_receipt(h, &mut e, output).await;
    e.record_observed_system_outcome(Some(&PendingSystemOutcomeFeedback {
        original: input.into(),
        replacement: output.into(),
        source: VisibleTailSource::ImeActiveComposition,
        kind: SystemOutcomeKind::Correction,
    }));
    assert!(e.committed_tail.pending_completion_learning.is_some());
    e
}

async fn erase(h: &mut Harness, e: &mut LayIbusEngine, seq: u32) {
    assert!(!legacy_key(h, e, seq, KEY_BACKSPACE, 14, 0).await);
    assert!(e
        .committed_tail
        .pending_completion_learning
        .as_ref()
        .is_some_and(|p| p.editing));
    actual_reset(h, e, seq + 1, false).await;
}

#[test]
fn td191_stock_field_reset_retains_only_the_observed_manual_edit() {
    zbus::block_on(bounded(async {
        for (input, output, after) in [
            ("Хунлу", "Хунту ", "Хунту"),
            ("дом абв", "дом абг ", "дом абг"),
        ] {
            let mut h = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
            let mut e = corrected(&mut h, input, output).await;
            erase(&mut h, &mut e, 106_000).await;
            assert_eq!(e.committed_tail.buffer, after);
            assert!(!e.context_word_is_known());
            assert!(
                e.committed_tail
                    .pending_completion_learning
                    .as_ref()
                    .is_some_and(|p| p.editing),
                "matched Reset discarded an admitted Backspace"
            );
            exact_surrounding_receipt(&mut h, &mut e, after).await;
            assert!(e
                .committed_tail
                .pending_completion_learning
                .as_ref()
                .is_some_and(|p| p.editing));
            assert!(!e.context_word_is_known());
            assert!(e.committed_tail.autocorrect_suppression.is_none());
            assert!(e.atomic.deferred_learning_actions.is_empty());
        }
    }));
}

#[test]
fn td191_reset_cannot_carry_learning_across_an_unverified_change() {
    zbus::block_on(bounded(async {
        for fault in [
            "layout",
            "lease",
            "focus",
            "private",
            "expiry",
            "change",
            "selection",
            "caret",
            "repeat",
            "gap",
            "backend",
        ] {
            let mut h = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
            let mut e = corrected(&mut h, "мир", "мор ").await;
            erase(&mut h, &mut e, 106_100).await;
            assert!(
                e.committed_tail.pending_completion_learning.is_some(),
                "{fault} precondition"
            );
            let mut observation = ("мор", 3, 3);
            match fault {
                "layout" => e.layout_gesture.layout_generation += 1,
                "lease" => e.client_context.runtime_owner_lease_identity += 1,
                "focus" => e.client_context.focus_serial += 1,
                "private" => {
                    e.client_context.content_purpose =
                        crate::window_interaction::IBUS_INPUT_PURPOSE_PASSWORD
                }
                "expiry" => {
                    e.committed_tail
                        .pending_completion_learning
                        .as_mut()
                        .unwrap()
                        .autocorrection
                        .as_mut()
                        .unwrap()
                        .started_at -= Duration::from_secs(31)
                }
                "change" => observation = ("мир", 3, 3),
                "selection" => observation = ("мор", 3, 1),
                "caret" => observation = ("мор", 1, 1),
                "repeat" => actual_reset(&mut h, &mut e, 106_102, false).await,
                "gap" => e.advance_surrounding_observation_revision(),
                "backend" => e.config.layout_backend = "gnome".into(),
                _ => unreachable!(),
            }
            surrounding_receipt(&mut h, &mut e, observation.0, observation.1, observation.2).await;
            assert!(
                e.committed_tail.pending_completion_learning.is_none(),
                "{fault}"
            );
            assert!(e.committed_tail.autocorrect_suppression.is_none());
            assert!(e.atomic.deferred_learning_actions.is_empty());
        }
    }));
}

#[test]
fn td191_exact_client_deletion_can_restore_a_word_on_each_boundary() {
    zbus::block_on(bounded(async {
        use crate::tail_memory::OBSERVED_RESTORATION_FEEDBACK as events;
        for reset in [true, false] {
            for (boundary, code) in [
                (crate::protocol::KEY_SPACE, 57),
                (crate::protocol::KEY_ENTER, 28),
                (crate::protocol::KEY_KP_ENTER, 96),
            ] {
                let mut h = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
                let mut e = confirmed_after(&mut h, "это", "этот ", true).await;
                for (step, tail) in ["этот", "это"].into_iter().enumerate() {
                    let seq = 106_120 + step as u32 * 2;
                    if reset {
                        erase(&mut h, &mut e, seq).await;
                    } else {
                        assert!(!legacy_key(&mut h, &mut e, seq, KEY_BACKSPACE, 14, 0).await);
                    }
                    exact_surrounding_receipt(&mut h, &mut e, tail).await;
                }
                let record = e
                    .committed_tail
                    .pending_completion_learning
                    .as_ref()
                    .and_then(|p| p.autocorrection.as_ref())
                    .unwrap();
                assert!(record.observed_edit.as_ref().unwrap().confirmed(&e, record));
                assert_eq!(e.committed_tail.buffer, record.restored_tail);
                assert!(!e.context_word_is_known());
                assert!(e.committed_tail.autocorrect_suppression.is_none());
                assert!(e.atomic.deferred_learning_actions.is_empty());
                assert!(events.replace(Some(Vec::new())).is_none());
                let _ = legacy_key(&mut h, &mut e, 106_124, boundary, code, 0).await;
                e.confirm_manual_autocorrection_restoration();
                let received = events.take().unwrap();
                assert_eq!(
                    received,
                    [("это".into(), "этот".into())],
                    "reset={reset}, boundary={boundary}"
                );
                assert!(e.atomic.deferred_learning_actions.is_empty());
            }
        }
    }));
}
