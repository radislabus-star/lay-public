use super::*;
use std::os::unix::fs::PermissionsExt;

const WINDOW_A: &str = "12345678-1234-4234-8234-123456789abc";
const WINDOW_B: &str = "12345678-1234-4234-8234-123456789abd";

#[test]
#[ignore = "explicit read-only live KDE observation benchmark"]
fn live_kwin_focus_observation_latency() {
    assert_eq!(
        std::env::var("LAY_KDE_LIVE_OBSERVATION_BENCH").as_deref(),
        Ok("1")
    );
    assert_eq!(std::env::var("DISPLAY").as_deref(), Ok(":71"));
    assert_eq!(std::env::var("XDG_CURRENT_DESKTOP").as_deref(), Ok("KDE"));
    let mut samples_ms = Vec::new();
    for _ in 0..24 {
        let started = Instant::now();
        let observation = read().expect("live canonical KWin observation");
        assert!(!observation.identity.is_empty());
        samples_ms.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut ordered = samples_ms.clone();
    ordered.sort_by(f64::total_cmp);
    eprintln!(
        "LAY_KDE_FOCUS_LATENCY {}",
        serde_json::json!({
            "samples_ms": samples_ms,
            "median_ms": (ordered[11] + ordered[12]) / 2.0,
            "p95_ms": ordered[22],
            "max_ms": ordered[23],
            "keyboard_input": false,
            "window_metadata_exported": false,
        })
    );
}

fn reply(uuid: &str, title: &str) -> RawWindow {
    RawWindow {
        uuid: uuid.into(),
        pid: 12345,
        app: "org.kde.konsole".into(),
        class: "konsole".into(),
        title: title.into(),
    }
}

#[test]
fn process_id_is_canonical_metadata_not_a_window_identity_or_authority() {
    let a = reply(WINDOW_A, "same");
    let mut b = a.clone();
    b.pid += 1;
    let first = observation("bus1", ":1.5", 1, a);
    let second = observation("bus1", ":1.5", 1, b);
    assert_eq!(first.identity, second.identity);
    let first_info: serde_json::Value = serde_json::from_str(&first.info).unwrap();
    let second_info: serde_json::Value = serde_json::from_str(&second.info).unwrap();
    assert_eq!(first_info["pid"], 12345);
    assert_eq!(second_info["pid"], 12346);
}

#[test]
fn occupied_provider_refuses_instead_of_waiting_or_starting_ipc() {
    with_occupied_provider_for_test(|| {
        assert!(matches!(read(), Err(ReadError::Busy)));
    });
}

#[test]
fn only_current_authenticated_request_can_supply_foreground() {
    let mailbox = Mailbox::default();
    let deadline = Instant::now() + Duration::from_secs(1);
    assert!(!mailbox.deliver(":1.5", "1", reply(WINDOW_A, "same"), Instant::now()));
    mailbox.arm(":1.5", "2", deadline).unwrap();
    assert!(!mailbox.deliver(":1.6", "2", reply(WINDOW_A, "same"), Instant::now()));
    assert!(!mailbox.deliver(":1.5", "1", reply(WINDOW_A, "same"), Instant::now()));
    assert!(mailbox.deliver(":1.5", "2", reply(WINDOW_B, "same"), Instant::now()));
    assert!(!mailbox.deliver(":1.5", "2", reply(WINDOW_A, "same"), Instant::now()));
    assert_eq!(mailbox.take(deadline).unwrap().uuid, WINDOW_B);
    mailbox.clear();
    assert!(!mailbox.deliver(":1.5", "2", reply(WINDOW_A, "same"), Instant::now()));
}

#[test]
fn expired_and_previous_lifetime_replies_never_recover_authority() {
    let mailbox = Mailbox::default();
    let deadline = Instant::now() + Duration::from_secs(1);
    mailbox.arm(":1.5", "old", deadline).unwrap();
    assert!(!mailbox.deliver(":1.5", "old", reply(WINDOW_A, "old"), deadline));
    mailbox.clear();
    mailbox.arm(":1.7", "new", deadline).unwrap();
    assert!(!mailbox.deliver(":1.5", "new", reply(WINDOW_A, "old"), Instant::now()));
    assert!(!mailbox.deliver(":1.7", "old", reply(WINDOW_A, "old"), Instant::now()));
    assert!(mailbox.deliver(":1.7", "new", reply(WINDOW_B, "new"), Instant::now()));
    assert_eq!(mailbox.take(deadline).unwrap().uuid, WINDOW_B);
}

#[test]
fn no_active_window_and_metadata_cannot_replace_stable_identity() {
    for uuid in [
        "",
        "window-title",
        "1234",
        "00000000-0000-0000-0000-000000000000",
    ] {
        let mailbox = Mailbox::default();
        let deadline = Instant::now() + Duration::from_secs(1);
        mailbox.arm(":1.5", "1", deadline).unwrap();
        assert!(!mailbox.deliver(":1.5", "1", reply(uuid, WINDOW_A), Instant::now()));
        assert!(mailbox.take(deadline).is_err(), "uuid={uuid:?}");
    }
}

#[test]
fn stable_uuid_is_canonical_and_oversize_metadata_is_refused() {
    let raw = reply("{12345678-1234-4234-8234-123456789ABC}", "title");
    assert_eq!(raw.validate().unwrap().uuid, WINDOW_A);
    let raw = reply(WINDOW_A, &"x".repeat(MAX_METADATA_BYTES + 1));
    assert!(raw.validate().is_err());
}

#[test]
fn windows_and_compositor_bus_connection_lifetimes_stay_distinct() {
    let a = reply(WINDOW_A, "same").validate().unwrap();
    let b = reply(WINDOW_B, "same").validate().unwrap();
    let original = observation("bus1", ":1.5", 1, a.clone());
    assert_ne!(
        original.identity,
        observation("bus1", ":1.5", 1, b).identity
    );
    assert_ne!(
        original.identity,
        observation("bus1", ":1.6", 1, a.clone()).identity
    );
    assert_ne!(
        original.identity,
        observation("bus2", ":1.5", 1, a.clone()).identity
    );
    assert_ne!(
        original.identity,
        observation("bus1", ":1.5", 2, a).identity
    );
    assert_eq!(
        original.identity,
        observation(
            "bus1",
            ":1.5",
            1,
            reply(WINDOW_A, "renamed").validate().unwrap()
        )
        .identity
    );
}

#[test]
fn one_deadline_bounds_the_whole_read_and_does_not_accept_late_success() {
    let past = Instant::now() - Duration::from_millis(1);
    assert!(bounded(past, async { 42 }).is_err());
    let deadline = Instant::now() + Duration::from_millis(5);
    let result = bounded(deadline, async {
        async_io::Timer::after(Duration::from_millis(50)).await;
        42
    });
    assert!(result.is_err());
    assert_eq!(
        bounded(Instant::now() + Duration::from_secs(1), async { 42 }).unwrap(),
        42
    );
}

#[test]
fn script_is_request_bound_and_contains_no_text_or_layout_mutation() {
    let source = script_source(":1.8", "request-12");
    assert!(source.contains("workspace.activeWindow"));
    assert!(source.contains(r#"typeof window === "undefined""#));
    assert!(source.contains("workspace.activeClient"));
    assert!(source.contains("internalId"));
    let first = source.lines().next().unwrap();
    let value: serde_json::Value = serde_json::from_str(
        first
            .strip_prefix("var layQuery = ")
            .unwrap()
            .strip_suffix(';')
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["destination"], ":1.8");
    assert_eq!(value["request"], "request-12");
    assert!(!source.contains("QTimer"));
    assert!(!source.contains("setLayout"));
    assert!(!source.contains("activateClient"));
}

#[derive(Default)]
struct PeerState {
    config: serde_json::Value,
    calls: Vec<String>,
    script_paths_run: Vec<String>,
    bad_request: bool,
    run_error: bool,
    unload_error: bool,
    loaded: std::collections::HashSet<String>,
    wrong_sender: Option<zbus::Connection>,
    pid: Option<i32>,
}

struct PeerScripting(Arc<Mutex<PeerState>>);
#[zbus::interface(name = "org.kde.kwin.Scripting")]
impl PeerScripting {
    #[zbus(name = "loadScript")]
    fn load_script(&self, path: &str, plugin: &str) -> i32 {
        let source = std::fs::read_to_string(path).unwrap();
        let first = source.lines().next().unwrap();
        let config = serde_json::from_str(
            first
                .strip_prefix("var layQuery = ")
                .unwrap()
                .strip_suffix(';')
                .unwrap(),
        )
        .unwrap();
        let mut state = self.0.lock().unwrap();
        state.calls.push("load".into());
        // KWin refuses a second load of a plugin name that is still registered.
        if !state.loaded.insert(plugin.to_owned()) {
            return -1;
        }
        state.config = config;
        0
    }
    #[zbus(name = "unloadScript")]
    fn unload_script(&self, plugin: &str) -> zbus::fdo::Result<bool> {
        let mut state = self.0.lock().unwrap();
        state.calls.push("unload".into());
        if state.unload_error {
            Err(zbus::fdo::Error::Failed("controlled unload failure".into()))
        } else {
            Ok(state.loaded.remove(plugin))
        }
    }
}

struct PeerScript(Arc<Mutex<PeerState>>);
#[zbus::interface(name = "org.kde.kwin.Script")]
impl PeerScript {
    #[zbus(name = "run")]
    async fn run(
        &self,
        #[zbus(connection)] conn: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let (config, request, wrong_sender, pid) = {
            let mut state = self.0.lock().unwrap();
            state.calls.push("run".into());
            state
                .script_paths_run
                .push(header.path().unwrap().as_str().to_owned());
            if state.run_error {
                return Err(zbus::fdo::Error::Failed("controlled script failure".into()));
            }
            let request = if state.bad_request {
                "old".into()
            } else {
                state.config["request"].as_str().unwrap().to_string()
            };
            (
                state.config.clone(),
                request,
                state.wrong_sender.clone(),
                state.pid.unwrap_or(12345),
            )
        };
        wrong_sender
            .as_ref()
            .unwrap_or(conn)
            .call_method(
                Some(config["destination"].as_str().unwrap()),
                PATH,
                Some(INTERFACE),
                "Observe",
                &(
                    request,
                    WINDOW_A,
                    pid,
                    "org.kde.konsole",
                    "konsole",
                    "native peer window",
                ),
            )
            .await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        Ok(())
    }
}

use crate::isolated_bus::{PrivateBus, PrivateRuntime};

struct PeerService {
    connection: zbus::Connection,
    bus: PrivateBus,
}

fn service(
    address: &str,
    state: Arc<Mutex<PeerState>>,
    script_paths: &[&'static str],
) -> zbus::Connection {
    let mut builder = zbus::connection::Builder::address(address)
        .serve_at("/Scripting", PeerScripting(state.clone()));
    for path in script_paths {
        builder = builder.serve_at(*path, PeerScript(state.clone()));
    }
    bounded(
        Instant::now() + Duration::from_secs(3),
        builder.name("org.kde.KWin").build(),
    )
    .unwrap()
    .unwrap()
}

fn peer() -> (Client, PeerService, Arc<Mutex<PeerState>>) {
    peer_with_script_paths(&["/0"])
}

fn peer_with_script_paths(
    script_paths: &[&'static str],
) -> (Client, PeerService, Arc<Mutex<PeerState>>) {
    let bus = PrivateBus::start();
    let state = Arc::new(Mutex::new(PeerState::default()));
    let server = service(&bus.address, state.clone(), script_paths);
    let client = client_on(&bus);
    (
        client,
        PeerService {
            connection: server,
            bus,
        },
        state,
    )
}

fn client_on(bus: &PrivateBus) -> Client {
    let mailbox = Mailbox::default();
    let conn = bounded(
        Instant::now() + Duration::from_secs(3),
        zbus::connection::Builder::address(bus.address.as_str())
            .serve_at(PATH, Ingress(mailbox.clone()))
            .build(),
    )
    .unwrap()
    .unwrap();
    Client {
        connection: Some(conn),
        lifetime: serial().unwrap(),
        mailbox,
        cleanup: None,
    }
}

#[test]
fn legacy_path_requires_the_exact_script_reply() {
    const ABSENT: &str = "org.freedesktop.DBus.Error.UnknownObject";
    let call = zbus::Message::method_call("/Scripting/Script0", "run")
        .sender(":1.9")
        .destination(":1.8")
        .build(&())
        .unwrap();
    let serial = call.primary_header().serial_num();
    let reply = |name: &'static str, sender: &'static str| {
        zbus::Message::error(&call.header(), name)
            .sender(sender)
            .build(&"absent")
            .unwrap()
    };
    let absent = reply(ABSENT, ":1.8");
    let classify = |msg: &zbus::Message| script_run_reply(msg, serial, ":1.8", ":1.9");
    assert_eq!(classify(&absent).unwrap(), Some(ScriptRun::Missing));
    assert!(classify(&reply(ABSENT, ":1.7")).is_err());
    assert!(script_run_reply(&absent, serial, ":1.8", ":1.6").is_err());
    assert_eq!(
        script_run_reply(
            &absent,
            absent.primary_header().serial_num(),
            ":1.8",
            ":1.9"
        )
        .unwrap(),
        None
    );
    assert!(classify(&reply("org.freedesktop.DBus.Error.UnknownMethod", ":1.8")).is_err());
    assert!(classify(&reply("org.freedesktop.DBus.Error.Failed", ":1.8")).is_err());
    assert_eq!(classify(&call).unwrap(), None);
}

#[test]
fn actual_ipc_reads_the_modern_kwin_script_object() {
    let (mut client, server, state) = peer_with_script_paths(&["/Scripting/Script0"]);
    let runtime = PrivateRuntime::new();
    let bus = server.connection.server_guid().as_str();
    let lock = runtime.0.join(format!("lay-kwin-focus-{bus}.lock"));
    let held = lock_script_bus(&runtime.0, bus, Instant::now() + READ_BUDGET).unwrap();
    let blocked = client.read_scoped(
        Instant::now() + Duration::from_millis(5),
        false,
        Some(&runtime.0),
    );
    assert_eq!(
        blocked.err().as_deref(),
        Some("KWin script lock deadline exceeded")
    );
    assert!(state.lock().unwrap().calls.is_empty());
    assert!(client.cleanup.is_none());
    drop(held);

    let invalidated = client.connection.is_none();
    let mut client = client_on(&server.bus);
    let result = client
        .read_scoped(Instant::now() + READ_BUDGET, false, Some(&runtime.0))
        .expect("modern KWin script returns its active window");
    drop(lock_script_bus(&runtime.0, bus, Instant::now() + READ_BUDGET).unwrap());
    std::fs::remove_file(lock).unwrap();
    assert!(
        invalidated,
        "a timed-out lock must retire the old connection"
    );

    assert!(result.identity.ends_with(WINDOW_A));
    let state = state.lock().unwrap();
    assert_eq!(state.calls, ["load", "run", "unload"]);
    assert_eq!(state.script_paths_run, ["/Scripting/Script0"]);
    assert!(client.cleanup.is_none());
}

#[test]
fn actual_ipc_does_not_run_the_legacy_path_after_a_script_failure() {
    let (mut client, _server, state) = peer_with_script_paths(&["/Scripting/Script0", "/0"]);
    state.lock().unwrap().run_error = true;
    let runtime = PrivateRuntime::new();
    let error = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .err()
        .expect("an executed script failure must stay a failure");
    assert!(error.contains("controlled script failure"));
    let conn = client.connection.clone().unwrap();
    client
        .cleanup_on(&conn, Instant::now() + READ_BUDGET)
        .unwrap();
    let state = state.lock().unwrap();
    assert_eq!(state.calls, ["load", "run", "unload"]);
    assert_eq!(state.script_paths_run, ["/Scripting/Script0"]);
}

#[test]
fn actual_ipc_query_loads_calls_authenticated_ingress_and_unloads() {
    let (mut client, _server, state) = peer();
    let runtime = PrivateRuntime::new();
    let result = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert!(result.identity.ends_with(WINDOW_A));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result.info).unwrap()["wmClass"],
        "konsole"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result.info).unwrap()["pid"],
        12345
    );
    assert_eq!(state.lock().unwrap().calls, ["load", "run", "unload"]);
    assert!(client.cleanup.is_none());
    client.mailbox.clear();
    let again = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert_eq!(again.identity, result.identity);
    assert_eq!(state.lock().unwrap().calls.len(), 6);
    assert_eq!(std::fs::read_dir(&runtime.0).unwrap().count(), 0);
}

#[test]
fn actual_ipc_signed_process_identity_rejects_negative_before_recovery() {
    let (mut client, _server, state) = peer();
    let runtime = PrivateRuntime::new();
    state.lock().unwrap().pid = Some(-1);
    assert!(client
        .read_in(Instant::now() + Duration::from_millis(30), &runtime.0)
        .is_err());
    client.mailbox.clear();
    state.lock().unwrap().pid = Some(i32::MAX);
    let recovered = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&recovered.info).unwrap()["pid"],
        i32::MAX
    );
    assert!(client.cleanup.is_none());
}

#[test]
fn actual_ipc_wrong_request_is_refused_and_cleanup_precedes_recovery() {
    let (mut client, _server, state) = peer();
    let runtime = PrivateRuntime::new();
    state.lock().unwrap().bad_request = true;
    assert!(client
        .read_in(Instant::now() + Duration::from_millis(30), &runtime.0)
        .is_err());
    assert!(client.cleanup.is_some());
    client.mailbox.clear();
    state.lock().unwrap().bad_request = false;
    let recovered = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert!(recovered.identity.ends_with(WINDOW_A));
    assert_eq!(
        state.lock().unwrap().calls,
        ["load", "run", "unload", "load", "run", "unload"]
    );
}

#[test]
fn actual_ipc_failed_cleanup_blocks_new_load_and_wrong_sender_refuses() {
    let (mut client, server, state) = peer();
    let runtime = PrivateRuntime::new();
    state.lock().unwrap().unload_error = true;
    assert!(client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .is_err());
    client.mailbox.clear();
    assert!(client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .is_err());
    assert_eq!(
        state.lock().unwrap().calls,
        ["load", "run", "unload", "unload"]
    );
    client.mailbox.clear();

    // A different connection cannot run its script while A's unload is failing.
    let mut other = client_on(&server.bus);
    let failed = other.read_scoped(Instant::now() + READ_BUDGET, true, Some(&runtime.0));
    let bus = server.connection.server_guid().as_str();
    std::fs::remove_file(runtime.0.join(format!("lay-kwin-focus-{bus}.lock"))).unwrap();
    assert_eq!(
        failed.err().as_deref(),
        Some("KWin refused foreground script load")
    );
    assert!(other.connection.is_none());
    assert_eq!(state.lock().unwrap().loaded.len(), 1);
    assert_eq!(
        state.lock().unwrap().calls,
        ["load", "run", "unload", "unload", "load", "unload"]
    );
    state.lock().unwrap().unload_error = false;
    let recovered = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert!(recovered.identity.ends_with(WINDOW_A));
    assert!(state.lock().unwrap().loaded.is_empty());
    client.mailbox.clear();
    let intruder = bounded(
        Instant::now() + READ_BUDGET,
        zbus::connection::Builder::address(server.bus.address.as_str()).build(),
    )
    .unwrap()
    .unwrap();
    state.lock().unwrap().wrong_sender = Some(intruder);
    assert!(client
        .read_in(Instant::now() + Duration::from_millis(30), &runtime.0)
        .is_err());
    // The real bus assigns a different sender: the callback cannot grant authority.
}

#[test]
fn actual_ipc_replacing_service_owner_changes_window_identity() {
    let (mut client, mut server, state) = peer();
    let runtime = PrivateRuntime::new();
    let first = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    client.mailbox.clear();
    bounded(
        Instant::now() + READ_BUDGET,
        server.connection.release_name("org.kde.KWin"),
    )
    .unwrap()
    .unwrap();
    server.connection = service(&server.bus.address, state, &["/0"]);
    let replacement = client
        .read_in(Instant::now() + READ_BUDGET, &runtime.0)
        .unwrap();
    assert_ne!(first.identity, replacement.identity);
}

#[test]
fn pending_script_reader_prevents_reentry_and_releases_on_close() {
    let runtime = PrivateRuntime::new();
    let bus = "a".repeat(32);
    let acquire = |budget| lock_script_bus(&runtime.0, &bus, Instant::now() + budget);
    let active = acquire(READ_BUDGET).unwrap();
    let path = runtime.0.join(format!("lay-kwin-focus-{bus}.lock"));
    let waiter = lay::private_file::open_private_lock_file(&path).unwrap();
    set_script_turn(&waiter, libc::F_WRLCK).unwrap();
    drop(active);
    // A just-finished reader must not immediately overtake this waiter.
    let denied = acquire(Duration::from_millis(5)).unwrap_err();
    assert!(denied.contains("lock deadline"), "{denied}");
    let other = "b".repeat(32);
    drop(lock_script_bus(&runtime.0, &other, Instant::now() + READ_BUDGET).unwrap());
    drop(waiter);
    let active = acquire(READ_BUDGET).unwrap();
    // A turn is not permission to load a script during another reader's cleanup.
    assert!(acquire(Duration::from_millis(5)).is_err());
    drop(active);
    drop(acquire(READ_BUDGET).unwrap());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(runtime.0.join(format!("lay-kwin-focus-{other}.lock"))).unwrap();
}

#[test]
fn runtime_script_rejects_shared_directory_and_never_overwrites_existing_file() {
    let runtime = PrivateRuntime::new();
    let script = RuntimeScript::create_in(&runtime.0, "source", "one").unwrap();
    assert_eq!(
        std::fs::metadata(&script.0).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(RuntimeScript::create_in(&runtime.0, "replacement", "one").is_err());
    assert_eq!(std::fs::read_to_string(&script.0).unwrap(), "source");
    drop(script);
    let deadline = Instant::now() + READ_BUDGET;
    let a = "a".repeat(32);
    let b = "b".repeat(32);
    let first = runtime.0.join(format!("lay-kwin-focus-{a}.lock"));
    let second = runtime.0.join(format!("lay-kwin-focus-{b}.lock"));
    let held = lock_script_bus(&runtime.0, &a, deadline).unwrap();
    drop(lock_script_bus(&runtime.0, &b, deadline).unwrap());
    drop(held);
    std::fs::remove_file(&second).unwrap();
    std::os::unix::fs::symlink(&first, &second).unwrap();
    assert!(lock_script_bus(&runtime.0, &b, deadline).is_err());
    std::fs::remove_file(&second).unwrap();
    std::fs::hard_link(&first, &second).unwrap();
    assert!(lock_script_bus(&runtime.0, &b, deadline).is_err());
    std::fs::remove_file(&second).unwrap();
    std::fs::remove_file(first).unwrap();
    std::fs::set_permissions(&runtime.0, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(RuntimeScript::create_in(&runtime.0, "source", "two").is_err());
    assert!(lock_script_bus(&runtime.0, &a, deadline).is_err());
}
