use super::*;
use lay::config::LayConfig;
use std::sync::{Arc, Mutex};

#[test]
fn gnome_managed_letter_withdraws_only_the_current_inline_suffix_before_commit() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::SurroundingTextSnapshot;

    let fixture = |prefix: &str, suffix: &str| {
        let mut engine = LayIbusEngine::new(
            "/test/gtk".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                layout_backend: "gnome".into(),
                text_backend: "ime".into(),
                nanda_precognition: true,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(1 | 32);
        for ch in prefix.chars() {
            engine.push_tail_char(ch);
        }
        let end = prefix.chars().count() as u32;
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(prefix.into(), end, end));
        engine.install_precognition_candidates(vec![display_candidate(suffix)]);
        engine.composition.preedit_suffix = suffix.into();
        engine.composition.preedit_visible = true;
        engine
    };

    for (prefix, suffix, literal, remembered) in [
        ("прив", "одит", 'е', None),
        ("пр", "и", 'и', Some("при")),
        ("при", "вет", 'в', Some("привет")),
    ] {
        let mut engine = fixture(prefix, suffix);
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        zbus::block_on(engine.commit_managed_passthrough_char(
            &mut EngineOutput::test(&mut output),
            literal,
            24,
        ))
        .unwrap();

        assert_eq!(output.effects, ["update-preedit", "hide-preedit", "commit"]);
        assert_eq!(
            output.preedit_updates,
            [(String::new(), 0, false, PREEDIT_MODE_CLEAR)]
        );
        assert_eq!(output.committed_texts, [literal.to_string()]);
        assert_eq!(engine.committed_tail.buffer, format!("{prefix}{literal}"));
        assert!(!engine.composition.preedit_visible);
        assert!(engine.composition.preedit_display_only_pending);
        assert_eq!(engine.selected_precognition_suffix(), None);
        assert_eq!(engine.composition.preedit_fast.target_surface(), remembered);

        if remembered == Some("привет") {
            let mut pending = engine.clone();
            let mut early_tab = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            assert!(!zbus::block_on(
                pending.accept_completion(&mut EngineOutput::test(&mut early_tab), true,)
            )
            .unwrap());
            assert!(early_tab.committed_texts.is_empty());

            assert!(engine.consume_handled_release(24));
            zbus::block_on(engine.apply_background_precognition(
                &mut EngineOutput::test(&mut output),
                vec![display_candidate("язка"), display_candidate("ет")],
            ))
            .unwrap();
            assert_eq!(engine.selected_precognition_suffix().as_deref(), Some("ет"));
            assert!(engine.composition.preedit_visible);
        }
    }

    for mode in ["foreign field", "stale snapshot", "owned preedit", "atomic"] {
        let mut engine = fixture("пр", "и");
        let mut output = TestEngineOutput {
            legacy_transport: mode != "atomic",
            ..Default::default()
        };
        match mode {
            "foreign field" => {
                engine.shared.lock().unwrap().active_path = Some("/test/other".into());
            }
            "stale snapshot" => {
                engine.client_context.surrounding_text_snapshot =
                    Some(SurroundingTextSnapshot::new("п".into(), 1, 1));
            }
            "owned preedit" => engine.composition.buffer = "пр".into(),
            "atomic" => {}
            _ => unreachable!(),
        }
        assert!(
            engine
                .capture_managed_inline_suffix_before_literal(&EngineOutput::test(&mut output))
                .is_none(),
            "{mode}"
        );
        assert!(output.effects.is_empty(), "{mode}");
        assert!(engine.composition.preedit_visible, "{mode}");
        assert_eq!(engine.composition.preedit_suffix, "и", "{mode}");
    }

    let mut departing = fixture("пр", "и");
    let shared = departing.shared.clone();
    let mut pending = TestEngineOutput {
        legacy_transport: true,
        pause_before_preedit: true,
        ..Default::default()
    };
    {
        let mut output = EngineOutput::test(&mut pending);
        let mut key =
            std::pin::pin!(departing.commit_managed_passthrough_char(&mut output, 'и', 24,));
        assert!(zbus::block_on(futures_lite::future::poll_once(key.as_mut())).is_none());
        shared.lock().unwrap().active_path = Some("/test/other".into());
        assert!(zbus::block_on(key).is_err());
    }
    assert_eq!(pending.effects, ["update-preedit"]);
    assert!(pending.committed_texts.is_empty());
    assert_eq!(departing.committed_tail.buffer, "пр");

    let mut engine = fixture("пр", "и");
    let mut output = TestEngineOutput {
        legacy_transport: true,
        fail_preedit_publication: true,
        ..Default::default()
    };
    zbus::block_on(engine.commit_managed_passthrough_char(
        &mut EngineOutput::test(&mut output),
        'и',
        24,
    ))
    .unwrap();
    assert_eq!(output.committed_texts, ["и"]);
}

#[test]
fn gnome_unknown_start_managed_letter_waits_for_receipt_and_release_after_withdrawal() {
    use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::{SurroundingTextSnapshot, WindowFactEvent, WindowInteraction};

    let path = "/engine/gtk_unknown_suffix";
    let (admission, grant, _peer) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_gtk_unknown_suffix",
        WordCompleteness::UnknownStart,
        17,
    );
    let mut engine = LayIbusEngine::new_from_component(
        path.into(),
        Arc::new(Mutex::new(Default::default())),
        Some(admission.clone()),
        "lay-ime-us",
        true,
        LayConfig {
            layout_backend: "gnome".into(),
            text_backend: "ime".into(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
    assert!(engine.context_admission_required);
    engine.set_client_capabilities(1 | 32);
    let account_for_appended_letters = |engine: &mut LayIbusEngine, tail_len, appended| {
        let scope = engine.context_word_scope.as_mut().unwrap();
        scope.observe_tail_append_span(tail_len, appended);
        assert_eq!(scope.lineage().completeness, WordCompleteness::UnknownStart);
        assert!(admission.test_set_word_scope(
            engine.context_owner.as_ref().unwrap(),
            engine.committed_tail.epoch,
            scope,
        ));
        engine.context_token = admission.current_token();
    };

    for ch in "про".chars() {
        engine.push_tail_char(ch);
    }
    account_for_appended_letters(&mut engine, 3, 3);
    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        "про".into(),
        3,
        3,
    )));
    let frame = engine.capture_observed_suffix_display_frame().unwrap();
    assert!(frame.display_suffix_token.is_some());
    assert_eq!(frame.display_suffix_token, engine.live_context_token());
    assert!(engine.precognition_identity_matches(&frame));
    assert!(engine.capture_input_frame_identity().is_none());

    // Choose a completion from the existing readout for the next exact
    // prefix. The test exercises ordering independently of its first choice.
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut next = engine.clone();
    next.push_tail_char('в');
    let after_suffix = next
        .precognition_candidates()
        .proposals
        .first()
        .unwrap()
        .suffix
        .clone();
    let before_suffix = format!("в{after_suffix}");
    let target = format!("про{before_suffix}");
    engine.install_precognition_candidates(vec![display_candidate(&before_suffix)]);
    let mut published = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    zbus::block_on(
        engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut published)),
    )
    .unwrap();
    assert!(engine.composition.preedit_visible);
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some(before_suffix.as_str())
    );

    let mut effects = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    zbus::block_on(engine.commit_managed_passthrough_char(
        &mut EngineOutput::test(&mut effects),
        'в',
        24,
    ))
    .unwrap();
    assert_eq!(
        effects.effects,
        ["update-preedit", "hide-preedit", "commit"]
    );
    assert_eq!(effects.committed_texts, ["в"]);
    assert_eq!(engine.committed_tail.buffer, "пров");
    assert!(engine.capture_input_frame_identity().is_none());
    assert!(engine.capture_observed_suffix_display_frame().is_none());
    assert!(engine.client_context.surrounding_text_snapshot.is_none());
    assert!(engine.composition.preedit_display_only_pending);
    assert!(!engine.composition.preedit_visible);
    assert!(engine.selected_precognition_suffix().is_none());
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some(target.as_str())
    );

    // Account for the normal callback tail span and let the existing window
    // observation handler receive the exact document text before release.
    account_for_appended_letters(&mut engine, 4, 1);
    let fresh = Some(SurroundingTextSnapshot::new("пров".into(), 4, 4));
    let mut output = EngineOutput::test(&mut effects);
    zbus::block_on(WindowInteraction::observe_facts(
        &mut engine,
        WindowFactEvent::SurroundingText(fresh),
        Some(&mut output),
    ))
    .unwrap();
    let fresh_frame = engine.capture_observed_suffix_display_frame().unwrap();
    assert!(engine.precognition_identity_matches(&fresh_frame));
    assert!(engine.composition.preedit_dirty);
    assert!(engine.composition.preedit_display_only_pending);
    assert!(!engine.composition.preedit_visible);
    assert!(engine.selected_precognition_suffix().is_none());
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some(target.as_str())
    );

    assert!(engine.consume_handled_release(24));
    zbus::block_on(engine.flush_dirty_preedit(&mut output)).unwrap();
    assert!(!engine.composition.preedit_dirty);
    assert!(!engine.composition.preedit_display_only_pending);
    assert!(engine.composition.preedit_visible);
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some(after_suffix.as_str())
    );
    assert_eq!(effects.committed_texts, ["в"]);
}

#[test]
fn gnome_completion_uses_previous_inline_presentation_without_accepting_text() {
    use crate::output::{EngineOutput, TestEngineOutput};

    for legacy_transport in [false, true] {
        for (typed, attributes) in [
            ("", vec![(2, 0x888888, 0, 5), (1, 1, 0, 5)]),
            ("про", vec![(1, 0, 0, 3), (2, 0x888888, 3, 8), (1, 1, 3, 8)]),
        ] {
            let mut engine = LayIbusEngine::new(
                "/test".into(),
                Arc::new(Mutex::new(Default::default())),
                true,
                true,
                LayConfig {
                    layout_backend: "gnome".into(),
                    ..LayConfig::default()
                },
            );
            engine.composition.buffer = typed.into();
            engine.composition.cursor = typed.chars().count();
            engine.committed_tail.buffer = "про".into();
            engine.composition.preedit_candidates = vec!["верка".into()];
            engine.composition.preedit_replacement_targets = vec![None];
            let mut observed = TestEngineOutput {
                legacy_transport,
                ..Default::default()
            };
            zbus::block_on(
                engine.publish_selected_precognition_candidate(&mut EngineOutput::test(
                    &mut observed,
                )),
            )
            .unwrap();

            assert_eq!(
                observed.preedit_updates.last(),
                Some(&(
                    format!("{typed}верка"),
                    typed.chars().count() as u32,
                    true,
                    PREEDIT_MODE_CLEAR,
                )),
            );
            assert!(observed.auxiliary_updates.is_empty());
            assert_eq!(observed.preedit_attribute_updates, vec![attributes]);
            assert_eq!(engine.composition.buffer, typed);
            assert_eq!(engine.committed_tail.buffer, "про");
            assert!(observed.committed_texts.is_empty());
            assert!(observed.surrounding_deletes.is_empty());
        }
    }
}

#[test]
fn kde_legacy_unaccepted_completion_is_never_document_composition() {
    use crate::output::{EngineOutput, TestEngineOutput};

    // A client may confirm its last preedit on blur even after an empty Reset
    // response. Only letters owned as typed composition may be exposed there.
    for (typed, cursor) in [("", 0), ("про", 3), ("про", 0)] {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                ..LayConfig::default()
            },
        );
        engine.composition.buffer = typed.into();
        engine.composition.cursor = cursor;
        engine.committed_tail.buffer = "про".into();
        engine.composition.preedit_candidates = vec!["верка".into()];
        engine.composition.preedit_replacement_targets = vec![None];
        let mut observed = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        zbus::block_on(
            engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut observed)),
        )
        .unwrap();

        for (text, _, visible, _) in &observed.preedit_updates {
            assert!(
                !visible || text == typed,
                "unaccepted hint became document composition: typed={typed:?}, text={text:?}"
            );
        }
        assert_eq!(engine.composition.buffer, typed);
        assert_eq!(engine.composition.cursor, cursor);
        assert_eq!(engine.committed_tail.buffer, "про");
        assert!(observed.committed_texts.is_empty());
        assert!(observed.surrounding_deletes.is_empty());
        assert_eq!(
            observed.auxiliary_updates,
            if cursor == typed.chars().count() {
                vec![("верка".to_owned(), true)]
            } else {
                Vec::new()
            }
        );
        assert_eq!(
            observed.auxiliary_attribute_updates,
            if cursor == typed.chars().count() {
                vec![vec![(2, 0x000000, 0, 5), (3, 0xffffff, 0, 5), (1, 0, 0, 5)]]
            } else {
                Vec::new()
            }
        );
        assert_eq!(engine.composition.preedit_visible, !typed.is_empty());
        zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut observed))).unwrap();
        assert!(!engine.has_live_composition_state() || !typed.is_empty());
        assert!(!engine.composition.auxiliary_visible);
        if cursor == typed.chars().count() {
            assert_eq!(
                observed.auxiliary_attribute_updates.last(),
                Some(&Vec::new())
            );
        }
        assert!(!engine.composition.preedit_visible);
        assert!(engine.selected_precognition_suffix().is_none());
        assert_eq!(engine.composition.buffer, typed);
        assert!(observed.committed_texts.is_empty());
        assert!(observed.surrounding_deletes.is_empty());
    }
}

#[test]
fn inline_terminal_geometry_refresh_never_exposes_text_or_clears_owned_composition() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::IBUS_INPUT_PURPOSE_TERMINAL;

    for (terminal, owned, visible, atomic, hint, expected_hide) in [
        (true, "", false, false, "верка", true),
        (false, "", false, false, "верка", false),
        (true, "про", false, false, "верка", false),
        (true, "", true, false, "верка", false),
        (true, "", false, true, "верка", false),
        (true, "", false, false, "", false),
    ] {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.context_admission_required = false;
        engine.client_context.content_purpose = if terminal {
            IBUS_INPUT_PURPOSE_TERMINAL
        } else {
            0
        };
        engine.atomic.active = atomic;
        engine.composition.buffer = owned.into();
        engine.composition.preedit_visible = visible;
        engine.committed_tail.buffer = "про".into();
        engine.composition.preedit_candidates = vec!["верка".into()];
        engine.composition.preedit_replacement_targets = vec![None];
        engine.remember_hint_geometry(10, 20, 9, 18);
        let mut observed = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        zbus::block_on(
            engine.prepare_inline_terminal_hint(&mut EngineOutput::test(&mut observed), hint),
        )
        .unwrap();
        assert_eq!(
            engine.client_context.hint_cursor_geometry.is_none(),
            expected_hide
        );
        assert_eq!(
            observed.effects,
            if expected_hide {
                vec!["hide-preedit"]
            } else {
                Vec::new()
            }
        );
        assert!(observed.preedit_updates.is_empty());
        assert!(observed.committed_texts.is_empty());
        assert!(observed.surrounding_deletes.is_empty());
        assert_eq!(engine.composition.buffer, owned);
        assert_eq!(engine.composition.preedit_visible, visible);
        assert_eq!(engine.committed_tail.buffer, "про");
        assert_eq!(engine.composition.preedit_candidates, ["верка"]);
    }
}

#[test]
fn withdrawn_completion_keeps_the_prefix_and_leaves_tab_to_the_client() {
    use crate::output::{EngineOutput, TestEngineOutput};

    for owned in [false, true] {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                ..LayConfig::default()
            },
        );
        if owned {
            engine.composition.buffer = "пров".into();
            engine.composition.cursor = 4;
            engine.composition.preedit_visible = true;
        } else {
            engine.committed_tail.buffer = "пров".into();
        }
        engine.composition.preedit_suffix = "ерка".into();
        engine.composition.preedit_candidates = vec!["ерка".into(), "ерь".into()];
        engine.composition.preedit_replacement_targets = vec![None, Some("проверь".into())];
        engine.composition.preedit_display_only_pending = true;
        engine.withdraw_competing_hint();
        assert!(!engine.composition.preedit_display_only_pending);
        assert!(engine.composition.preedit_suffix.is_empty());
        assert!(engine.composition.preedit_replacement_targets.is_empty());
        assert!(!engine.cycle_precognition_candidate(1));
        let mut observed = TestEngineOutput::default();
        assert!(!zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut observed), true)
        )
        .unwrap());
        assert_eq!(engine.composition.preedit_visible, owned);
        assert_eq!(engine.composition.buffer, if owned { "пров" } else { "" });
        assert_eq!(engine.composition.cursor, if owned { 4 } else { 0 });
        assert_eq!(
            engine.committed_tail.buffer,
            if owned { "" } else { "пров" }
        );
        assert!(observed.effects.is_empty());
    }
}

#[test]
fn competing_list_censors_only_unpublished_predictions() {
    use lay::typing_cpu::ImeCandidateSource;
    assert!(std::mem::size_of::<Option<ObservedPrediction>>() <= 2 * std::mem::size_of::<String>());
    for first_visible in [None, Some("проверь"), Some("проверка")] {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".into(),
                layout_backend: "kde".into(),
                nanda_precognition: true,
                ..LayConfig::default()
            },
        );
        for ch in "пров".chars() {
            engine.push_tail_char(ch);
        }
        let candidate =
            |suffix| ImeCandidateProposal::new(suffix, 1.0, ImeCandidateSource::L2Completion);
        if first_visible.is_some() {
            engine.install_precognition_candidates(vec![candidate("ерь"), candidate("ерка")]);
            if first_visible == Some("проверка") {
                // Pending navigation selects the second item before either
                // suggestion has been sent to the client.
                assert!(engine.cycle_precognition_candidate(1));
            }
            engine.mark_view_prediction_published();
        }
        engine.install_precognition_candidates(vec![candidate("од")]);
        assert_eq!(
            engine.composition.preedit_fast.target_surface(),
            Some("провод")
        );
        engine.withdraw_competing_hint();
        let fast = &mut engine.composition.preedit_fast;
        assert_eq!(fast.target_surface(), None);
        assert_eq!(fast.observed_prediction_target(), first_visible);
        fast.push('а');
        assert!(fast.declined_target_surfaces.is_empty());
    }
}

#[test]
fn inline_geometry_dispatch_failure_retires_tab_candidate_without_document_edits() {
    use crate::output::{EngineOutput, TestEngineOutput};

    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.committed_tail.buffer = "про".into();
    engine.composition.auxiliary_visible = true;
    engine.composition.preedit_candidates = vec!["верка".into()];
    engine.composition.preedit_replacement_targets = vec![None];
    assert!(engine.selected_precognition_suffix().is_some());
    assert!(engine
        .finish_inline_hint_publication(Err(zbus::fdo::Error::Failed("dispatch closed".into())))
        .is_err());
    assert!(engine.selected_precognition_suffix().is_none());
    assert!(
        engine.composition.auxiliary_visible,
        "hide must remain retryable"
    );
    let mut observed = TestEngineOutput::default();
    assert!(!zbus::block_on(
        engine.accept_completion(&mut EngineOutput::test(&mut observed), true)
    )
    .unwrap());
    assert_eq!(engine.committed_tail.buffer, "про");
    assert!(observed.committed_texts.is_empty());
    assert!(observed.surrounding_deletes.is_empty());
}

#[test]
fn prediction_publication_retires_unseen_native_choice() {
    use crate::output::{EngineOutput, TestEngineOutput};
    for layout in ["gnome", "kde"] {
        let mut engine = display_fixture(layout);
        engine.composition.buffer = "про".into();
        engine.composition.cursor = 3;
        let mut effects = TestEngineOutput {
            legacy_transport: true,
            fail_preedit_publication: true,
            ..Default::default()
        };
        assert!(zbus::block_on(
            engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut effects))
        )
        .is_err());
        assert!(
            engine.selected_visible_completion_suffix().is_empty(),
            "{layout}"
        );
        assert!(engine
            .composition
            .preedit_fast
            .observed_prediction_target()
            .is_none());
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        effects.fail_preedit_publication = false;
        assert!(!zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut effects), true)
        )
        .unwrap());
        assert_eq!(engine.composition.buffer, "про");
        assert_eq!(engine.composition.cursor, 3);
        assert!(effects.committed_texts.is_empty() && effects.surrounding_deletes.is_empty());
    }
}

fn display_fixture(layout: &str) -> LayIbusEngine {
    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            layout_backend: layout.into(),
            text_backend: "ime".into(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    for ch in "про".chars() {
        engine.push_tail_char(ch);
    }
    engine.install_precognition_candidates(vec![display_candidate("верка")]);
    engine
}

fn display_candidate(suffix: &str) -> ImeCandidateProposal {
    ImeCandidateProposal::new(
        suffix,
        1.,
        lay::typing_cpu::ImeCandidateSource::L2Completion,
    )
}

#[test]
fn prediction_publication_only_records_the_first_served_choice() {
    use crate::output::{EngineOutput, TestEngineOutput};
    for layout in ["gnome", "kde"] {
        let mut engine = display_fixture(layout);
        engine.install_precognition_candidates(vec![
            display_candidate("верка"),
            display_candidate("ект"),
        ]);
        assert!(engine.cycle_precognition_candidate(1));
        let mut effects = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        zbus::block_on(
            engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut effects)),
        )
        .unwrap();
        assert!(!effects.preedit_updates.is_empty() || !effects.auxiliary_updates.is_empty());
        assert_eq!(
            engine.composition.preedit_fast.observed_prediction_target(),
            Some("проект")
        );
        engine.install_precognition_candidates(vec![display_candidate("цент")]);
        effects.fail_preedit_publication = true;
        effects.fail_auxiliary_publication = true;
        assert!(zbus::block_on(
            engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut effects))
        )
        .is_err());
        assert_eq!(
            engine.composition.preedit_fast.observed_prediction_target(),
            Some("проект")
        );
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        assert!(engine.selected_precognition_suffix().is_none());
        assert!(effects.committed_texts.is_empty() && effects.surrounding_deletes.is_empty());
    }
}

#[test]
fn prediction_publication_pending_single_choice_is_not_a_rejection() {
    use crate::output::{EngineOutput, TestEngineOutput};
    for owned in [false, true] {
        let mut engine = display_fixture("gnome");
        if owned {
            engine.composition.buffer = "про".into();
            engine.composition.cursor = 3;
        }
        let mut effects = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(!engine.cycle_precognition_candidate(1));
        engine.composition.preedit_display_only_pending = true;
        assert!(zbus::block_on(
            engine.retire_pending_precognition(&mut EngineOutput::test(&mut effects))
        )
        .unwrap());
        assert!(engine
            .composition
            .preedit_fast
            .observed_prediction_target()
            .is_none());
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        assert!(effects.committed_texts.is_empty() && effects.surrounding_deletes.is_empty());
    }
}

#[test]
fn legacy_auxiliary_failure_retires_candidates_and_keeps_clear_retry() {
    use crate::output::{EngineOutput, TestEngineOutput};
    for prior_visible in [false, true] {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                ..LayConfig::default()
            },
        );
        engine.committed_tail.buffer = "про".into();
        engine.composition.auxiliary_visible = prior_visible;
        engine.install_precognition_candidates(vec![display_candidate("верка")]);
        let mut observed = TestEngineOutput {
            legacy_transport: true,
            fail_auxiliary_publication: true,
            ..Default::default()
        };
        assert!(zbus::block_on(
            engine.publish_selected_precognition_candidate(&mut EngineOutput::test(&mut observed),)
        )
        .is_err());
        assert_eq!(engine.composition.auxiliary_visible, prior_visible);
        assert!(engine
            .composition
            .preedit_fast
            .observed_prediction_target()
            .is_none());
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        assert!(engine.selected_precognition_suffix().is_none());
        assert!(!zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut observed), true,)
        )
        .unwrap());
        observed.fail_auxiliary_publication = false;
        zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut observed))).unwrap();
        assert!(!engine.composition.auxiliary_visible);
        assert_eq!(engine.committed_tail.buffer, "про");
        assert!(observed.preedit_updates.is_empty());
        assert!(observed.committed_texts.is_empty());
        assert!(observed.surrounding_deletes.is_empty());
    }
}

#[test]
fn legacy_background_display_failure_cannot_authorize_old_or_new_candidates() {
    use crate::output::{EngineOutput, TestEngineOutput};

    for typed in ["", "про"] {
        for pending in [false, true] {
            for empty_result in [false, true] {
                let mut engine = LayIbusEngine::new(
                    "/test".into(),
                    Arc::new(Mutex::new(Default::default())),
                    true,
                    true,
                    LayConfig {
                        layout_backend: "kde".into(),
                        ..LayConfig::default()
                    },
                );
                engine.composition.buffer = typed.into();
                engine.composition.cursor = typed.chars().count();
                engine.committed_tail.buffer = "про".into();
                engine.composition.preedit_visible = !typed.is_empty();
                engine.composition.auxiliary_visible = true;
                engine.composition.preedit_display_only_pending = pending;
                engine.composition.preedit_suffix = "верка".into();
                engine.composition.preedit_candidates = vec!["верка".into()];
                engine.composition.preedit_replacement_targets = vec![None];
                let proposals = if empty_result {
                    Vec::new()
                } else {
                    vec![ImeCandidateProposal::new(
                        "ект",
                        1.0,
                        lay::typing_cpu::ImeCandidateSource::L2Completion,
                    )]
                };
                let mut observed = TestEngineOutput {
                    legacy_transport: true,
                    fail_auxiliary_publication: true,
                    ..Default::default()
                };
                assert!(zbus::block_on(engine.apply_background_precognition(
                    &mut EngineOutput::test(&mut observed),
                    proposals,
                ))
                .is_err());
                assert!(engine.composition.auxiliary_visible);
                assert_eq!(engine.composition.preedit_display_only_pending, pending);
                assert!(engine.selected_precognition_suffix().is_none());
                assert!(engine.composition.preedit_candidates.is_empty());
                assert_eq!(engine.composition.buffer, typed);
                assert_eq!(engine.committed_tail.buffer, "про");
                assert!(observed.committed_texts.is_empty());
                assert!(observed.surrounding_deletes.is_empty());
                observed.fail_auxiliary_publication = false;
                zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut observed)))
                    .unwrap();
                assert!(!engine.composition.auxiliary_visible);
            }
        }
    }
}

#[test]
fn legacy_reset_retries_failed_auxiliary_hide_after_retiring_owned_composition() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::{WindowInteraction, WindowLifecycleEvent};

    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.composition.buffer = "про".into();
    engine.composition.cursor = 3;
    engine.composition.preedit_visible = true;
    engine.composition.auxiliary_visible = true;
    engine.composition.preedit_candidates = vec!["верка".into()];
    engine.composition.preedit_replacement_targets = vec![None];
    let message = zbus::Message::method_call("/test", "Reset")
        .build(&())
        .unwrap();
    let mut observed = TestEngineOutput {
        legacy_transport: true,
        fail_auxiliary_publication: true,
        ..Default::default()
    };
    assert!(zbus::block_on(WindowInteraction::observe_lifecycle(
        &mut engine,
        WindowLifecycleEvent::Reset {
            header: &message.header(),
        },
        Some(&mut EngineOutput::test(&mut observed)),
    ))
    .is_err());
    assert_eq!(
        observed.preedit_updates,
        [(String::new(), 0, false, PREEDIT_MODE_CLEAR)]
    );
    assert!(!engine.composition.preedit_visible);
    assert!(engine.composition.auxiliary_visible);
    assert!(engine.composition.buffer.is_empty());
    assert!(engine.selected_precognition_suffix().is_none());
    assert!(engine.composition.preedit_candidates.is_empty());
    observed.fail_auxiliary_publication = false;
    zbus::block_on(engine.clear_preedit(&mut EngineOutput::test(&mut observed))).unwrap();
    assert_eq!(observed.auxiliary_updates, [(String::new(), false)]);
    assert!(!engine.composition.auxiliary_visible);
    assert!(observed.committed_texts.is_empty());
    assert!(observed.surrounding_deletes.is_empty());
}

#[test]
fn legacy_exact_replay_press_clears_auxiliary_only_hint_without_editing_text() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::protocol::KEY_BACKSPACE;

    let shared = Arc::new(Mutex::new(Default::default()));
    let config = LayConfig {
        text_backend: "ime".into(),
        ..LayConfig::default()
    };
    let mut source = LayIbusEngine::new(
        "/source".into(),
        Arc::clone(&shared),
        false,
        true,
        config.clone(),
    );
    assert!(source.bind_focus_path());
    source.committed_tail.buffer = "ghbdtn".into();
    source.prepare_exact_manual_toggle_layout_handoff();
    let epoch = source.committed_tail.epoch;
    let mut target = LayIbusEngine::new("/target".into(), shared, true, true, config);
    assert!(target.bind_focus_path());
    target.reset_for_ibus_soft_reset();
    target.set_client_capabilities(1 << 5);
    target.client_context.surrounding_text_snapshot = Some(
        crate::window_interaction::SurroundingTextSnapshot::new("ghbdtn".into(), 6, 6),
    );
    target.composition.auxiliary_visible = true;
    assert!(
        target.arm_exact_manual_toggle_autocorrect_suppression("ghbdtn", epoch, "/target", true,)
    );
    assert!(target.composition.pending_passthrough_preedit_clear);
    let mut observed = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(!zbus::block_on(target.process_key_event_with_output(
        &mut EngineOutput::test(&mut observed),
        KEY_BACKSPACE,
        14,
        0,
    ))
    .unwrap());
    assert_eq!(observed.auxiliary_updates, [(String::new(), false)]);
    assert!(!target.composition.auxiliary_visible);
    assert!(!target.composition.pending_passthrough_preedit_clear);
    assert!(observed.preedit_updates.is_empty());
    assert!(observed.committed_texts.is_empty());
    assert!(observed.surrounding_deletes.is_empty());
}

#[test]
fn legacy_auxiliary_pending_surface_remains_inert_and_retires_without_an_edit() {
    use crate::output::{EngineOutput, TestEngineOutput};
    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            layout_backend: "kde".into(),
            ..LayConfig::default()
        },
    );
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.auxiliary_visible = true;
    engine.composition.preedit_suffix = "ерка".into();
    engine.composition.preedit_candidates = vec!["ерка".into()];
    engine.composition.preedit_replacement_targets = vec![None];
    engine
        .composition
        .preedit_fast
        .remember_target(Some("проверка".into()));
    let mut observed = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    zbus::block_on(
        engine.begin_pending_precognition_refresh(&mut EngineOutput::test(&mut observed), true),
    )
    .unwrap();
    assert!(engine.composition.auxiliary_visible);
    assert!(engine.composition.preedit_display_only_pending);
    assert!(engine.selected_precognition_suffix().is_none());
    assert_eq!(observed.auxiliary_updates, [("ерка".into(), true)]);
    assert!(zbus::block_on(
        engine.retire_pending_precognition(&mut EngineOutput::test(&mut observed),)
    )
    .unwrap());
    assert_eq!(
        observed.auxiliary_updates.last(),
        Some(&(String::new(), false))
    );
    assert!(observed.preedit_updates.is_empty());
    assert!(observed.committed_texts.is_empty());
    assert!(observed.surrounding_deletes.is_empty());
    assert_eq!(engine.committed_tail.buffer, "пров");
}

#[test]
fn inactive_handled_release_selector_cannot_track_an_unpublished_prediction() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::protocol::{KEY_DOWN, KEY_UP};
    for keyval in [KEY_UP, KEY_DOWN] {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::clone(&shared),
            true,
            true,
            LayConfig {
                auto_replace: false,
                typing_assist: false,
                nanda_precognition: false,
                ..LayConfig::default()
            },
        );
        shared.lock().unwrap().active_path = Some("/test".into());
        let mut emitted = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for (ch, code) in [('п', 34), ('р', 35), ('о', 36)] {
            zbus::block_on(engine.commit_managed_passthrough_char(
                &mut EngineOutput::test(&mut emitted),
                ch,
                code,
            ))
            .unwrap();
        }
        assert!(engine.consume_handled_release(34));
        assert!(engine.consume_handled_release(35));
        assert!(engine.layout_gesture.handled_press_keycodes.contains(&36));
        assert_eq!(emitted.committed_texts, ["п", "р", "о"]);
        engine.config.nanda_precognition = true;
        // A completed list is not a published prediction. No target has ever
        // been shown in this fixture; selector bookkeeping must respect that.
        engine.composition.preedit_candidates = vec!["верка".into(), "ект".into()];
        engine.composition.preedit_replacement_targets = vec![None, None];
        assert!(engine
            .composition
            .preedit_fast
            .observed_prediction
            .is_none());
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        let handled = zbus::block_on(
            engine.select_precognition_candidate(&mut EngineOutput::test(&mut emitted), keyval),
        )
        .unwrap();
        assert!(
            engine
                .composition
                .preedit_fast
                .observed_prediction
                .is_none(),
            "unpublished navigation must not become completion feedback"
        );
        assert!(engine.composition.preedit_fast.target_surface().is_none());
        assert!(!handled, "unpublished navigation belongs to the client");
        assert!(emitted.preedit_updates.is_empty());
        assert!(engine.selected_precognition_suffix().is_none());
        assert!(engine.committed_tail.pending_completion_learning.is_none());
        engine.cancel_precognition_display_generation();
    }
}

#[test]
fn kde_published_preedit_suggestion_style_respects_owned_buffer_and_not_caret() {
    use crate::output::{EngineOutput, TestEngineOutput};

    for (buffer, payload, cursor, expected) in [
        (
            "",
            "очему",
            0,
            vec![(2, 0x000000, 0, 5), (3, 0xffffff, 0, 5), (1, 0, 0, 5)],
        ),
        (
            "по",
            "почему",
            2,
            vec![
                (1, 0, 0, 2),
                (2, 0x000000, 2, 6),
                (3, 0xffffff, 2, 6),
                (1, 0, 2, 6),
            ],
        ),
        ("проверка", "проверка", 2, vec![(1, 0, 0, 8)]),
        ("1", "1", 1, vec![(1, 0, 0, 1)]),
        ("слово", "word", 4, vec![(1, 0, 0, 4)]),
    ] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                ..LayConfig::default()
            },
        );
        engine.composition.buffer = buffer.to_string();
        engine.composition.cursor = cursor as usize;
        let mut observed = TestEngineOutput::default();
        zbus::block_on(engine.publish_preedit_payload(
            &mut EngineOutput::Test(&mut observed),
            payload.to_string(),
            cursor,
        ))
        .expect("production publisher must emit the existing payload");
        assert_eq!(
            observed.preedit_attribute_updates,
            vec![expected],
            "buffer={buffer:?}"
        );
        assert_eq!(
            observed.preedit_updates,
            vec![(payload.to_string(), cursor, true, PREEDIT_MODE_CLEAR)]
        );
        assert_eq!(observed.effects, ["update-preedit", "show-preedit"]);
        assert_eq!(engine.composition.buffer, buffer);
        assert!(observed.committed_texts.is_empty());
        assert!(observed.surrounding_deletes.is_empty());
    }
}

#[test]
fn terminal_completion_scene_requires_existing_terminal_evidence() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    engine.committed_tail.buffer = "gi".into();
    assert_eq!(
        engine.precognition_input().unwrap().scene,
        lay::typing_cpu::LiveCompletionScene::General
    );
    // The initial passthrough geometry heuristic is not terminal evidence.
    engine.client_context.cursor_cell_width = 1;
    assert_eq!(
        engine.precognition_input().unwrap().scene,
        lay::typing_cpu::LiveCompletionScene::General
    );
    engine.client_context.content_purpose = super::super::engine::IBUS_INPUT_PURPOSE_TERMINAL;
    assert_eq!(
        engine.precognition_input().unwrap().scene,
        lay::typing_cpu::LiveCompletionScene::Terminal
    );
    engine.client_context.surrounding_text_supported = true;
    assert_eq!(
        engine.precognition_input().unwrap().scene,
        lay::typing_cpu::LiveCompletionScene::General
    );
    engine.committed_tail.buffer = "2gi".into();
    assert!(engine.precognition_input().is_none());
}

#[test]
fn live_completion_requires_an_all_letter_current_token() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    for tail in [
        "1",
        "слово 2",
        "слово 2п",
        "слово п2",
        "слово !",
        "слово !п",
        "слово @п",
    ] {
        engine.committed_tail.buffer = tail.to_string();
        engine.composition.preedit_candidates = vec!["старое".to_string()];
        engine.refresh_precognition_candidates();
        assert!(engine.precognition_input().is_none(), "tail {tail:?}");
        assert!(
            engine.composition.preedit_candidates.is_empty(),
            "tail {tail:?}"
        );
    }
    for tail in ["п", "слово п", "слово 2 п", "слово ! п"] {
        engine.committed_tail.buffer = tail.to_string();
        assert!(engine.precognition_input().is_some(), "tail {tail:?}");
    }
}

#[test]
fn nonletter_token_hides_stale_hint_before_and_after_background_work() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};

    for tail in ["слово 2", "слово !"] {
        for background_completed in [false, true] {
            let mut engine = LayIbusEngine::new(
                "/test".to_string(),
                Arc::new(Mutex::new(Default::default())),
                true,
                true,
                LayConfig::default(),
            );
            engine.committed_tail.buffer = tail.to_string();
            engine.composition.preedit_visible = true;
            engine.composition.preedit_suffix = "старое".to_string();
            engine.composition.preedit_candidates = vec!["старое".to_string()];
            let mut builder = AtomicEffectBuilder::default();
            let mut output = EngineOutput::atomic(&mut builder);
            if background_completed {
                let proposals = vec![ImeCandidateProposal::new(
                    "новое",
                    1.0,
                    lay::typing_cpu::ImeCandidateSource::L2Completion,
                )];
                zbus::block_on(engine.apply_background_precognition(&mut output, proposals))
                    .expect("late completion must not publish a hint");
            } else {
                zbus::block_on(engine.begin_pending_precognition_refresh(&mut output, true))
                    .expect("pending refresh must hide a stale hint");
            }
            assert_eq!(builder.preedit_calls(), ["update-hidden", "hide"]);
            assert!(!engine.composition.preedit_visible);
            assert!(engine.composition.preedit_suffix.is_empty());
            assert!(engine.composition.preedit_candidates.is_empty());
            assert!(!engine.composition.preedit_display_only_pending);
            assert_eq!(engine.selected_precognition_suffix(), None);
        }
    }
}

#[test]
fn candidate_index_recovers_the_same_surface_from_a_shorter_suffix() {
    let candidates = vec!["ст".to_string(), "рошо".to_string()];

    assert_eq!(
        candidate_index_for_target("хвост", "хво", &candidates, &[None, None]),
        Some(0)
    );
    assert_eq!(
        candidate_index_for_target(
            "хорошо",
            "хор",
            &["ошо".to_string(), "ма".to_string()],
            &[None, None],
        ),
        Some(0)
    );
}

#[test]
fn candidate_target_is_released_when_new_input_invalidates_it() {
    assert_eq!(
        candidate_index_for_target(
            "хвалить",
            "хво",
            &["ст".to_string(), "ровать".to_string()],
            &[None, None],
        ),
        None
    );
}

#[test]
fn candidate_target_preserves_nonzero_selection_by_surface() {
    assert_eq!(
        candidate_index_for_target(
            "проверка",
            "прове",
            &["рить".to_string(), "рка".to_string(), "дение".to_string()],
            &[None, None, None],
        ),
        Some(1)
    );
}

#[test]
fn matching_typed_continuation_keeps_target_and_learning_observation() {
    let mut fast = PreeditFastState::default();
    for ch in "пере".chars() {
        fast.push(ch);
    }
    fast.remember_target(Some("перезагрузка".to_string()));
    fast.observe_prediction_target("пере", Some("перезагрузка".to_string()));

    fast.push('з');

    assert_eq!(fast.target_surface(), Some("перезагрузка"));
    assert!(fast.declined_target_surfaces.is_empty());
    assert_eq!(fast.observed_prediction_target(), Some("перезагрузка"));
}

#[test]
fn divergent_typed_continuation_suppresses_only_the_declined_full_target() {
    let mut fast = PreeditFastState::default();
    for ch in "про".chars() {
        fast.push(ch);
    }
    fast.remember_target(Some("проверка".to_string()));
    fast.observe_prediction_target("про", Some("проверка".to_string()));

    fast.push('д');

    let declined = ImeCandidateProposal::replacement(
        "проверка",
        0.9,
        lay::typing_cpu::ImeCandidateSource::L2Replacement,
    );
    let alternative = ImeCandidateProposal::replacement(
        "продолжить",
        0.8,
        lay::typing_cpu::ImeCandidateSource::L2Replacement,
    );
    assert!(proposal_repeats_declined_target(
        &fast.declined_target_surfaces,
        "прод",
        &declined
    ));
    assert!(!proposal_repeats_declined_target(
        &fast.declined_target_surfaces,
        "прод",
        &alternative
    ));
    assert_eq!(fast.target_surface(), None);
    assert_eq!(fast.observed_prediction_target(), Some("проверка"));
}

#[test]
fn prediction_feedback_distinguishes_confirmation_ending_change_and_censoring() {
    assert_eq!(
        observed_prediction_outcome("прек", "прекрасный", "прекрасный", true),
        ObservedPredictionOutcome::ConfirmedAttested
    );
    assert_eq!(
        observed_prediction_outcome("прек", "прекрасный", "прекрасно", true),
        ObservedPredictionOutcome::EndingChanged
    );
    assert_eq!(
        observed_prediction_outcome("прек", "прекрасный", "прекратить", true),
        ObservedPredictionOutcome::DivergedAfterPrefix
    );
    assert_eq!(
        observed_prediction_outcome("прек", "прекрасный", "другое", true),
        ObservedPredictionOutcome::Censored
    );
    assert_eq!(
        observed_prediction_outcome("прек", "прекрасный", "прекрасный", false),
        ObservedPredictionOutcome::MatchedUnattested
    );
}

#[test]
fn invalidated_target_retargets_to_fresh_top_candidate_without_blank_frame() {
    let candidates = vec!["ст".to_string(), "ровать".to_string()];

    assert_eq!(
        stable_candidate_index(Some("хвалить"), "хво", &candidates, &[None, None]),
        0
    );
}

#[test]
fn replacement_target_is_not_exposed_by_live_preedit() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "ytn".chars() {
        engine.push_tail_char(ch);
    }

    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .all(|candidate| !candidate.starts_with('→')),
        "candidates={:?} replacements={:?}",
        engine.composition.preedit_candidates,
        engine.composition.preedit_replacement_targets
    );
    assert!(engine
        .composition
        .preedit_replacement_targets
        .iter()
        .all(Option::is_none));
}

#[test]
fn wrong_layout_letter_symbols_stay_inside_the_fast_token() {
    let mut fast = PreeditFastState::default();
    for ch in "ye;ty".chars() {
        fast.push(ch);
    }

    assert_eq!(fast.token(), "ye;ty");
    assert!(fast.is_ascii_live_candidate_token());

    fast.push('!');
    assert_eq!(fast.token(), "");
}

#[test]
fn leading_layout_symbol_waits_for_a_letter_before_becoming_a_candidate() {
    let mut fast = PreeditFastState::default();

    fast.push(',');
    assert_eq!(fast.token(), ",");
    assert!(!fast.is_ascii_live_candidate_token());

    fast.push('k');
    assert_eq!(fast.token(), ",k");
    assert!(fast.is_ascii_live_candidate_token());
}

#[test]
fn background_result_requires_the_current_focus_tail_and_token_identity() {
    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/engine/a".to_string(),
        Arc::clone(&shared),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "normal".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    let current = engine
        .capture_input_frame_identity()
        .expect("live input frame");
    assert!(engine.precognition_identity_matches(&current));

    let mut stale = current.clone();
    stale.tail_epoch = stale.tail_epoch.wrapping_add(1);
    assert!(!engine.precognition_identity_matches(&stale));

    shared.lock().expect("shared state").active_path = Some("/engine/b".to_string());
    assert!(!engine.precognition_identity_matches(&current));
}

#[test]
fn display_cancellation_does_not_change_space_authority_identity() {
    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/engine/a".to_string(),
        Arc::clone(&shared),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    for ch in "слово".chars() {
        engine.push_tail_char(ch);
    }
    let frame = engine
        .capture_input_frame_identity()
        .expect("current input frame");

    engine.cancel_precognition_display_generation();

    assert!(engine.input_frame_authority_matches(&frame));
    assert!(engine.precognition_identity_matches(&frame));
}

#[test]
fn space_authority_rejects_complete_frame_identity_faults() {
    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/engine/a".to_string(),
        Arc::clone(&shared),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    for ch in "слово".chars() {
        engine.push_tail_char(ch);
    }
    let frame = engine
        .capture_input_frame_identity()
        .expect("current input frame");
    assert!(engine.input_frame_authority_matches(&frame));
    assert!(engine.input_frame_identity_matches(&frame));

    engine.client_context.focus_receipt = Some("different-focus".to_string());
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine
        .client_context
        .focus_receipt
        .clone_from(&frame.focus_receipt);

    engine.committed_tail.buffer.push('x');
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine
        .committed_tail
        .buffer
        .clone_from(&frame.committed_tail);

    engine.layout_gesture.layout_is_ru = !frame.active_layout_is_ru;
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine.layout_gesture.layout_is_ru = frame.active_layout_is_ru;

    engine.config.auto_replace = !engine.config.auto_replace;
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine.config.auto_replace = !engine.config.auto_replace;

    engine.client_context.factory_engine_profile =
        lay::exact_layout_authority::FactoryEngineProfile::Unknown;
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine.client_context.factory_engine_profile = frame.factory_engine_profile;

    engine.client_context.cursor_cell_width =
        engine.client_context.cursor_cell_width.saturating_add(1);
    assert!(!engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine.client_context.cursor_cell_width = 0;

    let active_input_at = engine.committed_tail.last_input_at;
    engine.committed_tail.last_input_at = None;
    assert!(engine.input_frame_authority_matches(&frame));
    assert!(!engine.input_frame_identity_matches(&frame));
    engine.committed_tail.last_input_at = active_input_at;
    assert!(engine.input_frame_identity_matches(&frame));

    let mut stale_fingerprint = frame.clone();
    stale_fingerprint.frame_fingerprint ^= 1;
    assert!(!engine.input_frame_identity_matches(&stale_fingerprint));
}

#[test]
fn layout_switch_away_and_back_keeps_the_old_frame_stale() {
    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/engine/layout-generation".to_string(),
        shared,
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    for ch in "слово".chars() {
        engine.push_tail_char(ch);
    }
    let old_frame = engine
        .capture_input_frame_identity()
        .expect("initial exact frame");
    let old_generation = old_frame
        .lexical_coordinates
        .as_ref()
        .expect("initial lexical coordinates")
        .layout_generation();
    let original_layout = engine.layout_gesture.layout_is_ru;

    engine.set_layout_is_ru(!original_layout);
    engine.set_layout_is_ru(original_layout);

    assert_eq!(engine.layout_gesture.layout_is_ru, original_layout);
    assert_ne!(engine.layout_gesture.layout_generation, old_generation);
    assert!(!engine.input_frame_authority_matches(&old_frame));
    let current_frame = engine
        .capture_input_frame_identity()
        .expect("refreshed exact frame");
    assert!(engine.input_frame_identity_matches(&current_frame));
}

#[test]
fn matching_continuation_keeps_the_same_full_target() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );

    let initial_partial = "пров";
    for ch in initial_partial.chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();
    let previous_target = engine
        .composition
        .preedit_fast
        .target_surface()
        .map(str::to_owned);
    let previous_target = previous_target.expect("initial completion target");
    let continuation = previous_target
        .strip_prefix(initial_partial)
        .and_then(|suffix| suffix.chars().next())
        .expect("completion must extend the typed prefix");

    engine.push_tail_char(continuation);
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some(previous_target.as_str())
    );
    engine.refresh_precognition_candidates();

    let partial = format!("{initial_partial}{continuation}");
    let refreshed_targets = engine
        .composition
        .preedit_candidates
        .iter()
        .zip(&engine.composition.preedit_replacement_targets)
        .map(|(suffix, replacement)| {
            replacement
                .clone()
                .unwrap_or_else(|| format!("{partial}{suffix}"))
        })
        .collect::<Vec<_>>();
    let suffix = engine.selected_visible_completion_suffix();
    assert!(
        !suffix.is_empty(),
        "fresh candidates={:?}",
        engine.composition.preedit_candidates
    );
    assert!(format!("{partial}{suffix}").starts_with(&partial));
    assert!(
        refreshed_targets.contains(&previous_target),
        "stable target={previous_target} refreshed targets={refreshed_targets:?}"
    );
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some(previous_target.as_str())
    );
}

#[test]
fn preedit_publisher_installs_payload_before_showing_it() {
    let source = include_str!("../preedit.rs");
    let publisher = source
        .split("async fn publish_preedit_payload")
        .nth(1)
        .expect("single preedit publisher");
    let update = publisher
        .find(".update_preedit_text(")
        .expect("payload update");
    let show = publisher
        .find(".show_preedit_text(")
        .expect("visibility signal");

    assert!(
        update < show,
        "preedit payload must exist before it is shown"
    );
}

#[test]
fn whitespace_cancels_pending_inactive_preedit_flush() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );

    engine.push_tail_char('п');
    engine.composition.preedit_dirty = true;
    engine.composition.pending_display_frame = engine.capture_input_frame_identity();
    engine.composition.preedit_suffix = "ривет".to_string();
    engine.composition.preedit_candidates = vec!["ривет".to_string(), "роект".to_string()];
    engine.composition.preedit_candidate_index = 1;
    engine.push_tail_char(' ');

    assert!(
        !engine.composition.preedit_dirty,
        "word boundary must not resurrect previous word suffix on cursor flush"
    );
    assert_eq!(engine.composition.preedit_fast.token(), "");
    assert!(engine.composition.preedit_suffix.is_empty());
    assert!(engine.composition.preedit_candidates.is_empty());
    assert_eq!(engine.composition.preedit_candidate_index, 0);
    assert!(engine.composition.pending_display_frame.is_none());
}

#[test]
fn ignored_preedit_candidate_does_not_create_learning_feedback() {
    let test_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let events_path = std::env::temp_dir().join(format!(
        "lay-ime-usage-events-{}-{test_id}.jsonl",
        std::process::id()
    ));
    let counts_path = std::env::temp_dir().join(format!(
        "lay-ime-usage-counts-{}-{test_id}.json",
        std::process::id()
    ));
    std::env::set_var("LAY_NANDA_WORD_USAGE_EVENTS", &events_path);
    std::env::set_var("LAY_NANDA_WORD_USAGE_COUNTS", &counts_path);

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "ну да".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_suffix = "ша".to_string();
    engine.composition.preedit_candidates = vec!["ша".to_string()];
    engine.push_tail_char(' ');

    std::thread::sleep(std::time::Duration::from_millis(50));
    let text = std::fs::read_to_string(&events_path).unwrap_or_default();
    let ignored_target_recorded = text.lines().any(|line| {
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            return false;
        };
        matches!(
            event.get("kind").and_then(serde_json::Value::as_str),
            Some("rejected_ime" | "accepted_ime" | "confirmed_ime_prediction")
        ) && ["word", "to", "proposal"]
            .into_iter()
            .filter_map(|field| event.get(field).and_then(serde_json::Value::as_str))
            .any(|surface| surface == "даша")
    });
    assert!(!ignored_target_recorded, "{text}");

    std::env::remove_var("LAY_NANDA_WORD_USAGE_EVENTS");
    std::env::remove_var("LAY_NANDA_WORD_USAGE_COUNTS");
    let _ = std::fs::remove_file(events_path);
    let _ = std::fs::remove_file(counts_path);
}

#[test]
fn daemon_is_the_only_raw_typed_usage_owner() {
    let source = include_str!("../preedit.rs");
    assert!(!source.contains("TypingCpu::record_typed_tail"));
}

#[test]
fn manually_finished_visible_prediction_records_positive_usage() {
    finished_prediction_usage_fixture(false);
}

#[test]
fn private_finished_visible_prediction_never_records_usage() {
    finished_prediction_usage_fixture(true);
}

fn finished_prediction_usage_fixture(private: bool) {
    let test_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let events_path = std::env::temp_dir().join(format!(
        "lay-ime-usage-events-{}-{test_id}.jsonl",
        std::process::id()
    ));
    let counts_path = std::env::temp_dir().join(format!(
        "lay-ime-usage-counts-{}-{test_id}.json",
        std::process::id()
    ));
    std::env::set_var("LAY_NANDA_WORD_USAGE_EVENTS", &events_path);
    std::env::set_var("LAY_NANDA_WORD_USAGE_COUNTS", &counts_path);

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    if private {
        engine.set_content_type_state(0, 2112);
    }
    if !private {
        // Typing through a real suggestion and typing with no proposal at all
        // are different evidence, even for an attested, familiar word.
        for (word, separator) in [("проверка", ' '), ("работа", '.')] {
            let mut plain = LayIbusEngine::new(
                "/no-proposal".into(),
                Arc::new(Mutex::new(Default::default())),
                true,
                true,
                engine.config.clone(),
            );
            assert!(plain.content_allows_personalization());
            assert!(lay::typing_cpu::TypingCpu::learning_target_is_attested(
                word
            ));
            let before = lay::nanda_wave::cached_word_usage_prior(word);
            for letter in word.chars() {
                plain.push_tail_char(letter);
            }
            assert!(plain.context_word_is_known());
            assert!(plain
                .composition
                .preedit_fast
                .observed_prediction_target()
                .is_none());
            assert!(plain.selected_visible_completion_suffix().is_empty());
            plain.push_tail_char(separator);
            assert_eq!(
                lay::nanda_wave::cached_word_usage_prior(word),
                before,
                "typed-only input generated prediction feedback for {word}"
            );
        }
    }
    assert!(engine.context_word_is_known());
    for ch in "н".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_suffix = "у".to_string();
    engine.composition.preedit_candidates = vec!["у".to_string()];
    engine
        .composition
        .preedit_fast
        .observe_prediction_target("н", Some("ну".to_string()));
    engine.push_tail_char('у');
    assert_eq!(
        engine.composition.preedit_fast.observed_prediction_target(),
        Some("ну"),
        "typing through a prediction must preserve its target until Space"
    );
    engine.push_tail_char(' ');

    if private {
        std::thread::sleep(std::time::Duration::from_millis(1300));
        assert!(!events_path.exists());
        assert!(!counts_path.exists());
    } else {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1300);
        let text = loop {
            if let Ok(text) = std::fs::read_to_string(&events_path) {
                // The asynchronous writer creates the file before appending its
                // newline-terminated event; existence alone is not completion.
                if text.ends_with('\n') {
                    break text;
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "usage persistence did not flush within its active interval"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(
            text.contains(r#""kind":"confirmed_ime_prediction""#),
            "{text}"
        );
        assert!(text.contains(r#""word":"ну""#), "{text}");
        assert!(
            !text.contains("проверка") && !text.contains("работа"),
            "{text}"
        );
        assert!(!text.contains(r#""kind":"rejected_ime""#), "{text}");
    }

    std::env::remove_var("LAY_NANDA_WORD_USAGE_EVENTS");
    std::env::remove_var("LAY_NANDA_WORD_USAGE_COUNTS");
    let _ = std::fs::remove_file(events_path);
    let _ = std::fs::remove_file(counts_path);
}

#[test]
fn russian_prefixes_delegate_to_shared_candidate_authority() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "нев".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .all(|suffix| format!("нев{suffix}").starts_with("нев")),
        "shared gate returned a non-prefix completion: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn russian_fast_lexical_prior_generates_contextual_suffix() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "я хочу пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.iter().any(|suffix| {
            let word = format!("пров{suffix}");
            word.starts_with("провер") || word.starts_with("прове")
        }),
        "expected contextual Russian wave candidates for 'я хочу пров', got {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn ime_precognition_projects_only_l2_completion_words_to_suffixes() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "звгрузи".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.iter().all(|suffix| {
            let projected = format!("звгрузи{suffix}");
            projected != "загрузи" && suffix != "агрузи"
        }),
        "replacement candidates must not leak into IME as suffix fragments: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn ambiguous_short_russian_prefix_does_not_emit_dictionary_noise() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "я без за".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .all(|suffix| !format!("за{suffix}").contains("запят")),
        "ambiguous prefix should not suggest project/chat noise: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn long_command_tail_does_not_emit_sentence_precognition() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "ЧИТАЙ ЛОГИ ПРОСТО ЦЕЛЫЕ ПРЕДЛОЖЕНИЯ АВТОКОРРЕКЦИ".chars()
    {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.is_empty(),
        "command-like uppercase sentence tail must not get noisy IME suffixes: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn short_prefixes_do_not_emit_wide_dictionary_noise() {
    lay::nanda_wave::warm_up_l2_for_ime();
    for input in ["про", "прочти л", "прочти ло"] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: true,
                correction_safety: "experimental".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in input.chars() {
            engine.push_tail_char(ch);
        }
        engine.refresh_precognition_candidates();

        assert!(
            engine.composition.preedit_candidates.iter().all(|suffix| {
                !matches!(
                    suffix.as_str(),
                    "авило" | "ахать" | "алина" | "ббизм" | "арифм"
                )
            }),
            "short prefix {input:?} must not emit wide dictionary noise: {:?}",
            engine.composition.preedit_candidates
        );
    }
}

#[test]
fn three_letter_russian_prefix_does_not_emit_long_lexical_tail_without_l3() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "интересно инт".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .all(|suffix| suffix != "алия"),
        "short prefix must not leak long dictionary-only tails: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn bracketed_mode_is_display_only_and_does_not_create_a_second_candidate_gate() {
    fn candidates(bracketed: bool) -> Vec<String> {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: true,
                ime_bracket_candidates: bracketed,
                correction_safety: "experimental".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in "интересно инт".chars() {
            engine.push_tail_char(ch);
        }
        engine.refresh_precognition_candidates();
        engine.composition.preedit_candidates
    }

    lay::nanda_wave::warm_up_l2_for_ime();
    assert_eq!(candidates(false), candidates(true));
}

#[test]
fn weak_single_russian_suffixes_are_not_visible_by_default() {
    for suffix in ["а", "в", "к", "о", "с", "у"] {
        assert!(
            !is_allowed_visible_completion_suffix(suffix),
            "weak single suffix {suffix:?} must need stronger candidate authority"
        );
    }
    assert!(is_allowed_visible_completion_suffix("и"));
    assert!(is_allowed_visible_completion_suffix("я"));
    assert!(is_allowed_visible_completion_suffix("ть"));
}

#[test]
fn settled_known_russian_word_does_not_get_extended_by_precognition() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ime_bracket_candidates: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "просто просто".chars() {
        engine.push_tail_char(ch);
    }
    // Managed IME input normally remains active until a boundary. Model the
    // distinct settled-token contract explicitly; active exact forms may still
    // expose morphology continuations while the user is editing the word.
    engine.committed_tail.last_input_at = None;
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.is_empty(),
        "known word must not be extended by weak suffixes: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn punctuation_closes_inactive_completion_for_previous_word() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ime_bracket_candidates: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "Читал логи".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_suffix = "ка".to_string();
    engine.composition.preedit_candidates = vec!["ка".to_string()];
    engine.push_tail_char('?');
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.is_empty(),
        "punctuation must not revive completion for a closed word: {:?}",
        engine.composition.preedit_candidates
    );
    assert_eq!(engine.composition.preedit_fast.token(), "");
    assert_eq!(engine.composition.preedit_suffix, "");
}

// These inputs request Russian suffixes only, with no declines or phrase material.
// Check the actual gate before relying on the adapter's L2 label or installed strings.
fn assert_ordered_russian_endings(engine: &LayIbusEngine, prefix: &str) {
    let input = engine.precognition_input().unwrap();
    assert_eq!(input.context_prefix, "ка ");
    assert_eq!(input.partial, prefix);
    assert!(input.declined_target_surfaces.is_empty());
    assert!(!semantic_phrase_readout_applicable(&input));
    let request = word_completion_request(&input).unwrap();
    let gate = TypingCpu::live_completion_readout_for_scene(request, input.scene);
    let selected = engine.precognition_candidates().proposals;
    let installed = &engine.composition.preedit_candidates;
    assert_eq!(gate.candidates.len(), selected.len());
    assert_eq!(selected.len(), installed.len());

    let mut later_ending = false;
    for (order, (word, proposal)) in gate.candidates.iter().zip(&selected).enumerate() {
        assert_eq!(word.source, "V10L22Completion");
        assert!(!word.replacement && !word.suffix.is_empty());
        assert_eq!(word.surface, format!("{prefix}{}", word.suffix));
        assert_eq!(proposal.source, ImeCandidateSource::L2Completion);
        assert_eq!(proposal.authority_order, Some(order));
        assert!(!proposal.is_replacement());
        assert_eq!(proposal.suffix, word.suffix);
        assert_eq!(installed[order], word.suffix);

        if word.suffix.chars().count() != 1 || matches!(word.suffix.as_str(), "и" | "я") {
            continue;
        }
        assert!(!is_allowed_visible_completion_suffix(&word.suffix));
        assert!(word.suffix.chars().all(lay::keyboard::is_cyrillic_letter));
        let mut unranked = proposal.clone();
        unranked.authority_order = None;
        if order == 0 {
            // The first L2 already had authority without an explicit order.
            let kept = select_precognition_material(&input, vec![unranked.clone()]);
            assert_eq!(kept, [unranked]);
            continue;
        }
        later_ending = true;
        // Keep the first L2 in place so its exception cannot mask missing authority.
        let mut phrase = proposal.clone();
        phrase.source = ImeCandidateSource::L3Context;
        let mut plain_phrase = phrase.clone();
        plain_phrase.authority_order = None;
        for invalid in [unranked, phrase, plain_phrase] {
            let kept = select_precognition_material(&input, vec![selected[0].clone(), invalid]);
            assert_eq!(kept.as_slice(), &selected[..1]);
        }
    }
    assert!(
        later_ending,
        "missing a weak non-leading ending for {prefix:?}: {installed:?}"
    );
}

#[test]
fn short_russian_prefix_stays_fast_without_dropping_valid_candidates() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "ка сло".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    engine.refresh_precognition_candidates();

    assert_ordered_russian_endings(&engine, "сло");
}

#[test]
fn four_letter_russian_prefix_can_use_wave_lookup() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "ка слов".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert_ordered_russian_endings(&engine, "слов");
    // Retain a separate leading, independently attested one-letter control.
    let first = &engine.composition.preedit_candidates[0];
    assert_eq!(first.chars().count(), 1);
    assert!(!is_allowed_visible_completion_suffix(first));
    let completed = format!("слов{first}");
    assert!(
        lay::lexicon::is_common_ru_word(&completed)
            || lay::russian_lexicon::is_known_russian_word_or_form(&completed),
        "missing attested leading control: {completed:?}"
    );
}

#[test]
fn cold_english_wave_memory_does_not_block_precognition() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "this exam".chars() {
        engine.push_tail_char(ch);
    }
    let started = std::time::Instant::now();
    engine.refresh_precognition_candidates();
    let elapsed_us = started.elapsed().as_micros();

    if std::env::var_os("LAY_ENFORCE_IME_LATENCY_BUDGET").is_some() {
        assert!(
            elapsed_us < 5_000,
            "cold English wave memory must not block IME, took {elapsed_us}us"
        );
    }
}

#[test]
fn ascii_known_word_completion_allows_single_letter_suffix() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "exi".chars() {
        engine.push_tail_char(ch);
    }

    let candidates = engine.word_candidate_proposals();

    assert_eq!(
        candidates
            .first()
            .map(|candidate| candidate.suffix.as_str()),
        Some("t"),
        "candidates={candidates:?}"
    );
    assert!(
        !candidates.iter().any(|candidate| candidate.suffix == "il"),
        "known technical completion must outrank noisy wave suffixes: {candidates:?}"
    );
}

#[test]
fn long_russian_prefix_only_holds_prefix_preserving_suffix() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "normal".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "следую".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();
    assert!(
        engine.composition.preedit_candidates.iter().all(|suffix| {
            let word = format!("следую{suffix}");
            word.starts_with("следую")
        }),
        "long prefix suffixes must be prefix-preserving: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn normal_composition_preedit_completes_raw_russian_prefix() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "normal".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "пров".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();
    let (text, cursor_pos) = engine.composition_preedit_payload();

    assert!(
        text.starts_with("пров") && text.chars().count() > "пров".chars().count(),
        "normal IME should show an aggressive completion for raw Russian prefix: text={text:?}, candidates={:?}, replacements={:?}",
        engine.composition.preedit_candidates,
        engine.composition.preedit_replacement_targets,
    );
    assert_eq!(cursor_pos, 4);
    assert!(!engine.composition.preedit_suffix.is_empty());
}

#[test]
fn space_boundary_suppresses_inactive_phrase_precognition() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "я хочу ".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.is_empty(),
        "word boundary must close visible IME suffixes, got {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn composition_preedit_keeps_visible_suffix_when_autocorrect_is_pending() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            auto_replace: true,
            typing_assist: true,
            auto_switch_layout: true,
            nanda_precognition: true,
            correction_safety: "normal".to_string(),
            ..LayConfig::default()
        },
    );
    engine.composition.buffer = "ghbdtn".to_string();
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.composition.preedit_candidates = vec!["ий".to_string()];
    engine.composition.preedit_replacement_targets = vec![None];
    let (text, cursor_pos) = engine.composition_preedit_payload();

    assert_eq!(text, "ghbdtnий");
    assert_eq!(cursor_pos, 6);
    assert_eq!(engine.composition.preedit_suffix, "ий");
}

#[test]
fn candidate_installation_defensively_discards_typed_replacements() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    engine.install_precognition_candidates(vec![ImeCandidateProposal::replacement(
        "работает".to_string(),
        1.0,
        lay::typing_cpu::ImeCandidateSource::L2Replacement,
    )]);

    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(engine.composition.preedit_replacement_targets.is_empty());
    assert_eq!(engine.selected_precognition_replacement(), None);
}

#[test]
fn visible_active_composition_requires_one_preedit_clear_even_without_suffix() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );
    engine.composition.buffer = "ghbdtn".to_string();
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix.clear();
    engine.composition.preedit_candidates.clear();

    assert!(engine.preedit_clear_needed());
}

#[test]
fn mid_sentence_short_prefix_delegates_to_shared_candidate_gate() {
    let readout = include_str!("../preedit_readout.rs");
    assert!(
        !readout.contains("has_left_context\n            && partial_len <= 3"),
        "IME must not suppress a shared L2/L3/L4 candidate only because it is inside a phrase"
    );
}

#[test]
fn experimental_short_russian_prefix_gets_lexical_candidates() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "смотрим что будет происходить когда при".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        !engine.composition.preedit_candidates.is_empty(),
        "experimental L2 should not stay silent for contextual prefix 'при'"
    );
}

#[test]
fn managed_committed_token_remains_active_until_its_boundary() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ..LayConfig::default()
        },
    );

    for ch in "аб".chars() {
        engine.push_tail_char(ch);
    }
    assert!(engine.live_completion_input_is_active());

    engine.push_tail_char(' ');
    assert!(!engine.live_completion_input_is_active());
}

#[test]
fn russian_single_letter_case_suffix_can_complete_unknown_prefix() {
    let mut candidates = Vec::new();
    push_unique_ru_known_suffix(&mut candidates, "буде", "будет", Some("т".to_string()));

    assert!(
        candidates.iter().any(|suffix| suffix == "т"),
        "unknown Russian prefix should allow strong one-letter completion: {candidates:?}"
    );
}

#[test]
fn first_russian_word_prefix_gets_precognition_candidate() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "русс".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .any(|suffix| suffix == "кий" || suffix == "ких"),
        "first Russian prefix should produce a useful word suffix: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn quoted_russian_prefix_does_not_get_precognition_candidate() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "\"писа".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(engine.composition.preedit_candidates.is_empty());
}

#[test]
fn first_active_russian_word_prefix_gets_precognition_candidate_after_four_chars() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "пров".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.iter().any(|suffix| {
            let word = format!("пров{suffix}");
            word.starts_with("провер")
        }),
        "first active Russian word should produce a useful suffix after four chars: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn first_active_word_keeps_authorized_single_letter_completion_visible() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "писат".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .any(|suffix| suffix == "ь"),
        "authorized final-letter completion must stay visible: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn complete_word_state_can_still_offer_a_stronger_longer_center() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "как".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .any(|suffix| matches!(suffix.as_str(), "ой" | "ие")),
        "Keep must compete with longer centers instead of stopping readout: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn live_ime_prefers_prefix_completion_over_semantic_replacement_noise() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "как будто нет кандидат".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_candidates.iter().all(|suffix| {
            let word = format!("кандидат{suffix}");
            word.starts_with("кандидат") && word != "кандидоз"
        }),
        "live IME must not turn a prefix into unrelated semantic replacement: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn live_ime_does_not_project_typo_replacement_as_suffix() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "звгрузи".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .all(|suffix| suffix != "агрузи"),
        "word replacement belongs to boundary autocorrect, not IME suffix: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn active_ime_does_not_render_a_longer_replacement_after_a_single_prefix_typo() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "переспектив".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition.preedit_replacement_targets
            .iter()
            .flatten()
            .next()
            .is_none(),
        "the shared gate retains this family, but live IBus must not replace the visible token: candidates={:?}, replacements={:?}",
        engine.composition.preedit_candidates,
        engine.composition.preedit_replacement_targets
    );
}

#[test]
fn repeated_current_token_does_not_leak_a_full_replacement_into_completion_preedit() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "тоесть тоесть".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine.composition.preedit_replacement_targets.iter().flatten().all(|target| target != "то есть"),
        "the completion route must not render a boundary replacement: candidates={:?}, replacements={:?}",
        engine.composition.preedit_candidates,
        engine.composition.preedit_replacement_targets
    );
}

#[test]
fn first_active_russian_word_prefix_gets_precognition_candidate_after_three_chars() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "при".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        !engine.composition.preedit_candidates.is_empty(),
        "first active Russian word should produce suffixes after three chars"
    );
}

#[test]
fn experimental_first_active_russian_word_prefix_gets_bayes_candidates_after_two_chars() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "пр".chars() {
        engine.insert_composition_char(ch);
    }
    engine.composition.cursor = engine.composition.buffer.chars().count();
    engine.refresh_precognition_candidates();

    assert!(
        !engine.composition.preedit_candidates.is_empty(),
        "experimental Bayes-backed IME should not stay silent after two Russian chars"
    );
}

#[test]
fn short_russian_prefix_prefers_informative_suffix_over_tiny_tail() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "мало рус".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    let first = engine
        .composition
        .preedit_candidates
        .first()
        .map(String::as_str)
        .unwrap_or("");
    assert!(
        first.chars().count() > 2,
        "short Russian prefix should not rank tiny suffix first: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn ime_preserves_shared_gate_rank_after_admission_score_saturates() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "подсказка не оче".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert_eq!(
        engine
            .composition
            .preedit_candidates
            .first()
            .map(String::as_str),
        Some("нь"),
        "IBus must render the common completion selected by the shared gate: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn ime_can_render_a_bound_morphology_surface_from_the_full_l2_field() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "в телеграме жуть".chars() {
        engine.push_tail_char(ch);
    }
    engine.refresh_precognition_candidates();

    assert!(
        engine
            .composition
            .preedit_candidates
            .iter()
            .any(|suffix| suffix == "ю"),
        "the attested жуть -> жутью morphology center must remain visible: {:?}",
        engine.composition.preedit_candidates
    );
}

#[test]
fn strict_precognition_keeps_short_suffix_limit() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "strict".to_string(),
            ..LayConfig::default()
        },
    );
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    assert_eq!(engine.precognition_suffix().as_deref(), None);
}

#[test]
fn experimental_phrase_readout_can_complete_partial_word() {
    let engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    let memory = lay::nanda_wave::llmwave::LlmWaveMemory::from_text(
        "идёт дом\nна улице опять идёт дождь\nна улице опять идёт снег",
    );
    let candidates = engine.llmwave_phrase_candidates_from_memory("На улице опять идёт д", &memory);

    assert_eq!(
        candidates
            .first()
            .map(|candidate| candidate.suffix.as_str()),
        Some("ождь")
    );
}

#[test]
fn experimental_precognition_can_suggest_next_word_from_l3_memory_after_space() {
    let engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    let memory = lay::nanda_wave::llmwave::LlmWaveMemory::from_text(
        "я хочу проверить подсказки\nя хочу проверить ввод",
    );

    let candidates = engine.llmwave_phrase_candidates_from_memory("я хочу ", &memory);

    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.suffix == "проверить"),
        "expected next-word L2 suffix from L3 memory, got {:?}",
        candidates
    );
}

#[test]
fn experimental_precognition_keeps_l3_word_after_user_started_it() {
    let engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    let memory = lay::nanda_wave::llmwave::LlmWaveMemory::from_text("у нас мало слов");

    let candidates = engine.llmwave_phrase_candidates_from_memory("у нас мало с", &memory);

    assert!(
        candidates.iter().any(|candidate| candidate.suffix == "лов"),
        "expected L3 suffix to survive started next word, got {:?}",
        candidates
    );
}

#[test]
fn experimental_precognition_uses_sentence_context_for_word_ending() {
    let engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    let memory = lay::nanda_wave::llmwave::LlmWaveMemory::from_text(
        "я хочу проверить подсказки\nя хочу проверить ввод",
    );

    let candidates = engine.llmwave_phrase_candidates_from_memory("я хочу пров", &memory);

    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.suffix == "ерить"),
        "expected sentence-aware word ending, got {:?}",
        candidates
    );
}

#[test]
fn phrase_candidate_suffix_preserves_word_boundary_before_space() {
    assert_eq!(
        phrase_candidate_suffix("я хочу", "я хочу проверить", 24).as_deref(),
        Some(" проверить")
    );
    assert_eq!(
        phrase_candidate_suffix("я хочу ", "я хочу проверить", 24).as_deref(),
        Some("проверить")
    );
}

#[test]
fn experimental_precognition_candidates_can_be_cycled() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            correction_safety: "experimental".to_string(),
            ..LayConfig::default()
        },
    );
    engine.composition.preedit_candidates = vec!["ождь".to_string(), "ождик".to_string()];
    assert!(
        engine.composition.preedit_candidates.len() >= 2,
        "expected NANDA phrase candidates, got {:?}",
        engine.composition.preedit_candidates
    );
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some("ождь")
    );
    assert!(engine.advance_precognition_candidate(1));
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some("ождик")
    );
    assert!(engine.advance_precognition_candidate(-1));
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some("ождь")
    );
}

#[test]
fn ime_backend_without_precognition_does_not_enable_probe_preedit() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: false,
            ..LayConfig::default()
        },
    );
    engine.committed_tail.buffer = "ab".to_string();
    assert!(!engine.precognition_preedit_enabled());
    assert_eq!(engine.precognition_suffix(), None);
}

#[test]
fn ime_backend_with_zero_nanda_weights_does_not_show_precognition() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            nanda_l2_weight_percent: 0,
            nanda_l3_weight_percent: 0,
            ..LayConfig::default()
        },
    );
    engine.committed_tail.buffer = "пров".to_string();
    for ch in "пров".chars() {
        engine.composition.preedit_fast.push(ch);
    }

    assert!(!engine.precognition_preedit_enabled());
    engine.refresh_precognition_candidates();
    assert!(engine.composition.preedit_candidates.is_empty());
    assert_eq!(engine.precognition_suffix(), None);
}

#[test]
fn preedit_for_plain_ime_client_hides_probe_marker() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.committed_tail.buffer = "ab".to_string();
    engine.composition.preedit_suffix = PREEDIT_PROBE_SYMBOL.to_string();

    assert_eq!(engine.preedit_text_for_client(), ("".to_string(), 0));
}

#[test]
fn preedit_completion_has_no_visible_debug_marker() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.committed_tail.buffer = "при".to_string();
    engine.composition.preedit_suffix = "вет".to_string();
    assert_eq!(engine.preedit_text_for_client(), ("вет".to_string(), 0));
}

#[test]
fn bracketed_precognition_is_display_only() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig {
            text_backend: "ime".to_string(),
            nanda_precognition: true,
            ime_bracket_candidates: true,
            nanda_l2_weight_percent: 200,
            ..LayConfig::default()
        },
    );
    engine.composition.buffer = "хоро".to_string();
    engine.composition.cursor = 4;
    engine.composition.preedit_candidates = vec!["шо".to_string()];

    assert_eq!(
        engine.composition_preedit_payload(),
        ("хоро[шо]".to_string(), 4)
    );
    assert_eq!(engine.selected_visible_completion_suffix().as_str(), "шо");
}

#[test]
fn completion_suffix_uses_exact_typed_word_case_for_display_and_acceptance() {
    for (prefix, suffix, expected_suffix, expected_preedit) in [
        ("про", "сто", "сто", "просто"),
        ("П", "очему", "очему", "Почему"),
        ("ПР", "осто", "ОСТО", "ПРОСТО"),
        ("ПРО", "сто", "СТО", "ПРОСТО"),
    ] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.committed_tail.buffer = prefix.to_string();
        engine.composition.buffer = prefix.to_string();
        engine.composition.cursor = prefix.chars().count();
        engine.composition.preedit_candidates = vec![suffix.to_string()];
        let target = format!("{}{}", prefix.to_lowercase(), suffix);
        engine
            .composition
            .preedit_fast
            .remember_target(Some(target));

        assert_eq!(engine.selected_visible_completion_suffix(), expected_suffix);
        assert_eq!(
            engine.matching_target_suffix().as_deref(),
            Some(expected_suffix)
        );
        assert_eq!(
            engine.composition_preedit_payload(),
            (expected_preedit.to_string(), prefix.chars().count() as u32)
        );
        assert_eq!(engine.composition.preedit_suffix, expected_suffix);
    }
}

#[test]
fn preedit_candidates_suppress_noisy_single_letter_suffixes() {
    let mut candidates = Vec::new();

    push_unique_suffix(&mut candidates, Some("е".to_string()));
    push_unique_suffix(&mut candidates, Some("щ".to_string()));
    push_unique_suffix(&mut candidates, Some("и".to_string()));
    push_unique_suffix(&mut candidates, Some(" в".to_string()));
    push_unique_suffix(&mut candidates, Some("ет".to_string()));

    assert_eq!(candidates, vec!["и".to_string(), "ет".to_string()]);
}

#[test]
fn preedit_completion_does_not_duplicate_anchor() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.committed_tail.buffer = "проверк".to_string();
    engine.composition.preedit_suffix = "а".to_string();

    assert_eq!(engine.preedit_text_for_client(), ("а".to_string(), 0));
}

#[test]
fn precognition_candidate_generation_stays_under_budget() {
    lay::nanda_wave::warm_up_l2_for_ime();
    let samples = [
        "п",
        "пр",
        "пров",
        "file",
        "html d",
        "На улице опять идёт д",
        "смотрим что будет происходить когда при",
    ];
    let mut timings = Vec::new();
    let mut cold_timings = Vec::new();
    let mut sample_max = Vec::new();
    for sample in samples {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: true,
                correction_safety: "experimental".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in sample.chars() {
            engine.push_tail_char(ch);
        }
        let cold_stages = measured_precognition_stages(&engine);
        let cold_started = Instant::now();
        engine.refresh_precognition_candidates();
        let cold_elapsed = cold_started.elapsed().as_micros() as u64;
        eprintln!(
            "precognition cold sample {:?}: first_refresh_after_stages={}us stages={:?}",
            sample, cold_elapsed, cold_stages
        );
        cold_timings.push((sample, cold_elapsed));
        for _ in 0..2 {
            engine.refresh_precognition_candidates();
        }
        let sample_start = timings.len();
        for _ in 0..20 {
            let started = Instant::now();
            engine.refresh_precognition_candidates();
            timings.push(started.elapsed().as_micros() as u64);
        }
        let mut local = timings[sample_start..].to_vec();
        local.sort_unstable();
        let local_p50 = percentile(&local, 50);
        let local_p90 = percentile(&local, 90);
        let local_p99 = percentile(&local, 99);
        let local_max = *local.last().unwrap_or(&0);
        eprintln!(
                "precognition sample {:?}: p50={}us p90={}us p99={}us max={}us candidates={} stages={:?}",
                sample,
                local_p50,
                local_p90,
                local_p99,
                local_max,
                engine.composition.preedit_candidates.len(),
                measured_precognition_stages(&engine)
            );
        sample_max.push((sample, local_max));
    }
    timings.sort_unstable();
    let p50 = percentile(&timings, 50);
    let p90 = percentile(&timings, 90);
    let p99 = percentile(&timings, 99);
    let max = *timings.last().unwrap_or(&0);
    eprintln!(
        "precognition candidate generation: n={} p50={}us p90={}us p99={}us max={}us",
        timings.len(),
        p50,
        p90,
        p99,
        max
    );
    eprintln!("precognition cold readouts: {cold_timings:?}");
    if let Some((sample, sample_max)) = sample_max.iter().max_by_key(|(_, max)| *max) {
        eprintln!(
            "precognition worst sample {:?}: max={}us",
            sample, sample_max
        );
    }
    let p90_budget_us = if cfg!(debug_assertions) {
        50_000
    } else {
        10_000
    };
    if std::env::var_os("LAY_ENFORCE_IME_LATENCY_BUDGET").is_some() {
        assert!(
            p90 <= p90_budget_us,
            "p90={p90}us exceeds budget {p90_budget_us}us"
        );
    }
}

fn percentile(values: &[u64], percentile: usize) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let idx = ((values.len() - 1) * percentile) / 100;
    values[idx]
}

fn measured_precognition_stages(engine: &LayIbusEngine) -> Vec<(&'static str, u128, usize)> {
    let semantic_started = Instant::now();
    let semantic = engine.semantic_phrase_candidates();
    let semantic_us = semantic_started.elapsed().as_micros();

    let word_started = Instant::now();
    let word = engine.word_candidate_proposals();
    let word_us = word_started.elapsed().as_micros();

    vec![
        ("semantic", semantic_us, semantic.len()),
        ("word", word_us, word.len()),
    ]
}

#[test]
fn preedit_for_surrounding_text_client_hides_probe_marker() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.client_context.surrounding_text_supported = true;
    engine.committed_tail.buffer = "ab".to_string();
    engine.composition.preedit_suffix = PREEDIT_PROBE_SYMBOL.to_string();

    assert_eq!(engine.preedit_text_for_client(), ("".to_string(), 0));
}

#[test]
fn tail_buffer_stays_bounded() {
    // The contract is a scalar suffix, not a byte or grapheme limit. Keep the
    // oracle independent of both production trimmers and their constants.
    let expected_tail = |text: &str| -> String {
        text.chars()
            .rev()
            .take(160)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    };
    for pattern in ["abCDxy", "абвёжя", "😀🦀🚀", "aб😀e\u{301}"] {
        for len in [159, 160, 161, 177] {
            let text: String = pattern.chars().cycle().take(len).collect();
            let expected = expected_tail(&text);
            let mut trimmed = text.clone();
            trim_tail_buffer(&mut trimmed);
            assert_eq!(trimmed, expected, "helper: {pattern:?}/{len}");

            let mut appended = LayIbusEngine::new(
                "/test".to_string(),
                Arc::new(Mutex::new(Default::default())),
                true,
                true,
                LayConfig::default(),
            );
            for ch in text.chars() {
                appended.push_tail_char(ch);
            }
            assert_eq!(
                appended.committed_tail.buffer, expected,
                "ordinary append: {pattern:?}/{len}"
            );

            for closing_space in [false, true] {
                let mut committed = LayIbusEngine::new(
                    "/test".to_string(),
                    Arc::new(Mutex::new(Default::default())),
                    true,
                    true,
                    LayConfig::default(),
                );
                committed.committed_tail.buffer = "ctx old".to_string();
                committed.composition.buffer = "old".to_string();
                let word: String = pattern.chars().cycle().take(len - 4).collect();
                let commit = format!("{word}{}", if closing_space { " " } else { "" });
                let expected = expected_tail(&format!("ctx {commit}"));
                committed.sync_tail_after_composition_commit(&commit);
                assert_eq!(
                    committed.committed_tail.buffer, expected,
                    "composition commit: {pattern:?}/{len}/space={closing_space}"
                );
            }
        }
    }
}

#[test]
fn pending_refresh_shortens_the_retained_surface_without_accepting_it() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "ерка".to_string();
    engine.composition.preedit_candidates = vec!["ерка".to_string()];
    engine.composition.preedit_replacement_targets = vec![None];
    engine
        .composition
        .preedit_fast
        .remember_target(Some("проверка".to_string()));

    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};

    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);
    zbus::block_on(engine.begin_pending_precognition_refresh(&mut output, true))
        .expect("pending retained surface");

    assert!(
        engine.composition.preedit_visible,
        "visible surface must not blink"
    );
    assert_eq!(engine.composition.preedit_suffix, "ерка");
    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(engine.composition.preedit_replacement_targets.is_empty());
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some("проверка")
    );
    assert_eq!(
        engine.selected_precognition_suffix(),
        None,
        "the retained suffix is display-only until the worker installs it"
    );
    assert!(
        !engine.cycle_precognition_candidate(1),
        "candidate cycling cannot repopulate pending acceptance authority"
    );
    assert_eq!(builder.pending_preedit_update(), Some(("ерка", 0, 0)));
    assert_eq!(builder.preedit_calls(), ["update-visible"]);
    let proposal = builder.finish(false);
    assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
    assert_eq!(
        proposal.1.iter().map(|effect| effect.0).collect::<Vec<_>>(),
        [3],
        "pending refresh must emit one UpdatePreeditText and no hide/show frame"
    );
}

#[test]
fn pending_refresh_retains_divergent_surface_without_accepting_it() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.push_tail_char('п');
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "очему".to_string();
    engine.composition.preedit_candidates = vec!["очему".to_string()];
    engine.composition.preedit_replacement_targets = vec![None];
    engine
        .composition
        .preedit_fast
        .remember_target(Some("почему".to_string()));
    engine.push_tail_char('у');
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        None,
        "the divergent printable must revoke old candidate identity before display refresh"
    );

    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);
    zbus::block_on(engine.begin_pending_precognition_refresh(&mut output, true))
        .expect("mismatched pending surface");

    assert!(
        engine.composition.preedit_visible,
        "the prior client frame must remain visible while current work is pending"
    );
    assert_eq!(engine.composition.preedit_suffix, "очему");
    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(engine.composition.preedit_replacement_targets.is_empty());
    assert!(engine.composition.preedit_display_only_pending);
    assert_eq!(engine.composition.preedit_fast.target_surface(), None);
    assert_eq!(
        engine.selected_precognition_suffix(),
        None,
        "the retained client frame must have no acceptance authority"
    );
    assert!(!engine.cycle_precognition_candidate(1));
    assert!(
        builder.preedit_calls().is_empty(),
        "divergent printable input must not emit clear, hide, update, or show while current work is pending"
    );
    assert!(builder.finish(false).1.is_empty());

    let proposals = vec![ImeCandidateProposal::new(
        "сть",
        1.0,
        lay::typing_cpu::ImeCandidateSource::L2Completion,
    )];
    let mut applied_builder = AtomicEffectBuilder::default();
    let mut applied_output = EngineOutput::atomic(&mut applied_builder);
    zbus::block_on(engine.apply_background_precognition(&mut applied_output, proposals))
        .expect("exact current result replaces retained client frame");

    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some("сть")
    );
    assert!(!engine.composition.preedit_display_only_pending);
    assert_eq!(
        applied_builder.pending_preedit_update(),
        Some(("сть", 0, 0))
    );
    assert_eq!(
        applied_builder.preedit_calls(),
        ["update-visible"],
        "the exact current candidate must replace the retained frame without another ShowPreeditText"
    );
}

// The adapter holds the other end of the private D-Bus connection.
fn terminal_shell_view_for_suffix(
    typed: &str,
) -> (
    LayIbusEngine,
    crate::context_admission::ContextAdmissionAdapter,
) {
    use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
    let path = "/test/terminal_cell";
    let (adapter, _grant, connection) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_cell",
        WordCompleteness::KnownStart,
        11,
    );
    let mut engine = LayIbusEngine::new(
        path.into(),
        Default::default(),
        true,
        true,
        LayConfig {
            layout_backend: "gnome".into(),
            ..LayConfig::default()
        },
    );
    engine.context_admission_required = false;
    assert!(engine.bind_focus_path());
    engine.set_client_capabilities(9);
    let receipt = "/ctx\u{1f}gnome-shell";
    engine.client_context.focus_receipt = Some(receipt.into());
    engine.client_context.cursor_cell_width = 10;
    assert!(engine.finish_terminal_focus_probe(Some(receipt), true));
    engine.client_context.gnome_wezterm_serial = Some(engine.client_context.focus_serial);
    assert!(engine.gnome_terminal_suffix_view());
    engine.shared.lock().unwrap().hint_view = Some(crate::hint_view::HintViewBus::new(connection));
    for ch in typed.chars() {
        engine.push_tail_char(ch);
    }
    (engine, adapter)
}

fn publish_test_hint(
    engine: &mut LayIbusEngine,
    output: &mut crate::output::TestEngineOutput,
    suffix: &str,
) {
    let candidate = ImeCandidateProposal::new(
        suffix,
        1.0,
        lay::typing_cpu::ImeCandidateSource::L2Completion,
    );
    zbus::block_on(
        engine.apply_background_precognition(&mut EngineOutput::test(output), vec![candidate]),
    )
    .unwrap();
}

#[test]
fn td387_unplaced_terminal_hint_is_not_a_tab_offer() {
    use crate::output::TestEngineOutput;
    for (typed, suffix) in [("при", "вет"), ("про", "верка")] {
        let (mut engine, _adapter) = terminal_shell_view_for_suffix(typed);
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        publish_test_hint(&mut engine, &mut output, suffix);
        let handled =
            zbus::block_on(engine.accept_completion(&mut EngineOutput::test(&mut output), true))
                .unwrap();
        assert!(
            !handled,
            "unseen Tab for {typed:?} committed {:?}",
            output.committed_texts
        );
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(engine.committed_tail.buffer, typed);
        engine.remember_hint_geometry(100, 40, 10, 22);
        zbus::block_on(engine.refresh_inline_hint_geometry()).unwrap();
        assert!(engine.departing_inline_offer().is_none());
        assert!(!engine.composition.auxiliary_visible);
        assert!(engine.selected_precognition_suffix().is_none());
    }
}

#[test]
fn td388_old_suffix_cannot_follow_an_unrelated_terminal_key() {
    use crate::output::TestEngineOutput;
    for (typed, first, next) in [("q", "wen", 'h'), ("при", "вет", 'з')] {
        let (mut engine, _adapter) = terminal_shell_view_for_suffix(typed);
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        engine.remember_hint_geometry(100, 40, 10, 22);
        publish_test_hint(&mut engine, &mut output, first);
        let previous = engine.departing_inline_offer().expect("visible offer");
        assert!(engine.composition.auxiliary_visible);
        engine.prepare_gnome_terminal_cell(next);
        engine.push_tail_char(next);
        engine.composition.preedit_fast.clear_target();
        zbus::block_on(
            engine.begin_pending_precognition_refresh(&mut EngineOutput::test(&mut output), true),
        )
        .unwrap();
        engine.remember_hint_geometry(110, 40, 10, 22);
        zbus::block_on(engine.refresh_inline_hint_geometry()).unwrap();
        assert_eq!(
            engine.departing_inline_offer(),
            Some(previous),
            "do not reattach the inert view to {typed}{next}, or blink before the result"
        );
        assert!(engine.selected_precognition_suffix().is_none());
        zbus::block_on(
            engine.apply_background_precognition(&mut EngineOutput::test(&mut output), vec![]),
        )
        .unwrap();
        assert!(engine.departing_inline_offer().is_none(), "{typed}{next}");
        assert!(!engine.composition.auxiliary_visible);
        assert!(engine.selected_precognition_suffix().is_none());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
    }
}

fn hint_cursor_event(
    engine: &mut LayIbusEngine,
    output: &mut crate::output::TestEngineOutput,
    [x, y, width, height]: [i32; 4],
) {
    use crate::window_interaction::{WindowFactEvent, WindowInteraction};
    zbus::block_on(WindowInteraction::observe_facts(
        engine,
        WindowFactEvent::CursorGeometry {
            x,
            y,
            width,
            height,
        },
        Some(&mut EngineOutput::test(output)),
    ))
    .expect("complete cursor notification");
}

#[test]
fn td651_plasma_cursor_leaves_pending_suffix_at_previous_geometry() {
    use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
    use crate::output::TestEngineOutput;
    use crate::protocol::KEY_TAB;

    // Run the placement-loss control without depending on the test host session.
    const CHILD: &str = "LAY_TEST_TD651_PLASMA";
    if std::env::var_os(CHILD).is_none() {
        let own = std::thread::current();
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", own.name().unwrap(), "--nocapture"])
            .env(CHILD, "1")
            .env("XDG_SESSION_TYPE", "wayland")
            .output()
            .unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }

    let path = "/test/plasma_entry_td651";
    let (_peer, _grant, connection) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_td651",
        WordCompleteness::KnownStart,
        11,
    );
    let fixture = || {
        let mut engine = LayIbusEngine::new(
            path.into(),
            Default::default(),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                text_backend: "ime".into(),
                nanda_precognition: true,
                ..LayConfig::default()
            },
        );
        engine.context_admission_required = false;
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(9);
        engine.shared.lock().unwrap().hint_view =
            Some(crate::hint_view::HintViewBus::new(connection.clone()));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for ch in "пр".chars() {
            engine.push_tail_char(ch);
        }
        hint_cursor_event(&mut engine, &mut output, [100, 40, 10, 22]);
        publish_test_hint(&mut engine, &mut output, "имер");
        (engine, output)
    };
    let snapshot = |engine: &LayIbusEngine| -> serde_json::Value {
        let state = engine.shared.lock().unwrap();
        serde_json::from_str(&state.hint_view.as_ref().unwrap().snapshot()).unwrap()
    };

    let observe_paint = |engine: &LayIbusEngine, frame: &serde_json::Value| {
        let mut state = engine.shared.lock().unwrap();
        state.hint_view.as_mut().unwrap().observe_display(
            frame["stream"].as_str().unwrap(),
            frame["owner"].as_str().unwrap(),
            frame["revision"].as_str().unwrap(),
            true,
        );
    };
    let press_tab = |engine: &mut LayIbusEngine, output: &mut TestEngineOutput| {
        zbus::block_on(engine.process_pressed_key(&mut EngineOutput::test(output), KEY_TAB, 0, 0))
            .unwrap()
    };

    let (mut engine, mut output) = fixture();
    let placed = snapshot(&engine);
    assert_eq!(placed["text"], "имер");
    assert_eq!(placed["rect"], serde_json::json!([100, 40, 10, 22]));

    hint_cursor_event(&mut engine, &mut output, [110, 40, 10, 22]);
    let previous = snapshot(&engine);
    let revision = engine.departing_inline_offer().expect("placed suffix");
    assert_eq!(previous["text"], placed["text"]);
    assert_ne!(previous["revision"], placed["revision"]);
    assert_eq!(previous["rect"], serde_json::json!([110, 40, 10, 22]));

    engine.push_tail_char('о');
    zbus::block_on(
        engine.begin_pending_precognition_refresh(&mut EngineOutput::test(&mut output), true),
    )
    .unwrap();
    assert!(engine.composition.preedit_display_only_pending);
    assert!(engine.selected_precognition_suffix().is_none());

    hint_cursor_event(&mut engine, &mut output, [120, 40, 10, 22]);
    assert_eq!(engine.current_hint_rect(), Some([120, 40, 10, 22]));
    assert_eq!(
        snapshot(&engine),
        previous,
        "new cursor must not republish the old suffix while the prefix is pending"
    );

    hint_cursor_event(&mut engine, &mut output, [0, 0, 0, 0]);
    assert!(engine.departing_inline_offer().is_none());
    assert!(!engine.composition.auxiliary_visible);
    let hidden = snapshot(&engine);
    assert_eq!(hidden["text"], "");
    assert!(hidden["rect"].is_null());
    hint_cursor_event(&mut engine, &mut output, [130, 40, 10, 22]);
    assert_eq!(snapshot(&engine), hidden);

    publish_test_hint(&mut engine, &mut output, "смотр");
    let current = snapshot(&engine);
    assert_eq!(current["text"], "смотр");
    assert_eq!(current["rect"], serde_json::json!([130, 40, 10, 22]));
    zbus::block_on(engine.withdraw_departed_inline_offer(Some(revision))).unwrap();
    assert_eq!(snapshot(&engine), current);
    assert_eq!(engine.committed_tail.buffer, "про");
    assert!(output.committed_texts.is_empty());
    assert!(output.surrounding_deletes.is_empty());

    for early_tab in [true, false] {
        let (mut engine, mut output) = fixture();
        let initial_revision = engine.departing_inline_offer().unwrap();
        engine.push_tail_char('и');
        zbus::block_on(
            engine.begin_pending_precognition_refresh(&mut EngineOutput::test(&mut output), true),
        )
        .unwrap();
        assert_eq!(
            engine.composition.preedit_fast.target_surface(),
            Some("пример")
        );
        assert!(engine.composition.preedit_display_only_pending);
        assert!(engine.selected_precognition_suffix().is_none());
        let waiting = snapshot(&engine);
        let waiting_revision = engine.departing_inline_offer().unwrap();
        assert_eq!(waiting_revision, initial_revision + 1);
        assert_eq!(waiting["text"], "мер");
        assert_eq!(waiting["rect"], serde_json::json!([100, 40, 10, 22]));

        let moved = [110, 40, 10, 22];
        hint_cursor_event(&mut engine, &mut output, moved);
        assert_eq!(engine.current_hint_rect(), Some(moved));
        assert_eq!(snapshot(&engine), waiting);
        observe_paint(&engine, &waiting);
        assert_eq!(engine.check_kde_hint_visibility(), Ok(()));

        if early_tab {
            assert!(engine
                .context_reset_rereceipt_visible_append_suffix()
                .is_none());
            assert!(!press_tab(&mut engine, &mut output));
            assert_eq!(engine.committed_tail.buffer, "при");
            assert!(output.committed_texts.is_empty());
            assert!(!engine.composition.preedit_display_only_pending);
            assert!(engine.departing_inline_offer().is_none());
        } else {
            zbus::block_on(engine.apply_background_precognition(
                &mut EngineOutput::test(&mut output),
                vec![display_candidate("клад"), display_candidate("мер")],
            ))
            .unwrap();
            assert!(!engine.composition.preedit_display_only_pending);
            assert_eq!(engine.composition.preedit_candidate_index, 1);
            assert_eq!(
                engine.composition.preedit_fast.target_surface(),
                Some("пример")
            );
            assert_eq!(
                engine.selected_precognition_suffix().as_deref(),
                Some("мер")
            );
            let current = snapshot(&engine);
            assert_eq!(current["text"], waiting["text"]);
            assert_eq!(current["rect"], serde_json::json!(moved));
            let fresh_revision = waiting_revision + 1;
            assert_eq!(engine.departing_inline_offer(), Some(fresh_revision));

            observe_paint(&engine, &waiting);
            assert_eq!(
                engine.check_kde_hint_visibility(),
                Err(Some(fresh_revision))
            );
            observe_paint(&engine, &current);
            assert_eq!(engine.check_kde_hint_visibility(), Ok(()));
            assert!(press_tab(&mut engine, &mut output));
            assert_eq!(output.committed_texts, ["мер "]);
            assert_eq!(engine.committed_tail.buffer, "пример ");
        }
        assert!(output.surrounding_deletes.is_empty());
    }
}

fn check_plasma_terminal_late_cell() {
    use crate::output::TestEngineOutput;
    use crate::precognition_worker::CANCEL_CALLS;

    for (prefix, letter, suffix) in [("пр", 'и', "шлось"), ("про", 'в', "ести")] {
        for event in [
            "current",
            "tab",
            "word",
            "epoch",
            "focus",
            "owner",
            "owner_epoch",
            "owner_focus",
        ] {
            let (mut engine, _adapter) = terminal_shell_view_for_suffix("");
            engine.config.layout_backend = "kde".into();
            engine.client_context.gnome_wezterm_serial = None;
            engine.client_context.cursor_cell_width = 8;
            let mut output = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let mut x = 68;
            engine.remember_hint_geometry(x, 141, 8, 15);
            for ch in prefix.chars() {
                engine.observe_kde_native_terminal_input_mode(ch);
                engine.push_tail_char(ch);
                x += 8;
                engine.remember_hint_geometry(x, 141, 8, 15);
            }
            // A matching target was visible at the previous insertion point.
            publish_test_hint(&mut engine, &mut output, &format!("{letter}{suffix}"));
            assert!(engine.departing_inline_offer().is_some());
            assert!(engine.composition.preedit_fast.target_surface().is_some());

            engine.observe_kde_native_terminal_input_mode(letter);
            engine.push_tail_char(letter);
            let frame = engine
                .capture_input_frame_identity()
                .expect("terminal word");
            zbus::block_on(
                engine.refresh_precognition_after_visible_input_with_background(
                    &mut EngineOutput::test(&mut output),
                    Some(frame.clone()),
                    true,
                ),
            )
            .unwrap();
            assert_eq!(
                engine.composition.pending_display_frame.as_ref(),
                Some(&frame)
            );
            assert!(engine.composition.preedit_display_only_pending);
            assert!(engine.departing_inline_offer().is_none());
            assert!(engine.selected_precognition_suffix().is_none());
            assert!(engine.composition.preedit_fast.target_surface().is_none());
            hint_cursor_event(&mut engine, &mut output, [x, 141, 8, 15]);
            assert_eq!(
                engine.composition.pending_display_frame.as_ref(),
                Some(&frame)
            );
            assert!(engine.departing_inline_offer().is_none());
            let snapshot = |e: &LayIbusEngine| {
                e.shared
                    .lock()
                    .unwrap()
                    .hint_view
                    .as_ref()
                    .unwrap()
                    .snapshot()
            };
            let mut successor = None;
            match event {
                "tab" => assert!(!zbus::block_on(
                    engine.accept_completion(&mut EngineOutput::test(&mut output), true)
                )
                .unwrap()),
                "word" => engine.committed_tail.buffer = "другое".into(),
                "epoch" => engine.committed_tail.epoch += 1,
                "focus" => engine.client_context.focus_serial += 1,
                "owner" | "owner_epoch" | "owner_focus" => {
                    if event == "owner_epoch" {
                        engine.committed_tail.epoch += 1;
                    } else if event == "owner_focus" {
                        engine.client_context.focus_serial += 1;
                    }
                    let mut other = LayIbusEngine::new(
                        "/test/other".into(),
                        engine.shared.clone(),
                        true,
                        true,
                        engine.config.clone(),
                    );
                    other.context_admission_required = false;
                    other.shared.lock().unwrap().active_path = Some(other.path.clone());
                    other.set_client_capabilities(9);
                    other.committed_tail.buffer = "пол".into();
                    other.remember_hint_geometry(280, 180, 0, 20);
                    publish_test_hint(&mut other, &mut output, "е");
                    assert!(other.departing_inline_offer().is_some());
                    successor = Some((snapshot(&other), other.departing_inline_offer(), other));
                }
                _ => {}
            }
            let cancellations = CANCEL_CALLS.get();
            let cell = [x + 8, 141, 8, 15];
            hint_cursor_event(&mut engine, &mut output, cell);
            assert!(
                engine.composition.pending_display_frame.is_none(),
                "{event}"
            );
            if event == "current" {
                assert!(engine.precognition_identity_matches(&frame));
                assert_eq!(engine.current_hint_rect(), Some(cell));
                // No worker connection in TestEngineOutput. Inject its result
                // only for the exact still-current frame, as in TD-387.
                publish_test_hint(&mut engine, &mut output, suffix);
                assert!(engine.departing_inline_offer().is_some());
                assert_eq!(
                    engine.selected_precognition_suffix().as_deref(),
                    Some(suffix)
                );
                let packet: serde_json::Value = serde_json::from_str(&snapshot(&engine)).unwrap();
                assert_eq!(packet["rect"], serde_json::json!(cell));
                assert_eq!(packet["text"], suffix);
            } else {
                assert!(engine.departing_inline_offer().is_none(), "{event}");
                assert!(engine.selected_precognition_suffix().is_none(), "{event}");
            }
            if let Some((before, revision, other)) = successor {
                assert_eq!(
                    CANCEL_CALLS.get(),
                    cancellations,
                    "late cancellation: {event}"
                );
                assert_eq!(snapshot(&other), before);
                assert_eq!(other.departing_inline_offer(), revision);
            }
            assert!(output.committed_texts.is_empty());
            assert!(output.surrounding_deletes.is_empty());
        }
    }
}

fn check_plasma_hint_placement(withdraw: bool) {
    use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
    use crate::output::TestEngineOutput;
    if std::env::var_os("LAY_TEST_HINT_PLASMA_WAYLAND").is_none() {
        let own = std::thread::current();
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", own.name().unwrap(), "--nocapture"])
            .env("LAY_TEST_HINT_PLASMA_WAYLAND", "1")
            .env("XDG_SESSION_TYPE", "wayland")
            .output()
            .unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }
    if !withdraw {
        check_plasma_terminal_late_cell();
    }
    for (typed, suffix, letter) in [
        ("при", "вет", true),
        ("при", "вет", false),
        ("про", "верка", false),
    ] {
        let path = "/test/plasma_entry";
        let (_peer, _grant, connection) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_placement",
            WordCompleteness::KnownStart,
            11,
        );
        let mut engine = LayIbusEngine::new(
            path.into(),
            Default::default(),
            true,
            true,
            LayConfig {
                layout_backend: "kde".into(),
                ..LayConfig::default()
            },
        );
        engine.context_admission_required = false;
        assert!(engine.bind_focus_path());
        engine.set_client_capabilities(9);
        engine.shared.lock().unwrap().hint_view =
            Some(crate::hint_view::HintViewBus::new(connection));
        engine.committed_tail.buffer = typed.into();
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        let rect = [150, 70, 0, 20];
        if withdraw {
            hint_cursor_event(&mut engine, &mut output, rect);
        }
        publish_test_hint(&mut engine, &mut output, suffix);
        if withdraw {
            assert!(
                engine.departing_inline_offer().is_some(),
                "placed offer required"
            );
            hint_cursor_event(&mut engine, &mut output, [0, 0, 0, 0]);
        }
        let handled =
            zbus::block_on(engine.accept_completion(&mut EngineOutput::test(&mut output), true))
                .unwrap();
        assert!(
            !handled,
            "unseen {:?} accepted: {:?}",
            suffix, output.committed_texts
        );
        assert!(engine.departing_inline_offer().is_none());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(engine.committed_tail.buffer, typed);
        hint_cursor_event(&mut engine, &mut output, rect);
        assert!(
            engine.departing_inline_offer().is_none(),
            "geometry did not restore authority"
        );
        // A real rectangle and successful signal still do not mean the
        // standalone Qt surface actually painted this revision.
        publish_test_hint(&mut engine, &mut output, suffix);
        assert!(engine.departing_inline_offer().is_some());
        assert!(
            !zbus::block_on(engine.accept_completion(&mut EngineOutput::test(&mut output), true))
                .unwrap(),
            "a delivered frame without a renderer was accepted"
        );
        assert!(engine.departing_inline_offer().is_none());
        assert!(engine.selected_precognition_suffix().is_none());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(engine.committed_tail.buffer, typed);
        // A second Tab cannot consume the old suffix after auxiliary_visible
        // has been cleared. The next ordinary managed letter still commits.
        assert!(!engine.composition.auxiliary_visible);
        assert!(!zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut output), true)
        )
        .unwrap());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        if letter {
            zbus::block_on(engine.commit_managed_passthrough_char(
                &mut EngineOutput::test(&mut output),
                'я',
                44,
            ))
            .unwrap();
            assert_eq!(output.committed_texts, ["я"]);
            assert_eq!(engine.committed_tail.buffer, format!("{typed}я"));
            assert!(output.surrounding_deletes.is_empty());
            continue;
        }
        let receipt = |engine: &LayIbusEngine, mode: &str| {
            let mut state = engine.shared.lock().unwrap();
            let view = state.hint_view.as_mut().unwrap();
            let frame: serde_json::Value = serde_json::from_str(&view.snapshot()).unwrap();
            let stream = frame["stream"].as_str().unwrap();
            let owner = frame["owner"].as_str().unwrap();
            let rev = frame["revision"].as_str().unwrap();
            match mode {
                "stream" => view.observe_display(":1.999", owner, rev, true),
                "field" => view.observe_display(stream, "/test/b", rev, true),
                "revision" => view.observe_display(stream, owner, "0", true),
                "hide" | "lost" => {
                    view.observe_display(stream, owner, rev, true);
                    if mode == "hide" {
                        view.observe_display(stream, owner, rev, false);
                    } else {
                        view.display_owner_changed(true);
                        view.display_owner_changed(false);
                    }
                    view.observe_display(stream, owner, rev, true);
                }
                "current" => {
                    // First acquisition of the tray name is not a loss.
                    view.display_owner_changed(false);
                    view.observe_display(stream, owner, rev, true);
                    view.observe_display(stream, owner, "0", false);
                    view.observe_display(":1.999", owner, rev, false);
                    view.observe_display(stream, "/test/b", rev, false);
                }
                _ => panic!("unexpected receipt"),
            }
        };
        for mode in ["stream", "field", "revision", "hide", "lost"] {
            publish_test_hint(&mut engine, &mut output, suffix);
            assert!(engine.departing_inline_offer().is_some(), "{mode}");
            receipt(&engine, mode);
            for _ in 0..2 {
                assert!(
                    !zbus::block_on(
                        engine.accept_completion(&mut EngineOutput::test(&mut output), true)
                    )
                    .unwrap(),
                    "{mode}"
                );
            }
            assert!(engine.departing_inline_offer().is_none(), "{mode}");
            assert!(engine.selected_precognition_suffix().is_none(), "{mode}");
            assert!(output.committed_texts.is_empty(), "{mode}");
            assert!(output.surrounding_deletes.is_empty(), "{mode}");
            assert_eq!(engine.committed_tail.buffer, typed, "{mode}");
        }
        publish_test_hint(&mut engine, &mut output, suffix);
        let departing = engine.departing_inline_offer();
        assert!(departing.is_some());
        receipt(&engine, "current");
        engine.shared.lock().unwrap().active_path = Some("/test/b".into());
        assert!(!zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut output), true)
        )
        .unwrap());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(engine.departing_inline_offer(), departing);
        engine.shared.lock().unwrap().active_path = Some(path.into());
        zbus::block_on(engine.withdraw_departed_inline_offer(departing)).unwrap();
        publish_test_hint(&mut engine, &mut output, suffix);
        assert!(engine.departing_inline_offer().is_some());
        receipt(&engine, "current");
        assert!(zbus::block_on(
            engine.accept_completion(&mut EngineOutput::test(&mut output), true)
        )
        .unwrap());
        assert_eq!(output.committed_texts, [format!("{suffix} ")]);
    }
}

#[test]
fn td390_plasma_wayland_unplaced_hint_is_not_selectable() {
    check_plasma_hint_placement(false);
}

#[test]
fn td390_plasma_wayland_withdrawn_placement_requires_a_fresh_offer() {
    check_plasma_hint_placement(true);
}

#[test]
fn td387_a_withdrawn_terminal_cell_cannot_be_accepted_or_restored() {
    use crate::output::TestEngineOutput;
    for lost in [[0, 0, 0, 0], [100, 40, 0, 22], [100, 40, 10, 0]] {
        for tab_after_recovery in [false, true] {
            let (mut engine, _adapter) = terminal_shell_view_for_suffix("при");
            let mut output = TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            let cell = [100, 40, 10, 22];
            hint_cursor_event(&mut engine, &mut output, cell);
            publish_test_hint(&mut engine, &mut output, "вет");
            assert!(engine.departing_inline_offer().is_some());
            hint_cursor_event(&mut engine, &mut output, lost);
            assert_eq!(engine.client_context.cursor_cell_width, lost[2]);
            if tab_after_recovery {
                hint_cursor_event(&mut engine, &mut output, cell);
            }
            assert!(
                !zbus::block_on(
                    engine.accept_completion(&mut EngineOutput::test(&mut output), true)
                )
                .unwrap(),
                "accepted after {lost:?}, recovered={tab_after_recovery}, wrote {:?}",
                output.committed_texts
            );
            assert!(engine.departing_inline_offer().is_none());
            assert!(!engine.composition.auxiliary_visible);
            assert!(engine.selected_precognition_suffix().is_none());
            assert!(output.committed_texts.is_empty());
            assert!(output.surrounding_deletes.is_empty());
            assert_eq!(engine.committed_tail.buffer, "при");
        }
    }
}

#[test]
fn td389_only_a_current_terminal_position_can_release_the_latest_pending_frame() {
    use crate::output::TestEngineOutput;
    for partial in [true, false] {
        let (mut engine, _adapter) = terminal_shell_view_for_suffix("п");
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        hint_cursor_event(&mut engine, &mut output, [100, 40, 10, 22]);
        for ch in ['р', 'и'] {
            engine.prepare_gnome_terminal_cell(ch);
            engine.push_tail_char(ch);
            let frame = engine.capture_input_frame_identity().expect("live prefix");
            zbus::block_on(
                engine.refresh_precognition_after_visible_input_with_background(
                    &mut EngineOutput::test(&mut output),
                    Some(frame.clone()),
                    true,
                ),
            )
            .unwrap();
            assert_eq!(engine.composition.pending_display_frame, Some(frame));
        }
        let current = engine.capture_input_frame_identity().unwrap();
        if partial {
            hint_cursor_event(&mut engine, &mut output, [110, 40, 10, 22]);
            assert_eq!(
                engine.composition.pending_display_frame,
                Some(current),
                "cursor of пр cannot display the frame for при"
            );
            assert!(engine.selected_precognition_suffix().is_none());
        }
        hint_cursor_event(&mut engine, &mut output, [120, 40, 10, 22]);
        assert!(engine.composition.pending_display_frame.is_none());
        publish_test_hint(&mut engine, &mut output, "вет");
        assert_eq!(
            engine.selected_precognition_suffix().as_deref(),
            Some("вет")
        );
        assert!(engine.departing_inline_offer().is_some());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
    }
}

#[test]
fn td387_terminal_display_wait_ends_on_tab_or_current_cursor() {
    use crate::output::TestEngineOutput;
    for early_tab in [true, false] {
        let (mut engine, _adapter) = terminal_shell_view_for_suffix("при");
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        let frame = engine.capture_input_frame_identity().expect("live prefix");
        zbus::block_on(
            engine.refresh_precognition_after_visible_input_with_background(
                &mut EngineOutput::test(&mut output),
                Some(frame.clone()),
                true,
            ),
        )
        .unwrap();
        zbus::block_on(engine.flush_dirty_preedit(&mut EngineOutput::test(&mut output))).unwrap();
        assert_eq!(engine.composition.pending_display_frame, Some(frame));
        assert!(engine.composition.preedit_display_only_pending);
        assert!(engine.departing_inline_offer().is_none());
        if early_tab {
            assert!(!zbus::block_on(
                engine.accept_completion(&mut EngineOutput::test(&mut output), true,)
            )
            .unwrap());
        }
        engine.remember_hint_geometry(100, 40, 10, 22);
        zbus::block_on(engine.flush_dirty_preedit(&mut EngineOutput::test(&mut output))).unwrap();
        assert!(engine.composition.pending_display_frame.is_none());
        if early_tab {
            assert!(engine.departing_inline_offer().is_none());
            assert!(engine.selected_precognition_suffix().is_none());
        } else {
            // Isolated output has no worker. Exercise the same current publication
            // deterministically, independently of the test host's dictionary.
            publish_test_hint(&mut engine, &mut output, "вет");
            assert!(engine.departing_inline_offer().is_some());
            assert_eq!(
                engine.selected_precognition_suffix().as_deref(),
                Some("вет")
            );
        }
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
    }
}

#[test]
fn terminal_cursor_ack_wait_publishes_the_shortened_surface_first() {
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};

    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::clone(&shared),
        true,
        true,
        LayConfig::default(),
    );
    shared.lock().expect("shared state").active_path = Some("/test".to_string());
    engine.client_context.surrounding_text_supported = false;
    engine.client_context.cursor_cell_width = 1;
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "верка".to_string();
    engine.composition.preedit_candidates = vec!["верка".to_string()];
    engine
        .composition
        .preedit_fast
        .remember_target(Some("проверка".to_string()));
    let frame = engine.capture_input_frame_identity();

    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);
    zbus::block_on(
        engine.refresh_precognition_after_visible_input_with_background(
            &mut output,
            frame.clone(),
            true,
        ),
    )
    .expect("terminal pending refresh");

    assert_eq!(builder.pending_preedit_update(), Some(("ерка", 0, 0)));
    assert_eq!(builder.preedit_calls(), ["update-visible"]);
    assert_eq!(builder.finish(false).0, PROPOSAL_FRAME_READY);
    assert!(engine.composition.preedit_dirty);
    assert_eq!(engine.composition.pending_display_frame, frame);
    assert!(engine.composition.preedit_candidates.is_empty());
    assert_eq!(engine.selected_precognition_suffix(), None);
}

#[test]
fn stale_layout_frame_cannot_publish_a_retained_surface() {
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};

    let shared = Arc::new(Mutex::new(Default::default()));
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::clone(&shared),
        true,
        true,
        LayConfig::default(),
    );
    shared.lock().expect("shared state").active_path = Some("/test".to_string());
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "верка".to_string();
    engine.composition.preedit_candidates = vec!["верка".to_string()];
    engine
        .composition
        .preedit_fast
        .remember_target(Some("проверка".to_string()));
    let frame = engine
        .capture_input_frame_identity()
        .expect("current frame");
    engine.layout_gesture.layout_generation =
        engine.layout_gesture.layout_generation.wrapping_add(1);

    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);
    zbus::block_on(
        engine.refresh_precognition_after_visible_input_with_background(
            &mut output,
            Some(frame),
            true,
        ),
    )
    .expect("stale frame refusal");

    assert!(!engine.composition.preedit_visible);
    assert!(!engine.composition.preedit_display_only_pending);
    assert_eq!(
        builder.preedit_calls(),
        ["update-hidden", "hide"],
        "a stale layout frame must clear without a preceding visible update"
    );
    assert_eq!(builder.finish(false).0, PROPOSAL_FRAME_READY);
}

#[test]
fn atomic_output_refresh_materializes_candidates_before_publication() {
    lay::nanda_wave::warm_up_l2_for_ime();
    for (prefix, present) in [("провер", true), ("пров", false)] {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::clone(&shared),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: true,
                correction_safety: "experimental".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in prefix.chars() {
            engine.push_tail_char(ch);
        }
        // Preserve the choice across a refresh. A remembered surface cannot
        // manufacture a candidate. The producer must supply the actual suffix
        // in this frame, without relying on usage learned by an earlier test.
        engine
            .composition
            .preedit_fast
            .remember_target(Some("проверка".into()));
        assert!(engine.composition.preedit_candidates.is_empty());
        assert!(engine.composition.preedit_suffix.is_empty());
        shared.lock().expect("shared state").active_path = Some("/test".to_string());
        let frame = engine.capture_input_frame_identity();

        use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};
        let mut builder = AtomicEffectBuilder::default();
        let mut output = EngineOutput::atomic(&mut builder);
        zbus::block_on(
            engine.refresh_precognition_after_visible_input_with_background(
                &mut output,
                frame,
                false,
            ),
        )
        .expect("atomic synchronous refresh");

        let candidates = &engine.composition.preedit_candidates;
        let first = candidates.first().expect("admitted current completion");
        let remembered = "проверка".strip_prefix(prefix).unwrap();
        let retained = candidates.iter().position(|s| s == remembered);
        if present {
            assert!(retained.is_some_and(|index| index > 0), "{candidates:?}");
        } else {
            assert_eq!(retained, None, "{candidates:?}");
        }
        let expected = if present { remembered } else { first.as_str() };
        assert_eq!(
            engine.composition.preedit_candidate_index,
            retained.unwrap_or(0)
        );
        assert_eq!(
            engine.selected_precognition_suffix().as_deref(),
            Some(expected)
        );
        assert_eq!(builder.pending_preedit_update(), Some((expected, 0, 0)));
        assert_eq!(builder.finish(false).0, PROPOSAL_FRAME_READY);
    }
}

#[test]
fn atomic_first_word_publishes_the_first_readout_and_tab_appends_it() {
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};
    use crate::protocol::KEY_TAB;
    use std::time::Duration;
    use zbus::Variant as Value;

    // A new engine alone still shares the process readout cache and usage priors.
    const CHILD: &str = "LAY_TEST_ATOMIC_FIRST_WORD";
    if std::env::var_os(CHILD).is_none() {
        use std::os::unix::fs::DirBuilderExt;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("lay-first-word-{}-{stamp}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        // The first publication can load the on-disk configuration in the child.
        std::fs::write(
            dir.join("LAY_CONFIG_PATH"),
            br#"{"text_backend":"ime","layout_backend":"gnome","nanda_precognition":true}"#,
        )
        .unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1");
        for key in [
            "LAY_CONFIG_PATH",
            "LAY_NANDA_WORD_USAGE_EVENTS",
            "LAY_NANDA_WORD_USAGE_COUNTS",
            "LAY_NANDA_WORD_USAGE_FEEDBACK_COUNTS",
            "LAY_NANDA_USAGE_PRIOR",
            "LAY_L4_CROSS_SCENE_MEMORY",
            "LAY_L4_CROSS_SCENE_INBOX",
        ] {
            child.env(key, dir.join(key));
        }
        let result = child.output();
        std::fs::remove_dir_all(dir).unwrap();
        let run = result.unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }

    let config = LayConfig {
        text_backend: "ime".into(),
        layout_backend: "gnome".into(),
        nanda_precognition: true,
        ..LayConfig::default()
    };
    TypingCpu::warm_word_prediction(&config);
    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        config,
    );
    engine.bind_focus_path();
    let prefix = "пров";
    for ch in prefix.chars() {
        engine.push_tail_char(ch);
    }
    let input = engine.precognition_input().unwrap();
    assert_eq!(input.partial, prefix);
    assert!(input.active_composition && input.context_prefix.is_empty());
    assert!(input.declined_target_surfaces.is_empty());
    assert!(engine.composition.preedit_fast.target_surface().is_none());
    assert!(engine
        .composition
        .preedit_fast
        .observed_prediction_target()
        .is_none());
    assert!(engine.composition.preedit_candidates.is_empty());
    let request = word_completion_request(&input).unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    while !request.prediction_ready() {
        assert!(Instant::now() < until, "prediction initialization timeout");
        std::thread::sleep(Duration::from_millis(2));
    }

    // Only the Atomic refresh may populate this entry. Read its order afterwards.
    let frame = engine.capture_input_frame_identity().expect("fresh frame");
    let mut offer = AtomicEffectBuilder::default();
    TypingCpu::clear_last_live_completion_timing();
    zbus::block_on(
        engine.refresh_precognition_after_visible_input_with_background(
            &mut EngineOutput::atomic(&mut offer),
            Some(frame),
            false,
        ),
    )
    .unwrap();
    let initial = TypingCpu::last_live_completion_timing();
    assert!(initial.recorded && !initial.cache_hit, "{initial:?}");
    let readout = TypingCpu::live_completion_readout_for_scene(request, input.scene);
    assert!(readout.timing.cache_hit, "missing original readout");
    let first = readout
        .candidates
        .first()
        .expect("positive completion control");
    assert!(!first.replacement && !first.suffix.is_empty());
    assert!(first.suffix.chars().count() <= input.max_suffix_chars);
    assert_eq!(first.surface, format!("{prefix}{}", first.suffix));
    assert!(lay::russian_lexicon::is_known_russian_word_or_form(
        &first.surface
    ));
    assert_eq!(engine.committed_tail.buffer, prefix);
    assert!(engine.composition.buffer.is_empty());
    assert!(engine.composition.preedit_visible);
    assert_eq!(engine.composition.preedit_candidate_index, 0);
    assert_eq!(
        engine.selected_precognition_suffix().as_ref(),
        Some(&first.suffix)
    );
    let published = offer.finish(false);
    assert_eq!(published.0, PROPOSAL_FRAME_READY);
    let [(3, payload)] = published.1.as_slice() else {
        panic!("expected only UpdatePreeditText, got {published:?}");
    };
    let Value::Structure(update) = &**payload else {
        panic!("invalid preedit structure");
    };
    let [Value::Str(shown), Value::U32(0), Value::U32(0), Value::U32(PREEDIT_MODE_CLEAR)] =
        update.fields()
    else {
        panic!("invalid preedit fields: {update:?}");
    };
    assert_eq!(shown.as_str(), first.suffix);

    assert!(lay::config::runtime_usage_learning_enabled());
    assert!(TypingCpu::learning_target_is_attested(&first.surface));
    let weight =
        || lay::nanda_wave::cached_usage_prior_snapshot().accepted_word_count(&first.surface);
    assert_eq!(weight(), 0);
    let mut tab = AtomicEffectBuilder::default();
    let handled = zbus::block_on(engine.process_pressed_key(
        &mut EngineOutput::atomic(&mut tab),
        KEY_TAB,
        0,
        0,
    ))
    .unwrap();
    assert!(handled);
    let accepted = tab.finish(handled);
    assert_eq!(accepted.0, PROPOSAL_FRAME_READY);
    let [(1, text), (4, _)] = accepted.1.as_slice() else {
        panic!("expected CommitText and HidePreeditText, got {accepted:?}");
    };
    let committed = String::try_from(text.clone()).unwrap();
    assert_eq!(committed, format!("{} ", shown.as_str()));
    assert_eq!(engine.committed_tail.buffer, format!("{} ", first.surface));
    assert!(!engine.composition.preedit_visible);
    assert!(engine.selected_precognition_suffix().is_none());

    // Tab sends the suffix and its separator together. Only the next stable
    // input may confirm the acceptance, once, for the form actually shown.
    assert!(engine.committed_tail.pending_completion_learning.is_some());
    assert_eq!(weight(), 0);
    let mut next = AtomicEffectBuilder::default();
    let handled = zbus::block_on(engine.process_pressed_key(
        &mut EngineOutput::atomic(&mut next),
        'a' as u32,
        0,
        0,
    ))
    .unwrap();
    assert!(handled);
    assert_eq!(next.finish(handled).0, PROPOSAL_FRAME_READY);
    assert_eq!(engine.committed_tail.buffer, format!("{} a", first.surface));
    assert!(engine.committed_tail.pending_completion_learning.is_none());
    assert_eq!(weight(), 5);
}

#[test]
fn pending_tab_and_cursor_arrow_retire_the_display_without_accepting_it() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};
    use crate::protocol::{KEY_LEFT, KEY_RIGHT, KEY_TAB};

    for keyval in [KEY_TAB, KEY_LEFT, KEY_RIGHT] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        );
        engine.committed_tail.buffer = "пров".to_string();
        engine.composition.preedit_visible = true;
        engine.composition.preedit_suffix = "ерка".to_string();
        engine.composition.preedit_display_only_pending = true;
        engine.composition.preedit_dirty = true;
        engine.composition.pending_display_frame = engine.capture_input_frame_identity();

        let mut builder = AtomicEffectBuilder::default();
        let handled = {
            let mut output = EngineOutput::atomic(&mut builder);
            zbus::block_on(engine.process_pressed_key(&mut output, keyval, 0, 0))
                .expect("pending candidate key")
        };

        assert!(!handled);
        assert!(!engine.composition.preedit_visible);
        assert!(!engine.composition.preedit_display_only_pending);
        assert!(!engine.composition.preedit_dirty);
        assert!(engine.composition.pending_display_frame.is_none());
        assert_eq!(builder.preedit_calls(), ["update-hidden", "hide"]);

        let mut cursor_builder = AtomicEffectBuilder::default();
        let mut cursor_output = EngineOutput::atomic(&mut cursor_builder);
        zbus::block_on(engine.flush_dirty_preedit(&mut cursor_output))
            .expect("retired cursor acknowledgement");
        assert!(cursor_builder.preedit_calls().is_empty());
    }
}

#[test]
fn pending_candidate_arrows_refresh_the_current_list_before_cycling() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};
    use crate::protocol::{KEY_DOWN, KEY_UP};

    lay::nanda_wave::warm_up_l2_for_ime();
    for keyval in [KEY_DOWN, KEY_UP] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: true,
                correction_safety: "experimental".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in "вариан".chars() {
            engine.push_tail_char(ch);
        }
        engine.refresh_precognition_candidates();
        assert!(
            engine.composition.preedit_candidates.len() >= 2,
            "test prefix must expose multiple candidates: {:?}",
            engine.composition.preedit_candidates
        );
        engine.composition.preedit_visible = true;
        engine.composition.preedit_suffix = engine
            .selected_precognition_suffix()
            .expect("initial candidate");

        let mut pending_builder = AtomicEffectBuilder::default();
        let mut pending_output = EngineOutput::atomic(&mut pending_builder);
        zbus::block_on(engine.begin_pending_precognition_refresh(&mut pending_output, true))
            .expect("pending display");
        assert!(engine.composition.preedit_display_only_pending);
        assert!(engine.composition.preedit_candidates.is_empty());

        let mut builder = AtomicEffectBuilder::default();
        let handled = {
            let mut output = EngineOutput::atomic(&mut builder);
            zbus::block_on(engine.process_pressed_key(&mut output, keyval, 0, 0))
                .expect("pending candidate arrow")
        };

        assert!(handled, "candidate arrow must not escape to the client");
        assert!(!engine.composition.preedit_display_only_pending);
        assert!(engine.composition.preedit_candidates.len() >= 2);
        assert_ne!(engine.composition.preedit_candidate_index, 0);
        assert_eq!(builder.preedit_calls(), ["update-visible"]);
    }
}

#[test]
fn prediction_owns_no_extension_after_the_caret_moves_into_the_prefix() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::protocol::{KEY_LEFT, KEY_TAB};
    use lay::typing_cpu::TypingCpu;

    // Real model and ordinary key handler for two editable owned prefixes.
    assert!(TypingCpu::warm_l2_for_ime());
    for prefix in ["дел", "про"] {
        let config = LayConfig {
            text_backend: "ime".into(),
            nanda_precognition: true,
            ..LayConfig::default()
        };
        TypingCpu::warm_word_prediction(&config);
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            config,
        );
        for letter in prefix.chars() {
            engine.push_tail_char(letter);
        }
        engine.composition.buffer = prefix.into();
        engine.composition.cursor = prefix.chars().count();
        let initial = engine.precognition_input().unwrap();
        let request = word_completion_request(&initial).unwrap();
        let until = Instant::now() + std::time::Duration::from_secs(30);
        while !request.prediction_ready() {
            assert!(Instant::now() < until, "prediction initialization timeout");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut effects = TestEngineOutput::default();
        let mut output = EngineOutput::test(&mut effects);
        zbus::block_on(engine.update_composition_preedit(&mut output)).unwrap();
        assert!(engine.context_word_is_known());
        assert!(
            !engine.composition.preedit_suffix.is_empty(),
            "positive control {prefix:?}"
        );
        assert!(zbus::block_on(engine.process_pressed_key(&mut output, KEY_LEFT, 0, 0)).unwrap());
        assert_eq!(engine.composition.cursor, prefix.chars().count() - 1);
        assert!(engine.composition.preedit_suffix.is_empty());
        let _ = zbus::block_on(engine.process_pressed_key(&mut output, KEY_TAB, 0, 0)).unwrap();
        assert!(
            effects.committed_texts.iter().all(|word| word == prefix),
            "invisible suffix entered the field in {prefix:?}: {:?}",
            effects.committed_texts
        );
        assert!(effects.surrounding_deletes.is_empty());
    }
}

fn changed_prediction_policy(saved: &LayConfig) -> LayConfig {
    let mut previous = saved.clone();
    previous.correction_safety =
        if saved.active_correction_safety() == lay::config::CorrectionSafety::Experimental {
            "normal".into()
        } else {
            "experimental".into()
        };
    previous
}

#[test]
fn prediction_profile_change_retires_selection_on_repeated_focus() {
    use crate::window_interaction::WindowInteraction;
    // The clean profile and the repeated focus have the very same owner.
    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    let saved = LayConfig::load();
    let other = changed_prediction_policy(&saved);
    engine.composition.buffer = "дел".into();
    engine.committed_tail.buffer = "дел".into();
    engine.composition.cursor = 3;
    engine.composition.preedit_candidates = vec!["ать".into(), "аем".into()];
    engine.composition.preedit_candidate_index = 1;
    engine.composition.preedit_suffix = "аем".into();
    engine.composition.preedit_visible = true;
    engine.config = saved.clone();
    assert!(!WindowInteraction::finish_focus_in(&mut engine, false));
    assert_eq!(
        engine.selected_precognition_suffix().as_deref(),
        Some("аем")
    );
    engine.config = other;
    assert!(WindowInteraction::finish_focus_in(&mut engine, false));
    assert_eq!(
        engine.config.active_correction_safety(),
        saved.active_correction_safety()
    );
    assert!(engine.selected_precognition_suffix().is_none());
    assert!(engine.composition.preedit_suffix.is_empty());
    assert_eq!(engine.composition.buffer, "дел");
    assert_eq!(engine.committed_tail.buffer, "дел");
    assert_eq!(engine.composition.cursor, 3);

    engine.composition.buffer = "hel".into();
    engine.committed_tail.buffer = "hel".into();
    engine.composition.preedit_candidates = vec!["lo".into()];
    engine.composition.preedit_suffix = "lo".into();
    // No material change to the profile for the ASCII control.
    engine.config = saved;
    assert!(!WindowInteraction::finish_focus_in(&mut engine, false));
    assert_eq!(engine.selected_precognition_suffix().as_deref(), Some("lo"));
}

#[test]
fn pending_active_composition_keeps_its_buffer_visible_and_editable() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};
    use crate::protocol::{KEY_LEFT, KEY_TAB};

    let mut tab_engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    tab_engine.composition.buffer = "пров".to_string();
    tab_engine.composition.cursor = 4;
    tab_engine.composition.preedit_visible = true;
    tab_engine.composition.preedit_suffix = "ерка".to_string();
    tab_engine.composition.preedit_display_only_pending = true;

    let mut tab_builder = AtomicEffectBuilder::default();
    let tab_handled = {
        let mut output = EngineOutput::atomic(&mut tab_builder);
        zbus::block_on(tab_engine.process_pressed_key(&mut output, KEY_TAB, 0, 0))
            .expect("pending composition Tab")
    };

    assert!(!tab_handled);
    assert_eq!(tab_engine.composition.buffer, "пров");
    assert_eq!(tab_engine.composition.cursor, 4);
    assert!(tab_engine.composition.preedit_visible);
    assert!(!tab_engine.composition.preedit_display_only_pending);
    assert_eq!(tab_engine.selected_precognition_suffix(), None);
    assert_eq!(tab_builder.pending_preedit_update(), Some(("пров", 4, 0)));
    assert!(!tab_builder.preedit_calls().contains(&"hide"));

    let mut cursor_engine = tab_engine;
    cursor_engine.composition.preedit_display_only_pending = true;
    cursor_engine.composition.preedit_suffix = "ерка".to_string();
    let mut cursor_builder = AtomicEffectBuilder::default();
    let cursor_handled = {
        let mut output = EngineOutput::atomic(&mut cursor_builder);
        zbus::block_on(cursor_engine.process_pressed_key(&mut output, KEY_LEFT, 0, 0))
            .expect("pending composition cursor move")
    };

    assert!(cursor_handled);
    assert_eq!(cursor_engine.composition.buffer, "пров");
    assert_eq!(cursor_engine.composition.cursor, 3);
    assert!(cursor_engine.composition.preedit_visible);
    assert!(!cursor_engine.composition.preedit_display_only_pending);
    assert!(!cursor_builder.preedit_calls().contains(&"hide"));
}

#[test]
fn pending_alt_gesture_retires_before_release_and_cannot_accept() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};
    use crate::protocol::{KEY_ISO_LEVEL3_SHIFT, KEY_LEFT_ALT, KEY_RIGHT_ALT, RELEASE_MASK};

    for keyval in [KEY_LEFT_ALT, KEY_RIGHT_ALT, KEY_ISO_LEVEL3_SHIFT] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        );
        for ch in "пров".chars() {
            engine.push_tail_char(ch);
        }
        engine.composition.preedit_visible = true;
        engine.composition.preedit_suffix = "ерка".to_string();
        engine.composition.preedit_display_only_pending = true;
        engine
            .composition
            .preedit_fast
            .remember_target(Some("проверка".to_string()));

        let mut builder = AtomicEffectBuilder::default();
        let press = {
            let mut output = EngineOutput::atomic(&mut builder);
            zbus::block_on(engine.process_key_event_with_output(&mut output, keyval, 64, 0))
                .expect("pending Alt press")
        };
        let release = {
            let mut output = EngineOutput::atomic(&mut builder);
            zbus::block_on(engine.process_key_event_with_output(
                &mut output,
                keyval,
                64,
                RELEASE_MASK,
            ))
            .expect("pending Alt release")
        };

        assert!(!press);
        assert!(!release);
        assert!(engine.composition.preedit_candidates.is_empty());
        assert_eq!(engine.selected_precognition_suffix(), None);
        assert_eq!(builder.preedit_calls(), ["update-hidden", "hide"]);
    }
}

#[test]
fn background_candidates_remain_unauthorized_when_publication_fails() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    for ch in "пров".chars() {
        engine.push_tail_char(ch);
    }
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "ерка".to_string();
    engine.composition.preedit_display_only_pending = true;

    let proposals = vec![ImeCandidateProposal::new(
        "ерка",
        1.0,
        lay::typing_cpu::ImeCandidateSource::L2Completion,
    )];
    let mut builder = AtomicEffectBuilder::default();
    builder.fail_preedit_publication();
    let mut output = EngineOutput::atomic(&mut builder);
    let result = zbus::block_on(engine.apply_background_precognition(&mut output, proposals));

    assert!(result.is_err());
    assert!(engine.composition.preedit_display_only_pending);
    assert!(engine.composition.preedit_candidates.is_empty());
    assert_eq!(engine.selected_precognition_suffix(), None);
}

#[test]
fn late_worker_retires_the_display_exactly_once() {
    use crate::output::{AtomicEffectBuilder, EngineOutput};

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "ерка".to_string();
    engine.composition.preedit_display_only_pending = true;

    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);
    assert!(zbus::block_on(engine.retire_late_precognition(&mut output)).expect("late retirement"));
    assert!(
        !zbus::block_on(engine.retire_late_precognition(&mut output))
            .expect("idempotent late retirement")
    );

    assert_eq!(builder.preedit_calls(), ["update-hidden", "hide"]);
    assert!(!engine.composition.preedit_visible);
    assert!(engine.composition.preedit_candidates.is_empty());
    assert_eq!(engine.selected_precognition_suffix(), None);
}

#[test]
fn late_worker_preserves_typed_preedit_and_caret_without_committing_or_granting_authority() {
    use crate::output::{EngineOutput, TestEngineOutput};

    for backend in ["kde", "gnome"] {
        for legacy in [false, true] {
            for (typed, cursor) in [("hello", 5), ("прив", 2)] {
                let mut engine = LayIbusEngine::new(
                    "/test/late-owned".into(),
                    Arc::new(Mutex::new(Default::default())),
                    false,
                    true,
                    LayConfig {
                        layout_backend: backend.into(),
                        ..Default::default()
                    },
                );
                engine.composition.buffer = typed.into();
                engine.composition.cursor = cursor;
                engine.composition.legacy_word_preedit_active = true;
                engine.composition.preedit_visible = true;
                engine.composition.preedit_suffix = "later".into();
                engine.composition.preedit_candidates = vec!["later".into()];
                engine.composition.preedit_display_only_pending = true;
                engine.committed_tail.buffer = format!("prior {typed}");
                let epoch = engine.committed_tail.epoch;
                let scope = engine.context_word_scope;
                let generation = engine.layout_gesture.layout_generation;
                let mut observed = TestEngineOutput {
                    legacy_transport: legacy,
                    ..Default::default()
                };
                assert!(zbus::block_on(
                    engine.retire_late_precognition(&mut EngineOutput::test(&mut observed))
                )
                .unwrap());
                assert_eq!(
                    observed.preedit_updates,
                    [(typed.into(), cursor as u32, true, PREEDIT_MODE_CLEAR)],
                    "{backend}/{legacy}"
                );
                assert!(engine.composition.preedit_visible);
                assert_eq!(engine.composition.buffer, typed);
                assert_eq!(engine.composition.cursor, cursor);
                assert_eq!(engine.committed_tail.buffer, format!("prior {typed}"));
                assert_eq!(engine.committed_tail.epoch, epoch);
                assert_eq!(engine.context_word_scope, scope);
                assert!(engine.context_token.is_none());
                assert_eq!(engine.layout_gesture.layout_generation, generation);
                assert!(engine.composition.preedit_candidates.is_empty());
                assert!(engine.composition.preedit_suffix.is_empty());
                assert!(!engine.composition.preedit_display_only_pending);
                assert!(observed.committed_texts.is_empty());
                assert!(observed.surrounding_deletes.is_empty());
                assert!(observed.input_mode_updates.is_empty());
            }
        }
    }
}

#[test]
fn late_worker_owned_publication_failure_keeps_text_and_never_replays_an_edit() {
    use crate::output::{EngineOutput, TestEngineOutput};
    let mut engine = LayIbusEngine::new(
        "/test/late-owned-failure".into(),
        Arc::new(Mutex::new(Default::default())),
        false,
        true,
        LayConfig::default(),
    );
    engine.composition.buffer = "hello".into();
    engine.composition.cursor = 5;
    engine.committed_tail.buffer = "hello".into();
    engine.composition.preedit_visible = true;
    engine.composition.preedit_display_only_pending = true;
    let epoch = engine.committed_tail.epoch;
    let mut observed = TestEngineOutput {
        fail_preedit_publication: true,
        ..Default::default()
    };
    assert!(zbus::block_on(
        engine.retire_late_precognition(&mut EngineOutput::test(&mut observed))
    )
    .is_err());
    assert_eq!(engine.composition.buffer, "hello");
    assert_eq!(engine.committed_tail.buffer, "hello");
    assert_eq!(engine.committed_tail.epoch, epoch);
    let count = observed.effects.len();
    assert!(!zbus::block_on(
        engine.retire_late_precognition(&mut EngineOutput::test(&mut observed))
    )
    .unwrap());
    assert_eq!(observed.effects.len(), count);
    assert!(observed.committed_texts.is_empty());
    assert!(observed.surrounding_deletes.is_empty());
}

#[test]
fn visible_precognition_starts_with_first_letter_and_remains_ready() {
    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );

    for ch in "про".chars() {
        engine.push_tail_char(ch);
        assert!(
            engine.precognition_display_ready(),
            "every non-empty live prefix must schedule a current-generation suggestion readout"
        );
    }
}

#[test]
fn clearing_an_already_hidden_preedit_emits_no_empty_frame() {
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_NATIVE_UNHANDLED};

    let mut engine = LayIbusEngine::new(
        "/test".to_string(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        LayConfig::default(),
    );
    engine.committed_tail.buffer = "ghbdtn".to_string();
    engine
        .composition
        .preedit_fast
        .remember_target(Some("привет".to_string()));
    let mut builder = AtomicEffectBuilder::default();
    let mut output = EngineOutput::atomic(&mut builder);

    zbus::block_on(engine.clear_preedit(&mut output)).expect("hidden clear");

    assert_eq!(builder.finish(false).0, PROPOSAL_NATIVE_UNHANDLED);
    assert!(engine.composition.preedit_fast.target_surface().is_none());
}

#[test]
fn managed_space_clears_and_hides_suffix_before_one_commit_and_propagates_failure() {
    use crate::engine::WordInputMode;
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::protocol::KEY_SPACE;

    for fail_commit in [false, true] {
        let mut engine = LayIbusEngine::new(
            "/test".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                nanda_precognition: false,
                auto_replace: false,
                ..LayConfig::default()
            },
        );
        engine.committed_tail.buffer = "abcd".to_string();
        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        engine.composition.preedit_suffix = "e".to_string();
        engine.composition.preedit_visible = true;
        let mut observed = TestEngineOutput {
            fail_commit,
            ..Default::default()
        };
        let result = zbus::block_on(engine.process_pressed_key(
            &mut EngineOutput::test(&mut observed),
            KEY_SPACE,
            57,
            0,
        ));

        assert_eq!(
            observed.effects,
            ["update-preedit", "hide-preedit", "commit"]
        );
        assert_eq!(
            observed.preedit_updates,
            [(String::new(), 0, false, PREEDIT_MODE_CLEAR)]
        );
        // TestEngineOutput records commit attempts, including the injected failure.
        assert_eq!(observed.committed_texts, [" "]);
        assert!(observed.surrounding_deletes.is_empty());
        assert!(!engine.composition.preedit_visible);
        if fail_commit {
            let emitted_error = zbus::fdo::Error::Failed("injected commit failure".into());
            let propagated_error = zbus::fdo::Error::Failed(emitted_error.to_string());
            assert_eq!(
                result.unwrap_err().to_string(),
                propagated_error.to_string()
            );
            assert_eq!(engine.committed_tail.buffer, "abcd");
        } else {
            assert!(result.unwrap());
            assert_eq!(engine.committed_tail.buffer, "abcd ");
        }
    }
}

#[test]
fn native_space_atomic_no_apply_and_manual_suppression_keep_one_commit() {
    use crate::engine::WordInputMode;
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_FRAME_READY};
    use crate::protocol::KEY_SPACE;

    for suppressed in [false, true] {
        let mut engine = LayIbusEngine::new(
            "/native-space/atomic-control".to_string(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig {
                text_backend: "ime".into(),
                nanda_precognition: false,
                auto_replace: false,
                ..LayConfig::default()
            },
        );
        assert!(engine.bind_focus_path());
        for ch in "abc".chars() {
            engine.push_tail_char(ch);
        }
        engine.composition.word_input_mode = Some(WordInputMode::ManagedCommit);
        engine.composition.preedit_suffix = "de".into();
        engine.composition.preedit_visible = true;
        if suppressed {
            assert!(engine.arm_current_word_autocorrect_suppression());
        }
        let mut builder = AtomicEffectBuilder::default();
        let handled = zbus::block_on(engine.process_pressed_key(
            &mut EngineOutput::atomic(&mut builder),
            KEY_SPACE,
            57,
            0,
        ))
        .unwrap();
        assert!(handled);
        assert_eq!(builder.preedit_calls(), ["update-hidden", "hide"]);
        let proposal = builder.finish(handled);
        assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
        let texts: Vec<String> = proposal
            .1
            .iter()
            .filter(|(tag, _)| *tag == 1)
            .map(|(_, value)| String::try_from(value.clone()).unwrap())
            .collect();
        assert_eq!(texts, [" "]);
        assert!(!proposal.1.iter().any(|(tag, _)| *tag == 2));
        assert_eq!(engine.committed_tail.buffer, "abc ");
    }
}

#[test]
fn presentation_formats_only_a_live_suffix_and_preserves_literal_brackets() {
    for (profile, legacy, expected) in [
        (r#"{"mode":"custom","brackets":"‹›"}"#, false, "‹вет›"),
        (r#"{"mode":"custom","brackets":""}"#, true, "вет"),
        (r#"{"mode":"contrast"}"#, true, "вет"),
        (r#"{"mode":"brackets"}"#, false, "[вет]"),
        (r#"{"mode":"custom","brackets":"oops"}"#, true, "[вет]"),
        ("null", false, "вет"),
    ] {
        let config: LayConfig = serde_json::from_str(&format!(
            r#"{{"text_backend":"ime","ime_bracket_candidates":{legacy},"ime_hint_style":{profile}}}"#
        )).unwrap();
        let engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            config,
        );
        assert!(engine.visible_precognition_suffix(String::new()).is_empty());
        assert_eq!(engine.visible_precognition_suffix("вет".into()), expected);
        let source = "array[i] [1] при";
        assert_eq!(
            format!(
                "{source}{}",
                engine.visible_precognition_suffix("вет".into())
            ),
            format!("array[i] [1] при{expected}")
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TerminalReplies {
    Each,
    Together,
    LastPending,
    LateShorter,
}

fn try_terminal_span(
    token: &str,
    replacement: &str,
    missing_first: bool,
    replies: TerminalReplies,
    automatic: bool,
) {
    use crate::output::TestEngineOutput;
    use crate::state::CommittedTailReplaceRequest;
    let (mut engine, _adapter) = terminal_shell_view_for_suffix("");
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    let n = token.chars().count();
    let cell = |col: i32| [100 + 10 * col, 40, 10, 22];
    hint_cursor_event(&mut engine, &mut output, cell(0));
    for (i, ch) in token.chars().enumerate() {
        zbus::block_on(
            engine.observe_terminal_passthrough_char(&mut EngineOutput::test(&mut output), ch),
        )
        .unwrap();
        let ready = match replies {
            TerminalReplies::LastPending => i + 1 < n,
            TerminalReplies::Together => i + 1 == n,
            _ => true,
        };
        if (i > 0 || !missing_first) && ready {
            hint_cursor_event(
                &mut engine,
                &mut output,
                cell((i + 1) as i32 - i32::from(missing_first)),
            );
        }
    }
    if replies == TerminalReplies::LateShorter {
        hint_cursor_event(&mut engine, &mut output, cell(n as i32 - 1));
    }
    assert_eq!(engine.committed_tail.buffer, token);
    let epoch = engine.committed_tail.epoch;
    let layout = engine.layout_gesture.layout_is_ru;
    let request = if automatic {
        CommittedTailReplaceRequest::ime_autocorrect(n as u32, replacement.into())
    } else {
        CommittedTailReplaceRequest::ime_manual_toggle(n as u32, replacement.into(), true)
    };
    let result = zbus::block_on(
        engine.replace_committed_tail(&mut EngineOutput::test(&mut output), request),
    )
    .unwrap();
    assert_eq!(
        result, !missing_first,
        "token={token} commits={:?}",
        output.committed_texts
    );
    if missing_first {
        assert!(output.committed_texts.is_empty());
        assert_eq!(engine.committed_tail.epoch, epoch);
        assert_eq!(engine.layout_gesture.layout_is_ru, layout);
        assert_eq!(engine.committed_tail.buffer, token);
        assert_eq!(engine.shared.lock().unwrap().handoff_tail_buffer, token);
    } else {
        assert_eq!(
            output.committed_texts,
            vec!["\u{7f}".repeat(n) + replacement]
        );
        assert_eq!(engine.committed_tail.buffer, replacement);
    }
}

#[test]
fn td397_reject_overlong_terminal_auto_frame_without_any_output() {
    try_terminal_span("iпривет", "шпривет ", true, TerminalReplies::Each, true);
}

#[test]
fn td397_reject_overlong_terminal_manual_frame_without_any_output() {
    try_terminal_span("aghbdtn", "фпривет", true, TerminalReplies::Each, false);
}

#[test]
fn td397_terminal_echo_in_single_update_still_allows_existing_authority() {
    for coalesced in [TerminalReplies::Each, TerminalReplies::Together] {
        try_terminal_span("ghbdtn", "привет", false, coalesced, false);
        try_terminal_span("iпривет", "шпривет ", false, coalesced, true);
    }
}

#[test]
fn td397_space_does_not_restore_overlong_erase_after_command() {
    for replies in [TerminalReplies::Each, TerminalReplies::LastPending] {
        try_terminal_span("iпривет ", "ighbdtn ", true, replies, false);
        try_terminal_span("aghbdtn ", "фпривет ", true, replies, false);
        try_terminal_span("ighbdtn ", "шпривет ", false, replies, false);
    }
}

#[test]
fn td397_preceding_coordinates_do_not_veto_a_real_last_letter() {
    try_terminal_span(
        "привет",
        "ghbdtn",
        false,
        TerminalReplies::LastPending,
        false,
    );
}

#[test]
fn td397_late_shorter_coordinates_do_not_retract_a_completed_prefix() {
    try_terminal_span(
        "ghbdtn",
        "привет ",
        false,
        TerminalReplies::LateShorter,
        true,
    );
}

#[test]
fn td397_repeated_deficit_still_protects_when_last_reply_is_pending() {
    try_terminal_span(
        "aпример",
        "фпример ",
        true,
        TerminalReplies::LastPending,
        true,
    );
}

// A full cursor observation on the receiver must end an inherited deficit.
// Contradictory samples never rebase or authorize a shorter replacement.
#[test]
fn td397_handoff_full_response_retires_deficit_only_in_its_exact_field() {
    use crate::output::TestEngineOutput;
    let (mut source, _adapter) = terminal_shell_view_for_suffix("");
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    let cell = |col: i32| [100 + 10 * col, 40, 10, 22];
    hint_cursor_event(&mut source, &mut output, cell(0));
    for (i, ch) in "aпри".chars().enumerate() {
        zbus::block_on(
            source.observe_terminal_passthrough_char(&mut EngineOutput::test(&mut output), ch),
        )
        .unwrap();
        if i > 0 {
            hint_cursor_event(&mut source, &mut output, cell(i as i32));
        }
    }
    assert!(source.terminal_span_contradicts_erase(4));
    assert!(!source.terminal_span_contradicts_erase(3));
    source.publish_active_path_preserve_handoff(Instant::now() + std::time::Duration::from_secs(2));
    let mut receiver = LayIbusEngine::new(
        "/test/confirm-span".into(),
        source.shared.clone(),
        true,
        true,
        source.config.clone(),
    );
    assert!(receiver.bind_focus_path());
    assert_eq!(receiver.committed_tail.buffer, "aпри");
    receiver.set_client_capabilities(9);
    receiver.client_context.cursor_cell_width = 10;
    let target = receiver.client_context.focus_receipt.clone();
    assert_eq!(target, source.client_context.focus_receipt);
    receiver.client_context.focus_receipt = Some("separate".into());
    assert!(receiver.finish_terminal_focus_probe(Some("separate"), true));
    assert!(!receiver.terminal_span_contradicts_erase(4));
    receiver.client_context.focus_receipt = target.clone();
    assert!(receiver.finish_terminal_focus_probe(target.as_deref(), true));
    assert!(receiver.terminal_span_contradicts_erase(4));
    hint_cursor_event(&mut receiver, &mut output, cell(4));
    assert!(!receiver.terminal_span_contradicts_erase(4));
    assert_eq!(receiver.committed_tail.buffer, "aпри");
    assert!(output.committed_texts.is_empty());
}

#[test]
fn prediction_reload_retires_remembered_target_while_the_next_list_is_pending() {
    use crate::window_interaction::WindowInteraction;
    let previous = changed_prediction_policy(&LayConfig::load());
    let mut engine = LayIbusEngine::new(
        "/test".into(),
        Arc::new(Mutex::new(Default::default())),
        true,
        true,
        previous,
    );
    engine.composition.buffer = "дел".into();
    engine.committed_tail.buffer = "дел".into();
    engine.composition.cursor = 3;
    engine
        .composition
        .preedit_fast
        .remember_target(Some("делаем".into()));
    engine.composition.preedit_display_only_pending = true;
    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(WindowInteraction::finish_focus_in(&mut engine, false));
    assert!(engine.composition.preedit_fast.target_surface().is_none());
    assert_eq!(engine.composition.buffer, "дел");
    assert_eq!(engine.composition.cursor, 3);
}

#[test]
fn prediction_reload_retires_the_offer_when_permission_changes() {
    use crate::window_interaction::WindowInteraction;
    use lay::config::CorrectionSafety;
    let saved = LayConfig::load();
    let mut previous = saved.clone();
    previous.correction_safety = if saved.active_correction_safety() == CorrectionSafety::Strict {
        "normal".into()
    } else {
        "strict".into()
    };
    for mut config in [previous, saved.clone()] {
        if saved.active_correction_safety() == config.active_correction_safety() {
            config.text_backend = "ime".into();
            config.nanda_precognition = !saved.active_nanda_precognition();
            assert_ne!(
                config.active_nanda_precognition(),
                saved.active_nanda_precognition()
            );
        }
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            config,
        );
        engine.composition.buffer = "дел".into();
        engine.committed_tail.buffer = "дел".into();
        engine.composition.cursor = 3;
        engine.composition.preedit_candidates = vec!["аем".into()];
        engine.composition.preedit_suffix = "аем".into();
        assert!(WindowInteraction::finish_focus_in(&mut engine, false));
        assert!(engine.selected_precognition_suffix().is_none());
        assert_eq!(engine.composition.buffer, "дел");
        assert_eq!(engine.composition.cursor, 3);
    }
}

#[test]
fn prediction_reload_withdraws_only_the_same_native_offer_and_preserves_owned_text() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::window_interaction::{WindowInteraction, WindowLifecycleEvent};
    let saved = LayConfig::load();
    #[derive(Copy, Clone, PartialEq, Debug)]
    enum Frame {
        Native,
        Auxiliary,
        OnlyAuxiliary,
        OtherField,
        Private,
        Atomic,
        Sealed,
        LostMirror,
        Revoked,
    }
    use Frame::*;
    for frame in [
        Native,
        Auxiliary,
        OnlyAuxiliary,
        OtherField,
        Private,
        Atomic,
        Sealed,
        LostMirror,
        Revoked,
    ] {
        let field = if frame == OtherField { "/b" } else { "/a" };
        let auxiliary = matches!(frame, Auxiliary | OnlyAuxiliary);
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            saved.clone(),
        );
        assert!(engine.bind_focus_receipt("/a".into(), "gtk3-im:test".into()));
        engine.bind_focus_path();
        engine.config = changed_prediction_policy(&saved);
        engine.composition.buffer = "дел".into();
        engine.composition.legacy_word_preedit_active = true;
        engine.committed_tail.buffer = "дел".into();
        engine.composition.cursor = 3;
        engine.composition.preedit_candidates = vec!["аем".into()];
        engine.composition.preedit_suffix = "аем".into();
        engine.composition.preedit_visible = true;
        engine.composition.auxiliary_visible = auxiliary;
        match frame {
            OnlyAuxiliary => engine.composition.preedit_visible = false,
            Private => {
                engine.client_context.content_purpose =
                    crate::window_interaction::IBUS_INPUT_PURPOSE_PASSWORD
            }
            Atomic => engine.atomic.active = true,
            Sealed => engine.context_handoff_sealed = true,
            LostMirror => engine.composition.legacy_word_preedit_active = false,
            Revoked => engine.context_admission_required = true,
            _ => {}
        }
        let msg = zbus::Message::method_call("/test", "FocusInId")
            .interface("org.freedesktop.IBus.Engine")
            .build(&())
            .unwrap();
        let mut effects = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        let mut output = EngineOutput::test(&mut effects);
        zbus::block_on(WindowInteraction::observe_lifecycle(
            &mut engine,
            WindowLifecycleEvent::FocusInId {
                header: &msg.header(),
                object_path: field.into(),
                client: "gtk3-im:test".into(),
            },
            Some(&mut output),
        ))
        .unwrap();
        assert!(effects.committed_texts.is_empty());
        assert!(effects.surrounding_deletes.is_empty());
        if matches!(frame, Native | Auxiliary | OnlyAuxiliary) {
            assert!(engine.selected_precognition_suffix().is_none());
            assert_eq!(engine.composition.buffer, "дел");
            assert_eq!(engine.composition.cursor, 3);
            if auxiliary {
                assert_eq!(effects.auxiliary_updates, [(String::new(), false)]);
                if frame == OnlyAuxiliary {
                    assert!(effects.preedit_updates.is_empty());
                }
            } else {
                assert_eq!(effects.preedit_updates.len(), 1);
                let (ref text, caret, visible, _) = effects.preedit_updates[0];
                assert_eq!((text.as_str(), caret, visible), ("дел", 3, true));
            }
        } else {
            assert!(effects.preedit_updates.is_empty());
            assert!(effects.auxiliary_updates.is_empty());
        }
    }
}

fn td666_field() -> LayIbusEngine {
    let mut engine = display_fixture("gnome");
    assert!(engine.bind_focus_path());
    for ch in "про".chars() {
        engine.push_tail_char(ch);
    }
    engine
        .install_precognition_candidates(vec![display_candidate("верка").with_authority_order(0)]);
    engine
}

#[test]
fn td666_only_a_settled_visible_offer_and_a_later_manual_key_can_reconsider() {
    let mut engine = td666_field();
    engine.composition.preedit_suffix = "верка".into();
    let scope = OfferScope::current(&engine);
    engine.mark_view_prediction_published();
    assert_eq!(engine.composition.preedit_fast.form_offer, FormOffer::Idle);
    engine.composition.preedit_visible = true;
    engine.composition.preedit_display_only_pending = true;
    engine.mark_view_prediction_published();
    assert_eq!(engine.composition.preedit_fast.form_offer, FormOffer::Idle);
    engine.composition.preedit_display_only_pending = false;
    engine.mark_view_prediction_published();
    let FormOffer::Published(offer, since) = engine.composition.preedit_fast.form_offer else {
        panic!("no visible offer");
    };
    assert_eq!(
        offer,
        VisibleOffer {
            field: scope,
            origin: None
        }
    );
    engine.mark_view_prediction_published();
    assert_eq!(
        engine.composition.preedit_fast.form_offer,
        FormOffer::Published(offer, since)
    );
    let ready = since + OFFER_READING_INTERVAL;
    for (entered, ch, expected) in [
        (None, 'в', FormOffer::Idle),
        (Some(since), 'в', FormOffer::Idle),
        (
            Some(ready - std::time::Duration::from_nanos(1)),
            'в',
            FormOffer::Idle,
        ),
        (Some(ready), 'д', FormOffer::Idle),
        (Some(ready), 'в', FormOffer::Continued(offer)),
    ] {
        let mut copy = engine.clone();
        copy.context_callback_entered = entered;
        copy.push_tail_char(ch);
        assert_eq!(scope.after_letter(), OfferScope::current(&copy));
        let fast = &copy.composition.preedit_fast;
        assert_eq!(fast.form_offer, expected);
        assert_eq!(fast.token(), format!("про{ch}"));
        assert_eq!(fast.target_surface(), (ch == 'в').then_some("проверка"));
        assert_eq!(fast.observed_prediction_target(), Some("проверка"));
        assert_eq!(fast.declined_target_surfaces.is_empty(), ch == 'в');
        copy.push_tail_char('е');
        assert_eq!(copy.composition.preedit_fast.form_offer, FormOffer::Idle);
    }
}

#[test]
fn td666_manual_choice_edits_and_focus_are_not_skipped_offers() {
    let mut engine = td666_field();
    engine.install_precognition_candidates(vec![
        display_candidate("верка"),
        display_candidate("ект"),
    ]);
    engine.composition.preedit_suffix = "верка".into();
    engine.composition.preedit_visible = true;
    engine.mark_view_prediction_published();
    let scope = OfferScope::current(&engine);
    let mut other = engine.clone();
    other.client_context.focus_serial += 1;
    assert_ne!(scope, OfferScope::current(&other));
    other.clear_preedit_completion_state();
    assert_eq!(other.composition.preedit_fast.form_offer, FormOffer::Idle);
    let mut hidden = engine.clone();
    hidden.withdraw_competing_hint();
    assert_eq!(hidden.composition.preedit_fast.form_offer, FormOffer::Idle);
    let mut edited = engine.clone();
    edited.backspace_committed_tail_only();
    assert_eq!(edited.committed_tail.buffer, "пр");
    assert_eq!(edited.composition.preedit_fast.form_offer, FormOffer::Fixed);

    let mut composition = engine.clone();
    composition.composition.buffer = "пр".into();
    composition.composition.cursor = 2;
    composition.sync_tail_from_composition();
    assert_eq!(composition.composition.preedit_fast.token(), "пр");
    assert_eq!(
        composition.composition.preedit_fast.form_offer,
        FormOffer::Fixed
    );

    // Explicit navigation back to the first candidate still pins that choice.
    assert!(engine.advance_precognition_candidate(1));
    assert!(engine.advance_precognition_candidate(-1));
    engine.mark_view_prediction_published();
    engine.context_callback_entered = Some(Instant::now() + OFFER_READING_INTERVAL);
    engine.push_tail_char('в');
    assert_eq!(engine.composition.preedit_fast.form_offer, FormOffer::Fixed);
    assert_eq!(
        engine.composition.preedit_fast.target_surface(),
        Some("проверка")
    );
    engine.composition.preedit_fast.push(' ');
    assert_eq!(engine.composition.preedit_fast.form_offer, FormOffer::Idle);
}
