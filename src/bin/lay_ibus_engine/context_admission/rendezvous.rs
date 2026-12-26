use std::collections::VecDeque;
use std::future::{poll_fn, Future};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::task::Poll;
use std::time::{Duration, Instant};

use event_listener::{Event, EventListener};

use super::{
    ConnectionGeneration, HeaderKey, IngressStamp, OwnerGeneration, PendingLiteralInputReceipt,
};

pub(crate) const CALLBACK_RENDEZVOUS_BUDGET: Duration = Duration::from_micros(1_000);
const DEFAULT_STAMP_CAPACITY: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RendezvousGuard {
    pub(crate) connection: ConnectionGeneration,
    pub(crate) owner: OwnerGeneration,
    pub(crate) revocation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RendezvousFailure {
    Revoked,
    Evicted,
    ObserverTerminated,
    Poisoned,
    Timeout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "Keep callback stamps inline; the production outcome has a tested 224-byte budget"
)]
pub(crate) enum RendezvousOutcome<P> {
    Stamp(IngressStamp<P>),
    Failed(RendezvousFailure),
}

#[derive(Debug)]
enum CallbackRecord<P> {
    Observed(IngressStamp<P>),
    // Native callback completion is not an ingress stamp: it has no receive
    // position and grants no word authority. It shares the existing bound.
    CompletedKey {
        header: HeaderKey,
        key: (u32, u32, u32),
        owner: OwnerGeneration,
    },
}

impl<P> CallbackRecord<P> {
    fn is_pending_literal(&self) -> bool {
        matches!(self, Self::Observed(stamp)
            if matches!(stamp.disposition, super::IngressDisposition::PendingLiteral(_)))
    }

    fn header(&self) -> &HeaderKey {
        match self {
            Self::Observed(stamp) => &stamp.header,
            Self::CompletedKey { header, .. } => header,
        }
    }

    fn is_completed_press(&self) -> bool {
        matches!(self, Self::CompletedKey { key, .. } if crate::protocol::is_key_press(key.2))
    }
}

#[derive(Debug)]
struct StampState<P> {
    connection: ConnectionGeneration,
    owner: OwnerGeneration,
    revocation: u64,
    eviction: u64,
    terminated: bool,
    stamps: VecDeque<CallbackRecord<P>>,
}

#[derive(Debug)]
pub(crate) struct CallbackStampStore<P = zbus::message::Sequence> {
    capacity: usize,
    state: Mutex<StampState<P>>,
    changed: Event,
    waiters: AtomicUsize,
    // Hint only. Ordinary presses need no extra mutex or ring scan.
    may_have_completed_press: AtomicBool,
}

impl<P> CallbackStampStore<P>
where
    P: Clone,
{
    pub(crate) fn new(connection: ConnectionGeneration, owner: OwnerGeneration) -> Self {
        Self::with_capacity(connection, owner, DEFAULT_STAMP_CAPACITY)
    }

    pub(crate) fn with_capacity(
        connection: ConnectionGeneration,
        owner: OwnerGeneration,
        capacity: usize,
    ) -> Self {
        assert!(capacity > 0, "callback stamp capacity must be positive");
        Self {
            capacity,
            state: Mutex::new(StampState {
                connection,
                owner,
                revocation: 1,
                eviction: 0,
                terminated: false,
                stamps: VecDeque::with_capacity(capacity),
            }),
            changed: Event::new(),
            waiters: AtomicUsize::new(0),
            may_have_completed_press: AtomicBool::new(false),
        }
    }

    /// Observer hot path: one short mutex, then notification after unlock.
    pub(crate) fn publish(&self, stamp: IngressStamp<P>) -> bool {
        let (accepted, notify) = {
            let Ok(mut state) = self.state.lock() else {
                self.changed.notify(usize::MAX);
                return false;
            };
            if state.terminated {
                return false;
            }
            if stamp.header.connection != state.connection
                || state
                    .stamps
                    .iter()
                    .any(|existing| existing.header() == &stamp.header)
            {
                state.revocation = next_generation(state.revocation);
                // Publication failure is followed by observer termination.
                // Until then, missing metadata must not look like completion.
                state.stamps.retain(CallbackRecord::is_pending_literal);
                (false, true)
            } else {
                if state.stamps.len() == self.capacity {
                    // An unfinished literal is a Ready obligation, not a
                    // disposable rendezvous cache entry. Exhaustion follows
                    // the observer's existing fail-closed publication path.
                    let Some(index) = state
                        .stamps
                        .iter()
                        .position(|record| !record.is_pending_literal())
                    else {
                        return false;
                    };
                    state.stamps.remove(index);
                    state.eviction = next_generation(state.eviction);
                }
                state.stamps.push_back(CallbackRecord::Observed(stamp));
                (true, true)
            }
        };
        if notify {
            self.changed.notify(usize::MAX);
        }
        accepted
    }

    /// Ready installation may not overtake callbacks already observed for its
    /// acquisition. These stamps are provenance only, never word authority.
    pub(crate) fn pending_literal_callbacks_completed(
        &self,
        matches: impl Fn(&PendingLiteralInputReceipt) -> bool,
    ) -> bool {
        self.state.lock().is_ok_and(|state| {
            !state.terminated
                && !state.stamps.iter().any(|record| {
                    matches!(record, CallbackRecord::Observed(stamp)
                        if matches!(&stamp.disposition,
                            super::IngressDisposition::PendingLiteral(receipt) if matches(receipt)))
                })
        })
    }

    /// Retire only this completed literal callback; do not manufacture an owned
    /// callback or retain a second completion ledger.
    pub(crate) fn complete_pending_literal(
        &self,
        header: &HeaderKey,
        receipt: &PendingLiteralInputReceipt,
    ) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state.terminated || header.connection != state.connection {
            return false;
        }
        let Some(index) = state.stamps.iter().position(|record| {
            matches!(record, CallbackRecord::Observed(stamp)
                if &stamp.header == header
                    && matches!(&stamp.disposition,
                        super::IngressDisposition::PendingLiteral(recorded) if recorded == receipt))
        }) else {
            return false;
        };
        state.stamps.remove(index);
        drop(state);
        self.changed.notify(usize::MAX);
        true
    }

    /// Complete only a callback whose ingress is still absent. An existing
    /// observed key keeps its original admission/settlement path.
    pub(crate) fn record_completed_release(
        &self,
        header: HeaderKey,
        key: (u32, u32, u32),
        guard: RendezvousGuard,
    ) -> bool {
        crate::protocol::is_text_inert_legacy_release(key.0, key.2)
            && self.record_completed_key(header, key, guard)
    }

    pub(crate) fn record_completed_press(
        &self,
        header: HeaderKey,
        key: (u32, u32, u32),
        guard: RendezvousGuard,
    ) -> bool {
        crate::protocol::is_key_press(key.2)
            && !crate::protocol::is_shift_key(key.0)
            && !crate::protocol::has_command_modifier(key.2)
            && self.record_completed_key(header, key, guard)
    }

    fn record_completed_key(
        &self,
        header: HeaderKey,
        key: (u32, u32, u32),
        guard: RendezvousGuard,
    ) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state.terminated
            || header.connection != state.connection
            || state.connection != guard.connection
            || state.owner != guard.owner
            || state.revocation != guard.revocation
            || state.stamps.iter().any(|record| record.header() == &header)
        {
            return false;
        }
        if state.stamps.len() == self.capacity {
            // Do not spend another unobserved completion merely to record one.
            let Some(index) = state.stamps.iter().position(|record| {
                matches!(record, CallbackRecord::Observed(_)) && !record.is_pending_literal()
            }) else {
                return false;
            };
            state.stamps.remove(index);
            state.eviction = next_generation(state.eviction);
        }
        state.stamps.push_back(CallbackRecord::CompletedKey {
            header,
            key,
            owner: guard.owner,
        });
        if crate::protocol::is_key_press(key.2) {
            self.may_have_completed_press.store(true, Ordering::Release);
        }
        drop(state);
        self.changed.notify(usize::MAX);
        true
    }

    pub(crate) fn take_completed_press(&self, header: &HeaderKey, key: (u32, u32, u32)) -> bool {
        if !self.may_have_completed_press.load(Ordering::Acquire) {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state.terminated || header.connection != state.connection {
            return false;
        }
        // A conflicting canonical body must still enter normal admission.
        // Discard the stale completion so it cannot collide at publication.
        let record = state
            .stamps
            .iter()
            .position(|record| record.is_completed_press() && record.header() == header)
            .and_then(|index| state.stamps.remove(index));
        self.may_have_completed_press.store(
            state.stamps.iter().any(CallbackRecord::is_completed_press),
            Ordering::Release,
        );
        matches!(record, Some(CallbackRecord::CompletedKey { key: recorded, .. }) if recorded == key)
    }

    /// Canonical ingress consumes an exact one-shot completion fact. It can
    /// retire late metadata across revocation, never authorize a successor.
    pub(crate) fn take_completed_release(
        &self,
        header: &HeaderKey,
        key: (u32, u32, u32),
    ) -> Option<OwnerGeneration> {
        let mut state = self.state.lock().ok()?;
        if state.terminated || header.connection != state.connection {
            return None;
        }
        let index = state.stamps.iter().position(|record| {
            matches!(record,
            CallbackRecord::CompletedKey { header: recorded, key: recorded_key, .. }
                if recorded == header && *recorded_key == key)
        })?;
        let CallbackRecord::CompletedKey { owner, .. } = state.stamps.remove(index)? else {
            return None;
        };
        Some(owner)
    }

    pub(crate) fn guard(&self) -> Option<RendezvousGuard> {
        let state = self.state.lock().ok()?;
        Some(RendezvousGuard {
            connection: state.connection,
            owner: state.owner,
            revocation: state.revocation,
        })
    }

    /// Read existing, bounded ingress metadata only. A delayed FocusIn cannot
    /// become current again after a newer focus event entered this connection.
    /// The caller holds the reducer lock, as does focus-stamp publication, so
    /// this refusal and request creation cannot straddle a FocusOut ingress.
    pub(crate) fn is_current_focus(&self, path: &str, position: &P) -> bool
    where
        P: Ord,
    {
        let Ok(state) = self.state.lock() else {
            return false;
        };
        if state.terminated
            || !state.stamps.iter().any(|record| {
                matches!(record, CallbackRecord::Observed(stamp)
                    if stamp.position == *position
                        && stamp.header.path == path
                        && matches!(stamp.header.member.as_str(), "FocusIn" | "FocusInId"))
            })
        {
            return false;
        }
        !state.stamps.iter().any(|record| {
            matches!(record, CallbackRecord::Observed(stamp)
                if stamp.position > *position
                    && (matches!(stamp.header.member.as_str(), "FocusIn" | "FocusInId")
                        || stamp.header.path == path
                            && matches!(stamp.header.member.as_str(), "FocusOut" | "FocusOutId")))
        })
    }

    /// Read only the bounded ordered observer history under the reducer lock.
    /// No inferred focus from a missing stamp or from a D-Bus serial number.
    pub(super) fn native_refocus_before_shortcut_release(
        &self,
        blur: &P,
        owner: &super::EngineOwner,
        keys: &VecDeque<super::UnsettledKey>,
    ) -> bool
    where
        P: Ord,
    {
        use super::{BlurRelease, IngressDisposition::Key};
        let Ok(state) = self.state.lock() else {
            return false;
        };
        if state.terminated || keys.is_empty() {
            return false;
        }
        let mut focused = false;
        let mut pending = keys.iter();
        let mut expected = BlurRelease::Shortcut;
        for record in &state.stamps {
            let CallbackRecord::Observed(stamp) = record else {
                continue;
            };
            if stamp.position <= *blur {
                continue;
            }
            match stamp.header.member.as_str() {
                "FocusInId" if expected == BlurRelease::Shortcut => {
                    focused = stamp.header.path == owner.path.as_str()
                }
                "FocusIn" | "FocusInId" | "FocusOut" | "FocusOutId" => focused = false,
                "ProcessKeyEvent" if stamp.header.path == owner.path.as_str() => {
                    let Some(key) = pending.next() else {
                        return false;
                    };
                    if !focused
                        || key.owner != *owner
                        || stamp.header != key.header
                        || !matches!(&stamp.disposition, Key {owner: observed, blur_shortcut_release:Some(kind),..}
                        if *kind==expected && observed==owner)
                    {
                        return false;
                    }
                    expected = BlurRelease::Modifier;
                }
                _ => {}
            }
        }
        focused && pending.len() == 0
    }

    /// A release already received for this same focus can be followed by
    /// releases of the remaining modifiers before the marker arrives.
    pub(super) fn shortcut_after_focus(&self, path: &str, position: &P) -> bool
    where
        P: Ord,
    {
        self.state.lock().is_ok_and(|state| {
            !state.terminated
                && state.stamps.iter().any(|record| {
                    matches!(record, CallbackRecord::Observed(stamp)
                    if stamp.position > *position && stamp.header.path==path
                        && matches!(stamp.disposition,super::IngressDisposition::Key {
                            blur_shortcut_release:Some(super::BlurRelease::Shortcut),..
                        }))
                })
        })
    }

    pub(crate) fn replace_owner(&self, owner: OwnerGeneration) {
        if let Ok(mut state) = self.state.lock() {
            state.owner = owner;
            state.revocation = next_generation(state.revocation);
            // Retain bounded typed stamps so a handler delayed across owner
            // replacement can identify its old ingress owner and no-op. Any
            // already-waiting rendezvous still fails through the new epoch.
        }
        self.changed.notify(usize::MAX);
    }

    pub(crate) fn revoke(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.revocation = next_generation(state.revocation);
            // An already completed key cannot become a future mutation of
            // a successor. Preserve only these non-authoritative facts until
            // their exact canonical ingress arrives (or the bound evicts them).
            state
                .stamps
                .retain(|record| matches!(record, CallbackRecord::CompletedKey { .. }));
        }
        self.changed.notify(usize::MAX);
    }

    pub(crate) fn terminate_observer(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.terminated = true;
            state.revocation = next_generation(state.revocation);
            state.stamps.clear();
        }
        self.changed.notify(usize::MAX);
    }

    pub(crate) fn begin<'a>(
        &'a self,
        key: HeaderKey,
        guard: RendezvousGuard,
    ) -> RendezvousBegin<'a, P> {
        match self.lookup(&key, guard, None) {
            Lookup::Stamp(stamp) => RendezvousBegin::Ready(RendezvousOutcome::Stamp(stamp)),
            Lookup::Failed(failure) => RendezvousBegin::Ready(RendezvousOutcome::Failed(failure)),
            Lookup::Pending(eviction) => RendezvousBegin::Pending(PendingRendezvous {
                store: self,
                key,
                guard,
                eviction,
                listener: None,
                counted: false,
            }),
        }
    }

    #[cfg(test)]
    pub(crate) fn waiter_count(&self) -> usize {
        self.waiters.load(Ordering::Acquire)
    }

    fn lookup(
        &self,
        key: &HeaderKey,
        guard: RendezvousGuard,
        expected_eviction: Option<u64>,
    ) -> Lookup<P> {
        let Ok(state) = self.state.lock() else {
            return Lookup::Failed(RendezvousFailure::Poisoned);
        };
        if state.terminated {
            return Lookup::Failed(RendezvousFailure::ObserverTerminated);
        }
        if state.connection != guard.connection {
            return Lookup::Failed(RendezvousFailure::Revoked);
        }
        if state.owner != guard.owner || state.revocation != guard.revocation {
            // Ready may replace the owner after authenticated literal ingress.
            // Only this exact, already-published non-authoritative stamp may
            // survive. Key/lifecycle stamps retain their strict epoch guard.
            if let Some(CallbackRecord::Observed(stamp)) =
                state.stamps.iter().find(|record| record.header() == key)
            {
                if matches!(
                    stamp.disposition,
                    super::IngressDisposition::PendingLiteral(_)
                ) {
                    return Lookup::Stamp(stamp.clone());
                }
            }
            return Lookup::Failed(RendezvousFailure::Revoked);
        }
        if let Some(record) = state.stamps.iter().find(|record| record.header() == key) {
            return match record {
                CallbackRecord::Observed(stamp) => Lookup::Stamp(stamp.clone()),
                CallbackRecord::CompletedKey { .. } => Lookup::Failed(RendezvousFailure::Revoked),
            };
        }
        // Publishing this exact stamp may evict an unrelated older entry.
        // Only a missing stamp is ambiguous after eviction; the epoch checks
        // above still revoke retained stamps across ownership changes.
        if expected_eviction.is_some_and(|expected| state.eviction != expected) {
            return Lookup::Failed(RendezvousFailure::Evicted);
        }
        Lookup::Pending(state.eviction)
    }
}

enum Lookup<P> {
    Stamp(IngressStamp<P>),
    Failed(RendezvousFailure),
    Pending(u64),
}

pub(crate) enum RendezvousBegin<'a, P>
where
    P: Clone,
{
    Ready(RendezvousOutcome<P>),
    Pending(PendingRendezvous<'a, P>),
}

pub(crate) struct PendingRendezvous<'a, P>
where
    P: Clone,
{
    store: &'a CallbackStampStore<P>,
    key: HeaderKey,
    guard: RendezvousGuard,
    eviction: u64,
    listener: Option<EventListener>,
    counted: bool,
}

impl<P> PendingRendezvous<'_, P>
where
    P: Clone,
{
    /// Must precede the second lookup.
    pub(crate) fn listen(&mut self) {
        if self.listener.is_none() {
            self.listener = Some(self.store.changed.listen());
            if !self.counted {
                self.store.waiters.fetch_add(1, Ordering::AcqRel);
                self.counted = true;
            }
        }
    }

    pub(crate) fn recheck(&self) -> Option<RendezvousOutcome<P>> {
        match self
            .store
            .lookup(&self.key, self.guard, Some(self.eviction))
        {
            Lookup::Stamp(stamp) => Some(RendezvousOutcome::Stamp(stamp)),
            Lookup::Failed(failure) => Some(RendezvousOutcome::Failed(failure)),
            Lookup::Pending(_) => None,
        }
    }

    /// The deadline future is injected for deterministic tests. It represents
    /// one absolute deadline and is never recreated after unrelated wakes.
    pub(crate) async fn wait_until<F>(&mut self, deadline: F) -> RendezvousOutcome<P>
    where
        F: Future<Output = ()>,
    {
        self.listen();
        if let Some(outcome) = self.recheck() {
            return outcome;
        }

        let mut deadline = Box::pin(deadline);
        loop {
            let mut listener = Box::pin(
                self.listener
                    .take()
                    .unwrap_or_else(|| self.store.changed.listen()),
            );
            let deadline_won = poll_fn(|cx| {
                if deadline.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(true);
                }
                if listener.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(false);
                }
                Poll::Pending
            })
            .await;

            if deadline_won {
                return self
                    .recheck()
                    .unwrap_or(RendezvousOutcome::Failed(RendezvousFailure::Timeout));
            }

            // Listen before rechecking again, including after unrelated wakes.
            self.listener = Some(self.store.changed.listen());
            if let Some(outcome) = self.recheck() {
                return outcome;
            }
        }
    }
}

impl<P> Drop for PendingRendezvous<'_, P>
where
    P: Clone,
{
    fn drop(&mut self) {
        if self.counted {
            self.store.waiters.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

pub(crate) fn callback_deadline(callback_entered: Instant) -> Instant {
    callback_entered
        .checked_add(CALLBACK_RENDEZVOUS_BUDGET)
        .unwrap_or(callback_entered)
}

pub(crate) async fn rendezvous_stamp<P>(
    store: &CallbackStampStore<P>,
    key: HeaderKey,
    guard: RendezvousGuard,
    callback_entered: Instant,
) -> RendezvousOutcome<P>
where
    P: Clone,
{
    match store.begin(key, guard) {
        RendezvousBegin::Ready(outcome) => outcome,
        RendezvousBegin::Pending(mut pending) => {
            let deadline = callback_deadline(callback_entered);
            pending
                .wait_until(async move {
                    let _ = async_io::Timer::at(deadline).await;
                })
                .await
        }
    }
}

fn next_generation(current: u64) -> u64 {
    let next = current.wrapping_add(1);
    if next == 0 {
        1
    } else {
        next
    }
}
