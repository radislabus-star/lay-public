//! Connections also used inside a synchronous D-Bus callback need a
//! separate I/O loop. Otherwise a blocked callback prevents its own reply.
//! This module owns no bus address, service, deadline or input decision.

use std::sync::OnceLock;
use zbus::{connection::Builder, Connection};
use zruntime::SharedRuntime;

pub(crate) async fn open(builder: Builder<'static>) -> zbus::Result<Connection> {
    static IO: OnceLock<SharedRuntime> = OnceLock::new();
    let runtime = match IO.get() {
        Some(runtime) => runtime,
        None => {
            // Acquire a separate runtime off the dispatch thread. zruntime's
            // helper drives it when the bootstrap call returns. Only this
            // acquisition may outlive cancellation, never the connection task.
            let runtime =
                blocking::unblock(|| zruntime::block_on(async { SharedRuntime::current() }))
                    .await?;
            IO.get_or_init(|| runtime)
        }
    };
    // Keep the task attached. If the caller's deadline expires, dropping it
    // cancels the build, including authentication and pending registration.
    runtime.spawn("lay-bus-connect", builder.build()).await?
}

#[cfg(test)]
#[path = "transport/tests.rs"]
mod tests;
