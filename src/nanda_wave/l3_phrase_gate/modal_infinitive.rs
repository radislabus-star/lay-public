use crate::keyboard::is_cyrillic_letter;
use crate::nanda_wave::l2_field::{
    cached_morphology_slot_identities_for_surface, canonical_morphology_feature_labels,
};
use crate::russian_lexicon::has_clean_russian_surface_certificate;

const MODALS: &str = include_str!("../../../data/lexicon/russian_modal_infinitive_context.txt");
const MAX_READINGS: usize = 16;

pub(crate) struct ModalInfinitiveContext<'a> {
    prefix: &'a str,
}

impl<'a> ModalInfinitiveContext<'a> {
    pub(crate) fn from_lattice(original: &'a str, replacements: &[&str]) -> Option<Self> {
        let trimmed = original.trim_end();
        let mut tail = trimmed
            .rsplit(['\n', '\r', '\t'])
            .next()?
            .split_whitespace()
            .rev();
        let (damaged, modal, object) = (tail.next()?, tail.next()?, tail.next()?);
        if !(4..=32).contains(&damaged.chars().count())
            || ![damaged, modal, object]
                .iter()
                .all(|word| word.chars().all(is_cyrillic_letter))
        {
            return None;
        }
        let modal = modal.to_lowercase();
        if !MODALS.lines().any(|known| known == modal)
            || !is_accusative_noun(object)
            || has_clean_russian_surface_certificate(&damaged.to_lowercase())
        {
            return None;
        }

        let prefix = &trimmed[..trimmed.len() - damaged.len()];
        let context = Self { prefix };
        replacements
            .iter()
            .filter_map(|replacement| context.replacement_word(replacement))
            .any(|word| has_only_verb_form(word, "inf"))
            .then_some(context)
    }

    pub(crate) fn contradicts(&self, replacement: &str) -> bool {
        self.replacement_word(replacement)
            .is_some_and(|word| has_only_verb_form(word, "imp"))
    }

    fn replacement_word<'b>(&self, replacement: &'b str) -> Option<&'b str> {
        let word = replacement.trim_end().strip_prefix(self.prefix)?;
        (!word.is_empty() && word.chars().all(is_cyrillic_letter)).then_some(word)
    }
}

fn is_accusative_noun(surface: &str) -> bool {
    let Some(readings) =
        cached_morphology_slot_identities_for_surface(&surface.to_lowercase(), MAX_READINGS)
    else {
        return false;
    };
    let mut accusative = false;
    for reading in readings {
        let Ok(features) = canonical_morphology_feature_labels(reading.slot_id) else {
            return false;
        };
        if !features.contains(&"noun") {
            return false;
        }
        accusative |= features.contains(&"acc");
    }
    accusative
}

fn has_only_verb_form(surface: &str, form: &str) -> bool {
    cached_morphology_slot_identities_for_surface(&surface.to_lowercase(), MAX_READINGS)
        .is_some_and(|readings| {
            !readings.is_empty()
                && readings.iter().all(|reading| {
                    canonical_morphology_feature_labels(reading.slot_id).is_ok_and(|features| {
                        features.contains(&"verb") && features.contains(&form)
                    })
                })
        })
}
