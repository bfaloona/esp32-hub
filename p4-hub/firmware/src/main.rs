//! Display board firmware: the touch demo from Elecrow's C lessons, ported to
//! Rust with `lv_bevy_ecs` (LVGL 9.5), plus the RT-6 toolkit proofs. Panel,
//! touch and backlight setup are written in Rust against the ESP-IDF C APIs and
//! Espressif's EK79007 and GT911 components; no Elecrow C file and no
//! esp_lvgl_port.

mod platform;
#[cfg(feature = "power-test")]
mod power_test;

use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};

use embedded_graphics::prelude::Point;
use esp_idf_svc::sys::*;
use hub_link as link;
use lv_bevy_ecs::{
    display::{Display, RenderMode},
    functions::*,
    input::{BufferStatus, InputDevice, InputEvent, InputState, Pointer},
    support::LvRgb565,
};
use p4_hub_base::board::BOARD;
use p4_hub_base::fonts::FontBlob;
use p4_hub_demo as ui;

use platform::{bringup as board, power};

const HOR_RES: usize = BOARD.panel.width as usize;
const VER_RES: usize = BOARD.panel.height as usize;
// Draw buffer under test; set P4_DRAW_LINES and P4_DRAW_PSRAM=1 at build time to compare.
const LINES_PER_FLUSH: usize = match option_env!("P4_DRAW_LINES") {
    Some(s) => parse_usize(s),
    None => 100,
};
const DRAW_BUFFER_INTERNAL: bool = option_env!("P4_DRAW_PSRAM").is_none();

/// The command link from the core board.
const LINK_UART: uart_port_t = BOARD.link.port;
const LINK_TX_GPIO: i32 = BOARD.link.tx_gpio;
const LINK_RX_GPIO: i32 = BOARD.link.rx_gpio;
const LINK_BAUD: i32 = BOARD.link.baud;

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

fn link_init() {
    let cfg = uart_config_t {
        baud_rate: LINK_BAUD,
        data_bits: uart_word_length_t_UART_DATA_8_BITS,
        parity: uart_parity_t_UART_PARITY_DISABLE,
        stop_bits: uart_stop_bits_t_UART_STOP_BITS_1,
        flow_ctrl: uart_hw_flowcontrol_t_UART_HW_FLOWCTRL_DISABLE,
        ..Default::default()
    };
    unsafe {
        board::ok(
            "link uart",
            uart_driver_install(LINK_UART, 256, 0, 0, ptr::null_mut(), 0),
        );
        board::ok("link uart cfg", uart_param_config(LINK_UART, &cfg));
        board::ok(
            "link uart pins",
            uart_set_pin(LINK_UART, LINK_TX_GPIO, LINK_RX_GPIO, -1, -1),
        );
        // Nothing may be connected: keep RX from floating.
        gpio_pullup_en(LINK_RX_GPIO);
        // Three rising edges on RX wake the chip from light sleep.
        uart_set_wakeup_threshold(LINK_UART, 3);
    }
}

fn link_status(power: &power::Power) -> link::Status {
    unsafe {
        link::Status {
            screen_on: power.screen_live(),
            brightness: power.brightness(),
            uptime_s: (now_us() / 1_000_000) as u32,
            internal_free_kb: (heap_caps_get_free_size(MALLOC_CAP_INTERNAL) / 1024) as u32,
            psram_free_kb: (heap_caps_get_free_size(MALLOC_CAP_SPIRAM) / 1024) as u32,
        }
    }
}

/// Reply to one line and carry it out. The reply goes out first, so the core
/// board hears `OK SLEEP` before the board sleeps. `Power` owns the screen
/// state; each of its calls does nothing when the part is already in that state.
fn handle_link_line(
    result: Result<link::Command, link::LinkError>,
    power: &mut power::Power,
) -> link::Reply {
    use link::{Command, SleepKind};
    let reply = link::reply(result, || link_status(power));
    unsafe {
        uart_write_bytes(
            LINK_UART,
            reply.as_bytes().as_ptr().cast(),
            reply.as_bytes().len(),
        )
    };
    log::info!(target: "link", "{:?} -> {:?}", result, reply.as_str().trim_end());
    match result {
        Ok(Command::Screen(true) | Command::Wake) if !power.screen_live() => {
            power.restore("link screen on", now_us())
        }
        Ok(Command::Screen(false)) => {
            power.panel_sleep();
            power.touch_sleep();
        }
        Ok(Command::Bright(p)) => power.set_brightness(p.into()),
        Ok(Command::Sleep(kind)) => {
            unsafe { uart_wait_tx_done(LINK_UART, 100) };
            match kind {
                SleepKind::Light => {
                    power.light_sleep(None, true);
                }
                SleepKind::Deep => power.deep_sleep(0, 0),
            }
        }
        _ => {}
    }
    reply
}

fn link_poll(reader: &mut link::LineReader, power: &mut power::Power) {
    let mut buf = [0u8; 64];
    let n = unsafe { uart_read_bytes(LINK_UART, buf.as_mut_ptr().cast(), buf.len() as u32, 0) };
    for b in &buf[..n.max(0) as usize] {
        if let Some(result) = reader.push(*b) {
            handle_link_line(result, power);
        }
    }
}

/// Maps the font blob that `espflash write-bin` put in the unused ota_1 partition.
fn font_blob() -> Option<FontBlob> {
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
        FontBlob::parse(core::slice::from_raw_parts(data.cast::<u8>(), size))
    }
}

fn main() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let boot_us = now_us();
    let deep_wake = power::boot_report();

    let board = board::init();
    log::info!(target: "ui", "board up: panel, touch, backlight");
    log::info!(target: "mem", "after board init: {}", mem_report());

    lv_init();
    lv_bevy_ecs::logging::connect();
    // Tiny TTF logs "cache not allocated" for each glyph that one font in the
    // fallback chain lacks (lv_tiny_ttf.c, LVGL 9.5); the cache is fine. On the
    // 115200 baud console, 645 such lines held the first frame back by about 4 s.
    unsafe {
        esp_log_level_set(
            c"ttf_get_glyph_dsc_cb".as_ptr(),
            esp_log_level_t_ESP_LOG_NONE,
        )
    };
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

    let mut power = power::Power::new(
        board.dsi,
        board.flush_done,
        board.touch.raw(),
        board.backlight,
    );
    let mut touch = board.touch;
    let _touch_dev = InputDevice::<Pointer>::new(move || {
        let (state, data) = match touch.read() {
            Some((x, y)) => (InputState::Pressed, Point::new(x as i32, y as i32)),
            None => (InputState::Released, touch.last_point()),
        };
        InputEvent {
            status: BufferStatus::Once,
            state,
            data,
        }
    });

    let fonts = font_blob();
    if fonts.is_none() {
        log::warn!(target: "ui", "no font blob in ota_1");
    }
    let platform = ui::Platform {
        now_us,
        set_backlight,
        mem_report,
        flush_report,
    };
    ui::build(platform, fonts, "esp32-hub (Rust, lv_bevy_ecs)");
    board.backlight.set_percent(100);
    log::info!(target: "perf", "draw buffer: {LINES_PER_FLUSH} lines, internal={DRAW_BUFFER_INTERNAL}");
    log::info!(target: "ui", "touch demo ready (Rust, LVGL 9.5 via lv_bevy_ecs)");
    let draw_us = power::draw_now();
    log::info!(target: "perf", "first frame: app start to drawn {} ms (draw {} ms)", (now_us() - boot_us) / 1000, draw_us / 1000);
    if let Some((_, wake_at_us)) = deep_wake {
        power::report_deep_wake(wake_at_us);
    }
    power.log_state("full");

    link_init();
    let mut link_reader = link::LineReader::default();
    #[cfg(feature = "power-test")]
    let mut test = power_test::PowerTest::new(now_us(), deep_wake.map(|(step, _)| step));

    loop {
        link_poll(&mut link_reader, &mut power);
        #[cfg(feature = "power-test")]
        test.tick(now_us(), &mut power);
        // While the panel is off, LVGL does not run: there is nothing to show,
        // and a flush to a sleeping panel would only wait.
        let ms = if !power.screen_live() {
            50
        } else {
            match lv_timer_handler() {
                NextTimerPeriod::Ready => 1,
                NextTimerPeriod::AfterMs(ms) => ms.get().min(10),
                NextTimerPeriod::Never => 10,
            }
        };
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    }
}
