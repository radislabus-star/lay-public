//! Lossless expansion of the isolated Q73 crystal sections.

const WORD_LIMIT: usize = 16 * 1024 * 1024;
const STAT_LIMIT: usize = 32 * 1024 * 1024;
const ROLE_COUNT: usize = 193;
const STAT_HEADER_BYTES: usize = ROLE_COUNT * (4 + 4 + 6 * 2);
const TABLE_NAMES: [&str; 8] = ["sw", "lm", "c0", "c1", "c2", "c3", "c4", "c5"];

pub fn expand_words(b: &[u8]) -> Result<Vec<u8>, String> {
    let mut input = b
        .strip_prefix(b"Q73WORD2")
        .ok_or_else(|| "invalid Q73WORD2 magic".to_owned())?;
    let count_bytes = read(&mut input)?;
    let count =
        usize::try_from(u32::from_le_bytes(count_bytes)).map_err(|error| error.to_string())?;
    let minimum_role_bytes = ROLE_COUNT * 2;
    if count > (WORD_LIMIT - 12 - minimum_role_bytes) / 3 {
        return Err("Q73WORD1 expansion exceeds 16 MiB".to_owned());
    }
    if input.len() < minimum_role_bytes || count > (input.len() - minimum_role_bytes) / 4 {
        return Err("truncated Q73WORD2 word or role records".to_owned());
    }

    let mut out = Vec::new();
    reserve(&mut out, 12, WORD_LIMIT, "Q73WORD1 expansion")?;
    out.extend_from_slice(b"Q73WORD1");
    out.extend_from_slice(&count_bytes);
    let mut previous = 0..0;
    for index in 0..count {
        let common = u16::from_le_bytes(read(&mut input)?);
        let tail_len = u16::from_le_bytes(read(&mut input)?);
        if usize::from(common) > previous.len() {
            return Err(format!("word {}: prefix exceeds preceding word", index + 1));
        }
        let len = common
            .checked_add(tail_len)
            .filter(|&len| len != 0)
            .ok_or_else(|| format!("word {}: length outside 1..=65535", index + 1))?;
        let tail = take(&mut input, usize::from(tail_len))?;
        let word_start = out.len() + 2;
        let end = word_start + usize::from(len);
        reserve(&mut out, end, WORD_LIMIT, "Q73WORD1 expansion")?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_within(previous.start..previous.start + usize::from(common));
        out.extend_from_slice(tail);
        let word = &out[word_start..end];
        std::str::from_utf8(word).map_err(|error| format!("word {}: {error}", index + 1))?;
        if word <= &out[previous.clone()] {
            return Err(format!("word {}: words must strictly increase", index + 1));
        }
        previous = word_start..end;
    }

    let role_wire = input;
    let mut roles: [&[u8]; ROLE_COUNT] = [&[]; ROLE_COUNT];
    for (index, tag) in roles.iter_mut().enumerate() {
        let [len] = read(&mut input)?;
        *tag = take(&mut input, usize::from(len))?;
        if tag.is_empty() || !tag.is_ascii() {
            return Err(format!("role {index}: expected a nonempty ASCII tag"));
        }
    }
    if !input.is_empty() {
        return Err("trailing bytes in Q73WORD2".to_owned());
    }
    roles.sort_unstable();
    if roles.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("duplicate role tag in Q73WORD2".to_owned());
    }
    let end = out.len() + role_wire.len();
    reserve(&mut out, end, WORD_LIMIT, "Q73WORD1 expansion")?;
    out.extend_from_slice(role_wire);
    Ok(out)
}

pub fn expand_stats(b: &[u8]) -> Result<Vec<u8>, String> {
    let mut input = b
        .strip_prefix(b"Q73STAT2")
        .ok_or_else(|| "invalid Q73STAT2 magic".to_owned())?;
    let header = take(&mut input, STAT_HEADER_BYTES)?;
    let mut out = Vec::new();
    reserve(&mut out, 8 + header.len(), STAT_LIMIT, "Q73STAT1 expansion")?;
    out.extend_from_slice(b"Q73STAT1");
    out.extend_from_slice(header);

    for (index, name) in TABLE_NAMES.into_iter().enumerate() {
        let count_bytes = read(&mut input)?;
        let count = usize::try_from(u32::from_le_bytes(count_bytes))
            .map_err(|error| format!("{name}: {error}"))?;
        let body_start = out.len() + 4;
        let end = count
            .checked_mul(8)
            .and_then(|bytes| body_start.checked_add(bytes))
            .filter(|&end| end <= STAT_LIMIT)
            .ok_or_else(|| format!("{name}: Q73STAT1 expansion exceeds 32 MiB"))?;
        let following_headers = (TABLE_NAMES.len() - index - 1) * 4;
        if count > input.len().saturating_sub(following_headers) / 2 {
            return Err(format!("{name}: truncated delta/count pairs"));
        }

        reserve(&mut out, end, STAT_LIMIT, "Q73STAT1 expansion")?;
        out.extend_from_slice(&count_bytes);
        out.resize(end, 0);
        let (keys, values) = out[body_start..end].split_at_mut(count * 4);
        let mut previous = 0_u32;
        for (index, (key, value)) in keys
            .chunks_exact_mut(4)
            .zip(values.chunks_exact_mut(4))
            .enumerate()
        {
            let delta =
                read_uleb(&mut input).map_err(|error| format!("{name}[{index}] delta: {error}"))?;
            let frequency =
                read_uleb(&mut input).map_err(|error| format!("{name}[{index}] count: {error}"))?;
            if delta == 0 || frequency == 0 {
                return Err(format!("{name}[{index}]: delta and count must be positive"));
            }
            previous = previous
                .checked_add(delta)
                .ok_or_else(|| format!("{name}[{index}]: key overflow"))?;
            key.copy_from_slice(&previous.to_le_bytes());
            value.copy_from_slice(&frequency.to_le_bytes());
        }
    }
    if !input.is_empty() {
        return Err("trailing bytes in Q73STAT2".to_owned());
    }
    Ok(out)
}

fn read_uleb(input: &mut &[u8]) -> Result<u32, &'static str> {
    let mut value = 0;
    for index in 0..5 {
        let Some((&byte, rest)) = (*input).split_first() else {
            return Err("truncated unsigned LEB128");
        };
        *input = rest;
        if index == 4 && byte > 0x0f {
            return Err("unsigned LEB128 exceeds u32");
        }
        let payload = byte & 0x7f;
        value |= u32::from(payload) << (7 * index);
        if byte & 0x80 == 0 {
            if index != 0 && payload == 0 {
                return Err("noncanonical unsigned LEB128");
            }
            return Ok(value);
        }
    }
    Err("unsigned LEB128 exceeds u32")
}

fn reserve(out: &mut Vec<u8>, end: usize, limit: usize, name: &str) -> Result<(), String> {
    if end > limit {
        return Err(format!("{name} exceeds {limit} bytes"));
    }
    if end > out.capacity() {
        let capacity = out.capacity().saturating_mul(2).max(end).min(limit);
        out.try_reserve_exact(capacity - out.len())
            .map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

fn read<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    let (&bytes, rest) = (*input)
        .split_first_chunk::<N>()
        .ok_or_else(|| "truncated Q73 section".to_owned())?;
    *input = rest;
    Ok(bytes)
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> Result<&'a [u8], String> {
    let (bytes, rest) = (*input)
        .split_at_checked(len)
        .ok_or_else(|| "truncated Q73 section".to_owned())?;
    *input = rest;
    Ok(bytes)
}
