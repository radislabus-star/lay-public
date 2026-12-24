//! Observe an adjacent pair in a legacy preedit without inventing SurroundingText.
//! The field before the first letter is inert. A real post-commit document is
//! still required by the existing one-shot Space continuation.
use super::{
    bus, exact_range, observer, Instant, LayIbusEngine, Observation, SurroundingTextSnapshot,
    OBSERVATION_BUDGET,
};
use crate::engine::PendingSpaceBoundaryCommit;
use crate::output::EngineOutput;
use crate::window_interaction::ManagedWordStartWitness;
use std::time::Duration;

const MAX_PAIR_RESULT_AGE: Duration = Duration::from_millis(1500);
pub(super) const EXECUTOR_SELECTION_ECHO: &str = "native_pair_executor_selection";

#[derive(Clone, Copy)]
pub(super) struct ExecutorSelection<'a> {
    result: &'a SurroundingTextSnapshot,
    removed: &'a str,
    inserted: &'a str,
    backspaces: u32,
}

impl ExecutorSelection<'_> {
    pub(super) fn matches(self, text: &str, caret: i32, range: (i32, i32)) -> bool {
        let insert_chars = self.inserted.chars().count();
        if self.result.suffix_before_cursor(insert_chars).as_deref() != Some(self.inserted) {
            return false;
        }
        let Some(source) = crate::state::surrounding_replacement_final_snapshot(
            Some(self.result),
            insert_chars as u32,
            self.removed,
        ) else {
            return false;
        };
        text == source.text
            && exact_range(&source, self.backspaces) == Ok(range)
            && (caret == range.0 || caret == range.1)
    }
}

fn trace(stage: &str, reason: &str) {
    if crate::trace::enabled() {
        crate::trace::record(format!(
            r#"{{"kind":"ibus_native_document","stage":"{stage}","reason":"{reason}"}}"#
        ));
    }
}

impl LayIbusEngine {
    pub(crate) fn native_pair_observation_eligible(&self) -> bool {
        let c = &self.client_context;
        self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.config.auto_replace
            && !c.surrounding_text_supported
            && !c.surrounding_text_callback_observed
            && !c.exact_surrounding_refresh_available
            && c.native_document_binding.is_none()
            && c.surrounding_text_snapshot.is_none()
            && self.content_allows_text_assistance()
            && !self.content_is_sensitive()
            && !self.context_handoff_sealed
            && !self.atomic.active
            && !self.uses_native_terminal_input()
            && self.live_context_token().is_some()
    }

    pub(crate) async fn observe_native_preedit_pair_start(
        &self,
    ) -> Option<ManagedWordStartWitness> {
        let tail = &self.committed_tail.buffer;
        if !self.native_pair_observation_eligible() {
            return None;
        }
        Self::word_before_pair_separator(tail)?;
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let observed = match self
            .read_native_document_until(deadline, bus::DocumentRead::Text)
            .await
        {
            Ok(observed) => observed,
            Err("native_not_chrome") if self.xim_pair_eligible() => {
                return Box::pin(self.observe_xim_pair_start(deadline)).await;
            }
            Err(reason) => {
                trace("pair_start", reason);
                return None;
            }
        };
        let witness = self.word_start_at_observed_caret(
            &observed.snapshot,
            "",
            tail,
            self.committed_tail.epoch,
            Some(Box::new(observed.binding.identity)),
        );
        trace(
            "pair_start",
            if witness.is_some() {
                "observed"
            } else {
                "boundary_mismatch"
            },
        );
        witness
    }

    /// The client may expose either the committed prefix or its exact
    /// projection with the owned preedit. A prediction is never part of it.
    pub(crate) async fn bind_native_preedit_pair(
        &mut self,
        output: &EngineOutput<'_, '_>,
        pending: &PendingSpaceBoundaryCommit,
    ) -> bool {
        let Some(field) = self
            .composition
            .legacy_preedit_start_boundary
            .as_ref()
            .and_then(|witness| witness.native_pair_field.as_deref())
        else {
            return false;
        };
        if !self.native_pair_observation_eligible() {
            return false;
        }
        let mut observation = match self
            .read_native_document_until(
                Instant::now() + OBSERVATION_BUDGET,
                bus::DocumentRead::Text,
            )
            .await
        {
            Ok(document) => document,
            Err(reason) => {
                trace("pair_bind", reason);
                return false;
            }
        };
        if !observation.binding.identity.continues_from(field)
            || !preedit_matches(
                &pending.before_commit,
                &observation.snapshot,
                &self.composition.buffer,
            )
        {
            trace("pair_bind", "field_mismatch");
            return false;
        }
        observation.binding.preedit_pair = true;
        self.client_context.native_document_binding = Some(observation.binding);
        observer::arm(self, output).await;
        let bound = self
            .client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|binding| binding.is_current(self) && binding.observer.is_some());
        if !bound {
            self.client_context.native_document_binding = None;
        }
        trace(
            "pair_bind",
            if bound {
                "bound"
            } else {
                "subscription_missing"
            },
        );
        bound
    }

    pub(crate) fn has_native_pair_transport(&self) -> bool {
        self.client_context
            .native_document_binding
            .as_ref()
            .is_some_and(|b| b.preedit_pair)
    }

    pub(crate) fn retire_native_pair_transport(&mut self) {
        if !self.has_native_pair_transport() {
            return;
        }
        self.cancel_space_boundary_continuation();
        self.client_context.native_document_binding = None;
        self.client_context.surrounding_text_snapshot = None;
    }

    pub(crate) fn confirmed_native_pair(&self) -> bool {
        self.has_native_pair_transport()
            && self.committed_tail.pending_visible_postcondition.is_none()
            && self.native_document_is_current()
            && self.context_word_is_known()
            && self
                .client_context
                .surrounding_text_snapshot
                .as_ref()
                .is_some_and(|actual| {
                    super::client_observation::closed_word_matches(
                        actual,
                        &self.committed_tail.buffer,
                    )
                })
    }

    pub(super) fn pending_native_pair_selection(&self) -> Option<ExecutorSelection<'_>> {
        let record = self.native_pair_awaiting_selection()?;
        let pending = self.committed_tail.pending_visible_postcondition.as_ref()?;
        let binding = self.client_context.native_document_binding.as_ref()?;
        let expected = pending.native_document.as_ref()?;
        let edit = self.committed_tail.recent_replace.as_ref()?;
        let result = pending.expected_external_snapshot.as_ref()?;
        // The authorized executor already acknowledged this range before
        // CommitText. Use the staged inverse only to recognize that same
        // selected source, never to install it as a new document.
        if self.context_handoff_sealed
            || !binding.preedit_pair
            || !expected.is_current(self)
            || !binding.same_observation_owner(expected)
            || binding.token != expected.token
            || !observer::current(self, binding)
            || pending.dispatched_epoch != self.committed_tail.epoch
            || pending.dispatched_at.elapsed() > MAX_PAIR_RESULT_AGE
            || pending.space_boundary_commit.is_some()
            || pending.expected_suffix != self.committed_tail.buffer
            || pending.expected_suffix != record.visible_tail
            || edit.at != pending.dispatched_at
            || edit.backspaces as usize != record.original.chars().count()
            || edit.text != record.replacement
        {
            return None;
        }
        Some(ExecutorSelection {
            result,
            removed: &record.original,
            inserted: &record.replacement,
            backspaces: edit.backspaces,
        })
    }

    pub(super) fn check_native_pair_observation(
        &self,
        observation: &Observation,
    ) -> PairObservation {
        use PairObservation::*;
        let Some(binding) = self.client_context.native_document_binding.as_ref() else {
            return Conflict;
        };
        let actual = &observation.snapshot;
        if !binding.preedit_pair
            || !observation
                .binding
                .identity
                .continues_from(binding.identity())
            || !observation.binding.is_current(self)
            || actual.has_selection()
            || self.context_handoff_sealed
        {
            trace("pair_observation", "owner_changed");
            return Conflict;
        }
        let previous = self.client_context.surrounding_text_snapshot.as_ref();
        let Some(p) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            // While the inverse is available, a cursor callback must still
            // describe exactly the last confirmed state of this field.
            return if self.confirmed_native_pair() && previous == Some(actual) {
                Current
            } else {
                Conflict
            };
        };
        if p.dispatched_at.elapsed() > MAX_PAIR_RESULT_AGE
            || p.dispatched_epoch != self.committed_tail.epoch
            || !p.native_document.as_ref().is_some_and(|old| {
                old.preedit_pair && observation.binding.identity.continues_from(old.identity())
            })
        {
            return Conflict;
        }
        if let Some(pair) = p.space_boundary_commit.as_ref() {
            if !self.native_space_boundary_owner_is_current(p.native_document.as_ref(), &pair.frame)
            {
                return Conflict;
            }
            if pair.observed_pair_commit(actual).is_some() {
                trace("pair_commit", "observed");
                return Current;
            }
            return if previous.is_none() && actual == &pair.before_commit {
                Echo
            } else {
                trace("pair_commit", "contradiction");
                Conflict
            };
        }
        // The authorized executor published a second, independent result
        // expectation after the literal Space had been observed.
        if p.expected_external_snapshot.as_ref() == Some(actual) {
            trace("pair_result", "observed");
            Current
        } else if previous == Some(actual) {
            Echo
        } else {
            trace("pair_result", "contradiction");
            Conflict
        }
    }
}

impl super::NativeDocumentBinding {
    pub(crate) fn is_preedit_pair(&self) -> bool {
        self.preedit_pair
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PairObservation {
    Echo,
    Current,
    Conflict,
}

fn preedit_matches(
    before: &SurroundingTextSnapshot,
    actual: &SurroundingTextSnapshot,
    word: &str,
) -> bool {
    let cursor = before.cursor_pos as usize;
    if actual.has_selection()
        || before.has_selection()
        || word.is_empty()
        || cursor == 0
        || cursor > before.text.chars().count()
    {
        return false;
    }
    let visible = if actual.cursor_pos == before.cursor_pos {
        ""
    } else if actual.cursor_pos as usize == cursor + word.chars().count() {
        word
    } else {
        return false;
    };
    let mut observed = actual.text.chars();
    let exact = before
        .text
        .chars()
        .take(cursor)
        .chain(visible.chars())
        .chain(before.text.chars().skip(cursor))
        .enumerate()
        .all(|(i, ch)| {
            observed.next().is_some_and(|got| {
                got == ch
                    || (i + 1 == cursor
                        && matches!(got, ' ' | '\u{a0}')
                        && matches!(ch, ' ' | '\u{a0}'))
            })
        });
    exact && observed.next().is_none()
}

#[test]
fn preedit_pair_observes_only_the_same_caret_and_separator() {
    let point = |text: &str, pos| SurroundingTextSnapshot::new(text.into(), pos, pos);
    for (first, next) in [(' ', '\u{a0}'), ('\u{a0}', ' ')] {
        let before = point(&format!("тут одно{first} далее"), 9);
        for (word, visible) in [("", 9), ("йуч", 12)] {
            let actual = point(&format!("тут одно{next}{word} далее"), visible);
            assert!(preedit_matches(&before, &actual, "йуч"));
        }
        for changed in [
            point("тут одно йуч далее", 11),
            point("тут одно йуч домой", 12),
            point("тут одно йучёткой далее", 17),
            point("тут\u{a0}одно йуч далее", 12),
            point("тут одно\nйуч далее", 12),
            SurroundingTextSnapshot::new("тут одно йуч далее".into(), 12, 9),
        ] {
            assert!(!preedit_matches(&before, &changed, "йуч"), "{changed:?}");
        }
    }
}
