//! Evidence for the existing owned-preedit Space continuation. XIM offers
//! no SurroundingText. Read only the current pane and retain the actual
//! input suffix, never the shell prompt or an unrelated terminal row.
use super::*;
use crate::engine::{PendingSpaceBoundaryCommit, SurroundingTextSnapshot};
use crate::output::EngineOutput;
use crate::protocol::PendingImeAutoUndo;
use crate::window_interaction::ManagedWordStartWitness;

impl Spelling {
    pub(super) fn at_end_of(&self, tail: &str) -> bool {
        if boundary::shift(&self.from, &self.to) {
            tail.strip_suffix(&self.from)
                .is_some_and(|s| s.is_empty() || s.ends_with(' '))
        } else {
            self.auto_generation.is_none() && suffix(tail) == Some(self.from.as_str())
        }
    }
}

fn trace(reason: &'static str) {
    crate::trace::record(format!(
        r#"{{"kind":"ibus_manual_terminal","stage":"pair","reason":"{reason}"}}"#
    ));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct XimPair {
    pub(super) token: AdmissionToken,
    pub(super) desktop: FocusedWindow,
    pub(super) line: Line,
    pub(super) wait: Wait,
}

// This state lives only on the owned Space receipt. Neither event
// establishes field authority. The second may start a fresh read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wait {
    Both,
    Release,
    Decision,
}

impl XimPair {
    pub(crate) fn arm_for_space(
        &mut self,
        selection: &crate::engine::PendingSpaceBoundarySelection,
    ) {
        self.wait = match selection {
            crate::engine::PendingSpaceBoundarySelection::Selected(_) => Wait::Release,
            crate::engine::PendingSpaceBoundarySelection::Computing { .. } => Wait::Both,
        };
    }

    pub(crate) fn defer_until_release(&mut self) -> bool {
        if self.wait == Wait::Decision {
            return false;
        }
        self.wait = Wait::Release;
        true
    }

    pub(super) fn released(&mut self) -> bool {
        let ready = self.wait == Wait::Release;
        self.wait = Wait::Decision;
        ready
    }

    pub(crate) fn current(&self, engine: &LayIbusEngine) -> bool {
        engine.xim_pair_eligible() && engine.live_context_token().as_ref() == Some(&self.token)
    }

    pub(crate) fn token(&self) -> &AdmissionToken {
        &self.token
    }

    pub(super) fn settled(&self, engine: &LayIbusEngine) -> Option<AdmissionToken> {
        let current = engine.live_context_token()?;
        let n = engine
            .committed_tail
            .buffer
            .strip_suffix(' ')?
            .chars()
            .count();
        (current.is_observed_boundary_successor_of(
            &self.token,
            engine.committed_tail.epoch,
            u32::try_from(n).ok()?,
        ) && engine
            .context_admission
            .as_ref()?
            .revalidate_bridge(&current))
        .then_some(current)
    }

    pub(super) fn accepts_commit(&self, after: &Self, appended: usize) -> bool {
        self.desktop == after.desktop
            && self.line.shell == after.line.shell
            && self.line.prefix_digest == after.line.prefix_digest
            && self.line.pane.x.checked_add(appended) == Some(after.line.pane.x)
            && after.line.pane.x < self.line.pane.cols
            && (Pane {
                x: after.line.pane.x,
                ..self.line.pane.clone()
            }) == after.line.pane
    }
}

impl LayIbusEngine {
    pub(super) async fn observe_xim_pair_return(&mut self, record: PendingImeAutoUndo) -> bool {
        let Some(pin) = record.kde_repeat.as_ref().and_then(|r| r.xim_spelling()) else {
            return false;
        };
        let Some(until) = observation_deadline(
            Instant::now() + OBSERVATION_BUDGET,
            record.recorded_at,
            None,
        ) else {
            return false;
        };
        let Some(action) = self.confirmed_pair_repeat_action(&record) else {
            return false;
        };
        if !self.xim_line_profile()
            || !self.layout_gesture.layout_is_ru
            || !boundary::shift(&record.replacement, &record.original)
            || action.from_text() != record.replacement
            || action.to_text() != record.original
        {
            return false;
        }
        let pair = Spelling {
            from: record.replacement.clone(),
            to: record.original.clone(),
            auto_generation: None,
        };
        self.observe_manual_line(Some((pin.desktop.clone(), pair)), until)
            .await
            && self
                .client_context
                .manual_terminal_line
                .as_ref()
                .is_some_and(|p| pin.matches(&p.desktop, &p.line))
            && self
                .owned_xim_boundary_record()
                .ok()
                .flatten()
                .is_some_and(|r| {
                    r.recorded_at == record.recorded_at
                        && r.original == record.original
                        && r.replacement == record.replacement
                })
    }
    pub(in crate::window_interaction) fn xim_pair_eligible(&self) -> bool {
        self.native_pair_observation_eligible()
            && self.client_context.cursor_cell_width == 0
            && self.client_context.preedit_text_supported
            && self.client_context.content_purpose == 0
            && !self.atomic.speculation
            && self.config.trigger == "double-lshift"
            && self.layout_gesture.layout_is_ru
            && !self.exact_replay_quarantine_active()
            && !self.exact_replay_tail_change_quarantined
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
    }

    async fn xim_row(&self, until: Instant) -> Option<(XimPair, SurroundingTextSnapshot)> {
        let token = self.live_context_token()?;
        let old = self.committed_tail.buffer.clone();
        let result = super::super::bounded(
            until,
            blocking::unblock(move || {
                let desktop = window(until)?.ok_or("other")?;
                let (line, text) = read_row(desktop.pid, &old, until, None).ok_or("row")?;
                let end = window(until)?.ok_or("focus")?;
                if end != desktop {
                    return Err("focus");
                }
                let x = u32::try_from(text.chars().count()).map_err(|_| "cells")?;
                Ok((
                    XimPair {
                        token,
                        wait: Wait::Both,
                        desktop,
                        line,
                    },
                    SurroundingTextSnapshot::new(text, x, x),
                ))
            }),
        )
        .await;
        match result {
            Ok((p, s)) if p.current(self) => Some((p, s)),
            Err("other") => None,
            Err(reason) => {
                trace(reason);
                None
            }
            _ => {
                trace("revoked");
                None
            }
        }
    }

    pub(in crate::window_interaction) async fn observe_xim_pair_start(
        &self,
        until: Instant,
    ) -> Option<ManagedWordStartWitness> {
        let (pin, observed) = self.xim_row(until).await?;
        let mut witness = self.word_start_at_observed_caret(
            &observed,
            "",
            &self.committed_tail.buffer,
            self.committed_tail.epoch,
            None,
        )?;
        witness.xim_pair = Some(Box::new(pin));
        trace("start");
        Some(witness)
    }

    pub(in crate::window_interaction) async fn settle_xim_space_release(
        &mut self,
        output: &mut EngineOutput<'_, '_>,
    ) -> zbus::fdo::Result<()> {
        let ready = self
            .committed_tail
            .pending_visible_postcondition
            .as_mut()
            .and_then(|r| r.space_boundary_commit.as_mut())
            .and_then(|pending| pending.xim.as_mut())
            .is_some_and(|pin| pin.released());
        if ready {
            trace("release");
            self.apply_space_boundary_after_client_commit(output)
                .await?;
        }
        Ok(())
    }

    pub(crate) async fn observe_xim_commit(
        &self,
        pending: &PendingSpaceBoundaryCommit,
        deadline: Instant,
    ) -> Option<(XimPair, SurroundingTextSnapshot)> {
        let before = pending.xim.as_ref()?;
        if !self.xim_line_profile() || !self.xim_pair_eligible() || Instant::now() >= deadline {
            trace("profile");
            return None;
        }
        let Some(token) = before.settled(self) else {
            trace("settlement");
            return None;
        };
        let appended = pending
            .after_commit
            .text
            .strip_prefix(&pending.before_commit.text)?
            .chars()
            .count();
        let (after, actual) = self
            .xim_row(deadline.min(Instant::now() + OBSERVATION_BUDGET))
            .await?;
        if token != after.token
            || !before.accepts_commit(&after, appended)
            || actual != pending.after_commit
            || Instant::now() >= deadline
            || before.settled(self).as_ref() != Some(&token)
        {
            trace("changed");
            return None;
        }
        trace("observed");
        Some((after, actual))
    }

    pub(crate) fn bind_xim_boundary(
        &mut self,
        pin: &XimPair,
        from: &str,
        to: &str,
        deadline: Instant,
        generation: u64,
    ) -> bool {
        if !pin.current(self)
            || self.manual_xim_token().as_ref() != Some(&pin.token)
            || Instant::now() >= deadline
            || !self.xim_line_profile()
            || self.has_manual_terminal_line()
            || !boundary::shift(from, to)
            || !self.committed_tail.buffer.ends_with(from)
        {
            return false;
        }
        self.client_context.manual_terminal_line = Some(Box::new(ManualLine {
            token: pin.token.clone(),
            desktop: pin.desktop.clone(),
            epoch: self.committed_tail.epoch,
            line: pin.line.clone(),
            until: deadline.min(Instant::now() + OBSERVATION_BUDGET),
            spelling: Some(Spelling {
                from: from.into(),
                to: to.into(),
                auto_generation: Some(generation),
            }),
        }));
        true
    }
}
