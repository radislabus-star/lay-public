//! B07. An actual change in grammatical preference on a retained r01 move.
use super::case::Case;

pub const MODES: u8 = 5;

fn count(x: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as i64)
}

// A missing suffix profile is not a measured zero. With a stored profile
// both a nonzero tie and absence of pair hits give no directional advantage.
fn evidence(a: &[f32; 86], b: &[f32; 86]) -> Option<(i64, i64)> {
    let exact = count(a[38])?;
    let suffix = count(a[62])?;
    if (exact != 0 && exact < 6)
        || suffix < 12
        || exact > suffix
        || count(b[38])? != exact
        || count(b[62])? != suffix
        || count(a[39])? != 0
        || count(b[39])? != 0
    {
        return None;
    }
    let (ha, hb) = (count(a[63])?, count(b[63])?);
    let (na, nb) = (count(a[31])?, count(b[31])?);
    if ha + hb > suffix - exact || ha > na || hb > nb {
        return None;
    }
    // Products stay below 2^48. Removing a hit of P costs exactly na+1.
    Some((hb * (na + 1) - ha * (nb + 1), na + 1))
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    let p = q.p;
    let n = q.x.len();
    if mode >= MODES
        || q.cur != p
        || q.r1 != p
        || q.r2 != p
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || q.v.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.v[0] != 0
        || q.x[0][1] != 0.0
    {
        return q.cur;
    }
    let at = q.x[p][1];
    if !(at == 1.0 || at == 2.0) || at < p as f32 {
        return q.cur;
    }
    for i in 0..n {
        if (i != p && (q.v[i] >= q.v[p] || q.u[i] >= q.u[p])) || (i != 0 && q.w[i] >= q.w[0]) {
            return q.cur;
        }
    }
    let Some((sign, unit)) = evidence(&q.x[0], &q.x[p]) else {
        return q.cur;
    };
    let old = i64::from(q.u[p]) - i64::from(q.u[0]);
    let new = i64::from(q.w[0]) - i64::from(q.w[p]);
    let cancel = match mode {
        0 => new > old && sign == 0,
        1 => sign == 0,
        2 => new < old && sign == 0,
        3 => new > old && sign > 0 && sign <= unit,
        4 => new > old && sign > unit,
        _ => false,
    };
    if cancel {
        0
    } else {
        q.cur
    }
}
