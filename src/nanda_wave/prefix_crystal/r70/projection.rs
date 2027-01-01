use super::Obs;

pub(super) const CAPACITY: usize = 12;

pub(super) struct Projection<'a> {
    /// General order, before any r70 promotion.
    pub shown: Vec<Obs<'a>>,
    /// Includes raw candidates removed by General. Empty frames use 1.
    pub peak: f32,
}

pub(super) fn supports(prefix: &str) -> bool {
    !prefix.is_empty()
        && prefix.len() <= 2 * 18
        && prefix.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
}

/// Apply the General field of the frozen r70 generator to a raw Q65F page.
/// Caller binds the package generation and fills the raw-order index.
pub(super) fn project<'a>(prefix: &str, raw: &[Obs<'a>]) -> Option<Projection<'a>> {
    if !supports(prefix) || raw.len() > CAPACITY {
        return None;
    }
    let width = prefix.len() / 2;
    let peak = raw.iter().map(|r| r.raw).reduce(f32::max).unwrap_or(1.0);
    let mut ranked = Vec::with_capacity(raw.len());
    for (index, item) in raw.iter().enumerate() {
        let suffix = item.word.strip_prefix(prefix)?;
        let n = suffix.len() / 2;
        if !(1..=16).contains(&n)
            || item.word.len() > 2 * 32
            || !suffix.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
            || !item.raw.is_finite()
            || item.raw <= 0.0
            || index != usize::from(item.original)
            || raw[..index].iter().any(|other| other.word == item.word)
        {
            return None;
        }
        let strength = 0.72_f32 * (item.raw / peak);
        if width == 1 && !(item.common && n <= 12)
            || width == 2 && !((strength >= 0.34 || item.common) && n <= 12)
            || width == 3 && !(strength >= 0.34 || n <= 7)
        {
            continue;
        }
        let score = 0.22_f32
            + strength
            + if item.common { 0.055 } else { 0.0 }
            + width.min(8) as f32 * 0.018
            - if width >= 2 && (width >= 4 || n <= 5) {
                0.0
            } else {
                0.06
            };
        ranked.push((score, n, *item));
    }
    ranked.sort_unstable_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.word.cmp(b.2.word))
    });
    let shown = ranked.into_iter().map(|(_, _, item)| item).collect();
    Some(Projection { shown, peak })
}
