use std::collections::HashMap;

use zbus::{Structure, Variant as Value};

use crate::display::InputModeLabel;

#[path = "text/attrs.rs"]
mod attrs;
pub(crate) use attrs::HintStyle;

pub(crate) fn make_ibus_text(text: String) -> Value<'static> {
    ibus_text(text, attrs::empty())
}

pub(crate) fn make_hint_ibus_text(text: String, style: HintStyle) -> Value<'static> {
    let chars = text.chars().count() as u32;
    ibus_text(text, attrs::hint(chars, style))
}

pub(crate) fn make_preedit_ibus_text(
    text: String,
    suggestion_start: u32,
    style: HintStyle,
) -> Value<'static> {
    let chars = text.chars().count() as u32;
    ibus_text(text, attrs::preedit(chars, suggestion_start, style))
}

#[cfg(test)]
pub(crate) fn preedit_attribute_geometry(text: &Value<'_>) -> Vec<(u32, u32, u32, u32)> {
    let Value::Structure(text) = text else {
        panic!("IBus text must be a structure");
    };
    let Some(Value::Variant(attributes)) = text.fields().get(3) else {
        panic!("IBus text must contain an attribute-list variant");
    };
    let Value::Structure(attributes) = attributes.as_ref() else {
        panic!("IBus attribute list must be a structure");
    };
    let Some(Value::Array(attributes)) = attributes.fields().get(2) else {
        panic!("IBus attribute list must contain an array");
    };
    attributes.inner().iter().map(|attribute| {
        let Value::Variant(attribute) = attribute else {
            panic!("IBus attribute must be a variant");
        };
        let Value::Structure(attribute) = attribute.as_ref() else {
            panic!("IBus attribute variant must contain a structure");
        };
        let [Value::Str(name), _, Value::U32(kind), Value::U32(value), Value::U32(start), Value::U32(end)] = attribute.fields() else {
            panic!("IBus attribute has unexpected fields");
        };
        assert_eq!(name.as_str(), "IBusAttribute");
        (*kind, *value, *start, *end)
    }).collect()
}

pub(crate) fn make_ibus_input_mode_property(label: InputModeLabel) -> Value<'static> {
    let mode = if label.is_ru { "RU" } else { "EN" };
    let empty_props = Structure::from((
        "IBusPropList",
        HashMap::<String, Value<'static>>::new(),
        Vec::<Value<'static>>::new(),
    ));
    Value::new(Structure::from((
        "IBusProperty",
        HashMap::<String, Value<'static>>::new(),
        "InputMode",
        0u32, // IBus.PropType.NORMAL
        make_ibus_text(mode.to_string()),
        "",
        make_ibus_text("Lay input mode".to_string()),
        // GNOME Shell ignores hidden InputMode symbols. The indicator
        // is informational, so its menu row must never be actionable.
        !label.indicator, // sensitive
        label.indicator,  // visible
        0u32,             // IBus.PropState.UNCHECKED
        Value::new(empty_props),
        make_ibus_text(mode.to_string()),
    )))
}

pub(crate) fn make_ibus_input_mode_properties(label: InputModeLabel) -> Value<'static> {
    Value::new(Structure::from((
        "IBusPropList",
        HashMap::<String, Value<'static>>::new(),
        vec![make_ibus_input_mode_property(label)],
    )))
}

fn ibus_text(text: String, attrs: Vec<Value<'static>>) -> Value<'static> {
    let attrs = Structure::from((
        "IBusAttrList",
        HashMap::<String, Value<'static>>::new(),
        attrs,
    ));
    Value::new(Structure::from((
        "IBusText",
        HashMap::<String, Value<'static>>::new(),
        text,
        Value::new(attrs),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    // These existing payload fixtures describe the KDE style. The common
    // serializer has no default desktop; GNOME parity lives in display/tests.
    fn make_hint_ibus_text(text: String) -> Value<'static> {
        super::make_hint_ibus_text(text, crate::kde::display::HINT_STYLE)
    }

    fn make_preedit_ibus_text(text: String, start: u32) -> Value<'static> {
        super::make_preedit_ibus_text(text, start, crate::kde::display::HINT_STYLE)
    }

    #[test]
    fn input_mode_property_has_ibus_wire_shape_and_two_letter_symbol() {
        use lay::desktop::LayoutBackend::{Gnome, Kde, Niri, X11};

        let mut mismatches = Vec::new();
        for (backend, is_ru, expected) in [Gnome, Kde, Niri, X11]
            .into_iter()
            .flat_map(|b| [(b, true, "RU"), (b, false, "EN")])
        {
            let label = InputModeLabel::for_backend(is_ru, backend);
            let Value::Structure(list) = make_ibus_input_mode_properties(label) else {
                panic!("IBus property list must be a structure");
            };
            let [Value::Str(name), _, Value::Array(properties)] = list.fields() else {
                panic!("IBus property list has unexpected fields");
            };
            assert_eq!(name.as_str(), "IBusPropList");
            assert_eq!(properties.inner().len(), 1);
            let Value::Variant(property) = &properties.inner()[0] else {
                panic!("property array must contain variants");
            };
            assert_eq!(property.as_ref(), &make_ibus_input_mode_property(label));
            let Value::Structure(property) = property.as_ref() else {
                panic!("property variant must contain a structure");
            };
            let fields = property.fields();
            assert_eq!(fields.len(), 12);
            assert!(matches!(&fields[2], Value::Str(key) if key.as_str() == "InputMode"));
            assert!(matches!(&fields[3], Value::U32(0)));
            let (Value::Bool(sensitive), Value::Bool(visible)) = (&fields[7], &fields[8]) else {
                panic!("InputMode sensitivity and visibility must be booleans");
            };
            let flags = (*sensitive, *visible);
            eprintln!("TD558 wire {backend:?} {expected} {flags:?}");
            if flags != (backend != Gnome, backend == Gnome) {
                mismatches.push((backend, expected, flags));
            }
            let Value::Variant(symbol) = &fields[11] else {
                panic!("InputMode symbol must be a variant");
            };
            let Value::Structure(symbol) = symbol.as_ref() else {
                panic!("InputMode symbol variant must contain IBusText");
            };
            assert!(matches!(&symbol.fields()[2], Value::Str(text) if text.as_str() == expected));
        }
        assert!(mismatches.is_empty(), "InputMode flags: {mismatches:?}");
    }

    fn attribute_geometry(value: &Value<'_>) -> (u32, u32, u32, u32) {
        let Value::Variant(attribute) = value else {
            panic!("IBus attribute must be a variant: {value:?}");
        };
        let Value::Structure(attribute) = attribute.as_ref() else {
            panic!("IBus attribute variant must contain a structure: {attribute:?}");
        };
        let fields = attribute.fields();
        let [Value::Str(name), _, Value::U32(kind), Value::U32(value), Value::U32(start), Value::U32(end)] =
            fields
        else {
            panic!("IBus attribute has unexpected fields: {fields:?}");
        };
        assert_eq!(name.as_str(), "IBusAttribute");
        (*kind, *value, *start, *end)
    }

    #[test]
    fn auxiliary_hint_styles_unicode_scalars_without_styling_document_text() {
        assert_eq!(
            preedit_attribute_geometry(&make_hint_ibus_text("а𐐀б".into())),
            vec![(2, 0x000000, 0, 3), (3, 0xffffff, 0, 3), (1, 0, 0, 3)]
        );
        assert!(preedit_attribute_geometry(&make_hint_ibus_text(String::new())).is_empty());
        assert!(preedit_attribute_geometry(&make_ibus_text("а𐐀б".into())).is_empty());
    }

    #[test]
    fn retained_preedit_payload_has_exact_cursor_and_visual_attributes() {
        let Value::Structure(text) = make_preedit_ibus_text("ерка".to_string(), 0) else {
            panic!("IBus text must be a structure");
        };
        let fields = text.fields();
        assert!(matches!(fields.get(2), Some(Value::Str(value)) if value.as_str() == "ерка"));
        let Some(Value::Variant(attributes)) = fields.get(3) else {
            panic!("IBus text must contain an attribute-list variant");
        };
        let Value::Structure(attributes) = attributes.as_ref() else {
            panic!("IBus attribute list must be a structure");
        };
        let Some(Value::Array(attributes)) = attributes.fields().get(2) else {
            panic!("IBus attribute list must contain an array");
        };
        assert_eq!(
            attributes
                .inner()
                .iter()
                .map(attribute_geometry)
                .collect::<Vec<_>>(),
            [(2, 0x000000, 0, 4), (3, 0xffffff, 0, 4), (1, 0, 0, 4)]
        );
    }

    #[test]
    fn preedit_visual_ranges_exclude_typed_prefix_in_unicode_scalar_units() {
        for (text, start, expected) in [
            (
                "почему",
                2,
                vec![
                    (1, 0, 0, 2),
                    (2, 0x000000, 2, 6),
                    (3, 0xffffff, 2, 6),
                    (1, 0, 2, 6),
                ],
            ),
            (
                "a𐐀бв",
                2,
                vec![
                    (1, 0, 0, 2),
                    (2, 0x000000, 2, 4),
                    (3, 0xffffff, 2, 4),
                    (1, 0, 2, 4),
                ],
            ),
            ("проверка", 8, vec![(1, 0, 0, 8)]),
            ("проверка", u32::MAX, vec![(1, 0, 0, 8)]),
            ("", 0, vec![]),
        ] {
            let value = make_preedit_ibus_text(text.to_string(), start);
            assert_eq!(preedit_attribute_geometry(&value), expected, "{text:?}");
        }
    }
}
