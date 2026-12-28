//! Read-only Niri focus observation for the daemon's existing focus guard.

use std::future::Future;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use async_io::{Async, Timer};
use futures_lite::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use niri_ipc::{Reply, Request, Response, Window};

use super::{focused_window_haystack_is_ignored, FocusedWindowState};

#[path = "grab_focus.rs"]
mod grab_focus;
pub(crate) use grab_focus::GrabFocus;

const WINDOW_PREFIX: &str = "niri-window:";
const FOCUS_READ_BUDGET: Duration = Duration::from_millis(10);
const MAX_REPLY_FRAME_BYTES: usize = 32 * 1024;

pub(super) fn poll_state() -> FocusedWindowState {
    observe_focus(
        async {
            let path = std::env::var_os(niri_ipc::socket::SOCKET_PATH_ENV)?;
            Async::<UnixStream>::connect(path).await.ok()
        },
        Instant::now() + FOCUS_READ_BUDGET,
    )
}

// Only revalidate identities produced by this adapter. A compositor focus
// change need not produce a key or pointer event while an edit is pending.
pub(crate) fn observed_window_still_focused(expected: Option<&str>) -> bool {
    recheck_window(expected, poll_state)
}

fn recheck_window(expected: Option<&str>, observe: impl FnOnce() -> FocusedWindowState) -> bool {
    let Some(id) = expected.filter(|id| id.starts_with(WINDOW_PREFIX)) else {
        return true;
    };
    let current = observe();
    !current.ignored && current.identity.as_deref() == Some(id)
}

fn observe_focus(
    connection: impl Future<Output = Option<Async<UnixStream>>>,
    deadline: Instant,
) -> FocusedWindowState {
    async_io::block_on(futures_lite::future::or(
        async {
            Timer::at(deadline).await;
            None
        },
        async { query_window(connection.await?).await },
    ))
    .filter(|_| Instant::now() < deadline)
    .unwrap_or(FocusedWindowState {
        ignored: true,
        identity: None,
    })
}

async fn query_window(mut socket: Async<UnixStream>) -> Option<FocusedWindowState> {
    let peer = same_user_peer(socket.get_ref())?;
    let mut request = serde_json::to_vec(&Request::FocusedWindow).ok()?;
    request.push(b'\n');
    socket.write_all(&request).await.ok()?;

    let mut frame = Vec::new();
    BufReader::new(socket)
        .take(MAX_REPLY_FRAME_BYTES as u64)
        .read_until(b'\n', &mut frame)
        .await
        .ok()?;
    if !frame.ends_with(b"\n") {
        return None;
    }

    let reply: Reply = serde_json::from_slice(&frame).ok()?;
    match reply.ok()? {
        Response::FocusedWindow(Some(window)) => window_state(&peer, &window),
        _ => None,
    }
}

fn same_user_peer(socket: &UnixStream) -> Option<libc::ucred> {
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let expected_len = std::mem::size_of_val(&peer) as libc::socklen_t;
    let mut len = expected_len;
    // SAFETY: socket owns the fd and SO_PEERCRED writes into a ucred-sized buffer.
    let result = unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut peer as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    (result == 0 && len == expected_len && peer.pid > 0 && peer.uid == unsafe { libc::geteuid() })
        .then_some(peer)
}

fn window_state(peer: &libc::ucred, window: &Window) -> Option<FocusedWindowState> {
    if !window.is_focused {
        return None;
    }
    let pid = window.pid.filter(|&pid| pid > 0)?;
    let app_id = window.app_id.as_deref().unwrap_or_default();
    let title = window.title.as_deref().unwrap_or_default();
    let haystack = format!("{app_id} {title}").to_ascii_lowercase();
    Some(FocusedWindowState {
        ignored: focused_window_haystack_is_ignored(&haystack),
        identity: Some(format!(
            "{WINDOW_PREFIX}{}:{}:{pid}:{}",
            peer.uid, peer.pid, window.id
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, ErrorKind, Write};
    use std::net::Shutdown;

    pub(super) fn window(id: u64) -> Window {
        Window {
            id,
            title: Some("terminal".into()),
            app_id: Some("org.example.Terminal".into()),
            pid: Some(123),
            workspace_id: Some(1),
            is_focused: true,
            is_floating: false,
            is_urgent: false,
            layout: niri_ipc::WindowLayout {
                pos_in_scrolling_layout: Some((1, 1)),
                tile_size: (800.0, 600.0),
                window_size: (800, 600),
                tile_pos_in_workspace_view: Some((0.0, 0.0)),
                window_offset_in_tile: (0.0, 0.0),
            },
            focus_timestamp: None,
        }
    }

    fn frame(reply: Reply) -> Vec<u8> {
        let mut frame = serde_json::to_vec(&reply).unwrap();
        frame.push(b'\n');
        frame
    }

    fn observe_reply(reply: &[u8]) -> FocusedWindowState {
        let (client, mut server) = UnixStream::pair().unwrap();
        server.write_all(reply).unwrap();
        server.shutdown(Shutdown::Write).unwrap();
        let state = observe_focus(
            async { Async::new(client).ok() },
            Instant::now() + Duration::from_secs(1),
        );
        let mut server = std::io::BufReader::new(server);
        let mut request = Vec::new();
        server.read_until(b'\n', &mut request).unwrap();
        assert_eq!(request.as_slice(), b"\"FocusedWindow\"\n");
        match server.fill_buf() {
            Ok(remainder) => assert!(remainder.is_empty(), "expected one FocusedWindow request"),
            // Linux can reset the peer when the observer drops an oversized reply with unread bytes.
            Err(error) => assert!(
                reply.len() > MAX_REPLY_FRAME_BYTES && error.kind() == ErrorKind::ConnectionReset,
                "unexpected socket error after FocusedWindow request: {error}",
            ),
        }
        state
    }

    fn assert_unavailable(state: FocusedWindowState) {
        assert!(state.ignored);
        assert!(state.identity.is_none());
    }

    #[test]
    fn distinguishes_same_process_windows_and_uses_existing_ignore_hints() {
        let mut peer = libc::ucred {
            pid: 42,
            uid: 1000,
            gid: 1000,
        };
        let mut first = window(0);
        let a = window_state(&peer, &first).unwrap();
        let b = window_state(&peer, &window(1)).unwrap();
        assert!(!a.ignored);
        assert_ne!(a.identity, b.identity);
        assert_eq!(a.identity, window_state(&peer, &first).unwrap().identity);

        first.title = Some("Remote-Viewer".into());
        let ignored_title = window_state(&peer, &first).unwrap();
        assert!(ignored_title.ignored);
        assert_eq!(a.identity, ignored_title.identity);
        first.title = None;
        first.app_id = Some("org.gnome.Boxes".into());
        assert!(window_state(&peer, &first).unwrap().ignored);
        first.pid = Some(124);
        assert_ne!(a.identity, window_state(&peer, &first).unwrap().identity);
        first.pid = Some(123);
        peer.pid += 1;
        assert_ne!(a.identity, window_state(&peer, &first).unwrap().identity);

        for pid in [None, Some(0), Some(-1)] {
            first.pid = pid;
            assert!(window_state(&peer, &first).is_none());
        }
        first.pid = Some(123);
        first.is_focused = false;
        assert!(window_state(&peer, &first).is_none());
    }

    #[test]
    fn accepts_window_zero_from_the_socket_peer() {
        let state = observe_reply(&frame(Ok(Response::FocusedWindow(Some(window(0))))));
        let uid = unsafe { libc::geteuid() };
        let pid = std::process::id();
        assert!(!state.ignored);
        assert_eq!(
            state.identity,
            Some(format!("niri-window:{uid}:{pid}:123:0"))
        );
    }

    #[test]
    fn rejects_missing_malformed_oversized_and_unterminated_replies() {
        let mut unterminated = frame(Ok(Response::FocusedWindow(Some(window(0)))));
        assert_eq!(unterminated.pop(), Some(b'\n'));
        let mut oversized = vec![b' '; MAX_REPLY_FRAME_BYTES];
        oversized.extend(frame(Ok(Response::FocusedWindow(Some(window(0))))));
        for reply in [
            Vec::new(),
            b"invalid JSON\n".to_vec(),
            frame(Err("observation unavailable".into())),
            frame(Ok(Response::Handled)),
            frame(Ok(Response::FocusedWindow(None))),
            unterminated,
            oversized,
        ] {
            assert_unavailable(observe_reply(&reply));
        }
    }

    #[test]
    fn rechecks_only_its_own_receiver_and_rejects_lost_or_ignored_focus() {
        for other in [None, Some("gnome:3"), Some("kde:4")] {
            assert!(recheck_window(other, || panic!("foreign focus query")));
        }
        let id = Some("niri-window:1000:5:123:0");
        for (observed, ignored, allowed) in [
            (id, false, true),
            (id, true, false),
            (None, false, false),
            (None, true, false),
            (Some("niri-window:1000:5:123:1"), false, false),
            (Some("niri-window:1000:6:123:0"), false, false),
        ] {
            assert_eq!(
                recheck_window(id, || FocusedWindowState {
                    identity: observed.map(str::to_owned),
                    ignored,
                }),
                allowed
            );
        }
    }

    #[test]
    fn stalled_and_expired_observations_are_unavailable() {
        let (client, _silent_peer) = UnixStream::pair().unwrap();
        assert_unavailable(observe_focus(
            async { Async::new(client).ok() },
            Instant::now() + FOCUS_READ_BUDGET,
        ));

        let (client, mut server) = UnixStream::pair().unwrap();
        server
            .write_all(&frame(Ok(Response::FocusedWindow(Some(window(0))))))
            .unwrap();
        assert_unavailable(observe_focus(
            async { Async::new(client).ok() },
            Instant::now(),
        ));
    }
}
