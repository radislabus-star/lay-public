//! E12prefer on an admitted native Russian completion list.

/// Returns the index to move to the front with a stable prefix rotation.
/// `proposal` is the uniquely supported E11bare surface for this observation.
/// `completion` exposes the canonical surface only for an ordinary native
/// completion. An unsupported, personal-history, or replacement entry
/// makes the observation ineligible.
/// `previous_matches_leader` checks the native head against the previous
/// E12prefer winner of this sequence. A fresh sequence returns `Some(false)`;
/// missing evidence returns `None` and leaves the native order in place.
pub(super) fn decide<T>(
    native: &[T],
    prefix: &str,
    proposal: Option<&str>,
    previous_matches_leader: impl FnOnce(&str) -> Option<bool>,
    completion: impl Fn(&T) -> Option<&str>,
) -> Option<usize> {
    let proposal = proposal?;
    if prefix.is_empty() || !prefix.chars().all(russian_letter) {
        return None;
    }

    let head = completion(native.first()?)?;
    if head == proposal || !exact_extension(prefix, head) {
        return None;
    }

    let mut target = None;
    for (index, candidate) in native.iter().enumerate().skip(1) {
        let surface = completion(candidate)?;
        if !exact_extension(prefix, surface) {
            return None;
        }
        if surface == proposal && target.replace(index).is_some() {
            return None;
        }
    }

    let index = target?;
    (!previous_matches_leader(head)?).then_some(index)
}

fn exact_extension(prefix: &str, surface: &str) -> bool {
    surface
        .strip_prefix(prefix)
        .is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(russian_letter))
}

fn russian_letter(letter: char) -> bool {
    matches!(letter, 'а'..='я' | 'ё')
}

#[cfg(test)]
#[path = "formgate/tests.rs"]
mod tests;
