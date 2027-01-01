use super::super::{
    desktop, native_document, NativeFieldIdentity, SurroundingTextSnapshot as Snapshot,
    WindowInteraction,
};
use super::*;
use crate::context_admission::AdmissionToken;
use crate::output::EngineOutput;
use lay::desktop::LayoutBackend;
use lay::text_edit::{
    authorize_backend_edit, plan_voice_insertion, AuthorizedEdit, TextEditBackend,
};

pub(super) struct Target {
    token: AdmissionToken,
    controls: u64,
    focus: (u64, u64),
    field: NativeFieldIdentity,
    before: Snapshot,
    watch: Option<native_document::VoiceWatch>,
    observed: [u32; 3],
    engine_rect: Option<[i32; 4]>,
    pub(super) history: History,
    pub(super) rect: [i32; 4],
    pub(super) clearance: [i32; 3],
}

impl Target {
    pub(super) fn uninterrupted(&self) -> bool {
        self.watch
            .as_ref()
            .is_some_and(|w| w.counts() == self.observed)
    }
    fn same_recipient(&self, original: &Self) -> bool {
        self.token.follows_voice_controls(
            &original.token,
            self.controls.wrapping_sub(original.controls),
        ) && self.focus == original.focus
            && self.field == original.field
    }
}

fn admit(engine: &LayIbusEngine, token: &AdmissionToken) -> Result<Option<[i32; 4]>> {
    let c = &engine.client_context;
    if engine.config.active_layout_backend() != LayoutBackend::Gnome
        || !engine.context_admission_required
        || engine.atomic.active
        || engine.atomic.speculation
        || !engine.content_allows_text_assistance()
        || engine.has_proven_terminal_input()
        || !matches!(c.content_purpose, 0 | 1 | 6 | 7)
    {
        return Err(trace_failure("purpose-or-route"));
    }
    // A native GTK entry can receive focus without a ContentType
    // notification for ordinary text. No missing or default value alone
    // authorizes a read: require the actual editable role and live privacy
    // states from this client too. Reject every conflicting IBus fact.
    let content = engine
        .context_admission
        .as_ref()
        .and_then(|a| a.admitted_content_type(token));
    if !c.surrounding_text_supported
        || content.is_some_and(|v| v != (c.content_purpose, c.content_hints))
        || (content.is_none() && (c.content_purpose, c.content_hints) != (0, 0))
    {
        return Err(trace_failure("unverified-content-type"));
    }
    if c.surrounding_text_snapshot
        .as_ref()
        .is_some_and(|s| s.cursor_pos != s.anchor_pos)
    {
        return Err("selection");
    }
    if !engine.manual_layout_state_settled()
        || engine.layout_gesture.pending_manual_toggle
        || engine.layout_gesture.pending_manual_refresh_at.is_some()
        || !engine.composition.buffer.is_empty()
        || engine.composition.preedit_visible
        || !engine.composition.preedit_suffix.is_empty()
    {
        return Err("composition");
    }
    Ok(engine.current_cursor_rect())
}

fn focus(engine: &LayIbusEngine) -> (u64, u64) {
    (
        engine.client_context.focus_serial,
        engine.client_context.runtime_owner_lease_identity,
    )
}

fn inserted(before: &Snapshot, text: &str) -> Option<Snapshot> {
    let n = before.cursor_pos as usize;
    if before.cursor_pos != before.anchor_pos
        || n > before.text.chars().count()
        || before.text.chars().count() + text.chars().count() > 4096
    {
        return None;
    }
    let pos = before.cursor_pos.checked_add(text.chars().count() as u32)?;
    let mut result = before.text.clone();
    let byte = result
        .char_indices()
        .nth(n)
        .map_or(result.len(), |(i, _)| i);
    result.insert_str(byte, text);
    Some(Snapshot::new(result, pos, pos))
}

fn checked_phrase(text: &str, continuation: bool) -> Result<AuthorizedEdit> {
    let text = text.trim_matches(' ');
    let phrase = if continuation && text.starts_with(char::is_alphanumeric) {
        format!(" {text}")
    } else {
        text.to_owned()
    };
    let action = plan_voice_insertion(&phrase).ok_or("recognition-failed")?;
    let edit = authorize_backend_edit(TextEditBackend::Ime, action)
        .into_authorized()
        .ok_or("recognition-failed")?;
    let plan = edit.action().plan().ok_or("recognition-failed")?;
    if plan.insert != phrase || (plan.move_left, plan.backspaces, plan.move_right) != (0, 0, 0) {
        return Err("recognition-failed");
    }
    Ok(edit)
}

impl Host {
    async fn token(&self) -> Result<AdmissionToken> {
        self.bridge
            .bridge_admission_token()
            .await
            .map_err(|_| trace_failure("bridge-fence"))?
            .ok_or(NO_FIELD)
    }

    pub(super) async fn capture(&self, history: History) -> Result<Target> {
        self.read(history, true).await
    }

    async fn read(&self, history: History, subscribe: bool) -> Result<Target> {
        self.confirm_session(subscribe).await?;
        let started_at = self.lock().controls;
        let mut token = self.token().await?;
        let path = token.owner_path();
        if self.bridge.active_path().as_deref() != Some(path) {
            return Err(LOST);
        }
        let iface = self
            .bridge
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(path)
            .await
            .map_err(|_| NO_FIELD)?;
        let mut pending = None;
        let (engine_rect, owner, controls) = loop {
            let engine = iface.get().await;
            let controls = self.lock().controls;
            let current = engine.live_context_token().ok_or(LOST)?;
            if let Some((ref previous, count, owner)) = pending {
                if focus(&engine) != owner
                    || !current.follows_voice_controls(previous, controls.wrapping_sub(count))
                    || current != token
                {
                    return Err(trace_failure("changed-during-control"));
                }
            } else if current != token
                && !current.follows_voice_controls(&token, controls.wrapping_sub(started_at))
            {
                return Err(trace_failure("changed-recipient"));
            }
            if self.bridge.bridge_token_is_live(&engine, Some(&current)) {
                token = current;
                break (admit(&engine, &token)?, focus(&engine), controls);
            }
            // Ingress can observe Control_L between the fence reply and this
            // read. Release the engine for the callback, then fence once more.
            // A pending key alone never grants access. Keep the original
            // activation, focus, history and exact count of Ctrl retirements.
            if pending.is_some() || self.lock().history != history {
                return Err(trace_failure("unsettled-recipient"));
            }
            pending = Some((current, controls, focus(&engine)));
            drop(engine);
            token = self.token().await?;
        };
        let deadline = Instant::now() + Duration::from_millis(120);
        let window = desktop::focused_window_until(LayoutBackend::Gnome, deadline)
            .await
            .ok_or_else(|| trace_failure("focused-window"))?;
        let native_document::VoiceEntry {
            identity: field,
            snapshot: before,
            local_rect,
            clearance,
            watch,
        } = native_document::voice_entry(window.clone(), subscribe)
            .await
            .map_err(|reason| {
                trace_failure(reason);
                NO_FIELD
            })?;
        // Confirm native Wayland even if IBus supplies a cursor. Window-
        // relative AT-SPI positions on XWayland have different semantics.
        let rect = self.caret(local_rect.ok_or("no-caret")?).await?;
        if engine_rect.is_some_and(|r| r[..2] != rect[..2]) {
            return Err("no-caret");
        }
        self.surface(rect).await?;
        if desktop::focused_window_until(LayoutBackend::Gnome, deadline)
            .await
            .as_ref()
            != Some(&window)
            || before.anchor_pos != before.cursor_pos
            || before.cursor_pos as usize > before.text.chars().count()
        {
            trace_failure("window-or-selection");
            return Err(LOST);
        }
        let engine = iface.get().await;
        let mut target = Target {
            controls,
            token,
            focus: owner,
            field,
            before,
            engine_rect,
            watch,
            observed: [0; 3],
            history,
            rect,
            clearance,
        };
        self.check(&mut target, &engine)?;
        Ok(target)
    }

    fn check(&self, target: &mut Target, engine: &LayIbusEngine) -> Result<()> {
        // A stop gesture can retire a word while AT-SPI is replying. Compare
        // the exact callbacks under the engine lock, then require a live,
        // quiescent bridge and all the original non-word observations.
        let controls = self.lock().controls;
        if controls != target.controls {
            let current = engine.live_context_token().ok_or(LOST)?;
            if !current
                .follows_voice_controls(&target.token, controls.wrapping_sub(target.controls))
            {
                return Err(LOST);
            }
            target.token = current;
            target.controls = controls;
        }
        let failure = if self.bridge.active_path().as_deref() != Some(target.token.owner_path()) {
            "bridge-path"
        } else if !self
            .bridge
            .bridge_token_is_live(engine, Some(&target.token))
        {
            "bridge-token"
        } else if focus(engine) != target.focus {
            "focus-history"
        } else if self.lock().history != target.history {
            "input-history"
        } else if admit(engine, &target.token)? != target.engine_rect {
            "caret-history"
        } else if target
            .watch
            .as_ref()
            .is_some_and(|w| w.counts() != target.observed)
        {
            "field-event"
        } else if engine
            .client_context
            .surrounding_text_snapshot
            .as_ref()
            .is_some_and(|s| s != &target.before)
        {
            "document-mismatch"
        } else {
            return Ok(());
        };
        trace_failure(failure);
        Err(LOST)
    }

    pub(super) async fn verify(&self, original: &mut Target) -> Result<()> {
        let actual = self.read(original.history, false).await?;
        original
            .watch
            .as_ref()
            .ok_or(LOST)?
            .fence(&original.field)
            .await
            .map_err(trace_failure)?;
        if !original.uninterrupted() {
            trace_failure("native-change");
            return Err(LOST);
        }
        let failure = if !actual.same_recipient(original) {
            "changed-recipient"
        } else if actual.before != original.before {
            "changed-document"
        } else if actual.rect != original.rect || actual.clearance != original.clearance {
            "changed-caret"
        } else {
            // The new lease is live and everything outside the retired word
            // was re-proved, including the uninterrupted native event stream.
            original.token = actual.token;
            original.controls = actual.controls;
            return Ok(());
        };
        trace_failure(failure);
        Err(LOST)
    }

    pub(super) async fn deliver(
        &self,
        serial: u64,
        original: &mut Target,
        text: &str,
        continuation: bool,
        language: &str,
    ) -> Result<()> {
        let edit = checked_phrase(text, continuation)?;
        let next =
            inserted(&original.before, &edit.action().plan().ok_or(LOST)?.insert).ok_or(LOST)?;
        bounded(300, self.verify(original)).await?;
        let iface = self
            .bridge
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(original.token.owner_path())
            .await
            .map_err(|_| LOST)?;
        {
            // Profile I/O can overlap a native selection or a focus change.
            // Keep it outside the engine lock and recheck the recipient last.
            let cfg = preferences();
            if !cfg.voice_enabled || cfg.voice_language != language {
                return Err(CANCEL);
            }
            let mut engine = iface.get_mut().await;
            if !self.lock().live(serial) {
                return Err(CANCEL);
            }
            self.check(original, &engine)?;
            let mut output = EngineOutput::legacy(iface.signal_emitter());
            let mut engine = engine.begin_context_bridge_output(Some(&original.token));
            WindowInteraction::execute_voice_insertion(&mut engine, edit, &mut output).await?;
            engine.complete();
        }
        // A successful dispatch is not a receipt. Do not retry the edit, and
        // never bind the successor to an arbitrary newly focused object.
        let mut result = bounded(600, async {
            loop {
                async_io::Timer::after(Duration::from_millis(18)).await;
                let history = self.lock().history;
                if !self.lock().live(serial)
                    || history.revoked != original.history.revoked
                    || history.document.wrapping_sub(original.history.document) > 1
                    || history.caret.wrapping_sub(original.history.caret) > 1
                {
                    return Err(LOST);
                }
                let watch = original.watch.as_ref().ok_or(LOST)?;
                let [text, caret, invalid] = watch.counts();
                let [old_text, old_caret, old_invalid] = original.observed;
                if invalid != old_invalid
                    || text.wrapping_sub(old_text) > 1
                    || caret.wrapping_sub(old_caret) > 1
                {
                    return Err(trace_failure("ambiguous-postcondition"));
                }
                if text == old_text || caret == old_caret {
                    continue;
                }
                let mut actual = self.read(history, false).await?;
                watch.fence(&original.field).await.map_err(trace_failure)?;
                actual.observed = [text, caret, invalid];
                if watch.counts() != actual.observed {
                    return Err(LOST);
                }
                if !actual.same_recipient(original) || actual.before != next {
                    return Err(LOST);
                }
                return Ok(actual);
            }
        })
        .await
        .map_err(|_| "insert-unconfirmed")?;
        result.watch = original.watch.take();
        {
            let mut ctl = self.lock();
            ctl.rect = result.rect;
            ctl.clearance = result.clearance;
        }
        *original = result;
        self.publish().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voice_successor_uses_character_offsets_and_preserves_both_sides() {
        let middle = Snapshot::new("до 🙂 после".into(), 4, 4);
        let after = inserted(&middle, " текст").unwrap();
        assert_eq!(after, Snapshot::new("до 🙂 текст после".into(), 10, 10));
        assert_eq!(
            inserted(&Snapshot::new(String::new(), 0, 0), "і").unwrap(),
            Snapshot::new("і".into(), 1, 1)
        );
        for (c, a) in [(0, 1), (1, 0), (2, 2)] {
            assert!(inserted(&Snapshot::new("x".into(), c, a), "я").is_none());
        }
        assert!(inserted(&Snapshot::new("x".repeat(4096), 0, 0), "я").is_none());
    }
    #[test]
    fn voice_only_authorizes_plain_single_line_insertions() {
        for text in [
            "",
            "  ",
            "\n",
            "Ctrl\tA",
            "x\0",
            "Слово\u{2029}хвост",
            "привет\r\n",
        ] {
            assert!(checked_phrase(text, false).is_err());
        }
        for (input, more, expected) in [
            ("Слово", false, "Слово"),
            ("ещё", true, " ещё"),
            (",", true, ","),
        ] {
            let edit = checked_phrase(input, more).unwrap();
            let plan = edit.action().plan().unwrap();
            assert_eq!(plan.insert, expected);
            assert_eq!(
                (plan.backspaces, plan.move_left, plan.move_right),
                (0, 0, 0)
            );
        }
    }
}
