// Standalone subset of C04 mode 2, evaluated directly on the frozen parent.
use super::case::Case;
pub const MODES: u8 = 5;

#[derive(Clone, Copy, Default)]
struct Vote {
    key: usize, // total in x, role and broad counts follow
    hits: u64,
    need: u64,
}

fn count(value: f32) -> Option<u64> {
    ((0.0..=16_777_216.0).contains(&value) && value.fract() == 0.0).then_some(value as u64)
}

fn profile(q: &Case<'_>, k: usize) -> Option<(u64, u64)> {
    let n = count(q.x[0][k])?;
    let a = count(q.x[0][k + 1])?;
    let b = count(q.x[q.p][k + 1])?;
    let cutoff = if k < 62 { 6 } else { 12 };
    if (n != 0 && n < cutoff) || n != count(q.x[q.p][k])? || a + b > n {
        return None;
    }
    Some((a, b))
}

fn enough(a: Vote, b: Vote) -> bool {
    a.hits >= a.need && b.hits >= b.need && a.hits.max(b.hits) >= a.need + b.need
}

fn pairs(votes: &[Vote; 3], mut ok: impl FnMut(usize, usize) -> bool) -> bool {
    (0..2).any(|i| (i + 1..3).any(|j| enough(votes[i], votes[j]) && ok(i, j)))
}

fn original(q: &Case<'_>) -> Option<[Vote; 3]> {
    let p = q.p;
    let n = q.x.len();
    if q.r1 != 0
        || q.r2 != 0
        || q.cur != 0
        || !(2..=12).contains(&n)
        || !(1..n).contains(&p)
        || q.w.len() != n
        || q.u.len() != n
        || q.v.len() != n
        || q.w[p] >= q.w[0]
        || (q.x[p][1] != 1.0 && q.x[p][1] != 2.0)
    {
        return None;
    }
    let pa = count(q.x[0][31])? + 1;
    let pb = count(q.x[p][31])? + 1;
    let mut votes = [Vote::default(); 3];
    for (j, vote) in votes.iter_mut().enumerate() {
        let mut key = 38 + 8 * j;
        let mut hit = profile(q, key)?;
        if hit == (0, 0) {
            key += 24;
            hit = profile(q, key)?;
        } else if j == 0 {
            return None;
        }
        let (a, b) = hit;
        if a >= pa || b >= pb || b * pa < a * pb {
            return None;
        }
        *vote = Vote {
            key,
            hits: b,
            need: a * pb / pa + 1,
        };
    }
    pairs(&votes, |_, _| true).then_some(votes)
}

// Require exact support if grammar already shifted toward the proposal.
pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if mode >= MODES {
        return q.cur;
    }
    let Some(votes) = original(q) else {
        return q.cur;
    };
    let lift = |j: usize| i64::from(q.w[j]) - i64::from(q.u[j]);
    let delta = lift(q.p) - lift(0);
    let check = match mode {
        1 => true,
        2 => delta < 0,
        _ => delta > 0,
    };
    let survives = !check
        || pairs(&votes, |i, j| {
            let a = votes[i].key < 62;
            let b = votes[j].key < 62;
            if mode == 3 {
                a || b
            } else {
                a && b
            }
        });
    if survives != (mode == 4) {
        q.p
    } else {
        q.cur
    }
}
