//! B09. Distinguish exact hits on overtaken alternatives from a missing key.
use super::case::Case;

pub const MODES: u8 = 5;

fn count(x: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as i64)
}

// B03 slow case. The gap narrows, but by less than half.
// Both U and W prefer General's first row over P. P uniquely wins the gain.
fn eligible(q: &Case<'_>) -> bool {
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
    if e <= 0 || e >= d || 2 * e <= d {
        return false;
    }
    let gain = |i: usize| i64::from(q.w[i]) - i64::from(q.u[i]);
    (0..n).all(|i| i == p || (q.v[i] < q.v[p] && gain(i) < gain(p) && (i == 0 || q.w[i] < q.w[p])))
}

fn supports(q: &Case<'_>, mode: u8) -> Option<bool> {
    let n = count(q.x[0][38])?;
    let m = count(q.x[0][62])?;
    if (n != 0 && n < 6) || m < 12 || m < n {
        return None;
    }
    let mut exact = 0;
    let mut suffix = 0;
    let mut earlier = false;
    for (i, row) in q.x.iter().enumerate() {
        let e = count(row[39])?;
        let s = count(row[63])?;
        if count(row[38])? != n || count(row[62])? != m || e > s || s > count(row[31])? {
            return None;
        }
        if e > 0 {
            if i == 0 || i == q.p {
                return Some(false);
            }
            // W ranks P above all third rows. Did U already do so?
            earlier |= q.u[i] < q.u[q.p];
        }
        exact += e;
        suffix += s;
    }
    if exact > n || suffix - exact > m - n {
        return None;
    }
    let group = match mode {
        0 | 3 => !earlier,
        1 => exact == 0,
        2 => exact > 0 && !earlier,
        4 => earlier,
        _ => false,
    };
    // E(P) is zero, so subtracting exact rows never changes P's support.
    let total = if mode == 3 { suffix } else { suffix - exact };
    let censored = if n == 0 { 5 } else { 0 };
    Some(group && 2 * count(q.x[q.p][63])? - total > 2 + censored)
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if mode < MODES && eligible(q) && supports(q, mode) == Some(true) {
        q.p
    } else {
        q.cur
    }
}
