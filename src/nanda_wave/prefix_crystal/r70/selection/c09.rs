// Standalone Q73M trial on the frozen r23 parent.
use super::case::Case;
pub const MODES: u8 = 5;

fn count(x: f32) -> Option<u64> {
    ((0.0..=16_777_216.0).contains(&x) && x.fract() == 0.0).then_some(x as u64)
}

fn eligible(q: &Case<'_>, mode: u8) -> bool {
    let n = q.x.len();
    let p = q.p;
    mode < MODES
        && q.r1 == 0
        && q.r2 == 0
        && q.cur == 0
        && (2..=12).contains(&n)
        && (1..n).contains(&p)
        && q.w.len() == n
        && q.u.len() == n
        && q.v.len() == n
        && q.w[p] < q.w[0]
        && q.x[0][1] == 0.0
        && (q.x[p][1] == 1.0 || q.x[p][1] == 2.0)
        && q.x[p][1] >= p as f32
        && (0..n).all(|i| i == p || q.v[p] > q.v[i])
}

// Pick at most one profile per distance, including supported ties.
fn profile(q: &Case<'_>, j: usize) -> Option<(usize, u64, u64, u64)> {
    for k in [38 + 8 * j, 62 + 8 * j] {
        let n = count(q.x[0][k])?;
        let a = count(q.x[0][k + 1])?;
        let b = count(q.x[q.p][k + 1])?;
        let minimum = if k < 62 { 6 } else { 12 };
        if (n != 0 && n < minimum) || n != count(q.x[q.p][k])? || a + b > n {
            return None;
        }
        if k >= 62 || a + b != 0 {
            return Some((k, n, a, b));
        }
    }
    None
}

// Test the nearest suffix alone when B is shorter than A. No future length.
fn allow(q: &Case<'_>, mode: u8) -> Option<bool> {
    let la = count(q.x[0][8])?;
    let lb = count(q.x[q.p][8])?;
    let shape = match mode {
        3 => lb == la,
        4 => lb > la,
        _ => lb < la,
    };
    if la == 0 || lb == 0 || !shape {
        return Some(false);
    }
    let (k, _, a, b) = profile(q, 0)?;
    if (k < 62) != (mode == 1) {
        return Some(false);
    }
    let pa = count(q.x[0][31])? + 1;
    let pb = count(q.x[q.p][31])? + 1;
    if a >= pa || b >= pb {
        return None;
    }
    Some(if mode == 2 {
        b * pa < a * pb
    } else {
        b * pa > a * pb
    })
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if eligible(q, mode) && allow(q, mode) == Some(true) {
        q.p
    } else {
        q.cur
    }
}
