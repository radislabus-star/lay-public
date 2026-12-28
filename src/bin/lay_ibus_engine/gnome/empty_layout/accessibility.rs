//! Read-only GNOME DS01 observation. No document binding or edit permission.
use super::{
    accessibility_address, call, check_blank_control, empty_layout, focused_matches, process_id,
    registered_applications, text_event_registration, unique_focused_field, AccessibleRef,
    Connection, FocusedWindow, NativeFieldIdentity, NativeResult, OwnedObjectPath, ACCESSIBLE,
    REGISTRY,
};
use futures_lite::StreamExt;

pub(in crate::window_interaction::native_document) async fn confirm(
    desktop: FocusedWindow,
    line_break: bool,
) -> NativeResult<()> {
    // Drop the registration with this connection, including on expiry. Never
    // attach a gesture-specific listener to the cached document transport.
    let address = accessibility_address().await?;
    let connection = zbus::connection::Builder::address(
        zbus::Address::try_from(address.as_str()).map_err(|_| "native_bus_address")?,
    )
    .build()
    .await
    .map_err(|_| "native_bus_connect")?;
    let (owner, application) = application_for_layout(&connection, desktop.pid).await?;
    let field = focused_control(&connection, &owner, &application).await?;
    let identity = NativeFieldIdentity {
        desktop,
        bus: connection.server_guid().to_string(),
        owner,
        application,
        field,
    };
    let current = application_for_layout(&connection, identity.desktop.pid)
        .await
        .map_err(|_| "native_field_changed")?;
    if current.0 != identity.owner || current.1 != identity.application {
        return Err("native_field_changed");
    }
    // Check focus and privacy on the original control after registry I/O.
    check_blank_control(&connection, &identity, line_break).await
}

async fn application_for_layout(connection: &Connection, pid: u32) -> NativeResult<AccessibleRef> {
    let mut peers = Vec::new();
    for (owner, root) in registered_applications(connection).await? {
        if zbus::names::UniqueName::try_from(owner.as_str()).is_ok()
            && process_id(connection, &owner).await? == pid
        {
            if peers.len() == 2 {
                return Err("native_ambiguous_application");
            }
            peers.push((owner, root));
        }
    }
    match peers.as_slice() {
        [] => Err("native_application_missing"),
        [only] => Ok(only.clone()),
        // Qt can register a second, childless root in the same process.
        // Neither the registration order nor a failed read picks the peer.
        [a, b] if a.0 != b.0 => single_tree(connection, a, b).await,
        _ => Err("native_ambiguous_application"),
    }
}

pub(super) async fn single_tree(
    connection: &Connection,
    a: &AccessibleRef,
    b: &AccessibleRef,
) -> NativeResult<AccessibleRef> {
    async fn has_children(connection: &Connection, app: &AccessibleRef) -> NativeResult<bool> {
        let reply = call(
            connection,
            &app.0,
            app.1.as_str(),
            ACCESSIBLE,
            "GetChildren",
            &(),
        )
        .await?;
        if reply.body().len() > 8192 {
            return Err("native_tree_limit");
        }
        let children: Vec<AccessibleRef> =
            reply.body().deserialize().map_err(|_| "native_children")?;
        Ok(!children.is_empty())
    }
    match (
        has_children(connection, a).await?,
        has_children(connection, b).await?,
    ) {
        (true, false) => Ok(a.clone()),
        (false, true) => Ok(b.clone()),
        _ => Err("native_ambiguous_application"),
    }
}

async fn focused_control(
    connection: &Connection,
    owner: &str,
    root: &OwnedObjectPath,
) -> NativeResult<OwnedObjectPath> {
    let reply = call(
        connection,
        owner,
        root.as_str(),
        ACCESSIBLE,
        "GetInterfaces",
        &(),
    )
    .await?;
    if reply.body().len() > 8192 {
        return Err("native_interface_limit");
    }
    let interfaces: Vec<String> = reply
        .body()
        .deserialize()
        .map_err(|_| "native_interfaces")?;
    if !interfaces.iter().any(|i| i == "org.a11y.atspi.Collection") {
        return empty_layout::focused(connection, owner, root, false).await;
    }
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(zbus::names::BusName::try_from(owner).map_err(|_| "native_signal_sender")?)
        .interface("org.a11y.atspi.Event.Object")
        .member("TextCaretMoved")
        .build()
        .map_err(|_| "native_signal_member")?;
    let mut events =
        zbus::MessageStream::for_match_rule(rule, connection, std::num::NonZeroUsize::new(8))
            .await
            .map_err(|_| "native_signal_subscribe")?;
    call(
        connection,
        REGISTRY,
        "/org/a11y/atspi/registry",
        REGISTRY,
        "RegisterEvent",
        &text_event_registration("object:text-caret-moved"),
    )
    .await?;
    call(
        connection,
        owner,
        root.as_str(),
        ACCESSIBLE,
        "GetAttributes",
        &(),
    )
    .await?;
    let mut matches = focused_matches(connection, owner, root).await?;
    if matches.is_empty() {
        // Cold Chromium may publish the focused node asynchronously. This
        // signal can wake a single fresh lookup, never select a field.
        let signal = events
            .next()
            .await
            .ok_or("native_signal_closed")?
            .map_err(|_| "native_signal_read")?;
        if signal.header().sender().map(|s| s.as_str()) != Some(owner) {
            return Err("native_signal_sender");
        }
        matches = focused_matches(connection, owner, root).await?;
    }
    unique_focused_field(owner, &matches)
}
