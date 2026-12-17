//! The LoRa radio: the SX1262 listens on the US MeshCore preset and hands each packet to the
//! hub. Receive only: the driver in [`crate::sx126x`] has no transmit function.

use embassy_time::{Duration, Timer};
use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use log::{error, info, warn};

use hub_logic::meshcore::US_PRESET;

use crate::SharedHub;
use crate::sx126x::{LoRaConfig, Sx126x, irq};

/// The hub's US preset (`hub_logic::meshcore::US_PRESET`) as the driver takes it.
const US: LoRaConfig = LoRaConfig {
    freq_hz: US_PRESET.freq_hz,
    sf: US_PRESET.spreading_factor,
    bw_hz: US_PRESET.bw_hz,
    // The driver counts 4/5 as 1.
    cr: US_PRESET.coding_rate - 4,
    preamble: US_PRESET.preamble_symbols,
    sync_word: US_PRESET.sync_word,
    // MeshCore turns boosted receive gain on for the SX1262.
    rx_boosted: true,
};

/// The M2's TCXO runs from 3.3 V on DIO3 (`SX126X_DIO3_TCXO_VOLTAGE`, MeshCore's M2 target).
const TCXO_MILLIVOLTS: u16 = 3300;

/// The radio's pins on the ThinkNode M2 (research/lora-hub/POC-1b-m2-pins-and-radio-preset.md).
pub struct Pins<'d> {
    pub spi: Spi<'d, Blocking>,
    pub nss: Output<'d>,
    pub reset: Output<'d>,
    pub busy: Input<'d>,
    pub dio1: Input<'d>,
}

#[embassy_executor::task]
pub async fn listen(pins: Pins<'static>, hub: &'static SharedHub) {
    let mut sx = Sx126x::new(pins.spi, pins.nss, pins.reset, pins.busy, pins.dio1);
    let start = sx
        .init(TCXO_MILLIVOLTS, true)
        .and_then(|()| sx.configure(&US))
        .and_then(|()| sx.start_rx(US.preamble));
    if let Err(e) = start {
        error!("[radio ] the SX1262 did not start: {e:?}");
        return;
    }
    info!(
        "[radio ] listening on {} kHz, SF {}, {} Hz",
        US.freq_hz / 1000,
        US.sf,
        US.bw_hz
    );

    let mut buf = [0u8; 255];
    loop {
        // Wait on the level, not an edge: DIO1 stays high until its flags are cleared, so a
        // packet that arrived while the last one was handled is not missed.
        sx.irq_pin().wait_for_high().await;
        let flags = match sx.irq_status() {
            Ok(flags) => flags,
            Err(e) => {
                warn!("[radio ] IRQ read failed: {e:?}");
                Timer::after(Duration::from_millis(100)).await;
                continue;
            }
        };
        // Clear only the flags read here: a packet that completes meanwhile raises its own.
        if let Err(e) = sx.clear_irq_mask(flags) {
            warn!("[radio ] IRQ clear failed: {e:?}");
        }
        if flags & irq::RX_DONE != 0 && flags & irq::CRC_ERR == 0 {
            match sx.read_packet(&mut buf, false) {
                Ok(packet) => {
                    let len = packet.len.min(buf.len());
                    info!(
                        "[radio ] received {len} bytes, RSSI {} dBm, SNR {} dB",
                        packet.rssi_dbm,
                        packet.snr_qdb / 4
                    );
                    let (hops, heard) = hub_mcair::heard(&buf[..len]);
                    if let Some(hub) = hub.lock().await.as_mut() {
                        hub.on_heard(len, hops, heard);
                    }
                }
                Err(e) => warn!("[radio ] packet read failed: {e:?}"),
            }
        } else if flags & irq::CRC_ERR != 0 {
            info!("[radio ] a damaged packet (CRC error) was dropped");
        }
    }
}
