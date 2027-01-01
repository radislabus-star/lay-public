//! Q73 feature rows with exact, compact lookup tables.

use std::collections::TryReserveError;
use std::mem::size_of;

const MAGIC: &[u8; 8] = b"Q73STAT1";
const ROLE_COUNT: usize = 193;
const CONTEXT_COUNT: usize = 6;
const META_WIDTH: usize = 6;
const OBS_BYTES: usize = 39;
const MAX_ROWS: usize = 12;
const FEATURE_COUNT: usize = 86;
const CONTEXT_STRIDE: u32 = 512;
const TOTAL_CODE: u32 = CONTEXT_STRIDE - 1;

pub struct Tables {
    prior: [f32; ROLE_COUNT],
    probability: [f64; ROLE_COUNT],
    broad: [u32; ROLE_COUNT],
    meta: [[i16; META_WIDTH]; ROLE_COUNT],
    surface: Counts,
    lemma: Counts,
    context: [Counts; CONTEXT_COUNT],
}

impl Tables {
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let mut input = b
            .strip_prefix(MAGIC)
            .ok_or_else(|| "invalid Q73STAT1 magic".to_owned())?;
        let mut prior = [0.0; ROLE_COUNT];
        for value in &mut prior {
            *value = u32::from_le_bytes(read(&mut input)?) as f32;
        }
        let mut broad = [0; ROLE_COUNT];
        for code in &mut broad {
            *code = u32::from_le_bytes(read(&mut input)?);
            if !(ROLE_COUNT as u32..TOTAL_CODE).contains(code) {
                return Err(format!("broad role code {code} outside 193..=510"));
            }
        }
        let mut meta = [[0; META_WIDTH]; ROLE_COUNT];
        for attributes in &mut meta {
            for value in attributes {
                *value = i16::from_le_bytes(read(&mut input)?);
            }
        }

        let surface = Counts::read(&mut input, "sw")?;
        let lemma = Counts::read(&mut input, "lm")?;
        let context = [
            Counts::read(&mut input, "c0")?,
            Counts::read(&mut input, "c1")?,
            Counts::read(&mut input, "c2")?,
            Counts::read(&mut input, "c3")?,
            Counts::read(&mut input, "c4")?,
            Counts::read(&mut input, "c5")?,
        ];
        if !input.is_empty() {
            return Err("trailing bytes in Q73STAT1".to_owned());
        }

        // NumPy reduces the contiguous float32 S with eight accumulators per
        // block. For 193 entries the two blocks contain 96 and 97 entries.
        let sum = prior_block_sum(&prior[..96]) + prior_block_sum(&prior[96..]);
        let denominator = (sum as u64 + ROLE_COUNT as u64) as f64;
        let probability = prior.map(|value| f64::from(value + 1.0_f32) / denominator);
        Ok(Self {
            prior,
            probability,
            broad,
            meta,
            surface,
            lemma,
            context,
        })
    }

    pub fn build(
        &self,
        ctx: &[u32; 6],
        obs: &[u8],
        out: &mut [[f32; 86]; 12],
    ) -> Result<usize, String> {
        let len = obs.len() / OBS_BYTES;
        if !(2..=MAX_ROWS).contains(&len) || !obs.len().is_multiple_of(OBS_BYTES) {
            return Err("expected one group of 2..=12 complete 39-byte records".to_owned());
        }
        if ctx.iter().any(|&value| value >= 1 << 23) {
            return Err("context ID exceeds the 23-bit key field".to_owned());
        }

        let leader = Observation::decode(&obs[..OBS_BYTES]);
        if leader.at != 0
            || leader.lead_len != leader.length
            || usize::from(leader.role) >= ROLE_COUNT
        {
            return Err("invalid group leader".to_owned());
        }
        let leader_role = usize::from(leader.role);
        let keys = (*ctx).map(|id| id * CONTEXT_STRIDE);
        let totals: [f32; CONTEXT_COUNT] =
            std::array::from_fn(|j| self.context[j].get(keys[j] + TOTAL_CODE));
        let leader_freq = self.surface.get(leader.word);
        let lemma_freq = self.lemma.get(leader.lemma_id);

        let mut built = [[0.0; FEATURE_COUNT]; MAX_ROWS];
        let mut seen_roles = [false; ROLE_COUNT];
        let mut seen_words = [0_u32; MAX_ROWS];
        let mut previous_at = None;
        for (index, record) in obs.chunks_exact(OBS_BYTES).enumerate() {
            let row = if index == 0 {
                leader
            } else {
                Observation::decode(record)
            };
            row.validate(&leader, len, previous_at)
                .map_err(|error| format!("row {index}: {error}"))?;
            let role = usize::from(row.role);
            if seen_roles[role] || (row.word != 0 && seen_words[..index].contains(&row.word)) {
                return Err(format!("row {index}: duplicate role or known surface"));
            }
            seen_roles[role] = true;
            seen_words[index] = row.word;
            previous_at = Some(row.at);

            let mut features = [0.0; FEATURE_COUNT];
            let num = f32::from;
            let length = i16::from(row.length);
            features[..21].copy_from_slice(&[
                num(row.idx),
                num(row.at),
                num(row.width),
                num(row.nshown),
                num(row.inlemma),
                num(row.family),
                num(row.sameprefix),
                row.otherscore,
                num(row.length),
                num(leader.length),
                num(row.common),
                num(leader.common),
                row.relative,
                leader.relative,
                row.raw,
                leader.raw,
                f32::from(length - i16::from(row.width)),
                f32::from(length - i16::from(row.lead_len)),
                leader.relative - row.relative,
                num(row.role),
                num(leader.role),
            ]);
            for attribute in 0..5 {
                features[21 + 2 * attribute] = f32::from(self.meta[role][attribute]);
                features[22 + 2 * attribute] = f32::from(self.meta[leader_role][attribute]);
            }
            let differences = self.meta[role]
                .iter()
                .zip(&self.meta[leader_role])
                .filter(|(left, right)| left != right)
                .count();
            let freq = if index == 0 {
                leader_freq
            } else {
                self.surface.get(row.word)
            };
            features[31..38].copy_from_slice(&[
                self.prior[role],
                differences as f32,
                freq,
                leader_freq,
                lemma_freq,
                (freq + 1.0) / (lemma_freq + 1.0),
                (freq + 1.0) / (leader_freq + 1.0),
            ]);

            let prior = self.probability[role];
            let smoothing = 6.0 * prior;
            for j in 0..CONTEXT_COUNT {
                let offset = 38 + 8 * j;
                let total = totals[j];
                let hit = self.context[j].get(keys[j] + u32::from(row.role));
                let wide = self.context[j].get(keys[j] + self.broad[role]);
                let numerator = f64::from(hit) + smoothing;
                let estimate = (numerator / f64::from(total + 6.0_f32)) as f32;
                let lift =
                    ((numerator + 0.25) / (f64::from(total) * prior + smoothing + 0.25)) as f32;
                let (leader_hit, leader_wide, leader_estimate) = if index == 0 {
                    (hit, wide, estimate)
                } else {
                    (
                        built[0][offset + 1],
                        built[0][offset + 2],
                        built[0][offset + 3],
                    )
                };
                features[offset..offset + 8].copy_from_slice(&[
                    total,
                    hit,
                    wide,
                    estimate,
                    leader_estimate,
                    lift,
                    (hit + 1.0) / (leader_hit + 1.0),
                    (wide + 1.0) / (leader_wide + 1.0),
                ]);
            }
            if features.iter().any(|value| !value.is_finite()) {
                return Err(format!("row {index}: non-finite feature"));
            }
            built[index] = features;
        }

        out[..len].copy_from_slice(&built[..len]);
        Ok(len)
    }
}

fn prior_block_sum(values: &[f32]) -> f32 {
    let mut groups = values.chunks_exact(8);
    let mut sums = [0.0_f32; 8];
    if let Some(first) = groups.next() {
        sums.copy_from_slice(first);
    }
    for group in groups.by_ref() {
        for (sum, &value) in sums.iter_mut().zip(group) {
            *sum += value;
        }
    }
    let mut total =
        ((sums[0] + sums[1]) + (sums[2] + sums[3])) + ((sums[4] + sums[5]) + (sums[6] + sums[7]));
    for &value in groups.remainder() {
        total += value;
    }
    total
}

struct Counts {
    keys: Keys,
    values: Values,
}

impl Counts {
    fn read(input: &mut &[u8], name: &str) -> Result<Self, String> {
        let len = usize::try_from(u32::from_le_bytes(read(input)?))
            .map_err(|error| format!("{name}: {error}"))?;
        if len > input.len() / 8 {
            return Err(format!("{name}: truncated keys or counts"));
        }
        let (keys, tail) = (*input).split_at(len * 4);
        let (counts, rest) = tail.split_at(len * 4);
        *input = rest;
        let mut previous = None;
        let mut block_count = 0;
        for key in u32_values(keys) {
            if previous.is_some_and(|last| key <= last) {
                return Err(format!("{name}: keys must strictly increase"));
            }
            if previous.map(|last| last >> KEY_BITS) != Some(key >> KEY_BITS) {
                block_count += 1;
            }
            previous = Some(key);
        }
        let keys =
            Keys::read(keys, len, block_count).map_err(|error| format!("{name}: {error}"))?;
        let values = Values::read(counts, len).map_err(|error| format!("{name}: {error}"))?;
        Ok(Self { keys, values })
    }

    fn get(&self, key: u32) -> f32 {
        match self.keys.find(key) {
            Some(index) => self.values.get(index) as f32,
            None => 0.0,
        }
    }
}

const KEY_BITS: u32 = 16;

struct Block {
    prefix: u32,
    start: u32,
}

enum Keys {
    Full(Box<[u32]>),
    ByBlock {
        blocks: Box<[Block]>,
        suffixes: Box<[u16]>,
    },
}

impl Keys {
    fn read(bytes: &[u8], len: usize, block_count: usize) -> Result<Self, TryReserveError> {
        let flat_bytes = (len as u64) * size_of::<u32>() as u64;
        let blocked_bytes = (len as u64) * size_of::<u16>() as u64
            + (block_count as u64) * size_of::<Block>() as u64;
        if blocked_bytes >= flat_bytes {
            return Ok(Self::Full(full_words(bytes, len)?));
        }

        let mut blocks: Vec<Block> = reserved(block_count)?;
        let mut suffixes = reserved(len)?;
        for (index, key) in u32_values(bytes).enumerate() {
            let prefix = key >> KEY_BITS;
            if blocks.last().is_none_or(|block| block.prefix != prefix) {
                blocks.push(Block {
                    prefix,
                    start: index as u32,
                });
            }
            suffixes.push(key as u16);
        }
        Ok(Self::ByBlock {
            blocks: blocks.into_boxed_slice(),
            suffixes: suffixes.into_boxed_slice(),
        })
    }

    fn find(&self, key: u32) -> Option<usize> {
        match self {
            Self::Full(keys) => keys.binary_search(&key).ok(),
            Self::ByBlock { blocks, suffixes } => {
                let prefix = key >> KEY_BITS;
                let index = blocks
                    .binary_search_by_key(&prefix, |block| block.prefix)
                    .ok()?;
                let start = blocks[index].start as usize;
                let end = blocks
                    .get(index + 1)
                    .map_or(suffixes.len(), |block| block.start as usize);
                let offset = suffixes[start..end].binary_search(&(key as u16)).ok()?;
                Some(start + offset)
            }
        }
    }
}

type Overflow = (u32, u32);
const BYTE_MAX: u32 = u8::MAX as u32;
const SHORT_MAX: u32 = u16::MAX as u32;

enum Values {
    Bytes(Narrow<u8>),
    Shorts(Narrow<u16>),
    Full(Box<[u32]>),
}

impl Values {
    fn read(bytes: &[u8], len: usize) -> Result<Self, TryReserveError> {
        let (byte_exceptions, short_exceptions) =
            u32_values(bytes).fold((0, 0), |(byte, short), value| {
                (
                    byte + (value > BYTE_MAX) as usize,
                    short + (value > SHORT_MAX) as usize,
                )
            });
        let exception_bytes = size_of::<Overflow>() as u64;
        let byte_bytes = len as u64 + (byte_exceptions as u64) * exception_bytes;
        let short_bytes = (len as u64) * 2 + (short_exceptions as u64) * exception_bytes;
        let full_bytes = (len as u64) * 4;

        if byte_bytes < short_bytes && byte_bytes < full_bytes {
            return Ok(Self::Bytes(Narrow::read(
                bytes,
                len,
                byte_exceptions,
                BYTE_MAX,
                |value| value as u8,
            )?));
        }
        if short_bytes < full_bytes {
            return Ok(Self::Shorts(Narrow::read(
                bytes,
                len,
                short_exceptions,
                SHORT_MAX,
                |value| value as u16,
            )?));
        }
        Ok(Self::Full(full_words(bytes, len)?))
    }

    fn get(&self, index: usize) -> u32 {
        match self {
            Self::Bytes(values) => values.get(index, BYTE_MAX),
            Self::Shorts(values) => values.get(index, SHORT_MAX),
            Self::Full(values) => values[index],
        }
    }
}

struct Narrow<T> {
    inline: Box<[T]>,
    overflows: Box<[Overflow]>,
}

impl<T: Copy + Into<u32>> Narrow<T> {
    fn read(
        bytes: &[u8],
        len: usize,
        overflow_count: usize,
        limit: u32,
        pack: impl Fn(u32) -> T,
    ) -> Result<Self, TryReserveError> {
        let mut inline = reserved(len)?;
        let mut overflows = reserved(overflow_count)?;
        for (index, value) in u32_values(bytes).enumerate() {
            inline.push(pack(value.min(limit)));
            if value > limit {
                overflows.push((index as u32, value));
            }
        }
        Ok(Self {
            inline: inline.into_boxed_slice(),
            overflows: overflows.into_boxed_slice(),
        })
    }

    fn get(&self, index: usize, limit: u32) -> u32 {
        let inline = self.inline[index].into();
        if inline < limit {
            return inline;
        }
        match self
            .overflows
            .binary_search_by_key(&(index as u32), |entry| entry.0)
        {
            Ok(index) => self.overflows[index].1,
            Err(_) => inline,
        }
    }
}

fn reserved<T>(len: usize) -> Result<Vec<T>, TryReserveError> {
    let mut values = Vec::new();
    values.try_reserve_exact(len)?;
    Ok(values)
}

fn full_words(bytes: &[u8], len: usize) -> Result<Box<[u32]>, TryReserveError> {
    let mut words = reserved(len)?;
    words.extend(u32_values(bytes));
    Ok(words.into_boxed_slice())
}

fn u32_values(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes.chunks_exact(4).map(le_u32)
}

fn read<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    let (&bytes, rest) = (*input)
        .split_first_chunk::<N>()
        .ok_or_else(|| "truncated Q73STAT1".to_owned())?;
    *input = rest;
    Ok(bytes)
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[derive(Clone, Copy)]
struct Observation {
    qid: u32,
    token: u32,
    at: u8,
    idx: u8,
    width: u8,
    word: u32,
    lemma_id: u32,
    role: u8,
    length: u8,
    common: u8,
    raw: f32,
    relative: f32,
    nshown: u8,
    lead_len: u8,
    inlemma: u8,
    family: u8,
    sameprefix: u8,
    otherscore: f32,
}

impl Observation {
    fn decode(b: &[u8]) -> Self {
        Self {
            qid: le_u32(&b[..4]),
            token: le_u32(&b[4..8]),
            at: b[8],
            idx: b[9],
            width: b[10],
            word: le_u32(&b[11..15]),
            lemma_id: le_u32(&b[15..19]),
            role: b[19],
            length: b[20],
            common: b[21],
            raw: f32::from_bits(le_u32(&b[22..26])),
            relative: f32::from_bits(le_u32(&b[26..30])),
            nshown: b[30],
            lead_len: b[31],
            inlemma: b[32],
            family: b[33],
            sameprefix: b[34],
            otherscore: f32::from_bits(le_u32(&b[35..39])),
        }
    }

    fn validate(
        &self,
        leader: &Self,
        len: usize,
        previous_at: Option<u8>,
    ) -> Result<(), &'static str> {
        if ![self.raw, self.relative, self.otherscore]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err("non-finite observation score");
        }
        let tail = i16::from(self.length) - i16::from(self.width);
        if usize::from(self.role) >= ROLE_COUNT
            || !(3..=18).contains(&self.width)
            || self.length > 32
            || !(1..=16).contains(&tail)
            || self.sameprefix > self.length
            || self.common > 1
        {
            return Err("observation field outside its bounds");
        }
        if usize::from(self.idx) != len
            || !(self.idx..=MAX_ROWS as u8).contains(&self.nshown)
            || !(self.idx..=self.nshown).contains(&self.inlemma)
            || !(self.idx..=self.nshown).contains(&self.family)
            || self.at >= self.nshown
            || previous_at.is_some_and(|at| self.at <= at)
        {
            return Err("inconsistent group lengths or positions");
        }
        if self.qid != leader.qid
            || self.token != leader.token
            || self.lemma_id != leader.lemma_id
            || self.width != leader.width
            || self.nshown != leader.nshown
            || self.lead_len != leader.lead_len
            || self.inlemma != leader.inlemma
            || self.family != leader.family
            || self.otherscore.to_bits() != leader.otherscore.to_bits()
        {
            return Err("inconsistent group fields");
        }
        Ok(())
    }
}
