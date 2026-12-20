//! Deep sleep on the Heltec V4, from its PRG button. A 2 s hold puts the board to sleep: the
//! companion puts the LoRa radio to sleep and the board's `power_off` cuts the front end, the
//! main loop turns the screen off, and the chip sleeps until PRG is pressed again. Wi-Fi stops
//! with the chip. A wake starts the firmware from the top, as a reset does.
//!
//! Deep sleep itself is rustyfarian-esp-hal-power's (github.com/datenkollektiv/rustyfarian-power).

use alloc::vec::Vec;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_hal::delay::Delay;
use esp_hal::gpio::Input;
use esp_hal::peripherals::LPWR;
use log::{error, info, warn};
use meshcore::companion::CMD_RUN_CLI_COMMAND;
use meshcore_fw_core::frames::{FRAMES_IN, Link};
use rustyfarian_esp_hal_power::{
    EspHalSleepManager, GpioWakeLevel, SleepError, SleepManager, WakeSource,
};

/// PRG (also labeled USER or BOOT) is GPIO0, a pad that can wake the chip from deep sleep.
pub const PRG_GPIO: u8 = 0;
/// How long PRG must stay down to put the board to sleep. A short press does nothing.
pub const HOLD: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);

/// The PRG pin, handed to the main loop once a hold is long enough.
pub static SLEEP_REQUESTED: Signal<CriticalSectionRawMutex, Input<'static>> = Signal::new();
/// Set by the board's `power_off`, in the companion task: the radio sleeps, the front end is off.
pub static RADIO_OFF: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Watch PRG and hand it to the main loop after a hold of [`HOLD`].
#[embassy_executor::task]
pub async fn watch_button(prg: Input<'static>) {
    loop {
        // A press that is already down (the press that woke the board) must end first.
        while prg.is_low() {
            Timer::after(POLL).await;
        }
        while prg.is_high() {
            Timer::after(POLL).await;
        }
        let down = Instant::now();
        while prg.is_low() {
            if down.elapsed() >= HOLD {
                SLEEP_REQUESTED.signal(prg);
                return;
            }
            Timer::after(POLL).await;
        }
    }
}

/// Wait for two full passes of the bridge, so the posts already queued go out and the messages
/// the companion holds are synced and saved: a wake starts from nothing. The first pass may have
/// begun before the hold. A bridge that does not finish in time is not waited for.
pub async fn finish_bridge() {
    crate::bridge::PASS_DONE.reset();
    for _ in 0..2 {
        if with_timeout(Duration::from_secs(12), crate::bridge::PASS_DONE.wait())
            .await
            .is_err()
        {
            warn!("[power ] the bridge did not finish a pass; unsent posts may be lost");
            return;
        }
    }
}

/// Ask the companion to power off, as its own `poweroff` command does: it puts the radio to sleep,
/// saves its clock and calls the board's `power_off`. The reply goes to the USB link, which this
/// firmware drops, so the bridge never reads it. `false` when the companion did not confirm: the
/// radio may still be on, and the caller must not sleep.
pub async fn stop_radio() -> bool {
    let mut frame = Vec::from([CMD_RUN_CLI_COMMAND]);
    frame.extend_from_slice(b"poweroff\0");
    let sent = with_timeout(Duration::from_secs(1), FRAMES_IN.send((Link::Usb, frame))).await;
    let stopped = sent.is_ok()
        && with_timeout(Duration::from_secs(3), RADIO_OFF.wait())
            .await
            .is_ok();
    if stopped {
        info!("[power ] LoRa radio asleep, front end off");
    } else {
        warn!("[power ] the companion did not stop the radio; restarting instead of sleeping");
    }
    stopped
}

/// Wait until PRG is up: a level wake on a pad that is still low would end the sleep at once.
pub async fn wait_for_release(prg: &Input<'static>) {
    while prg.is_low() {
        Timer::after(POLL).await;
    }
    Timer::after(Duration::from_millis(50)).await;
}

/// Deep sleep until PRG goes low. An attempt that the chip rejects (PRG down again) is tried
/// again; any other failure resets the board, so it never stays half off.
pub fn sleep_until_pressed(lpwr: LPWR<'static>, mut prg: Input<'static>) -> ! {
    let mut manager = EspHalSleepManager::new(lpwr);
    let sources = [WakeSource::GpioLevel {
        pin_mask: 1 << PRG_GPIO,
        level: GpioWakeLevel::AnyLow,
    }];
    loop {
        match manager.bind_wake_pins(&mut [&mut prg]).try_sleep(&sources) {
            Err(SleepError::Rejected) => Delay::new().delay_millis(100),
            Err(e) => {
                error!("[power ] deep sleep failed ({e}); restarting");
                esp_hal::system::software_reset()
            }
            Ok(()) => {}
        }
    }
}
