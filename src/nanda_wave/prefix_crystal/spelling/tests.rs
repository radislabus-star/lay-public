use super::super::package::Package;
use super::*;
use std::collections::BTreeSet;

fn alternatives(prefix: &str, tails: &[&str]) -> Vec<Hypothesis> {
    tails
        .iter()
        .enumerate()
        .map(|(i, tail)| Hypothesis {
            surface: format!("{prefix}{tail}"),
            lemma: i.to_string(),
            role: format!("role-{i}"),
            score: 0.25 + (i % 3) as f32 * 0.125,
            lemma_tie: i % 2 == 0,
            role_tie: i % 3 == 0,
            seen_at: None,
            meta: (Some(i), i, None),
        })
        .collect()
}

fn trace_of(prefix: &str) -> Trace {
    let mut trace = Trace::default();
    for c in prefix.chars() {
        trace.push(number(c));
    }
    trace
}

// Independent left-to-right accumulation used before sharing. Only the
// distribution for the supplied prefix is reused, even for identical words.
fn linear(
    items: &[Hypothesis],
    prefix: &str,
    mut step: impl FnMut(Trace) -> Distribution,
) -> [Sums; LIMIT] {
    let start = trace_of(prefix);
    let common = step(start);
    let mut scores = [[0.; 2]; LIMIT];
    for (slot, item) in scores.iter_mut().zip(items) {
        let mut trace = start;
        let mut tail = item.surface[prefix.len()..].chars().map(number);
        let first = tail.next().unwrap();
        let mut conditional = common[0][first as usize];
        let mut blank = common[1][first as usize];
        trace.push(first);
        for c in tail.chain(std::iter::once(0)) {
            let d = step(trace);
            conditional += d[0][c as usize];
            blank += d[1][c as usize];
            if c != 0 {
                trace.push(c);
            }
        }
        *slot = [conditional, blank];
    }
    scores
}

fn bits(scores: [Sums; LIMIT]) -> [[u32; 2]; LIMIT] {
    scores.map(|pair| pair.map(f32::to_bits))
}

fn check_work(prefix: &str, tails: &[&str]) {
    let items = alternatives(prefix, tails);
    let mut prefixes = BTreeSet::from([prefix]);
    let mut old_calls = 1;
    for item in &items {
        for end in (prefix.len() + 2..=item.surface.len()).step_by(2) {
            prefixes.insert(&item.surface[..end]);
            old_calls += 1;
        }
    }
    let mut expected = prefixes
        .iter()
        .map(|s| trace_of(s).rows())
        .collect::<Vec<_>>();
    let mut actual = Vec::new();
    let tails = validate_tails(prefix, &items).unwrap();
    assert_eq!(
        matches!(&tails, Tails::Independent(_)),
        old_calls == prefixes.len()
    );
    let synthetic = |trace: Trace| -> Distribution {
        let row = trace.rows()[4] as f32;
        std::array::from_fn(|r| {
            std::array::from_fn(|c| -(row + (1 + r * ALPHABET + c) as f32) / (c + r + 1) as f32)
        })
    };
    let got = score_tails(&items, trace_of(prefix), prefix.len(), tails, |trace| {
        actual.push(trace.rows());
        synthetic(trace)
    });
    let mut calls = 0;
    let reference = linear(&items, prefix, |trace| {
        calls += 1;
        synthetic(trace)
    });
    assert_eq!(calls, old_calls);
    assert_eq!(bits(got), bits(reference));
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn one_step_per_exact_prefix_including_terminal_forks() {
    assert!(std::mem::size_of::<[Branch; LIMIT]>() <= 12 * 24);
    check_work("по", &["л", "ле"]);
    check_work("по", &["л", "т"]);
    check_work("ё", &["ж", "жик", "лка", "ж", "жи", "жика", "лки"]);
    check_work(
        "а",
        &["ё", "е", "я", "а", "п", "р", "ы", "ь", "ъ", "ц", "к", "з"],
    );
    check_work(
        "а",
        &[
            "ба", "бб", "бв", "бг", "бд", "бе", "бё", "бж", "бз", "би", "бй", "бк",
        ],
    );
    let long = "ё".repeat(MAX_LETTERS - 1);
    check_work("я", &[long.as_str(); LIMIT]);
    check_work(&long, &["я", "я", "а"]);
    check_work(
        "к",
        &[
            "а",
            long.as_str(),
            "ё",
            "аа",
            "ааа",
            "ёё",
            "аё",
            "ёа",
            "е",
            "её",
            "ёёа",
            "б",
        ],
    );
    // Exhaust both orders, all duplicates and every terminal at two levels.
    let words = ["а", "ё", "аа", "аё", "ёа", "ёё"];
    for a in words {
        for b in words {
            for c in words {
                check_work("я", &[a, b, c]);
            }
        }
    }
}

fn assert_same(actual: &[Hypothesis], expected: &[Hypothesis]) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(a.surface, b.surface);
        assert_eq!(a.lemma, b.lemma);
        assert_eq!(a.role, b.role);
        assert_eq!(a.score.to_bits(), b.score.to_bits());
        assert_eq!((a.lemma_tie, a.role_tie), (b.lemma_tie, b.role_tie));
        assert_eq!((a.meta, a.seen_at), (b.meta, b.seen_at));
    }
}

fn compare(
    package: &Package<'_>,
    context: &str,
    prefix: &str,
    items: &[Hypothesis],
    delta: &[f32; LIMIT],
) {
    let model = &package.spelling;
    let h = model.history(context, &package.relations).unwrap();
    let reference = linear(items, prefix, |trace| model.step(trace, &h));
    let actual = score_tails(
        items,
        trace_of(prefix),
        prefix.len(),
        validate_tails(prefix, items).unwrap(),
        |trace| model.step(trace, &h),
    );
    assert_eq!(bits(actual), bits(reference));
    let [a, b, g] = model.weights;
    let mut expected = items.to_vec();
    let mut largest = f32::NEG_INFINITY;
    for ((item, [conditional, blank]), change) in expected.iter_mut().zip(reference).zip(delta) {
        item.score = a * item.score.ln() + b * conditional + g * (conditional - blank) + *change;
        largest = largest.max(item.score);
    }
    for item in &mut expected {
        item.score = (item.score - largest).max(-80.).exp();
    }
    expected.sort_by(|l, r| r.score.total_cmp(&l.score));
    let mut revised = items.to_vec();
    model.revise(delta, context, prefix, &package.relations, &mut revised);
    assert_same(&revised, &expected);
}

#[test]
fn spelling_bits_order_residuals_and_rejections_match_independent_paths() {
    let mut package = Package::embedded().unwrap();
    let trained = package.spelling.weights;
    let delta = std::array::from_fn(|i| (i as f32 - 4.5) * 0.0625);
    let long = "ё".repeat(MAX_LETTERS - 1);
    let mut items = alternatives("по", &["л", "т", "лка", "л", "лёт", "лки", "лёта", "лк"]);
    for weights in [trained, [0.75, 0.5, 0.25], [1., 1., 0.], [1., 0., 1.]] {
        package.spelling.weights = weights;
        for context in ["мы видели", "новый", "мы видели"] {
            compare(&package, context, "по", &items, &delta);
            items.rotate_left(1);
        }
        items.reverse();
        compare(
            &package,
            "это",
            "а",
            &alternatives("а", &[long.as_str(); LIMIT]),
            &delta,
        );
        compare(
            &package,
            "это",
            &long,
            &alternatives(&long, &["я", "ё", "а"]),
            &delta,
        );
        compare(
            &package,
            "это",
            "по",
            &alternatives("по", &["л", "ле", "ля", "л"]),
            &[0.; LIMIT],
        );
    }
    package.spelling.weights = trained;
    let unchanged =
        |context: &str, prefix: &str, mut input: Vec<Hypothesis>, changes: &[f32; LIMIT]| {
            let before = input.clone();
            package
                .spelling
                .revise(changes, context, prefix, &package.relations, &mut input);
            assert_same(&input, &before);
        };
    for context in ["", "слово."] {
        unchanged(context, "по", items.clone(), &delta);
    }
    for prefix in ["", "c", "пё", "пол"] {
        unchanged("это", prefix, items.clone(), &delta);
    }
    for count in [0, 1, LIMIT + 1] {
        unchanged("это", "по", alternatives("по", &vec!["л"; count]), &delta);
    }
    for invalid in ["", "лкa", "Ё", long.as_str()] {
        unchanged(
            "это",
            "по",
            alternatives("по", &["л", "ле", invalid]),
            &delta,
        );
    }
    for invalid in [0., -1., f32::INFINITY, f32::NAN] {
        let mut bad = items.clone();
        bad[1].score = invalid;
        unchanged("это", "по", bad, &delta);
    }
    let mut bad_delta = delta;
    bad_delta[2] = f32::NAN;
    unchanged("это", "по", items.clone(), &bad_delta);
    package.spelling.weights = [1., 0., 0.];
    let before = items.clone();
    package
        .spelling
        .revise(&delta, "это", "по", &package.relations, &mut items);
    assert_same(&items, &before);
}

// Visible only through spelling/tests.rs. Compare the miss mask with an
// independent, unshared left-to-right accumulation, including both EOS sums.
fn td60_work(items: &[Hypothesis], p: &str, known: &[(String, Sums)]) -> usize {
    let mut keys = BTreeSet::new();
    for h in items {
        if !known.iter().any(|(s, _)| *s == h.surface) {
            for n in (p.len()..=h.surface.len()).step_by(2) {
                keys.insert(&h.surface[..n]);
            }
        }
    }
    keys.len()
}

#[test]
fn td60_independent_all_masks() {
    let p = "по";
    let items = alternatives(
        p,
        &[
            "е", "ё", "ёл", "ёлк", "ёлка", "ёлки", "ех", "еха", "к", "кот", "ю", "я",
        ],
    );
    assert_eq!(items.len(), LIMIT);
    let step = |t: Trace| -> Distribution {
        let r = t.rows()[4] as f32;
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                if i == 1 {
                    -0.0
                } else {
                    -(r + (1 + j) as f32) / (j + 1) as f32
                }
            })
        })
    };
    let expected = linear(&items, p, step);
    for mask in 0u16..(1 << LIMIT) {
        let mut saved = Vec::new();
        for (i, h) in items.iter().enumerate().rev() {
            if mask & (1 << i) != 0 {
                saved.push((h.surface.clone(), expected[i]));
            }
        }
        let mut calls = 0;
        let got = resume_tails(&items, trace_of(p), p.len(), &saved, |t| {
            calls += 1;
            step(t)
        });
        assert_eq!(bits(got), bits(expected), "saved={mask:03x}");
        assert_eq!(calls, td60_work(&items, p, &saved), "saved={mask:03x}");
    }
}

#[test]
fn td60_independent_reuse_exact_bytes_raw_pairs_and_fresh_competition() {
    let mut pkg = Package::embedded().unwrap();
    pkg.spelling.weights = [0.75, 0.5, 0.25];
    let (s, r, ctx, p) = (&pkg.spelling, &pkg.relations, "мы видели", "по");
    let left = alternatives(p, &["е", "л", "лёт", "лёта", "лка", "л", "лки"]);
    let history = s.history(ctx, r).unwrap();
    let raw = linear(&left, p, |t| s.step(t, &history));
    let delta = std::array::from_fn(|i| (i as f32 - 4.5) * 0.0625);
    let long = "ё".repeat(MAX_LETTERS - p.chars().count());
    let mut reverse = left.clone();
    reverse.reverse();
    for mut right in [
        reverse,
        alternatives(p, &["лки", "л", "л", "лёт"]),
        alternatives(p, &["лёт", "ё", "л", "е", "лёт"]),
        alternatives(p, &["а", "лки", "аб", "л", "абв", "а", "е"]),
        alternatives(p, &[long.as_str(), "л", long.as_str()]),
        alternatives(
            p,
            &["б", "в", "г", "д", "ж", "з", "и", "й", "к", "м", "н", "я"],
        ),
    ] {
        for (i, h) in right.iter_mut().enumerate() {
            h.role.push('!');
            h.lemma.push('!');
            h.score = 0.0625 * (1 + i) as f32;
            h.role_tie = !h.role_tie;
            h.seen_at = std::num::NonZeroU32::new(i as u32 + 1);
        }
        let mut a = left.clone();
        let mut a_ref = a.clone();
        let mut b_ref = right.clone();
        let other = delta.map(|d| -d);
        s.td60_original(&delta, ctx, p, r, &mut a_ref);
        td60_steps();
        s.td60_original(&other, ctx, p, r, &mut b_ref);
        let fresh = td60_steps();
        let mut pages = s.pages(ctx, p, r);
        assert!(pages.saved.is_empty());
        pages.revise(&delta, &mut a, true);
        assert_eq!(td60_steps(), td60_work(&left, p, &[]));
        assert_same(&a, &a_ref);
        assert_eq!(pages.saved.len(), left.len());
        for (i, (key, pair)) in pages.saved.iter().enumerate() {
            assert_eq!(key, &left[i].surface);
            assert_eq!(pair.map(f32::to_bits), raw[i].map(f32::to_bits));
        }
        let miss_work = td60_work(&right, p, &pages.saved);
        pages.revise(&other, &mut right, false);
        let reused = td60_steps();
        assert_same(&right, &b_ref);
        assert_eq!(reused, miss_work);
        assert!(reused <= fresh);
        if right.len() == LIMIT {
            assert_eq!((fresh, reused), (13, 13));
        }
        eprintln!("page2: fresh={fresh} resumed={reused}");
    }
}

#[test]
fn td60_independent_guards_precede_reuse() {
    let mut pkg = Package::embedded().unwrap();
    pkg.spelling.weights = [0.75, 0.5, 0.25];
    let (s, r, ctx, p) = (&pkg.spelling, &pkg.relations, "мы видели", "по");
    let delta = [0.0; LIMIT];
    let valid = alternatives(p, &["е", "ё"]);
    let mut denied = vec![
        Vec::new(),
        valid[..1].to_vec(),
        alternatives(p, &["е"; LIMIT + 1]),
        alternatives(p, &["е", ""]),
        alternatives(p, &["е", "Latin"]),
        alternatives(p, &["е", &"ю".repeat(MAX_LETTERS - 1)]),
        alternatives("па", &["е", "ё"]),
    ];
    for bad in [0., -1., f32::INFINITY, f32::NAN] {
        let mut copy = valid.clone();
        copy[1].score = bad;
        denied.push(copy);
    }
    for (context, prefix) in [("", p), (ctx, ""), (ctx, "ПО"), (ctx, "po")] {
        let mut page = s.pages(context, prefix, r);
        let mut input = alternatives(prefix, &["е", "ё"]);
        let copy = input.clone();
        page.revise(&delta, &mut input, true);
        assert_same(&input, &copy);
        assert!(page.saved.is_empty());
    }
    for original in denied {
        let mut page = s.pages(ctx, p, r);
        let mut bad = original.clone();
        page.revise(&delta, &mut bad, true);
        assert!(page.saved.is_empty());
        assert_same(&bad, &original);
        let mut good = valid.clone();
        page.revise(&delta, &mut good, true);
        assert_eq!(page.saved.len(), 2);
        td60_steps();
        page.revise(&delta, &mut bad, false);
        assert_eq!(td60_steps(), 0);
        assert_same(&bad, &original);
    }
    let mut page = s.pages(ctx, p, r);
    page.revise(&delta, &mut valid.clone(), false);
    assert_eq!(page.saved.capacity(), 0);
}

#[test]
fn td531_request_spelling_reuses_only_exact_surface_sums_and_state() {
    let package = Package::embedded().unwrap();
    let (spelling, relations) = (&package.spelling, &package.relations);
    let joined = "мы видели";
    let tail = "мы  видели ";
    let prefix = "по";
    let mut memo = SpellingSums::new(prefix, 16);
    assert!(memo.matches(prefix, 16));
    assert!(!memo.matches("п", 16));
    assert!(!memo.matches(prefix, 24));
    let native_history = spelling.history(tail, relations).unwrap();
    assert!(native_history.same_bits(&spelling.history(joined, relations).unwrap()));
    assert!(spelling.history("мы видели\n", relations).is_none());
    let distant = "мы не видели";
    assert!(!native_history.same_bits(&spelling.history(distant, relations).unwrap()));
    let mut plus = Context {
        shift: [0.0; WIDTH],
        gain: [1.0; WIDTH],
    };
    let minus = Context {
        shift: [-0.0; WIDTH],
        gain: [1.0; WIDTH],
    };
    assert!(!plus.same_bits(&minus));
    plus.shift.fill(-0.0);
    assert!(plus.same_bits(&minus));

    let delta = std::array::from_fn::<_, LIMIT, _>(|i| -0.02 * i as f32);
    let other_delta = delta.map(|d| -d);
    let mut native = alternatives(prefix, &["лёт", "л", "е", "лки"]);
    let mut alt = alternatives(prefix, &["лки", "лёт", "езд", "е"]);
    for (i, h) in alt.iter_mut().enumerate() {
        h.lemma.push('!');
        h.role.push('!');
        h.score = (i + 1) as f32 * 0.125;
    }
    let mut native_ref = native.clone();
    spelling.revise(&delta, tail, prefix, relations, &mut native_ref);
    td60_steps();
    let page = spelling.pages(tail, prefix, relations);
    page.revise_with_transfer(&delta, &mut native, memo.capture(prefix, 16).unwrap());
    assert_same(&native, &native_ref);
    assert!(td60_steps() > 0);
    assert_eq!(memo.record.tails.len(), native.len());
    assert!(memo.reuse("п", 16).is_none());
    assert!(memo.reuse(prefix, 24).is_none());

    for (context, reuse) in [(joined, true), (distant, false)] {
        let mut expected = alt.clone();
        let mut alternate = alt.clone();
        spelling.revise(&other_delta, context, prefix, relations, &mut expected);
        let fresh_steps = td60_steps();
        let page = spelling.pages(context, prefix, relations);
        page.revise_with_transfer(
            &other_delta,
            &mut alternate,
            memo.reuse(prefix, 16).unwrap(),
        );
        assert_same(&alternate, &expected);
        let steps = td60_steps();
        if reuse {
            assert!(steps < fresh_steps);
        } else {
            assert_eq!(steps, fresh_steps);
        }
    }
}
