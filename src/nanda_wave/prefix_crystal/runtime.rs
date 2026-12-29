//! The input worker may start a load or read a completed immutable model.
//! It must never wait for decompression, validation or index construction.
use super::{format::Result, package::Package, Hypothesis, Predictor};
use crate::nanda_wave::lexical_grokking::open_prefix::MAX_LETTERS;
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

    // WordTable order is validated on open. The model is immutable for
    // this process. Ordinals never leave memory or cross model generations.
    pub(crate) fn observed_terminal_id(&self, word: &str) -> Option<u32> {
        let index = self.package.relations.forms.find(word.as_bytes())?;
        self.package
            .lexical
            .lookup(word)?
            .terminal
            .then_some(index as u32)
    }

    pub(crate) fn unique_observed_extension(
        &self,
        ids: &[u32],
        prefix: &str,
    ) -> Option<&'static str> {
        if prefix.len() < 6 || *ids.last()? as usize >= self.package.relations.forms.len() {
            return None;
        }
        let forms = &self.package.relations.forms;
        let start = ids.partition_point(|&id| forms.at(id as usize).spelling() < prefix.as_bytes());
        let (&id, tail) = ids.get(start..)?.split_first()?;
        let word = forms.at(id as usize).text();
        if word.len() <= prefix.len()
            || !word.starts_with(prefix)
            || tail.first().is_some_and(|&other| {
                forms
                    .at(other as usize)
                    .spelling()
                    .starts_with(prefix.as_bytes())
            })
        {
            return None;
        }
        Some(word)
    }

    pub(crate) fn read(&self, context: &str, prefix: &str) -> Result<Evidence> {
        self.read_bounded(context, prefix, MAX_LETTERS)
    }

    pub(crate) fn read_bounded(
        &self,
        context: &str,
        prefix: &str,
        max_suffix_chars: usize,
    ) -> Result<Evidence> {
        let support = self.package.lexical.lookup(prefix).unwrap_or_default();
        let mut result = Evidence {
            terminal: support.terminal,
            choices: Vec::new(),
        };
        if support.extensions == 0 || max_suffix_chars == 0 {
            return Ok(result);
        }
        // The shared field already applies personal evidence. Feeding the same
        // usage counts to the lexical model would give them a second vote.
        // A hidden long continuation must not displace a visible one from
        // the bounded preview. Keep the final gate's own suffix check too.
        let mut readout = self
            .predictor
            .field_preview(context, prefix, max_suffix_chars)?;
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
    } else {
        // MODEL is already published. A delayed or failed refresh cannot
        // hold up ready(), read a key or discard an intervening local write.
        crate::nanda_wave::usage_prior::bind_pending_ime_addresses();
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
