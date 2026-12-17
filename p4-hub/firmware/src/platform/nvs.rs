//! The settings store on the board: the start-up of ESP-IDF's key-value store
//! (NVS), one namespace as a `KvStore`, the writer thread, the sink and the
//! secret store. The rules are in `p4_hub_base::settings`.
//!
//! Every NVS call, read or write, runs in one of two places: the main task
//! before the main loop (`start`, `load_settings`, and the crash record's own
//! work through `open`), or the thread `settings-writer`, whose stack is in
//! internal RAM. A flash call turns the flash cache off, and ESP-IDF stops the
//! board if the calling thread's stack is in PSRAM then.

use core::marker::PhantomData;
use core::ptr;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDataType, NvsDefault};
use esp_idf_svc::sys::*;
use p4_hub_base::settings::{
    Batch, Kind, KvError, KvStore, NS_CRASH, NS_SECRETS, NS_SETTINGS, NoSink, Secret, SecretError,
    SecretId, SecretStore, Settings, SettingsSink, StoreParts, StoreState, WriteReport,
    read_secrets,
};

use super::{bringup::err_name, now_us, power};

/// The guard word's value while the start-up runs.
const GUARD_MAGIC: u32 = 0x4E56_5354;
/// The writer's stack, in internal RAM. Spike S4 (the budget) reached 1,968
/// bytes free of 4 KB with plain sets; the final writer also builds reports.
const WRITER_STACK: usize = 6 * 1024;

/// The store, as the start-up left it.
pub struct NvsHome {
    state: StoreState,
    part: Option<EspDefaultNvsPartition>,
    /// Boots since power-on, for the test hooks.
    #[allow(dead_code)]
    boots: u32,
    /// Set when `load_settings` returns: from then on, only the writer
    /// reaches NVS.
    loaded: AtomicBool,
    /// Set when the store holds a `schema` newer than this firmware's.
    newer_schema: AtomicBool,
}

static HOME: OnceLock<NvsHome> = OnceLock::new();

/// The store after `start`, None before. For R2-6 (crash record).
#[allow(dead_code)]
pub fn home() -> Option<&'static NvsHome> {
    HOME.get()
}

/// Start the store, once, on the main task. Never panics; it erases the
/// partition only on `NO_FREE_PAGES`, the one allowed erase.
pub fn start(last_reset_abnormal: bool, boots: u32) -> &'static NvsHome {
    let t0 = now_us();
    let guard = power::nvs_guard();
    let (state, part) = if guard == GUARD_MAGIC && last_reset_abnormal {
        power::set_nvs_guard(0);
        log::warn!(target: "nvs", "start: the last start did not finish, store skipped");
        (StoreState::Unavailable, None)
    } else {
        power::set_nvs_guard(GUARD_MAGIC);
        take(boots)
    };
    log::info!(target: "nvs", "start: {} in {} ms", state.name(), (now_us() - t0) / 1000);
    if part.is_some() {
        log_stats();
    }
    HOME.get_or_init(|| NvsHome {
        state,
        part,
        boots,
        loaded: AtomicBool::new(false),
        newer_schema: AtomicBool::new(false),
    })
}

/// The start-up call, or this build's fault in its place.
fn take_result(boots: u32) -> Result<EspDefaultNvsPartition, esp_err_t> {
    #[cfg(feature = "fault-test")]
    {
        use p4_hub_base::fault_test::{FAULT, NvsStart, nvs_start};
        match nvs_start(FAULT, boots) {
            NvsStart::Real => {}
            NvsStart::NoFreePages => return Err(ESP_ERR_NVS_NO_FREE_PAGES),
            NvsStart::NoMem => return Err(ESP_ERR_NO_MEM),
            NvsStart::NewVersion => return Err(ESP_ERR_NVS_NEW_VERSION_FOUND),
            NvsStart::Hang => {
                log::warn!(target: "fault", "nvs-start-hang: spinning inside the store's start-up");
                loop {
                    core::hint::spin_loop();
                }
            }
        }
    }
    let _ = boots;
    EspDefaultNvsPartition::take_with(false).map_err(|err| err.code())
}

fn take(boots: u32) -> (StoreState, Option<EspDefaultNvsPartition>) {
    match take_result(boots) {
        Ok(part) => (StoreState::Good, Some(part)),
        Err(ESP_ERR_NVS_NO_FREE_PAGES) => {
            log::warn!(target: "nvs", "start: no free pages, partition erased, settings, secrets and the crash record are reset");
            let err = unsafe { nvs_flash_erase() };
            if err != ESP_OK {
                log::error!(target: "nvs", "start: erase failed ({}), store not used this boot", err_name(err));
                return (StoreState::Unavailable, None);
            }
            // A failed take leaves the wrapper's "taken" flag clear (fact V12).
            match EspDefaultNvsPartition::take_with(false) {
                Ok(part) => (StoreState::ErasedAtStart, Some(part)),
                Err(err) => {
                    log::error!(target: "nvs", "start: failed after the erase ({}), store not used this boot", err_name(err.code()));
                    (StoreState::Unavailable, None)
                }
            }
        }
        Err(ESP_ERR_NVS_NEW_VERSION_FOUND) => {
            log::warn!(target: "nvs", "start: store format is from another ESP-IDF, not used");
            (StoreState::NewerFormat, None)
        }
        Err(err) => {
            log::warn!(target: "nvs", "start: failed ({}), store not used this boot", err_name(err));
            (StoreState::Unavailable, None)
        }
    }
}

/// The `nvs: stats:` line. NVS keeps these counts in RAM.
fn log_stats() {
    let mut st: nvs_stats_t = unsafe { core::mem::zeroed() };
    let err = unsafe { nvs_get_stats(ptr::null(), &mut st) };
    if err == ESP_OK {
        log::info!(
            target: "nvs",
            "stats: used={} free={} available={} total={} namespaces={}",
            st.used_entries, st.free_entries, st.available_entries, st.total_entries, st.namespace_count
        );
    } else {
        log::warn!(target: "nvs", "stats: failed ({})", err_name(err));
    }
}

impl NvsHome {
    /// For R2-6 (crash record), which records `ErasedAtStart` in its boot.
    #[allow(dead_code)]
    pub fn state(&self) -> StoreState {
        self.state
    }

    /// The crash record's namespace (R2-6, crash record), on the main task,
    /// before `load_settings` returns. None after that, with no store, or for
    /// any other namespace.
    #[allow(dead_code)]
    pub fn open(&self, namespace: &str) -> Option<NvsNamespace> {
        if namespace != NS_CRASH || self.loaded.load(Ordering::Relaxed) {
            return None;
        }
        self.open_rw(namespace)
    }

    #[allow(dead_code)]
    fn open_rw(&self, namespace: &str) -> Option<NvsNamespace> {
        NvsNamespace::open(self.part.as_ref()?.clone(), namespace, true)
    }

    /// The partition for the Wi-Fi code (R3-1, Wi-Fi hotspot). None unless the
    /// store is good and not from a newer firmware. Its user takes over the
    /// rule of this module: no NVS call from a thread whose stack is in PSRAM.
    #[allow(dead_code)]
    pub fn partition(&self) -> Option<EspDefaultNvsPartition> {
        (self.state == StoreState::Good && !self.newer_schema.load(Ordering::Relaxed))
            .then(|| self.part.clone())
            .flatten()
    }

    /// Read the settings and the secrets once, start the writer, and clear
    /// the start guard. On the main task, once.
    pub fn load_settings(&self) -> StoreParts {
        #[cfg(feature = "fault-test")]
        self.store_bad_settings();
        #[cfg(feature = "settings-test")]
        self.test_hook();
        // Ok(None): the namespace does not exist yet (a read-only open does
        // not make it). Err: it could not be opened, so nothing is saved.
        let read = |namespace| match self.part.clone().filter(|_| self.state.usable()) {
            Some(part) => NvsNamespace::try_open(part, namespace, false),
            None => Err(ESP_ERR_INVALID_STATE),
        };
        let (hub, hubsec) = (read(NS_SETTINGS), read(NS_SECRETS));
        let empty = Empty;
        let hub_store: Option<&dyn KvStore> = match &hub {
            Ok(Some(hub)) => Some(hub as &dyn KvStore),
            Ok(None) => Some(&empty),
            Err(_) => None,
        };
        let settings = Settings::load(hub_store, self.state);
        let status = settings.status();
        self.newer_schema
            .store(status.newer_schema(), Ordering::Relaxed);
        let readable = self.state.usable() && !status.read_only && hubsec.is_ok();
        let ram = match &hubsec {
            Ok(Some(hubsec)) if readable => read_secrets(hubsec),
            _ => [None, None],
        };
        drop((hub, hubsec));
        let ram = Arc::new(Mutex::new(ram));
        let writer = match self.part.clone().filter(|_| self.state.usable()) {
            Some(part) => Writer::spawn(part, status.read_only, ram.clone()),
            None => {
                log::info!(target: "settings", "no writer: store {} this boot", self.state.name());
                None
            }
        };
        let jobs = writer.as_ref().map(|sink| sink.jobs.clone());
        let sink: Box<dyn SettingsSink> = match writer {
            Some(sink) => Box::new(sink),
            None => Box::new(NoSink::default()),
        };
        let secrets = Arc::new(EspSecrets {
            ram,
            jobs,
            readable,
        });
        self.loaded.store(true, Ordering::Relaxed);
        power::set_nvs_guard(0);
        StoreParts {
            settings,
            sink,
            secrets,
        }
    }

    /// The faults `settings-bad` and `settings-newer`: store their values on
    /// boot 1 after a power-on, before the load.
    #[cfg(feature = "fault-test")]
    fn store_bad_settings(&self) {
        use p4_hub_base::fault_test::{FAULT, Fault, bad_settings};
        use p4_hub_base::settings::SCHEMA;
        let Some(fault) = bad_settings(FAULT, self.boots) else {
            return;
        };
        let (Some(mut hub), Some(mut hubsec)) =
            (self.open_rw(NS_SETTINGS), self.open_rw(NS_SECRETS))
        else {
            return;
        };
        let results = match fault {
            Fault::SettingsBad => [
                hub.set_u32("bright", 5000),
                hub.set_str("dim_after_s", "45"),
                hubsec.set_u32(SecretId::HotspotPassword.key(), 1234),
            ],
            _ => [
                hub.set_u32("bright", 40),
                hub.set_u32("schema", SCHEMA + 1),
                Ok(()),
            ],
        };
        log::info!(target: "fault", "{fault:?}: bad values stored: {results:?}");
    }

    /// The scripted test's own NVS work, on the main task before the load:
    /// test namespaces of earlier runs go, the crash probe is written on
    /// boot 2 and checked and removed on boot 5, and the runs `loop` and
    /// `full-time` run here. Every write counts against the limit.
    #[cfg(feature = "settings-test")]
    fn test_hook(&self) {
        use p4_hub_base::settings_test::RUN;
        if !self.state.usable() {
            return;
        }
        // `spike` is phase 1's namespace; `loop` stays after run `loop`.
        let keep_loop = RUN == "loop";
        for (namespace, key) in [("spike", "loop"), ("loop", "started")] {
            if namespace == "loop" && keep_loop {
                continue;
            }
            if self.read_only_has(namespace, key) {
                let result = self.open_rw(namespace).map(|mut ns| ns.erase_all());
                log::info!(target: "settings-test", "namespace {namespace} erased: {result:?}");
            }
        }
        match RUN {
            "script" => match self.boots {
                2 => {
                    let result = self
                        .open_rw(NS_CRASH)
                        .map(|mut crash| crash.set_u32("probe", PROBE));
                    log::info!(target: "settings-test", "crash probe written: {result:?}");
                }
                5 => {
                    let found = self.read_only(NS_CRASH).map(|crash| crash.get_u32("probe"));
                    let intact = matches!(found, Some(Ok(Some(PROBE))));
                    log::info!(target: "settings-test", "crash probe {}", if intact { "intact" } else { "missing" });
                    if intact {
                        let result = self
                            .open_rw(NS_CRASH)
                            .map(|mut crash| crash.remove("probe"));
                        log::info!(target: "settings-test", "crash probe removed: {result:?}");
                    }
                }
                _ => {}
            },
            "loop" => self.reset_in_a_write(),
            "full-time" => self.full_time(),
            _ => {}
        }
    }

    #[cfg(feature = "settings-test")]
    fn read_only(&self, namespace: &str) -> Option<NvsNamespace> {
        NvsNamespace::open(self.part.as_ref()?.clone(), namespace, false)
    }

    /// True: the namespace exists and holds `key`. Opens nothing read-write.
    #[cfg(feature = "settings-test")]
    fn read_only_has(&self, namespace: &str, key: &str) -> bool {
        self.read_only(namespace)
            .is_some_and(|ns| ns.kind(key).ok().flatten().is_some())
    }

    /// Run S5b (a reset in a write): alternate a number, a string and a blob
    /// between two known values until the limit or 10 s of uptime. The Mac
    /// resets the chip inside the window. A missing value after the first
    /// write counts as not valid.
    #[cfg(feature = "settings-test")]
    fn reset_in_a_write(&self) {
        use p4_hub_base::settings::{LIMIT, MAX_SETS};
        use p4_hub_base::settings_test::LOOP_END_US;
        let Some(mut ns) = self.open_rw("loop") else {
            return;
        };
        const A: (u32, &str, [u8; 40]) = (
            0xA5A5_A5A5,
            "value-a-0123456789-0123456789-0123456789",
            [0xA5; 40],
        );
        const B: (u32, &str, [u8; 40]) = (
            0x5A5A_5A5A,
            "value-b-9876543210-9876543210-9876543210",
            [0x5A; 40],
        );
        let number = ns.get_u32("n");
        let text = ns.get_str("s").map(|t| t.unwrap_or_default());
        let blob = ns.get_blob("b").map(|b| b.unwrap_or_default());
        let first = ns.get_u32("started") != Ok(Some(1));
        let valid = |a: bool, b: bool, none: bool| a || b || (first && none);
        let ok = [
            valid(
                number == Ok(Some(A.0)),
                number == Ok(Some(B.0)),
                number == Ok(None),
            ),
            valid(
                text.as_deref() == Ok(A.1),
                text.as_deref() == Ok(B.1),
                text.as_deref() == Ok(""),
            ),
            valid(
                blob.as_deref() == Ok(&A.2[..]),
                blob.as_deref() == Ok(&B.2[..]),
                blob.as_deref() == Ok(&[][..]),
            ),
        ];
        let name = |ok: bool| if ok { "valid" } else { "not valid" };
        log::info!(
            target: "settings-test",
            "loop: start state {}, number {}, string {}, blob {} ({})",
            self.state.name(),
            name(ok[0]),
            name(ok[1]),
            name(ok[2]),
            name(ok.iter().all(|&ok| ok))
        );
        let mut errors = 0u32;
        if first && ns.set_u32("started", 1).is_err() {
            errors += 1;
        }
        let mut i = 0u32;
        while now_us() < LOOP_END_US && LIMIT.count() < MAX_SETS {
            let v = if i % 2 == 0 { &A } else { &B };
            let result = match i % 3 {
                0 => ns.set_u32("n", v.0),
                1 => ns.set_str("s", v.1),
                _ => ns.set_blob("b", &v.2),
            };
            errors += u32::from(result.is_err());
            i += 1;
            unsafe { esp_task_wdt_reset() };
        }
        log::info!(target: "settings-test", "loop: stopped after {} sets, {errors} errors", LIMIT.count());
    }

    /// Fill the budget's live entries, then time 300 sets with page
    /// rotations that copy them; then erase the test namespace.
    #[cfg(feature = "settings-test")]
    fn full_time(&self) {
        use p4_hub_base::settings::LIMIT;
        let Some(mut ns) = self.open_rw("fulltime") else {
            return;
        };
        let mut errors = u32::from(ns.set_blob("blob", &[0x5au8; 512]).is_err());
        for i in 0..191u32 {
            unsafe { esp_task_wdt_reset() };
            errors += u32::from(ns.set_u32(&format!("k{i:03}"), i).is_err());
        }
        log_stats();
        let (mut n, mut max, mut sum, mut over) = (0u32, 0i64, 0i64, 0u32);
        while n < 300 {
            unsafe { esp_task_wdt_reset() };
            let t0 = now_us();
            errors += u32::from(ns.set_u32("wt", n).is_err());
            let us = now_us() - t0;
            max = max.max(us);
            sum += us;
            over += u32::from(us > 5_000);
            n += 1;
        }
        log::info!(
            target: "settings-test",
            "full-time: {n} writes, avg {} us, max {max} us, {over} over 5 ms, {errors} errors",
            sum / i64::from(n)
        );
        log::info!(target: "settings-test", "full-time: namespace erased: {:?}", ns.erase_all());
        log_stats();
        log::info!(target: "settings-test", "full-time: stopped after {} sets", LIMIT.count());
    }
}

#[cfg(feature = "settings-test")]
const PROBE: u32 = 0x5052_4F42;

/// A namespace that does not exist yet: every read is empty.
struct Empty;

impl KvStore for Empty {
    fn kind(&self, _: &str) -> Result<Option<Kind>, KvError> {
        Ok(None)
    }
    fn raw_u32(&self, _: &str) -> Result<Option<u32>, KvError> {
        Ok(None)
    }
    fn raw_str(&self, _: &str) -> Result<Option<String>, KvError> {
        Ok(None)
    }
    fn raw_blob(&self, _: &str) -> Result<Option<Vec<u8>>, KvError> {
        Ok(None)
    }
    fn set_u32(&mut self, _: &str, _: u32) -> Result<(), KvError> {
        Err(KvError::Unavailable)
    }
    fn set_str(&mut self, _: &str, _: &str) -> Result<(), KvError> {
        Err(KvError::Unavailable)
    }
    fn set_blob(&mut self, _: &str, _: &[u8]) -> Result<(), KvError> {
        Err(KvError::Unavailable)
    }
    fn remove(&mut self, _: &str) -> Result<bool, KvError> {
        Err(KvError::Unavailable)
    }
    fn erase_all(&mut self) -> Result<(), KvError> {
        Err(KvError::Unavailable)
    }
}

/// One NVS namespace. Not `Send`: a handle stays on the thread that opened it.
pub struct NvsNamespace {
    nvs: EspNvs<NvsDefault>,
    /// The fault `nvs-full`: every write reports no space.
    full: bool,
    _not_send: PhantomData<*const ()>,
}

/// Compile-time check that `NvsNamespace` is not `Send`: with `Send`, both
/// impls below would apply and the call would not compile.
#[allow(dead_code)]
fn nvs_namespace_is_not_send() {
    trait AmbiguousIfSend<A> {
        fn some_item() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
    let _ = <NvsNamespace as AmbiguousIfSend<_>>::some_item;
}

fn kv_err(err: EspError) -> KvError {
    match err.code() {
        ESP_ERR_NVS_NOT_ENOUGH_SPACE => KvError::Full,
        ESP_ERR_NVS_TYPE_MISMATCH => KvError::WrongType,
        code => KvError::Other(code),
    }
}

fn check(err: esp_err_t) -> Result<(), KvError> {
    EspError::convert(err).map_err(kv_err)
}

impl NvsNamespace {
    /// None when the namespace does not exist; an error is logged.
    fn open(part: EspDefaultNvsPartition, namespace: &str, read_write: bool) -> Option<Self> {
        Self::try_open(part, namespace, read_write).ok().flatten()
    }

    /// Ok(None) when the namespace does not exist; Err for any other failure.
    fn try_open(
        part: EspDefaultNvsPartition,
        namespace: &str,
        read_write: bool,
    ) -> Result<Option<Self>, esp_err_t> {
        match EspNvs::new(part, namespace, read_write) {
            Ok(nvs) => Ok(Some(NvsNamespace {
                nvs,
                full: cfg!(feature = "fault-test") && fault_full(),
                _not_send: PhantomData,
            })),
            Err(err) if err.code() == ESP_ERR_NVS_NOT_FOUND => Ok(None),
            Err(err) => {
                log::warn!(target: "nvs", "open {namespace}: {}", err_name(err.code()));
                Err(err.code())
            }
        }
    }

    fn handle(&self) -> nvs_handle_t {
        use esp_idf_svc::handle::RawHandle;
        self.nvs.handle()
    }

    fn writable(&self) -> Result<(), KvError> {
        counted()?;
        if self.full {
            Err(KvError::Full)
        } else {
            Ok(())
        }
    }

    fn commit(&self) -> Result<(), KvError> {
        check(unsafe { nvs_commit(self.handle()) })
    }
}

/// The test builds count every write against the limit of one boot.
#[cfg(any(feature = "settings-test", feature = "fault-test"))]
fn counted() -> Result<(), KvError> {
    use p4_hub_base::settings::{LIMIT, MAX_SETS};
    if LIMIT.take() {
        return Ok(());
    }
    static TOLD: AtomicBool = AtomicBool::new(false);
    if !TOLD.swap(true, Ordering::Relaxed) {
        log::warn!(target: "nvs", "write limit of {MAX_SETS} reached, no more writes this boot");
    }
    Err(KvError::Other(ESP_ERR_INVALID_STATE))
}

#[cfg(not(any(feature = "settings-test", feature = "fault-test")))]
fn counted() -> Result<(), KvError> {
    Ok(())
}

#[cfg(feature = "fault-test")]
fn fault_full() -> bool {
    use p4_hub_base::fault_test::{FAULT, Fault};
    FAULT == Fault::NvsFull
}

#[cfg(not(feature = "fault-test"))]
fn fault_full() -> bool {
    false
}

impl KvStore for NvsNamespace {
    fn kind(&self, key: &str) -> Result<Option<Kind>, KvError> {
        Ok(self
            .nvs
            .find_key(key)
            .map_err(kv_err)?
            .map(|kind| match kind {
                NvsDataType::U32 => Kind::U32,
                NvsDataType::Str => Kind::Str,
                NvsDataType::Blob => Kind::Blob,
                _ => Kind::Other,
            }))
    }

    fn raw_u32(&self, key: &str) -> Result<Option<u32>, KvError> {
        self.nvs.get_u32(key).map_err(kv_err)
    }

    // Read through NVS directly: the wrapper's `get_str` trusts the bytes to
    // be UTF-8. The buffer may hold a secret, so it is cleared after the copy.
    fn raw_str(&self, key: &str) -> Result<Option<String>, KvError> {
        let Some(len) = self.nvs.str_len(key).map_err(kv_err)? else {
            return Ok(None);
        };
        let c_key = CString::new(key).map_err(|_| KvError::Other(ESP_ERR_INVALID_ARG))?;
        let mut buf = vec![0u8; len + 1];
        let mut size = buf.len();
        let result = check(unsafe {
            nvs_get_str(
                self.handle(),
                c_key.as_ptr(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        });
        let text = result.and_then(|()| {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            core::str::from_utf8(&buf[..end])
                .map(String::from)
                .map_err(|_| KvError::WrongType)
        });
        buf.fill(0);
        text.map(Some)
    }

    fn raw_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KvError> {
        let Some(len) = self.nvs.blob_len(key).map_err(kv_err)? else {
            return Ok(None);
        };
        let mut buf = vec![0u8; len];
        Ok(self
            .nvs
            .get_blob(key, &mut buf)
            .map_err(kv_err)?
            .map(<[u8]>::to_vec))
    }

    fn set_u32(&mut self, key: &str, value: u32) -> Result<(), KvError> {
        self.writable()?;
        self.nvs.set_u32(key, value).map_err(kv_err)
    }

    // NVS's own set writes the new item before it erases the old one. The
    // wrapper's `set_str` and `set_blob` erase the key first (esp-idf-svc
    // 0.54.2, `nvs.rs:459, 531`), so a reset between the two would lose the
    // value: these call NVS directly.
    fn set_str(&mut self, key: &str, value: &str) -> Result<(), KvError> {
        self.writable()?;
        let c_key = CString::new(key).map_err(|_| KvError::Other(ESP_ERR_INVALID_ARG))?;
        let mut c_value = CString::new(value)
            .map_err(|_| KvError::Other(ESP_ERR_INVALID_ARG))?
            .into_bytes_with_nul();
        let result =
            check(unsafe { nvs_set_str(self.handle(), c_key.as_ptr(), c_value.as_ptr().cast()) });
        // The copy may hold a secret.
        c_value.fill(0);
        result?;
        self.commit()
    }

    fn set_blob(&mut self, key: &str, value: &[u8]) -> Result<(), KvError> {
        self.writable()?;
        let c_key = CString::new(key).map_err(|_| KvError::Other(ESP_ERR_INVALID_ARG))?;
        check(unsafe {
            nvs_set_blob(
                self.handle(),
                c_key.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
            )
        })?;
        self.commit()
    }

    fn remove(&mut self, key: &str) -> Result<bool, KvError> {
        counted()?;
        self.nvs.remove(key).map_err(kv_err)
    }

    fn erase_all(&mut self) -> Result<(), KvError> {
        counted()?;
        self.nvs.erase_all().map_err(kv_err)
    }
}

/// What the writer thread does.
enum Job {
    Batch(Batch),
    /// A secret's batch, with the channel for its report.
    Secret(Batch, Sender<WriteReport>),
    Stats,
}

/// The writer thread: it opens its own handles, read-write, at its first
/// write, and applies each batch.
struct Writer {
    part: EspDefaultNvsPartition,
    read_only: bool,
    hub: Option<NvsNamespace>,
    hubsec: Option<NvsNamespace>,
    ram: Arc<Mutex<[Option<Secret>; 2]>>,
}

impl Writer {
    fn spawn(
        part: EspDefaultNvsPartition,
        read_only: bool,
        ram: Arc<Mutex<[Option<Secret>; 2]>>,
    ) -> Option<EspSink> {
        let (jobs, rx) = mpsc::channel::<Job>();
        let (done_tx, done) = mpsc::channel::<WriteReport>();
        let cfg = esp_pthread_cfg_t {
            stack_size: WRITER_STACK,
            prio: 1,
            inherit_cfg: false,
            thread_name: c"settings-writer".as_ptr(),
            pin_to_core: CONFIG_FREERTOS_NO_AFFINITY as i32,
            stack_alloc_caps: MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT,
        };
        let spawned = with_pthread_cfg(&cfg, || {
            std::thread::Builder::new()
                .name("settings-writer".into())
                .stack_size(WRITER_STACK)
                .spawn(move || {
                    let mut writer = Writer {
                        part,
                        read_only,
                        hub: None,
                        hubsec: None,
                        ram,
                    };
                    writer.run(rx, done_tx)
                })
        });
        match spawned {
            Ok(thread) => Some(EspSink {
                jobs,
                done,
                waiting: 0,
                ready: Default::default(),
                thread,
            }),
            Err(err) => {
                log::error!(target: "settings", "no writer thread ({err}): changes are not saved");
                None
            }
        }
    }

    fn run(&mut self, rx: Receiver<Job>, done: Sender<WriteReport>) {
        let local = 0u8;
        log::info!(
            target: "settings",
            "writer stack internal={}, least free {} bytes",
            internal(&local),
            least_free()
        );
        for job in rx {
            match job {
                Job::Batch(batch) => {
                    let _ = done.send(self.apply(batch));
                }
                Job::Secret(batch, reply) => {
                    let secret = batch
                        .secret
                        .as_ref()
                        .map(|(id, value)| (*id, value.clone()));
                    let report = self.apply(batch);
                    // RAM follows flash, also when the caller stopped waiting.
                    if let (true, Some((id, value))) = (report.ok(), secret) {
                        if let Ok(mut ram) = self.ram.lock() {
                            ram[id as usize] = value;
                        }
                    }
                    let _ = reply.send(report);
                }
                Job::Stats => {
                    log_stats();
                    log::info!(target: "settings", "writer least free {} bytes", least_free());
                }
            }
        }
    }

    fn apply(&mut self, batch: Batch) -> WriteReport {
        if !batch.allowed(self.read_only) {
            return WriteReport::unavailable("batch");
        }
        let factory_reset = batch.factory_reset;
        // `hubsec` is opened (and so made) only for a batch that writes it.
        let needs_secrets = factory_reset || batch.secret.is_some();
        for (slot, namespace, needed) in [
            (&mut self.hub, NS_SETTINGS, true),
            (&mut self.hubsec, NS_SECRETS, needs_secrets),
        ] {
            if needed && slot.is_none() {
                *slot = NvsNamespace::open(self.part.clone(), namespace, true);
            }
        }
        let report = match (&mut self.hub, &mut self.hubsec, needs_secrets) {
            (Some(hub), Some(hubsec), _) => batch.apply(hub, hubsec),
            (Some(hub), None, false) => batch.apply(hub, &mut Empty),
            _ => WriteReport::unavailable("namespace"),
        };
        if factory_reset && report.ok() {
            log::info!(target: "settings", "factory reset: settings and secrets erased; writer least free {} bytes", least_free());
        }
        report
    }
}

fn least_free() -> u32 {
    unsafe { uxTaskGetStackHighWaterMark(ptr::null_mut()) }
}

/// Whether an address is in the chip's internal RAM (as ESP-IDF's
/// `esp_ptr_internal`, which the bindings lack).
fn internal(at: *const u8) -> bool {
    (SOC_DRAM_LOW..SOC_DRAM_HIGH).contains(&(at as u32))
}

/// Spawn with `cfg`, then put back the calling thread's setting: the one it
/// had, or ESP-IDF's default when it had none (`esp_pthread_get_cfg` then
/// returns NOT_FOUND, and a zeroed setting would be refused).
pub fn with_pthread_cfg<T>(cfg: &esp_pthread_cfg_t, spawn: impl FnOnce() -> T) -> T {
    let mut old: esp_pthread_cfg_t = unsafe { core::mem::zeroed() };
    if unsafe { esp_pthread_get_cfg(&mut old) } != ESP_OK {
        old = unsafe { esp_pthread_get_default_config() };
    }
    unsafe { esp_pthread_set_cfg(cfg) };
    let spawned = spawn();
    let err = unsafe { esp_pthread_set_cfg(&old) };
    if err != ESP_OK {
        log::error!("thread setting not restored: {}", err_name(err));
    }
    spawned
}

/// The board's sink: a queue to the writer thread.
pub struct EspSink {
    jobs: Sender<Job>,
    done: Receiver<WriteReport>,
    waiting: usize,
    ready: std::collections::VecDeque<WriteReport>,
    thread: std::thread::JoinHandle<()>,
}

fn not_sent(batch: &Batch) -> WriteReport {
    WriteReport::unavailable(if batch.factory_reset {
        NS_SETTINGS
    } else {
        "batch"
    })
}

impl SettingsSink for EspSink {
    fn send(&mut self, batch: Batch) {
        match self.jobs.send(Job::Batch(batch)) {
            Ok(()) => self.waiting += 1,
            Err(mpsc::SendError(Job::Batch(batch))) => self.ready.push_back(not_sent(&batch)),
            Err(_) => {}
        }
    }

    fn poll(&mut self) -> Option<WriteReport> {
        if let Some(report) = self.ready.pop_front() {
            return Some(report);
        }
        if self.waiting == 0 {
            return None;
        }
        let report = self.done.try_recv().ok()?;
        self.waiting = self.waiting.saturating_sub(1);
        Some(report)
    }

    fn drain(&mut self, wait_ms: u32) -> bool {
        let end = now_us() + i64::from(wait_ms) * 1000;
        while self.waiting > 0 {
            if self.thread.is_finished() {
                log::error!(target: "settings", "the writer thread has ended");
                self.waiting = 0;
                break;
            }
            let left = end - now_us();
            if left <= 0 {
                return false;
            }
            match self.done.recv_timeout(Duration::from_micros(left as u64)) {
                Ok(report) => {
                    self.waiting -= 1;
                    self.ready.push_back(report);
                }
                Err(RecvTimeoutError::Timeout) => return false,
                Err(RecvTimeoutError::Disconnected) => {
                    self.waiting = 0;
                    break;
                }
            }
        }
        true
    }

    fn log_stats(&mut self) {
        let _ = self.jobs.send(Job::Stats);
    }
}

/// The secrets: read once into RAM, written through the writer.
pub struct EspSecrets {
    ram: Arc<Mutex<[Option<Secret>; 2]>>,
    jobs: Option<Sender<Job>>,
    /// False with no store or a store from a newer firmware.
    readable: bool,
}

impl SecretStore for EspSecrets {
    fn get(&self, id: SecretId) -> Result<Option<Secret>, SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        let ram = self.ram.lock().map_err(|_| SecretError::Unavailable)?;
        Ok(ram[id as usize].clone())
    }

    /// Waits up to 1 s. On `NotSaved` after a timeout, the write may still
    /// land later; the RAM copy then follows it.
    fn set(&self, id: SecretId, value: &Secret) -> Result<(), SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        let (reply, answer) = mpsc::channel();
        let sent = self
            .jobs
            .as_ref()
            .map(|jobs| jobs.send(Job::Secret(Batch::secret(id, Some(value.clone())), reply)));
        if !matches!(sent, Some(Ok(()))) {
            return Err(SecretError::Unavailable);
        }
        match answer.recv_timeout(Duration::from_secs(1)) {
            Ok(report) if report.ok() => Ok(()),
            _ => {
                log::warn!(target: "settings", "secret {} not saved", id.name());
                Err(SecretError::NotSaved)
            }
        }
    }
}
