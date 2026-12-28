//! Optional GTK3 suffix metrics. The renderer cannot observe text, bind the
//! document or move the edit cursor. The foreground must bracket the sample.
use super::super::{
    bounded, firefox_hint_geometry, plasma_desktop, FocusedWindow, OBSERVATION_BUDGET,
};
use super::{
    call, character_end_rect, focused_field, property, read_focused_identity, selections,
    state_for, FieldQuery, NativeFieldIdentity, NativeResult, OwnedValue, TEXT,
};
use crate::context_admission::{AdmissionToken, ContextAdmissionAdapter};
use crate::engine::LayIbusEngine;
use crate::hint_view::GtkHintWindow;
use crate::kde::display::{stock_fixed_editor, GtkHintStyle};
use crate::window_interaction::desktop::kde;
use futures_lite::future::zip;
use std::time::Instant;

async fn caret(c: &zbus::Connection, f: &NativeFieldIdentity) -> NativeResult<i32> {
    let path = f.field.as_str();
    let role = state_for(c, &f.owner, path, FieldQuery::Document).await?;
    if !matches!(role, 61 | super::empty_layout::ENTRY) {
        return Err("gtk_hint_role");
    }
    let (pos, selected) = zip(property(c, &f.owner, path, "CaretOffset"), selections(c, f)).await;
    if selected? != 0 {
        return Err("gtk_hint_selection");
    }
    pos?.checked_sub(1)
        .filter(|i| *i >= 0)
        .ok_or("gtk_hint_offset")
}

async fn surface(pid: u32, deadline: Instant) -> NativeResult<(u32, u32)> {
    blocking::unblock(move || {
        if Instant::now() >= deadline {
            return Err("gtk_hint_late");
        }
        plasma_desktop::gtk_hint_surface(pid).ok_or("gtk_hint_changed")
    })
    .await
}

fn verify_surface(expected: (u32, u32), actual: (u32, u32)) -> NativeResult<()> {
    (actual == expected).then_some(()).ok_or("gtk_hint_changed")
}

// The X server authenticates the PID, not KWin's window UUID. Bracket
// the first X11 sample before handing it to the delayed metrics reader.
fn confirmed_gtk_surface(
    before: &FocusedWindow,
    pair: Option<(u32, u32)>,
    active: impl FnOnce() -> Option<FocusedWindow>,
) -> Option<(u32, u32)> {
    let pair = pair?;
    let after = active()?;
    kde::native_window_continues(before, &after).then_some(pair)
}

async fn sample(
    anchor: impl FnOnce() -> Option<[i32; 4]>,
    window: FocusedWindow,
    expected: (u32, u32),
    deadline: Instant,
) -> NativeResult<GtkHintStyle> {
    let pid = window.pid;
    verify_surface(expected, surface(pid, deadline).await?)?;
    let exe =
        std::fs::read_link(format!("/proc/{}/exe", window.pid)).map_err(|_| "gtk_hint_peer")?;
    if firefox_hint_geometry::is_firefox_process(&exe)
        || crate::kde::chrome::is_chrome_process(&exe)
        || stock_fixed_editor(&exe)
    {
        return Err("gtk_hint_other");
    }
    let (c, f) = read_focused_identity(window, FieldQuery::Document).await?;
    let toolkit: OwnedValue = call(
        &c,
        &f.owner,
        f.application.as_str(),
        "org.freedesktop.DBus.Properties",
        "Get",
        &("org.a11y.atspi.Application", "ToolkitName"),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "gtk_hint_toolkit")?;
    if String::try_from(toolkit).as_deref() != Ok("gtk") {
        return Err("gtk_hint_toolkit");
    }
    let offset = caret(&c, &f).await?;
    let path = f.field.as_str();
    let (attrs, glyph) = zip(
        call(&c, &f.owner, path, TEXT, "GetAttributeRun", &(offset, true)),
        call(
            &c,
            &f.owner,
            path,
            TEXT,
            "GetCharacterExtents",
            &(offset, 0u32),
        ),
    )
    .await;
    let (attrs, start, end): (std::collections::HashMap<String, String>, i32, i32) = attrs?
        .body()
        .deserialize()
        .map_err(|_| "gtk_hint_attributes")?;
    let (x, y, w, h): (i32, i32, i32, i32) = glyph?
        .body()
        .deserialize()
        .map_err(|_| "gtk_hint_character")?;
    let line = character_end_rect([x, y, w, h]).ok_or("gtk_hint_bounds")?;
    // The first IBus rectangle can still precede the just-typed glyph.
    // Validate its measured end against the live anchor, with the original
    // alignment bounds and without another read from the application.
    let rect = anchor().ok_or("gtk_hint_changed")?;
    let style = GtkHintStyle::for_entry(rect, line, attrs).ok_or("gtk_hint_metrics")?;
    if start < 0 || start > offset || end <= start {
        return Err("gtk_hint_run");
    }
    if end <= offset {
        // GtkEntry may return the field defaults with a short run on
        // multibyte input. Do not extend that run. Use the field's own
        // defaults only if every projected metric agrees at this caret.
        if start != 0 {
            return Err("gtk_hint_run");
        }
        let defaults: std::collections::HashMap<String, String> =
            call(&c, &f.owner, path, TEXT, "GetDefaultAttributes", &())
                .await?
                .body()
                .deserialize()
                .map_err(|_| "gtk_hint_defaults")?;
        if !style.matches_field_defaults(rect, line, defaults) {
            return Err("gtk_hint_run");
        }
    }
    if caret(&c, &f).await? != offset
        || focused_field(&c, &f.owner, &f.application).await? != f.field
    {
        return Err("gtk_hint_changed");
    }
    verify_surface(expected, surface(pid, deadline).await?)?;
    Ok(style)
}

impl LayIbusEngine {
    pub(crate) fn kde_gtk_hint_origin(&self, rect: [i32; 4]) -> Option<AdmissionToken> {
        if rect[2] != 0
            || !self.stock_pair_client()
            || !self.stock_gtk3_input_method()
            || self.is_writer_gtk_client()
            || !self.content_allows_text_assistance()
            || self.client_context.content_purpose != 0
            || !self.composition.buffer.is_empty()
            || self.current_cursor_rect() != Some(rect)
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
        {
            return None;
        }
        self.live_context_token()
    }

    // One X11 sample per row and its KWin confirmation share the original
    // offer deadline. Neither the key handler nor KWin waits for AT-SPI.
    pub(crate) async fn prepare_gtk_hint_window(
        &self,
        window: &mut GtkHintWindow,
        deadline: Instant,
    ) {
        let Some(rect) = self.current_cursor_rect() else {
            return;
        };
        if self.kde_gtk_hint_origin(rect).as_ref() != Some(&window.activation) {
            return;
        }
        let attempted = self
            .shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .as_ref()
            .is_none_or(|view| view.gtk_attempt_on_row(rect, &window.activation).is_some());
        if !attempted {
            let before = FocusedWindow {
                pid: window.pid,
                identity: window.identity.clone(),
            };
            let pair = bounded(deadline, surface(window.pid, deadline)).await.ok();
            window.surface = confirmed_gtk_surface(&before, pair, || {
                if Instant::now() >= deadline {
                    return None;
                }
                kde::observe_focused_window_until(deadline).ok()
            });
        }
    }

    pub(crate) fn gtk_hint_sample(
        &self,
        rect: [i32; 4],
        witness: GtkHintWindow,
        revision: u64,
    ) -> Option<
        impl std::future::Future<
                Output = Option<(AdmissionToken, GtkHintStyle, ContextAdmissionAdapter)>,
            > + Send
            + 'static,
    > {
        let expected = witness.surface?;
        let origin = witness.activation;
        let window = FocusedWindow {
            pid: witness.pid,
            identity: witness.identity,
        };
        let admission = self.context_admission.clone()?;
        let state = std::sync::Arc::downgrade(&self.shared);
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        // Run alongside the projection. No call is awaited by the key event.
        Some(async move {
            if !admission.revalidate(&origin) {
                return None;
            }
            let anchor = || {
                let shared = state.upgrade()?;
                let state = shared.lock().ok()?;
                state
                    .hint_view
                    .as_ref()?
                    .gtk_sample_anchor(rect, &origin, revision)
            };
            let style = bounded(deadline, sample(anchor, window, expected, deadline))
                .await
                .ok()?;
            Some((origin, style, admission))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk_surface_rejects_sibling_before_the_first_x11_sample() {
        let window = |pid, epoch, uuid| FocusedWindow {
            pid,
            identity: format!("kde-window:session::1.7:{epoch}:{uuid}"),
        };
        let start = window(12, 4, "a");
        let pair = Some((0x120, 0x121));
        assert_eq!(
            confirmed_gtk_surface(&start, pair, || Some(window(12, 5, "a"))),
            pair
        );
        for changed in [
            Some(window(12, 4, "b")),
            Some(window(13, 4, "a")),
            Some(window(12, 3, "a")),
            None,
        ] {
            assert!(confirmed_gtk_surface(&start, pair, || changed).is_none());
        }
        assert!(confirmed_gtk_surface(&start, None, || panic!("no X11 witness")).is_none());
    }

    #[test]
    fn gtk_surface_rejects_another_window_or_proxy_before_reading_metrics() {
        let start = (0x220, 0x221);
        crate::kde_focus::with_occupied_provider_for_test(|| {
            for other in [(0x320, 0x321), (0x220, 0x222), (0x320, 0x221)] {
                assert_eq!(verify_surface(start, other), Err("gtk_hint_changed"));
            }
            assert!(verify_surface(start, start).is_ok());
        });
    }
}
