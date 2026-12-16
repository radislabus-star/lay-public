use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use lay::config::LayConfig;
use lay::ime_correction::{
    prepare_exact_layout_active_composition_autocorrect_observed,
    ActiveCompositionAutocorrectDecision, ActiveCompositionAutocorrectRequest,
    ActiveCompositionAutocorrectTelemetry, AutocorrectNoApplyStage,
};

use super::engine::InputFrameIdentity;
use super::trace;

// Leave room inside the 4 ms product deadline for lock and wake-up overhead.
#[cfg(test)]
const SPACE_FULL_WAIT_BUDGET: Duration = Duration::from_micros(3_500);
const MAX_PREFETCH_PATH_LANES: usize = 8;

pub(crate) struct SpaceAutocorrectWork {
    pub(crate) identity: InputFrameIdentity,
    pub(crate) config: LayConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreparedLeaseKind {
    Full,
    ExactLayout,
}

pub(crate) struct PreparedCorrectionLease {
    pub(crate) identity: InputFrameIdentity,
    pub(crate) decision: ActiveCompositionAutocorrectDecision,
    pub(crate) decision_us: u128,
    pub(crate) worker_generation: u64,
    pub(crate) material_generation: u64,
    pub(crate) kind: PreparedLeaseKind,
    pub(crate) exact_certificate:
        Option<lay::exact_layout_authority::ExactLayoutContourCertificate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreparedNoApplyStage {
    Rank,
    Verifier,
    Infrastructure,
}

#[expect(
    clippy::large_enum_variant,
    reason = "boxing would change the bounded prefetch handoff"
)]
pub(crate) enum SpaceAutocorrectLookup {
    Ready(PreparedCorrectionLease),
    NoApply(PreparedNoApplyStage),
    NotReady,
    Stale,
}

pub(crate) struct SpaceAutocorrectLookupReceipt {
    pub(crate) lookup: SpaceAutocorrectLookup,
    pub(crate) wait_us: u128,
    pub(crate) worker_generation: u64,
}

#[expect(
    clippy::large_enum_variant,
    reason = "boxing would change the bounded prefetch slot"
)]
enum PreparedFullOutcome {
    Apply(PreparedCorrectionLease),
    NoApply {
        stage: PreparedNoApplyStage,
        decision_us: u128,
    },
}

#[expect(
    clippy::large_enum_variant,
    reason = "boxing would change the bounded prefetch slot"
)]
enum FullSlotState {
    Pending,
    Terminal(PreparedFullOutcome),
}

#[expect(
    clippy::large_enum_variant,
    reason = "boxing would change the bounded prefetch slot"
)]
enum ExactSlotState {
    Absent,
    Prepared(PreparedCorrectionLease),
}

struct PreparedDecisionSlot {
    identity: InputFrameIdentity,
    request_generation: u64,
    material_generation: u64,
    full: FullSlotState,
    exact: ExactSlotState,
    boundary_completion: Option<zbus::Connection>,
}

struct DesiredWork {
    worker_generation: u64,
    material_generation: u64,
    work: SpaceAutocorrectWork,
    exact_certificate: Option<lay::exact_layout_authority::ExactLayoutContourCertificate>,
    enqueued_at: Option<Instant>,
}

#[derive(Default)]
struct WorkerState {
    generation: u64,
    slot: Option<PreparedDecisionSlot>,
    desired: Option<DesiredWork>,
}

impl WorkerState {
    fn contains_request(&self, identity: &InputFrameIdentity, latest: u64, material: u64) -> bool {
        self.slot.as_ref().is_some_and(|slot| {
            slot.identity == *identity
                && slot.request_generation == self.generation
                && slot.request_generation == latest
                && slot.material_generation == material
        })
    }
}

struct Worker {
    state: Arc<(Mutex<WorkerState>, Condvar)>,
    latest_request_generation: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

struct WorkerLane {
    worker: Arc<Worker>,
    last_used: u64,
}

enum ScheduleRegistration {
    Reused,
    Registered {
        worker_generation: u64,
        material_generation: u64,
    },
    Unavailable,
}

#[derive(Default)]
struct WorkerPool {
    lanes: HashMap<String, WorkerLane>,
    clock: u64,
}

static WORKERS: OnceLock<Mutex<WorkerPool>> = OnceLock::new();

impl Worker {
    fn start() -> Self {
        let state = Arc::new((Mutex::new(WorkerState::default()), Condvar::new()));
        let worker_state = Arc::clone(&state);
        let latest_request_generation = Arc::new(AtomicU64::new(0));
        let worker_latest_request_generation = Arc::clone(&latest_request_generation);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("lay-space-prefetch".to_string())
            .spawn(move || run_worker(worker_state, worker_latest_request_generation, worker_stop))
            .expect("failed to start Space autocorrect prefetch worker");
        Self {
            state,
            latest_request_generation,
            stop,
        }
    }

    fn schedule(&self, work: SpaceAutocorrectWork) {
        let (worker_generation, material_generation) = match self
            .begin_schedule_request(&work.identity)
        {
            ScheduleRegistration::Reused => return,
            ScheduleRegistration::Registered {
                worker_generation,
                material_generation,
            } => (worker_generation, material_generation),
            ScheduleRegistration::Unavailable => {
                trace::record(
                    r#"{"kind":"ibus_space_exact_layout_lease","status":"register_unavailable"}"#,
                );
                return;
            }
        };
        let exact_started = Instant::now();
        let exact = prepare_inline_exact(&work);
        let exact_us = exact_started.elapsed().as_micros();
        if trace::enabled() {
            let candidate_memory_warm = lay::typing_cpu::TypingCpu::ime_candidate_memory_is_warm();
            trace::record(format!(
                r#"{{"kind":"ibus_exact_layout_preparation","worker_generation":{worker_generation},"tail_epoch":{},"authority_snapshot_present":{},"candidate_memory_warm":{candidate_memory_warm},"certificate_present":{},"decision_present":{},"exact_us":{exact_us}}}"#,
                work.identity.tail_epoch,
                work.identity.exact_authority_snapshot.is_some(),
                exact.is_some(),
                exact
                    .as_ref()
                    .is_some_and(|prepared| prepared.decision.is_some()),
            ));
        }
        let (exact_decision, exact_certificate) = match exact {
            Some(prepared) => (prepared.decision, Some(prepared.certificate)),
            None => (None, None),
        };

        if !self.finish_request(
            worker_generation,
            material_generation,
            work,
            exact_decision,
            exact_certificate,
            exact_us,
        ) {
            trace::record(
                r#"{"kind":"ibus_space_exact_layout_lease","status":"publish_unavailable_or_superseded"}"#,
            );
        }
    }

    fn needs_space_preparation(&self, identity: &InputFrameIdentity) -> bool {
        // A busy slot is not evidence that work is missing. Go straight to
        // the normal take, which verifies the complete request under lock.
        let Ok(state) = self.state.0.try_lock() else {
            return false;
        };
        !state.contains_request(
            identity,
            self.latest_request_generation.load(Ordering::Acquire),
            lay::nanda_wave::candidate_material_generation(),
        )
    }

    fn begin_schedule_request(&self, identity: &InputFrameIdentity) -> ScheduleRegistration {
        self.begin_schedule_request_with_material(identity, || {
            lay::nanda_wave::candidate_material_generation()
        })
    }

    fn begin_schedule_request_with_material(
        &self,
        identity: &InputFrameIdentity,
        mut current_material_generation: impl FnMut() -> u64,
    ) -> ScheduleRegistration {
        let (lock, wake) = &*self.state;
        let mut state = match lock.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) | Err(TryLockError::Poisoned(_)) => {
                // Preserve the existing fail-closed rule: a request that
                // cannot inspect the slot invalidates any older publication.
                let _ = reserve_generation(&self.latest_request_generation);
                return ScheduleRegistration::Unavailable;
            }
        };
        let material_generation = current_material_generation();
        let latest = self.latest_request_generation.load(Ordering::Acquire);
        let equal_current_slot = state.contains_request(identity, latest, material_generation);
        let confirmed_material_generation = current_material_generation();
        if equal_current_slot && confirmed_material_generation == material_generation {
            return ScheduleRegistration::Reused;
        }
        let worker_generation = reserve_generation(&self.latest_request_generation);
        state.generation = worker_generation;
        state.slot = Some(PreparedDecisionSlot {
            identity: identity.clone(),
            request_generation: worker_generation,
            material_generation: confirmed_material_generation,
            full: FullSlotState::Pending,
            exact: ExactSlotState::Absent,
            boundary_completion: None,
        });
        state.desired = None;
        wake.notify_all();
        ScheduleRegistration::Registered {
            worker_generation,
            material_generation: confirmed_material_generation,
        }
    }

    #[cfg(test)]
    fn begin_request(
        &self,
        identity: &InputFrameIdentity,
        material_generation: u64,
    ) -> Option<u64> {
        let worker_generation = reserve_generation(&self.latest_request_generation);
        let (lock, wake) = &*self.state;
        let mut state = lock.try_lock().ok()?;
        if self.latest_request_generation.load(Ordering::Acquire) != worker_generation {
            return None;
        }
        state.generation = worker_generation;
        state.slot = Some(PreparedDecisionSlot {
            identity: identity.clone(),
            request_generation: worker_generation,
            material_generation,
            full: FullSlotState::Pending,
            exact: ExactSlotState::Absent,
            boundary_completion: None,
        });
        state.desired = None;
        wake.notify_all();
        Some(worker_generation)
    }

    fn finish_request(
        &self,
        worker_generation: u64,
        material_generation: u64,
        work: SpaceAutocorrectWork,
        exact_decision: Option<ActiveCompositionAutocorrectDecision>,
        exact_certificate: Option<lay::exact_layout_authority::ExactLayoutContourCertificate>,
        exact_us: u128,
    ) -> bool {
        // Trace configuration may refresh from disk; keep it outside worker state.
        let record_timing = trace::enabled();
        if self.latest_request_generation.load(Ordering::Acquire) != worker_generation {
            return false;
        }
        let (lock, wake) = &*self.state;
        let mut state = match lock.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) | Err(TryLockError::Poisoned(_)) => return false,
        };
        if self.latest_request_generation.load(Ordering::Acquire) != worker_generation
            || state.generation != worker_generation
            || !state.slot.as_ref().is_some_and(|slot| {
                slot.identity == work.identity
                    && slot.request_generation == worker_generation
                    && slot.material_generation == material_generation
                    && matches!(slot.full, FullSlotState::Pending)
            })
        {
            return false;
        }
        let exact_state = exact_decision.map_or(ExactSlotState::Absent, |decision| {
            ExactSlotState::Prepared(PreparedCorrectionLease {
                identity: work.identity.clone(),
                decision,
                decision_us: exact_us,
                worker_generation,
                material_generation,
                kind: PreparedLeaseKind::ExactLayout,
                exact_certificate: exact_certificate.clone(),
            })
        });
        state
            .slot
            .as_mut()
            .expect("current request slot checked above")
            .exact = exact_state;
        state.desired = Some(DesiredWork {
            worker_generation,
            material_generation,
            work,
            exact_certificate,
            enqueued_at: record_timing.then(Instant::now),
        });
        wake.notify_one();
        true
    }

    #[cfg(test)]
    fn take(&self, identity: &InputFrameIdentity) -> SpaceAutocorrectLookupReceipt {
        self.take_with_budget(identity, SPACE_FULL_WAIT_BUDGET)
    }

    fn take_with_budget(
        &self,
        identity: &InputFrameIdentity,
        wait_budget: Duration,
    ) -> SpaceAutocorrectLookupReceipt {
        self.take_with_timeout_policy(identity, wait_budget, false)
    }

    fn take_with_timeout_policy(
        &self,
        identity: &InputFrameIdentity,
        wait_budget: Duration,
        retain_pending: bool,
    ) -> SpaceAutocorrectLookupReceipt {
        let started = Instant::now();
        let (lock, wake) = &*self.state;
        let Ok(mut state) = lock.lock() else {
            return lookup_receipt(SpaceAutocorrectLookup::NotReady, started, 0);
        };
        loop {
            let Some(slot) = state.slot.as_ref() else {
                return lookup_receipt(SpaceAutocorrectLookup::NotReady, started, state.generation);
            };
            if slot.identity != *identity {
                return lookup_receipt(
                    SpaceAutocorrectLookup::Stale,
                    started,
                    slot.request_generation,
                );
            }
            if slot.request_generation != state.generation
                || slot.request_generation != self.latest_request_generation.load(Ordering::Acquire)
                || slot.material_generation != lay::nanda_wave::candidate_material_generation()
            {
                let generation = slot.request_generation;
                retire_slot(&mut state, &self.latest_request_generation, generation);
                wake.notify_all();
                return lookup_receipt(SpaceAutocorrectLookup::Stale, started, generation);
            }

            if matches!(slot.full, FullSlotState::Terminal(_)) {
                let generation = state.generation;
                let slot = state.slot.take().expect("terminal slot checked above");
                retire_generation(&mut state, &self.latest_request_generation, generation);
                wake.notify_all();
                let FullSlotState::Terminal(outcome) = slot.full else {
                    unreachable!("terminal slot checked above")
                };
                return match outcome {
                    PreparedFullOutcome::Apply(lease) => {
                        lookup_receipt(SpaceAutocorrectLookup::Ready(lease), started, generation)
                    }
                    PreparedFullOutcome::NoApply { stage, decision_us } => {
                        trace::record(format!(
                            r#"{{"kind":"ibus_space_full_terminal","status":"no_apply","stage":"{}","decision_us":{decision_us}}}"#,
                            no_apply_stage_name(stage),
                        ));
                        lookup_receipt(SpaceAutocorrectLookup::NoApply(stage), started, generation)
                    }
                };
            }

            if matches!(slot.exact, ExactSlotState::Prepared(_)) {
                let generation = state.generation;
                let slot = state.slot.take().expect("exact slot checked above");
                retire_generation(&mut state, &self.latest_request_generation, generation);
                wake.notify_all();
                let ExactSlotState::Prepared(lease) = slot.exact else {
                    unreachable!("exact slot checked above")
                };
                return lookup_receipt(SpaceAutocorrectLookup::Ready(lease), started, generation);
            }

            let remaining = wait_budget.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                let generation = state.generation;
                if !retain_pending {
                    retire_slot(&mut state, &self.latest_request_generation, generation);
                    wake.notify_all();
                }
                return lookup_receipt(SpaceAutocorrectLookup::NotReady, started, generation);
            }
            let Ok((next, timeout)) = wake.wait_timeout(state, remaining) else {
                return lookup_receipt(SpaceAutocorrectLookup::NotReady, started, 0);
            };
            state = next;
            if timeout.timed_out()
                && state
                    .slot
                    .as_ref()
                    .is_some_and(|slot| matches!(slot.full, FullSlotState::Pending))
            {
                let generation = state.generation;
                if !retain_pending {
                    retire_slot(&mut state, &self.latest_request_generation, generation);
                    wake.notify_all();
                }
                return lookup_receipt(SpaceAutocorrectLookup::NotReady, started, generation);
            }
        }
    }

    fn arm_boundary_completion(
        &self,
        identity: &InputFrameIdentity,
        generation: u64,
        connection: zbus::Connection,
    ) -> bool {
        let (lock, wake) = &*self.state;
        let Ok(mut state) = lock.lock() else {
            return false;
        };
        let current = state.generation;
        let Some(slot) = state.slot.as_mut() else {
            return false;
        };
        if generation == 0
            || generation != current
            || generation != self.latest_request_generation.load(Ordering::Acquire)
            || slot.request_generation != generation
            || slot.identity != *identity
            || slot.material_generation != lay::nanda_wave::candidate_material_generation()
            || slot.boundary_completion.is_some()
        {
            return false;
        }
        slot.boundary_completion = Some(connection);
        wake.notify_one();
        true
    }

    fn invalidate(&self, identity: &InputFrameIdentity) {
        let (lock, wake) = &*self.state;
        let Ok(mut state) = lock.lock() else {
            return;
        };
        if state.slot.as_ref().map(|slot| &slot.identity) != Some(identity) {
            return;
        }
        let generation = state.generation;
        retire_slot(&mut state, &self.latest_request_generation, generation);
        wake.notify_all();
    }

    fn invalidate_path(&self, path: &str) {
        let (lock, wake) = &*self.state;
        let Ok(mut state) = lock.lock() else {
            return;
        };
        if !state
            .slot
            .as_ref()
            .is_some_and(|slot| slot.identity.path == path)
        {
            return;
        }
        let generation = state.generation;
        retire_slot(&mut state, &self.latest_request_generation, generation);
        wake.notify_all();
    }

    fn retain_current_or_invalidate(&self, identity: &InputFrameIdentity) {
        let (lock, wake) = &*self.state;
        let Ok(mut state) = lock.lock() else {
            return;
        };
        let current_material_generation = lay::nanda_wave::candidate_material_generation();
        let keep = state.slot.as_ref().is_some_and(|slot| {
            slot.identity == *identity
                && slot.request_generation == state.generation
                && slot.request_generation == self.latest_request_generation.load(Ordering::Acquire)
                && slot.material_generation == current_material_generation
        });
        if keep || state.slot.is_none() {
            return;
        }
        let generation = state.generation;
        retire_slot(&mut state, &self.latest_request_generation, generation);
        wake.notify_all();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.state.1.notify_all();
    }
}

impl WorkerPool {
    fn lane(&mut self, path: &str) -> Arc<Worker> {
        self.clock = next_generation(self.clock);
        if let Some(lane) = self.lanes.get_mut(path) {
            lane.last_used = self.clock;
            return Arc::clone(&lane.worker);
        }
        if self.lanes.len() >= MAX_PREFETCH_PATH_LANES {
            if let Some(evicted) = self
                .lanes
                .iter()
                .min_by_key(|(_, lane)| lane.last_used)
                .map(|(path, _)| path.clone())
            {
                self.lanes.remove(&evicted);
            }
        }
        let worker = Arc::new(Worker::start());
        self.lanes.insert(
            path.to_string(),
            WorkerLane {
                worker: Arc::clone(&worker),
                last_used: self.clock,
            },
        );
        worker
    }

    fn existing_lane(&mut self, path: &str) -> Option<Arc<Worker>> {
        self.clock = next_generation(self.clock);
        let lane = self.lanes.get_mut(path)?;
        lane.last_used = self.clock;
        Some(Arc::clone(&lane.worker))
    }

    fn remove_lane(&mut self, path: &str) -> Option<Arc<Worker>> {
        self.lanes.remove(path).map(|lane| lane.worker)
    }
}

fn worker_pool() -> &'static Mutex<WorkerPool> {
    WORKERS.get_or_init(|| Mutex::new(WorkerPool::default()))
}

fn worker_for_schedule(path: &str) -> Option<Arc<Worker>> {
    worker_pool().lock().ok().map(|mut pool| pool.lane(path))
}

fn existing_worker(path: &str) -> Option<Arc<Worker>> {
    worker_pool()
        .lock()
        .ok()
        .and_then(|mut pool| pool.existing_lane(path))
}

pub(crate) fn retain_current_or_invalidate(identity: &InputFrameIdentity) {
    if let Some(worker) = existing_worker(&identity.path) {
        worker.retain_current_or_invalidate(identity);
    }
}

fn prepare_inline_exact(
    work: &SpaceAutocorrectWork,
) -> Option<lay::ime_correction::PreparedExactLayoutAutocorrect> {
    if !work.identity.config_matches(&work.config) {
        return None;
    }
    work.identity.boundary_text()?;
    let active_token_text = format!("{} ", work.identity.observed_token);
    let frame = work.identity.exact_layout_frame();
    let lexical_authority_frame = work.identity.lexical_authority_frame();
    prepare_exact_layout_active_composition_autocorrect_observed(
        ActiveCompositionAutocorrectRequest {
            text: &active_token_text,
            committed_tail: &work.identity.committed_tail,
            config: &work.config,
            lexical_authority_frame: Some(&lexical_authority_frame),
            active_layout_is_ru: Some(work.identity.active_layout_is_ru),
        },
        &frame,
    )
    .prepared
}

fn run_worker(
    shared: Arc<(Mutex<WorkerState>, Condvar)>,
    latest_request_generation: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
) {
    loop {
        let desired = {
            let (lock, wake) = &*shared;
            let Ok(mut state) = lock.lock() else {
                return;
            };
            while state.desired.is_none()
                && !state.slot.as_ref().is_some_and(|slot| {
                    slot.boundary_completion.is_some()
                        && matches!(slot.full, FullSlotState::Terminal(_))
                })
                && !stop.load(Ordering::Acquire)
            {
                let Ok(next) = wake.wait(state) else {
                    return;
                };
                state = next;
            }
            if stop.load(Ordering::Acquire) {
                return;
            }
            if let Some(slot) = state.slot.as_mut() {
                if matches!(slot.full, FullSlotState::Terminal(_)) {
                    if let Some(connection) = slot.boundary_completion.take() {
                        let identity = slot.identity.clone();
                        let generation = slot.request_generation;
                        drop(state);
                        zbus::block_on(notify_boundary_completion(
                            connection, identity, generation,
                        ));
                        continue;
                    }
                }
            }
            state.desired.take().expect("desired work checked above")
        };

        let started = Instant::now();
        let Some((outcome, telemetry)) = evaluate_full(&desired, started, &|| {
            latest_request_generation.load(Ordering::Acquire) == desired.worker_generation
                && !stop.load(Ordering::Acquire)
        }) else {
            trace::record(format!(
                r#"{{"kind":"ibus_space_computation_cancelled","worker_generation":{},"tail_epoch":{},"elapsed_us":{}}}"#,
                desired.worker_generation,
                desired.work.identity.tail_epoch,
                started.elapsed().as_micros(),
            ));
            continue;
        };
        let evaluated_at = desired.enqueued_at.map(|_| Instant::now());
        let trace_identity = desired.work.identity.clone();
        let current_material_generation = lay::nanda_wave::candidate_material_generation();

        let (lock, wake) = &*shared;
        let Ok(mut state) = lock.lock() else {
            return;
        };
        let published = full_outcome_may_publish(
            &state,
            &desired,
            current_material_generation,
            latest_request_generation.load(Ordering::Acquire),
        );
        if published {
            if let Some(slot) = state.slot.as_mut() {
                slot.full = FullSlotState::Terminal(outcome);
            }
            wake.notify_all();
        }
        drop(state);
        // This observes publication after unlocking; descheduling may be included.
        let publication_observed_at = evaluated_at.map(|_| Instant::now());
        trace::record_correction_projection_timing(
            if published { "prepared" } else { "superseded" },
            desired.worker_generation,
            &trace_identity,
            telemetry,
        );
        if let (Some(evaluated_at), Some(publication_observed_at)) =
            (evaluated_at, publication_observed_at)
        {
            trace::record_correction_prefetch_timing(
                if published { "prepared" } else { "superseded" },
                desired.worker_generation,
                &trace_identity,
                desired.enqueued_at,
                started,
                evaluated_at,
                publication_observed_at,
            );
        }
    }
}

async fn notify_boundary_completion(
    connection: zbus::Connection,
    identity: InputFrameIdentity,
    generation: u64,
) {
    let Ok(interface) = connection
        .object_server()
        .interface::<_, super::engine::LayIbusEngine>(identity.path.as_str())
        .await
    else {
        invalidate(&identity);
        return;
    };
    let emitter = interface.signal_emitter();
    let mut engine = interface.get_mut().await;
    let matches = engine
        .committed_tail
        .pending_visible_postcondition
        .as_ref()
        .and_then(|receipt| receipt.space_boundary_commit.as_ref())
        .is_some_and(|pending| {
            matches!(
                &pending.selection,
                super::engine::PendingSpaceBoundarySelection::Computing {
                    identity: expected,
                    worker_generation,
            } if expected.as_ref() == &identity && *worker_generation == generation
            )
        });
    if matches {
        let mut output = super::output::EngineOutput::legacy(emitter);
        let _ = engine
            .apply_space_boundary_after_client_commit(&mut output)
            .await;
    } else {
        invalidate(&identity);
    }
}

fn evaluate_full(
    desired: &DesiredWork,
    started: Instant,
    is_current: &dyn Fn() -> bool,
) -> Option<(PreparedFullOutcome, ActiveCompositionAutocorrectTelemetry)> {
    if !is_current() {
        return None;
    }
    if !desired.work.identity.config_matches(&desired.work.config) {
        return Some((
            PreparedFullOutcome::NoApply {
                stage: PreparedNoApplyStage::Infrastructure,
                decision_us: started.elapsed().as_micros(),
            },
            ActiveCompositionAutocorrectTelemetry::default(),
        ));
    }
    if desired.work.identity.boundary_text().is_none() {
        return Some((
            PreparedFullOutcome::NoApply {
                stage: PreparedNoApplyStage::Infrastructure,
                decision_us: started.elapsed().as_micros(),
            },
            ActiveCompositionAutocorrectTelemetry::default(),
        ));
    }
    let active_token_text = format!("{} ", desired.work.identity.observed_token);
    let lexical_authority_frame = desired.work.identity.lexical_authority_frame();
    let request = ActiveCompositionAutocorrectRequest {
        text: &active_token_text,
        committed_tail: &desired.work.identity.committed_tail,
        config: &desired.work.config,
        lexical_authority_frame: Some(&lexical_authority_frame),
        active_layout_is_ru: Some(desired.work.identity.active_layout_is_ru),
    };
    let observed = lay::ime_correction::decide_space_autocorrect_observed_if_current(
        request,
        desired.exact_certificate.as_ref(),
        desired
            .work
            .identity
            .space_boundary_pair
            .as_ref()
            .map(|pair| pair.text.as_str()),
        is_current,
    )?;
    let decision_us = started.elapsed().as_micros();
    let telemetry = observed.telemetry;
    let outcome = match observed.decision {
        Some(decision) => PreparedFullOutcome::Apply(PreparedCorrectionLease {
            identity: desired.work.identity.clone(),
            decision,
            decision_us,
            worker_generation: desired.worker_generation,
            material_generation: desired.material_generation,
            kind: PreparedLeaseKind::Full,
            exact_certificate: desired.exact_certificate.clone(),
        }),
        None => PreparedFullOutcome::NoApply {
            stage: match observed.no_apply_stage {
                Some(AutocorrectNoApplyStage::Rank) => PreparedNoApplyStage::Rank,
                Some(AutocorrectNoApplyStage::Verifier) => PreparedNoApplyStage::Verifier,
                None => PreparedNoApplyStage::Infrastructure,
            },
            decision_us,
        },
    };
    Some((outcome, telemetry))
}

fn full_outcome_may_publish(
    state: &WorkerState,
    desired: &DesiredWork,
    current_material_generation: u64,
    latest_request_generation: u64,
) -> bool {
    latest_request_generation == desired.worker_generation
        && state.generation == desired.worker_generation
        && desired.material_generation == current_material_generation
        && state.slot.as_ref().is_some_and(|slot| {
            slot.identity == desired.work.identity
                && slot.request_generation == desired.worker_generation
                && slot.material_generation == desired.material_generation
                && matches!(slot.full, FullSlotState::Pending)
        })
}

fn next_generation(generation: u64) -> u64 {
    generation.wrapping_add(1).max(1)
}

fn reserve_generation(latest_request_generation: &AtomicU64) -> u64 {
    let previous = latest_request_generation
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |generation| {
            Some(next_generation(generation))
        })
        .expect("generation update cannot fail");
    next_generation(previous)
}

fn retire_slot(state: &mut WorkerState, latest_request_generation: &AtomicU64, generation: u64) {
    state.slot = None;
    retire_generation(state, latest_request_generation, generation);
}

fn retire_generation(
    state: &mut WorkerState,
    latest_request_generation: &AtomicU64,
    generation: u64,
) {
    let _ = latest_request_generation.compare_exchange(
        generation,
        next_generation(generation),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
    if state
        .desired
        .as_ref()
        .is_some_and(|desired| desired.worker_generation == generation)
    {
        state.desired = None;
    }
}

fn no_apply_stage_name(stage: PreparedNoApplyStage) -> &'static str {
    match stage {
        PreparedNoApplyStage::Rank => "rank",
        PreparedNoApplyStage::Verifier => "verifier",
        PreparedNoApplyStage::Infrastructure => "infrastructure",
    }
}

pub(crate) fn initialize() {
    let _ = worker_pool();
}

pub(crate) fn schedule(work: SpaceAutocorrectWork) {
    let Some(worker) = worker_for_schedule(&work.identity.path) else {
        return;
    };
    worker.schedule(work);
}

pub(crate) fn needs_space_preparation(identity: &InputFrameIdentity) -> bool {
    existing_worker(&identity.path).is_none_or(|worker| worker.needs_space_preparation(identity))
}

pub(crate) fn take_with_budget(
    identity: &InputFrameIdentity,
    wait_budget: Duration,
) -> SpaceAutocorrectLookupReceipt {
    let Some(worker) = existing_worker(&identity.path) else {
        return SpaceAutocorrectLookupReceipt {
            lookup: SpaceAutocorrectLookup::NotReady,
            wait_us: 0,
            worker_generation: 0,
        };
    };
    worker.take_with_budget(identity, wait_budget)
}

pub(crate) fn take_boundary_with_budget(
    identity: &InputFrameIdentity,
    wait_budget: Duration,
) -> SpaceAutocorrectLookupReceipt {
    let Some(worker) = existing_worker(&identity.path) else {
        return SpaceAutocorrectLookupReceipt {
            lookup: SpaceAutocorrectLookup::NotReady,
            wait_us: 0,
            worker_generation: 0,
        };
    };
    worker.take_with_timeout_policy(identity, wait_budget, true)
}

pub(crate) fn arm_boundary_completion(
    identity: &InputFrameIdentity,
    generation: u64,
    connection: zbus::Connection,
) -> bool {
    existing_worker(&identity.path)
        .is_some_and(|worker| worker.arm_boundary_completion(identity, generation, connection))
}

pub(crate) fn invalidate(identity: &InputFrameIdentity) {
    if let Some(worker) = existing_worker(&identity.path) {
        worker.invalidate(identity);
    }
}

pub(crate) fn invalidate_path(path: &str) {
    if let Ok(mut pool) = worker_pool().lock() {
        if let Some(worker) = pool.remove_lane(path) {
            worker.invalidate_path(path);
        }
    }
}

fn lookup_receipt(
    lookup: SpaceAutocorrectLookup,
    started: Instant,
    worker_generation: u64,
) -> SpaceAutocorrectLookupReceipt {
    SpaceAutocorrectLookupReceipt {
        lookup,
        wait_us: started.elapsed().as_micros(),
        worker_generation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(path: &str, epoch: u64, tail: &str) -> InputFrameIdentity {
        identity_with_focus(path, "focus-a", epoch, tail)
    }

    fn identity_with_focus(
        path: &str,
        focus_receipt: &str,
        epoch: u64,
        tail: &str,
    ) -> InputFrameIdentity {
        let config = LayConfig::default();
        identity_with_config(path, focus_receipt, epoch, tail, &config)
    }

    fn identity_with_config(
        path: &str,
        focus_receipt: &str,
        epoch: u64,
        tail: &str,
        config: &LayConfig,
    ) -> InputFrameIdentity {
        let token = tail.split_whitespace().last().unwrap_or_default();
        let context_prefix = tail.strip_suffix(token).unwrap_or_default();
        InputFrameIdentity::new(
            path.to_string(),
            Some(focus_receipt.to_string()),
            epoch,
            tail.to_string(),
            context_prefix.to_string(),
            token.to_string(),
            true,
            false,
            config,
        )
    }

    fn exact_config() -> LayConfig {
        LayConfig {
            auto_replace: true,
            ..LayConfig::default()
        }
    }

    fn live_autocorrect_config() -> LayConfig {
        LayConfig {
            text_backend: "ime".to_string(),
            auto_replace: true,
            typing_assist: true,
            auto_switch_layout: true,
            correction_safety: "experimental".to_string(),
            nanda_autocorrect: true,
            nanda_precognition: true,
            nanda_l2_phase_apply: false,
            ..LayConfig::default()
        }
    }

    fn worker_with_state(state: WorkerState) -> Worker {
        let generation = state.generation;
        Worker {
            state: Arc::new((Mutex::new(state), Condvar::new())),
            latest_request_generation: Arc::new(AtomicU64::new(generation)),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn contextual_full_prefetch_scopes_physical_edit_to_observed_token() {
        let config = live_autocorrect_config();
        let context_prefix = "функция ";
        let observed_token = "рабоает";
        let committed_tail = format!("{context_prefix}{observed_token}");
        let config_identity =
            lay::lexical_authority_frame::LexicalAuthorityConfigIdentityV1::from_config(&config);
        let cursor =
            u32::try_from(observed_token.chars().count()).expect("test token scalar count");
        let coordinates = lay::lexical_authority_frame::LexicalAuthorityCoordinatesV1::new(
            17,
            [19, 23],
            29,
            observed_token.to_string(),
            context_prefix.to_string(),
            cursor,
            (cursor, cursor),
            observed_token.to_string(),
            cursor,
            31,
            config_identity.identity_fingerprint(),
        );
        let identity = InputFrameIdentity::new(
            "/engine/contextual-autocorrect".to_string(),
            Some("focus-contextual-autocorrect".to_string()),
            7,
            committed_tail.clone(),
            context_prefix.to_string(),
            observed_token.to_string(),
            true,
            true,
            &config,
        )
        .with_lexical_coordinates(coordinates);
        let desired = DesiredWork {
            worker_generation: 11,
            material_generation: lay::nanda_wave::candidate_material_generation(),
            work: SpaceAutocorrectWork { identity, config },
            exact_certificate: None,
            enqueued_at: None,
        };

        assert!(evaluate_full(&desired, Instant::now(), &|| false).is_none());
        let (outcome, _) = evaluate_full(&desired, Instant::now(), &|| true)
            .expect("current computation is not cancelled");
        let PreparedFullOutcome::Apply(lease) = outcome else {
            panic!("contextual deterministic typo must produce one prepared correction")
        };

        assert_eq!(lease.decision.replacement, "работает ");
        assert_eq!(lease.decision.action.from_text(), observed_token);
        assert_eq!(lease.decision.action.to_text(), "работает ");
        assert!(lease.decision.action.allow_apply());
        assert_eq!(
            lease.decision.action.transition().operator(),
            Some(lay::text_edit::TransitionOperator::ReplaceCurrentWord)
        );
        assert_eq!(lease.decision.action.transition().changed_tokens(), Some(1));
        assert_eq!(
            lease.decision.action.transition().left_context_changed(),
            Some(false)
        );
        let plan = lease
            .decision
            .action
            .plan()
            .expect("current-token physical edit plan");
        assert_eq!(
            plan.backspaces,
            u32::try_from(observed_token.chars().count()).expect("test token scalar count")
        );
        assert_eq!(plan.insert, "работает ");
        assert_eq!(
            format!("{context_prefix}{}", lease.decision.replacement),
            "функция работает "
        );
    }

    #[test]
    fn contextual_exact_prefetch_scopes_physical_edit_to_observed_token() {
        lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
            .expect("warm exact-layout authority");
        let config = exact_config();
        let observed_token = "ghbdtn";
        let context_prefix = "проверь ";
        let frame = identity_with_config(
            "/engine/contextual-exact",
            "focus-contextual-exact",
            13,
            "проверь ghbdtn",
            &config,
        );

        let prepared = prepare_inline_exact(&SpaceAutocorrectWork {
            identity: frame,
            config,
        })
        .expect("contextual exact-layout preparation");
        assert_eq!(prepared.certificate.replacement_text(), "проверь привет ");
        let decision = prepared.decision.expect("contextual exact-layout decision");

        assert_eq!(decision.replacement, "привет ");
        assert_eq!(decision.action.from_text(), observed_token);
        assert_eq!(decision.action.to_text(), "привет ");
        assert!(decision.action.allow_apply());
        assert_eq!(
            decision.action.transition().operator(),
            Some(lay::text_edit::TransitionOperator::LayoutProjection)
        );
        assert_eq!(decision.action.transition().changed_tokens(), Some(1));
        assert_eq!(
            decision.action.transition().left_context_changed(),
            Some(false)
        );
        assert_eq!(
            decision.action.transition().proof(),
            Some(lay::text_edit::TransitionProof::Layout)
        );
        let plan = decision
            .action
            .plan()
            .expect("exact current-token physical edit plan");
        assert_eq!(
            plan.backspaces,
            u32::try_from(observed_token.chars().count()).expect("test token scalar count")
        );
        assert_eq!(plan.insert, "привет ");
        assert_eq!(
            format!("{context_prefix}{}", decision.replacement),
            "проверь привет "
        );
    }

    fn exact_lease(
        identity: &InputFrameIdentity,
        config: &LayConfig,
        worker_generation: u64,
        material_generation: u64,
    ) -> PreparedCorrectionLease {
        let prepared = prepare_inline_exact(&SpaceAutocorrectWork {
            identity: identity.clone(),
            config: config.clone(),
        })
        .expect("closed exact preparation");
        PreparedCorrectionLease {
            identity: identity.clone(),
            decision: prepared.decision.expect("closed exact decision"),
            decision_us: 1,
            worker_generation,
            material_generation,
            kind: PreparedLeaseKind::ExactLayout,
            exact_certificate: Some(prepared.certificate),
        }
    }

    #[test]
    fn current_full_no_apply_is_terminal_and_consumed_once() {
        let expected = identity("/engine/a", 7, "token");
        let state = WorkerState {
            generation: 11,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: expected.clone(),
                request_generation: 11,
                material_generation: lay::nanda_wave::candidate_material_generation(),
                full: FullSlotState::Terminal(PreparedFullOutcome::NoApply {
                    stage: PreparedNoApplyStage::Rank,
                    decision_us: 9,
                }),
                exact: ExactSlotState::Absent,
            }),
            desired: None,
        };
        let worker = worker_with_state(state);

        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank)
        ));
        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NotReady
        ));
    }

    #[test]
    fn current_full_no_apply_suppresses_prepared_exact_lease() {
        lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
            .expect("warm exact-layout authority");
        let config = exact_config();
        let expected = identity_with_config("/engine/a", "focus-a", 7, "ghbdtn", &config);
        let material_generation = lay::nanda_wave::candidate_material_generation();
        let state = WorkerState {
            generation: 11,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: expected.clone(),
                request_generation: 11,
                material_generation,
                full: FullSlotState::Terminal(PreparedFullOutcome::NoApply {
                    stage: PreparedNoApplyStage::Verifier,
                    decision_us: 9,
                }),
                exact: ExactSlotState::Prepared(exact_lease(
                    &expected,
                    &config,
                    11,
                    material_generation,
                )),
            }),
            desired: None,
        };
        let worker = worker_with_state(state);

        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Verifier)
        ));
        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NotReady
        ));
    }

    #[test]
    fn exact_lease_is_consumed_at_most_once() {
        lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
            .expect("warm exact-layout authority");
        let config = exact_config();
        let expected = identity_with_config("/engine/a", "focus-a", 7, "ghbdtn", &config);
        let material_generation = lay::nanda_wave::candidate_material_generation();
        let state = WorkerState {
            generation: 11,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: expected.clone(),
                request_generation: 11,
                material_generation,
                full: FullSlotState::Pending,
                exact: ExactSlotState::Prepared(exact_lease(
                    &expected,
                    &config,
                    11,
                    material_generation,
                )),
            }),
            desired: None,
        };
        let worker = worker_with_state(state);

        let first = worker.take(&expected);
        let SpaceAutocorrectLookup::Ready(lease) = first.lookup else {
            panic!("expected exact lease")
        };
        assert_eq!(lease.kind, PreparedLeaseKind::ExactLayout);
        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NotReady
        ));
    }

    #[test]
    fn stale_focus_take_never_consumes_newer_focus_slot() {
        let stale = identity_with_focus("/engine/a", "focus-a", 7, "stale");
        let current = identity_with_focus("/engine/a", "focus-b", 8, "current");
        let state = WorkerState {
            generation: 12,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: current.clone(),
                request_generation: 12,
                material_generation: lay::nanda_wave::candidate_material_generation(),
                full: FullSlotState::Terminal(PreparedFullOutcome::NoApply {
                    stage: PreparedNoApplyStage::Rank,
                    decision_us: 9,
                }),
                exact: ExactSlotState::Absent,
            }),
            desired: None,
        };
        let worker = worker_with_state(state);

        assert!(matches!(
            worker.take(&stale).lookup,
            SpaceAutocorrectLookup::Stale
        ));
        assert!(matches!(
            worker.take(&current).lookup,
            SpaceAutocorrectLookup::NoApply(PreparedNoApplyStage::Rank)
        ));
    }

    #[test]
    fn full_publication_requires_current_generation_and_material() {
        let expected = identity("/engine/a", 9, "token");
        let config = LayConfig::default();
        let material_generation = lay::nanda_wave::candidate_material_generation();
        let desired = DesiredWork {
            worker_generation: 14,
            material_generation,
            work: SpaceAutocorrectWork {
                identity: expected.clone(),
                config,
            },
            exact_certificate: None,
            enqueued_at: None,
        };
        let state = WorkerState {
            generation: 14,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: expected,
                request_generation: 14,
                material_generation,
                full: FullSlotState::Pending,
                exact: ExactSlotState::Absent,
            }),
            desired: None,
        };

        assert!(full_outcome_may_publish(
            &state,
            &desired,
            material_generation,
            14,
        ));
        assert!(!full_outcome_may_publish(
            &state,
            &desired,
            next_generation(material_generation),
            14,
        ));
        assert!(!full_outcome_may_publish(
            &state,
            &desired,
            material_generation,
            15,
        ));
    }

    #[test]
    fn material_generation_change_retires_only_the_matching_slot() {
        let expected = identity("/engine/a", 9, "token");
        let current_material_generation = lay::nanda_wave::candidate_material_generation();
        let state = WorkerState {
            generation: 14,
            slot: Some(PreparedDecisionSlot {
                boundary_completion: None,
                identity: expected.clone(),
                request_generation: 14,
                material_generation: next_generation(current_material_generation),
                full: FullSlotState::Pending,
                exact: ExactSlotState::Absent,
            }),
            desired: None,
        };
        let worker = worker_with_state(state);

        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::Stale
        ));
        assert!(matches!(
            worker.take(&expected).lookup,
            SpaceAutocorrectLookup::NotReady
        ));
    }

    #[test]
    fn late_older_preparation_cannot_replace_newer_slot() {
        let older = identity_with_focus("/engine/a", "focus-a", 10, "older");
        let newer = identity_with_focus("/engine/b", "focus-b", 11, "newer");
        let material_generation = lay::nanda_wave::candidate_material_generation();
        let config = LayConfig::default();
        let worker = worker_with_state(WorkerState::default());

        let older_generation = worker
            .begin_request(&older, material_generation)
            .expect("older request must register");
        let newer_generation = worker
            .begin_request(&newer, material_generation)
            .expect("newer request must register");
        assert!(newer_generation > older_generation);
        assert!(worker.finish_request(
            newer_generation,
            material_generation,
            SpaceAutocorrectWork {
                identity: newer.clone(),
                config: config.clone(),
            },
            None,
            None,
            1,
        ));
        assert!(!worker.finish_request(
            older_generation,
            material_generation,
            SpaceAutocorrectWork {
                identity: older,
                config,
            },
            None,
            None,
            2,
        ));

        let state = worker.state.0.lock().expect("worker state poisoned");
        let slot = state.slot.as_ref().expect("newer slot must survive");
        assert_eq!(slot.identity, newer);
        assert_eq!(slot.request_generation, newer_generation);
        assert_eq!(
            state
                .desired
                .as_ref()
                .map(|desired| desired.worker_generation),
            Some(newer_generation)
        );
    }

    #[test]
    fn space_take_path_never_computes_exact_or_full_decisions() {
        let source = include_str!("space_autocorrect_prefetch.rs");
        let take_body = source
            .split("fn take(&self")
            .nth(1)
            .expect("take method")
            .split("fn invalidate(&self")
            .next()
            .expect("bounded take method");

        assert!(!take_body.contains("prepare_inline_exact"));
        assert!(!take_body.contains("prepare_exact_layout"));
        assert!(!take_body.contains("evaluate_full"));
        assert!(!take_body.contains("decide_active_composition"));
    }

    #[test]
    fn worker_pool_isolates_paths_and_evicts_to_the_fixed_bound() {
        let mut pool = WorkerPool::default();
        let first = pool.lane("/engine/0");
        let second = pool.lane("/engine/1");
        assert!(!Arc::ptr_eq(&first, &second));
        drop(first);
        let evicted = Arc::downgrade(&pool.lanes["/engine/0"].worker);

        for index in 2..=MAX_PREFETCH_PATH_LANES {
            pool.lane(&format!("/engine/{index}"));
        }

        assert_eq!(pool.lanes.len(), MAX_PREFETCH_PATH_LANES);
        assert!(!pool.lanes.contains_key("/engine/0"));
        assert!(evicted.upgrade().is_none());
    }
}

#[cfg(test)]
#[path = "space_autocorrect_prefetch/proof.rs"]
pub(crate) mod proof;
