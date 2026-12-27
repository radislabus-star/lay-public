//! Deleted interpolation at the join. A seen token is held out once, and
//! both the empirical and the productive channel must predict it. No labels
//! from the evaluation panel are used to choose the interpolation.
use super::{readout::RootIndex, Morphology, Relations};

#[derive(Clone, Copy)]
struct Coefficients {
    observed: f32,
    general: f32,
}

pub(super) struct Productivity {
    mix: Vec<Coefficients>,
    pub conditional: super::centres::Rows,
}

/// The concave objective has one root in (0,1). A unit pseudocount at
/// each end prevents tiny roles from completely disabling either channel.
fn fraction(examples: &[(f64, f64, f64)]) -> f64 {
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let w = (lo + hi) * 0.5;
        let mut slope = 1. / w - 1. / (1. - w);
        for &(observed, general, n) in examples {
            let denominator = (1. - w) * observed + w * general;
            if denominator > 0. {
                slope += n * (general - observed) / denominator;
            }
        }
        if slope > 0. {
            lo = w;
        } else {
            hi = w;
        }
    }
    (lo + hi) * 0.5
}

impl Productivity {
    pub fn fit(
        m: &Morphology<'_>,
        r: &Relations<'_>,
        slots: &[Option<usize>],
        roots: &RootIndex,
    ) -> Self {
        let mut masses = vec![0u64; r.tags.len()];
        let groups = r.cluster_count();
        let mut class_mass = vec![0u64; r.tags.len() * groups];
        // Different readings and duplicate bindings do not increase the
        // prior mass of a lemma in a slot.
        let stride = (r.lemmas.len() + roots.unseen).div_ceil(64);
        {
            let mut marked = vec![0u64; stride * r.tags.len()];
            let mut add = |id: usize, t: usize| {
                let cell = &mut marked[t * stride + id / 64];
                let flag = 1u64 << (id % 64);
                if *cell & flag == 0 {
                    *cell |= flag;
                    let (cluster, mass) = if id < r.lemmas.len() {
                        (r.lemmas.cluster(id), 1 + r.part_mass(id, t))
                    } else {
                        (0, 1)
                    };
                    masses[t] += mass;
                    class_mass[t * groups + cluster] += mass;
                }
            };
            for l in 0..r.lemmas.len() {
                for (s, _) in r.slot_counts(l) {
                    add(l, s);
                }
            }
            for (root, id) in roots.iter().enumerate() {
                for j in m.licenses(root) {
                    if let Some(s) = slots[j] {
                        add(id, s);
                    }
                }
            }
        }
        let mut trials = vec![Vec::<(f64, f64, f64)>::new(); r.tags.len()];
        for l in 0..r.lemmas.len() {
            for (s, n) in r.slot_counts(l) {
                let seen = f64::from(n - 1) / (f64::from(r.support(s)) - 1.).max(1.);
                let transfer = r.part_mass(l, s) as f64 / (masses[s] - 1) as f64;
                trials[s].push((seen, transfer, f64::from(n)));
            }
        }
        let table: Vec<_> = trials
            .iter()
            .enumerate()
            .map(|(s, examples)| {
                let w = fraction(examples);
                Coefficients {
                    observed: ((1. - w) / f64::from(r.support(s))) as f32,
                    general: (w / masses[s] as f64) as f32,
                }
            })
            .collect();
        drop(trials);
        let mut conditional = class_mass
            .iter()
            .enumerate()
            .map(|(i, mass)| table[i / groups].general * (*mass as f32))
            .collect::<Vec<_>>();
        for (i, cluster) in r.lemmas.clusters().enumerate() {
            for (s, n) in r.slot_counts(i) {
                conditional[s * groups + cluster] += table[s].observed * n as f32;
            }
        }
        for row in conditional.chunks_exact_mut(groups) {
            let total: f32 = row.iter().sum();
            debug_assert!((total - 1.).abs() < 1e-3);
            for g in row {
                *g /= total;
            }
        }
        Self {
            mix: table,
            conditional: super::centres::Rows::new(conditional, groups),
        }
    }

    pub fn score(&self, role: usize, part_mass: u64, observed: u32) -> f32 {
        let c = self.mix[role];
        observed as f32 * c.observed + (part_mass + 1) as f32 * c.general
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleted_interpolation_rewards_the_more_transferable_estimator() {
        let a = fraction(&[(0., 0.4, 6.)]);
        let b = fraction(&[(0.4, 0., 6.)]);
        assert!((a - 0.875).abs() < 1e-6 && (b - 0.125).abs() < 1e-6);
        assert!((fraction(&[(1., 1., 3.)]) - 0.5).abs() < 1e-6);
    }
}
