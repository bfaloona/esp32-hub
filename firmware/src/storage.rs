//! The companion's flash store: the `meshcore` and `companion` regions of `partitions.csv`,
//! and where the hub's own `hub` region is.
//!
//! Copied from meshcore-rs (github.com/bfaloona/meshcore-rs, a fork of cm4ker/meshcore-rs, commit 2d79a81,
//! `firmware/common/src/storage.rs`), Copyright (c) 2026 cm4ker, under the MIT License in
//! `firmware/LICENSE-meshcore-rs`. Changes: `open` only (it also finds the `hub` region).

use alloc::rc::Rc;
use core::cell::RefCell;

use esp_bootloader_esp_idf::partitions;
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use log::warn;
use meshcore_fw_core::storage::{SharedStore, Store};

const PARTITION_LABEL: &str = "meshcore";
const COMPANION_LABEL: &str = "companion";
const HUB_LABEL: &str = "hub";

/// The store and the `hub` region (offset, length), if the table has one.
pub type Opened<'d> = (Store<FlashStorage<'d>>, Option<(u32, u32)>);

/// Locate the partitions and open the store; `None` without a `meshcore` partition.
pub fn open(mut flash: FlashStorage<'_>) -> Option<Opened<'_>> {
    let mut buf = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(&mut flash, &mut buf).ok()?;
    let region = |label: &str| {
        table
            .iter()
            .find(|p| p.label_as_str() == label)
            .map(|p| (p.offset(), p.len()))
    };
    let data = region(PARTITION_LABEL)?;
    let (comp, hub) = (region(COMPANION_LABEL), region(HUB_LABEL));
    Some((Store::with_regions(flash, data, comp), hub))
}

/// The shared store and the `hub` region (offset, length), opened before the hotspot so that
/// LF-9 (hotspot password) can read its setting first.
pub type OpenStore = (SharedStore<FlashStorage<'static>>, Option<(u32, u32)>);

/// Open the flash store for the companion, the kept messages and the hotspot password.
/// `None` without a `meshcore` partition: the hub then runs without flash.
pub fn open_shared(flash: FLASH<'static>) -> Option<OpenStore> {
    let opened = open(FlashStorage::new(flash));
    if opened.is_none() {
        warn!("[store ] no meshcore partition: flash the partition table (espflash.toml)");
    }
    opened.map(|(store, hub_region)| (Rc::new(RefCell::new(store)), hub_region))
}
