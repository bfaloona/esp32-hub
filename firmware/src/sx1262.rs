//! Copied from meshcore-rs (github.com/bfaloona/meshcore-rs1, a fork of cm4ker/meshcore-rs, commit 2d79a81,
//! `firmware/fw-core/src/sx1262.rs` and the types it uses from `firmware/fw-core/src/radio.rs`),
//! Copyright (c) 2026 cm4ker, under the MIT License in `firmware/LICENSE-meshcore-rs`.
//!
//! Changes from the original:
//! - The hub listens only: transmit, channel activity detection, transmit power, the receiver
//!   reset, sleep and random bytes were removed, and the `LoraRadio` trait methods are plain
//!   methods.
//! - The TCXO voltage is a setting ([`Sx1262::with_tcxo_voltage`]). The original always sets
//!   1.8 V; the ThinkNode M2 needs 3.3 V. With a voltage set, a TCXO that does not start is
//!   an error; the original falls back to running without a TCXO.
//! - A header error raises DIO1, and `read_rx` clears only the flags it read. The original
//!   clears a header error in its listen-before-talk check, which the hub does not have.
//!   A completed frame counts as damaged only on a CRC error, not on an older header error.
//!
//! Minimal SX1262 LoRa driver: exactly what MeshCore needs, configured like upstream's
//! `CustomSX1262::std_init()` (RadioLib) for the Heltec V4.
//!
//! SPI transfers are blocking (a full 255-byte frame takes ~0.3 ms at 8 MHz); only waiting for
//! DIO1 is async.

use embassy_time::{Duration, Instant, Timer};
use embedded_hal::digital::{InputPin, OutputPin};
use embedded_hal::spi::SpiBus;
use embedded_hal_async::digital::Wait;
use meshcore::radio::RadioParams;

// commands
const CMD_SET_STANDBY: u8 = 0x80;
const CMD_SET_RX: u8 = 0x82;
const CMD_SET_REGULATOR_MODE: u8 = 0x96;
const CMD_CALIBRATE: u8 = 0x89;
const CMD_CALIBRATE_IMAGE: u8 = 0x98;
const CMD_WRITE_REGISTER: u8 = 0x0D;
const CMD_READ_REGISTER: u8 = 0x1D;
const CMD_READ_BUFFER: u8 = 0x1E;
const CMD_SET_DIO_IRQ_PARAMS: u8 = 0x08;
const CMD_GET_IRQ_STATUS: u8 = 0x12;
const CMD_CLEAR_IRQ_STATUS: u8 = 0x02;
const CMD_SET_DIO2_AS_RF_SWITCH: u8 = 0x9D;
const CMD_SET_DIO3_AS_TCXO: u8 = 0x97;
const CMD_SET_RF_FREQUENCY: u8 = 0x86;
const CMD_SET_PACKET_TYPE: u8 = 0x8A;
const CMD_SET_MODULATION_PARAMS: u8 = 0x8B;
const CMD_SET_PACKET_PARAMS: u8 = 0x8C;
const CMD_SET_BUFFER_BASE: u8 = 0x8F;
const CMD_GET_RX_BUFFER_STATUS: u8 = 0x13;
const CMD_GET_PACKET_STATUS: u8 = 0x14;
const CMD_GET_DEVICE_ERRORS: u8 = 0x17;
const CMD_CLEAR_DEVICE_ERRORS: u8 = 0x07;

// registers
const REG_SYNC_WORD: u16 = 0x0740;
const REG_IQ_POLARITY: u16 = 0x0736;
const REG_RX_GAIN: u16 = 0x08AC;
const REG_HELTEC_V4_PATCH: u16 = 0x08B5;

// IRQ bits
pub const IRQ_RX_DONE: u16 = 1 << 1;
pub const IRQ_PREAMBLE_DETECTED: u16 = 1 << 2;
pub const IRQ_SYNC_WORD_VALID: u16 = 1 << 3;
pub const IRQ_HEADER_VALID: u16 = 1 << 4;
pub const IRQ_HEADER_ERR: u16 = 1 << 5;
pub const IRQ_CRC_ERR: u16 = 1 << 6;
pub const IRQ_TIMEOUT: u16 = 1 << 9;
const IRQ_ALL: u16 = 0x43FF;

const STDBY_RC: u8 = 0x00;
const PACKET_TYPE_LORA: u8 = 0x01;
const REGULATOR_DCDC: u8 = 0x01;
/// "Private" LoRa sync word 0x12 in SX126x register form.
pub const SYNC_WORD_PRIVATE: [u8; 2] = [0x14, 0x24];
const RX_GAIN_BOOSTED: u8 = 0x96;
const RX_GAIN_POWER_SAVING: u8 = 0x94;

const INIT_ATTEMPTS: u8 = 3;
const INIT_RETRY_MS: u64 = 200;

/// The voltage DIO3 gives the TCXO (SX1261/2 datasheet, SetDIO3AsTCXOCtrl).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TcxoVoltage {
    V1_6 = 0x00,
    V1_7 = 0x01,
    V1_8 = 0x02,
    V2_2 = 0x03,
    V2_4 = 0x04,
    V2_7 = 0x05,
    V3_0 = 0x06,
    V3_3 = 0x07,
}

/// The radio's interrupt line.
// Only used generically (never as `dyn`), so the futures' `Send`-ness does not matter.
#[allow(async_fn_in_trait)]
pub trait IrqPin {
    /// Wait until the line is high.
    async fn wait_high(&mut self);

    fn is_high(&mut self) -> bool;
}

/// Any embedded-hal input that can wait for a level, as an [`IrqPin`].
pub struct WaitIrq<P>(pub P);

impl<P: InputPin + Wait> IrqPin for WaitIrq<P> {
    async fn wait_high(&mut self) {
        let _ = self.0.wait_for_high().await;
    }

    fn is_high(&mut self) -> bool {
        self.0.is_high().unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// BUSY stayed high.
    Busy,
    /// No (or the wrong) chip answered.
    NotFound,
    /// An SPI transfer (or the NSS line) failed.
    Spi,
    /// The TCXO set with [`Sx1262::with_tcxo_voltage`] did not start.
    Tcxo,
}

pub struct RxFrame {
    pub data: [u8; 256],
    pub len: usize,
    pub rssi: f32,
    pub snr: f32,
}

// Moved once per received frame; boxing would put the receive path on the heap.
#[allow(clippy::large_enum_variant)]
pub enum RxEvent {
    Frame(RxFrame),
    CrcError,
    Nothing,
}

pub struct Sx1262<SPI: SpiBus, OUT: OutputPin, IN: InputPin, IRQ: IrqPin> {
    spi: SPI,
    nss: OUT,
    reset: OUT,
    busy: IN,
    dio1: IRQ,
    params: RadioParams,
    rx_boost: bool,
    use_tcxo: bool,
    tcxo_voltage: TcxoVoltage,
    /// Set by [`Sx1262::with_tcxo_voltage`]: the board has a TCXO, so never run without it.
    tcxo_required: bool,
    /// Heltec's "improved RX" register patch (`SX126X_REGISTER_PATCH`).
    rx_patch: bool,
}

fn select_bandwidth(bw_khz: f32) -> (f32, u8) {
    // Match requests against the existing nominal values. Use the selected mode's
    // bandwidth in Hz (Semtech's sx126x_get_lora_bw_in_hz) for timing.
    const TABLE: [(f32, u32, u8); 10] = [
        (7.8, 7_812, 0x00),
        (10.4, 10_417, 0x08),
        (15.6, 15_625, 0x01),
        (20.8, 20_833, 0x09),
        (31.25, 31_250, 0x02),
        (41.7, 41_667, 0x0A),
        (62.5, 62_500, 0x03),
        (125.0, 125_000, 0x04),
        (250.0, 250_000, 0x05),
        (500.0, 500_000, 0x06),
    ];
    let mut best = TABLE[0];
    for e in TABLE {
        if meshcore::util::fabsf(e.0 - bw_khz) < meshcore::util::fabsf(best.0 - bw_khz) {
            best = e;
        }
    }
    (best.1 as f32 / 1000.0, best.2)
}

/// Image calibration band for a frequency (RadioLib `calibrateImage`).
fn image_cal(freq_mhz: f32) -> [u8; 2] {
    if freq_mhz > 900.0 {
        [0xE1, 0xE9]
    } else if freq_mhz > 850.0 {
        [0xD7, 0xDB]
    } else if freq_mhz > 770.0 {
        [0xC1, 0xC5]
    } else if freq_mhz > 460.0 {
        [0x75, 0x81]
    } else {
        [0x6B, 0x6F]
    }
}

/// The SetRfFrequency value: freq_mhz * 1_000_000 * 2^25 / 32_000_000 == freq_mhz * 2^20
/// (exact in f32, no soft-f64).
pub fn rf_frequency(freq_mhz: f32) -> u32 {
    (freq_mhz * (1u32 << 20) as f32) as u32
}

impl<SPI: SpiBus, OUT: OutputPin, IN: InputPin, IRQ: IrqPin> Sx1262<SPI, OUT, IN, IRQ> {
    pub fn new(spi: SPI, nss: OUT, reset: OUT, busy: IN, dio1: IRQ) -> Self {
        Self {
            spi,
            nss,
            reset,
            busy,
            dio1,
            params: RadioParams::default(),
            rx_boost: true,
            use_tcxo: true,
            tcxo_voltage: TcxoVoltage::V1_8,
            tcxo_required: false,
            rx_patch: true,
        }
    }

    /// Leave out Heltec's RX register patch: upstream applies it only to the boards whose
    /// variants set `SX126X_REGISTER_PATCH`.
    pub fn without_rx_patch(mut self) -> Self {
        self.rx_patch = false;
        self
    }

    /// The voltage DIO3 gives the TCXO (`SX126X_DIO3_TCXO_VOLTAGE`). The default is 1.8 V.
    /// With a voltage set, a TCXO that does not start is an error ([`Error::Tcxo`]), not a
    /// reason to run without it: the radio would have no clock.
    pub fn with_tcxo_voltage(mut self, voltage: TcxoVoltage) -> Self {
        self.tcxo_voltage = voltage;
        self.tcxo_required = true;
        self
    }

    /// Reset the modem and start RX, allowing a transient startup failure to clear.
    pub async fn init_with_retry(
        &mut self,
        params: RadioParams,
        rx_boost: bool,
    ) -> Result<(), Error> {
        let mut attempt = 1;
        loop {
            match self.init(params, rx_boost).await {
                Ok(()) => return Ok(()),
                Err(e) if attempt == INIT_ATTEMPTS => return Err(e),
                Err(e) => {
                    log::warn!("SX1262: init attempt {attempt}/{INIT_ATTEMPTS} failed: {e:?}")
                }
            }
            attempt += 1;
            Timer::after_millis(INIT_RETRY_MS).await;
        }
    }

    fn apply_rx_patch(&mut self) -> Result<(), Error> {
        if self.rx_patch {
            self.modify_register(REG_HELTEC_V4_PATCH, 0x01, 0)
        } else {
            Ok(())
        }
    }

    // ---------------------------------------------------------------- SPI

    fn wait_busy(&mut self, timeout_ms: u64) -> Result<(), Error> {
        let start = Instant::now();
        while self.busy.is_high().unwrap_or(false) {
            if start.elapsed() > Duration::from_millis(timeout_ms) {
                return Err(Error::Busy);
            }
        }
        Ok(())
    }

    /// Run one NSS-framed SPI transaction. Flush before releasing NSS even after a transfer
    /// fails: `SpiBus` operations may return while the bus is still active.
    fn spi_transaction<T>(
        &mut self,
        op: impl FnOnce(&mut SPI) -> Result<T, SPI::Error>,
    ) -> Result<T, Error> {
        let selected = self.nss.set_low().map_err(|_| Error::Spi);
        let result = match selected {
            Ok(()) => {
                let result = op(&mut self.spi).map_err(|_| Error::Spi);
                let flushed = self.spi.flush().map_err(|_| Error::Spi);
                result.and_then(|value| flushed.map(|()| value))
            }
            Err(e) => Err(e),
        };
        let released = self.nss.set_high().map_err(|_| Error::Spi);
        let value = result?;
        released?;
        Ok(value)
    }

    fn command(&mut self, op: u8, args: &[u8]) -> Result<(), Error> {
        self.wait_busy(20)?;
        self.spi_transaction(|spi| {
            spi.write(&[op])?;
            spi.write(args)
        })
    }

    /// Command with response: `op, args..., NOP(status), data...`.
    fn command_read(&mut self, op: u8, args: &[u8], out: &mut [u8]) -> Result<(), Error> {
        self.wait_busy(20)?;
        self.spi_transaction(|spi| {
            spi.write(&[op])?;
            spi.write(args)?;
            let mut status = [0u8];
            spi.transfer_in_place(&mut status)?;
            out.fill(0);
            spi.transfer_in_place(out)
        })
    }

    fn write_register(&mut self, addr: u16, data: &[u8]) -> Result<(), Error> {
        self.wait_busy(20)?;
        self.spi_transaction(|spi| {
            spi.write(&[CMD_WRITE_REGISTER, (addr >> 8) as u8, addr as u8])?;
            spi.write(data)
        })
    }

    fn read_register(&mut self, addr: u16, out: &mut [u8]) -> Result<(), Error> {
        self.command_read(CMD_READ_REGISTER, &[(addr >> 8) as u8, addr as u8], out)
    }

    fn modify_register(&mut self, addr: u16, set_bits: u8, clear_bits: u8) -> Result<(), Error> {
        let mut v = [0u8];
        self.read_register(addr, &mut v)?;
        v[0] = (v[0] & !clear_bits) | set_bits;
        self.write_register(addr, &v)
    }

    pub fn device_errors(&mut self) -> Result<u16, Error> {
        let mut e = [0u8; 2];
        self.command_read(CMD_GET_DEVICE_ERRORS, &[], &mut e)?;
        Ok(u16::from_be_bytes(e))
    }

    fn set_packet_params(&mut self, payload_len: u8) -> Result<(), Error> {
        let pre = self.params.preamble_len().to_be_bytes();
        // explicit header, CRC on, standard IQ
        self.command(
            CMD_SET_PACKET_PARAMS,
            &[pre[0], pre[1], 0x00, payload_len, 0x01, 0x00],
        )
    }

    fn set_irq(&mut self, irq_mask: u16, dio1_mask: u16) -> Result<(), Error> {
        let i = irq_mask.to_be_bytes();
        let d = dio1_mask.to_be_bytes();
        self.command(
            CMD_SET_DIO_IRQ_PARAMS,
            &[i[0], i[1], d[0], d[1], 0, 0, 0, 0],
        )
    }

    fn clear_irq(&mut self, mask: u16) -> Result<(), Error> {
        self.command(CMD_CLEAR_IRQ_STATUS, &mask.to_be_bytes())
    }

    pub fn irq_status(&mut self) -> Result<u16, Error> {
        let mut s = [0u8; 2];
        self.command_read(CMD_GET_IRQ_STATUS, &[], &mut s)?;
        Ok(u16::from_be_bytes(s))
    }

    /// Reset and configure the modem. Falls back to no-TCXO like upstream if the TCXO
    /// configuration is rejected.
    pub async fn init(&mut self, params: RadioParams, rx_boost: bool) -> Result<(), Error> {
        self.params = params;
        self.rx_boost = rx_boost;
        loop {
            let _ = self.reset.set_low();
            Timer::after_millis(2).await;
            let _ = self.reset.set_high();
            Timer::after_millis(10).await;
            self.wait_busy(100)?;
            self.command(CMD_SET_STANDBY, &[STDBY_RC])?;

            // the sync word register resets to 0x1424: proves SPI works and the chip is there
            let mut sw = [0u8; 2];
            self.read_register(REG_SYNC_WORD, &mut sw)?;
            if sw != SYNC_WORD_PRIVATE && sw != [0x34, 0x44] {
                return Err(Error::NotFound);
            }

            self.command(CMD_CLEAR_DEVICE_ERRORS, &[0, 0])?;
            if self.use_tcxo {
                // 5 ms startup (320 * 15.625 us)
                self.command(
                    CMD_SET_DIO3_AS_TCXO,
                    &[self.tcxo_voltage as u8, 0x00, 0x01, 0x40],
                )?;
            }
            self.command(CMD_CALIBRATE, &[0x7F])?;
            Timer::after_millis(5).await;
            self.wait_busy(50)?;
            let errs = self.device_errors()?;
            if errs & (1 << 5) != 0 && self.tcxo_required {
                log::warn!("SX1262: XOSC start error 0x{errs:04X} with the TCXO on");
                return Err(Error::Tcxo);
            }
            if errs & (1 << 5) != 0 && self.use_tcxo {
                // XOSC start error: board without TCXO (upstream retries with tcxo = 0.0)
                log::warn!("SX1262: XOSC start error 0x{errs:04X}, retrying without TCXO");
                self.use_tcxo = false;
                continue;
            }
            break;
        }

        self.command(CMD_SET_REGULATOR_MODE, &[REGULATOR_DCDC])?;
        self.command(CMD_SET_DIO2_AS_RF_SWITCH, &[0x01])?;
        self.command(CMD_SET_PACKET_TYPE, &[PACKET_TYPE_LORA])?;
        self.command(CMD_SET_BUFFER_BASE, &[0x00, 0x00])?;
        self.apply_params(params)?;
        self.set_rx_boosted_gain(rx_boost)?;
        // Heltec V4: improved RX (`SX126X_REGISTER_PATCH`)
        self.apply_rx_patch()?;
        self.start_rx()
    }

    /// Frequency / bandwidth / SF / CR, plus the derived preamble.
    pub fn apply_params(&mut self, mut p: RadioParams) -> Result<(), Error> {
        let (bw_khz, bw_code) = select_bandwidth(p.bw_khz);
        p.bw_khz = bw_khz;
        self.params = p;
        self.command(CMD_SET_STANDBY, &[STDBY_RC])?;
        self.command(CMD_CALIBRATE_IMAGE, &image_cal(p.freq_mhz))?;
        self.wait_busy(50)?;
        self.command(
            CMD_SET_RF_FREQUENCY,
            &rf_frequency(p.freq_mhz).to_be_bytes(),
        )?;
        let ldro = if p.ldro() { 1 } else { 0 };
        self.command(CMD_SET_MODULATION_PARAMS, &[p.sf, bw_code, p.cr - 4, ldro])?;
        self.set_packet_params(255)?;
        // standard IQ: errata 15.4 says set bit 2 of 0x0736
        self.modify_register(REG_IQ_POLARITY, 0x04, 0)?;
        self.write_register(REG_SYNC_WORD, &SYNC_WORD_PRIVATE)?;
        Ok(())
    }

    pub fn set_rx_boosted_gain(&mut self, on: bool) -> Result<(), Error> {
        self.rx_boost = on;
        self.write_register(
            REG_RX_GAIN,
            &[if on {
                RX_GAIN_BOOSTED
            } else {
                RX_GAIN_POWER_SAVING
            }],
        )
    }

    // ---------------------------------------------------------------- RX

    /// Wait for the IRQ line (a frame arrived).
    pub async fn wait_irq(&mut self) {
        self.dio1.wait_high().await
    }

    /// Continuous receive; DIO1 rises on RX-done.
    pub fn start_rx(&mut self) -> Result<(), Error> {
        self.command(CMD_SET_STANDBY, &[STDBY_RC])?;
        self.set_irq(
            IRQ_RX_DONE
                | IRQ_TIMEOUT
                | IRQ_CRC_ERR
                | IRQ_HEADER_ERR
                | IRQ_HEADER_VALID
                | IRQ_PREAMBLE_DETECTED
                | IRQ_SYNC_WORD_VALID,
            // A header error must wake the reader too: left set, it would mark the next good
            // frame as damaged.
            IRQ_RX_DONE | IRQ_TIMEOUT | IRQ_HEADER_ERR,
        )?;
        self.clear_irq(IRQ_ALL)?;
        self.set_packet_params(255)?;
        self.command(CMD_SET_RX, &[0xFF, 0xFF, 0xFF])
    }

    /// Read whatever completed (call after DIO1 went high). The radio stays in RX.
    pub fn read_rx(&mut self) -> Result<RxEvent, Error> {
        let irq = self.irq_status()?;
        // Clear only the flags read here: a packet that completes meanwhile raises its own.
        self.clear_irq(irq)?;
        if irq & IRQ_RX_DONE == 0 {
            if irq & IRQ_TIMEOUT != 0 {
                self.start_rx()?;
            }
            return Ok(RxEvent::Nothing);
        }
        // A frame that reached RX-done had a valid header: a header error beside it is left
        // from an earlier attempt.
        if irq & IRQ_CRC_ERR != 0 {
            return Ok(RxEvent::CrcError);
        }
        let mut st = [0u8; 2];
        self.command_read(CMD_GET_RX_BUFFER_STATUS, &[], &mut st)?;
        let (len, ptr) = (st[0] as usize, st[1]);
        let mut frame = RxFrame {
            data: [0; 256],
            len,
            rssi: 0.0,
            snr: 0.0,
        };
        self.command_read(CMD_READ_BUFFER, &[ptr], &mut frame.data[..len])?;
        let mut ps = [0u8; 3];
        self.command_read(CMD_GET_PACKET_STATUS, &[], &mut ps)?;
        frame.rssi = -(ps[0] as f32) / 2.0;
        frame.snr = (ps[1] as i8) as f32 / 4.0;
        Ok(RxEvent::Frame(frame))
    }

    pub fn params(&self) -> RadioParams {
        self.params
    }
}
