//! Two trained crystals for completing an unfinished word. They score
//! lemma and inflection pairs. Only the common gate may offer a suffix.
mod centres;
mod condition;
mod format;
mod grammar;
mod index;
mod links;
mod morphology;
mod package;
pub use package::embedded_prediction_sha256;
mod prior;
mod readout;
mod relations;
mod resolver;
mod runtime;
mod spelling;
pub(crate) use spelling::SpellingSums;

#[cfg(test)]
pub(crate) use runtime::test_model;
pub(crate) use runtime::{ready, start, warm_up, Model, Obs, Observation, R70};

pub use morphology::Morphology;
pub use readout::{Hypothesis, PersonalHistory, Predictor};
pub use relations::Relations;

/// The two individual crystals and matched controls on the same pair lattice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Forms,
    #[cfg(test)]
    Relations,
    #[cfg(test)]
    Grammar,
    #[cfg(test)]
    Direct,
    #[cfg(test)]
    NoPhase,
    Reverse,
    NoAnti,
    #[cfg(test)]
    Pair,
    Prior,
    Field,
    FieldSlots,
    FieldDc,
    FieldReverse,
    #[cfg(test)]
    FieldObserved,
}

impl Mode {
    fn observed_only(self) -> bool {
        #[cfg(test)]
        if matches!(self, Self::Relations | Self::FieldObserved) {
            return true;
        }
        false
    }

    fn needs_harmonics(self) -> bool {
        #[cfg(test)]
        if matches!(
            self,
            Self::Direct | Self::Pair | Self::NoPhase | Self::Relations
        ) {
            return true;
        }
        matches!(self, Self::NoAnti | Self::Reverse)
    }
    fn learned(self) -> bool {
        #[cfg(test)]
        if self == Self::FieldObserved {
            return true;
        }
        matches!(
            self,
            Self::Field | Self::FieldSlots | Self::FieldDc | Self::FieldReverse
        )
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub use readout::Readout;
