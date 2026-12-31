//! Helpers for files that may contain local user text or usage metadata.

use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static ATOMIC_WRITE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Create a private file without replacing any existing path or following links.
/// The caller owns and validates the parent directory.
pub fn create_private_file_new(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
    options.open(path)
}

/// Read an existing regular file without following its final symlink,
/// creating anything, or waiting for a FIFO writer. The caller chooses
/// a trusted path and bounds reads from the returned file descriptor.
#[cfg(unix)]
pub fn open_regular_file_for_read(path: &Path) -> std::io::Result<std::fs::File> {
    open_regular_input(path, libc::O_NOFOLLOW)
}

/// Read the selected profile with the same link semantics as LayConfig::load.
/// A pipe or other non-regular input cannot authorize a journal entry.
#[cfg(unix)]
pub(crate) fn open_selected_profile_for_read(path: &Path) -> std::io::Result<std::fs::File> {
    open_regular_input(path, 0)
}

#[cfg(unix)]
fn open_regular_input(path: &Path, link_flags: i32) -> std::io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_CLOEXEC | libc::O_NONBLOCK | link_flags)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    Ok(file)
}

/// Clear an existing journal under the writer's verified lock. Never create
/// or truncate on open. Reject links and require the open descriptor and
/// the path to still name the same private file after the operation.
#[cfg(unix)]
pub(crate) fn truncate_private_journal(path: &Path, guard: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::{fs, io};

    let named = path.symlink_metadata()?;
    if !named.is_file()
        || named.uid() != guard.metadata()?.uid()
        || named.nlink() != 1
        || named.mode() & 0o200 == 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let file = fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    let opened = file.metadata()?;
    if (opened.dev(), opened.ino()) != (named.dev(), named.ino())
        || opened.nlink() != 1
        || opened.mode() & 0o200 == 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if opened.mode() & 0o7777 != 0o600 {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.set_len(0)?;

    let current = path.symlink_metadata()?;
    if (current.dev(), current.ino()) != (opened.dev(), opened.ino()) || current.len() != 0 {
        return Err(io::Error::other("journal changed during clear"));
    }
    Ok(())
}

/// Open a reusable private lock inode without blocking on a FIFO or following
/// a link. The caller validates the runtime directory and owns lock timing.
#[cfg(unix)]
pub fn open_private_lock_file(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::MetadataExt;

    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.uid() != unsafe { libc::getuid() }
        || meta.mode() & 0o077 != 0
        || meta.nlink() != 1
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "unsafe private lock file",
        ));
    }
    Ok(file)
}

/// Hold a separate lock file for a complete read/modify/rename transaction.
pub(crate) fn lock_private_file(path: &Path) -> std::io::Result<std::fs::File> {
    ensure_parent(path)?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    options
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        loop {
            // The owned descriptor stays open throughout the transaction.
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
                break;
            }
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
    #[cfg(not(unix))]
    return Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "private transaction locks require Unix",
    ));
    Ok(file)
}

/// Open the regular, single-link journal owned by the private lock holder.
/// The caller keeps the separate directory lock through append and rotation.
#[cfg(unix)]
pub(crate) fn open_private_journal_for_append(
    path: &Path,
    guard: &std::fs::File,
) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let journal = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    let meta = journal.metadata()?;
    if !meta.is_file() || meta.uid() != guard.metadata()?.uid() || meta.nlink() != 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "unsafe usage journal entry",
        ));
    }
    if meta.mode() & 0o7777 != 0o600 {
        journal.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(journal)
}

pub fn append_private_text(path: &Path, text: &str) -> std::io::Result<()> {
    ensure_parent(path)?;
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path)?;
    restrict_file_permissions(path);
    file.write_all(text.as_bytes())
}

pub fn write_private_text(path: &Path, text: &str) -> std::io::Result<()> {
    write_private_bytes(path, text.as_bytes())
}

pub fn write_private_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    ensure_parent(path)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path)?;
    restrict_file_permissions(path);
    file.write_all(bytes)
}

/// Write an explicit derived file after excluding aliases of its source.
#[cfg(unix)]
pub(crate) fn write_private_bytes_distinct_from_input(
    path: &Path,
    bytes: &[u8],
    input_path: &Path,
    input: &std::fs::File,
) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    ensure_parent(path)?;
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = output.metadata()?;
    let same_file =
        |other: std::fs::Metadata| (metadata.dev(), metadata.ino()) == (other.dev(), other.ino());
    if !metadata.is_file() || same_file(input.metadata()?) || same_file(input_path.metadata()?) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "feedback snapshot needs a regular destination distinct from the source",
        ));
    }
    output.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    output.set_len(0)?;
    output.write_all(bytes)
}

pub fn write_private_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    ensure_parent(path)?;
    let sequence = ATOMIC_WRITE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("private");
    let temporary = path.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), sequence));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
    let mut file = options.open(&temporary)?;
    let mut write = || {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(bytes)?;
        file.sync_all()
    };
    if let Err(error) = write() {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    drop(file);
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

fn ensure_parent(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[cfg(unix)]
    #[test]
    fn transaction_lock_excludes_other_descriptors_until_drop() {
        use std::os::fd::AsRawFd;
        let tmp = std::env::temp_dir().join(format!(
            "lay-private-lock-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = tmp.join("state.lock");
        let held = lock_private_file(&path).unwrap();
        let other = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        assert_eq!(
            unsafe { libc::flock(other.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
            -1
        );
        assert_eq!(
            std::io::Error::last_os_error().kind(),
            std::io::ErrorKind::WouldBlock
        );
        drop(held);
        assert_eq!(
            unsafe { libc::flock(other.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
            0
        );
        drop(other);
        std::fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn writes_and_appends_private_text() {
        let tmp = std::env::temp_dir().join(format!(
            "lay-private-file-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = tmp.join("nested").join("private.txt");

        write_private_text(&path, "one\n").unwrap();
        append_private_text(&path, "two\n").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        let _ = std::fs::remove_dir_all(tmp);
    }

    #[test]
    fn atomic_write_replaces_complete_private_file() {
        let tmp = std::env::temp_dir().join(format!(
            "lay-private-atomic-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = tmp.join("runtime.json");

        write_private_bytes_atomic(&path, br#"{"generation":1}"#).unwrap();
        write_private_bytes_atomic(&path, br#"{"generation":2}"#).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), br#"{"generation":2}"#);
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let _ = std::fs::remove_dir_all(tmp);
    }
}
