//! The battery reading. `LAST_MV` holds the latest cell voltage for the companion, which gives
//! it to MeshCore apps; 0 means no battery or no reading yet.
//!
//! Only the Heltec V4 reads its battery. The M2's battery pin is on ADC2, which Wi-Fi also uses,
//! and the owner's M2 has no cell, so the M2 build reports none.
//!
//! The Heltec V4 reader is copied from meshcore-rs (github.com/bfaloona/meshcore-rs, a fork of
//! cm4ker/meshcore-rs, commit 2d79a81, `firmware/models/heltec/shared/src/battery.rs`),
//! Copyright (c) 2026 cm4ker, under the MIT License in `firmware/LICENSE-meshcore-rs`.
//! Changes: it keeps the 8 samples for `hub_logic::battery::level`, and logs each change.

use core::sync::atomic::AtomicU16;

pub static LAST_MV: AtomicU16 = AtomicU16::new(0);

#[cfg(feature = "board-heltec-v4")]
pub use heltec::Battery;

#[cfg(feature = "board-heltec-v4")]
mod heltec {
    use core::sync::atomic::Ordering;

    use embassy_time::Timer;
    use esp_hal::Blocking;
    use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation};
    use esp_hal::gpio::{Level, Output, OutputConfig};
    use esp_hal::peripherals::{ADC1, GPIO1, GPIO37};
    use log::info;

    use super::LAST_MV;

    /// The 390k/100k divider in front of GPIO1, as a ratio of 10.
    const DIVIDER_X10: u32 = 49;
    const SAMPLES: usize = 8;

    /// The battery voltage through the divider on GPIO1, which GPIO37 switches on.
    pub struct Battery {
        adc: Adc<'static, ADC1<'static>, Blocking>,
        pin: AdcPin<GPIO1<'static>, ADC1<'static>, AdcCalCurve<ADC1<'static>>>,
        divider: Output<'static>,
        /// The level last logged; `None` before the first reading.
        logged: Option<Option<u8>>,
    }

    impl Battery {
        pub fn new(adc: ADC1<'static>, pin: GPIO1<'static>, divider: GPIO37<'static>) -> Self {
            let mut config = AdcConfig::new();
            let pin = config.enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(pin, Attenuation::_11dB);
            Self {
                adc: Adc::new(adc, config),
                pin,
                divider: Output::new(divider, Level::Low, OutputConfig::default()),
                logged: None,
            }
        }

        /// Read the cell, keep its millivolts in `LAST_MV`, and log the level when it changed.
        pub async fn read_level(&mut self) -> Option<u8> {
            self.divider.set_high();
            Timer::after_millis(10).await;
            let mut samples = [0u16; SAMPLES];
            for sample in &mut samples {
                let pin_mv = u32::from(self.adc.read_blocking(&mut self.pin));
                *sample = (pin_mv * DIVIDER_X10 / 10) as u16;
            }
            self.divider.set_low();

            let level = hub_logic::battery::level(&samples);
            let min = samples.iter().min().copied().unwrap_or(0);
            let max = samples.iter().max().copied().unwrap_or(0);
            let mean =
                (samples.iter().map(|&mv| u32::from(mv)).sum::<u32>() / SAMPLES as u32) as u16;
            LAST_MV.store(if level.is_some() { mean } else { 0 }, Ordering::Relaxed);
            if self.logged != Some(level) {
                self.logged = Some(level);
                match level {
                    Some(percent) => {
                        info!("[power ] battery {mean} mV (min {min}, max {max}), {percent}%")
                    }
                    None => info!("[power ] no battery: {mean} mV (min {min}, max {max})"),
                }
            }
            level
        }
    }
}
