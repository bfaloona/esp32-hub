//! The settings store: named values that survive a reset (brightness, the idle
//! times, the hotspot's name) and two secrets (the hotspot's password and the
//! admin's secret).
//!
//! This module holds the rules; it calls no ESP-IDF function. The board keeps
//! the values in ESP-IDF's key-value store (NVS) through the platform layer,
//! the simulator in a file, the host tests in memory. Every value lives in RAM
//! once loaded; a change reaches the store in a `Batch` that the main loop
//! hands to a `SettingsSink`.
//!
//! Rules:
//! - A read checks the stored type first, because on the board a value of
//!   another type reads as missing.
//! - Nothing is written while the screen is on, except at `save_now`: a page
//!   erase of the store holds one frame for about 40 ms (RT-22, settings
//!   store). While the screen is off, a change is written after 2 s without
//!   another change, or 10 s after the first one.
//! - A store from a newer firmware is never written: the hub runs on its
//!   defaults and says so on screen. Only a factory reset that the owner asks
//!   for may erase it.
//! - A factory reset erases the settings and the secrets, never the crash
//!   record (`NS_CRASH`).

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::fmt;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::idle::IdleConfig;

/// The version of the store's layout. It rises only when an older firmware
/// could misread the store; a new key alone does not raise it.
pub const SCHEMA: u32 = 1;
pub const NS_SETTINGS: &str = "hub";
pub const NS_SECRETS: &str = "hubsec";
/// The crash record's namespace. R2-6 (crash record) owns the key names in it.
pub const NS_CRASH: &str = "crash";

const KEY_SCHEMA: &str = "schema";
const KEY_AP_NAME: &str = "ap_name";
/// The longest hotspot name, in bytes (a Wi-Fi network name).
pub const AP_NAME_MAX: usize = 32;
/// The longest secret, in bytes (a WPA2 passphrase).
pub const SECRET_MAX: usize = 63;
/// A change is written after this long without another change.
pub const REST_US: i64 = 2_000_000;
/// A change is written at the latest this long after the first unsaved one.
pub const MAX_WAIT_US: i64 = 10_000_000;

/// The type of a stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    U32,
    Str,
    Blob,
    /// Any other stored type.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KvError {
    /// The store has no room for the value.
    Full,
    /// The key holds a value of another type.
    WrongType,
    /// There is no store this boot.
    Unavailable,
    /// Another error, with the platform's code.
    Other(i32),
}

impl KvError {
    pub fn name(self) -> &'static str {
        match self {
            KvError::Full => "full",
            KvError::WrongType => "wrong type",
            KvError::Unavailable => "unavailable",
            KvError::Other(_) => "error",
        }
    }
}

/// One namespace of a key-value store. Board: NVS. Host tests: `MemStore`.
/// Simulator: a file. Each `set_*`, `remove` and `erase_all` is final when it
/// returns.
pub trait KvStore {
    /// The type of the stored value, None when the key is missing.
    fn kind(&self, key: &str) -> Result<Option<Kind>, KvError>;
    /// Raw reads. As on the board, a key of another type reads as Ok(None).
    /// Only the checked gets below call them.
    fn raw_u32(&self, key: &str) -> Result<Option<u32>, KvError>;
    fn raw_str(&self, key: &str) -> Result<Option<String>, KvError>;
    fn raw_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KvError>;
    fn set_u32(&mut self, key: &str, value: u32) -> Result<(), KvError>;
    fn set_str(&mut self, key: &str, value: &str) -> Result<(), KvError>;
    fn set_blob(&mut self, key: &str, value: &[u8]) -> Result<(), KvError>;
    /// True: the key was there.
    fn remove(&mut self, key: &str) -> Result<bool, KvError>;
    /// Erase every key of this namespace, and only this one.
    fn erase_all(&mut self) -> Result<(), KvError>;

    fn get_u32(&self, key: &str) -> Result<Option<u32>, KvError> {
        if !has_kind(self, key, Kind::U32)? {
            return Ok(None);
        }
        self.raw_u32(key)
    }

    fn get_str(&self, key: &str) -> Result<Option<String>, KvError> {
        if !has_kind(self, key, Kind::Str)? {
            return Ok(None);
        }
        self.raw_str(key)
    }

    fn get_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KvError> {
        if !has_kind(self, key, Kind::Blob)? {
            return Ok(None);
        }
        self.raw_blob(key)
    }
}

/// True: the key holds a value of `want`. False: it is missing. Err: it holds
/// another type.
fn has_kind<S: KvStore + ?Sized>(store: &S, key: &str, want: Kind) -> Result<bool, KvError> {
    match store.kind(key)? {
        None => Ok(false),
        Some(kind) if kind == want => Ok(true),
        Some(_) => Err(KvError::WrongType),
    }
}

/// The numbers an app can read and change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// The screen's brightness when it is on, in percent.
    Brightness,
    DimAfterS,
    OffAfterS,
    LowAfterS,
    DimPercent,
}

struct Spec {
    name: &'static str,
    default: u32,
    min: u32,
    max: u32,
}

const D: IdleConfig = IdleConfig::DEFAULT;

impl Key {
    pub const ALL: [Key; 5] = [
        Key::Brightness,
        Key::DimAfterS,
        Key::OffAfterS,
        Key::LowAfterS,
        Key::DimPercent,
    ];

    fn spec(self) -> Spec {
        // 0 keeps the idle policy's meaning "never". The stored brightness is
        // 10 or more, so a start is never dark.
        let (name, default, min, max) = match self {
            Key::Brightness => ("bright", 100, 10, 100),
            Key::DimAfterS => ("dim_after_s", D.dim_after_s, 0, 86_400),
            Key::OffAfterS => ("off_after_s", D.off_after_s, 0, 86_400),
            Key::LowAfterS => ("low_after_s", D.low_after_s, 0, 3_600),
            Key::DimPercent => ("dim_percent", D.dim_percent, 1, 100),
        };
        Spec {
            name,
            default,
            min,
            max,
        }
    }

    /// The key's name in the store.
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn default_value(self) -> u32 {
        self.spec().default
    }

    /// The value held to the key's range.
    pub fn limit(self, value: u32) -> u32 {
        let spec = self.spec();
        value.clamp(spec.min, spec.max)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// What the start-up of the store found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreState {
    /// The store started.
    Good,
    /// The store had no free page; one erase of the partition fixed it. Every
    /// namespace is empty, the crash record's too.
    ErasedAtStart,
    /// The store's format is from another ESP-IDF version: not erased, not
    /// opened.
    NewerFormat,
    /// No store this boot: no read, no write, no erase.
    Unavailable,
}

impl StoreState {
    pub fn name(self) -> &'static str {
        match self {
            StoreState::Good => "good",
            StoreState::ErasedAtStart => "erased at start",
            StoreState::NewerFormat => "newer format",
            StoreState::Unavailable => "unavailable",
        }
    }

    /// True: the store can be opened.
    pub fn usable(self) -> bool {
        matches!(self, StoreState::Good | StoreState::ErasedAtStart)
    }
}

pub const NOTICE_NEWER: &str =
    "Settings come from a newer firmware. This firmware uses its defaults and saves nothing.";
pub const NOTICE_UNREADABLE: &str = "The settings store could not be read. This firmware uses its defaults and saves nothing. A factory reset clears the store.";
pub const NOTICE_ERASED: &str =
    "The settings store could not be used and was erased. Settings and passwords are reset.";
pub const NOTICE_UNAVAILABLE: &str = "The settings store did not start. Changes are not saved.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreStatus {
    pub state: StoreState,
    /// The `schema` value in the store, if any.
    pub schema_found: Option<u32>,
    /// True: nothing is written (newer schema, newer format, no store).
    pub read_only: bool,
    /// Keys that were limited or had the wrong type at load.
    pub defaults_used: u8,
    /// A write failed since start: a value lives in RAM only.
    pub not_saved: bool,
}

impl StoreStatus {
    /// True: the store holds a `schema` newer than this firmware's.
    pub fn newer_schema(&self) -> bool {
        self.schema_found.is_some_and(|schema| schema > SCHEMA)
    }

    /// The text the screen shows at start, if any.
    pub fn notice(&self) -> Option<&'static str> {
        match self.state {
            StoreState::NewerFormat => Some(NOTICE_NEWER),
            StoreState::Unavailable => Some(NOTICE_UNAVAILABLE),
            StoreState::ErasedAtStart => Some(NOTICE_ERASED),
            StoreState::Good if self.newer_schema() => Some(NOTICE_NEWER),
            StoreState::Good if self.read_only => Some(NOTICE_UNREADABLE),
            StoreState::Good => None,
        }
    }
}

/// The two secrets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretId {
    HotspotPassword,
    AdminSecret,
}

impl SecretId {
    pub const ALL: [SecretId; 2] = [SecretId::HotspotPassword, SecretId::AdminSecret];

    /// The key in `NS_SECRETS`.
    pub fn key(self) -> &'static str {
        match self {
            SecretId::HotspotPassword => "ap_pass",
            SecretId::AdminSecret => "admin",
        }
    }

    /// The name in log lines.
    pub fn name(self) -> &'static str {
        match self {
            SecretId::HotspotPassword => "hotspot-password",
            SecretId::AdminSecret => "admin-secret",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A secret's text. It has no `Display`, its `Debug` gives only the length,
/// and its bytes are cleared when it is dropped. `expose` is called only
/// where the value is handed to the store or to its user.
pub struct Secret(String);

impl Secret {
    /// None: the text is empty or longer than `SECRET_MAX` bytes.
    pub fn new(text: &str) -> Option<Self> {
        (!text.is_empty() && text.len() <= SECRET_MAX).then(|| Secret(String::from(text)))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Clone for Secret {
    fn clone(&self) -> Self {
        Secret(self.0.clone())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({} bytes)", self.0.len())
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // Safety: zeros are valid UTF-8.
        unsafe { self.0.as_mut_vec() }.fill(0);
    }
}

/// No variant carries a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretError {
    /// The stored value has another type or is too long.
    Unreadable,
    TooLong,
    /// The write did not finish in time or failed.
    NotSaved,
    /// No store this boot, or a store from a newer firmware.
    Unavailable,
}

/// The small secret interface. A later encrypted version changes only the
/// type behind it.
pub trait SecretStore {
    /// From RAM: no flash call.
    fn get(&self, id: SecretId) -> Result<Option<Secret>, SecretError>;
    /// Final when it returns Ok. The RAM copy changes only after the write.
    fn set(&self, id: SecretId, value: &Secret) -> Result<(), SecretError>;
}

/// Both secrets, as a store holds them: an unreadable one is None.
pub fn read_secrets(store: &dyn KvStore) -> [Option<Secret>; 2] {
    SecretId::ALL.map(|id| read_secret(store, id).ok().flatten())
}

/// Read one secret with its type and length checked.
pub fn read_secret<S: KvStore + ?Sized>(
    store: &S,
    id: SecretId,
) -> Result<Option<Secret>, SecretError> {
    let unreadable = || {
        log::warn!(target: "settings", "secret {} unreadable", id.name());
        SecretError::Unreadable
    };
    match store.kind(id.key()) {
        Ok(None) => Ok(None),
        Ok(Some(Kind::Str)) => match store.raw_str(id.key()) {
            Ok(Some(text)) => {
                // Moved, not copied: the secret's own drop clears the bytes.
                let text = Secret(text);
                if text.is_empty() || text.len() > SECRET_MAX {
                    Err(unreadable())
                } else {
                    Ok(Some(text))
                }
            }
            Ok(None) => Ok(None),
            Err(_) => Err(unreadable()),
        },
        Ok(Some(_)) => Err(unreadable()),
        Err(KvError::Unavailable) => Err(SecretError::Unavailable),
        Err(_) => Err(unreadable()),
    }
}

/// One write of a batch.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    U32(&'static str, u32),
    Str(&'static str, String),
    Remove(&'static str),
}

impl Write {
    fn key(&self) -> &'static str {
        match self {
            Write::U32(key, _) | Write::Str(key, _) | Write::Remove(key) => key,
        }
    }
}

/// A step of the schema from one version to the next. A step only adds keys
/// and is safe to run twice.
pub struct Step {
    /// The version the step starts from.
    pub from: u32,
    /// Keys the step adds, with their values.
    pub adds: &'static [(&'static str, u32)],
}

/// The steps of this firmware. None exist at version 1.
pub const STEPS: &[Step] = &[];

/// Writes that go to the store together.
#[derive(Debug, Default)]
pub struct Batch {
    /// For `NS_SETTINGS`, in order; `schema` is the last one when it is in.
    pub settings: Vec<Write>,
    /// One secret: Some(value) sets it, None removes it.
    pub secret: Option<(SecretId, Option<Secret>)>,
    /// Erase `NS_SETTINGS` and `NS_SECRETS` (never `NS_CRASH`).
    pub factory_reset: bool,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.settings.is_empty() && self.secret.is_none() && !self.factory_reset
    }

    /// True: the batch may be written to a store in this state. A store from
    /// a newer firmware takes only the owner's factory reset.
    pub fn allowed(&self, read_only: bool) -> bool {
        !read_only || self.factory_reset
    }

    /// A factory reset.
    pub fn factory_reset() -> Self {
        Batch {
            factory_reset: true,
            ..Batch::default()
        }
    }

    /// One secret to set or remove.
    pub fn secret(id: SecretId, value: Option<Secret>) -> Self {
        Batch {
            secret: Some((id, value)),
            ..Batch::default()
        }
    }

    /// Write the batch. Stops at the first failed write of `NS_SETTINGS`, so
    /// `schema`, the last one, is never written after a failed key.
    pub fn apply(self, settings: &mut dyn KvStore, secrets: &mut dyn KvStore) -> WriteReport {
        let mut report = WriteReport::default();
        let mut note = |key: &'static str, result: Result<(), KvError>| match result {
            Ok(()) => {
                report.writes += 1;
                true
            }
            Err(err) => {
                report.failed.push((key, err));
                false
            }
        };
        if self.factory_reset {
            // The secrets first: a reset cut between the two erases leaves
            // settings, never a password the owner meant to erase.
            note(NS_SECRETS, secrets.erase_all());
            note(NS_SETTINGS, settings.erase_all());
            report.factory_reset = true;
            return report;
        }
        let mut writes = self.settings.iter();
        for write in writes.by_ref() {
            let result = match write {
                Write::U32(key, value) => settings.set_u32(key, *value),
                Write::Str(key, value) => settings.set_str(key, value),
                Write::Remove(key) => settings.remove(key).map(|_| ()),
            };
            if !note(write.key(), result) {
                break;
            }
        }
        let skipped: Vec<&'static str> = writes.map(Write::key).collect();
        if let Some((id, value)) = &self.secret {
            let result = match value {
                Some(secret) => secrets.set_str(id.key(), secret.expose()),
                None => secrets.remove(id.key()).map(|_| ()),
            };
            note(id.key(), result);
        }
        report.skipped = skipped;
        report
    }
}

/// What a batch did: key names, never values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteReport {
    pub writes: u32,
    pub failed: Vec<(&'static str, KvError)>,
    /// Keys not tried, because an earlier write of the batch failed.
    pub skipped: Vec<&'static str>,
    pub factory_reset: bool,
}

impl WriteReport {
    pub fn ok(&self) -> bool {
        self.failed.is_empty()
    }

    /// A report of one write that did not reach the store.
    pub fn unavailable(key: &'static str) -> Self {
        WriteReport {
            failed: alloc::vec![(key, KvError::Unavailable)],
            ..Default::default()
        }
    }
}

/// Where a batch goes. Host and simulator: applied at once. Board: a queue to
/// the writer thread.
pub trait SettingsSink {
    fn send(&mut self, batch: Batch);
    /// The report of a batch that finished, oldest first.
    fn poll(&mut self) -> Option<WriteReport>;
    /// Wait up to `wait_ms` for every sent batch. True: nothing is waiting.
    fn drain(&mut self, wait_ms: u32) -> bool;
    /// Log the store's entry counts (board only).
    fn log_stats(&mut self) {}
}

/// A sink with no store: every batch is reported as not saved.
#[derive(Default)]
pub struct NoSink {
    reports: VecDeque<WriteReport>,
}

impl SettingsSink for NoSink {
    fn send(&mut self, batch: Batch) {
        let mut report = WriteReport::default();
        for write in &batch.settings {
            report.failed.push((write.key(), KvError::Unavailable));
        }
        if let Some((id, _)) = &batch.secret {
            report.failed.push((id.key(), KvError::Unavailable));
        }
        if batch.factory_reset {
            report.failed.push((NS_SETTINGS, KvError::Unavailable));
        }
        self.reports.push_back(report);
    }

    fn poll(&mut self) -> Option<WriteReport> {
        self.reports.pop_front()
    }

    fn drain(&mut self, _wait_ms: u32) -> bool {
        true
    }
}

/// A sink that applies each batch at once, to two namespaces.
pub struct InlineSink<S: KvStore> {
    pub settings: S,
    pub secrets: S,
    reports: VecDeque<WriteReport>,
}

impl<S: KvStore> InlineSink<S> {
    pub fn new(settings: S, secrets: S) -> Self {
        InlineSink {
            settings,
            secrets,
            reports: VecDeque::new(),
        }
    }
}

impl<S: KvStore> SettingsSink for InlineSink<S> {
    fn send(&mut self, batch: Batch) {
        let report = batch.apply(&mut self.settings, &mut self.secrets);
        self.reports.push_back(report);
    }

    fn poll(&mut self) -> Option<WriteReport> {
        self.reports.pop_front()
    }

    fn drain(&mut self, _wait_ms: u32) -> bool {
        true
    }
}

/// Where the start brightness came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrightnessFrom {
    Stored,
    DeepSleep,
    Default,
}

impl BrightnessFrom {
    pub fn name(self) -> &'static str {
        match self {
            BrightnessFrom::Stored => "stored",
            BrightnessFrom::DeepSleep => "deep sleep",
            BrightnessFrom::Default => "default",
        }
    }
}

/// The logic. Holds every value in RAM; reads the store once.
pub struct Settings {
    values: [u32; 5],
    stored: [bool; 5],
    changed: [bool; 5],
    ap_name: Option<String>,
    ap_changed: bool,
    first_change_us: Option<i64>,
    last_change_us: i64,
    status: StoreStatus,
    /// `schema` (and the steps) must be written once the run is healthy.
    schema_due: bool,
    healthy: bool,
    told_read_only: bool,
    steps: &'static [Step],
}

impl Settings {
    /// Read the store once. `store` None: no handle this boot.
    pub fn load(store: Option<&dyn KvStore>, state: StoreState) -> Self {
        Self::load_with_steps(store, state, STEPS)
    }

    pub fn load_with_steps(
        store: Option<&dyn KvStore>,
        state: StoreState,
        steps: &'static [Step],
    ) -> Self {
        let mut settings = Settings {
            values: Key::ALL.map(Key::default_value),
            stored: [false; 5],
            changed: [false; 5],
            ap_name: None,
            ap_changed: false,
            first_change_us: None,
            last_change_us: 0,
            status: StoreStatus {
                state,
                schema_found: None,
                read_only: true,
                defaults_used: 0,
                not_saved: false,
            },
            schema_due: false,
            healthy: false,
            told_read_only: false,
            steps,
        };
        let Some(store) = store.filter(|_| state.usable()) else {
            return settings;
        };
        let schema = match store.get_u32(KEY_SCHEMA) {
            Ok(schema) => schema,
            Err(err) => {
                log::warn!(target: "settings", "{KEY_SCHEMA} unreadable ({}), defaults used and nothing saved", err.name());
                return settings;
            }
        };
        settings.status.schema_found = schema;
        if let Some(schema) = schema.filter(|&schema| schema > SCHEMA) {
            log::warn!(target: "settings", "schema {schema} is newer than this firmware's {SCHEMA}: defaults used, nothing saved");
            return settings;
        }
        settings.status.read_only = false;
        settings.schema_due = schema != Some(SCHEMA);
        for key in Key::ALL {
            let i = key.index();
            match store.get_u32(key.name()) {
                Ok(Some(value)) => {
                    let limited = key.limit(value);
                    if limited != value {
                        log::warn!(target: "settings", "{} out of range, limited", key.name());
                        settings.status.defaults_used += 1;
                    }
                    settings.values[i] = limited;
                    settings.stored[i] = true;
                }
                Ok(None) => {}
                Err(KvError::WrongType) => {
                    log::warn!(target: "settings", "{} has the wrong type, default used", key.name());
                    settings.status.defaults_used += 1;
                }
                Err(err) => {
                    log::warn!(target: "settings", "{} unreadable ({}), default used", key.name(), err.name());
                    settings.status.defaults_used += 1;
                }
            }
        }
        match store.get_str(KEY_AP_NAME) {
            Ok(Some(name)) if name.len() <= AP_NAME_MAX => settings.ap_name = Some(name),
            Ok(Some(_)) => log::warn!(target: "settings", "{KEY_AP_NAME} too long, not used"),
            Ok(None) => {}
            Err(err) => {
                log::warn!(target: "settings", "{KEY_AP_NAME} unreadable ({}), not used", err.name())
            }
        }
        settings
    }

    pub fn status(&self) -> StoreStatus {
        self.status
    }

    pub fn get(&self, key: Key) -> u32 {
        self.values[key.index()]
    }

    /// Change a value in RAM. It is saved later by the rules of this module.
    /// Returns the value held to the key's range.
    pub fn set(&mut self, key: Key, value: u32, now_us: i64) -> u32 {
        let value = key.limit(value);
        let i = key.index();
        if self.values[i] != value {
            self.values[i] = value;
            self.changed[i] = true;
            self.mark_change(now_us);
        }
        value
    }

    pub fn hotspot_name(&self) -> Option<String> {
        self.ap_name.clone()
    }

    /// False: the name is longer than `AP_NAME_MAX` bytes.
    pub fn set_hotspot_name(&mut self, name: &str, now_us: i64) -> bool {
        if name.len() > AP_NAME_MAX {
            return false;
        }
        if self.ap_name.as_deref() != Some(name) {
            self.ap_name = Some(String::from(name));
            self.ap_changed = true;
            self.mark_change(now_us);
        }
        true
    }

    fn mark_change(&mut self, now_us: i64) {
        if self.status.read_only {
            if !self.told_read_only {
                self.told_read_only = true;
                if self.status.newer_schema() {
                    log::warn!(target: "settings", "not saved, store is from a newer firmware");
                } else if self.status.state.usable() {
                    log::warn!(target: "settings", "not saved, store could not be read");
                } else {
                    log::warn!(target: "settings", "not saved, no store this boot");
                }
            }
            return;
        }
        self.first_change_us.get_or_insert(now_us);
        self.last_change_us = now_us;
    }

    /// The idle times from the settings.
    pub fn idle_config(&self) -> IdleConfig {
        IdleConfig {
            dim_after_s: self.get(Key::DimAfterS),
            off_after_s: self.get(Key::OffAfterS),
            low_after_s: self.get(Key::LowAfterS),
            dim_percent: self.get(Key::DimPercent),
        }
    }

    /// The brightness at start: the deep sleep's kept value when there is
    /// one, else the stored one.
    pub fn start_brightness(&self, deep_sleep_kept: Option<u32>) -> (u32, BrightnessFrom) {
        match deep_sleep_kept {
            Some(kept) => (kept, BrightnessFrom::DeepSleep),
            None if self.stored[Key::Brightness.index()] => {
                (self.get(Key::Brightness), BrightnessFrom::Stored)
            }
            None => (self.get(Key::Brightness), BrightnessFrom::Default),
        }
    }

    /// The run is healthy: `schema` and the steps may now be written.
    pub fn healthy(&mut self) {
        self.healthy = true;
    }

    fn unsaved(&self) -> bool {
        self.changed.iter().any(|&c| c) || self.ap_changed
    }

    /// A batch when the rules say write: the screen is off, and no value
    /// changed for `REST_US`, or the first change is `MAX_WAIT_US` old. Also
    /// the `schema` write once the run is healthy and the screen is off.
    pub fn due(&mut self, now_us: i64, screen_on: bool) -> Option<Batch> {
        if self.status.read_only || screen_on {
            return None;
        }
        let rested = self.unsaved()
            && (now_us - self.last_change_us >= REST_US
                || self
                    .first_change_us
                    .is_some_and(|first| now_us - first >= MAX_WAIT_US));
        if rested || (self.healthy && self.schema_due) {
            self.take_all()
        } else {
            None
        }
    }

    /// Every unsaved change now, and `schema` if the run is healthy.
    pub fn take_all(&mut self) -> Option<Batch> {
        if self.status.read_only {
            return None;
        }
        let mut batch = Batch::default();
        for key in Key::ALL {
            let i = key.index();
            if core::mem::take(&mut self.changed[i]) {
                batch.settings.push(Write::U32(key.name(), self.values[i]));
            }
        }
        if core::mem::take(&mut self.ap_changed) {
            batch.settings.push(match &self.ap_name {
                Some(name) => Write::Str(KEY_AP_NAME, name.clone()),
                None => Write::Remove(KEY_AP_NAME),
            });
        }
        self.first_change_us = None;
        if self.healthy && self.schema_due {
            self.schema_due = false;
            let from = self.status.schema_found.unwrap_or(SCHEMA);
            for step in self
                .steps
                .iter()
                .filter(|step| (from..SCHEMA).contains(&step.from))
            {
                for &(key, value) in step.adds {
                    batch.settings.push(Write::U32(key, value));
                }
            }
            batch.settings.push(Write::U32(KEY_SCHEMA, SCHEMA));
        }
        (!batch.is_empty()).then_some(batch)
    }

    /// Drop every unsaved change and the `schema` write (before a factory
    /// reset, so the next start is a first start).
    pub fn discard(&mut self) {
        self.schema_due = false;
        self.changed = [false; 5];
        self.ap_changed = false;
        self.first_change_us = None;
    }

    /// Read what a batch did. A failed write keeps its value in RAM.
    /// Take a write report. A setting that failed or was not tried is marked
    /// changed again, so the next write (a change, `save_now`, a sleep or a
    /// restart) tries it again. The rest timer is not started again: a full
    /// store would otherwise be written in a loop.
    pub fn report(&mut self, report: &WriteReport) {
        let failed = report.failed.iter().map(|&(key, _)| key);
        for key in failed.chain(report.skipped.iter().copied()) {
            if let Some(k) = Key::ALL.iter().find(|k| k.name() == key) {
                self.changed[k.index()] = true;
            } else if key == KEY_AP_NAME {
                self.ap_changed = true;
            } else if key == KEY_SCHEMA {
                self.schema_due = true;
            }
        }
        for &(key, err) in &report.failed {
            self.status.not_saved = true;
            match err {
                KvError::Full => log::warn!(target: "settings", "store full, {key} not saved"),
                _ => {
                    log::warn!(target: "settings", "write failed ({}), {key} not saved", err.name())
                }
            }
        }
    }

    /// The line the shell logs at start.
    pub fn start_line(&self, brightness: (u32, BrightnessFrom)) -> String {
        let config = self.idle_config();
        alloc::format!(
            "start: brightness {} ({}), dim {} s, off {} s, low {} s, state {}, schema {}{}",
            brightness.0,
            brightness.1.name(),
            config.dim_after_s,
            config.off_after_s,
            config.low_after_s,
            self.status.state.name(),
            self.status.schema_found.unwrap_or(SCHEMA),
            match self.status.schema_found {
                None if self.status.state.usable() && !self.status.read_only => " (first start)",
                None if self.status.state.usable() => " (store unreadable)",
                None => " (no store)",
                Some(_) => "",
            }
        )
    }
}

/// What an app gets, through `Base::settings()`. Main task only.
pub trait SettingsApi {
    fn get(&self, key: Key) -> u32;
    /// Returns the limited value. Saved by the rules of this module.
    fn set(&self, key: Key, value: u32) -> u32;
    /// Up to `AP_NAME_MAX` bytes, no default (R3-1, Wi-Fi hotspot, sets it).
    fn hotspot_name(&self) -> Option<String>;
    /// False: too long.
    fn set_hotspot_name(&self, value: &str) -> bool;
    /// Write the changes now, also with the screen on (a page closes). A
    /// change made with the screen on is otherwise written only when the
    /// screen goes off, before a sleep or before a restart. At most one
    /// write a second.
    /// Store the four idle values, each held to its range, and save them at
    /// once. Returns the values as stored.
    fn set_idle_config(&self, config: IdleConfig) -> IdleConfig {
        let config = IdleConfig {
            dim_after_s: self.set(Key::DimAfterS, config.dim_after_s),
            off_after_s: self.set(Key::OffAfterS, config.off_after_s),
            low_after_s: self.set(Key::LowAfterS, config.low_after_s),
            dim_percent: self.set(Key::DimPercent, config.dim_percent),
        };
        self.save_now();
        config
    }
    fn save_now(&self);
    fn status(&self) -> StoreStatus;
    /// The main loop erases the settings and the secrets, then restarts.
    fn request_factory_reset(&self);
}

/// The settings with the requests an app can make. The shell owns it and
/// does the requests in its main loop, outside LVGL's handler.
pub struct SharedSettings {
    pub inner: RefCell<Settings>,
    now_us: fn() -> i64,
    save_now: Cell<bool>,
    factory_reset: Cell<bool>,
}

impl SharedSettings {
    pub fn new(settings: Settings, now_us: fn() -> i64) -> Self {
        SharedSettings {
            inner: RefCell::new(settings),
            now_us,
            save_now: Cell::new(false),
            factory_reset: Cell::new(false),
        }
    }

    /// True once after `save_now`.
    pub fn take_save_now(&self) -> bool {
        self.save_now.take()
    }

    /// True once after `request_factory_reset`.
    pub fn take_factory_reset(&self) -> bool {
        self.factory_reset.take()
    }
}

impl SettingsApi for SharedSettings {
    fn get(&self, key: Key) -> u32 {
        self.inner.borrow().get(key)
    }

    fn set(&self, key: Key, value: u32) -> u32 {
        // A set from inside a flush (an app's callback) is skipped, not a
        // double borrow: this build aborts on a panic.
        match self.inner.try_borrow_mut() {
            Ok(mut inner) => inner.set(key, value, (self.now_us)()),
            Err(_) => {
                log::warn!(target: "settings", "{} not changed: the store is busy", key.name());
                key.limit(value)
            }
        }
    }

    fn hotspot_name(&self) -> Option<String> {
        self.inner.borrow().hotspot_name()
    }

    fn set_hotspot_name(&self, value: &str) -> bool {
        self.inner
            .borrow_mut()
            .set_hotspot_name(value, (self.now_us)())
    }

    fn save_now(&self) {
        self.save_now.set(true);
    }

    fn status(&self) -> StoreStatus {
        self.inner.borrow().status()
    }

    fn request_factory_reset(&self) {
        self.factory_reset.set(true);
    }
}

/// A secret store over one `KvStore`, written at once. The simulator and the
/// host tests use it; the board has its own, with a writer thread.
pub struct LocalSecrets<S: KvStore> {
    store: RefCell<S>,
    ram: RefCell<[Option<Secret>; 2]>,
    readable: bool,
}

impl<S: KvStore> LocalSecrets<S> {
    /// `readable` false: the store is from a newer firmware or absent.
    pub fn new(store: S, readable: bool) -> Self {
        let ram = if readable {
            read_secrets(&store)
        } else {
            [None, None]
        };
        LocalSecrets {
            store: RefCell::new(store),
            ram: RefCell::new(ram),
            readable,
        }
    }
}

impl<S: KvStore> SecretStore for LocalSecrets<S> {
    fn get(&self, id: SecretId) -> Result<Option<Secret>, SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        Ok(self.ram.borrow()[id.index()].clone())
    }

    fn set(&self, id: SecretId, value: &Secret) -> Result<(), SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        if value.len() > SECRET_MAX {
            return Err(SecretError::TooLong);
        }
        self.store
            .borrow_mut()
            .set_str(id.key(), value.expose())
            .map_err(|_| SecretError::NotSaved)?;
        self.ram.borrow_mut()[id.index()] = Some(value.clone());
        Ok(())
    }
}

/// The parts of the store the shell runs with.
pub struct StoreParts {
    pub settings: Settings,
    pub sink: Box<dyn SettingsSink>,
    pub secrets: alloc::sync::Arc<dyn SecretStore>,
}

/// The most sets one boot of a test may make.
pub const MAX_SETS: u32 = 5_000;

/// Counts the sets of one boot and refuses the ones past the limit.
pub struct WriteLimit {
    sets: AtomicU32,
    max: u32,
}

impl WriteLimit {
    pub const fn new(max: u32) -> Self {
        WriteLimit {
            sets: AtomicU32::new(0),
            max,
        }
    }

    /// True: the caller may make one more set, and it is counted. False: the
    /// limit is reached, and nothing is counted.
    pub fn take(&self) -> bool {
        let mut n = self.sets.load(Ordering::Relaxed);
        while n < self.max {
            match self
                .sets
                .compare_exchange_weak(n, n + 1, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => return true,
                Err(now) => n = now,
            }
        }
        false
    }

    /// The sets made so far.
    pub fn count(&self) -> u32 {
        self.sets.load(Ordering::Relaxed)
    }
}

/// The one limit of a test boot. The board's store counts every set,
/// removal and erase against it in the settings and fault test builds.
pub static LIMIT: WriteLimit = WriteLimit::new(MAX_SETS);

#[cfg(test)]
mod tests;
