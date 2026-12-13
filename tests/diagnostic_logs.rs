//! Use generated logs only. Never read a developer's settings or input history.
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Log(PathBuf);

impl Log {
    fn new(name: &str, data: &str) -> Self {
        let home = std::env::temp_dir().join(format!("lay-log-{}-{name}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let log = Self(home);
        let folder = log.0.join(".local/share/lay");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("recent_actions.jsonl"), data).unwrap();
        log
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_lay-debug-actions"));
        cmd.env_clear().env("HOME", &self.0).current_dir(&self.0);
        cmd
    }

    fn run(&self, option: &str) -> Output {
        self.command().arg(option).output().unwrap()
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn corrupted_record_cannot_disappear_from_report_or_leak_text() {
    let log = Log::new(
        "partial",
        "{\"kind\":\"typing-assist\"}\n{\"from\":\"sample-private",
    );
    for flag in [
        "--unsafe-gate",
        "--transition-replay",
        "--candidate-report",
        "--unsafe-edits",
    ] {
        let reply = log.run(flag);
        assert_eq!(reply.status.code(), Some(1), "{flag}");
        assert!(reply.stdout.is_empty());
        let err = String::from_utf8_lossy(&reply.stderr);
        assert!(err.contains("line 2"), "{err}");
        assert!(!err.contains("sample-private"));
    }
}

#[test]
fn no_observations_cannot_certify_a_gate() {
    let log = Log::new("empty", "\n  \n");
    for flag in ["--unsafe-gate", "--transition-replay"] {
        let reply = log.run(flag);
        assert_eq!(reply.status.code(), Some(1), "{flag}");
        let report: Value = serde_json::from_slice(&reply.stdout).unwrap();
        assert_eq!(report["records"]["total"], 0);
        assert_ne!(report["verdict"], "PASS");
        assert_ne!(report["verdict"], "PASS-shadow");
    }
}

#[test]
fn a_malformed_boolean_cannot_be_interpreted_as_verified() {
    for (n, field) in [
        json!({"boundary_changed":"false"}),
        json!({"word_count_changed": 3}),
        json!({"would_touch_words": -2}),
        json!({"input_gate":{"decision_outcome":false}}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = field;
        row["kind"] = json!("candidate_before_apply");
        let probe = Log::new(&format!("malformed-{n}"), &row.to_string());
        for flag in ["--unsafe-gate", "--transition-replay"] {
            let r = probe.run(flag);
            assert_eq!(r.status.code(), Some(1), "{flag} {n}");
            assert!(r.stdout.is_empty());
        }
    }
    let log = Log::new(
        "type",
        &json!({
            "kind": "candidate_before_apply",
            "transition_left_context_changed": true,
            "transition_verified": "false"
        })
        .to_string(),
    );
    for flag in ["--unsafe-gate", "--transition-replay"] {
        let reply = log.run(flag);
        assert_eq!(reply.status.code(), Some(1));
        assert!(reply.stdout.is_empty());
    }
}

#[test]
fn unverified_single_word_mutation_cannot_pass_safety_summary() {
    let blocked=Log::new("blocked", &json!({"kind":"candidate_before_apply","action_kind":"block_unsafe","changes_non_last_word":true,"safety_allow_apply":false}).to_string());
    let refused=Log::new("refused", &json!({"kind":"typing-assist","input_gate":{"decision_outcome":"veto","candidate_scores":[{"selected":true,"edit_transition_left_context_changed":false,"edit_transition_verified":false}]}}).to_string());
    for flag in ["--unsafe-gate", "--transition-replay"] {
        assert!(blocked.run(flag).status.success(), "blocked {flag}");
        assert!(refused.run(flag).status.success(), "refused {flag}");
    }
    let missing = Log::new("legacy-left", &json!({"kind":"candidate_before_apply","changes_non_last_word":true,"safety_allow_apply":true}).to_string());
    for flag in ["--unsafe-gate", "--transition-replay"] {
        let r = missing.run(flag);
        assert_eq!(r.status.code(), Some(1), "{flag}");
        assert!(!r.stdout.is_empty());
    }
    let log = Log::new(
        "single",
        &json!({
            "kind": "candidate_before_apply",
            "action_kind": "replace",
            "transition_left_context_changed": false,
            "transition_verified": false,
            "safety_allow_apply": true
        })
        .to_string(),
    );
    for flag in ["--unsafe-gate", "--transition-replay"] {
        let reply = log.run(flag);
        assert_eq!(reply.status.code(), Some(1));
        let report: Value = serde_json::from_slice(&reply.stdout).unwrap();
        assert_eq!(report["records"]["total"], 1);
    }
}

#[test]
fn every_selected_candidate_is_accounted_for() {
    for left in [false, true] {
        let log = Log::new("later-risk", &json!({
        "kind": "typing-assist",
        "input_gate": {
            "decision_outcome": "apply",
            "candidate_scores": [
                {"selected": true, "edit_transition_verified": true},
                {"selected": true, "edit_transition_left_context_changed": left, "edit_transition_verified": false}
            ]
        }
    }).to_string());
        let reply = log.run("--unsafe-gate");
        assert_eq!(reply.status.code(), Some(1));
        let report: Value = serde_json::from_slice(&reply.stdout).unwrap();
        assert_eq!(report["verdict"], "VETO");
        let replay = log.run("--transition-replay");
        assert_eq!(replay.status.code(), Some(1));
        let report: Value = serde_json::from_slice(&replay.stdout).unwrap();
        assert_ne!(report["verdict"], "PASS-shadow");
    }
}

#[test]
fn candidate_mean_preserves_fractional_observations() {
    let rows = [1, 2].map(|count| {
        json!({"kind":"typing-assist","input_gate":{"candidate_count":count}}).to_string()
    });
    let log = Log::new("fraction", &rows.join("\n"));
    let reply = log.run("--candidate-report");
    assert!(reply.status.success());
    let report: Value = serde_json::from_slice(&reply.stdout).unwrap();
    assert_eq!(report["candidate_count"]["total"], 3);
    assert_eq!(report["candidate_count"]["avg_per_gate_record"], 1.5);
}

#[test]
fn diagnostic_requires_one_explicit_operation() {
    let log = Log::new("conflicting", "{\"kind\":\"typing-assist\"}\n");
    for flag in ["--unsafe-gate", "--typo"] {
        let reply = log
            .command()
            .args(["--unsafe-scoreboard", flag])
            .output()
            .unwrap();
        assert_eq!(reply.status.code(), Some(2));
        assert!(reply.stdout.is_empty());
    }
    assert!(log.run("--unsafe-gate").status.success());
}

#[test]
fn trace_filter_uses_exact_writer_path_and_not_the_default() {
    let log = Log::new("trace", "");
    let trace = log.0.join("private.jsonl");
    let row = json!({"kind":"ibus_committed_tail_replace_guard","reason":"stale_field"});
    fs::write(&trace, row.to_string()).unwrap();
    let reply = log
        .command()
        .env("LAY_IBUS_TRACE_PATH", trace)
        .arg("--stale-tail")
        .output()
        .unwrap();
    assert!(reply.status.success());
    assert_eq!(serde_json::from_slice::<Value>(&reply.stdout).unwrap(), row);
}

#[test]
fn never_fall_back_to_an_unrelated_log_in_the_current_directory() {
    let log = Log::new("path", "{\"kind\":\"typing-assist\"}\n");
    for home in [None, Some(""), Some(".")] {
        let mut cmd = log.command();
        cmd.env_remove("HOME");
        if let Some(value) = home {
            cmd.env("HOME", value);
        }
        let reply = cmd.arg("--unsafe-gate").output().unwrap();
        assert_eq!(reply.status.code(), Some(1));
        assert!(reply.stdout.is_empty());
    }
}
