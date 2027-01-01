use super::{resolve_previous, Previous};

#[test]
fn native_readout_remains_available_before_preference_is_initialized() {
    use super::{
        cache, initialization_pending, LiveCompletionRequest, LiveCompletionScene, MaterialPlan,
    };
    use crate::nanda_wave::candidate_gate::{
        cached_live_readout_for_scene, live_completion_cache_key, live_completion_readout,
    };
    use crate::nanda_wave::{prefix_crystal, usage_prior};

    const CHILD: &str = "LAY_TEST_TD654_PREFERENCE_STARTUP";
    let mode = match std::env::var(CHILD) {
        Ok(mode) => mode,
        Err(_) => {
            let executable = std::env::current_exe().unwrap();
            use std::os::unix::fs::DirBuilderExt;

            for mode in ["ready", "disabled"] {
                let profile =
                    std::env::temp_dir().join(format!("lay-td654-{}-{mode}", std::process::id()));
                std::fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&profile)
                    .unwrap();
                let mut child = std::process::Command::new(&executable);
                child
                    .args([
                        "--exact",
                        std::thread::current().name().unwrap(),
                        "--nocapture",
                    ])
                    .env(CHILD, mode)
                    .env_remove("LAY_NANDA_L3_RUNTIME_STATUS_DIR")
                    .env_remove("XDG_RUNTIME_DIR");
                for key in [
                    "LAY_CONFIG_PATH",
                    "LAY_NANDA_L3_CONTEXT_MEMORY",
                    "LAY_NANDA_L3_CONTEXT_MANIFEST",
                    "LAY_NANDA_WORD_USAGE_EVENTS",
                    "LAY_NANDA_WORD_USAGE_COUNTS",
                    "LAY_NANDA_WORD_USAGE_FEEDBACK_COUNTS",
                    "LAY_NANDA_USAGE_PRIOR",
                    "LAY_L4_CROSS_SCENE_MEMORY",
                    "LAY_L4_CROSS_SCENE_INBOX",
                ] {
                    child.env(key, profile.join(key));
                }
                let run = child.output();
                std::fs::remove_dir_all(&profile).unwrap();
                let run = run.unwrap();
                let stdout = String::from_utf8_lossy(&run.stdout);
                let stderr = String::from_utf8_lossy(&run.stderr);
                assert!(
                    run.status.success() && stdout.contains("1 passed"),
                    "{mode}: {stdout}\n{stderr}"
                );
            }
            return;
        }
    };

    let request = LiveCompletionRequest {
        context_prefix: "",
        partial: "апр",
        max_suffix_chars: 16,
        active_composition: true,
        allow_short_lexical: true,
        limit: 12,
    };
    let general = LiveCompletionScene::General;
    let suffix = MaterialPlan::RussianSuffix;
    assert!(!request.prediction_ready());

    // Load only Q70 first so the late E11 window does not depend on timing.
    prefix_crystal::test_model();
    assert!(request.native_prediction_ready());
    assert!(!request.prediction_ready());
    assert!(!initialization_pending(
        &request,
        LiveCompletionScene::Terminal,
        suffix
    ));
    assert!(!initialization_pending(
        &request,
        general,
        MaterialPlan::RussianWithEdits
    ));
    assert!(!initialization_pending(
        &LiveCompletionRequest {
            limit: 1,
            ..request
        },
        general,
        suffix,
    ));

    assert!(usage_prior::l2_surface_words_by_usage(1).is_empty());
    let singleton = LiveCompletionRequest {
        partial: "аркадакагропромм",
        ..request
    };
    assert!(!singleton.prediction_ready());
    let no_lift = live_completion_readout(singleton.clone());
    assert_eq!(no_lift.candidates.len(), 1);
    assert_eq!(
        cached_live_readout_for_scene(singleton, general),
        Some(no_lift.candidates)
    );

    let key = live_completion_cache_key(&request, general, suffix).unwrap();
    let fallback = live_completion_readout(request.clone());
    assert_eq!(fallback.candidates[0].surface, "апреля");
    assert!(fallback.timing.recorded && !fallback.timing.cache_hit);
    assert!(cache::get(&key).is_none());
    assert!(cached_live_readout_for_scene(request.clone(), general).is_none());
    assert!(!usage_prior::usage_prior_refresh_due());

    match mode.as_str() {
        "ready" => prefix_crystal::warm_up(),
        "disabled" => super::e11bare::disable_for_test(),
        _ => panic!("unexpected startup fixture {mode}"),
    }
    assert!(request.prediction_ready());

    assert!(usage_prior::l2_surface_words_by_usage(1).is_empty());
    let first = live_completion_readout(request.clone());
    assert!(first.timing.recorded && !first.timing.cache_hit);
    assert_eq!(
        cached_live_readout_for_scene(request.clone(), general).as_deref(),
        Some(first.candidates.as_slice()),
    );
    assert!(
        cached_live_readout_for_scene(request.clone(), LiveCompletionScene::Terminal).is_none()
    );
    for different in [
        LiveCompletionRequest {
            max_suffix_chars: 15,
            ..request
        },
        LiveCompletionRequest {
            context_prefix: " ",
            ..request
        },
    ] {
        assert!(cached_live_readout_for_scene(different, general).is_none());
    }
    assert!(!usage_prior::usage_prior_refresh_due());
    let repeated = live_completion_readout(request);
    assert!(repeated.timing.cache_hit);
    assert_eq!(repeated.candidates, first.candidates);
    if mode == "ready" {
        assert_eq!(first.candidates[0].surface, "апрель");
    } else {
        assert_eq!(first.candidates, fallback.candidates);
    }
}

#[test]
fn first_letter_has_no_previous_readout() {
    assert_eq!(
        resolve_previous("я", "ясно", |_, _| panic!(
            "fresh sequence has no parent"
        )),
        Some(false)
    );
}

#[test]
fn cached_previous_and_cold_sequence_resolve_to_the_same_winner() {
    let expected = resolve_previous("поро", "порог", |prefix, candidate| {
        assert_eq!((prefix, candidate), ("пор", "порог"));
        Some(Previous::Known(false))
    });
    let cold = resolve_previous("поро", "порог", |prefix, candidate| match prefix {
        "пор" => {
            assert_eq!(candidate, "порог");
            // "порог" is the alternate. It loses if "порыв" was already first.
            Some(Previous::Depends {
                native_head: "порыв".into(),
                invert: true,
            })
        }
        "по" => {
            assert_eq!(candidate, "порыв");
            Some(Previous::Depends {
                native_head: "порыв".into(),
                invert: false,
            })
        }
        "п" => {
            assert_eq!(candidate, "порыв");
            Some(Previous::Known(true))
        }
        _ => panic!("prefix left this sequence"),
    });
    assert_eq!(cold, expected);
    assert_eq!(cold, Some(false));

    let interrupted = resolve_previous("поро", "порог", |prefix, _| {
        if prefix == "пор" {
            return Some(Previous::Depends {
                native_head: "порыв".into(),
                invert: true,
            });
        }
        None
    });
    assert_eq!(interrupted, None);
}

#[test]
fn cold_alternate_wins_at_a_single_letter() {
    let result = resolve_previous("по", "порог", |prefix, expected| {
        assert_eq!((prefix, expected), ("п", "порог"));
        Some(Previous::Depends {
            native_head: "порыв".into(),
            invert: true,
        })
    });
    assert_eq!(result, Some(true));
}

#[test]
fn earlier_cache_occupancy_cannot_change_a_settled_sequence() {
    let words = ["порог", "порыв", "поручик"];
    let mut cases = 0;
    for encoded in 0..729 {
        let mut code = encoded;
        let mut frames = [(0, None); 3];
        let mut winners = [None; 3];
        let mut previous = None;
        for (frame, winner) in frames.iter_mut().zip(&mut winners) {
            let native = code % 3;
            let alt = (code / 3) % 3;
            code /= 9;
            *frame = (native, (native != alt).then_some(alt));
            *winner = if previous == Some(native) {
                previous
            } else {
                Some(alt)
            };
            previous = *winner;
        }

        for hit_mask in 0..8 {
            for (goal, word) in words.iter().enumerate() {
                let found = resolve_previous("поро", word, |prefix, expected| {
                    let step = prefix.chars().count() - 1;
                    let (native, alternate) = frames[step];
                    if hit_mask & (1 << step) != 0 {
                        let head = words[winners[step].unwrap()];
                        return Some(Previous::Known(expected == head));
                    }
                    match alternate {
                        Some(alt) if expected == words[alt] || expected == words[native] => {
                            Some(Previous::Depends {
                                native_head: words[native].into(),
                                invert: expected == words[alt],
                            })
                        }
                        Some(_) => Some(Previous::Known(false)),
                        None => Some(Previous::Known(expected == words[native])),
                    }
                });
                assert_eq!(found, Some(winners[2] == Some(goal)));
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 17_496);
}

#[test]
fn two_profiles_keep_their_own_positive_and_negative_evidence() {
    use super::{formgate, has_personal_evidence, ordinary_completion, proposal};
    use crate::nanda_wave::candidate_gate::live_completion_cache_key;
    use crate::nanda_wave::usage_prior::snapshot_from_usage_events_for_tests as snapshot;
    use std::cell::Cell;

    let request = super::LiveCompletionRequest {
        context_prefix: "вижу ",
        partial: "по",
        max_suffix_chars: 16,
        limit: 12,
        active_composition: true,
        allow_short_lexical: true,
    };
    let key = live_completion_cache_key(
        &request,
        super::LiveCompletionScene::General,
        super::MaterialPlan::RussianSuffix,
    )
    .unwrap();

    let candidate = |surface: &str, suffix: &str, score| super::SelectedLiveCompletion {
        surface: surface.into(),
        suffix: suffix.into(),
        replacement: false,
        score,
        rank_score: score,
        source: "V10L22Completion",
    };
    let native = [
        candidate("порыв", "рыв", 0.9),
        candidate("порог", "рог", 0.5),
    ];
    let accepted = r#"{"ts":1,"kind":"accepted_ime","word":"порог","context":["вижу"],"to":"порог","source":"ime","operation":"completion"}"#;
    let rejected = r#"{"ts":2,"kind":"rejected_candidate","word":"порог","context":["вижу"],"to":"порог","source":"ime","operation":"completion"}"#;
    let observations = [
        (snapshot(""), false),
        (snapshot(accepted), true),
        (snapshot(rejected), true),
    ];
    let observer_calls = Cell::new(0);
    for (usage, has_history) in observations {
        let context = usage.prepare_hot_context(&["вижу".into()]);
        let state = crate::transition_relation::signed_memory_state_id(request.partial);
        let sample = usage.hot_readout_prepared(
            &context,
            "L2LiveCandidateGate32",
            "completion",
            &state,
            "порог",
        );
        let personal = has_personal_evidence(sample);
        assert_eq!(personal, has_history);
        let alternative = proposal(
            &request,
            &key,
            personal,
            &native,
            |_| Some(false),
            |_| {
                observer_calls.set(observer_calls.get() + 1);
                Ok(Some("порог".into()))
            },
        )
        .ok()
        .unwrap();
        let lift = formgate::decide(
            &native,
            request.partial,
            alternative
                .as_ref()
                .map(|proposal| proposal.surface.as_str()),
            |_| Some(false),
            ordinary_completion,
        );
        assert_eq!(lift, (!has_history).then_some(1));
    }
    assert_eq!(observer_calls.get(), 1);
}

fn lookup_fixture() -> (
    super::LiveCompletionRequest<'static>,
    super::LiveCompletionCacheKey,
    [super::SelectedLiveCompletion; 2],
) {
    use crate::nanda_wave::candidate_gate::live_completion_cache_key;

    let request = super::LiveCompletionRequest {
        context_prefix: "вижу ",
        partial: "по",
        max_suffix_chars: 16,
        limit: 12,
        active_composition: true,
        allow_short_lexical: true,
    };
    let key = live_completion_cache_key(
        &request,
        super::LiveCompletionScene::General,
        super::MaterialPlan::RussianSuffix,
    )
    .unwrap();
    let candidate = |surface: &str, suffix: &str| super::SelectedLiveCompletion {
        surface: surface.into(),
        suffix: suffix.into(),
        replacement: false,
        score: 0.6,
        rank_score: 0.6,
        source: "V10L22Completion",
    };
    (
        request,
        key,
        [candidate("порыв", "рыв"), candidate("порог", "рог")],
    )
}

#[test]
fn excluded_routes_never_request_previous_or_e11() {
    use super::{proposal, LiveCompletionScene, MaterialPlan};

    let (request, key, native) = lookup_fixture();
    fn exclude(
        request: &super::LiveCompletionRequest<'_>,
        key: &super::LiveCompletionCacheKey,
        personal_evidence: bool,
        native: &[super::SelectedLiveCompletion],
    ) {
        assert!(matches!(
            proposal(
                request,
                key,
                personal_evidence,
                native,
                |_| panic!("ineligible request consulted previous completion"),
                |_| panic!("ineligible request consulted E11bare")
            ),
            Ok(None)
        ));
    }
    for (scene, plan) in [
        (LiveCompletionScene::Terminal, MaterialPlan::RussianSuffix),
        (LiveCompletionScene::General, MaterialPlan::RussianWithEdits),
        (LiveCompletionScene::General, MaterialPlan::Ascii),
    ] {
        let excluded = super::LiveCompletionCacheKey {
            scene,
            plan,
            ..key.clone()
        };
        exclude(&request, &excluded, false, &native[..]);
    }
    let inactive = super::LiveCompletionRequest {
        active_composition: false,
        ..request
    };
    let short_disabled = super::LiveCompletionRequest {
        allow_short_lexical: false,
        ..request
    };
    exclude(&inactive, &key, false, &native[..]);
    exclude(&short_disabled, &key, false, &native[..]);
    exclude(&request, &key, true, &native[..]);
    exclude(&request, &key, false, &native[..1]);
    for partial in ["po".to_owned(), "п".repeat(19)] {
        let excluded = super::LiveCompletionCacheKey {
            partial,
            ..key.clone()
        };
        exclude(&request, &excluded, false, &native[..]);
    }
    let mut invalid = native.clone();
    invalid[1].replacement = true;
    exclude(&request, &key, false, &invalid[..]);
    invalid[1].replacement = false;
    invalid[1].source = "unknown";
    exclude(&request, &key, false, &invalid[..]);
    invalid[1].source = native[1].source;
    invalid[1].surface = "поrog".into();
    invalid[1].suffix = "rog".into();
    exclude(&request, &key, false, &invalid[..]);
}

#[test]
fn proposal_reads_previous_once_and_reuses_the_answer() {
    use std::cell::Cell;

    let (request, key, native) = lookup_fixture();
    for cached in [Some(true), Some(false), None] {
        let previous_calls = Cell::new(0);
        let proposal_calls = Cell::new(0);
        let result = super::proposal(
            &request,
            &key,
            false,
            &native,
            |head| {
                assert_eq!(head, "порыв");
                previous_calls.set(previous_calls.get() + 1);
                cached
            },
            |query| {
                assert_eq!(query.partial, "по");
                proposal_calls.set(proposal_calls.get() + 1);
                Ok(Some("порог".into()))
            },
        )
        .ok()
        .unwrap();
        assert_eq!(previous_calls.get(), 1);
        if cached == Some(true) {
            assert!(result.is_none());
            assert_eq!(proposal_calls.get(), 0);
        } else {
            assert_eq!(proposal_calls.get(), 1);
            let chosen = result.unwrap();
            assert_eq!(chosen.cached_previous, cached);
            assert_eq!(chosen.surface, "порог");
        }
    }
}

#[test]
fn canonical_prefix_is_requested_only_after_an_allowed_lookup() {
    let (mut request, key, native) = lookup_fixture();
    request.partial = "ПО";
    let result = super::proposal(
        &request,
        &key,
        false,
        &native,
        |_| Some(true),
        |_| panic!("cached equal leader should settle before E11bare"),
    );
    assert!(matches!(result, Ok(None)));

    let result = super::proposal(
        &request,
        &key,
        false,
        &native,
        |_| None,
        |query| {
            assert_eq!(query.partial, "по");
            assert_eq!(query.context_prefix, "вижу ");
            Ok(None)
        },
    );
    assert!(matches!(result, Ok(None)));
}
