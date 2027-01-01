use super::pcm::{Phrases, FRAME_BYTES};
use super::pipes::{executable_by_all, poll, Activity, Control, PcmPipe, Request};
use super::progress::Progress;
use super::{
    capture_frame, finish_silent_capture, send_final_chunks, DecodeRequest, DecoderEvent,
    DecoderEvents, End, Event, Failure, MAX_BYTES,
};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::sync::mpsc;
use tinyasr::{Event as AsrEvent, Word};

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
    let mut before_pause = Vec::new();
    for chunk in (0..31).filter_map(|_| phrases.push(&silence)) {
        assert!(!chunk.end);
        before_pause.extend(chunk.samples);
    }
    let first = phrases.push(&silence).expect("closed after 640 ms");
    assert!(first.end);
    before_pause.extend(first.samples);
    assert_eq!(before_pause.len(), (12 + 3 + 32) * n);
    assert_eq!(before_pause[12 * n], 0.125);
    assert!(phrases.push(&silence).is_none());
    for _ in 0..3 {
        assert!(phrases.push(&second_voice).is_none());
    }
    // Stop can fall inside a PCM frame. An incomplete sample is discarded.
    phrases.extend_tail(&[0x00, 0xe0, 0x7f]);
    let second = phrases.finish().expect("final phrase on stop");
    assert!(second.end);
    assert_eq!(second.samples.len(), 4 * n + 1);
    assert_eq!(second.samples[n], -0.25);
    assert_eq!(second.samples.last(), Some(&-0.25));
    assert!(phrases.finish().is_none());
}

#[test]
fn continuous_pcm_reaches_the_decoder_in_order_before_stop() {
    let (send, receive) = mpsc::sync_channel(1);
    let mut phrases = Phrases::default();
    let mut enqueued = false;
    let samples_per_frame = FRAME_BYTES / 2;
    for level in [4096, -8192, 16384] {
        for _ in 0..15 {
            ok(capture_frame(
                &mut phrases,
                &send,
                &mut enqueued,
                &frame(level),
            ));
            assert!(matches!(receive.try_recv(), Err(mpsc::TryRecvError::Empty)));
        }
        ok(capture_frame(
            &mut phrases,
            &send,
            &mut enqueued,
            &frame(level),
        ));
        let Ok(DecodeRequest::Audio(chunk)) = receive.try_recv() else {
            panic!("continuous speech should reach the decoder at 320 ms");
        };
        assert!(!chunk.end);
        assert_eq!(
            chunk.samples,
            vec![f32::from(level) / 32768.0; 16 * samples_per_frame]
        );
    }
    assert!(enqueued);
    let end = phrases.finish().expect("flush even on a block boundary");
    assert!(end.end);
    assert!(end.samples.is_empty());
}

fn word(text: &str, start: f32, end: f32) -> Word {
    Word {
        text: text.into(),
        start,
        end,
        join: false,
    }
}

fn open(words: Vec<Word>) -> AsrEvent {
    AsrEvent::Partial {
        open: words,
        tail: vec![],
    }
}

fn observe_with_draft(
    progress: &mut Progress,
    events: Vec<AsrEvent>,
    partial: bool,
) -> (String, Option<String>) {
    let mut text = String::new();
    let draft = progress.observe(events, partial, &mut text);
    (text, draft)
}

fn observe(progress: &mut Progress, events: Vec<AsrEvent>, partial: bool) -> String {
    observe_with_draft(progress, events, partial).0
}

fn insert_aligned_prefix(progress: &mut Progress, mut prefix: Vec<Word>, pending: Word) -> String {
    let written = prefix.len();
    let end = pending.end;
    prefix.push(pending);
    prefix.push(word("later", end, end + 0.4));
    progress.insert_prefix_for_alignment(prefix, written)
}

#[test]
fn draft_is_visible_while_two_hypotheses_still_cannot_insert_a_word() {
    let mut progress = Progress::default();
    let tail_only = AsrEvent::Partial {
        open: vec![],
        tail: vec![word("Радуга...", 0.0, 0.4)],
    };
    assert_eq!(
        observe_with_draft(&mut progress, vec![tail_only], true),
        (String::new(), Some("Радуга".into()))
    );

    let first = word("Радуга,", 0.0, 0.4);
    let mut provisional = vec![
        first.clone(),
        word("атмосферная", 0.4, 0.8),
        word("оптическая", 0.8, 1.2),
    ];
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(provisional.clone())], true),
        (String::new(), Some("Радуга, атмосферная оптическая".into()))
    );
    provisional.push(word("явление", 1.2, 1.6));
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(provisional)], true),
        (
            String::new(),
            Some("Радуга, атмосферная оптическая явление".into())
        )
    );

    let revised = vec![
        first,
        word("атмосферное", 0.4, 0.8),
        word("оптическое", 0.8, 1.2),
        word("явление", 1.2, 1.6),
    ];
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(revised.clone())], true),
        (
            String::new(),
            Some("Радуга, атмосферное оптическое явление".into())
        )
    );
    let mut grown = revised.clone();
    grown.push(word("дальше", 1.6, 2.0));
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(grown.clone())], true),
        (
            "Радуга,".into(),
            Some(" атмосферное оптическое явление дальше".into())
        )
    );
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(grown)], true),
        (String::new(), None)
    );
    assert_eq!(
        observe_with_draft(&mut progress, vec![AsrEvent::Commit(revised)], true),
        (
            " атмосферное оптическое явление".into(),
            Some(String::new())
        )
    );
}

#[test]
fn same_length_revisions_do_not_confirm_a_phrase_without_context_growth() {
    let mut progress = Progress::default();
    let first = word("Радуга,", 0.0, 0.4);
    for revised in ["яркая", "видимая", "знакомая"] {
        let words = vec![first.clone(), word(revised, 0.4, 0.8)];
        let draft = format!("Радуга, {revised}");
        assert_eq!(
            observe_with_draft(&mut progress, vec![open(words)], true),
            (String::new(), Some(draft))
        );
    }
    let mut words = vec![first, word("знакомая", 0.4, 0.8), word("многим", 0.8, 1.2)];
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words.push(word("с", 1.2, 1.6));
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(words)], true),
        ("Радуга,".into(), Some(" знакомая многим с".into()),)
    );
}

#[test]
fn a_same_length_revision_can_discard_confirmation_from_earlier_growth() {
    let mut progress = Progress::default();
    let mut words = vec![word("Вначале,", 0.0, 0.4), word("было", 0.4, 0.8)];
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words.push(word("видно", 0.8, 1.2));
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words[0].text = "Позже,".into();
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words.push(word("свет", 1.2, 1.6));
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words.push(word("вдоль", 1.6, 2.0));
    assert_eq!(observe(&mut progress, vec![open(words)], true), "Позже,");
}

#[test]
fn returning_to_an_old_context_leaves_the_phrase_in_draft_until_new_growth() {
    let words = vec![
        word("First.", 0.0, 0.4),
        word("second", 0.4, 0.8),
        word("third", 0.8, 1.2),
        word("fourth", 1.2, 1.6),
    ];
    for stop_after_restore in [true, false] {
        let mut progress = Progress::default();
        for (end, draft) in [
            (2, "First. second"),
            (3, "First. second third"),
            (2, "First. second"),
            (3, "First. second third"),
        ] {
            let update = open(words[..end].to_vec());
            assert_eq!(
                observe_with_draft(&mut progress, vec![update], true),
                (String::new(), Some(draft.into()))
            );
        }
        if stop_after_restore {
            let mut final_words = words[..3].to_vec();
            final_words[0].text = "First?".into();
            assert_eq!(
                observe(&mut progress, vec![AsrEvent::Commit(final_words)], false),
                "First? second third"
            );
        } else {
            assert_eq!(
                observe_with_draft(&mut progress, vec![open(words.clone())], true),
                ("First.".into(), Some(" second third fourth".into()))
            );
        }
    }
}

#[test]
fn draft_is_bounded_and_finalization_cannot_start_a_new_draft() {
    let mut progress = Progress::default();
    let joined = Word {
        join: true,
        ..word(&format!("\n\u{2028}{}...", "я".repeat(300)), 0.4, 0.8)
    };
    let asr = AsrEvent::Partial {
        open: vec![word("Начало", 0.0, 0.4)],
        tail: vec![joined],
    };
    let (phrase, draft) = observe_with_draft(&mut progress, vec![asr], true);
    assert!(phrase.is_empty());
    let draft = draft.expect("draft before finalization");
    assert_eq!(draft, format!("Начало{}", "я".repeat(250)));
    let late = open(vec![word("Later", 0.8, 1.2)]);
    assert_eq!(
        observe_with_draft(&mut progress, vec![late], false),
        (String::new(), None)
    );
    assert_eq!(progress.next_phrase(), Some(String::new()));
    assert_eq!(progress.next_phrase(), None);
}

#[test]
fn three_matching_observations_keep_the_open_phrase_editable() {
    let mut progress = Progress::default();
    let first = word("Радуга,", 0.0, 0.4);
    let mut words = vec![
        first.clone(),
        word("атмосферная", 0.4, 0.8),
        word("оптическая", 0.8, 1.2),
        word("и", 1.2, 1.6),
    ];
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    // Greedy updates can change the Draft but do not count as another full hypothesis.
    for candidate in ["редкое", "погодная"] {
        let tail_only = AsrEvent::Partial {
            open: words.clone(),
            tail: vec![word(candidate, 1.6, 2.0)],
        };
        assert_eq!(observe(&mut progress, vec![tail_only], true), "");
    }
    words.push(word("погодная", 1.6, 2.0));
    assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    words.push(word("картина", 2.0, 2.4));
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(words)], true),
        (
            "Радуга,".into(),
            Some(" атмосферная оптическая и погодная картина".into()),
        )
    );

    let corrected = vec![
        first,
        word("атмосферное", 0.4, 0.8),
        word("оптическое", 0.8, 1.2),
        word("и", 1.2, 1.6),
        word("метеорологическое", 1.6, 2.0),
        word("явление.", 2.0, 2.4),
    ];
    assert_eq!(
        observe_with_draft(&mut progress, vec![open(corrected.clone())], true),
        (
            String::new(),
            Some(" атмосферное оптическое и метеорологическое явление.".into()),
        )
    );
    assert_eq!(
        observe(&mut progress, vec![AsrEvent::Commit(corrected)], false),
        " атмосферное оптическое и метеорологическое явление."
    );
}

#[test]
fn punctuation_alone_does_not_close_the_open_phrase() {
    let mut progress = Progress::default();
    let mut words = vec![word("Готово.", 0.0, 0.4)];
    for (index, punctuation) in ["»", ")", "”"].into_iter().enumerate() {
        let start = 0.4 + index as f32 * 0.04;
        words.push(Word {
            join: true,
            ..word(punctuation, start, start + 0.04)
        });
        assert_eq!(observe(&mut progress, vec![open(words.clone())], true), "");
    }
    words.push(word("Дальше", 0.52, 0.8));
    assert_eq!(observe(&mut progress, vec![open(words)], true), "Готово.");
}

#[test]
fn long_unpunctuated_dictation_advances_only_after_the_draft_fills() {
    let words: Vec<_> = (0..42)
        .map(|index| {
            let start = index as f32 * 0.4;
            word(&format!("длинноеслово{index}"), start, start + 0.4)
        })
        .collect();
    let mut short = Progress::default();
    for end in [8, 9, 10] {
        assert_eq!(
            observe(&mut short, vec![open(words[..end].to_vec())], true),
            ""
        );
    }

    let mut progress = Progress::default();
    for end in [19, 20] {
        assert_eq!(
            observe(&mut progress, vec![open(words[..end].to_vec())], true),
            ""
        );
    }
    let (mut transcript, draft) =
        observe_with_draft(&mut progress, vec![open(words[..21].to_vec())], true);
    assert!(!transcript.is_empty());
    let draft = draft.expect("right context remains editable");
    assert!((128..=256).contains(&draft.chars().count()));
    assert_eq!(
        format!("{transcript}{draft}"),
        words[..21]
            .iter()
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    for end in 22..=words.len() {
        transcript.push_str(&observe(
            &mut progress,
            vec![open(words[..end].to_vec())],
            true,
        ));
    }
    let expected = words
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    transcript.push_str(&observe(
        &mut progress,
        vec![AsrEvent::Commit(words)],
        false,
    ));
    assert_eq!(transcript, expected);
}

#[test]
fn a_revised_native_commit_preserves_a_genuine_repetition() {
    let mut progress = Progress::default();
    let a = word("Читаю", 0.0, 0.36);
    let b = word("дальше", 0.36, 0.72);
    assert_eq!(
        insert_aligned_prefix(&mut progress, vec![a, b], word("вслух", 0.72, 1.08)),
        "Читаю дальше"
    );

    // The full pass revises the first word and retains the second. A spoken
    // repetition after them belongs to a different span and must still appear.
    let revised = word("Иду", 0.0, 0.4);
    let b = word("дальше", 0.4, 0.72);
    let repeat = word("дальше.", 0.72, 1.24);
    assert_eq!(
        observe(
            &mut progress,
            vec![AsrEvent::Commit(vec![revised, b, repeat])],
            false
        ),
        " дальше."
    );
}

#[test]
fn finalized_punctuation_and_joining_are_appended_without_a_space() {
    let mut progress = Progress::default();
    let a = word("Hello", 0.0, 0.4);
    let b = word("today", 0.4, 0.76);
    assert_eq!(insert_aligned_prefix(&mut progress, vec![a], b), "Hello");
    let quote = Word {
        join: true,
        ..word("»", 0.4, 0.44)
    };
    assert_eq!(
        observe(
            &mut progress,
            vec![AsrEvent::Commit(vec![word("Hello!", 0.0, 0.4), quote])],
            false
        ),
        "!»"
    );
    let _ = progress.next_phrase();
    assert_eq!(
        observe(
            &mut progress,
            vec![AsrEvent::Commit(vec![word("Again.", 0.0, 0.4)])],
            false
        ),
        " Again."
    );
}

#[test]
fn a_commit_in_the_same_batch_supersedes_its_partial() {
    let mut progress = Progress::default();
    let a = word("Old,", 0.0, 0.4);
    assert_eq!(
        observe(&mut progress, vec![open(vec![a.clone()])], true),
        ""
    );
    let b = word("guess", 0.4, 0.8);
    assert_eq!(
        observe(&mut progress, vec![open(vec![a.clone(), b.clone()])], true),
        ""
    );
    let batch = vec![
        open(vec![a, b, word("now", 0.8, 1.2)]),
        AsrEvent::Commit(vec![word("Revised.", 0.0, 0.8)]),
    ];
    assert_eq!(observe(&mut progress, batch, true), "Revised.");
}

#[test]
fn shifted_times_cannot_replay_an_unchanged_open_prefix() {
    let mut progress = Progress::default();
    let a = word("Repeat", 0.0, 0.4);
    assert_eq!(
        insert_aligned_prefix(&mut progress, vec![a], word("now", 0.4, 0.8)),
        "Repeat"
    );
    let revised = AsrEvent::Commit(vec![
        word("Repeat!", 0.4, 0.8),
        word("the answer.", 0.8, 1.2),
    ]);
    assert_eq!(
        observe(&mut progress, vec![revised], false),
        "! the answer."
    );
}

#[test]
fn successive_native_commits_follow_the_finalized_boundary() {
    for (finalized, cut) in [("First.", 0.4), ("Revised.", 0.4), ("Revised.", 0.2)] {
        let mut progress = Progress::default();
        let a = word("First", 0.0, 0.45);
        assert_eq!(
            insert_aligned_prefix(&mut progress, vec![a], word("second", 0.45, 0.9)),
            "First"
        );
        let commits = vec![
            AsrEvent::Commit(vec![word(finalized, 0.0, cut)]),
            AsrEvent::Commit(vec![word("Second.", cut, 0.9)]),
        ];
        assert_eq!(observe(&mut progress, commits, false), ". Second.");
    }
}

#[test]
fn a_deferred_commit_requires_the_next_word_to_reappear_in_native_output() {
    for (first_commit, continuation, expected) in [
        (
            word("Revised.", 0.0, 0.2),
            vec![word("fragment", 0.2, 0.32), word("Second.", 0.32, 0.88)],
            ". Second.",
        ),
        (
            word("Together", 0.0, 0.88),
            vec![word("Different.", 0.88, 1.24)],
            " Different.",
        ),
    ] {
        let mut progress = Progress::default();
        let a = word("First", 0.0, 0.44);
        assert_eq!(
            insert_aligned_prefix(&mut progress, vec![a], word("second", 0.44, 0.88)),
            "First"
        );
        assert_eq!(
            observe(
                &mut progress,
                vec![AsrEvent::Commit(vec![first_commit])],
                true
            ),
            ""
        );
        let commits = continuation
            .into_iter()
            .map(|word| AsrEvent::Commit(vec![word]))
            .collect();
        assert_eq!(observe(&mut progress, commits, false), expected);
    }
}

#[test]
fn drafts_cannot_advance_past_the_unresolved_first_word_after_a_commit() {
    let mut progress = Progress::default();
    let a = word("First", 0.0, 0.44);
    assert_eq!(
        insert_aligned_prefix(&mut progress, vec![a], word("second", 0.44, 0.88)),
        "First"
    );
    let shortened = AsrEvent::Commit(vec![word("Revised.", 0.0, 0.20)]);
    assert_eq!(observe(&mut progress, vec![shortened], true), "");

    let b = word("Second", 0.20, 0.88);
    let tail_only = AsrEvent::Partial {
        open: vec![],
        tail: vec![b.clone()],
    };
    assert_eq!(
        observe_with_draft(&mut progress, vec![tail_only], true),
        (String::new(), Some(" Second".into()))
    );
    let mut words = vec![b];
    for (next, draft) in [
        (word("third", 0.88, 1.2), " Second third"),
        (word("fourth", 1.2, 1.6), " Second third fourth"),
        (word("fifth", 1.6, 2.0), " Second third fourth fifth"),
    ] {
        words.push(next);
        assert_eq!(
            observe_with_draft(&mut progress, vec![open(words.clone())], true),
            (String::new(), Some(draft.into()))
        );
    }
    words.last_mut().unwrap().text.push('.');
    assert_eq!(
        observe_with_draft(&mut progress, vec![AsrEvent::Commit(words)], true),
        (". Second third fourth fifth.".into(), Some(String::new()))
    );
    let next = AsrEvent::Commit(vec![word("Again.", 2.0, 2.4)]);
    assert_eq!(observe(&mut progress, vec![next], false), " Again.");
}

#[test]
fn a_shorter_native_commit_keeps_words_already_inserted_for_the_next_region() {
    let mut progress = Progress::default();
    let prefix = vec![word("Read", 0.0, 0.4), word("on", 0.4, 0.8)];
    assert_eq!(
        insert_aligned_prefix(&mut progress, prefix, word("more", 0.8, 1.2)),
        "Read on"
    );

    let first = AsrEvent::Commit(vec![word("Look.", 0.0, 0.36)]);
    assert_eq!(observe(&mut progress, vec![first], true), "");
    let commits = vec![
        AsrEvent::Commit(vec![word("On!", 0.84, 1.2)]),
        AsrEvent::Commit(vec![word("More.", 1.2, 1.6)]),
    ];
    assert_eq!(observe(&mut progress, commits, false), "! More.");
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
        serde_json::to_value(Event::Draft {
            text: " продолжение"
        })
        .unwrap(),
        serde_json::json!({"event": "draft", "text": " продолжение"}),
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
            send.try_send(DecodeRequest::Audio(phrase))
                .expect("final phrase request");
        }
        if already_read + queued == 3 {
            let Ok(DecodeRequest::Audio(chunk)) = receive.try_recv() else {
                panic!("lost voiced frames")
            };
            assert!(chunk.end);
            assert_eq!(
                chunk.samples,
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
    assert!(phrase.end);
    assert_eq!(phrase.samples.len(), 4 * (FRAME_BYTES / 2));
    assert!(phrase.samples[FRAME_BYTES / 2..]
        .iter()
        .all(|sample| *sample == 0.125));
}

#[test]
fn stop_keeps_pause_and_tail_order_and_excludes_pcm_written_after_the_snapshot() {
    let (mut pipe, mut audio, mut phrases) = ready_pcm();
    for _ in 0..3 {
        push_written_frame(&mut pipe, &mut audio, &mut phrases, 4096);
    }
    let mut heard = Vec::new();
    for _ in 0..31 {
        audio.write_all(&frame(0)).unwrap();
        assert!(ok(pipe.read_frame()));
        if let Some(chunk) = phrases.push(pipe.frame()) {
            assert!(!chunk.end);
            heard.extend(chunk.samples);
        }
    }
    audio.write_all(&frame(0)).unwrap();
    audio.write_all(&frame(-8192).repeat(3)).unwrap();
    audio.write_all(&[0x00, 0xe0, 0x7f]).unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    let mut pending = VecDeque::new();
    let tail = ok(pipe.stop(
        true,
        || audio.write_all(&frame(8192)).unwrap(),
        || Ok(Request::None),
        |frame| {
            pending.extend(phrases.push(frame));
            Ok(())
        },
    ))
    .unwrap();
    assert_eq!(tail, [0x00, 0xe0, 0x7f]);
    phrases.extend_tail(&tail);
    pending.extend(phrases.finish());
    assert!(!ok(send_final_chunks(&mut pending, &send)));
    let Ok(DecodeRequest::Audio(first)) = receive.try_recv() else {
        panic!("pause closed the first phrase")
    };
    assert!(first.end);
    heard.extend(first.samples);
    let n = FRAME_BYTES / 2;
    assert_eq!(
        heard,
        [vec![0.0; n], vec![0.125; 3 * n], vec![0.0; 32 * n]].concat()
    );
    assert!(ok(send_final_chunks(&mut pending, &send)));
    let Ok(DecodeRequest::Audio(second)) = receive.try_recv() else {
        panic!("stop closed the second phrase")
    };
    assert!(second.end);
    assert_eq!(second.samples, vec![-0.25; 3 * n + 1]);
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
