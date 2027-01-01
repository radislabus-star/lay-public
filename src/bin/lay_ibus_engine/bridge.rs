use zbus::fdo;
use zbus::{interface, Connection};

use super::context_admission::ContextAdmissionAdapter;
use super::protocol::Shared;
use crate::bridge_policy::should_suppress_next_autocorrect;

#[derive(Clone)]
pub(crate) struct LayImeBridge {
    pub(crate) ibus_connection: Connection,
    pub(crate) shared: Shared,
    pub(crate) context_admission_required: bool,
    pub(crate) admission: Option<ContextAdmissionAdapter>,
}

#[interface(name = "io.github.radislabus_star.LayIme")]
impl LayImeBridge {
    #[zbus(name = "ControlVoiceV1")]
    async fn control_voice_v1(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] session: &Connection,
        action: String,
    ) -> String {
        self.voice_panel(session, header.sender().map(|name| name.as_str()), &action)
            .await
    }

    #[zbus(name = "ControlVoiceGestureV1")]
    async fn control_voice_gesture_v1(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] session: &Connection,
        action: String,
        attempt: u64,
        desktop: (String, String),
    ) -> bool {
        self.voice_gesture(
            session,
            header.sender().map(|name| name.as_str()),
            &action,
            attempt,
            desktop,
        )
        .await
    }

    #[zbus(signal, name = "VoiceStateV1")]
    pub(crate) async fn voice_state_v1(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        state: &str,
    ) -> zbus::Result<()>;

    /// Read-only display material, never a field or application receipt.
    #[zbus(name = "InlineHintSnapshotV1")]
    fn inline_hint_snapshot_v1(&self) -> String {
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_ref()
            .map(|view| view.snapshot())
            .unwrap_or_default()
    }

    /// Reload only the saved presentation of a future suffix. The caller
    /// provides a file revision, never a path, text or a field identity.
    #[zbus(name = "RefreshHintAppearanceV1")]
    async fn refresh_hint_appearance_v1(&self, digest: String) -> String {
        self.refresh_hint_appearance(digest).await.to_owned()
    }

    #[zbus(name = "ObservedIbusEngine")]
    pub(crate) async fn observed_ibus_engine(&self) -> fdo::Result<String> {
        super::observed_ibus_engine::read(&self.ibus_connection).await
    }

    #[zbus(name = "Ping")]
    fn ping(&self) -> String {
        let state = self.shared.lock().expect("lay ime state poisoned");
        match state.active_path.as_deref() {
            Some(path) => format!("lay-ibus-engine-rs focused {path}"),
            None => "lay-ibus-engine-rs no-focus".to_string(),
        }
    }

    #[zbus(name = "Focused")]
    fn focused(&self) -> bool {
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .active_path
            .is_some()
    }

    #[zbus(name = "OwnsActiveText")]
    async fn owns_active_text(&self) -> fdo::Result<bool> {
        self.owns_active_text_inner().await
    }

    #[zbus(name = "InputState")]
    async fn input_state(&self) -> fdo::Result<String> {
        self.input_state_inner().await
    }

    #[zbus(name = "VisibleTailV1")]
    async fn visible_tail_v1(&self) -> fdo::Result<(String, String, bool)> {
        self.visible_tail_v1_inner().await
    }

    #[zbus(name = "VisibleTailV2")]
    async fn visible_tail_v2(&self) -> fdo::Result<(String, String, bool, u64, String)> {
        self.visible_tail_v2_inner().await
    }

    #[zbus(name = "VisibleTailV3")]
    async fn visible_tail_v3(&self) -> fdo::Result<(String, String, bool, u64, String, String)> {
        self.visible_tail_v3_inner().await
    }

    #[zbus(name = "VisibleTailV4")]
    async fn visible_tail_v4(
        &self,
    ) -> fdo::Result<(String, String, bool, u64, String, String, bool)> {
        self.visible_tail_v4_inner().await
    }

    #[zbus(name = "CanReplaceCommittedTail")]
    async fn can_replace_committed_tail(&self, backspaces: u32) -> fdo::Result<bool> {
        self.can_replace_committed_tail_inner(backspaces).await
    }

    #[zbus(name = "CompleteFragmentWordModeV1")]
    async fn complete_fragment_word_mode_v1(
        &self,
        expected_suffix: String,
        expected_epoch: u64,
        expected_path: String,
        expected_is_ru: bool,
        target_is_ru: bool,
    ) -> fdo::Result<bool> {
        self.complete_fragment_word_mode_inner(
            expected_suffix,
            expected_epoch,
            expected_path,
            expected_is_ru,
            target_is_ru,
        )
        .await
    }

    #[zbus(name = "SuppressNextAutocorrect")]
    async fn suppress_next_autocorrect(&self) -> fdo::Result<bool> {
        self.suppress_next_autocorrect_inner().await
    }

    #[zbus(name = "SuppressNextAutocorrectV2")]
    async fn suppress_next_autocorrect_v2(
        &self,
        expected_suffix: String,
        expected_epoch: u64,
        expected_path: String,
        expected_layout_is_ru: bool,
    ) -> fdo::Result<bool> {
        self.suppress_next_autocorrect_v2_inner(
            expected_suffix,
            expected_epoch,
            expected_path,
            expected_layout_is_ru,
        )
        .await
    }

    #[zbus(name = "NativeReplayProcessedV1")]
    async fn native_replay_processed_v1(
        &self,
        expected_epoch: u64,
        expected_path: String,
        expected_layout_is_ru: bool,
    ) -> fdo::Result<bool> {
        self.native_replay_processed_v1_inner(expected_epoch, expected_path, expected_layout_is_ru)
            .await
    }

    #[zbus(name = "CancelExactManualToggleSuppressionV2")]
    async fn cancel_exact_manual_toggle_suppression_v2(
        &self,
        expected_epoch: u64,
        expected_path: String,
    ) -> fdo::Result<bool> {
        self.cancel_exact_manual_toggle_suppression_v2_inner(expected_epoch, expected_path)
            .await
    }

    #[zbus(name = "CancelExactManualToggleHandoffV2")]
    async fn cancel_exact_manual_toggle_handoff_v2(
        &self,
        expected_epoch: u64,
        expected_path: String,
    ) -> bool {
        self.cancel_exact_manual_toggle_handoff_v2_inner(expected_epoch, expected_path)
            .await
    }

    #[zbus(name = "ManualToggle")]
    async fn manual_toggle(&self) -> fdo::Result<bool> {
        self.manual_toggle_inner().await
    }

    #[zbus(name = "ManualToggleV2")]
    async fn manual_toggle_v2(&self) -> fdo::Result<(bool, bool)> {
        self.manual_toggle_v2_inner().await
    }

    #[zbus(name = "ManualToggleV3")]
    async fn manual_toggle_v3(&self) -> fdo::Result<(u8, bool)> {
        self.manual_toggle_v3_inner().await
    }

    #[zbus(name = "ReplaceTail")]
    async fn replace_tail(&self, backspaces: u32, text: String) -> fdo::Result<bool> {
        self.replace_tail_inner(backspaces, text, false, None, None)
            .await
    }

    #[zbus(name = "ReplaceTailV2")]
    async fn replace_tail_v2(
        &self,
        backspaces: u32,
        text: String,
        kind: String,
    ) -> fdo::Result<bool> {
        self.replace_tail_inner(
            backspaces,
            text,
            should_suppress_next_autocorrect(&kind),
            None,
            None,
        )
        .await
    }

    #[zbus(name = "ReplaceTailV3")]
    async fn replace_tail_v3(
        &self,
        backspaces: u32,
        text: String,
        kind: String,
        expected_original_tail: String,
    ) -> fdo::Result<bool> {
        self.replace_tail_inner(
            backspaces,
            text,
            should_suppress_next_autocorrect(&kind),
            Some(expected_original_tail),
            None,
        )
        .await
    }

    #[zbus(name = "ReplaceTailV4")]
    async fn replace_tail_v4(
        &self,
        backspaces: u32,
        text: String,
        kind: String,
        expected_original_tail: String,
        expected_epoch: u64,
        expected_focus: String,
    ) -> fdo::Result<bool> {
        self.replace_tail_inner(
            backspaces,
            text,
            should_suppress_next_autocorrect(&kind),
            Some(expected_original_tail),
            Some((expected_epoch, expected_focus)),
        )
        .await
    }
}
