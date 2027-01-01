//! One immutable generation per executable. All sections stay borrowed from
//! the read-only segment. Opening a generation is background work only.
use super::{
    format::Result, grammar::Resolver, spelling::Spelling, Morphology, Predictor, Relations,
};
use crate::nanda_wave::lexical_grokking::open_prefix::PrefixCrystal;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"LAYPRD02";
const MAX_SIZE: usize = 64 * 1024 * 1024;
const DATA: &[u8] = include_bytes!("../../../data/prediction/ru-v1.lay");
const MANIFEST: &str = include_str!("../../../data/prediction/ru-v1.json");

#[derive(Deserialize)]
struct Identity<'a> {
    bytes: usize,
    sha256: &'a str,
}

#[derive(Deserialize)]
struct Manifest<'a> {
    schema: &'a str,
    inventory_sha256: &'a str,
    #[serde(borrow)]
    payload: Identity<'a>,
}

/// The offline probe must identify the same bytes that the live reader uses.
/// Read them only after measuring the resident size of the disabled mode.
#[doc(hidden)]
#[inline(never)]
pub fn embedded_prediction_sha256() -> String {
    crate::sha256_hex::encode(Sha256::digest(DATA).into())
}

fn section<'a>(input: &mut &'a [u8]) -> Result<&'a [u8]> {
    let (len, rest) = input.split_first_chunk::<4>().ok_or("missing length")?;
    let (payload, rest) = rest
        .split_at_checked(u32::from_le_bytes(*len) as usize)
        .ok_or("truncated prediction data")?;
    *input = rest;
    Ok(payload)
}

pub(super) struct Package<'a> {
    pub(super) lexical: PrefixCrystal,
    pub(super) payload_id: [u8; 32],
    morphology: Morphology<'a>,
    pub(super) relations: Relations<'a>,
    pub(super) resolver: Resolver<'a>,
    pub(super) spelling: Spelling<'a>,
    weights: &'a [u8],
}

impl Package<'static> {
    pub(super) fn embedded() -> Result<Self> {
        Self::open(DATA, MANIFEST)
    }
}

impl<'a> Package<'a> {
    pub(super) fn open(bytes: &'a [u8], manifest: &str) -> Result<Self> {
        let expected: Manifest =
            serde_json::from_str(manifest).map_err(|_| "invalid prediction manifest")?;
        let payload_id = Sha256::digest(bytes).into();
        if expected.schema.as_bytes() != MAGIC
            || bytes.len() > MAX_SIZE
            || bytes.len() != expected.payload.bytes
            || crate::sha256_hex::encode(payload_id) != expected.payload.sha256
        {
            return Err("unconfirmed prediction generation");
        }
        let mut input = bytes
            .strip_prefix(MAGIC)
            .ok_or("unknown prediction format")?;
        let notice =
            std::str::from_utf8(section(&mut input)?).map_err(|_| "invalid attribution")?;
        if !notice.contains("CC BY-SA 4.0") || !notice.contains("CC BY-SA 3.0") {
            return Err("missing data attribution");
        }
        let dict = section(&mut input)?;
        let forms = section(&mut input)?;
        let relations = section(&mut input)?;
        let weights = section(&mut input)?;
        let grammar = section(&mut input)?;
        let resolver = section(&mut input)?;
        let spelling = section(&mut input)?;
        if !input.is_empty()
            || !forms.starts_with(b"LAYFORM3")
            || !relations.starts_with(b"LAYRELA7")
            || !weights.starts_with(b"LAYBAND1")
        {
            return Err("unexpected prediction section");
        }
        let inventory: [u8; 32] = dict
            .get(8..40)
            .and_then(|b| b.try_into().ok())
            .ok_or("missing V10 identity")?;
        let id = crate::sha256_hex::encode(inventory);
        if id != expected.inventory_sha256 {
            return Err("different V10 inventory");
        }
        let relations = Relations::open(relations)?.with_inflection(grammar)?;
        let resolver = Resolver::read(resolver, b"LAYINF01", &relations, 3.)?;
        let spelling = Spelling::open(spelling, grammar, relations.snapshot)?;
        Ok(Self {
            lexical: PrefixCrystal::open(dict, inventory).map_err(|_| "invalid V10 index")?,
            morphology: Morphology::open(forms)?,
            payload_id,
            relations,
            resolver,
            spelling,
            weights,
        })
    }

    pub(super) fn exact_readings(&self, word: &str) -> Vec<(String, &'a str)> {
        let m = &self.morphology;
        let mut out = Vec::new();
        for index in m.exact_range(word) {
            let reading = m.at(index);
            let pair = (m.lemma(reading.root).surface(), m.tags[reading.slot]);
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
        out
    }

    pub(super) fn prepare(&'a self) -> Result<Predictor<'a>> {
        let mut predictor =
            Predictor::new(Some(&self.morphology), Some(&self.relations))?.prepare(true, true)?;
        // Validates both snapshot identities and the learned coefficient bounds.
        predictor.with_adjust(self.weights)?;
        predictor.margin("cohort/25")?;
        Ok(predictor)
    }
}
