//! Source selection only. The daemon still owns the single gesture FSM.
use super::{err, io, xinput, Event};
use lay::desktop::LayoutBackend;

pub(super) fn source(
    backend: LayoutBackend,
    remote: &xinput::XIDeviceInfo,
    peer: &xinput::XIDeviceInfo,
) -> io::Result<u16> {
    if remote.deviceid >= 128 {
        return Err(err("XTest device ID is out of range"));
    }
    if !String::from_utf8_lossy(&peer.name).contains("XTEST") {
        return Err(err("remote keyboard requires a server XTEST peer"));
    }
    // xorgxrdp posts real remote keystrokes on its own slave. VNC servers
    // using XTEST still need the peer. Never listen to both or to our replay.
    Ok(
        if backend == LayoutBackend::Kde && remote.name == b"xrdpKeyboard" {
            remote.deviceid
        } else {
            peer.deviceid
        },
    )
}

pub(super) fn first_key(event: &Event, source: u16) -> io::Result<bool> {
    match event {
        Event::XinputHierarchy(_) | Event::Error(_) => {
            Err(err("X11 input changed before XRDP map admission"))
        }
        // A modifier can already be held when Lay attaches.
        Event::XinputRawKeyPress(key) | Event::XinputRawKeyRelease(key) => {
            Ok(key.sourceid == source)
        }
        _ => Ok(false),
    }
}
