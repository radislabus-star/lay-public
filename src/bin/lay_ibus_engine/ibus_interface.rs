use std::time::{Duration, Instant};

use zbus::fdo;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::Variant as Value;

use super::atomic::{AtomicCapability, AtomicEnvelope, AtomicPriorReceipt};
use super::engine::{LayIbusEngine, SurroundingTextSnapshot};
use super::fragment_layout::reply::KeyEventReply;
use super::output::{AtomicProposal, EngineOutput};
use super::protocol::{
    has_command_modifier, is_accept_completion_with_space_key, is_key_press, is_shift_key,
    KEY_LEFT_SHIFT,
};
use super::trace;
use super::window_interaction::{
    LifecycleReceipt, WindowFactEvent, WindowInteraction, WindowLifecycleEvent,
};

// Keys, resets and surrounding receipts mutate one ordered client stream.
// The independent admission observer still runs while a callback awaits its stamp.
#[interface(name = "org.freedesktop.IBus.Engine", spawn = false)]
impl LayIbusEngine {
    #[zbus(name = "ProcessKeyEvent")]
    pub(crate) async fn process_key_event(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> fdo::Result<KeyEventReply> {
        let revoked_voice = self.voice_key(keyval, state);
        let voice_ctrl = keyval == 0xffe3 && is_key_press(state) && self.config.voice_enabled;
        let before = voice_ctrl.then(|| self.live_context_token()).flatten();
        let mut output = EngineOutput::legacy(&emitter);
        if revoked_voice {
            self.clear_voice_preview_on_key(&mut output).await;
        }
        let fragment_release = self.capture_fragment_letter_release(keyval, keycode, state);
        let handled = WindowInteraction::process_legacy_key(
            self,
            &header,
            &mut output,
            keyval,
            keycode,
            state,
        )
        .await?;
        if voice_ctrl && !handled {
            self.voice_control_settled(before.as_ref());
        }
        if let Some(release) = fragment_release {
            return Ok(Box::pin(self.fragment_letter_key_reply(&emitter, release, handled)).await);
        }
        Ok(KeyEventReply::Plain(handled))
    }

    #[zbus(name = "ProcessKeyEventAtomicV1")]
    #[expect(
        clippy::too_many_arguments,
        reason = "fixed AtomicV1 wire arguments plus the authenticated message header"
    )]
    async fn process_key_event_atomic_v1(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        keyval: u32,
        keycode: u32,
        state: u32,
        envelope: AtomicEnvelope,
        capability: AtomicCapability,
        prior_receipt: AtomicPriorReceipt,
    ) -> fdo::Result<AtomicProposal> {
        self.voice_key(keyval, state);
        WindowInteraction::process_atomic_key(
            self,
            &header,
            keyval,
            keycode,
            state,
            envelope,
            capability,
            prior_receipt,
        )
        .await
    }

    #[zbus(name = "FocusIn")]
    async fn focus_in_callback_bus(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        let mut output = EngineOutput::legacy(&emitter);
        self.observe_focus_in(header, Some(&mut output)).await;
        let _ = Self::register_properties(
            &emitter,
            super::text::make_ibus_input_mode_properties(
                self.input_mode_label(self.layout_gesture.layout_is_ru),
            ),
        )
        .await;
    }

    #[zbus(name = "FocusInId")]
    async fn focus_in_id_bus(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        object_path: String,
        client: String,
    ) {
        let mut output = EngineOutput::legacy(&emitter);
        self.observe_focus_in_id(header, object_path, client, Some(&mut output))
            .await;
        let _ = Self::register_properties(
            &emitter,
            super::text::make_ibus_input_mode_properties(
                self.input_mode_label(self.layout_gesture.layout_is_ru),
            ),
        )
        .await;
    }

    #[zbus(name = "FocusOut")]
    pub(crate) async fn focus_out(&mut self, #[zbus(header)] header: zbus::message::Header<'_>) {
        self.voice_revoke();
        let _ = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::FocusOut { header: &header },
            None,
        )
        .await;
    }

    #[zbus(name = "FocusOutId")]
    async fn focus_out_id(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        _object_path: String,
    ) {
        self.voice_revoke();
        let _ = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::FocusOut { header: &header },
            None,
        )
        .await;
    }

    #[zbus(name = "SetCursorLocation")]
    async fn set_cursor_location(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> fdo::Result<()> {
        if self.current_cursor_rect() != Some([x, y, w, h]) {
            self.voice_motion(false);
        }
        let mut output = EngineOutput::legacy(&emitter);
        WindowInteraction::observe_facts(
            self,
            WindowFactEvent::CursorGeometry {
                x,
                y,
                width: w,
                height: h,
            },
            Some(&mut output),
        )
        .await?;
        Ok(())
    }

    #[zbus(name = "ProcessHandWritingEvent")]
    fn process_hand_writing_event(&mut self, _coordinates: Vec<f64>) {}

    #[zbus(name = "CancelHandWriting")]
    fn cancel_hand_writing(&mut self, _n_strokes: u32) {}

    #[zbus(name = "SetCapabilities")]
    async fn set_capabilities(&mut self, caps: u32) {
        if self.client_context.surrounding_text_supported
            != (caps & crate::window_interaction::IBUS_CAP_SURROUNDING_TEXT != 0)
        {
            self.voice_revoke();
        }
        let _ =
            WindowInteraction::observe_facts(self, WindowFactEvent::Capabilities(caps), None).await;
    }

    #[zbus(name = "PropertyActivate")]
    fn property_activate(&mut self, _name: String, _state: u32) {}

    #[zbus(name = "PropertyShow")]
    fn property_show(&mut self, _name: String) {}

    #[zbus(name = "PropertyHide")]
    fn property_hide(&mut self, _name: String) {}

    #[zbus(name = "CandidateClicked")]
    fn candidate_clicked(&mut self, _index: u32, _button: u32, _state: u32) {}

    #[zbus(name = "Reset")]
    pub(crate) async fn reset(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let voice_source = self.voice_begin_reset();
        let previous_mode_is_ru = self.layout_gesture.layout_is_ru;
        let mut output = EngineOutput::legacy(&emitter);
        let receipt = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::Reset { header: &header },
            Some(&mut output),
        )
        .await?;
        if receipt == LifecycleReceipt::Reset {
            self.voice_reset_observed(voice_source);
        }
        if self.layout_gesture.layout_is_ru != previous_mode_is_ru {
            Self::register_properties(
                &emitter,
                super::text::make_ibus_input_mode_properties(
                    self.input_mode_label(self.layout_gesture.layout_is_ru),
                ),
            )
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        }
        Ok(())
    }

    #[zbus(name = "Enable")]
    async fn enable(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        trace::record(r#"{"kind":"ibus_focus","stage":"enable"}"#);
        Self::register_properties(
            &emitter,
            super::text::make_ibus_input_mode_properties(
                self.input_mode_label(self.layout_gesture.layout_is_ru),
            ),
        )
        .await
        .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        Self::require_surrounding_text(&emitter)
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))
    }

    #[zbus(name = "Disable")]
    pub(crate) async fn disable(&mut self, #[zbus(header)] header: zbus::message::Header<'_>) {
        self.voice_revoke();
        let _ = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::Disable { header: &header },
            None,
        )
        .await;
    }

    #[zbus(name = "PageUp")]
    fn page_up(&mut self) {}

    #[zbus(name = "PageDown")]
    fn page_down(&mut self) {}

    #[zbus(name = "CursorUp")]
    fn cursor_up(&mut self) {}

    #[zbus(name = "CursorDown")]
    fn cursor_down(&mut self) {}

    #[zbus(name = "SetSurroundingText")]
    pub(crate) async fn set_surrounding_text(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        text: Value<'_>,
        cursor_pos: u32,
        anchor_pos: u32,
    ) -> fdo::Result<()> {
        let snapshot = ibus_text_value_to_string(&text)
            .map(|text| SurroundingTextSnapshot::new(text, cursor_pos, anchor_pos));
        self.voice_surrounding_text(snapshot.as_ref());
        let mut output = EngineOutput::legacy(&emitter);
        WindowInteraction::observe_facts(
            self,
            WindowFactEvent::SurroundingText(snapshot),
            Some(&mut output),
        )
        .await?;
        self.publish_pending_input_mode_property(&mut output).await;
        Ok(())
    }

    #[zbus(name = "PanelExtensionReceived")]
    fn panel_extension_received(&mut self, _event: Value<'_>) {}

    #[zbus(name = "PanelExtensionRegisterKeys")]
    fn panel_extension_register_keys(&mut self, _data: Value<'_>) {}

    #[zbus(signal, name = "CommitText")]
    pub(crate) async fn commit_text(
        emitter: &SignalEmitter<'_>,
        text: Value<'_>,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "ForwardKeyEvent")]
    pub(crate) async fn forward_key_event(
        emitter: &SignalEmitter<'_>,
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "DeleteSurroundingText")]
    pub(crate) async fn delete_surrounding_text(
        emitter: &SignalEmitter<'_>,
        offset: i32,
        nchars: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "RequireSurroundingText")]
    pub(crate) async fn require_surrounding_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal, name = "UpdatePreeditText")]
    pub(crate) async fn update_preedit_text(
        emitter: &SignalEmitter<'_>,
        text: Value<'_>,
        cursor_pos: u32,
        visible: bool,
        mode: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "RegisterProperties")]
    pub(crate) async fn register_properties(
        emitter: &SignalEmitter<'_>,
        properties: Value<'_>,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "UpdateAuxiliaryText")]
    pub(crate) async fn update_auxiliary_text(
        emitter: &SignalEmitter<'_>,
        text: Value<'_>,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "UpdateProperty")]
    pub(crate) async fn update_property(
        emitter: &SignalEmitter<'_>,
        property: Value<'_>,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "ShowPreeditText")]
    pub(crate) async fn show_preedit_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal, name = "HidePreeditText")]
    pub(crate) async fn hide_preedit_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property, name = "ContentType")]
    fn content_type(&self) -> (u32, u32) {
        (
            self.client_context.content_purpose,
            self.client_context.content_hints,
        )
    }

    #[zbus(property, name = "ContentType")]
    pub(crate) async fn set_content_type(
        &mut self,
        value: (u32, u32),
        #[zbus(header)] header: Option<zbus::message::Header<'_>>,
    ) {
        if self.content_type() != value {
            self.voice_revoke();
        }
        let _ = WindowInteraction::observe_facts(
            self,
            WindowFactEvent::ContentType {
                value,
                header: header.as_ref(),
            },
            None,
        )
        .await;
    }

    #[zbus(property, name = "FocusId")]
    fn focus_id(&self) -> bool {
        self.context_admission.is_some()
    }

    #[zbus(property, name = "ActiveSurroundingText")]
    fn active_surrounding_text(&self) -> bool {
        true
    }
}

impl LayIbusEngine {
    #[cfg(test)]
    pub(crate) async fn focus_in_callback(&mut self, header: zbus::message::Header<'_>) {
        self.observe_focus_in(header, None).await;
    }

    async fn observe_focus_in(
        &mut self,
        header: zbus::message::Header<'_>,
        output: Option<&mut EngineOutput<'_, '_>>,
    ) {
        self.voice_revoke();
        let _ = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::FocusIn { header: &header },
            output,
        )
        .await;
    }

    #[cfg(test)]
    pub(crate) async fn focus_in_id(
        &mut self,
        header: zbus::message::Header<'_>,
        object_path: String,
        client: String,
    ) {
        self.observe_focus_in_id(header, object_path, client, None)
            .await;
    }

    async fn observe_focus_in_id(
        &mut self,
        header: zbus::message::Header<'_>,
        object_path: String,
        client: String,
        output: Option<&mut EngineOutput<'_, '_>>,
    ) {
        self.voice_revoke();
        let _ = WindowInteraction::observe_lifecycle(
            self,
            WindowLifecycleEvent::FocusInId {
                header: &header,
                object_path,
                client,
            },
            output,
        )
        .await;
    }
}

#[cfg(test)]
impl LayIbusEngine {
    fn focus_in(&mut self) {
        let changed = self.bind_focus_path();
        WindowInteraction::finish_focus_in(self, changed);
    }
}

#[cfg(test)]
mod td121_content_type_tests {
    use super::*;
    use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    fn unavailable_engine(path: &str, shared: crate::protocol::Shared) -> LayIbusEngine {
        LayIbusEngine::new_from_component(
            path.to_string(),
            shared,
            None,
            "lay-ime-us",
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        )
    }

    #[test]
    fn td121_actual_properties_set_content_type_revokes_known_start() {
        let path = "/io/github/radislabus_star/LayIme/engine/td121_content_type";
        let (adapter, grant, _peer) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_td121_content_type",
            WordCompleteness::KnownStart,
            23,
        );
        let mut engine = LayIbusEngine::new_from_component(
            path.to_string(),
            Arc::new(Mutex::new(Default::default())),
            Some(adapter),
            "lay-ime-us",
            true,
            LayConfig {
                text_backend: "ime".to_string(),
                ..LayConfig::default()
            },
        );
        assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
        engine.committed_tail.buffer = "known".to_string();
        engine.rebuild_preedit_fast_from_tail();
        assert!(engine.context_word_is_known());
        assert!(engine.capture_input_frame_identity().is_some());

        zbus::block_on(engine.set_content_type((0, 1), None));

        assert!(!engine.context_word_is_known());
        assert!(engine.capture_input_frame_identity().is_none());
        assert!(engine.committed_tail.pending_completion_learning.is_none());
    }

    #[test]
    fn td121_missing_content_type_stamp_still_applies_sensitive_metadata() {
        for value in [(8u32, 0u32), (9, 0), (0, 1 << 11), (0, 1 << 12)] {
            let path = "/io/github/radislabus_star/LayIme/engine/td121_sensitive";
            let (adapter, grant, _peer) = ContextAdmissionAdapter::test_established(
                path,
                "/org/freedesktop/IBus/InputContext_td121_sensitive",
                WordCompleteness::KnownStart,
                23,
            );
            let mut engine = LayIbusEngine::new_from_component(
                path.to_string(),
                Arc::new(Mutex::new(Default::default())),
                Some(adapter),
                "lay-ime-us",
                true,
                LayConfig {
                    text_backend: "ime".to_string(),
                    ..LayConfig::default()
                },
            );
            assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
            engine.committed_tail.buffer = "retained".to_string();
            engine.rebuild_preedit_fast_from_tail();
            assert!(engine.context_word_is_known());
            assert!(engine.capture_input_frame_identity().is_some());
            assert!(!engine.content_is_sensitive());

            // A genuine setter/header with no observer stamp: the bounded
            // rendezvous expires, but the property still must protect text.
            let set = zbus::Message::method_call(path, "Set")
                .interface("org.freedesktop.DBus.Properties")
                .sender(":1.2")
                .build(&(
                    "org.freedesktop.IBus.Engine",
                    "ContentType",
                    zbus::Variant::from(value),
                ))
                .unwrap();
            zbus::block_on(engine.set_content_type(value, Some(set.header())));

            assert_eq!(engine.content_type(), value);
            assert_eq!(
                engine.content_is_sensitive(),
                matches!(value.0, 8 | 9) || value.1 & (1 << 12) != 0
            );
            assert!(!engine.content_allows_text_assistance());
            assert!(engine.committed_tail.buffer.is_empty());
            assert!(engine.composition.buffer.is_empty());
            assert!(engine.client_context.surrounding_text_snapshot.is_none());
            assert!(!engine.context_word_is_known());
            assert!(engine.capture_input_frame_identity().is_none());
        }
    }

    #[test]
    fn td121_required_mode_without_admission_cannot_inherit_shared_tail() {
        let shared: crate::protocol::Shared = Arc::new(Mutex::new(Default::default()));
        {
            let mut state = shared.lock().expect("TD-121 unavailable shared state");
            state.handoff_tail_buffer = "foreign-field-tail".to_string();
            state.handoff_tail_epoch = 31;
            state.handoff_focus_receipt = Some("foreign-field".to_string());
        }

        let engine = unavailable_engine(
            "/io/github/radislabus_star/LayIme/engine/td121_unavailable",
            shared,
        );

        assert!(engine.committed_tail.buffer.is_empty());
        assert!(!engine.context_word_is_known());
        assert!(engine.capture_input_frame_identity().is_none());
    }

    #[test]
    fn td121_unsealed_focus_out_ignores_legacy_700ms_handoff() {
        let path = "/io/github/radislabus_star/LayIme/engine/td121_unsealed_focus_out";
        let shared: crate::protocol::Shared = Arc::new(Mutex::new(Default::default()));
        let mut engine = unavailable_engine(path, shared.clone());
        engine.committed_tail.buffer = "literal".to_string();
        engine.committed_tail.last_input_at = Some(Instant::now());
        {
            let mut state = shared.lock().expect("TD-121 unsealed shared state");
            state.active_path = Some(path.to_string());
            state.handoff_tail_buffer = "literal".to_string();
            state.handoff_tail_epoch = engine.committed_tail.epoch;
        }

        WindowInteraction::finish_focus_out(&mut engine);

        assert!(engine.committed_tail.buffer.is_empty());
        let state = shared.lock().expect("TD-121 cleared shared state");
        assert!(state.active_path.is_none());
        assert!(state.handoff_tail_buffer.is_empty());
    }
}

#[cfg(test)]
mod td120_atomic_owner_tests {
    use super::*;
    use lay::config::LayConfig;
    use std::sync::{Arc, Barrier, Mutex};

    fn config() -> LayConfig {
        LayConfig {
            auto_replace: false,
            auto_switch_layout: false,
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        }
    }

    fn engine(path: &str, shared: super::super::protocol::Shared) -> LayIbusEngine {
        LayIbusEngine::new(path.to_string(), shared, false, true, config())
    }

    fn envelope(transaction: u64, focus_epoch: u64) -> AtomicEnvelope {
        (transaction, 2, 12, focus_epoch, 5, 13, vec![8; 32])
    }

    fn prepare_atomic_space(engine: &mut LayIbusEngine, transaction: u64, focus_epoch: u64) {
        // FocusIn reloads the installed configuration. Restore this isolated
        // fixture's deterministic IME settings before exercising the producer.
        engine.config = config();
        let proposal = zbus::block_on(engine.process_atomic_key_event(
            super::super::protocol::KEY_SPACE,
            65,
            0,
            envelope(transaction, focus_epoch),
            super::super::atomic::td120_test_atomic_capability(),
            (0, 0, Vec::new()),
        ))
        .expect("real atomic Space proposal");
        assert_eq!(proposal.0, super::super::output::PROPOSAL_FRAME_READY);
        assert_eq!(proposal.1.iter().filter(|(tag, _)| *tag == 1).count(), 1);
    }

    #[test]
    fn td120_atomic_foreign_owner_and_real_aba_callbacks_reject_stale_settlement() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine_a = engine("/td120/atomic/a", shared.clone());
        let mut engine_b = engine("/td120/atomic/b", shared.clone());
        engine_a.focus_in();
        engine_a.push_tail_char('x');
        prepare_atomic_space(&mut engine_a, 401, 71);
        super::super::atomic::td120_test_defer_reverted_feedback_on_pending(&engine_a);

        engine_b.focus_in();
        engine_b.push_tail_char('b');
        assert!(engine_b.arm_current_word_autocorrect_suppression());
        let foreign_owner = zbus::block_on(engine_a.process_atomic_key_event(
            super::super::protocol::KEY_LEFT_SHIFT,
            42,
            0,
            envelope(402, 71),
            super::super::atomic::td120_test_atomic_capability(),
            (2, 401, vec![9; 32]),
        ))
        .expect("foreign-owner receipt");
        assert_eq!(
            foreign_owner.0,
            super::super::output::PROPOSAL_NATIVE_UNHANDLED
        );
        assert_eq!(
            shared.lock().expect("shared state").active_path.as_deref(),
            Some("/td120/atomic/b")
        );
        let shared_guard = shared
            .lock()
            .expect("shared state")
            .autocorrect_suppression
            .clone();
        assert!(matches!(
            shared_guard,
            Some(super::super::protocol::AutocorrectSuppression::CurrentWord(
                current_word
            )) if current_word.owner_lease_identity
                == engine_b.client_context.runtime_owner_lease_identity
        ));
        assert_eq!(
            *engine_a
                .atomic
                .settlement_feedback_events
                .lock()
                .expect("atomic feedback events"),
            ["censored"]
        );
        assert!(engine_a.atomic.deferred_learning_actions.is_empty());

        engine_a.focus_in();
        engine_a.push_tail_char('y');
        prepare_atomic_space(&mut engine_a, 403, 72);
        engine_b.focus_in();
        engine_a.focus_in();

        let aba = zbus::block_on(engine_a.process_atomic_key_event(
            super::super::protocol::KEY_LEFT_SHIFT,
            42,
            0,
            envelope(404, 72),
            super::super::atomic::td120_test_atomic_capability(),
            (2, 403, vec![9; 32]),
        ))
        .expect("ABA receipt");
        assert_eq!(aba.0, super::super::output::PROPOSAL_NATIVE_UNHANDLED);
        assert!(aba.1.is_empty());
        assert!(!engine_a.committed_tail.buffer.ends_with(' '));
    }

    #[test]
    fn td120_atomic_capture_refuses_owner_changed_by_focus_in_before_snapshot() {
        let shared = Arc::new(Mutex::new(Default::default()));
        let mut engine_a = engine("/td120/atomic/admission-a", shared.clone());
        let mut engine_b = engine("/td120/atomic/admission-b", shared.clone());
        engine_a.focus_in();
        engine_a.push_tail_char('a');

        let start = Arc::new(Barrier::new(2));
        let finished = Arc::new(Barrier::new(2));
        let hook_start = start.clone();
        let hook_finished = finished.clone();
        engine_a.atomic.before_capture = Some(Arc::new(move || {
            hook_start.wait();
            hook_finished.wait();
        }));
        let callback = std::thread::spawn(move || {
            start.wait();
            engine_b.focus_in();
            engine_b.push_tail_char('b');
            assert!(engine_b.arm_current_word_autocorrect_suppression());
            finished.wait();
            engine_b
        });

        let proposal = zbus::block_on(engine_a.process_atomic_key_event(
            super::super::protocol::KEY_SPACE,
            65,
            0,
            envelope(405, 73),
            super::super::atomic::td120_test_atomic_capability(),
            (0, 0, Vec::new()),
        ))
        .expect("owner-checked atomic admission");
        let engine_b = callback.join().expect("FocusIn callback");

        assert_eq!(proposal.0, super::super::output::PROPOSAL_NATIVE_UNHANDLED);
        assert!(proposal.1.is_empty());
        let state = shared.lock().expect("shared state");
        assert_eq!(state.active_path.as_deref(), Some(engine_b.path.as_str()));
        assert_eq!(state.handoff_tail_buffer, "b");
        assert!(matches!(
            state.autocorrect_suppression.as_ref(),
            Some(super::super::protocol::AutocorrectSuppression::CurrentWord(
                current_word
            )) if current_word.owner_lease_identity
                == engine_b.client_context.runtime_owner_lease_identity
        ));
        drop(state);

        let stale_receipt = zbus::block_on(engine_a.process_atomic_key_event(
            super::super::protocol::KEY_LEFT_SHIFT,
            42,
            0,
            envelope(406, 73),
            super::super::atomic::td120_test_atomic_capability(),
            (2, 405, vec![9; 32]),
        ))
        .expect("receipt for refused admission");
        assert_eq!(
            stale_receipt.0,
            super::super::output::PROPOSAL_NATIVE_UNHANDLED
        );
        assert_eq!(
            shared.lock().expect("shared state").handoff_tail_buffer,
            "b"
        );
    }
}

impl LayIbusEngine {
    fn observe_atomic_space_gesture(&mut self, keyval: u32, state: u32) -> bool {
        use super::protocol::{has_input_modifier, KEY_SPACE};
        let pressed = is_key_press(state);
        let gesture = &mut self.layout_gesture;
        if keyval != KEY_SPACE
            || has_input_modifier(state)
            || gesture.shift_active
            || gesture.alt_completion_active
        {
            if pressed {
                gesture.space_cancelled |= gesture.space_pressed;
                gesture.last_space_release_at = None;
            }
            if keyval == KEY_SPACE && !pressed {
                gesture.space_pressed = false;
                gesture.space_cancelled = false;
                gesture.last_space_release_at = None;
            }
            return false;
        }
        if pressed {
            if gesture.space_pressed {
                gesture.space_cancelled = true;
                gesture.last_space_release_at = None;
            } else if gesture.last_space_release_at.is_some_and(|at| {
                Instant::now().duration_since(at)
                    > Duration::from_millis(self.config.shift_window_ms)
            }) {
                gesture.last_space_release_at = None;
            }
            gesture.space_pressed = true;
            return false;
        }
        let tapped = std::mem::take(&mut gesture.space_pressed) && !gesture.space_cancelled;
        gesture.space_cancelled = false;
        let now = Instant::now();
        let double = tapped && gesture.last_space_release_at.is_some();
        gesture.last_space_release_at = (tapped && !double).then_some(now);
        double
    }

    fn observe_daemon_owned_legacy_shift(&mut self, keyval: u32, keycode: u32, state: u32) -> bool {
        let pressed = is_key_press(state);
        self.layout_gesture.shift_active = pressed;
        self.layout_gesture.shift_pressed_at = None;
        self.layout_gesture.last_shift_release_at = None;
        if pressed {
            self.layout_gesture.shift_used_as_modifier = false;
            if self.layout_gesture.alt_completion_active {
                self.layout_gesture.alt_used_as_modifier = true;
                self.layout_gesture.shift_used_as_modifier = true;
                return false;
            }
        } else {
            self.layout_gesture.shift_used_as_modifier = false;
        }
        self.trace_key("shift_observed_daemon_owner", keyval, keycode, false, None);
        false
    }

    async fn process_atomic_shift_gesture(
        &mut self,
        output: &mut EngineOutput<'_, '_>,
        keyval: u32,
        state: u32,
    ) -> fdo::Result<bool> {
        debug_assert!(self.atomic.speculation);
        let pressed = is_key_press(state);
        self.layout_gesture.shift_active = pressed;
        if pressed {
            self.layout_gesture.shift_used_as_modifier = false;
            if self.layout_gesture.alt_completion_active {
                self.layout_gesture.alt_used_as_modifier = true;
                self.layout_gesture.shift_used_as_modifier = true;
                return Ok(self.toggle_layout_from_modifier_hotkey());
            }
        }

        let gesture_key = configured_atomic_double_shift_key(&self.config.trigger, keyval);
        if pressed {
            self.layout_gesture.shift_pressed_at = gesture_key.then(Instant::now);
            if !gesture_key {
                self.layout_gesture.last_shift_release_at = None;
            }
        } else {
            let now = Instant::now();
            let tapped = gesture_key
                && self.layout_gesture.shift_pressed_at.take().is_some()
                && !self.layout_gesture.shift_used_as_modifier;
            let double_tapped = tapped
                && self
                    .layout_gesture
                    .last_shift_release_at
                    .is_some_and(|released_at| {
                        now.duration_since(released_at)
                            <= Duration::from_millis(self.config.shift_window_ms)
                    });
            self.layout_gesture.shift_used_as_modifier = false;
            self.layout_gesture.last_shift_release_at = tapped.then_some(now);
            if double_tapped {
                self.layout_gesture.last_shift_release_at = None;
                if self
                    .manual_toggle_active_text_target(output)
                    .await?
                    .is_some()
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(crate) async fn process_key_event_with_output(
        &mut self,
        output: &mut EngineOutput<'_, '_>,
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> fdo::Result<bool> {
        self.prepare_observed_restoration_key(keyval, keycode, state, output.is_legacy());
        self.prepare_native_restoration_key(keyval, keycode, state, output.is_legacy());
        if is_key_press(state) {
            self.layout_gesture
                .native_letter_release_focus
                .remove(&keycode);
        }
        if !self.client_context.managed_input {
            self.revoke_managed_word_start_before_client_key();
            return Ok(false);
        }
        if self.atomic.speculation
            && self.live_composition_enabled()
            && configured_atomic_double_shift_key(&self.config.trigger, super::protocol::KEY_SPACE)
            && self.observe_atomic_space_gesture(keyval, state)
        {
            let paired_release = self.consume_handled_release(keycode);
            self.clear_pending_ime_auto_undo("double_space_literal_projection");
            let target = self.manual_toggle_active_text_target(output).await?;
            return Ok(target.is_some() || paired_release);
        }
        if !is_key_press(state) && self.consume_handled_release(keycode) {
            self.trace_key("managed_release", keyval, keycode, true, None);
            return Ok(true);
        }
        // This protected legacy branch is observation-only even when the
        // configured text backend changed. Lifecycle/non-Shift input owns
        // composition cleanup; a queued Shift cannot mutate the word.
        if is_shift_key(keyval) && !self.atomic.speculation {
            if !is_key_press(state)
                && self.layout_gesture.shift_active
                && !self.layout_gesture.shift_used_as_modifier
                && configured_atomic_double_shift_key(&self.config.trigger, keyval)
            {
                self.sample_terminal_editor();
            }
            return Ok(self.observe_daemon_owned_legacy_shift(keyval, keycode, state));
        }
        if !self.live_composition_enabled() {
            if self.has_live_composition_state() {
                self.clear_preedit(output).await?;
                self.reset_for_ibus_focus_change();
            }
            self.revoke_managed_word_start_before_client_key();
            self.trace_key("composition_disabled", keyval, keycode, false, None);
            return Ok(false);
        }
        if is_shift_key(keyval) {
            return self
                .process_atomic_shift_gesture(output, keyval, state)
                .await;
        }
        if is_key_press(state) && !self.atomic.speculation {
            use super::tail_memory::ExactReplayPress;

            let exact_replay = self.process_exact_replay_press(keyval, keycode, state);
            if exact_replay != ExactReplayPress::Inactive {
                if self.composition.pending_passthrough_preedit_clear {
                    self.clear_preedit(output).await?;
                    self.composition.pending_passthrough_preedit_clear = false;
                }
                let handled = exact_replay != ExactReplayPress::Native;
                self.remember_handled_press(keycode, handled);
                if exact_replay == ExactReplayPress::HeldBoundary {
                    if let Err(error) = self
                        .dispatch_held_replay_boundary(output, keycode, state)
                        .await
                    {
                        self.cancel_held_replay_boundary();
                        return Err(error);
                    }
                }
                self.trace_key(
                    if exact_replay == ExactReplayPress::HeldBoundary {
                        "exact_replay_held_boundary"
                    } else if handled {
                        "exact_replay_rejected"
                    } else {
                        "exact_replay_native"
                    },
                    keyval,
                    keycode,
                    handled,
                    self.passthrough_visible_char(keyval, keycode),
                );
                if !handled {
                    self.revoke_managed_word_start_before_client_key();
                }
                return Ok(handled);
            }
        }
        if is_key_press(state) {
            self.layout_gesture.last_shift_release_at = None;
        }
        if is_accept_completion_with_space_key(keyval) {
            let pressed = is_key_press(state);
            if pressed {
                self.layout_gesture.alt_completion_active = true;
                let retired = self.retire_pending_precognition(output).await?;
                self.layout_gesture.alt_used_as_modifier =
                    self.layout_gesture.shift_active || retired;
                if self.layout_gesture.shift_active {
                    self.layout_gesture.shift_used_as_modifier = true;
                    if self.atomic.speculation {
                        let handled = self.toggle_layout_from_modifier_hotkey();
                        if !handled {
                            self.revoke_managed_word_start_before_client_key();
                        }
                        return Ok(handled);
                    }
                    self.revoke_managed_word_start_before_client_key();
                    return Ok(false);
                }
                // A pure Alt/level-modifier edge has not edited client text.
                // The following non-modifier key retains its normal admission
                // and shortcut checks; VNC may wrap every letter in AltGr.
                return Ok(false);
            }
            if self.layout_gesture.alt_completion_active
                && !self.layout_gesture.alt_used_as_modifier
            {
                self.layout_gesture.alt_completion_active = false;
                let handled = self.accept_completion_with_space(output).await?;
                self.retire_legacy_word_preedit_ownership_if_empty();
                if !handled {
                    self.revoke_managed_word_start_before_client_key();
                }
                return Ok(handled);
            }
            let paired_modifier = self.layout_gesture.alt_completion_active
                && self.layout_gesture.alt_used_as_modifier;
            self.layout_gesture.alt_completion_active = false;
            self.layout_gesture.alt_used_as_modifier = false;
            if !paired_modifier {
                self.revoke_managed_word_start_before_client_key();
            }
            return Ok(false);
        }
        if !is_key_press(state) {
            let paired_native_letter = self
                .layout_gesture
                .native_letter_release_focus
                .remove(&keycode)
                == Some(self.client_context.focus_serial);
            if paired_native_letter
                && !has_command_modifier(state)
                && self.uses_native_terminal_input()
                && self.capture_space_autocorrect_frame_identity().is_some()
            {
                // The native letter was observed at press. This paired release
                // adds no text; Space still must match its complete frame.
                return Ok(false);
            }
            self.revoke_managed_word_start_before_client_key();
            return Ok(false);
        }
        self.layout_gesture.last_shift_release_at = None;
        if self.layout_gesture.shift_active {
            self.layout_gesture.shift_used_as_modifier = true;
        }
        if self.layout_gesture.alt_completion_active {
            self.layout_gesture.alt_used_as_modifier = true;
        }
        let handled = self
            .process_pressed_key(output, keyval, keycode, state)
            .await?;
        self.remember_handled_press(keycode, handled);
        if !handled
            && !has_command_modifier(state)
            && self.uses_native_terminal_input()
            && self
                .physical_char(keyval, keycode)
                .is_some_and(|ch| ch.is_alphabetic() && self.committed_tail.buffer.ends_with(ch))
        {
            let releases = &mut self.layout_gesture.native_letter_release_focus;
            if releases.len() >= 16 {
                releases.clear();
            }
            releases.insert(keycode, self.client_context.focus_serial);
        }
        Ok(handled)
    }
}

fn configured_atomic_double_shift_key(trigger: &str, keyval: u32) -> bool {
    match trigger {
        "double-lshift" => keyval == KEY_LEFT_SHIFT,
        "double-space" => keyval == super::protocol::KEY_SPACE,
        _ => false,
    }
}

#[cfg(test)]
mod causal_precondition_tests {
    use super::LayIbusEngine;
    use crate::output::{AtomicEffectBuilder, EngineOutput, PROPOSAL_NATIVE_UNHANDLED};
    use crate::protocol::SharedState;
    use crate::protocol::{KEY_LEFT_SHIFT, KEY_RIGHT_SHIFT, RELEASE_MASK};
    use lay::config::LayConfig;
    use std::sync::{Arc, Mutex};

    #[test]
    fn physical_double_shift_owner_legacy_route_is_observation_only() {
        let config = LayConfig {
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        };
        let mut engine = LayIbusEngine::new(
            "/engine/legacy-double-shift".to_string(),
            Arc::new(Mutex::new(SharedState::default())),
            false,
            true,
            config,
        );
        engine.composition.buffer = "ghbdtn".to_string();
        engine.composition.cursor = engine.composition.buffer.chars().count();
        engine.committed_tail.buffer = "prefix ghbdtn".to_string();

        for keyval in [KEY_LEFT_SHIFT, KEY_RIGHT_SHIFT] {
            for _ in 0..4 {
                for state in [0, RELEASE_MASK] {
                    let mut builder = AtomicEffectBuilder::default();
                    let mut output = EngineOutput::atomic(&mut builder);
                    let handled = zbus::block_on(engine.process_key_event_with_output(
                        &mut output,
                        keyval,
                        42,
                        state,
                    ))
                    .expect("legacy Shift observation");

                    assert!(!handled);
                    assert_eq!(
                        builder.finish(handled),
                        (PROPOSAL_NATIVE_UNHANDLED, Vec::new())
                    );
                }
            }
        }

        assert_eq!(engine.composition.buffer, "ghbdtn");
        assert_eq!(engine.committed_tail.buffer, "prefix ghbdtn");
        assert!(engine.layout_gesture.shift_pressed_at.is_none());
        assert!(engine.layout_gesture.last_shift_release_at.is_none());
    }

    #[test]
    fn physical_double_shift_owner_legacy_observation_has_no_cleanup_or_word_effect() {
        for backend in ["ime", "uinput"] {
            for managed in [false, true] {
                for (keyval, keycode) in [(KEY_LEFT_SHIFT, 42), (KEY_RIGHT_SHIFT, 54)] {
                    for state in [0, RELEASE_MASK] {
                        let config = LayConfig {
                            text_backend: backend.into(),
                            ..LayConfig::default()
                        };
                        let mut engine = LayIbusEngine::new(
                            "/engine/legacy-shift-observation".into(),
                            Arc::new(Mutex::new(SharedState::default())),
                            false,
                            true,
                            config,
                        );
                        engine.client_context.managed_input = managed;
                        engine.composition.buffer = "abc".into();
                        engine.composition.cursor = 3;
                        engine.composition.preedit_visible = true;
                        engine.composition.preedit_suffix = "def".into();
                        engine.committed_tail.buffer = "outside abc".into();
                        let epoch = engine.committed_tail.epoch;
                        let mut effects = AtomicEffectBuilder::default();
                        let handled = zbus::block_on(engine.process_key_event_with_output(
                            &mut EngineOutput::atomic(&mut effects),
                            keyval,
                            keycode,
                            state,
                        ))
                        .unwrap();
                        assert!(!handled, "{backend}, managed={managed}, state={state}");
                        assert_eq!(effects.finish(handled), (PROPOSAL_NATIVE_UNHANDLED, Vec::new()),
                            "legacy Shift cannot issue cleanup output: {backend}, managed={managed}");
                        assert_eq!(engine.composition.buffer, "abc");
                        assert_eq!(engine.composition.preedit_suffix, "def");
                        assert_eq!(engine.committed_tail.buffer, "outside abc");
                        assert_eq!(engine.committed_tail.epoch, epoch);
                    }
                }
            }
        }
    }

    #[test]
    fn physical_double_shift_owner_legacy_boundary_has_no_edit_capability() {
        let source = include_str!("ibus_interface.rs");
        let legacy_handler = source
            .split("fn observe_daemon_owned_legacy_shift")
            .nth(1)
            .expect("legacy Shift owner boundary")
            .split("async fn process_atomic_shift_gesture")
            .next()
            .expect("atomic Shift boundary");

        for forbidden in [
            "EngineOutput",
            "manual_toggle_active_text_target",
            "replace_committed_tail",
            "commit_text",
            "delete_surrounding_text",
        ] {
            assert!(
                !legacy_handler.contains(forbidden),
                "legacy Shift observer gained edit capability: {forbidden}"
            );
        }
    }
}

pub(crate) fn ibus_text_value_to_string(value: &Value<'_>) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.as_str().to_string()),
        Value::Structure(structure) => {
            let fields = structure.fields();
            match fields.get(2) {
                Some(Value::Str(text)) => Some(text.as_str().to_string()),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{configured_atomic_double_shift_key, ibus_text_value_to_string};
    use crate::protocol::{KEY_LEFT_SHIFT, KEY_RIGHT_SHIFT};
    use crate::text::make_ibus_text;
    use zbus::Variant as Value;

    #[test]
    fn atomic_space_window_is_decided_at_the_second_press() {
        use crate::engine::LayIbusEngine;
        use crate::protocol::{KEY_SPACE, RELEASE_MASK};
        use std::{
            sync::{Arc, Mutex},
            time::{Duration, Instant},
        };
        let mut engine = LayIbusEngine::new(
            "/space-window".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            lay::config::LayConfig::default(),
        );
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, 0));
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, RELEASE_MASK));
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, 0));
        engine.layout_gesture.last_space_release_at = Some(Instant::now() - Duration::from_secs(2));
        assert!(engine.observe_atomic_space_gesture(KEY_SPACE, RELEASE_MASK));
        engine.layout_gesture.last_space_release_at = Some(Instant::now() - Duration::from_secs(2));
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, 0));
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, RELEASE_MASK));
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, 0));
        assert!(
            !engine.observe_atomic_space_gesture(KEY_SPACE, 0),
            "repeat cancels held tap"
        );
        assert!(!engine.observe_atomic_space_gesture(KEY_SPACE, RELEASE_MASK));
    }

    #[test]
    fn double_shift_matches_only_two_left_shift_members() {
        assert!(configured_atomic_double_shift_key(
            "double-lshift",
            KEY_LEFT_SHIFT
        ));
        assert!(!configured_atomic_double_shift_key(
            "double-lshift",
            KEY_RIGHT_SHIFT
        ));
        assert!(!configured_atomic_double_shift_key(
            "double-ctrl",
            KEY_LEFT_SHIFT
        ));
    }

    #[test]
    fn parses_plain_string_surrounding_text() {
        assert_eq!(
            ibus_text_value_to_string(&Value::new("привет")),
            Some("привет".to_string())
        );
    }

    #[test]
    fn parses_ibus_text_surrounding_text() {
        let value = make_ibus_text("abc ghbdtn".to_string());

        assert_eq!(
            ibus_text_value_to_string(&value),
            Some("abc ghbdtn".to_string())
        );
    }
}
