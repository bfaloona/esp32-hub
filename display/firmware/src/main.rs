//! Display board firmware: the touch demo from Elecrow's C lessons, ported to
//! Rust with `lv_bevy_ecs` (LVGL 9.5), plus the RT-6 toolkit proofs. Panel,
//! touch and backlight setup are written in Rust against the ESP-IDF C APIs and
//! Espressif's EK79007 and GT911 components; no Elecrow C file and no
//! esp_lvgl_port.

mod board;
mod ui;

use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};

use embedded_graphics::prelude::Point;
use esp_idf_svc::sys::*;
use lv_bevy_ecs::{
    display::{Display, RenderMode},
    functions::*,
    input::{BufferStatus, InputDevice, InputEvent, InputState, Pointer},
    support::LvRgb565,
};

const HOR_RES: usize = 1024;
const VER_RES: usize = 600;
// Draw buffer under test; set P4_DRAW_LINES and P4_DRAW_PSRAM=1 at build time to compare.
const LINES_PER_FLUSH: usize = match option_env!("P4_DRAW_LINES") {
    Some(s) => parse_usize(s),
    None => 100,
};
const DRAW_BUFFER_INTERNAL: bool = option_env!("P4_DRAW_PSRAM").is_none();

const fn parse_usize(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut n = 0;
    while i < b.len() {
        n = n * 10 + (b[i] - b'0') as usize;
        i += 1;
    }
    n
}

// Flush timing: calls and microseconds inside the flush callback.
static FLUSH_CALLS: AtomicU32 = AtomicU32::new(0);
static FLUSH_US: AtomicU32 = AtomicU32::new(0);

fn flush_report() -> String {
    let n = FLUSH_CALLS.swap(0, Ordering::Relaxed);
    let us = FLUSH_US.swap(0, Ordering::Relaxed);
    format!("calls={n}, total_ms={:.1}", us as f32 / 1000.0)
}

fn now_us() -> i64 {
    unsafe { esp_timer_get_time() }
}

fn mem_report() -> String {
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

fn set_backlight(percent: u32) -> &'static str {
    board::Backlight.set_percent(percent)
}

/// Maps the font blob that `espflash write-bin` put in the unused ota_1 partition.
fn font_blob() -> Option<ui::FontBlob> {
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
        ui::FontBlob::parse(core::slice::from_raw_parts(data.cast::<u8>(), size))
    }
}

fn main() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let board = board::init();
    log::info!(target: "ui", "board up: panel, touch, backlight");
    log::info!(target: "mem", "after board init: {}", mem_report());

    lv_init();
    lv_bevy_ecs::logging::connect();
    lv_tick_set_cb(|| (now_us() / 1000) as u32);

    let mut display = Display::new(HOR_RES, VER_RES);
    let buffer = board::alloc_draw_buffer(HOR_RES * LINES_PER_FLUSH * 2, DRAW_BUFFER_INTERNAL);
    let flush_done = board.flush_done;
    display.register_raw::<_, LvRgb565>(buffer, RenderMode::Partial, move |refresh| {
        let panel = board::panel_handle();
        if panel.is_null() {
            return;
        }
        let t0 = now_us();
        let start = refresh.rectangle.top_left;
        let end = refresh.rectangle.bottom_right().unwrap();
        unsafe {
            esp_lcd_panel_draw_bitmap(
                panel,
                start.x,
                start.y,
                end.x + 1,
                end.y + 1,
                refresh.colors.as_ptr().cast(),
            );
        }
        // The draw buffer is reused at once, so wait for the DMA copy to finish.
        flush_done.wait();
        FLUSH_CALLS.fetch_add(1, Ordering::Relaxed);
        FLUSH_US.fetch_add((now_us() - t0) as u32, Ordering::Relaxed);
    });

    let mut touch = board.touch;
    let _touch_dev = InputDevice::<Pointer>::new(move || {
        let (state, data) = match touch.read() {
            Some((x, y)) => (InputState::Pressed, Point::new(x as i32, y as i32)),
            None => (InputState::Released, touch.last_point()),
        };
        InputEvent { status: BufferStatus::Once, state, data }
    });

    let fonts = font_blob();
    if fonts.is_none() {
        log::warn!(target: "ui", "no font blob in ota_1");
    }
    let platform = ui::Platform { now_us, set_backlight, mem_report, flush_report };
    ui::build(platform, fonts, "esp32-hub (Rust, lv_bevy_ecs)");
    board.backlight.set_percent(100);
    log::info!(target: "perf", "draw buffer: {LINES_PER_FLUSH} lines, internal={DRAW_BUFFER_INTERNAL}");
    log::info!(target: "ui", "touch demo ready (Rust, LVGL 9.5 via lv_bevy_ecs)");

    loop {
        let ms = match lv_timer_handler() {
            NextTimerPeriod::Ready => 1,
            NextTimerPeriod::AfterMs(ms) => ms.get().min(10),
            NextTimerPeriod::Never => 10,
        };
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    }
}
