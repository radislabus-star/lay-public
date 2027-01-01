//! E11bare supplies a surface to the native completion gate for one query.
use super::super::LiveCompletionRequest;
use super::Unavailable;
use crate::nanda_wave::prefix_crystal::{self, Model, Obs, Observation, SpellingSums, R70};
use std::sync::OnceLock;

mod ballot;
mod bundle;
mod cases;
mod cues;
mod embedded;
mod lift_bound;

pub(super) use bundle::Image as E11Image;

struct Engine {
    reader: R70,
    ballot: ballot::Engine,
    cases: cases::Engine<'static>,
    cues: cues::Engine<'static>,
}

static READY: OnceLock<Option<Engine>> = OnceLock::new();
// Parsed cases and cues borrow this address. Publish READY only after all
// four pieces have been checked and constructed.
static TABLES: OnceLock<Box<[u8]>> = OnceLock::new();

/// Called by the existing Q70 warm-up worker after publishing Q70.
pub(crate) fn warm_up(native: &Model) {
    READY.get_or_init(|| Engine::open(native, embedded::IMAGE?));
}

pub(in super::super) fn initialization_finished() -> bool {
    // Observe the same terminal states used by run_visible. Failed or absent
    // optional material is settled without another load.
    !matches!(ready(&READY), Err(Unavailable::Pending))
}

#[cfg(test)]
pub(super) fn disable_for_test() {
    assert!(READY.set(None).is_ok());
}

#[cfg(test)]
fn e11bare(request: &LiveCompletionRequest<'_>) -> Result<Option<String>, Unavailable> {
    run_visible(request, None, |_| true)
}

pub(in super::super) fn e11_proposal<'a>(
    request: &LiveCompletionRequest<'_>,
    native_tail: impl IntoIterator<Item = &'a str>,
    spelling: Option<&SpellingSums<'_>>,
) -> Result<Option<String>, Unavailable> {
    run_visible(request, spelling, |shown| {
        lift_bound::may_promote(shown, native_tail)
    })
}

fn run_visible(
    request: &LiveCompletionRequest<'_>,
    spelling: Option<&SpellingSums<'_>>,
    should_score: impl FnOnce(&[Obs<'_>]) -> bool,
) -> Result<Option<String>, Unavailable> {
    let engine = ready(&READY)?;
    let native = prefix_crystal::ready().ok_or(Unavailable::Pending)?;
    engine.visible(
        native,
        request.context_prefix,
        request.partial,
        spelling,
        should_score,
    )
}

fn ready(slot: &OnceLock<Option<Engine>>) -> Result<&Engine, Unavailable> {
    slot.get()
        .ok_or(Unavailable::Pending)?
        .as_ref()
        .ok_or(Unavailable::Disabled)
}

impl Engine {
    fn open(native: &Model, image: E11Image<'_>) -> Option<Self> {
        let mut bytes = image.decode()?;
        let base = prefix_crystal::embedded_prediction_sha256();
        let parts = bundle::Parts::read(&bytes, &base)?;
        let reader = R70::open(native, parts.reader).ok()?;
        let ballot = ballot::Engine::read(parts.ballot)?;
        // Validate the borrowed views before retaining their backing bytes.
        cases::Engine::from_bytes(parts.tables.cases)?;
        cues::Engine::from_bytes(parts.tables.cues)?;
        let offset = parts.tables_offset;
        let retained = bytes.len() - offset;
        // The reader and ballot now own their tables. Keep only the bytes
        // backing the borrowed cases and cues views.
        bytes.copy_within(offset.., 0);
        bytes.truncate(retained);
        let bytes = TABLES.get_or_init(|| bytes.into_boxed_slice());
        let tables = bundle::Tables::read(bytes)?;
        Some(Self {
            reader,
            ballot,
            cases: cases::Engine::from_bytes(tables.cases)?,
            cues: cues::Engine::from_bytes(tables.cues)?,
        })
    }

    fn visible(
        &self,
        native: &Model,
        visible_left: &str,
        prefix: &str,
        spelling: Option<&SpellingSums<'_>>,
        should_score: impl FnOnce(&[Obs<'_>]) -> bool,
    ) -> Result<Option<String>, Unavailable> {
        let frame = cues::Frame::from_context_prefix(visible_left).unwrap_or_default();
        frame.with_inputs(|left, gaps| {
            self.predict(native, left, gaps, prefix, spelling, should_score)
        })
    }

    fn predict(
        &self,
        native: &Model,
        left: &[&str],
        gaps: &[&str],
        prefix: &str,
        spelling: Option<&SpellingSums<'_>>,
        should_score: impl FnOnce(&[Obs<'_>]) -> bool,
    ) -> Result<Option<String>, Unavailable> {
        if !cues::valid_inputs(left, gaps) {
            return Err(Unavailable::Pending);
        }
        let joined = left.join(" ");
        self.reader
            .observe_if(
                native,
                &joined,
                prefix,
                spelling,
                should_score,
                |observation| self.select(native, &joined, left, gaps, prefix, observation),
            )
            .map_err(|_| Unavailable::Pending)?
            .unwrap_or(Ok(None))
    }

    fn select(
        &self,
        native: &Model,
        joined: &str,
        left: &[&str],
        gaps: &[&str],
        prefix: &str,
        observation: Observation<'_>,
    ) -> Result<Option<String>, Unavailable> {
        let shown = &observation.shown;
        let selection = self
            .ballot
            .select(
                shown,
                observation.peak,
                joined,
                prefix,
                observation.selected,
            )
            .ok_or(Unavailable::Pending)?;
        let b = selection.b;
        if shown.is_empty() && b[0] == u8::MAX {
            return Ok(None);
        }
        let head = shown.get(usize::from(b[0])).ok_or(Unavailable::Pending)?;
        if !cases::could_change(shown, b) {
            return Ok(Some(head.word.to_owned()));
        }
        let mut morphology = |word: &str| native.exact_readings(word);
        let probabilities = self
            .cues
            .evaluate(left, gaps, &mut morphology)
            .ok_or(Unavailable::Pending)?;
        let scores = selection.complete().scores;
        let winner = self.cases.winner(
            cases::Evidence {
                shown,
                peak: observation.peak,
                selected: observation.selected,
                b,
                scores: &scores,
            },
            left,
            gaps,
            prefix,
            &probabilities,
            &mut morphology,
        );
        shown
            .get(usize::from(winner))
            .map(|item| Some(item.word.to_owned()))
            .ok_or(Unavailable::Pending)
    }
}

#[cfg(test)]
mod integration_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_state_is_nonblocking_and_disabled_is_terminal() {
        let slot = OnceLock::new();
        assert!(matches!(ready(&slot), Err(Unavailable::Pending)));
        assert!(slot.set(None).is_ok());
        assert!(matches!(ready(&slot), Err(Unavailable::Disabled)));
        assert!(slot.set(None).is_err());
    }
}
