//! Experimental one-for-one exchange below the leading three ranks.
//! This operates on the original competition after the main head decides.
//! Use both original base scores for scaling all readings of one surface.
use super::{
    f, floats, slot_evidence, Adjustments, Context, Hypothesis, Mode, Reader, Relations, Result,
    Scaling, Signal, Spectrum, DEPTH,
};
const LOW: usize = 6;
const EDGE: usize = 12;
const WIDTH: usize = 12;
const F: usize = 28;
const LIMIT: usize = 16;
pub(super) struct Band {
    planes: [Spectrum; 2],
    bias: [f32; WIDTH],
    role: Box<[[f32; WIDTH]]>,
    lin: [[f32; WIDTH]; F],
    out: [f32; WIDTH],
    margin: f32,
}
impl Band {
    pub(super) fn read(rd: &mut Reader<'_>, r: &Relations<'_>) -> Result<Self> {
        if DEPTH != EDGE || rd.take(4)? != b"BD01" {
            return Err("unexpected admission shape");
        }
        let planes = [
            Spectrum::read(rd, r.lemmas.len())?,
            Spectrum::read(rd, r.lemmas.len())?,
        ];
        if !planes.iter().all(|p| p.width() == 16) {
            return Err("band spectrum width");
        }
        let margin = f(rd)?;
        if !(0.25..=4.0).contains(&margin) {
            return Err("band margin");
        }
        let bias = floats(rd)?;
        let mut lin = [[0.; WIDTH]; F];
        for v in &mut lin {
            *v = floats(rd)?;
        }
        let out = floats(rd)?;
        let role = r
            .tags
            .iter()
            .map(|_| floats(rd))
            .collect::<Result<Vec<_>>>()?
            .into_boxed_slice();
        Ok(Self {
            planes,
            bias,
            role,
            lin,
            out,
            margin,
        })
    }
    fn response(&self, x: [f32; F], t: usize) -> f32 {
        let mut h = [0.; WIDTH];
        for (f, w) in x.into_iter().zip(&self.lin) {
            for (a, b) in h.iter_mut().zip(w) {
                *a += f * b
            }
        }
        let mut sum = 0.;
        for (j, &value) in h.iter().enumerate() {
            sum += (value + self.bias[j] + self.role[t][j]).tanh() * self.out[j]
        }
        4. * (sum / 4.).tanh()
    }
}
impl Signal<'_> {
    pub(in super::super) fn retained_depth(&self) -> usize {
        if self.c.band.is_some() && self.left.iter().any(|r| r[0] != 0) {
            LIMIT + 1
        } else {
            DEPTH + 1
        }
    }
    pub(super) fn exchange(
        &self,
        r: &Relations<'_>,
        ctx: &Context,
        best: &[Hypothesis],
        a: &mut Adjustments,
        affected: impl Fn(&str) -> bool,
    ) {
        let Some(model) = &self.c.band else { return };
        if self.retained_depth() <= DEPTH + 1
            || best.len() <= EDGE
            || best[LOW - 1].score <= best[LOW].score
            || best[EDGE - 1].score <= best[EDGE].score
        {
            return;
        }
        let left = self.left.map(|v| v[0]);
        let waves = model.planes.each_ref().map(|p| p.wave(left));
        exchange(best, a, model.margin, affected, |h| {
            let (l, t, root) = h.meta;
            let surface = h.surface.len() / 2;
            let atom = match l {
                Some(i) => self.c.lex[i],
                None => self.c.roots[self.root_ids.unseen_row(root.expect("generated root"))]
                    .into_atom(),
            };
            let cl = l.map_or(0, |i| r.lemmas.cluster(i));
            let (binding, _) = l.map_or((0, 0), |i| slot_evidence(&r.tags, t, r.slot_counts(i)));
            let n = atom.n as f32;
            let bank = atom.root.bank.saturating_sub(1) as f32 / 48.;
            let s = surface as f32;
            let ll = atom.root.len as f32;
            let nf = match h.seen_at {
                Some(i) => Some(r.forms.at(i.get() as usize - 1)),
                None => r.form(&h.surface),
            }
            .map_or(0., |w| r.readings(w).map(|(_, _, c)| c as f32).sum::<f32>());
            let v = self.signals_for_role(r, ctx, t);
            let u = n.ln_1p();
            let more = surface.saturating_sub(self.k);
            let b = h.score.max(1e-25).ln();
            model.response(
                [
                    u,
                    v.support_log1p,
                    (binding as f32).ln_1p(),
                    (n == 0.) as u8 as f32,
                    (binding == 0) as u8 as f32,
                    (cl != 0) as u8 as f32,
                    s,
                    ll,
                    (s == ll) as u8 as f32,
                    (s - 10.).max(0.),
                    (6. - s).max(0.),
                    bank,
                    if n == 0. { bank } else { 0. },
                    bank / (1. + u),
                    (atom.root.bank != 0) as u8 as f32,
                    self.k as f32,
                    more.min(12) as f32,
                    (more == 1) as u8 as f32,
                    (more == 2) as u8 as f32,
                    nf.ln_1p(),
                    (nf == 0.) as u8 as f32,
                    b,
                    b - best[0].score.max(1e-25).ln(),
                    v.grammar_log,
                    r.lift(ctx, Mode::Field, t, cl).max(1e-25).ln(),
                    v.grammar_log_ratio,
                    waves[0].score(l),
                    waves[1].score(l),
                ],
                t,
            )
        });
    }
}
fn exchange(
    best: &[Hypothesis],
    a: &mut Adjustments,
    margin: f32,
    affected: impl Fn(&str) -> bool,
    score: impl Fn(&Hypothesis) -> f32,
) {
    if best.len() <= EDGE
        || best[LOW - 1].score <= best[LOW].score
        || best[EDGE - 1].score <= best[EDGE].score
    {
        return;
    }
    let mut inc = None;
    let mut outgoing = None;
    let (mut top, mut bottom) = (f64::NEG_INFINITY, f64::INFINITY);
    let at = |i: usize| a.by_position[i].map_or(best[i].score, |s| s.adjusted);
    for i in LOW..best.len().min(LIMIT) {
        let h = &best[i];
        if h.lemma_tie
            || h.score <= 0.
            || best[i - 1].score <= h.score
            || best.get(i + 1).is_some_and(|p| h.score <= p.score)
        {
            continue;
        }
        if i < EDGE {
            let qa = at(i);
            let mut greater = 0;
            let mut tied = false;
            for k in 0..EDGE {
                let b = at(k);
                if k != i && b == qa {
                    tied = true;
                    break;
                }
                greater += usize::from(b > qa);
            }
            if greater < 3 || tied {
                continue;
            }
        }
        let value = score(h);
        if !value.is_finite() {
            return;
        }
        let log = (h.score as f64).ln() + f64::from(value);
        if i < EDGE {
            if log < bottom {
                bottom = log;
                outgoing = Some(i)
            } else if log == bottom {
                outgoing = None
            }
        } else if log > top {
            top = log;
            inc = Some(i)
        } else if log == top {
            inc = None
        }
    }
    let (Some(i), Some(j)) = (outgoing, inc) else {
        return;
    };
    if top - bottom <= f64::from(margin) || affected(&best[i].surface) || affected(&best[j].surface)
    {
        return;
    }
    let promoted = at(i);
    let removed = best[j].score;
    if removed.to_bits() < 2 || promoted <= removed {
        return;
    }
    a.by_position[i] = Some(Scaling {
        base: best[i].score,
        adjusted: removed,
    });
    a.by_position[j] = Some(Scaling {
        base: removed,
        adjusted: promoted,
    });
    a.count = a.count.max(j + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list() -> Vec<Hypothesis> {
        (0..20)
            .map(|i| Hypothesis::new(format!("v{i}"), format!("k{i}"), "ok", 100. - i as f32))
            .collect()
    }
    fn run(v: &[Hypothesis], a: &mut Adjustments) {
        exchange(
            v,
            a,
            1.5,
            |_| false,
            |h| if h.surface == "v15" { 3. } else { 0. },
        )
    }
    fn scores(v: &[Hypothesis], a: &Adjustments) -> Vec<f32> {
        let mut res = v.to_vec();
        let summary = a.summary(v);
        a.apply_preview(&mut res);
        for (x, y) in v.iter().zip(&res) {
            assert_eq!(y.score, summary.apply(&x.surface, x.score));
            assert!(y.score > summary.apply(&x.surface, x.score.next_down()));
        }
        res.iter().map(|h| h.score).collect()
    }
    #[test]
    fn permutation_keeps_head_and_multiset_with_a_preexisting_adjustment() {
        let v = list();
        let mut a = Adjustments::new(12);
        // A lower original slot was promoted into the first three by the main head.
        a.by_position[11] = Some(Scaling {
            base: 89.,
            adjusted: 101.,
        });
        let mut q = scores(&v, &a);
        run(&v, &mut a);
        let mut after = scores(&v, &a);
        assert_eq!(a.count, 16);
        assert_eq!(after[15], 90.);
        assert_eq!(after[10], 85.);
        assert_eq!(after[11], 101.);
        q.sort_by(f32::total_cmp);
        after.sort_by(f32::total_cmp);
        assert_eq!(q, after)
    }
    #[test]
    fn unresolved_readings_or_original_cutoff_ties_cannot_enter() {
        for j in [5, 11, 14, 15, 16] {
            let mut v = list();
            if j == 16 {
                v[15].lemma_tie = true
            } else {
                v[j].score = v[j + 1].score
            }
            let mut a = Adjustments::new(0);
            run(&v, &mut a);
            assert!(a.by_position.iter().all(Option::is_none));
        }
    }
    #[test]
    fn no_swap_with_missing_runner_up_weak_evidence_or_invalid_scores() {
        for n in 0..=EDGE {
            run(&list()[..n], &mut Adjustments::new(0))
        }
        for value in [f32::NAN, f32::INFINITY, 0., 1.5] {
            let mut a = Adjustments::new(0);
            exchange(
                &list(),
                &mut a,
                1.5,
                |_| false,
                |h| {
                    if h.surface == "v15" {
                        value
                    } else {
                        0.
                    }
                },
            );
            assert_eq!(a.count, 0)
        }
    }
    #[test]
    fn history_blocks_either_exchange_endpoint_but_keeps_all_head_adjustments() {
        let v = list();
        for word in ["v11", "v15"] {
            let mut a = Adjustments::new(12);
            a.by_position[9] = Some(Scaling {
                base: 91.,
                adjusted: 91.5,
            });
            let before = scores(&v, &a);
            exchange(
                &v,
                &mut a,
                1.5,
                |w| w == word,
                |h| if h.surface == "v15" { 3. } else { 0. },
            );
            assert_eq!(a.count, 12);
            assert_eq!(scores(&v, &a), before);
        }
    }
    #[test]
    fn unrelated_profile_does_not_change_the_choice_or_rescale_twice() {
        let v = list();
        let mut control = Adjustments::new(12);
        run(&v, &mut control);
        for word in ["v0", "v10", "v14", "v19"] {
            let mut a = Adjustments::new(12);
            exchange(
                &v,
                &mut a,
                1.5,
                |w| w == word,
                |h| if h.surface == "v15" { 3. } else { 0. },
            );
            assert_eq!(a.count, 16);
            assert_eq!(scores(&v, &a), scores(&v, &control));
        }
    }
    #[test]
    fn tied_current_rank_is_not_chosen_to_leave() {
        let v = list();
        let mut a = Adjustments::new(12);
        a.by_position[11] = Some(Scaling {
            base: 89.,
            adjusted: 90.,
        });
        run(&v, &mut a);
        let after = scores(&v, &a);
        assert_eq!(after[15], 91.);
        assert_eq!(after[9], 85.);
        assert_eq!(after[10], after[11])
    }
}
