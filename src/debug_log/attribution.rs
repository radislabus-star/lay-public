//! Diagnostic provenance only. A capture number identifies an attempt in one
//! run. It is not file order, evidence of delivery or a gap-free sequence.
use std::fs::File;
use std::io::Read;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) struct Stamp {
    seq: Option<NonZeroU64>,
    us: Option<NonZeroU64>,
}

impl Stamp {
    pub(super) fn capture() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self::at(&NEXT, SystemTime::now())
    }

    fn at(next: &AtomicU64, now: SystemTime) -> Self {
        let seq = next
            .fetch_update(Relaxed, Relaxed, |n| n.checked_add(1))
            .ok()
            .and_then(|n| NonZeroU64::new(n + 1));
        let us = now
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|t| t.as_micros().try_into().ok())
            .and_then(NonZeroU64::new);
        Self { seq, us }
    }
}

struct Identity {
    run: Option<String>,
    gnu_build_id: Option<String>,
}

impl Identity {
    fn read(random: std::io::Result<impl Read>, image: std::io::Result<impl Read>) -> Self {
        let mut bytes = [0; 16];
        let run = random
            .and_then(|mut source| source.read_exact(&mut bytes))
            .ok()
            .map(|()| format!("{:032x}", u128::from_be_bytes(bytes)));
        Self {
            run,
            gnu_build_id: image.ok().and_then(image_build_id),
        }
    }
}

// Linux little-endian ELF64. Only a linker-provided NT_GNU_BUILD_ID is an
// identity. Neither a version string nor a prefix hash proves the build.
fn image_build_id(image: impl Read) -> Option<String> {
    let mut prefix = Vec::new();
    image.take(32 * 1024).read_to_end(&mut prefix).ok()?;
    build_id(&prefix)
}

fn field<const N: usize>(data: &[u8], offset: usize) -> Option<[u8; N]> {
    data.get(offset..)?.get(..N)?.try_into().ok()
}

fn offset(data: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(field(data, at)?)).ok()
}

// ELF notes have a name and a descriptor, both padded to 4 bytes.
fn part(data: &[u8], size: u32) -> Option<(&[u8], &[u8])> {
    let len = usize::try_from(size).ok()?;
    let padded = len.checked_next_multiple_of(4)?;
    Some((data.get(..len)?, data.get(padded..)?))
}

fn build_id(image: &[u8]) -> Option<String> {
    if !image.starts_with(b"\x7fELF\x02\x01\x01")
        || !matches!(u16::from_le_bytes(field(image, 16)?), 2 | 3)
        || u32::from_le_bytes(field(image, 20)?) != 1
        || u16::from_le_bytes(field(image, 52)?) != 64
        || u16::from_le_bytes(field(image, 54)?) != 56
    {
        return None;
    }
    let start = offset(image, 32)?;
    let count = usize::from(u16::from_le_bytes(field(image, 56)?));
    if start < 64 || count == 0 {
        return None;
    }
    let table = image.get(start..)?.get(..count.checked_mul(56)?)?;
    let mut found = None;
    for header in table.chunks_exact(56) {
        if u32::from_le_bytes(field(header, 0)?) != 4 {
            continue;
        } // PT_NOTE
        let mut notes = image
            .get(offset(header, 8)?..)?
            .get(..offset(header, 32)?)?;
        while !notes.is_empty() {
            let ty = u32::from_le_bytes(field(notes, 8)?);
            let (name, rest) = part(notes.get(12..)?, u32::from_le_bytes(field(notes, 0)?))?;
            let (data, rest) = part(rest, u32::from_le_bytes(field(notes, 4)?))?;
            if ty == 3 && name == b"GNU\0" {
                if found.is_some()
                    || !matches!(data.len(), 8 | 16 | 20 | 32 | 64)
                    || data.iter().all(|b| *b == 0)
                {
                    return None;
                }
                found = Some(data);
            }
            notes = rest;
        }
    }
    let id = found?;
    let mut hex = String::with_capacity(id.len() * 2);
    for b in id {
        use std::fmt::Write;
        write!(&mut hex, "{b:02x}").ok()?;
    }
    Some(hex)
}

fn identity() -> &'static Identity {
    static RUN: OnceLock<Identity> = OnceLock::new();
    // Open the process image itself. The installation path might already
    // hold a different release. Both reads belong to the log worker.
    RUN.get_or_init(|| Identity::read(File::open("/dev/urandom"), File::open("/proc/self/exe")))
}

#[derive(serde::Serialize)]
struct Provenance<'a> {
    run: Option<&'a str>,
    gnu_build_id: Option<&'a str>,
    seq: Option<NonZeroU64>,
    us: Option<NonZeroU64>,
}

/// Preserve bytes and field order of existing producers. Plain strings,
/// malformed JSON and records with an existing stamp stay untouched.
pub(super) fn append(out: &mut String, line: &str, stamp: Stamp) -> Option<()> {
    let body = line.trim_end().strip_suffix('}')?;
    if body.contains(['\n', '\r']) {
        return None;
    }
    let record = serde_json::from_str::<serde_json::Value>(line).ok()?;
    if record.get("kind")?.as_str()?.trim().is_empty() || record.get("lay_trace").is_some() {
        return None;
    }
    let id = identity();
    let meta = serde_json::to_string(&Provenance {
        run: id.run.as_deref(),
        gnu_build_id: id.gnu_build_id.as_deref(),
        seq: stamp.seq,
        us: stamp.us,
    })
    .ok()?;
    out.push_str(body);
    out.push_str(",\"lay_trace\":");
    out.push_str(&meta);
    out.push_str(&line[body.len()..]);
    Some(())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
