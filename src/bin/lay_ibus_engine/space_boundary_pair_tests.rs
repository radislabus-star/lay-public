use std::sync::{Arc, Mutex};

use crate::engine::{
    LayIbusEngine, SpaceBoundaryPairProvenance, SurroundingTextSnapshot, WordInputMode,
};
use crate::output::{EngineOutput, TestEngineOutput};
use crate::protocol::KEY_SPACE;
use crate::space_autocorrect_prefetch::proof::install_full_lease;
use crate::window_interaction::{
    IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH, IBUS_CAP_PREEDIT_TEXT, IBUS_CAP_SURROUNDING_TEXT,
};
use lay::config::LayConfig;

#[path = "../../../tests/common/space_boundary_lexical.rs"]
mod lexical_fixture;

#[path = "../../../tests/common/invalid_boundary_inverse.rs"]
mod invalid_boundary_inverse;

pub(crate) fn warm_pair_lexical_fixture() {
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    lexical_fixture::warm_lexical_fixture();
}

pub(crate) fn isolated_case(name: &str) -> bool {
    if std::env::var_os("LAY_SPACE_PAIR_TEST_CHILD").is_some() {
        return true;
    }
    // Canonical admission is immutable. Other binary tests may already have
    // admitted an unavailable provider; never reset it or leak fixture state.
    let fixture = std::env::temp_dir().join(format!("lay-pair-child-{}.bin", std::process::id()));
    std::fs::write(
        &fixture,
        include_bytes!("../../../tests/fixtures/space_boundary_lexical_v2.bin"),
    )
    .expect("lexical fixture");
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("LAY_SPACE_PAIR_TEST_CHILD", "1")
        .env("LAY_L2_PACKAGE", &fixture)
        .output()
        .expect("isolated production-owner test");
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    false
}

fn engine(caps: u32, committed: &str) -> LayIbusEngine {
    let cursor = committed.chars().count() as u32;
    engine_with_snapshot(
        caps,
        committed,
        SurroundingTextSnapshot::new(committed.to_string(), cursor, cursor),
    )
}

fn engine_with_snapshot(
    caps: u32,
    committed: &str,
    snapshot: SurroundingTextSnapshot,
) -> LayIbusEngine {
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    lexical_fixture::warm_lexical_fixture();
    let mut engine = LayIbusEngine::new(
        "/space-boundary-pair/proof".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            auto_replace: true,
            typing_assist: true,
            nanda_autocorrect: true,
            correction_safety: "normal".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    engine.set_client_capabilities(caps | (1 << 3));
    for ch in committed.chars() {
        engine.push_tail_char(ch);
    }
    // push_tail_char retires the mode at a separator; this fixture represents
    // a fully committed right word, while owned_pair exercises real key input.
    engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
    engine.observe_external_surrounding_text(Some(snapshot));
    engine
}

fn press(
    engine: &mut LayIbusEngine,
    output: &mut TestEngineOutput,
    key: u32,
) -> zbus::fdo::Result<bool> {
    zbus::block_on(engine.process_pressed_key(&mut EngineOutput::test(output), key, 0, 0))
}

fn owned_pair(exact_refresh: bool) -> (LayIbusEngine, TestEngineOutput) {
    owned_pair_in_field(exact_refresh, "должн ", "")
}

fn owned_pair_in_field(
    exact_refresh: bool,
    committed_prefix: &str,
    suffix: &str,
) -> (LayIbusEngine, TestEngineOutput) {
    let caps = IBUS_CAP_PREEDIT_TEXT
        | IBUS_CAP_SURROUNDING_TEXT
        | if exact_refresh {
            IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH
        } else {
            0
        };
    let cursor = committed_prefix.chars().count() as u32;
    let mut engine = engine_with_snapshot(
        caps,
        committed_prefix,
        SurroundingTextSnapshot::new(format!("{committed_prefix}{suffix}"), cursor, cursor),
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ыбыть".chars() {
        assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
    }
    assert_eq!(engine.composition.buffer, "ыбыть");
    assert!(engine.composition.legacy_word_preedit_active);
    (engine, output)
}

fn observe_space_commit(
    engine: &mut LayIbusEngine,
    output: &mut TestEngineOutput,
) -> zbus::fdo::Result<()> {
    observe_client(
        engine,
        output,
        SurroundingTextSnapshot::new("должн ыбыть ".into(), 12, 12),
    )
}

fn observe_client(
    engine: &mut LayIbusEngine,
    output: &mut TestEngineOutput,
    snapshot: SurroundingTextSnapshot,
) -> zbus::fdo::Result<()> {
    zbus::block_on(crate::window_interaction::WindowInteraction::observe_facts(
        engine,
        crate::window_interaction::WindowFactEvent::SurroundingText(Some(snapshot)),
        Some(&mut EngineOutput::test(output)),
    ))
    .map(|_| ())
}

fn install(engine: &LayIbusEngine) {
    let frame = engine
        .capture_space_autocorrect_frame_identity()
        .expect("Space frame");
    assert_eq!(
        frame
            .space_boundary_pair
            .as_ref()
            .expect("exact pair scope")
            .text,
        "должн ыбыть"
    );
    install_full_lease(&frame, &engine.config);
}

fn assert_td159_space_pair_actual_unchanged_prefix(exact_refresh: bool) {
    let (mut engine, mut output) = owned_pair(exact_refresh);
    let before = engine
        .capture_space_boundary_pair_scope()
        .expect("the locally owned pair starts with current edit authority");
    eprintln!(
        "pair prefix before callback: exact_refresh={exact_refresh} revision={} witness_identity={:?} client_snapshot_present={}",
        engine.client_context.surrounding_observation_revision,
        engine.composition.legacy_preedit_start_boundary.as_ref().map(|w| w.identity),
        engine.client_context.surrounding_text_snapshot.is_some(),
    );
    observe_client(
        &mut engine,
        &mut output,
        SurroundingTextSnapshot::new("должн ".into(), 6, 6),
    )
    .unwrap();
    assert_eq!(
        engine
            .capture_space_boundary_pair_scope()
            .as_ref()
            .map(|scope| &scope.text),
        Some(&before.text),
        "an actual unchanged prefix callback must retain the current owned pair scope"
    );
    for visible in ["должн ыбыть", "должн ", "должн ыбыть"] {
        let cursor = visible.chars().count() as u32;
        observe_client(
            &mut engine,
            &mut output,
            SurroundingTextSnapshot::new(visible.into(), cursor, cursor),
        )
        .unwrap();
        assert_eq!(
            engine.capture_space_boundary_pair_scope().as_ref(),
            Some(&before),
            "actual prefix/preedit projections must retain the same bounded pair owner"
        );
    }
    assert!(output.surrounding_deletes.is_empty());
    assert!(output.committed_texts.is_empty());
    install(&engine);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(output.committed_texts, ["ыбыть "]);
    observe_space_commit(&mut engine, &mut output).unwrap();
    assert_eq!(output.surrounding_deletes, [(-12, 12)]);
    assert_eq!(output.committed_texts, ["ыбыть ", "должны быть "]);
    assert_eq!(engine.committed_tail.buffer, "должны быть ");
}

#[test]
fn td159_space_pair_actual_unchanged_prefix_without_manual_refresh() {
    if !isolated_case("space_boundary_pair_tests::td159_space_pair_actual_unchanged_prefix_without_manual_refresh") {
        return;
    }
    assert_td159_space_pair_actual_unchanged_prefix(false);
}

#[test]
fn td159_space_pair_actual_unchanged_prefix_with_manual_refresh() {
    if !isolated_case(
        "space_boundary_pair_tests::td159_space_pair_actual_unchanged_prefix_with_manual_refresh",
    ) {
        return;
    }
    assert_td159_space_pair_actual_unchanged_prefix(true);
}

#[test]
fn td159_space_pair_actual_unchanged_prefix_matches_per_key_client_order() {
    if !isolated_case("space_boundary_pair_tests::td159_space_pair_actual_unchanged_prefix_matches_per_key_client_order") {
        return;
    }
    for exact in [false, true] {
        let caps = IBUS_CAP_PREEDIT_TEXT
            | IBUS_CAP_SURROUNDING_TEXT
            | if exact {
                IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH
            } else {
                0
            };
        let mut engine = engine(caps, "должн ");
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        let mut word = String::new();
        for ch in "ыбыть".chars() {
            assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
            word.push(ch);
            let before = engine
                .capture_space_boundary_pair_scope()
                .expect("owned key retains pair start");
            for visible in ["должн ".to_string(), format!("должн {word}")] {
                let cursor = visible.chars().count() as u32;
                observe_client(
                    &mut engine,
                    &mut output,
                    SurroundingTextSnapshot::new(visible, cursor, cursor),
                )
                .unwrap();
                assert_eq!(
                    engine.capture_space_boundary_pair_scope().as_ref(),
                    Some(&before),
                    "actual per-key prefix/preedit observations must retain the owned pair"
                );
            }
        }
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        assert!(output.surrounding_deletes.is_empty());
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert_eq!(output.surrounding_deletes, [(-12, 12)]);
        assert_eq!(output.committed_texts, ["ыбыть ", "должны быть "]);
    }
}

#[test]
fn td159_space_pair_actual_unchanged_prefix_rejects_interrupted_proof() {
    if !isolated_case("space_boundary_pair_tests::td159_space_pair_actual_unchanged_prefix_rejects_interrupted_proof") {
        return;
    }
    for exact in [false, true] {
        for violation in [
            "text",
            "selection",
            "caret",
            "unknown",
            "revision",
            "owner",
            "layout",
            "focus",
            "epoch",
            "sealed",
            "atomic",
            "suffix",
        ] {
            let (mut engine, mut output) = owned_pair(exact);
            assert!(engine.capture_space_boundary_pair_scope().is_some());
            let snapshot = match violation {
                "text" => Some(SurroundingTextSnapshot::new("должен ".into(), 7, 7)),
                "selection" => Some(SurroundingTextSnapshot::new("должн ".into(), 6, 5)),
                "caret" => Some(SurroundingTextSnapshot::new("должн ".into(), 5, 5)),
                "unknown" => None,
                "revision" => {
                    engine.advance_surrounding_observation_revision();
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "owner" => {
                    engine.client_context.runtime_owner_lease_identity += 1;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "layout" => {
                    engine.layout_gesture.layout_generation += 1;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "focus" => {
                    engine.client_context.focus_serial += 1;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "epoch" => {
                    engine.committed_tail.epoch += 1;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "sealed" => {
                    engine.context_handoff_sealed = true;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "atomic" => {
                    engine.atomic.active = true;
                    Some(SurroundingTextSnapshot::new("должн ".into(), 6, 6))
                }
                "suffix" => Some(SurroundingTextSnapshot::new("должн  чужой".into(), 6, 6)),
                _ => unreachable!(),
            };
            zbus::block_on(crate::window_interaction::WindowInteraction::observe_facts(
                &mut engine,
                crate::window_interaction::WindowFactEvent::SurroundingText(snapshot),
                Some(&mut EngineOutput::test(&mut output)),
            ))
            .unwrap();
            assert!(
                engine.capture_space_boundary_pair_scope().is_none(),
                "refuse {violation}"
            );
            observe_client(
                &mut engine,
                &mut output,
                SurroundingTextSnapshot::new("должн ".into(), 6, 6),
            )
            .unwrap();
            assert!(
                engine.capture_space_boundary_pair_scope().is_none(),
                "matching text cannot revive a revoked pair: {violation}"
            );
            assert!(output.surrounding_deletes.is_empty());
            assert!(output.committed_texts.is_empty());
        }
    }
}

#[test]
fn space_pair_pending_calculation_and_actual_commit_join_once_in_either_order() {
    if !isolated_case("space_boundary_pair_tests::space_pair_pending_calculation_and_actual_commit_join_once_in_either_order") { return; }
    use crate::engine::PendingSpaceBoundarySelection;
    use crate::space_autocorrect_prefetch::proof::{hold_full_lease, publish_held_full_lease};

    for snapshot_first in [false, true] {
        let (mut engine, mut output) = owned_pair(false);
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        let lease = hold_full_lease(&frame, &engine.config);
        let lookup = engine.take_space_autocorrect_lease(&frame);
        assert!(matches!(
            lookup.lookup,
            crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::NotReady
        ));
        assert!(crate::space_autocorrect_prefetch::proof::has_current_slot(
            &frame
        ));
        let pending = engine
            .prepare_space_boundary_continuation(
                &frame,
                PendingSpaceBoundarySelection::Computing {
                    identity: Box::new(frame.clone()),
                    worker_generation: lease.worker_generation,
                },
            )
            .unwrap();
        zbus::block_on(
            engine
                .commit_space_boundary_continuation(&mut EngineOutput::test(&mut output), pending),
        )
        .unwrap();
        assert_eq!(output.committed_texts.last().unwrap(), "ыбыть ");
        assert!(output.surrounding_deletes.is_empty());
        if snapshot_first {
            observe_space_commit(&mut engine, &mut output).unwrap();
        }
        assert!(output.surrounding_deletes.is_empty());
        assert!(publish_held_full_lease(lease));
        let handled = zbus::block_on(
            engine.apply_space_boundary_after_client_commit(&mut EngineOutput::test(&mut output)),
        )
        .unwrap();
        assert_eq!(handled, snapshot_first);
        if !snapshot_first {
            observe_space_commit(&mut engine, &mut output).unwrap();
        }
        assert_eq!(output.surrounding_deletes, [(-12, 12)]);
        assert_eq!(engine.committed_tail.buffer, "должны быть ");
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert!(!zbus::block_on(
            engine.apply_space_boundary_after_client_commit(&mut EngineOutput::test(&mut output))
        )
        .unwrap());
        assert_eq!(output.surrounding_deletes.len(), 1);
    }

    for result in ["no_apply", "unsealed", "exact_lane"] {
        let (mut engine, mut output) = owned_pair(false);
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        let mut lease = hold_full_lease(&frame, &engine.config);
        let pending = engine
            .prepare_space_boundary_continuation(
                &frame,
                PendingSpaceBoundarySelection::Computing {
                    identity: Box::new(frame.clone()),
                    worker_generation: lease.worker_generation,
                },
            )
            .unwrap();
        zbus::block_on(
            engine
                .commit_space_boundary_continuation(&mut EngineOutput::test(&mut output), pending),
        )
        .unwrap();
        observe_space_commit(&mut engine, &mut output).unwrap();
        match result {
            "no_apply" => {
                assert!(crate::space_autocorrect_prefetch::proof::publish_held_no_apply(lease))
            }
            "unsealed" => {
                lease.decision.action = lay::text_edit::EditAction::keep("proof_refusal", "ыбыть");
                assert!(publish_held_full_lease(lease));
            }
            "exact_lane" => {
                lease.kind = crate::space_autocorrect_prefetch::PreparedLeaseKind::ExactLayout;
                assert!(publish_held_full_lease(lease));
            }
            _ => unreachable!(),
        }
        assert!(!zbus::block_on(
            engine.apply_space_boundary_after_client_commit(&mut EngineOutput::test(&mut output))
        )
        .unwrap());
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert!(output.surrounding_deletes.is_empty(), "refuse {result}");
        assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
    }

    for violation in ["next_key", "focus", "material", "expired", "text"] {
        let (mut engine, mut output) = owned_pair(false);
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        let lease = hold_full_lease(&frame, &engine.config);
        let pending = engine
            .prepare_space_boundary_continuation(
                &frame,
                PendingSpaceBoundarySelection::Computing {
                    identity: Box::new(frame.clone()),
                    worker_generation: lease.worker_generation,
                },
            )
            .unwrap();
        zbus::block_on(
            engine
                .commit_space_boundary_continuation(&mut EngineOutput::test(&mut output), pending),
        )
        .unwrap();
        match violation {
            "next_key" => {
                press(&mut engine, &mut output, crate::protocol::KEY_LEFT).unwrap();
            }
            "focus" => engine.client_context.focus_serial += 1,
            "material" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .space_boundary_commit
                    .as_mut()
                    .unwrap()
                    .material_generation += 1
            }
            "expired" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .dispatched_at -= std::time::Duration::from_secs(2)
            }
            "text" => engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                "чужое слово ".into(),
                12,
                12,
            ))),
            _ => unreachable!(),
        }
        zbus::block_on(
            engine.apply_space_boundary_after_client_commit(&mut EngineOutput::test(&mut output)),
        )
        .unwrap();
        assert!(
            !publish_held_full_lease(lease),
            "revoked producer: {violation}"
        );
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert!(output.surrounding_deletes.is_empty(), "refuse {violation}");
    }
}

#[test]
fn space_pair_owned_preedit_deletes_only_client_prefix_and_commits_once() {
    if !isolated_case("space_boundary_pair_tests::space_pair_owned_preedit_deletes_only_client_prefix_and_commits_once") { return; }
    for exact in [false, true] {
        let (mut engine, mut output) = owned_pair(exact);
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        assert!(
            output.surrounding_deletes.is_empty(),
            "composition must finish before deleting any client text"
        );
        assert_eq!(output.committed_texts, ["ыбыть "]);
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert_eq!(output.surrounding_deletes, [(-12, 12)]);
        assert_eq!(output.committed_texts, ["ыбыть ", "должны быть "]);
        assert_eq!(engine.committed_tail.buffer, "должны быть ");
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
        let pending = engine.shared.lock().unwrap();
        let undo = pending
            .pending_auto_undo
            .as_ref()
            .expect("paired undo record");
        assert_eq!(undo.original, "должн ыбыть ");
        assert!(undo.boundary_forward_action.is_some());
    }
}

#[test]
fn space_pair_committed_client_deletes_exact_full_pair() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_committed_client_deletes_exact_full_pair",
    ) {
        return;
    }
    let mut engine = engine(
        IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        "должн ыбыть",
    );
    install(&engine);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert_eq!(output.surrounding_deletes, [(-11, 11)]);
    assert_eq!(output.committed_texts, ["должны быть "]);
    assert_eq!(engine.committed_tail.buffer, "должны быть ");
}

#[test]
fn space_pair_committed_client_captures_adjacent_words_at_the_caret() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_committed_client_captures_adjacent_words_at_the_caret",
    ) {
        return;
    }
    let caps = IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;
    for (earlier_lines, line_prefix, expected_pair, suffix) in [
        ("", "", "должн ыбыть", ""),
        ("", "к вечеру ", "готов обед", ""),
        ("текст выше\n", "сейчас (", "должн ыбыть", ") далее"),
        (
            "строка выше\n",
            "здесь уже ",
            "должн ыбыть",
            " какой-то ответ",
        ),
    ] {
        let committed = format!("{line_prefix}{expected_pair}");
        let before_caret = format!("{earlier_lines}{committed}");
        let cursor = before_caret.chars().count() as u32;
        let snapshot =
            SurroundingTextSnapshot::new(format!("{before_caret}{suffix}"), cursor, cursor);
        let engine = engine_with_snapshot(caps, &committed, snapshot.clone());
        let scope = engine
            .capture_space_boundary_pair_scope()
            .unwrap_or_else(|| panic!("expected a pair at {before_caret:?}|{suffix:?}"));
        assert_eq!(scope.text, expected_pair);
        assert_eq!(
            scope.provenance,
            SpaceBoundaryPairProvenance::Client {
                revision: engine.client_context.surrounding_observation_revision,
                cursor,
            }
        );
        assert_eq!(engine.space_pair_client_snapshot(&scope), Some(snapshot));
    }
}

#[test]
fn space_pair_committed_client_refuses_incomplete_or_interrupted_context() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_committed_client_refuses_incomplete_or_interrupted_context",
    ) {
        return;
    }
    let caps = IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;
    for (reason, committed, before_caret, selection_chars) in [
        ("partial left word", "должн ыбыть", "ещё недолжн ыбыть", 0),
        ("selection", "здесь должн ыбыть", "здесь должн ыбыть", 1),
        (
            "stale left word",
            "здесь должн ыбыть",
            "здесь хотел ыбыть",
            0,
        ),
        (
            "double space",
            "здесь должн  ыбыть",
            "здесь должн  ыбыть",
            0,
        ),
        ("newline", "здесь должн\nыбыть", "здесь должн\nыбыть", 0),
        ("hyphen", "уже-должн ыбыть", "уже-должн ыбыть", 0),
    ] {
        let cursor = before_caret.chars().count() as u32;
        let snapshot = SurroundingTextSnapshot::new(
            format!("{before_caret} какой-то ответ"),
            cursor,
            cursor - selection_chars,
        );
        let engine = engine_with_snapshot(caps, committed, snapshot);
        assert_eq!(
            engine.exact_managed_surrounding_word_is_current(),
            selection_chars == 0,
            "single-word proof for {reason}"
        );
        assert_eq!(engine.capture_space_boundary_pair_scope(), None, "{reason}");
    }
}

#[test]
fn space_pair_navigation_never_keeps_the_old_line_as_its_left_context() {
    if !isolated_case(std::thread::current().name().unwrap()) {
        return;
    }
    for key in [crate::protocol::KEY_HOME, crate::protocol::KEY_END] {
        let (mut engine, mut output) = owned_pair_in_field(false, "в начале должн ", " далее");
        assert!(!press(&mut engine, &mut output, key).unwrap());
        assert_eq!(output.committed_texts, ["ыбыть"]);
        assert!(output.surrounding_deletes.is_empty());
        assert!(engine.composition.buffer.is_empty());
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(engine.capture_space_boundary_pair_scope().is_none());
    }
}

#[test]
fn space_pair_owned_preedit_captures_adjacent_words_before_the_suffix() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_owned_preedit_captures_adjacent_words_before_the_suffix",
    ) {
        return;
    }
    let before_caret = "в начале строки должн ";
    let suffix = " какой-то ответ";
    let cursor = before_caret.chars().count() as u32;
    for exact_refresh in [false, true] {
        let (mut engine, mut output) = owned_pair_in_field(exact_refresh, before_caret, suffix);
        let scope = engine
            .capture_space_boundary_pair_scope()
            .expect("the owned right word follows the immediate left word");
        assert_eq!(scope.text, "должн ыбыть");
        assert!(matches!(
            &scope.provenance,
            SpaceBoundaryPairProvenance::OwnedPreedit {
                cursor: start,
                preedit,
                ..
            } if *start == cursor && preedit == "ыбыть"
        ));
        assert_eq!(
            engine.space_pair_client_snapshot(&scope),
            Some(SurroundingTextSnapshot::new(
                format!("{before_caret}{suffix}"),
                cursor,
                cursor,
            ))
        );
        assert!(output.surrounding_deletes.is_empty());
        assert!(output.committed_texts.is_empty());
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(output.committed_texts, ["ыбыть "]);
        let literal = format!("{before_caret}ыбыть ");
        let cursor = literal.chars().count() as u32;
        observe_client(
            &mut engine,
            &mut output,
            SurroundingTextSnapshot::new(format!("{literal}{suffix}"), cursor, cursor),
        )
        .unwrap();
        assert_eq!(output.surrounding_deletes, [(-12, 12)]);
        assert_eq!(output.committed_texts, ["ыбыть ", "должны быть "]);
        assert_eq!(engine.committed_tail.buffer, "в начале строки должны быть ");
        let undo = engine
            .shared
            .lock()
            .unwrap()
            .pending_auto_undo
            .clone()
            .expect("only this pair can be undone");
        assert_eq!(undo.original, "должн ыбыть ");
        assert!(undo.boundary_forward_action.is_some());
        assert!(undo.recorded_boundary_precondition.is_some());
        assert!(!engine.pair_result_observed(&undo));
        let result = format!("в начале строки должны быть {suffix}");
        let exact = SurroundingTextSnapshot::new(result.clone(), cursor, cursor);
        observe_client(&mut engine, &mut output, exact).unwrap();
        assert!(engine.pair_result_observed(&undo));
        for conflict in [
            SurroundingTextSnapshot::new(result.replace("ответ", "вопрос"), cursor, cursor),
            SurroundingTextSnapshot::new(result.replace("строки", "текста"), cursor, cursor),
            SurroundingTextSnapshot::new(result.clone(), cursor - 1, cursor - 1),
            SurroundingTextSnapshot::new(result.clone(), cursor, cursor - 1),
        ] {
            engine.client_context.surrounding_text_snapshot = Some(conflict);
            assert!(!engine.pair_result_observed(&undo));
        }
        engine.client_context.surrounding_text_snapshot = None;
        assert!(!engine.pair_result_observed(&undo));
    }
}

#[test]
fn space_pair_stale_preedit_witness_refuses_the_prior_text_edit() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_stale_preedit_witness_refuses_the_prior_text_edit",
    ) {
        return;
    }
    let (mut engine, mut output) = owned_pair(false);
    install(&engine);
    engine.advance_surrounding_observation_revision();
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(output.committed_texts, ["ыбыть "]);
    assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
}

#[test]
fn space_pair_partial_commit_failure_never_falls_back_or_arms_undo() {
    if !isolated_case("space_boundary_pair_tests::space_pair_partial_commit_failure_never_falls_back_or_arms_undo") { return; }
    let (mut engine, mut output) = owned_pair(false);
    install(&engine);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    output.fail_commit = true;
    assert!(observe_space_commit(&mut engine, &mut output).is_err());
    assert_eq!(output.surrounding_deletes, [(-12, 12)]);
    assert_eq!(output.committed_texts, ["ыбыть ", "должны быть "]);
    output.fail_commit = false;
    observe_space_commit(&mut engine, &mut output).unwrap();
    assert_eq!(
        output.surrounding_deletes.len(),
        1,
        "partial output consumes the continuation"
    );
    assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
}

#[test]
fn space_pair_owned_and_committed_corrections_undo_the_exact_original_pair() {
    if !isolated_case("space_boundary_pair_tests::space_pair_owned_and_committed_corrections_undo_the_exact_original_pair") { return; }
    for owned in [false, true] {
        let (mut engine, mut output) = if owned {
            owned_pair(false)
        } else {
            (
                engine(
                    IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
                    "должн ыбыть",
                ),
                TestEngineOutput {
                    legacy_transport: true,
                    ..Default::default()
                },
            )
        };
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        if owned {
            observe_space_commit(&mut engine, &mut output).unwrap();
        }
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "должны быть ".to_string(),
            12,
            12,
        )));
        engine.observe_visible_postcondition();
        let handled =
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output)))
                .expect("existing undo owner");
        assert_eq!(handled, Some(true));
        assert_eq!(output.surrounding_deletes.last(), Some(&(-12, 12)));
        assert_eq!(
            output.committed_texts.last().map(String::as_str),
            Some("должн ыбыть ")
        );
        assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
    }
}

fn native_engine(tail: &str, prove_boundary: bool) -> (LayIbusEngine, zbus::Connection) {
    use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    lexical_fixture::warm_lexical_fixture();
    let path = "/space-boundary-pair/native";
    let (adapter, grant, peer) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_pair",
        WordCompleteness::KnownStart,
        17,
    );
    let mut engine = LayIbusEngine::new_from_component(
        path.to_string(),
        Arc::new(Mutex::new(Default::default())),
        Some(adapter.clone()),
        "lay-ime-ru",
        true,
        LayConfig {
            auto_replace: true,
            typing_assist: true,
            nanda_autocorrect: true,
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
    engine.set_content_type_state(10, 0);
    engine.client_context.cursor_cell_width = 8;
    engine.composition.word_input_mode = Some(WordInputMode::TerminalPassthrough);
    engine.committed_tail.buffer = tail.to_string();
    let mut scope = *engine.context_word_scope.as_ref().unwrap();
    if prove_boundary {
        scope.close_at_observed_boundary(17, Some(0));
    }
    assert!(adapter.test_set_word_scope(
        engine.context_owner.as_ref().unwrap(),
        engine.committed_tail.epoch,
        &scope
    ));
    engine.context_word_scope = Some(scope);
    engine.context_token = adapter.current_token();
    (engine, peer)
}

#[test]
fn space_pair_native_observed_scope_uses_one_terminal_frame_and_exact_undo() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_native_observed_scope_uses_one_terminal_frame_and_exact_undo",
    ) {
        return;
    }
    for prefix in [" ", " ещё вчера "] {
        let (mut engine, _peer) = native_engine(&format!("{prefix}должн ыбыть"), true);
        let scope = engine
            .capture_space_boundary_pair_scope()
            .expect("the current terminal token has an observed boundary before the pair");
        assert_eq!(scope.text, "должн ыбыть");
        assert!(matches!(
            scope.provenance,
            SpaceBoundaryPairProvenance::Observed {
                boundary_floor: 0,
                ..
            }
        ));
        install(&engine);
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(
            output.committed_texts,
            [format!("{}должны быть ", "\u{7f}".repeat(11))]
        );
        assert_eq!(
            engine.committed_tail.buffer,
            format!("{prefix}должны быть ")
        );
        assert_eq!(
            zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output)))
                .unwrap(),
            Some(true)
        );
        assert_eq!(
            output.committed_texts.last(),
            Some(&format!("{}должн ыбыть ", "\u{7f}".repeat(12)))
        );
        assert_eq!(
            engine.committed_tail.buffer,
            format!("{prefix}должн ыбыть ")
        );
    }
}

#[test]
fn space_pair_native_mirror_cannot_manufacture_an_earlier_word_start() {
    if !isolated_case("space_boundary_pair_tests::space_pair_native_mirror_cannot_manufacture_an_earlier_word_start") { return; }
    for (tail, observed) in [
        ("должн ыбыть", false),
        ("должн ыбыть", true),
        (" должн ыбыть", false),
        (" ещё вчера должн ыбыть", false),
    ] {
        let (engine, _peer) = native_engine(tail, observed);
        assert!(
            engine.capture_space_boundary_pair_scope().is_none(),
            "unproved prefix: {tail:?}"
        );
    }
}

#[test]
fn space_pair_native_retains_the_first_observed_word_across_its_space() {
    if !isolated_case("space_boundary_pair_tests::space_pair_native_retains_the_first_observed_word_across_its_space") { return; }
    let (mut engine, _peer) = native_engine("", false);
    let mut scope = *engine.context_word_scope.as_ref().unwrap();
    scope.revoke_for_input_gap();
    for ch in "должн".chars() {
        engine.push_tail_char(ch);
        scope.observe_tail_append(engine.committed_tail.buffer.chars().count() as u32);
    }
    engine.push_tail_char(' ');
    scope.close_at_observed_boundary(engine.committed_tail.epoch, Some(5));
    for ch in "ыбыть".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.word_input_mode = Some(WordInputMode::TerminalPassthrough);
    let adapter = engine.context_admission.as_ref().unwrap();
    assert!(adapter.test_set_word_scope(
        engine.context_owner.as_ref().unwrap(),
        engine.committed_tail.epoch,
        &scope,
    ));
    engine.context_word_scope = Some(scope);
    engine.context_token = adapter.current_token();
    assert_eq!(
        engine
            .capture_space_boundary_pair_scope()
            .map(|pair| pair.text),
        Some("должн ыбыть".into()),
        "the actual first observed LEFT must survive its closing Space",
    );
    install(&engine);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(
        output.committed_texts,
        [format!("{}должны быть ", "\u{7f}".repeat(11))]
    );
    assert_eq!(engine.committed_tail.buffer, "должны быть ");
}

#[test]
fn space_pair_native_partial_first_word_cannot_extend_its_observed_range() {
    if !isolated_case("space_boundary_pair_tests::space_pair_native_partial_first_word_cannot_extend_its_observed_range") { return; }
    let (mut engine, _peer) = native_engine("до", false);
    let mut scope = *engine.context_word_scope.as_ref().unwrap();
    scope.revoke_for_input_gap();
    for ch in "лжн".chars() {
        engine.push_tail_char(ch);
        scope.observe_tail_append(engine.committed_tail.buffer.chars().count() as u32);
    }
    engine.push_tail_char(' ');
    scope.close_at_observed_boundary(engine.committed_tail.epoch, Some(5));
    for ch in "ыбыть".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.word_input_mode = Some(WordInputMode::TerminalPassthrough);
    let adapter = engine.context_admission.as_ref().unwrap();
    assert!(adapter.test_set_word_scope(
        engine.context_owner.as_ref().unwrap(),
        engine.committed_tail.epoch,
        &scope,
    ));
    engine.context_word_scope = Some(scope);
    engine.context_token = adapter.current_token();
    assert_eq!(scope.lineage().observed_first_word, Some((2, 5)));
    assert!(engine.capture_space_boundary_pair_scope().is_none());
}

#[test]
fn space_pair_native_atomic_output_has_exactly_one_edit_frame() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_native_atomic_output_has_exactly_one_edit_frame",
    ) {
        return;
    }
    let (mut engine, _peer) = native_engine(" должн ыбыть", true);
    install(&engine);
    let mut builder = crate::output::AtomicEffectBuilder::default();
    let handled = zbus::block_on(engine.process_pressed_key(
        &mut EngineOutput::atomic(&mut builder),
        KEY_SPACE,
        0,
        0,
    ))
    .unwrap();
    let (status, effects) = builder.finish(handled);
    assert_eq!(status, crate::output::PROPOSAL_FRAME_READY);
    assert!(!effects.iter().any(|(tag, _)| *tag == 2));
    let commits = effects
        .into_iter()
        .filter(|(tag, _)| *tag == 1)
        .map(|(_, value)| String::try_from(value).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(commits, [format!("{}должны быть ", "\u{7f}".repeat(11))]);
    assert_eq!(engine.committed_tail.buffer, " должны быть ");
}

#[test]
fn space_pair_partial_inverse_consumes_the_record_without_retry() {
    if !isolated_case(
        "space_boundary_pair_tests::space_pair_partial_inverse_consumes_the_record_without_retry",
    ) {
        return;
    }
    let (mut engine, mut output) = owned_pair(false);
    install(&engine);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    observe_space_commit(&mut engine, &mut output).unwrap();
    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        "должны быть ".to_string(),
        12,
        12,
    )));
    engine.observe_visible_postcondition();
    output.fail_commit = true;
    assert!(
        zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output)))
            .is_err()
    );
    assert_eq!(output.surrounding_deletes, [(-12, 12), (-12, 12)]);
    assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    assert_eq!(
        zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output)))
            .unwrap(),
        None
    );
    assert_eq!(output.surrounding_deletes.len(), 2);
}

#[test]
fn space_pair_both_spaces_preserve_left_then_apply_the_verified_pair() {
    if !isolated_case("space_boundary_pair_tests::space_pair_both_spaces_preserve_left_then_apply_the_verified_pair") { return; }
    let mut engine = engine(IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT, "");
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "должн".chars() {
        assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
    }
    // The first boundary has no editable pair and cannot transfer a letter.
    assert!(engine.capture_space_boundary_pair_scope().is_none());
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert_eq!(engine.committed_tail.buffer, "должн ");
    assert_eq!(output.committed_texts, ["должн "]);
    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        "должн ".to_string(),
        6,
        6,
    )));
    for ch in "ыбыть".chars() {
        assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
    }
    install(&engine);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert_eq!(output.committed_texts, ["должн ", "ыбыть "]);
    assert!(output.surrounding_deletes.is_empty());
    observe_space_commit(&mut engine, &mut output).unwrap();
    assert_eq!(output.committed_texts, ["должн ", "ыбыть ", "должны быть "]);
    assert_eq!(output.surrounding_deletes, [(-12, 12)]);
    assert_eq!(engine.committed_tail.buffer, "должны быть ");
}

#[test]
fn space_pair_owned_nbsp_commit_preserves_observed_surface_and_inverse() {
    if !isolated_case("space_boundary_pair_tests::space_pair_owned_nbsp_commit_preserves_observed_surface_and_inverse") { return; }
    let mut engine = engine(
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT,
        "должн\u{a0}",
    );
    engine.config.debug_action_log = true;
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    // Begin with the exact client-observed prefix; the first physical Space
    // acknowledgement is covered by the reducer tests and native receipt.
    assert_eq!(engine.committed_tail.buffer, "должн\u{a0}");
    for ch in "ыбыть".chars() {
        assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
    }
    let frame = engine
        .capture_space_autocorrect_frame_identity()
        .expect("current frame");
    assert_eq!(
        frame
            .space_boundary_pair
            .as_ref()
            .expect("exact observed NBSP pair")
            .text,
        "должн\u{a0}ыбыть"
    );
    install_full_lease(&frame, &engine.config);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert!(
        output.surrounding_deletes.is_empty(),
        "dispatch alone cannot grant the pair edit"
    );
    assert_eq!(output.committed_texts, ["ыбыть "]);
    // Rich clients can move the physical Space presentation from the old
    // internal boundary to the newly committed final boundary.
    observe_client(
        &mut engine,
        &mut output,
        SurroundingTextSnapshot::new("должн ыбыть\u{a0}".into(), 12, 12),
    )
    .unwrap();
    assert_eq!(output.surrounding_deletes, [(-12, 12)]);
    assert_eq!(output.committed_texts.last().unwrap(), "должны быть\u{a0}");
    observe_client(
        &mut engine,
        &mut output,
        SurroundingTextSnapshot::new("должны быть\u{a0}".into(), 12, 12),
    )
    .unwrap();
    assert!(
        zbus::block_on(engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output)))
            .unwrap()
            .is_some()
    );
    assert_eq!(output.surrounding_deletes, [(-12, 12), (-12, 12)]);
    assert_eq!(output.committed_texts.last().unwrap(), "должн ыбыть\u{a0}");
}

#[test]
fn space_pair_nbsp_commit_rejects_every_other_field_or_authority_change() {
    if !isolated_case("space_boundary_pair_tests::space_pair_nbsp_commit_rejects_every_other_field_or_authority_change") { return; }
    for violation in [
        "prefix",
        "letter",
        "extra_space",
        "tab",
        "narrow_nbsp",
        "newline",
        "suffix",
        "selection",
        "caret",
        "owner",
        "focus",
        "epoch",
        "material",
        "expired",
    ] {
        let mut engine = engine(
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT,
            "тест,\u{a0}должн\u{a0}",
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for ch in "ыбыть".chars() {
            assert!(press(&mut engine, &mut output, 0x0100_0000 | ch as u32).unwrap());
        }
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("owned frame");
        assert!(
            frame.space_boundary_pair.is_some(),
            "{violation}: bounded NBSP pair"
        );
        install_full_lease(&frame, &engine.config);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        assert!(
            engine
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .is_some_and(|p| p.space_boundary_commit.is_some()),
            "{violation}: actual continuation"
        );
        let exact = "тест,\u{a0}должн ыбыть\u{a0}";
        let end = exact.chars().count() as u32;
        let mut snapshot = SurroundingTextSnapshot::new(exact.into(), end, end);
        match violation {
            "prefix" => snapshot.text = "тест, должн ыбыть\u{a0}".into(),
            "letter" => snapshot.text = "тест,\u{a0}должн ыбытх\u{a0}".into(),
            "extra_space" => snapshot.text = "тест,\u{a0}должн  ыбыть\u{a0}".into(),
            "tab" => snapshot.text = "тест,\u{a0}должн\tыбыть\u{a0}".into(),
            "narrow_nbsp" => snapshot.text = "тест,\u{a0}должн\u{202f}ыбыть\u{a0}".into(),
            "newline" => snapshot.text = "тест,\u{a0}должн\nыбыть\u{a0}".into(),
            "suffix" => snapshot.text.push('z'),
            "selection" => snapshot.anchor_pos -= 1,
            "caret" => {
                snapshot.cursor_pos -= 1;
                snapshot.anchor_pos -= 1;
            }
            "owner" => engine.client_context.runtime_owner_lease_identity += 1,
            "focus" => engine.client_context.focus_serial += 1,
            "epoch" => engine.committed_tail.epoch += 1,
            "material" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .space_boundary_commit
                    .as_mut()
                    .unwrap()
                    .material_generation += 1
            }
            "expired" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .dispatched_at -= std::time::Duration::from_secs(2)
            }
            _ => unreachable!(),
        }
        observe_client(&mut engine, &mut output, snapshot).unwrap();
        observe_client(
            &mut engine,
            &mut output,
            SurroundingTextSnapshot::new(exact.into(), end, end),
        )
        .unwrap();
        assert!(
            output.surrounding_deletes.is_empty(),
            "{violation}: no mutation or resurrection"
        );
        assert!(
            engine.shared.lock().unwrap().pending_auto_undo.is_none(),
            "{violation}: no undo authority"
        );
    }
}

#[test]
fn space_pair_client_commit_continuation_is_exact_one_shot_and_revocable() {
    if !isolated_case("space_boundary_pair_tests::space_pair_client_commit_continuation_is_exact_one_shot_and_revocable") { return; }
    let (mut engine, mut output) = owned_pair(false);
    install(&engine);
    assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
    assert!(
        output.surrounding_deletes.is_empty(),
        "controlled old synchronous dispatch would fail this assertion"
    );
    assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    observe_client(
        &mut engine,
        &mut output,
        SurroundingTextSnapshot::new("должн ".into(), 6, 6),
    )
    .unwrap();
    assert!(
        output.surrounding_deletes.is_empty(),
        "partial pre-commit receipt grants no delete"
    );
    observe_space_commit(&mut engine, &mut output).unwrap();
    observe_space_commit(&mut engine, &mut output).unwrap();
    assert_eq!(
        output.surrounding_deletes,
        [(-12, 12)],
        "duplicate callback cannot repeat correction"
    );

    // Missing Qt post-correction readout may use the actual full original
    // receipt causally in the unchanged lease, never a fabricated snapshot.
    for violation in ["none", "owner", "focus", "contradictory"] {
        let (mut engine, mut output) = owned_pair(false);
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert!(engine.client_context.surrounding_text_snapshot.is_none());
        match violation {
            "owner" => engine.client_context.runtime_owner_lease_identity += 1,
            "focus" => engine.client_context.focus_serial += 1,
            "contradictory" => engine.observe_external_surrounding_text(Some(
                SurroundingTextSnapshot::new("чужое слово ".into(), 12, 12),
            )),
            _ => {}
        }
        if violation == "none" {
            assert!(engine.pending_ime_auto_undo_uses_causal_precondition_snapshot());
            assert_eq!(
                zbus::block_on(
                    engine.undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output))
                )
                .unwrap(),
                Some(true)
            );
            assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
            assert_eq!(output.surrounding_deletes, [(-12, 12), (-12, 12)]);
        } else {
            assert!(
                !engine.pending_ime_auto_undo_uses_causal_precondition_snapshot(),
                "refuse stale causal receipt: {violation}"
            );
            assert!(engine.defer_pending_ime_auto_undo_until_visible());
            assert_eq!(output.surrounding_deletes, [(-12, 12)]);
        }
    }

    for violation in [
        "selection",
        "caret",
        "text",
        "focus",
        "owner",
        "config",
        "material",
        "expired",
        "next_key",
        "closed",
    ] {
        let (mut engine, mut output) = owned_pair(false);
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        let mut snapshot = SurroundingTextSnapshot::new("должн ыбыть ".into(), 12, 12);
        match violation {
            "selection" => snapshot.anchor_pos = 0,
            "caret" => {
                snapshot.cursor_pos = 11;
                snapshot.anchor_pos = 11;
            }
            "text" => snapshot.text = "чужое слово ".into(),
            "focus" => engine.client_context.focus_serial += 1,
            "owner" => engine.client_context.runtime_owner_lease_identity += 1,
            "config" => engine.config.auto_replace = false,
            "material" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .space_boundary_commit
                    .as_mut()
                    .unwrap()
                    .material_generation += 1
            }
            "expired" => {
                engine
                    .committed_tail
                    .pending_visible_postcondition
                    .as_mut()
                    .unwrap()
                    .dispatched_at -= std::time::Duration::from_secs(2)
            }
            "next_key" => {
                press(&mut engine, &mut output, crate::protocol::KEY_LEFT).unwrap();
            }
            "closed" => engine.close_committed_tail_field(),
            _ => unreachable!(),
        }
        observe_client(&mut engine, &mut output, snapshot).unwrap();
        // An equal later receipt cannot resurrect the revoked continuation.
        observe_space_commit(&mut engine, &mut output).unwrap();
        assert!(
            output.surrounding_deletes.is_empty(),
            "must refuse {violation}"
        );
        assert!(
            engine.shared.lock().unwrap().pending_auto_undo.is_none(),
            "no undo from refused {violation}"
        );
    }
}

fn configure_backspace_shortcut(engine: &mut LayIbusEngine, enabled: bool) {
    // Deserialization lets the genuine before-change executable exercise the
    // unknown opt-in without turning a missing field into a compile-only RED.
    engine.config = serde_json::from_value(serde_json::json!({
        "text_backend":"ime", "undo_on_backspace":enabled,
        "auto_replace":true, "typing_assist":true,
        "nanda_autocorrect":true, "correction_safety":"normal",
        "auto_switch_layout":true
    }))
    .unwrap();
}

#[test]
fn backspace_shortcut_default_off_and_modified_keys_keep_ordinary_deletion() {
    if !isolated_case("space_boundary_pair_tests::backspace_shortcut_default_off_and_modified_keys_keep_ordinary_deletion") { return; }
    for (enabled, state) in [
        (false, 0),
        (true, 1),
        (true, 4),
        (true, 8),
        (true, 32),
        (true, 64),
        (true, 128),
        (true, 1 << 26),
        (true, 1 << 27),
        (true, 1 << 28),
    ] {
        let mut engine = engine(IBUS_CAP_SURROUNDING_TEXT, "проверка ");
        configure_backspace_shortcut(&mut engine, enabled);
        engine.remember_pending_ime_auto_undo(
            "проверрка ".into(),
            "проверка ".into(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(!zbus::block_on(engine.process_key_event_with_output(
            &mut EngineOutput::test(&mut output),
            crate::protocol::KEY_BACKSPACE,
            14,
            state
        ))
        .unwrap());
        assert!(output.surrounding_deletes.is_empty());
        assert!(output.committed_texts.is_empty());
        assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    }
    assert!(!LayConfig::default().undo_on_backspace);
}

#[test]
fn backspace_shortcut_rejects_expired_selection_caret_and_invalid_inverse() {
    if !isolated_case("space_boundary_pair_tests::backspace_shortcut_rejects_expired_selection_caret_and_invalid_inverse") { return; }
    for rejected in 0..9 {
        let mut engine = engine(IBUS_CAP_SURROUNDING_TEXT, "проверка ");
        if rejected == 4 {
            assert!(engine.client_context.focus_receipt.is_some());
            assert_eq!(engine.committed_tail.buffer, "проверка ");
        }
        configure_backspace_shortcut(&mut engine, true);
        engine.remember_pending_ime_auto_undo(
            "проверрка ".into(),
            "проверка ".into(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
        );
        match rejected {
            0 => {
                engine
                    .shared
                    .lock()
                    .unwrap()
                    .pending_auto_undo
                    .as_mut()
                    .unwrap()
                    .recorded_at = std::time::Instant::now() - std::time::Duration::from_secs(31)
            }
            1 => engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                "проверка ".into(),
                9,
                0,
            ))),
            2 => engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                "проверка ".into(),
                4,
                4,
            ))),
            3 => {
                let action =
                    invalid_boundary_inverse::non_boundary_action("проверрка ", "проверка ");
                engine
                    .shared
                    .lock()
                    .unwrap()
                    .pending_auto_undo
                    .as_mut()
                    .unwrap()
                    .boundary_forward_action = Some(action);
            }
            4 => {
                assert!(
                    engine.bind_focus_receipt("/test/second-field".into(), "test-client".into())
                );
                assert!(engine.committed_tail.buffer.is_empty());
            }
            5 => engine.set_content_type_state(8, 0),
            6 => engine.set_content_type_state(9, 0),
            7 => engine.set_content_type_state(0, 1 << 11),
            _ => engine.shared.lock().unwrap().pending_auto_undo = None,
        }
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(
            !zbus::block_on(engine.process_key_event_with_output(
                &mut EngineOutput::test(&mut output),
                crate::protocol::KEY_BACKSPACE,
                14,
                0
            ))
            .unwrap(),
            "case {rejected}"
        );
        assert!(output.surrounding_deletes.is_empty(), "case {rejected}");
        assert!(output.committed_texts.is_empty(), "case {rejected}");
        assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    }
}

#[test]
fn backspace_shortcut_partial_commit_consumes_key_and_retires_authority() {
    if !isolated_case("space_boundary_pair_tests::backspace_shortcut_partial_commit_consumes_key_and_retires_authority") { return; }
    let mut engine = engine(IBUS_CAP_SURROUNDING_TEXT, "проверка ");
    configure_backspace_shortcut(&mut engine, true);
    engine.remember_pending_ime_auto_undo(
        "проверрка ".into(),
        "проверка ".into(),
        lay::typing_cpu::ObservedSystemTransition::Correction,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        fail_commit: true,
        ..Default::default()
    };
    assert!(zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        crate::protocol::KEY_BACKSPACE,
        14,
        0
    ))
    .unwrap());
    assert_eq!(output.surrounding_deletes, [(-9, 9)]);
    // The test emitter records the attempt before the ambiguous failure.
    assert_eq!(output.committed_texts, ["проверрка "]);
    assert!(engine.committed_tail.buffer.is_empty());
    assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
    assert!(engine
        .shared
        .lock()
        .unwrap()
        .pending_auto_undo_retry
        .is_none());
    assert!(!zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        crate::protocol::KEY_BACKSPACE,
        14,
        0
    ))
    .unwrap());
    assert_eq!(output.surrounding_deletes.len(), 1);
}

#[test]
fn backspace_shortcut_completes_the_existing_layout_contract_once() {
    if !isolated_case(
        "space_boundary_pair_tests::backspace_shortcut_completes_the_existing_layout_contract_once",
    ) {
        return;
    }
    let mut engine = engine(IBUS_CAP_SURROUNDING_TEXT, "привет ");
    configure_backspace_shortcut(&mut engine, true);
    engine.atomic.speculation = true;
    engine.remember_pending_ime_auto_undo(
        "ghbdtn ".into(),
        "привет ".into(),
        lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        crate::protocol::KEY_BACKSPACE,
        14,
        0
    ))
    .unwrap());
    assert_eq!(output.committed_texts, ["ghbdtn "]);
    assert!(!engine.layout_gesture.layout_is_ru);
    assert_eq!(engine.atomic.deferred_layout_actions.len(), 1);
    if let Some(pending) = engine.committed_tail.pending_visible_postcondition.as_ref() {
        assert!(pending.layout_sync_text.is_none());
    }
    assert!(crate::tail_memory::take_native_restoration_feedback().is_empty());
}

#[test]
fn opt_in_backspace_restores_exact_auto_correction_once_at_any_word_position() {
    if !isolated_case("space_boundary_pair_tests::opt_in_backspace_restores_exact_auto_correction_once_at_any_word_position") { return; }
    use crate::protocol::{KEY_BACKSPACE, RELEASE_MASK};
    for prefix in ["", "пишу "] {
        let original = "проверрка ";
        let replacement = "проверка ";
        let mut engine = engine(IBUS_CAP_SURROUNDING_TEXT, &format!("{prefix}{replacement}"));
        configure_backspace_shortcut(&mut engine, true);
        engine.remember_pending_ime_auto_undo(
            original.into(),
            replacement.into(),
            lay::typing_cpu::ObservedSystemTransition::Correction,
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(zbus::block_on(engine.process_key_event_with_output(
            &mut EngineOutput::test(&mut output),
            KEY_BACKSPACE,
            14,
            0
        ))
        .unwrap());
        assert_eq!(
            output.surrounding_deletes,
            [(
                -(replacement.chars().count() as i32),
                replacement.chars().count() as u32
            )]
        );
        assert_eq!(output.committed_texts, [original]);
        assert_eq!(engine.committed_tail.buffer, format!("{prefix}{original}"));
        assert!(engine.shared.lock().unwrap().pending_auto_undo.is_none());
        assert!(zbus::block_on(engine.process_key_event_with_output(
            &mut EngineOutput::test(&mut output),
            KEY_BACKSPACE,
            14,
            RELEASE_MASK
        ))
        .unwrap());
        assert!(!zbus::block_on(engine.process_key_event_with_output(
            &mut EngineOutput::test(&mut output),
            KEY_BACKSPACE,
            14,
            0
        ))
        .unwrap());
        assert_eq!(output.surrounding_deletes.len(), 1);
        assert_eq!(output.committed_texts.len(), 1);
        assert_eq!(
            engine.committed_tail.buffer,
            format!("{prefix}{}", original.trim_end())
        );
    }
}

#[test]
fn opt_in_backspace_uses_the_recorded_boundary_pair_inverse() {
    if !isolated_case(
        "space_boundary_pair_tests::opt_in_backspace_uses_the_recorded_boundary_pair_inverse",
    ) {
        return;
    }
    use crate::protocol::KEY_BACKSPACE;
    for owned in [false, true] {
        let (mut engine, mut output) = if owned {
            owned_pair(false)
        } else {
            (
                engine(
                    IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
                    "должн ыбыть",
                ),
                TestEngineOutput {
                    legacy_transport: true,
                    ..Default::default()
                },
            )
        };
        install(&engine);
        assert!(press(&mut engine, &mut output, KEY_SPACE).unwrap());
        if owned {
            observe_space_commit(&mut engine, &mut output).unwrap();
        }
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "должны быть ".into(),
            12,
            12,
        )));
        engine.observe_visible_postcondition();
        configure_backspace_shortcut(&mut engine, true);
        let before = output.surrounding_deletes.len();
        assert!(zbus::block_on(engine.process_key_event_with_output(
            &mut EngineOutput::test(&mut output),
            KEY_BACKSPACE,
            14,
            0
        ))
        .unwrap());
        assert_eq!(output.surrounding_deletes.len(), before + 1);
        assert_eq!(output.surrounding_deletes.last(), Some(&(-12, 12)));
        assert_eq!(
            output.committed_texts.last().map(String::as_str),
            Some("должн ыбыть ")
        );
        assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
    }
}

pub(crate) fn sealed_pair_for_reset() -> lay::text_edit::EditAction {
    let mut e = engine(
        IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        "должн ыбыть",
    );
    let mut out = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    install(&e);
    assert!(press(&mut e, &mut out, KEY_SPACE).unwrap());
    let undo = e.shared.lock().unwrap().pending_auto_undo.take().unwrap();
    undo.boundary_forward_action.unwrap()
}

// TD-559. Feed the original token to the same Space lease and commit owners
// that supplied the edit. The proof of a split must survive dispatch.
fn split_after(
    owned: bool,
    input: &str,
    pair: &str,
    left: &str,
) -> (LayIbusEngine, TestEngineOutput) {
    let caps = IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    let caps = caps | if owned { IBUS_CAP_PREEDIT_TEXT } else { 0 };
    let tail = if owned { "" } else { input };
    let before = format!("{left}{tail}");
    let at = before.chars().count() as u32;
    let mut editor = engine_with_snapshot(caps, tail, SurroundingTextSnapshot::new(before, at, at));
    if owned {
        for ch in input.chars() {
            assert!(press(&mut editor, &mut output, 0x0100_0000 | ch as u32).unwrap());
        }
        assert_eq!(editor.composition.buffer, input);
        assert!(editor.composition.legacy_word_preedit_active);
        assert!(editor.composition.legacy_preedit_start_boundary.is_some());
    }
    let frame = editor
        .capture_space_autocorrect_frame_identity()
        .expect("frame");
    install_full_lease(&frame, &editor.config);
    assert!(press(&mut editor, &mut output, KEY_SPACE).unwrap());
    assert_eq!(editor.committed_tail.buffer, pair);
    assert_eq!(output.committed_texts, [pair]);
    if owned {
        assert!(output.surrounding_deletes.is_empty());
    } else {
        let n = input.chars().count() as u32;
        assert_eq!(output.surrounding_deletes, [(-(n as i32), n)]);
    }
    let state = editor.shared.lock().unwrap();
    let pending = state
        .pending_auto_undo
        .as_ref()
        .expect("recorded correction");
    let record = pending.split_forward_action.as_ref().expect("split proof");
    let debug = format!("{record:?}");
    assert!(!debug.contains(input) && !debug.contains(pair));
    drop(state);
    output.committed_texts.clear();
    output.surrounding_deletes.clear();
    output.input_mode_updates.clear();
    (editor, output)
}

fn check_split_undo(owned: bool, input: &str, split: &str, english: &str) {
    for left in ["", split] {
        assert_split_at(owned, input, split, english, left);
    }
    for atomic in [false, true] {
        check_split_position(owned, input, split, atomic);
    }
}

fn assert_split_at(owned: bool, input: &str, split: &str, english: &str, left: &str) {
    let (mut editor, _) = split_after(owned, input, split, left);
    for (expected, ru) in [(format!("{input} "), true), (format!("{english} "), false)] {
        let before = format!("{left}{}", editor.committed_tail.buffer);
        let cursor = before.chars().count() as u32;
        editor.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            before, cursor, cursor,
        )));
        editor.observe_visible_postcondition();
        // A legacy client delegates the *next* ordinary toggle to the daemon.
        // Observe the actual edit here with the existing atomic frame owner.
        editor.atomic.speculation = true;
        let mut builder = crate::output::AtomicEffectBuilder::default();
        let (target, receipt) =
            zbus::block_on(editor.manual_toggle_active_text_target_with_disposition(
                &mut EngineOutput::atomic(&mut builder),
            ))
            .expect("manual owner");
        assert_eq!(target, Some(ru), "{receipt:?}, expected {expected}");
        assert_eq!(
            receipt,
            crate::window_interaction::ExecutionReceipt::LocalComplete
        );
        let frame = builder.finish(true);
        assert_eq!(frame.0, crate::output::PROPOSAL_FRAME_READY);
        assert_eq!(frame.1.iter().filter(|(tag, _)| *tag == 2).count(), 1);
        let commits: Vec<_> = frame
            .1
            .into_iter()
            .filter(|(tag, _)| *tag == 1)
            .map(|(_, v)| String::try_from(v).unwrap())
            .collect();
        assert_eq!(editor.committed_tail.buffer, expected);
        assert_eq!(commits, [expected]);
    }
}

fn check_split_position(owned: bool, input: &str, pair: &str, atomic: bool) {
    use crate::window_interaction::{
        ExecutionReceipt::{LocalCancelled, LocalPending, Rejected},
        WindowFactEvent, WindowInteraction as Window,
    };
    // Only the second occurrence came from Space. The first is user text.
    let field = pair.repeat(2);
    let left = pair.chars().count() as u32;
    let end = 2 * left;
    let at = |text: &str, cursor, anchor| {
        Some(SurroundingTextSnapshot::new(text.into(), cursor, anchor))
    };
    let changed = format!("я{}", field.chars().skip(1).collect::<String>());
    for (i, (confirmed, observation)) in [
        (false, at(&field, left, left)),
        (true, at(&field, left, left)),
        (true, at(&field, left, end)),
        (true, at(&changed, end, end)),
        (true, at(&format!("{field}я"), end, end)),
        (true, None),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut e, mut out) = split_after(owned, input, pair, pair);
        let publish = |e: &mut LayIbusEngine, o: &mut TestEngineOutput, snapshot| {
            let event = WindowFactEvent::SurroundingText(snapshot);
            let mut output = EngineOutput::test(o);
            zbus::block_on(Window::observe_facts(e, event, Some(&mut output))).unwrap();
        };
        if confirmed {
            publish(&mut e, &mut out, at(&field, end, end));
            assert!(e.committed_tail.pending_visible_postcondition.is_none());
        }
        publish(&mut e, &mut out, observation.clone());
        // Repeated refusal must not unlock an ordinary tail edit or handoff.
        for gesture in 1..=2 {
            e.atomic.speculation = atomic;
            let mut builder = crate::output::AtomicEffectBuilder::default();
            let mut emitter = if atomic {
                EngineOutput::atomic(&mut builder)
            } else {
                EngineOutput::test(&mut out)
            };
            let (target, receipt) =
                zbus::block_on(e.manual_toggle_active_text_target_with_disposition(&mut emitter))
                    .unwrap();
            assert!(
                matches!(receipt, LocalPending | LocalCancelled | Rejected),
                "{receipt:?} gesture={gesture} owned={owned} atomic={atomic} case={i}"
            );
            assert_ne!(target, Some(false));
            assert!(builder.finish(true).1.is_empty());
            let before_ssi = e.shared.lock().unwrap().exact_manual_toggle_handoff_epoch;
            assert!(before_ssi.is_none());
            publish(&mut e, &mut out, observation.clone());
            assert!(out.committed_texts.is_empty() && out.surrounding_deletes.is_empty());
            assert!(out.forwarded_keys.is_empty() && out.input_mode_updates.iter().all(|&ru| ru));
            let state = e.shared.lock().unwrap();
            assert!(state.exact_manual_toggle_handoff_epoch.is_none());
            assert!(e.layout_gesture.layout_is_ru);
            assert_eq!(e.committed_tail.buffer, pair);
        }
    }
}

#[test]
fn td559_split_undo_retains_single_token_in_composition() {
    if !isolated_case(
        "space_boundary_pair_tests::td559_split_undo_retains_single_token_in_composition",
    ) {
        return;
    }
    check_split_undo(true, "тыего", "ты его ", "nstuj");
}

#[test]
fn td559_split_undo_retains_single_token_already_committed() {
    if !isolated_case(
        "space_boundary_pair_tests::td559_split_undo_retains_single_token_already_committed",
    ) {
        return;
    }
    check_split_undo(false, "тожесамое", "тоже самое ", "nj;tcfvjt");
}

#[test]
fn td559_split_undo_waits_for_the_observed_pair_and_protects_left_text() {
    if !isolated_case("space_boundary_pair_tests::td559_split_undo_waits_for_the_observed_pair_and_protects_left_text") {
        return;
    }
    for visible in [
        "здесь тыего ",
        "здесь тыего",
        "здесь ты его",
        "здесь круты его ",
        "здесь кру\u{301}ты его ",
        "здесь а-ты его ",
        "здесь ты его ",
    ] {
        let caps = IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;
        let mut editor = engine_with_snapshot(
            caps | IBUS_CAP_PREEDIT_TEXT,
            "",
            SurroundingTextSnapshot::new("здесь ".into(), 6, 6),
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for ch in "тыего".chars() {
            assert!(press(&mut editor, &mut output, 0x0100_0000 | ch as u32).unwrap());
        }
        let frame = editor
            .capture_space_autocorrect_frame_identity()
            .expect("frame");
        install_full_lease(&frame, &editor.config);
        assert!(press(&mut editor, &mut output, KEY_SPACE).unwrap());
        assert_eq!(editor.committed_tail.buffer, "ты его ");
        let cursor = visible.chars().count() as u32;
        editor.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            visible.into(),
            cursor,
            cursor,
        )));
        editor.observe_visible_postcondition();
        output.committed_texts.clear();
        output.surrounding_deletes.clear();
        let result = zbus::block_on(
            editor.manual_toggle_active_text_target(&mut EngineOutput::test(&mut output)),
        );
        if visible == "здесь ты его " {
            assert_eq!(result.unwrap(), Some(true));
            assert_eq!(output.surrounding_deletes, [(-7, 7)]);
            assert_eq!(output.committed_texts, ["тыего "]);
            editor.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                "здесь тыего ".into(),
                12,
                12,
            )));
            editor.observe_visible_postcondition();
            let handoff = zbus::block_on(editor.manual_toggle_active_text_target_with_disposition(
                &mut EngineOutput::test(&mut output),
            ))
            .unwrap();
            assert_eq!(
                handoff,
                (
                    None,
                    crate::window_interaction::ExecutionReceipt::DelegatedExactImeTail
                )
            );
            assert!(editor.exact_manual_toggle_handoff_is_live());
            assert_eq!(output.surrounding_deletes, [(-7, 7)]);
            assert_eq!(output.committed_texts, ["тыего "]);
        } else {
            assert!(
                output.surrounding_deletes.is_empty(),
                "{visible:?} {:?}",
                output.surrounding_deletes
            );
            assert!(output.committed_texts.is_empty(), "{visible:?}");
            assert!(output.forwarded_keys.is_empty(), "{visible:?}");
            assert_eq!(
                editor.pending_ime_auto_undo_retry_status(),
                "waiting_exact_snapshot"
            );
            editor.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                "здесь ты его ".into(),
                13,
                13,
            )));
            assert_eq!(editor.pending_ime_auto_undo_retry_status(), "ready");
        }
    }
}

#[test]
fn td559_a_manually_typed_pair_only_flips_the_last_word() {
    if !isolated_case(
        "space_boundary_pair_tests::td559_a_manually_typed_pair_only_flips_the_last_word",
    ) {
        return;
    }
    let mut editor = engine(IBUS_CAP_SURROUNDING_TEXT, "здесь вот сап ");
    editor.atomic.speculation = true;
    let mut builder = crate::output::AtomicEffectBuilder::default();
    let (target, receipt) =
        zbus::block_on(editor.manual_toggle_active_text_target_with_disposition(
            &mut EngineOutput::atomic(&mut builder),
        ))
        .unwrap();
    assert_eq!(
        receipt,
        crate::window_interaction::ExecutionReceipt::LocalComplete
    );
    assert_eq!(target, Some(false));
    assert_eq!(editor.committed_tail.buffer, "здесь вот cfg ");
    let frame = builder.finish(true);
    assert_eq!(frame.0, crate::output::PROPOSAL_FRAME_READY);
    let commits: Vec<_> = frame
        .1
        .into_iter()
        .filter(|(tag, _)| *tag == 1)
        .map(|(_, v)| String::try_from(v).unwrap())
        .collect();
    assert_eq!(commits, ["cfg "]);
}
