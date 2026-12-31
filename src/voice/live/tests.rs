use super::pcm::{Phrases, FRAME_BYTES};
use super::pipes::{executable_by_all, poll, Activity, Control, PcmPipe, Request};
use super::{
    capture_frame, finish_silent_capture, DecodeRequest, DecoderEvent, DecoderEvents, End, Event,
    Failure, MAX_BYTES,
};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::sync::mpsc;

fn frame(value: i16) -> [u8; FRAME_BYTES] {
    let mut frame = [0; FRAME_BYTES];
    for pair in frame.chunks_exact_mut(2) {
        pair.copy_from_slice(&value.to_le_bytes());
    }
    frame
}

#[test]
fn stop_can_arrive_in_multiple_reads_and_cancel_takes_precedence() {
    let mut control = Control::default();
    assert_eq!(control.consume(b"sto"), Request::None);
    assert_eq!(control.consume(b"p\n"), Request::Stop);
    assert_eq!(control.consume(b"cancel\n"), Request::Cancel);
    let mut control = Control::default();
    assert_eq!(control.consume(b"stop\ncancel\n"), Request::Cancel);
}

#[test]
fn a_start_is_explicit_and_never_takes_precedence_over_a_stop() {
    let mut before_prepared = Control::default();
    assert_eq!(before_prepared.consume(b"sta"), Request::None);
    assert_eq!(
        before_prepared.at_prepared_boundary(Request::None),
        Request::Cancel
    );

    let mut control = Control::default();
    assert_eq!(control.at_prepared_boundary(Request::None), Request::None);
    assert_eq!(control.consume(b"sta"), Request::None);
    assert_eq!(control.consume(b"rt\n"), Request::Start);
    assert_eq!(control.consume(b"start\nstop\n"), Request::Stop);
    assert_eq!(control.consume(b"start\nstart\n"), Request::Cancel);
}

#[test]
fn optional_stdbuf_requires_execute_permission_for_every_class() {
    for mode in [0o700, 0o750, 0o754] {
        assert!(!executable_by_all(mode));
    }
    assert!(executable_by_all(0o100755));
}

#[test]
fn a_pause_yields_one_phrase_and_keeps_the_next_onset() {
    let mut phrases = Phrases::default();
    let silence = frame(0);
    let first_voice = frame(4096);
    let second_voice = frame(-8192);
    let n = FRAME_BYTES / 2;

    for _ in 0..20 {
        assert!(phrases.push(&silence).is_none());
    }
    for _ in 0..3 {
        assert!(phrases.push(&first_voice).is_none());
    }
    for _ in 0..31 {
        assert!(phrases.push(&silence).is_none());
    }
    let first = phrases.push(&silence).expect("closed after 640 ms");
    assert_eq!(first.len(), (12 + 3 + 32) * n);
    assert_eq!(first[12 * n], 0.125);
    assert!(phrases.push(&silence).is_none());
    for _ in 0..3 {
        assert!(phrases.push(&second_voice).is_none());
    }
    // Stop can fall inside a PCM frame. An incomplete sample is discarded.
    phrases.extend_tail(&[0x00, 0xe0, 0x7f]);
    let second = phrases.finish().expect("final phrase on stop");
    assert_eq!(second.len(), 4 * n + 1);
    assert_eq!(second[n], -0.25);
    assert_eq!(second.last(), Some(&-0.25));
    assert!(phrases.finish().is_none());
}

#[test]
fn an_isolated_click_and_silence_do_not_submit_a_phrase() {
    let mut phrases = Phrases::default();
    let silence = frame(0);
    assert!(phrases.push(&frame(2048)).is_none());
    for _ in 0..40 {
        assert!(phrases.push(&silence).is_none());
    }
    assert!(phrases.finish().is_none());
}

#[test]
fn decoder_results_wake_the_supervisor() {
    let (mut reader, writer) = io::pipe().unwrap();
    let (send, receive) = mpsc::sync_channel(2);
    let mut decoder = DecoderEvents {
        events: send,
        wake: writer,
    };
    assert!(decoder.send(DecoderEvent::Prepared));
    assert!(decoder.send(DecoderEvent::RecorderConfigured { raw_flag: true }));
    let mut signal = libc::pollfd {
        fd: reader.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    for _ in 0..2 {
        poll(std::slice::from_mut(&mut signal), 0).unwrap();
        assert_ne!(signal.revents & libc::POLLIN, 0);
        reader.read_exact(&mut [0]).unwrap();
    }
    assert!(matches!(receive.try_recv(), Ok(DecoderEvent::Prepared)));
    assert!(matches!(
        receive.try_recv(),
        Ok(DecoderEvent::RecorderConfigured { raw_flag: true })
    ));
    poll(std::slice::from_mut(&mut signal), 0).unwrap();
    assert_eq!(signal.revents & libc::POLLIN, 0);
}

#[test]
fn silent_stop_accepts_a_busy_decoder_and_preserves_a_reported_failure() {
    let (send, receive) = mpsc::sync_channel(1);
    assert!(matches!(finish_silent_capture(&receive), Ok(End::Finished)));
    assert!(send
        .try_send(DecoderEvent::Error(Failure::ModelDamaged))
        .is_ok());
    assert!(matches!(
        finish_silent_capture(&receive),
        Err(Failure::ModelDamaged)
    ));
}

#[test]
fn event_protocol_has_tag_sequence_and_literal_text() {
    assert_eq!(
        serde_json::to_value(Event::Prepared).unwrap(),
        serde_json::json!({"event": "prepared"})
    );
    assert_eq!(
        serde_json::to_value(Event::Ready).unwrap(),
        serde_json::json!({"event": "ready"})
    );
    assert_eq!(
        serde_json::to_value(Event::Phrase {
            sequence: 2,
            text: "«Привіт!»"
        })
        .unwrap(),
        serde_json::json!({"event": "phrase", "sequence": 2, "text": "«Привіт!»"}),
    );
    assert_eq!(
        serde_json::to_value(Event::Done).unwrap(),
        serde_json::json!({"event": "done"})
    );
    assert_eq!(
        serde_json::to_value(Event::Finishing).unwrap(),
        serde_json::json!({"event": "finishing"})
    );
    assert_eq!(
        serde_json::to_value(Event::Error {
            reason: Failure::ModelDamaged
        })
        .unwrap(),
        serde_json::json!({"event": "error", "reason": "model-damaged"})
    );
}

fn ok<T>(result: Result<T, Failure>) -> T {
    result.unwrap_or_else(|failure| panic!("{}", failure.message()))
}

fn pipe_activity(
    control: &mut Control,
    input: &io::PipeReader,
    audio: Option<&PcmPipe>,
) -> Activity {
    let fd = |fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    ok(control.wait_descriptors(
        [
            fd(input.as_raw_fd()),
            fd(audio.map_or(-1, PcmPipe::fd)),
            fd(-1),
            fd(-1),
        ],
        None,
        0,
    ))
}

fn ready_pcm() -> (PcmPipe, io::PipeWriter, Phrases) {
    let (reader, mut writer) = io::pipe().unwrap();
    let mut pipe = PcmPipe::new(reader.into());
    writer.write_all(&frame(0)).unwrap();
    assert!(ok(pipe.read_frame()));
    assert!(pipe.first_frame());
    let mut phrases = Phrases::default();
    assert!(phrases.push(pipe.frame()).is_none());
    (pipe, writer, phrases)
}

fn push_written_frame(
    pipe: &mut PcmPipe,
    writer: &mut io::PipeWriter,
    phrases: &mut Phrases,
    value: i16,
) {
    writer.write_all(&frame(value)).unwrap();
    assert!(ok(pipe.read_frame()));
    assert!(phrases.push(pipe.frame()).is_none());
}

#[test]
fn simultaneous_stop_and_pcm_matches_audio_read_before_stop() {
    let samples_per_frame = FRAME_BYTES / 2;
    for (already_read, queued) in [(0, 3), (2, 1), (3, 0), (0, 2)] {
        let (mut pipe, mut audio, mut phrases) = ready_pcm();
        let (input, mut commands) = io::pipe().unwrap();
        let mut control = Control::default();
        for _ in 0..already_read {
            push_written_frame(&mut pipe, &mut audio, &mut phrases, 4096);
        }
        // Both writes finish before the poll. The writer stays open until after Stop.
        audio.write_all(&frame(4096).repeat(queued)).unwrap();
        commands.write_all(b"stop\n").unwrap();
        let activity = pipe_activity(&mut control, &input, Some(&pipe));
        assert_eq!(activity.request, Request::Stop);
        assert_eq!(activity.audio, queued != 0);
        let (send, receive) = mpsc::sync_channel(1);
        let mut enqueued = false;
        let tail = ok(pipe.stop(
            !pipe.at_limit(),
            || (),
            || Ok(pipe_activity(&mut control, &input, None).request),
            |frame| capture_frame(&mut phrases, &send, &mut enqueued, frame),
        ))
        .expect("Stop is not Cancel");
        assert!(tail.is_empty());
        assert!(!enqueued);
        assert!(matches!(receive.try_recv(), Err(mpsc::TryRecvError::Empty)));
        phrases.extend_tail(&tail);
        if let Some(phrase) = phrases.finish() {
            send.try_send(DecodeRequest::Phrase(phrase))
                .ok()
                .expect("final phrase request");
        }
        if already_read + queued == 3 {
            let Ok(DecodeRequest::Phrase(samples)) = receive.try_recv() else {
                panic!("lost voiced frames")
            };
            assert_eq!(
                samples,
                [
                    vec![0.0; samples_per_frame],
                    vec![0.125; 3 * samples_per_frame]
                ]
                .concat()
            );
        } else {
            assert!(matches!(receive.try_recv(), Err(mpsc::TryRecvError::Empty)));
        }
    }
}

#[test]
fn stop_completes_an_in_progress_sample_even_when_the_audio_writer_has_exited() {
    let (mut pipe, mut audio, mut phrases) = ready_pcm();
    for _ in 0..2 {
        push_written_frame(&mut pipe, &mut audio, &mut phrases, 4096);
    }
    let third = frame(4096);
    let split = FRAME_BYTES / 2 + 1;
    audio.write_all(&third[..split]).unwrap();
    assert!(!ok(pipe.read_frame()));
    audio.write_all(&third[split..]).unwrap();
    drop(audio);
    let (input, mut commands) = io::pipe().unwrap();
    commands.write_all(b"stop\n").unwrap();
    let mut control = Control::default();
    let activity = pipe_activity(&mut control, &input, Some(&pipe));
    assert_eq!(activity.request, Request::Stop);
    assert!(activity.audio);
    let tail = ok(pipe.stop(
        true,
        || (),
        || Ok(pipe_activity(&mut control, &input, None).request),
        |frame| {
            assert!(phrases.push(frame).is_none());
            Ok(())
        },
    ))
    .unwrap();
    assert!(tail.is_empty());
    let phrase = phrases.finish().expect("third voiced frame before EOF");
    assert_eq!(phrase.len(), 4 * (FRAME_BYTES / 2));
    assert!(phrase[FRAME_BYTES / 2..]
        .iter()
        .all(|sample| *sample == 0.125));
}

#[test]
fn stop_keeps_pause_and_tail_order_and_excludes_pcm_written_after_the_snapshot() {
    let (mut pipe, mut audio, mut phrases) = ready_pcm();
    for _ in 0..3 {
        push_written_frame(&mut pipe, &mut audio, &mut phrases, 4096);
    }
    for _ in 0..31 {
        push_written_frame(&mut pipe, &mut audio, &mut phrases, 0);
    }
    audio.write_all(&frame(0)).unwrap();
    audio.write_all(&frame(-8192).repeat(3)).unwrap();
    audio.write_all(&[0x00, 0xe0, 0x7f]).unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    let mut enqueued = false;
    let tail = ok(pipe.stop(
        true,
        || audio.write_all(&frame(8192)).unwrap(),
        || Ok(Request::None),
        |frame| capture_frame(&mut phrases, &send, &mut enqueued, frame),
    ))
    .unwrap();
    assert_eq!(tail, [0x00, 0xe0, 0x7f]);
    assert!(enqueued);
    let Ok(DecodeRequest::Phrase(first)) = receive.try_recv() else {
        panic!("pause closed the first phrase")
    };
    let n = FRAME_BYTES / 2;
    assert_eq!(
        first,
        [vec![0.0; n], vec![0.125; 3 * n], vec![0.0; 32 * n]].concat()
    );
    phrases.extend_tail(&tail);
    assert_eq!(phrases.finish().unwrap(), vec![-0.25; 3 * n + 1]);
}

#[test]
fn stop_keeps_the_existing_ready_and_byte_boundaries() {
    let (reader, mut audio) = io::pipe().unwrap();
    let mut pipe = PcmPipe::new(reader.into());
    audio.write_all(&frame(4096)).unwrap();
    assert!(ok(pipe.stop(
        true,
        || (),
        || panic!("no drain before Ready"),
        |_| panic!("no frame before Ready")
    ))
    .unwrap()
    .is_empty());
    assert!(ok(pipe.read_frame()));
    let mut phrases = Phrases::default();
    // Leave one complete frame's worth of room under the existing capture cap.
    for _ in 1..MAX_BYTES / FRAME_BYTES - 1 {
        push_written_frame(&mut pipe, &mut audio, &mut phrases, 0);
    }
    audio.write_all(&frame(4096).repeat(2)).unwrap();
    assert!(ok(pipe.stop(
        false,
        || (),
        || panic!("automatic cutoff must not drain"),
        |_| panic!("automatic cutoff must not drain")
    ))
    .unwrap()
    .is_empty());
    let mut frames = 0;
    let tail = ok(pipe.stop(
        true,
        || (),
        || Ok(Request::None),
        |_| {
            frames += 1;
            Ok(())
        },
    ))
    .unwrap();
    assert!(tail.is_empty());
    assert_eq!(frames, 1);
    assert!(pipe.at_limit());
}

#[test]
fn cancel_dominates_a_shared_poll_and_interrupts_a_stop_drain() {
    let (mut pipe, mut audio, _) = ready_pcm();
    let (input, mut commands) = io::pipe().unwrap();
    let mut control = Control::default();
    audio.write_all(&frame(4096).repeat(3)).unwrap();
    commands.write_all(b"stop\ncancel\n").unwrap();
    let activity = pipe_activity(&mut control, &input, Some(&pipe));
    assert_eq!(activity.request, Request::Cancel);
    assert!(activity.audio);

    let mut polls = 0;
    let mut frames = 0;
    let tail = ok(pipe.stop(
        true,
        || (),
        || {
            polls += 1;
            if polls == 2 {
                commands.write_all(b"cancel\n").unwrap();
            }
            Ok(pipe_activity(&mut control, &input, None).request)
        },
        |_| {
            frames += 1;
            Ok(())
        },
    ));
    assert!(tail.is_none());
    assert_eq!(frames, 1);
}
