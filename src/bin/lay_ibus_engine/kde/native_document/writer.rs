//! A Writer paragraph may publish the newly completed word through IBus
//! without its final separator. Only a fresh, matching document can supply it.
use super::super::desktop::kde;
use super::{
    bounded, bus, AdmissionToken, FocusedWindow, LayIbusEngine, SurroundingTextSnapshot,
    OBSERVATION_BUDGET,
};
use std::io::{BufRead, Read};
use std::time::Instant;

fn at_end(field: &SurroundingTextSnapshot) -> bool {
    !field.has_selection() && field.cursor_pos as usize == field.text.chars().count()
}

fn gtk3_backend(maps: impl Read) -> bool {
    let mut maps = std::io::BufReader::new(maps.take(1024 * 1024));
    let mut line = Vec::new();
    loop {
        line.clear();
        if maps.read_until(b'\n', &mut line).is_err() || !line.ends_with(b"\n") {
            return false;
        }
        let mut fields = line
            .split(u8::is_ascii_whitespace)
            .filter(|f| !f.is_empty());
        if fields.nth(1) == Some(b"r-xp")
            && fields.nth(3) == Some(b"/usr/lib/libreoffice/program/libvclplug_gtk3lo.so")
            && fields.next().is_none()
        {
            return true;
        }
    }
}

fn writer_process(pid: u32) -> bool {
    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
        && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
        && std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| {
            exe == std::path::Path::new("/usr/lib/libreoffice/program/soffice.bin")
        })
}

pub(super) fn matches_writer_window(desktop: &FocusedWindow, deadline: Instant) -> bool {
    writer_process(desktop.pid)
        && writer_window(deadline).is_some_and(|window| kde::same_native_window(desktop, &window))
}

fn writer_window(deadline: Instant) -> Option<FocusedWindow> {
    // The soffice process can also own Calc, Impress and non-document windows.
    let active = crate::kde_focus::read_with_deadline(deadline, false).ok()?;
    let info: serde_json::Value = serde_json::from_str(&active.info).ok()?;
    if info.get("wmClass")?.as_str()? != "libreoffice-writer" {
        return None;
    }
    let window = FocusedWindow::from_info(active.identity, &active.info)?;
    let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid)).ok()?;
    if exe != std::path::Path::new("/usr/lib/libreoffice/program/soffice.bin")
        || !std::fs::File::open(format!("/proc/{}/maps", window.pid)).is_ok_and(gtk3_backend)
    {
        return None;
    }
    Some(window)
}

fn missing_separator(ibus: &SurroundingTextSnapshot, owned: &str) -> bool {
    let Some(word) = owned.strip_suffix(' ') else {
        return false;
    };
    word.ends_with(char::is_alphabetic) && at_end(ibus) && ibus.text.ends_with(word)
}

fn same_completed_line(
    ibus: &SurroundingTextSnapshot,
    paragraph: &SurroundingTextSnapshot,
    owned: &str,
) -> bool {
    missing_separator(ibus, owned)
        && at_end(paragraph)
        && paragraph.text.strip_suffix(' ') == Some(ibus.text.as_str())
        && paragraph.text.ends_with(owned)
}

impl LayIbusEngine {
    fn publish_writer_observation(
        &mut self,
        token: &AdmissionToken,
        deadline: Instant,
        actual: SurroundingTextSnapshot,
    ) {
        if self.context_token.as_ref() == Some(token)
            && self
                .context_admission
                .as_ref()
                .is_some_and(|adapter| adapter.revalidate_bridge(token))
            && Instant::now() < deadline
        {
            self.observe_document_snapshot(Some(actual));
        }
    }

    // Called only during the existing manual bridge request. Do not bind a
    // native editor, issue an edit, or turn a missing callback into a receipt.
    pub(super) async fn observe_writer_separator(&mut self) -> bool {
        let context = &self.client_context;
        if !self.committed_tail.buffer.ends_with(' ')
            || !context.surrounding_text_callback_observed
            || context.native_document_binding.is_some()
            || self.atomic.active
            || self.atomic.speculation
            || self.context_handoff_sealed
            || !self.content_allows_text_assistance()
            || !self.context_word_is_known()
            || self.has_live_composition_state()
            || self.layout_gesture.pending_manual_toggle
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || self.uses_native_terminal_input()
            || self.config.trigger != "double-lshift"
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
            || std::env::var_os("XRDP_SESSION").is_none_or(|id| id.is_empty())
        {
            return true;
        }
        let Some(ibus) = context.surrounding_text_snapshot.as_ref() else {
            return true;
        };
        if !missing_separator(ibus, &self.committed_tail.buffer) {
            return true;
        }
        let Some(token) = self.live_context_token() else {
            return true;
        };
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let Some(start) = writer_window(deadline) else {
            return true;
        };
        // A Writer accessibility paragraph can include a space which
        // GtkIMContext still omits. A relative two-word delete would then
        // erase a neighbour. Await a complete IBus observation instead.
        if self.writer_pair_needs_separator() {
            crate::trace::record(
                r#"{"kind":"ibus_native_document","stage":"writer_separator","status":"pair_needs_ibus"}"#,
            );
            return false;
        }
        let observed = bounded(deadline, async {
            let actual = bus::read_writer_paragraph(start.clone()).await?;
            let current = writer_window(deadline).ok_or("native_no_desktop")?;
            if !kde::native_window_continues(&start, &current) {
                return Err("native_field_changed");
            }
            if !same_completed_line(ibus, &actual, &self.committed_tail.buffer) {
                return Err("writer_separator_mismatch");
            }
            Ok(actual)
        })
        .await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_native_document","stage":"writer_separator","status":"{}"}}"#,
                observed.as_ref().err().copied().unwrap_or("observed")
            ));
        }
        if let Ok(actual) = observed {
            self.publish_writer_observation(&token, deadline, actual);
        }
        true
    }

    fn writer_pair_needs_separator(&self) -> bool {
        self.shared.lock().map_or(true, |s| {
            s.pending_auto_undo.as_ref().is_some_and(|r| {
                r.boundary_forward_action.is_some() && r.visible_tail == self.committed_tail.buffer
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_separator_cannot_stand_in_for_the_two_word_deletion_point() {
        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
        let (mut e, _binding) = super::super::tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        e.client_context.native_document_binding = None;
        e.committed_tail.buffer = format!("они {}", forward.to_text());
        assert!(!e.writer_pair_needs_separator());
        e.remember_pending_ime_boundary_undo(forward);
        assert!(e.writer_pair_needs_separator());
        e.clear_pending_ime_auto_undo("test");
        assert!(!e.writer_pair_needs_separator());
    }

    #[test]
    fn writer_separator_pending_input_keeps_the_old_snapshot_and_revision() {
        use crate::context_admission::WordCompleteness;
        let name = "window_interaction::native_document::writer::tests::writer_separator_pending_input_keeps_the_old_snapshot_and_revision";
        if !crate::space_boundary_pair_tests::isolated_case(name) {
            return;
        }
        for pending in [false, true] {
            let (mut engine, _binding) =
                super::super::tests::observed_native_engine_with_completeness(
                    WordCompleteness::KnownStart,
                );
            engine.client_context.native_document_binding = None;
            let token = engine.live_context_token().unwrap();
            let previous = engine.client_context.surrounding_text_snapshot.clone();
            let before = engine.client_context.surrounding_observation_revision;
            let adapter = engine.context_admission.as_ref().unwrap();
            assert!(adapter.revalidate_bridge(&token));
            if pending {
                adapter.test_queue_word_input();
                assert!(adapter.revalidate(&token));
                assert!(!adapter.revalidate_bridge(&token));
            }
            let actual = SurroundingTextSnapshot::new("пров ".into(), 5, 5);
            engine.publish_writer_observation(
                &token,
                Instant::now() + OBSERVATION_BUDGET,
                actual.clone(),
            );
            assert_eq!(
                engine.client_context.surrounding_text_snapshot,
                if pending { previous } else { Some(actual) }
            );
            assert_eq!(
                before == engine.client_context.surrounding_observation_revision,
                pending
            );
            assert!(!engine.client_context.surrounding_text_callback_observed);
        }
    }

    #[test]
    fn writer_separator_needs_the_entire_same_line_and_two_unselected_ends() {
        let mapping = "a-b r-xp 0 00:01 4 /usr/lib/libreoffice/program/libvclplug_gtk3lo.so\n";
        assert!(gtk3_backend(mapping.as_bytes()));
        for bad in [
            mapping.replace("gtk3", "kf6"),
            mapping.replace("r-xp", "r--p"),
            mapping.replace(".so", ".so (deleted)"),
            mapping.trim_end().into(),
        ] {
            assert!(!gtk3_backend(bad.as_bytes()));
        }
        let end = |text: &str| {
            let n = text.chars().count() as u32;
            SurroundingTextSnapshot::new(text.into(), n, n)
        };
        for (prefix, token) in [("", "проверка"), ("привет ", "проверка"), ("😀 ", "reply")]
        {
            let ibus = end(&format!("{prefix}{token}"));
            let owned = format!("{token} ");
            let exact = end(&format!("{prefix}{owned}"));
            assert!(same_completed_line(&ibus, &exact, &owned));
            for other in [
                &ibus,
                &end(""),
                &end(&format!("x{prefix}{owned}")),
                &end(&format!("{prefix}{owned} ")),
                &end(&format!("{prefix}{token}\u{a0}")),
            ] {
                assert!(!same_completed_line(&ibus, other, &owned));
            }
            assert!(!same_completed_line(&ibus, &exact, "unrelated "));
            assert!(!same_completed_line(&ibus, &exact, token));
            let mut selected = exact.clone();
            selected.anchor_pos -= 1;
            assert!(!same_completed_line(&ibus, &selected, &owned));
            selected.cursor_pos -= 1;
            assert!(!same_completed_line(&ibus, &selected, &owned));
            let mut moved = ibus.clone();
            moved.cursor_pos -= 1;
            assert!(!same_completed_line(&moved, &exact, &owned));
        }
    }
}
