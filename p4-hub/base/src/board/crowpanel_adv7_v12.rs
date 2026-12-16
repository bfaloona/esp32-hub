//! Elecrow CrowPanel Advanced 7", board V1.2 (ESP32-P4 at chip revision v1.3).
//!
//! Pins, voltages and panel timings follow Elecrow's V1.0 Lesson09 board files
//! and the V1.2 schematic (research RT-17, display board power).

use super::*;

pub const BOARD: Board = Board {
    name: "Elecrow CrowPanel Advanced 7\" V1.2",
    chip: Chip {
        name: "ESP32-P4 v1.3",
        cpu_max_mhz: 360,
        cpu_idle_mhz: 40,
    },
    flash_mb: 16,
    psram_mb: 32,
    fonts_partition: c"fonts",
    // LDO4 feeds the VDDPST_5 pad supply. It stays on for the whole run.
    io_supply: Supply {
        channel: 4,
        millivolts: 3300,
        label: "LDO4",
    },
    panel: Panel {
        part: PanelPart::Ek79007,
        width: 1024,
        height: 600,
        lanes: 2,
        lane_mbps: 900,
        pixel_clock_mhz: 51,
        hsync_back_porch: 160,
        hsync_pulse_width: 70,
        hsync_front_porch: 160,
        vsync_back_porch: 23,
        vsync_pulse_width: 10,
        vsync_front_porch: 12,
        // The board wires the panel reset to GPIO41; the firmware does not use it yet.
        reset_gpio: None,
        phy_supply: Supply {
            channel: 3,
            millivolts: 2500,
            label: "LDO3",
        },
    },
    backlight: Backlight {
        gpio: 31,
        pwm_hz: 30_000,
        duty_bits: 11,
        duty: backlight_duty,
    },
    touch: Touch {
        part: TouchPart::Gt911,
        label: "GT911",
        i2c_port: 0,
        sda_gpio: 45,
        scl_gpio: 46,
        reset_gpio: 40,
        int_gpio: 42,
        int_rests_high: true,
        addresses: &[0x5D, 0x14],
        bus_hz: 400_000,
        // Measured: a wake 1 to 15 ms after the sleep command fails every
        // time, and 20 ms and more works.
        min_asleep_ms: 50,
        log_targets: &[c"GT911", c"lcd_panel.io.i2c", c"i2c.master"],
        #[cfg(feature = "fault-test")]
        empty_addresses: &[0x2A, 0x2B],
    },
    // An ESP32-C6 on SDIO. Its 3.3 V supply has no switch, so the enable pin is
    // the only control.
    radio: Some(Radio {
        label: "C6",
        key: "c6",
        enable_gpio: 32,
        // Board V1.1 and later (V1.0 has other pins and one data line).
        sdio: Sdio {
            slot: 1,
            clock_khz: 40_000,
            clk_gpio: 18,
            cmd_gpio: 19,
            data_gpios: [17, 16, 15, 14],
        },
    }),
    // UART1 on header J2, 3.3 V levels.
    link: LinkUart {
        port: 1,
        tx_gpio: 47,
        rx_gpio: 48,
        baud: 115_200,
    },
    // GPIO9, an LP GPIO on header J11 (pin 5). LP GPIOs (0 to 15) are the only
    // deep-sleep wake pins.
    wake_gpio: 9,
    parts: &[
        Part {
            name: "touchscreen",
            support: Support::Driven,
            note: "1024x600 MIPI-DSI panel, capacitive touch",
        },
        Part {
            name: "backlight",
            support: Support::Driven,
            note: "PWM; duty 0 also turns the LED driver off",
        },
        Part {
            name: "Wi-Fi and BLE",
            support: Support::NoDriver,
            note: "ESP32-C6; not tested, its firmware is unknown",
        },
        Part {
            name: "SD card",
            support: Support::NoDriver,
            note: "socket J5 on GPIO39, 43 and 44",
        },
        Part {
            name: "speaker amplifier",
            support: Support::NoDriver,
            note: "enable on GPIO30",
        },
        Part {
            name: "microphone",
            support: Support::Unknown,
            note: "not checked on V1.2",
        },
        Part {
            name: "battery",
            support: Support::NoDriver,
            note: "charger and a battery monitor chip on the touch bus",
        },
        Part {
            name: "LoRa add-on",
            support: Support::NoDriver,
            note: "wireless module socket J9 and J11; the link UART is on J2",
        },
        Part {
            name: "clock chip",
            support: Support::Unknown,
            note: "not checked on V1.2; a 32.768 kHz crystal is fitted on GPIO0 and GPIO1",
        },
    ],
};

/// Same duty curve as Elecrow's `set_lcd_blight` (11-bit, 0 is off).
fn backlight_duty(percent: u32) -> u32 {
    if percent == 0 { 0 } else { percent * 18 + 200 }
}
