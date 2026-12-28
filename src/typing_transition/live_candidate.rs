//! Canonical live-candidate arbitration owned by the Typing Transition CPU.
//!
//! Producers may calculate evidence, but only `TransitionDecisionCore` may
//! admit, merge, and order candidates for a live IME readout.

use super::decision::TransitionDecisionCore;
use crate::nanda_wave::candidate_gate::LiveCompletionScene;
use crate::typing_cpu::{ImeCandidateProposal, ImeCandidateSource};
use std::collections::HashSet;

pub(crate) use super::target_evidence::ReplacementTargetEvidence;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveCandidateLane {
    ExactCompletion,
    LexicalRepairReplacement,
    CorrectedPrefixReplacement,
    GeneralReplacement,
    LayoutReplacement,
    BoundaryReplacement,
}

#[derive(Debug, Clone)]
pub(crate) struct LiveCompletionProposal {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained shared proof and diagnostic carrier; see build-boundary decision 2026-10-26"
        )
    )]
    pub(crate) state_before: u64,
    pub(crate) scene: LiveCompletionScene,
    /// Inventory membership only; effective after existing admission checks.
    pub(crate) terminal_command: bool,
    /// An uncontested personal choice may order already admitted suffixes only.
    pub(crate) standalone_ime: bool,
    pub(crate) surface: String,
    pub(crate) suffix: String,
    /// True when explicit Tab replaces the active token instead of appending.
    pub(crate) replacement: bool,
    pub(crate) lane: LiveCandidateLane,
    pub(crate) replacement_target_evidence: ReplacementTargetEvidence,
    pub(crate) morphology_slots: Vec<crate::correction_core::MorphologySlotIdentity>,
    pub(crate) score: f32,
    pub(crate) rank_score: f32,
    /// Unclamped phase-field strength. Ranking keeps this as a tie-break when
    /// later probabilistic signals saturate to the same score.
    pub(crate) field_strength: u32,
    pub(crate) source: &'static str,
    pub(crate) partial_len: usize,
    pub(crate) suffix_len: usize,
    /// The typed prefix is already an exact lexical state. This only settles a
    /// committed token; an active composition remains an open morphology lane.
    pub(crate) partial_state_known: bool,
    /// True only while the user is still editing this token in preedit. A
    /// committed clean token is a settled state, not an open suffix lane.
    pub(crate) active_composition: bool,
    pub(crate) allow_short_lexical: bool,
    pub(crate) structural: f32,
    pub(crate) usage: f32,
    pub(crate) context_usage: f32,
    pub(crate) accepted: u32,
    pub(crate) common: bool,
    pub(crate) hot: bool,
    pub(crate) l2_center_grounded: bool,
    pub(crate) l3_memory_supported: bool,
    pub(crate) context_birth: bool,
    pub(crate) completed_state_known: bool,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained shared proof and diagnostic carrier; see build-boundary decision 2026-10-26"
        )
    )]
    pub(crate) corrected_prefix_completion: bool,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained shared proof and diagnostic carrier; see build-boundary decision 2026-10-26"
        )
    )]
    pub(crate) l3_relation_class: u64,
    pub(crate) l4_transition_state_specific: bool,
    pub(crate) l4_transition_attract_count: u32,
    pub(crate) l4_transition_repel_count: u32,
}

impl LiveCompletionProposal {
    #[cfg(test)]
    pub(crate) fn common_target_evidence(&self) -> super::target_evidence::TargetEvidenceSetV1 {
        self.replacement_target_evidence.to_common()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SelectedLiveCompletion {
    pub(crate) surface: String,
    pub(crate) suffix: String,
    pub(crate) replacement: bool,
    pub(crate) score: f32,
    pub(crate) rank_score: f32,
    pub(crate) source: &'static str,
}

impl TransitionDecisionCore {
    pub(crate) fn select_live_completions(
        proposals: Vec<LiveCompletionProposal>,
        limit: usize,
    ) -> Vec<SelectedLiveCompletion> {
        if limit == 0 {
            return Vec::new();
        }
        let mut proposals = proposals
            .into_iter()
            .filter(|proposal| Self::admit_live_completion(proposal).visible())
            .collect::<Vec<_>>();
        retain_settled_state_continuations(&mut proposals);
        // This route only exposes display candidates. L4 attraction/repulsion
        // has already contributed to `rank_score`; mutation-oriented hidden
        // state must not erase a grounded L1.1/L2 candidate. The separate
        // Space/Tab apply route retains verifier and authority ownership.
        let mut selected = proposals;

        selected.sort_by(live_completion_order);
        let mut seen_surfaces = HashSet::new();
        let mut seen_suffixes = HashSet::new();
        selected.retain(|candidate| {
            seen_surfaces.insert(candidate.surface.clone())
                && (candidate.suffix.is_empty() || seen_suffixes.insert(candidate.suffix.clone()))
        });

        // Operators share one DecisionCore owner, but they do not share an
        // untyped top-k. Preserve a useful exact-prefix basin and one witness
        // from every independently born replacement lane. Per-lane caps then
        // prevent a broad replacement field from consuming the display.
        let exact_reserve_limit = limit.saturating_div(2).max(1);
        let exact_reserve = lane_reserve(
            &selected,
            LiveCandidateLane::ExactCompletion,
            exact_reserve_limit,
        );
        let layout_reserve = lane_reserve(&selected, LiveCandidateLane::LayoutReplacement, 1);
        let lexical_repair_reserve =
            lane_reserve(&selected, LiveCandidateLane::LexicalRepairReplacement, 1);
        let corrected_reserve = morphology_lane_reserve(
            &selected,
            LiveCandidateLane::CorrectedPrefixReplacement,
            limit,
        );
        let boundary_reserve = lane_reserve(&selected, LiveCandidateLane::BoundaryReplacement, 1);
        let general_reserve = lane_reserve(&selected, LiveCandidateLane::GeneralReplacement, 1);
        let mut bounded = Vec::with_capacity(limit);
        for candidate in exact_reserve
            .into_iter()
            .chain(layout_reserve)
            .chain(lexical_repair_reserve)
            .chain(boundary_reserve)
            .chain(general_reserve)
            .chain(corrected_reserve)
            .chain(selected)
        {
            if bounded
                .iter()
                .any(|current: &LiveCompletionProposal| current.surface == candidate.surface)
            {
                continue;
            }
            bounded.push(candidate);
            if bounded.len() == limit {
                break;
            }
        }
        bounded.sort_by(live_completion_order);
        bounded
            .into_iter()
            .map(|candidate| SelectedLiveCompletion {
                surface: candidate.surface,
                suffix: candidate.suffix,
                replacement: candidate.replacement,
                score: candidate.score,
                rank_score: candidate.rank_score,
                source: candidate.source,
            })
            .collect()
    }

    pub(crate) fn select_ime_readout(
        proposals: &[ImeCandidateProposal],
        limit: usize,
    ) -> Vec<ImeCandidateProposal> {
        if limit == 0 {
            return Vec::new();
        }
        let first_l2_order = proposals.iter().position(|proposal| {
            matches!(
                proposal.source,
                ImeCandidateSource::L2Completion | ImeCandidateSource::L2Replacement
            )
        });
        let mut selected = Vec::<(ImeCandidateProposal, usize)>::with_capacity(proposals.len());
        for (order, proposal) in proposals.iter().enumerate() {
            let source_already_admitted = matches!(
                proposal.source,
                ImeCandidateSource::L2Completion | ImeCandidateSource::L2Replacement
            ) && first_l2_order == Some(order);
            // The producer has already admitted and ordered these endings.
            // A one-letter extension can occur anywhere in that list.
            let mut suffix = proposal.suffix.chars();
            let ordered_ending = proposal.source == ImeCandidateSource::L2Completion
                && proposal.authority_order.is_some()
                && suffix
                    .next()
                    .is_some_and(crate::keyboard::is_cyrillic_letter)
                && suffix.next().is_none();
            if !proposal.is_replacement()
                && !source_already_admitted
                && !ordered_ending
                && !crate::typing_cpu::is_allowed_visible_completion_suffix(&proposal.suffix)
            {
                continue;
            }
            if let Some(existing) = selected
                .iter_mut()
                .find(|(candidate, _)| candidate.display_text() == proposal.display_text())
            {
                let proposal_owns_order =
                    match (proposal.authority_order, existing.0.authority_order) {
                        (Some(proposal_order), Some(existing_order)) => {
                            proposal_order < existing_order
                        }
                        (Some(_), None) => true,
                        (None, Some(_)) => false,
                        (None, None) => proposal.confidence > existing.0.confidence,
                    };
                if proposal_owns_order {
                    existing.0 = proposal.clone();
                    existing.1 = order;
                }
                continue;
            }
            selected.push((proposal.clone(), order));
        }
        selected.sort_by(|left, right| {
            match (left.0.authority_order, right.0.authority_order) {
                (Some(left_order), Some(right_order)) => left_order.cmp(&right_order),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => right.0.confidence.total_cmp(&left.0.confidence),
            }
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.0.display_text().cmp(right.0.display_text()))
        });
        selected.truncate(limit);
        selected.into_iter().map(|(proposal, _)| proposal).collect()
    }
}

fn live_completion_order(
    left: &LiveCompletionProposal,
    right: &LiveCompletionProposal,
) -> std::cmp::Ordering {
    let personal = |p: &LiveCompletionProposal| {
        p.scene == LiveCompletionScene::General
            && p.standalone_ime
            && p.lane == LiveCandidateLane::ExactCompletion
            && !p.replacement
    };
    // A confirmed choice for this exact transition outranks the terminal default.
    let confirmed = |p: &LiveCompletionProposal| {
        p.scene == LiveCompletionScene::Terminal
            && p.l4_transition_state_specific
            && p.l4_transition_attract_count > p.l4_transition_repel_count
    };
    let command = |p: &LiveCompletionProposal| {
        p.scene == LiveCompletionScene::Terminal
            && p.lane == LiveCandidateLane::ExactCompletion
            && !p.replacement
            && p.terminal_command
    };
    confirmed(right)
        .cmp(&confirmed(left))
        .then_with(|| command(right).cmp(&command(left)))
        .then_with(|| personal(right).cmp(&personal(left)))
        .then_with(|| right.rank_score.total_cmp(&left.rank_score))
        .then_with(|| right.field_strength.cmp(&left.field_strength))
        .then_with(|| left.suffix_len.cmp(&right.suffix_len))
        .then_with(|| left.surface.cmp(&right.surface))
}

fn lane_reserve(
    candidates: &[LiveCompletionProposal],
    lane: LiveCandidateLane,
    limit: usize,
) -> Vec<LiveCompletionProposal> {
    candidates
        .iter()
        .filter(|candidate| candidate.lane == lane)
        .take(limit)
        .cloned()
        .collect()
}

fn morphology_lane_reserve(
    candidates: &[LiveCompletionProposal],
    lane: LiveCandidateLane,
    limit: usize,
) -> Vec<LiveCompletionProposal> {
    let mut selected = Vec::with_capacity(limit);
    let mut seen = HashSet::new();
    for candidate in candidates.iter().filter(|candidate| candidate.lane == lane) {
        if candidate.morphology_slots.is_empty()
            || !candidate
                .morphology_slots
                .iter()
                .copied()
                .any(|identity| !seen.contains(&identity))
        {
            continue;
        }
        seen.extend(candidate.morphology_slots.iter().copied());
        selected.push(candidate.clone());
        if selected.len() == limit {
            break;
        }
    }
    selected
}

fn retain_settled_state_continuations(proposals: &mut Vec<LiveCompletionProposal>) {
    let unique_grounded_single_suffix = {
        let mut suffixes = proposals
            .iter()
            .filter(|proposal| {
                proposal.partial_state_known
                    && !proposal.active_composition
                    && proposal.partial_len > 3
                    && !independent_continuation_evidence(proposal)
                    && proposal.suffix_len == 1
                    && proposal.l2_center_grounded
                    && proposal.completed_state_known
            })
            .map(|proposal| proposal.suffix.as_str())
            .collect::<HashSet<_>>();
        (suffixes.len() == 1)
            .then(|| suffixes.drain().next().map(str::to_owned))
            .flatten()
    };

    proposals.retain(|proposal| {
        proposal.replacement
            || !proposal.partial_state_known
            || proposal.active_composition
            || proposal.partial_len <= 3
            || independent_continuation_evidence(proposal)
            || (proposal.suffix_len == 1
                && unique_grounded_single_suffix.as_deref() == Some(proposal.suffix.as_str()))
    });
}

fn independent_continuation_evidence(candidate: &LiveCompletionProposal) -> bool {
    candidate.context_birth
        || candidate.l3_memory_supported
        || candidate.context_usage >= 0.018
        || candidate.accepted >= 1
        || (candidate.l4_transition_state_specific
            && candidate.l4_transition_attract_count > candidate.l4_transition_repel_count)
}

#[cfg(test)]
pub(crate) fn live_completion_has_authority(candidate: &LiveCompletionProposal) -> bool {
    TransitionDecisionCore::admit_live_completion(candidate).candidate_visible
}

#[cfg(test)]
pub(crate) fn live_suffix_has_display_authority(candidate: &LiveCompletionProposal) -> bool {
    TransitionDecisionCore::admit_live_completion(candidate).suffix_visible
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typing_cpu::{ImeCandidateProposal, ImeCandidateSource};

    fn completion(surface: &str, suffix: &str, rank_score: f32) -> LiveCompletionProposal {
        LiveCompletionProposal {
            state_before: crate::nanda_wave::phase_field::hash_text("test-state"),
            scene: LiveCompletionScene::General,
            standalone_ime: false,
            terminal_command: false,
            surface: surface.to_string(),
            suffix: suffix.to_string(),
            replacement: suffix.is_empty(),
            lane: if suffix.is_empty() {
                LiveCandidateLane::GeneralReplacement
            } else {
                LiveCandidateLane::ExactCompletion
            },
            replacement_target_evidence: ReplacementTargetEvidence::None,
            morphology_slots: Vec::new(),
            score: rank_score.clamp(0.0, 1.0),
            rank_score,
            field_strength: 0,
            source: "test",
            partial_len: 4,
            suffix_len: suffix.chars().count(),
            partial_state_known: false,
            active_composition: true,
            allow_short_lexical: true,
            structural: 0.5,
            usage: 0.0,
            context_usage: 0.0,
            accepted: 0,
            common: true,
            hot: false,
            l2_center_grounded: true,
            l3_memory_supported: false,
            context_birth: false,
            completed_state_known: true,
            corrected_prefix_completion: false,
            l3_relation_class: 0,
            l4_transition_state_specific: false,
            l4_transition_attract_count: 0,
            l4_transition_repel_count: 0,
        }
    }

    #[test]
    fn td530_preference_changes_only_the_order_of_visible_general_suffixes() {
        let leader = completion("обычный", "ный", 0.9);
        let mut chosen = completion("обычай", "ай", 0.1);
        chosen.standalone_ime = true;
        chosen.accepted = 5;
        let select = |item: LiveCompletionProposal| {
            let mut first = leader.clone();
            first.scene = item.scene;
            TransitionDecisionCore::select_live_completions(vec![first, item], 1)
        };
        let result = select(chosen.clone());
        assert_eq!(result[0].surface, "обычай");
        assert_eq!(result[0].score, chosen.score);
        assert_eq!(result[0].rank_score, chosen.rank_score);
        let mut terminal = chosen.clone();
        terminal.scene = LiveCompletionScene::Terminal;
        assert_eq!(select(terminal)[0].surface, "обычный");
        let mut denied = chosen;
        denied.active_composition = false;
        denied.partial_state_known = true;
        assert_eq!(select(denied)[0].surface, "обычный");
    }

    #[test]
    fn decision_core_is_the_live_completion_sort_owner() {
        let selected = TransitionDecisionCore::select_live_completions(
            vec![
                completion("провод", "од", 0.4),
                completion("проверка", "ерка", 0.8),
            ],
            8,
        );
        assert_eq!(selected[0].surface, "проверка");
    }

    #[test]
    fn terminal_command_preference_keeps_confirmed_l4_and_general_order() {
        let mut ordinary = completion("gif", "f", 0.9);
        let mut command = completion("git", "t", 0.4);
        ordinary.partial_len = 2;
        command.partial_len = 2;
        command.terminal_command = true;
        let general = TransitionDecisionCore::select_live_completions(
            vec![ordinary.clone(), command.clone()],
            2,
        );
        assert_eq!(general[0].surface, "gif");
        ordinary.scene = LiveCompletionScene::Terminal;
        command.scene = LiveCompletionScene::Terminal;
        let terminal = TransitionDecisionCore::select_live_completions(
            vec![ordinary.clone(), command.clone()],
            2,
        );
        assert_eq!(terminal[0].surface, "git");
        ordinary.l4_transition_state_specific = true;
        ordinary.l4_transition_attract_count = 2;
        ordinary.l4_transition_repel_count = 1;
        let confirmed = TransitionDecisionCore::select_live_completions(
            vec![ordinary.clone(), command.clone()],
            2,
        );
        assert_eq!(confirmed[0].surface, "gif");
        ordinary.l4_transition_repel_count = 2;
        let tied = TransitionDecisionCore::select_live_completions(vec![ordinary, command], 2);
        assert_eq!(tied[0].surface, "git");
    }

    #[test]
    fn terminal_command_preference_cannot_admit_ungrounded_or_replacement() {
        let ordinary = completion("git", "t", 0.4);
        let mut ungrounded = completion("unknown", "nown", 1.0);
        ungrounded.scene = LiveCompletionScene::Terminal;
        ungrounded.terminal_command = true;
        ungrounded.common = false;
        ungrounded.l2_center_grounded = false;
        ungrounded.completed_state_known = false;
        ungrounded.structural = 0.0;
        let mut replacement = completion("replacement", "", 1.0);
        replacement.scene = LiveCompletionScene::Terminal;
        replacement.terminal_command = true;
        let selected = TransitionDecisionCore::select_live_completions(
            vec![ordinary, ungrounded, replacement],
            4,
        );
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].surface, "git");
        assert!(!selected[0].replacement);
    }

    #[test]
    fn decision_core_requires_grounding_for_known_prefix_extension() {
        let mut weak_extension = completion("known-extension", "extension", 0.9);
        weak_extension.partial_len = 3;
        weak_extension.partial_state_known = true;
        weak_extension.l2_center_grounded = false;
        weak_extension.completed_state_known = false;
        assert!(
            TransitionDecisionCore::select_live_completions(vec![weak_extension.clone()], 8)
                .is_empty()
        );

        weak_extension.l2_center_grounded = true;
        weak_extension.completed_state_known = true;
        let grounded =
            TransitionDecisionCore::select_live_completions(vec![weak_extension.clone()], 8);
        assert_eq!(grounded.len(), 1);

        weak_extension.l2_center_grounded = false;
        weak_extension.completed_state_known = false;
        weak_extension.context_birth = true;
        weak_extension.l3_memory_supported = true;
        let selected = TransitionDecisionCore::select_live_completions(vec![weak_extension], 8);
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn bounded_readout_preserves_exact_and_corrected_prefix_lanes() {
        let mut proposals = Vec::new();
        for index in 0..8 {
            let mut candidate = completion(
                &format!("corrected-{index}"),
                "",
                0.90 - index as f32 * 0.01,
            );
            candidate.corrected_prefix_completion = true;
            candidate.lane = LiveCandidateLane::CorrectedPrefixReplacement;
            candidate.replacement_target_evidence = ReplacementTargetEvidence::VerifiedLexicalEdit;
            proposals.push(candidate);
        }
        proposals.push(completion("exact-continuation", "continuation", 0.40));

        let selected = TransitionDecisionCore::select_live_completions(proposals, 4);

        assert!(selected
            .iter()
            .any(|candidate| candidate.surface == "exact-continuation"));
        assert!(selected.iter().any(|candidate| candidate.suffix.is_empty()));
    }

    #[test]
    fn settled_exact_state_abstains_on_competing_unconfirmed_endings() {
        let mut first = completion("center-a", "а", 0.8);
        first.partial_state_known = true;
        first.active_composition = false;
        let mut second = completion("center-b", "б", 0.7);
        second.partial_state_known = true;
        second.active_composition = false;

        let selected = TransitionDecisionCore::select_live_completions(vec![first, second], 8);

        assert!(selected.is_empty());
    }

    #[test]
    fn settled_exact_state_abstains_without_independent_ending_evidence() {
        let mut proposal = completion("center-a", "а", 0.8);
        proposal.partial_state_known = true;
        proposal.active_composition = false;

        let selected = TransitionDecisionCore::select_live_completions(vec![proposal], 8);

        assert!(selected.is_empty());
    }

    #[test]
    fn settled_exact_state_keeps_independently_supported_continuation() {
        let mut proposal = completion("center-a", "ending", 0.8);
        proposal.partial_state_known = true;
        proposal.active_composition = false;
        proposal.context_birth = true;
        proposal.l3_memory_supported = true;

        let selected = TransitionDecisionCore::select_live_completions(vec![proposal], 8);

        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn l4_negative_witness_cannot_erase_a_grounded_display_candidate() {
        let mut candidate = completion("проверка", "ерка", 0.42);
        candidate.l2_center_grounded = true;
        candidate.completed_state_known = true;
        candidate.l4_transition_state_specific = true;
        candidate.l4_transition_attract_count = 0;
        candidate.l4_transition_repel_count = 4;

        let selected = TransitionDecisionCore::select_live_completions(vec![candidate], 8);

        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].surface, "проверка");
        assert_eq!(selected[0].suffix, "ерка");
    }

    #[test]
    fn ime_projection_preserves_single_core_order_and_deduplicates() {
        let proposals = vec![
            ImeCandidateProposal::new("ождь", 0.7, ImeCandidateSource::L3Context),
            ImeCandidateProposal::new("ождь", 0.9, ImeCandidateSource::L2Completion),
            ImeCandidateProposal::new("ень", 0.8, ImeCandidateSource::L2Completion),
        ];
        let selected = TransitionDecisionCore::select_ime_readout(&proposals, 8);
        assert_eq!(
            selected
                .iter()
                .map(|proposal| proposal.display_text())
                .collect::<Vec<_>>(),
            vec!["ождь", "ень"]
        );
    }

    #[test]
    fn authorized_l2_single_letter_suffix_reaches_ime_readout() {
        let proposals = vec![ImeCandidateProposal::new(
            "ь",
            0.9,
            ImeCandidateSource::L2Completion,
        )];

        let selected = TransitionDecisionCore::select_ime_readout(&proposals, 8);
        assert_eq!(selected[0].display_text(), "ь");

        let completion =
            |suffix: &str| ImeCandidateProposal::new(suffix, 0.4, ImeCandidateSource::L2Completion);
        let ordered = ["ель", "ь", "а", "ё", "е", "м", "ю", "в", "т", "я", "у", "Ё"]
            .into_iter()
            .enumerate()
            .map(|(index, suffix)| completion(suffix).with_authority_order(index))
            .collect::<Vec<_>>();
        let mut mixed = ordered.clone();
        mixed.push(completion("ь").with_authority_order(12));
        mixed.extend(
            ["", "x", "!", " ", " ф", "ф ", "1"].map(|s| completion(s).with_authority_order(13)),
        );
        mixed.push(completion("ф"));
        mixed.push(
            ImeCandidateProposal::new("ф", 1., ImeCandidateSource::L3Context)
                .with_authority_order(14),
        );
        assert_eq!(
            TransitionDecisionCore::select_ime_readout(&mixed, 24),
            ordered
        );
        for limit in 0..=ordered.len() {
            assert_eq!(
                TransitionDecisionCore::select_ime_readout(&mixed, limit),
                ordered[..limit]
            );
        }
    }

    #[test]
    fn typed_replacement_survives_ime_readout_without_becoming_a_suffix() {
        let proposals = vec![ImeCandidateProposal::replacement(
            "работает",
            0.9,
            ImeCandidateSource::L2Replacement,
        )];

        let selected = TransitionDecisionCore::select_ime_readout(&proposals, 8);
        assert_eq!(selected[0].display_text(), "работает");
        assert!(selected[0].is_replacement());
    }

    #[test]
    fn live_candidate_projects_the_exact_replacement_evidence_value() {
        for replacement_target_evidence in [
            ReplacementTargetEvidence::None,
            ReplacementTargetEvidence::ExactLayoutProjection,
            ReplacementTargetEvidence::VerifiedLexicalEdit,
            ReplacementTargetEvidence::ContextBoundLexicalEdit,
            ReplacementTargetEvidence::VerifiedBoundary,
        ] {
            let mut candidate = completion("candidate", "", 0.5);
            candidate.replacement_target_evidence = replacement_target_evidence;
            assert_eq!(
                candidate.common_target_evidence(),
                replacement_target_evidence.to_common()
            );
        }
    }
}
