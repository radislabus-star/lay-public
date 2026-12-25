//! Read-only presentation projection. None of these coordinates acknowledge a
//! field, authorize a key, or participate in an edit precondition.
use serde::Serialize;
use zbus::{fdo, Connection};

use super::context_admission::{ActivationOutcome, AdmissionToken, PendingHintActivation};
use super::engine::LayIbusEngine;
use super::output::EngineOutput;
use super::protocol::{BUS_NAME, BUS_PATH};

/// Optional rendering data, never a document or input authority.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct SuffixTextStyle {
    pub(crate) font_family: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum SuffixPresentation {
    Observed(SuffixTextStyle),
    FixedEditor {
        ktexteditor: bool,
        #[serde(skip)]
        activation: Box<AdmissionToken>,
    },
}

#[derive(Clone)]
pub(crate) struct HintCursorGeometry {
    rect: [i32; 4],
    focus_serial: u64,
    activation: Option<AdmissionToken>,
    pending: Option<PendingHintActivation>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct HintViewFrame {
    version: u8,
    stream: String,
    revision: String,
    owner: String,
    text: String,
    rect: Option<[i32; 4]>,
    monospace: bool,
    outlined: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    suffix_style: Option<SuffixPresentation>,
}

#[derive(Debug, Clone)]
pub(crate) struct HintViewBus {
    pub(crate) connection: Connection,
    frame: HintViewFrame,
    revision: u64,
    publication_failed: bool,
    // At most one observation. Dropping the current frame cancels its task.
    xim: Option<std::sync::Arc<zbus::Task<()>>>,
    // Keep at most one popup listener, tied to the published suffix.
    popup: Option<PopupObserver>,
}

#[derive(Debug, Clone)]
struct PopupObserver {
    id: std::sync::Arc<()>,
    revision: u64,
    task: std::sync::Arc<zbus::Task<()>>,
}

impl HintViewBus {
    pub(crate) fn new(connection: Connection) -> Self {
        let stream = connection
            .unique_name()
            .map(ToString::to_string)
            .unwrap_or_default();
        Self {
            connection,
            frame: HintViewFrame {
                version: 1,
                stream,
                revision: "0".into(),
                ..Default::default()
            },
            revision: 0,
            publication_failed: false,
            xim: None,
            popup: None,
        }
    }

    pub(crate) fn snapshot(&self) -> String {
        serde_json::to_string(&self.frame).expect("hint view contains serializable values")
    }

    pub(crate) fn offer_revision(&self, owner: &str) -> Option<u64> {
        (!self.publication_failed && self.frame.owner == owner && !self.frame.text.is_empty())
            .then_some(self.revision)
    }

    pub(crate) fn track_popup(&mut self, id: std::sync::Arc<()>, task: zbus::Task<()>) {
        self.popup = Some(PopupObserver {
            id,
            revision: self.revision,
            task: std::sync::Arc::new(task),
        });
    }

    pub(crate) fn take_popup(
        &mut self,
        owner: &str,
        id: &std::sync::Arc<()>,
    ) -> Option<std::sync::Arc<zbus::Task<()>>> {
        let watcher = self.popup.as_ref()?;
        if self.offer_revision(owner) != Some(watcher.revision)
            || !std::sync::Arc::ptr_eq(&watcher.id, id)
        {
            return None;
        }
        self.popup.take().map(|watcher| watcher.task)
    }

    fn advance_publication(&mut self, geometry_of: Option<u64>) {
        let previous = self.revision;
        self.revision = previous.saturating_add(1);
        self.frame.revision = self.revision.to_string();
        if let Some(watch) = self.popup.as_mut() {
            if geometry_of == Some(previous) && watch.revision == previous {
                watch.revision = self.revision;
            } else {
                self.popup = None;
            }
        }
    }
}

impl HintViewFrame {
    fn editor_activation(&self) -> Option<&AdmissionToken> {
        match self.suffix_style.as_ref()? {
            SuffixPresentation::FixedEditor { activation, .. } => Some(activation),
            SuffixPresentation::Observed(_) => None,
        }
    }

    // A withdrawn XIM spot can have the same empty rect as a pending read.
    fn refresh_xim(
        &self,
        active: Option<&str>,
        owner: &str,
        requested: bool,
        pending: bool,
    ) -> bool {
        (requested || pending)
            && active == Some(owner)
            && self.owner == owner
            && !self.text.is_empty()
    }

    #[cfg(test)]
    fn replace(
        &mut self,
        active: Option<&str>,
        owner: &str,
        text: String,
        rect: Option<[i32; 4]>,
        monospace: bool,
        outlined: bool,
    ) -> bool {
        self.replace_with_style(active, owner, text, rect, monospace, outlined, None)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one owner-checked frame updates text, geometry and optional typography together"
    )]
    fn replace_with_style(
        &mut self,
        active: Option<&str>,
        owner: &str,
        text: String,
        rect: Option<[i32; 4]>,
        monospace: bool,
        outlined: bool,
        suffix_style: Option<SuffixPresentation>,
    ) -> bool {
        // A late old-engine clear cannot remove the new engine's projection.
        if (text.is_empty() && self.owner != owner) || (!text.is_empty() && active != Some(owner)) {
            return false;
        }
        let text = if text.chars().count() <= 512 && !text.chars().any(char::is_control) {
            text
        } else {
            String::new()
        };
        let rect = if text.is_empty() { None } else { rect };
        let outlined = outlined && rect.is_some();
        // A geometry update may lag the suffix or temporarily lose its
        // rectangle. Never carry the editor style into a different client.
        let suffix_style = suffix_style.filter(|style| match style {
            SuffixPresentation::Observed(_) => rect.is_some(),
            SuffixPresentation::FixedEditor { .. } => !text.is_empty() && !monospace && !outlined,
        });
        if self.owner == owner
            && self.text == text
            && self.rect == rect
            && self.monospace == monospace
            && self.outlined == outlined
            && self.suffix_style == suffix_style
        {
            return false;
        }
        self.owner = owner.to_owned();
        self.text = text;
        self.rect = rect;
        self.monospace = monospace;
        self.outlined = outlined;
        self.suffix_style = suffix_style;
        true
    }
}

// A delayed read or focus notification may update only its own revision.
// The existing frame still owns all text, stream and field identity.
async fn set_xim_rect(
    state: &std::sync::Weak<std::sync::Mutex<crate::protocol::SharedState>>,
    expected: u64,
    rect: Option<[i32; 4]>,
) -> Option<u64> {
    let (connection, payload, revision) = {
        let shared = state.upgrade()?;
        let mut shared = shared.lock().ok()?;
        let active = shared.active_path.clone();
        let view = shared.hint_view.as_mut()?;
        if view.revision != expected
            || view.frame.text.is_empty()
            || (rect.is_some() && active.as_deref() != Some(&view.frame.owner))
        {
            return None;
        }
        view.frame.rect = rect;
        view.frame.monospace = rect.is_some();
        view.revision = view.revision.saturating_add(1);
        view.frame.revision = view.revision.to_string();
        (view.connection.clone(), view.snapshot(), view.revision)
    };
    let failed = connection
        .emit_signal(
            None::<&str>,
            BUS_PATH,
            BUS_NAME,
            "InlineHintV1",
            &(payload,),
        )
        .await
        .is_err();
    let shared = state.upgrade()?;
    let mut shared = shared.lock().ok()?;
    let view = shared.hint_view.as_mut()?;
    if view.revision != revision {
        return None;
    }
    view.publication_failed = failed;
    Some(revision)
}

impl LayIbusEngine {
    pub(crate) async fn prepare_inline_terminal_hint(
        &mut self,
        output: &mut EngineOutput<'_, '_>,
        hint: &str,
    ) -> fdo::Result<()> {
        if !hint.is_empty()
            && self.uses_native_terminal_input()
            && self.composition.buffer.is_empty()
            && !self.composition.preedit_visible
        {
            // Native PTY rendering can follow the last key-time cursor
            // report. Existing terminal lifecycle wake remains unchanged.
            if self
                .current_cursor_rect()
                .and_then(|rect| self.kde_terminal_hint_cell(rect))
                .is_none()
            {
                self.client_context.hint_cursor_geometry = None;
            }
            let result = output.hide_preedit_text().await;
            self.finish_inline_hint_publication(result)?;
        }
        Ok(())
    }

    pub(crate) fn remember_hint_geometry(&mut self, x: i32, y: i32, width: i32, height: i32) {
        // XIM may give only the lower-left point. Keep it attached to the
        // existing activation, never expose it as a valid cursor rectangle.
        let point = width == 0
            && height == 0
            && (x, y) != (0, 0)
            && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde;
        self.client_context.hint_cursor_geometry = ((height > 0 || point)
            && height <= 512
            && (0..=4096).contains(&width)
            && x.abs_diff(0) <= 100_000
            && y.abs_diff(0) <= 100_000)
            .then(|| {
                std::sync::Arc::new(HintCursorGeometry {
                    rect: [x, y, width, height],
                    focus_serial: self.client_context.focus_serial,
                    activation: self.live_context_token(),
                    pending: self
                        .context_admission
                        .as_ref()
                        .and_then(|admission| admission.pending_hint_activation(&self.path)),
                })
            });
    }

    pub(crate) fn current_hint_rect(&self) -> Option<[i32; 4]> {
        if let Some(rect) = self.native_document_hint_rect() {
            return rect;
        }
        let rect = self.current_cursor_rect()?;
        self.kde_project_terminal_hint(rect)
    }

    pub(crate) fn current_cursor_rect(&self) -> Option<[i32; 4]> {
        self.active_hint_geometry().filter(|rect| rect[3] > 0)
    }

    pub(crate) fn kde_xim_hint_point(&self) -> Option<[i32; 2]> {
        match self.active_hint_geometry()? {
            [x, y, 0, 0] if self.live_context_token().is_some() => Some([x, y]),
            _ => None,
        }
    }

    fn active_hint_geometry(&self) -> Option<[i32; 4]> {
        let geometry = self.client_context.hint_cursor_geometry.as_ref()?;
        if geometry.focus_serial != self.client_context.focus_serial {
            return None;
        }
        match (&geometry.activation, self.live_context_token().as_ref()) {
            (Some(old), Some(current)) if old.shares_input_activation(current) => {
                Some(geometry.rect)
            }
            (None, None) if !self.context_admission_required => Some(geometry.rect),
            _ => None,
        }
    }

    pub(crate) fn install_pending_hint_geometry(
        &mut self,
        before_serial: u64,
        outcome: &ActivationOutcome,
    ) {
        let preserves = self
            .client_context
            .hint_cursor_geometry
            .as_ref()
            .is_some_and(|geometry| {
                geometry.focus_serial == before_serial
                    && geometry.pending.as_ref().is_some_and(|pending| {
                        self.context_admission.as_ref().is_some_and(|admission| {
                            admission.activation_preserves_hint_geometry(pending, outcome)
                        })
                    })
            });
        if preserves {
            let activation = self.live_context_token();
            let geometry = std::sync::Arc::make_mut(
                self.client_context.hint_cursor_geometry.as_mut().unwrap(),
            );
            geometry.focus_serial = self.client_context.focus_serial;
            geometry.activation = activation;
            geometry.pending = None;
        }
    }

    /// None means the isolated output transport has no session view publisher.
    /// Runtime never retries this publication through document composition.
    pub(crate) async fn publish_inline_hint(
        &self,
        text: String,
        fixed_editor: bool,
    ) -> Option<fdo::Result<()>> {
        self.publish_inline_frame(text, fixed_editor, None).await
    }

    async fn publish_inline_frame(
        &self,
        mut text: String,
        fixed_editor: bool,
        geometry_of: Option<u64>,
    ) -> Option<fdo::Result<()>> {
        // Test/isolated transports have no session renderer and must not
        // perform any native display read.
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_ref()?;
        let mut geometry_failure = None;
        let (rect, suffix_style) = if text.is_empty() {
            (None, None)
        } else {
            match Box::pin(self.kde_firefox_owned_hint_presentation()).await {
                None => (
                    self.current_hint_rect(),
                    if fixed_editor {
                        self.live_context_token().map(|activation| {
                            SuffixPresentation::FixedEditor {
                                ktexteditor: true,
                                activation: Box::new(activation),
                            }
                        })
                    } else {
                        None
                    },
                ),
                // Only the authenticated KDE Firefox adapter supplies this
                // optional typography. Other clients retain their style.
                Some(Ok((rect, style))) => (Some(rect), Some(SuffixPresentation::Observed(style))),
                Some(Err(reason)) => {
                    // Withdraw the old frame before retiring this hint's
                    // selectability through finish_inline_hint_publication.
                    text.clear();
                    geometry_failure = Some(reason);
                    (None, None)
                }
            }
        };
        let monospace = self.has_proven_terminal_input();
        let projection = if rect.is_none() && !text.is_empty() {
            self.kde_xim_hint_point()
                .and_then(|point| self.kde_wezterm_projection(point, &text))
        } else {
            None
        };
        let (connection, payload, revision) = {
            let mut state = self.shared.lock().expect("lay ime state poisoned");
            let active = state.active_path.clone();
            let view = state.hint_view.as_mut()?;
            if geometry_of
                .is_some_and(|expected| view.revision != expected || view.frame.owner != self.path)
            {
                return Some(Ok(()));
            }
            let same_offer = geometry_of.filter(|_| {
                !text.is_empty() && view.frame.text == text && !view.publication_failed
            });
            let changed = view.frame.replace_with_style(
                active.as_deref(),
                &self.path,
                text,
                rect,
                monospace,
                false,
                suffix_style,
            );
            let refresh_point = view.frame.refresh_xim(
                active.as_deref(),
                &self.path,
                projection.is_some(),
                view.xim.is_some(),
            );
            if !changed && !view.publication_failed && !refresh_point {
                return Some(Ok(()));
            }
            view.xim = None;
            view.advance_publication(same_offer);
            (view.connection.clone(), view.snapshot(), view.revision)
        };
        let result = connection
            .emit_signal(
                None::<&str>,
                BUS_PATH,
                BUS_NAME,
                "InlineHintV1",
                &(payload,),
            )
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))
            .and_then(|()| match geometry_failure {
                Some(reason) => Err(fdo::Error::Failed(reason.into())),
                None => Ok(()),
            });
        if let Some(view) = self
            .shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_mut()
        {
            if view.revision == revision {
                view.publication_failed = result.is_err();
                if let Some(projection) = projection.filter(|_| result.is_ok()) {
                    let state = std::sync::Arc::downgrade(&self.shared);
                    let task = connection.executor().spawn(
                        async move {
                            let Some(frame) = projection.await else {
                                return;
                            };
                            let Some(shown) =
                                set_xim_rect(&state, revision, Some(frame.rect)).await
                            else {
                                return;
                            };
                            frame.invalidated().await;
                            set_xim_rect(&state, shown, None).await;
                        },
                        "lay-xim-suffix",
                    );
                    view.xim = Some(std::sync::Arc::new(task));
                }
            }
        }
        Some(result)
    }

    /// A cursor update belongs to the new field. Only withdraw the frame
    /// seen before the focus callback, never a later offer on the same path.
    pub(crate) fn departing_inline_offer(&self) -> Option<u64> {
        let state = self.shared.lock().expect("lay ime state poisoned");
        let view = state.hint_view.as_ref()?;
        (view.frame.owner == self.path && !view.frame.text.is_empty()).then_some(view.revision)
    }

    pub(crate) async fn withdraw_departed_inline_offer(
        &self,
        departing: Option<u64>,
    ) -> fdo::Result<()> {
        if let Some(revision) = departing {
            // The empty publication cancels the existing popup and XIM
            // observers without reading, committing or restoring any text.
            if let Some(result) =
                Box::pin(self.publish_inline_frame(String::new(), false, Some(revision))).await
            {
                result?;
            }
        }
        Ok(())
    }

    pub(crate) async fn refresh_inline_hint_geometry(&mut self) -> fdo::Result<()> {
        let current = {
            let state = self.shared.lock().expect("lay ime state poisoned");
            state
                .hint_view
                .as_ref()
                .filter(|view| view.frame.owner == self.path)
                .map(|view| {
                    let fixed_editor = view
                        .frame
                        .editor_activation()
                        .is_some_and(|origin| self.live_context_token().as_ref() == Some(origin));
                    (view.frame.text.clone(), fixed_editor, view.revision)
                })
        };
        if let Some((text, fixed_editor, revision)) = current {
            if let Some(result) =
                Box::pin(self.publish_inline_frame(text, fixed_editor, Some(revision))).await
            {
                self.finish_inline_hint_publication(result)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_list_follows_only_geometry_of_the_same_offer() {
        use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
        use std::sync::Arc;
        let (_adapter, _grant, connection) = ContextAdmissionAdapter::test_established(
            "/test/geometry",
            "/org/freedesktop/IBus/InputContext_geometry",
            WordCompleteness::UnknownStart,
            17,
        );
        let observer = || {
            connection
                .executor()
                .spawn(std::future::pending::<()>(), "popup-test")
        };
        let mut view = HintViewBus::new(connection.clone());
        assert!(view.frame.replace(
            Some("a"),
            "a",
            "вет".into(),
            Some([0, 5, 0, 20]),
            false,
            false
        ));
        view.advance_publication(None);
        let id = Arc::new(());
        view.track_popup(id.clone(), observer());
        let previous = view.revision;
        assert!(view.frame.replace(
            Some("a"),
            "a",
            "вет".into(),
            Some([32, 5, 0, 20]),
            false,
            false
        ));
        view.advance_publication(Some(previous));
        assert!(view.take_popup("b", &id).is_none());
        assert!(view.take_popup("a", &Arc::new(())).is_none());
        view.publication_failed = true;
        assert!(view.take_popup("a", &id).is_none());
        view.publication_failed = false;
        assert!(view.take_popup("a", &id).is_some());
        assert!(view.take_popup("a", &id).is_none());
        view.track_popup(id.clone(), observer());
        view.advance_publication(Some(previous));
        assert!(view.take_popup("a", &id).is_none());
        view.track_popup(id.clone(), observer());
        view.advance_publication(None);
        assert!(view.take_popup("a", &id).is_none());
    }

    #[test]
    fn suffix_style_tracks_current_owner_and_same_text_font_changes() {
        let mut frame = HintViewFrame::default();
        let rect = Some([100, 100, 0, 22]);
        let style = Some(SuffixPresentation::Observed(SuffixTextStyle {
            font_family: Some("Observed Font".into()),
        }));
        assert!(frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            style.clone()
        ));
        assert_eq!(
            frame.suffix_style, style,
            "Firefox suffix style must follow current hint frame"
        );
        assert!(!frame.outlined);
        assert_eq!(
            serde_json::to_value(&frame).unwrap()["suffix_style"],
            serde_json::json!({"font_family": "Observed Font"})
        );
        assert!(!frame.replace_with_style(
            Some("a"),
            "old",
            String::new(),
            None,
            false,
            false,
            None
        ));
        assert_eq!(frame.suffix_style, style);
        let changed = Some(SuffixPresentation::Observed(SuffixTextStyle {
            font_family: Some("Changed Font".into()),
        }));
        assert!(frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            changed.clone()
        ));
        assert_eq!(frame.suffix_style, changed);
        assert!(!frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            changed
        ));
        use crate::context_admission::*;
        let epoch = ConnectionGeneration(11);
        let mut reducer: ContextAdmissionReducer<u64> = ContextAdmissionReducer::new(
            epoch,
            GlobalEngineMode::Verified,
            GlobalProfile::Lay(EngineProfile::new("lay-us").unwrap()),
        );
        reducer
            .establish_source(
                EnginePath::new("/engine/source").unwrap(),
                ContextKey::new(epoch, "/context").unwrap(),
                WordCompleteness::KnownStart,
                6,
            )
            .unwrap();
        let activation = reducer.admission_token().unwrap();
        let fixed = Some(SuffixPresentation::FixedEditor {
            ktexteditor: true,
            activation: Box::new(activation.clone()),
        });
        for geometry in [None, rect, None, rect] {
            assert!(frame.replace_with_style(
                Some("a"),
                "a",
                "вет".into(),
                geometry,
                false,
                false,
                fixed.clone()
            ));
            assert_eq!(frame.editor_activation(), Some(&activation));
        }
        assert_eq!(
            serde_json::to_value(&frame).unwrap()["suffix_style"],
            serde_json::json!({"ktexteditor": true})
        );
        assert!(frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            true,
            false,
            fixed.clone()
        ));
        assert!(frame.editor_activation().is_none());
        assert!(frame.replace_with_style(Some("a"), "a", "вет".into(), rect, false, false, fixed));
        assert!(frame.replace_with_style(Some("b"), "b", "вет".into(), rect, true, false, None));
        assert!(frame.suffix_style.is_none());
        assert!(serde_json::to_value(&frame)
            .unwrap()
            .get("suffix_style")
            .is_none());
        assert!(frame.replace_with_style(Some("b"), "b", String::new(), None, true, false, style));
        assert!(frame.suffix_style.is_none());
    }

    #[test]
    fn late_owner_clear_cannot_hide_new_hint() {
        let mut frame = HintViewFrame::default();
        assert!(frame.replace(
            Some("a"),
            "a",
            "етка".into(),
            Some([1, 2, 0, 20]),
            false,
            false
        ));
        assert!(frame.replace(
            Some("b"),
            "b",
            "верка".into(),
            Some([3, 4, 1, 20]),
            false,
            false
        ));
        assert!(!frame.replace(Some("b"), "a", String::new(), None, false, false));
        assert_eq!(frame.text, "верка");
        assert!(!frame.replace(Some("b"), "a", "старое".into(), None, false, false));
        assert!(frame.replace(Some("b"), "b", String::new(), None, false, false));
        assert!(frame.text.is_empty());
        assert_eq!(frame.rect, None);
    }

    #[test]
    fn projection_is_bounded_and_geometry_is_not_fabricated() {
        let mut frame = HintViewFrame::default();
        assert!(frame.replace(Some("a"), "a", "роверка".into(), None, false, false));
        assert!(frame.refresh_xim(Some("a"), "a", true, false));
        assert!(!frame.replace(Some("a"), "a", "роверка".into(), None, false, false));
        assert!(frame.refresh_xim(Some("a"), "a", false, true));
        assert!(!frame.refresh_xim(Some("b"), "a", false, true));
        assert!(!frame.refresh_xim(Some("b"), "b", true, true));
        assert!(!frame.refresh_xim(Some("a"), "a", false, false));
        assert_eq!(frame.rect, None);
        assert!(frame.replace(
            Some("a"),
            "a",
            "ы".repeat(513),
            Some([1, 2, 0, 20]),
            false,
            false
        ));
        assert!(frame.text.is_empty());
        assert_eq!(frame.rect, None);
        assert!(!frame.replace(Some("a"), "a", "bad\ntext".into(), None, false, false));
    }

    #[test]
    fn suffix_outline_is_presentation_only_and_cannot_leak_between_owners() {
        let mut frame = HintViewFrame::default();
        let rect = Some([100, 100, 0, 22]);
        assert!(frame.replace(Some("a"), "a", "вет".into(), rect, false, false));
        assert!(!frame.outlined);
        assert!(frame.replace(Some("a"), "a", "вет".into(), rect, false, true));
        assert!(frame.outlined);
        assert_eq!(serde_json::to_value(&frame).unwrap()["outlined"], true);
        assert!(!frame.replace(Some("a"), "old", String::new(), None, false, false));
        assert!(frame.outlined);
        assert_eq!(frame.text, "вет");
        assert!(frame.replace(Some("b"), "b", "вет".into(), rect, true, false));
        assert!(!frame.outlined);
        assert_eq!(frame.text, "вет");
        assert!(frame.replace(Some("b"), "b", String::new(), None, true, true));
        assert!(!frame.outlined);
        assert_eq!(frame.rect, None);
    }

    #[test]
    fn cursor_geometry_expires_on_focus_change_and_rejects_invalid_rectangles() {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Default::default(),
            true,
            true,
            lay::config::LayConfig::default(),
        );
        engine.context_admission_required = false;
        engine.remember_hint_geometry(-30, 12, 0, 20);
        assert_eq!(engine.current_hint_rect(), Some([-30, 12, 0, 20]));
        engine.client_context.focus_serial += 1;
        assert_eq!(engine.current_hint_rect(), None);
        for rect in [[0, 0, 1, 0], [i32::MIN, 0, 1, 20], [0, 0, -1, 20]] {
            engine.remember_hint_geometry(rect[0], rect[1], rect[2], rect[3]);
            assert_eq!(engine.current_hint_rect(), None);
        }
    }
}
