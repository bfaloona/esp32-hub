//! The companion's flash store: the `meshcore` and `companion` regions of `partitions.csv`,
//! and where the hub's own `hub` region is.
//!
//! Copied from meshcore-rs (github.com/bfaloona/meshcore-rs, a fork of cm4ker/meshcore-rs, commit 2d79a81,
//! `firmware/common/src/storage.rs`), Copyright (c) 2026 cm4ker, under the MIT License in
//! `firmware/LICENSE-meshcore-rs`. Changes: `open` only (it also finds the `hub` region).

use esp_bootloader_esp_idf::partitions;
use esp_storage::FlashStorage;
use meshcore_fw_core::storage::Store;

const PARTITION_LABEL: &str = "meshcore";
const COMPANION_LABEL: &str = "companion";
const HUB_LABEL: &str = "hub";

/// The store and the `hub` region (offset, length), if the table has one.
pub type Opened<'d> = (Store<FlashStorage<'d>>, Option<(u32, u32)>);

/// Locate the partitions and open the store; `None` without a `meshcore` partition.
pub fn open(mut flash: FlashStorage<'_>) -> Option<Opened<'_>> {
    let mut buf = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(&mut flash, &mut buf).ok()?;
    let entry = table.iter().find(|p| p.label_as_str() == PARTITION_LABEL)?;
    let data = (entry.offset(), entry.len());
    let comp = table
        .iter()
        .find(|p| p.label_as_str() == COMPANION_LABEL)
        .map(|p| (p.offset(), p.len()));
    let hub = table
        .iter()
        .find(|p| p.label_as_str() == HUB_LABEL)
        .map(|p| (p.offset(), p.len()));
    Some((Store::with_regions(flash, data, comp), hub))
}
