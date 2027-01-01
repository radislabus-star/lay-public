use super::feedback::OnlineState;
use std::borrow::Cow;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::thread;
use std::time::Duration;

const TAIL_HASHES: usize = 32;
const SNAPSHOT_ATTEMPTS: usize = 5;
const SNAPSHOT_SETTLE: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JournalReadMode {
    Append,
    Compacted,
    Reanchored,
}

pub(super) struct JournalBatch {
    pub(super) text: String,
    pub(super) mode: JournalReadMode,
    pub(super) overlap_lines: usize,
}

pub(super) struct JournalSnapshot {
    bytes: Vec<u8>,
    device: u64,
    inode: u64,
}

impl JournalSnapshot {
    pub(super) fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.bytes)
    }

    pub(super) fn complete_bytes(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn appended_suffix(&self, state: &OnlineState) -> Option<String> {
        if (self.device, self.inode) != (state.source_device, state.source_inode)
            || state.source_tail_hashes.is_empty()
        {
            return None;
        }
        // The persisted cursor is a byte offset. Decoding the whole journal
        // first would shift it after a damaged multibyte character.
        let offset = usize::try_from(state.source_offset).ok()?;
        let (prefix, suffix) = self.bytes.split_at_checked(offset)?;
        if !prefix.ends_with(b"\n") {
            return None;
        }
        String::from_utf8_lossy(prefix)
            .lines()
            .rev()
            .take(state.source_tail_hashes.len())
            .map(line_hash)
            .eq(state.source_tail_hashes.iter().rev().copied())
            .then(|| String::from_utf8_lossy(suffix).replace("\r\n", "\n"))
    }

    pub(super) fn anchor(self, state: &mut OnlineState) {
        state.source_device = self.device;
        state.source_inode = self.inode;
        state.source_offset = self.complete_bytes();
        let mut tail: Vec<_> = self
            .text()
            .lines()
            .rev()
            .take(TAIL_HASHES)
            .map(line_hash)
            .collect();
        tail.reverse();
        state.source_tail_hashes = tail;
    }
}

pub(super) fn initialize_cursor(path: &Path, state: &mut OnlineState) -> io::Result<bool> {
    if state.source_inode != 0 {
        return Ok(false);
    }
    read_full_snapshot(path)?.anchor(state);
    Ok(true)
}

pub(super) fn read_full_snapshot(path: &Path) -> io::Result<JournalSnapshot> {
    read_stable_snapshot(path)
}

pub(super) fn read_new_events(path: &Path, state: &mut OnlineState) -> io::Result<JournalBatch> {
    let snapshot = read_stable_snapshot(path)?;
    if snapshot.device == 0 {
        return Ok(JournalBatch {
            text: String::new(),
            mode: JournalReadMode::Append,
            overlap_lines: 0,
        });
    }

    // A verified append starts at the old cursor. Searching for the last
    // copy of the previous tail can skip real new rows before a repeated tail.
    if let Some(text) = snapshot.appended_suffix(state) {
        let overlap_lines = state.source_tail_hashes.len();
        snapshot.anchor(state);
        return Ok(JournalBatch {
            text,
            mode: JournalReadMode::Append,
            overlap_lines,
        });
    }
    let previous_tail = &state.source_tail_hashes;
    let journal = snapshot.text();
    let current_lines = journal.lines().collect::<Vec<_>>();
    if previous_tail.is_empty() && state.source_offset == 0 {
        let text = lines_as_jsonl(&current_lines);
        snapshot.anchor(state);
        return Ok(JournalBatch {
            text,
            mode: JournalReadMode::Append,
            overlap_lines: 0,
        });
    }
    let current_hashes = current_lines
        .iter()
        .map(|line| line_hash(line))
        .collect::<Vec<_>>();
    let overlap = overlap_end(previous_tail, &current_hashes);
    let (mode, overlap_lines, text) = match overlap {
        Some((end, matched)) => {
            let compacted = state.source_device != snapshot.device
                || state.source_inode != snapshot.inode
                || snapshot.complete_bytes() < state.source_offset
                || matched < previous_tail.len();
            (
                if compacted {
                    JournalReadMode::Compacted
                } else {
                    JournalReadMode::Append
                },
                matched,
                lines_as_jsonl(&current_lines[end..]),
            )
        }
        None => (JournalReadMode::Reanchored, 0, String::new()),
    };
    snapshot.anchor(state);
    Ok(JournalBatch {
        text,
        mode,
        overlap_lines,
    })
}

fn read_stable_snapshot(path: &Path) -> io::Result<JournalSnapshot> {
    read_stable_snapshot_with_settle(path, || thread::sleep(SNAPSHOT_SETTLE))
}

fn read_stable_snapshot_with_settle(
    path: &Path,
    mut settle: impl FnMut(),
) -> io::Result<JournalSnapshot> {
    for _ in 0..SNAPSHOT_ATTEMPTS {
        let file = match lay::private_file::open_regular_file_for_read(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(empty_snapshot()),
            Err(error) => return Err(error),
        };
        let before = file.metadata()?;
        if before.nlink() != 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a single-link usage journal",
            ));
        }
        let mut bytes = Vec::new();
        (&file).take(before.len()).read_to_end(&mut bytes)?;
        let after_read = file.metadata()?;
        settle();
        let settled = file.metadata()?;
        if same_stamp(&before, &after_read)
            && same_stamp(&after_read, &settled)
            && bytes.len() as u64 == settled.len()
            && path
                .symlink_metadata()
                .is_ok_and(|named| same_stamp(&settled, &named))
        {
            return Ok(snapshot_from_bytes(&settled, bytes));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::WouldBlock,
        "usage journal did not reach a stable snapshot",
    ))
}

fn same_stamp(left: &std::fs::Metadata, right: &std::fs::Metadata) -> bool {
    left.dev() == right.dev()
        && left.ino() == right.ino()
        && left.len() == right.len()
        && left.mtime() == right.mtime()
        && left.mtime_nsec() == right.mtime_nsec()
        && left.ctime() == right.ctime()
        && left.ctime_nsec() == right.ctime_nsec()
        && left.nlink() == right.nlink()
}

fn empty_snapshot() -> JournalSnapshot {
    JournalSnapshot {
        bytes: Vec::new(),
        device: 0,
        inode: 0,
    }
}

fn snapshot_from_bytes(metadata: &std::fs::Metadata, mut bytes: Vec<u8>) -> JournalSnapshot {
    bytes.truncate(complete_prefix_len(&bytes));
    JournalSnapshot {
        bytes,
        device: metadata.dev(),
        inode: metadata.ino(),
    }
}

fn complete_prefix_len(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map(|index| index + 1)
        .unwrap_or(0)
}

fn line_hash(line: &str) -> u64 {
    line.as_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn overlap_end(previous_tail: &[u64], current: &[u64]) -> Option<(usize, usize)> {
    let max = previous_tail.len().min(current.len());
    for matched in (1..=max).rev() {
        let expected = &previous_tail[previous_tail.len() - matched..];
        if let Some(start) = current
            .windows(matched)
            .rposition(|window| window == expected)
        {
            return Some((start + matched, matched));
        }
    }
    None
}

fn lines_as_jsonl(lines: &[&str]) -> String {
    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lay-l3-journal-{name}-{}-{stamp}.jsonl",
            std::process::id()
        ))
    }

    #[test]
    fn td596_unsafe_journal_does_not_block_or_move_the_learner_cursor() {
        use std::os::unix::fs::symlink;
        use std::sync::mpsc;

        fn cursor(state: &OnlineState) -> (u64, u64, u64, Vec<u64>) {
            (
                state.source_device,
                state.source_inode,
                state.source_offset,
                state.source_tail_hashes.clone(),
            )
        }

        let path = temp_path("invalid-source");
        let stable = path.with_extension("regular");
        fs::write(&stable, "первый\n").unwrap();
        let mut state = OnlineState::default();
        initialize_cursor(&stable, &mut state).unwrap();
        let expected = cursor(&state);
        symlink(&stable, &path).unwrap();
        assert!(read_new_events(&path, &mut state).is_err());
        assert_eq!(cursor(&state), expected);
        fs::remove_file(&path).unwrap();
        fs::hard_link(&stable, &path).unwrap();
        assert!(read_new_events(&path, &mut state).is_err());
        assert_eq!(cursor(&state), expected);
        fs::remove_file(&path).unwrap();
        assert!(std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let (send, receive) = mpsc::channel();
        let fifo = path.clone();
        let reader = std::thread::spawn(move || {
            assert!(read_new_events(&fifo, &mut state).is_err());
            send.send(cursor(&state)).unwrap();
        });
        assert_eq!(
            receive.recv_timeout(Duration::from_secs(3)).unwrap(),
            expected
        );
        reader.join().unwrap();
        assert_eq!(fs::read_to_string(&stable).unwrap(), "первый\n");
        fs::remove_file(stable).unwrap();
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn td596_rename_while_settling_uses_the_named_journal_generation() {
        let path = temp_path("named-generation");
        let replacement = path.with_extension("replacement");
        fs::write(&path, "старое\n").unwrap();
        let old_inode = fs::metadata(&path).unwrap().ino();
        let complete = "новое\n";
        fs::write(&replacement, [complete.as_bytes(), &[0xd0]].concat()).unwrap();
        let mut reads = 0;
        let snapshot = read_stable_snapshot_with_settle(&path, || {
            reads += 1;
            if reads == 1 {
                fs::rename(&replacement, &path).unwrap();
            }
        })
        .unwrap();
        assert_eq!(reads, 2);
        assert_eq!(snapshot.text(), complete);
        assert_ne!(snapshot.inode, old_inode);
        let named = fs::metadata(&path).unwrap();
        let mut state = OnlineState::default();
        snapshot.anchor(&mut state);
        assert_eq!(state.source_device, named.dev());
        assert_eq!(state.source_inode, named.ino());
        assert_eq!(state.source_offset, complete.len() as u64);
        assert_eq!(state.source_tail_hashes, [line_hash("новое")]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn append_reads_only_new_complete_lines() {
        let path = temp_path("append");
        fs::write(&path, b"a\n").unwrap();
        let mut state = OnlineState::default();
        assert!(initialize_cursor(&path, &mut state).unwrap());

        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"b\npartial")
            .unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();

        assert_eq!(batch.mode, JournalReadMode::Append);
        assert_eq!(batch.text, "b\n");
        assert_eq!(state.source_offset, 4);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn td588_same_inode_append_cannot_skip_past_a_repeated_tail() {
        let path = temp_path("duplicate-tail");
        let first = "{\"ts\":1,\"word\":\"дождь\"}\n";
        let second = "{\"ts\":2,\"word\":\"снег\"}\n";
        let earlier = format!("{first}{second}");
        fs::write(&path, &earlier).unwrap();
        let mut state = OnlineState::default();
        initialize_cursor(&path, &mut state).unwrap();

        let new = "{\"ts\":3,\"word\":\"ветер\"}\n";
        let last = "{\"ts\":4,\"word\":\"град\"}\n";
        let appended = format!("{new}{earlier}{last}");
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(appended.as_bytes()).unwrap();
        file.write_all(&[0xd0]).unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();
        assert_eq!(batch.mode, JournalReadMode::Append);
        assert_eq!(batch.text, appended);
        assert_eq!(state.source_offset as usize, earlier.len() + appended.len());
        assert!(read_new_events(&path, &mut state).unwrap().text.is_empty());

        file.write_all(&[0xb0, b'\n']).unwrap();
        assert_eq!(read_new_events(&path, &mut state).unwrap().text, "а\n");

        // A torn old write ends before the repeated 32-row tail. Its lossy
        // decoded length must not cause the later copy to hide the new rows.
        let tail = first.repeat(TAIL_HASHES);
        let earlier = [b"\xd0\n".as_slice(), tail.as_bytes()].concat();
        fs::write(&path, &earlier).unwrap();
        let mut state = OnlineState::default();
        initialize_cursor(&path, &mut state).unwrap();
        let appended = format!("{new}{tail}{last}");
        file.write_all(appended.as_bytes()).unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();
        assert_eq!(batch.mode, JournalReadMode::Append);
        assert_eq!(batch.text, appended);
        assert_eq!(state.source_offset as usize, earlier.len() + appended.len());
        assert!(read_new_events(&path, &mut state).unwrap().text.is_empty());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn atomic_tail_compaction_reads_only_lines_after_overlap() {
        let path = temp_path("compact");
        let temporary = path.with_extension("tmp");
        fs::write(&path, b"a\nb\nc\n").unwrap();
        let mut state = OnlineState::default();
        initialize_cursor(&path, &mut state).unwrap();

        fs::write(&temporary, b"b\nc\nd\n").unwrap();
        fs::rename(&temporary, &path).unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();

        assert_eq!(batch.mode, JournalReadMode::Compacted);
        assert_eq!(batch.overlap_lines, 2);
        assert_eq!(batch.text, "d\n");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn same_inode_truncate_compaction_reads_only_lines_after_overlap() {
        let path = temp_path("truncate");
        fs::write(&path, b"a\nb\nc\n").unwrap();
        let inode = fs::metadata(&path).unwrap().ino();
        let mut state = OnlineState::default();
        initialize_cursor(&path, &mut state).unwrap();

        fs::write(&path, b"b\nc\nd\n").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
        let batch = read_new_events(&path, &mut state).unwrap();

        assert_eq!(batch.mode, JournalReadMode::Compacted);
        assert_eq!(batch.overlap_lines, 2);
        assert_eq!(batch.text, "d\n");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rotation_without_overlap_reanchors_without_replay() {
        let path = temp_path("reanchor");
        let temporary = path.with_extension("tmp");
        fs::write(&path, b"a\nb\n").unwrap();
        let mut state = OnlineState::default();
        initialize_cursor(&path, &mut state).unwrap();

        fs::write(&temporary, b"x\ny\n").unwrap();
        fs::rename(&temporary, &path).unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();
        assert_eq!(batch.mode, JournalReadMode::Reanchored);
        assert!(batch.text.is_empty());

        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"z\n")
            .unwrap();
        let batch = read_new_events(&path, &mut state).unwrap();
        assert_eq!(batch.text, "z\n");
        fs::remove_file(path).unwrap();
    }
}
