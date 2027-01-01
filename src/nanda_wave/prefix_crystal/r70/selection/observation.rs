//! Builds Q73 observations from an already ordered General list.

use std::ops::Range;
use std::str;

const MAGIC: &[u8; 8] = b"Q73WORD1";
const ROLE_COUNT: usize = 193;
const MAX_ROWS: usize = 12;
const ROW_BYTES: usize = 39;

pub struct Lexicon {
    text: String,
    words: Vec<Range<usize>>,
    roles: Vec<(Box<str>, u8)>,
}

#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub word: &'a str,
    pub lemma: &'a str,
    pub role: &'a str,
    pub score: f32,
    pub common: bool,
}

impl Lexicon {
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let mut input = b
            .strip_prefix(MAGIC)
            .ok_or_else(|| "invalid Q73WORD1 magic".to_owned())?;
        let count = usize::try_from(u32::from_le_bytes(read(&mut input)?))
            .map_err(|error| error.to_string())?;
        // A nonempty word needs at least three bytes and a tag at least two.
        let minimum_roles = ROLE_COUNT * 2;
        if input.len() < minimum_roles || count > (input.len() - minimum_roles) / 3 {
            return Err("Q73WORD1 word count exceeds payload".to_owned());
        }

        let mut words = Vec::new();
        words
            .try_reserve_exact(count)
            .map_err(|error| error.to_string())?;
        let mut text = String::new();
        let mut previous = None;
        for index in 0..count {
            let len = usize::from(u16::from_le_bytes(read(&mut input)?));
            let word = str::from_utf8(take(&mut input, len)?)
                .map_err(|error| format!("word {}: {error}", index + 1))?;
            if word.is_empty() || previous.is_some_and(|last| word <= last) {
                return Err(format!(
                    "word {}: expected strictly increasing nonempty strings",
                    index + 1
                ));
            }
            text.try_reserve(word.len())
                .map_err(|error| error.to_string())?;
            let start = text.len();
            text.push_str(word);
            words.push(start..text.len());
            previous = Some(word);
        }

        let mut roles = Vec::with_capacity(ROLE_COUNT);
        for index in 0..ROLE_COUNT {
            let [len] = read(&mut input)?;
            let role = take(&mut input, usize::from(len))?;
            if role.is_empty() || !role.is_ascii() {
                return Err(format!("role {index}: expected a nonempty ASCII tag"));
            }
            let role = str::from_utf8(role).map_err(|error| format!("role {index}: {error}"))?;
            roles.push((Box::<str>::from(role), index as u8));
        }
        if !input.is_empty() {
            return Err("trailing bytes in Q73WORD1".to_owned());
        }
        roles.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        if roles.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err("duplicate role tag in Q73WORD1".to_owned());
        }
        Ok(Self { text, words, roles })
    }

    pub fn observe(
        &self,
        left: &str,
        prefix: &str,
        shown: &[Row<'_>],
        peak: f32,
        id: u32,
        out: &mut [u8; 468],
    ) -> Result<([u32; 6], usize), String> {
        let context = self.context(left);
        if shown.is_empty() {
            if peak != 0.0 {
                return Err("empty list requires peak zero".to_owned());
            }
            return Ok((context, 0));
        }
        if shown.len() > MAX_ROWS || !peak.is_finite() || peak <= 0.0 {
            return Err("expected at most twelve rows and a finite positive peak".to_owned());
        }

        let width = prefix.chars().count();
        let mut lengths = [0_u8; MAX_ROWS];
        for (index, row) in shown.iter().enumerate() {
            let length = row.word.chars().count();
            if !row.word.starts_with(prefix)
                || !row.word.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
                || length > 32
                || !(1..=16).contains(&length.saturating_sub(width))
            {
                return Err(format!("row {index}: invalid Russian completion"));
            }
            if !row.score.is_finite() || row.score <= 0.0 || row.score > peak {
                return Err(format!("row {index}: score outside (0, peak]"));
            }
            if shown[..index].iter().any(|other| other.word == row.word) {
                return Err(format!("row {index}: duplicate surface"));
            }
            lengths[index] = length as u8;
        }

        let leader = &shown[0];
        if left.is_empty()
            || !(3..=18).contains(&width)
            || shown.len() < 2
            || leader.lemma.is_empty()
            || leader.lemma == "_"
            || !marked(leader.role)
        {
            return Ok((context, 0));
        }

        let family = leader.role.as_bytes().first();
        let mut selected = [0_usize; MAX_ROWS];
        let mut len = 1;
        let mut same_lemma = 1_u8;
        let mut same_family = 1_u8;
        let mut other_score = 0.0_f32;
        for (index, row) in shown.iter().enumerate().skip(1) {
            let same_role_family = row.role.as_bytes().first() == family;
            same_family += u8::from(same_role_family);
            if row.lemma != leader.lemma {
                other_score = other_score.max(row.score);
                continue;
            }
            same_lemma += 1;
            if same_role_family
                && marked(row.role)
                && !selected[..len]
                    .iter()
                    .any(|&earlier| shown[earlier].role == row.role)
            {
                selected[len] = index;
                len += 1;
            }
        }
        if len < 2 {
            return Ok((context, 0));
        }

        let mut roles = [0_u8; MAX_ROWS];
        for (slot, &index) in selected[..len].iter().enumerate() {
            let role = shown[index].role;
            roles[slot] = self
                .role_id(role)
                .ok_or_else(|| format!("row {index}: unknown selected role {role:?}"))?;
        }

        let lemma_id = self.word_id(leader.lemma).to_le_bytes();
        let other_relative = relative(other_score, peak).to_le_bytes();
        let id = id.to_le_bytes();
        for (slot, &index) in selected[..len].iter().enumerate() {
            let row = &shown[index];
            let shared = row
                .word
                .chars()
                .zip(row.lemma.chars())
                .take_while(|(a, b)| a == b)
                .count();
            let record = &mut out[slot * ROW_BYTES..(slot + 1) * ROW_BYTES];
            record[..4].copy_from_slice(&id);
            record[4..8].copy_from_slice(&id);
            record[8..11].copy_from_slice(&[index as u8, len as u8, width as u8]);
            record[11..15].copy_from_slice(&self.word_id(row.word).to_le_bytes());
            record[15..19].copy_from_slice(&lemma_id);
            record[19..22].copy_from_slice(&[roles[slot], lengths[index], u8::from(row.common)]);
            record[22..26].copy_from_slice(&row.score.to_le_bytes());
            record[26..30].copy_from_slice(&relative(row.score, peak).to_le_bytes());
            record[30..35].copy_from_slice(&[
                shown.len() as u8,
                lengths[0],
                same_lemma,
                same_family,
                shared as u8,
            ]);
            record[35..39].copy_from_slice(&other_relative);
        }
        Ok((context, len))
    }

    fn word_id(&self, word: &str) -> u32 {
        match self
            .words
            .binary_search_by(|range| self.text[range.clone()].cmp(word))
        {
            Ok(index) => (index + 1) as u32,
            Err(_) => 0,
        }
    }

    fn role_id(&self, role: &str) -> Option<u8> {
        let index = self
            .roles
            .binary_search_by(|tag| tag.0.as_ref().cmp(role))
            .ok()?;
        Some(self.roles[index].1)
    }

    fn context(&self, left: &str) -> [u32; 6] {
        let mut context = [0; 6];
        let words = left
            .rsplit(python_whitespace)
            .filter(|word| !word.is_empty());
        for (index, word) in words.take(3).enumerate() {
            context[index] = self.word_id(word);
            context[index + 3] = suffix(word);
        }
        context
    }
}

fn marked(tag: &str) -> bool {
    let mut fields = tag.split('.');
    let Some(role @ ("A" | "N" | "P" | "R" | "S" | "V")) = fields.next() else {
        return false;
    };
    let mut args = [""; 4];
    let mut len = 0;
    for arg in fields {
        if arg.is_empty() || arg == "X" || len == args.len() {
            return false;
        }
        args[len] = arg;
        len += 1;
    }
    if len == 0 {
        return false;
    }

    let valid = match role {
        "V" => {
            if (len == 1 && args[0] == "Inf") || (len == 3 && args[..3] == ["Past", "Plur", "_"]) {
                return true;
            }
            (len == 2 && args[0] == "Imp")
                || (len == 3 && matches!(args[0], "Pres" | "Fut" | "Past"))
        }
        "S" => len == if args[0] == "Plur" { 1 } else { 2 },
        "P" if len == 4
            && args[0] != "_"
            && args[1] == "Sing"
            && args[2] == "_"
            && matches!(args[3], "1" | "2") =>
        {
            return true
        }
        _ => len >= 2 && len == (if args[1] == "Plur" { 2 } else { 3 }) + (role == "P") as usize,
    };
    valid && !args[..len].contains(&"_")
}

fn relative(score: f32, peak: f32) -> f32 {
    (f64::from(score) / f64::from(peak)) as f32
}

fn python_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{001c}'..='\u{001f}')
}

fn suffix(word: &str) -> u32 {
    let mut value = 0;
    let mut place = 1;
    for c in word.chars().rev().take(3) {
        let code = match c {
            'а'..='я' => u32::from(c) - u32::from('а') + 1,
            'ё' => 33,
            _ => 34,
        };
        value += place * code;
        place *= 35;
    }
    if place == 1 {
        0
    } else {
        place + value
    }
}

fn read<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    let (&bytes, rest) = (*input)
        .split_first_chunk::<N>()
        .ok_or_else(|| "truncated Q73WORD1".to_owned())?;
    *input = rest;
    Ok(bytes)
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> Result<&'a [u8], String> {
    let (bytes, rest) = (*input)
        .split_at_checked(len)
        .ok_or_else(|| "truncated Q73WORD1 entry".to_owned())?;
    *input = rest;
    Ok(bytes)
}
