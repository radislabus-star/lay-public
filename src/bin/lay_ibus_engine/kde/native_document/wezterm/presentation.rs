//! One unaccepted suffix for one X11 WezTerm surface. No input subscription.
use super::{
    cli, gui_socket, native_window_continues, one_cell, window, LayIbusEngine, Pane,
    OBSERVATION_BUDGET,
};
use std::os::fd::{AsFd, OwnedFd};
use std::time::Instant;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};
use x11rb::rust_connection::RustConnection;

pub(super) fn cells(text: &str) -> Option<i32> {
    let n = text.chars().count();
    ((1..=64).contains(&n) && text.chars().all(|c| one_cell(c) && c != ' ')).then_some(n as i32)
}

// The mux excludes tabs, decorations and padding. XIM supplies the lower
// left of the first preedit cell. The entire grid, placed relative to that
// cursor, must fit in the actual focused client. Never infer padding.
pub(super) fn suffix_rect(
    grid: &serde_json::Value,
    [left, top, width, height]: [i32; 4],
    [x, y]: [i32; 2],
    prefix: i32,
    suffix: i32,
) -> Option<[i32; 4]> {
    let pane = Pane::read(grid)?;
    let size = &grid[0]["size"];
    let extent = |pixels: &str, count: &str| {
        let pixels = i32::try_from(size[pixels].as_u64()?).ok()?;
        let count = i32::try_from(size[count].as_u64()?).ok()?;
        let value = pixels.checked_div(count)?;
        (pixels % count == 0 && (1..=512).contains(&value)).then_some((value, pixels))
    };
    let (w, grid_width) = extent("pixel_width", "cols")?;
    let (h, grid_height) = extent("pixel_height", "rows")?;
    let dx = x
        .checked_sub(left)?
        .checked_sub(w * i32::try_from(pane.x).ok()?)?;
    let dy = y
        .checked_sub(top)?
        .checked_sub(h * (i32::try_from(pane.y).ok()? + 1))?;
    // Merely fitting the pane allows an old spot to be one cell out.
    // Accept only a unique column and row on the normal centered grid.
    let right = width.checked_sub(grid_width)?.checked_sub(dx)?;
    let bottom = height.checked_sub(grid_height)?.checked_sub(dy)?;
    if dx < 0
        || dy < 0
        || right < 0
        || dx.abs_diff(right) >= w as u32
        || !(0..h).contains(&bottom)
        || (pane.x as i32 + prefix + suffix) * w > grid_width
    {
        return None;
    }
    Some([x.checked_add(w * prefix)?, y.checked_sub(h)?, w, h])
}

// A dialog can take focus without XIM sending FocusOut. Bind the subscription
// to this XID before reading the mux. No keys, pointer or property traffic.
pub(crate) struct Projection {
    pub(crate) rect: [i32; 4],
    ready: async_io::Async<OwnedFd>,
    _connection: RustConnection,
}

impl Projection {
    pub(crate) async fn invalidated(self) {
        // Any event (including configuration, unmap or focus loss) or
        // disconnect retires the frame. The next publication cancels this wait.
        let _ = self.ready.readable().await;
    }

    fn observe(point: [i32; 2], prefix: i32, suffix: i32, until: Instant) -> Option<Self> {
        let before = window(until).ok()??;
        let (conn, _) = x11rb::connect(None).ok()?;
        let focus = || conn.get_input_focus().ok()?.reply().ok().map(|r| r.focus);
        let xid = focus().filter(|w| *w > 1)?;
        let mask = EventMask::FOCUS_CHANGE | EventMask::STRUCTURE_NOTIFY;
        conn.change_window_attributes(xid, &ChangeWindowAttributesAux::new().event_mask(mask))
            .ok()?
            .check()
            .ok()?;
        let socket = gui_socket(before.pid)?;
        let bytes = cli(&socket, &["list", "--format", "json"], until)?;
        let geo = conn.get_geometry(xid).ok()?.reply().ok()?;
        let pos = conn
            .translate_coordinates(xid, geo.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let rect = suffix_rect(
            &serde_json::from_slice(&bytes).ok()?,
            [
                pos.dst_x.into(),
                pos.dst_y.into(),
                geo.width.into(),
                geo.height.into(),
            ],
            point,
            prefix,
            suffix,
        )?;
        let after = window(until).ok()??;
        if !pos.same_screen
            || !native_window_continues(&before, &after)
            || focus() != Some(xid)
            || conn.poll_for_event().ok()?.is_some()
        {
            return None;
        }
        let ready = async_io::Async::new(conn.stream().as_fd().try_clone_to_owned().ok()?).ok()?;
        Some(Self {
            rect,
            ready,
            _connection: conn,
        })
    }
}

impl LayIbusEngine {
    // Capture only counts and the existing proof of activation. Never keep
    // typed letters or read pane text on behalf of the presentation task.
    pub(crate) fn kde_wezterm_projection(
        &self,
        point: [i32; 2],
        suffix: &str,
    ) -> Option<impl std::future::Future<Output = Option<Projection>> + Send + 'static> {
        let c = &self.client_context;
        let typed = &self.composition.buffer;
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.atomic.active
            || !c.preedit_text_supported
            || c.surrounding_text_supported
            || c.surrounding_text_callback_observed
            || c.exact_surrounding_refresh_available
            || c.native_document_binding.is_some()
            || c.surrounding_text_snapshot.is_some()
            || c.content_purpose != 0
            || c.cursor_cell_width != 0
            || !self.content_allows_text_assistance()
            || !self.composition.legacy_word_preedit_active
            || typed.is_empty()
            || self.composition.cursor != typed.chars().count()
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
        {
            return None;
        }
        let prefix = cells(typed)?;
        let suffix = cells(suffix)?;
        let token = self.live_context_token()?;
        let admission = self.context_admission.clone()?;
        let until = Instant::now() + OBSERVATION_BUDGET;
        Some(async move {
            // Dropping a task cannot interrupt an in-flight blocking KWin call.
            // Keep the latest request within the original time limit and skip
            // queued work whose owner has already gone away.
            static READ: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let owner = std::sync::Arc::new(());
            let pending = std::sync::Arc::downgrade(&owner);
            let frame = super::super::bounded(
                until,
                blocking::unblock(move || {
                    let _read = READ.lock().map_err(|_| "no_display")?;
                    if pending.upgrade().is_none() || Instant::now() >= until {
                        return Err("no_display");
                    }
                    Projection::observe(point, prefix, suffix, until).ok_or("no_display")
                }),
            )
            .await
            .ok()?;
            drop(owner);
            admission.revalidate(&token).then_some(frame)
        })
    }
}
