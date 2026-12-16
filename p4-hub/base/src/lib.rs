//! The base of the P4 hub firmware: the code every app on the board needs.
//!
//! This crate holds the board module (the facts of one physical board), the
//! platform interface (the traits through which the base reaches the chip) and
//! the base logic. It calls no ESP-IDF function, so it builds for the host, and
//! it never calls into an app. The platform layer in `p4-hub/firmware`
//! implements the traits.

#![no_std]

extern crate alloc;

pub mod board;
pub mod fonts;
