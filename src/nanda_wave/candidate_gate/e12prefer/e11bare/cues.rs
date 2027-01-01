//! Left-context W3G case and number probabilities for the E11 replay.
use std::borrow::Cow;

const LEFT: usize = 3;
const BUCKETS: usize = 1 << 18;
const CASES: usize = 6;
const JOINT: usize = 12;
const OUTPUTS: usize = CASES + JOINT + 1;
const MAGIC: &[u8; 8] = b"W3GCUE01";
const HEADER_BYTES: usize = 16;
const BIAS_BYTES: usize = OUTPUTS * 8;
const POSITIONS: [&str; LEFT] = ["0", "1", "2"];

pub(super) type Probabilities = ([f64; CASES], [f64; JOINT], [f64; 2]);

pub(super) struct Engine<'a> {
    bias: [f64; OUTPUTS],
    weights: &'a [u8],
    width: usize,
}

impl<'a> Engine<'a> {
    /// Opens a pinned artifact. Each bucket holds all 19 coefficients together.
    pub(super) fn from_bytes(bytes: &'a [u8]) -> Option<Self> {
        let header = bytes.get(..HEADER_BYTES)?;
        if &header[..8] != MAGIC || header[9..].iter().any(|&byte| byte != 0) {
            return None;
        }
        let width = usize::from(header[8]);
        if !matches!(width, 4 | 8)
            || bytes.len() != HEADER_BYTES + BIAS_BYTES + BUCKETS * OUTPUTS * width
        {
            return None;
        }
        let (bias_bytes, weights) = bytes[HEADER_BYTES..].split_at(BIAS_BYTES);
        let mut bias = [0.0; OUTPUTS];
        for (out, bytes) in bias.iter_mut().zip(bias_bytes.chunks_exact(8)) {
            *out = f64::from_le_bytes(bytes.try_into().ok()?);
            if !out.is_finite() {
                return None;
            }
        }
        Some(Self {
            bias,
            weights,
            width,
        })
    }

    /// Left words run oldest to newest. The frame starts with the current gap.
    /// No frame means the caller lacks evidence. An explicit ["-"] with no
    /// words is the fitted sentence-start prior, as in the Python replay.
    pub(super) fn evaluate<L: AsRef<str>, T: AsRef<str>>(
        &self,
        left: &[&str],
        frame: &[&str],
        morphology: &mut impl FnMut(&str) -> Vec<(L, T)>,
    ) -> Option<Probabilities> {
        if !valid_inputs(left, frame) {
            return None;
        }
        let features = sparse_features(left, frame, morphology);
        self.predict(&features)
    }

    fn predict(&self, features: &[(usize, i32)]) -> Option<Probabilities> {
        let norm = features
            .iter()
            .map(|&(_, count)| f64::from(count).powi(2))
            .sum::<f64>()
            .sqrt();
        let stride = OUTPUTS * self.width;
        let mut logits = [0.0; OUTPUTS];
        if norm > 0.0 {
            for &(bucket, count) in features {
                let value = f64::from(count) / norm;
                let start = bucket * stride;
                let row = &self.weights[start..start + stride];
                for (out, bytes) in logits.iter_mut().zip(row.chunks_exact(self.width)) {
                    let weight = if self.width == 8 {
                        f64::from_le_bytes(bytes.try_into().ok()?)
                    } else {
                        f64::from(f32::from_le_bytes(bytes.try_into().ok()?))
                    };
                    *out += value * weight;
                }
            }
        }
        for (out, bias) in logits.iter_mut().zip(self.bias) {
            *out += bias;
            if !out.is_finite() {
                return None;
            }
            *out = 1.0 / (1.0 + (-*out).exp());
        }
        let (case, rest) = logits.split_at(CASES);
        let (joint, number) = rest.split_at(JOINT);
        Some((
            normalize(case)?,
            normalize(joint)?,
            [1.0 - number[0], number[0]],
        ))
    }
}

fn normalize<const N: usize>(scores: &[f64]) -> Option<[f64; N]> {
    let total: f64 = scores.iter().sum();
    (total > 0.0).then(|| std::array::from_fn(|i| scores[i] / total))
}

const DIGITS: [&str; 20] = [
    "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10", "D11", "D12", "D13", "D14",
    "D15", "D16", "D17", "D18", "D19",
];

/// Starts of ten-digit Unicode Nd blocks as of Unicode 16. char::is_numeric
/// also accepts fractions, superscripts and Roman numerals.
const DECIMAL_STARTS: &[u32] = &[
    0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xde6,
    0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50,
    0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
    0x104a0, 0x10d30, 0x10d40, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0,
    0x11650, 0x116c0, 0x116d0, 0x116da, 0x11730, 0x118e0, 0x11950, 0x11bf0, 0x11c50, 0x11d50,
    0x11da0, 0x11f50, 0x16130, 0x16a60, 0x16ac0, 0x16b50, 0x16d70, 0x1ccf0, 0x1d7ce, 0x1d7d8,
    0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0, 0x1e4f0, 0x1e5f1, 0x1e950, 0x1fbf0,
];

// Rust alphabetic includes Letter_Number and some combining marks. Python
// gap() uses isalpha() after casefolding, so exclude the Unicode 16 ranges
// where those predicates differ.
const ALPHABETIC_NOT_LETTERS: &[(u32, u32)] = &[
    (0x363, 0x36f),
    (0x5b0, 0x5bd),
    (0x5bf, 0x5bf),
    (0x5c1, 0x5c2),
    (0x5c4, 0x5c5),
    (0x5c7, 0x5c7),
    (0x610, 0x61a),
    (0x64b, 0x657),
    (0x659, 0x65f),
    (0x670, 0x670),
    (0x6d6, 0x6dc),
    (0x6e1, 0x6e4),
    (0x6e7, 0x6e8),
    (0x6ed, 0x6ed),
    (0x711, 0x711),
    (0x730, 0x73f),
    (0x7a6, 0x7b0),
    (0x816, 0x817),
    (0x81b, 0x823),
    (0x825, 0x827),
    (0x829, 0x82c),
    (0x897, 0x897),
    (0x8d4, 0x8df),
    (0x8e3, 0x8e9),
    (0x8f0, 0x903),
    (0x93a, 0x93b),
    (0x93e, 0x94c),
    (0x94e, 0x94f),
    (0x955, 0x957),
    (0x962, 0x963),
    (0x981, 0x983),
    (0x9be, 0x9c4),
    (0x9c7, 0x9c8),
    (0x9cb, 0x9cc),
    (0x9d7, 0x9d7),
    (0x9e2, 0x9e3),
    (0xa01, 0xa03),
    (0xa3e, 0xa42),
    (0xa47, 0xa48),
    (0xa4b, 0xa4c),
    (0xa51, 0xa51),
    (0xa70, 0xa71),
    (0xa75, 0xa75),
    (0xa81, 0xa83),
    (0xabe, 0xac5),
    (0xac7, 0xac9),
    (0xacb, 0xacc),
    (0xae2, 0xae3),
    (0xafa, 0xafc),
    (0xb01, 0xb03),
    (0xb3e, 0xb44),
    (0xb47, 0xb48),
    (0xb4b, 0xb4c),
    (0xb56, 0xb57),
    (0xb62, 0xb63),
    (0xb82, 0xb82),
    (0xbbe, 0xbc2),
    (0xbc6, 0xbc8),
    (0xbca, 0xbcc),
    (0xbd7, 0xbd7),
    (0xc00, 0xc04),
    (0xc3e, 0xc44),
    (0xc46, 0xc48),
    (0xc4a, 0xc4c),
    (0xc55, 0xc56),
    (0xc62, 0xc63),
    (0xc81, 0xc83),
    (0xcbe, 0xcc4),
    (0xcc6, 0xcc8),
    (0xcca, 0xccc),
    (0xcd5, 0xcd6),
    (0xce2, 0xce3),
    (0xcf3, 0xcf3),
    (0xd00, 0xd03),
    (0xd3e, 0xd44),
    (0xd46, 0xd48),
    (0xd4a, 0xd4c),
    (0xd57, 0xd57),
    (0xd62, 0xd63),
    (0xd81, 0xd83),
    (0xdcf, 0xdd4),
    (0xdd6, 0xdd6),
    (0xdd8, 0xddf),
    (0xdf2, 0xdf3),
    (0xe31, 0xe31),
    (0xe34, 0xe3a),
    (0xe4d, 0xe4d),
    (0xeb1, 0xeb1),
    (0xeb4, 0xeb9),
    (0xebb, 0xebc),
    (0xecd, 0xecd),
    (0xf71, 0xf83),
    (0xf8d, 0xf97),
    (0xf99, 0xfbc),
    (0x102b, 0x1036),
    (0x1038, 0x1038),
    (0x103b, 0x103e),
    (0x1056, 0x1059),
    (0x105e, 0x1060),
    (0x1062, 0x1064),
    (0x1067, 0x106d),
    (0x1071, 0x1074),
    (0x1082, 0x108d),
    (0x108f, 0x108f),
    (0x109a, 0x109d),
    (0x16ee, 0x16f0),
    (0x1712, 0x1713),
    (0x1732, 0x1733),
    (0x1752, 0x1753),
    (0x1772, 0x1773),
    (0x17b6, 0x17c8),
    (0x1885, 0x1886),
    (0x18a9, 0x18a9),
    (0x1920, 0x192b),
    (0x1930, 0x1938),
    (0x1a17, 0x1a1b),
    (0x1a55, 0x1a5e),
    (0x1a61, 0x1a74),
    (0x1abf, 0x1ac0),
    (0x1acc, 0x1ace),
    (0x1b00, 0x1b04),
    (0x1b35, 0x1b43),
    (0x1b80, 0x1b82),
    (0x1ba1, 0x1ba9),
    (0x1bac, 0x1bad),
    (0x1be7, 0x1bf1),
    (0x1c24, 0x1c36),
    (0x1dd3, 0x1df4),
    (0x2160, 0x2182),
    (0x2185, 0x2188),
    (0x24b6, 0x24e9),
    (0x2de0, 0x2dff),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303a),
    (0xa674, 0xa67b),
    (0xa69e, 0xa69f),
    (0xa6e6, 0xa6ef),
    (0xa802, 0xa802),
    (0xa80b, 0xa80b),
    (0xa823, 0xa827),
    (0xa880, 0xa881),
    (0xa8b4, 0xa8c3),
    (0xa8c5, 0xa8c5),
    (0xa8ff, 0xa8ff),
    (0xa926, 0xa92a),
    (0xa947, 0xa952),
    (0xa980, 0xa983),
    (0xa9b4, 0xa9bf),
    (0xa9e5, 0xa9e5),
    (0xaa29, 0xaa36),
    (0xaa43, 0xaa43),
    (0xaa4c, 0xaa4d),
    (0xaa7b, 0xaa7d),
    (0xaab0, 0xaab0),
    (0xaab2, 0xaab4),
    (0xaab7, 0xaab8),
    (0xaabe, 0xaabe),
    (0xaaeb, 0xaaef),
    (0xaaf5, 0xaaf5),
    (0xabe3, 0xabea),
    (0xfb1e, 0xfb1e),
    (0x10140, 0x10174),
    (0x10341, 0x10341),
    (0x1034a, 0x1034a),
    (0x10376, 0x1037a),
    (0x103d1, 0x103d5),
    (0x10a01, 0x10a03),
    (0x10a05, 0x10a06),
    (0x10a0c, 0x10a0f),
    (0x10d24, 0x10d27),
    (0x10d69, 0x10d69),
    (0x10eab, 0x10eac),
    (0x10efc, 0x10efc),
    (0x11000, 0x11002),
    (0x11038, 0x11045),
    (0x11073, 0x11074),
    (0x11080, 0x11082),
    (0x110b0, 0x110b8),
    (0x110c2, 0x110c2),
    (0x11100, 0x11102),
    (0x11127, 0x11132),
    (0x11145, 0x11146),
    (0x11180, 0x11182),
    (0x111b3, 0x111bf),
    (0x111ce, 0x111cf),
    (0x1122c, 0x11234),
    (0x11237, 0x11237),
    (0x1123e, 0x1123e),
    (0x11241, 0x11241),
    (0x112df, 0x112e8),
    (0x11300, 0x11303),
    (0x1133e, 0x11344),
    (0x11347, 0x11348),
    (0x1134b, 0x1134c),
    (0x11357, 0x11357),
    (0x11362, 0x11363),
    (0x113b8, 0x113c0),
    (0x113c2, 0x113c2),
    (0x113c5, 0x113c5),
    (0x113c7, 0x113ca),
    (0x113cc, 0x113cd),
    (0x11435, 0x11441),
    (0x11443, 0x11445),
    (0x114b0, 0x114c1),
    (0x115af, 0x115b5),
    (0x115b8, 0x115be),
    (0x115dc, 0x115dd),
    (0x11630, 0x1163e),
    (0x11640, 0x11640),
    (0x116ab, 0x116b5),
    (0x1171d, 0x1172a),
    (0x1182c, 0x11838),
    (0x11930, 0x11935),
    (0x11937, 0x11938),
    (0x1193b, 0x1193c),
    (0x11940, 0x11940),
    (0x11942, 0x11942),
    (0x119d1, 0x119d7),
    (0x119da, 0x119df),
    (0x119e4, 0x119e4),
    (0x11a01, 0x11a0a),
    (0x11a35, 0x11a39),
    (0x11a3b, 0x11a3e),
    (0x11a51, 0x11a5b),
    (0x11a8a, 0x11a97),
    (0x11c2f, 0x11c36),
    (0x11c38, 0x11c3e),
    (0x11c92, 0x11ca7),
    (0x11ca9, 0x11cb6),
    (0x11d31, 0x11d36),
    (0x11d3a, 0x11d3a),
    (0x11d3c, 0x11d3d),
    (0x11d3f, 0x11d41),
    (0x11d43, 0x11d43),
    (0x11d47, 0x11d47),
    (0x11d8a, 0x11d8e),
    (0x11d90, 0x11d91),
    (0x11d93, 0x11d96),
    (0x11ef3, 0x11ef6),
    (0x11f00, 0x11f01),
    (0x11f03, 0x11f03),
    (0x11f34, 0x11f3a),
    (0x11f3e, 0x11f40),
    (0x12400, 0x1246e),
    (0x1611e, 0x1612e),
    (0x16f4f, 0x16f4f),
    (0x16f51, 0x16f87),
    (0x16f8f, 0x16f92),
    (0x16ff0, 0x16ff1),
    (0x1bc9e, 0x1bc9e),
    (0x1e000, 0x1e006),
    (0x1e008, 0x1e018),
    (0x1e01b, 0x1e021),
    (0x1e023, 0x1e024),
    (0x1e026, 0x1e02a),
    (0x1e08f, 0x1e08f),
    (0x1e947, 0x1e947),
    (0x1f130, 0x1f149),
    (0x1f150, 0x1f169),
    (0x1f170, 0x1f189),
];

fn has_folded_letter(ch: char) -> bool {
    if !ch.is_alphabetic() {
        return false;
    }
    let cp = u32::from(ch);
    let at = ALPHABETIC_NOT_LETTERS.partition_point(|&(start, _)| start <= cp);
    at == 0 || ALPHABETIC_NOT_LETTERS[at - 1].1 < cp
}

fn decimal(ch: char) -> bool {
    if ch.is_ascii() {
        return ch.is_ascii_digit();
    }
    let cp = u32::from(ch);
    let at = DECIMAL_STARTS.partition_point(|&start| start <= cp);
    at > 0 && cp - DECIMAL_STARTS[at - 1] < 10
}

pub(super) fn valid_inputs(left: &[&str], frame: &[&str]) -> bool {
    left.len() <= LEFT
        && frame.len() == (left.len() + 1).min(LEFT)
        && left.iter().all(|word| russian_lower(word))
        && frame.iter().all(|gap| valid_gap(gap))
}

fn valid_gap(gap: &str) -> bool {
    fn part(value: &str) -> bool {
        matches!(value, "comma" | "num" | "word" | "mark") || DIGITS.contains(&value)
    }
    gap == "-"
        || gap
            .split_once('/')
            .map_or_else(|| part(gap), |(first, second)| part(first) && part(second))
}

fn russian_lower(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|ch| matches!(ch, 'а'..='я' | 'ё'))
}

fn folded_russian(ch: char) -> Option<char> {
    Some(match ch {
        'а'..='я' | 'ё' => ch,
        'А'..='Я' | 'Ё' => ch.to_lowercase().next()?,
        'ᲀ' => 'в',
        'ᲁ' => 'д',
        'ᲂ' => 'о',
        'ᲃ' => 'с',
        'ᲄ' | 'ᲅ' => 'т',
        'ᲆ' => 'ъ',
        _ => return None,
    })
}

fn russian_word(token: &str) -> Option<Cow<'_, str>> {
    if russian_lower(token) {
        Some(Cow::Borrowed(token))
    } else {
        token
            .chars()
            .map(folded_russian)
            .collect::<Option<String>>()
            .map(Cow::Owned)
    }
}

fn gap_part(token: &str) -> &'static str {
    if token.bytes().all(|byte| byte.is_ascii_digit()) {
        let mut digits = token.bytes().rev();
        let units = usize::from(digits.next().expect("nonempty token") - b'0');
        return DIGITS[units + usize::from(digits.next() == Some(b'1')) * 10];
    }
    if token == "," {
        "comma"
    } else if token.chars().any(decimal) {
        "num"
    } else if token.chars().any(has_folded_letter) {
        "word"
    } else {
        "mark"
    }
}

#[derive(Clone, Copy, Default)]
struct Gap {
    older: Option<&'static str>,
    recent: Option<&'static str>,
}

impl Gap {
    fn push(&mut self, part: &'static str) {
        self.older = self.recent.replace(part);
    }

    fn encode(self) -> Cow<'static, str> {
        match (self.older, self.recent) {
            (Some(first), Some(second)) => Cow::Owned(format!("{first}/{second}")),
            (_, Some(second)) => Cow::Borrowed(second),
            _ => Cow::Borrowed("-"),
        }
    }
}

/// A bounded snapshot reconstructed from visible left text or decoded
/// left tokens. It does not hold a current word or any request identity.
#[derive(Default)]
pub(super) struct Frame<'a> {
    words: [Cow<'a, str>; LEFT],
    gaps: [Gap; LEFT],
    len: usize,
}

impl<'a> Frame<'a> {
    #[cfg(test)]
    fn from_tokens(tokens: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut frame = Self::default();
        for token in tokens {
            if token.is_empty() || token.chars().any(char::is_whitespace) {
                return None;
            }
            frame.observe(token);
        }
        Some(frame)
    }

    /// Text before the current prefix from the same field. An empty span has
    /// no visible evidence. Within a whitespace span preserve mixed tokens
    /// and split visible leading and trailing punctuation.
    pub(super) fn from_context_prefix(prefix: &'a str) -> Option<Self> {
        let mut frame = Self::default();
        let mut observed = false;
        for span in prefix.split_whitespace() {
            observed = true;
            if let Some(first) = span.find(char::is_alphanumeric) {
                let last = span.rfind(char::is_alphanumeric)?;
                let end = last + span[last..].chars().next()?.len_utf8();
                for (start, ch) in span[..first].char_indices() {
                    frame.observe(&span[start..start + ch.len_utf8()]);
                }
                frame.observe(&span[first..end]);
                for (start, ch) in span[end..].char_indices() {
                    frame.observe(&span[end + start..end + start + ch.len_utf8()]);
                }
            } else {
                frame.observe(span);
            }
        }
        observed.then_some(frame)
    }

    #[cfg(test)]
    fn left(&self) -> impl ExactSizeIterator<Item = &str> {
        self.words[..self.len].iter().map(Cow::as_ref)
    }

    pub(super) fn with_inputs<T>(&self, read: impl FnOnce(&[&str], &[&str]) -> T) -> T {
        let left = self.words.each_ref().map(Cow::as_ref);
        let encoded = self.gaps.map(Gap::encode);
        let gaps = encoded.each_ref().map(Cow::as_ref);
        read(&left[..self.len], &gaps[..(self.len + 1).min(LEFT)])
    }

    fn observe(&mut self, token: &'a str) {
        if let Some(word) = russian_word(token) {
            if self.len == LEFT {
                self.words.rotate_left(1);
            } else {
                self.len += 1;
            }
            self.words[self.len - 1] = word;
            self.gaps.rotate_right(1);
            self.gaps[0] = Gap::default();
        } else if token.contains(['.', '!', '?']) {
            *self = Self::default();
        } else {
            self.gaps[0].push(gap_part(token));
        }
    }
}

struct Attributes<'a> {
    tags: Vec<&'a str>,
    poses: Vec<&'a str>,
    lemmas: Vec<&'a str>,
    pos_type: String,
}

impl<'a> Attributes<'a> {
    fn new<L: AsRef<str>, T: AsRef<str>>(readings: &'a [(L, T)]) -> Self {
        let mut tags: Vec<_> = readings.iter().map(|(_, tag)| tag.as_ref()).collect();
        tags.sort_unstable();
        tags.dedup();
        let mut poses: Vec<_> = tags
            .iter()
            .map(|tag| tag.split('.').next().unwrap_or_default())
            .collect();
        poses.sort_unstable();
        poses.dedup();
        if poses.is_empty() {
            poses.push("?");
        }
        let mut lemmas: Vec<_> = readings
            .iter()
            .map(|(lemma, _)| lemma.as_ref())
            .filter(|lemma| !lemma.is_empty())
            .collect();
        lemmas.sort_unstable();
        lemmas.dedup();
        let pos_type = poses.join("|");
        Self {
            tags,
            poses,
            lemmas,
            pos_type,
        }
    }
}

fn visit_features<L: AsRef<str>, T: AsRef<str>>(
    left: &[&str],
    frame: &[&str],
    morphology: &mut impl FnMut(&str) -> Vec<(L, T)>,
    mut visit: impl FnMut(&str),
) {
    let readings: Vec<_> = left.iter().rev().map(|word| morphology(word)).collect();
    let attrs: Vec<_> = readings
        .iter()
        .map(|items| Attributes::new(items))
        .collect();
    let mut feature = String::new();
    let mut add = |parts: &[&str]| {
        feature.clear();
        for part in parts {
            feature.push_str(part);
        }
        visit(&feature);
    };
    add(&["size=", ["0", "1", "2", "3"][left.len()]]);
    for (&pos, &gap) in POSITIONS.iter().zip(frame) {
        if gap != "-" {
            add(&[pos, "D=", gap]);
        }
    }
    for (i, (&word, attr)) in left.iter().rev().zip(&attrs).enumerate() {
        let pos = POSITIONS[i];
        add(&[pos, "w=", word]);
        for lemma in &attr.lemmas {
            add(&[pos, "a=", lemma]);
        }
        let mut starts = word.char_indices().rev().map(|(idx, _)| idx);
        for size in ["s1=", "s2=", "s3="] {
            add(&[pos, size, &word[starts.next().unwrap_or(0)..]]);
        }
        for tag in &attr.tags {
            add(&[pos, "t=", tag]);
        }
        for role in &attr.poses {
            add(&[pos, "p=", role]);
        }
        let kind = attr.pos_type.as_str();
        let gap = frame[i];
        if gap != "-" {
            add(&[pos, "m=", gap, ":", kind]);
            add(&[pos, "o=", word, ":", gap]);
        }
        if i > 0 {
            let recent = &attrs[i - 1];
            let recent_word = left[left.len() - i];
            add(&[pos, "pp=", kind, ":", &recent.pos_type]);
            add(&[pos, "wa=", word, ":", &recent.pos_type]);
            add(&[pos, "aw=", kind, ":", recent_word]);
            add(&[pos, "ww=", word, ":", recent_word]);
            for lemma in attr.lemmas.iter().take(3) {
                add(&[pos, "la=", lemma, ":", &recent.pos_type]);
            }
            for lemma in recent.lemmas.iter().take(3) {
                add(&[pos, "al=", kind, ":", lemma]);
            }
        }
    }
    if let [nearest, middle, farthest] = attrs.as_slice() {
        add(&[
            "frame=",
            &nearest.pos_type,
            "/",
            &middle.pos_type,
            "/",
            &farthest.pos_type,
        ]);
        add(&["apart=", left[0], ":", left[2]]);
        add(&[
            "outer=",
            &farthest.pos_type,
            ":",
            &middle.pos_type,
            ":",
            left[2],
        ]);
    }
}

fn sparse_features<L: AsRef<str>, T: AsRef<str>>(
    left: &[&str],
    frame: &[&str],
    morphology: &mut impl FnMut(&str) -> Vec<(L, T)>,
) -> Vec<(usize, i32)> {
    let mut features = Vec::new();
    visit_features(left, frame, morphology, |text| {
        let hash = murmurhash3(text.as_bytes());
        features.push((
            hash.unsigned_abs() as usize % BUCKETS,
            if hash < 0 { -1 } else { 1 },
        ));
    });
    features.sort_unstable_by_key(|&(bucket, _)| bucket);
    let mut count = 0;
    for i in 0..features.len() {
        if count > 0 && features[count - 1].0 == features[i].0 {
            features[count - 1].1 += features[i].1;
        } else {
            features[count] = features[i];
            count += 1;
        }
    }
    features.truncate(count);
    features.retain(|&(_, value)| value != 0);
    features
}

/// MurmurHash3 x86_32, seed zero, matching sklearn FeatureHasher. This is
/// signed feature mapping. For 2^18 buckets INT32_MIN maps to bucket zero.
fn murmurhash3(bytes: &[u8]) -> i32 {
    fn mix(k: u32) -> u32 {
        k.wrapping_mul(0xcc9e2d51)
            .rotate_left(15)
            .wrapping_mul(0x1b873593)
    }
    let mut hash = 0u32;
    let mut chunks = bytes.chunks_exact(4);
    for chunk in &mut chunks {
        hash ^= mix(u32::from_le_bytes(chunk.try_into().expect("four bytes")));
        hash = hash
            .rotate_left(13)
            .wrapping_mul(5)
            .wrapping_add(0xe6546b64);
    }
    let mut tail = [0; 4];
    tail[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
    hash ^= mix(u32::from_le_bytes(tail));
    hash ^= bytes.len() as u32;
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85ebca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2ae35);
    (hash ^ (hash >> 16)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs};

    fn frame_view(frame: &Frame<'_>) -> (Vec<String>, Vec<String>) {
        (
            frame.left().map(str::to_owned).collect(),
            frame.gaps[..(frame.len + 1).min(LEFT)]
                .iter()
                .map(|&gap| gap.encode().into_owned())
                .collect(),
        )
    }

    #[test]
    fn w3g_observes_only_real_left_tokens() {
        let frame = Frame::from_tokens(["Старое", ".", "ДВА", "12", ",", "слова", "21"]).unwrap();
        assert_eq!(
            frame_view(&frame),
            (
                vec!["два".to_string(), "слова".to_string()],
                vec!["D1", "D12/comma", "-"]
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            )
        );
        let visible = Frame::from_context_prefix("Старое! ДВА 12, слова 21 ").unwrap();
        assert_eq!(frame_view(&visible), frame_view(&frame));
        let neutral = Frame::from_context_prefix("раз два три четыре ").unwrap();
        assert_eq!(neutral.left().collect::<Vec<_>>(), ["два", "три", "четыре"]);
        assert!(neutral.gaps.iter().all(|gap| gap.encode() == "-"));
        let explicit_reset = Frame::from_context_prefix("контекст? ").unwrap();
        assert!(explicit_reset.left().len() == 0);
        assert!(Frame::from_context_prefix(" ").is_none());
        assert!(Frame::from_tokens(["не токен"]).is_none());
        let attached = Frame::from_context_prefix("отчёт-17 ").unwrap();
        assert!(attached.left().len() == 0);
        assert_eq!(attached.gaps[0].encode(), "num");
    }

    #[test]
    fn w3g_gap_suffixes_and_decimal_categories() {
        let frame = Frame::from_tokens(["старый", ",", "9919", "2x", "42"]).unwrap();
        assert_eq!(frame.gaps[0].encode(), "num/D2");
        assert_eq!(gap_part("9919"), "D19");
        assert_eq!(gap_part("121"), "D1");
        assert_eq!(gap_part("١٢"), "num");
        assert_eq!(gap_part("¹²"), "mark");
        assert_eq!(gap_part("English"), "word");
        assert_eq!(gap_part("Ⅳ"), "mark");
        assert_eq!(gap_part("ְ"), "mark");
        assert_eq!(gap_part("ͅ"), "word");
        let folded = Frame::from_tokens(["Слоᲀо"]).unwrap();
        assert_eq!(folded.left().collect::<Vec<_>>(), ["слово"]);
    }

    #[test]
    fn w3g_abstains_before_morphology_on_missing_or_malformed_frame() {
        let model = Engine {
            bias: [0.0; OUTPUTS],
            weights: &[],
            width: 8,
        };
        let mut no_call = |_: &str| -> Vec<(&str, &str)> { panic!("no available context") };
        for (left, frame) in [
            (&[][..], &[][..]),
            (&["дом"][..], &["-"][..]),
            (&["дом", "кот"][..], &["-", "D00", "-"][..]),
            (&["two"][..], &["-", "-"][..]),
            (&["дом"][..], &["num/mark/comma", "-"][..]),
            (&["а", "б", "в", "г"][..], &["-", "-", "-"][..]),
        ] {
            assert!(model.evaluate(left, frame, &mut no_call).is_none());
        }
        let (case, joint, number) = model.predict(&[]).unwrap();
        assert_eq!(case, [1.0 / 6.0; 6]);
        assert_eq!(joint, [1.0 / 12.0; 12]);
        assert_eq!(number, [0.5; 2]);
        assert!(Engine::from_bytes(b"W3GCUE01").is_none());
    }

    #[test]
    fn w3g_preserves_signed_hashes_and_reading_sets() {
        assert_eq!(murmurhash3(b""), 0);
        assert_eq!(murmurhash3(b"foo"), -156_908_512);
        assert_eq!(murmurhash3(b"hello"), 613_153_351);
        let mut analyzed = |_: &str| vec![("слово", "N.Gen.Sing.N"), ("слово", "N.Gen.Sing.N")];
        let mut features = Vec::new();
        visit_features(&["я"], &["D12", "-"], &mut analyzed, |feature| {
            features.push(feature.to_owned());
        });
        assert_eq!(
            features,
            [
                "size=1",
                "0D=D12",
                "0w=я",
                "0a=слово",
                "0s1=я",
                "0s2=я",
                "0s3=я",
                "0t=N.Gen.Sing.N",
                "0p=N",
                "0m=D12:N",
                "0o=я:D12"
            ]
        );
        let mut out_of_vocabulary = |_: &str| Vec::<(&str, &str)>::new();
        let mut unknown = Vec::new();
        visit_features(
            &["слово"],
            &["-", "-"],
            &mut out_of_vocabulary,
            |feature| {
                unknown.push(feature.to_owned());
            },
        );
        assert!(unknown.contains(&"0p=?".to_owned()));
        assert!(unknown.iter().all(|item| !item.starts_with("0t=")));
    }

    #[test]
    #[ignore = "requires pinned Mini export and left-only reference fixtures"]
    fn w3g_reference_parity() {
        let model_bytes = fs::read(env::var_os("CUES_MODEL").expect("CUES_MODEL")).unwrap();
        let model = Engine::from_bytes(&model_bytes).expect("pinned blob");
        let fixture =
            fs::read_to_string(env::var_os("CUES_FIXTURES").expect("CUES_FIXTURES")).unwrap();
        let mut max_error = 0.0f64;
        let mut max_log_error = 0.0f64;
        let mut rows = 0;
        for (line_at, line) in fixture.lines().enumerate() {
            let columns: Vec<_> = line.split('\t').collect();
            assert_eq!(columns.len(), 5);
            let left: Vec<_> = columns[0].split_whitespace().collect();
            let frame: Vec<_> = columns[1].split_whitespace().collect();
            let readings: Vec<Vec<_>> = columns[2]
                .split(';')
                .map(|field| {
                    field
                        .split_whitespace()
                        .map(|pair| pair.split_once(':').unwrap())
                        .collect()
                })
                .collect();
            let mut morphology =
                |word: &str| readings[left.iter().position(|&w| w == word).unwrap()].clone();
            let expected_sparse: Vec<_> = columns[3]
                .split_whitespace()
                .map(|cell| {
                    let (key, value) = cell.split_once(':').unwrap();
                    (key.parse::<usize>().unwrap(), value.parse::<i32>().unwrap())
                })
                .collect();
            assert_eq!(
                sparse_features(&left, &frame, &mut morphology),
                expected_sparse,
                "row {line_at}"
            );
            let (case, joint, number) = model.evaluate(&left, &frame, &mut morphology).unwrap();
            let actual = case.into_iter().chain(joint).chain(number);
            let expected = columns[4]
                .split_whitespace()
                .map(|value| value.parse::<f64>().unwrap());
            assert_eq!(expected.clone().count(), CASES + JOINT + 2);
            for (p, q) in actual.zip(expected) {
                max_error = max_error.max((p - q).abs());
                max_log_error =
                    max_log_error.max((p.max(1.0e-15).ln() - q.max(1.0e-15).ln()).abs());
            }
            rows += 1;
        }
        eprintln!(
            "W3G rows={rows} width={} max_abs={max_error:.6e} max_log={max_log_error:.6e}",
            model.width
        );
        assert!(rows > 0);
        let (absolute_limit, log_limit) = if model.width == 8 {
            (2.0e-14, 2.0e-12)
        } else {
            (2.0e-6, 2.0e-4)
        };
        assert!(max_error <= absolute_limit && max_log_error <= log_limit);
    }
}
