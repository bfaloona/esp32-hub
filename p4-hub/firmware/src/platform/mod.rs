//! The platform layer: the only code of the P4 hub firmware that calls ESP-IDF.

pub mod bringup;
#[cfg(feature = "link")]
pub mod link;
pub mod power;

use esp_idf_svc::sys::*;

/// Monotonic time since start, in microseconds.
pub fn now_us() -> i64 {
    unsafe { esp_timer_get_time() }
}

/// One line of free-memory figures.
pub fn mem_report() -> String {
    unsafe {
        format!(
            "internal free={} KB (min {} KB, largest {} KB), psram free={} KB (min {} KB)",
            heap_caps_get_free_size(MALLOC_CAP_INTERNAL) / 1024,
            heap_caps_get_minimum_free_size(MALLOC_CAP_INTERNAL) / 1024,
            heap_caps_get_largest_free_block(MALLOC_CAP_INTERNAL) / 1024,
            heap_caps_get_free_size(MALLOC_CAP_SPIRAM) / 1024,
            heap_caps_get_minimum_free_size(MALLOC_CAP_SPIRAM) / 1024,
        )
    }
}

/// Free memory in KB: internal RAM, then PSRAM.
pub fn free_kb() -> (u32, u32) {
    unsafe {
        (
            (heap_caps_get_free_size(MALLOC_CAP_INTERNAL) / 1024) as u32,
            (heap_caps_get_free_size(MALLOC_CAP_SPIRAM) / 1024) as u32,
        )
    }
}
