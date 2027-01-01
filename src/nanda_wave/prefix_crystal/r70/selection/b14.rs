//! B14. Test the order A>P in V, C>P in U and P>C in W.
use super::case::Case;

pub const MODES: u8 = 5;

// Recheck the negative offer independently of the dispatcher's routing.
fn late(q: &Case<'_>, mode: u8) -> bool {
    let n = q.x.len();
    let p = q.p;
    if mode >= MODES
        || q.cur != 0
        || q.r1 != 0
        || q.r2 != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || q.v.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.v[0] != 0
        || q.v[p] >= 0
        || q.x[0][1] != 0.0
        || q.x[p][1] > 2.0
    {
        return false;
    }
    (1..n).all(|i| {
        let rank = q.x[i][1];
        (1.0..=11.0).contains(&rank)
            && rank.fract() == 0.0
            && rank > q.x[i - 1][1]
            && (i == p || q.v[i] < q.v[p])
    })
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if !late(q, mode) || q.x.len() < 3 {
        return q.cur;
    }
    let p = q.p;
    let mut blocker = None;
    for i in 0..q.x.len() {
        if i != p && q.u[i] >= q.u[p] {
            if i == 0 || q.u[i] == q.u[p] || blocker.is_some() {
                return q.cur;
            }
            blocker = Some(i);
        }
    }
    let Some(c) = blocker else { return q.cur };
    let second = if mode == 1 { 0 } else { c };
    let gain = |i: usize| i64::from(q.w[i]) - i64::from(q.u[i]);
    let mut gain_wins = true;
    for i in 0..q.x.len() {
        if i == p {
            continue;
        }
        if i != second && q.w[i] >= q.w[second] {
            return q.cur;
        }
        gain_wins &= gain(p) > gain(i);
    }
    if gain_wins == (mode == 4) {
        return q.cur;
    }
    let d = -i64::from(q.v[p]);
    let distance = -i64::from(q.v[c]) - d;
    let gap = i64::from(q.w[p]) - i64::from(q.w[second]);
    let separated = if mode == 2 {
        distance < d
    } else {
        distance > d
    };
    let required = if mode == 3 { 0 } else { d };
    if separated && gap > required {
        p
    } else {
        q.cur
    }
}
