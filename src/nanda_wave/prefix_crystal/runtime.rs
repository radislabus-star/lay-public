//! The input worker may start a load or read a completed immutable model.
//! It must never wait for decompression, validation or index construction.
use super::{format::Result, package::Package, Hypothesis, Mode, PersonalHistory, Predictor};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub(crate) struct Model {
    package: &'static Package<'static>,
    predictor: Predictor<'static>,
}

pub(crate) struct Evidence {
    pub(crate) terminal: bool,
    pub(crate) choices: Vec<Hypothesis>,
}

impl Model {
    fn open() -> Result<Self> {
        // The shared field reads both dependencies even for a request with
        // no edits. A published dictionary must never fault them in on a key.
        crate::nanda_wave::context_phase::warm_default_memory();
        crate::lexicon::warm_up_for_ime();
        // A separate stable address for the borrowed tables avoids a
        // self-referential struct. Only the complete model can be queried.
        static TABLES: OnceLock<Result<Package<'static>>> = OnceLock::new();
        let package = TABLES
            .get_or_init(Package::embedded)
            .as_ref()
            .map_err(|e| *e)?;
        Ok(Self {
            package,
            predictor: package.prepare()?,
        })
    }

    pub(crate) fn read(&self, context: &str, prefix: &str) -> Result<Evidence> {
        let support = self.package.lexical.lookup(prefix).unwrap_or_default();
        let mut result = Evidence {
            terminal: support.terminal,
            choices: Vec::new(),
        };
        if support.extensions == 0 {
            return Ok(result);
        }
        // The shared field already applies personal evidence. Feeding the same
        // usage counts to the lexical model would give them a second vote.
        let mut readout = self.predictor.suggest(
            Mode::Field,
            context,
            prefix,
            &PersonalHistory::default(),
            false,
        )?;
        readout.choices.retain(|candidate| {
            candidate.score.is_finite()
                && candidate.score > 0.
                && candidate.surface.len() > prefix.len()
                && candidate.surface.starts_with(prefix)
                && self
                    .package
                    .lexical
                    .lookup(&candidate.surface)
                    .is_some_and(|s| s.terminal)
        });
        let mut delta = [0.; super::grammar::LIMIT];
        self.package.resolver.residual(
            context,
            &self.package.relations,
            &readout.choices,
            &mut delta,
        );
        self.package.spelling.revise(
            &delta,
            context,
            prefix,
            &self.package.relations,
            &mut readout.choices,
        );
        result.choices = readout.choices;
        Ok(result)
    }
}

static STARTED: AtomicBool = AtomicBool::new(false);
static MODEL: OnceLock<Result<Model>> = OnceLock::new();

pub(crate) fn ready() -> Option<&'static Model> {
    MODEL.get()?.as_ref().ok()
}

/// May block. Called only by existing startup workers and explicit warmup.
pub(crate) fn warm_up() {
    if let Err(reason) = MODEL.get_or_init(Model::open) {
        eprintln!("lay: V10/L2.2 prediction unavailable ({reason})");
    }
}

pub(crate) fn start() {
    if STARTED.load(Ordering::Acquire)
        || STARTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
    {
        return;
    }
    if let Err(error) = std::thread::Builder::new()
        .name("lay-word-prediction".into())
        .spawn(warm_up)
    {
        STARTED.store(false, Ordering::Release);
        eprintln!("lay: cannot start prediction worker ({error})");
    }
}

#[cfg(test)]
pub(crate) fn test_model() -> &'static Model {
    MODEL
        .get_or_init(Model::open)
        .as_ref()
        .expect("verified prediction package")
}

#[cfg(test)]
#[test]
fn correction_only_startup_keeps_the_russian_predictor_cold() {
    use crate::{config::LayConfig, typing_cpu::TypingCpu};
    // This state is process-wide. Other tests may already have loaded the package.
    const CHILD: &str = "LAY_TEST_PREDICTION_STARTUP";
    if std::env::var_os(CHILD).is_none() {
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            run.status.success() && String::from_utf8_lossy(&run.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }
    let mut profile = LayConfig {
        text_backend: "ime".into(),
        nanda_precognition: false,
        correction_safety: "normal".into(),
        ..LayConfig::default()
    };
    for (weight, assist, safety) in [
        (20, false, "normal"),
        (20, true, "strict"),
        (0, true, "normal"),
    ] {
        profile.nanda_l2_weight_percent = weight;
        profile.nanda_l3_weight_percent = 0;
        profile.nanda_precognition = assist;
        profile.correction_safety = safety.into();
        assert!(TypingCpu::warm_ime_for_profile(&profile));
        TypingCpu::warm_word_prediction(&profile);
        assert!(TypingCpu::ime_candidate_memory_is_warm());
        assert!(
            MODEL.get().is_none(),
            "unexpected predictor at {weight}/{assist}/{safety}"
        );
        assert!(!STARTED.load(Ordering::Acquire));
    }
    profile.nanda_l2_weight_percent = 20;
    assert!(TypingCpu::warm_ime_for_profile(&profile));
    assert!(ready().is_some());
}
