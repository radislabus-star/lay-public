use super::*;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
struct Document {
    text: String,
    state_words: Vec<u32>,
    html_tag: Option<String>,
    search_line: Option<String>,
    on_search_line: Option<fn(&mut Document)>,
    point_case: &'static str,
    point_reads: usize,
    cold_attributes: u8,
    codepoint_reads: usize,
    change_on_probe: bool,
    caret: i32,
    selected: i32,
    field: OwnedObjectPath,
    private: bool,
    hold_geometry: bool,
    hold_text: bool,
    geometry_calls: u32,
    private_text_reads: u32,
    text_reads: u32,
    changes_after_text: u32,
    private_after_change: bool,
    field_after_change: bool,
    writer_parent_role: Option<u32>,
}

struct Text(Arc<Mutex<Document>>);

#[zbus::interface(name = "org.a11y.atspi.Text")]
impl Text {
    fn get_string_at_offset(&self, offset: i32, granularity: u32) -> (String, i32, i32) {
        let mut d = self.0.lock().unwrap();
        if granularity == 3 {
            if let Some(change) = d.on_search_line.take() {
                change(&mut d);
            }
        }
        let line = d.search_line.as_ref().unwrap();
        match (offset, granularity) {
            (0, 3) => (line.clone(), 0, line.chars().count() as i32),
            (_, 0) => {
                let ch = line.chars().nth(offset as usize);
                (
                    ch.into_iter().collect(),
                    offset,
                    offset + i32::from(ch.is_some()),
                )
            }
            _ => panic!("unexpected range"),
        }
    }

    fn get_character_at_offset(&self, offset: i32) -> i32 {
        let mut d = self.0.lock().unwrap();
        d.codepoint_reads += 1;
        let value = d.text.chars().nth(offset as usize).map_or(-1, |c| c as i32);
        if d.change_on_probe {
            d.text.push('x');
        }
        value
    }

    #[zbus(property)]
    fn character_count(&self) -> i32 {
        let mut d = self.0.lock().unwrap();
        let count = d.text.chars().count() as i32;
        // Return a short count once. The next GetText sees the full line again.
        if d.point_case == "search_right_before_read" && count == d.caret {
            d.text.push('я');
        }
        // The metadata reply can race a same-object change of input type.
        if d.text_reads == 3 && count == d.caret {
            match d.point_case {
                "late_count_type_after" => d.html_tag = Some("textarea".into()),
                "late_count_moved_after" => d.field = "/other".try_into().unwrap(),
                _ => {}
            }
        }
        count
    }

    #[zbus(property)]
    fn caret_offset(&self) -> i32 {
        self.0.lock().unwrap().caret
    }

    async fn get_text(&self, start: i32, end: i32) -> String {
        while self.0.lock().unwrap().hold_text {
            async_io::Timer::after(Duration::from_millis(1)).await;
        }
        let mut state = self.0.lock().unwrap();
        if state.private {
            state.private_text_reads += 1;
        }
        let text = state
            .text
            .chars()
            .skip(start as usize)
            .take((end - start) as usize)
            .collect();
        state.text_reads += 1;
        if state.point_case == "delayed_moved" && state.point_reads == 1 && state.text_reads == 2 {
            state.field = "/other".try_into().unwrap();
        }
        // The first post-hit reply is still the exact old prefix. On the
        // next GetText the provider catches up before the closing count.
        if state.point_reads == 1 && state.point_case.starts_with("delayed_torn_") {
            if state.text_reads == 3 {
                state.text = state.search_line.clone().unwrap();
                match state.point_case {
                    "delayed_torn_restore_selection" => state.selected = 1,
                    "delayed_torn_restore_caret" => state.caret -= 1,
                    "delayed_torn_restore_length" => state.text.clear(),
                    "delayed_torn_deadline" => state.hold_text = true,
                    "delayed_torn_private" => state.private = true,
                    "delayed_torn_moved" => state.field = "/other".try_into().unwrap(),
                    "delayed_torn_selection" => state.selected = 1,
                    "delayed_torn_type" => state.search_line = None,
                    "delayed_torn_caret" => state.caret -= 1,
                    "delayed_torn_prefix" => state.text = state.text.replacen('п', "с", 1),
                    "delayed_torn_size" => {
                        state.text.pop();
                    }
                    _ => {}
                }
            } else if state.text_reads == 4 && state.point_case == "delayed_torn_twice" {
                state.text.push('х');
            }
        }
        if state.point_case == "search_right_returns" {
            state.text.push('я');
        }
        if state.changes_after_text > 0 {
            state.changes_after_text -= 1;
            state.text.push('а');
            state.caret += 1;
            if state.point_case == "retry_type" {
                state.search_line = None;
            }
            if state.private_after_change {
                state.private = true;
            }
            if state.field_after_change {
                state.field = "/other".try_into().unwrap();
            }
        }
        text
    }

    fn add_selection(&self, _start: i32, _end: i32) -> bool {
        self.0.lock().unwrap().selected += 1;
        true
    }

    fn get_n_selections(&self) -> i32 {
        self.0.lock().unwrap().selected
    }

    fn get_selection(&self, index: i32) -> (i32, i32) {
        assert_eq!(index, 0);
        (1, self.0.lock().unwrap().caret)
    }

    async fn get_character_extents(&self, _offset: i32, _coord: u32) -> (i32, i32, i32, i32) {
        self.0.lock().unwrap().geometry_calls += 1;
        while self.0.lock().unwrap().hold_geometry {
            async_io::Timer::after(Duration::from_millis(1)).await;
        }
        (67, 285, 11, 21)
    }
}

struct Component(Arc<Mutex<Document>>);

#[zbus::interface(name = "org.a11y.atspi.Component")]
impl Component {
    fn get_extents(&self, coord: u32) -> ((i32, i32, i32, i32),) {
        assert_eq!(coord, 0);
        match self.0.lock().unwrap().point_case {
            "empty_bounds" => ((10, 12, 0, 21),),
            "overflow" => ((i32::MAX, 12, 12, 21),),
            _ => ((-70, 30, 101, 22),),
        }
    }

    fn get_accessible_at_point(&self, x: i32, y: i32, coord: u32) -> (AccessibleRef,) {
        assert_eq!((x, y, coord), (-20, 41, 0));
        let mut d = self.0.lock().unwrap();
        d.point_reads += 1;
        let mut owner = ":1.1";
        let mut field = "/field";
        if d.point_case != "stale"
            && !d.point_case.starts_with("delayed_")
            && !d.point_case.starts_with("late_count_")
        {
            d.text = d.search_line.clone().unwrap();
        }
        match d.point_case {
            "retry" | "retry_type" | "retry_twice" | "retry_private" | "retry_moved" => {
                // CharacterCount catches up during GetText, not during the hit.
                assert_eq!(d.text.pop(), Some('а'));
                d.caret -= 1;
                d.changes_after_text = if d.point_case == "retry_twice" { 2 } else { 1 };
                d.private_after_change = d.point_case == "retry_private";
                d.field_after_change = d.point_case == "retry_moved";
            }
            "peer" => owner = ":1.2",
            "hit" => field = "/other",
            "moved" => d.field = "/other".try_into().unwrap(),
            "private" => d.private = true,
            "selection" => d.selected = 1,
            "caret" | "delayed_caret" => d.caret -= 1,
            "delayed_changed" => d.text = "привет проб".into(),
            "changed" => {
                d.text.push('а');
                d.caret += 1;
            }
            "blur" => d.state_words[0] &= !(1 << 12),
            "role" => d.html_tag = None,
            _ => {}
        }
        ((owner.to_owned(), field.try_into().unwrap()),)
    }
}

struct Accessible(Arc<Mutex<Document>>);

struct DocumentParent(Arc<Mutex<Document>>);

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl DocumentParent {
    fn get_role(&self) -> u32 {
        self.0.lock().unwrap().writer_parent_role.unwrap_or(39)
    }
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Accessible {
    #[zbus(property)]
    fn parent(&self) -> AccessibleRef {
        (":1.1".into(), "/parent".try_into().unwrap())
    }

    fn get_attributes(&self) -> std::collections::HashMap<String, String> {
        let mut d = self.0.lock().unwrap();
        // A third short, internally consistent reply has already closed.
        // Only a new metadata request can observe a later publication.
        if d.point_case.starts_with("late_count_") && d.point_reads == 1 && d.text_reads == 3 {
            d.text = d.search_line.clone().unwrap();
            match d.point_case {
                "late_count_selection" => d.selected = 1,
                "late_count_caret" => d.caret -= 1,
                "late_count_type" => d.html_tag = None,
                "late_count_private" => d.private = true,
                "late_count_prefix" => d.text = d.text.replacen('п', "с", 1),
                "late_count_size" => d.text.push('х'),
                "late_count_deadline" => d.hold_text = true,
                _ => {}
            }
        }
        // Publish after the first post-hit read has returned the short value.
        if d.point_case.starts_with("delayed_")
            && !d.point_case.starts_with("delayed_torn_")
            && d.point_reads == 1
            && d.text_reads == 2
        {
            d.text = d.search_line.clone().unwrap();
            match d.point_case {
                "delayed_private" => d.private = true,
                "delayed_selection" => d.selected = 1,
                _ => {}
            }
        }
        // A subsequent read cannot erase an intervening contradiction.
        if d.point_reads == 1
            && d.text_reads == 3
            && d.point_case.starts_with("delayed_torn_restore_")
        {
            d.text = d.search_line.clone().unwrap();
            d.selected = 0;
            d.caret = d.text.chars().count() as i32;
        }
        if d.cold_attributes != 0 {
            d.cold_attributes -= 1;
            return Default::default();
        }
        let tag = d.html_tag.clone().unwrap_or_default();
        if d.search_line.is_some() {
            return [
                ("tag".into(), tag),
                ("text-input-type".into(), "search".into()),
            ]
            .into();
        }
        [("tag".into(), tag), ("xml-roles".into(), "textbox".into())].into()
    }

    fn get_children(&self) -> Vec<AccessibleRef> {
        Vec::new()
    }

    fn get_state(&self) -> Vec<u32> {
        self.0.lock().unwrap().state_words.clone()
    }

    fn get_role(&self) -> u32 {
        let d = self.0.lock().unwrap();
        if d.private {
            40
        } else if d.html_tag.is_some() {
            79
        } else if d.writer_parent_role.is_some() {
            73
        } else {
            61
        }
    }
}

struct Collection(Arc<Mutex<Document>>);

#[derive(Default)]
struct LayoutRoot {
    collection: bool,
    children: Vec<AccessibleRef>,
}

struct LayoutApplication(Arc<Mutex<LayoutRoot>>);

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl LayoutApplication {
    fn get_interfaces(&self) -> Vec<String> {
        let mut names = vec![ACCESSIBLE.into(), "org.a11y.atspi.Application".into()];
        if self.0.lock().unwrap().collection {
            names.push("org.a11y.atspi.Collection".into());
        }
        names
    }

    fn get_children(&self) -> Vec<AccessibleRef> {
        self.0.lock().unwrap().children.clone()
    }
}

type MatchRule = (
    Vec<i32>,
    i32,
    std::collections::HashMap<String, String>,
    i32,
    Vec<i32>,
    i32,
    Vec<String>,
    i32,
    bool,
);

#[zbus::interface(name = "org.a11y.atspi.Collection")]
impl Collection {
    fn get_matches(
        &self,
        _rule: MatchRule,
        _order: u32,
        _count: i32,
        _traverse: bool,
    ) -> Vec<AccessibleRef> {
        vec![(":1.1".into(), self.0.lock().unwrap().field.clone())]
    }
}

fn peer() -> (
    Connection,
    Connection,
    NativeFieldIdentity,
    Arc<Mutex<Document>>,
) {
    let document = Arc::new(Mutex::new(Document {
        text: "пров".into(),
        state_words: vec![(1 << 7) | (1 << 12), 0],
        html_tag: None,
        search_line: None,
        on_search_line: None,
        point_case: "",
        point_reads: 0,
        cold_attributes: 0,
        codepoint_reads: 0,
        change_on_probe: false,
        caret: 4,
        selected: 0,
        field: "/field".try_into().unwrap(),
        private: false,
        hold_geometry: true,
        hold_text: false,
        geometry_calls: 0,
        private_text_reads: 0,
        text_reads: 0,
        changes_after_text: 0,
        private_after_change: false,
        field_after_change: false,
        writer_parent_role: None,
    }));
    let shared = document.clone();
    let (server_socket, client_socket) = std::os::unix::net::UnixStream::pair().unwrap();
    let guid = zbus::Guid::generate();
    let server = std::thread::spawn(move || {
        zbus::block_on(
            zbus::connection::Builder::unix_stream(server_socket)
                .server(guid)
                .p2p()
                .serve_at("/field", Component(shared.clone()))
                .serve_at("/field", Text(shared.clone()))
                .serve_at("/field", Accessible(shared.clone()))
                .serve_at("/parent", DocumentParent(shared.clone()))
                .serve_at("/application", Collection(shared))
                .build(),
        )
        .unwrap()
    });
    let client = zbus::block_on(
        zbus::connection::Builder::unix_stream(client_socket)
            .p2p()
            .build(),
    )
    .unwrap();
    let server = server.join().unwrap();
    let identity = NativeFieldIdentity {
        desktop: FocusedWindow {
            identity: "geometry-test".into(),
            pid: 1,
        },
        bus: client.server_guid().to_string(),
        owner: ":1.1".into(),
        application: "/application".try_into().unwrap(),
        field: "/field".try_into().unwrap(),
    };
    (server, client, identity, document)
}

struct ManualApplication {
    toolkit: &'static str,
    version: Option<&'static str>,
}

#[zbus::interface(name = "org.a11y.atspi.Application")]
impl ManualApplication {
    #[zbus(property)]
    fn toolkit_name(&self) -> &str {
        self.toolkit
    }

    #[zbus(property)]
    fn version(&self) -> zbus::fdo::Result<&str> {
        self.version
            .ok_or_else(|| zbus::fdo::Error::UnknownProperty("Version".into()))
    }
}

struct MalformedManualApplication;

#[zbus::interface(name = "org.a11y.atspi.Application")]
impl MalformedManualApplication {
    #[zbus(property)]
    fn toolkit_name(&self) -> &str {
        "gtk"
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
}

async fn verify_fixture_selection(
    server: &Connection,
    client: &Connection,
    identity: &NativeFieldIdentity,
    expected_properties: &[&str],
) -> NativeResult<Option<(u32, u32)>> {
    use futures_lite::{future::poll_once, StreamExt};

    let mut requests = zbus::MessageStream::from(server);
    let snapshot = SurroundingTextSnapshot::new("пров".into(), 4, 1);
    let result = super::super::bounded(
        Instant::now() + Duration::from_secs(2),
        verify_manual_selection_for(client, identity, &snapshot),
    )
    .await;
    let mut properties = Vec::new();
    let mut read_range = false;
    while let Some(Some(message)) = poll_once(requests.next()).await {
        let message = message.unwrap();
        let header = message.header();
        let path = header.path().unwrap().as_str();
        let method = header.member().unwrap().as_str();
        if path == identity.field.as_str() {
            read_range |= method == "GetSelection";
            continue;
        }
        assert!(
            read_range,
            "application properties were requested before the range"
        );
        assert_eq!(path, identity.application.as_str());
        assert_eq!(header.destination().unwrap().as_str(), identity.owner);
        assert_eq!(
            header.interface().unwrap().as_str(),
            "org.freedesktop.DBus.Properties"
        );
        assert_eq!(
            method, "Get",
            "manual selection application property request"
        );
        let (interface, property): (String, String) = message.body().deserialize().unwrap();
        assert_eq!(interface, "org.a11y.atspi.Application");
        properties.push(property);
    }
    assert_eq!(properties, expected_properties);
    result
}

struct ChangingRegistry(Arc<Mutex<Document>>, &'static str);

#[zbus::interface(name = "org.a11y.atspi.Registry")]
impl ChangingRegistry {
    async fn register_event(
        &self,
        event: &str,
        _properties: Vec<String>,
        #[zbus(connection)] connection: &Connection,
    ) {
        assert_eq!(event, "object:text-selection-changed");
        if matches!(self.1, "burst" | "burst_unfocus") {
            // The one-message stream already exists. Queue field signals
            // ahead of the RegisterEvent reply on this exact connection.
            for _ in 0..16 {
                let signal = zbus::Message::signal(
                    "/field",
                    "org.a11y.atspi.Event.Object",
                    "TextSelectionChanged",
                )
                .sender(":1.1")
                .build(&())
                .unwrap();
                connection.send(&signal).await.unwrap();
            }
        }
        futures_lite::future::yield_now().await;
        let mut d = self.0.lock().unwrap();
        match self.1 {
            "unfocus" | "burst_unfocus" => d.state_words[0] &= !(1 << 12),
            "role" => d.writer_parent_role = Some(39),
            "other" => d.field = "/other".try_into().unwrap(),
            "rewrite" => d.text = "свой".into(),
            "stable" | "burst" => (),
            _ => unreachable!(),
        }
        d.point_case = "registered";
    }
}

#[test]
fn xrdp_entry_preflight_never_selects_and_revoked_source_cannot_issue() {
    use std::sync::atomic::{AtomicBool, Ordering};
    for phase in ["cancel", "revoke", "issue"] {
        let (server, client, identity, document) = peer();
        let root = LayoutRoot {
            collection: true,
            children: Vec::new(),
        };
        zbus::block_on(async {
            let objects = server.object_server();
            assert!(objects
                .at(
                    "/application",
                    LayoutApplication(Arc::new(Mutex::new(root))),
                )
                .await
                .unwrap()
                .is_none());
            assert!(objects
                .at(
                    "/org/a11y/atspi/registry",
                    ChangingRegistry(document.clone(), "stable"),
                )
                .await
                .unwrap()
                .is_none());
            let snapshot = SurroundingTextSnapshot::new("пров".into(), 4, 4);
            let live = AtomicBool::new(true);
            let check = || live.load(Ordering::Acquire);
            let current = super::super::bounded(
                Instant::now() + Duration::from_secs(2),
                prepare_exact_range(
                    &client,
                    &identity,
                    &snapshot,
                    (1, 4),
                    SelectionRead::ToolkitEntry(&check),
                ),
            )
            .await
            .unwrap();
            assert_eq!(document.lock().unwrap().selected, 0);
            if phase == "cancel" {
                drop(current);
            } else {
                live.store(phase == "issue", Ordering::Release);
                let result = super::super::bounded(
                    Instant::now() + Duration::from_secs(2),
                    current.select(),
                )
                .await;
                assert_eq!(
                    result,
                    if phase == "issue" {
                        Ok(())
                    } else {
                        Err("firefox_pair_source_changed")
                    }
                );
            }
            assert_eq!(
                document.lock().unwrap().selected,
                i32::from(phase == "issue")
            );
        });
    }
}

#[test]
fn xrdp_entry_last_observation_follows_selection_registration() {
    for (event, expected) in [
        ("unfocus", Err("native_field_state")),
        ("role", Err("gtk_entry_role")),
        ("other", Err("native_field_changed")),
        ("rewrite", Err("native_source_changed")),
        ("stable", Ok(())),
        ("burst", Ok(())),
        ("burst_unfocus", Err("native_field_state")),
    ] {
        let (server, client, identity, document) = peer();
        let root = LayoutRoot {
            collection: true,
            children: Vec::new(),
        };
        let result = zbus::block_on(async {
            let objects = server.object_server();
            assert!(objects
                .at(
                    "/application",
                    LayoutApplication(Arc::new(Mutex::new(root)))
                )
                .await
                .unwrap()
                .is_none());
            assert!(objects
                .at(
                    "/org/a11y/atspi/registry",
                    ChangingRegistry(document.clone(), event)
                )
                .await
                .unwrap()
                .is_none());
            let snapshot = SurroundingTextSnapshot::new("пров".into(), 4, 4);
            super::super::bounded(
                Instant::now() + Duration::from_secs(2),
                select_exact_for(
                    &client,
                    &identity,
                    &snapshot,
                    (1, 4),
                    SelectionRead::ToolkitEntry(&|| true),
                ),
            )
            .await
        });
        let d = document.lock().unwrap();
        assert_eq!(d.point_case, "registered", "{event} {result:?}");
        assert_eq!(
            d.selected,
            i32::from(expected.is_ok()),
            "{event} {result:?}"
        );
        assert_eq!(result, expected, "{event}");
    }
}

#[test]
fn xrdp_entry_module_requires_matching_peer_and_toolkit_major() {
    use futures_lite::{future::poll_once, StreamExt};
    use ManualEntry::*;
    for (kind, toolkit, version, expected, reads_version) in [
        (Gtk4, "GTK", Some("4.22.4"), Ok(()), true),
        (Qt6, "Qt", Some("6.10.2"), Ok(()), true),
        (Gtk3, "gtk", None, Ok(()), false),
        (Gtk4, "Qt", Some("4.2"), Err("gtk_not_entry"), false),
        (Qt6, "gtk", Some("6.2"), Err("gtk_not_entry"), false),
        (Gtk4, "gtk", Some("3.24"), Err("gtk_entry_version"), true),
        (Gtk4, "GTK", Some("4.1."), Err("gtk_entry_version"), true),
        (Qt6, "Qt", Some("5.15.3"), Err("gtk_entry_version"), true),
        (Qt6, "Qt", Some("6.7x"), Err("gtk_entry_version"), true),
        (Qt6, "Qt", Some("6."), Err("gtk_entry_version"), true),
        (Qt6, "Qt", None, Err("native_rpc"), true),
    ] {
        let (server, client, identity, document) = peer();
        zbus::block_on(async {
            assert!(server
                .object_server()
                .at(
                    identity.application.as_str(),
                    ManualApplication { toolkit, version }
                )
                .await
                .unwrap()
                .is_none());
            let mut messages = zbus::MessageStream::from(&server);
            let result = super::super::bounded(
                Instant::now() + Duration::from_secs(2),
                verify_entry_toolkit(&client, &identity, kind),
            )
            .await;
            assert_eq!(result, expected, "{kind:?} {toolkit} {version:?}");
            let mut reads = Vec::new();
            while let Some(Some(message)) = poll_once(messages.next()).await {
                let message = message.unwrap();
                let header = message.header();
                assert_eq!(header.member().unwrap().as_str(), "Get");
                assert_eq!(
                    header.path().unwrap().as_str(),
                    identity.application.as_str()
                );
                assert_eq!(header.destination().unwrap().as_str(), identity.owner);
                let (interface, property): (String, String) = message.body().deserialize().unwrap();
                assert_eq!(interface, "org.a11y.atspi.Application");
                reads.push(property);
            }
            assert_eq!(
                reads,
                if reads_version {
                    vec!["ToolkitName", "Version"]
                } else {
                    vec!["ToolkitName"]
                }
            );
        });
        assert_eq!(document.lock().unwrap().text_reads, 0);
    }
}

#[test]
fn xrdp_entry_rechecks_complete_field_state_before_text() {
    let (_server, client, identity, document) = peer();
    for (bits, private, paragraph, expected) in [
        (vec![(1 << 7) | (1 << 12)], false, false, "native_states"),
        (
            vec![(1 << 7) | (1 << 12), 1 << 11],
            false,
            false,
            "native_field_state",
        ),
        (vec![1 << 7, 0], false, false, "native_field_state"),
        (
            vec![(1 << 7) | (1 << 12), 0],
            true,
            false,
            "native_private_or_terminal",
        ),
        (vec![(1 << 7) | (1 << 12), 0], false, true, "gtk_entry_role"),
    ] {
        {
            let mut d = document.lock().unwrap();
            d.state_words = bits;
            d.private = private;
            d.writer_parent_role = paragraph.then_some(39);
        }
        let result = zbus::block_on(super::super::bounded(
            Instant::now() + Duration::from_secs(2),
            read_text_for(&client, &identity, DocumentRead::ToolkitEntry),
        ));
        assert_eq!(result, Err(expected));
        assert_eq!(document.lock().unwrap().text_reads, 0);
    }
    for html in [false, true] {
        {
            let mut d = document.lock().unwrap();
            d.writer_parent_role = None;
            d.html_tag = html.then(|| "input".to_owned());
        }
        let result = zbus::block_on(super::super::bounded(
            Instant::now() + Duration::from_secs(2),
            read_text_for(&client, &identity, DocumentRead::ToolkitEntry),
        ));
        assert_eq!(result, Ok(("пров".into(), 4, 4)));
    }
}

#[test]
fn manual_selection_queries_only_required_application_properties() {
    let gtk_properties = &["ToolkitName", "Version"][..];
    for (toolkit, version, properties, expected) in [
        ("gtk", Some("3.2"), gtk_properties, Ok(Some((1, 4)))),
        ("GtK", Some("3.24.52"), gtk_properties, Ok(Some((1, 4)))),
        (
            "Qt",
            Some("3.2"),
            &["ToolkitName"][..],
            Err("native_manual_toolkit"),
        ),
        (
            "gtk",
            Some("4.0"),
            gtk_properties,
            Err("native_manual_toolkit"),
        ),
        ("gtk", None, gtk_properties, Err("native_rpc")),
    ] {
        let (server, client, identity, document) = peer();
        document.lock().unwrap().selected = 1;
        let result = zbus::block_on(async {
            assert!(server
                .object_server()
                .at(
                    identity.application.as_str(),
                    ManualApplication { toolkit, version },
                )
                .await
                .unwrap()
                .is_none());
            verify_fixture_selection(&server, &client, &identity, properties).await
        });
        assert_eq!(result, expected, "{toolkit} {version:?}");
        assert_eq!(
            document.lock().unwrap().text_reads,
            u32::from(result.is_ok())
        );
    }
}

#[test]
fn manual_selection_requires_properties_from_the_bound_application() {
    let (server, client, identity, document) = peer();
    zbus::block_on(async {
        assert!(server
            .object_server()
            .at(
                "/other_application",
                ManualApplication {
                    toolkit: "gtk",
                    version: Some("3.2")
                },
            )
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            verify_fixture_selection(&server, &client, &identity, &[]).await,
            Ok(None)
        );

        document.lock().unwrap().selected = 1;
        assert_eq!(
            verify_fixture_selection(&server, &client, &identity, &["ToolkitName"]).await,
            Err("native_rpc"),
        );

        assert!(server
            .object_server()
            .at(identity.application.as_str(), MalformedManualApplication)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            verify_fixture_selection(&server, &client, &identity, &["ToolkitName", "Version"])
                .await,
            Err("native_manual_toolkit"),
        );
    });
    assert_eq!(document.lock().unwrap().text_reads, 0);
}

#[test]
fn layout_metadata_selects_one_owned_field_without_document_reads() {
    let (server, client, identity, document) = peer();
    let root = Arc::new(Mutex::new(LayoutRoot::default()));
    let child = (identity.owner.clone(), identity.field.clone());
    let other: OwnedObjectPath = "/other".try_into().unwrap();
    document.lock().unwrap().field = other.clone();
    zbus::block_on(async {
        server
            .object_server()
            .at("/application", LayoutApplication(root.clone()))
            .await
            .unwrap();
        server
            .object_server()
            .at("/other", Accessible(document.clone()))
            .await
            .unwrap();
        let discover =
            || empty_layout::focused(&client, &identity.owner, &identity.application, false);
        // The real GTK4 confirmation entry has 18 nodes including the root.
        let zenity = empty_layout::visible_editor_executable("/usr/bin/zenity".as_ref());
        for path in [
            "/tmp/zenity",
            "/usr/bin/zenity-helper",
            "/usr/bin/zenity (deleted)",
        ] {
            assert!(!empty_layout::visible_editor_executable(path.as_ref()));
        }
        let editor =
            || empty_layout::focused(&client, &identity.owner, &identity.application, zenity);
        let gesture = || {
            empty_layout::focused_for(
                &client,
                &identity.owner,
                &identity.application,
                zenity,
                FieldQuery::ToolkitEntry,
            )
        };
        root.lock().unwrap().children = vec![child.clone()];
        assert_eq!(discover().await.unwrap(), identity.field);
        for children in [
            vec![],
            vec![child.clone(), (identity.owner.clone(), other.clone())],
            vec![child.clone(), child.clone()],
            vec![(":1.2".into(), identity.field.clone())],
            vec![(identity.owner.clone(), identity.application.clone())],
            vec![child.clone(); 17],
        ] {
            root.lock().unwrap().children = children;
            assert!(discover().await.is_err());
        }
        let inactive = Arc::new(Mutex::new(document.lock().unwrap().clone()));
        inactive.lock().unwrap().state_words = vec![0, 0];
        let mut siblings = Vec::new();
        for i in 0..16 {
            let path: OwnedObjectPath = format!("/hidden{i}").try_into().unwrap();
            server
                .object_server()
                .at(path.clone(), Accessible(inactive.clone()))
                .await
                .unwrap();
            siblings.push((identity.owner.clone(), path));
        }
        let visible = (1 << 25) | (1 << 30);
        document.lock().unwrap().state_words[0] |= visible;
        siblings.push(child.clone());
        root.lock().unwrap().children = siblings.clone();
        assert_eq!(discover().await, Err("native_tree_limit"));
        assert_eq!(editor().await.unwrap(), identity.field);
        assert_eq!(gesture().await.unwrap(), identity.field);
        document.lock().unwrap().state_words[0] &= !visible;
        assert_eq!(editor().await, Err("native_field_state"));
        assert_eq!(gesture().await, Err("native_field_state"));
        document.lock().unwrap().state_words[0] |= visible;
        for (extra, expected) in [
            (siblings[0].clone(), "native_field_peer"),
            ((":1.2".into(), other.clone()), "native_field_peer"),
            (
                (identity.owner.clone(), other.clone()),
                "native_ambiguous_field",
            ),
        ] {
            let mut children = siblings.clone();
            children.push(extra);
            root.lock().unwrap().children = children;
            assert_eq!(editor().await, Err(expected));
            assert_eq!(gesture().await, Err(expected));
        }
        root.lock().unwrap().children = vec![child.clone(); 256];
        assert_eq!(editor().await, Err("native_tree_limit"));
        assert_eq!(gesture().await, Err("native_tree_limit"));
        // A Collection peer returns its own field, even when the hierarchy
        // disagrees. A malformed reply must never trigger a second search.
        root.lock().unwrap().children = vec![child];
        root.lock().unwrap().collection = true;
        assert_eq!(discover().await.unwrap(), other);
        assert_eq!(editor().await.unwrap(), other);
        assert_eq!(gesture().await.unwrap(), other);
        document.lock().unwrap().field = "/org/a11y/atspi/null".try_into().unwrap();
        assert!(discover().await.is_err());
        assert!(editor().await.is_err());
        assert!(gesture().await.is_err());
        assert_eq!(
            check_empty_metadata(&client, &identity).await,
            Err("native_field_not_empty")
        );
        document.lock().unwrap().caret = 0;
        assert_eq!(
            check_empty_metadata(&client, &identity).await,
            Err("native_field_not_empty")
        );
        document.lock().unwrap().text.clear();
        assert_eq!(check_empty_metadata(&client, &identity).await, Ok(()));
        root.lock().unwrap().collection = false;
        let focused = (1 << 7) | (1 << 12);
        for size in [1, 4096] {
            let mut bits = vec![0; size];
            bits[0] = focused;
            document.lock().unwrap().state_words = bits;
            assert_eq!(discover().await, Err("native_states"));
            assert_eq!(
                check_empty_metadata(&client, &identity).await,
                Err("native_states")
            );
        }
        document.lock().unwrap().state_words = vec![focused, 1 << (43 - 32)];
        assert_eq!(
            check_empty_metadata(&client, &identity).await,
            Err("native_field_state")
        );
        document.lock().unwrap().state_words = vec![focused, 0];
        document.lock().unwrap().selected = 1;
        assert_eq!(
            check_empty_metadata(&client, &identity).await,
            Err("native_field_not_empty")
        );
        document.lock().unwrap().private = true;
        assert_eq!(
            check_empty_metadata(&client, &identity).await,
            Err("native_private_or_terminal")
        );
        assert_eq!(document.lock().unwrap().text_reads, 0);
    });
}

#[test]
fn layout_only_accepts_a_lone_rich_line_break_but_never_a_glyph() {
    let (_server, client, identity, document) = peer();
    zbus::block_on(async {
        let observe = || check_empty_metadata(&client, &identity);
        for (tag, private, caret, selected) in [
            ("textarea", false, 0, 0),
            ("div", true, 0, 0),
            ("div", false, 1, 0),
            ("div", false, 0, 1),
        ] {
            {
                let mut d = document.lock().unwrap();
                d.html_tag = Some(tag.into());
                d.text = "\n".into();
                d.private = private;
                d.caret = caret;
                d.selected = selected;
            }
            assert!(observe().await.is_err());
            assert_eq!(document.lock().unwrap().codepoint_reads, 0);
        }
        {
            let mut d = document.lock().unwrap();
            d.selected = 0;
            d.cold_attributes = 1;
            d.text.clear();
        }
        assert_eq!(observe().await, Ok(()));
        assert_eq!(document.lock().unwrap().codepoint_reads, 0);
        document.lock().unwrap().text = "\n".into();
        assert_eq!(observe().await, Ok(()));
        // A newly cleared rich editor can be the first object queried.
        document.lock().unwrap().cold_attributes = 1;
        assert_eq!(observe().await, Ok(()));
        let reads = document.lock().unwrap().codepoint_reads;
        document.lock().unwrap().cold_attributes = 3;
        assert_eq!(observe().await, Err("native_field_not_empty"));
        {
            let d = document.lock().unwrap();
            assert_eq!(d.cold_attributes, 1);
            assert_eq!(d.codepoint_reads, reads);
        }
        for text in ["я", " ", "\r", "\u{200b}", "\n\n"] {
            {
                let mut d = document.lock().unwrap();
                d.cold_attributes = 1;
                d.text = text.into();
            }
            assert_eq!(observe().await, Err("native_field_not_empty"));
        }
        {
            let mut d = document.lock().unwrap();
            d.text = "\n".into();
            d.change_on_probe = true;
        }
        assert!(observe().await.is_err());
        assert_eq!(document.lock().unwrap().text_reads, 0);
    });
}

#[test]
fn native_selection_burst_cannot_block_or_substitute_the_first_reply() {
    for (count, exact) in [(2, true), (64, true), (2, false), (0, true)] {
        let (server, client, identity, document) = peer();
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .path("/field")
            .interface("org.a11y.atspi.Event.Object")
            .member("TextSelectionChanged")
            .build()
            .unwrap();
        document.lock().unwrap().selected = i32::from(exact);
        let got = zbus::block_on(async {
            let events =
                zbus::MessageStream::for_match_rule(rule, &client, std::num::NonZeroUsize::new(1))
                    .await
                    .unwrap();
            super::super::bounded(
                Instant::now() + Duration::from_millis(350),
                first_selection_matches(events, async {
                    for _ in 0..count {
                        server
                            .emit_signal(
                                None::<&str>,
                                "/field",
                                "org.a11y.atspi.Event.Object",
                                "TextSelectionChanged",
                                &(),
                            )
                            .await
                            .unwrap();
                    }
                    // A method reply is queued behind the burst on this very socket.
                    Ok(selections(&client, &identity).await? == 1)
                }),
            )
            .await
        });
        assert_eq!(got, Ok(exact), "events={count} exact={exact}");
    }
}

#[test]
fn native_document_receipt_progresses_before_the_first_engine_refresh() {
    use super::super::bounded;
    use super::super::observer::{watch_changes, Changes};
    use std::cell::Cell;

    // Create both peers outside the dispatcher that is about to be busy.
    let (server, client, identity, _) = std::thread::spawn(peer).join().unwrap();
    zbus::block_on(async {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .path("/field")
            .interface("org.a11y.atspi.Event.Object")
            .member("TextChanged")
            .build()
            .unwrap();
        let events =
            zbus::MessageStream::for_match_rule(rule, &client, std::num::NonZeroUsize::new(8))
                .await
                .unwrap();
        assert_eq!(events.max_queued().get(), 8);
        let changes = Changes::listen(events);
        // Initial registration can yield a burst before its reply. No engine
        // refresh is being polled and signal payloads contain no field data.
        let count = async_io::block_on(bounded(
            Instant::now() + Duration::from_millis(250),
            async {
                for _ in 0..64 {
                    server
                        .emit_signal(
                            None::<&str>,
                            "/field",
                            "org.a11y.atspi.Event.Object",
                            "TextChanged",
                            &(),
                        )
                        .await
                        .unwrap();
                }
                selections(&client, &identity).await
            },
        ))
        .unwrap();
        assert_eq!(count, 0);
        let calls = Cell::new(0);
        bounded(Instant::now() + Duration::from_millis(250), async {
            watch_changes(changes, || {
                calls.set(calls.get() + 1);
                std::future::ready(false)
            })
            .await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(calls.get(), 1);
    });
}

#[test]
fn native_document_event_burst_keeps_read_receipts_live_while_engine_is_busy() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let (server, client, identity, document) = peer();
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .path("/field")
        .interface("org.a11y.atspi.Event.Object")
        .member("TextChanged")
        .build()
        .unwrap();
    let events = zbus::block_on(zbus::MessageStream::for_match_rule(
        rule,
        &client,
        std::num::NonZeroUsize::new(8),
    ))
    .unwrap();
    let busy = Arc::new(AtomicBool::new(false));
    let entered = busy.clone();
    let observer = crate::transport_task::retain(
        &client,
        super::super::observer::watch_changes(
            super::super::observer::Changes::listen(events),
            move || {
                entered.store(true, Ordering::Release);
                std::future::pending::<bool>()
            },
        ),
        "native-event-burst-regression",
    );
    let signal = || {
        server.emit_signal(
            None::<&str>,
            "/field",
            "org.a11y.atspi.Event.Object",
            "TextChanged",
            &(),
        )
    };
    let result = zbus::block_on(async {
        signal().await.unwrap();
        super::super::bounded(Instant::now() + Duration::from_millis(250), async {
            while !busy.load(Ordering::Acquire) {
                async_io::Timer::after(Duration::from_millis(1)).await;
            }
            Ok(())
        })
        .await
        .unwrap();
        // More than the wire stream capacity, while the engine-side refresh
        // remains blocked. Notifications are wakeups, never document proof.
        for _ in 0..64 {
            signal().await.unwrap();
        }
        {
            let mut actual = document.lock().unwrap();
            actual.text = "свежий".into();
            actual.caret = 6;
        }
        super::super::bounded(
            Instant::now() + Duration::from_millis(250),
            snapshot(&client, &identity, false),
        )
        .await
    });
    drop(observer);
    assert_eq!(result.unwrap().snapshot.text, "свежий");
}

#[test]
fn native_document_bus_reuses_transport_but_reads_fresh_document_data() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (_server, client, identity, document) = peer();
    let cache = NativeBusCache::default();
    let opens = AtomicUsize::new(0);
    zbus::block_on(async {
        for _ in 0..128 {
            let retained = cache
                .connect("bus-a", || async {
                    opens.fetch_add(1, Ordering::SeqCst);
                    Ok(client.clone())
                })
                .await
                .unwrap();
            assert!(std::ptr::eq(retained.server_guid(), client.server_guid()));
        }
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        let first = text_snapshot(&client, &identity, DocumentRead::Text)
            .await
            .unwrap();
        assert_eq!(first.text, "пров");
        document.lock().unwrap().text = "друг".into();
        let retained = cache
            .connect("bus-a", || async { Err("unexpected_open") })
            .await
            .unwrap();
        assert_eq!(
            text_snapshot(&retained, &identity, DocumentRead::Text)
                .await
                .unwrap()
                .text,
            "друг"
        );
    });
}

#[test]
fn native_document_bus_concurrent_openers_publish_only_one_transport() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (_server_a, client_a, _, _) = peer();
    let (_server_b, client_b, _, _) = peer();
    let cache = NativeBusCache::default();
    let opens = AtomicUsize::new(0);
    let (first, second) = zbus::block_on(futures_lite::future::zip(
        cache.connect("same-address", || async {
            opens.fetch_add(1, Ordering::SeqCst);
            futures_lite::future::yield_now().await;
            Ok(client_a.clone())
        }),
        cache.connect("same-address", || async {
            opens.fetch_add(1, Ordering::SeqCst);
            futures_lite::future::yield_now().await;
            Ok(client_b.clone())
        }),
    ));
    assert_eq!(opens.load(Ordering::SeqCst), 2);
    let first = first.unwrap();
    let second = second.unwrap();
    assert!(std::ptr::eq(first.server_guid(), second.server_guid()));
    let retained =
        zbus::block_on(cache.connect("same-address", || async { Err("unexpected_open") })).unwrap();
    assert!(std::ptr::eq(first.server_guid(), retained.server_guid()));
}

#[test]
fn native_document_bus_cancel_failure_and_old_disconnect_cannot_poison_new_transport() {
    let (_server_a, client_a, _, _) = peer();
    let (_server_b, client_b, _, _) = peer();
    let cache = NativeBusCache::default();
    assert!(
        zbus::block_on(cache.connect("bus-a", || async { Err("native_bus_connect") })).is_err()
    );
    let mut cancelled = Box::pin(cache.connect("bus-a", || async {
        let prepared = client_a.clone();
        std::future::pending::<()>().await;
        Ok(prepared)
    }));
    assert!(zbus::block_on(futures_lite::future::poll_once(cancelled.as_mut())).is_none());
    drop(cancelled);
    let first = zbus::block_on(cache.connect("bus-a", || async { Ok(client_a.clone()) })).unwrap();
    assert!(std::ptr::eq(first.server_guid(), client_a.server_guid()));
    assert!(
        zbus::block_on(cache.connect("bus-b", || async { Err("native_bus_connect") })).is_err()
    );
    let still_a =
        zbus::block_on(cache.connect("bus-a", || async { Err("unexpected_open") })).unwrap();
    assert!(std::ptr::eq(first.server_guid(), still_a.server_guid()));
    let second = zbus::block_on(cache.connect("bus-b", || async { Ok(client_b.clone()) })).unwrap();
    assert!(!std::ptr::eq(first.server_guid(), second.server_guid()));
    cache.forget(&first);
    let still_b =
        zbus::block_on(cache.connect("bus-b", || async { Err("unexpected_open") })).unwrap();
    assert!(std::ptr::eq(second.server_guid(), still_b.server_guid()));
    cache.forget(&second);
    assert!(
        zbus::block_on(cache.connect("bus-b", || async { Err("fresh_open_requested") })).is_err()
    );
}

#[test]
fn native_document_bus_same_guid_reconnect_survives_late_error_from_old_clone() {
    async fn pair(guid: zbus::Guid<'static>) -> (Connection, Connection) {
        use std::os::unix::net::UnixStream;
        use zbus::connection::Builder;
        let (server, client) = UnixStream::pair().unwrap();
        let (server, client) = futures_lite::future::zip(
            Builder::unix_stream(server).server(guid).p2p().build(),
            Builder::unix_stream(client).p2p().build(),
        )
        .await;
        (server.unwrap(), client.unwrap())
    }

    zbus::block_on(async {
        let guid = zbus::Guid::generate();
        let (_old_server, old) = pair(guid.clone()).await;
        let (_new_server, new) = pair(guid).await;
        assert_eq!(old.server_guid(), new.server_guid());
        assert!(old.unique_name().is_none() && new.unique_name().is_none());
        assert!(std::ptr::eq(old.server_guid(), old.clone().server_guid()));
        assert!(!std::ptr::eq(old.server_guid(), new.server_guid()));

        let cache = NativeBusCache::default();
        let first = cache
            .connect("same", || async { Ok(old.clone()) })
            .await
            .unwrap();
        let delayed = first.clone();
        cache.forget(&old);
        let replacement = cache
            .connect("same", || async { Ok(new.clone()) })
            .await
            .unwrap();
        assert!(std::ptr::eq(new.server_guid(), replacement.server_guid()));
        cache.forget(&delayed);
        let retained = cache
            .connect("same", || async { Err("stale_eviction") })
            .await
            .unwrap();
        assert!(std::ptr::eq(new.server_guid(), retained.server_guid()));
        cache.forget(&replacement);
        assert!(matches!(
            cache.connect("same", || async { Err("reopen") }).await,
            Err("reopen")
        ));
    });
}

#[test]
fn native_document_search_line_rechecks_a_converging_count() {
    use super::super::bounded;
    // Chrome may publish the shorter line before updating CharacterCount.
    // Keep the real first GetText (including a letter to the right).
    for (before, live) in [("ghbdtn z", "ghbdtn "), ("строка й", "строка ")] {
        let n = live.chars().count() as u32;
        let (_server, client, identity, document) = peer();
        {
            let mut d = document.lock().unwrap();
            d.html_tag = Some("input".into());
            d.text = before.to_string();
            d.caret = n as i32;
            d.search_line = Some(live.to_string());
            d.on_search_line = Some(|d| d.text = d.search_line.clone().unwrap());
        }
        let (text, count, caret) = zbus::block_on(read_text(&client, &identity)).unwrap();
        assert_eq!(
            (text.as_str(), count, caret),
            (before, n as i32 + 1, n as i32)
        );
        let cached = checked_snapshot(text, count, caret, 0).unwrap();
        let observe =
            |mode| zbus::block_on(search_snapshot(&client, &identity, cached.clone(), mode));
        // Identical field metadata in an ordinary read or a hint must not
        // confer manual Chrome authority or cause a second GetText.
        for mode in [
            DocumentRead::Text,
            DocumentRead::Hint,
            DocumentRead::InheritedLine,
        ] {
            assert_eq!(observe(mode).unwrap_err(), "native_search_changed");
            assert_eq!(document.lock().unwrap().text_reads, 1);
            let mut d = document.lock().unwrap();
            d.text = before.to_string();
            d.on_search_line = Some(|d| d.text = d.search_line.clone().unwrap());
        }
        let fresh = observe(DocumentRead::ChromeClosedWord).unwrap();
        assert_eq!(fresh, SurroundingTextSnapshot::new(live.into(), n, n));
        assert_eq!(document.lock().unwrap().text_reads, 2);
    }

    type Change = fn(&mut Document);
    let cases: &[(&str, Change, &str)] = &[
        ("real right letter", |_| (), "native_search_changed"),
        (
            "different text",
            |d| d.text = "пост ".into(),
            "native_search_changed",
        ),
        (
            "moved",
            |d| d.field = "/other".try_into().unwrap(),
            "native_field_changed",
        ),
        (
            "type",
            |d| d.html_tag = Some("textarea".into()),
            "native_field_changed",
        ),
        (
            "private",
            |d| d.private = true,
            "native_private_or_terminal",
        ),
        ("caret", |d| d.caret -= 1, "native_search_changed"),
        ("selection", |d| d.selected = 1, "native_search_changed"),
        (
            "second change",
            |d| d.changes_after_text = 1,
            "native_search_changed",
        ),
        (
            "right returns before read",
            |d| d.point_case = "search_right_before_read",
            "native_search_changed",
        ),
        (
            "right returns",
            |d| d.point_case = "search_right_returns",
            "native_search_changed",
        ),
        ("timeout", |d| d.hold_text = true, "native_deadline"),
    ];
    for &(case, change, error) in cases {
        let (_server, client, identity, document) = peer();
        {
            let mut d = document.lock().unwrap();
            d.html_tag = Some("input".into());
            d.text = "тест ".into();
            d.caret = 5;
            d.search_line = Some(
                if case == "real right letter" {
                    "тест я"
                } else {
                    "тест "
                }
                .into(),
            );
            d.on_search_line = Some(change);
        }
        let cached = SurroundingTextSnapshot::new("тест я".into(), 5, 5);
        let result = zbus::block_on(bounded(
            Instant::now() + Duration::from_millis(250),
            search_snapshot(&client, &identity, cached, DocumentRead::ChromeClosedWord),
        ));
        let mut d = document.lock().unwrap();
        d.hold_text = false;
        assert_eq!(result.unwrap_err(), error, "{case}");
        assert_eq!(d.private_text_reads, 0, "{case}");
        if case.starts_with("right returns") {
            assert_eq!((d.text.as_str(), d.caret, d.text_reads), ("тест я", 5, 1));
        }
        assert!(d.text_reads <= 1, "{case}");
    }
}

#[test]
fn native_document_search_line_requires_exact_text_and_end_witness() {
    use super::super::client_observation::{possible_search_echo, verified_search_line};
    let (_server, client, identity, document) = peer();
    let cached = SurroundingTextSnapshot::new("тест я".into(), 5, 5);
    let exact = SurroundingTextSnapshot::new("тест ".into(), 5, 5);
    assert!(possible_search_echo(&cached));
    for (s, n, anchor) in [
        ("тест ", 5, 5),
        ("тест я", 5, 4),
        ("тест як", 5, 5),
        ("тестя", 4, 4),
    ] {
        assert!(!possible_search_echo(&SurroundingTextSnapshot::new(
            s.into(),
            n,
            anchor
        )));
    }
    {
        let mut d = document.lock().unwrap();
        d.html_tag = Some("input".into());
        d.text = cached.text.clone();
        d.caret = 5;
    }
    let read = || {
        zbus::block_on(search_snapshot(
            &client,
            &identity,
            cached.clone(),
            DocumentRead::Text,
        ))
    };
    assert_eq!(read().unwrap(), cached);
    document.lock().unwrap().search_line = Some(cached.text.clone());
    assert_eq!(read().unwrap(), cached);
    document.lock().unwrap().search_line = Some(exact.text.clone());
    assert_eq!(read().unwrap(), exact);
    document.lock().unwrap().selected = 1;
    assert_eq!(read().unwrap_err(), "native_search_changed");
    document.lock().unwrap().selected = 0;
    document.lock().unwrap().private = true;
    assert_eq!(read().unwrap_err(), "native_private_or_terminal");
    for (line, start, end, ch, left, right) in [
        ("тест ", 1, 5, "", 5, 5),
        ("тест ", 0, 5, "я", 5, 6),
        ("тест ", 0, 5, "", 0, 0),
        ("тест", 0, 5, "", 5, 5),
        ("пост ", 0, 5, "", 5, 5),
        ("тест я", 0, 6, "x", 5, 6),
    ] {
        assert!(verified_search_line(
            cached.clone(),
            (line.into(), start, end),
            (ch.into(), left, right)
        )
        .is_err());
    }
}

#[test]
fn td408_search_point_rechecks_one_torn_refresh_after_the_exact_old_prefix() {
    use super::super::bounded;
    for case in [
        "delayed_torn_restore_selection",
        "delayed_torn_restore_caret",
        "delayed_torn_restore_length",
        "delayed_torn_tab",
        "delayed_torn_deadline",
        "delayed_torn_word",
        "delayed_torn_private",
        "delayed_torn_moved",
        "delayed_torn_selection",
        "delayed_torn_type",
        "delayed_torn_caret",
        "delayed_torn_prefix",
        "delayed_torn_size",
        "delayed_torn_twice",
        "late_count_tab",
        "late_count_word",
        "late_count_selection",
        "late_count_caret",
        "late_count_type",
        "late_count_type_after",
        "late_count_moved_after",
        "late_count_private",
        "late_count_prefix",
        "late_count_size",
        "late_count_deadline",
    ] {
        let (_server, client, identity, document) = peer();
        let (before, after) = if case == "late_count_tab" {
            ("привет пров", "привет проворчал ")
        } else if matches!(case, "delayed_torn_word" | "late_count_word") {
            ("новая кни", "новая книга ")
        } else {
            ("привет пров", "привет проверка ")
        };
        let end = after.chars().count() as u32;
        {
            let mut d = document.lock().unwrap();
            d.text = before.into();
            d.caret = end as i32;
            d.html_tag = Some("input".into());
            d.search_line = Some(after.into());
            d.point_case = case;
        }
        let budget = if case.ends_with("_deadline") {
            super::super::OBSERVATION_BUDGET
        } else {
            Duration::from_millis(250)
        };
        let result = zbus::block_on(bounded(
            Instant::now() + budget,
            snapshot_for(&client, &identity, DocumentRead::ChromeClosedWord),
        ));
        let mut d = document.lock().unwrap();
        d.hold_text = false;
        assert_eq!(d.private_text_reads, 0, "{case}");
        assert_eq!(d.geometry_calls, 0, "{case}");
        assert_eq!(d.point_reads, 1, "{case}");
        match case {
            "delayed_torn_tab" | "delayed_torn_word" | "late_count_tab" | "late_count_word" => {
                let observed = result.unwrap_or_else(|e| panic!("{case}: {e}"));
                assert_eq!(
                    observed.snapshot,
                    SurroundingTextSnapshot::new(after.into(), end, end),
                    "{case}"
                );
                assert_eq!(observed.hint_rect, None);
            }
            "delayed_torn_private" | "late_count_private" => {
                assert_eq!(result.err(), Some("native_private_or_terminal"))
            }
            "delayed_torn_moved"
            | "delayed_torn_type"
            | "late_count_type"
            | "late_count_type_after"
            | "late_count_moved_after" => {
                assert_eq!(result.err(), Some("native_field_changed"), "{case}")
            }
            "late_count_selection" => assert_eq!(result.err(), Some("native_selection_present")),
            "delayed_torn_deadline" | "late_count_deadline" => {
                assert_eq!(result.err(), Some("native_deadline"))
            }
            _ => assert_eq!(result.err(), Some("native_search_changed"), "{case}"),
        }
        let stopped_before_text = !matches!(
            case,
            "delayed_torn_tab"
                | "delayed_torn_word"
                | "delayed_torn_prefix"
                | "delayed_torn_twice"
                | "late_count_tab"
                | "late_count_word"
                | "late_count_prefix"
                | "late_count_caret"
                | "late_count_selection"
        );
        assert_eq!(
            d.text_reads,
            if stopped_before_text { 3 } else { 4 },
            "{case}"
        );
    }
}

#[test]
fn native_document_search_point_requires_the_same_live_complete_field() {
    use super::super::bounded;
    for case in [
        "plain",
        "other_input",
        "selected",
        "empty_bounds",
        "overflow",
        "hit",
        "peer",
        "moved",
        "private",
        "blur",
        "selection",
        "caret",
        "changed",
        "role",
        "delayed_tab",
        "delayed_word",
        "delayed_changed",
        "delayed_caret",
        "delayed_selection",
        "delayed_private",
        "delayed_moved",
        "stale",
        "retry",
        "retry_type",
        "retry_twice",
        "retry_private",
        "retry_moved",
        "tab",
        "space",
        "corrected",
    ] {
        let (_server, client, identity, document) = peer();
        let (before, after) = match case {
            "delayed_word" => ("тест сло", "тест слово "),
            "space" => ("тест слово", "тест слово "),
            "corrected" => ("дом првиет", "дом привет "),
            c if c.starts_with("retry") => ("привет пров", "привет проверка"),
            _ => ("привет пров", "привет проверка "),
        };
        let end = after.chars().count() as i32;
        {
            let mut d = document.lock().unwrap();
            d.text = before.into();
            d.caret = end;
            d.html_tag = Some("input".into());
            d.search_line = (case != "other_input").then(|| after.to_owned());
            d.point_case = case;
            if case == "selected" {
                d.selected = 1;
            }
        }
        let read = if case == "plain" {
            DocumentRead::Text
        } else {
            DocumentRead::ChromeClosedWord
        };
        let result = zbus::block_on(bounded(
            Instant::now() + Duration::from_millis(250),
            snapshot_for(&client, &identity, read),
        ));
        let d = document.lock().unwrap();
        assert_eq!(d.private_text_reads, 0, "{case}");
        assert_eq!(d.geometry_calls, 0, "{case}");
        match case {
            "tab" | "space" | "corrected" | "retry" | "delayed_tab" | "delayed_word" => {
                let observed = result.unwrap_or_else(|e| panic!("{case}: {e}"));
                assert_eq!(
                    observed.snapshot,
                    SurroundingTextSnapshot::new(after.into(), end as u32, end as u32),
                    "{case}"
                );
                assert_eq!(observed.hint_rect, None, "{case}");
            }
            "delayed_changed" | "delayed_caret" | "stale" => {
                assert_eq!(result.err(), Some("native_search_changed"), "{case}");
            }
            "delayed_selection" => {
                assert_eq!(result.err(), Some("native_selection_present"), "{case}");
            }
            "delayed_private" => {
                assert_eq!(result.err(), Some("native_private_or_terminal"), "{case}");
            }
            "delayed_moved" => {
                assert_eq!(result.err(), Some("native_field_changed"), "{case}");
            }
            _ => assert!(result.is_err(), "{case}"),
        }
        let requested = !matches!(
            case,
            "plain" | "other_input" | "selected" | "empty_bounds" | "overflow"
        );
        assert_eq!(d.point_reads, usize::from(requested), "{case}");
        match case {
            "retry" | "retry_twice" | "delayed_tab" | "delayed_word" | "delayed_selection"
            | "stale" => assert_eq!(d.text_reads, 3, "{case}"),
            "retry_type" | "retry_private" | "retry_moved" | "delayed_changed"
            | "delayed_caret" | "delayed_private" | "delayed_moved" => {
                assert_eq!(d.text_reads, 2, "{case}")
            }
            _ => {}
        }
        if !requested || matches!(case, "hit" | "peer" | "moved" | "private" | "blur" | "role") {
            assert_eq!(d.text_reads, 1, "{case}");
        }
    }
}

#[test]
fn writer_separator_requires_a_focused_document_paragraph_across_the_read() {
    let (_server, client, identity, state) = peer();
    let read = || zbus::block_on(writer_snapshot(&client, &identity));
    state.lock().unwrap().html_tag = Some("input".into());
    assert_eq!(read().unwrap_err(), "writer_not_paragraph");
    {
        let mut s = state.lock().unwrap();
        s.html_tag = None;
        s.writer_parent_role = Some(39);
    }
    assert_eq!(read().unwrap_err(), "writer_not_document");
    assert_eq!(state.lock().unwrap().text_reads, 0);
    state.lock().unwrap().writer_parent_role = Some(94);
    assert_eq!(read().unwrap().text, "пров");
    {
        let mut s = state.lock().unwrap();
        s.changes_after_text = 1;
        s.field_after_change = true;
    }
    assert_eq!(read().unwrap_err(), "native_field_changed");
}

#[test]
fn native_document_edit_snapshot_never_requests_presentation_geometry() {
    let (_server, client, identity, document) = peer();
    let actual = zbus::block_on(super::super::bounded(
        Instant::now() + Duration::from_millis(250),
        snapshot(&client, &identity, false),
    ))
    .unwrap();
    assert_eq!(
        actual.snapshot,
        SurroundingTextSnapshot::new("пров".into(), 4, 4)
    );
    assert_eq!(actual.hint_rect, None);
    assert_eq!(document.lock().unwrap().geometry_calls, 0);

    // A required text operation still has the original bounded failure,
    // without trying geometry or retrying the read.
    document.lock().unwrap().hold_text = true;
    let actual = zbus::block_on(super::super::bounded(
        Instant::now() + Duration::from_millis(20),
        snapshot(&client, &identity, false),
    ));
    document.lock().unwrap().hold_text = false;
    assert_eq!(actual.err(), Some("native_deadline"));
    assert_eq!(document.lock().unwrap().geometry_calls, 0);
}

#[test]
fn native_document_geometry_pending_does_not_extend_the_observation_deadline() {
    let (_server, client, identity, document) = peer();
    let actual = zbus::block_on(super::super::bounded(
        Instant::now() + Duration::from_millis(20),
        snapshot(&client, &identity, true),
    ));
    document.lock().unwrap().hold_geometry = false;
    assert_eq!(actual.err(), Some("native_deadline"));
    assert_eq!(document.lock().unwrap().geometry_calls, 1);
}

#[test]
fn native_document_text_acquisition_resamples_one_incoherent_read() {
    let (_server, client, identity, document) = peer();
    document.lock().unwrap().changes_after_text = 1;
    let actual = zbus::block_on(super::super::bounded(
        Instant::now() + Duration::from_millis(250),
        snapshot(&client, &identity, false),
    ))
    .expect("second coherent read of the same field");
    assert_eq!(
        actual.snapshot,
        SurroundingTextSnapshot::new("прова".into(), 5, 5)
    );
    let state = document.lock().unwrap();
    assert_eq!(state.text_reads, 2);
    assert_eq!(state.geometry_calls, 0);
    assert_eq!(state.private_text_reads, 0);
}

#[test]
fn native_document_text_acquisition_keeps_failure_boundaries() {
    for change in ["continuous", "private", "field"] {
        let (_server, client, identity, document) = peer();
        {
            let mut state = document.lock().unwrap();
            state.changes_after_text = if change == "continuous" { 3 } else { 1 };
            state.private_after_change = change == "private";
            state.field_after_change = change == "field";
        }
        let actual = zbus::block_on(super::super::bounded(
            Instant::now() + Duration::from_millis(250),
            snapshot(&client, &identity, false),
        ));
        let expected = match change {
            "continuous" => "native_document_changed",
            "private" => "native_private_or_terminal",
            "field" => "native_field_changed",
            _ => unreachable!(),
        };
        assert_eq!(actual.err(), Some(expected), "{change}");
        let state = document.lock().unwrap();
        assert_eq!(state.text_reads, if change == "private" { 1 } else { 2 });
        assert_eq!(state.private_text_reads, 0);
        assert_eq!(state.geometry_calls, 0);
    }
}

#[test]
fn native_document_geometry_cannot_outlive_field_privacy_or_document_checks() {
    for change in ["none", "field", "privacy", "text", "caret", "selection"] {
        let (_server, client, identity, document) = peer();
        let actual = zbus::block_on(async {
            let mutate = async {
                let deadline = Instant::now() + Duration::from_millis(200);
                while document.lock().unwrap().geometry_calls == 0 && Instant::now() < deadline {
                    async_io::Timer::after(Duration::from_millis(1)).await;
                }
                let mut state = document.lock().unwrap();
                assert_eq!(
                    state.geometry_calls, 1,
                    "held extents request must actually start"
                );
                match change {
                    "field" => state.field = "/other".try_into().unwrap(),
                    "privacy" => state.private = true,
                    "text" => state.text = "прав".into(),
                    "caret" => state.caret = 3,
                    "selection" => state.selected = 1,
                    "none" => (),
                    _ => unreachable!(),
                }
                state.hold_geometry = false;
            };
            let (actual, ()) = futures_lite::future::zip(
                super::super::bounded(
                    Instant::now() + Duration::from_millis(250),
                    snapshot(&client, &identity, true),
                ),
                mutate,
            )
            .await;
            actual
        });
        match change {
            "none" => assert_eq!(actual.unwrap().hint_rect, Some([78, 285, 0, 21])),
            "field" => assert_eq!(actual.err(), Some("native_field_changed")),
            "privacy" => assert_eq!(actual.err(), Some("native_private_or_terminal")),
            "selection" => assert_eq!(actual.err(), Some("native_selection_present")),
            _ => assert_eq!(actual.err(), Some("native_document_changed"), "{change}"),
        }
        assert_eq!(document.lock().unwrap().private_text_reads, 0, "{change}");
    }
}

#[test]
fn gnome_blank_layout_requires_exactly_one_populated_root_and_verified_break() {
    let (server, client, identity, document) = peer();
    let a = Arc::new(Mutex::new(LayoutRoot::default()));
    let b = Arc::new(Mutex::new(LayoutRoot::default()));
    let first = (identity.owner.clone(), identity.application.clone());
    let second = (":1.2".to_owned(), "/second".try_into().unwrap());
    let field = (identity.owner.clone(), identity.field.clone());
    zbus::block_on(async {
        server
            .object_server()
            .at("/application", LayoutApplication(a.clone()))
            .await
            .unwrap();
        server
            .object_server()
            .at("/second", LayoutApplication(b.clone()))
            .await
            .unwrap();
        assert!(gnome_empty::single_tree(&client, &first, &second)
            .await
            .is_err());
        a.lock().unwrap().children.push(field.clone());
        for (one, two) in [(&first, &second), (&second, &first)] {
            assert_eq!(
                gnome_empty::single_tree(&client, one, two).await,
                Ok(first.clone())
            );
        }
        b.lock().unwrap().children.push(field.clone());
        assert!(gnome_empty::single_tree(&client, &first, &second)
            .await
            .is_err());
        assert!(unique_focused_field(&identity.owner, &[]).is_err());
        assert!(unique_focused_field(&identity.owner, &[field.clone(), field]).is_err());
        for (text, tag, valid) in [
            ("", "div", false),
            (" ", "div", false),
            ("x", "div", false),
            ("\n", "textarea", false),
            ("\n", "div", true),
        ] {
            {
                let mut d = document.lock().unwrap();
                d.text = text.into();
                d.html_tag = Some(tag.into());
                d.caret = 0;
            }
            assert_eq!(
                check_blank_control(&client, &identity, true).await.is_ok(),
                valid
            );
        }
        document.lock().unwrap().private = true;
        assert_eq!(
            check_blank_control(&client, &identity, true).await,
            Err("native_private_or_terminal")
        );
        {
            let mut d = document.lock().unwrap();
            d.private = false;
            d.state_words = vec![1 << 7, 0];
        }
        assert_eq!(
            check_blank_control(&client, &identity, true).await,
            Err("native_field_state")
        );
    });
}

#[test]
fn voice_registry_lease_ends_on_loss_replacement_and_reacquisition() {
    let rule = registry_changes().unwrap();
    let changed = |sender: &str, name: &str, old: &str, new: &str| {
        let signal = Message::signal(VOICE_DBUS_PATH, VOICE_DBUS, "NameOwnerChanged")
            .sender(sender)
            .build(&(name, old, new))
            .unwrap();
        rule.matches(&signal).unwrap()
    };
    assert!(changed(VOICE_DBUS, REGISTRY, ":1.19", ""));
    assert!(changed(VOICE_DBUS, REGISTRY, ":1.19", ":1.21"));
    assert!(changed(VOICE_DBUS, REGISTRY, "", ":1.19"));
    assert!(!changed(VOICE_DBUS, "org.a11y.Bus", ":1.19", ":1.21"));
    // A client cannot revoke somebody else's registration.
    assert!(!changed(":1.42", REGISTRY, ":1.19", ""));
    let event = Message::signal(
        "/org/a11y/atspi/accessible/4",
        "org.a11y.atspi.Event.Object",
        "TextChanged",
    )
    .sender(":1.43")
    .build(&(0_u32, 1_u32))
    .unwrap();
    assert!(!rule.matches(&event).unwrap());
}
