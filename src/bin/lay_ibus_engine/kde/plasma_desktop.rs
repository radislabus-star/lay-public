//! A layout-only observation. The panel and search also belong to
//! plasmashell, so a process or window class alone cannot identify Desktop.
use x11rb::connection::Connection as _;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

pub(super) fn is_shell(pid: u32) -> bool {
    std::fs::read_link(format!("/proc/{pid}/exe"))
        .is_ok_and(|exe| exe.file_name().is_some_and(|name| name == "plasmashell"))
}

pub(super) fn focused(pid: u32) -> bool {
    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") && focused_desktop_pid() == Some(pid)
}

fn focused_desktop_pid() -> Option<u32> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let window = conn.get_input_focus().ok()?.reply().ok()?.focus;
    if window <= 1 || window == root {
        return None;
    }
    let atom = |name| {
        conn.intern_atom(true, name)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
            .filter(|a| *a != 0)
    };
    let property = |window, name, kind: AtomEnum| {
        let reply = conn
            .get_property(false, window, atom(name)?, kind, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        if reply.type_ != u32::from(kind) || reply.bytes_after != 0 {
            return None;
        }
        reply.value32().and_then(|mut values| values.next())
    };
    if property(root, b"_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)? != window
        || property(window, b"_NET_WM_WINDOW_TYPE", AtomEnum::ATOM)?
            != atom(b"_NET_WM_WINDOW_TYPE_DESKTOP")?
    {
        return None;
    }
    // The X server supplies the local client PID. Do not trust _NET_WM_PID.
    let ids = conn
        .res_query_client_ids(&[ClientIdSpec {
            client: window,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        }])
        .ok()?
        .reply()
        .ok()?;
    let [id] = ids.ids.as_slice() else {
        return None;
    };
    let [pid] = id.value.as_slice() else {
        return None;
    };
    (id.spec.mask == ClientIdMask::LOCAL_CLIENT_PID
        && *pid != 0
        && conn.get_input_focus().ok()?.reply().ok()?.focus == window)
        .then_some(*pid)
}
