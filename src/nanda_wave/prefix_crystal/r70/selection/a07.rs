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

fn count(v: f32) -> Option<u64> {
    ((0.0..16_777_216.0).contains(&v) && v.fract() == 0.0).then_some(v as u64)
}

fn read(a: &Row, b: &Row, col: usize) -> Option<(u64, u64, u64, u64)> {
    let n = count(a[col])?;
    let (ha, hb) = (count(a[col + 1])?, count(b[col + 1])?);
    let (fa, fb) = (count(a[col + 2])?, count(b[col + 2])?);
    let threshold = if col == 38 { 6 } else { 12 };
    if n != count(b[col])?
        || (n != 0 && n < threshold)
        || ha > fa
        || hb > fb
        || fa + fb > n
        || ha > count(a[31])?
        || hb > count(b[31])?
    {
        return None;
    }
    Some((ha, hb, fa, fb))
}

// A07. A stored suffix includes the exact word. Compare only the residual
// counts in the second test, and keep missing keys separate from ties.
fn contrast(a: &Row, b: &Row, mode: u8) -> Option<bool> {
    let dim = count(b[32])?;
    if !(1..=6).contains(&dim)
        || (dim == 1) != (mode == 4)
        || count(a[21])? == 0
        || count(a[21])? != count(b[21])?
        || count(a[23])? == 0
        || count(b[23])? == 0
        || a[23] == b[23]
    {
        return None;
    }
    let (ha, hb, fa, fb) = read(a, b, 38)?;
    if hb <= ha || hb * (count(a[31])? + 1) <= ha * (count(b[31])? + 1) || ha * fb <= hb * fa {
        return Some(false);
    }
    let (sa, sb, ga, gb) = read(a, b, 62)?;
    let total = count(a[62])?;
    if total == 0 {
        // A stored word requires at least six observations. Its suffix
        // can be absent only when the word total is still below twelve.
        if count(a[38])? >= 12 {
            return None;
        }
        return Some(mode == 3);
    }
    let nr = total.checked_sub(count(a[38])?)?;
    let (xa, xb) = (sa.checked_sub(ha)?, sb.checked_sub(hb)?);
    let (ya, yb) = (ga.checked_sub(fa)?, gb.checked_sub(fb)?);
    if xa > ya || xb > yb || ya + yb > nr {
        return None;
    }
    if ya == 0 || yb == 0 {
        return Some(mode == 3);
    }
    // Products remain below 2^48. The denominators are disjoint families.
    Some(match mode {
        0 | 4 => xa * yb > xb * ya,
        1 => xa * yb < xb * ya,
        2 => xa * yb == xb * ya,
        _ => false,
    })
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if eligible(q, mode) && contrast(&q.x[0], &q.x[q.p], mode) == Some(true) {
        0
    } else {
        q.cur
    }
}
