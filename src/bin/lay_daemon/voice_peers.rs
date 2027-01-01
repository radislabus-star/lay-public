use std::io;
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const UNAVAILABLE: u64 = u64::MAX;

pub(in super::super) struct VoicePeer {
    fd: OwnedFd,
    live: AtomicBool,
    quiet_after: AtomicU64,
}

impl VoicePeer {
    pub(in super::super) fn new(fd: impl AsFd) -> io::Result<Self> {
        Ok(Self {
            // Same evdev queue, used exclusively by poll. Never read or issue
            // EVIOCGKEY on this fd, since the ioctl can flush pending key events.
            fd: fd.as_fd().try_clone_to_owned()?,
            live: AtomicBool::new(false),
            quiet_after: AtomicU64::new(UNAVAILABLE),
        })
    }

    pub(super) fn activate(&self) {
        self.live.store(true, Ordering::Release);
    }

    pub(super) fn deactivate(&self) {
        self.live.store(false, Ordering::Release);
        self.busy();
    }

    fn connected(&self) -> bool {
        self.live.load(Ordering::Acquire) && self.poll(0)
    }

    pub(super) fn busy(&self) {
        self.quiet_after.store(UNAVAILABLE, Ordering::SeqCst);
    }

    pub(super) fn idle(&self, last_activity: Option<u64>) {
        self.quiet_after
            .store(last_activity.unwrap_or(UNAVAILABLE), Ordering::SeqCst);
    }

    fn was_quiet(&self, attempt: u64) -> bool {
        let last = self.quiet_after.load(Ordering::SeqCst);
        if last >= attempt {
            return false;
        }
        // Catch input that has arrived but the listener has yet to read.
        // After the poll, any concurrent relevant read must still be busy or
        // have published a timestamp at or after the first press.
        self.poll(libc::POLLIN) && self.quiet_after.load(Ordering::SeqCst) == last
    }

    fn poll(&self, events: libc::c_short) -> bool {
        let mut fd = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut fd, 1, 0) };
        ready == 0
    }
}

#[derive(Default)]
pub(super) struct VoiceKeyboards {
    revision: AtomicU64,
    members: Mutex<Vec<Arc<VoicePeer>>>,
}

impl VoiceKeyboards {
    pub(super) fn set(&self, next: Vec<Arc<VoicePeer>>) {
        let Ok(mut members) = self.members.lock() else {
            return;
        };
        if members.len() == next.len()
            && next
                .iter()
                .all(|peer| members.iter().any(|old| Arc::ptr_eq(peer, old)))
        {
            return;
        }
        let current = self.revision.load(Ordering::Relaxed);
        let available = !next.is_empty();
        // Odd revisions have a complete topology. Replacing a listener also
        // advances the revision when the number of keyboards stays the same.
        let advance = if (current % 2 == 1) == available {
            2
        } else {
            1
        };
        self.revision
            .store(current.wrapping_add(advance), Ordering::Release);
        *members = next;
    }

    pub(super) fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub(super) fn admits(&self, revision: u64, owner: &Arc<VoicePeer>, attempt: u64) -> bool {
        let Ok(members) = self.members.lock() else {
            return false;
        };
        self.revision() == revision
            && members.iter().any(|peer| Arc::ptr_eq(peer, owner))
            && members
                .iter()
                .filter(|peer| !Arc::ptr_eq(peer, owner))
                .all(|peer| peer.was_quiet(attempt))
            && owner.connected()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;

    fn keyboard() -> (Arc<VoicePeer>, UnixStream, UnixStream) {
        let (reader, writer) = UnixStream::pair().unwrap();
        let peer = Arc::new(VoicePeer::new(&reader).unwrap());
        peer.activate();
        (peer, reader, writer)
    }

    #[test]
    fn td659_single_keyboard_keeps_its_own_queue() {
        let keyboards = VoiceKeyboards::default();
        let (owned, mut reader, mut writer) = keyboard();
        keyboards.set(vec![Arc::clone(&owned)]);
        writer.write_all(b"x").unwrap();
        assert!(keyboards.admits(keyboards.revision(), &owned, 10));
        let mut byte = [0];
        reader.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"x");
    }

    #[test]
    fn td659_both_listeners_require_all_other_queues_known_clear() {
        let keyboards = VoiceKeyboards::default();
        let (owned, _, _owned_writer) = keyboard();
        let (peer, _, _peer_writer) = keyboard();
        keyboards.set(vec![Arc::clone(&owned), Arc::clone(&peer)]);
        let revision = keyboards.revision();
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.idle(Some(9));
        assert!(keyboards.admits(revision, &owned, 10));
        assert!(!keyboards.admits(revision, &peer, 10));
        owned.idle(Some(9));
        assert!(keyboards.admits(revision, &peer, 10));
        peer.busy();
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.idle(None);
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.idle(Some(10));
        assert!(!keyboards.admits(revision, &owned, 10));
    }

    #[test]
    fn td659_empty_wakeup_preserves_the_peer_activity_timestamp() {
        let keyboards = VoiceKeyboards::default();
        let (owned, _, _owned_writer) = keyboard();
        let (peer, _, _peer_writer) = keyboard();
        peer.idle(Some(9));
        keyboards.set(vec![Arc::clone(&owned), Arc::clone(&peer)]);
        let revision = keyboards.revision();
        peer.busy();
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.idle(Some(9));
        assert!(keyboards.admits(revision, &owned, 10));
    }

    #[test]
    fn td659_unread_or_recent_peer_activity_blocks_confirmation() {
        let keyboards = VoiceKeyboards::default();
        let (owned, _, _owned_writer) = keyboard();
        let (peer, mut reader, mut writer) = keyboard();
        peer.idle(Some(9));
        keyboards.set(vec![Arc::clone(&owned), Arc::clone(&peer)]);
        let revision = keyboards.revision();
        assert!(keyboards.admits(revision, &owned, 10));
        writer.write_all(b"x").unwrap();
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.busy();
        let mut byte = [0];
        reader.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"x");
        assert!(!keyboards.admits(revision, &owned, 10));
        peer.idle(Some(20));
        assert!(!keyboards.admits(revision, &owned, 10));
        assert!(keyboards.admits(revision, &owned, 21));
        drop(writer);
        assert!(!keyboards.admits(revision, &owned, 21));
    }

    #[test]
    fn td659_membership_change_revokes_in_flight_gesture() {
        let keyboards = VoiceKeyboards::default();
        let (owned, _, _owned_writer) = keyboard();
        let (peer, _, _peer_writer) = keyboard();
        let (replacement, _, replacement_writer) = keyboard();
        peer.idle(Some(9));
        replacement.idle(Some(9));
        keyboards.set(vec![Arc::clone(&owned), Arc::clone(&peer)]);
        let original = keyboards.revision();
        keyboards.set(vec![Arc::clone(&peer), Arc::clone(&owned)]);
        assert_eq!(keyboards.revision(), original);
        keyboards.set(vec![Arc::clone(&owned), Arc::clone(&replacement)]);
        let changed = keyboards.revision();
        assert_ne!(original, changed);
        assert!(!keyboards.admits(original, &owned, 10));
        assert!(!keyboards.admits(changed, &peer, 10));
        assert!(keyboards.admits(changed, &owned, 10));
        drop(replacement_writer);
        assert!(!keyboards.admits(changed, &owned, 10));
        keyboards.set(Vec::new());
        assert!(!keyboards.admits(changed, &owned, 10));
        keyboards.set(vec![Arc::clone(&owned)]);
        assert!(keyboards.admits(keyboards.revision(), &owned, 10));
        owned.deactivate();
        assert!(!keyboards.admits(keyboards.revision(), &owned, 10));
    }
}
