//! A blank GNOME field can authorize a V3 layout switch, never a word edit.
use crate::context_admission::LayoutIntentToken;
use crate::engine::LayIbusEngine;
use crate::window_interaction::{desktop, native_document, IBUS_INPUT_PURPOSE_TERMINAL};
use lay::desktop::LayoutBackend;
use std::time::{Duration, Instant};

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Observation {
    Blank,
    NoProof,
    Invalidated,
}

impl Observation {
    fn from_read(result: Result<(), &'static str>) -> Self {
        match result {
            Ok(()) => Self::Blank,
            Err(
                "native_field_changed"
                | "native_field_state"
                | "native_private_or_terminal"
                | "native_field_peer",
            ) => Self::Invalidated,
            Err(_) => Self::NoProof,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
enum LocalView {
    Unreported,
    MissingAfterCallback,
    Empty,
    LineBreak,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Probe {
    intent: LayoutIntentToken,
    view: LocalView,
    focus_serial: u64,
    owner_lease: u64,
    observation_revision: u64,
    layout_generation: u64,
    tail_epoch: u64,
}

impl Probe {
    pub(super) fn capture(engine: &LayIbusEngine) -> Option<Self> {
        if engine.config.active_layout_backend() != LayoutBackend::Gnome
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
        {
            return None;
        }
        Self::idle_field(engine)
    }

    fn idle_field(engine: &LayIbusEngine) -> Option<Self> {
        let context = &engine.client_context;
        if engine.config.trigger != "double-lshift"
            || engine.atomic.speculation
            || !engine.committed_tail.buffer.is_empty()
            || engine.layout_gesture.pending_manual_toggle
            || engine.layout_gesture.pending_manual_refresh_at.is_some()
            || context.native_document_binding.is_some()
            || context.content_purpose == IBUS_INPUT_PURPOSE_TERMINAL
            || engine.uses_native_terminal_input()
            || !engine.manual_layout_state_settled()
        {
            return None;
        }
        // Fresh, empty controls can omit SetSurroundingText entirely. Absence
        // only permits the read. A contradictory snapshot precludes it.
        let view = match (
            context.surrounding_text_callback_observed,
            context.surrounding_text_snapshot.as_ref(),
        ) {
            (false, None) => LocalView::Unreported,
            // A focus reset removes the snapshot, but the callback flag
            // belongs to the engine. A previous callback is not field data.
            (true, None) if context.surrounding_text_supported => LocalView::MissingAfterCallback,
            (true, Some(s)) if s.cursor_pos == 0 && s.anchor_pos == 0 => match s.text.as_str() {
                "" => LocalView::Empty,
                // Chrome can expose an HTML BR through IBus. Only the native
                // role, attributes and codepoint can confirm that exception.
                "\n" => LocalView::LineBreak,
                _ => return None,
            },
            _ => return None,
        };
        Some(Self {
            view,
            intent: engine.live_layout_intent_token()?,
            focus_serial: context.focus_serial,
            owner_lease: context.runtime_owner_lease_identity,
            observation_revision: context.surrounding_observation_revision,
            layout_generation: engine.layout_gesture.layout_generation,
            tail_epoch: engine.committed_tail.epoch,
        })
    }

    pub(super) async fn confirm(&self) -> Observation {
        let deadline = Instant::now() + Duration::from_millis(80);
        let result = native_document::bounded(deadline, async {
            let before = desktop::focused_window_until(LayoutBackend::Gnome, deadline)
                .await
                .ok_or("native_missing_window")?;
            let field = native_document::confirm_gnome_empty_field(
                before.clone(),
                self.view == LocalView::LineBreak,
            )
            .await;
            if Observation::from_read(field) == Observation::Invalidated {
                return field;
            }
            if desktop::focused_window_until(LayoutBackend::Gnome, deadline)
                .await
                .as_ref()
                != Some(&before)
            {
                return Err("native_field_changed");
            }
            field
        })
        .await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_manual_toggle_empty","status":"{}"}}"#,
                result.as_ref().err().copied().unwrap_or("confirmed")
            ));
        }
        Observation::from_read(result)
    }
}

#[cfg(test)]
#[path = "empty_layout/tests.rs"]
mod tests;
