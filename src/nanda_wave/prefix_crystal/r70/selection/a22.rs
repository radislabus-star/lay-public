use super::case::Case;
use super::joint::Stripe;

pub const MODES: u8 = 5;
type Row = [f32; 86];

fn count(x: f32) -> Option<u64> {
    ((0.0..16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as u64)
}

fn gain(q: &Case<'_>, i: usize) -> i64 {
    i64::from(q.w[i]) - i64::from(q.u[i])
}

fn eligible(q: &Case<'_>, counts: &[Stripe], mode: u8, late: bool) -> bool {
    let n = q.x.len();
    let p = q.p;
    if mode >= MODES
        || q.r1 != 0
        || q.r2 != 0
        || q.cur != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || counts.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.v.len() != n
        || q.v[0] != 0
        || q.v[p] == 0
        || (q.v[p] < 0) != late
        || q.x[0][1] != 0.0
        || q.x[p][1] > 2.0
        || (late && n < 3)
    {
        return false;
    }
    for (i, r) in q.x.iter().enumerate() {
        if i > 0
            && (!(1.0..=11.0).contains(&r[1])
                || r[1].fract() != 0.0
                || r[1] <= q.x[i - 1][1]
                || (i != p && q.v[i] >= q.v[p]))
        {
            return false;
        }
        if count(r[21]).is_none()
            || r[21] == 0.0
            || count(r[23]).is_none()
            || count(r[31]).is_none()
        {
            return false;
        }
        if late
            && i != p
            && (q.w[i] >= q.w[p]
                || gain(q, i) >= gain(q, p)
                || (i != 0 && i64::from(q.v[i]) >= 2 * i64::from(q.v[p])))
        {
            return false;
        }
    }
    true
}

fn same(a: &Row, b: &Row) -> bool {
    a[21] == b[21] && a[23] == b[23]
}

#[derive(Default)]
struct Bucket {
    h: [u64; 12],
    f: [u64; 12],
    rest: [u64; 12],
}

impl Bucket {
    fn check(mut self, q: &Case<'_>, n: u64) -> Option<Self> {
        let mut used = 0;
        for i in 0..q.x.len() {
            if self.h[i] > self.f[i] || self.f[i] > n || self.h[i] > count(q.x[i][31])? {
                return None;
            }
            let mut shown = 0;
            let mut first = true;
            for j in 0..q.x.len() {
                if same(&q.x[i], &q.x[j]) {
                    if self.f[i] != self.f[j] {
                        return None;
                    }
                    first &= j >= i;
                    shown += self.h[j];
                }
            }
            self.rest[i] = self.f[i].checked_sub(shown)?;
            if first {
                used += self.f[i];
            }
        }
        (used <= n).then_some(self)
    }

    fn wins(&self, q: &Case<'_>, remove: u64) -> bool {
        let p = q.p;
        let Some(h) = self.h[p].checked_sub(remove) else {
            return false;
        };
        let prior = q.x[p][31] as u64 + 1;
        (0..q.x.len()).all(|i| i == p || h * (q.x[i][31] as u64 + 1) > self.h[i] * prior)
    }
}

// One edge per decision. A blank role in a stored table is a measured
// absence, never permission to turn to a coarser table.
fn joint(q: &Case<'_>, counts: &[Stripe], base: usize) -> Option<Bucket> {
    for e in [base, base + 2, base + 1, base + 3] {
        let n = counts[0][e][0];
        let mut b = Bucket::default();
        for (i, r) in counts.iter().enumerate() {
            let [total, h, f] = r[e];
            if total != n || h > f || f > n {
                return None;
            }
            b.h[i] = u64::from(h);
            b.f[i] = u64::from(f);
        }
        if n == 0 {
            continue;
        }
        if n < 4 {
            return None;
        }
        return b.check(q, u64::from(n));
    }
    Some(Bucket::default())
}

fn only_slot(a: &Row, b: &Row) -> Option<usize> {
    if a[21] != b[21] || b[32] != 1.0 {
        return None;
    }
    let mut slot = None;
    for j in [23, 25, 27, 29] {
        let (x, y) = (count(a[j])?, count(b[j])?);
        if x != y {
            if slot.is_some() || x == 0 || y == 0 {
                return None;
            }
            slot = Some(j);
        }
    }
    slot
}

// Higher grammatical gain is relevant to the A/B decision only when
// the higher-gain forms agree on the changed coordinate. Inspect every
// such form, including tied maxima, without choosing one by rank.
fn effect(q: &Case<'_>, counts: &[Stripe], mode: u8) -> Option<bool> {
    let p = q.p;
    let axis = only_slot(&q.x[0], &q.x[p])?;
    if q.w[p] <= q.w[0] {
        return Some(false);
    }
    let mut third = false;
    let (mut a, mut b, mut other) = (false, false, false);
    for (i, r) in q.x.iter().enumerate() {
        if gain(q, i) <= gain(q, p) {
            continue;
        }
        third |= i != 0;
        count(r[axis])?;
        if r[21] != q.x[0][21] {
            return None;
        }
        if r[axis] == q.x[0][axis] {
            a = true;
        } else if r[axis] == q.x[p][axis] {
            b = true;
        } else {
            other = true;
        }
    }
    if !third {
        return Some(false);
    }
    let z = joint(q, counts, 0)?;
    if !z.wins(q, 0) || (0..q.x.len()).any(|i| i != p && z.h[i] >= z.h[p]) {
        return Some(false);
    }
    Some(match mode {
        0 => b && !a && !other,
        1 => a && !b && !other,
        2 => a && b,
        3 => b && !a && other,
        _ => true,
    })
}

pub fn decide(q: &Case<'_>, counts: &[Stripe], mode: u8) -> usize {
    if eligible(q, counts, mode, false) && effect(q, counts, mode) == Some(true) {
        q.p
    } else {
        q.cur
    }
}
