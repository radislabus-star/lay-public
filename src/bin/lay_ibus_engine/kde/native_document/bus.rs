use super::pair::{ExecutorSelection, EXECUTOR_SELECTION_ECHO};
use super::{
    checked_snapshot, FocusedWindow, NativeFieldIdentity, NativeResult, NativeSnapshot,
    SurroundingTextSnapshot, MAX_APPLICATIONS, MAX_DOCUMENT_CHARS,
};
use crate::managed::ManualEntry;
use std::sync::{Mutex, OnceLock};
use zbus::{Connection, Message};
use zbus::{OwnedObjectPath, OwnedVariant as OwnedValue};

#[path = "bus/chrome_search.rs"]
mod chrome_search;
#[path = "bus/empty_layout.rs"]
mod empty_layout;
#[path = "../../gnome/empty_layout/accessibility.rs"]
pub(super) mod gnome_empty;
#[path = "bus/gtk_hint.rs"]
mod gtk_hint;

#[cfg(test)]
#[path = "bus/tests.rs"]
mod tests;

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const TEXT: &str = "org.a11y.atspi.Text";
const REGISTRY: &str = "org.a11y.atspi.Registry";
type AccessibleRef = (String, OwnedObjectPath);

#[derive(Default)]
struct NativeBusCache {
    // Transport only. Each read still discovers the current application/field
    // and each binding retains its own admission, focus, lease and epoch.
    connection: Mutex<Option<(String, Connection)>>,
}

impl NativeBusCache {
    async fn connect<F, Fut>(&self, address: &str, open: F) -> NativeResult<Connection>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = NativeResult<Connection>>,
    {
        {
            let cache = self.connection.lock().map_err(|_| "native_bus_cache")?;
            if let Some((current, connection)) = cache.as_ref() {
                if current == address {
                    return Ok(connection.clone());
                }
            }
        }
        // Never hold a blocking mutex across I/O. Concurrent misses may build
        // a temporary connection, but publish and return only one winner.
        let connection = open().await?;
        let mut cache = self.connection.lock().map_err(|_| "native_bus_cache")?;
        if let Some((current, retained)) = cache.as_ref() {
            if current == address {
                return Ok(retained.clone());
            }
        }
        *cache = Some((address.to_owned(), connection.clone()));
        Ok(connection)
    }

    // Connection::server_guid borrows a field of the connection's shared
    // allocation. Compare that field's address, never its value. Reopening
    // the same bus can yield the same GUID on a different connection.
    fn forget(&self, failed: &Connection) {
        if let Ok(mut cache) = self.connection.lock() {
            if cache.as_ref().is_some_and(|(_, current)| {
                std::ptr::eq(current.server_guid(), failed.server_guid())
            }) {
                *cache = None;
            }
        }
    }
}

fn native_bus_cache() -> &'static NativeBusCache {
    static CACHE: OnceLock<NativeBusCache> = OnceLock::new();
    CACHE.get_or_init(NativeBusCache::default)
}

pub(super) async fn call<B: serde::Serialize + zbus::DynamicType + Sync>(
    connection: &Connection,
    owner: &str,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> NativeResult<Message> {
    connection
        .call_method(Some(owner), path, Some(interface), method, body)
        .await
        .map_err(|error| {
            if matches!(&error, zbus::Error::InputOutput(io) if matches!(io.kind(),
                std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::NotConnected
                | std::io::ErrorKind::UnexpectedEof))
            {
                // Evict only the failed transport. No retry of this operation
                // or field/app identity caching follows a disconnected socket.
                native_bus_cache().forget(connection);
            }
            "native_rpc"
        })
}

async fn process_id(connection: &Connection, owner: &str) -> NativeResult<u32> {
    call(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "GetConnectionUnixProcessID",
        &(owner,),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_peer_pid")
}

async fn property(
    connection: &Connection,
    owner: &str,
    path: &str,
    name: &str,
) -> NativeResult<i32> {
    let value: OwnedValue = call(
        connection,
        owner,
        path,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(TEXT, name),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_property")?;
    i32::try_from(value).map_err(|_| "native_property_type")
}

async fn selections(connection: &Connection, identity: &NativeFieldIdentity) -> NativeResult<i32> {
    call(
        connection,
        &identity.owner,
        identity.field.as_str(),
        TEXT,
        "GetNSelections",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_selection_count")
}

async fn state(connection: &Connection, owner: &str, path: &str) -> NativeResult<()> {
    state_for(connection, owner, path, FieldQuery::Document)
        .await
        .map(|_| ())
}

async fn state_for(
    connection: &Connection,
    owner: &str,
    path: &str,
    query: FieldQuery,
) -> NativeResult<u32> {
    // These metadata queries are independent. Keep the privacy/focus checks
    // before reading any text, without spending two serial round trips.
    let (bits, role) = futures_lite::future::zip(
        call(connection, owner, path, ACCESSIBLE, "GetState", &()),
        call(connection, owner, path, ACCESSIBLE, "GetRole", &()),
    )
    .await;
    let bits = match query {
        FieldQuery::Document => bits?.body().deserialize().map_err(|_| "native_states")?,
        FieldQuery::EmptyLayout | FieldQuery::EmptyWriter | FieldQuery::ToolkitEntry => {
            empty_layout::state_bits(&bits?)?
        }
    };
    let has = |n: usize| bits.get(n / 32).is_some_and(|v| v & (1 << (n % 32)) != 0);
    // AT-SPI EDITABLE=7, FOCUSED=12, DEFUNCT=6, STALE=27, READ_ONLY=43.
    if !has(7) || !has(12) || has(6) || has(27) || has(43) {
        return Err("native_field_state");
    }
    let role: u32 = role?.body().deserialize().map_err(|_| "native_role")?;
    if matches!(role, 40 | 60) {
        return Err("native_private_or_terminal");
    }
    Ok(role)
}

async fn read_text(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<(String, i32, i32)> {
    read_text_for(connection, identity, DocumentRead::Text).await
}

// A single AT-SPI query sequence, not a document witness. The closing
// count can change during GetText. Only a checked read can supply text.
struct TextSample {
    text: String,
    count: i32,
    final_count: i32,
    caret: NativeResult<i32>,
    selected: NativeResult<i32>,
}

async fn sample_text(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
) -> NativeResult<TextSample> {
    let owner = &identity.owner;
    let path = identity.field.as_str();
    // Both are metadata; privacy must pass before either text read. This also
    // applies when revalidating after a held character-geometry response.
    let (state, count) = futures_lite::future::zip(
        read.recheck_state(connection, owner, path),
        property(connection, owner, path, "CharacterCount"),
    )
    .await;
    state?;
    let count = count?;
    if !(0..=MAX_DOCUMENT_CHARS).contains(&count) {
        return Err("native_document_size");
    }
    let text: String = call(connection, owner, path, TEXT, "GetText", &(0i32, count))
        .await?
        .body()
        .deserialize()
        .map_err(|_| "native_text")?;
    let (caret, (selected, final_count)) = futures_lite::future::zip(
        property(connection, owner, path, "CaretOffset"),
        futures_lite::future::zip(
            selections(connection, identity),
            property(connection, owner, path, "CharacterCount"),
        ),
    )
    .await;
    Ok(TextSample {
        text,
        count,
        final_count: final_count?,
        caret,
        selected,
    })
}

async fn read_text_for(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
) -> NativeResult<(String, i32, i32)> {
    let sample = sample_text(connection, identity, read).await?;
    check_sample(connection, identity, read, sample).await
}

async fn check_sample(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
    sample: TextSample,
) -> NativeResult<(String, i32, i32)> {
    let TextSample {
        text,
        count,
        final_count,
        caret,
        selected,
    } = sample;
    let executor_selection = match read {
        DocumentRead::PairResult { selection, .. } => Some(selection),
        _ => None,
    };
    if final_count != count {
        return Err("native_document_changed");
    }
    let selected = selected?;
    if selected != 0 {
        if let (1, Some(expected), Ok(caret)) = (selected, executor_selection, caret) {
            if text.chars().count() == count as usize
                && selected_range(connection, identity)
                    .await?
                    .is_some_and(|range| expected.matches(&text, caret, range))
            {
                return Err(EXECUTOR_SELECTION_ECHO);
            }
        }
        return Err("native_selection_present");
    }
    Ok((text, count, caret?))
}

async fn text_snapshot(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
) -> NativeResult<SurroundingTextSnapshot> {
    let (text, count, caret) = read_text_for(connection, identity, read).await?;
    if matches!(read, DocumentRead::ChromeClosedWord)
        && count > 0
        && count < caret
        && caret <= MAX_DOCUMENT_CHARS
        && text.chars().count() == count as usize
    {
        return Box::pin(chrome_search::refresh(
            connection, identity, text, count, caret,
        ))
        .await;
    }
    let cached = checked_snapshot(text, count, caret, 0)?;
    if !matches!(read, DocumentRead::ToolkitEntry)
        && super::client_observation::possible_search_echo(&cached)
        && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
        && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
    {
        return Box::pin(search_snapshot(connection, identity, cached, read)).await;
    }
    Ok(cached)
}

/// Search metadata alone does not establish a Chrome manual request.
/// The enclosing snapshot rechecks focus and privacy afterwards.
async fn search_snapshot(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    cached: SurroundingTextSnapshot,
    read: DocumentRead<'_>,
) -> NativeResult<SurroundingTextSnapshot> {
    let owner = &identity.owner;
    let path = identity.field.as_str();
    if !chrome_search::is_search_input(connection, identity).await? {
        return Ok(cached);
    }
    state(connection, owner, path).await?;
    let caret = cached.cursor_pos as i32;
    // AT-SPI TextGranularity LINE and CHAR. A search input has one line.
    let (line, character) = futures_lite::future::zip(
        call(
            connection,
            owner,
            path,
            TEXT,
            "GetStringAtOffset",
            &(0i32, 3u32),
        ),
        call(
            connection,
            owner,
            path,
            TEXT,
            "GetStringAtOffset",
            &(caret, 0u32),
        ),
    )
    .await;
    let (offset, (selection, count)) = futures_lite::future::zip(
        property(connection, owner, path, "CaretOffset"),
        futures_lite::future::zip(
            selections(connection, identity),
            property(connection, owner, path, "CharacterCount"),
        ),
    )
    .await;
    let count = count?;
    let converged = count == caret && matches!(read, DocumentRead::ChromeClosedWord);
    if offset? != caret || selection? != 0 || (count != caret + 1 && !converged) {
        return Err("native_search_changed");
    }
    let observed = super::client_observation::verified_search_line(
        cached,
        line?
            .body()
            .deserialize()
            .map_err(|_| "native_search_text")?,
        character?
            .body()
            .deserialize()
            .map_err(|_| "native_search_char")?,
    )?;
    if !converged {
        return Ok(observed);
    }
    // A newly shortened count must agree with the whole line and CHAR,
    // then with one fresh read of the same search input.
    chrome_search::confirm_shorter_line(connection, identity, observed).await
}

#[derive(Clone, Copy)]
pub(super) enum DocumentRead<'a> {
    Text,
    // Qualified GTK4/Qt6 manual ranges in Plasma XRDP. Verify focus by
    // advertised capability before AND after each actual field read.
    ToolkitEntry,
    Hint,
    // Do not rediscover a different field during a layout handoff.
    InheritedLine,
    // Only the explicit manual request after the Chrome / XRDP eligibility checks.
    ChromeClosedWord,
    PairResult {
        selection: ExecutorSelection<'a>,
        with_hint_geometry: bool,
    },
}

impl DocumentRead<'_> {
    pub(super) fn ordinary(with_hint_geometry: bool) -> Self {
        if with_hint_geometry {
            Self::Hint
        } else {
            Self::Text
        }
    }

    fn with_hint_geometry(self) -> bool {
        matches!(
            self,
            Self::Hint
                | Self::PairResult {
                    with_hint_geometry: true,
                    ..
                }
        )
    }

    fn text_only(self) -> Self {
        match self {
            Self::PairResult { selection, .. } => Self::PairResult {
                selection,
                with_hint_geometry: false,
            },
            Self::ToolkitEntry => Self::ToolkitEntry,
            _ => Self::Text,
        }
    }

    async fn recheck_state(
        self,
        connection: &Connection,
        owner: &str,
        path: &str,
    ) -> NativeResult<()> {
        if matches!(self, Self::ToolkitEntry) {
            return verify_entry_state(connection, owner, path, FieldQuery::ToolkitEntry).await;
        }
        state(connection, owner, path).await
    }

    async fn recheck_focus(
        self,
        connection: &Connection,
        identity: &NativeFieldIdentity,
    ) -> NativeResult<OwnedObjectPath> {
        if matches!(self, Self::ToolkitEntry) {
            return Box::pin(empty_layout::focused_for(
                connection,
                &identity.owner,
                &identity.application,
                empty_layout::visible_editor(identity.desktop.pid),
                FieldQuery::ToolkitEntry,
            ))
            .await;
        }
        focused_field(connection, &identity.owner, &identity.application).await
    }
}

async fn snapshot(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    with_hint_geometry: bool,
) -> NativeResult<NativeSnapshot> {
    snapshot_for(
        connection,
        identity,
        DocumentRead::ordinary(with_hint_geometry),
    )
    .await
}

async fn snapshot_for(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
) -> NativeResult<NativeSnapshot> {
    let owner = &identity.owner;
    let path = identity.field.as_str();
    let actual = async {
        // A pending CommitText can change the count during the first read. Sample
        // the same field once more within the caller's original bounded future.
        let snapshot = match text_snapshot(connection, identity, read).await {
            Err("native_document_changed") => {
                text_snapshot(connection, identity, read.text_only()).await?
            }
            result => result?,
        };
        let hint_rect = if read.with_hint_geometry() {
            hint_rect(connection, identity, &snapshot).await
        } else {
            None
        };
        // Geometry may await while text, selection or caret changes.
        if hint_rect.is_some()
            && text_snapshot(connection, identity, read.text_only()).await? != snapshot
        {
            return Err("native_document_changed");
        }
        Ok(NativeSnapshot {
            snapshot,
            hint_rect,
        })
    }
    .await;
    if matches!(actual, Err(reason) if reason != EXECUTOR_SELECTION_ECHO) {
        return actual;
    }
    // Both a complete document and an executor selection echo must finish
    // the field and privacy checks. KWin cannot see a same-window field move.
    let (field, state) = futures_lite::future::zip(
        read.recheck_focus(connection, identity),
        read.recheck_state(connection, owner, path),
    )
    .await;
    if field? != identity.field {
        return Err("native_field_changed");
    }
    state?;
    actual
}

// Querying real character bounds enables Chrome's lazy inline text boxes.
// An initial zero-sized result is unavailable, never a guessed caret. Later
// ordinary text notifications read the same focused field again; no timer or
// synthetic preedit lifecycle is needed to move an already committed prefix.
async fn hint_rect(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    snapshot: &SurroundingTextSnapshot,
) -> Option<[i32; 4]> {
    let offset = i32::try_from(snapshot.cursor_pos.checked_sub(1)?).ok()?;
    let result = call(
        connection,
        &identity.owner,
        identity.field.as_str(),
        TEXT,
        "GetCharacterExtents",
        &(offset, 0u32), // AT-SPI SCREEN coordinates.
    )
    .await
    .ok()?;
    let (x, y, width, height): (i32, i32, i32, i32) = result.body().deserialize().ok()?;
    character_end_rect([x, y, width, height])
}

pub(super) fn character_end_rect([x, y, width, height]: [i32; 4]) -> Option<[i32; 4]> {
    if !(1..=4096).contains(&width)
        || !(1..=512).contains(&height)
        || x.abs_diff(0) > 100_000
        || y.abs_diff(0) > 100_000
    {
        return None;
    }
    let end = x.checked_add(width)?;
    (end.abs_diff(0) <= 100_000).then_some([end, y, 0, height])
}

async fn registered_applications(connection: &Connection) -> NativeResult<Vec<AccessibleRef>> {
    let applications: Vec<AccessibleRef> = call(
        connection,
        REGISTRY,
        "/org/a11y/atspi/accessible/root",
        ACCESSIBLE,
        "GetChildren",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_applications")?;
    if applications.len() > MAX_APPLICATIONS {
        return Err("native_application_limit");
    }
    Ok(applications)
}

async fn application_for_pid(connection: &Connection, pid: u32) -> NativeResult<AccessibleRef> {
    let applications = registered_applications(connection).await?;
    let mut matched = None;
    for (owner, path) in applications {
        // Only the bus-authenticated unique peer can identify an application.
        if zbus::names::UniqueName::try_from(owner.as_str()).is_err() {
            continue;
        }
        if process_id(connection, &owner).await? == pid {
            if matched.is_some() {
                return Err("native_ambiguous_application");
            }
            matched = Some((owner, path));
        }
    }
    matched.ok_or("native_application_missing")
}

// The IBus module can be embedded in a client with a different editing
// contract. Verify the toolkit of the same peer before reading any text.
fn entry_major(kind: ManualEntry, toolkit: &str) -> NativeResult<Option<&'static str>> {
    match kind {
        ManualEntry::Gtk3 if toolkit == "gtk" => Ok(None),
        ManualEntry::Gtk4 if toolkit.eq_ignore_ascii_case("gtk") => Ok(Some("4")),
        ManualEntry::Qt6 if toolkit == "Qt" => Ok(Some("6")),
        _ => Err("gtk_not_entry"),
    }
}

async fn verify_entry_toolkit(
    connection: &Connection,
    field: &NativeFieldIdentity,
    kind: ManualEntry,
) -> NativeResult<()> {
    let toolkit = manual_application_property(connection, field, "ToolkitName").await?;
    if let Some(major) = entry_major(kind, &toolkit)? {
        let version = manual_application_property(connection, field, "Version").await?;
        if !version.split_once('.').is_some_and(|(first, rest)| {
            first == major
                && rest
                    .split('.')
                    .all(|piece| !piece.is_empty() && piece.bytes().all(|c| c.is_ascii_digit()))
        }) {
            return Err("gtk_entry_version");
        }
    }
    Ok(())
}

async fn verify_entry_state(
    connection: &Connection,
    owner: &str,
    path: &str,
    query: FieldQuery,
) -> NativeResult<()> {
    let role = state_for(connection, owner, path, query).await?;
    // ATSPI_ROLE_TEXT and ATSPI_ROLE_ENTRY. Passwords and terminals are
    // independently rejected by state_for and the content-purpose guard.
    if !matches!(role, 61 | empty_layout::ENTRY) {
        return Err("gtk_entry_role");
    }
    Ok(())
}

async fn entry_identity(
    desktop: FocusedWindow,
    kind: ManualEntry,
) -> NativeResult<(Connection, NativeFieldIdentity)> {
    let query = match kind {
        ManualEntry::Gtk3 => FieldQuery::Document,
        ManualEntry::Gtk4 | ManualEntry::Qt6 => FieldQuery::ToolkitEntry,
    };
    let (connection, field) = read_focused_identity(desktop, query).await?;
    verify_entry_toolkit(&connection, &field, kind).await?;
    verify_entry_state(&connection, &field.owner, field.field.as_str(), query).await?;
    Ok((connection, field))
}

/// A subscription belongs to exactly one voice lease. Register on a private
/// connection so cancellation also drops the registry subscription.
pub(in crate::window_interaction) struct VoiceWatch {
    counters: std::sync::Arc<[std::sync::atomic::AtomicU32; 3]>,
    _reader: crate::transport_task::Task,
    connection: Connection,
    drained: std::sync::Arc<Mutex<Option<zbus::message::Sequence>>>,
}

// These flags are in addition to the editable role and content checks.
fn voice_visible(reply: &Message) -> NativeResult<()> {
    const SHOWING_VISIBLE: u32 = (1 << 25) | (1 << 30);
    let bits = empty_layout::state_bits(reply)?;
    if bits
        .first()
        .is_none_or(|v| v & SHOWING_VISIBLE != SHOWING_VISIBLE)
    {
        return Err("native_field_invisible");
    }
    Ok(())
}

impl VoiceWatch {
    /// Synchronize with the field itself, on the connection that subscribed
    /// to its events. A fresh snapshot on another connection cannot establish
    /// that an earlier caret or selection round trip was already processed.
    pub(in crate::window_interaction) async fn fence(
        &self,
        field: &NativeFieldIdentity,
    ) -> NativeResult<()> {
        let reply = call(
            &self.connection,
            &field.owner,
            field.field.as_str(),
            ACCESSIBLE,
            "GetState",
            &(),
        )
        .await?;
        voice_visible(&reply)?;
        let position = reply.recv_position();
        for _ in 0..24 {
            if self
                .drained
                .lock()
                .map_err(|_| "native_watch")?
                .is_some_and(|p| p >= position)
            {
                return Ok(());
            }
            async_io::Timer::after(std::time::Duration::from_millis(1)).await;
        }
        Err("native_watch_lag")
    }

    pub(in crate::window_interaction) fn counts(&self) -> [u32; 3] {
        std::array::from_fn(|i| self.counters[i].load(std::sync::atomic::Ordering::Acquire))
    }
}

// GTK3 may remove the last accessibility key hook while it dispatches
// Ctrl+C if a cancelled tap disconnects the last registry client. Keep one
// focus registration while voice is enabled. This separate connection has
// no signal match, event reader, application identity or text. Only the
// short-lived, sender-and-path-bound VoiceWatch below receives field events.
#[derive(Default)]
pub(in crate::window_interaction) struct VoiceRegistry {
    focus: Mutex<Option<(Connection, Option<String>)>>,
}

async fn voice_connection(field: &NativeFieldIdentity) -> NativeResult<Connection> {
    let address = accessibility_address().await?;
    let connection = crate::bus_transport::open(zbus::connection::Builder::address(
        zbus::Address::try_from(address.as_str()).map_err(|_| "native_bus_address")?,
    ))
    .await
    .map_err(|_| "native_bus_connect")?;
    if connection.server_guid().as_str() != field.bus {
        return Err("native_field_peer");
    }
    Ok(connection)
}

const VOICE_DBUS: &str = "org.freedesktop.DBus";
const VOICE_DBUS_PATH: &str = "/org/freedesktop/DBus";

fn registry_changes() -> NativeResult<zbus::MatchRule<'static>> {
    zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(VOICE_DBUS)
        .path(VOICE_DBUS_PATH)
        .interface(VOICE_DBUS)
        .member("NameOwnerChanged")
        .arg(0, REGISTRY)
        .build()
        .map_err(|_| "native_registry_rule")
}

async fn register_voice_event(
    bus: &Connection,
    owner: &str,
    name: &'static str,
) -> NativeResult<()> {
    let reply = call(
        bus,
        REGISTRY,
        "/org/a11y/atspi/registry",
        REGISTRY,
        "RegisterEvent",
        &text_event_registration(name),
    )
    .await?;
    if reply.header().sender().map(|name| name.as_str()) != Some(owner) {
        return Err("native_registry_peer");
    }
    Ok(())
}

impl VoiceRegistry {
    async fn ensure(&self, field: &NativeFieldIdentity, owner: &str) -> NativeResult<()> {
        // Retain the socket before awaiting RegisterEvent. A cancelled call
        // may already have registered, but cannot certify a later attempt.
        let connected = |(bus, _): &&(Connection, Option<String>)| {
            !bus.is_closed() && bus.server_guid().as_str() == field.bus
        };
        let existing = self
            .focus
            .lock()
            .map_err(|_| "native_registry")?
            .as_ref()
            .filter(connected)
            .cloned();
        let bus = match existing {
            Some((_, Some(registered))) if registered == owner => return Ok(()),
            Some((bus, _)) => bus,
            None => {
                let fresh = voice_connection(field).await?;
                let mut slot = self.focus.lock().map_err(|_| "native_registry")?;
                if let Some((other, _)) = slot.as_ref().filter(connected) {
                    other.clone()
                } else {
                    *slot = Some((fresh.clone(), None));
                    fresh
                }
            }
        };
        register_voice_event(&bus, owner, "object:state-changed:focused").await?;
        let mut slot = self.focus.lock().map_err(|_| "native_registry")?;
        let (current, active) = slot.as_mut().ok_or("native_registry")?;
        if current.server_guid() != bus.server_guid() || current.unique_name() != bus.unique_name()
        {
            return Err("native_registry_peer");
        }
        *active = Some(owner.to_owned());
        Ok(())
    }
}

async fn watch_voice(
    field: &NativeFieldIdentity,
    registry: &VoiceRegistry,
) -> NativeResult<VoiceWatch> {
    let connection = voice_connection(field).await?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(
            zbus::names::BusName::try_from(field.owner.as_str())
                .map_err(|_| "native_signal_sender")?,
        )
        .path(zbus::ObjectPath::try_from(field.field.as_str()).map_err(|_| "native_signal_path")?)
        .interface("org.a11y.atspi.Event.Object")
        .build()
        .map_err(|_| "native_signal_rule")?;
    let mut stream = zbus::MessageStream::from(&connection);
    let rule = rule.to_owned();
    // Arm both matches before the first registration. An owner transition,
    // including release and reacquisition, breaks the original lease. A
    // fresh registry can be used only for a new attempt.
    let registry_rule = registry_changes()?;
    for filter in [&rule, &registry_rule] {
        call(
            &connection,
            VOICE_DBUS,
            VOICE_DBUS_PATH,
            VOICE_DBUS,
            "AddMatch",
            &(filter.to_string(),),
        )
        .await?;
    }
    let owner: String = call(
        &connection,
        VOICE_DBUS,
        VOICE_DBUS_PATH,
        VOICE_DBUS,
        "GetNameOwner",
        &(REGISTRY,),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_registry_peer")?;
    let drained = std::sync::Arc::new(Mutex::new(None));
    let handled = drained.clone();
    let counters = std::sync::Arc::new(std::array::from_fn(|_| {
        std::sync::atomic::AtomicU32::new(0)
    }));
    let seen: std::sync::Arc<[std::sync::atomic::AtomicU32; 3]> = counters.clone();
    let reader = crate::transport_task::retain(
        &connection,
        async move {
            use std::sync::atomic::Ordering;
            // Do not decode object payloads. Only the bus name in the
            // registry notification is relevant to the second filter.
            while let Some(Ok(message)) =
                crate::context_admission::next_ordered_message(std::pin::Pin::new(&mut stream))
                    .await
            {
                let position = message.recv_position();
                if registry_rule.matches(&message).unwrap_or(true) {
                    // Reader termination invalidates the event stream and
                    // prevents subsequent fences from appearing complete.
                    break;
                }
                if rule.matches(&message).unwrap_or(false) {
                    let which = match message.header().member().map(|m| m.as_str()) {
                        Some("TextChanged") => Some(0),
                        Some("TextCaretMoved") => Some(1),
                        Some("TextSelectionChanged" | "StateChanged") => Some(2),
                        _ => None,
                    };
                    if let Some(i) = which {
                        seen[i].fetch_add(1, Ordering::Release);
                    }
                }
                *handled.lock().expect("voice watch") = Some(position);
            }
            seen[2].fetch_add(1, Ordering::Release);
        },
        "lay-voice-field-events",
    );
    registry.ensure(field, &owner).await?;
    for name in [
        "object:text-changed",
        "object:text-caret-moved",
        "object:text-selection-changed",
        "object:state-changed:focused",
    ] {
        register_voice_event(&connection, &owner, name).await?;
    }
    Ok(VoiceWatch {
        counters,
        _reader: reader,
        connection,
        drained,
    })
}

pub(in crate::window_interaction) struct VoiceEntry {
    pub(in crate::window_interaction) identity: NativeFieldIdentity,
    pub(in crate::window_interaction) snapshot: SurroundingTextSnapshot,
    pub(in crate::window_interaction) local_rect: Option<[i32; 4]>,
    pub(in crate::window_interaction) clearance: [i32; 3],
    pub(in crate::window_interaction) watch: Option<VoiceWatch>,
}

pub(in crate::window_interaction) struct VoiceWitness {
    field: NativeFieldIdentity,
    watch: VoiceWatch,
}

async fn voice_toolkit(connection: &Connection, field: &NativeFieldIdentity) -> NativeResult<()> {
    let toolkit = manual_application_property(connection, field, "ToolkitName").await?;
    let version = manual_application_property(connection, field, "Version").await?;
    // Only the independently exercised native GTK3 entry route is enabled.
    if !matches!(toolkit.as_str(), "gtk" | "GTK") || version.split('.').next() != Some("3") {
        return Err("unsupported-toolkit");
    }
    Ok(())
}

async fn voice_entry_state(
    connection: &Connection,
    field: &NativeFieldIdentity,
) -> NativeResult<()> {
    DocumentRead::ToolkitEntry
        .recheck_state(connection, &field.owner, field.field.as_str())
        .await?;
    voice_visible(
        &call(
            connection,
            &field.owner,
            field.field.as_str(),
            ACCESSIBLE,
            "GetState",
            &(),
        )
        .await?,
    )
}

async fn unchanged_voice_watch(
    watch: &VoiceWatch,
    field: &NativeFieldIdentity,
) -> NativeResult<()> {
    watch.fence(field).await?;
    if watch.counts() != [0; 3] {
        return Err("native-change");
    }
    Ok(())
}

pub(super) async fn voice_witness(
    desktop: FocusedWindow,
    registry: &VoiceRegistry,
) -> NativeResult<VoiceWitness> {
    // A speculative gesture can observe an accessible entry that already
    // exists. Leave accessibility activation and text reads to confirmation.
    let (connection, field) =
        read_focused_identity_with_activation(desktop, FieldQuery::ToolkitEntry, false).await?;
    voice_toolkit(&connection, &field).await?;
    voice_entry_state(&connection, &field).await?;
    let watch = watch_voice(&field, registry).await?;
    if DocumentRead::ToolkitEntry
        .recheck_focus(&connection, &field)
        .await?
        != field.field
    {
        return Err("native-change");
    }
    voice_entry_state(&connection, &field).await?;
    unchanged_voice_watch(&watch, &field).await?;
    Ok(VoiceWitness { field, watch })
}

async fn voice_caret(
    connection: &Connection,
    field: &NativeFieldIdentity,
    s: &SurroundingTextSnapshot,
) -> Option<[i32; 4]> {
    let end = s.cursor_pos as usize == s.text.chars().count() && s.cursor_pos > 0;
    let offset = s.cursor_pos as i32 - i32::from(end);
    let response = call(
        connection,
        &field.owner,
        field.field.as_str(),
        TEXT,
        "GetCharacterExtents",
        &(offset, 1u32),
    )
    .await
    .ok()?;
    let (x, y, w, h): (i32, i32, i32, i32) = response.body().deserialize().ok()?;
    if x < 0 || y < 0 || !(1..=128).contains(&h) || !(0..=512).contains(&w) {
        return None;
    }
    Some([if end { x.checked_add(w)? } else { x }, y, 1, h])
}

// Interior space above a *single* line. Never infer room for the badge
// from screen coordinates or cover the preceding line of an editor.
async fn voice_clearance(
    connection: &Connection,
    field: &NativeFieldIdentity,
    caret: Option<[i32; 4]>,
) -> Option<[i32; 3]> {
    let [x, y, _, h] = caret?;
    let owner = &field.owner;
    let path = field.field.as_str();
    let state = call(connection, owner, path, ACCESSIBLE, "GetState", &())
        .await
        .ok()?;
    let flags = *empty_layout::state_bits(&state).ok()?.first()?;
    if flags & ((1 << 26) | (1 << 17)) != 1 << 26 {
        return None;
    }
    let (left, top, width, height): (i32, i32, i32, i32) = call(
        connection,
        owner,
        path,
        "org.a11y.atspi.Component",
        "GetExtents",
        &(1u32,),
    )
    .await
    .ok()?
    .body()
    .deserialize()
    .ok()?;
    if left < 0 || top < 0 || width <= 0 || height <= 0 {
        return None;
    }
    let right = left.checked_add(width)?;
    if x < left || x >= right || y < top || y.checked_add(h)? > top.checked_add(height)? {
        return None;
    }
    Some([x - left, y - top, right - x])
}

// Voice checks a single observed document. Unlike completion while typing,
// a transient change is a revocation, never a request to resample the text.
pub(super) async fn voice_entry(
    desktop: FocusedWindow,
    subscribe: bool,
    witness: Option<VoiceWitness>,
    registry: &VoiceRegistry,
) -> NativeResult<VoiceEntry> {
    if let Some(witness) = &witness {
        unchanged_voice_watch(&witness.watch, &witness.field).await?;
    }
    let (connection, field) = read_focused_identity(desktop, FieldQuery::ToolkitEntry).await?;
    if witness
        .as_ref()
        .is_some_and(|witness| witness.field != field)
    {
        return Err("native-change");
    }
    voice_toolkit(&connection, &field).await?;
    voice_entry_state(&connection, &field).await?;
    let read = DocumentRead::ToolkitEntry;
    let early = witness.is_some();
    let watch = if let Some(witness) = witness {
        unchanged_voice_watch(&witness.watch, &field).await?;
        Some(witness.watch)
    } else if subscribe {
        Some(watch_voice(&field, registry).await?)
    } else {
        None
    };
    let actual = text_snapshot(&connection, &field, read).await?;
    let local_rect = voice_caret(&connection, &field, &actual).await;
    let clearance = voice_clearance(&connection, &field, local_rect)
        .await
        .unwrap_or_default();
    if text_snapshot(&connection, &field, read).await? != actual {
        return Err("native_document_changed");
    }
    if read.recheck_focus(&connection, &field).await? != field.field {
        return Err("native_field_changed");
    }
    voice_entry_state(&connection, &field).await?;
    if let Some(w) = &watch {
        if early {
            unchanged_voice_watch(w, &field).await?;
        } else {
            w.fence(&field).await?;
        }
    }
    Ok(VoiceEntry {
        identity: field,
        snapshot: actual,
        local_rect,
        clearance,
        watch,
    })
}

pub(super) async fn read_gtk_entry(
    desktop: FocusedWindow,
    kind: ManualEntry,
) -> NativeResult<(NativeFieldIdentity, SurroundingTextSnapshot)> {
    let (connection, field) = entry_identity(desktop, kind).await?;
    let read = match kind {
        ManualEntry::Gtk3 => DocumentRead::Text,
        ManualEntry::Gtk4 | ManualEntry::Qt6 => DocumentRead::ToolkitEntry,
    };
    let actual = snapshot_for(&connection, &field, read).await?;
    Ok((field, actual.snapshot))
}

pub(super) async fn same_entry_connection(
    desktop: FocusedWindow,
    expected: &NativeFieldIdentity,
    kind: ManualEntry,
) -> NativeResult<(Connection, NativeFieldIdentity)> {
    if kind == ManualEntry::Gtk3 {
        return same_document_connection(desktop, expected).await;
    }
    let (connection, identity) = entry_identity(desktop, kind).await?;
    if !identity.continues_from(expected) {
        return Err("native_field_changed");
    }
    Ok((connection, identity))
}

/// Capture the focused editable object without reading its contents.
pub(super) async fn focused_document_identity(
    desktop: FocusedWindow,
) -> NativeResult<NativeFieldIdentity> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    state(&connection, &identity.owner, identity.field.as_str()).await?;
    Ok(identity)
}

// Gecko may not populate its accessible text cache before the first
// Text-interface request. No returned offset or length is proof of an edit.
pub(super) async fn firefox_pair_identity(
    desktop: FocusedWindow,
) -> NativeResult<NativeFieldIdentity> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    let path = identity.field.as_str();
    state(&connection, &identity.owner, path).await?;
    property(&connection, &identity.owner, path, "CharacterCount").await?;
    Ok(identity)
}

/// Reuse the bounded focused-object traversal on stock Plasma editors
/// without Collection. Only pin the field, never read or write its text.
pub(super) async fn focused_editor_pair_identity(
    desktop: FocusedWindow,
) -> NativeResult<NativeFieldIdentity> {
    if !empty_layout::visible_editor(desktop.pid) {
        return Err("unsupported_pair_editor");
    }
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::EmptyLayout).await?;
    state(&connection, &identity.owner, identity.field.as_str()).await?;
    Ok(identity)
}

/// This observation can only withhold a completion. Do not fetch a document,
/// follow a popup to another accessible or install a document binding.
/// Only an eligible search combobox may request a notification. A generic
/// text field and a confirmed but collapsed search list are distinct.
pub(super) async fn chrome_search_list(
    desktop: FocusedWindow,
    bound: Option<&NativeFieldIdentity>,
) -> NativeResult<Option<(bool, Connection, NativeFieldIdentity)>> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    if !super::chrome_completion_list::matches_binding(bound, &identity) {
        return Ok(None);
    }
    let owner = &identity.owner;
    let field = identity.field.as_str();
    const COMBO_BOX: u32 = 11;
    if state_for(&connection, owner, field, FieldQuery::Document).await? != COMBO_BOX
        || !chrome_search::offers_list(&connection, &identity).await?
        || focused_field(&connection, owner, &identity.application).await? != identity.field
    {
        return Ok(None);
    }
    // Sample EXPANDED last. Chrome retains autocomplete=list after closing.
    let reply = call(&connection, owner, field, ACCESSIBLE, "GetState", &()).await?;
    let bits = empty_layout::state_bits(&reply)?;
    Ok(Some((
        super::chrome_completion_list::open_list_states(&bits),
        connection,
        identity,
    )))
}

/// A repeat is pinned to one accessible. Compare before GetText. The
/// snapshot reader rechecks focus, selection and privacy after the read.
pub(super) async fn read_same_document(
    desktop: FocusedWindow,
    expected: &NativeFieldIdentity,
) -> NativeResult<(NativeFieldIdentity, NativeSnapshot)> {
    let (connection, identity) = same_document_connection(desktop, expected).await?;
    let actual = snapshot(&connection, &identity, false).await?;
    Ok((identity, actual))
}

pub(super) async fn same_document_connection(
    desktop: FocusedWindow,
    expected: &NativeFieldIdentity,
) -> NativeResult<(Connection, NativeFieldIdentity)> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    if !identity.continues_from(expected) {
        return Err("native_field_changed");
    }
    Ok((connection, identity))
}

pub(super) async fn read_focused(
    desktop: FocusedWindow,
    with_hint_geometry: bool,
) -> NativeResult<(Connection, NativeFieldIdentity, NativeSnapshot)> {
    read_focused_for(desktop, DocumentRead::ordinary(with_hint_geometry)).await
}

// Never read a toolbar entry just because it belongs to a Writer window.
// Validate the real accessible parent on the same connection and peer.
async fn writer_paragraph(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<AccessibleRef> {
    let owner = &identity.owner;
    let field = identity.field.as_str();
    if state_for(connection, owner, field, FieldQuery::Document).await? != 73 {
        return Err("writer_not_paragraph");
    }
    let parent: OwnedValue = call(
        connection,
        owner,
        field,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(ACCESSIBLE, "Parent"),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "writer_parent")?;
    let parent = AccessibleRef::try_from(parent).map_err(|_| "writer_parent")?;
    if parent.0 != *owner || parent.1 == identity.field {
        return Err("writer_parent_peer");
    }
    let role: u32 = call(
        connection,
        owner,
        parent.1.as_str(),
        ACCESSIBLE,
        "GetRole",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "writer_parent_role")?;
    if role != 94 {
        return Err("writer_not_document");
    }
    Ok(parent)
}

pub(super) async fn writer_snapshot(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<SurroundingTextSnapshot> {
    let parent = writer_paragraph(connection, identity).await?;
    // snapshot_for checks the same focused object after reading its text.
    let field = snapshot_for(connection, identity, DocumentRead::Text).await?;
    if writer_paragraph(connection, identity).await? != parent {
        return Err("writer_document_changed");
    }
    Ok(field.snapshot)
}

pub(super) async fn verify_writer_paragraph(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<()> {
    writer_paragraph(connection, identity).await.map(|_| ())
}

pub(super) async fn read_writer_paragraph(
    desktop: FocusedWindow,
) -> NativeResult<(NativeFieldIdentity, SurroundingTextSnapshot)> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    let actual = writer_snapshot(&connection, &identity).await?;
    Ok((identity, actual))
}

pub(super) async fn read_focused_for(
    desktop: FocusedWindow,
    read: DocumentRead<'_>,
) -> NativeResult<(Connection, NativeFieldIdentity, NativeSnapshot)> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    let actual = snapshot_for(&connection, &identity, read).await?;
    Ok((connection, identity, actual))
}

#[derive(Clone, Copy)]
enum FieldQuery {
    Document,
    EmptyLayout,
    ToolkitEntry,
    EmptyWriter,
}

async fn accessibility_address() -> NativeResult<String> {
    let session = crate::bus_transport::open(zbus::connection::Builder::session())
        .await
        .map_err(|error| {
            crate::trace::record(
                serde_json::json!({
                    "kind": "ibus_native_document",
                    "stage": "session_connect_error",
                    "error": error.to_string(),
                })
                .to_string(),
            );
            "native_session_bus"
        })?;
    let address: String = call(
        &session,
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Bus",
        "GetAddress",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_bus_address")?;
    Ok(address)
}

async fn read_focused_identity(
    desktop: FocusedWindow,
    query: FieldQuery,
) -> NativeResult<(Connection, NativeFieldIdentity)> {
    read_focused_identity_with_activation(desktop, query, true).await
}

async fn read_focused_identity_with_activation(
    desktop: FocusedWindow,
    query: FieldQuery,
    activate: bool,
) -> NativeResult<(Connection, NativeFieldIdentity)> {
    let address = accessibility_address().await?;
    let connection = native_bus_cache()
        .connect(&address, || async {
            crate::bus_transport::open(zbus::connection::Builder::address(
                zbus::Address::try_from(address.as_str()).map_err(|_| "native_bus_address")?,
            ))
            .await
            .map_err(|_| "native_bus_connect")
        })
        .await?;
    let (owner, application) = application_for_pid(&connection, desktop.pid).await?;
    // A real application request enables lazy native accessibility bridges.
    if activate {
        let _ = call(
            &connection,
            &owner,
            application.as_str(),
            ACCESSIBLE,
            "GetAttributes",
            &(),
        )
        .await?;
    }
    let mut writer_document = None;
    let field = match query {
        FieldQuery::Document => focused_field(&connection, &owner, &application).await?,
        FieldQuery::EmptyWriter => {
            let (document, field) = Box::pin(empty_layout::writer_blank_field(
                &connection,
                &owner,
                &application,
            ))
            .await?;
            writer_document = Some(document);
            field
        }
        FieldQuery::EmptyLayout | FieldQuery::ToolkitEntry => {
            empty_layout::focused_for(
                &connection,
                &owner,
                &application,
                empty_layout::visible_editor(desktop.pid),
                query,
            )
            .await?
        }
    };
    if process_id(&connection, &owner).await? != desktop.pid {
        return Err("native_field_peer");
    }
    let identity = NativeFieldIdentity {
        desktop,
        bus: connection.server_guid().to_string(),
        owner,
        application,
        field,
    };
    if let Some(document) = writer_document {
        Box::pin(check_empty_writer(&connection, &identity, &document)).await?;
    }
    Ok((connection, identity))
}

/// Confirm a blank control without acquiring a document or an edit capability.
/// Missing metadata, a private role or an ambiguous focus are not evidence.
pub(super) async fn confirm_empty_field(desktop: FocusedWindow) -> NativeResult<()> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::EmptyLayout).await?;
    check_empty_metadata(&connection, &identity).await
}

pub(super) async fn confirm_empty_writer(desktop: FocusedWindow) -> NativeResult<()> {
    read_focused_identity(desktop, FieldQuery::EmptyWriter)
        .await
        .map(|_| ())
}

async fn check_empty_writer(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    document: &OwnedObjectPath,
) -> NativeResult<()> {
    if writer_paragraph(connection, identity).await?.1 != *document {
        return Err("writer_document_changed");
    }
    check_empty_metadata(connection, identity).await?;
    if writer_paragraph(connection, identity).await?.1 != *document {
        return Err("writer_document_changed");
    }
    empty_layout::sole_writer_child(connection, &identity.owner, document, Some(&identity.field))
        .await?;
    Ok(())
}

async fn check_empty_metadata(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<()> {
    check_blank_control(connection, identity, false).await
}

async fn check_blank_control(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    require_line_break: bool,
) -> NativeResult<()> {
    let owner = &identity.owner;
    let field = identity.field.as_str();
    let role = state_for(connection, owner, field, FieldQuery::EmptyLayout).await?;
    if selections(connection, identity).await? != 0
        || property(connection, owner, field, "CaretOffset").await? != 0
    {
        return Err("native_field_not_empty");
    }
    let count = property(connection, owner, field, "CharacterCount").await?;
    if require_line_break && (count != 1 || role != empty_layout::ENTRY) {
        return Err("native_break_mismatch");
    }
    match count {
        0 if role != empty_layout::ENTRY => (),
        0 | 1 if role == empty_layout::ENTRY => {
            if !empty_layout::blank_entry(connection, owner, field, count).await?
                || property(connection, owner, field, "CharacterCount").await? != count
                || property(connection, owner, field, "CaretOffset").await? != 0
                || selections(connection, identity).await? != 0
            {
                return Err("native_field_not_empty");
            }
        }
        _ => return Err("native_field_not_empty"),
    }
    if state_for(connection, owner, field, FieldQuery::EmptyLayout).await? != role {
        return Err("native_field_changed");
    }
    Ok(())
}

async fn manual_application_property(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    name: &str,
) -> NativeResult<String> {
    let value: OwnedValue = call(
        connection,
        &identity.owner,
        identity.application.as_str(),
        "org.freedesktop.DBus.Properties",
        "Get",
        &("org.a11y.atspi.Application", name),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_manual_toolkit")?;
    String::try_from(value).map_err(|_| "native_manual_toolkit")
}

/// Verify the application's current range without creating or moving it.
pub(super) async fn verify_manual_selection(
    desktop: FocusedWindow,
    expected: &SurroundingTextSnapshot,
) -> NativeResult<Option<(u32, u32)>> {
    let (connection, identity) = read_focused_identity(desktop, FieldQuery::Document).await?;
    verify_manual_selection_for(&connection, &identity, expected).await
}

async fn verify_manual_selection_for(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    expected: &SurroundingTextSnapshot,
) -> NativeResult<Option<(u32, u32)>> {
    let owner = &identity.owner;
    let field = identity.field.as_str();
    let Some((start, end)) = selected_range(connection, identity).await? else {
        return Ok(None);
    };
    if !manual_application_property(connection, identity, "ToolkitName")
        .await?
        .eq_ignore_ascii_case("gtk")
        || !manual_application_property(connection, identity, "Version")
            .await?
            .starts_with("3.")
    {
        return Err("native_manual_toolkit");
    }
    state(connection, owner, field).await?;
    let count = property(connection, owner, field, "CharacterCount").await?;
    if !(0 <= start && start < end && end <= count && count <= MAX_DOCUMENT_CHARS)
        || count as usize != expected.text.chars().count()
        || (expected.has_selection()
            && (start as u32, end as u32)
                != (
                    expected.cursor_pos.min(expected.anchor_pos),
                    expected.cursor_pos.max(expected.anchor_pos),
                ))
        || ![start as u32, end as u32].contains(&expected.cursor_pos)
    {
        return Err("native_manual_range");
    }
    let (text, caret) = futures_lite::future::zip(
        call(connection, owner, field, TEXT, "GetText", &(0i32, count)),
        property(connection, owner, field, "CaretOffset"),
    )
    .await;
    let text: String = text?.body().deserialize().map_err(|_| "native_text")?;
    if text != expected.text || caret? as u32 != expected.cursor_pos {
        return Err("native_manual_snapshot");
    }
    state(connection, owner, field).await?;
    if selected_range(connection, identity).await? != Some((start, end)) {
        return Err("native_manual_range_changed");
    }
    Ok(Some((start as u32, end as u32)))
}

async fn focused_matches(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
) -> NativeResult<Vec<AccessibleRef>> {
    let rule = (
        vec![((1u32 << 7) | (1u32 << 12)) as i32],
        1i32,
        std::collections::HashMap::<String, String>::new(),
        1i32,
        Vec::<i32>::new(),
        1i32,
        Vec::<String>::new(),
        1i32,
        false,
    );
    let matches: Vec<AccessibleRef> = call(
        connection,
        owner,
        application.as_str(),
        "org.a11y.atspi.Collection",
        "GetMatches",
        &(rule, 1u32, 2i32, true),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_focused_fields")?;
    Ok(matches)
}

async fn focused_field(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
) -> NativeResult<OwnedObjectPath> {
    let matches = focused_matches(connection, owner, application).await?;
    unique_focused_field(owner, &matches)
}

fn unique_focused_field(owner: &str, matches: &[AccessibleRef]) -> NativeResult<OwnedObjectPath> {
    let [(field_owner, field)] = matches else {
        crate::trace::record(
            serde_json::json!({
                "kind": "ibus_native_document", "stage": "focused_field_lookup",
                "candidates": matches.len().min(2),
            })
            .to_string(),
        );
        return Err("native_ambiguous_field");
    };
    if field_owner != owner || field.as_str() == "/org/a11y/atspi/null" {
        return Err("native_field_peer");
    }
    Ok(field.clone())
}

pub(super) async fn read_bound(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    with_hint_geometry: bool,
) -> NativeResult<NativeSnapshot> {
    read_bound_for(
        connection,
        identity,
        DocumentRead::ordinary(with_hint_geometry),
    )
    .await
}

pub(super) async fn read_bound_for(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    read: DocumentRead<'_>,
) -> NativeResult<NativeSnapshot> {
    if connection.server_guid().as_str() != identity.bus {
        return Err("native_field_peer");
    }
    let (application, field) = futures_lite::future::zip(
        application_for_pid(connection, identity.desktop.pid),
        focused_field(connection, &identity.owner, &identity.application),
    )
    .await;
    if application? != (identity.owner.clone(), identity.application.clone())
        || field? != identity.field
    {
        return Err("native_field_peer");
    }
    snapshot_for(connection, identity, read).await
}

// The two-argument ABI works with AT-SPI 2.44 and newer registries. The
// optional application argument was added later; older registries can return
// an empty reply without registering it. The exact peer/path match above
// continues to constrain which notifications may wake this binding.
pub(super) fn text_event_registration(event: &'static str) -> (&'static str, Vec<String>) {
    (event, Vec::new())
}

pub(super) async fn observe_text_changes(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<super::observer::Changes> {
    observe_field_changes(connection, identity, false).await
}

pub(super) async fn observe_expansion(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<super::observer::Changes> {
    observe_field_changes(connection, identity, true).await
}

async fn observe_field_changes(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    expansion: bool,
) -> NativeResult<super::observer::Changes> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(
            zbus::names::BusName::try_from(identity.owner.as_str())
                .map_err(|_| "native_signal_sender")?,
        )
        .path(
            zbus::ObjectPath::try_from(identity.field.as_str())
                .map_err(|_| "native_signal_path")?,
        )
        .interface("org.a11y.atspi.Event.Object")
        .member(if expansion {
            "StateChanged"
        } else {
            "TextChanged"
        });
    let rule = if expansion {
        rule.arg(0, "expanded")
    } else {
        rule
    };
    let events = zbus::MessageStream::for_match_rule(
        rule.build().map_err(|_| "native_signal_argument")?,
        connection,
        std::num::NonZeroUsize::new(8),
    )
    .await
    .map_err(|_| "native_signal_subscribe")?;
    let events = super::observer::Changes::listen(events);
    // Register on the adapter's own retained connection, as select_exact does.
    // No external observer or test flag is needed to activate the bridge.
    call(
        connection,
        REGISTRY,
        "/org/a11y/atspi/registry",
        REGISTRY,
        "RegisterEvent",
        &text_event_registration(if expansion {
            "object:state-changed:expanded"
        } else {
            "object:text-changed"
        }),
    )
    .await?;
    Ok(events)
}

async fn selected_range(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<Option<(i32, i32)>> {
    if selections(connection, identity).await? != 1 {
        return Ok(None);
    }
    let range = call(
        connection,
        &identity.owner,
        identity.field.as_str(),
        TEXT,
        "GetSelection",
        &(0i32,),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_selected_range")?;
    Ok(Some(range))
}

pub(super) async fn select_exact(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    expected: &SurroundingTextSnapshot,
    range: (i32, i32),
) -> NativeResult<()> {
    select_exact_for(
        connection,
        identity,
        expected,
        range,
        SelectionRead::Document,
    )
    .await
}

#[derive(Clone, Copy)]
pub(super) enum SelectionRead<'a> {
    Document,
    RecordedPair(&'a (dyn Fn() -> bool + Sync)),
    ToolkitEntry(&'a (dyn Fn() -> bool + Sync)),
}

impl<'a> SelectionRead<'a> {
    fn live_check(self) -> Option<&'a (dyn Fn() -> bool + Sync)> {
        match self {
            Self::Document => None,
            Self::RecordedPair(check) | Self::ToolkitEntry(check) => Some(check),
        }
    }

    fn document(self) -> DocumentRead<'a> {
        match self {
            Self::Document | Self::RecordedPair(_) => DocumentRead::Text,
            Self::ToolkitEntry(_) => DocumentRead::ToolkitEntry,
        }
    }
}

// Signals are only wakeups. A false result still requires a new range read.
async fn first_selection_matches(
    mut events: zbus::MessageStream,
    first: impl std::future::Future<Output = NativeResult<bool>>,
) -> NativeResult<bool> {
    // An undrained stream stalls every method reply on this connection.
    // Writer can emit *two* changes before the first AddSelection reply.
    // Keep serving the bounded stream until the read (or its one wakeup)
    // finishes. Nothing survives cancellation or the caller's deadline.
    let changed = event_listener::Event::new();
    let wake = changed.listen();
    let check = async {
        let matches = first.await?;
        if !matches {
            wake.await;
        }
        Ok(matches)
    };
    futures_lite::future::or(check, drain_selection(&mut events, Some(&changed))).await
}

async fn drain_selection<T>(
    events: &mut zbus::MessageStream,
    wake: Option<&event_listener::Event>,
) -> NativeResult<T> {
    loop {
        crate::context_admission::next_ordered_message(std::pin::Pin::new(&mut *events))
            .await
            .ok_or("native_selection_stream_closed")?
            .map_err(|_| "native_selection_stream_error")?;
        if let Some(changed) = wake {
            changed.notify(1);
        }
        futures_lite::future::yield_now().await;
    }
}

pub(super) async fn select_exact_for(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    expected: &SurroundingTextSnapshot,
    range: (i32, i32),
    read: SelectionRead<'_>,
) -> NativeResult<()> {
    prepare_exact_range(connection, identity, expected, range, read)
        .await?
        .select()
        .await
}

// Only the current request may consume this subscription. This read-only
// preflight owns no edit. Keep the final live check next to AddSelection.
pub(super) struct PreparedRange<'a> {
    events: zbus::MessageStream,
    connection: &'a Connection,
    identity: &'a NativeFieldIdentity,
    expected: &'a SurroundingTextSnapshot,
    range: (i32, i32),
    read: SelectionRead<'a>,
}

pub(super) async fn prepare_exact_range<'a>(
    connection: &'a Connection,
    identity: &'a NativeFieldIdentity,
    expected: &'a SurroundingTextSnapshot,
    range: (i32, i32),
    read: SelectionRead<'a>,
) -> NativeResult<PreparedRange<'a>> {
    let verify_source = async || {
        if &snapshot_for(connection, identity, read.document())
            .await?
            .snapshot
            != expected
        {
            return Err("native_source_changed");
        }
        Ok(())
    };
    let after_registration = matches!(read, SelectionRead::ToolkitEntry(_));
    if !after_registration {
        verify_source().await?;
    }
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(
            zbus::names::BusName::try_from(identity.owner.as_str())
                .map_err(|_| "native_signal_sender")?,
        )
        .path(
            zbus::ObjectPath::try_from(identity.field.as_str())
                .map_err(|_| "native_signal_path")?,
        )
        .interface("org.a11y.atspi.Event.Object")
        .member("TextSelectionChanged")
        .build()
        .map_err(|_| "native_signal_member")?;
    let mut events =
        zbus::MessageStream::for_match_rule(rule, connection, std::num::NonZeroUsize::new(1))
            .await
            .map_err(|_| "native_signal_subscribe")?;
    let register = async {
        // This connection registers its own event interest; an external test
        // listener must never be a production precondition. Disconnect removes it.
        let _ = call(
            connection,
            REGISTRY,
            "/org/a11y/atspi/registry",
            REGISTRY,
            "RegisterEvent",
            &text_event_registration("object:text-selection-changed"),
        )
        .await?;
        // A ToolkitEntry can lose focus or change roles during registration
        // without an IBus notification. Keep its one native read next to
        // AddSelection, before the final synchronous lease check.
        if after_registration {
            verify_source().await?;
        }
        Ok(())
    };
    // A notification before issuance can never acknowledge this selection.
    futures_lite::future::or(register, drain_selection(&mut events, None)).await?;
    Ok(PreparedRange {
        events,
        connection,
        identity,
        expected,
        range,
        read,
    })
}

impl PreparedRange<'_> {
    pub(super) async fn select(self) -> NativeResult<()> {
        let Self {
            events,
            connection,
            identity,
            expected,
            range,
            read,
        } = self;
        let matched = first_selection_matches(events, async {
            if let Some(original_is_live) = read.live_check() {
                if !original_is_live() {
                    return Err("firefox_pair_source_changed");
                }
            }
            let accepted: bool = call(
                connection,
                &identity.owner,
                identity.field.as_str(),
                TEXT,
                "AddSelection",
                &range,
            )
            .await?
            .body()
            .deserialize()
            .map_err(|_| "native_selection_reply")?;
            if !accepted {
                return Err("native_selection_rejected");
            }
            Ok(selected_range(connection, identity).await? == Some(range))
        })
        .await?;
        if !matched && selected_range(connection, identity).await? != Some(range) {
            return Err("native_selection_mismatch");
        }
        verify_selected_range(connection, identity, expected, range, read).await
    }
}

pub(super) async fn verify_selected_range(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    expected: &SurroundingTextSnapshot,
    range: (i32, i32),
    read: SelectionRead<'_>,
) -> NativeResult<()> {
    read.document()
        .recheck_state(connection, &identity.owner, identity.field.as_str())
        .await?;
    // Gecko returns an empty string if the requested end is past the
    // field. Read its exact length, and reject a newly appended suffix.
    let end = match read {
        SelectionRead::Document => MAX_DOCUMENT_CHARS,
        SelectionRead::RecordedPair(_) | SelectionRead::ToolkitEntry(_) => {
            expected.text.chars().count() as i32
        }
    };
    let actual: String = call(
        connection,
        &identity.owner,
        identity.field.as_str(),
        TEXT,
        "GetText",
        &(0i32, end),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_selected_text")?;
    if actual != expected.text
        || read.live_check().is_some()
            && (property(
                connection,
                &identity.owner,
                identity.field.as_str(),
                "CharacterCount",
            )
            .await?
                != end
                || selected_range(connection, identity).await? != Some(range))
    {
        return Err("native_selected_source_changed");
    }
    if read.live_check().is_some() {
        let owner = &identity.owner;
        let (field, state) = futures_lite::future::zip(
            read.document().recheck_focus(connection, identity),
            read.document()
                .recheck_state(connection, owner, identity.field.as_str()),
        )
        .await;
        if field? != identity.field {
            return Err("native_field_changed");
        }
        state?;
    }
    Ok(())
}
