//! Real legacy callback and signal contracts; native desktop delivery is a
//! separate consumer proof. No simulated keyboard encoder is used here.
use super::*;
use crate::protocol::KEY_ENTER;

#[path = "../../../kde/firefox/native_boundary_tests.rs"]
mod kde_firefox_native_boundary;

#[path = "../../../kde/terminal/native_mode_tests.rs"]
mod kde_terminal_native_mode;

#[test]
fn terminal_delivery_opaque_or_terminal_managed_word_retains_native_space() {
    zbus::block_on(async {
        for (capabilities, purpose) in [(8, 0), (41, crate::engine::IBUS_INPUT_PURPOSE_TERMINAL)] {
            let mut harness = bootstrap_harness_with_profiles_and_budget(
                "lay-ru",
                vec![profile("lay-ru")],
                CALLBACK_BUDGET,
            )
            .await;
            let mut engine = LayIbusEngine::new_from_component(
                TARGET_PATH.to_string(),
                Arc::new(Mutex::new(SharedState::default())),
                Some(harness.adapter.clone()),
                "lay-ime-ru",
                true,
                ime_config(),
            );
            engine.config.auto_replace = false;
            engine.config.auto_switch_layout = false;
            engine.config.nanda_autocorrect = false;
            engine.config.nanda_precognition = false;
            start_source_free_unknown(&mut harness, &mut engine).await;
            engine.set_content_type_state(purpose, 0);
            engine.set_client_capabilities(capabilities);
            assert!(legacy_key(&mut harness, &mut engine, 27_000, replay_keyval('д'), 38, 0).await);
            let effects = legacy_effects(&mut harness).await;
            let commits: Vec<_> = effects
                .iter()
                .filter(|effect| {
                    effect
                        .header()
                        .member()
                        .is_some_and(|m| m.as_str() == "CommitText")
                })
                .collect();
            assert_eq!(commits.len(), 1);
            let body = commits[0].body();
            let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
            assert_eq!(
                crate::ibus_interface::ibus_text_value_to_string(&value),
                Some("д".into())
            );
            assert_eq!(
                engine.composition.word_input_mode,
                Some(WordInputMode::ManagedCommit)
            );
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    27_001,
                    replay_keyval('д'),
                    38,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;

            assert!(
                !legacy_key(&mut harness, &mut engine, 27_002, KEY_SPACE, 57, 0).await,
                "opaque or declared-terminal Legacy input keeps the native Space contract"
            );
            let effects = legacy_effects(&mut harness).await;
            assert!(effects.iter().all(|effect| effect
                .header()
                .member()
                .is_none_or(|m| !matches!(m.as_str(), "CommitText" | "DeleteSurroundingText"))));
            assert_eq!(engine.committed_tail.buffer, "д ");
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    27_003,
                    KEY_SPACE,
                    57,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;
        }
    });
}

#[test]
fn terminal_delivery_managed_no_apply_space_stays_in_commit_stream_without_receipt() {
    fn commits(effects: &[Message]) -> Vec<String> {
        effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|m| m.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect()
    }

    zbus::block_on(async {
        for (lagging_receipt, lifecycle) in [
            (false, "none"),
            (true, "none"),
            (false, "reset"),
            (true, "reset"),
            (false, "expired_reset"),
            (false, "focus_out"),
            (false, "disable"),
        ] {
            let mut harness = bootstrap_harness_with_profiles_and_budget(
                "lay-ru",
                vec![profile("lay-ru")],
                CALLBACK_BUDGET,
            )
            .await;
            let mut engine = LayIbusEngine::new_from_component(
                TARGET_PATH.to_string(),
                Arc::new(Mutex::new(SharedState::default())),
                Some(harness.adapter.clone()),
                "lay-ime-ru",
                true,
                ime_config(),
            );
            engine.config.auto_replace = false;
            engine.config.auto_switch_layout = false;
            engine.config.nanda_autocorrect = false;
            engine.config.nanda_precognition = false;
            start_source_free_unknown(&mut harness, &mut engine).await;
            engine.set_content_type_state(0, 0);
            engine.set_client_capabilities(41);
            let mut delivered = Vec::new();
            for (ordinal, (ch, code)) in [
                ('д', 38),
                ('о', 36),
                ('л', 37),
                ('ж', 39),
                ('е', 20),
                ('н', 21),
            ]
            .into_iter()
            .enumerate()
            {
                let serial = 26_000 + ordinal as u32 * 2;
                assert!(
                    legacy_key(
                        &mut harness,
                        &mut engine,
                        serial,
                        replay_keyval(ch),
                        code,
                        0
                    )
                    .await
                );
                let effects = legacy_effects(&mut harness).await;
                assert_eq!(commits(&effects), [ch.to_string()]);
                assert!(effects.iter().all(|effect| effect
                    .header()
                    .member()
                    .is_none_or(|m| m.as_str() != "DeleteSurroundingText")));
                delivered.extend(commits(&effects));
                assert!(
                    legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        replay_keyval(ch),
                        code,
                        RELEASE_MASK
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
            }
            assert_eq!(delivered.concat(), "должен");
            assert_eq!(engine.committed_tail.buffer, "должен");
            assert!(engine.composition.buffer.is_empty());
            assert_eq!(
                engine.composition.word_input_mode,
                Some(WordInputMode::ManagedCommit)
            );
            if lagging_receipt {
                // The client still observes the preceding glyph, not the whole
                // projected word. This is not permission to edit its text.
                super::residuals::surrounding_receipt(&mut harness, &mut engine, "долже", 5, 5)
                    .await;
            } else {
                assert!(engine.client_context.surrounding_text_snapshot.is_none());
            }

            let handled = legacy_key(&mut harness, &mut engine, 26_020, KEY_SPACE, 57, 0).await;
            let effects = legacy_effects(&mut harness).await;
            assert_eq!(
                commits(&effects),
                [" ".to_string()],
                "managed Space must follow glyphs through the same ordered CommitText stream"
            );
            assert!(
                handled,
                "the original physical Space must be consumed exactly once"
            );
            assert!(effects.iter().all(|effect| effect
                .header()
                .member()
                .is_none_or(|m| m.as_str() != "DeleteSurroundingText")));
            delivered.extend(commits(&effects));
            assert_eq!(engine.committed_tail.buffer, "должен ");
            assert!(engine
                .client_context
                .managed_commit_snapshot_floor
                .is_none());
            if lifecycle != "none" {
                // The client's Reset acknowledges no text. It revokes the
                // closed word, but is not a release of the accepted Space.
                match lifecycle {
                    "reset" | "expired_reset" => {
                        if lifecycle == "expired_reset" {
                            engine.committed_tail.last_commit_at =
                                Some(Instant::now() - Duration::from_millis(701));
                        }
                        super::residuals::actual_reset(&mut harness, &mut engine, 26_021, false)
                            .await;
                    }
                    "focus_out" => {
                        super::residuals::actual_focus_out(&mut harness, &mut engine, 26_021).await
                    }
                    "disable" => {
                        super::residuals::actual_disable(&mut harness, &mut engine, 26_021).await
                    }
                    _ => unreachable!(),
                }
                let effects = legacy_effects(&mut harness).await;
                assert!(commits(&effects).is_empty());
                assert!(effects.iter().all(|effect| effect
                    .header()
                    .member()
                    .is_none_or(|m| m.as_str() != "DeleteSurroundingText")));
                if matches!(lifecycle, "reset" | "expired_reset") {
                    assert!(engine.capture_space_autocorrect_frame_identity().is_none());
                }
                // FocusOut can retain inert KnownStart metadata for the
                // existing sealed handoff; it cannot retain this press receipt.
                assert!(engine.client_context.managed_word_start.is_none());
                if !matches!(lifecycle, "focus_out" | "disable") {
                    assert_eq!(engine.committed_tail.buffer, "должен ");
                }
            }
            // Expiry revokes observation/Space work, not a consumed key-up.
            let retained_release = !matches!(lifecycle, "focus_out" | "disable");
            assert_eq!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    26_022,
                    KEY_SPACE,
                    57,
                    RELEASE_MASK
                )
                .await,
                retained_release,
                "accepted Space release must match lifecycle={lifecycle}"
            );
            no_legacy_output(&mut harness).await;
            if lifecycle == "reset" {
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        26_023,
                        KEY_SPACE,
                        57,
                        RELEASE_MASK,
                    )
                    .await,
                    "the retained receipt is consumed only once"
                );
                no_legacy_output(&mut harness).await;
            }
            if matches!(lifecycle, "focus_out" | "disable") {
                continue;
            }

            // No fresh client receipt is supplied before the next glyph. Its
            // output still follows the literal closing Space in the same stream.
            assert!(legacy_key(&mut harness, &mut engine, 26_024, replay_keyval('ы'), 31, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert_eq!(commits(&effects), ["ы".to_string()]);
            assert!(effects.iter().all(|effect| effect
                .header()
                .member()
                .is_none_or(|m| m.as_str() != "DeleteSurroundingText")));
            delivered.extend(commits(&effects));
            assert_eq!(delivered.concat(), "должен ы");
            assert_eq!(engine.committed_tail.buffer, "должен ы");
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    26_025,
                    replay_keyval('ы'),
                    31,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            // A second boundary has no open word. Repeated literal Spaces
            // must remain exact and must not manufacture edit authority.
            for ordinal in 0..2 {
                let serial = 26_026 + ordinal * 2;
                assert!(legacy_key(&mut harness, &mut engine, serial, KEY_SPACE, 57, 0,).await);
                let effects = legacy_effects(&mut harness).await;
                assert_eq!(commits(&effects), [" ".to_string()]);
                assert!(effects.iter().all(|effect| effect
                    .header()
                    .member()
                    .is_none_or(|m| m.as_str() != "DeleteSurroundingText")));
                delivered.extend(commits(&effects));
                assert!(
                    legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        KEY_SPACE,
                        57,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
                assert!(engine.committed_tail.buffer.ends_with(' '));
                assert!(engine.client_context.managed_word_start.is_none());
                assert!(engine.composition.word_input_mode.is_none());
            }
            assert_eq!(delivered.concat(), "должен ы  ");
            assert_eq!(engine.committed_tail.buffer, "должен ы  ");
        }
    });
}

async fn type_observed_native_text(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    text: &str,
    serial: &mut u32,
) {
    type_native_text_with_activation(harness, engine, text, serial, true).await;
}

async fn type_native_text_with_activation(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    text: &str,
    serial: &mut u32,
    first_key_publishes_mode: bool,
) {
    for ch in text.chars() {
        let first = first_key_publishes_mode && engine.committed_tail.buffer.is_empty();
        let mode_before = engine.layout_gesture.layout_is_ru;
        let visible_before = engine.composition.preedit_visible;
        let keyval = replay_keyval(ch);
        let code = if ch == ' ' { 57 } else { 0 };
        assert!(!legacy_key(harness, engine, *serial, keyval, code, 0).await);
        if ch == ' ' {
            expect_legacy_native_space(harness, engine, mode_before, visible_before).await;
        } else {
            if first {
                expect_activation_input_mode_update(harness, engine, mode_before).await;
            }
            no_legacy_output(harness).await;
        }
        assert!(!legacy_key(harness, engine, *serial + 1, keyval, code, RELEASE_MASK).await);
        no_legacy_output(harness).await;
        *serial += 2;
    }
}

async fn first_observed_terminal_word() -> (Harness, LayIbusEngine, u32) {
    let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
    let mut engine = new_engine(&harness);
    engine.config.auto_replace = false;
    engine.config.nanda_precognition = false;
    start_source_free_unknown(&mut harness, &mut engine).await;
    engine.set_content_type_state(10, 0);
    engine.set_client_capabilities(1 | 1 << 3);
    engine.client_context.cursor_cell_width = 11;
    engine.set_layout_is_ru(true);
    let mut serial = 28_000;
    type_observed_native_text(&mut harness, &mut engine, "должн ", &mut serial).await;
    assert_eq!(
        engine
            .context_word_scope
            .as_ref()
            .unwrap()
            .lineage()
            .observed_first_word,
        Some((0, 5))
    );
    (harness, engine, serial)
}

#[test]
fn terminal_delivery_first_observed_pair_uses_one_verified_frame_and_exact_inverse() {
    if !crate::space_boundary_pair_tests::isolated_case("context_admission::adapter::tests::word_scope::terminal_delivery::terminal_delivery_first_observed_pair_uses_one_verified_frame_and_exact_inverse") { return; }
    crate::space_boundary_pair_tests::warm_pair_lexical_fixture();
    zbus::block_on(async {
        let (mut harness, mut engine, mut serial) = first_observed_terminal_word().await;
        engine.config.auto_replace = true;
        engine.config.typing_assist = true;
        engine.config.nanda_autocorrect = true;
        type_observed_native_text(&mut harness, &mut engine, "ыбыть", &mut serial).await;
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        assert_eq!(
            frame.space_boundary_pair.as_ref().unwrap().text,
            "должн ыбыть"
        );
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, serial, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(effects.len(), 1, "one terminal replacement frame");
        assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
        let body = effects[0].body();
        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
        assert_eq!(
            crate::ibus_interface::ibus_text_value_to_string(&value),
            Some("\u{7f}".repeat(11) + "должны быть ")
        );
        assert_eq!(engine.committed_tail.buffer, "должны быть ");
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                KEY_SPACE,
                57,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        let mut output = crate::output::TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert_eq!(
            engine
                .undo_last_ime_autocorrect(&mut EngineOutput::test(&mut output))
                .await
                .unwrap(),
            Some(true)
        );
        assert_eq!(
            output.committed_texts,
            ["\u{7f}".repeat(12) + "должн ыбыть "]
        );
        assert_eq!(engine.committed_tail.buffer, "должн ыбыть ");
    });
}

#[test]
fn terminal_delivery_first_pair_after_enter_preserves_known_start_and_one_exact_frame() {
    if !crate::space_boundary_pair_tests::isolated_case("context_admission::adapter::tests::word_scope::terminal_delivery::terminal_delivery_first_pair_after_enter_preserves_known_start_and_one_exact_frame") { return; }
    crate::space_boundary_pair_tests::warm_pair_lexical_fixture();
    zbus::block_on(async {
        let (mut harness, mut engine, mut serial) = first_observed_terminal_word().await;
        assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_ENTER, 28, 0).await);
        no_legacy_text_output(&mut harness).await;
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                KEY_ENTER,
                28,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_text_output(&mut harness).await;
        serial += 2;
        assert!(engine.committed_tail.buffer.is_empty());
        assert_eq!(
            engine
                .context_word_scope
                .as_ref()
                .unwrap()
                .lineage()
                .completeness,
            WordCompleteness::KnownStart
        );
        assert_eq!(
            engine
                .context_word_scope
                .as_ref()
                .unwrap()
                .lineage()
                .observed_first_word,
            None
        );
        type_native_text_with_activation(
            &mut harness,
            &mut engine,
            "должн ыбыть",
            &mut serial,
            false,
        )
        .await;
        assert_eq!(
            engine
                .context_word_scope
                .as_ref()
                .unwrap()
                .lineage()
                .completeness,
            WordCompleteness::KnownStart
        );
        assert_eq!(
            engine
                .context_word_scope
                .as_ref()
                .unwrap()
                .lineage()
                .observed_first_word,
            Some((0, 5))
        );
        engine.config.auto_replace = true;
        engine.config.typing_assist = true;
        engine.config.nanda_autocorrect = true;
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        assert_eq!(
            frame.space_boundary_pair.as_ref().unwrap().text,
            "должн ыбыть"
        );
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, serial, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
        let body = effects[0].body();
        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
        assert_eq!(
            crate::ibus_interface::ibus_text_value_to_string(&value),
            Some("\u{7f}".repeat(11) + "должны быть ")
        );
        assert_eq!(engine.committed_tail.buffer, "должны быть ");
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                KEY_SPACE,
                57,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
    });
}

#[test]
fn terminal_delivery_first_observed_word_range_is_revoked_by_navigation_backspace_and_trim() {
    zbus::block_on(async {
        for action in ["navigation", "backspace", "trim", "close_field"] {
            let (mut harness, mut engine, mut serial) = first_observed_terminal_word().await;
            match action {
                "navigation" => {
                    assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_LEFT, 105, 0).await);
                    no_legacy_text_output(&mut harness).await;
                }
                "backspace" => {
                    assert!(
                        !legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await
                    );
                    no_legacy_text_output(&mut harness).await;
                }
                "trim" => {
                    let text = "ы".repeat(crate::preedit::PREEDIT_TAIL_LIMIT);
                    type_observed_native_text(&mut harness, &mut engine, &text, &mut serial).await;
                }
                "close_field" => engine.close_committed_tail_field(),
                _ => unreachable!(),
            }
            assert_eq!(
                engine
                    .context_word_scope
                    .as_ref()
                    .unwrap()
                    .lineage()
                    .observed_first_word,
                None,
                "retained first-word proof survived {action}"
            );
            assert!(engine.capture_space_boundary_pair_scope().is_none());
        }
    });
}

#[test]
fn terminal_delivery_line_clear_retires_native_prefix_without_granting_a_word_start() {
    if !crate::space_boundary_pair_tests::isolated_case("context_admission::adapter::tests::word_scope::terminal_delivery::terminal_delivery_line_clear_retires_native_prefix_without_granting_a_word_start") { return; }
    crate::space_boundary_pair_tests::warm_pair_lexical_fixture();
    zbus::block_on(async {
        for (keyval, keycode, modifiers, clears) in [
            ('c' as u32, 46, 1 << 2, false),
            ('u' as u32, 22, (1 << 2) | 1, false),
            ('u' as u32, 22, (1 << 2) | (1 << 3), false),
            ('u' as u32, 22, 1 << 2, true),
            (replay_keyval('г'), 22, 1 << 2, true),
        ] {
            let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
            let mut engine = new_engine(&harness);
            engine.config.auto_replace = false;
            engine.config.nanda_precognition = false;
            start_source_free_unknown(&mut harness, &mut engine).await;
            engine.set_content_type_state(10, 0);
            engine.set_client_capabilities(1 | 1 << 3);
            engine.client_context.cursor_cell_width = 11;
            engine.set_layout_is_ru(true);
            let mut serial = 29_000;
            type_observed_native_text(&mut harness, &mut engine, "пример", &mut serial).await;
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial,
                    keyval,
                    keycode,
                    modifiers
                )
                .await
            );
            no_legacy_text_output(&mut harness).await;
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    keycode,
                    modifiers | RELEASE_MASK,
                )
                .await
            );
            no_legacy_text_output(&mut harness).await;
            serial += 2;
            let lineage = engine.context_word_scope.as_ref().unwrap().lineage();
            assert_eq!(
                lineage.completeness,
                crate::context_admission::WordCompleteness::UnknownStart
            );
            assert_eq!(lineage.observed_suffix_chars, 0);
            assert_eq!(lineage.observed_first_word, None);
            if !clears {
                assert_eq!(engine.committed_tail.buffer, "пример");
                continue;
            }
            assert_eq!(
                engine.committed_tail.buffer, "",
                "native line clear must retire its untrusted prefix before the next first word"
            );
            for ch in "должн ыбыть".chars() {
                let mode_before = engine.layout_gesture.layout_is_ru;
                let visible_before = engine.composition.preedit_visible;
                let code = if ch == ' ' { 57 } else { 0 };
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial,
                        replay_keyval(ch),
                        code,
                        0,
                    )
                    .await
                );
                if ch == ' ' {
                    expect_legacy_native_space(&mut harness, &engine, mode_before, visible_before)
                        .await;
                } else {
                    no_legacy_text_output(&mut harness).await;
                }
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        replay_keyval(ch),
                        code,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_text_output(&mut harness).await;
                serial += 2;
            }
            engine.config.auto_replace = true;
            engine.config.typing_assist = true;
            engine.config.nanda_autocorrect = true;
            let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
            assert_eq!(
                frame.space_boundary_pair.as_ref().unwrap().text,
                "должн ыбыть"
            );
            crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
            assert!(legacy_key(&mut harness, &mut engine, serial, KEY_SPACE, 57, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert_eq!(effects.len(), 1);
            assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
            let body = effects[0].body();
            let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
            assert_eq!(
                crate::ibus_interface::ibus_text_value_to_string(&value),
                Some("\u{7f}".repeat(11) + "должны быть ")
            );
            assert_eq!(engine.committed_tail.buffer, "должны быть ");
        }
    });
}

async fn known_terminal(width: i32) -> (Harness, LayIbusEngine) {
    let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
    let mut engine = new_engine(&harness);
    engine.config.auto_replace = false;
    engine.config.nanda_precognition = false;
    start_source_free_unknown(&mut harness, &mut engine).await;
    let input_mode_before_key = engine.layout_gesture.layout_is_ru;
    let native_space_was_visible = engine.composition.preedit_visible;
    assert!(!legacy_key(&mut harness, &mut engine, 20_000, KEY_SPACE, 57, 0).await);
    expect_legacy_native_space(
        &mut harness,
        &engine,
        input_mode_before_key,
        native_space_was_visible,
    )
    .await;
    assert!(
        !legacy_key(
            &mut harness,
            &mut engine,
            20_001,
            KEY_SPACE,
            57,
            RELEASE_MASK
        )
        .await
    );
    no_legacy_output(&mut harness).await;
    assert!(engine.context_word_is_known());
    engine.set_content_type_state(10, 0);
    engine.set_client_capabilities(1 | 1 << 3);
    engine.client_context.cursor_cell_width = width;
    (harness, engine)
}

async fn armed_exact_replay(
    tail: &str,
    expected_suffix: &str,
    target_layout_is_ru: bool,
    reset_choreography: bool,
) -> (Harness, LayIbusEngine) {
    armed_exact_replay_with_test_prefix(
        tail,
        expected_suffix,
        target_layout_is_ru,
        reset_choreography,
        None,
    )
    .await
}

async fn armed_exact_replay_with_test_prefix(
    tail: &str,
    expected_suffix: &str,
    target_layout_is_ru: bool,
    reset_choreography: bool,
    test_prefix: Option<&str>,
) -> (Harness, LayIbusEngine) {
    let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
    let mut engine = new_engine(&harness);
    engine.config.auto_replace = false;
    engine.config.nanda_precognition = false;
    start_source_free_unknown(&mut harness, &mut engine).await;
    if !reset_choreography {
        let input_mode_before_key = engine.layout_gesture.layout_is_ru;
        let native_space_was_visible = engine.composition.preedit_visible;
        assert!(!legacy_key(&mut harness, &mut engine, 21_000, KEY_SPACE, 57, 0).await);
        expect_legacy_native_space(
            &mut harness,
            &engine,
            input_mode_before_key,
            native_space_was_visible,
        )
        .await;
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                21_001,
                KEY_SPACE,
                57,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
    }

    if reset_choreography {
        for (offset, ch) in tail.chars().enumerate() {
            let keycode = match ch {
                'g' => 34,
                'h' => 35,
                'b' => 48,
                'j' => 36,
                'd' => 32,
                't' => 20,
                'n' => 49,
                _ => panic!("reset choreography fixture uses the exact ghbdtn source"),
            };
            let serial = 21_002 + offset as u32 * 2;
            let input_mode_before_key = engine.layout_gesture.layout_is_ru;
            assert!(legacy_key(&mut harness, &mut engine, serial, ch as u32, keycode, 0).await);
            expect_legacy_commit(&mut harness.peer, &engine, input_mode_before_key).await;
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    ch as u32,
                    keycode,
                    RELEASE_MASK,
                )
                .await
            );
            no_legacy_output(&mut harness).await;
        }
    } else {
        for ch in tail.chars() {
            engine.push_tail_char(ch);
        }
    }
    if test_prefix.is_some() {
        engine.config.layout_backend = "gnome".into();
        engine.client_context.focus_receipt = Some("/field\u{1f}gtk3-im:example".into());
        engine.set_client_capabilities(41);
    } else {
        engine.set_client_capabilities(1 << 5);
    }
    let visible_tail = format!(
        "{}{}",
        test_prefix.unwrap_or_default(),
        engine.committed_tail.buffer
    );
    let cursor = visible_tail.chars().count() as u32;
    if reset_choreography {
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible_tail).await;
    } else {
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(visible_tail, cursor, cursor));
    }
    engine.composition.preedit_visible = true;
    engine.composition.preedit_suffix = "stale".to_string();
    engine.composition.preedit_candidates = vec!["stale".to_string()];
    engine.composition.preedit_replacement_targets = vec![Some("stale".to_string())];
    engine.composition.preedit_candidate_index = 0;
    engine.composition.preedit_display_only_pending = true;
    engine.composition.preedit_dirty = true;
    engine.composition.pending_display_frame = engine.capture_input_frame_identity();
    engine.arm_pending_ime_completion_learning(
        "seed context".to_string(),
        "seed".to_string(),
        "seeded".to_string(),
        true,
    );
    if reset_choreography {
        reset_to_unknown_start_with_one_preedit_clear(&mut harness, &mut engine).await;
        let visible_tail = format!(
            "{}{}",
            test_prefix.unwrap_or_default(),
            engine.committed_tail.buffer
        );
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible_tail).await;
        assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
        let emitter =
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap();
        let token = engine.live_context_token().expect("post-Reset live token");
        let mut bridge_output = engine.begin_context_bridge_output(Some(&token));
        let delegation = bridge_output
            .manual_toggle_active_text_target(&mut crate::output::EngineOutput::legacy(&emitter))
            .await
            .unwrap();
        assert_eq!(delegation, None);
        assert!(bridge_output.exact_manual_toggle_handoff_is_live());
        bridge_output.complete();
        drop(bridge_output);
        no_legacy_output(&mut harness).await;
        assert!(engine.context_reset_rereceipt.is_none());
        assert!(engine.exact_manual_toggle_handoff_is_live());
        assert!(!engine.context_word_is_known());
        engine.set_layout_is_ru(target_layout_is_ru);
    } else {
        engine.set_layout_is_ru(target_layout_is_ru);
        engine.prepare_exact_manual_toggle_layout_handoff();
    }
    let epoch = engine.committed_tail.epoch;
    assert!(engine.arm_exact_manual_toggle_autocorrect_suppression(
        expected_suffix,
        epoch,
        TARGET_PATH,
        target_layout_is_ru,
    ));
    assert!(engine.composition.preedit_suffix.is_empty());
    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(engine.composition.preedit_replacement_targets.is_empty());
    assert!(engine.composition.pending_display_frame.is_none());
    assert!(engine.committed_tail.pending_completion_learning.is_none());
    (harness, engine)
}

pub(super) async fn legacy_effects(harness: &mut Harness) -> Vec<Message> {
    // FIFO transport marker proves absence without a sleep or queue polling.
    harness
        .connection
        .emit_signal(None::<&str>, TARGET_PATH, "org.lay.Proof", "Reached", &())
        .await
        .unwrap();
    bounded(async {
        let mut effects = Vec::new();
        loop {
            let next = next_peer_message(&mut harness.peer).await;
            if next
                .header()
                .interface()
                .map(|interface| interface.as_str())
                == Some("org.lay.Proof")
            {
                assert_eq!(next.header().member().unwrap().as_str(), "Reached");
                return effects;
            }
            assert_eq!(
                next.header().message_type(),
                Type::Signal,
                "unexpected peer message: {next:?}"
            );
            assert_eq!(
                next.header().interface().unwrap().as_str(),
                ENGINE_INTERFACE
            );
            effects.push(next);
        }
    })
    .await
}

async fn no_legacy_output(harness: &mut Harness) {
    assert!(legacy_effects(harness).await.is_empty());
}

async fn expect_one_empty_preedit_clear(harness: &mut Harness) {
    let effects = legacy_effects(harness).await;
    assert_eq!(effects.len(), 2, "one clear update plus one hide");
    assert_eq!(
        effects[0].header().member().unwrap().as_str(),
        "UpdatePreeditText"
    );
    let update_body = effects[0].body();
    let (text, cursor, visible, mode) = update_body
        .deserialize::<(zbus::Variant<'_>, u32, bool, u32)>()
        .unwrap();
    assert_eq!(
        crate::ibus_interface::ibus_text_value_to_string(&text),
        Some(String::new())
    );
    assert_eq!((cursor, visible, mode), (0, false, 0));
    assert_eq!(
        effects[1].header().member().unwrap().as_str(),
        "HidePreeditText"
    );
}

fn replay_keyval(ch: char) -> u32 {
    if ch.is_ascii() {
        ch as u32
    } else {
        0x0100_0000 | ch as u32
    }
}

#[test]
fn td121_native_engine_dispatch_preserves_burst_order_and_exact_replay() {
    zbus::block_on(bounded(async {
        let source = "ghbdtnghbdtn";
        let (mut harness, engine) = armed_exact_replay(source, source, true, true).await;
        let scope = match engine.committed_tail.autocorrect_suppression.as_ref() {
            Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => scope.clone(),
            _ => panic!("actual exact replay must be armed"),
        };
        let path = engine.path.clone();
        let initial_epoch = engine.committed_tail.epoch;
        harness
            .connection
            .object_server()
            .at(path.as_str(), engine)
            .await
            .unwrap();
        let iface = harness
            .connection
            .object_server()
            .interface::<_, LayIbusEngine>(path.as_str())
            .await
            .unwrap();
        let held = iface.get_mut().await;
        let keys = std::iter::repeat_n((KEY_BACKSPACE, 14), source.chars().count())
            .chain(scope.replacement.chars().map(|ch| (replay_keyval(ch), 30)));
        let events: Vec<(u32, u32, u32)> = keys
            .flat_map(|(keyval, keycode)| {
                [0, RELEASE_MASK].map(move |state| (keyval, keycode, state))
            })
            .collect();
        assert_eq!(events.len(), 48);
        let mut expected_serials = Vec::new();
        for (offset, event) in events.iter().enumerate() {
            let serial = 24_000 + offset as u32;
            expected_serials.push(serial);
            let message = Message::method_call(path.as_str(), "ProcessKeyEvent")
                .interface(ENGINE_INTERFACE)
                .sender(DISPATCH_SENDER)
                .serial(std::num::NonZeroU32::new(serial).unwrap())
                .build(event)
                .unwrap();
            harness.peer.connection.send(&message).await.unwrap();
            assert!(harness.observer.process_next().await.unwrap());
        }
        // The existing object write guard creates real dispatcher backpressure.
        // Ingress has observed the entire bounded burst without executing it.
        assert_eq!(held.committed_tail.buffer, source);
        assert_eq!(
            harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .unsettled
                .len(),
            48
        );
        drop(held);
        let mut received_serials = Vec::new();
        let mut handled = Vec::new();
        let mut effects = Vec::new();
        while received_serials.len() < expected_serials.len() {
            let message = next_peer_message(&mut harness.peer).await;
            match message.header().message_type() {
                Type::MethodReturn => {
                    received_serials.push(message.header().reply_serial().unwrap().get());
                    handled.push(message.body().deserialize::<bool>().unwrap());
                }
                Type::Signal => effects.push(message.header().member().unwrap().to_string()),
                other => panic!(
                    "unexpected dispatcher message: {other:?} serial={:?} error={:?} body={:?}",
                    message.header().reply_serial(),
                    message.header().error_name(),
                    message.body().deserialize::<String>(),
                ),
            }
        }
        let engine = iface.get().await;
        assert_eq!(
            received_serials, expected_serials,
            "actual dispatch must preserve receive order; tail={:?} effects={effects:?}",
            engine.committed_tail.buffer
        );
        assert!(
            handled.iter().all(|handled| !handled),
            "native replay is observe-only"
        );
        assert!(
            effects.is_empty(),
            "native replay must not emit IME text: {effects:?}"
        );
        assert_eq!(engine.committed_tail.buffer, scope.replacement);
        assert_eq!(engine.committed_tail.epoch, initial_epoch + 24);
        assert!(!engine.context_word_is_known());
        assert!(engine.committed_tail.pending_completion_learning.is_none());
        assert!(harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .unsettled
            .is_empty());
    }));
}

async fn exact_replay_surrounding_receipt(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    visible: &str,
) {
    let cursor = visible.chars().count() as u32;
    engine
        .set_surrounding_text(
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap(),
            crate::text::make_ibus_text(visible.to_string()),
            cursor,
            cursor,
        )
        .await
        .unwrap();
    no_legacy_output(harness).await;
}

async fn reset_to_unknown_start_with_one_preedit_clear(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
) {
    // The trace places Reset immediately after the final native edit. Bind the
    // fixture's recency precondition to this modeled callback so harness work
    // between callbacks cannot consume the production window.
    assert!(engine.committed_tail.last_input_at.is_some());
    engine.committed_tail.last_input_at = Some(Instant::now());
    let reset = method_message(
        DISPATCH_SENDER,
        21_020,
        TARGET_PATH,
        ENGINE_INTERFACE,
        "Reset",
    );
    send_manually_dispatched_callback(&mut harness.peer, &reset, TARGET_PATH, ENGINE_INTERFACE)
        .await;
    assert!(bounded(harness.observer.process_next()).await.unwrap());
    engine
        .reset(
            reset.header(),
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap(),
        )
        .await
        .unwrap();
    expect_one_empty_preedit_clear(harness).await;
    assert!(!engine.context_word_is_known());
    assert!(engine.context_reset_rereceipt.is_some());
}

async fn text_free_owned_soft_reset(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    serial: u32,
) {
    // This Reset is the next modeled callback after exact replay. Rebind only
    // the fixture clock; the runtime deadline and reset logic stay unchanged.
    assert!(engine.committed_tail.last_input_at.is_some());
    engine.committed_tail.last_input_at = Some(Instant::now());
    let reset = method_message(
        DISPATCH_SENDER,
        serial,
        TARGET_PATH,
        ENGINE_INTERFACE,
        "Reset",
    );
    send_manually_dispatched_callback(&mut harness.peer, &reset, TARGET_PATH, ENGINE_INTERFACE)
        .await;
    assert!(bounded(harness.observer.process_next()).await.unwrap());
    engine
        .reset(
            reset.header(),
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap(),
        )
        .await
        .unwrap();
    no_legacy_text_output(harness).await;
}

async fn run_exact_replay(
    tail: &str,
    expected_suffix: &str,
    target_layout_is_ru: bool,
    reset_to_unknown_start: bool,
) -> (Harness, LayIbusEngine, String) {
    let (mut harness, mut engine) = armed_exact_replay(
        tail,
        expected_suffix,
        target_layout_is_ru,
        reset_to_unknown_start,
    )
    .await;
    let scope = match engine.committed_tail.autocorrect_suppression.as_ref() {
        Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => scope.clone(),
        _ => panic!("exact replay must be armed"),
    };
    let mut unhandled_callback_sink = scope.original_tail.clone();
    let base_epoch = scope.epoch;
    let mut serial = 21_030;
    let mut initial_preedit_cleared = reset_to_unknown_start;
    if reset_to_unknown_start {
        engine.config.auto_replace = true;
        engine.config.nanda_precognition = true;
        engine.reset_precognition_causal_counts();
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &unhandled_callback_sink).await;
        assert!(engine.capture_observed_suffix_display_frame().is_some());
    }
    for _ in 0..scope.original_suffix.chars().count() {
        assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await);
        unhandled_callback_sink.pop();
        assert_eq!(engine.committed_tail.buffer, unhandled_callback_sink);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK,
            )
            .await
        );
        if initial_preedit_cleared {
            no_legacy_output(&mut harness).await;
        } else {
            expect_one_empty_preedit_clear(&mut harness).await;
            initial_preedit_cleared = true;
        }
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &unhandled_callback_sink).await;
        if reset_to_unknown_start
            && !unhandled_callback_sink.is_empty()
            && !unhandled_callback_sink.ends_with(char::is_whitespace)
        {
            assert!(engine.capture_observed_suffix_display_frame().is_some());
        }
        serial += 2;
    }
    for ch in scope.replacement.chars() {
        let keyval = replay_keyval(ch);
        let keycode = if ch == ' ' { 57 } else { 30 };
        let shifted = ch.is_uppercase();
        if shifted {
            assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_LEFT_SHIFT, 42, 0,).await);
            assert!(engine.exact_replay_quarantine_active());
            serial += 1;
        }
        let modifier_state = u32::from(shifted);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial,
                keyval,
                keycode,
                modifier_state,
            )
            .await
        );
        unhandled_callback_sink.push(ch);
        assert_eq!(engine.committed_tail.buffer, unhandled_callback_sink);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                keyval,
                keycode,
                RELEASE_MASK | modifier_state,
            )
            .await
        );
        if shifted {
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 2,
                    KEY_LEFT_SHIFT,
                    42,
                    RELEASE_MASK,
                )
                .await
            );
            serial += 1;
        }
        no_legacy_output(&mut harness).await;
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &unhandled_callback_sink).await;
        if reset_to_unknown_start
            && !unhandled_callback_sink.is_empty()
            && !unhandled_callback_sink.ends_with(char::is_whitespace)
        {
            assert!(engine.capture_observed_suffix_display_frame().is_some());
        }
        serial += 2;
    }
    assert_eq!(
        engine.committed_tail.epoch,
        base_epoch
            .wrapping_add(scope.original_suffix.chars().count() as u64)
            .wrapping_add(scope.replacement.chars().count() as u64)
    );
    assert!(engine.exact_replay_quarantine_active());
    assert!(engine.composition.preedit_suffix.is_empty());
    assert!(engine.composition.preedit_candidates.is_empty());
    assert!(engine.composition.preedit_replacement_targets.is_empty());
    assert!(engine.composition.pending_display_frame.is_none());
    assert!(engine.committed_tail.pending_completion_learning.is_none());
    assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
    if reset_to_unknown_start {
        assert_eq!(engine.precognition_causal_counts(), (0, 0));
    }
    (harness, engine, unhandled_callback_sink)
}

pub(super) async fn no_legacy_text_output(harness: &mut Harness) {
    for effect in legacy_effects(harness).await {
        assert!(matches!(
            effect.header().member().unwrap().as_str(),
            "UpdatePreeditText"
                | "UpdatePreeditTextWithMode"
                | "ShowPreeditText"
                | "HidePreeditText"
                | "RequireSurroundingText"
        ));
    }
}

#[test]
fn ordinary_unknown_start_input_reaches_the_precognition_schedule_probe() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.nanda_precognition = true;
        start_source_free_unknown(&mut harness, &mut engine).await;
        assert!(!engine.context_word_is_known());
        engine.reset_precognition_causal_counts();

        let input_mode_before_key = engine.layout_gesture.layout_is_ru;
        assert!(legacy_key(&mut harness, &mut engine, 20_900, 'g' as u32, 34, 0).await);
        expect_legacy_commit(&mut harness.peer, &engine, input_mode_before_key).await;
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                20_901,
                'g' as u32,
                34,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        exact_replay_surrounding_receipt(&mut harness, &mut engine, "g").await;
        assert!(engine.capture_observed_suffix_display_frame().is_some());
        assert_eq!(engine.precognition_causal_counts(), (1, 0));
        engine.cancel_precognition_display_generation();
    });
}

#[test]
fn td121_text_free_soft_reset_during_exact_replay_preserves_progress_epoch() {
    zbus::block_on(async {
        let mut observed = Vec::new();
        for (tail, target_layout_is_ru, reset_to_unknown_start, reset_count) in [
            ("ghbdtn", true, true, 2usize),
            ("привет ", false, false, 1usize),
        ] {
            let (mut harness, mut engine) =
                armed_exact_replay(tail, tail, target_layout_is_ru, reset_to_unknown_start).await;
            let scope = match engine.committed_tail.autocorrect_suppression.as_ref() {
                Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => scope.clone(),
                _ => panic!("truthful exact replay scope"),
            };
            assert_eq!(scope.original_suffix, tail);
            assert_eq!(scope.original_tail, engine.committed_tail.buffer);
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &scope.original_tail).await;
            if reset_to_unknown_start {
                let word_scope = engine
                    .context_word_scope
                    .as_ref()
                    .expect("exact replay has a current word scope");
                assert_eq!(
                    word_scope.lineage().completeness,
                    WordCompleteness::UnknownStart
                );
                assert_eq!(
                    word_scope.lineage().observed_suffix_chars,
                    tail.chars().count() as u32,
                );
                assert!(engine
                    .context_token
                    .as_ref()
                    .expect("exact replay has a live token")
                    .matches_word_scope(word_scope));
            }
            let base_epoch = engine.committed_tail.epoch;
            let mut expected_tail = scope.original_tail;
            let mut native_delete_presses = 0;
            let mut text_free_reset_epochs = Vec::new();
            let mut release_pairs_match = true;
            let mut serial = 21_300;

            for reset_index in 0..=reset_count {
                let press_handled =
                    legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await;
                native_delete_presses += usize::from(!press_handled);
                no_legacy_text_output(&mut harness).await;
                if !press_handled {
                    expected_tail.pop();
                }

                if reset_index < reset_count {
                    let epoch_before_reset = engine.committed_tail.epoch;
                    text_free_owned_soft_reset(&mut harness, &mut engine, serial + 1).await;
                    let epoch_after_reset = engine.committed_tail.epoch;
                    text_free_reset_epochs.push((epoch_before_reset, epoch_after_reset));
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &expected_tail)
                        .await;
                }
                let release_handled = legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 2,
                    KEY_BACKSPACE,
                    14,
                    RELEASE_MASK,
                )
                .await;
                no_legacy_text_output(&mut harness).await;
                release_pairs_match &= release_handled == press_handled;
                serial += 3;
            }

            let expected_distance = reset_count + 1;
            let actual_distance = engine.committed_tail.epoch.wrapping_sub(base_epoch) as usize;
            observed.push((
                tail.to_string(),
                base_epoch,
                text_free_reset_epochs,
                expected_distance,
                actual_distance,
                native_delete_presses,
                release_pairs_match,
                engine.committed_tail.buffer.clone(),
                expected_tail,
            ));
        }
        assert!(
            observed.iter().all(
                |(
                    _,
                    _,
                    reset_epochs,
                    expected_distance,
                    actual_distance,
                    native,
                    releases,
                    actual,
                    expected,
                )| {
                    reset_epochs.iter().all(|(before, after)| before == after)
                        && actual_distance == expected_distance
                        && native == expected_distance
                        && *releases
                        && actual == expected
                }
            ),
            "text-free owned Resets must not consume exact replay progress: {observed:?}",
        );
    });
}

#[test]
fn td121_soft_reset_does_not_preserve_invalid_exact_replay_scopes() {
    zbus::block_on(async {
        for (invalidation, publishes) in [
            ("owner", true),
            ("path", false),
            ("selection", true),
            ("composition", true),
            ("expired", true),
        ] {
            let (mut harness, mut engine) =
                armed_exact_replay("ghbdtn", "ghbdtn", true, false).await;
            match invalidation {
                "owner" => {
                    engine.client_context.runtime_owner_lease_identity = engine
                        .client_context
                        .runtime_owner_lease_identity
                        .wrapping_add(1);
                }
                "path" => {
                    engine.path = "/io/github/radislabus_star/LayIme/engine/stale".to_string()
                }
                "selection" => {
                    engine.client_context.surrounding_text_snapshot =
                        Some(SurroundingTextSnapshot::new("ghbdtn".to_string(), 6, 5));
                }
                "composition" => engine.composition.buffer = "active".to_string(),
                "expired" => {
                    let expired = match engine.committed_tail.autocorrect_suppression.as_mut() {
                        Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => {
                            scope.expires_at = Instant::now() - Duration::from_millis(1);
                            scope.clone()
                        }
                        _ => panic!("active exact replay scope"),
                    };
                    engine.shared.lock().unwrap().autocorrect_suppression = Some(
                        crate::protocol::AutocorrectSuppression::ExactReplay(expired),
                    );
                }
                _ => unreachable!(),
            }
            assert!(!engine.exact_replay_quarantine_active(), "{invalidation}");
            let epoch = engine.committed_tail.epoch;
            let tail = engine.committed_tail.buffer.clone();
            let shared_before = (invalidation == "path").then(|| {
                let shared = engine.shared.lock().unwrap();
                (
                    shared.active_path.clone(),
                    shared.handoff_tail_epoch,
                    shared.handoff_tail_buffer.clone(),
                )
            });
            text_free_owned_soft_reset(&mut harness, &mut engine, 21_400).await;
            assert_eq!(engine.committed_tail.buffer, tail, "{invalidation}");
            assert!(!engine.exact_replay_quarantine_active(), "{invalidation}");
            assert_eq!(
                engine.committed_tail.epoch,
                epoch.wrapping_add(u64::from(publishes)),
                "{invalidation}",
            );
            if let Some(expected) = shared_before {
                let shared = engine.shared.lock().unwrap();
                assert_eq!(
                    (
                        shared.active_path.clone(),
                        shared.handoff_tail_epoch,
                        shared.handoff_tail_buffer.clone(),
                    ),
                    expected,
                    "stale path cannot mutate current shared ownership",
                );
            }
        }
    });
}

#[test]
fn td121_completed_unknown_replay_exports_tail_before_the_next_manual_toggle() {
    zbus::block_on(async {
        let (mut harness, engine, replayed) =
            run_exact_replay("ghbdtn", "ghbdtn", true, true).await;
        let path = engine.path.clone();
        let (engine, visible_tail) =
            super::residuals::cycle09_visible_tail(&mut harness, engine).await;
        let visible_tail_is_authoritative =
            super::residuals::cycle09_tail_is_authoritative(&visible_tail, &path, true, &replayed);
        let (_engine, next_manual_toggle) =
            super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
        assert!(
            visible_tail_is_authoritative && next_manual_toggle == Ok((3, false)),
            "completed UnknownStart replay must export its exact tail before the queued toggle: visible_tail={visible_tail:?} next_manual_toggle={next_manual_toggle:?}",
        );
    });
}

#[test]
fn td121_firefox_coarse_reset_receipts_separate_readout_from_replay_confirmation() {
    zbus::block_on(async {
        for (tail, reset_choreography) in [("ghbdtn", true), ("ghbdtn ", false)] {
            let (mut harness, mut engine) =
                armed_exact_replay(tail, tail, true, reset_choreography).await;
            let scope = match engine.committed_tail.autocorrect_suppression.as_ref() {
                Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => scope.clone(),
                _ => panic!("exact replay must be armed"),
            };
            let retained_prefix = scope
                .original_tail
                .strip_suffix(&scope.original_suffix)
                .unwrap();
            let expected_tail = format!("{retained_prefix}{}", scope.replacement);
            let mut serial = 21_500;

            for index in 0..scope.original_suffix.chars().count() {
                assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await);
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        KEY_BACKSPACE,
                        14,
                        RELEASE_MASK,
                    )
                    .await
                );
                if index == 0 && !reset_choreography {
                    expect_one_empty_preedit_clear(&mut harness).await;
                } else {
                    no_legacy_output(&mut harness).await;
                }
                serial += 2;
                if index == 2 {
                    text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
                    serial += 1;
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "ghbdt").await;
                    if reset_choreography {
                        // This is an already observed deletion surface. Its
                        // retained provenance remains inert during replay.
                        assert!(engine
                            .context_reset_rereceipt
                            .as_ref()
                            .is_some_and(|pending| !pending.confirmed));
                    } else {
                        // The fixture's unchanged leading prefix is missing.
                        assert!(engine.context_reset_rereceipt.is_none());
                    }
                    assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                    assert!(engine.capture_observed_suffix_display_frame().is_none());
                }
            }
            assert_eq!(engine.committed_tail.buffer, retained_prefix);
            text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
            serial += 1;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, retained_prefix).await;

            for ch in scope.replacement.chars() {
                let keyval = replay_keyval(ch);
                let keycode = if ch == ' ' { 57 } else { 30 };
                assert!(!legacy_key(&mut harness, &mut engine, serial, keyval, keycode, 0).await);
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        keyval,
                        keycode,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
                serial += 2;
            }
            assert_eq!(engine.committed_tail.buffer, expected_tail);

            // The live timeout may precede the final Reset. At this separate stage
            // every positive VisibleTailV3 admission lane is still false, and the
            // mirrored keys have emitted no IME text effect.
            assert_eq!(engine.context_word_is_known(), tail.ends_with(' '));
            assert!(!engine.context_exact_manual_handoff_bounds_unknown_suffix());
            assert!(!engine.context_observed_suffix_exact_manual_handoff_allowed());
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            no_legacy_output(&mut harness).await;

            text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
            assert!(engine.context_reset_rereceipt.is_some());
            assert!(!engine.context_observed_suffix_exact_manual_handoff_allowed());
            let (mut engine, passive) =
                super::residuals::cycle09_visible_tail(&mut harness, engine).await;
            assert_eq!(passive.as_ref().unwrap().0, "passive:unknown-context");
            assert!(passive.as_ref().unwrap().1.is_empty());

            exact_replay_surrounding_receipt(&mut harness, &mut engine, &expected_tail).await;
            assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            assert!(!engine.context_observed_suffix_exact_manual_handoff_allowed());
            let (engine, confirmed) =
                super::residuals::cycle09_visible_tail(&mut harness, engine).await;
            assert!(super::residuals::cycle09_tail_is_authoritative(
                &confirmed,
                &engine.path,
                true,
                &expected_tail,
            ));
            assert!(
                engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "readout must not consume the confirmed one-shot mutation receipt"
            );
            let (_engine, toggle) =
                super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            assert_eq!(
                toggle,
                Ok((3, false)),
                "confirmed rereceipt permits mutation"
            );
        }
    });
}

async fn td121_observe_reset_batch(harness: &mut Harness, count: u32) -> Vec<Message> {
    let mut messages = Vec::new();
    for index in 0..count {
        let reset = method_message(
            DISPATCH_SENDER,
            22_000 + index,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "Reset",
        );
        send_manually_dispatched_callback(&mut harness.peer, &reset, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        assert!(bounded(harness.observer.process_next()).await.unwrap());
        messages.push(reset);
    }
    messages
}

async fn td121_deliver_observed_reset(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    reset: &Message,
) {
    engine
        .reset(
            reset.header(),
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap(),
        )
        .await
        .unwrap();
    no_legacy_text_output(harness).await;
}

#[test]
fn td121_batched_reset_callbacks_retain_provenance_until_final_exact_receipt() {
    zbus::block_on(async {
        let mut outcomes = Vec::new();
        for (tail, suffix, reset_choreography) in [
            ("ghbdtn", "ghbdtn", true),
            ("prefix ghbdtn ", "ghbdtn ", false),
        ] {
            for count in [2, 3, 5] {
                let (mut harness, mut engine, replayed) =
                    run_exact_replay(tail, suffix, true, reset_choreography).await;
                text_free_owned_soft_reset(&mut harness, &mut engine, 21_990).await;
                let length = replayed.chars().count();
                let prior: String = replayed.chars().take(length - count as usize).collect();
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &prior).await;
                let resets = td121_observe_reset_batch(&mut harness, count).await;
                let mut retained = Vec::new();
                for (index, reset) in resets.iter().enumerate() {
                    td121_deliver_observed_reset(&mut harness, &mut engine, reset).await;
                    retained.push(engine.context_reset_rereceipt.is_some());
                    assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                    let visible: String = replayed
                        .chars()
                        .take(length - resets.len() + index + 1)
                        .collect();
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible).await;
                    if index + 1 != resets.len() {
                        assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                        let (returned, visible) =
                            super::residuals::cycle09_visible_tail(&mut harness, engine).await;
                        engine = returned;
                        assert_eq!(visible.as_ref().unwrap().0, "passive:unknown-context");
                        assert!(visible.as_ref().unwrap().1.is_empty());
                        assert!(engine.committed_tail.pending_completion_learning.is_none());
                        assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
                        no_legacy_output(&mut harness).await;
                    }
                }
                let exact = engine.context_reset_rereceipt_exact_manual_handoff_allowed();
                let (engine, visible) =
                    super::residuals::cycle09_visible_tail(&mut harness, engine).await;
                let authoritative = super::residuals::cycle09_tail_is_authoritative(
                    &visible,
                    &engine.path,
                    true,
                    &replayed,
                );
                let (_engine, toggle) =
                    super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
                outcomes.push((tail, count, retained, exact, authoritative, toggle));
            }
        }
        assert!(
            outcomes
                .iter()
                .all(|(_, _, retained, exact, authoritative, toggle)| retained
                    .iter()
                    .all(|value| *value)
                    && *exact
                    && *authoritative
                    && *toggle == Ok((3, false))),
            "batched callback outcomes: {outcomes:?}"
        );
    });
}

#[test]
fn td121_batched_reset_callbacks_cannot_restore_invalidated_provenance() {
    zbus::block_on(async {
        for gap in [
            "text",
            "selection",
            "focus_out",
            "owner",
            "capabilities",
            "duplicate_ingress",
        ] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay("ghbdtn", "ghbdtn", true, true).await;
            text_free_owned_soft_reset(&mut harness, &mut engine, 21_990).await;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, "п").await;
            let resets = td121_observe_reset_batch(&mut harness, 3).await;
            td121_deliver_observed_reset(&mut harness, &mut engine, &resets[0]).await;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, "прив").await;
            assert!(engine.context_reset_rereceipt.is_some());
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            match gap {
                "text" => {
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "unrelated").await;
                }
                "selection" => {
                    super::residuals::surrounding_receipt(&mut harness, &mut engine, "прив", 4, 3)
                        .await;
                }
                "focus_out" => {
                    super::residuals::actual_focus_out(&mut harness, &mut engine, 22_010).await;
                }
                "owner" => {
                    super::residuals::global_engine_changed(&mut harness, 22_010, "foreign-ime")
                        .await;
                }
                "capabilities" => engine.set_client_capabilities(1 | 1 << 3),
                "duplicate_ingress" => {
                    send_manually_dispatched_callback(
                        &mut harness.peer,
                        &resets[0],
                        TARGET_PATH,
                        ENGINE_INTERFACE,
                    )
                    .await;
                    assert!(matches!(
                        bounded(harness.observer.process_next()).await,
                        Err(AdapterError::Denied)
                    ));
                }
                _ => unreachable!(),
            }
            for reset in &resets[1..] {
                td121_deliver_observed_reset(&mut harness, &mut engine, reset).await;
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
                assert!(
                    !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                    "{gap}"
                );
                assert!(engine.committed_tail.pending_completion_learning.is_none());
                assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
            }
            if gap == "duplicate_ingress" {
                // The real duplicate ingress cancelled the observer. Exercise
                // the bridge's denial without a live-observer-only helper.
                let bridge = crate::bridge::LayImeBridge {
                    ibus_connection: harness.connection.clone(),
                    shared: engine.shared.clone(),
                    context_admission_required: true,
                    admission: Some(harness.adapter.clone()),
                };
                no_legacy_text_output(&mut harness).await;
                let nonce = harness.adapter.shared.next_nonce.load(Ordering::Acquire);
                let visible = bounded(bridge.visible_tail_v3_inner()).await;
                let toggle = bounded(bridge.manual_toggle_v3_inner()).await;
                super::residuals::assert_cancelled_bridge_quiet(&mut harness, nonce).await;
                let denied = "org.freedesktop.DBus.Error.Failed: metadata observer cancelled";
                assert_eq!(
                    visible.map_err(|error| error.to_string()),
                    Err(denied.into())
                );
                assert_eq!(
                    toggle.map_err(|error| error.to_string()),
                    Err(denied.into())
                );
                no_legacy_text_output(&mut harness).await;
                continue;
            }
            let (engine, visible) =
                super::residuals::cycle09_visible_tail(&mut harness, engine).await;
            assert!(
                !super::residuals::cycle09_tail_is_authoritative(
                    &visible,
                    &engine.path,
                    true,
                    &replayed,
                ),
                "{gap}"
            );
            let (_engine, toggle) =
                super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            assert_ne!(toggle, Ok((3, false)), "{gap}");
            no_legacy_text_output(&mut harness).await;
        }
    });
}

#[test]
fn td121_completed_replay_delayed_client_surfaces_require_final_exact_receipt() {
    zbus::block_on(async {
        for (tail, suffix, reset_choreography) in [
            ("ghbdtn", "ghbdtn", true),
            ("prefix ghbdtn ", "ghbdtn ", false),
        ] {
            for source_prefixes in [true, false] {
                let (mut harness, mut engine, replayed) =
                    run_exact_replay(tail, suffix, true, reset_choreography).await;
                text_free_owned_soft_reset(&mut harness, &mut engine, 21_800).await;
                assert!(engine.context_reset_rereceipt.is_some());
                let original = match engine.committed_tail.autocorrect_suppression.as_ref() {
                    Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => {
                        scope.original_tail.clone()
                    }
                    _ => panic!("completed replay retains its scope"),
                };
                let prior = if source_prefixes {
                    &original
                } else {
                    &replayed
                };
                let length = prior.chars().count();
                for count in [length - 1, length - 1, length - 2] {
                    let delayed: String = prior.chars().take(count).collect();
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &delayed).await;
                    assert!(engine.context_reset_rereceipt.is_some(),
                        "completed replay predecessor lost: source_prefixes={source_prefixes} count={count}");
                    assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                    let (returned, visible) =
                        super::residuals::cycle09_visible_tail(&mut harness, engine).await;
                    engine = returned;
                    assert_eq!(visible.as_ref().unwrap().0, "passive:unknown-context");
                    assert!(visible.as_ref().unwrap().1.is_empty());
                    no_legacy_text_output(&mut harness).await;
                }
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
                assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                let (engine, visible) =
                    super::residuals::cycle09_visible_tail(&mut harness, engine).await;
                assert!(super::residuals::cycle09_tail_is_authoritative(
                    &visible,
                    &engine.path,
                    true,
                    &replayed,
                ));
                let (_engine, toggle) =
                    super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
                assert_eq!(toggle, Ok((3, false)));
            }
        }
    });
}

#[test]
fn td121_completed_replay_prior_surface_cannot_hide_contradiction() {
    zbus::block_on(async {
        for gap in [
            "text",
            "selection",
            "cursor",
            "owner",
            "shared_scope",
            "focus_out",
            "printable",
        ] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay("ghbdtn", "ghbdtn", true, true).await;
            text_free_owned_soft_reset(&mut harness, &mut engine, 21_850).await;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, "ghbdt").await;
            assert!(engine.context_reset_rereceipt.is_some());
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            match gap {
                "text" => {
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "unrelated").await;
                }
                "selection" => {
                    super::residuals::surrounding_receipt(&mut harness, &mut engine, "ghbd", 4, 3)
                        .await;
                }
                "cursor" => {
                    super::residuals::surrounding_receipt(&mut harness, &mut engine, "ghbd", 3, 3)
                        .await;
                }
                "owner" => {
                    super::residuals::global_engine_changed(&mut harness, 21_860, "foreign-ime")
                        .await;
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "ghbd").await;
                }
                "shared_scope" => {
                    engine.shared.lock().unwrap().autocorrect_suppression = None;
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "ghbd").await;
                }
                "focus_out" => {
                    super::residuals::actual_focus_out(&mut harness, &mut engine, 21_861).await;
                }
                "printable" => {
                    let input_mode_before_key = engine.layout_gesture.layout_is_ru;
                    assert!(legacy_key(&mut harness, &mut engine, 21_862, 'ф' as u32, 30, 0).await);
                    expect_legacy_commit(&mut harness.peer, &engine, input_mode_before_key).await;
                    assert!(engine.committed_tail.buffer.ends_with('ф'));
                    assert!(
                        legacy_key(
                            &mut harness,
                            &mut engine,
                            21_863,
                            'ф' as u32,
                            30,
                            RELEASE_MASK,
                        )
                        .await
                    );
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "ghbd").await;
                }
                _ => unreachable!(),
            }
            assert!(engine.context_reset_rereceipt.is_none(), "{gap}");
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{gap}"
            );
            let (_engine, toggle) =
                super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            if gap == "focus_out" {
                assert_eq!(
                    toggle,
                    Err("org.freedesktop.DBus.Error.Failed: context admission denied".to_string()),
                );
            } else {
                assert_eq!(toggle, Ok((0, false)), "{gap}");
            }
            no_legacy_text_output(&mut harness).await;
        }
    });
}

#[test]
fn td121_completed_replay_preserved_prefix_and_consumed_receipt_are_not_rearmed() {
    zbus::block_on(async {
        for gap in ["changed_prefix", "short_prefix", "confirmed", "consumed"] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay("prefix ghbdtn ", "ghbdtn ", true, false).await;
            text_free_owned_soft_reset(&mut harness, &mut engine, 21_870).await;
            let prior = " prefix ghbdt";
            exact_replay_surrounding_receipt(&mut harness, &mut engine, prior).await;
            assert!(engine.context_reset_rereceipt.is_some());
            match gap {
                "changed_prefix" | "short_prefix" => {
                    let snapshot = if gap == "changed_prefix" {
                        " changed ghbd"
                    } else {
                        " prefi"
                    };
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, snapshot).await;
                }
                "confirmed" | "consumed" => {
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
                    assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                    if gap == "consumed" {
                        let (returned, toggle) =
                            super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
                        engine = returned;
                        assert_eq!(toggle, Ok((3, false)));
                    }
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, prior).await;
                }
                _ => unreachable!(),
            }
            assert!(engine.context_reset_rereceipt.is_none(), "{gap}");
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            no_legacy_text_output(&mut harness).await;
        }
    });
}

#[test]
fn td121_visible_tail_refuses_unqualified_unknown_suffixes_without_side_effects() {
    zbus::block_on(async {
        for invalidation in [
            "incomplete",
            "mismatched_snapshot",
            "selection",
            "stale_context",
        ] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay("ghbdtn", "ghbdtn", true, true).await;
            match invalidation {
                "incomplete" => {
                    engine.committed_tail.buffer.pop();
                    let incomplete = engine.committed_tail.buffer.clone();
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &incomplete).await;
                }
                "mismatched_snapshot" => {
                    engine.client_context.surrounding_text_snapshot =
                        Some(SurroundingTextSnapshot::new("другой".to_string(), 6, 6));
                }
                "selection" => {
                    engine.client_context.surrounding_text_snapshot =
                        Some(SurroundingTextSnapshot::new(replayed.clone(), 6, 5));
                }
                "stale_context" => {
                    super::residuals::global_engine_changed(&mut harness, 21_410, "foreign-ime")
                        .await;
                }
                _ => unreachable!(),
            }
            if invalidation != "stale_context" {
                assert!(
                    !engine.context_observed_suffix_exact_manual_handoff_allowed(),
                    "{invalidation}",
                );
            }
            let local_suppression = engine.committed_tail.autocorrect_suppression.clone();
            let shared_suppression = engine
                .shared
                .lock()
                .unwrap()
                .autocorrect_suppression
                .clone();
            let pending_learning = engine.committed_tail.pending_completion_learning.is_some();
            let (engine, reply) =
                super::residuals::cycle09_visible_tail(&mut harness, engine).await;
            assert!(
                matches!(reply, Ok((ref state, ref text, _, _, _, ref focus))
                    if state == "passive:unknown-context" && text.is_empty() && focus.is_empty()),
                "{invalidation}: {reply:?}",
            );
            assert_eq!(
                engine.committed_tail.autocorrect_suppression, local_suppression,
                "{invalidation}",
            );
            assert_eq!(
                engine.shared.lock().unwrap().autocorrect_suppression,
                shared_suppression,
                "{invalidation}",
            );
            assert_eq!(
                engine.committed_tail.pending_completion_learning.is_some(),
                pending_learning,
                "{invalidation}",
            );
            assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
        }
    });
}

#[test]
fn exact_replay_unhandled_callback_preserves_six_complete_transactions() {
    zbus::block_on(async {
        for (tail, suffix, target_layout_is_ru, expected, reset_to_unknown_start) in [
            ("ghbdtn", "ghbdtn", true, "привет", true),
            ("Ghbdtn", "Ghbdtn", true, "Привет", false),
            ("привет", "привет", false, "ghbdtn", false),
            ("ghbdtn ", "ghbdtn ", true, "привет ", false),
            ("привет ", "привет ", false, "ghbdtn ", false),
            ("prefix 1ghbdtn", "1ghbdtn", true, "prefix 1привет", false),
        ] {
            let (_harness, engine, unhandled_callback_sink) =
                run_exact_replay(tail, suffix, target_layout_is_ru, reset_to_unknown_start).await;
            let expected_sink = if reset_to_unknown_start {
                expected.to_string()
            } else {
                format!(" {expected}")
            };
            assert_eq!(unhandled_callback_sink, expected_sink);
            assert_eq!(engine.committed_tail.buffer, unhandled_callback_sink);
        }
    });
}

#[test]
fn exact_replay_order_and_visible_glyph_mismatches_revoke_without_text_effect() {
    zbus::block_on(async {
        // Printable before deletion completes.
        let (mut harness, mut engine) = armed_exact_replay("gh", "gh", true, false).await;
        let before = engine.committed_tail.buffer.clone();
        assert!(legacy_key(&mut harness, &mut engine, 21_100, replay_keyval('п'), 34, 0).await);
        assert_eq!(engine.committed_tail.buffer, before);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                21_101,
                replay_keyval('п'),
                34,
                RELEASE_MASK
            )
            .await
        );

        // A command chord is not printable replay authority, even with the expected keysym.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        assert!(!legacy_key(&mut harness, &mut engine, 21_145, KEY_BACKSPACE, 14, 0).await);
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                21_147,
                replay_keyval('п'),
                34,
                1 << 2,
            )
            .await
        );
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                21_148,
                replay_keyval('п'),
                34,
                RELEASE_MASK | 1 << 2,
            )
            .await
        );

        // Duplicate Backspace after the one-character deletion phase.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        assert!(!legacy_key(&mut harness, &mut engine, 21_110, KEY_BACKSPACE, 14, 0).await);
        assert!(legacy_key(&mut harness, &mut engine, 21_112, KEY_BACKSPACE, 14, 0).await);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());

        // Skipped epoch cannot select a textually plausible phase.
        let (mut harness, mut engine) = armed_exact_replay("1g", "1g", true, false).await;
        engine.committed_tail.epoch = engine.committed_tail.epoch.wrapping_add(1);
        assert!(legacy_key(&mut harness, &mut engine, 21_120, KEY_BACKSPACE, 14, 0).await);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
    });
}

#[test]
fn exact_replay_duplicate_and_identity_mismatches_revoke_without_text_effect() {
    zbus::block_on(async {
        // Duplicate first printable while the contour expects its successor.
        let (mut harness, mut engine) = armed_exact_replay("gh", "gh", true, false).await;
        for serial in [21_130, 21_132] {
            assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await);
        }
        assert!(!legacy_key(&mut harness, &mut engine, 21_134, replay_keyval('п'), 34, 0).await);
        let before = engine.committed_tail.buffer.clone();
        assert!(legacy_key(&mut harness, &mut engine, 21_136, replay_keyval('п'), 34, 0).await);
        assert_eq!(engine.committed_tail.buffer, before);
        expect_one_empty_preedit_clear(&mut harness).await;

        // Client-visible keysym wins over a physical keycode that maps to the target glyph.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        assert!(!legacy_key(&mut harness, &mut engine, 21_140, KEY_BACKSPACE, 14, 0).await);
        assert_eq!(engine.physical_char('g' as u32, 34), Some('п'));
        assert_eq!(engine.passthrough_visible_char('g' as u32, 34), Some('g'));
        assert!(legacy_key(&mut harness, &mut engine, 21_142, 'g' as u32, 34, 0).await);
        expect_one_empty_preedit_clear(&mut harness).await;

        // Owner identity change invalidates the immutable lease.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        engine.client_context.runtime_owner_lease_identity = engine
            .client_context
            .runtime_owner_lease_identity
            .wrapping_add(1);
        assert!(legacy_key(&mut harness, &mut engine, 21_150, KEY_BACKSPACE, 14, 0).await);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
    });
}

#[test]
fn exact_replay_active_path_and_expiry_refuse_before_text_effect() {
    zbus::block_on(async {
        // A path change invalidates local replay authority without clearing the
        // still-owned scope for the original engine path.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        let before = engine.committed_tail.buffer.clone();
        engine.path = "/io/github/radislabus_star/LayIme/engine/other".to_string();
        assert!(legacy_key(&mut harness, &mut engine, 21_160, KEY_BACKSPACE, 14, 0).await);
        assert_eq!(engine.committed_tail.buffer, before);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
        assert!(matches!(
            engine
                .shared
                .lock()
                .unwrap()
                .autocorrect_suppression
                .as_ref(),
            Some(crate::protocol::AutocorrectSuppression::ExactReplay(_))
        ));
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                21_161,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;

        // Expiry while deletion is still active rejects rather than retiring
        // the contour as a completed transaction.
        let (mut harness, mut engine) = armed_exact_replay("g", "g", true, false).await;
        let before = engine.committed_tail.buffer.clone();
        let expired = match engine.committed_tail.autocorrect_suppression.as_mut() {
            Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => {
                scope.expires_at = Instant::now() - Duration::from_millis(1);
                scope.clone()
            }
            _ => panic!("active exact replay scope"),
        };
        engine.shared.lock().unwrap().autocorrect_suppression = Some(
            crate::protocol::AutocorrectSuppression::ExactReplay(expired),
        );
        assert!(legacy_key(&mut harness, &mut engine, 21_170, KEY_BACKSPACE, 14, 0).await);
        assert_eq!(engine.committed_tail.buffer, before);
        expect_one_empty_preedit_clear(&mut harness).await;
        assert!(engine.committed_tail.autocorrect_suppression.is_none());
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                21_171,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;
    });
}

#[test]
fn completed_exact_replay_retires_before_ordinary_managed_input() {
    zbus::block_on(async {
        for (tail, suffix, target_layout_is_ru, next) in [
            ("ghbdtn", "ghbdtn", true, 'ф'),
            ("привет ", "привет ", false, 'a'),
        ] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay(tail, suffix, target_layout_is_ru, false).await;
            let snapshot_before_shift = engine.client_context.surrounding_text_snapshot.clone();
            for (serial, state) in [
                (21_190, 0),
                (21_191, RELEASE_MASK),
                (21_192, 0),
                (21_193, RELEASE_MASK),
            ] {
                assert!(
                    !legacy_key(&mut harness, &mut engine, serial, KEY_LEFT_SHIFT, 42, state,)
                        .await
                );
                no_legacy_output(&mut harness).await;
            }
            assert_eq!(
                engine.client_context.surrounding_text_snapshot,
                snapshot_before_shift
            );
            assert!(engine.exact_replay_quarantine_active());
            let keyval = replay_keyval(next);
            assert!(legacy_key(&mut harness, &mut engine, 21_200, keyval, 30, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert_eq!(effects.len(), 1);
            assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
            assert_eq!(engine.committed_tail.buffer, format!("{replayed}{next}"));
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            assert!(legacy_key(&mut harness, &mut engine, 21_201, keyval, 30, RELEASE_MASK).await);
            no_legacy_output(&mut harness).await;
            let native_space_was_visible = engine.composition.preedit_visible;
            let native_space_mode = engine.layout_gesture.layout_is_ru;
            assert!(legacy_key(&mut harness, &mut engine, 21_202, KEY_SPACE, 57, 0).await);
            expect_legacy_managed_space(
                &mut harness,
                &engine,
                native_space_mode,
                native_space_was_visible,
            )
            .await;
            assert_eq!(engine.committed_tail.buffer, format!("{replayed}{next} "));
            assert!(engine.committed_tail.autocorrect_suppression.is_none());
        }
    });
}

async fn replay_prefix_then_reset(
    tail: &str,
    suffix: &str,
    target_ru: bool,
) -> (
    Harness,
    LayIbusEngine,
    crate::protocol::ExactManualToggleSuppression,
    usize,
) {
    let (mut harness, mut engine) = armed_exact_replay(tail, suffix, target_ru, false).await;
    let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
        engine.committed_tail.autocorrect_suppression.clone()
    else {
        panic!("armed exact replay");
    };
    let mut serial = 23_000;
    for _ in scope.original_suffix.chars() {
        assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, 0).await);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_text_output(&mut harness).await;
        serial += 2;
    }
    text_free_owned_soft_reset(&mut harness, &mut engine, 23_100).await;
    assert!(engine.context_reset_rereceipt.is_none());
    let inserted = scope.replacement.chars().count() - 2;
    for (i, ch) in scope.replacement.chars().take(inserted).enumerate() {
        let serial = 23_110 + 2 * i as u32;
        assert!(!legacy_key(&mut harness, &mut engine, serial, replay_keyval(ch), 30, 0,).await);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                replay_keyval(ch),
                30,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_text_output(&mut harness).await;
    }
    text_free_owned_soft_reset(&mut harness, &mut engine, 23_150).await;
    assert!(engine.context_reset_rereceipt.is_some());
    assert!(engine.exact_replay_quarantine_active());
    (harness, engine, scope, inserted)
}

#[test]
fn td121_interleaved_replay_reset_retains_history_through_final_exact_receipt() {
    zbus::block_on(bounded(async {
        let mut results = Vec::new();
        for (tail, suffix, target_ru) in [
            ("ghbdtn", "ghbdtn", true),
            ("ntrcn ", "ntrcn ", true),
            ("prefix ghbdtn ", "ghbdtn ", true),
            ("привет", "привет", false),
            ("текст ", "текст ", false),
            ("prefix привет ", "привет ", false),
        ] {
            let (mut harness, mut engine, scope, inserted) =
                replay_prefix_then_reset(tail, suffix, target_ru).await;
            let predecessor = engine
                .context_reset_rereceipt
                .as_ref()
                .unwrap()
                .predecessor_token
                .clone();
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &scope.unchanged_prefix)
                .await;
            let retained = engine
                .context_reset_rereceipt
                .as_ref()
                .is_some_and(|pending| {
                    !pending.confirmed && pending.predecessor_token == predecessor
                });
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            assert!(engine.capture_observed_suffix_display_frame().is_none());
            no_legacy_text_output(&mut harness).await;
            for (i, ch) in scope.replacement.chars().skip(inserted).enumerate() {
                let serial = 23_160 + 2 * i as u32;
                let code = if ch == ' ' { 57 } else { 30 };
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial,
                        replay_keyval(ch),
                        code,
                        0,
                    )
                    .await
                );
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        replay_keyval(ch),
                        code,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_text_output(&mut harness).await;
            }
            let replayed = format!("{}{}", scope.unchanged_prefix, scope.replacement);
            assert_eq!(engine.committed_tail.buffer, replayed);
            text_free_owned_soft_reset(&mut harness, &mut engine, 23_180).await;
            let late = format!(
                "{}{}",
                scope.unchanged_prefix,
                scope.replacement.chars().next().unwrap()
            );
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &late).await;
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            text_free_owned_soft_reset(&mut harness, &mut engine, 23_182).await;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
            let allowed = engine.context_reset_rereceipt_exact_manual_handoff_allowed();
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            let (returned, snapshot) =
                super::residuals::cycle09_visible_tail(&mut harness, engine).await;
            let authoritative = super::residuals::cycle09_tail_is_authoritative(
                &snapshot,
                &returned.path,
                target_ru,
                &replayed,
            );
            let (_engine, toggle) =
                super::residuals::cycle09_manual_toggle(&mut harness, returned).await;
            results.push((
                tail,
                retained,
                allowed,
                authoritative,
                toggle == Ok((3, false)),
            ));
        }
        assert!(
            results
                .iter()
                .all(|(_, retained, allowed, snapshot, toggle)| *retained
                    && *allowed
                    && *snapshot
                    && *toggle),
            "{results:?}"
        );
        assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
    }));
}

#[test]
fn td121_interleaved_replay_history_rejects_future_or_invalid_surfaces() {
    zbus::block_on(bounded(async {
        for gap in [
            "future",
            "foreign",
            "prefix",
            "selection",
            "cursor",
            "owner",
            "shared_scope",
            "expired",
        ] {
            let (mut harness, mut engine, scope, _) =
                replay_prefix_then_reset("prefix ghbdtn ", "ghbdtn ", true).await;
            let current = engine.committed_tail.buffer.clone();
            let mut snapshot = scope.unchanged_prefix.clone();
            match gap {
                "future" => snapshot.push_str(&scope.replacement),
                "foreign" => snapshot.push_str("unrelated"),
                "prefix" => snapshot = "foreign prefix ".to_string(),
                "owner" => {
                    super::residuals::global_engine_changed(&mut harness, 23_190, "foreign-ime")
                        .await;
                }
                "shared_scope" => engine.shared.lock().unwrap().autocorrect_suppression = None,
                "expired" => {
                    let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
                        engine.committed_tail.autocorrect_suppression.as_mut()
                    else {
                        panic!("incomplete exact replay");
                    };
                    scope.expires_at = Instant::now() - Duration::from_millis(1);
                    engine.shared.lock().unwrap().autocorrect_suppression =
                        engine.committed_tail.autocorrect_suppression.clone();
                }
                _ => {}
            }
            let chars = snapshot.chars().count() as u32;
            let (cursor, anchor) = match gap {
                "selection" => (chars, chars - 1),
                "cursor" => (chars - 1, chars - 1),
                _ => (chars, chars),
            };
            super::residuals::surrounding_receipt(
                &mut harness,
                &mut engine,
                &snapshot,
                cursor,
                anchor,
            )
            .await;
            assert!(engine.context_reset_rereceipt.is_none(), "{gap}");
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{gap}"
            );
            // A later matching snapshot cannot resurrect the rejected receipt.
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &current).await;
            assert!(engine.context_reset_rereceipt.is_none(), "{gap}");
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{gap}"
            );
            no_legacy_text_output(&mut harness).await;
            assert!(engine.committed_tail.pending_completion_learning.is_none());
        }

        // During deletion, a shorter unobserved source prefix is future work.
        let (mut harness, mut engine) =
            armed_exact_replay("prefix ghbdtn ", "ghbdtn ", true, false).await;
        let original = engine.committed_tail.buffer.clone();
        assert!(!legacy_key(&mut harness, &mut engine, 23_200, KEY_BACKSPACE, 14, 0).await);
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                23_201,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_text_output(&mut harness).await;
        let reached = engine.committed_tail.buffer.clone();
        for (text, expected) in [
            (original, true),
            (reached.clone(), true),
            (
                reached.chars().take(reached.chars().count() - 1).collect(),
                false,
            ),
        ] {
            let end = text.chars().count() as u32;
            assert_eq!(
                engine.exact_replay_contains_prior_snapshot(&SurroundingTextSnapshot::new(
                    text, end, end
                ),),
                expected
            );
        }
        assert!(crate::tail_memory::take_accepted_completion_feedback().is_empty());
    }));
}

#[test]
fn td121_aborted_second_exact_capture_does_not_consume_enter() {
    zbus::block_on(bounded(async {
        for (tail, suffix, expired) in [
            ("ghbdtn", "ghbdtn", false),
            ("ntrcn ", "ntrcn ", false),
            ("prefix ghbdtn ", "ghbdtn ", false),
            ("ghbdtn", "ghbdtn", true),
        ] {
            let (mut harness, mut engine, replayed) =
                run_exact_replay(tail, suffix, true, false).await;
            text_free_owned_soft_reset(&mut harness, &mut engine, 22_600).await;
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
            assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            if expired {
                let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
                    engine.committed_tail.autocorrect_suppression.as_mut()
                else {
                    panic!("completed exact scope");
                };
                scope.expires_at = Instant::now() - Duration::from_millis(1);
                engine.shared.lock().unwrap().autocorrect_suppression =
                    engine.committed_tail.autocorrect_suppression.clone();
            }
            assert!(engine.exact_replay_quarantine_active());
            let epoch = engine.committed_tail.epoch;
            let (returned, toggle) =
                super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            engine = returned;
            assert_eq!(toggle, Ok((3, false)));
            assert_eq!(engine.committed_tail.epoch, epoch.wrapping_add(1));
            assert_eq!(engine.committed_tail.buffer, replayed);
            assert!(engine.context_reset_rereceipt.is_none());
            no_legacy_text_output(&mut harness).await;

            // The next capture aborts before arming replay: no second
            // suppression or physical edit occurs. An ordinary Enter must
            // reach the client despite the earlier completed replay.
            let mut client = replayed.clone();
            let handled = legacy_key(
                &mut harness,
                &mut engine,
                22_602,
                crate::protocol::KEY_ENTER,
                28,
                0,
            )
            .await;
            super::residuals::consume_detached_callback_reply(&mut harness.peer, 22_602).await;
            if !handled {
                client.push('\n');
            }
            assert!(!handled, "completed replay consumed Enter for {tail:?}");
            assert_eq!(client, format!("{replayed}\n"));
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    22_603,
                    crate::protocol::KEY_ENTER,
                    28,
                    RELEASE_MASK,
                )
                .await
            );
            super::residuals::consume_detached_callback_reply(&mut harness.peer, 22_603).await;
            no_legacy_text_output(&mut harness).await;
            assert!(engine.committed_tail.pending_completion_learning.is_none());
        }
    }));
}

#[test]
fn td121_next_exact_handoff_cannot_retire_incomplete_or_mismatched_replay() {
    zbus::block_on(bounded(async {
        for incomplete in [true, false] {
            let (mut harness, mut engine) = if incomplete {
                armed_exact_replay("ghbdtn", "ghbdtn", true, false).await
            } else {
                let (harness, engine, _) = run_exact_replay("ghbdtn", "ghbdtn", true, false).await;
                let mut state = engine.shared.lock().unwrap();
                let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
                    state.autocorrect_suppression.as_mut()
                else {
                    panic!("completed shared exact scope");
                };
                scope.epoch = scope.epoch.wrapping_add(1);
                drop(state);
                (harness, engine)
            };
            let local = engine.committed_tail.autocorrect_suppression.clone();
            let shared = engine
                .shared
                .lock()
                .unwrap()
                .autocorrect_suppression
                .clone();
            let before = engine.committed_tail.buffer.clone();
            engine.prepare_exact_manual_toggle_layout_handoff();
            assert_eq!(engine.committed_tail.autocorrect_suppression, local);
            assert_eq!(
                engine.shared.lock().unwrap().autocorrect_suppression,
                shared
            );
            assert_eq!(engine.committed_tail.buffer, before);
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    22_620,
                    crate::protocol::KEY_ENTER,
                    28,
                    0,
                )
                .await
            );
            assert_eq!(engine.committed_tail.buffer, before);
            no_legacy_text_output(&mut harness).await;
            assert!(engine.committed_tail.pending_completion_learning.is_none());
        }
    }));
}

#[test]
fn completed_expired_exact_replay_cannot_consume_the_next_ordinary_key() {
    zbus::block_on(async {
        let (mut harness, mut engine, replayed) =
            run_exact_replay("ghbdtn", "ghbdtn", true, false).await;
        let expired = match engine.committed_tail.autocorrect_suppression.as_mut() {
            Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) => {
                scope.expires_at = Instant::now() - Duration::from_millis(1);
                scope.clone()
            }
            _ => panic!("completed exact replay scope"),
        };
        {
            let mut shared = engine.shared.lock().unwrap();
            shared.autocorrect_suppression = Some(
                crate::protocol::AutocorrectSuppression::ExactReplay(expired),
            );
        }
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &replayed).await;
        assert!(engine.exact_replay_quarantine_active());
        assert!(engine.composition.preedit_candidates.is_empty());
        assert!(engine.composition.pending_display_frame.is_none());
        assert!(legacy_key(&mut harness, &mut engine, 21_220, replay_keyval('ф'), 30, 0,).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
        assert_eq!(engine.committed_tail.buffer, format!("{replayed}ф"));
    });
}

#[test]
fn terminal_delivery_legacy_native_glyphs_preserve_mirror_without_commit_or_release_capture() {
    zbus::block_on(async {
        for width in [2, 11, 0, 22] {
            let (mut harness, mut engine) = known_terminal(width).await;
            let mut expected = String::from(" ");
            for (index, (keyval, keycode, glyph)) in [
                (0x06c1, 30, 'а'),
                (0x0100_042f, 21, 'Я'),
                ('Q' as u32, 16, 'Q'),
                ('b' as u32, 48, 'b'),
            ]
            .into_iter()
            .enumerate()
            {
                let serial = 20_010 + 2 * index as u32;
                assert!(
                    !legacy_key(&mut harness, &mut engine, serial, keyval, keycode, 0).await,
                    "ordinary native glyph, cursor width {width}"
                );
                expected.push(glyph);
                assert_eq!(engine.committed_tail.buffer, expected);
                assert!(engine.context_word_is_known());
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 1,
                        keyval,
                        keycode,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
            }
        }
    });
}

#[test]
fn td121_late_paired_native_terminal_release_keeps_the_existing_word() {
    zbus::block_on(async {
        for observer_first in [false, true] {
            let (mut harness, mut engine) = known_terminal(11).await;
            assert!(!legacy_key(&mut harness, &mut engine, 92_300, 'a' as u32, 30, 0).await);
            no_legacy_output(&mut harness).await;
            assert!(!engine.layout_gesture.handled_press_keycodes.contains(&30));
            assert_eq!(
                engine.layout_gesture.native_letter_release_focus.get(&30),
                Some(&engine.client_context.focus_serial)
            );
            let token = engine.context_token.clone().unwrap();
            let scope = engine.context_word_scope;
            let tail = engine.committed_tail.buffer.clone();
            let epoch = engine.committed_tail.epoch;
            assert!(
                !super::residuals::td121_release_with_order(
                    &mut harness,
                    &mut engine,
                    92_301,
                    'a' as u32,
                    30,
                    observer_first
                )
                .await
            );
            assert_eq!(engine.context_word_scope, scope);
            assert_eq!(engine.context_token.as_ref(), Some(&token));
            assert_eq!(engine.committed_tail.buffer, tail);
            assert_eq!(engine.committed_tail.epoch, epoch);
            assert!(engine.context_word_is_known());
            assert!(engine.capture_space_autocorrect_frame_identity().is_some());
            assert!(!engine
                .layout_gesture
                .native_letter_release_focus
                .contains_key(&30));
            assert!(harness.adapter.revalidate_bridge(&token));
            assert!(harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .unsettled
                .is_empty());
            no_legacy_output(&mut harness).await;
        }
    });
}

#[test]
fn terminal_delivery_first_atomic_frame_retires_legacy_native_word_mode() {
    zbus::block_on(async {
        let (mut harness, mut engine) = known_terminal(11).await;
        assert!(!legacy_key(&mut harness, &mut engine, 20_030, 'a' as u32, 30, 0).await);
        no_legacy_output(&mut harness).await;
        assert_eq!(engine.committed_tail.buffer, " a");
        let proposal = atomic_callback(
            &mut harness,
            &mut engine,
            (20_031, 20_031),
            'b' as u32,
            48,
            0,
            (0, 0, Vec::new()),
        )
        .await;
        assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
        assert_eq!(committed_texts(&proposal), ["b"]);
        assert!(engine.atomic.active);
        assert_eq!(engine.committed_tail.buffer, " a", "unreceipted proposal");
    });
}

#[test]
fn terminal_delivery_purpose_and_capability_changes_preserve_transport_and_word_lifetime() {
    zbus::block_on(async {
        let (mut harness, mut engine) = known_terminal(11).await;
        for (index, (key, code, purpose, caps, native)) in [
            ('a', 30, 10, 9, true),
            ('b', 48, 0, 9, false),
            ('c', 46, 10, 9, true),
            ('d', 32, 10, 41, false),
            // Losing SurroundingText must keep the already managed word.
            ('e', 18, 10, 9, false),
            // This managed word still closes via the native Legacy separator.
            (' ', 57, 10, 9, true),
            ('f', 33, 10, 9, true),
        ]
        .into_iter()
        .enumerate()
        {
            engine.set_content_type_state(purpose, 0);
            engine.set_client_capabilities(caps);
            assert_eq!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    20_040 + index as u32,
                    key as u32,
                    code,
                    0
                )
                .await,
                !native,
                "key {key}, purpose {purpose}, caps {caps}"
            );
            if native {
                no_legacy_output(&mut harness).await;
            } else {
                let effects = legacy_effects(&mut harness).await;
                assert_eq!(effects.len(), 1);
                let effect = &effects[0];
                assert_eq!(effect.header().member().unwrap().as_str(), "CommitText");
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                assert_eq!(
                    crate::ibus_interface::ibus_text_value_to_string(&value),
                    Some(key.to_string())
                );
            }
        }
        assert_eq!(engine.committed_tail.buffer, " abcde f");
    });
}

#[test]
fn terminal_delivery_unknown_first_word_stays_native_and_autocorrects_exact_suffix_on_space() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    for advertised_only in [false, true] {
        assert_native_first_word_correction(advertised_only);
    }
}

fn assert_native_first_word_correction(advertised_only: bool) {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_precognition = false;
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.client_context.cursor_cell_width = 11;
        if advertised_only {
            engine.try_install_pending_context_activation();
            engine.set_client_capabilities(41);
            let focus = engine.terminal_input_focus_receipt().unwrap();
            assert!(engine.finish_terminal_focus_probe(Some(&focus), true));
        } else {
            engine.set_content_type_state(10, 0);
            engine.set_client_capabilities(1 | 1 << 3);
        }
        assert!(!engine.context_word_is_known());

        for (index, (key, code)) in [
            ('g', 34),
            ('h', 35),
            ('b', 48),
            ('d', 32),
            ('t', 20),
            ('n', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_500 + index as u32 * 2;
            let activation_mode = engine.layout_gesture.layout_is_ru;
            assert!(!legacy_key(&mut harness, &mut engine, serial, key as u32, code, 0).await);
            if index == 0 {
                expect_activation_input_mode_update(&mut harness, &engine, activation_mode).await;
            }
            no_legacy_output(&mut harness).await;
            if index == 5 {
                let frame = engine
                    .capture_space_autocorrect_frame_identity()
                    .expect("prepared frame after the final native character");
                crate::space_autocorrect_prefetch::proof::install_exact_lease(
                    &frame,
                    &engine.config,
                );
            }
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    key as u32,
                    code,
                    RELEASE_MASK,
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.legacy_word_preedit_active);
        }

        assert_eq!(engine.committed_tail.buffer, "ghbdtn");
        assert!(engine.capture_input_frame_identity().is_none());
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("exact native terminal suffix frame");
        assert!(frame.display_suffix_token.is_none());
        assert!(frame.space_autocorrect_suffix_token.is_some());
        if advertised_only {
            assert!(!engine.context_observed_suffix_exact_manual_handoff_allowed());
            engine.client_context.surrounding_text_callback_observed = true;
            assert!(engine.capture_space_autocorrect_frame_identity().is_none());
            engine.client_context.surrounding_text_callback_observed = false;
            engine.client_context.exact_surrounding_refresh_available = true;
            assert!(engine.capture_space_autocorrect_frame_identity().is_none());
            engine.client_context.exact_surrounding_refresh_available = false;
            engine.config.layout_backend = "gnome".into();
            assert!(engine.capture_space_autocorrect_frame_identity().is_none());
            engine.config.layout_backend = "kde".into();
            let receipt = engine.client_context.terminal_focus_receipt.take();
            assert!(engine.capture_space_autocorrect_frame_identity().is_none());
            engine.client_context.terminal_focus_receipt = receipt;
        }
        engine.client_context.cursor_cell_width = 0;
        assert!(engine.capture_space_autocorrect_frame_identity().is_none());
        engine.client_context.cursor_cell_width = 11;
        assert_eq!(
            engine.capture_space_autocorrect_frame_identity(),
            Some(frame.clone())
        );
        assert!(legacy_key(&mut harness, &mut engine, 24_520, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(effects.len(), 1, "one terminal replacement frame");
        let effect = &effects[0];
        assert_eq!(effect.header().member().unwrap().as_str(), "CommitText");
        let body = effect.body();
        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
        assert_eq!(
            crate::ibus_interface::ibus_text_value_to_string(&value),
            Some("\u{7f}".repeat(6) + "привет ")
        );
        assert_eq!(engine.committed_tail.buffer, "привет ");
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);

        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                24_521,
                KEY_SPACE,
                57,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        if advertised_only {
            assert!(!engine.defer_pending_ime_auto_undo_until_visible());
            assert!(engine.shared.lock().unwrap().pending_auto_undo.is_some());
            engine.client_context.surrounding_text_callback_observed = true;
            assert!(engine.defer_pending_ime_auto_undo_until_visible());
        }
    });
}

#[test]
fn terminal_delivery_unknown_first_word_stays_native_and_runs_full_typo_correction_on_space() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(10, 0);
        engine.set_client_capabilities(1 | 1 << 3);
        engine.client_context.cursor_cell_width = 11;
        engine.set_layout_is_ru(true);

        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_600 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            let activation_mode = engine.layout_gesture.layout_is_ru;
            assert!(!legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            if index == 0 {
                expect_activation_input_mode_update(&mut harness, &engine, activation_mode).await;
            }
            no_legacy_output(&mut harness).await;
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    code,
                    RELEASE_MASK,
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.legacy_word_preedit_active);
        }

        assert_eq!(engine.committed_tail.buffer, "рабоает");
        assert!(engine.capture_input_frame_identity().is_none());
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("exact native terminal suffix frame");
        assert!(frame.display_suffix_token.is_none());
        assert!(frame.space_autocorrect_suffix_token.is_some());
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);

        assert!(legacy_key(&mut harness, &mut engine, 24_620, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(effects.len(), 1, "one terminal replacement frame");
        let effect = &effects[0];
        assert_eq!(effect.header().member().unwrap().as_str(), "CommitText");
        let body = effect.body();
        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
        assert_eq!(
            crate::ibus_interface::ibus_text_value_to_string(&value),
            Some("\u{7f}".repeat(7) + "работает ")
        );
        assert_eq!(engine.committed_tail.buffer, "работает ");
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);

        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                24_621,
                KEY_SPACE,
                57,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;
    });
}

#[test]
fn terminal_delivery_chrome_unknown_first_word_autocorrects_owned_preedit_on_space() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(1 | 1 << 3);
        engine.set_layout_is_ru(true);

        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_700 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(effects.iter().any(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "UpdatePreeditText")
            }));
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    code,
                    RELEASE_MASK,
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            if index == 0 {
                // Chromium advertises caps=9 while the first printable starts
                // the owned preedit, then caps=41 for the remaining token.
                engine.set_client_capabilities(1 | 1 << 3 | 1 << 5);
            }
        }

        assert!(!engine.context_word_is_known());
        assert!(engine.capture_input_frame_identity().is_none());
        assert!(engine.composition.legacy_word_preedit_active);
        assert_eq!(engine.composition.buffer, "рабоает");
        assert_eq!(engine.last_tail_token_text(), "рабоает");
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("exact owned-preedit Space frame");
        assert!(frame.display_suffix_token.is_none());
        assert!(frame.space_autocorrect_suffix_token.is_some());
        assert!(frame.lexical_coordinates.is_some());
        let scheduled = crate::space_autocorrect_prefetch::take_with_budget(&frame, Duration::ZERO);
        assert!(
            !matches!(
                scheduled.lookup,
                crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Stale
            ),
            "owned-preedit Space work must bind the post-settlement callback frame"
        );
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);

        assert!(legacy_key(&mut harness, &mut engine, 24_720, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, ["работает "]);
        assert_eq!(engine.committed_tail.buffer, "работает ");
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
    });
}

#[test]
fn terminal_delivery_gtk_late_snapshots_autocorrect_first_committed_word() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(1 | 1 << 3 | 1 << 5);
        engine.set_layout_is_ru(true);

        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_800 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(
                effects.iter().any(|effect| effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")),
                "GTK commits each printable before sending a surrounding receipt"
            );
            if index == 6 {
                assert!(
                    engine.capture_space_autocorrect_frame_identity().is_none(),
                    "the prior GTK receipt cannot authorize a newly committed last letter"
                );
            }
            let visible = engine.committed_tail.buffer.clone();
            let cursor = visible.chars().count() as u32;
            engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                visible, cursor, cursor,
            )));
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    code,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;
        }

        assert!(!engine.context_word_is_known());
        assert!(!engine.composition.legacy_word_preedit_active);
        assert!(engine.composition.buffer.is_empty());
        assert_eq!(engine.committed_tail.buffer, "рабоает");
        let mut revoked = engine.clone();
        revoked.context_token = None;
        assert!(
            revoked.capture_space_autocorrect_frame_identity().is_none(),
            "a matching GTK snapshot cannot outlive its admitted word"
        );
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("exact post-CommitText GTK Space frame");
        assert_eq!(
            frame.space_autocorrect_surrounding_revision,
            Some(engine.client_context.surrounding_observation_revision)
        );
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, 24_820, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(
            effects
                .iter()
                .filter(|effect| effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "DeleteSurroundingText"))
                .count(),
            1
        );
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, ["работает "]);
        assert_eq!(engine.committed_tail.buffer, "работает ");
    });
}

#[test]
fn terminal_delivery_gtk_first_word_preedit_rejects_selection_and_word_fragment() {
    zbus::block_on(async {
        for (text, cursor, anchor) in [("слово", 2, 2), ("слово", 5, 0)] {
            let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
            let mut engine = new_engine(&harness);
            engine.config.nanda_precognition = false;
            start_source_free_unknown(&mut harness, &mut engine).await;
            engine.set_content_type_state(0, 0);
            engine.set_client_capabilities(1 | 1 << 3 | 1 << 5);
            engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                text.to_string(),
                cursor,
                anchor,
            )));
            engine.set_layout_is_ru(true);

            assert!(legacy_key(&mut harness, &mut engine, 24_850, replay_keyval('р'), 35, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(!engine.composition.legacy_word_preedit_active);
            assert!(effects.iter().any(|effect| effect
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "CommitText")));
        }
    });
}

#[test]
fn terminal_delivery_chrome_owned_preedit_schedules_unknown_start_suggestion() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.nanda_precognition = true;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(1 | 1 << 3);
        engine.set_layout_is_ru(true);

        assert!(legacy_key(&mut harness, &mut engine, 24_740, replay_keyval('п'), 34, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert!(effects.iter().any(|effect| effect
            .header()
            .member()
            .is_some_and(|member| member.as_str() == "ShowPreeditText")));
        assert!(!engine.context_word_is_known());
        let first = engine
            .capture_space_autocorrect_frame_identity()
            .expect("owned preedit frame");
        assert!(engine.precognition_identity_matches(&first));
        assert!(
            engine.precognition_causal_counts().0 > 0,
            "owned preedit did not schedule display work"
        );

        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                24_741,
                replay_keyval('п'),
                34,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        engine.set_client_capabilities(1 | 1 << 3 | 1 << 5);
        assert!(legacy_key(&mut harness, &mut engine, 24_742, replay_keyval('у'), 18, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert!(effects.iter().any(|effect| effect
            .header()
            .member()
            .is_some_and(|member| member.as_str() == "UpdatePreeditText")));
        assert!(effects.iter().all(|effect| effect
            .header()
            .member()
            .is_none_or(|member| member.as_str() != "HidePreeditText")));
        let second = engine
            .capture_space_autocorrect_frame_identity()
            .expect("advanced owned preedit frame");
        assert!(engine.precognition_identity_matches(&second));
        assert!(engine.precognition_causal_counts().0 > 1);
        let mut stale = second.clone();
        stale.tail_epoch = stale.tail_epoch.wrapping_add(1);
        assert!(!engine.precognition_identity_matches(&stale));
    });
}

async fn browser_managed_exact_snapshots_autocorrect_after_admission_loss(
    lose_admission_after: usize,
) {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
    let mut engine = new_engine(&harness);
    engine.config.auto_replace = true;
    engine.config.auto_switch_layout = true;
    engine.config.nanda_autocorrect = true;
    engine.config.nanda_precognition = false;
    engine.config.correction_safety = "experimental".into();
    start_source_free_unknown(&mut harness, &mut engine).await;
    engine.set_content_type_state(0, 0);
    engine.set_client_capabilities(
        1 | 1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    engine.set_layout_is_ru(true);

    for (index, (ch, code)) in [
        ('р', 35),
        ('а', 33),
        ('б', 51),
        ('о', 36),
        ('а', 33),
        ('е', 20),
        ('т', 49),
    ]
    .into_iter()
    .enumerate()
    {
        let serial = 24_760 + index as u32 * 2;
        let keyval = replay_keyval(ch);
        assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
        let effects = legacy_effects(&mut harness).await;
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, [ch.to_string()]);
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                keyval,
                code,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;

        if index >= lose_admission_after {
            engine.context_token = None;
            engine.context_word_scope = None;
            engine.context_reset_rereceipt = None;
        }
        let visible = engine.committed_tail.buffer.clone();
        exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible).await;
    }

    assert!(!engine.context_word_is_known());
    assert_eq!(engine.committed_tail.buffer, "рабоает");
    assert!(engine.composition.buffer.is_empty());
    assert!(engine
        .client_context
        .surrounding_text_snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.has_selection() && snapshot.text == "рабоает"));

    let first_exact_frame = engine
        .capture_space_autocorrect_frame_identity()
        .expect("first exact bounded managed-widget Space frame");
    super::residuals::surrounding_receipt(&mut harness, &mut engine, "xрабоает", 8, 8).await;
    assert!(
        engine.capture_space_autocorrect_frame_identity().is_none(),
        "a non-boundary character to the left must keep the suffix read-only"
    );
    super::residuals::surrounding_receipt(&mut harness, &mut engine, "рабоаетx", 7, 7).await;
    assert!(
        engine.capture_space_autocorrect_frame_identity().is_none(),
        "a non-boundary character to the right must keep the prefix read-only"
    );
    super::residuals::surrounding_receipt(&mut harness, &mut engine, "рабоает", 7, 6).await;
    assert!(
        engine.capture_space_autocorrect_frame_identity().is_none(),
        "a selection must never authorize whole-word correction"
    );
    exact_replay_surrounding_receipt(&mut harness, &mut engine, "рабоает").await;
    let frame = engine
        .capture_space_autocorrect_frame_identity()
        .expect("exact bounded managed-widget Space frame after admission loss");
    assert_ne!(
        first_exact_frame.space_autocorrect_surrounding_revision,
        frame.space_autocorrect_surrounding_revision,
        "an equal-text rereceipt must create a fresh snapshot witness"
    );
    assert!(frame.display_suffix_token.is_none());
    assert!(frame.space_autocorrect_suffix_token.is_none());
    assert_eq!(
        frame.space_autocorrect_surrounding_revision,
        Some(engine.client_context.surrounding_observation_revision)
    );
    crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);

    assert!(legacy_key(&mut harness, &mut engine, 24_790, KEY_SPACE, 57, 0).await);
    let effects = legacy_effects(&mut harness).await;
    let members = effects
        .iter()
        .filter_map(|effect| {
            effect
                .header()
                .member()
                .map(|member| member.as_str().to_string())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        members
            .iter()
            .filter(|member| member.as_str() == "DeleteSurroundingText")
            .count(),
        1
    );
    let commits = effects
        .iter()
        .filter(|effect| {
            effect
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "CommitText")
        })
        .map(|effect| {
            let body = effect.body();
            let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
            crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(commits, ["работает "]);
    assert_eq!(engine.committed_tail.buffer, "работает ");
}

#[test]
fn terminal_delivery_browser_exact_snapshots_restore_space_frame_after_callback_admission_loss() {
    zbus::block_on(async {
        // Chrome refuses the printable callback lineage from the first key;
        // Firefox loses its Reset/rereceipt lineage later in the same word.
        browser_managed_exact_snapshots_autocorrect_after_admission_loss(0).await;
        browser_managed_exact_snapshots_autocorrect_after_admission_loss(3).await;
    });
}

async fn gnome_after_enter_uses_observed_line_boundary() {
    let cases = [
        ("observed break", Some(("строка\n", 7, 7)), false, true),
        ("renderer LF", Some(("строка\n\n", 7, 7)), false, true),
        ("swallowed Return", Some(("строка", 6, 6)), false, false),
        ("no observation", None, false, false),
        ("right text", Some(("строка\nслово", 7, 7)), false, false),
        ("selection", Some(("строка\n", 7, 6)), false, false),
        ("old field text", Some(("другая\n", 7, 7)), false, false),
        ("retired owner", Some(("строка\n", 7, 7)), true, false),
        ("pinned terminal", Some(("строка\n", 7, 7)), false, false),
    ];
    for (name, snapshot, retire_owner, expected_new_word) in cases {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.layout_backend = "gnome".into();
        engine.config.auto_replace = false;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = false;
        engine.config.nanda_precognition = false;
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            (1 << 3)
                | crate::window_interaction::IBUS_CAP_PREEDIT_TEXT
                | crate::window_interaction::IBUS_CAP_SURROUNDING_TEXT,
        );
        engine.set_layout_is_ru(true);
        exact_replay_surrounding_receipt(&mut harness, &mut engine, "").await;
        for (index, (ch, code)) in [
            ('с', 46),
            ('т', 49),
            ('р', 35),
            ('о', 36),
            ('к', 19),
            ('а', 33),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_900 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0,).await);
            let _ = legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                keyval,
                code,
                RELEASE_MASK,
            )
            .await;
            let _ = legacy_effects(&mut harness).await;
        }
        assert_eq!(engine.composition.buffer, "строка", "{name}");
        if snapshot.is_none() {
            // This previous client receipt has the right shape and owner.
            // CommitText must retire it before the client can handle Return.
            assert!(engine.live_context_token().is_some(), "{name}");
            engine.observe_external_surrounding_text(Some(
                crate::engine::SurroundingTextSnapshot::new("строка\n".into(), 7, 7),
            ));
            assert!(engine.client_context.surrounding_text_snapshot.is_some());
        }
        assert!(!legacy_key(&mut harness, &mut engine, 24_912, KEY_ENTER, 28, 0).await);
        let _ = legacy_key(
            &mut harness,
            &mut engine,
            24_913,
            KEY_ENTER,
            28,
            RELEASE_MASK,
        )
        .await;
        let effects = legacy_effects(&mut harness).await;
        let commits = |effects: &[Message]| {
            effects
                .iter()
                .filter_map(|effect| {
                    let header = effect.header();
                    let method = header.member()?.as_str();
                    assert_ne!(method, "DeleteSurroundingText", "{name}");
                    (method == "CommitText").then(|| {
                        let body = effect.body();
                        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                        crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
                    })
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(commits(&effects), ["строка"], "{name}");
        assert!(engine.composition.buffer.is_empty(), "{name}");
        assert_eq!(engine.committed_tail.buffer, "строка", "{name}");
        assert!(
            engine.client_context.surrounding_text_snapshot.is_none(),
            "TD-243 plain CommitText must retire the previous client snapshot ({name})",
        );

        engine.set_layout_is_ru(false);
        if let Some((text, cursor, anchor)) = snapshot {
            engine
                .set_surrounding_text(
                    zbus::object_server::SignalEmitter::new(
                        &harness.connection,
                        engine.path.clone(),
                    )
                    .unwrap(),
                    crate::text::make_ibus_text(text.to_string()),
                    cursor,
                    anchor,
                )
                .await
                .unwrap();
            let _ = legacy_effects(&mut harness).await;
        }
        if name == "pinned terminal" {
            engine.composition.word_input_mode = Some(WordInputMode::TerminalPassthrough);
            assert!(
                !legacy_key(&mut harness, &mut engine, 24_914, 'r' as u32, 19, 0).await,
                "TD-243 observed LF must preserve the previously selected terminal input mode",
            );
            assert!(commits(&legacy_effects(&mut harness).await).is_empty());
            assert_eq!(
                engine.composition.word_input_mode,
                Some(WordInputMode::TerminalPassthrough),
            );
            assert!(engine.composition.buffer.is_empty());
            continue;
        }
        if retire_owner {
            let owner = engine.context_owner.as_ref().unwrap();
            assert!(harness.adapter.revoke_current_owner(owner));
            let mut effects = crate::output::TestEngineOutput {
                legacy_transport: true,
                ..Default::default()
            };
            assert!(engine
                .process_pressed_key(
                    &mut crate::output::EngineOutput::test(&mut effects),
                    'r' as u32,
                    19,
                    0
                )
                .await
                .unwrap());
            assert!(engine.composition.buffer.is_empty(), "{name}");
            assert_eq!(effects.committed_texts, ["r"], "{name}");
            assert!(effects.surrounding_deletes.is_empty(), "{name}");
            continue;
        }
        assert!(legacy_key(&mut harness, &mut engine, 24_914, 'r' as u32, 19, 0).await);
        let _ = legacy_key(
            &mut harness,
            &mut engine,
            24_915,
            'r' as u32,
            19,
            RELEASE_MASK,
        )
        .await;
        let effects = legacy_effects(&mut harness).await;
        if !expected_new_word {
            assert_eq!(commits(&effects), ["r"], "{name}");
            assert!(engine.composition.buffer.is_empty(), "{name}");
            continue;
        }
        assert_eq!(
            engine.composition.buffer, "r",
            "TD-243 observed LF must start a separate local word ({name})",
        );
        assert!(commits(&effects).is_empty(), "{name}");
        assert_eq!(engine.committed_tail.buffer, "r", "{name}");
        for (serial, ch, code) in [(24_916, 'f', 33), (24_918, 'r', 19)] {
            assert!(legacy_key(&mut harness, &mut engine, serial, ch as u32, code, 0).await);
            let _ = legacy_key(
                &mut harness,
                &mut engine,
                serial + 1,
                ch as u32,
                code,
                RELEASE_MASK,
            )
            .await;
            assert!(
                commits(&legacy_effects(&mut harness).await).is_empty(),
                "{name}"
            );
        }
        engine.config.auto_replace = true;
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("owned next word");
        crate::space_autocorrect_prefetch::proof::install_exact_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, 24_920, KEY_SPACE, 57, 0).await);
        assert_eq!(
            commits(&legacy_effects(&mut harness).await),
            ["как "],
            "{name}"
        );
    }
}

#[test]
fn terminal_delivery_browser_delayed_surrounding_uses_proved_managed_word_start_on_space() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    zbus::block_on(gnome_after_enter_uses_observed_line_boundary());
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.set_layout_is_ru(true);
        exact_replay_surrounding_receipt(&mut harness, &mut engine, "").await;
        assert!(
            engine.client_context.managed_word_start.is_some(),
            "exact empty boundary must arm managed-word-start witness"
        );

        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_800 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(effects.iter().any(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            }));
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    code,
                    RELEASE_MASK,
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            engine.context_token = None;
            engine.context_word_scope = None;
            engine.context_reset_rereceipt = None;
        }

        assert_eq!(engine.committed_tail.buffer, "рабоает");
        assert!(
            engine.managed_word_start_is_current(),
            "managed word-start chain lost: witness={:?} mode={:?} epoch={} tail={:?} focus={} owner={} layout_generation={} surrounding_revision={} sealed={} atomic={} composition={:?}",
            engine.client_context.managed_word_start,
            engine.composition.word_input_mode,
            engine.committed_tail.epoch,
            engine.committed_tail.buffer,
            engine.client_context.focus_serial,
            engine.client_context.runtime_owner_lease_identity,
            engine.layout_gesture.layout_generation,
            engine.client_context.surrounding_observation_revision,
            engine.context_handoff_sealed,
            engine.atomic.active,
            engine.composition.buffer,
        );
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("proved managed-word-start Space frame before delayed final snapshot");
        assert!(frame.space_autocorrect_managed_start_identity.is_some());
        assert!(frame.space_autocorrect_surrounding_revision.is_none());
        assert!(frame.space_autocorrect_suffix_token.is_none());
        assert_eq!(
            engine.managed_word_start_projected_snapshot(),
            Some(SurroundingTextSnapshot::new("рабоает".to_string(), 7, 7,))
        );

        // Any key returned to the client can mutate text or move the caret
        // before a delayed surrounding callback. All such routes must revoke
        // both the projected witness and already prepared Space work.
        for (route, keyval, keycode, state) in [
            ("command", 'v' as u32, 55, 1 << 2),
            ("tab", KEY_TAB, 15, 0),
            ("candidate_navigation", crate::protocol::KEY_UP, 103, 0),
            ("generic_navigation", 0xff50, 110, 0),
            ("cursor", KEY_LEFT, 105, 0),
        ] {
            let mut relinquished = engine.clone();
            crate::space_autocorrect_prefetch::proof::install_full_lease(
                &frame,
                &relinquished.config,
            );
            let mut key_output = crate::output::TestEngineOutput::default();
            let handled = relinquished
                .process_pressed_key(
                    &mut crate::output::EngineOutput::test(&mut key_output),
                    keyval,
                    keycode,
                    state,
                )
                .await
                .unwrap_or_else(|error| panic!("{route} key failed: {error}"));
            assert!(!handled, "{route} must remain client-owned");
            assert!(
                relinquished.client_context.managed_word_start.is_none(),
                "{route} retained projected word-start authority"
            );
            assert!(
                relinquished
                    .capture_space_autocorrect_frame_identity()
                    .is_none(),
                "{route} retained a Space correction frame"
            );
            let revoked =
                crate::space_autocorrect_prefetch::take_with_budget(&frame, Duration::ZERO);
            assert!(
                !matches!(
                    revoked.lookup,
                    crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Ready(_)
                ),
                "{route} retained prepared Space work"
            );

            let mut space_output = crate::output::TestEngineOutput::default();
            assert!(relinquished
                .process_pressed_key(
                    &mut crate::output::EngineOutput::test(&mut space_output),
                    KEY_SPACE,
                    57,
                    0,
                )
                .await
                .unwrap_or_else(|error| panic!("{route} Space failed: {error}")));
            assert!(
                space_output.surrounding_deletes.is_empty(),
                "{route} allowed projected deletion after client-owned input"
            );
            assert_eq!(space_output.committed_texts, [" "]);
        }

        let mut disabled = engine.clone();
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &disabled.config);
        disabled.config.text_backend = "uinput".to_string();
        let mut disabled_output = crate::output::TestEngineOutput::default();
        assert!(!disabled
            .process_key_event_with_output(
                &mut crate::output::EngineOutput::test(&mut disabled_output),
                'v' as u32,
                55,
                0,
            )
            .await
            .expect("disabled-composition client key"));
        assert!(disabled.client_context.managed_word_start.is_none());
        assert!(disabled
            .capture_space_autocorrect_frame_identity()
            .is_none());
        assert!(!matches!(
            crate::space_autocorrect_prefetch::take_with_budget(&frame, Duration::ZERO).lookup,
            crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Ready(_)
        ));
        disabled.config.text_backend = "ime".to_string();
        let mut disabled_space_output = crate::output::TestEngineOutput::default();
        assert!(disabled
            .process_key_event_with_output(
                &mut crate::output::EngineOutput::test(&mut disabled_space_output),
                KEY_SPACE,
                57,
                0,
            )
            .await
            .expect("Space after disabled-composition client key"));
        assert!(disabled_space_output.surrounding_deletes.is_empty());
        assert_eq!(disabled_space_output.committed_texts, [" "]);

        let mut alt_release = engine.clone();
        alt_release.layout_gesture.alt_completion_active = true;
        alt_release.layout_gesture.alt_used_as_modifier = false;
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &alt_release.config);
        let mut alt_output = crate::output::TestEngineOutput::default();
        assert!(!alt_release
            .process_key_event_with_output(
                &mut crate::output::EngineOutput::test(&mut alt_output),
                crate::protocol::KEY_LEFT_ALT,
                64,
                RELEASE_MASK,
            )
            .await
            .expect("standalone Alt completion release"));
        assert!(alt_release.client_context.managed_word_start.is_none());
        assert!(alt_release
            .capture_space_autocorrect_frame_identity()
            .is_none());
        assert!(!matches!(
            crate::space_autocorrect_prefetch::take_with_budget(&frame, Duration::ZERO).lookup,
            crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Ready(_)
        ));
        let mut alt_space_output = crate::output::TestEngineOutput::default();
        assert!(alt_release
            .process_key_event_with_output(
                &mut crate::output::EngineOutput::test(&mut alt_space_output),
                KEY_SPACE,
                57,
                0,
            )
            .await
            .expect("Space after standalone Alt completion release"));
        assert!(alt_space_output.surrounding_deletes.is_empty());
        assert_eq!(alt_space_output.committed_texts, [" "]);

        let mut equal_text_aba = engine.clone();
        equal_text_aba.committed_tail.epoch = equal_text_aba.committed_tail.epoch.wrapping_add(2);
        assert!(equal_text_aba
            .capture_space_autocorrect_frame_identity()
            .is_none());

        let mut changed_focus = engine.clone();
        changed_focus.client_context.focus_serial = crate::engine::next_input_identity();
        assert!(changed_focus
            .capture_space_autocorrect_frame_identity()
            .is_none());

        let mut changed_owner = engine.clone();
        changed_owner.client_context.runtime_owner_lease_identity =
            crate::engine::next_input_identity();
        assert!(changed_owner
            .capture_space_autocorrect_frame_identity()
            .is_none());

        let mut selected = engine.clone();
        selected.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "рабоает".to_string(),
            7,
            6,
        )));
        assert!(selected.client_context.managed_word_start.is_none());

        let mut moved_cursor = engine.clone();
        moved_cursor.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "рабоает".to_string(),
            6,
            6,
        )));
        assert!(moved_cursor.client_context.managed_word_start.is_none());

        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);

        assert!(legacy_key(&mut harness, &mut engine, 24_820, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(
            effects
                .iter()
                .filter(|effect| effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "DeleteSurroundingText"))
                .count(),
            1
        );
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, ["работает "]);
        assert_eq!(engine.committed_tail.buffer, "работает ");
    });
}

#[test]
fn terminal_delivery_firefox_reset_keeps_physically_held_shift() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = false;
        engine.config.nanda_precognition = false;
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.set_layout_is_ru(true);
        exact_replay_surrounding_receipt(&mut harness, &mut engine, "").await;

        let activation_mode = engine.layout_gesture.layout_is_ru;
        assert!(!legacy_key(&mut harness, &mut engine, 26_100, KEY_LEFT_SHIFT, 42, 0).await);
        expect_activation_input_mode_update(&mut harness, &engine, activation_mode).await;
        no_legacy_output(&mut harness).await;
        assert!(legacy_key(&mut harness, &mut engine, 26_101, replay_keyval('А'), 33, 0,).await);
        let effects = legacy_effects(&mut harness).await;
        assert!(effects.iter().any(|effect| {
            effect
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "CommitText")
        }));
        assert_eq!(engine.physical_char(replay_keyval('А'), 33), Some('А'));

        // Firefox resets the IBus context after CommitText while Shift is
        // physically held. Reset is not a Shift release.
        let reset = method_message(
            DISPATCH_SENDER,
            26_102,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "Reset",
        );
        send_manually_dispatched_callback(&mut harness.peer, &reset, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        assert!(bounded(harness.observer.process_next()).await.unwrap());
        engine
            .reset(
                reset.header(),
                zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                    .unwrap(),
            )
            .await
            .unwrap();
        let _ = legacy_effects(&mut harness).await;
        assert!(engine.layout_gesture.shift_active);
        assert_eq!(engine.physical_char(replay_keyval('Р'), 35), Some('Р'));

        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                26_103,
                KEY_LEFT_SHIFT,
                42,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        assert!(!engine.layout_gesture.shift_active);
        assert_eq!(engine.physical_char(replay_keyval('р'), 35), Some('р'));
    });
}

#[test]
fn terminal_delivery_midword_exact_snapshot_survives_owned_commit_reset_echo() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            1 | 1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.set_layout_is_ru(true);

        let first = ('р', 35);
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                25_000,
                replay_keyval(first.0),
                first.1,
                0
            )
            .await
        );
        let effects = legacy_effects(&mut harness).await;
        assert!(effects.iter().any(|effect| effect
            .header()
            .member()
            .is_some_and(|member| member.as_str() == "CommitText")));
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                25_001,
                replay_keyval(first.0),
                first.1,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        assert!(engine.client_context.managed_word_start.is_none());

        // The first exact client receipt arrives after the word has started.
        exact_replay_surrounding_receipt(&mut harness, &mut engine, "р").await;
        assert!(engine.managed_word_start_is_current());
        assert_eq!(
            engine.managed_word_start_projected_snapshot(),
            Some(SurroundingTextSnapshot::new("р".to_string(), 1, 1))
        );

        for (index, (ch, code)) in [
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 25_002 + index as u32 * 2;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(effects.iter().any(|effect| effect
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "CommitText")));
            assert!(engine.managed_word_start_is_current());
            let frame = engine
                .capture_space_autocorrect_frame_identity()
                .expect("proved frame before Reset");
            engine.reset_for_ibus_soft_reset();
            assert!(
                engine.managed_word_start_is_current(),
                "owned CommitText Reset lost word-start proof"
            );
            assert_eq!(
                engine.capture_space_autocorrect_frame_identity(),
                Some(frame)
            );
            // Firefox's Reset can arrive before the release of the same
            // managed key. That release must remain owned by the engine.
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 1,
                    keyval,
                    code,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;
            assert!(
                engine.managed_word_start_is_current(),
                "release after owned Reset lost word-start proof"
            );
        }
        assert_eq!(engine.committed_tail.buffer, "рабоает");
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("final Space frame");
        assert_eq!(
            engine.managed_word_start_projected_snapshot(),
            Some(SurroundingTextSnapshot::new("рабоает".to_string(), 7, 7))
        );
        let mut duplicate_reset = engine.clone();
        let mut expired_echo = engine.clone();
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, 25_020, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(
            effects
                .iter()
                .filter(|effect| effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "DeleteSurroundingText"))
                .count(),
            1
        );
        assert_eq!(engine.committed_tail.buffer, "работает ");

        // The owned echo is one-use, and a delayed Reset cannot preserve a
        // handled release or revive Space authority for an old CommitText.
        duplicate_reset.reset_for_ibus_soft_reset();
        assert!(duplicate_reset
            .capture_space_autocorrect_frame_identity()
            .is_none());
        expired_echo.arm_managed_commit_reset_echo();
        expired_echo.committed_tail.last_commit_at =
            Some(Instant::now() - Duration::from_millis(701));
        expired_echo
            .layout_gesture
            .handled_press_keycodes
            .insert(49);
        expired_echo.reset_for_ibus_soft_reset();
        assert!(!expired_echo
            .layout_gesture
            .handled_press_keycodes
            .contains(&49));
        assert!(expired_echo
            .capture_space_autocorrect_frame_identity()
            .is_none());
    });
}

#[test]
fn terminal_delivery_exact_space_preparation_survives_receipt_before_owned_reset() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            1 | 1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.set_layout_is_ru(false);
        let mut visible = String::new();
        for (index, (ch, code)) in [
            ('g', 34),
            ('h', 35),
            ('b', 48),
            ('d', 32),
            ('t', 20),
            ('n', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 25_100 + index as u32 * 4;
            assert!(legacy_key(&mut harness, &mut engine, serial, ch as u32, code, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(effects.iter().any(|effect| effect
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "CommitText")));
            visible.push(ch);
            if index == 5 {
                // The final SSI can precede its CommitText-triggered Reset.
                // Readiness is fixed here; a later miss cannot be blamed on
                // asynchronous materialization or a short inter-key interval.
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible).await;
                let prepared = engine
                    .capture_space_autocorrect_frame_identity()
                    .expect("exact final managed word");
                assert!(
                    crate::space_autocorrect_prefetch::proof::has_current_exact_slot(&prepared),
                    "the real inline schedule must prepare an exact decision before Reset"
                );
                crate::space_autocorrect_prefetch::proof::install_exact_lease(
                    &prepared,
                    &engine.config,
                );
                assert!(
                    crate::space_autocorrect_prefetch::proof::has_current_exact_slot(&prepared)
                );
                text_free_owned_soft_reset(&mut harness, &mut engine, serial + 1).await;
                let pending = engine.capture_pending_reset_space_frame();
                let current = engine.capture_space_autocorrect_frame_identity();
                assert!(crate::space_autocorrect_prefetch::proof::has_current_slot(&prepared),
                    "ready exact Space work was lost on matched owned Reset: prepared={prepared:?}, pending={pending:?}, current={current:?}");
                assert_eq!(current.as_ref(), Some(&prepared));
            } else {
                text_free_owned_soft_reset(&mut harness, &mut engine, serial + 1).await;
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &visible).await;
            }
            assert!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    serial + 2,
                    ch as u32,
                    code,
                    RELEASE_MASK
                )
                .await
            );
            no_legacy_output(&mut harness).await;
        }
        assert!(legacy_key(&mut harness, &mut engine, 25_125, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        assert_eq!(engine.committed_tail.buffer, "привет ");
        assert!(engine.layout_gesture.layout_is_ru);
        assert_eq!(
            effects
                .iter()
                .filter(|effect| effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "DeleteSurroundingText"))
                .count(),
            1
        );
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, ["привет "]);
    });
}

#[test]
fn terminal_delivery_firefox_exact_refresh_keeps_prefix_committed_and_schedules_space() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(CALLBACK_BUDGET).await;
        let mut engine = new_engine(&harness);
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(
            1 | 1 << 3 | 1 << 5 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
        );
        engine.set_layout_is_ru(true);

        let mut visible = String::new();
        let mut pending_final_frame = None;
        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            let serial = 24_800 + index as u32 * 4;
            let keyval = replay_keyval(ch);
            assert!(legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
            visible.push(ch);
            let effects = legacy_effects(&mut harness).await;
            let commits = effects
                .iter()
                .filter(|effect| {
                    effect
                        .header()
                        .member()
                        .is_some_and(|member| member.as_str() == "CommitText")
                })
                .map(|effect| {
                    let body = effect.body();
                    let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                    crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
                })
                .collect::<Vec<_>>();
            assert_eq!(commits, [ch.to_string()]);
            assert!(effects.iter().all(|effect| {
                if effect
                    .header()
                    .member()
                    .is_none_or(|member| member.as_str() != "UpdatePreeditText")
                {
                    return true;
                }
                let body = effect.body();
                let (text, _, _, _) = body
                    .deserialize::<(zbus::Variant<'_>, u32, bool, u32)>()
                    .unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&text)
                    .as_deref()
                    .is_none_or(str::is_empty)
            }));
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.legacy_word_preedit_active);

            let final_printable = index == 6;
            if final_printable {
                // The prior strict receipt advances with the final managed
                // append before Firefox publishes its updated snapshot. Space
                // computation must already use the identity that the later
                // exact receipt will authorize.
                assert!(engine.context_reset_rereceipt_computation_allowed());
                assert!(!engine.exact_marked_surrounding_suffix_is_current());
                let pending = engine
                    .capture_pending_reset_space_frame()
                    .expect("pending Reset computation frame");
                assert!(pending.space_autocorrect_suffix_token.is_some());
                assert!(crate::space_autocorrect_prefetch::proof::has_current_slot(
                    &pending
                ));
                crate::space_autocorrect_prefetch::proof::install_full_lease(
                    &pending,
                    &engine.config,
                );

                // Physical Firefox can deliver a delayed strict prefix from
                // its retired presentation before the final key release. It
                // removes exact authority, but must retain the current Reset
                // lineage for the authenticated Reset/full-receipt sequence.
                let delayed_prefix = visible.chars().take(3).collect::<String>();
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &delayed_prefix).await;
                assert!(
                    engine.context_reset_rereceipt.is_some(),
                    "delayed strict prefix must retain inert Reset lineage"
                );
                assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                assert!(
                    legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 2,
                        keyval,
                        code,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
                let lookup =
                    crate::space_autocorrect_prefetch::take_with_budget(&pending, Duration::ZERO);
                assert!(matches!(
                    &lookup.lookup,
                    crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Ready(_)
                ));
                let emitter = zbus::object_server::SignalEmitter::new(
                    &harness.connection,
                    engine.path.clone(),
                )
                .unwrap();
                let mut output = crate::output::EngineOutput::legacy(&emitter);
                assert!(
                    !engine
                        .autocorrect_committed_token_on_space(&mut output, &pending, lookup)
                        .await
                        .unwrap(),
                    "pending Reset computation must not grant edit authority"
                );
                no_legacy_output(&mut harness).await;
                assert_eq!(engine.committed_tail.buffer, visible);
                crate::space_autocorrect_prefetch::proof::install_full_lease(
                    &pending,
                    &engine.config,
                );

                for (offset, prefix_chars) in [(3_u32, 4_usize), (4, 6)] {
                    text_free_owned_soft_reset(&mut harness, &mut engine, serial + offset).await;
                    assert!(engine.context_reset_rereceipt.is_some());
                    assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                    assert!(
                        crate::space_autocorrect_prefetch::proof::has_current_terminal_full_slot(
                            &pending
                        ),
                        "authenticated Reset must preserve only the identity-equal full slot"
                    );
                    assert_eq!(
                        engine.capture_pending_reset_space_frame().as_ref(),
                        Some(&pending),
                        "authenticated Reset token rotation must retain the current job identity"
                    );
                    let delayed_prefix = visible.chars().take(prefix_chars).collect::<String>();
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &delayed_prefix)
                        .await;
                    assert!(engine.context_reset_rereceipt.is_some());
                    assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                }
                text_free_owned_soft_reset(&mut harness, &mut engine, serial + 5).await;
                assert!(engine.context_reset_rereceipt.is_some());
                assert!(
                    crate::space_autocorrect_prefetch::proof::has_current_terminal_full_slot(
                        &pending
                    ),
                    "the final Reset must retain the completed early full-worker result"
                );
                assert_eq!(
                    engine.capture_pending_reset_space_frame().as_ref(),
                    Some(&pending),
                    "the final Reset must preserve the early full-worker identity"
                );
                pending_final_frame = Some(pending);
            } else {
                // Firefox retires the managed commit's client composition
                // before delivering the key release. Its first exact receipt
                // arms the strict witness used by later managed appends.
                text_free_owned_soft_reset(&mut harness, &mut engine, serial + 1).await;
                assert!(engine.context_reset_rereceipt.is_some());
            }

            let cursor = visible.chars().count() as u32;
            let emitter =
                zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                    .unwrap();
            let mut output = crate::output::EngineOutput::legacy(&emitter);
            crate::window_interaction::WindowInteraction::observe_facts(
                &mut engine,
                crate::window_interaction::WindowFactEvent::SurroundingText(Some(
                    SurroundingTextSnapshot::new(visible.clone(), cursor, cursor),
                )),
                Some(&mut output),
            )
            .await
            .unwrap();
            let snapshot_effects = legacy_effects(&mut harness).await;
            assert!(snapshot_effects.iter().all(|effect| {
                if effect
                    .header()
                    .member()
                    .is_none_or(|member| member.as_str() != "UpdatePreeditText")
                {
                    return true;
                }
                let body = effect.body();
                let (text, _, _, _) = body
                    .deserialize::<(zbus::Variant<'_>, u32, bool, u32)>()
                    .unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&text)
                    .as_deref()
                    .is_none_or(str::is_empty)
            }));
            assert!(engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            if final_printable {
                let exact = engine
                    .capture_space_autocorrect_frame_identity()
                    .expect("final exact marked surrounding Space frame");
                assert_eq!(Some(&exact), pending_final_frame.as_ref());
                assert!(
                    crate::space_autocorrect_prefetch::proof::has_current_terminal_full_slot(
                        &exact
                    ),
                    "the exact receipt must preserve the completed equal-identity lease"
                );
            }

            if !final_printable {
                assert!(
                    legacy_key(
                        &mut harness,
                        &mut engine,
                        serial + 2,
                        keyval,
                        code,
                        RELEASE_MASK,
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
            }
        }

        assert!(!engine.context_word_is_known());
        assert_eq!(engine.committed_tail.buffer, "рабоает");
        assert!(engine.capture_input_frame_identity().is_none());
        let frame = engine
            .capture_space_autocorrect_frame_identity()
            .expect("exact marked surrounding Space frame");
        assert!(frame.display_suffix_token.is_none());
        assert!(frame.space_autocorrect_suffix_token.is_some());
        assert!(frame.lexical_coordinates.is_some());
        assert_eq!(Some(&frame), pending_final_frame.as_ref());
        assert!(crate::space_autocorrect_prefetch::proof::has_current_terminal_full_slot(&frame));

        assert!(legacy_key(&mut harness, &mut engine, 24_840, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        let members = effects
            .iter()
            .filter_map(|effect| {
                effect
                    .header()
                    .member()
                    .map(|member| member.as_str().to_string())
            })
            .collect::<Vec<_>>();
        assert_eq!(
            members
                .iter()
                .filter(|member| member.as_str() == "DeleteSurroundingText")
                .count(),
            1
        );
        let commits = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&value).unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(commits, ["работает "]);
        assert_eq!(engine.committed_tail.buffer, "работает ");
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
    });
}

#[test]
fn terminal_delivery_space_ready_and_refusal_outcomes_have_one_text_owner() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("exact preparation available");
    zbus::block_on(async {
        for outcome in [
            "ready",
            "paired_letter_release",
            "unpaired_release",
            "not_ready",
            "stale",
            "disabled",
            "suppressed",
            "no_geometry",
        ] {
            let width = if outcome == "no_geometry" { 0 } else { 11 };
            let (mut harness, mut engine) = known_terminal(width).await;
            for (index, (key, code)) in [
                ('g', 34),
                ('h', 35),
                ('b', 48),
                ('d', 32),
                ('t', 20),
                ('n', 49),
            ]
            .into_iter()
            .enumerate()
            {
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        20_060 + index as u32,
                        key as u32,
                        code,
                        0
                    )
                    .await
                );
                no_legacy_output(&mut harness).await;
            }
            assert_eq!(engine.committed_tail.buffer, " ghbdtn");
            engine.config.auto_replace = true;
            engine.config.auto_switch_layout = true;
            let frame = engine
                .capture_input_frame_identity()
                .unwrap_or_else(|| panic!("known current word for outcome={outcome}"));
            crate::space_autocorrect_prefetch::proof::install_exact_lease(&frame, &engine.config);
            match outcome {
                "paired_letter_release" => {
                    assert!(
                        !legacy_key(
                            &mut harness,
                            &mut engine,
                            20_069,
                            'n' as u32,
                            49,
                            RELEASE_MASK,
                        )
                        .await
                    );
                    no_legacy_output(&mut harness).await;
                }
                "unpaired_release" => {
                    assert!(
                        !legacy_key(
                            &mut harness,
                            &mut engine,
                            20_069,
                            'z' as u32,
                            52,
                            RELEASE_MASK,
                        )
                        .await
                    );
                    no_legacy_output(&mut harness).await;
                }
                "not_ready" => engine.invalidate_space_autocorrect_path(),
                "stale" => engine.config.nanda_autocorrect = !engine.config.nanda_autocorrect,
                "disabled" => engine.config.auto_replace = false,
                "suppressed" => assert!(engine.arm_current_word_autocorrect_suppression()),
                _ => {}
            }
            let handled = legacy_key(&mut harness, &mut engine, 20_070, KEY_SPACE, 57, 0).await;
            let corrected = matches!(outcome, "ready" | "paired_letter_release");
            assert_eq!(handled, corrected, "{outcome}");
            let effects = legacy_effects(&mut harness).await;
            if corrected {
                assert_eq!(effects.len(), 1, "exactly one replacement frame");
                let effect = &effects[0];
                assert_eq!(effect.header().member().unwrap().as_str(), "CommitText");
                let body = effect.body();
                let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
                assert_eq!(
                    crate::ibus_interface::ibus_text_value_to_string(&value),
                    Some("\u{7f}".repeat(6) + "привет ")
                );
                assert_eq!(engine.committed_tail.buffer, " привет ");
            } else {
                assert!(
                    effects.is_empty(),
                    "native Space, no second text owner: {outcome}"
                );
                assert_eq!(engine.committed_tail.buffer, " ghbdtn ", "{outcome}");
            }
            assert!(engine.committed_tail.autocorrect_suppression.is_none());
            assert_eq!(
                legacy_key(
                    &mut harness,
                    &mut engine,
                    20_071,
                    KEY_SPACE,
                    57,
                    RELEASE_MASK
                )
                .await,
                handled,
                "Space release belongs to this press: {outcome}"
            );
            no_legacy_output(&mut harness).await;
        }
    });
}

#[test]
fn terminal_delivery_tab_to_caps41_field_requires_fresh_first_word_receipt() {
    fn commits(effects: &[Message]) -> Vec<String> {
        effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "CommitText")
            })
            .map(|effect| {
                let body = effect.body();
                let text = body.deserialize::<zbus::Variant<'_>>().unwrap();
                crate::ibus_interface::ibus_text_value_to_string(&text).unwrap()
            })
            .collect()
    }

    async fn committed_glyph(
        harness: &mut Harness,
        engine: &mut LayIbusEngine,
        serial: u32,
        ch: char,
        code: u32,
    ) {
        assert!(legacy_key(harness, engine, serial, replay_keyval(ch), code, 0).await);
        let effects = legacy_effects(harness).await;
        assert_eq!(commits(&effects), [ch.to_string()]);
        assert!(effects.iter().all(|effect| effect
            .header()
            .member()
            .is_none_or(|member| member.as_str() != "DeleteSurroundingText")));
        assert!(
            legacy_key(
                harness,
                engine,
                serial + 1,
                replay_keyval(ch),
                code,
                RELEASE_MASK,
            )
            .await
        );
        no_legacy_output(harness).await;
    }

    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_profiles_and_budget(
            "lay-ru",
            vec![profile("lay-ru")],
            CALLBACK_BUDGET,
        )
        .await;
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            Arc::new(Mutex::new(SharedState::default())),
            Some(harness.adapter.clone()),
            "lay-ime-ru",
            true,
            ime_config(),
        );
        engine.config.auto_replace = true;
        engine.config.auto_switch_layout = true;
        engine.config.nanda_autocorrect = true;
        engine.config.nanda_precognition = false;
        engine.config.correction_safety = "experimental".into();
        let config = engine.config.clone();
        start_source_free_unknown(&mut harness, &mut engine).await;
        engine.set_content_type_state(0, 0);
        engine.set_client_capabilities(41);
        assert!(engine.layout_gesture.layout_is_ru);
        for (index, (ch, code)) in [('п', 34), ('у', 18)].into_iter().enumerate() {
            committed_glyph(
                &mut harness,
                &mut engine,
                25_000 + index as u32 * 2,
                ch,
                code,
            )
            .await;
        }
        let previous = engine.live_context_token().unwrap();
        super::residuals::surrounding_receipt(&mut harness, &mut engine, "пу", 2, 2).await;
        assert_eq!(engine.committed_tail.buffer, "пу");

        // No completion is presented. Tab belongs to native focus motion and
        // must not append a text boundary or accept a nonexistent candidate.
        assert!(!legacy_key(&mut harness, &mut engine, 25_010, KEY_TAB, 15, 0).await);
        no_legacy_text_output(&mut harness).await;
        assert!(!legacy_key(&mut harness, &mut engine, 25_011, KEY_TAB, 15, RELEASE_MASK).await);
        no_legacy_output(&mut harness).await;
        super::residuals::actual_focus_out(&mut harness, &mut engine, 25_012).await;

        let next_context = "/org/freedesktop/IBus/InputContext_2";
        let focus_in = method_message(
            DISPATCH_SENDER,
            25_013,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &focus_in,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(bounded(harness.observer.process_next()).await.unwrap());
        bounded(engine.focus_in_id(
            focus_in.header(),
            next_context.to_string(),
            "test-client".to_string(),
        ))
        .await;
        // FocusIn reloads host config; restore only the controlled test config.
        engine.config = config;
        engine.set_client_capabilities(41);
        assert!(engine.layout_gesture.layout_is_ru);
        assert!(engine.client_context.surrounding_text_snapshot.is_none());
        forward_marker_bounded(&mut harness.peer).await;
        assert!(bounded(harness.observer.process_next()).await.unwrap());
        no_legacy_text_output(&mut harness).await;

        // Caps41 holds before the first printable. No Shift, Space, empty
        // snapshot or manual reactivation is inserted into the new field.
        for (index, (ch, code)) in [
            ('р', 35),
            ('а', 33),
            ('б', 51),
            ('о', 36),
            ('а', 33),
            ('е', 20),
            ('т', 49),
        ]
        .into_iter()
        .enumerate()
        {
            committed_glyph(
                &mut harness,
                &mut engine,
                25_020 + index as u32 * 2,
                ch,
                code,
            )
            .await;
        }
        let current = engine.live_context_token().unwrap();
        assert_ne!(current.owner.generation, previous.owner.generation);
        assert_ne!(
            current.activation.generation,
            previous.activation.generation
        );
        assert_eq!(current.activation.context.path.as_str(), next_context);
        assert!(!harness.adapter.revalidate(&previous));
        assert!(!engine.context_word_is_known());
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
        assert_eq!(engine.committed_tail.buffer, "рабоает");
        assert!(engine.capture_space_autocorrect_frame_identity().is_none());

        super::residuals::surrounding_receipt(&mut harness, &mut engine, "рабоает", 7, 7).await;
        let witnessed_epoch = engine.committed_tail.epoch;
        let witnessed_revision = engine.client_context.surrounding_observation_revision;
        assert!(engine.capture_space_autocorrect_frame_identity().is_some());

        // Actual callbacks delete/retype the final glyph. Literal equality
        // cannot revive the receipt from an earlier local commit epoch.
        assert!(!legacy_key(&mut harness, &mut engine, 25_040, KEY_BACKSPACE, 14, 0).await);
        no_legacy_text_output(&mut harness).await;
        assert_eq!(engine.committed_tail.buffer, "рабоае");
        assert!(
            !legacy_key(
                &mut harness,
                &mut engine,
                25_041,
                KEY_BACKSPACE,
                14,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
        committed_glyph(&mut harness, &mut engine, 25_042, 'т', 49).await;
        assert_eq!(engine.committed_tail.buffer, "рабоает");
        assert_ne!(engine.committed_tail.epoch, witnessed_epoch);
        assert_eq!(
            engine.client_context.surrounding_observation_revision,
            witnessed_revision
        );
        assert!(
            engine.capture_space_autocorrect_frame_identity().is_none(),
            "equal text cannot reuse a pre-delete receipt"
        );

        super::residuals::surrounding_receipt(&mut harness, &mut engine, "рабоает", 7, 7).await;
        let frame = engine.capture_space_autocorrect_frame_identity().unwrap();
        assert_eq!(
            frame.space_autocorrect_surrounding_revision,
            Some(engine.client_context.surrounding_observation_revision)
        );
        crate::space_autocorrect_prefetch::proof::install_full_lease(&frame, &engine.config);
        assert!(legacy_key(&mut harness, &mut engine, 25_050, KEY_SPACE, 57, 0).await);
        let effects = legacy_effects(&mut harness).await;
        let deletes = effects
            .iter()
            .filter(|effect| {
                effect
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "DeleteSurroundingText")
            })
            .map(|effect| effect.body().deserialize::<(i32, u32)>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(deletes, [(-7, 7)]);
        let text_order = effects
            .iter()
            .filter_map(|effect| {
                effect.header().member().and_then(|member| {
                    matches!(member.as_str(), "DeleteSurroundingText" | "CommitText")
                        .then(|| member.as_str().to_string())
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(text_order, ["DeleteSurroundingText", "CommitText"]);
        assert_eq!(commits(&effects), ["работает "]);
        assert_eq!(engine.committed_tail.buffer, "работает ");
        assert!(
            legacy_key(
                &mut harness,
                &mut engine,
                25_051,
                KEY_SPACE,
                57,
                RELEASE_MASK
            )
            .await
        );
        no_legacy_output(&mut harness).await;
    });
}

#[test]
fn native_restoration_uses_admitted_callbacks_for_first_and_second_words() {
    zbus::block_on(async {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "lay-native-restoration-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let names = [
            ("LAY_CONFIG_PATH", "config.json"),
            ("LAY_NANDA_WORD_USAGE_EVENTS", "events.jsonl"),
            ("LAY_NANDA_WORD_USAGE_COUNTS", "counts.json"),
            ("LAY_NANDA_WORD_USAGE_FEEDBACK_COUNTS", "feedback.json"),
            ("LAY_NANDA_USAGE_PRIOR", "legacy.json"),
            ("LAY_L4_CROSS_SCENE_INBOX", "l4-inbox"),
        ];
        let previous: Vec<_> = names
            .iter()
            .map(|(name, _)| (*name, std::env::var_os(name)))
            .collect();
        for (name, file) in names {
            std::env::set_var(name, directory.join(file));
        }
        let config_json = serde_json::json!({"text_backend":"ime", "auto_replace":false,
            "auto_switch_layout":false, "nanda_autocorrect":true, "nanda_precognition":false,
            "learning_log":true});
        let runtime_config: lay::config::LayConfig =
            serde_json::from_value(config_json.clone()).unwrap();
        std::fs::write(
            directory.join("config.json"),
            serde_json::to_vec(&config_json).unwrap(),
        )
        .unwrap();
        let usage_path = directory.join("events.jsonl");
        let preferences = usage_path.with_file_name("user_word_restorations.json");
        assert!(
            !usage_path.exists() && !preferences.exists(),
            "fresh isolated learning root required"
        );
        for prefix in ["", "плачу ", "сейчас "] {
            crate::tail_memory::take_native_restoration_feedback();
            let mut harness = bootstrap_harness_with_profiles_and_budget(
                "lay-ru",
                vec![profile("lay-ru")],
                CALLBACK_BUDGET,
            )
            .await;
            let mut engine = LayIbusEngine::new_from_component(
                TARGET_PATH.into(),
                Arc::new(Mutex::new(SharedState::default())),
                Some(harness.adapter.clone()),
                "lay-ime-ru",
                true,
                runtime_config.clone(),
            );
            engine.config.auto_replace = false;
            engine.config.auto_switch_layout = false;
            engine.config.nanda_autocorrect = true;
            engine.config.nanda_precognition = false;
            lay::config::publish_runtime_config(&engine.config);
            start_source_free_unknown(&mut harness, &mut engine).await;
            engine.set_content_type_state(crate::engine::IBUS_INPUT_PURPOSE_TERMINAL, 0);
            engine.set_client_capabilities(9);
            engine.client_context.cursor_cell_width = 8;
            let mut serial = 37_000;
            // Native Enter establishes the existing reducer's next-word start.
            assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_ENTER, 28, 0).await);
            legacy_effects(&mut harness).await;
            serial += 1;
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial,
                    KEY_ENTER,
                    28,
                    RELEASE_MASK
                )
                .await
            );
            legacy_effects(&mut harness).await;
            assert!(engine.context_word_is_known());
            for ch in format!("{prefix}криптой").chars() {
                let keyval = replay_keyval(ch);
                let code = (1..=57)
                    .find(|&code| lay::keyboard::keycode_to_ru_char(code, false) == Some(ch))
                    .unwrap_or(57) as u32;
                serial += 1;
                assert!(!legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
                legacy_effects(&mut harness).await;
                serial += 1;
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial,
                        keyval,
                        code,
                        RELEASE_MASK
                    )
                    .await
                );
                legacy_effects(&mut harness).await;
            }
            assert_eq!(engine.committed_tail.buffer, format!("{prefix}криптой"));
            serial += 1;
            let key = legacy_key_message_at(serial, TARGET_PATH, KEY_SPACE, 57, 0);
            harness.peer.detached_callback_reply_serials.insert(serial);
            harness.peer.connection.send(&key).await.unwrap();
            assert!(bounded(harness.observer.process_next()).await.unwrap());
            let crate::context_admission::KeyCallbackObservation::Owned(callback) = engine
                .begin_context_key_callback(&key.header(), Instant::now(), false)
                .await
            else {
                panic!("admitted correction callback")
            };
            let before = engine.committed_tail.buffer.clone();
            let emitter =
                zbus::object_server::SignalEmitter::new(&harness.connection, TARGET_PATH).unwrap();
            assert!(engine
                .replace_committed_tail(
                    &mut crate::output::EngineOutput::legacy(&emitter),
                    crate::state::CommittedTailReplaceRequest::ime_autocorrect(
                        7,
                        "криптон ".into()
                    )
                    .with_outcome_feedback(
                        crate::engine::PendingSystemOutcomeFeedback {
                            original: "криптой".into(),
                            replacement: "криптон ".into(),
                            source: lay::text_edit::VisibleTailSource::ImeCommittedTail,
                            kind: crate::engine::SystemOutcomeKind::Correction,
                        }
                    ),
                )
                .await
                .unwrap());
            engine.settle_context_key_callback(Some(&callback), KEY_SPACE, 57, 0, &before, true);
            legacy_effects(&mut harness).await;
            assert!(
                engine.committed_tail.pending_completion_learning.is_some(),
                "origin {prefix:?}"
            );
            assert!(crate::tail_memory::take_native_restoration_feedback().is_empty());
            serial += 1;
            legacy_key(
                &mut harness,
                &mut engine,
                serial,
                KEY_SPACE,
                57,
                RELEASE_MASK,
            )
            .await;
            legacy_effects(&mut harness).await;
            for (keyval, code) in [
                (crate::protocol::KEY_BACKSPACE, 14),
                (crate::protocol::KEY_BACKSPACE, 14),
                (replay_keyval('й'), 16),
            ] {
                serial += 1;
                assert!(!legacy_key(&mut harness, &mut engine, serial, keyval, code, 0).await);
                legacy_effects(&mut harness).await;
                serial += 1;
                assert!(
                    !legacy_key(
                        &mut harness,
                        &mut engine,
                        serial,
                        keyval,
                        code,
                        RELEASE_MASK
                    )
                    .await
                );
                legacy_effects(&mut harness).await;
            }
            assert_eq!(engine.committed_tail.buffer, format!("{prefix}криптой"));
            assert_eq!(
                engine.context_word_is_known(),
                !prefix.is_empty(),
                "existing reducer remains authoritative after native editing"
            );
            serial += 1;
            assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_SPACE, 57, 0).await);
            let effects = legacy_effects(&mut harness).await;
            assert!(effects
                .iter()
                .all(
                    |effect| effect.header().member().is_none_or(|member| !matches!(
                        member.as_str(),
                        "CommitText" | "DeleteSurroundingText"
                    ))
                ));
            assert_eq!(engine.committed_tail.buffer, format!("{prefix}криптой "));
            assert!(
                engine.context_word_is_known(),
                "literal Space settles the original reducer"
            );
            assert_eq!(
                crate::tail_memory::take_native_restoration_feedback(),
                [("криптой".into(), "криптон".into())],
                "admitted preference {prefix:?}"
            );
        }
        // The real producer must reach the existing async usage writer, not
        // only the test spy. Three distinct origins persist three episode IDs.
        let deadline = Instant::now() + Duration::from_secs(5);
        let (votes, events) = loop {
            let votes = std::fs::read_to_string(&preferences)
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
            let events: Vec<serde_json::Value> = std::fs::read_to_string(&usage_path)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .filter(|row| {
                    row["source"] == "user_correction" && row["restoration_observed"] == true
                })
                .collect();
            if votes
                .as_ref()
                .and_then(|row| row["криптой"].as_array())
                .is_some_and(|rows| rows.len() == 3)
                && events.len() == 3
            {
                break (votes.unwrap(), events);
            }
            assert!(
                Instant::now() < deadline,
                "three native preferences were not persisted: {votes:?}, events={events:?}"
            );
            async_io::Timer::after(Duration::from_millis(10)).await;
        };
        let episodes: std::collections::BTreeSet<_> = events
            .iter()
            .map(|row| {
                assert_eq!(row["from"], "криптой");
                assert_eq!(row["to"], "криптой");
                assert_eq!(row["proposal"], "криптон");
                assert_eq!(row["outcome"], "confirmed_positive");
                row["episode_id"].as_str().unwrap().to_owned()
            })
            .collect();
        assert_eq!(episodes.len(), 3);
        let persisted: std::collections::BTreeSet<_> = votes["криптой"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(persisted, episodes);
        for (name, value) in previous {
            if let Some(value) = value {
                std::env::set_var(name, value);
            } else {
                std::env::remove_var(name);
            }
        }
        std::fs::remove_dir_all(directory).unwrap();
    });
}

// Numbers count observed key edges (press and release). A final Set can
// precede release of the fourth replacement key. These orders come from the
// private GNOME GTK3 OPEN01 and OPEN02 captures.
#[derive(Clone, Copy)]
enum Td410Event {
    Reset,
    Surface(&'static str),
    MovedCaret(&'static str),
}

const TD410_C1: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (0, Td410Event::Surface("ghjd")),
    (3, Td410Event::Reset),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("gh")),
    (6, Td410Event::Reset),
    (6, Td410Event::Surface("g")),
    (6, Td410Event::Surface("g")),
    (6, Td410Event::Surface("g")),
    (11, Td410Event::Reset),
    (11, Td410Event::Surface("п")),
    (11, Td410Event::Surface("п")),
    (11, Td410Event::Surface("п")),
    (15, Td410Event::Surface("пр")),
    (15, Td410Event::Surface("про")),
];

const TD410_C2: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (0, Td410Event::Surface("ghjd")),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("ghj")),
    (4, Td410Event::Reset),
    (5, Td410Event::Reset),
    (5, Td410Event::Surface("g")),
    (5, Td410Event::Surface("g")),
    (9, Td410Event::Reset),
    (9, Td410Event::Surface("п")),
    (9, Td410Event::Surface("п")),
    (11, Td410Event::Surface("пр")),
    (11, Td410Event::Surface("пр")),
    (11, Td410Event::Surface("пр")),
    (15, Td410Event::Surface("про")),
];

const TD410_D1: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (2, Td410Event::Reset),
    (2, Td410Event::Surface("ghj")),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("gh")),
    (4, Td410Event::Surface("gh")),
    (4, Td410Event::Surface("gh")),
    (8, Td410Event::Reset),
    (9, Td410Event::Reset),
    (9, Td410Event::Surface("п")),
    (9, Td410Event::Surface("п")),
    (9, Td410Event::Surface("п")),
    (13, Td410Event::Surface("пр")),
    (13, Td410Event::Surface("про")),
    (13, Td410Event::Surface("про")),
];

const TD410_D2: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (2, Td410Event::Reset),
    (2, Td410Event::Surface("ghj")),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("gh")),
    (6, Td410Event::Reset),
    (6, Td410Event::Surface("g")),
    (8, Td410Event::Reset),
    (8, Td410Event::Surface("")),
    (8, Td410Event::Surface("")),
    (12, Td410Event::Surface("п")),
    (12, Td410Event::Surface("пр")),
    (12, Td410Event::Surface("пр")),
    (14, Td410Event::Surface("про")),
    (14, Td410Event::Surface("про")),
];

const TD410_OPEN02: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (2, Td410Event::Reset),
    (2, Td410Event::Surface("ghj")),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("gh")),
    (6, Td410Event::Reset),
    (6, Td410Event::Surface("g")),
    (8, Td410Event::Reset),
    (8, Td410Event::Surface("")),
    (8, Td410Event::Surface("")),
    (8, Td410Event::Surface("")),
    (13, Td410Event::Surface("п")),
    (14, Td410Event::Surface("пр")),
    (14, Td410Event::Surface("пр")),
    (16, Td410Event::Surface("про")),
];

const TD410_ONE_EMPTY: &[(usize, Td410Event)] = &[
    (0, Td410Event::Surface("ghjd")),
    (0, Td410Event::Surface("ghjd")),
    (3, Td410Event::Reset),
    (4, Td410Event::Reset),
    (4, Td410Event::Surface("gh")),
    (6, Td410Event::Reset),
    (6, Td410Event::Surface("g")),
    (6, Td410Event::Surface("g")),
    (9, Td410Event::Reset),
    (9, Td410Event::Surface("")),
    (10, Td410Event::Surface("п")),
    (10, Td410Event::Surface("п")),
    (12, Td410Event::Surface("пр")),
    (12, Td410Event::Surface("пр")),
    (14, Td410Event::Surface("про")),
];

async fn td410_drain_replay_output(harness: &mut Harness, engine: &LayIbusEngine) {
    for signal in legacy_effects(harness).await {
        let name = signal.header().member().unwrap().as_str().to_owned();
        match name.as_str() {
            "UpdateProperty" => {
                assert_input_mode_update(&signal, engine, engine.layout_gesture.layout_is_ru)
            }
            "RequireSurroundingText"
            | "UpdatePreeditText"
            | "UpdatePreeditTextWithMode"
            | "ShowPreeditText"
            | "HidePreeditText" => (),
            _ => panic!("unexpected local signal during native replay: {name}"),
        }
    }
}

async fn td410_replay_edge(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    step: usize,
    serial: &mut u32,
    ingress_reset: bool,
) {
    let (keyval, keycode) = if step <= 8 {
        (KEY_BACKSPACE, 14)
    } else {
        const LETTERS: [char; 4] = ['п', 'р', 'о', 'в'];
        const CODES: [u32; 4] = [34, 35, 36, 32];
        let index = (step - 9) / 2;
        (replay_keyval(LETTERS[index]), CODES[index])
    };
    let state = if step.is_multiple_of(2) {
        RELEASE_MASK
    } else {
        0
    };
    *serial += 1;
    if !ingress_reset {
        assert!(!legacy_key(harness, engine, *serial, keyval, keycode, state).await);
        td410_drain_replay_output(harness, engine).await;
        return;
    }
    assert_eq!(step, 9);
    let key = legacy_key_message_at(*serial, TARGET_PATH, keyval, keycode, state);
    harness.peer.detached_callback_reply_serials.insert(*serial);
    harness.peer.connection.send(&key).await.unwrap();
    assert!(bounded(harness.observer.process_next()).await.unwrap());
    *serial += 1;
    let reset = method_message(
        DISPATCH_SENDER,
        *serial,
        TARGET_PATH,
        ENGINE_INTERFACE,
        "Reset",
    );
    send_manually_dispatched_callback(&mut harness.peer, &reset, TARGET_PATH, ENGINE_INTERFACE)
        .await;
    assert!(bounded(harness.observer.process_next()).await.unwrap());
    // Only the ingress observer runs ahead. Complete the engine callbacks in
    // real order, press first and Reset second.
    assert!(!run_received_legacy_key(harness, engine, &key, keyval, keycode, state).await);
    td410_drain_replay_output(harness, engine).await;
    assert!(engine.committed_tail.last_input_at.is_some());
    engine.committed_tail.last_input_at = Some(Instant::now());
    engine
        .reset(
            reset.header(),
            zbus::object_server::SignalEmitter::new(&harness.connection, engine.path.clone())
                .unwrap(),
        )
        .await
        .unwrap();
    no_legacy_text_output(harness).await;
}

async fn td410_open_replay(
    prefix: &str,
    order: &[(usize, Td410Event)],
    final_edge: usize,
    ingress_before_press_settlement: bool,
) -> (Harness, LayIbusEngine) {
    let (mut harness, mut engine) =
        armed_exact_replay_with_test_prefix("ghjd", "ghjd", true, true, Some(prefix)).await;
    let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
        engine.committed_tail.autocorrect_suppression.as_ref()
    else {
        panic!("the first manual handoff must arm native replay");
    };
    assert!(scope.source_token.is_some());
    assert_eq!(scope.observed_external_prefix.as_deref(), Some(prefix));
    assert_eq!(scope.replacement, "пров");
    let source_epoch = engine.committed_tail.epoch;
    let mut serial = 25_100;
    let mut pending = order.iter().peekable();
    for edge in 0..=final_edge {
        let ahead = ingress_before_press_settlement && edge == 9;
        if edge > 0 {
            td410_replay_edge(&mut harness, &mut engine, edge, &mut serial, ahead).await;
        }
        if ahead {
            assert!(matches!(pending.next(), Some((9, Td410Event::Reset))));
        }
        while pending.peek().is_some_and(|(slot, _)| *slot == edge) {
            match pending.next().unwrap().1 {
                Td410Event::Reset => {
                    serial += 1;
                    text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
                }
                Td410Event::Surface(text) => {
                    let surface = format!("{prefix}{text}");
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, &surface).await;
                }
                Td410Event::MovedCaret(text) => {
                    let surface = format!("{prefix}{text}");
                    let cursor = surface.chars().count() as u32 - 1;
                    super::residuals::surrounding_receipt(
                        &mut harness,
                        &mut engine,
                        &surface,
                        cursor,
                        cursor,
                    )
                    .await;
                }
            }
        }
    }
    assert!(pending.next().is_none());
    assert_eq!(engine.committed_tail.buffer, "пров");
    assert_eq!(engine.committed_tail.epoch, source_epoch + 8);
    (harness, engine)
}

async fn td410_enqueue_final_release(harness: &mut Harness, engine: &LayIbusEngine) -> Message {
    let serial = 25_200;
    let token = engine.live_context_token().unwrap();
    let key = legacy_key_message_at(serial, TARGET_PATH, replay_keyval('в'), 32, RELEASE_MASK);
    harness.peer.detached_callback_reply_serials.insert(serial);
    harness.peer.connection.send(&key).await.unwrap();
    assert!(bounded(harness.observer.process_next()).await.unwrap());
    assert!(!harness.adapter.revalidate_bridge(&token));
    key
}

async fn td410_settle_final_release(
    harness: &mut Harness,
    engine: &mut LayIbusEngine,
    key: &Message,
) {
    assert!(
        !run_received_legacy_key(harness, engine, key, replay_keyval('в'), 32, RELEASE_MASK).await
    );
    td410_drain_replay_output(harness, engine).await;
}

#[test]
fn td410_gnome_gtk3_completed_replay_admits_third_manual_toggle() {
    zbus::block_on(async {
        for (name, prefix, order, final_edge, ingress_ahead, partial) in [
            ("C1", "", TD410_C1, 15, false, true),
            ("C2", "", TD410_C2, 15, false, true),
            ("D1", "", TD410_D1, 15, true, true),
            ("D1 queued release", "", TD410_D1, 15, true, true),
            ("D2", "", TD410_D2, 16, false, false),
            ("OPEN02", "привет ", TD410_OPEN02, 16, false, false),
            (
                "single empty callback",
                "",
                TD410_ONE_EMPTY,
                16,
                false,
                false,
            ),
        ] {
            let (mut harness, mut engine) =
                td410_open_replay(prefix, order, final_edge, ingress_ahead).await;
            assert_eq!(
                harness
                    .adapter
                    .shared
                    .reducer
                    .lock()
                    .unwrap()
                    .latest_tail_epoch,
                engine.committed_tail.epoch,
                "{name} reducer epoch",
            );
            let before = engine.context_word_scope.as_ref().unwrap().lineage();
            assert_eq!(
                before.completeness,
                WordCompleteness::UnknownStart,
                "{name}"
            );
            if partial {
                assert!((1..4).contains(&before.observed_suffix_chars), "{name}");
                assert!(
                    engine.exact_replay_reset_provenance(true).is_some(),
                    "{name}"
                );
            }
            let queued_release = if name == "D1 queued release" {
                Some(td410_enqueue_final_release(&mut harness, &engine).await)
            } else {
                None
            };
            let text = format!("{prefix}пров");
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &text).await;
            if let Some(release) = queued_release.as_ref() {
                assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                td410_settle_final_release(&mut harness, &mut engine, release).await;
            } else if final_edge == 15 {
                let mut release_serial = 25_200;
                td410_replay_edge(&mut harness, &mut engine, 16, &mut release_serial, false).await;
            }
            assert_eq!(
                engine.context_word_scope.as_ref().unwrap().lineage(),
                before,
                "{name}"
            );
            if partial {
                assert!(
                    engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                    "{name}"
                );
                assert!(!engine.context_observed_suffix_is_exact_current(), "{name}");
                assert!(
                    engine.exact_replay_reset_provenance(true).is_none(),
                    "{name}"
                );
            }
            let (mut engine, result) =
                super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            assert_eq!(result, Ok((3, false)), "{name}");
            assert!(!engine.context_word_is_known(), "{name}");
            if partial {
                engine.set_layout_is_ru(false);
                assert!(
                    engine.arm_exact_manual_toggle_autocorrect_suppression(
                        "пров",
                        engine.committed_tail.epoch,
                        TARGET_PATH,
                        false,
                    ),
                    "{name}"
                );
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &text).await;
                assert!(
                    !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                    "{name}"
                );
                assert!(
                    engine.exact_replay_reset_provenance(true).is_none(),
                    "{name}"
                );
            }
        }
    });
}

#[test]
fn td410_gnome_gtk3_completed_replay_rejects_foreign_or_spent_receipts() {
    zbus::block_on(async {
        const PREFIX: &str = "привет ";
        const FIELD: &str = "привет пров";
        for scenario in [
            "prefix",
            "suffix",
            "selection",
            "cursor",
            "stale_cursor",
            "progress_cursor",
            "earlier_prefix",
            "earlier_cursor",
            "first_prefix",
            "first_cursor",
            "before_reset",
            "missing",
            "stale_missing",
            "queued_cursor",
            "reset",
            "focus",
            "cancel",
            "gtk4",
            "kde",
            "native_document",
            "epoch",
        ] {
            let mut order = TD410_D1.to_vec();
            let bad_progress = match scenario {
                "earlier_prefix" => Some((13, "про", Td410Event::Surface("чуж"))),
                "earlier_cursor" => Some((13, "про", Td410Event::MovedCaret("про"))),
                "first_prefix" => Some((9, "п", Td410Event::Surface("ч"))),
                "first_cursor" => Some((9, "п", Td410Event::MovedCaret("п"))),
                "before_reset" => Some((0, "ghjd", Td410Event::Surface("xxxx"))),
                _ => None,
            };
            if let Some((edge, old, contradiction)) = bad_progress {
                let index = order
                    .iter()
                    .rposition(|&(slot, event)| {
                        slot == edge && matches!(event, Td410Event::Surface(text) if text == old)
                    })
                    .expect("captured progress receipt");
                order[index] = (edge, contradiction);
            }
            let final_edge = if scenario == "queued_cursor" { 15 } else { 16 };
            let (mut harness, mut engine) =
                td410_open_replay(PREFIX, &order, final_edge, true).await;
            let reducer_epoch = harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .latest_tail_epoch;
            let mirror_epoch = engine.committed_tail.epoch;
            if scenario == "before_reset" {
                // The early contradiction spends the source before the Reset
                // can reconcile retired callbacks with the replay mirror.
                assert!(
                    reducer_epoch < mirror_epoch,
                    "{reducer_epoch} < {mirror_epoch}"
                );
            } else {
                assert_eq!(reducer_epoch, mirror_epoch, "{scenario}");
            }
            assert_eq!(
                engine.exact_replay_reset_provenance(true).is_some(),
                bad_progress.is_none(),
                "{scenario}"
            );
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{scenario}"
            );
            let end = FIELD.chars().count() as u32;
            if matches!(
                scenario,
                "stale_cursor" | "stale_missing" | "focus" | "cancel" | "reset"
            ) {
                exact_replay_surrounding_receipt(&mut harness, &mut engine, FIELD).await;
                assert!(
                    engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                    "{scenario}"
                );
            }
            match scenario {
                "prefix" => {
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "другое пров").await
                }
                "suffix" => {
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, "привет плод").await
                }
                "selection" => {
                    super::residuals::surrounding_receipt(
                        &mut harness,
                        &mut engine,
                        FIELD,
                        end,
                        end - 1,
                    )
                    .await
                }
                "cursor" | "stale_cursor" => {
                    super::residuals::surrounding_receipt(
                        &mut harness,
                        &mut engine,
                        FIELD,
                        end - 1,
                        end - 1,
                    )
                    .await
                }
                "progress_cursor" => {
                    let prior = "привет про";
                    exact_replay_surrounding_receipt(&mut harness, &mut engine, prior).await;
                    super::residuals::surrounding_receipt(
                        &mut harness,
                        &mut engine,
                        prior,
                        end - 2,
                        end - 2,
                    )
                    .await;
                }
                "earlier_prefix" | "earlier_cursor" | "first_prefix" | "first_cursor"
                | "before_reset" => (),
                "missing" | "stale_missing" => engine.observe_external_surrounding_text(None),
                "queued_cursor" => {
                    let release = td410_enqueue_final_release(&mut harness, &engine).await;
                    super::residuals::surrounding_receipt(
                        &mut harness,
                        &mut engine,
                        FIELD,
                        end - 1,
                        end - 1,
                    )
                    .await;
                    td410_settle_final_release(&mut harness, &mut engine, &release).await;
                }
                "reset" => text_free_owned_soft_reset(&mut harness, &mut engine, 25_201).await,
                "focus" => {
                    let old = engine.live_context_token().unwrap();
                    super::residuals::actual_focus_out(&mut harness, &mut engine, 25_201).await;
                    let config = engine.config.clone();
                    let focus_in = method_message(
                        DISPATCH_SENDER,
                        25_202,
                        TARGET_PATH,
                        ENGINE_INTERFACE,
                        "FocusInId",
                    );
                    send_manually_dispatched_callback(
                        &mut harness.peer,
                        &focus_in,
                        TARGET_PATH,
                        ENGINE_INTERFACE,
                    )
                    .await;
                    assert!(bounded(harness.observer.process_next()).await.unwrap());
                    bounded(engine.focus_in_id(
                        focus_in.header(),
                        "/org/freedesktop/IBus/InputContext_2".into(),
                        "gtk3-im:example".into(),
                    ))
                    .await;
                    engine.config = config;
                    engine.set_client_capabilities(41);
                    forward_marker_bounded(&mut harness.peer).await;
                    assert!(bounded(harness.observer.process_next()).await.unwrap());
                    no_legacy_text_output(&mut harness).await;
                    assert!(!harness.adapter.revalidate(&old));
                }
                "cancel" => engine.revoke_context_word(),
                "gtk4" => {
                    engine.client_context.focus_receipt = Some("/field\u{1f}gtk4-im:example".into())
                }
                "kde" => engine.config.layout_backend = "kde".into(),
                "native_document" => engine.observe_document_snapshot(Some(
                    SurroundingTextSnapshot::new(FIELD.into(), end, end),
                )),
                "epoch" => {
                    harness
                        .adapter
                        .shared
                        .reducer
                        .lock()
                        .unwrap()
                        .latest_tail_epoch += 1
                }
                _ => unreachable!(),
            }
            if scenario != "native_document" {
                exact_replay_surrounding_receipt(&mut harness, &mut engine, FIELD).await;
            }
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{scenario}"
            );
            assert!(
                !engine.context_observed_suffix_is_exact_current(),
                "{scenario}"
            );
            let (_, result) = super::residuals::cycle09_manual_toggle(&mut harness, engine).await;
            assert_eq!(result, Ok((0, false)), "{scenario}");
        }
    });
}
