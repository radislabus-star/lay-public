//! Select Firefox's delayed preedit echo; the existing word witness owns proof.
use super::{
    firefox_hint_geometry::is_firefox_process, LayIbusEngine, SurroundingTextSnapshot, IO_BUDGET,
};
use lay::desktop::LayoutBackend;
use std::time::Instant;

fn partial_deletion_bytes(
    scope: &crate::protocol::ExactManualToggleSuppression,
    prior: &SurroundingTextSnapshot,
) -> Option<usize> {
    scope
        .observed_external_prefix
        .as_deref()
        .and_then(|external| prior.text.strip_prefix(external))
        .and_then(|tail| tail.strip_prefix(&scope.unchanged_prefix))
        .filter(|&old| {
            !old.is_empty()
                && old.len() < scope.original_suffix.len()
                && scope.original_suffix.starts_with(old)
                && !scope.replacement.starts_with(old)
        })
        .map(str::len)
}

fn matches_erased_separator(prefix: &str, current: &SurroundingTextSnapshot) -> bool {
    prefix.strip_suffix(' ').is_some_and(|body| {
        !body.is_empty()
            && !body.ends_with(char::is_whitespace)
            && current.text.strip_suffix('\u{a0}') == Some(body)
    })
}

impl LayIbusEngine {
    /// Two managed appends can precede one Reset. Only the penultimate
    /// whole-field receipt needs the extra foreground check on stock X11.
    pub(crate) fn kde_firefox_stock_append_prefix(
        &self,
        snapshot: &SurroundingTextSnapshot,
    ) -> bool {
        let Some(pending) = self.context_reset_rereceipt.as_ref() else {
            return false;
        };
        !pending.confirmed
            && pending.awaiting_owned_append_receipt
            && !snapshot.has_selection()
            && !snapshot.text.is_empty()
            && pending
                .token_text
                .strip_prefix(&snapshot.text)
                .is_some_and(|s| s.chars().count() == 1)
            && snapshot.cursor_pos as usize == snapshot.text.chars().count()
            && self.config.active_layout_backend() == LayoutBackend::Kde
            && self.client_context.surrounding_text_supported
            && !self.client_context.exact_surrounding_refresh_available
            && self.client_context.native_document_binding.is_none()
            && !self.atomic.active
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
            && !self.context_handoff_sealed
    }

    // Only the two relevant delayed shapes need an extra observation of
    // the foreground application. In particular, ordinary callbacks with
    // neither native progress nor a pending Reset stop before the probe.
    pub(crate) fn kde_firefox_delayed_replacement_candidate(
        &self,
        snapshot: &SurroundingTextSnapshot,
    ) -> bool {
        let candidate = if self.client_context.native_replay_progress.is_some() {
            snapshot.text.ends_with('\u{a0}')
                || (snapshot.cursor_pos as usize).saturating_add(1) < snapshot.text.chars().count()
        } else {
            self.context_reset_rereceipt.is_some()
                && self.client_context.surrounding_text_snapshot.is_none()
                && (self.kde_firefox_first_delayed_deletion(snapshot)
                    || self.kde_closed_replay_erased_separator(
                        self.client_context.surrounding_observation_revision,
                        snapshot,
                    ))
        };
        candidate
            && self.config.active_layout_backend() == LayoutBackend::Kde
            && !self.client_context.exact_surrounding_refresh_available
            && self.client_context.surrounding_text_supported
            && self.client_context.native_document_binding.is_none()
            && !self.atomic.active
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
            && !self.context_handoff_sealed
            && !snapshot.has_selection()
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|s| !s.is_empty())
    }

    // A stock Firefox Reset can separate two deletion reports *after*
    // the final Space. No later key will have cached the first report.
    pub(crate) fn kde_closed_replay_partial_deletion(&self) -> Option<usize> {
        let prior = self.client_context.surrounding_text_snapshot.as_ref()?;
        let scope = self.exact_replay_reset_provenance(true)?;
        let remaining = partial_deletion_bytes(&scope, prior)?;
        (self.stock_pair_client()
            && !prior.has_selection()
            && prior.cursor_pos as usize == prior.text.chars().count()
            && self.exact_replay_contains_prior_snapshot(prior))
        .then_some(remaining)
    }

    pub(crate) fn kde_closed_replay_deletion_regressed(
        &self,
        firefox: bool,
        previous: Option<&SurroundingTextSnapshot>,
        previous_revision: u64,
    ) -> bool {
        let Some(delivery) = self
            .context_reset_rereceipt
            .as_ref()
            .and_then(|p| p.delivered_space)
        else {
            return false;
        };
        let Some(limit) = delivery.remaining_old_bytes else {
            return false;
        };
        // A second observation without Reset has no new foreground probe.
        // The separator was already authenticated in the preceding callback.
        let after_separator = delivery.original_revision.checked_add(1) == Some(previous_revision)
            && previous.is_some_and(|s| {
                self.kde_closed_replay_erased_separator(delivery.original_revision, s)
            });
        (firefox || after_separator)
            && self
                .kde_closed_replay_partial_deletion()
                .is_some_and(|n| after_separator || n >= limit)
    }

    pub(crate) fn kde_closed_replay_erased_separator(
        &self,
        previous_revision: u64,
        current: &SurroundingTextSnapshot,
    ) -> bool {
        let Some(delivery) = self
            .context_reset_rereceipt
            .as_ref()
            .and_then(|p| p.delivered_space)
        else {
            return false;
        };
        if !matches!(delivery.remaining_old_bytes, Some(1..))
            || delivery.original_revision != previous_revision
            || current.has_selection()
            || current.cursor_pos as usize != current.text.chars().count()
            || !current.text.ends_with('\u{a0}')
            || !self.stock_pair_client()
        {
            return false;
        }
        let Some(scope) = self.exact_replay_reset_provenance(true) else {
            return false;
        };
        let Some(external) = scope.observed_external_prefix.as_deref() else {
            return false;
        };
        let prefix = format!("{external}{}", scope.unchanged_prefix);
        scope.expires_at == delivery.deadline
            && scope.original_suffix.ends_with([' ', '\u{a0}'])
            && scope.replacement.ends_with(' ')
            && matches_erased_separator(&prefix, current)
    }

    // The first actual view can be a deletion from the old word after
    // the final Space press. Never treat it as an edit or a target prefix.
    pub(crate) fn kde_firefox_first_delayed_deletion(
        &self,
        snapshot: &SurroundingTextSnapshot,
    ) -> bool {
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || self.client_context.exact_surrounding_refresh_available
            || snapshot.has_selection()
            || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return false;
        }
        let Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope)) =
            self.committed_tail.autocorrect_suppression.as_ref()
        else {
            return false;
        };
        partial_deletion_bytes(scope, snapshot).is_some()
            && scope.replacement.ends_with(char::is_whitespace)
            && (scope.source_token.is_none()
                || self.completed_exact_replay_boundary_provenance().as_ref() == Some(scope))
            && self.exact_replay_contains_prior_snapshot(snapshot)
            && self.native_replay_processed(scope.epoch, &scope.path, scope.target_layout_is_ru)
    }

    /// Two observations of the same authenticated native replacement. The
    /// previous source must actually have shrunk. No earlier target suffix
    /// can excuse a backwards cursor. This preserves an inert wait only.
    pub(crate) fn kde_firefox_first_replacement_progress(
        &self,
        previous_revision: u64,
        current: &SurroundingTextSnapshot,
    ) -> bool {
        let Some(receipt) = &self.client_context.native_replay_progress else {
            return false;
        };
        let previous = &receipt.snapshot;
        let scope = &receipt.scope;
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || self.client_context.exact_surrounding_refresh_available
            || receipt.observation_revision != previous_revision
            || receipt.focus_serial != self.client_context.focus_serial
            || receipt.layout_generation != self.layout_gesture.layout_generation
            || previous.has_selection()
            || previous.cursor_pos as usize != previous.text.chars().count()
            || current.has_selection()
        {
            return false;
        }
        let Some(external) = &scope.observed_external_prefix else {
            return false;
        };
        let prefix = format!("{external}{}", scope.unchanged_prefix);
        let Some(old) = previous.text.strip_prefix(&prefix) else {
            return false;
        };
        // Erasing the second word can make the separator nonbreaking.
        // A later final observation is still matched literally.
        let erased = current.cursor_pos as usize == current.text.chars().count()
            && matches_erased_separator(&prefix, current);
        let advancing = current.text.strip_prefix(&prefix).is_some_and(|new| {
            // With an active word Firefox may replace the visible letters
            // in place before moving the caret from the edit origin. Keep
            // this first, equal-width exchange inert. A closing separator,
            // foreign surface or earlier target is not such an exchange.
            let exchanged_at_origin = current.cursor_pos as usize == prefix.chars().count()
                && new.chars().count() == old.chars().count()
                && scope.original_suffix.chars().all(char::is_alphabetic)
                && scope.replacement.chars().all(char::is_alphabetic);
            new.len() < scope.replacement.len()
                && scope.replacement.starts_with(new)
                && (current.cursor_pos as usize > prefix.chars().count() || exchanged_at_origin)
                && (current.cursor_pos as usize).saturating_add(1) < current.text.chars().count()
        });
        let replacement_presses = scope
            .native_press_count
            .saturating_sub(scope.original_suffix.chars().count());
        // The last deletion may reach Firefox after the first insert,
        // with the same temporary NBSP both before and after Space.
        // Validate the live pair now. Only the later exact field may
        // confirm a handoff, never the transient separator by itself.
        let erased_word = erased
            && ((scope.original_suffix.ends_with([' ', '\u{a0}'])
                && scope.replacement.ends_with([' ', '\u{a0}']))
                || (scope.original_suffix.chars().all(char::is_alphabetic)
                    && scope.replacement.chars().all(char::is_alphabetic)));
        !old.is_empty()
            && old.len() < scope.original_suffix.len()
            && scope.original_suffix.starts_with(old)
            && !scope.replacement.starts_with(old)
            && (erased || advancing)
            && scope.held_boundary.is_none()
            && (scope.source_token.is_none()
                || self.exact_replay_reset_provenance(!erased_word).as_ref() == Some(scope))
            && self.exact_replay_scope_pair().0.as_ref() == Some(scope)
            && (self.native_replay_processed(scope.epoch, &scope.path, scope.target_layout_is_ru)
                // Firefox can coalesce the erasure until several replacement
                // presses have arrived. Only the exact in-flight sequence may
                // wait for a fresh result. Completion uses the check above.
                || (erased
                    && (1..scope.replacement.chars().count()).contains(&replacement_presses)
                    && self.committed_tail.epoch.wrapping_sub(scope.epoch) as usize
                        == scope.native_press_count
                    && Instant::now() <= scope.expires_at
                    && self.exact_replay_scope_is_current_except_expiry(scope)))
    }

    /// Called only for a verified first replacement observation. A handed-off
    /// replay still receiving its closing keys needs another Reset, not an
    /// ordinary suffix acknowledgement of the partially typed word.
    pub(crate) fn kde_firefox_erasure_precedes_boundary(&self) -> bool {
        matches!(
            self.committed_tail.autocorrect_suppression.as_ref(),
            Some(crate::protocol::AutocorrectSuppression::ExactReplay(scope))
                if scope.source_token.is_some()
                    && scope.native_press_count
                        < scope.original_suffix.chars().count() + scope.replacement.chars().count()
        )
    }

    /// Firefox can finish the preedit in field A before sending its first
    /// surrounding snapshot, with field B already accepting CommitText.
    /// The projection belongs to the existing preedit until Reset.
    pub(crate) fn stock_firefox_projection_candidate(&self) -> bool {
        self.config.active_layout_backend() == LayoutBackend::Kde
            && self.client_context.surrounding_text_supported
            && !self.client_context.exact_surrounding_refresh_available
            && self.client_context.native_document_binding.is_none()
            && self.composition.legacy_word_preedit_active
            && !self.composition.buffer.is_empty()
            && !self.atomic.active
            && !self.content_is_sensitive()
            && !self.uses_native_terminal_input()
    }

    pub(crate) fn kde_firefox_owns_stock_projection(&self) -> bool {
        self.stock_firefox_projection_candidate()
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|s| !s.is_empty())
            && self.kde_firefox_preedit_echo_client_is_current()
    }

    /// Only an inert candidate for the existing current-Firefox observation.
    /// It never confirms a client result or creates an edit/word receipt.
    pub(crate) fn kde_firefox_native_erased_boundary_echo(
        &self,
        snapshot: &SurroundingTextSnapshot,
    ) -> bool {
        if self.config.active_layout_backend() != LayoutBackend::Kde
            || !self.client_context.exact_surrounding_refresh_available
            || self.atomic.active
            || snapshot.has_selection()
            || snapshot.cursor_pos as usize != snapshot.text.chars().count()
        {
            return false;
        }
        let (Some(local), Some(shared)) = self.exact_replay_scope_pair() else {
            return false;
        };
        let deletes = local.original_suffix.chars().count();
        let distance = self.committed_tail.epoch.wrapping_sub(local.epoch) as usize;
        let complete = deletes.saturating_add(local.replacement.chars().count());
        if local != shared
            || local.held_boundary.is_some()
            || deletes == 0
            || distance < deletes
            || distance > complete
            || local.native_press_count != distance
            || (distance < complete && Instant::now() > local.expires_at)
            || !self.exact_replay_scope_is_current_except_expiry(&local)
        {
            return false;
        }
        let Some(external) = local.observed_external_prefix.as_deref() else {
            return false;
        };
        // Firefox reflows the now-trailing separator after erasure. Compare the
        // whole field and only that final run; never normalize letters, internal
        // separators, selection or caret position into a matching receipt.
        let erased = format!("{external}{}", local.unchanged_prefix);
        let boundary = |ch| matches!(ch, ' ' | '\u{a0}');
        let expected_body = erased.trim_end_matches(boundary);
        let actual_body = snapshot.text.trim_end_matches(boundary);
        let closing = erased.chars().count() - expected_body.chars().count();
        closing > 0
            && !expected_body.is_empty()
            && actual_body == expected_body
            && snapshot.text.chars().count() - actual_body.chars().count() == closing
    }

    pub(crate) fn kde_firefox_owned_append_caret_echo_matches(
        previous: &SurroundingTextSnapshot,
        current: &SurroundingTextSnapshot,
        token: &str,
    ) -> bool {
        let prefix = previous
            .text
            .rsplit(crate::preedit::is_observed_word_boundary)
            .next()
            .unwrap_or("");
        let Some(appended) = token
            .strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
        else {
            return false;
        };
        !prefix.is_empty()
            && !crate::preedit::is_observed_word_boundary(appended)
            && !previous.has_selection()
            && !current.has_selection()
            && previous.cursor_pos as usize == previous.text.chars().count()
            && current.cursor_pos == previous.cursor_pos
            && current.text == format!("{}{appended}", previous.text)
    }

    pub(crate) fn kde_firefox_owned_append_caret_echo_settles(
        previous: &SurroundingTextSnapshot,
        current: &SurroundingTextSnapshot,
        token: &str,
    ) -> bool {
        let prefix = previous
            .text
            .rsplit(crate::preedit::is_observed_word_boundary)
            .next()
            .unwrap_or("");
        let external = &previous.text[..previous.text.len() - prefix.len()];
        !prefix.is_empty()
            && token.starts_with(prefix)
            && !previous.has_selection()
            && !current.has_selection()
            && (previous.cursor_pos as usize <= previous.text.chars().count())
            && previous.text.chars().count() - previous.cursor_pos as usize <= 1
            && current.cursor_pos > previous.cursor_pos
            && current.cursor_pos as usize == current.text.chars().count()
            && current.text.starts_with(&previous.text)
            && format!("{external}{token}").starts_with(&current.text)
    }

    /// An inert partial readback preserves its preceding whole actual field,
    /// including external context. The ordinary exact receipt still owns edits.
    pub(crate) fn kde_firefox_owned_prefix_progress(
        anchor: &SurroundingTextSnapshot,
        previous: &SurroundingTextSnapshot,
        current: &SurroundingTextSnapshot,
        token: &str,
    ) -> bool {
        let anchor_word = anchor
            .text
            .rsplit(crate::preedit::is_observed_word_boundary)
            .next()
            .unwrap_or("");
        let external = &anchor.text[..anchor.text.len() - anchor_word.len()];
        let expected = format!("{external}{token}");
        !anchor_word.is_empty()
            && !anchor.has_selection()
            && anchor.cursor_pos as usize == anchor.text.chars().count()
            && token.starts_with(anchor_word)
            && previous.text.starts_with(&anchor.text)
            && current.text != expected
            && expected.starts_with(&current.text)
            && Self::kde_firefox_owned_append_caret_echo_settles(previous, current, token)
    }

    pub(crate) fn kde_firefox_erased_preedit_snapshot_matches(
        snapshot: &SurroundingTextSnapshot,
        prefix: &str,
        suffix: &str,
        cursor: u32,
        erased: char,
    ) -> bool {
        !snapshot.has_selection()
            && snapshot.cursor_pos == cursor
            && snapshot
                .text
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.strip_prefix(erased) == Some(suffix))
    }

    pub(crate) fn kde_firefox_preedit_echo_client_is_current(&self) -> bool {
        if self.config.active_layout_backend() != LayoutBackend::Kde {
            return false;
        }
        let Some(token) = self.live_context_token() else {
            return false;
        };
        let deadline = Instant::now() + IO_BUDGET;
        let Ok(window) = super::super::desktop::kde::observe_focused_window_until(deadline) else {
            return false;
        };
        let Ok(exe) = std::fs::read_link(format!("/proc/{}/exe", window.pid)) else {
            return false;
        };
        Instant::now() < deadline
            && is_firefox_process(&exe)
            && self.live_context_token() == Some(token)
    }
}
