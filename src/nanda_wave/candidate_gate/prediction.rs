//! One source of Russian word extensions. Replacement evidence is requested
//! separately by the shared gate and can never supply an IME suffix.
use super::{l2, LiveCompletionRequest, LiveL2Material};
use crate::nanda_wave::prefix_crystal;

/// Operations are chosen by the caller, the alphabet by the observed word.
/// No request can choose a second Russian completion producer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MaterialPlan {
    RussianSuffix,
    RussianWithEdits,
    Ascii,
}

impl MaterialPlan {
    pub(super) fn new(request: &LiveCompletionRequest<'_>, include_edits: bool) -> Self {
        if !LiveCompletionRequest::uses_russian_dictionary(request.partial) {
            Self::Ascii
        } else if include_edits {
            Self::RussianWithEdits
        } else {
            Self::RussianSuffix
        }
    }

    pub(super) fn uses_crystal(self) -> bool {
        self != Self::Ascii
    }

    pub(super) fn needs_edit_evidence(self) -> bool {
        self != Self::RussianSuffix
    }

    pub(super) fn accepts_external(self, kind: l2::L2ImeWordCandidateKind) -> bool {
        self.needs_edit_evidence()
            && (!self.uses_crystal() || kind != l2::L2ImeWordCandidateKind::Completion)
    }

    pub(super) fn cacheable(
        self,
        material: &LiveL2Material,
        prediction: Option<&Prediction>,
    ) -> bool {
        material.cacheable && (!self.uses_crystal() || prediction.is_some())
    }

    pub(super) fn material(self, load: impl FnOnce() -> LiveL2Material) -> LiveL2Material {
        if !self.needs_edit_evidence() {
            return LiveL2Material {
                candidates: Vec::new(),
                cacheable: true,
                canonical_telemetry: Default::default(),
            };
        }
        let mut material = load();
        material
            .candidates
            .retain(|c| self.accepts_external(c.kind));
        material
    }
}

impl LiveCompletionRequest<'_> {
    pub fn uses_russian_dictionary(prefix: &str) -> bool {
        !prefix.is_empty()
            && prefix.len() <= 36
            && prefix.chars().all(crate::keyboard::is_cyrillic_letter)
    }

    /// Cache/polling observation only. No table loading on the input thread.
    pub fn prediction_ready(&self) -> bool {
        !Self::uses_russian_dictionary(self.partial) || prefix_crystal::ready().is_some()
    }
}

pub(crate) fn ensure_warmup() {
    if prefix_crystal::ready().is_none() {
        prefix_crystal::start();
    }
}

/// Raw lexical facade for an explicit Russian IME query. The live gate
/// already requests both channels separately. Never load a model here.
pub(crate) fn russian_ime_material(
    context: &str,
    prefix: &str,
    limit: usize,
) -> Vec<l2::L2ImeWordCandidate> {
    let prediction = Prediction::read(context, prefix);
    let mut material = l2::ime_l2_edit_candidates(
        context,
        prefix,
        limit,
        prediction.as_ref().map_or(0, Prediction::len),
    );
    if let Some(prediction) = prediction {
        prediction.extend(&mut material);
    }
    material
}

#[derive(Default)]
pub(super) struct Prediction {
    pub(super) terminal: bool,
    strengths: Vec<(String, f32)>,
}

pub(super) struct Recall {
    pub(super) word: &'static str,
    pub(super) added: bool,
}

// Only a directly adjacent, complete Russian word belongs to this narrow case.
// Borrow an existing score from this exact context. Never extend its inventory.
pub(super) fn contextual_choice(
    prediction: &Prediction,
    usage: &crate::nanda_wave::usage_prior::UsagePriorSnapshot,
    prefix: &str,
    request: &LiveCompletionRequest<'_>,
) -> Option<&'static str> {
    let left = request.context_prefix.strip_suffix(' ')?;
    if !LiveCompletionRequest::uses_russian_dictionary(left) || request.limit < prediction.len() {
        return None;
    }
    let word = usage.standalone_ime_extension(prefix)?;
    let strength = prediction.support(word)?;
    (strength.is_finite()
        && strength > 0.
        && word.strip_prefix(prefix)?.chars().count() <= request.max_suffix_chars
        && usage.rejected_word_prior(word) == 0.)
        .then_some(word)
}

// A specific transition or independent support for another completion leaves
// the ordinary decision intact, even if the competitor was visited last.
pub(super) fn compatible_with_choice(
    same: bool,
    memory: crate::nanda_wave::usage_prior::UsageHotReadout,
    decision: Option<crate::nanda_wave::l3_phrase_gate::L3PhraseGateDecision>,
    certified: bool,
) -> bool {
    use crate::nanda_wave::l3_phrase_gate::L3PhraseGateDecision::{Support, Suppress};
    if memory.transition.state_specific {
        return false;
    }
    if same {
        memory.accepted_count > 0
            && memory.rejected_count == 0
            && memory.rejected_prior == 0.
            && memory.context_rejected == 0.
            && memory.transition.repel_count == 0
            && decision != Some(Suppress)
    } else {
        memory.accepted_count == 0
            && memory.word_prior == 0.
            && memory.context_prior == 0.
            && memory.transition.attract_count == 0
            && decision != Some(Support)
            && !certified
    }
}

impl Prediction {
    // An address in the user's index is not evidence of a lexical reading.
    // Ask this same ready model to check the exact form, without a second
    // search, an inferred lemma or a fabricated positive model score.
    pub(super) fn recall(
        &mut self,
        usage: &crate::nanda_wave::usage_prior::UsagePriorSnapshot,
        prefix: &str,
        max_suffix_chars: usize,
    ) -> Option<Recall> {
        let word = usage.standalone_ime_extension(prefix)?;
        let suffix = word.strip_prefix(prefix)?;
        if suffix.chars().count() > max_suffix_chars || usage.rejected_word_prior(word) > 0. {
            return None;
        }
        let added = self.support(word).is_none();
        if added {
            self.observe(word.to_owned(), 0.);
        }
        Some(Recall { word, added })
    }

    pub(super) fn len(&self) -> usize {
        self.strengths.len()
    }

    pub(super) fn read(context: &str, prefix: &str) -> Option<Self> {
        let evidence = prefix_crystal::ready()?.read(context, prefix).ok()?;
        let mut result = Self {
            terminal: evidence.terminal,
            strengths: Vec::with_capacity(evidence.choices.len()),
        };
        // Relative support on this prefix is independent of the prior mass
        // of the prefix itself. This is a ranking feature, not a probability.
        let peak = evidence.choices.iter().map(|h| h.score).fold(0., f32::max);
        for choice in evidence.choices {
            result.observe(choice.surface, choice.score / peak);
        }
        Some(result)
    }

    fn observe(&mut self, word: String, strength: f32) {
        if let Some((_, current)) = self.strengths.iter_mut().find(|(w, _)| *w == word) {
            *current = current.max(strength);
        } else {
            self.strengths.push((word, strength));
        }
    }

    pub(super) fn extend(&self, raw: &mut Vec<l2::L2ImeWordCandidate>) {
        for (word, _) in &self.strengths {
            if raw
                .iter()
                .any(|c| c.kind == l2::L2ImeWordCandidateKind::Completion && c.surface == *word)
            {
                continue;
            }
            raw.push(l2::L2ImeWordCandidate {
                surface: word.clone(),
                // Membership in V10 is the lexical witness. No new public
                // edit category is needed for an ordinary extension.
                source: l2::L2ImeWordCandidateSource::LexicalPhase,
                kind: l2::L2ImeWordCandidateKind::Completion,
                // Projection strength is carried separately from legacy
                // overlap counts and cannot become edit evidence.
                score: 0,
                l1_overlap: 0,
                l2_overlap: 0,
                motif_overlap: 0,
                usage_prior: 0.,
                context_prior: 0.,
                accepted_count: 0,
                target_evidence: l2::L2ImeTargetEvidence::None,
                morphology_slots: Vec::new(),
            });
        }
    }

    pub(super) fn support(&self, surface: &str) -> Option<f32> {
        self.strengths
            .iter()
            .find(|(w, _)| w == surface)
            .map(|(_, strength)| *strength)
    }
}

#[cfg(test)]
mod tests;

/// Positive personal support enters the common field directly for crystal
/// completions. Other operations retain their original evidence.
pub(super) fn remaining_memory(
    mut history: crate::nanda_wave::usage_prior::UsageHotReadout,
    crystal_completion: bool,
) -> crate::nanda_wave::usage_prior::UsageHotReadout {
    if crystal_completion {
        // With no recorded source, the transition accumulator replays the
        // same acceptance as a generic attraction. Keep actual state changes
        // and all repulsion. The common field still sees the raw readout.
        let transition = &mut history.transition;
        if history.accepted_count > 0 && !transition.state_specific && transition.attract_count > 0
        {
            transition.attraction = 0.;
            transition.attract_count = 0;
            transition.signed_weight = -transition.repulsion;
            transition.reason = if transition.repel_count == 0 {
                "transition_empty"
            } else {
                "transition_repels"
            };
        }
        history.word_prior = 0.;
        history.context_prior = 0.;
        history.accepted_count = 0;
    }
    history
}
