use super::{pcm::FRAME_BYTES, Event, Failure, MAX_BYTES, MAX_CAPTURE};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const STDIN: libc::c_int = libc::STDIN_FILENO;
const STDOUT: libc::c_int = libc::STDOUT_FILENO;
const CLOSED: libc::c_short = libc::POLLHUP | libc::POLLERR | libc::POLLNVAL;
const NO_PCM_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_PENDING_EVENTS: usize = 8;
const STDBUF: &str = "/usr/bin/stdbuf";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Request {
    None,
    Start,
    Stop,
    Cancel,
}

#[derive(Default)]
pub(super) struct Control {
    prefix: [u8; 6],
    filled: usize,
}

pub(super) struct Activity {
    pub(super) request: Request,
    pub(super) audio: bool,
}

impl Control {
    pub(super) fn wait(
        &mut self,
        recorder: Option<&Recorder>,
        output: &EventOutput,
        decoder: Option<&mut io::PipeReader>,
        wait_ms: i32,
    ) -> Result<Activity, Failure> {
        let decoder_fd = decoder.as_ref().map_or(-1, |pipe| pipe.as_raw_fd());
        let fds = [
            descriptor(STDIN, libc::POLLIN),
            descriptor(recorder.map_or(-1, |source| source.pcm.fd()), libc::POLLIN),
            descriptor(STDOUT, output.poll_events()),
            descriptor(decoder_fd, libc::POLLIN),
        ];
        self.wait_descriptors(fds, decoder, wait_ms)
    }

    pub(super) fn wait_descriptors(
        &mut self,
        mut fds: [libc::pollfd; 4],
        decoder: Option<&mut io::PipeReader>,
        wait_ms: i32,
    ) -> Result<Activity, Failure> {
        poll(&mut fds, wait_ms).map_err(|_| Failure::CaptureFailed)?;
        let request = if (fds[0].revents | fds[2].revents) & CLOSED != 0 {
            Request::Cancel
        } else if fds[0].revents & libc::POLLIN != 0 {
            let mut input = [0; 32];
            // This process is the only reader, and poll reported that the control pipe is readable.
            let count = unsafe { libc::read(fds[0].fd, input.as_mut_ptr().cast(), input.len()) };
            match count {
                0 => Request::Cancel,
                count if count > 0 => self.consume(&input[..count as usize]),
                _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => {
                    Request::None
                }
                _ => return Err(Failure::CaptureFailed),
            }
        } else {
            Request::None
        };
        if let Some(decoder) = decoder.filter(|_| fds[3].revents & libc::POLLIN != 0) {
            match decoder.read(&mut [0]) {
                Ok(_) => (),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => (),
                Err(_) => return Err(Failure::RecognitionFailed),
            }
        }
        Ok(Activity {
            request,
            audio: fds[1].revents != 0,
        })
    }

    pub(super) fn consume(&mut self, bytes: &[u8]) -> Request {
        const START: &[u8] = b"start\n";
        const STOP: &[u8] = b"stop\n";
        let mut request = Request::None;
        for &byte in bytes {
            self.prefix[self.filled] = byte;
            self.filled += 1;
            let prefix = &self.prefix[..self.filled];
            if prefix == STOP {
                self.filled = 0;
                request = Request::Stop;
            } else if prefix == START && request == Request::None {
                self.filled = 0;
                request = Request::Start;
            } else if prefix == START || (!START.starts_with(prefix) && !STOP.starts_with(prefix)) {
                // Cancellation and malformed or repeated starts fail closed.
                self.filled = 0;
                return Request::Cancel;
            }
        }
        request
    }

    pub(super) fn at_prepared_boundary(&self, request: Request) -> Request {
        match request {
            Request::None if self.filled != 0 => Request::Cancel,
            request => request,
        }
    }
}

pub(super) struct Recorder {
    child: Child,
    pub(super) pcm: PcmPipe,
}

impl Recorder {
    pub(super) fn raw_flag() -> Result<bool, Failure> {
        let help = recorder_command(false)
            .arg("--help")
            .output()
            .map_err(|_| Failure::MicrophoneUnavailable)?;
        let help_text = [help.stdout, help.stderr].concat();
        let help_text = String::from_utf8_lossy(&help_text);
        if !help.status.success()
            || !["--rate", "--channels", "--format", "--properties"]
                .into_iter()
                .all(|flag| help_text.contains(flag))
        {
            return Err(Failure::MicrophoneUnavailable);
        }
        // Earlier versions choose raw PCM for stdout without an explicit flag.
        Ok(help_text
            .split_ascii_whitespace()
            .any(|flag| flag == "--raw"))
    }

    pub(super) fn start(raw_flag: bool) -> Result<Self, Failure> {
        let mut command = recorder_command(true);
        if raw_flag {
            command.arg("--raw");
        }
        let mut child = command
            .arg(format!("--rate={}", tinyasr::SAMPLE_RATE))
            .args(["--channels=1", "--format=s16", "--latency=50ms"])
            .args([
                "--properties",
                "{ node.dont-reconnect = true node.dont-move = true }",
            ])
            .arg("-")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failure::MicrophoneUnavailable)?;
        let audio = child.stdout.take().expect("piped recorder stdout");
        Ok(Self {
            child,
            pcm: PcmPipe::new(audio.into()),
        })
    }

    pub(super) fn stop(
        mut self,
        preserve_queued: bool,
        poll_request: impl FnMut() -> Result<Request, Failure>,
        frame: impl FnMut(&[u8; FRAME_BYTES]) -> Result<(), Failure>,
    ) -> Result<Option<Vec<u8>>, Failure> {
        let child = &mut self.child;
        self.pcm.stop(
            preserve_queued,
            || {
                let _ = child.kill();
            },
            poll_request,
            frame,
        )
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) struct PcmPipe {
    audio: fs::File,
    frame: [u8; FRAME_BYTES],
    filled: usize,
    bytes: usize,
    started: Instant,
    last_pcm: Instant,
}

impl PcmPipe {
    pub(super) fn new(audio: OwnedFd) -> Self {
        let started = Instant::now();
        Self {
            audio: audio.into(),
            started,
            last_pcm: started,
            frame: [0; FRAME_BYTES],
            filled: 0,
            bytes: 0,
        }
    }

    pub(super) fn fd(&self) -> libc::c_int {
        self.audio.as_raw_fd()
    }

    pub(super) fn wait_ms(&self, ms: i32) -> i32 {
        if self.bytes == MAX_BYTES {
            return 0;
        }
        let remaining = MAX_CAPTURE.saturating_sub(self.started.elapsed());
        ms.min(remaining.as_millis() as i32)
    }

    pub(super) fn at_limit(&self) -> bool {
        self.bytes >= MAX_BYTES || self.started.elapsed() >= MAX_CAPTURE
    }

    pub(super) fn read_frame(&mut self) -> Result<bool, Failure> {
        let mut remaining = MAX_BYTES - self.bytes;
        self.read_frame_until(&mut remaining)
    }

    fn read_frame_until(&mut self, remaining: &mut usize) -> Result<bool, Failure> {
        let capacity = (*remaining).min(FRAME_BYTES - self.filled);
        match self
            .audio
            .read(&mut self.frame[self.filled..self.filled + capacity])
        {
            Ok(0) => return Err(self.lost_source()),
            Ok(count) => {
                self.last_pcm = Instant::now();
                self.bytes += count;
                self.filled += count;
                *remaining -= count;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => return Ok(false),
            Err(_) => return Err(self.lost_source()),
        }
        if self.filled == FRAME_BYTES {
            self.filled = 0;
            if self.first_frame()
                && self.frame.starts_with(b"RIFF")
                && &self.frame[8..12] == b"WAVE"
            {
                return Err(Failure::CaptureFailed);
            }
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn first_frame(&self) -> bool {
        self.bytes == FRAME_BYTES
    }

    pub(super) fn frame(&self) -> &[u8; FRAME_BYTES] {
        &self.frame
    }

    pub(super) fn check_alive(&self) -> Result<(), Failure> {
        if self.last_pcm.elapsed() >= NO_PCM_TIMEOUT {
            return Err(self.lost_source());
        }
        Ok(())
    }

    fn lost_source(&self) -> Failure {
        if self.bytes < FRAME_BYTES {
            Failure::MicrophoneUnavailable
        } else {
            Failure::CaptureFailed
        }
    }

    pub(super) fn stop(
        &mut self,
        preserve_queued: bool,
        stop_writer: impl FnOnce(),
        mut poll_request: impl FnMut() -> Result<Request, Failure>,
        mut frame: impl FnMut(&[u8; FRAME_BYTES]) -> Result<(), Failure>,
    ) -> Result<Option<Vec<u8>>, Failure> {
        // Stop before Ready and the automatic time/byte cutoff keep their old boundary.
        let mut remaining = if preserve_queued && self.bytes >= FRAME_BYTES {
            self.queued_bytes()?.min(MAX_BYTES - self.bytes)
        } else {
            0
        };
        stop_writer();
        if remaining != 0 {
            loop {
                if matches!(poll_request()?, Request::Cancel | Request::Start) {
                    return Ok(None);
                }
                if remaining == 0 {
                    break;
                }
                if self.read_frame_until(&mut remaining)? {
                    frame(self.frame())?;
                }
            }
        }
        Ok(Some(self.frame[..self.filled].to_vec()))
    }

    fn queued_bytes(&self) -> Result<usize, Failure> {
        let mut bytes: libc::c_int = 0;
        // The worker is the pipe's only reader. The snapshot bounds the reads
        // even if the recorder writes again before its kill is delivered.
        if unsafe { libc::ioctl(self.fd(), libc::FIONREAD, &mut bytes) } == -1 {
            return Err(self.lost_source());
        }
        usize::try_from(bytes).map_err(|_| self.lost_source())
    }
}

fn recorder_command(unbuffered: bool) -> Command {
    let owner = std::process::id() as libc::pid_t;
    // Raw stdout can be held in a stdio buffer across several PipeWire cycles.
    let mut command = if unbuffered
        && fs::metadata(STDBUF).is_ok_and(|meta| meta.is_file() && executable_by_all(meta.mode()))
    {
        let mut command = Command::new(STDBUF);
        command.args(["-o0", "pw-record"]);
        command
    } else {
        Command::new("pw-record")
    };
    command.stdin(Stdio::null());
    // The child must lose the microphone even if the worker is killed. Check
    // for the parent dying before the kernel could arm the signal as well.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as libc::c_ulong,
                0 as libc::c_ulong,
                0 as libc::c_ulong,
                0 as libc::c_ulong,
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
            if libc::getppid() != owner {
                return Err(io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    command
}

pub(super) fn executable_by_all(mode: u32) -> bool {
    mode & 0o111 == 0o111
}

pub(super) struct EventOutput {
    flags: libc::c_int,
    lines: VecDeque<OutputLine>,
    offset: usize,
}

struct OutputLine {
    bytes: Vec<u8>,
    draft: bool,
}

impl EventOutput {
    pub(super) fn new() -> Result<Self, Failure> {
        let flags = unsafe { libc::fcntl(STDOUT, libc::F_GETFL) };
        // A stopped reader of the event pipe must never keep the mic open.
        if flags == -1
            || unsafe { libc::fcntl(STDOUT, libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1
        {
            return Err(Failure::RecognitionFailed);
        }
        Ok(Self {
            flags,
            lines: VecDeque::new(),
            offset: 0,
        })
    }

    fn poll_events(&self) -> libc::c_short {
        if self.lines.is_empty() {
            0
        } else {
            libc::POLLOUT
        }
    }

    pub(super) fn publish(&mut self, event: Event<'_>) -> Result<(), Failure> {
        // A newer draft or authoritative event supersedes pending, unwritten drafts.
        self.discard_unwritten_drafts();
        let draft = matches!(event, Event::Draft { .. });
        if self.lines.len() == MAX_PENDING_EVENTS {
            return if draft {
                Ok(())
            } else {
                Err(Failure::RecognitionFailed)
            };
        }
        let mut bytes = serde_json::to_vec(&event).map_err(|_| Failure::RecognitionFailed)?;
        bytes.push(b'\n');
        self.lines.push_back(OutputLine { bytes, draft });
        self.flush()
    }

    pub(super) fn flush(&mut self) -> Result<(), Failure> {
        while let Some(line) = self.lines.front() {
            let bytes = &line.bytes[self.offset..];
            let count = unsafe { libc::write(STDOUT, bytes.as_ptr().cast(), bytes.len()) };
            if count > 0 {
                self.offset += count as usize;
                if self.offset == line.bytes.len() {
                    self.lines.pop_front();
                    self.offset = 0;
                }
                continue;
            }
            if count < 0
                && matches!(
                    io::Error::last_os_error().kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                )
            {
                return Ok(());
            }
            return Err(Failure::RecognitionFailed);
        }
        Ok(())
    }

    pub(super) fn discard_unwritten(&mut self) {
        // A partially sent line still needs its terminator for JSON framing.
        self.lines.truncate(usize::from(self.offset != 0));
    }

    pub(super) fn discard_unwritten_drafts(&mut self) {
        let mut started = self.offset != 0;
        self.lines.retain(|line| {
            let keep = started || !line.draft;
            started = false;
            keep
        });
    }

    pub(super) fn finish(&mut self, event: Event<'_>) -> Result<(), Failure> {
        self.publish(event)?;
        let deadline = Instant::now() + Duration::from_secs(1);
        while !self.lines.is_empty() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(Failure::RecognitionFailed);
            }
            let mut fd = [descriptor(STDOUT, libc::POLLOUT)];
            poll(&mut fd, remaining.as_millis() as i32).map_err(|_| Failure::RecognitionFailed)?;
            self.flush()?;
        }
        Ok(())
    }
}

impl Drop for EventOutput {
    fn drop(&mut self) {
        unsafe { libc::fcntl(STDOUT, libc::F_SETFL, self.flags) };
    }
}

fn descriptor(fd: libc::c_int, events: libc::c_short) -> libc::pollfd {
    libc::pollfd {
        fd,
        events,
        revents: 0,
    }
}

pub(super) fn poll(fds: &mut [libc::pollfd], wait_ms: i32) -> io::Result<()> {
    // The slice supplies exactly the number of initialized descriptors passed to poll.
    let count = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, wait_ms) };
    if count < 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
    Ok(())
}
