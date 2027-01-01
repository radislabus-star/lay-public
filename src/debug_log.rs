//! Non-blocking debug log writer for hot typing paths.

#[cfg(not(test))]
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufReader, Read, Seek, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use std::sync::mpsc::SyncSender;
#[cfg(not(test))]
use std::sync::mpsc::{self, RecvTimeoutError};
#[cfg(not(test))]
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(not(test))]
const ACTIVE_FLUSH_INTERVAL: Duration = Duration::from_millis(1000);
#[cfg(not(test))]
const IDLE_FLUSH_INTERVAL: Duration = Duration::from_millis(5000);
#[cfg(not(test))]
const IDLE_AFTER: Duration = Duration::from_millis(10_000);
#[cfg(not(test))]
const DEBUG_LOG_CHANNEL_CAPACITY: usize = 4096;
#[cfg(not(test))]
const PENDING_LINE_FLUSH_LIMIT: usize = 2048;
const MAX_LOG_BYTES: u64 = 500 * 1024;
const CLEAR_LOCK_WAIT: Duration = Duration::from_secs(2);

pub fn ibus_runtime_trace_path() -> PathBuf {
    std::env::var_os("LAY_IBUS_TRACE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(".local/share/lay/ibus_engine_debug.jsonl")
        })
}

mod attribution;

struct DebugLogLine {
    path: PathBuf,
    line: String,
    stamp: Option<attribution::Stamp>,
}

impl DebugLogLine {
    fn enqueue(self, sender: &SyncSender<Self>) {
        // Keep logging best effort. Never wait for a worker or retry a full queue.
        let _ = sender.try_send(self);
    }

    fn append_to(self, out: &mut String) {
        let added = self
            .stamp
            .and_then(|stamp| attribution::append(out, &self.line, stamp));
        if added.is_none() {
            out.push_str(&self.line);
        }
        if !self.line.ends_with('\n') {
            out.push('\n');
        }
    }
}

#[cfg(not(test))]
static DEBUG_LOG_SENDER: OnceLock<SyncSender<DebugLogLine>> = OnceLock::new();

pub fn append_private_line(path: PathBuf, line: impl Into<String>) {
    append(path, line, false);
}

/// IME observations and recent actions retain their original event semantics.
/// A candidate_before_apply record is never an acknowledgement.
pub fn append_diagnostic_line(path: PathBuf, line: impl Into<String>) {
    append(path, line, true);
}

fn append(path: PathBuf, line: impl Into<String>, diagnostic: bool) {
    if !crate::config::runtime_debug_action_log() {
        return;
    }
    let item = DebugLogLine {
        path,
        stamp: diagnostic.then(attribution::Stamp::capture),
        line: line.into(),
    };
    #[cfg(test)]
    {
        let mut text = String::new();
        let path = item.path.clone();
        item.append_to(&mut text);
        let _ = persist_log_batch(&path, &text, MAX_LOG_BYTES, &crate::config::config_path());
    }
    #[cfg(not(test))]
    item.enqueue(DEBUG_LOG_SENDER.get_or_init(spawn_debug_log_writer));
}

#[cfg(not(test))]
fn spawn_debug_log_writer() -> SyncSender<DebugLogLine> {
    let (sender, receiver) = mpsc::sync_channel::<DebugLogLine>(DEBUG_LOG_CHANNEL_CAPACITY);
    std::thread::Builder::new()
        .name("lay-debug-log-writer".to_string())
        .spawn(move || {
            let mut pending = BTreeMap::<PathBuf, String>::new();
            let mut pending_lines = 0usize;
            let mut last_line_at = std::time::Instant::now();
            let mut next_flush = last_line_at + ACTIVE_FLUSH_INTERVAL;
            loop {
                let timeout = next_flush.saturating_duration_since(std::time::Instant::now());
                match receiver.recv_timeout(timeout) {
                    Ok(line) => {
                        let was_empty = pending.is_empty();
                        last_line_at = std::time::Instant::now();
                        if was_empty {
                            next_flush = last_line_at + ACTIVE_FLUSH_INTERVAL;
                        }
                        push_pending(&mut pending, line);
                        pending_lines += 1;
                        if pending_lines >= PENDING_LINE_FLUSH_LIMIT {
                            flush_pending(&mut pending);
                            pending_lines = 0;
                            next_flush = std::time::Instant::now() + ACTIVE_FLUSH_INTERVAL;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if !pending.is_empty() {
                            flush_pending(&mut pending);
                            pending_lines = 0;
                        }
                        next_flush = std::time::Instant::now() + flush_interval(last_line_at);
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        flush_pending(&mut pending);
                        break;
                    }
                }
            }
        })
        .expect("spawn lay debug log writer");
    sender
}

#[cfg(not(test))]
fn flush_interval(last_line_at: std::time::Instant) -> Duration {
    if last_line_at.elapsed() >= IDLE_AFTER {
        IDLE_FLUSH_INTERVAL
    } else {
        ACTIVE_FLUSH_INTERVAL
    }
}

#[cfg(not(test))]
fn push_pending(pending: &mut BTreeMap<PathBuf, String>, mut line: DebugLogLine) {
    let path = std::mem::take(&mut line.path);
    line.append_to(pending.entry(path).or_default());
}

#[cfg(not(test))]
fn flush_pending(pending: &mut BTreeMap<PathBuf, String>) {
    if !crate::config::runtime_debug_action_log() {
        pending.clear();
        return;
    }
    let profile = crate::config::config_path();
    for (path, text) in std::mem::take(pending) {
        let _ = persist_log_batch(&path, &text, MAX_LOG_BYTES, &profile);
    }
}

fn debug_log_lock_path(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let key = crate::sha256_hex::encode(Sha256::digest(name.as_bytes()).into());
    Ok(path.with_file_name(format!(".lay-log-{key}.lock")))
}

fn lock_debug_log(
    path: &Path,
    acquire: impl FnOnce(&fs::File) -> io::Result<()>,
) -> io::Result<fs::File> {
    let lock_path = debug_log_lock_path(path)?;
    let guard = crate::private_file::open_private_lock_file(&lock_path)?;
    acquire(&guard)?;
    let held = guard.metadata()?;
    let named = lock_path.symlink_metadata()?;
    if (held.dev(), held.ino()) != (named.dev(), named.ino()) || held.nlink() != 1 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(guard)
}

pub(crate) fn clear_private_log(path: &Path) -> io::Result<()> {
    clear_private_log_with_wait(path, CLEAR_LOCK_WAIT)
}

fn clear_private_log_with_wait(path: &Path, wait: Duration) -> io::Result<()> {
    // Zero is one immediate attempt. Positive waits share one absolute deadline.
    let deadline = (!wait.is_zero()).then(|| Instant::now() + wait);
    clear_private_log_until(path, deadline)
}

fn clear_private_log_until(path: &Path, deadline: Option<Instant>) -> io::Result<()> {
    // A clear on a missing journal must not create it or its parent.
    path.symlink_metadata()?;
    let guard = lock_debug_log(path, |file| lock_for_clear(file, deadline))?;
    // The writer can release the lock after the deadline while this task is
    // descheduled. Recheck after acquisition and inode validation, before I/O.
    if deadline.is_some_and(|end| Instant::now() >= end) {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    crate::private_file::truncate_private_journal(path, &guard)
}

fn lock_for_clear(file: &fs::File, deadline: Option<Instant>) -> io::Result<()> {
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::Error(error)) => return Err(error),
            Err(fs::TryLockError::WouldBlock) => {
                let now = Instant::now();
                let end = deadline
                    .filter(|end| *end > now)
                    .ok_or(io::ErrorKind::WouldBlock)?;
                // Only the explicit CLI clear command waits for the writer.
                async_io::block_on(async_io::Timer::at(
                    end.min(now + Duration::from_millis(10)),
                ));
            }
        }
    }
}

fn persist_log_batch(path: &Path, text: &str, max_bytes: u64, profile: &Path) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let guard = lock_debug_log(path, fs::File::lock)?;

    // The preference UI can save the profile in another process while this writer waits.
    if !log_enabled_in_profile(profile) {
        return Ok(());
    }

    #[cfg(test)]
    tests::pause_writer_at(tests::WriterStage::BeforeAppend);
    let mut log = crate::private_file::open_private_journal_for_append(path, &guard)?;
    log.write_all(text.as_bytes())?;
    let appended = log.metadata()?;
    if appended.len() <= max_bytes {
        return Ok(());
    }
    log.rewind()?;
    let mut contents = String::new();
    (&log).take(appended.len()).read_to_string(&mut contents)?;
    let current = path.symlink_metadata()?;
    if (
        appended.dev(),
        appended.ino(),
        appended.len(),
        appended.ctime(),
        appended.ctime_nsec(),
    ) != (
        current.dev(),
        current.ino(),
        current.len(),
        current.ctime(),
        current.ctime_nsec(),
    ) {
        return Ok(());
    }
    let compacted = tail_with_max_bytes(&contents, max_bytes as usize);
    #[cfg(test)]
    tests::pause_writer_at(tests::WriterStage::BeforeRotation);
    crate::private_file::write_private_bytes_atomic(path, compacted.as_bytes())
}

fn log_enabled_in_profile(path: &Path) -> bool {
    let Ok(file) = crate::private_file::open_selected_profile_for_read(path) else {
        return false;
    };
    // Parse the same configuration as the producer without publishing runtime flags.
    serde_json::from_reader::<_, crate::config::LayConfig>(BufReader::new(file))
        .is_ok_and(|config| config.debug_action_log)
}

fn tail_with_max_bytes(text: &str, max_bytes: usize) -> &str {
    let keep_from = tail_line_boundary(text, max_bytes);
    &text[keep_from..]
}

fn tail_line_boundary(text: &str, max_bytes: usize) -> usize {
    if text.len() <= max_bytes {
        return 0;
    }
    let start = text.len() - max_bytes;
    let bytes = text.as_bytes();
    if bytes[start - 1] == b'\n' {
        return start;
    }
    // Keep the newest complete records that fit; never retain a partial JSON line.
    // A newline boundary is also a UTF-8 boundary, even if the byte cut was not.
    bytes[start..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map(|offset| start + offset + 1)
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::{tail_line_boundary, tail_with_max_bytes};

    #[derive(Clone, Copy, Eq, PartialEq)]
    pub(super) enum WriterStage {
        BeforeAppend,
        BeforeRotation,
    }

    type WriterPause = (WriterStage, Box<dyn FnOnce()>);

    std::thread_local! {
        static WRITER_PAUSE: std::cell::RefCell<Option<WriterPause>> = const {
            std::cell::RefCell::new(None)
        };
    }

    pub(super) fn pause_writer_at(stage: WriterStage) {
        let pause =
            WRITER_PAUSE.with_borrow_mut(|pause| pause.take_if(|(expected, _)| *expected == stage));
        if let Some((_, resume)) = pause {
            resume();
        }
    }

    #[test]
    fn td616_clear_serializes_admitted_append_and_rotation() {
        use super::{
            clear_private_log_with_wait, log_enabled_in_profile, persist_log_batch, MAX_LOG_BYTES,
        };
        use crate::private_file::write_private_bytes_atomic;
        use std::fs;
        use std::os::unix::fs::DirBuilderExt;
        use std::time::Duration;

        let dir = std::env::temp_dir().join(format!("lay-td616-clear-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let log = dir.join("recent_actions.jsonl");
        let profile = dir.join("profile.json");
        let prior = "{\"kind\":\"typing-assist\",\"from\":\"saved\",\"to\":\"old\"}\n";
        let pending = "{\"kind\":\"typing-assist\",\"from\":\"pending\",\"to\":\"old\"}\n";
        let timeout = Duration::from_secs(3);

        // A successful lock after expiry must leave the journal intact, even
        // if the lock is immediately available by the time the task resumes.
        write_private_bytes_atomic(&log, prior.as_bytes()).unwrap();
        let expired = super::clear_private_log_until(&log, Some(std::time::Instant::now()));
        assert_eq!(expired.unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        assert_eq!(fs::read_to_string(&log).unwrap(), prior);
        clear_private_log_with_wait(&log, Duration::ZERO).unwrap();
        assert!(fs::read(&log).unwrap().is_empty());

        for stage in [WriterStage::BeforeAppend, WriterStage::BeforeRotation] {
            let count = if stage == WriterStage::BeforeRotation {
                MAX_LOG_BYTES as usize / prior.len() + 1
            } else {
                1
            };
            let old = prior.repeat(count);
            write_private_bytes_atomic(&log, old.as_bytes()).unwrap();
            write_private_bytes_atomic(&profile, br#"{"debug_action_log":true}"#).unwrap();

            std::thread::scope(|scope| {
                let (paused, waiting) = std::sync::mpsc::sync_channel(0);
                let (resume, resumed) = std::sync::mpsc::sync_channel(0);
                let log = &log;
                let profile = &profile;
                let writer = scope.spawn(move || {
                    WRITER_PAUSE.with_borrow_mut(|hook| {
                        *hook = Some((
                            stage,
                            Box::new(move || {
                                paused.send(()).unwrap();
                                let _ = resumed.recv();
                            }),
                        ));
                    });
                    persist_log_batch(log, pending, MAX_LOG_BYTES, profile).unwrap();
                });
                waiting.recv_timeout(timeout).unwrap();

                write_private_bytes_atomic(profile, br#"{"debug_action_log":false}"#).unwrap();
                assert!(!log_enabled_in_profile(profile));
                let busy = clear_private_log_with_wait(log, Duration::ZERO).unwrap_err();
                assert_eq!(busy.kind(), std::io::ErrorKind::WouldBlock);
                let timed_out =
                    clear_private_log_with_wait(log, Duration::from_millis(4)).unwrap_err();
                assert_eq!(timed_out.kind(), std::io::ErrorKind::WouldBlock);
                let before = fs::read_to_string(log).unwrap();
                if stage == WriterStage::BeforeRotation {
                    assert!(before.len() > MAX_LOG_BYTES as usize);
                    assert!(before.ends_with(pending));
                } else {
                    assert_eq!(before, old);
                }

                let clear = scope.spawn(move || clear_private_log_with_wait(log, timeout));
                resume.send(()).unwrap();
                writer.join().unwrap();
                clear.join().unwrap().unwrap();
            });
            assert!(fs::read(&log).unwrap().is_empty());
        }

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn td592_concurrent_diagnostic_batches_survive_tail_rotation() {
        use super::{debug_log_lock_path, persist_log_batch};
        use std::fs;
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        use std::time::Duration;

        let dir = std::env::temp_dir().join(format!("lay-td592-debug-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let log = dir.join("debug.jsonl");
        let profile = dir.join("profile.json");
        crate::private_file::write_private_text(&profile, r#"{"debug_action_log":true}"#).unwrap();
        let old = "old-event-with-extra-bytes\n";
        let first = "first-diagnostic\n";
        let second = "second-diagnostic\n";
        crate::private_file::write_private_text(&log, old).unwrap();
        let guard =
            crate::private_file::open_private_lock_file(&debug_log_lock_path(&log).unwrap())
                .unwrap();
        guard.lock().unwrap();
        let limit = (first.len() + second.len()) as u64;
        let (send, receive) = std::sync::mpsc::channel();
        let mut writers = Vec::new();
        for row in [first, second] {
            let path = log.clone();
            let profile = profile.clone();
            let send = send.clone();
            writers.push(std::thread::spawn(move || {
                persist_log_batch(&path, row, limit, &profile).unwrap();
                send.send(()).unwrap();
            }));
        }
        assert!(receive.recv_timeout(Duration::from_millis(40)).is_err());
        assert_eq!(fs::read_to_string(&log).unwrap(), old);
        drop(guard);
        for writer in writers {
            writer.join().unwrap();
        }
        let text = fs::read_to_string(&log).unwrap();
        assert!(text == format!("{first}{second}") || text == format!("{second}{first}"));
        assert_eq!(
            fs::metadata(&log).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn td616_disable_while_waiting_does_not_restore_cleared_actions() {
        use super::{
            debug_log_lock_path, log_enabled_in_profile, persist_log_batch, MAX_LOG_BYTES,
        };
        use crate::private_file::{open_private_lock_file, write_private_bytes_atomic};
        use std::fs;
        use std::os::unix::fs::DirBuilderExt;

        let dir = std::env::temp_dir().join(format!("lay-td616-log-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let log = dir.join("recent_actions.jsonl");
        let profile = dir.join("profile.json");
        let enabled = br#"{"debug_action_log":true}"#;
        let disabled = br#"{"debug_action_log":false}"#;
        let pending = "{\"kind\":\"typing-assist\",\"from\":\"pending\",\"to\":\"old\"}\n";
        let fresh = "{\"kind\":\"typing-assist\",\"from\":\"fresh\",\"to\":\"new\"}\n";
        write_private_bytes_atomic(&profile, enabled).unwrap();
        let link = dir.join("selected.json");
        std::os::unix::fs::symlink(&profile, &link).unwrap();
        assert!(log_enabled_in_profile(&link));
        assert!(crate::private_file::open_regular_file_for_read(&link).is_err());
        assert!(!log_enabled_in_profile(&dir));
        write_private_bytes_atomic(
            &log,
            b"{\"kind\":\"typing-assist\",\"from\":\"saved\",\"to\":\"old\"}\n",
        )
        .unwrap();
        let lock_path = debug_log_lock_path(&log).unwrap();
        let guard = open_private_lock_file(&lock_path).unwrap();
        guard.lock().unwrap();
        std::thread::scope(|scope| {
            let guard = guard;
            let (checked, waiting) = std::sync::mpsc::sync_channel(0);
            let log = &log;
            let profile = &profile;
            let lock_path = &lock_path;
            let writer = scope.spawn(move || {
                assert!(log_enabled_in_profile(profile));
                let peer = open_private_lock_file(lock_path).unwrap();
                assert!(matches!(peer.try_lock(), Err(fs::TryLockError::WouldBlock)));
                drop(peer);
                checked.send(()).unwrap();
                persist_log_batch(log, pending, MAX_LOG_BYTES, profile).unwrap();
            });
            waiting.recv().unwrap();
            write_private_bytes_atomic(profile, disabled).unwrap();
            crate::private_file::truncate_private_journal(log, &guard).unwrap();
            assert!(fs::read(log).unwrap().is_empty());
            drop(guard);
            writer.join().unwrap();
        });
        let cleared = fs::read(&log).unwrap();
        assert!(!log_enabled_in_profile(&link));

        // A bad profile must not authorize output, and a fresh opt-in must still work.
        write_private_bytes_atomic(&profile, br#"{"debug_action_log":true,"mode":9}"#).unwrap();
        persist_log_batch(&log, pending, MAX_LOG_BYTES, &profile).unwrap();
        let invalid = fs::read(&log).unwrap();
        write_private_bytes_atomic(&profile, enabled).unwrap();
        persist_log_batch(&log, fresh, MAX_LOG_BYTES, &profile).unwrap();
        let written = fs::read(&log).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(
            cleared.is_empty(),
            "queued pre-clear action returned after opt-out"
        );
        assert!(invalid.is_empty(), "an invalid profile authorized a write");
        assert_eq!(written.as_slice(), fresh.as_bytes());
    }

    #[test]
    fn tail_boundary_keeps_complete_lines() {
        let text = "one\ntwo\nthree\nfour\n";
        let start = tail_line_boundary(text, 10);
        assert_eq!(&text[start..], "four\n");
        let exact_fit = tail_line_boundary(text, "three\nfour\n".len());
        assert_eq!(&text[exact_fit..], "three\nfour\n");
    }

    #[test]
    fn tail_with_max_bytes_never_exceeds_limit() {
        let text = "x".repeat(100);
        let compacted = tail_with_max_bytes(&text, 10);
        assert!(compacted.len() <= 10);
        assert!(
            compacted.is_empty(),
            "an oversized record must be dropped whole"
        );
    }

    #[test]
    fn tail_compaction_preserves_json_records_at_every_byte_budget() {
        let records = [
            "{\"event\":\"before\",\"text\":\"тест\"}\n",
            "{\"event\":\"key\",\"text\":\"я🙂\"}\n",
            "{\"event\":\"after\",\"text\":\"привет\"}\n",
        ];
        let text = records.concat();
        for budget in 0..=text.len() + 1 {
            let compacted = tail_with_max_bytes(&text, budget);
            assert!(compacted.len() <= budget, "budget={budget}");
            for line in compacted.lines() {
                serde_json::from_str::<serde_json::Value>(line)
                    .unwrap_or_else(|error| panic!("budget={budget}: {error}: {line}"));
            }
            let expected = (0..=records.len())
                .map(|start| records[start..].concat())
                .find(|suffix| suffix.len() <= budget)
                .unwrap();
            assert_eq!(compacted, expected, "budget={budget}");
        }
    }
}
