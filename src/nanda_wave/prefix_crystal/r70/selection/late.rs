//! Find the closest negative proposal. Never break ties or extend the first three.
//! Columns and role eligibility were prepared by the original observing code.
pub const FIRST: u8 = 34;
pub const LAST: u8 = 45;
pub fn contender(scores: &[i32], xs: &[[f32; 86]]) -> Option<usize> {
    let n = scores.len();
    if !(2..=12).contains(&n) || xs.len() != n || scores[0] != 0 || xs[0][1] != 0.0 {
        return None;
    }
    let mut at = 1;
    for i in 1..n {
        let rank = xs[i][1];
        if scores[i] >= 0
            || rank <= xs[i - 1][1]
            || !rank.is_finite()
            || !(1.0..12.0).contains(&rank)
            || rank.fract() != 0.0
        {
            return None;
        }
        if scores[i] > scores[at] {
            at = i
        }
    }
    if xs[at][1] > 2.0 || (1..n).any(|i| i != at && scores[i] == scores[at]) {
        None
    } else {
        Some(at)
    }
}
// The eligibility check is independent of the grammatical score.
pub fn reachable(late_row: bool, code: u8, at: f32) -> bool {
    let late_node = (FIRST..=LAST).contains(&code);
    (at == 1.0 || at == 2.0) && late_row == late_node
}
