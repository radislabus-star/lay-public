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

impl Context {
    fn same_bits(&self, other: &Self) -> bool {
        self.shift
            .iter()
            .zip(&other.shift)
            .chain(self.gain.iter().zip(&other.gain))
            .all(|(a, b)| a.to_bits() == b.to_bits())
    }
}

type Distribution = [[f32; ALPHABET]; 2];
type Sums = [f32; 2];

/// The native and alternate passes each prepare their own spelling context.
/// Only exact surface sums may cross between them within this request.
pub(crate) struct SpellingSums<'a> {
    prefix: &'a str,
    max_suffix_chars: usize,
    record: RecordedSpelling,
}

#[derive(Default)]
pub(super) struct RecordedSpelling {
    history: Option<Context>,
    tails: Vec<(String, Sums)>,
}

pub(super) enum Transfer<'a> {
    Local(&'a mut Vec<(String, Sums)>),
    Capture(&'a mut RecordedSpelling),
    Reuse(&'a RecordedSpelling),
}

impl<'a> SpellingSums<'a> {
    pub(crate) fn new(prefix: &'a str, max_suffix_chars: usize) -> Self {
        Self {
            prefix,
            max_suffix_chars,
            record: RecordedSpelling::default(),
        }
    }

    fn matches(&self, prefix: &str, max_suffix_chars: usize) -> bool {
        self.prefix == prefix && self.max_suffix_chars == max_suffix_chars
    }

    pub(super) fn capture(
        &mut self,
        prefix: &str,
        max_suffix_chars: usize,
    ) -> Option<Transfer<'_>> {
        if !self.matches(prefix, max_suffix_chars) {
            return None;
        }
        self.record.history = None;
        self.record.tails.clear();
        Some(Transfer::Capture(&mut self.record))
    }

    pub(super) fn reuse(&self, prefix: &str, max_suffix_chars: usize) -> Option<Transfer<'_>> {
        (self.matches(prefix, max_suffix_chars) && self.record.history.is_some())
            .then_some(Transfer::Reuse(&self.record))
    }
}

// One page pair borrows one model, one left context and one prefix.
// Only raw spelling sums can cross the page boundary. Role evidence,
// normalization and the set of competitors belong to each page.
pub(super) struct Pages<'q, 'a> {
    spelling: &'q Spelling<'a>,
    context: &'q str,
    prefix: &'q str,
    relations: &'q Relations<'a>,
    saved: Vec<(String, Sums)>,
}

impl Pages<'_, '_> {
    pub(super) fn revise(
        &mut self,
        delta: &[f32; LIMIT],
        items: &mut [Hypothesis],
        remember: bool,
    ) {
        let saved =
            (remember || !self.saved.is_empty()).then_some(Transfer::Local(&mut self.saved));
        self.spelling.revise_page(
            delta,
            self.context,
            self.prefix,
            self.relations,
            items,
            saved,
        );
    }
    pub(super) fn revise_with_transfer(
        &self,
        delta: &[f32; LIMIT],
        items: &mut [Hypothesis],
        transfer: Transfer<'_>,
    ) {
        self.spelling.revise_page(
            delta,
            self.context,
            self.prefix,
            self.relations,
            items,
            Some(transfer),
        );
    }
}

enum Tails {
    Independent([u8; LIMIT]),
    Shared,
}

// The prefix is already validated. Only nonempty lowercase Russian tails are
// admitted, so each letter occupies exactly two bytes. Count first letters
// while validating to keep independent continuations on the linear path.
fn validate_tails(prefix: &str, items: &[Hypothesis]) -> Option<Tails> {
    let mut letters = [0; LIMIT];
    let mut seen = 0u64;
    for (letter, item) in letters.iter_mut().zip(items) {
        if !item.score.is_finite() || item.score <= 0. || item.surface.len() > 2 * MAX_LETTERS {
            return None;
        }
        let mut tail = item.surface.strip_prefix(prefix)?.chars();
        let first = tail.next()?;
        if !cyrillic(first) || !tail.all(cyrillic) {
            return None;
        }
        *letter = number(first) as u8;
        seen |= 1 << *letter;
    }
    Some(if seen.count_ones() == items.len() as u32 {
        Tails::Independent(letters)
    } else {
        Tails::Shared
    })
}

fn finish(
    mut trace: Trace,
    mut sums: Sums,
    tail: &str,
    step: &mut impl FnMut(Trace) -> Distribution,
) -> Sums {
    for c in tail.chars().map(number).chain(std::iter::once(0)) {
        let d = step(trace);
        sums[0] += d[0][c as usize];
        sums[1] += d[1][c as usize];
        if c != 0 {
            trace.push(c);
        }
    }
    sums
}

#[derive(Clone, Copy, Default)]
struct Branch {
    trace: Trace,
    sums: Sums,
    members: u16,
    offset: u16,
}

// Group by exact next letters, never by hashed rows. Pending branches own
// disjoint nonempty sets of input slots, so their count cannot exceed LIMIT.
// Keep only the trace and two partial sums per branch, independent of depth.
fn shared_tails(
    items: &[Hypothesis],
    start: Trace,
    prefix_len: usize,
    members: u16,
    scores: &mut [Sums; LIMIT],
    mut step: impl FnMut(Trace) -> Distribution,
) {
    const { assert!(LIMIT < u16::BITS as usize && 2 * MAX_LETTERS <= u16::MAX as usize) };
    let mut stack = [Branch::default(); LIMIT];
    stack[0] = Branch {
        trace: start,
        members,
        offset: prefix_len as u16,
        ..Branch::default()
    };
    let mut pending = 1;
    while pending != 0 {
        pending -= 1;
        let Branch {
            trace,
            sums,
            mut members,
            offset,
        } = stack[pending];
        let tail = |i: usize| &items[i].surface[offset as usize..];
        if members.is_power_of_two() && offset as usize > prefix_len {
            let i = members.trailing_zeros() as usize;
            scores[i] = finish(trace, sums, tail(i), &mut step);
            continue;
        }
        let d = step(trace);
        let mut children = [u8::MAX; ALPHABET];
        while members != 0 {
            let i = members.trailing_zeros() as usize;
            members &= members - 1;
            let Some(ch) = tail(i).chars().next() else {
                scores[i] = [sums[0] + d[0][0], sums[1] + d[1][0]];
                continue;
            };
            let c = number(ch) as usize;
            if children[c] == u8::MAX {
                children[c] = pending as u8;
                let mut next = trace;
                next.push(c as u32);
                // Assign the first term directly, exactly as on the linear path.
                let next_sums = if offset as usize == prefix_len {
                    [d[0][c], d[1][c]]
                } else {
                    [sums[0] + d[0][c], sums[1] + d[1][c]]
                };
                stack[pending] = Branch {
                    trace: next,
                    sums: next_sums,
                    members: 0,
                    offset: offset + 2,
                };
                pending += 1;
            }
            stack[children[c] as usize].members |= 1 << i;
        }
    }
}

// Exact hits need no recurrent steps. All misses share their own initial
// letters, even when the previous page had no continuation in common.
fn resume_tails(
    items: &[Hypothesis],
    start: Trace,
    prefix_len: usize,
    saved: &[(String, Sums)],
    step: impl FnMut(Trace) -> Distribution,
) -> [Sums; LIMIT] {
    let mut scores = [[0.; 2]; LIMIT];
    let mut missing = 0u16;
    for (pos, item) in items.iter().enumerate() {
        if let Some((_, pair)) = saved.iter().find(|(surface, _)| *surface == item.surface) {
            scores[pos] = *pair;
        } else {
            missing |= 1 << pos;
        }
    }
    if missing != 0 {
        shared_tails(items, start, prefix_len, missing, &mut scores, step);
    }
    scores
}

fn score_tails(
    items: &[Hypothesis],
    start: Trace,
    prefix_len: usize,
    tails: Tails,
    mut step: impl FnMut(Trace) -> Distribution,
) -> [Sums; LIMIT] {
    let mut scores = [[0.; 2]; LIMIT];
    let Tails::Independent(letters) = tails else {
        shared_tails(
            items,
            start,
            prefix_len,
            (1 << items.len()) - 1,
            &mut scores,
            step,
        );
        return scores;
    };
    let common = step(start);
    for ((slot, item), first) in scores.iter_mut().zip(items).zip(letters) {
        let mut trace = start;
        let c = first as usize;
        trace.push(c as u32);
        *slot = finish(
            trace,
            [common[0][c], common[1][c]],
            &item.surface[prefix_len + 2..],
            &mut step,
        );
    }
    scores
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
        #[cfg(test)]
        TD60_STEPS.with(|x| x.set(x.get() + 1));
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

    pub(super) fn pages<'q>(
        &'q self,
        context: &'q str,
        prefix: &'q str,
        relations: &'q Relations<'a>,
    ) -> Pages<'q, 'a> {
        Pages {
            spelling: self,
            context,
            prefix,
            relations,
            saved: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn revise(
        &self,
        delta: &[f32; LIMIT],
        context: &str,
        prefix: &str,
        r: &Relations<'_>,
        items: &mut [Hypothesis],
    ) {
        self.revise_page(delta, context, prefix, r, items, None)
    }

    fn revise_page(
        &self,
        delta: &[f32; LIMIT],
        context: &str,
        prefix: &str,
        r: &Relations<'_>,
        items: &mut [Hypothesis],
        transfer: Option<Transfer<'_>>,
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
        let Some(validated) = validate_tails(prefix, items) else {
            return;
        };
        let Some(h) = self.history(context, r) else {
            return;
        };
        let mut start = Trace::default();
        for c in prefix.chars() {
            start.push(number(c));
        }
        let step = |trace| self.step(trace, &h);
        let tails = match transfer {
            Some(Transfer::Reuse(record))
                if record.history.as_ref().is_some_and(|v| v.same_bits(&h)) =>
            {
                resume_tails(items, start, prefix.len(), &record.tails, step)
            }
            Some(Transfer::Local(page)) if !page.is_empty() => {
                resume_tails(items, start, prefix.len(), page, step)
            }
            target => {
                let result = score_tails(items, start, prefix.len(), validated, step);
                let save = match target {
                    Some(Transfer::Local(page)) => Some(page),
                    Some(Transfer::Capture(record)) => {
                        record.history = Some(h);
                        Some(&mut record.tails)
                    }
                    _ => None,
                };
                if let Some(page) = save {
                    page.extend(
                        items
                            .iter()
                            .zip(result)
                            .map(|(item, pair)| (item.surface.clone(), pair)),
                    );
                }
                result
            }
        };
        let mut scores = [0.; LIMIT];
        let mut largest = f32::NEG_INFINITY;
        for (((slot, item), change), [conditional, blank]) in
            scores.iter_mut().zip(items.iter()).zip(delta).zip(tails)
        {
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

#[cfg(test)]
mod tests;

#[cfg(test)]
std::thread_local! {
    static TD60_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub(super) fn td60_steps() -> usize {
    TD60_STEPS.with(|n| n.replace(0))
}
#[cfg(test)]
fn td60_shared(
    items: &[Hypothesis],
    start: Trace,
    prefix_len: usize,
    mut step: impl FnMut(Trace) -> Distribution,
) -> [Sums; LIMIT] {
    const { assert!(LIMIT < u16::BITS as usize && 2 * MAX_LETTERS <= u16::MAX as usize) };
    let mut scores = [[0.; 2]; LIMIT];
    let mut stack = [Branch::default(); LIMIT];
    stack[0] = Branch {
        trace: start,
        members: (1 << items.len()) - 1,
        offset: prefix_len as u16,
        ..Branch::default()
    };
    let mut pending = 1;
    while pending != 0 {
        pending -= 1;
        let Branch {
            trace,
            sums,
            mut members,
            offset,
        } = stack[pending];
        let tail = |i: usize| &items[i].surface[offset as usize..];
        if members.is_power_of_two() {
            let i = members.trailing_zeros() as usize;
            scores[i] = finish(trace, sums, tail(i), &mut step);
            continue;
        }
        let d = step(trace);
        let mut children = [u8::MAX; ALPHABET];
        while members != 0 {
            let i = members.trailing_zeros() as usize;
            members &= members - 1;
            let Some(ch) = tail(i).chars().next() else {
                scores[i] = [sums[0] + d[0][0], sums[1] + d[1][0]];
                continue;
            };
            let c = number(ch) as usize;
            if children[c] == u8::MAX {
                children[c] = pending as u8;
                let mut next = trace;
                next.push(c as u32);
                // Assign the first term directly, exactly as on the linear path.
                let next_sums = if offset as usize == prefix_len {
                    [d[0][c], d[1][c]]
                } else {
                    [sums[0] + d[0][c], sums[1] + d[1][c]]
                };
                stack[pending] = Branch {
                    trace: next,
                    sums: next_sums,
                    members: 0,
                    offset: offset + 2,
                };
                pending += 1;
            }
            stack[children[c] as usize].members |= 1 << i;
        }
    }
    scores
}
#[cfg(test)]
fn td60_score(
    items: &[Hypothesis],
    start: Trace,
    prefix_len: usize,
    tails: Tails,
    mut step: impl FnMut(Trace) -> Distribution,
) -> [Sums; LIMIT] {
    let Tails::Independent(letters) = tails else {
        return td60_shared(items, start, prefix_len, step);
    };
    let common = step(start);
    let mut scores = [[0.; 2]; LIMIT];
    for ((slot, item), first) in scores.iter_mut().zip(items).zip(letters) {
        let mut trace = start;
        let c = first as usize;
        trace.push(c as u32);
        *slot = finish(
            trace,
            [common[0][c], common[1][c]],
            &item.surface[prefix_len + 2..],
            &mut step,
        );
    }
    scores
}
#[cfg(test)]
impl<'a> Spelling<'a> {
    pub(super) fn td60_original(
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
        let Some(validated) = validate_tails(prefix, items) else {
            return;
        };
        let Some(h) = self.history(context, r) else {
            return;
        };
        let mut start = Trace::default();
        for c in prefix.chars() {
            start.push(number(c));
        }
        let tails = td60_score(items, start, prefix.len(), validated, |trace| {
            self.step(trace, &h)
        });
        let mut scores = [0.; LIMIT];
        let mut largest = f32::NEG_INFINITY;
        for (((slot, item), change), [conditional, blank]) in
            scores.iter_mut().zip(items.iter()).zip(delta).zip(tails)
        {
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
