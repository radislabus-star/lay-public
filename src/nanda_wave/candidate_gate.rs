//! Unified candidate admission for live typing.
//!
//! L1/L2/L3 may produce many plausible surfaces. This module decides which of
//! them is allowed to become a live IME completion. It does not output text and
//! does not apply edits.

use super::l2::L2ImeWordCandidateSource;
use super::l2::{self, L2ImeWordCandidateKind};
use super::l4_goal_state::L4AllowedAction;
use super::l4_signed_memory::l4_signed_memory_signal_from_readout;
use super::{context_phase::ContextPhasePackage, usage_prior::UsagePriorSnapshot};
use crate::keyboard::is_cyrillic_letter;
use crate::typing_transition::decision::{LiveFieldScoreInput, TransitionDecisionCore};
use crate::typing_transition::live_candidate::{
    LiveCandidateLane, LiveCompletionProposal, ReplacementTargetEvidence, SelectedLiveCompletion,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

const MAX_STRUCTURAL_SUPPORT: f32 = 0.72;
const LIVE_L2_MATERIAL_FACTOR: usize = 2;
const LIVE_L2_MATERIAL_CAP: usize = 64;
const LIVE_L3_CONTEXT_BIRTH_LIMIT: usize = 4;
const MIN_EXACT_PREFIX_COMPETITORS: usize = 3;

mod cache;
mod e12prefer;
pub(crate) use e12prefer::warm_up_e11bare;
mod prediction;
mod reconsider;
pub(crate) use reconsider::continued_inflection;

use prediction::MaterialPlan;
pub(crate) use prediction::{ensure_warmup as ensure_prediction_warmup, russian_ime_material};

use cache::LiveCompletionCacheKey;

fn is_live_lexical_surface(surface: &str) -> bool {
    !surface.is_empty()
        && (surface.chars().all(is_cyrillic_letter)
            || crate::layout_autoswitch::is_ascii_layout_letter_surface(surface))
}

fn is_completion_prefix(surface: &str) -> bool {
    LiveCompletionRequest::russian_prefix(surface)
        || ((1..=18).contains(&surface.len())
            && crate::layout_autoswitch::is_ascii_layout_letter_surface(surface))
}

/// Advisory scene evidence; it never authorizes a text edit or proves a shell role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LiveCompletionScene {
    #[default]
    General,
    Terminal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveCompletionRequest<'a> {
    pub context_prefix: &'a str,
    pub partial: &'a str,
    pub max_suffix_chars: usize,
    pub active_composition: bool,
    pub allow_short_lexical: bool,
    pub limit: usize,
}

/// Identity of one completed cache publication. It carries no text or score.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LiveCompletionOrigin(std::num::NonZeroU64);

impl std::fmt::Debug for LiveCompletionOrigin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LiveCompletionOrigin")
    }
}

#[derive(Clone)]
pub struct LiveCompletionCandidate {
    pub surface: String,
    pub suffix: String,
    pub replacement: bool,
    pub score: f32,
    pub source: &'static str,
    rank_score: f32,
    completion_origin: Option<LiveCompletionOrigin>,
}

impl LiveCompletionCandidate {
    /// Available for the original leader of a completed suffix readout.
    pub fn completion_origin(&self) -> Option<LiveCompletionOrigin> {
        self.completion_origin
    }
}

impl PartialEq for LiveCompletionCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.surface == other.surface
            && self.suffix == other.suffix
            && self.replacement == other.replacement
            && self.score == other.score
            && self.source == other.source
            && self.rank_score == other.rank_score
    }
}

impl std::fmt::Debug for LiveCompletionCandidate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LiveCompletionCandidate")
            .field("surface", &self.surface)
            .field("suffix", &self.suffix)
            .field("replacement", &self.replacement)
            .field("score", &self.score)
            .field("source", &self.source)
            .field("rank_score", &self.rank_score)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveCompletionReadout {
    pub candidates: Vec<LiveCompletionCandidate>,
    pub timing: LiveCompletionTiming,
}

/// Per-call hot-path receipt. Canonical field metrics arrive through the
/// returned field observation; the thread-local slot only preserves the legacy
/// diagnostics API on the caller thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiveCompletionTiming {
    pub recorded: bool,
    pub cache_hit: bool,
    pub total_us: u64,
    pub l2_material_us: u64,
    pub l3_context_us: u64,
    pub decision_us: u64,
    pub returned_candidates: u64,
    pub l11_us: u64,
    pub productive_v90_us: u64,
    pub field_producer_count: u64,
    pub field_cache_disposition: Option<&'static str>,
    pub field_generation: u64,
}

thread_local! {
    static LAST_LIVE_COMPLETION_TIMING: Cell<LiveCompletionTiming> =
        Cell::new(LiveCompletionTiming::default());
}

pub fn clear_last_live_completion_timing() {
    LAST_LIVE_COMPLETION_TIMING.with(|slot| slot.set(LiveCompletionTiming::default()));
}

pub(crate) fn clear_live_completion_cache() {
    cache::clear();
}

#[cfg(test)]
pub(crate) fn live_completion_cache_revision_for_tests() -> u64 {
    cache::revision_for_tests()
}

pub fn last_live_completion_timing() -> LiveCompletionTiming {
    LAST_LIVE_COMPLETION_TIMING.with(Cell::get)
}

pub fn live_completion_readout(request: LiveCompletionRequest<'_>) -> LiveCompletionReadout {
    live_completion_readout_for_scene(request, LiveCompletionScene::General)
}

pub fn live_completion_readout_for_scene(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
) -> LiveCompletionReadout {
    clear_last_live_completion_timing();
    let candidates = evaluate_request(request, scene, false);
    LiveCompletionReadout {
        candidates,
        timing: last_live_completion_timing(),
    }
}

pub(crate) fn warm_up_live_candidate_readout() {
    // A verified repair can also project a Cyrillic token onto the Latin
    // keyboard. Warm those tables without issuing a synthetic word request.
    let _ = crate::dict::warm_up_ru_to_us();
    let _ = crate::word_recognizer::warm_up_exact_layout_guard();
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct LiveCandidateGateStats {
    requests: u64,
    raw_candidates: u64,
    returned_candidates: u64,
    no_candidate: u64,
    usage_supported: u64,
    l3_supported: u64,
    l3_evaluated: u64,
    l3_suppressed: u64,
    l4_suggest: u64,
    l4_wait: u64,
    l4_block: u64,
    l4_attract: u64,
    l4_neutral: u64,
    l4_repel: u64,
    l4_transition_hits: u64,
    l4_transition_repels: u64,
    l4_scene_memory_hits: u64,
    cache_hits: u64,
    cache_misses: u64,
    total_us: u64,
    max_us: u64,
    l2_material_us: u64,
    l2_material_max_us: u64,
    l3_context_us: u64,
    l3_context_max_us: u64,
    decision_us: u64,
    decision_max_us: u64,
}

fn live_completion_cache_key(
    request: &LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    plan: MaterialPlan,
) -> Option<LiveCompletionCacheKey> {
    let partial = request.partial.to_lowercase();
    if request.limit == 0
        || request.max_suffix_chars == 0
        || !is_completion_prefix(&partial)
        || (plan.needs_edit_evidence() && !l2::ime_word_candidate_memory_is_warm())
    {
        return None;
    }
    Some(LiveCompletionCacheKey {
        identity: cache::identity()?,
        scene,
        plan,
        // The relations model distinguishes a sentence break from a blank.
        // Never reuse its result for a whitespace-normalized context.
        context_tail: if plan.uses_crystal() {
            request.context_prefix.to_owned()
        } else {
            live_completion_context_tail(request.context_prefix)
        },
        partial,
        max_suffix_chars: request.max_suffix_chars,
        active_composition: request.active_composition,
        allow_short_lexical: request.allow_short_lexical,
        limit: request.limit,
    })
}

/// Read completed material only; a miss never scores candidates or starts warmup.
pub fn cached_live_completion_candidates(
    request: LiveCompletionRequest<'_>,
) -> Option<Vec<LiveCompletionCandidate>> {
    cached_live_completion_candidates_for_scene(request, LiveCompletionScene::General)
}

pub fn cached_live_completion_candidates_for_scene(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
) -> Option<Vec<LiveCompletionCandidate>> {
    cached_request(request, scene, true)
}

/// Match the exact material requested by live_completion_readout_for_scene.
pub fn cached_live_readout_for_scene(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
) -> Option<Vec<LiveCompletionCandidate>> {
    cached_request(request, scene, false)
}

fn cached_request(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    include_edits: bool,
) -> Option<Vec<LiveCompletionCandidate>> {
    // The exact cache key is sufficient once a result has been settled.
    // Optional startup cannot invalidate a proven native no-op.
    if super::usage_prior::usage_prior_refresh_due() || !request.native_prediction_ready() {
        return None;
    }
    let plan = MaterialPlan::new(&request, include_edits);
    cache::get(&live_completion_cache_key(&request, scene, plan)?)
}

pub fn live_completion_candidates(
    request: LiveCompletionRequest<'_>,
) -> Vec<LiveCompletionCandidate> {
    live_completion_candidates_for_scene(request, LiveCompletionScene::General)
}

pub fn live_completion_candidates_for_scene(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
) -> Vec<LiveCompletionCandidate> {
    evaluate_request(request, scene, true)
}

fn evaluate_request(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    include_edits: bool,
) -> Vec<LiveCompletionCandidate> {
    let started = Instant::now();
    if request.limit == 0 || request.max_suffix_chars == 0 {
        record_live_gate_stats(
            started,
            LiveGateRecord {
                cache_hit: false,
                ..LiveGateRecord::default()
            },
        );
        return Vec::new();
    }
    let partial = request.partial.to_lowercase();
    if !is_completion_prefix(&partial) {
        record_live_gate_stats(
            started,
            LiveGateRecord {
                cache_hit: false,
                ..LiveGateRecord::default()
            },
        );
        return Vec::new();
    }
    let plan = MaterialPlan::new(&request, include_edits);
    if plan.uses_crystal() {
        ensure_prediction_warmup();
    }
    if plan.needs_edit_evidence() && !l2::ime_word_candidate_memory_is_warm() {
        super::ensure_l2_ime_warmup_started();
        record_live_gate_stats(
            started,
            LiveGateRecord {
                cache_hit: false,
                ..LiveGateRecord::default()
            },
        );
        return Vec::new();
    }
    let Some(cache_key) = live_completion_cache_key(&request, scene, plan) else {
        return Vec::new();
    };
    if let Some(cached) = cache::get(&cache_key) {
        record_live_gate_stats(
            started,
            LiveGateRecord {
                returned_candidates: cached.len() as u64,
                cache_hit: true,
                ..LiveGateRecord::default()
            },
        );
        return cached;
    }

    let usage = super::usage_prior::cached_usage_prior_snapshot();
    let mut spelling = (plan == MaterialPlan::RussianSuffix
        && scene == LiveCompletionScene::General
        && request.max_suffix_chars == 16
        && request.active_composition
        && request.allow_short_lexical
        && !request.context_prefix.is_empty())
    .then(|| {
        super::prefix_crystal::SpellingSums::new(&cache_key.partial, request.max_suffix_chars)
    });

    let NativeReadout {
        mut selected,
        cacheable,
        personal_evidence,
        mut record,
    } = evaluate_native(&request, &cache_key, &usage, None, spelling.as_mut());
    let ordering_started = Instant::now();
    let settled = e12prefer::rank(
        &request,
        &cache_key,
        &usage,
        personal_evidence,
        &mut selected,
        spelling.as_ref(),
    )
    .is_ok();
    let mut candidates = selected
        .into_iter()
        .map(|candidate| LiveCompletionCandidate {
            surface: candidate.surface,
            suffix: candidate.suffix,
            replacement: candidate.replacement,
            score: candidate.score,
            source: candidate.source,
            rank_score: candidate.rank_score,
            completion_origin: None,
        })
        .collect::<Vec<_>>();
    record.decision_us = record.decision_us.saturating_add(
        ordering_started
            .elapsed()
            .as_micros()
            .min(u128::from(u64::MAX)) as u64,
    );
    // A native fallback is usable now. Store only completed decisions for
    // this exact context and material identity, including the shorter replay.
    if cacheable && settled {
        cache::store(cache_key.clone(), &mut candidates, !personal_evidence);
    }
    let candidates = if cache::identity_is_current(cache_key.identity) {
        candidates
    } else {
        Vec::new()
    };
    record.returned_candidates = candidates.len() as u64;
    record_live_gate_stats(started, record);
    candidates
}

struct NativeReadout {
    selected: Vec<SelectedLiveCompletion>,
    record: LiveGateRecord,
    cacheable: bool,
    personal_evidence: bool,
}

fn evaluate_native(
    request: &LiveCompletionRequest<'_>,
    cache_key: &LiveCompletionCacheKey,
    usage_snapshot: &UsagePriorSnapshot,
    l3_snapshot: Option<&ContextPhasePackage>,
    spelling: Option<&mut super::prefix_crystal::SpellingSums<'_>>,
) -> NativeReadout {
    let partial = cache_key.partial.as_str();
    let partial_len = partial.chars().count();
    let scene = cache_key.scene;
    let plan = cache_key.plan;
    let context_tokens = super::llmwave::tokenize(request.context_prefix);
    // Exact compact form reconstruction settles the observed token. Candidate
    // plausibility alone does not: only an exact form readout protects the input
    // from an unrelated morphology or n-gram replacement.
    let l2_started = Instant::now();
    let mut prediction = plan
        .uses_crystal()
        .then(|| prediction::Prediction::for_request_with_spelling(request, partial, spelling))
        .flatten();
    let eligible = plan == MaterialPlan::RussianSuffix
        && scene == LiveCompletionScene::General
        && partial_len >= 3
        && request.active_composition
        && request.allow_short_lexical;
    let recall = if eligible && request.context_prefix.is_empty() {
        prediction
            .as_mut()
            .and_then(|p| p.recall(usage_snapshot, partial, request.max_suffix_chars))
    } else {
        None
    };
    let mut contextual = if eligible && !request.context_prefix.is_empty() {
        prediction
            .as_ref()
            .and_then(|p| prediction::contextual_choice(p, usage_snapshot, partial, request))
    } else {
        None
    };
    let partial_state_known = if plan.needs_edit_evidence() {
        live_exact_form_state_is_known(partial)
    } else {
        prediction.as_ref().is_some_and(|p| p.terminal)
    };
    let material = plan.material(|| {
        live_l2_word_candidates_with_availability(
            request.context_prefix,
            partial,
            request.limit,
            prediction::Prediction::edit_extension_count(
                request.context_prefix,
                partial,
                request.max_suffix_chars,
                prediction.as_ref(),
            ),
        )
    });
    let material_cacheable = plan.cacheable(&material, prediction.as_ref());
    let canonical_telemetry = material.canonical_telemetry;
    let mut raw = material.candidates;
    let mut context_birth_candidates = if plan.needs_edit_evidence() {
        live_l3_context_birth_candidates(
            &context_tokens,
            partial,
            usage_snapshot,
            LIVE_L3_CONTEXT_BIRTH_LIMIT,
            plan.accepts_external(L2ImeWordCandidateKind::Completion),
        )
    } else {
        Vec::new()
    };
    context_birth_candidates.retain(|c| plan.accepts_external(c.kind));
    let context_birth_surfaces = context_birth_candidates
        .iter()
        .map(|candidate| candidate.surface.clone())
        .collect::<HashSet<_>>();
    for candidate in context_birth_candidates {
        if let Some(current) = raw
            .iter_mut()
            .find(|current| current.surface == candidate.surface)
        {
            merge_live_candidate_evidence(current, &candidate);
        } else {
            raw.push(candidate);
        }
    }
    if let Some(prediction) = &prediction {
        prediction.extend(&mut raw);
    }
    let l2_material_us = l2_started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;

    let raw_count = raw.len();
    let unique_layout_repair_target =
        unique_verified_layout_repair_target(&raw, || live_exact_layout_projection(partial));
    let l3_started = Instant::now();
    let context_batch = live_context_batch_readout(&context_tokens, &raw, l3_snapshot);
    let l3_context_us = l3_started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
    let l3_memory_warm = super::context_phase::default_memory_is_warm();
    let usage_context = usage_snapshot.prepare_hot_context(&context_tokens);
    let state_id = crate::transition_relation::signed_memory_state_id(partial);
    let hidden_state_before = crate::stable_hash::mix64_golden(
        crate::nanda_wave::phase_field::hash_text(&cache_key.context_tail)
            ^ crate::nanda_wave::phase_field::hash_text(partial).rotate_left(19),
    );
    let mut usage_supported = 0_u64;
    let mut l3_supported = 0_u64;
    let mut l3_evaluated = 0_u64;
    let mut l3_suppressed = 0_u64;
    let mut l4_signed = LiveSignedOutcomeStats::default();
    let mut contextual_score = None;
    let mut personal_evidence = recall.is_some() || contextual.is_some();
    let mut candidates = raw
        .into_iter()
        .zip(context_batch)
        // The exact surface is an already-typed state, not a transition.
        .filter(|(candidate, _)| candidate.surface != partial)
        .filter_map(|(candidate, l3_report)| {
            let is_completion = candidate.kind == L2ImeWordCandidateKind::Completion;
            let is_replacement = !is_completion;
            let suffix = if is_completion {
                candidate.surface.strip_prefix(partial)?.to_string()
            } else {
                String::new()
            };
            let suffix_len = suffix.chars().count();
            if is_completion && (suffix.is_empty() || suffix_len > request.max_suffix_chars) {
                return None;
            }
            let memory_readout = usage_snapshot.hot_readout_prepared(
                &usage_context,
                "L2LiveCandidateGate32",
                "completion",
                &state_id,
                &candidate.surface,
            );
            if plan == MaterialPlan::RussianSuffix {
                personal_evidence |= e12prefer::has_personal_evidence(memory_readout);
            }
            if contextual.is_some_and(|word| {
                !prediction::compatible_with_choice(
                    word == candidate.surface,
                    memory_readout,
                    l3_report.as_ref().map(|r| r.decision),
                    l3_report.as_ref().is_some_and(|r| r.pairwise_certified),
                )
            }) {
                contextual = None;
            }
            // Context births may carry a bounded specificity witness from the
            // frontier. Preserve it when the same surface was also born by L2;
            // otherwise global word frequency can erase an exact multiword
            // context match during common-field arbitration.
            let usage = memory_readout.word_prior.max(candidate.usage_prior);
            let context_usage = memory_readout.context_prior.max(candidate.context_prior);
            let accepted = memory_readout.accepted_count.max(candidate.accepted_count);
            let common = crate::lexicon::is_common_ru_word(&candidate.surface)
                || crate::lexicon::is_common_en_technical_word(&candidate.surface);
            let from_crystal = is_completion && plan.uses_crystal();
            let foundation_rank = (!from_crystal)
                .then(|| l2::l2_surface_foundation_rank(&candidate.surface))
                .flatten();
            let lexical_center_grounded = candidate.source.is_lexically_grounded();
            let boundary_center_grounded =
                matches!(candidate.source, L2ImeWordCandidateSource::BoundaryPhase);
            let corrected_prefix_completion = matches!(
                candidate.source,
                L2ImeWordCandidateSource::CorrectedPrefixPhase
            );
            let lane = live_candidate_lane(
                partial,
                &candidate.surface,
                candidate.source,
                candidate.kind,
            );
            let replacement_target_evidence = replacement_target_evidence(
                partial,
                &candidate.surface,
                candidate.source,
                candidate.kind,
                candidate.target_evidence,
                unique_layout_repair_target.as_deref(),
            );
            let context_birth = context_birth_surfaces.contains(&candidate.surface);
            let l2_center_grounded = lexical_center_grounded
                || foundation_rank.is_some()
                || boundary_center_grounded
                || corrected_prefix_completion
                || context_birth;
            let hot = foundation_rank.is_some_and(|rank| rank < 20_000);
            let structural = if from_crystal {
                MAX_STRUCTURAL_SUPPORT * prediction.as_ref()?.support(&candidate.surface)?
            } else {
                structural_support(
                    candidate.score,
                    candidate.l1_overlap,
                    candidate.l2_overlap,
                    candidate.motif_overlap,
                )
            };
            // Only the common field counts personal acceptance of a crystal completion.
            let (prior_usage, prior_context) = if from_crystal {
                (0., 0.)
            } else {
                (usage, context_usage)
            };
            let l3_readout = live_l3_context_score(
                l3_report.as_ref(),
                candidate.surface.chars().count(),
                partial_len,
                request.allow_short_lexical,
                prior_usage,
                prior_context,
                l3_memory_warm,
            );
            let recalled = recall
                .as_ref()
                .filter(|target| target.word == candidate.surface);
            let standalone_ime = recalled.is_some()
                && from_crystal
                && accepted > 0
                && !l3_readout.is_some_and(|r| r.suppressed)
                && memory_readout.rejected_count == 0
                && memory_readout.context_rejected == 0.
                && memory_readout.transition.repel_count == 0
                && !memory_readout.transition.state_specific;
            if !standalone_ime && recalled.is_some_and(|target| target.added) {
                return None;
            }
            let l3_transition_related = !is_replacement
                || replacement_target_evidence.authorizes()
                || contextual_replacement_is_input_related(partial, &candidate.surface);
            let l3_memory_supported = l3_transition_related
                && (context_birth
                    || (!context_tokens.is_empty()
                        && l3_readout.is_some_and(|readout| readout.memory_supported)));
            if let Some(readout) = l3_readout {
                l3_evaluated = l3_evaluated.saturating_add(1);
                if readout.suppressed {
                    l3_suppressed = l3_suppressed.saturating_add(1);
                }
            }
            let rejected = memory_readout.rejected_prior + memory_readout.context_rejected;
            let signed_inputs = prediction::remaining_memory(memory_readout, from_crystal);
            let memory_signal = l4_signed_memory_signal_from_readout(
                signed_inputs,
                super::usage_prior::UsageSurfaceCoverage::default(),
            );
            l4_signed.record(&memory_signal);
            l4_signed.record_transition(&memory_signal);

            if usage >= 0.025 || context_usage >= 0.018 || accepted >= 1 {
                usage_supported = usage_supported.saturating_add(1);
            }
            if l3_memory_supported {
                l3_supported = l3_supported.saturating_add(1);
            }
            let wave_peak_rank_bonus = if from_crystal {
                0.
            } else {
                super::l2_wave_peak::score_live_completion_peak(
                    partial,
                    &candidate.surface,
                    structural,
                    prior_usage,
                    prior_context,
                    accepted,
                    rejected,
                )
                .rank_bonus
            };

            let field_input = LiveFieldScoreInput {
                structural,
                boundary_center_grounded,
                wave_peak_rank_bonus,
                // Use one preference in DecisionCore instead of also
                // adding the same receipt to the numerical rank.
                usage: if standalone_ime { 0. } else { usage },
                context_usage: if standalone_ime { 0. } else { context_usage },
                accepted: if standalone_ime { 0 } else { accepted },
                common,
                hot,
                partial_len,
                l4_signed_weight: memory_signal.signed_weight,
                l3_rank_delta: l3_readout
                    .as_ref()
                    .map(|readout| readout.rank_delta)
                    .unwrap_or_default(),
            };
            if from_crystal && contextual.is_some_and(|word| word == candidate.surface) {
                contextual_score = Some(LiveFieldScoreInput {
                    usage: 0.,
                    context_usage: 0.,
                    accepted: 0,
                    ..field_input
                });
            }
            let mut field_score = TransitionDecisionCore::score_live_completion_field(field_input);
            field_score.rank_score += match candidate.source {
                L2ImeWordCandidateSource::ExactLayoutPhase => 0.16,
                L2ImeWordCandidateSource::LayoutThenTypoPhase => 0.04,
                _ => 0.0,
            };
            field_score.score = field_score.rank_score.clamp(0.0, 1.0);
            Some(LiveCompletionProposal {
                state_before: hidden_state_before,
                scene,
                standalone_ime,
                terminal_command: scene == LiveCompletionScene::Terminal
                    && lane == LiveCandidateLane::ExactCompletion
                    && !is_replacement
                    && candidate.surface.starts_with(partial)
                    && crate::lexicon::is_linux_command_name(&candidate.surface),
                surface: candidate.surface,
                suffix,
                replacement: is_replacement,
                lane,
                replacement_target_evidence,
                morphology_slots: candidate.morphology_slots,
                score: field_score.score,
                source: if from_crystal {
                    "V10L22Completion"
                } else if boundary_center_grounded {
                    "BoundaryCell32"
                } else if matches!(candidate.source, L2ImeWordCandidateSource::ExactLayoutPhase) {
                    "L1ExactLayoutCell32"
                } else if matches!(
                    candidate.source,
                    L2ImeWordCandidateSource::LayoutThenTypoPhase
                ) {
                    "L1LayoutThenTypoCell32"
                } else if matches!(candidate.source, L2ImeWordCandidateSource::CanonicalField) {
                    "ProductiveV90ImeCell32"
                } else if corrected_prefix_completion {
                    "L2CorrectedPrefixCell32"
                } else if context_birth {
                    "L3ContextBirthCell32"
                } else {
                    "L2LiveCandidateGate32"
                },
                rank_score: field_score.rank_score,
                field_strength: candidate.score,
                partial_len,
                suffix_len: if is_completion { suffix_len } else { 0 },
                partial_state_known,
                active_composition: request.active_composition,
                allow_short_lexical: request.allow_short_lexical,
                structural,
                usage,
                context_usage,
                accepted,
                common,
                hot,
                l2_center_grounded,
                l3_memory_supported,
                context_birth,
                completed_state_known: l2_center_grounded,
                corrected_prefix_completion,
                l3_relation_class: l3_report
                    .as_ref()
                    .map(|report| report.relation_class)
                    .unwrap_or_default(),
                l4_transition_state_specific: memory_signal.transition_state_specific,
                l4_transition_attract_count: memory_signal.transition_attract_count,
                l4_transition_repel_count: memory_signal.transition_repel_count,
            })
        })
        .collect::<Vec<_>>();
    // Decide after the last competitor. With any conflict both ranking and
    // scores remain exactly the ordinary ones. The same receipt votes once.
    // A skipped or truncated proposal has not passed the conflict check.
    if candidates.len() != raw_count {
        contextual = None;
    }
    if let (Some(word), Some(input)) = (contextual, contextual_score) {
        if let Some(target) = candidates.iter_mut().find(|p| p.surface == word) {
            let score = TransitionDecisionCore::score_live_completion_field(input);
            target.standalone_ime = true;
            target.rank_score = score.rank_score;
            target.score = score.score;
        }
    }
    let decision_started = Instant::now();
    let selected = TransitionDecisionCore::select_live_completions(candidates, request.limit);
    let decision_us = decision_started
        .elapsed()
        .as_micros()
        .min(u128::from(u64::MAX)) as u64;
    NativeReadout {
        selected,
        cacheable: material_cacheable,
        personal_evidence,
        record: LiveGateRecord {
            raw_candidates: raw_count as u64,
            usage_supported,
            l3_supported,
            l3_evaluated,
            l3_suppressed,
            l4_action: None,
            l4_signed,
            cache_hit: false,
            l2_material_us,
            l3_context_us,
            decision_us,
            canonical_telemetry,
            ..LiveGateRecord::default()
        },
    }
}

#[cfg(test)]
fn live_l2_word_candidates(
    context_prefix: &str,
    token: &str,
    limit: usize,
) -> Vec<l2::L2ImeWordCandidate> {
    let prediction = LiveCompletionRequest::russian_prefix(token)
        .then(|| prediction::Prediction::read(context_prefix, token))
        .flatten();
    let mut material = live_l2_word_candidates_with_availability(
        context_prefix,
        token,
        limit,
        prediction::Prediction::edit_extension_count(
            context_prefix,
            token,
            super::lexical_grokking::open_prefix::MAX_LETTERS,
            prediction.as_ref(),
        ),
    );
    if let Some(prediction) = prediction {
        prediction.extend(&mut material.candidates);
    }
    material.candidates
}

struct LiveL2Material {
    candidates: Vec<l2::L2ImeWordCandidate>,
    cacheable: bool,
    canonical_telemetry: super::l2_field::CanonicalFieldTelemetry,
}

fn live_l2_word_candidates_with_availability(
    context_prefix: &str,
    token: &str,
    limit: usize,
    extensions: usize,
) -> LiveL2Material {
    if limit == 0 {
        return LiveL2Material {
            candidates: Vec::new(),
            cacheable: true,
            canonical_telemetry: super::l2_field::CanonicalFieldTelemetry::default(),
        };
    }
    let normalized = token.to_lowercase();
    let token_len = normalized.chars().count();
    if !(1..=18).contains(&token_len) || !is_live_lexical_surface(&normalized) {
        return LiveL2Material {
            candidates: Vec::new(),
            cacheable: true,
            canonical_telemetry: super::l2_field::CanonicalFieldTelemetry::default(),
        };
    }

    if !l2::ime_word_candidate_memory_is_warm() {
        super::ensure_l2_ime_warmup_started();
        return LiveL2Material {
            candidates: Vec::new(),
            cacheable: false,
            canonical_telemetry: super::l2_field::CanonicalFieldTelemetry::default(),
        };
    }

    let material_limit = live_l2_material_limit(limit);
    let plain_lexical_surface = normalized.chars().all(is_cyrillic_letter)
        || normalized.chars().all(|ch| ch.is_ascii_alphabetic());
    let lexical_started = Instant::now();
    let russian = LiveCompletionRequest::uses_russian_dictionary(&normalized);
    let lexical = |count| {
        if russian {
            l2::ime_l2_edit_candidates(context_prefix, &normalized, count, extensions)
        } else if plain_lexical_surface {
            l2::ime_l2_word_candidates(context_prefix, &normalized, count)
        } else {
            Vec::new()
        }
    };
    let mut candidates = lexical(limit);
    let canonical_needed = if russian {
        extensions < live_prefix_reserve(limit)
    } else {
        plain_lexical_surface && live_exact_prefix_field_is_thin(&normalized, &candidates, limit)
    };
    if canonical_needed && material_limit > limit {
        candidates = lexical(material_limit);
    }
    // Exact-prefix completion and one-deletion repair are distinct operations:
    // a token may validly belong to both lanes. Existing surface merging keeps
    // duplicate material bounded without erasing the replacement witness.
    merge_live_candidate_material(
        &mut candidates,
        live_single_deletion_repair_candidates(&normalized),
    );
    // Bind lexical operator evidence before canonical material can replace the
    // presentation source for the same surface. Evidence is merged separately
    // and therefore survives source/rank ownership changes.
    bind_verified_lexical_repair_evidence(&normalized, &mut candidates);
    let lexical_us = lexical_started.elapsed().as_micros();
    let canonical_started = Instant::now();
    let mut canonical_telemetry = super::l2_field::CanonicalFieldTelemetry::default();
    let canonical_availability = if canonical_needed {
        let (availability, mut canonical, telemetry) =
            super::l2_field::canonical_ime_candidates_observed(
                context_prefix,
                &normalized,
                material_limit,
            );
        canonical_telemetry = telemetry;
        if russian {
            canonical.retain(|c| c.kind != L2ImeWordCandidateKind::Completion);
        }
        merge_live_candidate_material(&mut candidates, canonical);
        availability
    } else if plain_lexical_surface {
        super::l2_field::L2FieldAvailability::Ready
    } else {
        super::l2_field::L2FieldAvailability::UnsupportedInput
    };
    let canonical_us = canonical_started.elapsed().as_micros();
    let layout_started = Instant::now();
    merge_live_candidate_material(
        &mut candidates,
        live_layout_candidates(context_prefix, &normalized),
    );
    let layout_us = layout_started.elapsed().as_micros();
    let boundary_started = Instant::now();
    let boundary_probe = should_probe_live_boundary(&normalized, extensions);
    if boundary_probe {
        merge_live_candidate_material(
            &mut candidates,
            l2::ime_l2_boundary_candidates(context_prefix, &normalized, 2),
        );
    }
    let boundary_us = boundary_started.elapsed().as_micros();
    if std::env::var_os("LAY_L2_FIELD_TRACE").is_some() {
        eprintln!(
            "live_ime_material_trace token_chars={} lexical_us={} canonical_us={} canonical_needed={} layout_us={} boundary_us={} boundary_probe={} candidates={}",
            token_len,
            lexical_us,
            canonical_us,
            canonical_needed,
            layout_us,
            boundary_us,
            boundary_probe,
            candidates.len(),
        );
        eprintln!(
            "live_ime_material_surfaces {:?}",
            candidates
                .iter()
                .take(material_limit)
                .map(|candidate| (&candidate.surface, candidate.source, candidate.score))
                .collect::<Vec<_>>()
        );
    }
    candidates.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.surface.cmp(&right.surface))
    });
    let mut seen = HashSet::new();
    candidates.retain(|candidate| seen.insert(candidate.surface.clone()));
    candidates = bound_live_l2_material(candidates, material_limit);
    LiveL2Material {
        candidates,
        cacheable: !canonical_availability.is_transient(),
        canonical_telemetry,
    }
}

fn live_single_deletion_repair_candidates(token: &str) -> Vec<l2::L2ImeWordCandidate> {
    let input = token.chars().collect::<Vec<_>>();
    if !(4..=18).contains(&input.len()) || !input.iter().all(|ch| is_cyrillic_letter(*ch)) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    if let Some(surface) = crate::ru_typo::correct_repeated_letter(token) {
        seen.insert(surface.to_lowercase());
        candidates.push(live_single_deletion_repair_candidate(
            token,
            surface.to_lowercase(),
            l2::L2ImeTargetEvidence::LexicalReconstruction,
        ));
    }
    for deletion_index in 0..input.len() {
        let surface = input
            .iter()
            .enumerate()
            .filter_map(|(index, ch)| (index != deletion_index).then_some(*ch))
            .collect::<String>();
        if !seen.insert(surface.clone()) || !live_exact_form_state_is_known(&surface) {
            continue;
        }
        candidates.push(live_single_deletion_repair_candidate(
            token,
            surface,
            l2::L2ImeTargetEvidence::None,
        ));
    }
    candidates
}

fn live_single_deletion_repair_candidate(
    token: &str,
    surface: String,
    target_evidence: l2::L2ImeTargetEvidence,
) -> l2::L2ImeWordCandidate {
    let phase = l2::l2_surface_phase_readout(&surface);
    l2::L2ImeWordCandidate {
        surface: surface.clone(),
        kind: L2ImeWordCandidateKind::Replacement,
        source: L2ImeWordCandidateSource::LexicalPhase,
        score: 1_180u32.saturating_add(phase.coherence_milli()),
        l1_overlap: token.chars().count().saturating_sub(1),
        l2_overlap: phase.covered_l1_refs,
        motif_overlap: phase.motif_refs,
        usage_prior: 0.0,
        context_prior: 0.0,
        accepted_count: 0,
        target_evidence,
        morphology_slots: super::l2_field::morphology_slot_identities_for_surface(&surface),
    }
}

fn bind_verified_lexical_repair_evidence(
    observed: &str,
    candidates: &mut [l2::L2ImeWordCandidate],
) {
    let exact_layout_has_authority =
        live_exact_layout_projection(observed).is_some_and(|surface| {
            crate::hot_field::HotFieldSnapshot::current()
                .form_readout(&surface)
                .has_structural_center()
        });
    let unique_direct_target = (!exact_layout_has_authority)
        .then(|| {
            unique_nearest_verified_target(
                observed,
                candidates
                    .iter()
                    .filter(|candidate| {
                        matches!(
                            candidate.source,
                            L2ImeWordCandidateSource::LexicalPhase
                                | L2ImeWordCandidateSource::CorrectedPrefixPhase
                        ) && candidate.kind != L2ImeWordCandidateKind::Completion
                            && crate::text_metrics::damerau_levenshtein(
                                observed,
                                &candidate.surface,
                            ) == 1
                    })
                    .map(|candidate| candidate.surface.to_lowercase()),
            )
        })
        .flatten();
    for candidate in candidates {
        if !matches!(
            candidate.source,
            L2ImeWordCandidateSource::LexicalPhase | L2ImeWordCandidateSource::CorrectedPrefixPhase
        ) || candidate.kind == L2ImeWordCandidateKind::Completion
        {
            continue;
        }
        let unique_direct = unique_direct_target
            .as_deref()
            .is_some_and(|target| target.eq_ignore_ascii_case(&candidate.surface));
        if unique_direct
            || verified_corrected_prefix_replacement_target(observed, &candidate.surface)
        {
            candidate.target_evidence = l2::L2ImeTargetEvidence::LexicalReconstruction;
        }
    }
}

fn live_exact_form_state_is_known(surface: &str) -> bool {
    crate::hot_field::HotFieldSnapshot::current()
        .input_surface_readout(surface)
        .is_known()
        || super::l2_field::canonical_form_contains_surface(surface)
        || !super::l2_field::morphology_slot_identities_for_surface(surface).is_empty()
        || crate::russian_lexicon::is_reference_backed_russian_form(surface)
}

fn live_prefix_reserve(display_limit: usize) -> usize {
    display_limit
        .saturating_div(2)
        .clamp(1, MIN_EXACT_PREFIX_COMPETITORS)
}

fn live_exact_prefix_field_is_thin(
    token: &str,
    lexical: &[l2::L2ImeWordCandidate],
    display_limit: usize,
) -> bool {
    let exact_prefix_reserve = live_prefix_reserve(display_limit);
    lexical
        .iter()
        .filter(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Completion
                && candidate.surface.starts_with(token)
        })
        .take(exact_prefix_reserve)
        .count()
        < exact_prefix_reserve
}

fn live_candidate_lane(
    partial: &str,
    surface: &str,
    source: L2ImeWordCandidateSource,
    kind: L2ImeWordCandidateKind,
) -> LiveCandidateLane {
    match source {
        L2ImeWordCandidateSource::ExactLayoutPhase
        | L2ImeWordCandidateSource::LayoutThenTypoPhase => LiveCandidateLane::LayoutReplacement,
        L2ImeWordCandidateSource::BoundaryPhase => LiveCandidateLane::BoundaryReplacement,
        L2ImeWordCandidateSource::CorrectedPrefixPhase => {
            LiveCandidateLane::CorrectedPrefixReplacement
        }
        _ if kind == L2ImeWordCandidateKind::Completion => LiveCandidateLane::ExactCompletion,
        _ if crate::text_metrics::typed_damage_geometry_priority(partial, surface) > 0 => {
            LiveCandidateLane::LexicalRepairReplacement
        }
        _ => LiveCandidateLane::GeneralReplacement,
    }
}

fn replacement_target_evidence(
    partial: &str,
    surface: &str,
    source: L2ImeWordCandidateSource,
    kind: L2ImeWordCandidateKind,
    target_evidence: l2::L2ImeTargetEvidence,
    unique_layout_repair_target: Option<&str>,
) -> ReplacementTargetEvidence {
    if kind == L2ImeWordCandidateKind::Completion {
        return ReplacementTargetEvidence::None;
    }
    match source {
        L2ImeWordCandidateSource::ExactLayoutPhase => {
            if target_evidence == l2::L2ImeTargetEvidence::ExactLayout
                && unique_layout_repair_target.is_none()
                && crate::hot_field::HotFieldSnapshot::current()
                    .form_readout(surface)
                    .has_structural_center()
            {
                ReplacementTargetEvidence::ExactLayoutProjection
            } else {
                ReplacementTargetEvidence::None
            }
        }
        L2ImeWordCandidateSource::BoundaryPhase => {
            if target_evidence == l2::L2ImeTargetEvidence::Boundary
                && l2::ime_l2_boundary_target_evidence(partial, surface)
            {
                ReplacementTargetEvidence::VerifiedBoundary
            } else {
                ReplacementTargetEvidence::None
            }
        }
        L2ImeWordCandidateSource::LayoutThenTypoPhase => {
            if target_evidence == l2::L2ImeTargetEvidence::LayoutRepair
                && unique_layout_repair_target
                    .is_some_and(|target| target.eq_ignore_ascii_case(surface))
            {
                ReplacementTargetEvidence::VerifiedLexicalEdit
            } else {
                ReplacementTargetEvidence::None
            }
        }
        L2ImeWordCandidateSource::LexicalPhase
        | L2ImeWordCandidateSource::CanonicalField
        | L2ImeWordCandidateSource::CorrectedPrefixPhase
        | L2ImeWordCandidateSource::ContextPhase => {
            let direct_one_edit = crate::text_metrics::damerau_levenshtein(partial, surface) == 1
                && verified_lexical_replacement_relation(partial, surface);
            let corrected_prefix = verified_corrected_prefix_replacement_target(partial, surface);
            let bound = match target_evidence {
                l2::L2ImeTargetEvidence::LexicalReconstruction => {
                    direct_one_edit || corrected_prefix
                }
                l2::L2ImeTargetEvidence::ContextBoundEdit => {
                    verified_lexical_replacement_relation(partial, surface) || corrected_prefix
                }
                l2::L2ImeTargetEvidence::CanonicalWinner => {
                    verified_lexical_replacement_relation(partial, surface) || corrected_prefix
                }
                _ => false,
            };
            if !bound {
                ReplacementTargetEvidence::None
            } else if target_evidence == l2::L2ImeTargetEvidence::ContextBoundEdit {
                ReplacementTargetEvidence::ContextBoundLexicalEdit
            } else {
                ReplacementTargetEvidence::VerifiedLexicalEdit
            }
        }
    }
}

fn unique_verified_layout_repair_target(
    candidates: &[l2::L2ImeWordCandidate],
    project: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let mut repairs = candidates
        .iter()
        .filter(|candidate| candidate.source == L2ImeWordCandidateSource::LayoutThenTypoPhase)
        .peekable();
    // An empty repair set has no nearest target. Keep the first match and
    // avoid initializing layout dictionaries for a completion-only request.
    repairs.peek()?;
    let projected = project()?;
    if crate::hot_field::HotFieldSnapshot::current()
        .layout_projection_has_phase_authority(&projected)
    {
        return None;
    }
    unique_nearest_verified_target(
        &projected,
        repairs.map(|candidate| candidate.surface.to_lowercase()),
    )
}

fn verified_corrected_prefix_replacement_target(partial: &str, surface: &str) -> bool {
    if !partial.chars().all(is_cyrillic_letter)
        || !surface.chars().all(is_cyrillic_letter)
        || surface.chars().count() <= partial.chars().count()
        || !crate::hot_field::HotFieldSnapshot::current()
            .form_readout(surface)
            .has_structural_center()
    {
        return false;
    }
    let partial_len = partial.chars().count();
    let surface_chars = surface.chars().collect::<Vec<_>>();
    [
        partial_len.saturating_sub(1),
        partial_len,
        partial_len.saturating_add(1),
    ]
    .into_iter()
    .filter(|prefix_len| *prefix_len >= 2 && *prefix_len < surface_chars.len())
    .any(|prefix_len| {
        let target_prefix = surface_chars[..prefix_len].iter().collect::<String>();
        matches!(
            verified_lexical_edit_class(partial, &target_prefix),
            Some(
                crate::correction_core::TypingErrorClass::MissingLetter
                    | crate::correction_core::TypingErrorClass::ExtraLetter
                    | crate::correction_core::TypingErrorClass::RepeatedLetter
                    | crate::correction_core::TypingErrorClass::AdjacentTransposition
            )
        )
    })
}

fn unique_nearest_verified_target(
    observed: &str,
    candidates: impl Iterator<Item = String>,
) -> Option<String> {
    let mut targets = candidates
        .filter(|candidate| verified_lexical_replacement_relation(observed, candidate))
        .map(|candidate| {
            (
                crate::text_metrics::damerau_levenshtein(observed, &candidate),
                candidate,
            )
        })
        .collect::<Vec<_>>();
    targets.sort();
    targets.dedup();
    let minimum_distance = targets.first()?.0;
    let mut nearest = targets
        .into_iter()
        .take_while(|(distance, _)| *distance == minimum_distance);
    let (_, target) = nearest.next()?;
    if nearest.next().is_some() {
        return None;
    }
    Some(target)
}

fn verified_lexical_replacement_relation(partial: &str, surface: &str) -> bool {
    if partial.is_empty()
        || surface.is_empty()
        || partial.chars().any(char::is_whitespace)
        || surface.chars().any(char::is_whitespace)
    {
        return false;
    }
    let target = crate::hot_field::HotFieldSnapshot::current().form_readout(surface);
    if !target.has_structural_center() {
        return false;
    }
    verified_lexical_edit_class(partial, surface).is_some()
}

fn contextual_replacement_is_input_related(partial: &str, surface: &str) -> bool {
    verified_lexical_edit_class(partial, surface).is_some()
        || verified_corrected_prefix_replacement_target(partial, surface)
        || super::l2_field::surfaces_share_morphology_identity(partial, surface)
}

fn verified_lexical_edit_class(
    partial: &str,
    surface: &str,
) -> Option<crate::correction_core::TypingErrorClass> {
    use crate::correction_core::TypingErrorClass;

    let origin = crate::candidate_contract::CandidateOrigin::L2Surface;
    let error_class = crate::typing_transition::action::classify_token_transition(
        partial,
        surface,
        origin,
        TypingErrorClass::Unknown,
    );
    if !matches!(
        error_class,
        TypingErrorClass::MissingLetter
            | TypingErrorClass::SparseInternalMultiOmission
            | TypingErrorClass::ExtraLetter
            | TypingErrorClass::RepeatedLetter
            | TypingErrorClass::AdjacentTransposition
            | TypingErrorClass::LetterSubstitution
    ) {
        return None;
    }
    crate::typing_transition::action::verify_action_operator(partial, surface, error_class, origin)
        .verifier_passed
        .then_some(error_class)
}

fn bound_live_l2_material(
    ranked: Vec<l2::L2ImeWordCandidate>,
    limit: usize,
) -> Vec<l2::L2ImeWordCandidate> {
    if ranked.len() <= limit {
        return ranked;
    }
    let mut bounded = Vec::with_capacity(limit);
    for source in [
        L2ImeWordCandidateSource::ExactLayoutPhase,
        L2ImeWordCandidateSource::BoundaryPhase,
        L2ImeWordCandidateSource::CorrectedPrefixPhase,
        L2ImeWordCandidateSource::LayoutThenTypoPhase,
        L2ImeWordCandidateSource::CanonicalField,
    ] {
        if let Some(candidate) = ranked.iter().find(|candidate| candidate.source == source) {
            bounded.push(candidate.clone());
        }
    }
    for candidate in ranked {
        if bounded
            .iter()
            .any(|current| current.surface.eq_ignore_ascii_case(&candidate.surface))
        {
            continue;
        }
        bounded.push(candidate);
        if bounded.len() == limit {
            break;
        }
    }
    bounded.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.surface.cmp(&right.surface))
    });
    bounded
}

fn should_probe_live_boundary(token: &str, exact_completions: usize) -> bool {
    exact_completions < 2
        && (4..=18).contains(&token.chars().count())
        && token.chars().all(is_cyrillic_letter)
        && l2::ime_l2_boundary_evidence(token)
}

fn merge_live_candidate_material(
    candidates: &mut Vec<l2::L2ImeWordCandidate>,
    additions: Vec<l2::L2ImeWordCandidate>,
) {
    for addition in additions {
        if let Some(existing) = candidates
            .iter_mut()
            .find(|candidate| candidate.surface.eq_ignore_ascii_case(&addition.surface))
        {
            let replace_source = live_candidate_source_priority(addition.source)
                > live_candidate_source_priority(existing.source);
            merge_live_candidate_evidence(existing, &addition);
            if replace_source {
                existing.source = addition.source;
                existing.kind = addition.kind;
            }
        } else {
            candidates.push(addition);
        }
    }
}

fn live_candidate_source_priority(source: L2ImeWordCandidateSource) -> u8 {
    match source {
        L2ImeWordCandidateSource::ExactLayoutPhase => 6,
        L2ImeWordCandidateSource::CanonicalField => 5,
        L2ImeWordCandidateSource::LayoutThenTypoPhase => 4,
        L2ImeWordCandidateSource::CorrectedPrefixPhase => 3,
        L2ImeWordCandidateSource::LexicalPhase => 2,
        L2ImeWordCandidateSource::ContextPhase => 1,
        L2ImeWordCandidateSource::BoundaryPhase => 0,
    }
}

fn live_layout_candidates(context_prefix: &str, token: &str) -> Vec<l2::L2ImeWordCandidate> {
    let mut candidates = Vec::new();
    if let Some(surface) =
        live_exact_layout_projection(token).filter(|surface| !surface.eq_ignore_ascii_case(token))
    {
        let exact_surface = surface.clone();
        candidates.push(layout_word_candidate(
            token,
            surface,
            L2ImeWordCandidateSource::ExactLayoutPhase,
            1_520,
        ));
        let mut settled = l2::correction_l2_word_candidates(context_prefix, &exact_surface, 8);
        settled.retain(|candidate| !candidate.surface.eq_ignore_ascii_case(&exact_surface));
        for candidate in &mut settled {
            candidate.kind = L2ImeWordCandidateKind::Replacement;
            candidate.source = L2ImeWordCandidateSource::LayoutThenTypoPhase;
            candidate.target_evidence = l2::L2ImeTargetEvidence::LayoutRepair;
        }
        merge_live_candidate_material(&mut candidates, settled);
    }
    candidates
}

fn live_exact_layout_projection(token: &str) -> Option<String> {
    if crate::layout_autoswitch::is_ascii_layout_letter_surface(token) {
        return crate::layout_autoswitch::correct_confident_wrong_layout_ascii_word(token)
            .or_else(|| crate::layout_autoswitch::correct_wrong_layout_ascii_word(token));
    }
    if !token.chars().all(is_cyrillic_letter) {
        return None;
    }
    let projected = crate::dict::convert(token, crate::dict::Direction::Ru2Us);
    let projected_lower = projected.to_ascii_lowercase();
    (crate::lexicon::is_common_en_technical_word(&projected_lower)
        || crate::layout_autoswitch::is_known_english_layout_autoswitch_word(&projected_lower))
    .then_some(projected)
}

fn layout_word_candidate(
    token: &str,
    surface: String,
    source: L2ImeWordCandidateSource,
    score: u32,
) -> l2::L2ImeWordCandidate {
    let distance =
        crate::text_metrics::damerau_levenshtein(&token.to_lowercase(), &surface.to_lowercase());
    l2::L2ImeWordCandidate {
        surface: surface.to_lowercase(),
        kind: L2ImeWordCandidateKind::Replacement,
        source,
        score,
        l1_overlap: token.chars().count().saturating_sub(distance),
        l2_overlap: 4,
        motif_overlap: 4,
        usage_prior: 0.0,
        context_prior: 0.0,
        accepted_count: 1,
        target_evidence: if source == L2ImeWordCandidateSource::ExactLayoutPhase {
            l2::L2ImeTargetEvidence::ExactLayout
        } else {
            l2::L2ImeTargetEvidence::LayoutRepair
        },
        morphology_slots: Vec::new(),
    }
}

fn live_l3_context_birth_candidates(
    context_tokens: &[String],
    partial: &str,
    usage: &super::usage_prior::UsagePriorSnapshot,
    limit: usize,
    allow_extensions: bool,
) -> Vec<l2::L2ImeWordCandidate> {
    if context_tokens.is_empty() || partial.is_empty() || limit == 0 {
        return Vec::new();
    }
    let prepared = usage.prepare_hot_context(context_tokens);
    let mut material = if allow_extensions {
        usage
            .context_prefix_candidates(&prepared, partial, limit.saturating_mul(2))
            .into_iter()
            .filter(|candidate| l2::l2_decoder_contains_surface(&candidate.word))
            .take(limit)
            .map(|candidate| (candidate, L2ImeWordCandidateKind::Completion))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut seen = material
        .iter()
        .map(|(candidate, _)| candidate.word.clone())
        .collect::<HashSet<_>>();
    if partial.chars().count() >= 4 && material.len() < limit {
        for candidate in usage.context_candidates(&prepared, limit.saturating_mul(8)) {
            if material.len() >= limit {
                break;
            }
            if seen.contains(&candidate.word)
                || (!allow_extensions && candidate.word.starts_with(partial))
                || !l2::l2_decoder_contains_surface(&candidate.word)
                || !one_edit_context_prefix(partial, &candidate.word)
            {
                continue;
            }
            seen.insert(candidate.word.clone());
            material.push((candidate, L2ImeWordCandidateKind::Replacement));
        }
    }

    material
        .into_iter()
        .map(|(candidate, kind)| {
            let prior = usage.candidate_prior_prepared(&prepared, &candidate.word);
            let phase = l2::l2_surface_phase_readout(&candidate.word);
            let context_prior = (prior.context_prior
                + context_birth_specificity_prior(candidate.ngram_len))
            .min(0.42);
            l2::L2ImeWordCandidate {
                surface: candidate.word,
                kind,
                source: L2ImeWordCandidateSource::ContextPhase,
                score: 900u32
                    .saturating_add(candidate.support.min(32) * 24)
                    .saturating_add(candidate.ngram_len.min(5) as u32 * 80)
                    .saturating_add(phase.coherence_milli()),
                l1_overlap: partial.chars().count().saturating_sub(
                    if kind == L2ImeWordCandidateKind::Replacement {
                        1
                    } else {
                        0
                    },
                ),
                l2_overlap: phase.covered_l1_refs,
                motif_overlap: phase.motif_refs,
                usage_prior: prior.word_prior,
                context_prior,
                accepted_count: prior.accepted_count,
                target_evidence: if kind == L2ImeWordCandidateKind::Replacement {
                    l2::L2ImeTargetEvidence::ContextBoundEdit
                } else {
                    l2::L2ImeTargetEvidence::None
                },
                morphology_slots: Vec::new(),
            }
        })
        .collect()
}

fn context_birth_specificity_prior(ngram_len: usize) -> f32 {
    // One-word contexts remain frequency-ranked because they are inherently
    // ambiguous. Every additional matched context token contributes bounded
    // independent evidence, up to the five-token online-memory horizon.
    (ngram_len.saturating_sub(1).min(4) as f32) * 0.020
}

fn one_edit_context_prefix(partial: &str, target: &str) -> bool {
    if partial == target {
        return false;
    }
    let partial_len = partial.chars().count();
    let target_chars = target.chars().collect::<Vec<_>>();
    let mut prefix_lengths = vec![
        partial_len.saturating_sub(1),
        partial_len,
        partial_len.saturating_add(1),
    ];
    prefix_lengths.sort_unstable();
    prefix_lengths.dedup();
    prefix_lengths
        .into_iter()
        .filter(|prefix_len| *prefix_len >= 2 && *prefix_len <= target_chars.len())
        .any(|prefix_len| {
            let target_prefix = target_chars[..prefix_len].iter().collect::<String>();
            crate::text_metrics::damerau_levenshtein(partial, &target_prefix) == 1
        })
}

fn merge_live_candidate_evidence(
    target: &mut l2::L2ImeWordCandidate,
    evidence: &l2::L2ImeWordCandidate,
) {
    target.score = target.score.max(evidence.score);
    target.l1_overlap = target.l1_overlap.max(evidence.l1_overlap);
    target.l2_overlap = target.l2_overlap.max(evidence.l2_overlap);
    target.motif_overlap = target.motif_overlap.max(evidence.motif_overlap);
    target.usage_prior = target.usage_prior.max(evidence.usage_prior);
    target.context_prior = target.context_prior.max(evidence.context_prior);
    target.accepted_count = target.accepted_count.max(evidence.accepted_count);
    target.target_evidence = target.target_evidence.max(evidence.target_evidence);
    for identity in &evidence.morphology_slots {
        if !target.morphology_slots.contains(identity) {
            target.morphology_slots.push(*identity);
        }
    }
}

fn live_l2_material_limit(limit: usize) -> usize {
    limit
        .saturating_mul(LIVE_L2_MATERIAL_FACTOR)
        .max(limit)
        .min(LIVE_L2_MATERIAL_CAP)
}

pub fn live_candidate_gate_stats_json() -> serde_json::Value {
    let stats = live_candidate_gate_stats();
    let avg_us = stats.total_us.checked_div(stats.requests).unwrap_or(0);
    serde_json::json!({
        "requests": stats.requests,
        "raw_candidates": stats.raw_candidates,
        "returned_candidates": stats.returned_candidates,
        "no_candidate": stats.no_candidate,
        "usage_supported": stats.usage_supported,
        "l3_supported": stats.l3_supported,
        "l3_evaluated": stats.l3_evaluated,
        "l3_suppressed": stats.l3_suppressed,
        "l4_scene": {
            "suggest": stats.l4_suggest,
            "wait": stats.l4_wait,
            "block": stats.l4_block,
        },
        "l4_signed_outcome": {
            "attract": stats.l4_attract,
            "neutral": stats.l4_neutral,
            "repel": stats.l4_repel,
            "transition_hits": stats.l4_transition_hits,
            "transition_repels": stats.l4_transition_repels,
        },
        "l4_scene_memory": {
            "hits": stats.l4_scene_memory_hits,
            "authority": "central L4 field evidence; DecisionCore owns display admission and edit-plan safety stays final"
        },
        "live_completion_cache": {
            "hits": stats.cache_hits,
            "misses": stats.cache_misses
        },
        "authority_contract": "L2/L3/L4/Bayes are central field evidence; producers supply material, DecisionCore owns live display admission, verifier/AuthorizedEdit own mutation",
        "avg_us": avg_us,
        "max_us": stats.max_us,
        "stage_us": {
            "l2_material_total": stats.l2_material_us,
            "l2_material_max": stats.l2_material_max_us,
            "l3_context_total": stats.l3_context_us,
            "l3_context_max": stats.l3_context_max_us,
            "decision_total": stats.decision_us,
            "decision_max": stats.decision_max_us,
        },
    })
}

fn live_candidate_gate_stats() -> LiveCandidateGateStats {
    let stats = live_stats();
    LiveCandidateGateStats {
        requests: stats.requests.load(Ordering::Relaxed),
        raw_candidates: stats.raw_candidates.load(Ordering::Relaxed),
        returned_candidates: stats.returned_candidates.load(Ordering::Relaxed),
        no_candidate: stats.no_candidate.load(Ordering::Relaxed),
        usage_supported: stats.usage_supported.load(Ordering::Relaxed),
        l3_supported: stats.l3_supported.load(Ordering::Relaxed),
        l3_evaluated: stats.l3_evaluated.load(Ordering::Relaxed),
        l3_suppressed: stats.l3_suppressed.load(Ordering::Relaxed),
        l4_suggest: stats.l4_suggest.load(Ordering::Relaxed),
        l4_wait: stats.l4_wait.load(Ordering::Relaxed),
        l4_block: stats.l4_block.load(Ordering::Relaxed),
        l4_attract: stats.l4_attract.load(Ordering::Relaxed),
        l4_neutral: stats.l4_neutral.load(Ordering::Relaxed),
        l4_repel: stats.l4_repel.load(Ordering::Relaxed),
        l4_transition_hits: stats.l4_transition_hits.load(Ordering::Relaxed),
        l4_transition_repels: stats.l4_transition_repels.load(Ordering::Relaxed),
        l4_scene_memory_hits: stats.l4_scene_memory_hits.load(Ordering::Relaxed),
        cache_hits: stats.cache_hits.load(Ordering::Relaxed),
        cache_misses: stats.cache_misses.load(Ordering::Relaxed),
        total_us: stats.total_us.load(Ordering::Relaxed),
        max_us: stats.max_us.load(Ordering::Relaxed),
        l2_material_us: stats.l2_material_us.load(Ordering::Relaxed),
        l2_material_max_us: stats.l2_material_max_us.load(Ordering::Relaxed),
        l3_context_us: stats.l3_context_us.load(Ordering::Relaxed),
        l3_context_max_us: stats.l3_context_max_us.load(Ordering::Relaxed),
        decision_us: stats.decision_us.load(Ordering::Relaxed),
        decision_max_us: stats.decision_max_us.load(Ordering::Relaxed),
    }
}

#[derive(Debug, Clone, Copy)]
struct LiveL3ContextReadout {
    rank_delta: f32,
    memory_supported: bool,
    suppressed: bool,
}

fn live_context_batch_readout(
    prefix_tokens: &[String],
    candidates: &[l2::L2ImeWordCandidate],
    snapshot: Option<&ContextPhasePackage>,
) -> Vec<Option<super::l3_phrase_gate::L3PhraseGateReport>> {
    if candidates.is_empty() {
        return vec![None; candidates.len()];
    }
    let surfaces = candidates
        .iter()
        .map(|candidate| candidate.surface.as_str())
        .collect::<Vec<_>>();
    if let Some(snapshot) = snapshot {
        return super::l3_phrase_gate::reports_from_phase_readouts(
            prefix_tokens.len(),
            snapshot.score_candidates(prefix_tokens, &surfaces),
        );
    }
    super::l3_phrase_gate::evaluate_context_candidates_default(prefix_tokens, &surfaces)
}

fn live_l3_context_score(
    report: Option<&super::l3_phrase_gate::L3PhraseGateReport>,
    word_len: usize,
    partial_len: usize,
    allow_short_lexical: bool,
    usage_prior: f32,
    context_usage_prior: f32,
    memory_warm: bool,
) -> Option<LiveL3ContextReadout> {
    let min_lexical_prefix = if allow_short_lexical { 2 } else { 4 };
    let lexical_backoff_allowed = partial_len >= min_lexical_prefix
        && (partial_len >= 4 || word_len.saturating_sub(partial_len) <= 5);
    if let Some(report) = report {
        let score = report.score.clamp(0.0, 1.0);
        let (rank_delta, memory_supported, suppressed) = match report.decision {
            super::l3_phrase_gate::L3PhraseGateDecision::Support => {
                (0.08 + score * 0.24, true, false)
            }
            super::l3_phrase_gate::L3PhraseGateDecision::Neutral => (score * 0.04, false, false),
            super::l3_phrase_gate::L3PhraseGateDecision::Suppress => {
                (-(0.08 + score * 0.20), false, true)
            }
        };
        return Some(LiveL3ContextReadout {
            rank_delta: rank_delta + usage_prior + context_usage_prior,
            memory_supported,
            suppressed,
        });
    }
    if lexical_backoff_allowed || memory_warm {
        Some(LiveL3ContextReadout {
            rank_delta: if lexical_backoff_allowed {
                usage_prior + context_usage_prior
            } else {
                -0.06
            },
            memory_supported: false,
            suppressed: false,
        })
    } else {
        None
    }
}

fn record_live_gate_stats(started: Instant, record: LiveGateRecord) {
    let elapsed_us = started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
    LAST_LIVE_COMPLETION_TIMING.with(|slot| {
        slot.set(LiveCompletionTiming {
            recorded: true,
            cache_hit: record.cache_hit,
            total_us: elapsed_us,
            l2_material_us: record.l2_material_us,
            l3_context_us: record.l3_context_us,
            decision_us: record.decision_us,
            returned_candidates: record.returned_candidates,
            l11_us: record.canonical_telemetry.l11_us,
            productive_v90_us: record.canonical_telemetry.productive_v90_us,
            field_producer_count: record.canonical_telemetry.field_producer_count,
            field_cache_disposition: Some(record.canonical_telemetry.cache_disposition.as_str()),
            field_generation: record.canonical_telemetry.field_generation,
        });
    });
    let stats = live_stats();
    stats.requests.fetch_add(1, Ordering::Relaxed);
    stats
        .raw_candidates
        .fetch_add(record.raw_candidates, Ordering::Relaxed);
    stats
        .returned_candidates
        .fetch_add(record.returned_candidates, Ordering::Relaxed);
    if record.returned_candidates == 0 {
        stats.no_candidate.fetch_add(1, Ordering::Relaxed);
    }
    stats
        .usage_supported
        .fetch_add(record.usage_supported, Ordering::Relaxed);
    stats
        .l3_supported
        .fetch_add(record.l3_supported, Ordering::Relaxed);
    stats
        .l3_evaluated
        .fetch_add(record.l3_evaluated, Ordering::Relaxed);
    stats
        .l3_suppressed
        .fetch_add(record.l3_suppressed, Ordering::Relaxed);
    match record.l4_action {
        Some(L4AllowedAction::Suggest) => {
            stats.l4_suggest.fetch_add(1, Ordering::Relaxed);
        }
        Some(L4AllowedAction::Wait) => {
            stats.l4_wait.fetch_add(1, Ordering::Relaxed);
        }
        Some(L4AllowedAction::Block) => {
            stats.l4_block.fetch_add(1, Ordering::Relaxed);
        }
        None => {}
    }
    stats
        .l4_attract
        .fetch_add(record.l4_signed.attract, Ordering::Relaxed);
    stats
        .l4_neutral
        .fetch_add(record.l4_signed.neutral, Ordering::Relaxed);
    stats
        .l4_repel
        .fetch_add(record.l4_signed.repel, Ordering::Relaxed);
    stats
        .l4_transition_hits
        .fetch_add(record.l4_signed.transition_hits, Ordering::Relaxed);
    stats
        .l4_transition_repels
        .fetch_add(record.l4_signed.transition_repels, Ordering::Relaxed);
    stats
        .l4_scene_memory_hits
        .fetch_add(record.l4_signed.scene_memory_hits, Ordering::Relaxed);
    if record.cache_hit {
        stats.cache_hits.fetch_add(1, Ordering::Relaxed);
    } else {
        stats.cache_misses.fetch_add(1, Ordering::Relaxed);
    }
    stats.total_us.fetch_add(elapsed_us, Ordering::Relaxed);
    update_max_atomic(&stats.max_us, elapsed_us);
    stats
        .l2_material_us
        .fetch_add(record.l2_material_us, Ordering::Relaxed);
    update_max_atomic(&stats.l2_material_max_us, record.l2_material_us);
    stats
        .l3_context_us
        .fetch_add(record.l3_context_us, Ordering::Relaxed);
    update_max_atomic(&stats.l3_context_max_us, record.l3_context_us);
    stats
        .decision_us
        .fetch_add(record.decision_us, Ordering::Relaxed);
    update_max_atomic(&stats.decision_max_us, record.decision_us);
}

fn live_stats() -> &'static LiveCandidateGateAtomicStats {
    static STATS: OnceLock<LiveCandidateGateAtomicStats> = OnceLock::new();
    STATS.get_or_init(LiveCandidateGateAtomicStats::default)
}

#[derive(Default)]
struct LiveCandidateGateAtomicStats {
    requests: AtomicU64,
    raw_candidates: AtomicU64,
    returned_candidates: AtomicU64,
    no_candidate: AtomicU64,
    usage_supported: AtomicU64,
    l3_supported: AtomicU64,
    l3_evaluated: AtomicU64,
    l3_suppressed: AtomicU64,
    l4_suggest: AtomicU64,
    l4_wait: AtomicU64,
    l4_block: AtomicU64,
    l4_attract: AtomicU64,
    l4_neutral: AtomicU64,
    l4_repel: AtomicU64,
    l4_transition_hits: AtomicU64,
    l4_transition_repels: AtomicU64,
    l4_scene_memory_hits: AtomicU64,
    cache_hits: AtomicU64,
    cache_misses: AtomicU64,
    total_us: AtomicU64,
    max_us: AtomicU64,
    l2_material_us: AtomicU64,
    l2_material_max_us: AtomicU64,
    l3_context_us: AtomicU64,
    l3_context_max_us: AtomicU64,
    decision_us: AtomicU64,
    decision_max_us: AtomicU64,
}

#[derive(Debug, Clone, Copy, Default)]
struct LiveSignedOutcomeStats {
    attract: u64,
    neutral: u64,
    repel: u64,
    transition_hits: u64,
    transition_repels: u64,
    scene_memory_hits: u64,
}

impl LiveSignedOutcomeStats {
    fn record(&mut self, signal: &super::l4_signed_memory::L4SignedMemorySignal) {
        if signal.signed_weight > 0.0 {
            self.attract = self.attract.saturating_add(1);
        } else if signal.signed_weight < 0.0 {
            self.repel = self.repel.saturating_add(1);
        } else {
            self.neutral = self.neutral.saturating_add(1);
        }
    }

    fn record_transition(&mut self, signal: &super::l4_signed_memory::L4SignedMemorySignal) {
        if signal.transition_attract_count > 0 || signal.transition_repel_count > 0 {
            self.transition_hits = self.transition_hits.saturating_add(1);
        }
        if signal.transition_repulsion > signal.transition_attraction
            && signal.transition_repel_count > 0
        {
            self.transition_repels = self.transition_repels.saturating_add(1);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct LiveGateRecord {
    raw_candidates: u64,
    returned_candidates: u64,
    usage_supported: u64,
    l3_supported: u64,
    l3_evaluated: u64,
    l3_suppressed: u64,
    l4_action: Option<L4AllowedAction>,
    l4_signed: LiveSignedOutcomeStats,
    cache_hit: bool,
    l2_material_us: u64,
    l3_context_us: u64,
    decision_us: u64,
    canonical_telemetry: super::l2_field::CanonicalFieldTelemetry,
}

fn live_completion_context_tail(context_prefix: &str) -> String {
    let mut tokens = context_prefix
        .split_whitespace()
        .rev()
        .take(5)
        .collect::<Vec<_>>();
    tokens.reverse();
    tokens.join(" ")
}

fn update_max_atomic(target: &AtomicU64, value: u64) {
    let mut current = target.load(Ordering::Relaxed);
    while value > current {
        match target.compare_exchange_weak(current, value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(next) => current = next,
        }
    }
}

fn structural_support(
    score: u32,
    l1_overlap: usize,
    l2_overlap: usize,
    motif_overlap: usize,
) -> f32 {
    let score_part = (score as f32 / 1600.0).clamp(0.0, 0.45);
    let l1_part = (l1_overlap.min(10) as f32) * 0.012;
    let l2_part = (l2_overlap.min(8) as f32) * 0.025;
    let motif_part = (motif_overlap.min(4) as f32) * 0.055;
    (score_part + l1_part + l2_part + motif_part).clamp(0.0, MAX_STRUCTURAL_SUPPORT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typing_transition::live_candidate::{
        live_completion_has_authority, live_suffix_has_display_authority,
    };

    #[test]
    fn td648_only_real_layout_repair_candidates_request_projection() {
        let unexpected = || panic!("a missing repair cannot request a projection");
        assert_eq!(unique_verified_layout_repair_target(&[], unexpected), None);
        let mut options = vec![layout_word_candidate(
            "ghbdtn",
            "привет".into(),
            L2ImeWordCandidateSource::ExactLayoutPhase,
            1,
        )];
        assert_eq!(
            unique_verified_layout_repair_target(&options, unexpected),
            None
        );
        let repair = |text: &str| {
            layout_word_candidate(
                "ghdbtn",
                text.into(),
                L2ImeWordCandidateSource::LayoutThenTypoPhase,
                1,
            )
        };
        options.push(repair("привет"));
        let mut called = false;
        let target = unique_verified_layout_repair_target(&options, || {
            called = true;
            None
        });
        assert!(called);
        assert_eq!(target, None);

        // A peek must not consume the first real repair. Cover an unrelated
        // source, an unrelated repair on either side, and deduplication.
        super::super::warm_up_l2_for_ime();
        let observed = "првиет";
        assert!(!crate::hot_field::HotFieldSnapshot::current()
            .layout_projection_has_phase_authority(observed));
        assert!(verified_lexical_replacement_relation(observed, "привет"));
        let check = |options: &[l2::L2ImeWordCandidate]| {
            assert_eq!(
                unique_verified_layout_repair_target(options, || Some(observed.into())).as_deref(),
                Some("привет")
            );
        };
        check(&options);
        options.push(repair("дома"));
        check(&options);
        options.reverse();
        check(&options);
        options.push(repair("привет"));
        check(&options);
    }

    #[test]
    fn cache_only_readout_preserves_complete_gate_and_does_no_work_on_miss() {
        super::super::warm_up_l2_for_ime();
        // Cold model loading can outlast the usage snapshot taken during warmup.
        super::super::refresh_usage_prior_for_live_worker();
        clear_live_completion_cache();
        let query = request("", "про");
        clear_last_live_completion_timing();
        assert_eq!(cached_live_completion_candidates(query.clone()), None);
        assert_eq!(
            last_live_completion_timing(),
            LiveCompletionTiming::default()
        );
        let candidates = live_completion_candidates(query.clone());
        assert!(!candidates.is_empty());
        assert_eq!(
            cached_live_completion_candidates(query.clone()),
            Some(candidates)
        );
        clear_live_completion_cache();
        clear_last_live_completion_timing();
        assert_eq!(cached_live_completion_candidates(query), None);
        assert_eq!(
            last_live_completion_timing(),
            LiveCompletionTiming::default()
        );
    }

    fn request<'a>(context_prefix: &'a str, partial: &'a str) -> LiveCompletionRequest<'a> {
        LiveCompletionRequest {
            context_prefix,
            partial,
            max_suffix_chars: 24,
            active_composition: true,
            allow_short_lexical: true,
            limit: 12,
        }
    }

    #[test]
    fn layout_surfaces_birth_as_typed_replacements_inside_the_shared_gate() {
        super::super::warm_up_l2_for_ime();
        let (input, expected, source) =
            ("ye;ty", "нужен", L2ImeWordCandidateSource::ExactLayoutPhase);
        let material = live_layout_candidates("", input);
        assert!(
            material.iter().any(|candidate| {
                candidate.surface == expected
                    && candidate.source == source
                    && candidate.kind == L2ImeWordCandidateKind::Replacement
            }),
            "input={input:?} material={material:?}"
        );

        let visible = live_completion_candidates(request("", input));
        assert!(
            visible.iter().any(|candidate| {
                candidate.surface == expected
                    && candidate.replacement
                    && candidate.suffix.is_empty()
            }),
            "input={input:?} visible={visible:?}"
        );
    }

    #[test]
    fn punctuation_shaped_layout_key_requires_physical_key_evidence() {
        super::super::warm_up_l2_for_ime();
        assert!(live_layout_candidates("", "hf,jfntn").is_empty());
    }

    #[test]
    fn ascii_lexical_neighbor_cannot_outrank_exact_layout_replacement() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("", "ytn"));

        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface == "нет"
                    && candidate.replacement
                    && candidate.source == "L1ExactLayoutCell32"
            }),
            "exact layout projection must remain visible: {candidates:?}"
        );
        assert_eq!(
            candidates.first().map(|candidate| candidate.surface.as_str()),
            Some("нет"),
            "exact layout projection must outrank layout-plus-typo and lexical neighbors: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .filter(|candidate| candidate.replacement)
                .all(|candidate| candidate.source != "L2LiveCandidateGate32"),
            "plain lexical proximity must not publish a full-token arrow candidate: {candidates:?}"
        );
    }

    fn authority_proposal() -> LiveCompletionProposal {
        LiveCompletionProposal {
            state_before: crate::nanda_wave::phase_field::hash_text("test-state"),
            scene: LiveCompletionScene::General,
            standalone_ime: false,
            terminal_command: false,
            surface: "пример".to_string(),
            suffix: "мер".to_string(),
            replacement: false,
            lane: LiveCandidateLane::ExactCompletion,
            replacement_target_evidence: ReplacementTargetEvidence::None,
            morphology_slots: Vec::new(),
            score: 0.7,
            rank_score: 0.7,
            field_strength: 0,
            source: "test",
            partial_len: 3,
            suffix_len: 3,
            partial_state_known: false,
            active_composition: true,
            allow_short_lexical: true,
            structural: 0.6,
            usage: 0.0,
            context_usage: 0.0,
            accepted: 0,
            common: false,
            hot: false,
            l2_center_grounded: false,
            l3_memory_supported: false,
            context_birth: false,
            completed_state_known: false,
            corrected_prefix_completion: false,
            l3_relation_class: 0,
            l4_transition_state_specific: false,
            l4_transition_attract_count: 0,
            l4_transition_repel_count: 0,
        }
    }

    #[test]
    fn common_english_completion_survives_shared_gate() {
        super::super::warm_up_l2_for_ime();
        let mut input = request("", "exi");
        input.limit = 8;
        let candidates = live_completion_candidates(input);

        assert_eq!(
            candidates
                .first()
                .map(|candidate| candidate.surface.as_str()),
            Some("exit"),
            "candidates={candidates:?}"
        );
    }

    #[test]
    fn live_gate_returns_typed_completions_and_tab_only_replacements() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("я хочу ", "пров"));
        assert!(
            candidates.iter().all(|candidate| {
                (candidate.surface.starts_with("пров")
                    && !candidate.replacement
                    && !candidate.suffix.is_empty())
                    || (candidate.replacement && candidate.suffix.is_empty())
            }),
            "live IME must type every completion/replacement operation: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.surface.starts_with("провер")),
            "expected useful провер* candidates, got {candidates:?}"
        );
    }

    #[test]
    fn l2_lattice_births_decoded_morphology_from_prefix() {
        super::super::warm_up_l2_for_ime();
        let candidates =
            live_l2_word_candidates("ну давай обновимся только без ", "перезагрузк", 12);

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.surface == "перезагрузки"),
            "trained morphology must enter the L2 lattice: {candidates:?}"
        );
        let visible =
            live_completion_candidates(request("ну давай обновимся только без ", "перезагрузк"));
        assert!(
            visible
                .iter()
                .any(|candidate| candidate.surface == "перезагрузки"),
            "a born morphology candidate must reach IME: {visible:?}"
        );
    }

    #[test]
    fn live_gate_types_authorized_short_prefix_candidates() {
        super::super::warm_up_l2_for_ime();
        let center_candidates = l2::ime_l2_word_candidates("я хочу ", "пр", 12);
        assert!(
            center_candidates
                .iter()
                .any(|candidate| candidate.kind == L2ImeWordCandidateKind::Completion),
            "short prefixes should be visible to L2 center memory, not prefix fallback: {center_candidates:?}"
        );

        let live_candidates = live_completion_candidates(request("я хочу ", "пр"));
        assert!(
            live_candidates.iter().all(|candidate| {
                (candidate.surface.starts_with("пр")
                    && !candidate.replacement
                    && !candidate.suffix.is_empty())
                    || (candidate.replacement && candidate.suffix.is_empty())
            }),
            "short-prefix candidates must expose a typed operation: {live_candidates:?}"
        );
    }

    #[test]
    fn one_letter_prefix_is_evaluated_but_requires_learned_authority() {
        super::super::warm_up_l2_for_ime();
        let material = live_l2_word_candidates("", "п", 12);
        let candidates = live_completion_candidates(request("", "п"));

        assert!(
            !material.is_empty(),
            "one-letter input must reach L2 candidate memory"
        );
        assert!(
            !candidates.is_empty()
                && candidates
                    .iter()
                    .all(|candidate| candidate.surface.starts_with('п')),
            "one-letter T9 display lane must be non-empty and prefix preserving: {candidates:?}"
        );
    }

    #[test]
    fn live_gate_keeps_same_length_typo_repair_tab_only() {
        super::super::warm_up_l2_for_ime();
        let raw = live_l2_word_candidates("", "звгрузи", 12);
        let candidates = live_completion_candidates(request("", "звгрузи"));
        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface == "загрузи"
                    && candidate.replacement
                    && candidate.suffix.is_empty()
            }),
            "same-length typo repair must be a Tab-only replacement: raw={raw:?}, selected={candidates:?}"
        );
    }

    #[test]
    fn live_gate_can_offer_a_longer_target_after_a_single_prefix_typo() {
        super::super::warm_up_l2_for_ime();
        let family = live_completion_candidates(request("", "переспектив"));
        let family_timing = last_live_completion_timing();
        assert!(
            family
                .iter()
                .any(|candidate| candidate.surface.starts_with("перспектив")),
            "corrected lexical family must remain visible: {family:?}"
        );
        eprintln!("corrected-prefix family timing: {family_timing:?}");
        let _ = live_completion_candidates(request("", "переспектив"));
        eprintln!(
            "corrected-prefix family hot timing: {:?}",
            last_live_completion_timing()
        );

        let candidates = live_completion_candidates(request("", "переспективн"));

        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface == "перспективнее" && candidate.suffix.is_empty()
            }),
            "corrected-prefix completion must remain a display-only replacement: {candidates:?}"
        );
    }

    #[test]
    fn fuzzy_l2_axis_keeps_missing_letter_prediction_basin_for_l3() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("нужно улучшить ось ", "предскз"));
        let timing = last_live_completion_timing();
        eprintln!("fuzzy L2+L3 prediction candidates={candidates:?} timing={timing:?}");

        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface.starts_with("предсказ")
                    && candidate.replacement
                    && candidate.suffix.is_empty()
            }),
            "the one-edit L2 field must pass the predicted family to L3: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.surface != "предмет"),
            "context may rank a lexical neighbor but cannot authorize an unrelated replacement: {candidates:?}"
        );
    }

    #[test]
    fn short_prefix_prediction_lattice_contains_context_target() {
        super::super::warm_up_l2_for_ime();
        let usage = super::super::usage_prior::snapshot_from_usage_events_for_tests(
            r#"{"ts":1,"kind":"confirmed_ime_prediction","word":"проверка","context":["нужна","быстрая"],"source":"ime","operation":"prediction_match","outcome":"confirmed_positive"}"#,
        );
        let context = super::super::llmwave::tokenize("нужна быстрая ");
        let prepared = usage.prepare_hot_context(&context);
        let frontier = usage.context_prefix_candidates(&prepared, "п", 8);
        assert!(
            super::super::l2::l2_decoder_contains_surface("проверка"),
            "the test target must exist in the active L2 decoder"
        );
        assert!(
            frontier
                .iter()
                .any(|candidate| candidate.word == "проверка"),
            "the accepted usage event must enter the context frontier: {frontier:?}"
        );
        let candidates = live_l3_context_birth_candidates(&context, "п", &usage, 4, true);
        let edits = live_l3_context_birth_candidates(&context, "пров", &usage, 4, false);
        assert!(edits
            .iter()
            .all(|candidate| !candidate.surface.starts_with("пров")));

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.surface == "проверка"),
            "L2 must keep the observed context target available to L3: {candidates:?}"
        );
    }

    #[test]
    fn fuzzy_context_birth_keeps_one_edit_prefix_as_display_replacement() {
        super::super::warm_up_l2_for_ime();
        let usage = super::super::usage_prior::snapshot_from_usage_events_for_tests(
            r#"{"ts":1,"kind":"confirmed_ime_prediction","word":"проверка","context":["нужна","быстрая"],"source":"ime","operation":"prediction_match","outcome":"confirmed_positive"}"#,
        );
        let context = super::super::llmwave::tokenize("нужна быстрая ");

        let candidates = live_l3_context_birth_candidates(&context, "провр", &usage, 4, false);

        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface == "проверка"
                    && candidate.kind == L2ImeWordCandidateKind::Replacement
                    && candidate.source == L2ImeWordCandidateSource::ContextPhase
            }),
            "candidates={candidates:?}"
        );
    }

    #[test]
    fn duplicate_l2_l3_surface_merges_evidence_without_losing_l2_source() {
        let mut l2_candidate = l2::L2ImeWordCandidate {
            surface: "проверка".to_string(),
            kind: L2ImeWordCandidateKind::Completion,
            source: L2ImeWordCandidateSource::LexicalPhase,
            score: 1_200,
            l1_overlap: 2,
            l2_overlap: 3,
            motif_overlap: 1,
            usage_prior: 0.01,
            context_prior: 0.0,
            accepted_count: 0,
            target_evidence: l2::L2ImeTargetEvidence::None,
            morphology_slots: Vec::new(),
        };
        let l3_candidate = l2::L2ImeWordCandidate {
            source: L2ImeWordCandidateSource::ContextPhase,
            score: 1_100,
            l1_overlap: 1,
            l2_overlap: 2,
            motif_overlap: 0,
            usage_prior: 0.08,
            context_prior: 0.12,
            accepted_count: 3,
            ..l2_candidate.clone()
        };

        merge_live_candidate_evidence(&mut l2_candidate, &l3_candidate);

        assert_eq!(l2_candidate.source, L2ImeWordCandidateSource::LexicalPhase);
        assert_eq!(l2_candidate.score, 1_200);
        assert_eq!(l2_candidate.l2_overlap, 3);
        assert_eq!(l2_candidate.context_prior, 0.12);
        assert_eq!(l2_candidate.accepted_count, 3);
    }

    #[test]
    fn context_specificity_is_bounded_and_does_not_bias_one_word_scenes() {
        assert_eq!(context_birth_specificity_prior(1), 0.0);
        assert_eq!(context_birth_specificity_prior(2), 0.020);
        assert_eq!(context_birth_specificity_prior(5), 0.080);
        assert_eq!(context_birth_specificity_prior(12), 0.080);
    }

    #[test]
    fn complete_exact_prefix_reserve_skips_redundant_replacement_readout() {
        let completion = |surface: String| l2::L2ImeWordCandidate {
            surface,
            kind: L2ImeWordCandidateKind::Completion,
            source: L2ImeWordCandidateSource::LexicalPhase,
            score: 1_000,
            l1_overlap: 3,
            l2_overlap: 3,
            motif_overlap: 2,
            usage_prior: 0.0,
            context_prior: 0.0,
            accepted_count: 0,
            target_evidence: l2::L2ImeTargetEvidence::None,
            morphology_slots: Vec::new(),
        };
        let exact = (0..MIN_EXACT_PREFIX_COMPETITORS)
            .map(|index| completion(format!("prefix{index}")))
            .collect::<Vec<_>>();

        assert!(!live_exact_prefix_field_is_thin("prefix", &exact, 12));
        assert!(live_exact_prefix_field_is_thin(
            "prefix",
            &exact[..MIN_EXACT_PREFIX_COMPETITORS - 1],
            12
        ));

        let mut damaged = exact;
        damaged[0].kind = L2ImeWordCandidateKind::Replacement;
        assert!(live_exact_prefix_field_is_thin("prefix", &damaged, 12));
    }

    #[test]
    fn td113_review_red_dense_exact_prefix_field_retains_distinct_deletion_repair() {
        super::super::warm_up_l2_for_ime();
        clear_live_completion_cache();

        let candidates = live_completion_candidates(request("", "кандидатс"));
        let exact_prefix_count = candidates
            .iter()
            .filter(|candidate| {
                !candidate.replacement && candidate.surface.starts_with("кандидатс")
            })
            .count();

        assert!(
            exact_prefix_count >= MIN_EXACT_PREFIX_COMPETITORS,
            "fixture must exercise a dense exact-prefix field: {candidates:?}"
        );
        assert!(
            candidates.iter().any(|candidate| {
                candidate.surface == "кандидат"
                    && candidate.replacement
                    && candidate.suffix.is_empty()
            }),
            "a dense completion field must not erase the distinct deletion repair кандидатс -> кандидат: {candidates:?}"
        );
        assert_eq!(
            candidates
                .iter()
                .map(|candidate| candidate.surface.as_str())
                .collect::<HashSet<_>>()
                .len(),
            candidates.len(),
            "public readout must remain surface-deduplicated: {candidates:?}"
        );
    }

    #[test]
    fn live_gate_keeps_boundary_edits_tab_only_in_preedit() {
        super::super::warm_up_l2_for_ime();
        let raw = live_l2_word_candidates("", "тоесть", 12);
        assert!(raw.len() <= live_l2_material_limit(12));
        let visible = live_completion_candidates(request("", "тоесть"));
        assert!(
            visible.iter().all(|candidate| {
                if candidate.surface == "то есть" || candidate.source == "BoundaryCell32" {
                    candidate.replacement && candidate.suffix.is_empty()
                } else {
                    !candidate.replacement || candidate.suffix.is_empty()
                }
            }),
            "boundary material must stay a Tab-only replacement: raw={raw:?}, selected={visible:?}"
        );
    }

    #[test]
    fn live_gate_does_not_split_known_word_form() {
        super::super::warm_up_l2_for_ime();
        let raw = live_l2_word_candidates("", "указать", 12);
        assert!(
            raw.iter()
                .all(|candidate| candidate.source != L2ImeWordCandidateSource::BoundaryPhase),
            "stable known words cannot gain boundary proposals: {raw:?}"
        );
    }

    #[test]
    fn live_gate_prefers_exact_prefix_continuation_from_l2_center() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("как будто нет ", "кандидат"));
        assert!(
            candidates
                .first()
                .is_some_and(|candidate| candidate.surface.starts_with("кандидат")),
            "кандидат should get L2 center continuations first, got {candidates:?}"
        );
    }

    #[test]
    fn live_gate_rejects_ungrounded_ngram_continuations() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("", "провв"));
        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.suffix != "раться"),
            "the synthetic проввраться continuation must not become visible: {candidates:?}"
        );
    }

    #[test]
    fn live_gate_records_candidate_metrics_without_raw_text() {
        clear_last_live_completion_timing();
        let before = live_candidate_gate_stats();
        let _ = live_completion_candidates(request("я хочу ", "пров"));
        let after = live_candidate_gate_stats();
        let timing = last_live_completion_timing();

        assert!(after.requests > before.requests);
        assert!(after.raw_candidates >= before.raw_candidates);
        assert!(after.returned_candidates >= before.returned_candidates);
        assert!(after.total_us >= before.total_us);
        assert!(timing.recorded);
        assert!(timing.total_us >= timing.l2_material_us);
        assert!(timing.total_us >= timing.l3_context_us);
        assert!(timing.total_us >= timing.decision_us);
    }

    #[test]
    fn live_gate_caps_short_prefix_material_pool() {
        super::super::warm_up_l2_for_ime();
        for partial in ["со", "пол", "дал", "чт"] {
            let candidates = live_l2_word_candidates("", partial, LIVE_L2_MATERIAL_CAP);
            assert!(
                candidates.len() <= LIVE_L2_MATERIAL_CAP,
                "live short-prefix readout must stay bounded for {partial:?}: {}",
                candidates.len()
            );
        }
    }

    #[test]
    fn live_gate_short_prefixes_stay_under_hot_readout_budget() {
        crate::hot_field::set_process_policy(crate::hot_field::HotFieldPolicy::ime());
        assert_eq!(
            crate::hot_field::process_policy(),
            crate::hot_field::HotFieldPolicy::ime()
        );
        assert!(super::super::warm_up_l2_for_ime());
        assert!(l2::ime_word_candidate_memory_is_warm());
        for partial in ["бу", "де", "дел"] {
            let started = Instant::now();
            let candidates = live_completion_candidates(request("", partial));
            let elapsed_us = started.elapsed().as_micros();
            assert!(
                !candidates.is_empty(),
                "hot-readout budget must measure candidate work for {partial:?}"
            );
            let budget_us = if cfg!(debug_assertions) {
                50_000
            } else {
                10_000
            };

            assert!(
                elapsed_us <= budget_us,
                "live short-prefix readout too slow for {partial:?}: {elapsed_us}us; candidates={candidates:?}"
            );
            assert!(candidates.iter().all(|candidate| {
                (candidate.surface.starts_with(partial)
                    && !candidate.replacement
                    && !candidate.suffix.is_empty())
                    || (candidate.replacement && candidate.suffix.is_empty())
            }), "short-prefix candidates must expose a typed operation for {partial:?}: {candidates:?}");
        }
    }

    #[test]
    fn unique_prefix_cache_misses_stay_under_hot_readout_budget() {
        crate::hot_field::set_process_policy(crate::hot_field::HotFieldPolicy::ime());
        assert_eq!(
            crate::hot_field::process_policy(),
            crate::hot_field::HotFieldPolicy::ime()
        );
        assert!(super::super::warm_up_l2_for_ime());
        assert!(l2::ime_word_candidate_memory_is_warm());
        super::super::warm_up_l3_phrase_memory();
        let mut timings = Vec::new();
        for partial in ["пол", "цел", "рас", "оста", "дост", "остан"] {
            let started = Instant::now();
            let candidates = live_completion_candidates(request("проверяем скорость ", partial));
            timings.push((partial, started.elapsed().as_micros(), candidates.len()));
            assert!(
                !candidates.is_empty(),
                "hot-readout budget must measure candidate work for {partial:?}"
            );
        }
        let max_us = timings
            .iter()
            .map(|(_, elapsed_us, _)| *elapsed_us)
            .max()
            .unwrap_or_default();
        let budget_us = if cfg!(debug_assertions) {
            50_000
        } else {
            1_500
        };
        eprintln!(
            "unique live prefix timings: {timings:?}; max={max_us}us; stages={}",
            live_candidate_gate_stats_json()
        );

        assert!(
            max_us <= budget_us,
            "unique live prefix readout exceeded {budget_us}us: {timings:?}"
        );
    }

    #[test]
    fn common_completion_outranks_rare_long_surface() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("подсказка не ", "оче"));

        assert_eq!(
            candidates
                .first()
                .map(|candidate| candidate.surface.as_str()),
            Some("очень"),
            "a stable common completion must outrank a rare long surface: {candidates:?}"
        );
    }

    #[test]
    fn generated_surface_without_lexical_binding_has_no_display_authority() {
        assert!(!live_completion_has_authority(&LiveCompletionProposal {
            partial_len: 4,
            suffix_len: 5,
            structural: 0.72,
            ..authority_proposal()
        }));
    }

    #[test]
    fn single_letter_suffix_still_needs_display_authority() {
        assert!(!live_suffix_has_display_authority(
            &LiveCompletionProposal {
                suffix_len: 1,
                suffix: "е".to_string(),
                score: 1.0,
                structural: 0.20,
                ..authority_proposal()
            }
        ));
        assert!(live_suffix_has_display_authority(&LiveCompletionProposal {
            suffix_len: 1,
            suffix: "е".to_string(),
            score: 0.70,
            structural: 0.20,
            usage: 0.10,
            accepted: 2,
            ..authority_proposal()
        }));
        assert!(live_suffix_has_display_authority(&LiveCompletionProposal {
            suffix_len: 1,
            suffix: "й".to_string(),
            score: 0.55,
            structural: 0.30,
            completed_state_known: true,
            corrected_prefix_completion: false,
            ..authority_proposal()
        }));
    }

    #[test]
    fn l2_known_state_completion_keeps_a_valid_instrumental_form_first() {
        super::super::warm_up_l2_for_ime();
        let candidates = live_completion_candidates(request("Мы с ", "тобо"));

        assert!(
            candidates
                .first()
                .is_some_and(|item| matches!(item.surface.as_str(), "тобой" | "тобою")),
            "both instrumental variants are valid; candidates={candidates:?}"
        );
    }

    #[test]
    fn short_mid_sentence_completion_needs_usage_authority() {
        assert!(!live_completion_has_authority(&LiveCompletionProposal {
            partial_len: 3,
            allow_short_lexical: false,
            common: true,
            hot: true,
            ..authority_proposal()
        }));
        assert!(live_completion_has_authority(&LiveCompletionProposal {
            partial_len: 3,
            allow_short_lexical: false,
            structural: 0.0,
            accepted: 1,
            ..authority_proposal()
        }));
    }

    #[test]
    fn long_surface_completion_needs_grounded_memory() {
        let ungrounded = LiveCompletionProposal {
            partial_len: 5,
            suffix_len: 6,
            structural: 0.60,
            ..authority_proposal()
        };
        assert!(!live_completion_has_authority(&ungrounded));
        assert!(live_completion_has_authority(&LiveCompletionProposal {
            l2_center_grounded: true,
            ..ungrounded.clone()
        }));
        assert!(live_completion_has_authority(&LiveCompletionProposal {
            l3_memory_supported: true,
            ..ungrounded
        }));
    }

    #[test]
    #[ignore = "diagnostic probe requires installed L1.1/L2 packages"]
    fn warmed_live_candidate_stage_probe() {
        let words = std::env::var("LAY_LIVE_LATENCY_WORDS")
            .expect("LAY_LIVE_LATENCY_WORDS must contain comma-separated lexical surfaces");
        super::super::warm_up_l2_for_ime();
        super::super::warm_up_l3_phrase_memory();
        let _ = live_completion_candidates(request("", "пр"));

        for (index, partial) in words
            .split(',')
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .enumerate()
        {
            clear_live_completion_cache();
            clear_last_live_completion_timing();
            let context = format!("latency-probe-{index} ");
            let candidates = live_completion_candidates(request(&context, partial));
            eprintln!(
                "warmed_live_candidate_stage token={partial:?} timing={:?} candidates={}",
                last_live_completion_timing(),
                candidates.len(),
            );
        }
    }
}
