//! Firefox can omit SetSurroundingText when undo keeps the same caret.
//! Only a new explicit gesture may read the missing result. Do not bind a
//! second transport or infer success from the text Lay sent.
use super::super::{desktop::kde, OutcomeProof};
use super::{
    bounded, bus, firefox_hint_geometry::is_firefox_process, LayIbusEngine, NativeFieldIdentity,
    SurroundingTextSnapshot, OBSERVATION_BUDGET,
};
use crate::kde::correction_return::{DocumentReturn, ReturnClient};
use crate::protocol::PendingImeAutoUndo;
use lay::text_edit::VisibleTailSource;
use std::time::Instant;

#[path = "pair_range.rs"]
mod pair_range;

impl LayIbusEngine {
    fn stock_return_document(&self) -> bool {
        let c = &self.client_context;
        c.surrounding_text_supported
            && !c.exact_surrounding_refresh_available
            && c.native_document_binding.is_none()
            && !self.context_handoff_sealed
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
            && !self.atomic.active
            && !self.atomic.speculation
            && !self.has_live_composition_state()
            && !self.exact_replay_quarantine_active()
            && !self.exact_replay_tail_change_quarantined
    }

    pub(crate) fn firefox_spelling_origin(
        &self,
        record: &PendingImeAutoUndo,
    ) -> Option<Box<DocumentReturn>> {
        self.probe_firefox_spelling_origin(record).ok().flatten()
    }

    pub(crate) fn probe_firefox_spelling_origin(
        &self,
        record: &PendingImeAutoUndo,
    ) -> super::NativeResult<Option<Box<DocumentReturn>>> {
        let Some((field, current, editor)) = self.firefox_spelling_observation(record) else {
            return Ok(None);
        };
        let mut origin = self.pin_observed_firefox_return(field, &current)?;
        if let Some(pin) = &mut origin {
            if editor {
                pin.client = ReturnClient::Editor;
            }
        }
        Ok(origin)
    }

    fn firefox_spelling_observation(
        &self,
        record: &PendingImeAutoUndo,
    ) -> Option<(NativeFieldIdentity, super::FocusedWindow, bool)> {
        if record.original.chars().count() != record.replacement.chars().count()
            || self.config.trigger != "double-lshift"
            || !self.client_context.surrounding_text_callback_observed
            || !self.stock_return_document()
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
            || std::env::var_os("XRDP_SESSION").is_none_or(|id| id.is_empty())
        {
            return None;
        }
        let token = self.live_context_token()?;
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let window = kde::observe_focused_window_until(deadline).ok()?;
        let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid)).ok()?;
        if Instant::now() >= deadline {
            return None;
        }
        // Staging is synchronous. Pin the unique accessible under the same
        // deadline as KWin, without waiting for a particular text result.
        let editor = !is_firefox_process(&exe);
        let field = if !editor
            && record.boundary_forward_action.is_some()
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|s| !s.has_selection() && !s.unselected_end())
        {
            async_io::block_on(bounded(deadline, bus::firefox_pair_identity(window))).ok()?
        } else if !editor {
            async_io::block_on(bounded(deadline, bus::focused_document_identity(window))).ok()?
        } else if record.boundary_forward_action.is_some() {
            async_io::block_on(bounded(deadline, bus::focused_editor_pair_identity(window))).ok()?
        } else {
            return None;
        };
        let current = kde::observe_focused_window_until(deadline).ok()?;
        (self.live_context_token().as_ref() == Some(&token)).then_some((field, current, editor))
    }

    pub(super) fn pin_observed_firefox_return(
        &self,
        field: NativeFieldIdentity,
        current: &super::FocusedWindow,
    ) -> super::NativeResult<Option<Box<DocumentReturn>>> {
        if !kde::native_window_continues(&field.desktop, current) {
            // KWin may observe the change before IBus delivers FocusOut.
            return Err("changed_window");
        }
        Ok(self.pin_firefox_return(field))
    }

    pub(super) fn pin_firefox_return(
        &self,
        field: NativeFieldIdentity,
    ) -> Option<Box<DocumentReturn>> {
        Some(Box::new(DocumentReturn {
            token: self.live_context_token()?,
            layout: self.layout_gesture.layout_generation,
            field,
            client: ReturnClient::Firefox,
            range_only: false,
        }))
    }

    pub(super) fn pending_firefox_field(&self) -> Option<&NativeFieldIdentity> {
        let pending = self.committed_tail.pending_visible_postcondition.as_ref()?;
        let record = pending.kde_correction_return.as_ref()?;
        let origin = record
            .kde_repeat
            .as_ref()?
            .document_origin_at_current_revision(self)?;
        if origin.client == ReturnClient::Writer {
            return None;
        }
        let expected = pending.expected_external_snapshot.as_ref()?;
        if !self.client_context.surrounding_text_callback_observed
            || !self.stock_return_document()
            || pending.snapshot.source != VisibleTailSource::ImeCommittedTail
            || pending.snapshot.focus_id.as_deref() != Some(self.path.as_str())
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.feedback.is_some()
            || pending.space_boundary_commit.is_some()
            || pending.native_document.is_some()
            || (record.replacement != pending.expected_suffix
                && !(record.boundary_forward_action.is_some()
                    && pending.expected_suffix.ends_with(&record.replacement)))
            || record.visible_tail != pending.expected_suffix
            || self.committed_tail.buffer != pending.expected_suffix
            || expected
                .pair_neighbors(&pending.expected_suffix)
                .is_none_or(|rest| rest != ("", "") && record.boundary_forward_action.is_none())
        {
            return None;
        }
        Some(&origin.field)
    }

    // Keep the pending mutation fenced. Never let a later matching field
    // resurrect an inverse contradicted by a previous observation.
    fn retire_firefox_repeat(&mut self) {
        if let Some(record) = self
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .and_then(|pending| pending.kde_correction_return.as_mut())
        {
            record.kde_repeat = None;
        }
    }

    async fn read_return_document(
        origin: &NativeFieldIdentity,
    ) -> super::NativeResult<(NativeFieldIdentity, SurroundingTextSnapshot)> {
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        bounded(deadline, async {
            let start = kde::observe_focused_window_until(deadline)?;
            if !kde::native_window_continues(&origin.desktop, &start) {
                return Err("changed_window");
            }
            let (identity, field) =
                Box::pin(bus::read_same_document(start.clone(), origin)).await?;
            let end = kde::observe_focused_window_until(deadline)?;
            if !kde::native_window_continues(&start, &end) {
                return Err("changed_window");
            }
            Ok((identity, field.snapshot))
        })
        .await
    }

    pub(super) async fn read_firefox_projection_return(
        &mut self,
        record: PendingImeAutoUndo,
        origin: NativeFieldIdentity,
    ) -> bool {
        if !self.stock_return_document() || !self.firefox_projection_read_allowed(&record) {
            crate::trace::record(r#"{"kind":"ibus_firefox_layout_return","stage":"ineligible"}"#);
            return false;
        }
        let result = Self::read_return_document(&origin)
            .await
            .and_then(|(identity, actual)| {
                self.confirm_projection_field(record, &origin, &identity, actual)
                    .then_some(())
                    .ok_or("unconfirmed_field")
            });
        crate::trace::record(format!(
            r#"{{"kind":"ibus_firefox_layout_return","stage":"{}"}}"#,
            result.err().unwrap_or("confirmed")
        ));
        result.is_ok()
    }

    pub(super) fn confirm_projection_field(
        &mut self,
        mut record: PendingImeAutoUndo,
        origin: &NativeFieldIdentity,
        identity: &NativeFieldIdentity,
        actual: SurroundingTextSnapshot,
    ) -> bool {
        if !self.stock_return_document()
            || !self.firefox_projection_read_allowed(&record)
            || self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|s| s != &actual)
            || !identity.continues_from(origin)
            || actual.has_selection()
            || actual.cursor_pos as usize != actual.text.chars().count()
        {
            return false;
        }
        if actual.text != record.replacement {
            // The common owner validates a single trailing ASCII space
            // rendered as NBSP, preserving the field, epoch and whole word.
            if self
                .acknowledge_owned_space_tail(&actual.text, None)
                .is_err()
            {
                return false;
            }
            record.replacement.clone_from(&actual.text);
            record.visible_tail.clone_from(&actual.text);
        }
        // An identical stock callback already advanced the bound revision.
        if self.client_context.surrounding_text_snapshot.is_none() {
            self.observe_document_snapshot(Some(actual));
        }
        self.confirm_firefox_projection_repeat(record)
    }

    // AT-SPI alone cannot witness the relative deletion endpoint in
    // Firefox. Wait for IBus itself when text follows the caret.
    fn refuse_unobserved_interior_repeat(&mut self) -> bool {
        if self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .and_then(|p| p.expected_external_snapshot.as_ref())
            .is_some_and(|s| !s.unselected_end())
        {
            self.retire_firefox_repeat();
            return true;
        }
        false
    }

    pub(super) async fn read_firefox_spelling_return(
        &mut self,
        origin: NativeFieldIdentity,
    ) -> bool {
        if self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .and_then(|p| p.expected_external_snapshot.as_ref())
            .is_some_and(|s| !s.unselected_end())
        {
            let confirmed = self.read_interior_pair(&origin).await;
            if !confirmed {
                self.retire_firefox_repeat();
            }
            return confirmed;
        }
        let read = Self::read_return_document(&origin).await;
        if read.is_err() {
            self.retire_firefox_repeat();
        }
        let result = read.and_then(|(identity, actual)| {
            self.confirm_firefox_spelling_field(&identity, actual)
                .then_some(())
                .ok_or("unconfirmed_field")
        });
        crate::trace::record(format!(
            r#"{{"kind":"ibus_firefox_spelling_return","stage":"{}"}}"#,
            result.err().unwrap_or("confirmed")
        ));
        result.is_ok()
    }

    pub(super) fn confirm_firefox_spelling_field(
        &mut self,
        identity: &NativeFieldIdentity,
        actual: SurroundingTextSnapshot,
    ) -> bool {
        if self.refuse_unobserved_interior_repeat() {
            return false;
        }
        let Some(origin) = self.pending_firefox_field() else {
            return false;
        };
        let expected = &self.committed_tail.buffer;
        if !identity.continues_from(origin)
            || actual.has_selection()
            || actual.cursor_pos as usize != expected.chars().count()
            || (actual.text != *expected
                && !expected
                    .strip_suffix(' ')
                    .is_some_and(|body| actual.text.strip_suffix('\u{a0}') == Some(body)))
        {
            self.retire_firefox_repeat();
            return false;
        }
        self.observe_document_snapshot(Some(actual));
        self.observe_visible_postcondition() == OutcomeProof::ExistingPostconditionConfirmed
            && (self.stock_spelling_repeat_is_current() || self.stock_boundary_inverse_is_current())
    }
}
