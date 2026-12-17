//! The platform layer: the only code of the P4 hub firmware that calls ESP-IDF.

mod bringup;
#[cfg(feature = "card-test")]
mod card_test;
#[cfg(feature = "link")]
mod link;
mod parts;
mod power;
#[cfg(feature = "radio-test")]
mod radio;
mod storage;
mod touch_io;

use core::ffi::CStr;
use core::ptr;

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::boot::BootRecord;
use p4_hub_base::hal::BootInfo;
use p4_hub_base::shell::{FontSource, Hardware, Sys};

pub use bringup::{Screen, SharedTouch};
pub use power::EspPower;

fn start_storage(safe_boot: bool) -> std::rc::Rc<dyn p4_hub_base::storage::Storage> {
    std::rc::Rc::new(storage::start(safe_boot))
}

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

    fn wait_touch(ms: u32) {
        bringup::touch_line::wait(ms)
    }

    fn mem_report() -> String {
        mem_report()
    }

    fn mute_log(target: &'static CStr) {
        unsafe { esp_log_level_set(target.as_ptr(), esp_log_level_t_ESP_LOG_NONE) };
    }

    #[inline]
    fn feed_watchdog() {
        unsafe { esp_task_wdt_reset() };
    }

    fn main_stack_min_free() -> u32 {
        unsafe { uxTaskGetStackHighWaterMark(ptr::null_mut()) }
    }

    fn store_boot_record(record: BootRecord) {
        power::store_boot_record(record);
    }

    #[cfg(feature = "fault-test")]
    fn restart() -> ! {
        unsafe { esp_restart() }
    }
}

/// Start the runtime and the logger. Returns what the chip reported at start.
pub fn start() -> BootInfo {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    // The idle tasks are watched already, which catches a task that spins. This
    // adds the main task itself, which also catches a main task that waits
    // forever (the idle tasks keep running then). `Esp::feed_watchdog` feeds it.
    let err = unsafe { esp_task_wdt_add(ptr::null_mut()) };
    if err != ESP_OK {
        log::error!("main task not watched: {}", bringup::err_name(err));
    }
    power::boot_info()
}

/// Bring up the board. `redraw` draws the whole screen and returns when it is
/// on the panel. `skip_optional` leaves the touch controller alone.
pub fn board_up(redraw: fn(), skip_optional: bool) -> Hardware<EspPower, Screen, SharedTouch> {
    // The task that brings the board up runs the main loop.
    bringup::touch_line::set_waiter();
    let board = bringup::init(skip_optional);
    #[cfg(feature = "card-test")]
    card_test::start();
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
        storage: start_storage,
        #[cfg(feature = "link")]
        link: || link::EspLink::open().map(|port| Box::new(port) as _),
    }
}

fn delay_ms(ms: u32) {
    std::thread::sleep(std::time::Duration::from_millis(ms.into()));
}

/// Maps the font file that `scripts/flash-fonts.sh` put in the board's font
/// partition.
fn fonts() -> FontSource {
    let label = BOARD.fonts_partition;
    FontSource {
        bytes: font_bytes(label),
        place: label.to_str().unwrap_or("?"),
    }
}

/// The whole font partition, found by its label. The partition table can move
/// it; the label stays.
fn font_bytes(label: &CStr) -> Option<&'static [u8]> {
    unsafe {
        let part = esp_partition_find_first(
            esp_partition_type_t_ESP_PARTITION_TYPE_DATA,
            esp_partition_subtype_t_ESP_PARTITION_SUBTYPE_ANY,
            label.as_ptr(),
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
