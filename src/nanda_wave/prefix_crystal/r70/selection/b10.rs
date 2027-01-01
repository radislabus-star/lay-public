//! B10. Full-order stability of a grammatical reversal on a retained proposal.
use super::case::Case;

pub const MODES: u8 = 5;

fn count(x: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as i64)
}

fn signal(a: &[f32; 86], p: &[f32; 86], direct: bool) -> Option<bool> {
    let n = count(a[38])?;
    if n != count(p[38])? || (n != 0 && n < 6) {
        return None;
    }
    let (ea, ep) = (count(a[39])?, count(p[39])?);
    let (ha, hp, total) = if direct {
        (ea, ep, n)
    } else {
        if ea + ep != 0 {
            return Some(false);
        }
        let m = count(a[62])?;
        if m != count(p[62])? || m < 12 || m < n {
            return None;
        }
        (count(a[63])?, count(p[63])?, m - n)
    };
    let (na, np) = (count(a[31])?, count(p[31])?);
    if ha + hp > total || ha > na || hp > np {
        return None;
    }
    // A positive margin for P survives dropping one supporting observation.
    Some((hp - 1) * (na + 1) > ha * (np + 1))
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    let n = q.x.len();
    let p = q.p;
    if mode >= MODES
        || q.cur != p
        || q.r1 != p
        || q.r2 != p
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || q.v.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.x[0][1] != 0.0
        || q.v[0] != 0
    {
        return q.cur;
    }
    let at = q.x[p][1];
    if !(at == 1.0 || at == 2.0) || at < p as f32 {
        return q.cur;
    }
    let mid = |i: usize| i64::from(q.u[i]) + i64::from(q.w[i]);
    let mut original = true;
    let mut proposal = true;
    for i in 0..n {
        if (i != p && (q.v[i] >= q.v[p] || q.u[i] >= q.u[p])) || (i != 0 && q.w[i] >= q.w[0]) {
            return q.cur;
        }
        original &= i == 0 || mid(0) > mid(i);
        proposal &= i == p || mid(p) > mid(i);
    }
    let reverse = match mode {
        0 | 4 => original,
        1 => mid(0) > mid(p),
        2 => mid(0) > mid(p) && !original,
        3 => proposal,
        _ => false,
    };
    if reverse && signal(&q.x[0], &q.x[p], mode == 4) == Some(true) {
        0
    } else {
        q.cur
    }
}
