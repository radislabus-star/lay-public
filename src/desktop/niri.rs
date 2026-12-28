//! Shared classification of Niri keyboard layout names.

pub fn is_russian_layout_name(name: &str) -> bool {
    let normalized = normalize_layout_name(name);
    normalized == "ru"
        || normalized.contains("russian")
        || normalized.contains("рус")
        || normalized.contains("russia")
}

pub fn is_english_layout_name(name: &str) -> bool {
    let normalized = normalize_layout_name(name);
    normalized == "us"
        || normalized == "en"
        || normalized.contains("english")
        || normalized.contains("англ")
}

fn normalize_layout_name(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Finds the single layout whose name unambiguously identifies the requested language.
pub fn unique_layout_index(names: &[String], target_is_ru: bool) -> Option<usize> {
    let mut target_index = None;

    for (index, name) in names.iter().enumerate() {
        match explicit_language_matches(name) {
            (true, true) => return None,
            (true, false) if target_is_ru => {}
            (false, true) if !target_is_ru => {}
            _ => continue,
        }
        if target_index.replace(index).is_some() {
            return None;
        }
    }

    target_index
}

fn explicit_language_matches(name: &str) -> (bool, bool) {
    let normalized = normalize_layout_name(name);
    let (label, variant) = normalized
        .strip_suffix(')')
        .and_then(|name| name.split_once('('))
        .filter(|(_, variant)| !variant.contains(['(', ')']))
        .map_or((normalized.as_str(), ""), |(label, variant)| {
            (label.trim_end(), variant)
        });
    let candidate = language_label_matches(label);

    // A variant can contradict an explicit label. Region codes such as US
    // inside the variant do not identify a second language.
    let variant = if candidate == (false, false) {
        ""
    } else {
        variant
    };
    let word_boundary = |character: char| !character.is_alphanumeric();
    let variant_words = variant
        .split(word_boundary)
        .filter(|word| !matches!(*word, "ru" | "us" | "en"));
    let mut mentions_russian = false;
    let mut mentions_english = false;
    for word in label.split(word_boundary).chain(variant_words) {
        let (russian, english) = language_label_matches(word);
        mentions_russian |= russian;
        mentions_english |= english;
        if mentions_russian && mentions_english {
            return (true, true);
        }
    }

    candidate
}

fn language_label_matches(label: &str) -> (bool, bool) {
    (
        matches!(
            label,
            "ru" | "russian" | "рус" | "русский" | "русская" | "русское" | "русские"
        ),
        matches!(
            label,
            "us" | "en"
                | "english"
                | "англ"
                | "английский"
                | "английская"
                | "английское"
                | "английские"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::unique_layout_index;

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn selects_named_layouts_in_either_order() {
        let layouts = names(&["Deutsch", "English (US)", "Russian"]);
        assert_eq!(unique_layout_index(&layouts, true), Some(2));
        assert_eq!(unique_layout_index(&layouts, false), Some(1));

        let layouts = names(&[" RU ", "Us"]);
        assert_eq!(unique_layout_index(&layouts, true), Some(0));
        assert_eq!(unique_layout_index(&layouts, false), Some(1));

        let layouts = names(&["Russian (US, phonetic)", "English (UK, Dvorak)"]);
        assert_eq!(unique_layout_index(&layouts, true), Some(0));
        assert_eq!(unique_layout_index(&layouts, false), Some(1));
    }

    #[test]
    fn rejects_duplicate_and_contradictory_layouts() {
        let layouts = names(&["Russian", "ru", "English"]);
        assert_eq!(unique_layout_index(&layouts, true), None);
        assert_eq!(unique_layout_index(&layouts, false), Some(2));

        let layouts = names(&["ru", "English", "us"]);
        assert_eq!(unique_layout_index(&layouts, true), Some(0));
        assert_eq!(unique_layout_index(&layouts, false), None);

        for conflict in [
            "Russian English",
            "US Russian",
            "English (Russian phonetic)",
            "English (US) Russian",
        ] {
            let layouts = names(&[conflict, "Russian", "English"]);
            assert_eq!(unique_layout_index(&layouts, true), None, "{conflict}");
            assert_eq!(unique_layout_index(&layouts, false), None, "{conflict}");
        }
    }

    #[test]
    fn requires_an_explicit_target_name() {
        let layouts = names(&["Deutsch", "Русская"]);
        assert_eq!(unique_layout_index(&layouts, true), Some(1));
        assert_eq!(unique_layout_index(&layouts, false), None);

        let layouts = names(&["Deutsch", "EN"]);
        assert_eq!(unique_layout_index(&layouts, true), None);
        assert_eq!(unique_layout_index(&layouts, false), Some(1));

        let layouts = names(&[
            "English (US)",
            "Tatar (Russia)",
            "Serbian (Russian phonetic)",
        ]);
        assert_eq!(unique_layout_index(&layouts, true), None);
        assert_eq!(unique_layout_index(&layouts, false), Some(0));

        let mut layouts = names(&[
            "Белорусская",
            "Prussian",
            "Бангла",
            "Kazakh (with Russian)",
            "French (English phonetic)",
            "English-derived French",
            "Russia",
        ]);
        assert_eq!(unique_layout_index(&layouts, true), None);
        assert_eq!(unique_layout_index(&layouts, false), None);

        let russian_index = layouts.len();
        layouts.extend(names(&["Русская", "Английская (США)"]));
        assert_eq!(unique_layout_index(&layouts, true), Some(russian_index));
        assert_eq!(
            unique_layout_index(&layouts, false),
            Some(russian_index + 1)
        );
    }
}
