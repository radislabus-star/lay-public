// Independent joint-context trial on the frozen Q73M parent after r59.
use super::case::Case;
use super::joint::Stripe;
pub const MODES: u8 = 5;

fn eligible(q: &Case<'_>, counts: &[Stripe], mode: u8) -> bool {
    let n = q.x.len();
    let p = q.p;
    if mode >= MODES
        || q.cur != 0
        || q.r1 != 0
        || q.r2 != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || counts.len() != n
        || q.v.len() != n
        || q.w.len() != n
        || q.u.len() != n
        || q.v[0] != 0
        || q.v[p] <= 0
        || q.x[0][1] != 0.0
        || q.x[p][1] > 2.0
    {
        return false;
    }
    for i in 1..n {
        let rank = q.x[i][1];
        if !(1.0..12.0).contains(&rank)
            || rank.fract() != 0.0
            || rank <= q.x[i - 1][1]
            || (i != p && q.v[i] >= q.v[p])
        {
            return false;
        }
    }
    true
}

type Hits = [u64; 12];

#[derive(Clone, Copy)]
struct Profile {
    n: u64,
    h: Hits,
}

fn count(value: f32) -> Option<u64> {
    ((0.0..=16_777_216.0).contains(&value) && value.fract() == 0.0).then_some(value as u64)
}

fn priors(q: &Case<'_>) -> Option<Hits> {
    let mut pr = [0; 12];
    for (i, row) in q.x.iter().enumerate() {
        pr[i] = count(row[31])? + 1;
    }
    Some(pr)
}

fn pair(c: &[Stripe], pr: &Hits, edge: usize) -> Option<Profile> {
    let n = u64::from(c[0][edge][0]);
    if n > 0 && n < 4 {
        return None;
    }
    let mut h = [0; 12];
    for (i, row) in c.iter().enumerate() {
        let [total, role, family] = row[edge];
        h[i] = u64::from(role);
        if u64::from(total) != n || role > family || family > total || h[i] >= pr[i] {
            return None;
        }
    }
    (h.iter().sum::<u64>() <= n).then_some(Profile { n, h })
}

// As in C19: the nearest suffix pair favors A. Use the same third
// key in both remaining pairs, choosing its resolution before comparing hits.
fn conflict(c: &[Stripe], pr: &Hits, p: usize) -> Option<[Profile; 3]> {
    let ab = pair(c, pr, 3)?;
    if ab.h[0] * pr[p] <= ab.h[p] * pr[0] {
        return None;
    }
    let k = if c[0][5][0] != 0 && c[0][9][0] != 0 {
        5
    } else {
        7
    };
    let ac = pair(c, pr, k)?;
    let bc = pair(c, pr, k + 4)?;
    if ac.n == 0 || bc.n == 0 {
        return None;
    }
    Some([ab, ac, bc])
}

// Both residuals must beat A and no third role may object on both sides.
fn core(q: &Case<'_>, pr: &Hits, [ab, ac, bc]: [Profile; 3]) -> bool {
    let p = q.p;
    let overlap = ab.h[p].min(ac.h[p]).min(bc.h[p]);
    let beats = |j: Profile, i: usize| (j.h[p] - overlap) * pr[i] > j.h[i] * pr[p];
    beats(ac, 0) && beats(bc, 0) && (1..q.x.len()).all(|i| i == p || beats(ac, i) || beats(bc, i))
}

fn admit(q: &Case<'_>, c: &[Stripe], mode: u8) -> Option<bool> {
    let p = q.p;
    let pr = priors(q)?;
    let arms = conflict(c, &pr, p)?;
    if !core(q, &pr, arms) {
        return Some(false);
    }
    let d = arms[0];
    let z = pair(c, &pr, 0)?;
    let x = pair(c, &pr, 1)?;
    let y = pair(c, &pr, 2)?;
    let known = [z, x, y];
    let echoed = known.iter().any(|j| j.h[0] * pr[p] > j.h[p] * pr[0]);
    match mode {
        0 => return Some(!echoed),
        1 => return Some(echoed),
        4 => return Some(known.iter().all(|j| j.h[0] + j.h[p] == 0)),
        _ => {}
    }
    if x.n == 0 || y.n == 0 {
        return Some(false);
    }
    // X and Y intersect on Z. A missing Z is censored at three observations.
    let union = |i: usize| -> Option<(u64, u64)> {
        let sum = x.h[i] + y.h[i];
        let lo_z = sum.saturating_sub(d.h[i]);
        let hi_z = x.h[i].min(y.h[i]);
        let (lo, hi) = if z.n > 0 {
            if !(lo_z..=hi_z).contains(&z.h[i]) {
                return None;
            }
            (z.h[i], z.h[i])
        } else {
            (lo_z, hi_z.min(3))
        };
        if lo > hi {
            return None;
        }
        Some((sum - hi, sum - lo))
    };
    let (a_min, a_max) = union(0)?;
    let (b_min, b_max) = union(p)?;
    Some(if mode == 2 {
        a_min * pr[p] > b_max * pr[0]
    } else {
        !echoed && b_min * pr[0] > a_max * pr[p]
    })
}

pub fn decide(q: &Case<'_>, counts: &[Stripe], mode: u8) -> usize {
    if eligible(q, counts, mode) && admit(q, counts, mode) == Some(true) {
        q.p
    } else {
        q.cur
    }
}
