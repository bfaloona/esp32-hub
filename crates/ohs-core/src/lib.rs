//! The part of an offline Wi-Fi hotspot that has no hardware and no I/O. It holds the request
//! types and the parsers for an HTTP request head and a form body.

#![no_std]

extern crate alloc;

mod app;
pub mod captive;
pub mod form;
pub mod html;
pub mod http;
mod request;

pub use app::App;
pub use request::{Method, PhoneKey, Request, Response};
