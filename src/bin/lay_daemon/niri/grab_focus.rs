//! A single prepared automatic edit may wait for focus before EVIOCGRAB,
//! never while owning the physical keyboard. Use niri's initial snapshot
//! and check every queued change on that connection at both lease checks.
//! This socket transports no input and can only veto an existing edit.

use super::{same_user_peer, window_state, FOCUS_READ_BUDGET, WINDOW_PREFIX};
use async_io::{Async, Timer};
use futures_lite::future::{block_on, or, poll_once};
use futures_lite::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use niri_ipc::{Event, Reply, Request, Response, Window};
use std::cell::RefCell;
use std::os::fd::RawFd;
use std::os::unix::net::UnixStream;
use std::time::Instant;

type Events = BufReader<Async<UnixStream>>;
// The initial list includes all windows. Do not retain or log their contents.
const MAX_BYTES: usize = 256 * 1024;
const MAX_FRAMES: usize = 64;

pub(crate) struct GrabFocus {
    events: RefCell<Option<Events>>,
    id: u64,
    receiver: String,
}

impl std::fmt::Debug for GrabFocus {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("GrabFocus")
    }
}

fn matches(receiver: &str, window: &Window, stream: &Events) -> bool {
    same_user_peer(stream.get_ref().get_ref())
        .and_then(|peer| window_state(&peer, window))
        .is_some_and(|s| !s.ignored && s.identity.as_deref() == Some(receiver))
}

fn unique_focused(windows: &[Window]) -> Option<&Window> {
    let mut active = windows.iter().filter(|w| w.is_focused);
    let window = active.next()?;
    active.next().is_none().then_some(window)
}

async fn read_frame(stream: &mut Events, budget: &mut usize, frame: &mut Vec<u8>) -> Option<()> {
    frame.clear();
    let n = stream
        .take(*budget as u64)
        .read_until(b'\n', frame)
        .await
        .ok()?;
    *budget -= n;
    frame.ends_with(b"\n").then_some(())
}

impl GrabFocus {
    pub(crate) fn before_grab(
        receiver: Option<&str>,
        keyboard: Option<RawFd>,
    ) -> Result<Option<Self>, ()> {
        let (Some(expected), Some(fd)) = (
            receiver.filter(|id| id.starts_with(WINDOW_PREFIX)),
            keyboard,
        ) else {
            return Ok(None);
        };
        let deadline = Instant::now() + FOCUS_READ_BUDGET;
        let watch = async_io::block_on(or(
            async {
                Timer::at(deadline).await;
                None
            },
            async {
                let path = std::env::var_os(niri_ipc::socket::SOCKET_PATH_ENV)?;
                let socket = Async::<UnixStream>::connect(path).await.ok()?;
                Self::start(socket, expected).await
            },
        ))
        .ok_or(())?;
        if !watch.current(expected) || Instant::now() >= deadline {
            return Err(());
        }
        // Physical keys received while waiting were already delivered by
        // the kernel. Leave them to the normal loop, never replay them.
        if !keyboard_idle(fd) {
            return Err(());
        }
        Ok(Some(watch))
    }

    async fn start(mut socket: Async<UnixStream>, expected: &str) -> Option<Self> {
        same_user_peer(socket.get_ref())?;
        let mut request = serde_json::to_vec(&Request::EventStream).ok()?;
        request.push(b'\n');
        socket.write_all(&request).await.ok()?;
        let mut stream = BufReader::new(socket);
        let mut budget = MAX_BYTES;
        let mut frame = Vec::new();
        read_frame(&mut stream, &mut budget, &mut frame).await?;
        let reply: Reply = serde_json::from_slice(&frame).ok()?;
        if !matches!(reply, Ok(Response::Handled)) {
            return None;
        }
        for _ in 0..MAX_FRAMES {
            read_frame(&mut stream, &mut budget, &mut frame).await?;
            if let Event::WindowsChanged { windows } = serde_json::from_slice(&frame).ok()? {
                let w = unique_focused(&windows)?;
                if !matches(expected, w, &stream) {
                    return None;
                }
                return Some(Self {
                    events: RefCell::new(Some(stream)),
                    id: w.id,
                    receiver: expected.to_owned(),
                });
            }
        }
        None
    }

    pub(crate) fn current(&self, expected: &str) -> bool {
        let Ok(mut slot) = self.events.try_borrow_mut() else {
            return false;
        };
        let Some(mut stream) = slot.take() else {
            return false;
        };
        if self.receiver != expected {
            return false;
        }
        let mut budget = MAX_BYTES;
        let mut frame = Vec::new();
        for _ in 0..MAX_FRAMES {
            let read = block_on(poll_once(read_frame(&mut stream, &mut budget, &mut frame)));
            match read {
                // A partial frame may be the start of a focus loss. Only a
                // clean WouldBlock leaves the original observation intact.
                None if frame.is_empty() => {
                    *slot = Some(stream);
                    return true;
                }
                Some(Some(())) => {}
                _ => return false,
            }
            let Ok(event) = serde_json::from_slice::<Event>(&frame) else {
                return false;
            };
            let unchanged = match event {
                Event::WindowsChanged { windows } => unique_focused(&windows)
                    .is_some_and(|w| w.id == self.id && matches(expected, w, &stream)),
                Event::WindowOpenedOrChanged { window }
                    if window.id == self.id || window.is_focused =>
                {
                    window.id == self.id && matches(expected, &window, &stream)
                }
                Event::WindowClosed { id } => id != self.id,
                Event::WindowFocusChanged { id } => id == Some(self.id),
                _ => true,
            };
            if !unchanged {
                return false;
            }
        }
        false
    }
}

fn keyboard_idle(fd: RawFd) -> bool {
    if fd < 0 {
        return false;
    }
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: pfd is a single initialized descriptor borrowed from the input
    // loop. A zero timeout only checks readiness and consumes nothing.
    unsafe { libc::poll(&mut pfd, 1, 0) == 0 }
}

#[cfg(test)]
mod tests {
    use super::super::tests::window;
    use super::*;
    use std::io::{BufRead, Read, Write};
    use std::time::Duration;

    fn send_frame(stream: &mut UnixStream, message: impl serde::Serialize) {
        serde_json::to_writer(&mut *stream, &message).unwrap();
        stream.write_all(b"\n").unwrap();
    }

    fn pair() -> (String, GrabFocus, UnixStream) {
        let (client, mut server) = UnixStream::pair().unwrap();
        let receiver = window_state(&same_user_peer(&client).unwrap(), &window(0))
            .unwrap()
            .identity
            .unwrap();
        send_frame(&mut server, Reply::Ok(Response::Handled));
        send_frame(
            &mut server,
            Event::WindowsChanged {
                windows: vec![window(0)],
            },
        );
        server
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let focus =
            async_io::block_on(GrabFocus::start(Async::new(client).unwrap(), &receiver)).unwrap();
        let mut line = Vec::new();
        std::io::BufReader::new(&server)
            .read_until(b'\n', &mut line)
            .unwrap();
        assert_eq!(line, b"\"EventStream\"\n");
        (receiver, focus, server)
    }

    #[test]
    fn stable_window_allows_both_checks_without_another_request() {
        let (id, watch, mut server) = pair();
        assert!(watch.current(&id));
        send_frame(
            &mut server,
            Event::WindowOpenedOrChanged { window: window(0) },
        );
        send_frame(&mut server, Event::WindowClosed { id: 8 });
        assert!(watch.current(&id));
        server.set_nonblocking(true).unwrap();
        assert_eq!(
            server.read(&mut [0]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert!(!watch.current("niri-window:other"));
    }

    #[test]
    fn observed_departure_is_final_even_if_focus_returns_before_consumption() {
        let (id, watch, mut server) = pair();
        assert!(watch.current(&id));
        for next in [1, 0] {
            send_frame(&mut server, Event::WindowFocusChanged { id: Some(next) });
        }
        assert!(!watch.current(&id));
        assert!(!watch.current(&id));
    }

    #[test]
    fn changed_window_identity_or_ignored_title_retires_the_edit() {
        let mut ignored = window(0);
        ignored.title = Some("virt-manager".into());
        let mut wrong_pid = window(0);
        wrong_pid.pid = Some(999);
        for event in [
            Event::WindowsChanged {
                windows: vec![window(1)],
            },
            Event::WindowsChanged {
                windows: vec![window(0), window(1)],
            },
            Event::WindowOpenedOrChanged { window: ignored },
            Event::WindowOpenedOrChanged { window: wrong_pid },
            Event::WindowOpenedOrChanged { window: window(2) },
            Event::WindowClosed { id: 0 },
            Event::WindowFocusChanged { id: None },
        ] {
            let (id, watch, mut server) = pair();
            send_frame(&mut server, event);
            assert!(!watch.current(&id));
        }
    }

    #[test]
    fn partial_unknown_or_closed_feed_cannot_keep_a_grab_valid() {
        for bytes in [&b"{\"WindowFocus"[..], &b"unknown\n"[..], &b"\n"[..]] {
            let (id, watch, mut server) = pair();
            server.write_all(bytes).unwrap();
            assert!(!watch.current(&id));
        }
        let (id, watch, server) = pair();
        drop(server);
        assert!(!watch.current(&id));
    }

    #[test]
    fn keyboard_readiness_is_checked_without_consuming_the_key() {
        use std::os::fd::AsRawFd;
        let (mut keyboard, mut source) = UnixStream::pair().unwrap();
        let fd = keyboard.as_raw_fd();
        assert!(keyboard_idle(fd));
        source.write_all(b"z").unwrap();
        assert!(!keyboard_idle(fd));
        let mut actual = [0];
        keyboard.read_exact(&mut actual).unwrap();
        assert_eq!(actual, *b"z");
        drop(source);
        assert!(!keyboard_idle(fd));
        for other in [None, Some("kde:4"), Some("gnome:3")] {
            assert!(GrabFocus::before_grab(other, Some(-1)).unwrap().is_none());
        }
    }
}
