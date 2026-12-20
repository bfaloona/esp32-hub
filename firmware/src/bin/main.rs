//! Core board firmware for the Elecrow ThinkNode M2 (ESP32-S3). The `board-heltec-v4` feature
//! builds it for a Heltec V4 instead.
//!
//! This file holds hardware code only. Everything the hub decides is in `hub-logic`, the
//! same crate the Mac simulator runs.
//!
//! State: the meshcore-rs companion runs the radio, the board opens its own hotspot and
//! serves the hub's pages, and the OLED shows the hub's status lines. The Heltec V4 reads its
//! battery; the M2 reports none. On the Heltec V4 a 2 s hold of PRG puts the board into deep
//! sleep, and a press of PRG wakes it (`hub_firmware::power`).

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use alloc::vec::Vec;

use embassy_executor::Spawner;
#[cfg(feature = "board-heltec-v4")]
use embassy_futures::select::{Either, select};
use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
#[cfg(feature = "board-heltec-v4")]
use esp_hal::gpio::Pull;
use esp_hal::gpio::{AnyPin, Input, InputConfig, Level, Output, OutputConfig};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::peripherals::SPI2;
use esp_hal::rng::{Rng, TrngSource};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use hub_firmware::board::HubBoard;
use hub_firmware::heap::{MAIN_HEAP_BYTES, RECLAIMED_HEAP_BYTES, log_heap};
use hub_firmware::screen::{Controller, Screen};
use hub_firmware::sx1262::TcxoVoltage;
use hub_firmware::{SharedHub, bridge, kept, mesh, radio, storage, web};
use hub_logic::events::Area;
use hub_logic::hotspot::{self, Security};
use hub_logic::{Config, Hub};
use log::info;
use ohs_embassy::HotspotConfig;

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
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: RECLAIMED_HEAP_BYTES);
    esp_alloc::heap_allocator!(size: MAIN_HEAP_BYTES);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let hub = Hub::new(Config {
        simulated: false,
        fake_traffic: false,
        teaching: cfg!(feature = "teaching"),
    });
    *HUB.lock().await = Some(hub);

    info!("Hub core board firmware: companion (mesh), hotspot, pages, screen and battery");
    for area in Area::ALL {
        info!("  {:<7} {}", area.label(), area.explain());
    }

    // The RNG gives true random numbers only while an entropy source runs. Wi-Fi is not up
    // yet, so the ADC source runs while the key material is read, then gives ADC1 back.
    let (trng, fresh_password) = {
        let _entropy = TrngSource::new(peripherals.RNG.reborrow(), peripherals.ADC1.reborrow());
        let rng = Rng::new();
        let mut trng = [0u8; 32];
        rng.read(&mut trng);
        let mut password_bytes = [0u8; 16];
        rng.read(&mut password_bytes);
        (trng, hotspot::generate(password_bytes))
    };
    // The flash opens before the hotspot: the password, if the build has one, is kept there.
    let opened = storage::open_shared(peripherals.FLASH);
    let password = cfg!(feature = "hotspot-password")
        .then(|| kept::hotspot_password(opened.as_ref(), fresh_password));
    let security = password.as_ref().map_or(Security::Open, Security::Wpa2);
    let hotspot = HotspotConfig {
        ssid: web::SSID,
        security,
        country: web::COUNTRY,
    };
    let stack = ohs_embassy::start(&spawner, peripherals.WIFI, &hotspot);
    for _ in 0..ohs_embassy::WEB_TASKS {
        spawner.spawn(web::web_task(stack, &HUB).expect("task slot"));
    }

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
            // A deep sleep leaves NSS held high (`HubBoard::power_off`); `held` releases it.
            nss: held(Output::new(peripherals.GPIO8, Level::High, out)),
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
    let (kept, saved) = mesh::start(&spawner, pins, board, opened, trng);
    // Before the bridge starts, so no message from the mesh comes ahead of the restored ones.
    if let Some(hub) = HUB.lock().await.as_mut() {
        hub.restore_messages(saved);
    }
    spawner.spawn(bridge::run(&HUB, kept).expect("task slot"));

    let i2c = I2c::new(
        peripherals.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(400)),
    )
    .expect("I2C starts");
    // The ThinkNode M2: SH1106 on SDA 16, SCL 15; GPIO46 HIGH powers it. The power-up timing
    // is MeshCore's M2 target's.
    #[cfg(not(feature = "board-heltec-v4"))]
    let (i2c, controller, _screen_power) = {
        let mut power = Output::new(peripherals.GPIO46, Level::Low, out);
        Timer::after(Duration::from_millis(20)).await;
        power.set_high();
        Timer::after(Duration::from_millis(120)).await;
        (
            i2c.with_sda(peripherals.GPIO16)
                .with_scl(peripherals.GPIO15),
            Controller::Sh1106,
            power,
        )
    };
    // The Heltec V4: SSD1306 on SDA 17, SCL 18; GPIO36 LOW powers it (Vext), GPIO21 resets it.
    // The timing is meshcore-rs's `models/heltec/shared/src/display.rs`.
    #[cfg(feature = "board-heltec-v4")]
    let (i2c, controller, mut screen_power) = {
        use rustyfarian_esp_hal_power::{GpioRailGate, HeltecV3Vext, PowerRailGate};
        let mut vext =
            GpioRailGate::heltec_v3_vext(Output::new(peripherals.GPIO36, Level::High, out))
                .expect("a GPIO output cannot fail");
        let _ = vext.power_on();
        Timer::after(Duration::from_millis(10)).await;
        let mut reset = Output::new(peripherals.GPIO21, Level::Low, out);
        Timer::after(Duration::from_millis(1)).await;
        reset.set_high();
        Timer::after(Duration::from_millis(2)).await;
        (
            i2c.with_sda(peripherals.GPIO17)
                .with_scl(peripherals.GPIO18),
            Controller::Ssd1306,
            (vext, reset),
        )
    };
    let mut screen = Screen::start(i2c.into_async(), controller).await;
    // ADC1 is free again: the key material above gave it back.
    #[cfg(feature = "board-heltec-v4")]
    spawner.spawn(
        hub_firmware::battery::run(
            &HUB,
            hub_firmware::battery::Battery::new(
                peripherals.ADC1,
                peripherals.GPIO1,
                peripherals.GPIO37,
            ),
        )
        .expect("task slot"),
    );
    // PRG: a 2 s hold puts the board into deep sleep. The pull-up keeps the pad high in sleep.
    #[cfg(feature = "board-heltec-v4")]
    let lpwr = peripherals.LPWR;
    #[cfg(feature = "board-heltec-v4")]
    spawner.spawn(
        hub_firmware::power::watch_button(Input::new(
            peripherals.GPIO0,
            InputConfig::default().with_pull(Pull::Up),
        ))
        .expect("task slot"),
    );
    log_heap();

    let started = Instant::now();
    let mut next_heap_log = 60;
    loop {
        let uptime_s = started.elapsed().as_secs() as u32;
        let (lines, events) = HUB
            .lock()
            .await
            .as_mut()
            .map(|hub| {
                hub.tick(uptime_s);
                let lines = if screen.is_some() {
                    hub.screen_lines()
                } else {
                    Vec::new()
                };
                (lines, hub.take_new_events())
            })
            .unwrap_or_default();

        // The same event lines the simulator prints in its terminal.
        for event in events {
            info!("[{:<6}] {}", event.area.label(), event.text);
        }
        // After the lock is released: a frame takes about 25 ms on the bus. The password goes
        // to the screen here, never into the hub, whose lines reach the event log.
        if let Some(screen) = screen.as_mut() {
            let lines = match &password {
                Some(password) => hotspot::screen_with_password(lines, password),
                None => lines,
            };
            screen.show(lines).await;
        }
        if uptime_s >= next_heap_log {
            log_heap();
            next_heap_log = uptime_s + 60;
        }
        #[cfg(not(feature = "board-heltec-v4"))]
        Timer::after(Duration::from_secs(1)).await;
        #[cfg(feature = "board-heltec-v4")]
        if let Either::Second(prg) = select(
            Timer::after(Duration::from_secs(1)),
            hub_firmware::power::SLEEP_REQUESTED.wait(),
        )
        .await
        {
            use hub_firmware::power;
            info!("[power ] PRG held: going to sleep");
            if let Some(screen) = screen.as_mut() {
                let lines = ["Going to sleep", "Let go of PRG", "", "Press PRG to wake"];
                screen.show(lines.map(Into::into).into()).await;
            }
            power::finish_bridge().await;
            if !power::stop_radio().await {
                if let Some(screen) = screen.as_mut() {
                    let lines = ["Could not sleep", "Restarting"];
                    screen.show(lines.map(Into::into).into()).await;
                }
                Timer::after(Duration::from_secs(2)).await;
                esp_hal::system::software_reset();
            }
            power::wait_for_release(&prg).await;
            if let Some(screen) = screen.as_mut() {
                screen.show(Vec::new()).await;
            }
            // The pin's own latch keeps the rail off through deep sleep (rustyfarian `gate.rs`).
            let _ = rustyfarian_esp_hal_power::PowerRailGate::power_off(&mut screen_power.0);
            info!("[power ] asleep until PRG is pressed");
            // Time for the log line to leave the USB port.
            Timer::after(Duration::from_millis(200)).await;
            power::sleep_until_pressed(lpwr, prg);
        }
    }
}

/// Release the hold that a deep sleep left on the pad. A held pad ignores its driver, so the
/// level set at creation takes effect only now.
#[cfg(feature = "board-heltec-v4")]
fn held(mut pin: Output<'static>) -> Output<'static> {
    pin.set_pad_hold(false);
    pin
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
