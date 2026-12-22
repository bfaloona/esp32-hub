//! A board firmware with only an ohs hotspot: the `ohs-hello` app's page on a WPA2 network
//! called `ohs-hello`. No radio, screen, battery or flash code, so it runs on any ESP32-S3
//! board with Wi-Fi and shows what the hotspot crates need by themselves.
//!
//! The password is new at each start and goes to the serial log only. An open network is
//! available too: put `Security::Open` in the hotspot config.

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
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::rng::{Rng, TrngSource};
use esp_hal::timer::timg::TimerGroup;
use log::info;
use ohs_core::Security;
use ohs_core::password;
use ohs_esp_hal::{Country, HotspotConfig, SharedApp};
use ohs_hello::Hello;

// The app descriptor the ESP-IDF bootloader requires.
esp_bootloader_esp_idf::esp_app_desc!();

const SSID: &str = "ohs-hello";

/// The regulatory country of the hotspot's radio. US allows channels 1-11.
const COUNTRY: Country = match Country::parse("US") {
    Ok(country) => country,
    Err(_) => panic!("COUNTRY is not a supported country code"),
};

const RECLAIMED_HEAP_BYTES: usize = 72 * 1024;
const MAIN_HEAP_BYTES: usize = 64 * 1024;

static HELLO: SharedApp<Hello> = SharedApp::new(None);

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let mut peripherals = esp_hal::init(config);

    // Wi-Fi needs about 64 KiB of heap.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: RECLAIMED_HEAP_BYTES);
    esp_alloc::heap_allocator!(size: MAIN_HEAP_BYTES);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    *HELLO.lock().await = Some(Hello::new());
    info!("ohs hello firmware: one page and one note on a hotspot, no radio");

    // The RNG gives true random numbers only while an entropy source runs. Wi-Fi is not up
    // yet, so the ADC source runs while the password is read.
    let password = {
        let _entropy = TrngSource::new(peripherals.RNG.reborrow(), peripherals.ADC1.reborrow());
        let rng = Rng::new();
        let mut password_bytes = [0u8; 16];
        rng.read(&mut password_bytes);
        password::generate(password_bytes)
    };
    let hotspot = HotspotConfig {
        ssid: SSID,
        security: Security::Wpa2(&password),
        country: COUNTRY,
    };
    let stack = ohs_esp_hal::start(&spawner, peripherals.WIFI, &hotspot);
    for _ in 0..ohs_esp_hal::WEB_TASKS {
        spawner.spawn(web::web_task(stack, &HELLO).expect("task slot"));
    }

    loop {
        log_heap();
        Timer::after(Duration::from_secs(60)).await;
    }
}

fn log_heap() {
    info!(
        "[power ] heap free {} bytes, used {} bytes; DNS answers {}",
        esp_alloc::HEAP.free(),
        esp_alloc::HEAP.used(),
        ohs_esp_hal::DNS_ANSWERS.load(Ordering::Relaxed)
    );
}

/// A task cannot be generic, so each firmware wraps `serve` for its own app.
mod web {
    // The lint counts the future of `serve`, which holds the request and socket buffers,
    // where the task macro builds it. The executor keeps that future in a static pool.
    #![allow(clippy::large_stack_frames)]

    use embassy_net::Stack;
    use ohs_esp_hal::SharedApp;
    use ohs_hello::Hello;

    #[embassy_executor::task(pool_size = ohs_esp_hal::WEB_TASKS)]
    pub async fn web_task(stack: Stack<'static>, app: &'static SharedApp<Hello>) {
        ohs_esp_hal::serve(stack, app).await
    }
}
