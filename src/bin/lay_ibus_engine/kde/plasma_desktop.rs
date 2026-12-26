//! A layout or line boundary observation. The panel and search also belong to
//! plasmashell, so a process or window class alone cannot identify Desktop.
use x11rb::connection::Connection as _;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, WindowClass};

const WEZTERM: &[u8] = b"org.wezfurlong.wezterm\0org.wezfurlong.wezterm\0";

pub(super) fn is_shell(pid: u32) -> bool {
    std::fs::read_link(format!("/proc/{pid}/exe"))
        .is_ok_and(|exe| exe.file_name().is_some_and(|name| name == "plasmashell"))
}

pub(super) fn focused(pid: u32) -> bool {
    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") && focused_pid(None) == Some(pid)
}

// X11 class bytes alone are client-controlled. Bind them to the executable
// of the KWin PID, then require the server's own PID and the active XID.
fn verified_class(exe: &str, purpose: u32) -> Option<&'static [u8]> {
    use crate::engine::IBUS_INPUT_PURPOSE_TERMINAL;
    match (exe, purpose) {
        ("/usr/libexec/gnome-terminal-server", IBUS_INPUT_PURPOSE_TERMINAL) => {
            Some(b"org.gnome.Terminal\0Gnome-terminal\0")
        }
        ("/usr/bin/ptyxis", IBUS_INPUT_PURPOSE_TERMINAL) => Some(b"ptyxis\0ptyxis\0"),
        ("/usr/bin/wezterm-gui", 0) => Some(WEZTERM),
        _ => None,
    }
}

pub(super) fn terminal_class(pid: u32, purpose: Option<u32>) -> Option<&'static [u8]> {
    let purpose = purpose?;
    if std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11") {
        return None;
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    verified_class(exe.to_str()?, purpose)
}

// Only the manual XIM reader calls this on Plasma Wayland. The X server
// must identify the focused active window. A Wayland PID alone cannot.
pub(super) fn focused_xwayland_wezterm() -> Option<u32> {
    let pid = focused_pid(Some(WEZTERM))?;
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    (verified_class(exe.to_str()?, 0) == Some(WEZTERM)).then_some(pid)
}

pub(super) fn terminal_focused(pid: u32, class: &[u8]) -> bool {
    focused_pid(Some(class)) == Some(pid)
}

fn vte_proxy(parent: u32, active: u32, class: WindowClass, size: (u16, u16)) -> bool {
    parent == active && class == WindowClass::INPUT_ONLY && size == (1, 1)
}

fn focused_pid(terminal_class: Option<&[u8]>) -> Option<u32> {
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
    let active = property(root, b"_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)?;
    let pid = client_pid(&conn, window)?;
    if active != window {
        // GTK routes key events to an InputOnly child. Accept this shape
        // only for VTE, with both XIDs independently bound to the same PID.
        let expected = terminal_class?;
        if active <= 1 || active == root || expected == WEZTERM {
            return None;
        }
        let tree = conn.query_tree(window).ok()?.reply().ok()?;
        let attrs = conn.get_window_attributes(window).ok()?.reply().ok()?;
        let geo = conn.get_geometry(window).ok()?.reply().ok()?;
        if !vte_proxy(tree.parent, active, attrs.class, (geo.width, geo.height))
            || client_pid(&conn, active)? != pid
        {
            return None;
        }
    }
    if let Some(expected) = terminal_class {
        let class = conn
            .get_property(false, active, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)
            .ok()?
            .reply()
            .ok()?;
        if class.format != 8 || class.bytes_after != 0 || class.value != expected {
            return None;
        }
    } else if property(window, b"_NET_WM_WINDOW_TYPE", AtomEnum::ATOM)?
        != atom(b"_NET_WM_WINDOW_TYPE_DESKTOP")?
    {
        return None;
    }
    (conn.get_input_focus().ok()?.reply().ok()?.focus == window
        && property(root, b"_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)? == active)
        .then_some(pid)
}

// The X server supplies the local client PID. Do not trust _NET_WM_PID.
fn client_pid(conn: &x11rb::rust_connection::RustConnection, window: u32) -> Option<u32> {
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
    (id.spec.mask == ClientIdMask::LOCAL_CLIENT_PID && *pid != 0).then_some(*pid)
}

pub(super) fn gtk_hint_surface(expected_pid: u32) -> Option<(u32, u32)> {
    // A paint query cannot take the KWin scripting lock used by input. Bind
    // both the active top level and GTK's keyboard proxy to the original PID
    // through XRes, never via a client-supplied _NET_WM_PID.
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let active_atom = conn
        .intern_atom(true, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let active = || {
        let reply = conn
            .get_property(false, root, active_atom, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        if reply.type_ != u32::from(AtomEnum::WINDOW) || reply.bytes_after != 0 {
            return None;
        }
        let window = reply.value32()?.next()?;
        (window > 1 && window != root).then_some(window)
    };
    let focus = || conn.get_input_focus().ok()?.reply().ok().map(|r| r.focus);
    let top = active()?;
    let key = focus()?;
    if key <= 1 || key == root || client_pid(&conn, top)? != expected_pid {
        return None;
    }
    if key != top {
        let tree = conn.query_tree(key).ok()?.reply().ok()?;
        let attrs = conn.get_window_attributes(key).ok()?.reply().ok()?;
        let geo = conn.get_geometry(key).ok()?.reply().ok()?;
        if !vte_proxy(tree.parent, top, attrs.class, (geo.width, geo.height))
            || client_pid(&conn, key)? != expected_pid
        {
            return None;
        }
    }
    (focus()? == key && active()? == top).then_some((top, key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::IBUS_INPUT_PURPOSE_TERMINAL as VTE;

    #[test]
    fn terminal_purpose_and_executable_must_agree_before_verifying_xid() {
        for (path, purpose, class) in [
            (
                "/usr/libexec/gnome-terminal-server",
                VTE,
                "org.gnome.Terminal\0Gnome-terminal\0",
            ),
            ("/usr/bin/ptyxis", VTE, "ptyxis\0ptyxis\0"),
            (
                "/usr/bin/wezterm-gui",
                0,
                "org.wezfurlong.wezterm\0org.wezfurlong.wezterm\0",
            ),
        ] {
            assert_eq!(verified_class(path, purpose), Some(class.as_bytes()));
            assert!(verified_class(path, if purpose == VTE { 0 } else { VTE }).is_none());
            assert!(
                verified_class(path, crate::window_interaction::IBUS_INPUT_PURPOSE_PASSWORD)
                    .is_none()
            );
        }
        assert!(verified_class("/tmp/ptyxis", VTE).is_none());
        assert!(verified_class("/tmp/wezterm-gui", 0).is_none());
        assert!(verified_class("/usr/bin/wezterm", 0).is_none());
        assert!(verified_class("/usr/bin/konsole", VTE).is_none());
        assert!(vte_proxy(17, 17, WindowClass::INPUT_ONLY, (1, 1)));
        assert!(!vte_proxy(18, 17, WindowClass::INPUT_ONLY, (1, 1)));
        assert!(!vte_proxy(17, 17, WindowClass::INPUT_OUTPUT, (1, 1)));
        assert!(!vte_proxy(17, 17, WindowClass::INPUT_ONLY, (1, 2)));
    }
}
