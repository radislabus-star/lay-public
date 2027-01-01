//! E12prefer ranks only the final native suffix list.

use super::cache::{self, LiveCompletionCacheKey};
use super::{
    evaluate_native, LiveCompletionRequest, LiveCompletionScene, MaterialPlan,
    SelectedLiveCompletion,
};
use crate::nanda_wave::{
    context_phase,
    prefix_crystal::SpellingSums,
    usage_prior::{UsageHotReadout, UsagePriorSnapshot},
};
use std::borrow::Cow;

mod e11bare;
mod formgate;

use e11bare::e11_proposal;
pub(crate) use e11bare::warm_up as warm_up_e11bare;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Unavailable {
    /// This process has no active model for this material generation.
    Disabled,
    /// The observation could not be resolved with the available material.
    Pending,
}

/// Ranks in place. Pending leaves a provisional native result for this call.
pub(super) fn rank(
    request: &LiveCompletionRequest<'_>,
    key: &LiveCompletionCacheKey,
    usage: &UsagePriorSnapshot,
    personal_evidence: bool,
    native: &mut [SelectedLiveCompletion],
    spelling: Option<&SpellingSums<'_>>,
) -> Result<(), Unavailable> {
    let proposal = match proposal(
        request,
        key,
        personal_evidence,
        native,
        |head| cached_previous_matches(key, head),
        |query| {
            e11_proposal(
                query,
                native.iter().skip(1).map(|row| row.surface.as_str()),
                spelling,
            )
        },
    ) {
        Err(Unavailable::Disabled) => return Ok(()),
        result => result?,
    };
    let Some(proposal) = proposal else {
        return Ok(());
    };

    let mut resolved = true;
    let index = formgate::decide(
        native,
        &key.partial,
        Some(&proposal.surface),
        |leader| {
            let previous = proposal
                .cached_previous
                .or_else(|| previous_matches(request, key, usage, leader));
            resolved = previous.is_some();
            previous
        },
        ordinary_completion,
    );
    if let Some(index) = index {
        native[..=index].rotate_right(1);
    }
    resolved.then_some(()).ok_or(Unavailable::Pending)
}

/// Personal evidence may change rank or admission before the display list
/// is selected. Keep the native decision even if that candidate was removed.
pub(super) fn has_personal_evidence(read: UsageHotReadout) -> bool {
    read.word_prior != 0.0
        || read.context_prior != 0.0
        || read.accepted_count != 0
        || read.rejected_prior != 0.0
        || read.context_rejected != 0.0
        || read.rejected_count != 0
        || read.transition.attraction != 0.0
        || read.transition.repulsion != 0.0
        || read.transition.attract_count != 0
        || read.transition.repel_count != 0
        || read.transition.state_specific
}

fn ordinary_completion(candidate: &SelectedLiveCompletion) -> Option<&str> {
    (!candidate.replacement && candidate.source == "V10L22Completion")
        .then_some(candidate.surface.as_str())
}

fn may_use_e11(
    request: &LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    plan: MaterialPlan,
    partial: &str,
) -> bool {
    scene == LiveCompletionScene::General
        && plan == MaterialPlan::RussianSuffix
        && request.active_composition
        && request.allow_short_lexical
        && request.limit >= 2
        && request.max_suffix_chars > 0
        && LiveCompletionRequest::uses_russian_dictionary(partial)
}

pub(super) fn initialization_pending(
    request: &LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    plan: MaterialPlan,
) -> bool {
    may_use_e11(request, scene, plan, request.partial) && !e11bare::initialization_finished()
}

struct Proposal {
    surface: String,
    cached_previous: Option<bool>,
}

fn proposal(
    request: &LiveCompletionRequest<'_>,
    key: &LiveCompletionCacheKey,
    personal_evidence: bool,
    native: &[SelectedLiveCompletion],
    read_previous: impl FnOnce(&str) -> Option<bool>,
    read: impl FnOnce(&LiveCompletionRequest<'_>) -> Result<Option<String>, Unavailable>,
) -> Result<Option<Proposal>, Unavailable> {
    if !may_use_e11(request, key.scene, key.plan, &key.partial)
        || native.len() < 2
        || personal_evidence
        || native.iter().any(|entry| {
            entry.suffix.is_empty()
                || !entry.suffix.chars().all(|letter| {
                    crate::keyboard::is_cyrillic_letter(letter) && letter.is_lowercase()
                })
                || ordinary_completion(entry)
                    .and_then(|word| word.strip_prefix(key.partial.as_str()))
                    != Some(entry.suffix.as_str())
        })
    {
        return Ok(None);
    }

    let cached_previous = read_previous(&native[0].surface);
    if cached_previous == Some(true) {
        return Ok(None);
    }
    let surface = if request.partial == key.partial {
        read(request)?
    } else {
        read(&LiveCompletionRequest {
            partial: &key.partial,
            ..*request
        })?
    };
    Ok(surface.map(|surface| Proposal {
        surface,
        cached_previous,
    }))
}

enum Previous {
    Known(bool),
    /// The earlier step must match the native head; invert if this
    /// step's alternate, rather than its native head, is being checked.
    Depends {
        native_head: String,
        invert: bool,
    },
}

fn cached_previous_matches(key: &LiveCompletionCacheKey, leader: &str) -> Option<bool> {
    let (end, _) = key.partial.char_indices().next_back()?;
    if end == 0 {
        return Some(false);
    }
    cache::head_matches(key, &key.partial[..end], leader)
}

fn previous_matches(
    request: &LiveCompletionRequest<'_>,
    key: &LiveCompletionCacheKey,
    usage: &UsagePriorSnapshot,
    leader: &str,
) -> Option<bool> {
    let mut replay_key = None;
    let mut memory = None;
    // Each step is already a cache miss, as reported by the proposal that
    // needs it. Reconstruct the step under the original material identity.
    resolve_previous(&key.partial, leader, |prefix, expected| {
        if !cache::identity_is_current(key.identity) {
            return None;
        }
        if memory.is_none() {
            memory = context_phase::ready_default_memory_snapshot();
        }
        let snapshot = memory.as_ref()?.package();
        let replay_key = replay_key.get_or_insert_with(|| key.clone());
        replay_key.partial.clear();
        replay_key.partial.push_str(prefix);
        let query = LiveCompletionRequest {
            partial: prefix,
            ..*request
        };
        // Reuse spelling sums only between the two reads for this replayed prefix.
        let mut spelling = (query.max_suffix_chars == 16 && !query.context_prefix.is_empty())
            .then(|| SpellingSums::new(prefix, query.max_suffix_chars));
        let native = evaluate_native(&query, replay_key, usage, Some(snapshot), spelling.as_mut());
        if !native.cacheable || !cache::identity_is_current(key.identity) {
            return None;
        }
        compare_previous(
            &query,
            replay_key,
            native.personal_evidence,
            &native.selected,
            expected,
            spelling.as_ref(),
        )
    })
}

fn resolve_previous(
    mut prefix: &str,
    leader: &str,
    mut read: impl FnMut(&str, &str) -> Option<Previous>,
) -> Option<bool> {
    let mut expected = Cow::Borrowed(leader);
    let mut invert = false;
    while let Some((last, _)) = prefix.char_indices().next_back() {
        prefix = &prefix[..last];
        if prefix.is_empty() {
            break;
        }
        match read(prefix, expected.as_ref())? {
            Previous::Known(matches) => return Some(matches ^ invert),
            Previous::Depends {
                native_head,
                invert: alternate,
            } => {
                expected = Cow::Owned(native_head);
                invert ^= alternate;
            }
        }
    }
    Some(invert)
}

fn compare_previous(
    request: &LiveCompletionRequest<'_>,
    key: &LiveCompletionCacheKey,
    personal_evidence: bool,
    native: &[SelectedLiveCompletion],
    expected: &str,
    spelling: Option<&SpellingSums<'_>>,
) -> Option<Previous> {
    if !native.iter().any(|candidate| candidate.surface == expected) {
        return Some(Previous::Known(false));
    }
    let head = &native[0].surface;
    let proposal = match proposal(
        request,
        key,
        personal_evidence,
        native,
        |head| cached_previous_matches(key, head),
        |query| {
            e11_proposal(
                query,
                native.iter().skip(1).map(|row| row.surface.as_str()),
                spelling,
            )
        },
    ) {
        Ok(proposal) => proposal,
        Err(Unavailable::Disabled) => None,
        Err(Unavailable::Pending) => return None,
    };
    let Some(proposal) = proposal else {
        return Some(Previous::Known(head == expected));
    };
    let index = formgate::decide(
        native,
        &key.partial,
        Some(&proposal.surface),
        |_| Some(false),
        ordinary_completion,
    );
    match index {
        Some(index) if proposal.cached_previous == Some(false) => {
            Some(Previous::Known(native[index].surface == expected))
        }
        Some(index) if head == expected || native[index].surface == expected => {
            Some(Previous::Depends {
                native_head: head.clone(),
                invert: head != expected,
            })
        }
        Some(_) => Some(Previous::Known(false)),
        None => Some(Previous::Known(head == expected)),
    }
}

#[cfg(test)]
mod tests;
