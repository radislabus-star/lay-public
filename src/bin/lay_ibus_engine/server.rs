use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use zbus::connection;

use super::args::Args;
use super::bridge::LayImeBridge;
use super::context_admission::{
    AdapterConfig, ConnectionGeneration, EngineProfile, PendingContextAdapter,
};
use super::factory::LayIbusFactory;
use super::protocol::{SharedState, BUS_NAME, BUS_PATH, IBUS_ENGINE_NAME};

const STARTUP_WARMUP_BUDGET: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartupWarmupCompletion {
    Exact {
        available: bool,
    },
    L2 {
        available: bool,
        candidate_ready: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StartupWarmupReceipt {
    exact_available: bool,
    // These two fields describe the lexical candidate memory consumed by the
    // IME. They do not certify every canonical/productive L2 package.
    l2_available: bool,
    l2_candidate_ready: bool,
}

fn missing_startup_warmups(exact_available: Option<bool>, l2_complete: bool) -> String {
    let mut missing = Vec::new();
    if exact_available.is_none() {
        missing.push("exact");
    }
    if !l2_complete {
        missing.push("l2");
    }
    missing.join(",")
}

fn startup_warmup_timeout(exact_available: Option<bool>, l2_complete: bool) -> String {
    let missing = missing_startup_warmups(exact_available, l2_complete);
    if missing.is_empty() {
        "startup warmup exceeded 5000 ms before publication".to_string()
    } else {
        format!("startup warmup exceeded 5000 ms; incomplete: {missing}")
    }
}

fn collect_startup_warmups(
    receiver: mpsc::Receiver<StartupWarmupCompletion>,
    deadline: Instant,
) -> Result<StartupWarmupReceipt, String> {
    collect_startup_warmups_with_now(receiver, deadline, Instant::now)
}

fn collect_startup_warmups_with_now<Now>(
    receiver: mpsc::Receiver<StartupWarmupCompletion>,
    deadline: Instant,
    mut now: Now,
) -> Result<StartupWarmupReceipt, String>
where
    Now: FnMut() -> Instant,
{
    let mut exact_available = None;
    let mut l2_completion = None;
    while exact_available.is_none() || l2_completion.is_none() {
        let remaining = deadline
            .checked_duration_since(now())
            .ok_or_else(|| startup_warmup_timeout(exact_available, l2_completion.is_some()))?;
        match receiver.recv_timeout(remaining) {
            Ok(StartupWarmupCompletion::Exact { available }) => {
                if exact_available.replace(available).is_some() {
                    return Err("duplicate exact startup completion".to_string());
                }
            }
            Ok(StartupWarmupCompletion::L2 {
                available,
                candidate_ready,
            }) => {
                if l2_completion
                    .replace((available, candidate_ready))
                    .is_some()
                {
                    return Err("duplicate l2 startup completion".to_string());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(startup_warmup_timeout(
                    exact_available,
                    l2_completion.is_some(),
                ));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(format!(
                    "startup warmup worker stopped; incomplete: {}",
                    missing_startup_warmups(exact_available, l2_completion.is_some()),
                ));
            }
        }
        if now() > deadline {
            return Err(startup_warmup_timeout(
                exact_available,
                l2_completion.is_some(),
            ));
        }
    }
    let (l2_available, l2_candidate_ready) = l2_completion.expect("L2 completion checked");
    Ok(StartupWarmupReceipt {
        exact_available: exact_available.expect("exact completion checked"),
        l2_available,
        l2_candidate_ready,
    })
}

async fn complete_startup_warmup(config: lay::config::LayConfig) -> zbus::Result<()> {
    let started = Instant::now();
    let deadline = started + STARTUP_WARMUP_BUDGET;
    let (sender, receiver) = mpsc::channel();

    let exact_sender = sender.clone();
    std::thread::Builder::new()
        .name("lay-exact-layout-warmup".to_string())
        .spawn(move || {
            let exact_started = Instant::now();
            super::trace::record(r#"{"kind":"ibus_exact_authority_warmup","stage":"started"}"#);
            let receipt = lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus();
            if super::trace::enabled() {
                super::trace::record(format!(
                    r#"{{"kind":"ibus_exact_authority_warmup","stage":"completed","available":{},"elapsed_us":{}}}"#,
                    receipt.is_some(),
                    exact_started.elapsed().as_micros(),
                ));
            }
            let _ = exact_sender.send(StartupWarmupCompletion::Exact {
                available: receipt.is_some(),
            });
        })
        .map_err(|error| zbus::Error::Failure(format!("exact startup worker: {error}")))?;

    let l2_sender = sender.clone();
    std::thread::Builder::new()
        .name("lay-l2-ime-startup".to_string())
        .spawn(move || {
            // Keep the lifecycle's synchronous L2 fallback inside this bounded
            // worker rather than blocking the async server executor.
            lay::typing_cpu::TypingCpu::ensure_ime_runtime_warmup_started(config.nanda_autocorrect);
            let available = lay::typing_cpu::TypingCpu::warm_ime_for_profile(&config);
            let candidate_ready = lay::typing_cpu::TypingCpu::ime_candidate_memory_is_warm();
            let _ = l2_sender.send(StartupWarmupCompletion::L2 {
                available,
                candidate_ready,
            });
        })
        .map_err(|error| zbus::Error::Failure(format!("l2 startup worker: {error}")))?;
    drop(sender);

    // Use the existing absolute deadline. Waiting on the channel on this
    // thread would also suspend IBus admission until warmup finishes.
    let receipt = blocking::unblock(move || collect_startup_warmups(receiver, deadline))
        .await
        .map_err(zbus::Error::Failure)?;
    if super::trace::enabled() {
        super::trace::record(format!(
            r#"{{"kind":"ibus_startup_warmup","stage":"completed","exact_available":{},"l2_complete":true,"l2_available":{},"l2_candidate_ready":{},"elapsed_us":{}}}"#,
            receipt.exact_available,
            receipt.l2_available,
            receipt.l2_candidate_ready,
            started.elapsed().as_micros(),
        ));
    }
    Ok(())
}

pub(crate) async fn run(args: &Args) -> zbus::Result<()> {
    let shared = Arc::new(Mutex::new(SharedState::default()));
    let managed_input = managed_input_enabled(args);
    let startup_config = lay::config::LayConfig::load();
    let ibus_connection = LayIbusFactory::listen(
        connection::Builder::ibus(),
        Arc::clone(&shared),
        managed_input,
    )
    .await?;
    let admission_config = AdapterConfig::new(
        ConnectionGeneration(1),
        ["lay-ime-us", "lay-ime-ru"]
            .into_iter()
            .filter_map(EngineProfile::new)
            .collect(),
    )
    .map_err(|error| zbus::Error::Failure(error.to_string()))?;
    let admission = match PendingContextAdapter::subscribe(
        ibus_connection.clone(),
        admission_config,
    )
    .await
    {
        Ok(pending) => match pending.bootstrap().await {
            Ok((admission, mut observer, _bootstrap_identity)) => {
                observer.configure_factory_observation(startup_config.active_layout_backend());
                crate::transport_task::detach(
                    &ibus_connection,
                    async move {
                        if let Err(error) = observer.run().await {
                            super::trace::record(format!(
                                r#"{{"kind":"ibus_context_admission_observer","status":"stopped","error":{:?}}}"#,
                                error.to_string()
                            ));
                        }
                    },
                    "lay-context-admission-observer",
                );
                Some(admission)
            }
            Err(error) => {
                super::trace::record(format!(
                    r#"{{"kind":"ibus_context_admission","status":"bootstrap_unavailable","error":{:?}}}"#,
                    error.to_string()
                ));
                None
            }
        },
        Err(error) => {
            super::trace::record(format!(
                r#"{{"kind":"ibus_context_admission","status":"subscribe_unavailable","error":{:?}}}"#,
                error.to_string()
            ));
            None
        }
    };
    super::space_autocorrect_prefetch::initialize();
    let observe_kde =
        crate::kde::display::requires_direct_placement(startup_config.active_layout_backend());
    complete_startup_warmup(startup_config).await?;
    let bridge = connection::Builder::session().serve_at(
        BUS_PATH,
        LayImeBridge {
            ibus_connection: ibus_connection.clone(),
            shared: Arc::clone(&shared),
            context_admission_required: true,
            admission: admission.clone(),
        },
    );
    let session_connection = publish_bridge(bridge).await?;
    shared.lock().expect("lay ime state poisoned").hint_view = Some(
        super::hint_view::HintViewBus::new(session_connection.clone()),
    );
    let _display_observer = observe_kde.then(|| {
        crate::transport_task::retain(
            &session_connection,
            super::hint_view::observe_kde_display(Arc::clone(&shared), session_connection.clone()),
            "lay-kde-hint-display",
        )
    });
    LayIbusFactory::enable(&ibus_connection, admission).await?;
    claim_factory(&ibus_connection).await?;

    std::future::pending::<()>().await;
    Ok(())
}

async fn claim_factory(bus: &zbus::Connection) -> zbus::Result<()> {
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    // Different session buses can still share this IBus daemon.
    match bus
        .request_name_with_flags(IBUS_ENGINE_NAME, RequestNameFlags::DO_NOT_QUEUE)
        .await?
    {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => Ok(()),
        _ => Err(zbus::Error::NameTaken),
    }
}

async fn publish_bridge(builder: connection::Builder<'_>) -> zbus::Result<zbus::Connection> {
    builder
        .name(BUS_NAME)
        // zbus defaults to both replacement flags. A second activation
        // must exit before publishing a factory for the first engine's field.
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .build()
        .await
}

fn managed_input_enabled(args: &Args) -> bool {
    if args.managed {
        return true;
    }
    std::env::var("LAY_IME_MANAGED")
        .ok()
        .is_some_and(|value| matches!(value.as_str(), "1" | "true" | "yes" | "on"))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::{
        collect_startup_warmups, collect_startup_warmups_with_now, StartupWarmupCompletion,
    };

    #[test]
    fn factory_refuses_early_calls_and_answers_after_startup_without_admission() {
        use super::{claim_factory, Arc, LayIbusFactory, Mutex, SharedState, IBUS_ENGINE_NAME};
        use crate::isolated_bus::PrivateBus;
        use crate::protocol::IBUS_FACTORY_PATH;
        use zbus::{connection, OwnedObjectPath};
        let bus = PrivateBus::start();
        zbus::block_on(async {
            let client = || connection::Builder::address(bus.address.as_str());
            let shared = Arc::new(Mutex::new(SharedState::default()));
            let server = LayIbusFactory::listen(client(), Arc::clone(&shared), false)
                .await
                .unwrap();
            let caller = client().build().await.unwrap();
            let send = |dest: String| {
                let caller = &caller;
                async move {
                    caller
                        .call_method(
                            Some(dest.as_str()),
                            IBUS_FACTORY_PATH,
                            Some("org.freedesktop.IBus.Factory"),
                            "CreateEngine",
                            &"lay-ime-us",
                        )
                        .await
                }
            };
            let unique = server.unique_name().unwrap().as_str().to_owned();
            let before = shared.lock().unwrap().next_engine_id;
            let early = send(unique).await.unwrap_err();
            assert!(matches!(early, zbus::Error::FDO(ref err)
                if matches!(err.as_ref(), zbus::fdo::Error::Failed(s) if s == "factory not ready")));
            assert_eq!(shared.lock().unwrap().next_engine_id, before);

            // None is a completed startup without admission. It is distinct
            // from a factory called before the bootstrap has finished.
            LayIbusFactory::enable(&server, None).await.unwrap();
            assert!(LayIbusFactory::enable(&server, None).await.is_err());
            claim_factory(&server).await.unwrap();
            let ready = send(IBUS_ENGINE_NAME.to_owned()).await.unwrap();
            let path = ready.body().deserialize::<OwnedObjectPath>().unwrap();
            assert_eq!(
                path.as_str(),
                format!("/io/github/radislabus_star/LayIme/engine/lay_ime_us/{before}")
            );
            assert_eq!(shared.lock().unwrap().next_engine_id, before + 1);
            assert!(server.release_name(IBUS_ENGINE_NAME).await.unwrap());
        });
    }

    #[test]
    fn bridge_refuses_parallel_activation_and_allows_clean_restart() {
        use super::{claim_factory, publish_bridge, BUS_NAME, IBUS_ENGINE_NAME};
        use crate::isolated_bus::PrivateBus;
        let bus = PrivateBus::start();
        zbus::block_on(async {
            let client = || zbus::connection::Builder::address(bus.address.as_str());
            let legacy = || async { client().name(BUS_NAME).build().await };
            let original = legacy().await.unwrap();
            assert!(matches!(
                publish_bridge(client()).await,
                Err(zbus::Error::NameTaken)
            ));
            assert!(original.release_name(BUS_NAME).await.unwrap());

            let active = publish_bridge(client()).await.unwrap();
            assert!(matches!(
                publish_bridge(client()).await,
                Err(zbus::Error::NameTaken)
            ));
            assert!(matches!(legacy().await, Err(zbus::Error::NameTaken)));
            assert!(active.release_name(BUS_NAME).await.unwrap());
            let replacement = publish_bridge(client()).await.unwrap();
            assert!(replacement.release_name(BUS_NAME).await.unwrap());

            // A separate session bus can admit the other bridge. Its IBus
            // connection must still fail while this factory is live.
            let factory = client().build().await.unwrap();
            let other = client().build().await.unwrap();
            factory.request_name(IBUS_ENGINE_NAME).await.unwrap();
            assert!(matches!(
                claim_factory(&other).await,
                Err(zbus::Error::NameTaken)
            ));
            assert!(factory.release_name(IBUS_ENGINE_NAME).await.unwrap());
            claim_factory(&other).await.unwrap();
            assert!(matches!(
                factory.request_name(IBUS_ENGINE_NAME).await,
                Err(zbus::Error::NameTaken)
            ));
            assert!(matches!(
                claim_factory(&factory).await,
                Err(zbus::Error::NameTaken)
            ));
            assert!(other.release_name(IBUS_ENGINE_NAME).await.unwrap());
            claim_factory(&factory).await.unwrap();
        });
    }

    #[test]
    fn startup_gate_accepts_completed_unavailable_exact_capability() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(StartupWarmupCompletion::L2 {
                available: false,
                candidate_ready: false,
            })
            .unwrap();
        sender
            .send(StartupWarmupCompletion::Exact { available: false })
            .unwrap();
        drop(sender);

        let receipt = collect_startup_warmups(receiver, Instant::now() + Duration::from_secs(1))
            .expect("completed unavailable capability still permits publication");

        assert!(!receipt.exact_available);
        assert!(!receipt.l2_available);
        assert!(!receipt.l2_candidate_ready);
    }

    #[test]
    fn startup_gate_reports_worker_loss_before_publication() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(StartupWarmupCompletion::Exact { available: true })
            .unwrap();
        drop(sender);

        let error = collect_startup_warmups(receiver, Instant::now() + Duration::from_secs(1))
            .expect_err("missing L2 completion must fail closed");

        assert_eq!(error, "startup warmup worker stopped; incomplete: l2");
    }

    #[test]
    fn startup_gate_uses_one_absolute_deadline_after_partial_completion() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(StartupWarmupCompletion::Exact { available: true })
            .unwrap();
        let base = Instant::now();
        let calls = Cell::new(0_u8);

        let error =
            collect_startup_warmups_with_now(receiver, base + Duration::from_secs(1), || {
                let call = calls.get();
                calls.set(call + 1);
                if call == 0 {
                    base
                } else {
                    base + Duration::from_secs(2)
                }
            })
            .expect_err("the deadline must not reset after exact completion");

        assert_eq!(error, "startup warmup exceeded 5000 ms; incomplete: l2");
    }

    #[test]
    fn startup_gate_rejects_conflicting_worker_completion() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(StartupWarmupCompletion::Exact { available: true })
            .unwrap();
        sender
            .send(StartupWarmupCompletion::Exact { available: false })
            .unwrap();
        sender
            .send(StartupWarmupCompletion::L2 {
                available: true,
                candidate_ready: true,
            })
            .unwrap();

        let error = collect_startup_warmups(receiver, Instant::now() + Duration::from_secs(1))
            .expect_err("duplicate worker completion must fail closed");

        assert_eq!(error, "duplicate exact startup completion");
    }

    #[test]
    fn startup_gate_rejects_completion_observed_after_deadline() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(StartupWarmupCompletion::Exact { available: true })
            .unwrap();
        sender
            .send(StartupWarmupCompletion::L2 {
                available: true,
                candidate_ready: true,
            })
            .unwrap();
        let base = Instant::now();
        let calls = Cell::new(0_u8);

        let error =
            collect_startup_warmups_with_now(receiver, base + Duration::from_secs(1), || {
                let call = calls.get();
                calls.set(call + 1);
                if call < 3 {
                    base
                } else {
                    base + Duration::from_secs(2)
                }
            })
            .expect_err("late final completion must not publish readiness");

        assert_eq!(error, "startup warmup exceeded 5000 ms before publication");
    }
}
