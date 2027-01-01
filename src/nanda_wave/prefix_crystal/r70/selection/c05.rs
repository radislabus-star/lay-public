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

// A supported pair can hide a different winner in the full group.
// A role and its containing broad class are never summed.
fn conflicts(q: &Case<'_>, votes: [Vote; 3], mode: u8) -> Option<bool> {
    let p = q.p;
    let pb = count(q.x[p][31])? + 1;
    let mut seen = 0u16;
    let mut repeated = false;
    let mut contested = 0;
    let mut absolute_a = false;
    let mut absolute_b = false;
    for vote in votes {
        if vote.hits < vote.need {
            continue;
        }
        let k = vote.key;
        let a = count(q.x[0][k + 1])?;
        let wa = count(q.x[0][k + 2])?;
        let wb = count(q.x[p][k + 2])?;
        if wa < a || wb < vote.hits || wa > count(q.x[0][k])? || wb > count(q.x[0][k])? {
            return None;
        }
        absolute_a |= a > vote.hits && wa > wb;
        absolute_b |= a < vote.hits && wa < wb;
        let mut rivals = 0u16;
        for (i, row) in q.x.iter().enumerate().skip(1) {
            if i == p {
                continue;
            }
            let h = count(row[k + 1])?;
            let prior = count(row[31])? + 1;
            if h >= prior || h > count(q.x[0][k])? {
                return None;
            }
            if h * pb > vote.hits * prior {
                rivals |= 1u16 << i;
            }
        }
        repeated |= (seen & rivals) != 0;
        seen |= rivals;
        if rivals != 0 {
            contested += 1;
        }
    }
    let opposite = absolute_a && absolute_b;
    Some(match mode {
        1 => repeated,
        2 => opposite,
        4 => contested >= 2 || opposite,
        _ => repeated || opposite,
    })
}

pub fn decide(q: &Case<'_>, mode: u8) -> usize {
    if mode >= MODES {
        return q.cur;
    }
    let Some(votes) = original(q) else {
        return q.cur;
    };
    if conflicts(q, votes, mode) == Some(mode == 3) {
        q.p
    } else {
        q.cur
    }
}
