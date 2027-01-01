use super::*;
use crate::nanda_wave::candidate_gate::{
    evaluate_native, live_completion_cache_key, live_completion_readout, LiveCompletionScene,
    MaterialPlan,
};
use crate::nanda_wave::usage_prior::UsagePriorSnapshot;
use std::process::Command;

fn request<'a>(left: &'a str, partial: &'a str) -> LiveCompletionRequest<'a> {
    LiveCompletionRequest {
        context_prefix: left,
        partial,
        max_suffix_chars: 16,
        active_composition: true,
        allow_short_lexical: true,
        limit: 12,
    }
}

#[test]
fn embedded_e11_changes_only_the_order() {
    // The production model's publication is process-wide. Other tests may
    // have warmed it already.
    const CHILD: &str = "LAY_TEST_E11_EMBEDDED_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let executable = std::env::current_exe().unwrap();
        // This is a regular executable file, so these child paths cannot be
        // installed usage or context material. Keep the fixture source-free.
        let absent = executable.join("lay-e11-fixture-absent");
        let run = Command::new(executable)
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("LAY_NANDA_L3_CONTEXT_MEMORY", &absent)
            .env("LAY_NANDA_L3_CONTEXT_MANIFEST", &absent)
            .env("LAY_NANDA_WORD_USAGE_EVENTS", &absent)
            .env("LAY_NANDA_WORD_USAGE_COUNTS", &absent)
            .env("LAY_NANDA_WORD_USAGE_FEEDBACK_COUNTS", &absent)
            .env_remove("LAY_NANDA_L3_RUNTIME_STATUS_DIR")
            .env_remove("XDG_RUNTIME_DIR")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&run.stdout);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            run.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{stderr}"
        );
        print!("{stdout}");
        return;
    }

    assert!(prefix_crystal::ready().is_none());
    assert!(matches!(
        e11bare(&request("", "дом")),
        Err(Unavailable::Pending)
    ));
    assert!(READY.get().is_none() && TABLES.get().is_none());

    prefix_crystal::warm_up();
    let engine = ready(&READY).ok().expect("embedded E11 image loaded");
    let native = prefix_crystal::ready().expect("embedded Q70 image loaded");
    let tables = TABLES.get().expect("borrowed E11 tables");
    assert!(tables.len() < embedded::IMAGE.unwrap().raw_len);

    prefix_crystal::warm_up();
    assert!(std::ptr::eq(ready(&READY).ok().unwrap(), engine));
    assert!(std::ptr::eq(prefix_crystal::ready().unwrap(), native));
    assert!(std::ptr::eq(TABLES.get().unwrap(), tables));

    let at_limit = "я".repeat(18);
    let above_limit = "я".repeat(19);
    for invalid in ["", "dom", &at_limit, &above_limit] {
        assert!(
            matches!(e11bare(&request("", invalid)), Ok(None)),
            "{invalid:?}"
        );
    }
    let no_context = e11bare(&request("", "дом"));
    assert!(matches!(no_context, Ok(Some(_))));
    for reset in ["   ", "предыдущее. "] {
        assert!(e11bare(&request(reset, "дом")) == no_context);
    }
    assert!(matches!(
        e11_proposal(
            &request("к новому ", "дом"),
            std::iter::empty::<&str>(),
            None
        ),
        Ok(None)
    ));
    assert!(matches!(
        engine.predict(native, &[], &[], "дом", None, |_| true),
        Err(Unavailable::Pending)
    ));

    assert_visible_ranking();
}

fn assert_visible_ranking() {
    const CONTEXTS: [&str; 8] = [
        "к новому ",
        "мы подошли к новой ",
        "мы подошли к зданию ",
        "у нашего ",
        "мы ",
        "они ",
        "в ",
        "",
    ];
    const PREFIXES: [&str; 12] = [
        "дом",
        "школ",
        "раб",
        "дел",
        "перв",
        "дорог",
        "русск",
        "сильн",
        "сам",
        "ран",
        "нов",
        "книг",
    ];
    let usage = UsagePriorSnapshot::default();
    let mut lifted = 0;
    for left in CONTEXTS {
        for prefix in PREFIXES {
            let query = request(left, prefix);
            let key = live_completion_cache_key(
                &query,
                LiveCompletionScene::General,
                MaterialPlan::RussianSuffix,
            )
            .expect("valid visible fixture");
            let q70 = evaluate_native(&query, &key, &usage, None, None);
            assert!(q70.cacheable && !q70.personal_evidence);
            let shown = live_completion_readout(query).candidates;

            // Both algorithms receive the same request and native inventory.
            // Compare every delivered field while ignoring only the order.
            let mut original: Vec<_> = q70
                .selected
                .iter()
                .map(|row| {
                    (
                        row.surface.as_str(),
                        row.suffix.as_str(),
                        row.replacement,
                        row.source,
                        row.score.to_bits(),
                    )
                })
                .collect();
            let mut ranked: Vec<_> = shown
                .iter()
                .map(|row| {
                    (
                        row.surface.as_str(),
                        row.suffix.as_str(),
                        row.replacement,
                        row.source,
                        row.score.to_bits(),
                    )
                })
                .collect();
            original.sort_unstable();
            ranked.sort_unstable();
            assert_eq!(
                ranked, original,
                "visible inventory for {left:?} {prefix:?}"
            );
            let before = q70.selected.first().map(|row| row.surface.as_str());
            let after = shown.first().map(|row| row.surface.as_str());
            if before != after {
                if lifted == 0 {
                    println!("E12 synthetic lift left={left:?} prefix={prefix:?} {before:?} -> {after:?}");
                }
                lifted += 1;
            }
        }
    }
    assert!(
        lifted > 0,
        "no lift in the fixed set of synthetic contexts and prefixes"
    );
    println!(
        "E12 synthetic queries={} lifted={lifted}",
        CONTEXTS.len() * PREFIXES.len()
    );
}
