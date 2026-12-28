//! Signed low-rank approximation of a symmetric training relation.
//! Quantize unit-norm rows once. Both sides refer to the same lemma table.
//! Signs of eigenvalues act on the known left context only.
use super::{Reader, Result};
const MAX: usize = 64;
pub(super) struct Spectrum {
    signs: Box<[i8]>,
    row: Box<[i8]>,
}
pub(super) struct Wave<'a> {
    space: &'a Spectrum,
    left: [i16; MAX],
}
impl Spectrum {
    pub(super) fn width(&self) -> usize {
        self.signs.len()
    }
    pub(super) fn read(rd: &mut Reader<'_>, lemmas: usize) -> Result<Self> {
        let width = usize::from(rd.byte()?);
        if !matches!(width, 16 | 32 | 64) || rd.count(lemmas)? != lemmas {
            return Err("spectral dimensions");
        }
        let signs: Box<[i8]> = rd.take(width)?.iter().map(|&x| x as i8).collect();
        if signs.iter().any(|&v| !matches!(v, 1 | -1)) {
            return Err("spectral orientation");
        }
        let n = width.checked_mul(lemmas).ok_or("spectral size")?;
        let source = rd.take(n)?;
        if source.contains(&128) {
            return Err("spectral coefficient");
        }
        let row: Box<[i8]> = source.iter().map(|&x| x as i8).collect();
        // Rounding moves a unit row by at most sqrt(width)/2 in code units.
        // Missing and near-zero rows are permitted.
        if row
            .chunks_exact(width)
            .any(|x| x.iter().map(|&c| i32::from(c).pow(2)).sum::<i32>() > 131 * 131)
        {
            return Err("spectral norm");
        }
        Ok(Self { signs, row })
    }
    fn get(&self, lemma: usize) -> &[i8] {
        let d = self.signs.len();
        let k = lemma * d;
        &self.row[k..k + d]
    }
    pub(super) fn wave(&self, ids: [u32; 3]) -> Wave<'_> {
        let mut left = [0i16; MAX];
        for id in ids {
            // Context readings use one-based lemma IDs, zero denotes unknown.
            if let Some(id) = id.checked_sub(1) {
                for (sum, &v) in left.iter_mut().zip(self.get(id as usize)) {
                    *sum += i16::from(v)
                }
            }
        }
        for (sum, &sign) in left.iter_mut().zip(self.signs.iter()) {
            *sum *= i16::from(sign);
        }
        Wave { space: self, left }
    }
}
impl Wave<'_> {
    pub(super) fn score(&self, lemma: Option<usize>) -> f32 {
        // |dot| <= 3 * 64 * 127^2, so the i32 sum is exact in f32.
        let Some(id) = lemma else { return 0. };
        let row = self.space.get(id);
        let sum = row
            .iter()
            .zip(self.left.iter())
            .map(|(&x, &q)| i32::from(q) * i32::from(x))
            .sum::<i32>();
        sum as f32 / (127. * 127.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    fn read(b: &[u8]) -> Result<Spectrum> {
        let mut v = b"LAYHINT8\x0aru-slot-v1".to_vec();
        v.extend(b);
        v.extend(Sha256::digest(&v));
        let mut r = Reader::package(&v, b"LAYHINT8")?;
        let y = Spectrum::read(&mut r, 2)?;
        r.finish()?;
        Ok(y)
    }
    fn sample(d: usize) -> Vec<u8> {
        let mut b = vec![d as u8];
        b.extend(2u32.to_le_bytes());
        b.extend(vec![1; d]);
        b[6] = 255;
        b.extend(vec![0; d * 2]);
        b[5 + d] = 127;
        b[5 + 2 * d] = (-127i8) as u8;
        b
    }
    #[test]
    fn query_expands_signed_bytes_before_multiplication() {
        for d in [16, 32, 64] {
            let mut b = sample(d);
            let m = read(&b).unwrap();
            assert_eq!(m.wave([0; 3]).score(Some(1)), 0.);
            let a = m.wave([1; 3]);
            assert_eq!(a.score(Some(0)), 3.);
            assert_eq!(a.score(Some(1)), -3.);
            assert_eq!(a.score(None), 0.);
            assert_eq!(m.wave([1, 0, 2]).score(Some(0)), 0.);
            b[5 + d] = 0;
            b[6 + d] = 127;
            assert_eq!(read(&b).unwrap().wave([1; 3]).score(Some(0)), -3.);
        }
    }
    #[test]
    fn contrast_and_column_permutation() {
        for d in [16, 32, 64] {
            let mut b = sample(d);
            for j in 0..d {
                b[5 + j] = if j % 3 == 0 { 255 } else { 1 };
                b[5 + d + j] = ((3 * j) as i32 % 31 - 15) as u8;
                b[5 + d * 2 + j] = ((5 * j) as i32 % 29 - 12) as u8;
            }
            let m = read(&b).unwrap();
            let q = m.wave([1, 2, 2]);
            let raw: i64 = (0..d)
                .map(|j| {
                    let a = |i: usize| i64::from(b[5 + i * d + j] as i8);
                    a(0) * (a(1) + 2 * a(2)) * a(2)
                })
                .sum();
            assert_eq!(q.score(Some(1)), raw as f32 / 16129.);
            for k in 0..3 {
                b[5 + k * d..5 + (k + 1) * d].reverse();
            }
            assert_eq!(
                q.score(Some(1)),
                read(&b).unwrap().wave([2, 2, 1]).score(Some(1))
            );
        }
    }
    #[test]
    fn malformed_or_misaligned_space_is_rejected() {
        let a = sample(16);
        for n in 0..a.len() {
            assert!(read(&a[..n]).is_err());
        }
        for (pos, value) in [
            (0, 0),
            (0, 65),
            (0, 31),
            (1, 3),
            (1, 1),
            (5, 0),
            (6, 2),
            (21, 128),
            (22, 120),
        ] {
            let mut b = a.clone();
            b[pos] = value;
            assert!(read(&b).is_err())
        }
        let mut b = a;
        b.push(0);
        assert!(read(&b).is_err());
    }
}
