use super::*;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};

const FAILURE: &str = "recognition-failed";

#[derive(serde::Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Event {
    Prepared,
    Ready,
    Finishing,
    Phrase { sequence: u32, text: String },
    Draft { text: String },
    Error { reason: String },
    Done,
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(Some(_))) {
            return;
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn listen(reader: impl Read + Send + 'static) -> Result<Receiver<Event>> {
    let (send, events) = mpsc::sync_channel(4);
    std::thread::Builder::new()
        .name("lay-voice-events".into())
        .spawn(move || {
            let mut reader = BufReader::new(reader);
            loop {
                let mut line = Vec::new();
                if reader
                    .by_ref()
                    .take(32_768)
                    .read_until(b'\n', &mut line)
                    .is_err()
                    || line.last() != Some(&b'\n')
                {
                    break;
                }
                let Ok(event) = serde_json::from_slice::<Event>(&line) else {
                    break;
                };
                if send.send(event).is_err() {
                    break;
                }
            }
        })
        .map_err(|_| FAILURE)?;
    Ok(events)
}

impl Host {
    pub(super) async fn run(self, serial: u64, mut target: Target, language: String) {
        self.publish().await;
        let mut process = None;
        let result = self
            .stream(serial, &mut target, &language, &mut process)
            .await;
        {
            let mut ctl = self.lock();
            // End capture before preview cleanup can wait on IBus.
            if let (true, Err(reason)) = (ctl.live(serial), result) {
                ctl.revoke(trace_failure(reason));
            }
            ctl.pipe = None;
        }
        // Closing the control pipe asks the worker to stop and reap the
        // recorder. Bound the graceful wait without blocking a service thread.
        if let Some(worker) = process.as_mut() {
            for _ in 0..15 {
                if matches!(worker.0.try_wait(), Ok(Some(_))) {
                    break;
                }
                async_io::Timer::after(Duration::from_millis(10)).await;
            }
        }
        drop(process);
        let cleared = self.clear_draft(serial, &target).await;
        {
            let mut ctl = self.lock();
            if ctl.live(serial) {
                if let Err(reason) = cleared {
                    ctl.revoke(trace_failure(reason));
                } else {
                    ctl.reject(CANCEL);
                    ctl.reason = "";
                }
            }
            ctl.running = false;
            ctl.last_attempt = ctl.last_attempt.max(now_us());
            ctl.pending = None;
        }
        self.publish().await;
    }

    async fn stream(
        &self,
        serial: u64,
        target: &mut Target,
        language: &str,
        process: &mut Option<ChildGuard>,
    ) -> Result<()> {
        bounded(320, self.verify(target)).await?;
        let cfg = preferences();
        if !cfg.voice_enabled || cfg.voice_language != language {
            return Err("disabled");
        }
        let binary = std::env::current_exe()
            .map_err(|_| FAILURE)?
            .with_file_name("lay");
        let events = {
            let mut ctl = self.lock();
            if !ctl.live(serial) || ctl.history != target.history {
                return Err(LOST);
            }
            let child = Command::new(binary)
                .args(["--voice-live", language])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| FAILURE)?;
            let child = &mut process.insert(ChildGuard(child)).0;
            ctl.pipe = child.stdin.take();
            listen(child.stdout.take().ok_or(FAILURE)?)?
        };
        let mut last_check = Instant::now();
        let created = last_check;
        let mut prepared = false;
        let mut ready = false;
        let mut sequence = 0;
        let mut inserted = false;
        loop {
            let finishing = {
                let ctl = self.lock();
                if !ctl.live(serial) || ctl.history != target.history {
                    return Err(LOST);
                }
                ctl.phase == Phase::Finishing
            };
            if finishing {
                self.clear_draft(serial, target).await?;
            }
            if created.elapsed() > Duration::from_secs(155) {
                return Err(FAILURE);
            }
            if last_check.elapsed() >= Duration::from_millis(140) {
                let cfg = preferences();
                if !cfg.voice_enabled || cfg.voice_language != language {
                    return Err("disabled");
                }
                bounded(250, self.verify(target)).await?;
                last_check = Instant::now();
            }
            match events.recv_timeout(Duration::from_millis(20)) {
                Err(RecvTimeoutError::Timeout) => continue,
                Ok(Event::Prepared) if !prepared => {
                    // Loading the model can take seconds. Recheck the original
                    // lease before giving the child permission to open audio.
                    bounded(300, self.verify(target)).await?;
                    let cfg = preferences();
                    let mut ctl = self.lock();
                    if !cfg.voice_enabled
                        || cfg.voice_language != language
                        || !ctl.live(serial)
                        || !target.uninterrupted()
                        || ctl.phase != Phase::Preparing
                        || ctl.history != target.history
                    {
                        return Err(LOST);
                    }
                    ctl.pipe
                        .as_mut()
                        .ok_or(FAILURE)?
                        .write_all(b"start\n")
                        .map_err(|_| FAILURE)?;
                    prepared = true;
                }
                Ok(Event::Ready) if prepared && !ready => {
                    {
                        let mut ctl = self.lock();
                        if !ctl.live(serial) || ctl.phase != Phase::Preparing {
                            return Err(CANCEL);
                        }
                        ctl.started = Some(Instant::now());
                        ctl.phase = Phase::Recording;
                    }
                    ready = true;
                    self.publish().await;
                }
                Ok(Event::Finishing) if ready => {
                    {
                        let mut ctl = self.lock();
                        if !ctl.live(serial) {
                            return Err(CANCEL);
                        }
                        ctl.phase = Phase::Finishing;
                    }
                    self.clear_draft(serial, target).await?;
                    self.publish().await;
                }
                Ok(Event::Draft { text }) if ready => {
                    self.show_draft(serial, target, text, language).await?;
                }
                Ok(Event::Phrase {
                    sequence: number,
                    text,
                }) if ready && number == sequence + 1 => {
                    sequence = number;
                    if !text.trim_matches(' ').is_empty() {
                        self.deliver(serial, target, &text, inserted, language)
                            .await?;
                        inserted = true;
                    } else {
                        self.clear_draft(serial, target).await?;
                    }
                }
                Ok(Event::Done) if ready => return Ok(()),
                Ok(Event::Error { reason }) => {
                    return Err(match reason.as_str() {
                        "model-missing" => "model-missing",
                        "model-damaged" => "model-damaged",
                        "microphone-unavailable" => "microphone-unavailable",
                        "microphone-muted" => "microphone-muted",
                        "microphone-changed" => "microphone-changed",
                        "capture-failed" => "capture-failed",
                        _ => FAILURE,
                    })
                }
                _ => return Err(FAILURE),
            }
        }
    }
}
