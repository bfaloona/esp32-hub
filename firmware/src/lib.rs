//! Hardware parts of the core board firmware that the binary in `src/bin/main.rs` starts.

#![no_std]

extern crate alloc;

use core::cell::RefCell;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use hub_logic::Hub;

pub mod radio;
pub mod sx126x;
pub mod web;

/// The hub, shared by the main loop, the radio task and the web tasks. Each holds the lock
/// only for one call into the hub, never across an await.
pub type SharedHub = Mutex<CriticalSectionRawMutex, RefCell<Option<Hub>>>;
