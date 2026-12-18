//! Kept data in flash, in the `hub` region of `partitions.csv`: the message log of
//! `hub_logic::message_log`, and in the region's last sector the hotspot password of
//! `hub_logic::hotspot`. The flash belongs to the companion's store. Each call here borrows the
//! store once, synchronously; no borrow of it, here or in the companion, spans an `.await`.

use alloc::vec::Vec;

use embassy_time::Instant;
use esp_storage::{FlashStorage, FlashStorageError};
use hub_logic::hotspot::{self, HotspotPassword, Origin};
use hub_logic::message_log::{
    Appended, Flash, LOG_SECTORS, MessageLog, SECTOR_BYTES, SavedMessage,
};
use log::{info, warn};
use meshcore_fw_core::storage::{SharedStore, Store};

use crate::storage::OpenStore;

/// A part of the `hub` region, from `base`: the message log, or the last sector, where
/// LF-9 (hotspot password) keeps its setting. The log never reaches that sector.
struct Region<'a> {
    store: &'a mut Store<FlashStorage<'static>>,
    base: u32,
}

/// The settings sector of the `hub` region (offset, length): its last sector, after the
/// message log. `None` when the region is too small for both.
fn settings_sector((base, len): (u32, u32)) -> Option<u32> {
    (len >= (LOG_SECTORS + 1) * SECTOR_BYTES).then(|| base + len - SECTOR_BYTES)
}

/// This start's hotspot password: the kept one, or `fresh`, kept if the flash allows. Logs
/// one line on where it came from.
pub fn hotspot_password(opened: Option<&OpenStore>, fresh: HotspotPassword) -> HotspotPassword {
    let Some((store, Some(base))) =
        opened.map(|(store, hub)| (store, hub.and_then(settings_sector)))
    else {
        warn!("[web   ] no hub partition: a new hotspot password for this start only");
        return fresh;
    };
    let (password, origin) = hotspot::load(
        &mut Region {
            store: &mut store.borrow_mut(),
            base,
        },
        fresh,
    );
    match origin {
        Origin::Kept => info!("[web   ] hotspot password read from flash"),
        Origin::Made => info!("[web   ] new hotspot password, kept in flash"),
        Origin::Replaced => {
            warn!("[web   ] the kept hotspot password was damaged; a new one is kept in flash")
        }
        Origin::ThisStartOnly(reason) => {
            warn!("[web   ] {reason}: a new hotspot password for this start only")
        }
    }
    password
}

/// The `_nor` calls program the flash as it is. esp-storage's plain `write` erases and
/// rewrites the whole sector, which would put every slot in it at risk on each save.
impl Flash for Region<'_> {
    type Error = FlashStorageError;

    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), FlashStorageError> {
        self.store.flash().read_nor(self.base + offset, buf)
    }

    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), FlashStorageError> {
        self.store.flash().write_nor(self.base + offset, data)
    }

    fn erase_sector(&mut self, offset: u32) -> Result<(), FlashStorageError> {
        let at = self.base + offset;
        self.store.flash().erase(at, at + SECTOR_BYTES)
    }
}

/// The open message log.
pub struct Kept {
    store: SharedStore<FlashStorage<'static>>,
    base: u32,
    log: MessageLog,
}

/// A message could not be written; the log stops until the next start.
pub struct SaveFailed;

impl Kept {
    /// Read the log in the `hub` region (offset, length). Gives the messages to restore,
    /// oldest first. `None` when the region is too small or cannot be read: the hub then
    /// keeps messages in memory only.
    pub fn open(
        store: SharedStore<FlashStorage<'static>>,
        (base, len): (u32, u32),
    ) -> (Option<Kept>, Vec<SavedMessage>) {
        if settings_sector((base, len)).is_none() {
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
            Ok((log, messages)) => (Some(Kept { store, base, log }), messages),
            Err(e) => {
                warn!("[store ] flash not readable ({e:?}); messages stay in memory only");
                (None, Vec::new())
            }
        }
    }

    /// Save the messages in order. Logs the time of each sector erase: the chip stalls while
    /// it erases, so the time bounds the radio's and the hotspot's pause.
    pub fn save_all(&mut self, messages: &[SavedMessage]) -> Result<(), SaveFailed> {
        let mut region = Region {
            store: &mut self.store.borrow_mut(),
            base: self.base,
        };
        for message in messages {
            let started = Instant::now();
            match self.log.append(&mut region, message) {
                Ok(Appended::Written) => {}
                Ok(Appended::ErasedFirst) => info!(
                    "[store ] erased a flash sector in {} ms",
                    started.elapsed().as_millis()
                ),
                Err(e) => {
                    warn!(
                        "[store ] a message was not saved ({e:?}); saving stops until the next start"
                    );
                    return Err(SaveFailed);
                }
            }
        }
        Ok(())
    }
}
