use super::*;

fn pane() -> serde_json::Value {
    serde_json::json!([{
        "pane_id": 4, "window_id": 1, "tab_id": 1, "tty_name": "/dev/pts/6",
        "is_active": true, "cursor_visibility": "Visible", "cursor_x": 19, "cursor_y": 0,
        "size": {"cols": 80, "rows": 24}
    }])
}

#[test]
fn xim_observation_requires_one_local_visible_pane_and_valid_caret() {
    let v = pane();
    assert_eq!(Pane::read(&v).unwrap().tty, "/dev/pts/6");
    assert!(Pane::read(&serde_json::json!([v[0], v[0]])).is_none());
    for (field, wrong) in [
        ("is_active", serde_json::json!(false)),
        ("cursor_visibility", serde_json::json!("Hidden")),
        ("cursor_x", serde_json::json!(80)),
        ("cursor_y", serde_json::json!(24)),
        ("tty_name", serde_json::json!("/dev/pts/../tty")),
        ("tty_name", serde_json::json!("/dev/pts/")),
    ] {
        let mut v = pane();
        v[0][field] = wrong;
        assert!(Pane::read(&v).is_none(), "{field}");
    }
}

#[test]
fn xim_row_proves_the_exact_word_separator_and_end_not_a_substring() {
    for (tail, row) in [
        ("проверка ", "Lay> проверка "),
        ("keep проверка ", "Lay> keep проверка "),
        ("keep ghjdthrf", "Lay> keep ghjdthrf"),
        ("пример ", "Lay> пример "),
    ] {
        let old = suffix(tail).unwrap();
        assert!(row_matches(row, row.chars().count(), old));
        assert!(!row_matches(row, row.len() + 1, old));
        assert!(!row_matches(row, row.chars().count() - 1, old));
    }
    for row in [
        "xпроверка ",
        "проверка",
        "проверка  ",
        "проверка \n",
        "проверка x",
        "🙂 проверка ",
        "  другая ",
    ] {
        assert!(
            !row_matches(row, row.chars().count(), "проверка "),
            "{row:?}"
        );
    }
    for tail in [
        "",
        " ",
        "word\n",
        "a\t",
        "word  ",
        "x\0",
        "\x1b[A",
        "то\u{301}",
    ] {
        assert!(suffix(tail).is_none(), "{tail:?}");
    }
}

#[test]
fn xim_frame_is_bounded_by_the_verified_edit_and_preserves_the_delimiter() {
    for (old, new) in [
        ("проверка ", "ghjdthrf "),
        ("ghbdtn", "привет"),
        ("привет", "ghbdtn"),
    ] {
        let n = old.chars().count() as u32;
        let prefix = erase(old, n, new).unwrap();
        assert_eq!(
            prefix,
            "\x1b[D".repeat(n as usize) + &"\x1b[3~".repeat(n as usize)
        );
        assert!(!prefix.contains(['\u{7f}', '\u{8}', '\n', '\r']));
        assert!(erase(old, n - 1, new).is_none());
        assert!(erase(old, n + 1, new).is_none());
        assert!(erase(old, n, "hello\n").is_none());
        assert!(erase(old, n, "foo bar").is_none());
    }
    assert!(erase("word ", 5, "abcdx").is_none());
    assert!(erase("word", 4, "\u{1b}xyz").is_none());
    assert!(erase("word", 4, "abc").is_none());
}

#[test]
fn xim_spelling_frame_requires_the_recorded_inverse_and_the_full_old_word() {
    for (from, to) in [
        ("привет ", "првиет "),
        ("првиет ", "привет "),
        ("привет ", "привт "),
        ("привт ", "привет "),
    ] {
        let pair = Spelling::new(from, to, true).unwrap();
        let n = from.chars().count() as u32;
        assert_eq!(pair.erase(from, n, to), erase(from, n, from));
        assert!(pair.erase(from, n - 1, to).is_none());
        assert!(pair.erase(from, n, "ghbdtn ").is_none());
        assert!(pair.erase("другое ", n, to).is_none());
        assert!(pair.erase(from, n, to.trim_end()).is_none());
    }
    for bad in [
        "",
        "привет ",
        "привт",
        "привт  ",
        "два слова ",
        "hello ",
        "прив\nт ",
    ] {
        assert!(Spelling::new("привет ", bad, true).is_none());
        assert!(Spelling::new(bad, "привет ", true).is_none());
    }
    assert!(Spelling::new("hello ", "helo ", false).is_some());
    let longer = Spelling::new("привт ", "привет ", true).unwrap();
    let mut before = Pane::read(&pane()).unwrap();
    before.x = 78;
    assert_eq!(before.after(&longer).unwrap().x, 79);
    before.x = 79;
    assert!(before.after(&longer).is_none());
    assert!(row_matches("Lay> дом привет ", 16, "дом привет "));
    assert!(!row_matches("Lay> кот привет ", 16, "дом привет "));
}

#[test]
fn xim_spelling_pin_rejects_another_shell_window_or_prefix() {
    let (engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    let desktop = |lifetime| FocusedWindow {
        identity: format!("kde-window:bus1::1.5:{lifetime}:window"),
        pid: 19,
    };
    let line = Line {
        pane: Pane::read(&pane()).unwrap(),
        shell: (32, 7212),
        row_digest: Sha256::digest("keep word ").into(),
        prefix_digest: Sha256::digest("keep ").into(),
    };
    let pin = XimSpellingReturn {
        automatic: false,
        token: engine.live_context_token().unwrap(),
        layout: engine.layout_gesture.layout_generation,
        ru: engine.layout_gesture.layout_is_ru,
        desktop: desktop(7),
        pane: line.pane.clone(),
        shell: line.shell,
        prefix_digest: line.prefix_digest,
    };
    assert!(pin.matches(&desktop(7), &line));
    for changed in [
        desktop(9),
        desktop(8),
        FocusedWindow {
            pid: 20,
            ..desktop(7)
        },
    ] {
        assert!(!pin.matches(&changed, &line));
    }
    let mut changed = line.clone();
    changed.pane.cols -= 1;
    assert!(!pin.matches(&desktop(7), &changed));
    let mut changed = line.clone();
    changed.shell.1 += 1;
    assert!(!pin.matches(&desktop(7), &changed));
    let mut changed = line.clone();
    changed.prefix_digest = Sha256::digest("lost ").into();
    assert!(!pin.matches(&desktop(7), &changed));
}

#[test]
fn xim_spelling_deadline_includes_selection_dispatch_and_original_age() {
    use std::time::Duration;
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    let now = Instant::now();
    let deadline = now + OBSERVATION_BUDGET;
    engine.arm_active_composition_visible_postcondition_with_effects(
        now - Duration::from_millis(1490),
        None,
        None,
    );
    let mut pending = engine
        .committed_tail
        .pending_visible_postcondition
        .take()
        .unwrap();
    let until = observation_deadline(deadline, now, Some(&pending)).unwrap();
    assert_eq!(until, now + Duration::from_millis(10));
    pending.snapshot.selection = Some((0, 1));
    assert!(observation_deadline(deadline, now, Some(&pending)).is_none());
    let old = now - crate::tail_memory::IME_AUTO_UNDO_MAX_AGE;
    assert_eq!(observation_deadline(deadline, old, None), Some(now));
}

#[test]
fn xim_repeat_uses_the_settled_handoff_without_relocking_undo() {
    use lay::typing_cpu::ObservedSystemTransition;
    use std::time::Duration;
    let (tx, rx) = std::sync::mpsc::channel();
    // A repeat is validated by owned_spelling_record with shared already
    // locked. A recursive lock must fail this test within a bounded time.
    let handle = std::thread::spawn(move || {
        for publications in [1, 2] {
            let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
            engine.config.trigger = "double-lshift".into();
            engine.set_client_capabilities(9);
            engine.client_context.native_document_binding = None;
            engine.client_context.surrounding_text_snapshot = None;
            engine.committed_tail.buffer = "keep hello ".into();
            assert!(engine.publish_tail_handoff());
            engine.remember_pending_ime_auto_undo(
                "helo ".into(),
                "hello ".into(),
                ObservedSystemTransition::Correction,
            );
            let record = engine.take_pending_ime_auto_undo().unwrap();
            let token = engine.live_context_token().unwrap();
            assert!(engine.manual_xim_token().is_none());
            {
                let mut out = engine.begin_context_bridge_output(Some(&token));
                assert!(out.manual_xim_token().is_some());
                out.client_context.manual_terminal_line = Some(Box::new(ManualLine {
                    token: token.clone(),
                    epoch: out.committed_tail.epoch,
                    until: Instant::now() + OBSERVATION_BUDGET,
                    desktop: FocusedWindow {
                        identity: "test".into(),
                        pid: 19,
                    },
                    line: Line {
                        pane: Pane::read(&pane()).unwrap(),
                        shell: (32, 7212),
                        row_digest: Sha256::digest("keep hello ").into(),
                        prefix_digest: Sha256::digest("keep ").into(),
                    },
                    spelling: Spelling::new("hello ", "helo ", false),
                }));
                out.committed_tail.buffer = "keep helo ".into();
                for _ in 0..publications {
                    assert!(out.publish_tail_handoff());
                }
                out.stage_kde_correction_return(record, None);
                out.complete();
            }
            assert!(!engine.has_manual_terminal_line());
            let repeat = engine.owned_spelling_record().expect("valid repeat");
            assert_eq!(repeat.original, "hello ");
            assert!(repeat.kde_repeat.unwrap().xim_spelling().is_some());
            engine.client_context.focus_serial += 1;
            assert!(engine.owned_spelling_record().is_none());
        }
        tx.send(()).unwrap();
    });
    rx.recv_timeout(Duration::from_secs(5))
        .expect("bounded pin validation");
    handle.join().unwrap();
}

#[test]
fn xim_active_bash_must_be_the_direct_foreground_session_leader() {
    let ok = "32 (bash) S 31 32 32 34816 32 0 0 0 0 0 0 0 0 0 0 0 0 0 7212";
    assert_eq!(shell_start(ok, 31, 32), Some(7212));
    for wrong in [
        ok.replace("S 31", "S 12"),
        ok.replace("32 32", "83 32"),
        ok.replace("34816 32", "34816 99"),
        ok.replace("S 31", "Z 31"),
        ok.replace("34816", "0"),
        "truncated".to_string(),
    ] {
        assert!(shell_start(&wrong, 31, 32).is_none());
    }
}

#[test]
fn xim_rejects_silent_bash_and_canonical_input() {
    // Measured Linux PTY flags for read -er, read -s -n, read -s -e,
    // and ordinary canonical input in the same shell.
    assert!(readline_mode(1024, 35377, 1, 0));
    for (input, local) in [(1280, 35345), (1024, 35345), (1280, 35387), (1280, 35377)] {
        assert!(!readline_mode(input, local, 1, 0));
    }
    assert!(!readline_mode(1024, 35377, 0, 1));
}

#[test]
fn xim_space_requires_a_complete_bounded_pair_at_the_exact_end() {
    let from = "должн ыбыть ";
    let to = "должны быть ";
    let n = from.chars().count();
    assert!(Spelling::new(from, to, true).is_none());
    assert!(erase(from, n as u32, to).is_none());
    for (from, to, automatic) in [(from, to, true), (to, from, false)] {
        let pair = Spelling {
            from: from.into(),
            to: to.into(),
            auto_generation: automatic.then_some(1),
        };
        assert!(pair.at_end_of(from));
        assert!(pair.at_end_of(&format!("тут {from}")));
        assert!(!pair.at_end_of(&format!("до{from}")));
        assert!(!pair.at_end_of(&format!("{from}ещё")));
        assert_eq!(
            pair.erase(from, n as u32, to),
            Some("\x1b[D".repeat(n) + &"\x1b[3~".repeat(n))
        );
        assert!(pair.erase(from, n as u32 - 1, to).is_none());
        assert!(pair.erase(from, n as u32, &format!("{to} ")).is_none());
    }
}

fn xim_before_space(engine: &LayIbusEngine) -> XimPair {
    XimPair {
        wait: pair::Wait::Both,
        token: engine.live_context_token().unwrap(),
        desktop: FocusedWindow {
            identity: "test".into(),
            pid: 19,
        },
        line: Line {
            pane: Pane::read(&pane()).unwrap(),
            shell: (32, 7212),
            row_digest: Sha256::digest("keep одно ").into(),
            prefix_digest: Sha256::digest("keep ").into(),
        },
    }
}

#[test]
fn xim_space_requires_one_settled_boundary_and_unchanged_pane() {
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    let before = xim_before_space(&engine);
    engine.committed_tail.buffer = "одно йучёткой ".into();
    assert!(before.settled(&engine).is_none());
    let admission = engine.context_admission.as_ref().unwrap();
    let owner = engine.context_owner.as_ref().unwrap();
    let scope = engine.context_word_scope.as_mut().unwrap();
    let retained = engine.committed_tail.buffer.chars().count() as u32 - 1;
    scope.close_at_observed_boundary(engine.committed_tail.epoch, Some(retained));
    assert!(admission.test_set_word_scope(owner, engine.committed_tail.epoch, scope));
    engine.context_token = admission.current_token();
    let mut after = before.clone();
    after.token = before.settled(&engine).expect("exact Space successor");
    after.line.pane.x += 9;
    assert!(before.accepts_commit(&after, 9));
    assert!(!before.accepts_commit(&after, 8));
    for edit in [
        (|p: &mut XimPair| p.desktop.pid += 1) as fn(&mut XimPair),
        |p| p.line.pane.id += 1,
        |p| p.line.pane.y += 1,
        |p| p.line.shell.1 += 1,
        |p| p.line.prefix_digest[0] ^= 1,
    ] {
        let mut stale = after.clone();
        edit(&mut stale);
        assert!(!before.accepts_commit(&stale, 9));
    }
    assert!(admission.revoke_current_owner(owner));
    assert!(before.settled(&engine).is_none());
}

#[test]
fn xim_space_waits_for_both_the_worker_and_the_actual_release() {
    let (engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    let mut before = xim_before_space(&engine);
    let mut after = before.clone();
    // Early worker, late release. No row read before the key is up.
    assert!(before.defer_until_release());
    assert!(before.released());
    assert!(!before.released());
    assert!(!before.defer_until_release());
    // A quick tap must not consume the pending worker or request a second.
    assert!(!after.released());
    assert!(!after.defer_until_release());
}

#[test]
fn xim_shift_before_space_completion_cancels_the_read_and_rejects_late_output() {
    use crate::engine::{
        PendingSpaceBoundaryCommit, PendingSpaceBoundarySelection, SurroundingTextSnapshot,
    };
    use crate::output::{EngineOutput, TestEngineOutput};
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    engine.committed_tail.buffer = "одно йучёткой".into();
    let frame = engine.capture_input_frame_identity().unwrap();
    let pending = PendingSpaceBoundaryCommit {
        xim: Some(Box::new(xim_before_space(&engine))),
        before_commit: SurroundingTextSnapshot::new("одно ".into(), 5, 5),
        after_commit: SurroundingTextSnapshot::new("одно йучёткой ".into(), 14, 14),
        material_generation: lay::nanda_wave::candidate_material_generation(),
        selection: PendingSpaceBoundarySelection::Computing {
            identity: Box::new(frame.clone()),
            worker_generation: u64::MAX,
        },
        frame,
    };
    engine.committed_tail.buffer.push(' ');
    engine.arm_owned_preedit_space_visible_postcondition(
        Instant::now(),
        pending.after_commit.clone(),
    );
    engine
        .committed_tail
        .pending_visible_postcondition
        .as_mut()
        .unwrap()
        .space_boundary_commit = Some(pending);
    assert!(!zbus::block_on(engine.observe_kde_manual_line(None)));
    assert!(engine
        .committed_tail
        .pending_visible_postcondition
        .is_none());
    let mut effects = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(!zbus::block_on(
        engine.apply_space_boundary_after_client_commit(&mut EngineOutput::test(&mut effects))
    )
    .unwrap());
    assert!(effects.committed_texts.is_empty() && effects.surrounding_deletes.is_empty());
    assert_eq!(engine.committed_tail.buffer, "одно йучёткой ");
    assert!(!engine.has_manual_terminal_line());
}

#[test]
fn xim_stale_pair_pin_never_falls_through_to_an_ordinary_word() {
    let name = concat!(
        module_path!(),
        "::xim_stale_pair_pin_never_falls_through_to_an_ordinary_word"
    );
    let name = name.split_once("::").unwrap().1;
    if !crate::space_boundary_pair_tests::isolated_case(name) {
        return;
    }
    let forward = crate::space_boundary_pair_tests::sealed_pair_for_reset();
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    engine.config.trigger = "double-lshift".into();
    engine.set_client_capabilities(9);
    engine.client_context.native_document_binding = None;
    engine.client_context.surrounding_text_snapshot = None;
    engine.committed_tail.buffer = "keep должны быть ".into();
    assert!(engine.publish_tail_handoff());
    let start = xim_before_space(&engine);
    let pin = Box::new(XimSpellingReturn {
        automatic: true,
        token: start.token,
        desktop: start.desktop,
        pane: start.line.pane,
        shell: start.line.shell,
        prefix_digest: start.line.prefix_digest,
        layout: engine.layout_gesture.layout_generation,
        ru: engine.layout_gesture.layout_is_ru,
    });
    engine.remember_pending_ime_boundary_undo(forward);
    let receipt = crate::kde::correction_return::FieldReceipt::for_xim(&engine, pin);
    engine
        .shared
        .lock()
        .unwrap()
        .pending_auto_undo
        .as_mut()
        .unwrap()
        .kde_repeat = Some(receipt);
    assert!(engine.owned_xim_boundary_record().unwrap().is_some());
    engine.client_context.focus_serial += 1;
    assert!(engine.owned_xim_boundary_record().is_err());
    assert!(!zbus::block_on(engine.observe_kde_manual_line(None)));
    assert!(!engine.has_manual_terminal_line());
}

#[test]
fn xim_changed_left_context_cursor_or_shell_revokes_the_prior_line() {
    let line = Line {
        pane: Pane::read(&pane()).unwrap(),
        shell: (32, 7212),
        row_digest: Sha256::digest("keep word").into(),
        prefix_digest: Sha256::digest("keep ").into(),
    };
    let mut other = line.clone();
    other.row_digest = Sha256::digest("lost word").into();
    assert!(other != line);
    let mut other = line.clone();
    other.pane.x -= 1;
    assert!(other != line);
    let mut other = line.clone();
    other.shell.1 += 1;
    assert!(other != line);
    let mut other = line.clone();
    other.pane.id += 1;
    assert!(other != line);
    let mut other = line.clone();
    other.pane.y += 1;
    assert!(other != line);
    let mut other = line.clone();
    other.pane.tty = "/dev/pts/7".to_owned();
    assert!(other != line);
}

#[test]
fn xim_manual_bridge_requires_the_same_live_admission_during_desktop_lookup() {
    assert!(xim_session(Some("x11"), true, false));
    assert!(xim_session(Some("wayland"), true, true));
    assert!(!xim_session(Some("wayland"), false, true));
    assert!(!xim_session(Some("wayland"), true, false));
    assert!(!xim_session(None, true, true));
    assert!(!xim_session(Some("tty"), true, true));
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    let token = engine.live_context_token().unwrap();
    assert!(engine.manual_xim_token().is_none());
    let mut output = engine.begin_context_bridge_output(Some(&token));
    let initial = output.manual_xim_token().expect("settled bridge");
    assert!(initial == token);
    assert!(output
        .context_admission
        .as_ref()
        .unwrap()
        .revoke_current_owner(output.context_owner.as_ref().unwrap()));
    assert!(output.manual_xim_token().is_none());
    assert!(!output.has_manual_terminal_line());
    output.complete();
}

#[test]
fn xim_expired_manual_observation_cannot_delegate_or_survive_the_gesture() {
    use crate::window_interaction::{TextTargetAuthority, WindowInteraction, WindowRejectReason};
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    engine.client_context.native_document_binding = None;
    engine.client_context.surrounding_text_snapshot = None;
    engine.committed_tail.buffer = "abc ".to_owned();
    let token = engine.live_context_token().unwrap();
    let previous_commit = engine.committed_tail.last_commit_at;
    let previous_path = engine.shared.lock().unwrap().preserve_active_path_until;
    {
        let mut output = engine.begin_context_bridge_output(Some(&token));
        output.client_context.manual_terminal_line = Some(Box::new(ManualLine {
            token: token.clone(),
            epoch: output.committed_tail.epoch,
            spelling: None,
            until: Instant::now(),
            desktop: FocusedWindow {
                identity: "test".into(),
                pid: 1,
            },
            line: Line {
                pane: Pane::read(&pane()).unwrap(),
                shell: (32, 7212),
                row_digest: Sha256::digest("abc ").into(),
                prefix_digest: Sha256::digest("").into(),
            },
        }));
        assert_eq!(
            WindowInteraction::admit_manual_toggle(&output),
            TextTargetAuthority::Reject(WindowRejectReason::MissingProvenDeleteCapability)
        );
        assert!(zbus::block_on(output.verified_manual_erase_prefix(
            TextTransitionIntent::ImeManualToggle,
            4,
            "фис "
        ))
        .is_none());
        output.complete();
    }
    assert!(!engine.has_manual_terminal_line());
    assert_eq!(engine.committed_tail.last_commit_at, previous_commit);
    assert_eq!(
        engine.shared.lock().unwrap().preserve_active_path_until,
        previous_path
    );
}

#[test]
fn xim_hint_uses_the_lower_left_point_and_only_fully_visible_cells() {
    use super::presentation::{cells, suffix_rect};
    let mut v = pane();
    v[0]["cursor_x"] = 5.into();
    v[0]["cursor_y"] = 3.into();
    v[0]["size"]["pixel_width"] = 800.into();
    v[0]["size"]["pixel_height"] = 528.into();
    let surface = [102, 106, 820, 583];
    let rect = |v: &serde_json::Value, typed: &str, suffix: &str| {
        suffix_rect(v, surface, [162, 238], cells(typed)?, cells(suffix)?)
    };
    assert_eq!(rect(&v, "п", "ривет"), Some([172, 216, 10, 22]));
    assert_eq!(rect(&v, "пров", "ерка"), Some([202, 216, 10, 22]));
    assert_eq!(
        suffix_rect(&v, [242, 106, 820, 583], [162, 238], 1, 1),
        None
    );
    assert_eq!(
        suffix_rect(&v, [102, 201, 820, 583], [162, 238], 1, 1),
        None
    );
    for bad in ["", "a b", "a\n", "🙂", "е\u{301}"] {
        assert_eq!(rect(&v, bad, "ет"), None);
        assert_eq!(rect(&v, "пр", bad), None);
    }
    assert_eq!(rect(&serde_json::json!([v[0], v[0]]), "п", "р"), None);
    assert_eq!(suffix_rect(&v, surface, [i32::MAX, 238], 1, 1), None);
    for (field, val) in [
        ("rows", 0),
        ("pixel_width", 801),
        ("pixel_height", 0),
        ("pixel_height", 527),
        ("pixel_width", 800000),
    ] {
        let mut bad = v.clone();
        bad[0]["size"][field] = val.into();
        assert_eq!(rect(&bad, "п", "р"), None);
    }
    for (field, n) in [
        ("cursor_x", 4),
        ("cursor_x", 6),
        ("cursor_y", 2),
        ("cursor_y", 4),
    ] {
        let mut stale = v.clone();
        stale[0][field] = n.into();
        assert_eq!(rect(&stale, "пров", "ерка"), None);
    }
    v[0]["cursor_x"] = 12.into();
    assert_eq!(rect(&v, "п", "р"), None);
    assert_eq!(
        suffix_rect(&v, surface, [232, 238], 4, 4),
        Some([272, 216, 10, 22])
    );
    v[0]["cursor_x"] = 78.into();
    assert_eq!(rect(&v, "п", "р"), None);
    assert_eq!(
        suffix_rect(&v, surface, [892, 238], 1, 1),
        Some([902, 216, 10, 22])
    );
    assert_eq!(suffix_rect(&v, surface, [892, 238], 1, 2), None);
    v[0]["cursor_x"] = 5.into();
    v[0]["is_active"] = false.into();
    assert_eq!(rect(&v, "п", "р"), None);
}
#[test]
fn xim_hint_point_is_not_a_cursor_cell_or_permission_to_edit() {
    use lay::desktop::LayoutBackend;
    let (mut engine, _peer) = LayIbusEngine::fragment_reply_test_fixture();
    engine.config.layout_backend = LayoutBackend::Kde.label().into();
    engine.client_context.native_document_binding = None;
    engine.remember_hint_geometry(162, 238, 0, 0);
    assert_eq!(engine.kde_xim_hint_point(), Some([162, 238]));
    assert_eq!(engine.current_cursor_rect(), None);
    assert_eq!(engine.current_hint_rect(), None);
    assert!(!engine.has_manual_terminal_line());
    engine.client_context.focus_serial += 1;
    assert_eq!(engine.kde_xim_hint_point(), None);
    for [x, y, w, h] in [
        [0, 0, 0, 0],
        [162, 238, 1, 0],
        [i32::MIN, 238, 0, 0],
        [162, 238, 0, 23],
    ] {
        engine.remember_hint_geometry(x, y, w, h);
        assert_eq!(engine.kde_xim_hint_point(), None);
    }
    engine.remember_hint_geometry(162, 238, 0, 0);
    assert!(engine
        .context_admission
        .as_ref()
        .unwrap()
        .revoke_current_owner(engine.context_owner.as_ref().unwrap()));
    assert_eq!(engine.kde_xim_hint_point(), None);
    engine.config.layout_backend = LayoutBackend::Gnome.label().into();
    engine.remember_hint_geometry(162, 238, 0, 0);
    assert!(engine.client_context.hint_cursor_geometry.is_none());
}

type ScriptCalls = std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>;

struct SilentScript(ScriptCalls);

#[zbus::interface(name = "org.kde.kwin.Script")]
impl SilentScript {
    #[zbus(name = "run")]
    fn run(&self) {
        // The script started, but KWin never supplies the observation.
        self.0.lock().unwrap().push("run");
    }
}

struct ScriptSlot {
    calls: ScriptCalls,
    runtime: PathBuf,
}

#[zbus::interface(name = "org.kde.kwin.Scripting")]
impl ScriptSlot {
    #[zbus(name = "loadScript")]
    fn load_script(
        &self,
        path: &str,
        plugin: &str,
        #[zbus(connection)] conn: &zbus::Connection,
    ) -> zbus::fdo::Result<i32> {
        assert_eq!(Path::new(path).parent(), Some(self.runtime.as_path()));
        assert_eq!(
            plugin,
            format!("lay-exact-focus-bus-{}", conn.server_guid())
        );
        let mut calls = self.calls.lock().unwrap();
        calls.push("load");
        if calls.len() == 1 {
            Ok(0)
        } else {
            Err(zbus::fdo::Error::Failed("controlled load error".into()))
        }
    }

    #[zbus(name = "unloadScript")]
    fn unload_script(&self, plugin: &str, #[zbus(connection)] conn: &zbus::Connection) -> bool {
        let guid = conn.server_guid();
        assert_eq!(plugin, format!("lay-exact-focus-bus-{guid}"));
        let path = self.runtime.join(format!("lay-kwin-focus-{guid}.lock"));
        let lock = fs::File::open(path).unwrap();
        assert!(matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)));
        self.calls.lock().unwrap().push("unload");
        true
    }
}

#[test]
fn xim_kwin_deadline_releases_the_same_slot_under_lock() {
    use crate::isolated_bus::PrivateBus;
    use std::time::Duration;

    const CHILD: &str = "LAY_TEST_XIM_PRIVATE_BUS";
    if let Ok(address) = std::env::var(CHILD) {
        assert_eq!(std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap(), address);
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap();
        let name = Path::new(&dir).file_name().unwrap().to_str().unwrap();
        let id = name.strip_prefix("lay-bus-").unwrap();
        assert!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(address, format!("unix:path={dir}/bus"));

        // The caller can finish first. Wait for the worker independently so
        // process exit cannot hide a missing unload on the expired read.
        let (sent, done) = std::sync::mpsc::channel();
        let until = Instant::now() + OBSERVATION_BUDGET;
        let work = blocking::unblock(move || {
            let result = window(until);
            sent.send(result.as_ref().err().copied()).unwrap();
            result
        });
        let result = async_io::block_on(super::super::bounded(until, work));
        assert!(matches!(result, Err("native_deadline" | "desktop")));
        assert_eq!(
            done.recv_timeout(Duration::from_secs(2)).unwrap(),
            Some("desktop")
        );
        return;
    }

    let bus = PrivateBus::start();
    let runtime = Path::new(bus.address.strip_prefix("unix:path=").unwrap())
        .parent()
        .unwrap();
    let calls = ScriptCalls::default();
    let slot = ScriptSlot {
        calls: calls.clone(),
        runtime: runtime.to_owned(),
    };
    let server = async_io::block_on(
        zbus::connection::Builder::address(bus.address.as_str())
            .serve_at("/Scripting", slot)
            .serve_at("/Scripting/Script0", SilentScript(calls.clone()))
            .name("org.kde.KWin")
            .build(),
    )
    .unwrap();
    let lock = runtime.join(format!("lay-kwin-focus-{}.lock", server.server_guid()));
    // Independent clients, one plugin. The second load fails before run.
    let children: Vec<_> = (0..2)
        .map(|_| {
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    std::thread::current().name().unwrap(),
                    "--nocapture",
                ])
                .env_clear()
                .env(CHILD, &bus.address)
                .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
                .env("XDG_RUNTIME_DIR", runtime)
                .output()
                .unwrap()
        })
        .collect();
    fs::remove_file(lock).unwrap();
    for child in children {
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
    }
    assert_eq!(
        *calls.lock().unwrap(),
        ["load", "run", "unload", "load", "unload"]
    );
}
