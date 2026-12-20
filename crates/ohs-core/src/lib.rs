//! The part of an offline Wi-Fi hotspot that has no hardware and no sockets of its own. It holds the request
//! types, the parsers for an HTTP request head and a form body, the hotspot password and the
//! flash record that keeps it. It also reads a request and writes a response over any
//! `embedded-io-async` connection.

#![no_std]

extern crate alloc;

mod app;
pub mod captive;
pub mod dns;
pub mod exchange;
pub mod flash;
pub mod form;
pub mod html;
pub mod http;
pub mod leases;
pub mod password;
mod request;

pub use app::App;
pub use password::Security;
pub use request::{Method, PhoneKey, Request, Response};
