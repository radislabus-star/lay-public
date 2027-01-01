use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;
use std::pin::Pin;
use std::time::{Duration, Instant};

use futures_lite::future;
use zbus::connection;
use zbus::message::Type;
use zbus::{wire::StructureBuilder, ObjectPath, OwnedVariant as OwnedValue};

use super::*;
use crate::atomic::td120_test_atomic_capability;
use crate::context_admission::rendezvous::RendezvousBegin;
use crate::engine::{LayIbusEngine, SurroundingTextSnapshot, WordInputMode};
use crate::output::{PROPOSAL_FRAME_READY, PROPOSAL_NATIVE_UNHANDLED};
use crate::protocol::SharedState;

impl ContextAdmissionAdapter {
    // Test-only arrival between a field read and a bridge publication.
    pub(crate) fn test_queue_word_input(&self) {
        let mut reducer = self.shared.reducer.lock().unwrap();
        let owner = reducer.owner().unwrap().clone();
        let header = HeaderKey::new(
            self.shared.connection_generation,
            ":1.0",
            871,
            owner.path.as_str(),
            "ProcessKeyEvent",
        )
        .unwrap();
        assert!(reducer.observe_key_start(&owner, header, KeyWordEffect::PossibleMutation));
    }
}

#[path = "tests/native_focus_restart.rs"]
mod native_focus_restart;
#[path = "tests/native_transfer.rs"]
mod native_transfer;
#[path = "tests/word_scope.rs"]
pub(crate) mod word_scope;

const ADAPTER_SENDER: &str = ":1.2";
const IBUS_SENDER: &str = ":1.0";
const DISPATCH_SENDER: &str = ":1.42";
const SOURCE_PATH: &str = "/io/github/radislabus_star/LayIme/engine/source";
const TARGET_PATH: &str = "/io/github/radislabus_star/LayIme/engine/target";
const CONTEXT_PATH: &str = "/org/freedesktop/IBus/InputContext_1";

// Test transport bookkeeping: one count per wire emission, even when a
// fixture deliberately repeats a serial.
#[derive(Default)]
struct DetachedCallbackReplyCounts {
    counts: BTreeMap<u32, usize>,
}

impl DetachedCallbackReplyCounts {
    fn insert(&mut self, serial: u32) -> bool {
        let count = self.counts.entry(serial).or_default();
        let previously_absent = *count == 0;
        *count += 1;
        previously_absent
    }

    fn remove(&mut self, serial: &u32) -> bool {
        let Some(count) = self.counts.get_mut(serial) else {
            return false;
        };
        *count -= 1;
        if *count == 0 {
            self.counts.remove(serial);
        }
        true
    }

    fn contains(&self, serial: &u32) -> bool {
        self.counts.contains_key(serial)
    }
}

struct ControlledPeer {
    connection: Connection,
    incoming: MessageStream,
    detached_callback_reply_serials: DetachedCallbackReplyCounts,
    requested_callback_replies: DetachedCallbackReplyCounts,
}

struct Harness {
    connection: Connection,
    peer: ControlledPeer,
    adapter: ContextAdmissionAdapter,
    observer: ContextAdmissionObserver,
    identity: BootstrapIdentity,
}

// This private peer stands in for the bus, including assignment of both
// sender names. Production connections never assign a peer's name.
#[expect(
    deprecated,
    reason = "zbus 6 bus-impl fixture for a named peer-to-peer bus"
)]
async fn controlled_pair() -> (Connection, ControlledPeer) {
    let (adapter_socket, peer_socket) = UnixStream::pair().unwrap();
    // Callers can already be running an async callback. Drive both halves
    // of the handshake concurrently without nesting a blocking executor.
    let (adapter, peer) = futures_lite::future::zip(
        connection::Builder::unix_stream(adapter_socket)
            .server(zbus::Guid::generate())
            .p2p()
            .unique_name(ADAPTER_SENDER)
            // This dispatcher leaf is disjoint from all engine paths.
            .serve_at("/org/lay/TestDispatcherReady", zbus::fdo::ObjectManager)
            .build(),
        connection::Builder::unix_stream(peer_socket)
            .p2p()
            .unique_name(IBUS_SENDER)
            .build(),
    )
    .await;
    let adapter_connection = adapter.unwrap();
    let peer_connection = peer.unwrap();
    let incoming = MessageStream::from(&peer_connection);
    (
        adapter_connection,
        ControlledPeer {
            connection: peer_connection,
            incoming,
            detached_callback_reply_serials: DetachedCallbackReplyCounts::default(),
            requested_callback_replies: DetachedCallbackReplyCounts::default(),
        },
    )
}

const UNKNOWN_OBJECT_ERROR: &str = "org.freedesktop.DBus.Error.UnknownObject";

async fn next_peer_message_raw(peer: &mut ControlledPeer) -> Message {
    let message = next_ordered_message(Pin::new(&mut peer.incoming))
        .await
        .expect("controlled peer stream remains open")
        .expect("controlled peer message");
    let header = message.header();
    if matches!(header.message_type(), Type::Error | Type::MethodReturn) {
        if let Some(serial) = header.reply_serial() {
            assert!(
                !peer.detached_callback_reply_serials.contains(&serial.get()),
                "unexpected reply to NO_REPLY_EXPECTED callback {serial}"
            );
        }
    }
    message
}

fn assert_absent_dispatcher_probe_reply(reply: &Message, serial: NonZeroU32) {
    let header = reply.header();
    assert_eq!(header.message_type(), Type::Error);
    assert_eq!(header.reply_serial(), Some(serial));
    assert_eq!(
        header.error_name().map(|name| name.as_str()),
        Some(UNKNOWN_OBJECT_ERROR)
    );
    // reply_dbus_error sends the generated error without a Sender on this
    // private peer connection. The error builder copies the caller to Destination.
    assert!(header.sender().is_none());
    assert_eq!(
        header.destination().map(|name| name.as_str()),
        Some(IBUS_SENDER)
    );
}

fn take_requested_callback_reply(peer: &mut ControlledPeer, message: &Message) -> bool {
    let header = message.header();
    let Some(serial) = header.reply_serial() else {
        return false;
    };
    if !peer.requested_callback_replies.contains(&serial.get()) {
        return false;
    }
    assert_absent_dispatcher_probe_reply(message, serial);
    assert!(peer.requested_callback_replies.remove(&serial.get()));
    true
}

async fn next_peer_message(peer: &mut ControlledPeer) -> Message {
    loop {
        let message = next_peer_message_raw(peer).await;
        if !take_requested_callback_reply(peer, &message) {
            return message;
        }
    }
}

// This declaration is used only where the fixture observes a wire MethodCall
// and invokes its adapter/engine callback directly. Registered RPCs, their
// normal replies, bootstrap and client signals keep their original send path.
fn declare_manually_dispatched_callback(
    peer: &mut ControlledPeer,
    message: &Message,
    expected_path: &str,
    expected_interface: &str,
) {
    let header = message.header();
    assert_eq!(header.message_type(), Type::MethodCall);
    assert_eq!(
        header.sender().map(|sender| sender.as_str()),
        Some(DISPATCH_SENDER)
    );
    assert_eq!(header.path().map(|path| path.as_str()), Some(expected_path));
    assert_eq!(
        header.interface().map(|interface| interface.as_str()),
        Some(expected_interface)
    );
    assert!(header.member().is_some());
    assert!(message
        .primary_header()
        .flags()
        .contains(zbus::message::Flags::NO_REPLY_EXPECTED));
    assert!(matches!(
        expected_interface,
        ENGINE_INTERFACE | FACTORY_INTERFACE | PROPERTIES_INTERFACE
    ));
    if expected_interface == FACTORY_INTERFACE {
        assert_eq!(expected_path, "/org/freedesktop/IBus/Factory");
        assert_eq!(
            header.member().map(|member| member.as_str()),
            Some("CreateEngine")
        );
    }
    if expected_interface == PROPERTIES_INTERFACE {
        assert_eq!(header.member().map(|member| member.as_str()), Some("Set"));
    }
    peer.detached_callback_reply_serials
        .insert(message.primary_header().serial_num().get());
}

async fn send_manually_dispatched_callback(
    peer: &mut ControlledPeer,
    message: &Message,
    expected_path: &str,
    expected_interface: &str,
) {
    declare_manually_dispatched_callback(peer, message, expected_path, expected_interface);
    peer.connection.send(message).await.unwrap();
}

fn global_engine_value(name: &str) -> OwnedValue {
    let descriptor = StructureBuilder::new()
        .add_field("IBusEngineDesc")
        .add_field(std::collections::HashMap::<String, OwnedValue>::new())
        .add_field(name)
        .add_field("Lay US")
        .add_field("controlled descriptor")
        .build()
        .unwrap();
    OwnedValue::try_from(descriptor).unwrap()
}

// Explicitly request UnknownObject outside the observed IBus interfaces.
// This probe is separate from the real NO_REPLY_EXPECTED fixture packet.
async fn send_absent_dispatcher_probe(peer: &mut ControlledPeer, serial: u32) {
    assert!(!peer.detached_callback_reply_serials.contains(&serial));
    let call = Message::method_call("/org/lay/TestDispatcherMissing", "Probe")
        .interface("org.lay.TestDispatcherProbe")
        .destination(ADAPTER_SENDER)
        .sender(IBUS_SENDER)
        .serial(NonZeroU32::new(serial).unwrap())
        .build(&())
        .unwrap();
    peer.requested_callback_replies.insert(serial);
    peer.connection.send(&call).await.unwrap();
}

// The standard Peer interface is outside the adapter's observed IBus rules.
// The socket dispatcher handles absent-object lookup before dispatching this
// later Ping. zbus 6.12 sends no error for these NO_REPLY_EXPECTED packets.
fn standard_dispatcher_ping() -> Message {
    Message::method_call("/org/lay/TestDispatcherReady", "Ping")
        .interface("org.freedesktop.DBus.Peer")
        .destination(ADAPTER_SENDER)
        .sender(IBUS_SENDER)
        .build(&())
        .unwrap()
}

fn assert_standard_dispatcher_ping_reply(reply: &Message, serial: NonZeroU32) {
    assert_eq!(reply.header().message_type(), Type::MethodReturn);
    assert_eq!(reply.header().reply_serial(), Some(serial));
    assert_eq!(
        reply.header().sender().map(|sender| sender.as_str()),
        Some(ADAPTER_SENDER)
    );
    assert_eq!(
        reply
            .header()
            .destination()
            .map(|destination| destination.as_str()),
        Some(IBUS_SENDER)
    );
    reply.body().deserialize::<()>().unwrap();
}

async fn fence_absent_manual_dispatch(peer: &mut ControlledPeer) {
    let ping = standard_dispatcher_ping();
    let serial = ping.primary_header().serial_num();
    assert!(!peer.detached_callback_reply_serials.contains(&serial.get()));
    assert!(!peer.requested_callback_replies.contains(&serial.get()));
    peer.connection.send(&ping).await.unwrap();
    // The Pong and every solicited reply must arrive. Neither can discharge
    // the other obligation. Any other signal, error or return fails.
    let mut pong_seen = false;
    while !pong_seen || !peer.requested_callback_replies.counts.is_empty() {
        let reply = next_peer_message_raw(peer).await;
        if take_requested_callback_reply(peer, &reply) {
            continue;
        }
        assert!(!pong_seen, "unexpected message after dispatcher Pong");
        assert_standard_dispatcher_ping_reply(&reply, serial);
        pong_seen = true;
    }
}

async fn complete_absent_manual_dispatch(peer: &mut ControlledPeer) {
    fence_absent_manual_dispatch(peer).await;
    // All recorded NO_REPLY_EXPECTED dispatches preceded the checked Pong.
    peer.detached_callback_reply_serials.counts.clear();
}

async fn serve_bootstrap(peer: &mut ControlledPeer, profile_name: &str) {
    serve_bootstrap_with_mode(peer, Some(profile_name), true).await;
}

async fn serve_bootstrap_with_mode(
    peer: &mut ControlledPeer,
    profile_name: Option<&str>,
    use_global_engine: bool,
) {
    serve_bootstrap_with_changes(peer, profile_name, use_global_engine, None).await;
}

async fn serve_bootstrap_with_changes(
    peer: &mut ControlledPeer,
    profile_name: Option<&str>,
    use_global_engine: bool,
    burst: Option<(usize, usize)>,
) {
    for step in 0..4 {
        let call = next_peer_message(peer).await;
        assert_eq!(call.header().message_type(), Type::MethodCall);
        let member = call.header().member().unwrap().as_str().to_owned();
        if let Some((_, count)) = burst.filter(|(before, _)| *before == step) {
            startup_tests::send_changes(peer, count).await;
        }
        match (step, member.as_str()) {
            (0, "GetNameOwner") | (1, "GetNameOwner") => {
                let name = call.body().deserialize::<String>().unwrap();
                let owner = match name.as_str() {
                    IBUS_NAME => IBUS_SENDER,
                    DBUS_NAME => DISPATCH_SENDER,
                    _ => panic!("unexpected bootstrap name {name}"),
                };
                peer.connection.reply(&call.header(), &owner).await.unwrap();
            }
            (2, "GetUseGlobalEngine") => {
                peer.connection
                    .reply(&call.header(), &use_global_engine)
                    .await
                    .unwrap();
            }
            (3, "Get") => {
                let (interface, property) = call.body().deserialize::<(String, String)>().unwrap();
                assert_eq!(interface, IBUS_INTERFACE);
                assert_eq!(property, "GlobalEngine");
                if let Some(profile_name) = profile_name {
                    peer.connection
                        .reply(&call.header(), &global_engine_value(profile_name))
                        .await
                        .unwrap();
                } else {
                    peer.connection
                        .reply_error(
                            &call.header(),
                            "org.freedesktop.DBus.Error.Failed",
                            &"No global engine.",
                        )
                        .await
                        .unwrap();
                }
            }
            _ => panic!("unexpected bootstrap step {step}: {member}"),
        }
    }
}

#[test]
fn td121_false_global_mode_refuses_authority_and_literal_delivery_is_exact() {
    zbus::block_on(async {
        let (connection, mut peer) = controlled_pair().await;
        let config = AdapterConfig::new(ConnectionGeneration(60), vec![profile("lay-us")]).unwrap();
        let pending = PendingContextAdapter::subscribe(connection.clone(), config)
            .await
            .unwrap();
        let (result, ()) = future::zip(
            pending.bootstrap(),
            serve_bootstrap_with_mode(&mut peer, Some("lay-us"), false),
        )
        .await;
        let (adapter, mut observer, identity) = result.unwrap();
        assert_eq!(identity.mode, GlobalEngineMode::UnsupportedOrFalse);
        assert!(adapter.current_owner().is_none());
        assert!(adapter.current_token().is_none());

        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let key = method_message(
            DISPATCH_SENDER,
            590,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(&mut peer, &key, TARGET_PATH, ENGINE_INTERFACE).await;
        let emitter = zbus::object_server::SignalEmitter::new(&connection, TARGET_PATH).unwrap();
        let (handled, observed) = future::zip(
            engine.process_key_event(key.header(), emitter, u32::from(b'a'), 30, 0),
            observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        let handled = handled.unwrap().handled();
        assert_exact_literal_delivery(&connection, &mut peer, TARGET_PATH, handled, "a").await;
        assert_eq!(engine.committed_tail.buffer, if handled { "a" } else { "" });
        assert!(engine.composition.buffer.is_empty());
        assert!(adapter.current_owner().is_none());
        assert!(adapter.current_token().is_none());
    });
}

#[test]
fn no_global_engine_bootstrap_keeps_observer_for_later_verified_lay_profile() {
    zbus::block_on(async {
        let (connection, mut peer) = controlled_pair().await;
        let config = AdapterConfig::new(ConnectionGeneration(60), vec![profile("lay-us")]).unwrap();
        let pending = PendingContextAdapter::subscribe(connection.clone(), config)
            .await
            .unwrap();
        let (result, ()) = future::zip(
            pending.bootstrap(),
            serve_bootstrap_with_mode(&mut peer, None, true),
        )
        .await;
        let (adapter, mut observer, identity) = result.expect("unset engine is a startup state");
        assert!(adapter.current_owner().is_none());
        assert!(adapter.current_token().is_none());

        let factory = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(5_900).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut peer,
            &factory,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        assert!(observer.process_next().await.unwrap());
        let callback = adapter
            .begin_factory_callback(&factory.header(), Instant::now(), profile("lay-us"))
            .await
            .unwrap();
        assert!(adapter.bind_factory_target(&callback, engine_path(SOURCE_PATH)));
        assert!(adapter.current_token().is_none());

        let changed = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
            .sender(IBUS_SENDER)
            .serial(NonZeroU32::new(5_901).unwrap())
            .build(&"lay-us")
            .unwrap();
        peer.connection.send(&changed).await.unwrap();
        assert!(observer.process_next().await.unwrap());
        let reducer = adapter.shared.reducer.lock().unwrap();
        assert!(matches!(reducer.profile, GlobalProfile::Lay(_)));
        assert!(reducer
            .source_free_factory
            .as_ref()
            .is_some_and(|reservation| {
                reservation.status == TicketStatus::Pending
                    && reservation.target_path.as_ref() == Some(&engine_path(SOURCE_PATH))
            }));
        drop(reducer);
        assert!(adapter.current_token().is_none());
        assert_eq!(identity.mode, GlobalEngineMode::Verified);
    });
}

#[test]
fn unset_global_engine_is_confirmed_in_current_compatibility_activation_without_signal() {
    zbus::block_on(async {
        let (mut harness, focus_position) = unset_global_engine_factory_harness().await;
        let begin = harness
            .adapter
            .begin_compatibility_activation(engine_path(SOURCE_PATH), focus_position);
        let serve = async {
            let call = next_peer_message(&mut harness.peer).await;
            assert_eq!(
                call.body().deserialize::<(String, String)>().unwrap(),
                (IBUS_INTERFACE.to_owned(), "CurrentInputContext".to_owned())
            );
            harness
                .peer
                .connection
                .reply(
                    &call.header(),
                    &OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap()),
                )
                .await
                .unwrap();
            let call = next_peer_message(&mut harness.peer).await;
            assert_eq!(
                call.header().member().map(|member| member.as_str()),
                Some("Get"),
                "unset bootstrap must read actual GlobalEngine before its marker"
            );
            assert_eq!(
                call.body().deserialize::<(String, String)>().unwrap(),
                (IBUS_INTERFACE.to_owned(), "GlobalEngine".to_owned())
            );
            harness
                .peer
                .connection
                .reply(&call.header(), &global_engine_value("lay-us"))
                .await
                .unwrap();
            forward_marker(&mut harness.peer).await;
        };
        let (fence, ()) = future::zip(begin, serve).await;
        let fence = fence.expect("same-name cold activation must not need a change signal");
        assert!(harness.observer.process_next().await.unwrap());
        let ActivationOutcome::SourceFree(grant) =
            harness.adapter.finish_activation(fence).unwrap()
        else {
            panic!("cold activation cannot transfer previous text")
        };
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert_eq!(grant.receipt_origin, ReceiptOrigin::CompatibilityProperty);
        assert_eq!(grant.target_activation.context, context(CONTEXT_PATH));
        assert_eq!(
            harness.adapter.shared.reducer.lock().unwrap().profile,
            GlobalProfile::Lay(profile("lay-us"))
        );
    });
}

async fn unset_global_engine_factory_harness() -> (Harness, Sequence) {
    let (connection, mut peer) = controlled_pair().await;
    complete_absent_manual_dispatch(&mut peer).await;
    let config = AdapterConfig::new(
        ConnectionGeneration(60),
        vec![profile("lay-us"), profile("lay-ru")],
    )
    .unwrap()
    .with_acquisition_budget(Duration::from_millis(250));
    let pending = PendingContextAdapter::subscribe(connection.clone(), config)
        .await
        .unwrap();
    let (result, ()) = future::zip(
        pending.bootstrap(),
        serve_bootstrap_with_mode(&mut peer, None, true),
    )
    .await;
    let (adapter, mut observer, identity) = result.unwrap();
    assert_eq!(identity.profile, GlobalProfile::Unset);
    let factory = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
        .interface(FACTORY_INTERFACE)
        .sender(DISPATCH_SENDER)
        .serial(NonZeroU32::new(6_100).unwrap())
        .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
        .build(&"lay-us")
        .unwrap();
    send_manually_dispatched_callback(
        &mut peer,
        &factory,
        "/org/freedesktop/IBus/Factory",
        FACTORY_INTERFACE,
    )
    .await;
    assert!(observer.process_next().await.unwrap());
    let callback = adapter
        .begin_factory_callback(&factory.header(), Instant::now(), profile("lay-us"))
        .await
        .unwrap();
    assert!(adapter.bind_factory_target(&callback, engine_path(SOURCE_PATH)));
    let focus = method_message(
        DISPATCH_SENDER,
        6_101,
        SOURCE_PATH,
        ENGINE_INTERFACE,
        "FocusIn",
    );
    send_manually_dispatched_callback(&mut peer, &focus, SOURCE_PATH, ENGINE_INTERFACE).await;
    assert!(observer.process_next().await.unwrap());
    let position = adapter
        .observe_callback(&focus.header(), Instant::now())
        .await
        .unwrap()
        .position;
    (
        Harness {
            connection,
            peer,
            adapter,
            observer,
            identity,
        },
        position,
    )
}

async fn next_global_engine_confirmation(peer: &mut ControlledPeer) -> Message {
    let call = next_peer_message(peer).await;
    assert_eq!(
        call.header().interface().map(|name| name.as_str()),
        Some(PROPERTIES_INTERFACE)
    );
    assert_eq!(
        call.header().member().map(|name| name.as_str()),
        Some("Get")
    );
    assert_eq!(
        call.body().deserialize::<(String, String)>().unwrap(),
        (IBUS_INTERFACE.to_owned(), "GlobalEngine".to_owned())
    );
    call
}

#[test]
fn unset_global_engine_native_confirmation_keeps_exact_context_without_context_get() {
    zbus::block_on(async {
        let (mut harness, position) = unset_global_engine_factory_harness().await;
        let begin = harness.adapter.begin_native_activation(
            engine_path(SOURCE_PATH),
            context(CONTEXT_PATH),
            position,
        );
        let serve = async {
            let call = next_global_engine_confirmation(&mut harness.peer).await;
            harness
                .peer
                .connection
                .reply(&call.header(), &global_engine_value("lay-us"))
                .await
                .unwrap();
            forward_marker(&mut harness.peer).await;
        };
        let (fence, ()) = future::zip(begin, serve).await;
        let fence = fence.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        let ActivationOutcome::SourceFree(grant) =
            harness.adapter.finish_activation(fence).unwrap()
        else {
            panic!("fresh confirmation cannot carry old text")
        };
        assert_eq!(grant.target_activation.context, context(CONTEXT_PATH));
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert_eq!(grant.receipt_origin, ReceiptOrigin::Native);
    });
}

#[test]
fn unset_global_engine_confirmation_rejects_foreign_other_lay_and_invalid_descriptor() {
    zbus::block_on(async {
        for value in [
            global_engine_value("xkb:us::eng"),
            global_engine_value("lay-ru"),
            OwnedValue::from(zbus::Str::from("lay-us")),
        ] {
            let (mut harness, position) = unset_global_engine_factory_harness().await;
            let begin = harness.adapter.begin_native_activation(
                engine_path(SOURCE_PATH),
                context(CONTEXT_PATH),
                position,
            );
            let serve = async {
                let call = next_global_engine_confirmation(&mut harness.peer).await;
                harness
                    .peer
                    .connection
                    .reply(&call.header(), &value)
                    .await
                    .unwrap();
            };
            let (result, ()) = future::zip(begin, serve).await;
            assert!(result.is_err());
            assert!(harness.adapter.current_token().is_none());
            assert!(harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .request
                .is_none());
        }
    });
}

#[test]
fn unset_global_engine_confirmation_cannot_revive_revoked_acquisition() {
    zbus::block_on(async {
        let (mut harness, position) = unset_global_engine_factory_harness().await;
        let begin = harness.adapter.begin_native_activation(
            engine_path(SOURCE_PATH),
            context(CONTEXT_PATH),
            position,
        );
        let serve = async {
            let call = next_global_engine_confirmation(&mut harness.peer).await;
            let changed = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
                .sender(IBUS_SENDER)
                .build(&"xkb:us::eng")
                .unwrap();
            harness.peer.connection.send(&changed).await.unwrap();
            assert!(harness.observer.process_next().await.unwrap());
            // A valid late reply must not reverse the observed owner loss.
            harness
                .peer
                .connection
                .reply(&call.header(), &global_engine_value("lay-us"))
                .await
                .unwrap();
        };
        let (result, ()) = future::zip(begin, serve).await;
        assert!(result.is_err());
        assert!(harness.adapter.current_token().is_none());
        assert_eq!(
            harness.adapter.shared.reducer.lock().unwrap().profile,
            GlobalProfile::Foreign(profile("xkb:us::eng"))
        );
    });
}

#[test]
fn unset_global_engine_confirmation_uses_original_deadline_and_cancellation() {
    zbus::block_on(async {
        for cancel in [false, true] {
            let (mut harness, position) = unset_global_engine_factory_harness().await;
            let adapter = harness.adapter.clone();
            let begin = harness.adapter.begin_native_activation(
                engine_path(SOURCE_PATH),
                context(CONTEXT_PATH),
                position,
            );
            let serve = async {
                let _unanswered = next_global_engine_confirmation(&mut harness.peer).await;
                if cancel {
                    adapter.cancel_observer();
                }
            };
            let started = Instant::now();
            let (result, ()) = future::zip(begin, serve).await;
            if cancel {
                assert!(matches!(result, Err(AdapterError::Denied)));
            } else {
                assert!(matches!(result, Err(AdapterError::Timeout)));
            }
            assert!(started.elapsed() < Duration::from_secs(2));
            assert!(harness.adapter.current_token().is_none());
            assert!(harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .request
                .is_none());
        }
    });
}

#[test]
fn td121_unverified_bootstrap_failure_is_bounded_and_fresh_literal_has_no_transfer_authority() {
    zbus::block_on(async {
        let (connection, mut peer) = controlled_pair().await;
        let config = AdapterConfig::new(ConnectionGeneration(59), vec![profile("lay-us")]).unwrap();
        let pending = PendingContextAdapter::subscribe(connection, config)
            .await
            .unwrap();
        let malformed_peer = async {
            for step in 0..3 {
                let call = next_peer_message(&mut peer).await;
                match step {
                    0 | 1 => {
                        let name = call.body().deserialize::<String>().unwrap();
                        let owner = if name == IBUS_NAME {
                            IBUS_SENDER
                        } else {
                            DISPATCH_SENDER
                        };
                        peer.connection.reply(&call.header(), &owner).await.unwrap();
                    }
                    2 => peer
                        .connection
                        .reply(&call.header(), &"not-a-boolean")
                        .await
                        .unwrap(),
                    _ => unreachable!(),
                }
            }
        };
        let completed = future::race(
            async {
                let (result, ()) = future::zip(pending.bootstrap(), malformed_peer).await;
                assert!(matches!(result, Err(AdapterError::InvalidBootstrap(_))));
                true
            },
            async {
                async_io::Timer::after(Duration::from_millis(50)).await;
                false
            },
        )
        .await;
        assert!(
            completed,
            "malformed bootstrap must fail without an async hang"
        );

        let mut fresh = bootstrap_harness().await;
        assert!(fresh.adapter.current_owner().is_none());
        assert!(fresh.adapter.current_token().is_none());
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(fresh.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let key = method_message(
            DISPATCH_SENDER,
            591,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(&mut fresh.peer, &key, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let emitter =
            zbus::object_server::SignalEmitter::new(&fresh.connection, TARGET_PATH).unwrap();
        let (handled, observed) = future::zip(
            engine.process_key_event(key.header(), emitter, u32::from(b'a'), 30, 0),
            fresh.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        let handled = handled.unwrap().handled();
        assert_exact_literal_delivery(
            &fresh.connection,
            &mut fresh.peer,
            TARGET_PATH,
            handled,
            "a",
        )
        .await;
        assert_eq!(engine.committed_tail.buffer, if handled { "a" } else { "" });
        assert!(engine.composition.buffer.is_empty());
        assert!(fresh.adapter.current_owner().is_none());
        assert!(fresh.adapter.current_token().is_none());
    });
}

async fn bootstrap_harness() -> Harness {
    bootstrap_harness_with_budget(Duration::from_millis(250)).await
}

async fn bootstrap_harness_with_budget(acquisition_budget: Duration) -> Harness {
    bootstrap_harness_with_profile_and_budget("lay-us", acquisition_budget).await
}

async fn bootstrap_harness_with_profile_and_budget(
    profile_name: &str,
    acquisition_budget: Duration,
) -> Harness {
    bootstrap_harness_with_profiles_and_budget(
        profile_name,
        vec![profile("lay-us")],
        acquisition_budget,
    )
    .await
}

async fn bootstrap_harness_with_profiles_and_budget(
    profile_name: &str,
    profiles: Vec<EngineProfile>,
    acquisition_budget: Duration,
) -> Harness {
    let config = AdapterConfig::new(ConnectionGeneration(60), profiles)
        .unwrap()
        .with_acquisition_budget(acquisition_budget);
    bootstrap_harness_with_config(profile_name, config).await
}

async fn bootstrap_harness_with_config(profile_name: &str, config: AdapterConfig) -> Harness {
    let (connection, mut peer) = controlled_pair().await;
    complete_absent_manual_dispatch(&mut peer).await;
    let pending = PendingContextAdapter::subscribe(connection.clone(), config)
        .await
        .unwrap();
    let (result, ()) = future::zip(
        pending.bootstrap(),
        serve_bootstrap(&mut peer, profile_name),
    )
    .await;
    let (adapter, observer, identity) = result.unwrap();
    Harness {
        connection,
        peer,
        adapter,
        observer,
        identity,
    }
}

fn profile(name: &str) -> EngineProfile {
    EngineProfile::new(name).unwrap()
}

fn engine_path(path: &str) -> EnginePath {
    EnginePath::new(path).unwrap()
}

fn context(path: &str) -> ContextKey {
    ContextKey::new(ConnectionGeneration(60), path).unwrap()
}

fn ime_config() -> lay::config::LayConfig {
    lay::config::LayConfig {
        text_backend: "ime".to_string(),
        // This shared adapter fixture exercises the auxiliary presentation
        // contract. GNOME inline publication has an explicit separate fixture.
        layout_backend: "kde".to_string(),
        // Preserve diagnostics explicitly enabled by the process sandbox;
        // constructing a replacement engine must not silently disable them.
        debug_action_log: lay::config::LayConfig::load().debug_action_log,
        ..lay::config::LayConfig::default()
    }
}

async fn forward_marker(peer: &mut ControlledPeer) {
    let marker = next_peer_message(peer).await;
    assert_eq!(marker.header().message_type(), Type::Signal);
    assert_eq!(
        marker.header().interface().unwrap().as_str(),
        MARKER_INTERFACE
    );
    assert_eq!(marker.header().member().unwrap().as_str(), MARKER_MEMBER);
    let nonce = marker.body().deserialize::<u64>().unwrap();
    let forwarded = Message::signal(MARKER_PATH, MARKER_INTERFACE, MARKER_MEMBER)
        .sender(ADAPTER_SENDER)
        .build(&nonce)
        .unwrap();
    peer.connection.send(&forwarded).await.unwrap();
}

async fn literal_effects(
    connection: &Connection,
    peer: &mut ControlledPeer,
    path: &str,
) -> Vec<Message> {
    connection
        .emit_signal(None::<&str>, path, "org.lay.Proof", "LiteralSettled", &())
        .await
        .unwrap();
    future::race(
        async {
            let mut effects = Vec::new();
            loop {
                let message = next_peer_message(peer).await;
                let header = message.header();
                assert_eq!(header.message_type(), Type::Signal);
                assert_eq!(header.path().map(|value| value.as_str()), Some(path));
                let interface = header.interface().unwrap().as_str().to_owned();
                let member = header.member().unwrap().as_str().to_owned();
                if interface == "org.lay.Proof" {
                    assert_eq!(member, "LiteralSettled");
                    return effects;
                }
                assert_eq!(interface, ENGINE_INTERFACE);
                match member.as_str() {
                    "UpdatePreeditText" => {
                        let body = message.body();
                        let (text, cursor, visible, mode) = body
                            .deserialize::<(zbus::Variant<'_>, u32, bool, u32)>()
                            .unwrap();
                        assert_eq!(
                            crate::ibus_interface::ibus_text_value_to_string(&text).as_deref(),
                            Some("")
                        );
                        assert_eq!((cursor, visible, mode), (0, false, 0));
                    }
                    "HidePreeditText" => {}
                    "CommitText" | "DeleteSurroundingText" | "ForwardKeyEvent" => {
                        effects.push(message);
                    }
                    member => panic!("unexpected literal-path engine effect {member}"),
                }
            }
        },
        async {
            async_io::Timer::after(Duration::from_millis(10)).await;
            panic!("literal effect FIFO marker timed out")
        },
    )
    .await
}

async fn assert_exact_literal_delivery(
    connection: &Connection,
    peer: &mut ControlledPeer,
    path: &str,
    handled: bool,
    expected: &str,
) {
    let effects = literal_effects(connection, peer, path).await;
    if handled {
        assert_eq!(
            effects.len(),
            1,
            "handled literal requires exactly one effect"
        );
        assert_eq!(effects[0].header().member().unwrap().as_str(), "CommitText");
        let body = effects[0].body();
        let value = body.deserialize::<zbus::Variant<'_>>().unwrap();
        assert_eq!(
            crate::ibus_interface::ibus_text_value_to_string(&value).as_deref(),
            Some(expected)
        );
    } else {
        assert!(
            effects.is_empty(),
            "native literal must not emit an engine effect"
        );
    }
}

async fn serve_current_context_and_marker(peer: &mut ControlledPeer) {
    let call = next_peer_message(peer).await;
    assert_eq!(
        call.header().member().map(|m| m.as_str()),
        Some("Get"),
        "{:?}",
        call.header()
    );
    let (interface, property) = call.body().deserialize::<(String, String)>().unwrap();
    assert_eq!(interface, IBUS_INTERFACE);
    assert_eq!(property, "CurrentInputContext");
    let value = OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap());
    peer.connection.reply(&call.header(), &value).await.unwrap();
    forward_marker(peer).await;
}

async fn serve_ping_and_marker(peer: &mut ControlledPeer) {
    let call = next_peer_message(peer).await;
    assert_eq!(call.header().member().unwrap().as_str(), "Ping");
    let value = call.body().deserialize::<OwnedValue>().unwrap();
    peer.connection.reply(&call.header(), &value).await.unwrap();
    forward_marker(peer).await;
}

async fn complete_native_activation(harness: &mut Harness) -> ActivationGrant {
    let begin = harness.adapter.begin_native_activation(
        engine_path(SOURCE_PATH),
        context(CONTEXT_PATH),
        Default::default(),
    );
    let (fence, ()) = future::zip(begin, forward_marker(&mut harness.peer)).await;
    let fence = fence.unwrap();
    assert!(harness.observer.process_next().await.unwrap());
    match harness.adapter.finish_activation(fence).unwrap() {
        ActivationOutcome::SourceFree(grant) => grant,
        ActivationOutcome::Transfer(_) => panic!("initial activation cannot transfer text"),
        ActivationOutcome::ResetUnknown(_) => panic!("initial activation was not reset"),
    }
}

fn method_message(sender: &str, serial: u32, path: &str, interface: &str, member: &str) -> Message {
    let builder = Message::method_call(path, member)
        .interface(interface)
        .sender(sender)
        .serial(NonZeroU32::new(serial).unwrap())
        .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED);
    if interface == ENGINE_INTERFACE && member == "ProcessKeyEvent" {
        // Header-only admission fixtures still need a valid wire signature.
        // Semantic key fixtures send their actual tuple through typed helpers.
        builder.build(&(0u32, 0u32, 0u32)).unwrap()
    } else {
        builder.build(&()).unwrap()
    }
}

#[test]
fn explicit_activation_deadline_still_requires_the_ordered_context_marker() {
    zbus::block_on(async {
        let mut config = AdapterConfig::new(ConnectionGeneration(60), vec![profile("lay-us")])
            .unwrap()
            .with_acquisition_budget(Duration::from_millis(250));
        // Exhaust the default budget without sleeping. The platform deadline
        // must be used by the existing acquisition, not a second grant path.
        config.activation_budget = Duration::ZERO;
        let mut harness = bootstrap_harness_with_config("lay-us", config).await;
        let focus = observed_compatibility_focus(&mut harness, 165_190).await;
        harness
            .adapter
            .start_compatibility_activation_with_deadline(
                engine_path(TARGET_PATH),
                focus.position,
                std::future::ready(Some(Instant::now() + Duration::from_millis(250))),
            )
            .unwrap();
        assert!(harness.adapter.current_token().is_none());
        future::or(
            async {
                serve_current_context_and_marker(&mut harness.peer).await;
                assert!(harness.adapter.current_token().is_none());
                assert!(harness.observer.process_next().await.unwrap());
                let token = harness
                    .adapter
                    .current_token()
                    .expect("ordered marker grants context");
                assert_eq!(token.owner_path(), TARGET_PATH);
                assert!(harness.adapter.revalidate(&token));
            },
            async {
                async_io::Timer::after(Duration::from_secs(2)).await;
                panic!("explicit activation deadline did not complete");
            },
        )
        .await;
    });
}

async fn observed_compatibility_focus(harness: &mut Harness, serial: u32) -> ObservedCallback {
    let message = method_message(
        DISPATCH_SENDER,
        serial,
        TARGET_PATH,
        ENGINE_INTERFACE,
        "FocusIn",
    );
    send_manually_dispatched_callback(&mut harness.peer, &message, TARGET_PATH, ENGINE_INTERFACE)
        .await;
    assert!(harness.observer.process_next().await.unwrap());
    harness
        .adapter
        .observe_callback(&message.header(), Instant::now())
        .await
        .unwrap()
}

#[test]
fn activation_focus_metadata_refuses_missing_revoked_and_evicted_observations() {
    let connection = ConnectionGeneration(60);
    let store = CallbackStampStore::with_capacity(connection, OwnerGeneration(0), 3);
    let publish = |serial, member, path| {
        let message = method_message(DISPATCH_SENDER, serial, path, ENGINE_INTERFACE, member);
        assert!(store.publish(IngressStamp {
            header: HeaderKey::from_zbus_header(connection, &message.header()).unwrap(),
            position: u64::from(serial),
            disposition: IngressDisposition::Passive,
        }));
    };
    assert!(!store.is_current_focus(TARGET_PATH, &1));
    publish(1, "FocusIn", TARGET_PATH);
    assert!(store.is_current_focus(TARGET_PATH, &1));
    publish(2, "FocusOut", SOURCE_PATH);
    assert!(
        store.is_current_focus(TARGET_PATH, &1),
        "old unrelated FocusOut is not this field's lifecycle"
    );
    publish(3, "FocusOut", TARGET_PATH);
    assert!(!store.is_current_focus(TARGET_PATH, &1));
    publish(4, "FocusInId", SOURCE_PATH);
    assert!(
        !store.is_current_focus(TARGET_PATH, &1),
        "eviction cannot restore an old focus"
    );
    assert!(store.is_current_focus(SOURCE_PATH, &4));
    store.revoke();
    assert!(!store.is_current_focus(SOURCE_PATH, &4));
    publish(5, "FocusIn", TARGET_PATH);
    assert!(store.is_current_focus(TARGET_PATH, &5));
    publish(6, "FocusIn", SOURCE_PATH);
    assert!(
        !store.is_current_focus(TARGET_PATH, &5),
        "a newer engine focus supersedes this callback"
    );
    store.terminate_observer();
    assert!(!store.is_current_focus(SOURCE_PATH, &6));
}

#[test]
fn queued_compatibility_activation_ignores_obsolete_focus_without_revoking_current_request() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(250)).await;
        let mut focuses = Vec::new();
        // Match the physical Chrome failure: all three calls enter the ordered
        // observer before either FocusIn handler acquires the engine interface.
        for (serial, member) in [
            (165_200, "FocusIn"),
            (165_201, "FocusOut"),
            (165_202, "FocusIn"),
        ] {
            let message = method_message(
                DISPATCH_SENDER,
                serial,
                TARGET_PATH,
                ENGINE_INTERFACE,
                member,
            );
            send_manually_dispatched_callback(
                &mut harness.peer,
                &message,
                TARGET_PATH,
                ENGINE_INTERFACE,
            )
            .await;
            assert!(harness.observer.process_next().await.unwrap());
            if member == "FocusIn" {
                focuses.push(message);
            }
        }
        let obsolete = harness
            .adapter
            .observe_callback(&focuses[0].header(), Instant::now())
            .await
            .unwrap();
        let current = harness
            .adapter
            .observe_callback(&focuses[1].header(), Instant::now())
            .await
            .unwrap();
        assert!(
            harness
                .adapter
                .start_compatibility_activation_with_deadline(
                    engine_path(TARGET_PATH),
                    obsolete.position,
                    std::future::ready(Some(Instant::now() + Duration::from_millis(250))),
                )
                .is_err(),
            "an obsolete FocusIn must not open a request after a later FocusOut/FocusIn"
        );
        assert!(harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .request
            .is_none());
        harness
            .adapter
            .start_compatibility_activation_with_deadline(
                engine_path(TARGET_PATH),
                current.position,
                std::future::ready(Some(Instant::now() + Duration::from_millis(250))),
            )
            .unwrap();
        let request = harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .request
            .as_ref()
            .unwrap()
            .generation;
        assert!(harness.adapter.current_token().is_none());
        assert!(harness
            .adapter
            .start_compatibility_activation_with_deadline(
                engine_path(TARGET_PATH),
                obsolete.position,
                std::future::ready(Some(Instant::now() + Duration::from_millis(250))),
            )
            .is_err());
        assert_eq!(
            harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .request
                .as_ref()
                .unwrap()
                .generation,
            request
        );
        serve_current_context_and_marker(&mut harness.peer).await;
        assert!(harness.adapter.current_token().is_none());
        assert!(harness.observer.process_next().await.unwrap());
        let token = harness
            .adapter
            .current_token()
            .expect("only the current ordered marker grants context");
        assert_eq!(token.owner_path(), TARGET_PATH);
        assert!(harness.adapter.revalidate(&token));
    });
}

#[test]
fn controlled_p2p_bootstrap_and_compatibility_get_marker_are_real_zbus() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        assert_eq!(harness.identity.ibus_owner, IBUS_SENDER);
        assert_eq!(harness.identity.own_sender, ADAPTER_SENDER);
        assert_eq!(harness.identity.engine_callback_sender, DISPATCH_SENDER);
        assert_eq!(harness.identity.mode, GlobalEngineMode::Verified);
        assert_eq!(
            harness.identity.profile,
            GlobalProfile::Lay(profile("lay-us"))
        );

        let begin = harness
            .adapter
            .begin_compatibility_activation(engine_path(SOURCE_PATH), Default::default());
        let (fence, ()) =
            future::zip(begin, serve_current_context_and_marker(&mut harness.peer)).await;
        let fence = fence.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        let ActivationOutcome::SourceFree(grant) =
            harness.adapter.finish_activation(fence).unwrap()
        else {
            panic!("initial compatibility receipt cannot transfer text")
        };
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert_eq!(grant.receipt_origin, ReceiptOrigin::CompatibilityProperty);
    });
}

#[test]
fn controlled_p2p_native_marker_has_zero_get_and_ping_echo_returns_token() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let grant = complete_native_activation(&mut harness).await;
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert_eq!(grant.receipt_origin, ReceiptOrigin::Native);

        let begin = harness.adapter.begin_bridge_fence();
        let (fence, ()) = future::zip(begin, serve_ping_and_marker(&mut harness.peer)).await;
        let fence = fence.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        let token = harness.adapter.finish_bridge_fence(fence).unwrap();
        assert!(harness.adapter.revalidate(&token));
    });
}

#[test]
fn bridge_fence_waits_for_activation_then_observes_a_fresh_ping() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let (activation, activation_marker) = future::zip(
            harness.adapter.begin_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            ),
            next_peer_message(&mut harness.peer),
        )
        .await;
        let _activation = activation.unwrap();
        assert_eq!(
            activation_marker.header().member().unwrap().as_str(),
            MARKER_MEMBER
        );
        let nonce = activation_marker.body().deserialize::<u64>().unwrap();
        let completed = std::sync::atomic::AtomicBool::new(false);
        let begin = async {
            let result = harness.adapter.begin_bridge_fence().await;
            completed.store(true, Ordering::Release);
            result
        };
        let peer = async {
            let ping = next_peer_message(&mut harness.peer).await;
            assert_eq!(ping.header().member().unwrap().as_str(), "Ping");
            let value = ping.body().deserialize::<OwnedValue>().unwrap();
            harness
                .peer
                .connection
                .reply(&ping.header(), &value)
                .await
                .unwrap();
            // Hold the activation marker until the bridge actually waits on
            // the existing admission event. No sleep decides event order.
            while harness.adapter.shared.changed.total_listeners() == 0 {
                if completed.load(Ordering::Acquire) {
                    return;
                }
                future::yield_now().await;
            }
            let marker = Message::signal(MARKER_PATH, MARKER_INTERFACE, MARKER_MEMBER)
                .sender(ADAPTER_SENDER)
                .build(&nonce)
                .unwrap();
            harness.peer.connection.send(&marker).await.unwrap();
            assert!(harness.observer.process_next().await.unwrap());
            assert!(harness.adapter.current_owner().is_some());
            // The pre-activation Ping cannot certify the new owner.
            serve_ping_and_marker(&mut harness.peer).await;
            assert!(harness.observer.process_next().await.unwrap());
        };
        let (fence, ()) = future::or(future::zip(begin, peer), async {
            async_io::Timer::after(Duration::from_secs(2)).await;
            panic!("controlled activation/bridge handoff did not complete");
        })
        .await;
        let token = harness.adapter.finish_bridge_fence(fence.unwrap()).unwrap();
        assert!(harness.adapter.revalidate(&token));
        assert_eq!(token.owner_path(), TARGET_PATH);
    });
}

#[test]
fn bridge_fence_activation_timeout_keeps_the_activation_fence() {
    zbus::block_on(async {
        let config = AdapterConfig::new(ConnectionGeneration(60), vec![profile("lay-us")])
            .unwrap()
            .with_acquisition_budget(Duration::from_millis(250));
        let mut harness = bootstrap_harness_with_config(
            "lay-us",
            AdapterConfig {
                bridge_budget: Duration::from_millis(10),
                ..config
            },
        )
        .await;
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        let marker = next_peer_message(&mut harness.peer).await;
        let activation_nonce = marker.body().deserialize::<u64>().unwrap();
        let respond = async {
            let ping = next_peer_message(&mut harness.peer).await;
            assert_eq!(ping.header().member().unwrap().as_str(), "Ping");
            let value = ping.body().deserialize::<OwnedValue>().unwrap();
            harness
                .peer
                .connection
                .reply(&ping.header(), &value)
                .await
                .unwrap();
        };
        let (result, ()) = future::zip(harness.adapter.begin_bridge_fence(), respond).await;
        assert!(matches!(result, Err(AdapterError::Timeout)), "{result:?}");
        {
            let pending = harness.adapter.shared.pending.lock().unwrap();
            assert_eq!(pending.as_ref().unwrap().nonce.0, activation_nonce);
        }
        let forwarded = Message::signal(MARKER_PATH, MARKER_INTERFACE, MARKER_MEMBER)
            .sender(ADAPTER_SENDER)
            .build(&activation_nonce)
            .unwrap();
        harness.peer.connection.send(&forwarded).await.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        assert!(harness.adapter.current_owner().is_some());
    });
}

#[test]
fn bridge_fence_never_replaces_another_bridge_fence() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        complete_native_activation(&mut harness).await;
        let (first, ()) = future::zip(
            harness.adapter.begin_bridge_fence(),
            serve_ping_and_marker(&mut harness.peer),
        )
        .await;
        let first = first.unwrap();
        let respond = async {
            let ping = next_peer_message(&mut harness.peer).await;
            let value = ping.body().deserialize::<OwnedValue>().unwrap();
            harness
                .peer
                .connection
                .reply(&ping.header(), &value)
                .await
                .unwrap();
        };
        let (second, ()) = future::zip(harness.adapter.begin_bridge_fence(), respond).await;
        assert!(matches!(second, Err(AdapterError::Busy)));
        assert!(harness.observer.process_next().await.unwrap());
        let token = harness.adapter.finish_bridge_fence(first).unwrap();
        assert!(harness.adapter.revalidate(&token));
    });
}

#[test]
fn td121_slow_compatibility_get_does_not_hold_actual_key_callback() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(80)).await;
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        assert!(engine.live_composition_enabled());
        let focus = method_message(
            DISPATCH_SENDER,
            610,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusIn",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let activation = async {
            let (started, observed) = future::zip(
                engine.activate_context_from_header(&focus.header(), Instant::now(), None),
                harness.observer.process_next(),
            )
            .await;
            assert!(observed.unwrap());
            assert!(started);
        };
        assert!(
            future::race(
                async {
                    activation.await;
                    true
                },
                async {
                    async_io::Timer::after(Duration::from_millis(25)).await;
                    false
                },
            )
            .await
        );

        let held_get = next_peer_message(&mut harness.peer).await;
        assert_eq!(held_get.header().member().unwrap().as_str(), "Get");

        let key = method_message(
            DISPATCH_SENDER,
            611,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEventAtomicV1",
        );
        send_manually_dispatched_callback(&mut harness.peer, &key, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let key_callback_completed = future::race(
            async {
                let (proposal, observed) = future::zip(
                    crate::window_interaction::WindowInteraction::process_atomic_key(
                        &mut engine,
                        &key.header(),
                        u32::from(b'a'),
                        38,
                        0,
                        (1, 2, 12, 3, 5, 13, vec![8; 32]),
                        td120_test_atomic_capability(),
                        (0, 0, Vec::new()),
                    ),
                    harness.observer.process_next(),
                )
                .await;
                assert!(observed.unwrap());
                assert_eq!(proposal.unwrap(), (PROPOSAL_NATIVE_UNHANDLED, Vec::new()));
                true
            },
            async {
                async_io::Timer::after(Duration::from_millis(25)).await;
                false
            },
        )
        .await;
        assert!(
            key_callback_completed,
            "the key callback must not wait for the held CurrentInputContext Get"
        );
        assert!(!engine.context_word_is_known());

        let value = OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap());
        harness
            .peer
            .connection
            .reply(&held_get.header(), &value)
            .await
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        async_io::Timer::after(Duration::from_millis(90)).await;

        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(SOURCE_PATH))
            .unwrap()
            .is_none());
        let outcome = harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .expect("matching target consumes the ready result");
        let ActivationOutcome::SourceFree(grant) = outcome else {
            panic!("initial slow compatibility acquisition is source-free")
        };
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
    });
}

#[test]
fn td121_legacy_letters_and_space_settle_exactly_before_held_get_release() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(80)).await;
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let focus = method_message(
            DISPATCH_SENDER,
            620,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusIn",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let (started, observed) = future::zip(
            engine.activate_context_from_header(&focus.header(), Instant::now(), None),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(started);
        let held_get = next_peer_message(&mut harness.peer).await;
        assert_eq!(held_get.header().member().unwrap().as_str(), "Get");

        let completed_before_get_budget = future::race(
            async {
                let mut observed_literal = String::new();
                for (serial, keyval, keycode) in [
                    (621, u32::from(b'a'), 30),
                    (622, u32::from(b'b'), 48),
                    (623, crate::protocol::KEY_SPACE, 57),
                ] {
                    let key = method_message(
                        DISPATCH_SENDER,
                        serial,
                        TARGET_PATH,
                        ENGINE_INTERFACE,
                        "ProcessKeyEvent",
                    );
                    send_manually_dispatched_callback(
                        &mut harness.peer,
                        &key,
                        TARGET_PATH,
                        ENGINE_INTERFACE,
                    )
                    .await;
                    let emitter =
                        zbus::object_server::SignalEmitter::new(&harness.connection, TARGET_PATH)
                            .unwrap();
                    let (handled, observed) = future::zip(
                        engine.process_key_event(key.header(), emitter, keyval, keycode, 0),
                        harness.observer.process_next(),
                    )
                    .await;
                    assert!(observed.unwrap());
                    let handled = handled.unwrap().handled();
                    let expected = char::from_u32(keyval).unwrap().to_string();
                    assert_exact_literal_delivery(
                        &harness.connection,
                        &mut harness.peer,
                        TARGET_PATH,
                        handled,
                        &expected,
                    )
                    .await;
                    if keyval == crate::protocol::KEY_SPACE {
                        assert!(!handled, "ordinary Legacy Space must remain native");
                    }
                    if handled || keyval == crate::protocol::KEY_SPACE {
                        observed_literal.push_str(&expected);
                    }
                    assert_eq!(engine.committed_tail.buffer, observed_literal);
                }
                true
            },
            async {
                async_io::Timer::after(Duration::from_millis(25)).await;
                false
            },
        )
        .await;
        assert!(completed_before_get_budget);
        assert!(engine.composition.buffer.is_empty());

        let value = OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap());
        harness
            .peer
            .connection
            .reply(&held_get.header(), &value)
            .await
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
    });
}

#[test]
fn delayed_focus_in_id_enriches_pending_compatibility_request_and_cancels_get() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            Arc::new(Mutex::new(SharedState::default())),
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let focus = method_message(
            DISPATCH_SENDER,
            680,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusIn",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let (started, observed) = future::zip(
            engine.activate_context_from_header(&focus.header(), Instant::now(), None),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(started);
        let held_get = next_peer_message(&mut harness.peer).await;
        assert_eq!(held_get.header().member().unwrap().as_str(), "Get");
        let request_before = harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .request
            .as_ref()
            .unwrap()
            .generation;

        let delayed = method_message(
            DISPATCH_SENDER,
            681,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &delayed,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        let (enriched, observed) = future::zip(
            engine.activate_context_from_header(
                &delayed.header(),
                Instant::now(),
                Some(CONTEXT_PATH),
            ),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(enriched);
        {
            let reducer = harness.adapter.shared.reducer.lock().unwrap();
            let request = reducer.request.as_ref().unwrap();
            assert_eq!(request.generation, request_before);
            assert_eq!(request.origin, ReceiptOrigin::Native);
            assert_eq!(request.reply.as_ref().unwrap().0, context(CONTEXT_PATH));
        }

        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        let outcome = harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .expect("the enriched original request produces one ready outcome");
        assert!(engine.install_context_activation(outcome));
        assert!(engine.live_context_token().is_some());
        assert!(!engine.context_word_is_known());
    });
}

#[test]
fn delayed_focus_in_id_consumes_completed_compatibility_activation_without_rearm() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            Arc::new(Mutex::new(SharedState::default())),
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let focus = method_message(
            DISPATCH_SENDER,
            683,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusIn",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let (started, observed) = future::zip(
            engine.activate_context_from_header(&focus.header(), Instant::now(), None),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(started);
        let get = next_peer_message(&mut harness.peer).await;
        let value = OwnedValue::from(ObjectPath::try_from(CONTEXT_PATH).unwrap());
        harness
            .peer
            .connection
            .reply(&get.header(), &value)
            .await
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        let ready_owner = harness
            .adapter
            .shared
            .ready_activation
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .owner
            .clone();

        let delayed = method_message(
            DISPATCH_SENDER,
            684,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &delayed,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        let (enriched, observed) = future::zip(
            engine.activate_context_from_header(
                &delayed.header(),
                Instant::now(),
                Some(CONTEXT_PATH),
            ),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(enriched);
        assert_eq!(engine.context_owner.as_ref(), Some(&ready_owner));
        assert!(engine.live_context_token().is_some());
        assert!(!engine.context_word_is_known());
        assert!(harness
            .adapter
            .shared
            .ready_activation
            .lock()
            .unwrap()
            .is_none());
        assert!(harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .request
            .is_none());
    });
}

#[test]
fn td121_marker_ready_owner_survives_deadline_until_first_atomic_key() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(20)).await;
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        assert!(engine.live_composition_enabled());
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        async_io::Timer::after(Duration::from_millis(30)).await;

        let key = method_message(
            DISPATCH_SENDER,
            612,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEventAtomicV1",
        );
        send_manually_dispatched_callback(&mut harness.peer, &key, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let (proposal, observed) = future::zip(
            crate::window_interaction::WindowInteraction::process_atomic_key(
                &mut engine,
                &key.header(),
                u32::from(b'a'),
                38,
                0,
                (2, 3, 12, 4, 6, 13, vec![8; 32]),
                td120_test_atomic_capability(),
                (0, 0, Vec::new()),
            ),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert_eq!(proposal.unwrap().0, PROPOSAL_FRAME_READY);
        assert!(engine.live_context_token().is_some());
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
    });
}

#[test]
fn duplicate_native_focus_before_reply_keeps_exact_pending_activation() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let target = engine_path(TARGET_PATH);
        let exact_context = context(CONTEXT_PATH);
        let first = method_message(
            DISPATCH_SENDER,
            6_201,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(&mut harness.peer, &first, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        assert!(harness.observer.process_next().await.unwrap());
        let first_observed = harness
            .adapter
            .observe_callback(&first.header(), Instant::now())
            .await
            .unwrap();
        let nonce = BarrierNonce(6_202);
        let request = harness
            .adapter
            .begin_activation_request(
                target.clone(),
                nonce,
                ReceiptOrigin::Native,
                first_observed.position,
                Some(&exact_context),
            )
            .unwrap();
        let revision = harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .revocation_generation();

        let duplicate = method_message(
            DISPATCH_SENDER,
            6_203,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &duplicate,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let observed = harness
            .adapter
            .observe_callback(&duplicate.header(), Instant::now())
            .await
            .unwrap();
        assert!(harness.adapter.enrich_pending_native_activation(
            &target,
            exact_context,
            &observed
        ));
        let reducer = harness.adapter.shared.reducer.lock().unwrap();
        assert_eq!(reducer.revocation_generation(), revision);
        assert_eq!(reducer.request.as_ref().unwrap().generation, request);
    });
}

#[test]
fn td121_marker_ready_owner_is_installed_before_focus_out_and_disable() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let old_tail_epoch = 41;
        shared.lock().unwrap().handoff_tail_epoch = old_tail_epoch;
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared.clone(),
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        assert!(engine.context_owner.is_none());

        let focus_out = method_message(
            DISPATCH_SENDER,
            613,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusOut",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &focus_out,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        let (accepted, observed) = future::zip(
            engine.observe_context_focus_out(&focus_out.header(), Instant::now()),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(accepted);
        let installed_tail_epoch = engine.committed_tail.epoch;
        assert!(installed_tail_epoch > old_tail_epoch);
        assert_eq!(
            shared.lock().unwrap().handoff_tail_epoch,
            installed_tail_epoch
        );

        let disable = method_message(
            DISPATCH_SENDER,
            614,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "Disable",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &disable,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        let (accepted, observed) = future::zip(
            engine.observe_context_disable(&disable.header(), Instant::now()),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(accepted);
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());

        engine.committed_tail.buffer = "ч".to_string();
        engine.set_client_capabilities(1 << 5);
        engine.client_context.surrounding_text_snapshot =
            Some(SurroundingTextSnapshot::new("ч".to_string(), 1, 1));
        {
            let mut state = shared.lock().unwrap();
            state.handoff_tail_buffer = "ч".to_string();
            state.preserve_active_path_until = Some(Instant::now() + Duration::from_secs(1));
            state.exact_manual_toggle_handoff_epoch = Some(old_tail_epoch);
            state.exact_manual_toggle_handoff_path = Some(TARGET_PATH.to_string());
        }
        assert!(!engine.arm_exact_manual_toggle_autocorrect_suppression(
            "ч",
            old_tail_epoch,
            TARGET_PATH,
            false,
        ));
        shared.lock().unwrap().exact_manual_toggle_handoff_epoch = Some(installed_tail_epoch);
        assert!(engine.arm_exact_manual_toggle_autocorrect_suppression(
            "ч",
            installed_tail_epoch,
            TARGET_PATH,
            false,
        ));
    });
}

#[test]
fn td121_expired_background_activation_clears_for_next_target_bound_fence() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(20)).await;
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        let expired_marker = next_peer_message(&mut harness.peer).await;
        assert_eq!(
            expired_marker.header().member().unwrap().as_str(),
            MARKER_MEMBER
        );
        async_io::Timer::after(Duration::from_millis(30)).await;
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());

        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        assert!(matches!(
            harness
                .adapter
                .try_finish_activation_for(&engine_path(TARGET_PATH))
                .unwrap(),
            Some(ActivationOutcome::SourceFree(_))
        ));
    });
}

#[test]
fn td121_marker_before_final_source_settlement_promotes_after_deadline() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness_with_budget(Duration::from_millis(20)).await;
        let source = complete_native_activation(&mut harness).await;

        let factory = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(620).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut harness.peer,
            &factory,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let factory_callback = harness
            .adapter
            .begin_factory_callback(&factory.header(), Instant::now(), profile("lay-us"))
            .await
            .unwrap();
        assert!(harness
            .adapter
            .bind_factory_target(&factory_callback, engine_path(TARGET_PATH)));

        let source_key = method_message(
            DISPATCH_SENDER,
            621,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &source_key,
            SOURCE_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());

        let focus_out = method_message(
            DISPATCH_SENDER,
            622,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "FocusOut",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &focus_out,
            SOURCE_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let observed_focus_out = harness
            .adapter
            .observe_callback(&focus_out.header(), Instant::now())
            .await
            .unwrap();
        assert!(harness
            .adapter
            .focus_out(&source.target_owner, &observed_focus_out));

        let disable = method_message(
            DISPATCH_SENDER,
            623,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "Disable",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &disable,
            SOURCE_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let observed_disable = harness
            .adapter
            .observe_callback(&disable.header(), Instant::now())
            .await
            .unwrap();
        assert!(harness
            .adapter
            .disable(&source.target_owner, &observed_disable));

        let focus_in = method_message(
            DISPATCH_SENDER,
            624,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &focus_in,
            TARGET_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let observed_focus_in = harness
            .adapter
            .observe_callback(&focus_in.header(), Instant::now())
            .await
            .unwrap();
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                observed_focus_in.position,
            )
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        async_io::Timer::after(Duration::from_millis(30)).await;
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());

        let source_key_callback = harness
            .adapter
            .begin_key_callback(&source.target_owner, &source_key.header(), Instant::now())
            .await
            .unwrap();
        let scope = WordScope::new(source.lineage);
        assert!(harness.adapter.settle_key_callback(
            &source_key_callback,
            SettledWordState::from_scope(0, &scope),
        ));
        assert!(harness
            .adapter
            .seal_source(&source.target_owner, 0, &observed_focus_out));

        let ActivationOutcome::Transfer(transfer) = harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .expect("marker-complete request promotes after final settlement")
        else {
            panic!("factory handoff produces a transfer")
        };
        assert_eq!(transfer.target_owner.path.as_str(), TARGET_PATH);
    });
}

#[test]
fn controlled_p2p_callback_rendezvous_stamps_factory_before_path_binding() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        complete_native_activation(&mut harness).await;
        let mut capture = MessageStream::for_match_rule(
            method_rule(FACTORY_INTERFACE, "CreateEngine").unwrap(),
            &harness.connection,
            std::num::NonZeroUsize::new(4),
        )
        .await
        .unwrap();
        let call = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(700).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut harness.peer,
            &call,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        let captured = next_ordered_message(Pin::new(&mut capture))
            .await
            .unwrap()
            .unwrap();
        let header = captured.header();
        let begin =
            harness
                .adapter
                .begin_factory_callback(&header, Instant::now(), profile("lay-us"));
        let (callback, observed) = future::zip(begin, harness.observer.process_next()).await;
        assert!(observed.unwrap());
        let callback = callback.unwrap();
        assert_eq!(callback.position, captured.recv_position());
        {
            let reducer = harness.adapter.shared.reducer.lock().unwrap();
            let ticket = reducer.ticket.as_ref().unwrap();
            assert_eq!(ticket.id, callback.ticket);
            assert_eq!(ticket.factory_position, captured.recv_position());
            assert!(ticket.target_path.is_none());
        }
        assert!(harness
            .adapter
            .bind_factory_target(&callback, engine_path(TARGET_PATH)));
        assert_eq!(
            harness
                .adapter
                .shared
                .reducer
                .lock()
                .unwrap()
                .ticket
                .as_ref()
                .unwrap()
                .target_path
                .as_ref()
                .unwrap()
                .as_str(),
            TARGET_PATH
        );
    });
}

#[test]
fn foreign_bootstrap_factory_focus_waits_for_ordered_matching_lay_evidence() {
    zbus::block_on(async {
        let mut harness =
            bootstrap_harness_with_profile_and_budget("foreign-ime", Duration::from_millis(250))
                .await;
        assert_eq!(
            harness.identity.profile,
            GlobalProfile::Foreign(profile("foreign-ime"))
        );
        let call = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(705).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut harness.peer,
            &call,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let factory = harness
            .adapter
            .begin_factory_callback(&call.header(), Instant::now(), profile("lay-us"))
            .await
            .unwrap();
        assert!(harness
            .adapter
            .bind_factory_target(&factory, engine_path(TARGET_PATH),));

        let focus = method_message(
            DISPATCH_SENDER,
            706,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(harness.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let (started, observed) = future::zip(
            engine.activate_context_from_header(
                &focus.header(),
                Instant::now(),
                Some(CONTEXT_PATH),
            ),
            harness.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        assert!(started);
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());

        let signal = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
            .sender(IBUS_SENDER)
            .serial(NonZeroU32::new(707).unwrap())
            .build(&"lay-us")
            .unwrap();
        harness.peer.connection.send(&signal).await.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        let ActivationOutcome::SourceFree(grant) = harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .expect("matching ordered Lay evidence promotes the reserved target")
        else {
            panic!("foreign bootstrap has no transferable source")
        };
        assert_eq!(grant.lineage.completeness, WordCompleteness::UnknownStart);
        assert_eq!(grant.target_owner.path.as_str(), TARGET_PATH);
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
    });
}

#[test]
fn foreign_bootstrap_factory_focus_final_foreign_profile_is_hard_negative() {
    zbus::block_on(async {
        let mut harness =
            bootstrap_harness_with_profile_and_budget("foreign-ime", Duration::from_millis(250))
                .await;
        let call = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(708).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut harness.peer,
            &call,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let factory = harness
            .adapter
            .begin_factory_callback(&call.header(), Instant::now(), profile("lay-us"))
            .await
            .unwrap();
        assert!(harness
            .adapter
            .bind_factory_target(&factory, engine_path(TARGET_PATH),));

        let focus = method_message(
            DISPATCH_SENDER,
            709,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "FocusInId",
        );
        send_manually_dispatched_callback(&mut harness.peer, &focus, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let observed = harness.observer.process_next().await.unwrap();
        assert!(observed);
        let focus_callback = harness
            .adapter
            .observe_callback(&focus.header(), Instant::now())
            .await
            .unwrap();
        harness
            .adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                focus_callback.position,
            )
            .unwrap();
        forward_marker(&mut harness.peer).await;
        assert!(harness.observer.process_next().await.unwrap());

        let signal = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
            .sender(IBUS_SENDER)
            .serial(NonZeroU32::new(710).unwrap())
            .build(&"foreign-final")
            .unwrap();
        harness.peer.connection.send(&signal).await.unwrap();
        assert!(harness.observer.process_next().await.unwrap());
        assert!(harness
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
        assert!(harness.adapter.current_owner().is_none());
    });
}

#[test]
fn matching_lay_signal_does_not_discard_received_unsettled_key() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let grant = complete_native_activation(&mut harness).await;
        let key = method_message(
            DISPATCH_SENDER,
            706,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(&mut harness.peer, &key, SOURCE_PATH, ENGINE_INTERFACE)
            .await;
        assert!(harness.observer.process_next().await.unwrap());

        let signal = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
            .sender(IBUS_SENDER)
            .serial(NonZeroU32::new(707).unwrap())
            .build(&"lay-us")
            .unwrap();
        harness.peer.connection.send(&signal).await.unwrap();
        assert!(harness.observer.process_next().await.unwrap());

        let callback = harness
            .adapter
            .begin_key_callback(&grant.target_owner, &key.header(), Instant::now())
            .await
            .unwrap();
        let scope = WordScope::new(grant.lineage);
        assert!(harness
            .adapter
            .settle_key_callback(&callback, SettledWordState::from_scope(0, &scope),));
    });
}

#[test]
fn receive_order_key_blocks_focus_out_seal_until_handler_settlement() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let grant = complete_native_activation(&mut harness).await;
        let owner = grant.target_owner;

        let factory = Message::method_call("/org/freedesktop/IBus/Factory", "CreateEngine")
            .interface(FACTORY_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(710).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"lay-us")
            .unwrap();
        send_manually_dispatched_callback(
            &mut harness.peer,
            &factory,
            "/org/freedesktop/IBus/Factory",
            FACTORY_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());

        let key = method_message(
            DISPATCH_SENDER,
            711,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(&mut harness.peer, &key, SOURCE_PATH, ENGINE_INTERFACE)
            .await;
        assert!(harness.observer.process_next().await.unwrap());

        let focus_out = method_message(
            DISPATCH_SENDER,
            712,
            SOURCE_PATH,
            ENGINE_INTERFACE,
            "FocusOut",
        );
        send_manually_dispatched_callback(
            &mut harness.peer,
            &focus_out,
            SOURCE_PATH,
            ENGINE_INTERFACE,
        )
        .await;
        assert!(harness.observer.process_next().await.unwrap());
        let observed_focus = harness
            .adapter
            .observe_callback(&focus_out.header(), Instant::now())
            .await
            .unwrap();
        assert!(harness.adapter.focus_out(&owner, &observed_focus));
        assert!(
            !harness.adapter.seal_source(&owner, 0, &observed_focus),
            "the earlier received key is unsettled even though its handler has not entered"
        );

        let key_callback = harness
            .adapter
            .begin_key_callback(&owner, &key.header(), Instant::now())
            .await
            .unwrap();
        let scope = WordScope::new(grant.lineage);
        assert!(harness
            .adapter
            .settle_key_callback(&key_callback, SettledWordState::from_scope(0, &scope),));
        assert!(harness.adapter.seal_source(&owner, 0, &observed_focus));
    });
}

#[test]
fn delayed_focus_out_id_for_old_context_does_not_touch_current_owner() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let grant = complete_native_activation(&mut harness).await;
        let token = harness.adapter.current_token().unwrap();
        let stale = Message::method_call(SOURCE_PATH, "FocusOutId")
            .interface(ENGINE_INTERFACE)
            .sender(DISPATCH_SENDER)
            .serial(NonZeroU32::new(720).unwrap())
            .with_flags(zbus::message::Flags::NO_REPLY_EXPECTED)
            .build(&"/org/freedesktop/IBus/InputContext_old")
            .unwrap();
        send_manually_dispatched_callback(&mut harness.peer, &stale, SOURCE_PATH, ENGINE_INTERFACE)
            .await;
        assert!(harness.observer.process_next().await.unwrap());

        let observed = harness
            .adapter
            .observe_callback(&stale.header(), Instant::now())
            .await
            .unwrap();
        assert!(harness.adapter.callback_is_stale(&observed));
        assert!(!harness.adapter.focus_out(&grant.target_owner, &observed));
        assert!(harness.adapter.revalidate(&token));
        assert!(harness
            .adapter
            .shared
            .reducer
            .lock()
            .unwrap()
            .ticket
            .is_none());
    });
}

#[test]
fn delayed_reset_handler_cannot_revoke_owner_installed_after_ingress() {
    zbus::block_on(before_deadline(
        async {
            let mut harness = bootstrap_harness().await;
            let first = complete_native_activation(&mut harness).await;
            let reset =
                method_message(DISPATCH_SENDER, 730, SOURCE_PATH, ENGINE_INTERFACE, "Reset");
            send_manually_dispatched_callback(
                &mut harness.peer,
                &reset,
                SOURCE_PATH,
                ENGINE_INTERFACE,
            )
            .await;
            assert!(harness.observer.process_next().await.unwrap());

            let begin = harness.adapter.begin_native_activation(
                // An authenticated full Reset permits fresh, empty recovery;
                // its delayed callback must not revoke the replacement owner.
                engine_path(TARGET_PATH),
                context("/org/freedesktop/IBus/InputContext_2"),
                Default::default(),
            );
            let (fence, ()) = future::zip(begin, forward_marker(&mut harness.peer)).await;
            let fence = fence.unwrap();
            assert!(harness.observer.process_next().await.unwrap());
            let ActivationOutcome::SourceFree(second) =
                harness.adapter.finish_activation(fence).unwrap()
            else {
                panic!("post-reset activation is source-free")
            };
            assert_ne!(first.target_owner, second.target_owner);
            let token = harness.adapter.current_token().unwrap();

            let observed_reset = harness
                .adapter
                .observe_callback(&reset.header(), Instant::now())
                .await
                .unwrap();
            assert!(harness
                .adapter
                .callback_is_stale_for(&second.target_owner, &observed_reset));
            assert!(!harness
                .adapter
                .revocation_matches(&second.target_owner, &observed_reset));
            assert_eq!(harness.adapter.current_owner(), Some(second.target_owner));
            assert!(harness.adapter.revalidate(&token));
            Ok(())
        },
        Instant::now() + Duration::from_secs(3),
    ))
    .expect("bounded delayed-Reset owner replacement");
}

#[test]
fn controlled_p2p_observer_cancellation_wakes_and_drops_cleanly() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        let cancel = async {
            async_io::Timer::after(Duration::from_millis(1)).await;
            harness.adapter.cancel_observer();
        };
        let (result, ()) = future::zip(harness.observer.process_next(), cancel).await;
        assert!(matches!(result, Err(AdapterError::Cancelled)));
        drop(harness.observer);
    });
}

#[test]
fn td121_pending_acquisition_owner_loss_rejects_late_completion_and_fresh_literal_is_exact() {
    zbus::block_on(async {
        let mut old = bootstrap_harness().await;
        old.adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        let outbound_marker = next_peer_message(&mut old.peer).await;
        assert_eq!(
            outbound_marker.header().member().unwrap().as_str(),
            MARKER_MEMBER
        );
        let old_nonce = BarrierNonce(outbound_marker.body().deserialize::<u64>().unwrap());
        assert_eq!(
            old.adapter
                .shared
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .nonce,
            old_nonce
        );
        let owner_loss = Message::signal(DBUS_PATH, DBUS_INTERFACE, "NameOwnerChanged")
            .sender(DISPATCH_SENDER)
            .build(&(IBUS_NAME, IBUS_SENDER, ""))
            .unwrap();
        old.peer.connection.send(&owner_loss).await.unwrap();
        assert!(old.observer.process_next().await.unwrap());
        assert!(old.adapter.shared.pending.lock().unwrap().is_none());
        assert!(old
            .adapter
            .shared
            .ready_activation
            .lock()
            .unwrap()
            .is_none());

        let late_marker = Message::signal(MARKER_PATH, MARKER_INTERFACE, MARKER_MEMBER)
            .sender(ADAPTER_SENDER)
            .build(&old_nonce.0)
            .unwrap();
        old.peer.connection.send(&late_marker).await.unwrap();
        assert!(matches!(
            old.observer.process_next().await,
            Err(AdapterError::Cancelled)
        ));
        assert!(old
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
        assert!(old.adapter.current_owner().is_none());
        assert!(old.adapter.current_token().is_none());

        let (connection, mut peer) = controlled_pair().await;
        let config = AdapterConfig::new(ConnectionGeneration(61), vec![profile("lay-us")]).unwrap();
        let pending = PendingContextAdapter::subscribe(connection.clone(), config)
            .await
            .unwrap();
        let (result, ()) =
            future::zip(pending.bootstrap(), serve_bootstrap(&mut peer, "lay-us")).await;
        let (adapter, observer, identity) = result.unwrap();
        let mut fresh = Harness {
            connection,
            peer,
            adapter,
            observer,
            identity,
        };
        assert_eq!(
            fresh.adapter.shared.connection_generation,
            ConnectionGeneration(61)
        );
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let mut engine = LayIbusEngine::new_from_component(
            TARGET_PATH.to_string(),
            shared,
            Some(fresh.adapter.clone()),
            "lay-ime-us",
            true,
            ime_config(),
        );
        let key = method_message(
            DISPATCH_SENDER,
            780,
            TARGET_PATH,
            ENGINE_INTERFACE,
            "ProcessKeyEvent",
        );
        send_manually_dispatched_callback(&mut fresh.peer, &key, TARGET_PATH, ENGINE_INTERFACE)
            .await;
        let emitter =
            zbus::object_server::SignalEmitter::new(&fresh.connection, TARGET_PATH).unwrap();
        let (handled, observed) = future::zip(
            engine.process_key_event(key.header(), emitter, u32::from(b'a'), 30, 0),
            fresh.observer.process_next(),
        )
        .await;
        assert!(observed.unwrap());
        let handled = handled.unwrap().handled();
        assert_exact_literal_delivery(
            &fresh.connection,
            &mut fresh.peer,
            TARGET_PATH,
            handled,
            "a",
        )
        .await;
        assert_eq!(engine.committed_tail.buffer, if handled { "a" } else { "" });
        assert!(engine.composition.buffer.is_empty());
        assert!(old.adapter.current_owner().is_none());
        assert!(old.adapter.current_token().is_none());
    });
}

#[test]
fn controlled_p2p_bounded_callback_burst_is_drained_without_loss() {
    zbus::block_on(async {
        let mut harness = bootstrap_harness().await;
        complete_native_activation(&mut harness).await;
        for serial in 800..832 {
            let call = method_message(
                DISPATCH_SENDER,
                serial,
                SOURCE_PATH,
                ENGINE_INTERFACE,
                "ProcessKeyEvent",
            );
            send_manually_dispatched_callback(
                &mut harness.peer,
                &call,
                SOURCE_PATH,
                ENGINE_INTERFACE,
            )
            .await;
        }
        for _ in 0..32 {
            assert!(harness.observer.process_next().await.unwrap());
        }
        let guard = harness.observer.shared.stamps.guard().unwrap();
        for serial in [800, 831] {
            let key = HeaderKey::new(
                ConnectionGeneration(60),
                DISPATCH_SENDER,
                serial,
                SOURCE_PATH,
                "ProcessKeyEvent",
            )
            .unwrap();
            assert!(matches!(
                harness.observer.shared.stamps.begin(key, guard),
                RendezvousBegin::Ready(RendezvousOutcome::Stamp(_))
            ));
        }
    });
}

#[path = "tests/startup.rs"]
mod startup_tests;
