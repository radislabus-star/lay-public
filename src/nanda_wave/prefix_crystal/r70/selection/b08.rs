//! B08. An improvement in runner-up order, despite no change at the very top.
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

fn margin(q: &Case<'_>) -> Option<i64> {
    let n = count(q.x[0][38])?;
    if n < 6 {
        return None;
    }
    let mut total = 0;
    for row in q.x {
        let h = count(row[39])?;
        if count(row[38])? != n || h > count(row[31])? {
            return None;
        }
        total += h;
    }
    if total > n {
        return None;
    }
    Some(2 * count(q.x[q.p][39])? - total)
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if mode >= MODES || !eligible(q) {
        return q.cur;
    }
    let Some(lead) = margin(q) else { return q.cur };
    let Some(f) = count(q.x[q.p][33]) else {
        return q.cur;
    };
    if lead <= 2 || f == 1 || (lead > 2 + f.max(1)) != (mode == 4) {
        return q.cur;
    }
    // P is strictly second in W. Was P already strictly second in U?
    let rival = (1..q.u.len()).filter(|&i| i != q.p).map(|i| q.u[i]).max();
    let order = rival.map(|value| value.cmp(&q.u[q.p]));
    use std::cmp::Ordering::*;
    let admit = match mode {
        0 | 4 => matches!(order, Some(Greater | Equal)),
        1 => order == Some(Greater),
        2 => order == Some(Equal),
        3 => order.is_none() || order == Some(Less),
        _ => false,
    };
    if admit {
        q.p
    } else {
        q.cur
    }
}
