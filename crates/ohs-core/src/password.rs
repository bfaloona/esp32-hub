//! The hotspot password of LF-9 (hotspot password): made from hardware random bytes at the
//! first start, kept in one flash sector, and shown on the board's screen and serial log.
//! It never goes into `Hub`, so no page and no event line can show it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::flash::{Flash, WRITE_BYTES, crc32};

/// The symbols of a password: lowercase letters and digits without c, i, l, o, 0 and 1,
/// which look alike on the screen's 6x10 font or on a phone keyboard.
const ALPHABET: &[u8; 30] = b"abdefghjkmnpqrstuvwxyz23456789";
/// 13 symbols of 30 hold 63.8 bits.
const LENGTH: usize = 13;
const MAGIC: &[u8; 4] = b"HPW1";
/// The magic, the password, 3 zero bytes and a CRC-32 of the 20 bytes before it: whole
/// 4-byte words, as the ESP32-S3 flash writes them.
const RECORD_BYTES: usize = 24;
const _: () = assert!(RECORD_BYTES.is_multiple_of(WRITE_BYTES as usize));
const CRC_AT: usize = RECORD_BYTES - 4;

/// The hotspot password. `Debug` hides it; `reveal` is the one way to read it.
#[derive(Clone, PartialEq, Eq)]
pub struct HotspotPassword([u8; LENGTH]);

impl HotspotPassword {
    pub fn reveal(&self) -> &str {
        // Built only from ALPHABET, so always ASCII.
        core::str::from_utf8(&self.0).unwrap_or_default()
    }
}

impl fmt::Debug for HotspotPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HotspotPassword(..)")
    }
}

/// How a hotspot is secured. It has no `Default`: each firmware chooses.
#[derive(Clone, Copy, Debug)]
pub enum Security<'a> {
    Open,
    Wpa2(&'a HotspotPassword),
}

/// A password from 16 hardware random bytes, read as one number in base 30. The bias of
/// 2^128 mod 30^13 is under 10^-19.
pub fn generate(random: [u8; 16]) -> HotspotPassword {
    let mut number = u128::from_le_bytes(random);
    let mut symbols = [0u8; LENGTH];
    for symbol in &mut symbols {
        *symbol = ALPHABET[(number % ALPHABET.len() as u128) as usize];
        number /= ALPHABET.len() as u128;
    }
    HotspotPassword(symbols)
}

/// Where this start's password came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Read from flash: the same as the last start.
    Kept,
    /// The sector was blank: a new password, now kept.
    Made,
    /// The sector held something else (a damaged or old record): a new password, now kept.
    Replaced,
    /// The flash failed; the new password lasts this start only. The reason is for the log.
    ThisStartOnly(&'static str),
}

/// Read the password from a one-sector region, or keep `fresh` there. Every outcome gives a
/// password: the caller never opens the hotspot without one.
pub fn load<F: Flash>(flash: &mut F, fresh: HotspotPassword) -> (HotspotPassword, Origin) {
    let mut record = [0u8; RECORD_BYTES];
    if flash.read(0, &mut record).is_err() {
        return (fresh, Origin::ThisStartOnly("the flash could not be read"));
    }
    if let Some(kept) = decode(&record) {
        return (kept, Origin::Kept);
    }
    let blank = record.iter().all(|&byte| byte == 0xFF);
    if !blank && flash.erase_sector(0).is_err() {
        return (
            fresh,
            Origin::ThisStartOnly("the flash could not be erased"),
        );
    }
    let origin = if blank {
        Origin::Made
    } else {
        Origin::Replaced
    };
    keep(flash, fresh, origin)
}

/// Write `fresh` to a blank sector and read it back.
fn keep<F: Flash>(
    flash: &mut F,
    fresh: HotspotPassword,
    origin: Origin,
) -> (HotspotPassword, Origin) {
    if flash.write(0, &encode(&fresh)).is_err() {
        return (
            fresh,
            Origin::ThisStartOnly("the flash could not be written"),
        );
    }
    let mut back = [0u8; RECORD_BYTES];
    if flash.read(0, &mut back).is_err() || decode(&back).as_ref() != Some(&fresh) {
        return (
            fresh,
            Origin::ThisStartOnly("the password did not read back from flash"),
        );
    }
    (fresh, origin)
}

fn encode(password: &HotspotPassword) -> [u8; RECORD_BYTES] {
    let mut record = [0u8; RECORD_BYTES];
    record[..4].copy_from_slice(MAGIC);
    record[4..4 + LENGTH].copy_from_slice(&password.0);
    let crc = crc32(&record[..CRC_AT]);
    record[CRC_AT..].copy_from_slice(&crc.to_le_bytes());
    record
}

fn decode(record: &[u8; RECORD_BYTES]) -> Option<HotspotPassword> {
    let crc = u32::from_le_bytes(record[CRC_AT..].try_into().ok()?);
    let symbols: [u8; LENGTH] = record[4..4 + LENGTH].try_into().ok()?;
    let valid = &record[..4] == MAGIC
        && crc32(&record[..CRC_AT]) == crc
        && symbols.iter().all(|symbol| ALPHABET.contains(symbol));
    valid.then_some(HotspotPassword(symbols))
}

/// The screen with the password on its first line, in place of the mode line. A screen that
/// is off (no lines) stays off.
pub fn screen_with_password(mut lines: Vec<String>, password: &HotspotPassword) -> Vec<String> {
    if let Some(first) = lines.first_mut() {
        *first = format!("Pass {}", password.reveal());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flash::SECTOR_BYTES;
    use alloc::vec;

    /// One sector of flash in RAM with NOR rules: a write only clears bits.
    struct RamSector {
        bytes: Vec<u8>,
        read_fails: bool,
        /// Writes store these bytes in place of the data, as worn flash might.
        writes_garbled: bool,
        writes: usize,
    }

    #[derive(Debug)]
    struct Failed;

    impl RamSector {
        fn new() -> Self {
            RamSector {
                bytes: vec![0xFF; SECTOR_BYTES as usize],
                read_fails: false,
                writes_garbled: false,
                writes: 0,
            }
        }
    }

    impl Flash for RamSector {
        type Error = Failed;

        fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Failed> {
            if self.read_fails {
                return Err(Failed);
            }
            let at = offset as usize;
            buf.copy_from_slice(&self.bytes[at..at + buf.len()]);
            Ok(())
        }

        fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Failed> {
            assert!(
                offset.is_multiple_of(WRITE_BYTES)
                    && data.len().is_multiple_of(WRITE_BYTES as usize),
                "4-byte words"
            );
            self.writes += 1;
            for (i, &byte) in data.iter().enumerate() {
                let byte = if self.writes_garbled { 0x00 } else { byte };
                self.bytes[offset as usize + i] &= byte;
            }
            Ok(())
        }

        fn erase_sector(&mut self, offset: u32) -> Result<(), Failed> {
            assert_eq!(offset, 0);
            self.bytes.fill(0xFF);
            Ok(())
        }
    }

    // Invented fixtures: random bytes, not a password from any board.
    fn first() -> HotspotPassword {
        generate([7; 16])
    }

    fn second() -> HotspotPassword {
        generate([200; 16])
    }

    #[test]
    fn generate_uses_only_the_alphabet_and_13_characters() {
        for seed in [[0u8; 16], [0xFF; 16], [7; 16], [0x5A; 16]] {
            let password = generate(seed);
            assert_eq!(password.reveal().len(), 13);
            assert!(
                password.reveal().bytes().all(|b| ALPHABET.contains(&b)),
                "{}",
                password.reveal()
            );
        }
        for look_alike in b"cilo01IO" {
            assert!(!ALPHABET.contains(look_alike));
        }
    }

    #[test]
    fn generate_differs_for_different_bytes() {
        assert_ne!(first().reveal(), second().reveal());
        let mut one_bit = [7u8; 16];
        one_bit[0] ^= 1;
        assert_ne!(first().reveal(), generate(one_bit).reveal());
    }

    #[test]
    fn debug_does_not_show_the_password() {
        let password = first();
        let shown = alloc::format!("{password:?}");
        assert_eq!(shown, "HotspotPassword(..)");
    }

    #[test]
    fn a_blank_sector_gets_the_fresh_password_and_keeps_it() {
        let mut flash = RamSector::new();
        let (made, origin) = load(&mut flash, first());
        assert_eq!((made.reveal(), origin), (first().reveal(), Origin::Made));
        let (kept, origin) = load(&mut flash, second());
        assert_eq!((kept.reveal(), origin), (first().reveal(), Origin::Kept));
    }

    #[test]
    fn a_damaged_record_is_replaced_and_kept() {
        let mut flipped = RamSector::new();
        load(&mut flipped, first());
        flipped.bytes[6] ^= 0x01;
        let mut stale = RamSector::new();
        stale.bytes[..RECORD_BYTES].copy_from_slice(&[0x3C; RECORD_BYTES]);
        for mut flash in [flipped, stale] {
            let (password, origin) = load(&mut flash, second());
            assert_eq!(
                (password.reveal(), origin),
                (second().reveal(), Origin::Replaced)
            );
            let (again, origin) = load(&mut flash, first());
            assert_eq!((again.reveal(), origin), (second().reveal(), Origin::Kept));
        }
    }

    #[test]
    fn a_write_that_reads_back_wrong_is_for_this_start_only() {
        let mut flash = RamSector::new();
        flash.writes_garbled = true;
        let (password, origin) = load(&mut flash, first());
        assert_eq!(password.reveal(), first().reveal());
        assert!(matches!(origin, Origin::ThisStartOnly(_)));
    }

    #[test]
    fn a_read_error_is_for_this_start_only_and_writes_nothing() {
        let mut flash = RamSector::new();
        flash.read_fails = true;
        let (password, origin) = load(&mut flash, first());
        assert_eq!(password.reveal(), first().reveal());
        assert!(matches!(origin, Origin::ThisStartOnly(_)));
        assert_eq!(flash.writes, 0);
    }

    #[test]
    fn the_password_line_fits_the_screen() {
        let lines: Vec<String> = ["Hub core mode", "Msgs 0 new 0", "Nodes 0", "Batt --"]
            .map(String::from)
            .into();
        let shown = screen_with_password(lines, &first());
        assert_eq!(shown[0], alloc::format!("Pass {}", first().reveal()));
        assert_eq!(&shown[1..], ["Msgs 0 new 0", "Nodes 0", "Batt --"]);
        assert!(shown.iter().all(|line| line.chars().count() <= 21));
    }

    #[test]
    fn an_empty_screen_stays_empty() {
        assert!(screen_with_password(Vec::new(), &first()).is_empty());
    }
}
