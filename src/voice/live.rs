//! In-memory capture for one explicitly started IME dictation session.
//!
//! The supervisor owns the recorder and control pipe. The decoder owns the
//! loaded models, so decoding never delays stopping the recorder.

mod pcm;
mod pipes;

use super::{models, render, MAX_BYTES, MAX_SECONDS};
use pcm::Phrases;
use pipes::{Control, EventOutput, Recorder, Request};
use serde::Serialize;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::Duration;

const QUEUED_PHRASES: usize = 4;
const POLL_MS: i32 = 25;

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event<'a> {
    Prepared,
    Ready,
    Finishing,
    Phrase { sequence: u32, text: &'a str },
    Done,
    Error { reason: Failure },
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Failure {
    ModelMissing,
    ModelDamaged,
    MicrophoneUnavailable,
    CaptureFailed,
    RecognitionFailed,
}

impl Failure {
    fn message(self) -> &'static str {
        match self {
            Self::ModelMissing => "Языковой пакет TinyASR не найден.",
            Self::ModelDamaged => "Не удалось проверить языковой пакет TinyASR.",
            Self::MicrophoneUnavailable => "Микрофон PipeWire недоступен.",
            Self::CaptureFailed => "Захват PipeWire прерван.",
            Self::RecognitionFailed => "Распознавание речи прервано.",
        }
    }
}

enum DecoderEvent {
    Prepared,
    RecorderConfigured { raw_flag: bool },
    Phrase { sequence: u32, text: String },
    Done,
    Error(Failure),
}

struct DecoderEvents {
    events: SyncSender<DecoderEvent>,
    wake: io::PipeWriter,
}

impl DecoderEvents {
    fn send(&mut self, event: DecoderEvent) -> bool {
        // The channel carries the result. The pipe makes it visible to poll.
        self.events.send(event).is_ok() && self.wake.write_all(&[0]).is_ok()
    }
}

enum DecodeRequest {
    StartCapture,
    Phrase(Vec<f32>),
}

enum End {
    Finished,
    Cancelled,
}

pub(super) fn run(dir: Result<PathBuf, &str>, lang: &str) -> Result<(), String> {
    let mut output = EventOutput::new().map_err(Failure::message)?;
    match supervise(dir, lang, &mut output) {
        Ok(end) => {
            if matches!(end, End::Cancelled) {
                output.discard_unwritten();
            }
            output
                .finish(Event::Done)
                .map_err(|reason| reason.message().into())
        }
        Err(reason) => {
            output.discard_unwritten();
            let _ = output.finish(Event::Error { reason });
            Err(reason.message().into())
        }
    }
}

fn supervise(
    dir: Result<PathBuf, &str>,
    lang: &str,
    output: &mut EventOutput,
) -> Result<End, Failure> {
    if io::stdin().is_terminal() {
        return Err(Failure::CaptureFailed);
    }
    let mut control = Control::default();
    match control.wait(None, output, None, 0)?.request {
        Request::Cancel | Request::Start => return Ok(End::Cancelled),
        Request::Stop => return Ok(End::Finished),
        Request::None => (),
    }

    let dir = dir.map_err(|_| Failure::ModelMissing)?;
    let (send, input) = mpsc::sync_channel(QUEUED_PHRASES);
    let (result, receive) = mpsc::sync_channel(QUEUED_PHRASES);
    let (mut decoder, wake) = io::pipe().map_err(|_| Failure::RecognitionFailed)?;
    let lang = lang.to_owned();
    std::thread::Builder::new()
        .name("lay-voice-decode".into())
        .spawn(move || {
            let mut events = DecoderEvents {
                events: result,
                wake,
            };
            let end = match decode(dir, &lang, input, &mut events) {
                Ok(()) => DecoderEvent::Done,
                Err(reason) => DecoderEvent::Error(reason),
            };
            events.send(end);
        })
        .map_err(|_| Failure::RecognitionFailed)?;

    let mut capture: Option<Recorder> = None;
    let mut prepared = false;
    let mut send = Some(send);
    let mut phrases = Phrases::default();
    let mut final_phrase = None;
    let mut enqueued_phrase = false;
    loop {
        let wait_ms = match &capture {
            Some(source) => source.pcm.wait_ms(POLL_MS),
            // Removing a request from a full queue does not produce an event.
            None if final_phrase.is_some() => POLL_MS,
            None => -1,
        };
        let activity = control.wait(capture.as_ref(), output, Some(&mut decoder), wait_ms)?;
        match activity.request {
            Request::Cancel => return Ok(End::Cancelled),
            Request::Start => {
                if !std::mem::take(&mut prepared) {
                    return Ok(End::Cancelled);
                }
                send.as_ref()
                    .expect("prepared decoder")
                    .try_send(DecodeRequest::StartCapture)
                    .map_err(|_| Failure::RecognitionFailed)?;
            }
            Request::Stop | Request::None => (),
        }
        let at_limit = capture.as_ref().is_some_and(|source| source.pcm.at_limit());
        if activity.request == Request::Stop || at_limit {
            if let Some(source) = capture.take() {
                let tail = source.stop(
                    !at_limit,
                    || {
                        control
                            .wait(None, output, None, 0)
                            .map(|activity| activity.request)
                    },
                    |frame| {
                        capture_frame(
                            &mut phrases,
                            send.as_ref().expect("capture has a decoder"),
                            &mut enqueued_phrase,
                            frame,
                        )
                    },
                )?;
                let Some(tail) = tail else {
                    return Ok(End::Cancelled);
                };
                if at_limit {
                    output.publish(Event::Finishing)?;
                }
                phrases.extend_tail(&tail);
                final_phrase = phrases.finish();
                if final_phrase.is_none() {
                    if !enqueued_phrase {
                        return finish_silent_capture(&receive);
                    }
                    send.take();
                }
            } else if send.is_some() && final_phrase.is_none() {
                // Stop during model preparation. The recorder was never opened.
                return Ok(End::Finished);
            }
        } else if let Some(source) = &mut capture {
            if activity.audio && source.pcm.read_frame()? {
                if source.pcm.first_frame() {
                    output.publish(Event::Ready)?;
                }
                capture_frame(
                    &mut phrases,
                    send.as_ref().expect("capture has a decoder"),
                    &mut enqueued_phrase,
                    source.pcm.frame(),
                )?;
            }
            source.pcm.check_alive()?;
        }
        if let Some(phrase) = final_phrase.take() {
            let sender = send.as_ref().expect("final phrase has a decoder");
            match sender.try_send(DecodeRequest::Phrase(phrase)) {
                Ok(()) => {
                    send.take();
                }
                Err(mpsc::TrySendError::Full(DecodeRequest::Phrase(phrase))) => {
                    final_phrase = Some(phrase);
                }
                Err(_) => {
                    return Err(Failure::RecognitionFailed);
                }
            }
        }
        output.flush()?;

        match receive.try_recv() {
            Ok(DecoderEvent::Prepared) => {
                // Discard any start from before the package was verified.
                // The IME must revalidate its field and send start after prepared.
                let request = control.wait(None, output, None, 0)?.request;
                match control.at_prepared_boundary(request) {
                    Request::Cancel | Request::Start => return Ok(End::Cancelled),
                    Request::Stop => return Ok(End::Finished),
                    Request::None => {
                        prepared = true;
                        output.publish(Event::Prepared)?;
                    }
                }
            }
            Ok(DecoderEvent::RecorderConfigured { raw_flag }) => {
                match control.wait(None, output, None, 0)?.request {
                    Request::Cancel | Request::Start => return Ok(End::Cancelled),
                    Request::Stop => return Ok(End::Finished),
                    Request::None => capture = Some(Recorder::start(raw_flag)?),
                }
            }
            Ok(DecoderEvent::Phrase { sequence, text }) => {
                output.publish(Event::Phrase {
                    sequence,
                    text: &text,
                })?;
            }
            Ok(DecoderEvent::Done) => return Ok(End::Finished),
            Ok(DecoderEvent::Error(reason)) => return Err(reason),
            Err(TryRecvError::Disconnected) => return Err(Failure::RecognitionFailed),
            Err(TryRecvError::Empty) => (),
        }
    }
}

fn finish_silent_capture(receive: &Receiver<DecoderEvent>) -> Result<End, Failure> {
    // Nothing needs decoding, but a failure already reported still applies.
    match receive.try_recv() {
        Ok(DecoderEvent::Error(reason)) => Err(reason),
        Err(TryRecvError::Disconnected) => Err(Failure::RecognitionFailed),
        _ => Ok(End::Finished),
    }
}

fn capture_frame(
    phrases: &mut Phrases,
    sender: &SyncSender<DecodeRequest>,
    enqueued_phrase: &mut bool,
    frame: &[u8; pcm::FRAME_BYTES],
) -> Result<(), Failure> {
    if let Some(phrase) = phrases.push(frame) {
        sender
            .try_send(DecodeRequest::Phrase(phrase))
            .map_err(|_| Failure::RecognitionFailed)?;
        *enqueued_phrase = true;
    }
    Ok(())
}

fn decode(
    dir: PathBuf,
    lang: &str,
    input: Receiver<DecodeRequest>,
    events: &mut DecoderEvents,
) -> Result<(), Failure> {
    let pack = models::VerifiedPack::read(&dir).map_err(|error| match error {
        models::LoadError::Missing(_) => Failure::ModelMissing,
        _ => Failure::ModelDamaged,
    })?;
    if !events.send(DecoderEvent::Prepared)
        || !matches!(input.recv(), Ok(DecodeRequest::StartCapture))
    {
        return Ok(());
    }
    let raw_flag = Recorder::raw_flag()?;
    if !events.send(DecoderEvent::RecorderConfigured { raw_flag }) {
        return Ok(());
    }
    let models = pack.load().map_err(|_| Failure::ModelDamaged)?;
    let mut sequence = 0;
    for request in input {
        let DecodeRequest::Phrase(samples) = request else {
            return Err(Failure::RecognitionFailed);
        };
        let words = tinyasr::Transcription::new(&models, &samples, &[lang], tinyasr::DEFAULT_BEAM);
        let text = render(words.flatten());
        if text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        {
            return Err(Failure::RecognitionFailed);
        }
        if !text.trim().is_empty() {
            sequence += 1;
            if !events.send(DecoderEvent::Phrase { sequence, text }) {
                break;
            }
        }
    }
    Ok(())
}

const MAX_CAPTURE: Duration = Duration::from_secs(MAX_SECONDS);

#[cfg(test)]
mod tests;
