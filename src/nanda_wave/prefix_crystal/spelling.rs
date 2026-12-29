//! Score each continuation through its own end-of-word symbol.
//! Only the completed left words and the supplied alternatives are visible.
use super::{
    centres::Rows,
    format::{cyrillic, Reader, Result},
    grammar::{float as value, number, QuantizedRows, CONTEXT_WIDTH, LIMIT},
    Hypothesis, Relations,
};
use crate::nanda_wave::lexical_grokking::open_prefix::MAX_LETTERS;

const WIDTH: usize = 64;
const HIDDEN: usize = 96;
const ALPHABET: usize = 34;
const ROWS: usize = 83_110;

pub(super) struct Spelling<'a> {
    stem: QuantizedRows<'a>,
    first: Rows,
    adapt: Rows,
    out: Rows,
    bias: [f32; ALPHABET],
    weights: [f32; 3],
}

fn values<'a>(input: &mut Reader<'a>, n: usize) -> Result<&'a [u8]> {
    let bytes = input.take(n.checked_mul(4).ok_or("spell dimensions")?)?;
    if bytes.chunks_exact(4).all(|s| value(s).abs() < 32.) {
        Ok(bytes)
    } else {
        Err("invalid spelling weights")
    }
}

fn layer(input: &mut Reader<'_>, count: usize, width: usize) -> Result<Rows> {
    let floats = values(input, count * width)?;
    Ok(Rows::new(
        floats.chunks_exact(4).map(value).collect(),
        width,
    ))
}

#[derive(Clone, Copy, Default)]
struct Trace {
    full: u32,
    last: u32,
    pair: u32,
}

impl Trace {
    fn push(&mut self, n: u32) {
        self.pair = n + 34 * (self.last % 37);
        self.full = self.full.wrapping_mul(37).wrapping_add(n);
        self.last = (self.last * 37 + n) % 37u32.pow(4);
    }

    fn rows(self) -> [usize; 5] {
        let hash = |x: u32| x.wrapping_mul(2_654_435_761);
        [
            (self.last % 37) as usize,
            34 + self.pair as usize,
            1190 + (hash(self.last % 37u32.pow(3)) >> 19) as usize,
            9382 + (hash(self.last) >> 19) as usize,
            17574 + (hash(self.full) >> 16) as usize,
        ]
    }
}

struct Context {
    shift: [f32; WIDTH],
    gain: [f32; WIDTH],
}

impl<'a> Spelling<'a> {
    pub(super) fn open(data: &'a [u8], grammar: &[u8], relation: &[u8]) -> Result<Self> {
        let mut rd = Reader::package(data, b"LAYSPL02")?;
        if grammar.len() < 32
            || rd.take(32)? != &grammar[grammar.len() - 32..]
            || rd.take(32)? != relation
            || rd.count(ROWS)? != ROWS
            || rd.count(WIDTH)? != WIDTH
            || rd.count(HIDDEN)? != HIDDEN
            || rd.count(ALPHABET)? != ALPHABET
        {
            return Err("unbound spelling model");
        }
        let mut weights = [0.; 3];
        for (t, s) in weights.iter_mut().zip(values(&mut rd, 3)?.chunks_exact(4)) {
            *t = value(s);
        }
        if weights.iter().any(|&v| v < 0.) || weights.iter().all(|&v| v == 0.) {
            return Err("invalid spelling calibration");
        }
        let stem = QuantizedRows::open(&mut rd, ROWS, WIDTH)?;
        let first = layer(&mut rd, HIDDEN, CONTEXT_WIDTH)?;
        let adapt = layer(&mut rd, 2 * WIDTH, HIDDEN)?;
        let out = layer(&mut rd, ALPHABET, WIDTH)?;
        let mut bias = [0.; ALPHABET];
        for (b, s) in bias
            .iter_mut()
            .zip(values(&mut rd, ALPHABET)?.chunks_exact(4))
        {
            *b = value(s);
        }
        rd.finish()?;
        Ok(Self {
            stem,
            first,
            adapt,
            out,
            bias,
            weights,
        })
    }

    fn history(&self, context: &str, r: &Relations<'_>) -> Option<Context> {
        let model = r.inflection.as_ref()?;
        let mut input = [0.; CONTEXT_WIDTH];
        if !model.project_left(context, r, &mut input) {
            return None;
        }
        let mut hidden = [0.; HIDDEN];
        self.first.scores(&input, &mut hidden);
        for x in &mut hidden {
            *x = x.max(0.);
        }
        let mut adapted = [0.; 2 * WIDTH];
        self.adapt.scores(&hidden, &mut adapted);
        let mut result = Context {
            shift: [0.; WIDTH],
            gain: [0.; WIDTH],
        };
        result.shift.copy_from_slice(&adapted[..WIDTH]);
        for (gain, &g) in result.gain.iter_mut().zip(&adapted[WIDTH..]) {
            *gain = 1. + g.tanh();
        }
        Some(result)
    }

    fn log_probabilities(&self, state: &[f32; WIDTH]) -> [f32; ALPHABET] {
        let mut out = [0.; ALPHABET];
        self.out.scores(state, &mut out);
        let mut peak = f32::NEG_INFINITY;
        for (z, b) in out.iter_mut().zip(self.bias) {
            *z += b;
            peak = peak.max(*z);
        }
        let mut sum = 0.;
        for z in &mut out {
            *z -= peak;
            sum += z.exp();
        }
        let log_sum = sum.ln();
        for z in &mut out {
            *z -= log_sum;
        }
        out
    }

    fn step(&self, prefix: Trace, h: &Context) -> [[f32; ALPHABET]; 2] {
        let mut stem = [0.; WIDTH];
        for row in prefix.rows() {
            self.stem.add(row, &mut stem);
        }
        let mut state = [0.; WIDTH];
        for i in 0..WIDTH {
            state[i] = (stem[i] + h.shift[i]).max(0.) * h.gain[i];
        }
        let conditional = self.log_probabilities(&state);
        let empty = if self.weights[2] == 0. {
            [0.; ALPHABET]
        } else {
            for v in &mut stem {
                *v = v.max(0.);
            }
            self.log_probabilities(&stem)
        };
        [conditional, empty]
    }

    pub(super) fn revise(
        &self,
        delta: &[f32; LIMIT],
        context: &str,
        prefix: &str,
        r: &Relations<'_>,
        items: &mut [Hypothesis],
    ) {
        let [a, b, g] = self.weights;
        if context.is_empty()
            || prefix.is_empty()
            || prefix.len() >= 2 * MAX_LETTERS
            || !prefix.chars().all(cyrillic)
            || !(2..=LIMIT).contains(&items.len())
            || (b == 0. && g == 0.)
        {
            return;
        }
        if items.iter().any(|item| {
            let s = &item.surface;
            !item.score.is_finite()
                || item.score <= 0.
                || s.len() > 2 * MAX_LETTERS
                || s.len() <= prefix.len()
                || !s.starts_with(prefix)
                || !s.chars().all(cyrillic)
        }) {
            return;
        }
        let Some(h) = self.history(context, r) else {
            return;
        };
        let mut start = Trace::default();
        for c in prefix.chars() {
            start.push(number(c));
        }
        let common = self.step(start, &h);
        let mut scores = [0.; LIMIT];
        let mut largest = f32::NEG_INFINITY;
        for ((slot, item), change) in scores.iter_mut().zip(items.iter()).zip(delta) {
            let mut trace = start;
            let mut tail = item.surface[prefix.len()..].chars().map(number);
            let Some(first) = tail.next() else { return };
            let mut conditional = common[0][first as usize];
            let mut blank = common[1][first as usize];
            trace.push(first);
            for c in tail.chain(std::iter::once(0)) {
                let step = self.step(trace, &h);
                conditional += step[0][c as usize];
                blank += step[1][c as usize];
                if c != 0 {
                    trace.push(c);
                }
            }
            *slot = a * item.score.ln() + b * conditional + g * (conditional - blank) + *change;
            if !slot.is_finite() {
                return;
            }
            largest = largest.max(*slot);
        }
        for (item, score) in items.iter_mut().zip(scores) {
            item.score = (score - largest).max(-80.).exp();
        }
        items.sort_by(|l, r| r.score.total_cmp(&l.score));
    }
}
