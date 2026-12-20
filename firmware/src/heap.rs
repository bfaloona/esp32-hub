//! The heap both firmwares log, so their `[power ]` lines compare on the board.

use core::sync::atomic::Ordering;

use log::info;

/// Both firmwares share these sizes so their heap lines compare.
pub const RECLAIMED_HEAP_BYTES: usize = 72 * 1024;
/// Both firmwares share these sizes so their heap lines compare.
pub const MAIN_HEAP_BYTES: usize = 64 * 1024;

pub fn log_heap() {
    info!(
        "[power ] heap free {} bytes, used {} bytes; DNS answers {}",
        esp_alloc::HEAP.free(),
        esp_alloc::HEAP.used(),
        ohs_embassy::DNS_ANSWERS.load(Ordering::Relaxed)
    );
}
