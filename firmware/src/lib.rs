//! Hardware parts of the core board firmware that the binary in `src/bin/main.rs` starts.

#![no_std]

extern crate alloc;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use hub_logic::Hub;

pub mod battery;
pub mod board;
pub mod bridge;
pub mod dns;
#[cfg(feature = "board-heltec-v4")]
pub mod fem;
pub mod kept;
pub mod mesh;
pub mod radio;
pub mod screen;
pub mod settings;
#[rustfmt::skip]
pub mod sx1262;
pub mod storage;
pub mod web;

/// The hub, shared by the main loop and the web tasks. Each holds the lock
/// only for one call into the hub. The lock is async: interrupts stay on while a page renders.
pub type SharedHub = Mutex<CriticalSectionRawMutex, Option<Hub>>;
