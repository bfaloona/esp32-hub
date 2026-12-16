//! Glue for the driver chips that come as ESP-IDF components: the one file
//! outside the board module that names a part. The board module says which
//! part the board has; a new part is a new arm here and a new component in
//! `Cargo.toml`.

use esp_idf_svc::sys::*;
use p4_hub_base::board::{PanelPart, TouchPart};

/// Create the driver of a MIPI-DSI video panel.
pub unsafe fn new_panel(
    part: PanelPart,
    dbi_io: esp_lcd_panel_io_handle_t,
    dsi_bus: esp_lcd_dsi_bus_handle_t,
    dpi_cfg: &esp_lcd_dpi_panel_config_t,
    reset_gpio: i32,
    panel: &mut esp_lcd_panel_handle_t,
) -> esp_err_t {
    match part {
        PanelPart::Ek79007 => {
            let mut vendor = ek79007_vendor_config_t::default();
            vendor.mipi_config.dsi_bus = dsi_bus;
            vendor.mipi_config.dpi_config = dpi_cfg;
            let panel_cfg = esp_lcd_panel_dev_config_t {
                reset_gpio_num: reset_gpio,
                bits_per_pixel: 16,
                vendor_config: (&mut vendor as *mut ek79007_vendor_config_t).cast(),
                ..Default::default()
            };
            unsafe { esp_lcd_new_panel_ek79007(dbi_io, &panel_cfg, panel) }
        }
    }
}

/// Create the driver of an I2C touch controller.
pub unsafe fn new_touch(
    part: TouchPart,
    io: esp_lcd_panel_io_handle_t,
    cfg: &esp_lcd_touch_config_t,
    touch: &mut esp_lcd_touch_handle_t,
) -> esp_err_t {
    match part {
        TouchPart::Gt911 => unsafe { esp_lcd_touch_new_i2c_gt911(io, cfg, touch) },
    }
}
