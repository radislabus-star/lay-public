use super::*;

pub(super) async fn send_changes(peer: &ControlledPeer, count: usize) {
    for index in 0..count {
        let signal = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
            .sender(IBUS_SENDER)
            .build(&format!("other-{index}"))
            .unwrap();
        peer.connection.send(&signal).await.unwrap();
    }
}

async fn starting_pair() -> (PendingContextAdapter, ControlledPeer) {
    let (connection, peer) = controlled_pair().await;
    let config = AdapterConfig::new(ConnectionGeneration(1), vec![profile("lay-us")]).unwrap();
    let pending = PendingContextAdapter::subscribe(connection, config)
        .await
        .unwrap();
    (pending, peer)
}

fn within_startup_test(f: impl Future<Output = ()>) {
    zbus::block_on(future::or(f, async {
        async_io::Timer::after(Duration::from_secs(2)).await;
        panic!("private IBus startup stalled");
    }));
}

#[test]
fn startup_preserves_each_change_before_the_first_and_last_reply() {
    within_startup_test(async {
        for (step, count) in [
            (3, LIFECYCLE_QUEUE),
            (3, LIFECYCLE_QUEUE + 1),
            (0, KEY_QUEUE),
        ] {
            let (pending, mut peer) = starting_pair().await;
            let (result, ()) = future::zip(
                pending.bootstrap(),
                serve_bootstrap_with_changes(&mut peer, Some("lay-us"), true, Some((step, count))),
            )
            .await;
            let (adapter, mut observer, identity) = result.unwrap();
            assert_eq!(identity.profile, GlobalProfile::Lay(profile("lay-us")));
            // Cross from the prefetched prefix into the live stream. Any lost,
            // duplicated or reordered event is visible in the profile sequence.
            let last = Message::signal(IBUS_PATH, IBUS_INTERFACE, "GlobalEngineChanged")
                .sender(IBUS_SENDER)
                .build(&"lay-us")
                .unwrap();
            peer.connection.send(&last).await.unwrap();
            for index in 0..=count {
                assert!(observer.process_next().await.unwrap());
                let expected = if index == count {
                    GlobalProfile::Lay(profile("lay-us"))
                } else {
                    GlobalProfile::Foreign(profile(&format!("other-{index}")))
                };
                assert_eq!(adapter.shared.reducer.lock().unwrap().profile, expected);
                assert!(adapter.current_token().is_none());
            }
        }
    });
}

#[test]
fn startup_overflow_refuses_an_incomplete_history() {
    within_startup_test(async {
        let (pending, mut peer) = starting_pair().await;
        let (result, ()) = future::zip(pending.bootstrap(), async {
            let _call = next_peer_message(&mut peer).await;
            send_changes(&peer, KEY_QUEUE + 1).await;
            // Keep the connection open. No reply may hide a lost notification.
        })
        .await;
        assert!(matches!(
            result,
            Err(AdapterError::InvalidBootstrap(
                "startup message count exceeded"
            ))
        ));
    });
}

#[test]
fn startup_cancellation_precedes_buffered_events() {
    within_startup_test(async {
        let (pending, mut peer) = starting_pair().await;
        let (result, ()) = future::zip(
            pending.bootstrap(),
            serve_bootstrap_with_changes(
                &mut peer,
                Some("lay-us"),
                true,
                Some((0, LIFECYCLE_QUEUE + 1)),
            ),
        )
        .await;
        let (adapter, mut observer, _) = result.unwrap();
        assert!(!observer.startup_prefix.is_empty());
        observer.fail_closed();
        assert!(matches!(
            observer.process_next().await,
            Err(AdapterError::Cancelled)
        ));
        assert_eq!(
            adapter.shared.reducer.lock().unwrap().profile,
            GlobalProfile::Lay(profile("lay-us"))
        );
        assert!(adapter.current_owner().is_none());
    });
}

fn owner_change(old: &str, new: &str) -> Message {
    Message::signal(DBUS_PATH, DBUS_INTERFACE, "NameOwnerChanged")
        .sender(DISPATCH_SENDER)
        .build(&(IBUS_NAME, old, new))
        .unwrap()
}

#[test]
fn startup_replays_owner_replacement_before_any_later_event() {
    within_startup_test(async {
        for (old, next, revoked) in [
            (IBUS_SENDER, ":1.77", true),
            (IBUS_SENDER, "", true),
            (IBUS_SENDER, IBUS_SENDER, false),
            (":1.71", IBUS_SENDER, false),
        ] {
            let (pending, mut peer) = starting_pair().await;
            let (ready, ()) = future::zip(pending.bootstrap(), async {
                peer.connection
                    .send(&owner_change(old, next))
                    .await
                    .unwrap();
                send_changes(&peer, 2 * LIFECYCLE_QUEUE + 1).await;
                serve_bootstrap(&mut peer, "lay-us").await;
            })
            .await;
            let (adapter, mut observer, _) = ready.unwrap();
            assert!(!observer.startup_prefix.is_empty());
            assert!(observer.process_next().await.unwrap());
            assert_eq!(adapter.shared.cancelled.load(Ordering::Acquire), revoked);
            if revoked {
                assert!(matches!(
                    observer.process_next().await,
                    Err(AdapterError::Cancelled)
                ));
                assert!(adapter.current_token().is_none());
            } else {
                assert!(observer.process_next().await.unwrap());
                assert_eq!(
                    adapter.shared.reducer.lock().unwrap().profile,
                    GlobalProfile::Foreign(profile("other-0"))
                );
            }
        }
    });
}

#[test]
fn direct_owner_replacement_cancels_the_outstanding_marker() {
    within_startup_test(async {
        let mut h = bootstrap_harness().await;
        h.adapter
            .start_native_activation(
                engine_path(TARGET_PATH),
                context(CONTEXT_PATH),
                Default::default(),
            )
            .unwrap();
        let marker = next_peer_message(&mut h.peer).await;
        assert_eq!(marker.header().member().unwrap().as_str(), MARKER_MEMBER);
        let nonce = marker.body().deserialize::<u64>().unwrap();
        assert_eq!(
            h.adapter
                .shared
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .nonce
                .0,
            nonce
        );
        h.peer
            .connection
            .send(&owner_change(IBUS_SENDER, ":1.77"))
            .await
            .unwrap();
        assert!(h.observer.process_next().await.unwrap());
        assert!(h.adapter.shared.pending.lock().unwrap().is_none());
        assert!(h.adapter.shared.ready_activation.lock().unwrap().is_none());
        let reply = Message::signal(MARKER_PATH, MARKER_INTERFACE, MARKER_MEMBER)
            .sender(ADAPTER_SENDER)
            .build(&nonce)
            .unwrap();
        h.peer.connection.send(&reply).await.unwrap();
        assert!(matches!(
            h.observer.process_next().await,
            Err(AdapterError::Cancelled)
        ));
        assert!(h
            .adapter
            .try_finish_activation_for(&engine_path(TARGET_PATH))
            .unwrap()
            .is_none());
        assert!(h.adapter.current_token().is_none());
        assert!(h.adapter.current_owner().is_none());
    });
}

#[test]
fn revoked_bridge_stops_before_a_late_ping_can_send_a_marker() {
    within_startup_test(async {
        let mut h = bootstrap_harness().await;
        let _grant = complete_native_activation(&mut h).await;
        let adapter = h.adapter.clone();
        let reply = async {
            let ping = next_peer_message(&mut h.peer).await;
            assert_eq!(ping.header().member().unwrap().as_str(), "Ping");
            let value = ping.body().deserialize::<OwnedValue>().unwrap();
            h.peer
                .connection
                .send(&owner_change(IBUS_SENDER, ":1.77"))
                .await
                .unwrap();
            assert!(h.observer.process_next().await.unwrap());
            assert!(adapter.shared.cancelled.load(Ordering::Acquire));
            h.peer
                .connection
                .reply(&ping.header(), &value)
                .await
                .unwrap();
        };
        let (begin, ()) = future::zip(adapter.begin_bridge_fence(), reply).await;
        assert!(matches!(begin, Err(AdapterError::Cancelled)));
        assert!(matches!(
            adapter.begin_bridge_fence().await,
            Err(AdapterError::Cancelled)
        ));
        assert!(adapter.shared.pending.lock().unwrap().is_none());
        assert!(adapter.current_token().is_none());

        // A real packet marks the end of outbound traffic. A queued barrier
        // or a new Ping would arrive ahead of it on the same connection.
        let end = Message::signal("/org/lay/Fence", "org.lay.Fence", "Arrived")
            .sender(ADAPTER_SENDER)
            .build(&())
            .unwrap();
        h.connection.send(&end).await.unwrap();
        assert_eq!(
            next_peer_message(&mut h.peer)
                .await
                .primary_header()
                .serial_num(),
            end.primary_header().serial_num()
        );
    });
}

mod registrations {
    use super::*;
    use std::collections::BTreeSet;

    // A bus client must actually transmit AddMatch. The P2P server is a
    // private stand-in for the daemon. No system or user bus is consulted.
    async fn pair() -> (Connection, ControlledPeer) {
        let (client, bus) = UnixStream::pair().unwrap();
        let server = async {
            let incoming = connection::Builder::unix_stream(bus)
                .server(zbus::Guid::generate())
                .p2p()
                .build_message_stream()
                .await
                .unwrap();
            let mut peer = ControlledPeer {
                connection: Connection::from(&incoming),
                incoming,
                detached_callback_reply_serials: Default::default(),
                requested_callback_replies: Default::default(),
            };
            let hello = next_peer_message_raw(&mut peer).await;
            assert_eq!(hello.header().member().unwrap().as_str(), "Hello");
            peer.connection
                .reply(&hello.header(), &(ADAPTER_SENDER,))
                .await
                .unwrap();
            peer
        };
        let (client, peer) =
            future::zip(connection::Builder::unix_stream(client).build(), server).await;
        let client = client.unwrap();
        assert!(client.is_bus());
        assert_eq!(client.unique_name().unwrap().as_str(), ADAPTER_SENDER);
        (client, peer)
    }

    async fn add(peer: &mut ControlledPeer, kind: &str, rules: &mut BTreeSet<String>) -> Message {
        let call = next_peer_message_raw(peer).await;
        assert_eq!(call.header().member().unwrap().as_str(), "AddMatch");
        let rule = call.body().deserialize::<String>().unwrap();
        assert!(rule.contains(kind), "unexpected rule {rule}");
        assert!(rules.insert(rule));
        call
    }

    async fn removed(peer: &mut ControlledPeer, mut remaining: BTreeSet<String>) {
        let done = future::or(
            async {
                while !remaining.is_empty() {
                    let call = next_peer_message_raw(peer).await;
                    assert_eq!(call.header().member().unwrap().as_str(), "RemoveMatch");
                    let rule = call.body().deserialize::<String>().unwrap();
                    assert!(remaining.remove(&rule), "unexpected removal {rule}");
                    if !call
                        .primary_header()
                        .flags()
                        .contains(zbus::message::Flags::NO_REPLY_EXPECTED)
                    {
                        peer.connection.reply(&call.header(), &()).await.unwrap();
                    }
                }
                true
            },
            async {
                async_io::Timer::after(Duration::from_secs(1)).await;
                false
            },
        )
        .await;
        assert!(done, "unremoved private bus rules: {remaining:?}");
    }

    fn config() -> AdapterConfig {
        AdapterConfig::new(ConnectionGeneration(1), vec![profile("lay-us")]).unwrap()
    }

    #[test]
    fn registration_drains_an_earlier_rule_and_observer_drop_releases_three_rules() {
        within_startup_test(async {
            let (client, mut peer) = pair().await;
            let (result, rules) = future::zip(
                PendingContextAdapter::subscribe(client.clone(), config()),
                async {
                    let mut rules = BTreeSet::new();
                    for kind in ["GlobalEngineChanged", MARKER_MEMBER, "NameOwnerChanged"] {
                        let call = add(&mut peer, kind, &mut rules).await;
                        if kind == MARKER_MEMBER {
                            send_changes(&peer, LIFECYCLE_QUEUE + 1).await;
                        }
                        peer.connection.reply(&call.header(), &()).await.unwrap();
                    }
                    rules
                },
            )
            .await;
            let (ready, ()) = future::zip(
                result.unwrap().bootstrap(),
                serve_bootstrap(&mut peer, "lay-us"),
            )
            .await;
            let (adapter, mut observer, _) = ready.unwrap();
            assert!(!observer.startup_prefix.is_empty());
            for i in 0..=LIFECYCLE_QUEUE {
                assert!(observer.process_next().await.unwrap());
                assert_eq!(
                    adapter.shared.reducer.lock().unwrap().profile,
                    GlobalProfile::Foreign(profile(&format!("other-{i}")))
                );
            }
            drop(observer);
            assert!(adapter.shared.cancelled.load(Ordering::Acquire));
            removed(&mut peer, rules).await;
            drop(client);
        });
    }

    #[test]
    fn interrupted_add_match_releases_already_applied_broker_rule() {
        within_startup_test(async {
            let (client, mut peer) = pair().await;
            let (result, (rules, late)) = future::zip(
                PendingContextAdapter::subscribe(client.clone(), config()),
                async {
                    let mut rules = BTreeSet::new();
                    let first = add(&mut peer, "GlobalEngineChanged", &mut rules).await;
                    peer.connection.reply(&first.header(), &()).await.unwrap();
                    // The broker has applied the second rule. Its reply is
                    // deliberately withheld until the first stream overflows.
                    let second = add(&mut peer, MARKER_MEMBER, &mut rules).await;
                    send_changes(&peer, KEY_QUEUE + 1).await;
                    (rules, second)
                },
            )
            .await;
            assert!(matches!(
                result,
                Err(AdapterError::InvalidBootstrap(
                    "startup message count exceeded"
                ))
            ));
            peer.connection.reply(&late.header(), &()).await.unwrap();
            // The real server also retains its IBus connection after failure.
            removed(&mut peer, rules).await;
            drop(client);
        });
    }
}
