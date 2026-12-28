//! Counts of a lemma vs a centre/role, in both directions. No adjacent word-pair table.
use super::format::{Reader, Result};
struct Count {
    cols: Vec<u32>,
    rows: Vec<(u32, u32)>,
    pairs: Box<[[u8; 2]]>,
    total: f64,
}
fn min_support(q: u8) -> Option<u32> {
    if q < 22 {
        return None;
    }
    let first = (((q as f64 - 0.5) / 20.).exp_m1().ceil() as u32).max(2);
    let code = ((first as f64).ln_1p() * 20.).round_ties_even() as u8;
    (code == q).then_some(first)
}
impl Count {
    fn read(rd: &mut Reader<'_>, a: usize, b: usize) -> Result<Self> {
        if b > 255 {
            return Err("role table too wide");
        }
        let masses = |rd: &mut Reader<'_>, n| -> Result<Vec<u32>> {
            let mut x = Vec::with_capacity(n + 1);
            x.push(0);
            for _ in 0..n {
                x.push(u32::from_le_bytes(rd.take(4)?.try_into().unwrap()))
            }
            Ok(x)
        };
        let row = masses(rd, a)?;
        let cols = masses(rd, b)?;
        let sum = |m: &[u32]| m.iter().map(|&x| x as u64).sum::<u64>();
        let total = sum(&row);
        if total == 0 || total != sum(&cols) {
            return Err("inconsistent observation totals");
        }
        let sizes = rd.take(a)?;
        let len = sizes.iter().map(|&x| x as usize).sum::<usize>();
        if len > u32::MAX as usize {
            return Err("too many row keys");
        }
        let bytes = rd.take(2 * len)?;
        let minimum: [Option<u32>; 256] = std::array::from_fn(|i| min_support(i as u8));
        let mut budget = cols.clone();
        let mut rows = Vec::with_capacity(a + 2);
        let mut pairs = Vec::with_capacity(len);
        rows.push((0, 0));
        for (&mass, &n) in row[1..].iter().zip(sizes) {
            rows.push((mass, pairs.len() as u32));
            let mut available = mass;
            let mut prev = 0;
            if 2 * u32::from(n) > mass {
                return Err("low support for row");
            }
            for _ in 0..n {
                let [tag, obs] = [bytes[2 * pairs.len()], bytes[2 * pairs.len() + 1]];
                if tag <= prev || tag as usize > b {
                    return Err("invalid marginal term");
                }
                let min = minimum[obs as usize].ok_or("impossible marginal bin")?;
                available = available.checked_sub(min).ok_or("marginal row exhausted")?;
                let col = &mut budget[tag as usize];
                *col = col.checked_sub(min).ok_or("marginal column exhausted")?;
                prev = tag;
                pairs.push([tag, obs]);
            }
        }
        rows.push((0, pairs.len() as u32));
        Ok(Count {
            cols,
            rows,
            pairs: pairs.into_boxed_slice(),
            total: total as f64,
        })
    }
    #[inline]
    fn readout(&self, i: usize, j: usize) -> [f32; 2] {
        let (a, start) = self.rows[i];
        let b = self.cols[j];
        if a == 0 || b == 0 {
            return [0.; 2];
        }
        let p = &self.pairs[start as usize..self.rows[i + 1].1 as usize];
        let obs = p
            .binary_search_by_key(&(j as u8), |x| x[0])
            .map_or(0., |i| p[i][1] as f32 / 20.);
        let expected = (a as f64 * b as f64 / self.total) as f32;
        let numerator = if obs == 0.0 { 0.5 } else { obs.exp_m1() + 0.5 };
        [obs, (numerator / (expected + 0.5)).ln()]
    }
}

const QUERY_MEMO_SLOTS: usize = 8;

#[derive(Clone, Copy)]
struct Entry<const WIDTH: usize> {
    key: usize,
    values: [f32; WIDTH],
}

struct Memo<const WIDTH: usize>([Entry<WIDTH>; QUERY_MEMO_SLOTS]);

impl<const WIDTH: usize> Memo<WIDTH> {
    fn new() -> Self {
        Self(
            [Entry {
                key: usize::MAX,
                values: [0.0; WIDTH],
            }; QUERY_MEMO_SLOTS],
        )
    }

    fn get(&mut self, key: usize, compute: impl FnOnce() -> [f32; WIDTH]) -> [f32; WIDTH] {
        let entry = &mut self.0[key % QUERY_MEMO_SLOTS];
        if entry.key != key {
            *entry = Entry {
                key,
                values: compute(),
            };
        }
        entry.values
    }
}

pub(super) struct Links([Count; 4]);

/// Within one request the left reading is fixed. Each forward pair depends
/// only on the target group or role, and both reverse pairs on its lemma.
pub(super) struct LinkQuery<'a> {
    links: &'a Links,
    left: [usize; 3],
    groups: Memo<2>,
    roles: Memo<2>,
    lemmas: Memo<4>,
}

impl Links {
    pub(super) fn read(rd: &mut Reader<'_>, n: usize, groups: usize, tags: usize) -> Result<Self> {
        Ok(Self([
            Count::read(rd, n, groups)?,
            Count::read(rd, n, tags)?,
            Count::read(rd, n, groups)?,
            Count::read(rd, n, tags)?,
        ]))
    }
    pub(super) fn query(&self, left: [usize; 3]) -> LinkQuery<'_> {
        LinkQuery {
            links: self,
            left,
            groups: Memo::new(),
            roles: Memo::new(),
            lemmas: Memo::new(),
        }
    }
}

impl LinkQuery<'_> {
    pub(super) fn values(&mut self, right: [usize; 3]) -> [f32; 8] {
        let [to_group, to_role, from_group, from_role] = &self.links.0;
        let [left_lemma, left_group, left_role] = self.left;
        let [lemma, group, role] = right;
        let [a, b] = self
            .groups
            .get(group, || to_group.readout(left_lemma, group));
        let [c, d] = self.roles.get(role, || to_role.readout(left_lemma, role));
        let [e, f, g, h] = self.lemmas.get(lemma, || {
            let [e, f] = from_group.readout(lemma, left_group);
            let [g, h] = from_role.readout(lemma, left_role);
            [e, f, g, h]
        });
        [a, b, c, d, e, f, g, h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count() -> Count {
        let cols: Vec<_> = (0..=12).map(|i| if i == 0 { 0 } else { 100 + i }).collect();
        let total = cols.iter().copied().map(f64::from).sum();
        let mut rows = vec![(0, 0)];
        let mut pairs = Vec::new();
        for (i, &column) in cols.iter().enumerate().skip(1) {
            rows.push((column, pairs.len() as u32));
            pairs.push([i as u8, 201 + i as u8]);
        }
        rows.push((0, pairs.len() as u32));
        Count {
            cols,
            rows,
            pairs: pairs.into_boxed_slice(),
            total,
        }
    }

    fn reference(table: &Count, i: usize, j: usize) -> [f32; 2] {
        let (a, start) = table.rows[i];
        let b = table.cols[j];
        if a == 0 || b == 0 {
            return [0.0; 2];
        }
        let pairs = &table.pairs[start as usize..table.rows[i + 1].1 as usize];
        let obs = pairs
            .iter()
            .find(|row| row[0] as usize == j)
            .map_or(0.0, |row| row[1] as f32 / 20.);
        let expected = (a as f64 * b as f64 / table.total) as f32;
        [obs, ((obs.exp_m1() + 0.5) / (expected + 0.5)).ln()]
    }

    #[test]
    fn link_memo_keeps_pair_bits_for_hits_collisions_and_unknowns() {
        let links = Links(std::array::from_fn(|_| count()));
        for left in [[1, 1, 2], [9, 2, 1], [0, 0, 0]] {
            let mut query = links.query(left);
            for right in [[1, 1, 1], [1, 9, 1], [9, 9, 9], [1, 1, 1], [0, 1, 0]] {
                let expected = [
                    (left[0], right[1]),
                    (left[0], right[2]),
                    (right[0], left[1]),
                    (right[0], left[2]),
                ]
                .into_iter()
                .zip(&links.0)
                .flat_map(|((i, j), table)| reference(table, i, j))
                .map(f32::to_bits)
                .collect::<Vec<_>>();
                assert_eq!(
                    query.values(right).map(f32::to_bits).as_slice(),
                    expected.as_slice()
                );
            }
        }
    }
}

#[cfg(test)]
mod support_tests {
    use super::*;
    #[test]
    fn every_integer_has_a_conservative_lower_bound() {
        let mut first = [None; 256];
        for source in 2u32..=400_000 {
            let bin = ((source as f64).ln_1p() * 20.).round_ties_even() as u8;
            first[bin as usize].get_or_insert(source);
        }
        for (q, v) in first.into_iter().enumerate() {
            assert_eq!(min_support(q as u8), v)
        }
        assert_eq!(min_support(21), None);
        assert_eq!(min_support(22), Some(2));
        assert_eq!(min_support(23), None);
    }
}
