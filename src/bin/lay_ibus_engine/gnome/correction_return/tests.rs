use super::*;
use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
use crate::output::{EngineOutput, TestEngineOutput};
use crate::state::CommittedTailReplaceRequest;
use crate::window_interaction::{ExecutionReceipt, IBUS_CAP_SURROUNDING_TEXT};
use lay::config::LayConfig;
use lay::text_edit::VisibleTailSnapshot;
use std::sync::{Arc, Mutex};

const TYPO: &str = "кторое ";
const CORRECTED: &str = "которое ";

fn snapshot(word: &str) -> SurroundingTextSnapshot {
    let cursor = 4 + word.chars().count() as u32;
    SurroundingTextSnapshot::new(format!("До: {word}после"), cursor, cursor)
}

fn corrected_engine(original: &str, corrected: &str) -> (LayIbusEngine, zbus::Connection) {
    let path = "/test/gnome_spelling_return";
    let (adapter, grant, peer) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_gnome_spelling_return",
        WordCompleteness::KnownStart,
        17,
    );
    let mut engine = LayIbusEngine::new_from_component(
        path.into(),
        Arc::new(Mutex::new(Default::default())),
        Some(adapter),
        "lay-ime-us",
        true,
        LayConfig {
            layout_backend: "gnome".into(),
            trigger: "double-lshift".into(),
            text_backend: "ime".into(),
            auto_switch_layout: false,
            ..Default::default()
        },
    );
    assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
    engine.set_layout_is_ru(true);
    engine.set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    engine.committed_tail.buffer = corrected.into();
    engine.observe_external_surrounding_text(Some(snapshot(corrected)));
    engine.remember_pending_ime_auto_undo(
        original.into(),
        corrected.into(),
        ObservedSystemTransition::Correction,
    );
    (engine, peer)
}

fn window() -> FocusedWindow {
    FocusedWindow {
        identity: "gnome-test-window".into(),
        pid: 321,
    }
}

fn firefox_field() -> NativeFieldIdentity {
    NativeFieldIdentity {
        desktop: window(),
        bus: ":1.43".into(),
        owner: ":1.44".into(),
        application: "/org/a11y/atspi/accessible/root".try_into().unwrap(),
        field: "/org/a11y/atspi/accessible/42".try_into().unwrap(),
    }
}

fn dispatch_spell_change(
    engine: &mut LayIbusEngine,
    before: &str,
    after: &str,
    field: Option<NativeFieldIdentity>,
) {
    let record = engine
        .take_pending_ime_auto_undo()
        .expect("recorded spelling change");
    assert_eq!(record.replacement, before);
    assert_eq!(record.original, after);
    let pin = GnomeSpelling::capture(engine, &record, window(), field.map(SpellingField::Firefox))
        .expect("live browser field");
    let before_chars = before.chars().count() as u32;
    let mut request = CommittedTailReplaceRequest::ime_auto_undo(before_chars, after.into())
        .with_expected_tail(VisibleTailSnapshot::new(
            VisibleTailSource::ImeCommittedTail,
            before,
            Some(engine.path.clone()),
            engine.committed_tail.epoch,
        ));
    if record.boundary_forward_action.is_some() {
        let action = LayIbusEngine::recorded_pair_repeat_action(&record).unwrap();
        assert_eq!((action.from_text(), action.to_text()), (before, after));
        request = request.with_winner_action(action);
    }
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(zbus::block_on(
        engine.replace_committed_tail(&mut EngineOutput::test(&mut output), request)
    )
    .unwrap());
    assert_eq!(
        output.surrounding_deletes,
        [(-(before_chars as i32), before_chars)]
    );
    assert_eq!(output.committed_texts, [after]);
    engine.stage_gnome_spelling(record, pin);

    let pending = engine
        .committed_tail
        .pending_visible_postcondition
        .as_ref()
        .unwrap();
    assert_eq!(pending.expected_external_snapshot, Some(snapshot(after)));
    assert!(pending.gnome_spelling_return.is_some());
    assert!(!engine.has_gnome_repeat());
}

fn apply_reset_successor(engine: &mut LayIbusEngine, successor: AdmissionToken) {
    // Install the adapter's current token at the matched Reset hook boundary.
    engine.context_word_scope = Some(successor.word_scope());
    engine.context_token = Some(successor.clone());
    assert_eq!(engine.live_context_token().as_ref(), Some(&successor));
    assert!(!engine.context_word_is_known());
    engine.record_gnome_spelling_reset(&successor);
    engine.reset_for_ibus_soft_reset();
}

#[test]
fn gnome_pair_turns_require_a_sealed_action_and_the_complete_surrounding_field() {
    if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap()) {
        return;
    }
    let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
    let (a, b) = ("должн ыбыть ", "должны быть ");
    for field in [None, Some(firefox_field())] {
        let (mut e, _peer) = corrected_engine(a, b);
        if let Some(first) = &field {
            let token = e.live_context_token().unwrap();
            let mut other = first.clone();
            other.field = "/org/a11y/atspi/accessible/43".try_into().unwrap();
            // Same Firefox window, same text. If focus visited B while
            // priming, a return to A must not permit even a text probe.
            assert!(e.primed_gnome_pair_field(&token, first, other).is_none());
            assert!(e
                .primed_gnome_pair_field(&token, first, first.clone())
                .is_some());
            let mut other_owner = first.clone();
            other_owner.owner = ":1.45".into();
            assert!(e
                .primed_gnome_pair_field(&token, first, other_owner)
                .is_none());
            let saved = e.context_token.take();
            assert!(e
                .primed_gnome_pair_field(&token, first, first.clone())
                .is_none());
            e.context_token = saved;
        }
        let unsealed = e.take_pending_ime_auto_undo().unwrap();
        assert!(GnomeSpelling::capture(
            &e,
            &unsealed,
            window(),
            field.clone().map(SpellingField::Firefox)
        )
        .is_none());
        e.remember_pending_ime_boundary_undo(forward.clone());
        for (before, after) in [(b, a), (a, b), (b, a)] {
            dispatch_spell_change(&mut e, before, after, field.clone());
            assert!(e
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .unwrap()
                .feedback
                .is_none());
            e.observe_external_surrounding_text(Some(snapshot(after)));
            assert_eq!(
                e.observe_visible_postcondition(),
                OutcomeProof::ExistingPostconditionConfirmed
            );
            assert!(e.has_gnome_repeat());
        }
        e.observe_external_surrounding_text(Some(snapshot("защита ")));
        assert!(e.take_pending_ime_auto_undo().is_none());
    }
}

#[test]
fn gnome_gtk_spelling_request_still_needs_the_current_observed_document() {
    let (mut engine, _peer) = corrected_engine(TYPO, CORRECTED);
    let record = engine.take_pending_ime_auto_undo().unwrap();
    engine.set_client_capabilities(41);
    engine.client_context.focus_receipt = Some("/field\u{1f}gtk3-im:example".into());
    let token = engine.live_context_token().unwrap();
    let mut engine = engine.begin_context_bridge_output(Some(&token));
    assert!(!engine.gnome_gtk_spelling_client(&record));
    engine.client_context.gtk_word_range = Some(Box::new(firefox_field()));
    assert!(engine.gnome_gtk_spelling_client(&record));
    engine.client_context.surrounding_text_callback_observed = false;
    assert!(!engine.gnome_gtk_spelling_client(&record));
    engine.client_context.surrounding_text_callback_observed = true;
    engine.client_context.focus_receipt = Some("/field\u{1f}other".into());
    assert!(!engine.gnome_gtk_spelling_client(&record));
    engine.client_context.focus_receipt = Some("/field\u{1f}gtk3-im:example".into());
    engine.client_context.surrounding_text_snapshot = Some(snapshot(TYPO));
    assert!(!engine.gnome_gtk_spelling_client(&record));
    engine.client_context.surrounding_text_snapshot = Some(snapshot(CORRECTED));
    engine.config.layout_backend = "kde".into();
    assert!(!engine.gnome_gtk_spelling_client(&record));
    engine.complete();
}

#[test]
fn gnome_gtk_spelling_repeat_needs_a_fresh_range_in_the_same_entry() {
    let (mut e, _peer) = corrected_engine(TYPO, CORRECTED);
    dispatch_spell_change(&mut e, CORRECTED, TYPO, None);
    e.observe_external_surrounding_text(Some(snapshot(TYPO)));
    assert_eq!(
        e.observe_visible_postcondition(),
        OutcomeProof::ExistingPostconditionConfirmed
    );
    assert!(e.context_word_is_known());
    let mut record = e.take_pending_ime_auto_undo().expect("confirmed undo");
    e.set_client_capabilities(41);
    e.client_context.focus_receipt = Some("/field\u{1f}gtk3-im:example".into());
    let token = e.live_context_token().unwrap();
    let mut bridge = e.begin_context_bridge_output(Some(&token));
    assert!(bridge.current_external_snapshot_agrees_with_owned_tail());
    assert!(bridge.gtk_manual_surrounding_current());
    assert!(
        !bridge.gnome_gtk_spelling_client(&record),
        "IBus alone cannot authorize GTK replay"
    );
    let first = firefox_field();
    record.gnome_repeat.as_mut().unwrap().field = Some(SpellingField::Gtk(first.clone()));
    assert!(record
        .gnome_repeat
        .as_ref()
        .unwrap()
        .firefox_field()
        .is_none());
    bridge.client_context.gtk_word_range = Some(Box::new(first));
    assert!(bridge.gnome_gtk_spelling_client(&record));
    bridge.client_context.gtk_word_range.as_mut().unwrap().field =
        "/org/a11y/atspi/accessible/43".try_into().unwrap();
    assert!(!bridge.gnome_gtk_spelling_client(&record));
    bridge.client_context.gtk_word_range = None;
    assert!(!bridge.gnome_gtk_spelling_client(&record));
    bridge.restore_pending_ime_auto_undo(record);
    assert!(bridge.has_gnome_repeat());
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    let result = zbus::block_on(bridge.undo_recorded_ime_autocorrect(
        &mut EngineOutput::test(&mut output),
        false,
        |_, _| unreachable!(),
    ))
    .unwrap();
    assert!(result.is_none());
    assert!(output.surrounding_deletes.is_empty());
    assert!(output.committed_texts.is_empty());
    assert_eq!(bridge.committed_tail.buffer, TYPO);
    bridge.complete();
}

#[test]
fn gnome_spelling_round_trip_requires_observed_text_for_each_turn() {
    for (original, corrected, field) in [
        (TYPO, CORRECTED, None),
        ("сегондя ", "сегодня ", Some(firefox_field())),
    ] {
        let (mut engine, _peer) = corrected_engine(original, corrected);
        assert!(engine.layout_gesture.layout_is_ru);
        let layout = engine.layout_gesture.layout_generation;
        for (before, after) in [(corrected, original), (original, corrected)] {
            dispatch_spell_change(&mut engine, before, after, field.clone());
            assert!(engine.take_pending_ime_auto_undo().is_none());
            if field.is_some() {
                engine.observe_document_snapshot(Some(snapshot(after)));
            } else {
                engine.observe_external_surrounding_text(Some(snapshot(after)));
            }
            assert_eq!(
                engine.observe_visible_postcondition(),
                OutcomeProof::ExistingPostconditionConfirmed
            );
            assert!(engine.has_gnome_repeat());
            assert_eq!(engine.committed_tail.buffer, after);
            assert_eq!(engine.layout_gesture.layout_generation, layout);
        }
    }

    for (resets, unrelated) in [(1, false), (2, false), (1, true)] {
        let (mut engine, _peer) = corrected_engine(TYPO, CORRECTED);
        dispatch_spell_change(&mut engine, CORRECTED, TYPO, Some(firefox_field()));
        let original = engine.live_context_token().unwrap();
        let _other_peer = if unrelated {
            let (other, _, peer) = ContextAdmissionAdapter::test_established(
                &engine.path,
                "/org/freedesktop/IBus/InputContext_unrelated_spelling",
                WordCompleteness::UnknownStart,
                engine.committed_tail.epoch,
            );
            let successor = other.current_token().unwrap();
            assert!(!successor.shares_input_activation(&original));
            engine.context_admission = Some(other);
            apply_reset_successor(&mut engine, successor);
            Some(peer)
        } else {
            for _ in 0..resets {
                let previous = engine.live_context_token().unwrap();
                let adapter = engine.context_admission.as_ref().unwrap();
                assert!(adapter.revoke_current_owner(engine.context_owner.as_ref().unwrap()));
                let successor = adapter.current_token().unwrap();
                assert_ne!(successor, previous);
                assert!(successor.shares_input_activation(&previous));
                apply_reset_successor(&mut engine, successor);
            }
            None
        };
        assert!(!engine.gnome_spelling_inverse_is_current());
        engine.observe_external_surrounding_text(Some(snapshot(TYPO)));
        assert_eq!(
            engine.observe_visible_postcondition(),
            OutcomeProof::ExistingPostconditionConfirmed
        );
        let inverse_allowed = resets == 1 && !unrelated;
        assert_eq!(
            engine.gnome_spelling_inverse_is_current(),
            inverse_allowed,
            "resets={resets}, unrelated={unrelated}"
        );
        assert_eq!(
            engine.take_pending_ime_auto_undo().is_some(),
            inverse_allowed
        );
    }
}

#[test]
fn gnome_spelling_rejects_an_inexact_result_or_a_changed_focus() {
    for change in [
        "selected",
        "different caret",
        "different prefix",
        "different focus",
    ] {
        let (mut engine, _peer) = corrected_engine(TYPO, CORRECTED);
        dispatch_spell_change(&mut engine, CORRECTED, TYPO, None);
        let mut actual = snapshot(TYPO);
        match change {
            "selected" => actual.anchor_pos -= 1,
            "different caret" => {
                actual.cursor_pos -= 1;
                actual.anchor_pos = actual.cursor_pos;
            }
            "different prefix" => actual.text = format!("По: {TYPO}после"),
            "different focus" => engine.client_context.focus_serial += 1,
            _ => unreachable!(),
        }
        engine.observe_external_surrounding_text(Some(actual));
        engine.observe_visible_postcondition();
        assert!(engine.take_pending_ime_auto_undo().is_none(), "{change}");

        engine.observe_external_surrounding_text(Some(snapshot(TYPO)));
        engine.observe_visible_postcondition();
        assert!(!engine.has_gnome_repeat(), "exact snapshot after {change}");
    }

    let typo = "сегондя ";
    let corrected = "сегодня ";
    let (mut engine, _peer) = corrected_engine(typo, corrected);
    dispatch_spell_change(&mut engine, corrected, typo, Some(firefox_field()));
    assert!(!engine.finish_gnome_observation(Err("native_selection_present")));
    engine.observe_external_surrounding_text(Some(snapshot(typo)));
    engine.observe_visible_postcondition();
    assert!(!engine.has_gnome_repeat());
    assert!(engine.take_pending_ime_auto_undo().is_none());
}

#[test]
fn gnome_spelling_does_not_consume_a_stale_receipt() {
    for change in ["observation", "layout", "backend", "admission"] {
        let (mut engine, _peer) = corrected_engine(TYPO, CORRECTED);
        dispatch_spell_change(&mut engine, CORRECTED, TYPO, None);
        engine.observe_external_surrounding_text(Some(snapshot(TYPO)));
        assert_eq!(
            engine.observe_visible_postcondition(),
            OutcomeProof::ExistingPostconditionConfirmed
        );
        assert!(engine.has_gnome_repeat());
        match change {
            "observation" => {
                engine.observe_external_surrounding_text(Some(snapshot(TYPO)));
                let mut output = TestEngineOutput {
                    legacy_transport: true,
                    ..Default::default()
                };
                let result =
                    zbus::block_on(engine.manual_toggle_active_text_target_with_disposition(
                        &mut EngineOutput::test(&mut output),
                    ))
                    .unwrap();
                assert_eq!(result, (None, ExecutionReceipt::Rejected));
                assert!(output.effects.is_empty(), "{:?}", output.effects);
                assert_eq!(engine.committed_tail.buffer, TYPO);
                continue;
            }
            "layout" => engine.set_layout_is_ru(false),
            "backend" => engine.config.layout_backend = "kde".into(),
            "admission" => engine.context_token = None,
            _ => unreachable!(),
        }
        assert!(engine.take_pending_ime_auto_undo().is_none(), "{change}");
    }
}
