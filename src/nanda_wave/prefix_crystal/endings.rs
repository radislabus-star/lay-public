//! Optional experimental shape projections in the same context basis.
//! Emitter and grammar priors are already in the preceding scores.  Only
//! evidence conditional on the reusable relation can enter the residual.
use super::{floats, Reader, Result, D, V};
const WIDTH: usize = 2 * D;
type Row = [f32; WIDTH];

/// A letter is one base-34 digit; zero pads a missing letter.
fn suffix(s: &str, n: usize) -> u32 {
    let mut it = s.chars().rev();
    let mut k = 0;
    for _ in 0..n {
        let c = match it.next() {
            Some('ё') => 33,
            Some(c @ 'а'..='я') => u32::from(c) - u32::from('а') + 1,
            None => 0,
            _ => return 0,
        };
        k = k * 34 + c
    }
    k
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Code {
    Last,
    Two,
    Three,
    Length,
    Rewrite,
    Tail,
}
impl Code {
    fn parse(x: u8) -> Result<Self> {
        match x {
            0 => Ok(Self::Last),
            1 => Ok(Self::Two),
            2 => Ok(Self::Three),
            3 => Ok(Self::Length),
            4 => Ok(Self::Rewrite),
            5 => Ok(Self::Tail),
            _ => Err("unknown shape"),
        }
    }
    fn conditional(self) -> bool {
        matches!(self, Self::Length | Self::Rewrite | Self::Tail)
    }
    fn admits(self, k: u32) -> bool {
        match self {
            Self::Last => (1..=33).contains(&k),
            Self::Two => (34..1156).contains(&k),
            Self::Three => (1156..39304).contains(&k),
            Self::Length => (1..=100).contains(&k),
            Self::Rewrite => (1..=100).contains(&(k / 1200)) && (1..=1156).contains(&(k % 1200)),
            Self::Tail => (1..=1156).contains(&k),
        }
    }
    fn keys(self, form: &str, lemma: &str) -> (u32, usize) {
        match self {
            Self::Last => (suffix(form, 1), 0),
            Self::Two => (suffix(form, 2), 0),
            Self::Three => (suffix(form, 3), 0),
            _ => {
                // Both inputs are guaranteed to consist of two-byte Cyrillic
                // code points by the model readers. Slice on a char boundary.
                let mut a = form.chars();
                let mut b = lemma.chars();
                loop {
                    let mut x = a.clone();
                    let mut y = b.clone();
                    match (x.next(), y.next()) {
                        (Some(l), Some(r)) if l == r => {
                            a = x;
                            b = y;
                        }
                        _ => break,
                    }
                }
                let added = a.as_str().len() / 2;
                let gone = b.as_str().len() / 2;
                let length = 1 + (added.min(9) * 10 + gone.min(9)) as u32;
                let k = if matches!(self, Self::Length) {
                    length
                } else {
                    let last = 1 + suffix(a.as_str(), 2);
                    if matches!(self, Self::Tail) {
                        last
                    } else {
                        length * 1200 + last
                    }
                };
                (k, suffix(lemma, 2) as usize)
            }
        }
    }
}

const RADIX: usize = 34;

#[derive(Clone, Copy)]
struct PairPage {
    first: u16,
    // One-based offsets, including a possible one-letter spelling at 0.
    rank: [u8; RADIX],
}

type PairDirectory = [PairPage; RADIX];

enum Grid {
    Ordered {
        keys: Box<[u32]>,
        centre: Box<[Row]>,
    },
    CentredPairs(Box<PairDirectory>),
}

struct Projection {
    shape: Code,
    grid: Grid,
    weights: Box<[Row]>,
}
impl Projection {
    fn read(rd: &mut Reader<'_>) -> Result<Self> {
        let shape = Code::parse(rd.byte()?)?;
        let n = rd.count(4096)?;
        let c = rd.count(1156)?;
        if !shape.conditional() && c != 1 {
            return Err("invalid marginal");
        }
        let direct = shape == Code::Two && std::mem::size_of::<PairDirectory>() <= 4 * n;
        let mut pairs = direct.then(|| {
            Box::new(
                [PairPage {
                    first: 0,
                    rank: [0; RADIX],
                }; RADIX],
            )
        });
        let mut keys = Vec::with_capacity(if direct { 0 } else { n });
        let mut previous = 0;
        for i in 0..n {
            let code = u32::from_le_bytes(rd.take(4)?.try_into().unwrap());
            if !shape.admits(code) || previous >= code {
                return Err("invalid shape key");
            }
            if let Some(pages) = &mut pairs {
                let page = &mut pages[code as usize / RADIX];
                if previous as usize / RADIX != code as usize / RADIX {
                    page.first = i as u16;
                }
                // Strictly ordered keys give at most RADIX entries in this page.
                page.rank[code as usize % RADIX] = (1 + i - usize::from(page.first)) as u8;
            } else {
                keys.push(code);
            }
            previous = code;
        }
        fn read_rows(rd: &mut Reader<'_>, rows: usize) -> Result<Box<[Row]>> {
            (0..rows)
                .map(|_| floats(rd))
                .collect::<Result<Box<[Row]>>>()
        }
        let mut weights = read_rows(rd, n)?;
        let grid = if let Some(pages) = pairs {
            // Code::Two has exactly one validated centre. Round each
            // subtraction in f32 before any query-dependent product.
            let centre: Row = floats(rd)?;
            for row in &mut weights {
                for j in 0..WIDTH {
                    row[j] -= centre[j];
                }
            }
            Grid::CentredPairs(pages)
        } else {
            Grid::Ordered {
                keys: keys.into_boxed_slice(),
                centre: read_rows(rd, c)?,
            }
        };
        Ok(Self {
            shape,
            grid,
            weights,
        })
    }
    #[inline]
    fn dot(q: &V, v: &V, weight: impl Fn(usize) -> f32) -> f32 {
        let mut t = 0.;
        for (j, &value) in q.iter().enumerate() {
            t += weight(j) * value;
        }
        for (j, &value) in v.iter().enumerate() {
            t += weight(D + j) * value;
        }
        t
    }

    fn value(&self, s: &str, l: &str, q: &V, v: &V) -> f32 {
        match &self.grid {
            Grid::CentredPairs(pages) => {
                let key = suffix(s, 2) as usize;
                let page = &pages[key / RADIX];
                let Some(rank) = page.rank[key % RADIX].checked_sub(1) else {
                    return 0.;
                };
                let row = &self.weights[usize::from(page.first) + usize::from(rank)];
                Self::dot(q, v, |j| row[j])
            }
            Grid::Ordered { keys, centre } => {
                let (key, bin) = self.shape.keys(s, l);
                let (Ok(i), Some(m)) = (keys.binary_search(&key), centre.get(bin)) else {
                    return 0.;
                };
                let row = &self.weights[i];
                Self::dot(q, v, |j| row[j] - m[j])
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Projections(Vec<Projection>);
impl Projections {
    pub(super) fn read(rd: &mut Reader<'_>) -> Result<Self> {
        let count = rd.byte()?;
        if !(1..=2).contains(&count) {
            return Err("invalid number of shapes");
        }
        let mut v = Vec::new();
        for _ in 0..count {
            let a = Projection::read(rd)?;
            if v.iter().any(|b: &Projection| b.shape == a.shape) {
                return Err("duplicate shape");
            }
            v.push(a);
        }
        Ok(Self(v))
    }
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
    pub(super) fn values(&self, s: &str, l: &str, q: &V, v: &V) -> [f32; 2] {
        let mut a = [0.; 2];
        for (x, p) in a.iter_mut().zip(&self.0) {
            *x = p.value(s, l, q, v);
        }
        a
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    fn read(body: &[u8]) -> Result<Projections> {
        let mut b = b"LAYHINT7\x0aru-slot-v1".to_vec();
        b.extend(body);
        b.extend(Sha256::digest(&b));
        let mut r = Reader::package(&b, b"LAYHINT7")?;
        let out = Projections::read(&mut r)?;
        r.finish()?;
        Ok(out)
    }
    fn good() -> Vec<u8> {
        let mut b = vec![1, 0];
        for _ in 0..2 {
            b.extend(1u32.to_le_bytes());
        }
        b.extend(33u32.to_le_bytes());
        for v in [2f32, 1f32] {
            for _ in 0..WIDTH {
                b.extend(v.to_le_bytes());
            }
        }
        b
    }

    fn pair_fixture(keys: &[u32], row: impl Fn(usize) -> Row, centre: Row) -> Vec<u8> {
        let mut b = vec![1, 1];
        b.extend((keys.len() as u32).to_le_bytes());
        b.extend(1u32.to_le_bytes());
        for &k in keys {
            b.extend(k.to_le_bytes());
        }
        for weights in (0..keys.len()).map(row).chain([centre]) {
            for x in weights {
                b.extend(x.to_le_bytes());
            }
        }
        b
    }

    #[test]
    fn missing_key_at_page_seam_cannot_reuse_a_neighbour_or_a_query() {
        let keys: Vec<u32> = (34..336).chain([1121, 1122, 1124, 1155]).collect();
        let pairs = pair_fixture(
            &keys,
            |i| {
                let mut row = [0.; WIDTH];
                row[0] = (i + 1) as f32 / 8.;
                row
            },
            [0.; WIDTH],
        );
        let other = good();
        for reverse in [false, true] {
            let mut bytes = vec![2];
            for body in if reverse {
                [&other, &pairs]
            } else {
                [&pairs, &other]
            } {
                bytes.extend_from_slice(&body[1..]);
            }
            let shapes = read(&bytes).unwrap();
            for sign in [1.0_f32, -1.0, 1.0] {
                let mut q = [0.; D];
                q[0] = sign;
                for (word, ordinal, last) in [
                    ("ёя", 303, 0.),
                    ("ё", 304, 1.),
                    ("аё", 0, 1.),
                    ("бё", 305, 1.),
                    ("ёё", 306, 1.),
                    ("уя", 0, 0.),
                ] {
                    let mut expected = [sign * ordinal as f32 / 8., sign * last];
                    if reverse {
                        expected.reverse();
                    }
                    let result = shapes.values(word, "а", &q, &[0.; D]);
                    assert_eq!(result, expected, "{word} {sign}");
                    if ordinal == 0 {
                        assert_eq!(result[usize::from(reverse)].to_bits(), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_dense_conditional_grid_must_still_select_the_lemma_centre() {
        let keys: Vec<u32> = (34..340).collect();
        let mut b = pair_fixture(&keys, |_| [1.; WIDTH], [0.; WIDTH]);
        b[0] = 2;
        b.push(5); // Code::Tail
        b.extend(306u32.to_le_bytes());
        b.extend(71u32.to_le_bytes());
        for code in 1..=306u32 {
            b.extend(code.to_le_bytes());
        }
        b.resize(b.len() + 306 * WIDTH * 4, 0);
        for i in 0..71 {
            b.extend((i as f32 / 4.).to_le_bytes());
            b.resize(b.len() + (WIDTH - 1) * 4, 0);
        }
        let model = read(&b).unwrap();
        assert!(matches!(&model.0[0].grid, Grid::CentredPairs(_)));
        assert!(matches!(&model.0[1].grid, Grid::Ordered { .. }));
        let mut q = [0.; D];
        q[0] = 1.;
        assert_eq!(model.values("ба", "ба", &q, &[0.; D]), [1., -9.]);
        assert_eq!(model.values("ба", "бб", &q, &[0.; D]), [1., -17.5]);
        assert_eq!(model.values("ба", "ёё", &q, &[0.; D]), [1., 0.]);
    }

    #[test]
    fn direct_pairs_match_ordered_rows_for_all_two_digit_codes() {
        assert_eq!(std::mem::size_of::<PairDirectory>(), 1224);
        let alphabet: Vec<_> = ('а'..='я').chain(['ё']).collect();
        let q = std::array::from_fn(|i| (i as f32 - 7.) / 13.);
        let v = std::array::from_fn(|i| (i as f32 - 13.) / 11.);
        let row = |i: usize| std::array::from_fn(|j| ((17 * i + 13 * j) % 97) as f32 / 59. - 0.75);
        let mean = std::array::from_fn(|j| j as f32 / 27. - 0.45);
        for size in [305, 306, 319, 1122] {
            let keys: Vec<u32> = (34..1155)
                .filter(|&k| size == 1122 || k % 5 != 0)
                .take(size - 1)
                .chain([1155])
                .collect();
            let model = read(&pair_fixture(&keys, row, mean)).unwrap();
            assert_eq!(
                matches!(&model.0[0].grid, Grid::CentredPairs(_)),
                size >= 306
            );
            for code in 34..1156 {
                let mut form = String::new();
                if code % 34 != 0 {
                    form.push(alphabet[code % 34 - 1]);
                }
                form.push(alphabet[code / 34 - 1]);
                let mut expected = 0.0_f32;
                if let Ok(index) = keys.binary_search(&(code as u32)) {
                    let w = row(index);
                    for j in 0..D {
                        expected += (w[j] - mean[j]) * q[j];
                    }
                    for j in 0..D {
                        expected += (w[D + j] - mean[D + j]) * v[j];
                    }
                }
                let actual = model.values(&form, "ё", &q, &v);
                assert_eq!(
                    actual.map(f32::to_bits),
                    [expected.to_bits(), 0],
                    "{size} {code}"
                );
            }
            assert_eq!(model.values("", "ё", &q, &v), [0.; 2]);
            assert_eq!(model.values("x", "ё", &q, &v), [0.; 2]);
        }
    }

    #[test]
    fn direct_pairs_keep_subtraction_before_the_dot_and_reject_bad_grids() {
        let keys: Vec<u32> = (34..340).collect();
        let mut row = [0.; WIDTH];
        row[..2].copy_from_slice(&[1., 1.]);
        let mut mean = [0.; WIDTH];
        mean[0] = 1.;
        let bytes = pair_fixture(&keys, |_| row, mean);
        let model = read(&bytes).unwrap();
        let mut q = [0.; D];
        q[..2].copy_from_slice(&[16_777_216., 1.]);
        let v = [0.; D];
        assert_eq!(model.values("а", "ё", &q, &v), [1., 0.]);
        // Moving the subtraction after both products changes 1 to 0.
        let wrong = Projection::dot(&q, &v, |j| row[j]) - Projection::dot(&q, &v, |j| mean[j]);
        assert_eq!(wrong, 0.);
        for (i, code) in [(0, 33u32), (1, 34), (2, 34), (305, 1156)] {
            let mut bad = bytes.clone();
            bad[10 + 4 * i..14 + 4 * i].copy_from_slice(&code.to_le_bytes());
            assert_eq!(read(&bad).err(), Some("invalid shape key"));
        }
        let mut bad = bytes;
        let last = bad.len() - 4;
        bad[last..].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(read(&bad).err(), Some("nonfinite or unbounded coefficient"));
        assert!(read(&bad[..last]).is_err());
    }
    #[test]
    fn ordered_shape_and_saturating_edit() {
        assert_eq!(suffix("ё", 2), 33 * 34);
        assert_eq!(Code::Two.keys("рыбы", "рыба"), (28 * 34 + 2, 0));
        assert_eq!(Code::Length.keys("моря", "море"), (12, 6 * 34 + 17));
        assert_eq!(
            Code::Rewrite.keys("моря", "море").0,
            12 * 1200 + 1 + 32 * 34
        );
        assert_eq!(Code::Tail.keys("ряд", "ряд").0, 1);
        assert_eq!(Code::Three.keys("а", "б").0, 34 * 34);
        assert_eq!(Code::Length.keys(&"а".repeat(12), &"ж".repeat(25)).0, 100);
    }
    #[test]
    fn empty_response_and_alphabet_boundary() {
        let a = read(&good()).unwrap();
        let q = [2.; D];
        let v = [1.; D];
        assert_eq!(a.values("ё", "а", &q, &v), [72., 0.]);
        assert_eq!(a.values("у", "а", &q, &v), [0.; 2]);
        assert_eq!(a.values("ё", "а", &[0.; D], &[0.; D]), [0.; 2]);
    }
    #[test]
    fn reject_impossible_or_duplicate_grids() {
        let b = good();
        for i in 0..b.len() {
            assert!(read(&b[..i]).is_err());
        }
        for (i, x) in [(0, 0), (0, 3), (1, 6), (2, 0), (6, 2), (10, 0), (10, 34)] {
            let mut bad = b.clone();
            bad[i] = x;
            assert!(read(&bad).is_err());
        }
        let mut bad = b.clone();
        bad[0] = 2;
        bad.extend(&b[1..]);
        assert!(read(&bad).is_err());
        let mut bad = b.clone();
        bad[14..18].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(read(&bad).is_err());
        let mut bad = b.clone();
        bad.push(0);
        assert!(read(&bad).is_err());
    }
}
