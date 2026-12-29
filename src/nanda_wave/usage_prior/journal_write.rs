//! Serialize only the existing background append/rotation transaction. A lock
//! on the journal itself would stay with the discarded inode after rename.
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const LOCK: &str = ".word_usage_events.lock";

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "unsafe usage journal entry",
    )
}

fn lock_writer(path: &Path) -> io::Result<File> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    if !dir.symlink_metadata()?.is_dir() || path.file_name() == Some(LOCK.as_ref()) {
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
pub(super) fn persist(path: &Path, text: &str) -> io::Result<()> {
    let guard = lock_writer(path)?;
    let mut journal = crate::private_file::open_private_journal_for_append(path, &guard)?;
    journal.write_all(text.as_bytes())?;
    super::restorations::persist(path, text)?;
    super::compact_usage_events_if_needed(path, &journal);
    Ok(())
}
