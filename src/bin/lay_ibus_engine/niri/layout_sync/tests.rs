use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;

use async_io::block_on;
use niri_ipc::{Request, Response};

use super::super::{LayoutStackProbe, LAYOUT_STACK_PROBE};
use super::{read_reply, Channel, MAX_REPLY_FRAME_BYTES};

#[test]
fn exchanges_one_json_line_at_a_time_on_one_socket() {
    let (client, mut server) = UnixStream::pair().unwrap();
    let replies = concat!(
        "{\"Ok\":{\"KeyboardLayouts\":{\"names\":[\"Russian\"],\"current_idx\":0}}}\n",
        "{\"Ok\":{\"Version\":\"fixture\"}}\n",
    );
    server.write_all(replies.as_bytes()).unwrap();
    server.shutdown(Shutdown::Write).unwrap();
    LAYOUT_STACK_PROBE.with(|probe| {
        *probe.borrow_mut() = Some(LayoutStackProbe {
            niri_socket: Some(client),
            ..Default::default()
        });
    });

    block_on(async {
        let mut channel = Channel::open().await.unwrap();
        assert!(matches!(
            channel.exchange(Request::KeyboardLayouts).await.unwrap(),
            Response::KeyboardLayouts(layouts) if layouts.names == ["Russian"]
        ));
        assert!(matches!(
            channel.exchange(Request::Version).await.unwrap(),
            Response::Version(version) if version == "fixture"
        ));
        assert!(Channel::open().await.is_err());
    });
    LAYOUT_STACK_PROBE.with(|probe| *probe.borrow_mut() = None);

    let mut requests = Vec::new();
    server.read_to_end(&mut requests).unwrap();
    assert_eq!(requests, b"\"KeyboardLayouts\"\n\"Version\"\n");
}

#[test]
fn rejects_eof_invalid_json_and_error_replies() {
    for (frame, expected) in [
        (&b""[..], "Niri IPC reply ended before newline"),
        (
            &b"{\"Ok\":\"Handled\"}"[..],
            "Niri IPC reply ended before newline",
        ),
        (&b"{\n"[..], "Niri IPC invalid reply JSON"),
        (
            &b"{\"Err\":\"fixture\"}\n"[..],
            "Niri IPC returned an error",
        ),
    ] {
        assert_eq!(block_on(read_reply(frame)).unwrap_err(), expected);
    }
}

#[test]
fn bounds_the_complete_reply_frame_including_its_newline() {
    let mut frame = b"{\"Ok\":\"Handled\"}".to_vec();
    frame.resize(MAX_REPLY_FRAME_BYTES - 1, b' ');
    frame.push(b'\n');
    assert!(matches!(
        block_on(read_reply(frame.as_slice())).unwrap(),
        Response::Handled
    ));

    frame[MAX_REPLY_FRAME_BYTES - 1] = b' ';
    frame.push(b'\n');
    assert_eq!(
        block_on(read_reply(frame.as_slice())).unwrap_err(),
        "Niri IPC reply exceeds 32 KiB"
    );
}

fn attempted(replies: &[&str], live_steps: usize, after_engine: bool) -> (String, usize, bool) {
    use std::cell::Cell;
    let (client, mut server) = UnixStream::pair().unwrap();
    for frame in replies {
        writeln!(server, "{frame}").unwrap();
    }
    server.shutdown(Shutdown::Write).unwrap();
    LAYOUT_STACK_PROBE.with(|probe| {
        *probe.borrow_mut() = Some(LayoutStackProbe {
            niri_socket: Some(client),
            ..Default::default()
        });
    });
    let count = Cell::new(0);
    let mut engine = false;
    let failure = super::switch(
        true,
        || {
            count.set(count.get() + 1);
            count.get() <= live_steps
        },
        |_| {
            engine = true;
            if after_engine {
                Ok(())
            } else {
                Err("stale engine".into())
            }
        },
    )
    .unwrap_err();
    LAYOUT_STACK_PROBE.with(|probe| *probe.borrow_mut() = None);
    let mut requests = String::new();
    server.read_to_string(&mut requests).unwrap();
    (failure, requests.matches("SwitchLayout").count(), engine)
}

#[test]
fn deadline_exhausted_during_engine_read_prevents_a_late_switch() {
    use std::{cell::Cell, rc::Rc, time::Instant};

    let observed = Rc::new(Cell::new(false));
    let after_read = Rc::clone(&observed);
    LAYOUT_STACK_PROBE.with(|probe| {
        *probe.borrow_mut() = Some(LayoutStackProbe {
            active_engine: Some(super::super::US_ENGINE.to_string()),
            after_engine_read: Some(Box::new(move || after_read.set(true))),
            ..Default::default()
        });
    });
    let expired = Instant::now();
    let result = super::finish_ibus(true, super::super::RU_ENGINE, || true, expired);
    let probe = LAYOUT_STACK_PROBE.with(|probe| probe.borrow_mut().take().unwrap());
    assert!(observed.get());
    assert!(result.is_err());
    assert!(probe.ibus_switches.is_empty());
    assert_eq!(
        probe.active_engine.as_deref(),
        Some(super::super::US_ENGINE)
    );
}

#[test]
fn refusal_before_dispatch_does_not_change_the_group_or_engine() {
    const US: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["English","Russian"],"current_idx":0}}}"#;
    const OTHER: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["English","German"],"current_idx":0}}}"#;
    const BAD: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["English","Russian"],"current_idx":3}}}"#;
    const AMBIGUOUS: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["ru","English","Russian"],"current_idx":1}}}"#;
    for (replies, steps, why) in [
        (&[OTHER][..], 9, "ambiguous"),
        (&[BAD][..], 9, "invalid"),
        (&[AMBIGUOUS][..], 9, "ambiguous"),
        (&[US, OTHER][..], 9, "mapping"),
        (&[US, US][..], 1, "current"),
    ] {
        let (error, actions, engine) = attempted(replies, steps, true);
        assert!(error.contains(why), "{error}");
        assert_eq!((actions, engine), (0, false));
    }
}

#[test]
fn neither_a_handled_reply_nor_a_partial_readback_proves_a_switch() {
    const US: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["English","Russian"],"current_idx":0}}}"#;
    const RU: &str =
        r#"{"Ok":{"KeyboardLayouts":{"names":["English","Russian"],"current_idx":1}}}"#;
    const ACK: &str = r#"{"Ok":"Handled"}"#;
    for (replies, steps, engine_ok, attempted_engine, why) in [
        (&[US, US, RU][..], 9, true, false, "handled"),
        (&[US, US, ACK, US][..], 9, true, false, "mapping"),
        (&[US, US, ACK, RU][..], 2, true, false, "current"),
        (&[US, US, ACK, RU][..], 9, false, true, "stale engine"),
        (&[US, US, ACK, RU][..], 3, true, true, "current"),
        (&[US, US, ACK, RU, US][..], 9, true, true, "mapping"),
        (&[US, US, ACK, RU, RU][..], 4, true, true, "current"),
    ] {
        let (error, actions, engine) = attempted(replies, steps, engine_ok);
        assert!(error.contains(why), "{error}");
        assert_eq!((actions, engine), (1, attempted_engine));
    }
}
