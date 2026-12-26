use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::Instant;

const MAX_CHILDREN: usize = 32;
const MAX_CHILDREN_BYTES: usize = MAX_CHILDREN * 11;
const MAX_STAT_BYTES: usize = 4096;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Prompt {
    Absent,
    Ambiguous,
    Line(Line),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    gui_start: u64,
    pid: u32,
    start: u64,
    tty_device: u32,
    tty_fs_device: u64,
    tty_inode: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Helper {
    Other,
    Ask,
    Line,
}

pub(super) fn observe(gui: u32, deadline: Instant) -> Prompt {
    scan(gui, deadline).unwrap_or(Prompt::Ambiguous)
}

fn within(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

fn scan(gui: u32, deadline: Instant) -> io::Result<Prompt> {
    within(deadline)?;
    let gui_dir = proc_dir(gui);
    let kitty = fs::read_link(gui_dir.join("exe"))?;
    let Some(kitten) = installed_kitten(&kitty) else {
        return Ok(Prompt::Absent);
    };
    let gui_start = process_start(&gui_dir, gui)?;
    let children_file = gui_dir.join(format!("task/{gui}/children"));
    let children = bounded_text(&children_file, MAX_CHILDREN_BYTES)?;
    let mut recipient = None;
    let mut foreground_asks = 0;
    for (index, child) in children.split_ascii_whitespace().enumerate() {
        within(deadline)?;
        if index == MAX_CHILDREN {
            return Ok(Prompt::Ambiguous);
        }
        let pid = child.parse::<u32>().map_err(|_| invalid_proc())?;
        let Some((kind, line)) = observe_child(gui, gui_start, pid, &kitten, deadline)? else {
            continue;
        };
        foreground_asks += 1;
        if kind == Helper::Line {
            recipient = Some(line);
        }
        if foreground_asks > 1 && recipient.is_some() {
            return Ok(Prompt::Ambiguous);
        }
    }
    within(deadline)?;
    let Some(line) = recipient else {
        return Ok(Prompt::Absent);
    };
    if process_start(&gui_dir, gui)? != gui_start
        || fs::read_link(gui_dir.join("exe"))? != kitty
        || bounded_text(&children_file, MAX_CHILDREN_BYTES)? != children
    {
        return Ok(Prompt::Ambiguous);
    }
    within(deadline)?;
    Ok(Prompt::Line(line))
}

// Process-wide counters only. Do not open the terminal or sample input.
pub(super) fn read_counts(line: &Line) -> Option<(u64, u64)> {
    let dir = proc_dir(line.pid);
    let counters = bounded_text(&dir.join("io"), 512).ok()?;
    let count = |key| {
        counters
            .lines()
            .find_map(|s| s.strip_prefix(key))?
            .parse::<u64>()
            .ok()
    };
    (process_start(&dir, line.pid).ok()? == line.start)
        .then_some((count("rchar: ")?, count("syscr: ")?))
}

fn installed_kitten(kitty: &Path) -> Option<PathBuf> {
    match kitty.to_str()? {
        "/usr/bin/kitty" | "/usr/local/bin/kitty" => Some(kitty.with_file_name("kitten")),
        _ => None,
    }
}

fn observe_child(
    gui: u32,
    gui_start: u64,
    pid: u32,
    kitten: &Path,
    deadline: Instant,
) -> io::Result<Option<(Helper, Line)>> {
    if pid == 0 || pid == gui {
        return Err(invalid_proc());
    }
    let child = proc_dir(pid);
    let exe = child.join("exe");
    if fs::read_link(&exe)? != kitten {
        return Ok(None);
    }
    within(deadline)?;
    let kind = helper_kind_until(File::open(child.join("cmdline"))?, kitten, deadline)?;
    if kind == Helper::Other {
        return Ok(None);
    }
    // A recognized reader in transition is inconclusive, never proof of a shell.
    let stat = child.join("stat");
    let (tty_device, start) =
        foreground(&bounded_text(&stat, MAX_STAT_BYTES)?, gui, pid).ok_or_else(invalid_proc)?;
    within(deadline)?;
    let (tty_fs_device, tty_inode) = terminal_identity(&child, tty_device)?;
    if foreground(&bounded_text(&stat, MAX_STAT_BYTES)?, gui, pid) != Some((tty_device, start))
        || fs::read_link(&exe)? != kitten
    {
        return Err(invalid_proc());
    }
    Ok(Some((
        kind,
        Line {
            gui_start,
            pid,
            start,
            tty_device,
            tty_fs_device,
            tty_inode,
        },
    )))
}

#[cfg(test)]
fn helper_kind(args: impl Read, kitten: &Path) -> io::Result<Helper> {
    helper_kind_until(
        args,
        kitten,
        Instant::now() + std::time::Duration::from_secs(1),
    )
}

fn helper_kind_until(mut args: impl Read, kitten: &Path, deadline: Instant) -> io::Result<Helper> {
    if !consume_prefix(&mut args, deadline, kitten.as_os_str().as_encoded_bytes())?
        || !consume_prefix(&mut args, deadline, b"\0ask\0")?
    {
        return Ok(Helper::Other);
    }
    if consume_prefix(&mut args, deadline, b"--type\0line\0")? {
        Ok(Helper::Line)
    } else {
        Ok(Helper::Ask)
    }
}

fn consume_prefix(args: &mut impl Read, deadline: Instant, prefix: &[u8]) -> io::Result<bool> {
    // Unbuffered reads stop at the first mismatch or the final NUL.
    for &expected in prefix {
        within(deadline)?;
        let mut byte = [0];
        match args.read_exact(&mut byte) {
            Ok(()) if byte[0] == expected => {}
            Ok(()) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

fn stat_fields(stat: &str, pid: u32) -> Option<impl Iterator<Item = &str>> {
    let (observed_pid, comm_and_fields) = stat.split_once(" (")?;
    if observed_pid.parse::<u32>().ok()? != pid {
        return None;
    }
    Some(
        comm_and_fields
            .rsplit_once(") ")?
            .1
            .split_ascii_whitespace(),
    )
}

fn process_start(proc: &Path, pid: u32) -> io::Result<u64> {
    let stat = bounded_text(&proc.join("stat"), MAX_STAT_BYTES)?;
    stat_fields(&stat, pid)
        .and_then(|mut fields| fields.nth(19)?.parse().ok())
        .filter(|&start| start != 0)
        .ok_or_else(invalid_proc)
}

fn foreground(stat: &str, gui: u32, pid: u32) -> Option<(u32, u64)> {
    // After comm, Linux reports state, ppid, pgrp, session, tty_nr and tpgid.
    let mut fields = stat_fields(stat, pid)?;
    if !matches!(fields.next()?, "S" | "R")
        || fields.next()?.parse::<u32>().ok()? != gui
        || fields.next()?.parse::<u32>().ok()? != pid
        || fields.next()?.parse::<u32>().ok()? != pid
    {
        return None;
    }
    let tty = fields.next()?.parse::<i32>().ok()? as u32;
    if tty == 0 || fields.next()?.parse::<u32>().ok()? != pid {
        return None;
    }
    let start = fields.nth(13)?.parse().ok()?;
    (start != 0).then_some((tty, start))
}

fn terminal_identity(proc: &Path, device: u32) -> io::Result<(u64, u64)> {
    let stdin = proc.join("fd/0");
    // Stat on the proc links preserves the descriptor's devpts instance.
    let input = fs::metadata(&stdin)?;
    let output = fs::metadata(proc.join("fd/1"))?;
    if !input.file_type().is_char_device()
        || !output.file_type().is_char_device()
        || input.rdev() != u64::from(device)
        || output.rdev() != input.rdev()
        || input.dev() != output.dev()
        || input.ino() != output.ino()
    {
        return Err(invalid_proc());
    }
    let tty = fs::read_link(stdin)?;
    if tty.parent() != Some(Path::new("/dev/pts"))
        || !tty
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().iter().all(u8::is_ascii_digit))
    {
        return Err(invalid_proc());
    }
    Ok((input.dev(), input.ino()))
}

fn proc_dir(pid: u32) -> PathBuf {
    Path::new("/proc").join(pid.to_string())
}

fn bounded_text(path: &Path, limit: usize) -> io::Result<String> {
    let mut text = String::new();
    File::open(path)?
        .take((limit + 1) as u64)
        .read_to_string(&mut text)?;
    if text.len() > limit {
        return Err(invalid_proc());
    }
    Ok(text)
}

fn invalid_proc() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_budget_stops_even_before_opening_a_child_or_reading_argv() {
        let now = Instant::now();
        assert_eq!(scan(0, now).unwrap_err().kind(), io::ErrorKind::TimedOut);
        let mut argv = io::Cursor::new(b"/usr/bin/kitten\0ask\0--type\0line\0");
        assert_eq!(
            helper_kind_until(&mut argv, Path::new("/usr/bin/kitten"), now)
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(argv.position(), 0);
    }

    #[test]
    fn line_argv_stops_before_prompt_text() {
        let kitten = Path::new("/usr/bin/kitten");
        let prefix = b"/usr/bin/kitten\0ask\0--type\0line\0";
        let data = [prefix.as_slice(), b"--default\0screen text\0"].concat();
        let mut argv = io::Cursor::new(&data);
        assert_eq!(helper_kind(&mut argv, kitten).unwrap(), Helper::Line);
        assert_eq!(argv.position() as usize, prefix.len());
    }

    #[test]
    fn password_and_other_kitten_commands_are_not_lines() {
        let kitten = Path::new("/usr/bin/kitten");
        for (used, rest, kind) in [
            (
                b"/usr/bin/kitten\0ask\0--type\0p".as_slice(),
                b"assword\0--message\0".as_slice(),
                Helper::Ask,
            ),
            (
                b"/usr/bin/kitten\0_".as_slice(),
                b"_atexit__\0".as_slice(),
                Helper::Other,
            ),
            (
                b"k".as_slice(),
                b"itten\0ask\0--type\0line\0".as_slice(),
                Helper::Other,
            ),
            (
                b"/usr/bin/kitten\0ask\0--type\0line".as_slice(),
                b"".as_slice(),
                Helper::Ask,
            ),
        ] {
            let data = [used, rest].concat();
            let mut argv = io::Cursor::new(&data);
            assert_eq!(helper_kind(&mut argv, kitten).unwrap(), kind);
            assert_eq!(argv.position() as usize, used.len());
        }
    }

    #[test]
    fn running_foreground_reader_cannot_be_ignored_as_absent() {
        let stat = "77 (kitten) R 31 77 77 34817 77 1 2 3 4 5 6 7 8 9 10 11 12 13 148 15";
        assert_eq!(foreground(stat, 31, 77), Some((34817, 148)));
    }

    #[test]
    fn foreground_requires_session_group_terminal_and_direct_parent() {
        let stat = |fields: &str| {
            format!("77 (kitten ) with spaces) {fields} 1 2 3 4 5 6 7 8 9 10 11 12 13 148 15")
        };
        let valid = stat("S 31 77 77 34817 77");
        assert_eq!(foreground(&valid, 31, 77), Some((34817, 148)));
        assert_eq!(foreground(&valid, 31, 76), None);
        for fields in [
            "Z 31 77 77 34817 77",
            "S 30 77 77 34817 77",
            "S 31 76 77 34817 77",
            "S 31 77 76 34817 77",
            "S 31 77 77 0 77",
            "S 31 77 77 34817 76",
        ] {
            assert_eq!(foreground(&stat(fields), 31, 77), None, "{fields}");
        }
    }
}
