use std::cmp::Ordering;

pub(super) const PAIR_WIDTH: usize = 167;
pub(super) const MIX_WIDTH: usize = PAIR_WIDTH + 22;
const RISK_WIDTH: usize = 98;
const TREE_NODE_BYTES: usize = 16;
const FEATURE_MASK: u32 = 0xffff;
const ZERO_MISSING: u32 = 1 << 16;
const DEFAULT_LEFT: u32 = 1 << 17;

struct Read<'a>(&'a [u8]);

impl<'a> Read<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(head)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn f64(&mut self) -> Option<f64> {
        let value = f64::from_le_bytes(self.take(8)?.try_into().ok()?);
        value.is_finite().then_some(value)
    }

    fn text(&mut self) -> Option<&'a str> {
        let len = self.u8()? as usize;
        std::str::from_utf8(self.take(len)?).ok()
    }

    fn varint(&mut self) -> Option<u32> {
        let mut result = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.u8()?;
            if shift == 28 && byte > 15 {
                return None;
            }
            result |= u32::from(byte & 0x7f) << shift;
            if byte < 128 {
                return Some(result);
            }
        }
        None
    }
}

fn word_at(bytes: &[u8], index: usize) -> usize {
    let at = 4 * index;
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

struct Forest<'a> {
    width: usize,
    roots: &'a [u8],
    nodes: &'a [u8],
}

impl<'a> Forest<'a> {
    fn read(reader: &mut Read<'a>, expected_width: usize) -> Option<Self> {
        let width = reader.u32()? as usize;
        let trees = reader.u32()? as usize;
        let nodes = reader.u32()? as usize;
        if width != expected_width || trees != 96 || !(trees..=61 * trees).contains(&nodes) {
            return None;
        }
        let roots = reader.take(trees.checked_mul(4)?)?;
        let nodes = reader.take(nodes.checked_mul(TREE_NODE_BYTES)?)?;
        let forest = Self {
            width,
            roots,
            nodes,
        };

        let mut lower = 0;
        for tree in 0..trees {
            let root = word_at(roots, tree);
            let upper = if tree + 1 == trees {
                nodes.len() / TREE_NODE_BYTES
            } else {
                word_at(roots, tree + 1)
            };
            if root != lower || upper <= root || upper > nodes.len() / TREE_NODE_BYTES {
                return None;
            }
            for index in root..upper {
                let (right, flags, value) = forest.node(index);
                if !value.is_finite()
                    || flags & !(FEATURE_MASK | ZERO_MISSING | DEFAULT_LEFT) != 0
                    || (right == 0 && flags != 0)
                    || (right != 0
                        && (right <= index + 1
                            || right >= upper
                            || (flags & FEATURE_MASK) as usize >= width))
                {
                    return None;
                }
            }
            lower = upper;
        }
        Some(forest)
    }

    fn node(&self, index: usize) -> (usize, u32, f64) {
        let at = TREE_NODE_BYTES * index;
        let mut reader = Read(&self.nodes[at..at + TREE_NODE_BYTES]);
        (
            reader.u32().unwrap() as usize,
            reader.u32().unwrap(),
            f64::from_le_bytes(reader.0.try_into().unwrap()),
        )
    }

    fn predict(&self, x: &[f32]) -> f64 {
        debug_assert_eq!(x.len(), self.width);
        let mut sum = 0.0;
        for tree in 0..self.roots.len() / 4 {
            let mut index = word_at(self.roots, tree);
            loop {
                let (right, flags, value) = self.node(index);
                if right == 0 {
                    sum += value;
                    break;
                }
                let raw = x[(flags & FEATURE_MASK) as usize];
                // LightGBM's dense input adapter omits near-zero entries.
                let zero = raw.abs() <= 1e-35_f32;
                let feature = if zero { 0.0 } else { f64::from(raw) };
                let left = if zero && flags & ZERO_MISSING != 0 {
                    flags & DEFAULT_LEFT != 0
                } else {
                    feature <= value
                };
                index = if left { index + 1 } else { right };
            }
        }
        sum
    }
}

struct RiskTerm<'a> {
    name: &'a str,
    mean: f64,
    scale: f64,
    weights: [f64; 2],
}

struct Risk<'a> {
    bias: [f64; 2],
    terms: Vec<RiskTerm<'a>>,
}

impl<'a> Risk<'a> {
    fn read(reader: &mut Read<'a>) -> Option<Self> {
        if reader.u16()? as usize != RISK_WIDTH {
            return None;
        }
        let bias = [reader.f64()?, reader.f64()?];
        let mut terms = Vec::with_capacity(RISK_WIDTH);
        for _ in 0..RISK_WIDTH {
            let name = reader.text()?;
            let mean = reader.f64()?;
            let scale = reader.f64()?;
            if scale <= 0.0 || name.is_empty() {
                return None;
            }
            let weights = [reader.f64()?, reader.f64()?];
            terms.push(RiskTerm {
                name,
                mean,
                scale,
                weights,
            });
        }
        Some(Self { bias, terms })
    }

    fn action(&self, mut feature: impl FnMut(&str) -> f64) -> [f64; 2] {
        let mut sums = [Fsum::default(), Fsum::default()];
        for term in &self.terms {
            let z = (feature(term.name) - term.mean) / term.scale;
            for (sum, &weight) in sums.iter_mut().zip(&term.weights) {
                sum.push(weight * z);
            }
        }
        std::array::from_fn(|i| self.bias[i] + sums[i].value())
    }
}

// Use non-overlapping partials and the same final rounding as math.fsum.
struct Fsum {
    partials: [f64; RISK_WIDTH],
    len: usize,
}

impl Default for Fsum {
    fn default() -> Self {
        Self {
            partials: [0.0; RISK_WIDTH],
            len: 0,
        }
    }
}

impl Fsum {
    fn push(&mut self, mut x: f64) {
        let mut end = 0;
        for i in 0..self.len {
            let mut y = self.partials[i];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                self.partials[end] = lo;
                end += 1;
            }
            x = hi;
        }
        if x != 0.0 {
            self.partials[end] = x;
            end += 1;
        }
        self.len = end;
    }

    fn value(&self) -> f64 {
        let Some((&last, partials)) = self.partials[..self.len].split_last() else {
            return 0.0;
        };
        let mut hi = last;
        for (i, &y) in partials.iter().enumerate().rev() {
            let x = hi;
            hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                if i > 0 && (lo > 0.0) == (partials[i - 1] > 0.0) {
                    let twice = lo * 2.0;
                    let rounded = hi + twice;
                    if twice == rounded - hi {
                        hi = rounded;
                    }
                }
                break;
            }
        }
        hi
    }
}

struct Lemmas<'a> {
    prior: [f64; 12],
    offsets: &'a [u8],
    records: &'a [u8],
}

impl<'a> Lemmas<'a> {
    fn read(reader: &mut Read<'a>) -> Option<Self> {
        let mut prior = [0.0; 12];
        for value in &mut prior {
            *value = reader.f64()?;
            if *value <= 0.0 {
                return None;
            }
        }
        if (prior.iter().sum::<f64>() - 1.0).abs() > 1e-12 {
            return None;
        }
        let count = reader.u32()? as usize;
        let offsets = reader.take(count.checked_add(1)?.checked_mul(4)?)?;
        let records = reader.take(word_at(offsets, count))?;
        let result = Self {
            prior,
            offsets,
            records,
        };
        let mut previous = "";
        if word_at(offsets, 0) != 0 {
            return None;
        }
        for i in 0..count {
            let mut record = result.record(i)?;
            let lemma = record.text()?;
            if lemma <= previous {
                return None;
            }
            previous = lemma;
            for _ in 0..12 {
                record.varint()?;
            }
            if !record.0.is_empty() {
                return None;
            }
        }
        Some(result)
    }

    fn record(&self, row: usize) -> Option<Read<'a>> {
        Some(Read(self.records.get(
            word_at(self.offsets, row)..word_at(self.offsets, row + 1),
        )?))
    }

    fn counts(&self, lemma: &str) -> Option<[u32; 12]> {
        let mut lo = 0;
        let mut hi = self.offsets.len() / 4 - 1;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let mut record = self.record(mid)?;
            match record.text()?.cmp(lemma) {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => {
                    let mut counts = [0; 12];
                    for n in &mut counts {
                        *n = record.varint()?;
                    }
                    return Some(counts);
                }
            }
        }
        None
    }

    fn features(&self, lemma: &str, old: usize, new: usize) -> [f32; 10] {
        let Some(counts) = self.counts(lemma) else {
            return [0.0; 10];
        };
        let total = counts.into_iter().map(u64::from).sum::<u64>() as f64;
        let posterior: [f64; 12] =
            std::array::from_fn(|i| (f64::from(counts[i]) + self.prior[i]) / (total + 1.0));
        let parts = |role: usize| {
            let case = role & !1;
            let number = role % 2;
            let case_ratio =
                (posterior[case] + posterior[case + 1]) / (self.prior[case] + self.prior[case + 1]);
            let joint_ratio = posterior[role] / self.prior[role];
            let number_ratio = posterior[number..].iter().step_by(2).sum::<f64>()
                / self.prior[number..].iter().step_by(2).sum::<f64>();
            [case_ratio, joint_ratio, number_ratio]
        };
        let a = parts(old);
        let b = parts(new);
        let mut x = [0.0; 10];
        x[0] = total.ln_1p() as f32;
        for i in 0..3 {
            x[1 + i] = a[i].ln() as f32;
            x[4 + i] = b[i].ln() as f32;
            x[7 + i] = logdiff(b[i], a[i]) as f32;
        }
        x
    }
}

pub(super) fn logdiff(a: f64, b: f64) -> f64 {
    a.max(1e-15).ln() - b.max(1e-15).ln()
}

pub(super) struct Models<'a> {
    roles: Vec<&'a str>,
    risk: Risk<'a>,
    same_case: [Forest<'a>; 2],
    number: [Forest<'a>; 2],
    lemmas: Lemmas<'a>,
}

impl<'a> Models<'a> {
    pub(super) fn from_bytes(bytes: &'a [u8]) -> Option<Self> {
        let mut reader = Read(bytes);
        if reader.take(8)? != b"E11BARE1" {
            return None;
        }
        let roles_len = reader.u16()? as usize;
        if !(1..=255).contains(&roles_len) {
            return None;
        }
        let mut roles = Vec::with_capacity(roles_len);
        for _ in 0..roles_len {
            roles.push(reader.text()?);
        }
        if roles.iter().any(|role| role.is_empty()) || !roles.windows(2).all(|p| p[0] < p[1]) {
            return None;
        }
        let risk = Risk::read(&mut reader)?;
        let same_case = [
            Forest::read(&mut reader, PAIR_WIDTH)?,
            Forest::read(&mut reader, PAIR_WIDTH)?,
        ];
        let number = [
            Forest::read(&mut reader, MIX_WIDTH)?,
            Forest::read(&mut reader, MIX_WIDTH)?,
        ];
        let lemmas = Lemmas::read(&mut reader)?;
        reader.0.is_empty().then_some(Self {
            roles,
            risk,
            same_case,
            number,
            lemmas,
        })
    }

    pub(super) fn knows_role(&self, role: &str) -> bool {
        self.roles.binary_search(&role).is_ok()
    }

    pub(super) fn risk(&self, feature: impl FnMut(&str) -> f64) -> [f64; 2] {
        self.risk.action(feature)
    }

    pub(super) fn same_case(&self, x: &[f32; PAIR_WIDTH]) -> (f64, f64) {
        let morph = self.same_case[0].predict(x);
        let spell = if morph > 0.0 {
            self.same_case[1].predict(x)
        } else {
            f64::NEG_INFINITY
        };
        (morph, spell)
    }

    pub(super) fn number(&self, x: &[f32; MIX_WIDTH]) -> (f64, f64) {
        let morph = self.number[0].predict(x);
        let spell = if morph > 0.0 {
            self.number[1].predict(x)
        } else {
            f64::NEG_INFINITY
        };
        (morph, spell)
    }

    pub(super) fn lemma(&self, lemma: &str, old: usize, new: usize) -> [f32; 10] {
        self.lemmas.features(lemma, old, new)
    }
}
