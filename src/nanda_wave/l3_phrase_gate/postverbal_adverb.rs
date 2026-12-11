use super::{
    context_certificate_report, ContextCertificate, L3PhraseGateDecision, L3PhraseGateReport,
};
use crate::keyboard::is_cyrillic_letter;
use crate::nanda_wave::l2_field::{
    cached_morphology_slot_identities_for_surface, canonical_morphology_feature_labels,
};
use crate::russian_lexicon::has_clean_russian_surface_certificate;
use crate::text_metrics::{is_adjacent_transposition, sparse_internal_omission_count};

const PROFILES: &str = include_str!("../../../data/lexicon/russian_postverbal_adverb_context.tsv");
const MAX_READINGS: usize = 16;

pub(crate) fn apply(
    original: &str,
    replacements: &[&str],
    reports: &mut [Option<L3PhraseGateReport>],
) {
    if reports.len() != replacements.len()
        || reports
            .iter()
            .flatten()
            .any(|report| report.decision != L3PhraseGateDecision::Neutral)
    {
        return;
    }

    let trimmed = original.trim_end();
    let mut clause = trimmed
        .rsplit(['.', '!', '?', ';', '\n', '\r'])
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let (Some(subject), Some(predicate), Some(damaged), None) =
        (clause.next(), clause.next(), clause.next(), clause.next())
    else {
        return;
    };
    if !(4..=24).contains(&damaged.chars().count())
        || ![subject, predicate, damaged]
            .iter()
            .all(|word| word.chars().all(is_cyrillic_letter))
    {
        return;
    }
    let Some(clause_support) =
        predicate_support(&subject.to_lowercase(), &predicate.to_lowercase())
    else {
        return;
    };

    let prefix = &trimmed[..trimmed.len() - damaged.len()];
    let damaged = damaged.to_lowercase();
    let mut adverb = None;
    let mut competing_noun = false;
    for replacement in replacements {
        let Some(word) = replacement.trim_end().strip_prefix(prefix) else {
            continue;
        };
        if !word.chars().all(is_cyrillic_letter) {
            continue;
        }
        let lower = word.to_lowercase();
        if is_adjacent_transposition(&damaged, &lower) {
            if let Some(support) = profile_support("adverb", &lower) {
                if adverb.is_some_and(|(known, _)| known != word) {
                    return;
                }
                adverb = Some((word, support));
            } else if has_clean_russian_surface_certificate(&lower) {
                return;
            }
        } else if !competing_noun && sparse_internal_omission_count(&damaged, &lower).is_some() {
            competing_noun = has_bare_noun_reading(&lower);
        }
    }
    let Some((word, support)) = adverb else {
        return;
    };
    if !competing_noun || has_clean_russian_surface_certificate(&damaged) {
        return;
    }
    for (replacement, report) in replacements.iter().zip(reports) {
        if replacement.trim_end().strip_prefix(prefix) == Some(word) {
            *report = Some(context_certificate_report(
                report.as_ref(),
                support.min(clause_support),
                2,
                ContextCertificate::PostverbalAdverb,
            ));
        }
    }
}

fn profile_rows() -> impl Iterator<Item = (&'static str, &'static str, usize)> {
    PROFILES.lines().filter_map(|line| {
        let (kind, tail) = line.split_once('\t')?;
        let (word, support) = tail.split_once('\t')?;
        Some((kind, word, support.parse().ok()?))
    })
}

fn profile_support(kind: &str, surface: &str) -> Option<usize> {
    profile_rows()
        .find_map(|(role, word, support)| (kind == role && surface == word).then_some(support))
}

fn has_bare_noun_reading(surface: &str) -> bool {
    let Some(readings) = cached_morphology_slot_identities_for_surface(surface, MAX_READINGS)
    else {
        return false;
    };
    let mut nominative_or_accusative = false;
    for reading in readings {
        let Ok(labels) = canonical_morphology_feature_labels(reading.slot_id) else {
            return false;
        };
        if !labels.contains(&"noun") {
            return false;
        }
        nominative_or_accusative |= labels.contains(&"nom") || labels.contains(&"acc");
    }
    nominative_or_accusative
}

fn predicate_support(subject: &str, predicate: &str) -> Option<usize> {
    let subjects = cached_morphology_slot_identities_for_surface(subject, MAX_READINGS)?;
    let predicates = cached_morphology_slot_identities_for_surface(predicate, MAX_READINGS)?;
    let mut lemma = None;
    for reading in predicates {
        let features = canonical_morphology_feature_labels(reading.slot_id).ok()?;
        if !features.contains(&"verb") || !features.contains(&"ind") {
            continue;
        }
        if !subjects.iter().any(|reading| {
            canonical_morphology_feature_labels(reading.slot_id).is_ok_and(|labels| {
                labels.contains(&"nom")
                    && (labels.contains(&"noun")
                        || labels.contains(&"pron")
                        || (labels.contains(&"adj")
                            && profile_support("subject", subject).is_some()))
                    && agrees(&labels, &features)
            })
        }) {
            continue;
        }
        if lemma.is_some_and(|known| known != reading.lemma_id) {
            return None;
        }
        lemma = Some(reading.lemma_id);
    }
    let lemma = lemma?;
    profile_rows()
        .filter(|(role, _, _)| *role == "predicate")
        .find_map(|(_, word, support)| {
            let forms = cached_morphology_slot_identities_for_surface(word, MAX_READINGS)?;
            (!forms.is_empty() && forms.iter().all(|reading| reading.lemma_id == lemma))
                .then_some(support)
        })
}

fn agrees(subject: &[&str], predicate: &[&str]) -> bool {
    if !["sg", "pl"]
        .iter()
        .any(|number| subject.contains(number) && predicate.contains(number))
    {
        return false;
    }
    let subject_person = ["p1", "p2", "p3"]
        .into_iter()
        .find(|person| subject.contains(person))
        .unwrap_or("p3");
    if let Some(person) = ["p1", "p2", "p3"]
        .into_iter()
        .find(|person| predicate.contains(person))
    {
        return person == subject_person;
    }
    ["masc", "fem", "neut"]
        .into_iter()
        .find(|gender| subject.contains(gender))
        .is_none_or(|gender| !predicate.contains(&"sg") || predicate.contains(&gender))
}
