//! A delivered native replacement may still have a prior client text receipt.
use super::*;

#[test]
fn completed_native_closed_replay_survives_reset_after_partial_replacement() {
    for prefix in ["", "文 🌍 "] {
        for separator in [
            " ",
            "\u{a0}",
            "\u{a0}\u{a0}",
            " \u{a0}",
            "\u{a0} \u{a0} ",
            "\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}",
        ] {
            let count = separator.chars().count();
            let mut observed_boundaries = vec![
                " ".repeat(count),
                format!("{}\u{a0}", " ".repeat(count - 1)),
                separator.to_string(),
                (0..count)
                    .map(|index| if index % 2 == 0 { '\u{a0}' } else { ' ' })
                    .collect(),
            ];
            observed_boundaries.sort();
            observed_boundaries.dedup();
            for observed_separator in observed_boundaries {
                for adverse in [
                    "none",
                    "selection",
                    "foreign_prefix",
                    "extra_epoch",
                    "expired",
                    "scope_pair",
                    "scope_mismatch",
                    "scope_prefix",
                    "wrong_word",
                    "missing_boundary",
                    "extra_boundary",
                    "other_whitespace",
                    "interior_caret",
                    "incomplete",
                ] {
                    if adverse != "none" && observed_separator != separator {
                        continue;
                    }
                    zbus::block_on(bounded(async {
                        let capabilities =
                            41 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;
                        let mut harness = cycle09_harness().await;
                        let (mut target, path, mut serial) =
                            td121_inherited_first_closed_word_with_capabilities(
                                &mut harness,
                                prefix,
                                separator,
                                "",
                                Some(capabilities),
                            )
                            .await;
                        let boundary_count = separator.chars().count();
                        for _ in 0..3 + boundary_count {
                            for state in [0, RELEASE_MASK] {
                                assert!(
                                    !firefox_replay_callback(
                                        &mut harness,
                                        &mut target,
                                        &mut serial,
                                        (KEY_BACKSPACE, 14, state),
                                    )
                                    .await
                                );
                            }
                        }
                        let mut replacement_keys = vec![('ф', 30), ('и', 48), ('с', 46)];
                        replacement_keys.extend(std::iter::repeat_n((' ', 57), boundary_count));
                        let replacement_len = replacement_keys.len();
                        for (index, (ch, code)) in replacement_keys.into_iter().enumerate() {
                            if adverse == "incomplete" && index + 1 == replacement_len {
                                break;
                            }
                            let key = if ch == ' ' {
                                KEY_SPACE
                            } else {
                                0x0100_0000 | ch as u32
                            };
                            if index == 1 {
                                let mut received = Vec::new();
                                for state in [0, RELEASE_MASK] {
                                    received.push(
                                        firefox_receive_deferred_native_key(
                                            &mut harness,
                                            &target,
                                            &mut serial,
                                            (key, code, state),
                                        )
                                        .await,
                                    );
                                }
                                let reset = firefox_receive_deferred_reset(
                                    &mut harness,
                                    &target,
                                    &mut serial,
                                )
                                .await;
                                for message in &received {
                                    assert!(
                                        !firefox_dispatch_deferred_native_key(
                                            &mut harness,
                                            &mut target,
                                            message,
                                        )
                                        .await
                                    );
                                }
                                target
                                    .reset(
                                        reset.header(),
                                        zbus::object_server::SignalEmitter::new(
                                            &harness.connection,
                                            target.path.clone(),
                                        )
                                        .unwrap(),
                                    )
                                    .await
                                    .unwrap();
                                cycle09_assert_no_local_text_effect(&mut harness).await;
                                let old = format!("{prefix}a");
                                let chars = old.chars().count() as u32;
                                cycle09_surrounding_receipt(
                                    &mut harness,
                                    &mut target,
                                    &old,
                                    chars,
                                    chars,
                                )
                                .await;
                            } else {
                                for state in [0, RELEASE_MASK] {
                                    if index + 1 == replacement_len {
                                        firefox_completed_replay_space_callback(
                                            &mut harness,
                                            &mut target,
                                            &mut serial,
                                            state,
                                        )
                                        .await;
                                    } else {
                                        assert!(
                                            !firefox_replay_callback(
                                                &mut harness,
                                                &mut target,
                                                &mut serial,
                                                (key, code, state),
                                            )
                                            .await
                                        );
                                    }
                                }
                            }
                        }
                        assert_eq!(
                            target.committed_tail.buffer,
                            format!(
                                "фис{}",
                                " ".repeat(boundary_count - usize::from(adverse == "incomplete")),
                            ),
                        );
                        let completed_epoch = target.committed_tail.epoch;
                        if adverse == "extra_epoch" {
                            target.committed_tail.epoch += 1;
                        }
                        if adverse == "expired" {
                            let expired = Instant::now() - Duration::from_millis(1);
                            if let Some(AutocorrectSuppression::ExactReplay(scope)) =
                                target.committed_tail.autocorrect_suppression.as_mut()
                            {
                                scope.expires_at = expired;
                            }
                            if let Some(AutocorrectSuppression::ExactReplay(scope)) = target
                                .shared
                                .lock()
                                .unwrap()
                                .autocorrect_suppression
                                .as_mut()
                            {
                                scope.expires_at = expired;
                            }
                        }
                        if adverse == "scope_pair" {
                            target.shared.lock().unwrap().autocorrect_suppression = None;
                        }
                        if adverse == "scope_mismatch" {
                            if let Some(AutocorrectSuppression::ExactReplay(scope)) = target
                                .shared
                                .lock()
                                .unwrap()
                                .autocorrect_suppression
                                .as_mut()
                            {
                                scope.replacement.push(' ');
                            }
                        }
                        if adverse == "scope_prefix" {
                            if let Some(AutocorrectSuppression::ExactReplay(scope)) =
                                target.committed_tail.autocorrect_suppression.as_mut()
                            {
                                scope.unchanged_prefix.push(' ');
                            }
                            if let Some(AutocorrectSuppression::ExactReplay(scope)) = target
                                .shared
                                .lock()
                                .unwrap()
                                .autocorrect_suppression
                                .as_mut()
                            {
                                scope.unchanged_prefix.push(' ');
                            }
                        }
                        firefox_replay_reset(&mut harness, &mut target, &mut serial).await;
                        let partial = format!("{prefix}ф");
                        let chars = partial.chars().count() as u32;
                        cycle09_surrounding_receipt(
                            &mut harness,
                            &mut target,
                            &partial,
                            chars,
                            chars,
                        )
                        .await;
                        assert!(!target.context_reset_rereceipt_exact_manual_handoff_allowed());
                        assert!(!target.context_word_is_known());
                        firefox_replay_reset(&mut harness, &mut target, &mut serial).await;
                        let actual = match adverse {
                            "foreign_prefix" => format!("other {prefix}фис{observed_separator}"),
                            "wrong_word" => format!("{prefix}фир{observed_separator}"),
                            "missing_boundary" => format!(
                                "{prefix}фис{}",
                                observed_separator
                                    .chars()
                                    .take(boundary_count - 1)
                                    .collect::<String>(),
                            ),
                            "extra_boundary" => format!("{prefix}фис{observed_separator} "),
                            "other_whitespace" => format!(
                                "{prefix}фис\t{}",
                                observed_separator.chars().skip(1).collect::<String>(),
                            ),
                            _ => format!("{prefix}фис{observed_separator}"),
                        };
                        let chars = actual.chars().count() as u32;
                        let cursor = if adverse == "interior_caret" {
                            chars - 1
                        } else {
                            chars
                        };
                        let anchor = if adverse == "selection" { 0 } else { cursor };
                        cycle09_surrounding_receipt(
                            &mut harness,
                            &mut target,
                            &actual,
                            cursor,
                            anchor,
                        )
                        .await;
                        if adverse != "none" {
                            assert!(
                                !target.context_reset_rereceipt_exact_manual_handoff_allowed(),
                                "{adverse}"
                            );
                            let (_, disposition, effects) =
                                cycle09_manual_toggle_with_effects(&mut harness, target).await;
                            if matches!(
                                adverse,
                                "selection"
                                    | "foreign_prefix"
                                    | "extra_epoch"
                                    | "expired"
                                    | "scope_pair"
                            ) {
                                assert_eq!(disposition, Ok((0, false)), "{adverse}");
                            } else {
                                assert!(
                                    matches!(disposition, Ok((0 | 4, false))),
                                    "contradiction cannot edit or delegate: {adverse}: {disposition:?}",
                                );
                            }
                            assert!(
                                !effects.iter().any(|effect| {
                                    effect.header().member().is_some_and(|member| {
                                        matches!(
                                            member.as_str(),
                                            "CommitText" | "DeleteSurroundingText"
                                        )
                                    })
                                }),
                                "{adverse}"
                            );
                            return;
                        }
                        assert!(
                        target.context_reset_rereceipt_exact_manual_handoff_allowed(),
                        "complete replay needs its exact receipt: prefix={prefix:?}, source={separator:?}, observed={observed_separator:?}, boundaries={boundary_count}, adverse={adverse}, tail={:?}",
                        target.committed_tail.buffer,
                    );
                        assert_eq!(target.committed_tail.epoch, completed_epoch);
                        assert_eq!(
                            target.committed_tail.buffer,
                            format!("фис{observed_separator}")
                        );
                        {
                            let shared = target.shared.lock().unwrap();
                            assert_eq!(shared.handoff_tail_buffer, target.committed_tail.buffer);
                            assert_eq!(
                                shared.autocorrect_suppression,
                                target.committed_tail.autocorrect_suppression,
                            );
                            let Some(AutocorrectSuppression::ExactReplay(scope)) =
                                &target.committed_tail.autocorrect_suppression
                            else {
                                panic!("completed replay keeps its paired acknowledgement witness");
                            };
                            assert_eq!(scope.replacement, format!("фис{observed_separator}"));
                        }
                        let (target, disposition, effects) =
                            cycle09_manual_toggle_with_effects(&mut harness, target).await;
                        assert_eq!(disposition, Ok((3, false)));
                        assert!(!effects.iter().any(|effect| {
                            effect.header().member().is_some_and(|member| {
                                matches!(member.as_str(), "CommitText" | "DeleteSurroundingText")
                            })
                        }));
                        assert_eq!(target.committed_tail.epoch, completed_epoch.wrapping_add(1));
                        let (_, tail) = cycle09_visible_tail(&mut harness, target).await;
                        assert!(cycle09_tail_is_authoritative(
                            &tail,
                            &path,
                            true,
                            &format!("фис{observed_separator}"),
                        ));
                    }));
                }
            }
        }
    }
}

// Same source, same completed replay. Only the time of the first real
// client result differs. A late observation cannot revive an input lease.
async fn delayed_full_boundary(case: &str) {
    use crate::protocol::AutocorrectSuppression::ExactReplay;
    let mut h = cycle09_harness().await;
    let (mut e, path, mut serial) = td121_inherited_first_closed_word_with_capabilities(
        &mut h,
        "привет ",
        "\u{a0}",
        "",
        Some(41),
    )
    .await;
    e.config.layout_backend = "kde".into();
    let epoch = e.committed_tail.epoch;
    td121_deliver_inherited_closed_replay(&mut h, &mut e, &mut serial).await;
    assert!(e.native_replay_processed(epoch, &path, true));
    let Some(ExactReplay(scope)) = e.committed_tail.autocorrect_suppression.as_mut() else {
        panic!("no replay")
    };
    assert!(scope.source_token.is_some());
    let deadline = if case == "already_expired" {
        Instant::now() - Duration::from_secs(1)
    } else {
        Instant::now() + Duration::from_millis(70)
    };
    scope.expires_at = deadline;
    e.shared.lock().unwrap().autocorrect_suppression = Some(ExactReplay(scope.clone()));
    firefox_replay_reset(&mut h, &mut e, &mut serial).await;
    if case != "already_expired" {
        assert!(Instant::now() < deadline);
        assert!(e.context_reset_rereceipt.is_some());
        if case.starts_with("prior_") {
            let text = match case {
                "prior_target_reset" | "prior_erased_after_new" => "привет ф",
                "prior_prefix" => "привез abc",
                "prior_short" => "привет ab",
                _ if case.starts_with("prior_erased_") => "привет ab",
                _ => "привет abc",
            };
            let end = text.chars().count() as u32;
            let prior = crate::engine::SurroundingTextSnapshot::new(
                text.into(),
                end,
                if case == "prior_selection" { 0 } else { end },
            );
            e.observe_external_surrounding_text_for_owned_erasure(Some(prior.clone()), false);
            assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            if case == "prior_twice" {
                e.observe_external_surrounding_text_for_owned_erasure(Some(prior), false);
                assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            }
        }
        if case.starts_with("prior_erased_") {
            if matches!(
                case,
                "prior_erased_shrinks" | "prior_erased_stalls" | "prior_erased_after_new"
            ) {
                firefox_replay_reset(&mut h, &mut e, &mut serial).await;
                let text = if case == "prior_erased_shrinks" {
                    "привет a"
                } else {
                    "привет ab"
                };
                let end = text.chars().count() as u32;
                let next = crate::engine::SurroundingTextSnapshot::new(text.into(), end, end);
                e.observe_external_surrounding_text_for_owned_erasure(Some(next), true);
                assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            }
            // The old suffix is still visible after the *last* native key.
            // Firefox shrinks it once more before the complete field arrives.
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
            assert!(e.client_context.surrounding_text_snapshot.is_none());
            assert!(e.client_context.native_replay_progress.is_none());
            if matches!(case, "prior_erased_after_new" | "prior_erased_stalls") {
                assert!(e.context_reset_rereceipt.is_none(), "{case}");
                assert!(e.exact_replay_reset_provenance(true).is_none());
            } else {
                assert!(e
                    .context_reset_rereceipt
                    .as_ref()
                    .unwrap()
                    .delivered_space
                    .is_some());
                assert!(e.exact_replay_reset_provenance(true).is_some());
            }
            let mut short =
                crate::engine::SurroundingTextSnapshot::new("привет\u{a0}".into(), 7, 7);
            match case {
                "prior_erased_foreign" => short.text = "привез\u{a0}".into(),
                "prior_erased_selection" => short.anchor_pos = 0,
                "prior_erased_caret" => {
                    short.anchor_pos = 6;
                    short.cursor_pos = 6;
                }
                "prior_erased_lost" => e.shared.lock().unwrap().autocorrect_suppression = None,
                "prior_erased_focus" => {
                    let focus = method_message(
                        DISPATCH_SENDER,
                        serial,
                        &e.path,
                        ENGINE_INTERFACE,
                        "FocusInId",
                    );
                    send_manually_dispatched_callback(
                        &mut h.peer,
                        &focus,
                        &e.path,
                        ENGINE_INTERFACE,
                    )
                    .await;
                    assert!(h.observer.process_next().await.unwrap());
                    let config = e.config.clone();
                    e.focus_in_id(
                        focus.header(),
                        "/org/freedesktop/IBus/InputContext_928".into(),
                        "firefox".into(),
                    )
                    .await;
                    e.config = config;
                    e.set_client_capabilities(41);
                }
                _ => {}
            }
            if case == "prior_erased_reset" {
                assert_eq!(
                    e.kde_firefox_delayed_replacement_candidate(&short),
                    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
                        && std::env::var_os("XRDP_SESSION").is_some_and(|s| !s.is_empty())
                );
            }
            e.observe_external_surrounding_text_for_owned_erasure(
                Some(short.clone()),
                case != "prior_erased_other",
            );
            if case == "prior_erased_repeat" {
                e.observe_external_surrounding_text_for_owned_erasure(Some(short), true);
            } else if case.starts_with("prior_erased_regression") {
                assert!(e.context_reset_rereceipt.is_some());
                if matches!(
                    case,
                    "prior_erased_regression_reset" | "prior_erased_regression_full_reset"
                ) {
                    firefox_replay_reset(&mut h, &mut e, &mut serial).await;
                }
                let prior = crate::engine::SurroundingTextSnapshot::new("привет ab".into(), 9, 9);
                e.observe_external_surrounding_text_for_owned_erasure(
                    Some(prior),
                    case.ends_with("_reset"),
                );
                firefox_replay_reset(&mut h, &mut e, &mut serial).await;
                if !case.starts_with("prior_erased_regression_full") {
                    e.observe_external_surrounding_text_for_owned_erasure(Some(short), true);
                }
            }
            assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            assert!(!e.context_has_native_replay_reset_ack());
            assert_eq!(
                e.context_reset_rereceipt.is_some(),
                matches!(
                    case,
                    "prior_erased_reset" | "prior_erased_shrinks" | "prior_erased_advances"
                ),
                "{case}"
            );
        }
        if matches!(
            case,
            "prior_target_reset"
                | "prior_erased_reset"
                | "prior_erased_shrinks"
                | "prior_erased_advances"
        ) {
            let p = e
                .context_reset_rereceipt
                .as_ref()
                .expect("unconfirmed after prefix");
            let previous = p.delivered_space;
            let old_token = p.predecessor_token.clone();
            let revision = p.armed_revision;
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
            assert!(Instant::now() < deadline);
            assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            let next = e
                .context_reset_rereceipt
                .as_ref()
                .expect("same word after second reset");
            assert_eq!(next.predecessor_token, old_token);
            assert_eq!(next.armed_revision, revision);
            assert_eq!(
                previous.unwrap().original_revision.checked_add(1),
                Some(revision)
            );
            let delivery = next.delivered_space.unwrap();
            assert_eq!(delivery.original_revision, revision);
            assert_eq!(delivery.deadline, deadline);
        }
        if case == "prior_erased_advances" {
            let next = crate::engine::SurroundingTextSnapshot::new("привет ф".into(), 8, 8);
            e.observe_external_surrounding_text_for_owned_erasure(Some(next), true);
            assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
        }
        if case != "quick" {
            async_io::Timer::at(deadline + Duration::from_millis(1)).await;
        }
    }
    assert_eq!(
        e.native_replay_processed(epoch, &path, true),
        case == "quick"
    );
    assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    let mut actual = crate::engine::SurroundingTextSnapshot::new("привет фис\u{a0}".into(), 11, 11);
    match case {
        "foreign_prefix" => actual.text = "привез фис\u{a0}".into(),
        "selection" => actual.anchor_pos = 0,
        "caret" => {
            actual.cursor_pos -= 1;
            actual.anchor_pos -= 1;
        }
        "gnome" => e.config.layout_backend = "gnome".into(),
        "lost" | "lost_unverified_window" => {
            e.shared.lock().unwrap().autocorrect_suppression = None;
        }
        "foreign_sentinel" => {
            let other =
                crate::engine::SurroundingTextSnapshot::new("привез фис \u{200b}".into(), 11, 11);
            e.observe_external_surrounding_text_for_owned_erasure(Some(other), true);
            assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
        }
        "lost_local" => e.committed_tail.autocorrect_suppression = None,
        "different_source" => {
            if let Some(ExactReplay(scope)) = e.committed_tail.autocorrect_suppression.as_mut() {
                scope.source_token = None;
                e.shared.lock().unwrap().autocorrect_suppression = Some(ExactReplay(scope.clone()));
            }
        }
        "word" => actual.text = "привет фир\u{a0}".into(),
        _ => {}
    }
    e.observe_external_surrounding_text_for_owned_erasure(
        Some(actual),
        !matches!(case, "other_client" | "lost_unverified_window"),
    );
    assert_eq!(
        e.context_reset_rereceipt_exact_manual_handoff_allowed(),
        matches!(
            case,
            "quick"
                | "late"
                | "prior_delete"
                | "prior_target_reset"
                | "prior_erased_reset"
                | "prior_erased_shrinks"
                | "prior_erased_advances"
        ),
        "{case}"
    );
    if matches!(case, "late" | "prior_delete") {
        assert_eq!(e.committed_tail.buffer, "фис\u{a0}");
        assert!(!e.native_replay_processed(epoch, &path, true));
        assert!(!e.exact_manual_toggle_handoff_is_live());
    }
    cycle09_assert_no_local_text_effect(&mut h).await;
}

// TD-219. A stock rich field can coalesce the last deletes into one
// separator-only update just before the closing Space of a handed-off replay.
async fn inherited_erased_separator(case: &str) {
    use crate::engine::SurroundingTextSnapshot;
    let mut h = cycle09_harness().await;
    let (mut e, path, mut serial) = td121_inherited_first_closed_word_with_capabilities(
        &mut h,
        "привет ",
        "\u{a0}",
        "",
        Some(41),
    )
    .await;
    e.config.layout_backend = "kde".into();
    let epoch = e.committed_tail.epoch;
    for _ in 0..4 {
        for state in [0, RELEASE_MASK] {
            assert!(
                !firefox_replay_callback(&mut h, &mut e, &mut serial, (KEY_BACKSPACE, 14, state))
                    .await
            );
        }
    }
    for (ch, code, prior) in [('ф', 30, "привет ab"), ('и', 48, "привет a"), ('с', 46, "")]
    {
        for state in [0, RELEASE_MASK] {
            assert!(
                !firefox_replay_callback(
                    &mut h,
                    &mut e,
                    &mut serial,
                    (0x0100_0000 | ch as u32, code, state)
                )
                .await
            );
        }
        firefox_replay_reset(&mut h, &mut e, &mut serial).await;
        if !prior.is_empty() {
            let end = prior.chars().count() as u32;
            cycle09_surrounding_receipt(&mut h, &mut e, prior, end, end).await;
        }
    }
    assert_eq!(e.committed_tail.buffer, "фис");
    assert!(!e.native_replay_processed(epoch, &path, true));
    let inflight = e.exact_replay_reset_provenance(false).unwrap();
    assert!(e.exact_replay_reset_provenance(true).is_none());
    let mut short = SurroundingTextSnapshot::new("привет\u{a0}".into(), 7, 7);
    // Only the XRDP Firefox foreground observation is supplied by the
    // fixture. Derive the paired replay and its source via normal callbacks.
    assert!(e.client_context.native_replay_progress.is_some());
    match case {
        "foreign" => short.text = "привез\u{a0}".into(),
        "selection" => short.anchor_pos = 0,
        "lost" => e.shared.lock().unwrap().autocorrect_suppression = None,
        _ => {}
    }
    e.observe_external_surrounding_text_for_owned_erasure(Some(short), case != "other_client");
    assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    assert!(!e.context_reset_rereceipt_manual_refresh_allowed());
    assert!(!e.context_has_native_replay_reset_ack());
    assert!(!e.context_word_is_known());
    cycle09_assert_no_local_text_effect(&mut h).await;
    let retained = matches!(
        case,
        "same" | "early" | "changed" | "before_space" | "other_prefix" | "before_then_full"
    ) || case.starts_with("delayed_");
    // Spend the ordinary suffix candidate. Only the exact authenticated
    // replay can survive, and only until a new Reset after the final key.
    assert!(e.context_reset_rereceipt.is_none(), "{case}");
    assert_eq!(
        e.exact_replay_reset_provenance(false),
        retained.then_some(inflight),
        "{case}"
    );
    if !retained {
        return;
    }
    if matches!(case, "before_space" | "other_prefix" | "before_then_full") {
        let text = if case != "other_prefix" {
            "привет фис"
        } else {
            "привез фис"
        };
        cycle09_surrounding_receipt(&mut h, &mut e, text, 10, 10).await;
        assert!(!e.context_has_native_replay_reset_ack());
        assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    }
    if matches!(case, "early" | "other_prefix" | "before_space") {
        let early_authority = e.context_reset_rereceipt_exact_manual_handoff_allowed();
        let (_, disposition, effects) = cycle09_manual_toggle_with_effects(&mut h, e).await;
        assert!(
            matches!(disposition, Ok((0 | 4, false))),
            "{case} {disposition:?}"
        );
        assert!(!effects
            .iter()
            .any(
                |effect| effect.header().member().is_some_and(|member| matches!(
                    member.as_str(),
                    "CommitText" | "DeleteSurroundingText"
                ))
            ));
        assert!(!early_authority, "{case} {disposition:?}");
        return;
    }
    for state in [0, RELEASE_MASK] {
        firefox_completed_replay_space_callback(&mut h, &mut e, &mut serial, state).await;
    }
    assert!(e.native_replay_processed(epoch, &path, true));
    // Firefox reports the first replacement letter, then sends a new
    // Reset on time. Its next full field may arrive after expiry.
    let late = case.starts_with("delayed_");
    let deadline = Instant::now() + Duration::from_millis(95);
    if late {
        use crate::protocol::AutocorrectSuppression::ExactReplay;
        let Some(ExactReplay(scope)) = e.committed_tail.autocorrect_suppression.as_mut() else {
            panic!("no scope")
        };
        scope.expires_at = deadline;
        e.shared.lock().unwrap().autocorrect_suppression = Some(ExactReplay(scope.clone()));
    }
    firefox_replay_reset(&mut h, &mut e, &mut serial).await;
    assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    if late {
        assert_eq!(
            e.context_reset_rereceipt
                .as_ref()
                .unwrap()
                .delivered_space
                .unwrap()
                .deadline,
            deadline
        );
        e.observe_external_surrounding_text_for_owned_erasure(
            Some(SurroundingTextSnapshot::new("привет ф".into(), 8, 8)),
            true,
        );
        assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
        if case != "delayed_expired_reset" {
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
            assert_eq!(
                e.context_reset_rereceipt
                    .as_ref()
                    .unwrap()
                    .delivered_space
                    .unwrap()
                    .deadline,
                deadline
            );
        }
        assert!(Instant::now() < deadline);
        async_io::Timer::at(deadline + Duration::from_millis(1)).await;
        if case == "delayed_expired_reset" {
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
        }
        if case == "delayed_lost" {
            e.shared.lock().unwrap().autocorrect_suppression = None;
        }
        assert!(!e.native_replay_processed(epoch, &path, true));
        assert!(!e.context_reset_rereceipt_exact_manual_handoff_allowed());
    }
    let text = match case {
        "changed" => "привет фир\u{a0}",
        "delayed_foreign" => "привез фис\u{a0}",
        _ => "привет фис\u{a0}",
    };
    let anchor = if case == "delayed_selection" { 0 } else { 11 };
    e.observe_external_surrounding_text_for_owned_erasure(
        Some(SurroundingTextSnapshot::new(text.into(), 11, anchor)),
        case != "delayed_other_client",
    );
    let accepted = if late {
        matches!(case, "delayed_progress" | "delayed_spent")
    } else {
        case != "changed"
    };
    assert_eq!(
        e.context_reset_rereceipt_exact_manual_handoff_allowed(),
        accepted,
        "{case}"
    );
    if late {
        assert!(!e.native_replay_processed(epoch, &path, true));
        assert!(!e.exact_manual_toggle_handoff_is_live());
    }
    cycle09_assert_no_local_text_effect(&mut h).await;
    if late && accepted {
        use crate::protocol::AutocorrectSuppression::ExactReplay;
        for copy in [
            e.committed_tail.autocorrect_suppression.clone(),
            e.shared.lock().unwrap().autocorrect_suppression.clone(),
        ] {
            assert!(matches!(copy, Some(ExactReplay(scope)) if scope.source_token.is_none()));
        }
        if case == "delayed_spent" {
            firefox_replay_reset(&mut h, &mut e, &mut serial).await;
            e.observe_external_surrounding_text_for_owned_erasure(
                Some(SurroundingTextSnapshot::new(text.into(), 11, 11)),
                true,
            );
            assert!(!e.native_replay_processed(epoch, &path, true));
            assert!(e
                .context_reset_rereceipt
                .as_ref()
                .is_none_or(|pending| { pending.delivered_space.is_none() }));
            for copy in [
                e.committed_tail.autocorrect_suppression.clone(),
                e.shared.lock().unwrap().autocorrect_suppression.clone(),
            ] {
                assert!(!matches!(copy, Some(ExactReplay(scope)) if scope.source_token.is_some()));
            }
            cycle09_assert_no_local_text_effect(&mut h).await;
            return;
        }
    }
    if accepted {
        let (_, disposition, _) = cycle09_manual_toggle_with_effects(&mut h, e).await;
        assert_eq!(disposition, Ok((3, false)));
    }
}

#[test]
fn completed_native_replay_prior_receipt_refreshes_same_manual_gesture_without_edit() {
    for case in [
        "same",
        "other_prefix",
        "before_then_full",
        "delayed_progress",
        "delayed_spent",
        "delayed_other_client",
        "delayed_foreign",
        "delayed_lost",
        "delayed_selection",
        "delayed_expired_reset",
        "before_space",
        "early",
        "changed",
        "selection",
        "lost",
        "other_client",
        "foreign",
    ] {
        zbus::block_on(bounded(inherited_erased_separator(case)));
    }
    for case in [
        "quick",
        "late",
        "already_expired",
        "other_client",
        "gnome",
        "foreign_prefix",
        "selection",
        "caret",
        "word",
        "lost",
        "lost_local",
        "different_source",
        "foreign_sentinel",
        "lost_unverified_window",
        "prior_prefix",
        "prior_short",
        "prior_selection",
        "prior_twice",
        "prior_delete",
        "prior_target_reset",
        "prior_erased_reset",
        "prior_erased_foreign",
        "prior_erased_selection",
        "prior_erased_caret",
        "prior_erased_other",
        "prior_erased_lost",
        "prior_erased_focus",
        "prior_erased_repeat",
        "prior_erased_regression",
        "prior_erased_shrinks",
        "prior_erased_stalls",
        "prior_erased_advances",
        "prior_erased_regression_reset",
        "prior_erased_after_new",
        "prior_erased_regression_full",
        "prior_erased_regression_full_reset",
    ] {
        zbus::block_on(bounded(delayed_full_boundary(case)));
    }
    for capabilities in [
        41,
        41 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    ] {
        for prefix in ["", "文 🌍 "] {
            for separator in [" ", "\u{a0}"] {
                for stale_surface in ["original", "last_replacement"] {
                    zbus::block_on(bounded(async {
                        let mut harness = cycle09_harness().await;
                        let (mut target, path, mut serial) =
                            td121_inherited_first_closed_word_with_capabilities(
                                &mut harness,
                                prefix,
                                separator,
                                "",
                                Some(capabilities),
                            )
                            .await;
                        td121_deliver_inherited_closed_replay(
                            &mut harness,
                            &mut target,
                            &mut serial,
                        )
                        .await;
                        firefox_replay_reset(&mut harness, &mut target, &mut serial).await;
                        let old_surface = if stale_surface == "original" {
                            format!("{prefix}abc{separator}")
                        } else {
                            format!("{prefix}фис")
                        };
                        let chars = old_surface.chars().count() as u32;
                        cycle09_surrounding_receipt(
                            &mut harness,
                            &mut target,
                            &old_surface,
                            chars,
                            chars,
                        )
                        .await;
                        assert!(!target.context_reset_rereceipt_exact_manual_handoff_allowed());
                        assert!(!target.context_word_is_known());
                        assert!(!target.composition.preedit_visible);
                        assert_eq!(target.committed_tail.buffer, "фис ");
                        assert!(target
                            .completed_exact_replay_boundary_provenance()
                            .or_else(|| target.exact_replay_reset_provenance(true))
                            .is_some());
                        let epoch = target.committed_tail.epoch;
                        let (mut target, disposition, effects) =
                            cycle09_manual_toggle_with_effects(&mut harness, target).await;
                        assert_eq!(
                            disposition,
                            Ok(
                                lay::manual_toggle::ImeManualToggleOutcome::AwaitingExactSnapshot
                                    .as_v3()
                            ),
                            "same physical gesture must request a fresh receipt before editing",
                        );
                        assert_eq!(target.committed_tail.epoch, epoch);
                        assert_eq!(target.committed_tail.buffer, "фис ");
                        assert!(effects.iter().any(|effect| {
                            effect
                                .header()
                                .member()
                                .is_some_and(|m| m.as_str() == "RequireSurroundingText")
                        }));
                        assert!(!effects.iter().any(|effect| {
                            effect.header().member().is_some_and(|m| {
                                matches!(m.as_str(), "CommitText" | "DeleteSurroundingText")
                            })
                        }));
                        let actual = format!("{prefix}фис{separator}");
                        let chars = actual.chars().count() as u32;
                        cycle09_surrounding_receipt(
                            &mut harness,
                            &mut target,
                            &actual,
                            chars,
                            chars,
                        )
                        .await;
                        assert!(
                            target.context_reset_rereceipt_exact_manual_handoff_allowed()
                                || target.context_word_is_known()
                        );
                        let (target, disposition) =
                            cycle09_manual_toggle(&mut harness, target).await;
                        assert_eq!(disposition, Ok((3, false)));
                        let (_, tail) = cycle09_visible_tail(&mut harness, target).await;
                        assert!(cycle09_tail_is_authoritative(
                            &tail,
                            &path,
                            true,
                            &format!("фис{separator}"),
                        ));
                    }));
                }
            }
        }
    }
}

#[test]
fn completed_native_replay_refresh_refuses_incomplete_or_contradictory_provenance() {
    for capabilities in [
        41,
        41 | crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    ] {
        for adverse in [
            "unmatched_projection",
            "incomplete",
            "selection",
            "foreign_prefix",
            "extra_epoch",
            "expired",
            "atomic",
            "sealed",
            "no_surrounding",
        ] {
            zbus::block_on(bounded(async {
                let mut harness = cycle09_harness().await;
                let (mut target, _, mut serial) =
                    td121_inherited_first_closed_word_with_capabilities(
                        &mut harness,
                        "文 🌍 ",
                        " ",
                        "",
                        Some(capabilities),
                    )
                    .await;
                if adverse == "incomplete" {
                    for state in [0, RELEASE_MASK] {
                        assert!(
                            !firefox_replay_callback(
                                &mut harness,
                                &mut target,
                                &mut serial,
                                (KEY_BACKSPACE, 14, state)
                            )
                            .await
                        );
                    }
                    firefox_replay_reset(&mut harness, &mut target, &mut serial).await;
                } else if adverse == "unmatched_projection" {
                    td121_deliver_inherited_closed_replay(&mut harness, &mut target, &mut serial)
                        .await;
                } else {
                    td121_finish_inherited_closed_replay(&mut harness, &mut target, &mut serial)
                        .await;
                }
                let surface = if adverse == "foreign_prefix" {
                    "other abc "
                } else {
                    "文 🌍 abc "
                };
                let chars = surface.chars().count() as u32;
                cycle09_surrounding_receipt(
                    &mut harness,
                    &mut target,
                    surface,
                    chars,
                    if adverse == "selection" { 0 } else { chars },
                )
                .await;
                if adverse == "atomic" {
                    target.atomic.active = true;
                }
                if adverse == "sealed" {
                    target.context_handoff_sealed = true;
                }
                if adverse == "no_surrounding" {
                    target.client_context.surrounding_text_supported = false;
                }
                if adverse == "extra_epoch" {
                    target.committed_tail.epoch = target.committed_tail.epoch.wrapping_add(1);
                }
                if adverse == "expired" {
                    let expired = Instant::now() - Duration::from_millis(1);
                    if let Some(AutocorrectSuppression::ExactReplay(replay)) =
                        target.committed_tail.autocorrect_suppression.as_mut()
                    {
                        replay.expires_at = expired;
                    }
                    if let Some(AutocorrectSuppression::ExactReplay(replay)) = target
                        .shared
                        .lock()
                        .unwrap()
                        .autocorrect_suppression
                        .as_mut()
                    {
                        replay.expires_at = expired;
                    }
                }
                assert!(
                    !target.context_reset_rereceipt_manual_refresh_allowed(),
                    "{adverse}"
                );
                let epoch = target.committed_tail.epoch;
                let buffer = target.committed_tail.buffer.clone();
                let (target, outcome, effects) =
                    cycle09_manual_toggle_with_effects(&mut harness, target).await;
                assert_eq!(outcome, Ok((0, false)), "{adverse}");
                assert_eq!(target.committed_tail.epoch, epoch, "{adverse}");
                assert_eq!(target.committed_tail.buffer, buffer, "{adverse}");
                assert!(
                    !effects
                        .iter()
                        .any(|effect| effect.header().member().is_some_and(|m| matches!(
                            m.as_str(),
                            "CommitText" | "DeleteSurroundingText" | "RequireSurroundingText"
                        ))),
                    "{adverse}"
                );
            }));
        }
    }
}

#[test]
fn completed_native_replay_requested_read_rejects_invalid_or_late_response() {
    for prefix in ["", "文 🌍 "] {
        for adverse in [
            "partial",
            "selection",
            "foreign",
            "no_response",
            "late_valid",
            "expired_rpc",
            "privacy_change",
            "capability_loss",
        ] {
            zbus::block_on(bounded(async {
                let mut harness = cycle09_harness().await;
                let (mut target, _, mut serial) =
                    td121_inherited_first_closed_word_with_capabilities(
                        &mut harness,
                        prefix,
                        " ",
                        "",
                        Some(41),
                    )
                    .await;
                td121_deliver_inherited_closed_replay(&mut harness, &mut target, &mut serial).await;
                firefox_replay_reset(&mut harness, &mut target, &mut serial).await;
                let stale = format!("{prefix}фис");
                let chars = stale.chars().count() as u32;
                cycle09_surrounding_receipt(&mut harness, &mut target, &stale, chars, chars).await;
                let (mut target, disposition, effects) =
                    cycle09_manual_toggle_with_effects(&mut harness, target).await;
                assert_eq!(disposition, Ok((4, false)), "{adverse}");
                assert!(
                    effects.iter().any(|effect| effect
                        .header()
                        .member()
                        .is_some_and(|m| m.as_str() == "RequireSurroundingText")),
                    "{adverse}"
                );
                assert!(target.layout_gesture.pending_manual_refresh_at.is_some());
                match adverse {
                    "late_valid" | "expired_rpc" => {
                        target.layout_gesture.pending_manual_refresh_at =
                            Some(Instant::now() - Duration::from_millis(701))
                    }
                    "privacy_change" => target.set_content_type_state(0, 2048),
                    "capability_loss" => target.set_client_capabilities(0),
                    _ => {}
                }
                if !matches!(adverse, "no_response" | "expired_rpc") {
                    let actual = match adverse {
                        "partial" => format!("{prefix}ф"),
                        "foreign" => "other фис ".to_string(),
                        _ => format!("{prefix}фис "),
                    };
                    let chars = actual.chars().count() as u32;
                    cycle09_surrounding_receipt(
                        &mut harness,
                        &mut target,
                        &actual,
                        chars,
                        if adverse == "selection" { 0 } else { chars },
                    )
                    .await;
                }
                for _ in 0..2 {
                    let (next, disposition, effects) =
                        cycle09_manual_toggle_with_effects(&mut harness, target).await;
                    target = next;
                    assert!(
                        matches!(disposition, Ok((0 | 4, false)) | Err(_)),
                        "{adverse}: {disposition:?}"
                    );
                    assert!(
                        !effects
                            .iter()
                            .any(|effect| effect.header().member().is_some_and(|m| matches!(
                                m.as_str(),
                                "CommitText" | "DeleteSurroundingText" | "RequireSurroundingText"
                            ))),
                        "{adverse}"
                    );
                }
            }));
        }
    }
}
