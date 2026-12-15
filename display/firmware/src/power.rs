//! Power states of the display board (research RT-17, display board power and
//! control from the core board).
//!
//! Each step switches off one more part: backlight, panel, touch, the ESP32-C6,
//! the MIPI-DSI chain, then the CPU clock, light sleep and deep sleep. Every
//! change logs a `power:` line with the CPU frequency and free memory, and every
//! return logs the time from the wake to a fully drawn screen.
//!
//! What no firmware can switch on this board (V1.2 schematic): the 3.3 V buck,
//! the 9.6 V panel boost, the camera and audio LDOs, the red power LED, the
//! CH340K, and the STC8 battery monitor in front of the slide switch.

use core::ptr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use esp_idf_svc::sys::*;
use lv_bevy_ecs::sys as lv;

use crate::board::{self, Backlight, Dsi, FlushDone};

const C6_ENABLE_GPIO: i32 = 32;
/// The wake line from the core board: GPIO9, an LP GPIO on header J11 (pin 5),
/// low to wake. LP GPIOs (0 to 15) are the only deep-sleep wake pins.
pub const WAKE_GPIO: i32 = 9;

// MIPI DCS commands (the standard set the EK79007 follows).
const DCS_SLEEP_IN: i32 = 0x10;
const DCS_SLEEP_OUT: i32 = 0x11;
const DCS_DISPLAY_OFF: i32 = 0x28;
const DCS_DISPLAY_ON: i32 = 0x29;
/// DCS: wait 120 ms after sleep out before the next command, and 5 ms after sleep in.
const SLEEP_OUT_WAIT_MS: u32 = 120;
const SLEEP_IN_WAIT_MS: u32 = 5;

/// Kept in LP memory across deep sleep, so the next boot can time its wake.
#[repr(C)]
struct DeepSleepRecord {
    magic: u32,
    /// The step that slept, for the test sequence.
    step: u32,
    /// Wall time (RTC-backed) at which the wake timer fires, in microseconds.
    wake_at_us: u64,
}

const RECORD_MAGIC: u32 = 0x5045_5752; // "PEWR"

#[unsafe(link_section = ".rtc.data")]
static mut RECORD: DeepSleepRecord = DeepSleepRecord { magic: 0, step: 0, wake_at_us: 0 };

fn wall_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_micros() as u64
}

fn now_us() -> i64 {
    unsafe { esp_timer_get_time() }
}

fn delay_ms(ms: u32) {
    std::thread::sleep(Duration::from_millis(ms.into()));
}

fn err_name(err: esp_err_t) -> &'static str {
    unsafe { core::ffi::CStr::from_ptr(esp_err_to_name(err)) }.to_str().unwrap_or("?")
}

pub fn cpu_mhz() -> u32 {
    unsafe { esp_rom_get_cpu_ticks_per_us() }
}

#[allow(non_upper_case_globals)]
fn wake_cause_name(cause: esp_sleep_source_t) -> &'static str {
    match cause {
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_TIMER => "timer",
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_EXT1 => "ext1 (LP GPIO)",
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_GPIO => "gpio",
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_UART => "uart0",
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_UART1 => "uart1",
        esp_sleep_source_t_ESP_SLEEP_WAKEUP_UNDEFINED => "none (not a sleep wake)",
        _ => "other",
    }
}

/// Which parts are off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub panel_asleep: bool,
    pub touch_asleep: bool,
    pub c6_off: bool,
    pub dsi_down: bool,
    pub dfs: bool,
}

pub struct Power {
    dsi: Option<Dsi>,
    flush_done: FlushDone,
    touch: esp_lcd_touch_handle_t,
    backlight: Backlight,
    brightness: u32,
    pub parts: Parts,
}

impl Power {
    pub fn new(dsi: Dsi, flush_done: FlushDone, touch: esp_lcd_touch_handle_t, backlight: Backlight) -> Self {
        Power { dsi: Some(dsi), flush_done, touch, backlight, brightness: 100, parts: Parts::default() }
    }

    /// True while the panel shows the UI, so LVGL may run.
    pub fn screen_live(&self) -> bool {
        !self.parts.panel_asleep && !self.parts.dsi_down
    }

    pub fn set_brightness(&mut self, percent: u32) {
        self.brightness = percent;
        if self.screen_live() {
            self.backlight.set_percent(percent);
        }
    }

    pub fn log_state(&self, name: &str) {
        log::info!(
            target: "power",
            "state={name} cpu_mhz_running={} brightness={} parts={:?} {}",
            cpu_mhz(),
            if self.screen_live() { self.brightness } else { 0 },
            self.parts,
            crate::mem_report()
        );
    }

    fn dcs(&self, cmd: i32) -> esp_err_t {
        match &self.dsi {
            Some(d) => unsafe { esp_lcd_panel_io_tx_param(d.io, cmd, ptr::null(), 0) },
            None => ESP_ERR_INVALID_STATE,
        }
    }

    /// Backlight off (GPIO31 low also disables the MT9201 LED driver), then the
    /// panel to display off and sleep in. The DSI video stream keeps running.
    pub fn panel_sleep(&mut self) {
        if self.parts.panel_asleep || self.parts.dsi_down {
            return;
        }
        self.backlight.set_percent(0);
        let off = self.dcs(DCS_DISPLAY_OFF);
        let sleep = self.dcs(DCS_SLEEP_IN);
        delay_ms(SLEEP_IN_WAIT_MS);
        self.parts.panel_asleep = true;
        log::info!(target: "power", "panel sleep: display_off={} sleep_in={}", err_name(off), err_name(sleep));
    }

    fn panel_wake(&mut self) {
        if !self.parts.panel_asleep {
            return;
        }
        let out = self.dcs(DCS_SLEEP_OUT);
        delay_ms(SLEEP_OUT_WAIT_MS);
        let on = self.dcs(DCS_DISPLAY_ON);
        self.parts.panel_asleep = false;
        log::info!(target: "power", "panel wake: sleep_out={} display_on={}", err_name(out), err_name(on));
    }

    /// GT911 to its sleep mode (register 0x8040 = 5).
    pub fn touch_sleep(&mut self) {
        if self.parts.touch_asleep {
            return;
        }
        let err = unsafe { esp_lcd_touch_enter_sleep(self.touch) };
        self.parts.touch_asleep = true;
        log::info!(target: "power", "touch sleep: {}", err_name(err));
    }

    fn touch_wake(&mut self) {
        if !self.parts.touch_asleep {
            return;
        }
        let err = unsafe { esp_lcd_touch_exit_sleep(self.touch) };
        let read = unsafe { esp_lcd_touch_read_data(self.touch) };
        self.parts.touch_asleep = false;
        log::info!(target: "power", "touch wake: {}, first read {}", err_name(err), err_name(read));
    }

    /// Hold the ESP32-C6's enable pin (GPIO32) low: the C6 is off. Its 3.3 V
    /// supply has no switch, so this is the only control.
    pub fn c6_off(&mut self) {
        set_output(C6_ENABLE_GPIO, false);
        self.parts.c6_off = true;
        log::info!(target: "power", "c6 enable low");
    }

    fn c6_on(&mut self) {
        if !self.parts.c6_off {
            return;
        }
        unsafe { gpio_hold_dis(C6_ENABLE_GPIO) };
        set_output(C6_ENABLE_GPIO, true);
        self.parts.c6_off = false;
        log::info!(target: "power", "c6 enable high");
    }

    /// Delete the panel, the DSI bus and the command channel, and release LDO3
    /// (the DSI PHY supply). Frees the frame buffer and the PM locks the DSI
    /// driver holds, which DFS and auto light sleep need.
    pub fn dsi_down(&mut self) {
        self.panel_sleep();
        let Some(d) = self.dsi.take() else { return };
        board::dsi_down(d);
        self.parts.dsi_down = true;
        self.parts.panel_asleep = false;
        log::info!(target: "power", "dsi down: panel, bus and LDO3 released");
    }

    fn dsi_up(&mut self) {
        if self.dsi.is_some() {
            return;
        }
        let t0 = now_us();
        self.dsi = Some(board::dsi_up(self.flush_done));
        self.parts.dsi_down = false;
        log::info!(target: "power", "dsi up in {} ms", (now_us() - t0) / 1000);
    }

    /// Let the CPU drop to 40 MHz while idle (needs CONFIG_PM_ENABLE). A running
    /// task holds the RTOS lock, so any log line reads 360 MHz; the drop shows in
    /// the `pm:` config line and in the lock list, where no driver lock is held.
    pub fn dfs(&mut self, on: bool) {
        let max = 360;
        let cfg = esp_pm_config_t { max_freq_mhz: max, min_freq_mhz: if on { 40 } else { max }, light_sleep_enable: false };
        let err = unsafe { esp_pm_configure((&cfg as *const esp_pm_config_t).cast()) };
        self.parts.dfs = on && err == ESP_OK;
        if on {
            // Lists every PM lock and whether it is held: a held lock keeps the CPU at 360 MHz.
            unsafe {
                let out = fdopen(1, c"w".as_ptr());
                esp_pm_dump_locks(out.cast());
                fflush(out);
            }
        }
        log::info!(target: "power", "dfs {}: {} cpu_mhz={}", if on { "on" } else { "off" }, err_name(err), cpu_mhz());
    }

    /// Everything back on, then a full redraw. Logs the time from `woke_at_us`
    /// (an `esp_timer` reading) to the end of the redraw.
    pub fn restore(&mut self, label: &str, woke_at_us: i64) {
        if self.parts.dfs {
            self.dfs(false);
        }
        self.c6_on();
        self.dsi_up();
        self.touch_wake();
        self.panel_wake();
        let drawn = draw_now();
        self.backlight.set_percent(self.brightness);
        log::info!(
            target: "power",
            "returned from {label}: screen drawn {} ms after wake (redraw {} ms)",
            (now_us() - woke_at_us) / 1000,
            drawn / 1000
        );
    }

    /// Light sleep until the wake line, a UART1 byte or (if given) a timer
    /// wakes it. `keep_dsi` false tears the DSI chain down first. Returns the
    /// `esp_timer` reading at wake.
    pub fn light_sleep(&mut self, secs: Option<u32>, keep_dsi: bool) -> i64 {
        self.panel_sleep();
        self.touch_sleep();
        if !keep_dsi {
            self.dsi_down();
        }
        unsafe {
            if let Some(secs) = secs {
                esp_sleep_enable_timer_wakeup(u64::from(secs) * 1_000_000);
            }
            let input = gpio_config_t {
                pin_bit_mask: 1u64 << WAKE_GPIO,
                mode: gpio_mode_t_GPIO_MODE_INPUT,
                pull_up_en: gpio_pullup_t_GPIO_PULLUP_ENABLE,
                ..Default::default()
            };
            gpio_config(&input);
            let line = gpio_wakeup_enable(WAKE_GPIO, gpio_int_type_t_GPIO_INTR_LOW_LEVEL);
            let gpio = esp_sleep_enable_gpio_wakeup();
            let uart = esp_sleep_enable_uart_wakeup(crate::LINK_UART as i32);
            log::info!(target: "power", "light sleep wake sources: gpio{WAKE_GPIO} {} / {}, uart{} {}", err_name(line), err_name(gpio), crate::LINK_UART, err_name(uart));
        }
        self.log_state(if keep_dsi { "light-sleep-entry (dsi kept)" } else { "light-sleep-entry (dsi down)" });
        flush_console();
        let mut t0 = now_us();
        let mut err = unsafe { esp_light_sleep_start() };
        // A refused sleep (a wake source already active) returns at once. Drop
        // one source at a time and log which one blocked it.
        for (name, source) in [
            ("uart1", esp_sleep_source_t_ESP_SLEEP_WAKEUP_UART1),
            ("gpio", esp_sleep_source_t_ESP_SLEEP_WAKEUP_GPIO),
        ] {
            if err != ESP_ERR_INVALID_STATE {
                break;
            }
            log::warn!(target: "power", "light sleep refused; retry without {name}");
            flush_console();
            unsafe { esp_sleep_disable_wakeup_source(source) };
            t0 = now_us();
            err = unsafe { esp_light_sleep_start() };
        }
        let woke = now_us();
        unsafe {
            gpio_wakeup_disable(WAKE_GPIO);
            esp_sleep_disable_wakeup_source(esp_sleep_source_t_ESP_SLEEP_WAKEUP_ALL);
        }
        let cause = unsafe { esp_sleep_get_wakeup_cause() };
        log::info!(
            target: "power",
            "light sleep: {} slept {} ms, wake source {}",
            err_name(err),
            (woke - t0) / 1000,
            wake_cause_name(cause)
        );
        woke
    }

    /// Deep sleep with a timer wake (if `secs` > 0) and the wake line. Does not
    /// return: the wake is a reset, and `boot_report` picks up the record.
    pub fn deep_sleep(&mut self, secs: u32, step: u32) -> ! {
        self.panel_sleep();
        self.touch_sleep();
        self.c6_off();
        unsafe {
            // Doubtful on chip revision v1.3: ESP-IDF says single-pad hold in deep
            // sleep needs v3.0 (DIG-399). Without it the C6 pull-up wins.
            gpio_hold_en(C6_ENABLE_GPIO);
            rtc_gpio_pullup_en(WAKE_GPIO);
            esp_sleep_enable_ext1_wakeup_io(1 << WAKE_GPIO, esp_sleep_ext1_wakeup_mode_t_ESP_EXT1_WAKEUP_ANY_LOW);
            if secs > 0 {
                esp_sleep_enable_timer_wakeup(u64::from(secs) * 1_000_000);
            }
            let rec = &raw mut RECORD;
            (*rec).magic = RECORD_MAGIC;
            (*rec).step = step;
            (*rec).wake_at_us = if secs > 0 { wall_us() + u64::from(secs) * 1_000_000 } else { 0 };
        }
        self.log_state("deep-sleep-entry");
        flush_console();
        unsafe { esp_deep_sleep_start() }
    }
}

/// At boot: log the wake source, and if a deep sleep record is present, return
/// it (the step that slept, and the RTC wall time the timer fired).
pub fn boot_report() -> Option<(u32, u64)> {
    let cause = unsafe { esp_sleep_get_wakeup_cause() };
    let reason = unsafe { esp_reset_reason() };
    log::info!(target: "power", "boot: reset reason {reason}, wake source {}", wake_cause_name(cause));
    unsafe {
        gpio_hold_dis(C6_ENABLE_GPIO);
        let rec = &raw mut RECORD;
        if (*rec).magic != RECORD_MAGIC || reason != esp_reset_reason_t_ESP_RST_DEEPSLEEP {
            (*rec).magic = 0;
            return None;
        }
        (*rec).magic = 0;
        Some(((*rec).step, (*rec).wake_at_us))
    }
}

/// Log the deep sleep wake time, from the timer firing to a drawn screen. The
/// boot (ROM, bootloader, app start, board and UI init) is inside this figure.
pub fn report_deep_wake(wake_at_us: u64, boot_us: i64) {
    let drawn = draw_now();
    let now = wall_us();
    let since_timer = if wake_at_us > 0 && now > wake_at_us { ((now - wake_at_us) / 1000).to_string() } else { "?".into() };
    log::info!(
        target: "power",
        "returned from deep sleep: screen drawn {since_timer} ms after the timer fired; app start to drawn {} ms (redraw {} ms)",
        (now_us() - boot_us) / 1000,
        drawn / 1000
    );
}

/// Invalidate the whole screen and draw it now. Returns the time it took in µs.
pub fn draw_now() -> i64 {
    let t0 = now_us();
    unsafe {
        lv::lv_obj_invalidate(lv::lv_screen_active());
        lv::lv_refr_now(ptr::null_mut());
    }
    now_us() - t0
}

fn set_output(gpio: i32, high: bool) {
    let cfg = gpio_config_t { pin_bit_mask: 1u64 << gpio, mode: gpio_mode_t_GPIO_MODE_OUTPUT, ..Default::default() };
    unsafe {
        gpio_set_level(gpio, high.into());
        gpio_config(&cfg);
        gpio_set_level(gpio, high.into());
    }
}

fn flush_console() {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    unsafe { esp_rom_delay_us(20_000) };
}
