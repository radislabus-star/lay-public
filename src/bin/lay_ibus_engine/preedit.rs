use super::output::EngineOutput;
#[cfg(test)]
use std::sync::atomic::Ordering;
use std::time::Instant;
use zbus::fdo;

use lay::typing_cpu::candidate::LiveCompletionOrigin;
use lay::typing_cpu::{
    is_command_like_long_tail, preedit_suffix_context_and_word, select_ime_candidate_proposals,
    ImeCandidateProposal, ImeCandidateReadoutRequest,
};
use lay::word_reader::split_last_alphabetic_token;

#[cfg(test)]
use lay::typing_cpu::push_unique_suffix;
#[cfg(test)]
use lay::typing_cpu::{is_allowed_visible_completion_suffix, phrase_candidate_suffix};

use super::engine::{InputFrameIdentity, LayIbusEngine};
use super::precognition_worker::PrecognitionWork;
use super::text::make_ibus_text;
use super::trace;
use lay::text_edit::{AuthorizedEdit, TextEditBackend};

pub(super) const PREEDIT_TAIL_LIMIT: usize = 160;
const PREEDIT_TOKEN_LIMIT: usize = 32;
const PREEDIT_RU_WAVE_CANDIDATE_LIMIT: usize = 12;
const PREEDIT_RU_PREFIX_MIN_CHARS: usize = 1;
const PREEDIT_VISIBLE_PREFIX_MIN_CHARS: usize = 1;
#[cfg(test)]
const PREEDIT_PROBE_SYMBOL: &str = "*";
const PREEDIT_MODE_CLEAR: u32 = 0;
const PREEDIT_MODE_COMMIT: u32 = 1;

pub(super) async fn publish_voice_preedit(
    emitter: &mut EngineOutput<'_, '_>,
    text: String,
) -> fdo::Result<()> {
    let visible = !text.is_empty();
    // Keep the physical caret at the insertion point. This frame does not
    // participate in typed word, completion, or reset publication state.
    emitter
        .update_preedit_text(make_ibus_text(text), 0, visible, PREEDIT_MODE_CLEAR)
        .await
}

include!("preedit_readout.rs");

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PrecognitionInput {
    tail: String,
    context_prefix: String,
    partial: String,
    scene: lay::typing_cpu::LiveCompletionScene,
    max_suffix_chars: usize,
    active_composition: bool,
    correction_safety: lay::config::CorrectionSafety,
    declined_target_surfaces: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ObservedPrediction {
    // Immutable for this word. A slice leaves room for the publication
    // witness without enlarging the engine embedded in input futures.
    typed_prefix: Box<str>,
    target_surface: String,
    // Candidate installation precedes the KDE view's publication decision.
    // A later veto must preserve a prediction already shown for this word.
    published_to_view: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObservedPredictionOutcome {
    ConfirmedAttested,
    EndingChanged,
    DivergedAfterPrefix,
    MatchedUnattested,
    Censored,
}

impl ObservedPredictionOutcome {
    const fn trace_status(self) -> &'static str {
        match self {
            Self::ConfirmedAttested => "confirmed_attested",
            Self::EndingChanged => "ending_changed",
            Self::DivergedAfterPrefix => "diverged_after_prefix_censored",
            Self::MatchedUnattested => "matched_unattested",
            Self::Censored => "rejected_censored",
        }
    }
}

fn observed_prediction_outcome(
    typed_prefix: &str,
    predicted_word: &str,
    observed_word: &str,
    observed_is_attested: bool,
) -> ObservedPredictionOutcome {
    if predicted_word == observed_word {
        return if observed_is_attested {
            ObservedPredictionOutcome::ConfirmedAttested
        } else {
            ObservedPredictionOutcome::MatchedUnattested
        };
    }
    if !observed_is_attested
        || !predicted_word.starts_with(typed_prefix)
        || !observed_word.starts_with(typed_prefix)
    {
        return ObservedPredictionOutcome::Censored;
    }
    if lay::typing_cpu::TypingCpu::completion_edit_geometry_is_linked(
        typed_prefix,
        predicted_word,
        observed_word,
    ) {
        ObservedPredictionOutcome::EndingChanged
    } else {
        ObservedPredictionOutcome::DivergedAfterPrefix
    }
}

/// Negative display evidence only. A matching record allows the current
/// focus callback to retry hiding an existing frame, never to accept a word.
#[derive(Clone, Debug)]
pub(super) struct RetiredOffer {
    token: crate::context_admission::AdmissionToken,
    focus: u64,
    epoch: u64,
    revision: u64,
    cursor: usize,
}

impl RetiredOffer {
    pub(super) fn for_word(
        engine: &LayIbusEngine,
        token: &crate::context_admission::AdmissionToken,
    ) -> Box<Self> {
        Box::new(Self {
            token: token.clone(),
            focus: engine.client_context.focus_serial,
            epoch: engine.committed_tail.epoch,
            revision: engine.client_context.surrounding_observation_revision,
            cursor: engine.composition.cursor,
        })
    }

    pub(super) fn matches(
        &self,
        engine: &LayIbusEngine,
        current: &crate::context_admission::AdmissionToken,
    ) -> bool {
        &self.token == current
            && self.focus == engine.client_context.focus_serial
            && self.epoch == engine.committed_tail.epoch
            && self.revision == engine.client_context.surrounding_observation_revision
            && self.cursor == engine.composition.cursor
            && !engine.composition.preedit_dirty
            && !engine.composition.preedit_display_only_pending
            && engine.composition.preedit_candidates.is_empty()
            && engine.composition.preedit_suffix.is_empty()
            && engine.composition.preedit_fast.target_surface.is_none()
    }
}

// A matching letter alone is not a rejection. Only a settled, published
// completion followed by a later key in this field can invite one alternative.
// Check elapsed time on the input event itself. Never delay publication or Tab.
const OFFER_READING_INTERVAL: std::time::Duration = std::time::Duration::from_millis(180);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OfferScope {
    focus: u64,
    owner: u64,
    epoch: u64,
    layout: u64,
}

impl OfferScope {
    // Appending a literal publishes one handoff. An unchanged epoch means
    // ownership was not established. Any further handoff is unrelated.
    fn after_letter(self) -> Self {
        Self {
            epoch: self.epoch.wrapping_add(1),
            ..self
        }
    }

    fn current(engine: &LayIbusEngine) -> Self {
        Self {
            focus: engine.client_context.focus_serial,
            owner: engine.client_context.runtime_owner_lease_identity,
            epoch: engine.committed_tail.epoch,
            layout: engine.layout_gesture.layout_generation,
        }
    }
}

// Keep the identity of the list which actually reached the view. A later
// result with the same spelling may belong to another context or profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VisibleOffer {
    field: OfferScope,
    origin: Option<LiveCompletionOrigin>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FormOffer {
    #[default]
    Idle,
    Published(VisibleOffer, Instant),
    Continued(VisibleOffer),
    Fixed,
}

impl FormOffer {
    fn published(&mut self, offer: VisibleOffer, now: Instant) {
        match *self {
            Self::Fixed => {}
            Self::Published(same, _) if same == offer => {}
            _ => *self = Self::Published(offer, now),
        }
    }

    fn typed(&mut self, entered: Option<Instant>, matching: bool) {
        *self = match (*self, entered) {
            (Self::Fixed, _) => Self::Fixed,
            (Self::Published(offer, since), Some(key))
                if matching && key.saturating_duration_since(since) >= OFFER_READING_INTERVAL =>
            {
                Self::Continued(offer)
            }
            _ => Self::Idle,
        };
    }

    fn forget(&mut self) {
        if *self != Self::Fixed {
            *self = Self::Idle;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PreeditFastState {
    token: String,
    form_offer: FormOffer,
    installed_origin: Option<LiveCompletionOrigin>,
    target_surface: Option<String>,
    declined_target_surfaces: Vec<String>,
    observed_prediction: Option<ObservedPrediction>,
    pub(super) retired_offer: Option<Box<RetiredOffer>>,
}

impl PreeditFastState {
    pub(crate) fn reset(&mut self) {
        self.token.clear();
        self.form_offer = FormOffer::Idle;
        self.installed_origin = None;
        self.retired_offer = None;
        self.target_surface = None;
        self.declined_target_surfaces.clear();
        self.observed_prediction = None;
    }

    pub(crate) fn push(&mut self, ch: char) {
        self.push_at(ch, None);
    }

    fn push_at(&mut self, ch: char, entered: Option<Instant>) {
        if fast_token_boundary(
            ch,
            self.token.is_empty(),
            self.token.chars().all(is_ascii_layout_token_char),
        ) {
            self.reset();
            return;
        }
        let target_still_matches = self.target_surface.as_deref().is_some_and(|target| {
            let mut continued_token = self.token.clone();
            continued_token.push(ch);
            target
                .to_lowercase()
                .starts_with(&continued_token.to_lowercase())
        });
        // Keep the full target for ordinary continuations. A deliberate
        // continuation may ask the shared gate about the next settled list.
        self.form_offer
            .typed(entered, target_still_matches && ch.is_lowercase());
        if !target_still_matches {
            if let Some(target) = self.target_surface.take() {
                if !self
                    .declined_target_surfaces
                    .iter()
                    .any(|declined| declined == &target)
                {
                    if self.declined_target_surfaces.len() >= PREEDIT_TOKEN_LIMIT {
                        self.declined_target_surfaces.remove(0);
                    }
                    self.declined_target_surfaces.push(target);
                }
            }
        }
        self.token.push(ch);
        trim_tail_buffer_to(&mut self.token, PREEDIT_TOKEN_LIMIT);
    }

    pub(crate) fn backspace(&mut self) {
        self.token.pop();
    }

    pub(super) fn protect_edited_word(&mut self) {
        self.form_offer = if self.token.is_empty() {
            FormOffer::Idle
        } else {
            FormOffer::Fixed
        };
    }

    pub(crate) fn has_open_token(&self) -> bool {
        !self.token.is_empty()
    }

    fn target_surface(&self) -> Option<&str> {
        self.target_surface.as_deref()
    }

    fn remember_target(&mut self, target: Option<String>) {
        if self.target_surface != target {
            self.form_offer.forget();
        }
        self.target_surface = target;
    }

    /// Keep the first visible full-word prediction until the word boundary.
    /// Readout may change its suffix while the user keeps typing, but that
    /// initial target is the prediction whose outcome must be learned.
    fn observe_prediction_target(&mut self, typed_prefix: &str, target: Option<String>) {
        if self.observed_prediction.is_none() {
            self.observed_prediction =
                target
                    .filter(|target| !target.is_empty())
                    .map(|target_surface| ObservedPrediction {
                        typed_prefix: typed_prefix.to_lowercase().into_boxed_str(),
                        target_surface,
                        published_to_view: false,
                    });
        }
    }

    #[cfg(test)]
    fn observed_prediction_target(&self) -> Option<&str> {
        self.observed_prediction
            .as_ref()
            .map(|prediction| prediction.target_surface.as_str())
    }

    fn clear_target(&mut self) {
        self.form_offer.forget();
        self.installed_origin = None;
        self.target_surface = None;
    }

    fn is_ascii_live_candidate_token(&self) -> bool {
        !self.token.is_empty()
            && self.token.chars().any(|ch| ch.is_ascii_alphabetic())
            && self.token.chars().all(|ch| {
                ch.is_ascii_alphabetic() || lay::typing_cpu::is_ascii_layout_letter_symbol(ch)
            })
    }

    fn ascii_layout_symbol_continues_token(&self, ch: char) -> bool {
        ascii_layout_symbol_continues_token(
            ch,
            self.token.is_empty(),
            self.token.chars().all(is_ascii_layout_token_char),
        )
    }

    pub(crate) fn clear_candidate_tracking(&mut self) {
        self.form_offer = FormOffer::Idle;
        self.installed_origin = None;
        self.retired_offer = None;
        self.target_surface = None;
        self.declined_target_surfaces.clear();
        self.observed_prediction = None;
    }

    #[cfg(test)]
    pub(crate) fn token(&self) -> &str {
        &self.token
    }
}

fn is_ascii_layout_token_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || lay::typing_cpu::is_ascii_layout_letter_symbol(ch)
}

fn ascii_layout_symbol_continues_token(
    ch: char,
    token_is_empty: bool,
    token_is_ascii_layout: bool,
) -> bool {
    lay::typing_cpu::is_ascii_layout_letter_symbol(ch) && (token_is_empty || token_is_ascii_layout)
}

fn fast_token_boundary(ch: char, token_is_empty: bool, token_is_ascii_layout: bool) -> bool {
    ch.is_whitespace()
        || ch.is_ascii_punctuation()
            && !ascii_layout_symbol_continues_token(ch, token_is_empty, token_is_ascii_layout)
}

pub(super) fn is_observed_word_boundary(ch: char) -> bool {
    fast_token_boundary(ch, true, false)
}

pub(crate) fn uncapped_open_token_chars(tail: &str) -> usize {
    let mut open_chars = 0usize;
    let mut ascii_layout_run = 0usize;
    for ch in tail.chars() {
        let token_is_ascii_layout = ascii_layout_run >= open_chars.min(PREEDIT_TOKEN_LIMIT);
        let is_boundary = fast_token_boundary(ch, open_chars == 0, token_is_ascii_layout);
        if is_boundary {
            open_chars = 0;
            ascii_layout_run = 0;
        } else {
            open_chars += 1;
            if is_ascii_layout_token_char(ch) {
                ascii_layout_run = (ascii_layout_run + 1).min(PREEDIT_TOKEN_LIMIT);
            } else {
                ascii_layout_run = 0;
            }
        }
    }
    open_chars
}

impl LayIbusEngine {
    pub(super) fn inactive_completion_waits_for_handled_release(
        &self,
        emitter: &EngineOutput<'_, '_>,
    ) -> bool {
        emitter.is_legacy()
            && !self.atomic.active
            && self.composition.buffer.is_empty()
            && !self.uses_native_terminal_input()
            && !self.layout_gesture.handled_press_keycodes.is_empty()
    }

    pub(super) fn defer_inactive_completion_until_release(
        &mut self,
        emitter: &EngineOutput<'_, '_>,
    ) -> bool {
        if !self.inactive_completion_waits_for_handled_release(emitter) {
            return false;
        }
        let frame = self
            .capture_observed_suffix_display_frame()
            .or_else(|| self.capture_input_frame_identity())
            .or_else(|| self.capture_pending_reset_readout_frame())
            .filter(|identity| self.precognition_computation_identity_matches(identity));
        // Previously published text may remain inert. Newly computed material
        // stays in its existing cache and cannot become a selectable candidate.
        let visible_suffix = self
            .composition
            .suggestion_display_visible()
            .then(|| self.composition.preedit_suffix.clone());
        self.clear_visible_precognition_candidates();
        if let Some(suffix) = visible_suffix {
            self.composition.preedit_suffix = suffix;
        }
        self.composition.preedit_dirty = frame.is_some();
        self.composition.pending_display_frame = frame;
        self.composition.preedit_display_only_pending = true;
        true
    }

    pub(super) async fn refresh_precognition_after_visible_input(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        frame: Option<InputFrameIdentity>,
    ) -> fdo::Result<()> {
        let background_supported = emitter.connection().is_some();
        self.refresh_precognition_after_visible_input_with_background(
            emitter,
            frame,
            background_supported,
        )
        .await
    }

    async fn refresh_precognition_after_visible_input_with_background(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        frame: Option<InputFrameIdentity>,
        background_supported: bool,
    ) -> fdo::Result<()> {
        if !completion_token_is_letters_only(&self.committed_tail.buffer) {
            return self.suppress_nonletter_precognition(emitter).await;
        }
        let frame = frame.or_else(|| self.capture_pending_reset_readout_frame());
        if !frame
            .as_ref()
            .is_some_and(|identity| self.precognition_computation_identity_matches(identity))
        {
            self.cancel_precognition_display_generation();
            if frame.is_none()
                && background_supported
                && emitter.is_legacy()
                && self.context_callback_entered.is_some()
                && self.composition.suggestion_display_visible()
                && !self.composition.preedit_suffix.is_empty()
            {
                return self
                    .begin_pending_precognition_refresh(emitter, background_supported)
                    .await;
            }
            return self.clear_preedit(emitter).await;
        }
        if !background_supported {
            self.cancel_precognition_display_generation();
            self.composition.preedit_display_only_pending = false;
            return self.update_precognition_preedit(emitter).await;
        }
        let waiting_for_cell = self.kde_terminal_awaits_cell();
        if waiting_for_cell {
            // Withdraw even a still-matching target at the previous cell.
            // Retain only the admitted input frame, never a selectable hint.
            self.clear_preedit(emitter).await?;
        } else {
            self.begin_pending_precognition_refresh(emitter, background_supported)
                .await?;
        }
        if waiting_for_cell
            || self.preedit_waits_for_cursor_ack()
            || self.gnome_terminal_awaits_cell()
        {
            self.composition.preedit_display_only_pending = background_supported;
            self.composition.preedit_dirty = true;
            self.composition.pending_display_frame = frame;
            return Ok(());
        }
        let waits_for_release = self.inactive_completion_waits_for_handled_release(emitter);
        self.composition.preedit_dirty = waits_for_release;
        self.composition.pending_display_frame = waits_for_release.then(|| frame.clone()).flatten();
        let scheduled = self.schedule_background_precognition(emitter, frame);
        self.composition.preedit_display_only_pending = scheduled;
        if !scheduled {
            self.clear_preedit(emitter).await?;
        }
        Ok(())
    }

    pub(super) async fn flush_dirty_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        if !self.composition.preedit_dirty
            || self.gnome_terminal_awaits_cell()
            || self.inactive_completion_waits_for_handled_release(emitter)
        {
            return Ok(());
        }
        let frame = self.composition.pending_display_frame.as_ref();
        if !frame.is_some_and(|identity| self.precognition_computation_identity_matches(identity)) {
            // A delayed cell can outlive its focus, epoch or terminal state.
            // Retire that unpublished request locally: the global worker
            // may already be processing the next active field.
            let departed = self.composition.preedit_display_only_pending
                && !self.preedit_clear_needed()
                && crate::kde::display::requires_direct_placement(
                    self.config.active_layout_backend(),
                )
                && frame.is_some_and(|identity| !self.input_frame_authority_matches(identity));
            if !departed {
                self.cancel_precognition_display_generation();
            }
            return self.clear_preedit(emitter).await;
        }
        if self.kde_terminal_awaits_cell() {
            return Ok(());
        }
        self.composition.preedit_dirty = false;
        let frame = self.composition.pending_display_frame.take();
        if self.precognition_display_ready()
            && frame
                .as_ref()
                .is_some_and(|identity| self.precognition_identity_matches(identity))
        {
            if let Some(proposals) = self
                .precognition_input()
                .as_ref()
                .and_then(cached_precognition_candidates)
            {
                self.cancel_precognition_display_generation();
                return self
                    .apply_background_precognition(emitter, proposals)
                    .await
                    .map(|_| ());
            }
        }
        if emitter.connection().is_none() {
            self.cancel_precognition_display_generation();
            return self.update_precognition_preedit(emitter).await;
        }
        let scheduled = self.schedule_background_precognition(emitter, frame);
        self.composition.preedit_display_only_pending = scheduled;
        if !scheduled {
            self.clear_preedit(emitter).await?;
        }
        Ok(())
    }

    pub(super) async fn update_precognition_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        if !self.precognition_preedit_enabled() && !self.composition.legacy_word_preedit_active {
            return self.clear_preedit(emitter).await;
        }
        if self.defer_inactive_completion_until_release(emitter) {
            return Ok(());
        }
        self.refresh_precognition_candidates();
        self.publish_selected_precognition_candidate(emitter).await
    }

    pub(super) async fn publish_selected_precognition_candidate(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        if !self.composition.buffer.is_empty() {
            let (text, cursor_pos) = self.composition_preedit_payload();
            return self
                .publish_precognition_payload(emitter, text, cursor_pos)
                .await;
        }
        if self.defer_inactive_completion_until_release(emitter) {
            return Ok(());
        }
        let Some(suffix) = self
            .composition
            .preedit_candidates
            .get(self.composition.preedit_candidate_index)
            .cloned()
        else {
            return self.clear_preedit(emitter).await;
        };
        self.composition.preedit_suffix = self.visible_case_completion_suffix(suffix);
        let (preedit_text, cursor_pos) = self.inactive_preedit_payload();
        self.publish_precognition_payload(emitter, preedit_text, cursor_pos)
            .await
    }

    // Metadata only: the existing callback Instant is a join key, not authority.
    // Null callback_serial on output rows joins to the one matching binding row.
    pub(super) fn trace_client_output_metadata(
        &self,
        operation: &'static str,
        phase: &'static str,
        started: Option<Instant>,
        success: Option<bool>,
        separator: Option<bool>,
        callback_serial: Option<u32>,
    ) {
        let Some(started) = started else {
            return;
        };
        let snapshot = self.client_context.surrounding_text_snapshot.as_ref();
        trace::record(serde_json::json!({
            "kind": "ibus_client_output_metadata",
            "operation": operation,
            "phase": phase,
            "engine_path": &self.path,
            "process_id": std::process::id(),
            "callback_clock": self.context_callback_entered.map(|at| format!("{at:?}")),
            "callback_serial": callback_serial,
            "callback_elapsed_us": self.context_callback_entered.map(|at| at.elapsed().as_micros()),
            "operation_elapsed_us": started.elapsed().as_micros(),
            "owner_generation": self.context_owner.as_ref().map(|owner| owner.generation.0),
            "focus_serial": self.client_context.focus_serial,
            "tail_epoch": self.committed_tail.epoch,
            "surrounding_revision": self.client_context.surrounding_observation_revision,
            "buffer_chars": self.committed_tail.buffer.chars().count(),
            "composition_chars": self.composition.buffer.chars().count(),
            "composition_cursor": self.composition.cursor,
            "preedit_visible": self.composition.preedit_visible,
            "preedit_suffix_chars": self.composition.preedit_suffix.chars().count(),
            "snapshot_chars": snapshot.map(|snapshot| snapshot.text.chars().count()),
            "snapshot_cursor": snapshot.map(|snapshot| snapshot.cursor_pos),
            "snapshot_anchor": snapshot.map(|snapshot| snapshot.anchor_pos),
            "success": success,
            "separator": separator,
        }).to_string());
    }

    pub(crate) async fn clear_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        let was_visible = self.preedit_clear_needed();
        self.composition.preedit_fast.retired_offer = None;
        self.composition.preedit_suffix.clear();
        self.composition.preedit_candidates.clear();
        self.composition.preedit_replacement_targets.clear();
        self.composition.preedit_candidate_index = 0;
        self.composition.preedit_display_only_pending = false;
        self.composition.preedit_dirty = false;
        self.composition.pending_display_frame = None;
        self.composition.preedit_fast.clear_target();
        if !was_visible {
            return Ok(());
        }
        // Lifecycle and key futures embed this shared clear in several arms.
        // Bound their stack footprint without changing either effect/order.
        Box::pin(async {
            // Legacy display bookkeeping may survive the first Atomic V1
            // request. It is inert there: V1 cannot carry an auxiliary effect.
            let auxiliary_clear = if emitter.supports_auxiliary_text() {
                self.publish_auxiliary_hint(emitter, String::new()).await
            } else {
                Ok(())
            };
            let composition_clear = self.clear_visible_composition(emitter, |_| true).await;
            auxiliary_clear.and(composition_clear)
        })
        .await
    }

    async fn clear_visible_composition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        current: impl Fn(&Self) -> bool,
    ) -> fdo::Result<()> {
        if !self.composition.preedit_visible {
            return Ok(());
        }
        trace::record_preedit("clear", false, 0, 0, None);
        let diagnostic_started = trace::diagnostics_enabled_cached().then(Instant::now);
        self.trace_client_output_metadata("clear", "before", diagnostic_started, None, None, None);
        let result = emitter
            .update_preedit_text(make_ibus_text(String::new()), 0, false, PREEDIT_MODE_CLEAR)
            .await;
        self.trace_client_output_metadata(
            "clear",
            "after",
            diagnostic_started,
            Some(result.is_ok()),
            None,
            None,
        );
        result.map_err(|e| fdo::Error::Failed(e.to_string()))?;
        let diagnostic_started = trace::diagnostics_enabled_cached().then(Instant::now);
        // The first update already marked the payload invisible. A delayed
        // focus withdrawal cannot hide a successor after the transport await.
        if !current(self) {
            self.composition.preedit_visible = false;
            return Ok(());
        }
        self.trace_client_output_metadata("hide", "before", diagnostic_started, None, None, None);
        let result = emitter.hide_preedit_text().await;
        self.trace_client_output_metadata(
            "hide",
            "after",
            diagnostic_started,
            Some(result.is_ok()),
            None,
            None,
        );
        result.map_err(|e| fdo::Error::Failed(e.to_string()))?;
        self.composition.preedit_visible = false;
        Ok(())
    }

    pub(super) fn close_precognition_word_boundary(&mut self) {
        self.cancel_precognition_display_generation();
        self.clear_preedit_completion_state();
        self.composition.preedit_fast.reset();
    }

    pub(super) fn cancel_precognition_display_generation(&mut self) {
        super::precognition_worker::cancel();
        self.composition.preedit_dirty = false;
        self.composition.pending_display_frame = None;
    }

    pub(super) fn invalidate_input_frame_background_work(&mut self) {
        self.cancel_precognition_display_generation();
        self.invalidate_space_autocorrect_path();
    }

    fn preedit_clear_needed(&self) -> bool {
        self.composition.preedit_visible || self.composition.auxiliary_visible
    }

    pub(super) async fn update_composition_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        if self.composition.buffer.is_empty() {
            return self.clear_preedit(emitter).await;
        }
        self.refresh_precognition_candidates();
        let (text, cursor_pos) = self.composition_preedit_payload();
        self.publish_precognition_payload(emitter, text, cursor_pos)
            .await
    }

    pub(super) async fn update_composition_preedit_after_visible_input(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        frame: Option<InputFrameIdentity>,
    ) -> fdo::Result<()> {
        if !self.precognition_preedit_enabled() && !self.composition.legacy_word_preedit_active {
            return self.clear_preedit(emitter).await;
        }
        if self.composition.buffer.is_empty() {
            return self.clear_preedit(emitter).await;
        }
        if emitter.connection().is_none() {
            self.cancel_precognition_display_generation();
            self.composition.preedit_display_only_pending = false;
            return self.update_composition_preedit(emitter).await;
        }

        self.clear_visible_precognition_candidates();
        let cursor_pos = self
            .composition
            .cursor
            .min(self.composition.buffer.chars().count()) as u32;
        self.publish_preedit_payload(emitter, self.composition.buffer.clone(), cursor_pos)
            .await?;
        self.composition.preedit_display_only_pending =
            self.schedule_background_precognition(emitter, frame);
        Ok(())
    }

    async fn publish_precognition_payload(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        text: String,
        cursor_pos: u32,
    ) -> fdo::Result<()> {
        let result = self
            .send_precognition_payload(emitter, text, cursor_pos)
            .await;
        if result.is_err() {
            // A previous frame can still need hiding. Do not retain a Tab
            // choice or learn a rejection of a choice that never arrived.
            self.withdraw_competing_hint();
        } else if !self.composition.preedit_suffix.is_empty() {
            self.mark_view_prediction_published();
        }
        result
    }

    async fn send_precognition_payload(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        text: String,
        cursor_pos: u32,
    ) -> fdo::Result<()> {
        let inline = crate::display::completion_presentation(self.config.active_layout_backend())
            == crate::display::CompletionPresentation::Inline;
        let shell_view = self.gnome_terminal_presentation()
            && self
                .shared
                .lock()
                .expect("lay ime state poisoned")
                .hint_view
                .is_some();
        if (inline && !shell_view) || !emitter.supports_auxiliary_text() {
            return self
                .publish_preedit_payload(emitter, text, cursor_pos)
                .await;
        }
        // This publisher receives candidate display, never an authorized text
        // replacement. Only the independently owned typed buffer may become
        // document composition; even a client-forced commit cannot accept a hint.
        let hint = text
            .strip_prefix(&self.composition.buffer)
            .unwrap_or(&text)
            .to_owned();
        if self.composition.buffer.is_empty() {
            self.clear_visible_composition(emitter, |_| true).await?;
        } else {
            let cursor = self
                .composition
                .cursor
                .min(self.composition.buffer.chars().count()) as u32;
            self.publish_preedit_payload(emitter, self.composition.buffer.clone(), cursor)
                .await?;
        }
        self.publish_auxiliary_hint(emitter, hint).await
    }

    async fn publish_auxiliary_hint(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        mut hint: String,
    ) -> fdo::Result<()> {
        if hint.is_empty() && !self.composition.auxiliary_visible {
            return Ok(());
        }
        let inline_view = self
            .shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_view
            .is_some();
        use crate::kde::display::InlineOffer;
        let shell_view = self.gnome_terminal_presentation();
        let (offer, popup, gtk_window) = if inline_view && !hint.is_empty() && !shell_view {
            Box::pin(self.kde_inline_offer()).await
        } else {
            (InlineOffer::Ordinary, None, None)
        };
        if inline_view && shell_view && !hint.is_empty() && self.gnome_terminal_awaits_cell() {
            // A cached result can also arrive outside the ordinary refresh.
            // Retire it like any other withheld offer, never arm a hidden Tab.
            self.withdraw_competing_hint();
            hint.clear();
        }
        if inline_view && !shell_view {
            if offer == InlineOffer::DeferToList {
                // Hiding only the frame would leave an invisible candidate
                // selectable by Tab. Keep the user's text and caret intact.
                self.withdraw_competing_hint();
                hint.clear();
            }
            Box::pin(self.prepare_inline_terminal_hint(emitter, &hint)).await?;
        }
        let visible = !hint.is_empty();
        if let Some(result) = Box::pin(self.publish_inline_frame(
            hint.clone(),
            offer == InlineOffer::FixedEditor,
            None,
            gtk_window,
        ))
        .await
        {
            let visible = self.finish_inline_frame(result)? && visible;
            if visible {
                if let Some(popup) = popup {
                    popup.arm(self, emitter);
                }
            }
            self.composition.auxiliary_visible = visible;
            return Ok(());
        }
        // Keep the additional D-Bus future out of every enclosing key/lifecycle
        // future. Those paths also run on the ordinary bounded Rust test stack.
        let hint_payload = crate::display::make_hint_ibus_text(self.current_hint_style(), hint);
        if let Err(error) = Box::pin(emitter.update_auxiliary_text(hint_payload, visible)).await {
            // The last successful display may still be on screen. Keep its
            // visibility for a later clear, but never accept an unseen result.
            self.withdraw_competing_hint();
            return Err(error);
        }
        self.composition.auxiliary_visible = visible;
        Ok(())
    }

    async fn publish_preedit_payload(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        text: String,
        cursor_pos: u32,
    ) -> fdo::Result<()> {
        if emitter.supports_auxiliary_text() && self.composition.preedit_suffix.is_empty() {
            self.publish_auxiliary_hint(emitter, String::new()).await?;
        }
        let show_transition = !self.composition.preedit_visible;
        // Styling follows the untyped suffix, independently of the caret.
        // An owned payload may contain the whole word; native payloads have
        // an empty owned buffer and contain only the suggested continuation.
        // A replacement which is not an exact extension has no suffix hint.
        let suggestion_start = if text.starts_with(&self.composition.buffer) {
            self.composition.buffer.chars().count()
        } else {
            text.chars().count()
        } as u32;
        // On blur, IBus must preserve the user's already typed composition.
        // Only this exact live owner may opt in: a hint or an old context must
        // never become document text through client-side finalization.
        let preedit_mode = if emitter.is_legacy()
            && !self.atomic.active
            && !self.context_handoff_sealed
            && !self.content_is_sensitive()
            && self.exact_owned_legacy_preedit_is_current()
            && text == self.composition.buffer
            && self.context_word_scope.as_ref().is_some_and(|scope| {
                self.live_context_token()
                    .is_some_and(|token| token.matches_word_scope(scope))
            }) {
            PREEDIT_MODE_COMMIT
        } else {
            PREEDIT_MODE_CLEAR
        };
        // UpdatePreeditText owns the visible frame. Install the new payload
        // before ShowPreeditText so a client cannot expose an empty or stale
        // frame while a previous completion is being replaced.
        let payload = crate::display::make_preedit_ibus_text(
            self.current_hint_style(),
            text.clone(),
            suggestion_start,
        );
        emitter
            .update_preedit_text(payload, cursor_pos, true, preedit_mode)
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        if emitter.is_legacy() {
            self.record_context_reset_preedit_publication(&text, cursor_pos);
        }
        let sensitive = self.content_is_sensitive();
        let trace_text = (!sensitive).then_some(text.as_str());
        let trace_chars = if sensitive { 0 } else { text.chars().count() };
        let trace_cursor = if sensitive { 0 } else { cursor_pos };
        trace::record_preedit("update", true, trace_chars, trace_cursor, trace_text);
        if show_transition {
            emitter
                .show_preedit_text()
                .await
                .map_err(|e| fdo::Error::Failed(e.to_string()))?;
            trace::record_preedit("show", true, trace_chars, trace_cursor, trace_text);
        }
        self.composition.preedit_fast.retired_offer = None;
        self.composition.preedit_visible = true;
        Ok(())
    }

    /// Keep the unfinished word in one IME preedit while the decoder changes.
    /// Publish the same decoder as a native IBus InputMode property so GNOME's
    /// own indicator follows each successful physical gesture.
    pub(super) async fn replace_verified_owned_preedit(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        authorized_edit: AuthorizedEdit,
        target_layout_is_ru: bool,
        protect_current_word: bool,
    ) -> fdo::Result<()> {
        let action = authorized_edit.action();
        let original = self.composition.buffer.clone();
        let replacement = action.to_text();
        if authorized_edit.backend() != TextEditBackend::Ime
            || !self.context_owns_active_preedit_manual_toggle()
            || action.from_text() != original
            || self.last_tail_token_text() != original
            || replacement.is_empty()
            || replacement.chars().count() > PREEDIT_TAIL_LIMIT
        {
            return Err(fdo::Error::Failed(
                "owned preedit manual toggle lost exact authority".into(),
            ));
        }
        let replacement = replacement.to_string();
        let original_cursor = self.composition.cursor as u32;
        let original_tail = self.committed_tail.buffer.clone();
        let original_tail_epoch = self.committed_tail.epoch;
        self.invalidate_input_frame_background_work();
        super::layout_sync::supersede_active_ime_engine_switch();
        self.clear_preedit_completion_state();
        let cursor = replacement.chars().count() as u32;
        self.publish_preedit_payload(emitter, replacement.clone(), cursor)
            .await?;
        if !self.context_owns_active_preedit_manual_toggle() {
            self.trace_marked_preedit_binding_refusal("preedit_publication");
            return Err(fdo::Error::Failed(
                "owned preedit manual toggle lost owner during preedit publication".into(),
            ));
        }
        self.composition.buffer = replacement.clone();
        self.composition.cursor = cursor as usize;
        self.replace_last_tail_token_text(&replacement, original.chars().count());
        self.rebuild_preedit_fast_from_tail();
        if !self.publish_tail_handoff() {
            return Err(fdo::Error::Failed(
                "owned preedit manual toggle lost context handoff".into(),
            ));
        }
        self.rebind_owned_preedit_manual_tail_epoch(
            original_tail_epoch,
            original.chars().count() as u64,
        );
        let mode_publication = emitter
            .register_input_mode(self.input_mode_label(target_layout_is_ru))
            .await;
        let mode_published = mode_publication.is_ok();
        let layout_completion = mode_publication.and_then(|()| {
            self.sync_layout_for_owned_preedit(target_layout_is_ru)
                .map_err(fdo::Error::Failed)
        });
        if let Err(error) = layout_completion {
            // Both the native mode and KDE group are postconditions. Restore
            // only while the same exact preedit still owns this context.
            if mode_published && self.context_owns_active_preedit_manual_toggle() {
                let _ = emitter
                    .register_input_mode(self.input_mode_label(self.layout_gesture.layout_is_ru))
                    .await;
            }
            if self.context_owns_active_preedit_manual_toggle() {
                let _ = self
                    .publish_preedit_payload(emitter, original.clone(), original_cursor)
                    .await;
                self.composition.buffer = original;
                self.composition.cursor = original_cursor as usize;
                self.committed_tail.buffer = original_tail;
                self.rebuild_preedit_fast_from_tail();
                let rollback_epoch = self.committed_tail.epoch;
                if self.publish_tail_handoff() {
                    self.rebind_owned_preedit_manual_tail_epoch(
                        rollback_epoch,
                        replacement.chars().count() as u64,
                    );
                }
            }
            return Err(error);
        }
        if !self.context_owns_active_preedit_manual_toggle() {
            self.trace_marked_preedit_binding_refusal("input_mode_publication");
            return Err(fdo::Error::Failed(
                "owned preedit manual toggle lost owner during input mode publication".into(),
            ));
        }
        if protect_current_word {
            self.arm_current_word_autocorrect_suppression();
        }
        let previous_layout_generation = self.layout_gesture.layout_generation;
        self.set_layout_is_ru(target_layout_is_ru);
        self.rebind_owned_preedit_manual_layout(previous_layout_generation);
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn precognition_suffix(&self) -> Option<String> {
        self.precognition_suffix_candidates().into_iter().next()
    }

    fn inactive_preedit_payload(&mut self) -> (String, u32) {
        self.capture_hint_appearance();
        self.preedit_text_for_client()
    }

    fn preedit_text_for_client(&self) -> (String, u32) {
        let suffix = if self.composition.preedit_suffix == "*" {
            String::new()
        } else {
            self.composition.preedit_suffix.clone()
        };
        (self.visible_precognition_suffix(suffix), 0)
    }

    fn composition_preedit_payload(&mut self) -> (String, u32) {
        self.capture_hint_appearance();
        if let Some(replacement) = self
            .selected_precognition_replacement()
            .map(ToOwned::to_owned)
        {
            self.composition.preedit_suffix.clear();
            return (replacement.clone(), replacement.chars().count() as u32);
        }
        let cursor_pos = self
            .composition
            .cursor
            .min(self.composition.buffer.chars().count()) as u32;
        let suffix = if cursor_pos as usize == self.composition.buffer.chars().count() {
            self.selected_visible_completion_suffix()
        } else {
            String::new()
        };
        self.composition.preedit_suffix = suffix.clone();
        let mut text = self.composition.buffer.clone();
        text.push_str(&self.visible_precognition_suffix(suffix));
        (text, cursor_pos)
    }

    pub(super) fn visible_precognition_suffix(&self, suffix: String) -> String {
        match self.hint_appearance() {
            Some(profile) => profile.render(suffix),
            None => suffix,
        }
    }

    /// L2 readout is case-folded; project its suffix back onto the exact
    /// current token only when the typed letters establish all-caps intent.
    pub(super) fn visible_case_completion_suffix(&self, suffix: String) -> String {
        if suffix.is_empty() || !suffix.chars().all(char::is_alphabetic) {
            return suffix;
        }
        let token = if self.composition.buffer.is_empty() {
            self.committed_tail
                .buffer
                .split_whitespace()
                .last()
                .unwrap_or("")
        } else {
            self.composition.buffer.as_str()
        };
        let letters = token.chars().count();
        if letters < 2
            || !token
                .chars()
                .all(|ch| ch.is_alphabetic() && ch.is_uppercase())
        {
            return suffix;
        }
        let upper = suffix.to_uppercase();
        if upper.chars().count() == suffix.chars().count() {
            upper
        } else {
            suffix
        }
    }

    pub(super) fn selected_precognition_suffix(&self) -> Option<String> {
        self.composition
            .preedit_candidates
            .get(self.composition.preedit_candidate_index)
            .cloned()
    }

    pub(super) fn selected_precognition_replacement(&self) -> Option<&str> {
        self.composition
            .preedit_replacement_targets
            .get(self.composition.preedit_candidate_index)
            .and_then(|target| target.as_deref())
    }

    pub(super) fn refresh_precognition_candidates(&mut self) {
        let proposals = self.precognition_candidates();
        self.install_precognition_candidates(proposals);
    }

    // The shared gate can identify another form only in its settled material.
    // The field may select that same admitted suffix, never introduce one or
    // change the order used for manual navigation.
    fn continued_form_index(
        &self,
        partial: &str,
        proposals: &[ImeCandidateProposal],
        head_origin: Option<LiveCompletionOrigin>,
    ) -> Option<usize> {
        let fast = &self.composition.preedit_fast;
        let FormOffer::Continued(VisibleOffer {
            field,
            origin: Some(previous_origin),
        }) = fast.form_offer
        else {
            return None;
        };
        if field.after_letter() != OfferScope::current(self)
            || fast.token != partial
            || proposals.len() < 2
        {
            return None;
        }
        let shown = fast.target_surface()?;
        let ordinary = |p: &ImeCandidateProposal| {
            p.source == ImeCandidateSource::L2Completion
                && p.authority_order.is_some()
                && !p.is_replacement()
        };
        let head = proposals.first()?;
        if !ordinary(head) || shown.strip_prefix(partial)? != head.suffix {
            return None;
        }
        let current_origin = head_origin?;
        let input = self.precognition_input()?;
        let replacement = TypingCpu::continued_inflection(
            word_completion_request(&input)?,
            input.scene,
            shown,
            previous_origin,
            current_origin,
        )?;
        let suffix = replacement.strip_prefix(partial)?;
        if replacement == shown || suffix.is_empty() {
            return None;
        }
        proposals
            .iter()
            .position(|p| ordinary(p) && p.suffix == suffix)
    }

    fn install_precognition_candidates(&mut self, batch: impl Into<PrecognitionBatch>) {
        let PrecognitionBatch {
            proposals,
            head_origin,
        } = batch.into();
        self.composition.preedit_fast.retired_offer = None;
        self.composition.preedit_display_only_pending = false;
        let proposals = proposals
            .into_iter()
            .filter(|proposal| !proposal.is_replacement())
            .collect::<Vec<_>>();
        let partial = self.live_candidate_partial();
        let alternative = self.continued_form_index(&partial, &proposals, head_origin);
        self.composition.preedit_fast.installed_origin = head_origin;
        self.composition.preedit_replacement_targets = proposals
            .iter()
            .map(|proposal| proposal.replacement.clone())
            .collect();
        self.composition.preedit_candidates = proposals
            .into_iter()
            .map(|proposal| proposal.suffix)
            .collect();
        let fast = &mut self.composition.preedit_fast;
        self.composition.preedit_candidate_index = if let Some(index) = alternative {
            fast.form_offer = FormOffer::Fixed;
            index
        } else {
            if matches!(fast.form_offer, FormOffer::Continued(_)) {
                fast.form_offer = FormOffer::Idle;
            }
            stable_candidate_index(
                fast.target_surface(),
                &partial,
                &self.composition.preedit_candidates,
                &self.composition.preedit_replacement_targets,
            )
        };
        self.remember_selected_target(&partial);
    }

    pub(crate) fn finish_inline_frame(
        &mut self,
        result: fdo::Result<crate::hint_view::InlinePublication>,
    ) -> fdo::Result<bool> {
        if matches!(result, Ok(crate::hint_view::InlinePublication::Withheld)) {
            self.withdraw_competing_hint();
            self.composition.auxiliary_visible = false;
            return Ok(false);
        }
        self.finish_inline_hint_publication(result.map(|_| ()))?;
        Ok(true)
    }

    pub(crate) fn finish_inline_hint_publication(
        &mut self,
        result: fdo::Result<()>,
    ) -> fdo::Result<()> {
        if result.is_err() {
            self.withdraw_competing_hint();
        }
        result
    }

    fn clear_visible_precognition_candidates(&mut self) {
        self.composition.preedit_fast.installed_origin = None;
        self.composition.preedit_suffix.clear();
        self.composition.preedit_candidates.clear();
        self.composition.preedit_replacement_targets.clear();
        self.composition.preedit_candidate_index = 0;
        self.composition.preedit_display_only_pending = false;
    }

    fn mark_view_prediction_published(&mut self) {
        // A provisional frame may just shorten the last offer during refresh.
        // Do not start a fresh reading interval or consume the pending choice.
        if !self.composition.preedit_display_only_pending
            && self.composition.suggestion_display_visible()
            && self.composition.preedit_candidate_index == 0
            && !self.composition.preedit_candidates.is_empty()
            && !self.composition.preedit_suffix.is_empty()
        {
            let field = OfferScope::current(self);
            let fast = &mut self.composition.preedit_fast;
            if fast
                .target_surface()
                .and_then(|s| s.strip_prefix(fast.token.as_str()))
                == Some(self.composition.preedit_suffix.as_str())
            {
                let offer = VisibleOffer {
                    field,
                    origin: fast.installed_origin,
                };
                fast.form_offer.published(offer, Instant::now());
            }
        }
        let fast = &mut self.composition.preedit_fast;
        let (Some(first), Some(selected)) = (&mut fast.observed_prediction, &fast.target_surface)
        else {
            return;
        };
        if first.published_to_view {
            return;
        }
        // Up/Down can select another ending for the same prefix before
        // this first publication. Only the selected ending reached the view.
        if first.target_surface != *selected {
            first.target_surface.clone_from(selected);
        }
        first.published_to_view = true;
    }

    pub(crate) fn withdraw_competing_hint(&mut self) {
        self.clear_visible_precognition_candidates();
        let fast = &mut self.composition.preedit_fast;
        // A divergent next letter cannot decline an offer we withheld.
        fast.clear_target();
        if fast
            .observed_prediction
            .as_ref()
            .is_some_and(|p| !p.published_to_view)
        {
            fast.observed_prediction = None;
        }
    }

    async fn suppress_nonletter_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        self.cancel_precognition_display_generation();
        if self.composition.buffer.is_empty() {
            return self.clear_preedit(emitter).await;
        }
        self.clear_visible_precognition_candidates();
        let cursor = self
            .composition
            .cursor
            .min(self.composition.buffer.chars().count()) as u32;
        self.publish_preedit_payload(emitter, self.composition.buffer.clone(), cursor)
            .await
    }

    async fn begin_pending_precognition_refresh(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        background_supported: bool,
    ) -> fdo::Result<()> {
        if !completion_token_is_letters_only(&self.committed_tail.buffer) {
            return self.suppress_nonletter_precognition(emitter).await;
        }
        if self.defer_inactive_completion_until_release(emitter) {
            return Ok(());
        }
        if self.gnome_terminal_awaits_cell() {
            // Keep the old surface stationary and inert until the refreshed
            // proposals can replace or withdraw it without a per-key blink.
            self.clear_visible_precognition_candidates();
            self.composition.preedit_display_only_pending = true;
            return Ok(());
        }
        let matching_suffix = background_supported
            .then(|| self.matching_target_suffix())
            .flatten();
        let inert_suffix = (background_supported
            && !self.gnome_terminal_suffix_view()
            && matching_suffix.is_none()
            && self.composition.preedit_fast.target_surface().is_none()
            && self.composition.suggestion_display_visible())
        .then(|| self.composition.preedit_suffix.clone())
        .filter(|suffix| !suffix.is_empty());
        self.clear_visible_precognition_candidates();
        let Some(retained_suffix) = matching_suffix.as_ref().or(inert_suffix.as_ref()) else {
            return self.clear_preedit(emitter).await;
        };
        self.composition.preedit_display_only_pending = true;
        self.composition.preedit_suffix.clone_from(retained_suffix);
        if !self.composition.suggestion_display_visible() {
            return Ok(());
        }
        if matching_suffix.is_none() {
            trace::record(format!(
                r#"{{"kind":"ibus_precognition_display","stage":"retained_inert","chars":{}}}"#,
                self.composition.preedit_suffix.chars().count()
            ));
            return Ok(());
        }
        let (preedit_text, cursor_pos) = self.inactive_preedit_payload();
        self.publish_precognition_payload(emitter, preedit_text, cursor_pos)
            .await?;
        trace::record(format!(
            r#"{{"kind":"ibus_precognition_display","stage":"retained_shortened","chars":{}}}"#,
            self.composition.preedit_suffix.chars().count()
        ));
        Ok(())
    }

    fn matching_target_suffix(&self) -> Option<String> {
        let partial = self.live_candidate_partial();
        self.composition
            .preedit_fast
            .target_surface()
            .and_then(|target| target.strip_prefix(&partial))
            .filter(|suffix| !suffix.is_empty())
            .map(|suffix| self.visible_case_completion_suffix(suffix.to_owned()))
    }

    fn schedule_background_precognition(
        &self,
        emitter: &mut EngineOutput<'_, '_>,
        identity: Option<InputFrameIdentity>,
    ) -> bool {
        let Some(identity) = identity else {
            super::precognition_worker::cancel();
            return false;
        };
        if !self.precognition_computation_identity_matches(&identity) {
            super::precognition_worker::cancel();
            return false;
        }
        if !self.precognition_display_ready() {
            super::precognition_worker::cancel();
            return false;
        }
        let Some(input) = self.precognition_input() else {
            super::precognition_worker::cancel();
            return false;
        };
        let Some(connection) = emitter.connection() else {
            super::precognition_worker::cancel();
            return false;
        };
        #[cfg(test)]
        self.composition
            .precognition_schedule_count
            .fetch_add(1, Ordering::SeqCst);
        super::precognition_worker::schedule(PrecognitionWork {
            identity,
            input,
            connection: connection.clone(),
            scheduled_at: Instant::now(),
        });
        true
    }

    pub(super) fn schedule_settled_owned_preedit_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        identity: &InputFrameIdentity,
    ) {
        if self.composition.legacy_word_preedit_active {
            // Callback settlement may advance the admission token after the
            // initial visible preedit publication. Schedule display from the
            // settled frame, as Space prefetch already does for this word.
            self.composition.preedit_display_only_pending =
                self.schedule_background_precognition(emitter, Some(identity.clone()));
        }
    }

    fn precognition_display_ready(&self) -> bool {
        self.live_candidate_partial().chars().count() >= PREEDIT_VISIBLE_PREFIX_MIN_CHARS
    }

    pub(crate) fn precognition_identity_matches(&self, expected: &InputFrameIdentity) -> bool {
        if expected.display_suffix_token.is_some() {
            self.input_frame_authority_matches(expected)
                && self.capture_observed_suffix_display_frame().as_ref() == Some(expected)
        } else if expected.space_autocorrect_suffix_token.is_some()
            && self.exact_owned_legacy_preedit_is_current()
        {
            // An owned live composition already has an exact local surface.
            // It may display a suggestion while its start is UnknownStart;
            // this does not create any new Space or committed-text authority.
            self.input_frame_authority_matches(expected)
                && self.capture_space_autocorrect_frame_identity().as_ref() == Some(expected)
        } else {
            self.input_frame_identity_matches(expected)
        }
    }

    fn precognition_computation_identity_matches(&self, expected: &InputFrameIdentity) -> bool {
        self.precognition_identity_matches(expected)
            || self.capture_pending_reset_readout_frame().as_ref() == Some(expected)
    }

    pub(super) fn capture_observed_suffix_display_frame(&self) -> Option<InputFrameIdentity> {
        if !self.context_observed_suffix_readout_is_current() {
            return None;
        }
        let mut identity = self.capture_word_frame_identity()?;
        identity.display_suffix_token = Some(self.live_context_token()?);
        Some(identity)
    }

    pub(super) fn capture_pending_reset_readout_frame(&self) -> Option<InputFrameIdentity> {
        if !self.context_reset_rereceipt_computation_allowed() {
            return None;
        }
        let mut identity = self.capture_word_frame_identity()?;
        identity.display_suffix_token = Some(self.live_context_token()?);
        Some(identity)
    }

    pub(super) async fn refresh_observed_suffix_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<()> {
        if self.atomic.active || !self.composition.buffer.is_empty() {
            return Ok(());
        }
        if self.context_word_is_known() {
            // Actual surrounding text may add pair provenance while a display
            // result waits for release. Requeue against that current identity;
            // retaining the old frame would discard the result at release.
            if self.composition.preedit_display_only_pending
                && self.exact_managed_surrounding_word_is_current()
            {
                let frame = self.capture_input_frame_identity();
                return self
                    .refresh_precognition_after_visible_input(emitter, frame)
                    .await;
            }
            return Ok(());
        }
        let frame = self.capture_observed_suffix_display_frame();
        if frame.is_none() {
            if let Some(pending) = self.capture_pending_reset_readout_frame() {
                self.begin_pending_precognition_refresh(emitter, true)
                    .await?;
                // Keep the existing pending latch: Alt before publication must
                // retire this work and may not accept a later receipt's hint.
                let scheduled = self.schedule_background_precognition(emitter, Some(pending));
                self.composition.preedit_display_only_pending = scheduled;
                if !scheduled {
                    self.clear_preedit(emitter).await?;
                }
                return Ok(());
            }
            if self.composition.preedit_display_only_pending
                && self.composition.suggestion_display_visible()
                && !self.composition.preedit_suffix.is_empty()
            {
                return self.begin_pending_precognition_refresh(emitter, true).await;
            }
        } else if self.context_reset_rereceipt_exact_manual_handoff_allowed()
            && self.precognition_display_ready()
        {
            if let Some(proposals) = self
                .precognition_input()
                .as_ref()
                .and_then(cached_precognition_candidates)
            {
                if frame
                    .as_ref()
                    .is_some_and(|identity| self.precognition_identity_matches(identity))
                {
                    self.cancel_precognition_display_generation();
                    return self
                        .apply_background_precognition(emitter, proposals)
                        .await
                        .map(|_| ());
                }
            }
        }
        self.refresh_precognition_after_visible_input(emitter, frame)
            .await
    }

    pub(super) fn capture_input_frame_identity(&self) -> Option<InputFrameIdentity> {
        if !self.context_word_is_known() {
            return None;
        }
        self.capture_word_frame_identity()
    }

    pub(super) fn has_unfinished_us_managed_input(&self) -> bool {
        self.client_context.factory_engine_profile
            == lay::exact_layout_authority::FactoryEngineProfile::UsQwerty
            && !self.layout_gesture.layout_is_ru
            && !self.atomic.active
            && self.composition.word_input_mode == Some(crate::engine::WordInputMode::ManagedCommit)
            && self.committed_tail.last_input_at.is_some()
            && !self.committed_tail.buffer.ends_with(char::is_whitespace)
    }

    pub(super) fn capture_space_autocorrect_frame_identity(&self) -> Option<InputFrameIdentity> {
        let capture_space_word = || {
            // A local unfinished US word can outlive its display cache. The
            // complete-word permission below is still mandatory; completion
            // frames and reverse-layout activity keep their existing rule.
            self.capture_word_frame_identity_with_input_activity(
                self.live_completion_input_is_active() || self.has_unfinished_us_managed_input(),
            )
        };
        if self.context_word_is_known() {
            return capture_space_word();
        }
        if let Some(witness_identity) = self.native_word_preparation_identity() {
            let mut identity = capture_space_word()?;
            identity.space_autocorrect_managed_start_identity = Some(witness_identity);
            return Some(identity);
        }
        let exact_native_suffix =
            self.uses_native_terminal_input() && self.context_observed_suffix_is_exact_current();
        let exact_marked_suffix = self.exact_marked_surrounding_suffix_is_current();
        let exact_managed_surrounding = self.exact_managed_surrounding_word_is_current();
        let exact_managed_start = self.managed_word_start_is_current();
        if !exact_native_suffix
            && !exact_marked_suffix
            && !self.exact_owned_legacy_preedit_is_current()
            && !exact_managed_surrounding
            && !exact_managed_start
        {
            return None;
        }
        let mut identity = capture_space_word()?;
        if exact_managed_surrounding && !exact_native_suffix && !exact_marked_suffix {
            identity.space_autocorrect_surrounding_revision =
                Some(self.client_context.surrounding_observation_revision);
            return Some(identity);
        }
        if exact_managed_start && !exact_native_suffix && !exact_marked_suffix {
            identity.space_autocorrect_managed_start_identity = self
                .client_context
                .managed_word_start
                .as_ref()
                .map(|witness| witness.identity);
            return Some(identity);
        }
        identity.space_autocorrect_suffix_token = Some(
            exact_marked_suffix
                .then(|| self.context_reset_rereceipt_space_identity_token())
                .flatten()
                .or_else(|| self.live_context_token())?,
        );
        Some(identity)
    }

    pub(super) fn capture_pending_reset_space_frame(&self) -> Option<InputFrameIdentity> {
        if !self.client_context.exact_surrounding_refresh_available
            || !self.client_context.surrounding_text_supported
            || !self.context_reset_rereceipt_computation_allowed()
            || !self.composition.buffer.is_empty()
        {
            return None;
        }
        let mut identity = self.capture_word_frame_identity()?;
        identity.space_autocorrect_suffix_token =
            Some(self.context_reset_rereceipt_space_identity_token()?);
        Some(identity)
    }

    pub(super) fn exact_owned_legacy_preedit_is_current(&self) -> bool {
        self.composition.legacy_word_preedit_active
            && !self.composition.buffer.is_empty()
            && self.last_tail_token_text() == self.composition.buffer
    }

    fn capture_word_frame_identity(&self) -> Option<InputFrameIdentity> {
        self.capture_word_frame_identity_with_input_activity(self.live_completion_input_is_active())
    }

    fn capture_word_frame_identity_with_input_activity(
        &self,
        active_input: bool,
    ) -> Option<InputFrameIdentity> {
        let committed_tail = self.committed_tail.buffer.clone();
        let trimmed_tail = committed_tail.trim_end();
        if trimmed_tail.is_empty() {
            return None;
        }
        let fallback_token = self.last_tail_token_text();
        let (context_prefix, observed_token) =
            self.live_word_readout_input(trimmed_tail).or_else(|| {
                (!fallback_token.is_empty()).then(|| {
                    let context = trimmed_tail
                        .strip_suffix(fallback_token.as_str())
                        .unwrap_or_default();
                    (context, fallback_token.as_str())
                })
            })?;
        let context_prefix = context_prefix.to_string();
        let observed_token = observed_token.to_string();
        let source_scalar_count = u32::try_from(observed_token.chars().count()).ok()?;
        let identity = InputFrameIdentity::new_authoritative(
            self.path.clone(),
            self.client_context.focus_receipt.clone(),
            self.committed_tail.epoch,
            committed_tail,
            context_prefix.clone(),
            observed_token.clone(),
            active_input,
            self.layout_gesture.layout_is_ru,
            self.client_context.factory_engine_profile,
            self.output_capability_fingerprint(),
            &self.config,
        );
        let (caret_scalar, preedit, preedit_cursor_scalar) = if self.composition.buffer.is_empty() {
            (source_scalar_count, String::new(), 0)
        } else {
            if self.composition.buffer.as_bytes() != observed_token.as_bytes() {
                return Some(identity);
            }
            let cursor = u32::try_from(
                self.composition
                    .cursor
                    .min(self.composition.buffer.chars().count()),
            )
            .ok()?;
            (cursor, self.composition.buffer.clone(), cursor)
        };
        let coordinates = lay::lexical_authority_frame::LexicalAuthorityCoordinatesV1::new(
            self.client_context.runtime_owner_lease_identity,
            [
                self.client_context.runtime_owner_lease_identity,
                self.committed_tail.epoch.max(1),
            ],
            self.client_context.focus_serial,
            observed_token.clone(),
            context_prefix.clone(),
            caret_scalar,
            (caret_scalar, caret_scalar),
            preedit,
            preedit_cursor_scalar,
            self.layout_gesture.layout_generation,
            identity.config.identity_fingerprint(),
        );
        let mut identity = identity.with_lexical_coordinates(coordinates);
        identity.space_boundary_pair = self.capture_space_boundary_pair_scope();
        Some(identity)
    }

    pub(super) fn input_frame_authority_matches(&self, expected: &InputFrameIdentity) -> bool {
        self.input_frame_local_authority_matches(expected)
            && self
                .shared
                .lock()
                .is_ok_and(|state| state.active_path.as_deref() == Some(self.path.as_str()))
    }

    pub(super) fn input_frame_local_authority_matches(
        &self,
        expected: &InputFrameIdentity,
    ) -> bool {
        self.path == expected.path
            && self.client_context.focus_receipt == expected.focus_receipt
            && self.client_context.focus_serial == expected.lexical_coordinates.as_ref().map_or(
                self.client_context.focus_serial,
                lay::lexical_authority_frame::LexicalAuthorityCoordinatesV1::focus_serial,
            )
            && self.client_context.runtime_owner_lease_identity
                == expected.lexical_coordinates.as_ref().map_or(
                    self.client_context.runtime_owner_lease_identity,
                    lay::lexical_authority_frame::LexicalAuthorityCoordinatesV1::runtime_owner_lease_identity,
                )
            && self.committed_tail.epoch == expected.tail_epoch
            && self.committed_tail.buffer == expected.committed_tail
            && self.layout_gesture.layout_is_ru == expected.active_layout_is_ru
            && expected.lexical_coordinates.as_ref().is_none_or(|coordinates| {
                coordinates.layout_generation() == self.layout_gesture.layout_generation
            })
            && self.client_context.factory_engine_profile == expected.factory_engine_profile
            && self.output_capability_fingerprint() == expected.output_capability_fingerprint
            && expected.config_matches(&self.config)
    }

    fn output_capability_fingerprint(&self) -> u64 {
        let mut fingerprint = 0xcbf2_9ce4_8422_2325_u64;
        for byte in self
            .client_context
            .cursor_cell_width
            .to_le_bytes()
            .into_iter()
            .chain([u8::from(self.client_context.surrounding_text_supported)])
            .chain([u8::from(self.client_context.managed_input)])
            .chain([u8::from(self.atomic.active)])
        {
            fingerprint ^= u64::from(byte);
            fingerprint = fingerprint.wrapping_mul(0x100_0000_01b3);
        }
        fingerprint
    }

    pub(super) fn input_frame_identity_matches(&self, expected: &InputFrameIdentity) -> bool {
        self.input_frame_authority_matches(expected)
            && self
                .capture_input_frame_identity()
                .as_ref()
                .is_some_and(|current| current == expected)
    }

    pub(crate) async fn apply_background_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        proposals: impl Into<PrecognitionBatch>,
    ) -> fdo::Result<bool> {
        if !completion_token_is_letters_only(&self.committed_tail.buffer) {
            return self
                .suppress_nonletter_precognition(emitter)
                .await
                .map(|_| true);
        }
        if self.defer_inactive_completion_until_release(emitter) {
            return Ok(false);
        }
        let mut projected = self.clone();
        projected.context_bridge_token = None;
        projected.install_precognition_candidates(proposals);
        let publication = if projected.composition.buffer.is_empty() {
            if let Some(candidate) = projected
                .composition
                .preedit_candidates
                .get(projected.composition.preedit_candidate_index)
                .cloned()
            {
                projected.composition.preedit_suffix =
                    projected.visible_case_completion_suffix(candidate);
                let (preedit_text, cursor_pos) = projected.inactive_preedit_payload();
                projected
                    .publish_precognition_payload(emitter, preedit_text, cursor_pos)
                    .await
            } else {
                projected.clear_preedit(emitter).await
            }
        } else if projected.composition.preedit_candidates.is_empty() {
            projected.composition.preedit_suffix.clear();
            let cursor_pos = projected
                .composition
                .cursor
                .min(projected.composition.buffer.chars().count())
                as u32;
            projected
                .publish_preedit_payload(emitter, projected.composition.buffer.clone(), cursor_pos)
                .await
        } else {
            let (text, cursor_pos) = projected.composition_preedit_payload();
            projected
                .publish_precognition_payload(emitter, text, cursor_pos)
                .await
        };
        if let Err(error) = publication {
            if emitter.supports_auxiliary_text() {
                // Successful legacy display effects survive a later signal
                // failure. Keep their visibility for cleanup, but revoke all
                // candidates. An old pending hint remains display-only.
                let pending_suffix = (self.composition.preedit_display_only_pending
                    && projected.composition.suggestion_display_visible())
                .then(|| self.composition.preedit_suffix.clone());
                self.composition.preedit_visible = projected.composition.preedit_visible;
                self.composition.auxiliary_visible = projected.composition.auxiliary_visible;
                self.clear_visible_precognition_candidates();
                if let Some(suffix) = pending_suffix {
                    self.composition.preedit_suffix = suffix;
                    self.composition.preedit_display_only_pending = true;
                }
            }
            return Err(error);
        }
        *self = projected;
        #[cfg(test)]
        self.composition
            .precognition_apply_count
            .fetch_add(1, Ordering::SeqCst);
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn reset_precognition_causal_counts(&self) {
        self.composition
            .precognition_schedule_count
            .store(0, Ordering::SeqCst);
        self.composition
            .precognition_apply_count
            .store(0, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn precognition_causal_counts(&self) -> (usize, usize) {
        (
            self.composition
                .precognition_schedule_count
                .load(Ordering::SeqCst),
            self.composition
                .precognition_apply_count
                .load(Ordering::SeqCst),
        )
    }

    pub(super) fn cycle_precognition_candidate(&mut self, step: isize) -> bool {
        self.advance_precognition_candidate(step)
    }

    pub(super) async fn retire_pending_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        if !self.composition.preedit_display_only_pending {
            return Ok(false);
        }
        self.cancel_precognition_display_generation();
        self.withdraw_competing_hint();
        if self.composition.buffer.is_empty() {
            self.clear_preedit(emitter).await?;
        } else {
            let cursor_pos = self
                .composition
                .cursor
                .min(self.composition.buffer.chars().count()) as u32;
            self.publish_preedit_payload(emitter, self.composition.buffer.clone(), cursor_pos)
                .await?;
        }
        Ok(true)
    }

    pub(crate) async fn retire_late_precognition(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
    ) -> fdo::Result<bool> {
        self.retire_pending_precognition(emitter).await
    }

    fn advance_precognition_candidate(&mut self, step: isize) -> bool {
        let len = self.composition.preedit_candidates.len();
        if len < 2 {
            return false;
        }
        let len = len as isize;
        self.composition.preedit_fast.form_offer = FormOffer::Fixed;
        self.composition.preedit_candidate_index =
            (self.composition.preedit_candidate_index as isize + step).rem_euclid(len) as usize;
        let partial = self.live_candidate_partial();
        self.remember_selected_target(&partial);
        true
    }

    fn remember_selected_target(&mut self, partial: &str) {
        let target = self
            .selected_precognition_replacement()
            .map(ToOwned::to_owned)
            .or_else(|| {
                self.composition
                    .preedit_candidates
                    .get(self.composition.preedit_candidate_index)
                    .map(|suffix| format!("{partial}{suffix}"))
            });
        self.composition
            .preedit_fast
            .observe_prediction_target(partial, target.clone());
        self.composition.preedit_fast.remember_target(target);
    }

    fn live_candidate_partial(&self) -> String {
        self.live_word_readout_input(self.committed_tail.buffer.trim_end())
            .map(|(_, token)| token.to_lowercase())
            .unwrap_or_default()
    }

    /// A remembered target can outlive the displayed list while a new frame
    /// is pending. Revoke both on a material change to the request policy.
    pub(crate) fn retire_changed_prediction(&mut self, previous: &lay::config::LayConfig) -> bool {
        if self.composition.preedit_candidates.is_empty()
            && self.composition.preedit_suffix.is_empty()
            && !self.composition.preedit_display_only_pending
            && self.composition.preedit_fast.target_surface().is_none()
        {
            return false;
        }
        let same_policy = previous.active_correction_safety()
            == self.config.active_correction_safety()
            && previous.active_nanda_precognition() == self.config.active_nanda_precognition();
        if same_policy {
            return false;
        }
        self.clear_preedit_completion_state();
        true
    }

    /// A legacy literal CommitText will move an inline suffix to a new
    /// prefix. Hide the old surface while it still belongs to this field.
    pub(super) fn capture_managed_inline_suffix_before_literal(
        &self,
        emitter: &EngineOutput<'_, '_>,
    ) -> Option<InputFrameIdentity> {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Gnome
            || !emitter.is_legacy()
            || self.atomic.active
            || self.context_handoff_sealed
            || self.uses_native_terminal_input()
            || !self.client_context.preedit_text_supported
            || !self.composition.buffer.is_empty()
            || !self.composition.preedit_visible
            || self.composition.auxiliary_visible
            || self.composition.preedit_suffix.is_empty()
            || !self.current_external_snapshot_agrees_with_owned_tail()
        {
            return None;
        }
        self.capture_observed_suffix_display_frame()
            .or_else(|| self.capture_input_frame_identity())
            .filter(|frame| self.precognition_identity_matches(frame))
    }

    /// Withdraw only the channel that contained the previous suffix.
    pub(super) async fn withdraw_retired_prediction(
        &mut self,
        emitter: &mut EngineOutput<'_, '_>,
        current: impl Fn(&Self) -> bool,
    ) -> fdo::Result<()> {
        if !self.preedit_clear_needed()
            || !emitter.is_legacy()
            || self.context_handoff_sealed
            || !self.content_allows_text_assistance()
            || !current(self)
        {
            return Ok(());
        }
        if self.composition.auxiliary_visible {
            // The owned text, if any, was already sent without the suffix.
            self.publish_auxiliary_hint(emitter, String::new()).await?;
        } else if self.composition.buffer.is_empty() {
            self.clear_visible_composition(emitter, current).await?;
        } else if self.exact_owned_legacy_preedit_is_current() {
            // Inline IBus preedit is one payload. Keep only the exact owned text.
            let cursor = self
                .composition
                .cursor
                .min(self.composition.buffer.chars().count()) as u32;
            self.publish_preedit_payload(emitter, self.composition.buffer.clone(), cursor)
                .await?;
        } else {
            return Ok(());
        }
        // A stale stamp or failed publication must leave the retry intact.
        self.composition.preedit_fast.retired_offer = None;
        Ok(())
    }

    fn precognition_input(&self) -> Option<PrecognitionInput> {
        // The payload can display a suffix only at the end of the composition.
        // Do not keep a hidden candidate that a subsequent Tab could accept.
        if !self.precognition_preedit_enabled()
            || !self.composition.buffer.is_empty()
                && self.composition.cursor != self.composition.buffer.chars().count()
            || self.composition.buffer.is_empty()
                && self.committed_tail.buffer.ends_with(char::is_whitespace)
        {
            return None;
        }
        if self.composition.buffer.is_empty()
            && self
                .committed_tail
                .buffer
                .trim_end()
                .chars()
                .last()
                .is_some_and(is_hard_precognition_boundary)
            && !self
                .composition
                .preedit_fast
                .is_ascii_live_candidate_token()
        {
            return None;
        }
        let tail = self.committed_tail.buffer.clone();
        if !completion_token_is_letters_only(&tail) {
            return None;
        }
        let (context_prefix, partial) = {
            let trimmed = tail.trim_end();
            if is_command_like_long_tail(trimmed) {
                return None;
            }
            let (context_prefix, partial) = self.live_word_readout_input(trimmed)?;
            (context_prefix.to_string(), partial.to_lowercase())
        };
        if partial.is_empty() {
            return None;
        }
        Some(PrecognitionInput {
            tail,
            context_prefix,
            partial,
            scene: if self.has_proven_terminal_input() {
                lay::typing_cpu::LiveCompletionScene::Terminal
            } else {
                lay::typing_cpu::LiveCompletionScene::General
            },
            max_suffix_chars: self.precognition_max_suffix_chars(),
            active_composition: self.live_completion_input_is_active(),
            correction_safety: self.config.active_correction_safety(),
            declined_target_surfaces: self
                .composition
                .preedit_fast
                .declined_target_surfaces
                .clone(),
        })
    }

    fn precognition_candidates(&self) -> PrecognitionBatch {
        self.precognition_input()
            .map(|input| materialize_precognition_candidates(&input))
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn precognition_suffix_candidates(&self) -> Vec<String> {
        self.precognition_candidates()
            .proposals
            .into_iter()
            .filter(|proposal| !proposal.is_replacement())
            .map(|proposal| proposal.suffix)
            .collect()
    }

    fn precognition_max_suffix_chars(&self) -> usize {
        match self.config.active_correction_safety() {
            lay::config::CorrectionSafety::Strict => 3,
            lay::config::CorrectionSafety::Normal => 16,
            lay::config::CorrectionSafety::Experimental => 24,
        }
    }

    fn precognition_preedit_enabled(&self) -> bool {
        self.config.active_nanda_precognition() && self.content_allows_text_assistance()
    }

    pub(super) fn push_tail_char(&mut self, ch: char) {
        self.client_context.surrounding_text_snapshot = None;
        self.append_tail_mirror_char(ch);
    }

    pub(super) fn push_owned_preedit_tail_char(&mut self, ch: char) {
        // The existing composition owner has not changed the client document.
        // Keep its actual raw observation inert while only the mirror changes.
        self.append_tail_mirror_char(ch);
    }

    fn append_tail_mirror_char(&mut self, ch: char) {
        self.committed_tail.observed_boundary_source = None;
        if self.content_is_sensitive() {
            self.close_committed_tail_field();
            return;
        }
        let is_boundary = ch.is_whitespace()
            || is_hard_precognition_boundary(ch)
                && !self
                    .composition
                    .preedit_fast
                    .ascii_layout_symbol_continues_token(ch);
        let tail_before_boundary = is_boundary.then(|| self.committed_tail.buffer.clone());
        // Whitespace resets the fast preedit state. Preserve the prediction
        // first so the boundary can turn it into supervised feedback.
        let prediction_before_boundary = is_boundary
            .then(|| self.composition.preedit_fast.observed_prediction.clone())
            .flatten();
        if is_boundary {
            self.client_context.managed_word_start = None;
        }
        self.committed_tail.buffer.push(ch);
        self.composition
            .preedit_fast
            .push_at(ch, self.context_callback_entered);
        self.committed_tail.last_input_at = Some(Instant::now());
        if is_boundary {
            let completion_edit_finalized = tail_before_boundary
                .as_deref()
                .is_some_and(|tail| self.finalize_pending_ime_completion_edit(tail));
            if let Some(tail_before_boundary) = tail_before_boundary.as_deref() {
                if !completion_edit_finalized {
                    self.record_precognition_outcome_at_boundary(
                        tail_before_boundary,
                        prediction_before_boundary.as_ref(),
                    );
                }
            }
            self.close_precognition_word_boundary();
            if ch.is_whitespace() {
                self.composition.word_input_mode = None;
            }
        }
        // The ordinary-word length must describe the bounded tail that will
        // actually be published. Refreshing before this trim can leave a guard
        // one character longer than the retained token at the limit.
        trim_tail_buffer(&mut self.committed_tail.buffer);
        if is_boundary {
            self.retire_current_word_autocorrect_suppression();
        } else {
            self.refresh_current_word_autocorrect_suppression();
        }
        if !self.publish_tail_handoff() {
            self.composition.preedit_fast.form_offer.forget();
        }
    }

    fn record_precognition_outcome_at_boundary(
        &self,
        tail_before_boundary: &str,
        prediction_before_boundary: Option<&ObservedPrediction>,
    ) {
        if !self.context_word_is_known() || !self.content_allows_personalization() {
            return;
        }
        let Some((prefix, observed_word)) = self.live_word_readout_input(tail_before_boundary)
        else {
            return;
        };
        let observed_word = observed_word.to_lowercase();
        let context = lay::nanda_wave::llmwave::tokenize(prefix);
        let fallback_prediction;
        let prediction = if let Some(prediction) = prediction_before_boundary {
            prediction
        } else {
            let suffix = self.selected_visible_completion_suffix();
            // With no earlier proposal, an empty suffix would turn the
            // user's own word into its own confirmed prediction.
            if suffix.is_empty() {
                return;
            }
            let Some((_, target_surface)) =
                preedit_suffix_context_and_word(tail_before_boundary, &suffix)
            else {
                return;
            };
            let typed_prefix = target_surface
                .strip_suffix(&suffix)
                .unwrap_or(&observed_word)
                .to_lowercase();
            fallback_prediction = ObservedPrediction {
                typed_prefix: typed_prefix.into_boxed_str(),
                target_surface,
                published_to_view: false,
            };
            &fallback_prediction
        };
        let predicted_word = prediction.target_surface.to_lowercase();
        let typed_prefix = prediction.typed_prefix.to_lowercase();
        if predicted_word.is_empty() || typed_prefix.is_empty() {
            return;
        }
        let outcome = observed_prediction_outcome(
            &typed_prefix,
            &predicted_word,
            &observed_word,
            lay::typing_cpu::TypingCpu::learning_target_is_attested(&observed_word),
        );
        match outcome {
            ObservedPredictionOutcome::ConfirmedAttested => {
                lay::typing_cpu::TypingCpu::record_confirmed_completion_prediction(
                    &context.join(" "),
                    &predicted_word,
                );
            }
            ObservedPredictionOutcome::EndingChanged => {
                lay::typing_cpu::TypingCpu::record_edited_completion(
                    &context.join(" "),
                    &typed_prefix,
                    &predicted_word,
                    &observed_word,
                );
            }
            ObservedPredictionOutcome::DivergedAfterPrefix
            | ObservedPredictionOutcome::MatchedUnattested
            | ObservedPredictionOutcome::Censored => {
                // Absence of Tab and an unrelated continuation are censored.
                // Neither is evidence against the lemma or visible suggestion.
            }
        }
        let status = outcome.trace_status();
        trace::record(format!(
            r#"{{"kind":"ibus_prediction_outcome","status":{},"typed_prefix":{},"suggested":{},"final":{}}}"#,
            serde_json::to_string(status).unwrap_or_else(|_| "\"rejected_censored\"".to_string()),
            serde_json::to_string(&typed_prefix).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(&predicted_word).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(&observed_word).unwrap_or_else(|_| "\"\"".to_string()),
        ));
    }
}

fn candidate_index_for_target(
    previous_target: &str,
    partial: &str,
    candidates: &[String],
    replacements: &[Option<String>],
) -> Option<usize> {
    if let Some(index) = replacements.iter().position(|replacement| {
        replacement
            .as_deref()
            .is_some_and(|replacement| replacement == previous_target)
    }) {
        return Some(index);
    }
    let expected_suffix = previous_target.strip_prefix(partial)?;
    candidates
        .iter()
        .position(|candidate| candidate == expected_suffix)
}

fn stable_candidate_index(
    previous_target: Option<&str>,
    partial: &str,
    candidates: &[String],
    replacements: &[Option<String>],
) -> usize {
    previous_target
        .and_then(|target| candidate_index_for_target(target, partial, candidates, replacements))
        .unwrap_or(0)
}

#[cfg(test)]
fn push_unique_ru_known_suffix(
    candidates: &mut Vec<String>,
    partial: &str,
    word: &str,
    suffix: Option<String>,
) {
    let Some(suffix) = suffix else {
        return;
    };
    if suffix.is_empty() || candidates.iter().any(|candidate| candidate == &suffix) {
        return;
    }
    let single_cyrillic =
        suffix.chars().count() == 1 && suffix.chars().all(|ch| matches!(ch, 'а'..='я' | 'ё'));
    let strong_single_letter_completion = single_cyrillic
        && partial.chars().count() >= 3
        && !is_ime_complete_russian_word(partial)
        && is_ime_candidate_russian_word(word);
    if strong_single_letter_completion || is_allowed_visible_completion_suffix(&suffix) {
        candidates.push(suffix);
    }
}

#[cfg(test)]
fn is_ime_complete_russian_word(word: &str) -> bool {
    lay::lexicon::is_common_ru_word(word)
        || (word.chars().count() >= 5 && lay::russian_lexicon::is_known_russian_word_or_form(word))
}

#[cfg(test)]
fn is_ime_candidate_russian_word(word: &str) -> bool {
    lay::lexicon::is_common_ru_word(word)
        || lay::russian_lexicon::is_known_russian_word_or_form(word)
}

pub(super) fn trim_tail_buffer(buffer: &mut String) {
    trim_tail_buffer_to(buffer, PREEDIT_TAIL_LIMIT);
}

fn trim_tail_buffer_to(buffer: &mut String, limit: usize) {
    let chars = buffer.chars().count();
    if chars <= limit {
        return;
    }
    let skip = chars - limit;
    let byte_idx = buffer
        .char_indices()
        .nth(skip)
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    buffer.drain(..byte_idx);
}

fn is_hard_precognition_boundary(ch: char) -> bool {
    matches!(
        ch,
        '.' | ',' | '!' | '?' | ':' | ';' | ')' | ']' | '}' | '…'
    )
}

fn completion_token_is_letters_only(tail: &str) -> bool {
    tail.rsplit(char::is_whitespace)
        .next()
        .is_some_and(|token| !token.is_empty() && token.chars().all(char::is_alphabetic))
}

#[cfg(test)]
#[path = "preedit/tests.rs"]
mod tests;
