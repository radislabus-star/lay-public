//! Manual replacement in one local WezTerm XIM pane. The existing terminal
//! executor owns the edit. The temporary receipt never qualifies native typing.
use super::{plasma_desktop, AdmissionToken, FocusedWindow, LayIbusEngine, OBSERVATION_BUDGET};
use crate::window_interaction::desktop::kde::native_window_continues;
use sha2::{Digest, Sha256};
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

#[path = "wezterm/presentation.rs"]
mod presentation;

#[cfg(test)]
#[path = "wezterm/tests.rs"]
mod tests;

#[derive(Clone, PartialEq, Eq)]
struct Pane {
    id: u64,
    tab: u64,
    window: u64,
    x: usize,
    y: usize,
    tty: String,
}

impl Pane {
    fn read(value: &serde_json::Value) -> Option<Self> {
        // With several panes the mux's active flag alone does not establish
        // which X11 window owns a given tab.
        let [v] = value.as_array()?.as_slice() else {
            return None;
        };
        let tty = v["tty_name"].as_str()?;
        let pts = tty.strip_prefix("/dev/pts/")?;
        let x = v["cursor_x"].as_u64()?;
        let y = v["cursor_y"].as_u64()?;
        if v["is_active"] != true
            || v["cursor_visibility"] != "Visible"
            || pts.is_empty()
            || !pts.bytes().all(|c| c.is_ascii_digit())
            || x == 0
            || x >= v["size"]["cols"].as_u64()?
            || x > 1024
            || y >= v["size"]["rows"].as_u64()?
        {
            return None;
        }
        Some(Self {
            id: v["pane_id"].as_u64()?,
            tab: v["tab_id"].as_u64()?,
            window: v["window_id"].as_u64()?,
            x: x.try_into().ok()?,
            y: y.try_into().ok()?,
            tty: tty.into(),
        })
    }
}

// Limit scalar deletion to printable, unambiguous single-cell characters.
// A wrapped word, uncertain width, control, or multiple delimiters abstains.
fn one_cell(c: char) -> bool {
    matches!(c, ' '..='~' | 'а'..='я' | 'А'..='Я' | 'Ё' | 'ё')
}

fn suffix(tail: &str) -> Option<&str> {
    let line = tail.strip_suffix(' ').unwrap_or(tail);
    let word = line
        .rsplit_once(char::is_whitespace)
        .map_or(line, |(_, w)| w);
    (!word.is_empty() && word.chars().count() <= 64 && word.chars().all(one_cell))
        .then(|| &tail[line.len() - word.len()..])
}

fn row_matches(row: &str, x: usize, old: &str) -> bool {
    row.chars().count() == x
        && row.chars().all(one_cell)
        && row
            .strip_suffix(old)
            .is_some_and(|before| before.ends_with(' '))
}

fn erase(old: &str, count: u32, insert: &str) -> Option<String> {
    let n = usize::try_from(count).ok()?;
    if suffix(old)? != old
        || suffix(insert)? != insert
        || old.ends_with(' ') != insert.ends_with(' ')
        || old.chars().count() != n
        || insert.chars().count() != n
    {
        return None;
    }
    // XCompoundText silently omits DEL and BS. Standard Bash Readline
    // accepts cursor-left and forward-delete in the same XIM CommitText.
    Some("\x1b[D".repeat(n) + &"\x1b[3~".repeat(n))
}

fn shell_start(stat: &str, gui: u32, shell: u32) -> Option<u64> {
    // /proc/PID/stat after comm: state, ppid, pgrp, session, tty_nr, tpgid ...
    let mut fields = stat.rsplit_once(") ")?.1.split_whitespace();
    if fields.next()? != "S"
        || fields.next()?.parse::<u32>().ok()? != gui
        || fields.next()?.parse::<u32>().ok()? != shell
        || fields.next()?.parse::<u32>().ok()? != shell
        || fields.next()?.parse::<i32>().ok()? == 0
        || fields.next()?.parse::<u32>().ok()? != shell
    {
        return None;
    }
    fields.nth(13)?.parse().ok()
}

fn foreground_bash(gui: u32, tty: &str) -> Option<(u32, u64)> {
    let children = fs::read_to_string(format!("/proc/{gui}/task/{gui}/children")).ok()?;
    let mut shells = children.split_whitespace().filter_map(|s| {
        let pid = s.parse::<u32>().ok()?;
        let proc = PathBuf::from(format!("/proc/{pid}"));
        if fs::read_link(proc.join("exe")).ok()? != Path::new("/usr/bin/bash")
            || fs::read_link(proc.join("fd/0")).ok()? != Path::new(tty)
            || fs::read_link(proc.join("fd/1")).ok()? != Path::new(tty)
        {
            return None;
        }
        Some((
            pid,
            shell_start(&fs::read_to_string(proc.join("stat")).ok()?, gui, pid)?,
        ))
    });
    let shell = shells.next()?;
    if shells.next().is_some() {
        return None;
    }
    // Only inspect the existing kernel PTY. Never read or write user input.
    // A session leader could acquire a controlling tty on open.
    // SAFETY: getsid(0) queries the current process without pointers.
    let sid = unsafe { libc::getsid(0) };
    if sid < 0
        || sid as u32 == std::process::id()
        || !fs::symlink_metadata(tty).ok()?.file_type().is_char_device()
    {
        return None;
    }
    let file = fs::File::open(tty).ok()?;
    let mut attrs = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: the live read-only PTY fd and writable termios storage last
    // through tcgetattr. Only read the result after a successful call.
    if unsafe { libc::tcgetattr(file.as_raw_fd(), attrs.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: tcgetattr initialized the structure on success.
    let attrs = unsafe { attrs.assume_init() };
    readline_mode(
        attrs.c_iflag,
        attrs.c_lflag,
        attrs.c_cc[libc::VMIN],
        attrs.c_cc[libc::VTIME],
    )
    .then_some(shell)
}

fn readline_mode(input: libc::tcflag_t, local: libc::tcflag_t, min: u8, time: u8) -> bool {
    // Both silent read -n and Readline turn off ICANON and ECHO. In the
    // latter the editor handles CR itself and keeps the normal echo-kill
    // flag. Refuse nonstandard profiles rather than sending editing keys.
    input & (libc::ICRNL | libc::INLCR | libc::IGNCR) == 0
        && local & (libc::ICANON | libc::ECHO | libc::ISIG | libc::ECHOK)
            == libc::ISIG | libc::ECHOK
        && min == 1
        && time == 0
}

fn finished(pid: u32, until: Instant) -> bool {
    // SAFETY: pidfd_open takes the child PID and zero flags, no pointers.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        return false;
    }
    // SAFETY: a successful pidfd_open returns a fresh, owned descriptor.
    let handle = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    let mut event = libc::pollfd {
        fd: handle.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = until.saturating_duration_since(Instant::now()).as_millis() as i32;
    // SAFETY: the single writable pollfd and the pidfd stay alive during poll.
    let ready = unsafe { libc::poll(&mut event, 1, ms) };
    ready == 1 && event.revents & libc::POLLIN != 0
}

fn cli(socket: &Path, args: &[&str], until: Instant) -> Option<Vec<u8>> {
    if Instant::now() >= until {
        return None;
    }
    let mut child = Command::new("/usr/bin/wezterm")
        .env_clear()
        .env("WEZTERM_UNIX_SOCKET", socket)
        .env("HOME", std::env::var_os("HOME")?)
        .env("XDG_RUNTIME_DIR", std::env::var_os("XDG_RUNTIME_DIR")?)
        .env("LANG", "C.UTF-8")
        .args(["--skip-config", "cli", "--no-auto-start"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if !finished(child.id(), until) {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    // A reply larger than the pipe cannot finish and times out above.
    let result = child.wait_with_output().ok()?;
    (result.status.success() && result.stdout.len() <= 8192 && Instant::now() < until)
        .then_some(result.stdout)
}

#[derive(Clone, PartialEq, Eq)]
struct Line {
    pane: Pane,
    shell: (u32, u64),
    row_digest: [u8; 32],
}

fn read_pane(socket: &Path, until: Instant) -> Option<Pane> {
    let info = cli(socket, &["list", "--format", "json"], until)?;
    Pane::read(&serde_json::from_slice(&info).ok()?)
}

fn gui_socket(gui: u32) -> Option<PathBuf> {
    let socket =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(format!("wezterm/gui-sock-{gui}"));
    let meta = fs::symlink_metadata(&socket).ok()?;
    if !meta.file_type().is_socket() || meta.uid() != fs::metadata("/proc/self").ok()?.uid() {
        return None;
    }
    Some(socket)
}

fn observe(gui: u32, old: &str, until: Instant, pinned: Option<&Line>) -> Option<Line> {
    let socket = gui_socket(gui)?;
    // The second read must address the original row, never a new active
    // pane. Recheck the focused pane and cursor after reading that row.
    let pane = match pinned {
        Some(line) => line.pane.clone(),
        None => read_pane(&socket, until)?,
    };
    let shell = foreground_bash(gui, &pane.tty)?;
    if pinned.is_some_and(|line| line.shell != shell) {
        return None;
    }
    let y = pane.y.to_string();
    let data = cli(
        &socket,
        &[
            "get-text",
            "--pane-id",
            &pane.id.to_string(),
            "--start-line",
            &y,
            "--end-line",
            &y,
        ],
        until,
    )?;
    let row = std::str::from_utf8(&data).ok()?.strip_suffix('\n')?;
    if !row_matches(row, pane.x, old)
        || (pinned.is_some() && read_pane(&socket, until)? != pane)
        || foreground_bash(gui, &pane.tty)? != shell
    {
        return None;
    }
    Some(Line {
        pane,
        shell,
        row_digest: Sha256::digest(row.as_bytes()).into(),
    })
}

// None is reserved for a different client. Once identified, a failed
// check consumes this gesture without ever delegating the old word.
fn window(until: Instant) -> super::NativeResult<Option<FocusedWindow>> {
    let current = crate::kde_focus::read_with_deadline(until, false).map_err(|_| "desktop")?;
    let info: serde_json::Value = serde_json::from_str(&current.info).map_err(|_| "identity")?;
    if info["wmClass"] != "org.wezfurlong.wezterm" {
        return Ok(None);
    }
    if !matches!(info["appId"].as_str(), Some("" | "org.wezfurlong.wezterm")) {
        return Err("app_id");
    }
    let focus = FocusedWindow::from_info(current.identity, &current.info).ok_or("identity")?;
    let has_focus = if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland") {
        plasma_desktop::focused_xwayland_wezterm() == Some(focus.pid)
    } else {
        let class = plasma_desktop::terminal_class(focus.pid, Some(0)).ok_or("exe")?;
        plasma_desktop::terminal_focused(focus.pid, class)
    };
    if !has_focus || Instant::now() >= until {
        return Err("focus");
    }
    Ok(Some(focus))
}

#[derive(Clone)]
pub(in crate::window_interaction) struct ManualLine {
    token: AdmissionToken,
    desktop: FocusedWindow,
    epoch: u64,
    line: Line,
    until: Instant,
}

fn xim_session(session: Option<&str>, x_display: bool, wayland_display: bool) -> bool {
    session == Some("x11") || (session == Some("wayland") && x_display && wayland_display)
}

impl LayIbusEngine {
    fn manual_xim_profile(&self) -> bool {
        let c = &self.client_context;
        self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && self.config.trigger == "double-lshift"
            && !c.surrounding_text_supported
            && !c.surrounding_text_callback_observed
            && !c.exact_surrounding_refresh_available
            && c.native_document_binding.is_none()
            && c.surrounding_text_snapshot.is_none()
            && c.preedit_text_supported
            && c.cursor_cell_width == 0
            && c.content_purpose == 0
            && !self.atomic.active
            && !self.atomic.speculation
            && self.content_allows_text_assistance()
            && !self.context_handoff_sealed
            && !self.has_live_composition_state()
            && !self.composition.legacy_word_preedit_active
            && !self.layout_gesture.pending_manual_toggle
            && self.committed_tail.pending_visible_postcondition.is_none()
            && !self.exact_replay_quarantine_active()
            && !self.exact_replay_tail_change_quarantined
            && !self.committed_tail.buffer.is_empty()
            && xim_session(
                std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
                std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()),
                std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
            )
            && self
                .shared
                .lock()
                .is_ok_and(|s| s.pending_auto_undo.is_none())
    }

    fn manual_xim_token(&self) -> Option<AdmissionToken> {
        let token = self.context_bridge_token.as_ref()?;
        (self.context_word_is_known()
            && self.context_token.as_ref() == Some(token)
            && self.context_admission.as_ref()?.revalidate_bridge(token))
        .then(|| token.clone())
    }

    pub(in crate::window_interaction) async fn observe_kde_manual_line(&mut self) -> bool {
        if !self.manual_xim_profile() {
            return true;
        }
        let until = Instant::now() + OBSERVATION_BUDGET;
        // A pending mutating key invalidates the bridge even while the
        // ordinary context token is still live. Never delegate on that loss.
        let Some(token) = self.manual_xim_token() else {
            return false;
        };
        let old = suffix(&self.committed_tail.buffer).map(str::to_owned);
        let epoch = self.committed_tail.epoch;
        let result = super::bounded(
            until,
            blocking::unblock(move || {
                let Some(desktop) = window(until)? else {
                    return Ok(None);
                };
                let line = observe(desktop.pid, old.as_deref().ok_or("suffix")?, until, None)
                    .ok_or("row")?;
                Ok(Some((desktop, line)))
            }),
        )
        .await;
        let (desktop, line) = match result {
            Ok(None) => return self.manual_xim_token().as_ref() == Some(&token),
            Ok(Some(witness)) => witness,
            Err(reason) => {
                crate::trace::record(format!(
                    r#"{{"kind":"ibus_manual_terminal","stage":"rejected","reason":"{reason}"}}"#
                ));
                return false;
            }
        };
        self.client_context.manual_terminal_line = Some(Box::new(ManualLine {
            token,
            desktop,
            line,
            epoch,
            until,
        }));
        self.manual_terminal_line_is_current()
    }

    pub(crate) fn has_manual_terminal_line(&self) -> bool {
        self.client_context.manual_terminal_line.is_some()
    }

    pub(in crate::window_interaction) fn manual_terminal_line_is_current(&self) -> bool {
        self.client_context
            .manual_terminal_line
            .as_ref()
            .is_some_and(|p| {
                self.committed_tail.epoch == p.epoch
                    && Instant::now() < p.until
                    && self.manual_xim_profile()
                    && self.manual_xim_token().as_ref() == Some(&p.token)
            })
    }

    pub(crate) async fn verified_manual_erase_prefix(
        &self,
        count: u32,
        insert: &str,
    ) -> Option<String> {
        let p = self.client_context.manual_terminal_line.as_ref()?;
        let old = suffix(&self.committed_tail.buffer)?.to_owned();
        let prefix = erase(&old, count, insert)?;
        let until = p.until;
        if !self.manual_terminal_line_is_current() {
            return None;
        }
        let desktop = p.desktop.clone();
        let pinned = p.line.clone();
        let actual = super::bounded(
            until,
            blocking::unblock(move || {
                let start = window(until)?.ok_or("window")?;
                if !native_window_continues(&desktop, &start) {
                    return Err("window");
                }
                let line = observe(desktop.pid, &old, until, Some(&pinned)).ok_or("row")?;
                if !native_window_continues(&start, &window(until)?.ok_or("window")?) {
                    return Err("window");
                }
                Ok(line)
            }),
        )
        .await;
        match actual {
            Ok(line) if line == p.line && self.manual_terminal_line_is_current() => Some(prefix),
            result => {
                let reason = match result {
                    _ if Instant::now() >= until => "deadline",
                    Err(reason) => reason,
                    _ => "changed",
                };
                crate::trace::record(format!(
                    r#"{{"kind":"ibus_manual_terminal","stage":"final_rejected","reason":"{reason}"}}"#
                ));
                None
            }
        }
    }
}
