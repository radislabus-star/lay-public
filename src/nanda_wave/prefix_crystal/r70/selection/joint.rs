//! Co-occurrence of two ordered context keys. No query or answer identities.
pub type Stripe = [[u32; 3]; 12];
pub const FIRST: u8 = 46;
pub const LAST: u8 = 69;
pub const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (3, 1),
    (0, 4),
    (3, 4),
    (0, 2),
    (3, 2),
    (0, 5),
    (3, 5),
    (1, 2),
    (4, 2),
    (1, 5),
    (4, 5),
];
pub struct Table {
    group: [u16; 193],
    keys: Vec<u64>,
    starts: Vec<u32>,
    // Sorted tag in the low byte, exact count in the upper 24 bits.
    hits: Vec<u32>,
}
fn key(i: usize, a: u32, b: u32) -> Option<u64> {
    if i >= 12 || a == 0 || b == 0 || a >= 1 << 23 || b >= 1 << 23 {
        return None;
    }
    Some(((i as u64) << 46) | ((a as u64) << 23) | b as u64)
}
const HEADER: usize = 8 + 2 * 193 + 4;
fn get<const N: usize>(r: &mut &[u8]) -> Result<[u8; N], String> {
    let Some((bytes, tail)) = r.split_at_checked(N) else {
        return Err("joint truncation".into());
    };
    *r = tail;
    Ok(bytes.try_into().unwrap())
}
fn size(r: &mut &[u8]) -> Result<u32, String> {
    let mut total = 0;
    for n in 0..3 {
        let v = get::<1>(r)?[0];
        total |= u32::from(v & 127) << (n * 7);
        if v < 128 {
            return if v == 0 {
                Err("empty or overlong count".into())
            } else {
                Ok(total)
            };
        }
    }
    Err("joint overflow".into())
}
impl Table {
    pub fn from_bytes(raw: &[u8]) -> Result<Self, String> {
        if raw.len() < HEADER || &raw[..8] != b"Q73LINK2" {
            return Err("joint header".into());
        }
        let mut r = &raw[8..];
        let mut group = [0; 193];
        for g in &mut group {
            *g = u16::from_le_bytes(get(&mut r)?);
            if !(193..511).contains(g) {
                return Err("joint group".into());
            }
        }
        let n = u32::from_le_bytes(get(&mut r)?) as usize;
        if n == 0 || n > r.len() / 11 || raw.len() > 96 * 1024 * 1024 {
            return Err("joint size".into());
        }
        let mut keys = Vec::with_capacity(n);
        let mut starts = Vec::with_capacity(n + 1);
        let mut hits = Vec::with_capacity((r.len() - n * 9) / 2);
        starts.push(0);
        for _ in 0..n {
            let k = u64::from_le_bytes(get(&mut r)?);
            let mask = (1u64 << 23) - 1;
            if k >> 46 >= 12
                || k & mask == 0
                || (k >> 23) & mask == 0
                || keys.last().is_some_and(|&prev| prev >= k)
            {
                return Err("joint key".into());
            }
            keys.push(k);
            let m = get::<1>(&mut r)?[0] as usize;
            if !(1..=193).contains(&m) {
                return Err("empty or excessive roles".into());
            }
            let mut last = None;
            let mut mass = 0u32;
            for _ in 0..m {
                let tag = get::<1>(&mut r)?[0];
                if tag >= 193 || last.is_some_and(|prev| tag <= prev) {
                    return Err("joint tag".into());
                }
                last = Some(tag);
                let freq = size(&mut r)?;
                mass += freq; // 193*(2^21-1) fits u32
                hits.push(freq << 8 | u32::from(tag));
            }
            if mass < 4 {
                return Err("joint mass".into());
            }
            starts.push(hits.len() as u32);
        }
        if !r.is_empty() {
            return Err("joint residue".into());
        }
        Ok(Self {
            group,
            keys,
            starts,
            hits,
        })
    }
    fn cells(&self, i: usize) -> &[u32] {
        &self.hits[self.starts[i] as usize..self.starts[i + 1] as usize]
    }
    pub fn counts(
        &self,
        ctx: &[u32; 6],
        x: &[[f32; 86]],
        buf: &mut [Stripe],
    ) -> Result<(), String> {
        if x.len() != buf.len() || x.is_empty() || x.len() > 12 {
            return Err("joint rows".into());
        }
        if x.iter()
            .any(|r| r[19] as usize >= 193 || r[19] != r[19] as usize as f32)
        {
            return Err("joint role".into());
        }
        buf.fill([[0; 3]; 12]);
        for (i, &(l, r)) in EDGES.iter().enumerate() {
            let Some(k) = key(i, ctx[l], ctx[r]) else {
                continue;
            };
            let Ok(j) = self.keys.binary_search(&k) else {
                continue;
            };
            let mut mass = 0u32;
            let mut roles = [0u32; 511];
            for &h in self.cells(j) {
                let tag = (h & 255) as usize;
                let freq = h >> 8;
                roles[tag] = freq;
                roles[self.group[tag] as usize] += freq;
                mass += freq;
            }
            for (row, b) in x.iter().zip(buf.iter_mut()) {
                let id = row[19] as usize;
                b[i] = [mass, roles[id], roles[self.group[id] as usize]];
            }
        }
        Ok(())
    }
}
