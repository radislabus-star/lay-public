//! Request and reply transport for a single Niri layout operation.

use std::os::unix::net::UnixStream;

use async_io::Async;
use futures_lite::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use niri_ipc::{Action, KeyboardLayouts, LayoutSwitchTarget, Reply, Request, Response};
use std::time::{Duration, Instant};

const MAX_REPLY_FRAME_BYTES: usize = 32 * 1024;

pub(super) fn switch(
    target_is_ru: bool,
    still_owned: impl Fn() -> bool,
    finish_ibus: impl FnOnce(Instant) -> Result<(), String>,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_millis(180);
    let live = || {
        if !still_owned() {
            Err("Niri layout intent is no longer current".to_owned())
        } else if Instant::now() >= deadline {
            Err("Niri layout deadline expired".to_owned())
        } else {
            Ok(())
        }
    };
    let operation = async {
        live()?;
        let mut channel = Channel::open().await?;
        let original = channel.snapshot().await?;
        let target = lay::desktop::niri::unique_layout_index(&original.names, target_is_ru)
            .and_then(|i| u8::try_from(i).ok())
            .ok_or("Niri target layout is missing or ambiguous")?;
        channel.confirm(&original, original.current_idx).await?;
        live()?;
        if original.current_idx != target {
            let switch = Action::SwitchLayout {
                layout: LayoutSwitchTarget::Index(target),
            };
            if !matches!(
                channel.exchange(Request::Action(switch)).await?,
                Response::Handled
            ) {
                return Err("Niri layout switch was not handled".to_owned());
            }
        }
        channel.confirm(&original, target).await?;
        live()?;
        finish_ibus(deadline)?;
        live()?;
        channel.confirm(&original, target).await?;
        live()
    };
    async_io::block_on(futures_lite::future::or(
        async {
            async_io::Timer::at(deadline).await;
            Err("Niri layout deadline expired".to_owned())
        },
        operation,
    ))
}

// The common IBus read is synchronous. The outer timer cannot interrupt
// it, so recheck the original deadline at the existing pre-switch fence.
// Commands already dispatched keep their normal bounded timeouts.
pub(super) fn finish_ibus(
    target_is_ru: bool,
    engine: &str,
    still_owned: impl Fn() -> bool,
    deadline: Instant,
) -> Result<(), String> {
    let current = || still_owned() && Instant::now() < deadline;
    super::complete_ibus_layout(target_is_ru, engine, current)?;
    if !current() || super::current_active_ime_layout_is_ru() != Some(target_is_ru) {
        return Err("IBus engine did not follow the current Niri layout intent".into());
    }
    Ok(())
}

impl Channel {
    async fn snapshot(&mut self) -> Result<KeyboardLayouts, &'static str> {
        match self.exchange(Request::KeyboardLayouts).await? {
            Response::KeyboardLayouts(layouts)
                if usize::from(layouts.current_idx) < layouts.names.len() =>
            {
                Ok(layouts)
            }
            _ => Err("Niri active group is missing or invalid"),
        }
    }

    async fn confirm(
        &mut self,
        original: &KeyboardLayouts,
        expected: u8,
    ) -> Result<(), &'static str> {
        let current = self.snapshot().await?;
        if current.names != original.names || current.current_idx != expected {
            return Err("Niri mapping or active group changed");
        }
        Ok(())
    }
}

struct Channel {
    socket: BufReader<Async<UnixStream>>,
}

impl Channel {
    async fn open() -> Result<Self, &'static str> {
        #[cfg(test)]
        let socket = {
            let socket = super::LAYOUT_STACK_PROBE
                .with(|probe| probe.borrow_mut().as_mut()?.niri_socket.take())
                .ok_or("Niri IPC test socket is missing")?;
            Async::new(socket).map_err(|_| "Niri IPC test socket setup failed")?
        };

        #[cfg(not(test))]
        let socket = {
            let path = std::env::var_os(niri_ipc::socket::SOCKET_PATH_ENV)
                .ok_or("Niri IPC socket path is missing")?;
            Async::<UnixStream>::connect(path)
                .await
                .map_err(|_| "Niri IPC connect failed")?
        };

        Ok(Self {
            socket: BufReader::new(socket),
        })
    }

    /// An exchange error ends the operation and its channel.
    async fn exchange(&mut self, request: Request) -> Result<Response, &'static str> {
        let mut frame =
            serde_json::to_vec(&request).map_err(|_| "Niri IPC request encoding failed")?;
        frame.push(b'\n');

        let socket = self.socket.get_mut();
        socket
            .write_all(&frame)
            .await
            .map_err(|_| "Niri IPC request write failed")?;
        socket
            .flush()
            .await
            .map_err(|_| "Niri IPC request flush failed")?;

        read_reply(&mut self.socket).await
    }
}

async fn read_reply(reader: impl AsyncBufRead + Unpin) -> Result<Response, &'static str> {
    let mut frame = Vec::new();
    reader
        .take(MAX_REPLY_FRAME_BYTES as u64)
        .read_until(b'\n', &mut frame)
        .await
        .map_err(|_| "Niri IPC reply read failed")?;

    if !frame.ends_with(b"\n") {
        return Err(if frame.len() == MAX_REPLY_FRAME_BYTES {
            "Niri IPC reply exceeds 32 KiB"
        } else {
            "Niri IPC reply ended before newline"
        });
    }

    let reply: Reply = serde_json::from_slice(&frame).map_err(|_| "Niri IPC invalid reply JSON")?;
    reply.map_err(|_| "Niri IPC returned an error")
}

#[cfg(test)]
#[path = "layout_sync/tests.rs"]
mod tests;
