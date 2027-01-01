//! Manual confirmation modes over original General indices.

pub fn decide(
    len: usize,
    proposal: usize,
    neutral: usize,
    lift: usize,
    beats: bool,
    mode: u8,
) -> usize {
    if !(2..=12).contains(&len) || proposal == 0 || proposal >= len || neutral >= len || lift >= len
    {
        return 0;
    }
    let neutral_matches = proposal == neutral;
    let lift_matches = proposal == lift;
    let accepted = match mode {
        0 => neutral_matches,
        1 => neutral_matches || (lift_matches && beats),
        2 => neutral_matches || lift_matches,
        3 => lift_matches,
        4 => (neutral_matches || lift_matches) && beats,
        _ => false,
    };
    if accepted {
        proposal
    } else {
        0
    }
}
