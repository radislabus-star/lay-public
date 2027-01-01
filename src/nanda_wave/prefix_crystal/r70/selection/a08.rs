use super::case::Case;

pub const MODES: u8 = 5;
type Row = [f32; 86];

// Only revisit accepted moves within the original General top three.
fn eligible(q: &Case<'_>, mode: u8) -> bool {
    let n = q.x.len();
    let p = q.p;
    mode < MODES
        && (2..=12).contains(&n)
        && (1..n).contains(&p)
        && q.r1 == p
        && q.cur == p
        && q.v.len() == n
        && q.w.len() == n
        && q.u.len() == n
        && q.x[0][1] == 0.0
        && (q.x[p][1] == 1.0 || q.x[p][1] == 2.0)
        && q.x[p][1] >= p as f32
        && (0.0..=1.0).contains(&q.x[0][12])
        && (0.0..=1.0).contains(&q.x[p][12])
        && q.x[0][12] > q.x[p][12]
}

fn unique(scores: &[i32], i: usize) -> bool {
    scores
        .iter()
        .enumerate()
        .all(|(j, &s)| j == i || scores[i] > s)
}

fn count(v: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&v) && v.fract() == 0.0).then_some(v as i64)
}

fn nearer_b(b: &Row, c: &Row) -> Option<bool> {
    let (nb, nc) = (count(b[31])?, count(c[31])?);
    for k in [38, 62] {
        let n = count(b[k])?;
        let (hb, hc) = (count(b[k + 1])?, count(c[k + 1])?);
        if n != count(c[k])? || hb + hc > n || hb > nb || hc > nc {
            return None;
        }
        if hb + hc > 0 {
            return Some(hb * (nc + 1) > hc * (nb + 1));
        }
    }
    Some(false)
}

// A08 reproduces the primary A05 domain before testing the order of B and C.
pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if !eligible(q, mode) || q.x.len() < 3 {
        return q.cur;
    }
    let p = q.p;
    let (a, b) = (&q.x[0], &q.x[p]);
    if b[32] != 1.0
        || !(1.0..=255.0).contains(&a[8])
        || a[8].fract() != 0.0
        || a[8] != b[8]
        || q.v[0] != 0
        || !unique(q.v, p)
        || !unique(q.u, p)
        || !unique(q.w, 0)
    {
        return q.cur;
    }
    let half = |j: usize| i64::from(q.w[j]) + i64::from(q.u[j]);
    if (1..q.x.len()).any(|j| half(j) >= half(0)) {
        return q.cur;
    }
    let others = (1..q.x.len()).filter(|&j| j != p);
    let Some(c) = others.clone().max_by_key(|&j| q.v[j]) else {
        return q.cur;
    };
    if others.clone().any(|j| j != c && q.v[j] == q.v[c])
        || i64::from(q.v[p]) >= 2 * i64::from(q.v[c])
    {
        return q.cur;
    }
    let restore = match mode {
        0 => half(p) > half(c),
        1 => half(p) < half(c),
        2 => q.w[p] > q.w[c],
        3 => nearer_b(b, &q.x[c]) == Some(true),
        4 => others.clone().all(|i| half(p) > half(i)),
        _ => false,
    };
    if restore {
        0
    } else {
        q.cur
    }
}
