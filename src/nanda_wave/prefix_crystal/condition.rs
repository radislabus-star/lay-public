//! Experimental relative response inside the current ambiguity set.
use super::format::{Reader, Result};
use super::{
    links::{LinkQuery, Links},
    readout::RootIndex,
    relations::{prefer_reading, Context, ContextForm},
    Hypothesis, Mode, Morphology, Relations,
};

const D: usize = 24;
const CONTEXT_INPUTS: usize = 3 * D;
pub(super) const DEPTH: usize = 12;
const _: () = assert!(DEPTH >= 12 && DEPTH <= 64);
type V = [f32; D];

fn f(r: &mut Reader<'_>) -> Result<f32> {
    let x = f32::from_le_bytes(r.take(4)?.try_into().unwrap());
    if !x.is_finite() || x.abs() >= 128. {
        return Err("nonfinite or unbounded coefficient");
    }
    Ok(x)
}
fn floats<const N: usize>(r: &mut Reader<'_>) -> Result<[f32; N]> {
    let mut v = [0.; N];
    for a in &mut v {
        *a = f(r)?
    }
    Ok(v)
}
enum Data {
    F(Vec<V>),
    Q(V, Vec<[i8; D]>),
    R(Vec<(f32, [i8; D])>),
    W(V, Vec<[i16; D]>),
}
impl Data {
    fn channel8(r: &mut Reader<'_>, n: usize) -> Result<Self> {
        let scale: V = floats(r)?;
        let b = r.take(n * D)?;
        if b.contains(&128)
            || b[..D].iter().any(|&v| v != 0)
            || scale.iter().any(|&v| v <= 0. || v > 128. / 127.)
        {
            return Err("invalid neutral quantized channel");
        }
        Ok(Self::Q(
            scale,
            b.chunks_exact(D)
                .map(|p| std::array::from_fn(|i| p[i] as i8))
                .collect(),
        ))
    }
    fn read(r: &mut Reader<'_>, need: usize, kind: u8) -> Result<Self> {
        let n = r.count(1 << 20)?;
        if n != need {
            return Err("different embedding range");
        }
        if kind == 3 {
            let mode = r.byte()?;
            return match mode {
                1 => Self::channel8(r, n),
                2 => {
                    let bytes = r.take(n * (4 + D))?;
                    let mut rows = Vec::with_capacity(n);
                    for (i, p) in bytes.chunks_exact(4 + D).enumerate() {
                        let scale = f32::from_le_bytes(p[..4].try_into().unwrap());
                        if !scale.is_finite()
                            || scale <= 0.
                            || scale * 127. >= 128.
                            || p[4..].contains(&128)
                            || i == 0 && p[4..].iter().any(|&v| v != 0)
                        {
                            return Err("invalid signed row");
                        }
                        rows.push((scale, std::array::from_fn(|j| p[j + 4] as i8)));
                    }
                    Ok(Self::R(rows))
                }
                3 => {
                    let scale: V = floats(r)?;
                    let bytes = r.take(n * D * 2)?;
                    if scale.iter().any(|&v| v <= 0. || v * 32767. >= 128.)
                        || bytes[..2 * D].iter().any(|&v| v != 0)
                        || bytes.chunks_exact(2).any(|p| p == [0, 128])
                    {
                        return Err("invalid wide channel");
                    }
                    Ok(Self::W(
                        scale,
                        bytes
                            .chunks_exact(D * 2)
                            .map(|p| {
                                std::array::from_fn(|j| {
                                    i16::from_le_bytes([p[j * 2], p[j * 2 + 1]])
                                })
                            })
                            .collect(),
                    ))
                }
                _ => Err("invalid table coding"),
            };
        }
        if kind == 1 {
            Self::channel8(r, n)
        } else if kind == 0 {
            let rows = (0..n).map(|_| floats(r)).collect::<Result<Vec<V>>>()?;
            if rows[0] != [0.; D] {
                return Err("invalid neutral row");
            }
            Ok(Self::F(rows))
        } else {
            Err("invalid legacy coding")
        }
    }
    #[inline(always)]
    fn add(&self, id: usize, v: &mut V) {
        match self {
            Data::R(t) => {
                let (s, b) = &t[id];
                for j in 0..D {
                    v[j] += *s * b[j] as f32;
                }
            }
            Data::W(s, t) => {
                let b = &t[id];
                for j in 0..D {
                    v[j] += s[j] * b[j] as f32;
                }
            }
            Data::F(t) => {
                let b = &t[id];
                for i in 0..D {
                    v[i] += b[i]
                }
            }
            Data::Q(s, t) => {
                let b = &t[id];
                for i in 0..D {
                    v[i] += s[i] * b[i] as f32
                }
            }
        }
    }
}
fn affine<const N: usize>(weights: &[V; N], input: &[f32; N], mut sum: V) -> V {
    for (column, &value) in weights.iter().zip(input) {
        for lane in 0..D {
            sum[lane] += column[lane] * value;
        }
    }
    sum
}

// The parser has already checked every absent weight for equality to zero.
// Without links, inputs 44..52 are +0. Keep the first addition of +0 in
// every lane: it also turns an accumulated -0 into +0. A signed first
// column falls back to the full length, preserving even an all-minus tail.
fn residual_columns(w: &[V; 52], sparse: bool) -> u8 {
    if !sparse && w[44].iter().all(|x| x.to_bits() == 0) {
        45
    } else {
        52
    }
}

#[inline]
fn residual_affine(
    weights: &[V; 52],
    input: &[f32; 52],
    mut bias: V,
    width: usize,
    columns: u8,
) -> V {
    if width != 16 {
        return affine(weights, input, bias);
    }
    // Keep each lane's original bias-first accumulation order. Lanes
    // outside the transmitted width do not contribute to the output.
    for (column, &value) in weights[..usize::from(columns)].iter().zip(input) {
        for lane in 0..16 {
            bias[lane] += column[lane] * value;
        }
    }
    bias
}

#[inline]
fn ordered_dot(a: &V, b: &V) -> f32 {
    let products: V = std::array::from_fn(|i| a[i] * b[i]);
    products.into_iter().sum()
}

fn role_dot(query: &V, table: &Data, id: usize, modulator: &V) -> f32 {
    let mut role = [0.; D];
    table.add(id, &mut role);
    for (value, &gain) in role.iter_mut().zip(modulator) {
        *value *= gain;
    }
    ordered_dot(query, &role)
}

struct Dense {
    w: Box<[V; CONTEXT_INPUTS]>,
    b: V,
}
impl Dense {
    fn read(r: &mut Reader<'_>) -> Result<Self> {
        let mut w = Box::new([[0.0; D]; CONTEXT_INPUTS]);
        for lane in 0..D {
            for column in w.iter_mut() {
                column[lane] = f(r)?;
            }
        }
        Ok(Self { w, b: floats(r)? })
    }
    fn apply(&self, x: &[f32; CONTEXT_INPUTS]) -> V {
        affine(self.w.as_ref(), x, self.b)
    }
}
struct Head {
    src: Vec<Data>,
    dst: Vec<Data>,
    h: Dense,
    g: Dense,
}
impl Head {
    fn input(&self, left: [[u32; 4]; 3]) -> [f32; CONTEXT_INPUTS] {
        let mut u = [[0.; D]; 3];
        for (v, key) in u.iter_mut().zip(left) {
            for (table, id) in self.src.iter().zip(key) {
                table.add(id as usize, v)
            }
        }
        let mut x = [0.; CONTEXT_INPUTS];
        for d in 0..D {
            x[d] = (u[0][d] + u[1][d] + u[2][d]) / 3_f32.sqrt();
            x[D + d] = (2. * u[0][d] - u[1][d] - u[2][d]) / 6_f32.sqrt();
            x[D * 2 + d] = (u[2][d] - u[1][d]) / 2_f32.sqrt();
        }
        x
    }
    fn score(&self, x: [f32; CONTEXT_INPUTS]) -> V {
        let h = self.h.apply(&x);
        let g = self.g.apply(&x);
        std::array::from_fn(|i| h[i].tanh() / (1. + (-g[i]).exp()))
    }
    #[inline]
    fn project(&self, ids: [usize; 5]) -> V {
        let mut z = [0.; D];
        for (i, &id) in ids[..4].iter().enumerate() {
            self.dst[i].add(id, &mut z)
        }
        z
    }
    #[inline]
    fn dot(&self, task: usize, q: &V, ids: [usize; 5], memo: &mut Option<V>) -> f32 {
        if task == 0 {
            return ordered_dot(q, &self.project(ids));
        }
        if task == 1 {
            let projection = memo.get_or_insert_with(|| self.project(ids).map(|x| 1. + x.tanh()));
            let mut role = [0.; D];
            self.dst[4].add(ids[4], &mut role);
            for (p, &x) in role.iter_mut().zip(projection.iter()) {
                *p *= x;
            }
            return ordered_dot(q, &role);
        }
        let mut z = self.project(ids);
        self.dst[4].add(ids[4], &mut z);
        ordered_dot(q, &z)
    }
}
fn shape(s: &str) -> [u16; 2] {
    fn code(c: Option<char>) -> u16 {
        match c {
            None => 0,
            Some('ё') => 33,
            Some(c) => c as u16 - 1071,
        }
    }
    let mut a = s.chars();
    let mut b = s.chars().rev();
    [
        34 * code(a.next()) + code(a.next()),
        34 * code(b.next()) + code(b.next()),
    ]
}
#[derive(Clone, Copy)]
#[repr(C)]
struct RootAtom {
    shape: [u16; 2],
    bank: u8,
    len: u8,
}
impl RootAtom {
    fn new(s: &str, bank: u8) -> Self {
        Self {
            shape: shape(s),
            bank,
            len: (s.len() / 2) as u8,
        }
    }

    fn into_atom(self) -> Atom {
        Atom {
            n: 0,
            lex: 0,
            nt: 0,
            root: self,
        }
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Atom {
    n: u32,
    lex: u32,
    nt: u16,
    root: RootAtom,
}
impl Atom {
    fn new(s: &str, n: u32, lex: u32, nt: u16, bank: u8) -> Self {
        Self {
            n,
            lex,
            nt,
            root: RootAtom::new(s, bank),
        }
    }
}

#[repr(C)]
struct SurfaceBlock {
    mask: u32,
    before: u32,
}

/// One-based ranks of observed forms with total support of at least 24.
struct SurfaceIds(Vec<SurfaceBlock>);
impl SurfaceIds {
    const WIDTH: usize = u32::BITS as usize;

    fn new(forms: usize) -> Self {
        Self(Vec::with_capacity(forms.div_ceil(Self::WIDTH)))
    }

    fn push(&mut self, i: usize, support: u64) {
        let bit = i % Self::WIDTH;
        if bit == 0 {
            let before = self.count();
            self.0.push(SurfaceBlock { mask: 0, before });
        }
        if support >= 24 {
            self.0[i / Self::WIDTH].mask |= 1_u32 << bit;
        }
    }

    fn count(&self) -> u32 {
        self.0
            .last()
            .map_or(0, |row| row.before + row.mask.count_ones())
    }

    fn get(&self, i: usize) -> u32 {
        let row = &self.0[i / Self::WIDTH];
        let bit = 1_u32 << (i % Self::WIDTH);
        if row.mask & bit == 0 {
            0
        } else {
            row.before + (row.mask & (bit - 1)).count_ones() + 1
        }
    }
}

#[path = "endings.rs"]
mod ending;
use ending::Projections;
#[path = "bands.rs"]
mod bands;
#[path = "spectrum.rs"]
mod spectral;
use spectral::{Spectrum, Wave};
pub(super) struct Cond {
    shape: Projections,
    band: Option<Box<bands::Band>>,
    zero_empty: bool,
    spectrum: Option<Spectrum>,
    margins: Margins,
    lex: Vec<Atom>,
    roots: Vec<RootAtom>,
    surfaces: SurfaceIds,
    heads: Vec<Head>,
    bias: V,
    out: V,
    w: [V; 52],
    joint: Head,
    joint_h: Dense,
    joint_g: Dense,
    flat: bool,
    residual_columns: u8,
    bias_t: Vec<V>,
    links: Option<Links>,
    support_log: f32,
    limit: f32,
    width: usize,
}
pub(super) struct Signal<'a> {
    c: &'a Cond,
    spectral: Option<Wave<'a>>,
    root_ids: &'a RootIndex,
    q: [V; 3],
    root: V,
    form: V,
    left: [[u32; 3]; 3],
    k: usize,
}
impl Cond {
    pub fn open(
        buf: &[u8],
        m: &Morphology<'_>,
        r: &Relations<'_>,
        root_ids: &RootIndex,
    ) -> Result<Self> {
        let extended = buf.starts_with(b"LAYBAND1");
        let zero_empty = extended || buf.starts_with(b"LAYHINT9");
        let spectral = buf.starts_with(b"LAYHINT8");
        let shape = buf.starts_with(b"LAYHINT7");
        let mixed = zero_empty || shape || spectral || buf.starts_with(b"LAYHINT5");
        let mut rd = Reader::package(
            buf,
            if extended {
                b"LAYBAND1"
            } else if zero_empty {
                b"LAYHINT9"
            } else if spectral {
                b"LAYHINT8"
            } else if shape {
                b"LAYHINT7"
            } else if mixed {
                b"LAYHINT5"
            } else {
                b"LAYHINT3"
            },
        )?;
        if rd.take(32)? != m.snapshot || rd.take(32)? != r.snapshot {
            return Err("different training inventory");
        }
        fn bank(r: &mut Reader) -> Result<u8> {
            match r.byte()? {
                255 => Err("invalid lexical bin"),
                q => Ok(q),
            }
        }
        let mut lex = Vec::new();
        let mut nl = 0;
        for i in 0..r.lemmas.len() {
            let n: u64 = r.slot_counts(i).map(|(_, n)| u64::from(n)).sum();
            let row = if n >= 4 {
                nl += 1;
                nl
            } else {
                0
            };
            lex.push(Atom::new(
                r.lemmas.key(i),
                n.try_into().map_err(|_| "large count")?,
                row,
                r.slot_counts(i).count() as u16,
                bank(&mut rd)?,
            ));
        }
        let mut roots = Vec::with_capacity(root_ids.unseen);
        let mut word = String::new();
        // Consume and validate a bank byte for every original binding, even
        // when several paradigms project exactly the same lemma.
        for (i, id) in root_ids.iter().enumerate() {
            let b = bank(&mut rd)?;
            let known = if let Some(atom) = lex.get(id) {
                atom.root.bank
            } else {
                let row = id - lex.len();
                if row == roots.len() {
                    m.lemma(i).write_surface(&mut word);
                    roots.push(RootAtom::new(&word, b));
                }
                roots[row].bank
            };
            if b != known {
                return Err("conflicting lexical bins");
            }
        }
        let forms = r.forms.iter_from(0);
        let mut surfaces = SurfaceIds::new(forms.len());
        let mut counts = [1; 4];
        for (i, word) in forms.enumerate() {
            let mut total = 0_u64;
            let (l, t, _) = r
                .readings(word)
                .inspect(|&(_, _, n)| total += u64::from(n))
                .reduce(prefer_reading)
                .ok_or("no training reading")?;
            surfaces.push(i, total);
            counts[0] = counts[0].max(lex[l].lex as usize + 1);
            counts[2] = counts[2].max(t + 2);
            counts[3] = counts[3].max(r.lemmas.cluster(l) + 1);
        }
        counts[1] = surfaces.count() as usize + 1;
        if counts[0] <= nl as usize || counts[3] <= r.lemmas.clusters().max().unwrap_or(0) {
            return Err("target without row");
        }
        let outdims = [counts[0], counts[3], 34 * 34, 34 * 34, r.tags.len() + 1];
        let num = rd.byte()?;
        let width = rd.byte()? as usize;
        let kind = rd.byte()?;
        let flat = rd.byte()?;
        let sparse = rd.byte()?;
        if flat > 1
            || sparse > 1
            || num > 3
            || !(1..=D).contains(&width)
            || (if mixed { kind != 3 } else { kind > 1 })
        {
            return Err("wrong residue dimensions");
        }
        let limit = f(&mut rd)?;
        if limit <= 0. || limit > 8. {
            return Err("wrong residue range");
        }
        let mut w = [[0.; D]; 52];
        let mut bias = [0.; D];
        let mut out = [0.; D];
        for row in w.iter_mut().chain([&mut bias, &mut out]) {
            for x in &mut row[..width] {
                *x = f(&mut rd)?
            }
        }
        let spectral = if zero_empty {
            match rd.byte()? {
                0 => false,
                1 => true,
                _ => return Err("invalid signed space mode"),
            }
        } else {
            spectral
        };
        let spectrum = if spectral {
            if num != 1 {
                return Err("spectral channel conflict");
            }
            Some(Spectrum::read(&mut rd, r.lemmas.len())?)
        } else {
            None
        };
        let extra = if spectral || zero_empty {
            match rd.byte()? {
                0 => false,
                1 => true,
                _ => return Err("invalid auxiliary mode"),
            }
        } else {
            shape
        };
        if zero_empty && !extra && !spectral {
            return Err("absent extra fields");
        }
        let shape = if extra {
            if num != 1 {
                return Err("shape channel conflict");
            }
            Projections::read(&mut rd)?
        } else {
            Projections::default()
        };
        let fields = 26 + num as usize + shape.len() + usize::from(spectral);
        if fields > 29 {
            return Err("channel overlap");
        }
        if w[fields..29].iter().any(|v| v != &[0.; D])
            || sparse == 0 && w[44..].iter().any(|v| v != &[0.; D])
        {
            return Err("absent channel has weight");
        }
        let residual_columns = residual_columns(&w, sparse == 1);
        let mut bias_t = Vec::with_capacity(r.tags.len());
        for _ in &r.tags {
            let mut wt = [0.; D];
            for v in &mut wt[..width] {
                *v = f(&mut rd)?
            }
            bias_t.push(wt);
        }
        let mut heads = Vec::new();
        for j in 0..=num {
            let mut counts = counts;
            if j == num {
                counts[2] = r.tags.len() + 1;
            }
            let src = counts
                .map(|size| Data::read(&mut rd, size, kind))
                .into_iter()
                .collect::<Result<_>>()?;
            let dst = outdims
                .map(|size| Data::read(&mut rd, size, kind))
                .into_iter()
                .collect::<Result<_>>()?;
            heads.push(Head {
                src,
                dst,
                h: Dense::read(&mut rd)?,
                g: Dense::read(&mut rd)?,
            });
        }
        let joint = heads.pop().ok_or("missing joint basis")?;
        let joint_h = Dense::read(&mut rd)?;
        let joint_g = Dense::read(&mut rd)?;
        let links = if sparse == 1 {
            Some(Links::read(
                &mut rd,
                r.lemmas.len(),
                outdims[1] - 1,
                r.tags.len(),
            )?)
        } else {
            None
        };
        let support_log = (0..r.tags.len())
            .map(|t| r.support(t) as f64)
            .sum::<f64>()
            .ln() as f32;
        let band = if extended {
            Some(Box::new(bands::Band::read(&mut rd, r)?))
        } else {
            None
        };
        rd.finish()?;
        Ok(Self {
            band,
            margins: Margins::default(),
            shape,
            zero_empty,
            spectrum,
            lex,
            joint,
            joint_h,
            joint_g,
            flat: flat == 1,
            residual_columns,
            bias_t,
            links,
            support_log,
            roots,
            surfaces,
            heads,
            w,
            bias,
            out,
            limit,
            width,
        })
    }
    pub fn query<'a>(
        &'a self,
        forms: [ContextForm; 3],
        k: usize,
        root_ids: &'a RootIndex,
    ) -> Signal<'a> {
        let left = forms.map(|form| {
            if form.surface == 0 {
                [0; 4]
            } else {
                let [lemma, cluster, role] = form.reading;
                [
                    self.lex[lemma as usize - 1].lex,
                    self.surfaces.get(form.surface as usize - 1),
                    role,
                    cluster,
                ]
            }
        });
        let mut q = [[0.; D]; 3];
        for (j, h) in self.heads.iter().enumerate() {
            q[j] = h.score(h.input(left))
        }
        let x = self.joint.input(left);
        let root = self.joint.score(x);
        let h = self.joint_h.apply(&x);
        let g = self.joint_g.apply(&x);
        let form = std::array::from_fn(|i| h[i].tanh() / (1. + (-g[i]).exp()));
        Signal {
            c: self,
            spectral: self
                .spectrum
                .as_ref()
                .map(|s| s.wave(forms.map(|f| if f.surface == 0 { 0 } else { f.reading[0] }))),
            root_ids,
            q,
            k,
            root,
            form,
            left: forms.map(|form| form.reading),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct RoleSignals {
    support_log1p: f32,
    grammar_log: f32,
    grammar_log_ratio: f32,
    flat_form: f32,
}

impl RoleSignals {
    fn reuse(previous: &[Key], role: usize, compute: impl FnOnce() -> Self) -> Self {
        previous
            .iter()
            .find(|key| !key.conflict && key.t == role)
            .map_or_else(compute, |key| key.role_signals)
    }
}

#[derive(Clone, Copy, Default)]
struct Key {
    l: Option<usize>,
    root: Option<usize>,
    t: usize,
    sf: usize,
    n: f32,
    score: f32,
    conflict: bool,
    role_signals: RoleSignals,
}

impl Key {
    fn family(&self) -> (Option<usize>, Option<usize>) {
        (self.l, if self.l.is_some() { None } else { self.root })
    }
}

#[derive(Clone, Copy)]
struct Family {
    first: usize,
    count: usize,
    high: f32,
    highest: f32,
}

// Task zero projects the first four ids only. The fifth id (role)
// and the surface-dependent endings must remain per reading.
#[derive(Clone, Copy)]
struct SharedColumns {
    logs: [f32; 3],
    primary: f32,
    spectrum: f32,
}

// Task one uses the existing vector cache only on multi-head packages.
// The single head reuses that stack space for family-invariant scalars.
enum HeadMemo<'a> {
    Single(&'a mut [Option<SharedColumns>; DEPTH]),
    Other(&'a mut [Option<V>; DEPTH]),
}

fn with_head_memo<T>(heads: usize, use_memo: impl FnOnce(&mut HeadMemo<'_>) -> T) -> T {
    if heads == 1 {
        use_memo(&mut HeadMemo::Single(&mut [None; DEPTH]))
    } else {
        use_memo(&mut HeadMemo::Other(&mut [None; DEPTH]))
    }
}

struct Reading<'a, 'r> {
    r: &'a Relations<'r>,
    ctx: &'a Context,
    key: Key,
    keys: &'a [Key],
    family: Family,
}

fn families<const N: usize>(keys: &[Key]) -> [Family; N] {
    let mut order: [usize; N] = std::array::from_fn(|i| i);
    let order = &mut order[..keys.len()];
    order.sort_unstable_by_key(|&i| (keys[i].family(), i));
    let empty = Family {
        first: 0,
        count: 0,
        high: f32::NEG_INFINITY,
        highest: f32::NEG_INFINITY,
    };
    let mut result = [empty; N];
    for members in order.chunk_by(|&a, &b| keys[a].family() == keys[b].family()) {
        let first = members[0];
        let mut family = Family { first, ..empty };
        // An unknown lemma shares only the memo slot of its own root.
        // Its readings have no known-lemma comparison features.
        if keys[first].l.is_some() {
            for &i in members {
                let key = keys[i];
                if !key.conflict {
                    family.count += 1;
                    family.high = family.high.max(key.score);
                    family.highest = family.highest.max(key.n);
                }
            }
        }
        for &i in members {
            result[i] = family;
        }
    }
    result
}

#[derive(Default)]
pub(super) struct Summary(Vec<(String, Scaling)>);
#[derive(Clone, Copy, Debug)]
struct Scaling {
    base: f32,
    adjusted: f32,
}
impl Scaling {
    fn new(base: f32, floor: f32, desired: f64) -> Self {
        debug_assert!(base > floor && floor >= 0.);
        let adjusted = (desired as f32)
            .min(f32::MAX)
            .max(floor.next_up())
            .max(f32::from_bits(base.to_bits().min(2)));
        Self { base, adjusted }
    }
    fn map(self, x: f32) -> f32 {
        if x == 0. || self.base == self.adjusted {
            return x;
        }
        if x == self.base {
            return self.adjusted;
        }
        // Index pruning takes place on the unmodified scores. f32 rounding
        // may coalesce two different readings. Do not invent a lexical tie.
        let y = ((x as f64) * (self.adjusted as f64) / (self.base as f64)) as f32;
        debug_assert!(x < self.base);
        y.min(self.adjusted.next_down()).max(f32::from_bits(1))
    }
}
// The bounded preview pool keeps one reading per spelling in its original order.
pub(super) struct Adjustments {
    count: usize,
    by_position: [Option<Scaling>; DEPTH + 4],
}

impl Adjustments {
    fn new(count: usize) -> Self {
        Self {
            count,
            by_position: [None; DEPTH + 4],
        }
    }

    pub(super) fn apply_preview(&self, best: &mut [Hypothesis]) {
        debug_assert!(best.len() >= self.count);
        for (h, entry) in best.iter_mut().zip(&self.by_position[..self.count]) {
            if let Some(scale) = entry {
                debug_assert_eq!(h.score.to_bits(), scale.base.to_bits());
                h.score = scale.adjusted;
            }
        }
    }

    pub(super) fn summary(&self, best: &[Hypothesis]) -> Summary {
        debug_assert!(best.len() >= self.count);
        let mut shifts = Vec::with_capacity(self.count);
        for (h, entry) in best.iter().zip(&self.by_position[..self.count]) {
            if let Some(scale) = entry {
                debug_assert_eq!(h.score.to_bits(), scale.base.to_bits());
                shifts.push((h.surface.clone(), *scale));
            }
        }
        Summary::new(shifts)
    }
}

impl Summary {
    fn new(mut shifts: Vec<(String, Scaling)>) -> Self {
        if DEPTH > 12 {
            shifts.sort_by(|a, b| a.0.cmp(&b.0));
        }
        Self(shifts)
    }

    pub fn apply(&self, text: &str, x: f32) -> f32 {
        let shift = if DEPTH > 12 {
            let i = self.0.partition_point(|(word, _)| word.as_str() < text);
            self.0.get(i).filter(|(word, _)| word.as_str() == text)
        } else {
            self.0.iter().find(|f| f.0 == text)
        };
        shift.map_or(x, |f| f.1.map(x))
    }
}
fn active_len(best: &[Hypothesis], depth: usize) -> (usize, f32) {
    let threshold = best.get(depth).map_or(0., |h| h.score);
    (
        best.iter()
            .take(depth)
            .take_while(|h| h.score > threshold)
            .count(),
        threshold,
    )
}
// Preserve the total score of the competing group and the ordering of its
// residual logits in exact arithmetic. Only contract if the lower candidate
// would cross the best excluded spelling. Round once, outside the group sum.
fn normalized<const N: usize>(keys: &[Key], delta: &[f32; N], floor: f32) -> [f64; N] {
    let mut scores = [0.; N];
    let mut raw = [0.; N];
    let mut count = 0_u32;
    let mut total = 0.;
    let mut sum = 0.;
    let mut smallest = f64::INFINITY;
    for (i, key) in keys.iter().enumerate() {
        scores[i] = key.score as f64;
        if key.conflict {
            continue;
        }
        count += 1;
        total += scores[i];
        raw[i] = scores[i] * (delta[i] as f64).exp();
        smallest = smallest.min(raw[i]);
        sum += raw[i];
    }
    if count < 2 {
        return scores;
    }
    let n = f64::from(count);
    let cut = floor as f64;
    let ordinary = total / sum;
    if smallest * ordinary > cut {
        for (i, key) in keys.iter().enumerate() {
            if !key.conflict {
                scores[i] = raw[i] * ordinary
            }
        }
    } else {
        let denom: f64 = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| !key.conflict)
            .map(|(i, _)| raw[i] - smallest)
            .sum();
        if denom == 0. {
            return scores;
        }
        let slope = (total - n * cut) / denom;
        for (i, key) in keys.iter().enumerate() {
            if !key.conflict {
                scores[i] = cut + (raw[i] - smallest) * slope
            }
        }
    }
    scores
}
fn slot_evidence(
    tags: &[&str],
    role: usize,
    slots: impl Iterator<Item = (usize, u32)>,
) -> (u32, u64) {
    let part = tags[role].as_bytes()[0];
    let mut support = 0;
    let mut mass = 0;
    for (slot, count) in slots {
        if slot == role {
            support = count;
        }
        if tags[slot].as_bytes()[0] == part {
            mass += u64::from(count);
        }
    }
    (support, mass)
}

impl Signal<'_> {
    #[cfg(test)]
    pub(super) fn set_prefix_length(&mut self, k: usize) {
        self.k = k;
    }

    fn signals_for_role(&self, r: &Relations<'_>, ctx: &Context, role: usize) -> RoleSignals {
        let support = r.support(role);
        let grammar_log = ctx.grammar[role].max(1e-25).ln();
        let flat_form = if self.c.flat {
            role_dot(&self.form, &self.c.joint.dst[4], role + 1, &[1.; D])
        } else {
            0.0
        };
        RoleSignals {
            support_log1p: support.ln_1p(),
            grammar_log,
            grammar_log_ratio: grammar_log + self.c.support_log - support.max(1.).ln(),
            flat_form,
        }
    }

    pub(super) fn compete(
        &self,
        r: &Relations<'_>,
        ctx: &Context,
        best: &[Hypothesis],
        affected: impl Fn(&str) -> bool,
    ) -> Adjustments {
        let mut core = self.head_compete(r, ctx, best);
        self.exchange(r, ctx, best, &mut core, affected);
        core
    }

    fn head_compete(&self, r: &Relations<'_>, ctx: &Context, best: &[Hypothesis]) -> Adjustments {
        let (n, floor) = active_len(best, DEPTH);
        if n < 2 {
            return Adjustments::new(0);
        }
        let mut keys = [Key::default(); DEPTH];
        // The relation reader admits at most 512 roles. The index is
        // one-based so zero can mark an entry with no eligible reading.
        let mut role_slots = [0_u8; 512];
        for (i, h) in best.iter().take(n).enumerate() {
            let role = h.meta.1;
            let role_signals = if h.lemma_tie {
                RoleSignals::default()
            } else if DEPTH == 12 {
                RoleSignals::reuse(&keys[..i], role, || self.signals_for_role(r, ctx, role))
            } else {
                let slot = &mut role_slots[role];
                if *slot == 0 {
                    *slot = (i + 1) as u8;
                    self.signals_for_role(r, ctx, role)
                } else {
                    keys[usize::from(*slot) - 1].role_signals
                }
            };
            let q = &mut keys[i];
            q.l = h.meta.0;
            q.t = role;
            q.root = h.meta.2;
            q.sf = h.surface.len() / 2;
            q.score = h.score;
            q.conflict = h.lemma_tie;
            q.role_signals = role_signals;
            let published = match h.seen_at {
                Some(index) => Some(r.forms.at(index.get() as usize - 1)),
                None => r.form(&h.surface),
            };
            debug_assert!(published.is_none_or(|w| w.spelling() == h.surface.as_bytes()));
            q.n = published.map_or(0., |w| r.readings(w).map(|(_, _, n)| n as f32).sum());
        }
        let families = families::<DEPTH>(&keys[..n]);
        let mut joint_cache = [None; DEPTH];
        let mut delta = [0.; DEPTH];
        let empty = self.c.zero_empty && self.left.iter().all(|l| l[0] == 0);
        let mut cues = [None; DEPTH];
        let mut links = self
            .c
            .links
            .as_ref()
            .map(|links| links.query(self.left[0].map(|id| id as usize)));
        with_head_memo(self.c.heads.len(), |memo| {
            for (i, key) in keys[..n].iter().enumerate() {
                if !key.conflict {
                    let family = families[i];
                    delta[i] = self.residue(
                        Reading {
                            r,
                            ctx,
                            key: *key,
                            keys: &keys[..n],
                            family,
                        },
                        memo,
                        &mut joint_cache[family.first],
                        links.as_mut(),
                        &mut cues[i],
                        if empty {
                            [0.; 2]
                        } else {
                            self.c.shape.values(
                                &best[i].surface,
                                &best[i].lemma,
                                &self.root,
                                &self.form,
                            )
                        },
                    );
                }
            }
        });
        let next = normalized(&keys[..n], &delta, floor);
        let mut shifts = Adjustments::new(n);
        for (i, key) in keys[..n].iter().enumerate() {
            if !key.conflict {
                shifts.by_position[i] = Some(Scaling::new(key.score, floor, next[i]));
            }
        }
        let policy = self.c.margins;
        if policy.first > 0.0 {
            let mut before = [0.; DEPTH];
            let mut after = [0.; DEPTH];
            for (i, key) in keys[..n].iter().enumerate() {
                before[i] = key.score;
                after[i] = shifts.by_position[i].map_or(key.score, |s| s.adjusted);
            }
            let blocked = policy.keep_previous(&before[..n], &after[..n]);
            if !policy.utility {
                return if blocked { Adjustments::new(0) } else { shifts };
            }
            let visible = best.len().min(DEPTH);
            for i in n..visible {
                before[i] = best[i].score;
                after[i] = best[i].score;
            }
            if policy.cohort != Cohort::Off
                && unsupported_winner(&before[..visible], &after[..visible], &cues[..visible])
            {
                return Adjustments::new(0);
            }
            if blocked
                || !useful_change(
                    &before[..visible],
                    &after[..visible],
                    &cues[..visible],
                    policy.support,
                )
            {
                if policy.cohort != Cohort::Off {
                    let review = Review {
                        before: &before[..visible],
                        cues: &cues[..visible],
                        keys: &keys[..n],
                        delta: &delta,
                        policy,
                        floor,
                    };
                    if let Some(adjusted) = review.retry(&after[..visible]) {
                        return adjusted;
                    }
                }
                return Adjustments::new(0);
            }
        }
        shifts
    }
    fn residue(
        &self,
        Reading {
            r,
            ctx,
            key,
            keys,
            family,
        }: Reading<'_, '_>,
        memo: &mut HeadMemo<'_>,
        cached: &mut Option<(f32, V)>,
        links: Option<&mut LinkQuery<'_>>,
        cue: &mut Option<[f32; 3]>,
        endings: [f32; 2],
    ) -> f32 {
        let Key {
            l,
            root,
            t,
            sf,
            n: nf,
            score,
            role_signals,
            ..
        } = key;
        let high = score.max(family.high);
        let highest = nf.max(family.highest);
        let c = self.c;
        let left = &self.left;
        let a = match l {
            Some(i) => c.lex[i],
            None => {
                let row = self
                    .root_ids
                    .unseen_row(root.expect("unseen form projection"));
                c.roots[row].into_atom()
            }
        };
        let cl = l.map_or(0, |i| r.lemmas.cluster(i));
        let (bind, pc) = l.map_or((0, 0), |i| slot_evidence(&r.tags, t, r.slot_counts(i)));
        let bind = bind as f32;
        let pc = pc as f32;
        let nt = a.nt as f32;
        let n = a.n as f32;
        let ids = [
            a.lex as usize,
            cl,
            a.root.shape[0] as usize,
            a.root.shape[1] as usize,
            t + 1,
        ];
        let mut fields = [0., endings[0], endings[1]];
        let logs = || [n.ln_1p(), nt.ln_1p(), (family.count.max(1) as f32).ln()];
        let [u, nt_log, family_log] = match memo {
            HeadMemo::Single(slots) => {
                let columns = slots[family.first].get_or_insert_with(|| SharedColumns {
                    logs: logs(),
                    primary: c.heads[0].dot(0, &self.q[0], ids, &mut None),
                    spectrum: self.spectral.as_ref().map_or(0., |w| w.score(l)),
                });
                fields[0] = columns.primary;
                if self.spectral.is_some() {
                    // A missing lexical cue can still name a known spectral
                    // row. The shape-only empty gate does not clear this slot.
                    fields[1 + c.shape.len()] = columns.spectrum;
                }
                columns.logs
            }
            HeadMemo::Other(slots) => {
                debug_assert!(self.spectral.is_none());
                for (i, head) in c.heads.iter().enumerate() {
                    fields[i] = head.dot(i, &self.q[i], ids, &mut slots[family.first]);
                }
                logs()
            }
        };
        let qb = a.root.bank.saturating_sub(1) as f32 / 48.;
        let ll = a.root.len as f32;
        let k = self.k as f32;
        let more = sf.saturating_sub(self.k);
        let s = sf as f32;
        let mut x = [
            u,
            role_signals.support_log1p,
            bind.ln_1p(),
            (n == 0.) as u8 as f32,
            (bind == 0.) as u8 as f32,
            (cl != 0) as u8 as f32,
            s,
            ll,
            (s == ll) as u8 as f32,
            (s - 10.).max(0.),
            (6. - s).max(0.),
            qb,
            if n == 0. { qb } else { 0. },
            qb / (1. + u),
            (a.root.bank != 0) as u8 as f32,
            k,
            more.min(12) as f32,
            (more == 1) as u8 as f32,
            (more == 2) as u8 as f32,
            (k / ll.max(1.)).min(2.),
            nt_log,
            n / (n + nt + 0.01),
            n.min(4.) - bind.min(4.),
            (n - pc).max(0.).ln_1p(),
            nf.ln_1p(),
            (nf == 0.) as u8 as f32,
            fields[0],
            fields[1],
            fields[2],
            (score.max(1e-25) / high.max(1e-25)).ln(),
            family_log,
            (highest > nf) as u8 as f32,
            score.max(1e-25).ln(),
            keys.len().min(12) as f32,
            (score.max(1e-25) / keys[0].score.max(1e-25)).ln(),
            role_signals.grammar_log,
            r.lift(ctx, Mode::Field, t, cl).max(1e-25).ln(),
            role_signals.grammar_log_ratio,
            left.iter().filter(|x| x[0] != 0).count() as f32,
            l.is_some_and(|id| id + 1 == left[0][0] as usize) as u8 as f32,
            l.is_some_and(|id| id + 1 == left[1][0] as usize) as u8 as f32,
            l.is_some_and(|id| id + 1 == left[2][0] as usize) as u8 as f32,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
        ];
        let (val, modulator) = cached.get_or_insert_with(|| {
            let z = c.joint.project(ids);
            let coef = if c.flat {
                [1.; D]
            } else {
                z.map(|a| 1. + a.tanh())
            };
            (ordered_dot(&self.root, &z), coef)
        });
        x[42] = *val;
        x[43] = if c.flat {
            role_signals.flat_form
        } else {
            role_dot(&self.form, &c.joint.dst[4], t + 1, modulator)
        };
        if let Some(links) = links {
            x[44..].copy_from_slice(&links.values([l.map_or(0, |i| i + 1), cl, t + 1]));
        }
        *cue = Some([x[42], x[43], x[26]]);
        let mut h = residual_affine(&c.w, &x, c.bias, c.width, c.residual_columns);
        for (v, w) in h.iter_mut().zip(c.bias_t[t]) {
            *v += w
        }
        let mut z = 0.;
        for (i, &value) in h[..c.width].iter().enumerate() {
            z += c.out[i] * value.tanh()
        }
        c.limit * (z / c.limit).tanh()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_ids_match_ordered_count_across_block_boundaries() {
        let count = 132;
        let mut ids = SurfaceIds::new(count);
        let mut expected = Vec::new();
        let mut frequent = 0;
        for i in 0..count {
            let support = match i {
                0 | 31 | 32 | 64 | 95 | 129 => 24,
                29 | 131 => 25,
                4 | 30 | 63 => 23,
                _ => 1,
            };
            ids.push(i, support);
            if support >= 24 {
                frequent += 1;
                expected.push(frequent);
            } else {
                expected.push(0);
            }
        }
        assert_eq!(ids.count(), frequent);
        assert!((0..count).map(|i| ids.get(i)).eq(expected));
        assert_eq!(std::mem::size_of::<SurfaceBlock>(), 8);

        let mut empty = SurfaceIds::new(1);
        empty.push(0, 23);
        assert_eq!(empty.count(), 0);
        assert_eq!(empty.get(0), 0);
    }

    #[test]
    fn compact_roots_keep_shape_bank_length_and_zero_counts() {
        let word = "ёж";
        let a = RootAtom::new(word, 254).into_atom();
        assert_eq!(a.root.shape, shape(word));
        assert_eq!(a.root.bank, 254);
        assert_eq!(a.root.len, 2);
        assert_eq!((a.n, a.lex, a.nt), (0, 0, 0));
        assert_eq!(std::mem::size_of::<RootAtom>(), 6);
        assert_eq!(std::mem::size_of::<Atom>(), 16);
    }

    #[test]
    fn role_signals_reuse_only_an_eligible_match() {
        let signals = RoleSignals {
            support_log1p: 0.25,
            grammar_log: -1.0,
            grammar_log_ratio: -0.5,
            flat_form: -0.0,
        };
        let previous = [
            Key {
                t: 3,
                conflict: true,
                ..Key::default()
            },
            Key {
                t: 7,
                ..Key::default()
            },
            Key {
                t: 3,
                role_signals: signals,
                ..Key::default()
            },
        ];
        let found = RoleSignals::reuse(&previous, 3, || panic!("existing role"));
        assert_eq!(
            [
                found.support_log1p,
                found.grammar_log,
                found.grammar_log_ratio,
                found.flat_form,
            ]
            .map(f32::to_bits),
            [0.25_f32, -1.0, -0.5, -0.0].map(f32::to_bits)
        );
        assert_eq!(
            RoleSignals::reuse(&previous, 4, || signals)
                .flat_form
                .to_bits(),
            (-0.0_f32).to_bits()
        );
    }

    #[test]
    fn role_dot_matches_separate_add_modulate_and_dot_for_both_table_types() {
        let float = Data::F(vec![
            [0.0; D],
            std::array::from_fn(|i| (i as f32 - 7.0) / 5.0),
        ]);
        let quantized = Data::Q(
            std::array::from_fn(|i| (i as f32 + 1.0) / 32.0),
            vec![[0; D], std::array::from_fn(|i| i as i8 - 13)],
        );
        let query = std::array::from_fn(|i| (i as f32 + 0.25) / 13.0 - 1.0);
        for table in [&float, &quantized] {
            for id in 0..2 {
                for gain in [[1.0; D], std::array::from_fn(|i| i as f32 / 10.0)] {
                    let mut row = [0.0; D];
                    table.add(id, &mut row);
                    for i in 0..D {
                        row[i] *= gain[i];
                    }
                    assert_eq!(
                        role_dot(&query, table, id, &gain).to_bits(),
                        ordered_dot(&query, &row).to_bits()
                    );
                }
            }
        }
    }

    #[test]
    fn cutoff_ties_are_invisible_to_competing_roots() {
        for depth in [12, 24, 32, 64] {
            let mut v = (0..depth + 2)
                .map(|i| {
                    Hypothesis::new(
                        i.to_string(),
                        "rb".into(),
                        "X",
                        if i < depth - 2 { 3. } else { 1. },
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(active_len(&v, depth), (depth - 2, 1.));
            v.swap(depth - 1, depth);
            assert_eq!(active_len(&v, depth), (depth - 2, 1.));
            assert_eq!(active_len(&v[..depth], depth), (depth, 0.));
            v[depth - 1].score = 2.;
            v[depth - 2].score = 2.;
            assert_eq!(active_len(&v, depth), (depth, 1.));
        }
    }

    #[test]
    fn positional_preview_matches_the_spelling_lookup() {
        let count = DEPTH - 1;
        let mut best: Vec<_> = (0..=DEPTH)
            .map(|i| {
                let mut h = Hypothesis::new(
                    format!("word{:02}", DEPTH - i),
                    "lemma".into(),
                    "X",
                    (DEPTH + 1 - i) as f32,
                );
                h.lemma_tie = i % 4 == 2;
                h
            })
            .collect();
        let mut indexed = Adjustments::new(count);
        let mut legacy = Vec::new();
        for (i, h) in best[..count].iter().enumerate() {
            if !h.lemma_tie {
                let factor = if i % 2 == 0 { 0.75 } else { 1.25 };
                let scale = Scaling::new(h.score, 0., f64::from(h.score) * factor);
                indexed.by_position[i] = Some(scale);
                legacy.push((h.surface.clone(), scale));
            }
        }
        let legacy = Summary::new(legacy);
        let wanted: Vec<_> = best
            .iter()
            .map(|h| legacy.apply(&h.surface, h.score).to_bits())
            .collect();
        assert_ne!(wanted[0], best[0].score.to_bits());
        assert_eq!(wanted[2], best[2].score.to_bits());
        assert_eq!(wanted[count], best[count].score.to_bits());
        indexed.apply_preview(&mut best);
        let actual: Vec<_> = best.iter().map(|h| h.score.to_bits()).collect();
        assert_eq!(actual, wanted);
    }

    #[test]
    fn spelling_summary_keeps_deep_and_weaker_readings() {
        let mut best: Vec<_> = (0..DEPTH)
            .map(|i| {
                Hypothesis::new(
                    format!("word{:02}", DEPTH - i),
                    "lemma".into(),
                    "X",
                    (DEPTH - i) as f32,
                )
            })
            .collect();
        let last = DEPTH - 1;
        let spelling = best[last].surface.clone();
        let score = best[last].score;
        let weaker = score.next_down();
        let scale = Scaling::new(score, 0., 0.625);
        let mut indexed = Adjustments::new(DEPTH);
        indexed.by_position[last] = Some(scale);
        let summary = indexed.summary(&best);
        indexed.apply_preview(&mut best);
        best.truncate(12);
        if DEPTH > 12 {
            assert!(best.iter().all(|h| h.surface != spelling));
        }
        assert_eq!(
            summary.apply(&spelling, score).to_bits(),
            scale.adjusted.to_bits()
        );
        let mapped = summary.apply(&spelling, weaker);
        assert_eq!(mapped.to_bits(), scale.map(weaker).to_bits());
        assert!(mapped < scale.adjusted);
    }

    #[test]
    fn shared_family_statistics_match_the_ordered_scan_at_every_depth() {
        let keys: [Key; 64] = std::array::from_fn(|i| Key {
            l: (i % 5 != 0).then_some(i % 2),
            root: Some(i % 3),
            score: (65 - i) as f32 / 64.0,
            n: (i % 13) as f32,
            conflict: i % 11 == 0,
            ..Key::default()
        });
        for depth in [12, 24, 32, 64] {
            let active = &keys[..depth];
            let stats = families::<64>(active);
            for (i, key) in active.iter().enumerate() {
                let first = active[..i]
                    .iter()
                    .position(|k| k.l == key.l && (k.l.is_some() || k.root == key.root))
                    .unwrap_or(i);
                let mut high = key.score;
                let mut highest = key.n;
                let mut count = 0;
                if key.l.is_some() {
                    for peer in active.iter().filter(|p| !p.conflict && p.l == key.l) {
                        high = high.max(peer.score);
                        highest = highest.max(peer.n);
                        count += 1;
                    }
                }
                let family = stats[i];
                assert_eq!((family.first, family.count), (first, count));
                assert_eq!(key.score.max(family.high).to_bits(), high.to_bits());
                assert_eq!(key.n.max(family.highest).to_bits(), highest.to_bits());
            }
        }
        assert!(families::<64>(&keys).iter().any(|family| family.count > 12));
    }

    #[test]
    fn wide_normalization_keeps_mass_and_the_excluded_floor() {
        let keys: [Key; 64] = std::array::from_fn(|i| Key {
            score: 2.0 - i as f32 / 128.0,
            conflict: i % 9 == 0,
            ..Key::default()
        });
        let delta: [f32; 64] = std::array::from_fn(|i| (i as f32 - 24.0) / 18.0);
        let floor = 1.5;
        let next = normalized(&keys, &delta, floor);
        let total: f64 = keys.iter().map(|k| f64::from(k.score)).sum();
        assert!((next.iter().sum::<f64>() - total).abs() < 1e-10);
        for (k, adjusted) in keys.iter().zip(next) {
            if k.conflict {
                assert_eq!(adjusted, f64::from(k.score));
            } else {
                assert!(adjusted >= f64::from(floor));
                assert!(Scaling::new(k.score, floor, adjusted).map(k.score) > floor);
            }
        }
    }

    #[test]
    fn scaling_preserves_first_matching_spelling_after_lookup_reordering() {
        let summary = Summary::new(vec![
            ("в".into(), Scaling::new(1.0, 0.0, 0.75)),
            ("б".into(), Scaling::new(1.0, 0.0, 1.25)),
            ("а".into(), Scaling::new(1.0, 0.0, 0.5)),
            ("б".into(), Scaling::new(1.0, 0.0, 0.25)),
        ]);
        assert_eq!(summary.apply("б", 1.0), 1.25);
        assert_eq!(summary.apply("а", 1.0), 0.5);
        assert_eq!(summary.apply("г", 0.75), 0.75);
    }
    #[test]
    fn unequal_readings_stay_unequal_at_the_top() {
        let a = f32::from_bits(0x3f400002);
        let b = a.next_up();
        assert_eq!(a * 1.5, b * 1.5);
        let s = Scaling {
            base: b,
            adjusted: b * 1.5,
        };
        assert!(s.map(a) < s.map(b));
        assert_eq!(s.map(b), s.adjusted);
    }
    #[test]
    fn signed_residue_preserves_zero_positive_support_and_threshold() {
        for base in [
            1,
            2,
            3,
            7,
            0x100,
            0x7f_ffff,
            0x80_0000,
            0x1200_001a,
            0x3f80_0000,
            0x6699_0114,
        ] {
            let x = f32::from_bits(base);
            for floor in [0., x.next_down(), x * 0.25] {
                for delta in [-8.0_f64, -2., 0., 1., 8.] {
                    let a = Scaling::new(x, floor, (x as f64) * delta.exp());
                    assert!(a.map(x) > floor && a.map(x).is_finite());
                    assert!(a.map(x.next_down()) < a.map(x));
                    if base > 1 {
                        assert!(a.map(x.next_down()) > 0.)
                    }
                    if delta == 0. {
                        assert_eq!(a.map(x), x);
                        assert_eq!(a.map(x.next_down()), x.next_down())
                    }
                    assert_eq!(a.map(0.), 0.);
                }
            }
        }
    }

    #[test]
    fn shifts_conserve_mass_without_excluding_an_outsider_or_neutral_reading() {
        let mut keys = [Key {
            score: 0.98,
            ..Key::default()
        }; 4];
        keys[0].score = 1.;
        keys[1].score = 0.99;
        keys[2].conflict = true;
        keys[3].score = 0.97;
        let mut d = [0.; 12];
        d[0] = -0.7;
        d[1] = 0.1;
        d[2] = 6.;
        d[3] = 0.;
        let total: f64 = keys.iter().map(|k| k.score as f64).sum();
        for floor in [0., 0.95] {
            let u = normalized(&keys, &d, floor);
            assert!((u.iter().sum::<f64>() - total).abs() < 1e-12);
            assert_eq!(u[2], keys[2].score as f64);
            assert!(u[1] > u[3] && u[3] > u[0] && u[0] >= floor as f64);
            assert!(u[1] < 2. * 0.95);
            let d2 = d.map(|x| x + 1.);
            let v = normalized(&keys, &d2, floor);
            for i in 0..4 {
                assert!((v[i] - u[i]).abs() < 1e-6)
            }
            let z = normalized(&keys, &[0.; 12], floor);
            for i in 0..4 {
                assert_eq!(z[i] as f32, keys[i].score)
            }
            keys.swap(0, 1);
            d.swap(0, 1);
            let x = normalized(&keys, &d, floor);
            assert_eq!(x[0] as f32, u[1] as f32);
            assert_eq!(x[1] as f32, u[0] as f32);
            keys.swap(0, 1);
            d.swap(0, 1);
        }
    }
}
#[cfg(test)]
mod lanes_test {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn dense_wire_rows_preserve_bias_first_order_and_signed_zero() {
        let mut input: [f32; CONTEXT_INPUTS] = std::array::from_fn(|i| (i as f32 - 40.0) / 8.0);
        input[0] = 1.0 / 16_777_216.0;
        input[1] = -1.0;
        let mut weights: [[f32; CONTEXT_INPUTS]; D] = std::array::from_fn(|lane| {
            std::array::from_fn(|i| ((i * 13 + lane * 7) % 31) as f32 / 32.0 - 0.5)
        });
        weights[0].fill(0.0);
        weights[0][0] = 1.0;
        weights[0][1] = 1.0;
        weights[1] = input.map(|value| if value.is_sign_negative() { 0.0 } else { -0.0 });
        let mut bias: V = std::array::from_fn(|lane| lane as f32 / 8.0);
        bias[0] = 1.0;
        assert_ne!((input[0] + input[1]) + bias[0], 0.0);
        bias[1] = -0.0;

        let mut package = b"LAYHINT2\x0aru-slot-v1".to_vec();
        for value in weights.iter().flatten().copied().chain(bias) {
            package.extend_from_slice(&value.to_le_bytes());
        }
        let checksum = Sha256::digest(&package);
        package.extend_from_slice(&checksum);
        let mut reader = Reader::package(&package, b"LAYHINT2").unwrap();
        let dense = Dense::read(&mut reader).unwrap();
        reader.finish().unwrap();

        let mut want = bias;
        for (sum, row) in want.iter_mut().zip(weights) {
            for (weight, value) in row.into_iter().zip(input) {
                *sum += weight * value;
            }
        }
        assert_eq!(want[0].to_bits(), 0.0_f32.to_bits());
        assert_eq!(want[1].to_bits(), (-0.0_f32).to_bits());
        assert_eq!(
            dense.apply(&input).map(f32::to_bits),
            want.map(f32::to_bits)
        );
    }

    #[test]
    fn residual_affine_keeps_full_and_padded_widths() {
        const FEATURES: usize = 35;
        let input: [f32; FEATURES] = std::array::from_fn(|i| (i as f32 - 12.0) / 7.0);
        for width in [1, 7, D] {
            let mut weights = [[0.0; D]; FEATURES];
            for (i, column) in weights.iter_mut().enumerate() {
                for (lane, weight) in column[..width].iter_mut().enumerate() {
                    *weight = ((lane * 19 + i * 7) % 23) as f32 / 21.0 - 0.5;
                }
            }
            let mut bias = [0.0; D];
            bias[..width].fill(-0.3);
            let mut want = bias;
            for lane in 0..D {
                for (column, value) in weights.iter().zip(input) {
                    want[lane] += column[lane] * value;
                }
            }
            assert_eq!(
                affine(&weights, &input, bias).map(f32::to_bits),
                want.map(f32::to_bits)
            );
        }
    }

    #[test]
    fn residual_width16_matches_all_columns_for_every_reader_width() {
        for width in 1..=D {
            for sparse in [false, true] {
                let mut weights = [[0.; D]; 52];
                let mut input = [0.; 52];
                for i in 0..if sparse { 52 } else { 44 } {
                    input[i] = (i as f32 - 24.) / 13.;
                    for (lane, weight) in weights[i][..width].iter_mut().enumerate() {
                        *weight = ((17 * i + lane * 7) % 29) as f32 / 37. - 0.4;
                    }
                }
                let mut bias = [0.; D];
                bias[..width].fill(-0.2);
                let end = residual_columns(&weights, sparse);
                assert_eq!(end, if sparse { 52 } else { 45 });
                let expected = affine(&weights, &input, bias);
                let got = residual_affine(&weights, &input, bias, width, end);
                assert_eq!(got.map(f32::to_bits), expected.map(f32::to_bits));
            }
        }
    }

    #[test]
    fn disabled_columns_preserve_negative_zero_and_bias_first_rounding() {
        let mut weights = [[-0.; D]; 52];
        let mut input = [0.; 52];
        let mut bias = [-0.; D];
        bias[1] = 1.;
        input[0] = 1. / 16_777_216.;
        input[1] = 1.;
        weights[0][1] = 1.;
        weights[1][1] = -1.;
        for (first, last, expected, end) in [
            (-0., -0., -0.0_f32, 52),
            (-0., 0., 0., 52),
            (0., -0., 0., 45),
        ] {
            weights[44] = [first; D];
            weights[51] = [last; D];
            assert_eq!(residual_columns(&weights, false), end);
            let got = residual_affine(&weights, &input, bias, 16, end);
            let reference = affine(&weights, &input, bias);
            assert_eq!(got[0].to_bits(), expected.to_bits());
            assert_eq!(got[1].to_bits(), 0.0_f32.to_bits());
            for lane in 0..16 {
                assert_eq!(got[lane].to_bits(), reference[lane].to_bits());
            }
        }
    }

    #[test]
    fn head_dot_keeps_ordered_cancellation_and_zero_signs() {
        let mut cancellation = [0.0; D];
        cancellation[..3].copy_from_slice(&[16_777_216.0, 1.0, -16_777_216.0]);
        let weights = [1.0; D];
        for input in [cancellation, [-0.0; D], [0.0; D]] {
            let want: f32 = (0..D).map(|i| input[i] * weights[i]).sum();
            assert_eq!(ordered_dot(&input, &weights).to_bits(), want.to_bits());
        }
    }

    #[test]
    fn slot_support_and_part_mass_use_the_same_source_counts() {
        let tags = ["N.Nom", "V.Inf", "N.Acc", "A.Nom", "N.Gen", "I"];
        let entries = [(0, 2), (1, 105), (2, 17), (3, 43)];
        assert_eq!(slot_evidence(&tags, 2, entries.into_iter()), (17, 19));
        assert_eq!(slot_evidence(&tags, 4, entries.into_iter()), (0, 19));
        assert_eq!(slot_evidence(&tags, 1, entries.into_iter()), (105, 105));
        assert_eq!(slot_evidence(&tags, 5, entries.into_iter()), (0, 0));
    }
}

#[cfg(test)]
mod surface_proof {
    use super::super::tests::{forms, relations_encoded, seal};
    use super::super::{PersonalHistory, Predictor};
    use super::*;

    fn hint(m: &Morphology<'_>, r: &Relations<'_>, rank: u32, banks: &[u8]) -> Vec<u8> {
        let mut p = b"LAYHINT3".to_vec();
        p.push(10);
        p.extend(b"ru-slot-v1");
        p.extend(m.snapshot);
        p.extend(r.snapshot);
        p.extend_from_slice(banks);
        p.extend([0, 1, 0, 1, 0]);
        p.extend(4f32.to_le_bytes());
        p.extend([0; 4 * (52 + 1 + 1 + 3)]);
        for (ix, count) in [3, rank + 1, 4, 2, 3, 2, 1156, 1156, 4]
            .into_iter()
            .enumerate()
        {
            p.extend(count.to_le_bytes());
            let start = p.len();
            p.resize(start + count as usize * D * 4, 0);
            if ix < 4 && count > 1 {
                let k = start + (D + ix) * 4;
                p[k..k + 4].copy_from_slice(&1f32.to_le_bytes());
            }
        }
        let start = p.len();
        p.resize(start + 4 * 4 * D * (CONTEXT_INPUTS + 1), 0);
        for ix in 0..4 {
            let k = start + (ix * CONTEXT_INPUTS + ix) * 4;
            p[k..k + 4].copy_from_slice(&1f32.to_le_bytes());
        }
        seal(&mut p);
        p
    }

    // Two pairs of roots agree on step zero across a different stem split.
    // Their second steps have distinct spellings and retain the original root.
    fn alias_forms(repeat: bool) -> Vec<u8> {
        fn text(b: &mut Vec<u8>, s: &str) {
            b.push(s.len() as u8);
            b.extend(s.as_bytes());
        }
        let mut b = b"LAYFORM2".to_vec();
        text(&mut b, "ru-slot-v1");
        b.extend(2u32.to_le_bytes());
        for label in ["V.Inf", "V.Pres.Plur.1"] {
            text(&mut b, label);
        }
        b.extend(4u32.to_le_bytes());
        for (prefix, suffix, role) in [
            ("", "ать", 0u16),
            ("", "аем", 1),
            ("", "ть", 0),
            ("по", "ем", 1),
        ] {
            text(&mut b, prefix);
            text(&mut b, suffix);
            b.extend(role.to_le_bytes());
        }
        let classes = if repeat { 2u32 } else { 1 };
        b.extend(classes.to_le_bytes());
        for (count, op) in [(3u32, 0u16), (2, 2)].into_iter().take(classes as usize) {
            b.extend(count.to_le_bytes());
            for n in [2, op, op + 1] {
                b.extend(n.to_le_bytes());
            }
        }
        let n = if repeat { 5u32 } else { 3 };
        b.extend(n.to_le_bytes());
        for (stem, class) in [
            ("лет", 0u16),
            ("бег", 0),
            ("мечт", 0),
            ("лета", 1),
            ("бега", 1),
        ]
        .into_iter()
        .take(n as usize)
        {
            text(&mut b, stem);
            b.extend(class.to_le_bytes());
        }
        b.extend((2 * n).to_le_bytes());
        for (root, step) in [
            (1u16, 1u8),
            (1, 0),
            (4, 0),
            (0, 1),
            (0, 0),
            (3, 0),
            (2, 1),
            (2, 0),
            (4, 1),
            (3, 1),
        ] {
            if u32::from(root) < n {
                b.extend(root.to_le_bytes());
                b.push(step);
            }
        }
        seal(&mut b);
        b
    }

    #[test]
    fn identical_head_ids_do_not_merge_known_lemmas_or_survive_a_context_change() {
        let data = relations_encoded(11, "", b"LAYRELA6");
        let r = Relations::open(&data).unwrap();
        let f = forms();
        let m = Morphology::open(&f).unwrap();
        let ids = RootIndex::new(&m, &r);
        let bytes = hint(&m, &r, 0, &[0; 4]);
        let mut c = Cond::open(&bytes, &m, &r, &ids).unwrap();
        c.heads
            .push(Cond::open(&bytes, &m, &r, &ids).unwrap().joint);
        c.zero_empty = true;
        // Force a collision of all four head ids in this local fixture.
        // The known lemma numbers and spectral rows remain distinct.
        c.lex[0] = Atom::new("бегать", 2, 0, 1, 0);
        c.lex[1] = Atom::new("бежать", 2, 0, 1, 0);
        assert_eq!(c.lex[0].root.shape, c.lex[1].root.shape);
        assert_eq!(r.lemmas.cluster(0), r.lemmas.cluster(1));
        c.w[27][0] = 1.;
        c.out[0] = 1.;
        let mut aux = b"LAYHINT9\x0aru-slot-v1".to_vec();
        aux.push(16);
        aux.extend(2u32.to_le_bytes());
        aux.extend([1; 16]);
        let mut rows = [0; 32];
        rows[0] = 127;
        rows[16] = (-127i8) as u8;
        aux.extend(rows);
        seal(&mut aux);
        let mut rd = Reader::package(&aux, b"LAYHINT9").unwrap();
        c.spectrum = Some(Spectrum::read(&mut rd, 2).unwrap());
        rd.finish().unwrap();
        let readings = |text: &str| {
            let ctx = r
                .context(text, Mode::Field, None, true, |_| vec![])
                .unwrap();
            let signal = c.query(ctx.forms, 2, &ids);
            let mut candidates =
                ["бегать", "бежать"].map(|s| Hypothesis::new(s.into(), s.into(), r.tags[0], 1.));
            for (i, h) in candidates.iter_mut().enumerate() {
                h.meta = (Some(i), 0, None);
            }
            signal
                .compete(&r, &ctx, &candidates, |_| false)
                .apply_preview(&mut candidates);
            candidates.map(|h| h.score.to_bits())
        };
        let a = readings("бегать");
        let b = readings("думать");
        assert!(a[0] > a[1]);
        assert_eq!(b, [a[1], a[0]]);
        assert_eq!(readings(""), [1.0_f32.to_bits(); 2]);
        assert_eq!(readings("бегать"), a);
    }

    #[test]
    fn shared_head_keeps_shape_per_reading_and_spectrum_per_lemma() {
        let data = relations_encoded(11, "context_tie", b"LAYRELA6");
        let r = Relations::open(&data).unwrap();
        let f = alias_forms(true);
        let m = Morphology::open(&f).unwrap();
        let ids = RootIndex::new(&m, &r);
        let bytes = hint(&m, &r, 0, &[7, 0, 254, 7, 0, 254, 7]);
        let mut c = Cond::open(&bytes, &m, &r, &ids).unwrap();
        let mut head = Cond::open(&bytes, &m, &r, &ids).unwrap().joint;
        head.dst[2] = Data::F((0..1156).map(|i| [i as f32 / 1024.; D]).collect());
        c.heads.push(head);
        c.out[0] = 1.;
        c.w[26][0] = 0.25;
        c.w[27][0] = 0.5;
        c.w[28][0] = 0.125;
        let mut aux = b"LAYHINT9\x0aru-slot-v1".to_vec();
        aux.push(16);
        aux.extend(2u32.to_le_bytes());
        aux.extend([1; 16]);
        let mut rows = [0; 32];
        rows[0] = 127;
        rows[16] = (-127i8) as u8;
        aux.extend(rows);
        aux.extend([1, 1]);
        for item in [1u32, 1, 34] {
            aux.extend(item.to_le_bytes());
        }
        aux.extend([0; 2 * 2 * D * 4]);
        seal(&mut aux);
        let mut rd = Reader::package(&aux, b"LAYHINT9").unwrap();
        c.spectrum = Some(Spectrum::read(&mut rd, 2).unwrap());
        c.shape = Projections::read(&mut rd).unwrap();
        rd.finish().unwrap();
        let ctx = r.context("", Mode::Field, None, false, |_| vec![]).unwrap();
        let mut signal = Signal {
            c: &c,
            spectral: Some(c.spectrum.as_ref().unwrap().wave([1; 3])),
            root_ids: &ids,
            q: [[0.; D]; 3],
            root: [0.; D],
            form: [0.; D],
            left: [[0; 3]; 3],
            k: 2,
        };
        signal.q[0][0] = 1.;
        let key = |l, root, t, conflict| Key {
            l,
            root,
            t,
            score: 1.,
            conflict,
            ..Key::default()
        };
        let keys = [
            key(Some(0), Some(1), 0, true),
            key(Some(0), Some(1), 0, false),
            key(Some(0), Some(4), 1, false),
            key(Some(1), None, 0, false),
            key(None, Some(0), 1, false),
            key(None, Some(2), 1, false),
        ];
        let stats = families::<DEPTH>(&keys);
        with_head_memo(1, |memo| {
            let mut values = [0.; 6];
            for (i, &key) in keys.iter().enumerate().skip(1) {
                let ending = if i == 2 { 1. } else { 0. };
                let compute = |memo: &mut HeadMemo<'_>| {
                    signal.residue(
                        Reading {
                            r: &r,
                            ctx: &ctx,
                            key,
                            keys: &keys,
                            family: stats[i],
                        },
                        memo,
                        &mut None,
                        None,
                        &mut None,
                        [ending, 0.],
                    )
                };
                let reference = with_head_memo(1, compute);
                values[i] = compute(memo);
                assert_eq!(values[i].to_bits(), reference.to_bits());
                let first = key.l.map_or_else(
                    || c.roots[ids.unseen_row(key.root.unwrap())].shape[0],
                    |id| c.lex[id].root.shape[0],
                );
                let mut raw = 0.25 * (f32::from(first) / 1024.);
                raw += 0.5 * ending;
                raw += 0.125 * key.l.map_or(0., |l| if l == 0 { 3. } else { -3. });
                let expected = c.limit * (raw.tanh() / c.limit).tanh();
                assert_eq!(values[i].to_bits(), expected.to_bits());
            }
            assert_ne!(values[1], values[2]); // Same lemma, different ending.
            assert_ne!(values[1], values[3]); // Same role, opposite spectral rows.
            assert_ne!(values[4], values[5]); // Unknown lemmas have distinct roots.
            let HeadMemo::Single(slots) = memo else {
                panic!("expected single head")
            };
            assert!(slots[0].is_some() && slots[1].is_none() && slots[2].is_none());
            assert_eq!(slots.iter().flatten().count(), 4);
        });
    }

    #[test]
    fn aliases_share_prior_mass_but_keep_their_bindings() {
        let data = relations_encoded(11, "context_tie", b"LAYRELA6");
        let r = Relations::open(&data).unwrap();
        let history = PersonalHistory::default();
        let scores = [false, true].map(|repeat| {
            let f = alias_forms(repeat);
            let m = Morphology::open(&f).unwrap();
            let predictor = Predictor::new(Some(&m), Some(&r))
                .unwrap()
                .prepare(true, true)
                .unwrap();
            let reply = predictor
                .suggest(Mode::Field, "", "ле", &history, true)
                .unwrap();
            assert_eq!(reply.examined, if repeat { 3 } else { 2 });
            assert_eq!(reply.choices.len(), 2);
            reply
                .choices
                .into_iter()
                .map(|h| (h.surface, h.score.to_bits(), h.meta))
                .collect::<Vec<_>>()
        });
        assert_eq!(scores[0], scores[1]);
    }

    #[test]
    fn every_alias_must_agree_with_the_first_lexical_bin() {
        let data = relations_encoded(11, "context_tie", b"LAYRELA6");
        let r = Relations::open(&data).unwrap();
        let f = alias_forms(true);
        let m = Morphology::open(&f).unwrap();
        let ids = RootIndex::new(&m, &r);
        assert_eq!(ids.iter().collect::<Vec<_>>(), [2, 0, 3, 2, 0]);
        let banks = [7, 0, 254, 7, 0, 254, 7];
        let p = hint(&m, &r, 0, &banks);
        let c = Cond::open(&p, &m, &r, &ids).unwrap();
        assert_eq!(c.roots.len(), 2);
        for i in [0, 2, 3] {
            let atom = c.roots[ids.unseen_row(i)];
            assert_eq!(atom.bank, banks[2 + i]);
            assert_eq!(atom.shape, shape(&m.lemma(i).surface()));
        }
        let mut model = Predictor::new(Some(&m), Some(&r))
            .unwrap()
            .prepare(true, true)
            .unwrap();
        for (i, byte, error) in [
            (3, 6, "conflicting lexical bins"),
            (5, 0, "conflicting lexical bins"),
            (6, 8, "conflicting lexical bins"),
            (5, 255, "invalid lexical bin"),
        ] {
            let mut bad = banks;
            bad[i] = byte;
            assert_eq!(model.with_adjust(&hint(&m, &r, 0, &bad)), Err(error));
        }
        model.with_adjust(&p).unwrap();
        for full in [false, true] {
            let reply = model
                .suggest(Mode::Field, "", "по", &PersonalHistory::default(), full)
                .unwrap();
            assert_eq!(reply.examined, 2);
            assert_eq!(reply.choices.len(), 2);
            for (surface, binding) in [
                ("побегаем", (Some(0), 1, Some(4))),
                ("полетаем", (None, 1, Some(3))),
            ] {
                assert_eq!(
                    reply
                        .choices
                        .iter()
                        .find(|h| h.surface == surface)
                        .unwrap()
                        .meta,
                    binding
                );
            }
        }
    }

    #[test]
    fn width16_still_validates_the_last_absent_weight() {
        fn thread_safe<T: Send + Sync>() {}
        thread_safe::<Cond>();
        thread_safe::<Signal<'static>>();
        let data = relations_encoded(11, "context_tie", b"LAYRELA6");
        let r = Relations::open(&data).unwrap();
        let f = forms();
        let m = Morphology::open(&f).unwrap();
        let ids = RootIndex::new(&m, &r);
        let mut p = hint(&m, &r, 0, &[0; 4]);
        p.truncate(p.len() - 32);
        let header = 8 + 1 + 10 + 2 * 32 + 4;
        p[header + 1] = 16;
        let start = header + 5 + 4;
        let bytes = 4 * (52 + 2 + r.tags.len());
        p.splice(start..start + bytes, vec![0; bytes * 16]);
        seal(&mut p);
        assert_eq!(Cond::open(&p, &m, &r, &ids).unwrap().residual_columns, 45);
        p.truncate(p.len() - 32);
        let last = start + (52 * 16 - 1) * 4;
        p[last..last + 4].copy_from_slice(&0.25_f32.to_le_bytes());
        seal(&mut p);
        assert!(matches!(
            Cond::open(&p, &m, &r, &ids),
            Err("absent channel has weight")
        ));
    }

    #[test]
    fn context_form_uses_aggregate_rank_without_changing_the_leader() {
        let forms = forms();
        let m = Morphology::open(&forms).unwrap();
        for (sum, magic) in [23u32, 24]
            .into_iter()
            .flat_map(|x| [b"LAYRELA3", b"LAYRELA5", b"LAYRELA6"].map(|magic| (x, magic)))
        {
            let bytes = relations_encoded(
                11,
                if sum == 23 {
                    "context_tie"
                } else {
                    "context_at"
                },
                magic,
            );
            let r = Relations::open(&bytes).unwrap();
            let seed = r
                .context("бегать", Mode::Field, None, true, |_| vec![])
                .unwrap();
            assert_eq!(seed.forms[0].surface, 2);
            assert_eq!(seed.forms[0].reading, [1, 1, 1]);
            let rank = u32::from(sum == 24);
            let p = hint(&m, &r, rank, &[0; 4]);
            let root_ids = RootIndex::new(&m, &r);
            let reader = Cond::open(&p, &m, &r, &root_ids).unwrap();
            let signal = reader.query(seed.forms, 3, &root_ids);
            // Recover each input axis from the actual output of the joint query.
            let expected = [1, rank, 1, 1].map(|i| (i as f32 / 3f32.sqrt()).tanh() * 0.5);
            assert_eq!(signal.root[..4], expected);
        }
    }
}

// Log-ratio margins at the first and the third position. Compare only
// published f32 values, after the floor and rounding rules were applied.
// A tie is a set. No member gains authority from its order in the slice.
#[derive(Clone, Copy, Default)]
struct Margins {
    first: f64,
    third: f64,
    runner_up: bool,
    utility: bool,
    support: bool,
    cohort: Cohort,
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Cohort {
    #[default]
    Off,
    Tail,
    Both,
}
impl Margins {
    fn parse(name: &str) -> Result<Self> {
        let (mode, level) = name.split_once('/').ok_or("missing ratio level")?;
        let gap = match level {
            "25" => 0.25_f64,
            "50" => 0.50,
            "75" => 0.75,
            _ => return Err("invalid ratio level"),
        };
        match mode {
            "leader" | "gap" | "list" | "shared" => Ok(Self {
                first: gap.exp(),
                third: if mode == "shared" {
                    gap.exp()
                } else if mode == "list" {
                    (gap * 0.5).exp()
                } else {
                    0.0
                },
                runner_up: mode == "leader",
                ..Self::default()
            }),
            "utility" | "support" | "cohort" | "tail" if level == "25" => Ok(Self {
                first: gap.exp(),
                third: gap.exp(),
                runner_up: false,
                utility: true,
                support: mode != "utility",
                cohort: match mode {
                    "cohort" => Cohort::Both,
                    "tail" => Cohort::Tail,
                    _ => Cohort::Off,
                },
            }),
            _ => Err("unsupported margin"),
        }
    }

    fn keep_previous(&self, before: &[f32], after: &[f32]) -> bool {
        debug_assert_eq!(before.len(), after.len());
        // Below rank three an extra contender matters only if four
        // or more scores are in the adjustable set.
        let top = |s: &[f32]| {
            let mut hi = [0.0; 4];
            for &v in s {
                if v <= hi[3] {
                    continue;
                }
                let mut j = 3;
                while j > 0 && hi[j - 1] < v {
                    hi[j] = hi[j - 1];
                    j -= 1;
                }
                hi[j] = v;
            }
            hi
        };
        let a = top(before);
        let b = top(after);
        if a[0] > a[1] && b[0] > b[1] {
            let old = before
                .iter()
                .position(|&v| v == a[0])
                .expect("unique maximum");
            if after[old] < b[0] {
                let rival = if self.runner_up { b[1] } else { after[old] };
                if f64::from(b[0]) <= f64::from(rival) * self.first {
                    return true;
                }
            }
        }
        if self.third > 0.0 && before.len() > 3 && a[2] > a[3] && b[2] > b[3] {
            let mut incoming = f32::INFINITY;
            let mut outgoing = 0_f32;
            for (&p, &q) in before.iter().zip(after) {
                if p >= a[2] && q < b[2] {
                    outgoing = outgoing.max(q);
                }
                if p < a[2] && q >= b[2] {
                    incoming = incoming.min(q);
                }
            }
            return f64::from(incoming) <= f64::from(outgoing) * self.third;
        }
        false
    }
}
impl Cond {
    pub(super) fn set_margin(&mut self, policy: &str) -> Result<()> {
        self.margins = Margins::parse(policy)?;
        Ok(())
    }
}
#[cfg(test)]
mod margin_tests {
    use super::*;
    #[test]
    fn margins_for_all_presentations() {
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    if a == b || b == c || c == a {
                        continue;
                    }
                    let perm = [a, b, c, 6 - a - b - c];
                    for name in ["leader/50", "gap/50", "list/50"] {
                        let m = Margins::parse(name).unwrap();
                        let hold = |x: [f32; 4], y: [f32; 4]| {
                            m.keep_previous(&perm.map(|i| x[i]), &perm.map(|i| y[i]))
                        };
                        assert!(hold([1., 0.8, 0.6, 0.3], [0.9, 1., 0.6, 0.3]));
                        assert!(!hold([1., 0.5, 0.5, 0.5], [1., 0.5, 0.7, 0.5]));
                        assert!(!hold([1., 1., 0.3, 0.2], [0.9, 1., 0.1, 0.2]));
                        assert!(!hold([1., 0.9, 0.3, 0.2], [1., 1., 0.3, 0.2]));
                        assert_eq!(
                            hold([1., 0.8, 0.4, 0.3], [1., 0.75, 0.39, 0.40]),
                            name == "list/50"
                        );
                        assert_eq!(
                            hold([1., 0.8, 0.4, 0.3], [0.5, 1., 0.96, 0.30]),
                            name == "leader/50"
                        );
                        assert!(!hold([1., 0.8, 0.3, 0.2], [0.21, 1., 0.25, 0.2]));
                    }
                }
            }
        }
    }
    #[test]
    fn smallest_cohorts_and_log_threshold() {
        let m = Margins::parse("list/50").unwrap();
        let same = Margins::parse("shared/25").unwrap();
        for x in [[1., 1.28, 0.2, 0.1], [2., 1.5, 1.0, 1.28]] {
            let yes = same.keep_previous(&[2., 1.5, 1.0, 0.9], &x);
            assert!(yes);
        }
        assert!(!same.keep_previous(&[2., 1.5, 1., 0.9], &[2., 1.5, 1., 1.29]));
        assert!(!m.keep_previous(&[], &[]));
        assert!(!m.keep_previous(&[1.], &[1.]));
        assert!(m.keep_previous(&[2., 1.], &[1., 1.64872]));
        assert!(!m.keep_previous(&[2., 1.], &[1., 1.64873]));
        assert!(!m.keep_previous(&[2., 2., 1.], &[1., 2., 1.]));
        assert!(!m.keep_previous(&[2., 2., 1., 1.], &[1., 2., 1., 2.]));
        assert!(m.keep_previous(&[3., 2., 1., 0.9], &[3., 2., 0.9, 1.]));
        for name in [
            "off/50",
            "gap/0",
            "gap/5",
            "leader",
            "leader/inf",
            "list/500",
        ] {
            assert!(Margins::parse(name).is_err());
        }
    }
}

// The score interval is the complete visible set. Candidates fixed by the
// hidden floor contribute to the risk budget, but never receive a vote.
fn useful_change(
    before: &[f32],
    after: &[f32],
    cues: &[Option<[f32; 3]>],
    require_support: bool,
) -> bool {
    assert_eq!(before.len(), after.len());
    assert_eq!(before.len(), cues.len());
    assert!(before.len() <= DEPTH && DEPTH <= 16);
    let mut total = 0.0;
    let mut benefit = 0.0;
    let mut a = [0_u16; 2];
    let mut b = [0_u16; 2];
    for (i, (&s, &q)) in before.iter().zip(after).enumerate() {
        let rank = |list: &[f32], x: f32| list.iter().filter(|&&v| v >= x).count();
        let old = rank(before, s);
        let new = rank(after, q);
        let delta = 1.0 / new as f64 - 1.0 / old as f64;
        total += f64::from(q);
        benefit += (f64::from(q) + 0.5 * f64::from(s)) * delta;
        for (j, k) in [1, 3].into_iter().enumerate() {
            if old <= k {
                a[j] |= 1_u16 << i;
            }
            if new <= k {
                b[j] |= 1_u16 << i;
            }
        }
    }
    // Leave the original list intact within the rounding strip around a tie.
    if benefit <= total * (1.0 / 256.0 + 128.0 * f64::EPSILON) {
        return false;
    }
    if !require_support {
        return true;
    }
    let mut channels = [true; 3];
    for (j, k) in [1_u32, 3].into_iter().enumerate() {
        // Only a unique cut defines which members were displaced.
        if a[j] == b[j] || a[j].count_ones() != k || b[j].count_ones() != k {
            continue;
        }
        let mut least = [f32::INFINITY; 3];
        let mut greatest = [f32::NEG_INFINITY; 3];
        for (i, entry) in cues.iter().enumerate() {
            let bit = 1_u16 << i;
            if (a[j] ^ b[j]) & bit == 0 {
                continue;
            }
            let Some(values) = entry else {
                return false;
            };
            for field in 0..3 {
                if b[j] & bit != 0 {
                    least[field] = least[field].min(values[field]);
                } else {
                    greatest[field] = greatest[field].max(values[field]);
                }
            }
        }
        for field in 0..3 {
            channels[field] &= least[field] > greatest[field];
        }
    }
    channels.iter().any(|&supported| supported)
}

#[cfg(test)]
mod reward_checks {
    use super::*;
    #[test]
    fn one_source_must_back_both_displaced_sets() {
        let s = [12., 9., 7., 3.];
        let q = [9., 12., 3., 7.];
        let a = Some([0.; 3]);
        let b = Some([1., 0., 0.]);
        let c = Some([0., 1., 0.]);
        assert!(useful_change(&s, &q, &[a, b, a, b], true));
        assert!(!useful_change(&s, &q, &[a, b, a, c], true));
        assert!(useful_change(&s, &q, &[a, b, a, c], false));
        assert!(!useful_change(&s, &q, &[a, b, None, b], true));
        assert!(!useful_change(&s, &q, &[a, a, a, a], true));
        assert!(!useful_change(&s, &s, &[a, b, a, b], false));
        for mode in ["support/25", "utility/25"] {
            let m = Margins::parse(mode).unwrap();
            assert!(m.utility);
            assert_eq!(m.support, mode == "support/25");
            assert!(m.keep_previous(&[9., 8.], &[8., 9.]));
            assert!(m.keep_previous(&[9., 8., 6., 5.], &[9., 8., 5., 6.]));
        }
        for mode in ["support/50", "utility/75", "utility", "unknown/25"] {
            assert!(Margins::parse(mode).is_err());
        }
        let m = Margins::parse("shared/25").unwrap();
        assert!(!m.utility && !m.support);
    }
    #[test]
    fn all_visible_scores_count_even_below_a_tied_boundary() {
        let mut s = [0.99; 12];
        s[0] = 1.01;
        s[1] = 1.;
        let mut q = s;
        q.swap(0, 1);
        let c = [None; 12];
        assert!(!useful_change(&s[..2], &q[..2], &c[..2], false));
        s[0] = 1.06;
        q = s;
        q.swap(0, 1);
        assert!(useful_change(&s[..2], &q[..2], &c[..2], false));
        assert!(!useful_change(&s, &q, &c, false));
        assert!(!useful_change(&[], &[], &[], false));
        // At an old maximum tie there is no unique displaced winner.
        assert!(useful_change(&[1., 1.], &[1.9, 0.1], &[None; 2], true));
        assert!(!useful_change(&[1.9, 0.1], &[1., 1.], &[None; 2], false));
    }
    #[test]
    fn a_single_well_supported_pair_cannot_justify_a_multiswap() {
        let s = [12., 9., 7., 3., 2., 1.];
        let q = [12., 3., 2., 9., 7., 1.];
        let u = [0., 2., 3., 4., 2., 9.].map(|n| Some([n; 3]));
        assert!(!useful_change(&s, &q, &u, true));
        let v = [0., 2., 3., 4., 3.25, 9.].map(|n| Some([n; 3]));
        for a in 0..6 {
            for b in 0..6 {
                let mut p = [0, 1, 2, 3, 4, 5];
                p.swap(a, b);
                for (fields, valid) in [(u, false), (v, true)] {
                    assert_eq!(
                        useful_change(
                            &p.map(|i| s[i]),
                            &p.map(|i| q[i]),
                            &p.map(|i| fields[i]),
                            true
                        ),
                        valid
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod mixed_checks {
    use super::*;
    use sha2::{Digest, Sha256};
    fn read(b: &[u8]) -> Result<Data> {
        let mut bytes = b"LAYHINT5\x0aru-slot-v1".to_vec();
        bytes.extend(b);
        bytes.extend(Sha256::digest(&bytes));
        let mut r = Reader::package(&bytes, b"LAYHINT5")?;
        let data = Data::read(&mut r, 2, 3)?;
        r.finish()?;
        Ok(data)
    }
    fn table(ty: u8, factor: f32) -> Vec<u8> {
        let mut b = 2u32.to_le_bytes().to_vec();
        b.push(ty);
        if ty == 2 {
            b.extend(1f32.to_le_bytes());
            b.extend([0u8; D]);
            b.extend(factor.to_le_bytes());
            b.extend((0..D).map(|v| if v % 2 == 0 { 127 } else { 129 }));
        } else {
            for _ in 0..D {
                b.extend(factor.to_le_bytes());
            }
            let width = if ty == 3 { 2 } else { 1 };
            b.extend(vec![0; D * width]);
            for i in 0..D {
                let n = if i % 2 == 0 { 1 } else { -1 };
                if width == 2 {
                    b.extend((n * 32767_i16).to_le_bytes());
                } else {
                    b.push((n * 127) as u8);
                }
            }
        }
        b
    }
    #[test]
    fn encoding_checks_the_complete_table_before_reserving() {
        for kind in [1, 2, 3] {
            let limit = if kind == 3 { 32767. } else { 127. };
            let k = 1. / limit;
            let mut b = table(kind, k);
            let d = read(&b).unwrap();
            let mut v = [0.; D];
            d.add(0, &mut v);
            assert_eq!(v, [0.; D]);
            d.add(1, &mut v);
            assert_eq!(
                v,
                std::array::from_fn(|i| if i % 2 == 0 { k * limit } else { -k * limit })
            );
            for n in 0..b.len() {
                assert!(read(&b[..n]).is_err());
            }
            for invalid in [0., -1., f32::NAN, f32::INFINITY, 3.] {
                assert!(read(&table(kind, invalid)).is_err());
            }
            b.push(0);
            assert!(read(&b).is_err());
            let mut b = table(kind, k);
            b[if kind == 2 { 9 } else { 5 + 4 * D }] = 1;
            assert!(read(&b).is_err());
            let mut b = table(kind, k);
            *b.last_mut().unwrap() = 128;
            if kind == 3 {
                let i = b.len() - 2;
                b[i] = 0;
            }
            assert!(read(&b).is_err());
        }
        for kind in [0, 4, 255] {
            assert!(read(&table(kind, 1. / 127.)).is_err())
        }
    }
    #[test]
    fn a_tied_lemma_cannot_certify_a_crossing() {
        let s = [8., 7., 5., 1.];
        let q = [8., 10.5, 1.5, 1.];
        let neutral = Some([0., 0., 0.]);
        let ok = Some([0., 0., 1.]);
        assert!(!useful_change(&s, &q, &[None, ok, neutral, neutral], true));
        assert!(useful_change(
            &s,
            &q,
            &[neutral, ok, neutral, neutral],
            true
        ));
        assert!(useful_change(
            &[4., 4., 3., 1.],
            &[4., 5., 2., 1.],
            &[neutral; 4],
            true
        ));
    }
    #[test]
    fn exact_boundary_retains_the_original() {
        let s = [83., 45.];
        let q = [54_f32, 74_f32];
        assert!(!useful_change(&s, &q, &[None; 2], false));
        assert!(!useful_change(
            &s,
            &[q[0], q[1].next_down()],
            &[None; 2],
            false
        ));
        assert!(useful_change(
            &s,
            &[q[0], q[1].next_up()],
            &[None; 2],
            false
        ));
        let mut s = s;
        let mut q = q;
        s.swap(0, 1);
        q.swap(0, 1);
        assert!(!useful_change(&s, &q, &[None; 2], false));
    }
}

// A failed full-list proposal can contain a valid change at one boundary.
// Work in the original score order. No new evidence, candidates or model run.
// Only one interval can move and the end points outside it remain fixed.
struct Review<'a> {
    before: &'a [f32],
    cues: &'a [Option<[f32; 3]>],
    keys: &'a [Key],
    delta: &'a [f32; DEPTH],
    policy: Margins,
    floor: f32,
}
impl Review<'_> {
    fn accepts(&self, scores: &[f32]) -> bool {
        !self.policy.keep_previous(self.before, scores)
            && useful_change(self.before, scores, self.cues, true)
    }
    fn retry(&self, proposed: &[f32]) -> Option<Adjustments> {
        let s = self.before;
        let n = self.keys.len();
        debug_assert!(s.windows(2).all(|p| p[0] >= p[1]));
        if n < 3 || s[0] <= s[1] {
            return None;
        }
        let cut = s.get(3).copied().unwrap_or(self.floor);
        if s[2] <= cut {
            return None;
        }
        if self.policy.cohort == Cohort::Both {
            let leader = if proposed[1] > proposed[2] { 1 } else { 2 };
            let unique = proposed
                .iter()
                .enumerate()
                .all(|(i, &q)| i == leader || q < proposed[leader]);
            if unique && self.keys[..3].iter().all(|k| !k.conflict) {
                if let (Some(a), Some(b)) = (self.cues[leader], self.cues[0]) {
                    // Distinct measurements must favour the same exchange.
                    // Counts only authorize the review, never increase scores.
                    if a.into_iter().zip(b).filter(|(x, y)| x > y).count() >= 2 {
                        let (adj, y) = self.interval(0..3, cut);
                        if y[..3]
                            .iter()
                            .enumerate()
                            .all(|(i, &q)| i == leader || q < y[leader])
                            && self.accepts(&y[..s.len()])
                        {
                            return Some(adj);
                        }
                    }
                }
            }
        }
        if n < 4 {
            return None;
        }
        let (adj, y) = self.interval(1..n, self.floor);
        if y[1..n].iter().any(|&v| v >= s[0]) {
            return None;
        }
        // Require an actual exchange at the third, without any tie there.
        let mut hi = [0.; 3];
        for &v in &y[1..n] {
            if v > hi[0] {
                hi = [v, hi[0], hi[1]];
            } else if v > hi[1] {
                hi[2] = hi[1];
                hi[1] = v;
            } else if v > hi[2] {
                hi[2] = v;
            }
        }
        if hi[1] <= hi[2] || y[1].min(y[2]) >= hi[1] {
            return None;
        }
        self.accepts(&y[..s.len()]).then_some(adj)
    }
    fn interval(&self, band: std::ops::Range<usize>, cut: f32) -> (Adjustments, [f32; DEPTH]) {
        let start = band.start;
        let mut delta = [0.; DEPTH];
        delta[..band.len()].copy_from_slice(&self.delta[band.clone()]);
        let next = normalized(&self.keys[band.clone()], &delta, cut);
        let mut adj = Adjustments::new(self.keys.len());
        let mut out = [0.; DEPTH];
        out[..self.before.len()].copy_from_slice(self.before);
        for i in band {
            if !self.keys[i].conflict {
                let v = Scaling::new(out[i], cut, next[i - start]);
                adj.by_position[i] = Some(v);
                out[i] = v.adjusted;
            }
        }
        (adj, out)
    }
}

#[cfg(test)]
mod cohort_tests {
    use super::*;
    fn answer(
        s: &[f32],
        q: &[f32],
        witness: [f32; 3],
        frozen: Option<usize>,
        mode: &str,
    ) -> Option<Vec<f32>> {
        let mut keys = [Key::default(); DEPTH];
        let mut delta = [0.; DEPTH];
        let mut cues = [Some([0.; 3]); DEPTH];
        for i in 0..s.len() {
            let conflict = frozen == Some(i);
            keys[i].score = s[i];
            keys[i].conflict = conflict;
            delta[i] = (q[i] / s[i]).ln();
            if q[i] > s[i] {
                cues[i] = Some(witness);
            }
            if conflict {
                cues[i] = None;
            }
        }
        let m = Margins::parse(mode).unwrap();
        let k = Review {
            before: s,
            cues: &cues[..s.len()],
            keys: &keys[..s.len()],
            delta: &delta,
            policy: m,
            floor: 0.,
        };
        k.retry(q).map(|a| {
            s.iter()
                .enumerate()
                .map(|(i, &x)| a.by_position[i].map_or(x, |v| v.adjusted))
                .collect()
        })
    }
    #[test]
    fn first_requires_two_measurements_and_an_unambiguous_head() {
        let s = [10., 9., 8., 7., 5.];
        let q = [8., 12., 7., 7.5, 4.5];
        let m = "cohort/25";
        let a = answer(&s, &q, [1., 0., 1.], None, m).unwrap();
        assert!(a[1] > a[0] && a[2] > a[3]);
        assert_eq!(a[3..], s[3..]);
        assert!((a.iter().sum::<f32>() - s.iter().sum::<f32>()).abs() < 1e-5);
        assert!(answer(&s, &q, [0., 1., 0.], None, m).is_none());
        for i in 0..3 {
            assert!(answer(&s, &q, [1.; 3], Some(i), m).is_none());
        }
        assert!(answer(&s, &q, [1.; 3], None, "tail/25").is_none());
        assert!(answer(&[10., 10., 8., 7., 5.], &q, [1.; 3], None, m).is_none());
        assert!(answer(&[10., 9., 8., 8., 5.], &q, [1.; 3], None, m).is_none());
        assert!(answer(&s, &[8., 12., 12., 7., 4.], [1.; 3], None, m).is_none());
        assert!(Margins::parse("cohort/50").is_err());
    }
    #[test]
    fn tail_cannot_displace_the_winner_or_use_a_tie_at_the_cut() {
        let s = [11., 7., 5., 4., 3.];
        let q = [8., 9., 2., 7., 4.];
        let m = "tail/25";
        let a = answer(&s, &q, [1., 0., 0.], None, m).unwrap();
        assert!(a[3] > a[2] && a[0] > a[1]);
        assert_eq!(a[0], s[0]);
        assert!((a.iter().sum::<f32>() - s.iter().sum::<f32>()).abs() < 1e-5);
        for q in [[1., 20., 2., 6., 1.], [10., 8., 4., 4., 4.]] {
            assert!(answer(&s, &q, [1.; 3], None, m).is_none());
        }
        assert!(answer(&s, &[4., 9., 3., 7., 7.], [1.; 3], None, m).is_none());
        assert!(answer(&s, &q, [0.; 3], None, m).is_none());
    }
}

// A frozen spelling can win a former tie because its peers moved down.
// It must not be resolved by that indirect route in the cohort policy.
fn unsupported_winner(before: &[f32], after: &[f32], support: &[Option<[f32; 3]>]) -> bool {
    debug_assert_eq!(before.len(), after.len());
    debug_assert_eq!(before.len(), support.len());
    if before.len() < 2 || before[0] > before[1] {
        return false;
    }
    let peak = after.iter().copied().fold(0., f32::max);
    let mut winners = after.iter().enumerate().filter(|&(_, &q)| q == peak);
    let Some((i, _)) = winners.next() else {
        return false;
    };
    winners.next().is_none() && support[i].is_none()
}
#[cfg(test)]
mod inherited_winner {
    use super::*;
    #[test]
    fn a_tied_lemma_cannot_be_chosen_by_subtraction() {
        let s = [4., 4., 3., 1.];
        let q = [4., 3.75, 3.25, 1.];
        let a = Some([0.; 3]);
        let cues = [None, a, a, a];
        assert!(useful_change(&s, &q, &cues, true));
        assert!(unsupported_winner(&s, &q, &cues));
        assert!(!unsupported_winner(&s, &s, &cues));
        assert!(!unsupported_winner(&s, &q, &[a; 4]));
        assert!(!unsupported_winner(&s, &[3.75, 4., 3.25, 1.], &cues));
        assert!(!unsupported_winner(&[4., 3.99, 3.01, 1.], &q, &cues));
        assert!(unsupported_winner(
            &s,
            &[3.75, 4., 3.25, 1.],
            &[a, None, a, a]
        ));
    }
}
