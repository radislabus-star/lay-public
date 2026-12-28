//! Minimal acyclic dictionary of words decoded at compile time.
//! Each transition consumes exactly one letter. A shared suffix state
//! represents its language, never a V9 terminal ID or a confidence score.
//! Regenerate the package whenever the source inventory changes.

use sha2::{Digest, Sha256};
#[cfg(any(test, feature = "lexical-compiler"))]
use std::collections::HashMap;

// All integers little endian. SHA-256 covers the entire frame except itself.
// magic | inventory digest | state and slot counts | u64 states | u32 slots | SHA-256
const MAGIC: &[u8; 8] = b"LAYOPF01";
const HEADER: usize = 8 + 32 + 4 + 4;
const DIGEST: usize = 32;
const LETTERS: usize = super::ALPHABET;
const DEPTH: usize = super::MAX_LETTERS;

// State bits: 0..=32 child mask, 33 terminal, 34..=38 small count, 39..=63
// first child slot. Counts above 31 occupy the preceding slot instead.
// Child IDs follow in ascending letter order, one ID per set bit.
const TERMINAL: u64 = 1 << LETTERS;
const MASK: u64 = TERMINAL - 1;
const COUNT_SHIFT: u32 = 34;
const SMALL: u32 = 31;
const BASE_SHIFT: u32 = 39;
const _: () =
    assert!(LETTERS == 33 && COUNT_SHIFT == LETTERS as u32 + 1 && BASE_SHIFT == COUNT_SHIFT + 5);
const MAX_SLOTS: usize = (u64::MAX >> BASE_SHIFT) as usize;

#[derive(Debug)]
pub(super) struct Automaton {
    nodes: Vec<u64>,
    slots: Vec<u32>,
}

impl Automaton {
    #[cfg(any(test, feature = "lexical-compiler"))]
    pub(super) fn build(words: &mut [Vec<u8>], source: [u8; 32]) -> Result<Vec<u8>, String> {
        if words.is_empty() {
            return Err("empty prefix dictionary".into());
        }
        for (i, word) in words.iter().enumerate() {
            if !(1..=DEPTH).contains(&word.len()) || word.iter().any(|&b| b as usize >= LETTERS) {
                return Err(format!("invalid length or letter at word {i}"));
            }
        }
        words.sort_unstable();
        let mut graph = Self {
            nodes: Vec::new(),
            slots: Vec::new(),
        };
        graph.intern(words, 0, &mut HashMap::new())?;
        Ok(graph.encode(source))
    }

    // Only the active trie path lives on the stack. A signature contains exactly
    // the accepting bit, letter mask and canonical child IDs (right language).
    #[cfg(any(test, feature = "lexical-compiler"))]
    fn intern(
        &mut self,
        mut words: &[Vec<u8>],
        depth: usize,
        seen: &mut HashMap<Box<[u32]>, u32>,
    ) -> Result<u32, String> {
        // Sorting puts every copy of the exact prefix first. Count them once.
        let skip = words.partition_point(|word| word.len() == depth);
        words = &words[skip..];
        let mut flags = if skip > 0 { TERMINAL } else { 0 };
        let mut count = u32::from(skip > 0);
        let mut key = [0; LETTERS + 2];
        let mut used = 2;
        while !words.is_empty() {
            let letter = words[0][depth];
            let end = words.partition_point(|word| word[depth] == letter);
            let child = self.intern(&words[..end], depth + 1, seen)?;
            flags |= 1 << letter;
            count = count
                .checked_add(self.count(child))
                .ok_or("completion count overflow")?;
            key[used] = child;
            used += 1;
            words = &words[end..];
        }
        key[0] = flags as u32;
        key[1] = (flags >> 32) as u32;
        let key = &key[..used];
        if let Some(&id) = seen.get(key) {
            return Ok(id);
        }
        let children = &key[2..];
        let spill = count > SMALL;
        if self.slots.len() + usize::from(spill) + children.len() > MAX_SLOTS {
            return Err("prefix slot limit exceeded".into());
        }
        if spill {
            self.slots.push(count);
        } else {
            flags |= u64::from(count) << COUNT_SHIFT;
        }
        let id = self.nodes.len() as u32;
        self.nodes
            .push(flags | ((self.slots.len() as u64) << BASE_SHIFT));
        self.slots.extend_from_slice(children);
        seen.insert(key.into(), id);
        Ok(id)
    }

    #[cfg(any(test, feature = "lexical-compiler"))]
    fn encode(&self, source: [u8; 32]) -> Vec<u8> {
        let size = HEADER + self.nodes.len() * 8 + self.slots.len() * 4 + DIGEST;
        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&source);
        bytes.extend_from_slice(&(self.nodes.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.slots.len() as u32).to_le_bytes());
        for row in &self.nodes {
            bytes.extend_from_slice(&row.to_le_bytes());
        }
        for slot in &self.slots {
            bytes.extend_from_slice(&slot.to_le_bytes());
        }
        let digest = Sha256::digest(&bytes);
        bytes.extend_from_slice(&digest);
        bytes
    }

    pub(super) fn open(bytes: &[u8], source: [u8; 32]) -> Result<Self, String> {
        if bytes.len() < HEADER + DIGEST {
            return Err("truncated prefix frame".into());
        }
        if &bytes[..8] != MAGIC {
            return Err("invalid prefix format or version".into());
        }
        if bytes[8..40] != source {
            return Err("prefix source mismatch".into());
        }
        let sizes = bytes[40..HEADER].as_chunks::<4>().0;
        let n = u32::from_le_bytes(sizes[0]) as usize;
        let m = u32::from_le_bytes(sizes[1]) as usize;
        // A reachable graph needs at least n-1 transitions. These bounds also
        // put all length calculations below usize::MAX on 32-bit machines.
        if n < 2 || m > MAX_SLOTS || n > m + 1 || m > n * (LETTERS + 1) {
            return Err(format!("invalid prefix lengths: {n} states, {m} slots"));
        }
        let split = HEADER + n * 8;
        let end = split + m * 4;
        if bytes.len() != end + DIGEST {
            return Err(format!(
                "prefix length mismatch: {} bytes, expected {}",
                bytes.len(),
                end + DIGEST
            ));
        }
        let digest: [u8; 32] = Sha256::digest(&bytes[..end]).into();
        if bytes[end..] != digest {
            return Err("prefix SHA-256 mismatch".into());
        }
        let nodes = bytes[HEADER..split]
            .as_chunks::<8>()
            .0
            .iter()
            .copied()
            .map(u64::from_le_bytes)
            .collect();
        let slots = bytes[split..end]
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        let graph = Self { nodes, slots };
        graph.validate()?;
        Ok(graph)
    }

    fn validate(&self) -> Result<(), String> {
        if self.terminal(self.root()) {
            return Err("empty word at prefix root".into());
        }
        let mut cursor = 0;
        let mut heights = vec![0u8; self.states()];
        let mut reached = vec![false; self.states()];
        for (i, &row) in self.nodes.iter().enumerate() {
            let base = (row >> BASE_SHIFT) as usize;
            let end = base + (row & MASK).count_ones() as usize;
            let spill = small(row) == 0;
            if base != cursor + usize::from(spill) || end > self.slots.len() {
                return Err(format!("invalid transition span at state {i}"));
            }
            cursor = end;
            let mut count = u32::from(row & TERMINAL != 0);
            let mut height = 0;
            for &child in &self.slots[base..end] {
                if child as usize >= i {
                    return Err(format!("invalid transition {i} -> {child}"));
                }
                reached[child as usize] = true;
                height = height.max(heights[child as usize] + 1);
                count = count
                    .checked_add(self.count(child))
                    .ok_or_else(|| format!("completion count overflow at state {i}"))?;
            }
            if height as usize > DEPTH {
                return Err(format!("excessive prefix depth at state {i}"));
            }
            heights[i] = height;
            if count == 0 || count != self.count(i as u32) || spill != (count > SMALL) {
                return Err(format!("invalid completion count at state {i}"));
            }
        }
        if cursor != self.slots.len() {
            return Err("unreferenced prefix slots".into());
        }
        // Every non-root needs an incoming edge. Strictly descending IDs
        // then imply reachability from the unique root, with no cycle.
        if let Some(i) = reached[..self.states() - 1].iter().position(|&x| !x) {
            return Err(format!("unreachable prefix state {i}"));
        }
        drop(heights);
        drop(reached);
        self.validate_minimality()
    }

    fn validate_minimality(&self) -> Result<(), String> {
        // Sort temporary IDs, keeping validation scratch at four bytes/state.
        // Equal right languages must first coincide at some equal signature.
        let signature = |&id: &u32| {
            let row = self.nodes[id as usize];
            let base = (row >> BASE_SHIFT) as usize;
            let end = base + (row & MASK).count_ones() as usize;
            (row & (TERMINAL | MASK), &self.slots[base..end])
        };
        let mut ids: Vec<_> = (0..self.states() as u32).collect();
        ids.sort_unstable_by_key(signature);
        if let Some(pair) = ids
            .windows(2)
            .find(|p| signature(&p[0]) == signature(&p[1]))
        {
            return Err(format!(
                "duplicate prefix states {} and {}",
                pair[0], pair[1]
            ));
        }
        Ok(())
    }

    #[inline]
    pub(super) fn root(&self) -> u32 {
        (self.nodes.len() - 1) as u32
    }

    #[inline]
    pub(super) fn states(&self) -> usize {
        self.nodes.len()
    }

    #[cfg(test)]
    pub(super) fn mask(&self, node: u32) -> u64 {
        self.nodes.get(node as usize).copied().unwrap_or_default() & MASK
    }

    #[inline]
    pub(super) fn terminal(&self, node: u32) -> bool {
        self.nodes
            .get(node as usize)
            .is_some_and(|row| row & TERMINAL != 0)
    }

    #[inline]
    pub(super) fn count(&self, node: u32) -> u32 {
        let Some(&row) = self.nodes.get(node as usize) else {
            return 0;
        };
        let count = small(row);
        if count == 0 {
            self.slots[(row >> BASE_SHIFT) as usize - 1]
        } else {
            count
        }
    }

    #[inline]
    pub(super) fn step(&self, node: u32, letter: u8) -> Option<u32> {
        if letter as usize >= LETTERS {
            return None;
        }
        let row = *self.nodes.get(node as usize)?;
        let bit = 1u64 << letter;
        if row & bit == 0 {
            return None;
        }
        let rank = (row & (bit - 1)).count_ones() as usize;
        self.slots.get((row >> BASE_SHIFT) as usize + rank).copied()
    }
}

#[inline]
fn small(row: u64) -> u32 {
    (row >> COUNT_SHIFT) as u32 & SMALL
}

#[cfg(test)]
mod tests;
