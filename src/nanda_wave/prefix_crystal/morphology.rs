//! The on-disk permutation orders projections, not duplicated strings. Each
//! posting names a lexical binding and a step within its shared paradigm.
use super::format::{Reader, Result};
use std::cmp::Ordering;

// Starts are byte offsets into immutable, validated regions of one snapshot.
// Each points past the length byte of its first word.
#[repr(C)]
#[derive(Clone, Copy)]
struct Operator {
    start: u32,
    slot: u16,
    before: u8,
    after: u8,
}

struct Paradigm {
    steps: Box<[u16]>,
    support: u32,
}

#[repr(C)]
struct Root {
    start: u32,
    class: u16,
    len: u8,
}

#[derive(Clone, Copy)]
pub(super) struct Projection<'a> {
    parts: [&'a [u8]; 3],
    pub root: usize,
    pub slot: usize,
}

impl<'a> Projection<'a> {
    #[cfg(test)]
    pub(super) fn split_for_preview(parts: [&'a str; 3]) -> Self {
        Self {
            parts: parts.map(str::as_bytes),
            root: 0,
            slot: 0,
        }
    }

    pub fn len(self) -> usize {
        self.parts.iter().map(|x| x.len()).sum::<usize>() / 2
    }

    pub fn surface(self) -> String {
        String::from_utf8(self.parts.concat()).expect("validated projection")
    }

    pub(super) fn write_surface(self, destination: &mut String) {
        let mut bytes = std::mem::take(destination).into_bytes();
        bytes.clear();
        bytes.reserve(self.parts.iter().map(|part| part.len()).sum());
        for part in self.parts {
            bytes.extend_from_slice(part);
        }
        *destination = String::from_utf8(bytes).expect("validated projection");
    }

    // The preview has already matched the prefix and bounded the suffix.
    pub(super) fn copy_tail(self, out: &mut [u8]) {
        let mut remaining = out.len();
        for part in self.parts.into_iter().rev() {
            let n = remaining.min(part.len());
            out[remaining - n..remaining].copy_from_slice(&part[part.len() - n..]);
            remaining -= n;
            if remaining == 0 {
                return;
            }
        }
        unreachable!("preview suffix longer than the projection");
    }

    fn bytes(self) -> impl Iterator<Item = u8> + 'a {
        let [a, b, c] = self.parts;
        a.iter().chain(b).chain(c).copied()
    }

    fn chars(self) -> impl Iterator<Item = char> + 'a {
        self.parts.into_iter().flat_map(|part| {
            std::str::from_utf8(part)
                .expect("validated projection")
                .chars()
        })
    }

    fn cmp_prefix(self, prefix: &str) -> Ordering {
        let mut q = prefix.as_bytes();
        for part in self.parts {
            let n = q.len().min(part.len());
            let order = part[..n].cmp(&q[..n]);
            if order != Ordering::Equal {
                return order;
            }
            q = &q[n..];
            if q.is_empty() {
                return Ordering::Equal;
            }
        }
        Ordering::Less
    }

    fn cmp_surface(self, word: &str) -> Ordering {
        self.cmp_prefix(word)
            .then_with(|| (self.len() * 2).cmp(&word.len()))
    }
}

/// Find one match while narrowing both bounds. Only the interval that
/// still contains matching projections needs the two edge searches.
fn equal_range(size: usize, compare: impl Fn(usize) -> Ordering) -> std::ops::Range<usize> {
    let edge = |mut lo: usize, mut hi: usize, upper: bool| {
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let cmp = compare(mid);
            if cmp == Ordering::Less || (cmp == Ordering::Equal && upper) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    };
    let mut lo = 0;
    let mut hi = size;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match compare(mid) {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal => return edge(lo, mid, false)..edge(mid + 1, hi, true),
        }
    }
    lo..lo
}

/// Lower bounds in the validated posting order for padded three-letter keys.
pub(super) struct PrefixDirectory(Box<[u32]>);

impl PrefixDirectory {
    const RADIX: usize = 34;
    const LETTERS: usize = 3;
    const KEYS: usize = Self::RADIX.pow(Self::LETTERS as u32);

    fn key(letters: impl Iterator<Item = char>) -> Option<(usize, usize)> {
        let mut key = 0;
        let mut width = Self::KEYS;
        for c in letters.take(Self::LETTERS) {
            // Posting order is by UTF-8 bytes. The entire range а–я precedes ё.
            let digit = match c {
                'а'..='я' => c as usize - 'а' as usize + 1,
                'ё' => 33,
                _ => return None,
            };
            width /= Self::RADIX;
            key += digit * width;
        }
        Some((key, width))
    }

    fn from_ordered(size: usize, key_at: impl Fn(usize) -> usize) -> Self {
        // The morphology reader admits at most 8,000,000 postings.
        let mut bounds = vec![0_u32; Self::KEYS + 1];
        if size != 0 {
            let last = size - 1;
            let first_key = key_at(0);
            let last_key = key_at(last);
            bounds[last_key + 1..].fill(size as u32);
            Self::fill_between(&mut bounds, &key_at, (0, first_key), (last, last_key));
        }
        Self(bounds.into_boxed_slice())
    }

    fn fill_between(
        bounds: &mut [u32],
        key_at: &impl Fn(usize) -> usize,
        (lo, low_key): (usize, usize),
        (hi, high_key): (usize, usize),
    ) {
        debug_assert!(low_key <= high_key);
        if low_key == high_key {
            return;
        }
        if hi - lo == 1 {
            bounds[low_key + 1..=high_key].fill(hi as u32);
        } else {
            let mid = lo + (hi - lo) / 2;
            let sample = (mid, key_at(mid));
            Self::fill_between(bounds, key_at, (lo, low_key), sample);
            Self::fill_between(bounds, key_at, sample, (hi, high_key));
        }
    }

    fn range(
        &self,
        prefix: &str,
        compare: impl Fn(usize) -> Ordering,
    ) -> Option<std::ops::Range<usize>> {
        let (key, width) = Self::key(prefix.chars())?;
        let start = self.0[key] as usize;
        let end = self.0[key + width] as usize;
        if prefix.len() <= 2 * Self::LETTERS {
            return Some(start..end);
        }
        let matches = equal_range(end - start, |i| compare(start + i));
        Some(start + matches.start..start + matches.end)
    }

    #[cfg(test)]
    pub(super) fn heap_bytes(&self) -> usize {
        std::mem::size_of_val(&*self.0)
    }
}

const POSTING_PAGE: usize = 256;
const LOCAL_ROOTS: u32 = 1 << 31;
const PAGE_OFFSET: u32 = LOCAL_ROOTS - 1;

struct PostingPages<'a> {
    count: usize,
    root_bytes: usize,
    directory: &'a [u8],
    body: &'a [u8],
}

impl<'a> PostingPages<'a> {
    fn read(r: &mut Reader<'a>, count: usize, roots: usize) -> Result<Self> {
        let pages = count.div_ceil(POSTING_PAGE);
        let directory = r.take(4 * (pages + 1))?;
        let end = Self::entry(directory, pages);
        if end & LOCAL_ROOTS != 0 {
            return Err("invalid posting page sentinel");
        }
        let this = Self {
            count,
            root_bytes: if roots <= 65_536 { 2 } else { 3 },
            directory,
            body: r.take(end as usize)?,
        };
        this.verify_layout(roots)?;
        Ok(this)
    }

    fn entry(directory: &[u8], page: usize) -> u32 {
        u32::from_le_bytes(directory[page * 4..][..4].try_into().unwrap())
    }

    fn page_len(&self, page: usize) -> usize {
        (self.count - page * POSTING_PAGE).min(POSTING_PAGE)
    }

    fn root_at(&self, bytes: &[u8], offset: usize) -> usize {
        let b = &bytes[offset..];
        if self.root_bytes == 2 {
            usize::from(u16::from_le_bytes(b[..2].try_into().unwrap()))
        } else {
            let [low, middle, high]: [u8; 3] = b[..3].try_into().unwrap();
            u32::from_le_bytes([low, middle, high, 0]) as usize
        }
    }

    fn verify_layout(&self, roots: usize) -> Result<()> {
        let mut start = Self::entry(self.directory, 0);
        if start & PAGE_OFFSET != 0 {
            return Err("invalid posting page start");
        }
        for page in 0..self.count.div_ceil(POSTING_PAGE) {
            let end = Self::entry(self.directory, page + 1);
            let data = self
                .body
                .get((start & PAGE_OFFSET) as usize..(end & PAGE_OFFSET) as usize)
                .ok_or("invalid posting page offsets")?;
            let count = self.page_len(page);
            let raw_len = count * (self.root_bytes + 1);
            if start & LOCAL_ROOTS == 0 {
                if data.len() != raw_len {
                    return Err("invalid raw posting page");
                }
            } else {
                let pair_bytes = count * 2;
                let dictionary = data.get(pair_bytes..).ok_or("truncated posting page")?;
                let choices = dictionary.len() / self.root_bytes;
                if data.len() >= raw_len
                    || dictionary.len() % self.root_bytes != 0
                    || !(1..=count).contains(&choices)
                {
                    return Err("invalid posting palette size");
                }
                let mut previous = None;
                for i in 0..choices {
                    let root = self.root_at(dictionary, i * self.root_bytes);
                    if root >= roots || previous.is_some_and(|p| root <= p) {
                        return Err("invalid posting palette");
                    }
                    previous = Some(root);
                }
                let mut used = [0_u64; POSTING_PAGE / 64];
                for pair in data[..pair_bytes].chunks_exact(2) {
                    let key = usize::from(pair[0]);
                    if key >= choices {
                        return Err("invalid local posting root");
                    }
                    used[key / 64] |= 1_u64 << (key % 64);
                }
                if used.iter().map(|x| x.count_ones() as usize).sum::<usize>() != choices {
                    return Err("unused posting palette root");
                }
            }
            start = end;
        }
        Ok(())
    }

    fn reference(&self, index: usize) -> (usize, usize) {
        let page = index / POSTING_PAGE;
        let within = index % POSTING_PAGE;
        let start = Self::entry(self.directory, page);
        let data = &self.body[(start & PAGE_OFFSET) as usize..];
        if start & LOCAL_ROOTS != 0 {
            let pair = &data[within * 2..][..2];
            let root = self.page_len(page) * 2 + self.root_bytes * usize::from(pair[0]);
            (self.root_at(data, root), usize::from(pair[1]))
        } else {
            let root = within * (self.root_bytes + 1);
            (
                self.root_at(data, root),
                usize::from(data[root + self.root_bytes]),
            )
        }
    }
}

enum Postings<'a> {
    Wide(&'a [u8]),
    Narrow(&'a [u8]),
    Paged(PostingPages<'a>),
}

/// A separately validated morphology snapshot. No context or learned lexical
/// preference is consulted to derive a surface.
pub struct Morphology<'a> {
    pub(super) snapshot: &'a [u8],
    pub(super) tags: Vec<&'a str>,
    operator_bytes: &'a [u8],
    operators: Vec<Operator>,
    classes: Vec<Paradigm>,
    root_bytes: &'a [u8],
    roots: Vec<Root>,
    postings: Postings<'a>,
}

impl<'a> Morphology<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self> {
        let magic = if data.starts_with(b"LAYFORM3") {
            b"LAYFORM3"
        } else if data.starts_with(b"LAYFORM2") {
            b"LAYFORM2"
        } else {
            b"LAYFORM1"
        };
        let mut r = Reader::package(data, magic)?;
        let tags = r.tags()?;
        let steps = r.count(u16::MAX as usize)?;
        let mut operators = Vec::with_capacity(steps);
        let operator_bytes = r.region(|r| {
            // At most 65,535 rows of two length-prefixed words and a u16.
            // Reader::word validates every atom and bounds its byte length by 96.
            let mut start = 1_u32;
            for _ in 0..steps {
                let before = r.word(true)?.len() as u8;
                let after = r.word(true)?.len() as u8;
                let slot = r.short()?;
                if slot as usize >= tags.len() {
                    return Err("form slot out of bounds");
                }
                operators.push(Operator {
                    start,
                    slot,
                    before,
                    after,
                });
                start += 4 + u32::from(before) + u32::from(after);
            }
            Ok(())
        })?;
        let n = r.count(u16::MAX as usize)?;
        let mut classes = Vec::with_capacity(n);
        let max_steps = if magic == b"LAYFORM1" { 1024 } else { 256 };
        for _ in 0..n {
            let support = r.count(500_000)? as u32;
            let k = r.short()? as usize;
            if !(1..=max_steps).contains(&k) {
                return Err("invalid paradigm size");
            }
            let mut steps = Vec::with_capacity(k);
            for _ in 0..k {
                let key = r.short()?;
                if key as usize >= operators.len() {
                    return Err("invalid operator index");
                }
                steps.push(key);
            }
            classes.push(Paradigm {
                steps: steps.into_boxed_slice(),
                support,
            });
        }
        let n = r.count(if magic == b"LAYFORM2" {
            65_536
        } else {
            500_000
        })?;
        let mut roots = Vec::with_capacity(n);
        let mut refs = vec![0u32; classes.len()];
        let root_bytes = r.region(|r| {
            // At most 500,000 rows of one length-prefixed word and a u16.
            let mut start = 1_u32;
            for _ in 0..n {
                let len = r.word(true)?.len() as u8;
                let class = r.short()?;
                *refs.get_mut(class as usize).ok_or("unbound paradigm")? += 1;
                roots.push(Root { start, class, len });
                start += 3 + u32::from(len);
            }
            Ok(())
        })?;
        if classes.iter().zip(refs).any(|(x, n)| x.support != n) {
            return Err("incorrect transfer support");
        }
        let n = r.count(8_000_000)?;
        let postings = match magic {
            b"LAYFORM3" => Postings::Paged(PostingPages::read(&mut r, n, roots.len())?),
            b"LAYFORM2" => Postings::Narrow(r.take(n * 3)?),
            _ => Postings::Wide(r.take(n * 6)?),
        };
        r.finish()?;
        let this = Self {
            snapshot: &data[data.len() - 32..],
            tags,
            operator_bytes,
            operators,
            classes,
            root_bytes,
            roots,
            postings,
        };
        this.verify()?;
        Ok(this)
    }

    /// Heap bytes owned by this reader after open. Excludes the borrowed
    /// package, inline fields, allocator overhead and temporary verification data.
    #[cfg(test)]
    pub fn retained_bytes(&self) -> usize {
        use std::mem::{size_of, size_of_val};
        self.tags.capacity() * size_of::<&str>()
            + self.operators.capacity() * size_of::<Operator>()
            + self.roots.capacity() * size_of::<Root>()
            + self.classes.capacity() * size_of::<Paradigm>()
            + self
                .classes
                .iter()
                .map(|class| size_of_val(&*class.steps))
                .sum::<usize>()
    }

    fn reference(&self, index: usize) -> (usize, usize) {
        match &self.postings {
            Postings::Paged(pages) => pages.reference(index),
            Postings::Narrow(data) => {
                let bytes = &data[index * 3..][..3];
                (
                    u16::from_le_bytes([bytes[0], bytes[1]]) as usize,
                    usize::from(bytes[2]),
                )
            }
            Postings::Wide(data) => {
                let bytes = &data[index * 6..][..6];
                (
                    u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize,
                    u16::from_le_bytes(bytes[4..].try_into().unwrap()) as usize,
                )
            }
        }
    }

    fn verify(&self) -> Result<()> {
        let mut total = 0;
        for (i, root) in self.roots.iter().enumerate() {
            if !(1..=48).contains(&self.project(i, 0).len()) {
                return Err("invalid lemma");
            }
            total += self.classes[root.class as usize].steps.len();
        }
        if total != self.count() {
            return Err("incomplete paradigm index");
        }
        // Each non-initial interval independently checks its left seam.
        // Consume results in order, even when a later worker rejects first.
        for result in super::format::striped(self.count(), 131072, |range| self.verify_range(range))
        {
            result?;
        }
        Ok(())
    }

    fn verify_range(&self, range: std::ops::Range<usize>) -> Result<()> {
        let mut previous: Option<(Projection, (usize, usize))> = None;
        for i in range.start.saturating_sub(1)..range.end {
            let (rid, step) = self.reference(i);
            let root = self.roots.get(rid).ok_or("posting outside root table")?;
            if step >= self.classes[root.class as usize].steps.len() {
                return Err("invalid form index");
            }
            let view = self.project(rid, step);
            if !(1..=48).contains(&view.len()) {
                return Err("invalid length");
            }
            if let Some((prev, key)) = previous {
                // The same root ID in this snapshot gives the same middle
                // bytes. Skip them only if the leading fragments match too.
                let surface = if key.0 == rid && prev.parts[0] == view.parts[0] {
                    prev.parts[2].cmp(view.parts[2])
                } else {
                    prev.bytes().cmp(view.bytes())
                };
                #[cfg(test)]
                assert_eq!(surface, prev.bytes().cmp(view.bytes()));
                let order = surface.then_with(|| key.cmp(&(rid, step)));
                if order != Ordering::Less {
                    return Err("unsorted or duplicate posting");
                }
            }
            previous = Some((view, (rid, step)));
        }
        Ok(())
    }

    fn project(&self, rid: usize, step: usize) -> Projection<'a> {
        let root = &self.roots[rid];
        let op = self.classes[root.class as usize].steps[step];
        let op = self.operators[op as usize];
        let first = op.start as usize;
        let middle = first + usize::from(op.before);
        let last = middle + 1 + usize::from(op.after);
        let stem = root.start as usize;
        // The extra byte between the two operator payloads is the second length.
        Projection {
            parts: [
                &self.operator_bytes[first..middle],
                &self.root_bytes[stem..stem + usize::from(root.len)],
                &self.operator_bytes[middle + 1..last],
            ],
            root: rid,
            slot: op.slot as usize,
        }
    }

    pub(super) fn at(&self, index: usize) -> Projection<'a> {
        let (rid, step) = self.reference(index);
        self.project(rid, step)
    }

    pub(super) fn lemma(&self, rid: usize) -> Projection<'a> {
        self.project(rid, 0)
    }

    pub(super) fn licenses(&self, rid: usize) -> impl Iterator<Item = usize> + '_ {
        self.classes[self.roots[rid].class as usize]
            .steps
            .iter()
            .map(|&s| self.operators[s as usize].slot as usize)
    }

    pub(super) fn roots(&self) -> usize {
        self.roots.len()
    }

    pub fn count(&self) -> usize {
        match &self.postings {
            Postings::Paged(pages) => pages.count,
            Postings::Narrow(data) => data.len() / 3,
            Postings::Wide(data) => data.len() / 6,
        }
    }

    pub(super) fn range(&self, prefix: &str) -> std::ops::Range<usize> {
        equal_range(self.count(), |i| self.at(i).cmp_prefix(prefix))
    }

    pub(super) fn prefix_directory(&self) -> PrefixDirectory {
        PrefixDirectory::from_ordered(self.count(), |i| {
            PrefixDirectory::key(self.at(i).chars())
                .expect("validated projection alphabet")
                .0
        })
    }

    pub(super) fn indexed_range(
        &self,
        prefix: &str,
        directory: &PrefixDirectory,
    ) -> std::ops::Range<usize> {
        directory
            .range(prefix, |i| self.at(i).cmp_prefix(prefix))
            .unwrap_or_else(|| self.range(prefix))
    }

    pub(super) fn exact_range(&self, word: &str) -> std::ops::Range<usize> {
        equal_range(self.count(), |i| self.at(i).cmp_surface(word))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::seal;
    use super::*;

    fn text(out: &mut Vec<u8>, word: &str) {
        out.push(word.len() as u8);
        out.extend_from_slice(word.as_bytes());
    }

    fn fixture(magic: &[u8; 8], single: u32, multi: u32) -> (Vec<u8>, usize) {
        let mut out = magic.to_vec();
        text(&mut out, "ru-slot-v1");
        out.extend(2_u32.to_le_bytes());
        text(&mut out, "V.Inf");
        text(&mut out, "V.Pres.Plur.1");
        out.extend(4_u32.to_le_bytes());
        for (i, suffix) in ["", "а", "б", "ё"].into_iter().enumerate() {
            text(&mut out, "");
            text(&mut out, suffix);
            let slot = if i == 0 { 0_u16 } else { 1 };
            out.extend(slot.to_le_bytes());
        }
        let classes = if multi == 0 { 1_u32 } else { 2 };
        out.extend(classes.to_le_bytes());
        out.extend(single.to_le_bytes());
        out.extend([1, 0, 0, 0]);
        if multi != 0 {
            out.extend(multi.to_le_bytes());
            out.extend([4, 0, 0, 0, 1, 0, 2, 0, 3, 0]);
        }
        let roots = single + multi;
        out.extend(roots.to_le_bytes());
        for _ in 0..single {
            text(&mut out, "а");
            out.extend([0, 0]);
        }
        let alphabet: Vec<_> = ('а'..='я').chain(['ё']).collect();
        for i in 0..multi as usize {
            let word = format!(
                "я{}{}",
                alphabet[i / alphabet.len()],
                alphabet[i % alphabet.len()]
            );
            text(&mut out, &word);
            out.extend([1, 0]);
        }
        let positions: Vec<_> = (0..single)
            .map(|r| (r, 0_u8))
            .chain((single..roots).flat_map(|r| (0..4).map(move |s| (r, s))))
            .collect();
        out.extend((positions.len() as u32).to_le_bytes());
        let directory = out.len();
        match magic {
            b"LAYFORM3" => {
                let width = if roots <= 65_536 { 2 } else { 3 };
                let mut body = Vec::new();
                for page in positions.chunks(POSTING_PAGE) {
                    let mut keys: Vec<_> = page.iter().map(|&(r, _)| r).collect();
                    keys.dedup();
                    let local = keys.len() * width < page.len() * (width - 1);
                    let start = body.len() as u32;
                    if local {
                        out.extend((start | LOCAL_ROOTS).to_le_bytes());
                        for &(r, s) in page {
                            body.push(keys.binary_search(&r).unwrap() as u8);
                            body.push(s);
                        }
                        for r in keys {
                            body.extend_from_slice(&r.to_le_bytes()[..width]);
                        }
                    } else {
                        out.extend(start.to_le_bytes());
                        for &(r, s) in page {
                            body.extend_from_slice(&r.to_le_bytes()[..width]);
                            body.push(s);
                        }
                    }
                }
                out.extend((body.len() as u32).to_le_bytes());
                out.extend(body);
            }
            b"LAYFORM2" => {
                for (r, s) in positions {
                    out.extend(u16::try_from(r).unwrap().to_le_bytes());
                    out.push(s);
                }
            }
            _ => {
                for (r, s) in positions {
                    out.extend(r.to_le_bytes());
                    out.extend(u16::from(s).to_le_bytes());
                }
            }
        }
        seal(&mut out);
        (out, directory)
    }

    // One binding to the last operator. Return offsets of all three payloads.
    fn atom_fixture(parts: [&str; 3], unused: u16) -> (Vec<u8>, [usize; 3]) {
        let mut out = b"LAYFORM2".to_vec();
        text(&mut out, "ru-slot-v1");
        out.extend(1_u32.to_le_bytes());
        text(&mut out, "V.Inf");
        out.extend((u32::from(unused) + 1).to_le_bytes());
        for _ in 0..unused {
            text(&mut out, "а");
            text(&mut out, "ё");
            out.extend(0_u16.to_le_bytes());
        }
        let before = out.len() + 1;
        text(&mut out, parts[0]);
        let after = out.len() + 1;
        text(&mut out, parts[2]);
        out.extend(0_u16.to_le_bytes());
        out.extend(1_u32.to_le_bytes());
        out.extend(1_u32.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(unused.to_le_bytes());
        out.extend(1_u32.to_le_bytes());
        let stem = out.len() + 1;
        text(&mut out, parts[1]);
        out.extend(0_u16.to_le_bytes());
        out.extend(1_u32.to_le_bytes());
        out.extend([0, 0, 0]);
        seal(&mut out);
        (out, [before, stem, after])
    }

    #[test]
    fn compact_projection_preserves_every_empty_piece_and_maximum_length() {
        let whole = "ё".repeat(48);
        for parts in [
            [whole.as_str(), "", ""],
            ["", whole.as_str(), ""],
            ["", "", whole.as_str()],
            ["по", "", "ёт"],
            ["в", "ёж", "а"],
            ["", "ёж", "а"],
            ["по", "лет", ""],
        ] {
            let (bytes, _) = atom_fixture(parts, 1);
            let m = Morphology::open(&bytes).unwrap();
            let expected = parts.concat();
            let mut written = String::from("старое");
            m.lemma(0).write_surface(&mut written);
            assert_eq!(written, expected);
            assert_eq!(m.at(0).surface(), expected);
            assert_eq!(m.at(0).bytes().collect::<Vec<_>>(), expected.as_bytes());
            assert_eq!(m.at(0).len(), expected.chars().count());
            assert_eq!(m.exact_range(&expected), 0..1);
            let directory = m.prefix_directory();
            for (end, _) in expected.char_indices().skip(1) {
                assert_eq!(m.indexed_range(&expected[..end], &directory), 0..1);
            }
        }
        let too_long = "ё".repeat(49);
        for slot in 0..3 {
            let mut parts = ["", "", ""];
            parts[slot] = &too_long;
            let (bytes, _) = atom_fixture(parts, 0);
            assert_eq!(Morphology::open(&bytes).err(), Some("invalid lexical atom"));
        }
        for parts in [["", "", ""], ["а", whole.as_str(), ""]] {
            let (bytes, _) = atom_fixture(parts, 0);
            assert_eq!(Morphology::open(&bytes).err(), Some("invalid lemma"));
        }
    }

    #[test]
    fn compact_open_validates_each_word_and_binding_before_projection() {
        let (valid, [before, stem, after]) = atom_fixture(["в", "ёж", "а"], 1);
        assert!(Morphology::open(&valid).is_ok());
        let mut damaged = valid.clone();
        damaged[before] ^= 1;
        assert_eq!(
            Morphology::open(&damaged).err(),
            Some("incorrect snapshot checksum")
        );
        let body = &valid[..valid.len() - 32];
        // The preceding, unreferenced operator occupies eight bytes.
        for start in [before - 8, after - 8, before, stem, after] {
            let mut bad = body.to_vec();
            bad[start] = 0xff;
            seal(&mut bad);
            assert_eq!(Morphology::open(&bad).err(), Some("invalid UTF-8"));
            let mut bad = body.to_vec();
            bad[start..start + 2].copy_from_slice("А".as_bytes());
            seal(&mut bad);
            assert_eq!(Morphology::open(&bad).err(), Some("invalid lexical atom"));
            let mut bad = body.to_vec();
            bad[start - 1] = 255;
            seal(&mut bad);
            assert_eq!(Morphology::open(&bad).err(), Some("truncated section"));
        }
        for (start, reason) in [
            (after - 8 + 2, "form slot out of bounds"),
            (after + 2, "form slot out of bounds"),
            (stem - 7, "invalid operator index"),
            (stem + 4, "unbound paradigm"),
        ] {
            let mut bad = body.to_vec();
            bad[start] = 2;
            seal(&mut bad);
            assert_eq!(Morphology::open(&bad).err(), Some(reason));
        }
    }

    #[test]
    fn compact_offsets_reach_last_operator_and_cross_two_byte_boundaries() {
        let (bytes, _) = atom_fixture(["в", "ёж", "а"], u16::MAX - 1);
        let m = Morphology::open(&bytes).unwrap();
        assert_eq!(m.operators.len(), usize::from(u16::MAX));
        assert!(m.operators.last().unwrap().start > u32::from(u16::MAX));
        assert_eq!(m.at(0).surface(), "вёжа");
        let (bytes, _) = fixture(b"LAYFORM2", 65_535, 1);
        let m = Morphology::open(&bytes).unwrap();
        assert!(m.roots.last().unwrap().start > u32::from(u16::MAX));
        assert_eq!(m.lemma(65_535).surface(), "яаа");
        assert_eq!(m.at(m.count() - 1).surface(), "яааё");
    }

    #[test]
    fn compact_retained_bytes_count_owned_capacities_and_boxed_steps_once() {
        use std::mem::size_of;
        assert_eq!(size_of::<Root>(), 8);
        assert_eq!(size_of::<Operator>(), 8);
        for magic in [b"LAYFORM1", b"LAYFORM2", b"LAYFORM3"] {
            let (bytes, _) = fixture(magic, 260, 64);
            let mut m = Morphology::open(&bytes).unwrap();
            let expected = 2 * size_of::<&str>()
                + 4 * 8
                + 324 * 8
                + 2 * size_of::<Paradigm>()
                + (1 + 4) * size_of::<u16>();
            assert_eq!(m.retained_bytes(), expected);
            m.tags.reserve(17);
            m.operators.reserve(19);
            m.roots.reserve(21);
            m.classes.reserve(23);
            let slack = (m.tags.capacity() - 2) * size_of::<&str>()
                + (m.operators.capacity() - 4) * 8
                + (m.roots.capacity() - 324) * 8
                + (m.classes.capacity() - 2) * size_of::<Paradigm>();
            assert!(slack > 0);
            assert_eq!(m.retained_bytes(), expected + slack);
        }
    }

    #[test]
    fn verify_augmented_ranges_rejects_duplicate_at_the_seam() {
        let (data, pos) = fixture(b"LAYFORM2", 16, 0);
        let mut bytes = data[pos..data.len() - 32].to_vec();
        let mut view = Morphology::open(&data).unwrap();
        assert_eq!(view.count(), 16);
        assert!(view.verify_range(8..16).is_ok());
        bytes[24..26].copy_from_slice(&7_u16.to_le_bytes());
        view.postings = Postings::Narrow(&bytes);
        assert!(view.verify_range(0..8).is_ok());
        assert_eq!(
            view.verify_range(8..16),
            Err("unsorted or duplicate posting")
        );
        // Later local ranges don't see this, so the exact overlap matters.
        assert!(view.verify_range(9..16).is_ok());

        // Moving the first ending before the stem reverses two projections
        // of the same root. Their tails alone would compare equal.
        let (data, _) = fixture(b"LAYFORM2", 1, 1);
        let mut same = Morphology::open(&data).unwrap();
        assert!(same.verify_range(2..3).is_ok());
        let op = &mut same.operators[1];
        op.start += 1;
        op.before = op.after;
        op.after = 0;
        assert_eq!(same.at(1).surface(), "яаа");
        assert_eq!(same.at(2).surface(), "аяаа");
        assert_eq!(
            same.verify_range(2..3),
            Err("unsorted or duplicate posting")
        );
    }

    #[test]
    fn mixed_pages_preserve_posting_order_projection_and_preview_bits() {
        use super::super::tests::relations_encoded;
        use super::super::{Mode, PersonalHistory, Predictor, Relations};

        let (old, _) = fixture(b"LAYFORM2", 260, 160);
        let (new, _) = fixture(b"LAYFORM3", 260, 160);
        let a = Morphology::open(&old).unwrap();
        let b = Morphology::open(&new).unwrap();
        assert_ne!(a.snapshot, b.snapshot);
        assert_eq!(b.snapshot, &new[new.len() - 32..]);
        let Postings::Paged(pages) = &b.postings else {
            panic!("expected posting pages");
        };
        assert_eq!(PostingPages::entry(pages.directory, 0) & LOCAL_ROOTS, 0);
        assert_ne!(PostingPages::entry(pages.directory, 1) & LOCAL_ROOTS, 0);
        assert_eq!(a.count(), b.count());
        assert_eq!(a.roots(), b.roots());
        for i in 0..a.count() {
            assert_eq!(a.reference(i), b.reference(i));
            let (left, right) = (a.at(i), b.at(i));
            assert_eq!((left.surface(), left.slot), (right.surface(), right.slot));
        }
        let bytes = relations_encoded(17, "", b"LAYRELA6");
        let relations = Relations::open(&bytes).unwrap();
        let a = Predictor::new(Some(&a), Some(&relations))
            .unwrap()
            .prepare(true, true)
            .unwrap();
        let b = Predictor::new(Some(&b), Some(&relations))
            .unwrap()
            .prepare(true, true)
            .unwrap();
        let history = PersonalHistory::default();
        for prefix in ["а", "я", "яа", "яаа", "ё"] {
            for full in [false, true] {
                let left = a
                    .suggest(Mode::Field, "бегаем", prefix, &history, full)
                    .unwrap();
                let right = b
                    .suggest(Mode::Field, "бегаем", prefix, &history, full)
                    .unwrap();
                assert_eq!(left.examined, right.examined);
                assert_eq!(left.choices.len(), right.choices.len());
                for (a, b) in left.choices.iter().zip(&right.choices) {
                    assert_eq!(
                        (&a.surface, &a.lemma, &a.role),
                        (&b.surface, &b.lemma, &b.role)
                    );
                    assert_eq!(a.score.to_bits(), b.score.to_bits());
                    assert_eq!(
                        (a.lemma_tie, a.meta, a.seen_at),
                        (b.lemma_tie, b.meta, b.seen_at)
                    );
                }
            }
        }
    }

    #[test]
    fn pages_admit_three_byte_root_ids_in_raw_and_local_pages() {
        for (single, multi) in [(65_537, 0), (65_536, 1)] {
            let (old, _) = fixture(b"LAYFORM1", single, multi);
            let (new, _) = fixture(b"LAYFORM3", single, multi);
            let a = Morphology::open(&old).unwrap();
            let b = Morphology::open(&new).unwrap();
            assert_eq!(b.roots(), 65_537);
            assert_eq!(b.reference(65_536), (65_536, 0));
            assert_eq!(a.count(), b.count());
            for i in 0..a.count() {
                assert_eq!(a.reference(i), b.reference(i));
            }
        }
    }

    #[test]
    fn full_page_supports_the_last_u8_step() {
        let mut bytes = b"LAYFORM3".to_vec();
        text(&mut bytes, "ru-slot-v1");
        bytes.extend(1_u32.to_le_bytes());
        text(&mut bytes, "V.Inf");
        bytes.extend(1_u32.to_le_bytes());
        text(&mut bytes, "");
        text(&mut bytes, "");
        bytes.extend([0, 0]);
        bytes.extend(1_u32.to_le_bytes());
        bytes.extend(1_u32.to_le_bytes());
        bytes.extend(256_u16.to_le_bytes());
        bytes.extend([0; 512]);
        bytes.extend(1_u32.to_le_bytes());
        text(&mut bytes, "а");
        bytes.extend([0, 0]);
        bytes.extend(256_u32.to_le_bytes());
        bytes.extend(LOCAL_ROOTS.to_le_bytes());
        bytes.extend(514_u32.to_le_bytes());
        for step in 0..=u8::MAX {
            bytes.extend([0, step]);
        }
        bytes.extend([0, 0]);
        seal(&mut bytes);
        let morphology = Morphology::open(&bytes).unwrap();
        assert_eq!(morphology.reference(255), (0, 255));
    }

    #[test]
    fn paged_reader_rejects_resealed_layout_and_semantic_errors() {
        let (valid, directory) = fixture(b"LAYFORM3", 260, 64);
        let raw = directory + 16;
        let local = raw + 768;
        let palette = local + 512;
        let corruptions: &[(usize, u8, &str)] = &[
            (directory, 1, "invalid posting page start"),
            (directory + 3, 128, "invalid posting palette size"),
            (directory + 4, 1, "invalid raw posting page"),
            (directory + 15, 128, "invalid posting page sentinel"),
            (local, 255, "invalid local posting root"),
            (local, 1, "unused posting palette root"),
            (palette, 1, "invalid posting palette"),
            (palette + 1, 255, "invalid posting palette"),
            (raw + 2, 255, "invalid form index"),
            (local + 11, 0, "unsorted or duplicate posting"),
        ];
        for &(index, value, message) in corruptions {
            let mut bad = valid[..valid.len() - 32].to_vec();
            bad[index] = value;
            seal(&mut bad);
            assert_eq!(Morphology::open(&bad).err(), Some(message));
        }
        let mut truncated = valid[..valid.len() - 33].to_vec();
        seal(&mut truncated);
        assert_eq!(
            Morphology::open(&truncated).err(),
            Some("truncated section")
        );
        let mut trailing = valid[..valid.len() - 32].to_vec();
        trailing.push(0);
        seal(&mut trailing);
        assert_eq!(Morphology::open(&trailing).err(), Some("trailing bytes"));
    }

    #[test]
    fn projection_writes_into_an_existing_surface_buffer() {
        let mut buffer = String::with_capacity(96);
        buffer.push_str("остаток");
        let storage = buffer.as_ptr();
        for parts in [["по", "лёт", "ами"], ["", "ёж", ""], ["в", "", "ел"]] {
            let projection = Projection::split_for_preview(parts);
            projection.write_surface(&mut buffer);
            assert_eq!(buffer, projection.surface());
            assert_eq!(buffer.as_ptr(), storage);
        }
    }

    #[test]
    fn directory_matches_whole_inventory_bounds_in_byte_order() {
        let mut rows = [
            ["", "я", ""],
            ["б", "е", "г"],
            ["", "бег", ""],
            ["б", "", "ега"],
            ["б", "ега", "ем"],
            ["", "бег", "ать"],
            ["", "", "а"],
            ["а", "ё", ""],
            ["а", "ё", "яж"],
            ["", "а", "я"],
            ["", "", "в"],
            ["", "ё", "ж"],
            ["", "я", "яё"],
            ["ё", "ё", "ё"],
        ]
        .map(Projection::split_for_preview);
        rows.sort_by(|a, b| a.bytes().cmp(b.bytes()));
        let directory = PrefixDirectory::from_ordered(rows.len(), |i| {
            PrefixDirectory::key(rows[i].chars()).unwrap().0
        });
        assert_eq!(directory.heap_bytes(), 157_220);
        for prefix in [
            "",
            "а",
            "аа",
            "ая",
            "аяяя",
            "аё",
            "аёя",
            "аёяж",
            "аёяда",
            "б",
            "бе",
            "бег",
            "бега",
            "бегаем",
            "бегает",
            "бегать",
            "беги",
            "в",
            "г",
            "гггг",
            "я",
            "яя",
            "яяя",
            "яяё",
            "ё",
            "ёж",
            "ёжик",
            "ёя",
            "ёёё",
            "ёёёё",
        ] {
            let compare = |i: usize| rows[i].cmp_prefix(prefix);
            let want = equal_range(rows.len(), compare);
            if prefix.len() <= 6 {
                assert_eq!(
                    directory.range(prefix, |_| panic!("short prefix decoded a posting")),
                    Some(want)
                );
            } else {
                let bucket = directory.range(&prefix[..6], |_| unreachable!()).unwrap();
                assert_eq!(
                    directory.range(prefix, |i| {
                        assert!(bucket.contains(&i));
                        compare(i)
                    }),
                    Some(want)
                );
            }
        }
        assert_eq!(directory.range("Ё", |_| unreachable!()), None);
        let empty = PrefixDirectory::from_ordered(0, |_| unreachable!());
        assert_eq!(empty.range("ёёёё", |_| unreachable!()), Some(0..0));
    }

    #[test]
    fn directory_skips_spans_with_the_same_key() {
        let probes = std::cell::Cell::new(0);
        let (first, _) = PrefixDirectory::key("ааа".chars()).unwrap();
        let (middle, _) = PrefixDirectory::key("аёё".chars()).unwrap();
        let (last, _) = PrefixDirectory::key("ёёё".chars()).unwrap();
        let directory = PrefixDirectory::from_ordered(1_955_184, |i| {
            probes.set(probes.get() + 1);
            match i {
                0..=6 => first,
                7..=1_750_000 => middle,
                _ => last,
            }
        });
        assert!(probes.get() <= 44, "probe count {}", probes.get());
        assert_eq!(directory.range("ааа", |_| unreachable!()), Some(0..7));
        assert_eq!(
            directory.range("аё", |_| unreachable!()),
            Some(7..1_750_001)
        );
        assert_eq!(
            directory.range("я", |_| unreachable!()),
            Some(1_750_001..1_750_001)
        );
        assert_eq!(
            directory.range("ёёё", |_| unreachable!()),
            Some(1_750_001..1_955_184)
        );
    }

    #[test]
    fn shared_bounds_match_independent_searches_for_prefixes_and_spellings() {
        let rows = [
            ["", "а", ""],
            ["б", "е", "г"],
            ["", "бег", ""],
            ["", "бе", "га"],
            ["б", "ега", "ем"],
            ["", "бег", "ать"],
            ["", "в", ""],
            ["", "я", ""],
            ["", "ёж", ""],
        ]
        .map(Projection::split_for_preview);
        for word in [
            "", "а", "б", "бе", "бег", "бега", "беги", "в", "г", "ё", "я", "яя",
        ] {
            let lo = rows.partition_point(|row| row.cmp_prefix(word) == Ordering::Less);
            let hi = rows.partition_point(|row| row.cmp_prefix(word) != Ordering::Greater);
            assert_eq!(
                equal_range(rows.len(), |i| rows[i].cmp_prefix(word)),
                lo..hi
            );
            let exact = rows[lo..hi]
                .iter()
                .take_while(|row| row.len() * 2 == word.len())
                .count();
            assert_eq!(
                equal_range(rows.len(), |i| rows[i].cmp_surface(word)),
                lo..lo + exact
            );
        }
        assert_eq!(equal_range(0, |_| unreachable!()), 0..0);
    }
}
