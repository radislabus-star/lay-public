//! Reallocate evidence only among distinct, unambiguous forms of a single
//! lemma. The ratio subtracts the old role prior. Identical roles keep
//! proportional shares. The spelling ranker applies this residual just once.
use super::{
    format::cyrillic,
    grammar::{Resolver, CONTEXT_WIDTH, LEFT, LIMIT, ROLE_LIMIT},
    Hypothesis, Relations,
};

impl Resolver<'_> {
    pub(super) fn residual(
        &self,
        ctx: &str,
        r: &Relations<'_>,
        choices: &[Hypothesis],
        out: &mut [f32; LIMIT],
    ) {
        if !(2..=LIMIT).contains(&choices.len())
            || ctx.is_empty()
            || self.coefficient == 0.
            || choices
                .iter()
                .any(|c| c.meta.1 >= r.tags.len() || !c.score.is_finite() || c.score <= 0.)
        {
            return;
        }
        let mut features = [0.; CONTEXT_WIDTH + CONTEXT_WIDTH / LEFT];
        let mut projected = false;
        let mut common = None;
        // A spelling shared by several maximal readings supplies no exclusive
        // role vote. Keep its lexical evidence and let other readings compete.
        for i in 0..choices.len() {
            let h = &choices[i];
            if !h.unique_reading() || h.lemma.is_empty() || !h.lemma.chars().all(cyrillic) {
                continue;
            }
            if choices[..i]
                .iter()
                .any(|e| e.unique_reading() && e.lemma == h.lemma)
            {
                continue;
            }
            if !choices[i + 1..]
                .iter()
                .any(|e| e.unique_reading() && e.lemma == h.lemma && e.meta.1 != h.meta.1)
            {
                continue;
            }
            if !projected {
                if !self.project_left(ctx, r, &mut features) {
                    return;
                }
                projected = true;
            }
            features[CONTEXT_WIDTH..].fill(0.);
            self.project(
                &h.lemma,
                r.forms.find(h.lemma.as_bytes()),
                LEFT,
                &mut features,
            );
            let mut z = [0.; ROLE_LIMIT];
            let role = &mut z[..r.tags.len()];

            let mut by_role = [0.; ROLE_LIMIT];

            let mut mass = 0.;
            for c in &choices[i..] {
                if !c.unique_reading() || c.lemma != h.lemma {
                    continue;
                }
                by_role[c.meta.1] += c.score;

                mass += c.score;
            }
            self.project_roles(&features, &mut common, &by_role, role);
            let mut max = f32::NEG_INFINITY;
            for c in &choices[i..] {
                if c.unique_reading() && c.lemma == h.lemma {
                    max = max.max(role[c.meta.1]);
                }
            }
            let mut denom = 0.;
            for (p, w) in role.iter_mut().zip(by_role) {
                if w > 0. {
                    *p = ((*p - max) * self.scale).max(-80.).exp();
                    denom += *p;
                }
            }
            if !(mass > 0. && denom > 0.) {
                continue;
            }
            for (slot, e) in out[i..].iter_mut().zip(&choices[i..]) {
                if !e.unique_reading() || e.lemma != h.lemma {
                    continue;
                }
                let j = e.meta.1;
                *slot =
                    self.coefficient * (mass.ln() + role[j].ln() - denom.ln() - by_role[j].ln());
            }
        }
    }
}
