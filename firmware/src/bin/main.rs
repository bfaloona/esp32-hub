//! Core board firmware for the Elecrow ThinkNode M2 (ESP32-S3).
//!
//! This file holds hardware code only. Everything the hub decides is in `hub-logic`, the
//! same crate the Mac simulator runs.
//!
//! POC-1a state: this compiles for the ESP32-S3 and has not been flashed. It boots, builds
//! the hub, asks the router for each page, and prints the teaching output to the serial
//! port. Each hardware part that needs the real board is a stub marked `POC-1b`.

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use hub_logic::events::Area;
use hub_logic::{Config, Hub, Request};
use log::info;

// The app descriptor the ESP-IDF bootloader requires.
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    // The logic crate builds pages as heap strings.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let mut hub = Hub::new(Config {
        simulated: false,
        fake_traffic: false,
        teaching: cfg!(feature = "teaching"),
    });

    info!("Hub core board firmware (POC-1a: not yet connected to the radio, Wi-Fi or screen)");
    for area in Area::ALL {
        info!("  {:<7} {}", area.label(), area.explain());
    }

    // Proof that the firmware carries the same router and pages as the simulator.
    for path in ["/", "/messages", "/info", "/status", "/debug"] {
        let response = hub.handle(&Request::get(path));
        info!(
            "page {} -> {} ({} bytes)",
            path,
            response.status,
            response.body.len()
        );
    }

    let started = Instant::now();
    loop {
        hub.tick(started.elapsed().as_secs() as u32);

        if let Some(packet) = radio_receive() {
            hub.on_packet(packet);
        }
        hub.set_battery_percent(battery_percent());
        serve_web(&mut hub);
        draw_screen(&hub);

        // The same event lines the simulator prints in its terminal.
        for event in hub.take_new_events() {
            info!("[{:<6}] {}", event.area.label(), event.text);
        }
        Timer::after(Duration::from_secs(1)).await;
    }
}

/// POC-1b: receive LoRa packets from the SX1262.
/// Needs the board's SPI and control pins (NSS, DIO1, BUSY, RESET), a driver (`lora-phy`
/// 3.0.1 is the candidate), and the radio settings in `hub_logic::meshcore::US_RADIO_SETTINGS`.
/// Make it an Embassy task that waits on the DIO1 interrupt, not a poll.
fn radio_receive() -> Option<&'static [u8]> {
    None
}

/// POC-1b: read the battery level. Needs the board's battery sense pin and divider ratio.
fn battery_percent() -> Option<u8> {
    None
}

/// POC-1b: start the Wi-Fi hotspot (`esp-radio`), give phones an address, and serve
/// `hub.handle()` over TCP (`embassy-net`). Add the captive portal so a phone opens the
/// landing page on its own.
fn serve_web(_hub: &mut Hub) {}

/// POC-1b: draw `hub.screen_lines()` on the 1.3 inch OLED (SH1106 driver chip).
/// Needs the board's display pins. An empty list means the screen is off.
fn draw_screen(_hub: &Hub) {}
