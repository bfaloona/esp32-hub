//! The font blob: TrueType fonts by name, packed into one file by
//! `p4-hub/fonts/build_fonts.py`. The platform layer supplies the bytes.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// TrueType fonts by name.
pub struct FontBlob(pub Vec<(String, &'static [u8])>);

impl FontBlob {
    /// Parses the "P4FT" blob: u32 count, then (u32 offset, u32 size, 16-byte name) each.
    pub fn parse(blob: &'static [u8]) -> Option<Self> {
        if blob.len() < 8 || &blob[..4] != b"P4FT" {
            return None;
        }
        let u32_at = |i: usize| u32::from_le_bytes(blob[i..i + 4].try_into().unwrap()) as usize;
        let count = u32_at(4);
        let mut fonts = Vec::new();
        for n in 0..count {
            let e = 8 + n * 24;
            let (off, len) = (u32_at(e), u32_at(e + 4));
            let name = String::from_utf8_lossy(&blob[e + 8..e + 24])
                .trim_end_matches('\0')
                .to_string();
            fonts.push((name, blob.get(off..off + len)?));
        }
        Some(FontBlob(fonts))
    }
}
