//! Serialize only the existing background append/rotation transaction. A lock
//! on the journal itself would stay with the discarded inode after rename.
use super::is_reserved_usage_name;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;

pub(super) const LOCK: &str = ".word_usage_events.lock";

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "unsafe usage journal entry",
    )
}

fn lock_writer(path: &Path) -> io::Result<File> {
    if is_reserved_usage_name(path) {
        return Err(invalid());
    }
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    if !dir.symlink_metadata()?.is_dir() {
        return Err(invalid());
    }
    let guard_path = dir.join(LOCK);
    let guard = crate::private_file::open_private_lock_file(&guard_path)?;
    guard.lock()?;
    // A previous owner may have replaced the directory entry while we waited.
    let actual = guard.metadata()?;
    let named = guard_path.symlink_metadata()?;
    if actual.len() != 0
        || actual.nlink() != 1
        || actual.mode() & 0o077 != 0
        || actual.dev() != named.dev()
        || actual.ino() != named.ino()
    {
        return Err(invalid());
    }
    Ok(guard)
}

// Never called on the live sender. No hot-state mutex inside this scope.
// The only nested lock is the existing restoration preference transaction.
pub(super) fn persist_batch(path: &Path, text: &str, journal_end: &mut usize) -> io::Result<()> {
    let guard = lock_writer(path)?;
    let mut journal = crate::private_file::open_private_journal_for_append(path, &guard)?;
    // A previous write may have persisted the complete object but failed
    // on its LF. Restore the record boundary even if no object needs replay.
    terminate_previous_record(&mut journal)?;
    if *journal_end < text.len() {
        append_records(&mut journal, text, journal_end)?;
    }
    super::restorations::persist(path, text)?;
    super::compact_usage_events_if_needed(path, &journal);
    Ok(())
}

#[cfg(test)]
pub(super) fn persist(path: &Path, text: &str) -> io::Result<()> {
    persist_batch(path, text, &mut 0)
}

fn terminate_previous_record(journal: &mut File) -> io::Result<()> {
    if let Some(last) = journal.metadata()?.len().checked_sub(1) {
        let mut byte = [0];
        journal.read_exact_at(&mut byte, last)?;
        if byte[0] != b'\n' {
            // Preserve a valid UTF-8/JSON line without its delimiter. An
            // incomplete row stays invalid and cannot absorb the next record.
            journal.write_all(b"\n")?;
        }
    }
    Ok(())
}

fn append_records(writer: &mut impl Write, text: &str, journal_end: &mut usize) -> io::Result<()> {
    let remaining = &text.as_bytes()[*journal_end..];
    let mut written = 0;
    let error = loop {
        if written == remaining.len() {
            *journal_end = text.len();
            return Ok(());
        }
        match writer.write(&remaining[written..]) {
            Ok(0) => break io::ErrorKind::WriteZero.into(),
            Ok(bytes) => written += bytes,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => break error,
        }
    };
    // The JSONL reader accepts a complete final object without a newline.
    // Keep that record, as well as all previous complete rows. Only an
    // incomplete object needs replay. Work on bytes even inside UTF-8.
    *journal_end += if remaining.get(written) == Some(&b'\n') {
        written + 1
    } else {
        remaining[..written]
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |index| index + 1)
    };
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    struct FailAfter<'a> {
        journal: &'a mut File,
        left: usize,
    }

    impl Write for FailAfter<'_> {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.left == 0 {
                return Err(io::Error::other("synthetic append failure"));
            }
            let length = self.left.min(data.len());
            let written = self.journal.write(&data[..length])?;
            self.left -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.journal.flush()
        }
    }

    #[test]
    fn refuses_restoration_profile_files_as_journals() {
        let directory =
            std::env::temp_dir().join(format!("lay-usage-journal-roles-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        let journal = directory.join("word_usage_events.jsonl");
        let preferences = super::super::restorations::path(&journal);
        let preference_lock = super::super::restorations::lock_path(&journal);
        let journal_lock = directory.join(LOCK);
        let row = "{\"ts\":1,\"kind\":\"typed\",\"word\":\"дождь\",\"context\":[]}\n";
        for (path, before) in [
            (&preferences, "{\"дождь\":[\"first\"]}"),
            (&preference_lock, ""),
            (&journal_lock, ""),
        ] {
            crate::private_file::write_private_text(path, before).unwrap();
            assert!(is_reserved_usage_name(path));
            assert_eq!(
                persist(path, row).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            assert_eq!(fs::read(path).unwrap(), before.as_bytes());
        }
        assert!(!is_reserved_usage_name(&journal));
        persist(&journal, row).unwrap();
        assert_eq!(fs::read_to_string(&journal).unwrap(), row);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn td581_retry_terminates_the_last_complete_record() {
        let directory =
            std::env::temp_dir().join(format!("lay-td581-last-lf-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        let batch = "{\"word\":\"первый\"}\n";
        let peer = "{\"word\":\"сосед\"}\n";
        for following_writer in [false, true] {
            let path = directory.join(format!("events-{following_writer}.jsonl"));
            let mut end = 0;
            {
                let guard = lock_writer(&path).unwrap();
                let mut journal =
                    crate::private_file::open_private_journal_for_append(&path, &guard).unwrap();
                let mut writer = FailAfter {
                    journal: &mut journal,
                    left: batch.len() - 1,
                };
                assert!(append_records(&mut writer, batch, &mut end).is_err());
            }
            assert_eq!(end, batch.len());
            assert_eq!(
                fs::read(&path).unwrap(),
                &batch.as_bytes()[..batch.len() - 1]
            );
            if following_writer {
                persist(&path, peer).unwrap();
            }
            let expected = if following_writer {
                format!("{batch}{peer}")
            } else {
                batch.to_owned()
            };
            for _ in 0..2 {
                persist_batch(&path, batch, &mut end).unwrap();
                assert_eq!(end, batch.len());
                assert_eq!(fs::read_to_string(&path).unwrap(), expected);
            }
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn td581_partial_records_do_not_duplicate_or_hide_the_following_event() {
        let directory =
            std::env::temp_dir().join(format!("lay-td581-partial-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        let first = "{\"word\":\"первый\"}\n";
        let second = "{\"word\":\"ёжик\"}\n";
        let peer = "{\"word\":\"сосед\"}\n";
        let batch = format!("{first}{second}");
        for (index, cut, expected_end, expected) in [
            (0, 0, 0, ["сосед", "первый", "ёжик"]),
            (1, first.len() - 1, first.len(), ["первый", "сосед", "ёжик"]),
            (
                2,
                first.len() + second.find('ё').unwrap() + 1,
                first.len(),
                ["первый", "сосед", "ёжик"],
            ),
            (3, batch.len() - 1, batch.len(), ["первый", "ёжик", "сосед"]),
        ] {
            let path = directory.join(format!("events-{index}.jsonl"));
            let mut end = 0;
            {
                let guard = lock_writer(&path).unwrap();
                let mut journal =
                    crate::private_file::open_private_journal_for_append(&path, &guard).unwrap();
                let mut writer = FailAfter {
                    journal: &mut journal,
                    left: cut,
                };
                assert!(append_records(&mut writer, &batch, &mut end).is_err());
                assert_eq!(end, expected_end);
            }
            persist(&path, peer).unwrap();
            persist_batch(&path, &batch, &mut end).unwrap();
            assert_eq!(end, batch.len());
            let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
            let words = text
                .lines()
                .filter_map(|line| {
                    let value: serde_json::Value = serde_json::from_str(line).ok()?;
                    value["word"].as_str().map(str::to_owned)
                })
                .collect::<Vec<_>>();
            assert_eq!(words, expected, "write cut at byte {cut}");
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
