//! Both classifiers observe the same ordered left context. One estimates
//! grammatical roles before lexical competition, the other conditions on a
//! candidate lemma. They have separate tables and a single final calibration.
use super::{
    centres::Rows,
    format::{cyrillic, Reader, Result},
    Relations,
};

const DIM: usize = 48;
// Representation 2 stores reachable short suffixes in alphabet order. Zero
// retains the original empty key. Longer features keep their hashed rows.
const LETTERS: usize = 33;
const ONE: usize = 1 + LETTERS;
const TWO: usize = 1 + ONE * LETTERS;
const BAND: usize = 8192;
const SUFFIX_ROWS: usize = ONE + TWO + 3 * BAND;

#[inline]
pub(super) fn suffix_row(depth: usize, code: u32) -> usize {
    match depth {
        0 => code as usize,
        // The second letter from the end is zero for a one-letter word.
        1 => ONE + (code / 37) as usize * LETTERS + (code % 37) as usize,
        _ => ONE + TWO + BAND * (depth - 2) + index(code),
    }
}
const FEATURES: usize = 4 * DIM;
pub(super) const LEFT: usize = 3;
pub(super) const CONTEXT_WIDTH: usize = LEFT * FEATURES;
pub(super) const ROLE_LIMIT: usize = 512;
pub(super) const LIMIT: usize = 12;
pub(super) type Features = [f32; CONTEXT_WIDTH];

pub(super) fn float(bytes: &[u8]) -> f32 {
    f32::from_le_bytes(bytes.try_into().expect("checked crystal float"))
}
fn scalar(r: &mut Reader<'_>) -> Result<f32> {
    let f = float(r.take(4)?);
    if f.abs() <= 32. {
        Ok(f)
    } else {
        Err("invalid context scalar")
    }
}

/// The embedding tables stay in the read-only segment. Read one row at a time.
pub(super) struct QuantizedRows<'a> {
    encoded: &'a [u8],
    stride: usize,
}

impl<'a> QuantizedRows<'a> {
    pub(super) fn open(reader: &mut Reader<'a>, rows: usize, width: usize) -> Result<Self> {
        let stride = width.checked_add(4).ok_or("column overflow")?;
        let encoded = reader.take(stride.checked_mul(rows).ok_or("row overflow")?)?;
        for row in encoded.chunks_exact(stride) {
            let scale = float(&row[..4]);
            if !(scale > 0. && scale <= 1.) || row[4..].contains(&128) {
                return Err("invalid signed crystal row");
            }
        }
        Ok(Self { encoded, stride })
    }

    pub(super) fn add(&self, index: usize, dst: &mut [f32]) {
        debug_assert_eq!(dst.len() + 4, self.stride);
        let start = index * self.stride;
        let row = &self.encoded[start..start + self.stride];
        let scale = float(&row[..4]);
        for (v, &code) in dst.iter_mut().zip(&row[4..]) {
            *v += scale * (code as i8) as f32;
        }
    }
}

/// Dense layers fit in memory and use the same dot product as the centres.
struct Layer {
    affine: Rows,
    bias: Vec<f32>,
}
impl Layer {
    fn read(r: &mut Reader<'_>, n: usize, d: usize) -> Result<Self> {
        let values = QuantizedRows::open(r, n, d)?;
        let mut a = vec![0.; n * d];
        for (i, row) in a.chunks_exact_mut(d).enumerate() {
            values.add(i, row);
        }
        let bias = (0..n).map(|_| scalar(r)).collect::<Result<Vec<_>>>()?;
        Ok(Self {
            affine: Rows::new(a, d),
            bias,
        })
    }
    #[inline]
    fn run(&self, x: &[f32], out: &mut [f32], relu: bool) {
        self.affine.scores(x, out);
        self.activate(out, relu);
    }

    #[inline]
    fn activate(&self, out: &mut [f32], relu: bool) {
        for (v, b) in out.iter_mut().zip(&self.bias) {
            *v += b;
            if relu {
                *v = v.max(0.);
            }
        }
    }
}

pub(super) struct Head<'a, const WIDTH: usize, const FIRST: usize, const SECOND: usize> {
    words: usize,
    embeddings: QuantizedRows<'a>,
    first: Layer,
    second: Layer,
    roles: Layer,
    pub(super) coefficient: f32,
    pub(super) scale: f32,
}

pub(super) type Inflection<'a> = Head<'a, CONTEXT_WIDTH, 320, 192>;
const RESOLVER_FIRST: usize = 288;
const RESOLVER_SECOND: usize = 144;
pub(super) type Resolver<'a> =
    Head<'a, { CONTEXT_WIDTH + FEATURES }, RESOLVER_FIRST, RESOLVER_SECOND>;
fn index(code: u32) -> usize {
    (code.wrapping_mul(2_654_435_761) >> 19) as usize
}
pub(super) fn number(ch: char) -> u32 {
    if ch == 'ё' {
        33
    } else {
        (ch as u32) - ('а' as u32) + 1
    }
}

impl<'a, const WIDTH: usize, const FIRST: usize, const SECOND: usize>
    Head<'a, WIDTH, FIRST, SECOND>
{
    pub(super) fn read(
        data: &'a [u8],
        magic: &[u8; 8],
        relations: &Relations<'_>,
        max_scale: f32,
    ) -> Result<Self> {
        let mut rd = Reader::package(data, magic)?;
        let words = relations.forms.len();
        let roles = relations.tags.len();
        if rd.take(32)? != relations.snapshot
            || rd.count(500_000)? != words
            || rd.count(ROLE_LIMIT)? != roles
            || rd.byte()? != 2
        {
            return Err("unbound grammar tables");
        }
        let coefficient = scalar(&mut rd)?;
        let scale = scalar(&mut rd)?;
        if !(0.0..=1.0).contains(&coefficient)
            || !(0.0..=max_scale).contains(&scale)
            || coefficient + scale == 0.
        {
            return Err("grammar calibration");
        }
        let embeddings = QuantizedRows::open(&mut rd, words + 2 + SUFFIX_ROWS, DIM)?;
        let mut blank = [0.; DIM];
        embeddings.add(0, &mut blank);
        if blank != [0.; DIM] {
            return Err("nonzero context padding");
        }
        let first = Layer::read(&mut rd, FIRST, WIDTH)?;
        let second = Layer::read(&mut rd, SECOND, FIRST)?;
        let roles = Layer::read(&mut rd, roles, SECOND)?;
        rd.finish()?;
        Ok(Self {
            words,
            embeddings,
            first,
            second,
            roles,
            coefficient,
            scale,
        })
    }

    pub(super) fn logits(&self, x: &[f32; WIDTH], role: &mut [f32]) {
        let mut first = [0.; FIRST];
        let mut second = [0.; SECOND];
        self.first.run(x, &mut first, true);
        self.second.run(&first, &mut second, true);
        self.roles.run(&second, role, false);
    }

    pub(super) fn project_left(
        &self,
        ctx: &str,
        r: &Relations<'_>,
        out: &mut [f32; WIDTH],
    ) -> bool {
        let text = ctx.rsplit(['.', '!', '?', '\n']).next().unwrap_or("");
        let mut present = false;
        for (i, s) in text
            .rsplit(|c| !cyrillic(c) && !matches!(c, 'А'..='Я' | 'Ё'))
            .filter(|s| !s.is_empty())
            .take(LEFT)
            .enumerate()
        {
            if s.len() > 96 {
                return false;
            }
            let lower;
            let word = if s.chars().all(cyrillic) {
                s
            } else {
                lower = s.to_lowercase();
                &lower
            };
            self.project(word, r.forms.find(word.as_bytes()), LEFT - 1 - i, out);
            present = true;
        }
        present
    }

    pub(super) fn project(
        &self,
        word: &str,
        surface: Option<usize>,
        position: usize,
        x: &mut [f32; WIDTH],
    ) {
        let start = position * FEATURES;
        let x = &mut x[start..start + FEATURES];
        self.embeddings
            .add(surface.unwrap_or(self.words) + 1, &mut x[..DIM]);
        let base = self.words + 2;
        let mut h = 0;
        let mut p = 1;
        let mut chars = word.chars().rev().map(number);
        for d in 0..4 {
            if let Some(ch) = chars.next() {
                h += p * ch;
                p *= 37;
            }
            let j = (1 + d / 2) * DIM;
            self.embeddings
                .add(base + suffix_row(d, h), &mut x[j..j + DIM]);
        }
        let pre = word.chars().take(2).map(number).fold(0, |t, v| t * 37 + v);
        let last = word.chars().next_back().map(number).unwrap_or(0);
        self.embeddings
            .add(base + suffix_row(4, 37 * pre + last), &mut x[3 * DIM..]);
    }
}
impl Inflection<'_> {
    pub(super) fn mix(&self, features: &Features, prob: &mut [f32]) {
        let mut role = [0.; ROLE_LIMIT];
        let role = &mut role[..prob.len()];
        self.logits(features, role);
        let mut max = f32::NEG_INFINITY;
        for (v, p) in role.iter_mut().zip(prob.iter()) {
            *v = self.coefficient * p.max(f32::MIN_POSITIVE).ln() + self.scale * *v;
            max = max.max(*v);
        }
        let mut sum = 0.;
        for v in role.iter_mut() {
            *v = (*v - max).max(-80.).exp();
            sum += *v
        }
        for (p, g) in prob.iter_mut().zip(role.iter()) {
            *p = *g / sum;
        }
    }
}

impl Resolver<'_> {
    /// The caller retains the partial sums only for this candidate list.
    /// The first three slots are fixed. Continue the dot product with each
    /// lemma in order, then add bias and apply ReLU exactly once.
    pub(super) fn project_roles(
        &self,
        x: &[f32; CONTEXT_WIDTH + FEATURES],
        prefix: &mut Option<[f32; RESOLVER_FIRST]>,
        mass: &[f32; ROLE_LIMIT],
        role: &mut [f32],
    ) {
        let common = prefix.get_or_insert_with(|| {
            let mut a = [std::iter::empty::<f32>().sum::<f32>(); RESOLVER_FIRST];
            self.first
                .affine
                .continue_rows(0, &x[..CONTEXT_WIDTH], &mut a);
            a
        });
        let mut first = *common;
        self.first
            .affine
            .continue_rows(CONTEXT_WIDTH, &x[CONTEXT_WIDTH..], &mut first);
        self.first.activate(&mut first, true);
        let mut second = [0.; RESOLVER_SECOND];
        self.second.run(&first, &mut second, true);
        // Only positive-mass roles contribute to the maximum or normalizer.
        for (i, value) in role.iter_mut().enumerate() {
            if mass[i] > 0. {
                *value = self.roles.affine.one_row(i, &second) + self.roles.bias[i];
            }
        }
        #[cfg(test)]
        {
            let mut dense = [0.; ROLE_LIMIT];
            self.logits(x, &mut dense[..role.len()]);
            for (i, value) in role.iter().enumerate() {
                if mass[i] > 0. {
                    assert_eq!(value.to_bits(), dense[i].to_bits(), "resolver role {i}");
                }
            }
        }
    }
}
