//! Board bring-up, written in Rust over the ESP-IDF C APIs: supplies, the touch
//! bus and controller, the backlight PWM and the MIPI-DSI panel. Every pin,
//! voltage and timing comes from the board module.

use core::cell::RefCell;
use core::ffi::{CStr, c_void};
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};
use std::rc::Rc;

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::hal::Outcome;
use p4_hub_base::shell::{ScreenPort, TouchPort};

use super::parts;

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
    /// True: this boot runs without touch on purpose, and does not look for it.
    skipped: bool,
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
        self.call(esp_lcd_touch_exit_sleep)
    }

    /// Read the controller's data and discard it.
    pub fn read_data(&self) -> Outcome {
        self.call(esp_lcd_touch_read_data)
    }

    /// Delete the driver, reset the controller by its reset pin and look for
    /// it again at each address. The reset can move the controller to its
    /// other address, so the old driver cannot stay.
    pub fn recover(&self) -> Outcome {
        let mut slot = self.0.borrow_mut();
        if slot.skipped {
            return TOUCH_ABSENT;
        }
        let addresses = probe_addresses();
        if slot.touch.is_none() {
            // A full search resets the controller and builds a driver for each
            // address: about 90 ms and some error lines. So first ask the bus
            // whether a part answers, and do the full search (its reset can
            // bring a stuck controller back) only now and then.
            slot.searches += 1;
            let answers = addresses.iter().any(|&addr| unsafe {
                i2c_master_probe(slot.bus, addr as u16, QUICK_PROBE_MS) == ESP_OK
            });
            if !answers && slot.searches % FULL_SEARCH_EVERY != 0 {
                return TOUCH_ABSENT;
            }
        }
        slot.touch = None;
        slot.touch = Touch::probe(slot.bus, addresses);
        match slot.touch {
            Some(_) => outcome(ESP_OK),
            None => TOUCH_ABSENT,
        }
    }
}

impl TouchPort for SharedTouch {
    fn read(&mut self) -> Option<(u16, u16)> {
        self.0.borrow_mut().touch.as_mut()?.read()
    }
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
    fn probe(bus: i2c_master_bus_handle_t, addresses: &[u32]) -> Option<Self> {
        let cfg = esp_lcd_touch_config_t {
            x_max: BOARD.panel.width as u16,
            y_max: BOARD.panel.height as u16,
            rst_gpio_num: BOARD.touch.reset_gpio,
            int_gpio_num: BOARD.touch.int_gpio,
            ..Default::default()
        };
        for &addr in addresses {
            let mut io_cfg = esp_lcd_panel_io_i2c_config_t {
                dev_addr: addr,
                control_phase_bytes: 1,
                dc_bit_offset: 0,
                lcd_cmd_bits: 16,
                scl_speed_hz: BOARD.touch.bus_hz,
                ..Default::default()
            };
            io_cfg.flags.set_disable_control_phase(1);
            let mut io: esp_lcd_panel_io_handle_t = ptr::null_mut();
            let mut handle: esp_lcd_touch_handle_t = ptr::null_mut();
            unsafe {
                let err = esp_lcd_new_panel_io_i2c_v2(bus, &io_cfg, &mut io);
                if err != ESP_OK {
                    log::error!("touch bus device at 0x{addr:02x}: {}", err_name(err));
                    continue;
                }
                if parts::new_touch(BOARD.touch.part, io, &cfg, &mut handle) == ESP_OK {
                    log::info!("{} at 0x{addr:02x}", BOARD.touch.label);
                    return Some(Touch { handle, io });
                }
                esp_lcd_panel_io_del(io);
            }
        }
        log::error!("{} not found at {addresses:02x?}", BOARD.touch.label);
        None
    }

    /// One touch point, or None when nothing touches the screen.
    fn read(&mut self) -> Option<(u16, u16)> {
        let (mut x, mut y, mut strength, mut count) = (0u16, 0u16, 0u16, 0u8);
        let pressed = unsafe {
            esp_lcd_touch_read_data(self.handle) == ESP_OK
                && esp_lcd_touch_get_coordinates(
                    self.handle,
                    &mut x,
                    &mut y,
                    &mut strength,
                    &mut count,
                    1,
                )
        };
        (pressed && count > 0).then_some((x, y))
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
        ok("panel init", esp_lcd_panel_init(panel));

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
            Touch::probe(bus, probe_addresses())
        },
        skipped: skip_touch,
        searches: 0,
    })));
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
