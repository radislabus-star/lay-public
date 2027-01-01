//! A narrow number change between two completed reads of the same word.

use super::{
    cache, LiveCompletionCandidate, LiveCompletionOrigin, LiveCompletionRequest,
    LiveCompletionScene,
};
use crate::nanda_wave::prefix_crystal;

mod support;

const STRONG_HEAD_SCORE: f32 = 0.90;
const STRONG_HEAD_MARGIN: f32 = 0.125;

type Readings = Vec<(String, &'static str)>;

struct Governor {
    surface: String,
    lemma: String,
}

struct GrammaticalAlternative<'a> {
    surface: &'a str,
    governor: Governor,
    dependent_lemma: String,
}

pub(crate) fn continued_inflection(
    request: LiveCompletionRequest<'_>,
    scene: LiveCompletionScene,
    shown: &str,
    shown_origin: LiveCompletionOrigin,
    current_origin: LiveCompletionOrigin,
) -> Option<String> {
    let prefix = request.partial;
    let (previous_end, _) = prefix.char_indices().next_back()?;
    let previous = &prefix[..previous_end];
    if scene != LiveCompletionScene::General
        || !request.active_composition
        || !request.allow_short_lexical
        || request.limit < 2
        || request.max_suffix_chars != 16
        || previous.chars().count() < 2
        || !LiveCompletionRequest::uses_russian_dictionary(prefix)
        || !russian_lowercase(prefix)
        || request.context_prefix.is_empty()
        || shown_origin == current_origin
    {
        return None;
    }

    let shown_next = long_suffix_start(prefix, shown)?;
    let model = prefix_crystal::ready()?;
    let (prior, current) = cache::try_with_completed_pair(
        &request,
        previous,
        shown_origin,
        current_origin,
        |prior, now| (prior.to_vec(), now.to_vec()),
    )?;
    let alternative = select(
        request.context_prefix,
        previous,
        prefix,
        shown,
        &prior,
        &current,
        |surface| model.exact_readings(surface),
    )?;
    if !shares_early_continuation(prefix, shown, shown_next, alternative.surface, &current)
        || !support::has_roles(
            &alternative.governor.surface,
            &alternative.governor.lemma,
            &alternative.dependent_lemma,
        )
    {
        return None;
    }
    cache::try_with_completed_pair(&request, previous, shown_origin, current_origin, |_, _| ())?;
    Some(alternative.surface.to_owned())
}

fn long_suffix_start(prefix: &str, surface: &str) -> Option<char> {
    let suffix = surface.strip_prefix(prefix)?;
    suffix.chars().nth(prefix.chars().count())?;
    suffix.chars().next()
}

fn shares_early_continuation(
    prefix: &str,
    shown: &str,
    shown_next: char,
    alternative: &str,
    current: &[LiveCompletionCandidate],
) -> bool {
    shown.strip_prefix(alternative).is_none_or(str::is_empty)
        && long_suffix_start(prefix, alternative) == Some(shown_next)
        && current
            .iter()
            .filter(|candidate| candidate.suffix.starts_with(shown_next))
            .count()
            > current.len() / 2
}

fn select<'a>(
    context: &str,
    previous_prefix: &str,
    prefix: &str,
    shown: &str,
    prior: &[LiveCompletionCandidate],
    current: &'a [LiveCompletionCandidate],
    exact_readings: impl Fn(&str) -> Readings,
) -> Option<GrammaticalAlternative<'a>> {
    if !strong_head(prior, previous_prefix, shown) || !strong_head(current, prefix, shown) {
        return None;
    }
    let shown_readings = exact_readings(shown);
    let lemma = ambiguous_singular_genitive(&shown_readings)?;
    let governor = adjacent_noun_object(context, &exact_readings)?;
    let mut alternative = None;
    for candidate in current.iter().skip(1) {
        if prior.iter().any(|entry| entry.surface == candidate.surface) {
            continue;
        }
        let readings = exact_readings(&candidate.surface);
        let is_matching_genitive = |(candidate_lemma, tag): &(String, &str)| {
            candidate_lemma.as_str() == lemma && noun_case_number(tag) == Some(("Gen", "Plur"))
        };
        if !readings.iter().any(is_matching_genitive) {
            continue;
        }
        if readings.len() != 1 || alternative.replace(candidate.surface.as_str()).is_some() {
            return None;
        }
    }
    let surface = alternative?;
    let (dependent_lemma, _) = shown_readings.into_iter().next()?;
    Some(GrammaticalAlternative {
        surface,
        governor,
        dependent_lemma,
    })
}

fn strong_head(rows: &[LiveCompletionCandidate], prefix: &str, shown: &str) -> bool {
    let [head, competitors @ ..] = rows else {
        return false;
    };
    head.surface == shown
        && head.score >= STRONG_HEAD_SCORE
        && !competitors.is_empty()
        && rows.iter().all(|row| {
            row.source == "V10L22Completion"
                && !row.replacement
                && row.score.is_finite()
                && row.score > 0.
                && row.rank_score.is_finite()
                && row.surface.strip_prefix(prefix) == Some(row.suffix.as_str())
                && russian_lowercase(&row.suffix)
        })
        && competitors.iter().all(|row| {
            row.surface != shown && head.rank_score - row.rank_score >= STRONG_HEAD_MARGIN
        })
}

fn russian_lowercase(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|letter| matches!(letter, 'а'..='я' | 'ё'))
}

fn noun_case_number(tag: &str) -> Option<(&str, &str)> {
    let mut fields = tag.strip_prefix("N.")?.split('.');
    Some((fields.next()?, fields.next()?))
}

/// The offered surface has a singular genitive reading, but still overlaps
/// with direct plural readings of the same noun.
fn ambiguous_singular_genitive(readings: &Readings) -> Option<&str> {
    let (lemma, _) = readings.first()?;
    let mut singular_genitive = false;
    let mut direct_plural = false;
    for (other, tag) in readings {
        if other != lemma {
            return None;
        }
        match noun_case_number(tag)? {
            ("Gen", "Sing") => singular_genitive = true,
            ("Nom" | "Acc", "Plur") => direct_plural = true,
            _ => return None,
        }
    }
    (singular_genitive && direct_plural).then_some(lemma.as_str())
}

/// Require a contiguous verb and possible singular accusative object before
/// the unfinished dependent noun. Dictionary evidence stops at this pattern.
fn adjacent_noun_object(
    context: &str,
    exact_readings: &impl Fn(&str) -> Readings,
) -> Option<Governor> {
    let mut words = context.strip_suffix(' ')?.rsplit(' ');
    let noun = words.next()?.to_lowercase();
    let verb = words.next()?.to_lowercase();
    if !russian_lowercase(&noun) || !russian_lowercase(&verb) {
        return None;
    }
    let noun_readings = exact_readings(&noun);
    let (noun_lemma, _) = noun_readings.first()?;
    if !noun_readings.iter().all(|(lemma, tag)| {
        lemma == noun_lemma && matches!(noun_case_number(tag), Some(("Nom" | "Acc", "Sing")))
    }) || !noun_readings
        .iter()
        .any(|(_, tag)| noun_case_number(tag) == Some(("Acc", "Sing")))
    {
        return None;
    }
    let verb_readings = exact_readings(&verb);
    let (verb_lemma, _) = verb_readings.first()?;
    if !verb_readings
        .iter()
        .all(|(lemma, tag)| lemma == verb_lemma && tag.starts_with("V."))
    {
        return None;
    }
    let (lemma, _) = noun_readings.into_iter().next()?;
    Some(Governor {
        surface: noun,
        lemma,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(prefix: &str, surface: &str, rank_score: f32) -> LiveCompletionCandidate {
        LiveCompletionCandidate {
            surface: surface.into(),
            suffix: surface.strip_prefix(prefix).unwrap().into(),
            replacement: false,
            score: rank_score.min(1.0),
            source: "V10L22Completion",
            rank_score,
            completion_origin: None,
        }
    }

    #[test]
    fn td666_early_suffix_must_save_strictly_more_letters_than_typed() {
        assert_eq!(long_suffix_start("про", "проекты"), Some('е'));
        assert_eq!(long_suffix_start("про", "проект"), None);
        assert_eq!(long_suffix_start("про", "проём"), None);
        assert_eq!(long_suffix_start("про", "про"), None);
        assert_eq!(long_suffix_start("про", "объекты"), None);
    }

    #[test]
    fn td666_early_form_requires_a_shared_next_letter_and_strict_majority() {
        let prefix = "про";
        let shown = "пропусками";
        let alternative = "пропусков";
        let truncation = "пропуска";
        let shown_next = long_suffix_start(prefix, shown).unwrap();
        let current = [
            row(prefix, shown, 1.0),
            row(prefix, alternative, 0.8),
            row(prefix, "проектов", 0.7),
            row(prefix, "провода", 0.6),
            row(prefix, "прописи", 0.5),
            row(prefix, truncation, 0.4),
        ];
        assert!(alternative.chars().count() < shown.chars().count());
        assert!(shares_early_continuation(
            prefix,
            shown,
            shown_next,
            alternative,
            &current
        ));
        assert!(!shares_early_continuation(
            prefix,
            shown,
            shown_next,
            alternative,
            &current[..4]
        ));
        assert!(!shares_early_continuation(
            prefix,
            shown,
            shown_next,
            "проектов",
            &current
        ));
        assert!(!shares_early_continuation(
            prefix,
            shown,
            shown_next,
            "пропал",
            &current
        ));
        assert_eq!(long_suffix_start(prefix, truncation), Some(shown_next));
        assert!(!shares_early_continuation(
            prefix, shown, shown_next, truncation, &current
        ));
    }

    fn readings(word: &str) -> Readings {
        let (lemma, tags): (&str, &[&str]) = match word {
            "покажи" => ("показать", &["V.Imp.Sing"]),
            "список" => ("список", &["N.Nom.Sing.Masc", "N.Acc.Sing.Masc"]),
            "формы" => ("форма", &["N.Gen.Sing.Fem", "N.Nom.Plur", "N.Acc.Plur"]),
            "форм" | "формов" => ("форма", &["N.Gen.Plur"]),
            "формьев" => ("форма", &["N.Gen.Plur", "N.Nom.Plur"]),
            "форму" => ("форма", &["N.Acc.Sing.Fem"]),
            "форумов" => ("форум", &["N.Gen.Plur"]),
            _ => return Vec::new(),
        };
        tags.iter().map(|&tag| (lemma.into(), tag)).collect()
    }

    #[test]
    fn td666_selects_only_one_new_genitive_number_from_the_same_lemma() {
        let mut prior = vec![row("фо", "формы", 0.99), row("фо", "фонарь", 0.60)];
        let mut current = vec![
            row("фор", "формы", 1.01),
            row("фор", "фортепиано", 0.80),
            row("фор", "форму", 0.35),
            row("фор", "форм", 0.32),
            row("фор", "форумов", 0.30),
        ];
        let choose = |prior: &[LiveCompletionCandidate], current: &[LiveCompletionCandidate]| {
            select(
                "Покажи список ",
                "фо",
                "фор",
                "формы",
                prior,
                current,
                readings,
            )
            .map(|alternative| alternative.surface.to_owned())
        };

        assert_eq!(choose(&prior, &current).as_deref(), Some("форм"));
        prior.push(row("фо", "форм", 0.3));
        assert_eq!(choose(&prior, &current), None);
        prior.pop();
        current.push(row("фор", "формов", 0.31));
        assert_eq!(choose(&prior, &current), None);
        current.pop();
        current.push(row("фор", "формьев", 0.31));
        assert_eq!(choose(&prior, &current), None);
        current.pop();
        current[1].rank_score = current[0].rank_score;
        assert_eq!(choose(&prior, &current), None);
    }

    #[test]
    fn td666_refuses_missing_government_and_an_already_unambiguous_offer() {
        let governor = adjacent_noun_object("Покажи список ", &readings).unwrap();
        assert_eq!(governor.surface, "список");
        assert_eq!(governor.lemma, "список");
        for context in [
            "",
            "список ",
            "Покажи список, ",
            "Покажи список\n",
            "для список ",
        ] {
            assert!(adjacent_noun_object(context, &readings).is_none());
        }
        assert_eq!(ambiguous_singular_genitive(&readings("форм")), None);
        let mut ambiguous_lemma = readings("формы");
        ambiguous_lemma.push(("форм".into(), "N.Gen.Sing.Masc"));
        assert_eq!(ambiguous_singular_genitive(&ambiguous_lemma), None);
    }

    #[test]
    fn td666_uses_the_embedded_morphology_for_the_observed_form() {
        let model = prefix_crystal::test_model();
        let prior = [
            row("де", "действия", 0.989),
            row("де", "деятельности", 0.618),
        ];
        let current = [
            row("дей", "действия", 1.007),
            row("дей", "действительности", 0.806),
            row("дей", "действие", 0.328),
            row("дей", "действий", 0.312),
        ];
        let alternative = select(
            "Покажи план ",
            "де",
            "дей",
            "действия",
            &prior,
            &current,
            |surface| model.exact_readings(surface),
        )
        .unwrap();
        assert_eq!(alternative.surface, "действий");
        assert_eq!(alternative.governor.surface, "план");
        assert_eq!(alternative.governor.lemma, "план");
        assert_eq!(alternative.dependent_lemma, "действие");
    }
}
