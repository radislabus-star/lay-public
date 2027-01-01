//! Shared lexical data access.
//!
//! The correction engine must not embed word lists in production rules. Keep
//! lexical data in `data/lexicon/*` and expose it through small, hot `OnceLock`
//! sets so runtime checks stay cheap and platform-neutral.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use crate::data_lines::data_lines;

pub const RU_HUNSPELL: &str = "/usr/share/hunspell/ru_RU.dic";
pub const RU_HUNSPELL_AFF: &str = "/usr/share/hunspell/ru_RU.aff";
pub const EN_HUNSPELL: &str = "/usr/share/hunspell/en_US.dic";
pub const EN_WORDS: &str = "/usr/share/dict/words";
pub const PROTECTED_WORDS_PATH: &str = ".config/lay/protected_words.txt";

const COMMON_RU_DATA: &str = include_str!("../data/lexicon/common_ru.txt");
const RU_TECHNICAL_LOANWORDS_DATA: &str =
    include_str!("../data/lexicon/ru_technical_loanwords.txt");
const RU_TECHNICAL_LOANWORD_STEMS_DATA: &str =
    include_str!("../data/lexicon/ru_technical_loanword_stems.txt");
const RU_TECHNICAL_LOANWORD_SUFFIXES_DATA: &str =
    include_str!("../data/lexicon/ru_technical_loanword_suffixes.txt");
const RU_LIVE_PROTECTED_WORDS_DATA: &str =
    include_str!("../data/lexicon/ru_live_protected_words.txt");
const LINUX_COMMAND_DATA: &str = include_str!("../data/lexicon/linux_command_names.txt");

const COMMON_EN_TECHNICAL_DATA: &str = include_str!("../data/lexicon/common_en_technical.txt");
const COMMON_EN_GUARD_PREFIX_DATA: &str =
    include_str!("../data/lexicon/common_en_guard_prefixes.txt");
const RU_ONE_LETTER_FUNCTION_DATA: &str =
    include_str!("../data/lexicon/ru_one_letter_function.txt");
const RU_SINGLE_LETTER_PRONOUN_DATA: &str =
    include_str!("../data/lexicon/ru_single_letter_pronouns.txt");
const RU_SHORT_PRONOUN_DATA: &str = include_str!("../data/lexicon/ru_short_pronouns.txt");
const RU_SHORT_PREPOSITION_DATA: &str = include_str!("../data/lexicon/ru_short_prepositions.txt");
const RU_SHORT_FUNCTION_DATA: &str = include_str!("../data/lexicon/ru_short_function.txt");
const RU_HYPHEN_PARTICLE_DATA: &str = include_str!("../data/lexicon/ru_hyphen_particles.txt");
const RU_GREETING_WORDS_DATA: &str = include_str!("../data/lexicon/ru_greeting_words.txt");
const L2_SURFACE_HOT_RU_DATA: &str = include_str!("../data/lexicon/l2_surface_hot_ru.txt");
const VISUAL_B_DEFAULT_DATA: &str = include_str!("../data/lexicon/visual_b_default.txt");
const VISUAL_B_AFTER_ASCII_DATA: &str = include_str!("../data/lexicon/visual_b_after_ascii.txt");

static USER_PROTECTED_ASCII_WORDS: OnceLock<HashSet<String>> = OnceLock::new();
static RU_SHORT_FUNCTION_WORDS: OnceLock<HashSet<String>> = OnceLock::new();
static RU_ONE_LETTER_FUNCTION_WORDS: OnceLock<HashSet<String>> = OnceLock::new();
static USER_PROTECTED_WORDS: OnceLock<HashSet<String>> = OnceLock::new();
static RU_LIVE_PROTECTED_WORDS: OnceLock<HashSet<String>> = OnceLock::new();
static EN_APPLICATIONS: OnceLock<HashSet<String>> = OnceLock::new();
static COMMON_EN_TECHNICAL_WORDS: OnceLock<HashSet<String>> = OnceLock::new();

pub fn warm_up() {
    let _ = common_ru_words().len();
    let _ = ru_technical_loanwords().len();
    let _ = ru_live_protected_words().len();
    let _ = common_en_technical_words().len();
    let _ = linux_command_names().len();
    let _ = common_en_guard_prefixes().len();
    let _ = ru_one_letter_function_words().len();
    let _ = ru_single_letter_pronouns().len();
    let _ = ru_short_pronouns().len();
    let _ = ru_short_prepositions().len();
    let _ = ru_short_function_words().len();
    let _ = ru_hyphen_particles().len();
    let _ = ru_greeting_words().len();
    let _ = visual_b_default_replacement();
    let _ = visual_b_after_ascii_replacement();
    let _ = user_protected_words().len();
    let _ = user_protected_ascii_words().len();
}

pub fn warm_up_for_ime() {
    let _ = common_ru_words().len();
    let _ = common_en_technical_words().len();
    let _ = linux_command_names().len();
    let _ = common_en_guard_prefixes().len();
    let _ = ru_one_letter_function_words().len();
    let _ = ru_single_letter_pronouns().len();
    let _ = ru_short_pronouns().len();
    let _ = ru_short_prepositions().len();
    let _ = ru_short_function_words().len();
    let _ = ru_hyphen_particles().len();
    let _ = ru_greeting_words().len();
    let _ = visual_b_default_replacement();
    let _ = visual_b_after_ascii_replacement();
}

pub fn is_common_ru_word(word: &str) -> bool {
    common_ru_words().contains(word)
}

pub fn is_l2_surface_hot_ru_word(word: &str) -> bool {
    l2_surface_hot_ru_words().contains(word)
}

pub fn l2_surface_hot_ru_rank(word: &str) -> Option<usize> {
    l2_surface_hot_ru_rank_map().get(word).copied()
}

pub fn is_ru_technical_loanword(word: &str) -> bool {
    ru_technical_loanwords().contains(&word.trim().to_lowercase())
}

pub fn is_ru_live_protected_word(word: &str) -> bool {
    ru_live_protected_words().contains(&word.trim().to_lowercase())
}

/// Exact lowercase forms for lossless two-word boundary checks only.
pub(crate) fn is_ru_boundary_tech_form(lower: &str) -> bool {
    const DATA: &str = include_str!("../data/lexicon/ru_boundary_tech_forms.txt");
    static FORMS: OnceLock<Vec<&'static str>> = OnceLock::new();
    FORMS
        .get_or_init(|| data_lines(DATA).collect())
        .binary_search(&lower)
        .is_ok()
}

/// Immutable packaged inventory membership, not command role or use frequency.
pub fn is_linux_command_name(word: &str) -> bool {
    linux_command_names().binary_search(&word).is_ok()
}

fn linux_command_names() -> &'static Vec<&'static str> {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| data_lines(LINUX_COMMAND_DATA).collect())
}

pub fn is_common_en_technical_word(word: &str) -> bool {
    common_en_technical_words().contains(word)
}

pub fn is_common_en_guard_prefix(word: &str) -> bool {
    common_en_guard_prefixes().contains(word)
}

pub fn is_ru_one_letter_function_word(word: &str) -> bool {
    ru_one_letter_function_words().contains(word)
}

pub(crate) fn is_ru_one_letter_function_word_if_warm(word: &str) -> Option<bool> {
    Some(RU_ONE_LETTER_FUNCTION_WORDS.get()?.contains(word))
}

pub(crate) fn is_ru_short_function_word_if_warm(word: &str) -> Option<bool> {
    Some(RU_SHORT_FUNCTION_WORDS.get()?.contains(word))
}

pub(crate) fn warm_up_exact_ru_function_class() -> (u64, usize) {
    let sets = [ru_one_letter_function_words(), ru_short_function_words()];
    let resident_bytes = sets
        .iter()
        .flat_map(|words| words.iter())
        .map(|word| word.capacity() + std::mem::size_of::<String>())
        .sum();
    (fingerprint_word_sets(&sets), resident_bytes)
}

pub fn is_ru_single_letter_pronoun(word: &str) -> bool {
    ru_single_letter_pronouns().contains(word)
}

pub fn is_ru_short_pronoun(word: &str) -> bool {
    ru_short_pronouns().contains(word)
}

pub fn is_ru_short_preposition(word: &str) -> bool {
    ru_short_prepositions().contains(word)
}

pub fn is_ru_short_function_word(word: &str) -> bool {
    ru_short_function_words().contains(word)
}

pub fn is_ru_hyphen_particle(word: &str) -> bool {
    ru_hyphen_particles().contains(word)
}

pub fn is_ru_greeting_word(word: &str) -> bool {
    ru_greeting_words().contains(&word.to_lowercase())
}

pub fn visual_b_default_replacement() -> &'static str {
    first_data_word(VISUAL_B_DEFAULT_DATA)
}

pub fn visual_b_after_ascii_replacement() -> &'static str {
    first_data_word(VISUAL_B_AFTER_ASCII_DATA)
}

pub fn is_user_protected_ascii_word(word: &str) -> bool {
    if !word.is_ascii() {
        return false;
    }
    user_protected_ascii_words().contains(&word.to_ascii_lowercase())
}

pub fn is_user_protected_word(word: &str) -> bool {
    let normalized = word.trim().to_lowercase();
    !normalized.is_empty() && user_protected_words().contains(&normalized)
}

pub fn extend_user_protected_ascii_words(words: &mut HashSet<String>, min_chars: usize) {
    words.extend(
        user_protected_ascii_words()
            .iter()
            .filter(|word| word.chars().count() >= min_chars)
            .cloned(),
    );
}

pub fn extend_common_ru_words(words: &mut HashSet<String>) {
    words.extend(common_ru_words().iter().cloned());
}

pub(crate) fn warm_up_exact_ascii_protection() -> (u64, usize, usize) {
    let technical = common_en_technical_words();
    let user = user_protected_ascii_words();
    let apps = en_applications();
    let fingerprint =
        fingerprint_word_sets(&[technical, user]) ^ fingerprint_word_sets(&[apps]).rotate_left(17);
    let entries = technical.len().saturating_add(user.len());
    let resident_entries = entries.saturating_add(apps.len());
    let resident_bytes = technical
        .iter()
        .chain(user)
        .chain(apps)
        .map(|word| word.capacity())
        .sum::<usize>()
        .saturating_add(resident_entries.saturating_mul(std::mem::size_of::<String>()));
    (fingerprint, entries, resident_bytes)
}

pub(crate) fn warm_up_exact_cyrillic_protection() -> (u64, usize, usize) {
    let live = ru_live_protected_words();
    let user = user_protected_words();
    let fingerprint = fingerprint_word_sets(&[live, user]);
    let entries = live.len().saturating_add(user.len());
    let resident_bytes = live
        .iter()
        .chain(user)
        .map(|word| word.capacity())
        .sum::<usize>()
        .saturating_add(entries.saturating_mul(std::mem::size_of::<String>()));
    (fingerprint, entries, resident_bytes)
}

pub(crate) fn is_exact_cyrillic_protected_word_if_warm(word: &str) -> Option<bool> {
    let normalized = word.trim().to_lowercase();
    if normalized.is_empty() {
        return Some(false);
    }
    Some(
        RU_LIVE_PROTECTED_WORDS.get()?.contains(&normalized)
            || USER_PROTECTED_WORDS.get()?.contains(&normalized),
    )
}

fn en_applications() -> &'static HashSet<String> {
    EN_APPLICATIONS.get_or_init(|| {
        let (_, start) = COMMON_EN_TECHNICAL_DATA
            .split_once("# [applications]")
            .expect("application group");
        let (names, _) = start
            .split_once("# [/applications]")
            .expect("application group end");
        parse_word_data(names)
    })
}

pub(crate) fn is_en_application(word: &str) -> bool {
    en_applications().contains(&word.to_ascii_lowercase())
}

pub(crate) fn is_en_application_if_warm(word: &str) -> Option<bool> {
    Some(EN_APPLICATIONS.get()?.contains(word))
}

pub(crate) fn is_common_en_technical_word_if_warm(word: &str) -> Option<bool> {
    Some(COMMON_EN_TECHNICAL_WORDS.get()?.contains(word))
}

pub(crate) fn is_user_protected_ascii_word_if_warm(word: &str) -> Option<bool> {
    if !word.is_ascii() {
        return Some(false);
    }
    Some(
        USER_PROTECTED_ASCII_WORDS
            .get()?
            .contains(&word.to_ascii_lowercase()),
    )
}

pub fn extend_ru_technical_loanwords(words: &mut HashSet<String>) {
    words.extend(ru_technical_loanwords().iter().cloned());
}

pub fn common_ru_words_iter() -> impl Iterator<Item = &'static str> {
    common_ru_words_ordered().iter().map(String::as_str)
}

fn user_protected_words() -> &'static HashSet<String> {
    USER_PROTECTED_WORDS.get_or_init(|| {
        let Some(home) = std::env::var_os("HOME") else {
            return HashSet::new();
        };
        let path = std::path::PathBuf::from(home).join(PROTECTED_WORDS_PATH);
        load_plain_words(&path)
            .map(|words| {
                words
                    .into_iter()
                    .map(|word| word.trim().to_lowercase())
                    .filter(|word| !word.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn user_protected_ascii_words() -> &'static HashSet<String> {
    USER_PROTECTED_ASCII_WORDS.get_or_init(|| {
        let Some(home) = std::env::var_os("HOME") else {
            return HashSet::new();
        };
        let path = std::path::PathBuf::from(home).join(PROTECTED_WORDS_PATH);
        load_plain_words(&path)
            .map(|words| ascii_words_from_iter(words, 1))
            .unwrap_or_default()
    })
}

fn common_ru_words() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(COMMON_RU_DATA))
}

fn l2_surface_hot_ru_words() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(L2_SURFACE_HOT_RU_DATA))
}

fn l2_surface_hot_ru_rank_map() -> &'static HashMap<String, usize> {
    static RANKS: OnceLock<HashMap<String, usize>> = OnceLock::new();
    RANKS.get_or_init(|| {
        let mut ranks = HashMap::new();
        for (rank, word) in data_lines(L2_SURFACE_HOT_RU_DATA)
            .map(str::to_lowercase)
            .enumerate()
        {
            ranks.entry(word).or_insert(rank);
        }
        ranks
    })
}

fn ru_technical_loanwords() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut words = parse_word_data(RU_TECHNICAL_LOANWORDS_DATA);
        for stem in data_lines(RU_TECHNICAL_LOANWORD_STEMS_DATA) {
            for suffix in data_lines(RU_TECHNICAL_LOANWORD_SUFFIXES_DATA) {
                words.insert(format!("{stem}{suffix}"));
            }
        }
        words
    })
}

fn ru_live_protected_words() -> &'static HashSet<String> {
    RU_LIVE_PROTECTED_WORDS.get_or_init(|| parse_word_data(RU_LIVE_PROTECTED_WORDS_DATA))
}

fn common_ru_words_ordered() -> &'static Vec<String> {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| data_lines(COMMON_RU_DATA).map(str::to_lowercase).collect())
}

fn common_en_technical_words() -> &'static HashSet<String> {
    COMMON_EN_TECHNICAL_WORDS.get_or_init(|| parse_word_data(COMMON_EN_TECHNICAL_DATA))
}

fn fingerprint_word_sets(sets: &[&HashSet<String>]) -> u64 {
    let mut words = sets
        .iter()
        .flat_map(|set| set.iter().map(String::as_str))
        .collect::<Vec<_>>();
    words.sort_unstable();
    words.dedup();
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    for word in words {
        for byte in word.bytes().chain(std::iter::once(0)) {
            digest ^= u64::from(byte);
            digest = digest.wrapping_mul(0x100_0000_01b3);
        }
    }
    digest
}

fn common_en_guard_prefixes() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(COMMON_EN_GUARD_PREFIX_DATA))
}

fn ru_one_letter_function_words() -> &'static HashSet<String> {
    RU_ONE_LETTER_FUNCTION_WORDS.get_or_init(|| parse_word_data(RU_ONE_LETTER_FUNCTION_DATA))
}

fn ru_single_letter_pronouns() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(RU_SINGLE_LETTER_PRONOUN_DATA))
}

fn ru_short_pronouns() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(RU_SHORT_PRONOUN_DATA))
}

fn ru_short_prepositions() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(RU_SHORT_PREPOSITION_DATA))
}

fn ru_short_function_words() -> &'static HashSet<String> {
    RU_SHORT_FUNCTION_WORDS.get_or_init(|| parse_word_data(RU_SHORT_FUNCTION_DATA))
}

fn ru_hyphen_particles() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(RU_HYPHEN_PARTICLE_DATA))
}

fn ru_greeting_words() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| parse_word_data(RU_GREETING_WORDS_DATA))
}

fn parse_word_data(data: &str) -> HashSet<String> {
    data_lines(data).map(str::to_lowercase).collect()
}

#[cfg(test)]
fn parse_hunspell_ru_words(data: &str) -> Vec<String> {
    data.lines()
        .skip(1)
        .filter_map(|line| line.split('/').next())
        .map(str::trim)
        .filter(|word| {
            let len = word.chars().count();
            (3..=24).contains(&len)
                && word.chars().next().is_some_and(char::is_lowercase)
                && word.chars().all(crate::keyboard::is_cyrillic_letter)
        })
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
pub(crate) fn parse_ascii_word_data(data: &str, min_chars: usize) -> HashSet<String> {
    ascii_words_from_iter(data_lines(data).map(str::to_string), min_chars)
}

fn ascii_words_from_iter<I>(words: I, min_chars: usize) -> HashSet<String>
where
    I: IntoIterator<Item = String>,
{
    words
        .into_iter()
        .map(|word| word.trim().to_ascii_lowercase())
        .filter(|word| word.chars().count() >= min_chars)
        .filter(|word| {
            word.is_ascii()
                && word
                    .chars()
                    .all(|ch| ch.is_ascii_alphabetic() || ch == '-' || ch == '_')
        })
        .collect()
}

fn load_plain_words(path: &Path) -> std::io::Result<HashSet<String>> {
    let text = std::fs::read_to_string(path)?;
    Ok(parse_word_data(&text))
}

fn first_data_word(data: &'static str) -> &'static str {
    data_lines(data).next().unwrap_or("")
}

#[cfg(test)]
#[path = "lexicon_tests.rs"]
mod tests;
