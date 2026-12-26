//! Optional decoration for a proposed completion. All values are checked
//! once on config load. No template or user-provided markup reaches a client.
use super::LayConfig;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct HintPaint {
    /// None means inherit the normal text color, including both brackets.
    pub light: Option<u32>,
    pub dark: Option<u32>,
    pub background: Option<u32>,
    pub underline: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImeHintStyle {
    delimiters: Option<(char, char)>,
    pub paint: HintPaint,
    /// Fallback for an inline IBus client which does not report a palette.
    pub dark_theme: bool,
}

impl LayConfig {
    pub fn hint_appearance(&self) -> Option<ImeHintStyle> {
        self.ime_hint_style.or_else(|| {
            self.ime_bracket_candidates
                .then_some(ImeHintStyle::BRACKETS)
        })
    }
}

impl ImeHintStyle {
    const BRACKETS: Self = Self {
        delimiters: Some(('[', ']')),
        paint: HintPaint {
            light: None,
            dark: None,
            background: None,
            underline: false,
        },
        dark_theme: false,
    };
    const CONTRAST: Self = Self {
        delimiters: None,
        paint: HintPaint {
            light: Some(0),
            dark: Some(0),
            background: Some(0xffffff),
            underline: false,
        },
        dark_theme: false,
    };

    pub fn render(self, suffix: String) -> String {
        match self.delimiters {
            Some((left, right)) if !suffix.is_empty() => format!("{left}{suffix}{right}"),
            _ => suffix,
        }
    }

    pub fn inline_foreground(&self) -> Option<u32> {
        let dark = self.paint.background.map_or(self.dark_theme, |value| {
            let [_, r, g, b] = value.to_be_bytes();
            299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b) < 128_000
        });
        if dark {
            self.paint.dark
        } else {
            self.paint.light
        }
    }
}

fn color(v: &Value) -> Option<u32> {
    let rgb = v.as_str()?.strip_prefix('#')?;
    if rgb.len() != 6 || !rgb.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(rgb, 16).ok()
}

fn parse(v: &Value) -> Option<ImeHintStyle> {
    let raw = v.as_object()?;
    let delimiters = match raw.get("brackets").map_or(Some("‹›"), Value::as_str)? {
        "" => None,
        "[]" => Some(('[', ']')),
        "‹›" => Some(('‹', '›')),
        "()" => Some(('(', ')')),
        "{}" => Some(('{', '}')),
        _ => return None,
    };
    let background = match raw.get("background") {
        None | Some(Value::Null) => None,
        Some(c) => Some(color(c)?),
    };
    let custom = ImeHintStyle {
        delimiters,
        paint: HintPaint {
            light: Some(raw.get("light").map_or(Some(0x214fde), color)?),
            dark: Some(raw.get("dark").map_or(Some(0x8bfae1), color)?),
            background,
            underline: raw.get("underline").map_or(Some(false), Value::as_bool)?,
        },
        dark_theme: raw.get("dark_theme").map_or(Some(false), Value::as_bool)?,
    };
    match raw.get("mode")?.as_str()? {
        "brackets" => Some(ImeHintStyle::BRACKETS),
        "contrast" => Some(ImeHintStyle::CONTRAST),
        "custom" => Some(custom),
        _ => None,
    }
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<ImeHintStyle>, D::Error> {
    // Invalid presentation must not reset the rest of the user's profile.
    Ok(parse(&Value::deserialize(d)?))
}
