//! A Writer paragraph may publish the newly completed word through IBus
//! without its final separator. Only a fresh, matching document can supply it.
use super::super::desktop::kde;
use super::{
    bounded, bus, AdmissionToken, FocusedWindow, LayIbusEngine, SurroundingTextSnapshot,
    OBSERVATION_BUDGET,
};
use crate::kde::correction_return::{DocumentReturn, ReturnClient};
use std::io::{BufRead, Read};
use std::time::Instant;

fn at_end(field: &SurroundingTextSnapshot) -> bool {
    !field.has_selection() && field.cursor_pos as usize == field.text.chars().count()
}

fn gtk3_backend(maps: impl Read) -> bool {
    let mut maps = std::io::BufReader::new(maps.take(1024 * 1024));
    let mut line = Vec::new();
    loop {
        line.clear();
        if maps.read_until(b'\n', &mut line).is_err() || !line.ends_with(b"\n") {
            return false;
        }
        let mut fields = line
            .split(u8::is_ascii_whitespace)
            .filter(|f| !f.is_empty());
        if fields.nth(1) == Some(b"r-xp")
            && fields.nth(3) == Some(b"/usr/lib/libreoffice/program/libvclplug_gtk3lo.so")
            && fields.next().is_none()
        {
            return true;
        }
    }
}

fn writer_process(pid: u32) -> bool {
    std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
        && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
        && std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| {
            exe == std::path::Path::new("/usr/lib/libreoffice/program/soffice.bin")
        })
}

pub(super) fn matches_writer_window(desktop: &FocusedWindow, deadline: Instant) -> bool {
    writer_process(desktop.pid)
        && writer_window(deadline).is_some_and(|window| kde::same_native_window(desktop, &window))
}

fn writer_window(deadline: Instant) -> Option<FocusedWindow> {
    // The soffice process can also own Calc, Impress and non-document windows.
    let active = crate::kde_focus::read_with_deadline(deadline, false).ok()?;
    let info: serde_json::Value = serde_json::from_str(&active.info).ok()?;
    if info.get("wmClass")?.as_str()? != "libreoffice-writer" {
        return None;
    }
    let window = FocusedWindow::from_info(active.identity, &active.info)?;
    let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid)).ok()?;
    if exe != std::path::Path::new("/usr/lib/libreoffice/program/soffice.bin")
        || !std::fs::File::open(format!("/proc/{}/maps", window.pid)).is_ok_and(gtk3_backend)
    {
        return None;
    }
    Some(window)
}

fn missing_separator(ibus: &SurroundingTextSnapshot, owned: &str) -> bool {
    let Some(word) = owned.strip_suffix(' ') else {
        return false;
    };
    word.ends_with(char::is_alphabetic) && at_end(ibus) && ibus.text.ends_with(word)
}

fn same_completed_line(
    ibus: &SurroundingTextSnapshot,
    paragraph: &SurroundingTextSnapshot,
    owned: &str,
) -> bool {
    missing_separator(ibus, owned)
        && at_end(paragraph)
        && paragraph.text.strip_suffix(' ') == Some(ibus.text.as_str())
        && paragraph.text.ends_with(owned)
}

fn complete_owned_paragraph(paragraph: &SurroundingTextSnapshot, owned: &str) -> bool {
    at_end(paragraph)
        && paragraph.text == owned
        && owned
            .strip_suffix(' ')
            .is_some_and(|s| s.ends_with(char::is_alphabetic))
}

impl LayIbusEngine {
    pub(crate) fn is_writer_gtk_client(&self) -> bool {
        self.client_context
            .focus_receipt
            .as_deref()
            .and_then(|id| id.split_once('\u{1f}'))
            .is_some_and(|(_, client)| client == "gtk3-im:soffice")
    }

    // A cold Writer starts tracking paragraph focus only after the first
    // accessibility query and subsequent editing. This metadata-only read
    // grants no edit and stores no text, field, or authority.
    pub(in super::super) async fn prime_writer_focus(&self) {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || self.config.trigger != "double-lshift"
            || self.content_is_sensitive()
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
            || std::env::var_os("XRDP_SESSION").is_none_or(|id| id.is_empty())
        {
            return;
        }
        let deadline = Instant::now() + super::IO_BUDGET;
        let Some(window) = writer_window(deadline) else {
            return;
        };
        let result = bounded(deadline, bus::focused_document_identity(window)).await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_native_document","stage":"writer_focus_metadata","status":"{}"}}"#,
                result.err().unwrap_or("focused")
            ));
        }
    }

    fn publish_writer_observation(
        &mut self,
        token: &AdmissionToken,
        deadline: Instant,
        actual: SurroundingTextSnapshot,
    ) {
        if self.context_token.as_ref() == Some(token)
            && self
                .context_admission
                .as_ref()
                .is_some_and(|adapter| adapter.revalidate_bridge(token))
            && Instant::now() < deadline
        {
            self.observe_document_snapshot(Some(actual));
        }
    }

    // Called only during the existing manual bridge request. Do not bind a
    // native editor, issue an edit, or turn a missing callback into a receipt.
    pub(super) async fn observe_writer_separator(&mut self) -> bool {
        let context = &self.client_context;
        if !self.committed_tail.buffer.ends_with(' ')
            || !self.is_writer_gtk_client()
            || !self.stock_pair_client()
            || !context.surrounding_text_callback_observed
            || !self.content_allows_text_assistance()
            || !self.context_word_is_known()
            || self.has_live_composition_state()
            || self.layout_gesture.pending_manual_toggle
            || self.exact_replay_quarantine_active()
            || self.exact_replay_tail_change_quarantined
            || self.config.trigger != "double-lshift"
            || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11")
            || std::env::var_os("XRDP_SESSION").is_none_or(|id| id.is_empty())
        {
            return true;
        }
        let ibus = context.surrounding_text_snapshot.as_ref();
        let tail = &self.committed_tail.buffer;
        let pair = self.writer_pair_needs_separator();
        // Writer can have no new surrounding-text snapshot after ordinary
        // Space. An older echo is never a substitute. The only possible
        // source then is an independently read *entire* owned paragraph.
        let prior = match ibus {
            None if !pair
                && self.committed_tail.pending_visible_postcondition.is_none()
                && self
                    .shared
                    .lock()
                    .is_ok_and(|s| s.pending_auto_undo.is_none()) =>
            {
                None
            }
            Some(s) if missing_separator(s, tail) => {
                // A failed post-write read lost its one-gesture field binding.
                // A second gesture must not release its deferred layout change
                // by finding a paragraph containing the same text.
                if !pair
                    && self
                        .committed_tail
                        .pending_visible_postcondition
                        .as_ref()
                        .is_some_and(|p| p.layout_sync_text.is_some() && p.feedback.is_none())
                {
                    return false;
                }
                None
            }
            Some(s) if pair && at_end(s) && s.text.ends_with(tail) => {
                let Some(origin) = self.confirmed_writer_origin() else {
                    return true;
                };
                Some(origin)
            }
            _ => return true,
        };
        let Some(token) = self.live_context_token() else {
            return true;
        };
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let Some(start) = writer_window(deadline) else {
            return true;
        };
        // Writer and GtkIMContext can disagree by one final blank. The
        // paragraph confirms the result, never a relative deletion point.
        let observed = bounded(deadline, async {
            let (field, actual) = if let Some(origin) = prior.as_ref() {
                let (connection, field) =
                    bus::same_document_connection(start.clone(), &origin.field).await?;
                let actual = bus::writer_snapshot(&connection, &field).await?;
                (field, actual)
            } else {
                bus::read_writer_paragraph(start.clone()).await?
            };
            let current = writer_window(deadline).ok_or("native_no_desktop")?;
            if !kde::native_window_continues(&start, &current) {
                return Err("native_field_changed");
            }
            let matches = match ibus {
                None => complete_owned_paragraph(&actual, tail),
                Some(full) if prior.is_some() => full == &actual,
                Some(short) => same_completed_line(short, &actual, tail),
            };
            if !matches {
                return Err("writer_separator_mismatch");
            }
            Ok((field, actual))
        })
        .await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_native_document","stage":"writer_separator","status":"{}"}}"#,
                observed.as_ref().err().copied().unwrap_or("observed")
            ));
        }
        let Ok((field, actual)) = observed else {
            return false;
        };
        if !pair {
            if self.context_token.as_ref() != Some(&token)
                || !self
                    .context_admission
                    .as_ref()
                    .is_some_and(|adapter| adapter.revalidate_bridge(&token))
                || Instant::now() >= deadline
            {
                return false;
            }
            // Attach the paragraph before publishing. The manual view clears
            // both together on early return, including a failed confirmation.
            self.client_context.gtk_word_range = Some(Box::new(field));
            self.publish_writer_observation(&token, deadline, actual.clone());
            return self.client_context.surrounding_text_snapshot.as_ref() == Some(&actual)
                && (self.committed_tail.pending_visible_postcondition.is_none()
                    || self.observe_visible_postcondition()
                        == super::super::OutcomeProof::ExistingPostconditionConfirmed)
                && self.live_context_token().as_ref() == Some(&token);
        }
        self.confirm_writer_pair(&token, deadline, field, actual)
    }

    // The usual GtkIMContext callback can omit the final blank. Settle
    // this gesture against its complete paragraph before a later request
    // could inherit a layout switch for the previous one.
    pub(crate) async fn observe_writer_manual_result(&mut self) {
        let Some(field) = self.client_context.gtk_word_range.as_deref() else {
            return;
        };
        let Some(token) = self.context_bridge_token.as_ref().cloned() else {
            return;
        };
        if !self.is_writer_gtk_client()
            || !self.stock_pair_client()
            || !self.committed_tail.buffer.ends_with(' ')
            || !self
                .context_admission
                .as_ref()
                .is_some_and(|adapter| adapter.revalidate_bridge(&token))
        {
            return;
        }
        let Some(expected) = self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .filter(|p| {
                p.dispatched_epoch == self.committed_tail.epoch
                    && p.expected_suffix == self.committed_tail.buffer
                    && p.feedback.is_none()
                    && p.layout_sync_text.is_some()
                    && p.native_document.is_none()
            })
            .and_then(|p| p.expected_external_snapshot.as_ref())
            .filter(|s| at_end(s) && s.text.ends_with(&self.committed_tail.buffer))
        else {
            return;
        };
        let deadline = Instant::now() + OBSERVATION_BUDGET;
        let result = bounded(deadline, async {
            let start = writer_window(deadline).ok_or("writer_no_window")?;
            if !kde::native_window_continues(&field.desktop, &start) {
                return Err("writer_changed_window");
            }
            let (connection, identity) = bus::same_document_connection(start, field).await?;
            let actual = bus::writer_snapshot(&connection, &identity).await?;
            let end = writer_window(deadline).ok_or("writer_no_window")?;
            if !identity.continues_from(field)
                || &actual != expected
                || !kde::native_window_continues(&identity.desktop, &end)
            {
                return Err("writer_result_mismatch");
            }
            Ok(actual)
        })
        .await;
        if crate::trace::enabled() {
            crate::trace::record(format!(
                r#"{{"kind":"ibus_native_document","stage":"writer_result","status":"{}"}}"#,
                result.as_ref().err().copied().unwrap_or("exact")
            ));
        }
        if let Ok(actual) = result {
            self.publish_writer_observation(&token, deadline, actual);
            if self.client_context.surrounding_text_snapshot.is_some() {
                self.observe_visible_postcondition();
            }
        }
    }

    pub(crate) fn writer_pair_echo_matches(
        &self,
        ibus: &SurroundingTextSnapshot,
        full: &SurroundingTextSnapshot,
    ) -> bool {
        same_completed_line(ibus, full, &self.committed_tail.buffer)
    }

    fn confirmed_writer_origin(&self) -> Option<Box<DocumentReturn>> {
        let state = self.shared.lock().ok()?;
        let record = state.pending_auto_undo.as_ref()?;
        if record.boundary_forward_action.is_none()
            || record.visible_tail != self.committed_tail.buffer
        {
            return None;
        }
        let origin = record
            .kde_repeat
            .as_ref()?
            .document_origin_at_current_revision(self)?;
        (origin.client == ReturnClient::Writer && origin.range_only)
            .then(|| Box::new(origin.clone()))
    }

    fn confirm_writer_pair(
        &mut self,
        token: &AdmissionToken,
        deadline: Instant,
        field: super::NativeFieldIdentity,
        actual: SurroundingTextSnapshot,
    ) -> bool {
        if Instant::now() >= deadline
            || !self.stock_pair_client()
            || self.context_token.as_ref() != Some(token)
            || !self
                .context_admission
                .as_ref()
                .is_some_and(|adapter| adapter.revalidate_bridge(token))
            || self.client_context.writer_pair_view.is_some()
            || !self.writer_pair_needs_separator()
            || actual.pair_neighbors(&self.committed_tail.buffer).is_none()
        {
            return false;
        }
        if self.committed_tail.pending_visible_postcondition.is_none() {
            // A full IBus echo has already settled the previous dispatch.
            // Revalidate its recorded absolute origin. Republishing the same
            // snapshot would invalidate its observation revision.
            let Some(pin) = self.confirmed_writer_origin() else {
                return false;
            };
            if pin.field != field
                || &pin.token != token
                || !at_end(&actual)
                || self.client_context.surrounding_text_snapshot.as_ref() != Some(&actual)
            {
                return false;
            }
            self.client_context.writer_pair_view = Some(pin);
            return true;
        }
        if !self
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|s| same_completed_line(s, &actual, &self.committed_tail.buffer))
            || !self
                .committed_tail
                .pending_visible_postcondition
                .as_ref()
                .is_some_and(|p| {
                    p.dispatched_epoch == self.committed_tail.epoch
                        && p.expected_suffix == self.committed_tail.buffer
                        && p.expected_external_snapshot.as_ref() == Some(&actual)
                        && p.native_document.is_none()
                        && p.kde_correction_return.as_ref().is_none_or(|r| {
                            r.kde_repeat
                                .as_ref()
                                .and_then(|receipt| {
                                    receipt.document_origin_at_current_revision(self)
                                })
                                .is_some_and(|previous| {
                                    previous.client == ReturnClient::Writer
                                        && previous.field == field
                                })
                        })
                })
        {
            if crate::trace::enabled() {
                let pending = self.committed_tail.pending_visible_postcondition.as_ref();
                crate::trace::record(serde_json::json!({"kind":"ibus_native_document","stage":"writer_separator","status":"pair_not_bound",
                    "owner":self.stock_pair_client(),"same_token":self.live_context_token().as_ref()==Some(token),
                    "pending":pending.is_some(),"same_tail":pending.is_some_and(|p|p.expected_suffix==self.committed_tail.buffer),
                    "snapshot":pending.is_some_and(|p|p.expected_external_snapshot.is_some()),
                    "exact":pending.is_some_and(|p|p.expected_external_snapshot.as_ref()==Some(&actual)),
                    "repeat":pending.is_some_and(|p|p.kde_correction_return.is_some())}).to_string());
            }
            return false;
        }
        let pin = DocumentReturn {
            token: token.clone(),
            layout: self.layout_gesture.layout_generation,
            field,
            client: ReturnClient::Writer,
            range_only: true,
        };
        self.client_context.writer_pair_view = Some(Box::new(pin));
        self.publish_writer_observation(token, deadline, actual.clone());
        self.client_context.surrounding_text_snapshot.as_ref() == Some(&actual)
            && self.observe_visible_postcondition()
                == super::super::OutcomeProof::ExistingPostconditionConfirmed
            && self.live_context_token().as_ref() == Some(token)
    }

    fn writer_pair_needs_separator(&self) -> bool {
        if self
            .committed_tail
            .pending_visible_postcondition
            .as_ref()
            .and_then(|p| p.kde_correction_return.as_ref())
            .is_some_and(|r| r.boundary_forward_action.is_some())
        {
            return true;
        }
        self.shared.lock().map_or(true, |s| {
            s.pending_auto_undo.as_ref().is_some_and(|r| {
                r.boundary_forward_action.is_some() && r.visible_tail == self.committed_tail.buffer
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_separator_cannot_stand_in_for_the_two_word_deletion_point() {
        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
        let (mut e, _binding) = super::super::tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        e.client_context.native_document_binding = None;
        e.committed_tail.buffer = format!("они {}", forward.to_text());
        assert!(!e.writer_pair_needs_separator());
        e.remember_pending_ime_boundary_undo(forward);
        assert!(e.writer_pair_needs_separator());
        e.clear_pending_ime_auto_undo("test");
        assert!(!e.writer_pair_needs_separator());
    }

    #[test]
    fn writer_separator_does_not_authorize_an_ordinary_relative_word_edit() {
        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        let (mut e, _binding) = super::super::tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        e.client_context.native_document_binding = None;
        e.set_client_capabilities(41);
        e.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:soffice".into());
        e.committed_tail.buffer = "слово ".into();
        e.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "до слово".into(),
            8,
            8,
        )));
        let token = e.live_context_token().unwrap();
        let mut bridge = e.begin_context_bridge_output(Some(&token));
        assert!(!bridge.writer_pair_needs_separator());
        bridge.publish_writer_observation(
            &token,
            Instant::now() + OBSERVATION_BUDGET,
            SurroundingTextSnapshot::new("до слово ".into(), 9, 9),
        );
        assert!(!bridge.exact_gtk_manual_receipt());
        bridge.complete();
    }

    #[test]
    fn writer_separator_second_gesture_cannot_settle_an_unbound_manual_result() {
        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        // Only this test process. No real X server, session or accessibility bus.
        std::env::set_var("XDG_SESSION_TYPE", "x11");
        std::env::set_var("XRDP_SESSION", "test");
        std::env::remove_var("DISPLAY");
        std::env::remove_var("DBUS_SESSION_BUS_ADDRESS");
        let (mut e, _binding) = super::super::tests::observed_native_engine_with_completeness(
            crate::context_admission::WordCompleteness::KnownStart,
        );
        e.client_context.native_document_binding = None;
        e.set_client_capabilities(41);
        e.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:soffice".into());
        e.config.trigger = "double-lshift".into();
        e.committed_tail.buffer = "ghjdthrf ".into();
        let short = SurroundingTextSnapshot::new("ghjdthrf".into(), 8, 8);
        let full = SurroundingTextSnapshot::new("ghjdthrf ".into(), 9, 9);
        e.arm_exact_visible_postcondition_from_surrounding_dispatch(
            Instant::now(),
            None,
            Some("ghjdthrf ".into()),
            full.clone(),
        );
        // Model the state after the first request exhausted its observation budget.
        // A short GTK echo still leaves the manual layout transition pending.
        e.observe_external_surrounding_text(Some(short.clone()));
        e.observe_visible_postcondition();
        assert!(e.committed_tail.pending_visible_postcondition.is_some());
        assert!(e.client_context.gtk_word_range.is_none());
        assert!(missing_separator(&short, &e.committed_tail.buffer));
        let token = e.live_context_token().unwrap();
        let mut bridge = e.begin_context_bridge_output(Some(&token));
        let revision = bridge.client_context.surrounding_observation_revision;
        let layout = bridge.layout_gesture.layout_generation;
        assert!(
            !zbus::block_on(bridge.observe_writer_separator()),
            "do not reborrow an unrelated paragraph"
        );
        assert_eq!(
            bridge.client_context.surrounding_observation_revision,
            revision
        );
        assert_eq!(bridge.layout_gesture.layout_generation, layout);
        assert_eq!(bridge.client_context.surrounding_text_snapshot, Some(short));
        assert!(bridge
            .committed_tail
            .pending_visible_postcondition
            .is_some());
        bridge.complete();
        drop(bridge);
        e.observe_external_surrounding_text(Some(full));
        assert_eq!(
            e.observe_visible_postcondition(),
            super::super::super::OutcomeProof::ExistingPostconditionConfirmed
        );
        assert!(e.committed_tail.pending_visible_postcondition.is_none());
    }

    #[test]
    fn writer_separator_full_echo_reacquires_only_the_same_paragraph() {
        use crate::engine::PendingSystemOutcomeFeedback;
        use lay::text_edit::{plan_recorded_boundary_inverse, VisibleTailSource};
        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
        let inverse = plan_recorded_boundary_inverse(&forward).unwrap();
        for case in [
            "other_paragraph",
            "selection",
            "other_line",
            "stale",
            "pending_input",
            "same",
        ] {
            let (mut e, binding) = super::super::tests::observed_native_engine_with_component(
                crate::context_admission::WordCompleteness::KnownStart,
                "lay-ime-ru",
            );
            e.client_context.native_document_binding = None;
            e.set_client_capabilities(41);
            e.client_context.focus_receipt = Some("/a\u{1f}gtk3-im:soffice".into());
            let before = format!("они {}", inverse.from_text());
            let after = format!("они {}", inverse.to_text());
            let end = after.chars().count() as u32;
            e.committed_tail.buffer = before.clone();
            e.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                before, end, end,
            )));
            e.remember_pending_ime_boundary_undo(forward.clone());
            let record = e.shared.lock().unwrap().pending_auto_undo.take().unwrap();
            e.committed_tail.buffer = after.clone();
            assert!(e.publish_tail_handoff());
            let expected = SurroundingTextSnapshot::new(after, end, end);
            e.arm_exact_visible_postcondition_from_surrounding_dispatch(
                Instant::now(),
                Some(PendingSystemOutcomeFeedback::from_winner(
                    VisibleTailSource::ImeCommittedTail,
                    &inverse,
                )),
                None,
                expected.clone(),
            );
            e.stage_kde_return_with_origin(record, |engine, _| {
                Some(Box::new(DocumentReturn {
                    token: engine.live_context_token()?,
                    layout: engine.layout_gesture.layout_generation,
                    field: binding.identity.clone(),
                    client: ReturnClient::Writer,
                    range_only: true,
                }))
            });
            e.observe_external_surrounding_text(Some(expected.clone()));
            e.observe_visible_postcondition();
            assert!(e.stock_boundary_inverse_is_current(), "{case}");
            let token = e.live_context_token().unwrap();
            let mut field = binding.identity;
            let mut actual = expected.clone();
            match case {
                "other_paragraph" => field.field = "/adjacent".try_into().unwrap(),
                "selection" => actual.anchor_pos -= 1,
                "other_line" => actual.text = actual.text.replacen("они", "она", 1),
                "stale" => e.client_context.focus_serial += 1,
                "pending_input" => e
                    .context_admission
                    .as_ref()
                    .unwrap()
                    .test_queue_word_input(),
                _ => {}
            }
            {
                let view = e.manual_pair_view();
                assert_eq!(
                    view.engine.confirm_writer_pair(
                        &token,
                        Instant::now() + OBSERVATION_BUDGET,
                        field,
                        actual
                    ),
                    case == "same",
                    "{case}"
                );
                assert_eq!(
                    view.engine.client_context.writer_pair_view.is_some(),
                    case == "same"
                );
                assert_eq!(
                    view.engine
                        .client_context
                        .surrounding_text_snapshot
                        .as_ref(),
                    Some(&expected)
                );
            }
            assert!(e.client_context.writer_pair_view.is_none());
        }
    }

    #[test]
    fn writer_separator_range_requires_a_live_exact_dispatch_and_expires_on_exit() {
        use crate::engine::PendingSystemOutcomeFeedback;
        use lay::text_edit::VisibleTailSource;

        if !crate::space_boundary_pair_tests::isolated_case(std::thread::current().name().unwrap())
        {
            return;
        }
        let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
        for case in [
            "first",
            "prefix",
            "expired",
            "stale",
            "wrong_line",
            "selected",
            "no_dispatch",
            "different_epoch",
            "pending_input",
            "wrong_client",
        ] {
            let (mut e, binding) = super::super::tests::observed_native_engine_with_completeness(
                crate::context_admission::WordCompleteness::KnownStart,
            );
            e.client_context.native_document_binding = None;
            e.set_client_capabilities(41);
            e.committed_tail.buffer = forward.to_text().into();
            let prefix = if case == "first" { "" } else { "они " };
            let text = format!("{prefix}{}", e.committed_tail.buffer);
            let end = text.chars().count() as u32;
            let mut observed = SurroundingTextSnapshot::new(text.clone(), end, end);
            let ibus = SurroundingTextSnapshot::new(
                text.strip_suffix(' ').unwrap().to_string(),
                end - 1,
                end - 1,
            );
            e.observe_external_surrounding_text(Some(ibus.clone()));
            assert!(e.publish_tail_handoff());
            let token = e.live_context_token().unwrap();
            e.arm_exact_visible_postcondition_from_surrounding_dispatch(
                Instant::now(),
                Some(PendingSystemOutcomeFeedback::from_winner(
                    VisibleTailSource::ImeCommittedTail,
                    &forward,
                )),
                None,
                observed.clone(),
            );
            e.remember_pending_ime_boundary_undo(forward.clone());
            let mut deadline = Instant::now() + OBSERVATION_BUDGET;
            match case {
                "expired" => deadline = Instant::now(),
                "stale" => e.committed_tail.buffer.push('x'),
                "wrong_line" => observed.text = observed.text.replacen("они", "она", 1),
                "selected" => observed = SurroundingTextSnapshot::new(text, end, end - 1),
                "no_dispatch" => e.committed_tail.pending_visible_postcondition = None,
                "different_epoch" => e.committed_tail.epoch += 1,
                "pending_input" => e
                    .context_admission
                    .as_ref()
                    .unwrap()
                    .test_queue_word_input(),
                "wrong_client" => e.config.layout_backend = "gnome".into(),
                _ => {}
            }
            let valid = matches!(case, "first" | "prefix");
            {
                let view = e.manual_pair_view();
                assert_eq!(
                    view.engine.confirm_writer_pair(
                        &token,
                        deadline,
                        binding.identity,
                        observed.clone()
                    ),
                    valid,
                    "{case}"
                );
                if valid {
                    assert!(view
                        .engine
                        .client_context
                        .writer_pair_view
                        .as_ref()
                        .is_some_and(|pin| pin.client == ReturnClient::Writer && pin.range_only));
                    assert_eq!(
                        view.engine.client_context.surrounding_text_snapshot,
                        Some(observed)
                    );
                } else {
                    assert_eq!(
                        view.engine.client_context.surrounding_text_snapshot,
                        Some(ibus.clone()),
                        "{case}"
                    );
                }
            }
            assert!(e.client_context.writer_pair_view.is_none());
            assert_eq!(
                e.client_context.surrounding_text_snapshot,
                if valid { None } else { Some(ibus) },
                "{case}"
            );
        }
    }

    #[test]
    fn writer_separator_pending_input_keeps_the_old_snapshot_and_revision() {
        use crate::context_admission::WordCompleteness;
        let name = "window_interaction::native_document::writer::tests::writer_separator_pending_input_keeps_the_old_snapshot_and_revision";
        if !crate::space_boundary_pair_tests::isolated_case(name) {
            return;
        }
        for pending in [false, true] {
            let (mut engine, _binding) =
                super::super::tests::observed_native_engine_with_completeness(
                    WordCompleteness::KnownStart,
                );
            engine.client_context.native_document_binding = None;
            let token = engine.live_context_token().unwrap();
            let previous = engine.client_context.surrounding_text_snapshot.clone();
            let before = engine.client_context.surrounding_observation_revision;
            let adapter = engine.context_admission.as_ref().unwrap();
            assert!(adapter.revalidate_bridge(&token));
            if pending {
                adapter.test_queue_word_input();
                assert!(adapter.revalidate(&token));
                assert!(!adapter.revalidate_bridge(&token));
            }
            let actual = SurroundingTextSnapshot::new("пров ".into(), 5, 5);
            engine.publish_writer_observation(
                &token,
                Instant::now() + OBSERVATION_BUDGET,
                actual.clone(),
            );
            assert_eq!(
                engine.client_context.surrounding_text_snapshot,
                if pending { previous } else { Some(actual) }
            );
            assert_eq!(
                before == engine.client_context.surrounding_observation_revision,
                pending
            );
            assert!(!engine.client_context.surrounding_text_callback_observed);
        }
    }

    #[test]
    fn writer_separator_needs_the_entire_same_line_and_two_unselected_ends() {
        let mapping = "a-b r-xp 0 00:01 4 /usr/lib/libreoffice/program/libvclplug_gtk3lo.so\n";
        assert!(gtk3_backend(mapping.as_bytes()));
        for bad in [
            mapping.replace("gtk3", "kf6"),
            mapping.replace("r-xp", "r--p"),
            mapping.replace(".so", ".so (deleted)"),
            mapping.trim_end().into(),
        ] {
            assert!(!gtk3_backend(bad.as_bytes()));
        }
        let end = |text: &str| {
            let n = text.chars().count() as u32;
            SurroundingTextSnapshot::new(text.into(), n, n)
        };
        for (prefix, token) in [("", "проверка"), ("привет ", "проверка"), ("😀 ", "reply")]
        {
            let ibus = end(&format!("{prefix}{token}"));
            let owned = format!("{token} ");
            let exact = end(&format!("{prefix}{owned}"));
            assert!(same_completed_line(&ibus, &exact, &owned));
            let complete = format!("{prefix}{owned}");
            assert!(complete_owned_paragraph(&exact, &complete));
            assert_eq!(complete_owned_paragraph(&exact, &owned), prefix.is_empty());
            assert!(!complete_owned_paragraph(&ibus, &complete));
            for other in [
                &ibus,
                &end(""),
                &end(&format!("x{prefix}{owned}")),
                &end(&format!("{prefix}{owned} ")),
                &end(&format!("{prefix}{token}\u{a0}")),
            ] {
                assert!(!same_completed_line(&ibus, other, &owned));
            }
            assert!(!same_completed_line(&ibus, &exact, "unrelated "));
            assert!(!same_completed_line(&ibus, &exact, token));
            let mut selected = exact.clone();
            selected.anchor_pos -= 1;
            assert!(!same_completed_line(&ibus, &selected, &owned));
            assert!(!complete_owned_paragraph(&selected, &complete));
            selected.cursor_pos -= 1;
            assert!(!same_completed_line(&ibus, &selected, &owned));
            assert!(!complete_owned_paragraph(&selected, &complete));
            let mut moved = ibus.clone();
            moved.cursor_pos -= 1;
            assert!(!same_completed_line(&moved, &exact, &owned));
        }
    }
}
