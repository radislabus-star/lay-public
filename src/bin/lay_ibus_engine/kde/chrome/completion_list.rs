//! An open Chrome search list can veto a Lay offer, never authorize an edit.
use super::{bounded, bus, LayIbusEngine, NativeFieldIdentity};
use crate::hint_view::GtkHintWindow;
use crate::kde::display::{stock_fixed_editor, InlineOffer};
use crate::window_interaction::desktop::kde;
use std::time::{Duration, Instant};

#[path = "late_list.rs"]
mod late_list;
use late_list::CollapsedList;

pub(super) fn matches_binding(
    bound: Option<&NativeFieldIdentity>,
    observed: &NativeFieldIdentity,
) -> bool {
    bound.is_none_or(|previous| observed.continues_from(previous))
}

fn editor_matches_window(
    bound: Option<&NativeFieldIdentity>,
    window: &super::FocusedWindow,
) -> bool {
    bound.is_none_or(|field| kde::native_window_continues(&field.desktop, window))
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
    pub(crate) async fn kde_inline_offer(
        &self,
    ) -> (InlineOffer, Option<CollapsedList>, Option<GtkHintWindow>) {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.atomic.active
            || self.content_is_sensitive()
            || self.client_context.content_purpose == crate::engine::IBUS_INPUT_PURPOSE_TERMINAL
            || self.has_proven_terminal_input()
        {
            return (InlineOffer::Ordinary, None, None);
        }
        let Some(token) = self.live_context_token() else {
            return (InlineOffer::Ordinary, None, None);
        };
        let binding = self.client_context.native_document_binding.as_ref();
        if binding.is_some_and(|field| !field.is_current(self)) {
            return (InlineOffer::Ordinary, None, None);
        }
        // Bound the entire read, including the second window check. No
        // polling, remembered popup or retry on a subsequent key.
        let deadline = Instant::now() + Duration::from_millis(32);
        let mut offer = bounded(deadline, async {
            let window = kde::observe_focused_window_until(deadline)?;
            let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid))
                .map_err(|_| "kde_hint_peer")?;
            let offer = if stock_fixed_editor(&exe)
                && editor_matches_window(binding.map(|b| b.identity()), &window)
            {
                (InlineOffer::FixedEditor, None, None)
            } else if !self.config.kde_allow_competing_hints
                && crate::kde::chrome::is_chrome_process(&exe)
            {
                match bus::chrome_search_list(window.clone(), binding.map(|b| b.identity())).await?
                {
                    Some((true, _, _)) => (InlineOffer::DeferToList, None, None),
                    Some((false, connection, field)) => (
                        InlineOffer::Ordinary,
                        Some(CollapsedList::new(self, token.clone(), connection, field)),
                        None,
                    ),
                    None => return Ok((InlineOffer::Ordinary, None, None)),
                }
            } else {
                let origin = (self.stock_gtk3_input_method()
                    && self.stock_pair_client()
                    && !self.is_writer_gtk_client()
                    && !super::firefox_hint_geometry::is_firefox_process(&exe)
                    && !crate::kde::chrome::is_chrome_process(&exe)
                    && !stock_fixed_editor(&exe)
                    && self.live_context_token().as_ref() == Some(&token))
                .then_some(GtkHintWindow {
                    identity: window.identity,
                    pid: window.pid,
                    activation: token,
                    surface: None,
                });
                return Ok((InlineOffer::Ordinary, None, origin));
            };
            let current = kde::observe_focused_window_until(deadline)?;
            if !kde::native_window_continues(&window, &current)
                || self.live_context_token() != Some(token)
            {
                return Ok((InlineOffer::Ordinary, None, None));
            }
            Ok(offer)
        })
        .await
        .unwrap_or_default();
        if let Some(window) = offer.2.as_mut() {
            self.prepare_gtk_hint_window(window, deadline).await;
        }
        offer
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
        let mut other_window = original.desktop.clone();
        assert!(editor_matches_window(None, &other_window));
        assert!(editor_matches_window(Some(original), &other_window));
        other_window.pid += 1;
        assert!(!editor_matches_window(Some(original), &other_window));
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
