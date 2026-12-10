//! A small ZIP writer and reader for the split machine export: many `.dst` files in one `.zip`.
//!
//! Entries are stored, not compressed: a DST file is short, and the pieces must come out the same
//! on every run, so the timestamps are fixed (1980-01-01 00:00) and the bytes never change. The
//! archive layout is the public one (PKWARE's APPNOTE.TXT): a local file header and the data for
//! each entry, then the central directory, then its end record.
//!
//! The caps keep a runaway design from making a huge archive, and keep the reader from trusting
//! sizes it reads: an archive from elsewhere may claim anything.

/// The most entries an archive may hold.
const MAX_ENTRIES: usize = 4096;
/// The longest entry name, in bytes.
const MAX_NAME: usize = 1024;
/// The most bytes one entry may hold.
const MAX_ENTRY: usize = 128 * 1024 * 1024;
/// The most bytes an archive may hold.
const MAX_TOTAL: usize = 512 * 1024 * 1024;
/// The fixed DOS time and date (1980-01-01 00:00).
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 0x0021;
/// The UTF-8 name flag (APPNOTE 4.4.4, bit 11).
const UTF8_FLAG: u16 = 0x0800;
/// Version needed to extract: 2.0.
const VERSION: u16 = 20;
/// Signature of a local file header, a central directory header and the end record.
const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;

/// The CRC-32 table (the reflected polynomial 0xEDB88320), made at compile time.
const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            bit += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC: [u32; 256] = crc_table();

/// The CRC-32 of `data`, as the ZIP format stores it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        let i = ((c ^ u32::from(*b)) & 0xFF) as usize;
        c = CRC[i] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*b.first()?, *b.get(1)?]))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([*b.first()?, *b.get(1)?, *b.get(2)?, *b.get(3)?]))
}

/// One entry as `stored` writes it.
struct Entry {
    /// Where the local file header starts.
    offset: u32,
    crc: u32,
    size: u32,
}

/// A zip holding `files` as stored entries, in this order. The bytes are the same on every run.
///
/// An entry that cannot be written (no name, a name over [`MAX_NAME`] bytes, over
/// [`MAX_ENTRY`] bytes) is left out; the archive stops growing at [`MAX_ENTRIES`] entries or
/// [`MAX_TOTAL`] bytes.
pub fn stored(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut entries: Vec<(String, Entry)> = Vec::new();
    let mut total = 0usize;
    for (name, data) in files {
        if entries.len() >= MAX_ENTRIES {
            break;
        }
        if name.is_empty() || name.len() > MAX_NAME || data.len() > MAX_ENTRY {
            continue;
        }
        let Some(sum) = total.checked_add(data.len()) else { break };
        if sum > MAX_TOTAL {
            break;
        }
        let (Ok(size), Ok(offset)) = (u32::try_from(data.len()), u32::try_from(out.len())) else { continue };
        total = sum;
        let crc = crc32(data);
        put_u32(&mut out, LOCAL);
        put_u16(&mut out, VERSION);
        put_u16(&mut out, UTF8_FLAG);
        put_u16(&mut out, 0);
        put_u16(&mut out, DOS_TIME);
        put_u16(&mut out, DOS_DATE);
        put_u32(&mut out, crc);
        put_u32(&mut out, size);
        put_u32(&mut out, size);
        put_u16(&mut out, u16::try_from(name.len()).unwrap_or(u16::MAX));
        put_u16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        entries.push((name.clone(), Entry { offset, crc, size }));
    }
    let Ok(central) = u32::try_from(out.len()) else { return out };
    for (name, e) in &entries {
        put_u32(&mut out, CENTRAL);
        put_u16(&mut out, VERSION);
        put_u16(&mut out, VERSION);
        put_u16(&mut out, UTF8_FLAG);
        put_u16(&mut out, 0);
        put_u16(&mut out, DOS_TIME);
        put_u16(&mut out, DOS_DATE);
        put_u32(&mut out, e.crc);
        put_u32(&mut out, e.size);
        put_u32(&mut out, e.size);
        put_u16(&mut out, u16::try_from(name.len()).unwrap_or(u16::MAX));
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u32(&mut out, 0);
        put_u32(&mut out, e.offset);
        out.extend_from_slice(name.as_bytes());
    }
    let Ok(size) = u32::try_from(out.len().saturating_sub(central as usize)) else { return out };
    let Ok(count) = u16::try_from(entries.len()) else { return out };
    put_u32(&mut out, END);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    put_u16(&mut out, count);
    put_u16(&mut out, count);
    put_u32(&mut out, size);
    put_u32(&mut out, central);
    put_u16(&mut out, 0);
    out
}

/// The entries of an archive made by [`stored`], in its order; `None` when the bytes are not one
/// (a bad signature, a truncated file, a size that does not fit, a CRC that does not match).
pub fn stored_entries(bytes: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let end = find_end(bytes)?;
    let count = usize::from(read_u16(bytes, end.checked_add(10)?)?);
    let size = usize::try_from(read_u32(bytes, end.checked_add(12)?)?).ok()?;
    let start = usize::try_from(read_u32(bytes, end.checked_add(16)?)?).ok()?;
    if count > MAX_ENTRIES {
        return None;
    }
    let cd_end = start.checked_add(size)?;
    if cd_end > end {
        return None;
    }
    let mut out = Vec::with_capacity(count.min(64));
    let mut at = start;
    for _ in 0..count {
        if read_u32(bytes, at)? != CENTRAL {
            return None;
        }
        let method = read_u16(bytes, at.checked_add(10)?)?;
        let crc = read_u32(bytes, at.checked_add(16)?)?;
        let packed = read_u32(bytes, at.checked_add(20)?)?;
        let unpacked = read_u32(bytes, at.checked_add(24)?)?;
        let name_len = usize::from(read_u16(bytes, at.checked_add(28)?)?);
        let extra = usize::from(read_u16(bytes, at.checked_add(30)?)?);
        let comment = usize::from(read_u16(bytes, at.checked_add(32)?)?);
        let local = usize::try_from(read_u32(bytes, at.checked_add(42)?)?).ok()?;
        if method != 0 || packed != unpacked || name_len > MAX_NAME {
            return None;
        }
        let name_at = at.checked_add(46)?;
        let name = bytes.get(name_at..name_at.checked_add(name_len)?)?;
        let name = std::str::from_utf8(name).ok()?.to_string();
        at = name_at.checked_add(name_len)?.checked_add(extra)?.checked_add(comment)?;
        if at > cd_end {
            return None;
        }
        if read_u32(bytes, local)? != LOCAL {
            return None;
        }
        let local_name = usize::from(read_u16(bytes, local.checked_add(26)?)?);
        let local_extra = usize::from(read_u16(bytes, local.checked_add(28)?)?);
        let data_at = local.checked_add(30)?.checked_add(local_name)?.checked_add(local_extra)?;
        let len = usize::try_from(packed).ok()?;
        if len > MAX_ENTRY {
            return None;
        }
        let data = bytes.get(data_at..data_at.checked_add(len)?)?.to_vec();
        if crc32(&data) != crc {
            return None;
        }
        out.push((name, data));
    }
    Some(out)
}

/// Where the end of central directory record starts: found from the end, since a comment (here
/// always empty) may follow it.
fn find_end(bytes: &[u8]) -> Option<usize> {
    let last = bytes.len().checked_sub(22)?;
    let first = last.saturating_sub(65_535);
    (first..=last).rev().find(|&at| read_u32(bytes, at) == Some(END))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(entries: &[(String, Vec<u8>)]) -> Vec<&str> {
        entries.iter().map(|(n, _)| n.as_str()).collect()
    }

    #[test]
    fn round_trips_small_and_large_entries_in_order() {
        let big = vec![0xABu8; 100 * 1024];
        let files = vec![("one.dst".to_string(), b"stitch".to_vec()), ("two.dst".to_string(), big.clone())];
        let bytes = stored(&files);
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert!(bytes.ends_with(&[0, 0]), "no archive comment");
        let back = stored_entries(&bytes).expect("a valid archive");
        assert_eq!(names(&back), ["one.dst", "two.dst"]);
        assert_eq!(back[0].1, b"stitch");
        assert_eq!(back[1].1, big);
    }

    #[test]
    fn an_empty_list_makes_an_empty_archive() {
        let bytes = stored(&[]);
        assert_eq!(&bytes[..4], b"PK\x05\x06");
        assert_eq!(stored_entries(&bytes), Some(vec![]));
    }

    #[test]
    fn a_utf8_name_survives() {
        let files = vec![("stitch_r1c2_é.dst".to_string(), vec![1, 2, 3])];
        let back = stored_entries(&stored(&files)).expect("a valid archive");
        assert_eq!(names(&back), ["stitch_r1c2_é.dst"]);
        assert_eq!(back[0].1, [1, 2, 3]);
    }

    #[test]
    fn the_crc_and_the_timestamp_are_what_the_format_says() {
        // "hello" (CRC-32 0x3610a686), whose name is 5 bytes: the CRC sits at byte 14 of the
        // local file header, the time and date at bytes 10 and 12.
        let bytes = stored(&[("hello".to_string(), b"hello".to_vec())]);
        assert_eq!(read_u32(&bytes, 14), Some(0x3610_a686));
        assert_eq!(read_u16(&bytes, 10), Some(DOS_TIME));
        assert_eq!(read_u16(&bytes, 12), Some(DOS_DATE));
        assert_eq!(crc32(b"hello"), 0x3610_a686);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn malformed_archives_are_refused_without_a_panic() {
        let bytes = stored(&[("a.dst".to_string(), b"abc".to_vec())]);
        // Truncated anywhere: never a panic.
        for cut in 0..bytes.len() {
            assert_eq!(stored_entries(&bytes[..cut]), None, "cut at {cut}");
        }
        // A wrong signature where the end record was.
        let mut bad = bytes.clone();
        let last = bad.len() - 22;
        bad[last] ^= 0xFF;
        assert_eq!(stored_entries(&bad), None);
        // An entry whose stored data is not what its CRC says.
        let mut bad = bytes.clone();
        let data = bad.len() - 22 - 46 - 5 - 3;
        bad[data] ^= 0xFF;
        assert_eq!(stored_entries(&bad), None);
        // The central directory claiming more bytes than the file holds.
        let mut bad = bytes;
        let at = bad.len() - 22 + 12;
        bad[at..at + 4].copy_from_slice(&0xFFFF_FF00u32.to_le_bytes());
        assert_eq!(stored_entries(&bad), None);
    }
}
