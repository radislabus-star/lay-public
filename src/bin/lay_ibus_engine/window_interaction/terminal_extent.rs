//! Negative evidence for a speculative terminal prefix. A client may have
//! consumed a key as an editor command. Never shorten the text, rebase an
//! operation, or infer permission from the cursor. The only possible action
//! of this observation is to refuse an entire overlong erase before output.

use crate::engine::LayIbusEngine;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Cell([i32; 4]);

impl Cell {
    pub(super) fn observed(x: i32, y: i32, width: i32, height: i32) -> Option<Self> {
        ((5..=32).contains(&width) && (1..=512).contains(&height))
            .then_some(Self([x, y, width, height]))
    }

    fn columns_to(self, end: Self) -> Option<u32> {
        let [x, y, w, h] = self.0;
        let [next, row, step, line] = end.0;
        if y != row || step != w || h != line {
            return None;
        }
        let displacement = next.checked_sub(x)?;
        (displacement >= 0 && displacement % w == 0).then_some((displacement / w) as u32)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FirstSpan {
    start: Cell,
    epoch: u64,
    field: String,
    short_at: Option<u32>,
    repeated: bool,
}

fn single_cell(ch: char) -> bool {
    ch.is_ascii_alphabetic() || lay::keyboard::is_cyrillic_letter(ch)
}

impl LayIbusEngine {
    // At most one observation per initially empty native input tail. A new
    // activation may inherit this mirror. Bind the sample to the same field
    // and append-only epoch sequence, never to the next window.
    pub(crate) fn begin_terminal_span(&mut self, ch: char) {
        if !self.committed_tail.buffer.is_empty() || self.atomic.active {
            return;
        }
        let sample = self.client_context.terminal_extent_cell.and_then(|start| {
            if !single_cell(ch)
                || self.content_is_sensitive()
                || !self.uses_native_terminal_input()
                || !self.composition.buffer.is_empty()
                || self.composition.legacy_word_preedit_active
                || self.client_context.surrounding_text_snapshot.is_some()
            {
                return None;
            }
            Some(FirstSpan {
                start,
                epoch: self.committed_tail.epoch,
                field: self.terminal_input_focus_receipt()?,
                short_at: None,
                repeated: false,
            })
        });
        if let Ok(mut shared) = self.shared.lock() {
            if self.owns_shared_context_state(&shared) {
                self.client_context.terminal_extent_settled = sample.is_none();
                shared.terminal_first_span = sample;
            }
        }
    }

    pub(super) fn observe_terminal_extent(&mut self, cell: Option<Cell>) {
        self.client_context.terminal_extent_cell = cell;
        if self.client_context.terminal_extent_settled
            || self.atomic.active
            || self.committed_tail.buffer.is_empty()
            || self.client_context.terminal_focus_receipt.is_none()
        {
            return;
        }
        let Ok(mut shared) = self.shared.lock() else {
            return;
        };
        if !self.owns_shared_context_state(&shared)
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
        {
            return;
        }
        let Some(span) = shared.terminal_first_span.as_mut() else {
            self.client_context.terminal_extent_settled = true;
            return;
        };
        if self.client_context.terminal_focus_receipt.as_deref() != Some(&span.field) {
            return;
        }
        let count = self.committed_tail.epoch.wrapping_sub(span.epoch);
        // An answer describes the revision receiving it. A correct prefix,
        // incompatible row or interrupted append series ends tracking
        // for this word. A later old position cannot revoke that progress.
        let progress = cell.and_then(|end| span.start.columns_to(end));
        if count == 0
            || count != self.committed_tail.buffer.chars().count() as u64
            || progress.is_none_or(|n| u64::from(n) >= count)
        {
            shared.terminal_first_span = None;
            self.client_context.terminal_extent_settled = true;
            return;
        }
        if let Some(n) = progress.filter(|&n| n > 0 && u64::from(n) + 1 == count) {
            span.repeated |= span.short_at.is_some_and(|earlier| earlier < n);
            span.short_at = Some(n);
        }
    }

    pub(crate) fn terminal_span_contradicts_erase(&self, count: u32) -> bool {
        if count < 3
            || !self.uses_native_terminal_input()
            || self.has_manual_terminal_line()
            || self.client_context.surrounding_text_snapshot.is_some()
        {
            return false;
        }
        let Some(field) = self.terminal_input_focus_receipt() else {
            return false;
        };
        let Ok(shared) = self.shared.lock() else {
            return false;
        };
        let Some(sample) = &shared.terminal_first_span else {
            return false;
        };
        if !self.owns_shared_context_state(&shared)
            || shared.handoff_tail_epoch != self.committed_tail.epoch
            || shared.handoff_tail_buffer != self.committed_tail.buffer
            || field != sample.field
            || self.committed_tail.epoch.wrapping_sub(sample.epoch) != u64::from(count)
            || self.committed_tail.buffer.chars().count() != count as usize
        {
            return false;
        }
        // A denied automatic edit can be followed by ordinary spaces.
        // Manual reversal includes them in the erase. They cannot repair
        // the missing cell even if their cursor updates are still in flight.
        // An internal separator belongs to a different editing case.
        let word = self.committed_tail.buffer.trim_end_matches(' ');
        if !word.chars().all(single_cell) {
            return false;
        }
        let letters = word.chars().count() as u32;
        // Two different prefix revisions contradicted the same first
        // cell. The final glyph may still be in flight, never treat the
        // penultimate cursor as a report on a later character.
        letters >= 3 && sample.repeated && sample.short_at.is_some_and(|n| n >= letters - 2)
    }
}
