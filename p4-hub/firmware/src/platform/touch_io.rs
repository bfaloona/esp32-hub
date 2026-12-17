//! The touch controller's bus IO, with a time limit on every transfer.
//!
//! ESP-IDF's I2C panel IO (`esp_lcd_new_panel_io_i2c_v2`) waits on each
//! transfer with no limit (`esp_lcd_panel_io_i2c_v2.c` passes -1). A start
//! after a deep sleep once stopped there until the task watchdog reset the
//! chip (RT-18, display fault recovery, OPEN-6). This IO gives the touch driver
//! the same calls, each bounded by `LIMIT_MS`, so a stuck read fails and the
//! board runs without touch until the touch search finds the controller.

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

use esp_idf_svc::sys::*;

/// A GT911 transfer is at most about 42 bytes, about 1 ms at 400 kHz. A failed
/// search of both addresses costs at most 4 reads at the limit plus the
/// driver's reset pulses, far under the 5 s watchdog.
pub const LIMIT_MS: i32 = 50;

/// The register address, then the data. The GT911 driver writes 1 byte.
const MAX_WRITE: usize = 32;

/// Set while the board starts after a deep sleep, in the `touch-hang` fault
/// test: every read is then held to the limit and fails.
static HANG: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct TouchIo {
    // First, so a pointer to the table is a pointer to the whole.
    base: esp_lcd_panel_io_t,
    dev: i2c_master_dev_handle_t,
    addr: u16,
}

/// A bounded IO for the controller at `addr` on `bus`.
pub fn new(
    bus: i2c_master_bus_handle_t,
    addr: u16,
    scl_hz: u32,
) -> Result<esp_lcd_panel_io_handle_t, esp_err_t> {
    let cfg = i2c_device_config_t {
        dev_addr_length: i2c_addr_bit_len_t_I2C_ADDR_BIT_LEN_7,
        device_address: addr,
        scl_speed_hz: scl_hz,
        ..Default::default()
    };
    let mut dev: i2c_master_dev_handle_t = ptr::null_mut();
    let err = unsafe { i2c_master_bus_add_device(bus, &cfg, &mut dev) };
    if err != ESP_OK {
        return Err(err);
    }
    let io = Box::new(TouchIo {
        base: esp_lcd_panel_io_t {
            rx_param: Some(rx_param),
            tx_param: Some(tx_param),
            tx_color: Some(tx_color),
            del: Some(del),
            register_event_callbacks: Some(register_event_callbacks),
        },
        dev,
        addr,
    });
    Ok(Box::into_raw(io).cast())
}

/// The `touch-hang` fault test: hold every read to the limit, or stop.
pub fn set_hang(on: bool) {
    HANG.store(on, Ordering::Relaxed);
}

fn now_ms() -> i64 {
    unsafe { esp_timer_get_time() / 1000 }
}

/// Log a transfer that ran to the time limit. A missing part fails at once
/// (no acknowledge), so the time tells the two apart.
fn checked(io: &TouchIo, what: &str, start_ms: i64, err: esp_err_t) -> esp_err_t {
    if err != ESP_OK && now_ms() - start_ms >= i64::from(LIMIT_MS) {
        log::warn!(
            "touch bus: {what} at 0x{:02x} stopped at the time limit of {LIMIT_MS} ms: {}",
            io.addr,
            super::bringup::err_name(err)
        );
    }
    err
}

unsafe extern "C" fn rx_param(
    io: *mut esp_lcd_panel_io_t,
    lcd_cmd: i32,
    param: *mut c_void,
    size: usize,
) -> esp_err_t {
    let io = unsafe { &*io.cast::<TouchIo>() };
    let start = now_ms();
    if HANG.load(Ordering::Relaxed) {
        // As a read that never returns would be, with the limit.
        unsafe { vTaskDelay((LIMIT_MS as u32 * configTICK_RATE_HZ).div_ceil(1000)) };
        return checked(io, "read (fault test)", start, ESP_ERR_TIMEOUT);
    }
    let err = unsafe {
        if lcd_cmd >= 0 {
            let reg = (lcd_cmd as u16).to_be_bytes();
            i2c_master_transmit_receive(io.dev, reg.as_ptr(), 2, param.cast(), size, LIMIT_MS)
        } else {
            i2c_master_receive(io.dev, param.cast(), size, LIMIT_MS)
        }
    };
    checked(io, "read", start, err)
}

unsafe extern "C" fn tx_param(
    io: *mut esp_lcd_panel_io_t,
    lcd_cmd: i32,
    param: *const c_void,
    size: usize,
) -> esp_err_t {
    let io = unsafe { &*io.cast::<TouchIo>() };
    let mut buf = [0u8; MAX_WRITE];
    let mut len = 0;
    if lcd_cmd >= 0 {
        buf[..2].copy_from_slice(&(lcd_cmd as u16).to_be_bytes());
        len = 2;
    }
    if len + size > MAX_WRITE {
        return ESP_ERR_INVALID_SIZE;
    }
    if size > 0 && !param.is_null() {
        let data = unsafe { core::slice::from_raw_parts(param.cast::<u8>(), size) };
        buf[len..len + size].copy_from_slice(data);
        len += size;
    }
    let start = now_ms();
    let err = unsafe { i2c_master_transmit(io.dev, buf.as_ptr(), len, LIMIT_MS) };
    checked(io, "write", start, err)
}

unsafe extern "C" fn tx_color(
    _io: *mut esp_lcd_panel_io_t,
    _lcd_cmd: i32,
    _color: *const c_void,
    _size: usize,
) -> esp_err_t {
    ESP_ERR_NOT_SUPPORTED
}

unsafe extern "C" fn register_event_callbacks(
    _io: *mut esp_lcd_panel_io_t,
    _cbs: *const esp_lcd_panel_io_callbacks_t,
    _user_ctx: *mut c_void,
) -> esp_err_t {
    ESP_OK
}

unsafe extern "C" fn del(io: *mut esp_lcd_panel_io_t) -> esp_err_t {
    let io = unsafe { Box::from_raw(io.cast::<TouchIo>()) };
    unsafe { i2c_master_bus_rm_device(io.dev) }
}
