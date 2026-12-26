//! Metadata-only discovery. Typed entries and blank controls both require
//! an unambiguous owner, tree and field before any separate document read.
use super::{
    call, focused_field, AccessibleRef, Connection, NativeResult, OwnedObjectPath, ACCESSIBLE,
};

const MAX_NODES: usize = 16;
const MAX_EDITOR_NODES: usize = 256;
const MAX_BODY: usize = 8192;
pub(super) const ENTRY: u32 = 79;

fn blank_paragraph_shape(role: u32, states: &[u32]) -> bool {
    let [low, high, ..] = states else {
        return false;
    };
    const EDITABLE_SHOWING: u32 = (1 << 7) | (1 << 25);
    const STALE_OR_DEFUNCT: u32 = (1 << 27) | (1 << 6);
    role == 73
        && low & EDITABLE_SHOWING == EDITABLE_SHOWING
        && low & STALE_OR_DEFUNCT == 0
        && high & (1 << (43 - 32)) == 0
}

fn writer_child(
    owner: &str,
    count: i32,
    child: AccessibleRef,
    expected: Option<&OwnedObjectPath>,
) -> NativeResult<OwnedObjectPath> {
    if count != 1 {
        return Err("writer_child_count");
    }
    let path = super::unique_focused_field(owner, &[child])?;
    if expected.is_some_and(|original| original != &path) {
        return Err("writer_paragraph_changed");
    }
    Ok(path)
}

// Bound both observations even when a large file is opened during the probe.
pub(super) async fn sole_writer_child(
    connection: &Connection,
    owner: &str,
    document: &OwnedObjectPath,
    expected: Option<&OwnedObjectPath>,
) -> NativeResult<OwnedObjectPath> {
    let path = document.as_str();
    let reply = call(
        connection,
        owner,
        path,
        ACCESSIBLE,
        "GetChildAtIndex",
        &(0i32,),
    )
    .await?;
    if reply.body().len() > MAX_BODY {
        return Err("writer_object_limit");
    }
    let child = reply.body().deserialize().map_err(|_| "writer_child")?;
    let count: zbus::zvariant::OwnedValue = call(
        connection,
        owner,
        path,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(ACCESSIBLE, "ChildCount"),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "writer_child_count")?;
    writer_child(
        owner,
        i32::try_from(count).map_err(|_| "writer_child_count")?,
        child,
        expected,
    )
}

/// Writer advertises a fresh paragraph before it initializes its caret.
/// Inspect only metadata on the sole paragraph of the sole text document.
/// No document text, selection or focus request is necessary.
pub(super) async fn writer_blank_field(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
) -> NativeResult<(OwnedObjectPath, OwnedObjectPath)> {
    // ATSPI_ROLE_DOCUMENT_TEXT = 94, third role mask word, bit 30.
    let documents = (
        Vec::<i32>::new(),
        1i32,
        std::collections::HashMap::<String, String>::new(),
        1i32,
        vec![0i32, 0, 1 << 30],
        1i32,
        Vec::<String>::new(),
        1i32,
        false,
    );
    let reply = call(
        connection,
        owner,
        application.as_str(),
        "org.a11y.atspi.Collection",
        "GetMatches",
        &(documents, 1u32, 2i32, true),
    )
    .await?;
    let document = unique_writer_object(owner, &reply)?;
    let role: u32 = call(
        connection,
        owner,
        document.as_str(),
        ACCESSIBLE,
        "GetRole",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "writer_document_role")?;
    if role != 94 || document == *application {
        return Err("writer_not_document");
    }
    let paragraph = sole_writer_child(connection, owner, &document, None).await?;
    if paragraph == document || paragraph == *application {
        return Err("writer_paragraph_identity");
    }
    let path = paragraph.as_str();
    let (state, role) = futures_lite::future::zip(
        call(connection, owner, path, ACCESSIBLE, "GetState", &()),
        call(connection, owner, path, ACCESSIBLE, "GetRole", &()),
    )
    .await;
    let role = role?
        .body()
        .deserialize()
        .map_err(|_| "writer_paragraph_role")?;
    if !blank_paragraph_shape(role, &state_bits(&state?)?) {
        return Err("writer_not_paragraph");
    }
    if super::property(connection, owner, path, "CharacterCount").await? != 0
        || super::property(connection, owner, path, "CaretOffset").await? != 0
    {
        return Err("native_field_not_empty");
    }
    // Only the independently discovered current editable focus can confirm.
    if focused_field(connection, owner, application).await? != paragraph {
        return Err("native_field_changed");
    }
    Ok((document, paragraph))
}

fn unique_writer_object(owner: &str, reply: &super::Message) -> NativeResult<OwnedObjectPath> {
    if reply.body().len() > MAX_BODY {
        return Err("writer_object_limit");
    }
    let refs: Vec<AccessibleRef> = reply.body().deserialize().map_err(|_| "writer_objects")?;
    super::unique_focused_field(owner, &refs)
}

#[test]
fn writer_blank_recheck_requires_the_same_sole_child_and_peer() {
    let field = OwnedObjectPath::try_from("/paragraph").unwrap();
    let child = |peer: &str| (peer.to_owned(), field.clone());
    let initial = writer_child(":1.2", 1, child(":1.2"), None).unwrap();
    let check = |count, object| writer_child(":1.2", count, object, Some(&initial));
    assert_eq!(check(1, child(":1.2")).unwrap(), field);
    for count in [-1, 0, 2, i32::MAX] {
        assert!(check(count, child(":1.2")).is_err());
    }
    assert!(check(1, child(":1.3")).is_err());
    for path in ["/other", "/org/a11y/atspi/null"] {
        assert!(check(1, (":1.2".into(), OwnedObjectPath::try_from(path).unwrap())).is_err());
    }
}

#[test]
fn writer_blank_metadata_requires_a_live_editable_paragraph() {
    let expected = (1 << 7) | (1 << 25);
    assert!(blank_paragraph_shape(73, &[expected, 0]));
    assert!(blank_paragraph_shape(73, &[expected | (1 << 12), 0]));
    for role in [40, 60, 79, 94] {
        assert!(!blank_paragraph_shape(role, &[expected, 0]));
    }
    for bits in [
        vec![expected],
        vec![expected, 1 << 11],
        vec![expected | (1 << 27), 0],
        vec![expected | (1 << 6), 0],
        vec![1 << 7, 0],
        vec![1 << 25, 0],
    ] {
        assert!(!blank_paragraph_shape(73, &bits));
    }
}

/// After the last glyph is erased, a contenteditable textbox may retain
/// a sole BR. Never classify arbitrary whitespace or a real glyph as empty.
pub(super) async fn blank_entry(
    connection: &Connection,
    owner: &str,
    path: &str,
    count: i32,
) -> NativeResult<bool> {
    // Firefox activates field attributes lazily, even on a newly
    // cleared entry whose only remaining node is a line break.
    let mut attributes = entry_attributes(connection, owner, path).await?;
    if count == 1 && attributes.is_empty() {
        if super::state_for(connection, owner, path, super::FieldQuery::EmptyLayout).await? != ENTRY
        {
            return Ok(false);
        }
        attributes = entry_attributes(connection, owner, path).await?;
    }
    if count == 0 {
        return Ok(true);
    }
    if count != 1
        || attributes.get("tag").map(String::as_str) != Some("div")
        || attributes.get("xml-roles").map(String::as_str) != Some("textbox")
        || super::state_for(connection, owner, path, super::FieldQuery::EmptyLayout).await? != ENTRY
    {
        return Ok(false);
    }
    let value: i32 = call(
        connection,
        owner,
        path,
        super::TEXT,
        "GetCharacterAtOffset",
        &(0i32,),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_character")?;
    Ok(value == i32::from(b'\n'))
}

async fn entry_attributes(
    connection: &Connection,
    owner: &str,
    path: &str,
) -> NativeResult<std::collections::HashMap<String, String>> {
    let reply = call(connection, owner, path, ACCESSIBLE, "GetAttributes", &()).await?;
    if reply.body().len() > MAX_BODY {
        return Err("native_attribute_limit");
    }
    reply.body().deserialize().map_err(|_| "native_attributes")
}

pub(super) fn state_bits(reply: &super::Message) -> NativeResult<Vec<u32>> {
    // READ_ONLY (43) lives in the second word. An absent word cannot
    // establish writability. Bound the array before allocating it.
    let body = reply.body();
    if body.len() > MAX_BODY {
        return Err("native_states");
    }
    let bits: Vec<u32> = body.deserialize().map_err(|_| "native_states")?;
    if bits.len() < 2 {
        return Err("native_states");
    }
    Ok(bits)
}

// Only the measured Plasma XRDP editors expose large non-Collection
// hierarchies. The executable selects a traversal budget, never a field.
pub(super) fn visible_editor(pid: u32) -> bool {
    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
        && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
        && std::fs::read_link(format!("/proc/{pid}/exe"))
            .is_ok_and(|exe| visible_editor_executable(&exe))
}

pub(super) fn visible_editor_executable(exe: &std::path::Path) -> bool {
    matches!(
        exe.to_str(),
        Some(
            "/usr/bin/kwrite" | "/usr/bin/kate" | "/usr/bin/gnome-text-editor" | "/usr/bin/zenity"
        )
    )
}

// Do not serialize hundreds of local RPCs for a single editor gesture.
// Poll only independent metadata requests, without spawning or retaining
// background work. Keep their replies ordered and inside the caller's budget.
const EDITOR_WIDTH: usize = 12;

async fn metadata(
    connection: &Connection,
    owner: &str,
    paths: &[&OwnedObjectPath],
    method: &str,
) -> NativeResult<Vec<zbus::Message>> {
    use std::{
        future::{poll_fn, Future},
        task::Poll,
    };
    debug_assert!(paths.len() <= EDITOR_WIDTH);
    if let [path] = paths {
        return Ok(vec![
            call(connection, owner, path.as_str(), ACCESSIBLE, method, &()).await?,
        ]);
    }
    let mut pending: Vec<_> = paths
        .iter()
        .map(|p| {
            (
                Box::pin(call(connection, owner, p.as_str(), ACCESSIBLE, method, &())),
                None,
            )
        })
        .collect();
    poll_fn(|cx| {
        let mut complete = true;
        for (request, received) in &mut pending {
            if received.is_none() {
                match request.as_mut().poll(cx) {
                    Poll::Ready(reply) => *received = Some(reply?),
                    Poll::Pending => complete = false,
                }
            }
        }
        if complete {
            Poll::Ready(Ok::<_, &'static str>(()))
        } else {
            Poll::Pending
        }
    })
    .await?;
    pending
        .into_iter()
        .map(|(_, msg)| msg.ok_or("native_incomplete_metadata"))
        .collect()
}

pub(super) async fn focused(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
    visible_editor: bool,
) -> NativeResult<OwnedObjectPath> {
    focused_for(
        connection,
        owner,
        application,
        visible_editor,
        super::FieldQuery::EmptyLayout,
    )
    .await
}

pub(super) async fn focused_for(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
    visible_editor: bool,
    query: super::FieldQuery,
) -> NativeResult<OwnedObjectPath> {
    // Choose once by advertised capabilities. A failed or ambiguous query
    // must not lead to another search on a potentially different field.
    let reply = call(
        connection,
        owner,
        application.as_str(),
        ACCESSIBLE,
        "GetInterfaces",
        &(),
    )
    .await?;
    if reply.body().len() > MAX_BODY {
        return Err("native_interface_limit");
    }
    let interfaces: Vec<String> = reply
        .body()
        .deserialize()
        .map_err(|_| "native_interfaces")?;
    if interfaces
        .iter()
        .any(|name| name == "org.a11y.atspi.Collection")
    {
        return focused_field(connection, owner, application).await;
    }
    if !interfaces.iter().any(|name| name == ACCESSIBLE) {
        return Err("native_interfaces");
    }

    // Enumerate the whole eligible tree within the original deadline. The
    // application root can lack visibility bits even in a visible GTK window.
    // Count hidden objects too, so neither the limit nor duplicate checks
    // can be bypassed by pruning a hidden menu.
    let limit = if visible_editor {
        MAX_EDITOR_NODES
    } else {
        MAX_NODES
    };
    let width = if visible_editor && matches!(query, super::FieldQuery::ToolkitEntry) {
        EDITOR_WIDTH
    } else {
        1
    };
    let mut nodes = vec![(application.clone(), true)];
    let mut found = None;
    let mut index = 0;
    while index < nodes.len() {
        let start = nodes.len();
        let end = (index + width).min(start);
        let parents = nodes[index..end]
            .iter()
            .filter_map(|(path, descend)| descend.then_some(path))
            .collect::<Vec<_>>();
        index = end;
        let replies = metadata(connection, owner, &parents, "GetChildren").await?;
        for reply in replies {
            if reply.body().len() > MAX_BODY {
                return Err("native_tree_limit");
            }
            let children: Vec<AccessibleRef> =
                reply.body().deserialize().map_err(|_| "native_children")?;
            if children.len() > limit - nodes.len() {
                return Err("native_tree_limit");
            }
            for (peer, path) in children {
                if peer != owner
                    || path.as_str() == "/org/a11y/atspi/null"
                    || nodes.iter().any(|(seen, _)| seen == &path)
                {
                    return Err("native_field_peer");
                }
                nodes.push((path, false));
            }
        }
        for batch in nodes[start..].chunks_mut(width) {
            let paths = batch.iter().map(|(p, _)| p).collect::<Vec<_>>();
            let replies = metadata(connection, owner, &paths, "GetState").await?;
            for ((path, descend), reply) in batch.iter_mut().zip(replies) {
                let bits = state_bits(&reply)?;
                // As with Collection, require EDITABLE and FOCUSED.
                const REQUIRED: u32 = (1 << 7) | (1 << 12);
                const SHOWING_VISIBLE: u32 = (1 << 25) | (1 << 30);
                *descend = !visible_editor || bits[0] & SHOWING_VISIBLE == SHOWING_VISIBLE;
                if bits[0] & REQUIRED == REQUIRED {
                    if !*descend {
                        return Err("native_field_state");
                    }
                    if found.is_some() {
                        return Err("native_ambiguous_field");
                    }
                    found = Some(path.clone());
                }
            }
        }
    }
    found.ok_or("native_ambiguous_field")
}
