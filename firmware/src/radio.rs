//! The LoRa radio: the SX1262 listens on the US MeshCore preset and hands each packet to the
//! hub. Receive only: the driver in [`crate::sx126x`] has no transmit function.

use embassy_time::{Duration, Timer};
use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use log::{error, info, warn};

use crate::SharedHub;
use crate::sx126x::{LoRaConfig, Sx126x, irq};

/// The US preset of the MeshCore app: 910.525 MHz, 62.5 kHz, SF 7, CR 4/5
/// (`hub_logic::meshcore::US_RADIO_SETTINGS`, with its source).
const US_PRESET: LoRaConfig = LoRaConfig {
    freq_hz: 910_525_000,
    sf: 7,
    bw_hz: 62_500,
    // 1 is 4/5.
    cr: 1,
    // MeshCore's preamble: 32 symbols up to SF 8 (oxymesh `lora_of`, `run/radio.rs`).
    preamble: 32,
    // The private LoRa sync word that MeshCore uses.
    sync_word: 0x12,
    // MeshCore turns boosted receive gain on for the SX1262.
    rx_boosted: true,
};

/// The M2's TCXO runs from 3.3 V on DIO3 (`SX126X_DIO3_TCXO_VOLTAGE`, MeshCore's M2 target).
const TCXO_MILLIVOLTS: u16 = 3300;

/// The radio's pins on the ThinkNode M2 (research/POC-1b-m2-pins-and-radio-preset.md).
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
        .and_then(|()| sx.configure(&US_PRESET))
        .and_then(|()| sx.start_rx(US_PRESET.preamble));
    if let Err(e) = start {
        error!("[radio ] the SX1262 did not start: {e:?}");
        return;
    }
    info!(
        "[radio ] listening on {} kHz, SF {}, {} Hz",
        US_PRESET.freq_hz / 1000,
        US_PRESET.sf,
        US_PRESET.bw_hz
    );

    let mut buf = [0u8; 255];
    loop {
        // DIO1 can already be high when a packet arrived while the last one was handled.
        if !sx.dio1() {
            sx.wait_dio1().await;
        }
        let flags = match sx.irq_status() {
            Ok(flags) => flags,
            Err(e) => {
                warn!("[radio ] IRQ read failed: {e:?}");
                Timer::after(Duration::from_millis(100)).await;
                continue;
            }
        };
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
                    hub.lock(|cell| {
                        if let Some(hub) = cell.borrow_mut().as_mut() {
                            hub.on_heard(len, hops, heard);
                        }
                    });
                }
                Err(e) => warn!("[radio ] packet read failed: {e:?}"),
            }
        } else if flags & irq::CRC_ERR != 0 {
            info!("[radio ] a damaged packet (CRC error) was dropped");
        }
        if let Err(e) = sx.clear_irq() {
            warn!("[radio ] IRQ clear failed: {e:?}");
        }
    }
}
