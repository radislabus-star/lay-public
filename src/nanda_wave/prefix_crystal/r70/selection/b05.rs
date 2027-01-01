//! B05. Bound hidden exact-word support before relying on the ending key.
use super::case::Case;

pub const MODES: u8 = 5;

fn count(x: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as i64)
}

// Reuse the B03 split between a slower and a faster narrowing of the gap.
// Both U and W prefer General's first row over P. P uniquely wins the gain.
fn eligible(q: &Case<'_>, fast: bool) -> bool {
    let n = q.x.len();
    let p = q.p;
    if q.cur != 0
        || q.r1 != 0
        || q.r2 != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || q.v.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.x[0][1] != 0.0
        || q.v[0] != 0
    {
        return false;
    }
    let at = q.x[p][1];
    let (a, b) = (q.x[0][14], q.x[p][14]);
    if !(at == 1.0 || at == 2.0)
        || at < p as f32
        || !a.is_finite()
        || !b.is_finite()
        || b <= 0.0
        || b >= a
    {
        return false;
    }
    let d = i64::from(q.u[0]) - i64::from(q.u[p]);
    let e = i64::from(q.w[0]) - i64::from(q.w[p]);
    if e <= 0 || e >= d || 2 * e == d || (2 * e < d) != fast {
        return false;
    }
    let gain = |i: usize| i64::from(q.w[i]) - i64::from(q.u[i]);
    (0..n).all(|i| i == p || (q.v[i] < q.v[p] && gain(i) < gain(p) && (i == 0 || q.w[i] < q.w[p])))
}

fn evidence(q: &Case<'_>) -> Option<(i64, bool)> {
    let exact = count(q.x[0][38])?;
    let suffix = count(q.x[0][62])?;
    if (exact != 0 && exact < 6) || suffix < 12 || suffix < exact {
        return None;
    }
    let mut total = 0;
    for row in q.x {
        // Only a zero mass over every eligible role allows this fallback.
        if count(row[38])? != exact || count(row[39])? != 0 || count(row[62])? != suffix {
            return None;
        }
        let h = count(row[63])?;
        if h > count(row[31])? {
            return None;
        }
        total += h;
    }
    // A stored exact key has no eligible hits, so such suffix hits must
    // all come from the remaining observations.
    if total > suffix - exact {
        return None;
    }
    Some((2 * count(q.x[q.p][63])? - total, exact != 0))
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if mode >= MODES || !eligible(q, mode == 4) {
        return q.cur;
    }
    let Some((lead, stored)) = evidence(q) else {
        return q.cur;
    };
    let hidden = if stored { 0 } else { 5 };
    let admit = match mode {
        0 | 4 => lead > 2 + hidden,
        1 => lead > 2,
        2 => stored && lead > 2,
        3 => !stored && lead > 2 + hidden,
        _ => false,
    };
    if admit {
        q.p
    } else {
        q.cur
    }
}
