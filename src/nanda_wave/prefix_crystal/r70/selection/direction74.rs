//! Integer sign of the paired witness used by `strong_near_rev`.
//!
//! The feature indexes match compact_profile's Q73 columns. With exact
//! role hits a and b, the denominator in controlP74 is positive and the
//! sign is that of b*(prior_first+1) minus a*(prior_other+1). The first
//! three slots use the corresponding ending slot only at zero pair mass.
//! Invalid evidence has sign zero, which leaves the r01 decision in place.

use std::cmp::Ordering;

const RELATIVE: usize = 12;
const PRIOR: usize = 31;
const CONTEXT: usize = 38;
const STRIDE: usize = 8;
const DISTANCES: usize = 3;
const INEXACT_FROM: f32 = 16_777_216.0;

fn count(value: f32) -> Option<u64> {
    // At 2^24, a feature can already be the rounded encoding of a distinct u32.
    if (0.0..INEXACT_FROM).contains(&value) && value.fract() == 0.0 {
        Some(value as u64)
    } else {
        None
    }
}

fn pair(
    first: &[f32; 86],
    other: &[f32; 86],
    slot: usize,
    prior: (u64, u64),
) -> Option<(u64, u64)> {
    let base = CONTEXT + STRIDE * slot;
    let total = count(first[base])?;
    let other_total = count(other[base])?;
    let a = count(first[base + 1])?;
    let b = count(other[base + 1])?;
    // The total belongs to the shared key. Exact roles in a group are distinct.
    if total != other_total || a + b > total || a > prior.0 || b > prior.1 {
        return None;
    }
    Some((a, b))
}

/// Return +1 for support of `other`, -1 for support of `first`, and 0 for
/// a tie, unavailable evidence, or invalid data. `offset` is a distance 0..=2.
pub fn direction(first: &[f32; 86], other: &[f32; 86], offset: usize) -> i8 {
    if offset >= DISTANCES {
        return 0;
    }
    let (Some(prior_first), Some(prior_other)) = (count(first[PRIOR]), count(other[PRIOR])) else {
        return 0;
    };
    let prior = (prior_first, prior_other);
    let Some(mut hits) = pair(first, other, offset, prior) else {
        return 0;
    };
    if hits == (0, 0) {
        let Some(ending) = pair(first, other, offset + DISTANCES, prior) else {
            return 0;
        };
        hits = ending;
    }
    let (a, b) = hits;
    // Exact-count validation bounds each product below 2^48.
    match (b * (prior_first + 1)).cmp(&(a * (prior_other + 1))) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Keep the input leader when its f32 relative lead is at least 0.5 and
/// the paired witness at the nearest position points toward the challenger.
pub fn protect(first: &[f32; 86], other: &[f32; 86]) -> bool {
    let a = first[RELATIVE];
    let b = other[RELATIVE];
    (0.0_f32..=1.0).contains(&a)
        && (0.0_f32..=1.0).contains(&b)
        && a - b >= 0.5_f32
        && direction(first, other, 0) > 0
}
