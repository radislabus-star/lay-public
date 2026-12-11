//! Small, opt-in TD-123 sample driven by the shared Space correction API.

use lay::config::LayConfig;
use lay::correction_core::{
    live_correction_mode, resolve_text_correction, CandidateReadoutRoute, CorrectionRequest,
};
use lay::exact_layout_authority::FactoryEngineProfile;
use lay::ime_correction::{
    decide_space_autocorrect_observed_if_current, ActiveCompositionAutocorrectRequest,
};
use lay::lexical_authority_frame::{
    LexicalAuthorityConfigIdentityV1, LexicalAuthorityCoordinatesV1, LexicalAuthorityFrameV1,
};
use lay::nanda_wave::{
    exact_v13_status, send_l11_service_request, L1ServiceRequest, L1ServiceResponse,
};
use lay::text_edit::{apply_replacement_plan_to_text, authorize_backend_edit, TextEditBackend};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::FileTypeExt;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Case {
    group: String,
    id: String,
    input: String,
    #[serde(default)]
    editable_pair: bool,
    #[serde(flatten)]
    expectation: Expectation,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "expect", rename_all = "snake_case")]
enum Expectation {
    Apply { expected: String },
    Keep,
    KeepOrApply { expected: String },
    Retain { expected: String },
}

struct PrivateFeedback(PathBuf);

impl PrivateFeedback {
    fn prepare() -> Self {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("lay-audit-{}-{timestamp}", std::process::id()));
        std::fs::create_dir(&directory).expect("isolated feedback directory");
        let guard = Self(directory);
        let events = guard.0.join("events.jsonl");
        let feedback = guard.0.join("feedback.json");
        std::fs::write(&events, concat!(
                r#"{"ts":1,"kind":"rejected_candidate","word":"делай","from":"тут ltkfq","to":"тут делай","context":["тут"],"source":"layout","operation":"replacement","operator":"layout_projection:en_to_ru:current_token","layout_direction":"en_to_ru","layout_scope":"current_token","surface":"op=layout_projection|shape=replace|words=1:1"}"#,
            "\n"
        ))
        .expect("seed a rejection for one observed context");
        let report = lay::nanda_wave::compile_usage_feedback_snapshot(&events, &feedback)
            .expect("compile the isolated rejection");
        assert_eq!(report["parsed_events"], 1);
        assert_eq!(report["surface_anti_states"], 1);
        std::env::set_var("LAY_NANDA_WORD_USAGE_EVENTS", &events);
        std::env::set_var("LAY_NANDA_WORD_USAGE_FEEDBACK_COUNTS", &feedback);
        std::env::set_var("LAY_NANDA_WORD_USAGE_COUNTS", guard.0.join("counts.json"));
        std::env::set_var("LAY_NANDA_USAGE_PRIOR", guard.0.join("prior.json"));
        guard
    }
}

impl Drop for PrivateFeedback {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn check_case(case: &Case, epoch: u64, config: &LayConfig) -> Result<(), String> {
    let (prefix, token) = lay::word_reader::split_last_ws_token(&case.input)
        .expect("each case ends in a complete token");
    let cursor = u32::try_from(token.chars().count()).expect("short token");
    let active_ru = !token.is_ascii();
    let engine = if active_ru {
        FactoryEngineProfile::Ru
    } else {
        FactoryEngineProfile::UsQwerty
    };
    let identity = LexicalAuthorityConfigIdentityV1::from_config(config);
    let coordinates = LexicalAuthorityCoordinatesV1::new(
        11,
        [11, 19],
        23,
        token.to_owned(),
        prefix.to_owned(),
        cursor,
        (cursor, cursor),
        String::new(),
        0,
        epoch,
        identity.identity_fingerprint(),
    );
    let frame = LexicalAuthorityFrameV1::from_exact_parts(
        "/offline/autocorrect-audit".into(),
        Some("autocorrect-audit".into()),
        epoch,
        case.input.clone(),
        prefix.to_owned(),
        token.to_owned(),
        false,
        active_ru,
        engine,
        None,
        37,
        epoch,
        identity,
    )
    .with_coordinates(coordinates);
    let text = format!("{} ", case.input);

    if let Expectation::Retain { expected } = &case.expectation {
        let resolution = resolve_text_correction(CorrectionRequest {
            text: &text,
            lexical_authority_frame: Some(&frame),
            auto_replace: config.auto_replace,
            typing_assist: config.typing_assist,
            auto_switch_layout: config.auto_switch_layout,
            correction_safety: config.active_correction_safety(),
            typing_assist_pipeline: &config.typing_assist_pipeline,
            nanda_autocorrect: config.nanda_autocorrect,
            nanda_candidate_route: CandidateReadoutRoute::live_default(),
            nanda_wave_options: config.active_nanda_wave_options(),
            mode: live_correction_mode(config.nanda_autocorrect),
        });
        return resolution
            .candidates
            .iter()
            .any(|candidate| candidate.replacement.trim_end() == expected)
            .then_some(())
            .ok_or_else(|| {
                format!(
                    "target {expected:?} absent from {} candidates",
                    resolution.candidates.len()
                )
            });
    }

    let observed = decide_space_autocorrect_observed_if_current(
        ActiveCompositionAutocorrectRequest {
            text: &format!("{token} "),
            committed_tail: &case.input,
            config,
            lexical_authority_frame: Some(&frame),
            active_layout_is_ru: Some(active_ru),
        },
        None,
        case.editable_pair.then_some(case.input.as_str()),
        &|| true,
    )
    .expect("the offline frame cannot be superseded");
    let authorization = observed
        .decision
        .map(|decision| authorize_backend_edit(TextEditBackend::Ime, decision.action));
    let backend_reason = authorization.as_ref().map(|result| result.reason);
    let edit = authorization.and_then(|result| result.into_authorized());
    let applied = edit.is_some();
    let output = if let Some(edit) = edit {
        let action = edit.action();
        let Some(plan) = action.plan() else {
            return Err("an authorized replacement must carry an edit plan".into());
        };
        if !case.input.ends_with(action.from_text()) {
            return Err(format!(
                "the edit expects a different suffix {:?}",
                action.from_text()
            ));
        }
        apply_replacement_plan_to_text(&case.input, plan)
    } else {
        text
    };
    let passes = match &case.expectation {
        Expectation::Apply { expected } => applied && output == format!("{expected} "),
        Expectation::Keep => !applied,
        Expectation::KeepOrApply { expected } => !applied || output == format!("{expected} "),
        Expectation::Retain { .. } => unreachable!("retention has its own check"),
    };
    passes.then_some(()).ok_or_else(|| {
        format!(
            "expected={:?}, output={output:?}, no_apply={:?}, backend={backend_reason:?}",
            case.expectation, observed.no_apply_stage
        )
    })
}

#[test]
#[ignore = "uses the canonical models and an isolated L1.1 fixture; open groups report FAIL"]
fn autocorrect_audit_sample() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("fixtures/autocorrect_failure_groups.json"))
            .expect("valid autocorrection fixture");
    let groups: BTreeSet<_> = cases.iter().map(|case| case.group.as_str()).collect();
    assert_eq!(groups.len(), 9);
    assert_eq!(
        cases
            .iter()
            .map(|case| &case.id)
            .collect::<BTreeSet<_>>()
            .len(),
        cases.len()
    );
    let socket = PathBuf::from(
        std::env::var_os("LAY_L11_SOCKET").expect("BLOCKED: supply a private L1.1 socket"),
    );
    assert!(
        std::fs::metadata(&socket).is_ok_and(|entry| entry.file_type().is_socket()),
        "BLOCKED: the private L1.1 socket is missing"
    );
    let health = send_l11_service_request(&socket, &L1ServiceRequest::Health)
        .expect("BLOCKED: private L1.1 health request failed");
    assert!(
        matches!(health, L1ServiceResponse::Health { report } if report.package_bytes.unwrap_or(0) > 0),
        "BLOCKED: private L1.1 has no loaded package"
    );
    let _feedback = PrivateFeedback::prepare();
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    assert!(
        lay::typing_cpu::TypingCpu::warm_l2_for_ime(),
        "BLOCKED: canonical L2 warm-up failed"
    );
    let v13_status = exact_v13_status();
    assert_eq!(
        v13_status["status"], "ready_immutable_owner",
        "BLOCKED: the V13 typed index is unavailable or incompatible: {v13_status}"
    );
    lay::typing_assist::warm_up();
    let config = LayConfig {
        auto_replace: true,
        auto_switch_layout: true,
        nanda_autocorrect: true,
        typing_assist: true,
        ..LayConfig::default()
    };

    let mut scores = BTreeMap::<&str, (usize, usize)>::new();
    for (index, case) in cases.iter().enumerate() {
        let (passed, total) = scores.entry(&case.group).or_default();
        *total += 1;
        match check_case(case, index as u64 + 1, &config) {
            Ok(()) => *passed += 1,
            Err(error) => println!(
                "FAIL {} / {} {:?}: {error}",
                case.group, case.id, case.input
            ),
        }
    }
    for (group, (passed, total)) in &scores {
        println!(
            "{} {group} {passed}/{total}",
            if passed == total { "PASS" } else { "FAIL" }
        );
    }

    check_modal_imperative_regression(&config, cases.len() as u64 + 1);

    let passed: usize = scores.values().map(|(passed, _)| passed).sum();
    assert_eq!(
        passed,
        cases.len(),
        "open autocorrection cases are listed above"
    );
}

fn check_modal_imperative_regression(config: &LayConfig, first_epoch: u64) {
    let examples = [
        ("представление надо замнть", None),
        ("какие провода нужно замнть", None),
        (
            "теперь внимательно замнть",
            Some("теперь внимательно заметь"),
        ),
        ("решение надо, замнть", Some("решение надо, заметь")),
        ("представление надо заменить", None),
        ("фонарь надо мною", None),
    ];
    for (index, (input, expected)) in examples.iter().enumerate() {
        let case = Case {
            group: "modal_imperative".into(),
            id: index.to_string(),
            input: (*input).into(),
            editable_pair: false,
            expectation: expected.map_or(Expectation::Keep, |wording| Expectation::Apply {
                expected: wording.into(),
            }),
        };
        if let Err(error) = check_case(&case, first_epoch + index as u64, config) {
            panic!("modal imperative regression for {input:?}: {error}");
        }
    }
    println!("MODAL_REGRESSION {0}/{0}", examples.len());
}
