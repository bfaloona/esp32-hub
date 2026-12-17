//! The font file: TrueType fonts by script name, packed into one file by
//! `p4-hub/fonts/build_fonts.py`. The platform layer supplies the bytes.
//!
//! The bytes come from flash and may be anything: an empty partition, a file
//! cut short, an older format, or another image. The parser checks the version,
//! the length, the checksum and every number before it uses a font, and the
//! board runs without the flash fonts when a check fails.
//!
//! Format 2, numbers little-endian:
//!
//! | Offset | Field |
//! |---|---|
//! | 0 | magic "P4FT" |
//! | 4 | u32 format version (2) |
//! | 8 | u32 length of the whole file |
//! | 12 | u32 CRC-32 (as zlib) of the bytes from offset 16 to the end |
//! | 16 | u32 font count |
//! | 20 | 16-byte name of the font set, padded with zeros |
//! | 36 | one entry for each font: u32 offset, u32 length, 16-byte script name |
//! | | the font files, each padded to 4 bytes |

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

const MAGIC: &[u8; 4] = b"P4FT";
/// The format this parser reads. `build_fonts.py` writes the same number.
pub const FORMAT_VERSION: u32 = 2;
/// Where each header field starts.
pub(crate) const VERSION_AT: usize = 4;
pub(crate) const LENGTH_AT: usize = 8;
const CHECKSUM_AT: usize = 12;
const COUNT_AT: usize = 16;
const SET_NAME_AT: usize = 20;
/// The header ends after the set name.
const HEADER_LEN: u64 = (SET_NAME_AT + NAME_LEN) as u64;
/// The checksum covers the file from here on.
const CHECKED_FROM: usize = COUNT_AT;
/// One table entry: u32 offset, u32 length, 16-byte name.
const ENTRY_LEN: u64 = 24;
const NAME_LEN: usize = 16;
/// More fonts than any build packs. A larger count is a corrupt file.
const MAX_FONTS: u64 = 64;
/// The first bytes of a TrueType or OpenType file.
const FONT_TAGS: [&[u8; 4]; 4] = [&[0, 1, 0, 0], b"OTTO", b"true", b"ttcf"];

/// Why a font file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontError {
    /// Shorter than the header.
    TooShort,
    /// The first four bytes are not "P4FT".
    Magic,
    /// Another format version than `FORMAT_VERSION`.
    Version(u32),
    /// The length in the header is shorter than the header, or longer than
    /// the bytes that are there.
    Length { stated: u32, have: u32 },
    /// The bytes do not give the checksum in the header.
    Checksum { stated: u32, found: u32 },
    /// The count is 0 or above `MAX_FONTS`.
    Count(u32),
    /// The table of `count` entries does not fit in the file.
    Table(u32),
    /// Font `index` lies outside the file or inside the table.
    Range { index: u32 },
    /// Font `index` does not start like a TrueType or OpenType file.
    NotAFont { index: u32 },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontError::TooShort => f.write_str("shorter than the header"),
            FontError::Magic => f.write_str("no P4FT magic"),
            FontError::Version(n) => {
                write!(
                    f,
                    "format version {n}, this firmware reads {FORMAT_VERSION}"
                )
            }
            FontError::Length { stated, have } => {
                write!(f, "the header gives {stated} bytes, {have} are there")
            }
            FontError::Checksum { stated, found } => {
                write!(f, "checksum {found:08x}, the header gives {stated:08x}")
            }
            FontError::Count(n) => write!(f, "font count {n} is not 1 to {MAX_FONTS}"),
            FontError::Table(n) => write!(f, "the table of {n} fonts does not fit"),
            FontError::Range { index } => write!(f, "font {index} lies outside the file"),
            FontError::NotAFont { index } => write!(f, "font {index} is not a TrueType file"),
        }
    }
}

/// CRC-32 as zlib computes it, eight bytes in one step. The font file is
/// megabytes long and the check runs at every boot, so one byte in one step
/// was too slow.
const CRC_TABLES: [[u32; 256]; 8] = {
    let mut tables = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        tables[0][i] = c;
        i += 1;
    }
    let mut t = 1;
    while t < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = tables[t - 1][i];
            tables[t][i] = (prev >> 8) ^ tables[0][(prev & 0xFF) as usize];
            i += 1;
        }
        t += 1;
    }
    tables
};

/// CRC-32 of `bytes`, the same value as Python's `zlib.crc32`.
pub fn crc32(bytes: &[u8]) -> u32 {
    crc32_update(0, bytes)
}

/// The CRC-32 of `bytes` that follow bytes whose CRC-32 was `crc`: chunks
/// give the same result as the whole.
pub fn crc32_update(crc: u32, bytes: &[u8]) -> u32 {
    let t = &CRC_TABLES;
    let mut crc = !crc;
    let (chunks, rest) = bytes.as_chunks::<8>();
    for c in chunks {
        let lo = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) ^ crc;
        let hi = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        crc = t[7][(lo & 0xFF) as usize]
            ^ t[6][((lo >> 8) & 0xFF) as usize]
            ^ t[5][((lo >> 16) & 0xFF) as usize]
            ^ t[4][(lo >> 24) as usize]
            ^ t[3][(hi & 0xFF) as usize]
            ^ t[2][((hi >> 8) & 0xFF) as usize]
            ^ t[1][((hi >> 16) & 0xFF) as usize]
            ^ t[0][(hi >> 24) as usize];
    }
    for &b in rest {
        crc = t[0][((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// The little-endian u32 at `at`. `bytes` must hold it.
pub(crate) fn le_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A name field: the text up to the first zero byte. An app puts a name into
/// a C string, which cannot hold a zero byte.
fn name_at(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_string()
}

/// The fonts of one font set, by script name, in fallback order.
pub struct FontBlob {
    set: String,
    fonts: Vec<(String, &'static [u8])>,
}

impl FontBlob {
    /// Checks and reads a font file. `blob` may be longer than the file: a
    /// flash partition has erased bytes after it.
    pub fn parse(blob: &'static [u8]) -> Result<Self, FontError> {
        // All sums are in u64: the fields are u32, and `usize` is 32 bits on
        // the board, where a sum of two of them can wrap.
        if (blob.len() as u64) < HEADER_LEN {
            return Err(FontError::TooShort);
        }
        if &blob[..4] != MAGIC {
            return Err(FontError::Magic);
        }
        let u32_at = |i: usize| le_u32(blob, i);
        let version = u32_at(VERSION_AT);
        if version != FORMAT_VERSION {
            return Err(FontError::Version(version));
        }
        let stated = u32_at(LENGTH_AT);
        let total = u64::from(stated);
        if total < HEADER_LEN || total > blob.len() as u64 {
            return Err(FontError::Length {
                stated,
                have: blob.len().min(u32::MAX as usize) as u32,
            });
        }
        // Inside the slice, so the cast cannot cut.
        let blob = &blob[..total as usize];
        let (stated, found) = (u32_at(CHECKSUM_AT), crc32(&blob[CHECKED_FROM..]));
        if stated != found {
            return Err(FontError::Checksum { stated, found });
        }
        // The checksum proves the bytes are the ones the build tool wrote. The
        // checks below guard against a tool that wrote a wrong table.
        let count = u32_at(COUNT_AT);
        if count == 0 || u64::from(count) > MAX_FONTS {
            return Err(FontError::Count(count));
        }
        let table_end = HEADER_LEN + u64::from(count) * ENTRY_LEN;
        if table_end > total {
            return Err(FontError::Table(count));
        }
        let mut fonts = Vec::new();
        for index in 0..count {
            // Inside the table, so inside the file: the casts cannot cut.
            let entry = (HEADER_LEN + u64::from(index) * ENTRY_LEN) as usize;
            let (off, len) = (u64::from(u32_at(entry)), u64::from(u32_at(entry + 4)));
            if off < table_end || len < 4 || off + len > total {
                return Err(FontError::Range { index });
            }
            let font = &blob[off as usize..(off + len) as usize];
            if !FONT_TAGS.iter().any(|tag| font[..4] == tag[..]) {
                return Err(FontError::NotAFont { index });
            }
            fonts.push((name_at(&blob[entry + 8..entry + 8 + NAME_LEN]), font));
        }
        Ok(FontBlob {
            set: name_at(&blob[SET_NAME_AT..SET_NAME_AT + NAME_LEN]),
            fonts,
        })
    }

    /// The name of the font set that the build tool packed.
    pub fn set(&self) -> &str {
        &self.set
    }

    /// Each script's name and font file, in fallback order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &'static [u8])> {
        self.fonts.iter().map(|(name, font)| (name.as_str(), *font))
    }

    /// True: the font file carries a font for this script.
    pub fn has(&self, script: &str) -> bool {
        self.fonts.iter().any(|(name, _)| name == script)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use alloc::vec;

    use super::*;

    /// A font file with the given fonts, as `build_fonts.py` packs it.
    pub(crate) fn pack(fonts: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = vec![];
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&[0; 8]); // length and checksum, set by `seal`
        out.extend_from_slice(&(fonts.len() as u32).to_le_bytes());
        let mut set = [0u8; NAME_LEN];
        set[..4].copy_from_slice(b"test");
        out.extend_from_slice(&set);
        let mut offset = HEADER_LEN as usize + ENTRY_LEN as usize * fonts.len();
        for (name, data) in fonts {
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            let mut field = [0u8; NAME_LEN];
            field[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&field);
            offset += data.len();
        }
        for (_, data) in fonts {
            out.extend_from_slice(data);
        }
        seal(&mut out);
        out
    }

    /// Write the length and the checksum that fit the bytes.
    pub(crate) fn seal(blob: &mut [u8]) {
        let len = blob.len() as u32;
        put_u32(blob, LENGTH_AT, len);
        let crc = crc32(&blob[CHECKED_FROM..]);
        put_u32(blob, CHECKSUM_AT, crc);
    }

    const TTF: &[u8] = &[0, 1, 0, 0, 0xAA, 0xBB, 0xCC, 0xDD];
    const OTF: &[u8] = b"OTTO-and-more";
    /// The first entry of the table.
    const ENTRY_0: usize = HEADER_LEN as usize;
    const ENTRY_1: usize = ENTRY_0 + ENTRY_LEN as usize;

    fn good() -> Vec<u8> {
        pack(&[("latin", TTF), ("cjk", OTF)])
    }

    fn parse(blob: Vec<u8>) -> Result<FontBlob, FontError> {
        FontBlob::parse(blob.leak())
    }

    fn put_u32(blob: &mut [u8], at: usize, value: u32) {
        blob[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// A good file with one field changed and the checksum made to fit, as
    /// a build tool with a fault would write it.
    fn sealed_with(at: usize, value: u32) -> Vec<u8> {
        let mut blob = good();
        put_u32(&mut blob, at, value);
        seal(&mut blob);
        blob
    }

    #[test]
    fn crc32_gives_the_zlib_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // Longer than one 8-byte step, with a rest.
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn crc32_in_parts_gives_the_whole_value() {
        let text = b"The quick brown fox jumps over the lazy dog";
        let (a, b) = text.split_at(13);
        assert_eq!(crc32_update(crc32(a), b), crc32(text));
    }

    #[test]
    fn a_good_file_gives_each_font_by_script_and_the_set_name() {
        let fonts = parse(good()).unwrap();
        assert_eq!(fonts.set(), "test");
        let list: Vec<_> = fonts.iter().collect();
        assert_eq!(list, [("latin", TTF), ("cjk", OTF)]);
        assert!(fonts.has("cjk"));
        assert!(!fonts.has("arabic"));
    }

    #[test]
    fn a_name_ends_at_its_first_zero_byte() {
        let mut blob = good();
        blob[SET_NAME_AT..SET_NAME_AT + 5].copy_from_slice(b"ab\0cd");
        blob[ENTRY_0 + 8..ENTRY_0 + 13].copy_from_slice(b"la\0in");
        seal(&mut blob);
        let fonts = parse(blob).unwrap();
        assert_eq!(fonts.set(), "ab");
        assert_eq!(fonts.iter().next().unwrap().0, "la");
    }

    #[test]
    fn a_good_file_with_an_erased_partition_after_it_parses() {
        let mut blob = good();
        blob.extend_from_slice(&[0xFF; 4096]);
        assert_eq!(parse(blob).unwrap().iter().count(), 2);
    }

    #[test]
    fn an_empty_or_erased_partition_is_refused() {
        assert_eq!(parse(vec![]).err(), Some(FontError::TooShort));
        assert_eq!(
            parse(vec![b'P', b'4', b'F']).err(),
            Some(FontError::TooShort)
        );
        assert_eq!(parse(vec![0xFF; 4096]).err(), Some(FontError::Magic));
    }

    #[test]
    fn a_file_cut_short_is_refused_at_every_length() {
        let blob = good();
        for len in 0..blob.len() {
            let cut = blob[..len].to_vec();
            let want_length_error = len >= HEADER_LEN as usize;
            match parse(cut).err() {
                Some(FontError::Length { stated, have }) => {
                    assert!(want_length_error, "cut to {len} bytes");
                    assert_eq!((stated, have), (blob.len() as u32, len as u32));
                }
                Some(FontError::TooShort) => assert!(!want_length_error, "cut to {len} bytes"),
                other => panic!("cut to {len} bytes: {other:?}"),
            }
        }
    }

    #[test]
    fn a_changed_byte_is_refused_wherever_it_is() {
        let good = good();
        for at in 0..good.len() {
            let mut blob = good.clone();
            blob[at] ^= 0x04;
            assert!(parse(blob).is_err(), "byte {at} changed");
        }
        // A byte in a font: only the checksum can catch it.
        let mut blob = good.clone();
        let last = blob.len() - 1;
        blob[last] ^= 0x80;
        assert!(matches!(
            parse(blob).err(),
            Some(FontError::Checksum { .. })
        ));
    }

    #[test]
    fn another_format_version_is_refused() {
        for version in [0, 1, 3, u32::MAX] {
            assert_eq!(
                parse(sealed_with(VERSION_AT, version)).err(),
                Some(FontError::Version(version))
            );
        }
        // A file of format 1 has its font count where the version is now.
        let mut old = vec![];
        old.extend_from_slice(b"P4FT");
        old.extend_from_slice(&6u32.to_le_bytes());
        old.extend_from_slice(&[0; 200]);
        assert_eq!(parse(old).err(), Some(FontError::Version(6)));
    }

    #[test]
    fn a_wrong_length_is_refused() {
        let len = good().len() as u32;
        for stated in [0, HEADER_LEN as u32 - 1, len + 1, u32::MAX] {
            let mut blob = good();
            put_u32(&mut blob, LENGTH_AT, stated);
            assert_eq!(
                parse(blob).err(),
                Some(FontError::Length { stated, have: len }),
                "stated {stated}"
            );
        }
        // Shorter than the file but inside it: the checksum does not fit.
        let mut blob = good();
        put_u32(&mut blob, LENGTH_AT, len - 1);
        assert!(matches!(
            parse(blob).err(),
            Some(FontError::Checksum { .. })
        ));
    }

    #[test]
    fn a_wrong_count_is_refused() {
        for (count, want) in [
            (0, FontError::Count(0)),
            (3, FontError::Table(3)),
            (64, FontError::Table(64)),
            (65, FontError::Count(65)),
            (u32::MAX, FontError::Count(u32::MAX)),
        ] {
            assert_eq!(
                parse(sealed_with(COUNT_AT, count)).err(),
                Some(want),
                "count {count}"
            );
        }
    }

    #[test]
    fn an_offset_or_a_length_past_the_end_is_refused() {
        let len = good().len() as u32;
        // (field position in entry 1, value)
        for (at, value) in [
            (0, len),
            (0, u32::MAX),
            (0, u32::MAX - 3),
            (4, len),
            (4, u32::MAX),
            (4, 0),
        ] {
            assert_eq!(
                parse(sealed_with(ENTRY_1 + at, value)).err(),
                Some(FontError::Range { index: 1 }),
                "field {at} = {value:#x}"
            );
        }
    }

    #[test]
    fn an_offset_and_a_length_that_wrap_in_32_bits_are_refused() {
        // 0xFFFF_FFF0 + 0x20 is 0x10 in 32-bit arithmetic: inside the file.
        let mut blob = good();
        put_u32(&mut blob, ENTRY_0, 0xFFFF_FFF0);
        put_u32(&mut blob, ENTRY_0 + 4, 0x20);
        seal(&mut blob);
        assert_eq!(parse(blob).err(), Some(FontError::Range { index: 0 }));
    }

    #[test]
    fn an_offset_into_the_table_is_refused() {
        assert_eq!(
            parse(sealed_with(ENTRY_0, HEADER_LEN as u32)).err(),
            Some(FontError::Range { index: 0 })
        );
    }

    #[test]
    fn bytes_that_are_not_a_font_file_are_refused() {
        let blob = pack(&[("latin", TTF), ("junk", b"not a font")]);
        assert_eq!(parse(blob).err(), Some(FontError::NotAFont { index: 1 }));
    }
}
