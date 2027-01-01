//! B22. Separate neutral preference and the nearer residual on the B18.3 decisions.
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
        || q.v[p] >= 0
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
fn pair(q: &Case<'_>, counts: &[Stripe]) -> Option<([Bin; 12], i64, i64)> {
    for e in [0, 4, 8, 2, 1, 6, 5, 10, 9, 3, 7, 11] {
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
        return Some((rows, t, nx));
    }
    None
}

pub fn decide(q: &Case<'_>, counts: &[Stripe], mode: u8) -> usize {
    if !eligible(q, counts, mode) {
        return q.cur;
    }
    let p = q.p;
    let d = -i64::from(q.v[p]);
    let gap = |i: usize| i64::from(q.w[p]) - i64::from(q.w[i]);
    if (0..q.x.len()).any(|i| i != p && gap(i) <= d) {
        return q.cur;
    }
    let Some((rows, t, nx)) = pair(q, counts) else {
        return q.cur;
    };
    let [np, xp, _, jp] = rows[p];
    // Match B18.3 exactly before partitioning the directions.
    for (i, &[_, x, _, j]) in rows[..q.x.len()].iter().enumerate() {
        if i == p {
            continue;
        }
        let m = jp - 1 - j;
        let g = i128::from(gap(i));
        if m <= 0
            || (g - i128::from(d)) * i128::from(m) * i128::from(nx)
                <= g * i128::from(t) * i128::from(xp - x)
        {
            return q.cur;
        }
    }
    let [na, xa, _, ja] = rows[0];
    let (a, b) = (xa - ja, xp - jp);
    let z = b * (na + 1) - a * (np + 1);
    let allow = match mode {
        0 => q.u[p] > q.u[0] && z > 0,
        1 => q.u[p] > q.u[0] && z < 0,
        2 => q.u[p] < q.u[0] && z > 0,
        3 => q.u[p] < q.u[0] && z < 0,
        4 => a == 0 && b == 0,
        _ => false,
    };
    if allow {
        p
    } else {
        q.cur
    }
}
