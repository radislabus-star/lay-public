//! Corpus support for each role of the proposed genitive extension.

use sha2::{Digest, Sha256};

const DIGEST_BYTES: usize = 32;
type Key = [u8; DIGEST_BYTES];

const EMBEDDED_KEYS: &[u8] =
    include_bytes!("../../../../data/prediction/continuation-roles-v1.lay");
const ROLE_TABLE: Option<RoleTable<'static>> = RoleTable::from_bytes(EMBEDDED_KEYS);

pub(super) fn has_roles(
    governor_surface: &str,
    governor_lemma: &str,
    dependent_lemma: &str,
) -> bool {
    ROLE_TABLE
        .is_some_and(|table| table.has_roles(governor_surface, governor_lemma, dependent_lemma))
}

struct RoleTable<'a>(&'a [Key]);

impl<'a> RoleTable<'a> {
    /// Validate the embedded rows at compile time. Lookups only search the
    /// validated rows for the tagged keys.
    const fn from_bytes(bytes: &'a [u8]) -> Option<Self> {
        let (keys, tail) = bytes.as_chunks::<DIGEST_BYTES>();
        if !tail.is_empty() {
            return None;
        }
        let mut row = 1;
        while row < keys.len() {
            let previous = &keys[row - 1];
            let next = &keys[row];
            let mut byte = 0;
            while byte < DIGEST_BYTES && previous[byte] == next[byte] {
                byte += 1;
            }
            if byte == DIGEST_BYTES || previous[byte] > next[byte] {
                return None;
            }
            row += 1;
        }
        Some(Self(keys))
    }

    fn has_roles(
        &self,
        governor_surface: &str,
        governor_lemma: &str,
        dependent_lemma: &str,
    ) -> bool {
        self.0
            .binary_search(&paired_key(b'G', governor_surface, governor_lemma))
            .is_ok()
            && self.0.binary_search(&key(b'D', dependent_lemma)).is_ok()
            && self
                .0
                .binary_search(&paired_key(b'S', governor_lemma, dependent_lemma))
                .is_err()
    }
}

fn key(role: u8, lowercase: &str) -> Key {
    let mut digest = Sha256::new();
    digest.update([role, 0]);
    digest.update(lowercase.as_bytes());
    digest.finalize().into()
}

fn paired_key(tag: u8, first: &str, second: &str) -> Key {
    let mut digest = Sha256::new();
    digest.update([tag, 0]);
    digest.update(first.as_bytes());
    digest.update([0]);
    digest.update(second.as_bytes());
    digest.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn td666_support_needs_both_roles_with_boundaries_included() {
        let mut keys = [paired_key(b'G', "перечень", "перечень"), key(b'D', "пункт")];
        assert_eq!(
            keys.map(crate::sha256_hex::encode),
            [
                "717644de22800ad2b6a6dad28e699e8ee824c4acd787229c806981a49a518963",
                "7304e0d78bf2dda1b283ff60b43a3631fcf3bfdd319dc95739cf49ed43dba73b",
            ]
        );
        keys.sort_unstable();
        let data = keys.concat();
        let table = RoleTable::from_bytes(&data).unwrap();
        assert!(table.has_roles("перечень", "перечень", "пункт"));
        assert!(!table.has_roles("перечень", "список", "пункт"));
        assert!(!table.has_roles("перечень", "перечень", "план"));
        assert!(!table.has_roles("список", "список", "пункт"));
        assert!(!table.has_roles("пункт", "пункт", "перечень"));

        let singular = paired_key(b'S', "перечень", "пункт");
        assert_eq!(
            crate::sha256_hex::encode(singular),
            "fc5a65fd12f846940be50e71fc05c517e7977cab42f2d63cf7e6d492419965e4"
        );
        let mut keys = [
            paired_key(b'G', "перечня", "перечень"),
            paired_key(b'G', "списка", "список"),
            key(b'D', "пункт"),
            singular,
        ];
        keys.sort_unstable();
        let data = keys.concat();
        let table = RoleTable::from_bytes(&data).unwrap();
        assert!(!table.has_roles("перечня", "перечень", "пункт"));
        assert!(table.has_roles("списка", "список", "пункт"));
    }

    #[test]
    fn td666_support_rejects_malformed_or_repeated_rows() {
        assert!(RoleTable::from_bytes(&[0; DIGEST_BYTES + 1]).is_none());
        assert!(RoleTable::from_bytes(&[0; 2 * DIGEST_BYTES]).is_none());
        let reversed = [[0xff; DIGEST_BYTES], [0; DIGEST_BYTES]].concat();
        assert!(RoleTable::from_bytes(&reversed).is_none());
        assert!(!RoleTable::from_bytes(&[])
            .unwrap()
            .has_roles("перечень", "перечень", "пункт"));
    }

    #[test]
    fn td666_embedded_roles_are_aligned_and_strictly_ordered() {
        let table = ROLE_TABLE.expect("embedded continuation roles are malformed");
        assert!(table.0.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(
            crate::sha256_hex::encode(Sha256::digest(EMBEDDED_KEYS).into()),
            "e0c6b9e19df3e6d330bd7e3cd15b9e50c432e074481da981fd612b86f6009c07"
        );
    }
}
