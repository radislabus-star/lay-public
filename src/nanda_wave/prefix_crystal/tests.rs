mod grammar;
mod package;

use super::*;
use sha2::{Digest, Sha256};

pub(super) fn seal(bytes: &mut Vec<u8>) {
    let h = Sha256::digest(&*bytes);
    bytes.extend_from_slice(&h);
}

fn string(out: &mut Vec<u8>, s: &str) {
    out.push(s.len().try_into().unwrap());
    out.extend_from_slice(s.as_bytes());
}

pub(super) fn forms() -> Vec<u8> {
    forms_encoded(false)
}

fn forms_encoded(narrow: bool) -> Vec<u8> {
    forms_with_roots(narrow, ["бег", "дум"])
}

fn forms_with_roots(narrow: bool, roots: [&str; 2]) -> Vec<u8> {
    let mut b = if narrow { b"LAYFORM2" } else { b"LAYFORM1" }.to_vec();
    string(&mut b, "ru-slot-v1");
    b.extend(2u32.to_le_bytes());
    for slot in ["V.Inf", "V.Pres.Plur.1"] {
        string(&mut b, slot);
    }
    b.extend(2u32.to_le_bytes());
    for (i, s) in ["ать", "аем"].into_iter().enumerate() {
        string(&mut b, "");
        string(&mut b, s);
        b.extend((i as u16).to_le_bytes());
    }
    b.extend(1u32.to_le_bytes());
    b.extend(2u32.to_le_bytes());
    for n in [2u16, 0, 1] {
        b.extend(n.to_le_bytes());
    }
    b.extend(2u32.to_le_bytes());
    for root in roots {
        string(&mut b, root);
        b.extend(0u16.to_le_bytes());
    }
    b.extend(4u32.to_le_bytes());
    for lid in 0u16..2 {
        for step in [1u8, 0] {
            if narrow {
                b.extend(lid.to_le_bytes());
                b.push(step);
            } else {
                b.extend(u32::from(lid).to_le_bytes());
                b.extend(u16::from(step).to_le_bytes());
            }
        }
    }
    seal(&mut b);
    b
}

#[test]
fn expanded_page_keeps_contextual_leaders_and_coverage() {
    let model = test_model();
    for (context, prefix, previous) in [
        ("преобразованием в самостоятельный", "выс", "высший"),
        ("сибири дальнего востока", "поволж", "поволжья"),
        ("осесть на дону", "нижн", "нижней"),
    ] {
        let baseline = model.read_bounded(context, prefix, 16).unwrap();
        assert!(baseline.choices.iter().any(|h| h.surface == previous));
        let leader = &baseline.choices[0];
        for width in [24, 32] {
            let extended = model.read_bounded(context, prefix, width).unwrap();
            let top = &extended.choices[0];
            assert_eq!(top.surface, leader.surface);
            assert_eq!(top.lemma, leader.lemma);
            assert_eq!(top.role, leader.role);
            assert_eq!(top.score.to_bits(), leader.score.to_bits());
            assert!(extended.choices.iter().any(|h| h.surface == previous));
            assert!(extended.choices.len() <= super::grammar::LIMIT);
        }
    }
}

#[test]
fn mixed_pages_keep_shared_readings_and_require_two_strict_advantages() {
    use super::grammar::LIMIT;
    fn item(n: usize, score: f32) -> Hypothesis {
        let value = format!("{n:02}");
        Hypothesis::new(value.clone(), value, "X", score)
    }
    let base = || {
        (0..LIMIT)
            .map(|i| item(i, (LIMIT - i) as f32))
            .collect::<Vec<_>>()
    };
    let extra = |score| Hypothesis::new("xtra".into(), "xtra".into(), "X", score);
    // Drop one competitor from the middle during the wider preview.
    // No other spelling may be evicted. Equal support in either dimension
    // must keep the original candidate.
    for (rank, score, accepted) in [
        (6, 7., false),
        (7, 5., false),
        (5, 6., false),
        (5, 7., true),
    ] {
        let mut wide = base();
        wide.remove(6);
        wide.insert(rank, extra(score));
        let mixed = runtime::Model::merge_pages(base(), wide, 2);
        assert_eq!(mixed.len(), LIMIT);
        assert_eq!(mixed.iter().any(|h| h.surface == "xtra"), accepted);
        assert_eq!(mixed.iter().any(|h| h.surface == "06"), !accepted);
        for keep in base().iter().filter(|h| h.surface != "06") {
            assert!(mixed
                .iter()
                .any(|h| h.surface == keep.surface && h.score.to_bits() == keep.score.to_bits()));
        }
    }
    let s = runtime::Model::merge_pages(vec![item(1, 1.)], vec![item(1, 0.5), extra(0.25)], 2);
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].score, 1.);
    assert_eq!(s[1].surface, "xtra");
    assert_eq!(s[1].score, 0.5);

    let s = runtime::Model::merge_pages(vec![item(1, 0.001)], vec![item(1, 0.4), extra(0.2)], 2);
    assert_eq!(s[0].surface, "01");
    assert_eq!(s[1].score, 0.0005);
}

#[test]
fn model_read_keeps_long_russian_extensions() {
    let model = test_model();
    let edge = "аркадакагропроммехмонтажкомплект";
    for (word, lengths) in [
        (edge, [16, 18, 19, 31]),
        ("автомотоэлектрооборудование", [10, 18, 19, 26]),
    ] {
        for typed in lengths {
            let at = word.char_indices().nth(typed).unwrap().0;
            let prefix = &word[..at];
            let readout = model.read("", prefix).unwrap();
            assert!(
                readout.choices.iter().any(|choice| choice.surface == word),
                "{prefix} should retain {word}"
            );
        }
    }

    let complete = model.read("", edge).unwrap();
    assert!(complete.terminal);
    assert!(complete.choices.is_empty());
    let beyond = model.read("", &format!("{edge}а")).unwrap();
    assert!(!beyond.terminal);
    assert!(beyond.choices.is_empty());
}

#[test]
fn long_prefix_with_competitors_uses_contextual_spelling() {
    let prefix = "абаканэнергопромстр";
    assert_eq!(prefix.chars().count(), 19);
    let result = test_model().read("новый ", prefix).unwrap();
    assert!(result.choices.len() >= 2);
    assert_eq!(result.choices[0].score.to_bits(), 1f32.to_bits());
    assert!(result.choices.iter().all(|c| c.surface.starts_with(prefix)));
}

#[test]
fn ranked_preview_keeps_all_russian_split_lengths() {
    let root = format!("шаг{}ё", "а".repeat(25));
    let word = format!("{root}ать");
    assert_eq!(word.chars().count(), 32);
    let forms = forms_with_roots(false, ["бег", &root]);
    let relations = relations_encoded(17, "", b"LAYRELA6");
    let m = Morphology::open(&forms).unwrap();
    let r = Relations::open(&relations).unwrap();
    let predictor = Predictor::new(Some(&m), Some(&r)).unwrap();
    let indexed = Predictor::new(Some(&m), Some(&r))
        .unwrap()
        .prepare(false, true)
        .unwrap();
    let history = PersonalHistory::default();
    for (at, _) in word.char_indices().skip(1) {
        let (prefix, suffix) = word.split_at(at);
        let full = predictor
            .suggest(Mode::Field, "", prefix, &history, true)
            .unwrap();
        let preview = indexed
            .field_preview("", prefix, suffix.chars().count())
            .unwrap();
        let expected = full
            .choices
            .iter()
            .find(|choice| choice.surface == word)
            .unwrap();
        let actual = preview
            .choices
            .iter()
            .find(|choice| choice.surface == word)
            .unwrap_or_else(|| panic!("missing {prefix} + {suffix} in ranked preview"));
        assert_eq!(
            (&actual.lemma, &actual.role, actual.score.to_bits()),
            (&expected.lemma, &expected.role, expected.score.to_bits()),
            "{prefix} + {suffix}"
        );
    }
}

fn forms_with_indexed_prefix(narrow: bool) -> Vec<u8> {
    let alphabet: Vec<_> = ('а'..='я').chain(['ё']).collect();
    let mut keys = vec!["бег".to_owned()];
    for &a in &alphabet {
        for &b in &alphabet {
            keys.push(format!("бега{a}{b}"));
        }
    }
    let count = keys.len() as u32;
    let mut bytes = if narrow { b"LAYFORM2" } else { b"LAYFORM1" }.to_vec();
    string(&mut bytes, "ru-slot-v1");
    bytes.extend(1_u32.to_le_bytes());
    string(&mut bytes, "V.Inf");

    bytes.extend(1_u32.to_le_bytes());
    string(&mut bytes, "");
    string(&mut bytes, "");
    bytes.extend(0_u16.to_le_bytes());

    bytes.extend(1_u32.to_le_bytes());
    bytes.extend(count.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(0_u16.to_le_bytes());

    bytes.extend(count.to_le_bytes());
    for key in keys {
        string(&mut bytes, &key);
        bytes.extend(0_u16.to_le_bytes());
    }

    bytes.extend(count.to_le_bytes());
    for root in 0..count {
        if narrow {
            bytes.extend((root as u16).to_le_bytes());
            bytes.push(0);
        } else {
            bytes.extend(root.to_le_bytes());
            bytes.extend(0_u16.to_le_bytes());
        }
    }
    seal(&mut bytes);
    bytes
}

#[test]
fn indexed_prefixes_preserve_results_and_exclude_exact_spellings() {
    let bytes = relations_encoded(17, "", b"LAYRELA6");
    let r = Relations::open(&bytes).unwrap();
    let history = PersonalHistory::default();
    for narrow in [false, true] {
        let bytes = forms_with_indexed_prefix(narrow);
        let m = Morphology::open(&bytes).unwrap();
        assert!(m.range("бег").len() > 512);
        let plain = Predictor::new(Some(&m), Some(&r)).unwrap();
        let indexed = Predictor::new(Some(&m), Some(&r))
            .unwrap()
            .prepare(false, true)
            .unwrap();
        assert_eq!(plain.index_bytes(), 0);
        assert!(indexed.index_bytes() >= 157_220);

        for prefix in [
            "б",
            "бе",
            "бег",
            "бега",
            "бегаа",
            "бегам",
            "бегать",
            "я",
            "ё",
        ] {
            for full in [false, true] {
                let a = plain
                    .suggest(Mode::Field, "бегаем", prefix, &history, full)
                    .unwrap();
                let b = indexed
                    .suggest(Mode::Field, "бегаем", prefix, &history, full)
                    .unwrap();
                if full || m.range(prefix).len() <= 512 {
                    assert_eq!(a.examined, b.examined, "{prefix}");
                }
                assert_eq!(a.choices.len(), b.choices.len(), "{prefix}");
                for (x, y) in a.choices.iter().zip(&b.choices) {
                    assert_ne!(y.surface, prefix);
                    assert_eq!(
                        (
                            &x.surface,
                            &x.lemma,
                            &x.role,
                            x.score.to_bits(),
                            x.lemma_tie
                        ),
                        (
                            &y.surface,
                            &y.lemma,
                            &y.role,
                            y.score.to_bits(),
                            y.lemma_tie
                        ),
                        "{prefix}"
                    );
                }
            }
        }
    }
}

#[test]
fn shared_operator_advances_both_roots_without_replacing_the_prefix() {
    let data = forms();
    let m = Morphology::open(&data).unwrap();
    let p = Predictor::new(Some(&m), None).unwrap();
    for (prefix, expected) in [
        ("бега", ["бегаем", "бегать"]),
        ("дума", ["думаем", "думать"]),
    ] {
        let r = p
            .suggest(Mode::Forms, "", prefix, &Default::default(), true)
            .unwrap();
        assert_eq!(r.examined, 2);
        assert_eq!(
            r.choices
                .iter()
                .map(|x| x.surface.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(r.choices[0].lemma, r.choices[1].lemma);
        let short = p
            .suggest(Mode::Forms, "", prefix, &Default::default(), false)
            .unwrap();
        assert_eq!(short.choices[0].surface, r.choices[0].surface);
    }
    for prefix in ["", "думаем", "дуя", "д у", "abc", "дума."] {
        assert!(p
            .suggest(Mode::Forms, "", prefix, &Default::default(), true)
            .unwrap()
            .choices
            .is_empty())
    }
    for mode in [Mode::Pair, Mode::NoPhase] {
        assert!(p
            .suggest(mode, "", "дум", &Default::default(), true)
            .is_err());
    }
}

#[test]
fn bad_checksum_bad_reference_and_wrong_kind_fail_closed() {
    for narrow in [false, true] {
        let data = forms_encoded(narrow);
        assert!(Relations::open(&data).is_err());
        for end in 0..data.len() {
            assert!(Morphology::open(&data[..end]).is_err());
        }
        let mut bad = data[..data.len() - 32].to_vec();
        let n = bad.len();
        bad[n - 1] = 0xFF;
        seal(&mut bad);
        assert!(Morphology::open(&bad).is_err());
        bad[n - 1] = 0;
        assert!(Morphology::open(&bad).is_err());
        bad.truncate(n - 1);
        seal(&mut bad);
        assert!(Morphology::open(&bad).is_err());
    }
}

#[test]
fn narrow_postings_require_every_licensed_pair_once() {
    let data = forms_encoded(true);
    let body = &data[..data.len() - 32];
    let last = body.len() - 3;
    for (tail, expected) in [
        ([2, 0, 0], "posting outside root table"),
        ([1, 0, 2], "invalid form index"),
        ([1, 0, 1], "unsorted or duplicate posting"),
    ] {
        let mut malformed = body[..last].to_vec();
        malformed.extend(tail);
        seal(&mut malformed);
        assert_eq!(Morphology::open(&malformed).err(), Some(expected));
    }
    let mut missing = body[..last].to_vec();
    let count = body.len() - 4 * 3 - 4;
    missing[count..count + 4].copy_from_slice(&3u32.to_le_bytes());
    seal(&mut missing);
    assert_eq!(
        Morphology::open(&missing).err(),
        Some("incomplete paradigm index")
    );
}

#[test]
fn profile_is_not_allowed_to_vote_twice() {
    let item = ("читать".to_owned(), "читаем".to_owned(), 4);
    assert!(PersonalHistory::from_counts([item.clone(), item]).is_err());
    assert!(PersonalHistory::from_counts([("a".into(), "ab".into(), 1)]).is_err());
}

fn histogram(dst: &mut Vec<u8>, values: &[(u16, u32)]) {
    dst.extend((values.len() as u16).to_le_bytes());
    for &(k, n) in values {
        dst.extend(k.to_le_bytes());
        dst.extend(n.to_le_bytes())
    }
}

// The noun homograph is deliberately much more frequent. Both verb
// readings share a paradigm and their spelling is also in the observation
// table. No part of this fixture is a runtime preference.
fn relations(extra: u32, malformed: &str) -> Vec<u8> {
    relations_encoded(extra, malformed, b"LAYRELA1")
}

pub(super) fn relations_encoded(extra: u32, malformed: &str, magic: &[u8; 8]) -> Vec<u8> {
    let at = malformed == "context_at";
    let malformed = if at { "context_tie" } else { malformed };
    let (one, three) = match (malformed, extra) {
        ("context_tie", 16_777_217) => (16_777_216, 2),
        ("context_tie", 11) => (11, if at { 2 } else { 1 }),
        _ => (1, 1),
    };
    let packed = magic == b"LAYRELA7";
    let inference_only = packed || magic == b"LAYRELA6";
    let narrow = inference_only || magic == b"LAYRELA5";
    let mut b = magic.to_vec();
    string(&mut b, "ru-slot-v1");
    b.extend(3u32.to_le_bytes());
    for s in ["V.Inf", "V.Pres.Plur.1", "N.Nom.Sing.Masc"] {
        string(&mut b, s);
    }
    b.extend(2u32.to_le_bytes());
    let long_lemma = "я".repeat(48);
    for (i, key) in ["бегать", "думать"].into_iter().enumerate() {
        let key = match (i, malformed) {
            (1, "long_lemma") => long_lemma.as_str(),
            (1, "lemma_repeat_key") => "бегать",
            (1, "lemma_order") => "а",
            _ => key,
        };
        string(&mut b, key);
        b.push(match (i, malformed) {
            (1, "lemma_cluster") => 2,
            (1, "context_tie") => 0,
            _ => 1,
        });
        if i == 1 && malformed == "lemma_empty_slots" {
            histogram(&mut b, &[]);
            continue;
        }
        let mut row = vec![(0, 1), (1, 3)];
        if i == 0 {
            row[0].1 = one;
            row.push((2, extra));
        } else if malformed == "context_tie" {
            row[0].1 = 1 + three;
        }
        histogram(&mut b, &row);
    }
    b.extend(4u32.to_le_bytes());
    for (i, key) in ["бегаем", "бегать", "думаем", "думать"]
        .into_iter()
        .enumerate()
    {
        let key = match (i, malformed) {
            (2, "surface_repeat") => "бегать",
            (2, "surface_order") => "а",
            _ => key,
        };
        let word_start = b.len();
        string(&mut b, key);
        if i == 2 && malformed == "surface_utf8" {
            *b.last_mut().unwrap() = 0xff;
        }
        let mut entries = if i % 2 == 0 {
            vec![(1u16, 3u32)]
        } else {
            vec![(0, 1)]
        };
        if i == 0 {
            match malformed {
                "repeat" => entries = vec![(1, 1), (1, 2)],
                "missing" | "cross_lemma" => entries[0].1 = 2,
                "excess" => entries[0].1 = 4,
                "zero" => entries[0].1 = 0,
                "role" => entries[0].0 = 255,
                _ => {}
            }
        }
        if i == 1 {
            entries.push((2, extra));
            if malformed == "context_tie" {
                entries[0].1 = one;
                entries.push((0, three));
            }
        }
        if i == 2 && malformed == "foreign" {
            entries[0].0 = 2;
        }
        if i == 2 && malformed == "cross_lemma" {
            entries[0].1 = 4;
        }
        let count = entries.len() as u16;
        let count_bytes = if packed {
            let maximum = entries.iter().map(|&(_, n)| n).max().unwrap();
            let width = if i == 0 && malformed == "packed_padding" {
                2_usize
            } else {
                ((u32::BITS - maximum.leading_zeros()) as usize)
                    .div_ceil(8)
                    .max(1)
            };
            if count == 1 {
                b[word_start] |= ((width & 1) | ((width & 2) << 6)) as u8;
            } else {
                b.extend((count | (((width - 1) as u16) << 10)).to_le_bytes());
            }
            width
        } else {
            b.extend(count.to_le_bytes());
            3
        };
        for (j, (t, n)) in entries.into_iter().enumerate() {
            let lemma = if i == 1 && j == 2 && malformed == "context_tie" {
                1
            } else {
                i as u32 / 2
            };
            if narrow {
                let lemma = if i == 0 && malformed == "lemma" {
                    u16::MAX
                } else {
                    lemma as u16
                };
                b.extend(lemma.to_le_bytes());
                b.push(t.try_into().unwrap());
                b.extend(&n.to_le_bytes()[..count_bytes]);
            } else {
                b.extend(lemma.to_le_bytes());
                b.extend(t.to_le_bytes());
                b.extend(n.to_le_bytes());
            }
        }
        if !inference_only {
            histogram(&mut b, &[]);
        }
    }
    if !inference_only {
        b.extend(1u32.to_le_bytes());
        b.extend(0u16.to_le_bytes());
        b.extend(u16::MAX.to_le_bytes());
        histogram(&mut b, &[(0, 1)]);
    }
    if magic == b"LAYRELA1" {
        b.extend([1, if malformed == "scale" { 1 } else { 32 }]);
        b.extend([0u8; 2 * 3 * 2 * 6]);
    } else {
        const WIDTH: usize = 24;
        const HIDDEN: usize = 64;
        const ROLES: usize = 3;
        const GROUPS: usize = 2;
        b.extend([1, if malformed == "scale" { 2 } else { 0 }]);
        b.extend([WIDTH as u8, HIDDEN as u8]);
        let nonneutral = malformed == "nonneutral_residuals";
        let residual_rows = if nonneutral { 3_usize } else { 1 };
        b.extend((residual_rows as u32).to_le_bytes());
        if packed {
            let mask = if nonneutral { 5_u64 } else { 0 };
            b.extend(mask.to_le_bytes());
            b.extend(0_u16.to_le_bytes());
        } else {
            for id in if nonneutral {
                [1_u16, 0, 2, 0]
            } else {
                [0_u16; 4]
            } {
                b.extend(id.to_le_bytes());
            }
        }
        let weights = (ROLES + GROUPS + residual_rows) * WIDTH
            + WIDTH * 3 * HIDDEN
            + HIDDEN
            + ROLES * (HIDDEN + 1)
            + GROUPS * HIDDEN;
        let weight_start = b.len();
        b.resize(weight_start + weights * 4, 0);
        if nonneutral {
            let residual = (ROLES + GROUPS) * WIDTH;
            let map = residual + residual_rows * WIDTH;
            let slots = map + (WIDTH * 3 + 1) * HIDDEN;
            for (index, v) in [
                (residual + WIDTH, 0.75_f32),
                (residual + WIDTH * 2, -0.5_f32),
                (map, 0.5_f32),
                (slots, 0.25_f32),
            ] {
                let offset = weight_start + index * 4;
                b[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    seal(&mut b);
    b
}

#[test]
fn lemma_offsets_preserve_key_cluster_and_slot_order() {
    for magic in [b"LAYRELA1", b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
        let bytes = relations_encoded(17, "long_lemma", magic);
        let r = Relations::open(&bytes).unwrap();
        assert_eq!(r.snapshot, &bytes[bytes.len() - 32..]);
        let long = "я".repeat(48);
        assert_eq!(r.lemmas.len(), 2);
        assert!(r.lemmas.clusters().eq([1, 1]));
        assert_eq!(r.lemmas.key(0), "бегать");
        assert_eq!(r.lemmas.key(1), long);
        assert_eq!(r.root("бегать"), Some(0));
        assert_eq!(r.root(&long), Some(1));
        assert_eq!(r.root("думать"), None);
        assert!(r.slot_counts(0).eq([(0, 1), (1, 3), (2, 17)]));
        assert!(r.slot_counts(1).eq([(0, 1), (1, 3)]));
    }
}

#[test]
fn invalid_lemma_metadata_is_rejected_with_a_valid_checksum() {
    for magic in [b"LAYRELA1", b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
        for (input, failure) in [
            ("lemma_repeat_key", "invalid lemma key"),
            ("lemma_order", "invalid lemma key"),
            ("lemma_empty_slots", "invalid lemma key"),
            ("lemma_cluster", "incompatible group table"),
        ] {
            let bytes = relations_encoded(17, input, magic);
            assert_eq!(Relations::open(&bytes).err(), Some(failure));
        }
    }
}

#[test]
fn observed_offsets_preserve_boundaries_and_reading_order() {
    for magic in [b"LAYRELA1", b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
        let bytes = relations_encoded(17, "", magic);
        let r = Relations::open(&bytes).unwrap();
        let words = ["бегаем", "бегать", "думаем", "думать"];
        let expected = [
            vec![(0, 1, 3)],
            vec![(0, 0, 1), (0, 2, 17)],
            vec![(1, 1, 3)],
            vec![(1, 0, 1)],
        ];
        for (start, word) in words.iter().enumerate() {
            assert_eq!(r.forms.at(start).text(), *word);
            assert!(r
                .forms
                .iter_from(start)
                .map(|w| w.text())
                .eq(words[start..].iter().copied()));
            assert!(r
                .readings(r.form(word).unwrap())
                .eq(expected[start].iter().copied()));
        }
        assert_eq!(r.forms.iter_from(words.len()).len(), 0);
        let prefix = "бег".as_bytes();
        assert_eq!(r.forms.partition_point(|word| word <= prefix), 0);
        assert_eq!(
            r.forms
                .partition_point(|word| word <= prefix || word.starts_with(prefix)),
            2
        );
        let last = "думать".as_bytes();
        assert_eq!(r.forms.partition_point(|word| word <= last), words.len());
        for absent in ["", "а", "бег", "думая", "я"] {
            assert!(r.form(absent).is_none());
        }
    }
}

#[test]
fn invalid_spelling_offsets_are_rejected_before_publication() {
    for magic in [b"LAYRELA1", b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
        for (input, failure) in [
            ("surface_repeat", "invalid surface index"),
            ("surface_order", "invalid surface index"),
            ("surface_utf8", "invalid UTF-8"),
        ] {
            let bytes = relations_encoded(17, input, magic);
            assert_eq!(Relations::open(&bytes).err(), Some(failure));
        }
    }
}

#[test]
fn relation_totals_and_analysis_links_are_verified_even_with_a_valid_trailer() {
    for case in ["repeat", "missing", "foreign", "scale"] {
        assert!(Relations::open(&relations(40, case)).is_err(), "{case}");
        assert!(
            Relations::open(&relations_encoded(40, case, b"LAYRELA5")).is_err(),
            "{case}"
        );
    }
}

#[test]
fn narrow_analysis_binding_rejects_resealed_rows_at_the_validation_site() {
    for (case, expected) in [
        ("repeat", "duplicate or invalid analysis"),
        ("zero", "duplicate or invalid analysis"),
        ("excess", "excess surface mass"),
        ("missing", "missing surface mass"),
        ("foreign", "unbound surface"),
        ("lemma", "unbound surface"),
        ("role", "unbound surface"),
    ] {
        let data = relations_encoded(40, case, b"LAYRELA5");
        assert_eq!(Relations::open(&data).err(), Some(expected), "{case}");
    }
}

#[test]
fn surface_mass_cannot_move_between_lemmas_in_the_same_role() {
    for magic in [b"LAYRELA1", b"LAYRELA5", b"LAYRELA6"] {
        assert!(Relations::open(&relations_encoded(40, "", magic)).is_ok());
        let shifted = relations_encoded(40, "cross_lemma", magic);
        assert_eq!(Relations::open(&shifted).err(), Some("excess surface mass"));
    }
}

#[test]
fn narrow_relation_tables_reject_an_unaddressable_inventory() {
    let mut data = b"LAYRELA5\x0aru-slot-v1".to_vec();
    data.extend(257u32.to_le_bytes());
    for index in 0..257 {
        string(&mut data, &format!("V{index}"));
    }
    seal(&mut data);
    assert_eq!(
        Relations::open(&data).err(),
        Some("narrow analysis role out of bounds")
    );

    let mut data = b"LAYRELA5\x0aru-slot-v1".to_vec();
    data.extend(1u32.to_le_bytes());
    string(&mut data, "V");
    data.extend(65_537u32.to_le_bytes());
    data.resize(data.len() + 65_537, 0);
    seal(&mut data);
    assert_eq!(Relations::open(&data).err(), Some("invalid item count"));
}

fn trace_hint_package(m: &Morphology<'_>, r: &Relations<'_>) -> Vec<u8> {
    let mut bytes = b"LAYHINT3".to_vec();
    string(&mut bytes, "ru-slot-v1");
    bytes.extend(m.snapshot);
    bytes.extend(r.snapshot);
    bytes.extend([0; 4]); // Two relation lemmas and two morphology roots.
    bytes.extend([0, 1, 0, 1, 0]); // Joint head and one residual lane.
    bytes.extend(4.0_f32.to_le_bytes());
    for i in 0..52 {
        let w: f32 = match i {
            15 => 0.6,  // Prefix length.
            32 => 0.25, // Candidate base log-score.
            _ => 0.0,
        };
        bytes.extend(w.to_le_bytes());
    }
    bytes.extend(0.0_f32.to_le_bytes());
    bytes.extend(1.0_f32.to_le_bytes());
    bytes.extend([0; 3 * 4]); // Role biases.
    for rows in [3_u32, 1, 4, 2, 3, 2, 1156, 1156, 4] {
        bytes.extend(rows.to_le_bytes());
        bytes.resize(bytes.len() + rows as usize * 24 * 4, 0);
    }
    bytes.resize(bytes.len() + 4 * 24 * (72 + 1) * 4, 0);
    seal(&mut bytes);
    bytes
}

#[test]
fn prepared_heads_keep_length_and_each_current_personal_history() {
    let mut forms_bytes = forms_encoded(true);
    forms_bytes.truncate(forms_bytes.len() - 32);
    forms_bytes[..8].copy_from_slice(b"LAYFORM3");
    // Four three-byte postings in one raw page.
    let page_bytes = 12_u32;
    let directory = forms_bytes.len() - page_bytes as usize;
    forms_bytes.splice(
        directory..directory,
        [0_u32, page_bytes].into_iter().flat_map(u32::to_le_bytes),
    );
    seal(&mut forms_bytes);
    let relation_bytes = relations_encoded(17, "nonneutral_residuals", b"LAYRELA7");
    let m = Morphology::open(&forms_bytes).unwrap();
    let r = Relations::open(&relation_bytes).unwrap();
    let mut predictor = Predictor::new(Some(&m), Some(&r))
        .unwrap()
        .prepare(true, true)
        .unwrap();
    predictor.with_adjust(&trace_hint_package(&m, &r)).unwrap();

    let empty = PersonalHistory::default();
    let personal = PersonalHistory::from_counts([("бегать".into(), "бегаем".into(), 30)]).unwrap();
    let context = "бегать";
    let same = |a: &Readout, b: &Readout| {
        assert_eq!(a.examined, b.examined);
        assert_eq!(a.choices.len(), b.choices.len());
        for (x, y) in a.choices.iter().zip(&b.choices) {
            assert_eq!(
                (
                    &x.surface,
                    &x.lemma,
                    &x.role,
                    x.score.to_bits(),
                    x.lemma_tie
                ),
                (
                    &y.surface,
                    &y.lemma,
                    &y.role,
                    y.score.to_bits(),
                    y.lemma_tie
                )
            );
            assert_eq!((x.seen_at, x.meta), (y.seen_at, y.meta));
        }
    };
    let (first, prepared) = predictor
        .suggest_and_prepare(Mode::Field, context, "б", &empty)
        .unwrap();
    let mut prepared = prepared.expect("learned prepared context");
    same(
        &first,
        &predictor
            .suggest(Mode::Field, context, "б", &empty, false)
            .unwrap(),
    );
    let second = prepared.suggest("бе", &empty).unwrap();
    same(
        &second,
        &predictor
            .suggest(Mode::Field, context, "бе", &empty, false)
            .unwrap(),
    );
    let score_for = |r: &Readout| {
        r.choices
            .iter()
            .find(|h| h.surface == "бегаем")
            .unwrap()
            .score
            .to_bits()
    };
    assert_ne!(score_for(&first), score_for(&second));

    for (prefix, history) in [
        ("бег", &personal),
        ("бега", &empty),
        ("бегат", &personal),
        ("бегать", &empty),
    ] {
        same(
            &prepared.suggest(prefix, history).unwrap(),
            &predictor
                .suggest(Mode::Field, context, prefix, history, false)
                .unwrap(),
        );
    }
    assert!(prepared
        .suggest("бегать", &personal)
        .unwrap()
        .choices
        .is_empty());
    let plain = predictor
        .suggest(Mode::Field, context, "бег", &empty, false)
        .unwrap();
    let offered = predictor
        .suggest(Mode::Field, context, "бег", &personal, false)
        .unwrap();
    assert_ne!(score_for(&plain), score_for(&offered));

    let context = "бегаем";
    let (fresh, reused) = predictor
        .suggest_and_prepare(Mode::Field, context, "б", &empty)
        .unwrap();
    same(
        &fresh,
        &predictor
            .suggest(Mode::Field, context, "б", &empty, false)
            .unwrap(),
    );
    same(
        &reused.unwrap().suggest("бе", &personal).unwrap(),
        &predictor
            .suggest(Mode::Field, context, "бе", &personal, false)
            .unwrap(),
    );
}

#[test]
fn narrow_snapshots_preserve_scores_order_and_personal_readings() {
    let forms_wide = forms();
    let forms_narrow = forms_encoded(true);
    let relations_wide = relations_encoded(0xFF_FFFF, "", b"LAYRELA3");
    let relations_narrow = relations_encoded(0xFF_FFFF, "", b"LAYRELA5");
    let wide_forms = Morphology::open(&forms_wide).unwrap();
    let narrow_forms = Morphology::open(&forms_narrow).unwrap();
    let wide_relations = Relations::open(&relations_wide).unwrap();
    let narrow_relations = Relations::open(&relations_narrow).unwrap();
    let wide = Predictor::new(Some(&wide_forms), Some(&wide_relations))
        .unwrap()
        .prepare(false, true)
        .unwrap();
    let narrow = Predictor::new(Some(&narrow_forms), Some(&narrow_relations))
        .unwrap()
        .prepare(false, true)
        .unwrap();
    let history = PersonalHistory::from_counts([("бегать".into(), "бегаем".into(), 5)]).unwrap();
    for (mode, prefix) in [(Mode::Field, "бег"), (Mode::Grammar, "дум")] {
        for full in [false, true] {
            let a = wide
                .suggest(mode, "бегаем", prefix, &history, full)
                .unwrap();
            let b = narrow
                .suggest(mode, "бегаем", prefix, &history, full)
                .unwrap();
            assert!(!a.choices.is_empty());
            assert_eq!(a.examined, b.examined);
            assert_eq!(a.choices.len(), b.choices.len());
            for (x, y) in a.choices.iter().zip(&b.choices) {
                assert_eq!(
                    (
                        &x.surface,
                        &x.lemma,
                        &x.role,
                        x.score.to_bits(),
                        x.lemma_tie
                    ),
                    (
                        &y.surface,
                        &y.lemma,
                        &y.role,
                        y.score.to_bits(),
                        y.lemma_tie
                    )
                );
            }
        }
    }
}

#[test]
fn packed_relations_match_the_inference_snapshot_with_distinct_residuals() {
    let buf = forms();
    let forms = Morphology::open(&buf).unwrap();
    let old = relations_encoded(0xff_ffff, "nonneutral_residuals", b"LAYRELA6");
    let packed = relations_encoded(0xff_ffff, "nonneutral_residuals", b"LAYRELA7");
    let old = Relations::open(&old).unwrap();
    let packed = Relations::open(&packed).unwrap();
    let a = Predictor::new(Some(&forms), Some(&old))
        .unwrap()
        .prepare(true, true)
        .unwrap();
    let b = Predictor::new(Some(&forms), Some(&packed))
        .unwrap()
        .prepare(true, true)
        .unwrap();
    let history = PersonalHistory::from_counts([("бегать".into(), "бегаем".into(), 5)]).unwrap();
    for mode in [
        Mode::Field,
        Mode::FieldSlots,
        Mode::FieldDc,
        Mode::FieldReverse,
        Mode::FieldObserved,
    ] {
        for context in ["", "бегаем", "думаем", "бегать"] {
            for prefix in ["бег", "дум"] {
                for full in [false, true] {
                    let x = a.suggest(mode, context, prefix, &history, full).unwrap();
                    let y = b.suggest(mode, context, prefix, &history, full).unwrap();
                    assert_eq!(x.examined, y.examined);
                    assert_eq!(x.choices.len(), y.choices.len());
                    for (left, right) in x.choices.iter().zip(&y.choices) {
                        assert_eq!(
                            (&left.surface, &left.lemma, &left.role),
                            (&right.surface, &right.lemma, &right.role)
                        );
                        assert_eq!(left.score.to_bits(), right.score.to_bits());
                        assert_eq!(
                            (left.lemma_tie, left.meta, left.seen_at),
                            (right.lemma_tie, right.meta, right.seen_at)
                        );
                    }
                }
            }
        }
    }
    assert!(b.suggest(Mode::Grammar, "", "", &history, false).is_err());
}

#[test]
fn packed_relations_reject_resealed_noncanonical_support_width() {
    let bytes = relations_encoded(17, "packed_padding", b"LAYRELA7");
    assert_eq!(
        Relations::open(&bytes).err(),
        Some("non-canonical reading width")
    );
}

#[test]
fn readings_survive_until_projection_and_personal_evidence_is_applied_once() {
    let f = forms();
    let b = relations(400, "");
    let r = Relations::open(&b).unwrap();
    let m = Morphology::open(&f).unwrap();
    let p = Predictor::new(Some(&m), Some(&r)).unwrap();
    let single = Predictor::new(None, Some(&r)).unwrap();
    let empty = PersonalHistory::default();
    let personal = PersonalHistory::from_counts([("бегать".into(), "бегаем".into(), 3)]).unwrap();
    let other = PersonalHistory::from_counts([("думать".into(), "бегаем".into(), 999)]).unwrap();
    let standalone = single
        .suggest(Mode::Relations, "", "бег", &empty, true)
        .unwrap();
    let joint = p.suggest(Mode::Pair, "", "бег", &empty, true).unwrap();
    assert_eq!(joint.choices.len(), 3);
    assert_eq!(standalone.choices.len(), 3);
    assert_eq!(
        joint
            .choices
            .iter()
            .filter(|x| x.surface == "бегать")
            .count(),
        2
    );
    for mode in [Mode::Pair, Mode::Relations, Mode::Direct] {
        let full = p.suggest(mode, "", "бег", &personal, true).unwrap();
        let short = p.suggest(mode, "", "бег", &personal, false).unwrap();
        let unlicensed = p.suggest(mode, "", "бег", &other, true).unwrap();
        assert_eq!(short.choices.len(), 2);
        for x in &joint.choices {
            let get = |v: &Readout| {
                v.choices
                    .iter()
                    .find(|y| y.surface == x.surface && y.role == x.role)
                    .unwrap()
                    .score
            };
            let scale = if x.surface == "бегаем" { 2. } else { 1. };
            assert_eq!(get(&standalone), x.score);
            assert_eq!(get(&unlicensed), x.score);
            assert_eq!(get(&full), x.score * scale);
        }
        for x in short.choices {
            assert_eq!(
                x.score,
                full.choices
                    .iter()
                    .find(|y| y.surface == x.surface)
                    .unwrap()
                    .score
            );
        }
    }
    // A standalone relation control must ignore a loaded morphology.
    let a = single
        .suggest(Mode::Relations, "бег", "дум", &empty, true)
        .unwrap();
    let b = p
        .suggest(Mode::Relations, "бег", "дум", &empty, true)
        .unwrap();
    assert_eq!(
        a.choices.iter().map(|x| x.score).collect::<Vec<_>>(),
        b.choices.iter().map(|x| x.score).collect::<Vec<_>>()
    );
}

#[test]
fn unrelated_part_of_speech_does_not_inflate_a_lexical_prior() {
    let first = relations(1, "");
    let second = relations(10000, "");
    let a = Relations::open(&first).unwrap();
    let b = Relations::open(&second).unwrap();
    for role in 0..2 {
        assert_eq!(a.prior(Some(0), role, 1), b.prior(Some(0), role, 1));
        assert_eq!(a.prior(Some(0), role, 1), a.prior(Some(1), role, 1));
    }
}

#[test]
fn context_leaders_keep_the_first_tie_and_the_same_grammar_bits() {
    for magic in [b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"] {
        for (mass, expected_recent) in [(1, [1, 1, 1]), (2, [1, 1, 3])] {
            let bytes = relations_encoded(mass, "context_tie", magic);
            let r = Relations::open(&bytes).unwrap();
            let text = "думать. бегаем неизвестное БЕГАТЬ";
            let plain = r
                .context(text, Mode::Field, None, false, |_| vec![])
                .unwrap();
            let seeded = r
                .context(text, Mode::Field, None, true, |_| vec![])
                .unwrap();
            assert_eq!(
                seeded.forms.map(|form| (form.surface, form.reading)),
                [(2, expected_recent), (0, [0; 3]), (1, [1, 1, 2])]
            );
            assert_eq!(plain.forms.map(|form| form.surface), [0; 3]);
            assert!(plain
                .grammar
                .iter()
                .map(|p| p.to_bits())
                .eq(seeded.grammar.iter().map(|p| p.to_bits())));
            for role in 0..r.tags.len() {
                assert_eq!(plain.upper(role).to_bits(), seeded.upper(role).to_bits());
            }
        }
    }
}

#[test]
fn context_normalizes_each_of_the_last_three_words_without_crossing_a_stop() {
    let b = relations(40, "");
    let r = Relations::open(&b).unwrap();
    let context = |s| {
        r.context(s, Mode::Grammar, None, false, |_| Vec::new())
            .unwrap()
            .grammar
    };
    let base = context("думать");
    assert_ne!(base, context(""));
    for text in ["Думать", "ДУМАТЬ", "ДуМаТь", "бегать. ДУМАТЬ "] {
        assert_eq!(context(text), base, "{text}");
    }
    assert_eq!(context("думать!"), context(""));
    let unknown = std::cell::RefCell::new(Vec::new());
    r.context(
        "дальше? ещё Раз, ИДЁТ ЁЖ",
        Mode::Grammar,
        None,
        false,
        |word| {
            unknown.borrow_mut().push(word.to_owned());
            Vec::new()
        },
    )
    .unwrap();
    assert_eq!(unknown.into_inner(), ["ёж", "идёт", "раз"]);
}
