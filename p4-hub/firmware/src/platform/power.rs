//! The hardware under the power state machine (`p4_hub_base::power`): the
//! ESP-IDF calls for the backlight, the panel, the touch controller, the radio
//! chip's enable pin, frequency scaling, light sleep and deep sleep. The pins
//! come from the board module.

use core::mem::MaybeUninit;
use core::ptr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::boot::BootRecord;
use p4_hub_base::hal::{
    Armed, AutoSleep, BootInfo, DeepKeep, DeepWake, LightSleep, Outcome, PanelCmd, PowerHw,
    ResetClass, SleepTimes,
};

use p4_hub_base::power::DEEP_HOLD_PADS;

use super::bringup::{self, Backlight, Dsi, FlushDone, SharedTouch, err_name, outcome, touch_line};

const RADIO_ENABLE_GPIO: Option<i32> = match &BOARD.radio {
    Some(radio) => Some(radio.enable_gpio),
    None => None,
};
const WAKE_GPIO: i32 = BOARD.wake_gpio;

/// The MIPI DCS code of a panel command.
fn dcs_code(cmd: PanelCmd) -> i32 {
    match cmd {
        PanelCmd::SleepIn => 0x10,
        PanelCmd::SleepOut => 0x11,
        PanelCmd::DisplayOff => 0x28,
        PanelCmd::DisplayOn => 0x29,
    }
}

/// Kept in LP memory across deep sleep, so the next boot can time its wake.
#[repr(C)]
struct DeepSleepRecord {
    magic: u32,
    /// A caller's tag, handed back by `boot_info` (the power test's step).
    tag: u32,
    brightness: u32,
    radio_on: u32,
    /// Wall time (RTC-backed) at which the wake timer fires, in microseconds.
    wake_at_us: u64,
}

const RECORD_MAGIC: u32 = 0x5045_5752; // "PEWR"

#[unsafe(link_section = ".rtc.data")]
static mut RECORD: DeepSleepRecord = DeepSleepRecord {
    magic: 0,
    tag: 0,
    brightness: 0,
    radio_on: 0,
    wake_at_us: 0,
};

/// One call to `esp_pm_configure`. `idle_mhz`: the CPU clock while idle.
fn pm_configure(idle_mhz: i32, light_sleep: bool) -> esp_err_t {
    let cfg = esp_pm_config_t {
        max_freq_mhz: BOARD.chip.cpu_max_mhz,
        min_freq_mhz: idle_mhz,
        light_sleep_enable: light_sleep,
    };
    unsafe { esp_pm_configure((&cfg as *const esp_pm_config_t).cast()) }
}

/// The text that `esp_pm_dump_locks` prints, read into memory: the console
/// does not work while the chip sleeps by itself.
fn pm_dump_text() -> Option<String> {
    unsafe {
        let mut buf: *mut core::ffi::c_char = ptr::null_mut();
        let mut len: usize = 0;
        let out = open_memstream(&mut buf, &mut len);
        if out.is_null() {
            return None;
        }
        esp_pm_dump_locks(out.cast());
        fclose(out);
        if buf.is_null() {
            return None;
        }
        let text =
            String::from_utf8_lossy(core::slice::from_raw_parts(buf.cast(), len)).into_owned();
        free(buf.cast());
        Some(text)
    }
}

/// Read the two sleep counts out of the profiling text of ESP-IDF v5.5
/// (`pm_impl.c`, `esp_pm_impl_dump_stats`). The time rows of that text are
/// not read: see `SleepTimes::asleep_us`. None: no such line, because
/// CONFIG_PM_PROFILING is off.
fn parse_sleep_counts(text: &str) -> Option<(u32, u32)> {
    let mut words = text
        .lines()
        .find_map(|line| line.strip_prefix("light_sleep_counts:"))?
        .split_whitespace();
    let sleeps = words.next()?.parse().ok()?;
    let refused = words
        .next()?
        .strip_prefix("light_sleep_reject_counts:")?
        .parse()
        .ok()?;
    Some((sleeps, refused))
}

/// The time asleep since start, summed by ESP-IDF's light sleep exit callback.
/// ESP-IDF's clock mode table is not used for it: it books a sleep as full
/// clock time when an interrupt on the other core lands as the sleep starts
/// (RT-17, display board power). The target has no 64-bit atomics; the
/// callback runs inside ESP-IDF's own critical section (a spinlock), and this
/// one is a spinlock too.
mod slept {
    use core::cell::Cell;

    use esp_idf_svc::hal::interrupt::IsrCriticalSection;
    use esp_idf_svc::sys::*;

    static LOCK: IsrCriticalSection = IsrCriticalSection::new();
    /// None until the callback is registered.
    struct Total(Cell<Option<i64>>);
    // Every access holds LOCK.
    unsafe impl Sync for Total {}
    static TOTAL: Total = Total(Cell::new(None));

    unsafe extern "C" fn on_exit(slept_us: i64, _arg: *mut core::ffi::c_void) -> esp_err_t {
        // Most idle passes do not try a sleep.
        if slept_us != 0 {
            let _guard = LOCK.enter();
            TOTAL.0.set(TOTAL.0.get().map(|total| total + slept_us));
        }
        ESP_OK
    }

    /// Start the sum. Call once: ESP-IDF refuses a second registration.
    pub fn register() {
        let mut cfg = esp_pm_sleep_cbs_register_config_t {
            exit_cb: Some(on_exit),
            ..Default::default()
        };
        let err = unsafe { esp_pm_light_sleep_register_cbs(&mut cfg) };
        if err == ESP_OK {
            let _guard = LOCK.enter();
            TOTAL.0.set(Some(0));
        } else {
            log::warn!(target: "power", "the time asleep cannot be counted: {err}");
        }
    }

    /// None: the sum never started.
    pub fn total_us() -> Option<i64> {
        let _guard = LOCK.enter();
        TOTAL.0.get()
    }
}

/// The boot record (`p4_hub_base::boot`). `.rtc_noinit` is in LP memory, and
/// neither the bootloader nor the start-up code writes to it: `.rtc.data`
/// above is loaded again on every boot that is not a deep sleep wake, so a
/// count kept there would start again after each panic. After a power-on this
/// memory holds anything; the base checks the record before it trusts it.
#[unsafe(link_section = ".rtc_noinit")]
static mut BOOT_RECORD: MaybeUninit<BootRecord> = MaybeUninit::uninit();

/// The settings store's start guard (`platform::nvs`): set while the store
/// starts, so a boot that dies inside the start-up is seen by the next one.
#[unsafe(link_section = ".rtc_noinit")]
static mut NVS_GUARD: MaybeUninit<u32> = MaybeUninit::uninit();

pub fn nvs_guard() -> u32 {
    unsafe { (&raw const NVS_GUARD).cast::<u32>().read_volatile() }
}

pub fn set_nvs_guard(value: u32) {
    unsafe { (&raw mut NVS_GUARD).cast::<u32>().write_volatile(value) };
}

pub fn store_boot_record(record: BootRecord) {
    unsafe {
        (&raw mut BOOT_RECORD)
            .cast::<BootRecord>()
            .write_volatile(record)
    };
}

/// Arm the wake timer. The fault test `sleep-no-timer` makes it fail.
unsafe fn arm_timer(secs: u32) -> esp_err_t {
    #[cfg(feature = "fault-test")]
    if p4_hub_base::fault_test::FAULT == p4_hub_base::fault_test::Fault::SleepNoTimer {
        return ESP_ERR_INVALID_ARG;
    }
    unsafe { esp_sleep_enable_timer_wakeup(u64::from(secs) * 1_000_000) }
}

/// The result of arming the wake line. The fault test `sleep-no-line` makes it
/// a failure.
fn wake_line_result(err: esp_err_t) -> esp_err_t {
    #[cfg(feature = "fault-test")]
    if p4_hub_base::fault_test::FAULT == p4_hub_base::fault_test::Fault::SleepNoLine {
        return ESP_ERR_INVALID_ARG;
    }
    err
}

fn wall_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_micros() as u64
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

pub struct EspPower {
    dsi: Option<Dsi>,
    flush_done: FlushDone,
    touch: SharedTouch,
    backlight: Backlight,
    redraw: fn(),
    /// True while the test mode of `auto_sleep` is on.
    wake_at_rest: bool,
}

impl EspPower {
    /// `redraw` draws the whole screen and returns when it is on the panel.
    pub fn new(
        dsi: Dsi,
        flush_done: FlushDone,
        touch: SharedTouch,
        backlight: Backlight,
        redraw: fn(),
    ) -> Self {
        slept::register();
        EspPower {
            dsi: Some(dsi),
            flush_done,
            touch,
            backlight,
            redraw,
            wake_at_rest: false,
        }
    }
}

impl PowerHw for EspPower {
    fn now_us(&self) -> i64 {
        super::now_us()
    }

    fn wall_us(&self) -> u64 {
        wall_us()
    }

    fn delay_ms(&mut self, ms: u32) {
        super::delay_ms(ms);
    }

    fn cpu_mhz(&self) -> u32 {
        unsafe { esp_rom_get_cpu_ticks_per_us() }
    }

    fn mem_report(&self) -> String {
        super::mem_report()
    }

    fn free_kb(&self) -> (u32, u32) {
        super::free_kb()
    }

    /// Brightness 0 pulls the backlight pin low, which also turns the LED
    /// driver off.
    fn backlight(&mut self, percent: u32) -> Outcome {
        self.backlight.set_percent(percent)
    }

    fn panel_cmd(&mut self, cmd: PanelCmd) -> Outcome {
        outcome(match &self.dsi {
            Some(d) => unsafe { esp_lcd_panel_io_tx_param(d.io, dcs_code(cmd), ptr::null(), 0) },
            None => ESP_ERR_INVALID_STATE,
        })
    }

    fn touch_sleep(&mut self) -> Outcome {
        self.touch.sleep()
    }

    fn touch_wake(&mut self) -> Outcome {
        self.touch.wake()
    }

    fn touch_read(&mut self) -> Outcome {
        self.touch.read_data()
    }

    fn touch_present(&self) -> bool {
        self.touch.present()
    }

    fn touch_recover(&mut self) -> Outcome {
        self.touch.recover()
    }

    fn radio_enable(&mut self, on: bool) {
        let Some(gpio) = RADIO_ENABLE_GPIO else {
            return;
        };
        if on {
            unsafe { gpio_hold_dis(gpio) };
        }
        set_output(gpio, on);
        // So that `radio_enable_level` reads the pad.
        unsafe { gpio_input_enable(gpio) };
    }

    fn radio_enable_level(&self) -> Option<bool> {
        RADIO_ENABLE_GPIO.map(radio_pad_is_high)
    }

    #[cfg(feature = "radio-test")]
    fn radio_proof_start(&mut self, window_s: u32) -> Outcome {
        super::radio::start(window_s)
    }

    #[cfg(feature = "radio-test")]
    fn radio_proof_poll(&mut self) -> Option<p4_hub_base::hal::RadioProof> {
        super::radio::poll()
    }

    fn dsi_down(&mut self) {
        if let Some(d) = self.dsi.take() {
            bringup::dsi_down(d);
        }
    }

    fn dsi_up(&mut self) {
        if self.dsi.is_none() {
            self.dsi = Some(bringup::dsi_up(self.flush_done));
        }
    }

    /// Needs CONFIG_PM_ENABLE. The drop shows in the `pm:` config line and in
    /// the lock list, where no driver lock is held.
    fn dfs(&mut self, on: bool) -> Outcome {
        outcome(pm_configure(
            if on {
                BOARD.chip.cpu_idle_mhz
            } else {
                BOARD.chip.cpu_max_mhz
            },
            false,
        ))
    }

    /// Lists every PM lock and whether it is held: a held lock keeps the CPU
    /// at full speed.
    fn dump_clock_locks(&mut self) {
        unsafe {
            let out = (*__getreent())._stdout;
            esp_pm_dump_locks(out.cast());
            fflush(out);
        }
    }

    /// Needs CONFIG_FREERTOS_USE_TICKLESS_IDLE. ESP-IDF arms a timer for each
    /// of these sleeps itself (`vApplicationSleep` in `pm_impl.c`), so none
    /// starts without a wake source; the touch line is the second one.
    fn auto_sleep(&mut self, mode: AutoSleep) -> Outcome {
        if mode == AutoSleep::Off {
            // The same switch as `dfs(false)`: the clock back to the maximum.
            let err = pm_configure(BOARD.chip.cpu_max_mhz, false);
            touch_line::wake_source(false, self.wake_at_rest);
            self.wake_at_rest = false;
            return outcome(err);
        }
        let at_rest = mode == AutoSleep::OnWakeAtRest;
        let mut err = touch_line::wake_source(true, at_rest);
        if err == ESP_OK {
            err = pm_configure(BOARD.chip.cpu_idle_mhz, true);
        }
        if err == ESP_OK {
            self.wake_at_rest = at_rest;
        } else {
            touch_line::wake_source(false, at_rest);
        }
        outcome(err)
    }

    fn sleep_times(&mut self) -> Option<SleepTimes> {
        let asleep_us = slept::total_us()?;
        let (sleeps, refused) = parse_sleep_counts(&pm_dump_text()?)?;
        Some(SleepTimes {
            asleep_us,
            sleeps,
            refused,
        })
    }

    fn touch_signals(&self) -> u32 {
        touch_line::signals()
    }

    #[cfg(feature = "power-test")]
    fn touch_stand_in(&mut self, ms: u32) -> Outcome {
        outcome(touch_line::stand_in(ms))
    }

    fn redraw(&mut self) {
        (self.redraw)()
    }

    /// A timer, the wake line and, with the `link` feature, a byte on the link
    /// UART.
    fn arm_light_sleep(&mut self, timer_secs: u32) -> Armed {
        unsafe {
            let timer = arm_timer(timer_secs);
            let input = gpio_config_t {
                pin_bit_mask: 1u64 << WAKE_GPIO,
                mode: gpio_mode_t_GPIO_MODE_INPUT,
                pull_up_en: gpio_pullup_t_GPIO_PULLUP_ENABLE,
                ..Default::default()
            };
            // Without the pull-up the line reads low, a wake that is already
            // there, and the chip refuses to sleep.
            let pin = gpio_config(&input);
            let line = wake_line_result(gpio_wakeup_enable(
                WAKE_GPIO,
                gpio_int_type_t_GPIO_INTR_LOW_LEVEL,
            ));
            let gpio = esp_sleep_enable_gpio_wakeup();
            #[allow(unused_mut)]
            let mut others_ok = pin == ESP_OK && line == ESP_OK && gpio == ESP_OK;
            let report = format!(
                "timer {timer_secs} s {}, gpio{WAKE_GPIO} {} / {} / {}",
                err_name(timer),
                err_name(pin),
                err_name(line),
                err_name(gpio)
            );
            #[cfg(feature = "link")]
            let report = {
                let link_uart = BOARD.link.port;
                let uart = esp_sleep_enable_uart_wakeup(link_uart as i32);
                others_ok &= uart == ESP_OK;
                format!("{report}, uart{link_uart} {}", err_name(uart))
            };
            Armed {
                timer: outcome(timer),
                others_ok,
                report,
            }
        }
    }

    fn light_sleep(&mut self) -> LightSleep {
        // ESP_ERR_INVALID_STATE here means a wake source was already active
        // (an unconfigured wake line read low): the chip returns at once, awake.
        let err = unsafe { esp_light_sleep_start() };
        let woke_at_us = super::now_us();
        let cause = unsafe { esp_sleep_get_wakeup_cause() };
        self.disarm_sleep();
        LightSleep {
            outcome: outcome(err),
            woke_at_us,
            wake_source: wake_cause_name(cause),
            by_timer: cause == esp_sleep_source_t_ESP_SLEEP_WAKEUP_TIMER,
        }
    }

    /// A timer and the wake line (ext1: only LP pins wake the chip from deep
    /// sleep).
    fn arm_deep_sleep(&mut self, timer_secs: u32, keep: DeepKeep) -> Armed {
        unsafe {
            let timer = arm_timer(timer_secs);
            let pull = rtc_gpio_pullup_en(WAKE_GPIO);
            let line = wake_line_result(esp_sleep_enable_ext1_wakeup_io(
                1 << WAKE_GPIO,
                esp_sleep_ext1_wakeup_mode_t_ESP_EXT1_WAKEUP_ANY_LOW,
            ));
            let rec = &raw mut RECORD;
            (*rec).magic = RECORD_MAGIC;
            (*rec).tag = keep.tag;
            (*rec).brightness = keep.brightness;
            (*rec).radio_on = keep.radio_on.into();
            (*rec).wake_at_us = wall_us() + u64::from(timer_secs) * 1_000_000;
            Armed {
                timer: outcome(timer),
                others_ok: pull == ESP_OK && line == ESP_OK,
                report: format!(
                    "timer {timer_secs} s {}, ext1 gpio{WAKE_GPIO} {} / {}",
                    err_name(timer),
                    err_name(pull),
                    err_name(line)
                ),
            }
        }
    }

    fn disarm_sleep(&mut self) {
        unsafe {
            gpio_wakeup_disable(WAKE_GPIO);
            esp_sleep_disable_wakeup_source(esp_sleep_source_t_ESP_SLEEP_WAKEUP_ALL);
            (*(&raw mut RECORD)).magic = 0;
        }
    }

    fn deep_sleep(&mut self) -> ! {
        unsafe {
            if let Some(gpio) = RADIO_ENABLE_GPIO {
                // Keep the radio chip's enable pin low through the sleep.
                // Doubtful on chip revision v1.3: ESP-IDF says single-pad hold
                // in deep sleep needs v3.0 (DIG-399). Without it the radio
                // chip's pull-up wins.
                gpio_hold_en(gpio);
            }
            if let Some(value) = DEEP_HOLD_PADS {
                if value == "control" {
                    // The control run of the trial: hold the pin high. If
                    // the wake reads low here too, the read proves nothing.
                    self.radio_enable(true);
                }
                // Every digital pad keeps its level, the console's among
                // them: the next boot prints nothing until `boot_info`
                // releases the hold.
                gpio_force_hold_all();
            }
            esp_deep_sleep_start()
        }
    }

    fn flush_console(&mut self) {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        unsafe { esp_rom_delay_us(20_000) };
    }
}

/// At boot: the reset reason and the wake source, and the deep sleep record if
/// this boot is the wake from one. Releases the radio chip's enable pin, which
/// a deep sleep holds.
pub fn boot_info() -> BootInfo {
    let cause = unsafe { esp_sleep_get_wakeup_cause() };
    let reason = unsafe { esp_reset_reason() };
    let deep_wake = unsafe {
        if DEEP_HOLD_PADS.is_some() && reason == esp_reset_reason_t_ESP_RST_DEEPSLEEP {
            // Read the pad while the hold still has it: low means the hold
            // kept the radio chip off through the sleep.
            let held = RADIO_ENABLE_GPIO.map(|gpio| {
                gpio_input_enable(gpio);
                radio_pad_is_high(gpio)
            });
            gpio_force_unhold_all();
            log::info!(target: "power", "hold-all-pads: radio enable pin read {held:?} before the release");
        }
        if let Some(gpio) = RADIO_ENABLE_GPIO {
            gpio_hold_dis(gpio);
        }
        let rec = &raw mut RECORD;
        let valid = (*rec).magic == RECORD_MAGIC && reason == esp_reset_reason_t_ESP_RST_DEEPSLEEP;
        (*rec).magic = 0;
        valid.then(|| DeepWake {
            keep: DeepKeep {
                tag: (*rec).tag,
                brightness: (*rec).brightness.min(100),
                radio_on: (*rec).radio_on != 0,
            },
            wake_at_us: (*rec).wake_at_us,
        })
    };
    let (reset_name, reset_class) = reset_words(reason);
    BootInfo {
        reset_reason: reason,
        reset_name,
        reset_class,
        prior_record: unsafe {
            (&raw const BOOT_RECORD)
                .cast::<BootRecord>()
                .read_volatile()
        },
        wake_source: wake_cause_name(cause),
        deep_wake,
    }
}

/// The reset reason in words, and what it means for recovery.
#[allow(non_upper_case_globals)]
fn reset_words(reason: esp_reset_reason_t) -> (&'static str, ResetClass) {
    use ResetClass::*;
    match reason {
        esp_reset_reason_t_ESP_RST_POWERON => ("power-on", PowerOn),
        esp_reset_reason_t_ESP_RST_EXT => ("reset pin", PowerOn),
        esp_reset_reason_t_ESP_RST_SW => ("software restart", Asked),
        esp_reset_reason_t_ESP_RST_DEEPSLEEP => ("deep sleep wake", Woke),
        esp_reset_reason_t_ESP_RST_USB => ("USB", Asked),
        esp_reset_reason_t_ESP_RST_JTAG => ("JTAG", Asked),
        esp_reset_reason_t_ESP_RST_SDIO => ("SDIO", Asked),
        esp_reset_reason_t_ESP_RST_PANIC => ("panic", Abnormal),
        esp_reset_reason_t_ESP_RST_INT_WDT => ("interrupt watchdog", Abnormal),
        esp_reset_reason_t_ESP_RST_TASK_WDT => ("task watchdog", Abnormal),
        esp_reset_reason_t_ESP_RST_WDT => ("other watchdog", Abnormal),
        esp_reset_reason_t_ESP_RST_BROWNOUT => ("brownout", Abnormal),
        esp_reset_reason_t_ESP_RST_EFUSE => ("efuse error", Abnormal),
        esp_reset_reason_t_ESP_RST_PWR_GLITCH => ("power glitch", Abnormal),
        esp_reset_reason_t_ESP_RST_CPU_LOCKUP => ("CPU lockup", Abnormal),
        _ => ("unknown", Abnormal),
    }
}

/// The level on the pad. Needs the pad's input on (`radio_enable` does that).
fn radio_pad_is_high(gpio: i32) -> bool {
    unsafe { gpio_get_level(gpio) != 0 }
}

fn set_output(gpio: i32, high: bool) {
    let cfg = gpio_config_t {
        pin_bit_mask: 1u64 << gpio,
        mode: gpio_mode_t_GPIO_MODE_OUTPUT,
        ..Default::default()
    };
    unsafe {
        gpio_set_level(gpio, high.into());
        gpio_config(&cfg);
        gpio_set_level(gpio, high.into());
    }
}
