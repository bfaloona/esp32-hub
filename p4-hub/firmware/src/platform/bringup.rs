//! Board bring-up, written in Rust over the ESP-IDF C APIs: supplies, the touch
//! bus and controller, the backlight PWM and the MIPI-DSI panel. Every pin,
//! voltage and timing comes from the board module.

use core::cell::RefCell;
use core::ffi::{CStr, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::rc::Rc;

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::hal::{Outcome, TouchSignal};
use p4_hub_base::shell::{ScreenPort, TouchPort, TouchRead};

use super::{parts, touch_io};

/// The live panel, read by the display's flush. Null while the panel is torn down.
static PANEL: AtomicPtr<esp_lcd_panel_t> = AtomicPtr::new(ptr::null_mut());

/// The ESP-IDF name of an error code, for log lines.
pub(crate) fn err_name(err: esp_err_t) -> &'static str {
    unsafe { CStr::from_ptr(esp_err_to_name(err)) }
        .to_str()
        .unwrap_or("?")
}

/// An error code as the base logic sees it: ok or not, with the ESP-IDF name.
pub(crate) fn outcome(err: esp_err_t) -> Outcome {
    Outcome {
        ok: err == ESP_OK,
        name: err_name(err),
    }
}

pub(crate) fn ok(what: &str, err: esp_err_t) {
    if err != ESP_OK {
        panic!("{what} failed: {}", err_name(err));
    }
}

/// A binary semaphore the DPI panel gives from its ISR when a draw is copied.
#[derive(Clone, Copy)]
pub struct FlushDone(QueueHandle_t);

impl FlushDone {
    pub fn wait(&self) {
        unsafe { xQueueSemaphoreTake(self.0, 1000) };
    }
}

unsafe extern "C" fn on_color_trans_done(
    _panel: esp_lcd_panel_handle_t,
    _edata: *mut esp_lcd_dpi_panel_event_data_t,
    user_ctx: *mut c_void,
) -> bool {
    let mut woken: BaseType_t = 0;
    unsafe { xQueueGiveFromISR(user_ctx.cast(), &mut woken) };
    woken != 0
}

#[derive(Clone, Copy)]
pub struct Backlight;

impl Backlight {
    fn init() -> Self {
        let timer = ledc_timer_config_t {
            speed_mode: ledc_mode_t_LEDC_LOW_SPEED_MODE,
            duty_resolution: BOARD.backlight.duty_bits,
            timer_num: ledc_timer_t_LEDC_TIMER_0,
            freq_hz: BOARD.backlight.pwm_hz,
            clk_cfg: soc_periph_ledc_clk_src_legacy_t_LEDC_USE_PLL_DIV_CLK,
            ..Default::default()
        };
        let channel = ledc_channel_config_t {
            gpio_num: BOARD.backlight.gpio,
            speed_mode: ledc_mode_t_LEDC_LOW_SPEED_MODE,
            channel: ledc_channel_t_LEDC_CHANNEL_0,
            intr_type: ledc_intr_type_t_LEDC_INTR_DISABLE,
            timer_sel: ledc_timer_t_LEDC_TIMER_0,
            duty: 0,
            hpoint: 0,
            ..Default::default()
        };
        unsafe {
            ok("ledc timer", ledc_timer_config(&timer));
            ok("ledc channel", ledc_channel_config(&channel));
        }
        Backlight
    }

    pub fn set_percent(&self, percent: u32) -> Outcome {
        let duty = (BOARD.backlight.duty)(percent);
        let err = unsafe {
            let e = ledc_set_duty(
                ledc_mode_t_LEDC_LOW_SPEED_MODE,
                ledc_channel_t_LEDC_CHANNEL_0,
                duty,
            );
            if e == ESP_OK {
                ledc_update_duty(
                    ledc_mode_t_LEDC_LOW_SPEED_MODE,
                    ledc_channel_t_LEDC_CHANNEL_0,
                )
            } else {
                e
            }
        };
        outcome(err)
    }
}

/// The touch controller's interrupt line. The controller moves the line away
/// from its rest level when it has a touch to report. The line's interrupt
/// wakes the main task from its wait, and in the low state the same level
/// wakes the chip from its sleep.
///
/// The interrupt is a level interrupt, because only a level can wake the chip
/// and the wake setting and the interrupt type are one field of the pin. A
/// level interrupt fires for as long as the level holds, so the handler turns
/// itself off; the next read of the controller turns it on again.
pub(crate) mod touch_line {
    use super::*;

    const GPIO: i32 = BOARD.touch.int_gpio;
    const REST_HIGH: bool = BOARD.touch.int_rests_high;

    /// True while the interrupt is set up and the line is trusted.
    static ARMED: AtomicBool = AtomicBool::new(false);
    static SIGNALED: AtomicBool = AtomicBool::new(false);
    /// How often the handler has run since start.
    static SIGNALS: AtomicU32 = AtomicU32::new(0);
    /// The low 32 bits of the time of the last signal, in microseconds.
    static SIGNAL_AT: AtomicU32 = AtomicU32::new(0);
    /// True: the handler turned itself off; the next read turns it on.
    static HANDLER_OFF: AtomicBool = AtomicBool::new(false);
    /// True: the interrupt service has the handler.
    static HANDLER_ADDED: AtomicBool = AtomicBool::new(false);
    /// True: a stand-in touch is on its way to the next read.
    static STAND_IN: AtomicBool = AtomicBool::new(false);
    /// The task that waits for the line.
    static WAITER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    /// Do not try to arm before this time, in milliseconds since start: the
    /// controller needs a moment after its wake before it drives the line.
    static ARM_AFTER_MS: AtomicU32 = AtomicU32::new(0);

    fn now_ms() -> u32 {
        (super::super::now_us() / 1000) as u32
    }
    #[cfg(feature = "power-test")]
    static STAND_IN_TIMER: AtomicPtr<esp_timer> = AtomicPtr::new(ptr::null_mut());

    const fn level_type(high: bool) -> gpio_int_type_t {
        if high {
            gpio_int_type_t_GPIO_INTR_HIGH_LEVEL
        } else {
            gpio_int_type_t_GPIO_INTR_LOW_LEVEL
        }
    }
    /// The level the controller signals with, and the rest level.
    const ACTIVE: gpio_int_type_t = level_type(!REST_HIGH);
    const REST: gpio_int_type_t = level_type(REST_HIGH);

    unsafe extern "C" fn on_level(_arg: *mut c_void) {
        unsafe {
            gpio_intr_disable(GPIO);
            HANDLER_OFF.store(true, Ordering::Release);
            SIGNAL_AT.store(esp_timer_get_time() as u32, Ordering::Relaxed);
            SIGNALED.store(true, Ordering::Release);
            SIGNALS.fetch_add(1, Ordering::Relaxed);
            let waiter = WAITER.load(Ordering::Relaxed);
            if !waiter.is_null() {
                let mut woken: BaseType_t = 0;
                vTaskGenericNotifyGiveFromISR(waiter.cast(), 0, &mut woken);
                if woken != 0 {
                    vPortYieldFromISR();
                }
            }
        }
    }

    /// How often the line has signaled since start.
    pub fn signals() -> u32 {
        SIGNALS.load(Ordering::Relaxed)
    }

    /// The calling task is the one that `wait` runs on.
    pub fn set_waiter() {
        WAITER.store(
            unsafe { xTaskGetCurrentTaskHandle() }.cast(),
            Ordering::Relaxed,
        );
    }

    /// Wait until the line signals, `ms` at most.
    pub fn wait(ms: u32) {
        unsafe { ulTaskGenericNotifyTake(0, 1, ms * configTICK_RATE_HZ / 1000) };
    }

    /// The controller is asleep or gone: the line means nothing.
    pub fn disarm() {
        ARMED.store(false, Ordering::Release);
        unsafe { gpio_intr_disable(GPIO) };
    }

    /// Set the interrupt up `after_ms` from now. The driver leaves the pin as
    /// an output after each wake of the controller, so this follows every
    /// wake and every new driver.
    pub fn arm_soon(after_ms: u32) {
        disarm();
        ARM_AFTER_MS.store(now_ms() + after_ms, Ordering::Relaxed);
    }

    /// Set the interrupt up if it is time. The line must be at its rest level:
    /// with a finger on the screen, or a line that does not work, the level
    /// interrupt would fire without end. Then this tries again a moment later
    /// and the base reads on a timer.
    fn arm_if_due() {
        let now = now_ms();
        if now < ARM_AFTER_MS.load(Ordering::Relaxed) {
            return;
        }
        let input = gpio_config_t {
            pin_bit_mask: 1u64 << GPIO,
            mode: gpio_mode_t_GPIO_MODE_INPUT,
            ..Default::default()
        };
        unsafe {
            gpio_config(&input);
            if (gpio_get_level(GPIO) != 0) != REST_HIGH {
                // Seen at each start: the line is active until the first read.
                ARM_AFTER_MS.store(now + 200, Ordering::Relaxed);
                return;
            }
            // The service and the handler stay for good; a later arm only
            // turns the interrupt on again. A second install would print an
            // error line, and a line costs milliseconds in the wake path.
            let first = !HANDLER_ADDED.load(Ordering::Relaxed);
            let add = if first {
                gpio_install_isr_service(0);
                gpio_isr_handler_add(GPIO, Some(on_level), ptr::null_mut())
            } else {
                ESP_OK
            };
            SIGNALED.store(false, Ordering::Release);
            HANDLER_OFF.store(false, Ordering::Release);
            let kind = gpio_set_intr_type(GPIO, ACTIVE);
            let on = gpio_intr_enable(GPIO);
            if add == ESP_OK && kind == ESP_OK && on == ESP_OK {
                ARMED.store(true, Ordering::Release);
                if first {
                    HANDLER_ADDED.store(true, Ordering::Relaxed);
                    log::info!(target: "touch", "interrupt line on gpio{GPIO} armed, rest level {}", REST_HIGH as u8);
                }
            } else {
                ARM_AFTER_MS.store(now + 10_000, Ordering::Relaxed);
                log::error!(target: "touch", "interrupt line not armed: {} / {} / {}", err_name(add), err_name(kind), err_name(on));
            }
        }
    }

    /// What the line said since the last call.
    pub fn take() -> TouchSignal {
        if !ARMED.load(Ordering::Acquire) {
            arm_if_due();
            return TouchSignal::NoLine;
        }
        if !SIGNALED.swap(false, Ordering::AcqRel) {
            return TouchSignal::Quiet;
        }
        // The stamp holds the low 32 bits of the time: the signal is the last
        // moment before now with these bits.
        let now = super::super::now_us();
        let ago = (now as u32).wrapping_sub(SIGNAL_AT.load(Ordering::Relaxed));
        TouchSignal::At(now - i64::from(ago))
    }

    /// Call after each read of the controller: the read ended the signal, so
    /// the handler can listen again. Returns true once after a stand-in touch.
    pub fn after_read() -> bool {
        let stand_in = STAND_IN.swap(false, Ordering::AcqRel);
        unsafe {
            if stand_in {
                gpio_set_intr_type(GPIO, ACTIVE);
            }
            if HANDLER_OFF.swap(false, Ordering::AcqRel) && ARMED.load(Ordering::Acquire) {
                gpio_intr_enable(GPIO);
            }
        }
        stand_in
    }

    /// The line's level also wakes the chip from its own sleeps (`on`), or
    /// not. `at_rest`: a test that makes the rest level the wake level.
    pub fn wake_source(on: bool, at_rest: bool) -> esp_err_t {
        unsafe {
            if !on {
                gpio_wakeup_disable(GPIO);
                esp_sleep_disable_wakeup_source(esp_sleep_source_t_ESP_SLEEP_WAKEUP_GPIO);
                // The wake setting changed the pin's interrupt type.
                if at_rest {
                    arm_soon(0);
                } else if ARMED.load(Ordering::Acquire) {
                    gpio_set_intr_type(GPIO, ACTIVE);
                }
                return ESP_OK;
            }
            if at_rest {
                disarm();
            } else if !ARMED.load(Ordering::Acquire) {
                // No trusted line: the timed read is the only wake.
                return ESP_OK;
            }
            let line = gpio_wakeup_enable(GPIO, if at_rest { REST } else { ACTIVE });
            if line != ESP_OK {
                return line;
            }
            esp_sleep_enable_gpio_wakeup()
        }
    }

    #[cfg(feature = "power-test")]
    unsafe extern "C" fn stand_in_fired(_arg: *mut c_void) {
        // The pin's interrupt now fires on the level the line rests at, so
        // the real handler runs with no finger on the screen.
        STAND_IN.store(true, Ordering::Release);
        unsafe {
            gpio_set_intr_type(GPIO, REST);
            gpio_intr_enable(GPIO);
        }
    }

    /// A test: after `ms`, the line's interrupt fires as for a touch, and the
    /// next read of the controller reports a finger.
    #[cfg(feature = "power-test")]
    pub fn stand_in(ms: u32) -> esp_err_t {
        if !ARMED.load(Ordering::Acquire) {
            return ESP_ERR_INVALID_STATE;
        }
        unsafe {
            let mut timer = STAND_IN_TIMER.load(Ordering::Relaxed);
            if timer.is_null() {
                let args = esp_timer_create_args_t {
                    callback: Some(stand_in_fired),
                    name: c"touch stand-in".as_ptr(),
                    ..Default::default()
                };
                let err = esp_timer_create(&args, &mut timer);
                if err != ESP_OK {
                    return err;
                }
                STAND_IN_TIMER.store(timer, Ordering::Relaxed);
            }
            esp_timer_start_once(timer, u64::from(ms) * 1000)
        }
    }
}

/// What the base hears when the board runs without its touch controller.
const TOUCH_ABSENT: Outcome = Outcome {
    ok: false,
    name: "absent",
};

/// The touch controller's driver. Dropping it deletes the driver and its bus
/// device.
struct Touch {
    handle: esp_lcd_touch_handle_t,
    io: esp_lcd_panel_io_handle_t,
}

impl Drop for Touch {
    fn drop(&mut self) {
        unsafe {
            esp_lcd_touch_del(self.handle);
            esp_lcd_panel_io_del(self.io);
        }
    }
}

/// How long the quick search waits for an address to answer.
const QUICK_PROBE_MS: i32 = 10;
/// One search in this many is a full one, with a reset of the controller.
const FULL_SEARCH_EVERY: u32 = 6;

/// The touch controller's place on the board: the bus, and the driver if the
/// controller answered. The one holder of the driver handle.
struct TouchSlot {
    bus: i2c_master_bus_handle_t,
    touch: Option<Touch>,
    /// Searches for a controller that is absent, since the last full one.
    searches: u32,
}

/// The touch controller as shared by the input glue and the power code. Both
/// run on the main task, one at a time. The board runs without the controller
/// when it does not answer: every call then reports "absent".
#[derive(Clone)]
pub struct SharedTouch(Rc<RefCell<TouchSlot>>);

impl SharedTouch {
    fn call(&self, f: unsafe extern "C" fn(esp_lcd_touch_handle_t) -> esp_err_t) -> Outcome {
        match &self.0.borrow().touch {
            Some(touch) => outcome(unsafe { f(touch.handle) }),
            None => TOUCH_ABSENT,
        }
    }

    pub fn present(&self) -> bool {
        self.0.borrow().touch.is_some()
    }

    pub fn sleep(&self) -> Outcome {
        // A sleeping controller does not drive its interrupt line.
        touch_line::disarm();
        self.call(esp_lcd_touch_enter_sleep)
    }

    pub fn wake(&self) -> Outcome {
        #[cfg(feature = "fault-test")]
        {
            use core::sync::atomic::AtomicU32;
            use p4_hub_base::fault_test::{FAULT, Fault};
            static WAKES: AtomicU32 = AtomicU32::new(0);
            // Leave out the first wake signal, then the third and the fourth.
            if FAULT == Fault::TouchStuck
                && matches!(WAKES.fetch_add(1, Ordering::Relaxed), 0 | 2 | 3)
            {
                return outcome(ESP_OK);
            }
        }
        let woke = self.call(esp_lcd_touch_exit_sleep);
        touch_line::arm_soon(TOUCH_LINE_AFTER_WAKE_MS);
        woke
    }

    /// Read the controller's data and discard it.
    pub fn read_data(&self) -> Outcome {
        let read = self.call(esp_lcd_touch_read_data);
        touch_line::after_read();
        read
    }

    /// Delete the driver, reset the controller by its reset pin and look for
    /// it again at each address. The reset can move the controller to its
    /// other address, so the old driver cannot stay.
    pub fn recover(&self) -> Outcome {
        let mut slot = self.0.borrow_mut();
        let addresses = probe_addresses();
        if slot.touch.is_none() {
            // A full search resets the controller and builds a driver for each
            // address: about 90 ms and some error lines. So first ask the bus
            // whether a part answers, and do the full search (its reset can
            // bring a stuck controller back) only now and then.
            slot.searches += 1;
            if !bus_answers(slot.bus, addresses) && slot.searches % FULL_SEARCH_EVERY != 0 {
                return TOUCH_ABSENT;
            }
        }
        slot.touch = None;
        touch_line::disarm();
        slot.touch = Touch::probe(slot.bus, addresses, false);
        match slot.touch {
            Some(_) => outcome(ESP_OK),
            None => TOUCH_ABSENT,
        }
    }
}

/// How long after its wake signal the controller drives its interrupt line
/// again. Not in the data sheet; a guess, and a line that is not at rest yet
/// only delays the interrupt by a second.
const TOUCH_LINE_AFTER_WAKE_MS: u32 = 100;

impl TouchPort for SharedTouch {
    fn read(&mut self) -> TouchRead {
        let read = match self.0.borrow_mut().touch.as_mut() {
            Some(touch) => touch.read(),
            None => TouchRead::Failed,
        };
        if touch_line::after_read() && read != TouchRead::Failed {
            // The stand-in touch of a test: a finger at the middle.
            return TouchRead::Pressed(
                (BOARD.panel.width / 2) as u16,
                (BOARD.panel.height / 2) as u16,
            );
        }
        read
    }

    fn signal(&mut self) -> TouchSignal {
        if !self.present() {
            return TouchSignal::NoLine;
        }
        touch_line::take()
    }
}

/// Whether a part answers at one of `addresses`: a 1-byte read through a
/// device handle. Not `i2c_master_probe`: after a read cut short by its time
/// limit, the driver keeps that read's place in its op list, and the probe
/// (ESP-IDF 5.5.2) does not reset it. The probe's interrupt then reads ops
/// past the end of its own 2-op list and can store a byte through a stale
/// pointer: a store fault seen at the start after a long idle (RT-21, SD card
/// on the display board, OPEN-8). A device transfer resets that place first.
fn bus_answers(bus: i2c_master_bus_handle_t, addresses: &[u32]) -> bool {
    addresses.iter().any(|&addr| {
        let cfg = i2c_device_config_t {
            dev_addr_length: i2c_addr_bit_len_t_I2C_ADDR_BIT_LEN_7,
            device_address: addr as u16,
            scl_speed_hz: BOARD.touch.bus_hz,
            ..Default::default()
        };
        let mut dev: i2c_master_dev_handle_t = ptr::null_mut();
        let mut byte = 0u8;
        unsafe {
            if i2c_master_bus_add_device(bus, &cfg, &mut dev) != ESP_OK {
                return false;
            }
            let read = i2c_master_receive(dev, &mut byte, 1, QUICK_PROBE_MS);
            i2c_master_bus_rm_device(dev);
            read == ESP_OK
        }
    })
}

/// Rounds of the `touch-stale-read` fault test.
#[cfg(feature = "fault-test")]
const STALE_READ_ROUNDS: u32 = 20;

/// The `touch-stale-read` fault test: a read cut short by a 1 ms limit (200
/// bytes take about 5 ms at 400 kHz), then the quick search, in rounds.
#[cfg(feature = "fault-test")]
fn stale_read_test(bus: i2c_master_bus_handle_t) {
    let addr = BOARD.touch.addresses[0] as u16;
    let cfg = i2c_device_config_t {
        dev_addr_length: i2c_addr_bit_len_t_I2C_ADDR_BIT_LEN_7,
        device_address: addr,
        scl_speed_hz: BOARD.touch.bus_hz,
        ..Default::default()
    };
    let mut buf = [0u8; 200];
    for round in 1..=STALE_READ_ROUNDS {
        let mut dev: i2c_master_dev_handle_t = ptr::null_mut();
        let read = unsafe {
            let added = i2c_master_bus_add_device(bus, &cfg, &mut dev);
            if added != ESP_OK {
                log::error!(target: "fault", "touch-stale-read: device: {}", err_name(added));
                return;
            }
            let read = i2c_master_receive(dev, buf.as_mut_ptr(), buf.len(), 1);
            i2c_master_bus_rm_device(dev);
            read
        };
        let answers = bus_answers(bus, BOARD.touch.addresses);
        log::info!(target: "fault", "touch-stale-read: round {round}: read {}, search {answers}", err_name(read));
    }
    log::info!(target: "fault", "touch-stale-read: {STALE_READ_ROUNDS} rounds done");
}

/// The bus addresses to ask for the touch controller.
fn probe_addresses() -> &'static [u32] {
    #[cfg(feature = "fault-test")]
    {
        use core::sync::atomic::AtomicU32;
        use p4_hub_base::fault_test::{FAULT, Fault};
        static TRIES: AtomicU32 = AtomicU32::new(0);
        let tries = TRIES.fetch_add(1, Ordering::Relaxed);
        if FAULT == Fault::TouchAbsent || (FAULT == Fault::TouchLate && tries < 2) {
            return BOARD.touch.empty_addresses;
        }
    }
    BOARD.touch.addresses
}

impl Touch {
    /// Look for the controller at each address. Creating the driver pulses the
    /// controller's reset pin. None: no address answered.
    /// `hang`: the `touch-hang` fault test holds every read to the time limit.
    fn probe(bus: i2c_master_bus_handle_t, addresses: &[u32], hang: bool) -> Option<Self> {
        let cfg = esp_lcd_touch_config_t {
            x_max: BOARD.panel.width as u16,
            y_max: BOARD.panel.height as u16,
            rst_gpio_num: BOARD.touch.reset_gpio,
            int_gpio_num: BOARD.touch.int_gpio,
            ..Default::default()
        };
        for &addr in addresses {
            let mut handle: esp_lcd_touch_handle_t = ptr::null_mut();
            unsafe {
                let io = match touch_io::new(bus, addr as u16, BOARD.touch.bus_hz, hang) {
                    Ok(io) => io,
                    Err(err) => {
                        log::error!("touch bus device at 0x{addr:02x}: {}", err_name(err));
                        continue;
                    }
                };
                if parts::new_touch(BOARD.touch.part, io, &cfg, &mut handle) == ESP_OK {
                    touch_line::arm_soon(0);
                    log::info!("{} at 0x{addr:02x}", BOARD.touch.label);
                    return Some(Touch { handle, io });
                }
                esp_lcd_panel_io_del(io);
            }
        }
        log::error!("{} not found at {addresses:02x?}", BOARD.touch.label);
        None
    }

    fn read(&mut self) -> TouchRead {
        let (mut x, mut y, mut strength, mut count) = (0u16, 0u16, 0u16, 0u8);
        let pressed = unsafe {
            if esp_lcd_touch_read_data(self.handle) != ESP_OK {
                return TouchRead::Failed;
            }
            esp_lcd_touch_get_coordinates(self.handle, &mut x, &mut y, &mut strength, &mut count, 1)
        };
        if pressed && count > 0 {
            TouchRead::Pressed(x, y)
        } else {
            TouchRead::Released
        }
    }
}

/// The panel as the display glue sees it.
pub struct Screen {
    flush_done: FlushDone,
}

impl ScreenPort for Screen {
    /// A buffer that the DMA2D engine can read, in internal RAM or PSRAM.
    fn draw_buffer(&mut self, len: usize, internal: bool) -> &'static mut [u8] {
        let caps = if internal {
            MALLOC_CAP_INTERNAL
        } else {
            MALLOC_CAP_SPIRAM
        } | MALLOC_CAP_DMA;
        unsafe {
            let ptr = heap_caps_aligned_alloc(64, len, caps).cast::<u8>();
            assert!(!ptr.is_null(), "draw buffer alloc failed");
            core::slice::from_raw_parts_mut(ptr, len)
        }
    }

    fn flush(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, pixels: *const u8) -> bool {
        let panel = PANEL.load(Ordering::Acquire);
        if panel.is_null() {
            return false;
        }
        unsafe { esp_lcd_panel_draw_bitmap(panel, x1, y1, x2, y2, pixels.cast()) };
        // The draw buffer is reused at once, so wait for the DMA copy to finish.
        self.flush_done.wait();
        true
    }
}

/// The MIPI-DSI chain: the PHY's LDO, the bus, the command (DBI) channel and the
/// video (DPI) panel. Kept so the power code can send panel commands and tear
/// the chain down.
pub struct Dsi {
    pub phy_ldo: esp_ldo_channel_handle_t,
    pub bus: esp_lcd_dsi_bus_handle_t,
    pub io: esp_lcd_panel_io_handle_t,
    pub panel: esp_lcd_panel_handle_t,
}

pub struct Board {
    pub dsi: Dsi,
    pub flush_done: FlushDone,
    pub screen: Screen,
    pub touch: SharedTouch,
    pub backlight: Backlight,
}

fn ldo(supply: &p4_hub_base::board::Supply) -> esp_ldo_channel_handle_t {
    let mut handle: esp_ldo_channel_handle_t = ptr::null_mut();
    let cfg = esp_ldo_channel_config_t {
        chan_id: supply.channel,
        voltage_mv: supply.millivolts,
        ..Default::default()
    };
    ok("ldo", unsafe { esp_ldo_acquire_channel(&cfg, &mut handle) });
    handle
}

/// The `touch-hang` fault test acts at the start after a deep sleep.
fn touch_hang_now() -> bool {
    #[cfg(feature = "fault-test")]
    {
        if p4_hub_base::fault_test::touch_hangs() {
            log::warn!(target: "fault", "touch-hang: every touch read of this start is held to the bus's time limit");
            return true;
        }
    }
    false
}

/// The panel's init step, or the `panel-dead` fault test's failure of it.
fn panel_init(panel: esp_lcd_panel_handle_t) -> esp_err_t {
    #[cfg(feature = "fault-test")]
    if p4_hub_base::fault_test::panel_fails() {
        log::warn!(target: "fault", "panel-dead: the panel's init step fails on this boot");
        return ESP_FAIL;
    }
    unsafe { esp_lcd_panel_init(panel) }
}

fn i2c_bus() -> i2c_master_bus_handle_t {
    let mut cfg = i2c_master_bus_config_t {
        i2c_port: BOARD.touch.i2c_port,
        sda_io_num: BOARD.touch.sda_gpio,
        scl_io_num: BOARD.touch.scl_gpio,
        glitch_ignore_cnt: 7,
        ..Default::default()
    };
    cfg.__bindgen_anon_1.clk_source = soc_periph_i2c_clk_src_t_I2C_CLK_SRC_DEFAULT;
    cfg.flags.set_enable_internal_pullup(1);
    let mut bus: i2c_master_bus_handle_t = ptr::null_mut();
    ok("i2c bus", unsafe { i2c_new_master_bus(&cfg, &mut bus) });
    bus
}

/// Power the DSI PHY and bring up the panel. Also used to rebuild it after a teardown.
pub fn dsi_up(flush_done: FlushDone) -> Dsi {
    let phy_ldo = ldo(&BOARD.panel.phy_supply);
    let (bus, io, panel) = panel(flush_done);
    PANEL.store(panel, Ordering::Release);
    Dsi {
        phy_ldo,
        bus,
        io,
        panel,
    }
}

/// Delete the panel, the command channel and the bus, then release the PHY's LDO.
pub fn dsi_down(dsi: Dsi) {
    PANEL.store(ptr::null_mut(), Ordering::Release);
    unsafe {
        ok("panel del", esp_lcd_panel_del(dsi.panel));
        ok("dbi io del", esp_lcd_panel_io_del(dsi.io));
        ok("dsi bus del", esp_lcd_del_dsi_bus(dsi.bus));
        ok("ldo release", esp_ldo_release_channel(dsi.phy_ldo));
    }
}

fn panel(
    flush_done: FlushDone,
) -> (
    esp_lcd_dsi_bus_handle_t,
    esp_lcd_panel_io_handle_t,
    esp_lcd_panel_handle_t,
) {
    unsafe {
        let mut dsi_bus: esp_lcd_dsi_bus_handle_t = ptr::null_mut();
        let bus_cfg = esp_lcd_dsi_bus_config_t {
            bus_id: 0,
            num_data_lanes: BOARD.panel.lanes,
            // MIPI_DSI_PHY_CLK_SRC_DEFAULT in C, which ESP-IDF 5.5 maps to the legacy PLL_F20M source.
            phy_clk_src:
                soc_periph_mipi_dsi_phy_pllref_clk_src_t_MIPI_DSI_PHY_PLLREF_CLK_SRC_DEFAULT_LEGACY,
            lane_bit_rate_mbps: BOARD.panel.lane_mbps,
        };
        ok("dsi bus", esp_lcd_new_dsi_bus(&bus_cfg, &mut dsi_bus));

        let mut dbi_io: esp_lcd_panel_io_handle_t = ptr::null_mut();
        let dbi_cfg = esp_lcd_dbi_io_config_t {
            virtual_channel: 0,
            lcd_cmd_bits: 8,
            lcd_param_bits: 8,
        };
        ok(
            "dbi io",
            esp_lcd_new_panel_io_dbi(dsi_bus, &dbi_cfg, &mut dbi_io),
        );

        let mut dpi_cfg = esp_lcd_dpi_panel_config_t {
            virtual_channel: 0,
            dpi_clk_src: soc_periph_mipi_dsi_dpi_clk_src_t_MIPI_DSI_DPI_CLK_SRC_DEFAULT,
            dpi_clock_freq_mhz: BOARD.panel.pixel_clock_mhz,
            pixel_format: lcd_color_rgb_pixel_format_t_LCD_COLOR_PIXEL_FORMAT_RGB565,
            num_fbs: 1,
            video_timing: esp_lcd_video_timing_t {
                h_size: BOARD.panel.width,
                v_size: BOARD.panel.height,
                hsync_back_porch: BOARD.panel.hsync_back_porch,
                hsync_pulse_width: BOARD.panel.hsync_pulse_width,
                hsync_front_porch: BOARD.panel.hsync_front_porch,
                vsync_back_porch: BOARD.panel.vsync_back_porch,
                vsync_pulse_width: BOARD.panel.vsync_pulse_width,
                vsync_front_porch: BOARD.panel.vsync_front_porch,
            },
            ..Default::default()
        };
        dpi_cfg.flags.set_use_dma2d(1);

        let mut panel: esp_lcd_panel_handle_t = ptr::null_mut();
        ok(
            "panel driver",
            parts::new_panel(
                BOARD.panel.part,
                dbi_io,
                dsi_bus,
                &dpi_cfg,
                BOARD.panel.reset_gpio.unwrap_or(-1),
                &mut panel,
            ),
        );
        ok("panel reset", esp_lcd_panel_reset(panel));
        ok("panel init", panel_init(panel));

        let cbs = esp_lcd_dpi_panel_event_callbacks_t {
            on_color_trans_done: Some(on_color_trans_done),
            ..Default::default()
        };
        ok(
            "panel callbacks",
            esp_lcd_dpi_panel_register_event_callbacks(panel, &cbs, flush_done.0.cast()),
        );
        (dsi_bus, dbi_io, panel)
    }
}

/// Bring up the supplies, the touch controller, the backlight and the panel, in
/// the order of the board maker's C demo. The board runs without the touch
/// controller when it does not answer, or when `skip_touch` says not to look.
pub fn init(skip_touch: bool) -> Board {
    // The PHY supply is taken in `dsi_up`. The pad supply stays on for the whole
    // run, so its handle is dropped.
    ldo(&BOARD.io_supply);
    let bus = i2c_bus();
    let touch = SharedTouch(Rc::new(RefCell::new(TouchSlot {
        bus,
        touch: if skip_touch {
            None
        } else {
            Touch::probe(bus, probe_addresses(), touch_hang_now())
        },
        searches: 0,
    })));
    #[cfg(feature = "fault-test")]
    if p4_hub_base::fault_test::FAULT == p4_hub_base::fault_test::Fault::TouchStaleRead {
        stale_read_test(bus);
    }
    let backlight = Backlight::init();
    // queueQUEUE_TYPE_BINARY_SEMAPHORE is 3.
    let flush_done = FlushDone(unsafe { xQueueGenericCreate(1, 0, 3) });
    assert!(!flush_done.0.is_null(), "flush semaphore alloc failed");
    let dsi = dsi_up(flush_done);
    Board {
        dsi,
        flush_done,
        screen: Screen { flush_done },
        touch,
        backlight,
    }
}
