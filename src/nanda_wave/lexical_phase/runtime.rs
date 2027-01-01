use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::lexical_surface_atoms::SurfaceFieldEncoder;
use crate::lexical_surface_atoms::{
    visit_appended_surface_byte_atoms, visit_surface_boundary_atoms,
};
use crate::text_metrics::damerau_levenshtein;

use super::format::{
    atom_center_keys, atom_count_and_center_keys, normalize_surface, phase_coherence_milli,
    read_arc, read_center, read_center_key, read_decoder_arc, read_decoder_state, read_header,
    read_node, read_posting, read_terminal, surface_phase, ArtifactHeader, CenterRecord,
    SurfaceFeatureAccumulator, NO_INDEX,
};

const MAX_PHASE_FRONTIER: usize = 768;
const MAX_POSTINGS_PER_QUERY_CENTER: usize = 512;
const CENTER_PREFIX_BITS: u32 = 14;
const CENTER_PREFIX_BUCKETS: usize = 1 << CENTER_PREFIX_BITS;
const MAX_COMPLETION_FRONTIER: usize = 4_096;
const MAX_FUZZY_PREFIX_FRONTIER: usize = 8_192;
const MAX_FUZZY_PREFIX_BASINS: usize = 16;
const FUZZY_DECODED_RESERVE_PER_BASIN: usize = 8;
const MAX_DECODE_EDITS: u8 = 3;
const MAX_DAFSA_VISITS: usize = 300_000;
const MAX_DECODED_COMPLETION_VISITS: usize = 24_000;
const MAX_DECODED_COMPLETION_SUFFIX_CHARS: usize = 8;
const RECONSTRUCTION_LANE_RESERVE: usize = 4;
const PREFIX_COMPOSITION_FRONTIER_PER_PREFIX: usize = 16;
const SINGLE_INSERTION_RECONSTRUCTION_RESERVE: usize = 6;
const RECONSTRUCTION_CACHE_ENTRY_LIMIT: usize = 16;
const RECONSTRUCTION_CACHE_PAYLOAD_LIMIT: usize = 2 * 1024 * 1024;
const RUSSIAN_INSERTION_FRONTIER: &[char] = &[
    'а', 'б', 'в', 'г', 'д', 'е', 'ё', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п', 'р', 'с',
    'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

static DEFAULT_MEMORY: OnceLock<Option<LexicalPhaseMemory>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LexicalPhaseStats {
    pub(crate) source_words: usize,
    pub(crate) l1_centers: usize,
    pub(crate) l1_postings: usize,
    pub(crate) l2_word_centers: usize,
    pub(crate) grapheme_nodes: usize,
    pub(crate) grapheme_arcs: usize,
    pub(crate) decoder_states: usize,
    pub(crate) decoder_arcs: usize,
    pub(crate) training_surfaces: usize,
    pub(crate) hot_bytes: usize,
    pub(crate) mmap_backed: bool,
    pub(crate) raw_word_table: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LexicalPhaseCandidate {
    pub(crate) word: String,
    pub(crate) score: u32,
    pub(crate) l1_overlap: usize,
    pub(crate) l2_overlap: usize,
    pub(crate) motif_overlap: usize,
    pub(crate) prefix_match: bool,
    pub(crate) rank: usize,
    pub(crate) phase_coherence_milli: u16,
    pub(crate) reconstructed: bool,
}

pub(crate) struct LexicalPhaseMemory {
    bytes: ArtifactBytes,
    header: ArtifactHeader,
    path: PathBuf,
    center_prefix_offsets: Option<Box<[u32]>>,
    reconstruction_cache: ReconstructionCache,
    #[cfg(test)]
    reconstruction_evaluations: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    reconstruction_material_us: std::sync::atomic::AtomicU64,
}

struct CachedReconstruction {
    surface: String,
    candidates: Arc<Vec<LexicalPhaseCandidate>>,
    payload_bytes: usize,
}

struct ReconstructionCacheState {
    entries: VecDeque<CachedReconstruction>,
    payload_bytes: usize,
}

// This stores only complete, sorted decoder material from one immutable
// package. Caller limits, lane reserves and mutation authority stay outside.
struct ReconstructionCache {
    state: Mutex<ReconstructionCacheState>,
    entry_limit: usize,
    payload_limit: usize,
}

impl Default for ReconstructionCache {
    fn default() -> Self {
        Self::new(
            RECONSTRUCTION_CACHE_ENTRY_LIMIT,
            RECONSTRUCTION_CACHE_PAYLOAD_LIMIT,
        )
    }
}

impl ReconstructionCache {
    fn new(entry_limit: usize, payload_limit: usize) -> Self {
        assert!((1..=RECONSTRUCTION_CACHE_ENTRY_LIMIT).contains(&entry_limit));
        assert!((1..=RECONSTRUCTION_CACHE_PAYLOAD_LIMIT).contains(&payload_limit));
        Self {
            state: Mutex::new(ReconstructionCacheState {
                entries: VecDeque::with_capacity(entry_limit),
                payload_bytes: 0,
            }),
            entry_limit,
            payload_limit,
        }
    }

    fn get(&self, surface: &str) -> Option<Arc<Vec<LexicalPhaseCandidate>>> {
        let mut state = self.state.lock().ok()?;
        let index = state
            .entries
            .iter()
            .position(|entry| entry.surface == surface)?;
        let entry = state.entries.remove(index)?;
        let candidates = Arc::clone(&entry.candidates);
        state.entries.push_back(entry);
        Some(candidates)
    }

    fn store(&self, surface: &str, candidates: Arc<Vec<LexicalPhaseCandidate>>) {
        let surface = surface.to_owned();
        let payload_bytes = candidates.iter().fold(
            candidates
                .capacity()
                .saturating_mul(std::mem::size_of::<LexicalPhaseCandidate>())
                .saturating_add(surface.capacity()),
            |bytes, candidate| bytes.saturating_add(candidate.word.capacity()),
        );
        if payload_bytes > self.payload_limit {
            return;
        }
        let entry = CachedReconstruction {
            surface,
            candidates,
            payload_bytes,
        };
        // Allocation, payload accounting and destruction stay outside the lock.
        let mut evicted = Vec::with_capacity(self.entry_limit);
        if let Ok(mut state) = self.state.lock() {
            // Concurrent first readers may finish the same immutable query.
            if let Some(index) = state
                .entries
                .iter()
                .position(|old| old.surface == entry.surface)
            {
                if let Some(old) = state.entries.remove(index) {
                    state.payload_bytes -= old.payload_bytes;
                    evicted.push(old);
                }
            }
            while state.entries.len() >= self.entry_limit
                || state.payload_bytes + payload_bytes > self.payload_limit
            {
                let Some(old) = state.entries.pop_front() else {
                    break;
                };
                state.payload_bytes -= old.payload_bytes;
                evicted.push(old);
            }
            state.payload_bytes += payload_bytes;
            state.entries.push_back(entry);
        }
        drop(evicted);
    }
}

impl std::fmt::Debug for LexicalPhaseMemory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LexicalPhaseMemory")
            .field("path", &self.path)
            .field("stats", &self.stats())
            .finish()
    }
}

pub(crate) fn default_memory() -> Option<&'static LexicalPhaseMemory> {
    DEFAULT_MEMORY
        .get_or_init(|| {
            let mut last_error = None;
            for path in default_artifact_candidates() {
                match LexicalPhaseMemory::load(&path) {
                    Ok(memory) => {
                        memory.bytes.prefetch_all();
                        return Some(memory);
                    }
                    Err(error) => last_error = Some((path, error)),
                }
            }
            if std::env::var_os("LAY_NANDA_L2_TIMING").is_some() {
                if let Some((path, error)) = last_error {
                    eprintln!(
                        "lay_lexical_phase load_failed path={} error={error}",
                        path.display()
                    );
                }
            }
            None
        })
        .as_ref()
}

pub(crate) fn default_memory_if_warm() -> Option<&'static LexicalPhaseMemory> {
    DEFAULT_MEMORY.get().and_then(Option::as_ref)
}

#[cfg(test)]
fn default_artifact_candidates() -> [PathBuf; 2] {
    [repository_artifact_path(), default_artifact_path()]
}

#[cfg(not(test))]
fn default_artifact_candidates() -> [PathBuf; 2] {
    [default_artifact_path(), repository_artifact_path()]
}

pub(crate) fn default_artifact_path() -> PathBuf {
    if let Some(path) = std::env::var_os("LAY_L2_LEXICAL_PHASE_MEMORY") {
        return PathBuf::from(path);
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(data)
            .join("lay")
            .join("nanda_wave")
            .join("l2_lexical_phase_v2.bin");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local")
        .join("share")
        .join("lay")
        .join("nanda_wave")
        .join("l2_lexical_phase_v2.bin")
}

fn repository_artifact_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("lexicon")
        .join("l2_lexical_phase_v2.bin")
}

fn center_prefix(key: u64) -> usize {
    (key >> (u64::BITS - CENTER_PREFIX_BITS)) as usize
}

impl LexicalPhaseMemory {
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let bytes = ArtifactBytes::load(path)?;
        Self::from_artifact(bytes, path.to_path_buf())
    }

    #[cfg(any(test, feature = "research-tools"))]
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let bytes = ArtifactBytes::Owned(bytes.into_boxed_slice());
        Self::from_artifact(bytes, PathBuf::from("<memory>"))
    }

    fn from_artifact(bytes: ArtifactBytes, path: PathBuf) -> Result<Self, String> {
        let header = read_header(bytes.as_slice())?;
        let center_prefix_offsets = Self::build_center_prefix_offsets(bytes.as_slice(), header);
        Ok(Self {
            bytes,
            header,
            path,
            center_prefix_offsets,
            reconstruction_cache: ReconstructionCache::default(),
            #[cfg(test)]
            reconstruction_evaluations: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            reconstruction_material_us: std::sync::atomic::AtomicU64::new(0),
        })
    }

    fn build_center_prefix_offsets(bytes: &[u8], header: ArtifactHeader) -> Option<Box<[u32]>> {
        if header.center_count < CENTER_PREFIX_BUCKETS as u32 {
            return None;
        }
        // Empty trailing buckets and the final sentinel all start at center_count.
        let mut offsets = vec![header.center_count; CENTER_PREFIX_BUCKETS + 1];
        let mut next_prefix = 0;
        let mut previous_key = None;
        for index in 0..header.center_count {
            let key = read_center_key(bytes, header, index)?;
            if previous_key.is_some_and(|previous| key <= previous) {
                return None;
            }
            let prefix = center_prefix(key);
            if next_prefix <= prefix {
                offsets[next_prefix..=prefix].fill(index);
                next_prefix = prefix + 1;
            }
            previous_key = Some(key);
        }
        Some(offsets.into_boxed_slice())
    }

    pub(crate) fn stats(&self) -> LexicalPhaseStats {
        LexicalPhaseStats {
            source_words: self.header.source_words as usize,
            l1_centers: self.header.center_count as usize,
            l1_postings: self.header.posting_count as usize,
            l2_word_centers: self.header.terminal_count as usize,
            grapheme_nodes: self.header.node_count as usize,
            grapheme_arcs: self.header.arc_count as usize,
            decoder_states: self.header.decoder_state_count as usize,
            decoder_arcs: self.header.decoder_arc_count as usize,
            training_surfaces: self.header.training_surfaces as usize,
            hot_bytes: self.bytes.as_slice().len(),
            mmap_backed: self.bytes.is_mapped(),
            raw_word_table: false,
        }
    }

    pub(crate) fn corpus_fingerprint(&self) -> u64 {
        self.header.corpus_hash
    }

    pub(crate) fn contains_surface(&self, surface: &str) -> bool {
        self.terminal_for_surface(surface).is_some()
    }

    pub(crate) fn contains_decoded_surface(&self, surface: &str) -> bool {
        normalize_surface(surface).is_some_and(|surface| self.decoder_contains_surface(&surface))
    }

    pub(crate) fn adjacent_transposition_candidates(
        &self,
        surface: &str,
    ) -> Vec<LexicalPhaseCandidate> {
        let Some(surface) = normalize_surface(surface) else {
            return Vec::new();
        };
        let query_field = SurfaceFieldEncoder::encode(&surface);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        let mut chars: Vec<char> = surface.chars().collect();
        let mut candidates = Vec::new();
        for index in 0..chars.len().saturating_sub(1) {
            if chars[index] == chars[index + 1] {
                continue;
            }
            chars.swap(index, index + 1);
            let candidate: String = chars.iter().collect();
            chars.swap(index, index + 1);
            if !self.decoder_contains_surface(&candidate)
                || candidates
                    .iter()
                    .any(|existing: &LexicalPhaseCandidate| existing.word == candidate)
            {
                continue;
            }
            let rank = self
                .terminal_for_normalized_surface(&candidate)
                .and_then(|terminal| read_terminal(self.bytes(), self.header, terminal))
                .map_or(u32::MAX, |terminal| terminal.rank);
            let candidate_field = SurfaceFieldEncoder::encode(&candidate);
            let (candidate_phase, atom_count) = surface_phase(&candidate_field);
            let coherence = phase_coherence_milli(&query_phase, &candidate_phase);
            let candidate_keys = atom_center_keys(&candidate_field);
            let overlap = sorted_overlap(&query_keys, &candidate_keys);
            let rank_boost = if rank == u32::MAX {
                0
            } else {
                corpus_rank_boost(rank).saturating_mul(2)
            };
            let score = 1_100u32
                .saturating_add(u32::from(coherence))
                .saturating_add(overlap.min(24) as u32 * 64)
                .saturating_add(rank_boost)
                .saturating_sub(240);
            candidates.push(LexicalPhaseCandidate {
                rank: if rank == u32::MAX {
                    usize::MAX
                } else {
                    rank as usize
                },
                score,
                l1_overlap: overlap,
                l2_overlap: usize::from(coherence) / 40,
                motif_overlap: atom_count as usize,
                prefix_match: false,
                phase_coherence_milli: coherence,
                reconstructed: true,
                word: candidate,
            });
        }
        sort_candidates(&mut candidates);
        candidates
    }

    pub(crate) fn surface_rank(&self, surface: &str) -> Option<usize> {
        let terminal = self.terminal_for_surface(surface)?;
        read_terminal(self.bytes(), self.header, terminal).map(|record| record.rank as usize)
    }

    #[cfg(test)]
    pub(crate) fn hot_prefix_frontier(&self, prefix_lens: &[usize], limit: usize) -> Vec<String> {
        if prefix_lens.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut frontier = Vec::<(u32, u32, String)>::new();
        for node_id in 1..self.header.node_count {
            let Some(node) = read_node(self.bytes(), self.header, node_id) else {
                continue;
            };
            if node.best_terminal == NO_INDEX || !prefix_lens.contains(&(node.depth as usize)) {
                continue;
            }
            let rank = self.terminal_rank(node.best_terminal);
            let Some(prefix) = self.reconstruct_node_prefix(node_id) else {
                continue;
            };
            frontier.push((rank, node_id, prefix));
        }
        frontier.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        frontier.dedup_by(|left, right| left.2 == right.2);
        frontier.truncate(limit);
        frontier.into_iter().map(|(_, _, prefix)| prefix).collect()
    }

    pub(crate) fn phase_counts(&self, surface: &str) -> LexicalPhaseCounts {
        let Some(surface) = normalize_surface(surface) else {
            return LexicalPhaseCounts::default();
        };
        let (atom_count, keys) = atom_count_and_center_keys(&surface);
        let center_hits = keys
            .into_iter()
            .filter(|&key| self.center_index_by_key(key).is_some())
            .count();
        LexicalPhaseCounts {
            exact_center: self.terminal_for_normalized_surface(&surface).is_some(),
            atom_count,
            center_hits,
        }
    }

    #[cfg(any(test, feature = "research-tools"))]
    pub(crate) fn phase_readout(&self, surface: &str) -> LexicalPhaseReadout {
        let Some(surface) = normalize_surface(surface) else {
            return LexicalPhaseReadout::default();
        };
        let field = SurfaceFieldEncoder::encode(&surface);
        let keys = atom_center_keys(&field);
        let center_hits = keys
            .iter()
            .filter(|key| self.center_by_key(**key).is_some())
            .count();
        let exact_terminal = self.terminal_for_normalized_surface(&surface);
        let (query_phase, atom_count) = surface_phase(&field);
        let phase_coherence_milli = exact_terminal
            .and_then(|terminal| read_terminal(self.bytes(), self.header, terminal))
            .map(|terminal| phase_coherence_milli(&query_phase, &terminal.phase))
            .unwrap_or_default();
        LexicalPhaseReadout {
            exact_center: exact_terminal.is_some(),
            atom_count: atom_count as usize,
            center_hits,
            phase_coherence_milli,
        }
    }

    pub(crate) fn surface_candidates(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if limit == 0 {
            return Vec::new();
        }
        let Some(surface) = normalize_surface(surface) else {
            return Vec::new();
        };
        let single_insertion_reconstructed = self.single_insertion_reconstruction_candidates(
            &surface,
            limit.saturating_mul(SINGLE_INSERTION_RECONSTRUCTION_RESERVE),
        );
        if self.terminal_for_normalized_surface(&surface).is_some() {
            let mut candidates = single_insertion_reconstructed;
            sort_candidates(&mut candidates);
            candidates.truncate(limit);
            return candidates;
        }
        let mut candidates = self.field_surface_candidates_normalized(&surface, limit);
        let reconstructed =
            self.reconstructed_surface_candidates(&surface, limit.saturating_mul(2));
        let prefixed_reconstructed =
            self.prefixed_reconstructed_surface_candidates(&surface, limit.saturating_mul(2));
        let reconstruction_reserve = reconstruction_lane_reserve(
            &surface,
            &reconstructed,
            limit,
            RECONSTRUCTION_LANE_RESERVE,
        );
        let prefixed_reconstruction_reserve = reconstruction_lane_reserve(
            &surface,
            &prefixed_reconstructed,
            limit,
            RECONSTRUCTION_LANE_RESERVE,
        );
        let single_insertion_reserve = reconstruction_lane_reserve(
            &surface,
            &single_insertion_reconstructed,
            limit,
            RECONSTRUCTION_LANE_RESERVE,
        );
        let mut reconstructed = reconstructed;
        reconstructed.extend(prefixed_reconstructed);
        reconstructed.extend(single_insertion_reconstructed);
        candidates.extend(reconstructed);
        sort_candidates(&mut candidates);
        let mut reserved = candidates
            .iter()
            .filter(|candidate| {
                crate::text_metrics::sparse_internal_omission_count(&surface, &candidate.word)
                    .is_some()
            })
            .take(4)
            .cloned()
            .collect::<Vec<_>>();
        for candidate in reconstruction_reserve {
            if !reserved.iter().any(|item| item.word == candidate.word) {
                reserved.push(candidate);
            }
        }
        for candidate in prefixed_reconstruction_reserve {
            if !reserved.iter().any(|item| item.word == candidate.word) {
                reserved.push(candidate);
            }
        }
        for candidate in single_insertion_reserve {
            if !reserved.iter().any(|item| item.word == candidate.word) {
                reserved.push(candidate);
            }
        }
        candidates.truncate(limit);
        for candidate in reserved {
            if candidates.iter().any(|item| item.word == candidate.word) {
                continue;
            }
            if candidates.len() == limit {
                candidates.pop();
            }
            candidates.push(candidate);
        }
        sort_candidates(&mut candidates);
        candidates
    }

    fn single_insertion_reconstruction_candidates(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if limit == 0 || self.header.decoder_state_count == 0 {
            return Vec::new();
        }
        let input = surface.chars().collect::<Vec<_>>();
        if !(3..=17).contains(&input.len()) {
            return Vec::new();
        }
        let query_field = SurfaceFieldEncoder::encode(surface);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        let mut emitted = BTreeSet::new();
        let mut candidates = Vec::new();
        for insertion_index in 0..=input.len() {
            for ch in RUSSIAN_INSERTION_FRONTIER {
                let mut word = String::with_capacity(surface.len() + ch.len_utf8());
                for (index, existing) in input.iter().enumerate() {
                    if index == insertion_index {
                        word.push(*ch);
                    }
                    word.push(*existing);
                }
                if insertion_index == input.len() {
                    word.push(*ch);
                }
                if !emitted.insert(word.clone())
                    || !(self.decoder_contains_surface(&word)
                        || crate::lexicon::is_common_ru_word(&word)
                        || crate::lexicon::is_l2_surface_hot_ru_word(&word))
                {
                    continue;
                }
                let distance = damerau_levenshtein(surface, &word);
                if distance != 1 {
                    continue;
                }
                let rank = self
                    .terminal_for_normalized_surface(&word)
                    .and_then(|terminal| read_terminal(self.bytes(), self.header, terminal))
                    .map_or(u32::MAX, |terminal| terminal.rank);
                let candidate_field = SurfaceFieldEncoder::encode(&word);
                let (candidate_phase, atom_count) = surface_phase(&candidate_field);
                let coherence = phase_coherence_milli(&query_phase, &candidate_phase);
                let candidate_keys = atom_center_keys(&candidate_field);
                let overlap = sorted_overlap(&query_keys, &candidate_keys);
                let rank_boost = if rank == u32::MAX {
                    0
                } else {
                    corpus_rank_boost(rank).saturating_mul(2)
                };
                let score = 1_180u32
                    .saturating_add(u32::from(coherence))
                    .saturating_add(overlap.min(24) as u32 * 80)
                    .saturating_add(rank_boost)
                    .saturating_sub(80);
                candidates.push(LexicalPhaseCandidate {
                    word,
                    score,
                    l1_overlap: overlap,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: atom_count as usize,
                    prefix_match: false,
                    rank: if rank == u32::MAX {
                        usize::MAX
                    } else {
                        rank as usize
                    },
                    phase_coherence_milli: coherence,
                    reconstructed: true,
                });
            }
        }
        sort_candidates(&mut candidates);
        candidates.truncate(limit);
        candidates
    }

    pub(crate) fn field_surface_candidates(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if limit == 0 {
            return Vec::new();
        }
        let Some(surface) = normalize_surface(surface) else {
            return Vec::new();
        };
        if self.terminal_for_normalized_surface(&surface).is_some() {
            return Vec::new();
        }
        let mut candidates = self.field_surface_candidates_normalized(&surface, limit);
        sort_candidates(&mut candidates);
        candidates.truncate(limit);
        candidates
    }

    fn field_surface_candidates_normalized(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        let input_len = surface.chars().count();
        let field = SurfaceFieldEncoder::encode(surface);
        let keys = atom_center_keys(&field);
        let (query_phase, _) = surface_phase(&field);
        let mut votes = HashMap::<u32, u16>::new();
        for key in keys {
            let Some(center) = self.center_by_key(key) else {
                continue;
            };
            let posting_limit = usize::from(center.posting_len).min(MAX_POSTINGS_PER_QUERY_CENTER);
            for offset in 0..posting_limit {
                let posting_index = center.posting_start.saturating_add(offset as u32);
                let Some(terminal) = read_posting(self.bytes(), self.header, posting_index) else {
                    continue;
                };
                if let Some(vote) = votes.get_mut(&terminal) {
                    *vote = vote.saturating_add(1);
                } else if votes.len() < MAX_PHASE_FRONTIER {
                    votes.insert(terminal, 1);
                }
            }
        }

        let mut frontier = votes.into_iter().collect::<Vec<_>>();
        frontier.sort_by(|(left_id, left_votes), (right_id, right_votes)| {
            right_votes.cmp(left_votes).then_with(|| {
                self.terminal_rank(*left_id)
                    .cmp(&self.terminal_rank(*right_id))
            })
        });
        frontier.truncate(limit.saturating_mul(48).max(192));

        let candidates = frontier
            .into_iter()
            .filter_map(|(terminal_id, votes)| {
                let terminal = read_terminal(self.bytes(), self.header, terminal_id)?;
                let word = self.reconstruct_terminal(terminal_id)?;
                if word == surface {
                    return None;
                }
                let word_len = terminal.char_len as usize;
                let prefix_match = word.starts_with(surface) || surface.starts_with(&word);
                let distance = damerau_levenshtein(surface, &word);
                let distance_limit = if input_len >= 9 {
                    3
                } else if input_len >= 5 {
                    2
                } else {
                    1
                };
                if !prefix_match && distance > distance_limit {
                    return None;
                }
                if prefix_match && input_len.abs_diff(word_len) > 16 {
                    return None;
                }
                let coherence = phase_coherence_milli(&query_phase, &terminal.phase);
                let score = lexical_score(
                    input_len,
                    word_len,
                    distance,
                    votes,
                    coherence,
                    terminal.rank,
                    prefix_match,
                );
                Some(LexicalPhaseCandidate {
                    word,
                    score,
                    l1_overlap: votes as usize,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: votes.saturating_sub(1) as usize,
                    prefix_match,
                    rank: terminal.rank as usize,
                    phase_coherence_milli: coherence,
                    reconstructed: false,
                })
            })
            .collect::<Vec<_>>();
        candidates
    }

    pub(crate) fn completion_candidates(
        &self,
        prefix: &str,
        result_limit: usize,
        material_limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if result_limit == 0 || material_limit == 0 {
            return Vec::new();
        }
        let Some(prefix) = normalize_surface(prefix) else {
            return Vec::new();
        };
        let prefix_len = prefix.chars().count();
        let field = SurfaceFieldEncoder::encode(&prefix);
        let (query_phase, _) = surface_phase(&field);
        let mut heap = BinaryHeap::new();
        if let Some(prefix_node) = self.node_for_normalized_surface(&prefix) {
            self.push_frontier(&mut heap, prefix_node);
        }
        let mut visited = 0usize;
        let mut emitted = std::collections::BTreeSet::new();
        let mut candidates = Vec::new();
        while let Some(entry) = heap.pop() {
            if visited >= MAX_COMPLETION_FRONTIER
                || candidates.len() >= material_limit.max(result_limit)
            {
                break;
            }
            visited += 1;
            if !emitted.insert(entry.best_terminal) {
                continue;
            }
            if !entry.terminal_only {
                self.partition_frontier(&mut heap, entry.node, entry.best_terminal);
            }
            let Some(terminal) = read_terminal(self.bytes(), self.header, entry.best_terminal)
            else {
                continue;
            };
            if terminal.char_len as usize <= prefix_len {
                continue;
            }
            if let Some(word) = self.reconstruct_terminal(entry.best_terminal) {
                let coherence = phase_coherence_milli(&query_phase, &terminal.phase);
                candidates.push(LexicalPhaseCandidate {
                    score: completion_score(
                        terminal.rank,
                        terminal.support,
                        coherence,
                        terminal.char_len as usize - prefix_len,
                    ),
                    word,
                    l1_overlap: prefix_len,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: usize::from(terminal.atom_count),
                    prefix_match: true,
                    rank: terminal.rank as usize,
                    phase_coherence_milli: coherence,
                    reconstructed: false,
                });
            }
        }
        // The terminal graph contains hot lexical centers. The decoder also
        // contains compact training surfaces such as inflected forms, but
        // previously exposed them only for typo reconstruction. Let those
        // surfaces continue the typed prefix through the same phase lattice.
        candidates.extend(self.decoded_completion_candidates(
            &prefix,
            result_limit,
            material_limit,
        ));
        sort_candidates(&mut candidates);
        candidates.truncate(result_limit);
        candidates
    }

    /// Finds continuations whose typed prefix is one Damerau edit away from a
    /// lexical prefix. The graph is traversed once and all surviving basins
    /// enter the same rank-ordered completion frontier.
    pub(crate) fn one_edit_prefix_completion_candidates(
        &self,
        damaged_prefix: &str,
        result_limit: usize,
        material_limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if result_limit == 0 || material_limit == 0 {
            return Vec::new();
        }
        let Some(damaged_prefix) = normalize_surface(damaged_prefix) else {
            return Vec::new();
        };
        let input = damaged_prefix.chars().collect::<Vec<_>>();
        if input.is_empty() {
            return Vec::new();
        }

        let row_width = input.len() + 1;
        let max_depth = input.len() + 1;
        let mut rows = vec![0u8; (max_depth + 1) * row_width];
        for (column, cell) in rows[..row_width].iter_mut().enumerate() {
            *cell = column.min(u8::MAX as usize) as u8;
        }
        let mut output = Vec::with_capacity(max_depth);
        let mut matched_nodes = Vec::new();
        let mut visited = 0usize;
        self.collect_one_edit_prefix_nodes(
            0,
            &input,
            max_depth,
            row_width,
            0,
            &mut rows,
            &mut output,
            &mut visited,
            &mut matched_nodes,
        );

        let prefix_len = input.len();
        let query_field = SurfaceFieldEncoder::encode(&damaged_prefix);
        let (query_phase, _) = surface_phase(&query_field);
        matched_nodes.sort_by(|(left_node, left_prefix), (right_node, right_prefix)| {
            self.node_best_terminal_rank(*left_node)
                .cmp(&self.node_best_terminal_rank(*right_node))
                .then_with(|| left_prefix.len().cmp(&right_prefix.len()))
                .then_with(|| left_prefix.cmp(right_prefix))
        });
        matched_nodes.dedup_by(|left, right| left.0 == right.0);
        matched_nodes.truncate(MAX_FUZZY_PREFIX_BASINS);

        let mut heap = BinaryHeap::new();
        for (node, _) in &matched_nodes {
            self.push_frontier(&mut heap, *node);
        }
        let mut frontier_visits = 0usize;
        let mut emitted = BTreeSet::new();
        let mut candidates = Vec::new();
        while let Some(entry) = heap.pop() {
            if frontier_visits >= MAX_COMPLETION_FRONTIER
                || candidates.len() >= material_limit.max(result_limit)
            {
                break;
            }
            frontier_visits += 1;
            if !emitted.insert(entry.best_terminal) {
                continue;
            }
            if !entry.terminal_only {
                self.partition_frontier(&mut heap, entry.node, entry.best_terminal);
            }
            let Some(terminal) = read_terminal(self.bytes(), self.header, entry.best_terminal)
            else {
                continue;
            };
            if terminal.char_len as usize <= prefix_len {
                continue;
            }
            let Some(word) = self.reconstruct_terminal(entry.best_terminal) else {
                continue;
            };
            if word.starts_with(&damaged_prefix) {
                continue;
            }
            let coherence = phase_coherence_milli(&query_phase, &terminal.phase);
            candidates.push(LexicalPhaseCandidate {
                score: completion_score(
                    terminal.rank,
                    terminal.support,
                    coherence,
                    terminal.char_len as usize - prefix_len,
                )
                .saturating_sub(160),
                word,
                l1_overlap: prefix_len.saturating_sub(1),
                l2_overlap: usize::from(coherence) / 40,
                motif_overlap: usize::from(terminal.atom_count),
                prefix_match: false,
                rank: terminal.rank as usize,
                phase_coherence_milli: coherence,
                reconstructed: true,
            });
        }
        for (_, corrected_prefix) in matched_nodes {
            for mut candidate in self.decoded_completion_candidates(
                &corrected_prefix,
                FUZZY_DECODED_RESERVE_PER_BASIN,
                FUZZY_DECODED_RESERVE_PER_BASIN,
            ) {
                if candidate.word.starts_with(&damaged_prefix)
                    || candidate.word.chars().count() <= prefix_len
                {
                    continue;
                }
                candidate.score = candidate.score.saturating_sub(160);
                candidate.l1_overlap = prefix_len.saturating_sub(1);
                candidate.prefix_match = false;
                candidate.reconstructed = true;
                candidates.push(candidate);
            }
        }
        sort_candidates(&mut candidates);
        candidates.truncate(result_limit);
        candidates
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    fn collect_one_edit_prefix_nodes(
        &self,
        node_id: u32,
        input: &[char],
        max_depth: usize,
        row_width: usize,
        depth: usize,
        rows: &mut [u8],
        output: &mut Vec<char>,
        visited: &mut usize,
        matched: &mut Vec<(u32, String)>,
    ) {
        if *visited >= MAX_FUZZY_PREFIX_FRONTIER {
            return;
        }
        *visited += 1;
        let Some(node) = read_node(self.bytes(), self.header, node_id) else {
            return;
        };
        let row_start = depth * row_width;
        let row = &rows[row_start..row_start + row_width];
        if depth + 1 >= input.len()
            && depth <= max_depth
            && row[row_width - 1] == 1
            && node.best_terminal != NO_INDEX
        {
            matched.push((node_id, output.iter().collect()));
        }
        if depth >= max_depth || row.iter().copied().min().is_none_or(|minimum| minimum > 1) {
            return;
        }

        for offset in 0..node.arc_len {
            if *visited >= MAX_FUZZY_PREFIX_FRONTIER {
                return;
            }
            let Some(arc) = read_arc(
                self.bytes(),
                self.header,
                node.first_arc.saturating_add(u32::from(offset)),
            ) else {
                continue;
            };
            let Some(ch) = char::from_u32(arc.ch) else {
                continue;
            };
            let target_start = (depth + 1) * row_width;
            let row_is_live = {
                let (prior_rows, target_rows) = rows.split_at_mut(target_start);
                let target = &mut target_rows[..row_width];
                let previous = &prior_rows[row_start..row_start + row_width];
                let previous_previous = (depth > 0).then(|| {
                    let start = (depth - 1) * row_width;
                    &prior_rows[start..start + row_width]
                });
                next_damerau_row_into(
                    input,
                    ch,
                    previous,
                    previous_previous,
                    output.last().copied(),
                    target,
                );
                target
                    .iter()
                    .copied()
                    .min()
                    .is_some_and(|minimum| minimum <= 1)
            };
            if !row_is_live {
                continue;
            }
            output.push(ch);
            self.collect_one_edit_prefix_nodes(
                arc.child,
                input,
                max_depth,
                row_width,
                depth + 1,
                rows,
                output,
                visited,
                matched,
            );
            output.pop();
        }
    }

    fn decoded_completion_candidates(
        &self,
        prefix: &str,
        result_limit: usize,
        material_limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        let mut state_id = 0u32;
        for ch in prefix.chars() {
            let Some(child) = self.decoder_child(state_id, ch) else {
                return Vec::new();
            };
            state_id = child;
        }

        let prefix_len = prefix.chars().count();
        let max_len = prefix_len
            .saturating_add(MAX_DECODED_COMPLETION_SUFFIX_CHARS)
            .min(super::format::MAX_WORD_CHARS);
        let mut output = prefix.to_string();
        let mut visited = 0usize;
        let mut features = SurfaceFeatureAccumulator::default();
        visit_appended_surface_byte_atoms(prefix, 0, &mut |position, bytes| {
            features.push_atom(position, bytes);
        });
        let query_field = SurfaceFieldEncoder::encode(prefix);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        let mut candidates = Vec::new();
        self.collect_decoded_completions(
            state_id,
            prefix_len,
            prefix_len,
            max_len,
            material_limit.max(result_limit),
            &mut output,
            &mut visited,
            &mut features,
            &query_phase,
            &query_keys,
            &mut candidates,
        );
        sort_candidates(&mut candidates);
        candidates.truncate(result_limit);
        candidates
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    fn collect_decoded_completions(
        &self,
        state_id: u32,
        prefix_len: usize,
        current_len: usize,
        max_len: usize,
        limit: usize,
        output: &mut String,
        visited: &mut usize,
        features: &mut SurfaceFeatureAccumulator,
        query_phase: &[i8; super::format::PHASE_CELLS],
        query_keys: &[u64],
        candidates: &mut Vec<LexicalPhaseCandidate>,
    ) {
        if *visited >= MAX_DECODED_COMPLETION_VISITS || candidates.len() >= limit {
            return;
        }
        *visited += 1;
        let Some(state) = read_decoder_state(self.bytes(), self.header, state_id) else {
            return;
        };
        if state.is_final() && current_len > prefix_len {
            let checkpoint = features.checkpoint();
            visit_surface_boundary_atoms(output, &mut |position, bytes| {
                features.push_atom(position, bytes);
            });
            let (candidate_phase, atom_count) = features.phase_and_atom_count();
            let overlap = features.unique_overlap(query_keys);
            features.restore(checkpoint);
            let coherence = phase_coherence_milli(query_phase, &candidate_phase);
            let suffix_len = current_len.saturating_sub(prefix_len);
            candidates.push(LexicalPhaseCandidate {
                score: 240u32
                    .saturating_add(u32::from(coherence))
                    .saturating_add(overlap.min(24) as u32 * 32)
                    .saturating_sub(suffix_len as u32 * 12),
                word: output.clone(),
                l1_overlap: overlap,
                l2_overlap: usize::from(coherence) / 40,
                motif_overlap: atom_count as usize,
                prefix_match: true,
                rank: usize::MAX,
                phase_coherence_milli: coherence,
                reconstructed: true,
            });
        }
        if current_len >= max_len {
            return;
        }
        for offset in 0..state.arc_len {
            if *visited >= MAX_DECODED_COMPLETION_VISITS || candidates.len() >= limit {
                return;
            }
            let Some(arc) = read_decoder_arc(
                self.bytes(),
                self.header,
                state.first_arc.saturating_add(u32::from(offset)),
            ) else {
                continue;
            };
            let Some(ch) = char::from_u32(arc.ch) else {
                continue;
            };
            let output_byte_len = output.len();
            let checkpoint = features.checkpoint();
            output.push(ch);
            visit_appended_surface_byte_atoms(output, output_byte_len, &mut |position, bytes| {
                features.push_atom(position, bytes)
            });
            self.collect_decoded_completions(
                arc.child,
                prefix_len,
                current_len + 1,
                max_len,
                limit,
                output,
                visited,
                features,
                query_phase,
                query_keys,
                candidates,
            );
            output.truncate(output_byte_len);
            features.restore(checkpoint);
        }
    }

    #[cfg(test)]
    fn decoded_completion_candidates_rescan_for_test(
        &self,
        prefix: &str,
        result_limit: usize,
        material_limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        let mut state_id = 0u32;
        for ch in prefix.chars() {
            let Some(child) = self.decoder_child(state_id, ch) else {
                return Vec::new();
            };
            state_id = child;
        }
        let prefix_len = prefix.chars().count();
        let max_len = prefix_len
            .saturating_add(MAX_DECODED_COMPLETION_SUFFIX_CHARS)
            .min(super::format::MAX_WORD_CHARS);
        let mut output = prefix.to_string();
        let mut visited = 0usize;
        let mut surfaces = Vec::new();
        self.collect_decoded_completion_surfaces_for_test(
            state_id,
            prefix_len,
            prefix_len,
            max_len,
            material_limit.max(result_limit),
            &mut output,
            &mut visited,
            &mut surfaces,
        );

        let query_field = SurfaceFieldEncoder::encode(prefix);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        let mut candidates = surfaces
            .into_iter()
            .map(|(word, word_len)| {
                let suffix_len = word_len.saturating_sub(prefix_len);
                let (candidate_phase, atom_count, candidate_keys) =
                    super::format::surface_phase_and_atom_center_keys(&word);
                let coherence = phase_coherence_milli(&query_phase, &candidate_phase);
                let overlap = sorted_overlap(&query_keys, &candidate_keys);
                LexicalPhaseCandidate {
                    score: 240u32
                        .saturating_add(u32::from(coherence))
                        .saturating_add(overlap.min(24) as u32 * 32)
                        .saturating_sub(suffix_len as u32 * 12),
                    word,
                    l1_overlap: overlap,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: atom_count as usize,
                    prefix_match: true,
                    rank: usize::MAX,
                    phase_coherence_milli: coherence,
                    reconstructed: true,
                }
            })
            .collect::<Vec<_>>();
        sort_candidates(&mut candidates);
        candidates.truncate(result_limit);
        candidates
    }

    #[cfg(test)]
    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    fn collect_decoded_completion_surfaces_for_test(
        &self,
        state_id: u32,
        prefix_len: usize,
        current_len: usize,
        max_len: usize,
        limit: usize,
        output: &mut String,
        visited: &mut usize,
        surfaces: &mut Vec<(String, usize)>,
    ) {
        if *visited >= MAX_DECODED_COMPLETION_VISITS || surfaces.len() >= limit {
            return;
        }
        *visited += 1;
        let Some(state) = read_decoder_state(self.bytes(), self.header, state_id) else {
            return;
        };
        if state.is_final() && current_len > prefix_len {
            surfaces.push((output.clone(), current_len));
        }
        if current_len >= max_len {
            return;
        }
        for offset in 0..state.arc_len {
            if *visited >= MAX_DECODED_COMPLETION_VISITS || surfaces.len() >= limit {
                return;
            }
            let Some(arc) = read_decoder_arc(
                self.bytes(),
                self.header,
                state.first_arc.saturating_add(u32::from(offset)),
            ) else {
                continue;
            };
            let Some(ch) = char::from_u32(arc.ch) else {
                continue;
            };
            output.push(ch);
            self.collect_decoded_completion_surfaces_for_test(
                arc.child,
                prefix_len,
                current_len + 1,
                max_len,
                limit,
                output,
                visited,
                surfaces,
            );
            output.pop();
        }
    }

    fn reconstructed_surface_candidates(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        if limit == 0 || self.header.decoder_state_count == 0 {
            return Vec::new();
        }
        let candidates = self.reconstruction_cache.get(surface).unwrap_or_else(|| {
            let candidates = Arc::new(self.reconstruction_material(surface));
            self.reconstruction_cache
                .store(surface, Arc::clone(&candidates));
            candidates
        });
        candidates.iter().take(limit).cloned().collect()
    }

    fn reconstruction_material(&self, surface: &str) -> Vec<LexicalPhaseCandidate> {
        #[cfg(test)]
        let reconstruction_started = std::time::Instant::now();
        #[cfg(test)]
        self.reconstruction_evaluations
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let input = surface.chars().collect::<Vec<_>>();
        let max_edits = if input.len() >= 6 {
            MAX_DECODE_EDITS
        } else {
            2
        };
        let max_depth = input.len().saturating_add(max_edits as usize);
        let row_width = input.len() + 1;
        let mut rows = vec![u8::MAX; (max_depth + 1).saturating_mul(row_width)];
        for (column, value) in rows[..row_width].iter_mut().enumerate() {
            *value = column as u8;
        }
        let mut output = Vec::with_capacity(max_depth);
        let mut visited = 0usize;
        let mut completed = Vec::<(String, usize)>::new();
        self.collect_reconstructed_matches(
            0,
            &input,
            max_edits,
            max_depth,
            row_width,
            0,
            &mut rows,
            &mut output,
            &mut visited,
            &mut completed,
        );

        let query_field = SurfaceFieldEncoder::encode(surface);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        let mut candidates = completed
            .into_iter()
            .filter_map(|(word, distance)| {
                if word == surface {
                    return None;
                }
                let rank = self
                    .terminal_for_normalized_surface(&word)
                    .and_then(|terminal| read_terminal(self.bytes(), self.header, terminal))
                    .map_or(u32::MAX, |terminal| terminal.rank);
                let candidate_field = SurfaceFieldEncoder::encode(&word);
                let (candidate_phase, atom_count) = surface_phase(&candidate_field);
                let coherence = phase_coherence_milli(&query_phase, &candidate_phase);
                let candidate_keys = atom_center_keys(&candidate_field);
                let overlap = sorted_overlap(&query_keys, &candidate_keys);
                let prefix_match = word.starts_with(surface) || surface.starts_with(&word);
                let rank_boost = if rank == u32::MAX {
                    0
                } else {
                    corpus_rank_boost(rank).saturating_mul(2)
                };
                let score = 1_100u32
                    .saturating_add(u32::from(coherence))
                    .saturating_add(overlap.min(24) as u32 * 64)
                    .saturating_add(rank_boost)
                    .saturating_sub(distance as u32 * 240)
                    .saturating_add(if prefix_match { 120 } else { 0 });
                Some(LexicalPhaseCandidate {
                    word,
                    score,
                    l1_overlap: overlap,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: atom_count as usize,
                    prefix_match,
                    rank: if rank == u32::MAX {
                        usize::MAX
                    } else {
                        rank as usize
                    },
                    phase_coherence_milli: coherence,
                    reconstructed: true,
                })
            })
            .collect::<Vec<_>>();
        sort_candidates(&mut candidates);
        #[cfg(test)]
        self.reconstruction_material_us.fetch_add(
            reconstruction_started.elapsed().as_micros() as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
        candidates
    }

    fn prefixed_reconstructed_surface_candidates(
        &self,
        surface: &str,
        limit: usize,
    ) -> Vec<LexicalPhaseCandidate> {
        let mut candidates = Vec::new();
        let query_field = SurfaceFieldEncoder::encode(surface);
        let (query_phase, _) = surface_phase(&query_field);
        let query_keys = atom_center_keys(&query_field);
        for prefix in crate::russian_prefixes::derivational_prefixes() {
            let Some(base_surface) = surface.strip_prefix(prefix) else {
                continue;
            };
            if base_surface.chars().count() < 4 {
                continue;
            }
            let mut prefix_candidates = Vec::new();
            for base in self.reconstructed_surface_candidates(base_surface, limit.saturating_mul(2))
            {
                let word = format!("{prefix}{}", base.word);
                let distance = damerau_levenshtein(surface, &word);
                if distance > usize::from(MAX_DECODE_EDITS) {
                    continue;
                }
                let candidate_field = SurfaceFieldEncoder::encode(&word);
                let (candidate_phase, atom_count) = surface_phase(&candidate_field);
                let coherence = phase_coherence_milli(&query_phase, &candidate_phase);
                let candidate_keys = atom_center_keys(&candidate_field);
                let overlap = sorted_overlap(&query_keys, &candidate_keys);
                let rank_boost = if base.rank == usize::MAX {
                    0
                } else {
                    corpus_rank_boost(base.rank.min(u32::MAX as usize) as u32).saturating_mul(2)
                };
                let score = 1_100u32
                    .saturating_add(u32::from(coherence))
                    .saturating_add(overlap.min(24) as u32 * 64)
                    .saturating_add(rank_boost)
                    .saturating_sub(distance as u32 * 240);
                prefix_candidates.push(LexicalPhaseCandidate {
                    word,
                    score,
                    l1_overlap: overlap,
                    l2_overlap: usize::from(coherence) / 40,
                    motif_overlap: atom_count as usize,
                    prefix_match: false,
                    rank: base.rank,
                    phase_coherence_milli: coherence,
                    reconstructed: true,
                });
            }
            // Composition is a distinct operator path. A globally strong
            // reconstruction from another prefix must not erase the only
            // viable decoded continuation for this prefix before L2 can
            // compare the completed word centers.
            candidates.extend(reconstruction_lane_reserve(
                surface,
                &prefix_candidates,
                PREFIX_COMPOSITION_FRONTIER_PER_PREFIX,
                PREFIX_COMPOSITION_FRONTIER_PER_PREFIX,
            ));
        }
        sort_candidates(&mut candidates);
        candidates.truncate(limit);
        candidates
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    fn collect_reconstructed_matches(
        &self,
        state_id: u32,
        input: &[char],
        max_edits: u8,
        max_depth: usize,
        row_width: usize,
        depth: usize,
        rows: &mut [u8],
        output: &mut Vec<char>,
        visited: &mut usize,
        completed: &mut Vec<(String, usize)>,
    ) {
        if *visited >= MAX_DAFSA_VISITS {
            return;
        }
        *visited += 1;
        let Some(state) = read_decoder_state(self.bytes(), self.header, state_id) else {
            return;
        };
        let row_start = depth * row_width;
        let row = &rows[row_start..row_start + row_width];
        let distance = usize::from(row[row_width - 1]);
        if state.is_final() && distance <= max_edits as usize && !output.is_empty() {
            completed.push((output.iter().collect(), distance));
        }
        if depth >= max_depth
            || row
                .iter()
                .copied()
                .min()
                .is_none_or(|minimum| minimum > max_edits)
        {
            return;
        }

        for offset in 0..state.arc_len {
            if *visited >= MAX_DAFSA_VISITS {
                return;
            }
            let Some(arc) = read_decoder_arc(
                self.bytes(),
                self.header,
                state.first_arc.saturating_add(u32::from(offset)),
            ) else {
                continue;
            };
            let Some(ch) = char::from_u32(arc.ch) else {
                continue;
            };
            let target_start = (depth + 1) * row_width;
            let row_is_live = {
                let (prior_rows, target_rows) = rows.split_at_mut(target_start);
                let target = &mut target_rows[..row_width];
                let previous = &prior_rows[row_start..row_start + row_width];
                let previous_previous = (depth > 0).then(|| {
                    let start = (depth - 1) * row_width;
                    &prior_rows[start..start + row_width]
                });
                next_damerau_row_into(
                    input,
                    ch,
                    previous,
                    previous_previous,
                    output.last().copied(),
                    target,
                );
                target
                    .iter()
                    .copied()
                    .min()
                    .is_some_and(|minimum| minimum <= max_edits)
            };
            if !row_is_live {
                continue;
            }
            output.push(ch);
            self.collect_reconstructed_matches(
                arc.child,
                input,
                max_edits,
                max_depth,
                row_width,
                depth + 1,
                rows,
                output,
                visited,
                completed,
            );
            output.pop();
        }
    }

    fn decoder_contains_surface(&self, surface: &str) -> bool {
        let mut state_id = 0u32;
        for ch in surface.chars() {
            state_id = match self.decoder_child(state_id, ch) {
                Some(child) => child,
                None => return false,
            };
        }
        read_decoder_state(self.bytes(), self.header, state_id)
            .is_some_and(|state| state.is_final())
    }

    fn decoder_child(&self, state_id: u32, ch: char) -> Option<u32> {
        let state = read_decoder_state(self.bytes(), self.header, state_id)?;
        let mut low = 0usize;
        let mut high = state.arc_len as usize;
        while low < high {
            let mid = low + (high - low) / 2;
            let arc = read_decoder_arc(
                self.bytes(),
                self.header,
                state.first_arc.saturating_add(mid as u32),
            )?;
            match arc.ch.cmp(&(ch as u32)) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return Some(arc.child),
            }
        }
        None
    }

    fn bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    fn terminal_for_surface(&self, surface: &str) -> Option<u32> {
        let surface = normalize_surface(surface)?;
        self.terminal_for_normalized_surface(&surface)
    }

    fn terminal_for_normalized_surface(&self, surface: &str) -> Option<u32> {
        let node = self.node_for_normalized_surface(surface)?;
        let terminal = read_node(self.bytes(), self.header, node)?.terminal;
        (terminal != NO_INDEX).then_some(terminal)
    }

    fn node_for_normalized_surface(&self, surface: &str) -> Option<u32> {
        let mut node_id = 0u32;
        for ch in surface.chars() {
            node_id = self.child_for_char(node_id, ch)?;
        }
        Some(node_id)
    }

    fn child_for_char(&self, node_id: u32, ch: char) -> Option<u32> {
        let node = read_node(self.bytes(), self.header, node_id)?;
        let mut low = 0usize;
        let mut high = node.arc_len as usize;
        while low < high {
            let mid = low + (high - low) / 2;
            let arc = read_arc(
                self.bytes(),
                self.header,
                node.first_arc.saturating_add(mid as u32),
            )?;
            match arc.ch.cmp(&(ch as u32)) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return Some(arc.child),
            }
        }
        None
    }

    fn reconstruct_terminal(&self, terminal_id: u32) -> Option<String> {
        let terminal = read_terminal(self.bytes(), self.header, terminal_id)?;
        self.reconstruct_node_prefix(terminal.node)
    }

    fn reconstruct_node_prefix(&self, mut node_id: u32) -> Option<String> {
        let mut chars = Vec::with_capacity(super::format::MAX_WORD_CHARS);
        while node_id != 0 {
            let node = read_node(self.bytes(), self.header, node_id)?;
            chars.push(char::from_u32(node.incoming)?);
            node_id = node.parent;
            if chars.len() > super::format::MAX_WORD_CHARS {
                return None;
            }
        }
        chars.reverse();
        Some(chars.into_iter().collect())
    }

    fn center_by_key(&self, key: u64) -> Option<CenterRecord> {
        let index = self.center_index_by_key(key)?;
        read_center(self.bytes(), self.header, index)
    }

    fn center_index_by_key(&self, key: u64) -> Option<u32> {
        let (mut low, mut high) = if let Some(offsets) = &self.center_prefix_offsets {
            let prefix = center_prefix(key);
            (offsets[prefix], offsets[prefix + 1])
        } else {
            (0, self.header.center_count)
        };
        while low < high {
            let mid = low + (high - low) / 2;
            let center_key = read_center_key(self.bytes(), self.header, mid)?;
            match center_key.cmp(&key) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return Some(mid),
            }
        }
        None
    }

    fn terminal_rank(&self, terminal_id: u32) -> u32 {
        read_terminal(self.bytes(), self.header, terminal_id)
            .map(|terminal| terminal.rank)
            .unwrap_or(u32::MAX)
    }

    fn node_best_terminal_rank(&self, node_id: u32) -> u32 {
        read_node(self.bytes(), self.header, node_id)
            .map(|node| self.terminal_rank(node.best_terminal))
            .unwrap_or(u32::MAX)
    }

    fn push_frontier(&self, heap: &mut BinaryHeap<CompletionFrontier>, node: u32) {
        let Some(node_record) = read_node(self.bytes(), self.header, node) else {
            return;
        };
        if node_record.best_terminal == NO_INDEX {
            return;
        }
        heap.push(CompletionFrontier {
            node,
            best_terminal: node_record.best_terminal,
            best_rank: self.terminal_rank(node_record.best_terminal),
            terminal_only: false,
        });
    }

    fn push_terminal_frontier(&self, heap: &mut BinaryHeap<CompletionFrontier>, terminal: u32) {
        let Some(record) = read_terminal(self.bytes(), self.header, terminal) else {
            return;
        };
        heap.push(CompletionFrontier {
            node: record.node,
            best_terminal: terminal,
            best_rank: record.rank,
            terminal_only: true,
        });
    }

    fn partition_frontier(
        &self,
        heap: &mut BinaryHeap<CompletionFrontier>,
        root: u32,
        excluded_terminal: u32,
    ) {
        let Some(terminal) = read_terminal(self.bytes(), self.header, excluded_terminal) else {
            return;
        };
        let mut reverse_path = vec![terminal.node];
        let mut current = terminal.node;
        while current != root {
            let Some(node) = read_node(self.bytes(), self.header, current) else {
                return;
            };
            current = node.parent;
            reverse_path.push(current);
            if reverse_path.len() > super::format::MAX_WORD_CHARS + 1 {
                return;
            }
        }
        reverse_path.reverse();

        for (index, node_id) in reverse_path.iter().copied().enumerate() {
            let Some(node) = read_node(self.bytes(), self.header, node_id) else {
                continue;
            };
            if node.terminal != NO_INDEX && node.terminal != excluded_terminal {
                self.push_terminal_frontier(heap, node.terminal);
            }
            let path_child = reverse_path.get(index + 1).copied();
            for arc_offset in 0..node.arc_len {
                let Some(arc) = read_arc(
                    self.bytes(),
                    self.header,
                    node.first_arc.saturating_add(u32::from(arc_offset)),
                ) else {
                    continue;
                };
                if Some(arc.child) != path_child {
                    self.push_frontier(heap, arc.child);
                }
            }
        }
    }
}

/// Keeps a small independent decode lane alive through the final lattice cut.
/// Field postings describe local motif pressure, while decoder reconstruction
/// describes a complete attested surface. Neither is allowed to erase the
/// other before L2/L3 phase competition sees both alternatives.
fn reconstruction_lane_reserve(
    surface: &str,
    candidates: &[LexicalPhaseCandidate],
    limit: usize,
    max_reserve: usize,
) -> Vec<LexicalPhaseCandidate> {
    let input_len = surface.chars().count();
    let mut reserve = candidates
        .iter()
        .filter(|candidate| candidate.reconstructed)
        .map(|candidate| {
            // These values are immutable for this invocation. Computing them
            // inside the comparator repeats the same edit-distance work.
            (
                damerau_levenshtein(surface, &candidate.word),
                candidate.word.chars().count().abs_diff(input_len),
                candidate,
            )
        })
        .collect::<Vec<_>>();
    reserve.sort_by(
        |(left_distance, left_delta, left), (right_distance, right_delta, right)| {
            left_distance
                .cmp(right_distance)
                .then_with(|| right_delta.cmp(left_delta))
                .then_with(|| right.score.cmp(&left.score))
                .then_with(|| right.phase_coherence_milli.cmp(&left.phase_coherence_milli))
                .then_with(|| left.rank.cmp(&right.rank))
                .then_with(|| left.word.cmp(&right.word))
        },
    );
    let capacity = limit.min(max_reserve);
    let mut selected = Vec::with_capacity(capacity);
    let mut covered_distances = Vec::new();

    // Preserve one center from each edit-distance wave. Otherwise the many
    // cheap one-letter variants can erase a real two-letter restoration before
    // L2/L3 has a chance to compare complete lexical centers.
    for (distance, _, candidate) in &reserve {
        if !covered_distances.contains(distance) {
            covered_distances.push(*distance);
            selected.push((*candidate).clone());
            if selected.len() == capacity {
                return selected;
            }
        }
    }
    for (_, _, candidate) in reserve {
        if selected
            .iter()
            .any(|existing| existing.word == candidate.word)
        {
            continue;
        }
        selected.push(candidate.clone());
        if selected.len() == capacity {
            break;
        }
    }
    selected
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LexicalPhaseCounts {
    pub(crate) exact_center: bool,
    pub(crate) atom_count: usize,
    pub(crate) center_hits: usize,
}

#[cfg(any(test, feature = "research-tools"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LexicalPhaseReadout {
    pub(crate) exact_center: bool,
    pub(crate) atom_count: usize,
    pub(crate) center_hits: usize,
    pub(crate) phase_coherence_milli: u16,
}

fn next_damerau_row_into(
    input: &[char],
    ch: char,
    previous: &[u8],
    previous_previous: Option<&[u8]>,
    previous_char: Option<char>,
    row: &mut [u8],
) {
    row[0] = previous[0].saturating_add(1);
    for column in 1..=input.len() {
        let insertion = row[column - 1].saturating_add(1);
        let deletion = previous[column].saturating_add(1);
        let substitution = previous[column - 1].saturating_add(u8::from(input[column - 1] != ch));
        let mut value = insertion.min(deletion).min(substitution);
        if column > 1 && ch == input[column - 2] && previous_char == Some(input[column - 1]) {
            if let Some(previous_previous) = previous_previous {
                value = value.min(previous_previous[column - 2].saturating_add(1));
            }
        }
        row[column] = value;
    }
}

fn sorted_overlap(left: &[u64], right: &[u64]) -> usize {
    let mut left_index = 0usize;
    let mut right_index = 0usize;
    let mut overlap = 0usize;
    while left_index < left.len() && right_index < right.len() {
        match left[left_index].cmp(&right[right_index]) {
            Ordering::Less => left_index += 1,
            Ordering::Greater => right_index += 1,
            Ordering::Equal => {
                overlap += 1;
                left_index += 1;
                right_index += 1;
            }
        }
    }
    overlap
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CompletionFrontier {
    node: u32,
    best_terminal: u32,
    best_rank: u32,
    terminal_only: bool,
}

impl Ord for CompletionFrontier {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .best_rank
            .cmp(&self.best_rank)
            .then_with(|| other.terminal_only.cmp(&self.terminal_only))
            .then_with(|| other.best_terminal.cmp(&self.best_terminal))
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for CompletionFrontier {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn lexical_score(
    input_len: usize,
    word_len: usize,
    distance: usize,
    votes: u16,
    coherence: u16,
    rank: u32,
    prefix_match: bool,
) -> u32 {
    let distance_bonus = 1_200u32.saturating_sub(distance.min(4) as u32 * 280);
    let rank_bonus = corpus_rank_boost(rank);
    let prefix_bonus = if prefix_match { 240 } else { 0 };
    u32::from(votes)
        .saturating_mul(96)
        .saturating_add(u32::from(coherence))
        .saturating_add(distance_bonus)
        .saturating_add(rank_bonus)
        .saturating_add(prefix_bonus)
        .saturating_sub(input_len.abs_diff(word_len).min(16) as u32 * 24)
}

fn completion_score(rank: u32, support: u32, coherence: u16, generated: usize) -> u32 {
    corpus_rank_boost(rank)
        .saturating_add(u32::from(coherence))
        .saturating_add(support.min(128))
        .saturating_add(360)
        .saturating_sub(generated.min(16) as u32 * 10)
}

fn corpus_rank_boost(rank: u32) -> u32 {
    match rank {
        0..=999 => 640,
        1_000..=4_999 => 500,
        5_000..=19_999 => 340,
        20_000..=59_999 => 180,
        _ => 80,
    }
}

fn sort_candidates(candidates: &mut Vec<LexicalPhaseCandidate>) {
    candidates.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| right.phase_coherence_milli.cmp(&left.phase_coherence_milli))
            .then_with(|| right.l1_overlap.cmp(&left.l1_overlap))
            .then_with(|| left.rank.cmp(&right.rank))
            .then_with(|| left.word.cmp(&right.word))
    });
    let mut seen = HashSet::new();
    candidates.retain(|candidate| seen.insert(candidate.word.clone()));
}

enum ArtifactBytes {
    #[cfg(target_os = "linux")]
    Mapped(MappedFile),
    #[cfg_attr(
        all(not(test), not(feature = "research-tools")),
        expect(
            dead_code,
            reason = "Retained compatibility taxonomy; see build-boundary decision 2026-10-26"
        )
    )]
    Owned(Box<[u8]>),
}

impl ArtifactBytes {
    fn load(path: &Path) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            MappedFile::open(path).map(Self::Mapped)
        }
        #[cfg(not(target_os = "linux"))]
        {
            std::fs::read(path)
                .map(|bytes| Self::Owned(bytes.into_boxed_slice()))
                .map_err(|error| format!("{}: {error}", path.display()))
        }
    }

    fn as_slice(&self) -> &[u8] {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mapped(mapped) => mapped.as_slice(),
            Self::Owned(bytes) => bytes,
        }
    }

    fn is_mapped(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(self, Self::Mapped(_))
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    fn prefetch_all(&self) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mapped(mapped) => mapped.prefetch_all(),
            Self::Owned(bytes) => touch_pages(bytes),
        }
    }
}

fn touch_pages(bytes: &[u8]) {
    const PAGE_BYTES: usize = 4096;
    let mut checksum = 0_u8;
    for offset in (0..bytes.len()).step_by(PAGE_BYTES) {
        checksum ^= unsafe { std::ptr::read_volatile(bytes.as_ptr().add(offset)) };
    }
    if let Some(last) = bytes.last() {
        checksum ^= *last;
    }
    std::hint::black_box(checksum);
}

#[cfg(target_os = "linux")]
struct MappedFile {
    ptr: *mut libc::c_void,
    len: usize,
}

#[cfg(target_os = "linux")]
impl MappedFile {
    fn open(path: &Path) -> Result<Self, String> {
        use std::os::fd::AsRawFd;

        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let len = file
            .metadata()
            .map_err(|error| format!("{}: {error}", path.display()))?
            .len() as usize;
        if len == 0 {
            return Err(format!("{}: empty lexical phase artifact", path.display()));
        }
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!(
                "{}: mmap failed: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self { ptr, len })
    }

    fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
    }

    fn prefetch_all(&self) {
        unsafe {
            libc::madvise(self.ptr, self.len, libc::MADV_WILLNEED);
        }
        touch_pages(self.as_slice());
    }
}

#[cfg(target_os = "linux")]
unsafe impl Send for MappedFile {}
#[cfg(target_os = "linux")]
unsafe impl Sync for MappedFile {}

#[cfg(target_os = "linux")]
impl Drop for MappedFile {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.ptr, self.len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nanda_wave::lexical_phase::compiler::{compile_words, compile_words_with_training};

    fn memory() -> LexicalPhaseMemory {
        let bytes = compile_words([
            "загрузи",
            "загрузить",
            "выгрузи",
            "пункт",
            "пункты",
            "проверка",
            "проверить",
            "проверяем",
            "привет",
        ])
        .expect("fixture compiles");
        LexicalPhaseMemory::from_bytes(bytes).expect("fixture loads")
    }

    #[test]
    fn phase_counts_match_full_readout() {
        let bytes = compile_words(["и", "сссссс", "ёлка", "проверка-тест", "l'école", "κόσμος"])
            .expect("fixture compiles");
        let memory = LexicalPhaseMemory::from_bytes(bytes).expect("fixture loads");
        let repeated = SurfaceFieldEncoder::encode("сссссс");
        assert!(atom_center_keys(&repeated).len() < repeated.atoms().len() * 2);
        let exact = memory.phase_counts("сссссс");
        assert!(exact.exact_center && exact.center_hits > 0);
        assert!(!memory.phase_counts("ссссссс").exact_center);

        let limit = "𐐷".repeat(super::super::format::MAX_WORD_CHARS);
        let over_limit = format!("{limit}𐐷");
        for surface in [
            "",
            "  ",
            "и",
            " И  ",
            "сссссс",
            "ссссссс",
            " ЁЛКА  ",
            "проверка-тест",
            "l'ÉCOLE",
            "ΚΌΣΜΟΣ",
            "𐐏𐐷",
            "-",
            "'",
            "а1",
            "два слова",
            &limit,
            &over_limit,
        ] {
            let full = memory.phase_readout(surface);
            let expected = LexicalPhaseCounts {
                exact_center: full.exact_center,
                atom_count: full.atom_count,
                center_hits: full.center_hits,
            };
            assert_eq!(
                memory.phase_counts(surface),
                expected,
                "surface {surface:?}"
            );
        }
    }

    fn center_fixture(keys: &[u64]) -> LexicalPhaseMemory {
        use super::super::format::{
            checksum, put_u32, put_u64, CENTER_BYTES, HEADER_BYTES, MAGIC, VERSION,
        };

        let len = HEADER_BYTES + keys.len() * CENTER_BYTES;
        let mut bytes = vec![0; len];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        put_u32(&mut bytes, 8, VERSION);
        put_u32(&mut bytes, 12, HEADER_BYTES as u32);
        put_u64(&mut bytes, 16, len as u64);
        put_u32(&mut bytes, 36, keys.len() as u32);
        for field in [48, 56, 64, 72] {
            put_u64(&mut bytes, field, HEADER_BYTES as u64);
        }
        for field in [80, 116] {
            put_u64(&mut bytes, field, len as u64);
        }
        for (index, &key) in keys.iter().enumerate() {
            let offset = HEADER_BYTES + index * CENTER_BYTES;
            put_u64(&mut bytes, offset, key);
            put_u32(&mut bytes, offset + 8, index as u32);
        }
        let body_checksum = checksum(&bytes[HEADER_BYTES..]);
        put_u64(&mut bytes, 88, body_checksum);
        LexicalPhaseMemory::from_bytes(bytes).expect("center fixture loads")
    }

    #[test]
    fn center_prefix_search_returns_exact_records_and_misses() {
        let bucket_width = 1u64 << (u64::BITS - CENTER_PREFIX_BITS);
        let mut keys: Vec<_> = (0..CENTER_PREFIX_BUCKETS as u64 / 2)
            .flat_map(|bucket| {
                let start = 2 * bucket * bucket_width;
                [start, start + 2]
            })
            .collect();
        *keys.last_mut().unwrap() = u64::MAX;
        let memory = center_fixture(&keys);
        let offsets = memory.center_prefix_offsets.as_deref().unwrap();
        assert_eq!(offsets.len(), CENTER_PREFIX_BUCKETS + 1);
        assert_eq!(offsets.last().copied(), Some(keys.len() as u32));
        for (index, &key) in keys.iter().enumerate() {
            let record = read_center(memory.bytes(), memory.header, index as u32).unwrap();
            assert_eq!(memory.center_by_key(key), Some(record), "key {key:#018x}");
        }
        for key in [
            1,
            bucket_width - 1,
            bucket_width,
            bucket_width + 1,
            u64::MAX - 1,
        ] {
            assert_eq!(memory.center_by_key(key), None, "key {key:#018x}");
        }
    }

    #[test]
    fn center_prefix_search_keeps_legacy_behavior_on_unsuitable_keys() {
        let mut keys: Vec<_> = (0..CENTER_PREFIX_BUCKETS as u64).collect();
        let small = center_fixture(&keys[..keys.len() - 1]);
        assert!(small.center_prefix_offsets.is_none());
        assert_eq!(small.center_by_key(0).unwrap().posting_start, 0);

        let mid = keys.len() / 2;
        keys.swap(mid, mid + 1);
        let unordered = center_fixture(&keys);
        assert!(unordered.center_prefix_offsets.is_none());
        assert_eq!(
            unordered.center_by_key(keys[mid]).unwrap().posting_start,
            mid as u32
        );

        keys.swap(mid, mid + 1);
        keys[mid] = keys[mid - 1];
        let duplicate = center_fixture(&keys);
        assert!(duplicate.center_prefix_offsets.is_none());
        assert_eq!(
            duplicate.center_by_key(keys[mid]).unwrap().posting_start,
            mid as u32
        );
    }

    fn reconstruction_count(memory: &LexicalPhaseMemory) -> usize {
        memory
            .reconstruction_evaluations
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    fn reconstruction_us(memory: &LexicalPhaseMemory) -> u64 {
        memory
            .reconstruction_material_us
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    fn assert_reconstruction_cache_bounds(memory: &LexicalPhaseMemory) -> (usize, usize) {
        let cache = &memory.reconstruction_cache;
        let state = cache.state.lock().expect("cache is not poisoned");
        assert!(state.entries.len() <= cache.entry_limit);
        assert!(state.entries.capacity() <= RECONSTRUCTION_CACHE_ENTRY_LIMIT);
        assert!(state.payload_bytes <= cache.payload_limit);
        assert_eq!(
            state.payload_bytes,
            state
                .entries
                .iter()
                .map(|entry| entry.payload_bytes)
                .sum::<usize>()
        );
        let retained_allocations = state
            .entries
            .iter()
            .map(|entry| {
                entry.surface.capacity()
                    + entry.candidates.capacity() * std::mem::size_of::<LexicalPhaseCandidate>()
                    + entry
                        .candidates
                        .iter()
                        .map(|candidate| candidate.word.capacity())
                        .sum::<usize>()
            })
            .sum::<usize>();
        assert_eq!(state.payload_bytes, retained_allocations);
        assert_eq!(
            state
                .entries
                .iter()
                .map(|entry| entry.surface.as_str())
                .collect::<HashSet<_>>()
                .len(),
            state.entries.len()
        );
        (state.entries.len(), state.payload_bytes)
    }

    #[test]
    fn reconstruction_cache_eviction_keeps_held_material_and_reader_results() {
        let mut memory = memory();
        memory.reconstruction_cache =
            ReconstructionCache::new(2, RECONSTRUCTION_CACHE_PAYLOAD_LIMIT);
        let initial = memory.reconstructed_surface_candidates("прверка", usize::MAX);
        let held = memory
            .reconstruction_cache
            .get("прверка")
            .expect("stored material");
        for surface in ["загрзить", "пукнт"] {
            memory.reconstructed_surface_candidates(surface, usize::MAX);
            assert_reconstruction_cache_bounds(&memory);
        }
        assert!(memory.reconstruction_cache.get("прверка").is_none());
        assert_eq!(held.as_ref(), &initial);
        let before = reconstruction_count(&memory);
        assert_eq!(
            memory.reconstructed_surface_candidates("прверка", usize::MAX),
            initial
        );
        assert_eq!(reconstruction_count(&memory), before + 1);
        assert_eq!(held.as_ref(), &initial);
        assert_reconstruction_cache_bounds(&memory);

        let inventory = self::memory();
        inventory.reconstructed_surface_candidates("прверка", usize::MAX);
        let second = inventory.reconstructed_surface_candidates("загрзить", usize::MAX);
        let byte_limit = inventory
            .reconstruction_cache
            .state
            .lock()
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.payload_bytes)
            .max()
            .unwrap();
        let mut byte_limited = self::memory();
        byte_limited.reconstruction_cache = ReconstructionCache::new(16, byte_limit);
        assert_eq!(
            byte_limited.reconstructed_surface_candidates("прверка", usize::MAX),
            initial
        );
        let held_by_reader = byte_limited.reconstruction_cache.get("прверка").unwrap();
        assert_eq!(
            byte_limited.reconstructed_surface_candidates("загрзить", usize::MAX),
            second
        );
        assert!(byte_limited.reconstruction_cache.get("прверка").is_none());
        assert_eq!(assert_reconstruction_cache_bounds(&byte_limited).0, 1);
        assert_eq!(held_by_reader.as_ref(), &initial);
        let before = reconstruction_count(&byte_limited);
        assert_eq!(
            byte_limited.reconstructed_surface_candidates("прверка", usize::MAX),
            initial
        );
        assert_eq!(reconstruction_count(&byte_limited), before + 1);
        assert_eq!(assert_reconstruction_cache_bounds(&byte_limited).0, 1);
        assert_eq!(held_by_reader.as_ref(), &initial);
    }

    #[test]
    fn reconstruction_cache_oversized_and_poisoned_stores_preserve_readouts() {
        let oracle = memory();
        let expected = oracle.reconstructed_surface_candidates("прверка", usize::MAX);
        assert!(!expected.is_empty());
        let mut oversized = memory();
        oversized.reconstruction_cache = ReconstructionCache::new(2, 1);
        for limit in [usize::MAX, 1, 0, usize::MAX] {
            let actual = oversized.reconstructed_surface_candidates("прверка", limit);
            assert_eq!(
                actual,
                expected.iter().take(limit).cloned().collect::<Vec<_>>()
            );
            assert_eq!(assert_reconstruction_cache_bounds(&oversized), (0, 0));
        }
        assert_eq!(reconstruction_count(&oversized), 3);

        let poisoned = memory();
        assert_eq!(
            poisoned.reconstructed_surface_candidates("прверка", usize::MAX),
            expected
        );
        let before = reconstruction_count(&poisoned);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = poisoned.reconstruction_cache.state.lock().unwrap();
            panic!("poison only this fixture's cache");
        }));
        assert!(result.is_err());
        assert!(poisoned.reconstruction_cache.state.is_poisoned());
        assert_eq!(
            poisoned.reconstructed_surface_candidates("прверка", usize::MAX),
            expected
        );
        assert_eq!(reconstruction_count(&poisoned), before + 1);
    }

    #[test]
    fn reconstruction_cache_is_owned_by_its_immutable_package() {
        let first = memory();
        let second = LexicalPhaseMemory::from_bytes(compile_words(["проварка"]).unwrap()).unwrap();
        let first_material = first.reconstructed_surface_candidates("прверка", usize::MAX);
        let second_material = second.reconstructed_surface_candidates("прверка", usize::MAX);
        assert!(first_material
            .iter()
            .any(|candidate| candidate.word == "проверка"));
        assert!(second_material
            .iter()
            .any(|candidate| candidate.word == "проварка"));
        assert!(!second_material
            .iter()
            .any(|candidate| candidate.word == "проверка"));
        assert_eq!(
            first.reconstructed_surface_candidates("прверка", usize::MAX),
            first_material
        );
        assert_eq!(
            second.reconstructed_surface_candidates("прверка", usize::MAX),
            second_material
        );
        assert_eq!(reconstruction_count(&first), 1);
        assert_eq!(reconstruction_count(&second), 1);
    }

    #[test]
    fn concurrent_surface_readers_preserve_fields_during_reconstruction_eviction() {
        let oracle = memory();
        let expected = ["загрзить", "пукнт", "проврка"].map(|surface| {
            (
                surface,
                [1, 8, 48].map(|limit| (limit, oracle.surface_candidates(surface, limit))),
            )
        });
        let mut memory = memory();
        memory.reconstruction_cache =
            ReconstructionCache::new(2, RECONSTRUCTION_CACHE_PAYLOAD_LIMIT);
        memory.reconstructed_surface_candidates("прверка", usize::MAX);
        let held = memory
            .reconstruction_cache
            .get("прверка")
            .expect("stored material");
        let held_before = held.as_ref().clone();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let expected = &expected;
                let memory = &memory;
                scope.spawn(move || {
                    for _ in 0..2 {
                        for (surface, limits) in expected {
                            for (limit, expected) in limits {
                                assert_eq!(&memory.surface_candidates(surface, *limit), expected);
                                assert_reconstruction_cache_bounds(memory);
                            }
                        }
                    }
                });
            }
        });
        assert!(memory.reconstruction_cache.get("прверка").is_none());
        assert_eq!(held.as_ref(), &held_before);
        assert_reconstruction_cache_bounds(&memory);
    }

    #[test]
    fn decoder_reconstruction_work_is_shared_across_surface_limits() {
        let mut repeated_work = Vec::new();
        for surface in ["прверка", "загрзить", "перепрверка", "пукнт"]
        {
            let memory = memory();
            let initial = memory.surface_candidates(surface, 512);
            assert!(!initial.is_empty(), "fixture has reconstruction material");
            let first_count = reconstruction_count(&memory);
            assert!(first_count > 0);
            for limit in [256, 48, 16, 8, 1, 0, 256] {
                let candidates = memory.surface_candidates(surface, limit);
                assert!(candidates.len() <= limit);
            }
            assert_eq!(memory.surface_candidates(surface, 512), initial);
            let final_count = reconstruction_count(&memory);
            println!(
                "TD123_RECONSTRUCTION_WORK {}",
                serde_json::json!({
                    "surface": surface, "first_evaluations": first_count,
                    "final_evaluations": final_count,
                    "raw_material_us": reconstruction_us(&memory),
                }),
            );
            if final_count != first_count {
                repeated_work.push((surface, first_count, final_count));
            }
        }
        assert!(
            repeated_work.is_empty(),
            "immutable reconstruction repeated across caller limits: {repeated_work:?}"
        );
    }

    #[test]
    fn surface_readout_preserves_complete_fields_across_limits_and_damage_classes() {
        use sha2::{Digest, Sha256};

        let source = default_memory().expect("production lexical phase memory loads");
        let memory = LexicalPhaseMemory::load(&source.path).expect("isolated memory loads");
        println!(
            "TD123_RECONSTRUCTION_SOURCE {}",
            serde_json::json!({
                "sha256": crate::sha256_hex::encode(Sha256::digest(memory.bytes()).into()),
                "source_words": memory.stats().source_words,
            }),
        );
        let mut surfaces = Vec::new();
        for word in [
            "проверка",
            "загрузить",
            "пункт",
            "работает",
            "перспектива",
            "исправление",
        ] {
            let chars = word.chars().collect::<Vec<_>>();
            let middle = chars.len() / 2;
            surfaces.push(("clean", word.to_string()));
            let mut missing = chars.clone();
            missing.remove(middle);
            surfaces.push(("missing", missing.iter().collect::<String>()));
            let mut repeated = chars.clone();
            repeated.insert(middle, chars[middle]);
            surfaces.push(("repeated", repeated.iter().collect::<String>()));
            let mut transposed = chars;
            transposed.swap(middle, middle + 1);
            surfaces.push(("transposed", transposed.iter().collect::<String>()));
        }
        surfaces.extend([
            ("prefixed", "перепрверка".to_string()),
            ("unknown", "фжцщйъ".to_string()),
            ("short", "я".to_string()),
            ("non_cyrillic", "keyboard".to_string()),
        ]);

        for (class, surface) in surfaces {
            let mut initial = None;
            for limit in [512, 256, 48, 16, 8, 1, 0, 512] {
                let before_count = reconstruction_count(&memory);
                let before_us = reconstruction_us(&memory);
                let started = std::time::Instant::now();
                let candidates = memory.surface_candidates(&surface, limit);
                let elapsed_us = started.elapsed().as_micros();
                let (cache_entries, cache_payload_bytes) =
                    assert_reconstruction_cache_bounds(&memory);
                assert!(candidates.len() <= limit);
                if limit == 512 {
                    if let Some(expected) = &initial {
                        assert_eq!(&candidates, expected);
                    } else {
                        initial = Some(candidates.clone());
                    }
                }
                println!(
                    "TD123_RECONSTRUCTION_READOUT {}",
                    serde_json::json!({
                        "class": class, "surface": surface, "limit": limit,
                        "count": candidates.len(),
                        "sha256": crate::sha256_hex::encode(Sha256::digest(format!("{candidates:?}").as_bytes()).into()),
                        "elapsed_us": elapsed_us,
                        "raw_evaluations": reconstruction_count(&memory) - before_count,
                        "raw_material_us": reconstruction_us(&memory) - before_us,
                        "cache_entries": cache_entries,
                        "cache_payload_bytes": cache_payload_bytes,
                    }),
                );
            }
        }
    }

    #[test]
    fn graph_reconstructs_surface_without_raw_word_table() {
        let memory = memory();

        assert!(memory.contains_surface("проверка"));
        assert_eq!(memory.surface_rank("загрузи"), Some(0));
        assert!(!memory.stats().raw_word_table);
    }

    #[test]
    fn incremental_decoder_completion_preserves_full_candidate_field() {
        let memory = default_memory().expect("production lexical phase memory loads");
        let mut incremental_us = 0u128;
        let mut rescan_us = 0u128;

        for prefix in ["пол", "цел", "рас", "оста", "дост", "остан"] {
            let started = std::time::Instant::now();
            let expected = memory.decoded_completion_candidates_rescan_for_test(prefix, 96, 576);
            rescan_us = rescan_us.saturating_add(started.elapsed().as_micros());

            let started = std::time::Instant::now();
            let actual = memory.decoded_completion_candidates(prefix, 96, 576);
            incremental_us = incremental_us.saturating_add(started.elapsed().as_micros());

            assert_eq!(actual, expected, "prefix={prefix}");
        }

        eprintln!(
            "decoded completion parity: rescan_us={rescan_us} incremental_us={incremental_us}"
        );
    }

    #[test]
    fn phase_field_recovers_corrupted_surface() {
        let memory = memory();
        let candidates = memory.surface_candidates("звгрузи", 4);

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == "загрузи"),
            "candidates={candidates:?}"
        );
    }

    #[test]
    fn decoder_recovers_adjacent_transposition_as_typed_operator() {
        let memory = memory();
        let candidates = memory.adjacent_transposition_candidates("пукнт");

        assert_eq!(
            candidates
                .iter()
                .map(|candidate| candidate.word.as_str())
                .collect::<Vec<_>>(),
            vec!["пункт"]
        );
        assert!(memory.adjacent_transposition_candidates("пункт").is_empty());
    }

    #[test]
    fn grapheme_graph_completes_prefix() {
        let memory = memory();
        let candidates = memory.completion_candidates("пров", 4, 24);

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word.starts_with("провер")),
            "candidates={candidates:?}"
        );
    }

    #[test]
    fn hot_prefix_frontier_comes_from_terminal_graph_nodes() {
        let memory = memory();
        let frontier = memory.hot_prefix_frontier(&[2, 3], 16);

        assert!(
            frontier.iter().any(|prefix| prefix == "пр"),
            "frontier={frontier:?}"
        );
        assert!(
            frontier
                .iter()
                .all(|prefix| [2, 3].contains(&prefix.chars().count())),
            "frontier must expose prefix nodes, not a raw word table: {frontier:?}"
        );
    }

    #[test]
    fn decoder_reconstructs_training_form_absent_from_terminal_graph() {
        let base = ["проверка", "проверить", "загрузить"];
        let training = [
            "проверка",
            "проверить",
            "загрузить",
            "работает",
            "работаем",
            "работал",
            "работала",
            "работали",
        ];
        let bytes = compile_words_with_training(base, training).expect("artifact compiles");
        let memory = LexicalPhaseMemory::from_bytes(bytes).expect("artifact loads");

        assert!(!memory.contains_surface("работает"));
        let candidates = memory.surface_candidates("рабоатет", 12);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == "работает" && candidate.reconstructed),
            "candidates={candidates:?}"
        );
    }

    #[test]
    fn completion_retains_decoder_only_prefix_without_hot_terminal() {
        let bytes = compile_words_with_training(
            ["проверка", "загрузить"],
            ["проверка", "загрузить", "работает", "работаем"],
        )
        .expect("fixture compiles");
        let memory = LexicalPhaseMemory::from_bytes(bytes).expect("fixture loads");
        assert!(memory.node_for_normalized_surface("раб").is_none());
        assert!(!memory.contains_surface("работает"));
        assert!(memory.decoder_contains_surface("работает"));
        let candidates = memory.completion_candidates("раб", 12, 24);
        assert!(candidates
            .iter()
            .any(|candidate| candidate.word == "работает"
                && candidate.reconstructed
                && candidate.prefix_match));
        assert!(candidates
            .iter()
            .all(|candidate| candidate.word.starts_with("раб")));
        assert!(memory.completion_candidates("раб", 0, 24).is_empty());
        assert!(memory.completion_candidates("раб", 12, 0).is_empty());
        assert!(memory
            .completion_candidates("несуществующий", 12, 24)
            .is_empty());
    }

    #[test]
    fn reconstruction_lane_survives_field_frontier_cut() {
        let bytes =
            compile_words(["про", "при", "приз", "прим", "прям"]).expect("fixture compiles");
        let memory = LexicalPhaseMemory::from_bytes(bytes).expect("fixture loads");
        let candidates = memory.surface_candidates("прм", 4);

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == "прям" && candidate.reconstructed),
            "complete decoded surface must survive the bounded lattice: {candidates:?}"
        );
    }

    #[test]
    fn production_decoder_does_not_accept_dirty_probe_surfaces() {
        let memory = default_memory().expect("production lexical phase artifact loads");
        for dirty in ["пукнт", "звгрузи", "эсперемнт", "труссс", "поянл"]
        {
            assert!(
                !memory.decoder_contains_surface(dirty),
                "decoder accepted dirty probe as a training surface: {dirty:?}"
            );
        }
        assert!(memory.decoder_contains_surface("можем"));
        assert!(memory.decoder_contains_surface("понял"));
    }

    #[test]
    fn production_decoder_contains_generated_base_form_for_prefix_composition() {
        let memory = default_memory().expect("production lexical phase artifact loads");

        assert!(memory.decoder_contains_surface("подключаю"));
        assert!(memory.decoder_contains_surface("перезагрузки"));
        assert!(
            memory
                .completion_candidates("перезагрузк", 16, 96)
                .iter()
                .any(|candidate| candidate.word == "перезагрузки" && candidate.reconstructed),
            "decoded morphology must continue a lexical prefix"
        );
        let candidates = memory.surface_candidates("подлчаю", 64);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == "подключаю"),
            "candidates={candidates:?}"
        );

        let candidates = memory.surface_candidates("переподлчаю", 32);
        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.word == "переподключаю" && candidate.reconstructed),
            "candidates={candidates:?}"
        );
    }
}
