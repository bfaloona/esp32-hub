//! The LoRa radio's settings and wiring. The companion loop in [`crate::mesh`] drives it.

use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use meshcore::radio::RadioParams;

use hub_logic::meshcore::US_PRESET;

use crate::sx1262::TcxoVoltage;

/// The hub's US preset (`hub_logic::meshcore::US_PRESET`) as the driver takes it. The driver
/// sets the preamble from the spreading factor and always uses the private sync word, so
/// those two are checked against the preset: the sync word below, the preamble in
/// [`crate::mesh::start`].
pub fn us_params() -> RadioParams {
    RadioParams {
        freq_mhz: US_PRESET.freq_hz as f32 / 1_000_000.0,
        bw_khz: US_PRESET.bw_hz as f32 / 1000.0,
        sf: US_PRESET.spreading_factor,
        cr: US_PRESET.coding_rate,
    }
}

const _: () = assert!(
    US_PRESET.sync_word == 0x12,
    "the driver sets only the private sync word"
);

/// The radio's wiring on one board; `main.rs` fills it in per board.
pub struct Pins<'d> {
    pub spi: Spi<'d, Blocking>,
    pub nss: Output<'d>,
    pub reset: Output<'d>,
    pub busy: Input<'d>,
    pub dio1: Input<'d>,
    /// The voltage DIO3 gives the TCXO (`SX126X_DIO3_TCXO_VOLTAGE`).
    pub tcxo: TcxoVoltage,
    /// The Heltec register patch for receive (`SX126X_REGISTER_PATCH`).
    pub rx_patch: bool,
}
