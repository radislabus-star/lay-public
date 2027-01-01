use super::Obs;
use case::Case;
use forest::Forest;
use observation::{Lexicon, Row};
use profile::Tables;

// The exporter verifies the exact frozen instruction stream. Only its active
// source nodes are requested here.
#[path = "selection/a01.rs"]
mod a01;
#[path = "selection/a07.rs"]
mod a07;
#[path = "selection/a08.rs"]
mod a08;
#[path = "selection/a19.rs"]
mod a19;
#[path = "selection/a20.rs"]
mod a20;
#[path = "selection/a22.rs"]
mod a22;
#[path = "selection/b05.rs"]
mod b05;
#[path = "selection/b07.rs"]
mod b07;
#[path = "selection/b08.rs"]
mod b08;
#[path = "selection/b09.rs"]
mod b09;
#[path = "selection/b10.rs"]
mod b10;
#[path = "selection/b14.rs"]
mod b14;
#[path = "selection/b20.rs"]
mod b20;
#[path = "selection/b21.rs"]
mod b21;
#[path = "selection/b22.rs"]
mod b22;
#[path = "selection/b23.rs"]
mod b23;
#[path = "selection/c05.rs"]
mod c05;
#[path = "selection/c07.rs"]
mod c07;
#[path = "selection/c09.rs"]
mod c09;
#[path = "selection/c18.rs"]
mod c18;
#[path = "selection/c20.rs"]
mod c20;
#[path = "selection/case.rs"]
mod case;
#[path = "selection/delta.rs"]
mod delta;
#[path = "selection/direction74.rs"]
mod direction74;
#[path = "selection/dispatch.rs"]
mod dispatch;
#[path = "selection/forest.rs"]
mod forest;
#[path = "selection/gate.rs"]
mod gate;
#[path = "selection/joint.rs"]
mod joint;
#[path = "selection/late.rs"]
mod late;
#[path = "selection/machine.rs"]
mod machine;
#[path = "selection/manual.rs"]
mod manual;
#[path = "selection/node_d.rs"]
mod node_d;
#[path = "selection/observation.rs"]
mod observation;
#[path = "selection/compact_profile.rs"]
mod profile;
const PLAN: [[u8; 2]; 21] = [
    [1, 0],
    [14, 4],
    [15, 0],
    [19, 3],
    [20, 3],
    [21, 0],
    [22, 0],
    [23, 0],
    [26, 0],
    [27, 0],
    [29, 0],
    [41, 4],
    [54, 3],
    [55, 2],
    [58, 2],
    [59, 2],
    [60, 0],
    [62, 0],
    [64, 1],
    [65, 4],
    [68, 1],
];

const N: usize = 12;
const WIDTH: usize = 86;
const ROLES: usize = 193;
const LIMIT: i32 = 1_000_000_000;
const CENTRE_BYTES: usize = 112_388;
const IMAGE_MAGIC: &[u8; 8] = b"LAYR7001";

pub(super) struct Engine {
    lexicon: Lexicon,
    tables: Tables,
    joint: joint::Table,
    proposal: Forest,
    witness: Forest,
    prior: [i32; ROLES],
}

impl Engine {
    /// Decode from immutable model bytes during background initialization.
    /// Returns the checked size of the alternate contextual projection.
    pub(super) fn open(mut input: &[u8]) -> Result<(Self, &[u8]), String> {
        input = input.strip_prefix(IMAGE_MAGIC).ok_or("r70 image header")?;
        let centres = frame(&mut input)?;
        if centres.len() != CENTRE_BYTES {
            return Err("r70 centre projection dimensions".into());
        }
        let lexicon = Lexicon::from_bytes(&delta::expand_words(frame(&mut input)?)?)?;
        let tables = Tables::from_bytes(&delta::expand_stats(frame(&mut input)?)?)?;
        let joint = joint::Table::from_bytes(frame(&mut input)?)?;
        let proposal = forest(frame(&mut input)?)?;
        let neutral = frame(&mut input)?;
        if neutral.len() != 4 * ROLES {
            return Err("r70 neutral prior dimensions".into());
        }
        let mut prior = [0; ROLES];
        for (out, src) in prior.iter_mut().zip(neutral.chunks_exact(4)) {
            *out = i32::from_le_bytes(src.try_into().unwrap());
            if !(-LIMIT..=LIMIT).contains(out) {
                return Err("r70 neutral prior outside measured bounds".into());
            }
        }
        let witness = forest(frame(&mut input)?)?;
        if !input.is_empty() {
            return Err("r70 image trailing data".into());
        }
        Ok((
            Self {
                lexicon,
                tables,
                joint,
                proposal,
                witness,
                prior,
            },
            centres,
        ))
    }

    /// The selected index is in General order before any permutation.
    /// Errors make the E12prefer observation unavailable to its caller.
    pub(super) fn selected(
        &self,
        left: &str,
        prefix: &str,
        shown: &[Obs<'_>],
        peak: f32,
    ) -> Result<u8, String> {
        if shown.is_empty() {
            return Ok(0);
        }
        if shown.len() > N {
            return Err("r70 list width".into());
        }
        let mut rows = [Row {
            word: "",
            lemma: "",
            role: "",
            score: 0.0,
            common: false,
        }; N];
        for (row, obs) in rows.iter_mut().zip(shown) {
            *row = Row {
                word: obs.word,
                lemma: obs.lemma,
                role: obs.tag,
                score: obs.raw,
                common: obs.common,
            };
        }
        let mut packed = [0_u8; 39 * N];
        let (context, n) =
            self.lexicon
                .observe(left, prefix, &rows[..shown.len()], peak, 0, &mut packed)?;
        if n == 0 {
            return Ok(0);
        }

        let view = &packed[..39 * n];
        let mut x = [[0.0; WIDTH]; N];
        self.tables.build(&context, view, &mut x)?;
        let mut scores = [0; N];
        for (score, row) in scores[1..n].iter_mut().zip(&x[1..n]) {
            *score = self.proposal.score(row)?;
        }
        let first = winner(&scores[..n]);
        let p = if first != 0 {
            first
        } else if let Some(p) = late::contender(&scores[..n], &x[..n]) {
            p
        } else {
            return Ok(0);
        };

        let mut neutral = [0; N];
        let mut validation = [0; N];
        let mut gain = [0; N];
        for (i, row) in view.chunks_exact(39).enumerate() {
            neutral[i] = self.prior[usize::from(row[19])];
            let v = self.witness.score(&x[i])?;
            if !(-LIMIT..=LIMIT).contains(&v) {
                return Err("r70 witness outside measured bounds".into());
            }
            validation[i] = v;
            gain[i] = v.checked_sub(neutral[i]).ok_or("r70 witness margin")?;
        }

        let proposal = at(view, p);
        let initial = manual::decide(
            shown.len(),
            usize::from(proposal),
            usize::from(at(view, winner(&neutral[..n]))),
            usize::from(at(view, winner(&gain[..n]))),
            validation[p] > validation[0],
            1,
        );
        let r1 = if initial == 0 || first == 0 { 0 } else { p };
        let r2 = if r1 != 0 && node_d::protect(&x[0], &x[p], node_d::PROGRAM) {
            0
        } else {
            r1
        };
        let mut query = Case {
            x: &x[..n],
            v: &scores[..n],
            w: &validation[..n],
            u: &neutral[..n],
            p,
            r1,
            r2,
            cur: r2,
        };
        let mut counts = [[[0; 3]; 12]; N];
        if r1 == 0 && r2 == 0 && x[p][1] <= 2.0 {
            self.joint.counts(&context, &x[..n], &mut counts[..n])?;
        }
        let final_rank = at(view, machine::program(&mut query, &PLAN, &counts[..n])?);
        if final_rank != 0 {
            let item = &shown[usize::from(final_rank)];
            let leader = &shown[0];
            if item.lemma != leader.lemma
                || item.tag == leader.tag
                || item.tag.as_bytes().first() != leader.tag.as_bytes().first()
            {
                return Err("r70 selected an illegal promotion".into());
            }
        }
        Ok(final_rank)
    }
}

fn winner(scores: &[i32]) -> usize {
    gate::choose(&[true; N][..scores.len()], scores, 0)
}

fn at(rows: &[u8], index: usize) -> u8 {
    rows[39 * index + 8]
}

fn frame<'a>(input: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let (size, rest) = input
        .split_first_chunk::<4>()
        .ok_or("r70 missing frame header")?;
    let (payload, rest) = rest
        .split_at_checked(u32::from_le_bytes(*size) as usize)
        .ok_or("r70 truncated frame")?;
    *input = rest;
    Ok(payload)
}

fn forest(bytes: &[u8]) -> Result<Forest, String> {
    let result = Forest::from_bytes(bytes)?;
    if result.width() != WIDTH {
        return Err("r70 forest dimensions".into());
    }
    Ok(result)
}
