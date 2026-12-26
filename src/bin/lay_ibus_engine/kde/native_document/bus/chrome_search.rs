//! A Chrome search box can publish its new caret before its text.
//! The point query prompts an accessibility refresh. It proves no text.

use super::{
    call, checked_snapshot, focused_field, read_text, state, AccessibleRef, Connection,
    NativeFieldIdentity, NativeResult, SurroundingTextSnapshot, ACCESSIBLE,
};

const COMPONENT: &str = "org.a11y.atspi.Component";

type Attributes = std::collections::HashMap<String, String>;

async fn attributes(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<Attributes> {
    call(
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
    .map_err(|_| "native_attributes")
}

fn search_input(attrs: &Attributes) -> bool {
    attrs.get("tag").map(String::as_str) == Some("input")
        && attrs.get("text-input-type").map(String::as_str) == Some("search")
}

pub(super) async fn is_search_input(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<bool> {
    Ok(search_input(&attributes(connection, identity).await?))
}

pub(super) async fn offers_list(
    connection: &Connection,
    identity: &NativeFieldIdentity,
) -> NativeResult<bool> {
    Ok(search_list(&attributes(connection, identity).await?))
}

fn search_list(attrs: &Attributes) -> bool {
    search_input(attrs)
        && attrs.get("haspopup").map(String::as_str) == Some("listbox")
        && matches!(
            attrs.get("autocomplete").map(String::as_str),
            Some("list" | "both")
        )
}

pub(super) async fn refresh(
    connection: &Connection,
    identity: &NativeFieldIdentity,
    previous_text: String,
    previous_count: i32,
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
    for attempt in 0..2 {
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
            // The first read may still report the exact short value from before the hit.
            if attempt == 0 && count == previous_count && caret == end && text == previous_text {
                continue;
            }
            return Err("native_search_changed");
        }
        return checked_snapshot(text, count, caret, 0);
    }
    Err("native_search_changed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_search_list_requires_positive_search_and_popup_metadata() {
        let mut attrs = Attributes::from([
            ("tag".into(), "input".into()),
            ("text-input-type".into(), "search".into()),
            ("haspopup".into(), "listbox".into()),
            ("autocomplete".into(), "list".into()),
        ]);
        assert!(search_list(&attrs));
        attrs.insert("autocomplete".into(), "both".into());
        assert!(search_list(&attrs));
        for (key, value) in [
            ("tag", "textarea"),
            ("text-input-type", "text"),
            ("haspopup", "menu"),
            ("autocomplete", "inline"),
        ] {
            let mut other = attrs.clone();
            other.remove(key);
            assert!(!search_list(&other));
            other.insert(key.into(), value.into());
            assert!(!search_list(&other));
        }
    }
}
