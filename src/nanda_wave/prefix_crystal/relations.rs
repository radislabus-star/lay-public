//! Directed relation evidence from past context. A grammar distribution and
//! the conditional lexical residual have different denominators.
use super::super::phase_field::PhaseCell;
use super::centres::{Adjust, CentreProjection, Centres};
use super::format::{cyrillic, Reader, Result};
use super::Mode;

#[derive(Clone, Copy, Default)]
struct Histogram<'a>(&'a [u8]);

impl<'a> Histogram<'a> {
    fn read(r: &mut Reader<'a>, n: usize) -> Result<Self> {
        let count = r.short()? as usize;
        if count > n {
            return Err("too many role counts");
        }
        let row = Self(r.take(count * 6)?);
        let mut last = None;
        for (i, support) in row.entries() {
            if i >= n || last.is_some_and(|p| i <= p) || !(1..=100_000_000).contains(&support) {
                return Err("invalid role distribution");
            }
            last = Some(i);
        }
        Ok(row)
    }

    fn entries(self) -> impl ExactSizeIterator<Item = (usize, u32)> + 'a {
        self.0.chunks_exact(6).map(|p| {
            (
                u16::from_le_bytes(p[..2].try_into().unwrap()) as usize,
                u32::from_le_bytes(p[2..].try_into().unwrap()),
            )
        })
    }

    fn interpolate(self, weights: &mut [f32]) {
        if self.0.is_empty() {
            return;
        }
        let n = self.entries().map(|(_, x)| u64::from(x)).sum::<u64>() as f32;
        // Witten-Bell escape mass. Evidence is normalized at every backoff.
        let escape = (self.0.len() / 6) as f32;
        let scale = (n + escape).recip();
        for x in weights.iter_mut() {
            *x *= escape * scale;
        }
        for (i, value) in self.entries() {
            weights[i] += value as f32 * scale;
        }
    }
}

#[repr(C)]
struct LemmaRow {
    // Relative to the validated lemma section. The 64 MiB package cap fits u32.
    slots_offset: u32,
    slots_or_mass: u16,
    key_bytes: u8,
    cluster: u8,
}

impl LemmaRow {
    const MASS_SHIFT: u32 = 11;
    const MASS_MASK: u16 = (1 << Self::MASS_SHIFT) - 1;
    const PART_BIAS: u16 = 2;
    const MASS_START: u16 = Self::PART_BIAS << Self::MASS_SHIFT;

    // At most 512 six-byte slot entries fit below MASS_START. Use the
    // remaining values for one part of speech and its exact small mass.
    fn slots_or_mass(slots_bytes: u16, parts: u32, mass: u64) -> u16 {
        if parts.is_power_of_two() && mass <= u64::from(Self::MASS_MASK) {
            let code = parts.trailing_zeros() as u16 + Self::PART_BIAS;
            (code << Self::MASS_SHIFT) | mass as u16
        } else {
            slots_bytes
        }
    }

    fn cached_mass(&self, part: u8) -> Option<u64> {
        let stored = self.slots_or_mass;
        if stored < Self::MASS_START {
            return None;
        }
        let code = u16::from(part - b'A') + Self::PART_BIAS;
        Some(if stored >> Self::MASS_SHIFT == code {
            u64::from(stored & Self::MASS_MASK)
        } else {
            0
        })
    }
}

pub(super) struct LemmaTable<'a> {
    data: &'a [u8],
    rows: Vec<LemmaRow>,
}

impl<'a> LemmaTable<'a> {
    // The cluster byte and the two-byte slot count separate the key and slot data.
    const SLOT_HEADER: usize = 1 + 2;

    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn key(&self, i: usize) -> &'a str {
        std::str::from_utf8(self.spelling(&self.rows[i])).expect("validated lemma")
    }

    pub(super) fn cluster(&self, i: usize) -> usize {
        usize::from(self.rows[i].cluster)
    }

    pub(super) fn clusters(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        self.rows.iter().map(|row| usize::from(row.cluster))
    }

    fn spelling(&self, row: &LemmaRow) -> &'a [u8] {
        let end = row.slots_offset as usize - Self::SLOT_HEADER;
        &self.data[end - usize::from(row.key_bytes)..end]
    }

    fn find(&self, key: &[u8]) -> Option<usize> {
        self.rows
            .binary_search_by(|row| self.spelling(row).cmp(key))
            .ok()
    }

    fn slots(&self, row: &LemmaRow) -> Histogram<'a> {
        let start = row.slots_offset as usize;
        let width = if row.slots_or_mass < LemmaRow::MASS_START {
            usize::from(row.slots_or_mass)
        } else {
            // The validated u16 count directly precedes the slot data.
            let count = u16::from_le_bytes(self.data[start - 2..start].try_into().unwrap());
            usize::from(count) * 6
        };
        Histogram(&self.data[start..start + width])
    }
}

// A complete validated record, including its legacy next-role histogram.
#[derive(Clone, Copy)]
pub(super) struct Word<'a>(&'a [u8]);

#[derive(Clone, Copy)]
enum ReadingLayout {
    Wide,
    Narrow,
    Packed,
}

impl ReadingLayout {
    fn legacy(narrow: bool) -> Self {
        if narrow {
            Self::Narrow
        } else {
            Self::Wide
        }
    }
}

fn spelling_len(header: u8) -> usize {
    // Cyrillic atoms use an even number of bytes, at most 96.
    usize::from(header & 0x7e)
}

fn spelling_bytes(record: &[u8]) -> &[u8] {
    &record[1..1 + spelling_len(record[0])]
}

fn singleton_count_bytes(header: u8) -> usize {
    usize::from((header >> 7) * 2 + (header & 1))
}

fn counted_readings(header: u16) -> (usize, usize) {
    (usize::from(header & 0x03ff), usize::from(header >> 10) + 1)
}

impl<'a> Word<'a> {
    pub(super) fn spelling(self) -> &'a [u8] {
        spelling_bytes(self.0)
    }

    pub(super) fn text(self) -> &'a str {
        std::str::from_utf8(self.spelling()).expect("validated spelling")
    }

    fn entry_bytes(narrow: bool) -> usize {
        if narrow {
            6
        } else {
            10
        }
    }

    fn read(r: &mut Reader<'a>, slots: usize, narrow: bool, inference_only: bool) -> Result<Self> {
        Ok(Self(r.region(|r| {
            r.word(false)?;
            let count = r.short()? as usize;
            if !(1..=512).contains(&count) {
                return Err("invalid surface index");
            }
            r.take(count * Self::entry_bytes(narrow))?;
            if !inference_only {
                Histogram::read(r, slots)?;
            }
            Ok(())
        })?))
    }

    fn read_packed(r: &mut Reader<'a>) -> Result<Self> {
        Ok(Self(r.region(|r| {
            let header = r.byte()?;
            let length = spelling_len(header);
            if !(1..=96).contains(&length) {
                return Err("invalid lexical atom");
            }
            let word = std::str::from_utf8(r.take(length)?).map_err(|_| "invalid UTF-8")?;
            if !word.chars().all(cyrillic) {
                return Err("invalid lexical atom");
            }
            let single_bytes = singleton_count_bytes(header);
            let (count, count_bytes) = if single_bytes == 0 {
                let (count, count_bytes) = counted_readings(r.short()?);
                if !(2..=512).contains(&count) || count_bytes > 3 {
                    return Err("invalid packed reading header");
                }
                (count, count_bytes)
            } else {
                (1, single_bytes)
            };
            r.take(count * (3 + count_bytes))?;
            Ok(())
        })?))
    }

    fn lists(self, narrow: bool) -> (&'a [u8], Histogram<'a>) {
        let data = &self.0[1 + spelling_len(self.0[0])..];
        let n = u16::from_le_bytes([data[0], data[1]]) as usize;
        let (analyses, rest) = data[2..].split_at(n * Self::entry_bytes(narrow));
        (analyses, Histogram(rest.get(2..).unwrap_or_default()))
    }

    fn packed_records(self) -> (&'a [u8], usize) {
        let header = self.0[0];
        let data = &self.0[1 + spelling_len(header)..];
        let single_bytes = singleton_count_bytes(header);
        if single_bytes == 0 {
            let (_, count_bytes) = counted_readings(u16::from_le_bytes([data[0], data[1]]));
            (&data[2..], 3 + count_bytes)
        } else {
            (data, 3 + single_bytes)
        }
    }

    fn entries(self, layout: ReadingLayout) -> impl Iterator<Item = (usize, usize, u32)> + 'a {
        let (records, width) = match layout {
            ReadingLayout::Wide => (self.lists(false).0, 10),
            ReadingLayout::Narrow => (self.lists(true).0, 6),
            ReadingLayout::Packed => self.packed_records(),
        };
        records.chunks_exact(width).map(|p| {
            let count = match *p {
                [a, b, slot, lo] => {
                    return (
                        usize::from(u16::from_le_bytes([a, b])),
                        usize::from(slot),
                        u32::from(lo),
                    )
                }
                [_, _, _, lo, hi] => u32::from(u16::from_le_bytes([lo, hi])),
                [_, _, _, lo, mid, hi] => u32::from_le_bytes([lo, mid, hi, 0]),
                _ => {
                    return (
                        u32::from_le_bytes(p[..4].try_into().unwrap()) as usize,
                        u16::from_le_bytes(p[4..6].try_into().unwrap()) as usize,
                        u32::from_le_bytes(p[6..10].try_into().unwrap()),
                    )
                }
            };
            (
                usize::from(u16::from_le_bytes([p[0], p[1]])),
                usize::from(p[2]),
                count,
            )
        })
    }
}

pub(super) struct WordTable<'a> {
    data: &'a [u8],
    // The last offset is the end of the last record. Reader caps the entire
    // package at 64 MiB, so every relative offset fits in u32.
    offsets: Vec<u32>,
}

impl<'a> WordTable<'a> {
    pub(super) fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    pub(super) fn at(&self, i: usize) -> Word<'a> {
        Word(&self.data[self.offsets[i] as usize..self.offsets[i + 1] as usize])
    }

    pub(super) fn iter_from(&self, start: usize) -> impl ExactSizeIterator<Item = Word<'a>> + '_ {
        (start..self.len()).map(|i| self.at(i))
    }

    fn key(&self, offset: u32) -> &'a [u8] {
        spelling_bytes(&self.data[offset as usize..])
    }

    pub(super) fn find(&self, word: &[u8]) -> Option<usize> {
        self.offsets[..self.len()]
            .binary_search_by(|&offset| self.key(offset).cmp(word))
            .ok()
    }

    pub(super) fn partition_point(&self, mut before: impl FnMut(&[u8]) -> bool) -> usize {
        self.offsets[..self.len()].partition_point(|&offset| before(self.key(offset)))
    }
}

/// Trained without access to the morphology snapshot.
pub struct Relations<'a> {
    pub(super) snapshot: &'a [u8],
    pub(super) tags: Vec<&'a str>,
    pub(super) lemmas: LemmaTable<'a>,
    pub(super) forms: WordTable<'a>,
    reading_layout: ReadingLayout,
    inference_only: bool,
    pub(super) inflection: Option<super::grammar::Inflection<'a>>,
    contexts: Vec<((u16, u16), Histogram<'a>)>,
    groups: usize,
    scale: f32,
    harmonics: &'a [u8],
    field: Option<Centres<'a>>,
    counts: Vec<f32>,
    types: Vec<f32>,
    pos: [f32; 128],
    total: f32,
}

#[derive(Default)]
pub(super) struct Cue<'a> {
    pub surface: Option<usize>,
    pub shape: Vec<(usize, f32)>,
    pub classes: Vec<(usize, f32)>,
    lexical: Histogram<'a>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct ContextForm {
    // Surface, lemma and role ids are one-based. The cluster keeps its original index.
    pub(super) surface: u32,
    pub(super) reading: [u32; 3],
}

pub(super) fn prefer_reading(
    earlier: (usize, usize, u32),
    later: (usize, usize, u32),
) -> (usize, usize, u32) {
    // Bindings are read in their validated order, including equal-support ties.
    if later.2 > earlier.2 {
        later
    } else {
        earlier
    }
}

pub(super) struct Context {
    pub(super) forms: [ContextForm; 3],
    pub grammar: Vec<f32>,
    adjust: Option<Adjust>,
    cues: Vec<Vec<(usize, f32)>>,
}

impl Context {
    pub fn upper(&self, t: usize) -> f32 {
        self.adjust.as_ref().map_or(1., |a| a.upper(t))
    }
}

impl<'a> Relations<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self> {
        let packed = data.starts_with(b"LAYRELA7");
        let inference_only = packed || data.starts_with(b"LAYRELA6");
        let narrow_readings = inference_only || data.starts_with(b"LAYRELA5");
        let reading_layout = if packed {
            ReadingLayout::Packed
        } else {
            ReadingLayout::legacy(narrow_readings)
        };
        let compact = narrow_readings || data.starts_with(b"LAYRELA3");
        let gated_diagnostic = data.starts_with(b"LAYRELA4");
        let trained = compact || gated_diagnostic || data.starts_with(b"LAYRELA2");
        let mut r = Reader::package(
            data,
            if packed {
                b"LAYRELA7"
            } else if inference_only {
                b"LAYRELA6"
            } else if narrow_readings {
                b"LAYRELA5"
            } else if gated_diagnostic {
                b"LAYRELA4"
            } else if compact {
                b"LAYRELA3"
            } else if trained {
                b"LAYRELA2"
            } else {
                b"LAYRELA1"
            },
        )?;
        let tags = r.tags()?;
        if narrow_readings && tags.len() > 256 {
            return Err("narrow analysis role out of bounds");
        }
        let mut counts = vec![0.0; tags.len()];
        let mut types = counts.clone();
        let mut pos = [0.0; 128];
        let n = r.count(if narrow_readings { 65_536 } else { 400_000 })?;
        let mut rows = Vec::with_capacity(n);
        let mut next_offset = 0_u32;
        let mut cells = 0;
        let lemma_bytes = r.region(|r| {
            let mut previous_key = None;
            for _ in 0..n {
                let key = r.word(false)?;
                let cluster = r.byte()?;
                let slots = Histogram::read(r, tags.len())?;
                if slots.0.is_empty() || previous_key.is_some_and(|previous| previous >= key) {
                    return Err("invalid lemma key");
                }
                let mut parts = 0_u32;
                let mut mass = 0_u64;
                for (s, m) in slots.entries() {
                    let part = tags[s].as_bytes()[0];
                    counts[s] += m as f32;
                    types[s] += 1.0;
                    pos[usize::from(part)] += m as f32;
                    parts |= 1_u32 << (part - b'A');
                    mass += u64::from(m);
                }
                // At most 96 spelling bytes and 512 six-byte role entries.
                let key_bytes = key.len() as u8;
                let slots_bytes = slots.0.len() as u16;
                cells += usize::from(slots_bytes) / 6;
                let slots_offset = next_offset + (1 + key.len() + LemmaTable::SLOT_HEADER) as u32;
                rows.push(LemmaRow {
                    slots_offset,
                    slots_or_mass: LemmaRow::slots_or_mass(slots_bytes, parts, mass),
                    key_bytes,
                    cluster,
                });
                next_offset = slots_offset + u32::from(slots_bytes);
                previous_key = Some(key);
            }
            Ok(())
        })?;
        debug_assert_eq!(next_offset as usize, lemma_bytes.len());
        let lemmas = LemmaTable {
            data: lemma_bytes,
            rows,
        };
        let total: f32 = counts.iter().sum();
        if counts.contains(&0.) || !(1.0..=1.0e9).contains(&total) {
            return Err("invalid slot cardinality");
        }
        let forms = {
            // Roles are already sorted and validated in each lemma's slots.
            // Retain one mutable balance per slot in that exact order.
            let mut budget = Vec::with_capacity(cells);
            let mut starts = Vec::with_capacity(lemmas.len());
            for row in &lemmas.rows {
                // Every entry occupies six bytes within a 64 MiB snapshot.
                starts.push(budget.len() as u32);
                budget.extend(lemmas.slots(row).entries().map(|(_, count)| count));
            }
            let n = r.count(500_000)?;
            let mut offsets = Vec::with_capacity(n + 1);
            let mut next_offset = 0_u32;
            let data = r.region(|r| {
                let mut previous_word = None;
                for _ in 0..n {
                    let entry = if packed {
                        Word::read_packed(r)?
                    } else {
                        Word::read(r, tags.len(), narrow_readings, inference_only)?
                    };
                    let word = entry.spelling();
                    if previous_word.is_some_and(|last| last >= word) {
                        return Err("invalid surface index");
                    }
                    let mut previous = None;
                    let mut max_count = 0;
                    for (l, t, n) in entry.entries(reading_layout) {
                        if previous.is_some_and(|last| last >= (l, t)) || n == 0 {
                            return Err("duplicate or invalid analysis");
                        }
                        let slot = lemmas
                            .rows
                            .get(l)
                            .and_then(|row| {
                                lemmas.slots(row).entries().position(|(role, _)| role == t)
                            })
                            .ok_or("unbound surface")?;
                        let left = &mut budget[starts[l] as usize + slot];
                        *left = left.checked_sub(n).ok_or("excess surface mass")?;
                        max_count = max_count.max(n);
                        previous = Some((l, t));
                    }
                    if packed {
                        let width = if max_count <= 0xff {
                            4
                        } else if max_count <= 0xffff {
                            5
                        } else {
                            6
                        };
                        if entry.packed_records().1 != width {
                            return Err("non-canonical reading width");
                        }
                    }
                    offsets.push(next_offset);
                    next_offset += entry.0.len() as u32;
                    previous_word = Some(word);
                }
                Ok(())
            })?;
            if budget.iter().any(|&count| count != 0) {
                return Err("missing surface mass");
            }
            debug_assert_eq!(next_offset as usize, data.len());
            offsets.push(next_offset);
            WordTable { data, offsets }
        };
        let contexts = if inference_only {
            Vec::new()
        } else {
            let n = r.count(tags.len() * (tags.len() + 1))?;
            let mut contexts = Vec::with_capacity(n);
            for _ in 0..n {
                let (a, b) = (r.short()?, r.short()?);
                if a as usize >= tags.len() || (b != u16::MAX && b as usize >= tags.len()) {
                    return Err("unknown context role");
                }
                contexts.push(((a, b), Histogram::read(&mut r, tags.len())?));
            }
            contexts.sort_unstable_by_key(|x| x.0);
            if contexts.windows(2).any(|s| s[0].0 == s[1].0) {
                return Err("duplicate context");
            }
            contexts
        };
        let groups = r.byte()? as usize + 1;
        let scale = r.byte()? as f32;
        if groups < 2
            || (compact && scale > 1.)
            || (!compact && !(16.0..=128.0).contains(&scale))
            || lemmas.clusters().any(|cluster| cluster >= groups)
        {
            return Err("incompatible group table");
        }
        let harmonics = r.take(if compact {
            0
        } else {
            groups * groups * tags.len() * 6
        })?;
        let field = if trained {
            let mut probabilities = vec![0.; tags.len() * groups];
            for row in &lemmas.rows {
                for (s, m) in lemmas.slots(row).entries() {
                    probabilities[s * groups + usize::from(row.cluster)] += m as f32;
                }
            }
            for (p, n) in probabilities.chunks_exact_mut(groups).zip(&counts) {
                for c in p.iter_mut() {
                    *c /= n;
                }
            }
            Some(Centres::read(
                &mut r,
                forms.len(),
                tags.len(),
                groups,
                probabilities,
                gated_diagnostic || (compact && scale == 1.),
                packed,
            )?)
        } else {
            None
        };
        r.finish()?;
        Ok(Self {
            snapshot: &data[data.len() - 32..],
            tags,
            lemmas,
            forms,
            reading_layout,
            inference_only,
            inflection: None,
            contexts,
            groups,
            scale,
            harmonics,
            field,
            counts,
            types,
            pos,
            total,
        })
    }

    pub(super) fn with_inflection(mut self, data: &'a [u8]) -> Result<Self> {
        self.inflection = Some(super::grammar::Inflection::read(
            data,
            b"LAYGRM02",
            &self,
            1.5,
        )?);
        Ok(self)
    }

    pub(super) fn cluster_count(&self) -> usize {
        self.groups
    }

    pub(super) fn root(&self, key: &str) -> Option<usize> {
        self.lemmas.find(key.as_bytes())
    }

    fn pattern(&self, a: usize, b: u16) -> Histogram<'a> {
        self.contexts
            .binary_search_by_key(&(a as u16, b), |x| x.0)
            .map(|n| self.contexts[n].1)
            .unwrap_or_default()
    }

    fn cue(
        &self,
        word: &str,
        fallback: &impl Fn(&str) -> Vec<usize>,
        leader: Option<&mut ContextForm>,
    ) -> Cue<'a> {
        if let Some(i) = self.forms.find(word.as_bytes()) {
            let record = self.forms.at(i);
            let readings = self.readings(record);
            let total = if let Some(leader) = leader {
                let mut best = (0, 0, 0);
                let total = readings
                    .map(|reading| {
                        best = prefer_reading(best, reading);
                        reading.2 as f32
                    })
                    .sum::<f32>();
                let (l, t, _) = best;
                *leader = ContextForm {
                    surface: (i + 1) as u32,
                    reading: [
                        (l + 1) as u32,
                        self.lemmas.cluster(l) as u32,
                        (t + 1) as u32,
                    ],
                };
                total
            } else {
                readings.map(|(_, _, m)| m as f32).sum::<f32>()
            };
            let normalizer = total.recip();
            let mut out = Cue {
                surface: Some(i),
                lexical: if self.inference_only {
                    Histogram::default()
                } else {
                    record
                        .lists(matches!(self.reading_layout, ReadingLayout::Narrow))
                        .1
                },
                ..Cue::default()
            };
            for (l, t, m) in self.readings(record) {
                let weight = m as f32 * normalizer;
                out.shape.push((t, weight));
                let cluster = self.lemmas.cluster(l);
                if cluster != 0 {
                    out.classes.push((cluster, weight));
                }
            }
            return out;
        }
        let tags = fallback(word);
        let mut cue = Cue::default();
        for &s in &tags {
            cue.shape.push((s, 1. / tags.len() as f32));
        }
        cue
    }

    pub(super) fn validate_mode(&self, mode: Mode) -> Result<()> {
        if self.inference_only && !mode.learned() {
            return Err("inference snapshot requires a learned relation mode");
        }
        Ok(())
    }

    pub(super) fn read_projection(&self, bytes: &[u8]) -> Result<CentreProjection> {
        self.field
            .as_ref()
            .ok_or("missing trained readout")?
            .read_projection(bytes)
    }

    #[cfg(test)]
    pub(super) fn context(
        &self,
        s: &str,
        mode: Mode,
        conditional: Option<&super::centres::Rows>,
        capture_leaders: bool,
        fallback: impl Fn(&str) -> Vec<usize>,
    ) -> Result<Context> {
        self.context_using(s, mode, conditional, capture_leaders, None, fallback)
    }

    pub(super) fn context_using(
        &self,
        s: &str,
        mode: Mode,
        conditional: Option<&super::centres::Rows>,
        capture_leaders: bool,
        projection: Option<&CentreProjection>,
        fallback: impl Fn(&str) -> Vec<usize>,
    ) -> Result<Context> {
        self.validate_mode(mode)?;
        if self.harmonics.is_empty() && mode.needs_harmonics() {
            return Err("diagnostic tables absent in compact file");
        }
        let preceding = s.rsplit(['.', '!', '?', '\n']).next().unwrap_or("");
        let mut forms = [ContextForm::default(); 3];
        let mut features: super::grammar::Features = [0.; super::grammar::CONTEXT_WIDTH];
        let mut next = self.inflection.as_ref().filter(|_| mode == Mode::Field);
        let cues = preceding
            .rsplit(|c| !cyrillic(c) && !matches!(c, 'А'..='Я' | 'Ё'))
            .filter(|x| !x.is_empty())
            .take(3)
            .enumerate()
            .map(|(i, x)| {
                // Both compilers use lowercase. Keep the same token boundary
                // for capitals, without copying an entire document or turning
                // one oversized word into a different, shorter word.
                if x.len() > 96 {
                    next = None;
                    return Cue::default();
                }
                let leader = if capture_leaders {
                    Some(&mut forms[i])
                } else {
                    None
                };
                let lowercase;
                let normalized = if x.chars().all(cyrillic) {
                    x
                } else {
                    lowercase = x.to_lowercase();
                    &lowercase
                };
                let record = self.cue(normalized, &fallback, leader);
                if let Some(model) = next {
                    model.project(
                        normalized,
                        record.surface,
                        super::grammar::LEFT - 1 - i,
                        &mut features,
                    );
                }
                record
            })
            .collect::<Vec<_>>();
        let mut grammar = self
            .counts
            .iter()
            .map(|n| n / self.total)
            .collect::<Vec<_>>();
        if mode.learned() {
            let field = self.field.as_ref().ok_or("missing trained readout")?;
            let adjust = if cues.is_empty() {
                None
            } else {
                let adjusted = field.evaluate(&cues, mode, &mut grammar, conditional, projection);
                if let Some(model) = next {
                    model.mix(&features, &mut grammar);
                }
                adjusted
            };
            return Ok(Context {
                forms,
                grammar,
                adjust,
                cues: Vec::new(),
            });
        }
        if mode == Mode::Prior {
            return Ok(Context {
                forms,
                grammar,
                adjust: None,
                cues: Vec::new(),
            });
        }
        if let Some(last) = cues.first() {
            if !last.shape.is_empty() {
                let mut mixture = vec![0.; grammar.len()];
                let mut row = grammar.clone();
                for &(a, p) in &last.shape {
                    row.copy_from_slice(&grammar);
                    self.pattern(a, u16::MAX).interpolate(&mut row);
                    for (dst, x) in mixture.iter_mut().zip(&row) {
                        *dst += p * x;
                    }
                }
                grammar = mixture;
            }
            last.lexical.interpolate(&mut grammar);
            if let Some(before) = cues.get(1) {
                if !last.shape.is_empty() && !before.shape.is_empty() {
                    let mut mixture = vec![0.; grammar.len()];
                    let mut row = grammar.clone();
                    for &(a, p) in &last.shape {
                        for &(b, q) in &before.shape {
                            row.copy_from_slice(&grammar);
                            self.pattern(a, b as u16).interpolate(&mut row);
                            for (dst, x) in mixture.iter_mut().zip(&row) {
                                *dst += p * q * x;
                            }
                        }
                    }
                    grammar = mixture;
                }
            }
        }
        Ok(Context {
            forms,
            grammar,
            adjust: None,
            cues: cues.into_iter().map(|c| c.classes).collect(),
        })
    }

    pub(super) fn support(&self, s: usize) -> f32 {
        self.counts[s]
    }

    pub(super) fn slot_counts(&self, l: usize) -> impl Iterator<Item = (usize, u32)> + 'a {
        self.lemmas.slots(&self.lemmas.rows[l]).entries()
    }

    pub(super) fn part_mass(&self, l: usize, s: usize) -> u64 {
        let part = self.tags[s].as_bytes()[0];
        let row = &self.lemmas.rows[l];
        if let Some(mass) = row.cached_mass(part) {
            return mass;
        }
        self.lemmas
            .slots(row)
            .entries()
            .filter(|&(t, _)| self.tags[t].as_bytes()[0] == part)
            .map(|(_, n)| u64::from(n))
            .sum()
    }

    /// One estimate per complete reading. Observed counts refer to the
    /// spelling, not all other forms in the slot. The back-off stays within
    /// one part of speech, including for homographs.
    pub(super) fn prior(&self, l: Option<usize>, s: usize, observed: u32) -> f32 {
        let part = self.tags[s].as_bytes()[0];
        let mass = l.map_or(0, |i| self.part_mass(i, s));
        let base = mass.max(1) as f32 / self.pos[part as usize];
        let k = self.types[s];
        (observed as f32 + k * base) / (self.counts[s] + k)
    }

    pub(super) fn form(&self, surface: &str) -> Option<Word<'a>> {
        self.forms
            .find(surface.as_bytes())
            .map(|i| self.forms.at(i))
    }

    pub(super) fn readings(
        &self,
        word: Word<'a>,
    ) -> impl Iterator<Item = (usize, usize, u32)> + 'a {
        word.entries(self.reading_layout)
    }

    /// Learned conditional log-lift. Lags have physical order. Neither
    /// lemma numbers nor cluster indices participate in phase arithmetic.
    fn relation(&self, mode: Mode, c: usize, slot: usize, k: usize, d: usize) -> f32 {
        let i = ((c * self.tags.len() + slot) * self.groups + k) * 6;
        let v = &self.harmonics[i..i + 6];
        let at = |n: usize| v[n] as i8 as f32 / self.scale;
        match mode {
            #[cfg(test)]
            Mode::Direct => at(3 + d),
            #[cfg(test)]
            Mode::NoPhase => at(0),
            _ => {
                let cell = PhaseCell {
                    re: at(1),
                    im: at(2),
                };
                let mut phi = ((d as f32) + 0.5) * std::f32::consts::FRAC_PI_3;
                if mode == Mode::Reverse {
                    phi = -phi;
                }
                let (im, re) = phi.sin_cos();
                let lift = at(0) + cell.re * re - cell.im * im;
                if mode == Mode::NoAnti {
                    lift.max(0.)
                } else {
                    lift
                }
            }
        }
    }

    pub(super) fn lift(&self, ctx: &Context, mode: Mode, slot: usize, k: usize) -> f32 {
        if mode.learned() {
            return ctx.adjust.as_ref().map_or(1., |rel| rel.factor(slot, k));
        }
        #[cfg(test)]
        if mode == Mode::Grammar {
            return 1.0;
        }
        if k == 0 || mode == Mode::Prior {
            return 1.0;
        }
        let mut value = 0.;
        let mut support = 0.;
        for (d, cues) in ctx.cues.iter().enumerate() {
            for &(c, w) in cues {
                value += w * self.relation(mode, c, slot, k, d);
                support += w;
            }
        }
        if support == 0. {
            1.0
        } else {
            (value / support).exp()
        }
    }
}

#[cfg(test)]
mod compact_word_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn magic(narrow: bool) -> &'static [u8; 8] {
        if narrow {
            b"LAYRELA5"
        } else {
            b"LAYRELA3"
        }
    }

    fn package(bytes: &[u8], narrow: bool) -> Vec<u8> {
        let mut data = magic(narrow).to_vec();
        data.extend_from_slice(b"\x0aru-slot-v1");
        data.extend_from_slice(bytes);
        data.extend_from_slice(&Sha256::digest(&data));
        data
    }

    fn record(n: u16, next: u16, narrow: bool) -> Vec<u8> {
        let mut row = vec![2, 0xd0, 0xb0];
        row.extend_from_slice(&n.to_le_bytes());
        for i in 0..n {
            let support = (512_u32 - u32::from(i % 512)).to_le_bytes();
            if narrow {
                row.extend_from_slice(&i.to_le_bytes());
                row.push((i % 7) as u8);
                row.extend_from_slice(&support[..3]);
            } else {
                row.extend_from_slice(&u32::from(i).to_le_bytes());
                row.extend_from_slice(&(i % 7).to_le_bytes());
                row.extend_from_slice(&support);
            }
        }
        row.extend_from_slice(&next.to_le_bytes());
        for j in 0..next {
            row.extend_from_slice(&j.to_le_bytes());
            row.extend_from_slice(&u32::from(j + 1).to_le_bytes());
        }
        row
    }

    #[test]
    fn lemma_row_uses_eight_bytes() {
        assert_eq!(std::mem::size_of::<LemmaRow>(), 8);
    }

    #[test]
    fn cached_part_mass_encoding_keeps_the_legacy_length_domain() {
        let row_for = |slots_bytes, parts, mass| LemmaRow {
            slots_offset: 6,
            slots_or_mass: LemmaRow::slots_or_mass(slots_bytes, parts, mass),
            key_bytes: 2,
            cluster: 0,
        };
        for part in b'A'..=b'Z' {
            let bit = 1_u32 << (part - b'A');
            for mass in [1, 2047] {
                let row = row_for(6, bit, mass);
                assert_eq!(row.cached_mass(part), Some(mass));
                let other = if part == b'Z' { b'A' } else { b'Z' };
                assert_eq!(row.cached_mass(other), Some(0));
            }
            let large = row_for(3072, bit, 2048);
            assert_eq!(large.slots_or_mass, 3072);
            assert_eq!(large.cached_mass(part), None);
        }
        let mixed = row_for(12, 3, 10);
        assert_eq!(mixed.slots_or_mass, 12);
        assert_eq!(mixed.cached_mass(b'A'), None);
    }

    #[test]
    fn original_slot_ranges_survive_both_row_encodings() {
        const COUNT: u16 = 512;
        for support in [1_u32, 4] {
            let mut bytes = vec![2, 0xd0, 0xb0, 0];
            bytes.extend_from_slice(&COUNT.to_le_bytes());
            for role in 0..COUNT {
                bytes.extend_from_slice(&role.to_le_bytes());
                bytes.extend_from_slice(&support.to_le_bytes());
            }
            let parts = 1 << (b'V' - b'A');
            let table = LemmaTable {
                data: &bytes,
                rows: vec![LemmaRow {
                    slots_offset: 6,
                    slots_or_mass: LemmaRow::slots_or_mass(
                        COUNT * 6,
                        parts,
                        u64::from(COUNT) * u64::from(support),
                    ),
                    key_bytes: 2,
                    cluster: 0,
                }],
            };
            let row = &table.rows[0];
            assert_eq!(row.cached_mass(b'V'), (support == 1).then_some(512));
            assert_eq!(table.key(0), "а");
            assert!(table
                .slots(row)
                .entries()
                .eq((0..usize::from(COUNT)).map(|role| (role, support))));
        }
    }

    #[test]
    fn part_mass_and_prior_match_the_previous_histogram_scan() {
        use super::super::tests::relations_encoded;
        for magic in [b"LAYRELA1", b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
            let bytes = relations_encoded(17, "", magic);
            let r = Relations::open(&bytes).unwrap();
            assert_eq!(r.lemmas.rows[0].cached_mass(b'V'), None);
            assert_eq!(r.lemmas.rows[1].cached_mass(b'V'), Some(4));
            assert_eq!(r.lemmas.rows[1].cached_mass(b'N'), Some(0));
            for l in 0..r.lemmas.len() {
                for s in 0..r.tags.len() {
                    let part = r.tags[s].as_bytes()[0];
                    let mass: u64 = r
                        .slot_counts(l)
                        .filter(|&(t, _)| r.tags[t].as_bytes()[0] == part)
                        .map(|(_, n)| u64::from(n))
                        .sum();
                    assert_eq!(r.part_mass(l, s), mass);
                    let base = mass.max(1) as f32 / r.pos[usize::from(part)];
                    let k = r.types[s];
                    for n in [0_u32, 1, 17] {
                        let want = (n as f32 + k * base) / (r.counts[s] + k);
                        assert_eq!(r.prior(Some(l), s, n).to_bits(), want.to_bits());
                    }
                }
            }
        }
    }

    #[test]
    fn word_tables_retain_separate_lengths_and_the_next_record() {
        for narrow in [false, true] {
            let layout = ReadingLayout::legacy(narrow);
            let mut rows = record(512, 7, narrow);
            rows.extend(record(1, 0, narrow));
            let buf = package(&rows, narrow);
            let mut r = Reader::package(&buf, magic(narrow)).unwrap();
            let a = Word::read(&mut r, 7, narrow, false).unwrap();
            let b = Word::read(&mut r, 7, narrow, false).unwrap();
            r.finish().unwrap();
            assert_eq!(a.entries(layout).count(), 512);
            assert_eq!(a.entries(layout).last(), Some((511, 0, 1)));
            assert_eq!(a.lists(narrow).1.entries().last(), Some((6, 7)));
            assert_eq!(b.entries(layout).collect::<Vec<_>>(), vec![(0, 0, 512)]);
            assert_eq!(b.lists(narrow).1.entries().count(), 0);
        }
        assert_eq!(
            std::mem::size_of::<Word<'_>>(),
            std::mem::size_of::<&[u8]>()
        );
    }

    #[test]
    fn word_tables_reject_short_headers_and_truncated_sections() {
        for narrow in [false, true] {
            let good = record(2, 7, narrow);
            let mut bad = vec![
                record(0, 0, narrow),
                record(513, 0, narrow),
                record(2, 8, narrow),
            ];
            bad.extend((0..good.len()).map(|i| good[..i].to_vec()));
            for row in bad {
                let mut bytes = record(1, 0, narrow);
                bytes.extend_from_slice(&row);
                let buf = package(&bytes, narrow);
                let mut r = Reader::package(&buf, magic(narrow)).unwrap();
                assert_eq!(
                    Word::read(&mut r, 7, narrow, false)
                        .unwrap()
                        .entries(ReadingLayout::legacy(narrow))
                        .count(),
                    1
                );
                assert!(Word::read(&mut r, 7, narrow, false).is_err());
            }
        }
    }

    #[test]
    fn narrow_readings_decode_each_unsigned_limit() {
        let row = [2, 0xd0, 0xb0, 1, 0, 255, 255, 255, 255, 255, 255, 0, 0];
        let buf = package(&row, true);
        let mut r = Reader::package(&buf, magic(true)).unwrap();
        let word = Word::read(&mut r, 256, true, false).unwrap();
        assert_eq!(
            word.entries(ReadingLayout::Narrow).collect::<Vec<_>>(),
            [(65_535, 255, 0xFF_FFFF)]
        );
        r.finish().unwrap();
    }

    #[test]
    fn packed_singletons_preserve_unsigned_support_and_maximum_spelling_length() {
        let spelling = "ё".repeat(48);
        for (support, width) in [
            (1_u32, 1_usize),
            (255, 1),
            (256, 2),
            (65_535, 2),
            (65_536, 3),
            (0xff_ffff, 3),
        ] {
            let mut record = vec![96 | ((width & 1) | ((width & 2) << 6)) as u8];
            record.extend_from_slice(spelling.as_bytes());
            record.extend([255, 255, 255]);
            record.extend_from_slice(&support.to_le_bytes()[..width]);
            let package = package(&record, true);
            let mut r = Reader::package(&package, magic(true)).unwrap();
            let word = Word::read_packed(&mut r).unwrap();
            r.finish().unwrap();
            assert_eq!(word.text(), spelling);
            assert_eq!(
                word.entries(ReadingLayout::Packed).collect::<Vec<_>>(),
                [(65_535, 255, support)],
            );
        }
    }

    #[test]
    fn packed_multis_keep_direct_access_at_the_maximum_count() {
        let mut record = vec![2, 0xd0, 0xb0];
        record.extend_from_slice(&(512_u16 | (1 << 10)).to_le_bytes());
        for lemma in 0..512_u16 {
            record.extend_from_slice(&lemma.to_le_bytes());
            record.push(255);
            record.extend_from_slice(&(lemma + 1).to_le_bytes());
        }
        let package = package(&record, true);
        let mut r = Reader::package(&package, magic(true)).unwrap();
        let word = Word::read_packed(&mut r).unwrap();
        r.finish().unwrap();
        assert_eq!(
            word.entries(ReadingLayout::Packed).nth(511),
            Some((511, 255, 512))
        );
        assert_eq!(word.entries(ReadingLayout::Packed).nth(512), None);
    }

    #[test]
    fn packed_reader_rejects_bad_counts_reserved_bits_and_truncation() {
        for (record, message) in [
            (&[0][..], "invalid lexical atom"),
            (&[2, 0xff, 0xff, 0, 0][..], "invalid UTF-8"),
            (&[2, 0xd0, 0xb0, 1, 0][..], "invalid packed reading header"),
            (&[2, 0xd0, 0xb0, 2, 12][..], "invalid packed reading header"),
            (&[2, 0xd0, 0xb0, 1, 2][..], "invalid packed reading header"),
            (
                &[131, 0xd0, 0xb0, 0, 0, 0, 255, 255][..],
                "truncated section",
            ),
        ] {
            let package = package(record, true);
            let mut r = Reader::package(&package, magic(true)).unwrap();
            assert_eq!(Word::read_packed(&mut r).err(), Some(message));
        }
    }
}

#[cfg(test)]
mod context_mass_proof {
    use super::super::tests::relations_encoded;
    use super::*;
    #[test]
    fn exact_expected_mass_including_the_zero_cluster() {
        for magic in [b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
            let bytes = relations_encoded(2, "context_tie", magic);
            let r = Relations::open(&bytes).unwrap();
            let mut first = ContextForm::default();
            for out in [None, Some(&mut first)] {
                let t = r.cue("бегать", &|_| panic!("missing word"), out);
                assert_eq!(t.shape, [(0, 0.25), (2, 0.5), (0, 0.25)]);
                assert_eq!(t.classes, [(1, 0.25), (1, 0.5)]);
            }
            assert_eq!(first.reading, [1, 1, 3]);
        }
    }
    #[test]
    fn integer_leader_and_sequential_single_precision_mass() {
        let bytes = relations_encoded(16_777_217, "context_tie", b"LAYRELA3");
        let r = Relations::open(&bytes).unwrap();
        let mut first = ContextForm::default();
        for out in [None, Some(&mut first)] {
            let t = r.cue("бегать", &|_| panic!("missing word"), out);
            assert_eq!(t.shape, [(0, 0.5), (2, 0.5), (0, 2. / 33_554_432.)]);
            assert_eq!(t.classes, [(1, 0.5), (1, 0.5)]);
        }
        assert_eq!(first.reading, [1, 1, 3]);
    }
}
