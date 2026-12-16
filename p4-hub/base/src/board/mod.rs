//! The board module: the facts of one physical board.
//!
//! Pin numbers, part names, bus addresses, panel timings, supplies and the list
//! of parts live here and nowhere else. A cargo feature picks the board at build
//! time; a second board is a second file in this folder and a second feature.
//! The module holds facts only and calls nothing, so it builds for the host.

#[cfg(not(feature = "board-crowpanel-adv7-v12"))]
compile_error!("pick a board: turn on one board feature of p4-hub-base");

#[cfg(feature = "board-crowpanel-adv7-v12")]
mod crowpanel_adv7_v12;
#[cfg(feature = "board-crowpanel-adv7-v12")]
pub use crowpanel_adv7_v12::BOARD;

/// One board, described in one place.
pub struct Board {
    pub name: &'static str,
    pub chip: Chip,
    /// Sizes the build settings rely on (`sdkconfig.defaults`, `partitions.csv`).
    pub flash_mb: u32,
    pub psram_mb: u32,
    /// The label of the flash partition that holds the font file. The
    /// firmware finds the partition by this label, never by an offset.
    pub fonts_partition: &'static core::ffi::CStr,
    /// The supply of the pad bank that holds the touch bus and the link UART.
    pub io_supply: Supply,
    pub panel: Panel,
    pub backlight: Backlight,
    pub touch: Touch,
    /// The Wi-Fi and BLE chip, if the board has one.
    pub radio: Option<Radio>,
    pub link: LinkUart,
    /// The wake line from the LoRa add-on, low to wake.
    pub wake_gpio: i32,
    pub parts: &'static [Part],
}

pub struct Chip {
    pub name: &'static str,
    pub cpu_max_mhz: i32,
    /// The lowest CPU clock for frequency scaling while idle.
    pub cpu_idle_mhz: i32,
}

/// A channel of the chip's own regulator.
pub struct Supply {
    pub channel: i32,
    pub millivolts: i32,
    /// The name for log lines.
    pub label: &'static str,
}

/// The panel driver chips that the platform layer has glue for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPart {
    Ek79007,
}

/// A MIPI-DSI video panel.
pub struct Panel {
    pub part: PanelPart,
    pub width: u32,
    pub height: u32,
    pub lanes: u8,
    pub lane_mbps: u32,
    pub pixel_clock_mhz: u32,
    pub hsync_back_porch: u32,
    pub hsync_pulse_width: u32,
    pub hsync_front_porch: u32,
    pub vsync_back_porch: u32,
    pub vsync_pulse_width: u32,
    pub vsync_front_porch: u32,
    /// None: the firmware resets the panel by command, not by pin.
    pub reset_gpio: Option<i32>,
    pub phy_supply: Supply,
}

pub struct Backlight {
    pub gpio: i32,
    pub pwm_hz: u32,
    pub duty_bits: u32,
    /// PWM duty for a brightness from 0 to 100.
    pub duty: fn(percent: u32) -> u32,
}

/// The touch controller chips that the platform layer has glue for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPart {
    Gt911,
}

pub struct Touch {
    pub part: TouchPart,
    /// The name for log lines.
    pub label: &'static str,
    pub i2c_port: i32,
    pub sda_gpio: i32,
    pub scl_gpio: i32,
    pub reset_gpio: i32,
    pub int_gpio: i32,
    /// True: the interrupt line rests high and the controller pulls it low
    /// to signal.
    pub int_rests_high: bool,
    /// Bus addresses to try, in order.
    pub addresses: &'static [u32],
    pub bus_hz: u32,
    /// The controller ignores a wake signal that comes sooner than this after
    /// the sleep command.
    pub min_asleep_ms: u32,
    /// The platform logger's targets that print a line for each failed read.
    pub log_targets: &'static [&'static core::ffi::CStr],
    /// Bus addresses where the board has no part: the fault test asks these
    /// to act a board without its touch controller.
    #[cfg(feature = "fault-test")]
    pub empty_addresses: &'static [u32],
}

pub struct Radio {
    /// The name for log lines.
    pub label: &'static str,
    /// The name in lower case, for log lines.
    pub key: &'static str,
    /// High lets the chip run; low holds it off.
    pub enable_gpio: i32,
    /// The bus to the chip.
    pub sdio: Sdio,
}

/// An SDIO bus as the board wires it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sdio {
    /// The chip's SDIO host that the pins belong to.
    pub slot: u8,
    pub clock_khz: u32,
    pub clk_gpio: i32,
    pub cmd_gpio: i32,
    /// D0 to D3. The count is the bus width.
    pub data_gpios: [i32; 4],
}

/// The UART of the optional link to the LoRa add-on.
pub struct LinkUart {
    pub port: u32,
    pub tx_gpio: i32,
    pub rx_gpio: i32,
    pub baud: i32,
}

/// Whether the firmware can use a part of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// The firmware drives it.
    Driven,
    /// The board has it; the firmware has no driver yet.
    NoDriver,
    /// The board does not have it.
    Absent,
    /// Not checked on this board version.
    Unknown,
}

pub struct Part {
    pub name: &'static str,
    pub support: Support,
    pub note: &'static str,
}
