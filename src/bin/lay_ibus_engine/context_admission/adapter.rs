//! Same-IBus-connection metadata adapter for TD-121.
//!
//! This module owns no text, Shared, layout or model state. Its observer
//! publishes bounded metadata after releasing its short locks. The existing
//! acquisition task delivers only an exact ready grant to WindowInteraction;
//! engine installation and output remain on that existing owner.

use std::fmt;
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, Instant};

use event_listener::Event;
use ordered_stream::OrderedStream;
use zbus::message::{Sequence, Type};
use zbus::{Connection, MatchRule, Message, MessageStream};
use zbus::{OwnedObjectPath, OwnedVariant as OwnedValue, Variant as Value};

use super::*;
use crate::trace;

#[path = "../kde/native_activation.rs"]
mod kde_native_activation;

const DBUS_NAME: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const IBUS_NAME: &str = "org.freedesktop.IBus";
const IBUS_PATH: &str = "/org/freedesktop/IBus";
const IBUS_INTERFACE: &str = "org.freedesktop.IBus";
const FACTORY_INTERFACE: &str = "org.freedesktop.IBus.Factory";
const ENGINE_INTERFACE: &str = "org.freedesktop.IBus.Engine";
const ENGINE_PATH_PREFIX: &str = "/io/github/radislabus_star/LayIme/engine/";
const MARKER_PATH: &str = "/io/github/radislabus_star/LayIme/ContextAdmission";
const MARKER_INTERFACE: &str = "io.github.radislabus_star.LayIme.ContextAdmission";
const MARKER_MEMBER: &str = "Barrier";
const LIFECYCLE_QUEUE: usize = 8;
const KEY_QUEUE: usize = 64;
const MAX_LAY_PROFILES: usize = 8;
// A bridge fence verifies an already acquired field across a synchronous
// daemon/IME handoff. It must tolerate a bounded IBus marker round trip
// without changing the shorter callback acquisition deadline.
const BRIDGE_BUDGET: Duration = Duration::from_millis(20);
// Focus acquisition is asynchronous and includes a full Get/marker round trip.
// Keep its end-to-end deadline separate from text-mutation callback fencing.
const ACTIVATION_BUDGET: Duration = Duration::from_millis(50);

const ENGINE_CALLBACK_MEMBERS: &[&str] = &[
    "FocusIn",
    "FocusInId",
    "FocusOut",
    "FocusOutId",
    "Enable",
    "Disable",
    "Reset",
    "ProcessKeyEvent",
    "ProcessKeyEventAtomicV1",
];

fn word_completeness_trace(completeness: WordCompleteness) -> &'static str {
    match completeness {
        WordCompleteness::KnownStart => "known_start",
        WordCompleteness::UnknownStart => "unknown_start",
    }
}

fn rendezvous_failure_trace(failure: RendezvousFailure) -> &'static str {
    match failure {
        RendezvousFailure::Revoked => "refused_revoked",
        RendezvousFailure::Evicted => "refused_evicted",
        RendezvousFailure::ObserverTerminated => "refused_observer_terminated",
        RendezvousFailure::Poisoned => "refused_poisoned",
        RendezvousFailure::Timeout => "refused_timeout",
    }
}

fn context_admission_trace_disposition(
    disposition: &IngressDisposition,
) -> (&'static str, Option<u64>) {
    match disposition {
        IngressDisposition::Passive => ("passive", None),
        IngressDisposition::PassiveShift => ("passive_shift", None),
        IngressDisposition::RefocusShiftRelease => ("refocus_shift_release", None),
        IngressDisposition::PendingLiteral(_) => ("pending_literal", None),
        IngressDisposition::Key { owner, .. } => ("key", Some(owner.generation.0)),
        IngressDisposition::Factory { .. } => ("factory", None),
        IngressDisposition::FocusOut { owner, .. } => ("focus_out", Some(owner.generation.0)),
        IngressDisposition::Disable { owner } => ("disable", Some(owner.generation.0)),
        IngressDisposition::Revocation { owner } => ("revocation", Some(owner.generation.0)),
        IngressDisposition::UnchangedContentType { token, .. } => {
            ("unchanged_content_type", Some(token.owner.generation.0))
        }
        IngressDisposition::StaleContext => ("stale_context", None),
    }
}

type JoinedMessages =
    Pin<Box<dyn OrderedStream<Ordering = Sequence, Data = zbus::Result<Message>> + Send + 'static>>;

#[derive(Debug)]
pub(crate) enum AdapterError {
    Bus(zbus::Error),
    MissingUniqueName,
    InvalidConfiguration(&'static str),
    InvalidBootstrap(&'static str),
    Busy,
    SupersededFocus,
    Denied,
    Timeout,
    Cancelled,
}

impl fmt::Display for AdapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bus(error) => write!(formatter, "zbus: {error}"),
            Self::MissingUniqueName => formatter.write_str("IBus connection has no unique name"),
            Self::InvalidConfiguration(reason) => {
                write!(formatter, "invalid adapter configuration: {reason}")
            }
            Self::InvalidBootstrap(reason) => write!(formatter, "invalid bootstrap: {reason}"),
            Self::Busy => formatter.write_str("another context fence is pending"),
            Self::SupersededFocus => {
                formatter.write_str("a later focus ingress superseded this callback")
            }
            Self::Denied => formatter.write_str("context admission denied"),
            Self::Timeout => formatter.write_str("context admission deadline expired"),
            Self::Cancelled => formatter.write_str("metadata observer cancelled"),
        }
    }
}

impl std::error::Error for AdapterError {}

impl From<zbus::Error> for AdapterError {
    fn from(error: zbus::Error) -> Self {
        Self::Bus(error)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AdapterConfig {
    connection: ConnectionGeneration,
    lay_profiles: Vec<EngineProfile>,
    bridge_budget: Duration,
    activation_budget: Duration,
}

impl AdapterConfig {
    pub(crate) fn new(
        connection: ConnectionGeneration,
        lay_profiles: Vec<EngineProfile>,
    ) -> Result<Self, AdapterError> {
        if lay_profiles.is_empty()
            || lay_profiles.len() > MAX_LAY_PROFILES
            || lay_profiles
                .iter()
                .enumerate()
                .any(|(index, profile)| lay_profiles[..index].contains(profile))
        {
            return Err(AdapterError::InvalidConfiguration(
                "Lay profiles must be unique and contain 1..=8 entries",
            ));
        }
        Ok(Self {
            connection,
            lay_profiles,
            bridge_budget: BRIDGE_BUDGET,
            activation_budget: ACTIVATION_BUDGET,
        })
    }

    #[cfg(test)]
    pub(super) fn with_acquisition_budget(mut self, budget: Duration) -> Self {
        self.bridge_budget = budget;
        self.activation_budget = budget;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BootstrapIdentity {
    pub(crate) ibus_owner: String,
    pub(crate) own_sender: String,
    pub(crate) engine_callback_sender: String,
    pub(crate) mode: GlobalEngineMode,
    pub(crate) profile: GlobalProfile,
}

#[path = "adapter/startup.rs"]
mod startup;

pub(crate) struct PendingContextAdapter {
    connection: Connection,
    config: AdapterConfig,
    startup: startup::Startup,
}

impl PendingContextAdapter {
    /// Installs every narrow stream before any bootstrap method/property call.
    pub(crate) async fn subscribe(
        connection: Connection,
        config: AdapterConfig,
    ) -> Result<Self, AdapterError> {
        let startup = startup::Startup::subscribe(&connection).await?;
        Ok(Self {
            connection,
            config,
            startup,
        })
    }

    async fn read_identity(
        connection: &Connection,
        config: &AdapterConfig,
    ) -> Result<BootstrapIdentity, AdapterError> {
        let own_sender = connection
            .unique_name()
            .ok_or(AdapterError::MissingUniqueName)?
            .as_str()
            .to_owned();
        let ibus_owner = get_name_owner(connection, IBUS_NAME).await?;
        let engine_callback_sender = get_name_owner(connection, DBUS_NAME).await?;
        let mode_reply = connection
            .call_method(
                Some(IBUS_NAME),
                IBUS_PATH,
                Some(IBUS_INTERFACE),
                "GetUseGlobalEngine",
                &(),
            )
            .await?;
        let global_mode = mode_reply
            .body()
            .deserialize::<bool>()
            .map_err(|_| AdapterError::InvalidBootstrap("GetUseGlobalEngine was not bool"))?;
        let profile_reply = connection
            .call_method(
                Some(IBUS_NAME),
                IBUS_PATH,
                Some(PROPERTIES_INTERFACE),
                "Get",
                &(IBUS_INTERFACE, "GlobalEngine"),
            )
            .await;
        let profile = match profile_reply {
            Ok(reply) => {
                let value = reply.body().deserialize::<OwnedValue>().map_err(|_| {
                    AdapterError::InvalidBootstrap("GlobalEngine was not a variant")
                })?;
                let name = crate::observed_ibus_engine::decode(&value).map_err(|_| {
                    AdapterError::InvalidBootstrap("GlobalEngine descriptor was invalid")
                })?;
                classify_profile(&config.lay_profiles, &name)?
            }
            Err(zbus::Error::FDO(error)) if matches!(error.as_ref(), zbus::fdo::Error::Failed(detail) if detail == "No global engine.") =>
            {
                trace::record(
                    r#"{"kind":"ibus_context_admission","status":"bootstrap_global_engine_unset"}"#,
                );
                GlobalProfile::Unset
            }
            Err(error) => return Err(error.into()),
        };
        let mode = if global_mode {
            GlobalEngineMode::Verified
        } else {
            GlobalEngineMode::UnsupportedOrFalse
        };
        Ok(BootstrapIdentity {
            ibus_owner,
            own_sender,
            engine_callback_sender,
            mode,
            profile,
        })
    }

    pub(crate) async fn bootstrap(
        mut self,
    ) -> Result<
        (
            ContextAdmissionAdapter,
            ContextAdmissionObserver,
            BootstrapIdentity,
        ),
        AdapterError,
    > {
        let identity = self
            .startup
            .while_reading(Self::read_identity(&self.connection, &self.config))
            .await?;
        let bindings = SenderBindings::new(
            identity.ibus_owner.clone(),
            identity.own_sender.clone(),
            identity.engine_callback_sender.clone(),
        )
        .ok_or(AdapterError::InvalidBootstrap(
            "sender roles were not distinct",
        ))?;
        let reducer = ContextAdmissionReducer::new(
            self.config.connection,
            identity.mode,
            identity.profile.clone(),
        );
        let (startup_prefix, streams) = self.startup.into_parts();
        let shared = Arc::new(AdapterState {
            connection: self.connection,
            connection_generation: self.config.connection,
            lay_profiles: self.config.lay_profiles,
            bridge_budget: self.config.bridge_budget,
            activation_budget: self.config.activation_budget,
            bindings,
            reducer: Mutex::new(reducer),
            stamps: CallbackStampStore::new(self.config.connection, OwnerGeneration(0)),
            pending: Mutex::new(None),
            ready_activation: Mutex::new(None),
            changed: Event::new(),
            cancellation: Event::new(),
            next_nonce: AtomicU64::new(1),
            cancelled: AtomicBool::new(false),
        });
        let adapter = ContextAdmissionAdapter {
            shared: Arc::clone(&shared),
        };
        let observer = ContextAdmissionObserver {
            shared,
            startup_prefix,
            streams: Some(streams),
            adjacent_factories: None,
            space_press: None,
        };
        Ok((adapter, observer, identity))
    }
}

#[derive(Clone)]
pub(crate) struct ContextAdmissionAdapter {
    shared: Arc<AdapterState>,
}

struct AdapterState {
    connection: Connection,
    connection_generation: ConnectionGeneration,
    lay_profiles: Vec<EngineProfile>,
    bridge_budget: Duration,
    activation_budget: Duration,
    bindings: SenderBindings,
    reducer: Mutex<ContextAdmissionReducer<Sequence>>,
    stamps: CallbackStampStore<Sequence>,
    pending: Mutex<Option<PendingFenceState>>,
    ready_activation: Mutex<Option<ReadyActivationState>>,
    changed: Event,
    cancellation: Event,
    next_nonce: AtomicU64,
    cancelled: AtomicBool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusCheck {
    Standard,
    CurrentCompatibility,
    KdeNative,
}

#[derive(Debug, Clone)]
enum FenceKind {
    Acquisition {
        request: RequestGeneration,
        target_path: EnginePath,
    },
    Bridge {
        ping_position: Sequence,
    },
}

#[derive(Debug, Clone)]
struct PendingFenceState {
    nonce: BarrierNonce,
    deadline: Instant,
    kind: FenceKind,
    ready_token: Option<AdmissionToken>,
    marker_observed: bool,
    ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingFence {
    nonce: BarrierNonce,
    deadline: Instant,
}

#[derive(Debug, Clone)]
struct ReadyActivationState {
    fence: PendingFence,
    // Bind completion delivery to its original request, not just a reused path.
    request: RequestGeneration,
    target_path: EnginePath,
    owner: EngineOwner,
    outcome: ActivationOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ActivationOutcome {
    Transfer(TransferGrant),
    SourceFree(ActivationGrant),
    /// An uninstalled, already-fenced context whose word was explicitly reset.
    /// This is not a new focus receipt and carries no transferable source tail.
    ResetUnknown(ActivationGrant),
}

impl ActivationOutcome {
    fn token(&self) -> AdmissionToken {
        let (owner, activation, lineage, revocation) = match self {
            Self::Transfer(grant) => (
                &grant.target_owner,
                &grant.target_activation,
                grant.lineage,
                grant.revocation,
            ),
            Self::SourceFree(grant) | Self::ResetUnknown(grant) => (
                &grant.target_owner,
                &grant.target_activation,
                grant.lineage,
                grant.revocation,
            ),
        };
        AdmissionToken {
            connection: activation.context.connection,
            revocation,
            owner: owner.clone(),
            activation: activation.clone(),
            lineage,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ObservedCallback {
    pub(crate) header: HeaderKey,
    pub(crate) position: Sequence,
    disposition: IngressDisposition,
    guard: RendezvousGuard,
}

#[derive(Debug, Clone)]
pub(crate) struct KeyCallback {
    observed: ObservedCallback,
    owner: EngineOwner,
}

/// Provenance for literal preedit consumed by a target awaiting admission.
/// It grants no word or edit authority and is valid only for that acquisition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingLiteralInputReceipt {
    request: RequestGeneration,
    nonce: BarrierNonce,
    revocation: u64,
    target_path: EnginePath,
    context: Option<ContextKey>,
    origin: ReceiptOrigin,
}

impl PendingLiteralInputReceipt {
    fn matches_ready(&self, ready: &ReadyActivationState, outcome: &ActivationOutcome) -> bool {
        let ActivationOutcome::SourceFree(grant) = outcome else {
            return false;
        };
        ready.request == self.request
            && ready.fence.nonce == self.nonce
            && ready.target_path == self.target_path
            && &ready.outcome == outcome
            && grant.revocation == self.revocation
            && grant.receipt_origin == self.origin
            && self
                .context
                .as_ref()
                .is_none_or(|context| &grant.target_activation.context == context)
    }
}

/// Presentation metadata for one existing acquisition, never a text receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingHintActivation {
    request: RequestGeneration,
    nonce: BarrierNonce,
    target_path: EnginePath,
}

// Preserve only the class of this unsealed shortcut's key-up. No key
// value, new key queue or permission to apply a text operation is retained.
fn blur_release((keyval, _, state): (u32, u32, u32)) -> Option<BlurRelease> {
    if crate::protocol::is_key_press(state) || !crate::protocol::has_command_modifier(state) {
        return None;
    }
    if crate::protocol::is_shift_key(keyval)
        || crate::protocol::is_accept_completion_with_space_key(keyval)
        || matches!(keyval, 0xffe3 | 0xffe4 | 0xffe7 | 0xffe8 | 0xffeb..=0xffee)
    // Ctrl, Meta, Super, Hyper
    {
        Some(BlurRelease::Modifier)
    } else if (0x21..=0x7e).contains(&keyval) {
        Some(BlurRelease::Shortcut)
    } else {
        None
    }
}

pub(crate) enum KeyCallbackObservation {
    Owned(Box<KeyCallback>),
    RetiredShortcutRelease,
    PassiveShift,
    PendingLiteral(PendingLiteralInputReceipt),
    // The revoked scope can only identify a completed, denied callback.
    TimedOut(Box<AdmissionToken>),
    Refused,
}

impl KeyCallbackObservation {
    pub(crate) fn into_key(self) -> Option<KeyCallback> {
        match self {
            Self::Owned(callback) => Some(*callback),
            Self::RetiredShortcutRelease
            | Self::PassiveShift
            | Self::PendingLiteral(_)
            | Self::TimedOut(_)
            | Self::Refused => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FactoryCallback {
    pub(crate) ticket: TicketId,
    #[cfg(test)]
    pub(crate) position: Sequence,
}

fn record_admission_diagnostic(
    flow: &str,
    phase: &str,
    reason: &str,
    (request_generation, nonce): (Option<RequestGeneration>, BarrierNonce),
    snapshot: AdmissionDiagnosticSnapshot,
    fence_present: bool,
    marker_observed: bool,
) {
    trace::record_admission_diagnostic(trace::AdmissionDiagnosticTrace {
        flow,
        phase,
        reason,
        request_generation: request_generation.map(|generation| generation.0),
        nonce: nonce.0,
        reducer_status: snapshot.reducer_status,
        post_decision_unsettled_count: snapshot.unsettled_count,
        owner_generation: snapshot.owner_generation,
        activation_generation: snapshot.activation_generation,
        fence_present,
        marker_observed,
    });
}

impl ContextAdmissionAdapter {
    #[cfg(test)]
    pub(crate) fn test_established(
        path: &str,
        context_path: &str,
        completeness: WordCompleteness,
        tail_epoch: u64,
    ) -> (Self, ActivationGrant, Connection) {
        let (server_socket, peer_socket) =
            std::os::unix::net::UnixStream::pair().expect("context test p2p sockets");
        let guid = zbus::Guid::generate();
        // Some callers are already polling an input callback. Drive both halves
        // of this test-only handshake together on the existing helper thread.
        let (connection, peer) = std::thread::spawn(move || {
            zbus::block_on(futures_lite::future::try_zip(
                zbus::connection::Builder::unix_stream(server_socket)
                    .server(guid)
                    .p2p()
                    .build(),
                zbus::connection::Builder::unix_stream(peer_socket)
                    .p2p()
                    .build(),
            ))
        })
        .join()
        .expect("context test handshake thread")
        .expect("context test P2P handshake");

        let connection_generation = ConnectionGeneration(991);
        let profile = EngineProfile::new("lay-ime-us").expect("context test profile");
        let mut reducer = ContextAdmissionReducer::new(
            connection_generation,
            GlobalEngineMode::Verified,
            GlobalProfile::Lay(profile.clone()),
        );
        let owner = reducer
            .establish_source(
                EnginePath::new(path).expect("context test engine path"),
                ContextKey::new(connection_generation, context_path)
                    .expect("context test input context"),
                completeness,
                tail_epoch,
            )
            .expect("context test established owner");
        let target_activation = reducer
            .activation()
            .expect("context test established activation")
            .clone();
        let lineage = reducer.lineage();
        let revocation = reducer.revocation_generation();
        let bindings =
            SenderBindings::new(":1.0", ":1.1", ":1.2").expect("context test sender roles");
        let shared = Arc::new(AdapterState {
            connection,
            connection_generation,
            lay_profiles: vec![profile],
            bridge_budget: BRIDGE_BUDGET,
            activation_budget: ACTIVATION_BUDGET,
            bindings,
            reducer: Mutex::new(reducer),
            stamps: CallbackStampStore::new(connection_generation, owner.generation),
            pending: Mutex::new(None),
            ready_activation: Mutex::new(None),
            changed: Event::new(),
            cancellation: Event::new(),
            next_nonce: AtomicU64::new(1),
            cancelled: AtomicBool::new(false),
        });
        (
            Self { shared },
            ActivationGrant {
                revocation,
                target_owner: owner,
                target_activation,
                lineage,
                tail_epoch,
                frame_generation: FrameGeneration(1),
                receipt_origin: ReceiptOrigin::Native,
            },
            peer,
        )
    }

    #[cfg(test)]
    pub(crate) fn test_set_word_scope(
        &self,
        owner: &EngineOwner,
        tail_epoch: u64,
        scope: &WordScope,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|mut reducer| {
            if !reducer.is_current_owner(owner) {
                return false;
            }
            reducer.latest_tail_epoch = tail_epoch;
            reducer.lineage = scope.lineage();
            true
        })
    }

    pub(crate) async fn observe_callback(
        &self,
        header: &zbus::message::Header<'_>,
        callback_entered: Instant,
    ) -> Result<ObservedCallback, AdapterError> {
        if self.shared.cancelled.load(Ordering::Acquire) {
            return Err(AdapterError::Cancelled);
        }
        let key = HeaderKey::from_zbus_header(self.shared.connection_generation, header)
            .ok_or(AdapterError::Denied)?;
        if !self
            .shared
            .bindings
            .accepts(HeaderRole::EngineCallback, &key)
        {
            trace::record_context_admission(
                "callback_stamp",
                &key.member,
                key.serial,
                "refused_binding",
                None,
                None,
                None,
            );
            return Err(AdapterError::Denied);
        }
        let Some(guard) = self.shared.stamps.guard() else {
            trace::record_context_admission(
                "callback_stamp",
                &key.member,
                key.serial,
                "guard_absent",
                None,
                None,
                None,
            );
            return Err(AdapterError::Denied);
        };
        match rendezvous_stamp(&self.shared.stamps, key.clone(), guard, callback_entered).await {
            RendezvousOutcome::Stamp(stamp) => {
                if trace::enabled() {
                    let (disposition, owner_generation) =
                        context_admission_trace_disposition(&stamp.disposition);
                    trace::record_context_admission(
                        "callback_stamp",
                        &stamp.header.member,
                        stamp.header.serial,
                        disposition,
                        owner_generation,
                        self.current_activation_generation(),
                        None,
                    );
                }
                Ok(ObservedCallback {
                    header: stamp.header,
                    position: stamp.position,
                    disposition: stamp.disposition,
                    guard,
                })
            }
            RendezvousOutcome::Failed(failure) => {
                trace::record_context_admission(
                    "callback_stamp",
                    &key.member,
                    key.serial,
                    rendezvous_failure_trace(failure),
                    None,
                    None,
                    None,
                );
                if key.member == "ProcessKeyEvent" && failure == RendezvousFailure::Timeout {
                    return Err(AdapterError::Timeout);
                }
                Err(AdapterError::Denied)
            }
        }
    }

    #[cfg(test)]
    pub(crate) async fn begin_key_callback(
        &self,
        expected_owner: &EngineOwner,
        header: &zbus::message::Header<'_>,
        callback_entered: Instant,
    ) -> Result<KeyCallback, AdapterError> {
        let observed = self.observe_callback(header, callback_entered).await?;
        self.key_callback_from_observed(expected_owner, observed, false)
    }

    fn legacy_completion_header(
        &self,
        header: &zbus::message::Header<'_>,
        token: &AdmissionToken,
    ) -> Option<HeaderKey> {
        if self.shared.cancelled.load(Ordering::Acquire)
            || header.message_type() != Type::MethodCall
            || header.interface().map(|value| value.as_str()) != Some(ENGINE_INTERFACE)
        {
            return None;
        }
        let key = HeaderKey::from_zbus_header(self.shared.connection_generation, header)?;
        (key.member == "ProcessKeyEvent"
            && key.path == token.owner_path()
            && self
                .shared
                .bindings
                .accepts(HeaderRole::EngineCallback, &key))
        .then_some(key)
    }

    pub(crate) fn record_text_inert_release_completion(
        &self,
        header: &zbus::message::Header<'_>,
        token: &AdmissionToken,
        content_type: (u32, u32),
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> bool {
        if !crate::protocol::is_text_inert_legacy_release(keyval, state) {
            return false;
        }
        let Some(key) = self.legacy_completion_header(header, token) else {
            return false;
        };
        let Ok(reducer) = self.shared.reducer.lock() else {
            return false;
        };
        if !reducer.revalidate(token) || reducer.settled_content_type != Some(content_type) {
            return false;
        }
        let Some(guard) = self.shared.stamps.guard() else {
            return false;
        };
        guard.owner == token.owner.generation
            && self
                .shared
                .stamps
                .record_completed_release(key, (keyval, keycode, state), guard)
    }

    /// Retire late metadata, never a live key. The caller has already
    /// revoked the old word and confirmed one handled literal append.
    pub(crate) fn record_timed_out_letter(
        &self,
        header: &zbus::message::Header<'_>,
        revoked: &AdmissionToken,
        key: (u32, u32, u32),
    ) {
        let Some(id) = self.legacy_completion_header(header, revoked) else {
            return;
        };
        if revoked.lineage.completeness != WordCompleteness::UnknownStart {
            return;
        }
        let Ok(reducer) = self.shared.reducer.lock() else {
            return;
        };
        if !reducer.revalidate_bridge(revoked) {
            return;
        }
        if let Some(guard) = self.shared.stamps.guard() {
            if guard.owner == revoked.owner.generation {
                self.shared.stamps.record_completed_press(id, key, guard);
            }
        }
    }

    pub(crate) fn key_callback_from_observed(
        &self,
        expected_owner: &EngineOwner,
        observed: ObservedCallback,
        atomic: bool,
    ) -> Result<KeyCallback, AdapterError> {
        let member = if atomic {
            "ProcessKeyEventAtomicV1"
        } else {
            "ProcessKeyEvent"
        };
        if observed.header.member != member {
            return Err(AdapterError::Denied);
        }
        let owner = match &observed.disposition {
            IngressDisposition::Key { owner, .. } => owner.clone(),
            _ => return Err(AdapterError::Denied),
        };
        if &owner != expected_owner || observed.guard.owner != owner.generation {
            return Err(AdapterError::Denied);
        }
        Ok(KeyCallback { observed, owner })
    }

    /// A delayed key-up from the retired generation has no authority over
    /// the successor, including authority to revoke its first word.
    pub(crate) fn retired_shortcut_release(
        &self,
        current: &EngineOwner,
        stamp: &ObservedCallback,
    ) -> bool {
        matches!(&stamp.disposition, IngressDisposition::Key {
            owner, blur_shortcut_release: Some(_), ..
        } if owner != current && owner.path == current.path
            && stamp.guard.owner == current.generation
            && stamp.header.connection == self.shared.connection_generation
            && stamp.header.member == "ProcessKeyEvent")
    }

    pub(crate) fn passive_shift_observation_for(
        &self,
        path: &str,
        observed: &ObservedCallback,
        is_kde: impl FnOnce() -> bool,
    ) -> bool {
        (matches!(observed.disposition, IngressDisposition::PassiveShift)
            || (matches!(
                observed.disposition,
                IngressDisposition::RefocusShiftRelease
            ) && is_kde()))
            && observed.header.member == "ProcessKeyEvent"
            && observed.header.path == path
            && observed.header.connection == self.shared.connection_generation
    }

    pub(crate) async fn observe_content_type_callback(
        &self,
        path: &EnginePath,
        value: (u32, u32),
        header: &zbus::message::Header<'_>,
        callback_entered: Instant,
    ) -> Result<Option<bool>, AdapterError> {
        let observed = self.observe_callback(header, callback_entered).await?;
        let path_matches = header
            .path()
            .is_some_and(|observed_path| observed_path.as_str() == path.as_str());
        if !header
            .interface()
            .is_some_and(|interface| interface.as_str() == PROPERTIES_INTERFACE)
            || observed.header.member != "Set"
            || !path_matches
        {
            return Err(AdapterError::Denied);
        }
        match observed.disposition {
            IngressDisposition::UnchangedContentType {
                token,
                value: recorded,
            } => {
                if recorded != value {
                    return Err(AdapterError::Denied);
                }
                let live = self
                    .shared
                    .reducer
                    .lock()
                    .is_ok_and(|reducer| reducer.revalidate_content_type(&token, path, value));
                // A delayed equality witness cannot touch a newer context.
                Ok(live.then_some(true))
            }
            IngressDisposition::Revocation {
                owner: observed_owner,
            } => {
                // This Set already revoked its ingress owner. If a later
                // FocusIn admitted a new owner on the same engine path, the
                // delayed setter may update content type but cannot revoke
                // the successor's word a second time.
                let successor_is_current = self.shared.reducer.lock().is_ok_and(|reducer| {
                    reducer
                        .owner()
                        .is_some_and(|owner| owner != &observed_owner && &owner.path == path)
                });
                Ok(Some(successor_is_current))
            }
            IngressDisposition::StaleContext => Ok(Some(false)),
            _ => Err(AdapterError::Denied),
        }
    }

    /// The observer already cancelled this older key at a later revocation.
    /// A caller proving no text effect must leave the successor state alone.
    pub(crate) fn key_observation_was_revoked(
        &self,
        callback: &KeyCallback,
        tail_epoch: u64,
    ) -> bool {
        let IngressDisposition::Key { revocation, .. } = &callback.observed.disposition else {
            return false;
        };
        let retired = self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.owner() == Some(&callback.owner)
                && reducer.revocation_generation() != *revocation
                && reducer.latest_tail_epoch == tail_epoch
        });
        if retired {
            trace::record_context_admission(
                "callback_settlement",
                &callback.observed.header.member,
                callback.observed.header.serial,
                "retired_after_revocation",
                Some(callback.owner.generation.0),
                trace::enabled()
                    .then(|| self.current_activation_generation())
                    .flatten(),
                None,
            );
        }
        retired
    }

    pub(crate) fn key_retired_by_observed_word_reset(
        &self,
        callback: &KeyCallback,
        source: &AdmissionToken,
    ) -> bool {
        let IngressDisposition::Key {
            owner, revocation, ..
        } = &callback.observed.disposition
        else {
            return false;
        };
        self.shared.reducer.lock().is_ok_and(|reducer| {
            owner == &callback.owner
                && source.matches_owner(owner)
                && *revocation >= source.revocation
                && *revocation < reducer.revocation_generation()
                && reducer.exact_replay_reset_provenance_is_current(source)
        })
    }

    pub(crate) fn exact_replay_reset_provenance_is_current(&self, source: &AdmissionToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.exact_replay_reset_provenance_is_current(source))
    }

    pub(crate) fn exact_replay_source_token(
        &self,
        token: &AdmissionToken,
        tail_epoch: u64,
    ) -> Option<AdmissionToken> {
        self.shared.reducer.lock().ok().and_then(|reducer| {
            (reducer.latest_tail_epoch == tail_epoch && reducer.revalidate_bridge(token))
                .then(|| token.clone())
        })
    }

    pub(crate) fn align_completed_exact_replay_epoch(
        &self,
        source: &AdmissionToken,
        reset_token: &AdmissionToken,
        source_epoch: u64,
        completed_epoch: u64,
        projected_changes: usize,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|mut reducer| {
            reducer.align_completed_exact_replay_epoch(
                source,
                reset_token,
                source_epoch,
                completed_epoch,
                projected_changes,
            )
        })
    }

    pub(crate) fn completed_exact_replay_boundary_is_current(
        &self,
        source: &AdmissionToken,
        boundary_token: &AdmissionToken,
        source_epoch: u64,
        completed_epoch: u64,
        projected_changes: usize,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.completed_exact_replay_boundary_is_current(
                source,
                boundary_token,
                source_epoch,
                completed_epoch,
                projected_changes,
            )
        })
    }

    pub(crate) fn settle_observed_replay_boundary(
        &self,
        source: &AdmissionToken,
        word_token: &AdmissionToken,
        boundary: ObservedReplayBoundary,
    ) -> Option<AdmissionToken> {
        self.shared.reducer.lock().ok().and_then(|mut reducer| {
            reducer.settle_observed_replay_boundary(source, word_token, boundary)
        })
    }

    pub(crate) fn settle_key_callback(
        &self,
        callback: &KeyCallback,
        settled_state: SettledWordState,
    ) -> bool {
        let accepted = self.shared.reducer.lock().is_ok_and(|mut reducer| {
            reducer.settle_key(&callback.owner, &callback.observed.header, settled_state)
        });
        let activation_generation = trace::enabled()
            .then(|| self.current_activation_generation())
            .flatten();
        trace::record_context_admission(
            "callback_settlement",
            &callback.observed.header.member,
            callback.observed.header.serial,
            if accepted { "accepted" } else { "refused" },
            Some(callback.owner.generation.0),
            activation_generation,
            accepted.then_some(word_completeness_trace(settled_state.lineage.completeness)),
        );
        if accepted {
            self.refresh_acquisition_fence_ready();
        }
        accepted
    }

    pub(crate) fn abandon_observed_key(&self, observed: &ObservedCallback) {
        if let IngressDisposition::Key { owner, .. } = &observed.disposition {
            if self
                .shared
                .reducer
                .lock()
                .is_ok_and(|mut reducer| reducer.abandon_key(owner, &observed.header))
            {
                self.shared.stamps.revoke();
                self.refresh_acquisition_fence_ready();
            }
        }
    }

    pub(crate) fn pending_literal_input_receipt(
        &self,
        path: &str,
        observed: &ObservedCallback,
    ) -> Option<PendingLiteralInputReceipt> {
        if self.shared.cancelled.load(Ordering::Acquire)
            || observed.header.member != "ProcessKeyEvent"
            || observed.header.path.as_str() != path
        {
            return None;
        }
        let IngressDisposition::PendingLiteral(receipt) = &observed.disposition else {
            return None;
        };
        (receipt.target_path.as_str() == path).then(|| receipt.clone())
    }

    pub(crate) fn complete_pending_literal_callback(
        &self,
        header: &zbus::message::Header<'_>,
        receipt: &PendingLiteralInputReceipt,
    ) -> bool {
        let Some(key) = HeaderKey::from_zbus_header(self.shared.connection_generation, header)
        else {
            return false;
        };
        self.shared.stamps.complete_pending_literal(&key, receipt)
    }

    fn ready_literal_callbacks_completed(&self, ready: &ReadyActivationState) -> bool {
        self.shared
            .stamps
            .pending_literal_callbacks_completed(|receipt| {
                receipt.matches_ready(ready, &ready.outcome)
            })
    }

    pub(crate) fn pending_hint_activation(&self, path: &str) -> Option<PendingHintActivation> {
        if self.shared.cancelled.load(Ordering::Acquire) {
            return None;
        }
        let target_path = EnginePath::new(path.to_owned())?;
        // Preserve the existing ready -> reducer lock order.
        let ready = self.shared.ready_activation.lock().ok()?;
        let reducer = self.shared.reducer.lock().ok()?;
        if let Some(ready) = ready.as_ref() {
            return (ready.target_path == target_path
                && reducer.revalidate(&ready.outcome.token()))
            .then_some(PendingHintActivation {
                request: ready.request,
                nonce: ready.fence.nonce,
                target_path,
            });
        }
        let request = reducer.request.as_ref()?;
        if request.lifecycle_revision != reducer.revocation_generation() {
            return None;
        }
        let matches = match request.target {
            RequestTarget::SourceFree => reducer.source_free.as_ref().is_some_and(|target| {
                target.target_path == target_path
                    && matches!(target.status, TicketStatus::Pending | TicketStatus::Ready)
            }),
            RequestTarget::Transfer(id) => reducer.ticket.as_ref().is_some_and(|target| {
                target.id == id
                    && target.target_path.as_ref() == Some(&target_path)
                    && matches!(target.status, TicketStatus::Pending | TicketStatus::Ready)
            }),
        };
        matches.then_some(PendingHintActivation {
            request: request.generation,
            nonce: request.nonce,
            target_path,
        })
    }

    pub(crate) fn activation_preserves_hint_geometry(
        &self,
        receipt: &PendingHintActivation,
        outcome: &ActivationOutcome,
    ) -> bool {
        if self.shared.cancelled.load(Ordering::Acquire) {
            return false;
        }
        let Ok(ready) = self.shared.ready_activation.lock() else {
            return false;
        };
        ready.as_ref().is_some_and(|ready| {
            ready.request == receipt.request
                && ready.fence.nonce == receipt.nonce
                && ready.target_path == receipt.target_path
                && &ready.outcome == outcome
                && self.activation_outcome_is_current(outcome)
        })
    }

    pub(crate) fn activation_preserves_literal_input(
        &self,
        receipt: &PendingLiteralInputReceipt,
        outcome: &ActivationOutcome,
    ) -> bool {
        let Ok(ready) = self.shared.ready_activation.lock() else {
            return false;
        };
        ready.as_ref().is_some_and(|ready| {
            receipt.matches_ready(ready, outcome) && self.activation_outcome_is_current(outcome)
        })
    }

    pub(crate) async fn begin_factory_callback(
        &self,
        header: &zbus::message::Header<'_>,
        callback_entered: Instant,
        expected_profile: EngineProfile,
    ) -> Result<FactoryCallback, AdapterError> {
        let observed = self.observe_callback(header, callback_entered).await?;
        if observed.header.member != "CreateEngine" {
            return Err(AdapterError::Denied);
        }
        let IngressDisposition::Factory {
            ticket,
            expected_profile: observed_profile,
        } = &observed.disposition
        else {
            return Err(AdapterError::Denied);
        };
        if observed_profile != &expected_profile {
            return Err(AdapterError::Denied);
        }
        Ok(FactoryCallback {
            ticket: *ticket,
            #[cfg(test)]
            position: observed.position,
        })
    }

    pub(crate) fn bind_factory_target(
        &self,
        callback: &FactoryCallback,
        target_path: EnginePath,
    ) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|mut reducer| reducer.bind_factory_target(callback.ticket, target_path))
    }

    pub(crate) fn focus_out(&self, owner: &EngineOwner, stamp: &ObservedCallback) -> bool {
        let ticket = match &stamp.disposition {
            IngressDisposition::FocusOut {
                owner: observed_owner,
                ticket,
            } if observed_owner == owner => *ticket,
            _ => return false,
        };
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.ticket.as_ref().is_some_and(|current| {
                current.id == ticket
                    && current.status == TicketStatus::Pending
                    && current.source_owner == *owner
                    && current.focus_out_position.as_ref() == Some(&stamp.position)
            })
        })
    }

    /// Cancel the old composition after its authenticated blur without erasing
    /// later received lifecycle metadata. Such metadata grants no word or edit;
    /// the successor still needs its actual context receipt and marker.
    pub(crate) fn retire_owned_preedit_after_focus_out(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
    ) -> bool {
        self.retire_blurred_source(owner, stamp, None)
    }

    pub(crate) fn retire_empty_blur_before_shortcut_release(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
        epoch: u64,
    ) -> bool {
        self.retire_blurred_source(owner, stamp, Some(epoch))
    }

    fn retire_blurred_source(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
        empty_epoch: Option<u64>,
    ) -> bool {
        let ticket = match &stamp.disposition {
            IngressDisposition::FocusOut {
                owner: observed_owner,
                ticket,
            } if observed_owner == owner => *ticket,
            _ => return false,
        };
        let Ok(reducer) = self.shared.reducer.lock() else {
            return false;
        };
        if !reducer.is_current_owner(owner)
            || !reducer.ticket.as_ref().is_some_and(|current| {
                current.id == ticket
                    && current.status == TicketStatus::Pending
                    && current.source_owner == *owner
                    && current.source_seal.is_none()
                    && current.focus_out_position.as_ref() == Some(&stamp.position)
            })
        {
            return false;
        }
        if let Some(epoch) = empty_epoch {
            if reducer.latest_tail_epoch != epoch
                || reducer.lineage.observed_suffix_chars != 0
                || !self.shared.stamps.native_refocus_before_shortcut_release(
                    &stamp.position,
                    owner,
                    &reducer.unsettled,
                )
            {
                return false;
            }
        }
        self.finish_owned_blur_retirement(reducer);
        true
    }

    /// Reset reached the observer before blur, but its handler ran after
    /// blur opened the ticket. Retire that old word without erasing the
    /// already observed lifecycle. Never turn this into source authority.
    pub(crate) fn retire_reset_before_blur(
        &self,
        source: &AdmissionToken,
        reset: &AdmissionToken,
    ) -> bool {
        let Ok(reducer) = self.shared.reducer.lock() else {
            return false;
        };
        if !reducer.revalidate(reset)
            || !source.shares_input_activation(reset)
            || source.revocation < reducer.last_non_reset_revocation
            || source.revocation >= reset.revocation
            || !reducer.ticket.as_ref().is_some_and(|ticket| {
                ticket.kind == TicketKind::Reflexive
                    && ticket.status == TicketStatus::Pending
                    && ticket.source_owner == source.owner
                    && ticket.source_activation == source.activation
                    && ticket.revocation_at_open == reset.revocation
                    && ticket.source_seal.is_none()
                    && ticket.focus_out_position.is_some()
            })
        {
            return false;
        }
        self.finish_owned_blur_retirement(reducer);
        true
    }

    fn finish_owned_blur_retirement(
        &self,
        mut reducer: std::sync::MutexGuard<'_, ContextAdmissionReducer<Sequence>>,
    ) {
        let retained_acquisition = reducer
            .pending_transfer_target()
            .is_some_and(|target| reducer.discard_pending_target_word(&target));
        if !retained_acquisition {
            reducer.malformed_or_unobserved_lifecycle();
        }
        // Generic unknown-input revocation still clears the stamp store. Here
        // the exact old FocusOut is already admitted; preserve later received
        // FocusIn/Disable records so existing source-free acquisition can run.
        drop(reducer);
        self.refresh_acquisition_fence_ready();
        self.shared.changed.notify(usize::MAX);
    }

    pub(crate) fn focus_out_retired_by_later_ingress(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
    ) -> bool {
        let IngressDisposition::FocusOut {
            owner: observed_owner,
            ticket,
        } = &stamp.disposition
        else {
            return false;
        };
        if observed_owner != owner {
            return false;
        }
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.owner() == Some(owner)
                && reducer.ticket.as_ref().is_some_and(|current| {
                    current.id == *ticket
                        && current.source_owner == *owner
                        && current.status == TicketStatus::Revoked
                })
        })
    }

    pub(crate) fn disable(&self, owner: &EngineOwner, stamp: &ObservedCallback) -> bool {
        if !matches!(
            &stamp.disposition,
            IngressDisposition::Disable { owner: observed_owner } if observed_owner == owner
        ) {
            return false;
        }
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.ticket.as_ref().is_some_and(|current| {
                current.status == TicketStatus::Pending
                    && current.source_owner == *owner
                    && current.disable_position.as_ref() == Some(&stamp.position)
            })
        })
    }

    pub(crate) fn disable_retired_by_later_ingress(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
    ) -> bool {
        if !matches!(
            &stamp.disposition,
            IngressDisposition::Disable { owner: observed_owner } if observed_owner == owner
        ) {
            return false;
        }
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.owner() == Some(owner)
                && reducer.ticket.as_ref().is_some_and(|ticket| {
                    ticket.source_owner == *owner
                        && ticket.status == TicketStatus::Revoked
                        && ticket.disable_position.as_ref() == Some(&stamp.position)
                })
        })
    }

    pub(crate) fn callback_is_stale(&self, stamp: &ObservedCallback) -> bool {
        matches!(stamp.disposition, IngressDisposition::StaleContext)
    }

    pub(crate) fn callback_is_stale_for(
        &self,
        owner: &EngineOwner,
        stamp: &ObservedCallback,
    ) -> bool {
        match &stamp.disposition {
            IngressDisposition::StaleContext => true,
            IngressDisposition::Key {
                owner: observed_owner,
                ..
            }
            | IngressDisposition::FocusOut {
                owner: observed_owner,
                ..
            }
            | IngressDisposition::Disable {
                owner: observed_owner,
            }
            | IngressDisposition::Revocation {
                owner: observed_owner,
            } => observed_owner != owner,
            IngressDisposition::UnchangedContentType { token, .. } => &token.owner != owner,
            IngressDisposition::Passive
            | IngressDisposition::PassiveShift
            | IngressDisposition::RefocusShiftRelease
            | IngressDisposition::PendingLiteral(_)
            | IngressDisposition::Factory { .. } => false,
        }
    }

    pub(crate) fn revocation_matches(&self, owner: &EngineOwner, stamp: &ObservedCallback) -> bool {
        let current_owner = self.current_owner();
        matches!(
            &stamp.disposition,
            IngressDisposition::Revocation {
                owner: observed_owner,
            } if observed_owner == owner
        ) && (current_owner.as_ref() == Some(owner)
            || (current_owner.is_none() && stamp.guard.owner == owner.generation))
    }

    pub(crate) fn seal_source(
        &self,
        owner: &EngineOwner,
        tail_epoch: u64,
        stamp: &ObservedCallback,
    ) -> bool {
        let sealed = self.shared.reducer.lock().is_ok_and(|mut reducer| {
            if trace::enabled() {
                let status = reducer.diagnostic_snapshot();
                let ticket = reducer.ticket.as_ref();
                trace::record(format!(
                    r#"{{"kind":"ibus_context_admission","stage":"source_seal_precondition","serial":{},"owner_matches":{},"unsettled":{},"status":"{}","ticket_source_matches":{},"ticket_pending":{},"ticket_already_sealed":{},"tail_epoch_matches":{},"focus_out_matches":{}}}"#,
                    stamp.header.serial,
                    reducer.owner() == Some(owner),
                    status.unsettled_count,
                    status.reducer_status,
                    ticket.is_some_and(|ticket| ticket.source_owner == *owner),
                    ticket.is_some_and(|ticket| ticket.status == TicketStatus::Pending),
                    ticket.is_some_and(|ticket| ticket.source_seal.is_some()),
                    tail_epoch == reducer.latest_tail_epoch,
                    ticket.is_some_and(|ticket| ticket.focus_out_position.as_ref().is_some_and(|focus_out| stamp.position <= *focus_out)),
                ));
            }
            reducer.seal_source(owner, tail_epoch, stamp.position)
        });
        if sealed {
            self.refresh_acquisition_fence_ready();
        }
        sealed
    }

    #[cfg(test)]
    pub(crate) async fn begin_compatibility_activation(
        &self,
        target_path: EnginePath,
        focus_position: Sequence,
    ) -> Result<PendingFence, AdapterError> {
        let deadline = self.activation_deadline();
        let nonce = self.next_nonce();
        let request = self.begin_activation_request(
            target_path.clone(),
            nonce,
            ReceiptOrigin::CompatibilityProperty,
            focus_position,
            None,
        )?;
        self.finish_compatibility_activation(target_path, request, nonce, deadline)
            .await
    }

    pub(crate) fn start_compatibility_activation(
        &self,
        target_path: EnginePath,
        focus_position: Sequence,
    ) -> Result<(), AdapterError> {
        self.start_compatibility_activation_worker(
            target_path,
            focus_position,
            std::future::ready(None),
            false,
        )
    }

    // Begin the request before platform timing work can yield: literal ingress
    // must belong to this acquisition from its first key. The existing worker
    // still owns the deadline, ordered marker, reducer and expiry checks.
    pub(crate) fn start_compatibility_activation_with_deadline(
        &self,
        target_path: EnginePath,
        focus_position: Sequence,
        deadline: impl Future<Output = Option<Instant>> + Send + 'static,
    ) -> Result<(), AdapterError> {
        self.start_compatibility_activation_worker(target_path, focus_position, deadline, true)
    }

    fn start_compatibility_activation_worker(
        &self,
        target_path: EnginePath,
        focus_position: Sequence,
        deadline: impl Future<Output = Option<Instant>> + Send + 'static,
        require_current_focus: bool,
    ) -> Result<(), AdapterError> {
        let default_deadline = self.activation_deadline();
        let nonce = self.next_nonce();
        let request = self.begin_activation_request_for_focus(
            target_path.clone(),
            nonce,
            ReceiptOrigin::CompatibilityProperty,
            focus_position,
            None,
            if require_current_focus {
                FocusCheck::CurrentCompatibility
            } else {
                FocusCheck::Standard
            },
        )?;
        let adapter = self.clone();
        crate::transport_task::detach(
            &self.shared.connection,
            async move {
                let deadline = deadline.await.unwrap_or(default_deadline);
                if let Ok(fence) = adapter
                    .finish_compatibility_activation(target_path.clone(), request, nonce, deadline)
                    .await
                {
                    adapter
                        .deliver_completed_activation(&target_path, request, fence)
                        .await;
                }
            },
            "lay-context-compatibility-acquisition",
        );
        Ok(())
    }

    async fn finish_compatibility_activation(
        &self,
        target_path: EnginePath,
        request: RequestGeneration,
        nonce: BarrierNonce,
        deadline: Instant,
    ) -> Result<PendingFence, AdapterError> {
        trace::record_admission_timing("get_started", Some(request.0), nonce.0, Some(deadline));
        let result = async {
            let mut operation = Box::pin(self.shared.connection.call_method(
                Some(IBUS_NAME),
                IBUS_PATH,
                Some(PROPERTIES_INTERFACE),
                "Get",
                &(IBUS_INTERFACE, "CurrentInputContext"),
            ));
            let mut timer = Box::pin(async move {
                let _ = async_io::Timer::at(deadline).await;
            });
            let mut changed = Box::pin(self.shared.changed.listen());
            let reply = poll_fn(|task| {
                let request_state = self.shared.reducer.lock().ok().and_then(|reducer| {
                    reducer.request.as_ref().and_then(|current| {
                        (current.generation == request && current.nonce == nonce)
                            .then_some((current.origin, current.reply.is_some()))
                    })
                });
                match request_state {
                    Some((ReceiptOrigin::Native, true)) => return Poll::Ready(Ok(None)),
                    Some(_) => {}
                    None => return Poll::Ready(Err(AdapterError::Denied)),
                }
                if let Poll::Ready(result) = operation.as_mut().poll(task) {
                    return Poll::Ready(result.map(Some).map_err(AdapterError::Bus));
                }
                if timer.as_mut().poll(task).is_ready() {
                    return Poll::Ready(Err(AdapterError::Timeout));
                }
                if changed.as_mut().poll(task).is_ready() {
                    changed = Box::pin(self.shared.changed.listen());
                    task.waker().wake_by_ref();
                }
                Poll::Pending
            })
            .await?;
            if let Some(reply) = reply {
                let context_value = reply
                    .body()
                    .deserialize::<OwnedValue>()
                    .map_err(|_| AdapterError::Denied)?;
                let context_path =
                    OwnedObjectPath::try_from(context_value).map_err(|_| AdapterError::Denied)?;
                let context =
                    ContextKey::new(self.shared.connection_generation, context_path.as_str())
                        .ok_or(AdapterError::Denied)?;
                if !self.shared.reducer.lock().is_ok_and(|mut reducer| {
                    reducer.context_reply(request, nonce, context, reply.recv_position())
                }) {
                    return Err(AdapterError::Denied);
                }
            }
            trace::record_admission_timing(
                "reply_accepted",
                Some(request.0),
                nonce.0,
                Some(deadline),
            );
            self.confirm_unset_global_profile(request, nonce, deadline)
                .await?;
            self.arm_and_emit_marker(target_path, request, nonce, deadline, false)
                .await
        }
        .await;
        if result.is_err() {
            if let Ok(mut reducer) = self.shared.reducer.lock() {
                reducer.context_acquisition_failed(request);
            }
        }
        result
    }

    #[cfg(test)]
    pub(crate) async fn begin_native_activation(
        &self,
        target_path: EnginePath,
        context: ContextKey,
        focus_position: Sequence,
    ) -> Result<PendingFence, AdapterError> {
        let deadline = self.activation_deadline();
        let nonce = self.next_nonce();
        let request = self.begin_activation_request(
            target_path.clone(),
            nonce,
            ReceiptOrigin::Native,
            focus_position,
            Some(&context),
        )?;
        self.finish_native_activation(
            target_path,
            context,
            focus_position,
            request,
            PendingFence { nonce, deadline },
            false,
        )
        .await
    }

    #[cfg(test)]
    pub(crate) fn start_native_activation(
        &self,
        target_path: EnginePath,
        context: ContextKey,
        focus_position: Sequence,
    ) -> Result<(), AdapterError> {
        self.start_native_activation_for_focus(target_path, context, focus_position, false)
    }

    pub(crate) fn native_refocus_superseded_after_blur(
        &self,
        path: &EnginePath,
        observed: &ObservedCallback,
    ) -> bool {
        observed.header.member == "FocusInId"
            && observed.header.path == path.as_str()
            && self.shared.reducer.lock().is_ok_and(|reducer| {
                reducer.ticket.as_ref().is_some_and(|ticket| {
                    ticket.status == TicketStatus::Revoked
                        && ticket.kind == TicketKind::Reflexive
                        && ticket.target_path.as_ref() == Some(path)
                        && ticket.source_seal.is_none()
                        && ticket
                            .focus_out_position
                            .is_some_and(|pos| pos < observed.position)
                        && !self
                            .shared
                            .stamps
                            .is_current_focus(path.as_str(), &observed.position)
                })
            })
    }

    pub(crate) fn start_native_activation_for_focus(
        &self,
        target_path: EnginePath,
        context: ContextKey,
        focus_position: Sequence,
        kde_native: bool,
    ) -> Result<(), AdapterError> {
        let deadline = self.activation_deadline();
        let nonce = self.next_nonce();
        let request = self.begin_activation_request_for_focus(
            target_path.clone(),
            nonce,
            ReceiptOrigin::Native,
            focus_position,
            Some(&context),
            if kde_native {
                FocusCheck::KdeNative
            } else {
                FocusCheck::Standard
            },
        )?;
        let adapter = self.clone();
        crate::transport_task::detach(
            &self.shared.connection,
            async move {
                if let Ok(fence) = adapter
                    .finish_native_activation(
                        target_path.clone(),
                        context,
                        focus_position,
                        request,
                        PendingFence { nonce, deadline },
                        kde_native,
                    )
                    .await
                {
                    adapter
                        .deliver_completed_activation(&target_path, request, fence)
                        .await;
                }
            },
            "lay-context-native-acquisition",
        );
        Ok(())
    }

    async fn finish_native_activation(
        &self,
        target_path: EnginePath,
        context: ContextKey,
        focus_position: Sequence,
        request: RequestGeneration,
        fence: PendingFence,
        kde_native: bool,
    ) -> Result<PendingFence, AdapterError> {
        let PendingFence { nonce, deadline } = fence;
        let trace_target = trace::enabled().then(|| target_path.as_str().to_owned());
        let trace_context = trace::enabled().then(|| context.path.as_str().to_owned());
        let result = async {
            let (accepted, revocation) = match self.shared.reducer.lock() {
                Ok(mut reducer) => {
                    let accepted = reducer.context_reply(request, nonce, context, focus_position);
                    (accepted, Some(reducer.revocation_generation()))
                }
                Err(error) => {
                    drop(error);
                    (false, None)
                }
            };
            if let Some(target) = trace_target.as_deref() {
                trace::record_native_activation(trace::NativeActivationTrace {
                    stage: "context_reply",
                    outcome: if accepted { "accepted" } else { "refused" },
                    target_path: target,
                    request_generation: Some(request.0),
                    nonce: nonce.0,
                    context_path: trace_context.as_deref(),
                    owner_generation: None,
                    revocation,
                    profile: None,
                    route: None,
                });
            }
            if !accepted {
                return Err(AdapterError::Denied);
            }
            self.confirm_unset_global_profile(request, nonce, deadline)
                .await?;
            self.arm_and_emit_marker(target_path, request, nonce, deadline, kde_native)
                .await
        }
        .await;
        if result.is_err() {
            if let Ok(mut reducer) = self.shared.reducer.lock() {
                reducer.context_acquisition_failed(request);
            }
        }
        result
    }

    async fn confirm_unset_global_profile(
        &self,
        request: RequestGeneration,
        nonce: BarrierNonce,
        deadline: Instant,
    ) -> Result<(), AdapterError> {
        let needed = {
            let reducer = self
                .shared
                .reducer
                .lock()
                .map_err(|_| AdapterError::Denied)?;
            if !reducer
                .request
                .as_ref()
                .is_some_and(|current| current.generation == request && current.nonce == nonce)
            {
                return Err(AdapterError::Denied);
            }
            reducer.profile == GlobalProfile::Unset
        };
        if !needed {
            return Ok(());
        }
        // One observation on the existing connection, within the original
        // acquisition budget. The marker orders it with lifecycle ingress.
        let property = (IBUS_INTERFACE, "GlobalEngine");
        let mut operation = Box::pin(before_deadline(
            self.shared.connection.call_method(
                Some(IBUS_NAME),
                IBUS_PATH,
                Some(PROPERTIES_INTERFACE),
                "Get",
                &property,
            ),
            deadline,
        ));
        let mut changed = Box::pin(self.shared.changed.listen());
        let reply = poll_fn(|task| {
            if self.shared.cancelled.load(Ordering::Acquire)
                || !self.shared.reducer.lock().is_ok_and(|reducer| {
                    reducer.request.as_ref().is_some_and(|current| {
                        current.generation == request && current.nonce == nonce
                    })
                })
            {
                return Poll::Ready(Err(AdapterError::Denied));
            }
            if let Poll::Ready(result) = operation.as_mut().poll(task) {
                return Poll::Ready(result);
            }
            if changed.as_mut().poll(task).is_ready() {
                changed = Box::pin(self.shared.changed.listen());
                task.waker().wake_by_ref();
            }
            Poll::Pending
        })
        .await?;
        let value = reply
            .body()
            .deserialize::<OwnedValue>()
            .map_err(|_| AdapterError::Denied)?;
        let name = crate::observed_ibus_engine::decode(&value).map_err(|_| AdapterError::Denied)?;
        let profile = classify_profile(&self.shared.lay_profiles, &name)?;
        if !self.shared.reducer.lock().is_ok_and(|mut reducer| {
            reducer.confirm_unset_global_profile(request, nonce, profile, reply.recv_position())
        }) {
            return Err(AdapterError::Denied);
        }
        Ok(())
    }

    async fn deliver_completed_activation(
        &self,
        target_path: &EnginePath,
        request: RequestGeneration,
        fence: PendingFence,
    ) {
        // Reuse the acquisition's event/deadline/cancellation wait. Native
        // Get/marker work finishes before taking any engine interface guard.
        if self
            .wait_for_acquisition_completion(target_path, request, fence)
            .await
            .is_err()
        {
            self.expire_fence(fence);
            return;
        }
        crate::engine::LayIbusEngine::deliver_ready_context_activation(
            &self.shared.connection,
            self,
            target_path,
            request,
            fence,
        )
        .await;
    }

    #[cfg(test)]
    pub(crate) fn finish_activation(
        &self,
        fence: PendingFence,
    ) -> Result<ActivationOutcome, AdapterError> {
        self.take_ready_activation(Some(fence), None)
            .ok_or(AdapterError::Denied)
    }

    #[cfg(test)]
    pub(crate) fn try_finish_activation_for(
        &self,
        target_path: &EnginePath,
    ) -> Result<Option<ActivationOutcome>, AdapterError> {
        Ok(self.take_ready_activation(None, Some(target_path)))
    }

    pub(crate) fn pending_activation_for(
        &self,
        target_path: &EnginePath,
    ) -> Option<ActivationOutcome> {
        self.discard_stale_ready_activation();
        self.shared
            .ready_activation
            .lock()
            .ok()?
            .as_ref()
            .filter(|ready| &ready.target_path == target_path)
            .filter(|ready| self.ready_literal_callbacks_completed(ready))
            .map(|ready| ready.outcome.clone())
    }

    pub(crate) fn same_instance(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    pub(crate) fn pending_activation_for_request(
        &self,
        target_path: &EnginePath,
        request: RequestGeneration,
        fence: PendingFence,
    ) -> Option<ActivationOutcome> {
        if self.shared.cancelled.load(Ordering::Acquire) {
            return None;
        }
        // Match and revalidate under the existing ready -> reducer order.
        // Do not take a grant before the target engine can install it.
        let ready = self.shared.ready_activation.lock().ok()?;
        let ready = ready.as_ref()?;
        if ready.request != request
            || ready.fence != fence
            || &ready.target_path != target_path
            || &ready.owner.path != target_path
        {
            return None;
        }
        let reducer = self.shared.reducer.lock().ok()?;
        let token = ready.outcome.token();
        (token.matches_owner(&ready.owner)
            && reducer.revalidate(&token)
            && self.ready_literal_callbacks_completed(ready))
        .then(|| ready.outcome.clone())
    }

    pub(crate) fn acknowledge_activation(&self, outcome: &ActivationOutcome) -> bool {
        // Same ready-before-reducer order as publication. Never acknowledge a
        // Reset replacement using a previously peeked transferable outcome.
        let Ok(mut ready) = self.shared.ready_activation.lock() else {
            return false;
        };
        let Ok(reducer) = self.shared.reducer.lock() else {
            return false;
        };
        if !reducer.revalidate(&outcome.token()) {
            return false;
        }
        if !ready
            .as_ref()
            .is_some_and(|current| &current.outcome == outcome)
        {
            return false;
        }
        *ready = None;
        drop(reducer);
        drop(ready);
        self.refresh_acquisition_fence_ready();
        true
    }

    pub(crate) fn acknowledge_activation_with_literal_input(
        &self,
        outcome: &ActivationOutcome,
        receipt: &PendingLiteralInputReceipt,
        literal_tail: &str,
        tail_epoch: u64,
        content_type: (u32, u32),
    ) -> Option<(WordScope, AdmissionToken)> {
        if self.shared.cancelled.load(Ordering::Acquire) {
            return None;
        }
        // Preserve Ready -> reducer order and validate the original grant.
        // A newer unrelated current token cannot replace this acquisition.
        let mut ready = self.shared.ready_activation.lock().ok()?;
        let mut reducer = self.shared.reducer.lock().ok()?;
        if !receipt.matches_ready(ready.as_ref()?, outcome) || !reducer.revalidate(&outcome.token())
        {
            return None;
        }
        let ActivationOutcome::SourceFree(grant) = outcome else {
            return None;
        };
        let settled = reducer.settle_source_free_literal_input(
            grant,
            tail_epoch,
            literal_tail,
            content_type,
        )?;
        *ready = None;
        drop(reducer);
        drop(ready);
        self.refresh_acquisition_fence_ready();
        Some(settled)
    }

    pub(crate) async fn begin_bridge_fence(&self) -> Result<PendingFence, AdapterError> {
        let deadline = self.bridge_deadline();
        loop {
            let cancelled = self.shared.cancellation.listen();
            if self.shared.cancelled.load(Ordering::Acquire) {
                return Err(AdapterError::Cancelled);
            }
            let nonce = self.next_nonce();
            trace::record_admission_timing("bridge_begin", None, nonce.0, Some(deadline));
            let sent = OwnedValue::from(nonce.0);
            let ping = before_deadline(
                self.shared.connection.call_method(
                    Some(IBUS_NAME),
                    IBUS_PATH,
                    Some(IBUS_INTERFACE),
                    "Ping",
                    &sent,
                ),
                deadline,
            );
            let reply = futures_lite::future::or(
                async {
                    cancelled.await;
                    Err(AdapterError::Cancelled)
                },
                ping,
            )
            .await?;
            trace::record_admission_timing("bridge_ping_complete", None, nonce.0, Some(deadline));
            let echoed = reply
                .body()
                .deserialize::<OwnedValue>()
                .map_err(|_| AdapterError::Denied)?;
            if echoed != sent {
                return Err(AdapterError::Denied);
            }
            match self.arm_fence(PendingFenceState {
                nonce,
                deadline,
                kind: FenceKind::Bridge {
                    ping_position: reply.recv_position(),
                },
                ready_token: None,
                marker_observed: false,
                ready: false,
            }) {
                Ok(()) => {}
                Err(AdapterError::Busy) => {
                    // A selected engine may still be publishing its activation.
                    // Keep the original bridge budget and wait on its existing
                    // event. The next iteration needs a fresh Ping: this reply
                    // preceded completion of the activation fence.
                    self.wait_for_pending_activation(deadline).await?;
                    continue;
                }
                Err(error) => return Err(error),
            }
            if before_deadline(
                self.shared.connection.emit_signal(
                    None::<()>,
                    MARKER_PATH,
                    MARKER_INTERFACE,
                    MARKER_MEMBER,
                    &nonce.0,
                ),
                deadline,
            )
            .await
            .is_err()
            {
                self.clear_fence(nonce);
                return Err(AdapterError::Timeout);
            }
            trace::record_admission_timing("bridge_marker_emitted", None, nonce.0, Some(deadline));
            return Ok(PendingFence { nonce, deadline });
        }
    }

    async fn wait_for_pending_activation(&self, deadline: Instant) -> Result<(), AdapterError> {
        loop {
            // Listen before inspecting the slot so publication cannot be lost.
            let changed = self.shared.changed.listen();
            if self.shared.cancelled.load(Ordering::Acquire) {
                return Err(AdapterError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(AdapterError::Timeout);
            }
            {
                let slot = self
                    .shared
                    .pending
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                match slot.as_ref().map(|pending| &pending.kind) {
                    None => return Ok(()),
                    Some(FenceKind::Bridge { .. }) => return Err(AdapterError::Busy),
                    Some(FenceKind::Acquisition { .. }) => {}
                }
            }
            before_deadline(
                async {
                    changed.await;
                    Ok(())
                },
                deadline,
            )
            .await?;
        }
    }

    pub(crate) fn finish_bridge_fence(
        &self,
        fence: PendingFence,
    ) -> Result<AdmissionToken, AdapterError> {
        self.take_ready_fence(fence, true)?
            .ok_or(AdapterError::Denied)
    }

    pub(crate) fn revalidate(&self, token: &AdmissionToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.revalidate(token))
    }

    pub(crate) fn admitted_content_type(&self, token: &AdmissionToken) -> Option<(u32, u32)> {
        let reducer = self.shared.reducer.lock().ok()?;
        reducer
            .revalidate(token)
            .then_some(reducer.settled_content_type)
            .flatten()
    }

    /// Recheck only an existing display. Read the ordered focus history
    /// under the same lock used by focus ingress, without acquiring a lease.
    pub(crate) fn revalidate_focus_display(
        &self,
        token: &AdmissionToken,
        position: Sequence,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.revalidate_bridge(token)
                && self
                    .shared
                    .stamps
                    .is_current_focus(token.owner_path(), &position)
        })
    }

    pub(crate) fn revalidate_bridge(&self, token: &AdmissionToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.revalidate_bridge(token))
    }

    pub(crate) fn settle_soft_reset_rereceipt(
        &self,
        owner: &EngineOwner,
        reset_token: &AdmissionToken,
        settled: SettledWordState,
    ) -> Option<AdmissionToken> {
        self.shared.reducer.lock().ok().and_then(|mut reducer| {
            reducer
                .settle_soft_reset_rereceipt(owner, reset_token, settled)
                .then(|| reducer.admission_token())
                .flatten()
        })
    }

    pub(crate) fn settle_bridge_output(
        &self,
        token: &AdmissionToken,
        settled: SettledWordState,
    ) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|mut reducer| reducer.settle_bridge_output(token, settled))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "forward one existing observation explicitly to its sole reducer publisher"
    )]
    pub(crate) fn publish_exact_manual_snapshot(
        &self,
        token: &AdmissionToken,
        tail_epoch: u64,
        tail: String,
        observed_external_prefix: Option<String>,
        observation_revision: u64,
        expires_at: Instant,
        provenance: ExactManualSourceProvenance,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|mut reducer| {
            reducer.publish_exact_manual_snapshot(
                token,
                tail_epoch,
                tail,
                observed_external_prefix,
                observation_revision,
                expires_at,
                provenance,
            )
        })
    }

    pub(crate) fn invalidate_exact_manual_snapshot(&self, owner: &EngineOwner) {
        if let Ok(mut reducer) = self.shared.reducer.lock() {
            reducer.invalidate_exact_manual_snapshot(owner);
        }
    }

    pub(crate) fn fresh_exact_manual_source_allowed(&self, token: &AdmissionToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.fresh_exact_manual_source_allowed(token))
    }

    pub(crate) fn admit_fresh_manual_source_after_owned_reset(
        &self,
        source: &AdmissionToken,
        reset: &AdmissionToken,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|mut reducer| {
            reducer.admit_fresh_manual_source_after_owned_reset(source, reset)
        })
    }

    pub(crate) fn exact_manual_snapshot_is_current(
        &self,
        token: &AdmissionToken,
        tail_epoch: u64,
        tail: &str,
        observation_revision: u64,
    ) -> bool {
        self.shared.reducer.lock().is_ok_and(|reducer| {
            reducer.exact_manual_snapshot_is_current(token, tail_epoch, tail, observation_revision)
        })
    }

    pub(crate) fn current_exact_manual_snapshot(
        &self,
        token: &AdmissionToken,
        tail_epoch: u64,
        tail: &str,
        observation_revision: u64,
    ) -> Option<ExactManualSourceSnapshotReceipt> {
        self.shared.reducer.lock().ok().and_then(|reducer| {
            reducer.current_exact_manual_snapshot(token, tail_epoch, tail, observation_revision)
        })
    }

    pub(crate) fn current_token(&self) -> Option<AdmissionToken> {
        self.shared
            .reducer
            .lock()
            .ok()
            .and_then(|reducer| reducer.admission_token())
    }

    pub(crate) fn selection_result_context(
        &self,
        source: &AdmissionToken,
    ) -> Option<AdmissionToken> {
        self.shared
            .reducer
            .lock()
            .ok()?
            .selection_result_context(source)
    }

    pub(crate) fn current_layout_intent_token_for(
        &self,
        owner: &EngineOwner,
    ) -> Option<LayoutIntentToken> {
        self.shared
            .reducer
            .lock()
            .ok()
            .and_then(|reducer| reducer.layout_intent_token_for(owner))
    }

    pub(crate) fn revalidate_layout_intent(&self, token: &LayoutIntentToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.revalidate_layout_intent(token))
    }

    pub(crate) fn revalidate_committed_layout_intent(&self, token: &LayoutIntentToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|reducer| reducer.revalidate_committed_layout_intent(token))
    }

    pub(crate) fn revoke_layout_intent(&self, token: &LayoutIntentToken) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|mut reducer| reducer.revoke_layout_intent(token))
    }

    pub(crate) fn revoke_current_owner(&self, owner: &EngineOwner) -> bool {
        let Ok(mut reducer) = self.shared.reducer.lock() else {
            return false;
        };
        if !reducer.is_current_owner(owner) {
            return false;
        }
        reducer.malformed_or_unobserved_lifecycle();
        self.shared.stamps.revoke();
        true
    }

    pub(crate) fn ready_reset_replaces(&self, owner: &EngineOwner) -> bool {
        let Ok(ready) = self.shared.ready_activation.lock() else {
            return false;
        };
        let Some(current) = ready.as_ref() else {
            return false;
        };
        let Ok(reducer) = self.shared.reducer.lock() else {
            return false;
        };
        matches!(
            &current.outcome,
            ActivationOutcome::ResetUnknown(grant) if &grant.target_owner == owner
        ) && reducer.revalidate(&current.outcome.token())
    }

    #[cfg(test)]
    pub(crate) async fn complete_activation(
        &self,
        fence: PendingFence,
    ) -> Result<ActivationOutcome, AdapterError> {
        if let Err(error) = self.wait_for_fence(fence, false).await {
            self.expire_fence(fence);
            return Err(error);
        }
        self.finish_activation(fence)
    }

    pub(crate) async fn complete_bridge_fence(
        &self,
        fence: PendingFence,
    ) -> Result<AdmissionToken, AdapterError> {
        if let Err(error) = self.wait_for_fence(fence, true).await {
            trace::record_admission_timing(
                "bridge_wait_failed",
                None,
                fence.nonce.0,
                Some(fence.deadline),
            );
            self.expire_fence(fence);
            return Err(error);
        }
        trace::record_admission_timing(
            "bridge_wait_complete",
            None,
            fence.nonce.0,
            Some(fence.deadline),
        );
        self.finish_bridge_fence(fence)
    }

    pub(crate) fn current_owner(&self) -> Option<EngineOwner> {
        self.shared
            .reducer
            .lock()
            .ok()
            .and_then(|reducer| reducer.owner().cloned())
    }

    pub(crate) fn current_activation_generation(&self) -> Option<u64> {
        self.shared.reducer.lock().ok().and_then(|reducer| {
            reducer
                .activation()
                .map(|activation| activation.generation.0)
        })
    }

    pub(crate) fn activation_outcome_is_current(&self, outcome: &ActivationOutcome) -> bool {
        self.activation_outcome_token(outcome).is_some()
    }

    pub(crate) fn activation_outcome_token(
        &self,
        outcome: &ActivationOutcome,
    ) -> Option<AdmissionToken> {
        let token = outcome.token();
        self.revalidate(&token).then_some(token)
    }

    pub(crate) fn bind_source_free_tail_epoch(
        &self,
        grant: &ActivationGrant,
        tail_epoch: u64,
    ) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|mut reducer| reducer.bind_source_free_tail_epoch(grant, tail_epoch))
    }

    pub(crate) fn bind_reset_tail_epoch(&self, grant: &ActivationGrant, tail_epoch: u64) -> bool {
        self.shared
            .reducer
            .lock()
            .is_ok_and(|mut reducer| reducer.bind_reset_tail_epoch(grant, tail_epoch))
    }

    #[cfg(test)]
    pub(crate) fn test_bind_activation_outcome(&self, outcome: &ActivationOutcome) {
        let (owner, activation, lineage) = match outcome {
            ActivationOutcome::Transfer(grant) => (
                grant.target_owner.clone(),
                grant.target_activation.clone(),
                grant.lineage,
            ),
            ActivationOutcome::SourceFree(grant) | ActivationOutcome::ResetUnknown(grant) => (
                grant.target_owner.clone(),
                grant.target_activation.clone(),
                grant.lineage,
            ),
        };
        let mut reducer = self.shared.reducer.lock().expect("context test reducer");
        reducer.owner = Some(owner);
        reducer.activation = Some(activation);
        reducer.lineage = lineage;
    }

    pub(crate) fn context_key(&self, path: impl Into<String>) -> Option<ContextKey> {
        ContextKey::new(self.shared.connection_generation, path)
    }

    pub(crate) fn enrich_native_activation(
        &self,
        expected_owner: &EngineOwner,
        target_path: &EnginePath,
        context: &ContextKey,
        observed: &ObservedCallback,
    ) -> Option<bool> {
        if observed.header.member != "FocusInId"
            || observed.guard.owner != expected_owner.generation
            || self.callback_is_stale_for(expected_owner, observed)
        {
            return Some(false);
        }
        match self.shared.reducer.lock() {
            Ok(mut reducer) => {
                reducer.enrich_native_activation(expected_owner, target_path, context)
            }
            Err(_) => Some(false),
        }
    }

    pub(crate) fn enrich_pending_native_activation(
        &self,
        target_path: &EnginePath,
        context: ContextKey,
        observed: &ObservedCallback,
    ) -> bool {
        if observed.header.member != "FocusInId"
            || observed.header.path != target_path.as_str()
            || self.callback_is_stale(observed)
        {
            return false;
        }
        let mut advanced = false;
        let enriched = self.shared.reducer.lock().is_ok_and(|mut reducer| {
            if !reducer.enrich_pending_native_activation(target_path, context, observed.position) {
                return false;
            }
            // Only the reducer can confirm that this is the same context.
            if let Some(position) = reducer
                .ticket
                .as_mut()
                .and_then(|ticket| ticket.confirmed_bridge_focus.as_mut())
                .filter(|position| observed.position > **position)
            {
                *position = observed.position;
                advanced = true;
            }
            true
        });
        if advanced {
            self.refresh_acquisition_fence_ready();
        }
        if enriched {
            self.shared.changed.notify(usize::MAX);
        }
        enriched
    }

    #[cfg(test)]
    pub(crate) fn cancel_observer(&self) {
        self.shared.cancelled.store(true, Ordering::Release);
        self.shared.cancellation.notify(usize::MAX);
        self.shared.changed.notify(usize::MAX);
    }

    #[cfg(test)]
    fn begin_activation_request(
        &self,
        target_path: EnginePath,
        nonce: BarrierNonce,
        origin: ReceiptOrigin,
        focus_position: Sequence,
        native_context_hint: Option<&ContextKey>,
    ) -> Result<RequestGeneration, AdapterError> {
        self.begin_activation_request_for_focus(
            target_path,
            nonce,
            origin,
            focus_position,
            native_context_hint,
            FocusCheck::Standard,
        )
    }

    fn begin_activation_request_for_focus(
        &self,
        target_path: EnginePath,
        nonce: BarrierNonce,
        origin: ReceiptOrigin,
        focus_position: Sequence,
        native_context_hint: Option<&ContextKey>,
        check: FocusCheck,
    ) -> Result<RequestGeneration, AdapterError> {
        // Different-context native enrichment can revoke its request before
        // the old marker arrives. Retire only that stale acquisition through
        // the existing publication boundary before testing slot occupancy.
        self.refresh_acquisition_fence_ready();
        let trace_target = (origin == ReceiptOrigin::Native && trace::enabled())
            .then(|| target_path.as_str().to_owned());
        // Serialize reducer begin with completed-result publication. Reuse
        // the pending-slot lock; never await or prune ready state while held.
        let publication = match self.shared.pending.lock() {
            Ok(publication) => publication,
            Err(error) => {
                drop(error);
                if let Some(target) = trace_target.as_deref() {
                    trace::record_native_activation(trace::NativeActivationTrace {
                        stage: "begin",
                        outcome: "refused_pending_lock",
                        target_path: target,
                        request_generation: None,
                        nonce: nonce.0,
                        context_path: None,
                        owner_generation: None,
                        revocation: None,
                        profile: None,
                        route: None,
                    });
                }
                return Err(AdapterError::Denied);
            }
        };
        let mut reducer = match self.shared.reducer.lock() {
            Ok(reducer) => reducer,
            Err(error) => {
                drop(error);
                drop(publication);
                if let Some(target) = trace_target.as_deref() {
                    trace::record_native_activation(trace::NativeActivationTrace {
                        stage: "begin",
                        outcome: "refused_reducer_lock",
                        target_path: target,
                        request_generation: None,
                        nonce: nonce.0,
                        context_path: None,
                        owner_generation: None,
                        revocation: None,
                        profile: None,
                        route: None,
                    });
                }
                return Err(AdapterError::Denied);
            }
        };
        if check == FocusCheck::CurrentCompatibility
            && !self
                .shared
                .stamps
                .is_current_focus(target_path.as_str(), &focus_position)
        {
            trace::record(
                r#"{"kind":"ibus_context_admission","stage":"activation_focus","status":"superseded_ingress"}"#,
            );
            return Err(AdapterError::SupersededFocus);
        }
        if publication.as_ref().is_some_and(|pending| {
            check != FocusCheck::KdeNative
                || origin != ReceiptOrigin::Native
                || !self.kde_transfer_behind_bridge(
                    pending,
                    &reducer,
                    &target_path,
                    native_context_hint,
                    focus_position,
                )
        }) {
            drop(publication);
            if let Some(target) = trace_target.as_deref() {
                trace::record_native_activation(trace::NativeActivationTrace {
                    stage: "begin",
                    outcome: "busy",
                    target_path: target,
                    request_generation: None,
                    nonce: nonce.0,
                    context_path: None,
                    owner_generation: None,
                    revocation: None,
                    profile: None,
                    route: Some("pending_occupied"),
                });
            }
            return Err(AdapterError::Busy);
        }
        let has_transfer = reducer.ticket.as_ref().is_some_and(|ticket| {
            ticket.status == TicketStatus::Pending
                && ticket.target_path.as_ref() == Some(&target_path)
        });
        let trace_profile = trace_target.as_ref().and_then(|_| match &reducer.profile {
            GlobalProfile::Lay(profile) | GlobalProfile::Foreign(profile) => {
                Some(profile.as_str().to_owned())
            }
            GlobalProfile::Unset => None,
        });
        let trace_revocation = reducer.revocation_generation();
        let trace_route = if has_transfer {
            "transfer"
        } else {
            "source_free"
        };
        let request = if has_transfer {
            reducer.focus_in(&target_path, nonce, origin, focus_position)
        } else {
            reducer.begin_source_free_activation(target_path, nonce, origin, focus_position)
        }
        .ok_or(AdapterError::Denied)
        .and_then(|generation| {
            if let Some(context) = native_context_hint {
                if !reducer.bind_pending_native_context(generation, nonce, context.clone()) {
                    return Err(AdapterError::Denied);
                }
            }
            if publication.is_some() {
                // Only the checked KDE handoff can register in an occupied slot.
                let ticket = reducer.ticket.as_mut().ok_or(AdapterError::Denied)?;
                ticket.confirmed_bridge_focus = Some(focus_position);
            }
            Ok(generation)
        });
        drop(reducer);
        drop(publication);
        if let Some(target) = trace_target.as_deref() {
            trace::record_native_activation(trace::NativeActivationTrace {
                stage: "begin",
                outcome: if request.is_ok() {
                    "accepted"
                } else {
                    "refused"
                },
                target_path: target,
                request_generation: request.as_ref().ok().map(|request| request.0),
                nonce: nonce.0,
                context_path: None,
                owner_generation: None,
                revocation: Some(trace_revocation),
                profile: trace_profile.as_deref(),
                route: Some(trace_route),
            });
        }
        self.discard_stale_ready_activation();
        request
    }

    fn discard_stale_ready_activation(&self) {
        // Reset replaces an outcome inside the same request/owner slot. Keep
        // validation and removal atomic so a stale snapshot cannot erase its
        // current ResetUnknown replacement.
        let Ok(mut ready) = self.shared.ready_activation.lock() else {
            return;
        };
        let Some(current) = ready.as_ref() else {
            return;
        };
        let Ok(reducer) = self.shared.reducer.lock() else {
            return;
        };
        if reducer.revalidate(&current.outcome.token()) {
            return;
        }
        let ready_fence = ready.take().map(|ready| ready.fence);
        drop(reducer);
        drop(ready);
        if let Some(fence) = ready_fence {
            self.clear_fence(fence.nonce);
        }
    }

    async fn arm_and_emit_marker(
        &self,
        target_path: EnginePath,
        request: RequestGeneration,
        nonce: BarrierNonce,
        deadline: Instant,
        kde_native: bool,
    ) -> Result<PendingFence, AdapterError> {
        let trace_target = trace::enabled().then(|| target_path.as_str().to_owned());
        let pending = PendingFenceState {
            nonce,
            deadline,
            kind: FenceKind::Acquisition {
                request,
                target_path,
            },
            ready_token: None,
            marker_observed: false,
            ready: false,
        };
        let arm_result = if kde_native {
            self.arm_kde_native_fence(pending).await
        } else {
            self.arm_fence(pending)
        };
        if let Some(target) = trace_target.as_deref() {
            trace::record_native_activation(trace::NativeActivationTrace {
                stage: "marker_arm",
                outcome: match &arm_result {
                    Ok(()) => "armed",
                    Err(AdapterError::Busy) => "refused_busy",
                    Err(AdapterError::Denied) => "refused_denied",
                    Err(_) => "refused_error",
                },
                target_path: target,
                request_generation: Some(request.0),
                nonce: nonce.0,
                context_path: None,
                owner_generation: None,
                revocation: None,
                profile: None,
                route: None,
            });
        }
        arm_result?;
        if before_deadline(
            self.shared.connection.emit_signal(
                None::<()>,
                MARKER_PATH,
                MARKER_INTERFACE,
                MARKER_MEMBER,
                &nonce.0,
            ),
            deadline,
        )
        .await
        .is_err()
        {
            self.clear_fence(nonce);
            if let Ok(mut reducer) = self.shared.reducer.lock() {
                reducer.context_acquisition_failed(request);
            }
            if let Some(target) = trace_target.as_deref() {
                trace::record_native_activation(trace::NativeActivationTrace {
                    stage: "marker_emission",
                    outcome: "timeout",
                    target_path: target,
                    request_generation: Some(request.0),
                    nonce: nonce.0,
                    context_path: None,
                    owner_generation: None,
                    revocation: None,
                    profile: None,
                    route: None,
                });
            }
            return Err(AdapterError::Timeout);
        }
        if let Some(target) = trace_target.as_deref() {
            trace::record_native_activation(trace::NativeActivationTrace {
                stage: "marker_emission",
                outcome: "emitted",
                target_path: target,
                request_generation: Some(request.0),
                nonce: nonce.0,
                context_path: None,
                owner_generation: None,
                revocation: None,
                profile: None,
                route: None,
            });
        }
        trace::record_admission_timing("marker_emitted", Some(request.0), nonce.0, Some(deadline));
        Ok(PendingFence { nonce, deadline })
    }

    fn arm_fence(&self, pending: PendingFenceState) -> Result<(), AdapterError> {
        let mut slot = self
            .shared
            .pending
            .lock()
            .map_err(|_| AdapterError::Denied)?;
        // A reply from the previous owner cannot recreate a slot cleared
        // by fail_closed, even when it carries the expected nonce.
        if self.shared.cancelled.load(Ordering::Acquire) {
            return Err(AdapterError::Cancelled);
        }
        if slot.is_some() {
            return Err(AdapterError::Busy);
        }
        if let FenceKind::Acquisition {
            request,
            target_path,
        } = &pending.kind
        {
            let reducer = self
                .shared
                .reducer
                .lock()
                .map_err(|_| AdapterError::Denied)?;
            let current = reducer.request.as_ref().is_some_and(|current| {
                current.generation == *request
                    && current.nonce == pending.nonce
                    && current.lifecycle_revision == reducer.revocation_generation()
                    && match current.target {
                        RequestTarget::Transfer(ticket_id) => {
                            reducer.ticket.as_ref().is_some_and(|ticket| {
                                ticket.id == ticket_id
                                    && matches!(
                                        ticket.status,
                                        TicketStatus::Pending | TicketStatus::Ready
                                    )
                                    && ticket.target_path.as_ref() == Some(target_path)
                            })
                        }
                        RequestTarget::SourceFree => {
                            reducer.source_free.as_ref().is_some_and(|activation| {
                                matches!(
                                    activation.status,
                                    TicketStatus::Pending | TicketStatus::Ready
                                ) && &activation.target_path == target_path
                            })
                        }
                    }
            });
            if !current {
                return Err(AdapterError::Denied);
            }
            *slot = Some(pending);
            drop(reducer);
            return Ok(());
        }
        *slot = Some(pending);
        Ok(())
    }

    fn clear_fence(&self, nonce: BarrierNonce) {
        if let Ok(mut slot) = self.shared.pending.lock() {
            if slot.as_ref().is_some_and(|pending| pending.nonce == nonce) {
                *slot = None;
            }
        }
        self.shared.changed.notify(usize::MAX);
    }

    fn expire_fence(&self, fence: PendingFence) {
        let diagnostics_enabled = trace::diagnostics_enabled_cached();
        let (removed, observed_at_expiry, matching_request) = self
            .shared
            .pending
            .lock()
            .ok()
            .map(|mut slot| {
                let matches = slot.as_ref().is_some_and(|pending| {
                    pending.nonce == fence.nonce && pending.deadline == fence.deadline
                });
                let marker_observed =
                    matches && slot.as_ref().is_some_and(|pending| pending.marker_observed);
                let matching_request = matches
                    .then(|| {
                        slot.as_ref().and_then(|pending| match pending.kind {
                            FenceKind::Acquisition { request, .. } => Some(request),
                            FenceKind::Bridge { .. } => None,
                        })
                    })
                    .flatten();
                // Bridge has no ready-activation consumer after its wait
                // returns an error. Only Acquisition retains observed work.
                let observed_acquisition = marker_observed
                    && matching_request.is_some()
                    && !slot.as_ref().is_some_and(|pending| {
                        self.shared.reducer.lock().is_ok_and(|reducer| {
                            self.kde_bridge_focus_unconfirmed(&reducer, pending)
                        })
                    });
                let removed = if matches && !observed_acquisition {
                    slot.take()
                } else {
                    None
                };
                (removed, marker_observed, matching_request)
            })
            .unwrap_or((None, false, None));
        let removed_request = removed.as_ref().and_then(|pending| match pending.kind {
            FenceKind::Acquisition { request, .. } => Some(request),
            FenceKind::Bridge { .. } => None,
        });
        if let Some(request) = removed_request {
            if let Ok(mut reducer) = self.shared.reducer.lock() {
                reducer.context_acquisition_failed(request);
            }
        }
        self.shared.changed.notify(usize::MAX);
        if diagnostics_enabled && matching_request.is_some() {
            trace::record_admission_timing(
                "fence_expiry",
                matching_request.map(|request| request.0),
                fence.nonce.0,
                Some(fence.deadline),
            );
            let diagnostic = self.shared.reducer.lock().ok().map(|reducer| {
                let reason = if observed_at_expiry {
                    matching_request
                        .map(|generation| {
                            let reason = reducer.compatibility_readiness_reason(generation);
                            if reason == "ready" {
                                "publication_not_completed"
                            } else {
                                reason
                            }
                        })
                        .unwrap_or("request_not_current")
                } else {
                    "marker_not_observed_before_expiry"
                };
                (matching_request, reason, reducer.diagnostic_snapshot())
            });
            if let Some((request, reason, snapshot)) = diagnostic {
                record_admission_diagnostic(
                    "compatibility",
                    if observed_at_expiry {
                        "expiry_post_decision_snapshot"
                    } else {
                        "expiry"
                    },
                    reason,
                    (request, fence.nonce),
                    snapshot,
                    observed_at_expiry,
                    observed_at_expiry,
                );
            }
        }
    }

    fn refresh_acquisition_fence_ready(&self) {
        self.discard_stale_ready_activation();
        // A current predecessor must be installed before its successor can
        // consume this single ready slot. No second queue/owner is needed.
        if self
            .shared
            .ready_activation
            .lock()
            .map_or(true, |ready| ready.is_some())
        {
            return;
        }
        // Keep begin from observing a consumed result with its old pending
        // fence still occupied. This critical section contains no await.
        let Ok(mut slot) = self.shared.pending.lock() else {
            return;
        };
        let Some(pending) = slot.clone() else {
            return;
        };
        let FenceKind::Acquisition {
            request,
            target_path,
        } = pending.kind.clone()
        else {
            return;
        };
        let request_observation = self
            .shared
            .reducer
            .lock()
            .map(|reducer| {
                (
                    reducer
                        .request
                        .as_ref()
                        .is_some_and(|current| current.generation == request),
                    Some(reducer.revocation_generation()),
                )
            })
            .ok();
        let (request_is_current, rejection_revocation) =
            request_observation.unwrap_or((false, None));
        if !request_is_current {
            *slot = None;
            drop(slot);
            trace::record_native_activation(trace::NativeActivationTrace {
                stage: "publication",
                outcome: "refused_not_current",
                target_path: target_path.as_str(),
                request_generation: Some(request.0),
                nonce: pending.nonce.0,
                context_path: None,
                owner_generation: None,
                revocation: rejection_revocation,
                profile: None,
                route: None,
            });
            self.shared.changed.notify(usize::MAX);
            return;
        }
        if !pending.marker_observed {
            return;
        }
        // Global order: pending -> ready -> reducer. Reset and ACK need only
        // ready -> reducer. Publish the witness before Reset can observe its
        // newly consumed owner; never leave owner present with ready absent.
        let Ok(mut ready) = self.shared.ready_activation.lock() else {
            return;
        };
        if ready.is_some() {
            return;
        }
        let promoted = self.shared.reducer.lock().ok().and_then(|mut reducer| {
            if reducer.status() != AdmissionStatus::Ready
                || reducer
                    .request
                    .as_ref()
                    .is_none_or(|current| current.generation != request)
            {
                return None;
            }
            // The input stream may lead the callback queue. Keep the existing
            // deadline and wait for confirmation or revocation before consume.
            if self.kde_bridge_focus_unconfirmed(&reducer, &pending) {
                return None;
            }
            let outcome = reducer
                .consume()
                .map(ActivationOutcome::Transfer)
                .or_else(|| {
                    reducer
                        .consume_source_free_activation()
                        .map(ActivationOutcome::SourceFree)
                })?;
            let owner = match &outcome {
                ActivationOutcome::Transfer(grant) => grant.target_owner.clone(),
                ActivationOutcome::SourceFree(grant) | ActivationOutcome::ResetUnknown(grant) => {
                    grant.target_owner.clone()
                }
            };
            // Classifying a key for this owner must never overtake publication
            // of that same owner's stamp guard (existing reducer->stamps order).
            self.shared.stamps.replace_owner(owner.generation);
            Some((owner, outcome))
        });
        let Some((owner, outcome)) = promoted else {
            return;
        };
        let (activation_generation, completeness, outcome_kind) = match &outcome {
            ActivationOutcome::Transfer(grant) => (
                grant.target_activation.generation.0,
                grant.lineage.completeness,
                "transfer_ready",
            ),
            ActivationOutcome::SourceFree(grant) | ActivationOutcome::ResetUnknown(grant) => (
                grant.target_activation.generation.0,
                grant.lineage.completeness,
                "source_free_ready",
            ),
        };
        let owner_generation = owner.generation.0;
        let revocation = outcome.token().revocation;
        let trace_target = trace::enabled().then(|| target_path.as_str().to_owned());
        *ready = Some(ReadyActivationState {
            fence: PendingFence {
                nonce: pending.nonce,
                deadline: pending.deadline,
            },
            request,
            target_path,
            owner,
            outcome,
        });
        // Completed acquisition lives in ready_activation, not in the
        // in-progress fence slot needed by the next target or bridge.
        if slot.as_ref().is_some_and(|current| {
            current.nonce == pending.nonce && current.deadline == pending.deadline
        }) {
            *slot = None;
        }
        drop(ready);
        drop(slot);
        if let Some(target) = trace_target.as_deref() {
            trace::record_native_activation(trace::NativeActivationTrace {
                stage: "publication",
                outcome: "published",
                target_path: target,
                request_generation: Some(request.0),
                nonce: pending.nonce.0,
                context_path: None,
                owner_generation: Some(owner_generation),
                revocation: Some(revocation),
                profile: None,
                route: Some(outcome_kind),
            });
        }
        trace::record_context_admission(
            "activation_ready",
            "",
            0,
            outcome_kind,
            Some(owner_generation),
            Some(activation_generation),
            Some(word_completeness_trace(completeness)),
        );
        self.shared.changed.notify(usize::MAX);
    }

    #[cfg(test)]
    fn take_ready_activation(
        &self,
        fence: Option<PendingFence>,
        target_path: Option<&EnginePath>,
    ) -> Option<ActivationOutcome> {
        let candidate = self
            .shared
            .ready_activation
            .lock()
            .ok()
            .and_then(|ready| ready.clone())?;
        if fence.is_some_and(|expected| expected != candidate.fence)
            || target_path.is_some_and(|expected| expected != &candidate.target_path)
        {
            return None;
        }
        let outcome_is_current = self.activation_outcome_is_current(&candidate.outcome);
        let mut ready = self.shared.ready_activation.lock().ok()?;
        if ready.as_ref().is_none_or(|current| {
            current.request != candidate.request || current.owner != candidate.owner
        }) {
            return None;
        }
        if !self.ready_literal_callbacks_completed(ready.as_ref()?) {
            return None;
        }
        let taken = ready.take().expect("matching ready activation");
        drop(ready);
        self.clear_fence(taken.fence.nonce);
        self.refresh_acquisition_fence_ready();
        outcome_is_current.then_some(taken.outcome)
    }

    fn take_ready_fence(
        &self,
        fence: PendingFence,
        bridge: bool,
    ) -> Result<Option<AdmissionToken>, AdapterError> {
        let mut slot = self
            .shared
            .pending
            .lock()
            .map_err(|_| AdapterError::Denied)?;
        let pending = slot.as_ref().ok_or(AdapterError::Denied)?;
        if pending.nonce != fence.nonce || pending.deadline != fence.deadline {
            return Err(AdapterError::Denied);
        }
        if Instant::now() > pending.deadline {
            let kind = pending.kind.clone();
            *slot = None;
            drop(slot);
            if bridge {
                self.shared.changed.notify(usize::MAX);
                trace::record_admission_timing(
                    "bridge_expired_at_take",
                    None,
                    fence.nonce.0,
                    Some(fence.deadline),
                );
            }
            if let FenceKind::Acquisition { request, .. } = kind {
                if let Ok(mut reducer) = self.shared.reducer.lock() {
                    reducer.context_acquisition_failed(request);
                }
            }
            return Err(AdapterError::Timeout);
        }
        if !pending.ready || bridge != matches!(pending.kind, FenceKind::Bridge { .. }) {
            return Err(AdapterError::Denied);
        }
        let token = pending.ready_token.clone();
        *slot = None;
        drop(slot);
        if bridge {
            self.shared.changed.notify(usize::MAX);
            trace::record_admission_timing(
                "bridge_taken",
                None,
                fence.nonce.0,
                Some(fence.deadline),
            );
        }
        Ok(token)
    }

    fn bridge_deadline(&self) -> Instant {
        let now = Instant::now();
        now.checked_add(self.shared.bridge_budget).unwrap_or(now)
    }

    fn activation_deadline(&self) -> Instant {
        let now = Instant::now();
        now.checked_add(self.shared.activation_budget)
            .unwrap_or(now)
    }

    fn next_nonce(&self) -> BarrierNonce {
        let nonce = self.shared.next_nonce.fetch_add(1, Ordering::AcqRel);
        BarrierNonce(if nonce == 0 { 1 } else { nonce })
    }

    async fn wait_for_acquisition_completion(
        &self,
        target_path: &EnginePath,
        request: RequestGeneration,
        fence: PendingFence,
    ) -> Result<(), AdapterError> {
        loop {
            // Subscribe before the coherent state check. Publication and ACK
            // use this same event; a notification never extends the deadline.
            let mut changed = Box::pin(self.shared.changed.listen());
            let mut cancellation = Box::pin(self.shared.cancellation.listen());
            if self.shared.cancelled.load(Ordering::Acquire) {
                return Err(AdapterError::Cancelled);
            }
            {
                // Same order as publication: pending -> ready -> reducer.
                // No lock survives the event/timer await below.
                let slot = self
                    .shared
                    .pending
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                let ready = self
                    .shared
                    .ready_activation
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                let reducer = self
                    .shared
                    .reducer
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                if self.shared.cancelled.load(Ordering::Acquire) {
                    return Err(AdapterError::Cancelled);
                }
                if let Some(ready) = ready.as_ref().filter(|ready| ready.fence == fence) {
                    if ready.request != request
                        || &ready.target_path != target_path
                        || &ready.owner.path != target_path
                    {
                        return Err(AdapterError::Denied);
                    }
                    let token = ready.outcome.token();
                    if !token.matches_owner(&ready.owner) || !reducer.revalidate(&token) {
                        return Err(AdapterError::Denied);
                    }
                    // A ready predecessor may coexist with a successor
                    // reducer.request. Its exact current token decides here.
                    // Preserve the existing admitted-ready deadline contract.
                    return Ok(());
                }
                let pending = slot.as_ref().ok_or(AdapterError::Denied)?;
                let FenceKind::Acquisition {
                    request: pending_request,
                    target_path: pending_target,
                } = &pending.kind
                else {
                    return Err(AdapterError::Denied);
                };
                if pending.nonce != fence.nonce
                    || pending.deadline != fence.deadline
                    || *pending_request != request
                    || pending_target != target_path
                    || reducer
                        .request
                        .as_ref()
                        .is_none_or(|current| current.generation != request)
                {
                    return Err(AdapterError::Denied);
                }
                // Acquisition marker_observed is not Bridge ready. If a
                // predecessor occupies ready_activation, wait for its ACK.
            }
            if Instant::now() >= fence.deadline {
                return Err(AdapterError::Timeout);
            }
            let mut timer = Box::pin(async_io::Timer::at(fence.deadline));
            poll_fn(|context| {
                if changed.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Ok(()));
                }
                if cancellation.as_mut().poll(context).is_ready()
                    || self.shared.cancelled.load(Ordering::Acquire)
                {
                    return Poll::Ready(Err(AdapterError::Cancelled));
                }
                if timer.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Err(AdapterError::Timeout));
                }
                Poll::Pending
            })
            .await?;
        }
    }

    async fn wait_for_fence(&self, fence: PendingFence, bridge: bool) -> Result<(), AdapterError> {
        loop {
            let mut changed = Box::pin(self.shared.changed.listen());
            let mut cancellation = Box::pin(self.shared.cancellation.listen());
            if self.shared.cancelled.load(Ordering::Acquire) {
                return Err(AdapterError::Cancelled);
            }
            if !bridge {
                let ready = self
                    .shared
                    .ready_activation
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                if ready.as_ref().is_some_and(|ready| ready.fence == fence) {
                    return Ok(());
                }
            }
            {
                let slot = self
                    .shared
                    .pending
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                let pending = slot.as_ref().ok_or(AdapterError::Denied)?;
                if pending.nonce != fence.nonce
                    || pending.deadline != fence.deadline
                    || bridge != matches!(pending.kind, FenceKind::Bridge { .. })
                {
                    return Err(AdapterError::Denied);
                }
                if pending.ready {
                    return Ok(());
                }
            }
            if Instant::now() >= fence.deadline {
                return Err(AdapterError::Timeout);
            }
            let mut timer = Box::pin(async_io::Timer::at(fence.deadline));
            poll_fn(|context| {
                if changed.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Ok(()));
                }
                if cancellation.as_mut().poll(context).is_ready()
                    || self.shared.cancelled.load(Ordering::Acquire)
                {
                    return Poll::Ready(Err(AdapterError::Cancelled));
                }
                if timer.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Err(AdapterError::Timeout));
                }
                Poll::Pending
            })
            .await?;
        }
    }
}

// One wire-observed press, consumed by the very next key. This has no
// callback authority and never stores text, a grant or a pending literal.
struct SpacePress {
    code: u32,
    owner: OwnerGeneration,
    activation: ActivationGeneration,
    revocation: u64,
    epoch: u64,
    position: Sequence,
    focus: Option<(TicketId, Sequence)>,
}

impl SpacePress {
    fn observe_focus(
        mut self,
        reducer: &ContextAdmissionReducer,
        message: &Message,
        stamp: &IngressStamp,
    ) -> Option<Self> {
        if self.focus.is_some() {
            return None;
        }
        let ticket = reducer.ticket.as_ref()?;
        if ticket.kind != TicketKind::Factory
            || ticket.status != TicketStatus::Pending
            || ticket.source_owner.generation != self.owner
            || ticket.source_activation.generation != self.activation
            || ticket.revocation_at_open != self.revocation
            || ticket.factory_position <= self.position
        {
            return None;
        }
        match stamp.header.member.as_str() {
            "FocusOutId" if ticket.focus_out_position == Some(stamp.position) => Some(self),
            "FocusInId"
                if ticket.target_path.as_ref()?.as_str() == stamp.header.path
                    && ticket
                        .disable_position
                        .is_some_and(|disabled| disabled < stamp.position) =>
            {
                let body = message.body();
                let (context, _) = body.deserialize::<(&str, &str)>().ok()?;
                if ticket.source_activation.context.path.as_str() != context {
                    return None;
                }
                self.focus = Some((ticket.id, stamp.position));
                Some(self)
            }
            _ => None,
        }
    }

    fn matches_release(
        &self,
        reducer: &ContextAdmissionReducer,
        stamps: &CallbackStampStore<Sequence>,
        target: &EnginePath,
        position: Sequence,
        key: Option<(u32, u32, u32)>,
    ) -> bool {
        let Some((crate::protocol::KEY_SPACE, code, state)) = key else {
            return false;
        };
        let Some((ticket_id, focus)) = self.focus else {
            return false;
        };
        code == self.code
            && crate::protocol::is_text_inert_legacy_release(crate::protocol::KEY_SPACE, state)
            && !crate::protocol::has_input_modifier(state)
            && focus < position
            && reducer.request.is_none()
            && reducer.revocation_generation() == self.revocation
            && reducer.unsettled.is_empty()
            && reducer.latest_tail_epoch > self.epoch
            && reducer.ticket.as_ref().is_some_and(|ticket| {
                ticket.id == ticket_id
                    && ticket.status == TicketStatus::Pending
                    && reducer.owner() == Some(&ticket.source_owner)
                    && reducer.activation() == Some(&ticket.source_activation)
                    && ticket.target_path.as_ref() == Some(target)
            })
            && stamps.is_current_focus(target.as_str(), &focus)
    }
}

pub(crate) struct ContextAdmissionObserver {
    space_press: Option<SpacePress>,
    shared: Arc<AdapterState>,
    adjacent_factories: Option<kde_native_activation::AdjacentFactories>,
    startup_prefix: std::collections::VecDeque<Message>,
    streams: Option<JoinedMessages>,
}

impl ContextAdmissionObserver {
    fn refresh_acquisition_fence_ready(&self) {
        ContextAdmissionAdapter {
            shared: Arc::clone(&self.shared),
        }
        .refresh_acquisition_fence_ready();
    }

    pub(crate) async fn process_next(&mut self) -> Result<bool, AdapterError> {
        let mut cancellation = Box::pin(self.shared.cancellation.listen());
        if self.shared.cancelled.load(Ordering::Acquire) {
            self.fail_closed();
            return Err(AdapterError::Cancelled);
        }
        if let Some(message) = self.startup_prefix.pop_front() {
            self.process_message(message)?;
            return Ok(true);
        }
        let shared = Arc::clone(&self.shared);
        let message = {
            let streams = self.streams.as_mut().ok_or(AdapterError::Cancelled)?;
            let mut next_message = Box::pin(next_ordered_message(streams.as_mut()));
            poll_fn(|context| {
                if let Poll::Ready(message) = next_message.as_mut().poll(context) {
                    return Poll::Ready(Ok(message));
                }
                if cancellation.as_mut().poll(context).is_ready()
                    || shared.cancelled.load(Ordering::Acquire)
                {
                    return Poll::Ready(Err(AdapterError::Cancelled));
                }
                Poll::Pending
            })
            .await?
        };
        let Some(message) = message else {
            self.fail_closed();
            return Ok(false);
        };
        let message = message?;
        self.process_message(message)?;
        Ok(true)
    }

    pub(crate) async fn run(mut self) -> Result<(), AdapterError> {
        while self.process_next().await? {}
        Ok(())
    }

    fn process_message(&mut self, message: Message) -> Result<(), AdapterError> {
        let header = message.header();
        let member = header.member().map(|member| member.as_str()).unwrap_or("");
        let interface = header
            .interface()
            .map(|interface| interface.as_str())
            .unwrap_or("");
        let path = header.path().map(|path| path.as_str()).unwrap_or("");
        let key = HeaderKey::from_zbus_header(self.shared.connection_generation, &header)
            .ok_or(AdapterError::Denied)?;

        let previous_factory = self
            .adjacent_factories
            .as_mut()
            .and_then(|pair| pair.take_previous(&key));
        if header.message_type() == Type::MethodCall
            && ((interface == FACTORY_INTERFACE && member == "CreateEngine")
                || (interface == ENGINE_INTERFACE && ENGINE_CALLBACK_MEMBERS.contains(&member))
                || (interface == PROPERTIES_INTERFACE
                    && member == "Set"
                    && path.starts_with(ENGINE_PATH_PREFIX)))
        {
            if !self
                .shared
                .bindings
                .accepts(HeaderRole::EngineCallback, &key)
            {
                self.fail_closed();
                return Err(AdapterError::Denied);
            }
            let mut stamp = IngressStamp::from_message(self.shared.connection_generation, &message)
                .ok_or(AdapterError::Denied)?;
            stamp.disposition = match self.apply_ingress(
                &message,
                interface,
                member,
                path,
                &stamp,
                previous_factory,
            ) {
                Ok(disposition) => disposition,
                Err(error) => {
                    if trace::enabled() {
                        trace::record_context_admission(
                            "observer_ingress_refused",
                            member,
                            stamp.header.serial,
                            "denied",
                            None,
                            None,
                            None,
                        );
                    }
                    self.fail_closed();
                    return Err(error);
                }
            };
            if previous_factory.is_none() && interface == FACTORY_INTERFACE {
                if let Some(pair) = self.adjacent_factories.as_mut() {
                    pair.remember(
                        &stamp.header,
                        &stamp.disposition,
                        Instant::now() + self.shared.activation_budget,
                    );
                }
            }
            if trace::enabled() {
                let (disposition, owner_generation) =
                    context_admission_trace_disposition(&stamp.disposition);
                trace::record_context_admission(
                    "observer_ingress",
                    member,
                    stamp.header.serial,
                    disposition,
                    owner_generation,
                    ContextAdmissionAdapter {
                        shared: Arc::clone(&self.shared),
                    }
                    .current_activation_generation(),
                    None,
                );
            }
            self.refresh_acquisition_fence_ready();
            // Native pending-literal stamps were already published while the
            // reducer lock prevented Ready from overtaking their provenance.
            if !matches!(stamp.disposition, IngressDisposition::PendingLiteral(_))
                && !matches!(member, "FocusIn" | "FocusInId" | "FocusOut" | "FocusOutId")
                && !self.shared.stamps.publish(stamp)
            {
                self.fail_closed();
                return Err(AdapterError::Denied);
            }
            return Ok(());
        }

        if header.message_type() == Type::Signal
            && interface == IBUS_INTERFACE
            && member == "GlobalEngineChanged"
            && path == IBUS_PATH
        {
            if !self
                .shared
                .bindings
                .accepts(HeaderRole::IbusLifecycle, &key)
            {
                self.fail_closed();
                return Err(AdapterError::Denied);
            }
            let name = message
                .body()
                .deserialize::<String>()
                .map_err(|_| AdapterError::Denied)?;
            let profile = classify_profile(&self.shared.lay_profiles, &name)?;
            let revoked = if let Ok(mut reducer) = self.shared.reducer.lock() {
                let before = reducer.revocation_generation();
                let ticket = reducer.ticket.as_ref();
                let ticket_pending =
                    ticket.is_some_and(|ticket| ticket.status == TicketStatus::Pending);
                let profile_matches_ticket = ticket.is_some_and(|ticket| {
                    matches!(&profile, GlobalProfile::Lay(actual) if actual == &ticket.expected_target_profile)
                });
                reducer.global_engine_changed(profile);
                let revoked = reducer.revocation_generation() != before;
                trace::record(format!(
                    r#"{{"kind":"ibus_context_admission","stage":"global_engine_changed","serial":{},"profile":"{}","ticket_pending":{},"profile_matches_ticket":{},"revoked":{}}}"#,
                    key.serial,
                    if name == "lay-ime-ru" {
                        "ru"
                    } else if name == "lay-ime-us" {
                        "us"
                    } else {
                        "other"
                    },
                    ticket_pending,
                    profile_matches_ticket,
                    revoked,
                ));
                revoked
            } else {
                true
            };
            if revoked {
                self.shared.stamps.revoke();
            }
            self.refresh_acquisition_fence_ready();
            self.shared.changed.notify(usize::MAX);
            return Ok(());
        }

        if header.message_type() == Type::Signal
            && interface == MARKER_INTERFACE
            && member == MARKER_MEMBER
            && path == MARKER_PATH
        {
            if !self
                .shared
                .bindings
                .accepts(HeaderRole::PrivateMarker, &key)
            {
                return Ok(());
            }
            let nonce = BarrierNonce(
                message
                    .body()
                    .deserialize::<u64>()
                    .map_err(|_| AdapterError::Denied)?,
            );
            return self.process_marker(nonce, message.recv_position());
        }

        if header.message_type() == Type::Signal
            && interface == DBUS_INTERFACE
            && member == "NameOwnerChanged"
            && path == DBUS_PATH
        {
            if !self
                .shared
                .bindings
                .accepts(HeaderRole::EngineCallback, &key)
            {
                self.fail_closed();
                return Err(AdapterError::Denied);
            }
            let (name, old_owner, new_owner) = message
                .body()
                .deserialize::<(String, String, String)>()
                .map_err(|_| AdapterError::Denied)?;
            if name == IBUS_NAME
                && old_owner == self.shared.bindings.ibus_owner
                && new_owner != old_owner
            {
                self.fail_closed();
            }
        }
        Ok(())
    }

    /// Advances only bounded admission metadata in bus receive order. Engine
    /// handlers later correlate this disposition and settle effects; they do
    /// not recreate ingress order from their execution order.
    fn apply_ingress(
        &mut self,
        message: &Message,
        interface: &str,
        member: &str,
        path: &str,
        stamp: &IngressStamp,
        previous_factory: Option<TicketId>,
    ) -> Result<IngressDisposition, AdapterError> {
        if interface == PROPERTIES_INTERFACE && member == "Set" {
            let body = message.body();
            let (target_interface, property, value) = body
                .deserialize::<(String, String, Value<'_>)>()
                .map_err(|_| AdapterError::Denied)?;
            if target_interface != ENGINE_INTERFACE || property != "ContentType" {
                return Err(AdapterError::Denied);
            }
            let value = <(u32, u32)>::try_from(value).map_err(|_| AdapterError::Denied)?;
            let target = EnginePath::new(path).ok_or(AdapterError::Denied)?;
            let unchanged = self
                .shared
                .reducer
                .lock()
                .map_err(|_| AdapterError::Denied)?
                .unchanged_content_type_token(&target, value);
            if let Some(token) = unchanged {
                return Ok(IngressDisposition::UnchangedContentType { token, value });
            }
            return self.apply_word_reset(path, false);
        }
        if interface == ENGINE_INTERFACE && member == "Reset" {
            message
                .body()
                .deserialize::<()>()
                .map_err(|_| AdapterError::Denied)?;
            return self.apply_word_reset(path, true);
        }
        let mut reducer = self
            .shared
            .reducer
            .lock()
            .map_err(|_| AdapterError::Denied)?;

        if interface == FACTORY_INTERFACE && member == "CreateEngine" {
            let requested = message
                .body()
                .deserialize::<String>()
                .map_err(|_| AdapterError::Denied)?;
            let GlobalProfile::Lay(expected_profile) =
                classify_profile(&self.shared.lay_profiles, &requested)?
            else {
                reducer.malformed_or_unobserved_lifecycle();
                return Ok(IngressDisposition::Passive);
            };
            let diagnostic = trace::enabled().then(|| {
                let state = match (
                    reducer.ticket.as_ref().map(|ticket| ticket.status),
                    reducer
                        .source_free_factory
                        .as_ref()
                        .map(|reservation| reservation.status),
                    reducer
                        .source_free
                        .as_ref()
                        .map(|activation| activation.status),
                ) {
                    (Some(TicketStatus::Pending), _, _) => "transfer_pending",
                    (Some(TicketStatus::Ready), _, _) => "transfer_ready",
                    (Some(TicketStatus::Revoked), _, _) => "transfer_revoked",
                    (_, Some(TicketStatus::Pending), _) => "source_free_factory_pending",
                    (_, Some(TicketStatus::Ready), _) => "source_free_factory_ready",
                    (_, Some(TicketStatus::Revoked), _) => "source_free_factory_revoked",
                    (_, _, Some(TicketStatus::Pending)) => "source_free_pending",
                    (_, _, Some(TicketStatus::Ready)) => "source_free_ready",
                    _ => "no_live_acquisition",
                };
                (
                    state,
                    reducer.owner().map(|owner| owner.generation.0),
                    reducer
                        .activation()
                        .map(|activation| activation.generation.0),
                )
            });
            if let Some(previous) = previous_factory {
                reducer.retire_idle_factory(previous, &expected_profile, &stamp.position);
            }
            let ticket = reducer.open_factory_request(expected_profile.clone(), stamp.position);
            drop(reducer);
            if let Some((state, owner, activation)) = diagnostic {
                trace::record_context_admission(
                    "factory_acquisition_state",
                    member,
                    stamp.header.serial,
                    state,
                    owner,
                    activation,
                    None,
                );
            }
            let Some(ticket) = ticket else {
                // A reducer-declined factory transition is lifecycle state, not
                // observer transport loss; Passive cannot authorize its callback.
                return Ok(IngressDisposition::Passive);
            };
            return Ok(IngressDisposition::Factory {
                ticket,
                expected_profile,
            });
        }

        let path_owner = reducer
            .owner()
            .filter(|owner| owner.path.as_str() == path)
            .cloned();

        if interface != ENGINE_INTERFACE {
            return Ok(IngressDisposition::Passive);
        }

        if matches!(member, "FocusIn" | "FocusInId" | "FocusOut" | "FocusOutId") {
            let disposition = (|| -> Result<IngressDisposition, AdapterError> {
                if matches!(member, "FocusIn" | "FocusInId") {
                    return Ok(IngressDisposition::Passive);
                }
                let Some(owner) = path_owner else {
                    let target = EnginePath::new(path).ok_or(AdapterError::Denied)?;
                    let pending_target = reducer.request.as_ref().and_then(|request| match request
                        .target
                    {
                        RequestTarget::Transfer(_) => reducer.pending_transfer_target(),
                        RequestTarget::SourceFree => reducer
                            .source_free
                            .as_ref()
                            .map(|activation| activation.target_path.clone()),
                    });
                    if pending_target.as_ref() == Some(&target) {
                        reducer.malformed_or_unobserved_lifecycle();
                    }
                    return Ok(IngressDisposition::StaleContext);
                };
                if member == "FocusOutId" {
                    let context_path = message
                        .body()
                        .deserialize::<String>()
                        .map_err(|_| AdapterError::Denied)?;
                    if reducer
                        .activation()
                        .is_none_or(|activation| activation.context.path.as_str() != context_path)
                    {
                        return Ok(IngressDisposition::StaleContext);
                    }
                }
                match reducer.focus_out(&owner, stamp.position) {
                    Some(ticket) => Ok(IngressDisposition::FocusOut { owner, ticket }),
                    None => {
                        // A repeated/revoked handoff is a context refusal, not
                        // a broken metadata connection. Keep observing future
                        // focus while granting no transfer of the old word.
                        reducer.malformed_or_unobserved_lifecycle();
                        Ok(IngressDisposition::Revocation { owner })
                    }
                }
            })()?;
            // Publish focus provenance under the same reducer lock used by
            // request creation. Reuse the bounded stamp store; no second
            // lifecycle owner, cache, generation or queue is introduced.
            self.space_press = self
                .space_press
                .take()
                .and_then(|press| press.observe_focus(&reducer, message, stamp));
            let mut focus_stamp = stamp.clone();
            focus_stamp.disposition = disposition.clone();
            if !self.shared.stamps.publish(focus_stamp) {
                return Err(AdapterError::Denied);
            }
            return Ok(disposition);
        }

        match member {
            "ProcessKeyEvent" | "ProcessKeyEventAtomicV1" => {
                let previous_press = self.space_press.take();
                let legacy_key = if member == "ProcessKeyEvent" {
                    match message.body().deserialize::<(u32, u32, u32)>() {
                        Ok(key) => Some(key),
                        Err(_) => {
                            reducer.malformed_or_unobserved_lifecycle();
                            return Err(AdapterError::Denied);
                        }
                    }
                } else {
                    None
                };
                if legacy_key.is_some_and(|key| {
                    if crate::protocol::is_key_press(key.2) {
                        self.shared.stamps.take_completed_press(&stamp.header, key)
                    } else {
                        crate::protocol::is_text_inert_legacy_release(key.0, key.2)
                            && self
                                .shared
                                .stamps
                                .take_completed_release(&stamp.header, key)
                                .is_some()
                    }
                }) {
                    // Only a proved completed callback can avoid a new pending
                    // mutation. Observer-first keys keep the old fence.
                    return Ok(IngressDisposition::Passive);
                }
                let word_effect = if legacy_key
                    .is_some_and(|(keyval, _, _)| crate::protocol::is_shift_key(keyval))
                {
                    KeyWordEffect::LegacyShiftObservation
                } else {
                    KeyWordEffect::PossibleMutation
                };
                let target = EnginePath::new(path).ok_or(AdapterError::Denied)?;
                if legacy_key.is_some() && word_effect == KeyWordEffect::PossibleMutation {
                    let receipt = reducer.request.as_ref().and_then(|request| {
                        if request.lifecycle_revision != reducer.revocation_generation()
                            || (request.origin == ReceiptOrigin::Native
                                && request.native_context_hint.is_none())
                        {
                            return None;
                        }
                        let revocation = match request.target {
                            RequestTarget::SourceFree => {
                                let source = reducer.source_free.as_ref()?;
                                if source.target_path != target
                                    || source.status != TicketStatus::Pending
                                    || stamp.position <= source.focus_position
                                {
                                    return None;
                                }
                                request.lifecycle_revision
                            }
                            RequestTarget::Transfer(ticket_id) => {
                                let ticket = reducer.ticket.as_ref()?;
                                if ticket.id != ticket_id
                                    || ticket.status != TicketStatus::Pending
                                    || ticket.target_path.as_ref() != Some(&target)
                                    || ticket
                                        .target_focus_position
                                        .as_ref()
                                        .is_none_or(|focus| stamp.position <= *focus)
                                {
                                    return None;
                                }
                                // A different-context reply is the only canonical
                                // transition retaining this request/nonce while
                                // advancing its lifecycle. Accept only that exact
                                // future SourceFree grant, never a transfer grant.
                                next_generation(request.lifecycle_revision)
                            }
                        };
                        Some(PendingLiteralInputReceipt {
                            request: request.generation,
                            nonce: request.nonce,
                            revocation,
                            target_path: target.clone(),
                            context: request.native_context_hint.clone(),
                            origin: request.origin,
                        })
                    });
                    if let Some(receipt) = receipt {
                        // The source handled the delimiter. A plain Space up
                        // on the pending native target only retires the press.
                        // Keep its ordered callback without losing the seal.
                        let native_space_release = receipt.origin == ReceiptOrigin::Native
                            && legacy_key.is_some_and(|(keyval, _, state)| {
                                keyval == crate::protocol::KEY_SPACE
                                    && crate::protocol::is_text_inert_legacy_release(keyval, state)
                                    && !crate::protocol::has_input_modifier(state)
                            });
                        if !native_space_release
                            && reducer.request.as_ref().is_some_and(|request| {
                                matches!(request.target, RequestTarget::Transfer(_))
                            })
                        {
                            let _ = reducer.target_input_before_admission(&target);
                        }
                        let disposition = IngressDisposition::PendingLiteral(receipt);
                        let mut literal_stamp = stamp.clone();
                        literal_stamp.disposition = disposition.clone();
                        // Target focus wins over a retained source owner even
                        // when IBus reuses the same engine path for both fields.
                        // Same reducer->stamps lock order as Ready publication.
                        if !self.shared.stamps.publish(literal_stamp) {
                            return Err(AdapterError::Denied);
                        }
                        return Ok(disposition);
                    }
                }
                if let Some(owner) = path_owner {
                    if reducer.observe_key_start(&owner, stamp.header.clone(), word_effect) {
                        if let Some((crate::protocol::KEY_SPACE, code, state)) = legacy_key {
                            if code != 0
                                && crate::protocol::is_key_press(state)
                                && !crate::protocol::has_input_modifier(state)
                                && reducer.unsettled.len() == 1
                            {
                                self.space_press =
                                    reducer.activation().map(|activation| SpacePress {
                                        code,
                                        owner: owner.generation,
                                        activation: activation.generation,
                                        revocation: reducer.revocation_generation(),
                                        epoch: reducer.latest_tail_epoch,
                                        position: stamp.position,
                                        focus: None,
                                    });
                            }
                        }
                        let blur_shortcut_release = reducer.ticket.as_ref().and_then(|ticket| {
                            (ticket.kind == TicketKind::Reflexive
                                && matches!(
                                    ticket.status,
                                    TicketStatus::Pending | TicketStatus::Revoked
                                )
                                && ticket.source_owner == owner
                                && ticket.source_seal.is_none()
                                && ticket
                                    .focus_out_position
                                    .is_some_and(|pos| pos < stamp.position)
                                && reducer.lineage.observed_suffix_chars == 0)
                                .then_some(legacy_key)
                                .flatten()
                                .and_then(blur_release)
                        });
                        Ok(IngressDisposition::Key {
                            owner,
                            revocation: reducer.revocation_generation(),
                            blur_shortcut_release,
                        })
                    } else {
                        Err(AdapterError::Denied)
                    }
                } else {
                    let pending_target = reducer.ticket.as_ref().is_some_and(|ticket| {
                        matches!(ticket.status, TicketStatus::Pending | TicketStatus::Ready)
                            && ticket.target_path.as_ref() == Some(&target)
                    });
                    // Shift still runs literally without target authority.
                    // Its observation cannot invalidate the sealed word that
                    // the existing native activation is about to transfer.
                    if pending_target && word_effect == KeyWordEffect::PossibleMutation {
                        // The observer can see Space up before the source's
                        // FocusOutId handler seals the word. Keep it passive.
                        let paired = previous_press.is_some_and(|press| {
                            press.matches_release(
                                &reducer,
                                &self.shared.stamps,
                                &target,
                                stamp.position,
                                legacy_key,
                            )
                        });
                        if paired {
                            drop(reducer);
                            if trace::enabled() {
                                trace::record_context_admission(
                                    "paired_space_release",
                                    member,
                                    stamp.header.serial,
                                    "passive",
                                    None,
                                    None,
                                    None,
                                );
                            }
                            return Ok(IngressDisposition::Passive);
                        }
                        let _ = reducer.target_input_before_admission(&target);
                    }
                    Ok(
                        if pending_target && word_effect == KeyWordEffect::LegacyShiftObservation {
                            IngressDisposition::PassiveShift
                        } else if word_effect == KeyWordEffect::LegacyShiftObservation
                            && legacy_key.and_then(blur_release) == Some(BlurRelease::Modifier)
                            && reducer.source_free.as_ref().is_some_and(|source| {
                                source.status == TicketStatus::Pending
                                    && source.target_path == target
                                    && reducer.request.as_ref().is_some_and(|request| {
                                        request.origin == ReceiptOrigin::Native
                                            && matches!(request.target, RequestTarget::SourceFree)
                                            && request.lifecycle_revision
                                                == reducer.revocation_generation()
                                    })
                                    && self
                                        .shared
                                        .stamps
                                        .shortcut_after_focus(path, &source.focus_position)
                            })
                        {
                            IngressDisposition::RefocusShiftRelease
                        } else {
                            IngressDisposition::Passive
                        },
                    )
                }
            }
            "Disable" => {
                let Some(owner) = path_owner else {
                    return Ok(IngressDisposition::StaleContext);
                };
                if !reducer.disable(&owner, stamp.position) {
                    reducer.malformed_or_unobserved_lifecycle();
                    return Ok(IngressDisposition::Revocation { owner });
                }
                Ok(IngressDisposition::Disable { owner })
            }
            _ => Ok(IngressDisposition::Passive),
        }
    }

    fn apply_word_reset(
        &self,
        path: &str,
        authenticated_reset: bool,
    ) -> Result<IngressDisposition, AdapterError> {
        // Keep the same uninstalled witness, not a remembered current owner.
        // Other revocations cannot enter this authenticated Reset/Set route.
        let mut ready = self
            .shared
            .ready_activation
            .lock()
            .map_err(|_| AdapterError::Denied)?;
        let mut reducer = self
            .shared
            .reducer
            .lock()
            .map_err(|_| AdapterError::Denied)?;
        let target = EnginePath::new(path).ok_or(AdapterError::Denied)?;
        let pending_source_owner = (reducer.pending_transfer_target().as_ref() == Some(&target))
            .then(|| reducer.owner().cloned())
            .flatten();
        if let Some(source_owner) = pending_source_owner {
            if reducer.discard_pending_target_word(&target) {
                return Ok(IngressDisposition::Revocation {
                    owner: source_owner,
                });
            }
        }
        let Some(owner) = reducer
            .owner()
            .filter(|owner| owner.path.as_str() == path)
            .cloned()
        else {
            return Ok(IngressDisposition::StaleContext);
        };
        let retained = ready
            .as_ref()
            .filter(|current| {
                current.owner == owner
                    && current.target_path == owner.path
                    && reducer.lifecycle_is_settled()
                    && matches!(reducer.profile, GlobalProfile::Lay(_))
                    && reducer.revalidate(&current.outcome.token())
            })
            .map(|current| match &current.outcome {
                ActivationOutcome::Transfer(grant) => {
                    (grant.target_activation.clone(), grant.receipt_origin)
                }
                ActivationOutcome::SourceFree(grant) | ActivationOutcome::ResetUnknown(grant) => {
                    (grant.target_activation.clone(), grant.receipt_origin)
                }
            });
        if authenticated_reset {
            reducer.observed_word_reset();
        } else {
            reducer.malformed_or_unobserved_lifecycle();
        }
        if let (Some((activation, origin)), Some(current)) = (retained, ready.as_mut()) {
            current.outcome = ActivationOutcome::ResetUnknown(ActivationGrant {
                revocation: reducer.revocation,
                target_owner: owner.clone(),
                target_activation: activation,
                lineage: reducer.lineage,
                tail_epoch: reducer.latest_tail_epoch,
                frame_generation: FrameGeneration(reducer.take_frame_generation()),
                receipt_origin: origin,
            });
        }
        Ok(IngressDisposition::Revocation { owner })
    }

    fn process_marker(&self, nonce: BarrierNonce, position: Sequence) -> Result<(), AdapterError> {
        trace::record_admission_timing("marker_ingress", None, nonce.0, None);
        let diagnostics_enabled = trace::diagnostics_enabled_cached();
        let pending = self
            .shared
            .pending
            .lock()
            .map_err(|_| AdapterError::Denied)?
            .clone();
        let Some(pending) = pending else {
            return Ok(());
        };
        if pending.nonce != nonce {
            return Ok(());
        }
        if Instant::now() > pending.deadline {
            let request = match pending.kind {
                FenceKind::Acquisition { request, .. } => Some(request),
                FenceKind::Bridge { .. } => None,
            };
            if let FenceKind::Acquisition { request, .. } = pending.kind {
                if let Ok(mut reducer) = self.shared.reducer.lock() {
                    reducer.context_acquisition_failed(request);
                }
            }
            self.clear_pending(nonce);
            if diagnostics_enabled {
                if let Ok(reducer) = self.shared.reducer.lock() {
                    let snapshot = reducer.diagnostic_snapshot();
                    drop(reducer);
                    record_admission_diagnostic(
                        if request.is_some() {
                            "compatibility"
                        } else {
                            "bridge"
                        },
                        "marker",
                        "deadline_exceeded_before_observation",
                        (request, nonce),
                        snapshot,
                        false,
                        false,
                    );
                }
            }
            return Ok(());
        }
        let bridge = matches!(&pending.kind, FenceKind::Bridge { .. });
        let mut bridge_diagnostic = None;
        let ready_token = match pending.kind {
            FenceKind::Acquisition { request, .. } => {
                let decision = self.shared.reducer.lock().ok().map(|mut reducer| {
                    let _ = reducer.marker(request, nonce, position);
                    let accepted = reducer.request.as_ref().is_some_and(|current| {
                        current.generation == request
                            && current.nonce == nonce
                            && current.marker_position.as_ref() == Some(&position)
                    });
                    let diagnostic = diagnostics_enabled.then(|| {
                        (
                            reducer.compatibility_readiness_reason(request),
                            reducer.diagnostic_snapshot(),
                        )
                    });
                    (accepted, diagnostic)
                });
                let Some((marker_accepted, diagnostic)) = decision else {
                    return Ok(());
                };
                if !marker_accepted {
                    return Ok(());
                }
                if let Ok(mut slot) = self.shared.pending.lock() {
                    if let Some(current) = slot.as_mut().filter(|current| {
                        current.nonce == nonce && current.deadline == pending.deadline
                    }) {
                        current.marker_observed = true;
                    }
                }
                self.refresh_acquisition_fence_ready();
                if let Some((reason, snapshot)) = diagnostic {
                    if reason != "ready" {
                        let post_fence_present = self.shared.pending.lock().is_ok_and(|slot| {
                            slot.as_ref().is_some_and(|current| current.nonce == nonce)
                        });
                        record_admission_diagnostic(
                            "compatibility",
                            "marker",
                            reason,
                            (Some(request), nonce),
                            snapshot,
                            post_fence_present,
                            true,
                        );
                    }
                }
                return Ok(());
            }
            FenceKind::Bridge { ping_position } => {
                if position <= ping_position {
                    self.fail_closed();
                    return Err(AdapterError::Denied);
                }
                let decision = self.shared.reducer.lock().ok().map(|reducer| {
                    let token = reducer.bridge_admission_token();
                    let diagnostic = (diagnostics_enabled && token.is_none()).then(|| {
                        (
                            reducer.bridge_readiness_reason(),
                            reducer.diagnostic_snapshot(),
                        )
                    });
                    (token, diagnostic)
                });
                match decision {
                    Some((token, diagnostic)) => {
                        bridge_diagnostic = diagnostic;
                        token
                    }
                    None => None,
                }
            }
        };
        let mut slot = self
            .shared
            .pending
            .lock()
            .map_err(|_| AdapterError::Denied)?;
        let marker_ready = if let Some(current) = slot
            .as_mut()
            .filter(|current| current.nonce == nonce && current.deadline == pending.deadline)
        {
            current.ready = true;
            current.ready_token = ready_token;
            current.marker_observed = true;
            true
        } else {
            false
        };
        drop(slot);
        self.shared.changed.notify(usize::MAX);
        if bridge && marker_ready {
            trace::record_admission_timing(
                "bridge_marker_ready",
                None,
                nonce.0,
                Some(pending.deadline),
            );
        }
        if let Some((reason, snapshot)) = bridge_diagnostic {
            record_admission_diagnostic(
                "bridge",
                "marker",
                reason,
                (None, nonce),
                snapshot,
                true,
                true,
            );
        }
        Ok(())
    }

    fn clear_pending(&self, nonce: BarrierNonce) {
        if let Ok(mut pending) = self.shared.pending.lock() {
            if pending
                .as_ref()
                .is_some_and(|pending| pending.nonce == nonce)
            {
                *pending = None;
            }
        }
        self.shared.changed.notify(usize::MAX);
    }

    fn fail_closed(&self) {
        if !self.shared.cancelled.swap(true, Ordering::AcqRel) {
            self.shared.stamps.terminate_observer();
            if let Ok(mut reducer) = self.shared.reducer.lock() {
                reducer.owner_loss_or_disconnect();
            }
            if let Ok(mut pending) = self.shared.pending.lock() {
                *pending = None;
            }
            if let Ok(mut ready) = self.shared.ready_activation.lock() {
                *ready = None;
            }
            self.shared.cancellation.notify(usize::MAX);
            self.shared.changed.notify(usize::MAX);
        }
    }
}

impl Drop for ContextAdmissionObserver {
    fn drop(&mut self) {
        self.streams.take();
        self.fail_closed();
    }
}

fn signal_rule(interface: &'static str, member: &'static str) -> zbus::Result<MatchRule<'static>> {
    MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(interface)
        .member(member)
        .build()
}

fn method_rule(interface: &'static str, member: &'static str) -> zbus::Result<MatchRule<'static>> {
    MatchRule::builder()
        .msg_type(Type::MethodCall)
        .interface(interface)
        .member(member)
        .build()
}

fn owner_loss_rule() -> zbus::Result<MatchRule<'static>> {
    MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(DBUS_INTERFACE)
        .member("NameOwnerChanged")
        .arg(0, IBUS_NAME)
        .build()
}

async fn get_name_owner(connection: &Connection, name: &str) -> Result<String, AdapterError> {
    let reply = connection
        .call_method(
            Some(DBUS_NAME),
            DBUS_PATH,
            Some(DBUS_INTERFACE),
            "GetNameOwner",
            &name,
        )
        .await?;
    reply
        .body()
        .deserialize::<String>()
        .map_err(|_| AdapterError::InvalidBootstrap("GetNameOwner was not string"))
}

fn classify_profile(
    lay_profiles: &[EngineProfile],
    name: &str,
) -> Result<GlobalProfile, AdapterError> {
    let profile = EngineProfile::new(name).ok_or(AdapterError::Denied)?;
    if lay_profiles.contains(&profile) {
        Ok(GlobalProfile::Lay(profile))
    } else {
        Ok(GlobalProfile::Foreign(profile))
    }
}

async fn before_deadline<F, T>(future: F, deadline: Instant) -> Result<T, AdapterError>
where
    F: Future<Output = zbus::Result<T>>,
{
    let mut operation = Box::pin(future);
    let mut timer = Box::pin(async move {
        let _ = async_io::Timer::at(deadline).await;
    });
    poll_fn(|context| {
        if let Poll::Ready(result) = operation.as_mut().poll(context) {
            return Poll::Ready(result.map_err(AdapterError::Bus));
        }
        if timer.as_mut().poll(context).is_ready() {
            return Poll::Ready(Err(AdapterError::Timeout));
        }
        Poll::Pending
    })
    .await
}

#[cfg(test)]
#[path = "adapter/tests.rs"]
pub(crate) mod tests;
