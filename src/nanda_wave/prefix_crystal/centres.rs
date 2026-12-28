//! A learned field in a complete real Fourier basis on the last three
//! positions. The two readouts are factors of one conditional distribution.
//! No token pair is a key and neither the lexeme ID nor the class ID is a phase.
use super::format::{Reader, Result};
use super::relations::Cue;
use super::Mode;

const WIDTH: usize = 24;
const HIDDEN: usize = 64;
const INPUT: usize = WIDTH * 3;

pub(super) struct Centres<'a> {
    ids: ResidualIds<'a>,
    features: Vec<f32>,
    offsets: Offsets<'a>,
    map: Rows,
    bias: Vec<f32>,
    slots: Rows,
    slot_bias: Vec<f32>,
    groups: Rows,
    gate: Option<(Rows, Vec<f32>)>,
    conditional: Rows,
}

enum ResidualIds<'a> {
    Dense(&'a [u8]),
    Ranked(&'a [u8]),
}

impl<'a> ResidualIds<'a> {
    const BLOCK: usize = 64;
    const BYTES: usize = 10;

    fn read(r: &mut Reader<'a>, forms: usize, rows: usize, ranked: bool) -> Result<Self> {
        let mut next = 1;
        let ids = if ranked {
            let data = r.take(forms.div_ceil(Self::BLOCK) * Self::BYTES)?;
            for (i, entry) in data.chunks_exact(Self::BYTES).enumerate() {
                let bits = Self::bits(entry);
                let used = (forms - i * Self::BLOCK).min(Self::BLOCK);
                if bits & (u64::MAX >> (Self::BLOCK - used)) != bits {
                    return Err("invalid residual tail bits");
                }
                if Self::rank(entry) != next - 1 {
                    return Err("incorrect residual rank");
                }
                next += bits.count_ones() as usize;
            }
            Self::Ranked(data)
        } else {
            let data = r.take(forms * 2)?;
            for entry in data.chunks_exact(2) {
                let id = u16::from_le_bytes(entry.try_into().unwrap()) as usize;
                if id != 0 {
                    if id != next {
                        return Err("non-canonical residual index");
                    }
                    next += 1;
                }
            }
            Self::Dense(data)
        };
        if next != rows {
            return Err("unused context residual");
        }
        Ok(ids)
    }

    fn bits(entry: &[u8]) -> u64 {
        u64::from_le_bytes(entry[..8].try_into().unwrap())
    }

    fn rank(entry: &[u8]) -> usize {
        usize::from(u16::from_le_bytes([entry[8], entry[9]]))
    }

    fn at(&self, form: usize) -> usize {
        match self {
            Self::Dense(data) => {
                usize::from(u16::from_le_bytes([data[2 * form], data[2 * form + 1]]))
            }
            Self::Ranked(data) => {
                let entry = &data[form / Self::BLOCK * Self::BYTES..][..Self::BYTES];
                let bit = 1_u64 << (form % Self::BLOCK);
                let bits = Self::bits(entry);
                if bits & bit == 0 {
                    return 0;
                }
                Self::rank(entry) + (bits & (bit - 1)).count_ones() as usize + 1
            }
        }
    }
}

fn float_values(data: &[u8]) -> impl Iterator<Item = f32> + '_ {
    data.chunks_exact(4)
        .map(|w| f32::from_le_bytes(w.try_into().unwrap()))
}

fn invalid_weight(x: f32) -> bool {
    !x.is_finite() || x.abs() > 64.
}

fn floats(r: &mut Reader<'_>, n: usize) -> Result<Vec<f32>> {
    let v: Vec<_> = float_values(r.take(n * 4)?).collect();
    if v.iter().copied().any(invalid_weight) {
        return Err("invalid learnt matrix");
    }
    Ok(v)
}

/// Residual rows are already contiguous in the borrowed package. Only the
/// rows addressed by the current context need to be decoded again.
struct Offsets<'a>(&'a [u8]);

impl<'a> Offsets<'a> {
    const ROW_BYTES: usize = WIDTH * 4;

    fn read(r: &mut Reader<'a>, rows: usize) -> Result<Self> {
        let data = r.take(rows * Self::ROW_BYTES)?;
        if float_values(data).any(invalid_weight) {
            return Err("invalid learnt matrix");
        }
        if float_values(&data[..Self::ROW_BYTES]).any(|x| x != 0.) {
            return Err("non-neutral unknown vector");
        }
        Ok(Self(data))
    }

    fn add(&self, dst: &mut [f32], index: usize) {
        let row = &self.0[index * Self::ROW_BYTES..][..Self::ROW_BYTES];
        for (a, b) in dst.iter_mut().zip(float_values(row)) {
            *a += 1.0 * b;
        }
    }
}

fn add_row(dst: &mut [f32], data: &[f32], index: usize, w: f32) {
    for (a, b) in dst.iter_mut().zip(&data[index * WIDTH..][..WIDTH]) {
        *a += w * b;
    }
}

const LANES: usize = 16;

/// Interleave full stripes once while the package is cold.
/// Independent outputs are contiguous, so LLVM can vectorize across rows.
/// Each coordinate is accumulated in the original order, including tails.
pub(super) struct Rows {
    width: usize,
    data: Vec<f32>,
}

impl Rows {
    pub(super) fn new(mut data: Vec<f32>, width: usize) -> Self {
        assert!(width > 0 && data.len().is_multiple_of(width));
        let mut tmp = vec![0.; width * LANES];
        for stripe in data.chunks_exact_mut(width * LANES) {
            for (row, source) in stripe.chunks_exact(width).enumerate() {
                for (col, &v) in source.iter().enumerate() {
                    tmp[col * LANES + row] = v;
                }
            }
            stripe.copy_from_slice(&tmp);
        }
        Self { width, data }
    }
    fn count(&self) -> usize {
        self.data.len() / self.width
    }

    pub(super) fn scores(&self, x: &[f32], out: &mut [f32]) {
        assert_eq!(self.width, x.len());
        assert_eq!(self.count(), out.len());
        #[cfg(target_arch = "x86_64")]
        if out.len() >= 4 * LANES && std::is_x86_feature_detected!("avx") {
            let rows = out.len() / (4 * LANES) * (4 * LANES);
            let (body, tail) = self.data.split_at(rows * self.width);
            let (main, rest) = out.split_at_mut(rows);
            // SAFETY: the OS and CPU have advertised AVX for this process.
            unsafe { Self::scores_avx(body, x, main) };
            if !rest.is_empty() {
                Self::portable(tail, x, rest);
            }
            return;
        }
        Self::portable(&self.data, x, out);
    }

    fn portable(data: &[f32], x: &[f32], out: &mut [f32]) {
        let mut weights = data.chunks_exact(LANES * x.len());
        let mut outputs = out.chunks_exact_mut(LANES);
        for (block, y) in weights.by_ref().zip(outputs.by_ref()) {
            let zero = std::iter::empty::<f32>().sum::<f32>();
            let mut s = [zero; LANES];
            for (row, &v) in block.chunks_exact(LANES).zip(x) {
                for j in 0..LANES {
                    s[j] += row[j] * v;
                }
            }
            y.copy_from_slice(&s);
        }
        for (w, v) in weights
            .remainder()
            .chunks_exact(x.len())
            .zip(outputs.into_remainder())
        {
            *v = dot(w, x);
        }
    }

    // Four existing 16-row stripes share a broadcast of each coordinate.
    // Each register is a separate set of outputs, never a partial dot.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx")]
    fn scores_avx(data: &[f32], x: &[f32], out: &mut [f32]) {
        const _: () = assert!(LANES == 16);
        let width = x.len();
        let zero = std::iter::empty::<f32>().sum::<f32>();
        for (block, y) in data
            .chunks_exact(4 * LANES * width)
            .zip(out.as_chunks_mut::<64>().0)
        {
            let (rows, _) = block.as_chunks::<16>();
            let (a, t) = rows.split_at(width);
            let (b, t) = t.split_at(width);
            let (c, e) = t.split_at(width);
            let mut s1 = [zero; LANES];
            let mut s2 = [zero; LANES];
            let mut s3 = [zero; LANES];
            let mut s4 = [zero; LANES];
            for ((((&v, aa), bb), cc), dd) in x.iter().zip(a).zip(b).zip(c).zip(e) {
                for i in 0..LANES {
                    s1[i] += v * aa[i];
                    s2[i] += v * bb[i];
                    s3[i] += v * cc[i];
                    s4[i] += v * dd[i];
                }
            }
            y[..16].copy_from_slice(&s1);
            y[16..32].copy_from_slice(&s2);
            y[32..48].copy_from_slice(&s3);
            y[48..].copy_from_slice(&s4);
        }
    }
}

fn dot(x: &[f32], y: &[f32]) -> f32 {
    debug_assert_eq!(x.len(), y.len());
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

fn transform(latent: &[f32; INPUT], mode: Mode) -> [f32; INPUT] {
    let mut field = [0.; INPUT];
    let a = 3_f32.sqrt().recip();
    let b = 6_f32.sqrt().recip();
    let c = std::f32::consts::FRAC_1_SQRT_2;
    for i in 0..WIDTH {
        let (x, y, z) = (latent[i], latent[i + WIDTH], latent[i + WIDTH * 2]);
        field[i] = (x + y + z) * a;
        if mode != Mode::FieldDc {
            field[i + WIDTH] = (2. * x - y - z) * b;
            field[i + WIDTH * 2] = if mode == Mode::FieldReverse {
                (y - z) * c
            } else {
                (z - y) * c
            };
        }
    }
    field
}

pub(super) struct Adjust {
    maximum: f32,
    centres: Vec<f32>,
    mean: Vec<f32>,
}

impl Adjust {
    pub fn upper(&self, slot: usize) -> f32 {
        self.maximum / self.mean[slot]
    }
    pub fn factor(&self, slot: usize, group: usize) -> f32 {
        self.centres[group] / self.mean[slot]
    }
}

impl<'a> Centres<'a> {
    pub fn read(
        r: &mut Reader<'a>,
        forms: usize,
        slots: usize,
        centres: usize,
        conditional: Vec<f32>,
        gated: bool,
        ranked: bool,
    ) -> Result<Self> {
        if r.byte()? as usize != WIDTH || r.byte()? as usize != HIDDEN {
            return Err("unsupported context dimensions");
        }
        let rows = r.count((forms + 1).min(65535))?;
        let ids = ResidualIds::read(r, forms, rows, ranked)?;
        let features = floats(r, (slots + centres) * WIDTH)?;
        let offsets = Offsets::read(r, rows)?;
        Ok(Self {
            ids,
            features,
            offsets,
            map: Rows::new(floats(r, INPUT * HIDDEN)?, INPUT),
            bias: floats(r, HIDDEN)?,
            slots: Rows::new(floats(r, HIDDEN * slots)?, HIDDEN),
            slot_bias: floats(r, slots)?,
            groups: Rows::new(floats(r, HIDDEN * centres)?, HIDDEN),
            gate: if gated {
                Some((
                    Rows::new(floats(r, INPUT * HIDDEN)?, INPUT),
                    floats(r, HIDDEN)?,
                ))
            } else {
                None
            },
            conditional: Rows::new(conditional, centres),
        })
    }

    pub fn evaluate(
        &self,
        cues: &[Cue<'_>],
        mode: Mode,
        grammar: &mut [f32],
        adapted: Option<&Rows>,
    ) -> Option<Adjust> {
        let mut latent = [0.; INPUT];
        for (c, v) in cues.iter().zip(latent.chunks_exact_mut(WIDTH)) {
            if let Some(id) = c.surface {
                let key = self.ids.at(id);
                self.offsets.add(v, key);
            }
            for &(t, p) in &c.shape {
                add_row(v, &self.features, t, p);
            }
            for &(k, p) in &c.classes {
                add_row(v, &self.features, k + grammar.len(), p);
            }
        }
        let mut h = [0.; HIDDEN];
        let field = transform(&latent, mode);
        self.map.scores(&field, &mut h);
        for (x, b) in h.iter_mut().zip(&self.bias) {
            *x = (*x + b).tanh();
        }
        if let Some((map, bias)) = &self.gate {
            let mut gate = [0.; HIDDEN];
            map.scores(&field, &mut gate);
            for ((x, a), b) in h.iter_mut().zip(gate).zip(bias) {
                let v = (a + b).clamp(-40., 40.);
                *x /= 1. + (-v).exp();
            }
        }
        self.slots.scores(&h, grammar);
        let mut peak = f32::NEG_INFINITY;
        for (g, b) in grammar.iter_mut().zip(&self.slot_bias) {
            *g += b;
            peak = peak.max(*g);
        }
        let mut total = 0.;
        for g in grammar.iter_mut() {
            *g = (*g - peak).max(-80.).exp();
            total += *g;
        }
        for g in grammar.iter_mut() {
            *g /= total;
        }
        if mode == Mode::FieldSlots {
            return None;
        }

        // P(k|slot,context)/P(k|slot). For each role its expectation under the
        // active lexical prior is exactly one up to float error. The slot itself
        // is not rewarded again even when its lexical centre is distinctive.
        let mut centres = vec![0.; self.groups.count()];
        self.groups.scores(&h, &mut centres);
        for x in &mut centres {
            *x = x.clamp(-16., 16.).exp();
        }
        let mut mean = vec![0.; grammar.len()];
        adapted
            .unwrap_or(&self.conditional)
            .scores(&centres, &mut mean);
        Some(Adjust {
            maximum: centres.iter().copied().fold(0., f32::max),
            centres,
            mean,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    const OFFSET_TEST_MAGIC: &[u8; 8] = b"TESTOFFS";

    fn ids_package(data: &[u8]) -> Vec<u8> {
        let mut bytes = b"TESTOFFS\x0aru-slot-v1".to_vec();
        bytes.extend_from_slice(data);
        bytes.extend_from_slice(&Sha256::digest(&bytes));
        bytes
    }

    #[test]
    fn sparse_residual_ids_match_the_dense_sequence_across_blocks() {
        let mut dense = [0_u16; 130];
        for (i, index) in [0, 63, 64, 127, 129].into_iter().enumerate() {
            dense[index] = i as u16 + 1;
        }
        let dense_bytes = ids_package(
            &dense
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        let mut sparse = Vec::new();
        for (bits, rank) in [(1_u64 | (1 << 63), 0_u16), (1 | (1 << 63), 2), (2, 4)] {
            sparse.extend(bits.to_le_bytes());
            sparse.extend(rank.to_le_bytes());
        }
        let sparse_bytes = ids_package(&sparse);
        let mut reader = Reader::package(&dense_bytes, OFFSET_TEST_MAGIC).unwrap();
        let a = ResidualIds::read(&mut reader, 130, 6, false).unwrap();
        reader.finish().unwrap();
        let mut reader = Reader::package(&sparse_bytes, OFFSET_TEST_MAGIC).unwrap();
        let b = ResidualIds::read(&mut reader, 130, 6, true).unwrap();
        reader.finish().unwrap();
        for (i, &id) in dense.iter().enumerate() {
            assert_eq!(a.at(i), usize::from(id));
            assert_eq!(a.at(i), b.at(i));
        }
        for (offset, value, message) in [
            (18, 3, "incorrect residual rank"),
            (20, 6, "invalid residual tail bits"),
            (20, 0, "unused context residual"),
        ] {
            let mut bad = sparse.clone();
            bad[offset] = value;
            let bytes = ids_package(&bad);
            let mut reader = Reader::package(&bytes, OFFSET_TEST_MAGIC).unwrap();
            assert_eq!(
                ResidualIds::read(&mut reader, 130, 6, true).err(),
                Some(message)
            );
        }
    }

    fn offset_package(values: &[[f32; WIDTH]], trim: usize) -> Vec<u8> {
        let mut bytes = b"TESTOFFS\x0aru-slot-v1".to_vec();
        for value in values.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.truncate(bytes.len() - trim);
        let seal = Sha256::digest(&bytes);
        bytes.extend_from_slice(&seal);
        bytes
    }

    #[test]
    fn borrowed_offsets_keep_order_and_float_bits() {
        let row = [0.0, -0.0, -64.0, 64.0, f32::from_bits(1), -0.33333334];
        let weights = [[-0.0; WIDTH], std::array::from_fn(|i| row[i % row.len()])];
        let bytes = offset_package(&weights, 0);
        let mut r = Reader::package(&bytes, OFFSET_TEST_MAGIC).unwrap();
        let offsets = Offsets::read(&mut r, weights.len()).unwrap();
        r.finish().unwrap();
        let expected = weights.concat();
        for index in 0..weights.len() {
            for start in [-0.0, 0.0, 1.0, -64.0] {
                let mut want = [start; WIDTH];
                let mut got = [start; WIDTH];
                add_row(&mut want, &expected, index, 1.0);
                offsets.add(&mut got, index);
                assert_eq!(got.map(f32::to_bits), want.map(f32::to_bits));
            }
        }
    }

    #[test]
    fn borrowed_offsets_validate_all_rows_and_neutrality() {
        let mut weights = [[0.0; WIDTH]; 2];
        weights[0][0] = 1.0;
        for (last, trim, error) in [
            (0., 0, "non-neutral unknown vector"),
            (f32::NAN, 0, "invalid learnt matrix"),
            (f32::INFINITY, 0, "invalid learnt matrix"),
            (64.0001, 0, "invalid learnt matrix"),
            (0., 1, "truncated section"),
        ] {
            weights[1][WIDTH - 1] = last;
            let bytes = offset_package(&weights, trim);
            let mut r = Reader::package(&bytes, OFFSET_TEST_MAGIC).unwrap();
            assert_eq!(Offsets::read(&mut r, weights.len()).err(), Some(error));
        }
    }

    #[test]
    fn interleaving_does_not_change_any_dot_product_bit() {
        for width in [1, 3, 7, 64, 72, 97, 255] {
            for n in [1, LANES - 1, LANES, LANES + 1, 2 * LANES, 97, 196] {
                let values = [0.0f32, -0.0, 1.0, -0.33333334, 1e-32, 32., 1e-7, -3.9];
                let mat = (0..width * n)
                    .map(|i| values[(13 * i + i / 7) % values.len()])
                    .collect::<Vec<_>>();
                let rows = Rows::new(mat.clone(), width);
                for k in 0..5 {
                    let query = (0..width)
                        .map(|i| {
                            if k == 0 {
                                -0.0
                            } else {
                                values[(i * 3 + k) % values.len()]
                            }
                        })
                        .collect::<Vec<_>>();
                    let mut out = vec![f32::NAN; n];
                    rows.scores(&query, &mut out);
                    for (refrow, v) in mat.chunks_exact(width).zip(out) {
                        assert_eq!(v.to_bits(), dot(refrow, &query).to_bits());
                    }
                }
            }
        }
    }
    #[test]
    fn four_stripes_match_portable_bits_and_preserve_both_sentinels() {
        for width in [1, 63, 64, 72, 96, 97, 256] {
            for n in [63, 64, 65, 79, 80, 95, 96, 97, 127, 128, 129, 196] {
                let values = [0.0_f32, -0.0, 1., -0.33333334, 1e-32, 32., 1e-7, -3.9];
                let input = (0..width)
                    .map(|i| values[(i * 3 + 1) % values.len()])
                    .collect::<Vec<_>>();
                let matrix = (0..n * width)
                    .map(|i| values[(13 * i + i / 7) % values.len()])
                    .collect::<Vec<_>>();
                let rows = Rows::new(matrix.clone(), width);
                let mut expected = vec![f32::NAN; n];
                Rows::portable(&rows.data, &input, &mut expected);
                let mut got = vec![f32::NAN; n + 2];
                got[0] = 71.;
                got[n + 1] = -83.;
                rows.scores(&input, &mut got[1..=n]);
                assert_eq!((got[0], got[n + 1]), (71., -83.));
                for (i, row) in matrix.chunks_exact(width).enumerate() {
                    assert_eq!(
                        got[1 + i].to_bits(),
                        expected[i].to_bits(),
                        "{width}/{n}/{i}"
                    );
                    assert_eq!(
                        got[1 + i].to_bits(),
                        dot(row, &input).to_bits(),
                        "{width}/{n}/{i}"
                    );
                }
            }
        }
    }

    #[test]
    fn four_stripes_keep_zero_sign_separate_rounding_and_coordinate_order() {
        let eps = f32::EPSILON;
        let input = [1., 1., 1., 1. + eps];
        let patterns = [
            [-1., 0., 0., 1. - eps],
            [16_777_216., 1., -16_777_216., 0.],
            [-0.; 4],
            [0.; 4],
        ];
        let mut matrix = Vec::new();
        for i in 0..132 {
            matrix.extend(patterns[i % 4]);
        }
        let mut got = [f32::NAN; 132];
        Rows::new(matrix, input.len()).scores(&input, &mut got);
        assert_ne!(
            (1. - eps).mul_add(1. + eps, -1.).to_bits(),
            got[0].to_bits()
        );
        assert_ne!(got[1], 1.);
        for (i, value) in got.into_iter().enumerate() {
            assert_eq!(value.to_bits(), dot(&patterns[i % 4], &input).to_bits());
        }
    }

    #[test]
    fn full_fourier_coordinates_keep_all_three_positions() {
        let mut words = [0.; INPUT];
        for (i, x) in words.iter_mut().enumerate() {
            *x = (i as i16 - 30) as f32 / 17.;
        }
        let v = transform(&words, Mode::Field);
        let dc = transform(&words, Mode::FieldDc);
        let reverse = transform(&words, Mode::FieldReverse);
        for i in 0..INPUT {
            let mut axis = [0.; INPUT];
            axis[i] = 1.;
            assert!((dot(&v, &transform(&axis, Mode::Field)) - words[i]).abs() < 1e-5);
            assert_eq!(reverse[i], if i < 2 * WIDTH { v[i] } else { -v[i] });
            assert_eq!(dc[i], if i < WIDTH { v[i] } else { 0. });
        }
    }
}
