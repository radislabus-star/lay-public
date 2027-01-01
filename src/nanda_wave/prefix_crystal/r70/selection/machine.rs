//! No target, token, corpus or item ID in the interface to a candidate.
use super::case::Case;
pub fn apply(q: &Case<'_>, code: u8, mode: u8) -> Result<usize, String> {
    if q.p == 0
        || q.p >= q.x.len()
        || q.x.len() > 12
        || q.x.len() != q.v.len()
        || q.u.len() != q.x.len()
        || q.w.len() != q.x.len()
        || ![0, q.p].contains(&q.cur)
        || ![0, q.p].contains(&q.r1)
        || ![0, q.p].contains(&q.r2)
    {
        return Err("illegal group".into());
    }
    let at = q.x[q.p][1];
    if !(1.0..=11.0).contains(&at) || at.fract() != 0.0 {
        return Err("invalid original rank".into());
    }
    if at > 2.0 {
        return Ok(q.cur);
    }
    let pick = super::dispatch::call(q, code, mode)?;
    if pick != 0 && pick != q.p {
        return Err("illegal retarget".into());
    }
    Ok(pick)
}
pub fn program(
    q: &mut Case<'_>,
    commands: &[[u8; 2]],
    counts: &[super::joint::Stripe],
) -> Result<usize, String> {
    for &[code, mode] in commands {
        let at = q.x.get(q.p).ok_or("missing proposal")?[1];
        let score = *q.v.get(q.p).ok_or("missing score")?;
        if q.p == 0 || score == 0 || !(1.0..=11.0).contains(&at) || at.fract() != 0.0 {
            return Err("bad proposal".into());
        }
        if (super::joint::FIRST..=super::joint::LAST).contains(&code) {
            if at > 2.0 || q.cur != 0 || q.r1 != 0 || q.r2 != 0 {
                continue;
            }
            if counts.len() != q.x.len() {
                return Err("joint lengths".into());
            }
            let hit = super::dispatch::call_joint(q, counts, code, mode)?;
            if hit != 0 && hit != q.p {
                return Err("invalid return".into());
            }
            q.cur = hit;
        } else if super::late::reachable(score < 0, code, at) {
            q.cur = apply(q, code, mode)?;
        }
    }
    Ok(q.cur)
}
