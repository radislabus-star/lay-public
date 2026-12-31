//! Terminal rendering metadata. Never a text position or an edit receipt.
use crate::engine::LayIbusEngine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cursor {
    Insertion,
    Kitty,
}

#[derive(Clone, Copy)]
pub(in crate::window_interaction) struct TerminalDisplay {
    serial: u64,
    cursor: Cursor,
    next_cell: Option<NextCell>,
}

#[derive(Clone, Copy)]
struct NextCell {
    epoch: u64,
    end: [i32; 4],
}

impl TerminalDisplay {
    pub(super) fn new(serial: u64, cursor: Cursor) -> Self {
        Self {
            serial,
            cursor,
            next_cell: None,
        }
    }

    fn project(&self, rect: [i32; 4], epoch: u64) -> Option<[i32; 4]> {
        let next = self.next_cell.filter(|next| next.epoch == epoch)?;
        let [x, y, w, h] = rect;
        // Kitty can report the cell of the key just delivered, or the new
        // insertion point. Never advance an already acknowledged position.
        if next.end == rect
            || (self.cursor == Cursor::Kitty && next.end == [x.checked_add(w)?, y, w, h])
        {
            Some(next.end)
        } else {
            None
        }
    }
}

impl LayIbusEngine {
    fn kde_terminal_display(&self) -> Option<TerminalDisplay> {
        self.client_context.kde_terminal_display.filter(|view| {
            view.serial == self.client_context.focus_serial
                && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
        })
    }

    pub(crate) fn kde_project_terminal_hint(&self, rect: [i32; 4]) -> Option<[i32; 4]> {
        // A report for an earlier key may be inside the typed prefix. Wait
        // for the terminal to catch up before showing the current suffix.
        if let Some(view) = self.kde_terminal_display() {
            if self.uses_native_terminal_input()
                && view
                    .next_cell
                    .is_some_and(|next| next.epoch == self.committed_tail.epoch)
            {
                return view.project(rect, self.committed_tail.epoch);
            }
        }
        Some(rect)
    }

    pub(super) fn note_kde_terminal_key_cell(&mut self, ch: char) {
        // A terminal-purpose client can be proven by IBus itself. For these
        // clients retain only an actual, post-key cursor acknowledgement.
        // The extra cell projection remains exclusive to authenticated Kitty.
        let view = self.kde_terminal_display().unwrap_or_else(|| {
            TerminalDisplay::new(self.client_context.focus_serial, Cursor::Insertion)
        });
        // Multiple keys can precede a cursor callback. Keep advancing the
        // expectation for this exact input only. Display still needs a current
        // cursor in this row. Only Kitty may be one cell behind.
        let anchor = self.current_cursor_rect();
        let prior = view
            .next_cell
            .filter(|old| old.epoch == self.committed_tail.epoch);
        let start = match (prior, anchor) {
            (Some(old), Some(raw)) if raw[1..] == old.end[1..] && raw[0] <= old.end[0] => {
                Some(old.end)
            }
            (Some(old), None) => Some(old.end),
            _ => anchor,
        };
        let next = start.and_then(|[x, y, width, height]| {
            if !(5..=32).contains(&width) || !single_cell(ch) {
                return None;
            }
            // Called immediately before push_tail_char publishes this letter.
            Some(NextCell {
                epoch: self.committed_tail.epoch.wrapping_add(1),
                end: [x.checked_add(width)?, y, width, height],
            })
        });
        self.client_context.kde_terminal_display = Some(TerminalDisplay {
            next_cell: next,
            ..view
        });
    }

    // Direct placement cannot publish before the PTY acknowledges an
    // insertion position. Only an observed cell can finish this wait.
    // Preserve Kitty's own projection and the XIM point lifecycle.
    pub(crate) fn kde_terminal_awaits_cell(&self) -> bool {
        let Some(view) = self.kde_terminal_display() else {
            return false;
        };
        view.cursor == Cursor::Insertion
            && self.composition.buffer.is_empty()
            && self.uses_native_terminal_input()
            && view.next_cell.is_some_and(|next| {
                next.epoch == self.committed_tail.epoch
                    && self.current_cursor_rect() != Some(next.end)
            })
            && crate::kde::display::requires_direct_placement(self.config.active_layout_backend())
    }

    pub(crate) fn kde_terminal_hint_cell(&self, rect: [i32; 4]) -> Option<[i32; 4]> {
        let view = self.kde_terminal_display()?;
        if !self.uses_native_terminal_input() {
            return None;
        }
        view.project(rect, self.committed_tail.epoch)
    }
}

fn single_cell(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё' | ' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kitty_terminal_three_keys_before_cursor_do_not_reuse_the_first_cell() {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Default::default(),
            true,
            true,
            Default::default(),
        );
        engine.config.layout_backend = "kde".into();
        engine.context_admission_required = false;
        engine.client_context.content_purpose =
            crate::window_interaction::IBUS_INPUT_PURPOSE_TERMINAL;
        engine.client_context.surrounding_text_supported = false;
        engine.client_context.cursor_cell_width = 9;
        engine.client_context.kde_terminal_display = Some(TerminalDisplay::new(
            engine.client_context.focus_serial,
            Cursor::Kitty,
        ));
        engine.remember_hint_geometry(54, 24, 9, 18);
        for ch in "при".chars() {
            engine.observe_kde_native_terminal_input_mode(ch);
            engine.push_tail_char(ch);
        }
        assert_eq!(engine.current_hint_rect(), None);
        engine.remember_hint_geometry(63, 24, 9, 18);
        assert_eq!(engine.current_hint_rect(), None);
        for x in [72, 81] {
            engine.remember_hint_geometry(x, 24, 9, 18);
            assert_eq!(engine.current_hint_rect(), Some([81, 24, 9, 18]));
        }
        engine.client_context.focus_serial += 1;
        assert_eq!(engine.current_hint_rect(), None);
        engine.remember_hint_geometry(54, 24, 9, 18);
        assert_eq!(engine.current_hint_rect(), Some([54, 24, 9, 18]));
    }

    #[test]
    fn terminal_delayed_suffix_keeps_only_the_confirmed_current_cell_on_plasma() {
        use crate::output::{EngineOutput, TestEngineOutput};
        for (backend, prefix, update, expected) in [
            ("kde", "п", Some([418, 413, 8, 18]), Some([418, 413, 8, 18])),
            ("kde", "п", None, None),
            ("kde", "п", Some([410, 413, 8, 18]), None),
            ("kde", "п", Some([418, 431, 8, 18]), None),
            ("gnome", "п", Some([418, 413, 8, 18]), None),
            ("kde", "пр", Some([418, 413, 8, 18]), None),
            (
                "kde",
                "пр",
                Some([426, 413, 8, 18]),
                Some([426, 413, 8, 18]),
            ),
        ] {
            let mut engine = LayIbusEngine::new(
                "/test".into(),
                Default::default(),
                true,
                true,
                Default::default(),
            );
            engine.config.layout_backend = backend.into();
            engine.context_admission_required = false;
            engine.client_context.content_purpose =
                crate::window_interaction::IBUS_INPUT_PURPOSE_TERMINAL;
            engine.client_context.surrounding_text_supported = false;
            engine.client_context.cursor_cell_width = 8;
            engine.remember_hint_geometry(410, 413, 8, 18);
            assert!(engine.uses_native_terminal_input());
            for ch in prefix.chars() {
                engine.observe_kde_native_terminal_input_mode(ch);
                engine.push_tail_char(ch);
            }
            if let Some([x, y, w, h]) = update {
                engine.remember_hint_geometry(x, y, w, h);
            }
            let mut output = TestEngineOutput::default();
            zbus::block_on(engine.prepare_inline_terminal_hint(
                &mut EngineOutput::test(&mut output),
                "привет".strip_prefix(prefix).unwrap(),
            ))
            .unwrap();
            assert_eq!(engine.current_hint_rect(), expected, "{backend} {update:?}");
            assert_eq!(engine.committed_tail.buffer, prefix);
        }
    }

    #[test]
    fn kitty_terminal_cell_uses_one_current_key_and_never_advances_an_ack() {
        let mut view = TerminalDisplay::new(1, Cursor::Kitty);
        view.next_cell = Some(NextCell {
            epoch: 13,
            end: [63, 24, 9, 18],
        });
        assert_eq!(view.project([54, 24, 9, 18], 13), Some([63, 24, 9, 18]));
        assert_eq!(view.project([63, 24, 9, 18], 13), Some([63, 24, 9, 18]));
        assert_eq!(view.project([54, 24, 9, 18], 14), None);
        for rect in [
            [54, 42, 9, 18],
            [54, 24, 8, 18],
            [45, 24, 9, 18],
            [72, 24, 9, 18],
        ] {
            assert_eq!(view.project(rect, 13), None);
        }
    }
}
