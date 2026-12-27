use super::layout_adapter::LAYOUT_SEQUENCE_CELL;
use super::*;
use crate::nanda_wave::l1::run_l1;

#[test]
fn accepted_transition_can_admit_unknown_layout_surface() {
    assert!(!layout_candidate_allowed("полняй", "gjkyzq", false, false));
    assert!(layout_candidate_allowed("полняй", "gjkyzq", false, true));
}

#[test]
fn layout_candidate_for_last_token() {
    let original = "html djn ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.text == "html вот"));
}

#[test]
fn first_word_enters_the_same_l2_lattice_as_a_later_token() {
    let original = "djn";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.source == "LayoutWordCell32" && candidate.text == "вот"),
        "first-word L2 candidates={candidates:?}"
    );
}

#[test]
fn hot_layout_helper_accepts_the_first_word() {
    let candidate = hot_layout_candidate("djn").expect("first-word layout candidate");
    assert_eq!(candidate.text, "вот");
}

#[test]
fn first_word_exact_layout_candidate_survives_without_phrase_context() {
    let original = "ckjdf";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.text == "слова")
        .expect("first-word exact layout candidate");
    assert_eq!(candidate.origin, CandidateOrigin::Layout);
    let (_traces, decision) =
        crate::nanda_wave::l3::run_l3(original, std::slice::from_ref(candidate));
    assert!(matches!(
        decision,
        crate::nanda_wave::WaveDecision::Suggest { ref text, .. } if text == "слова"
    ));
}

#[test]
fn trailing_one_letter_split_evidence_does_not_bypass_whole_word_competition() {
    let original = "когдая";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(ime_l2_boundary_target_evidence("когдая", "когда я"));
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "когда я"),
        "structural evidence alone bypassed whole-word competition: {candidates:?}"
    );
}

#[test]
fn noisy_layout_sequence_is_not_born_without_a_second_typo_step() {
    let original = "djn nfrjt djn yt gthtdfhfxbdftncz ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.source != LAYOUT_SEQUENCE_CELL),
        "noisy raw projection gained sequence authority: {candidates:?}"
    );
}

#[test]
fn l2_weight_scales_candidate_energy() {
    let original = "html djn ";
    let l1 = run_l1(original);
    let normal = run_l2_with_options(original, &l1, &WaveOptions::default());
    let muted = run_l2_with_options(
        original,
        &l1,
        &WaveOptions::default().with_layer_weights(0.5, 1.0),
    );
    let normal_layout = normal
        .iter()
        .find(|candidate| candidate.text == "html вот")
        .expect("normal layout candidate");
    let muted_layout = muted
        .iter()
        .find(|candidate| candidate.text == "html вот")
        .expect("muted layout candidate");

    assert!(muted_layout.energy < normal_layout.energy);
    assert!(muted_layout
        .support
        .iter()
        .any(|item| item == "l2-weight:0.50"));
}

#[test]
fn keeps_known_technical_ascii_token() {
    let original = "git status ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.source != "LayoutWordCell32"));
}

#[test]
fn technical_context_does_not_flip_argument_like_ascii() {
    let original = "vpn port ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.source != "LayoutWordCell32"));
}

#[test]
fn scans_previous_layout_token_before_technical_tail() {
    let original = "html djn api ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.text == "html вот api"));
}

#[test]
fn exposes_current_and_previous_layout_candidates_to_mesh() {
    let original = "html djn api ашду ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.text == "html djn api file"));
    assert!(candidates
        .iter()
        .any(|candidate| candidate.text == "html вот api ашду"));
}

#[test]
fn mixed_ru_en_context_does_not_emit_raw_malformed_layout_candidate() {
    let original = "тест Ghjljkbv file ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(candidates
        .iter()
        .all(|candidate| candidate.text != "тест Продолим file"));
}

#[test]
fn guard_prefix_blocks_layout_candidate_before_context_ranking() {
    let original = "api djn ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "api вот"),
        "protected technical context must block layout candidate birth: {candidates:?}"
    );
}

#[test]
fn does_not_flip_normal_cyrillic_word_to_ascii_noise() {
    let original = "у нас есть ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().all(|candidate| {
        candidate.origin != CandidateOrigin::Layout
            && candidate.source != "LayoutWordCell32"
            && !candidate.text.chars().any(|ch| ch.is_ascii_alphabetic())
    }));
}

#[test]
fn exact_layout_projection_uses_candidate_form_center() {
    assert!(crate::russian_lexicon::is_reference_backed_russian_form(
        "делай"
    ));
    assert!(crate::hot_field::HotFieldSnapshot::current()
        .form_readout("делай")
        .is_known());
    let candidate = hot_layout_candidate("ltkfq ").expect("layout projection");

    assert_eq!(candidate.text, "делай");
    assert_eq!(candidate.origin, CandidateOrigin::Layout);
    assert_eq!(candidate.source, "LayoutWordCell32");
}

#[test]
fn ascii_word_without_projected_form_center_is_not_auto_flipped() {
    assert!(hot_layout_candidate("file ").is_none());
}

#[test]
fn layout_word_cell_respects_known_short_russian_words() {
    let original = "ой ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.text != "jq" && candidate.source != "LayoutWordCell32"));
}

#[test]
fn grammar_cell_keeps_known_plural_forms_after_verbs() {
    let original = "имеет волнистые ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.text != "имеет волнистый"));
}

#[test]
fn boundary_cell_gets_structural_candidate() {
    let original = "у насесть ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.source == "BoundaryCell32"));
}

#[test]
fn boundary_cell_splits_dictionary_glue() {
    let original = "она есть ";
    let glued = original.replace(' ', "");
    let l1 = run_l1(&glued);
    let candidates = run_l2(&glued, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.text == "она есть"));
}

#[test]
fn boundary_cell_births_two_center_split_before_broad_surface_suppression() {
    let original = "тоесть ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32" && candidate.text == "то есть"
        }),
        "boundary candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_births_short_pronoun_glue_before_length_cutoff() {
    let original = "ятут ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32" && candidate.text == "я тут"
        }),
        "short boundary candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_does_not_mask_current_token_inflection_repair() {
    let original = "видешь ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.text == "видишь"
                && candidate
                    .support
                    .iter()
                    .any(|item| item == "l2-operator:single-letter-substitution")
        }),
        "typed current-token repair must stay in lattice: {candidates:?}"
    );
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "в идешь"),
        "destructive boundary split must yield to current-token repair: {candidates:?}"
    );
}

#[test]
fn ime_boundary_projection_keeps_short_pronoun_glue_for_space_autocorrect() {
    let candidates = crate::nanda_wave::l2::ime_l2_boundary_candidates("", "ятут", 2);

    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.surface == "я тут"),
        "short IME boundary projection candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_does_not_birth_short_fragment_split_from_weak_right_tail() {
    for original in ["абри ", "абра ", "абор "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);

        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.source != "BoundaryCell32"),
            "short weak split must stay out of boundary field: {original:?} -> {candidates:?}"
        );
    }
}

#[test]
fn boundary_cell_does_not_split_known_russian_word_forms() {
    for original in [
        "упоминай ",
        "поехал ",
        "поплыл ",
        "указать ",
        "сторона ",
        "улетели ",
        "кодировании ",
    ] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.source != "BoundaryCell32"),
            "known word must not become boundary split: {original:?} -> {candidates:?}"
        );
    }
}

#[test]
fn boundary_cell_recovers_one_letter_function_boundary() {
    let original = "влогах ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let split = candidates
        .iter()
        .find(|candidate| candidate.text == "в логах")
        .expect("hidden short function boundary candidate");
    assert_eq!(split.source, "BoundaryCell32");
    assert!(
        split.energy - split.risk > 0.90,
        "split candidate must outrank single-word typo: {split:?}"
    );
}

#[test]
fn boundary_cell_does_not_split_multi_letter_preposition_guesses() {
    for original in ["заполни поспорта ", "в задани "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
                candidates
                    .iter()
                    .all(|candidate| candidate.source != "BoundaryCell32"),
                "multi-letter preposition guesses must not split automatically: {original:?} -> {candidates:?}"
            );
    }
}

#[test]
fn boundary_cell_scans_glued_word_inside_tail() {
    let original = "я пишу мои слова мои предложения чтобыточно проверить дальше ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32"
                && candidate.text == "я пишу мои слова мои предложения чтобы точно проверить дальше"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_scans_split_pair_inside_tail() {
    let original = "сейчас думаю тако й пример работает ";
    assert_eq!(
        crate::phrase_reader::correct_split_word_pair("тако й"),
        Some("такой".to_string()),
        "the pair reader must restore the lexical center before L2 tail projection"
    );
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32"
                && candidate.text == "сейчас думаю такой пример работает"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_scans_moved_prefix_pair_inside_tail() {
    let original = "сервер работает н апостоянку ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryShiftCell32"
                && candidate.text == "сервер работает на постоянку"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_uses_context_to_split_known_glued_form() {
    let original = "мы должны помнить что у насесть право на информацию ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32"
                && candidate.text == "мы должны помнить что у нас есть право на информацию"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_births_two_independent_content_centers() {
    let original = "Еленапросит ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32"
                && candidate.text == "Елена просит"
                && candidate
                    .support
                    .iter()
                    .any(|support| support == "two-content-center-boundary")
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_births_strong_short_left_field_centers() {
    for (original, expected) in [
        ("данорм ", "да норм"),
        ("ктоздесь ", "кто здесь"),
        ("ужпотом ", "уж потом"),
    ] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);

        assert!(
            candidates.iter().any(|candidate| {
                candidate.source == "BoundaryCell32"
                    && candidate.text == expected
                    && candidate
                        .support
                        .iter()
                        .any(|support| support == "strong-short-left-field-boundary")
            }),
            "original={original:?} candidates={candidates:?}"
        );
    }
}

#[test]
fn short_left_field_boundary_requires_rank_right_center_and_non_preposition() {
    assert!(tail_scan_adapter::strong_short_left_field_boundary(
        "да", "норм"
    ));
    assert!(tail_scan_adapter::strong_short_left_field_boundary(
        "кто",
        "здесь"
    ));

    for (left, right) in [("по", "спорта"), ("пос", "порта"), ("да", "брын")]
    {
        assert!(
            !tail_scan_adapter::strong_short_left_field_boundary(left, right),
            "weak or structurally blocked split gained field authority: {left:?} | {right:?}"
        );
    }
}

#[test]
fn boundary_evidence_is_target_bound_across_direct_and_canonical_routes() {
    for (token, target) in [
        ("Еленапросит", "Елена просит"),
        ("документыдля", "документы для"),
        ("тоесть", "то есть"),
        ("данорм", "да норм"),
    ] {
        assert!(
            ime_l2_boundary_target_evidence(token, target),
            "missing exact structural evidence: {token:?} -> {target:?}"
        );
    }
    assert!(
        !ime_l2_boundary_target_evidence("относитться", "относит ться"),
        "a decoder motif fragment must not become direct boundary evidence"
    );
    assert!(
        crate::ru_typo::fuzzy_known_word_candidates("авторручка")
            .iter()
            .any(|candidate| {
                candidate == "авторучка"
                    && crate::text_metrics::damerau_levenshtein("авторручка", candidate) == 1
                    && crate::russian_lexicon::has_clean_russian_surface_certificate(candidate)
            }),
        "the one-edit known whole-word competitor must be observable"
    );
    assert!(
        ime_l2_boundary_target_evidence("авторручка", "автор ручка"),
        "exact structural evidence must remain observable independently of apply authority"
    );

    let readout = crate::nanda_wave::l2_field::bridge::canonical_text_readout("данорм ");
    let candidate = readout
        .candidates
        .iter()
        .find(|candidate| candidate.replacement == "да норм ")
        .expect("canonical strong-short boundary candidate");
    assert_eq!(candidate.origin, CandidateOrigin::Boundary);
    assert_eq!(
        candidate.error_class,
        crate::correction_core::TypingErrorClass::GluedWords
    );
    assert_eq!(
        candidate.gate.action,
        crate::correction_core::CandidateGateAction::Eligible
    );
}

#[test]
fn content_boundary_evidence_survives_a_complete_one_edit_competitor() {
    assert!(
        crate::russian_typo_candidates::has_clean_single_damerau_edit_candidate("авторручка"),
        "a clean one-word repair must be found without relying on the bounded L2 readout"
    );
    assert!(
        ime_l2_boundary_target_evidence("авторручка", "автор ручка"),
        "semantic competition must not erase exact target-bound structural evidence"
    );
}

#[test]
fn boundary_cell_splits_leading_short_pronoun_from_stable_center() {
    let original = "мнесбросили ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32" && candidate.text == "мне сбросили"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_preserves_clean_word_that_starts_like_short_pronoun() {
    let original = "мнение ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "мне ние"),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_repairs_and_splits_the_current_glued_token() {
    let original = "Готовь докуентыдля ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == "BoundaryCell32" && candidate.text == "Готовь документы для"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn boundary_cell_splits_trailing_short_function_center() {
    for (original, expected) in [
        ("Готовь документыдля ", "Готовь документы для"),
        ("Какие документыим прислать ", "Какие документы им прислать"),
    ] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);

        assert!(
            candidates.iter().any(|candidate| {
                candidate.source == "BoundaryCell32" && candidate.text == expected
            }),
            "original={original:?} candidates={candidates:?}"
        );
    }
}

#[test]
fn boundary_cell_does_not_split_clean_words_with_short_endings() {
    for original in ["плохим ", "ходим ", "отдел ", "модель "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);

        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.source != "BoundaryCell32"),
            "original={original:?} candidates={candidates:?}"
        );
    }
}

#[test]
fn phrase_cell_does_not_rewrite_single_all_caps_russian_terms() {
    for original in ["БЕЙСОВ ", "БЕЙСОВК ", "БЕЙСОВКИ ", "БЕЙСОВСКИ "]
    {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
                candidates
                    .iter()
                    .all(|candidate| candidate.source != "PhraseCell32"),
                "all-caps term should not get PhraseCell typo candidate: {original:?} -> {candidates:?}"
            );
    }
}

#[test]
fn phrase_cell_does_not_delete_n_from_pattern_terms() {
    for (original, rejected) in [
        ("патерн ", "патер"),
        ("патерна ", "патера"),
        ("патернов ", "патеров"),
    ] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.text.trim() != rejected),
            "pattern-like term should not get n-deletion candidate: {original:?} -> {candidates:?}"
        );
        assert!(
                candidates
                    .iter()
                    .all(|candidate| candidate.source != "PhraseCell32"),
                "pattern-like term should not get PhraseCell typo candidate: {original:?} -> {candidates:?}"
            );
    }
}

#[test]
fn phrase_cell_gets_typo_candidate() {
    let original = "рабоатет ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.source == L2_SURFACE_MOTIF_CELL));
}

#[test]
fn l2_surface_motif_cell_generates_word_candidate() {
    let original = "делай проверк ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL && candidate.text == "делай проверка"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_surface_motif_cell_recovers_known_word_from_fuzzy_dictionary() {
    let original = "звгрузи ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL && candidate.text == "загрузи"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_surface_layer_recovers_adjacent_transposition() {
    let original = "пукнт ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            matches!(
                candidate.source,
                L2_SURFACE_MOTIF_CELL | LEXICAL_ATTRACTOR_CELL
            ) && candidate.text == "пункт"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_surface_layer_repairs_stable_adjacent_transposition_artifact() {
    let original = "надйи ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL
                && candidate.text == "найди"
                && candidate
                    .support
                    .iter()
                    .any(|item| item == "l2-operator:adjacent-transposition")
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_surface_layer_repairs_orthographic_sign_surface() {
    let original = "Обьясни ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL
                && candidate.text == "Объясни"
                && candidate
                    .support
                    .iter()
                    .any(|item| item == "l2-operator:orthographic-sign-repair")
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_phase_memory_recovers_sparse_internal_multi_omission() {
    let original = "переподлчаю ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let recovered = candidates
        .iter()
        .find(|candidate| candidate.text == "переподключаю")
        .unwrap_or_else(|| panic!("missing reconstructed center: {candidates:?}"));

    assert_eq!(recovered.source, LEXICAL_ATTRACTOR_CELL);
    assert!(recovered
        .support
        .iter()
        .any(|item| item == "l2-operator:sparse-internal-multi-omission"));
}

#[test]
fn l2_form_attractor_prefers_clean_corpus_center() {
    let original = "пукнт ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let first = candidates
        .first()
        .expect("dirty transposition should produce L2 attractor candidates");
    assert!(matches!(
        first.source,
        L2_SURFACE_MOTIF_CELL | LEXICAL_ATTRACTOR_CELL
    ));
    assert_eq!(first.text, "пункт");
    assert!(
        candidates.iter().any(|candidate| {
            candidate.text == "пуант" && candidate.source == LEXICAL_ATTRACTOR_CELL
        }),
        "near clean centers should remain visible but lower-ranked: {candidates:?}"
    );
}

#[test]
fn raw_russian_ime_extensions_come_from_prediction_and_preserve_edit_witnesses() {
    let model = crate::nanda_wave::prefix_crystal::test_model();
    let mut completions = 0;
    let mut edits = 0;
    for (context, input) in [("я хочу ", "Пров"), ("", "поянл"), ("код ", "рабоает")]
    {
        let lower = input.to_lowercase();
        let evidence = model.read(context, &lower).unwrap();
        let expected = ime_l2_edit_candidates(context, &lower, 48, evidence.choices.len());
        let raw = ime_l2_word_candidates(context, input, 48);
        for candidate in &raw {
            if candidate.kind == L2ImeWordCandidateKind::Completion {
                assert!(evidence
                    .choices
                    .iter()
                    .any(|h| h.surface == candidate.surface));
                assert_eq!(candidate.target_evidence, L2ImeTargetEvidence::None);
                completions += 1;
            } else {
                assert!(expected.contains(candidate), "{candidate:?}");
                edits += 1;
            }
        }
        if expected.len() + evidence.choices.len() <= 48 {
            assert!(expected.iter().all(|edit| raw.contains(edit)));
            assert!(evidence.choices.iter().all(|h| raw
                .iter()
                .any(|c| c.surface == h.surface && c.kind == L2ImeWordCandidateKind::Completion)));
        }
    }
    assert!(completions > 0 && edits > 0);
    for invalid in ["", "тeст", "до-", "0123"] {
        assert!(ime_l2_word_candidates("", invalid, 16).is_empty());
    }
    assert!(ime_l2_word_candidates("", "пр", 0).is_empty());
}

#[test]
fn correction_readout_does_not_mix_completion_operator() {
    crate::nanda_wave::prefix_crystal::test_model();
    let correction = correction_l2_word_candidates("я хочу ", "пров", 16);
    let ime = ime_l2_word_candidates("я хочу ", "пров", 16);

    assert!(
        correction
            .iter()
            .all(|candidate| candidate.kind != L2ImeWordCandidateKind::Completion),
        "correction candidates={correction:?}"
    );
    assert!(
        ime.iter()
            .any(|candidate| candidate.kind == L2ImeWordCandidateKind::Completion),
        "IME candidates={ime:?}"
    );
}

#[test]
fn l2_form_attractor_does_not_rewrite_stable_word() {
    let original = "писать ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.source != LEXICAL_ATTRACTOR_CELL),
        "stable word should not become an attractor rewrite: {candidates:?}"
    );
}

#[test]
fn l2_form_attractor_does_not_rewrite_known_verb_form() {
    assert!(surface_motif_stable_existing_word("можем"));
    assert!(surface_motif_stable_existing_word("наполняют"));
    assert!(!surface_motif_stable_existing_word("пукнт"));
    assert!(!surface_motif_stable_existing_word("звгрузи"));

    for original in ["можем ", "проверка можем "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates.iter().all(|candidate| {
                !matches!(
                    candidate.source,
                    L2_SURFACE_MOTIF_CELL | LEXICAL_ATTRACTOR_CELL
                ) || candidate.text == original.trim_end()
            }),
            "known verb form should not drift to a neighboring word: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .all(|candidate| !matches!(candidate.text.as_str(), "модем" | "может")),
            "known verb form leaked standalone drift candidates: {candidates:?}"
        );
        assert!(
            candidates.iter().all(|candidate| {
                !matches!(candidate.text.as_str(), "проверка модем" | "проверка может")
            }),
            "known verb form leaked phrase drift candidates: {candidates:?}"
        );
    }

    for original in ["наполняют ", "они наполняют "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates.iter().all(|candidate| {
                !matches!(
                    candidate.source,
                    L2_SURFACE_MOTIF_CELL | LEXICAL_ATTRACTOR_CELL
                ) || candidate.text == original.trim_end()
            }),
            "known -ять present form should not drift: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .all(|candidate| !candidate.text.ends_with("наполняю")),
            "known -ять present form leaked shorter neighboring form: {candidates:?}"
        );
    }
}

#[test]
fn l2_surface_motif_does_not_treat_usage_typo_as_stable_word() {
    assert!(!surface_motif_stable_existing_word("пукнт"));
    assert!(!fuzzy_surface_candidate_blocked("пукнт", "пукнт", "пункт"));
    let fuzzy = crate::ru_typo::fuzzy_known_word_candidates("пукнт");
    assert!(fuzzy.iter().any(|candidate| candidate == "пункт"));
    assert!(surface_motif_typo_has_authority(
        "пукнт",
        "пункт",
        900,
        &[],
        &fuzzy
    ));
    assert!(surface_motif_typo_allowed("пукнт", "пункт", 5, 1, 900));
    let l1 = run_l1("пукнт");
    let context = TailContext::from_text("пукнт");
    let cell_candidates =
        surface_motif_word_candidates("", "пукнт", &context, &l1, &WaveOptions::default());
    assert!(
        cell_candidates
            .iter()
            .any(|candidate| candidate.text == "пункт"),
        "cell_candidates={cell_candidates:?}"
    );
}

#[test]
fn l2_surface_motif_memory_recovers_missing_letter_without_fuzzy_route() {
    let candidates = surface_motif_memory()
        .expect("installed lexical fixture")
        .surface_candidates("звгрузи", 8);
    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.word == "загрузи"),
        "candidates={candidates:?}"
    );
}

#[test]
fn lexical_phase_field_recovers_inflected_forms_from_compiled_transition_mass() {
    let cases = [
        ("рабоатет", "работает"),
        ("кнокопками", "кнопками"),
        ("фактческим", "фактическим"),
        ("подлючись", "подключись"),
        ("исправленно", "исправлено"),
    ];
    for (input, expected) in cases {
        let candidates = surface_motif_memory()
            .expect("installed lexical fixture")
            .surface_candidates(input, 32);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == expected),
            "{input} -> {expected}, candidates={candidates:?}"
        );
    }
}

#[test]
fn ime_l2_word_candidates_return_whole_words_not_suffixes() {
    crate::nanda_wave::prefix_crystal::test_model();
    let candidates = ime_l2_word_candidates("я хочу ", "пров", 8);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Completion
                && candidate.surface.starts_with("провер")
        }),
        "L2 IME candidates must expose complete word surfaces, got {candidates:?}"
    );
    assert!(
        candidates
            .iter()
            .all(|candidate| !candidate.surface.starts_with("ер")),
        "L2 must not return display suffixes as word candidates: {candidates:?}"
    );
}

#[test]
fn lexical_phase_field_feeds_ime_completion_candidates() {
    crate::nanda_wave::prefix_crystal::test_model();
    let candidates = ime_l2_word_candidates("я хочу ", "пров", 8);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Completion
                && candidate.surface.starts_with("пров")
                && candidate.surface.chars().count() > 4
        }),
        "lexical phase field must feed complete generated surfaces, got {candidates:?}"
    );
}

#[test]
fn lexical_phase_field_feeds_ime_composite_reconstruction_candidates() {
    let candidates = ime_l2_word_candidates("я буду ", "переподлчаю", 32);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Replacement
                && candidate.surface == "переподключаю"
        }),
        "IME L2 lattice must retain a composed reconstructed center, got {candidates:?}"
    );
}

#[test]
fn lexical_phase_field_feeds_correction_composite_reconstruction_peak() {
    let candidates = correction_l2_word_candidates("на сколько ", "переподлчаю", 16);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Replacement
                && candidate.surface == "переподключаю"
        }),
        "correction L2 peak lattice must retain sparse reconstructed center, got {candidates:?}"
    );
}

#[test]
fn lexical_phase_field_recovers_english_typo_without_context_wave() {
    let original = "dowenload ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL && candidate.text == "download"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn lexical_phase_field_completes_english_prefix() {
    let candidates = ime_l2_word_candidates("please ", "down", 12);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Completion && candidate.surface == "download"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn common_english_center_leads_short_prefix_frontier() {
    let candidates = ime_l2_word_candidates("", "exi", 32);

    assert_eq!(
        candidates
            .first()
            .map(|candidate| candidate.surface.as_str()),
        Some("exit"),
        "candidates={candidates:?}"
    );
}

#[test]
fn layout_projection_settles_in_english_phase_center() {
    let original = "вщцутдщфв ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.origin == CandidateOrigin::LayoutThenTypo
                && candidate.source == LAYOUT_THEN_L2_WORD_CENTER
                && candidate.text == "download"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn ime_l2_word_candidates_keep_replacements_distinct_from_completions() {
    let candidates = ime_l2_word_candidates("", "звгрузи", 8);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.kind == L2ImeWordCandidateKind::Replacement && candidate.surface == "загрузи"
        }),
        "noisy input should produce a whole-word replacement candidate, got {candidates:?}"
    );
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.surface != "агрузи"),
        "replacement candidates must not be converted into suffix fragments: {candidates:?}"
    );
}

#[test]
fn l2_surface_motif_memory_recovers_common_shadow_words() {
    for (input, expected) in [
        ("эсперемнт", "эксперимент"),
        ("ффективная", "эффективная"),
        ("ффетивная", "эффективная"),
    ] {
        let candidates = surface_motif_memory()
            .expect("installed lexical fixture")
            .surface_candidates(input, 32);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == expected),
            "input={input} expected={expected} candidates={candidates:?}"
        );
    }
}

#[test]
fn l2_surface_motif_cell_promotes_common_shadow_words() {
    for (input, expected) in [
        ("эсперемнт ", "эксперимент"),
        ("ффективная ", "эффективная"),
        ("ффетивная ", "эффективная"),
    ] {
        let l1 = run_l1(input);
        let candidates = run_l2(input, &l1);
        let surface_candidates = surface_motif_memory()
            .expect("installed lexical fixture")
            .surface_candidates(input.trim(), 24);
        assert!(
                candidates.iter().any(|candidate| {
                    candidate.source == L2_SURFACE_MOTIF_CELL && candidate.text == expected
                }),
                "input={input} expected={expected} candidates={candidates:?} surface_candidates={surface_candidates:?}"
            );
    }
}

#[test]
fn l2_surface_motif_cell_repairs_repeated_letter_all_caps_word() {
    let original = "ТРУССС ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| {
            candidate.source == L2_SURFACE_MOTIF_CELL && candidate.text == "ТРУС"
        }),
        "candidates={candidates:?}"
    );
}

#[test]
fn l2_surface_motif_cell_does_not_rewrite_known_word_without_context() {
    let original = "пукнут ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.source != L2_SURFACE_MOTIF_CELL),
        "candidates={candidates:?}"
    );
}

#[test]
fn completion_is_ime_only_and_never_a_post_space_correction() {
    crate::nanda_wave::prefix_crystal::test_model();
    let original = "делай пров ";
    let l1 = run_l1(original);
    let autocorrect_candidates = run_l2(original, &l1);
    assert!(
        autocorrect_candidates
            .iter()
            .all(|candidate| candidate.source != L2_SURFACE_COMPLETION_CELL),
        "post-space correction must not use a completion operator: {autocorrect_candidates:?}"
    );

    let ime_candidates = ime_l2_word_candidates("делай ", "пров", 8);
    assert!(
        ime_candidates
            .iter()
            .any(|candidate| candidate.kind == L2ImeWordCandidateKind::Completion),
        "live IME must retain completion authority: {ime_candidates:?}"
    );
}

#[test]
fn autocorrect_completion_does_not_extend_a_complete_inflected_form() {
    let original = "модель генерит ";
    assert!(surface_motif_stable_existing_word("генерит"));

    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.source != L2_SURFACE_COMPLETION_CELL),
        "a completed form must not enter the post-space completion route: {candidates:?}"
    );
}

#[test]
fn grammar_cell_does_not_fake_unknown_phrase_candidate() {
    let original = "фразы связанности ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.source != "GrammarCell32"));
}

#[test]
fn grammar_cell_generates_agreement_candidate() {
    let original = "расчёт приблизительные ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().any(|candidate| {
        candidate.source == "GrammarCell32" && candidate.text == "расчёт приблизительный"
    }));
}

#[test]
fn grammar_cell_completes_preposition_case_tail() {
    let original = "в задани ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().any(|candidate| {
        candidate.source == "GrammarCell32" && candidate.text == "в задании"
    }));
}

#[test]
fn phrase_cell_does_not_hardcode_customs_actor_candidate() {
    let original = "Поставщик говорит что цена до склада нашего покупателя но таможен мы! ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().all(|candidate| {
        candidate.source != "PhraseCell32"
            || candidate.text
                != "Поставщик говорит что цена до склада нашего покупателя но таможим мы!"
    }));
}

#[test]
fn phrase_cell_does_not_rewrite_customs_actor_without_right_anchor() {
    let original = "Поставщик говорит что цена до склада нашего покупателя но таможен ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| !candidate.text.contains("таможим")));
}

#[test]
fn phrase_cell_does_not_rewrite_customs_actor_without_domain_context() {
    let original = "я сказал что странно но таможен мы! ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .all(|candidate| !candidate.text.contains("таможим")));
}

#[test]
fn l2_exposes_l3_phrase_forecast_candidate_when_llmwave_is_enabled() {
    use super::super::llmwave;
    use crate::typing_cpu::TypingCpu;
    // Keep the process-wide memory and fixture path private to this test.
    const CHILD: &str = "LAY_TEST_ASSISTANT_PHRASE_MEMORY";
    if std::env::var_os(CHILD).is_none() {
        let memory = llmwave::LlmWaveMemory::from_text(
            "на улице опять идёт дождь\nwe are ready for release",
        );
        let path =
            std::env::temp_dir().join(format!("lay-l2-llmwave-{}.llmw.bin", std::process::id()));
        llmwave::write_memory_packet(&path, &memory).unwrap();
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("LAY_LLMWAVE_MEMORY", &path)
            .output();
        let _ = std::fs::remove_file(path);
        let run = run.unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }
    let original = "на улице опять идёт д";
    let memory = llmwave::load_default_memory_uncached();
    // Positive control. The original L3 memory really can complete this word.
    let candidates = llmwave::phrase_forecast_candidates(original, &memory);
    assert!(candidates.iter().any(|candidate| {
        candidate.source == crate::nanda_wave::PHRASE_FORECAST_CELL
            && candidate.text == "на улице опять идёт дождь"
    }));
    assert!(!TypingCpu::phrase_memory_is_warm());
    assert!(TypingCpu::phrase_forecast_candidates(original).is_empty());
    assert!(!TypingCpu::phrase_memory_is_warm());
    let options = WaveOptions::default().with_llmwave_shadow(true);
    let wave = |input: &str| run_l2_with_options(input, &run_l1(input), &options);
    for text in [original, "на улице опять идёт Д", "на улице опять идёт Ё"]
    {
        assert!(wave(text)
            .iter()
            .all(|candidate| candidate.source != crate::nanda_wave::PHRASE_FORECAST_CELL));
    }
    assert!(wave("we are ready for r").iter().any(|candidate| {
        candidate.source == crate::nanda_wave::PHRASE_FORECAST_CELL
            && candidate.text == "we are ready for release"
    }));
    for (input, expected) in [
        ("на улице опять идёт ", "на улице опять идёт дождь"),
        ("we are ready for ", "we are ready for release"),
        ("we are ready for r", "we are ready for release"),
    ] {
        let rows = TypingCpu::phrase_forecast_candidates(input);
        assert!(rows.iter().any(|c| c.text == expected), "{input}");
    }
    assert!(TypingCpu::phrase_memory_is_warm());
    assert!(TypingCpu::phrase_forecast_candidates(original).is_empty());
}

#[test]
fn grammar_cell_keeps_plural_anchor_phrases() {
    for original in ["первые которые ", "такие условие ", "другие перемнные "]
    {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates
                .iter()
                .all(|candidate| candidate.source != "GrammarCell32"),
            "plural anchor phrase should not get grammar candidate: {original:?} -> {candidates:?}"
        );
    }
}

#[test]
fn grammar_cell_keeps_neuter_nouns_ending_with_ie() {
    for original in ["обратил внимание ", "срабатывает переварачивание "]
    {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
                candidates
                    .iter()
                    .all(|candidate| candidate.source != "GrammarCell32"),
                "neuter noun should not get adjective agreement candidate: {original:?} -> {candidates:?}"
            );
    }
}

#[test]
fn grammar_cell_keeps_neutral_clause_context() {
    for original in ["там недоказно ", "что там недоказно "] {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
                candidates
                    .iter()
                    .all(|candidate| candidate.source != "GrammarCell32"),
                "neutral clause should not get grammar agreement candidate: {original:?} -> {candidates:?}"
            );
    }
}

#[test]
fn technical_cell_protects_shell_phrase() {
    let original = "git checkout -b new ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates
        .iter()
        .any(|candidate| candidate.source == "TechTokenCell32"));
}

#[test]
fn layout_cell_does_not_overrule_teacher_for_plain_ascii() {
    let original = "ola ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().all(|candidate| {
        !matches!(
            candidate.origin,
            CandidateOrigin::Layout | CandidateOrigin::LayoutThenTypo
        ) && !matches!(
            candidate.source,
            "LayoutWordCell32" | LAYOUT_THEN_L2_WORD_CENTER
        )
    }));
}

#[test]
fn layout_cell_exposes_known_english_target_even_with_russian_typo_shadow() {
    let original = "вудуеу ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(
        candidates.iter().any(|candidate| matches!(
            candidate.source,
            "LayoutWordCell32" | LAYOUT_THEN_L2_WORD_CENTER
        ) && candidate.text == "delete"),
        "known English layout target must survive Russian typo shadow: {candidates:?}"
    );
}

#[test]
fn short_token_cell_exposes_keyboard_and_visual_hypotheses() {
    let original = "пер b ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert!(candidates.iter().any(|candidate| {
        candidate.source == "ShortTokenCell32" && candidate.text == "пер и"
    }));
    assert!(candidates.iter().any(|candidate| {
        candidate.source == "ShortTokenCell32" && candidate.text == "пер в"
    }));
}

#[test]
fn short_token_cell_marks_ascii_context_as_risky() {
    let original = "vitamin B ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let short = candidates
        .iter()
        .find(|candidate| candidate.source == "ShortTokenCell32" && candidate.text == "vitamin И")
        .expect("short token candidate");
    assert!(short.risk >= 0.40);
}

#[test]
fn l2_surface_layer_marks_internal_extra_fragment_center() {
    let original = "кнокопками ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.text == "кнопками")
        .expect("internal extra fragment candidate");

    assert!(
        candidate
            .support
            .iter()
            .any(|item| item == "l2-operator:internal-extra-fragment"),
        "candidate={candidate:#?}"
    );
}

#[test]
fn known_surface_repeated_letter_geometry_does_not_bypass_reference_authority() {
    let original = "исправленно ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    assert_eq!(
        crate::ru_typo::correct_repeated_letter("исправленно").as_deref(),
        Some("исправлено")
    );
    assert!(crate::russian_lexicon::is_reference_backed_russian_form(
        "исправленно"
    ));
    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "исправлено"),
        "known original surface lost its independent-authority guard: {candidates:#?}"
    );
}

#[test]
fn l2_surface_layer_marks_single_letter_substitution_center() {
    let original = "переварачивается ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.text == "переворачивается")
        .expect("single letter substitution center");

    assert!(
        candidate
            .support
            .iter()
            .any(|item| item == "l2-operator:single-letter-substitution"),
        "candidate={candidate:#?}"
    );
}

#[test]
fn l2_surface_layer_allows_inflection_repair_for_unknown_damaged_suffix() {
    let original = "видешь ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates.iter().any(|candidate| {
            candidate.text == "видишь"
                && candidate
                    .support
                    .iter()
                    .any(|item| item == "l2-operator:single-letter-substitution")
        }),
        "candidates={candidates:#?}"
    );
}

#[test]
fn l2_surface_layer_keeps_stable_inflection_rewrite_protected() {
    let original = "пишешь ";
    let l1 = run_l1(original);
    let candidates = run_l2(original, &l1);

    assert!(
        candidates
            .iter()
            .all(|candidate| candidate.text != "пишишь"),
        "candidates={candidates:#?}"
    );
}

#[test]
fn l2_surface_layer_births_single_missing_letter_centers() {
    for (original, expected) in [("вобще ", "вообще"), ("боле ", "более"), ("можн ", "можно")]
    {
        let l1 = run_l1(original);
        let candidates = run_l2(original, &l1);
        assert!(
            candidates.iter().any(|candidate| {
                candidate.text == expected
                    && candidate.support.iter().any(|item| {
                        item == "l2-operator:single-internal-missing-letter"
                            || item == "l2-operator:single-missing-letter"
                            || item == "l2-surface:single-insertion-reconstruction"
                    })
            }),
            "original={original:?} expected={expected:?} candidates={candidates:#?}"
        );
    }
}

#[test]
fn compact_readout_keeps_verified_adjacent_transposition_in_top_k() {
    let candidates = ime_l2_word_candidates("а ", "поянл", 16);

    assert!(
        candidates
            .iter()
            .any(|candidate| candidate.surface == "понял"),
        "candidates={candidates:#?}"
    );
}

#[test]
fn full_wave_keeps_russian_edit_evidence_without_the_suffix_operator() {
    // Select a non-stable prefix with a real lexical frontier. Otherwise the
    // old implementation would also pass by returning an empty list.
    let memory = surface_motif_memory().expect("lexical fixture");
    let mut checked = 0;
    for prefix in ["пробу", "переза", "прове", "предска", "остано", "перспек"]
    {
        if surface_motif_stable_existing_word(prefix)
            || !memory
                .completion_candidates(prefix, 24, 144)
                .iter()
                .any(|c| {
                    c.word.starts_with(prefix)
                        && (1..=10).contains(&(c.word.chars().count() - prefix.chars().count()))
                })
        {
            continue;
        }
        let context = TailContext::from_text(prefix);
        let l1 = run_l1(prefix);
        for options in [
            WaveOptions::default(),
            WaveOptions::with_disabled(&[L2_SURFACE_MOTIF_CELL.to_string()]),
        ] {
            let candidates = surface_motif_word_candidates("", prefix, &context, &l1, &options);
            assert!(
                candidates
                    .iter()
                    .all(|c| c.source != L2_SURFACE_COMPLETION_CELL
                        && c.origin != CandidateOrigin::Completion),
                "{prefix}: {candidates:?}"
            );
        }
        checked += 1;
    }
    assert!(
        checked > 0,
        "no non-stable control with a real lexical frontier"
    );
    for (token, target) in [("пукнт", "пункт"), ("dowenload", "download")] {
        let context = TailContext::from_text(token);
        let candidates = surface_motif_word_candidates(
            "",
            token,
            &context,
            &run_l1(token),
            &WaveOptions::default(),
        );
        assert!(
            candidates
                .iter()
                .any(|c| c.text == target && c.origin == CandidateOrigin::L2Surface),
            "{token}: {candidates:?}"
        );
    }
}
