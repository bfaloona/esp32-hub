//! Board bring-up for the CrowPanel Advanced 7" (ESP32-P4 rev v1.x), written in
//! Rust over the ESP-IDF C APIs. Pins, voltages and panel timings follow
//! Elecrow's V1.0 Lesson09 board files (see the C demo).

use core::ffi::{CStr, c_void};
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::hal::Outcome;

/// The live panel, read by the LVGL flush callback. Null while the panel is torn down.
static PANEL: AtomicPtr<esp_lcd_panel_t> = AtomicPtr::new(ptr::null_mut());

pub fn panel_handle() -> esp_lcd_panel_handle_t {
    PANEL.load(Ordering::Acquire)
}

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
            duty_resolution: ledc_timer_bit_t_LEDC_TIMER_11_BIT,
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

pub struct Touch {
    handle: esp_lcd_touch_handle_t,
    last: (u16, u16),
}

impl Touch {
    fn init(bus: i2c_master_bus_handle_t) -> Self {
        let cfg = esp_lcd_touch_config_t {
            x_max: BOARD.panel.width as u16,
            y_max: BOARD.panel.height as u16,
            rst_gpio_num: BOARD.touch.reset_gpio,
            int_gpio_num: BOARD.touch.int_gpio,
            ..Default::default()
        };
        for &addr in BOARD.touch.addresses {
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
                ok(
                    "touch io",
                    esp_lcd_new_panel_io_i2c_v2(bus, &io_cfg, &mut io),
                );
                if esp_lcd_touch_new_i2c_gt911(io, &cfg, &mut handle) == ESP_OK {
                    log::info!("GT911 at 0x{addr:02x}");
                    return Touch {
                        handle,
                        last: (0, 0),
                    };
                }
                esp_lcd_panel_io_del(io);
            }
        }
        panic!("GT911 not found at 0x5d or 0x14");
    }

    /// One touch point, or None when nothing touches the screen.
    pub fn read(&mut self) -> Option<(u16, u16)> {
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
        if pressed && count > 0 {
            self.last = (x, y);
            Some((x, y))
        } else {
            None
        }
    }

    pub fn raw(&self) -> esp_lcd_touch_handle_t {
        self.handle
    }

    pub fn last_point(&self) -> embedded_graphics::prelude::Point {
        embedded_graphics::prelude::Point::new(self.last.0 as i32, self.last.1 as i32)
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
    pub touch: Touch,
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

        let mut vendor = ek79007_vendor_config_t::default();
        vendor.mipi_config.dsi_bus = dsi_bus;
        vendor.mipi_config.dpi_config = &dpi_cfg;
        let panel_cfg = esp_lcd_panel_dev_config_t {
            reset_gpio_num: BOARD.panel.reset_gpio.unwrap_or(-1),
            bits_per_pixel: 16,
            vendor_config: (&mut vendor as *mut ek79007_vendor_config_t).cast(),
            ..Default::default()
        };
        let mut panel: esp_lcd_panel_handle_t = ptr::null_mut();
        ok(
            "ek79007",
            esp_lcd_new_panel_ek79007(dbi_io, &panel_cfg, &mut panel),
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

/// Bring up power, touch, panel and backlight, in the C demo's order.
pub fn init() -> Board {
    // LDO3 powers the DSI PHY (taken in `dsi_up`). LDO4 feeds the VDDPST_5 pad
    // supply (V1.2 schematic); its value follows Elecrow's Lesson09, and it stays
    // on for the whole run, so its handle is dropped.
    ldo(&BOARD.io_supply);
    let bus = i2c_bus();
    let touch = Touch::init(bus);
    let backlight = Backlight::init();
    // queueQUEUE_TYPE_BINARY_SEMAPHORE is 3.
    let flush_done = FlushDone(unsafe { xQueueGenericCreate(1, 0, 3) });
    let dsi = dsi_up(flush_done);
    Board {
        dsi,
        flush_done,
        touch,
        backlight,
    }
}

/// A draw buffer that the DMA2D engine can read, in internal RAM or PSRAM.
pub fn alloc_draw_buffer(len: usize, internal: bool) -> &'static mut [u8] {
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
