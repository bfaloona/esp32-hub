//! Flash as a record keeper sees it, and the checksum those records carry.

pub const SECTOR_BYTES: u32 = 4096;
/// Writes start on a word and cover whole words: esp-storage's `WRITE_SIZE` on the ESP32-S3.
pub const WRITE_BYTES: u32 = 4;

/// Flash as a record keeper sees it. Offsets count from the first byte of the keeper's
/// region. A write can only clear bits and covers whole [`WRITE_BYTES`] words; an erase sets a
/// whole sector to 0xFF.
pub trait Flash {
    type Error: core::fmt::Debug;
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Self::Error>;
    /// Erase the sector that starts at `offset`.
    fn erase_sector(&mut self, offset: u32) -> Result<(), Self::Error>;
}

/// CRC-32 (IEEE 802.3, the zip and Ethernet checksum).
#[doc(hidden)]
pub fn crc32(data: &[u8]) -> u32 {
    crc32_parts(data, &[])
}

/// The CRC-32 of `first` followed by `second`, without joining them.
#[doc(hidden)]
pub fn crc32_parts(first: &[u8], second: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in first.iter().chain(second) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_of_123456789_is_cbf43926() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
