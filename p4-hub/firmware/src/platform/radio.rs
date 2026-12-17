//! The radio proof (cargo feature `radio-test`): reach the board's radio chip
//! through esp-hosted, scan once with Wi-Fi and once with BLE, then run an
//! access point and a BLE advertisement for a set time, and take it all down.
//!
//! The work runs on a thread of its own: the esp-hosted calls wait for the
//! radio chip, and the main loop must go on feeding the watchdog.
//!
//! What a scan finds is private. The log gets the counts; the names and the
//! addresses stay in this thread's memory and go nowhere.

use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::sys::radio as c;
use esp_idf_svc::sys::{esp_random, esp_wifi_set_storage, wifi_storage_t_WIFI_STORAGE_RAM};
use esp_idf_svc::wifi::{
    AccessPointConfiguration, AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi,
};
use p4_hub_base::board::{BOARD, Sdio};
use p4_hub_base::hal::{Outcome, RadioProof};

use super::bringup::err_name;
use super::mem_report;
use super::storage::{hosted_start, hosted_stop, with_card_paused};

/// The names both radios send under. Invented for this test.
const AP_NAME: &str = "radio-proof-ap";
const BLE_NAME: &str = "radio-proof-ble";
const AP_CHANNEL: u8 = 6;
const BLE_SCAN_MS: i32 = 5000;
const STACK_BYTES: usize = 16 * 1024;

static RESULT: Mutex<Option<RadioProof>> = Mutex::new(None);

pub fn start(window_s: u32) -> Outcome {
    let thread = std::thread::Builder::new()
        .name("radio-proof".into())
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let proof = run(window_s);
            *RESULT.lock().unwrap() = Some(proof);
        });
    Outcome {
        ok: thread.is_ok(),
        name: if thread.is_ok() {
            "thread started"
        } else {
            "no thread"
        },
    }
}

pub fn poll() -> Option<RadioProof> {
    RESULT.lock().unwrap().take()
}

fn run(window_s: u32) -> RadioProof {
    let mut proof = RadioProof::default();
    let Some(radio) = &BOARD.radio else {
        return proof;
    };
    if !bus_is_the_boards(&radio.sdio, radio.enable_gpio) {
        return proof;
    }

    // Pulses the enable pin, waits for the radio chip to start, and opens the
    // SDIO link.
    let t0 = Instant::now();
    let up = hosted_start();
    log::info!(target: "radio", "bus: link to the {} after {} ms: {}", radio.label, t0.elapsed().as_millis(), err_name(up.err().unwrap_or(0)));
    if up.is_err() {
        return proof;
    }
    let mut version: c::esp_hosted_coprocessor_fwver_t = unsafe { core::mem::zeroed() };
    let err = unsafe { c::esp_hosted_get_coprocessor_fwversion(&mut version) };
    if err != 0 {
        log::error!(target: "radio", "{}: no firmware version: {}", radio.label, err_name(err));
        return proof;
    }
    proof.answered = true;
    log::info!(
        target: "radio",
        "{} firmware version {}.{}.{}; esp-hosted on this side {}.{}.{}",
        radio.label,
        version.major1,
        version.minor1,
        version.patch1,
        c::ESP_HOSTED_VERSION_MAJOR_1,
        c::ESP_HOSTED_VERSION_MINOR_1,
        c::ESP_HOSTED_VERSION_PATCH_1,
    );

    let mut wifi = wifi_scan(&mut proof);
    let ble = ble_scan(&mut proof);

    let ap_up = wifi.as_mut().is_some_and(|wifi| access_point(wifi));
    let adv_up = ble && ble_advertise();
    log::info!(target: "radio", "both radios up: {}", mem_report());
    if ap_up || adv_up {
        std::thread::sleep(Duration::from_secs(window_s.into()));
    }
    proof.wifi_sent = ap_up
        && wifi
            .as_ref()
            .is_some_and(|wifi| wifi.is_started().unwrap_or(false));
    proof.ble_sent = adv_up && unsafe { c::ble_gap_adv_active() } != 0;
    log::info!(
        target: "radio",
        "after {window_s} s: access point still up: {}, advertisement still up: {}",
        proof.wifi_sent,
        proof.ble_sent
    );

    if ble {
        ble_stop();
    }
    // Stops the access point and takes the Wi-Fi driver down.
    drop(wifi);
    // esp-hosted's stop takes the whole SD controller down: the card
    // unmounts first.
    if let Err(err) = with_card_paused(hosted_stop) {
        log::error!(target: "radio", "radio: left on: {}", err_name(err));
    }
    proof
}

/// True: esp-hosted was built with the bus and the pins of the board module.
fn bus_is_the_boards(want: &Sdio, enable_gpio: i32) -> bool {
    let mut cfg: *mut c::esp_hosted_sdio_config = core::ptr::null_mut();
    let err = unsafe { c::esp_hosted_sdio_get_config(&mut cfg) };
    if cfg.is_null() {
        log::error!(target: "radio", "bus: esp-hosted has no SDIO settings (result {err})");
        return false;
    }
    let got = unsafe { &*cfg };
    let built = Sdio {
        slot: got.slot,
        clock_khz: got.clock_freq_khz,
        clk_gpio: got.pin_clk.pin as i32,
        cmd_gpio: got.pin_cmd.pin as i32,
        data_gpios: [
            got.pin_d0.pin as i32,
            got.pin_d1.pin as i32,
            got.pin_d2.pin as i32,
            got.pin_d3.pin as i32,
        ],
    };
    let same = built == *want && got.bus_width == 4 && got.pin_reset.pin as i32 == enable_gpio;
    if same {
        log::info!(target: "radio", "bus: esp-hosted has the board's SDIO pins: {built:?}, enable gpio{enable_gpio}");
    } else {
        log::error!(
            target: "radio",
            "bus: esp-hosted was built with {built:?}, {} lines, enable gpio{}; the board has {want:?}, enable gpio{enable_gpio}",
            got.bus_width,
            got.pin_reset.pin
        );
    }
    same
}

type Wifi = BlockingWifi<EspWifi<'static>>;

/// Start Wi-Fi as a station that joins nothing, and count the networks of
/// one scan.
fn wifi_scan(proof: &mut RadioProof) -> Option<Wifi> {
    let result = (|| -> Result<(Wifi, usize, Option<i8>), esp_idf_svc::sys::EspError> {
        let modem = Peripherals::take()?.modem;
        let events = EspSystemEventLoop::take()?;
        let mut wifi = BlockingWifi::wrap(EspWifi::new(modem, events.clone(), None)?, events)?;
        // Nothing of this test stays in the radio chip's flash.
        let stored = unsafe { esp_wifi_set_storage(wifi_storage_t_WIFI_STORAGE_RAM) };
        log::info!(target: "radio", "wifi: settings kept in RAM only: {}", err_name(stored));
        wifi.set_configuration(&Configuration::Client(ClientConfiguration::default()))?;
        wifi.start()?;
        let found = wifi.scan()?;
        let strongest = found.iter().map(|ap| ap.signal_strength).max();
        Ok((wifi, found.len(), strongest))
    })();
    match result {
        Ok((wifi, count, strongest)) => {
            proof.wifi_networks = Some(count as u32);
            match strongest {
                Some(dbm) => {
                    log::info!(target: "radio", "wifi: scan found {count} networks, the strongest at {dbm} dBm")
                }
                None => log::info!(target: "radio", "wifi: scan found 0 networks"),
            }
            Some(wifi)
        }
        Err(err) => {
            log::error!(target: "radio", "wifi: scan failed: {err}");
            None
        }
    }
}

/// An access point that nobody can join: its password is made here from
/// random numbers and is not logged. A phone only has to see it.
fn access_point(wifi: &mut Wifi) -> bool {
    let password = format!("{:08x}{:08x}", unsafe { esp_random() }, unsafe {
        esp_random()
    });
    let result = (|| -> Result<(), esp_idf_svc::sys::EspError> {
        wifi.stop()?;
        wifi.set_configuration(&Configuration::AccessPoint(AccessPointConfiguration {
            ssid: AP_NAME.try_into().unwrap(),
            channel: AP_CHANNEL,
            auth_method: AuthMethod::WPA2Personal,
            password: password.as_str().try_into().unwrap(),
            max_connections: 1,
            ..Default::default()
        }))?;
        wifi.start()
    })();
    match result {
        Ok(()) => {
            log::info!(target: "radio", "wifi: access point \"{AP_NAME}\" up on channel {AP_CHANNEL}")
        }
        Err(err) => log::error!(target: "radio", "wifi: access point failed: {err}"),
    }
    result.is_ok()
}

static BLE_SYNCED: AtomicBool = AtomicBool::new(false);
static BLE_SCAN_DONE: AtomicBool = AtomicBool::new(false);
/// The advertisers of the scan: address type and address. Only the count is
/// used.
static BLE_SEEN: Mutex<Vec<[u8; 7]>> = Mutex::new(Vec::new());

unsafe extern "C" fn ble_on_sync() {
    BLE_SYNCED.store(true, Ordering::Release);
}

unsafe extern "C" fn ble_host_task(_: *mut c_void) {
    unsafe {
        c::nimble_port_run();
        c::nimble_port_freertos_deinit();
    }
}

unsafe extern "C" fn ble_on_event(event: *mut c::ble_gap_event, _: *mut c_void) -> c_int {
    let event = unsafe { &*event };
    match u32::from(event.type_) {
        c::BLE_GAP_EVENT_DISC => {
            let addr = unsafe { event.__bindgen_anon_1.disc.addr };
            let mut key = [addr.type_; 7];
            key[1..].copy_from_slice(&addr.val);
            let mut seen = BLE_SEEN.lock().unwrap();
            if !seen.contains(&key) {
                seen.push(key);
            }
        }
        c::BLE_GAP_EVENT_DISC_COMPLETE => BLE_SCAN_DONE.store(true, Ordering::Release),
        _ => {}
    }
    0
}

fn wait_for(flag: &AtomicBool, ms: u64) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while !flag.load(Ordering::Acquire) {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Start the BLE controller in the radio chip and the host here, and count
/// the advertisers of one scan. True: the host runs.
fn ble_scan(proof: &mut RadioProof) -> bool {
    unsafe {
        let init = c::esp_hosted_bt_controller_init();
        let enable = c::esp_hosted_bt_controller_enable();
        log::info!(target: "radio", "ble: controller in the radio chip: init {}, enable {}", err_name(init), err_name(enable));
        if init != 0 || enable != 0 {
            return false;
        }
        let err = c::nimble_port_init();
        if err != 0 {
            log::error!(target: "radio", "ble: host start failed: {}", err_name(err));
            return false;
        }
        c::ble_hs_cfg.sync_cb = Some(ble_on_sync);
        c::nimble_port_freertos_init(Some(ble_host_task));
    }
    if !wait_for(&BLE_SYNCED, 10_000) {
        log::error!(target: "radio", "ble: the host got no answer from the controller in 10 s");
        return true;
    }
    let mut params: c::ble_gap_disc_params = unsafe { core::mem::zeroed() };
    // Listen only: a scan request would send.
    params.set_passive(1);
    let err = unsafe {
        c::ble_gap_disc(
            own_address_type(),
            BLE_SCAN_MS,
            &params,
            Some(ble_on_event),
            core::ptr::null_mut(),
        )
    };
    if err != 0 {
        log::error!(target: "radio", "ble: scan failed: result {err}");
        return true;
    }
    wait_for(&BLE_SCAN_DONE, BLE_SCAN_MS as u64 + 2000);
    let mut seen = BLE_SEEN.lock().unwrap();
    proof.ble_advertisers = Some(seen.len() as u32);
    log::info!(target: "radio", "ble: scan found {} advertisers in {} s", seen.len(), BLE_SCAN_MS / 1000);
    seen.clear();
    true
}

fn own_address_type() -> u8 {
    let mut kind = 0;
    unsafe { c::ble_hs_id_infer_auto(0, &mut kind) };
    kind
}

/// An advertisement that takes no connection.
fn ble_advertise() -> bool {
    let mut fields: c::ble_hs_adv_fields = unsafe { core::mem::zeroed() };
    fields.flags = (c::BLE_HS_ADV_F_DISC_GEN | c::BLE_HS_ADV_F_BREDR_UNSUP) as u8;
    fields.name = BLE_NAME.as_bytes().as_ptr();
    fields.name_len = BLE_NAME.len() as u8;
    fields.set_name_is_complete(1);
    let mut params: c::ble_gap_adv_params = unsafe { core::mem::zeroed() };
    params.conn_mode = c::BLE_GAP_CONN_MODE_NON as u8;
    params.disc_mode = c::BLE_GAP_DISC_MODE_GEN as u8;
    let (set, start) = unsafe {
        let set = c::ble_gap_adv_set_fields(&fields);
        let start = c::ble_gap_adv_start(
            own_address_type(),
            core::ptr::null(),
            i32::MAX,
            &params,
            Some(ble_on_event),
            core::ptr::null_mut(),
        );
        (set, start)
    };
    if set == 0 && start == 0 {
        log::info!(target: "radio", "ble: advertisement \"{BLE_NAME}\" up");
    } else {
        log::error!(target: "radio", "ble: advertisement failed: fields {set}, start {start}");
    }
    set == 0 && start == 0
}

fn ble_stop() {
    unsafe {
        c::ble_gap_adv_stop();
        let stop = c::nimble_port_stop();
        let deinit = c::nimble_port_deinit();
        let disable = c::esp_hosted_bt_controller_disable();
        let off = c::esp_hosted_bt_controller_deinit(false);
        log::info!(
            target: "radio",
            "ble: host stop {stop}, host down {}, controller disable {}, controller down {}",
            err_name(deinit),
            err_name(disable),
            err_name(off)
        );
    }
}
