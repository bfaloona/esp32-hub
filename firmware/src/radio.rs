//! The LoRa radio: the SX1262 listens on the US MeshCore preset and hands each packet to the
//! hub. The driver can transmit; this task never asks it to.

use embassy_time::{Duration, Timer};
use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use log::{error, info, warn};
use meshcore::radio::RadioParams;

use hub_logic::meshcore::US_PRESET;

use crate::SharedHub;
use meshcore_fw_core::radio::{LoraRadio, RxEvent, WaitIrq};

use crate::sx1262::{Sx1262, TcxoVoltage};

/// The hub's US preset (`hub_logic::meshcore::US_PRESET`) as the driver takes it. The driver
/// sets the preamble from the spreading factor and always uses the private sync word, so
/// those two are checked against the preset below.
fn us_params() -> RadioParams {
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

#[embassy_executor::task]
pub async fn listen(pins: Pins<'static>, hub: &'static SharedHub) {
    let params = us_params();
    if params.preamble_len() != US_PRESET.preamble_symbols {
        error!(
            "[radio ] the driver's preamble ({} symbols) is not the preset's ({})",
            params.preamble_len(),
            US_PRESET.preamble_symbols
        );
        return;
    }
    let mut sx = Sx1262::new(
        pins.spi,
        pins.nss,
        pins.reset,
        pins.busy,
        WaitIrq(pins.dio1),
    )
    .with_tcxo_voltage(pins.tcxo);
    if !pins.rx_patch {
        sx = sx.without_rx_patch();
    }
    // MeshCore turns boosted receive gain on for the SX1262.
    // The transmit power is set but unused: this task only listens.
    if let Err(e) = sx.init_with_retry(params, 0, true).await {
        error!("[radio ] the SX1262 did not start: {e:?}");
        return;
    }
    info!(
        "[radio ] listening on {} kHz, SF {}, {} Hz",
        US_PRESET.freq_hz / 1000,
        US_PRESET.spreading_factor,
        US_PRESET.bw_hz
    );

    loop {
        // DIO1 stays high until the flags are cleared, so a packet that arrived while the last
        // one was handled is not missed.
        sx.wait_irq().await;
        match sx.read_rx() {
            Ok(RxEvent::Frame(frame)) => {
                let len = frame.len.min(frame.data.len());
                info!(
                    "[radio ] received {len} bytes, RSSI {} dBm, SNR {} dB",
                    frame.rssi, frame.snr
                );
                let (hops, heard) = hub_meshcore_rs::heard(&frame.data[..len]);
                if let Some(hub) = hub.lock().await.as_mut() {
                    hub.on_heard(len, hops, heard);
                }
            }
            Ok(RxEvent::CrcError) => info!("[radio ] a damaged packet (CRC error) was dropped"),
            Ok(RxEvent::Nothing) => {}
            Err(e) => {
                warn!("[radio ] packet read failed: {e:?}");
                Timer::after(Duration::from_millis(100)).await;
            }
        }
    }
}
