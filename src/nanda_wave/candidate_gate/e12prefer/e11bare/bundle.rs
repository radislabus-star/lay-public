use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"LAYE1101";
const MAX_RAW_BYTES: usize = 128 * 1024 * 1024;
const IDENTITIES: [&[u8; 8]; 4] = [b"LAYR7001", b"LAY23D01", b"E11BARE1", b"W3GCUE01"];

#[derive(Clone, Copy)]
pub(crate) struct Image<'a> {
    pub compressed: &'a [u8],
    pub compressed_sha256: [u8; 32],
    pub raw_len: usize,
    pub raw_sha256: [u8; 32],
}

impl Image<'_> {
    pub(super) fn decode(self) -> Option<Vec<u8>> {
        if self.compressed.is_empty()
            || self.compressed.len() > MAX_RAW_BYTES
            || !(MAGIC.len() + 32..=MAX_RAW_BYTES).contains(&self.raw_len)
            || <[u8; 32]>::from(Sha256::digest(self.compressed)) != self.compressed_sha256
        {
            return None;
        }
        let raw = zstd::bulk::decompress(self.compressed, self.raw_len).ok()?;
        (raw.len() == self.raw_len && <[u8; 32]>::from(Sha256::digest(&raw)) == self.raw_sha256)
            .then_some(raw)
    }
}

fn read_section<'a>(input: &'a [u8], magic: &[u8; 8]) -> Option<(&'a [u8], &'a [u8])> {
    let (length, rest) = input.split_first_chunk::<4>()?;
    let (section, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    section.starts_with(magic).then_some((section, rest))
}

pub(super) struct Parts<'a> {
    pub reader: &'a [u8],
    pub ballot: &'a [u8],
    pub tables: Tables<'a>,
    pub tables_offset: usize,
}

impl<'a> Parts<'a> {
    pub(super) fn read(input: &'a [u8], base: &str) -> Option<Self> {
        let header = input.strip_prefix(MAGIC)?;
        let (identity, tail) = header.split_first_chunk::<32>()?;
        if crate::sha256_hex::encode(*identity) != base {
            return None;
        }
        let (reader, tail) = read_section(tail, IDENTITIES[0])?;
        let (ballot, tail) = read_section(tail, IDENTITIES[1])?;
        let tables = Tables::read(tail)?;
        let tables_offset = input.len() - tail.len();
        Some(Self {
            reader,
            ballot,
            tables,
            tables_offset,
        })
    }
}

pub(super) struct Tables<'a> {
    pub cases: &'a [u8],
    pub cues: &'a [u8],
}

impl<'a> Tables<'a> {
    pub(super) fn read(input: &'a [u8]) -> Option<Self> {
        let (cases, tail) = read_section(input, IDENTITIES[2])?;
        let (cues, tail) = read_section(tail, IDENTITIES[3])?;
        tail.is_empty().then_some(Self { cases, cues })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Vec<u8> {
        let mut raw = Vec::from(MAGIC.as_slice());
        raw.extend([1; 32]);
        for magic in IDENTITIES {
            raw.extend(8u32.to_le_bytes());
            raw.extend(magic);
        }
        raw
    }

    #[test]
    fn rejects_wrong_base_identity_boundaries_and_section_order() {
        let base = "01".repeat(32);
        let raw = raw();
        let valid = Parts::read(&raw, &base).unwrap();
        assert_eq!(valid.ballot, b"LAY23D01");
        let retained = &raw[valid.tables_offset..];
        let tables = Tables::read(retained).unwrap();
        assert_eq!(tables.cases, b"E11BARE1");
        assert_eq!(tables.cues, b"W3GCUE01");
        assert_eq!(retained.len(), 24);
        assert!(Parts::read(&raw, &"00".repeat(32)).is_none());
        for len in 0..raw.len() {
            assert!(Parts::read(&raw[..len], &base).is_none());
        }
        let mut invalid = raw.clone();
        invalid[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Parts::read(&invalid, &base).is_none());
        invalid.clone_from(&raw);
        invalid[44..52].copy_from_slice(b"LAY23D01");
        assert!(Parts::read(&invalid, &base).is_none());
        invalid = raw;
        invalid.push(0);
        assert!(Parts::read(&invalid, &base).is_none());
    }

    #[test]
    fn checks_compressed_identity_and_exact_raw_payload() {
        let raw = raw();
        let compressed = zstd::bulk::compress(&raw, 1).unwrap();
        let image = Image {
            compressed: &compressed,
            compressed_sha256: Sha256::digest(&compressed).into(),
            raw_len: raw.len(),
            raw_sha256: Sha256::digest(&raw).into(),
        };
        assert_eq!(image.decode(), Some(raw));
        assert!(Image {
            raw_len: image.raw_len + 1,
            ..image
        }
        .decode()
        .is_none());
        assert!(Image {
            raw_sha256: [0; 32],
            ..image
        }
        .decode()
        .is_none());
        assert!(Image {
            compressed_sha256: [0; 32],
            ..image
        }
        .decode()
        .is_none());
    }
}
