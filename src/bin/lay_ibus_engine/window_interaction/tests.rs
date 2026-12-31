#[cfg(test)]
mod selector {
    use crate::window_interaction::{
        TextTargetCapabilityFacts, TextTargetDecision, TextTargetDecisionReason,
        TextTargetEditRoute,
    };

    #[test]
    fn capability_contract_selects_one_delete_executor() {
        assert_eq!(
            TextTargetEditRoute::select(5, true, true),
            TextTargetEditRoute::ExactSurroundingText
        );
        assert_eq!(
            TextTargetEditRoute::select(5, false, true),
            TextTargetEditRoute::TerminalErase
        );
        assert_eq!(
            TextTargetEditRoute::select(5, false, false),
            TextTargetEditRoute::Unsupported
        );
        assert_eq!(
            TextTargetEditRoute::select(0, false, false),
            TextTargetEditRoute::CommitOnly
        );

        for (facts, route, reason) in [
            (
                TextTargetCapabilityFacts {
                    backspaces: 0,
                    surrounding_text_supported: false,
                    native_range_supported: false,
                    terminal_erase_supported: false,
                },
                TextTargetEditRoute::CommitOnly,
                TextTargetDecisionReason::AppendNeedsNoDelete,
            ),
            (
                TextTargetCapabilityFacts {
                    backspaces: 5,
                    surrounding_text_supported: true,
                    native_range_supported: false,
                    terminal_erase_supported: true,
                },
                TextTargetEditRoute::ExactSurroundingText,
                TextTargetDecisionReason::SurroundingTextDelete,
            ),
            (
                TextTargetCapabilityFacts {
                    backspaces: 5,
                    surrounding_text_supported: false,
                    native_range_supported: false,
                    terminal_erase_supported: true,
                },
                TextTargetEditRoute::TerminalErase,
                TextTargetDecisionReason::ProvenTerminalErase,
            ),
            (
                TextTargetCapabilityFacts {
                    backspaces: 5,
                    surrounding_text_supported: false,
                    native_range_supported: false,
                    terminal_erase_supported: false,
                },
                TextTargetEditRoute::Unsupported,
                TextTargetDecisionReason::MissingProvenDelete,
            ),
        ] {
            assert_eq!(
                TextTargetDecision::from_facts(facts),
                TextTargetDecision { route, reason }
            );
        }
    }
}

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lay::config::LayConfig;
use lay::text_edit::{VisibleTailSnapshot, VisibleTailSource};

use super::*;
use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
use crate::engine::LayIbusEngine;
use crate::output::{EngineOutput, TestEngineOutput};
use crate::state::CommittedTailReplaceRequest;

#[test]
fn kitty_focus_probe_requires_exact_window_identity() {
    use super::desktop::gnome::exact_kitty_window;

    assert!(exact_kitty_window(
        r#"{"appId":"kitty.desktop","windowId":"42","stableSequence":"7"}"#
    ));
    assert!(!exact_kitty_window(
        r#"{"appId":"google-chrome.desktop","windowId":"42","stableSequence":"7"}"#
    ));
    assert!(!exact_kitty_window(
        r#"{"appId":"kitty.desktop","windowId":"","stableSequence":"7"}"#
    ));
}

#[test]
fn kde_kitty_focus_probe_uses_canonical_window_and_exact_app_class() {
    use super::desktop::kde::exact_kde_terminal_window;
    let observation = crate::kde_focus::Observation {
        identity: "kde-window:bus:owner:1:12345678-1234-1234-1234-123456789abc".into(),
        info: r#"{"appId":"kitty","wmClass":"kitty"}"#.into(),
    };
    assert!(exact_kde_terminal_window(&observation));
    for (identity, info) in [
        ("", observation.info.as_str()),
        (
            observation.identity.as_str(),
            r#"{"appId":"kitty","wmClass":"other"}"#,
        ),
        (
            observation.identity.as_str(),
            r#"{"appId":"kitty-helper","wmClass":"kitty"}"#,
        ),
        (observation.identity.as_str(), "invalid json"),
    ] {
        assert!(!exact_kde_terminal_window(&crate::kde_focus::Observation {
            identity: identity.into(),
            info: info.into(),
        }));
    }
}

#[test]
fn kde_kitty_focus_probe_accepts_kwin_empty_desktop_file_with_exact_class() {
    use super::desktop::kde::exact_kde_terminal_window;
    // KWin reports an empty desktopFileName for an ordinary Kitty launch.
    // Its authenticated window UUID and resourceClass still identify the window.
    let identity = "kde-window:bus:owner:1:12345678-1234-1234-1234-123456789abc";
    for (window_identity, info, expected) in [
        (identity, r#"{"appId":"","wmClass":"kitty"}"#, true),
        (identity, r#"{"appId":"","wmClass":"other"}"#, false),
        (
            identity,
            r#"{"appId":"other.desktop","wmClass":"kitty"}"#,
            false,
        ),
        (identity, r#"{"wmClass":"kitty"}"#, false),
        ("", r#"{"appId":"","wmClass":"kitty"}"#, false),
    ] {
        assert_eq!(
            exact_kde_terminal_window(&crate::kde_focus::Observation {
                identity: window_identity.into(),
                info: info.into(),
            }),
            expected,
            "{info}"
        );
    }
}

#[test]
fn kitty_focus_probe_survives_activation_serial_but_not_focus_transfer() {
    let mut engine = engine();
    engine.set_client_capabilities(9);
    engine.client_context.cursor_cell_width = 8;
    engine.client_context.focus_receipt = Some("kitty-context".to_string());
    let before = engine.client_context.focus_serial;
    engine.client_context.terminal_focus_probe_serial = Some(before);
    engine.client_context.focus_serial = crate::engine::next_input_identity();
    assert!(engine.finish_terminal_focus_probe(Some("kitty-context"), true));
    assert_eq!(
        engine.client_context.terminal_focus_receipt.as_deref(),
        Some("kitty-context")
    );
    engine.client_context.focus_serial = crate::engine::next_input_identity();
    assert!(engine.has_proven_terminal_input());

    engine.client_context.focus_receipt = Some("other-context".to_string());
    assert!(!engine.has_proven_terminal_input());
    assert!(!engine.finish_terminal_focus_probe(Some("kitty-context"), true));
    assert!(!engine.has_proven_terminal_input());
}

#[test]
fn kde_terminal_probe_accepts_konsole_and_rejects_conflicting_identity() {
    use super::desktop::kde::exact_kde_terminal_window;
    for (identity, info, expected) in [
        (
            "kwin:current",
            r#"{"appId":"org.kde.konsole","wmClass":"konsole"}"#,
            true,
        ),
        ("kwin:current", r#"{"appId":"","wmClass":"konsole"}"#, true),
        (
            "",
            r#"{"appId":"org.kde.konsole","wmClass":"konsole"}"#,
            false,
        ),
        (
            "kwin:current",
            r#"{"appId":"org.kde.konsole","wmClass":"chrome"}"#,
            false,
        ),
        (
            "kwin:current",
            r#"{"appId":"chrome","wmClass":"konsole"}"#,
            false,
        ),
        (
            "kwin:current",
            r#"{"appId":"org.kde.konsole-helper","wmClass":"konsole"}"#,
            false,
        ),
    ] {
        assert_eq!(
            exact_kde_terminal_window(&crate::kde_focus::Observation {
                identity: identity.into(),
                info: info.into(),
            }),
            expected,
            "{info}"
        );
    }
}

#[test]
fn current_terminal_receipt_ignores_advertised_surrounding_but_keeps_exact_contract() {
    let mut engine = engine();
    engine.set_client_capabilities(41);
    engine.client_context.cursor_cell_width = 8;
    engine.client_context.focus_receipt = Some("konsole-field".into());
    assert!(!engine.has_proven_terminal_input());
    assert!(engine.finish_terminal_focus_probe(Some("konsole-field"), true));
    assert!(engine.has_proven_terminal_input());
    assert!(engine.client_context.surrounding_text_supported);
    assert!(engine.client_context.surrounding_text_snapshot.is_none());
    engine.client_context.exact_surrounding_refresh_available = true;
    assert!(!engine.has_proven_terminal_input());
    engine.client_context.exact_surrounding_refresh_available = false;
    engine.client_context.focus_receipt = Some("other-field".into());
    assert!(!engine.has_proven_terminal_input());
    assert!(!engine.finish_terminal_focus_probe(Some("konsole-field"), true));
}

#[test]
fn qualified_native_terminal_uses_existing_erase_executor_for_advertised_surrounding() {
    for (caps, legacy_transport) in [(9, false), (41, false), (9, true), (41, true)] {
        let mut engine = engine();
        engine.set_client_capabilities(caps);
        engine.client_context.cursor_cell_width = 8;
        engine.client_context.focus_receipt = Some("current-terminal-field".into());
        assert!(engine.finish_terminal_focus_probe(Some("current-terminal-field"), true));
        engine.committed_tail.buffer = "ghbdtn ".into();
        assert!(engine.uses_native_terminal_input());
        assert!(engine.context_word_is_known());
        assert_eq!(
            engine.text_target_edit_route(7),
            TextTargetEditRoute::TerminalErase,
            "a capability bit without an implemented snapshot must not shadow the proven native executor"
        );
        let authority = WindowInteraction::admit_manual_toggle(&engine);
        assert_eq!(authority, TextTargetAuthority::LocalTerminalErase);
        let mut output = TestEngineOutput {
            legacy_transport,
            ..Default::default()
        };
        let (target, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut engine,
            authority,
            &mut EngineOutput::test(&mut output),
        ))
        .unwrap();
        assert_eq!(target, Some(true));
        assert_eq!(receipt, ExecutionReceipt::LocalComplete);
        assert!(output.surrounding_deletes.is_empty());
        assert_eq!(output.committed_texts, ["\u{7f}".repeat(7) + "привет "]);
        assert_eq!(engine.committed_tail.buffer, "привет ");
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
        if caps == 41 {
            // Qt terminal queries describe the display line, not the PTY
            // editor. In the physical regression ImAnchorPosition is absent
            // and arrives as zero after the engine handoff.
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                    "привет ".into(),
                    7,
                    0,
                ))),
                Some(&mut EngineOutput::test(&mut output)),
            ))
            .unwrap();
        }
        let authority = WindowInteraction::admit_manual_toggle(&engine);
        let (target, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut engine,
            authority,
            &mut EngineOutput::test(&mut output),
        ))
        .unwrap();
        assert_eq!(target, Some(false), "caps={caps} legacy={legacy_transport} authority={authority:?} receipt={receipt:?} native={} known={}", engine.uses_native_terminal_input(), engine.context_word_is_known());
        assert_eq!(receipt, ExecutionReceipt::LocalComplete);
        assert_eq!(output.committed_texts[1], "\u{7f}".repeat(7) + "ghbdtn ");
        assert_eq!(engine.committed_tail.buffer, "ghbdtn ");
        assert!(output.surrounding_deletes.is_empty());
        assert!(engine
            .committed_tail
            .pending_visible_postcondition
            .is_none());
    }
}

#[test]
fn qualified_terminal_display_line_still_rejects_contradictory_text() {
    for legacy_transport in [false, true] {
        for anchor in [0, 7] {
            let mut engine = engine();
            engine.set_client_capabilities(41);
            engine.client_context.cursor_cell_width = 8;
            engine.client_context.focus_receipt = Some("terminal-field".into());
            assert!(engine.finish_terminal_focus_probe(Some("terminal-field"), true));
            engine.committed_tail.buffer = "ghbdtn ".into();
            engine.client_context.surrounding_text_snapshot =
                Some(SurroundingTextSnapshot::new("другое ".into(), 7, anchor));
            let mut output = TestEngineOutput {
                legacy_transport,
                ..Default::default()
            };
            let authority = WindowInteraction::admit_manual_toggle(&engine);
            assert_eq!(authority, TextTargetAuthority::LocalTerminalErase);
            let (target, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
                &mut engine,
                authority,
                &mut EngineOutput::test(&mut output),
            ))
            .unwrap();
            assert_eq!((target, receipt), (None, ExecutionReceipt::Rejected));
            assert!(output.committed_texts.is_empty());
            assert!(output.surrounding_deletes.is_empty());
            assert_eq!(engine.committed_tail.buffer, "ghbdtn ");
            assert!(engine
                .committed_tail
                .pending_visible_postcondition
                .is_none());
        }
    }
}

#[test]
fn terminal_display_metadata_cannot_reuse_revoked_executor_authority() {
    for invalidate in [
        "exact-contract",
        "other-field",
        "missing-probe",
        "no-cell",
        "atomic",
        "sensitive",
    ] {
        let mut engine = engine();
        engine.set_client_capabilities(41);
        engine.client_context.cursor_cell_width = 8;
        engine.client_context.focus_receipt = Some("terminal-field".into());
        assert!(engine.finish_terminal_focus_probe(Some("terminal-field"), true));
        engine.committed_tail.buffer = "ghbdtn ".into();
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ghbdtn ".into(), 7, 0));
        let authority = WindowInteraction::admit_manual_toggle(&engine);
        assert_eq!(authority, TextTargetAuthority::LocalTerminalErase);
        match invalidate {
            "exact-contract" => engine.client_context.exact_surrounding_refresh_available = true,
            "other-field" => engine.client_context.focus_receipt = Some("other-field".into()),
            "missing-probe" => engine.client_context.terminal_focus_receipt = None,
            "no-cell" => engine.client_context.cursor_cell_width = 0,
            "atomic" => engine.atomic.active = true,
            "sensitive" => engine.client_context.content_purpose = IBUS_INPUT_PURPOSE_PASSWORD,
            _ => unreachable!(),
        }
        let mut output = TestEngineOutput::default();
        let (target, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut engine,
            authority,
            &mut EngineOutput::test(&mut output),
        ))
        .unwrap();
        assert_eq!(
            (target, receipt),
            (None, ExecutionReceipt::Rejected),
            "{invalidate}"
        );
        assert!(output.committed_texts.is_empty(), "{invalidate}");
        assert!(output.surrounding_deletes.is_empty(), "{invalidate}");
        assert_eq!(engine.committed_tail.buffer, "ghbdtn ", "{invalidate}");
        if !matches!(invalidate, "atomic" | "sensitive") {
            // Even a caller entering the shared backend directly cannot
            // reinterpret an editable-document selection as a terminal line.
            assert!(engine
                .text_target_edit_route(7)
                .external_selection_is_editable());
            assert!(
                !zbus::block_on(engine.replace_committed_tail(
                    &mut EngineOutput::test(&mut output),
                    CommittedTailReplaceRequest::ime_manual_toggle(7, "привет ".into(), true),
                ))
                .unwrap(),
                "{invalidate}"
            );
            assert!(output.committed_texts.is_empty(), "{invalidate}");
            assert!(output.surrounding_deletes.is_empty(), "{invalidate}");
        }
    }
}

#[test]
fn native_terminal_executor_selection_keeps_exact_contract_and_field_identity() {
    for invalidate in [
        "exact-contract",
        "other-field",
        "missing-probe",
        "no-cell",
        "atomic",
    ] {
        let mut engine = engine();
        engine.set_client_capabilities(41);
        engine.client_context.cursor_cell_width = 8;
        engine.client_context.focus_receipt = Some("terminal-field".into());
        assert!(engine.finish_terminal_focus_probe(Some("terminal-field"), true));
        engine.committed_tail.buffer = "ghbdtn ".into();
        match invalidate {
            "exact-contract" => engine.client_context.exact_surrounding_refresh_available = true,
            "other-field" => engine.client_context.focus_receipt = Some("other-field".into()),
            "missing-probe" => engine.client_context.terminal_focus_receipt = None,
            "no-cell" => engine.client_context.cursor_cell_width = 0,
            "atomic" => engine.atomic.active = true,
            _ => unreachable!(),
        }
        assert!(!engine.uses_native_terminal_input(), "{invalidate}");
        assert_eq!(
            engine.text_target_edit_route(7),
            TextTargetEditRoute::ExactSurroundingText,
            "{invalidate}"
        );
        assert!(
            !engine.terminal_committed_tail_executor_available(),
            "{invalidate}"
        );
    }
}

fn callback_message(member: &str) -> zbus::Message {
    zbus::Message::method_call("/engine/window_interaction", member)
        .interface("org.freedesktop.IBus.Engine")
        .build(&())
        .unwrap()
}

struct AdmittedEngine {
    engine: LayIbusEngine,
    adapter: ContextAdmissionAdapter,
    _peer: zbus::Connection,
}

fn engine() -> LayIbusEngine {
    LayIbusEngine::new(
        "/engine/window-interaction".to_string(),
        Arc::new(Mutex::new(Default::default())),
        false,
        true,
        LayConfig::default(),
    )
}

fn admitted_engine() -> AdmittedEngine {
    let path = "/engine/window-interaction-admitted";
    let (adapter, grant, peer) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_window_interaction",
        WordCompleteness::KnownStart,
        17,
    );
    let mut engine = LayIbusEngine::new_from_component(
        path.to_string(),
        Arc::new(Mutex::new(Default::default())),
        Some(adapter.clone()),
        "lay-ime-us",
        true,
        LayConfig::default(),
    );
    assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
    AdmittedEngine {
        engine,
        adapter,
        _peer: peer,
    }
}

fn engine_with_inline_offer() -> (LayIbusEngine, ContextAdmissionAdapter) {
    let (adapter, _, connection) = ContextAdmissionAdapter::test_established(
        "/engine/inline",
        "/org/freedesktop/IBus/InputContext_inline",
        WordCompleteness::UnknownStart,
        17,
    );
    let mut engine = engine();
    assert!(engine.bind_focus_path());
    assert!(engine.bind_focus_receipt("/a".into(), "gtk3-im:test".into()));
    engine.shared.lock().unwrap().hint_view = Some(crate::hint_view::HintViewBus::new(connection));
    zbus::block_on(engine.publish_inline_hint("вет".into(), false))
        .unwrap()
        .unwrap();
    assert!(current_inline_text(&engine, "вет"));
    (engine, adapter)
}

fn current_inline_text(engine: &LayIbusEngine, text: &str) -> bool {
    let state = engine.shared.lock().unwrap();
    let snapshot = state.hint_view.as_ref().unwrap().snapshot();
    let view: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    view["text"] == text && (!text.is_empty() || view["rect"].is_null())
}

#[test]
fn departed_inline_offer_is_withdrawn_before_a_new_cursor() {
    let (mut engine, _adapter) = engine_with_inline_offer();
    let out = callback_message("FocusOut");
    let result = zbus::block_on(WindowInteraction::observe_lifecycle(
        &mut engine,
        WindowLifecycleEvent::FocusOut {
            header: &out.header(),
        },
        None,
    ));
    assert_eq!(result.unwrap(), LifecycleReceipt::FocusedOut);
    assert!(current_inline_text(&engine, ""));
    assert!(engine.bind_focus_receipt("/b".into(), "gtk3-im:test".into()));
    engine.bind_focus_path();
    engine.remember_hint_geometry(70, 50, 1, 16);
    zbus::block_on(engine.refresh_inline_hint_geometry()).unwrap();
    assert!(current_inline_text(&engine, ""));
}

#[test]
fn departed_inline_offer_survives_same_receipt_but_not_a_new_field() {
    let (mut engine, _adapter) = engine_with_inline_offer();
    for (field, expected) in [("/a", "вет"), ("/b", "")] {
        let focus = callback_message("FocusInId");
        zbus::block_on(WindowInteraction::observe_lifecycle(
            &mut engine,
            WindowLifecycleEvent::FocusInId {
                header: &focus.header(),
                object_path: field.into(),
                client: "gtk3-im:test".into(),
            },
            None,
        ))
        .unwrap();
        assert!(current_inline_text(&engine, expected));
    }
}

#[test]
fn departed_inline_offer_cannot_cancel_a_newer_offer_on_the_same_path() {
    let (engine, _adapter) = engine_with_inline_offer();
    let departing = engine.departing_inline_offer();
    assert!(departing.is_some());
    zbus::block_on(engine.publish_inline_hint("ерка".into(), false))
        .unwrap()
        .unwrap();
    zbus::block_on(engine.withdraw_departed_inline_offer(departing)).unwrap();
    assert!(current_inline_text(&engine, "ерка"));
}

#[test]
fn departed_inline_offer_keeps_another_engine_visible() {
    let (mut engine, _adapter) = engine_with_inline_offer();
    engine.path = "/engine/older".into();
    let out = callback_message("FocusOut");
    zbus::block_on(WindowInteraction::observe_lifecycle(
        &mut engine,
        WindowLifecycleEvent::FocusOut {
            header: &out.header(),
        },
        None,
    ))
    .unwrap();
    assert!(current_inline_text(&engine, "вет"));
}

#[test]
fn admitted_kitty_focus_probe_uses_live_field_without_legacy_focus_fallback() {
    let mut fixture = admitted_engine();
    let engine = &mut fixture.engine;
    engine.set_client_capabilities(9);
    engine.client_context.cursor_cell_width = 9;
    assert!(engine.client_context.focus_receipt.is_none());
    let receipt = engine.live_context_token().unwrap().exact_field_receipt();
    engine.client_context.terminal_focus_receipt = Some(receipt.clone());
    assert!(engine.has_proven_terminal_input());
    engine.client_context.terminal_focus_receipt = None;
    assert!(engine.finish_terminal_focus_probe(Some(&receipt), true));
    assert!(engine.has_proven_terminal_input());
    assert!(engine.client_context.focus_receipt.is_none());

    // A cached window classification cannot outlive admitted field authority,
    // nor fall back to a legacy receipt when that authority is unavailable.
    engine.context_token = None;
    engine.client_context.focus_receipt = Some("legacy-receipt".into());
    assert!(!engine.has_proven_terminal_input());
    assert!(!engine.finish_terminal_focus_probe(Some(&receipt), true));
}

fn exact_request(engine: &LayIbusEngine, before: &str, after: &str) -> CommittedTailReplaceRequest {
    CommittedTailReplaceRequest::ime_manual_toggle(
        before.chars().count() as u32,
        after.to_string(),
        true,
    )
    .with_expected_tail(VisibleTailSnapshot::new(
        VisibleTailSource::ImeCommittedTail,
        before,
        Some(engine.path.clone()),
        engine.committed_tail.epoch,
    ))
}

#[test]
fn window_interaction_gui_uses_existing_later_postcondition_receipt() {
    fn observed(age_ms: u64, external: &str) -> OutcomeProof {
        let mut engine = engine();
        let focus = callback_message("FocusIn");
        assert_eq!(
            zbus::block_on(WindowInteraction::observe_lifecycle(
                &mut engine,
                WindowLifecycleEvent::FocusIn {
                    header: &focus.header(),
                },
                None,
            ))
            .unwrap(),
            LifecycleReceipt::Focused { changed: true }
        );
        assert_eq!(
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::Capabilities(IBUS_CAP_SURROUNDING_TEXT),
                None,
            ))
            .unwrap(),
            ObservationReceipt::Capabilities
        );
        let mut callback_output = TestEngineOutput::default();
        assert_eq!(
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::ContentType {
                    value: (0, 0),
                    header: None,
                },
                None,
            ))
            .unwrap(),
            ObservationReceipt::ContentType
        );
        engine.committed_tail.buffer = "ghbdtn".into();
        assert!(matches!(
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                    "ghbdtn".into(),
                    6,
                    6,
                ))),
                Some(&mut EngineOutput::test(&mut callback_output)),
            ))
            .unwrap(),
            ObservationReceipt::SurroundingText(OutcomeProof::Rejected)
        ));
        let authority = WindowInteraction::admit_replace(&engine, 6);
        assert_eq!(authority, TextTargetAuthority::LocalSurroundingDeleteCommit);
        let request = exact_request(&engine, "ghbdtn", "привет");
        let mut local_output = TestEngineOutput::default();
        assert_eq!(
            zbus::block_on(WindowInteraction::execute_local(
                &mut engine,
                authority,
                request,
                &mut EngineOutput::test(&mut local_output),
            ))
            .unwrap(),
            ExecutionReceipt::LocalComplete
        );
        assert_eq!(local_output.surrounding_deletes, [(-6, 6)]);
        assert_eq!(local_output.committed_texts, ["привет"]);
        engine
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .expect("local execution arms the existing postcondition")
            .dispatched_at = Instant::now() - Duration::from_millis(age_ms);

        let chars = external.chars().count() as u32;
        let receipt = zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                external.into(),
                chars,
                chars,
            ))),
            Some(&mut EngineOutput::test(&mut callback_output)),
        ))
        .unwrap();
        let ObservationReceipt::SurroundingText(outcome) = receipt else {
            panic!("later SetSurroundingText must return its existing outcome")
        };
        outcome
    }

    assert_eq!(
        observed(0, "привет"),
        OutcomeProof::ExistingPostconditionConfirmed
    );
    assert_eq!(
        observed(0, "старое"),
        OutcomeProof::ExistingPostconditionPending
    );
    assert_eq!(
        observed(501, "старое"),
        OutcomeProof::ExistingPostconditionMismatch
    );
}

#[test]
fn exact_intermediate_snapshot_requests_one_final_refresh_before_layout_sync() {
    let mut engine = engine();
    assert!(engine.bind_focus_path());
    engine.set_client_capabilities(
        IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    engine.committed_tail.buffer = "lay мир ".to_string();
    engine.publish_tail_handoff();
    engine.arm_exact_visible_postcondition_from_surrounding_dispatch(
        Instant::now(),
        None,
        Some("мир ".to_string()),
        SurroundingTextSnapshot::new("lay мир ".to_string(), 8, 8),
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for _ in 0..2 {
        assert_eq!(
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                    "lay ".to_string(),
                    4,
                    4,
                ))),
                Some(&mut EngineOutput::test(&mut output)),
            ))
            .unwrap(),
            ObservationReceipt::SurroundingText(OutcomeProof::ExistingPostconditionPending)
        );
        assert!(!engine.layout_gesture.layout_is_ru);
    }
    assert_eq!(
        output
            .effects
            .iter()
            .filter(|effect| **effect == "require-surrounding")
            .count(),
        1
    );
    assert_eq!(
        zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                "lay мир ".to_string(),
                8,
                8,
            ))),
            Some(&mut EngineOutput::test(&mut output)),
        ))
        .unwrap(),
        ObservationReceipt::SurroundingText(OutcomeProof::ExistingPostconditionConfirmed)
    );
    assert!(engine.layout_gesture.layout_is_ru);
}

#[test]
fn active_composition_stale_snapshot_requests_one_final_refresh_before_layout_sync() {
    let mut engine = engine();
    assert!(engine.bind_focus_path());
    engine.set_client_capabilities(
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    engine.committed_tail.buffer = "lay мир ".to_string();
    engine.publish_tail_handoff();
    engine.arm_active_composition_visible_postcondition_with_effects(
        Instant::now(),
        None,
        Some("мир ".to_string()),
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for _ in 0..2 {
        assert_eq!(
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                    "lay ".to_string(),
                    4,
                    4,
                ))),
                Some(&mut EngineOutput::test(&mut output)),
            ))
            .unwrap(),
            ObservationReceipt::SurroundingText(OutcomeProof::ExistingPostconditionPending)
        );
        assert!(!engine.layout_gesture.layout_is_ru);
    }
    assert_eq!(
        output
            .effects
            .iter()
            .filter(|effect| **effect == "require-surrounding")
            .count(),
        1
    );
    assert_eq!(
        zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                "lay мир ".to_string(),
                8,
                8,
            ))),
            Some(&mut EngineOutput::test(&mut output)),
        ))
        .unwrap(),
        ObservationReceipt::SurroundingText(OutcomeProof::ExistingPostconditionConfirmed)
    );
    assert!(engine.layout_gesture.layout_is_ru);
}

#[test]
fn window_interaction_exact_tail_is_delegation_without_client_receipt() {
    let mut engine = engine();
    engine.committed_tail.buffer = "ghbdtn".into();
    engine.set_client_capabilities(1 << 5);
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("ghbdtn".into(), 6, 6));
    let authority = WindowInteraction::admit_manual_toggle(&engine);
    assert_eq!(authority, TextTargetAuthority::DelegateExactImeTail);
    let mut output = TestEngineOutput::default();
    let (target_layout, execution) = zbus::block_on(WindowInteraction::execute_manual_toggle(
        &mut engine,
        authority,
        &mut EngineOutput::test(&mut output),
    ))
    .unwrap();
    assert_eq!(target_layout, None);
    assert_eq!(execution, ExecutionReceipt::DelegatedExactImeTail);
    assert!(output.effects.is_empty());
    assert!(engine.exact_manual_toggle_handoff_is_live());
    let shared = engine.shared.lock().unwrap();
    assert_eq!(
        shared.exact_manual_toggle_handoff_epoch,
        Some(engine.committed_tail.epoch)
    );
    assert_eq!(
        shared.exact_manual_toggle_handoff_path.as_deref(),
        Some(engine.path.as_str())
    );
    assert_eq!(shared.handoff_tail_buffer, "ghbdtn");
    drop(shared);
    assert!(engine
        .committed_tail
        .pending_visible_postcondition
        .is_none());
    assert_eq!(
        WindowInteraction::observe_existing_postcondition(&mut engine),
        OutcomeProof::Rejected
    );
}

#[test]
fn window_interaction_terminal_execution_stays_client_unverified() {
    let mut engine = engine();
    engine.committed_tail.buffer = "ghbdtn".into();
    engine.set_content_type_state(10, 0);
    engine.client_context.cursor_cell_width = 8;
    let authority = WindowInteraction::admit_manual_toggle(&engine);
    assert_eq!(authority, TextTargetAuthority::LocalTerminalErase);
    let mut test_output = TestEngineOutput::default();
    let (target_layout, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
        &mut engine,
        authority,
        &mut EngineOutput::test(&mut test_output),
    ))
    .expect("terminal local execution");
    assert_eq!(target_layout, Some(true));
    assert_eq!(receipt, ExecutionReceipt::LocalComplete);
    assert_eq!(test_output.surrounding_deletes, []);
    assert_eq!(
        test_output.committed_texts,
        ["\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}привет"]
    );
    assert_eq!(engine.committed_tail.buffer, "привет");
    assert!(engine.layout_gesture.layout_is_ru);
    assert!(engine
        .committed_tail
        .pending_visible_postcondition
        .is_none());
    assert_eq!(
        WindowInteraction::observe_existing_postcondition(&mut engine),
        OutcomeProof::Rejected
    );
}

#[test]
fn window_interaction_daemon_buffer_delegates_with_zero_local_effects() {
    let mut engine = engine();
    let authority = WindowInteraction::admit_manual_toggle(&engine);
    assert_eq!(authority, TextTargetAuthority::DelegateDaemonBuffer);
    let mut output = TestEngineOutput::default();
    let (target_layout, receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
        &mut engine,
        authority,
        &mut EngineOutput::test(&mut output),
    ))
    .unwrap();
    assert_eq!(target_layout, None);
    assert_eq!(receipt, ExecutionReceipt::DelegatedDaemonBuffer);
    assert!(output.effects.is_empty());
    assert!(matches!(
        engine.committed_tail.autocorrect_suppression,
        Some(crate::protocol::AutocorrectSuppression::LegacyReplayV1)
    ));
}

#[test]
fn window_interaction_sensitive_selection_and_stale_authority_refuse() {
    let mut sensitive = engine();
    sensitive.committed_tail.buffer = "secret".into();
    sensitive.composition.buffer = "draft".into();
    sensitive.set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    sensitive.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("secret".into(), 6, 6));
    sensitive.set_content_type_state(8, 0);
    let sensitive_authority = WindowInteraction::admit_replace(&sensitive, 6);
    assert_eq!(
        sensitive_authority,
        TextTargetAuthority::Reject(WindowRejectReason::SensitiveContent)
    );
    assert!(sensitive.committed_tail.buffer.is_empty());
    assert!(sensitive.composition.buffer.is_empty());
    assert!(sensitive.client_context.surrounding_text_snapshot.is_none());
    let mut sensitive_output = TestEngineOutput::default();
    assert_eq!(
        zbus::block_on(WindowInteraction::execute_local(
            &mut sensitive,
            sensitive_authority,
            CommittedTailReplaceRequest::ime_manual_toggle(6, "public".into(), true),
            &mut EngineOutput::test(&mut sensitive_output),
        ))
        .unwrap(),
        ExecutionReceipt::Rejected
    );
    assert!(sensitive_output.effects.is_empty());

    let mut selected = engine();
    selected.committed_tail.buffer = "abc".into();
    selected.set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    selected.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("abc".into(), 3, 0));
    let selection_authority = WindowInteraction::admit_replace(&selected, 3);
    assert_eq!(
        selection_authority,
        TextTargetAuthority::Reject(WindowRejectReason::SelectionPresent)
    );
    let mut selection_output = TestEngineOutput::default();
    let selection_request = exact_request(&selected, "abc", "фис");
    assert_eq!(
        zbus::block_on(WindowInteraction::execute_local(
            &mut selected,
            selection_authority,
            selection_request,
            &mut EngineOutput::test(&mut selection_output),
        ))
        .unwrap(),
        ExecutionReceipt::Rejected
    );
    assert!(selection_output.effects.is_empty());
    assert_eq!(selected.committed_tail.buffer, "abc");

    let mut stale = engine();
    stale.committed_tail.buffer = "abc".into();
    stale.set_client_capabilities(1 << 5);
    stale.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("abc".into(), 3, 3));
    let authority = WindowInteraction::admit_replace(&stale, 3);
    stale.set_client_capabilities(0);
    let request = exact_request(&stale, "abc", "фис");
    let mut test_output = TestEngineOutput::default();
    let receipt = zbus::block_on(WindowInteraction::execute_local(
        &mut stale,
        authority,
        request,
        &mut EngineOutput::test(&mut test_output),
    ))
    .expect("stale authority is a typed refusal");
    assert_eq!(receipt, ExecutionReceipt::Rejected);
    assert!(test_output.effects.is_empty());
}

#[test]
fn window_interaction_reset_rereceipt_uses_existing_one_shot_token() {
    zbus::block_on(crate::context_admission::assert_window_interaction_reset_rereceipt_contract());
}

#[test]
fn gnome_gtk_visible_word_needs_a_fresh_document_range() {
    let mut fixture = admitted_engine();
    let engine = &mut fixture.engine;
    engine.config.layout_backend = "gnome".into();
    engine.config.nanda_precognition = true;
    engine.set_client_capabilities(41);
    engine.client_context.surrounding_text_callback_observed = true;
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:example".into());
    let token = engine.live_context_token().unwrap();
    let mut engine = engine.begin_context_bridge_output(Some(&token));
    for (word, visible, hint) in [("пров", "пров", "ерить"), ("сло", "до сло", "во")]
    {
        engine.committed_tail.buffer = word.into();
        let pos = visible.chars().count() as u32;
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(visible.into(), pos, pos));
        assert!(engine.exact_gtk_manual_receipt());
        assert!(!engine.gtk_manual_surrounding_current());
        engine.composition.preedit_visible = true;
        engine.composition.preedit_suffix = hint.into();
        engine.composition.preedit_candidates = vec![hint.into()];
        assert!(
            engine.gtk_manual_surrounding_current(),
            "eligible to check the actual GTK range"
        );
        assert_eq!(
            WindowInteraction::admit_manual_toggle(&engine),
            TextTargetAuthority::DelegateExactImeTail
        );
        engine.client_context.gtk_word_range =
            Some(Box::new(super::NativeFieldIdentity::gtk_test_entry()));
        assert_eq!(
            WindowInteraction::admit_manual_toggle(&engine),
            TextTargetAuthority::LocalNativeRangeCommit
        );
        engine.composition.buffer = word.into();
        assert!(!engine.gtk_word_range_current());
        engine.composition.buffer.clear();
        engine.composition.preedit_visible = false;
        engine.composition.preedit_suffix.clear();
        engine.composition.preedit_candidates.clear();
        assert!(engine.gtk_word_range_current());
        engine.client_context.gtk_word_range = None;
        assert!(!engine.gtk_manual_surrounding_current());
        assert_eq!(
            WindowInteraction::admit_manual_toggle(&engine),
            TextTargetAuthority::DelegateExactImeTail
        );
        engine.composition.preedit_visible = true;
        engine.composition.preedit_suffix = hint.into();
        engine.composition.preedit_candidates = vec![hint.into()];
        for excluded in ["firefox", "firefox-bin", "soffice"] {
            engine.client_context.focus_receipt = Some(format!("/a\u{1f}gtk3-im:{excluded}"));
            assert!(!engine.gtk_manual_surrounding_current(), "{excluded}");
        }
        engine.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:example".into());
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(visible.into(), pos, pos - 1));
        assert!(!engine.gtk_manual_surrounding_current());
        engine.client_context.surrounding_text_snapshot = Some(SurroundingTextSnapshot::new(
            format!("{visible}{hint}"),
            pos,
            pos,
        ));
        assert!(!engine.gtk_manual_surrounding_current());
        engine.composition.preedit_visible = false;
        engine.composition.preedit_suffix.clear();
        engine.composition.preedit_candidates.clear();
    }
    engine.complete();
}

fn run_in_xrdp_entry_child() -> bool {
    // Desktop environment must not leak into unrelated client tests.
    if std::env::var_os("LAY_TEST_GTK_SELECTION_RESET").is_none() {
        let own = std::thread::current();
        let name = own.name().expect("named test");
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env("LAY_TEST_GTK_SELECTION_RESET", "1")
            .env("XDG_SESSION_TYPE", "x11")
            .env("XRDP_SESSION", "test")
            .output()
            .unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return false;
    }
    true
}

#[test]
fn xrdp_entry_gtk4_read_rejects_replaced_sources_before_pinning() {
    if !run_in_xrdp_entry_child() {
        return;
    }
    let mut fixture = admitted_engine();
    let engine = &mut fixture.engine;
    engine.config.layout_backend = "kde".into();
    engine.set_client_capabilities(41);
    engine.client_context.surrounding_text_callback_observed = true;
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk4-im:editor".into());
    engine.committed_tail.buffer = "слово".into();
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("слово".into(), 5, 5));
    let token = engine.live_context_token().unwrap();
    assert!(engine.prepare_gtk4_word_read(None).is_none());
    let read = engine.prepare_gtk4_word_read(Some(&token)).unwrap();
    assert!(read.is_current(engine, Some(&token)));
    assert!(!read.is_current(engine, None));
    macro_rules! rejects_after {
        ($slot:expr, $value:expr) => {{
            let mut other = $value;
            std::mem::swap(&mut $slot, &mut other);
            assert!(!read.is_current(engine, Some(&token)), stringify!($slot));
            std::mem::swap(&mut $slot, &mut other);
        }};
    }
    rejects_after!(engine.client_context.focus_serial, 55555);
    rejects_after!(engine.client_context.runtime_owner_lease_identity, 55555);
    rejects_after!(
        engine.client_context.surrounding_observation_revision,
        55555
    );
    rejects_after!(engine.layout_gesture.layout_generation, 55555);
    rejects_after!(engine.committed_tail.epoch, 55555);
    rejects_after!(
        engine.client_context.focus_receipt,
        Some("/b\u{1f}gtk4-im:editor".into())
    );
    rejects_after!(
        engine.client_context.surrounding_text_snapshot,
        Some(SurroundingTextSnapshot::new("слово".into(), 5, 1))
    );
    rejects_after!(engine.context_handoff_sealed, true);
    rejects_after!(engine.config.layout_backend, "gnome".into());
    rejects_after!(engine.composition.buffer, "п".into());
    for name in ["gtk3-im:editor", "QIBusInputContext"] {
        engine.client_context.focus_receipt = Some(format!("/a\u{1f}{name}"));
        assert!(engine.prepare_gtk4_word_read(Some(&token)).is_none());
    }
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk4-im:editor".into());
    assert!(read.is_current(engine, Some(&token)));
    fixture.adapter.test_inflight_selection_reset();
    assert!(!read.is_current(engine, Some(&token)));
    assert!(engine.client_context.gtk_word_range.is_none());
}

impl LayIbusEngine {
    pub(crate) fn check_gtk4_fresh_word_read(&mut self) {
        let engine = self;
        let token = engine.live_context_token().unwrap();
        assert!(engine.committed_tail.buffer.is_empty());
        assert!(engine.can_acquire_fresh_exact_manual_source());
        let read = engine
            .prepare_gtk4_word_read(Some(&token))
            .expect("before acquisition");
        assert!(read.is_current(engine, Some(&token)));
        assert!(engine.committed_tail.buffer.is_empty());
        engine.client_context.surrounding_observation_revision += 1;
        assert!(!read.is_current(engine, Some(&token)));
        let read = engine.prepare_gtk4_word_read(Some(&token)).unwrap();
        let mut engine = engine.begin_context_bridge_output(Some(&token));
        assert!(engine.acquire_fresh_exact_manual_source());
        assert_eq!(engine.committed_tail.buffer, "ghbdtn");
        assert!(!read.is_current(&engine, Some(&token)));
        assert!(engine.exact_gtk_manual_receipt());
        assert!(read.acquisition_matches(true));
        assert!(!read.acquisition_matches(false));
        assert!(read.can_pin(&engine));
        engine.client_context.surrounding_observation_revision += 1;
        assert!(!read.can_pin(&engine));
        engine.complete();
    }
}

#[test]
fn xrdp_entry_gtk4_selection_reset_accepts_only_the_new_unknown_scope() {
    if !run_in_xrdp_entry_child() {
        return;
    }
    for (client, pinned, twice, desktop, accepted) in [
        ("gtk4-im:editor", true, false, "kde", true),
        ("gtk4-im:editor", false, false, "kde", false),
        ("gtk4-im:editor", true, true, "kde", false),
        ("gtk4-im:editor", true, false, "gnome", false),
        ("gtk3-im:editor", true, false, "kde", false),
        ("QIBusInputContext", true, false, "kde", false),
    ] {
        let mut fixture = admitted_engine();
        let engine = &mut fixture.engine;
        engine.config.layout_backend = desktop.into();
        engine.set_client_capabilities(41);
        engine.client_context.focus_receipt = Some(format!("/a\u{1f}{client}"));
        engine.client_context.gtk_word_range =
            pinned.then(|| Box::new(super::NativeFieldIdentity::gtk_test_entry()));
        let before = engine.live_context_token().unwrap();
        let mut engine = engine.begin_context_bridge_output(Some(&before));
        fixture.adapter.test_inflight_selection_reset();
        let current = fixture.adapter.selection_result_context(&before).unwrap();
        assert_ne!(before, current);
        if twice {
            fixture.adapter.test_inflight_selection_reset();
        }
        engine.settle_gtk_selection_reset(current.clone());
        assert_eq!(
            engine.context_token.as_ref() == Some(&current),
            accepted,
            "{client} pinned {pinned} twice {twice} desktop {desktop}"
        );
        assert_eq!(
            engine.context_bridge_token.as_ref() == Some(&current),
            accepted
        );
        assert!(!fixture.adapter.revalidate_bridge(&before));
        assert!(!engine.context_word_is_known());
        if accepted {
            assert_eq!(
                engine
                    .context_word_scope
                    .as_ref()
                    .unwrap()
                    .lineage()
                    .completeness,
                WordCompleteness::UnknownStart
            );
            assert!(fixture.adapter.revalidate_bridge(&current));
        }
        engine.complete();
    }

    // The checked range is exactly one token at the end of the document.
    for (text, start, end, caret, anchor, tail, accepted) in [
        ("привет ghbrfpfk ", 7, 16, 16, 16, "ghbrfpfk ", true),
        ("слово ", 0, 6, 6, 6, "слово ", true),
        ("слово ", 0, 6, 6, 6, "буква ", false),
        ("слово ", 0, 6, 6, 3, "слово ", false),
        ("слово ", 1, 6, 6, 6, "лово ", false),
        ("слово ", 0, 6, 5, 5, "слово ", false),
        ("слово x", 0, 6, 6, 6, "слово ", false),
        ("слово  ", 0, 7, 7, 7, "слово  ", false),
        ("два слова ", 0, 10, 10, 10, "два слова ", false),
        ("слово", 0, 5, 5, 5, "слово", false),
        ("слово\u{a0}", 0, 6, 6, 6, "слово\u{a0}", false),
    ] {
        let snapshot = SurroundingTextSnapshot::new(text.into(), caret, anchor);
        assert_eq!(
            LayIbusEngine::closed_selection(&snapshot, (start, end), tail),
            accepted,
            "exact GTK selection {text:?} {start}..{end}"
        );
    }
    // TD-342. This is post-issuance settlement, not permission to select.
    for (client, pinned, twice, stale, tail, accepted) in [
        ("gtk3-im:editor", true, false, false, "ghbrfpfk ", true),
        ("gtk3-im:editor", true, false, false, "слово ", true),
        ("gtk3-im:editor", false, false, false, "слово ", false),
        ("gtk3-im:editor", true, true, false, "слово ", false),
        ("gtk3-im:editor", true, false, true, "слово ", false),
        ("gtk3-im:editor", true, false, false, "слово", false),
        ("gtk3-im:editor", true, false, false, "слово  ", false),
        ("gtk3-im:editor", true, false, false, "слово\u{a0}", false),
        ("gtk3-im:firefox", true, false, false, "слово ", false),
        ("gtk4-im:editor", true, false, false, "слово ", false),
        ("QIBusInputContext", true, false, false, "слово ", false),
    ] {
        let mut fixture = admitted_engine();
        let engine = &mut fixture.engine;
        engine.config.layout_backend = "gnome".into();
        engine.config.trigger = "double-lshift".into();
        engine.set_client_capabilities(41);
        engine.client_context.surrounding_text_callback_observed = true;
        engine.client_context.focus_receipt = Some(format!("/a\u{1f}{client}"));
        engine.client_context.gtk_word_range =
            pinned.then(|| Box::new(super::NativeFieldIdentity::gtk_test_entry()));
        engine.committed_tail.buffer = tail.into();
        let before = engine.live_context_token().unwrap();
        let mut engine = engine.begin_context_bridge_output(Some(&before));
        fixture.adapter.test_inflight_selection_reset();
        let current = fixture.adapter.selection_result_context(&before).unwrap();
        assert_ne!(before, current);
        if twice {
            fixture.adapter.test_inflight_selection_reset();
        }
        if stale {
            engine.context_bridge_token = None;
        }
        engine.settle_gtk_selection_reset(current.clone());
        assert_eq!(
            engine.context_token.as_ref() == Some(&current),
            accepted,
            "TD342 selection receipt {client}, tail {tail:?} pinned={pinned} twice={twice} stale={stale}"
        );
        assert_eq!(
            engine.context_bridge_token.as_ref() == Some(&current),
            accepted
        );
        assert!(!fixture.adapter.revalidate_bridge(&before));
        assert!(!engine.context_word_is_known());
        if accepted {
            assert!(fixture.adapter.revalidate_bridge(&current));
            assert_eq!(
                engine
                    .context_word_scope
                    .as_ref()
                    .unwrap()
                    .lineage()
                    .completeness,
                WordCompleteness::UnknownStart
            );
        }
        engine.complete();
    }
}

#[test]
fn xrdp_gtk_manual_receipt_requires_a_complete_owned_range_and_bridge() {
    let mut fixture = admitted_engine();
    let engine = &mut fixture.engine;
    engine.config.layout_backend = "kde".into();
    engine.set_client_capabilities(41);
    engine.client_context.surrounding_text_callback_observed = true;
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:example".into());
    let token = engine.live_context_token().unwrap();
    let mut engine = engine.begin_context_bridge_output(Some(&token));
    for (tail, text, caret, anchor, eligible) in [
        ("пров", "пров", 4, 4, true),
        ("привет ", "текст привет ", 13, 13, true),
        ("ghbdtn ", "ghbdtn ", 7, 7, true),
        ("пров", "опров", 5, 5, false),
        ("пров", "проверка", 4, 4, false),
        ("пров", "пров", 4, 1, false),
        ("пров", "провод", 6, 6, false),
        ("привет ", "привет", 6, 6, false),
    ] {
        engine.committed_tail.buffer = tail.into();
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(text.into(), caret, anchor));
        assert_eq!(
            engine.exact_gtk_manual_receipt(),
            eligible,
            "{text:?} {caret}"
        );
    }
    engine.committed_tail.buffer = "слово".into();
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("слово".into(), 5, 5));
    assert!(engine.exact_gtk_manual_receipt());
    engine.context_bridge_token = None;
    assert!(!engine.exact_gtk_manual_receipt());
    engine.context_bridge_token = Some(token.clone());
    engine.context_handoff_sealed = true;
    assert!(!engine.exact_gtk_manual_receipt());
    engine.context_handoff_sealed = false;
    engine.config.layout_backend = "gnome".into();
    assert!(!engine.gtk_manual_surrounding_current());
    engine.committed_tail.buffer = "слово ".into();
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("слово ".into(), 6, 6));
    assert!(engine.gtk_manual_surrounding_current());
    // An IBus echo alone is never permission for a legacy GTK tail edit.
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&engine),
        TextTargetAuthority::DelegateExactImeTail
    );
    assert!(!engine.kde_gtk_manual_client());
    for label in ["gtk4-im:gnome-text-editor", "QIBusInputContext"] {
        engine.client_context.focus_receipt = Some(format!("/a\u{1f}{label}"));
        assert!(engine.exact_gtk_manual_receipt());
        assert_eq!(engine.manual_entry_for_gesture(), None, "{label}");
        assert!(!engine.gtk_word_range_current());
    }
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:example".into());
    engine.config.auto_switch_layout = true;
    engine.set_layout_is_ru(true);
    engine.layout_gesture.fragment_word_mode_generation =
        Some(engine.layout_gesture.layout_generation);
    assert!(engine.fragment_manual_return_has_mode_origin());
    assert!(engine.gtk_manual_surrounding_current());
    assert!(!engine.gnome_gtk_fragment_return());
    engine.client_context.gtk_word_range =
        Some(Box::new(super::NativeFieldIdentity::gtk_test_entry()));
    assert!(engine.gnome_gtk_fragment_return());
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&engine),
        TextTargetAuthority::LocalNativeRangeCommit
    );
    engine.context_bridge_token = None;
    assert!(!engine.gnome_gtk_fragment_return());
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&engine),
        TextTargetAuthority::Reject(super::WindowRejectReason::MissingProvenDeleteCapability)
    );
    engine.context_bridge_token = Some(token);
    engine.layout_gesture.fragment_word_mode_generation = None;
    assert!(!engine.gnome_gtk_fragment_return());
    engine.client_context.gtk_word_range = None;
    assert!(engine.gtk_manual_surrounding_current());
    engine.config.layout_backend = "kde".into();
    assert!(!engine.gnome_gtk_completed_word());
    engine.client_context.focus_receipt = Some("/other\u{1f}qt".into());
    assert!(!engine.gtk_manual_surrounding_current());
    engine.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:example".into());
    engine.client_context.surrounding_text_snapshot = None;
    assert!(!engine.exact_gtk_manual_receipt());
    engine.complete();
}

#[test]
fn window_interaction_bridge_raii_revokes_on_cancel_or_drop() {
    let mut fixture = admitted_engine();
    fixture.engine.committed_tail.buffer = "ghbdtn".into();
    fixture
        .engine
        .set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    fixture.engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("ghbdtn".into(), 6, 6));
    let token = fixture.engine.live_context_token().expect("live token");
    let authority = WindowInteraction::admit_replace(&fixture.engine, 6);
    let request = exact_request(&fixture.engine, "ghbdtn", "привет");
    let mut output = TestEngineOutput {
        pause_before_commit: true,
        ..Default::default()
    };
    let mut cancelled = Box::pin(async {
        let mut bridge = fixture.engine.begin_context_bridge_output(Some(&token));
        let receipt = WindowInteraction::execute_local(
            &mut bridge,
            authority,
            request,
            &mut EngineOutput::test(&mut output),
        )
        .await?;
        bridge.complete();
        Ok::<_, LocalExecutionFailure>(receipt)
    });
    assert!(
        zbus::block_on(futures_lite::future::poll_once(cancelled.as_mut())).is_none(),
        "execution must be cancellable after delete and before commit"
    );
    drop(cancelled);
    assert_eq!(output.surrounding_deletes, [(-6, 6)]);
    assert!(output.committed_texts.is_empty());
    assert!(fixture.engine.context_bridge_token.is_none());
    assert!(!fixture.engine.context_word_is_known());
    assert!(!fixture.adapter.revalidate(&token));
}

#[test]
fn window_interaction_commit_failure_after_delete_is_indeterminate() {
    let mut fixture = admitted_engine();
    fixture.engine.committed_tail.buffer = "ghbdtn".into();
    fixture.engine.set_client_capabilities(1 << 5);
    fixture.engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("ghbdtn".into(), 6, 6));
    let token = fixture.engine.live_context_token().expect("live token");
    let authority = WindowInteraction::admit_replace(&fixture.engine, 6);
    let request = exact_request(&fixture.engine, "ghbdtn", "привет");
    let mut test_output = TestEngineOutput {
        fail_commit: true,
        ..Default::default()
    };
    {
        let mut bridge = fixture.engine.begin_context_bridge_output(Some(&token));
        let failure = zbus::block_on(WindowInteraction::execute_local(
            &mut bridge,
            authority,
            request,
            &mut EngineOutput::test(&mut test_output),
        ))
        .expect_err("commit failure after accepted delete");
        assert_eq!(failure.progress(), LocalEffectProgress::DeleteDispatched);
        assert_eq!(
            failure.receipt(),
            ExecutionReceipt::LocalIndeterminatePartial
        );
    }
    let delete = test_output
        .effects
        .iter()
        .position(|effect| *effect == "delete")
        .unwrap();
    let commit = test_output
        .effects
        .iter()
        .position(|effect| *effect == "commit")
        .unwrap();
    assert!(delete < commit);
    assert_eq!(test_output.surrounding_deletes, [(-6, 6)]);
    assert_eq!(test_output.committed_texts, ["привет"]);
    assert!(fixture.engine.context_bridge_token.is_none());
    assert!(!fixture.engine.context_word_is_known());
    assert!(!fixture.adapter.revalidate(&token));
}

#[test]
fn window_interaction_manual_toggle_terminal_failure_preserves_progress_and_revokes() {
    let mut fixture = admitted_engine();
    fixture.engine.committed_tail.buffer = "ghbdtn".into();
    fixture.engine.set_content_type_state(10, 0);
    fixture.engine.client_context.cursor_cell_width = 8;
    let token = fixture.engine.live_context_token().expect("live token");
    let authority = WindowInteraction::admit_manual_toggle(&fixture.engine);
    assert_eq!(authority, TextTargetAuthority::LocalTerminalErase);
    let mut test_output = TestEngineOutput {
        fail_commit: true,
        ..Default::default()
    };
    {
        let mut bridge = fixture.engine.begin_context_bridge_output(Some(&token));
        let failure = zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut bridge,
            authority,
            &mut EngineOutput::test(&mut test_output),
        ))
        .expect_err("terminal CommitText failure");
        assert_eq!(failure.progress(), LocalEffectProgress::CursorOrPreedit);
        assert_eq!(
            failure.receipt(),
            ExecutionReceipt::LocalIndeterminatePartial
        );
    }
    assert!(test_output.effects.contains(&"commit"));
    assert!(fixture.engine.context_bridge_token.is_none());
    assert!(!fixture.engine.context_word_is_known());
    assert!(!fixture.adapter.revalidate(&token));

    // The auto-undo wrapper must preserve the destructive delete receipt when
    // the following commit fails; the terminal case above has no separate
    // DeleteSurroundingText effect and therefore cannot prove this boundary.
    let mut undo = admitted_engine();
    undo.engine.committed_tail.buffer = "собака ".into();
    undo.engine
        .set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    undo.engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("собака ".into(), 7, 7));
    undo.engine.remember_pending_ime_auto_undo(
        "cj,frf ".into(),
        "собака ".into(),
        lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
    );
    let undo_token = undo.engine.live_context_token().expect("live undo token");
    let undo_authority = WindowInteraction::admit_manual_toggle(&undo.engine);
    assert_eq!(undo_authority, TextTargetAuthority::DelegateExactImeTail);
    let mut undo_output = TestEngineOutput {
        fail_commit: true,
        ..Default::default()
    };
    {
        let mut bridge = undo.engine.begin_context_bridge_output(Some(&undo_token));
        let failure = zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut bridge,
            undo_authority,
            &mut EngineOutput::test(&mut undo_output),
        ))
        .expect_err("auto-undo CommitText failure after accepted delete");
        assert_eq!(failure.progress(), LocalEffectProgress::DeleteDispatched);
        assert_eq!(
            failure.receipt(),
            ExecutionReceipt::LocalIndeterminatePartial
        );
    }
    assert_eq!(undo_output.surrounding_deletes, [(-7, 7)]);
    assert_eq!(undo_output.committed_texts, ["cj,frf "]);
    assert!(undo.engine.context_bridge_token.is_none());
    assert!(!undo.engine.context_word_is_known());
    assert!(!undo.adapter.revalidate(&undo_token));
}

#[test]
fn window_interaction_priority_routes_keep_existing_owners() {
    let mut active = engine();
    active.composition.buffer = "ghbdtn".into();
    active.composition.cursor = 6;
    let active_authority = WindowInteraction::admit_manual_toggle(&active);
    assert_eq!(
        active_authority,
        TextTargetAuthority::ActiveCompositionOwned
    );
    let mut active_output = TestEngineOutput::default();
    let (active_layout, active_receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
        &mut active,
        active_authority,
        &mut EngineOutput::test(&mut active_output),
    ))
    .unwrap();
    assert_eq!(active_layout, Some(true));
    assert_eq!(active_receipt, ExecutionReceipt::LocalComplete);
    assert_eq!(active_output.committed_texts, ["привет"]);
    assert!(active.composition.buffer.is_empty());

    let mut atomic = engine();
    atomic.composition.buffer = "ghbdtn".into();
    atomic.atomic.active = true;
    let atomic_authority = WindowInteraction::admit_manual_toggle(&atomic);
    assert_eq!(atomic_authority, TextTargetAuthority::AtomicOwned);
    let mut atomic_output = TestEngineOutput::default();
    assert_eq!(
        zbus::block_on(WindowInteraction::execute_manual_toggle(
            &mut atomic,
            atomic_authority,
            &mut EngineOutput::test(&mut atomic_output),
        ))
        .unwrap(),
        (None, ExecutionReceipt::Rejected)
    );
    assert!(atomic_output.effects.is_empty());
    assert!(atomic.atomic.active);
    assert_eq!(atomic.composition.buffer, "ghbdtn");

    let mut undo = engine();
    assert!(undo.bind_focus_path());
    undo.set_client_capabilities(IBUS_CAP_SURROUNDING_TEXT);
    undo.committed_tail.buffer = "собака ".into();
    undo.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("собака ".into(), 7, 7));
    undo.remember_pending_ime_auto_undo(
        "cj,frf ".into(),
        "собака ".into(),
        lay::typing_cpu::ObservedSystemTransition::LayoutProjection,
    );
    let undo_authority = WindowInteraction::admit_manual_toggle(&undo);
    assert_eq!(undo_authority, TextTargetAuthority::DelegateExactImeTail);
    let mut undo_output = TestEngineOutput::default();
    let (undo_layout, undo_receipt) = zbus::block_on(WindowInteraction::execute_manual_toggle(
        &mut undo,
        undo_authority,
        &mut EngineOutput::test(&mut undo_output),
    ))
    .unwrap();
    assert_eq!(undo_layout, Some(false));
    assert_eq!(undo_receipt, ExecutionReceipt::LocalComplete);
    assert_eq!(undo_output.surrounding_deletes, [(-7, 7)]);
    assert_eq!(undo_output.committed_texts, ["cj,frf "]);
    assert_eq!(undo.committed_tail.buffer, "cj,frf ");

    let mut terminal = engine();
    terminal.committed_tail.buffer = "abc".into();
    terminal.set_content_type_state(10, 0);
    terminal.client_context.cursor_cell_width = 8;
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&terminal),
        TextTargetAuthority::LocalTerminalErase
    );

    let mut exact = engine();
    exact.committed_tail.buffer = "abc".into();
    exact.set_client_capabilities(1 << 5);
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&exact),
        TextTargetAuthority::DelegateExactImeTail
    );
    assert_eq!(
        WindowInteraction::admit_manual_toggle(&engine()),
        TextTargetAuthority::DelegateDaemonBuffer
    );
}

#[test]
fn window_interaction_only_boundary_has_full_callsite_closure() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let ibus = std::fs::read_to_string(root.join("src/bin/lay_ibus_engine/ibus_interface.rs"))
        .expect("IBus wire adapter");
    let ibus_production = ibus.split("#[cfg(test)]").next().unwrap();
    for boundary in [
        "WindowInteraction::process_legacy_key",
        "WindowInteraction::process_atomic_key",
        "WindowInteraction::observe_lifecycle",
        "WindowInteraction::observe_facts",
    ] {
        assert!(
            ibus_production.contains(boundary),
            "missing boundary call {boundary}"
        );
    }
    for bypass in [
        ".begin_context_key_callback(",
        ".observe_context_focus_out(",
        ".observe_context_disable(",
        ".observe_context_revocation(",
        ".set_client_capabilities(",
        ".set_content_type_state(",
        ".observe_external_surrounding_text(",
    ] {
        assert!(
            !ibus_production.contains(bypass),
            "wire adapter bypass {bypass}"
        );
    }

    let bridge = std::fs::read_to_string(root.join("src/bin/lay_ibus_engine/bridge.rs"))
        .expect("bridge wire adapter");
    for (entry, expected_calls) in [
        ("self.owns_active_text_inner()", 1),
        ("self.input_state_inner()", 1),
        ("self.visible_tail_v1_inner()", 1),
        ("self.visible_tail_v2_inner()", 1),
        ("self.visible_tail_v3_inner()", 1),
        ("self.can_replace_committed_tail_inner(backspaces)", 1),
        ("self.suppress_next_autocorrect_inner()", 1),
        ("self.suppress_next_autocorrect_v2_inner(", 1),
        ("self.native_replay_processed_v1_inner(", 1),
        ("self.cancel_exact_manual_toggle_suppression_v2_inner(", 1),
        ("self.cancel_exact_manual_toggle_handoff_v2_inner(", 1),
        ("self.manual_toggle_inner()", 1),
        ("self.manual_toggle_v2_inner()", 1),
        ("self.manual_toggle_v3_inner()", 1),
        ("self.replace_tail_inner(", 4),
    ] {
        assert_eq!(
            bridge.matches(entry).count(),
            expected_calls,
            "bridge entry {entry} must delegate exactly once per wire method"
        );
    }
    for bypass in [
        ".object_server()",
        "begin_context_bridge_output",
        "WindowInteraction::execute_local",
        "WindowInteraction::execute_manual_toggle",
        ".replace_committed_tail(",
        "delete_surrounding_text",
        "commit_text",
        "context_reset_rereceipt",
    ] {
        assert!(!bridge.contains(bypass), "bridge wire bypass {bypass}");
    }

    assert!(!root.join("src/bin/lay_ibus_engine/text_target.rs").exists());
    assert!(!root
        .join("src/bin/lay_ibus_engine/bridge_actions.rs")
        .exists());
    assert!(!root
        .join("src/bin/lay_ibus_engine/context_runtime.rs")
        .exists());
    let module = ["mod.rs", "authority.rs", "execution.rs", "observation.rs"]
        .into_iter()
        .map(|name| {
            std::fs::read_to_string(
                root.join("src/bin/lay_ibus_engine/window_interaction")
                    .join(name),
            )
            .unwrap()
        })
        .collect::<String>();
    for required in [
        "WindowInteraction::execute_local",
        "WindowInteraction::execute_manual_toggle",
        "pub(crate) fn observe_existing_postcondition",
        "begin_context_bridge_output",
        "settle_context_bridge_output",
        "cancel_exact_manual_toggle_handoff_state",
        "cancel_exact_manual_toggle_suppression_v2_inner",
    ] {
        assert!(
            module.contains(required),
            "module omits boundary owner {required}"
        );
    }
    assert!(!module.contains("app_name"));
    assert!(!module.contains("application_name"));
    assert_eq!(
        module
            .matches("pub(crate) struct WindowInteraction;")
            .count(),
        1,
        "the boundary must remain one zero-storage owner"
    );
    for second_owner in [
        "ContextAdmissionReducer",
        "struct WindowInteraction {",
        "AtomicU64",
        "HashMap<",
        "BTreeMap<",
        "VecDeque<",
        "OnceLock<",
        "static mut ",
    ] {
        assert!(
            !module.contains(second_owner),
            "window module added authority storage {second_owner}"
        );
    }
}
