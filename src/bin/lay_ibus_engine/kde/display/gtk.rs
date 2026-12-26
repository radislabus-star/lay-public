//! Styling for an existing KDE suffix. No string from the field is retained.
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct GtkHintStyle {
    family: String,
    points: u16,
    weight: u16,
    top: i32,
    height: i32,
    foreground: Option<u32>,
    background: Option<u32>,
}

// GTK returns per-channel, unsigned 16-bit integers. Unknown colours leave
// the desktop palette in charge. A missing colour is not black.
fn rgb(value: &str) -> Option<u32> {
    let mut channels = value.split(',');
    let mut color = 0;
    for _ in 0..3 {
        let v = u32::from(channels.next()?.trim().parse::<u16>().ok()?);
        color = (color << 8) | ((v + 128) / 257);
    }
    channels.next().is_none().then_some(color)
}

impl GtkHintStyle {
    pub(crate) fn matches_field_defaults(
        &self,
        rect: [i32; 4],
        line: [i32; 4],
        defaults: HashMap<String, String>,
    ) -> bool {
        self.background.is_some()
            && self.foreground.is_some()
            && Self::for_entry(rect, line, defaults).as_ref() == Some(self)
    }

    pub(crate) fn for_entry(
        [x, y, w, h]: [i32; 4],
        [end, top, _, height]: [i32; 4],
        mut attrs: HashMap<String, String>,
    ) -> Option<Self> {
        // The narrow caret is the IBus anchor. An attribute from another
        // glyph or a different row must not move or restyle this offer.
        if w != 0
            || !(6..=512).contains(&h)
            || !(6..=512).contains(&height)
            || top.abs_diff(0) > 100_000
            || x.abs_diff(end) > 2
            || top < y.saturating_sub(2)
            || top + height > y.saturating_add(h + 2)
            || attrs.len() > 64
        {
            return None;
        }
        let family = attrs.remove("family-name")?;
        let points = attrs.get("size")?.parse().ok()?;
        let weight = attrs.get("weight")?.parse().ok()?;
        if family.trim().is_empty()
            || family.chars().count() > 128
            || family.chars().any(char::is_control)
            || !(5..=196).contains(&points)
            || !(100..=1000).contains(&weight)
        {
            return None;
        }
        Some(Self {
            family,
            points,
            weight,
            top,
            height,
            foreground: attrs.get("fg-color").and_then(|v| rgb(v)),
            background: attrs.get("bg-color").and_then(|v| rgb(v)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_gtk_entry_has_its_own_line_and_colours() {
        let attrs = || {
            HashMap::from([
                ("family-name".into(), "Sans".into()),
                ("size".into(), "15".into()),
                ("weight".into(), "400".into()),
                ("fg-color".into(), "65535,32768,0".into()),
                ("bg-color".into(), "0,0,0".into()),
            ])
        };
        let entry = [300, 350, 0, 47];
        let caret = [300, 359, 0, 30];
        let style = GtkHintStyle::for_entry(entry, caret, attrs()).unwrap();
        assert_eq!((style.top, style.height, style.points), (359, 30, 15));
        assert_eq!(
            (style.foreground, style.background),
            (Some(0xff8000), Some(0))
        );
        assert!(style.matches_field_defaults(entry, caret, attrs()));
        for (attr, value) in [
            ("size", "14"),
            ("weight", "500"),
            ("family-name", "Serif"),
            ("fg-color", "0,0,0"),
            ("bg-color", "30000,0,0"),
        ] {
            let mut different = attrs();
            different.insert(attr.into(), value.into());
            assert!(!style.matches_field_defaults(entry, caret, different));
        }
        let mut incomplete = attrs();
        incomplete.remove("fg-color");
        let unknown = GtkHintStyle::for_entry(entry, caret, incomplete.clone()).unwrap();
        assert!(!unknown.matches_field_defaults(entry, caret, incomplete));
        for other in [
            [305, 359, 0, 30],
            [300, 379, 0, 30],
            [300, 320, 0, 30],
            [300, 359, 0, 0],
        ] {
            assert!(GtkHintStyle::for_entry(entry, other, attrs()).is_none());
        }
        for (attr, bad) in [("weight", "0"), ("size", "320"), ("family-name", "a\n")] {
            let mut changed = attrs();
            changed.insert(attr.into(), bad.into());
            assert!(GtkHintStyle::for_entry(entry, caret, changed).is_none());
        }
        for color in ["-1,0,0", "65536,1,1", "1,2", "", "0,0,0,0"] {
            assert_eq!(rgb(color), None);
        }
    }
}
