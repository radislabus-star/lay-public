//! A layout handoff can retain the previous line when Chrome never sent
//! surrounding text. Only a new document read can distinguish an actual
//! line break from a Return key swallowed by the page.
use super::{bus, LayIbusEngine, SurroundingTextSnapshot, OBSERVATION_BUDGET};
use std::time::Instant;

fn completed_line(snapshot: &SurroundingTextSnapshot, tail: &str) -> bool {
    if tail.is_empty() || snapshot.has_selection() {
        return false;
    }
    // At an empty last textarea line Chrome can expose an extra LF
    // *after* the caret. Never trim text on either side of the break.
    let text = snapshot.text.as_str();
    let before = match text
        .chars()
        .count()
        .checked_sub(snapshot.cursor_pos as usize)
    {
        Some(0) => Some(text),
        Some(1) => text.strip_suffix('\n'),
        _ => None,
    };
    before
        .and_then(|s| s.strip_suffix('\n'))
        .is_some_and(|line| line.ends_with(tail))
}

impl LayIbusEngine {
    pub(crate) fn kde_inherited_line_needs_observation(&self) -> bool {
        let context = &self.client_context;
        self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.committed_tail.buffer.ends_with(char::is_alphabetic)
            && self.committed_tail.last_input_at.is_none()
            && self.committed_tail.last_commit_at.is_none()
            && !self.context_handoff_sealed
            && !self.atomic.active
            && context.preedit_text_supported
            && context.content_purpose == 0
            && !context.surrounding_text_supported
            && !context.surrounding_text_callback_observed
            && context.surrounding_text_snapshot.is_none()
            && !self.content_is_sensitive()
            && self.live_context_token().is_some()
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|s| !s.is_empty())
    }

    pub(crate) async fn retire_observed_chrome_line(&mut self) {
        let observation = self
            .read_native_document_until(
                Instant::now() + OBSERVATION_BUDGET,
                bus::DocumentRead::InheritedLine,
            )
            .await;
        let observed = observation.as_ref().is_ok_and(|doc| {
            doc.binding.is_current(self)
                && self
                    .client_context
                    .native_document_binding
                    .as_ref()
                    .is_none_or(|old| {
                        old.is_current(self)
                            && doc.binding.identity().continues_from(old.identity())
                    })
                && completed_line(&doc.snapshot, &self.committed_tail.buffer)
                && self.shared.lock().is_ok_and(|s| {
                    self.owns_shared_context_state(&s)
                        && s.handoff_tail_epoch == self.committed_tail.epoch
                        && s.handoff_tail_buffer == self.committed_tail.buffer
                })
        });
        if crate::trace::enabled() {
            crate::trace::record(
                serde_json::json!({
                    "kind":"ibus_native_document","stage":"inherited_line",
                    "ok":observed,"reason":observation.as_ref().err().copied(),
                })
                .to_string(),
            );
        }
        if observed {
            self.close_committed_tail_field();
        }
    }
}

#[test]
fn committed_enter_browser_retirement_needs_the_actual_break_at_the_caret() {
    for (text, pos, anchor, eligible) in [
        ("текст\n", 6, 6, true),
        ("текст\n\n", 6, 6, true),
        ("текст\n\n", 7, 7, false),
        ("текст\n\n", 6, 7, false),
        ("текст\n\n\n", 6, 6, false),
        ("текст\n", 7, 7, false),
        ("текст\nх", 6, 6, false),
        ("первая\nтекст\n", 13, 13, true),
        ("текст", 5, 5, false),
        ("текст ", 6, 6, false),
        ("текст\n", 6, 5, false),
        ("текст\n", 5, 5, false),
        ("текст\nх", 6, 6, false),
        ("чужой\n", 6, 6, false),
    ] {
        let snapshot = SurroundingTextSnapshot::new(text.to_owned(), pos, anchor);
        assert_eq!(
            completed_line(&snapshot, "текст"),
            eligible,
            "{text:?} {pos}/{anchor}"
        );
        assert!(!completed_line(&snapshot, ""));
    }
}
