//! A manual reversal can change input mode while GNOME still owns the
//! original IBus source. Complete that word before an ordinary Tab leaves.
use crate::engine::LayIbusEngine;
use crate::protocol::{has_input_modifier, AutocorrectSuppression};
use lay::desktop::LayoutBackend;

impl LayIbusEngine {
    pub(crate) fn gnome_manual_word_before_tab(&self, state: u32) -> bool {
        if self.config.active_layout_backend() != LayoutBackend::Gnome
            || has_input_modifier(state)
            || !self.config.auto_switch_layout
            || self.layout_gesture.layout_is_ru
                == self
                    .client_context
                    .factory_engine_profile
                    .initial_layout_is_ru()
            || !self.context_owns_active_preedit_manual_toggle()
            || !self.selected_visible_completion_suffix().is_empty()
        {
            return false;
        }
        let Some(AutocorrectSuppression::CurrentWord(word)) =
            self.committed_tail.autocorrect_suppression.as_ref()
        else {
            return false;
        };
        word.owner_lease_identity == self.client_context.runtime_owner_lease_identity
            && word.open_token_chars == self.composition.buffer.chars().count()
            && self.shared.lock().is_ok_and(|shared| {
                shared.active_path.as_deref() == Some(self.path.as_str())
                    && shared.autocorrect_suppression == self.committed_tail.autocorrect_suppression
            })
    }
}
