//! The Heltec V4's LoRa front-end module (amplifier and switch between the SX1262 and the
//! antenna), receive side only. Without power on GPIO7 and the chip enabled on GPIO2, the
//! radio starts and listens but hears nothing.
//!
//! Copied from meshcore-rs (github.com/bfaloona/meshcore-rs1, a fork of cm4ker/meshcore-rs, commit 2d79a81,
//! `firmware/models/heltec/v4/src/fem.rs`), Copyright (c) 2026 cm4ker, under the MIT License in
//! `firmware/LICENSE-meshcore-rs`. Changes: receive only, and no LNA setting (the KCT8103L
//! keeps meshcore-rs's default, bypassed).
//!
//! GPIO2 floats low on a V4.2 (GC1109, mode pin GPIO46) and high on a V4.3 (KCT8103L, pin GPIO5).

use embassy_time::Timer;
use esp_hal::gpio::{AnyPin, Flex, InputConfig, Level, Output, OutputConfig, Pull};
use log::info;

#[derive(Debug)]
enum FemType {
    /// Heltec V4.2.
    Gc1109,
    /// Heltec V4.3.
    Kct8103l,
}

/// Holds the front end's pins: dropping it would let the pins float.
pub struct Fem<'d> {
    _ldo: Output<'d>,
    _csd: Flex<'d>,
    _ctl: Output<'d>,
}

impl<'d> Fem<'d> {
    /// Power the front end, find its type and set it to receive.
    pub async fn receive(
        ldo: AnyPin<'d>,
        csd: AnyPin<'d>,
        gc1109_cps: AnyPin<'d>,
        kct_ctx: AnyPin<'d>,
    ) -> Self {
        let mut ldo = Output::new(ldo, Level::High, OutputConfig::default());
        ldo.set_pad_hold(false);
        Timer::after_millis(1).await;

        let mut csd = Flex::new(csd);
        csd.apply_input_config(&InputConfig::default().with_pull(Pull::None));
        csd.set_input_enable(true);
        Timer::after_millis(1).await;
        let kind = if csd.is_high() {
            FemType::Kct8103l
        } else {
            FemType::Gc1109
        };
        csd.set_level(Level::High);
        csd.apply_output_config(&OutputConfig::default());
        csd.set_output_enable(true);

        info!("[radio ] Heltec V4 front end: {kind:?}");
        // GC1109: CPS low is receive. KCT8103L: CTX high bypasses the low-noise amplifier,
        // meshcore-rs's default ("hears better bypassed").
        let ctl = match kind {
            FemType::Gc1109 => Output::new(gc1109_cps, Level::Low, OutputConfig::default()),
            FemType::Kct8103l => Output::new(kct_ctx, Level::High, OutputConfig::default()),
        };
        Self {
            _ldo: ldo,
            _csd: csd,
            _ctl: ctl,
        }
    }
}
