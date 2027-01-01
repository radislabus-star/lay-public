// Private resolution authority for the L2 candidate lattice. This file is
// included by `candidate.rs`, so it can use lattice state without widening the
// typing-transition API.

fn resolve_l2_lattice(
    mut lattice: L2CandidateLattice,
    mode: DecisionEvidenceMode<'_>,
) -> (CorrectionResolution, CandidateDecisionTiming) {
    let retained_conflict = match lattice.retained_exact {
        RetainedExactSlot::Empty => false,
        RetainedExactSlot::Candidate(candidate) => {
            lattice.candidates.insert(0, candidate);
            false
        }
        RetainedExactSlot::Conflict => true,
    };
    if !lattice.lexical_authority_context.owns_canonical_l2_field() {
        if let Some(authority) = &lattice.l2_field_authority {
            crate::nanda_wave::l2_field::bridge::apply_authority_to_candidate_lattice(
                &mut lattice.candidates,
                authority,
            );
        }
    }
    let mut decision_batch = if retained_conflict {
        CandidateDecisionBatch::no_selection()
    } else {
        TransitionDecisionCore::evaluate_candidates_with_authority_context(
            &lattice.event,
            &lattice.candidates,
            lattice.policy,
            mode,
            &lattice.lexical_authority_context,
        )
    };
    if matches!(mode, DecisionEvidenceMode::FullField(_))
        && lattice.policy.correction_safety == crate::config::CorrectionSafety::Normal
    {
        keep_known_english_source(
            &lattice.event.original,
            &mut lattice.candidates,
            &mut decision_batch,
        );
    }
    let selected = decision_batch.selected_candidate.clone();
    let decision = selected.as_ref().map(|candidate| CorrectionDecision {
        replacement: candidate.replacement.clone(),
        source: candidate.source,
    });
    let scoreboard = CorrectionScoreboard::from_candidates(&lattice.candidates, &decision_batch);
    let candidate_scores =
        CorrectionCandidateScoreTrace::from_decision_batch(&lattice.candidates, &decision_batch);
    let selected_transition = decision_batch.selected_transition.clone();

    let timing = decision_batch.timing;
    (
        CorrectionResolution {
            event: lattice.event,
            candidates: lattice.candidates,
            selected,
            decision,
            scoreboard,
            candidate_scores,
            selected_transition,
        },
        timing,
    )
}

fn keep_known_english_source(
    original: &str,
    candidates: &mut [UnifiedCorrectionCandidate],
    decision: &mut CandidateDecisionBatch,
) {
    use crate::candidate_contract::CorrectionSourceRole;
    use crate::correction_core::{CandidateGateAction, CandidateGateDecision};

    let Some(index) = decision.selected_index.filter(|_| {
        decision
            .selected_candidate
            .as_ref()
            .is_some_and(|candidate| {
                candidate.origin.source_role() == CorrectionSourceRole::Layout
                    && candidate.closed_exact_layout_certificate().is_none()
                    && candidate
                        .replacement
                        .split_whitespace()
                        .next_back()
                        .is_some_and(|word| word.chars().any(crate::keyboard::is_cyrillic_letter))
            })
            && crate::typing_context::protects_english_layout_in_full_field(original)
    }) else {
        return;
    };
    // Reject the existing decision once. Do not rank again or promote another
    // candidate as a consequence of protecting the input.
    candidates[index].gate = CandidateGateDecision {
        action: CandidateGateAction::KeepOriginal,
        reason: "known_english_short_layout_source",
    };
    decision.selected_index = None;
    decision.selected_candidate = None;
    decision.selected_evaluation = None;
    decision.selected_transition = None;
}

#[cfg(test)]
mod resolution_tests {
    use super::*;
    use crate::candidate_contract::CandidateOrigin;
    use crate::correction_core::{
        CandidateGateAction, CandidateGateDecision, CorrectionDecisionSource, TypingErrorClass,
        TypingErrorEvent, UnifiedCorrectionCandidate,
    };

    #[test]
    fn private_authority_is_the_only_lattice_to_resolution_path() {
        let mut lattice = L2CandidateLattice::new(TypingErrorEvent {
            original: "провека ".to_string(),
            core: "провека".to_string(),
            current_word: "провека".to_string(),
            input_class: TypingErrorClass::MissingLetter,
        });
        lattice.push_source(Some(UnifiedCorrectionCandidate::new(
            "проверка ",
            CorrectionDecisionSource::Nanda,
            CandidateOrigin::L2Surface,
            "L2SurfaceMotifCell32",
            TypingErrorClass::MissingLetter,
            CandidateGateDecision {
                action: CandidateGateAction::Eligible,
                reason: "test",
            },
        )));

        let resolution = lattice.into_resolution();
        assert!(resolution.selected.is_some());

        // The narrow known-word case is reachable through the ordinary selection;
        // the full probe covers the independent canonical producer with real models.
        let event = TypingErrorEvent {
            original: "the tot ".to_string(),
            core: "the tot".to_string(),
            current_word: "tot".to_string(),
            input_class: TypingErrorClass::WrongLayout,
        };
        let mut lattice = L2CandidateLattice::with_options(
            event,
            &crate::nanda_wave::WaveOptions::default(),
            crate::config::CorrectionSafety::Normal,
        );
        lattice.push_source(Some(UnifiedCorrectionCandidate::new(
            "the еще ",
            CorrectionDecisionSource::Deterministic,
            CandidateOrigin::Layout,
            "contextual_layout_en_to_ru",
            TypingErrorClass::WrongLayout,
            CandidateGateDecision {
                action: CandidateGateAction::Eligible,
                reason: "class_allows_apply",
            },
        )));
        let result = lattice.into_resolution();
        assert!(result.selected.is_none());
        assert!(result.selected_transition.is_none());
        assert_eq!(result.scoreboard.apply_candidates, 0);
        assert_eq!(result.scoreboard.keep_original_candidates, 1);
        let surface = result
            .candidates
            .iter()
            .find(|candidate| candidate.replacement == "the еще ")
            .unwrap();
        let trace = result
            .candidate_scores
            .iter()
            .find(|candidate| candidate.replacement == "the еще ")
            .unwrap();
        assert_eq!(surface.gate.reason, "known_english_short_layout_source");
        assert_eq!(trace.gate_reason, surface.gate.reason);
        assert!(!trace.selected);

        for (original, replacement, protect) in [
            ("ult ", "где ", true),
            ("tot ", "еще ", true),
            ("the tot ", "the еще ", true),
            ("the ult ", "the где ", true),
            ("the Tot ", "the Еще ", true),
            ("I tot ", "I еще ", true),
            ("open yt ", "open не ", true),
            ("Open yt ", "Open не ", true),
            ("find yt ", "find не ", true),
            ("скажи ult ", "скажи где ", false),
            ("скажи tot ", "скажи еще ", false),
            ("вот the tot ", "вот the еще ", false),
            ("chrome yt ", "chrome не ", false),
            ("Chrome yt ", "Chrome не ", false),
            ("wechat yt ", "wechat не ", false),
            ("yt ", "не ", false),
            ("rfr ", "как ", false),
        ] {
            for source in [
                CorrectionDecisionSource::Deterministic,
                CorrectionDecisionSource::Nanda,
            ] {
                let selected = UnifiedCorrectionCandidate::new(
                    replacement,
                    source,
                    CandidateOrigin::Layout,
                    "layout_fixture",
                    TypingErrorClass::WrongLayout,
                    CandidateGateDecision {
                        action: CandidateGateAction::Eligible,
                        reason: "test",
                    },
                );
                let rival = UnifiedCorrectionCandidate::new(
                    original,
                    source,
                    CandidateOrigin::L2Surface,
                    "rival_fixture",
                    TypingErrorClass::LetterSubstitution,
                    CandidateGateDecision {
                        action: CandidateGateAction::Eligible,
                        reason: "test",
                    },
                );
                let mut candidates = [selected.clone(), rival];
                let mut rejected = CandidateDecisionBatch::no_selection();
                keep_known_english_source(original, &mut candidates, &mut rejected);
                assert!(
                    rejected.selected_index.is_none(),
                    "{source:?}: {original:?}"
                );
                assert!(
                    rejected.selected_transition.is_none(),
                    "{source:?}: {original:?}"
                );
                assert_eq!(candidates[0].gate.action, CandidateGateAction::Eligible);

                let mut ranked = CandidateDecisionBatch::no_selection();
                ranked.selected_index = Some(0);
                ranked.selected_candidate = Some(selected);
                keep_known_english_source(original, &mut candidates, &mut ranked);
                assert_eq!(
                    ranked.selected_index,
                    (!protect).then_some(0),
                    "{source:?}: {original:?}"
                );
                assert_eq!(
                    ranked.selected_candidate.is_none(),
                    protect,
                    "{source:?}: {original:?}"
                );
                assert_eq!(candidates[1].gate.action, CandidateGateAction::Eligible);
                if protect {
                    assert!(ranked.selected_transition.is_none());
                    assert_eq!(candidates[0].gate.action, CandidateGateAction::KeepOriginal);
                    assert_eq!(
                        candidates[0].gate.reason,
                        "known_english_short_layout_source"
                    );
                    let scoreboard = CorrectionScoreboard::from_candidates(&candidates, &ranked);
                    assert_eq!(scoreboard.apply_candidates, 0);
                    assert_eq!(scoreboard.keep_original_candidates, 1);
                    assert_eq!(scoreboard.suggest_only_candidates, 1);
                }
            }
        }
    }

    #[test]
    fn deterministic_only_does_not_require_an_unrequested_l2_field() {
        let mut lattice = L2CandidateLattice::new(TypingErrorEvent {
            original: "провека ".to_string(),
            core: "провека".to_string(),
            current_word: "провека".to_string(),
            input_class: TypingErrorClass::MissingLetter,
        });
        lattice.push_source(Some(UnifiedCorrectionCandidate::new(
            "проверка ",
            CorrectionDecisionSource::Deterministic,
            CandidateOrigin::DeterministicTypo,
            "missing_letter",
            TypingErrorClass::MissingLetter,
            CandidateGateDecision {
                action: CandidateGateAction::Eligible,
                reason: "test",
            },
        )));

        let resolution = lattice.into_resolution();

        assert!(resolution.selected.is_some());
    }

    #[test]
    fn td117_resolution_carries_the_admitted_boundary_lane_identity() {
        let mut lattice = L2CandidateLattice::new(TypingErrorEvent {
            original: "Еленапросит ".to_string(),
            core: "Еленапросит".to_string(),
            current_word: "Еленапросит".to_string(),
            input_class: TypingErrorClass::GluedWords,
        });
        let mut canonical = UnifiedCorrectionCandidate::new(
            "Елена просит ",
            CorrectionDecisionSource::Nanda,
            CandidateOrigin::L2Surface,
            crate::nanda_wave::l2_field::CANONICAL_L2_SURFACE_SOURCE_ID,
            TypingErrorClass::CompositeTypo,
            CandidateGateDecision {
                action: CandidateGateAction::Eligible,
                reason: "td117_canonical_surface",
            },
        );
        canonical.merge_evidence(
            UnifiedCorrectionCandidate::new(
                "Елена просит ",
                CorrectionDecisionSource::Nanda,
                CandidateOrigin::Boundary,
                "td117_boundary_owner",
                TypingErrorClass::GluedWords,
                CandidateGateDecision {
                    action: CandidateGateAction::Eligible,
                    reason: "td117_boundary_owner",
                },
            )
            .with_l2_boundary_target_grounding(),
        );
        lattice.push_source(Some(canonical));

        let resolution = lattice.into_resolution();
        let selected = resolution
            .selected
            .as_ref()
            .expect("boundary lane selected");

        assert_eq!(selected.origin, CandidateOrigin::Boundary);
        assert_eq!(selected.source_id, "td117_boundary_owner");
        assert_eq!(selected.error_class, TypingErrorClass::GluedWords);
        assert_eq!(selected.gate.action, CandidateGateAction::Eligible);
        let selected_score = resolution
            .candidate_scores
            .iter()
            .find(|score| score.selected)
            .expect("selected lane score trace");
        assert_eq!(selected_score.source_id, "td117_boundary_owner");
        assert_eq!(selected_score.error_class, TypingErrorClass::GluedWords);
        assert_eq!(selected_score.gate_action, CandidateGateAction::Eligible);
        assert_eq!(
            selected_score.edit_transition_operator_kind,
            crate::text_edit::TransitionOperator::BoundaryMergeSplit,
        );
        assert_eq!(
            resolution
                .selected_transition
                .as_ref()
                .and_then(|receipt| receipt.diagnostic_transition().operator()),
            Some(crate::text_edit::TransitionOperator::BoundaryMergeSplit),
        );
    }
}
