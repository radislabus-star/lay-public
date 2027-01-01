// Independent joint-context trial from Q73M r43.
use super::case::Case;
use super::joint::Stripe;
pub const MODES: u8 = 5;

fn eligible(q: &Case<'_>, counts: &[Stripe], mode: u8, negative: bool) -> bool {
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
        || q.v[p] == 0
        || (q.v[p] < 0) != negative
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
    let gap = |s: &[i32]| i64::from(s[p]) - i64::from(s[0]);
    !negative || ((0..n).all(|i| i == p || q.w[p] > q.w[i]) && gap(q.w) > gap(q.u))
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

fn single(q: &Case<'_>, pr: &Hits, key: usize) -> Option<Profile> {
    let k = 38 + 8 * key;
    let n = count(q.x[0][k])?;
    let cutoff = if key < 3 { 6 } else { 12 };
    if n > 0 && n < cutoff {
        return None;
    }
    let mut h = [0; 12];
    for (i, row) in q.x.iter().enumerate() {
        h[i] = count(row[k + 1])?;
        if count(row[k])? != n || h[i] >= pr[i] {
            return None;
        }
    }
    (h.iter().sum::<u64>() <= n).then_some(Profile { n, h })
}

fn contains(outer: Profile, inner: Profile) -> bool {
    let mut available = outer.n;
    if inner.n > outer.n {
        return false;
    }
    for (a, b) in outer.h.iter().zip(inner.h.iter()) {
        if a < b {
            return false;
        }
        available -= a - b;
    }
    inner.n <= available
}

fn leads(pr: &Hits, n: usize, target: usize, h: &Hits, remove: u64) -> bool {
    let own = h[target].saturating_sub(remove);
    (0..n).all(|i| i == target || own * pr[i] > h[i] * pr[target])
}

// Match C14's choice of a single key. An observed tie keeps the exact word.
fn far(q: &Case<'_>, pr: &Hits, k: usize) -> Option<(usize, Profile)> {
    let e = single(q, pr, k)?;
    if e.h[0] + e.h[q.p] != 0 {
        Some((0, e))
    } else {
        Some((1, single(q, pr, k + 3)?))
    }
}

fn admit(q: &Case<'_>, c: &[Stripe], mode: u8) -> Option<bool> {
    let n = q.x.len();
    let p = q.p;
    let la = count(q.x[0][8])?;
    let lb = count(q.x[p][8])?;
    let shape = if mode == 4 { lb == la } else { lb < la };
    if la == 0 || lb == 0 || !shape {
        return Some(false);
    }
    let pr = priors(q)?;
    let e = single(q, &pr, 0)?;
    let h = single(q, &pr, 3)?;
    if e.h[0] + e.h[p] != 0 || !contains(h, e) {
        return Some(false);
    }
    let mut residual = h.h;
    for (i, v) in residual.iter_mut().enumerate() {
        *v -= e.h[i];
    }
    let censored = if e.n == 0 { 5 } else { 0 };
    if !leads(&pr, n, p, &residual, censored) {
        return Some(false);
    }

    let (b, second) = far(q, &pr, 1)?;
    let (d, third) = far(q, &pr, 2)?;
    if second.n == 0 || third.n == 0 {
        return Some(false);
    }
    let ab = pair(c, &pr, 1 + 2 * b)?;
    let ac = pair(c, &pr, 5 + 2 * d)?;
    let bc = pair(c, &pr, 8 + b + 2 * d)?;
    let target = if mode == 3 { 0 } else { p };
    let mut common = h.h[target].min(second.h[target]).min(third.h[target]);
    for (j, left, right) in [(ab, h, second), (ac, h, third), (bc, second, third)] {
        if !contains(left, j) || !contains(right, j) {
            return None;
        }
        if mode != 3 && j.h[0] * pr[p] > j.h[p] * pr[0] {
            return Some(false);
        }
        // Every selected vertex is stored. A missing pair contributes only a cap.
        common = common.min(if j.n == 0 { 3 } else { j.h[target] });
    }
    let remove = if mode == 2 { 0 } else { common };
    let supported = |vertex: Profile, j: Profile| {
        j.n != 0 && leads(&pr, n, p, &vertex.h, 0) && leads(&pr, n, target, &j.h, remove)
    };
    let left = supported(second, ab);
    let right = supported(third, ac);
    Some(if mode == 1 {
        left && right
    } else {
        left || right
    })
}

pub fn decide(q: &Case<'_>, counts: &[Stripe], mode: u8) -> usize {
    if eligible(q, counts, mode, true) && admit(q, counts, mode) == Some(true) {
        q.p
    } else {
        q.cur
    }
}
