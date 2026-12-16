//! Chrome source-read coordination; no snapshot installation or text output.
use super::{NativeResult, Observation, SurroundingTextSnapshot};
use std::future::Future;
use std::time::{Duration, Instant};

/// A cancelled one-letter composition can stay in Chrome's cached value
/// after the editable line has already lost it. Never trim by position.
pub(super) fn possible_search_echo(snapshot: &SurroundingTextSnapshot) -> bool {
    let mut end = snapshot.text.chars().rev();
    !snapshot.has_selection()
        && end.next().is_some_and(char::is_alphabetic)
        && end.next() == Some(' ')
        && end.next().is_some_and(|c| !c.is_whitespace())
        && snapshot.text.chars().count() == snapshot.cursor_pos as usize + 1
}

pub(super) fn verified_search_line(
    cached: SurroundingTextSnapshot,
    (line, start, end): (String, i32, i32),
    (at_caret, left, right): (String, i32, i32),
) -> NativeResult<SurroundingTextSnapshot> {
    let caret = cached.cursor_pos as i32;
    if start != 0 || left != caret || !possible_search_echo(&cached) {
        return Err("native_search_range");
    }
    if line == cached.text
        && end == caret + 1
        && right == end
        && at_caret.chars().count() == 1
        && line.ends_with(&at_caret)
    {
        return Ok(cached);
    }
    if end != caret || right != caret || !at_caret.is_empty() || !cached.text.starts_with(&line) {
        return Err("native_search_line");
    }
    super::checked_snapshot(line, end, caret, 0)
}

/// Manual-only, at a completed word, with no IBus surrounding callback.
/// Preserve all known context including the actual trailing separator.
pub(super) fn closed_word_matches(snapshot: &SurroundingTextSnapshot, tail: &str) -> bool {
    let Some(body) = tail.strip_suffix([' ', '\u{a0}']) else {
        return false;
    };
    if snapshot.has_selection()
        || body.is_empty()
        || body.ends_with(char::is_whitespace)
        || snapshot
            .suffix_before_cursor(tail.chars().count())
            .as_deref()
            != Some(tail)
    {
        return false;
    }
    let start = snapshot.cursor_pos as usize - tail.chars().count();
    start == 0
        || snapshot
            .text
            .chars()
            .nth(start - 1)
            .is_some_and(crate::preedit::is_observed_word_boundary)
}

/// Allow the existing presentation owner to acknowledge only Chrome's
/// rendering of a single final Space. Dispatch still requires exact text.
pub(super) fn closed_space_reflow(snapshot: &SurroundingTextSnapshot, tail: &str) -> bool {
    tail.strip_suffix(' ').is_some_and(|body| {
        snapshot.text.ends_with('\u{a0}')
            && snapshot.cursor_pos as usize == snapshot.text.chars().count()
            && closed_word_matches(snapshot, &format!("{body}\u{a0}"))
    })
}

/// Await the actual owned append within one deadline, without publishing it.
pub(super) async fn read_with_owned_append_resampling<R, F, P>(
    deadline: Instant,
    mut read: R,
    is_pending: P,
    resample_changed: bool,
) -> NativeResult<Observation>
where
    R: FnMut(Instant, bool) -> F,
    F: Future<Output = NativeResult<Observation>>,
    P: Fn(&SurroundingTextSnapshot) -> bool,
{
    let mut first = true;
    loop {
        if Instant::now() >= deadline {
            return Err("native_deadline");
        }
        let observation = read(deadline, first).await;
        if Instant::now() >= deadline {
            return Err("native_deadline");
        }
        let resample = match &observation {
            Ok(observation) => is_pending(&observation.snapshot),
            Err("native_document_changed") => first && resample_changed,
            Err(_) => false,
        };
        if !resample {
            return observation;
        }
        crate::trace::record(
            serde_json::json!({
                "kind": "ibus_native_document", "stage": "owned_append_resample",
                "reason": observation.as_ref().err().copied().unwrap_or("older_owned_prefix"),
            })
            .to_string(),
        );
        first = false;
        // Yield even if the transport has an immediately ready old response.
        // Both the next actual read and this yield keep the original deadline.
        async_io::Timer::at((Instant::now() + Duration::from_millis(1)).min(deadline)).await;
    }
}
