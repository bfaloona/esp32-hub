//! The scripted board test of the settings store (cargo feature
//! `settings-test`). `P4_SETTINGS_RUN=name` at build time picks the run.
//!
//! Every write of a test goes through `LIMIT`, so no test image can wear the
//! flash out: it refuses a write after `MAX_SETS` sets in one boot.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::settings::{Key, Secret, SecretId, SecretStore, SettingsApi, WriteReport};

/// The run of this build.
pub const RUN: &str = match option_env!("P4_SETTINGS_RUN") {
    Some(run) => run,
    None => "script",
};

/// The loop of a reset in a write also stops at this uptime.
pub const LOOP_END_US: i64 = 10_000_000;

pub use crate::settings::{LIMIT, MAX_SETS, WriteLimit};

/// The values the script stores. Invented test values, never a real secret.
pub const TEST_VALUES: [(Key, u32); 5] = [
    (Key::Brightness, 55),
    (Key::DimAfterS, 45),
    (Key::OffAfterS, 200),
    (Key::LowAfterS, 15),
    (Key::DimPercent, 20),
];
pub const TEST_AP_NAME: &str = "test-hub-net";
pub const TEST_PASS: &str = "test-pass-1234";
pub const TEST_ADMIN: &str = "test-admin-5678";

/// The script acts this long after the main loop starts, when the writer
/// thread runs and the first frame is drawn.
const ACT_AFTER_US: i64 = 3_000_000;

/// What the script needs from the shell.
pub trait Host {
    fn settings(&self) -> &dyn SettingsApi;
    fn secrets(&self) -> &dyn SecretStore;
    /// Write every unsaved change now and wait for it.
    fn save_and_wait(&self) -> WriteReport;
    /// Erase the settings and the secrets, then restart. Returns only when
    /// there is no store.
    fn factory_reset(&self);
    fn restart(&self) -> !;
}

/// The differences from the defaults: key names and "secret", never values.
pub fn check_defaults(host: &dyn Host) -> Vec<String> {
    let mut wrong = Vec::new();
    for key in Key::ALL {
        if host.settings().get(key) != key.default_value() {
            wrong.push(String::from(key.name()));
        }
    }
    if host.settings().hotspot_name().is_some() {
        wrong.push(String::from("ap_name"));
    }
    for id in SecretId::ALL {
        if !matches!(host.secrets().get(id), Ok(None)) {
            wrong.push(format!("secret {}", id.name()));
        }
    }
    wrong
}

/// Set every value and both test secrets. The problems, by name.
pub fn set_all(host: &dyn Host) -> Vec<String> {
    let mut wrong = Vec::new();
    for (key, value) in TEST_VALUES {
        host.settings().set(key, value);
    }
    if !host.settings().set_hotspot_name(TEST_AP_NAME) {
        wrong.push(String::from("ap_name refused"));
    }
    for (id, text) in [
        (SecretId::HotspotPassword, TEST_PASS),
        (SecretId::AdminSecret, TEST_ADMIN),
    ] {
        let result = Secret::new(text).map(|secret| host.secrets().set(id, &secret));
        if !matches!(result, Some(Ok(()))) {
            wrong.push(format!("secret {} not set: {:?}", id.name(), result));
        }
    }
    wrong
}

/// The differences from what `set_all` stored.
pub fn check_all(host: &dyn Host) -> Vec<String> {
    let mut wrong = Vec::new();
    for (key, value) in TEST_VALUES {
        if host.settings().get(key) != value {
            wrong.push(String::from(key.name()));
        }
    }
    if host.settings().hotspot_name().as_deref() != Some(TEST_AP_NAME) {
        wrong.push(String::from("ap_name"));
    }
    for (id, text) in [
        (SecretId::HotspotPassword, TEST_PASS),
        (SecretId::AdminSecret, TEST_ADMIN),
    ] {
        let same = matches!(host.secrets().get(id), Ok(Some(secret)) if secret.expose() == text);
        if !same {
            wrong.push(format!("secret {}", id.name()));
        }
    }
    wrong
}

fn verdict(what: &str, wrong: &[String]) -> bool {
    if wrong.is_empty() {
        log::info!(target: "settings-test", "{what}: ok");
        true
    } else {
        log::error!(target: "settings-test", "FAIL {what}: {}", wrong.join(", "));
        false
    }
}

/// The run of a test build, stepped by the count of boots since power-on.
pub struct Script {
    boots: u32,
    start_us: i64,
    done: bool,
}

impl Script {
    pub fn new(boots: u32, now_us: i64) -> Self {
        Script {
            boots,
            start_us: now_us,
            done: false,
        }
    }

    pub fn tick(&mut self, now_us: i64, host: &dyn Host) {
        if self.done || now_us - self.start_us < ACT_AFTER_US {
            return;
        }
        self.done = true;
        match RUN {
            "script" => self.script(host),
            "keep" => keep(host),
            "reset" => {
                if self.boots == 1 {
                    log::info!(target: "settings-test", "reset: factory reset");
                    host.factory_reset();
                } else if verdict("reset: store at defaults", &check_defaults(host)) {
                    log::info!(target: "settings-test", "reset: done");
                }
            }
            // The board's store runs these before the main loop.
            "loop" | "full-time" => {}
            other => log::warn!(target: "settings-test", "unknown run {other}"),
        }
    }

    /// Five boots: reset, set, check and drag, reset, check the defaults.
    fn script(&self, host: &dyn Host) {
        let boot = self.boots;
        log::info!(target: "settings-test", "script: boot {boot}");
        match boot {
            1 | 4 => host.factory_reset(),
            2 => {
                verdict("boot 2 defaults", &check_defaults(host));
                verdict("boot 2 set", &set_all(host));
                let report = host.save_and_wait();
                log::info!(target: "settings-test", "boot 2: {} writes, {} failed", report.writes, report.failed.len());
                host.restart();
            }
            3 => {
                verdict("boot 3 values", &check_all(host));
                // A slider drag: 50 steps, one write.
                for step in 0..50 {
                    host.settings().set(Key::Brightness, 30 + step);
                }
                let report = host.save_and_wait();
                log::info!(target: "settings-test", "drag: {} sets", report.writes);
                host.restart();
            }
            5 => {
                if verdict("boot 5 defaults", &check_defaults(host)) {
                    log::info!(target: "settings-test", "PASS 5 of 5 boots");
                }
            }
            _ => log::info!(target: "settings-test", "script over"),
        }
    }
}

/// Store brightness 70 and a dim time of 45 s, then stop.
fn keep(host: &dyn Host) {
    host.settings().set(Key::Brightness, 70);
    host.settings().set(Key::DimAfterS, 45);
    let report = host.save_and_wait();
    if report.ok() {
        log::info!(target: "settings-test", "keep: saved ({} writes)", report.writes);
    } else {
        log::error!(target: "settings-test", "FAIL keep: {} failed", report.failed.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::MemStore;
    use crate::settings::{
        InlineSink, LocalSecrets, Settings, SettingsSink, SharedSettings, StoreState,
    };
    use core::cell::RefCell;

    struct TestHost {
        settings: SharedSettings,
        secrets: LocalSecrets<MemStore>,
        sink: RefCell<InlineSink<MemStore>>,
    }

    impl Host for TestHost {
        fn settings(&self) -> &dyn SettingsApi {
            &self.settings
        }
        fn secrets(&self) -> &dyn SecretStore {
            &self.secrets
        }
        fn save_and_wait(&self) -> WriteReport {
            let batch = self.settings.inner.borrow_mut().take_all();
            let mut sink = self.sink.borrow_mut();
            if let Some(batch) = batch {
                sink.send(batch);
            }
            sink.poll().unwrap_or_default()
        }
        fn factory_reset(&self) {}
        fn restart(&self) -> ! {
            panic!("restart")
        }
    }

    fn host() -> TestHost {
        let store = MemStore::default();
        TestHost {
            settings: SharedSettings::new(Settings::load(Some(&store), StoreState::Good), || 0),
            secrets: LocalSecrets::new(MemStore::default(), true),
            sink: RefCell::new(InlineSink::new(store, MemStore::default())),
        }
    }

    #[test]
    fn set_all_then_check_all_agree() {
        let host = host();
        assert!(check_defaults(&host).is_empty());
        assert!(set_all(&host).is_empty());
        assert!(check_all(&host).is_empty());
        assert_eq!(check_defaults(&host).len(), 8);
        let report = host.save_and_wait();
        assert_eq!(report.writes, 6);
    }

    #[test]
    fn the_checks_name_keys_not_values() {
        let host = host();
        set_all(&host);
        for line in check_defaults(&host) {
            assert!(!line.contains(TEST_PASS) && !line.contains(TEST_ADMIN));
        }
    }

    #[test]
    fn test_writes_stop_at_the_limit() {
        let limit = WriteLimit::new(3);
        assert!(limit.take());
        assert!(limit.take());
        assert!(limit.take());
        assert!(!limit.take());
        assert!(!limit.take());
        assert_eq!(limit.count(), 3);
    }

    #[test]
    fn the_board_limit_is_5000() {
        let limit = WriteLimit::new(MAX_SETS);
        let allowed = (0..6_000).filter(|_| limit.take()).count();
        assert_eq!(allowed, 5_000);
    }
}
