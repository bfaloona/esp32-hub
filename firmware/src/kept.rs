//! Kept messages in flash: the message log of `hub_logic::message_log` in the `hub` region of
//! `partitions.csv`. The flash belongs to the companion's store, so each save borrows the store
//! for one synchronous call and never across an `.await`.

use alloc::vec::Vec;

use embassy_time::Instant;
use esp_storage::{FlashStorage, FlashStorageError};
use hub_logic::message_log::{
    Appended, Flash, LOG_SECTORS, MessageLog, SECTOR_BYTES, SavedMessage,
};
use log::{info, warn};
use meshcore_fw_core::storage::{SharedStore, Store};

const LOG_BYTES: u32 = LOG_SECTORS * SECTOR_BYTES;

/// The log's part of the `hub` region, in absolute flash addresses from `base`. The region's
/// last sector is not part of it: LF-9 (hotspot password) keeps its settings there.
struct Region<'a> {
    store: &'a mut Store<FlashStorage<'static>>,
    base: u32,
}

#[derive(Debug)]
#[allow(dead_code, reason = "the fields show in the log line")]
enum RegionError {
    OutOfRange,
    Flash(FlashStorageError),
}

impl Region<'_> {
    fn at(&self, offset: u32, len: usize) -> Result<u32, RegionError> {
        let end = u64::from(offset) + len as u64;
        if end > u64::from(LOG_BYTES) {
            return Err(RegionError::OutOfRange);
        }
        Ok(self.base + offset)
    }
}

impl Flash for Region<'_> {
    type Error = RegionError;

    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), RegionError> {
        let at = self.at(offset, buf.len())?;
        self.store.flash().read(at, buf).map_err(RegionError::Flash)
    }

    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), RegionError> {
        let at = self.at(offset, data.len())?;
        self.store
            .flash()
            .write(at, data)
            .map_err(RegionError::Flash)
    }

    fn erase_sector(&mut self, offset: u32) -> Result<(), RegionError> {
        let at = self.at(offset, SECTOR_BYTES as usize)?;
        self.store
            .flash()
            .erase(at, at + SECTOR_BYTES)
            .map_err(RegionError::Flash)
    }
}

/// The open message log. After a write error it saves nothing more until the next start.
pub struct Kept {
    store: SharedStore<FlashStorage<'static>>,
    base: u32,
    log: MessageLog,
    stopped: bool,
}

impl Kept {
    /// Read the log in the `hub` region (offset, length). Gives the messages to restore,
    /// oldest first. `None` when the region is too small or cannot be read: the hub then
    /// keeps messages in memory only.
    pub fn open(
        store: SharedStore<FlashStorage<'static>>,
        (base, len): (u32, u32),
    ) -> (Option<Kept>, Vec<SavedMessage>) {
        if len < LOG_BYTES + SECTOR_BYTES {
            warn!(
                "[store ] the hub partition holds {len} bytes, too few for the message log; \
                 messages stay in memory only"
            );
            return (None, Vec::new());
        }
        let opened = MessageLog::open(&mut Region {
            store: &mut store.borrow_mut(),
            base,
        });
        match opened {
            Ok((log, messages)) => (
                Some(Kept {
                    store,
                    base,
                    log,
                    stopped: false,
                }),
                messages,
            ),
            Err(e) => {
                warn!("[store ] flash not readable ({e:?}); messages stay in memory only");
                (None, Vec::new())
            }
        }
    }

    /// Save the messages in order. Gives them back unsaved if the companion holds the store
    /// right now, so the caller can try again on its next pass.
    pub fn save_all(&mut self, messages: Vec<SavedMessage>) -> Vec<SavedMessage> {
        if self.stopped || messages.is_empty() {
            return Vec::new();
        }
        let Ok(mut store) = self.store.try_borrow_mut() else {
            return messages;
        };
        let mut region = Region {
            store: &mut store,
            base: self.base,
        };
        for message in &messages {
            let started = Instant::now();
            match self.log.append(&mut region, message) {
                Ok(Appended::Written) => {}
                // The erase stalls the chip (cache off): the time bounds the radio's and the
                // hotspot's pause.
                Ok(Appended::ErasedFirst) => info!(
                    "[store ] erased a flash sector in {} ms",
                    started.elapsed().as_millis()
                ),
                Err(e) => {
                    warn!(
                        "[store ] a message was not saved ({e:?}); saving stops until the next start"
                    );
                    self.stopped = true;
                    break;
                }
            }
        }
        Vec::new()
    }
}
