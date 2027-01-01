//! Borrow the application's exact editable range for one physical
//! gesture. A conflicting toolkit read must stop even an apparent IBus undo.
//! Only the existing AuthorizedEdit executor can consume the range.
use super::super::desktop;
use super::{
    bounded, bus, exact_range, writer, LayIbusEngine, NativeFieldIdentity, NativeResult,
    SurroundingTextSnapshot, OBSERVATION_BUDGET, SELECTION_BUDGET,
};
use crate::context_admission::AdmissionToken;
use crate::managed::ManualEntry;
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

async fn read_gtk_range(
    backend: lay::desktop::LayoutBackend,
    kind: ManualEntry,
    expected: &SurroundingTextSnapshot,
) -> NativeResult<Option<Box<NativeFieldIdentity>>> {
    let deadline = Instant::now() + OBSERVATION_BUDGET;
    let observed = bounded(deadline, async {
        let start = desktop::focused_window_until(backend, deadline)
            .await
            .ok_or("gtk_no_window")?;
        let (field, actual) = bus::read_gtk_entry(start.clone(), kind).await?;
        let end = desktop::focused_window_until(backend, deadline)
            .await
            .ok_or("gtk_no_window")?;
        if !same_window(backend, &start, &end) || expected != &actual {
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
    manual_range_result(kind, observed)
}

fn manual_range_result(
    kind: ManualEntry,
    observed: NativeResult<NativeFieldIdentity>,
) -> NativeResult<Option<Box<NativeFieldIdentity>>> {
    // The existing GTK3 probe supplements its ordinary tail route. For
    // GTK4 and Qt6 a negative receipt is terminal, even for auto-undo.
    match (kind, observed) {
        (_, Ok(field)) => Ok(Some(Box::new(field))),
        (ManualEntry::Gtk3, Err(_)) => Ok(None),
        (_, Err(reason)) => Err(reason),
    }
}

#[test]
fn xrdp_entry_negative_receipt_cannot_become_ordinary_tail_replay() {
    for kind in [ManualEntry::Gtk4, ManualEntry::Qt6] {
        for reason in [
            "gtk_document_mismatch",
            "native_selection_present",
            "native_field_changed",
            "native_deadline",
        ] {
            assert_eq!(manual_range_result(kind, Err(reason)).unwrap_err(), reason);
        }
    }
    assert!(matches!(
        manual_range_result(ManualEntry::Gtk3, Err("native_deadline")),
        Ok(None)
    ));
    for kind in [ManualEntry::Gtk3, ManualEntry::Gtk4, ManualEntry::Qt6] {
        let pinned = manual_range_result(kind, Ok(NativeFieldIdentity::gtk_test_entry()))
            .unwrap()
            .unwrap();
        assert_eq!(pinned.field.as_str(), "/entry");
    }
}

/// Only the read can leave the IBus guard. Bind an application reply to
/// the same input observation even if a callback restores identical text.
pub(in crate::window_interaction) struct Gtk4WordRead {
    snapshot: SurroundingTextSnapshot,
    focus: u64,
    lease: u64,
    revision: u64,
    layout: u64,
    tail: u64,
    fresh: bool,
    receipt: String,
}

impl Gtk4WordRead {
    pub(in crate::window_interaction) async fn read(
        &self,
    ) -> NativeResult<Box<NativeFieldIdentity>> {
        read_gtk_range(
            lay::desktop::LayoutBackend::Kde,
            ManualEntry::Gtk4,
            &self.snapshot,
        )
        .await?
        .ok_or("gtk_unconfirmed_read")
    }

    pub(in crate::window_interaction) fn is_current(
        &self,
        engine: &LayIbusEngine,
        token: Option<&AdmissionToken>,
    ) -> bool {
        self.same_field_observation(engine)
            && self.tail == engine.committed_tail.epoch
            && self.fresh == engine.committed_tail.buffer.is_empty()
            && engine.gtk4_read_eligible(token)
    }

    pub(in crate::window_interaction) fn acquisition_matches(&self, fresh: bool) -> bool {
        self.fresh == fresh
    }

    // Only the ordinary TD-159 acquisition may republish the same tail
    // under a new epoch. The full source was rechecked immediately before it.
    pub(in crate::window_interaction) fn can_pin(&self, engine: &LayIbusEngine) -> bool {
        self.same_field_observation(engine)
            && (self.tail == engine.committed_tail.epoch
                || (self.fresh && engine.exact_snapshot_manual_source_is_current()))
            && engine.manual_entry_for_gesture() == Some(ManualEntry::Gtk4)
            && engine.manual_toggle_authority()
                == crate::engine::ManualToggleAuthority::ImeCommittedTail
            && engine.client_context.gtk_word_range.is_none()
            && engine.client_context.writer_pair_view.is_none()
    }

    fn same_field_observation(&self, engine: &LayIbusEngine) -> bool {
        let c = &engine.client_context;
        self.focus == c.focus_serial
            && self.lease == c.runtime_owner_lease_identity
            && self.revision == c.surrounding_observation_revision
            && self.layout == engine.layout_gesture.layout_generation
            && c.focus_receipt.as_deref() == Some(self.receipt.as_str())
            && c.surrounding_text_snapshot.as_ref() == Some(&self.snapshot)
    }
}

impl LayIbusEngine {
    fn gtk4_read_eligible(&self, token: Option<&AdmissionToken>) -> bool {
        self.kde_manual_entry() == Some(ManualEntry::Gtk4)
            && self.client_context.gtk_word_range.is_none()
            && self.client_context.writer_pair_view.is_none()
            && if self.committed_tail.buffer.is_empty() {
                self.gtk_manual_read_allowed(token) && self.can_acquire_fresh_exact_manual_source()
            } else {
                self.manual_toggle_authority()
                    == crate::engine::ManualToggleAuthority::ImeCommittedTail
                    && self.exact_gtk_manual_receipt_at(token)
            }
    }

    pub(in crate::window_interaction) fn prepare_gtk4_word_read(
        &self,
        token: Option<&AdmissionToken>,
    ) -> Option<Gtk4WordRead> {
        if !self.gtk4_read_eligible(token) {
            return None;
        }
        let c = &self.client_context;
        Some(Gtk4WordRead {
            snapshot: c.surrounding_text_snapshot.clone()?,
            focus: c.focus_serial,
            lease: c.runtime_owner_lease_identity,
            revision: c.surrounding_observation_revision,
            layout: self.layout_gesture.layout_generation,
            tail: self.committed_tail.epoch,
            fresh: self.committed_tail.buffer.is_empty(),
            receipt: c.focus_receipt.clone()?,
        })
    }

    pub(crate) fn gtk_word_range_current(&self) -> bool {
        self.client_context.gtk_word_range.is_some()
            && self.client_context.writer_pair_view.is_none()
            && self.gtk_manual_surrounding_current()
    }

    pub(in crate::window_interaction) async fn pin_gtk_word_range(&mut self) -> NativeResult<()> {
        if self.client_context.gtk_word_range.is_some()
            || self.client_context.writer_pair_view.is_some()
        {
            return Ok(());
        }
        let Some(kind) = self.manual_entry_for_gesture() else {
            return Ok(());
        };
        let Some(expected) = self.client_context.surrounding_text_snapshot.as_ref() else {
            return Ok(());
        };
        let field = read_gtk_range(self.config.active_layout_backend(), kind, expected).await?;
        if self.manual_entry_for_gesture() == Some(kind) {
            self.client_context.gtk_word_range = field;
        } else if kind != ManualEntry::Gtk3 {
            return Err("gtk_gesture_changed");
        }
        Ok(())
    }

    // This is a receipt for a selection already issued, never a new
    // grant. The caller must re-read the full field under the new token.
    fn gtk4_selection_reset(&self, kind: ManualEntry) -> Option<AdmissionToken> {
        if kind != ManualEntry::Gtk4
            || self.kde_manual_entry() != Some(kind)
            || self.client_context.gtk_word_range.is_none()
            || self.client_context.writer_pair_view.is_some()
        {
            return None;
        }
        let source = self.context_bridge_token.as_ref()?;
        let current = self
            .context_admission
            .as_ref()?
            .selection_result_context(source)?;
        (source != &current && self.context_token.as_ref() == Some(source)).then_some(current)
    }

    // A Reset cannot grant an edit. These checks are only for a selection
    // we already issued while the original bridge was current.
    fn gnome_selected_context(&self) -> Option<AdmissionToken> {
        let client = self.client_context.focus_receipt.as_deref()?;
        let program = client.split_once('\u{1f}')?.1.strip_prefix("gtk3-im:")?;
        if !self.gnome_gtk_completed_word()
            || !self.stock_gtk3_input_method()
            || program.is_empty()
            || super::firefox_hint_geometry::is_firefox_process(std::path::Path::new(program))
            || self.is_writer_gtk_client()
            || self.client_context.gtk_word_range.is_none()
            || self.client_context.writer_pair_view.is_some()
            || !self
                .committed_tail
                .buffer
                .strip_suffix(' ')?
                .chars()
                .last()?
                .is_alphabetic()
        {
            return None;
        }
        let source = self.context_bridge_token.as_ref()?;
        let current = self
            .context_admission
            .as_ref()?
            .selection_result_context(source)?;
        (source != &current && self.context_token.as_ref() == Some(source)).then_some(current)
    }

    pub(crate) fn settle_gtk_selection_reset(&mut self, current: AdmissionToken) {
        if self
            .gtk4_selection_reset(ManualEntry::Gtk4)
            .or_else(|| self.gnome_selected_context())
            .as_ref()
            != Some(&current)
        {
            return;
        }
        // Only the post-Reset unknown scope is eligible for settlement.
        self.context_word_scope = Some(current.word_scope());
        self.context_token = Some(current.clone());
        self.context_bridge_token = Some(current);
    }

    pub(crate) async fn select_gtk_word_range(
        &self,
        field: &NativeFieldIdentity,
        expected: &SurroundingTextSnapshot,
        backspaces: u32,
    ) -> NativeResult<Option<AdmissionToken>> {
        let range = exact_range(expected, backspaces)?;
        let backend = self.config.active_layout_backend();
        let kind = self
            .manual_entry_for_gesture()
            .ok_or("gtk_gesture_changed")?;
        let scope = || {
            self.client_context.writer_pair_view.is_none()
                && self.client_context.surrounding_text_snapshot.as_ref() == Some(expected)
                && self.client_context.gtk_word_range.as_deref() == Some(field)
        };
        let valid = || scope() && self.manual_entry_for_gesture() == Some(kind);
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
            let pair = bus::same_entry_connection(current, field, kind).await?;
            if self.is_writer_gtk_client() {
                bus::verify_writer_paragraph(&pair.0, &pair.1).await?;
            }
            Ok(pair)
        })
        .await?;
        // A stock XRDP editor without Collection must walk its accessible
        // tree after registration. Finish that observation under the SAME
        // deadline as connection identity. Reserve the acknowledgement
        // interval for the one selection, readback and final focus check.
        let prepared = match kind {
            ManualEntry::Gtk3 => None,
            ManualEntry::Gtk4 | ManualEntry::Qt6 => {
                if !valid() {
                    return Err("gtk_gesture_changed");
                }
                Some(
                    bounded(
                        until,
                        bus::prepare_exact_range(
                            &connection,
                            &identity,
                            expected,
                            range,
                            bus::SelectionRead::ToolkitEntry(&valid),
                        ),
                    )
                    .await?,
                )
            }
        };
        let until = Instant::now() + SELECTION_BUDGET;
        bounded(until, async {
            if !valid() {
                return Err("gtk_gesture_changed");
            }
            if let Some(prepared) = prepared {
                Box::pin(prepared.select()).await?;
            } else {
                Box::pin(bus::select_exact_for(
                    &connection,
                    &identity,
                    expected,
                    range,
                    bus::SelectionRead::RecordedPair(&valid),
                ))
                .await?;
            }
            if self.is_writer_gtk_client() {
                bus::verify_writer_paragraph(&connection, &identity).await?;
            }
            // GTK 4 can synchronously Reset during AddSelection, like
            // Gecko. Require the exact selected document again, using
            // the same connection, field, role and original deadline.
            let reset = self.gtk4_selection_reset(kind);
            if reset.is_some() {
                Box::pin(bus::verify_selected_range(
                    &connection,
                    &identity,
                    expected,
                    range,
                    bus::SelectionRead::ToolkitEntry(&valid),
                ))
                .await?;
            }
            let end = desktop::focused_window_until(backend, until)
                .await
                .ok_or("gtk_no_window")?;
            let current = match reset.as_ref() {
                Some(token) => scope() && self.gtk4_selection_reset(kind).as_ref() == Some(token),
                None => valid(),
            };
            if !current
                && kind == ManualEntry::Gtk3
                && backend == lay::desktop::LayoutBackend::Gnome
                && same_window(backend, &identity.desktop, &end)
                && scope()
            {
                let changed = "gtk_selection_changed";
                let post = self.gnome_selected_context().ok_or(changed)?;
                let still = || scope() && self.gnome_selected_context().as_ref() == Some(&post);
                let exe =
                    std::fs::read_link(format!("/proc/{}/exe", end.pid)).map_err(|_| changed)?;
                if super::firefox_hint_geometry::is_firefox_process(&exe)
                    || !Self::closed_selection(expected, range, &self.committed_tail.buffer)
                    || !still()
                {
                    return Err(changed);
                }
                // Same field and original deadline. The callback chooses a
                // strict read mode, so check the new token explicitly too.
                Box::pin(bus::verify_selected_range(
                    &connection,
                    &identity,
                    expected,
                    range,
                    bus::SelectionRead::RecordedPair(&still),
                ))
                .await?;
                if !still() {
                    return Err(changed);
                }
                let final_focus = desktop::focused_window_until(backend, until)
                    .await
                    .ok_or("gtk_no_window")?;
                if !same_window(backend, &identity.desktop, &final_focus) || !still() {
                    return Err(changed);
                }
                return Ok(Some(post));
            }
            if !current || !same_window(backend, &identity.desktop, &end) {
                return Err("gtk_selection_changed");
            }
            Ok(reset)
        })
        .await
    }
}

impl LayIbusEngine {
    pub(in crate::window_interaction) fn closed_selection(
        expected: &SurroundingTextSnapshot,
        range: (i32, i32),
        tail: &str,
    ) -> bool {
        if expected.has_selection()
            || range.0 < 0
            || range.1 <= range.0
            || expected.text.chars().count() != range.1 as usize
            || expected.cursor_pos as usize != range.1 as usize
        {
            return false;
        }
        let mut field = expected.text.chars();
        if range.0 > 0 && field.nth(range.0 as usize - 1) != Some(' ') {
            return false;
        }
        let selected = field.as_str();
        tail.ends_with(selected)
            && selected
                .strip_suffix(' ')
                .is_some_and(|word| !word.is_empty() && word.chars().all(char::is_alphabetic))
    }
}
