//! Integer selection for the isolated Q73 experiment.

/// Keeps index zero unless an eligible alternative beats every other eligible
/// candidate by strictly more than `threshold`.
pub fn choose(eligible: &[bool], scores: &[i32], threshold: i32) -> usize {
    if scores.is_empty()
        || scores.len() > 12
        || eligible.len() != scores.len()
        || threshold < 0
        || !eligible[0]
    {
        return 0;
    }

    let mut best_index = 0;
    let mut best_score = scores[0];
    // The original seeds both slots. When an alternative takes the lead,
    // runner_up becomes the highest score among the other eligible candidates.
    let mut runner_up = best_score;
    for (index, (&allowed, &score)) in eligible.iter().zip(scores).enumerate().skip(1) {
        if !allowed {
            continue;
        }
        if score > best_score {
            runner_up = best_score;
            best_score = score;
            best_index = index;
        } else if score > runner_up {
            runner_up = score;
        }
    }

    let margin = i64::from(best_score) - i64::from(runner_up);
    if margin > i64::from(threshold) {
        best_index
    } else {
        0
    }
}
