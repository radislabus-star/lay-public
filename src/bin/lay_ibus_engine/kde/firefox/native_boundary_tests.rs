//! Reuse the actual native replay callbacks and Reset/SSI contract. The explicit
//! current-Firefox fact substitutes only the desktop observation in this proof;
//! it supplies neither a replay scope nor mutation authority.
use super::*;

async fn partial_replay(stock: bool, letters: usize) -> (Harness, LayIbusEngine, u64) {
    let (mut harness, mut engine) = armed_exact_replay("prefix abc ", "abc ", true, false).await;
    engine.config.layout_backend = "kde".into();
    engine.client_context.exact_surrounding_refresh_available = !stock;
    exact_replay_surrounding_receipt(&mut harness, &mut engine, " prefix abc ").await;
    let epoch = engine.committed_tail.epoch;
    for serial in 0..4 {
        for state in [0, RELEASE_MASK] {
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    28_000 + serial * 2 + u32::from(state != 0),
                    KEY_BACKSPACE,
                    14,
                    state,
                )
                .await
            );
        }
    }
    if stock {
        text_free_owned_soft_reset(&mut harness, &mut engine, 28_008).await;
        exact_replay_surrounding_receipt(&mut harness, &mut engine, " prefix ab").await;
    }
    let mut expected = String::from(" prefix ");
    for (offset, (key, code)) in [('ф', 30), ('и', 48), ('с', 46)]
        .into_iter()
        .take(letters)
        .enumerate()
    {
        for state in [0, RELEASE_MASK] {
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    28_010 + 2 * offset as u32 + u32::from(state != 0),
                    0x0100_0000 | key as u32,
                    code,
                    state,
                )
                .await
            );
        }
        expected.push(key);
    }
    no_legacy_text_output(&mut harness).await;
    assert_eq!(engine.committed_tail.buffer, expected);
    text_free_owned_soft_reset(&mut harness, &mut engine, 28_018).await;
    assert!(engine.context_reset_rereceipt.is_some());
    (harness, engine, epoch)
}

// Stock Firefox can deliver a snapshot of the erased source after the
// last replay press, before releasing Space. No text from that snapshot
// can be reused as a manual range.
async fn delayed_erasure_at_space(case: &str) {
    let (mut harness, mut engine) = armed_exact_replay("ghbdtn ", "ghbdtn ", true, false).await;
    engine.config.layout_backend = "kde".into();
    assert!(!engine.client_context.exact_surrounding_refresh_available);
    let epoch = engine.committed_tail.epoch;
    let mut serial = 29_000;
    for _ in "ghbdtn ".chars() {
        for state in [0, RELEASE_MASK] {
            assert!(!legacy_key(&mut harness, &mut engine, serial, KEY_BACKSPACE, 14, state).await);
            serial += 1;
        }
    }
    text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
    serial += 1;
    for ch in "привет ".chars() {
        for state in [0, RELEASE_MASK] {
            let code = if ch == ' ' { 57 } else { 30 };
            assert!(
                !legacy_key(
                    &mut harness,
                    &mut engine,
                    serial,
                    replay_keyval(ch),
                    code,
                    state
                )
                .await
            );
            serial += 1;
            if ch == ' ' && state == 0 {
                assert!(engine.native_replay_processed(epoch, TARGET_PATH, true));
                assert_eq!(engine.committed_tail.buffer, " привет ");
                let snapshot = SurroundingTextSnapshot::new(" gh".into(), 3, 3);
                assert!(engine.exact_replay_contains_prior_snapshot(&snapshot));
                assert!(engine.context_reset_rereceipt.is_some(), "closing seed");
                let mut view = snapshot;
                match case {
                    "other-desktop" => engine.config.layout_backend = "gnome".into(),
                    "selection" => view.anchor_pos = 0,
                    "changed" => view.text = " gx".into(),
                    "wrong-prefix" => view.text = "xgh".into(),
                    "old-whole" => view = SurroundingTextSnapshot::new(" ghbdtn ".into(), 8, 8),
                    "lost-pair" => engine.shared.lock().unwrap().autocorrect_suppression = None,
                    _ => {}
                }
                engine.observe_external_surrounding_text_for_owned_erasure(
                    Some(view),
                    case != "other-client",
                );
                assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                assert!(!engine.context_reset_rereceipt_manual_refresh_allowed());
                assert_eq!(
                    engine.context_reset_rereceipt.is_some(),
                    matches!(case, "exact" | "changed-final"),
                    "late deletion at Space {case}"
                );
            }
        }
    }
    text_free_owned_soft_reset(&mut harness, &mut engine, serial).await;
    let actual = if case == "changed-final" {
        " привет x"
    } else {
        " привет "
    };
    exact_replay_surrounding_receipt(&mut harness, &mut engine, actual).await;
    assert_eq!(
        engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
        case == "exact",
        "final receipt {case}"
    );
    no_legacy_text_output(&mut harness).await;
}

#[test]
fn kde_firefox_first_target_after_erasure_waits_for_exact_final_caret() {
    for case in [
        "exact",
        "changed-final",
        "other-desktop",
        "other-client",
        "selection",
        "wrong-prefix",
        "changed",
        "old-whole",
        "lost-pair",
    ] {
        zbus::block_on(bounded(delayed_erasure_at_space(case)));
    }
    for case in [
        "active-origin",
        "active-reverse",
        "active-wrong-width",
        "active-wrong-letter",
        "active-selection",
        "active-old-revision",
        "active-wrong-final",
        "active-other-client",
        "first",
        "second",
        "separator",
        "separator-extra",
        "separator-body",
        "old-revision",
        "other-focus",
        "other-layout",
        "no-previous",
        "expired",
        "selection",
        "wrong-prefix",
        "other-client",
        "gnome",
        "old-caret",
        "earlier-target",
        "spent",
        "wrong-final",
    ] {
        zbus::block_on(bounded(async {
            let active = case.starts_with("active-");
            let (tail, suffix, target_ru) = if case == "active-reverse" {
                ("ghbdtn", "ghbdtn", true)
            } else if active {
                ("привет", "привет", false)
            } else if case == "second" || case.starts_with("separator") {
                ("prefix ntrcn ", "ntrcn ", true)
            } else {
                ("привет ", "привет ", false)
            };
            let (mut harness, mut engine, scope, inserted) =
                replay_prefix_then_reset(tail, suffix, target_ru).await;
            engine.config.layout_backend = if case == "gnome" { "gnome" } else { "kde" }.into();
            assert!(!engine.client_context.exact_surrounding_refresh_available);
            let start = &scope.unchanged_prefix;
            // Last actual view before the remaining native keys is an old,
            // partially erased source. No target progress is implied.
            let prior = if case == "earlier-target" {
                &scope.replacement
            } else {
                &scope.original_suffix
            };
            let width = if active { 2 } else { 4 };
            let old = format!("{start}{}", prior.chars().take(width).collect::<String>());
            exact_replay_surrounding_receipt(&mut harness, &mut engine, &old).await;
            for (i, ch) in scope.replacement.chars().skip(inserted).enumerate() {
                let serial = 23_160 + 2 * i as u32;
                for state in [0, RELEASE_MASK] {
                    assert!(
                        !legacy_key(
                            &mut harness,
                            &mut engine,
                            serial + u32::from(state != 0),
                            replay_keyval(ch),
                            if ch == ' ' { 57 } else { 30 },
                            state,
                        )
                        .await
                    );
                }
            }
            text_free_owned_soft_reset(&mut harness, &mut engine, 23_180).await;
            assert!(engine.context_reset_rereceipt.is_some());
            let mut view = format!(
                "{start}{}",
                scope.replacement.chars().take(width).collect::<String>()
            );
            if case == "active-wrong-width" {
                view.push(scope.replacement.chars().nth(width).unwrap());
            } else if case == "active-wrong-letter" {
                view.pop();
                view.push('q');
            }
            let base = start.chars().count() as u32;
            let caret = if case.starts_with("separator") {
                view = format!("{}\u{a0}", start.strip_suffix(' ').unwrap());
                if case == "separator-extra" {
                    view.push('\u{a0}');
                } else if case == "separator-body" {
                    view.replace_range(1..2, "X");
                }
                view.chars().count() as u32
            } else if active || case == "old-caret" {
                base
            } else {
                base + 2
            };
            let anchor = match case {
                "selection" => base,
                "active-selection" => base + 1,
                _ => caret,
            };
            if case == "wrong-prefix" {
                view.replace_range(..start.len(), "X");
            }
            if case == "spent" {
                engine.shared.lock().unwrap().autocorrect_suppression = None;
            }
            let history = &mut engine.client_context.native_replay_progress;
            match case {
                "old-revision" | "active-old-revision" => {
                    history.as_mut().unwrap().observation_revision += 1
                }
                "other-focus" => history.as_mut().unwrap().focus_serial += 1,
                "other-layout" => history.as_mut().unwrap().layout_generation += 1,
                "no-previous" => *history = None,
                "expired" => {
                    let entry = &mut history.as_mut().unwrap().scope;
                    entry.expires_at = Instant::now() - Duration::from_secs(1);
                    let expired = Some(crate::protocol::AutocorrectSuppression::ExactReplay(
                        entry.clone(),
                    ));
                    engine.committed_tail.autocorrect_suppression = expired.clone();
                    engine.shared.lock().unwrap().autocorrect_suppression = expired;
                }
                _ => {}
            }
            engine.observe_external_surrounding_text_for_owned_erasure(
                Some(SurroundingTextSnapshot::new(view, caret, anchor)),
                !matches!(case, "other-client" | "active-other-client"),
            );
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{case}"
            );
            assert!(
                !engine.context_reset_rereceipt_manual_refresh_allowed(),
                "{case}"
            );
            let retain = matches!(
                case,
                "first"
                    | "second"
                    | "separator"
                    | "wrong-final"
                    | "active-origin"
                    | "active-reverse"
                    | "active-wrong-final"
            );
            assert_eq!(engine.context_reset_rereceipt.is_some(), retain, "{case}");
            if retain {
                assert!(!engine.context_reset_rereceipt.as_ref().unwrap().confirmed);
                text_free_owned_soft_reset(&mut harness, &mut engine, 23_182).await;
                let mut actual = format!("{start}{}", scope.replacement);
                let wrong_final = matches!(case, "wrong-final" | "active-wrong-final");
                if wrong_final {
                    actual.push('z');
                }
                exact_replay_surrounding_receipt(&mut harness, &mut engine, &actual).await;
                assert_eq!(
                    engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                    !wrong_final,
                    "{case}",
                );
            }
            no_legacy_text_output(&mut harness).await;
        }));
    }
}

// A completed edit may be reported only at the next physical key.
// No waiting gesture, suppression extension or alternate transport.
async fn missing_source_cannot_confirm_full_boundary() {
    use crate::protocol::AutocorrectSuppression::ExactReplay;
    let (mut h, mut e, epoch) = partial_replay(true, 3).await;
    for state in [0, RELEASE_MASK] {
        assert!(
            !legacy_key(
                &mut h,
                &mut e,
                28_020 + u32::from(state != 0),
                KEY_SPACE,
                57,
                state
            )
            .await
        );
    }
    assert!(e.native_replay_processed(epoch, TARGET_PATH, true));
    assert!(
        matches!(e.committed_tail.autocorrect_suppression.as_ref(), Some(ExactReplay(scope)) if scope.source_token.is_none())
    );
    text_free_owned_soft_reset(&mut h, &mut e, 28_030).await;
    let actual = SurroundingTextSnapshot::new(" prefix фис\u{a0}".into(), 12, 12);
    e.observe_external_surrounding_text_for_owned_erasure(Some(actual), true);
    assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    no_legacy_text_output(&mut h).await;
}

#[test]
fn kde_firefox_delayed_erased_boundary_keeps_only_inert_native_lineage() {
    zbus::block_on(bounded(missing_source_cannot_confirm_full_boundary()));
    zbus::block_on(bounded(async {
        // A rich field can report the emptied second word after any number
        // of verified letters, including the last one before the separator.
        for (stock, letters, closing) in [
            (true, 1, " "),
            (true, 1, "\u{a0}"),
            (true, 2, " "),
            (true, 3, " "),
            (true, 3, "\u{a0}"),
            (false, 1, " "),
            (false, 1, "\u{a0}"),
        ] {
            let (mut harness, mut engine, epoch) = partial_replay(stock, letters).await;
            let snapshot = SurroundingTextSnapshot::new(" prefix\u{a0}".into(), 8, 8);
            assert!(!engine.exact_replay_contains_prior_snapshot(&snapshot));
            assert!(!engine.native_replay_processed(epoch, TARGET_PATH, true));
            engine.observe_external_surrounding_text_for_owned_erasure(Some(snapshot), true);
            assert!(
                engine.context_reset_rereceipt.is_some(),
                "delayed erased boundary must preserve inert replay lineage after {letters} letters"
            );
            assert!(!engine.context_reset_rereceipt.as_ref().unwrap().confirmed);
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            assert!(!engine.context_reset_rereceipt_manual_refresh_allowed());
            assert!(!engine.context_has_native_replay_reset_ack());
            assert!(!engine.context_word_is_known());
            no_legacy_text_output(&mut harness).await;

            for (offset, (key, code)) in [('и', 48), ('с', 46), (' ', 57)]
                .into_iter()
                .skip(letters - 1)
                .enumerate()
            {
                for state in [0, RELEASE_MASK] {
                    assert!(
                        !legacy_key(
                            &mut harness,
                            &mut engine,
                            28_020 + offset as u32 * 2 + u32::from(state != 0),
                            if key == ' ' {
                                KEY_SPACE
                            } else {
                                0x0100_0000 | key as u32
                            },
                            code,
                            state,
                        )
                        .await
                    );
                }
            }
            no_legacy_text_output(&mut harness).await;
            assert!(engine.native_replay_processed(epoch, TARGET_PATH, true));
            if letters == 3 {
                // In the iframe the next callback showed only the first
                // letter of the target even after every press had arrived.
                let known_after_space = engine.context_word_is_known();
                exact_replay_surrounding_receipt(&mut harness, &mut engine, " prefix ф").await;
                assert_eq!(engine.context_word_is_known(), known_after_space);
                assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
                assert!(!engine.context_reset_rereceipt_manual_refresh_allowed());
                assert!(!engine.context_has_native_replay_reset_ack());
            }
            text_free_owned_soft_reset(&mut harness, &mut engine, 28_030).await;
            exact_replay_surrounding_receipt(
                &mut harness,
                &mut engine,
                &format!(" prefix фис{closing}"),
            )
            .await;
            // The delayed erased boundary is inert. It cannot also normalize
            // the final result: only the exact planned ASCII closing Space may
            // confirm it; a changed full result must still discard provenance.
            assert_eq!(
                engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                closing == " ",
                "closing={closing:?}"
            );
            if closing != " " {
                assert!(engine.context_reset_rereceipt.is_none());
            }
            no_legacy_text_output(&mut harness).await;
        }
    }));
}

async fn reject_unproved_erasure(variants: &[(bool, usize)]) {
    for case in [
        "foreign-client",
        "gnome",
        "letter",
        "count",
        "tab",
        "cursor",
        "selection",
        "shared",
        "expired",
        "capability",
    ] {
        for &(stock, letters) in variants {
            let (mut harness, mut engine, _) = partial_replay(stock, letters).await;
            let mut snapshot = SurroundingTextSnapshot::new(" prefix\u{a0}".into(), 8, 8);
            let mut current_firefox = true;
            match case {
                "foreign-client" => current_firefox = false,
                "gnome" => engine.config.layout_backend = "gnome".into(),
                "letter" => snapshot.text = " prefiy\u{a0}".into(),
                "count" => {
                    snapshot = SurroundingTextSnapshot::new(" prefix\u{a0}\u{a0}".into(), 9, 9)
                }
                "tab" => snapshot.text = " prefix\t".into(),
                "cursor" => {
                    snapshot.cursor_pos = 6;
                    snapshot.anchor_pos = 6;
                }
                "selection" => snapshot.anchor_pos = 0,
                "shared" => engine.shared.lock().unwrap().autocorrect_suppression = None,
                "expired" => {
                    let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
                        engine.committed_tail.autocorrect_suppression.as_mut()
                    else {
                        panic!("scope")
                    };
                    let deadline = Instant::now() - Duration::from_secs(1);
                    if stock {
                        let progress = engine
                            .client_context
                            .native_replay_progress
                            .as_mut()
                            .unwrap();
                        assert_eq!(&progress.scope, &*scope);
                        progress.scope.expires_at = deadline;
                    }
                    scope.expires_at = deadline;
                    let expired = scope.clone();
                    engine.shared.lock().unwrap().autocorrect_suppression = Some(
                        crate::protocol::AutocorrectSuppression::ExactReplay(expired),
                    );
                }
                "capability" if stock => engine.client_context.native_replay_progress = None,
                "capability" => engine.client_context.exact_surrounding_refresh_available = false,
                _ => unreachable!(),
            }
            engine.observe_external_surrounding_text_for_owned_erasure(
                Some(snapshot),
                current_firefox,
            );
            assert!(
                !engine.context_reset_rereceipt_exact_manual_handoff_allowed(),
                "{case}"
            );
            assert!(engine.context_reset_rereceipt.is_none(), "{case}");
            assert!(!engine.context_word_is_known(), "{case}");
            no_legacy_text_output(&mut harness).await;
        }
    }
}

#[test]
fn kde_firefox_erased_boundary_rejects_foreign_or_unproved_observations() {
    zbus::block_on(bounded(async {
        reject_unproved_erasure(&[(false, 1), (true, 1)]).await;
        let (mut harness, mut engine) =
            armed_exact_replay("prefix abc ", "abc ", true, false).await;
        engine.config.layout_backend = "kde".into();
        engine.client_context.exact_surrounding_refresh_available = true;
        assert!(
            !engine.kde_firefox_native_erased_boundary_echo(&SurroundingTextSnapshot::new(
                " prefix\u{a0}".into(),
                8,
                8
            )),
            "unobserved future erasure cannot retain lineage"
        );
        no_legacy_text_output(&mut harness).await;
    }));
    // Keep the original deadline for the original cases. The new
    // last-letter sequence uses its own bounded set of connections.
    zbus::block_on(bounded(reject_unproved_erasure(&[(true, 3)])));
}
