//! Local eligible rows as in hand.rs. The true answer is visible to the scorer only.
pub struct Case<'a> {
    pub x: &'a [[f32; 86]],
    pub v: &'a [i32], // proposal, leader zero
    pub w: &'a [i32], // grammar
    pub u: &'a [i32], // neutral
    pub p: usize,     // index of a unique proposal, not zero
    pub r1: usize,    // baseline r01 decision
    pub r2: usize,    // base r02/D decision
    pub cur: usize,   // frozen parent of a trial
}
