use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

const RECENT_ACTIONS: &str = ".local/share/lay/recent_actions.jsonl";

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [arg] = args.as_slice() else {
        return usage(2);
    };
    let flag = arg.to_str().unwrap_or_default();
    match flag {
        "-h" | "--help" => return usage(0),
        "--unsafe-edits"
        | "--unsafe-scoreboard"
        | "--unsafe-gate"
        | "--candidate-report"
        | "--transition-replay"
        | "--stale-tail" => {}
        _ => return usage(2),
    }
    let trace = flag == "--stale-tail";
    let override_path = trace && std::env::var_os("LAY_IBUS_TRACE_PATH").is_some();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if !override_path && !home.is_absolute() {
        eprintln!("absolute HOME required to locate a Lay log");
        return ExitCode::FAILURE;
    }
    let path = if trace {
        lay::debug_log::ibus_runtime_trace_path()
    } else {
        home.join(RECENT_ACTIONS)
    };
    let Ok(data) = std::fs::read_to_string(&path) else {
        eprintln!("cannot read {}", path.display());
        return ExitCode::FAILURE;
    };
    let mut scoreboard = UnsafeScoreboard::default();
    let mut report = CandidateReport::default();
    let mut replay = TransitionReplay::default();
    let mut matching = Vec::new();
    for (index, line) in data.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some(row) = serde_json::from_str::<Value>(line)
            .ok()
            .filter(|row| valid_record(row, trace))
        else {
            // Action data may contain private text. Do not copy it to stderr.
            eprintln!("invalid Lay record at line {}", index + 1);
            return ExitCode::FAILURE;
        };
        match flag {
            "--unsafe-edits" if unsafe_edit(&row) => matching.push(row),
            "--stale-tail" if stale_tail_guard(&row) => matching.push(row),
            "--unsafe-gate" | "--unsafe-scoreboard" => scoreboard.inspect(&row),
            "--transition-replay" => replay.inspect(&row),
            "--candidate-report" => report.inspect(&row),
            _ => {}
        }
    }
    // Do not emit partial data if the writer was interrupted on a later row.
    match flag {
        "--unsafe-gate" | "--unsafe-scoreboard" => {
            println!("{}", scoreboard.to_json(&path));
            if flag == "--unsafe-gate" && !scoreboard.passes_gate() {
                return ExitCode::FAILURE;
            }
        }
        "--transition-replay" => {
            println!("{}", replay.to_json(&path));
            if !replay.passes_gate() {
                return ExitCode::FAILURE;
            }
        }
        "--candidate-report" => println!("{}", report.to_json(&path)),
        _ => {
            for row in matching {
                println!("{row}");
            }
        }
    }
    ExitCode::SUCCESS
}

fn usage(status: u8) -> ExitCode {
    eprintln!(
        "usage: lay-debug-actions --unsafe-edits | --unsafe-scoreboard | --unsafe-gate | --candidate-report | --transition-replay | --stale-tail"
    );
    ExitCode::from(status)
}

// Fields added to the log over time can be absent, but a mistyped flag
// must never default to a successful verification or an absent selection.
fn valid_record(row: &Value, trace: bool) -> bool {
    if !row
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
    {
        return false;
    }
    if trace {
        return true;
    }
    let booleans = |value: &Value, keys: &[&str]| {
        keys.iter()
            .all(|key| value.get(*key).is_none_or(Value::is_boolean))
    };
    if !booleans(
        row,
        &[
            "safety_allow_apply",
            "transition_verified",
            "transition_left_context_changed",
            "changes_non_last_word",
            "boundary_changed",
            "word_count_changed",
        ],
    ) || !row.get("would_touch_words").is_none_or(Value::is_u64)
    {
        return false;
    }
    let Some(gate) = row.get("input_gate") else {
        return true;
    };
    gate.is_object()
        && gate.get("candidate_count").is_none_or(Value::is_u64)
        && gate.get("decision_outcome").is_none_or(Value::is_string)
        && gate
            .get("selected_gate_action")
            .is_none_or(Value::is_string)
        && gate.get("candidate_scores").is_none_or(|scores| {
            scores.as_array().is_some_and(|list| {
                list.iter().all(|candidate| {
                    candidate.is_object()
                        && booleans(
                            candidate,
                            &[
                                "selected",
                                "edit_transition_left_context_changed",
                                "edit_transition_verified",
                            ],
                        )
                })
            })
        })
}

fn stale_tail_guard(value: &Value) -> bool {
    value.get("kind").and_then(Value::as_str) == Some("ibus_committed_tail_replace_guard")
        && value
            .get("reason")
            .and_then(Value::as_str)
            .is_some_and(|reason| reason.contains("stale"))
}

fn unsafe_edit(value: &Value) -> bool {
    !unsafe_reasons(value).is_empty()
}

fn blocked_unsafe_candidate(value: &Value) -> bool {
    value.get("kind").and_then(Value::as_str) == Some("candidate_before_apply")
        && value.get("action_kind").and_then(Value::as_str) == Some("block_unsafe")
        && !value
            .get("safety_allow_apply")
            .and_then(Value::as_bool)
            .unwrap_or(true)
}

fn changes_left_context(row: &Value) -> bool {
    ["transition_left_context_changed", "changes_non_last_word"]
        .iter()
        .any(|key| row.get(*key).and_then(Value::as_bool) == Some(true))
}

// Older events lack a proof flag. They cannot establish a change to the left
// context. An explicit failed proof never counts as a verified transition.
fn verified(row: &Value, field: &str, left_context: bool) -> bool {
    row.get(field)
        .and_then(Value::as_bool)
        .unwrap_or(!left_context)
}

fn unsafe_reasons(value: &Value) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if value.get("kind").and_then(Value::as_str) == Some("candidate_before_apply") {
        if blocked_unsafe_candidate(value) {
            return reasons;
        }
        if value
            .get("boundary_changed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || value
                .get("word_count_changed")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            reasons.push("boundary_changed");
        }
        if value
            .get("changes_non_last_word")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || value
                .get("would_touch_words")
                .and_then(Value::as_u64)
                .is_some_and(|words| words > 1)
        {
            reasons.push("multiword_touch");
        }
        if !value
            .get("safety_allow_apply")
            .and_then(Value::as_bool)
            .unwrap_or(true)
        {
            reasons.push("safety_block");
        }
        let changed = changes_left_context(value);
        if changed {
            reasons.push("transition_left_context_changed");
        }
        if !verified(value, "transition_verified", changed) {
            reasons.push("unverified_transition");
        }
        append_selected_candidate_reasons(value, &mut reasons);
        return reasons;
    }

    let from = value.get("from").and_then(Value::as_str).unwrap_or("");
    let to = value.get("to").and_then(Value::as_str).unwrap_or("");
    if from.is_empty() || to.is_empty() {
        append_selected_candidate_reasons(value, &mut reasons);
        return reasons;
    }
    let from_words = from.split_whitespace().collect::<Vec<_>>();
    let to_words = to.split_whitespace().collect::<Vec<_>>();
    let word_count_changed = from_words.len() != to_words.len();
    let left_context_changed = from_words.len() >= 2
        && from_words.len() == to_words.len()
        && from_words[..from_words.len() - 1] != to_words[..to_words.len() - 1];
    let nanda_multiword = value
        .pointer("/input_gate/selected_source")
        .and_then(Value::as_str)
        == Some("nanda")
        && from_words.len() >= 2;
    if word_count_changed {
        reasons.push("word_count_changed");
    }
    if left_context_changed {
        reasons.push("left_context_changed");
    }
    if nanda_multiword {
        reasons.push("nanda_multiword");
    }
    append_selected_candidate_reasons(value, &mut reasons);
    reasons
}

fn is_slow_output(value: &Value) -> bool {
    value
        .get("output_ms")
        .and_then(Value::as_u64)
        .is_some_and(|ms| ms >= 250)
}

fn append_selected_candidate_reasons(row: &Value, reasons: &mut Vec<&'static str>) {
    let Some(gate) = row.get("input_gate") else {
        return;
    };
    if logged_gate_outcome(row, gate).is_some_and(|outcome| outcome != "apply") {
        return;
    }
    let Some(candidates) = gate.get("candidate_scores").and_then(Value::as_array) else {
        return;
    };
    let mut changed = false;
    let mut unverified = false;
    for selected in candidates
        .iter()
        .filter(|candidate| candidate.get("selected").and_then(Value::as_bool) == Some(true))
    {
        let changes_left = selected
            .get("edit_transition_left_context_changed")
            .and_then(Value::as_bool)
            == Some(true);
        changed |= changes_left;
        unverified |= !verified(selected, "edit_transition_verified", changes_left);
    }
    if changed {
        reasons.push("selected_left_context_changed");
    }
    if unverified {
        reasons.push("selected_unverified_transition");
    }
}

#[derive(Default)]
struct UnsafeScoreboard {
    records: usize,
    unsafe_records: usize,
    gate_failures: usize,
    blocked_unsafe: usize,
    candidate_before_apply: usize,
    action_records: usize,
    boundary_changed: usize,
    multiword_touch: usize,
    transition_left_context_changed: usize,
    unverified_transition: usize,
    selected_left_context_changed: usize,
    selected_unverified_transition: usize,
    nanda_multiword: usize,
    slow_output: usize,
    mutation_routes: BTreeMap<String, usize>,
}

#[derive(Default)]
struct CandidateReport {
    records: usize,
    gate_records: usize,
    total_candidates: u64,
    selected_sources: BTreeMap<String, usize>,
    selected_error_classes: BTreeMap<String, usize>,
    selected_gate_actions: BTreeMap<String, usize>,
    bayes_selected: usize,
    deterministic_candidates: u64,
    nanda_candidates: u64,
    apply_candidates: u64,
    suggest_only_candidates: u64,
    veto_candidates: u64,
    max_output_ms: u64,
}

impl CandidateReport {
    fn inspect(&mut self, value: &Value) {
        self.records += 1;
        if let Some(ms) = value.get("output_ms").and_then(Value::as_u64) {
            self.max_output_ms = self.max_output_ms.max(ms);
        }
        let Some(gate) = value.get("input_gate") else {
            return;
        };
        self.gate_records += 1;
        let scoreboard = gate.get("scoreboard");
        self.total_candidates = self.total_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("total_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_else(|| {
                    gate.get("candidate_count")
                        .and_then(Value::as_u64)
                        .unwrap_or_default()
                }),
        );
        self.deterministic_candidates = self.deterministic_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("deterministic_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        );
        self.nanda_candidates = self.nanda_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("nanda_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        );
        self.apply_candidates = self.apply_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("apply_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        );
        self.suggest_only_candidates = self.suggest_only_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("suggest_only_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        );
        self.veto_candidates = self.veto_candidates.saturating_add(
            scoreboard
                .and_then(|scoreboard| scoreboard.get("veto_candidates"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        );
        if scoreboard
            .and_then(|scoreboard| scoreboard.get("selected_bayes_posterior_milli"))
            .and_then(Value::as_i64)
            .is_some()
        {
            self.bayes_selected += 1;
        }
        if let Some(source) = gate.get("selected_source").and_then(Value::as_str) {
            *self.selected_sources.entry(source.to_string()).or_insert(0) += 1;
        }
        if let Some(error_class) = gate.get("selected_error_class").and_then(Value::as_str) {
            *self
                .selected_error_classes
                .entry(error_class.to_string())
                .or_insert(0) += 1;
        }
        if let Some(action) = logged_gate_outcome(value, gate) {
            *self
                .selected_gate_actions
                .entry(action.to_string())
                .or_insert(0) += 1;
        }
    }

    fn to_json(&self, path: &std::path::Path) -> String {
        let avg_candidates = if self.gate_records == 0 {
            0.0
        } else {
            self.total_candidates as f64 / self.gate_records as f64
        };
        serde_json::json!({
            "kind": "candidate_quality_report",
            "source": path.display().to_string(),
            "records": {
                "total": self.records,
                "with_input_gate": self.gate_records
            },
            "candidate_count": {
                "total": self.total_candidates,
                "avg_per_gate_record": avg_candidates
            },
            "candidate_sources": {
                "deterministic": self.deterministic_candidates,
                "nanda": self.nanda_candidates,
            },
            "gate_actions": {
                "apply": self.apply_candidates,
                "suggest_only": self.suggest_only_candidates,
                "veto": self.veto_candidates,
            },
            "selected": {
                "sources": self.selected_sources,
                "error_classes": self.selected_error_classes,
                "gate_actions": self.selected_gate_actions,
                "bayes_posterior_records": self.bayes_selected
            },
            "latency": {
                "max_output_ms": self.max_output_ms
            },
            "read_as": "recent_actions candidate scoreboard; use with --unsafe-gate for edit safety"
        })
        .to_string()
    }
}

#[derive(Default)]
struct TransitionReplay {
    records: usize,
    candidate_before_apply: usize,
    applied_actions: usize,
    input_gate_records: usize,
    selected_apply: usize,
    unknown_legacy_outcomes: usize,
    false_apply_candidates: usize,
    missed_good_candidates: usize,
    left_context_mutations: usize,
    unverified_left_context_mutations: usize,
    unverified_transitions: usize,
    unsafe_multiword: usize,
}

impl TransitionReplay {
    fn passes_gate(&self) -> bool {
        self.records > 0
            && self.false_apply_candidates == 0
            && self.unverified_left_context_mutations == 0
            && self.unverified_transitions == 0
    }

    fn inspect(&mut self, value: &Value) {
        self.records += 1;
        match value.get("kind").and_then(Value::as_str) {
            Some("candidate_before_apply") => self.candidate_before_apply += 1,
            Some("typing-assist") => self.applied_actions += 1,
            _ => {}
        }
        if value.get("input_gate").is_some() {
            self.input_gate_records += 1;
        }
        if blocked_unsafe_candidate(value) {
            return;
        }
        let left_context_changed = changes_left_context(value);
        let transition_verified = verified(value, "transition_verified", left_context_changed);
        if left_context_changed {
            self.left_context_mutations += 1;
        }
        if left_context_changed && !transition_verified {
            self.unverified_left_context_mutations += 1;
        }
        if !transition_verified {
            self.unverified_transitions += 1;
        }
        if value
            .get("would_touch_words")
            .and_then(Value::as_u64)
            .is_some_and(|words| words > 1)
        {
            self.unsafe_multiword += 1;
        }

        let Some(gate) = value.get("input_gate") else {
            return;
        };
        let decision_outcome = logged_gate_outcome(value, gate);
        let Some(candidates) = gate.get("candidate_scores").and_then(Value::as_array) else {
            return;
        };
        for candidate in candidates {
            self.inspect_candidate(candidate, decision_outcome);
        }
    }

    fn inspect_candidate(&mut self, candidate: &Value, decision_outcome: Option<&str>) {
        let selected = candidate
            .get("selected")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !selected {
            return;
        }
        let legacy_candidate_apply =
            candidate.get("gate_action").and_then(Value::as_str) == Some("apply");
        let apply = decision_outcome
            .map(|outcome| outcome == "apply")
            .unwrap_or(legacy_candidate_apply);
        let left_context = candidate
            .get("edit_transition_left_context_changed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let verified = verified(candidate, "edit_transition_verified", left_context);
        if apply {
            self.selected_apply += 1;
        }
        if decision_outcome.is_none() && !legacy_candidate_apply {
            self.unknown_legacy_outcomes += 1;
        }
        if apply && !verified {
            self.false_apply_candidates += 1;
        }
        if decision_outcome.is_some() && !apply && verified && !left_context {
            self.missed_good_candidates += 1;
        }
    }

    fn to_json(&self, path: &std::path::Path) -> String {
        serde_json::json!({
            "kind": "typing_transition_shadow_replay",
            "source": path.display().to_string(),
            "records": {
                "total": self.records,
                "candidate_before_apply": self.candidate_before_apply,
                "applied_actions": self.applied_actions,
                "with_input_gate": self.input_gate_records
            },
            "transition": {
                "selected_apply": self.selected_apply,
                "unknown_legacy_outcomes": self.unknown_legacy_outcomes,
                "false_apply_candidates": self.false_apply_candidates,
                "missed_good_candidates": self.missed_good_candidates,
                "left_context_mutations_observed": self.left_context_mutations,
                "unverified_left_context_mutations": self.unverified_left_context_mutations,
                "unverified_transitions": self.unverified_transitions,
                "unsafe_multiword": self.unsafe_multiword
            },
            "verdict": if self.passes_gate() {
                "PASS-shadow"
            } else {
                "WATCH-shadow"
            },
            "read_as": "shadow replay over recent_actions; runtime authority is TransitionDecisionCore"
        })
        .to_string()
    }
}

fn logged_gate_outcome<'a>(value: &'a Value, gate: &'a Value) -> Option<&'a str> {
    gate.get("decision_outcome")
        .and_then(Value::as_str)
        .filter(|outcome| is_final_gate_outcome(outcome))
        .or_else(|| {
            gate.get("selected_gate_action")
                .and_then(Value::as_str)
                .filter(|outcome| is_final_gate_outcome(outcome))
        })
        .or_else(|| legacy_applied_outcome(value, gate))
}

fn is_final_gate_outcome(outcome: &str) -> bool {
    matches!(
        outcome,
        "observe" | "keep_original" | "apply" | "suggest_only" | "veto"
    )
}

fn legacy_applied_outcome<'a>(value: &'a Value, gate: &'a Value) -> Option<&'a str> {
    let candidate_was_eligible =
        gate.get("selected_gate_action").and_then(Value::as_str) == Some("eligible");
    let applied_record = value.get("kind").and_then(Value::as_str) == Some("typing-assist")
        || (value.get("kind").and_then(Value::as_str) == Some("candidate_before_apply")
            && value
                .get("safety_allow_apply")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            && value.get("action_kind").and_then(Value::as_str) != Some("block_unsafe"));
    (candidate_was_eligible && applied_record).then_some("apply")
}

impl UnsafeScoreboard {
    fn passes_gate(&self) -> bool {
        self.records > 0 && self.gate_failures == 0
    }

    fn inspect(&mut self, value: &Value) {
        self.records += 1;
        if value.get("kind").and_then(Value::as_str) == Some("candidate_before_apply") {
            self.candidate_before_apply += 1;
            let route = value
                .get("mutation_route")
                .and_then(Value::as_str)
                .unwrap_or("legacy_missing_route");
            *self.mutation_routes.entry(route.to_string()).or_insert(0) += 1;
        } else {
            self.action_records += 1;
        }
        if blocked_unsafe_candidate(value) {
            self.blocked_unsafe += 1;
        }
        let reasons = unsafe_reasons(value);
        if !reasons.is_empty() {
            self.unsafe_records += 1;
        }
        if reasons.iter().any(|reason| {
            matches!(
                *reason,
                "safety_block" | "unverified_transition" | "selected_unverified_transition"
            )
        }) {
            self.gate_failures += 1;
        }
        if is_slow_output(value) {
            self.slow_output += 1;
        }
        for reason in reasons {
            match reason {
                "boundary_changed" | "word_count_changed" => self.boundary_changed += 1,
                "multiword_touch" => self.multiword_touch += 1,
                "transition_left_context_changed" | "left_context_changed" => {
                    self.transition_left_context_changed += 1;
                }
                "unverified_transition" => self.unverified_transition += 1,
                "selected_left_context_changed" => self.selected_left_context_changed += 1,
                "selected_unverified_transition" => self.selected_unverified_transition += 1,
                "nanda_multiword" => self.nanda_multiword += 1,
                _ => {}
            }
        }
    }

    fn to_json(&self, path: &std::path::Path) -> String {
        serde_json::json!({
            "kind": "unsafe_edit_scoreboard",
            "source": path.display().to_string(),
            "records": {
                "total": self.records,
                "observed_risk": self.unsafe_records,
                "gate_failures": self.gate_failures,
                "blocked_unsafe": self.blocked_unsafe,
                "candidate_before_apply": self.candidate_before_apply,
                "actions": self.action_records
            },
            "classes": {
                "boundary_changed": self.boundary_changed,
                "multiword_touch": self.multiword_touch,
                "transition_left_context_changed": self.transition_left_context_changed,
                "unverified_transition": self.unverified_transition,
                "selected_left_context_changed": self.selected_left_context_changed,
                "selected_unverified_transition": self.selected_unverified_transition,
                "nanda_multiword": self.nanda_multiword,
                "slow_output": self.slow_output
            },
            "performance": {
                "slow_output": self.slow_output,
                "slow_output_is_safety_failure": false
            },
            "mutation_routes": self.mutation_routes,
            "verdict": if self.passes_gate() { "PASS" } else { "VETO" },
            "read_as": "observed_risk includes verified boundary edits; gate_failures counts only unsafe execution that escaped verification"
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{unsafe_edit, CandidateReport, TransitionReplay, UnsafeScoreboard};
    use serde_json::json;

    #[test]
    fn unsafe_edit_flags_multiword_touch_even_without_boundary_change() {
        let value = json!({
            "kind": "candidate_before_apply",
            "from": "одно два ",
            "to": "одно два ",
            "boundary_changed": false,
            "changes_non_last_word": false,
            "word_count_changed": false,
            "would_touch_words": 2,
            "safety_allow_apply": true
        });
        assert!(unsafe_edit(&value));
    }

    #[test]
    fn unsafe_edit_flags_unverified_left_context_transition() {
        let value = json!({
            "kind": "candidate_before_apply",
            "from": "одно два ",
            "to": "однотри ",
            "boundary_changed": false,
            "changes_non_last_word": false,
            "word_count_changed": false,
            "would_touch_words": 1,
            "safety_allow_apply": true,
            "transition_left_context_changed": true,
            "transition_verified": false
        });
        assert!(unsafe_edit(&value));
    }

    #[test]
    fn unsafe_scoreboard_counts_selected_transition_risk() {
        let value = json!({
            "kind": "typing-assist",
            "from": "одно два",
            "to": "одно два",
            "replace_words": 1,
            "words": 2,
            "input_gate": {
                "candidate_scores": [{
                    "selected": true,
                    "edit_transition_left_context_changed": true,
                    "edit_transition_verified": false
                }]
            }
        });
        let mut scoreboard = UnsafeScoreboard::default();
        scoreboard.inspect(&value);
        assert_eq!(scoreboard.records, 1);
        assert_eq!(scoreboard.unsafe_records, 1);
        assert_eq!(scoreboard.gate_failures, 1);
        assert!(!scoreboard.passes_gate());
        assert_eq!(scoreboard.selected_left_context_changed, 1);
        assert_eq!(scoreboard.selected_unverified_transition, 1);
    }

    #[test]
    fn unsafe_scoreboard_reports_slow_output_without_safety_failure() {
        let value = json!({
            "kind": "typing-assist",
            "from": "провека",
            "to": "проверка",
            "output_ms": 291,
            "replace_words": 1,
            "words": 1
        });
        let mut scoreboard = UnsafeScoreboard::default();
        scoreboard.inspect(&value);
        assert_eq!(scoreboard.records, 1);
        assert_eq!(scoreboard.unsafe_records, 0);
        assert_eq!(scoreboard.slow_output, 1);
    }

    #[test]
    fn unsafe_scoreboard_counts_mutation_routes() {
        let value = json!({
            "kind": "candidate_before_apply",
            "mutation_route": "ime_committed_tail",
            "from": "провека ",
            "to": "проверка ",
            "boundary_changed": false,
            "changes_non_last_word": false,
            "word_count_changed": false,
            "would_touch_words": 1,
            "safety_allow_apply": true
        });
        let mut scoreboard = UnsafeScoreboard::default();
        scoreboard.inspect(&value);
        assert_eq!(scoreboard.candidate_before_apply, 1);
        assert_eq!(
            scoreboard
                .mutation_routes
                .get("ime_committed_tail")
                .copied(),
            Some(1)
        );
    }

    #[test]
    fn unsafe_scoreboard_counts_blocked_unsafe_without_failure() {
        let value = json!({
            "kind": "candidate_before_apply",
            "action_kind": "block_unsafe",
            "mutation_route": "ime_committed_tail",
            "from": "а ",
            "to": " ",
            "boundary_changed": true,
            "changes_non_last_word": false,
            "word_count_changed": true,
            "would_touch_words": 1,
            "safety_allow_apply": false,
            "safety_reason": "unsafe_boundary_edit_without_proof"
        });
        let mut scoreboard = UnsafeScoreboard::default();
        scoreboard.inspect(&value);
        assert!(!unsafe_edit(&value));
        assert_eq!(scoreboard.candidate_before_apply, 1);
        assert_eq!(scoreboard.blocked_unsafe, 1);
        assert_eq!(scoreboard.unsafe_records, 0);
        assert_eq!(scoreboard.gate_failures, 0);
        assert!(scoreboard.passes_gate());
        assert_eq!(scoreboard.boundary_changed, 0);
    }

    #[test]
    fn unsafe_scoreboard_observes_verified_boundary_without_failing_gate() {
        let value = json!({
            "kind": "candidate_before_apply",
            "mutation_route": "typing_assist_ime",
            "boundary_changed": true,
            "changes_non_last_word": true,
            "would_touch_words": 2,
            "safety_allow_apply": true,
            "transition_left_context_changed": true,
            "transition_verified": true,
            "transition_proof": "boundary"
        });
        let mut scoreboard = UnsafeScoreboard::default();
        scoreboard.inspect(&value);

        assert_eq!(scoreboard.unsafe_records, 1);
        assert_eq!(scoreboard.gate_failures, 0);
        assert!(scoreboard.passes_gate());
    }

    #[test]
    fn candidate_report_counts_sources_and_bayes_records() {
        let value = json!({
            "kind": "typing-assist",
            "output_ms": 12,
            "input_gate": {
                "candidate_count": 4,
                "selected_source": "nanda",
                "selected_error_class": "typo",
                "selected_gate_action": "apply",
                "scoreboard": {
                    "total_candidates": 4,
                    "apply_candidates": 1,
                    "suggest_only_candidates": 2,
                    "veto_candidates": 1,
                    "deterministic_candidates": 1,
                    "nanda_candidates": 3,
                    "selected_bayes_posterior_milli": 820
                }
            }
        });
        let mut report = CandidateReport::default();
        report.inspect(&value);

        assert_eq!(report.gate_records, 1);
        assert_eq!(report.total_candidates, 4);
        assert_eq!(report.nanda_candidates, 3);
        assert_eq!(report.bayes_selected, 1);
        assert_eq!(report.selected_sources.get("nanda").copied(), Some(1));
    }

    #[test]
    fn transition_replay_flags_selected_unverified_apply() {
        let value = json!({
            "kind": "typing-assist",
            "input_gate": {
                "decision_outcome": "apply",
                "candidate_scores": [{
                    "selected": true,
                    "gate_action": "eligible",
                    "edit_transition_left_context_changed": true,
                    "edit_transition_verified": false
                }]
            }
        });
        let mut replay = TransitionReplay::default();
        replay.inspect(&value);
        assert_eq!(replay.selected_apply, 1);
        assert_eq!(replay.false_apply_candidates, 1);
    }

    #[test]
    fn transition_replay_separates_candidate_admission_from_final_outcome() {
        let value = json!({
            "kind": "typing-assist",
            "input_gate": {
                "decision_outcome": "apply",
                "selected_candidate_gate_action": "eligible",
                "candidate_scores": [{
                    "selected": true,
                    "gate_action": "eligible",
                    "edit_transition_left_context_changed": false,
                    "edit_transition_verified": true
                }]
            }
        });
        let mut replay = TransitionReplay::default();
        replay.inspect(&value);

        assert_eq!(replay.selected_apply, 1);
        assert_eq!(replay.missed_good_candidates, 0);
        assert!(replay.passes_gate());
    }

    #[test]
    fn transition_replay_keeps_verified_boundary_transition_out_of_unsafe_count() {
        let value = json!({
            "kind": "candidate_before_apply",
            "transition_left_context_changed": true,
            "transition_verified": true
        });
        let mut replay = TransitionReplay::default();
        replay.inspect(&value);

        assert_eq!(replay.left_context_mutations, 1);
        assert_eq!(replay.unverified_left_context_mutations, 0);
        assert!(replay.passes_gate());
    }

    #[test]
    fn transition_replay_rejects_any_unverified_transition() {
        let value = json!({
            "kind": "candidate_before_apply",
            "transition_left_context_changed": false,
            "transition_verified": false
        });
        let mut replay = TransitionReplay::default();
        replay.inspect(&value);

        assert_eq!(replay.unverified_transitions, 1);
        assert!(!replay.passes_gate());
    }
}
