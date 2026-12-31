use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
// Git checkouts do not preserve the snapshot's read/write permission bits.
// Keep executable and special-mode protections in addition to exact byte pins.
const PROTECTED_MODE_BITS: u32 = 0o7111;

fn read(relative: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(relative)).expect("runtime source")
}

fn section<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    source
        .split_once(start)
        .unwrap_or_else(|| panic!("missing section start {start:?}"))
        .1
        .split_once(end)
        .unwrap_or_else(|| panic!("missing section end {end:?}"))
        .0
}

fn without_whitespace(source: &str) -> String {
    source.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn sha256(path: &Path) -> String {
    let bytes = std::fs::read(path).expect("protected artifact bytes");
    sha256_bytes(&bytes)
}

fn sha256_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

// Only the voice ADR grants new insertion authority. This link proves the exact
// transition from the split-undo sources and never accepts either file twice.
fn assert_voice_successors(split: &str, updated: &serde_json::Value) {
    const PINS: &str = "docs/architecture/decisions/2026-12-31-voice-edit-contracts.json";
    const VOICE: &str = "docs/architecture/decisions/2026-12-30-direct-voice-input.json";
    let root = Path::new(ROOT);
    assert_eq!(
        sha256(&root.join(PINS)),
        "88a3031411150830ebf7cf57fb7af6d77de498c01e7276bf625c4ee761e0cf53"
    );
    let pins: serde_json::Value = serde_json::from_str(&read(PINS)).unwrap();
    assert_eq!(pins["schema"], "lay.architecture-decision.v1");
    assert_eq!(pins["base"], "fe8fbf0a2139aa272319d9840ecd7204760ba7f7");
    assert_eq!(pins["runtime_authority_changed"], false);
    assert_eq!(pins["delivery_routes_changed"], false);
    assert_eq!(pins["predecessor_record"], split);
    assert_eq!(pins["predecessor_sha256"], sha256(&root.join(split)));
    assert_eq!(pins["implementation_record"], VOICE);
    assert_eq!(pins["implementation_sha256"], sha256(&root.join(VOICE)));
    let voice: serde_json::Value = serde_json::from_str(&read(VOICE)).unwrap();
    assert_eq!(voice["schema"], "lay.architecture-decision.v1");
    assert_eq!(voice["runtime_authority_changed"], true);
    let links = pins["protected_successors"].as_object().unwrap();
    assert_eq!(links.len(), 2);
    for key in ["text-edit-gate", "text-edit-action"] {
        let from = &links[key]["predecessor"];
        let to = &links[key]["successor"];
        assert_eq!(*from, updated["protected_successors"][key]["successor"]);
        assert_eq!(to["path"], from["path"]);
        assert_eq!(to["mode"], from["mode"]);
        assert_ne!(to["sha256"], from["sha256"]);
        assert!(voice["protected_paths"]
            .as_array()
            .unwrap()
            .contains(&to["path"]));
        let path = root.join(to["path"].as_str().expect("protected voice edit path"));
        assert_eq!(to["sha256"], sha256(&path));
        let mode = u32::from_str_radix(to["mode"].as_str().unwrap(), 8).unwrap();
        assert_eq!(
            path.metadata().unwrap().permissions().mode() & PROTECTED_MODE_BITS,
            mode & PROTECTED_MODE_BITS
        );
    }
}

fn assert_manual_selection_successor(
    artifact: &str,
    predecessor_record: &str,
    path: &str,
    predecessor_sha: &str,
    predecessor_mode: &str,
) {
    const DECISION: &str =
        "docs/architecture/decisions/2026-11-22-manual-editable-selection-contracts.json";
    let root = Path::new(ROOT);
    assert_eq!(
        sha256(&root.join(DECISION)),
        "cb673105ee8de7e3a1c7ad7f2ddcb1f2a065ea339df2577b8ecb77e790f65c43"
    );
    let decision: serde_json::Value =
        serde_json::from_str(&read(DECISION)).expect("manual selection successor decision");
    assert_eq!(decision["schema"], "lay.architecture-decision.v1");
    assert_eq!(decision["runtime_authority_changed"], false);
    assert_eq!(decision["delivery_routes_changed"], false);
    let binding = &decision["protected_successors"][artifact];
    let predecessor = &binding["predecessor"];
    assert_eq!(predecessor["record"], predecessor_record);
    assert_eq!(
        predecessor["record_sha256"],
        sha256(&root.join(predecessor_record))
    );
    assert_eq!(predecessor["path"], path);
    assert_eq!(predecessor["sha256"], predecessor_sha);
    assert_eq!(predecessor["mode"], predecessor_mode);
    let successor = &binding["successor"];
    assert_eq!(successor["path"], predecessor["path"]);
    assert_eq!(successor["mode"], predecessor["mode"]);
    let live_path = root.join(path);
    if artifact == "text-edit-gate" {
        const SPLIT: &str =
            "docs/architecture/decisions/2026-12-28-split-inverse-journal-contracts.json";
        assert_eq!(
            sha256(&root.join(SPLIT)),
            "9d17e7a1d1eddc3352f584248fc9a1d00b6b82d08c062997d426bb0148b86b92"
        );
        let updated: serde_json::Value =
            serde_json::from_str(&read(SPLIT)).expect("recorded split inverse successor");
        assert_eq!(updated["schema"], "lay.architecture-decision.v1");
        assert_eq!(updated["runtime_authority_changed"], false);
        assert_eq!(updated["delivery_routes_changed"], false);
        let gate = &updated["protected_successors"][artifact];
        let prior = &gate["predecessor"];
        assert_eq!(prior["record"], DECISION);
        assert_eq!(prior["record_sha256"], sha256(&root.join(DECISION)));
        for key in ["path", "mode", "sha256"] {
            assert_eq!(prior[key], successor[key]);
        }
        let action = &updated["protected_successors"]["text-edit-action"];
        assert_eq!(action["predecessor"]["commit"], updated["base"]);
        assert_eq!(action["predecessor"]["path"], "src/text_edit/action.rs");
        assert_eq!(action["predecessor"]["mode"], "0664");
        assert_eq!(
            action["predecessor"]["sha256"],
            "e1376f2199d9d71df02f89b7ec8acbd300dc460550835ac682106738677442cc"
        );
        for item in [gate, action] {
            let from = &item["predecessor"];
            let to = &item["successor"];
            assert_eq!(to["path"], from["path"]);
            assert_eq!(to["mode"], from["mode"]);
        }
        assert_voice_successors(SPLIT, &updated);
    } else {
        assert_eq!(artifact, "text-edit-safety");
        assert_eq!(successor["sha256"], sha256(&live_path));
    }
    assert_eq!(
        live_path.metadata().unwrap().permissions().mode() & PROTECTED_MODE_BITS,
        u32::from_str_radix(predecessor_mode, 8).expect("protected successor mode")
            & PROTECTED_MODE_BITS
    );
}

#[test]
fn td113_live_adapters_share_the_hybrid_mode_mapper() {
    let core = read("src/correction_core.rs");
    let mapper = section(
        &core,
        "pub const fn live_correction_mode",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
    );
    let mapper = without_whitespace(mapper);
    assert!(mapper.contains(
        "ifnanda_autocorrect{CorrectionMode::DeterministicAndNanda}else{CorrectionMode::DeterministicOnly}"
    ));

    let sources = read("src/correction_core/candidate_sources.rs");
    let source_mode = section(&sources, "impl L2CandidateSource", "fn push_candidates");
    let source_mode = without_whitespace(source_mode);
    assert!(source_mode
        .contains("constDETERMINISTIC_AND_NANDA:[Self;2]=[Self::Deterministic,Self::Nanda]"));
    assert!(source_mode
        .contains("CorrectionMode::DeterministicAndNanda=>&Self::DETERMINISTIC_AND_NANDA"));

    let ime = read("src/ime_correction.rs");
    let ime_mapping = section(&ime, "fn correction_mode(self", "#[cfg(test)]");
    assert!(ime_mapping.contains("crate::correction_core::live_correction_mode"));
    assert!(!ime_mapping.contains("CorrectionMode::NandaOnly"));

    let cache = read("src/nanda_wave/l2_field/cache.rs");
    assert!(!cache.contains("L11SeedKey"));
    assert!(!cache.contains("l11_seed_ready"));
    assert!(!cache.contains("get_or_query_l11_seeds"));

    let bridge = read("src/nanda_wave/l2_field/bridge.rs");
    let l11_readout = section(
        &bridge,
        "fn live_l11_contour_results",
        "fn merge_contour_seeds",
    );
    assert!(l11_readout.contains("request_l11_seed_surfaces"));
    assert!(!l11_readout.contains("get_or_query_l11_seeds"));

    let daemon = read("src/bin/lay_daemon/typing_assist_runtime/decoder/gate.rs");
    let daemon_mapping = section(
        &daemon,
        "fn decode_input_gate_tail",
        "fn build_input_gate_decoded_tail",
    );
    assert!(daemon_mapping.contains("lay::correction_core::live_correction_mode"));
    assert!(!daemon_mapping.contains("NandaOnly"));

    let cli = read("src/main.rs");
    let live_cli = section(&cli, "fn print_correction_core_explanation", "fn convert");
    assert!(live_cli.contains("correction_core::live_correction_mode"));
    assert!(!live_cli.contains("NandaOnly"));

    let diagnostic_cli = section(
        &cli,
        "fn print_nanda_explanation",
        "fn print_correction_core_explanation",
    );
    assert!(diagnostic_cli.contains("correction_core::CorrectionMode::NandaOnly"));
    assert!(!diagnostic_cli.contains("live_correction_mode"));
}

#[test]
fn td113_runtime_authority_contains_no_fixture_or_source_id_shortcut() {
    let mut runtime_sections = vec![
        read("src/correction_core.rs"),
        read("src/correction_core/candidate_sources.rs"),
        read("src/main.rs"),
        read("src/nanda_wave/l2_field/bridge.rs"),
        read("src/typing_transition/decision/admission.rs"),
        read("src/typing_transition/proposal_admission.rs"),
        read("src/typing_transition/proposal_admission/structural_guards.rs"),
        read("src/typing_transition/proposal_admission/surface_support.rs"),
        read("src/bin/lay_daemon/typing_assist_runtime/decoder/gate.rs"),
    ];
    let ime = read("src/ime_correction.rs");
    runtime_sections.push(
        ime.split_once("#[cfg(test)]\nmod tests")
            .expect("IME runtime/test boundary")
            .0
            .to_string(),
    );

    for forbidden in [
        "плозо",
        "обьяснить",
        "объяснить",
        "верменно",
        "текст е",
        "т ыпочитай",
        "протколах",
        "пр отколах",
        "split_word_pair",
        "moved_prefix_pair",
        "TD113_ALLOW_UNVERIFIED_BOUNDARY",
        "TD113_BOUNDARY_RANK_BONUS",
        "TD113_IGNORE_EXACT_NEGATIVE",
    ] {
        assert!(
            runtime_sections
                .iter()
                .all(|source| !source.contains(forbidden)),
            "runtime authority contains forbidden TD-113 shortcut {forbidden:?}"
        );
    }

    let core = read("src/correction_core.rs");
    let resolver = section(
        &core,
        "fn resolve_text_correction_observed_internal",
        "pub fn correction_gate_stats_json",
    );
    assert_eq!(
        resolver.matches("L2CandidateLattice::with_options").count(),
        1
    );
    assert_eq!(
        resolver
            .matches("into_observed_resolution_with_peak_context")
            .count(),
        1
    );
    assert!(!resolver.contains("resolve_text_correction("));
}

/// TD-292 substitutes one lexical predicate for boundary shifts only. Check
/// the actual successor and the complete original byte stream independently.
fn verifier_predecessor_sha(
    path: &Path,
    baseline: &serde_json::Value,
    manifest_path: &Path,
) -> String {
    const DECISION: &str =
        "docs/architecture/decisions/2026-12-21-td113-boundary-verifier-successor.json";
    let root = Path::new(ROOT);
    assert_eq!(
        sha256(&root.join(DECISION)),
        "6015c8766f70fcf0bf76e08fda827feb88fc04d9b1525121cd0a9e52396b2736"
    );
    let record: serde_json::Value =
        serde_json::from_str(&read(DECISION)).expect("verifier successor record");
    let source = &record["source_decision"];
    assert_eq!(record["runtime_authority_changed"], false);
    assert_eq!(
        source["sha256"],
        sha256(&root.join(source["path"].as_str().expect("source decision")))
    );
    let old = &record["predecessor"];
    let new = &record["successor"];
    assert_eq!(root.join(old["record"].as_str().unwrap()), manifest_path);
    assert_eq!(old["record_sha256"], sha256(manifest_path));
    assert_eq!(old["baseline_id"], baseline["id"]);
    assert_eq!(old["sha256"], baseline["expect"]["sha256"]);
    assert_eq!(old["mode"], baseline["expect"]["mode"]);
    assert_eq!(new["mode"], old["mode"]);
    assert_eq!(new["path"], old["path"]);
    assert_eq!(root.join(new["path"].as_str().unwrap()), path);

    let current = std::fs::read_to_string(path).expect("current verifier");
    assert_eq!(new["sha256"], sha256_bytes(current.as_bytes()));
    let call = new["call"].as_str().expect("boundary predicate");
    assert_eq!(current.matches(call).count(), 1);
    let original = current.replacen(call, old["call"].as_str().expect("original predicate"), 1);
    sha256_bytes(original.as_bytes())
}

#[test]
fn td113_unsuperseded_protected_artifacts_match_the_v4_preflight_baseline() {
    let manifest_path =
        Path::new(ROOT).join("tech_debt/evidence/td113-implementation-preflight-v4.json");
    let manifest_dir = manifest_path.parent().expect("manifest directory");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("V4 preflight manifest"))
            .expect("valid V4 preflight manifest");
    let baseline_checks = manifest["baseline_checks"]
        .as_array()
        .expect("baseline_checks array");

    let mut verified_transition = false;
    for protected in manifest["preserved_artifacts"]
        .as_array()
        .expect("preserved_artifacts array")
    {
        assert_eq!(protected["policy"].as_str(), Some("byte_identical"));
        let baseline_id = protected["baseline_check_id"]
            .as_str()
            .expect("baseline check id");
        let baseline = baseline_checks
            .iter()
            .find(|check| check["id"].as_str() == Some(baseline_id))
            .unwrap_or_else(|| panic!("baseline check {baseline_id:?}"));

        if baseline_id == "exact-authority" {
            const DECISION: &str =
                "docs/architecture/decisions/2026-10-27-short-function-layout.json";
            let decision_path = Path::new(ROOT).join(DECISION);
            assert_eq!(
                sha256(&decision_path),
                "a34c3ff96c0d09b3d315e55b6e1a07ca02b67c15ad574a001b98b9e6dd093f48"
            );
            let decision: serde_json::Value =
                serde_json::from_str(&read(DECISION)).expect("short function layout decision");
            assert_eq!(decision["schema"], "lay.architecture-decision.v1");
            assert_eq!(decision["runtime_authority_changed"], false);
            assert_eq!(
                decision["source_review"]["verdict"],
                "PASS_ROOT_STATIC_AND_FOCUSED"
            );
            assert_eq!(decision["source_review"]["focused_groups_pass"], 7);
            let predecessor = &decision["predecessor"];
            assert_eq!(
                predecessor["manifest"],
                "tech_debt/evidence/td113-implementation-preflight-v4.json"
            );
            assert_eq!(
                predecessor["manifest_sha256"].as_str(),
                Some(sha256(&manifest_path).as_str())
            );
            assert_eq!(predecessor["baseline_id"], baseline_id);
            assert_eq!(baseline["path"], "../../src/exact_layout_authority.rs");
            assert_eq!(predecessor["path"], "src/exact_layout_authority.rs");
            assert_eq!(predecessor["sha256"], baseline["expect"]["sha256"]);
            assert_eq!(predecessor["mode"], baseline["expect"]["mode"]);
            let successor = &decision["successor"];
            assert_eq!(successor["path"], predecessor["path"]);
            // Preserve the October receipt, including its exact source and
            // mode. Only the pinned reviewed successor may replace those bytes.
            const PAIR_DECISION: &str =
                "docs/architecture/decisions/2026-12-16-technical-pair-exact-authority-successor.json";
            assert_eq!(
                sha256(&Path::new(ROOT).join(PAIR_DECISION)),
                "6c962951b0aadca65f557f6a9db52df7d3400f6c36c58d65f4dc642e67c20f9c"
            );
            let pair: serde_json::Value = serde_json::from_str(&read(PAIR_DECISION)).unwrap();
            assert_eq!(pair["schema"], "lay.architecture-decision.v1");
            assert_eq!(pair["runtime_authority_changed"], true);
            assert_eq!(pair["predecessor"]["decision"], DECISION);
            assert_eq!(
                pair["predecessor"]["decision_sha256"],
                sha256(&decision_path)
            );
            for key in ["path", "mode", "sha256"] {
                assert_eq!(pair["predecessor"][key], successor[key]);
            }
            assert_eq!(pair["successor"]["path"], successor["path"]);
            assert_eq!(pair["successor"]["mode"], successor["mode"]);
            assert_eq!(pair["source_review"]["verdict"], "PASS_STATIC_AND_FOCUSED");
            for (file, expected) in pair["inputs"].as_object().unwrap() {
                assert_eq!(
                    sha256(&Path::new(ROOT).join(file)),
                    expected.as_str().unwrap(),
                    "{file}"
                );
            }
            // Keep the original short-pair decision and all four input pins immutable.
            const LINT_DECISION: &str =
                "docs/architecture/decisions/2026-12-17-release-173-lint-equivalence.json";
            assert_eq!(
                sha256(&Path::new(ROOT).join(LINT_DECISION)),
                "79fc7e41a798662c72e258c772712d6cc07442ccfbe08feaf01d1cd6a78eab67"
            );
            let lint: serde_json::Value = serde_json::from_str(&read(LINT_DECISION)).unwrap();
            assert_eq!(lint["schema"], "lay.architecture-decision.v1");
            assert_eq!(lint["runtime_authority_changed"], false);
            assert_eq!(lint["predecessor"]["decision"], PAIR_DECISION);
            assert_eq!(
                lint["predecessor"]["decision_sha256"],
                sha256(&Path::new(ROOT).join(PAIR_DECISION))
            );
            for key in ["path", "mode", "sha256"] {
                assert_eq!(lint["predecessor"][key], pair["successor"][key]);
            }
            assert_eq!(lint["successor"]["path"], successor["path"]);
            assert_eq!(lint["successor"]["mode"], successor["mode"]);
            let successor_path = Path::new(ROOT).join("src/exact_layout_authority.rs");
            assert_eq!(
                lint["successor"]["sha256"].as_str(),
                Some(sha256(&successor_path).as_str())
            );
            let mode = |value: &serde_json::Value| {
                u32::from_str_radix(value.as_str().expect("protected mode"), 8)
                    .expect("octal protected mode")
                    & PROTECTED_MODE_BITS
            };
            assert_eq!(mode(&successor["mode"]), mode(&predecessor["mode"]));
            assert_eq!(
                successor_path.metadata().unwrap().permissions().mode() & PROTECTED_MODE_BITS,
                mode(&successor["mode"])
            );
            continue;
        }

        if baseline_id == "text-edit-safety" {
            assert_eq!(baseline["path"], "../../src/text_edit/safety.rs");
            assert_manual_selection_successor(
                baseline_id,
                "tech_debt/evidence/td113-implementation-preflight-v4.json",
                "src/text_edit/safety.rs",
                baseline["expect"]["sha256"].as_str().unwrap(),
                baseline["expect"]["mode"].as_str().unwrap(),
            );
            continue;
        }

        if baseline_id == "text-edit-gate" {
            const DECISION: &str =
                "docs/architecture/decisions/2026-10-07-space-boundary-authority-scope.json";
            let decision_path = Path::new(ROOT).join(DECISION);
            assert_eq!(
                sha256(&decision_path),
                "1121e41ad3fded93cb865e0ba74babfa770d16c9374cdb06af3bb04510af6064"
            );
            let decision: serde_json::Value =
                serde_json::from_str(&read(DECISION)).expect("boundary scope decision");
            assert_eq!(decision["schema"], "lay.architecture-decision.v1");
            assert_eq!(decision["runtime_authority_changed"], false);
            assert_eq!(decision["source_review"]["verdict"], "PASS");
            assert_eq!(
                decision["source_review"]["reviewer"],
                "/root/boundary_scope_review"
            );
            let predecessor = &decision["predecessor"];
            assert_eq!(
                predecessor["manifest"],
                "tech_debt/evidence/td113-implementation-preflight-v4.json"
            );
            assert_eq!(
                predecessor["manifest_sha256"].as_str(),
                Some(sha256(&manifest_path).as_str())
            );
            assert_eq!(predecessor["baseline_id"].as_str(), Some(baseline_id));
            assert_eq!(baseline["path"], "../../src/text_edit/gate.rs");
            assert_eq!(predecessor["path"], "src/text_edit/gate.rs");
            assert_eq!(predecessor["sha256"], baseline["expect"]["sha256"]);
            assert_eq!(predecessor["mode"], baseline["expect"]["mode"]);
            let successor = &decision["successor"];
            assert_eq!(successor["path"], predecessor["path"]);
            assert_eq!(successor["mode"], predecessor["mode"]);
            const CLIENT_COMMIT_DECISION: &str =
                "docs/architecture/decisions/2026-10-08-space-boundary-client-commit-order.json";
            assert_eq!(
                sha256(&Path::new(ROOT).join(CLIENT_COMMIT_DECISION)),
                "374db00b4128dd3cbc74875aab6cc2e866965dd86a2ae84cd3042d66facfbd43"
            );
            let client_commit: serde_json::Value =
                serde_json::from_str(&read(CLIENT_COMMIT_DECISION))
                    .expect("client commit successor decision");
            assert_eq!(client_commit["schema"], "lay.architecture-decision.v1");
            assert_eq!(client_commit["runtime_authority_changed"], false);
            let binding = &client_commit["protected_artifact_successor"];
            assert_eq!(binding["predecessor"]["decision"], DECISION);
            assert_eq!(
                binding["predecessor"]["decision_sha256"].as_str(),
                Some(sha256(&decision_path).as_str())
            );
            for field in ["path", "sha256", "mode"] {
                assert_eq!(binding["predecessor"][field], successor[field]);
            }
            assert_eq!(binding["source_review"]["reviewer"], "/root");
            assert_eq!(binding["source_review"]["independent_agent"], false);
            assert_eq!(
                binding["source_review"]["verdict"],
                "PASS_ROOT_STATIC_PREFLIGHT"
            );
            let client_successor = &binding["successor"];
            assert_eq!(client_successor["path"], successor["path"]);
            assert_eq!(client_successor["mode"], successor["mode"]);
            const OBSERVED_SPACE_DECISION: &str =
                "docs/architecture/decisions/2026-10-18-observed-space-pair-presentation.json";
            assert_eq!(
                sha256(&Path::new(ROOT).join(OBSERVED_SPACE_DECISION)),
                "f06460f84218877fa3991e81cc6e1cc772137340b87c099cc39a377418006da2"
            );
            let observed_space: serde_json::Value =
                serde_json::from_str(&read(OBSERVED_SPACE_DECISION))
                    .expect("observed Space presentation successor decision");
            assert_eq!(observed_space["schema"], "lay.architecture-decision.v1");
            assert_eq!(observed_space["runtime_authority_changed"], false);
            let observed_binding = &observed_space["protected_artifact_successor"];
            assert_eq!(
                observed_binding["predecessor"]["decision"],
                CLIENT_COMMIT_DECISION
            );
            assert_eq!(
                observed_binding["predecessor"]["decision_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(CLIENT_COMMIT_DECISION)).as_str())
            );
            for field in ["path", "sha256", "mode"] {
                assert_eq!(
                    observed_binding["predecessor"][field],
                    client_successor[field]
                );
            }
            assert_eq!(observed_binding["source_review"]["reviewer"], "/root");
            assert_eq!(
                observed_binding["source_review"]["independent_agent"],
                false
            );
            assert_eq!(
                observed_binding["source_review"]["verdict"],
                "PASS_ROOT_STATIC_PREFLIGHT"
            );
            let observed_successor = &observed_binding["successor"];
            assert_eq!(observed_successor["path"], client_successor["path"]);
            assert_eq!(observed_successor["mode"], client_successor["mode"]);
            assert_manual_selection_successor(
                baseline_id,
                OBSERVED_SPACE_DECISION,
                "src/text_edit/gate.rs",
                observed_successor["sha256"].as_str().unwrap(),
                observed_successor["mode"].as_str().unwrap(),
            );
            continue;
        }

        // TD-115 deliberately changed this former TD-113 byte boundary to scope
        // Space mutation to the current token.  The immutable TD-113 preflight
        // remains historical evidence; its other protected artifacts must stay
        // byte-identical, while this successor-owned file is covered by the
        // dedicated IME Space boundary contract.
        if baseline_id == "space-prefetch" {
            assert_eq!(
                baseline["path"].as_str(),
                Some("../../src/bin/lay_ibus_engine/space_autocorrect_prefetch.rs")
            );
            continue;
        }

        if baseline_id == "ime-mutation" {
            const COMPOSITION_COMMIT_PATH: &str = "src/bin/lay_ibus_engine/composition_commit.rs";
            const TD120_COMPOSITION_SHA256: &str =
                "bfee6bdabc148de1cccf44558d176e3d78c101f42b8912e4ffa25b9de131f713";
            const COMPOSITION_COMMIT_MODE: &str = "0664";
            assert_eq!(
                baseline["path"].as_str(),
                Some("../../src/bin/lay_ibus_engine/composition_commit.rs")
            );
            let binding_path = Path::new(ROOT)
                .join("tech_debt/evidence/td120-composition-mutation-successor.json");
            let binding: serde_json::Value = serde_json::from_slice(
                &std::fs::read(&binding_path).expect("TD-120 successor binding"),
            )
            .expect("valid TD-120 successor binding");
            let predecessor = &binding["predecessor"];
            let successor = &binding["successor"];
            assert_eq!(
                predecessor["manifest"].as_str(),
                Some("tech_debt/evidence/td113-implementation-preflight-v4.json")
            );
            assert_eq!(predecessor["baseline_id"].as_str(), Some(baseline_id));
            assert_eq!(predecessor["path"].as_str(), Some(COMPOSITION_COMMIT_PATH));
            assert_eq!(
                predecessor["sha256"].as_str(),
                baseline["expect"]["sha256"].as_str()
            );
            assert_eq!(
                predecessor["mode"].as_str(),
                baseline["expect"]["mode"].as_str()
            );
            assert_eq!(
                successor["task"].as_str(),
                Some("tech_debt/120-scope-autocorrect-suppression-to-word-lifetime.md")
            );
            assert_eq!(
                successor["review"].as_str(),
                Some("tech_debt/evidence/td120-code-review-pass2.md")
            );
            assert_eq!(successor["review_score"].as_str(), Some("8/10"));
            assert_eq!(successor["path"].as_str(), Some(COMPOSITION_COMMIT_PATH));
            assert_eq!(successor["sha256"].as_str(), Some(TD120_COMPOSITION_SHA256));
            assert_eq!(successor["mode"].as_str(), Some(COMPOSITION_COMMIT_MODE));

            let td121_binding_path = Path::new(ROOT)
                .join("tech_debt/evidence/td121-composition-mutation-successor.json");
            let td121_binding: serde_json::Value = serde_json::from_slice(
                &std::fs::read(&td121_binding_path).expect("TD-121 successor binding"),
            )
            .expect("valid TD-121 successor binding");
            assert_eq!(
                td121_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(td121_binding["task"].as_str(), Some("TD-121"));
            assert_eq!(
                td121_binding["status"].as_str(),
                Some("ACCEPTED"),
                "TD-121 must not admit an unreviewed proposed successor"
            );
            assert_eq!(
                td121_binding["checkpoint"]["state"].as_str(),
                Some("frozen-at-checkpoint")
            );
            let td121_predecessor = &td121_binding["predecessor"];
            assert_eq!(td121_predecessor["task"].as_str(), Some("TD-120"));
            assert_eq!(
                td121_predecessor["binding"].as_str(),
                Some("tech_debt/evidence/td120-composition-mutation-successor.json")
            );
            assert_eq!(
                td121_predecessor["path"].as_str(),
                Some(COMPOSITION_COMMIT_PATH)
            );
            assert_eq!(
                td121_predecessor["sha256"].as_str(),
                Some(TD120_COMPOSITION_SHA256)
            );
            assert_eq!(
                td121_predecessor["mode"].as_str(),
                Some(COMPOSITION_COMMIT_MODE)
            );

            let td121_successor = &td121_binding["successor"];
            assert_eq!(
                td121_successor["task"].as_str(),
                Some("tech_debt/121-preserve-word-across-ime-layout-handoff.md")
            );
            assert_eq!(
                td121_successor["path"].as_str(),
                Some(COMPOSITION_COMMIT_PATH)
            );
            assert_eq!(
                td121_successor["mode"].as_str(),
                Some(COMPOSITION_COMMIT_MODE)
            );
            let successor_path = Path::new(ROOT).join(
                td121_successor["path"]
                    .as_str()
                    .expect("TD-121 successor source path"),
            );
            // The first-word repair deliberately extends only explicit suffix
            // append. Keep TD-121 frozen and verify its reviewed successor.
            assert_eq!(
                td121_successor["sha256"].as_str(),
                Some("33739ccb18d07fd7206f4b98e605f5e45ec5fe3041e6033f4f70190397f01d5f")
            );
            let suffix_binding: serde_json::Value = serde_json::from_str(&read(
                "tech_debt/evidence/ime-first-word-suffix-composition-successor.json",
            ))
            .expect("valid first-word suffix successor binding");
            assert_eq!(
                suffix_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(suffix_binding["status"].as_str(), Some("ACCEPTED"));
            assert_eq!(
                suffix_binding["runtime_authority_changed"].as_bool(),
                Some(false)
            );
            let suffix_predecessor = &suffix_binding["predecessor"];
            assert_eq!(
                suffix_predecessor["binding"].as_str(),
                Some("tech_debt/evidence/td121-composition-mutation-successor.json")
            );
            assert_eq!(
                suffix_predecessor["binding_sha256"].as_str(),
                Some(sha256(&td121_binding_path).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(suffix_predecessor[key], td121_successor[key]);
            }
            let suffix_successor = &suffix_binding["successor"];
            assert_eq!(suffix_successor["path"], td121_successor["path"]);
            assert_eq!(suffix_successor["mode"], td121_successor["mode"]);
            assert_eq!(
                suffix_successor["sha256"].as_str(),
                Some("2dceda04efa40c9b95f3d4ee00a9dea28c5692e7c87901890e4e84a3e1b4dc3b")
            );
            let suffix_review = &suffix_binding["review"];
            assert_eq!(suffix_review["state"].as_str(), Some("PASS"));
            assert_eq!(suffix_review["score"].as_str(), Some("9/10"));
            assert_eq!(suffix_review["high_findings"].as_u64(), Some(0));
            assert_eq!(suffix_review["medium_findings"].as_u64(), Some(0));
            assert_eq!(
                suffix_review["report"].as_str(),
                Some("tech_debt/evidence/ime-first-word-suffix-source-review.md")
            );
            assert_eq!(
                suffix_review["report_sha256"].as_str(),
                Some(
                    sha256(
                        &Path::new(ROOT).join(
                            suffix_review["report"]
                                .as_str()
                                .expect("source review path"),
                        )
                    )
                    .as_str()
                )
            );
            // Native terminal observation adds existing prefetch scheduling.
            // Preserve the accepted suffix binding and verify its successor.
            let terminal_binding: serde_json::Value = serde_json::from_str(&read(
                "tech_debt/evidence/ime-terminal-native-delivery-composition-successor.json",
            ))
            .expect("valid native terminal successor binding");
            assert_eq!(
                terminal_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(terminal_binding["status"].as_str(), Some("ACCEPTED"));
            assert_eq!(
                terminal_binding["runtime_authority_changed"].as_bool(),
                Some(false)
            );
            let terminal_predecessor = &terminal_binding["predecessor"];
            let suffix_binding_path =
                "tech_debt/evidence/ime-first-word-suffix-composition-successor.json";
            assert_eq!(terminal_predecessor["binding"], suffix_binding_path);
            assert_eq!(
                terminal_predecessor["binding_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(suffix_binding_path)).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(terminal_predecessor[key], suffix_successor[key]);
            }
            let terminal_successor = &terminal_binding["successor"];
            assert_eq!(terminal_successor["path"], suffix_successor["path"]);
            assert_eq!(terminal_successor["mode"], suffix_successor["mode"]);
            assert_eq!(
                terminal_successor["sha256"].as_str(),
                Some("344a525b388879af088ff8afaa5ec7bf8ddc9fd96c83c7ce6daa8281fa28efd7")
            );
            let terminal_review = &terminal_binding["review"];
            assert_eq!(terminal_review["state"].as_str(), Some("PASS"));
            assert_eq!(terminal_review["high_findings"].as_u64(), Some(0));
            assert_eq!(terminal_review["medium_findings"].as_u64(), Some(0));
            assert_eq!(
                terminal_review["report"].as_str(),
                Some("tech_debt/evidence/ime-terminal-native-delivery-source-review.md")
            );
            assert_eq!(
                terminal_review["report_sha256"].as_str(),
                Some(
                    sha256(
                        &Path::new(ROOT).join(
                            terminal_review["report"]
                                .as_str()
                                .expect("terminal source review path"),
                        )
                    )
                    .as_str()
                )
            );
            // Chromium's owned-preedit route needs the Space lease captured
            // after native callback settlement. Preserve the terminal binding
            // and verify the reviewed successor that moves only that schedule.
            let chromium_binding_path =
                "tech_debt/evidence/chromium-owned-preedit-composition-successor.json";
            let chromium_binding: serde_json::Value =
                serde_json::from_str(&read(chromium_binding_path))
                    .expect("valid Chromium owned-preedit successor binding");
            assert_eq!(
                chromium_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(chromium_binding["status"].as_str(), Some("ACCEPTED"));
            assert_eq!(
                chromium_binding["runtime_authority_changed"].as_bool(),
                Some(false)
            );
            let chromium_predecessor = &chromium_binding["predecessor"];
            let terminal_binding_path =
                "tech_debt/evidence/ime-terminal-native-delivery-composition-successor.json";
            assert_eq!(chromium_predecessor["binding"], terminal_binding_path);
            assert_eq!(
                chromium_predecessor["binding_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(terminal_binding_path)).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(chromium_predecessor[key], terminal_successor[key]);
            }
            let chromium_successor = &chromium_binding["successor"];
            assert_eq!(chromium_successor["path"], terminal_successor["path"]);
            assert_eq!(chromium_successor["mode"], terminal_successor["mode"]);
            assert_eq!(
                chromium_successor["sha256"].as_str(),
                Some("f615fc1af80c9a8c64b64dfb435ce55776d80321e3e650435a84aa2a1fc04659")
            );
            let chromium_review = &chromium_binding["review"];
            assert_eq!(chromium_review["state"].as_str(), Some("PASS"));
            assert_eq!(chromium_review["score"].as_str(), Some("9/10"));
            assert_eq!(chromium_review["high_findings"].as_u64(), Some(0));
            assert_eq!(chromium_review["medium_findings"].as_u64(), Some(0));
            assert_eq!(
                chromium_review["report"].as_str(),
                Some("tech_debt/evidence/chromium-owned-preedit-space-source-review.md")
            );
            assert_eq!(
                chromium_review["report_sha256"].as_str(),
                Some(
                    sha256(
                        &Path::new(ROOT).join(
                            chromium_review["report"]
                                .as_str()
                                .expect("Chromium source review path"),
                        )
                    )
                    .as_str()
                )
            );
            // Delayed browser snapshots may arrive only after Space. Preserve
            // the reviewed Chromium scheduling checkpoint and verify the
            // successor that binds one exact managed word start to its
            // uninterrupted local CommitText chain.
            let delayed_binding_path =
                "tech_debt/evidence/browser-delayed-snapshot-composition-successor.json";
            let delayed_binding: serde_json::Value =
                serde_json::from_str(&read(delayed_binding_path))
                    .expect("valid delayed-snapshot successor binding");
            assert_eq!(
                delayed_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(delayed_binding["status"].as_str(), Some("ACCEPTED"));
            assert_eq!(
                delayed_binding["runtime_authority_changed"].as_bool(),
                Some(true)
            );
            let delayed_predecessor = &delayed_binding["predecessor"];
            assert_eq!(delayed_predecessor["binding"], chromium_binding_path);
            assert_eq!(
                delayed_predecessor["binding_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(chromium_binding_path)).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(delayed_predecessor[key], chromium_successor[key]);
            }
            let delayed_successor = &delayed_binding["successor"];
            assert_eq!(delayed_successor["path"], chromium_successor["path"]);
            assert_eq!(delayed_successor["mode"], chromium_successor["mode"]);
            assert_eq!(
                delayed_successor["sha256"].as_str(),
                Some("2f6d78072dc9c4087ad5cea738e6e35d20de93425f8867c94ab46256a62270ed")
            );
            let delayed_review = &delayed_binding["review"];
            assert_eq!(delayed_review["state"].as_str(), Some("PASS"));
            let delayed_review_score = delayed_review["score"]
                .as_str()
                .and_then(|score| score.strip_suffix("/10"))
                .and_then(|score| score.parse::<u8>().ok())
                .expect("delayed-snapshot review score in N/10 form");
            assert!(delayed_review_score >= 8);
            assert_eq!(delayed_review["high_findings"].as_u64(), Some(0));
            assert_eq!(delayed_review["medium_findings"].as_u64(), Some(0));
            assert_eq!(
                delayed_review["report"].as_str(),
                Some("tech_debt/evidence/browser-delayed-snapshot-source-review.md")
            );
            assert_eq!(
                delayed_review["report_sha256"].as_str(),
                Some(
                    sha256(
                        &Path::new(ROOT).join(
                            delayed_review["report"]
                                .as_str()
                                .expect("delayed-snapshot source review path"),
                        )
                    )
                    .as_str()
                )
            );
            // The Firefox owned-Reset/release repair is a later source
            // successor; keep the reviewed delayed-snapshot hash historical.
            let reset_binding_path =
                "tech_debt/evidence/browser-owned-reset-release-composition-successor.json";
            let reset_binding: serde_json::Value = serde_json::from_str(&read(reset_binding_path))
                .expect("valid browser owned Reset/release successor binding");
            assert_eq!(
                reset_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(reset_binding["status"].as_str(), Some("ACCEPTED"));
            assert_eq!(
                reset_binding["runtime_authority_changed"].as_bool(),
                Some(true)
            );
            let reset_predecessor = &reset_binding["predecessor"];
            assert_eq!(reset_predecessor["binding"], delayed_binding_path);
            assert_eq!(
                reset_predecessor["binding_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(delayed_binding_path)).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(reset_predecessor[key], delayed_successor[key]);
            }
            let reset_successor = &reset_binding["successor"];
            assert_eq!(reset_successor["path"], delayed_successor["path"]);
            assert_eq!(reset_successor["mode"], delayed_successor["mode"]);
            assert_eq!(
                reset_successor["sha256"].as_str(),
                Some("c7e8f604ced77488302e510bfb4c3df87ed05ac60efef67e78b568a4fe769358")
            );
            let reset_review = &reset_binding["review"];
            assert_eq!(reset_review["state"].as_str(), Some("PASS"));
            assert_eq!(reset_review["high_findings"].as_u64(), Some(0));
            assert_eq!(reset_review["medium_findings"].as_u64(), Some(0));
            let reset_review_score = reset_review["score"]
                .as_str()
                .and_then(|score| score.strip_suffix("/10"))
                .and_then(|score| score.parse::<u8>().ok())
                .expect("owned Reset/release review score in N/10 form");
            assert!(reset_review_score >= 8);
            assert_eq!(
                reset_review["report"].as_str(),
                Some("tech_debt/evidence/browser-owned-reset-release-source-review.md")
            );
            assert_eq!(
                reset_review["report_sha256"].as_str(),
                Some(
                    sha256(
                        &Path::new(ROOT).join(
                            reset_review["report"]
                                .as_str()
                                .expect("owned Reset/release review report path"),
                        )
                    )
                    .as_str()
                )
            );
            // The reviewed 1.0.74 binding stays immutable. The new Tab
            // candidate has its own exact source identity and remains outside
            // physical acceptance until the installed client proof exists.
            let tab_binding_path =
                "tech_debt/evidence/ime-transient-boundary-tab-composition-successor.json";
            let tab_binding: serde_json::Value = serde_json::from_str(&read(tab_binding_path))
                .expect("valid transient-boundary Tab successor binding");
            assert_eq!(
                tab_binding["schema"].as_str(),
                Some("lay.tech-debt.successor-binding.v1")
            );
            assert_eq!(tab_binding["status"].as_str(), Some("SOURCE_PROVEN"));
            let tab_predecessor = &tab_binding["predecessor"];
            assert_eq!(tab_predecessor["binding"], reset_binding_path);
            assert_eq!(
                tab_predecessor["binding_sha256"].as_str(),
                Some(sha256(&Path::new(ROOT).join(reset_binding_path)).as_str())
            );
            for key in ["path", "sha256", "mode"] {
                assert_eq!(tab_predecessor[key], reset_successor[key]);
            }
            let tab_successor = &tab_binding["successor"];
            assert_eq!(tab_successor["path"], reset_successor["path"]);
            assert_eq!(tab_successor["mode"], reset_successor["mode"]);
            assert_eq!(
                tab_successor["sha256"].as_str(),
                Some("1010b57153d612f8c34e8c83cb2526a78355b569cb81bf5829be4e87a538da30")
            );
            assert_eq!(tab_binding["review"]["state"].as_str(), Some("PENDING"));
            assert_eq!(
                tab_binding["physical_acceptance"]["state"].as_str(),
                Some("NOT_TESTED")
            );
            assert_eq!(
                tab_binding["installed_runtime_authority_changed"].as_bool(),
                Some(false)
            );
            assert_eq!(
                std::fs::metadata(&successor_path)
                    .expect("TD-121 successor metadata")
                    .permissions()
                    .mode()
                    & PROTECTED_MODE_BITS,
                u32::from_str_radix(
                    tab_successor["mode"]
                        .as_str()
                        .expect("owned Reset/release successor mode"),
                    8,
                )
                .expect("octal owned Reset/release successor mode")
                    & PROTECTED_MODE_BITS
            );
            let review = &td121_binding["review"];
            assert_eq!(review["state"].as_str(), Some("PASS"));
            let review_report = review["report"]
                .as_str()
                .expect("TD-121 independent review report");
            assert!(!review_report.trim().is_empty());
            assert!(
                review_report.starts_with("tech_debt/evidence/"),
                "TD-121 independent review report must be a repository evidence path"
            );
            assert!(
                Path::new(ROOT).join(review_report).is_file(),
                "TD-121 independent review report must exist: {review_report}"
            );
            let review_score = review["score"]
                .as_str()
                .and_then(|score| score.strip_suffix("/10"))
                .and_then(|score| score.parse::<u8>().ok())
                .expect("TD-121 review score in N/10 form");
            assert!(
                review_score >= 8,
                "TD-121 review score must be at least 8/10"
            );
            assert_eq!(review["high_findings"].as_u64(), Some(0));
            assert_eq!(review["medium_findings"].as_u64(), Some(0));

            let readiness = &td121_binding["readiness"];
            assert_eq!(
                readiness["state"].as_str(),
                Some("PASS"),
                "TD-121 must not admit pending functional readiness"
            );
            let unknown_start =
                &readiness["functional_tests"]["unknown_start_active_composition_refusal"];
            assert_eq!(unknown_start["state"].as_str(), Some("PASS"));
            assert!(!unknown_start["test"]
                .as_str()
                .expect("UnknownStart functional test reference")
                .trim()
                .is_empty());
            let known_start =
                &readiness["functional_tests"]["known_start_complete_word_acceptance"];
            assert_eq!(known_start["state"].as_str(), Some("PASS"));
            assert!(!known_start["test"]
                .as_str()
                .expect("KnownStart functional test reference")
                .trim()
                .is_empty());
            continue;
        }

        let path = manifest_dir.join(baseline["path"].as_str().expect("protected baseline path"));
        let path: PathBuf = path
            .canonicalize()
            .unwrap_or_else(|error| panic!("protected path {path:?}: {error}"));
        let expected_sha = baseline["expect"]["sha256"]
            .as_str()
            .expect("protected baseline sha256");
        let expected_mode = u32::from_str_radix(
            baseline["expect"]["mode"]
                .as_str()
                .expect("protected baseline mode"),
            8,
        )
        .expect("octal protected mode");

        let protected_sha = if baseline_id == "transition-verifier" {
            assert!(!verified_transition, "duplicate transition verifier");
            verified_transition = true;
            verifier_predecessor_sha(&path, baseline, &manifest_path)
        } else {
            sha256(&path)
        };
        assert_eq!(protected_sha, expected_sha, "protected bytes: {path:?}");
        assert_eq!(
            std::fs::metadata(&path)
                .expect("protected metadata")
                .permissions()
                .mode()
                & PROTECTED_MODE_BITS,
            expected_mode & PROTECTED_MODE_BITS,
            "protected mode: {path:?}"
        );
    }
    assert!(verified_transition, "missing transition verifier");
}

#[test]
fn td113_glued_phrase_reuses_the_single_generation_aware_material_cache() {
    let memo = read("src/ru_typo/memo.rs");
    assert!(memo.contains("const WORD_MATERIAL_CACHE_CAPACITY: usize = 512;"));
    assert_eq!(
        memo.matches("static CACHE: OnceLock<Mutex<WordMaterialCache>>")
            .count(),
        1,
        "TD-113 must extend the existing bounded cache instead of adding another owner"
    );
    assert!(
        memo.contains("GluedPhrase"),
        "glued-phrase material must have a typed cache key"
    );
    assert!(memo.contains("candidate_material_generation()"));

    let ru_typo = read("src/ru_typo.rs");
    assert!(ru_typo.contains("pub(crate) use memo::{memoized_text, WordMaterialKind};"));

    let glued = read("src/phrase_reader/glued_phrase.rs");
    let wrapper = section(
        &glued,
        "pub fn correct_glued_russian_phrase(word: &str) -> Option<String> {",
        "fn correct_glued_russian_phrase_uncached",
    );
    assert!(wrapper.contains("crate::ru_typo::memoized_text"));
    assert!(wrapper.contains("crate::ru_typo::WordMaterialKind::GluedPhrase"));
    assert!(wrapper.contains("correct_glued_russian_phrase_uncached"));

    for forbidden in [
        "CorrectionDecision",
        "CandidateDecision",
        "CorrectionResolution",
        "AuthorizationDecision",
        "MutationReceipt",
    ] {
        assert!(
            !memo.contains(forbidden),
            "material cache must not cache final decision or authority type {forbidden}"
        );
    }
}

#[test]
fn td113_proposal_only_substitution_has_an_explicit_non_apply_cap() {
    let sources = read("src/correction_core/candidate_sources.rs");
    let producer = section(
        &sources,
        "fn proposal_only_substitution_competitor",
        "fn repeated_prefix_composite_word",
    );

    assert!(producer.contains("CandidateGateAction::SuggestOnly"));
    assert!(producer.contains("proposal_only_substitution_competitor"));
    assert!(!producer.contains("admit_candidate_proposal"));
    assert!(!producer.contains("CandidateGateAction::Eligible"));
}

#[test]
fn td113_boundary_material_reuses_the_bounded_l2_readout_cache_owner() {
    let l2 = read("src/nanda_wave/l2.rs");
    let boundary = section(
        &l2,
        "pub fn ime_l2_boundary_candidates",
        "pub(crate) fn ime_l2_boundary_evidence",
    );
    assert!(boundary.contains("cached_boundary_candidates"));
    assert!(boundary.contains("ime_l2_boundary_candidates_uncached"));

    let readout = read("src/nanda_wave/l2/ime_readout.rs");
    assert!(readout.contains("const BOUNDARY_READOUT_CACHE_CAPACITY: usize = 128;"));
    assert_eq!(
        readout
            .matches("static READOUT_MATERIAL_CACHE: OnceLock<Mutex<ReadoutMaterialCache>>")
            .count(),
        1,
        "near-surface and boundary material must share the existing L2 readout cache owner"
    );
    let cache = section(
        &readout,
        "struct BoundaryReadoutCacheEntry",
        "enum LexicalReadoutMode",
    );
    for required in [
        "generation: u64",
        "context_prefix: String",
        "token: String",
        "limit: usize",
        "Vec<L2ImeWordCandidate>",
        "cached_boundary_candidates_with_generation",
        "candidate_material_generation",
    ] {
        assert!(
            cache.contains(required),
            "missing boundary cache contract {required:?}"
        );
    }
    assert!(
        cache.matches("if generation_now() != generation").count() >= 3,
        "boundary cache must revalidate the material generation before every return/publish boundary"
    );
    for forbidden in [
        "CorrectionDecision",
        "CandidateGate",
        "AuthorizationDecision",
        "EditPlan",
        "MutationReceipt",
    ] {
        assert!(
            !cache.contains(forbidden),
            "boundary material cache must not retain authority type {forbidden}"
        );
    }

    let canonical_cache = read("src/nanda_wave/l2_field/cache.rs");
    assert!(canonical_cache.contains("boundary candidates, L3/L4 evidence and final"));
    assert!(!canonical_cache.contains("BoundaryReadoutCacheEntry"));
}

#[test]
fn td113_boundary_competitor_veto_is_complete_and_generation_independent() {
    let adapter = read("src/nanda_wave/l2/tail_scan_adapter.rs");
    let structural_evidence = section(
        &adapter,
        "pub(super) fn boundary_split_target_has_structural_evidence",
        "fn independent_boundary_center",
    );
    let structural_evidence = without_whitespace(structural_evidence);
    for required in [
        "left_function&&independent_boundary_center(right)",
        "right_function&&independent_boundary_center(left)",
        "||short_left_field",
        "||two_content_centers",
    ] {
        assert!(
            structural_evidence.contains(required),
            "missing target-bound structural evidence term {required:?}"
        );
    }
    assert!(!structural_evidence.contains("has_clean_single_damerau_edit_candidate"));
    assert!(!structural_evidence.contains("has_competing_known_single_token_repair"));

    let admission = read("src/typing_transition/decision/admission.rs");
    let competitor = section(
        &admission,
        "fn exact_boundary_split_has_clean_single_token_repair",
        "fn verified_zero_loss_boundary_evidence",
    );
    assert!(competitor.contains("has_clean_single_damerau_edit_candidate"));
    for forbidden in [
        "boundary_fuzzy_candidates",
        "l2_center_near_surfaces",
        "candidate_material_generation",
        ".take(",
        "truncate(",
    ] {
        assert!(
            !competitor.contains(forbidden),
            "whole-word competitor veto depends on incomplete material {forbidden:?}"
        );
    }

    let generator = read("src/russian_typo_candidates.rs");
    let frontier = section(
        &generator,
        "pub(crate) fn any_single_damerau_edit_candidate",
        "pub(crate) fn repeated_run_deletion_candidates",
    );
    assert!(frontier.contains("for removed in 0..chars.len()"));
    assert!(frontier.contains("transposed.swap(left, left + 1)"));
    assert!(frontier.contains("for replacement in RU_ALPHABET"));
    assert!(frontier.contains("for inserted in RU_ALPHABET"));
    assert!(!frontier.contains("candidate_material_generation"));
    assert!(!frontier.contains(".take("));
    assert!(!frontier.contains("truncate("));

    let authority = section(
        &admission,
        "let lexical_boundary_split_authority =",
        "let verified_boundary_transition =",
    );
    assert!(authority.contains("exact_current_token_function_word_split"));
    assert!(authority.contains("verified_l2_boundary_target_grounding"));
    assert!(authority.contains("exact_boundary_split_has_clean_single_token_repair"));
    assert!(authority.contains("context_state_support"));
    assert!(authority.contains("signals.l3_pairwise_certified"));
    assert!(authority.contains("exact_positive_transition"));
    assert!(!admission.contains("verified_function_word_boundary_dominates"));

    let readout = read("src/nanda_wave/l2/ime_readout.rs");
    let cached_boundary = section(
        &readout,
        "fn cached_boundary_candidates_with_generation",
        "enum LexicalReadoutMode",
    );
    let cached_boundary = without_whitespace(cached_boundary);
    assert!(cached_boundary.contains(
        "ifgeneration_now()!=generation{returnVec::new();}returncandidates.as_ref().clone();"
    ));
}
