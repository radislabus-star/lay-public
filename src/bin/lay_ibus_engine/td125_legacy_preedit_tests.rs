use std::sync::{Arc, Mutex};

use lay::config::LayConfig;

use crate::engine::{LayIbusEngine, SurroundingTextSnapshot};
use crate::output::{AtomicEffectBuilder, EngineOutput, TestEngineOutput, PROPOSAL_FRAME_READY};
use crate::protocol::{KEY_BACKSPACE, KEY_ENTER, KEY_LEFT, KEY_SPACE, KEY_TAB};
use crate::space_autocorrect_prefetch::proof::install_exact_lease;
use crate::window_interaction::{
    WindowFactEvent, WindowInteraction, IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    IBUS_CAP_PREEDIT_TEXT, IBUS_CAP_SURROUNDING_TEXT, IBUS_INPUT_PURPOSE_PASSWORD,
    IBUS_INPUT_PURPOSE_TERMINAL,
};

const IBUS_CAP_FOCUS: u32 = 1 << 3;
const STOCK_GTK_CAPABILITIES: u32 =
    IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS | IBUS_CAP_SURROUNDING_TEXT;
const STOCK_GTK3_CLIENT: &str = "gtk3-im:example";

#[test]
fn observed_literal_prefix_keeps_desktop_presentation_isolated() {
    for backend in ["gnome", "kde", "x11", "niri"] {
        let mut engine = legacy_engine(
            "/td125/desktop-prefix",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = backend.into();
        engine.config.nanda_precognition = false;
        engine.committed_tail.buffer = "дом ".into();
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "дом ".into(),
            4,
            4,
        )));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'a' as u32));
        if backend == "kde" {
            assert_eq!(output.committed_texts, ["a"]);
            assert!(engine.composition.buffer.is_empty());
        } else {
            assert!(output.committed_texts.is_empty(), "{backend}");
            assert_eq!(engine.composition.buffer, "a", "{backend}");
            // A matching projection must not prematurely finish other desktops'
            // owned preedit through KDE's stock-client presentation helper.
            zbus::block_on(WindowInteraction::observe_facts(
                &mut engine,
                WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                    "дом a".into(),
                    5,
                    5,
                ))),
                Some(&mut EngineOutput::test(&mut output)),
            ))
            .unwrap();
            assert_eq!(engine.composition.buffer, "a", "{backend}");
            assert!(output.committed_texts.is_empty(), "{backend}");
        }
    }
}

#[test]
fn cursor_insertions_need_word_boundaries_for_automatic_frames() {
    for (text, cursor, anchor, boundary) in [
        ("", 0, 0, true),
        ("testing ", 4, 4, false),
        ("testing ", 7, 7, false),
        ("testing ", 8, 8, true),
        (" дом", 1, 1, false),
        ("дом  текст", 4, 4, true),
        ("дом  текст", 4, 5, false),
        ("дом ", 5, 5, false),
    ] {
        let snapshot = SurroundingTextSnapshot::new(text.into(), cursor, anchor);
        assert_eq!(snapshot.at_preedit_boundary(), boundary, "{snapshot:?}");
    }

    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    for (backend, cursor, expected) in
        [("kde", 4, "rfr "), ("kde", 8, "как "), ("gnome", 8, "как ")]
    {
        let mut engine = legacy_engine(
            &format!("/td261/cursor/{backend}/{cursor}"),
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = backend.into();
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        let probes_cursor = backend == "kde";
        assert!(!press(&mut engine, &mut output, KEY_LEFT));
        let moved_epoch = engine.committed_tail.epoch;
        assert_eq!(
            engine.composition.preedit_cursor_epoch,
            probes_cursor.then_some(moved_epoch)
        );
        assert!(!press(&mut engine, &mut output, KEY_BACKSPACE));
        assert_ne!(engine.committed_tail.epoch, moved_epoch);
        assert_eq!(
            engine.composition.preedit_cursor_epoch,
            probes_cursor.then_some(engine.committed_tail.epoch)
        );
        assert!(press(&mut engine, &mut output, 'r' as u32));
        assert!(engine.composition.preedit_cursor_epoch.is_none());
        assert!(!engine.legacy_insertion_blocks_autocorrect());

        // The disconnected adapter cannot perform the browser read. Supply
        // only its boundary result for the caret after the client Backspace.
        let snapshot = SurroundingTextSnapshot::new("testing ".into(), cursor, cursor);
        let joins_word = probes_cursor && !snapshot.at_preedit_boundary();
        engine.composition.legacy_preedit_joins_word = joins_word;
        if joins_word {
            let before_erase = engine.committed_tail.epoch;
            assert!(press(&mut engine, &mut output, KEY_BACKSPACE));
            assert!(engine.composition.buffer.is_empty());
            assert_ne!(engine.committed_tail.epoch, before_erase);
            assert_eq!(
                engine.composition.preedit_cursor_epoch,
                Some(engine.committed_tail.epoch)
            );
            assert!(press(&mut engine, &mut output, 'r' as u32));
            assert!(engine.composition.preedit_cursor_epoch.is_none());
            assert!(!engine.legacy_insertion_blocks_autocorrect());
            engine.composition.legacy_preedit_joins_word = joins_word;
        }
        for ch in "fr".chars() {
            assert!(press(&mut engine, &mut output, ch as u32));
        }
        assert!(output.committed_texts.is_empty());
        assert!(engine.exact_owned_legacy_preedit_is_current());
        assert_eq!(engine.legacy_insertion_blocks_autocorrect(), joins_word);
        let identity = engine
            .capture_space_autocorrect_frame_identity()
            .expect("owned insertion retains its frame for display");
        assert!(engine.precognition_identity_matches(&identity));
        install_exact_lease(&identity, &engine.config);

        assert!(press(&mut engine, &mut output, KEY_SPACE));
        assert_eq!(output.committed_texts, [expected]);
        assert!(output.surrounding_deletes.is_empty());
        assert!(engine.composition.buffer.is_empty());
        assert_eq!(
            engine.composition.preedit_cursor_epoch,
            joins_word.then_some(engine.committed_tail.epoch)
        );
        assert!(press(&mut engine, &mut output, 'z' as u32));
        assert!(engine.composition.preedit_cursor_epoch.is_none());
        assert_eq!(engine.composition.buffer, "z");
        assert!(!engine.legacy_insertion_blocks_autocorrect());
        assert!(engine.capture_space_autocorrect_frame_identity().is_some());
    }

    let mut engine = legacy_engine("/td261/fragment", IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS);
    engine.config.layout_backend = "kde".into();
    engine.config.fragment_layout_autoflip = true;
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ghbdtn".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    engine.composition.legacy_preedit_joins_word = true;
    assert!(engine.capture_fragment_layout_frame().is_some());
    assert!(lay::layout_fragments::on_letter("ghbdtn", 'n', false).is_some());
    zbus::block_on(
        engine.consider_fragment_layout_letter(&mut EngineOutput::test(&mut output), 'n'),
    );
    assert_eq!(engine.composition.buffer, "ghbdtn");
    assert!(output.committed_texts.is_empty());
    assert!(!engine.layout_gesture.layout_is_ru);

    // An explicitly selected append candidate can still be accepted.
    engine.composition.preedit_candidates = vec!["o".into()];
    engine.composition.preedit_replacement_targets = vec![None];
    engine.composition.preedit_candidate_index = 0;
    engine.composition.preedit_display_only_pending = false;
    assert!(press(&mut engine, &mut output, KEY_TAB));
    assert_eq!(output.committed_texts, ["ghbdtno "]);
    assert_eq!(
        engine.composition.preedit_cursor_epoch,
        Some(engine.committed_tail.epoch)
    );
    assert!(output.surrounding_deletes.is_empty());
    assert!(engine.composition.buffer.is_empty());
}

fn legacy_engine(path: &str, caps: u32) -> LayIbusEngine {
    let mut engine = LayIbusEngine::new(
        path.to_string(),
        Arc::new(Mutex::new(Default::default())),
        false,
        true,
        LayConfig {
            auto_replace: true,
            auto_switch_layout: true,
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(engine.bind_focus_path());
    engine.set_client_capabilities(caps);
    engine
}

fn press(engine: &mut LayIbusEngine, output: &mut TestEngineOutput, keyval: u32) -> bool {
    zbus::block_on(engine.process_pressed_key(&mut EngineOutput::test(output), keyval, 0, 0))
        .expect("managed key route")
}

fn shared_tail(engine: &LayIbusEngine) -> String {
    engine
        .shared
        .lock()
        .expect("shared tail state")
        .handoff_tail_buffer
        .clone()
}

// Only the uncapped Legacy ManagedCommit NoApply boundary uses native Space.
// The fixture records IME effects and its local/shared observation, not delivery
// of the physical Space into a real widget.
fn assert_uncapped_legacy_native_space_no_edit(
    engine: &mut LayIbusEngine,
    output: &mut TestEngineOutput,
) {
    assert!(output.legacy_transport);
    assert!(!engine.client_context.preedit_text_supported);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(!engine.composition.preedit_visible);
    assert_eq!(
        engine.composition.word_input_mode,
        Some(crate::engine::WordInputMode::ManagedCommit)
    );
    let tail_before = engine.committed_tail.buffer.clone();
    assert_eq!(shared_tail(engine), tail_before);
    let effects_before = output.effects.len();
    let commits_before = output.committed_texts.len();
    let deletes_before = output.surrounding_deletes.len();
    let updates_before = output.preedit_updates.len();
    let attrs_before = output.preedit_attribute_updates.len();
    let modes_before = output.input_mode_updates.len();

    assert!(!press(engine, output, KEY_SPACE));

    // No visible preedit existed: no Clear/Hide, CommitText, DeleteSurrounding,
    // key forwarding or mode publication may be emitted for this native key.
    assert!(output.effects[effects_before..].is_empty());
    assert_eq!(output.committed_texts.len(), commits_before);
    assert_eq!(output.surrounding_deletes.len(), deletes_before);
    assert_eq!(output.preedit_updates.len(), updates_before);
    assert_eq!(output.preedit_attribute_updates.len(), attrs_before);
    assert_eq!(output.input_mode_updates.len(), modes_before);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(!engine.composition.preedit_visible);
    // One observed delimiter in each mirror; a second Space is a failure.
    assert_eq!(engine.committed_tail.buffer, format!("{tail_before} "));
    assert_eq!(shared_tail(engine), format!("{tail_before} "));
}

#[test]
fn td125_legacy_preedit_word_commits_ready_space_correction_without_delete() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/corrected",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for ch in "ghbdtn".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert!(
        output.committed_texts.is_empty(),
        "the application must not own the unfinished token: {:?}",
        output.committed_texts
    );
    assert_eq!(engine.composition.buffer, "ghbdtn");
    assert_eq!(
        output
            .preedit_updates
            .last()
            .map(|update| update.0.as_str()),
        Some("ghbdtn")
    );

    let identity = engine
        .capture_input_frame_identity()
        .expect("active preedit identity");
    install_exact_lease(&identity, &engine.config);

    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["привет "]);
    assert!(output.surrounding_deletes.is_empty());
    assert!(!output.effects.contains(&"forward-key"));
    assert_eq!(engine.committed_tail.buffer, "привет ");
    assert_eq!(shared_tail(&engine), "привет ");
    assert!(engine.composition.buffer.is_empty());
}

fn legacy_text_after_space(engine: &mut LayIbusEngine, output: &mut TestEngineOutput) -> String {
    let handled = press(engine, output, KEY_SPACE);
    assert!(output.surrounding_deletes.is_empty());
    let mut text = String::new();
    let mut commits = output.committed_texts.iter();
    let mut forwarded = output.forwarded_keys.iter();
    for effect in &output.effects {
        match *effect {
            "commit" => text.push_str(commits.next().expect("recorded commit")),
            "forward-key" => {
                let &(keyval, _, state) = forwarded.next().expect("recorded forwarded key");
                assert_eq!(keyval, KEY_SPACE);
                if state & crate::protocol::RELEASE_MASK == 0 {
                    text.push(' ');
                }
            }
            _ => {}
        }
    }
    if !handled {
        text.push(' ');
    }
    text
}

#[test]
fn td192_legacy_space_corrects_leading_layout_symbols_without_delete() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let actual = [("apostrophe", "'nj"), ("semicolon", ";ty")].map(|(case, typed)| {
        let mut engine = legacy_engine(
            &format!("/td192/leading/{case}"),
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for ch in typed.chars() {
            assert!(press(&mut engine, &mut output, ch as u32));
        }
        if let Some(identity) = engine
            .capture_space_autocorrect_frame_identity()
            .filter(|identity| identity.observed_token == typed)
        {
            install_exact_lease(&identity, &engine.config);
        }
        legacy_text_after_space(&mut engine, &mut output)
    });
    assert_eq!(actual, ["это ", "жен "]);
}

#[test]
fn td192_legacy_keeps_internal_layout_symbol_and_english_controls() {
    for (case, typed) in [("punctuated", "test;"), ("protected", "pdf")] {
        let mut engine = legacy_engine(
            &format!("/td192/control/{case}"),
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
        );
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        for ch in typed.chars() {
            assert!(press(&mut engine, &mut output, ch as u32));
        }
        assert_eq!(
            legacy_text_after_space(&mut engine, &mut output),
            format!("{typed} ")
        );
        assert!(!engine.layout_gesture.layout_is_ru, "{typed}");
    }

    let typed = "ye;ty";
    let mut engine = legacy_engine("/td192/internal", IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in typed.chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    let visible_preedit = output
        .preedit_updates
        .last()
        .filter(|update| update.2)
        .map_or("", |update| update.0.as_str());
    assert_eq!(output.committed_texts.concat() + visible_preedit, typed);
    assert_eq!(
        engine
            .capture_space_autocorrect_frame_identity()
            .map(|identity| identity.observed_token)
            .as_deref(),
        Some(typed)
    );
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn td309_stock_gtk3_gnome_commits_each_literal_letter() {
    use crate::context_admission::{ActivationOutcome, ContextAdmissionAdapter, WordCompleteness};

    let path = "/td309/gtk3_gnome";
    for word in ["при", "пров"] {
        let (adapter, grant, _peer) = ContextAdmissionAdapter::test_established(
            path,
            "/org/freedesktop/IBus/InputContext_309",
            WordCompleteness::KnownStart,
            17,
        );
        let mut engine = LayIbusEngine::new_from_component(
            path.into(),
            Arc::new(Mutex::new(Default::default())),
            Some(adapter),
            "lay-ime-us",
            true,
            LayConfig {
                layout_backend: "gnome".into(),
                nanda_precognition: true,
                text_backend: "ime".into(),
                ..LayConfig::default()
            },
        );
        engine.set_client_capabilities(STOCK_GTK_CAPABILITIES);
        assert!(engine.install_context_activation(ActivationOutcome::SourceFree(grant)));
        assert!(engine.live_context_token().is_some());
        assert_stock_gtk3_literal_commits(&mut engine, word);
    }
}

#[test]
fn td331_gnome_firefox_keeps_decoder_probe_out_of_document() {
    for client in ["gtk3-im:firefox", "gtk3-im:firefox-bin"] {
        let mut engine = legacy_engine("/td331/post_space", STOCK_GTK_CAPABILITIES);
        engine.config.layout_backend = "gnome".into();
        engine.config.nanda_precognition = true;
        assert!(engine.bind_focus_receipt("/context/browser".into(), client.into()));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            "ghbdtn ".into(),
            7,
            7,
        )));
        assert!(press(&mut engine, &mut output, 'z' as u32));
        assert_eq!(engine.composition.buffer, "z", "{client}");
        assert!(engine.composition.legacy_word_preedit_active);
        assert!(press(&mut engine, &mut output, KEY_BACKSPACE));
        assert!(engine.composition.buffer.is_empty());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert!(!output.effects.contains(&"forward-key"));
    }
}

#[test]
fn td350_kde_gecko_waits_for_the_first_observed_document_before_committing() {
    for (client, preedit) in [
        ("gtk3-im:firefox", true),
        ("gtk3-im:firefox-bin", true),
        ("gtk3-im:firefox-helper", false),
        ("gtk3-im:/opt/firefox", false),
    ] {
        let mut engine = legacy_engine("/td350/search", STOCK_GTK_CAPABILITIES);
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = true;
        assert!(engine.bind_focus_receipt("/context/browser".into(), client.into()));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'п' as u32));
        if !preedit {
            assert!(engine.composition.buffer.is_empty(), "{client}");
            assert_eq!(output.committed_texts, ["п"], "{client}");
            assert!(output.surrounding_deletes.is_empty());
            continue;
        }
        assert_eq!(engine.composition.buffer, "п", "{client}");
        assert!(engine.composition.legacy_word_preedit_active);
        assert!(press(&mut engine, &mut output, KEY_BACKSPACE));
        assert!(engine.composition.buffer.is_empty());
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
        assert!(!output.effects.contains(&"forward-key"));
    }
}

#[test]
fn td331_gtk3_form_control_is_not_a_browser_for_a_substring() {
    for (backend, client) in [
        ("gnome", "gtk3-im:firefox-helper"),
        ("kde", "gtk3-im:firefox"),
    ] {
        let mut engine = legacy_engine("/td331/control", STOCK_GTK_CAPABILITIES);
        engine.config.layout_backend = backend.into();
        engine.config.nanda_precognition = true;
        assert!(engine.bind_focus_receipt("/context/control".into(), client.into()));
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            String::new(),
            0,
            0,
        )));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'z' as u32));
        assert!(engine.composition.buffer.is_empty());
        assert_eq!(output.committed_texts, ["z"]);
        assert!(output.surrounding_deletes.is_empty());
    }
}

#[test]
fn td310_stock_gtk3_kde_commits_each_literal_letter() {
    for word in ["при", "пров"] {
        let mut engine = legacy_engine("/td310/gtk3_kde", STOCK_GTK_CAPABILITIES);
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = true;
        assert_stock_gtk3_literal_commits(&mut engine, word);
    }
}

fn assert_stock_gtk3_literal_commits(engine: &mut LayIbusEngine, word: &str) {
    assert!(engine.bind_focus_receipt("/context/gtk3".into(), STOCK_GTK3_CLIENT.into()));
    assert!(engine.client_context.surrounding_text_snapshot.is_none());
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for (index, ch) in word.chars().enumerate() {
        assert!(press(engine, &mut output, ch as u32));
        assert_eq!(output.committed_texts.len(), index + 1, "{word}: {ch}");
        assert_eq!(output.committed_texts[index], ch.to_string());
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
        assert!(!engine.exact_managed_surrounding_word_is_current());
    }
    assert_eq!(engine.committed_tail.buffer, word);
    assert!(output.surrounding_deletes.is_empty());
    assert!(!output.effects.contains(&"forward-key"));
}

#[test]
fn td309_stock_gtk3_keeps_other_legacy_preedit_policies() {
    for (backend, client, prediction, exact_refresh, observed) in [
        ("gnome", Some(STOCK_GTK3_CLIENT), false, false, true),
        ("gnome", Some(STOCK_GTK3_CLIENT), true, true, true),
        ("kde", Some(STOCK_GTK3_CLIENT), true, true, true),
        ("x11", Some(STOCK_GTK3_CLIENT), true, false, true),
        ("niri", Some(STOCK_GTK3_CLIENT), true, false, true),
        ("kde", Some("opaque:gtk3-im:example"), true, false, false),
        ("kde", None, true, false, false),
    ] {
        let caps = STOCK_GTK_CAPABILITIES
            | if exact_refresh {
                IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH
            } else {
                0
            };
        let mut engine = legacy_engine("/td309/preedit_controls", caps);
        engine.config.layout_backend = backend.into();
        engine.config.nanda_precognition = prediction;
        if let Some(client) = client {
            assert!(engine.bind_focus_receipt("/context/control".into(), client.into()));
        }
        if observed {
            engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                String::new(),
                0,
                0,
            )));
        }
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'a' as u32));
        assert_eq!(engine.composition.buffer, "a", "{backend}, {client:?}");
        assert!(engine.composition.legacy_word_preedit_active);
        assert!(output.committed_texts.is_empty());
        assert!(output.surrounding_deletes.is_empty());
    }
}

#[test]
fn td310_stock_gtk3_preserves_native_terminal_keys() {
    let mut engine = legacy_engine("/td310/gtk3_terminal", STOCK_GTK_CAPABILITIES);
    engine.config.layout_backend = "kde".into();
    engine.config.nanda_precognition = true;
    engine.set_content_type_state(IBUS_INPUT_PURPOSE_TERMINAL, 0);
    assert!(engine.bind_focus_receipt("/context/terminal".into(), STOCK_GTK3_CLIENT.into()));
    engine.client_context.cursor_cell_width = 8;
    let receipt = engine.terminal_input_focus_receipt().unwrap();
    assert!(engine.finish_terminal_focus_probe(Some(&receipt), true));
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    assert!(!press(&mut engine, &mut output, 'a' as u32));
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(output.committed_texts.is_empty());
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn stock_observed_boundary_types_plain_text_without_granting_edit_authority() {
    for prefix in ["", "дом "] {
        let mut engine = legacy_engine(
            "/td125/legacy-preedit/observed-stock-boundary",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = "kde".into();
        engine.committed_tail.buffer = prefix.to_string();
        let cursor = prefix.chars().count() as u32;
        engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
            prefix.to_string(),
            cursor,
            cursor,
        )));
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };

        for ch in "пров".chars() {
            assert!(press(&mut engine, &mut output, ch as u32));
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.legacy_word_preedit_active);
            // A successful local commit is not a new client receipt.
            let floor = engine
                .client_context
                .managed_commit_snapshot_floor
                .expect("ordinary character records its observation floor");
            assert_eq!(
                floor.observation_revision,
                engine.client_context.surrounding_observation_revision
            );
            assert!(!engine.exact_managed_surrounding_word_is_current());
        }
        assert_eq!(output.committed_texts, ["п", "р", "о", "в"]);
        assert!(output.surrounding_deletes.is_empty());
        assert!(!output.effects.contains(&"forward-key"));
    }
}

#[test]
fn stock_delayed_surrounding_projection_finishes_only_literal_preedit() {
    for prefix in ["", "дом "] {
        let mut engine = legacy_engine(
            "/td125/legacy-preedit/delayed-stock-source",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = true;
        engine.committed_tail.buffer = prefix.to_string();
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        // Real LibreOffice order: no engine-side empty SSI, then the first
        // key, then a client snapshot containing the preedit projection.
        assert!(!engine.stock_firefox_projection_candidate());
        assert!(press(&mut engine, &mut output, 'п' as u32));
        assert!(engine.composition.legacy_word_preedit_active);
        assert!(engine.stock_firefox_projection_candidate());
        engine.config.layout_backend = "gnome".into();
        assert!(!engine.stock_firefox_projection_candidate());
        engine.config.layout_backend = "kde".into();
        // The projection alone does not establish a Firefox window.
        assert!(!engine.kde_firefox_owns_stock_projection());
        assert!(output.committed_texts.is_empty());
        // Even a currently visible, unaccepted hint must not be included in
        // the literal transfer (a controlled display-payload variation).
        engine.composition.preedit_suffix = "одсказка".into();
        let text = format!("{prefix}п");
        let cursor = text.chars().count() as u32;
        zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new(
                text, cursor, cursor,
            ))),
            Some(&mut EngineOutput::test(&mut output)),
        ))
        .unwrap();

        assert_eq!(output.committed_texts, ["п"]);
        assert!(output.surrounding_deletes.is_empty());
        assert!(!output.effects.contains(&"forward-key"));
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.composition.legacy_word_preedit_active);
        assert_eq!(engine.committed_tail.buffer, format!("{prefix}п"));
        assert!(engine.client_context.surrounding_text_snapshot.is_none());
        assert!(!engine.exact_managed_surrounding_word_is_current());

        // The projection preceded CommitText. Neither it nor temporary
        // absence of another snapshot may create edit authority or an owner.
        assert!(press(&mut engine, &mut output, 'р' as u32));
        assert_eq!(output.committed_texts, ["п", "р"]);
        assert!(engine.composition.buffer.is_empty());
        assert!(!engine.exact_managed_surrounding_word_is_current());
    }
}

#[test]
fn stock_delayed_projection_transfer_retains_source_and_mode_refusals() {
    for refusal in [
        "mismatch",
        "selection",
        "exact-refresh",
        "caret",
        "sensitive",
    ] {
        let caps = IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS;
        let mut engine = legacy_engine(
            "/td125/legacy-preedit/delayed-stock-refusal",
            if refusal == "exact-refresh" {
                caps | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH
            } else {
                caps
            },
        );
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = true;
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        // Explicit exact-refresh already has its owned-word start contract.
        if refusal == "exact-refresh" {
            engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
                String::new(),
                0,
                0,
            )));
        }
        assert!(press(&mut engine, &mut output, 'п' as u32));
        if refusal == "caret" {
            assert!(press(&mut engine, &mut output, KEY_LEFT));
        }
        if refusal == "sensitive" {
            engine.client_context.content_purpose = IBUS_INPUT_PURPOSE_PASSWORD;
        }
        let before = output.committed_texts.len();
        let snapshot = match refusal {
            "mismatch" => SurroundingTextSnapshot::new("я".into(), 1, 1),
            "selection" => SurroundingTextSnapshot::new("п".into(), 1, 0),
            _ => SurroundingTextSnapshot::new("п".into(), 1, 1),
        };
        zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(snapshot)),
            Some(&mut EngineOutput::test(&mut output)),
        ))
        .unwrap();
        assert_eq!(output.committed_texts.len(), before, "{refusal}");
        assert!(output.surrounding_deletes.is_empty(), "{refusal}");
    }
}

#[test]
fn stock_delayed_literal_transfer_preserves_commit_and_clear_failure_semantics() {
    for fail_commit in [true, false] {
        let mut engine = legacy_engine(
            "/td125/legacy-preedit/delayed-stock-output-failure",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = true;
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'п' as u32));
        output.fail_commit = fail_commit;
        output.fail_preedit_publication = !fail_commit;
        let result = zbus::block_on(WindowInteraction::observe_facts(
            &mut engine,
            WindowFactEvent::SurroundingText(Some(SurroundingTextSnapshot::new("п".into(), 1, 1))),
            Some(&mut EngineOutput::test(&mut output)),
        ));
        assert!(result.is_err());
        // TestEngineOutput records attempts, including the rejected commit.
        assert_eq!(output.committed_texts, ["п"]);
        assert!(output.surrounding_deletes.is_empty());
        assert!(!engine.exact_managed_surrounding_word_is_current());
        if fail_commit {
            assert_eq!(engine.composition.buffer, "п");
            assert!(engine.composition.legacy_word_preedit_active);
        } else {
            assert!(engine.composition.buffer.is_empty());
            assert!(!engine.composition.legacy_word_preedit_active);
            assert!(engine.client_context.surrounding_text_snapshot.is_none());
            assert!(!zbus::block_on(
                engine.commit_observed_literal_preedit(&mut EngineOutput::test(&mut output),)
            )
            .unwrap());
            assert_eq!(output.committed_texts, ["п"]);
        }
    }
}

#[test]
fn stock_observed_client_does_not_reenter_preedit_while_snapshot_is_absent() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/observed-missing-snapshot",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
    );
    engine.config.layout_backend = "kde".into();
    engine.config.nanda_precognition = true;
    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        String::new(),
        0,
        0,
    )));
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut engine, &mut output, 'п' as u32));
    // An actual client-owned shortcut clears the current receipt. It does not
    // erase the fact that this client has an observation source.
    assert!(!zbus::block_on(engine.process_pressed_key(
        &mut EngineOutput::test(&mut output),
        'a' as u32,
        30,
        4,
    ))
    .unwrap());
    assert!(engine.client_context.surrounding_text_snapshot.is_none());
    assert!(press(&mut engine, &mut output, 'п' as u32));
    assert_eq!(output.committed_texts, ["п", "п"]);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(!engine.exact_managed_surrounding_word_is_current());
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn td125_exact_refresh_after_observed_separator_keeps_next_word_in_owned_preedit() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/known-boundary",
        IBUS_CAP_PREEDIT_TEXT
            | IBUS_CAP_SURROUNDING_TEXT
            | IBUS_CAP_FOCUS
            | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    engine.committed_tail.buffer = "дом ".to_string();
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("дом ".to_string(), 4, 4));
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for ch in "ghbdtn".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    assert!(engine.composition.legacy_word_preedit_active);
    assert_eq!(engine.composition.buffer, "ghbdtn");
    assert!(output.committed_texts.is_empty());

    let identity = engine
        .capture_input_frame_identity()
        .expect("known word has an input frame");
    install_exact_lease(&identity, &engine.config);
    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["привет "]);
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn td125_exact_refresh_at_observed_boundary_uses_owned_word_preedit() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/exact-boundary",
        IBUS_CAP_PREEDIT_TEXT
            | IBUS_CAP_SURROUNDING_TEXT
            | IBUS_CAP_FOCUS
            | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new(String::new(), 0, 0));
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for ch in "ghbdtn".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    assert!(engine.composition.legacy_word_preedit_active);
    assert!(engine.client_context.managed_word_start.is_none());
    assert_eq!(engine.composition.buffer, "ghbdtn");
    assert!(output.committed_texts.is_empty());

    let identity = engine
        .capture_space_autocorrect_frame_identity()
        .expect("owned preedit has a complete Space frame");
    install_exact_lease(&identity, &engine.config);
    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["привет "]);
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(
        output
            .effects
            .iter()
            .filter(|effect| **effect == "require-surrounding")
            .count(),
        1
    );
    // The authorized edit chooses the next decoder. It is not positive
    // outcome evidence until the client reports the committed surface.
    assert!(engine.layout_gesture.layout_is_ru);
    assert!(engine
        .committed_tail
        .pending_visible_postcondition
        .as_ref()
        .is_some_and(|pending| pending.feedback.is_some() && pending.layout_sync_text.is_none()));
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("привет ".to_string(), 7, 7));
    let _ = engine.observe_visible_postcondition();
    assert!(engine.layout_gesture.layout_is_ru);
    assert!(engine
        .committed_tail
        .pending_visible_postcondition
        .is_none());
}

#[test]
fn td125_without_preedit_capability_keeps_per_character_managed_commits() {
    let mut engine = legacy_engine("/td125/legacy-preedit/no-cap", IBUS_CAP_FOCUS);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert_eq!(output.committed_texts, ["a", "b"]);
    assert!(output.preedit_updates.is_empty());
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_exact_refresh_marker_keeps_typed_prefix_committed_and_out_of_preedit() {
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut unmarked = legacy_engine(
        "/td125/legacy-preedit/surrounding-unmarked",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS | IBUS_CAP_SURROUNDING_TEXT,
    );
    let mut unmarked_output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut unmarked, &mut unmarked_output, 'a' as u32));
    assert_eq!(unmarked_output.committed_texts, ["a"]);
    assert!(!unmarked.composition.legacy_word_preedit_active);

    let mut engine = legacy_engine(
        "/td125/legacy-preedit/surrounding",
        IBUS_CAP_PREEDIT_TEXT
            | IBUS_CAP_FOCUS
            | IBUS_CAP_SURROUNDING_TEXT
            | IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    for ch in "ghbdtn".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert_eq!(output.committed_texts, ["g", "h", "b", "d", "t", "n"]);
    assert!(
        output
            .preedit_updates
            .iter()
            .all(|(text, _, _, _)| text != "ghbdtn"),
        "the typed prefix must never become whole-word preedit"
    );
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);

    engine.observe_external_surrounding_text(Some(SurroundingTextSnapshot::new(
        "ghbdtn".into(),
        6,
        6,
    )));
    let identity = engine
        .capture_input_frame_identity()
        .expect("committed-prefix input identity");
    install_exact_lease(&identity, &engine.config);

    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(
        output.committed_texts,
        ["g", "h", "b", "d", "t", "n", "привет "]
    );
    assert_eq!(output.surrounding_deletes, [(-6, 6)]);
    assert!(
        output
            .effects
            .ends_with(&["delete", "commit", "require-surrounding"]),
        "an exact client edit must request its final post-commit snapshot: {:?}",
        output.effects
    );
    assert!(!output.effects.contains(&"forward-key"));
    assert_eq!(engine.committed_tail.buffer, "привет ");

    assert!(press(&mut engine, &mut output, 'a' as u32));
    assert_eq!(output.committed_texts.last().map(String::as_str), Some("a"));
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_capability_gain_does_not_claim_an_already_committed_token_suffix() {
    let mut engine = legacy_engine("/td125/legacy-preedit/cap-gain", IBUS_CAP_FOCUS);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    assert!(press(&mut engine, &mut output, 'a' as u32));
    engine.set_client_capabilities(IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS);
    assert!(press(&mut engine, &mut output, 'b' as u32));

    assert_eq!(output.committed_texts, ["a", "b"]);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_surrounding_capability_gain_finishes_owned_preedit_before_managed_commits() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/surrounding-gain",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    assert!(press(&mut engine, &mut output, 'a' as u32));
    assert_eq!(engine.composition.buffer, "a");
    assert!(engine.composition.legacy_word_preedit_active);
    assert!(output.committed_texts.is_empty());

    engine.set_client_capabilities(
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS | IBUS_CAP_SURROUNDING_TEXT,
    );
    assert_eq!(engine.composition.buffer, "a");
    assert!(engine.composition.legacy_word_preedit_active);

    assert!(press(&mut engine, &mut output, 'b' as u32));
    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["ab "]);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);

    assert!(press(&mut engine, &mut output, 'c' as u32));
    assert_eq!(output.committed_texts, ["ab ", "c"]);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_capability_loss_discards_only_the_uncommitted_preedit_word() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/cap-loss",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    engine.set_client_capabilities(IBUS_CAP_FOCUS);

    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(engine.committed_tail.buffer.is_empty());
    assert!(shared_tail(&engine).is_empty());
    assert!(press(&mut engine, &mut output, 'c' as u32));
    assert_eq!(output.committed_texts, ["c"]);
}

#[test]
fn td125_atomic_output_does_not_enter_legacy_preedit_ownership() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/atomic",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    engine.atomic.active = true;
    let mut builder = AtomicEffectBuilder::default();

    assert!(zbus::block_on(engine.process_pressed_key(
        &mut EngineOutput::atomic(&mut builder),
        'a' as u32,
        0,
        0,
    ))
    .expect("atomic key route"));

    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    let proposal = builder.finish(true);
    assert_eq!(proposal.0, PROPOSAL_FRAME_READY);
}

#[test]
fn td125_terminal_purpose_keeps_native_passthrough() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/terminal",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    engine.set_content_type_state(IBUS_INPUT_PURPOSE_TERMINAL, 0);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };

    assert!(!press(&mut engine, &mut output, 'a' as u32));
    assert!(output.committed_texts.is_empty());
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_not_ready_space_commits_original_preedit_once() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/not-ready",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "qxzv".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    engine.invalidate_space_autocorrect_path();

    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["qxzv "]);
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(engine.committed_tail.buffer, "qxzv ");
    assert_eq!(shared_tail(&engine), "qxzv ");
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_punctuation_finishes_owned_word_in_one_commit() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/punctuation",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert!(press(&mut engine, &mut output, '.' as u32));
    assert_eq!(output.committed_texts, ["ab."]);
    assert_eq!(engine.committed_tail.buffer, "ab.");
    assert_eq!(shared_tail(&engine), "ab.");
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_backspace_and_arrow_edit_only_the_owned_preedit() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/edit",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert!(press(&mut engine, &mut output, KEY_BACKSPACE));
    assert_eq!(engine.composition.buffer, "a");
    assert_eq!(engine.composition.cursor, 1);
    assert!(press(&mut engine, &mut output, KEY_LEFT));
    assert_eq!(engine.composition.cursor, 0);
    assert!(output.committed_texts.is_empty());
    assert!(engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_enter_commits_owned_preedit_and_passes_enter_through() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/enter",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }

    assert!(!press(&mut engine, &mut output, KEY_ENTER));
    assert_eq!(output.committed_texts, ["ab"]);
    assert_eq!(engine.committed_tail.buffer, "ab");
    assert_eq!(shared_tail(&engine), "ab");
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_tab_accepts_existing_candidate_and_retires_preedit_ownership() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/tab",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "hel".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    engine.composition.preedit_candidates = vec!["lo".to_string()];
    engine.composition.preedit_replacement_targets = vec![None];
    engine.composition.preedit_candidate_index = 0;
    engine.composition.preedit_display_only_pending = false;

    assert!(press(&mut engine, &mut output, KEY_TAB));

    assert_eq!(output.committed_texts, ["hello "]);
    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
}

#[test]
fn td125_soft_reset_discards_owned_preedit_from_local_and_shared_authority() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/reset",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    assert!(engine.composition.legacy_word_preedit_active);
    assert_eq!(engine.committed_tail.buffer, "ab");
    assert_eq!(shared_tail(&engine), "ab");

    engine.reset_for_ibus_soft_reset();

    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert!(engine.committed_tail.buffer.is_empty());
    assert!(shared_tail(&engine).is_empty());
    engine.set_client_capabilities(IBUS_CAP_FOCUS);
    assert!(press(&mut engine, &mut output, 'c' as u32));
    assert_uncapped_legacy_native_space_no_edit(&mut engine, &mut output);
    assert_eq!(output.committed_texts, ["c"]);
    assert!(output.surrounding_deletes.is_empty());
    assert_eq!(engine.committed_tail.buffer, "c ");
    assert_eq!(shared_tail(&engine), "c ");
}

#[test]
fn td125_focus_reset_cannot_transfer_owned_preedit_as_committed_tail() {
    let shared = Arc::new(Mutex::new(Default::default()));
    let mut focus_engine = LayIbusEngine::new(
        "/td125/legacy-preedit/focus-reset".to_string(),
        shared.clone(),
        false,
        true,
        LayConfig {
            auto_replace: true,
            auto_switch_layout: true,
            text_backend: "ime".to_string(),
            ..LayConfig::default()
        },
    );
    assert!(focus_engine.bind_focus_path());
    focus_engine.set_client_capabilities(IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS);
    let mut focus_output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ab".chars() {
        assert!(press(&mut focus_engine, &mut focus_output, ch as u32));
    }
    assert!(focus_engine.should_preserve_focus_handoff());
    assert_eq!(shared_tail(&focus_engine), "ab");

    focus_engine.reset_for_ibus_focus_change();

    assert!(focus_engine.composition.buffer.is_empty());
    assert!(!focus_engine.composition.legacy_word_preedit_active);
    assert!(focus_engine.committed_tail.buffer.is_empty());
    assert!(shared_tail(&focus_engine).is_empty());

    let inherited = LayIbusEngine::new(
        "/td125/legacy-preedit/focus-target".to_string(),
        shared,
        false,
        true,
        LayConfig::default(),
    );
    assert!(inherited.committed_tail.buffer.is_empty());
}

#[test]
fn td125_cursor_zero_backspace_cancels_owned_preedit_and_tracks_native_delete() {
    let mut engine = legacy_engine("/td125/legacy-preedit/cursor-zero", IBUS_CAP_FOCUS);
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut engine, &mut output, 'x' as u32));
    assert_uncapped_legacy_native_space_no_edit(&mut engine, &mut output);
    assert_eq!(output.committed_texts, ["x"]);
    assert_eq!(engine.committed_tail.buffer, "x ");
    engine.set_client_capabilities(IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS);
    for ch in "ab".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    assert_eq!(engine.committed_tail.buffer, "x ab");
    assert!(press(&mut engine, &mut output, KEY_LEFT));
    assert!(press(&mut engine, &mut output, KEY_LEFT));
    assert_eq!(engine.composition.cursor, 0);

    assert!(!press(&mut engine, &mut output, KEY_BACKSPACE));

    assert!(engine.composition.buffer.is_empty());
    assert!(!engine.composition.legacy_word_preedit_active);
    assert_eq!(engine.committed_tail.buffer, "x");
    assert_eq!(shared_tail(&engine), "x");
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn td125_disabling_live_composition_clears_client_preedit_before_state_reset() {
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/disabled",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
    );
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    assert!(press(&mut engine, &mut output, 'a' as u32));
    assert!(engine.composition.preedit_visible);
    let updates_before = output.preedit_updates.len();
    engine.config.text_backend = "uinput".to_string();

    let handled = zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        'z' as u32,
        0,
        0,
    ))
    .expect("disabled-composition route");

    assert!(!handled);
    assert_eq!(output.preedit_updates.len(), updates_before + 1);
    assert_eq!(
        output
            .preedit_updates
            .last()
            .map(|update| update.0.as_str()),
        Some("")
    );
    assert!(engine.composition.buffer.is_empty());
    assert!(engine.committed_tail.buffer.is_empty());
    assert!(shared_tail(&engine).is_empty());
}

#[test]
fn td125_level_modifier_wire_order_preserves_owned_word_and_space_lease() {
    use crate::protocol::{KEY_ISO_LEVEL3_SHIFT, RELEASE_MASK};
    lay::exact_layout_authority::warm_up_exact_layout_authority_for_ibus()
        .expect("warm exact-layout authority");
    let mut engine = legacy_engine(
        "/td125/legacy-preedit/level-modifier",
        IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_SURROUNDING_TEXT | IBUS_CAP_FOCUS,
    );
    engine.config.nanda_precognition = false;
    engine.committed_tail.buffer = "дом ".into();
    engine.client_context.surrounding_text_snapshot =
        Some(SurroundingTextSnapshot::new("дом ".into(), 4, 4));
    let mut output = TestEngineOutput {
        legacy_transport: true,
        ..Default::default()
    };
    for ch in "ghbdt".chars() {
        assert!(press(&mut engine, &mut output, ch as u32));
    }
    let before = engine
        .capture_space_autocorrect_frame_identity()
        .expect("owned word frame");
    assert!(!zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        KEY_ISO_LEVEL3_SHIFT,
        84,
        0,
    ))
    .unwrap());
    assert_eq!(
        engine.capture_space_autocorrect_frame_identity().as_ref(),
        Some(&before),
        "a pure level modifier must not discard the owned start"
    );
    assert!(zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        'n' as u32,
        49,
        1 << 7,
    ))
    .unwrap());
    let frame = engine
        .capture_space_autocorrect_frame_identity()
        .expect("new exact word frame");
    install_exact_lease(&frame, &engine.config);
    assert!(!zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        KEY_ISO_LEVEL3_SHIFT,
        84,
        RELEASE_MASK | 1 << 7,
    ))
    .unwrap());
    assert_eq!(
        engine.capture_space_autocorrect_frame_identity().as_ref(),
        Some(&frame)
    );
    assert!(matches!(
        crate::space_autocorrect_prefetch::take_with_budget(&frame, std::time::Duration::ZERO)
            .lookup,
        crate::space_autocorrect_prefetch::SpaceAutocorrectLookup::Ready(_)
    ));
    install_exact_lease(&frame, &engine.config);
    assert!(zbus::block_on(engine.process_key_event_with_output(
        &mut EngineOutput::test(&mut output),
        'n' as u32,
        49,
        RELEASE_MASK,
    ))
    .unwrap());
    assert!(press(&mut engine, &mut output, KEY_SPACE));
    assert_eq!(output.committed_texts, ["привет "]);
    assert!(output.surrounding_deletes.is_empty());
}

#[test]
fn kde_terminal_enter_preserves_rejected_text_but_never_replays_a_late_clear_failure() {
    for rejected in [false, true] {
        let mut engine = legacy_engine(
            "/terminal/late-error",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = "kde".into();
        engine.config.nanda_precognition = false;
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'a' as u32));
        engine.client_context.cursor_cell_width = 9;
        let focus = engine.terminal_input_focus_receipt().unwrap();
        assert!(engine.finish_terminal_focus_probe(Some(&focus), true));
        output.fail_commit = rejected;
        output.fail_preedit_publication = !rejected;
        let result = zbus::block_on(engine.process_pressed_key(
            &mut EngineOutput::test(&mut output),
            KEY_ENTER,
            0,
            0,
        ));
        assert!(result.is_err());
        assert_eq!(output.committed_texts, ["a"]);
        let retained = if rejected { "a" } else { "" };
        assert_eq!(engine.composition.buffer, retained);
        assert_eq!(engine.committed_tail.buffer, retained);
        assert_eq!(shared_tail(&engine), retained);
    }
}

#[test]
fn kde_terminal_enter_after_late_qualification_ends_only_the_committed_line() {
    for (backend, confirmed, close) in [
        ("kde", true, true),
        ("kde", false, false),
        ("gnome", true, false),
    ] {
        let mut engine = legacy_engine(
            "/terminal/late-qualification",
            IBUS_CAP_PREEDIT_TEXT | IBUS_CAP_FOCUS,
        );
        engine.config.layout_backend = backend.into();
        engine.config.nanda_precognition = false;
        let mut output = TestEngineOutput {
            legacy_transport: true,
            ..Default::default()
        };
        assert!(press(&mut engine, &mut output, 'a' as u32));
        assert_eq!(engine.composition.buffer, "a");
        engine.client_context.cursor_cell_width = 9;
        let receipt = engine.terminal_input_focus_receipt().unwrap();
        assert_eq!(
            engine.finish_terminal_focus_probe(Some(&receipt), confirmed),
            confirmed
        );
        assert!(press(&mut engine, &mut output, 'b' as u32));
        assert!(!press(&mut engine, &mut output, KEY_ENTER));
        assert_eq!(output.committed_texts, ["ab"]);
        assert!(engine.composition.buffer.is_empty());
        let expected = if close { "" } else { "ab" };
        assert_eq!(engine.committed_tail.buffer, expected, "{backend}");
        assert_eq!(shared_tail(&engine), expected);
        if close {
            assert!(!press(&mut engine, &mut output, 'c' as u32));
            assert_eq!(engine.committed_tail.buffer, "c");
            assert_eq!(output.committed_texts, ["ab"]);
        }
    }
}
