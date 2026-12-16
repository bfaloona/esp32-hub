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
    Armed, BootInfo, DeepWake, LightSleep, Outcome, PanelCmd, PowerHw, ResetClass,
};

use super::bringup::{self, Backlight, Dsi, FlushDone, SharedTouch, err_name, outcome};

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
    /// Wall time (RTC-backed) at which the wake timer fires, in microseconds.
    wake_at_us: u64,
}

const RECORD_MAGIC: u32 = 0x5045_5752; // "PEWR"

#[unsafe(link_section = ".rtc.data")]
static mut RECORD: DeepSleepRecord = DeepSleepRecord {
    magic: 0,
    tag: 0,
    wake_at_us: 0,
};

/// The boot record (`p4_hub_base::boot`). `.rtc_noinit` is in LP memory, and
/// neither the bootloader nor the start-up code writes to it: `.rtc.data`
/// above is loaded again on every boot that is not a deep sleep wake, so a
/// count kept there would start again after each panic. After a power-on this
/// memory holds anything; the base checks the record before it trusts it.
#[unsafe(link_section = ".rtc_noinit")]
static mut BOOT_RECORD: MaybeUninit<BootRecord> = MaybeUninit::uninit();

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
        EspPower {
            dsi: Some(dsi),
            flush_done,
            touch,
            backlight,
            redraw,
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
        let max = BOARD.chip.cpu_max_mhz;
        let cfg = esp_pm_config_t {
            max_freq_mhz: max,
            min_freq_mhz: if on { BOARD.chip.cpu_idle_mhz } else { max },
            light_sleep_enable: false,
        };
        let err = unsafe { esp_pm_configure((&cfg as *const esp_pm_config_t).cast()) };
        if on {
            // Lists every PM lock and whether it is held: a held lock keeps the CPU at full speed.
            unsafe {
                let out = (*__getreent())._stdout;
                esp_pm_dump_locks(out.cast());
                fflush(out);
            }
        }
        outcome(err)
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
    fn arm_deep_sleep(&mut self, timer_secs: u32, tag: u32) -> Armed {
        unsafe {
            let timer = arm_timer(timer_secs);
            let pull = rtc_gpio_pullup_en(WAKE_GPIO);
            let line = wake_line_result(esp_sleep_enable_ext1_wakeup_io(
                1 << WAKE_GPIO,
                esp_sleep_ext1_wakeup_mode_t_ESP_EXT1_WAKEUP_ANY_LOW,
            ));
            let rec = &raw mut RECORD;
            (*rec).magic = RECORD_MAGIC;
            (*rec).tag = tag;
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
        if let Some(gpio) = RADIO_ENABLE_GPIO {
            gpio_hold_dis(gpio);
        }
        let rec = &raw mut RECORD;
        let valid = (*rec).magic == RECORD_MAGIC && reason == esp_reset_reason_t_ESP_RST_DEEPSLEEP;
        (*rec).magic = 0;
        valid.then(|| DeepWake {
            tag: (*rec).tag,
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
        esp_reset_reason_t_ESP_RST_DEEPSLEEP => ("deep sleep wake", Asked),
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
