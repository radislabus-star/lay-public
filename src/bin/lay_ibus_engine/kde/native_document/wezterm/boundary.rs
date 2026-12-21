use lay::text_edit::split_observed_space_pair;

const MAX_CELLS: usize = 64;

fn words(text: &str) -> Option<(&str, &str)> {
    let pair = text.strip_suffix(' ')?;
    if text.chars().nth(MAX_CELLS).is_some() || !text.chars().all(super::one_cell) {
        return None;
    }
    let (left, separator, right) = split_observed_space_pair(pair)?;
    (separator == ' ').then_some((left, right))
}

/// Check the cell shape of an already selected XIM boundary shift.
pub(super) fn shift(from: &str, to: &str) -> bool {
    let (Some((from_left, from_right)), Some((to_left, to_right))) = (words(from), words(to))
    else {
        return false;
    };

    from_left.chars().count().abs_diff(to_left.chars().count()) == 1
        && from_left
            .chars()
            .chain(from_right.chars())
            .eq(to_left.chars().chain(to_right.chars()))
}

#[cfg(test)]
mod tests {
    use super::shift;

    #[test]
    fn shifts_one_cyrillic_letter_in_either_direction() {
        for (from, to) in [
            ("одно йучёткой ", "одной учёткой "),
            ("должн ыбыть ", "должны быть "),
        ] {
            assert!(shift(from, to), "{from:?} -> {to:?}");
            assert!(shift(to, from), "{to:?} -> {from:?}");
        }
    }

    #[test]
    fn rejects_other_surface_changes_and_invalid_cells() {
        for (from, to) in [
            ("план урока ", "план урока "),
            ("одно йучёткой ", "однойу чёткой "),
            ("Одно йучёткой ", "одной учёткой "),
            ("одно йучёткой ", "одной учеткой "),
            ("а б ", "аб  "),
            ("а\u{a0}бв ", "аб в "),
            ("а бв\u{a0}", "аб в "),
            ("а  бв ", "аб в "),
            ("а бв  ", "аб в "),
            ("а бв", "аб в "),
            ("a бв ", "aб в "),
            ("а бв\n ", "аб в\n "),
            ("а бв\0 ", "аб в\0 "),
            ("а би\u{306} ", "аб и\u{306} "),
        ] {
            assert!(!shift(from, to), "{from:?} -> {to:?}");
            assert!(!shift(to, from), "{to:?} -> {from:?}");
        }
    }

    #[test]
    fn counts_both_spaces_in_the_cell_limit() {
        for (cells, expected) in [(64, true), (65, false)] {
            let tail = "в".repeat(cells - 4);
            assert_eq!(
                shift(&format!("а б{tail} "), &format!("аб {tail} ")),
                expected
            );
        }
    }
}
