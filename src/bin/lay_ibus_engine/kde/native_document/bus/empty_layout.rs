//! Blank-control discovery only. A document read always requires Collection.
use super::{
    call, focused_field, AccessibleRef, Connection, NativeResult, OwnedObjectPath, ACCESSIBLE,
};

const MAX_NODES: usize = 16;
const MAX_EDITOR_NODES: usize = 256;
const MAX_BODY: usize = 8192;
pub(super) const ENTRY: u32 = 79;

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

pub(super) async fn focused(
    connection: &Connection,
    owner: &str,
    application: &OwnedObjectPath,
    visible_editor: bool,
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
    let mut nodes = vec![(application.clone(), true)];
    let mut found = None;
    let mut index = 0;
    while index < nodes.len() {
        let (parent, descend) = &nodes[index];
        index += 1;
        if !descend {
            continue;
        }
        let reply = call(
            connection,
            owner,
            parent.as_str(),
            ACCESSIBLE,
            "GetChildren",
            &(),
        )
        .await?;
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
            let reply = call(
                connection,
                owner,
                path.as_str(),
                ACCESSIBLE,
                "GetState",
                &(),
            )
            .await?;
            let bits = state_bits(&reply)?;
            // Same EDITABLE and FOCUSED match as Collection. The selected
            // control still passes the full state/role checks on both sides
            // of the metadata read.
            const REQUIRED: u32 = (1 << 7) | (1 << 12);
            const SHOWING_VISIBLE: u32 = (1 << 25) | (1 << 30);
            let eligible = !visible_editor || bits[0] & SHOWING_VISIBLE == SHOWING_VISIBLE;
            if bits[0] & REQUIRED == REQUIRED {
                if !eligible {
                    return Err("native_field_state");
                }
                if found.is_some() {
                    return Err("native_ambiguous_field");
                }
                found = Some(path.clone());
            }
            nodes.push((path, eligible));
        }
    }
    found.ok_or("native_ambiguous_field")
}
