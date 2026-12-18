use super::*;
use crate::window_interaction::SurroundingTextSnapshot;

fn idle_engine() -> LayIbusEngine {
    use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
    use std::sync::{Arc, Mutex};

    let path = "/test/gnome_blank_layout";
    let (adapter, grant, _peer) = ContextAdmissionAdapter::test_established(
        path,
        "/org/freedesktop/IBus/InputContext_blank_layout",
        WordCompleteness::UnknownStart,
        17,
    );
    let mut engine = LayIbusEngine::new_from_component(
        path.into(),
        Arc::new(Mutex::new(Default::default())),
        Some(adapter),
        "lay-ime-us",
        true,
        lay::config::LayConfig {
            layout_backend: "gnome".into(),
            trigger: "double-lshift".into(),
            ..Default::default()
        },
    );
    assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
    engine.shared.lock().unwrap().active_path = Some(path.into());
    engine
}

#[test]
fn gnome_blank_layout_requires_a_new_observation_for_the_same_activation() {
    let mut reused = idle_engine();
    reused.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        "before ".into(),
        7,
        7,
    )));
    assert!(Probe::idle_field(&reused).is_none());
    reused.reset_for_ibus_focus_change();
    assert!(reused.client_context.surrounding_text_callback_observed);
    assert!(reused.client_context.surrounding_text_snapshot.is_none());
    for reason in [
        "native_field_changed",
        "native_field_state",
        "native_private_or_terminal",
        "native_field_peer",
    ] {
        assert_eq!(
            Observation::from_read(Err(reason)),
            Observation::Invalidated
        );
    }
    assert_eq!(
        Observation::from_read(Err("native_field_not_empty")),
        Observation::NoProof
    );
    assert_eq!(Observation::from_read(Ok(())), Observation::Blank);
    let after_reset = Probe::idle_field(&reused).expect("reused client still needs a native read");
    reused.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new(String::new(), 0, 0));
    assert_ne!(Probe::idle_field(&reused).as_ref(), Some(&after_reset));

    let mut engine = idle_engine();
    let snapshot = Probe::idle_field(&engine).expect("a new field permits a read");
    assert!(!engine.kde_layout_only_requested());
    assert!(engine.kde_blank_field_probe().is_none());
    engine.client_context.surrounding_observation_revision += 1;
    assert_ne!(Probe::idle_field(&engine).as_ref(), Some(&snapshot));
    engine.client_context.surrounding_text_callback_observed = true;
    assert!(Probe::idle_field(&engine).is_none());
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new(String::new(), 0, 0));
    let cleared = Probe::idle_field(&engine).expect("erased field permits a read");
    assert_eq!(cleared.view, LocalView::Empty);
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("\n".into(), 0, 0));
    assert_eq!(
        Probe::idle_field(&engine).unwrap().view,
        LocalView::LineBreak
    );
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new(String::new(), 0, 0));
    engine.client_context.focus_serial += 2;
    assert_ne!(Probe::idle_field(&engine).as_ref(), Some(&cleared));
    let restored = Probe::idle_field(&engine).unwrap();
    engine.layout_gesture.layout_generation += 1;
    assert_ne!(Probe::idle_field(&engine).as_ref(), Some(&restored));
    engine.config.layout_backend = "kde".into();
    assert!(Probe::capture(&engine).is_none());
}

#[test]
fn gnome_blank_layout_never_takes_over_a_word_or_a_private_field() {
    let mut engine = idle_engine();
    assert!(Probe::idle_field(&engine).is_some());
    engine.client_context.surrounding_text_callback_observed = true;
    for (text, caret, anchor) in [(" ", 0, 0), ("z", 0, 0), ("я", 1, 0), ("", 1, 1)] {
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new(text.into(), caret, anchor));
        assert!(Probe::idle_field(&engine).is_none());
    }
    engine.client_context.surrounding_text_callback_observed = false;
    assert!(Probe::idle_field(&engine).is_none());
    engine.client_context.surrounding_text_snapshot = None;
    engine.composition.buffer = "я".into();
    assert!(Probe::idle_field(&engine).is_none());
    engine.composition.buffer.clear();
    engine.committed_tail.buffer = "z".into();
    assert!(Probe::idle_field(&engine).is_none());
    engine.committed_tail.buffer.clear();
    engine.layout_gesture.pending_manual_toggle = true;
    assert!(Probe::idle_field(&engine).is_none());
    engine.layout_gesture.pending_manual_toggle = false;
    for purpose in [
        IBUS_INPUT_PURPOSE_TERMINAL,
        crate::window_interaction::IBUS_INPUT_PURPOSE_PASSWORD,
    ] {
        engine.client_context.content_purpose = purpose;
        assert!(Probe::idle_field(&engine).is_none());
    }
}
