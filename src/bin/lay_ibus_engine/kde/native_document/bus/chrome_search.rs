//! A Chrome search box can publish its new caret before its text.
//! The point query prompts an accessibility refresh. It proves no text.

use super::{
    call, checked_snapshot, focused_field, read_text, state, AccessibleRef, Connection,
    NativeFieldIdentity, NativeResult, SurroundingTextSnapshot, ACCESSIBLE,
};

const COMPONENT: &str = "org.a11y.atspi.Component";

pub(super) async fn is_search_input(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<bool> {
    let attrs: std::collections::HashMap<String, String> = call(
        connection,
        &identity.owner,
        identity.field.as_str(),
        ACCESSIBLE,
        "GetAttributes",
        &(),
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_attributes")?;
    Ok(attrs.get("tag").map(String::as_str) == Some("input")
        && attrs.get("text-input-type").map(String::as_str) == Some("search"))
}

pub(super) async fn refresh(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    end: i32,
) -> NativeResult<SurroundingTextSnapshot> {
    let owner = &identity.owner;
    let path = identity.field.as_str();
    if !is_search_input(connection, identity).await? {
        return Err("native_document_shape");
    }
    state(connection, owner, path).await?;
    let (x, y, w, h): (i32, i32, i32, i32) =
        call(connection, owner, path, COMPONENT, "GetExtents", &(0u32,))
            .await?
            .body()
            .deserialize()
            .map_err(|_| "native_search_bounds")?;
    // Same screen-coordinate limits as the character rectangle reader.
    super::character_end_rect([x, y, w, h]).ok_or("native_search_bounds")?;
    let point = (x + w / 2, y + h / 2, 0u32);
    let hit: AccessibleRef = call(
        connection,
        owner,
        path,
        COMPONENT,
        "GetAccessibleAtPoint",
        &point,
    )
    .await?
    .body()
    .deserialize()
    .map_err(|_| "native_search_hit")?;
    if hit.0 != *owner || hit.1 != identity.field {
        return Err("native_search_hit");
    }
    // Never follow the returned object or derive characters from the caret.
    // A pending commit can change CharacterCount during GetText. Revalidate
    // the same focused search input before each of at most two text reads.
    for _ in 0..2 {
        if focused_field(connection, owner, &identity.application).await? != identity.field
            || !is_search_input(connection, identity).await?
        {
            return Err("native_field_changed");
        }
        let (text, count, caret) = match read_text(connection, identity).await {
            Err("native_document_changed") => continue,
            result => result?,
        };
        if count != end || caret != end {
            return Err("native_search_changed");
        }
        return checked_snapshot(text, count, caret, 0);
    }
    Err("native_search_changed")
}
