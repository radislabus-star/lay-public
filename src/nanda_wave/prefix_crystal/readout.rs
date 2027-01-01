use super::centres::CentreProjection;
use super::condition::{Cond, Signal, Summary};
use super::format::{cyrillic, Result};
use super::index::{Index, RunView};
use super::morphology::{PrefixDirectory, Projection};
use super::prior::Productivity;
use super::relations::Context;
use super::{Mode, Morphology, Relations};
use crate::nanda_wave::lexical_grokking::open_prefix::MAX_LETTERS;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
const MAX_CACHED_OBSERVED: usize = 150_000;

const VISIBLE: usize = 12;

#[derive(Clone, Copy)]
struct Search {
    full: bool,
    max_suffix_chars: usize,
}

impl Search {
    #[cfg(test)]
    fn unrestricted(full: bool) -> Self {
        Self {
            full,
            max_suffix_chars: MAX_LETTERS,
        }
    }

    fn word_limit(self, prefix: &str) -> usize {
        (prefix.len() / 2 + self.max_suffix_chars.min(MAX_LETTERS)).min(MAX_LETTERS)
    }
}

enum Spelling<'a> {
    Borrowed(&'a str),
    Projected(Projection<'a>),
}

impl Spelling<'_> {
    fn into_string(self) -> String {
        match self {
            Self::Borrowed(text) => text.to_owned(),
            Self::Projected(projection) => projection.surface(),
        }
    }

    fn write_to(self, destination: &mut String) {
        match self {
            Self::Borrowed(text) => text.clone_into(destination),
            Self::Projected(projection) => projection.write_surface(destination),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Hypothesis {
    pub surface: String,
    pub lemma: String,
    pub role: String,
    pub score: f32,
    pub lemma_tie: bool,
    pub(super) role_tie: bool,
    pub(super) seen_at: Option<std::num::NonZeroU32>,
    pub(super) meta: (Option<usize>, usize, Option<usize>),
}

// Only readings at the same maximal score participate. A lemma conflict
// dominates a role conflict and the result is independent of traversal order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReadingTie {
    None,
    Role,
    Lemma,
}

impl Hypothesis {
    fn joint_tie(&self, other: &Self) -> ReadingTie {
        if self.lemma_tie || other.lemma_tie || self.lemma != other.lemma {
            ReadingTie::Lemma
        } else if self.role_tie || other.role_tie || self.role != other.role {
            ReadingTie::Role
        } else {
            ReadingTie::None
        }
    }

    fn set_tie(&mut self, tie: ReadingTie) {
        self.lemma_tie = tie == ReadingTie::Lemma;
        self.role_tie = tie == ReadingTie::Role;
    }

    pub(super) fn unique_reading(&self) -> bool {
        !self.lemma_tie && !self.role_tie
    }

    fn observed_at(mut self, index: usize) -> Self {
        self.seen_at = std::num::NonZeroU32::new(index as u32 + 1);
        self
    }
    fn binding(mut self, l: Option<usize>, t: usize, root: Option<usize>) -> Self {
        self.meta = (l, t, root);
        self
    }
    pub(super) fn new(surface: String, lemma: String, role: &str, score: f32) -> Self {
        Self::from_strings(surface, lemma, role.to_owned(), score)
    }

    // Both readers validate nonempty role labels. The empty role exists only
    // in the local pool until the two labels are needed for a tie or output.
    fn pending(spare: Option<Self>, surface: Spelling<'_>, score: f32) -> Self {
        Self::with_buffers(spare, surface, Spelling::Borrowed(""), "", score)
    }

    fn with_buffers(
        spare: Option<Self>,
        surface: Spelling<'_>,
        lemma: Spelling<'_>,
        role: &str,
        score: f32,
    ) -> Self {
        if let Some(Self {
            surface: mut surface_buffer,
            lemma: mut lemma_buffer,
            role: mut role_buffer,
            ..
        }) = spare
        {
            surface.write_to(&mut surface_buffer);
            lemma.write_to(&mut lemma_buffer);
            role.clone_into(&mut role_buffer);
            Self::from_strings(surface_buffer, lemma_buffer, role_buffer, score)
        } else {
            Self::new(surface.into_string(), lemma.into_string(), role, score)
        }
    }

    fn from_strings(surface: String, lemma: String, role: String, score: f32) -> Self {
        Self {
            surface,
            lemma,
            role,
            score,
            lemma_tie: false,
            role_tie: false,
            meta: (None, 0, None),
            seen_at: None,
        }
    }
}

#[derive(Default)]
pub struct Readout {
    pub choices: Vec<Hypothesis>,
    #[cfg(test)]
    pub examined: usize,
}

/// Only accepted personal tokens may supply counts. No observed keystrokes or
/// pending hints are converted into evidence by this library.
#[derive(Default)]
pub struct PersonalHistory(BTreeMap<String, BTreeMap<String, u32>>);

impl PersonalHistory {
    #[cfg(test)]
    pub fn from_counts(items: impl IntoIterator<Item = (String, String, u32)>) -> Result<Self> {
        let mut h = Self::default();
        for (root, surface, count) in items {
            if [root.as_str(), surface.as_str()]
                .iter()
                .any(|w| w.is_empty() || w.len() > 96 || !w.chars().all(cyrillic))
                || !(1..=1_000_000).contains(&count)
            {
                return Err("invalid accepted history entry");
            }
            if h.0
                .entry(surface)
                .or_default()
                .insert(root, count)
                .is_some()
            {
                return Err("duplicate personal frequency");
            }
        }
        Ok(h)
    }
}

/// One spelling id per morphology root. Relation ids keep their original
/// numbers. New spellings follow them in first-root order, independent of
/// hash iteration. These ids never replace morphology bindings in hypotheses.
#[derive(Default)]
pub(super) struct RootIndex {
    ids: Vec<u32>,
    known: usize,
    pub(super) unseen: usize,
}

impl RootIndex {
    pub(super) fn new(m: &Morphology<'_>, r: &Relations<'_>) -> Self {
        let known = r.lemmas.len();
        let mut ids = Vec::with_capacity(m.roots());
        let mut unseen = HashMap::<String, usize>::new();
        let mut word = String::new();
        for root in 0..m.roots() {
            m.lemma(root).write_surface(&mut word);
            let id = if let Some(i) = r.root(&word) {
                i
            } else if let Some(&i) = unseen.get(word.as_str()) {
                i
            } else {
                let i = known + unseen.len();
                unseen.insert(word.clone(), i);
                i
            };
            // The readers allow at most 400,000 lemmas and 500,000 roots.
            ids.push(u32::try_from(id).expect("validated root id"));
        }
        Self {
            ids,
            known,
            unseen: unseen.len(),
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.ids.iter().map(|&id| id as usize)
    }

    fn known(&self, root: usize) -> Option<usize> {
        // A standalone forms control has no relation bindings.
        let id = *self.ids.get(root)? as usize;
        (id < self.known).then_some(id)
    }

    pub(super) fn unseen_row(&self, root: usize) -> usize {
        self.ids[root] as usize - self.known
    }
}

#[derive(Clone, Copy, Default)]
struct ObservedBoundary {
    word: u32,
    reading: u32,
}

struct ObservedIndex {
    locations: Box<[u32]>,
    prefixes: Box<[ObservedBoundary]>,
    priors: Box<[f32]>,
    index: Index,
}

impl ObservedIndex {
    const RADIX: usize = 34;
    const KEYS: usize = Self::RADIX * Self::RADIX;

    fn prefix_key(word: &[u8]) -> Option<(usize, usize)> {
        let mut key = 0;
        let mut width = Self::KEYS;
        for letter in word.chunks(2).take(2) {
            let digit = match letter {
                [0xd0, lo @ 0xb0..=0xbf] => usize::from(*lo - 0xb0) + 1,
                [0xd1, lo @ 0x80..=0x8f] => usize::from(*lo - 0x80) + 17,
                [0xd1, 0x91] => 33, // ё follows я in UTF-8.
                _ => return None,
            };
            width /= Self::RADIX;
            key += digit * width;
        }
        Some((key, width))
    }

    fn new(r: &Relations<'_>, productive: Option<&Productivity>) -> Self {
        let words = r.forms.iter_from(0);
        let word_count = words.len();
        let mut locations = Vec::new();
        let mut prefixes = vec![ObservedBoundary::default(); Self::KEYS + 1];
        let mut next = 0;
        for (i, w) in words.enumerate() {
            let (key, _) = Self::prefix_key(w.spelling()).expect("validated observed alphabet");
            if next <= key {
                prefixes[next..=key].fill(ObservedBoundary {
                    word: i as u32,
                    reading: locations.len() as u32,
                });
                next = key + 1;
            }
            // Up to 512 readings per observed word, checked by the reader.
            locations.extend(
                r.readings(w)
                    .enumerate()
                    .map(|(j, _)| ((i << 9) | j) as u32),
            );
        }
        prefixes[next..].fill(ObservedBoundary {
            word: word_count as u32,
            reading: locations.len() as u32,
        });
        let locations = locations.into_boxed_slice();
        let priors = if locations.len() <= MAX_CACHED_OBSERVED {
            (0..locations.len())
                .map(|_| AtomicU32::new(0))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let index = Index::new(locations.len(), |i| {
            let key = locations[i] as usize;
            let (l, t, n) = r.readings(r.forms.at(key >> 9)).nth(key & 511)?;
            let prior = lexical(r, productive, Some(l), t, n);
            // Each ordinal belongs to one page, and the index joins all writers.
            if let Some(slot) = priors.get(i) {
                slot.store(prior.to_bits(), Relaxed);
            }
            Some((t, prior))
        });
        Self {
            locations,
            prefixes: prefixes.into_boxed_slice(),
            priors: priors
                .into_iter()
                .map(|n| f32::from_bits(n.into_inner()))
                .collect(),
            index,
        }
    }

    fn partition_words(
        r: &Relations<'_>,
        mut window: Range<usize>,
        before: impl Fn(&[u8]) -> bool,
    ) -> usize {
        while window.start < window.end {
            let mid = window.start + window.len() / 2;
            if before(r.forms.at(mid).spelling()) {
                window.start = mid + 1;
            } else {
                window.end = mid;
            }
        }
        window.start
    }

    fn first_reading(&self, window: Range<usize>, word: usize) -> usize {
        let first = window.start;
        first + self.locations[window].partition_point(|&k| (k >> 9) < word as u32)
    }

    fn scope(&self, r: &Relations<'_>, prefix: &[u8]) -> (usize, usize, Option<Range<usize>>) {
        let Some((key, width)) = Self::prefix_key(prefix) else {
            let begin = r.forms.partition_point(|word| word <= prefix);
            let end = r
                .forms
                .partition_point(|word| word <= prefix || word.starts_with(prefix));
            let all = 0..self.locations.len();
            let scope = self.first_reading(all.clone(), begin)..self.first_reading(all, end);
            return (
                begin,
                scope.start,
                self.index.applies(&scope).then_some(scope),
            );
        };
        let low = self.prefixes[key];
        let high = self.prefixes[key + width];
        let words = low.word as usize..high.word as usize;
        let readings = low.reading as usize..high.reading as usize;
        if prefix.len() <= 4 {
            let begin = words.start;
            let exact = (!words.is_empty())
                .then(|| r.forms.at(begin))
                .filter(|w| w.spelling() == prefix);
            let begin = begin + exact.is_some() as usize;
            let start = readings.start + exact.map_or(0, |w| r.readings(w).count());
            let scope = start..readings.end;
            return (
                begin,
                scope.start,
                self.index.applies(&scope).then_some(scope),
            );
        }

        let begin = Self::partition_words(r, words.clone(), |word| word <= prefix);
        let start = self.first_reading(readings.clone(), begin);
        // A missing 513th matching reading proves a linear window whenever
        // the index still admits 512 or fewer readings to the linear path.
        let probe = start + 512;
        if !self.index.applies(&readings)
            || !self.index.applies(&(start..probe))
                && (probe >= readings.end
                    || !r
                        .forms
                        .at((self.locations[probe] >> 9) as usize)
                        .spelling()
                        .starts_with(prefix))
        {
            return (begin, start, None);
        }
        let end = Self::partition_words(r, begin..words.end, |word| word.starts_with(prefix));
        let scope = start..self.first_reading(start..readings.end, end);
        (
            begin,
            scope.start,
            self.index.applies(&scope).then_some(scope),
        )
    }
}

/// Input coupling is explicit and immutable. Neither package is needed to
/// load the other. The index here only joins *after* separate validation.
pub struct Predictor<'a> {
    cond: Option<Cond>,
    m: Option<&'a Morphology<'a>>,
    r: Option<&'a Relations<'a>>,
    role: Vec<Option<usize>>,
    roots: RootIndex,
    productive: Option<Productivity>,
    index: Option<(Index, PrefixDirectory)>,
    seen_index: Option<ObservedIndex>,
}

/// Numeric context for the isolated preview driver. The caller owns the
/// trajectory checks and supplies the current prefix and history each time.
#[cfg(test)]
pub struct PreparedContext<'p, 'a> {
    model: &'p Predictor<'a>,
    mode: Mode,
    context: Context,
    correction: Option<Signal<'p>>,
}

#[cfg(test)]
impl PreparedContext<'_, '_> {
    pub fn suggest(&mut self, prefix: &str, history: &PersonalHistory) -> Result<Readout> {
        if !self.model.validate_request(self.mode, prefix)? {
            return Ok(Readout::default());
        }
        let rank = Rank::new(
            self.model.r.expect("prepared relation package"),
            &self.context,
            self.mode,
            self.model.productive_for(self.mode),
        );
        if let Some(signal) = &mut self.correction {
            signal.set_prefix_length(prefix.len() / 2);
        }
        Ok(self.model.search(
            self.mode,
            prefix,
            history,
            Search::unrestricted(false),
            Some(rank),
            self.correction.as_ref(),
        ))
    }
}

// During a bounded ranked scan all surfaces share the same prefix.
// The validated alphabet is U+0430..U+044F and U+0451. The low byte of
// each code point is nonzero and preserves UTF-8 order, including ё.
// Zero padding sorts a shorter suffix before its extensions.
#[derive(Clone, Copy)]
struct PreviewRow {
    suffix: [u8; MAX_LETTERS],
    score: f32,
    source: u32,
    lemma: u32,
    role: u16,
    len: u8,
    tie: ReadingTie,
}

impl PreviewRow {
    // At most 500,000 observed words or roots, 400,000 known lemmas and
    // 512 roles. The marker distinguishes a generated reading of a known
    // lemma from an observation with the same spelling.
    const ROOT: u32 = 1 << 31;

    fn pack(bytes: &[u8]) -> [u8; MAX_LETTERS] {
        let mut codes = [0; MAX_LETTERS];
        let tail = std::str::from_utf8(bytes).expect("validated preview suffix");
        for (c, slot) in tail.chars().zip(&mut codes[..bytes.len() / 2]) {
            debug_assert!(cyrillic(c));
            *slot = c as u8;
        }
        codes
    }

    fn observed(suffix: &[u8], index: usize, lemma: usize, role: usize, score: f32) -> Self {
        Self {
            suffix: Self::pack(suffix),
            score,
            source: index as u32,
            lemma: lemma as u32,
            role: role as u16,
            len: (suffix.len() / 2) as u8,
            tie: ReadingTie::None,
        }
    }

    fn generated(
        projection: Projection<'_>,
        skip: usize,
        lemma: Option<usize>,
        role: usize,
        score: f32,
    ) -> Self {
        let mut suffix = [0; MAX_LETTERS * 2];
        let len = projection.len() * 2 - skip;
        projection.copy_tail(&mut suffix[..len]);
        Self {
            suffix: Self::pack(&suffix[..len]),
            score,
            source: Self::ROOT | projection.root as u32,
            lemma: lemma.map_or(u32::MAX, |l| l as u32),
            role: role as u16,
            len: (len / 2) as u8,
            tie: ReadingTie::None,
        }
    }

    fn codes(&self) -> &[u8] {
        &self.suffix[..usize::from(self.len)]
    }

    fn append_suffix(&self, text: &mut String) {
        for &code in self.codes() {
            text.push(char::from_u32(0x0400 + u32::from(code)).expect("Russian letter"));
        }
    }

    fn resolve(&self, model: &Predictor<'_>, surface: String) -> Hypothesis {
        let generated = self.source & Self::ROOT != 0;
        let mut h = Hypothesis::from_strings(surface, String::new(), String::new(), self.score)
            .binding(
                (self.lemma != u32::MAX).then_some(self.lemma as usize),
                usize::from(self.role),
                generated.then_some((self.source & !Self::ROOT) as usize),
            );
        if !generated {
            h = h.observed_at(self.source as usize);
        }
        h.set_tie(self.tie);
        model.resolve_choice(&mut h);
        h
    }

    fn finish(&self, model: &Predictor<'_>, prefix: &str) -> Hypothesis {
        let mut text = String::with_capacity(prefix.len() + 2 * usize::from(self.len));
        text.push_str(prefix);
        self.append_suffix(&mut text);
        self.resolve(model, text)
    }
}

#[derive(Default)]
struct Pool {
    max_word_chars: usize,
    preview: Option<Vec<PreviewRow>>,
    choices: Vec<Hypothesis>,
    spare: Option<Hypothesis>,
    examined: usize,
    seen: HashMap<(String, String, String), usize>,
    surface_presence: Option<[u64; 4]>,
    limit: Option<usize>,
}

fn order(a: &Hypothesis, b: &Hypothesis) -> std::cmp::Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| a.surface.cmp(&b.surface))
        .then_with(|| a.lemma.cmp(&b.lemma))
        .then_with(|| a.role.cmp(&b.role))
}

/// Inspect the complete anonymous lattice in base-score order, retaining
/// the same leading spellings and same-score lemma conflicts as the preview.
fn leading_spellings(choices: &[Hypothesis], capacity: usize) -> Vec<Hypothesis> {
    let mut ordered: Vec<_> = choices.iter().filter(|h| h.score > 0.).collect();
    ordered.sort_unstable_by(|a, b| order(a, b));
    let mut selected: Vec<Hypothesis> = Vec::with_capacity(capacity);
    let mut positions = HashMap::<&str, usize>::with_capacity(capacity);
    for h in ordered {
        if selected.len() == capacity && h.score < selected[capacity - 1].score {
            break;
        }
        if let Some(&i) = positions.get(h.surface.as_str()) {
            let p = &mut selected[i];
            if p.score == h.score {
                p.set_tie(p.joint_tie(h));
            }
        } else if selected.len() < capacity {
            positions.insert(h.surface.as_str(), selected.len());
            selected.push(h.clone());
        }
    }
    selected
}

impl Pool {
    fn floor(&self, cap: usize) -> Option<f32> {
        if let Some(rows) = &self.preview {
            (rows.len() == cap).then(|| rows[cap - 1].score)
        } else {
            (self.choices.len() == cap).then(|| self.choices[cap - 1].score)
        }
    }

    fn excludes(&self, cap: usize, upper: f32) -> bool {
        self.floor(cap).is_some_and(|floor| upper < floor)
    }

    fn surface_bit(surface: &str) -> (usize, u64) {
        Self::byte_bit(surface.as_bytes())
    }

    fn byte_bit(bytes: &[u8]) -> (usize, u64) {
        let sample =
            if let Some((head, tail)) = bytes.first_chunk::<8>().zip(bytes.last_chunk::<8>()) {
                u64::from_le_bytes(*head).rotate_left(17) ^ u64::from_le_bytes(*tail)
            } else {
                let mut short = [0; 8];
                short[..bytes.len()].copy_from_slice(bytes);
                u64::from_le_bytes(short)
            };
        let mixed = (sample ^ bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let i = (mixed >> 56) as usize;
        (i / 64, 1_u64 << (i % 64))
    }

    fn ranked_offer(
        &mut self,
        score: f32,
        model: &Predictor<'_>,
        row: impl FnOnce() -> PreviewRow,
        emit: impl FnOnce(Option<Hypothesis>) -> Hypothesis,
    ) {
        let Some(rows) = self.preview.as_mut() else {
            self.admit_with(score, |h| model.resolve_choice(h), emit);
            return;
        };
        let cap = self.limit.expect("bounded preview");
        if rows.len() == cap && rows[cap - 1].score > score || score <= 0. {
            return;
        }
        Self::place_preview(
            rows,
            cap,
            self.surface_presence.get_or_insert([0; 4]),
            row(),
            model,
        );
    }

    fn place_preview(
        rows: &mut Vec<PreviewRow>,
        cap: usize,
        presence: &mut [u64; 4],
        mut row: PreviewRow,
        model: &Predictor<'_>,
    ) {
        let (word, bit) = Self::byte_bit(row.codes());
        let duplicate = if presence[word] & bit != 0 {
            rows.iter().position(|x| x.suffix == row.suffix)
        } else {
            None
        };
        if let Some(i) = duplicate {
            let previous = &mut rows[i];
            match row.score.total_cmp(&previous.score) {
                std::cmp::Ordering::Less => return,
                std::cmp::Ordering::Equal => {
                    // One spelling occurs only once, so changing its labels
                    // at exactly the same score cannot change its position.
                    let old = previous.resolve(model, String::new());
                    let new = row.resolve(model, String::new());
                    if row.score == previous.score {
                        row.tie = new.joint_tie(&old);
                        previous.tie = row.tie;
                    }
                    if order(&new, &old).is_lt() {
                        *previous = row;
                    }
                    return;
                }
                std::cmp::Ordering::Greater => {}
            }
        }
        // A strictly stronger replacement can only move to an earlier
        // position. Shift its predecessors once, leaving the rest untouched.
        let end = duplicate.unwrap_or(rows.len());
        let at = rows[..end].partition_point(|other| {
            row.score
                .total_cmp(&other.score)
                .then_with(|| other.suffix.cmp(&row.suffix))
                .is_lt()
        });
        if at == cap {
            return;
        }
        presence[word] |= bit;
        if duplicate.is_none() && rows.len() < cap {
            rows.insert(at, row);
        } else {
            let last = end.min(cap - 1);
            rows.copy_within(at..last, at + 1);
            rows[at] = row;
        }
    }

    // A diagnostic lattice retains each distinct reading. Only the preview
    // collapses spellings, and its maximum is idempotent under duplicates.
    fn admit(&mut self, score: f32, emit: impl FnOnce(Option<Hypothesis>) -> Hypothesis) {
        self.admit_with(score, |_| {}, emit);
    }

    fn admit_with(
        &mut self,
        score: f32,
        resolve: impl Fn(&mut Hypothesis),
        emit: impl FnOnce(Option<Hypothesis>) -> Hypothesis,
    ) {
        if let Some(k) = self.limit {
            if self.choices.len() == k && self.choices[k - 1].score > score {
                return;
            }
            if score <= 0. {
                return;
            }
            let mut h = emit(self.spare.take());
            let (word, bit) = Self::surface_bit(&h.surface);
            let choices = &mut self.choices;
            let presence = self.surface_presence.get_or_insert_with(|| {
                let mut bits = [0; 4];
                for h in choices.iter() {
                    let (word, bit) = Self::surface_bit(&h.surface);
                    bits[word] |= bit;
                }
                bits
            });
            let duplicate = if presence[word] & bit != 0 {
                choices.iter().position(|x| x.surface == h.surface)
            } else {
                None
            };
            if let Some(i) = duplicate {
                let entry = &mut choices[i];
                // Equal scores need both labels. total_cmp also compares
                // identical NaN payloads as equal. Positive scores exclude ±0.
                if h.score.to_bits() == entry.score.to_bits() {
                    resolve(entry);
                    resolve(&mut h);
                }
                if h.score == entry.score {
                    let tie = entry.joint_tie(&h);
                    h.set_tie(tie);
                    entry.set_tie(tie);
                }
                if !order(&h, entry).is_lt() {
                    self.spare = Some(h);
                    return;
                }
                self.spare = Some(choices.remove(i));
            }
            // After handling the sole duplicate no two remaining surfaces
            // coincide, so order() cannot reach the lemma/role comparison.
            let at = choices.partition_point(|x| order(x, &h).is_lt());
            if choices.len() == k {
                if at == k {
                    self.spare = Some(h);
                    return;
                }
                self.spare = choices.pop();
            }
            // Reordering and removing choices can leave old bits set.
            // Only a missing bit can rule out a duplicate.
            presence[word] |= bit;
            choices.insert(at, h);
        } else {
            self.surface_presence = None;
            let mut h = emit(None);
            resolve(&mut h);
            let key = (h.surface.clone(), h.lemma.clone(), h.role.clone());
            let next = self.choices.len();
            let at = *self.seen.entry(key).or_insert(next);
            if at == next {
                self.choices.push(h);
            } else if order(&h, &self.choices[at]).is_lt() {
                self.choices[at] = h;
            }
        }
    }
}

type WeightedRun<'a> = (f32, RunView<'a>, f32, f32);

const RUN_HEAP_MIN: usize = 65;
const RUN_HEAP_LIMIT: usize = 2048;

fn run_heap_key(bound: f32, id: u32) -> u64 {
    let bits = bound.to_bits();
    // Increasing unsigned order is f32::total_cmp order, including signed zeros.
    let ordered = if bits & 0x8000_0000 == 0 {
        bits ^ 0x8000_0000
    } else {
        !bits
    };
    (u64::from(ordered) << 32) | u64::from(id)
}

fn run_heap_bound(key: u64) -> f32 {
    let ordered = (key >> 32) as u32;
    let bits = if ordered & 0x8000_0000 != 0 {
        ordered ^ 0x8000_0000
    } else {
        !ordered
    };
    f32::from_bits(bits)
}

fn run_bound(prior: f32, grammar: f32, upper: f32) -> f32 {
    // A NaN bound cannot rule out a run and must sort first.
    (prior * grammar * upper).min(f32::INFINITY)
}

fn sift_run_heap(heap: &mut [u64], mut at: usize) {
    let key = heap[at];
    loop {
        let left = at * 2 + 1;
        if left >= heap.len() {
            break;
        }
        let right = left + 1;
        let child = if right < heap.len() && heap[left] < heap[right] {
            right
        } else {
            left
        };
        if key >= heap[child] {
            break;
        }
        heap[at] = heap[child];
        at = child;
    }
    heap[at] = key;
}

fn visit_run(
    (_, run, grammar, upper): &WeightedRun<'_>,
    window: &Range<usize>,
    pool: &mut Pool,
    visit: &mut impl FnMut(&mut Pool, usize, usize, Option<f32>, f32, f32) -> bool,
) {
    run.scan(window, |i, prior| {
        visit(pool, i, run.role, prior, *grammar, *upper)
    });
}

fn scan_heap_prefix(
    mut heap: &mut [u64],
    pool: &mut Pool,
    cap: usize,
    mut visit: impl FnMut(&mut Pool, u32),
) -> Option<usize> {
    for i in (0..heap.len() / 2).rev() {
        sift_run_heap(heap, i);
    }

    let mut visited = 0;
    while let Some(&head) = heap.first() {
        if pool.excludes(cap, run_heap_bound(head)) {
            return None;
        }
        let priority = head >> 32;
        // An equal maximum anywhere below the root has an equal child on its path.
        if heap.get(1).is_some_and(|&child| child >> 32 == priority)
            || heap.get(2).is_some_and(|&child| child >> 32 == priority)
        {
            return Some(visited);
        }
        visit(pool, head as u32);
        visited += 1;

        let (last, rest) = heap.split_last_mut().expect("nonempty run heap");
        if rest.is_empty() {
            break;
        }
        rest[0] = *last;
        heap = rest;
        sift_run_heap(heap, 0);
    }
    None
}

/// None means the scan is complete. A reachable tie returns the number of
/// unique maxima already visited so the caller can resume the legacy sort.
#[inline(never)]
fn scan_header_heap(
    index: &Index,
    window: &Range<usize>,
    pool: &mut Pool,
    cap: usize,
    initial_floor: Option<f32>,
    weights: &impl Fn(usize) -> (f32, f32),
    visit: &mut impl FnMut(&mut Pool, usize, usize, Option<f32>, f32, f32) -> bool,
) -> Option<usize> {
    let mut keys = [0; RUN_HEAP_LIMIT];
    let mut count = 0;
    for (id, role, prior) in index.run_headers(window) {
        let (grammar, upper) = weights(role);
        let bound = run_bound(prior, grammar, upper);
        if !initial_floor.is_some_and(|floor| bound < floor) {
            keys[count] = run_heap_key(bound, id);
            count += 1;
        }
    }
    scan_heap_prefix(&mut keys[..count], pool, cap, |pool, id| {
        let run = index.run_at(id);
        let (grammar, upper) = weights(run.role);
        run.scan(window, |i, prior| {
            visit(pool, i, run.role, prior, grammar, upper)
        });
    })
}

#[inline(never)]
fn scan_weighted_heap(
    runs: &[WeightedRun<'_>],
    window: &Range<usize>,
    pool: &mut Pool,
    cap: usize,
    visit: &mut impl FnMut(&mut Pool, usize, usize, Option<f32>, f32, f32) -> bool,
) -> Option<usize> {
    let mut keys = [0; RUN_HEAP_LIMIT];
    let heap = &mut keys[..runs.len()];
    for (i, key) in heap.iter_mut().enumerate() {
        *key = run_heap_key(runs[i].0, i as u32);
    }
    scan_heap_prefix(heap, pool, cap, |pool, id| {
        visit_run(&runs[id as usize], window, pool, visit);
    })
}

fn scan_indexed(
    index: &Index,
    window: Range<usize>,
    pool: &mut Pool,
    cap: usize,
    weights: impl Fn(usize) -> (f32, f32),
    mut visit: impl FnMut(&mut Pool, usize, usize, Option<f32>, f32, f32) -> bool,
) {
    let initial_floor = pool.floor(cap);
    let compact = index
        .run_count(&window)
        .is_some_and(|count| (RUN_HEAP_MIN..=RUN_HEAP_LIMIT).contains(&count));
    let mut skip = 0;
    if compact {
        let Some(visited) = scan_header_heap(
            index,
            &window,
            pool,
            cap,
            initial_floor,
            &weights,
            &mut visit,
        ) else {
            return;
        };
        skip = visited;
    }

    // Reconstruct the original input to the unstable sort using the floor
    // from before visiting any runs. The current floor may have risen.
    let mut runs = index
        .runs(&window)
        .filter_map(|run| {
            let (grammar, upper) = weights(run.role);
            let bound = run_bound(run.head_prior, grammar, upper);
            (!initial_floor.is_some_and(|floor| bound < floor))
                .then_some((bound, run, grammar, upper))
        })
        .collect::<Vec<_>>();
    if !compact && (RUN_HEAP_MIN..=RUN_HEAP_LIMIT).contains(&runs.len()) {
        let Some(visited) = scan_weighted_heap(&runs, &window, pool, cap, &mut visit) else {
            return;
        };
        skip = visited;
    }

    // The heap has not permuted the runs. Preserve the old unstable tie order
    // by sorting the entire original list, then skip the visited unique prefix.
    runs.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for run in runs.into_iter().skip(skip) {
        if pool.excludes(cap, run.0) {
            break;
        }
        visit_run(&run, &window, pool, &mut visit);
    }
}

fn lexical(
    r: &Relations<'_>,
    p: Option<&Productivity>,
    lemma: Option<usize>,
    role: usize,
    seen: u32,
) -> f32 {
    if let Some(model) = p {
        model.score(role, lemma.map_or(0, |l| r.part_mass(l, role)), seen)
    } else {
        r.prior(lemma, role, seen)
    }
}

struct Rank<'a> {
    productive: Option<&'a Productivity>,
    source: &'a Relations<'a>,
    context: &'a Context,
    mode: Mode,
    lifts: Vec<f32>,
}

impl Rank<'_> {
    fn new<'a>(
        source: &'a Relations<'a>,
        context: &'a Context,
        mode: Mode,
        productive: Option<&'a Productivity>,
    ) -> Rank<'a> {
        Rank {
            productive,
            context,
            source,
            mode,
            lifts: if mode.learned() {
                Vec::new()
            } else {
                vec![0.; source.tags.len() * source.cluster_count()]
            },
        }
    }

    fn score(&mut self, lemma: Option<usize>, role: usize, observed: u32) -> f32 {
        let r = self.source;
        if self.mode.learned() {
            let weighted =
                lexical(r, self.productive, lemma, role, observed) * self.context.grammar[role];
            return self.finish_learned(lemma, role, weighted);
        }
        let group = lemma.map_or(0, |l| r.lemmas.cluster(l));
        let lift = &mut self.lifts[role * r.cluster_count() + group];
        if *lift == 0. {
            *lift = r.lift(self.context, self.mode, role, group);
        }
        lexical(r, self.productive, lemma, role, observed) * self.context.grammar[role] * *lift
    }

    fn finish_learned(&self, lemma: Option<usize>, role: usize, weighted: f32) -> f32 {
        let group = lemma.map_or(0, |l| self.source.lemmas.cluster(l));
        weighted * self.source.lift(self.context, self.mode, role, group)
    }
}

impl<'a> Predictor<'a> {
    pub fn new(m: Option<&'a Morphology<'a>>, r: Option<&'a Relations<'a>>) -> Result<Self> {
        let mut role = Vec::new();
        let mut roots = RootIndex::default();
        if let (Some(m), Some(r)) = (m, r) {
            role = m
                .tags
                .iter()
                .map(|t| r.tags.iter().position(|x| x == t))
                .collect();
            if role.iter().all(Option::is_none) {
                return Err("no common slots");
            }
            roots = RootIndex::new(m, r);
        }
        if m.is_none() && r.is_none() {
            return Err("missing crystals");
        }
        Ok(Self {
            m,
            r,
            role,
            roots,
            productive: None,
            index: None,
            seen_index: None,
            cond: None,
        })
    }

    /// Build a derived search index only from the two validated snapshots.
    /// The optional estimator is fitted entirely from the training inventory.
    pub fn prepare(mut self, transfer: bool, indexed: bool) -> Result<Self> {
        if self.productive.is_some() || self.index.is_some() {
            return Err("already prepared");
        }
        if transfer || indexed {
            let m = self.m.ok_or("missing form inventory")?;
            let r = self.r.ok_or("missing relation inventory")?;
            if transfer {
                self.productive = Some(Productivity::fit(m, r, &self.role, &self.roots));
            }
            if indexed {
                self.seen_index = Some(ObservedIndex::new(r, self.productive.as_ref()));
                let by_generated = Index::new(m.count(), |i| {
                    let v = m.at(i);
                    let t = self.role[v.slot]?;
                    Some((
                        t,
                        lexical(r, self.productive.as_ref(), self.roots.known(v.root), t, 0),
                    ))
                });
                self.index = Some((by_generated, m.prefix_directory()));
            }
        }
        Ok(self)
    }

    pub fn margin(&mut self, m: &str) -> Result<()> {
        self.cond.as_mut().ok_or("missing score")?.set_margin(m)
    }
    pub fn with_adjust(&mut self, data: &[u8]) -> Result<()> {
        let m = self.m.ok_or("no form")?;
        let r = self.r.ok_or("no relation")?;
        if self.cond.is_some() {
            return Err("already configured");
        }
        self.cond = Some(Cond::open(data, m, r, &self.roots)?);
        Ok(())
    }
    #[cfg(test)]
    pub fn index_bytes(&self) -> usize {
        let generated = self.index.as_ref().map_or(0, |(index, directory)| {
            index.heap_bytes() + directory.heap_bytes()
        });
        let observed = self.seen_index.as_ref().map_or(0, |seen| {
            std::mem::size_of_val(&*seen.locations)
                + std::mem::size_of_val(&*seen.prefixes)
                + std::mem::size_of_val(&*seen.priors)
                + seen.index.heap_bytes()
        });
        generated + observed
    }

    fn unknown_cue(&self, word: &str) -> Vec<usize> {
        let mut labels = Vec::new();
        if let Some(m) = self.m {
            if self.role.is_empty() {
                return labels;
            }
            for i in m.exact_range(word) {
                let v = m.at(i);
                if let Some(t) = self.role[v.slot] {
                    if !labels.contains(&t) {
                        labels.push(t);
                    }
                }
            }
        }
        labels
    }

    fn validate_request(&self, mode: Mode, prefix: &str) -> Result<bool> {
        if let Some(relations) = self.r.filter(|_| mode != Mode::Forms) {
            relations.validate_mode(mode)?;
        }
        if prefix.is_empty() || prefix.len() >= 2 * MAX_LETTERS || !prefix.chars().all(cyrillic) {
            return Ok(false);
        }
        if !mode.observed_only() && self.m.is_none() || mode != Mode::Forms && self.r.is_none() {
            return Err("required package not supplied");
        }
        Ok(true)
    }

    fn productive_for(&self, mode: Mode) -> Option<&Productivity> {
        if mode.observed_only() {
            None
        } else {
            self.productive.as_ref()
        }
    }

    #[cfg(test)]
    pub fn suggest(
        &self,
        mode: Mode,
        context: &str,
        prefix: &str,
        history: &PersonalHistory,
        full: bool,
    ) -> Result<Readout> {
        self.suggest_fresh(
            mode,
            context,
            prefix,
            history,
            Search::unrestricted(full),
            |_, _| {},
        )
    }

    // A repeat may choose another suffix limit, never another query.
    // The rank, candidate pool and spelling vote are fresh for each call.
    pub(super) fn with_field_previews<T>(
        &self,
        context: &str,
        prefix: &str,
        projection: Option<&CentreProjection>,
        read: impl FnOnce(&dyn Fn(usize) -> Readout) -> T,
    ) -> Result<T> {
        let mode = Mode::Field;
        if !self.validate_request(mode, prefix)? {
            return Ok(read(&|_| Readout::default()));
        }
        let history = super::PersonalHistory::default();
        self.with_context(mode, context, prefix, projection, |ctx, signal| {
            let rank = || {
                self.r
                    .zip(ctx.as_ref())
                    .map(|(r, ctx)| Rank::new(r, ctx, mode, self.productive_for(mode)))
            };
            read(&|max_suffix_chars| {
                self.search(
                    mode,
                    prefix,
                    &history,
                    Search {
                        full: false,
                        max_suffix_chars,
                    },
                    rank(),
                    signal.as_ref(),
                )
            })
        })
    }

    #[cfg(test)]
    pub(super) fn field_preview(
        &self,
        context: &str,
        prefix: &str,
        max_suffix_chars: usize,
    ) -> Result<Readout> {
        self.with_field_previews(context, prefix, None, |page| page(max_suffix_chars))
    }

    #[cfg(test)]
    pub fn suggest_and_prepare<'p>(
        &'p self,
        mode: Mode,
        context: &str,
        prefix: &str,
        history: &PersonalHistory,
    ) -> Result<(Readout, Option<PreparedContext<'p, 'a>>)> {
        let mut prepared = None;
        let reply = self.suggest_fresh(
            mode,
            context,
            prefix,
            history,
            Search::unrestricted(false),
            |ctx, signal| {
                prepared = ctx.take().map(|context| PreparedContext {
                    model: self,
                    mode,
                    context,
                    correction: signal.take(),
                });
            },
        )?;
        Ok((reply, prepared))
    }

    #[cfg(test)]
    fn suggest_fresh<'p>(
        &'p self,
        mode: Mode,
        context: &str,
        prefix: &str,
        history: &PersonalHistory,
        search: Search,
        retain: impl FnOnce(&mut Option<Context>, &mut Option<Signal<'p>>),
    ) -> Result<Readout> {
        if !self.validate_request(mode, prefix)? {
            return Ok(Readout::default());
        }
        self.with_context(mode, context, prefix, None, |ctx, signal| {
            let rank = self
                .r
                .zip(ctx.as_ref())
                .map(|(r, ctx)| Rank::new(r, ctx, mode, self.productive_for(mode)));
            let reply = self.search(mode, prefix, history, search, rank, signal.as_ref());
            retain(ctx, signal);
            reply
        })
    }

    fn with_context<'p, T>(
        &'p self,
        mode: Mode,
        context: &str,
        prefix: &str,
        projection: Option<&CentreProjection>,
        apply: impl FnOnce(&mut Option<Context>, &mut Option<Signal<'p>>) -> T,
    ) -> Result<T> {
        let cond = self
            .cond
            .as_ref()
            .filter(|_| mode == Mode::Field && self.productive.is_some());
        let prior = self.productive_for(mode);
        let source = self.r.filter(|_| mode != Mode::Forms);
        let mut context = if let Some(r) = source {
            #[cfg(test)]
            TD60_CONTEXTS.with(|x| x.set(x.get() + 1));
            Some(r.context_using(
                context,
                mode,
                prior.map(|p| &p.conditional),
                cond.is_some(),
                projection,
                |s| {
                    if mode.observed_only() {
                        vec![]
                    } else {
                        self.unknown_cue(s)
                    }
                },
            )?)
        } else {
            None
        };
        let mut correction = cond
            .zip(context.as_ref())
            .map(|(cond, ctx)| cond.query(ctx.forms, prefix.len() / 2, &self.roots));
        Ok(apply(&mut context, &mut correction))
    }

    fn search(
        &self,
        mode: Mode,
        prefix: &str,
        history: &PersonalHistory,
        search: Search,
        mut rank: Option<Rank<'_>>,
        correction: Option<&Signal<'_>>,
    ) -> Readout {
        let full = search.full;
        #[cfg(test)]
        TD60_SEARCHES.with(|x| x.set(x.get() + 1));
        let mut pool = Pool {
            max_word_chars: search.word_limit(prefix),
            limit: (!full).then_some(correction.map_or(VISIBLE, Signal::retained_depth)),
            ..Pool::default()
        };
        if let Some(model) = &mut rank {
            self.observed(prefix, model, &mut pool);
            if !history.0.is_empty() && correction.is_none() {
                if !full {
                    self.resolve_choices(&mut pool, prefix);
                }
                self.personalize(prefix, history, model, &mut pool, &Summary::default());
            }
        }
        if !mode.observed_only() {
            self.generated(prefix, rank.as_mut(), &mut pool);
        }
        if !full {
            self.resolve_choices(&mut pool, prefix);
        }
        if let Some(signal) = correction {
            let rank = rank.as_mut().expect("learned score");
            let has_history = !history.0.is_empty();
            // The profile is keyed by accepted spelling. An exchange may not
            // promote or demote a spelling later scaled by that same profile.
            let affected = |word: &str| has_history && history.0.contains_key(word);
            let summary = if full {
                let selected = leading_spellings(&pool.choices, signal.retained_depth());
                let summary = signal
                    .compete(rank.source, rank.context, &selected, affected)
                    .summary(&selected);
                for h in &mut pool.choices {
                    h.score = summary.apply(&h.surface, h.score);
                }
                summary
            } else {
                let shifts = signal.compete(rank.source, rank.context, &pool.choices, affected);
                let summary = if has_history {
                    shifts.summary(&pool.choices)
                } else {
                    Summary::default()
                };
                shifts.apply_preview(&mut pool.choices);
                pool.choices.sort_unstable_by(order);
                pool.choices.truncate(VISIBLE);
                pool.limit = Some(VISIBLE);
                summary
            };
            if has_history {
                self.personalize(prefix, history, rank, &mut pool, &summary)
            }
        }
        if full {
            pool.choices.sort_unstable_by(order);
            let mut best = HashMap::<String, (usize, ReadingTie)>::new();
            for (i, x) in pool.choices.iter().enumerate() {
                let (index, tie) = best
                    .entry(x.surface.clone())
                    .or_insert((i, ReadingTie::None));
                let first = &pool.choices[*index];
                if x.score == first.score {
                    *tie = (*tie).max(first.joint_tie(x));
                }
            }
            for x in &mut pool.choices {
                x.set_tie(best[&x.surface].1);
            }
        }
        drop(pool.spare);
        Readout {
            choices: pool.choices,
            #[cfg(test)]
            examined: pool.examined,
        }
    }

    fn resolve_choice(&self, h: &mut Hypothesis) {
        if !h.role.is_empty() {
            return;
        }
        let r = self.r.expect("deferred label from a bound reading");
        let (lemma, role, root) = h.meta;
        if let Some(root) = root {
            // A generated form retains its morphology binding even when
            // its lemma shares a spelling with a relation record.
            self.m
                .expect("generated reading")
                .lemma(root)
                .write_surface(&mut h.lemma);
        } else {
            r.lemmas
                .key(lemma.expect("observed lemma"))
                .clone_into(&mut h.lemma);
        }
        r.tags[role].clone_into(&mut h.role);
    }

    fn resolve_choices(&self, pool: &mut Pool, prefix: &str) {
        if let Some(rows) = pool.preview.take() {
            debug_assert!(pool.choices.is_empty());
            pool.choices = rows
                .into_iter()
                .map(|row| row.finish(self, prefix))
                .collect();
            // The next offer may come from history and hash the full surface.
            pool.surface_presence = None;
            return;
        }
        for choice in &mut pool.choices {
            self.resolve_choice(choice);
        }
    }

    fn observed(&self, prefix: &str, rank: &mut Rank<'_>, pool: &mut Pool) {
        pool.preview = pool.limit.map(Vec::with_capacity);
        let r = rank.source;
        let prefix = prefix.as_bytes();
        let mut begin = None;
        let mut priors = None;
        if let (Some(seen), Some(cap)) = (&self.seen_index, pool.limit) {
            if rank.mode.learned() && !rank.mode.observed_only() {
                let (first, start, scope) = seen.scope(r, prefix);
                begin = Some(first);
                if let Some(scope) = scope {
                    scan_indexed(
                        &seen.index,
                        scope,
                        pool,
                        cap,
                        |t| (rank.context.grammar[t], rank.context.upper(t)),
                        |pool, i, t, head_prior, grammar, upper| {
                            let key = seen.locations[i] as usize;
                            let w = r.forms.at(key >> 9);
                            let (l, _, count) =
                                r.readings(w).nth(key & 511).expect("bound reading");
                            let prior = head_prior
                                .or_else(|| seen.priors.get(i).copied())
                                .unwrap_or_else(|| lexical(r, rank.productive, Some(l), t, count));
                            let weighted = prior * grammar;
                            pool.examined += 1;
                            if pool.excludes(cap, weighted * upper) {
                                return true;
                            }
                            if w.spelling().len() <= pool.max_word_chars * 2 {
                                let score = rank.finish_learned(Some(l), t, weighted);
                                pool.ranked_offer(
                                    score,
                                    self,
                                    || {
                                        PreviewRow::observed(
                                            &w.spelling()[prefix.len()..],
                                            key >> 9,
                                            l,
                                            t,
                                            score,
                                        )
                                    },
                                    |spare| {
                                        Hypothesis::pending(
                                            spare,
                                            Spelling::Borrowed(w.text()),
                                            score,
                                        )
                                        .binding(Some(l), t, None)
                                        .observed_at(key >> 9)
                                    },
                                );
                            }
                            false
                        },
                    );
                    return;
                }
                priors = seen.priors.get(start..).filter(|row| !row.is_empty());
            }
        }
        let begin = begin.unwrap_or_else(|| r.forms.partition_point(|word| word <= prefix));
        for (off, w) in r.forms.iter_from(begin).enumerate() {
            let spelling = w.spelling();
            if !spelling.starts_with(prefix) {
                break;
            }
            if spelling.len() > pool.max_word_chars * 2 {
                if let Some(row) = &mut priors {
                    *row = &row[r.readings(w).count()..]
                }
                continue;
            }
            for (l, t, n) in r.readings(w) {
                pool.examined += 1;
                let score = if let Some(row) = &mut priors {
                    let (&prior, rest) = row.split_first().expect("aligned observed prior");
                    *row = rest;
                    rank.finish_learned(Some(l), t, prior * rank.context.grammar[t])
                } else {
                    rank.score(Some(l), t, n)
                };
                pool.ranked_offer(
                    score,
                    self,
                    || PreviewRow::observed(&spelling[prefix.len()..], begin + off, l, t, score),
                    |spare| {
                        Hypothesis::pending(spare, Spelling::Borrowed(w.text()), score)
                            .binding(Some(l), t, None)
                            .observed_at(begin + off)
                    },
                );
            }
        }
    }

    fn generated(&self, prefix: &str, mut rank: Option<&mut Rank<'_>>, pool: &mut Pool) {
        let m = self.m.unwrap();
        let len = prefix.len() / 2;
        let indexed = self
            .index
            .as_ref()
            .filter(|_| pool.limit.is_some() && rank.as_ref().is_some_and(|r| r.mode.learned()));
        let window = indexed.map_or_else(
            || m.range(prefix),
            |(_, directory)| m.indexed_range(prefix, directory),
        );
        if let (Some((index, _)), Some(rank), Some(cap)) = (indexed, rank.as_mut(), pool.limit) {
            if index.applies(&window) {
                scan_indexed(
                    index,
                    window,
                    pool,
                    cap,
                    |t| (rank.context.grammar[t], rank.context.upper(t)),
                    |pool, i, t, head_prior, grammar, upper| {
                        let v = m.at(i);
                        let l = self.roots.known(v.root);
                        let prior = head_prior
                            .unwrap_or_else(|| lexical(rank.source, rank.productive, l, t, 0));
                        let weighted = prior * grammar;
                        pool.examined += 1;
                        if pool.excludes(cap, weighted * upper) {
                            return true;
                        }
                        if v.len() > len && v.len() <= pool.max_word_chars {
                            let score = rank.finish_learned(l, t, weighted);
                            pool.ranked_offer(
                                score,
                                self,
                                || PreviewRow::generated(v, prefix.len(), l, t, score),
                                |spare| {
                                    Hypothesis::pending(spare, Spelling::Projected(v), score)
                                        .binding(l, t, Some(v.root))
                                },
                            );
                        }
                        false
                    },
                );
                return;
            }
        }
        for i in window {
            let v = m.at(i);
            if v.len() <= len || v.len() > pool.max_word_chars {
                continue;
            }
            pool.examined += 1;
            let score = if let Some(r) = &mut rank {
                self.role[v.slot].map_or(0.0, |t| r.score(self.roots.known(v.root), t, 0))
            } else {
                // A form-only control has no sentence model. The inherited
                // order of the foundation lexicon supplies its lexical prior.
                1.0 / (v.root + 1) as f32
            };
            pool.ranked_offer(
                score,
                self,
                || {
                    PreviewRow::generated(
                        v,
                        prefix.len(),
                        self.roots.known(v.root),
                        self.role[v.slot].expect("positive score has a relation role"),
                        score,
                    )
                },
                |spare| {
                    let role = self.role.get(v.slot).copied().flatten();
                    let surface = Spelling::Projected(v);
                    // Unmapped roles, including the form-only control, have
                    // no relation label to recover from the public binding.
                    let h = if role.is_some() {
                        Hypothesis::pending(spare, surface, score)
                    } else {
                        Hypothesis::with_buffers(
                            spare,
                            surface,
                            Spelling::Projected(m.lemma(v.root)),
                            m.tags[v.slot],
                            score,
                        )
                    };
                    h.binding(self.roots.known(v.root), role.unwrap_or(0), Some(v.root))
                },
            );
        }
    }

    /// Revisit only accepted pairs sharing the prefix. Each pair gets the
    /// same lexical likelihood ratio across its readings, once. A word the
    /// user typed cannot manufacture a new grammar license.
    fn personalize(
        &self,
        prefix: &str,
        profile: &PersonalHistory,
        rank: &mut Rank<'_>,
        pool: &mut Pool,
        summary: &Summary,
    ) {
        let r = rank.source;
        for (form, roots) in profile.0.range::<str, _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        )) {
            if !form.starts_with(prefix) {
                break;
            }
            if form.len() <= prefix.len() || form.len() > pool.max_word_chars * 2 {
                continue;
            }
            let word = r.form(form);
            for (lemma, uses) in roots {
                let key = r.root(lemma);
                let base = word
                    .into_iter()
                    .flat_map(|w| r.readings(w))
                    .filter(|&(l, _, _)| Some(l) == key)
                    .map(|(_, _, n)| u64::from(n))
                    .sum::<u64>();
                let factor = 1.0 + *uses as f32 / base.max(1) as f32;
                let standalone = rank.mode.observed_only();
                let mut offer = |t: usize, n| {
                    let score = summary.apply(form, rank.score(key, t, n)) * factor;
                    pool.examined += 1;
                    pool.admit(score, |spare| {
                        Hypothesis::with_buffers(
                            spare,
                            Spelling::Borrowed(form),
                            Spelling::Borrowed(lemma),
                            r.tags[t],
                            score,
                        )
                    });
                };
                if let Some(w) = word {
                    for (l, t, n) in r.readings(w) {
                        if Some(l) == key {
                            offer(t, n);
                        }
                    }
                }
                if standalone {
                    continue;
                }
                let m = self.m.unwrap();
                for i in m.exact_range(form) {
                    let v = m.at(i);
                    if let Some(t) = self.role[v.slot] {
                        if m.lemma(v.root).surface() == *lemma {
                            offer(t, 0);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed_fixture(extra: usize) -> Vec<u8> {
        use super::super::tests::seal;

        let mut words = [
            "а", "ая", "аё", "б", "бе", "беа", "бег", "беж", "я", "ё", "ёа", "ёё",
        ]
        .map(str::to_owned)
        .to_vec();
        // A 17-letter tail competes only when the caller can show it.
        words.push(format!("бе{}", "а".repeat(17)));
        let alphabet: Vec<_> = ('а'..='я').chain(['ё']).collect();
        words.extend((0..extra).map(|i| format!("бег{}{}", alphabet[i / 33], alphabet[i % 33])));
        words.sort_unstable();
        let support = |i: usize| (1 + i % 7) as u32;

        let mut b = b"LAYRELA6".to_vec();
        let text = |b: &mut Vec<u8>, word: &str| {
            b.push(word.len().try_into().unwrap());
            b.extend_from_slice(word.as_bytes());
        };
        text(&mut b, "ru-slot-v1");
        b.extend(2u32.to_le_bytes());
        for tag in ["V.Inf", "V.Pres.Plur.1"] {
            text(&mut b, tag);
        }
        b.extend(1u32.to_le_bytes());
        text(&mut b, "бегать");
        b.push(1);
        b.extend(2u16.to_le_bytes());
        let present = 7u32;
        for (role, n) in [(0u16, (0..words.len()).map(support).sum()), (1, present)] {
            b.extend(role.to_le_bytes());
            b.extend(n.to_le_bytes());
        }
        b.extend((words.len() as u32).to_le_bytes());
        for (i, word) in words.iter().enumerate() {
            text(&mut b, word);
            let extra = (word == "бе").then_some((1u8, present));
            b.extend((1u16 + extra.is_some() as u16).to_le_bytes());
            for (role, n) in std::iter::once((0u8, support(i))).chain(extra) {
                b.extend(0u16.to_le_bytes());
                b.push(role);
                b.extend(&n.to_le_bytes()[..3]);
            }
        }
        const WIDTH: usize = 24;
        const HIDDEN: usize = 64;
        b.extend([1, 0, WIDTH as u8, HIDDEN as u8]);
        b.extend(1u32.to_le_bytes());
        let weights =
            (2 + 2 + 1) * WIDTH + 3 * WIDTH * HIDDEN + HIDDEN + 2 * (HIDDEN + 1) + 2 * HIDDEN;
        b.resize(b.len() + words.len() * 2 + weights * 4, 0);
        seal(&mut b);
        b
    }

    fn same_preview_row(a: &Hypothesis, b: &Hypothesis) {
        assert_eq!(
            (&a.surface, &a.lemma, &a.role),
            (&b.surface, &b.lemma, &b.role)
        );
        assert_eq!(a.score.to_bits(), b.score.to_bits());
        assert_eq!(a.role_tie, b.role_tie);
        assert_eq!(
            (a.lemma_tie, a.meta, a.seen_at),
            (b.lemma_tie, b.meta, b.seen_at)
        );
    }

    #[test]
    fn td579_budget_is_applied_before_a_long_suffix_can_fill_the_preview() {
        let forms = super::super::tests::forms();
        let relations = observed_fixture(535);
        let m = Morphology::open(&forms).unwrap();
        let r = Relations::open(&relations).unwrap();
        for indexed in [false, true] {
            let model = Predictor::new(Some(&m), Some(&r))
                .unwrap()
                .prepare(false, indexed)
                .unwrap();
            let all = model
                .suggest(Mode::Field, "", "бе", &PersonalHistory::default(), true)
                .unwrap();
            let expected = leading_spellings(
                &all.choices
                    .iter()
                    .filter(|h| h.surface.len() == "бе".len() + 2)
                    .cloned()
                    .collect::<Vec<_>>(),
                VISIBLE,
            );
            assert!(expected.len() >= 3);
            let short = model.field_preview("", "бе", 1).unwrap();
            assert_eq!(short.choices.len(), expected.len());
            for (a, b) in short.choices.iter().zip(&expected) {
                same_preview_row(a, b);
            }
            let unlimited = model.field_preview("", "бе", usize::MAX).unwrap();
            assert_eq!(unlimited.choices.len(), VISIBLE);
            assert!(
                unlimited
                    .choices
                    .iter()
                    .filter(|h| h.surface.len() == "бе".len() + 2)
                    .count()
                    < expected.len()
            );
            assert!(model.field_preview("", "бе", 0).unwrap().choices.is_empty());
        }
    }

    #[test]
    fn td579_packed_suffix_order_matches_all_russian_letters_and_extensions() {
        let mut keys = ('а'..='я')
            .chain(['ё'])
            .flat_map(|ch| [ch.to_string(), format!("{ch}а"), format!("{ch}ё")])
            .collect::<Vec<_>>();
        keys.push("ё".repeat(MAX_LETTERS - 1));
        keys.push("ё".repeat(MAX_LETTERS - 2) + "я");
        keys.sort();
        for pair in keys.windows(2) {
            assert!(PreviewRow::pack(pair[0].as_bytes()) < PreviewRow::pack(pair[1].as_bytes()));
        }
    }

    #[test]
    fn bounded_suffixes_match_each_eager_offer_floor_and_history_transition() {
        let forms = super::super::tests::forms();
        let relations = observed_fixture(0);
        let m = Morphology::open(&forms).unwrap();
        let r = Relations::open(&relations).unwrap();
        let model = Predictor::new(Some(&m), Some(&r)).unwrap();
        let mut tails = vec![
            "ббббабббб".to_owned(),
            "ббббябббб".to_owned(),
            "а".to_owned(),
            "аё".to_owned(),
            "ё".repeat(16),
            "ббббббббабббббббб".to_owned(),
            "ббббббббябббббббб".to_owned(),
        ];
        let bucket =
            |s: &str| Pool::byte_bit(PreviewRow::observed(s.as_bytes(), 0, 0, 0, 1.).codes());
        assert_eq!(bucket(&tails[5]), bucket(&tails[6]));
        assert_eq!(
            Pool::byte_bit(tails[0].as_bytes()),
            Pool::byte_bit(tails[1].as_bytes())
        );
        tails.extend(('а'..='я').map(|c| format!("я{c}")));
        for cap in [1, 12, 13, 16, 17, 33] {
            let mut reference = Vec::new();
            let mut pool = Pool {
                limit: Some(cap),
                preview: Some(Vec::with_capacity(cap)),
                ..Pool::default()
            };
            for step in 0..400_usize {
                let index = if step < tails.len() {
                    step
                } else {
                    (step * 13) % tails.len()
                };
                let suffix = &tails[index];
                let score = if step < tails.len() {
                    1.
                } else {
                    match step % 31 {
                        0 => -0.,
                        1 => 0.,
                        2 => -1.,
                        3 => f32::from_bits(1),
                        4 => f32::from_bits(1.0_f32.to_bits() + 1),
                        _ => (step % 11 + 1) as f32,
                    }
                };
                let (root, role) = (step % 3, step % 2);
                let surface = format!("по{suffix}");
                let mut projection =
                    Projection::split_for_preview(["по", &suffix[..2], &suffix[2..]]);
                projection.root = root;
                let candidate =
                    if root == 2 {
                        Hypothesis::new(surface, "бегать".into(), r.tags[role], score)
                            .binding(Some(0), role, None)
                            .observed_at(499_999 - index)
                    } else {
                        Hypothesis::new(surface, m.lemma(root).surface(), r.tags[role], score)
                            .binding(model.roots.known(root), role, Some(root))
                    };
                r84_admit(&mut reference, cap, candidate);
                pool.examined += 1;
                pool.ranked_offer(
                    score,
                    &model,
                    || {
                        if root == 2 {
                            PreviewRow::observed(suffix.as_bytes(), 499_999 - index, 0, role, score)
                        } else {
                            PreviewRow::generated(
                                projection,
                                "по".len(),
                                model.roots.known(root),
                                role,
                                score,
                            )
                        }
                    },
                    |_| panic!("unexpected eager materialization"),
                );
                let rows = pool.preview.as_ref().unwrap();
                assert_eq!(pool.examined, step + 1);
                assert_eq!(rows.len(), reference.len());
                let floor = (reference.len() == cap).then(|| reference[cap - 1].score);
                assert_eq!(pool.floor(cap).map(f32::to_bits), floor.map(f32::to_bits));
                if let Some(floor) = floor {
                    assert!(!pool.excludes(cap, floor));
                    assert!(pool.excludes(cap, f32::from_bits(floor.to_bits() - 1)));
                }
                for (row, old) in rows.iter().zip(&reference) {
                    same_preview_row(&row.finish(&model, "по"), old);
                }
            }
            model.resolve_choices(&mut pool, "по");
            assert!(pool.preview.is_none() && pool.surface_presence.is_none());
            let k = cap.min(VISIBLE);
            pool.limit = Some(k);
            pool.choices.truncate(k);
            reference.truncate(k);
            let mut history = reference[k - 1].clone();
            history.score = 50.;
            history.lemma_tie = false;
            history.role_tie = false;
            r84_admit(&mut reference, k, history.clone());
            pool.admit(history.score, |_| history);
            assert_eq!(pool.choices.len(), reference.len());
            for (row, old) in pool.choices.iter().zip(&reference) {
                same_preview_row(row, old);
            }
        }
    }

    #[test]
    fn bounded_equal_spelling_keeps_conflict_until_a_strictly_stronger_offer() {
        let forms = super::super::tests::forms();
        let relations = observed_fixture(0);
        let m = Morphology::open(&forms).unwrap();
        let r = Relations::open(&relations).unwrap();
        let model = Predictor::new(Some(&m), Some(&r)).unwrap();
        let mut pool = Pool {
            limit: Some(1),
            preview: Some(Vec::with_capacity(1)),
            ..Pool::default()
        };
        let mut projected = Projection::split_for_preview(["п", "ро", "ба"]);
        projected.root = 1;
        for (generated, score, tied, generated_wins) in [
            (true, 2., false, true),
            (false, 2., true, false),
            (false, 2., true, false),
            (true, 1., true, false),
            (true, 3., false, true),
            (false, 3., true, false),
        ] {
            pool.ranked_offer(
                score,
                &model,
                || {
                    if generated {
                        PreviewRow::generated(projected, 2, None, 0, score)
                    } else {
                        PreviewRow::observed("роба".as_bytes(), 0, 0, 1, score)
                    }
                },
                |_| panic!("materialized a losing offer"),
            );
            let row = pool.preview.as_ref().unwrap()[0].finish(&model, "п");
            assert_eq!(row.surface, "проба");
            assert_eq!(row.lemma_tie, tied);
            assert_eq!(row.meta.2.is_some(), generated_wins);
            assert_eq!(row.seen_at.is_none(), generated_wins);
        }
        pool.ranked_offer(
            1.,
            &model,
            || panic!("built a suffix below the floor"),
            |_| panic!(),
        );
    }

    #[test]
    fn bounded_suffix_copies_across_all_three_parts_and_full_marker_range() {
        assert_eq!(std::mem::size_of::<PreviewRow>(), 48);
        let body = "ёяабвгдежзийклмнёопрстуфхцчшщъыь";
        for first in (0..=body.len()).step_by(2) {
            for second in (first..=body.len()).step_by(2) {
                let mut p = Projection::split_for_preview([
                    &body[..first],
                    &body[first..second],
                    &body[second..],
                ]);
                p.root = 499_999;
                for skip in (2..=body.len()).step_by(2) {
                    let row = PreviewRow::generated(p, skip, Some(399_999), 511, 1.);
                    let mut raw = String::new();
                    row.append_suffix(&mut raw);
                    assert_eq!(raw.as_bytes(), &body.as_bytes()[skip..]);
                    assert_eq!(row.source & !PreviewRow::ROOT, 499_999);
                    assert_eq!((row.lemma, row.role), (399_999, 511));
                    let plain =
                        PreviewRow::observed(&body.as_bytes()[skip..], 499_999, 399_999, 511, 1.);
                    assert_eq!(row.suffix, plain.suffix);
                    assert_ne!(row.source, plain.source);
                }
            }
        }
    }

    #[test]
    fn pending_labels_match_eager_offers_through_ties_and_recycling() {
        let forms = super::super::tests::forms();
        let relations = observed_fixture(0);
        let m = Morphology::open(&forms).unwrap();
        let r = Relations::open(&relations).unwrap();
        let model = Predictor::new(Some(&m), Some(&r)).unwrap();
        for limit in [None, Some(1), Some(3)] {
            let mut eager = Pool {
                limit,
                ..Pool::default()
            };
            let mut lazy = Pool {
                limit,
                ..Pool::default()
            };
            for (step, (text, root, role, score)) in [
                ("бег", None, 1, 2.0),
                ("бег", Some(0), 0, 2.0),
                ("бег", Some(1), 0, 2.0),
                ("бег", Some(1), 0, 3.0),
                ("бег", None, 1, 1.0),
                ("думаем", Some(1), 1, 4.0),
                ("бегаем", Some(0), 1, 5.0),
                ("бег", None, 0, 5.0),
                ("бег", Some(1), 1, 5.0),
                ("ёж", None, 0, 5.0),
                ("ё", None, 0, 0.0),
            ]
            .into_iter()
            .enumerate()
            {
                let bind = |h: Hypothesis| {
                    if let Some(id) = root {
                        h.binding(model.roots.known(id), role, Some(id))
                    } else {
                        h.binding(Some(0), role, None).observed_at(step)
                    }
                };
                let lemma = if root == Some(1) {
                    "думать"
                } else {
                    "бегать"
                };
                eager.admit(score, |spare| {
                    bind(Hypothesis::with_buffers(
                        spare,
                        Spelling::Borrowed(text),
                        Spelling::Borrowed(lemma),
                        r.tags[role],
                        score,
                    ))
                });
                lazy.admit_with(
                    score,
                    |h| model.resolve_choice(h),
                    |spare| bind(Hypothesis::pending(spare, Spelling::Borrowed(text), score)),
                );
                if step == 0 && limit.is_some() {
                    assert!(lazy.choices[0].role.is_empty() && lazy.choices[0].lemma.is_empty());
                }
                assert_eq!(eager.choices.len(), lazy.choices.len());
                for (a, mut b) in eager.choices.iter().zip(lazy.choices.iter().cloned()) {
                    if limit.is_none() {
                        assert!(!b.role.is_empty());
                    }
                    model.resolve_choice(&mut b);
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
    fn pending_labels_are_complete_before_personal_history_and_output() {
        let forms = super::super::tests::forms();
        let relations = observed_fixture(513);
        let m = Morphology::open(&forms).unwrap();
        let r = Relations::open(&relations).unwrap();
        let model = Predictor::new(Some(&m), Some(&r))
            .unwrap()
            .prepare(true, true)
            .unwrap();
        let empty = PersonalHistory::default();
        let history =
            PersonalHistory::from_counts([("бегать".into(), "бегааа".into(), 5)]).unwrap();
        for profile in [&empty, &history] {
            for (mode, prefix) in [
                (Mode::Field, "бе"),
                (Mode::FieldObserved, "бега"),
                (Mode::Field, "ду"),
            ] {
                let result = model.suggest(mode, "", prefix, profile, false).unwrap();
                assert!(!result.choices.is_empty());
                for h in &result.choices {
                    assert_eq!(
                        h.lemma,
                        if prefix == "ду" {
                            "думать"
                        } else {
                            "бегать"
                        }
                    );
                    assert!(r.tags.contains(&h.role.as_str()));
                }
            }
        }
    }

    #[test]
    fn observed_prefix_scope_matches_full_partitions() {
        for extra in [0, 508, 509, 511, 512, 513] {
            let bytes = observed_fixture(extra);
            let r = Relations::open(&bytes).unwrap();
            let seen = ObservedIndex::new(&r, None);
            assert_eq!(std::mem::size_of_val(&*seen.prefixes), 9_256);
            let read_at = |i| seen.locations.partition_point(|&key| (key >> 9) < i);
            let long = format!("бе{}", "а".repeat(16));
            for prefix in [
                "",
                "а",
                "аа",
                "ая",
                "аё",
                "б",
                "ба",
                "бг",
                "бе",
                "беа",
                "бег",
                "бега",
                "бегаа",
                "бегё",
                "беж",
                "бё",
                "ж",
                "я",
                "ё",
                "ёа",
                "ёё",
                "ёёа",
                "x",
                "беX",
                "а😀",
                long.as_str(),
            ] {
                let key = prefix.as_bytes();
                let first = r.forms.partition_point(|w| w <= key);
                let last = r.forms.partition_point(|w| w <= key || w.starts_with(key));
                let window = read_at(first as u32)..read_at(last as u32);
                if prefix == "бег" {
                    assert_eq!(window.len(), extra);
                }
                if prefix == "бе" {
                    assert_eq!(window.len(), extra + 4);
                }
                let indexed = seen.index.applies(&window).then_some(window);
                assert_eq!(
                    seen.scope(&r, key),
                    (first, read_at(first as u32), indexed),
                    "{prefix:?}, {extra}"
                );
            }
        }
    }

    #[test]
    fn prepared_observed_priors_match_direct_scores_and_diagnostic_counts() {
        use super::super::tests::forms;

        let forms_bytes = forms();
        let m = Morphology::open(&forms_bytes).unwrap();
        let empty = PersonalHistory::default();
        let history =
            PersonalHistory::from_counts([("бегать".into(), "бегааа".into(), 5)]).unwrap();
        for extra in [7, 508, 509, 512, 513] {
            let relation_bytes = observed_fixture(extra);
            let r = Relations::open(&relation_bytes).unwrap();
            for transfer in [false, true] {
                let mut p = Predictor::new(Some(&m), Some(&r))
                    .unwrap()
                    .prepare(transfer, true)
                    .unwrap();
                let priors = std::mem::take(&mut p.seen_index.as_mut().unwrap().priors);
                let locations = &p.seen_index.as_ref().unwrap().locations;
                assert_eq!(priors.len(), locations.len());
                for (i, (l, t, n)) in r.forms.iter_from(0).flat_map(|w| r.readings(w)).enumerate() {
                    assert_eq!(
                        priors[i].to_bits(),
                        lexical(&r, p.productive.as_ref(), Some(l), t, n).to_bits(),
                        "reading {i}, transfer {transfer}",
                    );
                }
                let mut priors = priors;
                for (mode, context, prefix, history, full) in [
                    (Mode::Field, "", "бе", &empty, false),
                    (Mode::Field, "бе", "бег", &history, false),
                    (Mode::Field, "бегать", "беа", &history, false),
                    (Mode::FieldSlots, "", "бега", &empty, false),
                    (Mode::FieldObserved, "", "бе", &empty, false),
                    (Mode::Field, "", "бе", &history, true),
                ] {
                    let before = p.suggest(mode, context, prefix, history, full).unwrap();
                    std::mem::swap(&mut p.seen_index.as_mut().unwrap().priors, &mut priors);
                    let after = p.suggest(mode, context, prefix, history, full).unwrap();
                    std::mem::swap(&mut p.seen_index.as_mut().unwrap().priors, &mut priors);
                    assert_eq!(before.examined, after.examined, "{prefix:?}, {extra}");
                    assert_eq!(before.choices.len(), after.choices.len());
                    for (left, right) in before.choices.iter().zip(&after.choices) {
                        assert_eq!(
                            (&left.surface, &left.lemma, &left.role),
                            (&right.surface, &right.lemma, &right.role)
                        );
                        assert_eq!(left.score.to_bits(), right.score.to_bits());
                        assert_eq!(
                            (left.lemma_tie, left.meta, left.seen_at),
                            (right.lemma_tie, right.meta, right.seen_at)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn preview_reuses_evicted_string_storage_and_resets_reading() {
        let mut pool = Pool {
            limit: Some(1),
            ..Pool::default()
        };
        pool.admit(1.0, |spare| {
            assert!(spare.is_none());
            Hypothesis::new(
                "длинная форма".into(),
                "длинная лемма".into(),
                "N.Long",
                1.0,
            )
            .binding(Some(42), 7, Some(11))
            .observed_at(19)
        });
        let buffers = |h: &Hypothesis| [h.surface.as_ptr(), h.lemma.as_ptr(), h.role.as_ptr()];
        let first = buffers(&pool.choices[0]);
        pool.admit(2.0, |spare| {
            assert!(spare.is_none());
            Hypothesis::new("пример".into(), "пример".into(), "N", 2.0)
        });
        assert_eq!(buffers(pool.spare.as_ref().unwrap()), first);
        pool.spare.as_mut().unwrap().lemma_tie = true;
        pool.admit(3.0, |spare| {
            Hypothesis::with_buffers(
                spare,
                Spelling::Borrowed("слово"),
                Spelling::Borrowed("слово"),
                "V",
                3.0,
            )
        });
        let best = &pool.choices[0];
        assert_eq!(buffers(best), first);
        assert_eq!(
            (
                best.surface.as_str(),
                best.lemma.as_str(),
                best.role.as_str(),
                best.score
            ),
            ("слово", "слово", "V", 3.0)
        );
        assert!(best.unique_reading());
        assert_eq!(best.seen_at, None);
        assert_eq!(best.meta, (None, 0, None));
        pool.admit(2.0, |_| panic!("a below-cutoff candidate was materialized"));
    }

    fn r84_admit(choices: &mut Vec<Hypothesis>, cap: usize, mut h: Hypothesis) {
        if (choices.len() == cap && choices[cap - 1].score > h.score) || h.score <= 0. {
            return;
        }
        if let Some(i) = choices.iter().position(|x| x.surface == h.surface) {
            let entry = &mut choices[i];
            if h.score == entry.score {
                let tied = entry.lemma_tie || h.lemma_tie || entry.lemma != h.lemma;
                let tied_role = !tied && (entry.role_tie || h.role_tie || entry.role != h.role);
                h.lemma_tie = tied;
                entry.lemma_tie = tied;
                h.role_tie = tied_role;
                entry.role_tie = tied_role;
            }
            if !order(&h, entry).is_lt() {
                return;
            }
            choices.remove(i);
        }
        let at = choices.partition_point(|x| order(x, &h).is_lt());
        choices.insert(at, h);
        choices.truncate(cap);
    }

    #[test]
    fn sentinel_tie_is_forgotten_by_a_recycled_history_entry() {
        let mut reference = Vec::new();
        let mut pool = Pool {
            limit: Some(13),
            ..Pool::default()
        };
        let mut check = |pool: &mut Pool, surface: &str, lemma: &str, step: usize| {
            let score = if step == 16 { 2. } else { 1. };
            let binding = |h: Hypothesis| match step {
                16 => h,
                15 => h.binding(None, 2, Some(0)),
                _ => h.binding(Some(step), 1, None).observed_at(step),
            };
            let old = binding(Hypothesis::new(surface.into(), lemma.into(), "N", score));
            let lim = if step == 16 { 12 } else { 13 };
            if step == 16 {
                reference.truncate(lim);
            }
            r84_admit(&mut reference, lim, old);
            pool.admit(score, |spare| {
                let show = if step == 15 {
                    Spelling::Projected(Projection::split_for_preview(["а", "", "а"]))
                } else {
                    Spelling::Borrowed(surface)
                };
                binding(Hypothesis::with_buffers(
                    spare,
                    show,
                    Spelling::Borrowed(lemma),
                    "N",
                    score,
                ))
            });
            assert_eq!(reference.len(), pool.choices.len());
            for (p, r) in pool.choices.iter().zip(&reference) {
                assert_eq!(
                    (&p.surface, &p.lemma, &p.role),
                    (&r.surface, &r.lemma, &r.role)
                );
                assert_eq!(p.score.to_bits(), r.score.to_bits());
                assert_eq!(
                    (p.lemma_tie, p.meta, p.seen_at),
                    (r.lemma_tie, r.meta, r.seen_at)
                );
            }
        };
        for (i, c) in "бвгдежзийклмн".chars().enumerate() {
            let w = format!("а{c}");
            check(&mut pool, &w, &w, i);
        }
        check(&mut pool, "ая", "ая", 13);
        assert_eq!(pool.spare.as_ref().unwrap().surface, "ая");
        check(&mut pool, "ан", "яя", 14);
        assert!(pool.choices[12].lemma_tie);
        let source = pool.choices[12].surface.as_ptr();
        check(&mut pool, "аа", "аа", 15);
        let spare = pool.spare.as_ref().unwrap();
        assert_eq!(spare.surface, "ан");
        assert!(spare.lemma_tie && spare.seen_at.is_some());
        assert_eq!(spare.surface.as_ptr(), source);
        pool.choices.truncate(12);
        pool.limit = Some(12);
        check(&mut pool, "ая", "ая", 16);
        let first = &pool.choices[0];
        assert_eq!(first.surface, "ая");
        assert_eq!(first.surface.as_ptr(), source);
        assert_eq!(
            (first.lemma_tie, first.seen_at, first.meta),
            (false, None, (None, 0, None))
        );
    }

    #[test]
    fn recycled_preview_matches_r84_admission_after_each_offer() {
        let offers = [
            ("б", "б", "V", 3.0),
            ("г", "г", "N", 3.0),
            ("ж", "ж", "V", 3.0),
            ("ё", "ё", "N", 3.0),
            ("б", "в", "V", 3.0),
            ("б", "а", "V", 3.0),
            ("б", "а", "N", 3.0),
            ("в", "в", "V", 3.0),
            ("б", "б", "N", 4.0),
            ("а", "а", "N", 5.0),
            ("т", "т", "N", -0.0),
            ("г", "г", "V", 5.0),
            ("б", "а", "V", 5.0),
            ("ё", "е", "N", 6.0),
        ];
        for cap in [1, 2, 3, 13] {
            let mut plain = Vec::new();
            let mut pool = Pool {
                limit: Some(cap),
                ..Pool::default()
            };
            for (i, (surface, lemma, role, score)) in offers.into_iter().enumerate() {
                let binding = |h: Hypothesis| match i % 3 {
                    0 => h.binding(Some(i), 1, None).observed_at(i),
                    1 => h.binding(None, 2, Some(i)),
                    _ => h,
                };
                r84_admit(
                    &mut plain,
                    cap,
                    binding(Hypothesis::new(surface.into(), lemma.into(), role, score)),
                );
                pool.admit(score, |spare| {
                    binding(Hypothesis::with_buffers(
                        spare,
                        Spelling::Borrowed(surface),
                        Spelling::Borrowed(lemma),
                        role,
                        score,
                    ))
                });
                assert_eq!(pool.choices.len(), plain.len());
                for (a, b) in pool.choices.iter().zip(&plain) {
                    assert_eq!(
                        (&a.surface, &a.lemma, &a.role),
                        (&b.surface, &b.lemma, &b.role)
                    );
                    assert_eq!(a.score.to_bits(), b.score.to_bits());
                    assert_eq!(
                        (a.lemma_tie, a.seen_at, a.meta),
                        (b.lemma_tie, b.seen_at, b.meta)
                    );
                }
            }
        }
    }

    #[test]
    fn preview_presence_confirms_collisions_and_accepts_a_prepopulated_pool() {
        // Same byte length and first and last eight bytes.
        let first = "абвгдежзи";
        let second = "абвгеежзи";
        assert_ne!(first, second);
        assert_eq!(Pool::surface_bit(first), Pool::surface_bit(second));
        let mut pool = Pool {
            choices: vec![Hypothesis::new(first.into(), "а".into(), "N", 1.)],
            limit: Some(33),
            ..Pool::default()
        };
        pool.admit(1., |_| Hypothesis::new(second.into(), "а".into(), "N", 1.));
        assert_eq!(pool.choices.len(), 2);
        pool.admit(1., |_| Hypothesis::new(second.into(), "б".into(), "N", 1.));
        assert_eq!(pool.choices.len(), 2);
        assert_eq!(pool.choices[0].surface, first);
        assert!(!pool.choices[0].lemma_tie);
        assert_eq!(pool.choices[1].surface, second);
        assert!(pool.choices[1].lemma_tie);
    }

    #[test]
    fn equal_readings_do_not_cast_one_arbitrary_grammatical_vote() {
        use super::super::{grammar::LIMIT, package::Package};
        let package = Package::embedded().unwrap();
        let entry = |surface: &str, tag: usize, score: f32| {
            Hypothesis::new(
                surface.to_owned(),
                "форма".to_owned(),
                package.relations.tags[tag],
                score,
            )
            .binding(None, tag, None)
        };
        let eval = |choices: &[Hypothesis]| {
            let mut delta = [0.; LIMIT];
            package
                .resolver
                .residual("сейчас нужна", &package.relations, choices, &mut delta);
            delta
        };
        for tags in [[0, 1], [1, 0]] {
            let mut pool = Pool {
                limit: Some(LIMIT),
                ..Pool::default()
            };
            let mut all = Vec::new();
            for tag in tags {
                let item = entry("формы", tag, 0.4);
                all.push(item.clone());
                pool.admit(item.score, |_| item);
            }
            let alt = entry("форму", 2, 0.3);
            all.push(alt.clone());
            pool.admit(alt.score, |_| alt);
            assert_eq!(pool.choices.len(), 2);
            assert!(!pool.choices[0].lemma_tie);
            assert_eq!(eval(&pool.choices), [0.; LIMIT]);
            assert_eq!(eval(&leading_spellings(&all, LIMIT)), [0.; LIMIT]);
            // A strictly stronger reading replaces the tie.
            let stronger = entry("формы", 0, 0.5);
            pool.admit(stronger.score, |_| stronger);
            assert_ne!(eval(&pool.choices), [0.; LIMIT]);
        }
    }

    #[test]
    fn full_preview_at_each_capacity_matches_reference_through_resort_and_truncation() {
        let letters: Vec<_> = ('а'..='я').chain(['ё']).collect();
        let surfaces: Vec<_> = (0..66)
            .map(|i| format!("пр{}{}а", letters[i / 33], letters[i % 33]))
            .collect();
        for cap in std::iter::once(13).chain(17..=33) {
            let mut reference = Vec::new();
            let mut pool = Pool {
                limit: Some(cap),
                ..Pool::default()
            };
            let offer = |pool: &mut Pool,
                         reference: &mut Vec<Hypothesis>,
                         i: usize,
                         score: f32,
                         lemma: &str| {
                let surface = &surfaces[i];
                let reading = |h: Hypothesis| h.binding(Some(i), i % 2, Some(i + 1)).observed_at(i);
                r84_admit(
                    reference,
                    pool.limit.unwrap(),
                    reading(Hypothesis::new(surface.clone(), lemma.into(), "N", score)),
                );
                pool.examined += 1;
                let examined = pool.examined;
                pool.admit(score, |spare| {
                    reading(Hypothesis::with_buffers(
                        spare,
                        Spelling::Borrowed(surface),
                        Spelling::Borrowed(lemma),
                        "N",
                        score,
                    ))
                });
                assert_eq!(pool.examined, examined);
                assert_eq!(pool.choices.len(), reference.len());
                for (a, b) in pool.choices.iter().zip(reference) {
                    assert_eq!(
                        (&a.surface, &a.lemma, &a.role),
                        (&b.surface, &b.lemma, &b.role)
                    );
                    assert_eq!(
                        (a.score.to_bits(), a.lemma_tie, a.seen_at, a.meta),
                        (b.score.to_bits(), b.lemma_tie, b.seen_at, b.meta)
                    );
                }
            };
            for i in 0..cap {
                offer(&mut pool, &mut reference, i, 1., "а");
            }
            for i in (0..cap).rev() {
                offer(&mut pool, &mut reference, i, 1., "б");
            }
            for i in cap..2 * cap {
                offer(&mut pool, &mut reference, i, 2., "в");
            }
            for choices in [&mut pool.choices, &mut reference] {
                for (i, h) in choices.iter_mut().enumerate() {
                    h.score += (i % 3) as f32;
                }
                choices.sort_unstable_by(order);
                choices.truncate(VISIBLE);
            }
            pool.limit = Some(VISIBLE);
            for i in 0..2 * cap {
                offer(&mut pool, &mut reference, i, 5., "г");
            }
        }
    }

    #[test]
    fn leading_spellings_keep_the_preview_floor_and_lemma_conflicts() {
        for depth in [12, 24, 32, 64] {
            let mut rows = Vec::new();
            for i in 0..depth + 3 {
                let surface = format!("{i:02}");
                let score = (depth + 3 - i) as f32;
                rows.push(Hypothesis::new(
                    surface.clone(),
                    format!("root-{i}"),
                    "N",
                    score,
                ));
                if i == depth - 1 || i == depth {
                    rows.push(Hypothesis::new(surface, "alternate".into(), "V", score));
                }
            }
            rows.rotate_right(3);
            let selected = leading_spellings(&rows, depth + 1);
            let mut preview = Pool {
                limit: Some(depth + 1),
                ..Pool::default()
            };
            for h in &rows {
                preview.admit(h.score, |_| h.clone());
            }
            assert_eq!(selected.len(), depth + 1);
            assert_eq!(selected.len(), preview.choices.len());
            assert_eq!(selected[depth].score, 3.0);
            assert!(selected[depth - 1].lemma_tie && selected[depth].lemma_tie);
            for (a, b) in selected.iter().zip(preview.choices) {
                assert_eq!(
                    (
                        &a.surface,
                        &a.lemma,
                        &a.role,
                        a.score.to_bits(),
                        a.lemma_tie
                    ),
                    (
                        &b.surface,
                        &b.lemma,
                        &b.role,
                        b.score.to_bits(),
                        b.lemma_tie
                    )
                );
            }
        }
    }

    #[test]
    fn run_keys_keep_total_cmp_order() {
        let values = [
            f32::NEG_INFINITY,
            -12.0,
            -0.0,
            0.0,
            12.0,
            f32::INFINITY,
            f32::from_bits(0xffc0_0001),
            f32::from_bits(0x7fc0_0001),
            f32::from_bits(0x7fc0_0002),
        ];
        for a in values {
            assert_eq!(
                run_heap_bound(run_heap_key(a, u32::MAX)).to_bits(),
                a.to_bits()
            );
            for b in values {
                let left = run_heap_key(a, 0) >> 32;
                let right = run_heap_key(b, 1) >> 32;
                assert_eq!(left.cmp(&right), a.total_cmp(&b));
            }
        }
    }

    fn legacy_weighted_runs<'a>(
        index: &'a Index,
        window: &Range<usize>,
        weights: impl Fn(usize) -> (f32, f32),
    ) -> Vec<WeightedRun<'a>> {
        index
            .runs(window)
            .map(|run| {
                let (grammar, upper) = weights(run.role);
                let bound = (run.head_prior * grammar * upper).min(f32::INFINITY);
                (bound, run, grammar, upper)
            })
            .collect()
    }

    #[test]
    fn indexed_run_order_matches_legacy_on_both_sides_of_small_sort_limit() {
        for size in [RUN_HEAP_MIN - 1, RUN_HEAP_MIN, RUN_HEAP_MIN + 1] {
            let index = Index::new(size, |i| {
                let prior = if i % 2 == 0 {
                    2 * i + 1
                } else {
                    2 * (size - i)
                };
                Some((i, prior as f32))
            });
            let window = 0..size;
            let weights = |_| (0.25, 2.0);
            let mut reference = legacy_weighted_runs(&index, &window, weights);
            reference.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            let expected: Vec<_> = reference.iter().map(|(_, run, _, _)| run.role).collect();
            let mut actual = Vec::new();
            scan_indexed(
                &index,
                window,
                &mut Pool::default(),
                13,
                weights,
                |_, position, role, prior, grammar, upper| {
                    assert_eq!(position, role);
                    assert!(prior.is_some());
                    assert_eq!(grammar.to_bits(), 0.25_f32.to_bits());
                    assert_eq!(upper.to_bits(), 2.0_f32.to_bits());
                    actual.push(role);
                    false
                },
            );
            assert_eq!(actual, expected, "size={size}");
        }
    }

    #[test]
    fn a_reachable_tie_after_unique_maxima_uses_the_original_tie_order() {
        let size = RUN_HEAP_MIN + 7;
        let index = Index::new(size, |i| {
            let bound = match i {
                4 => 10.0,
                17 => 9.0,
                5 | 19 | 40 => 8.0,
                0 | 1 => 3.0,
                _ => 6.0,
            };
            Some((i, bound))
        });
        let cap = 1;
        let window = 0..size;
        let weights = |_| (1.0, 1.0);
        let mut reference = legacy_weighted_runs(&index, &window, weights);
        reference.retain(|run| run.0 >= 4.);
        let make_pool = || {
            let mut pool = Pool {
                limit: Some(cap),
                ..Pool::default()
            };
            pool.admit(4., |_| Hypothesis::new("до".into(), "до".into(), "N", 4.));
            pool
        };
        let record = |pool: &mut Pool, position, trace: &mut Vec<usize>| {
            trace.push(position);
            pool.examined += 1;
            if position == 4 {
                pool.admit(8.0, |_| Hypothesis::new("а".into(), "а".into(), "N", 8.0));
            }
            false
        };

        let mut prefix = Vec::new();
        assert_eq!(
            scan_header_heap(
                &index,
                &window,
                &mut make_pool(),
                cap,
                Some(4.),
                &weights,
                &mut |pool, i, _, _, _, _| record(pool, i, &mut prefix)
            ),
            Some(2)
        );
        assert_eq!(prefix, [4, 17]);

        reference.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut wanted = Vec::new();
        let mut expected_pool = make_pool();
        for run in &reference {
            if expected_pool.excludes(cap, run.0) {
                break;
            }
            visit_run(
                run,
                &window,
                &mut expected_pool,
                &mut |pool, i, _, _, _, _| record(pool, i, &mut wanted),
            );
        }
        let mut actual = Vec::new();
        let mut actual_pool = make_pool();
        scan_indexed(
            &index,
            window,
            &mut actual_pool,
            cap,
            weights,
            |pool, i, _, _, _, _| record(pool, i, &mut actual),
        );
        assert_eq!(actual, wanted);
        assert_eq!(actual.len(), 5);
        assert_eq!(actual_pool.examined, expected_pool.examined);
    }

    #[test]
    fn a_strictly_excluded_tied_tail_finishes_without_resorting() {
        let size = RUN_HEAP_MIN;
        let index = Index::new(size, |i| Some((i, if i == 7 { 10.0 } else { 3.0 })));
        let window = 0..size;
        let mut pool = Pool {
            limit: Some(1),
            ..Pool::default()
        };
        let mut visited = Vec::new();
        let tail = scan_header_heap(
            &index,
            &window,
            &mut pool,
            1,
            None,
            &|_| (1.0, 1.0),
            &mut |pool, i, _, _, _, _| {
                visited.push(i);
                pool.admit(8.0, |_| Hypothesis::new("а".into(), "а".into(), "N", 8.0));
                false
            },
        );
        assert_eq!(tail, None);
        assert_eq!(visited, [7]);
    }

    #[test]
    fn compact_headers_and_legacy_sort_visit_the_same_partial_pages() {
        let index = Index::new(4200, |i| {
            let role = i % 96;
            (i % 7 != 0).then_some((role, (4 * role + i % 23) as f32))
        });
        let window = 3961..4168;
        let weights = |role| (0.25, 1. + (role % 3) as f32 / 4.);
        let mut reference = legacy_weighted_runs(&index, &window, weights);
        assert!(reference.len() >= RUN_HEAP_MIN);
        reference.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut expected = Vec::new();
        let mut actual = Vec::new();
        for run in &reference {
            visit_run(
                run,
                &window,
                &mut Pool::default(),
                &mut |_, i, t, p, g, u| {
                    expected.push((i, t, p.map(f32::to_bits), g.to_bits(), u.to_bits()));
                    false
                },
            );
        }
        scan_indexed(
            &index,
            window,
            &mut Pool::default(),
            13,
            weights,
            |_, i, t, p, g, u| {
                actual.push((i, t, p.map(f32::to_bits), g.to_bits(), u.to_bits()));
                false
            },
        );
        assert!(!expected.is_empty());
        assert_eq!(actual, expected);
    }

    #[test]
    fn physical_run_count_above_heap_capacity_keeps_filtered_legacy_path() {
        let size = RUN_HEAP_LIMIT + 1;
        let window = 0..size;
        let index = Index::new(size, |i| Some((i, i as f32)));
        let floor = (RUN_HEAP_LIMIT / 2) as f32;
        let mut pool = Pool {
            limit: Some(1),
            ..Pool::default()
        };
        pool.admit(floor, |_| {
            Hypothesis::new("а".into(), "а".into(), "N", floor)
        });
        let expected = ((floor as usize)..size).rev().collect::<Vec<_>>();
        let mut actual = Vec::new();
        scan_indexed(
            &index,
            window,
            &mut pool,
            1,
            |_| (1., 1.),
            |_, i, _, p, _, _| {
                assert_eq!(p.map(f32::to_bits), Some((i as f32).to_bits()));
                actual.push(i);
                false
            },
        );
        assert_eq!(actual, expected);
    }

    #[test]
    fn indexed_run_bounds_keep_equal_readings_on_partial_pages() {
        let rows = [
            (1, 0, 9.0, "до", "до"),
            (40, 0, 3.0, "шов", "ж"),
            (41, 0, 1.0, "слабый", "слабый"),
            (4200, 1, 3.0, "шов", "а"),
            (4201, 2, 2.0, "ниже", "ниже"),
            (5001, 3, 10.0, "после", "после"),
        ];
        let row_at = |i| rows.iter().find(|row| row.0 == i).copied();
        let index = Index::new(5002, |i| {
            row_at(i).map(|(_, role, prior, _, _)| (role, prior))
        });
        let window = 32..5000;
        let cap = 2;
        let seed = || {
            let mut pool = Pool {
                limit: Some(cap),
                ..Pool::default()
            };
            pool.admit(4.0, |_| {
                Hypothesis::new("верх".into(), "верх".into(), "N", 4.0)
            });
            pool.admit(1.0, |_| {
                Hypothesis::new("резерв".into(), "резерв".into(), "N", 1.0)
            });
            pool
        };
        let mut got = seed();
        scan_indexed(
            &index,
            window.clone(),
            &mut got,
            cap,
            |_| (1.0, 1.0),
            |pool, i, role, head_prior, grammar, upper| {
                let (_, expected_role, prior, word, lemma) = row_at(i).unwrap();
                assert_eq!(role, expected_role);
                pool.examined += 1;
                let score = head_prior.unwrap_or(prior) * grammar;
                if pool.excludes(cap, score * upper) {
                    return true;
                }
                pool.admit(score, |_| {
                    Hypothesis::new(word.into(), lemma.into(), "N", score)
                });
                false
            },
        );
        let mut want = seed();
        for (_, _, score, word, lemma) in rows.into_iter().filter(|row| window.contains(&row.0)) {
            want.examined += 1;
            want.admit(score, |_| {
                Hypothesis::new(word.into(), lemma.into(), "N", score)
            });
        }
        assert!(got.examined < want.examined);
        assert_eq!(got.choices.len(), want.choices.len());
        for (a, b) in got.choices.iter().zip(&want.choices) {
            assert_eq!(
                (
                    &a.surface,
                    &a.lemma,
                    &a.role,
                    a.score.to_bits(),
                    a.lemma_tie
                ),
                (
                    &b.surface,
                    &b.lemma,
                    &b.role,
                    b.score.to_bits(),
                    b.lemma_tie
                )
            );
        }
        assert_eq!(got.choices[1].lemma, "а");
        assert!(got.choices[1].lemma_tie);
    }
}

#[cfg(test)]
std::thread_local! {
    static TD60_CONTEXTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TD60_SEARCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub(super) fn td60_counts() -> (usize, usize) {
    (
        TD60_CONTEXTS.with(|n| n.replace(0)),
        TD60_SEARCHES.with(|n| n.replace(0)),
    )
}
#[cfg(test)]
impl<'a> Predictor<'a> {
    pub(super) fn td60_original_preview(
        &self,
        context: &str,
        prefix: &str,
        max_suffix_chars: usize,
    ) -> Result<Readout> {
        self.td60_original_fresh(
            Mode::Field,
            context,
            prefix,
            &super::PersonalHistory::default(),
            Search {
                full: false,
                max_suffix_chars,
            },
            |_, _| {},
        )
    }
    fn td60_original_fresh<'p>(
        &'p self,
        mode: Mode,
        context: &str,
        prefix: &str,
        history: &PersonalHistory,
        search: Search,
        retain: impl FnOnce(&mut Option<Context>, &mut Option<Signal<'p>>),
    ) -> Result<Readout> {
        if !self.validate_request(mode, prefix)? {
            return Ok(Readout::default());
        }
        let cond = self
            .cond
            .as_ref()
            .filter(|_| mode == Mode::Field && self.productive.is_some());
        let prior = self.productive_for(mode);
        let source = self.r.filter(|_| mode != Mode::Forms);
        let mut context = if let Some(r) = source {
            #[cfg(test)]
            TD60_CONTEXTS.with(|x| x.set(x.get() + 1));
            Some(r.context(
                context,
                mode,
                prior.map(|p| &p.conditional),
                cond.is_some(),
                |s| {
                    if mode.observed_only() {
                        vec![]
                    } else {
                        self.unknown_cue(s)
                    }
                },
            )?)
        } else {
            None
        };
        let rank = source
            .zip(context.as_ref())
            .map(|(r, ctx)| Rank::new(r, ctx, mode, prior));
        let mut correction = cond
            .zip(rank.as_ref())
            .map(|(cond, v)| cond.query(v.context.forms, prefix.len() / 2, &self.roots));
        let reply = self.search(mode, prefix, history, search, rank, correction.as_ref());
        retain(&mut context, &mut correction);
        Ok(reply)
    }
}
