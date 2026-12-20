//! An open Chrome search list can veto a Lay offer, never authorize an edit.
use super::{bounded, bus, LayIbusEngine, NativeFieldIdentity};
use crate::window_interaction::desktop::kde;
use std::time::{Duration, Instant};

pub(super) fn matches_binding(
    bound: Option<&NativeFieldIdentity>,
    observed: &NativeFieldIdentity,
) -> bool {
    bound.is_none_or(|previous| observed.continues_from(previous))
}

// AT-SPI StateType, not X11 modifier or IBus key bits. The editor must
// still be editable, enabled, expanded, focused, showing and visible.
pub(super) fn open_list_states(bits: &[u32]) -> bool {
    let [low, high, ..] = bits else {
        return false;
    };
    const REQUIRED: u32 = (1 << 7) | (1 << 8) | (1 << 10) | (1 << 12) | (1 << 25) | (1 << 30);
    const COLLAPSED_DEFUNCT_OR_STALE: u32 = (1 << 5) | (1 << 6) | (1 << 27);
    const READ_ONLY: u32 = 1 << (43 - 32);
    low & REQUIRED == REQUIRED && low & COLLAPSED_DEFUNCT_OR_STALE == 0 && high & READ_ONLY == 0
}

impl LayIbusEngine {
    pub(crate) async fn kde_chrome_offers_completion(&self) -> bool {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.config.kde_allow_competing_hints
            || self.atomic.active
            || self.content_is_sensitive()
            || self.client_context.content_purpose == crate::engine::IBUS_INPUT_PURPOSE_TERMINAL
            || self.has_proven_terminal_input()
        {
            return false;
        }
        let Some(token) = self.live_context_token() else {
            return false;
        };
        let binding = self.client_context.native_document_binding.as_ref();
        if binding.is_some_and(|field| !field.is_current(self)) {
            return false;
        }
        // Bound the entire read, including the second window check. No
        // polling, remembered popup or retry on a subsequent key.
        let deadline = Instant::now() + Duration::from_millis(32);
        bounded(deadline, async {
            let window = kde::observe_focused_window_until(deadline)?;
            if !crate::kde::chrome::supports_native_prefix(window.pid)
                || !bus::chrome_search_list_open(window.clone(), binding.map(|b| b.identity()))
                    .await?
            {
                return Ok(false);
            }
            let current = kde::observe_focused_window_until(deadline)?;
            Ok(kde::native_window_continues(&window, &current)
                && self.live_context_token() == Some(token))
        })
        .await
        .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_chrome_search_in_the_same_window_cannot_veto_the_bound_field() {
        let (_, binding) = super::super::tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        let original = binding.identity();
        let mut next = original.clone();
        assert!(matches_binding(None, &next));
        assert!(matches_binding(Some(original), &next));
        next.field = "/another".try_into().unwrap();
        assert!(!matches_binding(Some(original), &next));
    }

    #[test]
    fn only_a_current_expanded_editable_list_can_veto_an_offer() {
        // Same accessible in the open and closed Plasma Chrome fixture.
        let open = [1_191_190_400, 1120];
        assert!(open_list_states(&open));
        assert!(!open_list_states(&[1_191_189_376, 1120]));
        assert!(!open_list_states(&open[..1]));
        for flag in [5, 6, 7, 8, 10, 12, 25, 27, 30] {
            assert!(!open_list_states(&[open[0] ^ (1 << flag), open[1]]));
        }
        assert!(!open_list_states(&[open[0], open[1] | (1 << 11)]));
    }
}
