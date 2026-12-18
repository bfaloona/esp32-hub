//! The mesh side: meshcore-rs's companion loop drives the radio, keeps the channels and
//! contacts in flash, and talks to the hub over its TCP link (frames only; no socket).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use embassy_executor::Spawner;
use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::peripherals::FLASH;
use esp_hal::rng::Rng;
use esp_hal::spi::master::Spi;
use esp_storage::FlashStorage;
use log::{error, warn};
use meshcore::companion::CompanionPrefs;
use meshcore_fw_core::companion::{self, BleSetup, Config, Links, Platform};
use meshcore_fw_core::radio::WaitIrq;
use meshcore_fw_core::storage::SharedStore;

use hub_logic::clock::EARLIEST_UNIX;
use hub_logic::meshcore::US_PRESET;
use hub_logic::message_log::SavedMessage;

use crate::board::{HubBoard, TX_POWER_DBM};
use crate::kept::Kept;
use crate::radio::{Pins, us_params};
use crate::storage;
use crate::sx1262::Sx1262;

type HubRadio =
    Sx1262<Spi<'static, Blocking>, Output<'static>, Input<'static>, WaitIrq<Input<'static>>>;

/// The chip side of the companion loop. No BLE and no USB frames: the serial port carries the
/// log, and the hub's own TCP link (`bridge.rs`) is the only app.
pub struct HubPlatform;

impl Platform for HubPlatform {
    type Flash = FlashStorage<'static>;

    fn reboot(&mut self) -> ! {
        esp_hal::system::software_reset()
    }

    fn random(&mut self) -> u32 {
        Rng::new().random()
    }

    /// The default mutes the log once the companion starts, because its own boards carry
    /// frames on USB. Here USB carries only the log, and the hub's event lines go there.
    fn quiet_usb_log(&mut self) {}

    fn start_links(&mut self, _: &Spawner, _: &CompanionPrefs, _: BleSetup) -> Links {
        Links {
            ble: false,
            tcp: true,
        }
    }

    fn usb_write(&mut self, _frame: &[u8]) {}
}

/// The companion's store and the `hub` region (offset, length), opened before the hotspot so
/// that LF-9 (hotspot password) can read its setting first.
pub type OpenStore = (SharedStore<FlashStorage<'static>>, Option<(u32, u32)>);

/// Open the flash store. `None` without a `meshcore` partition: the mesh then runs without
/// flash, as before.
pub fn open_store(flash: FLASH<'static>) -> Option<OpenStore> {
    let opened = storage::open(FlashStorage::new(flash));
    if opened.is_none() {
        warn!("[radio ] no meshcore partition: flash the partition table (espflash.toml)");
    }
    opened.map(|(store, hub_region)| (Rc::new(RefCell::new(store)), hub_region))
}

/// Start the companion. The radio starts inside it, so its band guard runs there too.
/// Gives the message log and the messages kept before this start, read before the companion
/// runs.
pub fn start(
    spawner: &Spawner,
    pins: Pins<'static>,
    board: HubBoard,
    opened: Option<OpenStore>,
    trng: [u8; 32],
) -> (Option<Kept>, Vec<SavedMessage>) {
    let params = us_params();
    if params.preamble_len() != US_PRESET.preamble_symbols {
        error!(
            "[radio ] the driver's preamble ({} symbols) is not the preset's ({}); the mesh stays off",
            params.preamble_len(),
            US_PRESET.preamble_symbols
        );
        return (None, Vec::new());
    }
    let mut radio = Sx1262::new(
        pins.spi,
        pins.nss,
        pins.reset,
        pins.busy,
        WaitIrq(pins.dio1),
    )
    .with_tcxo_voltage(pins.tcxo);
    if !pins.rx_patch {
        radio = radio.without_rx_patch();
    }
    let (store, kept) = match opened {
        Some((store, hub_region)) => {
            let kept = match hub_region {
                Some(region) => Kept::open(store.clone(), region),
                None => {
                    warn!(
                        "[store ] no hub partition: flash the partition table (espflash.toml); \
                         messages stay in memory only"
                    );
                    (None, Vec::new())
                }
            };
            (Some(store), kept)
        }
        None => (None, (None, Vec::new())),
    };
    spawner.spawn(companion_task(*spawner, radio, store, trng, board).expect("task slot"));
    kept
}

#[embassy_executor::task]
async fn companion_task(
    spawner: Spawner,
    radio: HubRadio,
    store: Option<SharedStore<FlashStorage<'static>>>,
    trng: [u8; 32],
    board: HubBoard,
) {
    let cfg = Config {
        radio: us_params(),
        tx_power_dbm: TX_POWER_DBM,
        build_epoch: EARLIEST_UNIX,
        build_date: "",
    };
    companion::run(spawner, HubPlatform, radio, store, trng, board, cfg).await
}
