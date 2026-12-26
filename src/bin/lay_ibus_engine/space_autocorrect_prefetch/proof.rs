use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::engine::{InputFrameIdentity, LayIbusEngine};
use crate::output::{AtomicEffectBuilder, AtomicProposal, EngineOutput, PROPOSAL_FRAME_READY};
use lay::config::LayConfig;

fn exact_config() -> LayConfig {
    LayConfig {
        auto_replace: true,
        auto_switch_layout: true,
        text_backend: "ime".to_string(),
        ..LayConfig::default()
    }
}

fn identity(
    path: &str,
    focus: &str,
    epoch: u64,
    tail: &str,
    config: &LayConfig,
) -> InputFrameIdentity {
    identity_for_layout(path, focus, epoch, tail, false, config)
}

fn identity_for_layout(
    path: &str,
    focus: &str,
    epoch: u64,
    tail: &str,
    layout_is_ru: bool,
    config: &LayConfig,
) -> InputFrameIdentity {
    let token = tail.split_whitespace().last().unwrap_or_default();
    let context = tail.strip_suffix(token).unwrap_or_default();
    InputFrameIdentity::new(
        path.to_string(),
        Some(focus.to_string()),
        epoch,
        tail.to_string(),
        context.to_string(),
        token.to_string(),
        true,
        layout_is_ru,
        config,
    )
}

fn worker_with_terminal(identity: InputFrameIdentity, generation: u64) -> Worker {
    let material_generation = lay::nanda_wave::candidate_material_generation();
    Worker {
        state: Arc::new((
            Mutex::new(WorkerState {
                generation,
                slot: Some(PreparedDecisionSlot {
                    boundary_completion: None,
                    identity,
                    request_generation: generation,
                    material_generation,
                    full: FullSlotState::Terminal(PreparedFullOutcome::NoApply {
                        stage: PreparedNoApplyStage::Rank,
                        decision_us: 1,
                    }),
                    exact: ExactSlotState::Absent,
                }),
                desired: None,
            }),
            Condvar::new(),
        )),
        latest_request_generation: Arc::new(AtomicU64::new(generation)),
        producer: Producer::DrivenByTest,
        active: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(AtomicBool::new(false)),
    }
}

fn managed_engine(path: &str, token: &str) -> LayIbusEngine {
    managed_engine_with_layout(path, token, false)
}

fn managed_engine_with_layout(path: &str, token: &str, layout_is_ru: bool) -> LayIbusEngine {
    let mut engine = LayIbusEngine::new(
        path.to_string(),
        Arc::new(Mutex::new(Default::default())),
        layout_is_ru,
        true,
        exact_config(),
    );
    assert!(engine.bind_focus_path());
    engine.client_context.surrounding_text_supported = true;
    for character in token.chars() {
        engine.push_tail_char(character);
    }
    engine
}

#[test]
fn v28_ru_to_en_exact_lease_reaches_the_existing_space_mutation_owner() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut engine = managed_engine_with_layout("/engine/reverse-exact", "Згыр", true);
    let frame = engine
        .capture_input_frame_identity()
        .expect("reverse exact frame");
    let lease = exact_lease(&frame, &engine.config, 81);
    let proposal = render_lookup(&mut engine, &frame, SpaceAutocorrectLookup::Ready(lease));

    assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
    assert_eq!(committed_texts(&proposal), ["Push "]);
    assert_eq!(engine.committed_tail.buffer, "Push ");
}

fn exact_lease(
    identity: &InputFrameIdentity,
    config: &LayConfig,
    generation: u64,
) -> PreparedCorrectionLease {
    let material_generation = lay::nanda_wave::candidate_material_generation();
    let prepared = prepare_inline_exact(&SpaceAutocorrectWork {
        identity: identity.clone(),
        config: config.clone(),
    })
    .expect("closed exact preparation");
    PreparedCorrectionLease {
        identity: identity.clone(),
        decision: prepared.decision.expect("closed exact decision"),
        decision_us: 1,
        worker_generation: generation,
        material_generation,
        kind: PreparedLeaseKind::ExactLayout,
        exact_certificate: Some(prepared.certificate),
    }
}

fn committed_texts(proposal: &AtomicProposal) -> Vec<String> {
    proposal
        .1
        .iter()
        .filter(|(tag, _)| *tag == 1)
        .map(|(_, value)| String::try_from(value.clone()).expect("CommitText string"))
        .collect()
}

fn render_lookup(
    engine: &mut LayIbusEngine,
    identity: &InputFrameIdentity,
    lookup: SpaceAutocorrectLookup,
) -> AtomicProposal {
    let mut builder = AtomicEffectBuilder::default();
    let handled = {
        let mut output = EngineOutput::atomic(&mut builder);
        let corrected = zbus::block_on(engine.autocorrect_committed_token_on_space(
            &mut output,
            identity,
            SpaceAutocorrectLookupReceipt {
                lookup,
                wait_us: 1,
                worker_generation: 23,
            },
        ))
        .expect("Space correction route");
        if !corrected {
            zbus::block_on(engine.commit_managed_passthrough_char(&mut output, ' ', 57))
                .expect("native managed Space");
        }
        true
    };
    builder.finish(handled)
}

#[test]
fn v27_race_fault_and_space_effect_matrix() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let config = exact_config();
    let current = identity("/engine/a", "focus-a", 17, "context ghbdtn", &config);

    let mut faults = Vec::new();
    macro_rules! fault {
        ($field:ident, $value:expr) => {{
            let mut changed = current.clone();
            changed.$field = $value;
            faults.push(changed);
        }};
    }
    fault!(path, "/engine/b".to_string());
    fault!(focus_receipt, Some("focus-b".to_string()));
    fault!(tail_epoch, 18);
    fault!(committed_tail, "context ghbdto".to_string());
    fault!(context_prefix, "other ".to_string());
    fault!(observed_token, "ghbdto".to_string());
    fault!(active_composition, false);
    fault!(active_layout_is_ru, true);
    fault!(
        factory_engine_profile,
        lay::exact_layout_authority::FactoryEngineProfile::Unknown
    );
    fault!(exact_authority_snapshot, None);
    fault!(output_capability_fingerprint, 1);
    fault!(frame_fingerprint, current.frame_fingerprint ^ 1);
    let mut changed_config = config.clone();
    changed_config.auto_replace = false;
    faults.push(identity(
        "/engine/a",
        "focus-a",
        17,
        "context ghbdtn",
        &changed_config,
    ));

    for stale in &faults {
        let worker = worker_with_terminal(current.clone(), 31);
        assert!(matches!(
            worker.take(stale).lookup,
            SpaceAutocorrectLookup::Stale
        ));
        assert!(matches!(
            worker.take(&current).lookup,
            SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank)
        ));
    }

    let worker = Arc::new(worker_with_terminal(current.clone(), 41));
    let lock = worker.state.0.lock().expect("test lock");
    let blocked = Arc::clone(&worker);
    let next = current.clone();
    let join = std::thread::spawn(move || {
        blocked.begin_request(&next, lay::nanda_wave::candidate_material_generation())
    });
    assert!(join.join().expect("nonblocking registration").is_none());
    drop(lock);
    assert!(matches!(
        worker.take(&current).lookup,
        SpaceAutocorrectLookup::Stale
    ));

    let poisoned = Arc::new(worker_with_terminal(current.clone(), 51));
    let poison_state = Arc::clone(&poisoned.state);
    assert!(std::thread::spawn(move || {
        let _guard = poison_state.0.lock().expect("poison lock");
        panic!("intentional V27 lock poison");
    })
    .join()
    .is_err());
    let poison_started = Instant::now();
    assert!(matches!(
        poisoned.take(&current).lookup,
        SpaceAutocorrectLookup::NotReady
    ));
    assert!(poison_started.elapsed() < Duration::from_millis(10));

    let publication = worker_with_terminal(current.clone(), 61);
    publication
        .latest_request_generation
        .store(0, Ordering::Release);
    let generation = publication
        .begin_request(&current, lay::nanda_wave::candidate_material_generation())
        .expect("new request");
    {
        let state = publication.state.0.lock().expect("publication state");
        let slot = state.slot.as_ref().expect("registered slot");
        assert!(matches!(slot.full, FullSlotState::Pending));
        assert!(matches!(slot.exact, ExactSlotState::Absent));
        assert!(state.desired.is_none());
    }
    let prepared = prepare_inline_exact(&SpaceAutocorrectWork {
        identity: current.clone(),
        config: config.clone(),
    })
    .expect("exact publication");
    assert!(publication.finish_request(
        generation,
        lay::nanda_wave::candidate_material_generation(),
        SpaceAutocorrectWork {
            identity: current.clone(),
            config: config.clone(),
        },
        prepared.decision,
        Some(prepared.certificate),
        1,
    ));
    {
        let state = publication.state.0.lock().expect("published state");
        let slot = state.slot.as_ref().expect("complete slot");
        assert!(matches!(slot.exact, ExactSlotState::Prepared(_)));
        assert!(state.desired.is_some());
    }

    for lookup in [
        SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank),
        SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Verifier),
        SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Infrastructure),
        SpaceAutocorrectLookup::NotReady,
        SpaceAutocorrectLookup::Stale,
    ] {
        let mut engine = managed_engine("/engine/fallback", "ghbdtn");
        let frame = engine
            .capture_input_frame_identity()
            .expect("fallback frame");
        let proposal = render_lookup(&mut engine, &frame, lookup);
        assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
        assert_eq!(committed_texts(&proposal), [" "]);
        assert!(engine.committed_tail.buffer.ends_with(' '));
        assert!(!engine.committed_tail.buffer.ends_with("  "));
    }

    let mut engine = managed_engine("/engine/exact", "ghbdtn");
    let frame = engine.capture_input_frame_identity().expect("exact frame");
    let lease = exact_lease(&frame, &engine.config, 71);
    let proposal = render_lookup(&mut engine, &frame, SpaceAutocorrectLookup::Ready(lease));
    assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
    assert_eq!(
        committed_texts(&proposal),
        ["\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} "]
    );
    assert_eq!(
        engine.committed_tail.buffer,
        "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} "
    );

    println!(
        "LAY_V27_SYSTEM_MATRIX identity_faults={} lock_contention=PASS lock_poison=PASS complete_publication=PASS fallback_space_cases=5 exact_space=PASS",
        faults.len()
    );
}

#[test]
fn space_consumer_does_not_invalidate_a_busy_current_request() {
    let config = exact_config();
    let frame = identity("/engine/space", "first", 17, "ghbdtn", &config);
    let other = identity("/engine/space", "second", 17, "ghbdtn", &config);
    let worker = worker_with_terminal(frame.clone(), 42);
    assert!(!worker.needs_space_preparation(&frame));
    assert!(worker.needs_space_preparation(&other));
    {
        let _held = worker.state.0.lock().expect("controlled contention");
        assert!(!worker.needs_space_preparation(&frame));
        assert!(!worker.needs_space_preparation(&other));
    }
    assert_eq!(worker.latest_request_generation.load(Ordering::Acquire), 42);
    assert!(matches!(
        worker.take(&other).lookup,
        SpaceAutocorrectLookup::Stale
    ));
    assert!(matches!(
        worker.take(&frame).lookup,
        SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank)
    ));
    assert!(worker.needs_space_preparation(&frame));

    let obsolete = worker_with_terminal(frame.clone(), 48);
    obsolete
        .latest_request_generation
        .store(49, Ordering::Release);
    assert!(obsolete.needs_space_preparation(&frame));
    assert!(matches!(
        obsolete.take(&frame).lookup,
        SpaceAutocorrectLookup::Stale
    ));
}

#[test]
fn equal_slot_reuse_rechecks_material_generation_under_the_slot_lock() {
    let config = exact_config();
    let current = identity("/engine/material-recheck", "focus", 17, "ghbdtn", &config);
    let worker = worker_with_terminal(current.clone(), 71);
    let old_material_generation = lay::nanda_wave::candidate_material_generation();
    let new_material_generation = next_generation(old_material_generation);
    let mut reads = [old_material_generation, new_material_generation].into_iter();

    let registration = worker.begin_schedule_request_with_material(&current, || {
        reads
            .next()
            .expect("two controlled material-generation reads")
    });
    assert!(matches!(
        registration,
        ScheduleRegistration::Registered {
            material_generation,
            ..
        } if material_generation == new_material_generation
    ));
    let state = worker.state.0.lock().expect("material recheck slot");
    let slot = state.slot.as_ref().expect("replacement slot");
    assert_eq!(slot.identity, current);
    assert_eq!(slot.material_generation, new_material_generation);
    assert!(matches!(slot.full, FullSlotState::Pending));
}

const PREFETCH_PROOF_MATERIAL: u64 = 7;

fn register_prefetch_request(worker: &Worker, frame: &InputFrameIdentity) -> u64 {
    let ScheduleRegistration::Registered {
        worker_generation,
        material_generation: PREFETCH_PROOF_MATERIAL,
    } = worker.begin_schedule_request_with_material(frame, || PREFETCH_PROOF_MATERIAL)
    else {
        panic!("the frame must register a request for preparation");
    };
    worker_generation
}

fn finish_prefetch_request(
    worker: &Worker,
    generation: u64,
    frame: &InputFrameIdentity,
    config: &LayConfig,
) -> bool {
    worker.finish_request(
        generation,
        PREFETCH_PROOF_MATERIAL,
        SpaceAutocorrectWork {
            identity: frame.clone(),
            config: config.clone(),
        },
        None,
        None,
        0,
    )
}

#[test]
fn td351_contended_publication_allows_retry_for_same_frame() {
    let config = exact_config();
    let path = "/engine/prefetch-retry";
    let prior = identity(path, "focus", 16, "ghbdt", &config);
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    let worker = worker_with_terminal(prior, 41);
    let generation = register_prefetch_request(&worker, &frame);

    {
        let state = worker.state.0.lock().expect("controlled publication lock");
        assert!(!finish_prefetch_request(
            &worker, generation, &frame, &config
        ));
        assert!(state.desired.is_none());
    }

    let retry = register_prefetch_request(&worker, &frame);
    assert_ne!(retry, generation);
    assert!(finish_prefetch_request(&worker, retry, &frame, &config));

    let state = worker.state.0.lock().expect("retry publication");
    let desired = state.desired.as_ref().expect("retry must queue work");
    assert_eq!(desired.worker_generation, retry);
    assert_eq!(desired.work.identity, frame);
}

#[test]
fn td351_published_pending_request_reuses_its_work() {
    let config = exact_config();
    let frame = identity("/engine/prefetch-reuse", "focus", 17, "првиет", &config);
    let worker = pending_worker(frame.clone(), 51);
    let generation = worker
        .begin_request(&frame, PREFETCH_PROOF_MATERIAL)
        .expect("reserve the pending request");
    assert!(finish_prefetch_request(
        &worker, generation, &frame, &config
    ));

    assert!(matches!(
        worker.begin_schedule_request_with_material(&frame, || PREFETCH_PROOF_MATERIAL),
        ScheduleRegistration::Reused
    ));
    let state = worker.state.0.lock().expect("published pending request");
    let desired = state
        .desired
        .as_ref()
        .expect("original work remains queued");
    assert_eq!(desired.worker_generation, generation);
    assert_eq!(desired.work.identity, frame);
}

#[test]
fn td351_contended_older_publication_keeps_successor() {
    let config = exact_config();
    let path = "/engine/prefetch-successor";
    let older = identity(path, "focus-a", 16, "ghbdtn", &config);
    let newer = identity(path, "focus-b", 17, "ghbdtn", &config);
    let worker = pending_worker(older.clone(), 61);
    let older_generation = worker
        .begin_request(&older, PREFETCH_PROOF_MATERIAL)
        .expect("reserve the older request");
    let newer_generation = register_prefetch_request(&worker, &newer);
    assert!(finish_prefetch_request(
        &worker,
        newer_generation,
        &newer,
        &config,
    ));

    {
        let state = worker.state.0.lock().expect("controlled publication lock");
        // Cover the CAS after an older publisher has already read its generation.
        assert!(!try_retire_generation(
            &worker.latest_request_generation,
            older_generation
        ));
        assert!(!finish_prefetch_request(
            &worker,
            older_generation,
            &older,
            &config,
        ));
        let desired = state.desired.as_ref().expect("successor keeps its work");
        assert_eq!(desired.worker_generation, newer_generation);
        assert_eq!(desired.work.identity, newer);
    }
    assert!(matches!(
        worker.begin_schedule_request_with_material(&newer, || PREFETCH_PROOF_MATERIAL),
        ScheduleRegistration::Reused
    ));
}

fn percentile(samples: &mut [u128], numerator: usize, denominator: usize) -> u128 {
    samples.sort_unstable();
    let index = samples
        .len()
        .saturating_mul(numerator)
        .div_ceil(denominator)
        .saturating_sub(1)
        .min(samples.len().saturating_sub(1));
    samples[index]
}

fn pending_worker(identity: InputFrameIdentity, generation: u64) -> Worker {
    let material_generation = lay::nanda_wave::candidate_material_generation();
    Worker {
        state: Arc::new((
            Mutex::new(WorkerState {
                generation,
                slot: Some(PreparedDecisionSlot {
                    boundary_completion: None,
                    identity,
                    request_generation: generation,
                    material_generation,
                    full: FullSlotState::Pending,
                    exact: ExactSlotState::Absent,
                }),
                desired: None,
            }),
            Condvar::new(),
        )),
        latest_request_generation: Arc::new(AtomicU64::new(generation)),
        producer: Producer::DrivenByTest,
        active: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(AtomicBool::new(false)),
    }
}

#[test]
fn v27_component_latency_denominators() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let config = exact_config();
    let miss = identity("/latency/miss", "focus", 1, "hello", &config);
    let hit = identity("/latency/hit", "focus", 1, "ghbdtn", &config);
    let stale = DesiredWork {
        worker_generation: 1,
        material_generation: lay::nanda_wave::candidate_material_generation(),
        work: SpaceAutocorrectWork {
            identity: identity("/latency/stale", "focus", 1, "raobae", &config),
            config: config.clone(),
        },
        exact_certificate: None,
        enqueued_at: None,
    };
    let _ = evaluate_full(&stale, Instant::now(), &|| true);

    let running = Arc::new(AtomicBool::new(true));
    let ready = Arc::new(Barrier::new(2));
    let worker_running = Arc::clone(&running);
    let worker_ready = Arc::clone(&ready);
    let busy = std::thread::spawn(move || {
        worker_ready.wait();
        while worker_running.load(Ordering::Acquire) {
            std::hint::black_box(evaluate_full(&stale, Instant::now(), &|| true));
        }
    });
    ready.wait();

    let samples = std::env::var("LAY_V27_LATENCY_SAMPLES")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(2_048)
        .max(256);
    let schedule_worker = Worker {
        state: Arc::new((Mutex::new(WorkerState::default()), Condvar::new())),
        latest_request_generation: Arc::new(AtomicU64::new(0)),
        producer: Producer::DrivenByTest,
        active: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(AtomicBool::new(false)),
    };
    for frame in [&miss, &hit] {
        for _ in 0..64 {
            schedule_worker.schedule(SpaceAutocorrectWork {
                identity: frame.clone(),
                config: config.clone(),
            });
        }
    }

    let mut miss_us = Vec::with_capacity(samples);
    let mut hit_us = Vec::with_capacity(samples);
    for _ in 0..samples {
        let started = Instant::now();
        schedule_worker.schedule(SpaceAutocorrectWork {
            identity: miss.clone(),
            config: config.clone(),
        });
        miss_us.push(started.elapsed().as_micros());

        let started = Instant::now();
        schedule_worker.schedule(SpaceAutocorrectWork {
            identity: hit.clone(),
            config: config.clone(),
        });
        hit_us.push(started.elapsed().as_micros());
    }

    let mut lookup_us = Vec::with_capacity(samples);
    let lookup_worker = Worker {
        state: Arc::new((Mutex::new(WorkerState::default()), Condvar::new())),
        latest_request_generation: Arc::new(AtomicU64::new(0)),
        producer: Producer::DrivenByTest,
        active: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(AtomicBool::new(false)),
    };
    for _ in 0..samples {
        lookup_worker.schedule(SpaceAutocorrectWork {
            identity: hit.clone(),
            config: config.clone(),
        });
        let receipt = lookup_worker.take(&hit);
        assert!(matches!(receipt.lookup, SpaceAutocorrectLookup::Ready(_)));
        lookup_us.push(receipt.wait_us);
    }

    let wait_samples = (samples / 16).max(64);
    let mut timeout_us = Vec::with_capacity(wait_samples);
    let mut completion_us = Vec::with_capacity(wait_samples);
    for generation in 1..=wait_samples as u64 {
        let worker = pending_worker(miss.clone(), generation);
        let receipt = worker.take(&miss);
        assert!(matches!(receipt.lookup, SpaceAutocorrectLookup::NotReady));
        timeout_us.push(receipt.wait_us);

        let worker = pending_worker(miss.clone(), generation + wait_samples as u64);
        let state = Arc::clone(&worker.state);
        let publisher = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_micros(250));
            let (lock, wake) = &*state;
            let mut state = lock.lock().expect("completion state");
            let slot = state.slot.as_mut().expect("pending slot");
            slot.full = FullSlotState::Terminal(PreparedFullOutcome::NoApply {
                stage: PreparedNoApplyStage::Rank,
                decision_us: 1,
            });
            wake.notify_all();
        });
        let receipt = worker.take(&miss);
        publisher.join().expect("completion publisher");
        assert!(matches!(
            receipt.lookup,
            SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank)
        ));
        completion_us.push(receipt.wait_us);
    }

    running.store(false, Ordering::Release);
    busy.join().expect("busy stale full worker");

    let miss_p99 = percentile(&mut miss_us, 99, 100);
    let hit_p99 = percentile(&mut hit_us, 99, 100);
    let lookup_p99 = percentile(&mut lookup_us, 99, 100);
    let timeout_p99 = percentile(&mut timeout_us, 99, 100);
    let completion_p99 = percentile(&mut completion_us, 99, 100);
    let full_wait_p99 = timeout_p99.max(completion_p99);
    println!(
        "LAY_V27_COMPONENT_LATENCY printable_miss_n={} printable_miss_p99_us={} printable_hit_n={} printable_hit_p99_us={} space_exact_lookup_n={} space_exact_lookup_p99_us={} space_full_timeout_n={} space_full_timeout_p99_us={} space_full_completion_n={} space_full_completion_p99_us={} space_full_wait_p99_us={} busy_stale_full_worker=true",
        miss_us.len(),
        miss_p99,
        hit_us.len(),
        hit_p99,
        lookup_us.len(),
        lookup_p99,
        timeout_us.len(),
        timeout_p99,
        completion_us.len(),
        completion_p99,
        full_wait_p99,
    );

    assert!(miss_p99 <= 250, "printable exact miss p99 {miss_p99}us");
    assert!(hit_p99 <= 2_000, "printable exact hit p99 {hit_p99}us");
    assert!(lookup_p99 <= 1_000, "Space exact lookup p99 {lookup_p99}us");
    assert!(
        full_wait_p99 <= 4_000,
        "Space full wait p99 {full_wait_p99}us"
    );
}

pub(crate) fn install_exact_lease(identity: &InputFrameIdentity, config: &LayConfig) {
    install_exact_lease_with_material_generation(
        identity,
        config,
        lay::nanda_wave::candidate_material_generation(),
    );
}

pub(crate) fn install_full_lease(identity: &InputFrameIdentity, config: &LayConfig) {
    initialize();
    let material_generation = lay::nanda_wave::candidate_material_generation();
    let worker = worker_for_schedule(&identity.path).expect("path prefetch worker");
    let generation =
        reserve_generation(&worker.latest_request_generation).expect("running proof lane");
    let desired = DesiredWork {
        worker_generation: generation,
        material_generation,
        work: SpaceAutocorrectWork {
            identity: identity.clone(),
            config: config.clone(),
        },
        exact_certificate: None,
        enqueued_at: None,
    };
    let (outcome, telemetry) =
        evaluate_full(&desired, Instant::now(), &|| true).expect("uncancelled proof computation");
    if let PreparedFullOutcome::NoApply { stage, .. } = &outcome {
        panic!("proof fixture requires an authorized full correction: {stage:?}, {telemetry:?}");
    }
    let (lock, wake) = &*worker.state;
    let mut state = lock.lock().expect("global proof slot");
    state.generation = generation;
    state.slot = Some(PreparedDecisionSlot {
        boundary_completion: None,
        identity: identity.clone(),
        request_generation: generation,
        material_generation,
        full: FullSlotState::Terminal(outcome),
        exact: ExactSlotState::Absent,
    });
    state.desired = None;
    wake.notify_all();
}

pub(crate) fn has_current_slot(identity: &InputFrameIdentity) -> bool {
    let Some(worker) = existing_worker(&identity.path) else {
        return false;
    };
    let Ok(state) = worker.state.0.lock() else {
        return false;
    };
    state.slot.as_ref().is_some_and(|slot| {
        slot.identity == *identity
            && slot.request_generation == state.generation
            && slot.request_generation == worker.latest_request_generation.load(Ordering::Acquire)
            && slot.material_generation == lay::nanda_wave::candidate_material_generation()
    })
}

pub(crate) fn has_current_exact_slot(identity: &InputFrameIdentity) -> bool {
    let Some(worker) = existing_worker(&identity.path) else {
        return false;
    };
    let Ok(state) = worker.state.0.lock() else {
        return false;
    };
    state.slot.as_ref().is_some_and(|slot| {
        slot.identity == *identity
            && slot.request_generation == state.generation
            && slot.request_generation == worker.latest_request_generation.load(Ordering::Acquire)
            && slot.material_generation == lay::nanda_wave::candidate_material_generation()
            && matches!(slot.exact, ExactSlotState::Prepared(_))
    })
}

pub(crate) fn hold_full_lease(
    identity: &InputFrameIdentity,
    config: &LayConfig,
) -> PreparedCorrectionLease {
    install_full_lease(identity, config);
    let SpaceAutocorrectLookup::Ready(mut lease) =
        take_with_budget(identity, Duration::ZERO).lookup
    else {
        panic!("full proof lease");
    };
    let worker = existing_worker(&identity.path).unwrap();
    let generation =
        reserve_generation(&worker.latest_request_generation).expect("running proof lane");
    lease.worker_generation = generation;
    let mut state = worker.state.0.lock().unwrap();
    state.generation = generation;
    state.slot = Some(PreparedDecisionSlot {
        identity: identity.clone(),
        request_generation: generation,
        material_generation: lease.material_generation,
        full: FullSlotState::Pending,
        exact: ExactSlotState::Absent,
        boundary_completion: None,
    });
    state.desired = None;
    lease
}

pub(crate) fn publish_held_full_lease(lease: PreparedCorrectionLease) -> bool {
    publish_held_outcome(lease, false)
}

pub(crate) fn publish_held_no_apply(lease: PreparedCorrectionLease) -> bool {
    publish_held_outcome(lease, true)
}

fn publish_held_outcome(lease: PreparedCorrectionLease, no_apply: bool) -> bool {
    let Some(worker) = existing_worker(&lease.identity.path) else {
        return false;
    };
    publish_held_outcome_for(&worker, lease, no_apply)
}

fn publish_held_outcome_for(
    worker: &Worker,
    lease: PreparedCorrectionLease,
    no_apply: bool,
) -> bool {
    let mut state = worker.state.0.lock().unwrap();
    let current = state.generation;
    let generation = lease.worker_generation;
    let Some(slot) = state.slot.as_mut() else {
        return false;
    };
    if slot.identity != lease.identity
        || slot.request_generation != current
        || slot.request_generation != generation
        || !worker.request_is_current(generation)
        || slot.material_generation != lay::nanda_wave::candidate_material_generation()
    {
        return false;
    }
    slot.full = FullSlotState::Terminal(if no_apply {
        PreparedFullOutcome::NoApply {
            stage: PreparedNoApplyStage::Rank,
            decision_us: lease.decision_us,
        }
    } else {
        PreparedFullOutcome::Apply(lease)
    });
    // The test publishes outside the producer loop, which usually dispatches an early arm.
    if slot.boundary_completion.is_some() && !worker.signal_producer() {
        retire_slot(&mut state, &worker.latest_request_generation, generation);
        worker.state.1.notify_all();
        return false;
    }
    worker.state.1.notify_all();
    true
}

pub(crate) fn has_current_terminal_full_slot(identity: &InputFrameIdentity) -> bool {
    let Some(worker) = existing_worker(&identity.path) else {
        return false;
    };
    let Ok(state) = worker.state.0.lock() else {
        return false;
    };
    state.slot.as_ref().is_some_and(|slot| {
        slot.identity == *identity
            && slot.request_generation == state.generation
            && slot.request_generation == worker.latest_request_generation.load(Ordering::Acquire)
            && slot.material_generation == lay::nanda_wave::candidate_material_generation()
            && matches!(slot.full, FullSlotState::Terminal(_))
    })
}

pub(crate) fn install_exact_lease_with_material_generation(
    identity: &InputFrameIdentity,
    config: &LayConfig,
    material_generation: u64,
) {
    initialize();
    let worker = worker_for_schedule(&identity.path).expect("path prefetch worker");
    let generation =
        reserve_generation(&worker.latest_request_generation).expect("running proof lane");
    let mut lease = exact_lease(identity, config, generation);
    lease.material_generation = material_generation;
    let (lock, wake) = &*worker.state;
    let mut state = lock.lock().expect("global proof slot");
    state.generation = generation;
    state.slot = Some(PreparedDecisionSlot {
        boundary_completion: None,
        identity: identity.clone(),
        request_generation: generation,
        material_generation,
        full: FullSlotState::Pending,
        exact: ExactSlotState::Prepared(lease),
    });
    state.desired = None;
    wake.notify_all();
}

fn background_prefetch_fixture(frame: InputFrameIdentity) -> (Worker, Receiver<()>) {
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut worker = pending_worker(frame, 31);
    worker.producer = Producer::Background(sender);
    (worker, receiver)
}

#[test]
fn td353_dropped_worker_disconnects_before_receive() {
    let config = exact_config();
    let path = "/engine/prefetch-disconnect";
    let prior = identity(path, "focus", 16, "ghbdt", &config);
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    for queue_before_drop in [false, true] {
        let (worker, ready) = background_prefetch_fixture(prior.clone());
        if queue_before_drop {
            let generation = register_prefetch_request(&worker, &frame);
            assert!(finish_prefetch_request(
                &worker, generation, &frame, &config
            ));
        }
        let state = Arc::clone(&worker.state);
        let latest = Arc::clone(&worker.latest_request_generation);
        let stop = Arc::clone(&worker.stop);
        let active = Arc::clone(&worker.active);

        // Model the producer having observed a running lane before entering recv.
        assert!(!stop.load(Ordering::Acquire));
        drop(worker);
        assert!(stop.load(Ordering::Acquire));
        if !queue_before_drop {
            assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        }

        run_worker(Arc::clone(&state), latest, stop, ready, Arc::clone(&active));
        let state = state.0.lock().expect("retired worker state");
        assert_eq!(state.desired.is_some(), queue_before_drop);
        assert!(!active.load(Ordering::Acquire));
    }
}

#[test]
fn td353_publication_signals_once_and_rejects_a_closed_receiver() {
    let config = exact_config();
    let path = "/engine/prefetch-notification";
    let prior = identity(path, "focus", 15, "ghbd", &config);
    let first = identity(path, "focus", 16, "ghbdt", &config);
    let second = identity(path, "focus", 17, "ghbdtn", &config);
    let third = identity(path, "focus", 18, "ghbdtns", &config);
    let (worker, ready) = background_prefetch_fixture(prior);

    let first_generation = register_prefetch_request(&worker, &first);
    assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert!(finish_prefetch_request(
        &worker,
        first_generation,
        &first,
        &config
    ));
    let second_generation = register_prefetch_request(&worker, &second);
    assert!(finish_prefetch_request(
        &worker,
        second_generation,
        &second,
        &config
    ));

    // Both publications precede the producer. One notification covers the latest job.
    assert_eq!(ready.try_recv(), Ok(()));
    assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Empty));
    {
        let state = worker.state.0.lock().expect("queued work");
        let desired = state
            .desired
            .as_ref()
            .expect("second publication reaches the producer");
        assert_eq!(desired.worker_generation, second_generation);
        assert_eq!(desired.work.identity, second);
    }

    drop(ready);
    let failed = register_prefetch_request(&worker, &third);
    assert!(!finish_prefetch_request(&worker, failed, &third, &config));
    {
        let state = worker.state.0.lock().expect("closed producer state");
        assert!(state.desired.is_none());
        assert!(state.slot.is_none());
    }
    assert!(matches!(
        worker.begin_schedule_request_with_material(&third, || PREFETCH_PROOF_MATERIAL),
        ScheduleRegistration::Unavailable
    ));
}

fn insert_terminal_prefetch_lane(
    pool: &mut WorkerPool,
    frame: &InputFrameIdentity,
    generation: u64,
) {
    pool.clock = next_generation(pool.clock);
    let lane = WorkerLane {
        worker: Arc::new(worker_with_terminal(frame.clone(), generation)),
        last_used: pool.clock,
    };
    assert!(pool.lanes.insert(frame.path.clone(), lane).is_none());
}

#[test]
fn td354_idle_worker_is_hidden_until_fresh_schedule() {
    let config = exact_config();
    let path = "/engine/prefetch-idle-reuse";
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    let mut pool = WorkerPool::default();
    let retired_generation = 41;
    insert_terminal_prefetch_lane(&mut pool, &frame, retired_generation);
    let original = Arc::downgrade(&pool.lanes[path].worker);

    pool.invalidate_path(path);
    assert!(pool.existing_lane(path).is_none());
    assert_eq!(original.strong_count(), 1);

    let worker = pool.lane(path);
    assert!(Arc::ptr_eq(
        &worker,
        &original.upgrade().expect("idle worker retained")
    ));
    assert!(matches!(
        worker.take_with_budget(&frame, Duration::ZERO).lookup,
        SpaceAutocorrectLookup::NotReady
    ));
    {
        let state = worker.state.0.lock().expect("reused worker is empty");
        assert!(state.slot.is_none());
        assert!(state.desired.is_none());
    }

    let generation = register_prefetch_request(&worker, &frame);
    assert_ne!(generation, retired_generation);
    assert!(!finish_prefetch_request(
        &worker,
        retired_generation,
        &frame,
        &config
    ));
    assert!(finish_prefetch_request(
        &worker, generation, &frame, &config
    ));
}

#[test]
fn td354_busy_or_shared_lane_is_removed_before_rescheduling() {
    let config = exact_config();
    let busy = identity(
        "/engine/prefetch-active-task",
        "focus",
        17,
        "ghbdtn",
        &config,
    );
    let shared = identity(
        "/engine/prefetch-external-caller",
        "focus",
        17,
        "ghbdtn",
        &config,
    );
    let mut pool = WorkerPool::default();
    insert_terminal_prefetch_lane(&mut pool, &busy, 51);
    insert_terminal_prefetch_lane(&mut pool, &shared, 52);

    let worker = &pool.lanes[&busy.path].worker;
    let previous = Arc::downgrade(worker);
    let active = Arc::clone(&worker.active);
    let task = {
        let _state = worker.state.0.lock().expect("starting an active task");
        ActiveTask::enter(&active)
    };
    pool.invalidate_path(&busy.path);
    assert!(previous.upgrade().is_none());
    let replacement = pool.lane(&busy.path);
    assert!(active.load(Ordering::Acquire));
    assert_eq!(
        replacement
            .latest_request_generation
            .load(Ordering::Acquire),
        0
    );
    drop(task);

    let caller = pool
        .existing_lane(&shared.path)
        .expect("caller retains the worker");
    pool.invalidate_path(&shared.path);
    assert!(pool.existing_lane(&shared.path).is_none());
    let replacement = pool.lane(&shared.path);
    assert!(!Arc::ptr_eq(&caller, &replacement));
    assert!(caller
        .state
        .0
        .lock()
        .expect("old caller state")
        .slot
        .is_none());
}

#[test]
fn td354_pool_pressure_evicts_hidden_idle_before_oldest_active_lane() {
    let config = exact_config();
    let paths: Vec<_> = (0..MAX_PREFETCH_PATH_LANES)
        .map(|index| format!("/engine/prefetch-pressure-{index}"))
        .collect();
    let mut pool = WorkerPool::default();
    for path in &paths {
        let frame = identity(path, "focus", 17, "ghbdtn", &config);
        insert_terminal_prefetch_lane(&mut pool, &frame, 61);
    }
    let oldest = &pool.lanes[&paths[0]].worker;
    let oldest_visible = Arc::downgrade(oldest);
    let oldest_caller = Arc::clone(oldest);
    let active = Arc::clone(&oldest.active);
    let _task = {
        let _state = oldest.state.0.lock().expect("starting an active task");
        ActiveTask::enter(&active)
    };
    let newest_path = paths.last().expect("the pool has at least one lane");
    let newest_idle = Arc::downgrade(&pool.lanes[newest_path].worker);

    pool.invalidate_path(newest_path);
    assert!(pool.existing_lane(newest_path).is_none());
    assert!(newest_idle.upgrade().is_some());

    pool.lane("/engine/prefetch-pressure-overflow");
    assert_eq!(pool.lanes.len(), MAX_PREFETCH_PATH_LANES);
    assert!(newest_idle.upgrade().is_none());
    assert!(oldest_visible.upgrade().is_some());

    pool.lane("/engine/prefetch-pressure-second-overflow");
    assert!(oldest_caller.is_stopped());
    assert!(pool.existing_lane(&paths[0]).is_none());
}

#[test]
fn td355_contended_slot_does_not_hold_the_pool_on_retirement() {
    let path = "/engine/prefetch-contended-retire";
    let config = exact_config();
    let frame = identity(path, "a", 9, "ghbdtn", &config);
    let worker = Arc::new(worker_with_terminal(frame, 31));
    let mut pool = WorkerPool::default();
    pool.lanes.insert(
        path.to_owned(),
        WorkerLane {
            worker: Arc::clone(&worker),
            last_used: 1,
        },
    );
    let other = pool.lane("/engine/prefetch-other");
    let held = worker.state.0.lock().unwrap();
    let (begin, started) = mpsc::sync_channel(1);
    let (finish, retired) = mpsc::sync_channel(1);
    let task = std::thread::spawn(move || {
        begin.send(()).unwrap();
        pool.invalidate_path(path);
        finish.send(()).unwrap();
        pool
    });
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    let before_unlock = retired.recv_timeout(Duration::from_secs(2)).is_ok();
    let old = worker.latest_request_generation.load(Ordering::Acquire);
    drop(held);
    let mut pool = task.join().unwrap();
    assert!(
        before_unlock,
        "retiring a lane waited for the held slot lock"
    );
    assert_ne!(old, 31);
    assert!(pool.existing_lane(path).is_none());
    assert!(Arc::ptr_eq(
        &other,
        &pool.existing_lane("/engine/prefetch-other").unwrap()
    ));
    assert!(!Arc::ptr_eq(&worker, &pool.lane(path)));
}

#[test]
fn td354_disconnected_lane_is_replaced_and_can_publish() {
    let path = "/engine/prefetch_dead_lane";
    let config = exact_config();
    let prior = identity(path, "focus", 16, "ghbdt", &config);
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    let (worker, ready) = background_prefetch_fixture(prior);
    let mut pool = WorkerPool::default();
    let worker = Arc::new(worker);
    let original = Arc::downgrade(&worker);
    pool.lanes.insert(
        path.to_owned(),
        WorkerLane {
            worker: Arc::clone(&worker),
            last_used: 1,
        },
    );
    drop(ready);
    let generation = register_prefetch_request(&worker, &frame);
    assert!(!finish_prefetch_request(
        &worker, generation, &frame, &config
    ));
    drop(worker);

    assert!(pool.existing_lane(path).is_none());
    let replacement = pool.lane(path);
    assert!(original.upgrade().is_none());
    let generation = register_prefetch_request(&replacement, &frame);
    let mut config_for_no_apply = config;
    config_for_no_apply.auto_replace = !config_for_no_apply.auto_replace;
    assert!(finish_prefetch_request(
        &replacement,
        generation,
        &frame,
        &config_for_no_apply
    ));
}

#[test]
fn td355_registration_cannot_resurrect_a_retired_lane() {
    let path = "/engine/prefetch_retired_register";
    let config = exact_config();
    let prior = identity(path, "focus", 16, "ghbdt", &config);
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    let mut pool = WorkerPool::default();
    insert_terminal_prefetch_lane(&mut pool, &prior, 41);
    let worker = pool.existing_lane(path).expect("first lane");
    let mut revoked_generation = None;

    let registration = worker.begin_schedule_request_with_material(&frame, || {
        if revoked_generation.is_none() {
            pool.invalidate_path(path);
            revoked_generation = Some(worker.latest_request_generation.load(Ordering::Acquire));
        }
        PREFETCH_PROOF_MATERIAL
    });

    assert!(matches!(registration, ScheduleRegistration::Unavailable));
    assert!(pool.existing_lane(path).is_none());
    assert!(worker
        .begin_request(&frame, PREFETCH_PROOF_MATERIAL)
        .is_none());
    assert_eq!(
        Some(worker.latest_request_generation.load(Ordering::Acquire)),
        revoked_generation
    );
    assert!(!Arc::ptr_eq(&worker, &pool.lane(path)));
}

fn prefetch_boundary_peer() -> (zbus::Connection, zbus::Connection) {
    let (server, client) = std::os::unix::net::UnixStream::pair().expect("private socket pair");
    let (server, client) = zbus::block_on(futures_lite::future::zip(
        zbus::connection::Builder::unix_stream(server)
            .server(zbus::Guid::generate())
            .expect("private server identity")
            .p2p()
            .build(),
        zbus::connection::Builder::unix_stream(client).p2p().build(),
    ));
    (
        server.expect("private server connection"),
        client.expect("private client connection"),
    )
}

#[test]
fn td356_obsolete_boundary_notification_preserves_recreated_request() {
    let path = "/engine/prefetch_boundary_replaced";
    let frame = identity(path, "focus", 17, "ghbdtn", &exact_config());
    let material = lay::nanda_wave::candidate_material_generation();
    let old = worker_for_schedule(path).expect("first lane");
    let generation = old
        .begin_request(&frame, material)
        .expect("first generation");
    let (connection, _peer) = prefetch_boundary_peer();

    // Delivery has already detached from the first slot and has yet to find its engine.
    invalidate_path(path);
    let new = worker_for_schedule(path).expect("replacement lane");
    assert!(!Arc::ptr_eq(&old.state, &new.state));
    assert_eq!(new.begin_request(&frame, material), Some(generation));
    assert!(has_current_slot(&frame));

    zbus::block_on(notify_boundary_completion(
        connection.clone(),
        frame.clone(),
        generation,
        &old.state,
        &old.latest_request_generation,
    ));
    assert!(
        has_current_slot(&frame),
        "an obsolete notification retired the new lane's request"
    );

    let newer = new
        .begin_request(&frame, material)
        .expect("next request in the same lane");
    zbus::block_on(notify_boundary_completion(
        connection.clone(),
        frame.clone(),
        generation,
        &new.state,
        &new.latest_request_generation,
    ));
    assert!(
        has_current_slot(&frame),
        "cleanup retired a successor in the same lane"
    );

    zbus::block_on(notify_boundary_completion(
        connection,
        frame.clone(),
        newer,
        &new.state,
        &new.latest_request_generation,
    ));
    let cleared = !has_current_slot(&frame);
    invalidate_path(path);
    assert!(
        cleared,
        "the current notification must clear its own undeliverable result"
    );
}

#[test]
fn td353_held_outcome_signals_early_and_late_arm() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let config = exact_config();
    let frame = identity(
        "/engine/prefetch_boundary_arm",
        "focus",
        17,
        "context ghbdtn",
        &config,
    );
    let (connection, _peer) = prefetch_boundary_peer();
    for arm_first in [true, false] {
        let (worker, ready) = background_prefetch_fixture(frame.clone());
        let generation = worker.latest_request_generation.load(Ordering::Acquire);
        let lease = exact_lease(&frame, &config, generation);
        let arm =
            || assert!(worker.arm_boundary_completion(&frame, generation, connection.clone()));
        if arm_first {
            arm();
        }
        assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert!(publish_held_outcome_for(&worker, lease, true));
        if !arm_first {
            assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Empty));
            arm();
        }
        assert_eq!(ready.try_recv(), Ok(()));
        assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Empty));
    }
}

#[test]
fn td354_unexpected_producer_exit_marks_the_lane_stopped() {
    let frame = identity(
        "/engine/prefetch_producer_exit",
        "focus",
        17,
        "ghbdtn",
        &exact_config(),
    );
    let (worker, ready) = background_prefetch_fixture(frame);
    let poison_state = Arc::clone(&worker.state);
    assert!(std::thread::spawn(move || {
        let _held = poison_state.0.lock().unwrap();
        panic!("controlled producer slot poison");
    })
    .join()
    .is_err());
    assert!(worker.producer.signal());

    run_worker(
        Arc::clone(&worker.state),
        Arc::clone(&worker.latest_request_generation),
        Arc::clone(&worker.stop),
        ready,
        Arc::clone(&worker.active),
    );

    assert!(worker.is_stopped());
    assert!(worker.stop.load(Ordering::Acquire));
}

#[test]
fn td355_revocation_at_consumption_rejects_full_and_exact() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let config = exact_config();
    let path = "/engine/prefetch_terminal_revocation";
    let frame = identity(path, "focus", 17, "context ghbdtn", &config);
    let generation = 41;
    for exact in [false, true] {
        let mut pool = WorkerPool::default();
        insert_terminal_prefetch_lane(&mut pool, &frame, generation);
        let worker = pool.existing_lane(path).expect("first lane");
        let mut lease = exact_lease(&frame, &config, generation);
        let material = lease.material_generation;
        {
            let mut state = worker.state.0.lock().unwrap();
            let slot = state.slot.as_mut().unwrap();
            slot.material_generation = material;
            if exact {
                slot.full = FullSlotState::Pending;
                slot.exact = ExactSlotState::Prepared(lease);
            } else {
                lease.kind = PreparedLeaseKind::Full;
                slot.full = FullSlotState::Terminal(PreparedFullOutcome::Apply(lease));
            }
        }

        let receipt = worker.take_with_wait(
            &frame,
            Duration::ZERO,
            false,
            || {
                pool.invalidate_path(path);
                material
            },
            |_, _| unreachable!("ready lookup should not wait"),
        );

        assert!(matches!(receipt.lookup, SpaceAutocorrectLookup::Stale));
        assert_eq!(receipt.worker_generation, generation);
        assert!(pool.existing_lane(path).is_none());
    }
}

#[test]
fn td357_lookup_preserves_successor_after_wait() {
    let config = exact_config();
    let path = "/engine/prefetch_wait_successor";
    let frame = identity(path, "focus", 17, "ghbdtn", &config);
    let next_frame = identity(path, "focus", 18, "ghbdtn", &config);
    let next_focus = identity(path, "other-focus", 18, "ghbdtn", &config);
    for successor in [&frame, &next_frame, &next_focus] {
        let worker = pending_worker(frame.clone(), 41);
        let first = worker
            .begin_request(&frame, PREFETCH_PROOF_MATERIAL)
            .expect("first pending request");
        let mut newer = None;
        let receipt = worker.take_with_wait(
            &frame,
            Duration::from_secs(60),
            false,
            || PREFETCH_PROOF_MATERIAL,
            |first_slot, _| {
                drop(first_slot);
                newer = worker.begin_request(successor, PREFETCH_PROOF_MATERIAL);
                worker.state.0.lock().ok().map(|state| (state, true))
            },
        );

        assert!(matches!(receipt.lookup, SpaceAutocorrectLookup::Stale));
        assert_eq!(receipt.worker_generation, first);
        let newer = newer.expect("the next request registers during the wait");
        let state = worker.state.0.lock().unwrap();
        assert!(state.contains_request(successor, newer, PREFETCH_PROOF_MATERIAL));
        assert_eq!(
            worker.latest_request_generation.load(Ordering::Acquire),
            newer
        );
    }

    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let exact_frame = identity(path, "focus", 17, "context ghbdtn", &config);
    for retain_pending in [false, true] {
        let generation = 41;
        let mut lease = Some(exact_lease(&exact_frame, &config, generation));
        let material = lease.as_ref().unwrap().material_generation;
        let worker = pending_worker(exact_frame.clone(), generation);
        worker
            .state
            .0
            .lock()
            .unwrap()
            .slot
            .as_mut()
            .unwrap()
            .material_generation = material;

        let receipt = worker.take_with_wait(
            &exact_frame,
            Duration::from_secs(60),
            retain_pending,
            || material,
            |mut state, _| {
                let slot = state.slot.as_mut().expect("same waiting slot");
                slot.exact = ExactSlotState::Prepared(lease.take().expect("one timeout"));
                Some((state, true))
            },
        );

        assert!(matches!(receipt.lookup, SpaceAutocorrectLookup::NotReady));
        assert_eq!(receipt.worker_generation, generation);
        let state = worker.state.0.lock().unwrap();
        if retain_pending {
            assert!(state.contains_request(&exact_frame, generation, material));
            let slot = state.slot.as_ref().expect("retained pending slot");
            assert!(matches!(slot.full, FullSlotState::Pending));
            assert!(matches!(slot.exact, ExactSlotState::Prepared(_)));
        } else {
            assert!(state.slot.is_none());
            assert!(!worker.request_is_current(generation));
        }
    }
}
