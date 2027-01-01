use super::*;

#[test]
fn voice_defaults_require_opt_in_and_never_steal_a_binding() {
    let mut cfg: LayConfig = serde_json::from_str("{}").unwrap();
    assert!(!cfg.voice_enabled);
    assert_eq!(cfg.voice_trigger, "double-ctrl");
    assert_eq!(gesture_for(&cfg), None);
    cfg.voice_enabled = true;
    assert_eq!(gesture_for(&cfg), Some("double-ctrl"));
    cfg.trigger = "double-ctrl".to_owned();
    assert_eq!(gesture_for(&cfg), None);
    cfg.voice_trigger = "double-alt".to_owned();
    assert_eq!(gesture_for(&cfg), Some("double-alt"));
    cfg.force_layout_hotkeys = true;
    cfg.force_en_key = "single-lalt".into();
    assert_eq!(gesture_for(&cfg), None);
    cfg.voice_trigger = "none".into();
    assert_eq!(gesture_for(&cfg), None);
    assert_eq!(cfg.trigger, "double-ctrl");
}

#[test]
fn voice_return_to_same_position_never_restores_a_grant() {
    let mut c = Control {
        phase: Phase::Recording,
        serial: 8,
        running: true,
        ..Control::default()
    };
    assert!(c.live(8));
    let before = c.history;
    c.revoke(LOST);
    c.revoke(LOST);
    assert_ne!(before.revoked, c.history.revoked);
    assert!(!c.live(8));
    c.serial = 9;
    c.phase = Phase::Recording;
    assert!(!c.live(8));
    assert!(c.live(9));
    c.revoke(CANCEL);
    assert!(!c.live(9));
}

#[test]
fn voice_cancel_during_setup_or_finalization_cannot_resume() {
    for phase in [Phase::Preparing, Phase::Finishing] {
        let mut c = Control {
            phase,
            running: true,
            serial: 1,
            ..Default::default()
        };
        c.stop();
        assert_eq!(c.live(1), phase == Phase::Finishing);
        c.revoke(CANCEL);
        c.stop();
        assert!(!c.live(1));
        assert!(c.phase == Phase::Idle);
    }
}

#[test]
fn voice_presentation_is_ordered_and_contains_no_field_or_worker_data() {
    let mut c = Control {
        rect: [2, 3, 4, 5],
        clearance: [40, 30, 80],
        phase: Phase::Recording,
        ..Default::default()
    };
    let cfg = LayConfig::default();
    let first: serde_json::Value = serde_json::from_str(&c.state(&cfg)).unwrap();
    c.revoke(LOST);
    let last: serde_json::Value = serde_json::from_str(&c.state(&cfg)).unwrap();
    assert_eq!(first["rect"], serde_json::json!([2, 3, 4, 5]));
    assert_eq!(last["rect"], serde_json::json!([0, 0, 0, 0]));
    assert!(first["revision"].as_u64().unwrap() < last["revision"].as_u64().unwrap());
    assert_eq!(first["clearance"], serde_json::json!([40, 30, 80]));
    assert_eq!(last["clearance"], serde_json::json!([0, 0, 0]));
    let allowed = [
        "revision",
        "phase",
        "reason",
        "enabled",
        "gesture_enabled",
        "rect",
        "clearance",
        "elapsed_ms",
    ];
    for state in [first, last] {
        let map = state.as_object().unwrap();
        assert_eq!(map.len(), allowed.len());
        assert!(allowed.iter().all(|key| map.contains_key(*key)));
    }
}

#[test]
fn voice_session_must_match_wayland_endpoint_and_known_session_ids() {
    let a = ("2".into(), "wayland-0".into());
    assert!(same_desktop(&a, &a));
    assert!(same_desktop(&a, &("".into(), "wayland-0".into())));
    assert!(!same_desktop(&a, &("3".into(), "wayland-0".into())));
    assert!(!same_desktop(&a, &("2".into(), "wayland-1".into())));
    assert!(!same_desktop(&a, &("2".into(), "".into())));
}

#[test]
fn stale_panel_start_cannot_stop_a_newer_recording_or_displace_a_gesture() {
    for phase in [Phase::Preparing, Phase::Recording, Phase::Finishing] {
        let mut ctl = Control {
            phase,
            serial: 7,
            last_attempt: 20,
            running: true,
            ..Default::default()
        };
        for when in [10, 20, 25] {
            assert!(!ctl.reserve_panel_start(ctl.history, when, 30));
            assert!(ctl.live(7) && ctl.phase == phase);
            assert_eq!(ctl.last_attempt, 20);
        }
    }
    let mut ctl = Control {
        pending: Some(Attempt {
            when: 20,
            peer: "owner".into(),
            gesture: "double-ctrl".into(),
            pointer: 0,
            stop: false,
            recipient: None,
        }),
        last_attempt: 20,
        ..Default::default()
    };
    for (when, now) in [(19, 30), (20, 30), (31, 30), (25, 500_026)] {
        assert!(!ctl.reserve_panel_start(ctl.history, when, now));
        assert_eq!(ctl.last_attempt, 20);
    }
    assert!(ctl.claim_attempt("owner", 19).is_err());
    assert!(ctl.claim_attempt("other", 20).is_err());
    assert_eq!(ctl.claim_attempt("owner", 20).unwrap().when, 20);
    assert!(ctl.claim_attempt("owner", 20).is_err());
    let history = ctl.history;
    ctl.revoke(LOST);
    assert!(!ctl.reserve_panel_start(history, 25, 30));
    ctl.history.changed_us = 24;
    assert!(!ctl.reserve_panel_start(ctl.history, 24, 30));
    assert!(ctl.reserve_panel_start(ctl.history, 25, 500_025));
    assert_eq!(ctl.last_attempt, 25);
}

#[test]
fn delayed_controls_cannot_cancel_a_successor_or_erase_a_later_attempt() {
    let mut ctl = Control {
        serial: 2,
        running: true,
        phase: Phase::Preparing,
        last_attempt: 20,
        pending: Some(Attempt {
            when: 20,
            peer: "owner".into(),
            gesture: "double-ctrl".into(),
            pointer: 0,
            stop: true,
            recipient: None,
        }),
        ..Default::default()
    };
    for action in ["stop", "cancel", "invalidate-gesture"] {
        ctl.panel_control(1, 10, action);
        assert!(ctl.live(2) && ctl.pending.is_some());
    }
    ctl.panel_control(2, 10, "invalidate-gesture");
    assert!(ctl.pending.is_some());
    ctl.panel_control(2, 20, "invalidate-gesture");
    assert!(ctl.pending.is_none());
    ctl.panel_control(2, 10, "stop");
    assert!(!ctl.live(2));
    ctl.phase = Phase::Recording;
    ctl.panel_control(2, 20, "cancel");
    assert!(!ctl.live(2));
}

#[test]
fn voice_draft_wire_has_a_bounded_prefix_without_a_phrase_sequence() {
    use super::worker::Event;
    let update = serde_json::from_str::<Event>(r#"{"event":"draft","text":"черно"}"#).unwrap();
    assert!(matches!(update, Event::Draft { text } if text == "черно"));
    let clear = serde_json::from_str::<Event>(r#"{"event":"draft","text":""}"#).unwrap();
    assert!(matches!(clear, Event::Draft { text } if text.is_empty()));
    assert!(serde_json::from_str::<Event>(r#"{"event":"draft","sequence":1,"text":"я"}"#).is_err());

    assert!(field::valid_draft_text(""));
    assert!(field::valid_draft_text(&"я".repeat(256)));
    assert!(!field::valid_draft_text(&"я".repeat(257)));
    for text in ["x\0", "x\n", "x\u{2028}", "x\u{202e}"] {
        assert!(!field::valid_draft_text(text));
    }
}

#[test]
fn voice_draft_renders_and_clears_only_preedit_at_the_insertion_point() {
    use crate::output::{EngineOutput, TestEngineOutput};
    use crate::preedit::publish_voice_preedit;

    let mut effects = TestEngineOutput::default();
    zbus::block_on(async {
        let mut output = EngineOutput::test(&mut effects);
        for text in ["черно", "черновик", ""] {
            publish_voice_preedit(&mut output, text.to_owned())
                .await
                .unwrap();
        }
    });
    assert_eq!(effects.effects, ["update-preedit"; 3]);
    assert_eq!(
        effects.preedit_updates,
        [
            ("черно".into(), 0, true, 0),
            ("черновик".into(), 0, true, 0),
            (String::new(), 0, false, 0),
        ]
    );
}

#[test]
fn disabling_voice_retires_focus_registration_even_during_an_attempt() {
    let mut ctl = Control::default();
    let mut cfg: LayConfig = serde_json::from_str("{}").unwrap();
    cfg.voice_enabled = true;
    let pending = Arc::clone(&ctl.registry);
    ctl.state(&cfg);
    assert!(Arc::ptr_eq(&pending, &ctl.registry));
    cfg.voice_enabled = false;
    ctl.state(&cfg);
    let next = Arc::clone(&ctl.registry);
    assert!(!Arc::ptr_eq(&pending, &next));
    cfg.voice_enabled = true;
    ctl.state(&cfg);
    assert!(Arc::ptr_eq(&next, &ctl.registry));
}
