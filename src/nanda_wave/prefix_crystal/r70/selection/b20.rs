//! B20. What if one supporting training observation had the wrong role?
use super::case::Case;
use super::joint::{Stripe, EDGES};

pub const MODES: u8 = 5;

fn eligible(q: &Case<'_>, counts: &[Stripe], mode: u8) -> bool {
    let (n, p) = (q.x.len(), q.p);
    if mode >= MODES
        || q.cur != 0
        || q.r1 != 0
        || q.r2 != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || counts.len() != n
        || q.v.len() != n
        || q.u.len() != n
        || q.w.len() != n
        || q.x[0][1] != 0.0
        || q.x[p][1] > 2.0
        || q.v[0] != 0
        || q.v[p] <= 0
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

fn count(value: f32) -> Option<i64> {
    ((0.0..16_777_216.0).contains(&value) && value.fract() == 0.0).then_some(value as i64)
}

// [role prior, nearer marginal, farther marginal, intersection].
type Bin = [i64; 4];

// Select by availability alone. Once chosen, no other edge can rescue a tie.
fn pair(q: &Case<'_>, counts: &[Stripe]) -> Option<[Bin; 12]> {
    for e in [0, 2, 1, 3] {
        let t = i64::from(counts[0][e][0]);
        if t == 0 {
            continue;
        }
        if !(4..16_777_216).contains(&t) {
            return None;
        }
        let (l, r) = EDGES[e];
        let (lx, ly) = (38 + 8 * l, 38 + 8 * r);
        let (kx, ky) = (if l < 3 { 6 } else { 12 }, if r < 3 { 6 } else { 12 });
        let (nx, ny) = (count(q.x[0][lx])?, count(q.x[0][ly])?);
        for (total, keep) in [(nx, kx), (ny, ky)] {
            if (total == 0 && t >= keep) || (total > 0 && total < keep.max(t)) {
                return None;
            }
        }
        if nx == 0 || ny == 0 {
            continue;
        }
        let mut rows = [[0; 4]; 12];
        let mut remaining = [t, nx - t, ny - t];
        for (k, row) in q.x.iter().enumerate() {
            let [total, hits, family] = counts[k][e];
            if i64::from(total) != t
                || hits > family
                || family > total
                || count(row[lx])? != nx
                || count(row[ly])? != ny
            {
                return None;
            }
            let n = count(row[31])?;
            let (x, y, j) = (count(row[lx + 1])?, count(row[ly + 1])?, i64::from(hits));
            let (dx, dy) = (x - j, y - j);
            if dx < 0 || dy < 0 || j + dx + dy > n {
                return None;
            }
            remaining[0] -= j;
            remaining[1] -= dx;
            remaining[2] -= dy;
            rows[k] = [n, x, y, j];
        }
        if remaining.iter().any(|&v| v < 0) {
            return None;
        }
        return Some(rows);
    }
    None
}

pub fn decide(q: &Case<'_>, counts: &[Stripe], mode: u8) -> usize {
    if !eligible(q, counts, mode) {
        return q.cur;
    }
    let p = q.p;
    let gain = |i: usize| i64::from(q.w[i]) - i64::from(q.u[i]);
    if gain(p) <= gain(0) {
        return q.cur;
    }
    let Some(rows) = pair(q, counts) else {
        return q.cur;
    };
    let [na, xa, ya, ja] = rows[0];
    let [np, xp, yp, jp] = rows[p];
    let (near, far) = ((xa - ja, xp - jp), (ya - ja, yp - jp));
    let positive = |(a, b): (i64, i64)| b * (na + 1) > a * (np + 1);
    // Keep the entire B16.3 gate in all five modes.
    if !positive((ja, jp - 1)) || !positive(near) || !positive(far) {
        return q.cur;
    }
    let stress_joint = matches!(mode, 0 | 1 | 4);
    let add = if stress_joint { 1 } else { 0 };
    if (0..q.x.len()).any(|i| i != p && rows[i][3] + add >= jp - 1) {
        return q.cur;
    }
    // Each counterfactual moves one P label to A in one cell only.
    let shift = if mode == 4 { 0 } else { 1 };
    let survives = |(a, b): (i64, i64)| (b - 1) * (na + 1 + shift) > (a + 1) * (np + 1 - shift);
    if (stress_joint && !survives((ja, jp)))
        || (matches!(mode, 0 | 2 | 4) && !survives(near))
        || (matches!(mode, 0 | 3 | 4) && !survives(far))
    {
        return q.cur;
    }
    p
}
