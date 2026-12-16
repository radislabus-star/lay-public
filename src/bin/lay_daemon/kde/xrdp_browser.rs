//! Key frames for an already isolated XRDP gesture. The caller still owns
//! admission, the exact edit, keyboard mapping and the final field receipt.
use super::{err, replay_master::ReplayMaster, xkb, xproto, RustConnection};
use evdev::KeyCode;
use std::io;
use x11rb::protocol::{
    res::{ClientIdMask, ClientIdSpec, ConnectionExt as _},
    xproto::{AtomEnum, ConnectionExt as _},
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Target {
    root: u32,
    active_atom: u32,
    top: u32,
    focus: u32,
    pid: u32,
}

fn verified_client(exe: &str, class: &[u8], child: bool) -> bool {
    if child {
        let snap = exe
            .strip_prefix("/snap/firefox/")
            .and_then(|path| path.split_once('/'));
        class == b"Navigator\0firefox\0"
            && (exe == "/usr/lib/firefox/firefox"
                || snap.is_some_and(|(version, path)| {
                    version.parse::<u32>().is_ok() && path == "usr/lib/firefox/firefox"
                }))
    } else if matches!(
        (exe, class),
        ("/usr/bin/kwrite", b"kwrite\0kwrite\0") | ("/usr/bin/kate", b"kate\0kate\0")
    ) {
        // Only these two Qt editors with the top-level X11 window focused
        // accepted the frame while preserving queued XRDP keystrokes.
        true
    } else {
        let Some(instance) = class.strip_suffix(b"\0Google-chrome\0") else {
            return false;
        };
        exe == "/opt/google/chrome/chrome"
            && !instance.contains(&0)
            && (instance == b"google-chrome"
                || (instance.starts_with(b"google-chrome (/") && instance.ends_with(b")")))
    }
}

fn pid(conn: &RustConnection, client: u32) -> Option<u32> {
    let reply = conn
        .res_query_client_ids(&[ClientIdSpec {
            client,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        }])
        .ok()?
        .reply()
        .ok()?;
    let [id] = reply.ids.as_slice() else {
        return None;
    };
    let [pid] = id.value.as_slice() else {
        return None;
    };
    (id.spec.mask == ClientIdMask::LOCAL_CLIENT_PID && *pid > 0).then_some(*pid)
}

fn active_window(conn: &RustConnection, root: u32, atom: u32) -> Option<u32> {
    let reply = conn
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    if reply.type_ != u32::from(AtomEnum::WINDOW) || reply.bytes_after != 0 {
        return None;
    }
    let active = reply.value32()?.next()?;
    (active > 1 && active != root).then_some(active)
}

fn text_key(key: KeyCode) -> bool {
    lay::keyboard::is_typing_key(key)
        || matches!(
            key,
            KeyCode::KEY_BACKSPACE | KeyCode::KEY_LEFTSHIFT | KeyCode::KEY_RIGHTSHIFT
        )
}

impl Target {
    pub(super) fn acquire(conn: &RustConnection, focus: u32) -> Option<Self> {
        let tree = conn.query_tree(focus).ok()?.reply().ok()?;
        let root = tree.root;
        let active_atom = conn
            .intern_atom(true, b"_NET_ACTIVE_WINDOW")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let top = active_window(conn, root, active_atom)?;
        if focus != top && tree.parent != top {
            return None;
        }
        let owner = pid(conn, focus)?;
        if focus != top && pid(conn, top)? != owner {
            return None;
        }
        let kwin = crate::kde_focus::read().ok()?;
        let info: serde_json::Value = serde_json::from_str(&kwin.info).ok()?;
        if kwin.identity.is_empty() || info.get("pid")?.as_u64()? != u64::from(owner) {
            return None;
        }
        let exe = std::fs::read_link(format!("/proc/{owner}/exe")).ok()?;
        let class = conn
            .get_property(false, top, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()?
            .reply()
            .ok()?;
        if class.format != 8
            || class.bytes_after != 0
            || !verified_client(exe.to_str()?, &class.value, focus != top)
        {
            return None;
        }
        Some(Self {
            root,
            active_atom,
            top,
            focus,
            pid: owner,
        })
    }

    pub(super) fn validate(&self, conn: &RustConnection) -> io::Result<()> {
        if active_window(conn, self.root, self.active_atom) != Some(self.top)
            || pid(conn, self.focus) != Some(self.pid)
            || conn
                .get_input_focus()
                .map_err(err)?
                .reply()
                .map_err(err)?
                .focus
                != self.focus
        {
            return Err(err("XRDP replay recipient changed"));
        }
        Ok(())
    }

    pub(super) fn send(
        &self,
        replay: &ReplayMaster,
        keys: &[KeyCode; 256],
        code: u8,
        value: i32,
    ) -> io::Result<()> {
        if !text_key(keys[usize::from(code)]) || !matches!(value, 0 | 1) {
            return Err(err("XRDP replay accepts only text keys"));
        }
        let conn = &replay.conn;
        let group = xkb::get_state(conn, replay.core)
            .map_err(err)?
            .reply()
            .map_err(err)?
            .group;
        let shift = replay.held.iter().any(|k| {
            matches!(
                keys[usize::from(*k)],
                KeyCode::KEY_LEFTSHIFT | KeyCode::KEY_RIGHTSHIFT
            )
        });
        let event = xproto::KeyPressEvent {
            response_type: if value == 0 {
                xproto::KEY_RELEASE_EVENT
            } else {
                xproto::KEY_PRESS_EVENT
            },
            detail: code,
            root: self.root,
            event: self.focus,
            state: xproto::KeyButMask::from((u16::from(u8::from(group)) << 13) | u16::from(shift)),
            same_screen: true,
            ..Default::default()
        };
        self.validate(conn)?;
        // No propagation. NoEventMask selects only the creator of this XID.
        // Firefox's focus proxy selects no core keyboard events.
        conn.send_event(false, self.focus, xproto::EventMask::NO_EVENT, event)
            .map_err(err)?
            .check()
            .map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrdp_browser_frames_require_the_proved_client_shape_and_text_keys() {
        let firefox = b"Navigator\0firefox\0";
        let chrome = b"google-chrome (/tmp/private/profile)\0Google-chrome\0";
        let snap = "/snap/firefox/1234/usr/lib/firefox/firefox";
        let google = "/opt/google/chrome/chrome";
        assert!(verified_client(snap, firefox, true));
        assert!(verified_client(google, chrome, false));
        assert!(verified_client(
            google,
            b"google-chrome\0Google-chrome\0",
            false
        ));
        for (exe, class) in [
            ("/usr/bin/kwrite", b"kwrite\0kwrite\0".as_slice()),
            ("/usr/bin/kate", b"kate\0kate\0".as_slice()),
        ] {
            assert!(verified_client(exe, class, false), "{exe}");
            assert!(!verified_client(exe, class, true));
            assert!(!verified_client(exe, chrome, false));
            assert!(!verified_client("/usr/bin/python3", class, false));
        }
        for (exe, class, child) in [
            ("/tmp/kate", b"kate\0kate\0".as_slice(), false),
            ("/usr/bin/kate", b"kwrite\0kwrite\0", false),
            ("/usr/bin/kwrite", b"kate\0kate\0", false),
            ("/usr/bin/kate", b"kate\0kate\0x", false),
            (
                "/usr/bin/gnome-text-editor",
                b"gnome-text-editor\0gnome-text-editor\0",
                false,
            ),
            (snap, firefox.as_slice(), false),
            (google, chrome.as_slice(), true),
            (snap, chrome, false),
            (google, firefox, true),
            ("/tmp/chrome", chrome, false),
            ("/tmp/firefox", firefox, true),
            ("/snap/firefox/dev/usr/lib/firefox/firefox", firefox, true),
            (google, b"google-chrome (/a\0b)\0Google-chrome\0", false),
            (google, b"google-chrome\0Google-chrome\0extra", false),
        ] {
            assert!(!verified_client(exe, class, child));
        }
        use KeyCode as K;
        for key in [K::KEY_BACKSPACE, K::KEY_LEFTSHIFT, K::KEY_G, K::KEY_SPACE] {
            assert!(text_key(key));
        }
        for key in [
            K::KEY_ENTER,
            K::KEY_TAB,
            K::KEY_LEFTCTRL,
            K::KEY_RIGHTALT,
            K::KEY_UNKNOWN,
        ] {
            assert!(!text_key(key));
        }
    }
}
