//! User-accepted GNOME inline presentation, independent of KDE styling.
use crate::display::CompletionPresentation;
use crate::text::HintStyle;

pub(crate) const COMPLETION_PRESENTATION: CompletionPresentation = CompletionPresentation::Inline;
pub(crate) const HINT_STYLE: HintStyle = HintStyle {
    foreground: Some(0x888888),
    background: None,
    auxiliary_underline: None,
    preedit_underline: 1,
};

// Only refuse an intermediate position already known to be behind.
// Never synthesize a replacement coordinate or use this as input authority.
#[derive(Clone, Copy)]
pub(crate) struct PendingCells {
    first: [i32; 4],
    letters: i32,
}

impl PendingCells {
    fn precedes_end(self, [x, y, width, height]: [i32; 4]) -> bool {
        let [start, row, step, line_height] = self.first;
        y == row
            && width == step
            && height == line_height
            && (0..step.saturating_mul(self.letters)).contains(&(x - start))
    }
}

// The direct Wayland client paints every native preedit with one color and
// can retain it after leave. The existing Shell view owns only the suffix.
// Neither the observation nor any pixel coordinate authorizes a document edit.
impl crate::engine::LayIbusEngine {
    // Losing the cell can disqualify the terminal for *new input*. Its
    // previously offered suffix must still be withdrawn in this activation.
    pub(crate) fn gnome_terminal_presentation(&self) -> bool {
        let context = &self.client_context;
        context.gnome_wezterm_serial == Some(context.focus_serial)
            && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Gnome
            && context.content_purpose == 0
            && !self.atomic.active
            && self.composition.buffer.is_empty()
            && context.terminal_focus_receipt.is_some()
            && context.terminal_focus_receipt == self.terminal_input_focus_receipt()
    }

    pub(crate) fn gnome_terminal_suffix_view(&self) -> bool {
        self.gnome_terminal_presentation() && self.uses_native_terminal_input()
    }

    pub(crate) fn gnome_terminal_awaits_cell(&self) -> bool {
        if !self.gnome_terminal_presentation() {
            return false;
        }
        let Some(rect) = self.current_cursor_rect() else {
            return true;
        };
        !self.uses_native_terminal_input()
            || !(5..=32).contains(&rect[2])
            || (self.composition.preedit_dirty
                && self
                    .client_context
                    .gnome_pending_cells
                    .is_some_and(|cells| cells.precedes_end(rect)))
    }

    pub(crate) fn prepare_gnome_terminal_cell(&mut self, ch: char) {
        if !self.gnome_terminal_suffix_view() {
            return;
        }
        // A terminal can acknowledge several single-cell letters at once, or
        // report the position of an earlier letter after the next key. Keep
        // the actual anchor only while the same prefix is waiting for a cell.
        let prior = self.client_context.gnome_pending_cells.filter(|_| {
            self.composition.preedit_dirty
                && self
                    .composition
                    .pending_display_frame
                    .as_ref()
                    .is_some_and(|frame| self.precognition_identity_matches(frame))
        });
        self.client_context.gnome_pending_cells =
            if ch.is_ascii_alphabetic() || matches!(ch, 'а'..='я'|'А'..='Я'|'ё'|'Ё') {
                prior
                    .map(|mut cells| {
                        cells.letters = cells.letters.saturating_add(1);
                        cells
                    })
                    .or_else(|| {
                        self.current_cursor_rect()
                            .map(|first| PendingCells { first, letters: 1 })
                    })
            } else {
                None
            };
        self.client_context.hint_cursor_geometry = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::LayIbusEngine;
    use lay::config::LayConfig;

    #[test]
    fn gnome_terminal_suffix_needs_the_current_probe_and_post_key_cursor() {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Default::default(),
            true,
            true,
            LayConfig {
                layout_backend: "gnome".into(),
                ..LayConfig::default()
            },
        );
        engine.context_admission_required = false;
        engine.set_client_capabilities(9);
        let receipt = "/ctx\u{1f}gnome-shell";
        engine.client_context.focus_receipt = Some(receipt.into());
        engine.client_context.cursor_cell_width = 10;
        engine.remember_hint_geometry(40, 18, 10, 22);
        assert!(engine.finish_terminal_focus_probe(Some(receipt), true));
        assert!(engine.uses_native_terminal_input());
        // Ordinary Kitty or a direct-purpose terminal has no such observation.
        assert!(!engine.gnome_terminal_suffix_view());
        engine.prepare_gnome_terminal_cell('п');
        assert_eq!(engine.current_cursor_rect(), Some([40, 18, 10, 22]));

        engine.client_context.gnome_wezterm_serial = Some(engine.client_context.focus_serial);
        assert!(engine.gnome_terminal_suffix_view());
        engine.prepare_gnome_terminal_cell('п');
        assert_eq!(engine.current_cursor_rect(), None);
        engine.remember_hint_geometry(50, 18, 10, 22);
        assert_eq!(engine.current_cursor_rect(), Some([50, 18, 10, 22]));
        engine.composition.buffer.push('x');
        assert!(!engine.gnome_terminal_suffix_view());
        engine.composition.buffer.clear();
        engine.atomic.active = true;
        assert!(!engine.gnome_terminal_suffix_view());
        engine.atomic.active = false;
        for other in ["kde", "x11", "niri"] {
            engine.config.layout_backend = other.into();
            assert!(!engine.gnome_terminal_suffix_view());
        }
        engine.config.layout_backend = "gnome".into();
        assert!(engine.gnome_terminal_suffix_view());
        engine.client_context.focus_receipt = Some("/other\u{1f}gnome-shell".into());
        assert!(!engine.gnome_terminal_suffix_view());
        engine.client_context.focus_receipt = Some(receipt.into());
        engine.client_context.focus_serial += 1;
        assert!(!engine.gnome_terminal_suffix_view());
        assert_eq!(engine.current_cursor_rect(), None);
    }
}
