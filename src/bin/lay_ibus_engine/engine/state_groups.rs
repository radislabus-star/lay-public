use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
#[cfg(test)]
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::super::preedit::PreeditFastState;
use super::super::protocol::AutocorrectSuppression;
use super::types::{DeferredLayoutAction, DeferredLearningAction};
use super::types::{
    InputFrameIdentity, PendingImeCompletionLearning, PendingVisiblePostcondition,
    RecentCommittedTailReplace, WordInputMode,
};

#[derive(Clone)]
pub(crate) struct StockObservedBoundarySource {
    pub(crate) focus_serial: u64,
    pub(crate) runtime_owner_lease_identity: u64,
    pub(crate) tail_epoch: u64,
    pub(crate) observation_revision: u64,
    pub(crate) tail: String,
    pub(crate) observed_external_prefix: Option<String>,
}

#[derive(Clone)]
pub(crate) struct CommittedTailState {
    pub(crate) buffer: String,
    pub(crate) epoch: u64,
    pub(crate) last_commit_at: Option<Instant>,
    /// Exact pre-boundary client text followed by our successful local Space.
    /// Source for the existing manual handoff only, never a delivery receipt.
    pub(crate) observed_boundary_source: Option<StockObservedBoundarySource>,
    pub(crate) last_input_at: Option<Instant>,
    pub(crate) recent_replace: Option<RecentCommittedTailReplace>,
    pub(crate) pending_visible_postcondition: Option<PendingVisiblePostcondition>,
    pub(crate) pending_completion_learning: Option<PendingImeCompletionLearning>,
    pub(crate) autocorrect_suppression: Option<AutocorrectSuppression>,
}

impl CommittedTailState {
    pub(crate) fn new(buffer: String, epoch: u64) -> Self {
        Self {
            buffer,
            epoch,
            last_commit_at: None,
            observed_boundary_source: None,
            last_input_at: None,
            recent_replace: None,
            pending_visible_postcondition: None,
            pending_completion_learning: None,
            autocorrect_suppression: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct PendingActivationLiteralInput {
    pub(crate) receipt: crate::context_admission::PendingLiteralInputReceipt,
    pub(crate) focus_serial: u64,
    /// Some only while the entire bounded tail consists of uninterrupted,
    /// authenticated local input beginning with this acquisition's first key.
    pub(crate) observed_tail_epoch: Option<u64>,
}

#[derive(Clone, Default)]
pub(crate) struct CompositionState {
    pub(crate) buffer: String,
    pub(crate) cursor: usize,
    /// The unfinished word is owned as legacy IBus preedit, so its boundary
    /// may commit a verified replacement without editing application text.
    pub(crate) legacy_word_preedit_active: bool,
    /// Single-use prompt to check the client after a passive horizontal move.
    /// A new tail epoch invalidates it. No client text is retained.
    pub(crate) preedit_cursor_epoch: Option<u64>,
    /// Negative evidence only, replaced on each legacy preedit start.
    pub(crate) legacy_preedit_joins_word: bool,
    /// Already-consumed literal input, bound to its still-pending acquisition
    /// and local focus serial. This is preservation evidence, not edit authority.
    pub(crate) pending_activation_preedit: Option<PendingActivationLiteralInput>,
    /// Exact observed start transferred before this uncommitted word's first
    /// key clears the surrounding snapshot. It grants append-only acceptance
    /// only in the same current owner and uninterrupted local input chain.
    pub(crate) legacy_preedit_start_boundary:
        Option<crate::window_interaction::ManagedWordStartWitness>,
    pub(crate) preedit_visible: bool,
    /// Candidate panel visibility is display state, never composition ownership.
    pub(crate) auxiliary_visible: bool,
    pub(crate) preedit_suffix: String,
    pub(crate) preedit_candidates: Vec<String>,
    pub(crate) preedit_replacement_targets: Vec<Option<String>>,
    pub(crate) preedit_candidate_index: usize,
    pub(crate) preedit_display_only_pending: bool,
    pub(crate) preedit_fast: PreeditFastState,
    pub(crate) preedit_dirty: bool,
    pub(crate) pending_display_frame: Option<InputFrameIdentity>,
    pub(crate) pending_passthrough_preedit_clear: bool,
    pub(crate) word_input_mode: Option<WordInputMode>,
    #[cfg(test)]
    pub(crate) precognition_schedule_count: Arc<AtomicUsize>,
    #[cfg(test)]
    pub(crate) precognition_apply_count: Arc<AtomicUsize>,
}

impl CompositionState {
    pub(crate) fn suggestion_display_visible(&self) -> bool {
        self.preedit_visible || self.auxiliary_visible
    }
}

#[derive(Clone)]
pub(crate) struct LayoutGestureState {
    pub(crate) layout_is_ru: bool,
    pub(crate) layout_generation: u64,
    /// Origin metadata for the current mode, never authority over word text.
    pub(crate) fragment_word_mode_generation: Option<u64>,
    pub(crate) shift_active: bool,
    pub(crate) shift_used_as_modifier: bool,
    pub(crate) shift_pressed_at: Option<Instant>,
    pub(crate) alt_completion_active: bool,
    pub(crate) alt_used_as_modifier: bool,
    pub(crate) handled_press_keycodes: BTreeSet<u32>,
    /// Releases of native letters already observed on this exact focus.
    /// This is pairing evidence, never text-edit authority.
    pub(crate) native_letter_release_focus: BTreeMap<u32, u64>,
    pub(crate) last_shift_release_at: Option<Instant>,
    pub(crate) space_pressed: bool,
    pub(crate) space_cancelled: bool,
    pub(crate) last_space_release_at: Option<Instant>,
    pub(crate) pending_manual_toggle: bool,
    /// A Firefox preedit refresh may deliver its exact receipt after the
    /// ManualToggleV3 reply. The existing pending toggle owns that one reply.
    pub(crate) pending_manual_refresh_at: Option<Instant>,
}

impl LayoutGestureState {
    pub(crate) fn new(layout_is_ru: bool, layout_generation: u64) -> Self {
        Self {
            layout_is_ru,
            layout_generation,
            fragment_word_mode_generation: None,
            shift_active: false,
            shift_used_as_modifier: false,
            shift_pressed_at: None,
            alt_completion_active: false,
            alt_used_as_modifier: false,
            handled_press_keycodes: BTreeSet::new(),
            native_letter_release_focus: BTreeMap::new(),
            last_shift_release_at: None,
            space_pressed: false,
            space_cancelled: false,
            last_space_release_at: None,
            pending_manual_toggle: false,
            pending_manual_refresh_at: None,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct AtomicRouteState {
    pub(crate) active: bool,
    pub(crate) speculation: bool,
    pub(crate) deferred_layout_actions: Vec<DeferredLayoutAction>,
    pub(crate) deferred_learning_actions: Vec<DeferredLearningAction>,
    #[cfg(test)]
    pub(crate) before_capture: Option<Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    pub(crate) settlement_feedback_events: Arc<Mutex<Vec<&'static str>>>,
}
