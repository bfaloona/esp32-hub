//! The base of the P4 hub firmware: the code every app on the board needs.
//!
//! This crate holds the board module (the facts of one physical board), the
//! platform interface (the traits through which the base reaches the chip) and
//! the base logic. It calls no ESP-IDF function, so it builds for the host, and
//! it never calls into an app. The platform layer in `p4-hub/firmware`
//! implements the traits.

#![no_std]

extern crate alloc;

pub mod app;
pub mod board;
pub mod boot;
#[cfg(feature = "frame-test")]
pub mod drag_test;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
#[cfg(feature = "fault-test")]
pub mod fault_test;
pub mod fonts;
pub mod hal;
pub mod idle;
#[cfg(feature = "link")]
pub mod link;
pub mod power;
#[cfg(feature = "power-test")]
pub mod power_test;
#[cfg(feature = "radio-test")]
pub mod radio_test;
pub mod settings;
#[cfg(feature = "settings-test")]
pub mod settings_test;
#[cfg(feature = "lvgl")]
pub mod shell;
pub mod storage;

/// Parses a build-time number, for example `option_env!("P4_DRAW_LINES")`.
#[allow(dead_code)]
pub(crate) const fn parse_usize(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut n = 0;
    while i < b.len() {
        n = n * 10 + (b[i] - b'0') as usize;
        i += 1;
    }
    n
}
