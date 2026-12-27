use super::*;
use std::collections::{BTreeMap, BTreeSet};

const SOURCE: [u8; 32] = [91; 32];

fn frame(mut words: Vec<Vec<u8>>) -> Vec<u8> {
    Automaton::build(&mut words, SOURCE).unwrap()
}

fn graph(words: Vec<Vec<u8>>) -> Automaton {
    Automaton::open(&frame(words), SOURCE).unwrap()
}

#[test]
fn shared_suffix_preserves_each_letter_and_the_empty_suffix() {
    let words = vec![
        vec![32, 4],
        vec![0, 4],
        vec![32],
        vec![0],
        vec![0, 4],
        vec![1, 4],
    ];
    let mut unique = words.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(frame(words.clone()), frame(unique));
    let g = graph(words);
    assert_eq!(g.states(), 4);
    let r = g.root();
    assert_eq!(g.count(r), 5);
    assert!(!g.terminal(r));
    let a = g.step(r, 0).unwrap();
    let b = g.step(r, 1).unwrap();
    assert_eq!(g.step(r, 32), Some(a));
    assert_ne!(a, b);
    assert!(g.terminal(a));
    assert!(!g.terminal(b));
    assert_eq!((g.count(a), g.count(b)), (2, 1));
    assert_eq!(g.step(a, 4), g.step(b, 4));
    assert_eq!(g.step(r, 33), None);
    assert_eq!(g.step(r, 255), None);
    assert_eq!(g.step(u32::MAX, 0), None);
    assert_eq!((g.count(u32::MAX), g.mask(u32::MAX)), (0, 0));
    assert!(!g.terminal(u32::MAX));
}

#[test]
fn every_synthetic_prefix_matches_its_distinct_suffixes() {
    let mut words = vec![vec![0; 32], vec![32; 32], vec![0; 32]];
    for a in 0..=32u8 {
        if a % 2 == 0 {
            words.push(vec![a]);
        }
        for b in 0..=32u8 {
            if (a + b) % 3 == 0 {
                words.push(vec![a, b]);
            }
            if (a + b) % 6 != 0 {
                words.push(vec![a, b, 32]);
                words.push(vec![a, b, 0, a % 5]);
            }
        }
    }
    let mut oracle = BTreeMap::<Vec<u8>, BTreeSet<Vec<u8>>>::new();
    for word in &words {
        for k in 0..=word.len() {
            oracle
                .entry(word[..k].to_vec())
                .or_default()
                .insert(word[k..].to_vec());
        }
    }
    words.reverse();
    let g = graph(words);
    assert_eq!(g.states(), oracle.values().collect::<BTreeSet<_>>().len());
    for (prefix, suffixes) in &oracle {
        let id = prefix
            .iter()
            .fold(g.root(), |id, &b| g.step(id, b).unwrap());
        assert_eq!(g.count(id) as usize, suffixes.len(), "{prefix:?}");
        assert_eq!(g.terminal(id), suffixes.contains(&Vec::new()), "{prefix:?}");
        let mut mask = 0u64;
        for b in 0..=32 {
            let present = suffixes.iter().any(|s| s.first() == Some(&b));
            assert_eq!(g.step(id, b).is_some(), present, "{prefix:?}/{b}");
            if present {
                mask |= 1 << b;
            }
        }
        assert_eq!(g.mask(id), mask, "{prefix:?}");
    }
}

#[test]
fn inline_and_wide_counts_keep_the_same_rank_convention() {
    for n in [1u8, 31, 32, 33] {
        let g = graph((0..n).map(|b| vec![b]).collect());
        assert_eq!(g.states(), 2);
        assert_eq!(g.count(g.root()), u32::from(n));
        assert_eq!(g.slots.len(), n as usize + usize::from(n > 31));
        for b in 0..n {
            assert_eq!(g.step(g.root(), b), Some(0));
        }
    }
}

#[test]
fn build_rejects_bad_inputs_and_open_rejects_bad_frames() {
    for mut words in [
        vec![],
        vec![vec![]],
        vec![vec![0; 33]],
        vec![vec![33]],
        vec![vec![255]],
    ] {
        assert!(Automaton::build(&mut words, SOURCE).is_err());
    }
    let bytes = frame(vec![vec![1], vec![1, 2]]);
    for len in 0..bytes.len() {
        assert!(Automaton::open(&bytes[..len], SOURCE).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(Automaton::open(&extra, SOURCE)
        .unwrap_err()
        .contains("length"));
    assert!(Automaton::open(&bytes, [0; 32])
        .unwrap_err()
        .contains("source"));
    for (at, diagnostic) in [
        (0, "format"),
        (8, "source"),
        (HEADER, "SHA-256"),
        (bytes.len() - 1, "SHA-256"),
    ] {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        assert!(Automaton::open(&changed, SOURCE)
            .unwrap_err()
            .contains(diagnostic));
    }
    for at in [40, 44] {
        for size in [0u32, 4, u32::MAX] {
            let mut changed = bytes.clone();
            changed[at..at + 4].copy_from_slice(&size.to_le_bytes());
            assert!(Automaton::open(&changed, SOURCE)
                .unwrap_err()
                .contains("length"));
        }
    }
}

// Encode malformed graphs with a valid SHA-256 so the structure checks must run.
fn reject(nodes: Vec<u64>, slots: Vec<u32>, diagnostic: &str) {
    let bytes = Automaton { nodes, slots }.encode(SOURCE);
    let error = Automaton::open(&bytes, SOURCE).unwrap_err();
    assert!(
        error.contains(diagnostic),
        "expected {diagnostic}, got {error}"
    );
}

fn row(flags: u64, small: u32, base: usize) -> u64 {
    flags | (u64::from(small) << COUNT_SHIFT) | ((base as u64) << BASE_SHIFT)
}

#[test]
fn structural_corruption_survives_no_valid_digest() {
    let leaf = row(TERMINAL, 1, 0);
    let one = row(1, 1, 0);
    for child in [1, 2, u32::MAX] {
        reject(vec![leaf, one], vec![child], "invalid transition");
    }
    reject(vec![leaf, row(1, 1, MAX_SLOTS)], vec![0], "span");
    reject(vec![leaf, row(3, 2, 0)], vec![0], "span");
    reject(vec![leaf, row(1, 0, 0)], vec![0], "span");
    reject(vec![leaf, row(1, 0, 1)], vec![1, 0], "count");
    reject(vec![leaf, row(1, 2, 0)], vec![0], "count");
    reject(vec![row(0, 1, 0), one], vec![0], "count");
    reject(vec![leaf, row(TERMINAL | 1, 2, 0)], vec![0], "empty word");
    reject(vec![leaf, one], vec![0, 0], "unreferenced");
    reject(vec![leaf, leaf, row(3, 2, 0)], vec![0, 1], "duplicate");
    reject(vec![leaf, one, row(3, 2, 1)], vec![0, 0, 0], "unreachable");
    let mut g = graph(vec![vec![0; 32]]);
    g.slots.push(g.root());
    g.nodes.push(row(1, 1, g.slots.len() - 1));
    reject(g.nodes, g.slots, "depth");
}

#[test]
fn shared_paths_check_u32_count_overflow_without_enumerating_words() {
    let mut g = Automaton {
        nodes: vec![row(TERMINAL, 1, 0)],
        slots: vec![],
    };
    for depth in 1..=31 {
        let count = 1u32 << depth;
        if count > SMALL {
            g.slots.push(count);
        }
        let child = g.root();
        g.nodes
            .push(row(3, if count > SMALL { 0 } else { count }, g.slots.len()));
        g.slots.extend_from_slice(&[child, child]);
    }
    let loaded = Automaton::open(&g.encode(SOURCE), SOURCE).unwrap();
    assert_eq!(loaded.count(loaded.root()), 1u32 << 31);
    g.slots.push(0);
    g.nodes.push(row(3, 0, g.slots.len()));
    g.slots.extend_from_slice(&[31, 31]);
    reject(g.nodes, g.slots, "overflow");
}
