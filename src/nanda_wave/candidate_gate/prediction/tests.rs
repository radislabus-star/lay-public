use super::super::LiveCompletionScene;
use super::super::{
    is_completion_prefix, live_completion_cache_key, live_completion_readout_for_scene,
    LiveCompletionRequest,
};
use super::*;

const LONG_RUSSIAN_WORD: &str = "аркадакагропроммехмонтажкомплект";
const OTHER_LONG_RUSSIAN_WORD: &str = "автомотоэлектрооборудование";

fn request<'a>(context: &'a str, partial: &'a str) -> LiveCompletionRequest<'a> {
    LiveCompletionRequest {
        context_prefix: context,
        partial,
        max_suffix_chars: 20,
        active_composition: true,
        allow_short_lexical: true,
        limit: 12,
    }
}

#[test]
fn one_russian_provider_for_each_operation_and_model_state() {
    use l2::L2ImeWordCandidateKind::{AdjacentTransposition, Completion, Replacement};
    for (prefix, russian) in [("де", true), ("Де", true), ("de", false), ("Y", false)] {
        for edits in [false, true] {
            let req = request("", prefix);
            let plan = MaterialPlan::new(&req, edits);
            assert_eq!(plan.uses_crystal(), russian);
            assert_eq!(plan.accepts_external(Completion), !russian);
            for kind in [Replacement, AdjacentTransposition] {
                assert_eq!(plan.accepts_external(kind), !russian || edits);
            }
            for warm in [false, true] {
                let mut visits = 0;
                let material = plan.material(|| {
                    visits += 1;
                    LiveL2Material {
                        candidates: Vec::new(),
                        cacheable: true,
                        canonical_telemetry: Default::default(),
                    }
                });
                assert_eq!(visits, usize::from(!russian || edits));
                let read = if warm && russian {
                    prefix_crystal::test_model();
                    Prediction::read("", &prefix.to_lowercase())
                } else {
                    None
                };
                assert_eq!(plan.cacheable(&material, read.as_ref()), !russian || warm);
                assert_eq!(
                    read.is_some_and(|p| !p.strengths.is_empty()),
                    russian && warm
                );
            }
        }
    }
}

#[test]
fn an_extension_has_one_vote_and_no_edit_authority() {
    let mut field = Prediction::default();
    field.observe("окно".into(), 0.6);
    field.observe("окно".into(), 0.4);
    let mut raw = Vec::new();
    field.extend(&mut raw);
    field.extend(&mut raw);
    assert_eq!(raw.len(), 1);
    let candidate = &raw[0];
    assert_eq!(candidate.kind, l2::L2ImeWordCandidateKind::Completion);
    assert_eq!(candidate.target_evidence, l2::L2ImeTargetEvidence::None);
    assert_eq!(field.support(&candidate.surface), Some(0.6));
}

#[test]
fn request_operation_and_sentence_breaks_are_material_cache_dependencies() {
    let scene = LiveCompletionScene::General;
    let a = live_completion_cache_key(&request("новый ", "до"), scene, MaterialPlan::RussianSuffix)
        .unwrap();
    let b = live_completion_cache_key(
        &request("новый\n", "до"),
        scene,
        MaterialPlan::RussianSuffix,
    )
    .unwrap();
    assert_ne!(a, b);
    let mut other = a.clone();
    other.plan = MaterialPlan::RussianWithEdits;
    assert_ne!(a, other);
    for prefix in ["code", "де-", "дe", "", "2", "і"] {
        assert!(!LiveCompletionRequest::uses_russian_dictionary(prefix));
    }
}

#[test]
fn ordinary_readout_has_no_completed_word_producer() {
    prefix_crystal::test_model();
    let mut surfaces = Vec::new();
    for scene in [LiveCompletionScene::General, LiveCompletionScene::Terminal] {
        for (context, prefix) in [
            ("смотри что мы ", "дел"),
            ("мы будем ", "дел"),
            ("критическую ", "эксперти"),
        ] {
            let result = live_completion_readout_for_scene(request(context, prefix), scene);
            assert_eq!(result.timing.field_producer_count, 0);
            assert_eq!(result.timing.productive_v90_us, 0);
            assert_eq!(result.timing.l11_us, 0);
            assert!(
                !result.candidates.is_empty(),
                "{scene:?} {context} {prefix}"
            );
            let mut seen = std::collections::HashSet::new();
            for c in &result.candidates {
                assert!(!c.replacement && !c.suffix.is_empty());
                assert_eq!(c.surface, format!("{prefix}{}", c.suffix));
                assert_eq!(c.source, "V10L22Completion");
                assert!(seen.insert(&c.surface));
            }
            surfaces.push(result.candidates[0].surface.clone());
        }
    }
    for trio in surfaces.chunks_exact(3) {
        assert_ne!(
            trio[0], trio[1],
            "the same prefix follows different context"
        );
    }
}

#[test]
fn display_budget_cannot_change_edit_evidence() {
    prefix_crystal::test_model();
    for typed in [15, 16, 17] {
        let at = LONG_RUSSIAN_WORD.char_indices().nth(typed).unwrap().0;
        let prefix = &LONG_RUSSIAN_WORD[..at];
        let expected = prefix_crystal::test_model()
            .read_bounded("", prefix, 16)
            .unwrap()
            .choices
            .len();
        if typed == 16 {
            assert_eq!(expected, 1);
        }
        for budget in [14, 15, 16, 17, 24] {
            let req = LiveCompletionRequest {
                max_suffix_chars: budget,
                ..request("", prefix)
            };
            let preview = Prediction::for_request(&req, prefix).unwrap();
            if typed == 16 {
                assert_eq!(preview.len(), usize::from(budget >= 16));
            }
            assert_eq!(
                Prediction::edit_extension_count("", prefix, budget, Some(&preview)),
                expected,
                "{prefix} budget={budget}"
            );
        }
    }
}

#[test]
fn long_russian_completion_survives_in_both_scenes() {
    prefix_crystal::test_model();
    for scene in [LiveCompletionScene::General, LiveCompletionScene::Terminal] {
        for (word, first_typed) in [(LONG_RUSSIAN_WORD, 16), (OTHER_LONG_RUSSIAN_WORD, 18)] {
            for (at, _) in word.char_indices().skip(first_typed) {
                let (prefix, suffix) = word.split_at(at);
                let req = LiveCompletionRequest {
                    max_suffix_chars: 16,
                    ..request("", prefix)
                };
                let readout = live_completion_readout_for_scene(req, scene);
                assert!(
                    readout.candidates.iter().any(|candidate| {
                        candidate.surface == word
                            && candidate.suffix == suffix
                            && !candidate.replacement
                    }),
                    "{scene:?} {prefix} + {suffix}"
                );
            }
        }
    }
}

#[test]
fn long_russian_completion_respects_display_budget() {
    prefix_crystal::test_model();
    for scene in [LiveCompletionScene::General, LiveCompletionScene::Terminal] {
        for (word, typed) in [
            (OTHER_LONG_RUSSIAN_WORD, 10),
            (LONG_RUSSIAN_WORD, 16),
            (LONG_RUSSIAN_WORD, 17),
            (LONG_RUSSIAN_WORD, 19),
        ] {
            let at = word.char_indices().nth(typed).unwrap().0;
            let (prefix, suffix) = word.split_at(at);
            let max_suffix_chars = suffix.chars().count();
            let fits = LiveCompletionRequest {
                max_suffix_chars,
                ..request("", prefix)
            };
            let clipped = LiveCompletionRequest {
                max_suffix_chars: max_suffix_chars - 1,
                ..fits.clone()
            };
            for req in [&fits, &clipped] {
                let key =
                    live_completion_cache_key(req, scene, MaterialPlan::RussianSuffix).unwrap();
                assert_eq!(key.partial, prefix);
                assert_eq!(key.scene, scene);
                assert_eq!(key.max_suffix_chars, req.max_suffix_chars);
            }

            let visible = live_completion_readout_for_scene(fits.clone(), scene).candidates;
            assert!(
                visible
                    .iter()
                    .any(|c| { c.surface == word && c.suffix == suffix && !c.replacement }),
                "{scene:?} {prefix} + {suffix} at budget {max_suffix_chars}"
            );
            let smaller_budget = clipped.max_suffix_chars;
            let hidden = live_completion_readout_for_scene(clipped, scene).candidates;
            assert!(
                hidden.iter().all(|c| {
                    !c.replacement
                        && c.surface.strip_prefix(prefix) == Some(c.suffix.as_str())
                        && (1..=smaller_budget).contains(&c.suffix.chars().count())
                }),
                "{scene:?} {prefix} exceeds budget {smaller_budget}"
            );
            assert_eq!(
                live_completion_readout_for_scene(fits, scene).candidates,
                visible
            );
        }
    }
}

#[test]
fn long_completion_preserves_script_and_word_boundaries() {
    assert!(is_completion_prefix("abcdefghijklmnopqr"));
    let prefix_at_18 = LONG_RUSSIAN_WORD.char_indices().nth(18).unwrap().0;
    let mixed = format!("{}a", &LONG_RUSSIAN_WORD[..prefix_at_18]);
    let too_long = format!("{LONG_RUSSIAN_WORD}а");
    for scene in [LiveCompletionScene::General, LiveCompletionScene::Terminal] {
        for prefix in [
            "abcdefghijklmnopqrs",
            &mixed,
            "дe",
            "",
            LONG_RUSSIAN_WORD,
            &too_long,
        ] {
            assert!(!is_completion_prefix(prefix), "{prefix:?}");
            let readout = live_completion_readout_for_scene(request("", prefix), scene);
            assert!(readout.candidates.is_empty(), "{scene:?} {prefix:?}");
        }
    }
}

fn accepted_history(
    event: &str,
    context: &[String],
) -> crate::nanda_wave::usage_prior::UsageHotReadout {
    let events = crate::nanda_wave::usage_prior::snapshot_from_usage_events_for_tests(event);
    events.hot_readout(
        context,
        "L2LiveCandidateGate32",
        "completion",
        &crate::transition_relation::signed_memory_state_id("д"),
        "дождь",
    )
}

#[test]
fn positive_history_is_not_an_independent_generic_transition() {
    use crate::nanda_wave::l4_signed_memory::l4_signed_memory_signal_from_readout;
    use crate::nanda_wave::usage_prior::typing_memory_event_json_for_tests;
    use crate::typing_memory::TypingMemoryEvent;
    let context = "на улице идёт";
    for (kind, events) in [
        (
            "accepted_ime",
            TypingMemoryEvent::accepted_ime(context, "дождь"),
        ),
        (
            "confirmed_ime_prediction",
            TypingMemoryEvent::confirmed_ime_prediction(context, "дождь"),
        ),
    ] {
        assert_eq!(events.len(), 1);
        let event = typing_memory_event_json_for_tests(&events[0]);
        let raw = accepted_history(&event, &["на", "улице", "идёт"].map(String::from));
        assert!(raw.word_prior > 0. && raw.accepted_count > 0);
        assert!(raw.transition.attract_count > 0 && !raw.transition.state_specific);
        assert_eq!(remaining_memory(raw, false), raw);
        let once = remaining_memory(raw, true);
        let signal = l4_signed_memory_signal_from_readout(once, Default::default());
        assert_eq!(signal.signed_weight, 0., "{kind}");
        assert_eq!(once.transition.attract_count, 0);
        assert_eq!(once.transition.attraction, 0.);
        assert_eq!(once.transition.signed_weight, 0.);
        assert_eq!(once.accepted_count, 0);
    }
}

#[test]
fn positive_history_preserves_independent_and_negative_transitions() {
    let raw = accepted_history(
        r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":["на","улице","идёт"],"from":"д","to":"дождь","source":"ime","operation":"completion"}"#,
        &[],
    );
    assert!(raw.transition.state_specific && raw.transition.attract_count > 0);
    assert_eq!(remaining_memory(raw, true).transition, raw.transition);
    let mut mixed = raw;
    mixed.transition.state_specific = false;
    mixed.transition.repel_count = 3;
    mixed.transition.repulsion = 0.25;
    let left = remaining_memory(mixed, true);
    assert_eq!(left.transition.attract_count, 0);
    assert_eq!(left.transition.repel_count, 3);
    assert_eq!(left.transition.signed_weight, -0.25);
    assert_eq!(left.transition.reason, "transition_repels");
    mixed.accepted_count = 0;
    assert_eq!(remaining_memory(mixed, true).transition, mixed.transition);
}

#[test]
fn td530_recall_requires_an_exact_model_form_and_never_votes_twice() {
    use crate::nanda_wave::usage_prior::snapshot_from_usage_events_for_tests as snapshot;
    let model = prefix_crystal::test_model();
    let positive = r#"{"ts":1,"kind":"accepted_ime","word":"проверка","context":[],"to":"проверка","source":"ime","operation":"completion"}"#;
    let negative = r#"{"ts":2,"kind":"rejected_candidate","word":"проверка","context":[],"to":"проверка","source":"ime","operation":"completion"}"#;
    let accepted = snapshot(positive);
    assert!(model.observed_terminal_id("проверка").is_some());
    assert!(model.observed_terminal_id("проверитьсебязавтра").is_none());
    for typed in ["", "п", "пр", "проверка", "провод", "дож"] {
        assert_eq!(accepted.standalone_ime_extension(typed), None);
    }
    let mut p = Prediction::default();
    assert!(p.recall(&accepted, "про", 4).is_none());
    assert!(p.recall(&snapshot(""), "про", 16).is_none());
    let refused = snapshot(&format!("{positive}\n{negative}"));
    assert!(refused.rejected_word_prior("проверка") > 0.);
    assert!(p.recall(&refused, "про", 16).is_none());
    let unknown = snapshot(&positive.replace("проверка", "проверитьсебязавтра"));
    assert!(p.recall(&unknown, "про", 16).is_none());
    assert_eq!(p.len(), 0);
    assert!(p.recall(&accepted, "про", 16).unwrap().added);
    assert_eq!(p.support("проверка"), Some(0.));
    p.observe("проверка".into(), 0.25);
    assert!(!p.recall(&accepted, "про", 16).unwrap().added);
    assert_eq!(p.len(), 1);
    assert_eq!(p.support("проверка"), Some(0.25));
    let mut raw = Vec::new();
    p.extend(&mut raw);
    assert_eq!(raw.len(), 1);
    assert_eq!(raw[0].accepted_count, 0);
    assert_eq!(raw[0].usage_prior, 0.);
    assert_eq!(raw[0].target_evidence, l2::L2ImeTargetEvidence::None);
}

#[test]
fn td530_context_reuses_only_an_existing_exact_completion() {
    use crate::nanda_wave::usage_prior::snapshot_from_usage_events_for_tests as snapshot;
    let _model = prefix_crystal::test_model();
    let positive = r#"{"ts":1,"kind":"accepted_ime","word":"проверка","context":[],"to":"проверка","source":"ime","operation":"completion"}"#;
    let rejected = r#"{"ts":2,"kind":"rejected_candidate","word":"проверка","context":[],"to":"проверка","source":"ime","operation":"completion"}"#;
    let one = snapshot(positive);
    let req = request("слово ", "пров");
    let mut p = Prediction::default();
    p.observe("проводит".into(), 1.);
    assert_eq!(contextual_choice(&p, &one, "пров", &req), None);
    assert_eq!(p.len(), 1);
    p.observe("проверка".into(), 0.);
    assert_eq!(contextual_choice(&p, &one, "пров", &req), None);
    p.observe("проверка".into(), 0.25);
    let original = p.strengths.clone();
    assert_eq!(contextual_choice(&p, &one, "пров", &req), Some("проверка"));
    assert_eq!(one.accepted_word_count("проверка"), 5);
    for unavailable in [
        snapshot(""),
        snapshot(&format!("{positive}\n{rejected}")),
        snapshot(&format!(
            "{positive}\n{}",
            positive.replace("проверка", "проверить")
        )),
    ] {
        assert_eq!(contextual_choice(&p, &unavailable, "пров", &req), None);
    }
    for left in [
        "",
        " ",
        "\n",
        "слово",
        "слово. ",
        "a ",
        "мы должны ",
        "слово  ",
    ] {
        assert_eq!(
            contextual_choice(&p, &one, "пров", &request(left, "пров")),
            None
        );
    }
    let mut small = req.clone();
    small.max_suffix_chars = 3;
    assert_eq!(contextual_choice(&p, &one, "пров", &small), None);
    let mut bounded = req;
    bounded.limit = 1;
    assert_eq!(contextual_choice(&p, &one, "пров", &bounded), None);
    assert_eq!(p.strengths, original);
}

#[test]
fn td530_independent_context_or_refusal_cancels_the_preference() {
    use crate::nanda_wave::l3_phrase_gate::L3PhraseGateDecision::{Neutral, Support, Suppress};
    use crate::nanda_wave::usage_prior::UsageHotReadout;
    let neutral = UsageHotReadout::default();
    let mut choice = UsageHotReadout {
        accepted_count: 5,
        ..neutral
    };
    assert!(compatible_with_choice(true, choice, Some(Neutral), false));
    assert!(!compatible_with_choice(true, neutral, None, false));
    assert!(!compatible_with_choice(true, choice, Some(Suppress), false));
    assert!(compatible_with_choice(false, neutral, None, false));
    assert!(!compatible_with_choice(
        false,
        neutral,
        Some(Support),
        false
    ));
    assert!(!compatible_with_choice(false, neutral, Some(Neutral), true));
    assert!(!compatible_with_choice(false, choice, None, false));
    let typed = UsageHotReadout {
        word_prior: 0.01,
        ..neutral
    };
    assert!(!compatible_with_choice(false, typed, None, false));
    let competing = UsageHotReadout {
        context_prior: 0.01,
        ..neutral
    };
    assert!(!compatible_with_choice(false, competing, None, false));
    let mut different = neutral;
    different.transition.attract_count = 1;
    assert!(!compatible_with_choice(false, different, None, false));
    different.transition.attract_count = 0;
    different.transition.state_specific = true;
    assert!(!compatible_with_choice(false, different, None, false));
    choice.transition.state_specific = true;
    assert!(!compatible_with_choice(true, choice, None, false));
    choice.transition.state_specific = false;
    choice.transition.repel_count = 1;
    assert!(!compatible_with_choice(true, choice, None, false));
    choice.transition.repel_count = 0;
    choice.context_rejected = 0.01;
    assert!(!compatible_with_choice(true, choice, None, false));
    choice.context_rejected = 0.;
    choice.rejected_prior = 0.01;
    assert!(!compatible_with_choice(true, choice, None, false));
    choice.rejected_prior = 0.;
    choice.rejected_count = 1;
    assert!(!compatible_with_choice(true, choice, None, false));
}
