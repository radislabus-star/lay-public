//! Frozen r70 B ballot on the unchanged, unrotated General slots.
#![forbid(unsafe_code)]

#[path = "ballot/model.rs"]
mod model;

use super::Obs;
use model::{Features, List, Model, Slot};

const CAP: usize = 12;
const ABSENT: u8 = u8::MAX;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Ballot {
    pub b: [u8; 3],
    /// role, spelling, and within-lemma scores in unrotated slot order.
    pub scores: [[u32; 3]; CAP],
}

pub(super) struct Engine(Model);

impl Engine {
    /// Decode the pinned model. The caller verifies the artifact before loading.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        Model::read(bytes).map(Self)
    }

    /// Select B now and keep the query state if E11bare needs scores later.
    pub(super) fn select(
        &self,
        shown: &[Obs<'_>],
        peak: f32,
        left: &str,
        prefix: &str,
        selected: u8,
    ) -> Option<Selection<'_>> {
        let context = self.0.context(left)?;
        let frame = bind(
            shown,
            peak,
            prefix,
            selected,
            context,
            |text| self.0.word(text),
            |tag| self.0.role(tag),
        )?;
        let mut heads = Heads::default();
        let q = frame.list();
        let b = choose_b(&q, |i, head| heads.estimate(&self.0, &q, i, head));
        Some(Selection {
            b,
            model: &self.0,
            frame,
            heads,
        })
    }
}

pub(super) struct Selection<'a> {
    pub b: [u8; 3],
    model: &'a Model,
    frame: Frame,
    heads: Heads,
}

impl Selection<'_> {
    pub(super) fn complete(mut self) -> Ballot {
        let q = self.frame.list();
        let mut scores = [[0; 3]; CAP];
        for (i, dst) in scores[..q.slots.len()].iter_mut().enumerate() {
            *dst = [model::Head::Role, model::Head::Word, model::Head::Within]
                .map(|head| self.heads.estimate(self.model, &q, i, head));
        }
        Ballot { b: self.b, scores }
    }
}

struct Frame {
    slots: [Slot; CAP],
    count: usize,
    width: u8,
    current: usize,
    context: [u32; 6],
}

impl Frame {
    fn list(&self) -> List<'_> {
        List {
            slots: &self.slots[..self.count],
            width: self.width,
            current: self.current,
            context: self.context,
        }
    }
}

fn bind(
    shown: &[Obs<'_>],
    peak: f32,
    prefix: &str,
    selected: u8,
    context: [u32; 6],
    word: impl Fn(&str) -> u32,
    role: impl Fn(&str) -> Option<(u8, bool)>,
) -> Option<Frame> {
    let n = shown.len();
    let current = usize::from(selected);
    if n > CAP || (n == 0 && current != 0) || (n != 0 && current >= n) {
        return None;
    }
    let mut frame = Frame {
        slots: std::array::from_fn(|_| Slot::default()),
        count: n,
        width: 0,
        current,
        context,
    };
    if n == 0 {
        return Some(frame);
    }
    if !peak.is_finite() || peak <= 0. || prefix.contains('\0') {
        return None;
    }
    frame.width = u8::try_from(prefix.chars().count()).ok()?;
    if frame.width == 0 || frame.width >= 32 {
        return None;
    }
    let mut positions = 0u16;
    let mut lemmas = [""; CAP];
    let mut distinct = 0;
    for (i, h) in shown.iter().enumerate() {
        let length = h.word.chars().count();
        let original = usize::from(h.original);
        if original >= CAP
            || positions & (1 << original) != 0
            || !h.raw.is_finite()
            || h.raw <= 0.
            || h.raw > peak
            || length <= usize::from(frame.width)
            || length > 32
            || !h.word.starts_with(prefix)
            || h.word.contains('\0')
            || h.lemma.contains('\0')
            || shown[..i].iter().any(|other| other.word == h.word)
        {
            return None;
        }
        positions |= 1 << original;
        let rel = h.raw / peak;
        if rel == 0. {
            return None;
        }
        let (role, marked) = role(h.tag)?;
        // Unlike the model's vocabulary ID, this equality includes unseen lemmas.
        let identity = if h.lemma.is_empty() {
            0
        } else if let Some(k) = lemmas[..distinct].iter().position(|&s| s == h.lemma) {
            k + 1
        } else {
            lemmas[distinct] = h.lemma;
            distinct += 1;
            distinct
        };
        frame.slots[i] = Slot {
            word: word(h.word),
            lemma: word(h.lemma),
            raw: h.raw,
            rel,
            role,
            length: length as u8,
            original: h.original,
            common: u8::from(h.common),
            marked: u8::from(marked),
            identity: identity as u8,
        };
    }
    Some(frame)
}

#[derive(Default)]
struct Heads {
    features: [Option<Features>; CAP],
    estimates: [[Option<u32>; 3]; CAP],
}

impl Heads {
    fn estimate(&mut self, model: &Model, q: &List<'_>, i: usize, head: model::Head) -> u32 {
        let representative = match head {
            model::Head::Word => i,
            model::Head::Role | model::Head::Within => q.slots[..=i]
                .iter()
                .position(|slot| slot.role == q.slots[i].role)
                .expect("the requested slot itself has the requested role"),
        };
        *self.estimates[representative][head as usize].get_or_insert_with(|| {
            let features = self.features[representative]
                .get_or_insert_with(|| model.features(q, representative));
            model.predict(features, head)
        })
    }
}

// choice20::initial, following decision_b.rs for the protected r70 cases.
fn initial(count: usize, current: usize) -> [u8; 3] {
    if count == 0 {
        return [ABSENT; 3];
    }
    let mut slate = [current as u8, ABSENT, ABSENT];
    for (entry, i) in slate[1..]
        .iter_mut()
        .zip((0..count).filter(|&i| i != current))
    {
        *entry = i as u8;
    }
    slate
}

// decision13::decide for r70 selected zero. Only score eligible Joint rivals.
fn choose_b(q: &List<'_>, mut estimate: impl FnMut(usize, model::Head) -> u32) -> [u8; 3] {
    use model::Head::{Role, Within, Word};

    let mut slate = initial(q.slots.len(), q.current);
    if q.current != 0 || q.slots.len() <= 1 || !(3..=10).contains(&q.width) {
        return slate;
    }
    let shown = &q.slots[..q.slots.len().min(3)];
    let previous = &shown[0];
    if previous.identity == 0 {
        return slate;
    }
    let mut best = 0;
    let mut gain = (0, 0);
    for (i, rival) in shown.iter().enumerate().skip(1) {
        if rival.identity == 0 || rival.marked == 0 || rival.role == previous.role {
            continue;
        }
        let old_spelling = estimate(0, Word);
        if old_spelling > 0 && rival.length > previous.length {
            continue;
        }
        let spelling = estimate(i, Word);
        if spelling < old_spelling {
            continue;
        }
        let head = if rival.identity == previous.identity {
            Within
        } else {
            Role
        };
        let baseline = if previous.marked > 0 {
            estimate(0, head)
        } else {
            0
        };
        let alternative = estimate(i, head);
        if alternative <= baseline {
            continue;
        }
        let key = (alternative - baseline, spelling);
        if key > gain {
            best = i;
            gain = key;
        }
    }
    slate[..=best].rotate_right(1);
    slate
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Obs<'static> = Obs {
        word: "аааб",
        lemma: "stem",
        tag: "first",
        raw: 3.,
        original: 3,
        common: false,
    };
    const SECOND: Obs<'static> = Obs {
        word: "ааав",
        tag: "second",
        raw: 2.,
        original: 1,
        common: true,
        ..FIRST
    };
    const THIRD: Obs<'static> = Obs {
        word: "аааг",
        lemma: "other stem",
        tag: "third",
        original: 0,
        ..FIRST
    };

    fn frame(shown: &[Obs<'_>], peak: f32, prefix: &str, selected: u8) -> Option<Frame> {
        bind(
            shown,
            peak,
            prefix,
            selected,
            [0; 6],
            |_| 0,
            |tag| match tag {
                "first" => Some((0, false)),
                "second" => Some((1, true)),
                "third" => Some((2, true)),
                _ => None,
            },
        )
    }

    #[test]
    fn original_raw_positions_peak_and_oov_lemma_identity_are_independent() {
        let empty_lemma = Obs { lemma: "", ..THIRD };
        let f = frame(&[FIRST, SECOND, empty_lemma], 4., "ааа", 0).unwrap();
        let q = f.list();
        assert_eq!(q.width, 3);
        assert_eq!(q.slots[0].original, 3);
        assert_eq!(q.slots[0].raw, 3.);
        assert_eq!(q.slots[0].rel, 0.75);
        assert_eq!(q.slots[1].rel, 0.5);
        assert_eq!(q.slots[1].common, 1);
        assert!(q.slots.iter().all(|slot| slot.lemma == 0));
        assert_eq!(
            [
                q.slots[0].identity,
                q.slots[1].identity,
                q.slots[2].identity
            ],
            [1, 1, 0]
        );
    }

    #[test]
    fn malformed_observations_cannot_select_a_slate() {
        assert!(frame(&[], 1., "ааа", 1).is_none());
        assert!(frame(&[FIRST; CAP + 1], 4., "ааа", 0).is_none());
        assert!(frame(&[FIRST, SECOND], 4., "ааа", 2).is_none());
        for peak in [f32::NAN, f32::INFINITY, 0., 2.] {
            assert!(frame(&[FIRST], peak, "ааа", 0).is_none());
        }
        for prefix in ["", "б", "аааб", "аа\0"] {
            assert!(frame(&[FIRST], 4., prefix, 0).is_none());
        }
        for second in [
            Obs {
                original: 3,
                ..SECOND
            },
            Obs {
                original: 12,
                ..SECOND
            },
            Obs {
                word: FIRST.word,
                ..SECOND
            },
            Obs { raw: -1., ..SECOND },
            Obs {
                raw: f32::NAN,
                ..SECOND
            },
            Obs {
                raw: f32::from_bits(1),
                ..SECOND
            },
            Obs {
                tag: "unknown",
                ..SECOND
            },
        ] {
            assert!(frame(&[FIRST, second], 4., "ааа", 0).is_none());
        }
    }

    #[test]
    fn protected_and_ineligible_branches_skip_all_inference() {
        let never = |_, _| panic!("the B branch must not score a forest");
        let empty = frame(&[], 1., "ааа", 0).unwrap();
        assert_eq!(choose_b(&empty.list(), never), [ABSENT; 3]);
        let short = frame(&[FIRST], 4., "ааа", 0).unwrap();
        assert_eq!(choose_b(&short.list(), never), [0, ABSENT, ABSENT]);
        let protected = frame(&[FIRST, SECOND, THIRD], 4., "ааа", 2).unwrap();
        assert_eq!(choose_b(&protected.list(), never), [2, 0, 1]);
        let narrow = frame(&[FIRST, SECOND, THIRD], 4., "аа", 0).unwrap();
        assert_eq!(choose_b(&narrow.list(), never), [0, 1, 2]);
        let no_lemma = frame(&[Obs { lemma: "", ..FIRST }, SECOND], 4., "ааа", 0).unwrap();
        assert_eq!(choose_b(&no_lemma.list(), never), [0, 1, ABSENT]);
        let same_role = frame(
            &[
                FIRST,
                Obs {
                    tag: FIRST.tag,
                    ..SECOND
                },
            ],
            4.,
            "ааа",
            0,
        )
        .unwrap();
        assert_eq!(choose_b(&same_role.list(), never), [0, 1, ABSENT]);
    }

    #[test]
    fn joint_uses_within_for_shared_oov_lemma_and_breaks_ties_by_order() {
        use model::Head::{Role, Within, Word};

        let input = frame(&[FIRST, SECOND, THIRD], 4., "ааа", 0).unwrap();
        let result = choose_b(&input.list(), |i, head| match (i, head) {
            (_, Word) => 4,
            (1, Within) | (2, Role) => 3,
            _ => panic!("unexpected head or slot"),
        });
        assert_eq!(result, [1, 0, 2]);
    }

    #[test]
    fn equal_or_weaker_joint_evidence_keeps_the_current_head() {
        use model::Head::{Role, Within, Word};

        let marked_old = Obs {
            tag: THIRD.tag,
            ..FIRST
        };
        let input = frame(&[marked_old, SECOND, THIRD], 4., "ааа", 0).unwrap();
        let result = choose_b(&input.list(), |i, head| match (i, head) {
            (_, Word | Within) => 3,
            (_, Role) => panic!("the other slot shares the current role"),
        });
        assert_eq!(result, [0, 1, 2]);
    }
}
