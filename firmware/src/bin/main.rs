//! Core board firmware for the Elecrow ThinkNode M2 (ESP32-S3). The `board-heltec-v4` feature
//! builds it for a Heltec V4 instead.
//!
//! This file holds hardware code only. Everything the hub decides is in `hub-logic`, the
//! same crate the Mac simulator runs.
//!
//! State: the meshcore-rs companion runs the radio, the board opens its own hotspot and
//! serves the hub's pages.
//! The screen and the battery are still stubs.

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use core::sync::atomic::Ordering;

use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
#[cfg(feature = "board-heltec-v4")]
use esp_hal::gpio::Pull;
use esp_hal::gpio::{AnyPin, Input, InputConfig, Level, Output, OutputConfig};
use esp_hal::peripherals::SPI2;
use esp_hal::rng::{Rng, TrngSource};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use hub_firmware::board::HubBoard;
use hub_firmware::sx1262::TcxoVoltage;
use hub_firmware::{SharedHub, bridge, dns, mesh, radio, web};
use hub_logic::events::Area;
use hub_logic::{Config, Hub};
use log::info;

// The app descriptor the ESP-IDF bootloader requires.
esp_bootloader_esp_idf::esp_app_desc!();

static HUB: SharedHub = SharedHub::new(None);

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let mut peripherals = esp_hal::init(config);

    // Wi-Fi needs about 64 KiB of heap; the pages are heap strings of up to 24 KiB each.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 72 * 1024);
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let hub = Hub::new(Config {
        simulated: false,
        fake_traffic: false,
        teaching: cfg!(feature = "teaching"),
    });
    *HUB.lock().await = Some(hub);

    info!("Hub core board firmware: companion (mesh), hotspot and pages; no screen or battery yet");
    for area in Area::ALL {
        info!("  {:<7} {}", area.label(), area.explain());
    }

    // The RNG gives true random numbers only while an entropy source runs. Wi-Fi is not up
    // yet, so the ADC source runs while the seed is read, then gives ADC1 back.
    let (seed, trng) = {
        let _entropy = TrngSource::new(peripherals.RNG.reborrow(), peripherals.ADC1.reborrow());
        let rng = Rng::new();
        let mut trng = [0u8; 32];
        rng.read(&mut trng);
        (
            u64::from(rng.random()) << 32 | u64::from(rng.random()),
            trng,
        )
    };
    web::start(&spawner, peripherals.WIFI, seed, &HUB);

    let out = OutputConfig::default();
    // The ThinkNode M2 (research/lora-hub/POC-1b-m2-pins-and-radio-preset.md). `_hold` keeps
    // GPIO48 low: MeshCore's M2 target makes it an output and never writes it, and the
    // board's use of the pin is not known (POC-1b, PROB-2).
    #[cfg(not(feature = "board-heltec-v4"))]
    let (pins, board, _hold) = (
        radio::Pins {
            spi: radio_spi(
                peripherals.SPI2,
                peripherals.GPIO12.into(),
                peripherals.GPIO11.into(),
                peripherals.GPIO13.into(),
            ),
            nss: Output::new(peripherals.GPIO10, Level::High, out),
            reset: Output::new(peripherals.GPIO21, Level::High, out),
            busy: Input::new(peripherals.GPIO14, InputConfig::default()),
            dio1: Input::new(peripherals.GPIO3, InputConfig::default()),
            // MeshCore's M2 target: 3.3 V on DIO3, no register patch.
            tcxo: TcxoVoltage::V3_3,
            rx_patch: false,
        },
        HubBoard,
        Output::new(peripherals.GPIO48, Level::Low, out),
    );
    // The Heltec V4 (meshcore-rs `models/heltec/shared/src/companion.rs`). The board holds the
    // front end, which must be powered before the radio listens.
    #[cfg(feature = "board-heltec-v4")]
    let (pins, board) = (
        radio::Pins {
            spi: radio_spi(
                peripherals.SPI2,
                peripherals.GPIO9.into(),
                peripherals.GPIO10.into(),
                peripherals.GPIO11.into(),
            ),
            nss: Output::new(peripherals.GPIO8, Level::High, out),
            reset: Output::new(peripherals.GPIO12, Level::High, out),
            busy: Input::new(peripherals.GPIO13, InputConfig::default()),
            dio1: Input::new(
                peripherals.GPIO14,
                InputConfig::default().with_pull(Pull::Down),
            ),
            tcxo: TcxoVoltage::V1_8,
            rx_patch: true,
        },
        HubBoard {
            fem: hub_firmware::fem::Fem::receive(
                peripherals.GPIO7.into(),
                peripherals.GPIO2.into(),
                peripherals.GPIO46.into(),
                peripherals.GPIO5.into(),
            )
            .await,
        },
    );
    let (kept, saved) = mesh::start(&spawner, pins, board, peripherals.FLASH, trng);
    // Before the bridge starts, so no message from the mesh comes ahead of the restored ones.
    if let Some(hub) = HUB.lock().await.as_mut() {
        hub.restore_messages(saved);
    }
    spawner.spawn(bridge::run(&HUB, kept).expect("task slot"));
    log_heap();

    let started = Instant::now();
    let mut next_heap_log = 60;
    loop {
        let uptime_s = started.elapsed().as_secs() as u32;
        let battery = battery_percent();
        let events = HUB.lock().await.as_mut().map(|hub| {
            hub.tick(uptime_s);
            hub.set_battery_percent(battery);
            draw_screen(hub);
            hub.take_new_events()
        });

        // The same event lines the simulator prints in its terminal.
        for event in events.into_iter().flatten() {
            info!("[{:<6}] {}", event.area.label(), event.text);
        }
        if uptime_s >= next_heap_log {
            log_heap();
            next_heap_log = uptime_s + 60;
        }
        Timer::after(Duration::from_secs(1)).await;
    }
}

/// The radio's SPI bus: 8 MHz, mode 0, on the board's clock and data pins.
fn radio_spi(
    spi: SPI2<'static>,
    sck: AnyPin<'static>,
    mosi: AnyPin<'static>,
    miso: AnyPin<'static>,
) -> Spi<'static, esp_hal::Blocking> {
    Spi::new(
        spi,
        SpiConfig::default()
            .with_frequency(Rate::from_mhz(8))
            .with_mode(Mode::_0),
    )
    .expect("SPI starts")
    .with_sck(sck)
    .with_mosi(mosi)
    .with_miso(miso)
}

fn log_heap() {
    info!(
        "[power ] heap free {} bytes, used {} bytes; DNS answers {}",
        esp_alloc::HEAP.free(),
        esp_alloc::HEAP.used(),
        dns::ANSWERS.load(Ordering::Relaxed)
    );
}

/// Read the battery level. Stub: needs the board's battery sense pin and divider ratio.
fn battery_percent() -> Option<u8> {
    None
}

/// Draw `hub.screen_lines()` on the 1.3 inch OLED (SH1106 driver chip). Stub.
/// An empty list means the screen is off.
fn draw_screen(_hub: &Hub) {}
