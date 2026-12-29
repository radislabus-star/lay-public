//! Non-blocking debug log writer for hot typing paths.

#[cfg(not(test))]
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Seek, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use std::sync::mpsc::SyncSender;
#[cfg(not(test))]
use std::sync::mpsc::{self, RecvTimeoutError};
#[cfg(not(test))]
use std::sync::OnceLock;
#[cfg(not(test))]
use std::time::Duration;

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
        let _ = persist_log_batch(&path, &text, MAX_LOG_BYTES);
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
    for (path, text) in std::mem::take(pending) {
        let _ = persist_log_batch(&path, &text, MAX_LOG_BYTES);
    }
}

fn debug_log_lock_path(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let key = crate::sha256_hex::encode(Sha256::digest(name.as_bytes()).into());
    Ok(path.with_file_name(format!(".lay-log-{key}.lock")))
}

fn persist_log_batch(path: &Path, text: &str, max_bytes: u64) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let lock_path = debug_log_lock_path(path)?;
    let guard = crate::private_file::open_private_lock_file(&lock_path)?;
    guard.lock()?;
    let held = guard.metadata()?;
    let named = lock_path.symlink_metadata()?;
    if (held.dev(), held.ino()) != (named.dev(), named.ino()) || held.nlink() != 1 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }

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
    crate::private_file::write_private_bytes_atomic(path, compacted.as_bytes())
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

    #[test]
    fn td592_concurrent_diagnostic_batches_survive_tail_rotation() {
        use super::{debug_log_lock_path, persist_log_batch};
        use std::fs;
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        use std::time::Duration;

        let dir = std::env::temp_dir().join(format!("lay-td592-debug-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let log = dir.join("debug.jsonl");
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
            let send = send.clone();
            writers.push(std::thread::spawn(move || {
                persist_log_batch(&path, row, limit).unwrap();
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
