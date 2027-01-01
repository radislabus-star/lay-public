use super::decide;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Dictionary,
    Replacement,
    PersonalHistory,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Native {
    surface: &'static str,
    suffix: &'static str,
    role: &'static str,
    score_bits: u32,
    origin: Origin,
}

fn entry(surface: &'static str, suffix: &'static str, role: &'static str, score: f32) -> Native {
    Native {
        surface,
        suffix,
        role,
        score_bits: score.to_bits(),
        origin: Origin::Dictionary,
    }
}

fn candidates() -> [Native; 5] {
    [
        entry("порыв", "рыв", "N.sg", 0.9),
        entry("поход", "ход", "N.sg", 0.8),
        entry("полезно", "лезно", "ADV", 0.7),
        entry("потёмки", "тёмки", "N.pl", 0.6),
        entry("порог", "рог", "N.sg.alt", 0.5),
    ]
}

fn completion(candidate: &Native) -> Option<&str> {
    (candidate.origin == Origin::Dictionary).then_some(candidate.surface)
}

fn select(
    native: &[Native],
    prefix: &str,
    proposal: Option<&str>,
    previous: Option<&str>,
) -> Option<usize> {
    decide(
        native,
        prefix,
        proposal,
        |head| Some(previous == Some(head)),
        completion,
    )
}

fn apply(native: &mut [Native], selected: Option<usize>) {
    if let Some(index) = selected {
        native[..=index].rotate_right(1);
    }
}

#[test]
fn full_list_moves_a_fifth_candidate_with_all_native_fields() {
    let original = candidates();
    let mut actual = original;
    let selected = select(&actual, "по", Some("порог"), None);
    assert_eq!(selected, Some(4));
    apply(&mut actual, selected);
    let [a, b, c, d, e] = original;
    assert_eq!(actual, [e, a, b, c, d]);
}

#[test]
fn middle_promotion_preserves_the_tail_and_exact_yo() {
    let original = candidates();
    let mut actual = original;
    let selected = select(&actual, "по", Some("потёмки"), None);
    assert_eq!(selected, Some(3));
    apply(&mut actual, selected);
    let [a, b, c, d, e] = original;
    assert_eq!(actual, [d, a, b, c, e]);
    assert_eq!(select(&original, "по", Some("потемки"), None), None);
}

#[test]
fn prior_e12_winner_only_keeps_the_native_leader() {
    let native = candidates();
    assert_eq!(select(&native, "по", Some("порог"), None), Some(4));

    let next = [
        entry("порог", "ог", "N.sg.alt", 0.8),
        entry("порыв", "ыв", "N.sg", 0.7),
        entry("порция", "ция", "N.sg", 0.6),
    ];
    assert_eq!(select(&next, "пор", Some("порция"), Some("порог")), None);
    assert_eq!(select(&next, "пор", Some("порция"), Some("порыв")), Some(2));
    assert_eq!(select(&next, "пор", Some("порция"), None), Some(2));
}

#[test]
fn missing_proposal_already_first_near_match_and_duplicate_all_skip_tracking() {
    let mut native = candidates();
    let calls = Cell::new(0);
    for proposal in [None, Some("порыв"), Some("Порог"), Some("порога")] {
        assert_eq!(
            decide(
                &native,
                "по",
                proposal,
                |_| {
                    calls.set(calls.get() + 1);
                    Some(false)
                },
                completion
            ),
            None
        );
    }
    native[2].surface = native[4].surface;
    assert_eq!(
        decide(
            &native,
            "по",
            Some("порог"),
            |_| {
                calls.set(calls.get() + 1);
                Some(false)
            },
            completion
        ),
        None
    );
    assert_eq!(calls.get(), 0);
}

#[test]
fn protects_history_replacement_and_unknown_evidence_anywhere_in_the_list() {
    for index in [0, 2, 4] {
        for origin in [
            Origin::PersonalHistory,
            Origin::Replacement,
            Origin::Unknown,
        ] {
            let mut native = candidates();
            native[index].origin = origin;
            assert_eq!(select(&native, "по", Some("порог"), None), None);
        }
    }
}

#[test]
fn empty_and_non_russian_or_incomplete_observations_do_not_reorder() {
    let native = candidates();
    assert_eq!(select(&[], "по", Some("порог"), None), None);
    assert_eq!(select(&native[..1], "по", Some("порог"), None), None);
    for prefix in ["", "po", "пo", "по "] {
        assert_eq!(select(&native, prefix, Some("порог"), None), None);
    }

    for surface in ["", "по", "пoлезно", "поп", "презно"] {
        let mut malformed = native;
        malformed[2].surface = surface;
        let expected = if surface == "поп" { Some(4) } else { None };
        assert_eq!(select(&malformed, "по", Some("порог"), None), expected);
    }
}

#[test]
fn cached_and_reconstructed_previous_winner_must_have_the_same_value() {
    let original = candidates();
    let first = select(&original, "по", Some("порог"), None).unwrap();
    let mut cached = original;
    apply(&mut cached, Some(first));
    let native = [
        entry("порог", "ог", "N.sg.alt", 0.8),
        entry("порция", "ция", "N.sg", 0.7),
    ];

    let with_cache_hit = select(&native, "пор", Some("порция"), Some(cached[0].surface));
    let with_cache_miss = select(
        &native,
        "пор",
        Some("порция"),
        Some(original[first].surface),
    );
    assert_eq!(with_cache_hit, None);
    assert_eq!(with_cache_hit, with_cache_miss);
    assert_eq!(select(&native, "пор", Some("порция"), None), Some(1));
}

#[test]
fn an_unresolved_previous_step_is_distinct_from_a_fresh_sequence() {
    let calls = Cell::new(0);
    assert_eq!(
        decide(
            &candidates(),
            "по",
            Some("порог"),
            |head| {
                assert_eq!(head, "порыв");
                calls.set(calls.get() + 1);
                None
            },
            completion
        ),
        None,
    );
    assert_eq!(calls.get(), 1);
    assert_eq!(select(&candidates(), "по", Some("порог"), None), Some(4));
}

#[test]
fn exhaustive_short_lists_preserve_native_permutation_and_precedence() {
    let original = candidates();
    let proposal = "полёт";
    let mut cases = 0;
    let mut moved = 0;
    for len in 0..=original.len() {
        for mask in 0..4usize.pow(len as u32) {
            let mut native = original[..len].to_vec();
            for (index, candidate) in native.iter_mut().enumerate() {
                let mark = (mask >> (index * 2)) & 3;
                if mark & 1 != 0 {
                    candidate.surface = proposal;
                }
                if mark & 2 != 0 {
                    candidate.origin = Origin::Unknown;
                }
            }
            let dictionary = native
                .iter()
                .all(|candidate| candidate.origin == Origin::Dictionary);
            let matches: Vec<_> = (0..len)
                .filter(|&index| native[index].surface == proposal)
                .collect();
            for available in [false, true] {
                for keep in [false, true] {
                    let before = native.clone();
                    let expected = match matches.as_slice() {
                        &[index] if index > 0 && available && !keep && dictionary => Some(index),
                        _ => None,
                    };

                    let selected = decide(
                        &native,
                        "по",
                        available.then_some(proposal),
                        |_| Some(keep),
                        completion,
                    );
                    assert_eq!(selected, expected, "len={len} mask={mask} keep={keep}");
                    apply(&mut native, selected);
                    assert_eq!(native.len(), before.len());
                    if let Some(index) = selected {
                        moved += 1;
                        assert_eq!(native[0], before[index]);
                        assert_eq!(&native[1..=index], &before[..index]);
                        assert_eq!(&native[index + 1..], &before[index + 1..]);
                    } else {
                        assert_eq!(native, before);
                    }
                    native = before;
                    cases += 1;
                }
            }
        }
    }
    assert_eq!((cases, moved), (5460, 10));
}
