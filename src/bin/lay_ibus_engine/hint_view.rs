//! Read-only presentation projection. None of these coordinates acknowledge a
//! field, authorize a key, or participate in an edit precondition.
use serde::Serialize;
use zbus::{fdo, Connection};

use super::context_admission::{ActivationOutcome, AdmissionToken, PendingHintActivation};
use super::engine::LayIbusEngine;
use super::output::EngineOutput;
use super::protocol::{BUS_NAME, BUS_PATH};
use crate::kde::display::GtkHintStyle;

/// A successful signal can also withdraw an offer that cannot be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InlinePublication {
    Submitted,
    Withheld,
}

/// Optional rendering data, never a document or input authority.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct SuffixTextStyle {
    pub(crate) font_family: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum SuffixPresentation {
    Observed(SuffixTextStyle),
    GtkEntry {
        gtk: GtkHintStyle,
        #[serde(skip)]
        activation: Box<AdmissionToken>,
    },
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
    #[serde(skip_serializing_if = "Option::is_none")]
    paint: Option<lay::config::HintPaint>,
}

// Private witness from the original, bounded KWin offer. This never travels
// over D-Bus or enters the input authority.
#[derive(Clone, Debug)]
pub(crate) struct GtkHintWindow {
    pub(crate) identity: String,
    pub(crate) pid: u32,
    pub(crate) activation: AdmissionToken,
    pub(crate) surface: Option<(u32, u32)>,
}

impl GtkHintWindow {
    fn same_source(&self, previous: &Self) -> bool {
        self.pid == previous.pid
            && self.identity == previous.identity
            && self
                .activation
                .shares_input_activation(&previous.activation)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct HintViewBus {
    pub(crate) connection: Connection,
    frame: HintViewFrame,
    revision: u64,
    publication_failed: bool,
    displayed: Option<bool>,
    // The paint-only reply can race a focus callback that has captured
    // the previous wire revision. It never replaces the underlying offer.
    gtk_refinement_of: Option<u64>,
    // Only uninterrupted, horizontal geometry publications of the same
    // GTK offer may finish the one sample issued at this revision.
    gtk_motion_from: Option<u64>,
    gtk_delivery: Option<std::sync::Arc<event_listener::Event>>,
    gtk_attempt: Option<Box<GtkHintWindow>>,
    // At most one observation. Dropping the current frame cancels its task.
    observation: Option<PresentationTask>,
    // Keep at most one popup listener, tied to the published suffix.
    popup: Option<PopupObserver>,
}

#[derive(Debug, Clone)]
struct PresentationTask {
    _task: std::sync::Arc<crate::transport_task::Task>,
    xim: bool,
}

enum DisplaySample {
    Xim(Option<[i32; 4]>),
    Gtk(
        AdmissionToken,
        GtkHintStyle,
        super::context_admission::ContextAdmissionAdapter,
    ),
}

#[derive(Debug, Clone)]
struct PopupObserver {
    id: std::sync::Arc<()>,
    revision: u64,
    task: std::sync::Arc<crate::transport_task::Task>,
}

// A private observation of an existing projection. No text or edit request
// crosses this channel. zbus filters the sender against the current owner.
pub(crate) async fn observe_kde_display(shared: crate::protocol::Shared, bus: Connection) {
    use futures_lite::StreamExt;
    const DISPLAY: &str = "io.github.radislabus_star.LayKdeTray.PrivateDisplay";
    let observe = async {
        let proxy = zbus::Proxy::new(
            &bus,
            DISPLAY,
            "/io/github/radislabus_star/LayKdeTray/PrivateDisplay",
            DISPLAY,
        )
        .await?;
        let dbus = zbus::fdo::DBusProxy::new(&bus).await?;
        let mut owners = dbus
            .receive_name_owner_changed_with_args(&[(0, DISPLAY)])
            .await?;
        let mut painted = proxy.receive_signal("Painted").await?;
        loop {
            let Some(message) = futures_lite::future::or(
                async {
                    owners.next().await.map(|change| {
                        Err(change
                            .args()
                            .map_or(true, |args| args.old_owner().as_ref().is_some()))
                    })
                },
                async { painted.next().await.map(Ok) },
            )
            .await
            else {
                break;
            };
            let mut state = shared.lock().expect("lay ime state poisoned");
            let Some(view) = state.hint_view.as_mut() else {
                break;
            };
            let message = match message {
                Ok(message) => message,
                Err(had_owner) => {
                    view.display_owner_changed(had_owner);
                    continue;
                }
            };
            let header = message.header();
            if header.destination().map(|name| name.as_str()) != Some(view.frame.stream.as_str()) {
                continue;
            }
            if let Ok((stream, owner, revision, shown)) =
                message
                    .body()
                    .deserialize::<(String, String, String, bool)>()
            {
                view.observe_display(&stream, &owner, &revision, shown);
            }
        }
        Ok::<(), zbus::Error>(())
    };
    let _ = observe.await;
    if let Some(view) = shared
        .lock()
        .expect("lay ime state poisoned")
        .hint_view
        .as_mut()
    {
        view.display_owner_changed(true);
    }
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
            displayed: None,
            gtk_refinement_of: None,
            gtk_motion_from: None,
            gtk_delivery: None,
            gtk_attempt: None,
            observation: None,
            popup: None,
        }
    }

    fn apply_sample(
        &mut self,
        active: Option<&str>,
        expected: u64,
        sample: DisplaySample,
    ) -> Option<()> {
        let follows_motion = matches!(&sample, DisplaySample::Gtk(token, ..)
            if self.gtk_motion_from == Some(expected)
                && self.gtk_delivery.is_none()
                && !self.publication_failed
                && self.gtk_attempt.as_deref().is_some_and(|old| &old.activation == token));
        if (self.revision != expected && !follows_motion)
            || self.frame.text.is_empty()
            || (!matches!(sample, DisplaySample::Xim(None)) && active != Some(&self.frame.owner))
        {
            return None;
        }
        match sample {
            DisplaySample::Xim(rect) => {
                self.gtk_refinement_of = None;
                self.frame.rect = rect;
                self.frame.monospace = rect.is_some();
            }
            DisplaySample::Gtk(activation, gtk, admission) => {
                if self.frame.monospace
                    || self.frame.outlined
                    || self.frame.rect.is_none()
                    || self.frame.suffix_style.is_some()
                    || self.popup.is_some()
                    || activation.owner_path() != self.frame.owner
                    // Waiting for geometry must not extend an input activation.
                    || !admission.revalidate(&activation)
                {
                    return None;
                }
                // A concurrent departure captured this latest geometry,
                // not necessarily the revision that started the sample.
                self.gtk_motion_from = None;
                self.gtk_refinement_of = Some(self.revision);
                self.frame.suffix_style = Some(SuffixPresentation::GtkEntry {
                    gtk,
                    activation: Box::new(activation),
                });
            }
        }
        self.displayed = None;
        self.revision = self.revision.saturating_add(1);
        self.frame.revision = self.revision.to_string();
        Some(())
    }

    // A clear is final for this revision, even if an old paint follows it.
    pub(crate) fn display_owner_changed(&mut self, had_owner: bool) {
        if had_owner {
            self.displayed = Some(false);
        }
    }

    pub(crate) fn observe_display(
        &mut self,
        stream: &str,
        owner: &str,
        revision: &str,
        shown: bool,
    ) {
        if self.displayed != Some(false)
            && stream == self.frame.stream
            && owner == self.frame.owner
            && revision == self.frame.revision
            && !self.frame.text.is_empty()
            && self.frame.rect.is_some()
        {
            self.displayed = Some(shown);
        }
    }

    pub(crate) fn snapshot(&self) -> String {
        serde_json::to_string(&self.frame).expect("hint view contains serializable values")
    }

    pub(crate) fn offer_revision(&self, owner: &str) -> Option<u64> {
        (!self.publication_failed && self.frame.owner == owner && !self.frame.text.is_empty())
            .then_some(self.revision)
    }

    pub(crate) fn track_popup(
        &mut self,
        id: std::sync::Arc<()>,
        task: crate::transport_task::Task,
    ) {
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
    ) -> Option<std::sync::Arc<crate::transport_task::Task>> {
        let watcher = self.popup.as_ref()?;
        if self.offer_revision(owner) != Some(watcher.revision)
            || !std::sync::Arc::ptr_eq(&watcher.id, id)
        {
            return None;
        }
        self.popup.take().map(|watcher| watcher.task)
    }

    // A row consumes its one attempt on publication, even on failure or
    // cancellation. Horizontal caret movement cannot retry an observation.
    pub(crate) fn gtk_attempt_on_row(
        &self,
        rect: [i32; 4],
        token: &AdmissionToken,
    ) -> Option<&GtkHintWindow> {
        let old = self.gtk_attempt.as_deref()?;
        (self.frame.owner == token.owner_path()
            && !self.frame.text.is_empty()
            && self.frame.rect?[1..] == rect[1..]
            && old.activation.shares_input_activation(token))
        .then_some(old)
    }

    pub(crate) fn gtk_sample_anchor(
        &self,
        rect: [i32; 4],
        token: &AdmissionToken,
        expected: u64,
    ) -> Option<[i32; 4]> {
        let old = self.gtk_attempt_on_row(rect, token)?;
        if self.publication_failed
            || (self.revision != expected && self.gtk_motion_from != Some(expected))
            || &old.activation != token
        {
            return None;
        }
        self.frame.rect
    }

    fn finish_gtk_delivery(&mut self) {
        if let Some(done) = self.gtk_delivery.take() {
            done.notify(usize::MAX);
        }
    }

    fn advance_publication(&mut self, geometry_of: Option<u64>) {
        self.finish_gtk_delivery();
        self.gtk_refinement_of = None;
        let previous = self.revision;
        // Publication already removed the row witness on withdrawal, row
        // change or activation change. Only geometry can carry the task.
        if geometry_of == Some(previous)
            && self.gtk_attempt.is_some()
            && self.observation.as_ref().is_some_and(|job| !job.xim)
            && self.frame.suffix_style.is_none()
            && !self.publication_failed
        {
            self.gtk_motion_from.get_or_insert(previous);
            self.gtk_delivery = Some(std::sync::Arc::new(event_listener::Event::new()));
        } else {
            self.gtk_motion_from = None;
            self.observation = None;
        }
        self.displayed = None;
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
            SuffixPresentation::Observed(_) | SuffixPresentation::GtkEntry { .. } => None,
        }
    }

    // Typography belongs only to a still-visible offer on this row. It
    // conveys no observation of the contents or permission to write.
    fn gtk_style_on_row(
        &self,
        owner: &str,
        rect: [i32; 4],
        current: &AdmissionToken,
    ) -> Option<SuffixPresentation> {
        let style = self.suffix_style.as_ref()?;
        let SuffixPresentation::GtkEntry { activation, .. } = style else {
            return None;
        };
        (self.owner == owner
            && !self.text.is_empty()
            && self.rect?[1..] == rect[1..]
            && activation.shares_input_activation(current))
        .then(|| style.clone())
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
        self.replace_with_style(active, owner, text, rect, monospace, outlined, None, None)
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
        paint: Option<lay::config::HintPaint>,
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
        let paint = paint.filter(|_| !text.is_empty());
        // A geometry update may lag the suffix or temporarily lose its
        // rectangle. Never carry the editor style into a different client.
        let suffix_style = suffix_style.filter(|style| match style {
            SuffixPresentation::Observed(_) => rect.is_some(),
            SuffixPresentation::GtkEntry { .. } => rect.is_some() && !monospace && !outlined,
            SuffixPresentation::FixedEditor { .. } => !text.is_empty() && !monospace && !outlined,
        });
        if self.owner == owner
            && self.text == text
            && self.rect == rect
            && self.monospace == monospace
            && self.outlined == outlined
            && self.suffix_style == suffix_style
            && self.paint == paint
        {
            return false;
        }
        self.owner = owner.to_owned();
        self.text = text;
        self.rect = rect;
        self.monospace = monospace;
        self.outlined = outlined;
        self.suffix_style = suffix_style;
        self.paint = paint;
        true
    }
}

// Delayed samples follow only their own offer. XIM requires the exact
// revision. A GTK sample can follow that offer through horizontal motion.
// The existing frame still owns all text, stream and field identity.
async fn refine_projection(
    state: &std::sync::Weak<std::sync::Mutex<crate::protocol::SharedState>>,
    expected: u64,
    sample: DisplaySample,
) -> Option<u64> {
    let (connection, payload, revision) = loop {
        // Only the asynchronous reply waits, never the input handler.
        // A successful repaint cannot mask a failed geometry publication.
        let delivered = {
            let shared = state.upgrade()?;
            let mut shared = shared.lock().ok()?;
            let active = shared.active_path.clone();
            let view = shared.hint_view.as_mut()?;
            if let Some(done) = view.gtk_delivery.as_ref().filter(|_| {
                matches!(sample, DisplaySample::Gtk(..)) && view.gtk_motion_from == Some(expected)
            }) {
                done.listen()
            } else {
                view.apply_sample(active.as_deref(), expected, sample)?;
                break (view.connection.clone(), view.snapshot(), view.revision);
            }
        };
        delivered.await;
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
        self.publish_inline_frame(text, fixed_editor, None, None)
            .await
            .map(|result| result.map(|_| ()))
    }

    pub(crate) async fn publish_inline_frame(
        &self,
        mut text: String,
        fixed_editor: bool,
        geometry_of: Option<u64>,
        gtk_window: Option<GtkHintWindow>,
    ) -> Option<fdo::Result<InlinePublication>> {
        // Test/isolated transports have no session renderer and must not
        // perform any native display read.
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_ref()?;
        let shell_view = self.gnome_terminal_suffix_view();
        let mut geometry_failure = None;
        let (rect, suffix_style) = if text.is_empty() {
            (None, None)
        } else if shell_view {
            (self.current_cursor_rect(), None)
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
        let projection = if !shell_view && rect.is_none() && !text.is_empty() {
            self.kde_xim_hint_point()
                .and_then(|point| self.kde_wezterm_projection(point, &text))
        } else {
            None
        };
        let publication = if !text.is_empty()
            && rect.is_none()
            && projection.is_none()
            && crate::kde::display::requires_direct_placement(self.config.active_layout_backend())
        {
            text.clear();
            InlinePublication::Withheld
        } else {
            InlinePublication::Submitted
        };
        let gtk = rect
            .filter(|_| !text.is_empty() && !monospace && !fixed_editor && suffix_style.is_none())
            .and_then(|rect| self.kde_gtk_hint_origin(rect).map(|origin| (rect, origin)));
        let (connection, payload, revision, request) = {
            let mut state = self.shared.lock().expect("lay ime state poisoned");
            let active = state.active_path.clone();
            let view = state.hint_view.as_mut()?;
            if geometry_of.is_some_and(|expected| {
                view.frame.owner != self.path
                    || (view.revision != expected && view.gtk_refinement_of != Some(expected))
            }) {
                return Some(Ok(InlinePublication::Submitted));
            }
            // Keep the old view stationary while a new prefix is pending.
            // Empty publications still withdraw unplaceable or departed views.
            if geometry_of.is_some()
                && self.composition.preedit_display_only_pending
                && !text.is_empty()
            {
                return Some(Ok(InlinePublication::Submitted));
            }
            let same_offer = geometry_of.filter(|_| {
                !text.is_empty() && view.frame.text == text && !view.publication_failed
            });
            let previous = gtk
                .as_ref()
                .and_then(|(rect, token)| view.gtk_attempt_on_row(*rect, token));
            // A geometry callback can retain an existing paint result but
            // cannot start an observation or introduce another GTK window.
            let origin = gtk_window.filter(|window| {
                gtk.as_ref()
                    .is_some_and(|(_, token)| token == &window.activation)
            });
            let continues = previous.is_some_and(|old| {
                same_offer.is_some()
                    || origin
                        .as_ref()
                        .is_some_and(|window| window.same_source(old))
            });
            let suffix_style = suffix_style.or_else(|| {
                let (rect, token) = gtk.as_ref()?;
                if !continues {
                    return None;
                }
                view.frame.gtk_style_on_row(&self.path, *rect, token)
            });
            let was_attempted = previous.is_some();
            let request = if was_attempted {
                None
            } else {
                origin.zip(rect)
            };
            // Same text and rectangle do not prove the same active client.
            // Retire a delayed task even when the new payload looks identical.
            let new_gtk_owner = active.as_deref() == Some(&self.path)
                && !text.is_empty()
                && (request.is_some()
                    || (!continues && view.gtk_attempt.is_some() && view.observation.is_some()));
            // Geometry retries can repaint a failed submission without
            // reviving its Tab authority or changing its original style.
            let paint = if geometry_of.is_some() && !text.is_empty() && view.frame.text == text {
                view.frame.paint
            } else {
                self.hint_appearance().map(|hint| hint.paint)
            };
            let changed = view.frame.replace_with_style(
                active.as_deref(),
                &self.path,
                text,
                rect,
                monospace,
                false,
                suffix_style,
                paint,
            );
            let refresh_point = view.frame.refresh_xim(
                active.as_deref(),
                &self.path,
                projection.is_some(),
                view.observation.as_ref().is_some_and(|job| job.xim),
            );
            if !changed && !view.publication_failed && !refresh_point && !new_gtk_owner {
                return Some(Ok(publication));
            }
            if !was_attempted {
                view.gtk_attempt = request
                    .as_ref()
                    .filter(|_| !view.frame.text.is_empty() && view.frame.owner == self.path)
                    .map(|(window, _)| Box::new(window.clone()));
            }
            view.advance_publication(same_offer);
            (
                view.connection.clone(),
                view.snapshot(),
                view.revision,
                request.filter(|_| view.gtk_attempt.is_some()),
            )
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
        let gtk = request
            .filter(|_| result.is_ok())
            .and_then(|(window, rect)| self.gtk_hint_sample(rect, window, revision));
        if let Some(view) = self
            .shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_mut()
        {
            if view.revision == revision {
                view.publication_failed = result.is_err();
                view.finish_gtk_delivery();
                if let Some(projection) = projection.filter(|_| result.is_ok()) {
                    let state = std::sync::Arc::downgrade(&self.shared);
                    let task = crate::transport_task::retain(
                        &connection,
                        async move {
                            let Some(frame) = projection.await else {
                                return;
                            };
                            let Some(shown) = refine_projection(
                                &state,
                                revision,
                                DisplaySample::Xim(Some(frame.rect)),
                            )
                            .await
                            else {
                                return;
                            };
                            frame.invalidated().await;
                            refine_projection(&state, shown, DisplaySample::Xim(None)).await;
                        },
                        "lay-xim-suffix",
                    );
                    view.observation = Some(PresentationTask {
                        _task: std::sync::Arc::new(task),
                        xim: true,
                    });
                } else if let Some(gtk) = gtk {
                    let state = std::sync::Arc::downgrade(&self.shared);
                    let task = crate::transport_task::retain(
                        &connection,
                        async move {
                            if let Some((origin, style, admission)) = gtk.await {
                                refine_projection(
                                    &state,
                                    revision,
                                    DisplaySample::Gtk(origin, style, admission),
                                )
                                .await;
                            }
                        },
                        "lay-gtk-suffix",
                    );
                    view.observation = Some(PresentationTask {
                        _task: std::sync::Arc::new(task),
                        xim: false,
                    });
                }
            }
        }
        Some(result.map(|()| publication))
    }

    // Only withhold an already admitted KDE offer. The current frame and
    // word checks remain mandatory independently of a presentation report.
    pub(crate) fn check_kde_hint_visibility(&self) -> Result<(), Option<u64>> {
        if !self.composition.auxiliary_visible
            || !crate::kde::display::requires_direct_placement(self.config.active_layout_backend())
        {
            return Ok(());
        }
        let state = self.shared.lock().expect("lay ime state poisoned");
        let Some(view) = state.hint_view.as_ref() else {
            return Err(None);
        };
        if state.active_path.as_deref() != Some(self.path.as_str()) {
            return Err(None);
        }
        let revision = view.offer_revision(&self.path);
        if revision.is_some() && view.displayed == Some(true) {
            Ok(())
        } else {
            Err(revision)
        }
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
                Box::pin(self.publish_inline_frame(String::new(), false, Some(revision), None))
                    .await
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
        if let Some((mut text, fixed_editor, revision)) = current {
            let terminal = self.gnome_terminal_presentation();
            if terminal {
                if !text.is_empty()
                    && (!self.uses_native_terminal_input()
                        || self
                            .current_cursor_rect()
                            .is_none_or(|r| !(5..=32).contains(&r[2])))
                {
                    self.withdraw_competing_hint();
                    text.clear();
                } else if self.composition.preedit_display_only_pending {
                    // A geometry update alone cannot move the old frame.
                    return Ok(());
                }
            }
            let hidden = text.is_empty();
            if let Some(result) =
                Box::pin(self.publish_inline_frame(text, fixed_editor, Some(revision), None)).await
            {
                self.finish_inline_frame(result)?;
                if hidden && terminal {
                    self.composition.auxiliary_visible = false;
                }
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
            crate::transport_task::retain(&connection, std::future::pending::<()>(), "popup-test")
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
    fn gtk_style_reply_during_focus_change_cannot_keep_departed_offer() {
        use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
        use std::sync::{Arc, Mutex};
        let path = "/test/gtk_departure";
        let (adapter, _grant, connection) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_gtk_departure",
            WordCompleteness::KnownStart,
            11,
        );
        let mut engine = LayIbusEngine::new(
            path.to_owned(),
            Arc::new(Mutex::new(Default::default())),
            false,
            true,
            lay::config::LayConfig::default(),
        );
        assert!(engine.bind_focus_path());
        assert!(engine.bind_focus_receipt("/a".into(), "gtk3-im:test".into()));
        let mut view = HintViewBus::new(connection);
        let rect = [55, 50, 0, 47];
        assert!(view
            .frame
            .replace(Some(path), path, "[вет]".into(), Some(rect), false, false));
        view.advance_publication(None);
        engine.shared.lock().unwrap().hint_view = Some(view);
        let departing = engine.departing_inline_offer().unwrap();
        let style = GtkHintStyle::for_entry(
            rect,
            [55, 59, 0, 30],
            std::collections::HashMap::from([
                ("family-name".into(), "Sans".into()),
                ("size".into(), "15".into()),
                ("weight".into(), "400".into()),
            ]),
        )
        .unwrap();
        {
            let mut state = engine.shared.lock().unwrap();
            let view = state.hint_view.as_mut().unwrap();
            view.apply_sample(
                Some(path),
                departing,
                DisplaySample::Gtk(adapter.current_token().unwrap(), style, adapter.clone()),
            )
            .unwrap();
            assert!(view.revision > departing);
        }
        // Exactly the same offer still exists. Only the renderer has changed.
        zbus::block_on(engine.withdraw_departed_inline_offer(Some(departing))).unwrap();
        assert_eq!(engine.departing_inline_offer(), None);
        // Reusing the same spelling at the same path creates a new offer.
        zbus::block_on(engine.publish_inline_hint("[вет]".to_owned(), false))
            .unwrap()
            .unwrap();
        let fresh = engine.departing_inline_offer().unwrap();
        zbus::block_on(engine.withdraw_departed_inline_offer(Some(departing))).unwrap();
        assert_eq!(engine.departing_inline_offer(), Some(fresh));
    }

    #[test]
    fn one_gtk_attempt_per_visible_row_even_without_a_reply() {
        use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
        let path = "/test/gtk_window";
        let (adapter, _grant, connection) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_gtk_window",
            WordCompleteness::KnownStart,
            11,
        );
        let token = adapter.current_token().unwrap();
        let other = GtkHintWindow {
            identity: "second".into(),
            pid: 24,
            activation: token.clone(),
            surface: None,
        };
        let mut view = HintViewBus::new(connection.clone());
        let rect = [55, 50, 0, 47];
        assert!(view
            .frame
            .replace(Some(path), path, "[вет]".into(), Some(rect), false, false));
        view.advance_publication(None);
        assert!(view.gtk_attempt_on_row(rect, &token).is_none());
        let original = GtkHintWindow {
            identity: "first".into(),
            pid: 23,
            ..other.clone()
        };
        view.gtk_attempt = Some(Box::new(original.clone()));
        let mut reused = original.clone();
        reused.pid = other.pid;
        assert!(!original.same_source(&reused));
        reused = original.clone();
        reused.identity.clone_from(&other.identity);
        assert!(!original.same_source(&reused));
        assert!(original.same_source(&original));
        let snapshot = view.snapshot();
        assert!(!snapshot.contains("first"));
        view.observation = Some(PresentationTask {
            _task: std::sync::Arc::new(crate::transport_task::retain(
                &connection,
                std::future::pending::<()>(),
                "held-gtk-sample",
            )),
            xim: false,
        });
        for (x, text) in [(66, "[ет]"), (79, "[т]")] {
            let at = [x, 50, 0, 47];
            assert!(view.gtk_attempt_on_row(at, &token).is_some());
            assert!(view
                .frame
                .replace(Some(path), path, text.into(), Some(at), false, false));
            view.observation = None;
            view.advance_publication(None);
            assert!(view.gtk_attempt_on_row(at, &token).is_some());
            assert!(view.gtk_attempt_on_row([x, 97, 0, 47], &token).is_none());
            assert!(view.frame.suffix_style.is_none());
        }
        let (next, _next_grant, _connection) = ContextAdmissionAdapter::test_established(
            "/test/another",
            "/org/freedesktop/IBus/InputContext_next",
            WordCompleteness::KnownStart,
            12,
        );
        assert!(view
            .gtk_attempt_on_row(rect, &next.current_token().unwrap())
            .is_none());
        assert!(view
            .frame
            .replace(None, path, String::new(), None, false, false));
        assert!(view.gtk_attempt_on_row(rect, &token).is_none());
    }

    #[test]
    fn gtk_metrics_belong_only_to_the_live_offer_and_row() {
        use crate::context_admission::{ContextAdmissionAdapter, WordCompleteness};
        let path = "/test/gtk_entry";
        let (adapter, _grant, connection) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_gtk",
            WordCompleteness::KnownStart,
            7,
        );
        let token = adapter.current_token().unwrap();
        let other = "/test/another";
        let rect = [55, 50, 0, 47];
        let sample = || {
            let style = GtkHintStyle::for_entry(
                rect,
                [54, 59, 0, 30],
                std::collections::HashMap::from([
                    ("family-name".into(), "Sans".into()),
                    ("size".into(), "15".into()),
                    ("weight".into(), "400".into()),
                ]),
            )
            .unwrap();
            DisplaySample::Gtk(token.clone(), style, adapter.clone())
        };
        let mut view = HintViewBus::new(connection);
        assert!(view
            .frame
            .replace(Some(path), path, "[вет]".into(), Some(rect), false, false));
        view.advance_publication(None);
        let start = view.revision;
        let before = view.snapshot();
        let (other_context, _other_grant, _peer) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_gtk_other",
            WordCompleteness::KnownStart,
            8,
        );
        // TD-405: a row may advance more than once while GTK replies.
        // Match the live offer, never restore its old anchor or its authority.
        for end_x in [67, 83] {
            let mut moving = view.clone();
            moving.gtk_attempt = Some(Box::new(GtkHintWindow {
                identity: "one".into(),
                pid: 21,
                activation: token.clone(),
                surface: Some((3, 5)),
            }));
            moving.observation = Some(PresentationTask {
                _task: std::sync::Arc::new(crate::transport_task::retain(
                    &view.connection,
                    std::future::pending::<()>(),
                    "held-gtk-motion",
                )),
                xim: false,
            });
            for x in [67, 83].into_iter().take_while(|x| *x <= end_x) {
                let previous = moving.revision;
                moving.frame.rect = Some([x, 50, 0, 47]);
                moving.advance_publication(Some(previous));
                assert!(moving.observation.is_some());
                // Before the geometry send settles no later reply may leapfrog it.
                assert!(moving.apply_sample(Some(path), start, sample()).is_none());
                if x == end_x {
                    // Simulate an in-flight reply crossing a failed geometry emit.
                    let state =
                        std::sync::Arc::new(std::sync::Mutex::new(crate::protocol::SharedState {
                            active_path: Some(path.into()),
                            hint_view: Some(moving.clone()),
                            ..Default::default()
                        }));
                    let weak = std::sync::Arc::downgrade(&state);
                    let mut reply = Box::pin(refine_projection(&weak, start, sample()));
                    assert!(
                        zbus::block_on(futures_lite::future::poll_once(reply.as_mut())).is_none()
                    );
                    {
                        let mut state = state.lock().unwrap();
                        let pending = state.hint_view.as_mut().unwrap();
                        assert!(pending.frame.suffix_style.is_none());
                        pending.publication_failed = true;
                        pending.finish_gtk_delivery();
                    }
                    assert_eq!(zbus::block_on(reply), None);
                }
                moving.finish_gtk_delivery();
            }
            let departing = moving.revision;
            assert_eq!(
                moving.gtk_sample_anchor(rect, &token, start),
                moving.frame.rect
            );
            assert!(moving
                .gtk_sample_anchor([55, 97, 0, 47], &token, start)
                .is_none());
            let mut stale = moving.clone();
            stale.publication_failed = true;
            assert!(stale.apply_sample(Some(path), start, sample()).is_none());
            stale.publication_failed = false;
            assert!(stale
                .apply_sample(Some(path), start, DisplaySample::Xim(None))
                .is_none());
            assert!(moving.apply_sample(Some(other), start, sample()).is_none());
            let mut departed = sample();
            if let DisplaySample::Gtk(_, _, admission) = &mut departed {
                *admission = other_context.clone();
            }
            assert!(moving.apply_sample(Some(path), start, departed).is_none());
            assert!(moving.apply_sample(Some(path), start, sample()).is_some());
            assert_eq!(moving.frame.rect, Some([end_x, 50, 0, 47]));
            assert_eq!(moving.frame.text, "[вет]");
            assert_eq!(moving.gtk_refinement_of, Some(departing));
            assert_eq!(moving.revision, departing + 1);
            assert!(moving.apply_sample(Some(path), start, sample()).is_none());
            stale.advance_publication(None);
            assert!(stale.observation.is_none());
            stale.frame.owner = other.into();
            stale.advance_publication(None);
            stale.frame.owner = path.into();
            assert!(stale.apply_sample(Some(path), start, sample()).is_none());
        }

        assert_eq!(view.apply_sample(Some(other), start, sample()), None);
        assert_eq!(view.snapshot(), before);
        view.apply_sample(Some(path), start, sample()).unwrap();
        let msg = serde_json::from_str::<serde_json::Value>(&view.snapshot()).unwrap();
        assert_eq!(msg["rect"], serde_json::json!(rect));
        assert_eq!(msg["text"], "[вет]");
        assert_eq!(msg["suffix_style"]["gtk"]["height"], 30);
        assert!(msg["suffix_style"].get("activation").is_none());
        assert_eq!(view.apply_sample(Some(path), start, sample()), None);
        assert!(view
            .frame
            .gtk_style_on_row(path, [67, 50, 0, 47], &token)
            .is_some());
        assert!(view
            .frame
            .gtk_style_on_row(path, [67, 78, 0, 47], &token)
            .is_none());
        assert!(view.frame.gtk_style_on_row(other, rect, &token).is_none());
        let shown = view.revision;
        assert!(view
            .frame
            .replace(None, path, String::new(), None, false, false));
        view.advance_publication(None);
        assert_eq!(view.apply_sample(Some(path), shown, sample()), None);
        assert!(view.frame.text.is_empty() && view.frame.suffix_style.is_none());
        assert!(view.frame.replace(
            Some(other),
            other,
            "другое".into(),
            Some(rect),
            false,
            false
        ));
        view.advance_publication(None);
        assert_eq!(
            view.apply_sample(Some(other), view.revision, sample()),
            None
        );
        assert!(view.frame.suffix_style.is_none());
        assert_eq!(view.frame.text, "другое");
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
            style.clone(),
            None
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
            None,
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
            changed.clone(),
            None
        ));
        assert_eq!(frame.suffix_style, changed);
        assert!(!frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            changed,
            None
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
                fixed.clone(),
                None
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
            fixed.clone(),
            None
        ));
        assert!(frame.editor_activation().is_none());
        assert!(frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            fixed,
            None
        ));
        assert!(frame.replace_with_style(
            Some("b"),
            "b",
            "вет".into(),
            rect,
            true,
            false,
            None,
            None
        ));
        assert!(frame.suffix_style.is_none());
        assert!(serde_json::to_value(&frame)
            .unwrap()
            .get("suffix_style")
            .is_none());
        assert!(frame.replace_with_style(
            Some("b"),
            "b",
            String::new(),
            None,
            true,
            false,
            style,
            None
        ));
        assert!(frame.suffix_style.is_none());
    }

    #[test]
    fn presentation_refreshes_the_same_offer_and_clears_with_its_owner() {
        let mut frame = HintViewFrame::default();
        let rect = Some([100, 108, 0, 22]);
        let config:lay::config::LayConfig=serde_json::from_str(r##"{"ime_hint_style":{"mode":"custom","light":"#123456","dark":"#abcDEF","underline":true}}"##).unwrap();
        let paint = config.hint_appearance().unwrap().paint;
        assert!(frame.replace(Some("a"), "a", "вет".into(), rect, false, false));
        assert!(serde_json::to_value(&frame).unwrap().get("paint").is_none());
        assert!(frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            None,
            Some(paint)
        ));
        assert_eq!(
            serde_json::to_value(&frame).unwrap()["paint"],
            serde_json::json!({"light":0x123456,"dark":0xabcdef,"background":null,"underline":true})
        );
        assert!(!frame.replace_with_style(
            Some("a"),
            "a",
            "вет".into(),
            rect,
            false,
            false,
            None,
            Some(paint)
        ));
        assert!(!frame.replace(Some("a"), "b", String::new(), None, false, false));
        assert_eq!(frame.paint, Some(paint));
        assert!(frame.replace_with_style(
            Some("b"),
            "a",
            String::new(),
            None,
            false,
            false,
            None,
            Some(paint)
        ));
        assert!(serde_json::to_value(&frame).unwrap().get("paint").is_none());
        assert!(frame.replace(Some("b"), "b", "ке".into(), rect, false, false));
        assert!(frame.paint.is_none());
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
