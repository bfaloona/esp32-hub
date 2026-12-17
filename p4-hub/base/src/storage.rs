//! The SD card service: one worker that does all card work, so that the main
//! task never waits for a card.
//!
//! The main task sends a `Request` and gets a `Ticket`; it asks later for the
//! `Reply`. A `Job` is long work of another part of the firmware (for example
//! the update's flash write) that runs on the worker with a lent buffer.
//!
//! The pieces: `Queue` holds the requests, the replies, the call in flight and
//! the stuck detector; it sits on the main task's side. `Worker` holds the
//! card's state and the rules (mount, removal, the safe write and its
//! recovery, the name checks); it runs on the storage task. `CardHw` is the
//! card itself: the platform layer, the simulator and the host tests each give
//! one. `LocalStorage` runs a worker inline on the calling thread, for the
//! simulator and the host tests.
//!
//! No code here may panic: on the board this runs on the storage task, and the
//! build aborts on a panic. A card failure is never an abnormal reset.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

/// The most bytes one `Read` returns.
pub const READ_MAX: u32 = 16 * 1024;
/// Requests that may wait; one more gives `Busy`.
pub const QUEUE_DEPTH: usize = 4;
/// The storage task's stack. A `Job` must fit in it.
pub const JOB_STACK_BYTES: usize = 12 * 1024;
/// The buffer lent to a job: a multiple of 4096, aligned to 64 bytes.
pub const JOB_BUFFER_BYTES: usize = 32 * 1024;
/// Files a job may hold open at one time.
pub const JOB_FILES: usize = 4;
/// The longest name, in UTF-8 bytes, that a card folder holds.
pub const NAME_MAX: usize = 255;
/// The ending of a safe write's new copy, and of the copy it replaces.
pub const NEW_ENDING: &str = ".p4new";
pub const OLD_ENDING: &str = ".p4old";

/// How long a request may go without progress before the card is stuck.
pub const REQUEST_LIMIT_S: u32 = 30;
/// The limit for `Space`, which reads the whole allocation table.
pub const SPACE_LIMIT_S: u32 = 120;
/// The status read of a mounted card, while polling is on.
pub const STATUS_EVERY_US: i64 = 2_000_000;
/// The probe for a card, while none is mounted and polling is on.
pub const PROBE_EVERY_US: i64 = 5_000_000;
/// The wait for `Reply::Paused` before a deep sleep or a planned restart.
pub const QUIESCE_WAIT_US: i64 = 10_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffReason {
    /// A safe start: the card waits for the shell's `Remount`.
    SafeBoot,
    /// The board has no card slot.
    NoSlot,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unreadable {
    NoFileSystem,
    ExFat,
    /// A FAT card whose mount failed.
    Damaged,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CardInfo {
    pub size_mb: u32,
    pub clock_khz: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CardState {
    /// Not started yet.
    Off(OffReason),
    /// No card answers.
    Absent,
    /// A card answers; the firmware cannot read its files.
    Unreadable(Unreadable),
    Mounted(CardInfo),
    /// Unmounted by `Pause` or `Quiesce`.
    Paused,
    /// A call is past its limit; this clears when the call returns.
    Stuck,
}

impl CardState {
    /// Plain text for the screen, in the built-in font's characters only.
    pub fn message(&self) -> &'static str {
        match self {
            CardState::Off(OffReason::SafeBoot) => "The card is off in a safe start.",
            CardState::Off(OffReason::NoSlot) => "This board has no card slot.",
            CardState::Absent => "No card. Put in a card formatted as FAT32.",
            CardState::Unreadable(Unreadable::NoFileSystem) => {
                "This card has no file system. Format it as FAT32 on a computer."
            }
            CardState::Unreadable(Unreadable::ExFat) => {
                "This card is exFAT. Format it as FAT32 on a computer (cards up to 32 GB)."
            }
            CardState::Unreadable(Unreadable::Damaged) => {
                "This card cannot be read. Check it on a computer."
            }
            CardState::Mounted(_) => "Card ready.",
            CardState::Paused => "The card is paused.",
            CardState::Stuck => "The card does not answer. Take it out and put it back.",
        }
    }

    /// The word of the `card: state` log line.
    pub fn log_word(&self) -> String {
        match self {
            CardState::Off(OffReason::SafeBoot) => "off (safe start)".into(),
            CardState::Off(OffReason::NoSlot) => "off (no slot)".into(),
            CardState::Absent => "absent".into(),
            CardState::Unreadable(Unreadable::NoFileSystem) => {
                "unreadable (no FAT file system)".into()
            }
            CardState::Unreadable(Unreadable::ExFat) => "unreadable (exFAT)".into(),
            CardState::Unreadable(Unreadable::Damaged) => "unreadable (damaged)".into(),
            CardState::Mounted(info) => format!(
                "mounted: {} MB, {} kHz, 1 bit",
                info.size_mb, info.clock_khz
            ),
            CardState::Paused => "paused".into(),
            CardState::Stuck => "stuck".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StorageError {
    NoCard,
    CardGone,
    Unreadable,
    NotFound,
    Exists,
    Full,
    BadName,
    TooLong,
    Busy,
    Stuck,
    Cancelled,
    Io(i32),
    /// Refused because of the radio link; only a radio gate's fallback gives it.
    RadioLink,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ticket(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

pub enum Request {
    List {
        dir: String,
        skip: u32,
        max: u16,
    },
    Count {
        dir: String,
    },
    Stat {
        path: String,
    },
    Read {
        path: String,
        offset: u64,
        len: u32,
    },
    /// The safe write: the old file stays whole until the new one is.
    WriteAtomic {
        path: String,
        data: Vec<u8>,
    },
    /// One file, never a folder.
    Remove {
        path: String,
    },
    /// Free space; slow on a large card.
    Space,
    Remount,
    /// Finish the call in flight, sync, unmount; before a radio stop.
    Pause,
    /// Mount again after `Pause`.
    Resume,
    /// As `Pause`, and it cancels a running job; before a deep sleep or a
    /// planned restart.
    Quiesce,
    Job(Box<dyn Job>),
}

impl Request {
    fn limit_s(&self) -> u32 {
        match self {
            Request::Space => SPACE_LIMIT_S,
            Request::Job(job) => job.no_progress_limit_s(),
            _ => REQUEST_LIMIT_S,
        }
    }
}

pub enum Reply {
    List {
        entries: Vec<Entry>,
        more: bool,
    },
    Count(u32),
    Stat(Entry),
    Data {
        bytes: Vec<u8>,
        eof: bool,
    },
    Written {
        bytes: u32,
    },
    Removed,
    Space {
        free_mb: u32,
        total_mb: u32,
    },
    /// The reply to `Remount` and `Resume`.
    State(CardState),
    /// The reply to `Pause` and `Quiesce`.
    Paused,
    /// The job comes back with its result.
    JobDone {
        job: Box<dyn Job>,
        result: Result<(), StorageError>,
    },
}

/// What every user calls, from the main task. No call waits.
pub trait Storage {
    fn state(&self) -> CardState;
    /// Rises by one on each state change.
    fn state_seq(&self) -> u32;
    fn submit(&self, request: Request) -> Result<Ticket, StorageError>;
    /// Gives the reply once.
    fn poll(&self, ticket: Ticket) -> Option<Result<Reply, StorageError>>;
    fn progress(&self, ticket: Ticket) -> Option<Progress>;
    /// Drops a queued request or an unread reply; sets the flag of a running job.
    fn cancel(&self, ticket: Ticket);
    /// The shell turns the removal poll off with the screen.
    fn set_polling(&self, on: bool);
    /// The stuck detector; the shell calls it once a loop pass. A service
    /// that runs requests inline cannot get stuck.
    fn check(&self) {}
}

/// One safe write, for the export of the crash record.
pub fn write_file(storage: &dyn Storage, path: &str, bytes: &[u8]) -> Result<Ticket, StorageError> {
    storage.submit(Request::WriteAtomic {
        path: path.into(),
        data: bytes.to_vec(),
    })
}

/// The step of the wait before a deep sleep or a planned restart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuiesceStep {
    Wait,
    GoOn,
    /// 10 s went by with no reply: go on, and log it.
    GoOnNoReply,
}

/// Wait, go on, or go on with no reply. `sent_us`: when `Quiesce` went out.
pub fn quiesce_step(sent_us: i64, now_us: i64, paused: bool) -> QuiesceStep {
    if paused {
        QuiesceStep::GoOn
    } else if now_us - sent_us >= QUIESCE_WAIT_US {
        QuiesceStep::GoOnNoReply
    } else {
        QuiesceStep::Wait
    }
}

/// Long work on the storage task. It runs in every card state, a safe start
/// included.
///
/// It must not panic: the build aborts on a panic, which resets the board. No
/// `unwrap`, `expect`, `assert` or slice index that can run past the end, in
/// this code and in every function it calls. It must not wait without a
/// `progress` call: after `no_progress_limit_s` the card reads as stuck. A
/// hang inside a job is a fault of the job's owner.
pub trait Job: Send {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError>;
    fn no_progress_limit_s(&self) -> u32 {
        REQUEST_LIMIT_S
    }
    /// So that the caller gets its own type back.
    fn into_any(self: Box<Self>) -> Box<dyn core::any::Any>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FileId(pub u8);

/// What a job may do with the card.
pub trait JobIo {
    fn card(&self) -> CardState;
    /// The file's id and size.
    fn open(&mut self, path: &str) -> Result<(FileId, u64), StorageError>;
    /// The next part of the file, in the lent buffer; empty at the end.
    fn read_next(&mut self, file: FileId) -> Result<&[u8], StorageError>;
    /// Writes `PATH.p4new`.
    fn create(&mut self, path: &str) -> Result<FileId, StorageError>;
    fn write(&mut self, file: FileId, bytes: &[u8]) -> Result<(), StorageError>;
    /// Sync, close, and the swap of the safe write.
    fn commit(&mut self, file: FileId) -> Result<(), StorageError>;
    /// Close; a created file that was not committed is removed.
    fn close(&mut self, file: FileId);
    /// Also restarts the no-progress time.
    fn progress(&mut self, done: u64, total: u64);
    fn cancelled(&self) -> bool;
}

/// Where a safe write may be cut by a fault test.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CutPoint {
    /// The new copy is synced; nothing is renamed yet.
    AfterSync,
    /// The old file has its old name; the new copy has not its final name.
    AfterFirstRename,
}

/// The card hardware. Paths are relative to the card's root, with `/`
/// between folders and no leading `/`; "" is the root.
pub trait CardHw {
    type File;
    /// Card init. Err: no card answers.
    fn probe(&mut self) -> Result<(), i32>;
    /// One sector of the probed card.
    fn read_sector(&mut self, lba: u32) -> Result<[u8; 512], i32>;
    /// Ends a probe that does not mount.
    fn release(&mut self);
    /// Mount the probed card. Err: its FAT file system cannot be read.
    fn mount(&mut self) -> Result<CardInfo, i32>;
    fn unmount(&mut self) -> Result<(), i32>;
    /// One status read of the mounted card.
    fn status(&mut self) -> Result<(), i32>;
    fn list(&mut self, dir: &str, skip: u32, max: u16) -> Result<(Vec<Entry>, bool), StorageError>;
    fn count(&mut self, dir: &str) -> Result<u32, StorageError>;
    fn stat(&mut self, path: &str) -> Result<Entry, StorageError>;
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError>;
    fn rename(&mut self, from: &str, to: &str) -> Result<(), StorageError>;
    fn remove(&mut self, path: &str) -> Result<(), StorageError>;
    /// Free and total MB.
    fn space(&mut self) -> Result<(u32, u32), StorageError>;
    fn open(&mut self, path: &str) -> Result<(Self::File, u64), StorageError>;
    fn read_next(&mut self, file: &mut Self::File, buf: &mut [u8]) -> Result<usize, StorageError>;
    /// Create or truncate a file and open it for writing.
    fn create(&mut self, path: &str) -> Result<Self::File, StorageError>;
    fn write(&mut self, file: &mut Self::File, bytes: &[u8]) -> Result<(), StorageError>;
    /// Sync and close.
    fn finish(&mut self, file: Self::File) -> Result<(), StorageError>;
    fn close(&mut self, file: Self::File);
    /// A fault test's cut. True: the write stops here (a host test); the
    /// board restarts and never returns.
    fn cut(&mut self, _point: CutPoint) -> bool {
        false
    }
}

/// The format that sector 0 names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Fat,
    ExFat,
    None,
}

fn boot_sector_format(s: &[u8; 512]) -> Format {
    let at = |from: usize, text: &[u8]| s.get(from..from + text.len()) == Some(text);
    if at(82, b"FAT32   ") || at(54, b"FAT16   ") || at(54, b"FAT12   ") || at(54, b"FAT     ") {
        Format::Fat
    } else if at(3, b"EXFAT   ") {
        Format::ExFat
    } else {
        Format::None
    }
}

/// The format of a card from its sector 0, a boot sector or a partition
/// table. `read` gives the first sector of a partition.
pub fn card_format(s: &[u8; 512], read: &mut dyn FnMut(u32) -> Option<[u8; 512]>) -> Format {
    let own = boot_sector_format(s);
    if own != Format::None {
        return own;
    }
    let signed = s.get(510..512) == Some(&[0x55, 0xAA][..]);
    if !signed {
        return Format::None;
    }
    let kind = s.get(0x1C2).copied().unwrap_or(0);
    let lba = s
        .get(0x1C6..0x1CA)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .unwrap_or(0);
    if kind == 0 || lba == 0 {
        return Format::None;
    }
    read(lba).map_or(Format::None, |p| boot_sector_format(&p))
}

/// A path checked and made relative to the card's root.
pub fn clean_path(path: &str) -> Result<String, StorageError> {
    let rel = path.trim_start_matches('/');
    if rel.is_empty() {
        return Ok(String::new());
    }
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(StorageError::BadName);
        }
        if part
            .chars()
            .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
        {
            return Err(StorageError::BadName);
        }
        if part.len() > NAME_MAX {
            return Err(StorageError::TooLong);
        }
    }
    Ok(rel.into())
}

/// A file path that a request may write: its name leaves room for the safe
/// write's ending, and it does not end in that ending.
pub fn write_path(path: &str) -> Result<String, StorageError> {
    let rel = clean_path(path)?;
    let name = rel.rsplit('/').next().unwrap_or("");
    if name.is_empty() {
        return Err(StorageError::BadName);
    }
    if name.ends_with(NEW_ENDING) || name.ends_with(OLD_ENDING) {
        return Err(StorageError::BadName);
    }
    if name.len() + NEW_ENDING.len() > NAME_MAX {
        return Err(StorageError::TooLong);
    }
    Ok(rel)
}

/// What a worker wants logged; the platform and the simulator print it.
pub trait Log {
    fn line(&self, text: &str);
}

/// A log that keeps nothing.
pub struct NoLog;
impl Log for NoLog {
    fn line(&self, _text: &str) {}
}

/// Card lines in the log under the target `card`.
pub struct CardLog;
impl Log for CardLog {
    fn line(&self, text: &str) {
        log::info!(target: "card", "{text}");
    }
}

/// The link from a running job to the queue: progress and the cancel flag.
pub trait JobLink {
    fn progress(&self, done: u64, total: u64);
    fn cancelled(&self) -> bool;
    /// Gives up the CPU for one tick, so that a long job leaves time to the
    /// other tasks of its core.
    fn yield_now(&self) {}
}

/// The card's state and rules. Runs on the storage task.
pub struct Worker<C: CardHw> {
    pub hw: C,
    state: CardState,
    seq: u32,
    polling: bool,
    next_check_us: i64,
    failed_status: u8,
    /// Paths recovered in this boot.
    recovered: Vec<String>,
    /// The cut fault of this boot, if any.
    pub cut_armed: bool,
    log: Box<dyn Log + Send>,
}

impl<C: CardHw> Worker<C> {
    pub fn new(hw: C, log: Box<dyn Log + Send>) -> Self {
        Worker {
            hw,
            state: CardState::Off(OffReason::SafeBoot),
            seq: 0,
            polling: true,
            next_check_us: 0,
            failed_status: 0,
            recovered: Vec::new(),
            cut_armed: false,
            log,
        }
    }

    pub fn state(&self) -> &CardState {
        &self.state
    }

    pub fn seq(&self) -> u32 {
        self.seq
    }

    fn set_state(&mut self, state: CardState) {
        if state != self.state {
            self.log.line(&format!("state {}", state.log_word()));
            self.state = state;
            self.seq = self.seq.wrapping_add(1);
        }
    }

    /// The first mount of a boot; a safe start waits for `Remount`.
    pub fn start(&mut self, safe_boot: bool, now_us: i64) {
        if safe_boot {
            self.set_state(CardState::Off(OffReason::SafeBoot));
            self.seq = self.seq.wrapping_add(1);
        } else {
            self.mount(now_us);
        }
    }

    /// Probe, check sector 0, mount, and recover the root folder.
    pub fn mount(&mut self, now_us: i64) -> CardState {
        if matches!(self.state, CardState::Mounted(_)) {
            return self.state.clone();
        }
        self.failed_status = 0;
        self.next_check_us = now_us + STATUS_EVERY_US;
        match self.hw.probe() {
            Ok(()) => {}
            Err(_) => {
                self.next_check_us = now_us + PROBE_EVERY_US;
                self.set_state(CardState::Absent);
                return self.state.clone();
            }
        }
        let format = match self.hw.read_sector(0) {
            Ok(s0) => {
                let hw = &mut self.hw;
                card_format(&s0, &mut |lba| hw.read_sector(lba).ok())
            }
            Err(_) => {
                // A read error says nothing about the format: probe again
                // later rather than tell the user to format the card.
                self.hw.release();
                self.next_check_us = now_us + PROBE_EVERY_US;
                self.set_state(CardState::Absent);
                return self.state.clone();
            }
        };
        let refused = match format {
            Format::Fat => None,
            Format::ExFat => Some(Unreadable::ExFat),
            Format::None => Some(Unreadable::NoFileSystem),
        };
        if let Some(why) = refused {
            self.hw.release();
            self.next_check_us = now_us + PROBE_EVERY_US;
            self.set_state(CardState::Unreadable(why));
            return self.state.clone();
        }
        match self.hw.mount() {
            Ok(info) => {
                self.set_state(CardState::Mounted(info));
                self.recover_root();
            }
            Err(_) => {
                self.next_check_us = now_us + PROBE_EVERY_US;
                self.set_state(CardState::Unreadable(Unreadable::Damaged));
            }
        }
        self.state.clone()
    }

    fn unmount(&mut self, then: CardState) {
        if matches!(self.state, CardState::Mounted(_))
            && let Err(err) = self.hw.unmount()
        {
            self.log.line(&format!("unmount failed: {err}"));
        }
        self.set_state(then);
    }

    /// The card went away: unmount and say so.
    fn gone(&mut self, now_us: i64) {
        self.log.line(&format!(
            "state gone after {} failed status reads",
            self.failed_status
        ));
        self.unmount(CardState::Absent);
        self.failed_status = 0;
        self.next_check_us = now_us + PROBE_EVERY_US;
    }

    pub fn polling(&self) -> bool {
        self.polling
    }

    /// Polling on or off. Turned on again, the next tick checks the card at
    /// once, so the state reads `Mounted` only after a status read.
    pub fn set_polling(&mut self, on: bool, now_us: i64) {
        if on && !self.polling {
            self.next_check_us = now_us;
        }
        self.polling = on;
    }

    /// The removal poll and the probe for a new card.
    pub fn tick(&mut self, now_us: i64) {
        if !self.polling || now_us < self.next_check_us {
            return;
        }
        match self.state {
            CardState::Mounted(_) => {
                self.next_check_us = now_us + STATUS_EVERY_US;
                if self.hw.status().is_ok() {
                    self.failed_status = 0;
                } else {
                    self.failed_status += 1;
                    if self.failed_status >= 2 {
                        self.gone(now_us);
                    }
                }
            }
            CardState::Absent | CardState::Unreadable(_) => {
                self.next_check_us = now_us + PROBE_EVERY_US;
                let was = self.state.clone();
                if was != CardState::Absent {
                    // An unreadable card stays as it is until it goes.
                    match self.hw.probe() {
                        Ok(_) => self.hw.release(),
                        Err(_) => self.set_state(CardState::Absent),
                    }
                } else {
                    self.mount(now_us);
                }
            }
            _ => {}
        }
    }

    fn mounted(&self) -> Result<(), StorageError> {
        match self.state {
            CardState::Mounted(_) => Ok(()),
            CardState::Unreadable(_) => Err(StorageError::Unreadable),
            CardState::Stuck => Err(StorageError::Stuck),
            _ => Err(StorageError::NoCard),
        }
    }

    /// After a failed call: one status read decides whether the card went.
    fn after_error(&mut self, err: StorageError, now_us: i64) -> StorageError {
        if matches!(err, StorageError::Io(_))
            && matches!(self.state, CardState::Mounted(_))
            && self.hw.status().is_err()
        {
            self.failed_status += 1;
            self.gone(now_us);
            return StorageError::CardGone;
        }
        err
    }

    /// Before the first use of a path in a boot: finish or clear a safe write
    /// that a reset cut.
    fn recover_path(&mut self, rel: &str) {
        if self.recovered.iter().any(|p| p == rel) {
            return;
        }
        self.recover_name(rel);
        self.recovered.push(rel.into());
    }

    fn recover_name(&mut self, rel: &str) {
        let new = format!("{rel}{NEW_ENDING}");
        let old = format!("{rel}{OLD_ENDING}");
        let has = |hw: &mut C, p: &str| hw.stat(p).is_ok();
        let (name_there, old_there, new_there) = (
            has(&mut self.hw, rel),
            has(&mut self.hw, &old),
            has(&mut self.hw, &new),
        );
        if !old_there && !new_there {
            return;
        }
        if !name_there && old_there && new_there {
            // The cut came between the two renames: the new copy is whole.
            if self.hw.rename(&new, rel).is_ok() {
                let _ = self.hw.remove(&old);
                self.log.line(&format!("recovered {rel}"));
            }
            return;
        }
        if new_there {
            let _ = self.hw.remove(&new);
        }
        if old_there {
            let _ = self.hw.remove(&old);
        }
    }

    /// At each mount: each safe-write name in the root folder. No other
    /// folder is walked.
    fn recover_root(&mut self) {
        // The card may be another one than at the last mount.
        self.recovered.clear();
        let Ok((entries, _)) = self.hw.list("", 0, u16::MAX) else {
            return;
        };
        let mut bases: Vec<String> = Vec::new();
        for entry in entries.iter().filter(|e| !e.is_dir) {
            let base = entry
                .name
                .strip_suffix(NEW_ENDING)
                .or_else(|| entry.name.strip_suffix(OLD_ENDING));
            if let Some(base) = base
                && !bases.iter().any(|b| b == base)
            {
                bases.push(base.into());
            }
        }
        for base in bases {
            self.recover_name(&base);
            self.recovered.push(base);
        }
    }

    /// The safe write of design rule 10.
    fn write_atomic(&mut self, rel: &str, data: &[u8]) -> Result<u32, StorageError> {
        self.recover_path(rel);
        let new = format!("{rel}{NEW_ENDING}");
        let old = format!("{rel}{OLD_ENDING}");
        let written = (|| {
            let mut file = self.hw.create(&new)?;
            if let Err(err) = self.hw.write(&mut file, data) {
                self.hw.close(file);
                return Err(err);
            }
            self.hw.finish(file)
        })();
        if let Err(err) = written {
            let _ = self.hw.remove(&new);
            return Err(err);
        }
        self.swap(rel, &new, &old)?;
        Ok(data.len() as u32)
    }

    /// The renames of the safe write, after the new copy is synced.
    fn swap(&mut self, rel: &str, new: &str, old: &str) -> Result<(), StorageError> {
        if self.cut_armed && self.hw.cut(CutPoint::AfterSync) {
            return Err(StorageError::Cancelled);
        }
        let _ = self.hw.remove(old);
        let had_old = match self.hw.rename(rel, old) {
            Ok(()) => true,
            Err(StorageError::NotFound) => false,
            Err(err) => return Err(err),
        };
        if self.cut_armed && self.hw.cut(CutPoint::AfterFirstRename) {
            return Err(StorageError::Cancelled);
        }
        if let Err(err) = self.hw.rename(new, rel) {
            if had_old {
                let _ = self.hw.rename(old, rel);
            }
            return Err(err);
        }
        if had_old {
            let _ = self.hw.remove(old);
        }
        Ok(())
    }

    /// Run one request. `buf` is the lent buffer of a job.
    pub fn handle(
        &mut self,
        request: Request,
        now_us: i64,
        buf: &mut [u8],
        link: &dyn JobLink,
    ) -> Result<Reply, StorageError> {
        let result = self.handle_inner(request, now_us, buf, link);
        match result {
            Err(err) => Err(self.after_error(err, now_us)),
            ok => ok,
        }
    }

    fn handle_inner(
        &mut self,
        request: Request,
        now_us: i64,
        buf: &mut [u8],
        link: &dyn JobLink,
    ) -> Result<Reply, StorageError> {
        match request {
            Request::List { dir, skip, max } => {
                self.mounted()?;
                let rel = clean_path(&dir)?;
                let (entries, more) = self.hw.list(&rel, skip, max)?;
                Ok(Reply::List { entries, more })
            }
            Request::Count { dir } => {
                self.mounted()?;
                let rel = clean_path(&dir)?;
                Ok(Reply::Count(self.hw.count(&rel)?))
            }
            Request::Stat { path } => {
                self.mounted()?;
                let rel = clean_path(&path)?;
                self.recover_path(&rel);
                Ok(Reply::Stat(self.hw.stat(&rel)?))
            }
            Request::Read { path, offset, len } => {
                self.mounted()?;
                let rel = clean_path(&path)?;
                self.recover_path(&rel);
                let len = len.min(READ_MAX) as usize;
                let mut bytes = vec![0u8; len];
                let n = self.hw.read_at(&rel, offset, &mut bytes)?;
                bytes.truncate(n);
                Ok(Reply::Data {
                    bytes,
                    eof: n < len,
                })
            }
            Request::WriteAtomic { path, data } => {
                self.mounted()?;
                let rel = write_path(&path)?;
                Ok(Reply::Written {
                    bytes: self.write_atomic(&rel, &data)?,
                })
            }
            Request::Remove { path } => {
                self.mounted()?;
                let rel = write_path(&path)?;
                self.recover_path(&rel);
                if self.hw.stat(&rel)?.is_dir {
                    return Err(StorageError::BadName);
                }
                self.hw.remove(&rel)?;
                Ok(Reply::Removed)
            }
            Request::Space => {
                self.mounted()?;
                let (free_mb, total_mb) = self.hw.space()?;
                Ok(Reply::Space { free_mb, total_mb })
            }
            Request::Remount | Request::Resume => {
                if matches!(self.state, CardState::Mounted(_)) {
                    return Ok(Reply::State(self.state.clone()));
                }
                self.log.line("resumed");
                Ok(Reply::State(self.mount(now_us)))
            }
            Request::Pause | Request::Quiesce => {
                self.unmount(CardState::Paused);
                self.log.line("paused");
                Ok(Reply::Paused)
            }
            Request::Job(job) if buf.is_empty() => {
                // A zero-length buffer would read every file as empty.
                self.log.line("job refused: no job buffer");
                Ok(Reply::JobDone {
                    job,
                    result: Err(StorageError::Io(-1)),
                })
            }
            Request::Job(mut job) => {
                let result = {
                    let mut io = WorkerIo {
                        worker: self,
                        buf,
                        files: Vec::new(),
                        link,
                    };
                    let result = job.run(&mut io);
                    io.close_all();
                    result
                };
                Ok(Reply::JobDone { job, result })
            }
        }
    }
}

enum OpenFile<F> {
    Read(F),
    /// A created file and its final path.
    Write(F, String),
}

struct WorkerIo<'a, C: CardHw> {
    worker: &'a mut Worker<C>,
    buf: &'a mut [u8],
    files: Vec<Option<OpenFile<C::File>>>,
    link: &'a dyn JobLink,
}

impl<C: CardHw> WorkerIo<'_, C> {
    fn slot(&mut self) -> Result<u8, StorageError> {
        if let Some(i) = self.files.iter().position(|f| f.is_none()) {
            return Ok(i as u8);
        }
        if self.files.len() >= JOB_FILES {
            return Err(StorageError::Busy);
        }
        self.files.push(None);
        Ok((self.files.len() - 1) as u8)
    }

    fn put(&mut self, at: u8, file: OpenFile<C::File>) {
        if let Some(slot) = self.files.get_mut(at as usize) {
            *slot = Some(file);
        }
    }

    fn take(&mut self, id: FileId) -> Option<OpenFile<C::File>> {
        self.files.get_mut(id.0 as usize).and_then(|f| f.take())
    }

    fn close_all(&mut self) {
        for i in 0..self.files.len() {
            self.close(FileId(i as u8));
        }
    }
}

impl<C: CardHw> JobIo for WorkerIo<'_, C> {
    fn card(&self) -> CardState {
        self.worker.state.clone()
    }

    fn open(&mut self, path: &str) -> Result<(FileId, u64), StorageError> {
        self.worker.mounted()?;
        let rel = clean_path(path)?;
        self.worker.recover_path(&rel);
        let at = self.slot()?;
        let (file, size) = self.worker.hw.open(&rel)?;
        self.put(at, OpenFile::Read(file));
        Ok((FileId(at), size))
    }

    fn read_next(&mut self, id: FileId) -> Result<&[u8], StorageError> {
        if self.link.cancelled() {
            return Err(StorageError::Cancelled);
        }
        self.link.yield_now();
        let hw = &mut self.worker.hw;
        let n = match self.files.get_mut(id.0 as usize) {
            Some(Some(OpenFile::Read(file))) => hw.read_next(file, self.buf)?,
            _ => return Err(StorageError::NotFound),
        };
        Ok(self.buf.get(..n).unwrap_or(&[]))
    }

    fn create(&mut self, path: &str) -> Result<FileId, StorageError> {
        self.worker.mounted()?;
        let rel = write_path(path)?;
        self.worker.recover_path(&rel);
        let at = self.slot()?;
        let file = self.worker.hw.create(&format!("{rel}{NEW_ENDING}"))?;
        self.put(at, OpenFile::Write(file, rel));
        Ok(FileId(at))
    }

    fn write(&mut self, id: FileId, bytes: &[u8]) -> Result<(), StorageError> {
        if self.link.cancelled() {
            return Err(StorageError::Cancelled);
        }
        let hw = &mut self.worker.hw;
        match self.files.get_mut(id.0 as usize) {
            Some(Some(OpenFile::Write(file, _))) => hw.write(file, bytes),
            _ => Err(StorageError::NotFound),
        }
    }

    fn commit(&mut self, id: FileId) -> Result<(), StorageError> {
        match self.take(id) {
            Some(OpenFile::Write(file, rel)) => {
                let new = format!("{rel}{NEW_ENDING}");
                if let Err(err) = self.worker.hw.finish(file) {
                    let _ = self.worker.hw.remove(&new);
                    return Err(err);
                }
                let old = format!("{rel}{OLD_ENDING}");
                self.worker.swap(&rel, &new, &old)
            }
            Some(OpenFile::Read(file)) => {
                self.worker.hw.close(file);
                Err(StorageError::BadName)
            }
            None => Err(StorageError::NotFound),
        }
    }

    fn close(&mut self, id: FileId) {
        match self.take(id) {
            Some(OpenFile::Read(file)) => self.worker.hw.close(file),
            Some(OpenFile::Write(file, rel)) => {
                self.worker.hw.close(file);
                let _ = self.worker.hw.remove(&format!("{rel}{NEW_ENDING}"));
            }
            None => {}
        }
    }

    fn progress(&mut self, done: u64, total: u64) {
        self.link.progress(done, total);
    }

    fn cancelled(&self) -> bool {
        self.link.cancelled()
    }
}

/// The call the worker runs now.
struct InFlight {
    ticket: Ticket,
    limit_s: u32,
    is_job: bool,
    progress_us: i64,
    progress: Option<Progress>,
    cancel: bool,
}

/// What `Queue::check` saw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Watch {
    Fine,
    /// The call in flight just passed its limit.
    BecameStuck {
        ticket: Ticket,
        secs: u32,
    },
}

/// The requests, the replies, the call in flight and the stuck detector. The
/// main task's side of the service.
pub struct Queue {
    next: u32,
    waiting: VecDeque<(Ticket, Request)>,
    replies: Vec<(Ticket, Result<Reply, StorageError>)>,
    in_flight: Option<InFlight>,
    state: CardState,
    seq: u32,
    /// The worker's seq at the last publish. The queue's own seq also rises
    /// for stuck and unstuck, so the two differ.
    worker_seq: u32,
    stuck_since_us: Option<i64>,
    /// The worker's state while the card reads stuck.
    behind_stuck: Option<CardState>,
}

impl Default for Queue {
    fn default() -> Self {
        Queue {
            next: 1,
            waiting: VecDeque::new(),
            replies: Vec::new(),
            in_flight: None,
            state: CardState::Off(OffReason::SafeBoot),
            seq: 0,
            worker_seq: 0,
            stuck_since_us: None,
            behind_stuck: None,
        }
    }
}

impl Queue {
    pub fn state(&self) -> CardState {
        self.state.clone()
    }

    pub fn seq(&self) -> u32 {
        self.seq
    }

    /// The worker's state and its change count.
    pub fn publish(&mut self, state: CardState, seq: u32) {
        if self.stuck_since_us.is_some() {
            self.behind_stuck = Some(state);
            return;
        }
        if state != self.state || seq != self.worker_seq {
            self.state = state;
            self.worker_seq = seq;
            self.seq = self.seq.wrapping_add(1);
        }
    }

    pub fn submit(&mut self, request: Request) -> Result<Ticket, StorageError> {
        if self.stuck_since_us.is_some() {
            return Err(StorageError::Stuck);
        }
        let job_running = self.in_flight.as_ref().is_some_and(|f| f.is_job);
        if matches!(request, Request::Pause) && job_running {
            return Err(StorageError::Busy);
        }
        let quiesce = matches!(request, Request::Quiesce);
        // A quiesce comes before a sleep or a restart: it never waits behind
        // other requests, and no job outlives it.
        if !quiesce && self.waiting.len() >= QUEUE_DEPTH {
            return Err(StorageError::Busy);
        }
        if quiesce {
            if let Some(f) = self.in_flight.as_mut().filter(|f| f.is_job) {
                f.cancel = true;
            }
            let (jobs, rest) = core::mem::take(&mut self.waiting)
                .into_iter()
                .partition::<VecDeque<_>, _>(|(_, r)| matches!(r, Request::Job(_)));
            self.waiting = rest;
            for (t, _) in jobs {
                self.replies.push((t, Err(StorageError::Cancelled)));
            }
        }
        let ticket = Ticket(self.next);
        self.next = self.next.wrapping_add(1).max(1);
        if quiesce {
            self.waiting.push_front((ticket, request));
        } else {
            self.waiting.push_back((ticket, request));
        }
        Ok(ticket)
    }

    pub fn poll(&mut self, ticket: Ticket) -> Option<Result<Reply, StorageError>> {
        let at = self.replies.iter().position(|(t, _)| *t == ticket)?;
        Some(self.replies.swap_remove(at).1)
    }

    pub fn progress(&self, ticket: Ticket) -> Option<Progress> {
        self.in_flight
            .as_ref()
            .filter(|f| f.ticket == ticket)
            .and_then(|f| f.progress)
    }

    pub fn cancel(&mut self, ticket: Ticket) {
        self.waiting.retain(|(t, _)| *t != ticket);
        self.replies.retain(|(t, _)| *t != ticket);
        if let Some(f) = self.in_flight.as_mut().filter(|f| f.ticket == ticket) {
            f.cancel = true;
        }
    }

    /// The worker takes the next request.
    pub fn take_next(&mut self, now_us: i64) -> Option<(Ticket, Request)> {
        if self.in_flight.is_some() {
            return None;
        }
        let (ticket, request) = self.waiting.pop_front()?;
        self.in_flight = Some(InFlight {
            ticket,
            limit_s: request.limit_s(),
            is_job: matches!(request, Request::Job(_)),
            progress_us: now_us,
            progress: None,
            cancel: false,
        });
        Some((ticket, request))
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// A job's progress; it restarts the no-progress time.
    pub fn job_progress(&mut self, done: u64, total: u64, now_us: i64) {
        if let Some(f) = self.in_flight.as_mut() {
            f.progress = Some(Progress { done, total });
            f.progress_us = now_us;
        }
    }

    pub fn cancelled(&self) -> bool {
        self.in_flight.as_ref().is_some_and(|f| f.cancel)
    }

    /// The worker is done with a request. Ok: the seconds the card was stuck,
    /// if it was.
    pub fn finish(
        &mut self,
        ticket: Ticket,
        result: Result<Reply, StorageError>,
        state: CardState,
        seq: u32,
        now_us: i64,
    ) -> Option<u32> {
        let was_cancelled = self
            .in_flight
            .take()
            .is_some_and(|f| f.ticket == ticket && f.cancel);
        let unstuck = self
            .stuck_since_us
            .take()
            .map(|since| ((now_us - since) / 1_000_000) as u32);
        self.behind_stuck = None;
        // A cancelled job still comes back, so that its owner gets it.
        if !was_cancelled || matches!(result, Ok(Reply::JobDone { .. })) {
            self.replies.push((ticket, result));
        }
        self.publish(state, seq);
        if unstuck.is_some() {
            self.seq = self.seq.wrapping_add(1);
        }
        unstuck
    }

    /// The stuck detector: run it from the main task.
    pub fn check(&mut self, now_us: i64) -> Watch {
        let Some(f) = self.in_flight.as_ref() else {
            return Watch::Fine;
        };
        if self.stuck_since_us.is_some() {
            return Watch::Fine;
        }
        let quiet_s = (now_us - f.progress_us) / 1_000_000;
        if quiet_s >= i64::from(f.limit_s) {
            let ticket = f.ticket;
            self.stuck_since_us = Some(f.progress_us);
            self.behind_stuck = Some(self.state.clone());
            self.state = CardState::Stuck;
            self.seq = self.seq.wrapping_add(1);
            return Watch::BecameStuck {
                ticket,
                secs: quiet_s as u32,
            };
        }
        Watch::Fine
    }

    /// True while a request waits or runs.
    pub fn busy(&self) -> bool {
        self.in_flight.is_some() || !self.waiting.is_empty()
    }
}

/// The service run inline: each call of `poll` runs the waiting requests on
/// the calling thread. For the simulator and the host tests.
pub struct LocalStorage<C: CardHw> {
    queue: RefCell<Queue>,
    worker: RefCell<Worker<C>>,
    buf: RefCell<Vec<u8>>,
    now: fn() -> i64,
}

struct LocalLink<'a> {
    queue: &'a RefCell<Queue>,
    now: fn() -> i64,
}

impl JobLink for LocalLink<'_> {
    fn progress(&self, done: u64, total: u64) {
        self.queue
            .borrow_mut()
            .job_progress(done, total, (self.now)());
    }
    fn cancelled(&self) -> bool {
        self.queue.borrow().cancelled()
    }
}

impl<C: CardHw> LocalStorage<C> {
    /// Starts the worker: a safe start leaves the card off.
    pub fn new(hw: C, safe_boot: bool, now: fn() -> i64, log: Box<dyn Log + Send>) -> Self {
        let mut worker = Worker::new(hw, log);
        worker.start(safe_boot, now());
        let mut queue = Queue::default();
        queue.publish(worker.state().clone(), worker.seq());
        LocalStorage {
            queue: RefCell::new(queue),
            worker: RefCell::new(worker),
            buf: RefCell::new(vec![0u8; JOB_BUFFER_BYTES]),
            now,
        }
    }

    /// Run every waiting request, then the removal poll.
    pub fn pump(&self) {
        loop {
            let now = (self.now)();
            let Some((ticket, request)) = self.queue.borrow_mut().take_next(now) else {
                break;
            };
            let link = LocalLink {
                queue: &self.queue,
                now: self.now,
            };
            let mut worker = self.worker.borrow_mut();
            let result = worker.handle(request, now, &mut self.buf.borrow_mut(), &link);
            let (state, seq) = (worker.state().clone(), worker.seq());
            drop(worker);
            self.queue
                .borrow_mut()
                .finish(ticket, result, state, seq, (self.now)());
        }
        let mut worker = self.worker.borrow_mut();
        worker.tick((self.now)());
        let (state, seq) = (worker.state().clone(), worker.seq());
        drop(worker);
        self.queue.borrow_mut().publish(state, seq);
    }

    pub fn worker(&self) -> core::cell::RefMut<'_, Worker<C>> {
        self.worker.borrow_mut()
    }
}

impl<C: CardHw> Storage for LocalStorage<C> {
    fn state(&self) -> CardState {
        self.queue.borrow().state()
    }
    fn state_seq(&self) -> u32 {
        self.queue.borrow().seq()
    }
    fn submit(&self, request: Request) -> Result<Ticket, StorageError> {
        self.queue.borrow_mut().submit(request)
    }
    fn poll(&self, ticket: Ticket) -> Option<Result<Reply, StorageError>> {
        self.pump();
        self.queue.borrow_mut().poll(ticket)
    }
    fn progress(&self, ticket: Ticket) -> Option<Progress> {
        self.queue.borrow().progress(ticket)
    }
    fn cancel(&self, ticket: Ticket) {
        self.queue.borrow_mut().cancel(ticket);
    }
    fn set_polling(&self, on: bool) {
        self.worker.borrow_mut().set_polling(on, (self.now)());
    }
}

/// A short name for an error, for log lines.
pub fn error_word(err: StorageError) -> String {
    match err {
        StorageError::Io(code) => format!("io error {code}"),
        other => format!("{other:?}").to_ascii_lowercase(),
    }
}

impl core::fmt::Display for StorageError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&error_word(*self))
    }
}

#[cfg(test)]
mod tests;
