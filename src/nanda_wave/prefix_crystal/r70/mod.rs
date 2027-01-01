use super::super::spelling::SpellingSums;
use super::super::{centres::CentreProjection, Hypothesis};
use super::Model;
use sha2::{Digest, Sha256};

/// Shared input for a single hypothesis, in unrotated generator order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Obs<'a> {
    pub word: &'a str,
    pub lemma: &'a str,
    pub tag: &'a str,
    pub raw: f32,
    pub original: u8,
    pub common: bool,
}

mod projection;
mod selection;

const NATIVE_SHA256: &str = "4b4e7f38d28685c51b4a178ce32b7aac5901bc3337dc8fccaddc54e32ef2779c";
const MODEL_SHA256: &str = "31dce392c0e337b47eb6d20153b9a96cc9b5e4be046ffb135677be115547b217";

pub(crate) struct Observation<'a> {
    pub shown: Vec<Obs<'a>>,
    pub peak: f32,
    pub selected: u8,
}

pub(crate) struct R70 {
    projection: CentreProjection,
    engine: selection::Engine,
}

impl R70 {
    /// Initialize alongside the existing native model, on the cold path.
    pub(crate) fn open(native: &Model, image: &[u8]) -> Result<Self, String> {
        if crate::sha256_hex::encode(native.package.payload_id) != NATIVE_SHA256 {
            return Err("unbound prediction snapshot for r70".into());
        }
        if crate::sha256_hex::encode(Sha256::digest(image).into()) != MODEL_SHA256 {
            return Err("unbound r70 image".into());
        }
        let (engine, coefficients) = selection::Engine::open(image)?;
        let projection = native.package.relations.read_projection(coefficients)?;
        Ok(Self { projection, engine })
    }

    /// Keep hypotheses owned here so callers receive direct borrowed strings.
    /// No persistent state is created from a query.
    pub(crate) fn observe_if<T>(
        &self,
        native: &Model,
        left: &str,
        prefix: &str,
        spelling: Option<&SpellingSums<'_>>,
        should_score: impl FnOnce(&[Obs<'_>]) -> bool,
        consume: impl FnOnce(Observation<'_>) -> T,
    ) -> Result<Option<T>, String> {
        if !projection::supports(prefix) {
            return Ok(None);
        }
        let candidates = native
            .read_bounded_using(
                left,
                prefix,
                16,
                Some(&self.projection),
                spelling.and_then(|m| m.reuse(prefix, 16)),
            )?
            .choices;
        let raw = raw_observations(&candidates);
        let projected =
            projection::project(prefix, &raw).ok_or("invalid r70 candidate evidence")?;
        if !should_score(&projected.shown) {
            return Ok(None);
        }
        let selected = self
            .engine
            .selected(left, prefix, &projected.shown, projected.peak)?;
        Ok(Some(consume(Observation {
            shown: projected.shown,
            peak: projected.peak,
            selected,
        })))
    }
}

fn raw_observations(candidates: &[Hypothesis]) -> Vec<Obs<'_>> {
    candidates
        .iter()
        .enumerate()
        .map(|(i, h)| Obs {
            word: &h.surface,
            lemma: &h.lemma,
            tag: &h.role,
            raw: h.score,
            original: i.try_into().expect("bounded r70 page"),
            common: is_common(&h.surface),
        })
        .collect()
}

fn is_common(word: &str) -> bool {
    crate::lexicon::is_common_ru_word(word) || crate::lexicon::is_common_en_technical_word(word)
}

impl Model {
    pub(crate) fn exact_readings(&self, word: &str) -> Vec<(String, &'static str)> {
        self.package.exact_readings(word)
    }
}
