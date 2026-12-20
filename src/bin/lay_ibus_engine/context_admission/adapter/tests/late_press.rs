use super::*;

async fn kde_legacy_engine(harness: &mut Harness) -> LayIbusEngine {
    let mut engine = known_engine(harness).await;
    engine.config.layout_backend = "kde".into();
    engine.config.auto_replace = false;
    engine.config.typing_assist = false;
    engine.config.nanda_precognition = false;
    engine
}

async fn queue_letter_press(harness: &mut Harness, letter: char, keycode: u32) -> Message {
    let key = legacy_key_message_at(92_801, TARGET_PATH, letter as u32, keycode, 0);
    send_manually_dispatched_callback(&mut harness.peer, &key, TARGET_PATH, ENGINE_INTERFACE).await;
    key
}

#[test]
fn td286_completed_late_letter_leaves_no_bridge_blocker() {
    for (letter, keycode) in [('a', 30), ('b', 48)] {
        zbus::block_on(bounded(async {
            let mut harness = cycle09_harness().await;
            let mut engine = kde_legacy_engine(&mut harness).await;
            assert!(legacy_key(&mut harness, &mut engine, 92_800, 'p' as u32, 25, 0).await);
            let (_, prefix_commits) = drain_output_to_text_proof(&mut harness).await;
            assert_eq!(prefix_commits, ["p"]);
            assert!(engine.context_word_is_known());
            let old_token = engine.live_context_token().unwrap();
            let before = engine.committed_tail.buffer.clone();

            // Hold the observer until the real callback times out and finishes.
            let key = queue_letter_press(&mut harness, letter, keycode).await;
            assert!(
                run_received_legacy_key(&harness, &mut engine, &key, letter as u32, keycode, 0)
                    .await
            );
            assert_eq!(engine.committed_tail.buffer, format!("{before}{letter}"));
            let (effects, commits) = drain_output_to_text_proof(&mut harness).await;
            assert_eq!(commits, [letter.to_string()]);
            assert!(!effects
                .iter()
                .any(|member| member == "DeleteSurroundingText"));
            let revoked = engine.live_context_token().unwrap();
            assert_eq!(revoked.lineage.completeness, WordCompleteness::UnknownStart);
            assert!(!engine.context_word_is_known());
            assert!(!harness.adapter.revalidate(&old_token));

            assert!(harness.observer.process_next().await.unwrap());
            let bridged = bridge_fence(&mut harness)
                .await
                .expect("a completed letter must leave the next authenticated bridge ready");
            assert_eq!(bridged, revoked);
            assert!(harness.adapter.revalidate_bridge(&bridged));
            assert!(harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .unsettled
                .is_empty());
            assert!(!engine.context_word_is_known());
            assert!(!engine.context_reset_rereceipt_exact_manual_handoff_allowed());
            cycle09_assert_no_local_text_effect(&mut harness).await;
        }));
    }
}

#[test]
fn td286_observer_first_letter_blocks_bridge_until_callback() {
    zbus::block_on(bounded(async {
        let mut harness = cycle09_harness().await;
        let mut engine = kde_legacy_engine(&mut harness).await;
        let key = queue_letter_press(&mut harness, 'a', 30).await;
        assert!(harness.observer.process_next().await.unwrap());
        assert!(matches!(
            bridge_fence(&mut harness).await,
            Err(AdapterError::Denied)
        ));

        assert!(run_received_legacy_key(&harness, &mut engine, &key, 'a' as u32, 30, 0).await);
        let (_, commits) = drain_output_to_text_proof(&mut harness).await;
        assert_eq!(commits, ["a"]);
        assert!(engine.context_word_is_known());
        assert_eq!(
            bridge_fence(&mut harness).await.unwrap(),
            engine.live_context_token().unwrap()
        );
    }));
}

#[test]
fn td286_same_header_with_different_letter_does_not_spend_completion() {
    zbus::block_on(bounded(async {
        let mut harness = cycle09_harness().await;
        let mut engine = kde_legacy_engine(&mut harness).await;
        // The dispatched callback and canonical ingress deliberately disagree on the body.
        let key = queue_letter_press(&mut harness, 'b', 30).await;
        assert!(run_received_legacy_key(&harness, &mut engine, &key, 'a' as u32, 30, 0).await);
        let (_, commits) = drain_output_to_text_proof(&mut harness).await;
        assert_eq!(commits, ["a"]);
        assert!(!engine.context_word_is_known());

        assert!(harness.observer.process_next().await.unwrap());
        assert!(matches!(
            bridge_fence(&mut harness).await,
            Err(AdapterError::Denied)
        ));
        assert!(!engine.context_word_is_known());
        cycle09_assert_no_local_text_effect(&mut harness).await;
    }));
}
