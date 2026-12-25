//! Firefox can omit the IBus caret after an equal-width pair undo. The
//! result can be observed through the same pinned field, but any repeat
//! must select an absolute range. Never install a native input binding.
use super::super::{exact_range, NativeResult, SELECTION_BUDGET};
use super::*;

/// One lock, one manual RPC. The borrowed view cannot outlive the lock.
/// A successful edit already consumes the snapshot. If the gesture stops
/// early, including cancellation during selection, discard the view here.
pub(crate) struct ManualPairView<'a> {
    pub(crate) engine: &'a mut LayIbusEngine,
    temporary: bool,
}

impl Drop for ManualPairView<'_> {
    fn drop(&mut self) {
        // A full Writer paragraph is valid only for this gesture. Never
        // leave its final blank in the relative IBus observation slot.
        let gtk = self.engine.client_context.gtk_word_range.take().is_some();
        let writer = self.engine.client_context.writer_pair_view.take().is_some()
            || (gtk && self.engine.is_writer_gtk_client());
        if (self.temporary || writer)
            && self
                .engine
                .client_context
                .surrounding_text_snapshot
                .is_some()
        {
            self.engine.observe_document_snapshot(None);
        }
    }
}

impl LayIbusEngine {
    pub(crate) fn manual_pair_view(&mut self) -> ManualPairView<'_> {
        ManualPairView {
            temporary: self.interior_pair_ready(),
            engine: self,
        }
    }

    pub(in super::super) fn interior_pair_ready(&self) -> bool {
        let Some(p) = self.committed_tail.pending_visible_postcondition.as_ref() else {
            return false;
        };
        let Some(r) = p.kde_correction_return.as_ref() else {
            return false;
        };
        p.dispatched_at.elapsed().as_millis() <= 1500
            && r.recorded_at.elapsed() <= crate::tail_memory::IME_AUTO_UNDO_MAX_AGE
            && r.boundary_forward_action.is_some()
            && r.kde_pair.is_some()
            && self.client_context.surrounding_text_snapshot.is_none()
            && p.expected_external_snapshot
                .as_ref()
                .is_some_and(|s| !s.unselected_end())
            && r.kde_repeat
                .as_ref()
                .and_then(|v| v.document_origin_at_current_revision(self))
                .is_some_and(|origin| origin.client == ReturnClient::Firefox)
            && self.pending_firefox_field().is_some()
    }

    pub(super) async fn read_interior_pair(&mut self, field: &NativeFieldIdentity) -> bool {
        if !self.interior_pair_ready() {
            return false;
        }
        let result = Self::read_return_document(field)
            .await
            .and_then(|(identity, actual)| {
                self.confirm_interior_pair(&identity, actual)
                    .then_some(())
                    .ok_or("mismatch")
            });
        crate::trace::record(format!(
            r#"{{"kind":"ibus_document_pair_range","stage":"{}"}}"#,
            result.as_ref().err().copied().unwrap_or("confirmed")
        ));
        result.is_ok()
    }

    pub(in super::super) fn confirm_interior_pair(
        &mut self,
        identity: &NativeFieldIdentity,
        actual: SurroundingTextSnapshot,
    ) -> bool {
        if !self.interior_pair_ready()
            || self
                .pending_firefox_field()
                .is_none_or(|old| !identity.continues_from(old))
            || actual.has_selection()
            || actual.unselected_end()
            || self.client_context.surrounding_text_snapshot.is_some()
        {
            return false;
        }
        let Some(pending) = self.committed_tail.pending_visible_postcondition.as_mut() else {
            return false;
        };
        if pending.expected_external_snapshot.as_ref() != Some(&actual)
            || !pending
                .kde_correction_return
                .as_mut()
                .filter(|r| r.boundary_forward_action.is_some() && r.kde_pair.is_some())
                .and_then(|r| r.kde_repeat.as_mut())
                .is_some_and(|receipt| receipt.require_firefox_range())
        {
            return false;
        }
        self.observe_document_snapshot(Some(actual));
        if self.observe_visible_postcondition() == OutcomeProof::ExistingPostconditionConfirmed
            && self.stock_boundary_inverse_is_current()
        {
            return true;
        }
        self.observe_document_snapshot(None);
        false
    }

    // Called only for an authorized replay. Match the user's field before
    // reading text, again at selection, and once more before CommitText.
    pub(crate) async fn select_document_pair_range(
        &self,
        pin: &DocumentReturn,
        expected: &SurroundingTextSnapshot,
        backspaces: u32,
    ) -> NativeResult<crate::context_admission::AdmissionToken> {
        let scope = || {
            pin.range_only
                && pin.client != ReturnClient::Editor
                && self.stock_return_document()
                && self.stock_pair_client()
                && self.layout_gesture.layout_generation == pin.layout
                && self.context_token.as_ref() == Some(&pin.token)
                && match pin.client {
                    ReturnClient::Firefox => !expected.unselected_end(),
                    ReturnClient::Writer => {
                        expected.unselected_end()
                            && self.client_context.writer_pair_view.as_deref() == Some(pin)
                    }
                    ReturnClient::Editor => false,
                }
                && self.client_context.surrounding_text_snapshot.as_ref() == Some(expected)
                && expected
                    .pair_neighbors(&self.committed_tail.buffer)
                    .is_some()
        };
        let admission = self
            .context_admission
            .as_ref()
            .ok_or("firefox_pair_no_context")?;
        let valid = || scope() && admission.revalidate_bridge(&pin.token);
        if !valid() {
            return Err("firefox_pair_source_changed");
        }
        let range = exact_range(expected, backspaces)?;
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let (connection, identity) = bounded(deadline, async {
            let current = kde::observe_focused_window_until(deadline)?;
            if !kde::native_window_continues(&pin.field.desktop, &current) {
                return Err("changed_window");
            }
            let pair = bus::same_document_connection(current, &pin.field).await?;
            if pin.client == ReturnClient::Writer {
                bus::verify_writer_paragraph(&pair.0, &pair.1).await?;
            }
            Ok(pair)
        })
        .await?;
        let deadline = Instant::now() + SELECTION_BUDGET;
        bounded(deadline, async {
            if !valid()
                || !kde::native_window_continues(
                    &identity.desktop,
                    &kde::observe_focused_window_until(deadline)?,
                )
            {
                return Err("firefox_pair_source_changed");
            }
            Box::pin(bus::select_exact_for(
                &connection,
                &identity,
                expected,
                range,
                bus::SelectionRead::RecordedPair(&valid),
            ))
            .await?;
            // Gecko may synchronously Reset when it accepts AddSelection.
            // Do not use any former word or caret grant after that event.
            // The one in-flight edit still requires the live selected
            // range and the full unchanged document under the new token.
            let current = admission
                .selection_result_context(&pin.token)
                .ok_or("native_selection_context_changed")?;
            if current != pin.token {
                Box::pin(bus::verify_selected_range(
                    &connection,
                    &identity,
                    expected,
                    range,
                    bus::SelectionRead::RecordedPair(&valid),
                ))
                .await?;
            }
            if pin.client == ReturnClient::Writer {
                bus::verify_writer_paragraph(&connection, &identity).await?;
            }
            if !kde::native_window_continues(
                &identity.desktop,
                &kde::observe_focused_window_until(deadline)?,
            ) || !scope()
                || !admission.revalidate_bridge(&current)
            {
                return Err("native_selected_target_changed");
            }
            Ok(current)
        })
        .await
    }

    // Publish only the epoch of an already committed range against the
    // post-Reset bridge. The observer still has to receive and match Reset.
    // Keep the new unknown scope paired with its own token. The original
    // pair pin stays inert until the real Reset callback and final result.
    pub(crate) fn settle_pair_range_dispatch(
        &mut self,
        pin: &DocumentReturn,
        current: crate::context_admission::AdmissionToken,
    ) {
        if current == pin.token
            || self.context_bridge_token.as_ref() != Some(&pin.token)
            || self.context_token.as_ref() != Some(&pin.token)
            || !pin.range_only
            || pin.client == ReturnClient::Editor
            || self
                .context_admission
                .as_ref()
                .and_then(|a| a.selection_result_context(&pin.token))
                != Some(current.clone())
        {
            return;
        }
        self.context_word_scope = Some(current.word_scope());
        self.context_token = Some(current.clone());
        self.context_bridge_token = Some(current);
    }

    pub(crate) fn same_pair_range_dispatch(&self, pin: &DocumentReturn) -> bool {
        pin.range_only
            && pin.client != ReturnClient::Editor
            && self.stock_pair_client()
            && self.context_token.as_ref().is_some_and(|current| {
                self.context_bridge_token.as_ref() == Some(current)
                    && self
                        .context_admission
                        .as_ref()
                        .and_then(|a| a.selection_result_context(&pin.token))
                        .as_ref()
                        == Some(current)
            })
    }
}
