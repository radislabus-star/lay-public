//! Keep work on its connection's own I/O runtime.
//!
//! zbus 6.9.0 no longer exposes the executor. Its connection-bound spawn
//! primitive is hidden upstream. Pin the version and verify both lifetimes
//! and the wire tests when upgrading it.

use std::{fmt, future::Future};
use zbus::{runtime::traits::TaskHandle, Connection};

/// Releasing the last owner cancels the observation, including before its
/// first poll. A task awaiting its own completion must never own this handle.
#[must_use]
pub(crate) struct Task {
    name: &'static str,
    handle: Box<dyn TaskHandle<()>>,
}

impl fmt::Debug for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Task").field(&self.name).finish()
    }
}

impl Task {
    pub(crate) async fn wait(&mut self) -> std::io::Result<()> {
        (&mut self.handle).await
    }
}

pub(crate) fn retain(
    connection: &Connection,
    work: impl Future<Output = ()> + Send + 'static,
    name: &'static str,
) -> Task {
    Task {
        name,
        handle: Box::new(connection.spawn(name, work)),
    }
}

pub(crate) fn detach(
    connection: &Connection,
    work: impl Future<Output = ()> + Send + 'static,
    name: &'static str,
) {
    connection.spawn(name, work).detach();
}

#[cfg(test)]
#[path = "transport_task/tests.rs"]
mod tests;
