//! The message log: kept messages in flash, so they survive a restart.
//!
//! The log is a ring of fixed 256-byte slots, 16 to a 4 KiB sector. Each slot holds one
//! message with a sequence number and a checksum. A slot that a power loss cut off, or a
//! sector that an erase left half done, fails its checksum and is skipped; no other slot
//! depends on it. At start the log reads every slot and gives back the newest
//! [`MAX_MESSAGES`]. When the write position reaches a sector that is not blank, the log
//! erases it first, which drops the 16 oldest slots of a ring of 2,032.

use alloc::string::String;
use alloc::vec::Vec;

use crate::heard::{MAX_NAME_BYTES, MAX_TEXT_BYTES};
use crate::store::MAX_MESSAGES;

pub const SECTOR_BYTES: u32 = 4096;
pub const SLOT_BYTES: u32 = 256;
/// Writes start on a word and cover whole words: esp-storage's `WRITE_SIZE` on the ESP32-S3.
pub const WRITE_BYTES: u32 = 4;
/// The `hub` partition has 128 sectors; the last one is kept for other settings.
pub const LOG_SECTORS: u32 = 127;

/// Flash as the log sees it. Offsets count from the log's first byte. A write can only
/// clear bits and covers whole [`WRITE_BYTES`] words; an erase sets a whole sector to 0xFF.
pub trait Flash {
    type Error: core::fmt::Debug;
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Self::Error>;
    /// Erase the sector that starts at `offset`.
    fn erase_sector(&mut self, offset: u32) -> Result<(), Self::Error>;
}

/// One message as the log keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMessage {
    pub sender: String,
    pub text: String,
    pub sent_unix: u32,
    pub hops: u8,
}

/// What [`MessageLog::append`] had to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Appended {
    Written,
    /// The slot's sector was erased first, which takes tens of milliseconds.
    ErasedFirst,
}

pub struct MessageLog {
    next_slot: u32,
    next_seq: u32,
}

const MAGIC: u8 = 0xA5;
/// A later layout gets a new number, so its slots read as not valid, never as garbage.
const VERSION: u8 = 1;
const HEADER: usize = 12;
const SLOT: usize = SLOT_BYTES as usize;
const SLOTS_PER_SECTOR: u32 = SECTOR_BYTES / SLOT_BYTES;
const SLOTS: u32 = LOG_SECTORS * SLOTS_PER_SECTOR;

impl MessageLog {
    /// Read the log. Gives the newest [`MAX_MESSAGES`] messages, oldest first.
    pub fn open<F: Flash>(flash: &mut F) -> Result<(MessageLog, Vec<SavedMessage>), F::Error> {
        let mut slot_buf = [0u8; SLOT];
        // (sequence number, slot) of the newest valid slots; decoding every slot at once
        // would not fit in the board's heap.
        let mut newest: Vec<(u32, u32)> = Vec::with_capacity(MAX_MESSAGES);
        for slot in 0..SLOTS {
            flash.read(slot * SLOT_BYTES, &mut slot_buf)?;
            let Some(seq) = valid_seq(&slot_buf) else {
                continue;
            };
            if newest.len() < MAX_MESSAGES {
                newest.push((seq, slot));
            } else if let Some(oldest) = newest.iter_mut().min_by_key(|(s, _)| *s)
                && seq > oldest.0
            {
                *oldest = (seq, slot);
            }
        }
        newest.sort_unstable();
        let log = match newest.last() {
            Some(&(seq, slot)) => MessageLog {
                next_slot: (slot + 1) % SLOTS,
                next_seq: seq.wrapping_add(1),
            },
            None => MessageLog {
                next_slot: 0,
                next_seq: 0,
            },
        };
        let mut messages = Vec::with_capacity(newest.len());
        for (_, slot) in newest {
            flash.read(slot * SLOT_BYTES, &mut slot_buf)?;
            messages.extend(decode_payload(&slot_buf));
        }
        Ok((log, messages))
    }

    /// Write one message in the next free slot. A sector is erased when the write reaches
    /// its first slot and it is not blank; a slot that is not blank inside a sector (left by
    /// a cut-off write) is skipped.
    pub fn append<F: Flash>(
        &mut self,
        flash: &mut F,
        message: &SavedMessage,
    ) -> Result<Appended, F::Error> {
        let record = encode(self.next_seq, message);
        let mut erased = false;
        loop {
            let slot = self.next_slot;
            self.next_slot = (slot + 1) % SLOTS;
            if slot.is_multiple_of(SLOTS_PER_SECTOR) {
                if !sector_is_blank(flash, slot)? {
                    flash.erase_sector(slot * SLOT_BYTES)?;
                    erased = true;
                }
            } else if !slot_is_blank(flash, slot)? {
                continue;
            }
            flash.write(slot * SLOT_BYTES, &record)?;
            self.next_seq = self.next_seq.wrapping_add(1);
            return Ok(if erased {
                Appended::ErasedFirst
            } else {
                Appended::Written
            });
        }
    }
}

fn slot_is_blank<F: Flash>(flash: &mut F, slot: u32) -> Result<bool, F::Error> {
    let mut buf = [0u8; SLOT];
    flash.read(slot * SLOT_BYTES, &mut buf)?;
    Ok(buf.iter().all(|&b| b == 0xFF))
}

fn sector_is_blank<F: Flash>(flash: &mut F, first_slot: u32) -> Result<bool, F::Error> {
    for slot in first_slot..first_slot + SLOTS_PER_SECTOR {
        if !slot_is_blank(flash, slot)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Header: magic, version, payload length (u16), sequence number (u32), CRC-32 (u32) over
/// the first 8 bytes and the payload. Payload: sender length, sender, text length, text,
/// `sent_unix` (u32), hops. Numbers are little-endian.
fn encode(seq: u32, message: &SavedMessage) -> Vec<u8> {
    let sender = &message.sender.as_bytes()[..message.sender.len().min(MAX_NAME_BYTES)];
    let text = &message.text.as_bytes()[..message.text.len().min(MAX_TEXT_BYTES)];
    let payload_len = 1 + sender.len() + 1 + text.len() + 4 + 1;
    let mut out = Vec::with_capacity(HEADER + payload_len);
    out.extend_from_slice(&[MAGIC, VERSION]);
    out.extend_from_slice(&(payload_len as u16).to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.push(sender.len() as u8);
    out.extend_from_slice(sender);
    out.push(text.len() as u8);
    out.extend_from_slice(text);
    out.extend_from_slice(&message.sent_unix.to_le_bytes());
    out.push(message.hops);
    let crc = crc32_parts(&out[..8], &out[HEADER..]);
    out[8..HEADER].copy_from_slice(&crc.to_le_bytes());
    // Whole words; 0xFF leaves the flash bits as erased.
    out.resize(out.len().next_multiple_of(WRITE_BYTES as usize), 0xFF);
    out
}

/// The slot's sequence number, if its header and checksum hold.
fn valid_seq(slot: &[u8; SLOT]) -> Option<u32> {
    if slot[0] != MAGIC || slot[1] != VERSION {
        return None;
    }
    let len = usize::from(u16::from_le_bytes([slot[2], slot[3]]));
    if len > SLOT - HEADER {
        return None;
    }
    let crc = u32::from_le_bytes(slot[8..HEADER].try_into().ok()?);
    if crc32_parts(&slot[..8], &slot[HEADER..HEADER + len]) != crc {
        return None;
    }
    Some(u32::from_le_bytes(slot[4..8].try_into().ok()?))
}

/// The message in a slot that [`valid_seq`] passed.
fn decode_payload(slot: &[u8; SLOT]) -> Option<SavedMessage> {
    let len = usize::from(u16::from_le_bytes([slot[2], slot[3]]));
    let mut rest = &slot[HEADER..HEADER + len];
    let mut take = |n: usize| {
        let (head, tail) = rest.split_at_checked(n)?;
        rest = tail;
        Some(head)
    };
    let sender_len = usize::from(take(1)?[0]);
    let sender = core::str::from_utf8(take(sender_len)?).ok()?.into();
    let text_len = usize::from(take(1)?[0]);
    let text = core::str::from_utf8(take(text_len)?).ok()?.into();
    let sent_unix = u32::from_le_bytes(take(4)?.try_into().ok()?);
    let hops = take(1)?[0];
    Some(SavedMessage {
        sender,
        text,
        sent_unix,
        hops,
    })
}

/// CRC-32 (IEEE 802.3, the zip and Ethernet checksum).
#[cfg(test)]
fn crc32(data: &[u8]) -> u32 {
    crc32_parts(data, &[])
}

pub(crate) fn crc32_parts(first: &[u8], second: &[u8]) -> u32 {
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
    use alloc::format;
    use alloc::vec;

    const LOG_BYTES: usize = (LOG_SECTORS * SECTOR_BYTES) as usize;

    /// Flash in RAM with NOR rules. `writes_left` cuts a write off after that many bytes,
    /// as a power loss would.
    pub(crate) struct RamFlash {
        bytes: Vec<u8>,
        writes_left: Option<usize>,
    }

    #[derive(Debug)]
    pub(crate) struct PowerLost;

    impl RamFlash {
        fn new() -> Self {
            RamFlash {
                bytes: vec![0xFF; LOG_BYTES],
                writes_left: None,
            }
        }
    }

    impl Flash for RamFlash {
        type Error = PowerLost;

        fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), PowerLost> {
            let at = offset as usize;
            buf.copy_from_slice(&self.bytes[at..at + buf.len()]);
            Ok(())
        }

        fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), PowerLost> {
            assert!(
                offset.is_multiple_of(WRITE_BYTES)
                    && data.len().is_multiple_of(WRITE_BYTES as usize),
                "the ESP32-S3 flash writes whole 4-byte words"
            );
            let at = offset as usize;
            for (i, byte) in data.iter().enumerate() {
                if let Some(left) = self.writes_left.as_mut() {
                    if *left == 0 {
                        return Err(PowerLost);
                    }
                    *left -= 1;
                }
                self.bytes[at + i] &= byte;
            }
            Ok(())
        }

        fn erase_sector(&mut self, offset: u32) -> Result<(), PowerLost> {
            assert_eq!(offset % SECTOR_BYTES, 0, "erase on a sector boundary");
            let at = offset as usize;
            self.bytes[at..at + SECTOR_BYTES as usize].fill(0xFF);
            Ok(())
        }
    }

    fn message(n: u32) -> SavedMessage {
        SavedMessage {
            sender: if n.is_multiple_of(2) {
                "Robin"
            } else {
                "TrailHub"
            }
            .into(),
            text: format!("message {n}"),
            sent_unix: 1_796_083_200 + n,
            hops: (n % 4) as u8,
        }
    }

    fn texts(messages: &[SavedMessage]) -> Vec<String> {
        messages.iter().map(|m| m.text.clone()).collect()
    }

    fn reopen(flash: &mut RamFlash) -> (MessageLog, Vec<SavedMessage>) {
        MessageLog::open(flash).expect("RAM flash reads")
    }

    /// A log with messages 1 to `n` appended.
    fn log_with(flash: &mut RamFlash, n: u32) -> MessageLog {
        let (mut log, _) = reopen(flash);
        for i in 1..=n {
            log.append(flash, &message(i)).unwrap();
        }
        log
    }

    #[test]
    fn crc32_of_123456789_is_cbf43926() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn an_erased_region_is_empty() {
        let (_, messages) = reopen(&mut RamFlash::new());
        assert!(messages.is_empty());
    }

    #[test]
    fn messages_read_back_in_order() {
        let mut flash = RamFlash::new();
        log_with(&mut flash, 3);
        let (_, messages) = reopen(&mut flash);
        assert_eq!(messages, vec![message(1), message(2), message(3)]);
    }

    #[test]
    fn a_record_cut_off_at_each_byte_is_skipped() {
        let record_len = SLOT_BYTES as usize;
        for cut in 0..record_len {
            let mut flash = RamFlash::new();
            let mut log = log_with(&mut flash, 2);
            flash.writes_left = Some(cut);
            let torn = log.append(&mut flash, &message(3));
            flash.writes_left = None;
            let (_, messages) = reopen(&mut flash);
            if torn.is_ok() {
                // The record is shorter than the slot and was written whole.
                assert_eq!(texts(&messages).len(), 3, "cut at {cut}");
            } else {
                assert_eq!(messages, vec![message(1), message(2)], "cut at {cut}");
            }
        }
    }

    #[test]
    fn a_record_written_after_a_torn_one_reads_back() {
        let mut flash = RamFlash::new();
        let mut log = log_with(&mut flash, 2);
        flash.writes_left = Some(20);
        assert!(log.append(&mut flash, &message(3)).is_err());
        flash.writes_left = None;
        let (mut log, _) = reopen(&mut flash);
        log.append(&mut flash, &message(4)).unwrap();
        let (_, messages) = reopen(&mut flash);
        assert_eq!(messages, vec![message(1), message(2), message(4)]);
    }

    #[test]
    fn a_bad_checksum_is_skipped() {
        let mut flash = RamFlash::new();
        log_with(&mut flash, 3);
        // Clear one set bit in the second slot's payload, past the 12-byte header.
        let at = SLOT_BYTES as usize + 14;
        let bit = flash.bytes[at].trailing_zeros().min(7);
        flash.bytes[at] &= !(1 << bit);
        let (_, messages) = reopen(&mut flash);
        assert_eq!(messages, vec![message(1), message(3)]);
    }

    #[test]
    fn a_wrong_format_version_reads_as_empty() {
        let mut flash = RamFlash::new();
        log_with(&mut flash, 3);
        for slot in 0..3usize {
            let at = slot * SLOT_BYTES as usize;
            flash.bytes[at + 1] = 2;
            // A correct checksum for the changed slot, so only the version is wrong.
            let len = u16::from_le_bytes([flash.bytes[at + 2], flash.bytes[at + 3]]) as usize;
            let mut covered = flash.bytes[at..at + 8].to_vec();
            covered.extend_from_slice(&flash.bytes[at + 12..at + 12 + len]);
            flash.bytes[at + 8..at + 12].copy_from_slice(&crc32(&covered).to_le_bytes());
        }
        let (_, messages) = reopen(&mut flash);
        assert!(messages.is_empty());
    }

    #[test]
    fn a_garbage_region_reads_as_empty_and_the_next_save_reads_back() {
        let mut flash = RamFlash::new();
        let mut x: u32 = 0x1234_5678;
        for byte in flash.bytes.iter_mut() {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *byte = x as u8;
        }
        let (mut log, messages) = reopen(&mut flash);
        assert!(messages.is_empty());
        assert_eq!(
            log.append(&mut flash, &message(1)).unwrap(),
            Appended::ErasedFirst
        );
        let (_, messages) = reopen(&mut flash);
        assert_eq!(messages, vec![message(1)]);
    }

    #[test]
    fn a_half_erased_sector_is_skipped() {
        let mut flash = RamFlash::new();
        log_with(&mut flash, 40);
        // Sector 1 holds messages 17 to 32; an erase cut short sets some bits only.
        let sector = SECTOR_BYTES as usize;
        for byte in &mut flash.bytes[sector..2 * sector] {
            *byte |= 0xF0;
        }
        let (_, messages) = reopen(&mut flash);
        let expected: Vec<_> = (1..=16).chain(33..=40).map(message).collect();
        assert_eq!(messages, expected);
    }

    #[test]
    fn a_full_region_keeps_the_newest_50() {
        let mut flash = RamFlash::new();
        let total = LOG_SECTORS * 16 + 40;
        log_with(&mut flash, total);
        let (_, messages) = reopen(&mut flash);
        let expected: Vec<_> = (total - MAX_MESSAGES as u32 + 1..=total)
            .map(message)
            .collect();
        assert_eq!(messages, expected);
    }

    #[test]
    fn the_ring_wraps_and_keeps_the_newest() {
        let mut flash = RamFlash::new();
        let total = 3 * LOG_SECTORS * 16 + 7;
        let (mut log, _) = reopen(&mut flash);
        for i in 1..=total {
            if i % 500 == 0 {
                log = reopen(&mut flash).0;
            }
            log.append(&mut flash, &message(i)).unwrap();
        }
        let (_, messages) = reopen(&mut flash);
        let expected: Vec<_> = (total - MAX_MESSAGES as u32 + 1..=total)
            .map(message)
            .collect();
        assert_eq!(messages, expected);
    }

    #[test]
    fn a_largest_message_round_trips() {
        let mut flash = RamFlash::new();
        let largest = SavedMessage {
            sender: "TrailHub Robin é 🙂 ".repeat(2)[..32].into(),
            text: "é🙂ab".repeat(20)[..160].into(),
            sent_unix: u32::MAX,
            hops: u8::MAX,
        };
        assert_eq!((largest.sender.len(), largest.text.len()), (32, 160));
        let (mut log, _) = reopen(&mut flash);
        log.append(&mut flash, &largest).unwrap();
        let (_, messages) = reopen(&mut flash);
        assert_eq!(messages, vec![largest]);
    }
}
