"""Discover Cargo test executables and their complete harness test sets."""

from __future__ import annotations

import fcntl
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
from typing import Any

from .execution import sandbox_root, source_mount


ROOT = pathlib.Path(__file__).resolve().parents[2]
SCHEMA = "lay.test-lanes.v1"
CARGO_ARGS = [
    "test",
    "--locked",
    "--offline",
    "--all-targets",
    "--features",
    "research-tools",
    "--no-run",
]

PACKAGE_TARGETS = {
    "test:decoder_alternating_stress",
    "test:l3_context_feedback_overlay_contract",
    "test:lexical_phase_compiler",
    "test:protected_words_runtime",
    "test:restore_word_cli",
    "test:typing_assist_alternating_stress",
    "test:typing_assist_mixed_corpus",
    "test:typing_assist_short_alternating",
}

PACKAGE_FIXTURE_PATHS = (
    "data/lexicon/l3_context_phase_v1.nwpc",
    "tests/fixtures/decoder_alternating_stress.tsv",
    "tests/fixtures/typing_assist_alternating.tsv",
    "tests/fixtures/typing_assist_alternating_stress.tsv",
    "tests/fixtures/typing_assist_beta_alternating.tsv",
    "tests/fixtures/typing_assist_clean_mixed.txt",
    "tests/fixtures/typing_assist_cli_commands.txt",
    "tests/fixtures/typing_assist_confident_en.txt",
    "tests/fixtures/typing_assist_dynamic_tail.tsv",
    "tests/fixtures/typing_assist_dynamic_tail_none.txt",
    "tests/fixtures/typing_assist_forbidden_fragments.txt",
    "tests/fixtures/typing_assist_forum_mixed.tsv",
    "tests/fixtures/typing_assist_full_opposite_ru.txt",
    "tests/fixtures/typing_assist_function_boundaries.txt",
    "tests/fixtures/typing_assist_live_spacing.tsv",
    "tests/fixtures/typing_assist_mixed_matrix_layout_words.tsv",
    "tests/fixtures/typing_assist_mixed_matrix_prefixes.txt",
    "tests/fixtures/typing_assist_mixed_matrix_terms.txt",
    "tests/fixtures/typing_assist_normal_reject.txt",
    "tests/fixtures/typing_assist_normal_safe.tsv",
    "tests/fixtures/typing_assist_policy_cases.tsv",
    "tests/fixtures/typing_assist_ru_to_en_synthetic.txt",
    "tests/fixtures/typing_assist_shell_keep.txt",
    "tests/fixtures/typing_context_enabled.txt",
)

PROCESS_ISOLATED_TESTS = {
    # This fixture retains a process-global worker/material lease across keys.
    (
        "bin:lay-ibus-engine",
        "td125_legacy_preedit_tests::td125_level_modifier_wire_order_preserves_owned_word_and_space_lease",
    ),
    (
        "bin:lay-daemon",
        "exact_ime_tail_replay::kde_diagnostics::tests::refusal_debug_probe_preserves_published_config_until_explicit_reload",
    ),
    ("lib:lay", "typing_rule_graph::rules::fragment::tests::fragment_option_cannot_replace_or_veto_space_layout_rules"),
    ("lib:lay", "typing_rule_graph::rules::fragment::tests::fragment_option_preserves_complete_boundary_decisions"),
    (
        "bin:lay-daemon",
        "exact_ime_tail_replay::firefox_pacing::tests::debug_probe_preserves_published_config_until_explicit_reload",
    ),
    ("lib:lay", "russian_lexicon::tests::attested_verb_forms_use_current_ime_lemma_authority_without_full_generated_forms"),
    ("lib:lay", "russian_lexicon::tests::inflection_metadata_initialization_is_shared_and_reports_its_bounded_cost"),
    ("lib:lay", "correction_core::tests::attested_clean_verb_forms_are_preserved_in_first_and_later_positions"),
    (
        "bin:lay-ibus-engine",
        "preedit::tests::private_finished_visible_prediction_never_records_usage",
    ),
    (
        "bin:lay-ibus-engine",
        "atomic::tests::private_system_and_deferred_sinks_keep_enabled_public_controls",
    ),
    (
        "lib:lay",
        "ru_typo::repeated::tests::repeated_letter_without_a_repeated_run_keeps_reference_cold",
    ),
    (
        "bin:lay-daemon",
        "tests::runtime_state::terminal_enter_records_bounded_raw_typed_context_before_reset",
    ),
    (
        "bin:lay-daemon",
        "tests::runtime_state::terminal_enter_raw_observation_does_not_repeat_or_learn_other_boundaries",
    ),
    (
        "bin:lay-daemon",
        "tests::runtime_state::ime_unknown_privacy_never_records_raw_input_on_enter",
    ),
    (
        "lib:lay",
        "action_log::tests::action_log_is_disabled_by_default_and_enabled_by_config",
    ),
    (
        "lib:lay",
        "action_log::tests::action_log_writes_candidate_before_apply_mutation_route",
    ),
    (
        "lib:lay",
        "action_log::tests::action_log_writes_dirty_task_for_applied_gate",
    ),
    (
        "bin:lay-ibus-engine",
        "preedit::tests::ignored_preedit_candidate_does_not_create_learning_feedback",
    ),
    (
        "bin:lay-ibus-engine",
        "preedit::tests::manually_finished_visible_prediction_records_positive_usage",
    ),
    (
        "lib:lay",
        "correction_core::candidate_sources_tests::td007_current_canonical_l2_field_fails_closed_without_l11_service",
    ),
    (
        "lib:lay",
        "correction_core::candidate_sources_tests::td007_pinned_canonical_route_internalizes_authoritative_l11_seed",
    ),
    (
        "lib:lay",
        "correction_core::candidate_sources_tests::td007_current_canonical_l2_field_does_not_birth_layout_without_l11_authority",
    ),
    (
        "lib:lay",
        "nanda_wave::l2::tests::l2_exposes_l3_phrase_forecast_candidate_when_llmwave_is_enabled",
    ),
    (
        "lib:lay",
        "nanda_wave::lexical_grokking::service::tests::default_socket_uses_explicit_override_when_present",
    ),
    (
        "lib:lay",
        "nanda_wave::lexical_grokking::service::tests::default_socket_uses_runtime_dir_when_present",
    ),
    (
        "lib:lay",
        "nanda_wave::lexical_grokking::service::tests::direct_package_environment_override_is_rejected",
    ),
    (
        "lib:lay",
        "nanda_wave::lexical_grokking::service::tests::discover_installed_package_uses_only_the_integrity_bound_active_receipt",
    ),
    (
        "test:input_gate_space_contract",
        "daemon_space_and_enter_decoders_share_input_gate_replacement_contract",
    ),
    (
        "test:input_gate_space_contract",
        "space_autocorrect_keeps_existing_public_gate_contract",
    ),
    (
        "test:input_gate_space_contract",
        "weak_known_word_drift_is_suggest_only_without_latent_state_proof",
    ),
}

PROCESS_ISOLATED_PREFIXES = (
    ("bin:lay-ibus-engine", "context_admission::adapter::tests::"),
)

PERFORMANCE_TESTS = {
    (
        "bin:lay-daemon",
        "typing_assist_runtime::candidate::decoder::tests::startup_warmup_removes_first_boundary_decision_stall",
    ),
    (
        "bin:lay-daemon",
        "typing_assist_worker::tests::submit_never_runs_boundary_decision_on_key_thread",
    ),
    (
        "lib:lay",
        "correction_core::tests::live_canonical_l2_field_stays_under_latency_budget",
    ),
    (
        "lib:lay",
        "exact_layout_authority::proof::v27_exact_en_guard_controlled_resource_budget",
    ),
    (
        "bin:lay-ibus-engine",
        "preedit::tests::cold_english_wave_memory_does_not_block_precognition",
    ),
    (
        "bin:lay-ibus-engine",
        "preedit::tests::precognition_candidate_generation_stays_under_budget",
    ),
    (
        "bin:lay-ibus-engine",
        "space_autocorrect_prefetch::proof::v27_component_latency_denominators",
    ),
    (
        "lib:lay",
        "nanda_wave::candidate_gate::tests::live_gate_short_prefixes_stay_under_hot_readout_budget",
    ),
    (
        "lib:lay",
        "nanda_wave::candidate_gate::tests::unique_prefix_cache_misses_stay_under_hot_readout_budget",
    ),
    (
        "lib:lay",
        "nanda_wave::context_phase::tests::compiled_hot_context_readout_stays_inside_microsecond_budget",
    ),
    (
        "lib:lay",
        "nanda_wave::context_phase::tests::compiled_sentence_context_readout_stays_inside_preedit_budget",
    ),
}


class DiscoveryError(RuntimeError):
    pass


def canonical(value: Any) -> str:
    return json.dumps(value, ensure_ascii=True, sort_keys=True, separators=(",", ":"))


def target_id(target: dict[str, Any]) -> str:
    kinds = target.get("kind") or []
    if len(kinds) != 1 or not isinstance(target.get("name"), str):
        raise DiscoveryError(f"unsupported Cargo target identity: {target!r}")
    return f"{kinds[0]}:{target['name']}"


def cargo_failure_message(path: pathlib.Path, summary: str) -> str:
    """Retain compiler errors before a failed discovery's temporary log is removed."""
    diagnostics = []
    try:
        with path.open(encoding="utf-8", errors="replace") as stream:
            for line in stream:
                try:
                    message = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if (not isinstance(message, dict)
                        or message.get("reason") != "compiler-message"):
                    continue
                diagnostic = message.get("message")
                if (not isinstance(diagnostic, dict)
                        or diagnostic.get("level") not in ("error", "failure-note")):
                    continue
                rendered = diagnostic.get("rendered")
                if isinstance(rendered, str) and rendered.strip():
                    diagnostics.append(rendered.rstrip())
                    continue
                text = diagnostic.get("message")
                if not isinstance(text, str) or not text.strip():
                    continue
                code = diagnostic.get("code")
                code = code.get("code") if isinstance(code, dict) else None
                label = f"error[{code}]" if isinstance(code, str) else diagnostic["level"]
                text = f"{label}: {text}"
                spans = diagnostic.get("spans")
                for span in spans if isinstance(spans, list) else []:
                    if isinstance(span, dict) and span.get("is_primary"):
                        text += (f"\n --> {span.get('file_name', '?')}:"
                                 f"{span.get('line_start', '?')}:"
                                 f"{span.get('column_start', '?')}")
                diagnostics.append(text)
    except OSError:
        # Failure reporting must not replace the original Cargo exit failure.
        return summary
    return "\n".join([summary, *diagnostics])


def parse_cargo_artifacts(path: pathlib.Path, *, require_rebuilt: bool = False) -> list[dict[str, str]]:
    artifacts: dict[str, dict[str, str]] = {}
    build_finished = False
    for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if build_finished:
            raise DiscoveryError(f"{path}:{line_number}: content after build-finished")
        try:
            message = json.loads(line)
        except json.JSONDecodeError as error:
            raise DiscoveryError(f"{path}:{line_number}: invalid Cargo JSON: {error}") from error
        if message.get("reason") == "build-finished":
            if message.get("success") is not True:
                raise DiscoveryError(cargo_failure_message(
                    path, "Cargo discovery reported build failure"
                ))
            build_finished = True
            continue
        if message.get("reason") != "compiler-artifact":
            continue
        executable = message.get("executable")
        if not executable or not (message.get("profile") or {}).get("test"):
            continue
        if require_rebuilt and message.get("fresh") is not False:
            raise DiscoveryError("unverified cached Cargo test executable")
        identity = target_id(message.get("target") or {})
        row = {"target": identity, "executable": str(executable)}
        previous = artifacts.get(identity)
        if previous is not None and previous != row:
            raise DiscoveryError(f"multiple test executables for {identity}")
        artifacts[identity] = row
    if not build_finished:
        raise DiscoveryError("Cargo discovery lacks terminal build-finished")
    if not artifacts:
        raise DiscoveryError("Cargo discovery produced no test executables")
    return [artifacts[key] for key in sorted(artifacts)]


def _harness_names(executable: str, *arguments: str) -> dict[str, str]:
    completed = subprocess.run(
        [executable, "--list", *arguments, "--format", "terse"],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        raise DiscoveryError(
            f"test listing failed for {executable}: {completed.stderr.strip()}"
        )
    rows: dict[str, str] = {}
    for line in completed.stdout.splitlines():
        if line.endswith(": test"):
            rows[line.removesuffix(": test")] = "test"
        elif line.endswith(": benchmark"):
            rows[line.removesuffix(": benchmark")] = "benchmark"
        elif line.strip():
            raise DiscoveryError(f"unparsed test-list row from {executable}: {line!r}")
    return rows


def classify(target: str, name: str, item_kind: str, ignored: bool) -> str:
    if ignored:
        return "ignored"
    if item_kind == "benchmark" or (target, name) in PERFORMANCE_TESTS:
        return "performance"
    if target in PACKAGE_TARGETS:
        return "package"
    return "correctness"


def isolation(target: str, name: str, lane: str) -> str:
    prefix_isolated = any(
        target == isolated_target and name.startswith(name_prefix)
        for isolated_target, name_prefix in PROCESS_ISOLATED_PREFIXES
    )
    if lane == "performance" or (target, name) in PROCESS_ISOLATED_TESTS or prefix_isolated:
        return "process"
    return "target"


def discover_from_artifacts(
    artifacts: list[dict[str, str]],
    expected_targets: set[str] | None = None,
) -> tuple[list[dict[str, str]], list[dict[str, str]]]:
    if expected_targets is not None:
        discovered = {artifact["target"] for artifact in artifacts}
        if discovered != expected_targets:
            raise DiscoveryError(
                "focused target discovery mismatch: "
                f"missing={sorted(expected_targets - discovered)} "
                f"unexpected={sorted(discovered - expected_targets)}"
            )
    tests: list[dict[str, str]] = []
    targets: list[dict[str, str]] = []
    seen: set[tuple[str, str]] = set()
    for artifact in artifacts:
        target = artifact["target"]
        executable = artifact["executable"]
        listed = _harness_names(executable)
        ignored = set(_harness_names(executable, "--ignored"))
        if not ignored <= set(listed):
            raise DiscoveryError(f"ignored listing is not a subset for {target}")
        targets.append({"target": target})
        for name, item_kind in sorted(listed.items()):
            identity = (target, name)
            if identity in seen:
                raise DiscoveryError(f"duplicate Cargo test identity: {identity}")
            seen.add(identity)
            lane = classify(target, name, item_kind, name in ignored)
            tests.append(
                {
                    "target": target,
                    "name": name,
                    "kind": item_kind,
                    "lane": lane,
                    "isolation": isolation(target, name, lane),
                }
            )
    registry_targets = expected_targets
    expected_performance = {
        identity
        for identity in PERFORMANCE_TESTS
        if registry_targets is None or identity[0] in registry_targets
    }
    expected_isolated = {
        identity
        for identity in PROCESS_ISOLATED_TESTS
        if registry_targets is None or identity[0] in registry_targets
    }
    expected_package_targets = {
        target
        for target in PACKAGE_TARGETS
        if registry_targets is None or target in registry_targets
    }
    missing_performance = sorted(expected_performance - seen)
    missing_isolated = sorted(expected_isolated - seen)
    discovered_targets = {row["target"] for row in targets}
    missing_package_targets = sorted(expected_package_targets - discovered_targets)
    if missing_performance or missing_isolated or missing_package_targets:
        raise DiscoveryError(
            "test registry drift: "
            f"performance={missing_performance} isolated={missing_isolated} "
            f"package_targets={missing_package_targets}"
        )
    return sorted(tests, key=canonical), sorted(targets, key=canonical)


def toolchain_identity() -> dict[str, str]:
    output = subprocess.run(
        ["rustc", "-Vv"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    fields = dict(
        line.split(": ", 1) for line in output.splitlines() if ": " in line
    )
    return {
        "release": fields.get("release", ""),
        "commit": fields.get("commit-hash", ""),
        "host": fields.get("host", ""),
    }


def package_fixture_rows() -> list[dict[str, Any]]:
    rows = []
    for relative in PACKAGE_FIXTURE_PATHS:
        path = ROOT / relative
        if not path.is_file():
            raise DiscoveryError(f"package fixture is missing: {relative}")
        data = path.read_bytes()
        rows.append(
            {
                "path": relative,
                "size": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
            }
        )
    return rows


def cargo_configuration_closure(
    root: pathlib.Path = ROOT, cargo_home: pathlib.Path | None = None
) -> dict[str, Any]:
    """Pin project Cargo config and reject config owned by the calling user."""
    root = root.resolve()
    if cargo_home is None:
        real_home = pathlib.Path(os.environ.get("HOME", str(pathlib.Path.home())))
        cargo_home = pathlib.Path(os.environ.get("CARGO_HOME", real_home / ".cargo"))
    cargo_home = cargo_home.resolve()
    candidates = {cargo_home / "config", cargo_home / "config.toml"}
    current = root
    while True:
        candidates.add(current / ".cargo" / "config")
        candidates.add(current / ".cargo" / "config.toml")
        if current.parent == current:
            break
        current = current.parent
    project = []
    external = []
    for path in sorted(path for path in candidates if path.is_file()):
        try:
            relative = path.relative_to(root)
        except ValueError:
            external.append(str(path))
            continue
        data = path.read_bytes()
        project.append(
            {
                "path": relative.as_posix(),
                "size": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
            }
        )
    if external:
        raise DiscoveryError(
            "external Cargo configuration is forbidden: " + ", ".join(external)
        )
    return {"external": "ABSENT", "project": project}


def manifest_payload(
    tests: list[dict[str, str]],
    targets: list[dict[str, str]],
    cargo_args: list[str] | None = None,
) -> dict[str, Any]:
    counts = {lane: 0 for lane in ("correctness", "package", "performance", "ignored")}
    isolation_counts = {kind: 0 for kind in ("process", "target")}
    for row in tests:
        counts[row["lane"]] += 1
        isolation_counts[row["isolation"]] += 1
    return {
        "schema": SCHEMA,
        "cargo_args": CARGO_ARGS if cargo_args is None else cargo_args,
        "cargo_configuration": cargo_configuration_closure(),
        "toolchain": toolchain_identity(),
        "counts": counts,
        "isolation_counts": isolation_counts,
        "package_fixtures": package_fixture_rows(),
        "targets": targets,
        "tests": tests,
    }


def cargo_build_environment(target_dir: pathlib.Path) -> dict[str, str]:
    cargo = shutil.which("cargo")
    rustc = shutil.which("rustc")
    if cargo is None or rustc is None:
        raise DiscoveryError("cargo and rustc must be available before test discovery")
    sysroot = subprocess.run(
        [rustc, "--print", "sysroot"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    home = target_dir / "discovery-home"
    for path in (home, home / "config", home / "cache", home / "data"):
        if path.is_symlink():
            raise DiscoveryError("unexpected symbolic link in Cargo discovery home")
        path.mkdir(parents=True, exist_ok=True)
    real_home = pathlib.Path(os.environ.get("HOME", str(pathlib.Path.home())))
    cargo_home = pathlib.Path(os.environ.get("CARGO_HOME", real_home / ".cargo"))
    cargo_configuration_closure(cargo_home=cargo_home)
    environment = {
        "PATH": f"{sysroot}/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(home / "config"),
        "XDG_CACHE_HOME": str(home / "cache"),
        "XDG_DATA_HOME": str(home / "data"),
        "CARGO_HOME": str(cargo_home),
        "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", str(real_home / ".rustup")),
        "CARGO_TARGET_DIR": str(target_dir),
        "CARGO_NET_OFFLINE": "true",
        "CARGO_INCREMENTAL": "0",
        "RUSTC": f"{sysroot}/bin/rustc",
        "RUSTDOC": f"{sysroot}/bin/rustdoc",
        "LANG": "C.UTF-8",
        "LC_ALL": "C.UTF-8",
        "TZ": "UTC",
        "TMPDIR": "/tmp",
    }
    for name in (
        "CARGO_BUILD_JOBS",
        "RUST_TEST_THREADS",
        "LAY_RESOURCE_GUARD_ACTIVE",
        "LAY_RESOURCE_LEASE_HELD",
        "LAY_RESOURCE_PROFILE",
    ):
        if name in os.environ:
            environment[name] = os.environ[name]
    return environment


def cargo_sandbox_command(
    command: list[str], target_dir: pathlib.Path, *, budget: pathlib.Path | None = None
) -> list[str]:
    bubblewrap = shutil.which("bwrap")
    if bubblewrap is None:
        raise DiscoveryError("bubblewrap is required for hermetic Cargo discovery")
    return [
        bubblewrap,
        "--die-with-parent",
        "--new-session",
        "--unshare-net",
        "--unshare-ipc",
        "--unshare-pid",
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/run",
        "--tmpfs",
        "/tmp",
        *source_mount(ROOT),
        # The guard must see the whole budget, including the caller's debug
        # profile. Only the private child may be modified by Cargo.
        *(["--ro-bind", str(budget), str(budget)] if budget is not None else []),
        "--bind",
        str(target_dir),
        str(target_dir),
        "--chdir",
        str(sandbox_root(ROOT)),
        *command,
    ]


def focused_cargo_args(requested_targets: set[str]) -> list[str]:
    if not requested_targets:
        raise DiscoveryError("focused discovery requires at least one target")
    args = [
        "test",
        "--locked",
        "--offline",
        "--features",
        "research-tools",
        "--no-run",
    ]
    selectors = {
        "bin": "--bin",
        "test": "--test",
        "example": "--example",
        "bench": "--bench",
    }
    for identity in sorted(requested_targets):
        kind, separator, name = identity.partition(":")
        if not separator or not name:
            raise DiscoveryError(f"invalid Cargo target identity: {identity!r}")
        if kind == "lib":
            if identity != "lib:lay":
                raise DiscoveryError(f"unexpected library target: {identity!r}")
            args.append("--lib")
            continue
        selector = selectors.get(kind)
        if selector is None:
            raise DiscoveryError(f"unsupported focused target kind: {identity!r}")
        if name.startswith("-") or not all(
            character.isalnum() or character in "_-" for character in name
        ):
            raise DiscoveryError(f"invalid Cargo target identity: {identity!r}")
        args.extend((selector, name))
    return args


def build_directory(root: pathlib.Path, target: pathlib.Path) -> pathlib.Path:
    """Keep discovery separate from ordinary Cargo and other source mounts."""
    directory = root.resolve(strict=True)
    identity = directory.stat()
    label = hashlib.sha256(b"test-v1\0" + os.fsencode(sandbox_root(root)) + b"\0")
    label.update(os.fsencode(directory) + f":{identity.st_dev}:{identity.st_ino}".encode())
    private = target / ("lay-source-" + label.hexdigest()[:24])
    build = private / "cargo"
    if private.is_symlink() or build.is_symlink():
        raise OSError("unexpected symbolic link in the Cargo test cache")
    return build


def _private_build(target: pathlib.Path) -> pathlib.Path:
    """Claim an empty directory once. Never adopt a pre-existing Cargo profile."""
    build = build_directory(ROOT, target)
    # Cargo must create its own target directory and CACHEDIR.TAG.
    private = build.parent
    owner = private / ".lay-test-owner-v1"
    try:
        private.mkdir(mode=0o700)
    except FileExistsError:
        created = False
    else:
        created = True
    info = private.stat()
    expected = f"{private.name}:{info.st_dev}:{info.st_ino}".encode("ascii")
    if created:
        with owner.open("xb") as receipt:
            receipt.write(expected)
    elif (info.st_uid != os.getuid() or info.st_mode & 0o022 or owner.is_symlink() or not owner.is_file()
          or owner.stat().st_size != len(expected) or owner.read_bytes() != expected):
        raise DiscoveryError("unowned Cargo discovery directory")
    return build


def cargo_discovery(
    target_dir: pathlib.Path,
    requested_targets: set[str] | None = None,
) -> tuple[dict[str, Any], list[dict[str, str]]]:
    cargo_args = (
        CARGO_ARGS
        if requested_targets is None
        else focused_cargo_args(requested_targets)
    )
    target_dir = target_dir.resolve()
    target_dir.mkdir(parents=True, exist_ok=True)
    descriptor = os.open(target_dir, os.O_DIRECTORY | os.O_RDONLY)
    try:
        try:
            fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise DiscoveryError("Cargo discovery directory busy") from error
        artifacts, stamp, binding = _prepare_tests(target_dir, cargo_args)
        tests, targets = discover_from_artifacts(artifacts, requested_targets)
        payload = manifest_payload(tests, targets, cargo_args)
        with stamp.open("xb") as receipt:
            receipt.write(binding)
        return payload, artifacts
    finally:
        os.close(descriptor)


def _prepare_tests(
    target_dir: pathlib.Path, cargo_args: list[str]
) -> tuple[list[dict[str, str]], pathlib.Path, bytes]:
    # reuse already imports discovery for mirror identity. Use its delivered
    # inventory here too, before even --list can execute an old program.
    from .reuse import source_content

    build = _private_build(target_dir)
    profile = build / "debug"
    stamp = profile / ".lay-test-source-v1"
    environment = cargo_build_environment(build.parent)
    environment["CARGO_TARGET_DIR"] = str(target_dir)
    guard = str(sandbox_root(ROOT) / "scripts" / "cargo-guard.sh")
    location = ["--target-dir", str(build)]
    before = source_content(ROOT)
    binding = before[1].encode("ascii")
    if profile.is_symlink() or stamp.is_symlink():
        raise DiscoveryError("unexpected symbolic link in Cargo test profile")
    trusted = stamp.is_file() and stamp.stat().st_size == len(binding) and stamp.read_bytes() == binding
    # Consume before mutation. Failed/interrupted builds cannot bless the
    # previous source again, even if the caller switches back to it.
    stamp.unlink(missing_ok=True)
    if not trusted and profile.exists():
        clean = [guard, "clean", "--offline", "--locked", "--profile", "test", "-p", "lay"]
        if (ROOT / "vendor/zbus_utils/Cargo.toml").is_file():
            clean.extend(["-p", "zbus_utils"])
        result = subprocess.run(cargo_sandbox_command(clean + location, build.parent, budget=target_dir),
                                cwd=ROOT, env=environment, check=False)
        if result.returncode:
            raise DiscoveryError(f"Cargo test preparation exited {result.returncode}")

    with tempfile.NamedTemporaryFile(prefix="lay-test-discovery-", suffix=".jsonl") as output:
        command = [guard, *cargo_args, *location, "--message-format=json"]
        completed = subprocess.run(
            cargo_sandbox_command(command, build.parent, budget=target_dir),
            cwd=ROOT,
            env=environment,
            stdout=output,
            check=False,
        )
        output.flush()
        if completed.returncode != 0:
            raise DiscoveryError(cargo_failure_message(
                pathlib.Path(output.name), f"Cargo test discovery exited {completed.returncode}"
            ))
        artifacts = parse_cargo_artifacts(pathlib.Path(output.name), require_rebuilt=not trusted)
    if source_content(ROOT) != before:
        raise DiscoveryError("source changed during Cargo test discovery")
    for row in artifacts:
        if not pathlib.Path(row["executable"]).resolve(strict=True).is_relative_to(profile):
            raise DiscoveryError("Cargo test executable outside private profile")
    return artifacts, stamp, binding
