// Candidate-source adapter for the IBus preedit surface. It may query shared
// L2/L3 memory, but does not rank candidates, mutate text, or emit IBus signals.

use lay::typing_cpu::{
    should_query_llmwave_phrase_suffix, ImeCandidateSource, LiveCompletionRequest,
    LiveCompletionTiming, TypingCpu,
};

impl LayIbusEngine {
    fn live_completion_input_is_active(&self) -> bool {
        !self.composition.buffer.is_empty()
            || (self.committed_tail.last_input_at.is_some()
                && !self.composition.preedit_fast.token.is_empty())
    }

    #[cfg(test)]
    fn semantic_phrase_candidates(&self) -> Vec<ImeCandidateProposal> {
        self.precognition_input()
            .map(|input| semantic_phrase_candidates_for_input(&input))
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn word_candidate_proposals(&self) -> Vec<ImeCandidateProposal> {
        self.precognition_input()
            .map(|input| word_candidate_proposals_for_input(&input))
            .unwrap_or_default()
    }

    fn live_word_readout_input<'a>(&self, tail: &'a str) -> Option<(&'a str, &'a str)> {
        if let Some(input) = split_last_ascii_layout_token(tail) {
            return Some(input);
        }
        if self
            .composition
            .preedit_fast
            .is_ascii_live_candidate_token()
            && tail.ends_with(self.composition.preedit_fast.token.as_str())
        {
            let split = tail
                .len()
                .saturating_sub(self.composition.preedit_fast.token.len());
            return Some(tail.split_at(split));
        }
        split_last_alphabetic_token(tail)
    }

    #[cfg(test)]
    fn llmwave_phrase_candidates_from_memory(
        &self,
        tail: &str,
        memory: &lay::nanda_wave::llmwave::LlmWaveMemory,
    ) -> Vec<ImeCandidateProposal> {
        let max_suffix_chars = self.precognition_max_suffix_chars();
        lay::nanda_wave::llmwave::phrase_forecast_candidates(tail, memory)
            .into_iter()
            .take(6)
            .filter_map(|candidate| {
                let suffix = lay::typing_cpu::phrase_candidate_suffix(
                    tail,
                    &candidate.text,
                    max_suffix_chars,
                )?;
                Some(ImeCandidateProposal::new(
                    suffix,
                    (candidate.energy - candidate.risk).clamp(0.0, 1.0),
                    ImeCandidateSource::L3Context,
                ))
            })
            .collect()
    }
}

fn split_last_ascii_layout_token(tail: &str) -> Option<(&str, &str)> {
    let (prefix, token) = lay::word_reader::split_last_ws_token(tail)?;
    let is_ascii_layout_token = token.is_ascii()
        && token.chars().any(|ch| ch.is_ascii_alphabetic())
        && token.chars().all(|ch| {
            ch.is_ascii_alphabetic() || lay::typing_cpu::is_ascii_layout_letter_symbol(ch)
        });
    is_ascii_layout_token.then_some((prefix, token))
}

fn semantic_phrase_readout_applicable(input: &PrecognitionInput) -> bool {
    input.correction_safety == lay::config::CorrectionSafety::Experimental
        && !LiveCompletionRequest::russian_prefix(&input.partial)
        && input.tail.trim_end().chars().count() >= 6
        && should_query_llmwave_phrase_suffix(&input.tail)
        && TypingCpu::phrase_memory_is_warm()
}

fn semantic_phrase_candidates_for_input(input: &PrecognitionInput) -> Vec<ImeCandidateProposal> {
    if !semantic_phrase_readout_applicable(input) {
        return Vec::new();
    }
    // Phrase memory is suffix-only. Whole-token replacements remain available
    // to correction routes but are not projected onto live IBus preedit.
    llmwave_phrase_candidates_for_input(&input.tail, input.max_suffix_chars)
}

#[cfg(test)]
fn word_candidate_proposals_for_input(input: &PrecognitionInput) -> Vec<ImeCandidateProposal> {
    word_candidate_readout_for_input(input).0
}

impl PrecognitionInput {
    fn needs_ime_warmup(&self) -> bool {
        !LiveCompletionRequest::russian_prefix(&self.partial)
            && !TypingCpu::ime_candidate_memory_is_warm()
    }
}

fn word_candidate_readout_for_input(
    input: &PrecognitionInput,
) -> (
    Vec<ImeCandidateProposal>,
    LiveCompletionTiming,
    Option<LiveCompletionOrigin>,
) {
    if input.correction_safety != lay::config::CorrectionSafety::Strict && input.needs_ime_warmup()
    {
        TypingCpu::ensure_ime_warmup_started();
    }
    let Some(request) = word_completion_request(input) else {
        return (Vec::new(), LiveCompletionTiming::default(), None);
    };
    let readout = TypingCpu::live_completion_readout_for_scene(request, input.scene);
    let timing = readout.timing;
    let origin = readout
        .candidates
        .first()
        .and_then(|row| row.completion_origin());
    (
        project_word_completion_candidates(readout.candidates),
        timing,
        origin,
    )
}

fn word_completion_request(input: &PrecognitionInput) -> Option<LiveCompletionRequest<'_>> {
    if input.correction_safety == lay::config::CorrectionSafety::Strict {
        return None;
    }
    if input.needs_ime_warmup() {
        return None;
    }
    let partial_len = input.partial.chars().count();
    let ru_surface = LiveCompletionRequest::russian_prefix(&input.partial)
        && input.partial.chars().all(char::is_lowercase);
    let ascii_layout_surface = input.partial.chars().any(|ch| ch.is_ascii_alphabetic())
        && input.partial.chars().all(|ch| {
            ch.is_ascii_alphabetic() || lay::typing_cpu::is_ascii_layout_letter_symbol(ch)
        });
    if partial_len < PREEDIT_RU_PREFIX_MIN_CHARS
        || !(ru_surface || (ascii_layout_surface && partial_len <= 18))
    {
        return None;
    }

    Some(LiveCompletionRequest {
        context_prefix: &input.context_prefix,
        partial: &input.partial,
        max_suffix_chars: input.max_suffix_chars,
        active_composition: input.active_composition,
        allow_short_lexical: true,
        limit: PREEDIT_RU_WAVE_CANDIDATE_LIMIT,
    })
}

fn project_word_completion_candidates(
    candidates: Vec<lay::typing_cpu::LiveCompletionCandidate>,
) -> Vec<ImeCandidateProposal> {
    // The shared candidate gate still owns and exposes replacement candidates
    // to correction routes. Live IBus preedit only projects suffix completion;
    // replacing the visible token after a background result is a disruptive UI
    // transition and is not passive completion.
    candidates
        .into_iter()
        .filter(|candidate| !candidate.replacement)
        .enumerate()
        .map(|(order, candidate)| {
            ImeCandidateProposal::new(
                candidate.suffix,
                candidate.score,
                ImeCandidateSource::L2Completion,
            )
            .with_authority_order(order)
        })
        .collect()
}

fn llmwave_phrase_candidates_for_input(
    tail: &str,
    max_suffix_chars: usize,
) -> Vec<ImeCandidateProposal> {
    TypingCpu::phrase_forecast_candidates(tail)
        .into_iter()
        .take(6)
        .filter_map(|candidate| {
            let suffix =
                lay::typing_cpu::phrase_candidate_suffix(tail, &candidate.text, max_suffix_chars)?;
            Some(ImeCandidateProposal::new(
                suffix,
                candidate.score,
                ImeCandidateSource::L3Context,
            ))
        })
        .collect()
}

// One witness for the settled native head. A semantic phrase, replacement
// or filtered leader cannot inherit it, even when its text happens to match.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PrecognitionBatch {
    pub(crate) proposals: Vec<ImeCandidateProposal>,
    head_origin: Option<LiveCompletionOrigin>,
}

impl PrecognitionBatch {
    fn new(proposals: Vec<ImeCandidateProposal>, origin: Option<LiveCompletionOrigin>) -> Self {
        let head_origin = origin.filter(|_| {
            proposals.first().is_some_and(|p| {
                p.source == ImeCandidateSource::L2Completion
                    && p.authority_order == Some(0)
                    && !p.is_replacement()
            })
        });
        Self {
            proposals,
            head_origin,
        }
    }
}

#[cfg(test)]
impl From<Vec<ImeCandidateProposal>> for PrecognitionBatch {
    fn from(proposals: Vec<ImeCandidateProposal>) -> Self {
        Self::new(proposals, None)
    }
}

pub(crate) fn materialize_precognition_candidates(input: &PrecognitionInput) -> PrecognitionBatch {
    materialize_precognition_candidates_observed(input).candidates
}

pub(crate) struct PrecognitionMaterializationTiming {
    pub(crate) total_us: u64,
    pub(crate) word_us: u64,
    pub(crate) semantic_us: u64,
    pub(crate) word: LiveCompletionTiming,
}

pub(crate) struct PrecognitionMaterialization {
    pub(crate) candidates: PrecognitionBatch,
    pub(crate) timing: PrecognitionMaterializationTiming,
}

pub(crate) fn materialize_precognition_candidates_observed(
    input: &PrecognitionInput,
) -> PrecognitionMaterialization {
    let timing_enabled = trace::enabled();
    let total_started = timing_enabled.then(Instant::now);
    let semantic_started = timing_enabled.then(Instant::now);
    let semantic_candidates = semantic_phrase_candidates_for_input(input);
    let semantic_us = elapsed_us(semantic_started);

    let word_started = timing_enabled.then(Instant::now);
    let (word_candidates, word_timing, origin) = word_candidate_readout_for_input(input);
    let word_us = elapsed_us(word_started);

    let mut proposals = Vec::with_capacity(semantic_candidates.len() + word_candidates.len());
    proposals.extend(semantic_candidates);
    proposals.extend(word_candidates);
    let candidates = PrecognitionBatch::new(select_precognition_material(input, proposals), origin);

    PrecognitionMaterialization {
        candidates,
        timing: PrecognitionMaterializationTiming {
            total_us: elapsed_us(total_started),
            word_us,
            semantic_us,
            word: word_timing,
        },
    }
}

fn select_precognition_material(
    input: &PrecognitionInput,
    mut proposals: Vec<ImeCandidateProposal>,
) -> Vec<ImeCandidateProposal> {
    proposals.retain(|proposal| {
        !proposal_repeats_declined_target(&input.declined_target_surfaces, &input.partial, proposal)
    });
    select_ime_candidate_proposals(ImeCandidateReadoutRequest {
        proposals: &proposals,
        limit: proposals.len(),
    })
}

fn cached_precognition_candidates(input: &PrecognitionInput) -> Option<PrecognitionBatch> {
    // This cache contains the entire shared word gate, but not the additional
    // experimental phrase source. Never omit that source on the inline route.
    if semantic_phrase_readout_applicable(input) {
        return None;
    }
    let candidates =
        TypingCpu::cached_live_readout_for_scene(word_completion_request(input)?, input.scene)?;
    let origin = candidates.first().and_then(|row| row.completion_origin());
    Some(PrecognitionBatch::new(
        select_precognition_material(input, project_word_completion_candidates(candidates)),
        origin,
    ))
}

fn proposal_repeats_declined_target(
    declined_target_surfaces: &[String],
    partial: &str,
    proposal: &ImeCandidateProposal,
) -> bool {
    declined_target_surfaces.iter().any(|target| {
        proposal
            .replacement
            .as_deref()
            .is_some_and(|replacement| replacement == target)
            || proposal.replacement.is_none()
                && target
                    .strip_prefix(partial)
                    .is_some_and(|suffix| suffix == proposal.suffix)
    })
}

fn elapsed_us(started: Option<Instant>) -> u64 {
    started
        .map(|started| started.elapsed().as_micros() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
pub(crate) mod preedit_readout_contract {
    use super::*;

    pub(crate) fn prepare_current_computation_readout(engine: &LayIbusEngine) {
        let stored_frame = engine.composition.pending_display_frame.clone();
        let frame = stored_frame
            .clone()
            .or_else(|| engine.capture_pending_reset_readout_frame())
            .expect("existing completion computation frame");
        assert!(engine.precognition_computation_identity_matches(&frame));
        let input = engine
            .precognition_input()
            .expect("actual current computation input");
        let material = materialize_precognition_candidates_observed(&input);
        assert!(!material.candidates.proposals.is_empty());
        assert_eq!(engine.precognition_input(), Some(input.clone()));
        assert_eq!(engine.composition.pending_display_frame, stored_frame);
        assert_eq!(
            cached_precognition_candidates(&input),
            Some(material.candidates)
        );
    }

    pub(crate) fn current_pending_readout(
        engine: &LayIbusEngine,
    ) -> (PrecognitionInput, Option<PrecognitionBatch>) {
        let frame = engine
            .composition
            .pending_display_frame
            .as_ref()
            .expect("pending completion frame");
        assert!(engine.precognition_computation_identity_matches(frame));
        assert!(engine.precognition_identity_matches(frame));
        assert!(engine.precognition_display_ready());
        let input = engine
            .precognition_input()
            .expect("actual current readout input");
        let cached = cached_precognition_candidates(&input);
        (input, cached)
    }

    fn completion_input(tail: &str, context_prefix: &str, partial: &str) -> PrecognitionInput {
        PrecognitionInput {
            tail: tail.into(),
            context_prefix: context_prefix.into(),
            partial: partial.into(),
            scene: lay::typing_cpu::LiveCompletionScene::General,
            max_suffix_chars: 16,
            active_composition: true,
            correction_safety: lay::config::CorrectionSafety::Normal,
            declined_target_surfaces: Vec::new(),
        }
    }

    #[test]
    fn td579_only_a_russian_open_word_can_cross_the_edit_limit() {
        for n in [17, 18, 19, 30, 31, 32, 33] {
            let part = "ё".repeat(n);
            let mut input = completion_input(&part, "", &part);
            if n < 32 {
                let request = word_completion_request(&input).expect("Russian completion");
                assert_eq!(request.partial, part);
                assert_eq!(request.max_suffix_chars, 16);
                assert!(!input.needs_ime_warmup());
            } else {
                assert!(word_completion_request(&input).is_none());
            }
            input.correction_safety = lay::config::CorrectionSafety::Strict;
            assert!(word_completion_request(&input).is_none());
        }
        for part in ["z".repeat(19), "б".repeat(18) + "a", "Ё".repeat(19)] {
            let input = completion_input(&part, "", &part);
            assert!(word_completion_request(&input).is_none());
        }
    }

    #[test]
    fn prediction_respects_strict_privacy_and_word_identity() {
        let input = completion_input("про", "", "про");
        assert!(!input.needs_ime_warmup());
        assert!(word_completion_request(&input).is_some());
        let mut another = input.clone();
        another.correction_safety = lay::config::CorrectionSafety::Strict;
        assert_ne!(input, another);
        assert!(word_completion_request(&another).is_none());
        assert!(word_candidate_readout_for_input(&another).0.is_empty());
        assert!(cached_precognition_candidates(&another).is_none());
    }

    #[test]
    fn td666_only_the_trusted_head_retains_its_origin() {
        assert!(TypingCpu::warm_l2_for_ime());
        TypingCpu::refresh_usage_memory_for_live_worker();
        let input = completion_input("Покажи план де", "Покажи план ", "де");
        let ordinary = materialize_precognition_candidates(&input);
        assert!(ordinary.head_origin.is_some());
        // Provenance is private to the batch. A public proposal stays usable
        // by consumers which construct the full original record.
        let other = ImeCandidateProposal {
            suffix: ordinary.proposals[0].suffix.clone(),
            replacement: None,
            confidence: ordinary.proposals[0].confidence,
            source: ImeCandidateSource::L2Completion,
            authority_order: Some(1),
        };
        assert_eq!(
            PrecognitionBatch::new(vec![other], ordinary.head_origin).head_origin,
            None
        );
        assert_eq!(cached_precognition_candidates(&input), Some(ordinary));
    }

    #[test]
    fn cached_projection_preserves_shared_order_and_declined_targets() {
        assert!(TypingCpu::warm_l2_for_ime());
        TypingCpu::refresh_usage_memory_for_live_worker();
        let mut input = completion_input("про", "", "про");
        let ordinary = materialize_precognition_candidates(&input);
        assert!(!ordinary.proposals.is_empty());
        // A previous personalised completion may legitimately withhold the origin.
        let raw = TypingCpu::cached_live_readout_for_scene(
            word_completion_request(&input).unwrap(),
            input.scene,
        )
        .unwrap();
        assert_eq!(ordinary.head_origin, raw[0].completion_origin());
        assert_eq!(
            cached_precognition_candidates(&input),
            Some(ordinary.clone())
        );
        input
            .declined_target_surfaces
            .push(format!("{}{}", input.partial, ordinary.proposals[0].suffix));
        let filtered = materialize_precognition_candidates(&input);
        assert!(!filtered
            .proposals
            .iter()
            .any(|candidate| candidate.suffix == ordinary.proposals[0].suffix));
        assert_eq!(filtered.head_origin, None);
        assert_eq!(cached_precognition_candidates(&input), Some(filtered));
        input.correction_safety = lay::config::CorrectionSafety::Strict;
        assert_eq!(cached_precognition_candidates(&input), None);
    }

    #[test]
    fn cached_projection_cannot_omit_applicable_semantic_source() {
        assert!(TypingCpu::warm_l2_for_ime());
        TypingCpu::warm_l3_phrase_memory();
        TypingCpu::refresh_usage_memory_for_live_worker();
        let mut input = completion_input("на улице опять идёт д", "на улице опять идёт ", "д");
        let _ = materialize_precognition_candidates(&input);
        assert!(cached_precognition_candidates(&input).is_some());
        input.correction_safety = lay::config::CorrectionSafety::Experimental;
        // Experimental phrase generation cannot become a second Russian
        // word producer. A genuinely separate phrase source still invalidates
        // the cached projection where it applies.
        assert!(!semantic_phrase_readout_applicable(&input));
        assert!(semantic_phrase_candidates_for_input(&input).is_empty());
        assert!(cached_precognition_candidates(&input).is_some());
        let mut ascii = completion_input("a fresh t", "a fresh ", "t");
        ascii.correction_safety = lay::config::CorrectionSafety::Experimental;
        assert!(semantic_phrase_readout_applicable(&ascii));
        assert_eq!(cached_precognition_candidates(&ascii), None);
    }

    #[test]
    fn preedit_rendering_does_not_own_l2_l3_material_acquisition() {
        let render = include_str!("preedit.rs");
        let readout = include_str!("preedit_readout.rs");
        let observed_field_call = concat!("TypingCpu::live_", "completion_readout_for_scene(");
        let old_observed_field_call = concat!("TypingCpu::live_", "completion_readout(");
        let legacy_field_call = concat!("TypingCpu::live_", "completion_candidates(");

        assert!(
            !render.contains(legacy_field_call)
                && !readout.contains(legacy_field_call)
                && !render.contains(observed_field_call)
                && !readout.contains(old_observed_field_call)
                && readout.matches(observed_field_call).count() == 1
                && !render.contains("semantic_phrase_candidates_for_input(")
                && !render.contains("word_candidate_proposals_for_input(")
                && readout.contains("pub(crate) fn materialize_precognition_candidates(")
                && readout.contains("llmwave_phrase_candidates_for_input("),
            "rendering must publish one asynchronously materialized readout"
        );
    }
}
