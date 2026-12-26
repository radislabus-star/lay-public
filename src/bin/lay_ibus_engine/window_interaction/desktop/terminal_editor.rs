//! Encoding only, after TerminalErase was authorized. The shell still
//! receives DEL. A foreground keyboard-protocol line editor would insert DEL
//! literally and expects CSI-u Backspace, within the same CommitText.

mod linux;

use super::FocusedWindow;
use crate::engine::LayIbusEngine;
use crate::window_interaction::IBUS_INPUT_PURPOSE_TERMINAL;
use lay::desktop::LayoutBackend;
use std::time::{Duration, Instant};

// A positive Kitty match without its process is still a match. Keep it
// distinct from another terminal so the manual encoder cannot assume DEL.
#[derive(Clone)]
pub(in crate::window_interaction) enum EditorHost {
    Bound(FocusedWindow),
    Unresolved,
}

impl EditorHost {
    pub(super) fn kitty(window: Option<FocusedWindow>) -> Self {
        window.map_or(Self::Unresolved, Self::Bound)
    }
}

pub(super) fn line_title(info: &str) -> Option<bool> {
    let value = serde_json::from_str::<serde_json::Value>(info).ok()?;
    let title = value
        .get("title")?
        .as_str()
        .filter(|v| !v.trim().is_empty())?;
    Some(title == "kitten")
}

fn same_host(backend: LayoutBackend, start: &FocusedWindow, now: &FocusedWindow) -> bool {
    match backend {
        LayoutBackend::Gnome => start == now,
        LayoutBackend::Kde => super::kde::native_window_continues(start, now),
        _ => false,
    }
}

fn line_erase(count: u32) -> String {
    "\x1b[127u".repeat(count as usize)
}

// Corroboration for the encoding of an already authorized edit. The
// process is not an edit owner. Two tabs can share a GUI and a title.
#[derive(Clone)]
pub(in crate::window_interaction) struct ReadSample {
    at: Instant,
    owner: crate::context_admission::AdmissionToken,
    epoch: u64,
    host: FocusedWindow,
    line: linux::Line,
    counts: (u64, u64),
    second: Option<(u64, u64)>,
}

// A layout handoff can bind a new owner after the last cursor update.
// Keep just the last confirmed reader, never its samples or a past token.
// This can start a fresh measurement, never choose bytes for the edit.
#[derive(Clone, Debug)]
pub(crate) struct TerminalReader {
    desktop: LayoutBackend,
    field: String,
    host: FocusedWindow,
    line: linux::Line,
    observed: Instant,
}

fn same_reader_field(
    previous: (LayoutBackend, &str, Instant),
    desktop: LayoutBackend,
    field: &str,
    now: Instant,
) -> bool {
    previous.0 == desktop
        && previous.1 == field
        && now
            .checked_duration_since(previous.2)
            .is_some_and(|age| age < crate::tail_memory::IME_AUTO_UNDO_MAX_AGE)
}

fn active_line(before: (u64, u64), after: (u64, u64)) -> Result<bool, ()> {
    // The title editor requests modifier keys in the Kitty protocol.
    // The next Shift press is one CSI-u record. Nothing is injected.
    const SHIFT_LEN: u64 = b"\x1b[57441;2u".len() as u64;
    match (after.0.checked_sub(before.0), after.1.checked_sub(before.1)) {
        (Some(SHIFT_LEN), Some(1)) => Ok(true),
        _ => Err(()),
    }
}

impl LayIbusEngine {
    fn direct_title_terminal(&self) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Gnome
            && !self.client_context.surrounding_text_supported
            && self.client_context.content_purpose == IBUS_INPUT_PURPOSE_TERMINAL
    }

    // Purpose 10 can enter through the direct terminal contract, without
    // the purpose-0 desktop probe. Observe once when the cursor is bound.
    // This cache must never vote on ordinary key delivery or tail ownership.
    pub(in crate::window_interaction) async fn observe_direct_terminal_editor(&mut self) {
        let serial = self.client_context.focus_serial;
        if !self.direct_title_terminal()
            || self.content_is_sensitive()
            || self.client_context.direct_editor_focus == Some(serial)
        {
            return;
        }
        let deadline = Instant::now() + Duration::from_millis(12);
        let observation = super::gnome::editor_window_until(deadline).await;
        // A missing reply may not supply a reader. On a manual operation
        // the late probe below must independently resolve this case.
        self.client_context.direct_editor_focus = Some(serial);
        self.client_context.terminal_editor_host = observation
            .ok()
            .flatten()
            .map(|(host, _)| EditorHost::Bound(host));
    }

    fn observed_editor_host(&self) -> Option<&FocusedWindow> {
        let ctx = &self.client_context;
        if self.direct_title_terminal() {
            if ctx.direct_editor_focus != Some(ctx.focus_serial) {
                return None;
            }
        } else if ctx.terminal_focus_probe_serial != Some(ctx.focus_serial)
            || ctx.terminal_focus_receipt.is_none()
            || ctx.terminal_focus_receipt != self.terminal_input_focus_receipt()
        {
            return None;
        }
        match ctx.terminal_editor_host.as_ref()? {
            EditorHost::Bound(host) => Some(host),
            EditorHost::Unresolved => None,
        }
    }

    fn previous_reader(
        &self,
        owner: &crate::context_admission::AdmissionToken,
        at: Instant,
    ) -> Option<Box<TerminalReader>> {
        let state = self.shared.try_lock().ok()?;
        let reader = state.last_terminal_reader.as_ref()?;
        (self.owns_shared_context_state(&state)
            && state.handoff_tail_epoch == self.committed_tail.epoch
            && same_reader_field(
                (reader.desktop, &reader.field, reader.observed),
                self.config.active_layout_backend(),
                &owner.exact_field_receipt(),
                at,
            ))
        .then(|| reader.clone())
    }

    // Only on a plain configured Shift release. No desktop calls,
    // keyboard output, waiting, or inspection of terminal contents.
    pub(crate) fn sample_terminal_editor(&mut self) {
        let prior = self.client_context.terminal_editor_sample.take();
        if self.committed_tail.buffer.is_empty()
            || self.content_is_sensitive()
            || !matches!(
                self.config.active_layout_backend(),
                LayoutBackend::Gnome | LayoutBackend::Kde
            )
        {
            return;
        }
        let Some(owner) = self.live_context_token() else {
            return;
        };
        let at = Instant::now();
        let current = self
            .observed_editor_host()
            .filter(|_| self.uses_native_terminal_input());
        let hint = if current.is_none() && self.observed_editor_host().is_none() {
            self.previous_reader(&owner, at)
        } else {
            None
        };
        let Some(host) = current.or_else(|| hint.as_ref().map(|r| &r.host)) else {
            return;
        };
        let deadline = at + Duration::from_millis(2);
        let epoch = self.committed_tail.epoch;
        let mut sample = prior.filter(|p| {
            p.owner == owner
                && p.epoch == epoch
                && at.saturating_duration_since(p.at)
                    <= Duration::from_millis(self.config.shift_window_ms)
        });
        if let Some(first) = &mut sample {
            // Keep a failed pair inconclusive. Never promote a second release
            // to a first sample within the pair.
            first.second = if first.host == *host && first.second.is_none() {
                linux::read_counts(&first.line).filter(|_| Instant::now() < deadline)
            } else {
                None
            };
        } else if let linux::Prompt::Line(line) = linux::observe(host.pid, deadline) {
            if hint.as_ref().is_some_and(|r| r.line != line) {
                return;
            }
            if let Some(counts) = linux::read_counts(&line).filter(|_| Instant::now() < deadline) {
                sample = Some(Box::new(ReadSample {
                    at,
                    owner,
                    epoch,
                    host: host.clone(),
                    line,
                    counts,
                    second: None,
                }));
            }
        }
        self.client_context.terminal_editor_sample = sample;
    }

    // None selects the original DEL encoding. All conflicting observations
    // fail before the first effect of the existing authorized manual edit.
    pub(crate) async fn terminal_editor_prefix(
        &mut self,
        count: u32,
    ) -> Result<Option<String>, ()> {
        let sample = self.client_context.terminal_editor_sample.take();
        let backend = self.config.active_layout_backend();
        if !matches!(backend, LayoutBackend::Gnome | LayoutBackend::Kde)
            || count == 0
            || self.content_is_sensitive()
            || !self.uses_native_terminal_input()
        {
            return Ok(None);
        }
        let deadline = Instant::now() + Duration::from_millis(32);
        // The direct terminal path can lack a new cursor after a factory
        // change. Require a *current* desktop observation on the bridge.
        if sample.is_some() && self.direct_title_terminal() && self.observed_editor_host().is_none()
        {
            self.observe_direct_terminal_editor().await;
            self.editor_bridge()?;
        }
        let Some(host) = self.observed_editor_host() else {
            // Includes an unresolved process on a confirmed Kitty window.
            if sample.is_some() || self.client_context.terminal_editor_host.is_some() {
                return Err(());
            }
            if self.direct_title_terminal() {
                // Some clients start without a cursor observation. A late
                // discovery can veto the edit, never select the new encoding.
                let current = super::gnome::editor_window_until(deadline).await?;
                if Instant::now() >= deadline
                    || current.is_some_and(|(h, _)| {
                        linux::observe(h.pid, deadline) != linux::Prompt::Absent
                    })
                {
                    return Err(());
                }
                self.editor_bridge()?;
            }
            return Ok(None);
        };
        let prompt = linux::observe(host.pid, deadline);
        if prompt == linux::Prompt::Absent && sample.is_none() {
            return Ok(None);
        }
        let linux::Prompt::Line(line) = prompt else {
            return Err(());
        };
        let before = sample.as_ref().ok_or(())?;
        if !same_host(backend, &before.host, host)
            || before.line != line
            || before.epoch != self.committed_tail.epoch
            || before.at.elapsed() > Duration::from_millis(self.config.shift_window_ms)
        {
            return Err(());
        }
        let (current, named) = match backend {
            LayoutBackend::Gnome => super::gnome::editor_window_until(deadline).await?,
            LayoutBackend::Kde => super::kde::editor_window_until(deadline),
            _ => None,
        }
        .ok_or(())?;
        if !same_host(backend, host, &current)
            || linux::observe(host.pid, deadline) != linux::Prompt::Line(line)
            || before.owner != *self.editor_bridge()?
            || Instant::now() >= deadline
        {
            return Err(());
        }
        let latest = linux::read_counts(&before.line).ok_or(())?;
        let editor = verified_recipient(named, before.counts, before.second, latest)?;
        if Instant::now() >= deadline || before.owner != *self.editor_bridge()? {
            return Err(());
        }
        if !editor {
            return Ok(None);
        }
        if let Ok(mut state) = self.shared.try_lock() {
            if self.owns_shared_context_state(&state) {
                state.last_terminal_reader = Some(Box::new(TerminalReader {
                    desktop: backend,
                    field: before.owner.exact_field_receipt(),
                    host: current,
                    line: before.line.clone(),
                    observed: Instant::now(),
                }));
            }
        }
        crate::trace::record(format!(
            r#"{{"kind":"ibus_terminal_encoding","status":"csi_u","backspaces":{count}}}"#
        ));
        Ok(Some(line_erase(count)))
    }

    fn editor_bridge(&self) -> Result<&crate::context_admission::AdmissionToken, ()> {
        let token = self.context_bridge_token.as_ref().ok_or(())?;
        if self.context_token.as_ref() != Some(token)
            || !self
                .context_admission
                .as_ref()
                .is_some_and(|a| a.revalidate_bridge(token))
        {
            return Err(());
        }
        Ok(token)
    }
}

fn verified_recipient(
    named: bool,
    first: (u64, u64),
    second: Option<(u64, u64)>,
    latest: (u64, u64),
) -> Result<bool, ()> {
    if second != Some(latest) {
        return Err(());
    }
    if named {
        active_line(first, latest)
    } else if latest == first {
        // The current window excludes the title editor, and the known
        // helper in the other tab did not consume the modifier.
        Ok(false)
    } else {
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_missing_process_on_a_kitty_match_vetoes_only_manual_erase() {
        use lay::config::LayConfig;
        use std::sync::{Arc, Mutex};
        for backend in ["gnome", "kde"] {
            let mut engine = LayIbusEngine::new(
                "/engine/term_pid".into(),
                Arc::new(Mutex::new(Default::default())),
                false,
                true,
                LayConfig {
                    layout_backend: backend.into(),
                    ..Default::default()
                },
            );
            let ctx = &mut engine.client_context;
            ctx.focus_receipt = Some("terminal".into());
            ctx.content_purpose = 0;
            ctx.preedit_text_supported = true;
            ctx.cursor_cell_width = 9;
            assert!(engine.finish_terminal_focus_probe(Some("terminal"), true));
            for info in [r#"{}"#, r#"{"pid":0}"#, r#"{"pid":""}"#] {
                engine.client_context.terminal_editor_host = Some(EditorHost::kitty(
                    FocusedWindow::from_info("w".into(), info),
                ));
                assert!(engine.uses_native_terminal_input());
                assert_eq!(
                    async_io::block_on(engine.terminal_editor_prefix(6)),
                    Err(())
                );
                assert!(engine.uses_native_terminal_input());
            }
            // A different terminal has no Kitty observation at all.
            engine.client_context.terminal_editor_host = None;
            assert_eq!(
                async_io::block_on(engine.terminal_editor_prefix(6)),
                Ok(None)
            );
        }
    }

    #[test]
    fn editor_rejects_missed_delayed_or_switched_recipient() {
        let a = (24, 17);
        let b = (34, 18);
        assert_eq!(verified_recipient(true, a, Some(b), b), Ok(true));
        assert_eq!(verified_recipient(false, a, Some(a), a), Ok(false));
        for (named, second, latest) in [
            (true, None, b),
            (false, None, a),
            (true, Some(a), a),
            (true, Some(a), b),
            (false, Some(a), b),
            (false, Some(b), b),
            (true, Some(b), (44, 19)),
        ] {
            assert_eq!(verified_recipient(named, a, second, latest), Err(()));
        }
    }

    #[test]
    fn editor_reader_hint_expires_and_is_bound_to_desktop_and_field() {
        let now = Instant::now();
        let start = (LayoutBackend::Kde, "input-1", now);
        assert!(same_reader_field(
            start,
            LayoutBackend::Kde,
            "input-1",
            now + Duration::from_secs(2)
        ));
        assert!(!same_reader_field(
            start,
            LayoutBackend::Gnome,
            "input-1",
            now
        ));
        assert!(!same_reader_field(
            start,
            LayoutBackend::Kde,
            "input-2",
            now
        ));
        assert!(!same_reader_field(
            start,
            LayoutBackend::Kde,
            "input-1",
            now + Duration::from_secs(31)
        ));
        assert!(!same_reader_field(
            start,
            LayoutBackend::Kde,
            "input-1",
            now - Duration::from_millis(1)
        ));
    }

    #[test]
    fn editor_requires_one_modifier_read_from_the_same_line() {
        let start = (801, 31);
        assert_eq!(active_line(start, (811, 32)), Ok(true));
        assert_eq!(active_line(start, start), Err(()));
        for other in [
            (801, 32),
            (811, 31),
            (811, 33),
            (800, 30),
            (821, 33),
            (802, 32),
        ] {
            assert_eq!(active_line(start, other), Err(()));
        }
    }

    #[test]
    fn editor_never_treats_a_late_read_as_a_shell() {
        let start = (801, 31);
        assert!(active_line(start, start).is_err());
    }

    #[test]
    fn editor_uses_one_backspace_per_authorized_erase_only() {
        assert_eq!(line_erase(0), "");
        assert_eq!(line_erase(2), "\x1b[127u\x1b[127u");
        assert_eq!(line_erase(6).matches("\x1b[127u").count(), 6);
    }

    #[test]
    fn editor_requires_the_window_owner_and_exact_overlay_title() {
        assert_eq!(line_title(r#"{"title":"kitten"}"#), Some(true));
        assert_eq!(line_title(r#"{"title":"kitten - shell"}"#), Some(false));
        for unavailable in [
            "",
            "{}",
            r#"{"title":null}"#,
            r#"{"title":" "}"#,
            r#"{"title":2}"#,
            r#"{"appId":"kitten"}"#,
        ] {
            assert_eq!(line_title(unavailable), None);
        }
        let a = FocusedWindow {
            pid: 123,
            identity: "A".into(),
        };
        let b = FocusedWindow {
            pid: 123,
            identity: "B".into(),
        };
        let new_pid = FocusedWindow {
            pid: 124,
            identity: "A".into(),
        };
        for backend in [LayoutBackend::Gnome, LayoutBackend::Kde] {
            assert!(same_host(backend, &a, &a));
            assert!(!same_host(backend, &a, &b));
            assert!(!same_host(backend, &a, &new_pid));
        }
        assert!(!same_host(LayoutBackend::X11, &a, &a));
    }
}
