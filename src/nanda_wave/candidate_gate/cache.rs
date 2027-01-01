//! Bounded LRU cache for completed live readouts.
//!
//! This cache stores already-authorized display candidates. It has no access to
//! L2/L3/L4 scoring or `TransitionDecisionCore`, so a cache hit cannot invent
//! a new decision route.

use super::{
    LiveCompletionCandidate, LiveCompletionOrigin, LiveCompletionRequest, LiveCompletionScene,
};
use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::sync::{Mutex, OnceLock};

const LIVE_COMPLETION_CACHE_LIMIT: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LiveCompletionCacheKey {
    pub(super) identity: CacheIdentity,
    pub(super) scene: LiveCompletionScene,
    pub(super) plan: super::MaterialPlan,
    pub(super) context_tail: String,
    pub(super) partial: String,
    pub(super) max_suffix_chars: usize,
    pub(super) active_composition: bool,
    pub(super) allow_short_lexical: bool,
    pub(super) limit: usize,
}

impl LiveCompletionCacheKey {
    fn matches_russian_request(&self, request: &LiveCompletionRequest<'_>) -> bool {
        let Self {
            identity: _,
            scene,
            plan,
            context_tail,
            partial,
            max_suffix_chars,
            active_composition,
            allow_short_lexical,
            limit,
        } = self;
        *scene == LiveCompletionScene::General
            && *plan == super::MaterialPlan::RussianSuffix
            && context_tail.as_str() == request.context_prefix
            && partial.as_str() == request.partial
            && *max_suffix_chars == request.max_suffix_chars
            && *active_composition == request.active_composition
            && *allow_short_lexical == request.allow_short_lexical
            && *limit == request.limit
    }

    fn matches_at_prefix(&self, key: &Self, prefix: &str) -> bool {
        let Self {
            identity,
            scene,
            plan,
            context_tail,
            partial,
            max_suffix_chars,
            active_composition,
            allow_short_lexical,
            limit,
        } = self;
        *identity == key.identity
            && *scene == key.scene
            && *plan == key.plan
            && context_tail == &key.context_tail
            && partial == prefix
            && *max_suffix_chars == key.max_suffix_chars
            && *active_composition == key.active_composition
            && *allow_short_lexical == key.allow_short_lexical
            && *limit == key.limit
    }
}

#[derive(Debug, Clone)]
struct LiveCompletionCacheEntry {
    key: LiveCompletionCacheKey,
    candidates: Vec<LiveCompletionCandidate>,
    without_personal_evidence: bool,
}

/// Material dependencies, independent of the client's publication authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CacheIdentity {
    material_generation: u64,
    revision: u64,
}

#[derive(Default)]
struct LiveCompletionCache {
    revision: u64,
    last_origin: u64,
    entries: VecDeque<LiveCompletionCacheEntry>,
}

impl LiveCompletionCache {
    fn clear(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.entries.clear();
    }

    fn get(&mut self, key: &LiveCompletionCacheKey) -> Option<Vec<LiveCompletionCandidate>> {
        if key.identity.revision != self.revision {
            return None;
        }
        let index = self.entries.iter().position(|entry| &entry.key == key)?;
        let entry = self.entries.remove(index)?;
        let candidates = entry.candidates.clone();
        self.entries.push_back(entry);
        Some(candidates)
    }

    fn head_matches(
        &self,
        key: &LiveCompletionCacheKey,
        prefix: &str,
        expected: &str,
    ) -> Option<bool> {
        if key.identity.revision != self.revision {
            return None;
        }
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.key.matches_at_prefix(key, prefix))?;
        Some(
            entry
                .candidates
                .first()
                .is_some_and(|candidate| candidate.surface == expected),
        )
    }

    fn completed_pair(
        &self,
        request: &LiveCompletionRequest<'_>,
        previous: &str,
        shown_origin: LiveCompletionOrigin,
        current_origin: LiveCompletionOrigin,
        material_generation: u64,
    ) -> Option<(&[LiveCompletionCandidate], &[LiveCompletionCandidate])> {
        let entry_for = |origin| {
            self.entries.iter().find(|entry| {
                entry
                    .candidates
                    .first()
                    .and_then(LiveCompletionCandidate::completion_origin)
                    == Some(origin)
            })
        };
        let current = entry_for(current_origin)?;
        let prior = entry_for(shown_origin)?;
        let identity = CacheIdentity {
            material_generation,
            revision: self.revision,
        };
        (current.key.identity == identity
            && current.key.matches_russian_request(request)
            && prior.key.matches_at_prefix(&current.key, previous)
            && prior.without_personal_evidence
            && current.without_personal_evidence)
            .then_some((&prior.candidates[..], &current.candidates[..]))
    }

    fn allocate_origin(&mut self) -> Option<LiveCompletionOrigin> {
        let next = self.last_origin.checked_add(1).and_then(NonZeroU64::new)?;
        self.last_origin = next.get();
        Some(LiveCompletionOrigin(next))
    }

    fn store(
        &mut self,
        key: LiveCompletionCacheKey,
        candidates: &mut [LiveCompletionCandidate],
        without_personal_evidence: bool,
    ) {
        if key.identity.revision != self.revision {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry.key == key) {
            self.entries.remove(index);
        }
        if let Some(head) = candidates.first_mut() {
            head.completion_origin = if without_personal_evidence
                && key.scene == LiveCompletionScene::General
                && key.plan == super::MaterialPlan::RussianSuffix
                && !head.replacement
                && head.source == "V10L22Completion"
            {
                self.allocate_origin()
            } else {
                None
            };
        }
        self.entries.push_back(LiveCompletionCacheEntry {
            key,
            candidates: candidates.to_vec(),
            without_personal_evidence,
        });
        while self.entries.len() > LIVE_COMPLETION_CACHE_LIMIT {
            self.entries.pop_front();
        }
    }
}

pub(super) fn identity() -> Option<CacheIdentity> {
    // Never acquire a dependency lock while holding the readout-cache mutex.
    let material_generation = super::super::l2_field::candidate_material_generation();
    let revision = live_completion_cache().lock().ok()?.revision;
    Some(CacheIdentity {
        material_generation,
        revision,
    })
}

pub(super) fn identity_is_current(expected: CacheIdentity) -> bool {
    identity() == Some(expected)
        && super::super::l2_field::candidate_material_generation() == expected.material_generation
}

pub(super) fn get(key: &LiveCompletionCacheKey) -> Option<Vec<LiveCompletionCandidate>> {
    if !identity_is_current(key.identity) {
        return None;
    }
    let candidates = live_completion_cache().lock().ok()?.get(key)?;
    identity_is_current(key.identity).then_some(candidates)
}

/// Compare a settled head without copying the list or changing eviction order.
pub(super) fn head_matches(
    key: &LiveCompletionCacheKey,
    prefix: &str,
    expected: &str,
) -> Option<bool> {
    if !identity_is_current(key.identity) {
        return None;
    }
    let matches = live_completion_cache()
        .lock()
        .ok()?
        .head_matches(key, prefix, expected)?;
    identity_is_current(key.identity).then_some(matches)
}

/// Read one unchanged pair under the same usage revision and material generation.
/// The callback only copies or validates settled material.
pub(super) fn try_with_completed_pair<R>(
    request: &LiveCompletionRequest<'_>,
    previous: &str,
    shown_origin: LiveCompletionOrigin,
    current_origin: LiveCompletionOrigin,
    read: impl FnOnce(&[LiveCompletionCandidate], &[LiveCompletionCandidate]) -> R,
) -> Option<R> {
    super::super::usage_prior::try_with_ready_live_usage(|| {
        super::super::l2_field::try_with_candidate_material_generation(|material_generation| {
            try_with_pair(
                CACHE.get()?,
                request,
                previous,
                shown_origin,
                current_origin,
                material_generation,
                read,
            )
        })
    })
}

fn try_with_pair<R>(
    cache: &Mutex<LiveCompletionCache>,
    request: &LiveCompletionRequest<'_>,
    previous: &str,
    shown_origin: LiveCompletionOrigin,
    current_origin: LiveCompletionOrigin,
    material_generation: u64,
    read: impl FnOnce(&[LiveCompletionCandidate], &[LiveCompletionCandidate]) -> R,
) -> Option<R> {
    let cache = cache.try_lock().ok()?;
    let (prior, current) = cache.completed_pair(
        request,
        previous,
        shown_origin,
        current_origin,
        material_generation,
    )?;
    Some(read(prior, current))
}

pub(super) fn store(
    key: LiveCompletionCacheKey,
    candidates: &mut [LiveCompletionCandidate],
    without_personal_evidence: bool,
) {
    if !identity_is_current(key.identity) {
        return;
    }
    if let Ok(mut cache) = live_completion_cache().lock() {
        cache.store(key, candidates, without_personal_evidence);
    }
}

pub(super) fn clear() {
    if let Ok(mut cache) = live_completion_cache().lock() {
        cache.clear();
    }
}

static CACHE: OnceLock<Mutex<LiveCompletionCache>> = OnceLock::new();

fn live_completion_cache() -> &'static Mutex<LiveCompletionCache> {
    CACHE.get_or_init(|| Mutex::new(LiveCompletionCache::default()))
}

#[cfg(test)]
pub(super) fn revision_for_tests() -> u64 {
    live_completion_cache().lock().unwrap().revision
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> LiveCompletionCacheKey {
        LiveCompletionCacheKey {
            identity: identity().unwrap(),
            scene: LiveCompletionScene::General,
            plan: super::super::MaterialPlan::RussianSuffix,
            context_tail: String::new(),
            partial: "про".into(),
            max_suffix_chars: 16,
            active_composition: true,
            allow_short_lexical: true,
            limit: 12,
        }
    }

    #[test]
    fn terminal_scene_cache_is_disjoint_from_general_scene() {
        let general = key();
        let mut terminal = general.clone();
        terminal.scene = LiveCompletionScene::Terminal;
        let mut cache = LiveCompletionCache {
            revision: general.identity.revision,
            ..LiveCompletionCache::default()
        };
        cache.store(general.clone(), &mut [], false);
        assert!(cache.get(&terminal).is_none());
        assert_eq!(cache.get(&general), Some(Vec::new()));
        cache.entries.clear();
        cache.store(terminal.clone(), &mut [], false);
        assert!(cache.get(&general).is_none());
        assert_eq!(cache.get(&terminal), Some(Vec::new()));
    }

    #[test]
    fn replay_heads_observe_the_same_context_and_usage_revision() {
        let baseline = key();
        let mut cache = LiveCompletionCache {
            revision: baseline.identity.revision,
            ..LiveCompletionCache::default()
        };
        let row = |surface: &str| LiveCompletionCandidate {
            surface: surface.into(),
            suffix: surface[baseline.partial.len()..].into(),
            replacement: false,
            score: 0.6,
            source: "V10L22Completion",
            rank_score: 0.6,
            completion_origin: None,
        };
        cache.store(baseline.clone(), &mut [row("проём")], false);

        let mut unrelated = baseline.clone();
        unrelated.context_tail = "и ".into();
        assert_eq!(cache.head_matches(&unrelated, "про", "проём"), None);
        cache.store(unrelated.clone(), &mut [row("против")], false);
        assert_eq!(cache.head_matches(&baseline, "про", "проём"), Some(true));
        let mut longer = baseline.clone();
        longer.partial = "проё".into();
        assert_eq!(cache.head_matches(&longer, "про", "проём"), Some(true));
        assert_eq!(cache.head_matches(&longer, "проё", "проём"), None);

        let mut other_window = longer.clone();
        other_window.context_tail = "он ".into();
        assert_eq!(cache.head_matches(&other_window, "про", "проём"), None);
        let mut stale_material = longer.clone();
        stale_material.identity.material_generation =
            stale_material.identity.material_generation.wrapping_add(1);
        assert_eq!(cache.head_matches(&stale_material, "про", "проём"), None);
        assert_eq!(cache.entries.back().unwrap().key, unrelated);

        cache.clear();
        let mut other_profile = baseline.clone();
        other_profile.identity.revision = cache.revision;
        cache.store(other_profile.clone(), &mut [row("против")], false);
        assert_eq!(cache.head_matches(&baseline, "про", "проём"), None);
        assert_eq!(
            cache.head_matches(&other_profile, "про", "проём"),
            Some(false)
        );

        cache.clear();
        let mut next = other_profile.clone();
        next.identity.revision = cache.revision;
        cache.store(next.clone(), &mut [row("проём")], false);
        assert_eq!(cache.head_matches(&other_profile, "про", "против"), None);
        assert_eq!(cache.head_matches(&next, "про", "проём"), Some(true));
    }

    fn noun_row(prefix: &str) -> LiveCompletionCandidate {
        let surface = "проезд";
        LiveCompletionCandidate {
            surface: surface.into(),
            suffix: surface.strip_prefix(prefix).unwrap().into(),
            replacement: false,
            score: 1.0,
            source: "V10L22Completion",
            rank_score: 1.0,
            completion_origin: None,
        }
    }

    fn request(partial: &str) -> LiveCompletionRequest<'_> {
        LiveCompletionRequest {
            context_prefix: "вижу план ",
            partial,
            max_suffix_chars: 16,
            active_composition: true,
            allow_short_lexical: true,
            limit: 12,
        }
    }

    fn recorded_pair() -> (
        LiveCompletionCache,
        LiveCompletionCacheKey,
        LiveCompletionCacheKey,
    ) {
        let mut earlier = key();
        earlier.context_tail = request("прое").context_prefix.to_owned();
        let mut current = earlier.clone();
        current.partial.push('е');
        let mut cache = LiveCompletionCache {
            revision: earlier.identity.revision,
            ..LiveCompletionCache::default()
        };
        cache.store(earlier.clone(), &mut [noun_row(&earlier.partial)], true);
        cache.store(current.clone(), &mut [noun_row(&current.partial)], true);
        (cache, earlier, current)
    }

    fn leader_origin(
        cache: &LiveCompletionCache,
        key: &LiveCompletionCacheKey,
    ) -> LiveCompletionOrigin {
        cache
            .entries
            .iter()
            .find(|entry| &entry.key == key)
            .unwrap()
            .candidates[0]
            .completion_origin()
            .unwrap()
    }

    #[test]
    fn td666_provenance_matches_full_context_and_both_cached_leaders() {
        let (mut cache, earlier, current) = recorded_pair();
        let request = request(&current.partial);
        let shown = leader_origin(&cache, &earlier);
        let now = leader_origin(&cache, &current);
        let generation = earlier.identity.material_generation;
        assert!(cache
            .completed_pair(&request, &earlier.partial, shown, now, generation)
            .is_some());
        assert_eq!(
            cache.get(&earlier).unwrap()[0].completion_origin(),
            Some(shown)
        );
        let ordered = cache
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect::<Vec<_>>();
        let mut shifted = request.clone();
        shifted.context_prefix = "помню план ";
        assert!(cache
            .completed_pair(&shifted, &earlier.partial, shown, now, generation)
            .is_none());
        let mut changed_limit = request.clone();
        changed_limit.limit -= 1;
        assert!(cache
            .completed_pair(&changed_limit, &earlier.partial, shown, now, generation)
            .is_none());
        assert!(cache
            .completed_pair(
                &request,
                &earlier.partial,
                shown,
                now,
                generation.wrapping_add(1)
            )
            .is_none());
        assert!(cache
            .completed_pair(&request, &earlier.partial, now, shown, generation)
            .is_none());
        assert!(cache
            .entries
            .iter()
            .map(|entry| &entry.key)
            .eq(ordered.iter()));

        let mut other_prior = earlier.clone();
        other_prior.context_tail = shifted.context_prefix.to_owned();
        cache.store(
            other_prior.clone(),
            &mut [noun_row(&other_prior.partial)],
            true,
        );
        let other_shown = leader_origin(&cache, &other_prior);
        assert!(cache
            .completed_pair(&request, &earlier.partial, other_shown, now, generation)
            .is_none());
    }

    #[test]
    fn td666_provenance_cannot_follow_identical_overwritten_or_repopulated_material() {
        let (mut cache, mut earlier, mut current) = recorded_pair();
        let request = request(&current.partial);
        let shown = leader_origin(&cache, &earlier);
        let now = leader_origin(&cache, &current);
        let generation = earlier.identity.material_generation;

        let old_leader = cache.get(&earlier).unwrap().remove(0);
        let mut replacement = [noun_row(&earlier.partial), noun_row(&earlier.partial)];
        cache.store(earlier.clone(), &mut replacement, true);
        let new_shown = replacement[0].completion_origin().unwrap();
        assert_eq!(replacement[1].completion_origin(), None);
        assert_ne!(shown, new_shown);
        assert_eq!(old_leader, replacement[0]);
        assert_eq!(format!("{old_leader:?}"), format!("{:?}", replacement[0]));
        // A cloned native row keeps provenance, despite its unchanged public
        // spelling, scores and display order.
        assert_eq!(old_leader.clone().completion_origin(), Some(shown));
        assert_eq!(replacement[0].clone().completion_origin(), Some(new_shown));
        assert!(cache
            .completed_pair(&request, &earlier.partial, shown, now, generation)
            .is_none());

        cache.store(current.clone(), &mut [noun_row(&current.partial)], true);
        assert!(cache
            .completed_pair(&request, &earlier.partial, new_shown, now, generation)
            .is_none());
        let new_now = leader_origin(&cache, &current);
        cache.clear();
        earlier.identity.revision = cache.revision;
        current.identity.revision = cache.revision;
        cache.store(earlier.clone(), &mut [noun_row(&earlier.partial)], true);
        cache.store(current.clone(), &mut [noun_row(&current.partial)], true);
        assert!(cache
            .completed_pair(&request, &earlier.partial, new_shown, new_now, generation)
            .is_none());

        let mut adapted = [noun_row(&earlier.partial)];
        cache.store(earlier, &mut adapted, false);
        assert_eq!(adapted[0].completion_origin(), None);
    }

    #[test]
    fn td666_pair_reads_decline_on_a_busy_or_poisoned_cache() {
        let (cache, earlier, current) = recorded_pair();
        let shown = leader_origin(&cache, &earlier);
        let now = leader_origin(&cache, &current);
        let request = request(&current.partial);
        let cache = Mutex::new(cache);
        let read = || {
            try_with_pair(
                &cache,
                &request,
                &earlier.partial,
                shown,
                now,
                earlier.identity.material_generation,
                |_, _| (),
            )
        };
        assert_eq!(read(), Some(()));
        {
            let _guard = cache.lock().unwrap();
            assert_eq!(read(), None);
        }
        assert!(std::panic::catch_unwind(|| {
            let _guard = cache.lock().unwrap();
            panic!("intentional completed cache poison");
        })
        .is_err());
        assert_eq!(read(), None);
    }

    #[test]
    fn inflight_completed_readout_cannot_repopulate_after_clear() {
        let before = key();
        store(before.clone(), &mut [], false);
        assert_eq!(get(&before), Some(Vec::new()));
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (resume_tx, resume_rx) = std::sync::mpsc::channel();
        let stale = before.clone();
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            resume_rx.recv().unwrap();
            store(stale.clone(), &mut [], false);
            assert!(!identity_is_current(stale.identity));
        });
        started_rx.recv().unwrap();
        clear();
        let after = key();
        assert_ne!(after.identity, before.identity);
        store(after.clone(), &mut [], false);
        resume_tx.send(()).unwrap();
        worker.join().unwrap();
        assert_eq!(get(&before), None);
        assert_eq!(get(&after), Some(Vec::new()));
    }

    #[test]
    fn material_generation_is_part_of_completed_readout_identity() {
        let current = key();
        store(current.clone(), &mut [], false);
        let mut stale = current.clone();
        stale.identity.material_generation = stale.identity.material_generation.wrapping_sub(1);
        assert!(!identity_is_current(stale.identity));
        assert_eq!(get(&stale), None);
        store(stale.clone(), &mut [], false);
        assert_eq!(get(&stale), None);
        assert_eq!(get(&current), Some(Vec::new()));
    }
}
