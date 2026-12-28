use event_listener::Event;
use std::future::Future;
use std::sync::{
    atomic::{AtomicUsize, Ordering::SeqCst},
    Arc,
};
use zbus::{connection::Builder, Connection};

#[derive(Default)]
struct Witness {
    started: Event,
    release: Event,
    ended: Event,
    polls: AtomicUsize,
    completed: AtomicUsize,
    drops: AtomicUsize,
}

struct Finish(Arc<Witness>);

impl Drop for Finish {
    fn drop(&mut self) {
        self.0.drops.fetch_add(1, SeqCst);
        self.0.ended.notify(usize::MAX);
    }
}

impl Witness {
    fn work(self: &Arc<Self>) -> impl Future<Output = ()> + Send + 'static {
        // Construct before the first poll. Cancellation must release this
        // witness even when no task body ever entered.
        let finish = Finish(self.clone());
        async move {
            let item = &finish.0;
            let release = item.release.listen();
            item.polls.fetch_add(1, SeqCst);
            item.started.notify(usize::MAX);
            release.await;
            item.completed.fetch_add(1, SeqCst);
        }
    }

    fn assert_counts(&self, polls: usize, completed: usize, drops: usize) {
        assert_eq!(self.polls.load(SeqCst), polls);
        assert_eq!(self.completed.load(SeqCst), completed);
        assert_eq!(self.drops.load(SeqCst), drops);
    }
}

fn isolated<F: Future<Output = ()>>(test: impl FnOnce(Connection) -> F) {
    zbus::block_on(futures_lite::future::or(
        async {
            async_io::Timer::after(std::time::Duration::from_secs(3)).await;
            panic!("test task or lifetime witness did not complete");
        },
        async {
            let (left, right) = std::os::unix::net::UnixStream::pair().unwrap();
            let (server, client) = futures_lite::future::zip(
                Builder::unix_stream(left)
                    .server(zbus::Guid::generate())
                    .p2p()
                    .build(),
                Builder::unix_stream(right).p2p().build(),
            )
            .await;
            let _server = server.unwrap();
            test(client.unwrap()).await;
        },
    ));
}

#[test]
fn retained_dropped_before_first_poll_releases_capture() {
    isolated(|connection| async move {
        let w = Arc::new(Witness::default());
        let ended = w.ended.listen();
        drop(super::retain(&connection, w.work(), "held-before-poll"));
        ended.await;
        w.assert_counts(0, 0, 1);
    });
}

#[test]
fn retained_cancels_only_after_last_holder_drops() {
    isolated(|connection| async move {
        let w = Arc::new(Witness::default());
        let started = w.started.listen();
        let ended = w.ended.listen();
        let owner = Arc::new(super::retain(&connection, w.work(), "held-after-poll"));
        let other_owner = owner.clone();
        started.await;
        drop(owner);
        w.assert_counts(1, 0, 0);
        drop(other_owner);
        ended.await;
        w.release.notify(usize::MAX);
        w.assert_counts(1, 0, 1);
    });
}

#[test]
fn detached_survives_caller_and_finishes_once() {
    isolated(|connection| async move {
        let w = Arc::new(Witness::default());
        let started = w.started.listen();
        let ended = w.ended.listen();
        super::detach(&connection, w.work(), "detached");
        started.await;
        w.assert_counts(1, 0, 0);
        w.release.notify(usize::MAX);
        ended.await;
        w.assert_counts(1, 1, 1);
    });
}

#[test]
fn retained_wait_observes_exactly_one_completed_body() {
    isolated(|connection| async move {
        let w = Arc::new(Witness::default());
        let started = w.started.listen();
        let mut task = super::retain(&connection, w.work(), "held-completion");
        started.await;
        w.assert_counts(1, 0, 0);
        w.release.notify(usize::MAX);
        task.wait().await.unwrap();
        drop(task);
        w.assert_counts(1, 1, 1);
    });
}
