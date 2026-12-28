//! Exact skip index for a wide prefix. Only the hot preview uses it. The
//! diagnostic lattice still enumerates every admissible spelling and reading.
use std::ops::Range;

const PAGE: usize = 1 << 12;
const LINEAR_LIMIT: usize = 512;

// Even if every run is a singleton, packed byte offsets fit in Run::end.
const _: () = assert!(2 * PAGE <= u16::MAX as usize);

/// Unsigned order of the result is descending f32::total_cmp order.
/// This transformation is its own inverse and keeps every prior bit.
fn descending_bits(bits: u32) -> u32 {
    if bits & 0x8000_0000 == 0 {
        bits ^ 0x7fff_ffff
    } else {
        bits
    }
}

/// Two 12-bit offsets, least significant byte first. An odd final
/// offset occupies two bytes with a zero upper nibble.
fn pack_offsets(packed: &mut Vec<u8>, mut offsets: impl Iterator<Item = u16>) {
    while let Some(first) = offsets.next() {
        assert!(usize::from(first) < PAGE, "offset outside index page");
        let Some(second) = offsets.next() else {
            packed.extend_from_slice(&first.to_le_bytes());
            break;
        };
        assert!(usize::from(second) < PAGE, "offset outside index page");
        packed.extend_from_slice(&[
            first as u8,
            ((first >> 8) | ((second & 0x0f) << 4)) as u8,
            (second >> 4) as u8,
        ]);
    }
}

fn unpack_pair(bytes: &[u8]) -> [u16; 2] {
    let [low, shared, high]: [u8; 3] = bytes.try_into().expect("complete packed position pair");
    [
        u16::from(low) | (u16::from(shared & 0x0f) << 8),
        u16::from(shared >> 4) | (u16::from(high) << 4),
    ]
}

fn unpack_tail(bytes: &[u8]) -> Option<u16> {
    match bytes {
        [] => None,
        &[low, high] if high < 16 => Some(u16::from_le_bytes([low, high])),
        _ => panic!("invalid packed position tail"),
    }
}

struct Run {
    role: u16,
    // Exclusive end in Page::positions, in bytes.
    end: u16,
    head_prior: f32,
}

struct Page {
    runs: Box<[Run]>,
    positions: Box<[u8]>,
}

pub(super) struct RunView<'a> {
    pub role: usize,
    pub head_prior: f32,
    page_start: usize,
    positions: &'a [u8],
}

impl RunView<'_> {
    /// The visitor can stop at a strict bound because the remaining priors
    /// are no higher, including when a prefix only intersects part of a page.
    /// The stored prior belongs only to the actual head of the run.
    pub fn scan(&self, window: &Range<usize>, mut stop: impl FnMut(usize, Option<f32>) -> bool) {
        let lo = window.start.saturating_sub(self.page_start);
        let hi = window.end - self.page_start;
        let mut visit = |offset: u16, prior| {
            let offset = usize::from(offset);
            (lo..hi).contains(&offset) && stop(self.page_start + offset, prior)
        };
        let mut pairs = self.positions.chunks_exact(3);
        let tail = unpack_tail(pairs.remainder());
        let Some(first_pair) = pairs.next() else {
            if let Some(head) = tail {
                visit(head, Some(self.head_prior));
            }
            return;
        };
        let [head, second] = unpack_pair(first_pair);
        if visit(head, Some(self.head_prior)) || visit(second, None) {
            return;
        }
        for pair in pairs {
            let [first, second] = unpack_pair(pair);
            if visit(first, None) || visit(second, None) {
                return;
            }
        }
        if let Some(last) = tail {
            visit(last, None);
        }
    }
}

pub(super) struct Index(Vec<Page>);

impl Index {
    /// Sort within a single grammar slot by static mass, independently of
    /// context and history. No guessed top-k is discarded at build time.
    pub fn new(size: usize, base: impl Fn(usize) -> Option<(usize, f32)> + Sync) -> Self {
        let blocks = super::format::striped(size.div_ceil(PAGE), 32, |range| {
            let mut pages = Vec::with_capacity(range.len());
            let mut keys = Vec::with_capacity(PAGE);
            for page in range {
                let start = page * PAGE;
                keys.clear();
                for i in start..(start + PAGE).min(size) {
                    if let Some((role, prior)) = base(i) {
                        let role = u64::from(role as u16);
                        let ordered_prior = u64::from(descending_bits(prior.to_bits()));
                        let offset = u64::from((i - start) as u16);
                        keys.push((role << 48) | (ordered_prior << 16) | offset);
                    }
                }
                keys.sort_unstable();
                let mut runs = Vec::new();
                let same_role = |&a: &u64, &b: &u64| a >> 48 == b >> 48;
                let position_bytes = keys
                    .chunk_by(same_role)
                    .map(|group| group.len() + group.len().div_ceil(2))
                    .sum();
                let mut positions = Vec::with_capacity(position_bytes);
                for group in keys.chunk_by(same_role) {
                    pack_offsets(&mut positions, group.iter().map(|&key| key as u16));
                    let head = group[0];
                    runs.push(Run {
                        role: (head >> 48) as u16,
                        end: positions.len() as u16,
                        head_prior: f32::from_bits(descending_bits((head >> 16) as u32)),
                    });
                }
                pages.push(Page {
                    runs: runs.into_boxed_slice(),
                    positions: positions.into_boxed_slice(),
                });
            }
            pages
        });
        Self(blocks.into_iter().flatten().collect())
    }

    pub fn applies(&self, window: &Range<usize>) -> bool {
        window.len() > LINEAR_LIMIT
    }

    fn page_range(window: &Range<usize>) -> Range<usize> {
        window.start / PAGE..window.end.div_ceil(PAGE)
    }

    pub fn run_count(&self, window: &Range<usize>) -> Option<usize> {
        let pages = Self::page_range(window);
        // A run has at least one posting, so its number within a page is
        // below PAGE. Only use compact run addresses that fit in a u32.
        if pages.end > (u32::MAX as usize / PAGE) + 1 {
            return None;
        }
        Some(self.0[pages].iter().map(|page| page.runs.len()).sum())
    }

    pub fn run_headers(
        &self,
        window: &Range<usize>,
    ) -> impl Iterator<Item = (u32, usize, f32)> + '_ {
        Self::page_range(window).flat_map(move |p| {
            self.0[p]
                .runs
                .iter()
                .enumerate()
                .map(move |(n, run)| ((p * PAGE + n) as u32, usize::from(run.role), run.head_prior))
        })
    }

    pub fn run_at(&self, id: u32) -> RunView<'_> {
        let start = id as usize / PAGE * PAGE;
        let number = id as usize % PAGE;
        let page = &self.0[start / PAGE];
        let run = &page.runs[number];
        let from = if number == 0 {
            0
        } else {
            usize::from(page.runs[number - 1].end)
        };
        RunView {
            role: usize::from(run.role),
            head_prior: run.head_prior,
            page_start: start,
            positions: &page.positions[from..usize::from(run.end)],
        }
    }

    pub fn runs<'a>(&'a self, window: &Range<usize>) -> impl Iterator<Item = RunView<'a>> + 'a {
        Self::page_range(window).flat_map(move |n| {
            let page = &self.0[n];
            let mut from = 0;
            page.runs.iter().map(move |run| {
                let end = run.end as usize;
                let positions = &page.positions[from..end];
                from = end;
                RunView {
                    role: run.role as usize,
                    head_prior: run.head_prior,
                    page_start: PAGE * n,
                    positions,
                }
            })
        })
    }

    #[cfg(test)]
    pub fn heap_bytes(&self) -> usize {
        self.0.capacity() * std::mem::size_of::<Page>()
            + self
                .0
                .iter()
                .map(|p| std::mem::size_of_val(&*p.runs) + std::mem::size_of_val(&*p.positions))
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_positions_preserve_every_page_offset_and_odd_tail() {
        let mut packed = Vec::new();
        pack_offsets(&mut packed, 0..PAGE as u16);
        assert_eq!(packed.len(), PAGE * 3 / 2);
        assert!(packed
            .chunks_exact(3)
            .flat_map(unpack_pair)
            .eq(0..PAGE as u16));

        packed.clear();
        pack_offsets(&mut packed, [0xabc, 0x765, 0xfff].into_iter());
        assert_eq!(packed, [0xbc, 0x5a, 0x76, 0xff, 0x0f]);
        assert_eq!(unpack_pair(&packed[..3]), [0xabc, 0x765]);
        assert_eq!(unpack_tail(&packed[3..]), Some(0xfff));
    }

    #[test]
    fn invalid_offsets_and_tails_are_rejected() {
        for values in [[PAGE as u16, 0], [0, PAGE as u16]] {
            assert!(std::panic::catch_unwind(|| {
                pack_offsets(&mut Vec::new(), values.into_iter());
            })
            .is_err());
        }
        for bytes in [&[0][..], &[0, 0x10][..]] {
            assert!(std::panic::catch_unwind(|| unpack_tail(bytes)).is_err());
        }
    }

    #[test]
    fn packed_run_boundaries_keep_each_head_and_tail() {
        let roles = [0, 0, 0, 1, 1, 2];
        let index = Index::new(roles.len(), |i| Some((roles[i], i as f32)));
        let page = &index.0[0];
        assert_eq!(page.positions.len(), 10);
        assert_eq!(
            page.runs.iter().map(|run| run.end).collect::<Vec<_>>(),
            [5, 8, 10]
        );

        let collect = |window: Range<usize>| {
            let mut rows = Vec::new();
            for run in index.runs(&window) {
                run.scan(&window, |i, prior| {
                    rows.push((i, prior));
                    false
                });
            }
            rows
        };
        assert_eq!(
            collect(0..6),
            [
                (2, Some(2.0)),
                (1, None),
                (0, None),
                (4, Some(4.0)),
                (3, None),
                (5, Some(5.0)),
            ]
        );
        assert_eq!(collect(0..2), [(1, None), (0, None)]);
        assert_eq!(collect(5..6), [(5, Some(5.0))]);
    }

    #[test]
    fn integer_keys_keep_total_cmp_order_offsets_and_head_bits() {
        let bits = [
            0x0000_0000, // +0.0
            0x8000_0000, // -0.0
            0x7f80_0000, // +infinity
            0xff80_0000, // -infinity
            0x7fc0_0002, // positive NaN with payload
            0x7f80_0001, // positive signaling NaN
            0xffc0_0002, // negative NaN with payload
            0xff80_0001, // negative signaling NaN
            0x3f80_0000, // 1.0
            0xbf80_0000, // -1.0
            0x0000_0001, // smallest positive subnormal
            0x8000_0001, // smallest negative subnormal by magnitude
        ];
        let rows: Vec<_> = (0..bits.len() * 6)
            .map(|i| {
                (
                    [511, 0, u16::MAX as usize][i % 3],
                    f32::from_bits(bits[i / 6]),
                )
            })
            .collect();
        let index = Index::new(rows.len(), |i| Some(rows[i]));
        let mut want: Vec<_> = (0..rows.len()).collect();
        want.sort_unstable_by(|&a, &b| {
            rows[a]
                .0
                .cmp(&rows[b].0)
                .then_with(|| rows[b].1.total_cmp(&rows[a].1))
                .then_with(|| a.cmp(&b))
        });

        let window = 0..rows.len();
        let mut got = Vec::new();
        for run in index.runs(&window) {
            let first = got.len();
            run.scan(&window, |i, _| {
                assert_eq!(rows[i].0, run.role);
                got.push(i);
                false
            });
            assert_eq!(run.head_prior.to_bits(), rows[got[first]].1.to_bits());
        }
        assert_eq!(got, want);
    }

    #[test]
    fn short_page_and_long_prefix_preserve_the_same_candidates_and_ties() {
        let n = PAGE * 2 + 723;
        let space = |i: usize| (!i.is_multiple_of(5)).then_some((i % 7, (i % 31) as f32));
        let tree = Index::new(n, space);
        for w in [0..n, 9..42, 100..PAGE * 2, 23..n - 13, PAGE * 2..n, 0..0] {
            let mut got = Vec::new();
            for run in tree.runs(&w) {
                if run.head_prior < 13. {
                    continue;
                }
                run.scan(&w, |i, _| {
                    let (s, m) = space(i).unwrap();
                    assert_eq!(s, run.role);
                    assert!(m <= run.head_prior);
                    if m < 13. {
                        return true;
                    }
                    got.push(i);
                    false
                });
            }
            got.sort_unstable();
            let want: Vec<_> = w
                .filter(|&i| space(i).is_some_and(|(_, v)| v >= 13.))
                .collect();
            assert_eq!(want, got);
        }
    }

    #[test]
    fn stored_prior_is_given_only_for_the_actual_run_head() {
        let priors = [1.0, 4.0, 2.0, 3.0];
        let index = Index::new(priors.len(), |i| Some((0, priors[i])));
        let collect = |window: Range<usize>| {
            let run = index.runs(&window).next().unwrap();
            let mut rows = Vec::new();
            run.scan(&window, |i, prior| {
                rows.push((i, prior));
                false
            });
            rows
        };
        assert_eq!(
            collect(0..4),
            [(1, Some(4.0)), (3, None), (2, None), (0, None)]
        );
        assert_eq!(collect(2..4), [(3, None), (2, None)]);
    }
}

#[cfg(test)]
#[test]
fn striped_pages_are_identical_to_separately_constructed_full_pages() {
    let n = PAGE * 64 + 217;
    let key = |i: usize| {
        if i.is_multiple_of(19) {
            None
        } else {
            Some(((i * 19 + 5) % 97, ((i % 23) + 1) as f32 / 31.))
        }
    };
    let many = Index::new(n, key);
    assert_eq!(many.0.len(), 65);
    for (q, page) in many.0.iter().enumerate() {
        let start = q * PAGE;
        let x = Index::new((n - start).min(PAGE), |i| key(i + start));
        let one = &x.0[0];
        assert_eq!(one.positions, page.positions);
        assert_eq!(one.runs.len(), page.runs.len());
        for (u, v) in one.runs.iter().zip(page.runs.iter()) {
            assert_eq!(u.role, v.role);
            assert_eq!(u.end, v.end);
            assert_eq!(u.head_prior.to_bits(), v.head_prior.to_bits());
        }
    }
}
