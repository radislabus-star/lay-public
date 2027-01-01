// Q73M r03 A. Restore only an r01 promotion vetoed by D.
use super::case::Case;

pub const MODES: u8 = 5;
const PRIOR: usize = 31;
type Row = [f32; 86];

fn count(x: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as i64)
}

fn hits(a: &Row, b: &Row, j: usize, na: i64, nb: i64) -> Option<(i64, i64)> {
    let c = 38 + 8 * j;
    let n = count(a[c])?;
    let ha = count(a[c + 1])?;
    let hb = count(b[c + 1])?;
    (n == count(b[c])? && ha + hb <= n && ha <= na && hb <= nb).then_some((ha, hb))
}

// A positive-mass tie is not silence and must never consult the suffix.
fn vote(a: &Row, b: &Row, j: usize, na: i64, nb: i64) -> Option<(i64, bool)> {
    let (ha, hb) = match hits(a, b, j, na, nb)? {
        (0, 0) => hits(a, b, j + 3, na, nb)?,
        pair => pair,
    };
    Some((hb * (na + 1) - ha * (nb + 1), ha + hb == 0))
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    let p = q.p;
    if mode >= MODES
        || p == 0
        || p >= q.x.len()
        || p >= q.w.len()
        || p >= q.u.len()
        || q.r1 != p
        || q.r2 != 0
        || q.cur != 0
    {
        return q.cur;
    }
    let (a, b) = (&q.x[0], &q.x[p]);
    if (b[1] != 1.0 && b[1] != 2.0) || q.w[p] <= q.w[0] {
        return q.cur;
    }
    let (Some(la), Some(lb), Some(na), Some(nb)) =
        (count(a[8]), count(b[8]), count(a[PRIOR]), count(b[PRIOR]))
    else {
        return q.cur;
    };
    if lb == 0 || (if mode == 4 { lb != la } else { lb >= la }) {
        return q.cur;
    }
    let Some((near, _)) = vote(a, b, 0, na, nb) else {
        return q.cur;
    };
    if near <= 0 || (near > na + 1) == (mode == 2) {
        return q.cur;
    }
    let (Some((d1, silent1)), Some((d2, silent2))) = (vote(a, b, 1, na, nb), vote(a, b, 2, na, nb))
    else {
        return q.cur;
    };
    let conflict = d1 <= 0 && d2 <= 0 && (d1 < 0 || d2 < 0);
    let far_ok = if mode == 1 {
        silent1 && silent2
    } else {
        conflict
    };
    let gain = (i64::from(q.w[p]) - i64::from(q.w[0])) - (i64::from(q.u[p]) - i64::from(q.u[0]));
    let grammar_ok = if mode == 3 { gain < 0 } else { gain > 0 };
    if far_ok && grammar_ok {
        p
    } else {
        q.cur
    }
}
