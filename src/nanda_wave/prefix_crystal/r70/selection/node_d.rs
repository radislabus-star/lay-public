//! Q73M, branch D. One lookup per confirmed change. The truth table lives in the capsule.
use super::direction74;

pub const PROGRAM: u32 = (1 << 15) | (1 << 23) | (1 << 31);

#[inline]
pub fn index(strong: bool, not_longer: bool, near: bool, alone: bool, isolated: bool) -> u32 {
    u32::from(strong)
        | (u32::from(not_longer) << 1)
        | (u32::from(near) << 2)
        | (u32::from(alone) << 3)
        | (u32::from(isolated) << 4)
}
#[inline]
pub fn accepts(program: u32, state: u32) -> bool {
    state < 32 && (program >> state) & 1 != 0
}

pub fn protect(first: &[f32; 86], rival: &[f32; 86], program: u32) -> bool {
    if !direction74::protect(first, rival) || rival[8] > first[8] {
        return false;
    }
    let pressure = first[7];
    if !(0.0..=1.0).contains(&pressure) || first[7] != rival[7] {
        return false;
    }
    let isolated = first[12] - pressure >= 0.5;
    let alone = (1..=2).all(|offset| direction74::direction(first, rival, offset) <= 0);
    accepts(program, index(true, true, true, alone, isolated))
}
