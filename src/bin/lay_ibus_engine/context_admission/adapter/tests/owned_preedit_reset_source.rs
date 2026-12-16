//! Retiring owned preedit may admit a new manual read, never the old word.
use super::*;
use crate::window_interaction::IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH;

async fn owned_preedit(harness: &mut Harness, serial: &mut u32, hints: u32) -> LayIbusEngine {
    owned_preedit_in_mode(harness, serial, hints, false).await
}

async fn owned_preedit_in_mode(
    harness: &mut Harness,
    serial: &mut u32,
    hints: u32,
    exact_refresh: bool,
) -> LayIbusEngine {
    let mut engine = td159_fresh_focus_source(harness).await;
    // Metadata belongs to the field before input. A privacy-mode transition
    // after typing must instead retire the source and is tested below.
    engine.set_content_type_state(0, hints);
    if exact_refresh {
        engine.set_client_capabilities(41 | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH);
    }
    if hints != 0 || exact_refresh {
        exact_surrounding_receipt(harness, &mut engine, "prefix ").await;
    } else {
        // Stock owned mode begins before its first actual client snapshot.
        engine.config.nanda_precognition = true;
    }
    let mut commits = 0;
    for (ch, code) in [('a', 30), ('b', 48)] {
        assert!(legacy_key(harness, &mut engine, *serial, ch as u32, code, 0).await);
        *serial += 1;
        let effects = drain_output_to_proof(harness).await;
        engine.config.nanda_precognition = false;
        if harness
            .peer
            .detached_callback_reply_serials
            .contains(&(*serial - 1))
        {
            consume_detached_callback_reply(&mut harness.peer, *serial - 1).await;
        }
        assert!(!effects
            .iter()
            .any(|effect| effect == "DeleteSurroundingText"));
        commits += effects
            .iter()
            .filter(|effect| *effect == "CommitText")
            .count();
        assert!(legacy_key(harness, &mut engine, *serial, ch as u32, code, RELEASE_MASK,).await);
        *serial += 1;
        drain_output_to_proof(harness).await;
        if harness
            .peer
            .detached_callback_reply_serials
            .contains(&(*serial - 1))
        {
            consume_detached_callback_reply(&mut harness.peer, *serial - 1).await;
        }
    }
    if hints == 0 {
        exact_surrounding_receipt(harness, &mut engine, "prefix ").await;
        assert_eq!(commits, 0);
        assert!(engine.composition.legacy_word_preedit_active);
        assert_eq!(engine.composition.buffer, "ab");
    } else {
        // Private input uses the existing committed route, so it cannot
        // supply the owned-preedit prerequisite for the new admission.
        assert_eq!(commits, 2);
        assert!(!engine.composition.legacy_word_preedit_active);
        assert!(engine.composition.buffer.is_empty());
    }
    assert!(!engine.can_acquire_fresh_exact_manual_source());
    engine
}

#[test]
fn td159_owned_preedit_reset_admits_only_new_current_manual_source() {
    zbus::block_on(bounded(async {
        for repeat_reset in [false, true] {
            {
                let hints = 0;
                let mut harness = cycle09_harness().await;
                let mut serial = 9100;
                let mut engine = owned_preedit(&mut harness, &mut serial, hints).await;
                let source_token = engine.context_token.clone();
                firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
                if repeat_reset {
                    firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
                }
                assert!(engine.composition.buffer.is_empty());
                assert!(!engine.composition.legacy_word_preedit_active);
                assert!(engine.committed_tail.buffer.is_empty());
                assert!(!engine.can_acquire_fresh_exact_manual_source());
                assert!(!engine.exact_snapshot_manual_source_is_current());
                assert!(!engine.context_word_is_known());

                // This is a new actual field observation, deliberately different
                // from both the old preedit and its observed committed prefix.
                exact_surrounding_receipt(&mut harness, &mut engine, "πrefix uvwxyz").await;
                assert!(
                    engine.can_acquire_fresh_exact_manual_source(),
                    "authenticated owned-preedit retirement must permit a new current-field manual read: repeat={repeat_reset}, hints={hints}, source={source_token:?}, current={:?}, live={:?}, fresh={}, snapshot={:?}",
                    engine.context_token,
                    engine.live_context_token(),
                    harness.adapter.shared.reducer.lock().unwrap().fresh_manual_source_available,
                    engine.client_context.surrounding_text_snapshot,
                );
                let (engine, result, _) =
                    cycle09_manual_toggle_with_effects(&mut harness, engine).await;
                assert_eq!(result, Ok((3, false)));
                assert_eq!(engine.committed_tail.buffer, "uvwxyz");
                assert!(engine.exact_snapshot_manual_source_is_current());
                assert!(!engine.context_word_is_known());
                assert!(!engine.context_allows_manual_toggle());
                assert_eq!(
                    engine
                        .context_word_scope
                        .as_ref()
                        .unwrap()
                        .lineage()
                        .observed_suffix_chars,
                    0,
                );
            }
        }
    }));
}

#[test]
fn td159_owned_preedit_reset_rejects_unconfirmed_or_unsafe_source() {
    zbus::block_on(bounded(async {
        for gap in [
            "unobserved_reset",
            "selection",
            "interior",
            "sensitive",
            "revoked",
            "privacy_change",
            "private_before_input",
        ] {
            let mut harness = cycle09_harness().await;
            let mut serial = 9200;
            let hints = if gap == "private_before_input" {
                2048
            } else {
                0
            };
            let mut engine = owned_preedit(&mut harness, &mut serial, hints).await;
            if gap == "privacy_change" {
                engine.set_content_type_state(0, 2048);
            }
            if gap == "unobserved_reset" {
                engine.reset_for_ibus_soft_reset();
            } else {
                firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
            }
            if gap == "sensitive" {
                engine.set_content_type_state(8, 0);
            }
            if gap == "revoked" {
                assert!(harness
                    .adapter
                    .revoke_current_owner(engine.context_owner.as_ref().unwrap()));
            }
            let (cursor, anchor) = match gap {
                "selection" => (6, 0),
                "interior" => (3, 3),
                _ => (6, 6),
            };
            cycle09_surrounding_receipt(&mut harness, &mut engine, "uvwxyz", cursor, anchor).await;
            assert!(!engine.can_acquire_fresh_exact_manual_source(), "{gap}");
            let (engine, result, _) =
                cycle09_manual_toggle_with_effects(&mut harness, engine).await;
            assert!(matches!(result, Ok((0, _)) | Err(_)), "{gap}: {result:?}");
            assert!(!engine.exact_snapshot_manual_source_is_current(), "{gap}");
            assert!(!engine.context_word_is_known(), "{gap}");
        }
    }));
}

#[test]
fn td159_owned_preedit_reset_after_surrounding_requests_new_same_gesture_read() {
    zbus::block_on(bounded(async {
        let mut harness = cycle09_harness().await;
        let mut serial = 9300;
        // This contract requires ownership to survive a matching snapshot.
        // Declare the explicit exact-refresh mode before its first key. Stock
        // delayed projections now finish literal input (covered separately).
        let mut engine = owned_preedit_in_mode(&mut harness, &mut serial, 0, true).await;
        // Actual Qt ordering: the last snapshot is delivered between two
        // Reset callbacks, so the second Reset retires it before the gesture.
        exact_surrounding_receipt(&mut harness, &mut engine, "prefix ab").await;
        firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
        exact_surrounding_receipt(&mut harness, &mut engine, "").await;
        exact_surrounding_receipt(&mut harness, &mut engine, "uvwxyz").await;
        firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
        assert!(engine.client_context.surrounding_text_snapshot.is_none());
        assert!(engine.composition.buffer.is_empty());
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(!engine.can_acquire_fresh_exact_manual_source());
        let fresh = harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .fresh_manual_source_available;
        let (mut engine, result, effects) =
            cycle09_manual_toggle_with_effects(&mut harness, engine).await;
        assert_eq!(
            result,
            Ok(lay::manual_toggle::ImeManualToggleOutcome::AwaitingExactSnapshot.as_v3()),
            "final Reset must allow one new actual read for the same gesture, never the retired snapshot; fresh={fresh}",
        );
        assert_eq!(
            effects
                .iter()
                .filter(|message| message
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "RequireSurroundingText"))
                .count(),
            1,
        );
        assert!(engine.layout_gesture.pending_manual_toggle);
        assert!(engine.layout_gesture.pending_manual_refresh_at.is_some());
        assert!(!engine.context_word_is_known());
        assert!(!engine.exact_snapshot_manual_source_is_current());

        let (next, result, effects) =
            cycle09_manual_toggle_with_effects(&mut harness, engine).await;
        engine = next;
        assert_eq!(
            result,
            Ok(lay::manual_toggle::ImeManualToggleOutcome::AwaitingExactSnapshot.as_v3())
        );
        assert!(!effects.iter().any(|message| message
            .header()
            .member()
            .is_some_and(|member| member.as_str() == "RequireSurroundingText")));

        // The read response is for a deliberately different current word.
        // The callback must remain read-only; the same daemon gesture owns
        // the existing exact-tail handoff.
        exact_surrounding_receipt(&mut harness, &mut engine, "πrefix qwerty").await;
        let (engine, result, _) = cycle09_manual_toggle_with_effects(&mut harness, engine).await;
        assert_eq!(
            result,
            Ok(lay::manual_toggle::ImeManualToggleOutcome::DelegateExactImeTail.as_v3())
        );
        assert_eq!(engine.committed_tail.buffer, "qwerty");
        assert!(engine.exact_snapshot_manual_source_is_current());
        assert!(!engine.context_word_is_known());
        assert!(!engine.layout_gesture.pending_manual_toggle);
        assert!(engine.layout_gesture.pending_manual_refresh_at.is_none());
    }));
}

#[test]
fn td159_owned_preedit_reset_new_read_cancels_without_text_authority() {
    zbus::block_on(bounded(async {
        for gap in [
            "selection",
            "interior",
            "sensitive",
            "revoked",
            "privacy_change",
            "capability_loss",
            "reset",
            "expired",
            "expired_rpc",
        ] {
            let mut harness = cycle09_harness().await;
            let mut serial = 9400;
            let mut engine = owned_preedit(&mut harness, &mut serial, 0).await;
            firefox_replay_reset(&mut harness, &mut engine, &mut serial).await;
            let (mut engine, result, _) =
                cycle09_manual_toggle_with_effects(&mut harness, engine).await;
            assert_eq!(
                result,
                Ok(lay::manual_toggle::ImeManualToggleOutcome::AwaitingExactSnapshot.as_v3()),
                "{gap}"
            );
            match gap {
                "sensitive" => engine.set_content_type_state(8, 0),
                "privacy_change" => engine.set_content_type_state(0, 2048),
                "capability_loss" => engine.set_client_capabilities(0),
                "revoked" => {
                    assert!(harness
                        .adapter
                        .revoke_current_owner(engine.context_owner.as_ref().unwrap()));
                }
                "reset" => firefox_replay_reset(&mut harness, &mut engine, &mut serial).await,
                "expired" | "expired_rpc" => {
                    engine.layout_gesture.pending_manual_refresh_at =
                        Some(Instant::now() - Duration::from_millis(701))
                }
                _ => {}
            }
            let (cursor, anchor) = match gap {
                "selection" => (6, 0),
                "interior" => (3, 3),
                _ => (6, 6),
            };
            if gap != "expired_rpc" {
                cycle09_surrounding_receipt(&mut harness, &mut engine, "qwerty", cursor, anchor)
                    .await;
            }
            let (mut engine, result, effects) =
                cycle09_manual_toggle_with_effects(&mut harness, engine).await;
            assert!(
                matches!(result, Ok((0 | 4, false)) | Err(_)),
                "{gap}: {result:?}"
            );
            assert!(
                !effects.iter().any(|message| message
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "RequireSurroundingText")),
                "{gap}: must not renew a cancelled gesture"
            );
            assert!(engine.committed_tail.buffer.is_empty(), "{gap}");
            assert!(!engine.exact_snapshot_manual_source_is_current(), "{gap}");
            assert!(!engine.context_word_is_known(), "{gap}");
            // A later poll is still the cancelled physical gesture. It must
            // neither reacquire text nor issue a second read request.
            let (next, result, effects) =
                cycle09_manual_toggle_with_effects(&mut harness, engine).await;
            engine = next;
            assert!(
                matches!(result, Ok((0 | 4, false)) | Err(_)),
                "{gap}: {result:?}"
            );
            assert!(
                !effects.iter().any(|message| message
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "RequireSurroundingText")),
                "{gap}: later poll must not renew a cancelled gesture"
            );
            assert!(engine.committed_tail.buffer.is_empty(), "{gap}");
        }
    }));
}

#[test]
fn owned_preedit_blur_preserves_received_focus_for_fresh_source_free_admission() {
    for reset_before_blur in [false, true] {
        check_owned_preedit_blur(reset_before_blur);
    }
}

fn check_owned_preedit_blur(reset_before_blur: bool) {
    zbus::block_on(bounded(async {
        let mut harness = cycle09_harness().await;
        let mut serial = 95_000;
        let mut engine = owned_preedit(&mut harness, &mut serial, 0).await;
        let old_token = engine.live_context_token().expect("owned source");
        let path = engine.path.clone();
        let reset = if reset_before_blur {
            let reset = observed_callback_without_reply(serial, &path, "Reset");
            send_manually_dispatched_callback(&mut harness.peer, &reset, &path, ENGINE_INTERFACE)
                .await;
            assert!(harness.observer.process_next().await.unwrap());
            consume_detached_callback_reply(&mut harness.peer, serial).await;
            serial += 1;
            Some(reset)
        } else {
            None
        };
        let blur = observed_callback_without_reply(serial, &path, "FocusOut");
        send_manually_dispatched_callback(&mut harness.peer, &blur, &path, ENGINE_INTERFACE).await;
        assert!(harness.observer.process_next().await.unwrap());
        consume_detached_callback_reply(&mut harness.peer, serial).await;
        serial += 1;
        let focus = observed_callback_without_reply(serial, &path, "FocusIn");
        send_manually_dispatched_callback(&mut harness.peer, &focus, &path, ENGINE_INTERFACE).await;
        assert!(harness.observer.process_next().await.unwrap());
        consume_detached_callback_reply(&mut harness.peer, serial).await;
        if let Some(reset) = reset {
            engine
                .reset(
                    reset.header(),
                    zbus::object_server::SignalEmitter::new(&harness.connection, path.clone())
                        .unwrap(),
                )
                .await
                .unwrap();
            cycle09_assert_no_local_text_effect(&mut harness).await;
            assert!(!harness.adapter.revalidate(&old_token));
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.context_handoff_sealed);
        }
        engine.focus_out(blur.header()).await;
        assert!(engine.composition.buffer.is_empty());
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(!harness.adapter.revalidate(&old_token));
        assert!(harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .bridge_admission_token()
            .is_none());
        let observed = harness
            .adapter
            .observe_callback(&focus.header(), Instant::now())
            .await;
        assert!(observed.is_ok(),
            "owned-preedit retirement must preserve received passive FocusIn metadata: {observed:?}");
        engine.focus_in_callback(focus.header()).await;
        let get = bounded(next_peer_message(&mut harness.peer)).await;
        assert_eq!(get.header().member().map(|m| m.as_str()), Some("Get"));
        harness
            .peer
            .connection
            .reply(
                &get.header(),
                &OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap()),
            )
            .await
            .unwrap();
        forward_marker_bounded(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        let outcome = harness
            .adapter
            .try_finish_activation_for(&engine_path(&path))
            .unwrap()
            .expect("actual fresh context/marker must admit a new empty owner");
        assert!(matches!(&outcome, ActivationOutcome::SourceFree(_)));
        assert!(engine.install_context_activation(outcome));
        let scope = engine.context_word_scope.as_ref().unwrap().lineage();
        assert_eq!(scope.completeness, WordCompleteness::UnknownStart);
        assert_eq!(scope.observed_suffix_chars, 0);
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(!harness.adapter.revalidate(&old_token));
        assert!(engine.committed_tail.pending_completion_learning.is_none());
        cycle09_assert_no_local_text_effect(&mut harness).await;
    }));
}

#[test]
fn owned_preedit_blur_cannot_recover_from_unobserved_or_superseded_focus() {
    for superseded in [false, true] {
        zbus::block_on(bounded(async {
            let mut harness = cycle09_harness().await;
            let mut serial = 96_000;
            let mut engine = owned_preedit(&mut harness, &mut serial, 0).await;
            let old_token = engine.live_context_token().unwrap();
            let path = engine.path.clone();
            let blur = observed_callback_without_reply(serial, &path, "FocusOut");
            if superseded {
                send_manually_dispatched_callback(
                    &mut harness.peer,
                    &blur,
                    &path,
                    ENGINE_INTERFACE,
                )
                .await;
                assert!(harness.observer.process_next().await.unwrap());
                consume_detached_callback_reply(&mut harness.peer, serial).await;
            }
            serial += 1;
            let focus = observed_callback_without_reply(serial, &path, "FocusIn");
            send_manually_dispatched_callback(&mut harness.peer, &focus, &path, ENGINE_INTERFACE)
                .await;
            assert!(harness.observer.process_next().await.unwrap());
            consume_detached_callback_reply(&mut harness.peer, serial).await;
            if superseded {
                let other = format!("{TARGET_PATH}_later_focus");
                let later = observed_callback_without_reply(serial + 1, &other, "FocusIn");
                send_manually_dispatched_callback(
                    &mut harness.peer,
                    &later,
                    &other,
                    ENGINE_INTERFACE,
                )
                .await;
                assert!(harness.observer.process_next().await.unwrap());
                consume_detached_callback_reply(&mut harness.peer, serial + 1).await;
            }
            engine.focus_out(blur.header()).await;
            assert!(!harness.adapter.revalidate(&old_token));
            if superseded {
                engine.focus_in_callback(focus.header()).await;
                assert!(harness
                    .adapter
                    .try_finish_activation_for(&engine_path(&path))
                    .unwrap()
                    .is_none());
                assert!(engine.live_context_token().is_none());
            } else {
                assert!(
                    harness
                        .adapter
                        .observe_callback(&focus.header(), Instant::now())
                        .await
                        .is_err(),
                    "unobserved blur retains generic strict stamp revocation"
                );
            }
            assert!(!engine.context_word_is_known());
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            cycle09_assert_no_local_text_effect(&mut harness).await;
        }));
    }
}

#[test]
fn authenticated_revocation_disable_retains_received_focus() {
    zbus::block_on(bounded(authenticated_revocation_retains_received_focus(
        false,
    )));
}

#[test]
fn authenticated_revocation_repeat_blur_retains_received_focus() {
    zbus::block_on(bounded(authenticated_revocation_retains_received_focus(
        true,
    )));
}

async fn authenticated_revocation_retains_received_focus(repeat_blur: bool) {
    let mut harness = cycle09_harness().await;
    let mut serial = 96_000;
    let mut engine = owned_preedit(&mut harness, &mut serial, 0).await;
    let factory_mode = engine
        .client_context
        .factory_engine_profile
        .initial_layout_is_ru();
    engine.set_layout_is_ru(!factory_mode);
    let old_token = engine.live_context_token().expect("owned source");
    let path = engine.path.clone();
    if repeat_blur {
        let first = observed_callback_without_reply(serial, &path, "FocusOut");
        send_manually_dispatched_callback(&mut harness.peer, &first, &path, ENGINE_INTERFACE).await;
        assert!(harness.observer.process_next().await.unwrap());
        consume_detached_callback_reply(&mut harness.peer, serial).await;
        serial += 1;
    }
    let member = if repeat_blur { "FocusOut" } else { "Disable" };
    let retired = observed_callback_without_reply(serial, &path, member);
    send_manually_dispatched_callback(&mut harness.peer, &retired, &path, ENGINE_INTERFACE).await;
    assert!(harness.observer.process_next().await.unwrap());
    consume_detached_callback_reply(&mut harness.peer, serial).await;
    serial += 1;
    let stamp = harness
        .adapter
        .observe_callback(&retired.header(), Instant::now())
        .await
        .unwrap();
    assert!(harness.adapter.revocation_matches(&old_token.owner, &stamp));
    assert!(!harness.adapter.revalidate(&old_token));
    let focus = observed_callback_without_reply(serial, &path, "FocusIn");
    send_manually_dispatched_callback(&mut harness.peer, &focus, &path, ENGINE_INTERFACE).await;
    assert!(harness.observer.process_next().await.unwrap());
    consume_detached_callback_reply(&mut harness.peer, serial).await;
    let before = harness
        .adapter
        .observe_callback(&focus.header(), Instant::now())
        .await
        .unwrap();
    if repeat_blur {
        engine.focus_out(retired.header()).await;
    } else {
        engine.disable(retired.header()).await;
    }
    let after = harness
        .adapter
        .observe_callback(&focus.header(), Instant::now())
        .await;
    assert!(
        after.is_ok(),
        "authenticated {member} revocation erased already received successor FocusIn: {after:?}"
    );
    let after = after.unwrap();
    assert_eq!(before.position, after.position);
    assert_eq!(before.disposition, after.disposition);
    assert_eq!(engine.layout_gesture.layout_is_ru, factory_mode);
    assert!(!engine.context_handoff_sealed);
    assert!(engine.live_context_token().is_none());
    assert!(engine.committed_tail.buffer.is_empty());
    assert!(engine.committed_tail.pending_completion_learning.is_none());
    cycle09_assert_no_local_text_effect(&mut harness).await;
    engine.focus_in_callback(focus.header()).await;
    let get = bounded(next_peer_message(&mut harness.peer)).await;
    assert_eq!(get.header().member().map(|m| m.as_str()), Some("Get"));
    harness
        .peer
        .connection
        .reply(
            &get.header(),
            &OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap()),
        )
        .await
        .unwrap();
    forward_marker_bounded(&mut harness.peer).await;
    assert!(harness.observer.process_next().await.unwrap());
    let outcome = harness
        .adapter
        .try_finish_activation_for(&engine_path(&path))
        .unwrap()
        .expect("actual fresh context and marker");
    assert!(matches!(&outcome, ActivationOutcome::SourceFree(_)));
    assert!(engine.install_context_activation(outcome));
    let scope = engine.context_word_scope.as_ref().unwrap().lineage();
    assert_eq!(scope.completeness, WordCompleteness::UnknownStart);
    assert_eq!(scope.observed_suffix_chars, 0);
    assert!(!harness.adapter.revalidate(&old_token));
    assert!(engine.committed_tail.buffer.is_empty());
    cycle09_assert_no_local_text_effect(&mut harness).await;
}

#[test]
fn unobserved_revocation_cannot_retain_focus_or_recover_the_old_word() {
    for member in ["Disable", "FocusOut"] {
        zbus::block_on(bounded(async {
            let mut harness = cycle09_harness().await;
            let mut serial = 97_000;
            let mut engine = owned_preedit(&mut harness, &mut serial, 0).await;
            let old = engine.live_context_token().unwrap();
            let path = engine.path.clone();
            let focus = observed_callback_without_reply(serial, &path, "FocusIn");
            send_manually_dispatched_callback(&mut harness.peer, &focus, &path, ENGINE_INTERFACE)
                .await;
            assert!(harness.observer.process_next().await.unwrap());
            consume_detached_callback_reply(&mut harness.peer, serial).await;
            assert!(harness
                .adapter
                .observe_callback(&focus.header(), Instant::now())
                .await
                .is_ok());
            // A constructed header is deliberately never received. It cannot
            // authorize the narrow authenticated-retirement branch.
            let absent = observed_callback_without_reply(serial + 1, &path, member);
            if member == "Disable" {
                engine.disable(absent.header()).await;
            } else {
                engine.focus_out(absent.header()).await;
            }
            assert!(!harness.adapter.revalidate(&old));
            if let Some(current) = engine.live_context_token() {
                assert_ne!(current, old, "revocation must invalidate the old token");
            }
            let scope = engine.context_word_scope.as_ref().unwrap().lineage();
            assert_eq!(scope.completeness, WordCompleteness::UnknownStart);
            assert_eq!(scope.observed_suffix_chars, 0);
            assert!(!engine.can_acquire_fresh_exact_manual_source());
            assert!(!engine.context_word_is_known());
            assert!(!engine.context_handoff_sealed);
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            assert!(harness
                .adapter
                .observe_callback(&focus.header(), Instant::now())
                .await
                .is_err());
            cycle09_assert_no_local_text_effect(&mut harness).await;
        }));
    }
}

#[test]
fn authenticated_revocation_preserves_focused_context_without_new_focus_in() {
    for hints in [0, 1 << 7] {
        zbus::block_on(bounded(async {
            let mut harness = cycle09_harness().await;
            let mut serial = 99_000;
            let mut engine = owned_preedit(&mut harness, &mut serial, hints).await;
            let old = engine.live_context_token().expect("initial word token");
            let path = engine.path.clone();
            assert_eq!(
                engine.shared.lock().unwrap().active_path.as_deref(),
                Some(path.as_str())
            );
            let disable = observed_callback_without_reply(serial, &path, "Disable");
            send_manually_dispatched_callback(&mut harness.peer, &disable, &path, ENGINE_INTERFACE)
                .await;
            assert!(harness.observer.process_next().await.unwrap());
            consume_detached_callback_reply(&mut harness.peer, serial).await;
            engine.disable(disable.header()).await;
            assert_eq!(
                engine.shared.lock().unwrap().active_path.as_deref(),
                Some(path.as_str()),
                "word revocation must preserve its focused context"
            );
            assert_eq!(engine.context_owner.as_ref(), Some(&old.owner));
            assert!(!harness.adapter.revalidate(&old));
            assert!(!engine.context_word_is_known());
            assert!(!engine.context_handoff_sealed);
            assert!(engine.composition.buffer.is_empty());
            assert!(engine.committed_tail.pending_completion_learning.is_none());
            cycle09_assert_no_local_text_effect(&mut harness).await;
        }));
    }
}
