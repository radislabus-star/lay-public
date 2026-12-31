use super::output::EngineOutput;
use lay::desktop::LayoutBackend;
use std::time::Instant;
use zbus::fdo;

use super::composition_commit::ActiveCompositionCommit;
use super::engine::{
    LayIbusEngine, SurroundingTextSnapshot, WordInputMode, IBUS_INPUT_PURPOSE_TERMINAL,
};
use super::protocol::{
    has_command_modifier, has_only_control_modifier, KEY_BACKSPACE, KEY_DOWN, KEY_END, KEY_ENTER,
    KEY_HOME, KEY_KP_ENTER, KEY_LEFT, KEY_RIGHT, KEY_SPACE, KEY_TAB, KEY_UP,
};

/// Expected native peer for the current manual edit. A client label
/// only selects the observation. It is never a range or write grant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ManualEntry {
    Gtk3,
    Gtk4,
    Qt6,
}

impl SurroundingTextSnapshot {
    pub(crate) fn at_preedit_boundary(&self) -> bool {
        let cursor = self.cursor_pos as usize;
        let chars = self.text.chars().count();
        !self.has_selection()
            && cursor <= chars
            && (cursor == 0
                || self
                    .text
                    .chars()
                    .nth(cursor - 1)
                    .is_some_and(crate::preedit::is_observed_word_boundary))
            && (cursor == chars
                || self
                    .text
                    .chars()
                    .nth(cursor)
                    .is_some_and(crate::preedit::is_observed_word_boundary))
    }

    pub(crate) fn observes_completed_line(&self, tail: &str) -> bool {
        if tail.is_empty() || self.has_selection() {
            return false;
        }
        // Chrome may expose an extra LF after the caret of its empty last line.
        // Require the real LF before the caret and keep every other character.
        let text = self.text.as_str();
        let before = match text.chars().count().checked_sub(self.cursor_pos as usize) {
            Some(0) => Some(text),
            Some(1) => text.strip_suffix('\n'),
            _ => None,
        };
        before
            .and_then(|prefix| prefix.strip_suffix('\n'))
            .is_some_and(|line| line.ends_with(tail))
    }
}

impl LayIbusEngine {
    /// This veto applies only to automatic changes. The literal composition
    /// keeps its identity for display, explicit Tab and manual gestures.
    pub(super) fn legacy_insertion_blocks_autocorrect(&self) -> bool {
        self.composition.legacy_word_preedit_active && self.composition.legacy_preedit_joins_word
    }

    fn finish_legacy_insertion(&mut self, recheck_boundary: bool) {
        self.retire_legacy_word_preedit_ownership_if_empty();
        if recheck_boundary && self.composition.buffer.is_empty() {
            // Space and Tab insert on the left of the caret. Text to its
            // right may still be part of a word. Never reuse the old verdict.
            self.composition.preedit_cursor_epoch = Some(self.committed_tail.epoch);
        }
    }

    /// The managed input owner finishes ordinary user Space before an already
    /// selected boundary action may use the existing client postcondition.
    pub(super) async fn commit_space_boundary_continuation(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        mut pending: super::engine::PendingSpaceBoundaryCommit,
    ) -> fdo::Result<bool> {
        if !emitter.is_legacy()
            || !(self.composition.legacy_word_preedit_active
                || self.native_space_boundary_continuation_is_current(&pending.frame))
            || !self.input_frame_authority_matches(&pending.frame)
            || self.capture_space_boundary_pair_scope() != pending.frame.space_boundary_pair
            || pending.material_generation != lay::nanda_wave::candidate_material_generation()
        {
            return Ok(false);
        }
        let request = if matches!(
            pending.selection,
            super::engine::PendingSpaceBoundarySelection::Computing { .. }
        ) {
            if self.composition.legacy_word_preedit_active
                && self.layout_gesture.layout_is_ru
                    != self
                        .client_context
                        .factory_engine_profile
                        .initial_layout_is_ru()
            {
                return Ok(false);
            }
            ActiveCompositionCommit::with_space_in_current_layout()
        } else {
            ActiveCompositionCommit::with_space()
        };
        // A preedit without IBus surrounding text may have a separate, proven
        // native field. Bind notifications before sending its ordinary Space.
        let native_pair = self
            .composition
            .legacy_preedit_start_boundary
            .as_ref()
            .is_some_and(|witness| witness.native_pair_field.is_some());
        let xim = pending.xim.is_some();
        if xim
            && (native_pair
                || emitter.connection().is_none()
                || pending.xim.as_ref().is_none_or(|pin| !pin.current(self)))
        {
            return Ok(false);
        }
        if native_pair && !self.bind_native_preedit_pair(emitter, &pending).await {
            return Ok(false);
        }
        if let Err(error) = self.commit_active_composition(emitter, request).await {
            if native_pair {
                self.client_context.native_document_binding = None;
            }
            return Err(error);
        }
        self.retire_legacy_word_preedit_ownership_if_empty();
        pending.frame.tail_epoch = self.committed_tail.epoch;
        pending.frame.committed_tail = self.committed_tail.buffer.clone();
        pending.frame.active_composition = false;
        let dispatched = Instant::now();
        if let Some(pin) = pending.xim.as_mut() {
            pin.arm_for_space(&pending.selection);
        }
        if native_pair || xim {
            self.arm_owned_preedit_space_visible_postcondition(
                dispatched,
                pending.after_commit.clone(),
            );
        }
        if let Some(receipt) = self.committed_tail.pending_visible_postcondition.as_mut() {
            receipt.space_boundary_commit = Some(pending);
        }
        if native_pair || xim {
            return Ok(true);
        }
        // One read-only request within the same receipt; no retry or new timer.
        emitter
            .require_surrounding_text()
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        Ok(true)
    }

    pub(crate) fn cancel_space_boundary_continuation(&mut self) {
        if let Some(pending) = self.committed_tail.pending_visible_postcondition.as_mut() {
            if let Some(continuation) = pending.space_boundary_commit.take() {
                if continuation.xim.is_some() {
                    // This receipt only held the pending read. XIM will
                    // never send a surrounding callback to retire it.
                    self.committed_tail.pending_visible_postcondition = None;
                }
                if let super::engine::PendingSpaceBoundarySelection::Computing {
                    identity, ..
                } = continuation.selection
                {
                    super::space_autocorrect_prefetch::invalidate(&identity);
                }
            }
        }
    }

    pub(super) async fn process_pressed_key(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        keyval: u32,
        keycode: u32,
        state: u32,
    ) -> fdo::Result<bool> {
        let pressed_started = Instant::now();
        self.cancel_space_boundary_continuation();
        if self.composition.pending_passthrough_preedit_clear {
            self.clear_preedit(emitter).await?;
            self.composition.pending_passthrough_preedit_clear = false;
        }
        if keyval == KEY_BACKSPACE
            && self.config.undo_on_backspace
            && !super::protocol::has_input_modifier(state)
        {
            let outcome = self.undo_ime_autocorrect_on_backspace(emitter).await;
            // A rejected or partially executed shortcut is never retried by
            // another key/backend. Only proven zero-effect permits deletion.
            self.clear_pending_ime_auto_undo("backspace_shortcut_finished");
            match outcome {
                Ok(Some(_)) => return Ok(true),
                Err(error) if error.receipt() == super::window_interaction::ExecutionReceipt::LocalIndeterminatePartial => {
                    self.close_committed_tail_field();
                    self.client_context.surrounding_text_snapshot = None;
                    self.revoke_context_word();
                    self.trace_key("backspace_undo_partial_consumed", keyval, keycode, true, None);
                    return Ok(true);
                }
                Ok(None) | Err(_) => {}
            }
        }
        self.finish_ime_auto_undo_on_input();
        if keyval == KEY_BACKSPACE {
            let recheck_boundary = self.legacy_insertion_blocks_autocorrect()
                || self.composition.preedit_cursor_epoch == Some(self.committed_tail.epoch);
            let owned_backspace = self.prepare_owned_preedit_local_backspace();
            self.revoke_managed_word_start_before_client_key();
            self.begin_pending_ime_completion_edit_before_backspace();
            let handled = self.backspace(emitter).await?;
            self.observe_native_restoration_backspace(handled);
            if handled {
                self.finish_owned_preedit_local_backspace(owned_backspace);
            }
            // Backspace can erase the last local letter or reach the client
            // directly. Its new caret needs a fresh read on the next letter.
            if recheck_boundary && self.composition.buffer.is_empty() {
                self.composition.preedit_cursor_epoch = Some(self.committed_tail.epoch);
            }
            self.trace_key("backspace", keyval, keycode, handled, None);
            return Ok(handled);
        }
        if keyval == KEY_LEFT || keyval == KEY_RIGHT {
            self.revoke_managed_word_start_before_client_key();
            let handled = self.move_composition_cursor(emitter, keyval).await?;
            if !handled
                && emitter.is_legacy()
                && !self.client_context.surrounding_text_supported
                && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            {
                self.composition.preedit_cursor_epoch = Some(self.committed_tail.epoch);
            }
            self.trace_key("cursor", keyval, keycode, handled, None);
            return Ok(handled);
        }
        if keyval == KEY_UP || keyval == KEY_DOWN {
            let handled = self.select_precognition_candidate(emitter, keyval).await?;
            if !handled {
                self.revoke_managed_word_start_before_client_key();
            }
            self.trace_key("candidate_select", keyval, keycode, handled, None);
            return Ok(handled);
        }
        if keyval == KEY_TAB {
            let insertion = self.legacy_insertion_blocks_autocorrect();
            let manual_word = emitter.is_legacy() && self.gnome_manual_word_before_tab(state);
            let handled = self.accept_completion(emitter, true).await?;
            if !handled {
                if manual_word && self.gnome_manual_word_before_tab(state) {
                    self.commit_active_composition(emitter, ActiveCompositionCommit::plain())
                        .await?;
                    self.retire_legacy_word_preedit_ownership_if_empty();
                }
                self.revoke_managed_word_start_before_client_key();
            }
            self.finish_legacy_insertion(handled && insertion);
            self.trace_key("tab", keyval, keycode, handled, None);
            return Ok(handled);
        }
        if has_command_modifier(state) {
            self.revoke_managed_word_start_before_client_key();
            let managed_legacy_mirror = emitter.is_legacy()
                && self.client_context.preedit_text_supported
                && self.composition.word_input_mode == Some(WordInputMode::ManagedCommit);
            let native_line_clear = self.uses_native_terminal_input()
                && has_only_control_modifier(state)
                && keycode == u32::from(evdev::KeyCode::KEY_U.code());
            if self.composition.buffer.is_empty()
                && (self.client_context.surrounding_text_supported
                    || managed_legacy_mirror
                    || native_line_clear)
            {
                // The client owns an unhandled shortcut. Ctrl+A followed by
                // Backspace can delete the whole field while a one-scalar
                // local mirror would otherwise survive and contaminate the
                // next word. Discard the managed mirror even when the client
                // cannot refresh SurroundingText. Native plain Ctrl+U also
                // retires an untrusted tail; other native shortcuts retain
                // their word contract. Clearing proves no word boundary:
                // a fresh receipt or newly owned preedit must supply authority.
                self.cancel_precognition_display_generation();
                self.clear_preedit(emitter).await?;
                self.close_committed_tail_field();
                self.client_context.surrounding_text_snapshot = None;
                self.advance_surrounding_observation_revision();
            }
            self.trace_key("command_passthrough", keyval, keycode, false, None);
            return Ok(false);
        }
        if keyval == KEY_ENTER || keyval == KEY_KP_ENTER {
            self.preserve_manual_autocorrection_restoration();
            self.revoke_managed_word_start_before_client_key();
            if !self.composition.buffer.is_empty() {
                let result = self
                    .commit_active_composition(emitter, ActiveCompositionCommit::plain())
                    .await;
                // CommitText may succeed even if clearing its presentation fails.
                self.finish_kde_line_after_commit();
                result?;
                self.retire_legacy_word_preedit_ownership_if_empty();
                self.retire_current_word_autocorrect_suppression();
                self.trace_key("enter_commit_passthrough", keyval, keycode, false, None);
                return Ok(false);
            }
            let tail_before_boundary = self.committed_tail.buffer.clone();
            self.finalize_pending_ime_completion_edit(&tail_before_boundary);
            self.close_committed_tail_field();
            self.clear_preedit(emitter).await?;
            self.trace_key("enter", keyval, keycode, false, None);
            return Ok(false);
        }
        if keyval == KEY_SPACE {
            self.preserve_manual_autocorrection_restoration();
            let space_started = Instant::now();
            if self.composition.legacy_word_preedit_active {
                let insertion = self.legacy_insertion_blocks_autocorrect();
                if self.take_manual_toggle_autocorrect_suppression() {
                    super::trace::record(
                        r#"{"kind":"ibus_space_autocorrect","status":"manual_toggle_suppressed"}"#,
                    );
                    self.cancel_precognition_display_generation();
                    self.commit_active_composition(emitter, ActiveCompositionCommit::with_space())
                        .await?;
                    self.finish_legacy_insertion(insertion);
                    super::trace::record_space_key_timing(
                        "legacy_preedit_manual_toggle_suppressed",
                        0,
                        0,
                        space_started.elapsed().as_micros(),
                        space_started.elapsed().as_micros(),
                    );
                    self.trace_key(
                        "space_legacy_preedit_manual_toggle_suppressed",
                        keyval,
                        keycode,
                        true,
                        Some(' '),
                    );
                    return Ok(true);
                }
                let frame = if insertion {
                    None
                } else {
                    self.capture_space_autocorrect_frame_identity()
                };
                let lookup = frame
                    .as_ref()
                    .map(|identity| self.take_space_autocorrect_lease(identity));
                self.cancel_precognition_display_generation();
                let autocorrected = match (frame.as_ref(), lookup) {
                    (Some(identity), Some(lookup)) => {
                        self.autocorrect_active_composition_on_space(emitter, identity, lookup)
                            .await?
                    }
                    _ => false,
                };
                if !self.space_boundary_calculation_is_retained() {
                    if let Some(identity) = frame.as_ref() {
                        self.invalidate_space_autocorrect_lease(identity);
                    }
                }
                if !autocorrected {
                    self.commit_active_composition(emitter, ActiveCompositionCommit::with_space())
                        .await?;
                    self.finish_legacy_insertion(insertion);
                }
                self.trace_key(
                    if autocorrected {
                        "space_legacy_preedit_autocorrect"
                    } else {
                        "space_legacy_preedit_commit"
                    },
                    keyval,
                    keycode,
                    true,
                    Some(' '),
                );
                return Ok(true);
            }
            if self.composition.buffer.is_empty() {
                let initial_mode = self.initial_word_input_mode();
                let mode = *self.composition.word_input_mode.get_or_insert(initial_mode);
                let setup_us = space_started.elapsed().as_micros();
                let managed = mode == WordInputMode::ManagedCommit;
                if managed || self.uses_native_terminal_input() {
                    // Surrounding-capable ordinary managed inputs keep Space
                    // in their CommitText stream. Opaque/terminal Legacy inputs
                    // retain native Space; Atomic already uses this commit.
                    let managed_commit = managed
                        && (!emitter.is_legacy()
                            || (self.client_context.surrounding_text_supported
                                && self.client_context.content_purpose
                                    != IBUS_INPUT_PURPOSE_TERMINAL));
                    if self.take_manual_toggle_autocorrect_suppression() {
                        super::trace::record(
                            r#"{"kind":"ibus_space_autocorrect","status":"manual_toggle_suppressed"}"#,
                        );
                        self.clear_preedit(emitter).await?;
                        self.cancel_precognition_display_generation();
                        let commit_started = Instant::now();
                        if managed_commit {
                            self.commit_managed_passthrough_char(emitter, ' ', keycode)
                                .await?;
                        } else {
                            self.observe_terminal_passthrough_char(emitter, ' ').await?;
                        }
                        let commit_us = commit_started.elapsed().as_micros();
                        super::trace::record_space_autocorrect_timing(
                            "manual_toggle_suppressed",
                            0,
                            0,
                            space_started.elapsed().as_micros(),
                        );
                        super::trace::record_space_key_timing(
                            if managed_commit {
                                "managed_manual_toggle_suppressed"
                            } else if managed {
                                "managed_native_manual_toggle_suppressed"
                            } else {
                                "terminal_manual_toggle_suppressed"
                            },
                            setup_us,
                            0,
                            commit_us,
                            space_started.elapsed().as_micros(),
                        );
                        self.trace_key(
                            if managed_commit {
                                "space_managed_commit"
                            } else if managed {
                                "space_managed_native_passthrough"
                            } else {
                                "space_terminal_passthrough"
                            },
                            keyval,
                            keycode,
                            managed_commit,
                            Some(' '),
                        );
                        return Ok(managed_commit);
                    }
                    let autocorrect_started = Instant::now();
                    let frame = self.capture_space_autocorrect_frame_identity();
                    let lookup = frame
                        .as_ref()
                        .map(|identity| self.take_space_autocorrect_lease(identity));
                    self.clear_preedit(emitter).await?;
                    self.cancel_precognition_display_generation();
                    let autocorrected = match (frame.as_ref(), lookup) {
                        (Some(identity), Some(lookup)) => {
                            self.autocorrect_committed_token_on_space(emitter, identity, lookup)
                                .await?
                        }
                        _ => false,
                    };
                    if autocorrected {
                        if !self.space_boundary_calculation_is_retained() {
                            if let Some(identity) = frame.as_ref() {
                                self.invalidate_space_autocorrect_lease(identity);
                            }
                        }
                        let autocorrect_us = autocorrect_started.elapsed().as_micros();
                        super::trace::record_space_key_timing(
                            if managed {
                                "managed_autocorrect"
                            } else {
                                "terminal_autocorrect"
                            },
                            setup_us,
                            autocorrect_us,
                            0,
                            space_started.elapsed().as_micros(),
                        );
                        self.trace_key(
                            if managed {
                                "space_managed_autocorrect"
                            } else {
                                "space_terminal_autocorrect"
                            },
                            keyval,
                            keycode,
                            true,
                            Some(' '),
                        );
                        return Ok(true);
                    }
                    let autocorrect_us = autocorrect_started.elapsed().as_micros();
                    let commit_started = Instant::now();
                    if managed_commit {
                        self.commit_managed_passthrough_char(emitter, ' ', keycode)
                            .await?;
                    } else {
                        self.observe_terminal_passthrough_char(emitter, ' ').await?;
                    }
                    if let Some(identity) = frame.as_ref() {
                        self.invalidate_space_autocorrect_lease(identity);
                    }
                    let commit_us = commit_started.elapsed().as_micros();
                    super::trace::record_space_key_timing(
                        if managed_commit {
                            "managed_fallback_commit"
                        } else if managed {
                            "managed_fallback_native"
                        } else {
                            "terminal_fallback_native"
                        },
                        setup_us,
                        autocorrect_us,
                        commit_us,
                        space_started.elapsed().as_micros(),
                    );
                    self.trace_key(
                        if managed_commit {
                            "space_managed_commit"
                        } else if managed {
                            "space_managed_native_passthrough"
                        } else {
                            "space_terminal_passthrough"
                        },
                        keyval,
                        keycode,
                        managed_commit,
                        Some(' '),
                    );
                    return Ok(managed_commit);
                }
                self.clear_preedit(emitter).await?;
                self.cancel_precognition_display_generation();
                self.push_tail_char(' ');
                super::trace::record_space_key_timing(
                    "terminal_passthrough",
                    setup_us,
                    0,
                    0,
                    space_started.elapsed().as_micros(),
                );
                self.trace_key(
                    "space_terminal_passthrough",
                    keyval,
                    keycode,
                    false,
                    Some(' '),
                );
                self.revoke_managed_word_start_before_client_key();
                return Ok(false);
            }
            let commit_started = Instant::now();
            let handled = self.commit_space(emitter).await?;
            super::trace::record_space_key_timing(
                "active_composition",
                0,
                0,
                commit_started.elapsed().as_micros(),
                space_started.elapsed().as_micros(),
            );
            self.trace_key("space", keyval, keycode, handled, Some(' '));
            return Ok(handled);
        }
        let Some(ch) = self.physical_char(keyval, keycode) else {
            self.revoke_managed_word_start_before_client_key();
            let leaves_tail = matches!(keyval, KEY_HOME | KEY_END);
            if !self.composition.buffer.is_empty() {
                self.commit_active_composition(emitter, ActiveCompositionCommit::plain())
                    .await?;
                self.retire_legacy_word_preedit_ownership_if_empty();
                if leaves_tail {
                    self.close_committed_tail_field();
                }
                self.trace_key("non_printable_commit", keyval, keycode, false, None);
                return Ok(false);
            }
            if !self.composition.preedit_suffix.is_empty() {
                self.clear_preedit(emitter).await?;
                self.committed_tail.buffer.clear();
                self.composition.preedit_fast.reset();
                self.publish_tail_handoff();
            }
            if leaves_tail {
                self.close_committed_tail_field();
            }
            self.trace_key("non_printable", keyval, keycode, false, None);
            return Ok(false);
        };
        if ch.is_alphabetic() || is_completion_learning_boundary(ch) {
            self.confirm_pending_ime_completion_at_stable_boundary();
        }
        if self.composition.legacy_word_preedit_active && !self.legacy_preedit_word_char(ch) {
            self.invalidate_space_autocorrect_path();
            self.cancel_precognition_display_generation();
            self.insert_composition_char(ch);
            self.commit_active_composition(emitter, ActiveCompositionCommit::plain())
                .await?;
            self.retire_legacy_word_preedit_ownership_if_empty();
            self.trace_key(
                "legacy_preedit_boundary_commit",
                keyval,
                keycode,
                true,
                Some(ch),
            );
            super::trace::record_printable_key_timing(
                "legacy_preedit_boundary_commit",
                pressed_started.elapsed().as_micros(),
            );
            return Ok(true);
        }
        if self.composition.buffer.is_empty() {
            // Cursor geometry can arrive before authenticated Ready. Finish
            // the existing one-shot qualification before the first letter
            // fixes the word's input mode; never migrate an owned composition.
            self.refresh_terminal_focus_if_ready().await;
            let initial_mode = self.initial_word_input_mode();
            if self.composition.word_input_mode.is_none()
                && initial_mode == WordInputMode::ManagedCommit
                && emitter.is_legacy()
                && ch.is_alphabetic()
                && self.kde_inherited_line_needs_observation()
            {
                Box::pin(self.retire_observed_chrome_line()).await;
            }
            if initial_mode == WordInputMode::ManagedCommit
                && self
                    .composition
                    .word_input_mode
                    .is_none_or(|mode| mode == WordInputMode::ManagedCommit)
                && emitter.is_legacy()
                && ch.is_alphabetic()
                && self.gnome_observes_completed_managed_line()
            {
                self.close_committed_tail_field();
            }
            let mode = *self.composition.word_input_mode.get_or_insert(initial_mode);
            if mode == WordInputMode::TerminalPassthrough {
                self.revoke_managed_word_start_before_client_key();
                let visible_ch = self.passthrough_visible_char(keyval, keycode).unwrap_or(ch);
                self.observe_terminal_passthrough_char(emitter, visible_ch)
                    .await?;
                self.trace_key(
                    "terminal_passthrough",
                    keyval,
                    keycode,
                    false,
                    Some(visible_ch),
                );
                super::trace::record_printable_key_timing(
                    "terminal_passthrough",
                    pressed_started.elapsed().as_micros(),
                );
                return Ok(false);
            }
            if self.should_start_legacy_word_preedit(emitter, mode, ch) {
                self.composition.legacy_preedit_joins_word =
                    self.composition.preedit_cursor_epoch.take() == Some(self.committed_tail.epoch)
                        && !self.client_context.surrounding_text_supported
                        && self.kde_cursor_joins_word().await;
                self.composition.legacy_preedit_start_boundary =
                    self.capture_legacy_preedit_start_boundary();
                if self.composition.legacy_preedit_start_boundary.is_none()
                    && !self.composition.legacy_preedit_joins_word
                    && lay::keyboard::is_cyrillic_letter(ch)
                {
                    self.composition.legacy_preedit_start_boundary =
                        self.observe_native_preedit_pair_start().await;
                }
                // This word has not entered the widget. Retire any projected
                // committed-word witness from an earlier boundary.
                self.client_context.managed_word_start = None;
                self.composition.legacy_word_preedit_active = true;
                self.insert_composition_char(ch);
                let frame = self.capture_space_autocorrect_frame_identity();
                self.update_composition_preedit_after_visible_input(emitter, frame)
                    .await?;
                self.trace_key("printable_legacy_preedit", keyval, keycode, true, Some(ch));
                super::trace::record_printable_key_timing(
                    "legacy_preedit",
                    pressed_started.elapsed().as_micros(),
                );
                return Ok(true);
            }
            self.commit_managed_passthrough_char(emitter, ch, keycode)
                .await?;
            self.trace_key("printable_managed_commit", keyval, keycode, true, Some(ch));
            super::trace::record_printable_key_timing(
                "managed_commit",
                pressed_started.elapsed().as_micros(),
            );
            return Ok(true);
        }
        self.insert_composition_char(ch);
        let frame = if self.composition.legacy_word_preedit_active {
            self.capture_space_autocorrect_frame_identity()
        } else {
            self.capture_input_frame_identity()
        };
        self.update_composition_preedit_after_visible_input(emitter, frame)
            .await?;
        self.trace_key("printable", keyval, keycode, true, Some(ch));
        super::trace::record_printable_key_timing(
            "active_composition",
            pressed_started.elapsed().as_micros(),
        );
        Ok(true)
    }

    fn gnome_observes_completed_managed_line(&self) -> bool {
        let context = &self.client_context;
        self.config.active_layout_backend() == LayoutBackend::Gnome
            && !self.context_handoff_sealed
            && !self.atomic.active
            && context.managed_input
            && context.preedit_text_supported
            && context.surrounding_text_supported
            && context.surrounding_text_callback_observed
            && context.native_document_binding.is_none()
            && self.content_allows_text_assistance()
            && self.live_context_token().is_some()
            && context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|snapshot| {
                    snapshot.observes_completed_line(&self.committed_tail.buffer)
                })
    }

    /// Once a key is handed back to the client, the client may change text or
    /// the caret before sending another surrounding-text receipt. Revoke both
    /// the projected word-start witness and any prepared Space work first.
    pub(super) fn revoke_managed_word_start_before_client_key(&mut self) {
        self.client_context.managed_word_start = None;
        self.composition.legacy_preedit_start_boundary = None;
        self.invalidate_space_autocorrect_path();
    }

    async fn commit_space(&mut self, emitter: &mut EngineOutput<'_, '_>) -> fdo::Result<bool> {
        if self.composition.buffer.is_empty() {
            return Ok(false);
        }
        self.commit_active_composition(emitter, ActiveCompositionCommit::with_space())
            .await?;
        self.retire_legacy_word_preedit_ownership_if_empty();
        Ok(true)
    }

    /// A stock widget may send its first surrounding snapshot only after the
    /// first literal key. Finish this live preedit once its exact projection
    /// demonstrates an observation source. The projection is not a commit ACK:
    /// the existing commit clears it and later edits still need a fresh receipt.
    pub(super) async fn commit_observed_literal_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        let scope_is_current = !self.context_admission_required
            || self.context_word_scope.as_ref().is_some_and(|scope| {
                self.context_token.as_ref().is_some_and(|token| {
                    token.matches_word_scope(scope)
                        && self
                            .context_admission
                            .as_ref()
                            .is_some_and(|admission| admission.revalidate(token))
                })
            });
        if !crate::display::commits_observed_literal_prefix(self.config.active_layout_backend())
            || !emitter.is_legacy()
            || self.atomic.active
            || self.context_handoff_sealed
            || self.content_is_sensitive()
            || self.uses_native_terminal_input()
            || self.client_context.exact_surrounding_refresh_available
            || !(self.client_context.surrounding_text_callback_observed
                || self.native_document_is_current())
            || self.composition.word_input_mode != Some(WordInputMode::ManagedCommit)
            || !self.exact_owned_legacy_preedit_is_current()
            || !self.composition.preedit_visible
            || self.composition.preedit_dirty
            || self.composition.cursor != self.composition.buffer.chars().count()
            || !scope_is_current
            || !self.current_external_snapshot_agrees_with_owned_tail()
            || self.kde_firefox_owns_stock_projection()
        {
            return Ok(false);
        }
        // A pending prediction is display-only. Cancel it before committing
        // the literal buffer; manual replacement/completion guards stay intact.
        self.cancel_precognition_display_generation();
        self.invalidate_space_autocorrect_path();
        let result = self
            .commit_active_composition(emitter, ActiveCompositionCommit::plain())
            .await;
        // A failed clear after a successful commit must not retain an owner
        // that could resend the same letters on another surrounding callback.
        self.retire_legacy_word_preedit_ownership_if_empty();
        result?;
        Ok(true)
    }

    pub(crate) fn gtk_manual_surrounding_current(&self) -> bool {
        self.manual_entry_for_gesture().is_some()
    }

    pub(crate) fn manual_entry_for_gesture(&self) -> Option<ManualEntry> {
        let kind = match self.config.active_layout_backend() {
            LayoutBackend::Kde => self.kde_manual_entry()?,
            LayoutBackend::Gnome => {
                let program = self.gtk3_program_label()?;
                if !self.gnome_gtk_completed_word() && !self.gnome_gtk_prediction_word(program) {
                    return None;
                }
                ManualEntry::Gtk3
            }
            _ => return None,
        };
        self.exact_gtk_manual_receipt().then_some(kind)
    }

    pub(crate) fn exact_gtk_manual_receipt(&self) -> bool {
        self.exact_gtk_manual_receipt_at(self.context_bridge_token.as_ref())
    }

    pub(crate) fn exact_gtk_manual_receipt_at(
        &self,
        token: Option<&crate::context_admission::AdmissionToken>,
    ) -> bool {
        self.gtk_manual_read_allowed(token)
            && self.current_external_snapshot_agrees_with_owned_tail()
            && (self.context_word_is_known()
                || self.context_observed_suffix_exact_manual_handoff_allowed()
                || self.exact_snapshot_manual_source_is_current())
    }

    pub(crate) fn gtk_manual_read_allowed(
        &self,
        token: Option<&crate::context_admission::AdmissionToken>,
    ) -> bool {
        if (self.is_writer_gtk_client() && self.client_context.gtk_word_range.is_none())
            || !self.client_context.managed_input
            || self.context_handoff_sealed
            || !self.client_context.surrounding_text_callback_observed
            || !self.client_context.preedit_text_supported
            || !self.content_allows_text_assistance()
            || !self.composition.buffer.is_empty()
            || self.committed_tail.pending_visible_postcondition.is_some()
            || self.layout_gesture.pending_manual_toggle
            || self.has_proven_terminal_input()
            || self.has_manual_terminal_line()
        {
            return false;
        }
        let Some(token) = token else {
            return false;
        };
        self.live_context_token().as_ref() == Some(token)
            && self
                .context_admission
                .as_ref()
                .is_some_and(|admission| admission.revalidate_bridge(token))
    }

    fn gtk3_program_label(&self) -> Option<&str> {
        self.client_context
            .focus_receipt
            .as_deref()
            .and_then(|receipt| receipt.split_once('\u{1f}'))
            .and_then(|(_, client)| client.strip_prefix("gtk3-im:"))
    }

    pub(crate) fn stock_gtk3_input_method(&self) -> bool {
        self.gtk3_program_label().is_some()
    }

    // Keep an ambiguous physical key with its own US word until Space
    // can evaluate the full token. A literal separator still commits the
    // composition immediately. This gives no authority over document text.
    fn legacy_preedit_word_char(&self, ch: char) -> bool {
        ch.is_alphabetic()
            || (self.config.auto_switch_layout
                && !self.layout_gesture.layout_is_ru
                && !is_completion_learning_boundary(ch)
                && ch != '-'
                && lay::typing_cpu::is_ascii_layout_letter_symbol(ch)
                && !self.uses_native_terminal_input()
                && self.composition.buffer.is_ascii())
    }

    fn should_start_legacy_word_preedit(
        &self,
        emitter: &EngineOutput<'_, '_>,
        mode: WordInputMode,
        ch: char,
    ) -> bool {
        let stock_prediction_enabled = self.config.nanda_precognition
            && !self.uses_native_terminal_input()
            && !self.client_context.exact_surrounding_refresh_available;
        let backend = (!self.client_context.exact_surrounding_refresh_available
            && (self.client_context.surrounding_text_supported || stock_prediction_enabled))
            .then(|| self.config.active_layout_backend());

        // Stock GTK3 can settle its preedit during a focus change. Keep the
        // typed letters in the document through the existing ManagedCommit path.
        if stock_prediction_enabled
            && self.client_context.preedit_text_supported
            && self.client_context.surrounding_text_supported
            && match backend {
                Some(LayoutBackend::Gnome) => self
                    .gtk3_program_label()
                    .is_some_and(Self::gnome_gtk_document_prefix),
                Some(LayoutBackend::Kde) => self
                    .gtk3_program_label()
                    .is_some_and(Self::kde_gtk_document_prefix),
                _ => false,
            }
        {
            return false;
        }

        // KDE stock clients keep typed prefixes as document text. Other
        // desktops retain the pre-existing observed-boundary preedit contract.
        let commits_observed_prefix =
            backend.is_some_and(crate::display::commits_observed_literal_prefix);
        let observed_preedit_boundary = self.client_context.surrounding_text_supported
            && (self.client_context.exact_surrounding_refresh_available
                || !commits_observed_prefix)
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(SurroundingTextSnapshot::at_preedit_boundary);
        // Stock IBus clients may advertise SurroundingText even when their
        // widget never supplies it. Newly consumed letters may enter the same
        // literal preedit while admission is pending. Ready preserves it only
        // with the matching acquisition receipt; this grants no client edit.
        let stock_without_snapshot = stock_prediction_enabled
            && if commits_observed_prefix {
                !self.client_context.surrounding_text_callback_observed
                    && self.client_context.native_document_binding.is_none()
            } else {
                self.live_context_token().is_some()
            }
            && self.client_context.surrounding_text_snapshot.is_none();
        emitter.is_legacy()
            && mode == WordInputMode::ManagedCommit
            && self.client_context.preedit_text_supported
            && (!self.client_context.surrounding_text_supported
                || observed_preedit_boundary
                || stock_without_snapshot)
            && self.content_allows_text_assistance()
            && self.legacy_preedit_word_char(ch)
            && self
                .committed_tail
                .buffer
                .chars()
                .last()
                .is_none_or(char::is_whitespace)
    }
}

/// Punctuation after an explicitly accepted completion is a neutral end of
/// thought: it confirms the selected word without becoming lexical evidence.
fn is_completion_learning_boundary(ch: char) -> bool {
    matches!(ch, '!' | ',' | '.' | '?')
}

#[cfg(test)]
mod word_boundary_route_contract {
    use super::is_completion_learning_boundary;

    #[test]
    fn punctuation_confirms_completion_learning_without_becoming_a_word() {
        for ch in ['!', ',', '.', '?'] {
            assert!(is_completion_learning_boundary(ch));
        }
        for ch in ['a', ' ', ':', ')'] {
            assert!(!is_completion_learning_boundary(ch));
        }
    }

    #[test]
    fn managed_space_uses_shared_decision_core_for_verified_token_transitions() {
        let source = include_str!("managed.rs");

        assert!(
            source.contains("space_managed_commit")
                && source.contains("space_terminal_passthrough")
                && source.contains("self.take_space_autocorrect_lease(identity)")
                && source.contains("self.cancel_precognition_display_generation();")
                && source.contains("autocorrect_committed_token_on_space("),
            "managed Space must close verified token transitions through the shared decision core"
        );
    }

    #[test]
    fn managed_space_takes_lease_before_closing_display_generation() {
        let source = include_str!("managed.rs");
        let route = source
            .split("if managed || self.uses_native_terminal_input()")
            .nth(1)
            .expect("managed Space route")
            .split("let autocorrect_started = Instant::now();")
            .nth(1)
            .expect("ordinary autocorrect route")
            .split("self.push_tail_char(' ')")
            .next()
            .expect("managed route body");
        let take = route
            .find("take_space_autocorrect_lease")
            .expect("lease take");
        let close = route
            .find("cancel_precognition_display_generation")
            .expect("display generation close");

        assert!(
            take < close,
            "Space must take its exact lease before display close"
        );
    }

    #[test]
    fn managed_space_consumes_manual_toggle_suppression_before_lookup() {
        let source = include_str!("managed.rs");
        let route = source
            .split("if managed || self.uses_native_terminal_input()")
            .nth(1)
            .expect("managed Space route")
            .split("self.push_tail_char(' ')")
            .next()
            .expect("managed route body");
        let suppression = route
            .find("take_manual_toggle_autocorrect_suppression")
            .expect("manual-toggle suppression");
        let lookup = route
            .find("take_space_autocorrect_lease")
            .expect("space lookup");

        assert!(suppression < lookup);
        assert!(route.contains("manual_toggle_suppressed"));
    }
}
