//! The SD card, and the one place that starts and stops esp-hosted.
//!
//! The card (slot 0) and the link to the radio chip (slot 1) share the chip's
//! one SD controller. esp-hosted 2.12.3 stops the whole controller when it
//! stops, so the card is unmounted before the radio stops, and every card init
//! and every esp-hosted start or stop holds `host_lock`: ESP-IDF's controller
//! init is not thread safe.

use core::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};

static HOST: Mutex<()> = Mutex::new(());

/// True while a card is mounted or probed: slot 0 is in use. `hosted_stop`
/// refuses then.
pub(crate) static SLOT_IN_USE: AtomicBool = AtomicBool::new(false);

/// The lock around every card init, every unmount, and the start and stop of
/// esp-hosted. `hosted_start` and `hosted_stop` take it themselves: never hold
/// it around them.
pub fn host_lock() -> MutexGuard<'static, ()> {
    // A thread that panicked while it held the lock leaves no state to repair.
    HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(feature = "radio-test")]
pub use hosted::{hosted_start, hosted_stop};

#[cfg(feature = "radio-test")]
mod hosted {
    use core::sync::atomic::Ordering;

    use esp_idf_svc::sys::ESP_ERR_INVALID_STATE;
    use esp_idf_svc::sys::radio as c;

    use crate::platform::bringup::err_name;

    use super::{SLOT_IN_USE, host_lock};

    /// Open the link to the radio chip, once a boot (esp-hosted starts
    /// itself before `main`). A start after a stop would call
    /// `esp_hosted_init` first (RT-21, SD card on the display board).
    pub fn hosted_start() -> Result<(), i32> {
        let _host = host_lock();
        let err = unsafe { c::esp_hosted_connect_to_slave() };
        if err == 0 { Ok(()) } else { Err(err) }
    }

    /// Close the link. The card unmounts first and mounts again after: the
    /// stop takes the whole SD controller down. Not for the main task: it
    /// waits up to 10 s for the card.
    pub fn hosted_stop() -> Result<(), i32> {
        super::service::with_card_paused(stop_link)
    }

    /// Refuses, and stops nothing, while the card holds slot 0. The only
    /// caller of `esp_hosted_deinit`.
    fn stop_link() -> Result<(), i32> {
        let _host = host_lock();
        if SLOT_IN_USE.load(Ordering::Acquire) {
            log::error!(target: "radio", "bus: esp-hosted stop refused: the card holds slot 0");
            return Err(ESP_ERR_INVALID_STATE);
        }
        let err = unsafe { c::esp_hosted_deinit() };
        log::info!(target: "radio", "bus: esp-hosted down: {}", err_name(err));
        if err == 0 { Ok(()) } else { Err(err) }
    }
}

#[cfg(feature = "card-test")]
pub use service::StorageHandle;
#[cfg(feature = "card-test")]
pub use service::handle;
pub use service::start;

/// The real card and the storage task.
mod service {
    use core::ffi::{CStr, c_void};
    use core::ptr;
    use core::sync::atomic::{AtomicBool, Ordering};
    use std::io::{ErrorKind, Read, Write};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
    use std::time::Duration;
    #[cfg(any(feature = "card-test", feature = "radio-test"))]
    use std::time::Instant;

    use esp_idf_svc::sys::*;
    use p4_hub_base::storage::{
        CardHw, CardInfo, CardLog, CardState, Entry, JOB_BUFFER_BYTES, JOB_STACK_BYTES, JobLink,
        Progress, Queue, Reply, Request, Storage, StorageError, Ticket, Watch, Worker,
    };

    use super::{SLOT_IN_USE, host_lock};

    const BASE: &CStr = c"/sd";
    const ROOT: &str = "/sd";
    const FLAG_1BIT: u32 = 1 << 0;
    const FLAG_DEINIT_ARG: u32 = 1 << 5;
    /// Default speed (D1-Q7, bus speed: 20 MHz until a read test says more).
    const CLOCK_KHZ: i32 = 20_000;
    const OPEN_FILES: i32 = 4;
    /// How often the storage task looks at its queue and runs the removal poll.
    const IDLE_WAIT: Duration = Duration::from_millis(500);

    /// ESP-IDF's default host struct (through the shim) with three fields set:
    /// one data line, slot 0, 20 MHz.
    fn host() -> sdmmc_host_t {
        let mut host: sdmmc_host_t = unsafe { core::mem::zeroed() };
        unsafe { p4_sdhost_default(&mut host) };
        host.flags = FLAG_1BIT | FLAG_DEINIT_ARG;
        host.slot = SDMMC_HOST_SLOT_0 as i32;
        host.max_freq_khz = CLOCK_KHZ;
        host
    }

    /// ESP-IDF's default slot struct for slot 0, which names that slot's
    /// IOMUX pins, one line wide. No pin field is ever set to -1: on slot 0 a
    /// -1 routes the pins through the GPIO matrix to the wrong pads with no
    /// error. A width of 0 would take the touch bus and the link UART.
    fn slot() -> sdmmc_slot_config_t {
        let mut slot: sdmmc_slot_config_t = unsafe { core::mem::zeroed() };
        unsafe { p4_sdslot_default(&mut slot) };
        slot.width = 1;
        slot
    }

    fn io_error(err: std::io::Error) -> StorageError {
        match err.kind() {
            ErrorKind::NotFound => StorageError::NotFound,
            ErrorKind::AlreadyExists => StorageError::Exists,
            _ if err.raw_os_error() == Some(28) => StorageError::Full,
            _ => StorageError::Io(err.raw_os_error().unwrap_or(-1)),
        }
    }

    fn full(rel: &str) -> String {
        if rel.is_empty() {
            ROOT.into()
        } else {
            format!("{ROOT}/{rel}")
        }
    }

    /// The card on SDMMC slot 0, through ESP-IDF's FAT mount and `std::fs`.
    pub struct EspCard {
        /// The card struct of a probe, or of the mount.
        card: *mut sdmmc_card_t,
        probing: bool,
    }

    unsafe impl Send for EspCard {}

    impl EspCard {
        fn end_probe(&mut self) {
            if self.probing {
                let _host = host_lock();
                unsafe {
                    sdmmc_host_deinit_slot(0);
                    heap_caps_free(self.card.cast());
                }
                self.card = ptr::null_mut();
                self.probing = false;
                SLOT_IN_USE.store(false, Ordering::Release);
            }
        }
    }

    impl CardHw for EspCard {
        type File = std::fs::File;

        fn probe(&mut self) -> Result<(), i32> {
            self.end_probe();
            #[cfg(feature = "fault-test")]
            if p4_hub_base::fault_test::FAULT == p4_hub_base::fault_test::Fault::CardAbsent {
                // An empty socket: no card answers the first command.
                std::thread::sleep(Duration::from_millis(100));
                return Err(ESP_ERR_TIMEOUT);
            }
            let host = host();
            let slot = slot();
            let card = unsafe {
                heap_caps_calloc(1, core::mem::size_of::<sdmmc_card_t>(), MALLOC_CAP_INTERNAL)
            }
            .cast::<sdmmc_card_t>();
            if card.is_null() {
                return Err(ESP_ERR_NO_MEM);
            }
            // The card init sets the controller's shared clock: it holds the
            // lock too.
            let host_guard = host_lock();
            // Returns at once when the radio's link has the controller up.
            let init = unsafe { sdmmc_host_init() };
            let up = if init != ESP_OK && init != ESP_ERR_INVALID_STATE {
                init
            } else {
                unsafe { sdmmc_host_init_slot(0, &slot) }
            };
            if up != ESP_OK {
                unsafe { heap_caps_free(card.cast()) };
                return Err(up);
            }
            self.card = card;
            self.probing = true;
            // The probe's sector read runs after the lock is gone.
            SLOT_IN_USE.store(true, Ordering::Release);
            let err = unsafe { sdmmc_card_init(&host, card) };
            drop(host_guard);
            if err != ESP_OK {
                self.end_probe();
                return Err(err);
            }
            Ok(())
        }

        fn read_sector(&mut self, lba: u32) -> Result<[u8; 512], i32> {
            if self.card.is_null() {
                return Err(ESP_ERR_INVALID_STATE);
            }
            let buf =
                unsafe { heap_caps_aligned_alloc(64, 512, MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL) }
                    .cast::<u8>();
            if buf.is_null() {
                return Err(ESP_ERR_NO_MEM);
            }
            let err = unsafe { sdmmc_read_sectors(self.card, buf.cast(), lba as usize, 1) };
            let mut out = [0u8; 512];
            if err == ESP_OK {
                unsafe { ptr::copy_nonoverlapping(buf, out.as_mut_ptr(), 512) };
            }
            unsafe { heap_caps_free(buf.cast()) };
            #[cfg(feature = "fault-test")]
            if p4_hub_base::fault_test::FAULT == p4_hub_base::fault_test::Fault::CardCorrupt
                && lba == 0
            {
                // The copy in memory only: the card's own bytes do not change.
                out = [0u8; 512];
            }
            if err == ESP_OK { Ok(out) } else { Err(err) }
        }

        fn release(&mut self) {
            self.end_probe();
        }

        fn mount(&mut self) -> Result<CardInfo, i32> {
            self.end_probe();
            let host = host();
            let slot = slot();
            let cfg = esp_vfs_fat_mount_config_t {
                // The firmware never formats a card.
                format_if_mount_failed: false,
                max_files: OPEN_FILES,
                ..Default::default()
            };
            let mut card: *mut sdmmc_card_t = ptr::null_mut();
            let err = {
                let _host = host_lock();
                let err = unsafe {
                    esp_vfs_fat_sdmmc_mount(
                        BASE.as_ptr(),
                        &host,
                        (&slot as *const sdmmc_slot_config_t).cast::<c_void>(),
                        &cfg,
                        &mut card,
                    )
                };
                if err == ESP_OK {
                    SLOT_IN_USE.store(true, Ordering::Release);
                }
                err
            };
            if err != ESP_OK {
                return Err(err);
            }
            self.card = card;
            let c = unsafe { &*card };
            Ok(CardInfo {
                size_mb: (c.csd.capacity as u64 * c.csd.sector_size as u64 / (1024 * 1024)) as u32,
                clock_khz: c.real_freq_khz as u32,
            })
        }

        fn unmount(&mut self) -> Result<(), i32> {
            let err = {
                let _host = host_lock();
                let err = unsafe { esp_vfs_fat_sdcard_unmount(BASE.as_ptr(), self.card) };
                // A failed unmount may leave slot 0 in use: the radio stays.
                if err == ESP_OK {
                    SLOT_IN_USE.store(false, Ordering::Release);
                }
                err
            };
            self.card = ptr::null_mut();
            if err == ESP_OK { Ok(()) } else { Err(err) }
        }

        fn status(&mut self) -> Result<(), i32> {
            if self.card.is_null() {
                return Err(ESP_ERR_INVALID_STATE);
            }
            let err = unsafe { sdmmc_get_status(self.card) };
            if err == ESP_OK { Ok(()) } else { Err(err) }
        }

        fn list(
            &mut self,
            dir: &str,
            skip: u32,
            max: u16,
        ) -> Result<(Vec<Entry>, bool), StorageError> {
            let mut entries = Vec::new();
            let mut more = false;
            for (i, entry) in std::fs::read_dir(full(dir)).map_err(io_error)?.enumerate() {
                if i < skip as usize {
                    continue;
                }
                if entries.len() >= max as usize {
                    more = true;
                    break;
                }
                let entry = entry.map_err(io_error)?;
                let meta = entry.metadata().map_err(io_error)?;
                entries.push(Entry {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    size: meta.len(),
                    is_dir: meta.is_dir(),
                });
            }
            Ok((entries, more))
        }

        fn count(&mut self, dir: &str) -> Result<u32, StorageError> {
            Ok(std::fs::read_dir(full(dir)).map_err(io_error)?.count() as u32)
        }

        fn stat(&mut self, path: &str) -> Result<Entry, StorageError> {
            let meta = std::fs::metadata(full(path)).map_err(io_error)?;
            Ok(Entry {
                name: path.rsplit('/').next().unwrap_or("").into(),
                size: meta.len(),
                is_dir: meta.is_dir(),
            })
        }

        fn read_at(
            &mut self,
            path: &str,
            offset: u64,
            buf: &mut [u8],
        ) -> Result<usize, StorageError> {
            use std::io::Seek;
            let mut file = std::fs::File::open(full(path)).map_err(io_error)?;
            file.seek(std::io::SeekFrom::Start(offset))
                .map_err(io_error)?;
            let mut got = 0;
            while got < buf.len() {
                let rest = buf.get_mut(got..).unwrap_or(&mut []);
                let n = file.read(rest).map_err(io_error)?;
                if n == 0 {
                    break;
                }
                got += n;
            }
            Ok(got)
        }

        fn rename(&mut self, from: &str, to: &str) -> Result<(), StorageError> {
            std::fs::rename(full(from), full(to)).map_err(io_error)
        }

        fn remove(&mut self, path: &str) -> Result<(), StorageError> {
            std::fs::remove_file(full(path)).map_err(io_error)
        }

        fn space(&mut self) -> Result<(u32, u32), StorageError> {
            let (mut total, mut free) = (0u64, 0u64);
            let err = unsafe { esp_vfs_fat_info(BASE.as_ptr(), &mut total, &mut free) };
            if err != ESP_OK {
                return Err(StorageError::Io(err));
            }
            Ok((
                (free / (1024 * 1024)) as u32,
                (total / (1024 * 1024)) as u32,
            ))
        }

        fn open(&mut self, path: &str) -> Result<(std::fs::File, u64), StorageError> {
            let file = std::fs::File::open(full(path)).map_err(io_error)?;
            let size = file.metadata().map_err(io_error)?.len();
            Ok((file, size))
        }

        fn read_next(
            &mut self,
            file: &mut std::fs::File,
            buf: &mut [u8],
        ) -> Result<usize, StorageError> {
            file.read(buf).map_err(io_error)
        }

        fn create(&mut self, path: &str) -> Result<std::fs::File, StorageError> {
            std::fs::File::create(full(path)).map_err(io_error)
        }

        fn write(&mut self, file: &mut std::fs::File, bytes: &[u8]) -> Result<(), StorageError> {
            file.write_all(bytes).map_err(io_error)
        }

        fn finish(&mut self, file: std::fs::File) -> Result<(), StorageError> {
            file.sync_all().map_err(io_error)
        }

        fn close(&mut self, file: std::fs::File) {
            drop(file);
        }
    }

    struct Shared {
        queue: Mutex<Queue>,
        wake: Condvar,
        polling: AtomicBool,
    }

    impl Shared {
        fn queue(&self) -> MutexGuard<'_, Queue> {
            self.queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }
    }

    struct Link<'a>(&'a Shared);
    impl JobLink for Link<'_> {
        fn progress(&self, done: u64, total: u64) {
            self.0
                .queue()
                .job_progress(done, total, crate::platform::now_us());
        }
        fn cancelled(&self) -> bool {
            self.0.queue().cancelled()
        }
        fn yield_now(&self) {
            unsafe { vTaskDelay(1) };
        }
    }

    /// The service's handle: the same calls as `Storage`, from any thread.
    #[derive(Clone)]
    pub struct StorageHandle(Arc<Shared>);

    static SERVICE: OnceLock<StorageHandle> = OnceLock::new();

    /// The service. Before `start`, a handle whose card is off.
    pub fn handle() -> StorageHandle {
        SERVICE
            .get_or_init(|| {
                StorageHandle(Arc::new(Shared {
                    queue: Mutex::new(Queue::default()),
                    wake: Condvar::new(),
                    polling: AtomicBool::new(true),
                }))
            })
            .clone()
    }

    /// Start the storage task: its stack in internal RAM, the main task's
    /// priority, pinned to core 1, so a driver's wait loop cannot hold the
    /// main task's core.
    pub fn start(safe_boot: bool) -> StorageHandle {
        let service = handle();
        let shared = service.0.clone();
        let cfg = esp_pthread_cfg_t {
            stack_size: JOB_STACK_BYTES,
            prio: 1,
            inherit_cfg: false,
            thread_name: c"storage".as_ptr(),
            pin_to_core: 1,
            stack_alloc_caps: MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT,
        };
        let mut old: esp_pthread_cfg_t = unsafe { core::mem::zeroed() };
        unsafe {
            esp_pthread_get_cfg(&mut old);
            esp_pthread_set_cfg(&cfg);
        }
        let spawned = std::thread::Builder::new()
            .name("storage".into())
            .stack_size(JOB_STACK_BYTES)
            .spawn(move || run(&shared, safe_boot));
        unsafe { esp_pthread_set_cfg(&old) };
        if spawned.is_err() {
            log::error!(target: "card", "no storage task: the card stays off");
        }
        service
    }

    /// The buffer lent to jobs: from PSRAM, aligned for the SD controller's
    /// transfers; 4 KB of internal RAM if PSRAM has none.
    fn job_buffer() -> &'static mut [u8] {
        for (len, caps) in [
            (JOB_BUFFER_BYTES, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT),
            (4096, MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT),
        ] {
            let at = unsafe { heap_caps_aligned_alloc(64, len, caps) }.cast::<u8>();
            if !at.is_null() {
                // Kept for the whole run.
                return unsafe { core::slice::from_raw_parts_mut(at, len) };
            }
        }
        &mut []
    }

    fn run(shared: &Shared, safe_boot: bool) {
        unsafe {
            log::info!(target: "card", "task prio {} core {}", uxTaskPriorityGet(ptr::null_mut()), xTaskGetCoreID(ptr::null_mut()));
        }
        let now = crate::platform::now_us;
        let buf = job_buffer();
        let mut worker = Worker::new(
            EspCard {
                card: ptr::null_mut(),
                probing: false,
            },
            Box::new(CardLog),
        );
        let before = crate::platform::mem_report();
        worker.start(safe_boot, now());
        if matches!(worker.state(), CardState::Mounted(_)) {
            log::info!(target: "card", "mem before mount: {before}");
            log::info!(target: "card", "mem after mount: {}", crate::platform::mem_report());
        }
        shared.queue().publish(worker.state().clone(), worker.seq());
        let mut least_stack = u32::MAX;
        loop {
            let next = shared.queue().take_next(now());
            match next {
                Some((ticket, request)) => {
                    let result = worker.handle(request, now(), buf, &Link(shared));
                    let unstuck = shared.queue().finish(
                        ticket,
                        result,
                        worker.state().clone(),
                        worker.seq(),
                        now(),
                    );
                    if let Some(secs) = unstuck {
                        log::info!(target: "card", "state unstuck after {secs} s");
                    }
                    unsafe { vTaskDelay(1) };
                }
                None => {
                    worker.set_polling(shared.polling.load(Ordering::Acquire), now());
                    worker.tick(now());
                    let mut queue = shared.queue();
                    queue.publish(worker.state().clone(), worker.seq());
                    // With the removal poll off, only a request or a poll
                    // change wakes the task, so the low state can sleep.
                    if queue.waiting() == 0 {
                        if shared.polling.load(Ordering::Acquire) {
                            drop(shared.wake.wait_timeout(queue, IDLE_WAIT));
                        } else {
                            drop(shared.wake.wait(queue));
                        }
                    }
                }
            }
            let free = unsafe { uxTaskGetStackHighWaterMark(ptr::null_mut()) };
            if free < least_stack {
                least_stack = free;
                if free < 2048 {
                    log::warn!(target: "card", "stack least free {free} bytes");
                }
            }
        }
    }

    impl StorageHandle {
        /// Waits for a reply until `end`. Not for the main task.
        #[cfg(any(feature = "card-test", feature = "radio-test"))]
        pub fn wait(&self, ticket: Ticket, end: Instant) -> Result<Reply, StorageError> {
            loop {
                if let Some(reply) = self.poll(ticket) {
                    return reply;
                }
                if Instant::now() > end {
                    return Err(StorageError::Stuck);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Runs `f` with the card unmounted and no probe running, then starts
    /// the card again. Waits up to 10 s for the pause and 10 s for the
    /// resume; a running job ends the wait early with `Busy`.
    #[cfg(feature = "radio-test")]
    pub(super) fn with_card_paused<R>(f: impl FnOnce() -> R) -> R {
        let service = handle();
        // A card that is absent or unreadable is probed every few seconds,
        // and a probe holds slot 0 too: pause it as well.
        let paused = !matches!(service.state(), CardState::Off(_) | CardState::Paused);
        if paused {
            ask_until(&service, || Request::Pause, "pause for the radio stop");
        }
        let out = f();
        if paused {
            ask_until(&service, || Request::Resume, "resume after the radio stop");
        }
        out
    }

    /// Sends a request until the queue takes it and it gets a reply, for 10 s
    /// at most.
    #[cfg(feature = "radio-test")]
    fn ask_until(service: &StorageHandle, request: impl Fn() -> Request, what: &str) {
        let end =
            Instant::now() + Duration::from_micros(p4_hub_base::storage::QUIESCE_WAIT_US as u64);
        loop {
            match service.submit(request()).and_then(|t| service.wait(t, end)) {
                Err(StorageError::Busy) if Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(err) => {
                    log::warn!(target: "card", "{what} failed: {err}");
                    return;
                }
                Ok(_) => return,
            }
        }
    }

    impl Storage for StorageHandle {
        fn state(&self) -> CardState {
            self.0.queue().state()
        }
        fn state_seq(&self) -> u32 {
            self.0.queue().seq()
        }
        fn submit(&self, request: Request) -> Result<Ticket, StorageError> {
            let ticket = self.0.queue().submit(request)?;
            self.0.wake.notify_one();
            Ok(ticket)
        }
        fn poll(&self, ticket: Ticket) -> Option<Result<Reply, StorageError>> {
            self.0.queue().poll(ticket)
        }
        fn progress(&self, ticket: Ticket) -> Option<Progress> {
            self.0.queue().progress(ticket)
        }
        fn cancel(&self, ticket: Ticket) {
            self.0.queue().cancel(ticket);
        }
        fn set_polling(&self, on: bool) {
            // Under the queue lock: the task reads the flag and starts its
            // wait under the same lock, so the wake cannot fall between.
            let _queue = self.0.queue();
            self.0.polling.store(on, Ordering::Release);
            self.0.wake.notify_one();
        }
        fn check(&self) {
            let watch = self.0.queue().check(crate::platform::now_us());
            if let Watch::BecameStuck { ticket, secs } = watch {
                log::warn!(target: "card", "state stuck: ticket {} for {secs} s", ticket.0);
            }
        }
    }
}
