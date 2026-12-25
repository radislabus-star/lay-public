//! Borrow the application's exact editable GTK range for one physical
//! gesture. An IBus echo alone always keeps the normal exact-tail delegation.
//! Only the existing AuthorizedEdit executor can consume the range.
use super::super::desktop;
use super::{
    bounded, bus, exact_range, writer, LayIbusEngine, NativeFieldIdentity, NativeResult,
    SurroundingTextSnapshot, OBSERVATION_BUDGET, SELECTION_BUDGET,
};
use std::time::Instant;

#[cfg(test)]
impl NativeFieldIdentity {
    pub(in crate::window_interaction) fn gtk_test_entry() -> Self {
        Self {
            desktop: desktop::FocusedWindow {
                identity: "shell:editor".into(),
                pid: 3,
            },
            bus: "bus".into(),
            owner: ":1.37".into(),
            application: "/application".try_into().unwrap(),
            field: "/entry".try_into().unwrap(),
        }
    }
}

fn same_window(
    backend: lay::desktop::LayoutBackend,
    before: &desktop::FocusedWindow,
    after: &desktop::FocusedWindow,
) -> bool {
    use lay::desktop::LayoutBackend;
    match backend {
        LayoutBackend::Kde => desktop::kde::native_window_continues(before, after),
        LayoutBackend::Gnome => before.pid != 0 && !before.identity.is_empty() && before == after,
        _ => false,
    }
}

impl LayIbusEngine {
    pub(crate) fn gtk_word_range_current(&self) -> bool {
        self.client_context.gtk_word_range.is_some()
            && self.client_context.writer_pair_view.is_none()
            && self.gtk_manual_surrounding_current()
    }

    pub(in crate::window_interaction) async fn pin_gtk_word_range(&mut self) {
        if self.client_context.gtk_word_range.is_some()
            || self.client_context.writer_pair_view.is_some()
            || !self.gtk_manual_surrounding_current()
        {
            return;
        }
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let backend = self.config.active_layout_backend();
        let observed = bounded(deadline, async {
            let start = desktop::focused_window_until(backend, deadline)
                .await
                .ok_or("gtk_no_window")?;
            let (field, actual) = bus::read_gtk_entry(start.clone()).await?;
            let end = desktop::focused_window_until(backend, deadline)
                .await
                .ok_or("gtk_no_window")?;
            if !same_window(backend, &start, &end)
                || !self.gtk_manual_surrounding_current()
                || self.client_context.surrounding_text_snapshot.as_ref() != Some(&actual)
            {
                return Err("gtk_document_mismatch");
            }
            Ok(field)
        })
        .await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_native_document","stage":"gtk_gesture","status":"{}"}}"#,
                observed.as_ref().err().copied().unwrap_or("confirmed")
            ));
        }
        if let Ok(field) = observed {
            self.client_context.gtk_word_range = Some(Box::new(field));
        }
    }

    pub(crate) async fn select_gtk_word_range(
        &self,
        field: &NativeFieldIdentity,
        expected: &SurroundingTextSnapshot,
        backspaces: u32,
    ) -> NativeResult<()> {
        let range = exact_range(expected, backspaces)?;
        let backend = self.config.active_layout_backend();
        let valid = || {
            self.gtk_word_range_current()
                && self.client_context.surrounding_text_snapshot.as_ref() == Some(expected)
                && self.client_context.gtk_word_range.as_deref() == Some(field)
        };
        if !valid() {
            return Err("gtk_gesture_changed");
        }
        let until = Instant::now() + OBSERVATION_BUDGET;
        let (connection, identity) = bounded(until, async {
            let current = desktop::focused_window_until(backend, until)
                .await
                .ok_or("gtk_no_window")?;
            if !same_window(backend, &field.desktop, &current)
                || (self.is_writer_gtk_client() && !writer::matches_writer_window(&current, until))
            {
                return Err("gtk_changed_window");
            }
            let pair = bus::same_document_connection(current, field).await?;
            if self.is_writer_gtk_client() {
                bus::verify_writer_paragraph(&pair.0, &pair.1).await?;
            }
            Ok(pair)
        })
        .await?;
        let until = Instant::now() + SELECTION_BUDGET;
        bounded(until, async {
            if !valid() {
                return Err("gtk_gesture_changed");
            }
            Box::pin(bus::select_exact_for(
                &connection,
                &identity,
                expected,
                range,
                bus::SelectionRead::RecordedPair(&valid),
            ))
            .await?;
            if self.is_writer_gtk_client() {
                bus::verify_writer_paragraph(&connection, &identity).await?;
            }
            let end = desktop::focused_window_until(backend, until)
                .await
                .ok_or("gtk_no_window")?;
            if !valid() || !same_window(backend, &identity.desktop, &end) {
                return Err("gtk_selection_changed");
            }
            Ok(())
        })
        .await
    }
}
