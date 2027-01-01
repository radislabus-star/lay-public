//! Necessary surface bound for E12prefer after the two lists are available.
use super::Obs;

/// The iterator excludes the native Q70 leader. A false result makes a lift
/// impossible before evaluating R70, B or E11bare.
pub(super) fn may_promote<'a>(
    shown: &[Obs<'_>],
    native_tail: impl IntoIterator<Item = &'a str>,
) -> bool {
    // Joint puts B's leader in the first three. Nonzero r70 may choose a
    // later slot of the first lemma. E11bare preserves the leader's lemma.
    let heads = &shown[..shown.len().min(3)];
    native_tail.into_iter().any(|word| {
        shown.iter().enumerate().any(|(i, slot)| {
            slot.word == word
                && (i < heads.len()
                    || (!slot.lemma.is_empty()
                        && heads.iter().any(|head| head.lemma == slot.lemma)))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(word: &'a str, lemma: &'a str) -> Obs<'a> {
        Obs {
            word,
            lemma,
            tag: "",
            raw: 0.,
            original: 0,
            common: false,
        }
    }

    #[test]
    fn no_native_alternative_or_absent_surfaces_never_lift() {
        let shown = [item("a", "one"), item("b", "two")];
        assert!(!may_promote(&shown, []));
        assert!(!may_promote(&shown, ["c"]));
        assert!(!may_promote(&[], ["b"]));
        assert!(may_promote(&shown, ["b"]));
    }

    #[test]
    fn a_late_form_can_follow_joint_into_a_different_lemma() {
        let shown = [
            item("a", "one"),
            item("b", "two"),
            item("c", "three"),
            item("d", "outside"),
            item("e", "two"),
            item("f", "one"),
        ];
        assert!(!may_promote(&shown, ["d"]));
        assert!(may_promote(&shown, ["e"]));
        assert!(may_promote(&shown, ["f"]));
    }

    #[test]
    fn missing_lemmas_do_not_add_a_family() {
        let shown = [
            item("a", ""),
            item("b", "two"),
            item("c", "two"),
            item("d", ""),
        ];
        assert!(may_promote(&shown, ["a"]));
        assert!(!may_promote(&shown, ["d"]));
    }
}
