//! The font blob: TrueType fonts by name, packed into one file by
//! `p4-hub/fonts/build_fonts.py`. The platform layer supplies the bytes.
//!
//! The bytes come from flash and may be anything: an empty partition, a file
//! cut short, or another image. The parser checks every number before it uses
//! it, and the board runs without the flash fonts when a check fails.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

const MAGIC: &[u8; 4] = b"P4FT";
/// The magic and the font count.
const HEADER_LEN: u64 = 8;
/// One table entry: u32 offset, u32 length, 16-byte name.
const ENTRY_LEN: u64 = 24;
/// More fonts than any build packs. A larger count is a corrupt blob.
const MAX_FONTS: u64 = 64;
/// The first bytes of a TrueType or OpenType file.
const FONT_TAGS: [&[u8; 4]; 4] = [&[0, 1, 0, 0], b"OTTO", b"true", b"ttcf"];

/// Why a blob was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontError {
    /// Shorter than the header.
    TooShort,
    /// The first four bytes are not "P4FT".
    Magic,
    /// The count is 0 or above `MAX_FONTS`.
    Count(u32),
    /// The table of `count` entries does not fit in the blob.
    Table(u32),
    /// Font `index` lies outside the blob or inside the table.
    Range { index: u32 },
    /// Font `index` does not start like a TrueType or OpenType file.
    NotAFont { index: u32 },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontError::TooShort => f.write_str("shorter than the header"),
            FontError::Magic => f.write_str("no P4FT magic"),
            FontError::Count(n) => write!(f, "font count {n} is not 1 to {MAX_FONTS}"),
            FontError::Table(n) => write!(f, "the table of {n} fonts does not fit"),
            FontError::Range { index } => write!(f, "font {index} lies outside the blob"),
            FontError::NotAFont { index } => write!(f, "font {index} is not a TrueType file"),
        }
    }
}

/// TrueType fonts by name.
pub struct FontBlob(pub Vec<(String, &'static [u8])>);

impl FontBlob {
    /// Parses the "P4FT" blob: u32 count, then (u32 offset, u32 size, 16-byte
    /// name) each, then the font files. Numbers are little-endian.
    pub fn parse(blob: &'static [u8]) -> Result<Self, FontError> {
        // All sums are in u64: the fields are u32, and `usize` is 32 bits on
        // the board, where a sum of two of them can wrap.
        let total = blob.len() as u64;
        if total < HEADER_LEN {
            return Err(FontError::TooShort);
        }
        if &blob[..4] != MAGIC {
            return Err(FontError::Magic);
        }
        let u32_at =
            |i: usize| u32::from_le_bytes([blob[i], blob[i + 1], blob[i + 2], blob[i + 3]]);
        let count = u32_at(4);
        if count == 0 || u64::from(count) > MAX_FONTS {
            return Err(FontError::Count(count));
        }
        let table_end = HEADER_LEN + u64::from(count) * ENTRY_LEN;
        if table_end > total {
            return Err(FontError::Table(count));
        }
        let mut fonts = Vec::new();
        for index in 0..count {
            // Inside the table, so inside the blob: the casts cannot cut.
            let entry = (HEADER_LEN + u64::from(index) * ENTRY_LEN) as usize;
            let (off, len) = (u64::from(u32_at(entry)), u64::from(u32_at(entry + 4)));
            if off < table_end || len < 4 || off + len > total {
                return Err(FontError::Range { index });
            }
            let font = &blob[off as usize..(off + len) as usize];
            if !FONT_TAGS.iter().any(|tag| font[..4] == tag[..]) {
                return Err(FontError::NotAFont { index });
            }
            let name = String::from_utf8_lossy(&blob[entry + 8..entry + 24])
                .trim_end_matches('\0')
                .to_string();
            fonts.push((name, font));
        }
        Ok(FontBlob(fonts))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use alloc::vec;

    use super::*;

    /// A blob with the given fonts, as `build_fonts.py` packs it.
    pub(crate) fn pack(fonts: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = vec![];
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(fonts.len() as u32).to_le_bytes());
        let mut offset = 8 + 24 * fonts.len();
        for (name, data) in fonts {
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            let mut field = [0u8; 16];
            field[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&field);
            offset += data.len();
        }
        for (_, data) in fonts {
            out.extend_from_slice(data);
        }
        out
    }

    const TTF: &[u8] = &[0, 1, 0, 0, 0xAA, 0xBB, 0xCC, 0xDD];
    const OTF: &[u8] = b"OTTO-and-more";

    fn good() -> Vec<u8> {
        pack(&[("latin", TTF), ("cjk", OTF)])
    }

    fn parse(blob: Vec<u8>) -> Result<FontBlob, FontError> {
        FontBlob::parse(blob.leak())
    }

    fn put_u32(blob: &mut [u8], at: usize, value: u32) {
        blob[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn a_good_blob_gives_each_font_by_name() {
        let fonts = parse(good()).unwrap().0;
        assert_eq!(fonts.len(), 2);
        assert_eq!((fonts[0].0.as_str(), fonts[0].1), ("latin", TTF));
        assert_eq!((fonts[1].0.as_str(), fonts[1].1), ("cjk", OTF));
    }

    #[test]
    fn a_good_blob_with_an_erased_partition_after_it_parses() {
        let mut blob = good();
        blob.extend_from_slice(&[0xFF; 4096]);
        assert_eq!(parse(blob).unwrap().0.len(), 2);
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
    fn a_blob_cut_short_is_refused_at_every_length() {
        let blob = good();
        for len in 0..blob.len() {
            let cut = blob[..len].to_vec();
            assert!(parse(cut).is_err(), "cut to {len} bytes");
        }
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
            let mut blob = good();
            put_u32(&mut blob, 4, count);
            assert_eq!(parse(blob).err(), Some(want), "count {count}");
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
            let mut blob = good();
            put_u32(&mut blob, 8 + 24 + at, value);
            assert_eq!(
                parse(blob).err(),
                Some(FontError::Range { index: 1 }),
                "field {at} = {value:#x}"
            );
        }
    }

    #[test]
    fn an_offset_and_a_length_that_wrap_in_32_bits_are_refused() {
        // 0xFFFF_FFF0 + 0x20 is 0x10 in 32-bit arithmetic: inside the blob.
        let mut blob = good();
        put_u32(&mut blob, 8, 0xFFFF_FFF0);
        put_u32(&mut blob, 12, 0x20);
        assert_eq!(parse(blob).err(), Some(FontError::Range { index: 0 }));
    }

    #[test]
    fn an_offset_into_the_table_is_refused() {
        let mut blob = good();
        put_u32(&mut blob, 8, 8);
        assert_eq!(parse(blob).err(), Some(FontError::Range { index: 0 }));
    }

    #[test]
    fn bytes_that_are_not_a_font_file_are_refused() {
        let blob = pack(&[("latin", TTF), ("junk", b"not a font")]);
        assert_eq!(parse(blob).err(), Some(FontError::NotAFont { index: 1 }));
    }
}
