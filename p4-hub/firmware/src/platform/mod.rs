//! The platform layer: the only code of the P4 hub firmware that calls ESP-IDF.

mod bringup;
#[cfg(feature = "link")]
mod link;
mod parts;
mod power;

use core::ffi::CStr;
use core::ptr;

use esp_idf_svc::sys::*;
use p4_hub_base::hal::BootInfo;
use p4_hub_base::shell::{FontSource, Hardware, Sys};

pub use bringup::{Screen, SharedTouch};
pub use power::EspPower;

/// The platform's stateless functions, as the base calls them.
pub struct Esp;

impl Sys for Esp {
    #[inline]
    fn now_us() -> i64 {
        now_us()
    }

    fn delay_ms(ms: u32) {
        delay_ms(ms)
    }

    fn mem_report() -> String {
        mem_report()
    }

    fn mute_log(target: &'static CStr) {
        unsafe { esp_log_level_set(target.as_ptr(), esp_log_level_t_ESP_LOG_NONE) };
    }
}

/// Start the runtime and the logger. Returns what the chip reported at start.
pub fn start() -> BootInfo {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    power::boot_info()
}

/// Bring up the board. `redraw` draws the whole screen and returns when it is
/// on the panel.
pub fn board_up(redraw: fn()) -> Hardware<EspPower, Screen, SharedTouch> {
    let board = bringup::init();
    Hardware {
        power: EspPower::new(
            board.dsi,
            board.flush_done,
            board.touch.clone(),
            board.backlight,
            redraw,
        ),
        screen: board.screen,
        touch: board.touch,
        fonts,
        #[cfg(feature = "link")]
        link: || Box::new(link::EspLink::open()),
    }
}

fn delay_ms(ms: u32) {
    std::thread::sleep(std::time::Duration::from_millis(ms.into()));
}

/// Maps the font blob that `espflash write-bin` put in the unused ota_1 partition.
fn fonts() -> FontSource {
    FontSource {
        bytes: font_bytes(),
        place: "ota_1",
    }
}

fn font_bytes() -> Option<&'static [u8]> {
    unsafe {
        let part = esp_partition_find_first(
            esp_partition_type_t_ESP_PARTITION_TYPE_APP,
            esp_partition_subtype_t_ESP_PARTITION_SUBTYPE_APP_OTA_1,
            ptr::null(),
        );
        if part.is_null() {
            return None;
        }
        let size = (*part).size as usize;
        let mut data: *const core::ffi::c_void = ptr::null();
        let mut handle: esp_partition_mmap_handle_t = 0;
        let err = esp_partition_mmap(
            part,
            0,
            size,
            esp_partition_mmap_memory_t_ESP_PARTITION_MMAP_DATA,
            &mut data,
            &mut handle,
        );
        if err != ESP_OK {
            log::error!("font partition mmap failed: {err}");
            return None;
        }
        // Mapped for the whole run.
        Some(core::slice::from_raw_parts(data.cast::<u8>(), size))
    }
}

/// Monotonic time since start, in microseconds.
#[inline]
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
