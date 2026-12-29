//! V10 indexes distinct Russian spellings. Complete-word restoration stays
//! with V9. A terminal and a proper extension are different observations.
mod automaton;
use automaton::Automaton;
/// The only supported alphabet for this index is lowercase Russian.
/// A different normalisation policy requires another package version.
pub(crate) const MAX_LETTERS: usize = 32;
const ALPHABET: usize = 33;

#[inline]
fn encode(c: char) -> Option<u8> {
    match c {
        'а'..='я' => Some((c as u32 - 'а' as u32) as u8),
        'ё' => Some(32),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Support {
    pub terminal: bool,
    /// Number of *distinct* strictly longer spellings, not reading count.
    pub extensions: u32,
}
/// A snapshot of the accepted word *set*. State numbers are local to the
/// snapshot and can never be used as V9 terminal IDs or as frequencies.
pub struct PrefixCrystal(Automaton);

impl PrefixCrystal {
    /// Build offline. The caller binds the alphabet and every input inventory
    /// into a single source digest. No training data is needed at query time.
    #[cfg(any(test, feature = "lexical-compiler"))]
    pub fn compile<I, S>(words: I, source: [u8; 32]) -> Result<Vec<u8>, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut keys = Vec::new();
        for (i, s) in words.into_iter().enumerate() {
            let word = s.as_ref();
            if word.is_empty() || word.len() > MAX_LETTERS * 2 {
                return Err(format!("invalid input length at row {i}"));
            }
            let key = word
                .chars()
                .map(encode)
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| format!("invalid alphabet at row {i}"))?;
            keys.push(key);
        }
        Automaton::build(&mut keys, source)
    }

    pub fn open(bytes: &[u8], source: [u8; 32]) -> Result<Self, String> {
        let graph = Automaton::open(bytes, source)?;
        Ok(Self(graph))
    }

    #[cfg(any(test, feature = "lexical-compiler"))]
    pub fn word_count(&self) -> u32 {
        self.0.count(self.0.root())
    }
    fn support_at(&self, node: u32) -> Support {
        let terminal = self.0.terminal(node);
        Support {
            terminal,
            extensions: self.0.count(node) - u32::from(terminal),
        }
    }
    /// A valid but unseen spelling gets empty support. Invalid or unbounded
    /// input is outside this alphabet, never a partially matched prefix.
    pub fn lookup(&self, typed: &str) -> Option<Support> {
        if typed.is_empty() || typed.len() > MAX_LETTERS * 2 {
            return None;
        }
        let mut at = Some(self.0.root());
        for c in typed.chars() {
            let ch = encode(c)?;
            at = at.and_then(|n| self.0.step(n, ch));
        }
        Some(at.map(|n| self.support_at(n)).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
