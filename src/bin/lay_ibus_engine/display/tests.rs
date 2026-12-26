use super::*;
use crate::text::preedit_attribute_geometry;

#[test]
fn desktop_completion_surface_is_explicit_and_separate() {
    assert_eq!(
        completion_presentation(LayoutBackend::Gnome),
        CompletionPresentation::Inline,
    );
    for backend in [LayoutBackend::Kde, LayoutBackend::Niri, LayoutBackend::X11] {
        assert_eq!(
            completion_presentation(backend),
            CompletionPresentation::Auxiliary,
        );
    }
}

#[test]
fn gnome_keeps_accepted_inline_attributes_across_a_kde_round_trip() {
    let expected = vec![(1, 0, 0, 2), (2, 0x888888, 2, 4), (1, 1, 2, 4)];
    for backend in [
        LayoutBackend::Gnome,
        LayoutBackend::Kde,
        LayoutBackend::Gnome,
    ] {
        let payload = make_preedit_ibus_text(backend, "а𐐀бв".into(), 2);
        let actual = preedit_attribute_geometry(&payload);
        if backend == LayoutBackend::Kde {
            assert_eq!(
                actual,
                [
                    (1, 0, 0, 2),
                    (2, 0, 2, 4),
                    (3, 0xffffff, 2, 4),
                    (1, 0, 2, 4)
                ],
            );
        } else {
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn other_backends_keep_pre_refactor_white_suffix_style() {
    for backend in [LayoutBackend::Niri, LayoutBackend::X11] {
        let payload = make_preedit_ibus_text(backend, "а𐐀бв".into(), 2);
        assert_eq!(
            preedit_attribute_geometry(&payload),
            [
                (1, 0, 0, 2),
                (2, 0, 2, 4),
                (3, 0xffffff, 2, 4),
                (1, 0, 2, 4),
            ],
            "{backend:?}: preserve the saved pre-refactor serializer contract",
        );
        let hint = make_hint_ibus_text(backend, "а𐐀б".into());
        assert_eq!(
            preedit_attribute_geometry(&hint),
            [(2, 0, 0, 3), (3, 0xffffff, 0, 3), (1, 0, 0, 3)],
            "{backend:?}: preserve the saved pre-refactor auxiliary style",
        );
    }
}

#[test]
fn desktop_styles_never_color_typed_text_or_extend_scalar_ranges() {
    for backend in [
        LayoutBackend::Gnome,
        LayoutBackend::Kde,
        LayoutBackend::Niri,
        LayoutBackend::X11,
    ] {
        for (text, start, expected) in [
            ("а𐐀б", u32::MAX, vec![(1, 0, 0, 3)]),
            ("а𐐀б", 3, vec![(1, 0, 0, 3)]),
            ("", 0, vec![]),
        ] {
            let payload = make_preedit_ibus_text(backend, text.into(), start);
            assert_eq!(preedit_attribute_geometry(&payload), expected);
        }
    }
}

#[test]
fn auxiliary_style_is_desktop_specific_and_empty_hints_are_unstyled() {
    assert_eq!(
        preedit_attribute_geometry(&make_hint_ibus_text(LayoutBackend::Gnome, "а𐐀б".into())),
        [(2, 0x888888, 0, 3)],
    );
    assert_eq!(
        preedit_attribute_geometry(&make_hint_ibus_text(LayoutBackend::Kde, "а𐐀б".into())),
        [(2, 0, 0, 3), (3, 0xffffff, 0, 3), (1, 0, 0, 3)],
    );
    for backend in [LayoutBackend::Gnome, LayoutBackend::Kde] {
        assert!(
            preedit_attribute_geometry(&make_hint_ibus_text(backend, String::new())).is_empty()
        );
    }
}

#[test]
fn offer_profile_never_decorates_the_typed_part_or_colors_plain_brackets() {
    use serde_json::json;
    for backend in ["gnome", "kde"] {
        for (profile, legacy) in [
            (json!({"mode":"brackets"}), false),
            (serde_json::Value::Null, true),
        ] {
            let config: lay::config::LayConfig = serde_json::from_value(json!({
                "layout_backend":backend,"ime_hint_style":profile,"ime_bracket_candidates":legacy,
            }))
            .unwrap();
            let text = make_preedit_ibus_text(&config, "а𐐀[вет]".into(), 2);
            assert_eq!(
                preedit_attribute_geometry(&text),
                [(1, 0, 0, 2), (1, 0, 2, 7)]
            );
            assert_eq!(
                preedit_attribute_geometry(&make_hint_ibus_text(&config, "[вет]".into())),
                [(1, 0, 0, 5)]
            );
        }
        let config: lay::config::LayConfig = serde_json::from_value(json!({
            "layout_backend":backend,"ime_hint_style":{"mode":"contrast"}
        }))
        .unwrap();
        assert_eq!(
            preedit_attribute_geometry(&make_preedit_ibus_text(&config, "привет".into(), 3)),
            [
                (1, 0, 0, 3),
                (2, 0, 3, 6),
                (3, 0xffffff, 3, 6),
                (1, 0, 3, 6)
            ]
        );
        let config:lay::config::LayConfig=serde_json::from_value(json!({
            "layout_backend":backend,"ime_hint_style":{"mode":"custom","light":"#1249f6","background":"#ececec","underline":true}
        })).unwrap();
        assert_eq!(
            preedit_attribute_geometry(&make_preedit_ibus_text(
                &config,
                "array[i] п‹ри›".into(),
                10
            )),
            [
                (1, 0, 0, 10),
                (2, 0x1249f6, 10, 14),
                (3, 0xececec, 10, 14),
                (1, 1, 10, 14)
            ]
        );
        assert_eq!(
            preedit_attribute_geometry(&make_preedit_ibus_text(&config, "array[i]".into(), 8)),
            [(1, 0, 0, 8)]
        );
    }
}

#[test]
fn td402_saved_appearance_only_changes_the_next_suffix_not_the_input_frame() {
    use crate::engine::LayIbusEngine;
    use lay::config::LayConfig;
    use lay::lexical_authority_frame::LexicalAuthorityConfigIdentityV1;
    use std::sync::{Arc, Mutex};

    for (name, backend) in [("gnome", LayoutBackend::Gnome), ("kde", LayoutBackend::Kde)] {
        let config: LayConfig = serde_json::from_value(serde_json::json!({
            "text_backend":"ime","layout_backend":name,"ime_bracket_candidates":true
        }))
        .unwrap();
        let frame = LexicalAuthorityConfigIdentityV1::from_config(&config);
        let mut engine = LayIbusEngine::new(
            "/test".into(),
            Arc::new(Mutex::new(Default::default())),
            true,
            true,
            config,
        );
        engine.composition.buffer = "при".into();
        engine.composition.cursor = 3;
        engine.composition.preedit_suffix = "вет".into();
        let before = engine.layout_gesture.layout_is_ru;
        assert_eq!(engine.visible_precognition_suffix("вет".into()), "[вет]");
        let saved: LayConfig = serde_json::from_str(
            r##"{"ime_hint_style":{"mode":"custom","light":"#1249f6","brackets":"()","underline":true}}"##,
        ).unwrap();
        // The atomic snapshot and a pending activation both predate
        // the save. They must see it even if installed after the reply.
        let mut pending = engine.clone();
        let snapshot = engine.shared.lock().unwrap().clone();
        pending.shared = Arc::new(Mutex::new(snapshot));
        pending.begin_appearance_reload();
        let session = engine.shared.lock().unwrap().hint_appearance.clone();
        session.set_for_test(&saved);
        assert_eq!(engine.visible_precognition_suffix("вет".into()), "[вет]");
        pending.capture_hint_appearance();
        assert_eq!(pending.visible_precognition_suffix("вет".into()), "(вет)");
        engine.capture_hint_appearance();
        assert_eq!(engine.visible_precognition_suffix("вет".into()), "(вет)");
        let attrs = make_preedit_ibus_text(engine.current_hint_style(), "при(вет)".into(), 3);
        assert_eq!(
            preedit_attribute_geometry(&attrs),
            [(1, 0, 0, 3), (2, 0x1249f6, 3, 8), (1, 1, 3, 8)]
        );
        assert!(frame.matches_config(&engine.config));
        session.set_for_test(&LayConfig::default());
        assert_eq!(engine.visible_precognition_suffix("вет".into()), "(вет)");
        engine.capture_hint_appearance();
        assert_eq!(engine.visible_precognition_suffix("вет".into()), "вет");
        let attrs = make_preedit_ibus_text(engine.current_hint_style(), "привет".into(), 3);
        assert_eq!(
            preedit_attribute_geometry(&attrs),
            preedit_attribute_geometry(&make_preedit_ibus_text(backend, "привет".into(), 3))
        );
        assert!(frame.matches_config(&engine.config));
        assert_eq!(engine.layout_gesture.layout_is_ru, before);
        assert_eq!(engine.composition.buffer, "при");
        assert_eq!(engine.composition.cursor, 3);
        assert_eq!(engine.composition.preedit_suffix, "вет");
        // Later normal config reloads must win over an older GUI save.
        pending.begin_appearance_reload();
        pending.capture_hint_appearance();
        assert_eq!(pending.visible_precognition_suffix("вет".into()), "[вет]");
    }
}
