//! Borrow bytes from the measured snapshot. The checksum detects damaged files.
//! Authenticity and model admission remain external to this research reader.
use sha2::{Digest, Sha256};

/// Keep independent page intervals in inventory order. A resource shortage
/// can change how many stripes run concurrently, never their boundaries.
pub(super) fn striped<T: Send>(
    count: usize,
    grain: usize,
    map: impl Fn(std::ops::Range<usize>) -> T + Sync,
) -> Vec<T> {
    let count_bound = count.div_ceil(grain);
    if count_bound <= 1 {
        return vec![map(0..count)];
    }
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(6)
        .min(count_bound);
    stripes(count, threads, &map)
}

fn stripes<T: Send>(
    count: usize,
    threads: usize,
    map: &(impl Fn(std::ops::Range<usize>) -> T + Sync),
) -> Vec<T> {
    if threads < 2 || count < 2 {
        return vec![map(0..count)];
    }
    // Inputs are bounded by the posting count admitted by the reader.
    let width = count.div_ceil(threads);
    std::thread::scope(|scope| {
        let chunks: Vec<_> = (0..count)
            .step_by(width)
            .map(|start| {
                let end = (start + width).min(count);
                if end == count {
                    return Err(map(start..end));
                }
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || map(start..end))
                    .map_err(|_| map(start..end))
            })
            .collect();
        chunks
            .into_iter()
            .map(|chunk| match chunk {
                Ok(worker) => worker.join().expect("inventory worker failed"),
                Err(value) => value,
            })
            .collect()
    })
}

#[cfg(test)]
#[test]
fn stripes_preserve_empty_single_and_partial_intervals_in_order() {
    for threads in [1, 2, 6] {
        for size in [0, 1, 5, 6, 11, 12, 97] {
            let parts = stripes(size, threads, &|r| r);
            assert!(parts.len() <= threads);
            assert_eq!(
                parts.into_iter().flatten().collect::<Vec<_>>(),
                (0..size).collect::<Vec<_>>()
            );
        }
    }
}

pub(super) type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub(super) fn slice(data: &'a [u8]) -> Self {
        Self(data)
    }

    pub fn package(data: &'a [u8], magic: &[u8; 8]) -> Result<Self> {
        if !(52..=64 * 1024 * 1024).contains(&data.len()) {
            return Err("invalid snapshot size");
        }
        let (body, expected) = data.split_at(data.len() - 32);
        if Sha256::digest(body)[..] != *expected {
            return Err("incorrect snapshot checksum");
        }
        let mut r = Self(body);
        if r.take(8)? != magic || r.text()? != "ru-slot-v1" {
            return Err("incompatible crystal");
        }
        Ok(r)
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or("truncated section")?;
        self.0 = b;
        Ok(a)
    }

    /// Return the exact region consumed by validated, consecutive fields.
    pub fn region(&mut self, parse: impl FnOnce(&mut Self) -> Result<()>) -> Result<&'a [u8]> {
        let start = self.0;
        parse(self)?;
        Ok(&start[..start.len() - self.0.len()])
    }

    pub fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("trailing bytes")
        }
    }

    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn short(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn count(&mut self, cap: usize) -> Result<usize> {
        let num = u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize;
        if num == 0 || num > cap || num > self.0.len() {
            return Err("invalid item count");
        }
        Ok(num)
    }

    pub fn text(&mut self) -> Result<&'a str> {
        let n = self.byte()? as usize;
        std::str::from_utf8(self.take(n)?).map_err(|_| "invalid UTF-8")
    }

    pub fn word(&mut self, allow_empty: bool) -> Result<&'a str> {
        let s = self.text()?;
        if (!allow_empty && s.is_empty()) || s.len() > 96 || !s.chars().all(cyrillic) {
            return Err("invalid lexical atom");
        }
        Ok(s)
    }

    pub fn tags(&mut self) -> Result<Vec<&'a str>> {
        let n = self.count(512)?;
        let mut labels = Vec::with_capacity(n);
        for _ in 0..n {
            let t = self.text()?;
            if !t.starts_with(|c: char| c.is_ascii_uppercase())
                || !t.is_ascii()
                || labels.contains(&t)
            {
                return Err("invalid slot label");
            }
            labels.push(t);
        }
        Ok(labels)
    }
}

pub(super) fn cyrillic(c: char) -> bool {
    matches!(c, 'а'..='я' | 'ё')
}
