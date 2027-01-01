use super::disallowed_text;
use tinyasr::{Event, Word};

const MAX_DRAFT_CHARS: usize = 256;
const DRAFT_CONTEXT_CHARS: usize = MAX_DRAFT_CHARS / 2;

#[derive(Default)]
pub(super) struct Progress {
    previous: Vec<Word>,
    covered: usize,
    agreed: usize,
    last_written: Option<Word>,
    deferred_commit: Option<DeferredCommit>,
    has_text: bool,
    last_draft: String,
}

struct DeferredCommit {
    next: Word,
    punctuation: String,
}

impl DeferredCommit {
    fn anchor_in(&self, words: &[Word], covered: usize) -> Option<usize> {
        words
            .iter()
            .take(covered + 1)
            .position(|word| same_stem(&self.next, word) && overlaps(&self.next, word))
    }
}

impl Progress {
    pub(super) fn observe(
        &mut self,
        events: Vec<Event>,
        partial: bool,
        text: &mut String,
    ) -> Option<String> {
        let mut hypothesis = None;
        let mut committed = false;
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.commit(&words, text);
                    committed = true;
                    hypothesis = None;
                }
                Event::Partial { open, tail } if partial => hypothesis = Some((open, tail)),
                _ => (),
            }
        }
        let draft = match hypothesis {
            Some((mut open, mut tail)) => {
                // TinyASR uses an ASCII ellipsis as a temporary pause marker. Leave
                // the trailing ellipsis to the final punctuation of a native Commit.
                if let Some(last) = tail.last_mut().or_else(|| open.last_mut()) {
                    if let Some(base) = last.text.strip_suffix("...") {
                        last.text.truncate(base.len());
                    }
                }
                self.confirm(open, &tail, text)
            }
            None if partial && committed => String::new(),
            None => return None,
        };
        self.update_draft(draft, !text.is_empty())
    }

    pub(super) fn next_phrase(&mut self) -> Option<String> {
        // The next native session starts at time zero. Its text still continues the dictation.
        self.reset_observation();
        self.last_written = None;
        self.deferred_commit = None;
        self.update_draft(String::new(), false)
    }

    fn reset_observation(&mut self) {
        self.previous.clear();
        self.covered = 0;
        self.agreed = 0;
    }

    fn confirm(&mut self, words: Vec<Word>, tail: &[Word], text: &mut String) -> String {
        if let Some(deferred) = &self.deferred_commit {
            // The older timing estimate may cover the first unwritten word. Show it
            // when recognized, but leave the boundary and insertion to native Commit.
            let covered = self.covered_by_time(&words).0;
            let from = deferred.anchor_in(&words, covered).unwrap_or(covered);
            return self.preview(&words[from..], tail);
        }
        // A tail-only update is useful for display. Confirmation needs three
        // full-context observations with growing context, and leaves the newest word pending.
        if words.len() == self.previous.len()
            && words
                .iter()
                .zip(&self.previous)
                .all(|(a, b)| same_surface(a, b))
        {
            return self.preview(&words[self.covered..], tail);
        }
        let from = match self.matching_prefix(&words) {
            Some(from) if from < self.covered => return self.preview(&[], tail),
            Some(from) => from,
            None => self.covered_by_time(&words).0,
        };
        let shared = words[from..]
            .iter()
            .take(words.len().saturating_sub(from + 1))
            .zip(&self.previous[self.covered..])
            .take_while(|(a, b)| same_surface(a, b) && overlaps(a, b))
            .count();
        let context = words.len() - from;
        let previous_context = self.previous.len() - self.covered;
        let advanced = context > previous_context;
        let confirmed = if advanced { shared.min(self.agreed) } else { 0 };
        let written = writable_prefix(&words[from..], confirmed, self.has_text);
        self.agreed = if advanced {
            shared - written
        } else if context == previous_context {
            shared.min(self.agreed)
        } else {
            // A shorter hypothesis interrupts the run of growing observations.
            0
        };
        self.append_partial_prefix(&words, from, written, text);
        let draft = self.preview(&words[self.covered..], tail);
        self.previous = words;
        draft
    }

    fn append_partial_prefix(
        &mut self,
        words: &[Word],
        from: usize,
        written: usize,
        text: &mut String,
    ) {
        self.covered = from + written;
        let newly_written = &words[from..self.covered];
        self.append(newly_written, text);
        if let Some(last) = newly_written.last() {
            self.last_written = Some(last.clone());
        }
    }

    #[cfg(test)]
    pub(super) fn insert_prefix_for_alignment(
        &mut self,
        words: Vec<Word>,
        written: usize,
    ) -> String {
        // Simulate an already delivered prefix to test native Commit reconciliation independently.
        let mut text = String::new();
        self.append_partial_prefix(&words, 0, written, &mut text);
        self.previous = words;
        text
    }

    fn preview(&self, words: &[Word], tail: &[Word]) -> String {
        let from = self
            .last_written
            .as_ref()
            .map_or(0, |last| tail.partition_point(|word| word.start < last.end));
        let from = self
            .deferred_commit
            .as_ref()
            .and_then(|deferred| deferred.anchor_in(tail, from))
            .unwrap_or(from);
        let mut draft = String::new();
        let mut room = MAX_DRAFT_CHARS;
        for word in words
            .iter()
            .chain(&tail[from..])
            .filter(|word| !word.text.is_empty())
        {
            let space = !word.join && (self.has_text || !draft.is_empty());
            for ch in space.then_some(' ').into_iter().chain(word.text.chars()) {
                if room == 0 {
                    return draft;
                }
                if !disallowed_text(ch) {
                    draft.push(ch);
                    room -= 1;
                }
            }
        }
        draft
    }

    fn update_draft(&mut self, draft: String, after_phrase: bool) -> Option<String> {
        if draft == self.last_draft && (!after_phrase || draft.is_empty()) {
            return None;
        }
        self.last_draft.clone_from(&draft);
        Some(draft)
    }

    fn commit(&mut self, words: &[Word], text: &mut String) {
        let prefix = self.matching_prefix(words);
        let (mut from, finalized_last) = match prefix {
            Some(from) => (
                from,
                from == self.covered
                    && self
                        .last_written
                        .as_ref()
                        .is_some_and(|last| same_slot(last, &words[from - 1])),
            ),
            None => self.covered_by_time(words),
        };
        if finalized_last {
            // Future commits start at TinyASR's final boundary. Drop the earlier estimate
            // even if the final word ends sooner than the one from the open hypothesis.
            let last = self.last_written.take().expect("matched written word");
            text.push_str(added_punctuation(&last, &words[from - 1]));
            self.deferred_commit = None;
        } else if let Some(deferred) = &self.deferred_commit {
            // After a large timing revision, recognize the first unwritten word in an
            // actual Commit by both its spelling and its own span before moving the cut.
            if let Some(index) = deferred.anchor_in(words, from) {
                from = index;
                text.push_str(&deferred.punctuation);
            }
        } else if self.covered > 0 && from == self.covered && from == words.len() {
            if let (Some(next), Some(last)) = (self.previous.get(from), &self.last_written) {
                let final_word = &words[from - 1];
                if final_word.end < next.end && !same_stem(last, next) {
                    self.deferred_commit = Some(DeferredCommit {
                        next: next.clone(),
                        punctuation: added_punctuation(last, final_word).into(),
                    });
                }
            }
        }
        self.append(&words[from..], text);
        if from < words.len() {
            self.last_written = None;
            self.deferred_commit = None;
        }
        if let Some(from) = prefix.filter(|&from| from < self.covered) {
            // A native commit may end before our last insertion. Keep the written part of
            // the next region so it can still be recognized if the timestamps move.
            self.previous.truncate(self.covered);
            self.previous.drain(..from);
            self.covered -= from;
            self.agreed = 0;
        } else {
            self.reset_observation();
        }
    }

    fn matching_prefix(&self, words: &[Word]) -> Option<usize> {
        // Until Commit the native open region has the same start. Match its prefix
        // in order even when word times move or a word in the same slot is revised.
        let shared = self.covered.min(words.len());
        (shared > 0
            && self.previous[..shared]
                .iter()
                .zip(words)
                .all(|(a, b)| same_slot(a, b)))
        .then_some(shared)
    }

    fn covered_by_time(&self, words: &[Word]) -> (usize, bool) {
        let Some(last) = &self.last_written else {
            return (0, false);
        };
        let covered = words.partition_point(|word| word.start < last.end);
        // Re-decoding can move the word boundary or change earlier word counts.
        // Prefer the nearest overlapping copy of the last inserted word. Without
        // that anchor, consume the whole span already covered in the field.
        words[..covered]
            .iter()
            .enumerate()
            .filter(|(_, word)| overlaps(last, word) && same_stem(last, word))
            .min_by(|(_, a), (_, b)| {
                (a.start - last.start)
                    .abs()
                    .total_cmp(&(b.start - last.start).abs())
            })
            .map_or((covered, false), |(index, _)| (index + 1, true))
    }

    fn append(&mut self, words: &[Word], text: &mut String) {
        for word in words {
            if self.has_text && !word.join {
                text.push(' ');
            }
            text.push_str(&word.text);
            self.has_text = true;
        }
    }
}

fn writable_prefix(words: &[Word], confirmed: usize, has_text: bool) -> usize {
    // Keep an open phrase editable until its punctuation and at least one following
    // word appear. The following word can still be provisional.
    let following = words
        .iter()
        .rposition(|word| word.text.chars().any(char::is_alphanumeric));
    let boundary = words[..confirmed.min(following.unwrap_or(0))]
        .iter()
        .rposition(|word| phrase_boundary(&word.text))
        .map_or(0, |index| index + 1);
    let pending = &words[boundary..];
    let separated = has_text || boundary > 0;
    let chars: usize = pending
        .iter()
        .filter(|word| !word.text.is_empty())
        .enumerate()
        .map(|(index, word)| draft_word_chars(word, separated || index > 0))
        .sum();
    if chars <= MAX_DRAFT_CHARS {
        return boundary;
    }

    // A long phrase can outgrow the preview even without punctuation. Make room
    // only with confirmed whole words and keep full-context audio's last words editable.
    let extra: usize = pending[..confirmed - boundary]
        .iter()
        .scan(0, |used, word| {
            *used += draft_word_chars(word, separated || *used > 0);
            Some(*used)
        })
        .take_while(|&used| used <= chars - DRAFT_CONTEXT_CHARS)
        .count();
    boundary + extra
}

fn phrase_boundary(text: &str) -> bool {
    text.trim_end_matches(['"', '\'', '»', '”', '’', ')', ']', '}'])
        .ends_with(['.', ',', ';', ':', '!', '?', '…'])
}

fn draft_word_chars(word: &Word, separated: bool) -> usize {
    word.text.chars().filter(|&ch| !disallowed_text(ch)).count()
        + usize::from(separated && !word.join && !word.text.is_empty())
}

fn same_surface(a: &Word, b: &Word) -> bool {
    a.text == b.text && a.join == b.join
}

fn same_slot(a: &Word, b: &Word) -> bool {
    let shared = a.end.min(b.end) - a.start.max(b.start);
    let longest = (a.end - a.start).max(b.end - b.start);
    // A changed spelling at the same ordinal still describes the same spoken slot
    // when the intersection covers a majority of both estimates.
    same_surface(a, b) || same_stem(a, b) || shared > longest / 2.0
}

fn same_stem(a: &Word, b: &Word) -> bool {
    let (a, _) = split_punctuation(&a.text);
    let (b, _) = split_punctuation(&b.text);
    !a.is_empty()
        && a.chars()
            .flat_map(char::to_lowercase)
            .eq(b.chars().flat_map(char::to_lowercase))
}

fn overlaps(a: &Word, b: &Word) -> bool {
    a.start < b.end && b.start < a.end
}

fn split_punctuation(text: &str) -> (&str, &str) {
    let stem = text.trim_end_matches(trailing_punctuation);
    (stem, &text[stem.len()..])
}

fn added_punctuation<'a>(written: &Word, final_word: &'a Word) -> &'a str {
    let (_, written_punctuation) = split_punctuation(&written.text);
    let (_, final_punctuation) = split_punctuation(&final_word.text);
    final_punctuation
        .strip_prefix(written_punctuation)
        .unwrap_or_default()
}

fn trailing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '.' | ',' | ':' | ';' | '?' | '!' | '…' | '"' | '\'' | '»' | '”' | '’' | ')' | ']' | '}'
    )
}
