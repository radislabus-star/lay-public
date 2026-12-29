use std::collections::HashSet;
use std::sync::OnceLock;

use crate::data_lines::data_lines;
use crate::lexicon::{
    extend_user_protected_ascii_words, is_common_en_technical_word, is_common_ru_word,
    is_ru_one_letter_function_word, is_ru_single_letter_pronoun, EN_HUNSPELL, EN_WORDS,
};
use crate::russian_lexicon::{is_known_russian_word_or_form, russian_tiny_dictionary};

use super::identity::WordScript;
use super::script::detect_script;

// Keep word boundaries independently of token bytes, including user entries.
// Native offsets preserve the previous dictionary size and UTF-8 limits.
struct EnglishWords {
    text: Box<str>,
    offsets: Box<[usize]>,
}

impl EnglishWords {
    fn pack(sorted: &[&str]) -> Self {
        let mut text = String::with_capacity(sorted.iter().map(|s| s.len()).sum());
        let mut offsets = Vec::with_capacity(sorted.len() + 1);
        offsets.push(0);
        for word in sorted {
            text.push_str(word);
            offsets.push(text.len());
        }
        Self {
            text: text.into_boxed_str(),
            offsets: offsets.into_boxed_slice(),
        }
    }

    fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    fn at(&self, index: usize) -> &str {
        &self.text[self.offsets[index]..self.offsets[index + 1]]
    }

    fn iter(&self) -> impl Iterator<Item = &str> {
        (0..self.len()).map(|i| self.at(i))
    }

    fn contains(&self, needle: &str) -> bool {
        let mut start = 0;
        let mut end = self.len();
        while start < end {
            let at = start + (end - start) / 2;
            match self.at(at).cmp(needle) {
                std::cmp::Ordering::Less => start = at + 1,
                std::cmp::Ordering::Greater => end = at,
                std::cmp::Ordering::Equal => return true,
            }
        }
        false
    }

    fn resident_bytes(&self) -> usize {
        self.text
            .len()
            .saturating_add(std::mem::size_of_val(&*self.offsets))
    }
}

struct EnglishBank {
    words: EnglishWords,
    // Indexed by both letters a..z. Scope is limited to short layout decisions.
    pairs: [[u8; 26]; 26],
}

impl EnglishBank {
    fn contains_word(&self, lower: &str) -> bool {
        // A missing host dictionary must not remove English protection
        // just because the projection is not a Russian function word.
        if let Some((a, b)) = pair_index(lower) {
            return self.pairs[a][b] != b'.';
        }
        self.words.contains(lower)
    }
}

static ENGLISH_WORDS: OnceLock<EnglishBank> = OnceLock::new();

fn pair_index(core: &str) -> Option<(usize, usize)> {
    let &[a, b] = core.as_bytes() else {
        return None;
    };
    if !a.is_ascii_alphabetic() || !b.is_ascii_alphabetic() {
        return None;
    }
    let index = |ch: u8| usize::from(ch.to_ascii_lowercase() - b'a');
    Some((index(a), index(b)))
}

fn pair_inventory<'a>(words: impl Iterator<Item = &'a str>) -> [[u8; 26]; 26] {
    // Regenerate via scripts/proof/short_layout_case.py --reference. The
    // portable floor is independent of the presence of either OS dictionary.
    let mut pairs = [[b'.'; 26]; 26];
    for (row, s) in pairs
        .iter_mut()
        .zip(include_str!("../../data/lexicon/en_pair_case.txt").lines())
    {
        row.copy_from_slice(s.as_bytes());
    }
    for word in words {
        if let Some((a, b)) = pair_index(word) {
            if word.bytes().all(|c| c.is_ascii_lowercase()) {
                pairs[a][b] = b'L';
            } else if pairs[a][b] == b'.' {
                pairs[a][b] = b'C';
            }
        }
    }
    pairs
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PairSpelling {
    Lowercase,
    CapitalsOnly,
    Unknown,
}

pub(crate) fn exact_pair_spelling_if_warm(core: &str) -> Option<PairSpelling> {
    let (a, b) = pair_index(core)?;
    Some(match ENGLISH_WORDS.get()?.pairs[a][b] {
        b'L' => PairSpelling::Lowercase,
        b'C' => PairSpelling::CapitalsOnly,
        b'.' => PairSpelling::Unknown,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ExactWordGuardReceipt {
    pub(crate) english_fingerprint: u64,
    pub(crate) protection_fingerprint: u64,
    pub(crate) english_entries: usize,
    pub(crate) protection_entries: usize,
    pub(crate) resident_bytes: usize,
}

pub(super) fn warm_up() {
    crate::russian_lexicon::warm_up();
    let _ = english_words().len();
}

pub(super) fn warm_up_exact_layout_guard() -> ExactWordGuardReceipt {
    let (protection_fingerprint, protection_entries, protection_bytes) =
        crate::lexicon::warm_up_exact_ascii_protection();
    let bank = english_bank();
    let words = &bank.words;
    let english_fingerprint = bank
        .pairs
        .iter()
        .flatten()
        .fold(fingerprint_words(words.iter()), |hash, &row| {
            (hash ^ u64::from(row)).wrapping_mul(0x100_0000_01b3)
        });
    ExactWordGuardReceipt {
        english_fingerprint,
        protection_fingerprint,
        english_entries: words.len(),
        protection_entries,
        resident_bytes: words
            .resident_bytes()
            .saturating_add(std::mem::size_of_val(&bank.pairs))
            .saturating_add(protection_bytes),
    }
}

pub(super) fn known_english_word_if_warm(core: &str) -> Option<bool> {
    if !core.is_ascii() {
        return Some(false);
    }
    let bank = ENGLISH_WORDS.get()?;
    let lower = core.to_ascii_lowercase();
    if crate::lexicon::is_common_en_technical_word_if_warm(&lower)? || bank.contains_word(&lower) {
        return Some(true);
    }
    let parts = lower
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    Some(parts.len() > 1 && parts.iter().all(|part| bank.words.contains(part)))
}

pub(super) fn known_russian_word(core: &str) -> bool {
    let lower = core.to_lowercase();
    if is_known_russian_core(&lower) {
        return true;
    }
    let parts: Vec<&str> = lower.split('-').filter(|part| !part.is_empty()).collect();
    parts.len() > 1 && parts.iter().all(|part| is_known_russian_core(part))
}

pub(super) fn known_english_word(core: &str) -> bool {
    if !core.is_ascii() {
        return false;
    }
    let lower = core.to_ascii_lowercase();
    if is_common_en_technical_word(&lower) || english_bank().contains_word(&lower) {
        return true;
    }
    let parts: Vec<&str> = lower.split('-').filter(|part| !part.is_empty()).collect();
    parts.len() > 1 && parts.iter().all(|part| english_words().contains(part))
}

fn is_known_russian_core(word: &str) -> bool {
    is_ru_one_letter_function_word(word)
        || is_ru_single_letter_pronoun(word)
        || is_common_ru_word(word)
        || russian_tiny_dictionary().contains(word)
        || is_known_russian_word_or_form(word)
}

fn english_words() -> &'static EnglishWords {
    &english_bank().words
}

fn english_bank() -> &'static EnglishBank {
    ENGLISH_WORDS.get_or_init(|| {
        let hunspell = std::fs::read_to_string(EN_HUNSPELL).unwrap_or_default();
        let plain = std::fs::read_to_string(EN_WORDS).unwrap_or_default();
        let mut protected = HashSet::new();
        extend_user_protected_ascii_words(&mut protected, 1);
        let pairs = pair_inventory(
            data_lines(&hunspell)
                .filter_map(|line| line.split('/').next())
                .chain(data_lines(&plain))
                .chain(protected.iter().map(String::as_str)),
        );
        EnglishBank {
            words: compile_english_words(hunspell, plain, &protected),
            pairs,
        }
    })
}

fn fingerprint_words<'a>(words: impl Iterator<Item = &'a str>) -> u64 {
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    for word in words {
        for byte in word.bytes().chain(std::iter::once(0)) {
            digest ^= u64::from(byte);
            digest = digest.wrapping_mul(0x100_0000_01b3);
        }
    }
    digest
}

fn known_words<'a>(
    words: impl Iterator<Item = &'a str>,
    min_chars: usize,
    script: WordScript,
) -> impl Iterator<Item = &'a str> {
    words
        .filter(move |word| word.chars().count() >= min_chars)
        .filter(move |word| detect_script(word) == script)
}

fn compile_english_words(
    mut hunspell: String,
    mut plain: String,
    protected: &HashSet<String>,
) -> EnglishWords {
    // Both dictionaries overlap heavily. Deduplicate borrowed ASCII tokens
    // before allocating the immutable bank, avoiding retained allocator pages
    // from thousands of duplicate owned strings during startup.
    // Normalize the owned input buffers once, keeping sorting bytewise rather
    // than repeating case folding for every comparison. Only ASCII dictionary
    // tokens pass the existing script filter; protected tokens stay unchanged.
    hunspell.make_ascii_lowercase();
    plain.make_ascii_lowercase();
    let mut words = known_words(
        data_lines(&hunspell).filter_map(|line| line.split('/').next()),
        2,
        WordScript::Ascii,
    )
    .chain(known_words(data_lines(&plain), 2, WordScript::Ascii))
    .chain(protected.iter().map(String::as_str))
    .collect::<Vec<_>>();
    words.sort_unstable();
    words.dedup();
    EnglishWords::pack(&words)
}

#[cfg(test)]
mod bank_tests {
    use super::*;

    fn previous_bank(hunspell: &str, plain: &str, protected: &HashSet<String>) -> Box<[Box<str>]> {
        let mut words = known_words(
            data_lines(hunspell).filter_map(|line| line.split('/').next()),
            2,
            WordScript::Ascii,
        )
        .chain(known_words(data_lines(plain), 2, WordScript::Ascii))
        .map(|word| word.to_lowercase().into_boxed_str())
        .collect::<Vec<_>>();
        words.extend(protected.iter().cloned().map(String::into_boxed_str));
        words.sort_unstable();
        words.dedup();
        words.into_boxed_slice()
    }

    #[test]
    fn pair_inventory_preserves_missing_dictionaries_and_local_lowercase_evidence() {
        let data = include_str!("../../data/lexicon/en_pair_case.txt");
        assert_eq!(data.lines().count(), 26);
        assert!(data
            .lines()
            .all(|line| line.len() == 26 && line.bytes().all(|b| matches!(b, b'.' | b'C' | b'L'))));
        for (words, expected) in [
            (vec![], b'C'),
            (vec!["NJ", "Yt"], b'C'),
            (vec!["yt", "YT"], b'L'),
            (vec!["YT", "yt"], b'L'),
        ] {
            let table = pair_inventory(words.into_iter());
            for (s, verdict) in [("yt", expected), ("pf", b'L'), ("ye", b'L'), ("yf", b'.')] {
                let (a, b) = pair_index(s).unwrap();
                assert_eq!(table[a][b], verdict, "{s}");
            }
        }
    }

    #[test]
    fn borrowed_bank_preserves_case_punctuation_and_protected_tokens() {
        let protected = HashSet::from([
            "a".into(),
            "rust".into(),
            "local-term".into(),
            "UPPER".into(),
        ]);
        let hunspell = "7\nRust/AB\nhello/S\nHELLO\na\nutfé\nдва\nfoo-bar\n";
        let plain = "hello\nHELLO\nRust\nworld\nfoo-bar\n";
        assert_eq!(
            compile_english_words(hunspell.into(), plain.into(), &protected)
                .iter()
                .map(Box::<str>::from)
                .collect::<Box<[_]>>(),
            previous_bank(hunspell, plain, &protected)
        );
    }

    #[test]
    fn borrowed_bank_matches_every_installed_dictionary_token_and_fingerprint() {
        let hunspell = std::fs::read_to_string(EN_HUNSPELL).unwrap_or_default();
        let plain = std::fs::read_to_string(EN_WORDS).unwrap_or_default();
        let mut protected = HashSet::new();
        extend_user_protected_ascii_words(&mut protected, 1);
        let expected = previous_bank(&hunspell, &plain, &protected);
        let actual = compile_english_words(hunspell, plain, &protected);
        assert_eq!(
            actual.iter().map(Box::<str>::from).collect::<Box<[_]>>(),
            expected
        );
        assert_eq!(
            fingerprint_words(actual.iter()),
            fingerprint_words(expected.iter().map(AsRef::as_ref))
        );
        assert!(expected.iter().all(|word| actual.contains(word)));
    }

    #[test]
    fn packed_words_preserve_boundaries_misses_and_empty_inventory() {
        let empty = EnglishWords::pack(&[]);
        assert_eq!(empty.len(), 0);
        assert!(!empty.contains(""));
        let source = ["", "A", "alpha", "alphaz", "café", "one-two", "x", "ёж"];
        let words = EnglishWords::pack(&source);
        assert!(words.iter().eq(source));
        for key in source
            .into_iter()
            .chain(["AA", "al", "alphaalpha", "az", "two", "ё", "яя"])
        {
            assert_eq!(words.contains(key), source.contains(&key), "{key}");
        }
        assert_eq!(
            words.resident_bytes(),
            source.concat().len() + (source.len() + 1) * std::mem::size_of::<usize>()
        );
    }
}
