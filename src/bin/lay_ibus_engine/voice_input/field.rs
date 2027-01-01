use super::super::{
    desktop, native_document, NativeFieldIdentity, SurroundingTextSnapshot as Snapshot,
    WindowInteraction,
};
use super::*;
use crate::context_admission::AdmissionToken;
use crate::engine::IBUS_INPUT_PURPOSE_TERMINAL;
use crate::output::EngineOutput;
use crate::preedit::publish_voice_preedit;
use lay::desktop::LayoutBackend;
use lay::text_edit::{
    authorize_backend_edit, plan_voice_insertion, AuthorizedEdit, TextEditBackend,
};

const MAX_VOICE_FIELD_CHARS: usize = 4096;
const FIELD_TOO_LONG: &str = "field-too-long";

pub(super) struct Preview {
    serial: u64,
    token: AdmissionToken,
    focus: (u64, u64),
}

impl Preview {
    fn owns_render(&self, engine: &LayIbusEngine) -> bool {
        self.focus == focus(engine)
            && !engine.composition.preedit_visible
            && engine
                .context_token
                .as_ref()
                .is_some_and(|token| token.shares_input_activation(&self.token))
            && engine
                .shared
                .lock()
                .expect("ime state")
                .active_path
                .as_deref()
                == Some(self.token.owner_path())
    }
}

impl LayIbusEngine {
    pub(crate) async fn clear_voice_preview_on_key(&self, output: &mut EngineOutput<'_, '_>) {
        let _ = self.clear_voice_preview(None, output).await;
    }

    async fn clear_voice_preview(
        &self,
        serial: Option<u64>,
        output: &mut EngineOutput<'_, '_>,
    ) -> Result<()> {
        // The engine write guard serializes this with the next publication.
        // A retired activation relies on IBus clear-on-blur, never on a late
        // clear sent to its successor.
        let mut preview = None;
        self.voice_history(|ctl| {
            preview = ctl.preview.take_if(|shown| {
                shown.token.owner_path() == self.path
                    && serial.is_none_or(|serial| serial == shown.serial)
            });
        });
        if preview.is_some_and(|shown| shown.owns_render(self)) {
            publish_voice_preedit(output, String::new())
                .await
                .map_err(|_| SURFACE)?;
        }
        Ok(())
    }
}

pub(super) fn valid_draft_text(text: &str) -> bool {
    text.chars().count() <= 256
        && !text.chars().any(|ch| {
            ch.is_control()
                || matches!(
                    ch,
                    '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
                )
        })
}

fn draft_allowed(ctl: &Control, serial: u64, history: History) -> Result<bool> {
    if !ctl.live(serial) || ctl.history != history {
        return Err(LOST);
    }
    Ok(ctl.phase == Phase::Recording)
}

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

pub(super) struct GestureRecipient {
    token: AdmissionToken,
    controls: u64,
    focus: (u64, u64),
    engine_rect: Option<[i32; 4]>,
    window: desktop::FocusedWindow,
    pub(super) history: History,
    witness: Option<native_document::VoiceWitness>,
}

impl GestureRecipient {
    fn check_same(&self, original: &Self) -> Result<()> {
        if self.focus != original.focus
            || self.window != original.window
            || !self.token.follows_voice_controls(
                &original.token,
                self.controls.wrapping_sub(original.controls),
            )
        {
            return Err(trace_failure("changed-recipient"));
        }
        if self.engine_rect != original.engine_rect {
            return Err(trace_failure("caret-history"));
        }
        if self.history != original.history {
            return Err(trace_failure("input-history"));
        }
        Ok(())
    }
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

fn admit_route(engine: &LayIbusEngine) -> Result<()> {
    let purpose = engine.client_context.content_purpose;
    if engine.config.active_layout_backend() != LayoutBackend::Gnome {
        return Err("unsupported-desktop");
    }
    if !engine.context_admission_required {
        return Err("unverified-route");
    }
    if engine.atomic.active || engine.atomic.speculation {
        return Err("unsupported-atomic-route");
    }
    if !engine.content_allows_text_assistance() {
        return Err("private-field");
    }
    if purpose == IBUS_INPUT_PURPOSE_TERMINAL || engine.has_proven_terminal_input() {
        return Err("unsupported-terminal");
    }
    if !matches!(purpose, 0 | 1 | 6 | 7) {
        return Err("unsupported-purpose");
    }
    Ok(())
}

fn admit(engine: &LayIbusEngine, token: &AdmissionToken) -> Result<Option<[i32; 4]>> {
    admit_route(engine).map_err(trace_failure)?;
    let c = &engine.client_context;
    if !c.surrounding_text_supported {
        return Err(trace_failure("surrounding-text-unavailable"));
    }
    // A native GTK entry can receive focus without a ContentType
    // notification for ordinary text. No missing or default value alone
    // authorizes a read: require the actual editable role and live privacy
    // states from this client too. Reject every conflicting IBus fact.
    let content = engine
        .context_admission
        .as_ref()
        .and_then(|a| a.admitted_content_type(token));
    if content.is_some_and(|v| v != (c.content_purpose, c.content_hints))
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

fn native_refusal(reason: &'static str) -> &'static str {
    trace_failure(reason);
    match reason {
        "unsupported-toolkit" => reason,
        "native_selection_present" => "selection",
        "native_document_size" => FIELD_TOO_LONG,
        "native_field_state" | "native_field_invisible" | "gtk_entry_role" => {
            "unverified-editable-field"
        }
        "native_private_or_terminal" => "private-or-terminal-field",
        "native-change" => LOST,
        _ => NO_FIELD,
    }
}

fn focus(engine: &LayIbusEngine) -> (u64, u64) {
    (
        engine.client_context.focus_serial,
        engine.client_context.runtime_owner_lease_identity,
    )
}

fn insertion_room(before: &Snapshot) -> Result<usize> {
    let field_chars = before.text.chars().count();
    if before.cursor_pos != before.anchor_pos || before.cursor_pos as usize > field_chars {
        return Err(LOST);
    }
    let room = MAX_VOICE_FIELD_CHARS.saturating_sub(field_chars);
    if room == 0 {
        return Err(FIELD_TOO_LONG);
    }
    Ok(room)
}

fn inserted(before: &Snapshot, text: &str) -> Result<Snapshot> {
    let text_chars = text.chars().count();
    if text_chars > insertion_room(before)? {
        return Err(FIELD_TOO_LONG);
    }
    let pos = before
        .cursor_pos
        .checked_add(text_chars as u32)
        .ok_or(LOST)?;
    let mut result = before.text.clone();
    let byte = result
        .char_indices()
        .nth(before.cursor_pos as usize)
        .map_or(result.len(), |(i, _)| i);
    result.insert_str(byte, text);
    Ok(Snapshot::new(result, pos, pos))
}

fn checked_phrase(text: &str) -> Result<AuthorizedEdit> {
    // The recognizer provides the exact spacing and punctuation for each fragment.
    let action = plan_voice_insertion(text).ok_or("recognition-failed")?;
    let edit = authorize_backend_edit(TextEditBackend::Ime, action)
        .into_authorized()
        .ok_or("recognition-failed")?;
    let plan = edit.action().plan().ok_or("recognition-failed")?;
    if plan.insert != text || (plan.move_left, plan.backspaces, plan.move_right) != (0, 0, 0) {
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
            .ok_or_else(|| trace_failure("unverified-route"))
    }

    pub(super) async fn gesture_recipient(&self, history: History) -> Result<GestureRecipient> {
        let registry = self.lock().registry.clone();
        let (mut recipient, _) = self.admit_recipient(history, true).await?;
        recipient.witness = Some(
            native_document::voice_witness(recipient.window.clone(), &registry)
                .await
                .map_err(native_refusal)?,
        );
        Ok(recipient)
    }

    pub(super) async fn capture(
        &self,
        history: History,
        original: Option<GestureRecipient>,
    ) -> Result<Target> {
        let target = self.read(history, true, original).await?;
        insertion_room(&target.before).map_err(trace_failure)?;
        Ok(target)
    }

    async fn admit_recipient(
        &self,
        history: History,
        confirm_compositor: bool,
    ) -> Result<(GestureRecipient, Instant)> {
        self.confirm_session(confirm_compositor).await?;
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
        if self.lock().history != history {
            return Err(trace_failure("input-history"));
        }
        Ok((
            GestureRecipient {
                token,
                controls,
                focus: owner,
                engine_rect,
                window,
                history,
                witness: None,
            },
            deadline,
        ))
    }

    async fn read(
        &self,
        history: History,
        subscribe: bool,
        mut original: Option<GestureRecipient>,
    ) -> Result<Target> {
        let registry = self.lock().registry.clone();
        let (mut current, deadline) = self.admit_recipient(history, subscribe).await?;
        let iface = self
            .bridge
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(current.token.owner_path())
            .await
            .map_err(|_| NO_FIELD)?;
        if let Some(original) = original.as_ref() {
            let engine = iface.get().await;
            self.advance_controls(&mut current.token, &mut current.controls, &engine)?;
            self.check_ibus(
                &current.token,
                current.focus,
                current.history,
                current.engine_rect,
                &engine,
            )?;
            current.check_same(original)?;
        }
        let witness = match original.as_mut() {
            Some(original) => Some(original.witness.take().ok_or(LOST)?),
            None => None,
        };
        let GestureRecipient {
            token,
            controls,
            focus: owner,
            engine_rect,
            window,
            history,
            witness: _,
        } = current;
        let native_document::VoiceEntry {
            identity: field,
            snapshot: before,
            local_rect,
            clearance,
            watch,
        } = native_document::voice_entry(window.clone(), subscribe, witness, &registry)
            .await
            .map_err(native_refusal)?;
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
        if original.as_ref().is_some_and(|original| {
            !target.token.follows_voice_controls(
                &original.token,
                target.controls.wrapping_sub(original.controls),
            )
        }) {
            return Err(trace_failure("changed-recipient"));
        }
        Ok(target)
    }

    fn advance_controls(
        &self,
        token: &mut AdmissionToken,
        recorded: &mut u64,
        engine: &LayIbusEngine,
    ) -> Result<()> {
        // A stop gesture can retire a word while AT-SPI is replying. Compare
        // the exact callbacks under the engine lock.
        let controls = self.lock().controls;
        if controls != *recorded {
            let current = engine.live_context_token().ok_or(LOST)?;
            if !current.follows_voice_controls(token, controls.wrapping_sub(*recorded)) {
                return Err(LOST);
            }
            *token = current;
            *recorded = controls;
        }
        Ok(())
    }

    fn check_ibus(
        &self,
        token: &AdmissionToken,
        owner: (u64, u64),
        history: History,
        engine_rect: Option<[i32; 4]>,
        engine: &LayIbusEngine,
    ) -> Result<()> {
        let failure = if self.bridge.active_path().as_deref() != Some(token.owner_path()) {
            "bridge-path"
        } else if !self.bridge.bridge_token_is_live(engine, Some(token)) {
            "bridge-token"
        } else if focus(engine) != owner {
            "focus-history"
        } else if self.lock().history != history {
            "input-history"
        } else if admit(engine, token)? != engine_rect {
            "caret-history"
        } else {
            return Ok(());
        };
        trace_failure(failure);
        Err(LOST)
    }

    fn check(&self, target: &mut Target, engine: &LayIbusEngine) -> Result<()> {
        self.advance_controls(&mut target.token, &mut target.controls, engine)?;
        self.check_ibus(
            &target.token,
            target.focus,
            target.history,
            target.engine_rect,
            engine,
        )?;
        let failure = if target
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
        let actual = self.read(original.history, false, None).await?;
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

    pub(super) async fn clear_draft(&self, serial: u64, target: &Target) -> Result<()> {
        if !self
            .lock()
            .preview
            .as_ref()
            .is_some_and(|p| p.serial == serial)
        {
            return Ok(());
        }
        let Ok(iface) = self
            .bridge
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(target.token.owner_path())
            .await
        else {
            self.lock().preview.take_if(|p| p.serial == serial);
            return Ok(());
        };
        let engine = iface.get_mut().await;
        let mut output = EngineOutput::legacy(iface.signal_emitter());
        engine.clear_voice_preview(Some(serial), &mut output).await
    }

    pub(super) async fn show_draft(
        &self,
        serial: u64,
        target: &mut Target,
        text: String,
        language: &str,
    ) -> Result<()> {
        if text.is_empty() {
            return self.clear_draft(serial, target).await;
        }
        if !draft_allowed(&self.lock(), serial, target.history)? {
            return Ok(());
        }
        if !valid_draft_text(&text) {
            return Err("recognition-failed");
        }
        bounded(300, self.verify(target)).await?;
        let cfg = preferences();
        if !cfg.voice_enabled || cfg.voice_language != language {
            return Err(CANCEL);
        }
        let iface = self
            .bridge
            .ibus_connection
            .object_server()
            .interface::<_, LayIbusEngine>(target.token.owner_path())
            .await
            .map_err(|_| LOST)?;
        let engine = iface.get_mut().await;
        self.check(target, &engine)?;
        {
            let mut ctl = self.lock();
            if !draft_allowed(&ctl, serial, target.history)? {
                return Ok(());
            }
            ctl.preview = Some(Preview {
                serial,
                token: target.token.clone(),
                focus: target.focus,
            });
        }
        let mut output = EngineOutput::legacy(iface.signal_emitter());
        publish_voice_preedit(&mut output, text)
            .await
            .map_err(|_| SURFACE)
    }

    pub(super) async fn deliver(
        &self,
        serial: u64,
        original: &mut Target,
        text: &str,
        _continuation: bool,
        language: &str,
    ) -> Result<()> {
        let edit = checked_phrase(text)?;
        let next = inserted(&original.before, &edit.action().plan().ok_or(LOST)?.insert)
            .map_err(trace_failure)?;
        self.clear_draft(serial, original).await?;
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
                let mut actual = self.read(history, false, None).await?;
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
    use crate::window_interaction::{
        IBUS_INPUT_HINT_HIDDEN_TEXT, IBUS_INPUT_HINT_PRIVATE, IBUS_INPUT_PURPOSE_PASSWORD,
        IBUS_INPUT_PURPOSE_PIN,
    };

    #[test]
    fn voice_gesture_recipient_accepts_only_exact_control_retirements() {
        use crate::context_admission::{
            ConnectionGeneration, ContextAdmissionReducer, ContextKey, EnginePath, EngineProfile,
            GlobalEngineMode, GlobalProfile, HeaderKey, KeyWordEffect, SettledWordState,
            WordCompleteness,
        };

        let connection = ConnectionGeneration(1);
        let path = "/engine/voice";
        let mut admission = ContextAdmissionReducer::<u64>::new(
            connection,
            GlobalEngineMode::Verified,
            GlobalProfile::Lay(EngineProfile::new("lay-us").unwrap()),
        );
        let owner = admission
            .establish_source(
                EnginePath::new(path).unwrap(),
                ContextKey::new(connection, "/context/voice").unwrap(),
                WordCompleteness::KnownStart,
                0,
            )
            .unwrap();
        let recipient = |token, controls| GestureRecipient {
            token,
            controls,
            focus: (3, 5),
            engine_rect: Some([10, 20, 1, 16]),
            window: desktop::FocusedWindow {
                identity: "window-a".into(),
                pid: 12,
            },
            history: History::default(),
            witness: None,
        };
        let initial = recipient(admission.admission_token().unwrap(), 10);
        for serial in [30, 31] {
            let header =
                HeaderKey::new(connection, ":1.42", serial, path, "ProcessKeyEvent").unwrap();
            assert!(admission.observe_key_start(
                &owner,
                header.clone(),
                KeyWordEffect::PossibleMutation
            ));
            let mut scope = admission.admission_token().unwrap().word_scope();
            scope.revoke_for_input_gap();
            assert!(admission.settle_key(&owner, &header, SettledWordState::from_scope(0, &scope)));
        }
        let mut confirmed = recipient(admission.admission_token().unwrap(), 12);
        assert_eq!(confirmed.check_same(&initial), Ok(()));
        confirmed.controls = 11;
        assert_eq!(confirmed.check_same(&initial), Err("changed-recipient"));
        confirmed.controls = 12;

        confirmed.focus.0 += 1;
        assert_eq!(confirmed.check_same(&initial), Err("changed-recipient"));
        confirmed.focus = initial.focus;
        confirmed.window.identity = "window-b".into();
        assert_eq!(confirmed.check_same(&initial), Err("changed-recipient"));
        confirmed.window = initial.window.clone();
        confirmed.engine_rect = Some([11, 20, 1, 16]);
        assert_eq!(confirmed.check_same(&initial), Err("caret-history"));
        confirmed.engine_rect = initial.engine_rect;
        confirmed.history.document += 1;
        assert_eq!(confirmed.check_same(&initial), Err("input-history"));

        for context in ["/context/other", "/context/voice"] {
            admission
                .establish_source(
                    EnginePath::new(path).unwrap(),
                    ContextKey::new(connection, context).unwrap(),
                    WordCompleteness::KnownStart,
                    0,
                )
                .unwrap();
            let switched = recipient(admission.admission_token().unwrap(), 12);
            assert_eq!(switched.check_same(&initial), Err("changed-recipient"));
        }
    }

    #[test]
    fn voice_draft_is_ineligible_after_stop_or_cancel() {
        let mut ctl = Control {
            phase: Phase::Recording,
            serial: 1,
            running: true,
            ..Default::default()
        };
        let history = ctl.history;
        assert_eq!(draft_allowed(&ctl, 1, history), Ok(true));
        ctl.phase = Phase::Finishing;
        assert_eq!(draft_allowed(&ctl, 1, history), Ok(false));
        ctl.panel_control(1, 0, "cancel");
        assert_eq!(draft_allowed(&ctl, 1, history), Err(LOST));
    }

    #[test]
    fn voice_draft_clears_before_typing_and_never_clears_a_successor() {
        use crate::context_admission::{
            ConnectionGeneration, ContextAdmissionReducer, ContextKey, EnginePath, EngineProfile,
            GlobalEngineMode, GlobalProfile, WordCompleteness,
        };
        use crate::output::TestEngineOutput;

        let path = "/engine/voice";
        let connection = ConnectionGeneration(1);
        let mut admission = ContextAdmissionReducer::<u64>::new(
            connection,
            GlobalEngineMode::Verified,
            GlobalProfile::Lay(EngineProfile::new("lay-us").unwrap()),
        );
        let mut activate = |context| {
            admission
                .establish_source(
                    EnginePath::new(path).unwrap(),
                    ContextKey::new(connection, context).unwrap(),
                    WordCompleteness::KnownStart,
                    0,
                )
                .unwrap();
            admission.admission_token().unwrap()
        };
        let source = activate("/context/voice");
        let other = activate("/context/other");
        let returned = activate("/context/voice");
        let mut engine = LayIbusEngine::new(
            path.into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            LayConfig::default(),
        );
        engine.shared.lock().unwrap().active_path = Some(path.into());

        for (current, ordinary, expected) in [
            (&source, false, true),
            (&other, false, false),
            (&returned, false, false),
            (&source, true, false),
        ] {
            engine.context_token = Some((*current).clone());
            engine.composition.preedit_visible = ordinary;
            let focus = focus(&engine);
            let mut watched = History::default();
            engine.voice_history(|ctl| {
                ctl.phase = Phase::Recording;
                ctl.serial = 1;
                ctl.running = true;
                watched = ctl.history;
                ctl.preview = Some(Preview {
                    serial: 1,
                    token: source.clone(),
                    focus,
                });
            });
            let _ = engine.voice_key(u32::from('a'), 0);
            engine.voice_history(|ctl| assert_eq!(draft_allowed(ctl, 1, watched), Err(LOST)));
            let mut effects = TestEngineOutput::default();
            zbus::block_on(
                engine.clear_voice_preview_on_key(&mut EngineOutput::test(&mut effects)),
            );
            assert_eq!(effects.preedit_updates.is_empty(), !expected);
            if expected {
                assert_eq!(effects.preedit_updates, [(String::new(), 0, false, 0)]);
            }
            assert_eq!(engine.composition.preedit_visible, ordinary);
        }
    }

    #[test]
    fn voice_route_distinguishes_unsupported_clients_and_content() {
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            lay::config::LayConfig {
                layout_backend: "kde".into(),
                ..Default::default()
            },
        );
        assert_eq!(admit_route(&engine), Err("unsupported-desktop"));

        engine.config.layout_backend = "gnome".into();
        engine.context_admission_required = false;
        assert_eq!(admit_route(&engine), Err("unverified-route"));
        engine.context_admission_required = true;

        engine.atomic.active = true;
        assert_eq!(admit_route(&engine), Err("unsupported-atomic-route"));
        engine.atomic.active = false;
        engine.atomic.speculation = true;
        assert_eq!(admit_route(&engine), Err("unsupported-atomic-route"));
        engine.atomic.speculation = false;

        for (purpose, hints, expected) in [
            (0, 0, Ok(())),
            (1, 0, Ok(())),
            (6, 0, Ok(())),
            (7, 0, Ok(())),
            (0, IBUS_INPUT_HINT_HIDDEN_TEXT, Err("private-field")),
            (0, IBUS_INPUT_HINT_PRIVATE, Err("private-field")),
            (IBUS_INPUT_PURPOSE_PASSWORD, 0, Err("private-field")),
            (IBUS_INPUT_PURPOSE_PIN, 0, Err("private-field")),
            (IBUS_INPUT_PURPOSE_TERMINAL, 0, Err("unsupported-terminal")),
            (2, 0, Err("unsupported-purpose")),
        ] {
            engine.client_context.content_purpose = purpose;
            engine.client_context.content_hints = hints;
            assert_eq!(admit_route(&engine), expected);
        }
    }

    #[test]
    fn voice_reports_actionable_native_refusals() {
        for (native, public) in [
            ("unsupported-toolkit", "unsupported-toolkit"),
            ("native_selection_present", "selection"),
            ("native_document_size", "field-too-long"),
            ("native_field_invisible", "unverified-editable-field"),
            ("native_private_or_terminal", "private-or-terminal-field"),
            ("native_rpc", NO_FIELD),
        ] {
            assert_eq!(native_refusal(native), public);
        }
    }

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
            assert_eq!(inserted(&Snapshot::new("x".into(), c, a), "я"), Err(LOST));
        }
    }

    #[test]
    fn voice_field_limit_counts_unicode_and_rejects_before_editing() {
        let before = Snapshot::new("я".repeat(4095), 4094, 4094);
        assert_eq!(insertion_room(&before), Ok(1));
        assert_eq!(inserted(&before, "🙂я"), Err("field-too-long"));

        let full = inserted(&before, "🙂").unwrap();
        assert_eq!(
            full,
            Snapshot::new(format!("{}🙂я", "я".repeat(4094)), 4095, 4095)
        );
        assert_eq!(insertion_room(&full), Err("field-too-long"));
        assert_eq!(inserted(&full, "я"), Err("field-too-long"));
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
            assert!(checked_phrase(text).is_err());
        }
    }

    #[test]
    fn voice_preserves_exact_stream_fragment_boundaries() {
        let mut snapshot = Snapshot::new("до [после]".into(), 4, 4);
        for fragment in ["С", "лово", ",", " ещё", "! "] {
            let edit = checked_phrase(fragment).unwrap();
            let plan = edit.action().plan().unwrap();
            assert_eq!(plan.insert, fragment);
            assert_eq!(
                (plan.backspaces, plan.move_left, plan.move_right),
                (0, 0, 0)
            );
            snapshot = inserted(&snapshot, &plan.insert).unwrap();
        }
        assert_eq!(
            snapshot,
            Snapshot::new("до [Слово, ещё! после]".into(), 16, 16)
        );
    }
}
