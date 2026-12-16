//! The UART under the optional link to the LoRa add-on (the core board). The
//! port and its pins come from the board module.

use core::ptr;

use esp_idf_svc::sys::*;
use p4_hub_base::board::BOARD;
use p4_hub_base::link::LinkPort;

use super::bringup::err_name;

const UART: uart_port_t = BOARD.link.port;

pub struct EspLink(());

impl EspLink {
    /// Install the UART driver and arm the UART as a light sleep wake source.
    /// Err: the name of the step that failed. The board runs without the link.
    pub fn open() -> Result<Self, &'static str> {
        let cfg = uart_config_t {
            baud_rate: BOARD.link.baud,
            data_bits: uart_word_length_t_UART_DATA_8_BITS,
            parity: uart_parity_t_UART_PARITY_DISABLE,
            stop_bits: uart_stop_bits_t_UART_STOP_BITS_1,
            flow_ctrl: uart_hw_flowcontrol_t_UART_HW_FLOWCTRL_DISABLE,
            ..Default::default()
        };
        let step = |what: &'static str, err: esp_err_t| {
            if err == ESP_OK {
                Ok(())
            } else {
                log::error!("link: {what}: {}", err_name(err));
                Err(what)
            }
        };
        unsafe {
            step(
                "uart driver",
                uart_driver_install(UART, 256, 0, 0, ptr::null_mut(), 0),
            )?;
            step("uart settings", uart_param_config(UART, &cfg))?;
            step(
                "uart pins",
                uart_set_pin(UART, BOARD.link.tx_gpio, BOARD.link.rx_gpio, -1, -1),
            )?;
            // Nothing may be connected: keep RX from floating.
            step("rx pull-up", gpio_pullup_en(BOARD.link.rx_gpio))?;
            // Three rising edges on RX wake the chip from light sleep.
            step("uart wake threshold", uart_set_wakeup_threshold(UART, 3))?;
        }
        Ok(EspLink(()))
    }
}

impl LinkPort for EspLink {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let n = unsafe { uart_read_bytes(UART, buf.as_mut_ptr().cast(), buf.len() as u32, 0) };
        n.max(0) as usize
    }

    fn write(&mut self, bytes: &[u8]) {
        unsafe { uart_write_bytes(UART, bytes.as_ptr().cast(), bytes.len()) };
    }

    fn wait_sent(&mut self) {
        unsafe { uart_wait_tx_done(UART, 100) };
    }
}
