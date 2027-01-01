use super::Obs;

#[path = "cases/model.rs"]
mod model;

use model::{logdiff, Models, MIX_WIDTH, PAIR_WIDTH};

const CASES: [&str; 6] = ["Nom", "Gen", "Dat", "Acc", "Ins", "Loc"];
const NUMBERS: [&str; 2] = ["Sing", "Plur"];
const FAMILIES: [&str; 6] = ["N", "A", "V", "R", "S", "P"];
const MAX_SHOWN: usize = 12;
const INPUT_WIDTH: usize = 17;
const CONTEXT_WIDTH: usize = 41;
const SUPPORT_WIDTH: usize = 26;
type Probabilities = ([f64; 6], [f64; 12], [f64; 2]);

fn family(tag: &str) -> &str {
    tag.split('.').next().unwrap_or("")
}

#[derive(Clone, Copy)]
struct Noun<'a> {
    case: &'a str,
    tail: &'a str,
    number: &'a str,
    last: &'a str,
}

fn noun(tag: &str) -> Option<Noun<'_>> {
    let (case, tail) = tag.strip_prefix("N.")?.split_once('.')?;
    let mut parts = tail.split('.');
    let number = parts.next()?;
    let last = parts.next().unwrap_or(number);
    if parts.next().is_some() || [case, number, last].contains(&"_") {
        return None;
    }
    Some(Noun {
        case,
        tail,
        number,
        last,
    })
}

fn noun_code(tag: &str) -> Option<usize> {
    let mut parts = tag.strip_prefix("N.")?.split('.');
    let case = parts.next()?;
    let number = parts.next()?;
    Some(2 * CASES.iter().position(|&x| x == case)? + NUMBERS.iter().position(|&x| x == number)?)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Axes([u8; 6]);

impl Axes {
    fn clean(tag: &str) -> Option<Self> {
        let mut parts = tag.split('.');
        let family = parts.next()?;
        let pos = FAMILIES.iter().position(|&x| x == family)? as u8 + 1;
        let mut args = [""; 4];
        let mut n = 0;
        for v in parts {
            if n == args.len() || v.is_empty() || v == "X" {
                return None;
            }
            args[n] = v;
            n += 1;
        }
        let args = &args[..n];
        if args.is_empty() {
            return None;
        }
        let partial = (family == "V" && args == ["Past", "Plur", "_"])
            || (family == "P"
                && n == 4
                && args[0] != "_"
                && args[1..3] == ["Sing", "_"]
                && matches!(args[3], "1" | "2"));
        let marked = match family {
            "V" => {
                args == ["Inf"]
                    || (n == 2 && args[0] == "Imp")
                    || (n == 3 && matches!(args[0], "Pres" | "Fut" | "Past"))
            }
            "S" => n == if args[0] == "Plur" { 1 } else { 2 },
            _ => {
                n >= 2 && n == (if args[1] == "Plur" { 2 } else { 3 }) + usize::from(family == "P")
            }
        };
        if !partial && (!marked || args.contains(&"_")) {
            return None;
        }
        fn category(args: &[&str], kinds: &[&str]) -> u8 {
            kinds
                .iter()
                .position(|x| args.contains(x))
                .map_or(0, |i| i as u8 + 1)
        }
        let case = category(args, &CASES);
        let number = category(args, &NUMBERS);
        if matches!(pos, 1 | 2 | 4 | 6) && (case == 0 || number == 0) {
            return None;
        }
        Some(Self([
            pos,
            case,
            number,
            category(args, &["Masc", "Fem", "Neut"]),
            category(args, &["Past", "Pres", "Fut", "Imp", "Inf"]),
            category(args, &["1", "2", "3"]),
        ]))
    }
}

struct Readings<L, T>(Vec<(L, T)>);

impl<L: AsRef<str>, T: AsRef<str>> Readings<L, T> {
    fn new(mut pairs: Vec<(L, T)>) -> Self {
        pairs.sort_unstable_by(|a, b| {
            (a.0.as_ref(), a.1.as_ref()).cmp(&(b.0.as_ref(), b.1.as_ref()))
        });
        pairs.dedup_by(|a, b| a.0.as_ref() == b.0.as_ref() && a.1.as_ref() == b.1.as_ref());
        Self(pairs)
    }

    fn tags(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(_, t)| t.as_ref())
    }

    fn for_lemma<'a>(&'a self, lemma: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter_map(move |(l, t)| (l.as_ref() == lemma).then_some(t.as_ref()))
    }

    fn has(&self, lemma: &str, tag: &str) -> bool {
        self.for_lemma(lemma).any(|t| t == tag)
    }

    fn legal<'a>(&'a self, lemma: &'a str) -> impl Iterator<Item = &'a str> {
        self.for_lemma(lemma).filter(|tag| noun(tag).is_some())
    }
}

struct Row<'a> {
    shown: &'a [Obs<'a>],
    head: usize,
    left: &'a [&'a str],
    frame: &'a [&'a str],
    prefix_len: usize,
    scale: f64,
    selected: u8,
    b: [u8; 3],
    scores: &'a [[u32; 3]; MAX_SHOWN],
}

impl Row<'_> {
    fn in_b(&self, i: usize) -> bool {
        self.b.contains(&(i as u8))
    }

    fn raw(&self, i: usize) -> f64 {
        f64::from(self.shown[i].raw)
    }

    fn location(&self, i: usize) -> [f64; 3] {
        self.scores[i].map(|r| f64::from(r) / 1e6)
    }
}

/// A necessary condition for either E11 branch, before computing dense B scores.
pub(super) fn could_change(shown: &[Obs<'_>], b: [u8; 3]) -> bool {
    let Some(head) = shown.get(b[0] as usize) else {
        return false;
    };
    (noun(head.tag).is_some() || noun_code(head.tag).is_some())
        && !head.lemma.is_empty()
        && shown
            .iter()
            .any(|alt| alt.lemma == head.lemma && alt.word != head.word)
}

/// Frozen R70 observations and the scores of their unrotated slots.
pub(super) struct Evidence<'a> {
    pub(super) shown: &'a [Obs<'a>],
    pub(super) peak: f32,
    pub(super) selected: u8,
    pub(super) b: [u8; 3],
    pub(super) scores: &'a [[u32; 3]; MAX_SHOWN],
}

pub(super) struct Engine<'a> {
    models: Models<'a>,
}

impl<'a> Engine<'a> {
    pub(super) fn from_bytes(bytes: &'a [u8]) -> Option<Self> {
        Some(Self {
            models: Models::from_bytes(bytes)?,
        })
    }

    /// The winner is an index into unrotated shown, with 255 for an empty B.
    pub(super) fn winner<L: AsRef<str>, T: AsRef<str>>(
        &self,
        evidence: Evidence<'_>,
        left: &[&str],
        frame: &[&str],
        prefix: &str,
        probabilities: &Probabilities,
        morphology: &mut impl FnMut(&str) -> Vec<(L, T)>,
    ) -> u8 {
        let Evidence {
            shown,
            peak,
            selected,
            b,
            scores,
        } = evidence;
        if shown.len() > MAX_SHOWN
            || left.len() > 3
            || frame.is_empty()
            || frame.len() > 3
            || prefix.is_empty()
            || !peak.is_finite()
            || peak < 0.0
            || !could_change(shown, b)
            || shown.iter().any(|v| !v.raw.is_finite() || v.raw < 0.0)
        {
            return b[0];
        }
        let h = b[0] as usize;
        let head = shown[h];
        let row = Row {
            shown,
            head: h,
            left,
            frame,
            prefix_len: prefix.chars().count(),
            scale: f64::from(peak).max(1e-25),
            selected,
            b,
            scores,
        };
        let old = Readings::new(morphology(head.word));
        // E10read vetoes either branch when the head spelling has a non-noun reading.
        if old.tags().any(|tag| family(tag) != "N") {
            return b[0];
        }
        let mut lex: [Option<Readings<L, T>>; MAX_SHOWN] = std::array::from_fn(|i| {
            shown
                .get(i)
                .filter(|s| i != h && s.lemma == head.lemma)
                .map(|s| Readings::new(morphology(s.word)))
        });
        lex[h] = Some(old);

        let old = lex[h].as_ref().unwrap();
        let bare = left.is_empty() && digit_only(frame[0]);
        let risk_pick = case_pick(&self.models, &row, &lex, &probabilities.0);
        if let Some((a, target)) = &risk_pick {
            if let Some(risk) = RiskFacts::new(
                &row,
                *a,
                target,
                old,
                lex[*a].as_ref().unwrap(),
                &probabilities.0,
            ) {
                let [form, word] = self.models.risk(|name| risk.get(name));
                if form > 0.0 && (word > 0.0 || row.in_b(*a)) {
                    return if bare { b[0] } else { *a as u8 };
                }
            }
        }

        let Some(old_axes) = Axes::clean(head.tag) else {
            return b[0];
        };
        let possible_case = risk_pick
            .as_ref()
            .is_some_and(|(a, tag)| shown[*a].tag == tag);
        let old_number = noun_code(head.tag);
        if !possible_case && old_number.is_none() {
            return b[0];
        }
        let axes: [Option<Axes>; MAX_SHOWN] = std::array::from_fn(|i| {
            let item = shown.get(i)?;
            (item.lemma == head.lemma)
                .then(|| Axes::clean(item.tag))
                .flatten()
        });
        let mut family_count = 0;
        let mut candidates = [false; MAX_SHOWN];
        for (i, item) in shown.iter().enumerate() {
            if !axes[i].is_some_and(|v| v.0[0] == old_axes.0[0]) {
                continue;
            }
            family_count += 1;
            candidates[i] = i != h
                && item.word != head.word
                && item.tag != head.tag
                && lex[i].as_ref().unwrap().has(head.lemma, item.tag)
                && !old.has(head.lemma, item.tag);
        }
        let candidate_count = candidates.iter().filter(|&&v| v).count();
        if candidate_count == 0 {
            return b[0];
        }

        let mut environment = None;
        let mut same_case = Best::default();
        let mut number = Best::default();
        for (a, item) in shown.iter().enumerate().filter(|(i, _)| candidates[*i]) {
            let case = possible_case && same_case_pair(head.tag, item.tag);
            let number_codes = old_number
                .zip(noun_code(item.tag))
                .filter(|(u, v)| u % 2 != v % 2);
            if !case && number_codes.is_none() {
                continue;
            }
            let facts = environment.get_or_insert_with(|| Context::new(left, frame, morphology));
            let x = pair_features(
                &row,
                a,
                [&lex[h], &lex[a]],
                [old_axes, axes[a].unwrap()],
                [family_count, candidate_count],
                facts,
                probabilities,
            );
            if case {
                same_case.consider(a, self.models.same_case(&x), true);
            }
            if let Some((u, v)) = number_codes {
                let context = number_context(probabilities, u, v);
                let mut mix = [0.0; MIX_WIDTH];
                mix[..PAIR_WIDTH].copy_from_slice(&x);
                mix[PAIR_WIDTH..PAIR_WIDTH + 12].copy_from_slice(&context);
                mix[PAIR_WIDTH + 12..].copy_from_slice(&self.models.lemma(head.lemma, u, v));
                number.consider(
                    a,
                    self.models.number(&mix),
                    context[7] > 0.0 && context[8] > 0.0,
                );
            }
        }

        // E4risk takes precedence even when E11bare removes its bare-digit move.
        if let (Some((a, target)), Some(winner)) = (risk_pick, same_case.winner()) {
            if a == winner && shown[a].tag == target {
                return if bare { b[0] } else { a as u8 };
            }
        }
        number.winner().map_or(b[0], |a| a as u8)
    }
}

fn digit_only(value: &str) -> bool {
    value
        .strip_prefix('D')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn same_case_pair(old: &str, new: &str) -> bool {
    let old = old.strip_prefix("N.").and_then(|v| v.split_once('.'));
    let new = new.strip_prefix("N.").and_then(|v| v.split_once('.'));
    matches!((old, new), (Some((a, x)), Some((b, y))) if a != b && x == y)
}

fn case_pick<L: AsRef<str>, T: AsRef<str>>(
    model: &Models<'_>,
    row: &Row<'_>,
    lex: &[Option<Readings<L, T>>; MAX_SHOWN],
    probability: &[f64; 6],
) -> Option<(usize, String)> {
    let h = row.head;
    let head = row.shown[h];
    let base = noun(head.tag)?;
    let case = argmax(probability);
    let next = probability[case];
    if base.case == CASES[case] || probability.iter().filter(|&&p| p == next).count() != 1 {
        return None;
    }
    let old = lex[h].as_ref()?;
    let mut legal = old.legal(head.lemma).peekable();
    legal.peek()?;
    let target = format!("N.{}.{}", CASES[case], base.tail);
    if !model.knows_role(&target) || legal.any(|tag| tag == target) {
        return None;
    }
    let mut valid = row.shown.iter().enumerate().filter_map(|(i, obs)| {
        (obs.lemma == head.lemma
            && obs.word != head.word
            && lex[i]
                .as_ref()
                .is_some_and(|entry| entry.legal(head.lemma).any(|tag| tag == target)))
        .then_some(i)
    });
    let candidate = valid.next()?;
    valid.next().is_none().then_some((candidate, target))
}

fn argmax(p: &[f64]) -> usize {
    let mut i = 0;
    for j in 1..p.len() {
        if p[j] > p[i] {
            i = j;
        }
    }
    i
}

#[derive(Default)]
struct Best {
    current: Option<(usize, f64, bool)>,
    tied: bool,
}

impl Best {
    fn consider(&mut self, a: usize, (morph, spell): (f64, f64), supported: bool) {
        if !(morph > 0.0 && spell >= 0.0) {
            return;
        }
        match self.current {
            Some((_, top, _)) if morph < top => {}
            Some((_, top, _)) if morph == top => self.tied = true,
            _ => {
                self.current = Some((a, morph, supported));
                self.tied = false;
            }
        }
    }

    fn winner(&self) -> Option<usize> {
        match self.current {
            Some((a, _, true)) if !self.tied => Some(a),
            _ => None,
        }
    }
}

fn digit_gap(gap: &str) -> bool {
    gap.contains('D') || gap.contains("num")
}

struct Context {
    ctr: [f64; CONTEXT_WIDTH],
    reads: [Vec<Axes>; 3],
}

impl Context {
    fn new<L: AsRef<str>, T: AsRef<str>>(
        left: &[&str],
        frame: &[&str],
        morphology: &mut impl FnMut(&str) -> Vec<(L, T)>,
    ) -> Self {
        let mut ctr = [0.0; CONTEXT_WIDTH];
        ctr[..2].copy_from_slice(&[
            left.len() as f64,
            frame.iter().filter(|&&g| g != "-").count() as f64,
        ]);
        let reads = std::array::from_fn(|j| {
            let gap = frame.get(j).copied().unwrap_or("-");
            let analyses = left
                .iter()
                .rev()
                .nth(j)
                .map_or_else(Vec::new, |w| morphology(w));
            let tags = analyses.iter().map(|(_, t)| t.as_ref());
            let mut heads: Vec<_> = tags.clone().map(family).collect();
            heads.sort_unstable();
            heads.dedup();
            let mut clean: Vec<_> = tags.filter_map(Axes::clean).collect();
            clean.sort_unstable();
            clean.dedup();
            let start = 2 + j * 13;
            ctr[start..start + 5].copy_from_slice(&[
                f64::from(gap != "-"),
                f64::from(digit_gap(gap)),
                f64::from(gap.contains("comma")),
                heads.len() as f64,
                clean.len() as f64,
            ]);
            for (i, pos) in ["B", "N", "P", "V", "A", "R", "C", "M"].iter().enumerate() {
                ctr[start + 5 + i] = f64::from(heads.contains(pos));
            }
            clean
        });
        Self { ctr, reads }
    }

    fn support(&self, axes: Axes, probability: &Probabilities) -> [f64; SUPPORT_WIDTH] {
        let [a, k, n, g, _, p] = axes.0;
        let mut out = [0.0; SUPPORT_WIDTH];
        for (j, reads) in self.reads.iter().enumerate() {
            let mut counts = [0; 7];
            for &Axes([oa, ok, on, og, _, op]) in reads {
                let case = k != 0 && ok == k;
                let number = n != 0 && n == on;
                let gender = g != 0 && g == og;
                let person = p != 0 && p == op;
                let ag = number && (g == 0 || og == 0 || g == og);
                let pair = ag
                    && case
                    && ((a == 1 && matches!(oa, 2 | 4 | 6)) || (oa == 1 && matches!(a, 2 | 4 | 6)));
                let subject = ag
                    && ((a == 3
                        && matches!(oa, 1 | 6)
                        && ok == 1
                        && (p == 0 || op == 0 || p == op))
                        || (oa == 3 && matches!(a, 1 | 6) && k == 1));
                let conflict = n != 0 && on != 0 && (!ag || (k != 0 && ok != 0 && !case));
                for (value, yes) in counts
                    .iter_mut()
                    .zip([case, number, gender, person, pair, subject, conflict])
                {
                    *value += u32::from(yes);
                }
            }
            for (i, count) in counts.into_iter().enumerate() {
                out[7 * j + i] = f64::from(count) / reads.len().max(1) as f64;
            }
        }
        // two.context_scores uses the categorical axes from feats, including their priority.
        if a == 1 && k != 0 && n != 0 {
            let case = usize::from(k - 1);
            let number = usize::from(n - 1);
            let joint = 2 * case + number;
            let (pc, pj, _) = probability;
            out[21..].copy_from_slice(&[
                pc[case],
                pj[joint],
                pj[number..].iter().step_by(2).sum(),
                f64::from(argmax(pc) == case),
                f64::from(argmax(pj) == joint),
            ]);
        }
        out
    }
}

fn pair_fields<L: AsRef<str>, T: AsRef<str>>(
    row: &Row<'_>,
    i: usize,
    lex: &Readings<L, T>,
    axes: Axes,
) -> [f64; INPUT_WIDTH] {
    let item = row.shown[i];
    let mut clean: Vec<_> = lex.tags().filter(|t| Axes::clean(t).is_some()).collect();
    clean.sort_unstable();
    clean.dedup();
    let mut x = [0.0; INPUT_WIDTH];
    x[0] = i as f64;
    x[1] = f64::from(row.in_b(i));
    for (out, axis) in x[2..8].iter_mut().zip(axes.0) {
        *out = f64::from(axis);
    }
    x[8..14].copy_from_slice(&[
        row.shown.iter().filter(|r| r.tag == item.tag).count() as f64,
        lex.for_lemma(item.lemma).count() as f64,
        f64::from(lex.has(item.lemma, item.tag)),
        clean.len() as f64,
        item.word.chars().count() as f64 - row.prefix_len as f64,
        row.raw(i) / row.scale,
    ]);
    x[14..].copy_from_slice(&row.location(i));
    x
}

fn pair_features<L: AsRef<str>, T: AsRef<str>>(
    row: &Row<'_>,
    a: usize,
    lex: [&Option<Readings<L, T>>; 2],
    axes: [Axes; 2],
    counts: [usize; 2],
    context: &Context,
    probabilities: &Probabilities,
) -> [f32; PAIR_WIDTH] {
    let h = row.head;
    let head = row.shown[h];
    let [old_lex, new_lex] = lex.map(|entry| entry.as_ref().unwrap());
    let distinct = row
        .shown
        .iter()
        .enumerate()
        .filter(|(i, o)| !row.shown[..*i].iter().any(|p| p.tag == o.tag))
        .count();
    let old = pair_fields(row, h, old_lex, axes[0]);
    let new = pair_fields(row, a, new_lex, axes[1]);
    let old_support = context.support(axes[0], probabilities);
    let new_support = context.support(axes[1], probabilities);
    let mut features = [0.0; PAIR_WIDTH];
    let mut n = 0;
    let mut push = |v: f64| {
        features[n] = v as f32;
        n += 1;
    };
    for v in [
        row.shown.len(),
        counts[0],
        counts[1],
        distinct,
        row.prefix_len,
        usize::from(row.selected != 0),
    ] {
        push(v as f64);
    }
    old.into_iter().chain(new).for_each(&mut push);
    for j in INPUT_WIDTH - 5..INPUT_WIDTH {
        push(new[j] - old[j]);
    }
    push((row.raw(a).max(1e-20).ln() - row.raw(h).max(1e-20).ln()).clamp(-20.0, 20.0));
    push(f64::from(new_lex.has(head.lemma, head.tag)));
    push(f64::from(old_lex.has(head.lemma, head.tag)));
    context
        .ctr
        .into_iter()
        .chain(old_support)
        .chain(new_support)
        .for_each(&mut push);
    for j in 0..SUPPORT_WIDTH {
        push(new_support[j] - old_support[j]);
    }
    debug_assert_eq!(n, PAIR_WIDTH);
    features
}

fn number_context(probabilities: &Probabilities, old: usize, new: usize) -> [f32; 12] {
    let (pc, pj, pn) = probabilities;
    let a = [pc[old / 2], pj[old], pn[old % 2]];
    let b = [pc[new / 2], pj[new], pn[new % 2]];
    let d: [f64; 3] = std::array::from_fn(|i| logdiff(b[i], a[i]));
    [
        a[0] as f32,
        a[1] as f32,
        a[2] as f32,
        b[0] as f32,
        b[1] as f32,
        b[2] as f32,
        d[0] as f32,
        d[1] as f32,
        d[2] as f32,
        (d[1] - d[2] - d[0]) as f32,
        f32::from(old % 2 != new % 2),
        f32::from(old / 2 != new / 2),
    ]
}

fn safe_log(value: f64) -> f64 {
    value.max(1e-8).ln()
}

fn relative(before: f64, after: f64) -> f64 {
    (safe_log(after) - safe_log(before)).clamp(-12.0, 12.0)
}

fn log_odds(p: f64) -> f64 {
    relative(1.0 - p, p)
}

struct Side<'a> {
    case: &'a str,
    analyses: usize,
    compatible: usize,
    inlex: bool,
    agrees: bool,
    p: f64,
    support: f64,
    rank: usize,
    raw: f64,
    loc: [f64; 3],
}

impl Side<'_> {
    fn get(&self, name: &str) -> f64 {
        match name {
            "analyses" => self.analyses as f64,
            "compatible" => self.compatible as f64,
            "inlex" => f64::from(self.inlex),
            "agrees" => f64::from(self.agrees),
            "p" => self.p,
            "support" => self.support,
            "rank" => self.rank as f64,
            "raw" => self.raw,
            "s0" => self.loc[0],
            "s1" => self.loc[1],
            "s2" => self.loc[2],
            _ => 0.0,
        }
    }
}

struct RiskFacts<'a, 'r> {
    row: &'r Row<'a>,
    target: &'r str,
    noun: Noun<'a>,
    old: Side<'a>,
    new: Side<'r>,
    same_spelling: bool,
    entropy: f64,
    next: f64,
}

impl<'a, 'r> RiskFacts<'a, 'r> {
    fn new<L: AsRef<str>, T: AsRef<str>>(
        row: &'r Row<'a>,
        a: usize,
        target: &'r str,
        old_lex: &Readings<L, T>,
        new_lex: &Readings<L, T>,
        probability: &[f64; 6],
    ) -> Option<Self> {
        let h = row.head;
        let head = row.shown[h];
        let old_noun = noun(head.tag)?;
        let new_noun = noun(target)?;
        let old = Self::side(row, h, old_noun, head.tag, old_lex, probability)?;
        let new = Self::side(row, a, new_noun, target, new_lex, probability)?;
        let mut sorted = *probability;
        sorted.sort_unstable_by(f64::total_cmp);
        Some(Self {
            row,
            target,
            noun: old_noun,
            old,
            new,
            same_spelling: new_lex.legal(head.lemma).any(|t| t == head.tag),
            entropy: -probability.iter().map(|&z| z * safe_log(z)).sum::<f64>(),
            next: sorted[4],
        })
    }

    fn side<'s, L: AsRef<str>, T: AsRef<str>>(
        row: &Row<'_>,
        i: usize,
        base: Noun<'s>,
        target: &str,
        lex: &Readings<L, T>,
        probability: &[f64; 6],
    ) -> Option<Side<'s>> {
        let obs = row.shown[i];
        let legal = lex.legal(obs.lemma);
        let p = probability[CASES.iter().position(|&k| k == base.case)?];
        let mut cases: Vec<_> = lex
            .legal(obs.lemma)
            .filter_map(noun)
            .filter_map(|value| (value.tail == base.tail).then_some(value.case))
            .collect();
        cases.sort_unstable();
        cases.dedup();
        let support = cases
            .iter()
            .filter_map(|cs| CASES.iter().position(|c| c == cs))
            .map(|j| probability[j])
            .sum();
        Some(Side {
            case: base.case,
            analyses: legal.count(),
            compatible: cases.len(),
            inlex: lex.legal(obs.lemma).any(|t| t == obs.tag),
            agrees: obs.tag == target,
            p,
            support,
            rank: i,
            raw: row.raw(i) / row.scale,
            loc: row.location(i),
        })
    }

    fn get(&self, name: &str) -> f64 {
        let row = self.row;
        let old = &self.old;
        let new = &self.new;
        let head = row.shown[old.rank];
        if let Some((key, value)) = name.split_once('=') {
            let yes = match key {
                "move" => value.split_once('>') == Some((old.case, new.case)),
                "number" => self.noun.number == value,
                "gender" => self.noun.last == value,
                "frame" => {
                    value
                        == match row.frame[0] {
                            "-" => "empty",
                            g if digit_gap(g) => "digit",
                            g if g.contains("comma") => "comma",
                            _ => "other",
                        }
                }
                "old" => old.case == value,
                "new" => new.case == value,
                _ => false,
            };
            return f64::from(yes);
        }
        if let Some(field) = name.strip_prefix("old_") {
            return old.get(field);
        }
        if let Some(field) = name.strip_prefix("new_") {
            return new.get(field);
        }
        let rel = || relative(row.raw(old.rank), row.raw(new.rank));
        let p_gap = || new.p - old.p;
        let rating = |i| log_odds(new.loc[i]) - log_odds(old.loc[i]);
        let sign = |x: f64| {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        };
        match name {
            "agreement" => rel() * p_gap(),
            "alt_shown" => f64::from(row.in_b(new.rank)),
            "bothpos" => f64::from(old.inlex && new.agrees),
            "boundary" => row.frame.iter().filter(|&&gap| gap != "-").count() as f64,
            "clog" => relative(old.p, new.p),
            "entropy" => self.entropy,
            "family" => row.shown.iter().filter(|s| s.lemma == head.lemma).count() as f64,
            "lead_move" => f64::from(row.head != 0),
            "llr_top" => log_odds(new.p),
            "p_gap" => p_gap(),
            "p_next" => new.p - self.next,
            "prefer0" => sign(rating(0)),
            "prefer1" => sign(rating(1)),
            "prefer2" => sign(rating(2)),
            "prefix" => row.prefix_len.min(8) as f64,
            "prev_case_in_new" => f64::from(self.same_spelling),
            "raw_move" => f64::from(row.selected != 0),
            "relative" => rel(),
            "roles_new" => row.shown.iter().filter(|s| s.tag == self.target).count() as f64,
            "roles_old" => row.shown.iter().filter(|s| s.tag == head.tag).count() as f64,
            "s0" => rating(0),
            "s1" => rating(1),
            "s2" => rating(2),
            "size" => row.shown.len() as f64,
            "words" => row.left.len() as f64,
            _ => 0.0,
        }
    }
}
