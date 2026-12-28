//! Buffer only the already ordered prefix while the startup replies are in flight.
//! A full narrow subscription otherwise stalls zbus' single reader, even for
//! an unrelated reply. No callback is interpreted before owner verification.
use super::*;
use futures_lite::future;
use std::collections::VecDeque;
use std::num::NonZeroUsize;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_EVENTS: usize = KEY_QUEUE;
const MAX_BYTES: usize = 1024 * 1024;

// Only an interrupted, already polled registration is moved off the
// ordered reader. A completed registration is joined by the caller inline.
type Adding = Pin<Box<dyn Future<Output = zbus::Result<MessageStream>> + Send>>;

struct Registration<'a> {
    connection: &'a Connection,
    adding: Option<Adding>,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        let Some(adding) = self.adding.take() else {
            return;
        };
        // This is a separate lifetime bound. Never extend the startup budget
        // or keep the zbus subscriptions mutex forever. Only a returned stream
        // owns a match. Its normal Drop accounts for any other local users.
        let until = Instant::now() + STARTUP_TIMEOUT;
        crate::transport_task::detach(
            self.connection,
            async move {
                future::or(async { drop(adding.await) }, async {
                    async_io::Timer::at(until).await;
                })
                .await;
            },
            "lay-release-late-subscription",
        );
    }
}

async fn subscribe_rule(
    rule: MatchRule<'static>,
    connection: &Connection,
    capacity: Option<NonZeroUsize>,
) -> zbus::Result<MessageStream> {
    if !connection.is_bus() || rule.msg_type() != Some(Type::Signal) {
        return MessageStream::for_match_rule(rule, connection, capacity).await;
    }
    let bus = connection.clone();
    let mut registration = Registration {
        connection,
        adding: Some(Box::pin(async move {
            MessageStream::for_match_rule(rule, &bus, capacity).await
        })),
    };
    let reply = registration
        .adding
        .as_mut()
        .expect("new registration")
        .await;
    registration.adding = None;
    reply
}

pub(super) struct Startup {
    streams: JoinedMessages,
    prefix: VecDeque<Message>,
    remaining_bytes: usize,
    deadline: Instant,
}

impl Startup {
    pub(super) async fn subscribe(connection: &Connection) -> Result<Self, AdapterError> {
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        let first = subscribe_rule(
            signal_rule(IBUS_INTERFACE, "GlobalEngineChanged")?,
            connection,
            NonZeroUsize::new(LIFECYCLE_QUEUE),
        );
        let mut reader = Self {
            streams: Box::pin(before_deadline(first, deadline).await?),
            prefix: VecDeque::new(),
            remaining_bytes: MAX_BYTES,
            deadline,
        };
        for rule in [
            signal_rule(MARKER_INTERFACE, MARKER_MEMBER)?,
            owner_loss_rule()?,
            method_rule(FACTORY_INTERFACE, "CreateEngine")?,
        ] {
            reader = reader.register(connection, rule, LIFECYCLE_QUEUE).await?;
        }
        for member in ENGINE_CALLBACK_MEMBERS {
            let rule = method_rule(ENGINE_INTERFACE, member)?;
            let capacity = if matches!(*member, "ProcessKeyEvent" | "ProcessKeyEventAtomicV1") {
                KEY_QUEUE
            } else {
                LIFECYCLE_QUEUE
            };
            reader = reader.register(connection, rule, capacity).await?;
        }
        reader
            .register(
                connection,
                method_rule(PROPERTIES_INTERFACE, "Set")?,
                LIFECYCLE_QUEUE,
            )
            .await
    }

    async fn register(
        mut self,
        connection: &Connection,
        rule: MatchRule<'static>,
        capacity: usize,
    ) -> Result<Self, AdapterError> {
        let stream = self
            .while_reading(async {
                subscribe_rule(rule, connection, NonZeroUsize::new(capacity))
                    .await
                    .map_err(AdapterError::Bus)
            })
            .await?;
        self.streams = Box::pin(join_ordered_streams(self.streams, stream));
        Ok(self)
    }

    pub(super) async fn while_reading<T>(
        &mut self,
        operation: impl Future<Output = Result<T, AdapterError>>,
    ) -> Result<T, AdapterError> {
        let deadline = self.deadline;
        let timeout = async {
            async_io::Timer::at(deadline).await;
            Err(AdapterError::Timeout)
        };
        let collect = async {
            loop {
                let message = next_ordered_message(self.streams.as_mut())
                    .await
                    .ok_or(AdapterError::Cancelled)??;
                self.retain(message)?;
            }
        };
        // Poll the requested operation first when data and its reply arrive
        // together. The same absolute deadline covers registration and reads.
        future::or(timeout, future::or(operation, collect)).await
    }

    fn retain(&mut self, message: Message) -> Result<(), AdapterError> {
        if self.prefix.len() >= MAX_EVENTS {
            return Err(AdapterError::InvalidBootstrap(
                "startup message count exceeded",
            ));
        }
        self.remaining_bytes = self
            .remaining_bytes
            .checked_sub(message.data().bytes().len())
            .ok_or(AdapterError::InvalidBootstrap(
                "startup message size exceeded",
            ))?;
        self.prefix.push_back(message);
        Ok(())
    }

    pub(super) fn into_parts(self) -> (VecDeque<Message>, JoinedMessages) {
        (self.prefix, self.streams)
    }
}
