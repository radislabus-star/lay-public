//! The LAY23D01 loader and frozen numeric R13 inference from lead/src/l23.
//! Keep the f32 feature operations, tree accumulator, and rounding identical.

use forest13::Models;
use lexicon::Lexicon;
use observed13::Profiles;

pub(super) use forest13::Features;
pub(super) use observed13::{List, Slot};

#[derive(Clone, Copy)]
pub(super) enum Head {
    Role,
    Word,
    Within,
}

pub(super) struct Model {
    lexicon: Lexicon,
    profiles: Profiles,
    models: Models,
}

fn section<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (size, tail) = input.split_at_checked(4)?;
    let len = u32::from_le_bytes(size.try_into().ok()?) as usize;
    let (block, tail) = tail.split_at_checked(len)?;
    *input = tail;
    Some(block)
}

impl Model {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 32 * 1024 * 1024 {
            return None;
        }
        let mut input = bytes.strip_prefix(b"LAY23D01")?;
        let vocabulary = section(&mut input)?;
        let tags = section(&mut input)?;
        let table = section(&mut input)?;
        let rules = section(&mut input)?;
        if !input.is_empty() {
            return None;
        }
        let lexicon = Lexicon::read(vocabulary, tags)?;
        let profiles = Profiles::read(table)?;
        if !profiles.lexicon_size_matches(lexicon.count()) {
            return None;
        }
        let models = Models::read(rules)?;
        Some(Self {
            lexicon,
            profiles,
            models,
        })
    }

    pub(super) fn word(&self, text: &str) -> u32 {
        self.lexicon.word(text)
    }

    pub(super) fn role(&self, tag: &str) -> Option<(u8, bool)> {
        self.lexicon.role(tag)
    }

    pub(super) fn context(&self, left: &str) -> Option<[u32; 6]> {
        (!left.contains('\0')).then(|| self.lexicon.context(left))
    }

    pub(super) fn features(&self, q: &List<'_>, i: usize) -> Features {
        self.profiles.build(q, i)
    }

    pub(super) fn predict(&self, features: &Features, head: Head) -> u32 {
        let forest = match head {
            Head::Role => &self.models.role,
            Head::Word => &self.models.word,
            Head::Within => &self.models.within,
        };
        forest.predict(features)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_model_framing_is_rejected() {
        for bytes in [
            &b""[..],
            b"LAY23D01",
            b"LAY23D01\xff\xff\xff\xff",
            b"LAY23D01\0\0\0\0aaaa",
        ] {
            assert!(Model::read(bytes).is_none());
        }
    }
}

mod lexicon {
    //! Numeric evidence uses one-based lexical IDs. Zero denotes OOV or absent evidence.
    //! Unknown words still have a suffix ID and retain their local identity in the list.
    pub(super) struct Lexicon {
        text: Box<str>,
        offset: Box<[u32]>,
        tags: Box<[(Box<str>, u8, bool)]>,
    }

    impl Lexicon {
        pub(super) fn read(words: &[u8], mut roles: &[u8]) -> Option<Self> {
            let text = std::str::from_utf8(words).ok()?;
            if words.len() > u32::MAX as usize || !text.ends_with('\n') {
                return None;
            }
            let mut last = "";
            let mut offsets = vec![0];
            let mut pos = 0;
            for word in text.split_terminator('\n') {
                if word.is_empty() || last >= word || word.contains(['\0', '\r', '\t']) {
                    return None;
                }
                last = word;
                pos += word.len() + 1;
                offsets.push(pos as u32);
            }
            let mut tags = Vec::with_capacity(193);
            for id in 0u8..193 {
                let (&len, tail) = roles.split_first()?;
                let (&marked, tail) = tail.split_first()?;
                if marked > 1 || len == 0 {
                    return None;
                }
                let (s, rest) = tail.split_at_checked(len as usize)?;
                let tag = std::str::from_utf8(s).ok()?;
                if !tag.bytes().all(|c| c.is_ascii_graphic()) {
                    return None;
                }
                tags.push((Box::<str>::from(tag), id, marked != 0));
                roles = rest;
            }
            tags.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            if !roles.is_empty() || tags.windows(2).any(|p| p[0].0 == p[1].0) {
                return None;
            }
            Some(Self {
                text: Box::from(text),
                offset: offsets.into_boxed_slice(),
                tags: tags.into_boxed_slice(),
            })
        }
        pub(super) fn count(&self) -> usize {
            self.offset.len() - 1
        }
        fn token(&self, rank: usize) -> &str {
            &self.text[self.offset[rank] as usize..self.offset[rank + 1] as usize - 1]
        }
        pub(super) fn word(&self, word: &str) -> u32 {
            if word.is_empty() {
                return 0;
            }
            let (mut begin, mut end) = (0, self.count());
            while begin < end {
                let i = begin + (end - begin) / 2;
                match self.token(i).cmp(word) {
                    std::cmp::Ordering::Less => begin = i + 1,
                    std::cmp::Ordering::Greater => end = i,
                    std::cmp::Ordering::Equal => return (i + 1) as u32,
                }
            }
            0
        }
        pub(super) fn role(&self, name: &str) -> Option<(u8, bool)> {
            let i = self
                .tags
                .binary_search_by(|tag| tag.0.as_ref().cmp(name))
                .ok()?;
            Some((self.tags[i].1, self.tags[i].2))
        }
        pub(super) fn context(&self, text: &str) -> [u32; 6] {
            let mut ids = [0; 6];
            for (i, w) in text.split_whitespace().rev().take(3).enumerate() {
                ids[i] = self.word(w);
                ids[i + 3] = suffix(w);
            }
            ids
        }
    }

    fn suffix(s: &str) -> u32 {
        let Some((at, _)) = s.char_indices().rev().take(3).last() else {
            return 0;
        };
        s[at..].chars().fold(1, |v, c| {
            v * 35
                + match c {
                    'а'..='я' => c as u32 - 'а' as u32 + 1,
                    'ё' => 33,
                    _ => 34,
                }
        })
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn suffix_retains_missing_unknown_and_yo() {
            assert_eq!(suffix(""), 0);
            assert_eq!(suffix("а"), 36);
            assert_eq!(suffix("ё"), 68);
            assert_eq!(suffix("x"), 69);
            assert_eq!(suffix("яЁё"), ((35 + 32) * 35 + 34) * 35 + 33);
            assert_eq!(suffix("гдяЁё"), suffix("яЁё"));
        }
        fn tags() -> Vec<u8> {
            (0..193)
                .flat_map(|i| {
                    let tag = format!("R{i}");
                    [vec![tag.len() as u8, (i % 2) as u8], tag.into_bytes()].concat()
                })
                .collect()
        }
        #[test]
        fn global_ids_are_stable_across_sorted_and_unknown_tokens() {
            let roles = tags();
            let data = "а\nбб\nёж\n".as_bytes();
            let l = Lexicon::read(data, &roles).unwrap();
            assert_eq!([l.word("а"), l.word("бб"), l.word("ёж")], [1, 2, 3]);
            assert_eq!(l.word(""), 0);
            assert_eq!(l.word("ба"), 0);
            assert_eq!(l.role("R17"), Some((17, true)));
            assert_eq!(l.role("R20"), Some((20, false)));
            assert_eq!(l.role("R193"), None);
            assert_eq!(&l.context("а ёж а\u{a0}ба")[..3], &[0, 1, 3]);
            assert_eq!(l.context("  "), [0; 6]);
            for bad in ["", "а", "б\nа\n", "а\nа\n", "а\n\n", "\0\n"] {
                assert!(Lexicon::read(bad.as_bytes(), &roles).is_none());
            }
            assert!(Lexicon::read(data, &roles[1..]).is_none());
        }
    }
}

mod forest13 {
    //! Research-only evaluator for tagged, finite f32 feature vectors.
    const COUNT: usize = 120;
    pub type Features = [f32; 56];
    #[derive(Clone, Copy, Default)]
    struct Split {
        cut: f32,
        column: u8,
        lower: i8,
        upper: i8,
    }
    #[derive(Clone, Default)]
    struct Tree {
        nodes: [Split; 30],
        value: [f64; 31],
    }
    pub struct Forest {
        index: Vec<Column>,
        leaves: Vec<[f64; 32]>,
    }
    struct Column {
        feature: usize,
        cuts: Vec<f32>,
        rows: Vec<[u32; COUNT]>,
    }
    pub struct Models {
        pub role: Forest,
        pub word: Forest,
        pub within: Forest,
    }
    impl Models {
        pub fn read(bytes: &[u8]) -> Option<Self> {
            if bytes.len() != 8 + COUNT * 3 * (8 * 30 + 31 * 8) || &bytes[..8] != b"Q73R13A1" {
                return None;
            }
            let mut trees = Vec::with_capacity(COUNT * 3);
            for block in bytes[8..].chunks_exact(488) {
                let mut t = Tree::default();
                for (i, p) in block[..240].chunks_exact(8).enumerate() {
                    let cut = f32::from_le_bytes(p[4..].try_into().ok()?);
                    let valid = |v: i8| (-31..0).contains(&v) || (i as i8 + 1..30).contains(&v);
                    if p[0] >= 56
                        || p[3] != 0
                        || !cut.is_finite()
                        || !valid(p[1] as i8)
                        || !valid(p[2] as i8)
                    {
                        return None;
                    }
                    t.nodes[i] = Split {
                        column: p[0],
                        cut,
                        lower: p[1] as i8,
                        upper: p[2] as i8,
                    };
                }
                for (v, p) in t.value.iter_mut().zip(block[240..].chunks_exact(8)) {
                    *v = f64::from_le_bytes(p.try_into().ok()?);
                    if !v.is_finite() {
                        return None;
                    }
                }
                trees.push(t);
            }
            let within = Forest::build(trees.split_off(COUNT * 2))?;
            let word = Forest::build(trees.split_off(COUNT))?;
            Some(Self {
                role: Forest::build(trees)?,
                word,
                within,
            })
        }
    }
    impl Forest {
        fn build(trees: Vec<Tree>) -> Option<Self> {
            if trees.len() != COUNT {
                return None;
            }
            type Event = (f32, usize, u32);
            let mut events: [Vec<Event>; 56] = std::array::from_fn(|_| Vec::new());
            let mut leaves = Vec::with_capacity(COUNT);
            // Equal leaves in different subtrees must still have distinct bit positions.
            for (tree_id, tree) in trees.iter().enumerate() {
                struct Walk<'a> {
                    tree: &'a Tree,
                    tree_id: usize,
                    events: &'a mut [Vec<Event>; 56],
                    seen: u32,
                    used: u32,
                    n: usize,
                    values: [f64; 32],
                }
                impl Walk<'_> {
                    fn visit(&mut self, ix: i8) -> Option<u32> {
                        if ix < 0 {
                            let j = (!ix) as usize;
                            if self.used & (1 << j) != 0 || self.n >= 31 {
                                return None;
                            }
                            self.used |= 1 << j;
                            let mark = 1 << self.n;
                            self.values[self.n] = self.tree.value[j];
                            self.n += 1;
                            return Some(mark);
                        }
                        if self.seen & (1 << ix) != 0 {
                            return None;
                        }
                        self.seen |= 1 << ix;
                        let s = self.tree.nodes[ix as usize];
                        let left = self.visit(s.lower)?;
                        let right = self.visit(s.upper)?;
                        self.events[s.column as usize].push((s.cut, self.tree_id, left));
                        Some(left | right)
                    }
                }
                let mut w = Walk {
                    tree,
                    tree_id,
                    events: &mut events,
                    seen: 0,
                    used: 0,
                    n: 0,
                    values: [0.0; 32],
                };
                if w.visit(0)? != 0x7fff_ffff || w.n != 31 {
                    return None;
                }
                leaves.push(w.values);
            }
            let mut index = Vec::with_capacity(56);
            for (feature, mut e) in events.into_iter().enumerate() {
                if e.is_empty() {
                    continue;
                }
                e.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let mut cuts: Vec<_> = e.iter().map(|x| x.0).collect();
                cuts.dedup();
                cuts.shrink_to_fit();
                let mut rows = Vec::with_capacity(cuts.len());
                let mut bits = [0_u32; COUNT];
                let mut at = 0;
                for &cut in &cuts {
                    while at < e.len() && e[at].0 == cut {
                        let (_, t, left) = e[at];
                        bits[t] |= left;
                        at += 1;
                    }
                    rows.push(bits);
                }
                if at != e.len() {
                    return None;
                }
                index.push(Column {
                    feature,
                    cuts,
                    rows,
                });
            }
            Some(Self { index, leaves })
        }
        pub fn predict(&self, x: &Features) -> u32 {
            let mut skip = [0u32; COUNT];
            for col in &self.index {
                let v = x[col.feature];
                let n = col.cuts.partition_point(|&c| c < v);
                if n > 0 {
                    let row = &col.rows[n - 1];
                    for j in 0..COUNT {
                        skip[j] |= row[j]
                    }
                }
            }
            let mut raw = 0.0;
            for (t, s) in self.leaves.iter().zip(skip) {
                raw += t[s.trailing_ones() as usize];
            }
            ((1. / (1. + (-raw).exp())) * 1_000_000.).round_ties_even() as u32
        }
    }
}

mod observed13 {
    //! Numeric observation stage for the laboratory prototype.
    //! Words and lemmas are indices, local lemma equality is supplied independently.
    use super::forest13::Features;
    #[derive(Default)]
    pub struct Slot {
        pub word: u32,
        pub lemma: u32,
        pub raw: f32,
        pub rel: f32,
        pub role: u8,
        pub length: u8,
        pub original: u8,
        pub common: u8,
        pub marked: u8,
        pub identity: u8,
    }
    pub struct List<'a> {
        pub slots: &'a [Slot],
        pub width: u8,
        pub current: usize,
        pub context: [u32; 6],
    }
    fn take<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
        let (p, r) = data.split_at_checked(N)?;
        *data = r;
        p.try_into().ok()
    }
    fn words(data: &mut &[u8]) -> Option<Vec<u32>> {
        let n = u32::from_le_bytes(take(data)?) as usize;
        let (p, r) = data.split_at_checked(n.checked_mul(4)?)?;
        *data = r;
        Some(
            p.chunks_exact(4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                .collect(),
        )
    }
    fn freq(t: &[u32], id: u32) -> u32 {
        if id == 0 {
            0
        } else {
            t.get(id as usize).copied().unwrap_or(0)
        }
    }
    struct Context {
        stop: Vec<u32>,
        total: Vec<u32>,
        matches: Vec<u32>,
    }
    impl Context {
        fn row(&self, i: u32, role: u8) -> (u32, u32) {
            let n = freq(&self.total, i);
            if n == 0 {
                return (0, 0);
            }
            let j = i as usize;
            let p = &self.matches[self.stop[j - 1] as usize..self.stop[j] as usize];
            let h = if p.len() <= 8 {
                p.iter().find(|x| **x as u8 == role).map(|x| x >> 8)
            } else {
                p.binary_search_by_key(&role, |x| *x as u8)
                    .ok()
                    .map(|idx| p[idx] >> 8)
            };
            (n, h.unwrap_or(0))
        }
    }
    pub struct Profiles {
        meta: Vec<f32>,
        prior: Vec<f64>,
        word: Vec<u32>,
        lemma: Vec<u32>,
        ct: Vec<Context>,
    }
    impl Profiles {
        pub fn read(mut bytes: &[u8]) -> Option<Self> {
            if &take::<8>(&mut bytes)? != b"Q73CTX01" {
                return None;
            }
            let meta: Vec<f32> = words(&mut bytes)?.into_iter().map(f32::from_bits).collect();
            if meta.len() != 193 * 5 || !meta.iter().all(|v| v.is_finite()) {
                return None;
            }
            let len = u32::from_le_bytes(take(&mut bytes)?);
            if len != 193 {
                return None;
            }
            let mut prior = vec![];
            for _ in 0..len {
                let p = f64::from_le_bytes(take(&mut bytes)?);
                if !(p > 0.0 && p <= 1.0) {
                    return None;
                }
                prior.push(p);
            }
            let word = words(&mut bytes)?;
            let lemma = words(&mut bytes)?;
            let mut ct = vec![];
            for _ in 0..6 {
                let stop = words(&mut bytes)?;
                let total = words(&mut bytes)?;
                let matches = words(&mut bytes)?;
                if stop.len() != total.len() || stop.last().copied()? as usize != matches.len() {
                    return None;
                }
                let mut begin = 0;
                for (&end, &n) in stop.iter().zip(&total) {
                    let ks = matches.get(begin..end as usize)?;
                    if ks.iter().any(|v| *v as u8 >= 193 || *v >> 8 == 0)
                        || ks.windows(2).any(|p| p[0] as u8 >= p[1] as u8)
                        || ks.iter().map(|v| (v >> 8) as u64).sum::<u64>() != n as u64
                    {
                        return None;
                    }
                    begin = end as usize;
                }
                ct.push(Context {
                    stop,
                    total,
                    matches,
                });
            }
            if !bytes.is_empty() {
                return None;
            }
            Some(Self {
                meta,
                prior,
                word,
                lemma,
                ct,
            })
        }
        pub(super) fn lexicon_size_matches(&self, n: usize) -> bool {
            self.word.len() == n + 1
                && self.lemma.len() == n + 1
                && self.ct[..3].iter().all(|c| c.stop.len() <= n + 1)
                && self.ct[3..]
                    .iter()
                    .all(|c| c.stop.len() <= 2 * 35usize.pow(3))
        }
        pub fn build(&self, q: &List, i: usize) -> Features {
            let a = q.slots;
            let p = &a[i];
            let base = &a[0];
            let r = p.role as usize;
            let mut first = i;
            let mut sum = 0.0f64;
            let mut count = 0;
            let mut lm_sum = 0.0f64;
            let mut lm_count = 0;
            let mut other = 0.0f32;
            for (j, e) in a.iter().enumerate() {
                if j > 0 {
                    other = other.max(e.rel);
                }
                if e.role == p.role {
                    first = first.min(j);
                    sum += f64::from(e.rel);
                    count += 1;
                }
                if i == j || (p.lemma != 0 && e.lemma == p.lemma) {
                    lm_sum += f64::from(e.rel);
                    lm_count += 1;
                }
            }
            // Fixture uses the frozen f32 reduce-at order: keep the first item
            // separate and reduce at most 11 subsequent items (8 at a time).
            let rest = &a[1..];
            let (mut subtotal, tail) = if rest.len() < 8 {
                (0.0, rest)
            } else {
                let pair = |j: usize| rest[j].rel + rest[j + 1].rel;
                (((pair(0) + pair(2)) + (pair(4) + pair(6))), &rest[8..])
            };
            for e in tail {
                subtotal += e.rel;
            }
            let total = base.rel + subtotal;
            let mut x = [0f32; 56];
            let same_lemma = i == 0 || (base.lemma != 0 && p.lemma == base.lemma);
            x[..23].copy_from_slice(&[
                i as f32,
                a.len() as f32,
                p.original as f32,
                q.width as f32,
                p.length as f32,
                (p.length - q.width) as f32,
                p.common as f32,
                p.raw,
                p.rel,
                p.rel / total,
                total,
                other,
                u8::from(same_lemma) as f32,
                lm_sum as f32,
                lm_count as f32,
                r as f32,
                u8::from(first == i) as f32,
                a[first].rel,
                sum as f32,
                count as f32,
                base.role as f32,
                u8::from(base.role == p.role) as f32,
                p.marked as f32,
            ]);
            x[23..28].copy_from_slice(&self.meta[5 * r..5 * r + 5]);
            let hat = self.prior[r];
            x[28] = hat as f32;
            let wf = freq(&self.word, p.word);
            let lf = freq(&self.lemma, p.lemma);
            x[29] = wf as f32;
            x[30] = lf as f32;
            x[31] = ((wf as f64 + 1.) / (lf as f64 + 1.)) as f32;
            for d in 0..6 {
                let (n, c) = self.ct[d].row(q.context[d], p.role);
                let level = c as f64 + 6. * hat;
                let normal = n as f64 + 6.;
                x[32 + d * 4..36 + d * 4].copy_from_slice(&[
                    n as f32,
                    c as f32,
                    (level / normal) as f32,
                    ((level + 0.25) / (normal * hat + 0.25)) as f32,
                ]);
            }
            x
        }
    }
}
