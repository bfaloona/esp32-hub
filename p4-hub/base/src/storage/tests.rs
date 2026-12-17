use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use core::cell::Cell;

use super::*;

/// A card in memory with failures to switch on.
pub struct FakeCard {
    pub files: BTreeMap<String, Vec<u8>>,
    pub dirs: BTreeSet<String>,
    pub present: bool,
    pub sector0: [u8; 512],
    pub mount_fails: bool,
    pub mounted: bool,
    /// Status reads that fail from now on, until set back.
    pub status_fails: bool,
    /// Calls that touch the card: none may come while polling is off.
    pub traffic: u32,
    /// The safe write stops at this cut.
    pub cut_at: Option<CutPoint>,
    /// Every read of a sector fails.
    pub sector_fails: bool,
    /// The next rename onto this name fails, once.
    pub rename_onto_fails: Option<String>,
}

fn fat32_boot_sector() -> [u8; 512] {
    let mut s = [0u8; 512];
    s[82..90].copy_from_slice(b"FAT32   ");
    s[510] = 0x55;
    s[511] = 0xAA;
    s
}

fn exfat_boot_sector() -> [u8; 512] {
    let mut s = [0u8; 512];
    s[3..11].copy_from_slice(b"EXFAT   ");
    s[510] = 0x55;
    s[511] = 0xAA;
    s
}

impl Default for FakeCard {
    fn default() -> Self {
        FakeCard {
            files: BTreeMap::new(),
            dirs: BTreeSet::new(),
            present: true,
            sector0: fat32_boot_sector(),
            mount_fails: false,
            mounted: false,
            status_fails: false,
            traffic: 0,
            cut_at: None,
            sector_fails: false,
            rename_onto_fails: None,
        }
    }
}

pub struct FakeFile {
    path: String,
    pos: usize,
    data: Vec<u8>,
}

impl FakeCard {
    fn live(&mut self) -> Result<(), StorageError> {
        self.traffic += 1;
        if self.present && self.mounted {
            Ok(())
        } else {
            Err(StorageError::Io(-1))
        }
    }

    fn parent_of(path: &str) -> &str {
        path.rsplit_once('/').map_or("", |(p, _)| p)
    }

    fn children(&self, dir: &str) -> Vec<Entry> {
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let mut out = Vec::new();
        for d in &self.dirs {
            if let Some(rest) = d.strip_prefix(&prefix)
                && !rest.is_empty()
                && !rest.contains('/')
            {
                out.push(Entry {
                    name: rest.into(),
                    size: 0,
                    is_dir: true,
                });
            }
        }
        for (f, data) in &self.files {
            if let Some(rest) = f.strip_prefix(&prefix)
                && !rest.contains('/')
            {
                out.push(Entry {
                    name: rest.into(),
                    size: data.len() as u64,
                    is_dir: false,
                });
            }
        }
        out
    }
}

impl CardHw for FakeCard {
    type File = FakeFile;

    fn probe(&mut self) -> Result<(), i32> {
        self.traffic += 1;
        if self.present { Ok(()) } else { Err(-1) }
    }
    fn read_sector(&mut self, lba: u32) -> Result<[u8; 512], i32> {
        if lba == 0 && !self.sector_fails {
            Ok(self.sector0)
        } else {
            Err(-1)
        }
    }
    fn release(&mut self) {}
    fn mount(&mut self) -> Result<CardInfo, i32> {
        if self.mount_fails {
            return Err(-1);
        }
        self.mounted = true;
        Ok(CardInfo {
            size_mb: 8000,
            clock_khz: 20000,
        })
    }
    fn unmount(&mut self) -> Result<(), i32> {
        self.mounted = false;
        Ok(())
    }
    fn status(&mut self) -> Result<(), i32> {
        self.traffic += 1;
        if self.present && !self.status_fails {
            Ok(())
        } else {
            Err(-1)
        }
    }
    fn list(&mut self, dir: &str, skip: u32, max: u16) -> Result<(Vec<Entry>, bool), StorageError> {
        self.live()?;
        if !dir.is_empty() && !self.dirs.contains(dir) {
            return Err(StorageError::NotFound);
        }
        let all = self.children(dir);
        let page: Vec<Entry> = all
            .iter()
            .skip(skip as usize)
            .take(max as usize)
            .cloned()
            .collect();
        let more = (skip as usize + page.len()) < all.len();
        Ok((page, more))
    }
    fn count(&mut self, dir: &str) -> Result<u32, StorageError> {
        self.live()?;
        Ok(self.children(dir).len() as u32)
    }
    fn stat(&mut self, path: &str) -> Result<Entry, StorageError> {
        self.live()?;
        let name: String = path.rsplit('/').next().unwrap_or("").into();
        if let Some(d) = self.files.get(path) {
            Ok(Entry {
                name,
                size: d.len() as u64,
                is_dir: false,
            })
        } else if self.dirs.contains(path) {
            Ok(Entry {
                name,
                size: 0,
                is_dir: true,
            })
        } else {
            Err(StorageError::NotFound)
        }
    }
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        self.live()?;
        let data = self.files.get(path).ok_or(StorageError::NotFound)?;
        let start = (offset as usize).min(data.len());
        let n = (data.len() - start).min(buf.len());
        buf[..n].copy_from_slice(&data[start..start + n]);
        Ok(n)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), StorageError> {
        self.live()?;
        if self.rename_onto_fails.as_deref() == Some(to) {
            self.rename_onto_fails = None;
            return Err(StorageError::Io(5));
        }
        if self.files.contains_key(to) {
            return Err(StorageError::Exists);
        }
        let data = self.files.remove(from).ok_or(StorageError::NotFound)?;
        self.files.insert(to.into(), data);
        Ok(())
    }
    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        self.live()?;
        self.files
            .remove(path)
            .map(|_| ())
            .ok_or(StorageError::NotFound)
    }
    fn space(&mut self) -> Result<(u32, u32), StorageError> {
        self.live()?;
        Ok((7000, 8000))
    }
    fn open(&mut self, path: &str) -> Result<(FakeFile, u64), StorageError> {
        self.live()?;
        let data = self.files.get(path).ok_or(StorageError::NotFound)?.clone();
        let size = data.len() as u64;
        Ok((
            FakeFile {
                path: path.into(),
                pos: 0,
                data,
            },
            size,
        ))
    }
    fn read_next(&mut self, file: &mut FakeFile, buf: &mut [u8]) -> Result<usize, StorageError> {
        self.live()?;
        let n = (file.data.len() - file.pos).min(buf.len());
        buf[..n].copy_from_slice(&file.data[file.pos..file.pos + n]);
        file.pos += n;
        Ok(n)
    }
    fn create(&mut self, path: &str) -> Result<FakeFile, StorageError> {
        self.live()?;
        let parent = Self::parent_of(path);
        if !parent.is_empty() && !self.dirs.contains(parent) {
            return Err(StorageError::NotFound);
        }
        self.files.insert(path.into(), Vec::new());
        Ok(FakeFile {
            path: path.into(),
            pos: 0,
            data: Vec::new(),
        })
    }
    fn write(&mut self, file: &mut FakeFile, bytes: &[u8]) -> Result<(), StorageError> {
        self.live()?;
        file.data.extend_from_slice(bytes);
        Ok(())
    }
    fn finish(&mut self, file: FakeFile) -> Result<(), StorageError> {
        self.live()?;
        self.files.insert(file.path, file.data);
        Ok(())
    }
    fn close(&mut self, _file: FakeFile) {}
    fn cut(&mut self, point: CutPoint) -> bool {
        self.cut_at == Some(point)
    }
}

struct TestLink {
    cancel: Cell<bool>,
    progress: Cell<Option<(u64, u64)>>,
}

impl TestLink {
    fn new() -> Self {
        TestLink {
            cancel: Cell::new(false),
            progress: Cell::new(None),
        }
    }
}

impl JobLink for TestLink {
    fn progress(&self, done: u64, total: u64) {
        self.progress.set(Some((done, total)));
    }
    fn cancelled(&self) -> bool {
        self.cancel.get()
    }
}

fn worker(card: FakeCard) -> Worker<FakeCard> {
    let mut w = Worker::new(card, Box::new(NoLog));
    w.start(false, 0);
    w
}

fn run(w: &mut Worker<FakeCard>, request: Request) -> Result<Reply, StorageError> {
    let mut buf = vec![0u8; 4096];
    w.handle(request, 0, &mut buf, &TestLink::new())
}

fn names(reply: Result<Reply, StorageError>) -> Vec<String> {
    match reply {
        Ok(Reply::List { entries, .. }) => entries.into_iter().map(|e| e.name).collect(),
        _ => Vec::new(),
    }
}

fn card_with(files: &[(&str, &[u8])]) -> FakeCard {
    let mut card = FakeCard::default();
    for (path, data) in files {
        let mut parent = FakeCard::parent_of(path);
        while !parent.is_empty() {
            card.dirs.insert(parent.into());
            parent = FakeCard::parent_of(parent);
        }
        card.files.insert((*path).into(), data.to_vec());
    }
    card
}

// States

#[test]
fn a_missing_card_gives_absent() {
    let w = worker(FakeCard {
        present: false,
        ..Default::default()
    });
    assert_eq!(*w.state(), CardState::Absent);
}

#[test]
fn a_card_with_no_fat_gives_unreadable_and_is_never_formatted() {
    let w = worker(FakeCard {
        sector0: [0; 512],
        ..Default::default()
    });
    assert_eq!(*w.state(), CardState::Unreadable(Unreadable::NoFileSystem));
    assert!(!w.hw.mounted);
    assert!(w.hw.files.is_empty());
}

#[test]
fn an_exfat_sector_0_gives_the_exfat_message() {
    let w = worker(FakeCard {
        sector0: exfat_boot_sector(),
        ..Default::default()
    });
    assert_eq!(*w.state(), CardState::Unreadable(Unreadable::ExFat));
    assert!(w.state().message().contains("exFAT"));
}

#[test]
fn a_partition_table_is_read_through_to_the_partition() {
    let mut mbr = [0u8; 512];
    mbr[0x1C2] = 0x0B;
    mbr[0x1C6..0x1CA].copy_from_slice(&8192u32.to_le_bytes());
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    let fat = fat32_boot_sector();
    assert_eq!(
        card_format(&mbr, &mut |lba| (lba == 8192).then_some(fat)),
        Format::Fat
    );
    assert_eq!(card_format(&mbr, &mut |_| None), Format::None);
}

#[test]
fn a_fat_card_whose_mount_fails_gives_damaged() {
    let w = worker(FakeCard {
        mount_fails: true,
        ..Default::default()
    });
    assert_eq!(*w.state(), CardState::Unreadable(Unreadable::Damaged));
}

#[test]
fn a_new_card_is_found_by_the_next_probe() {
    let mut w = worker(FakeCard {
        present: false,
        ..Default::default()
    });
    w.hw.present = true;
    w.tick(PROBE_EVERY_US - 1);
    assert_eq!(*w.state(), CardState::Absent);
    w.tick(PROBE_EVERY_US);
    assert!(matches!(w.state(), CardState::Mounted(_)));
}

#[test]
fn the_state_seq_rises_on_each_change() {
    let mut w = worker(FakeCard::default());
    let first = w.seq();
    w.hw.present = false;
    w.tick(STATUS_EVERY_US);
    w.tick(2 * STATUS_EVERY_US);
    assert_eq!(*w.state(), CardState::Absent);
    assert!(w.seq() > first);
}

// Removal

#[test]
fn a_card_pulled_during_a_listing_ends_the_request_with_card_gone() {
    let mut w = worker(card_with(&[("a.txt", b"x")]));
    w.hw.present = false;
    assert_eq!(
        run(
            &mut w,
            Request::List {
                dir: "/".into(),
                skip: 0,
                max: 10
            }
        )
        .err(),
        Some(StorageError::CardGone)
    );
    assert_eq!(*w.state(), CardState::Absent);
}

#[test]
fn two_failed_status_reads_unmount_the_card() {
    let mut w = worker(FakeCard::default());
    w.hw.status_fails = true;
    w.tick(STATUS_EVERY_US);
    assert!(matches!(w.state(), CardState::Mounted(_)));
    w.tick(2 * STATUS_EVERY_US);
    assert_eq!(*w.state(), CardState::Absent);
    assert!(!w.hw.mounted);
}

#[test]
fn no_card_traffic_while_polling_is_off() {
    let mut w = worker(FakeCard::default());
    w.set_polling(false, 0);
    let before = w.hw.traffic;
    for i in 1..20 {
        w.tick(i * STATUS_EVERY_US);
    }
    assert_eq!(w.hw.traffic, before);
    w.set_polling(true, 40 * STATUS_EVERY_US);
    w.tick(40 * STATUS_EVERY_US);
    assert_eq!(w.hw.traffic, before + 1);
}

// Stuck and busy

fn list_request() -> Request {
    Request::List {
        dir: String::new(),
        skip: 0,
        max: 10,
    }
}

#[test]
fn a_request_with_no_progress_past_its_limit_gives_stuck() {
    let mut q = Queue::default();
    let t = q.submit(list_request()).unwrap();
    q.take_next(0).unwrap();
    assert_eq!(q.check(29_000_000), Watch::Fine);
    assert_eq!(
        q.check(30_000_000),
        Watch::BecameStuck {
            ticket: t,
            secs: 30
        }
    );
    assert_eq!(q.state(), CardState::Stuck);
    assert_eq!(q.submit(list_request()).err(), Some(StorageError::Stuck));
}

#[test]
fn stuck_clears_when_the_call_returns() {
    let mut q = Queue::default();
    let t = q.submit(list_request()).unwrap();
    q.take_next(0).unwrap();
    q.check(31_000_000);
    let mounted = CardState::Mounted(CardInfo {
        size_mb: 1,
        clock_khz: 1,
    });
    let unstuck = q.finish(t, Ok(Reply::Count(0)), mounted.clone(), 1, 40_000_000);
    assert_eq!(unstuck, Some(40));
    assert_eq!(q.state(), mounted);
    assert!(q.submit(list_request()).is_ok());
}

struct Spin {
    limit: u32,
}
impl Job for Spin {
    fn run(&mut self, _io: &mut dyn JobIo) -> Result<(), StorageError> {
        Ok(())
    }
    fn no_progress_limit_s(&self) -> u32 {
        self.limit
    }
    fn into_any(self: Box<Self>) -> Box<dyn core::any::Any> {
        self
    }
}

#[test]
fn a_job_sets_its_own_limit() {
    let mut q = Queue::default();
    q.submit(Request::Job(Box::new(Spin { limit: 90 })))
        .unwrap();
    q.take_next(0).unwrap();
    assert_eq!(q.check(60_000_000), Watch::Fine);
    q.job_progress(1, 2, 60_000_000);
    assert_eq!(q.check(149_000_000), Watch::Fine);
    assert!(matches!(q.check(150_000_000), Watch::BecameStuck { .. }));
}

#[test]
fn a_full_queue_gives_busy() {
    let mut q = Queue::default();
    for _ in 0..QUEUE_DEPTH {
        q.submit(list_request()).unwrap();
    }
    assert_eq!(q.submit(list_request()).err(), Some(StorageError::Busy));
}

#[test]
fn cancel_drops_a_queued_request() {
    let mut q = Queue::default();
    let t = q.submit(list_request()).unwrap();
    q.cancel(t);
    assert_eq!(q.waiting(), 0);
    assert!(q.take_next(0).is_none());
}

// Files

#[test]
fn a_read_returns_parts_and_marks_the_end() {
    let data: Vec<u8> = (0..100u8).collect();
    let mut w = worker(card_with(&[("d/f.bin", &data)]));
    match run(
        &mut w,
        Request::Read {
            path: "/d/f.bin".into(),
            offset: 0,
            len: 60,
        },
    ) {
        Ok(Reply::Data { bytes, eof }) => assert!(bytes == data[..60] && !eof),
        _ => panic!("no data"),
    }
    match run(
        &mut w,
        Request::Read {
            path: "d/f.bin".into(),
            offset: 60,
            len: 60,
        },
    ) {
        Ok(Reply::Data { bytes, eof }) => assert!(bytes == data[60..] && eof),
        _ => panic!("no data"),
    }
}

#[test]
fn a_listing_pages_with_skip_and_max() {
    let mut w = worker(card_with(&[("a", b""), ("b", b""), ("c", b"")]));
    match run(
        &mut w,
        Request::List {
            dir: "".into(),
            skip: 0,
            max: 2,
        },
    ) {
        Ok(Reply::List { entries, more }) => assert!(entries.len() == 2 && more),
        _ => panic!("no list"),
    }
    match run(
        &mut w,
        Request::List {
            dir: "".into(),
            skip: 2,
            max: 2,
        },
    ) {
        Ok(Reply::List { entries, more }) => assert!(entries.len() == 1 && !more),
        _ => panic!("no list"),
    }
}

#[test]
fn a_count_matches_the_listing() {
    let mut w = worker(card_with(&[("x/a", b""), ("x/b", b""), ("x/y/c", b"")]));
    let listed = names(run(
        &mut w,
        Request::List {
            dir: "x".into(),
            skip: 0,
            max: 100,
        },
    ));
    assert!(
        matches!(run(&mut w, Request::Count { dir: "x".into() }), Ok(Reply::Count(n)) if n as usize == listed.len())
    );
}

#[test]
fn utf8_names_round_trip_up_to_255_bytes() {
    let mut w = worker(FakeCard::default());
    let cjk = "日".repeat(83); // 249 bytes, room for the safe write's ending
    for name in ["Привет.txt", "テスト.txt", "🙂 smile.txt", cjk.as_str()] {
        assert!(
            matches!(
                run(
                    &mut w,
                    Request::WriteAtomic {
                        path: name.into(),
                        data: vec![1]
                    }
                ),
                Ok(Reply::Written { bytes: 1 })
            ),
            "{name}"
        );
    }
    let listed = names(run(&mut w, list_request()));
    for name in ["Привет.txt", "テスト.txt", "🙂 smile.txt", cjk.as_str()] {
        assert!(listed.iter().any(|n| n == name));
    }
}

#[test]
fn a_name_over_255_bytes_is_refused() {
    let mut w = worker(FakeCard::default());
    let long = "日".repeat(84); // 252 bytes: with ".p4new", over 255
    assert_eq!(
        run(
            &mut w,
            Request::WriteAtomic {
                path: long,
                data: vec![]
            }
        )
        .err(),
        Some(StorageError::TooLong)
    );
    assert_eq!(
        clean_path(&"a".repeat(256)).err(),
        Some(StorageError::TooLong)
    );
}

#[test]
fn a_path_with_dot_dot_or_a_bad_character_is_refused() {
    for bad in ["../x", "a/../b", "a//b", "a/./b", "a:b", "a*b", "a\u{1}b"] {
        assert_eq!(clean_path(bad).err(), Some(StorageError::BadName), "{bad}");
    }
    assert_eq!(write_path("f.p4new").err(), Some(StorageError::BadName));
    assert_eq!(write_path("f.p4old").err(), Some(StorageError::BadName));
}

#[test]
fn a_remove_deletes_one_file_and_never_a_folder() {
    let mut w = worker(card_with(&[("d/f", b"1")]));
    assert_eq!(
        run(&mut w, Request::Remove { path: "d".into() }).err(),
        Some(StorageError::BadName)
    );
    assert!(matches!(
        run(&mut w, Request::Remove { path: "d/f".into() }),
        Ok(Reply::Removed)
    ));
    assert!(w.hw.dirs.contains("d") && w.hw.files.is_empty());
}

// Safe write

#[test]
fn a_safe_write_replaces_an_existing_file() {
    let mut w = worker(card_with(&[("s.bin", b"old")]));
    assert!(
        run(
            &mut w,
            Request::WriteAtomic {
                path: "s.bin".into(),
                data: b"new".to_vec()
            }
        )
        .is_ok()
    );
    assert_eq!(
        w.hw.files.get("s.bin").map(Vec::as_slice),
        Some(&b"new"[..])
    );
    assert_eq!(w.hw.files.len(), 1);
}

fn cut_then_reboot(point: CutPoint) -> FakeCard {
    let mut card = card_with(&[("s.bin", b"old")]);
    card.cut_at = Some(point);
    let mut w = worker(card);
    w.cut_armed = true;
    let _ = run(
        &mut w,
        Request::WriteAtomic {
            path: "s.bin".into(),
            data: b"new".to_vec(),
        },
    );
    let mut card = w.hw;
    card.cut_at = None;
    card.mounted = false;
    // The next boot mounts and recovers the root folder.
    worker(card).hw
}

#[test]
fn a_cut_after_the_sync_keeps_the_old_file() {
    let card = cut_then_reboot(CutPoint::AfterSync);
    assert_eq!(
        card.files.get("s.bin").map(Vec::as_slice),
        Some(&b"old"[..])
    );
    assert_eq!(card.files.len(), 1);
}

#[test]
fn a_cut_after_the_first_rename_gives_the_new_file() {
    let card = cut_then_reboot(CutPoint::AfterFirstRename);
    assert_eq!(
        card.files.get("s.bin").map(Vec::as_slice),
        Some(&b"new"[..])
    );
    assert_eq!(card.files.len(), 1);
}

#[test]
fn a_failed_write_removes_its_new_file() {
    let mut w = worker(FakeCard::default());
    // No folder "nope": the create fails.
    assert!(
        run(
            &mut w,
            Request::WriteAtomic {
                path: "nope/f".into(),
                data: vec![1]
            }
        )
        .is_err()
    );
    assert!(w.hw.files.is_empty());
}

#[test]
fn recovery_reads_the_root_folder_only() {
    let card = card_with(&[("a.p4new", b"n"), ("d/b.p4new", b"n"), ("user.new", b"u")]);
    let w = worker(card);
    assert!(!w.hw.files.contains_key("a.p4new"));
    assert!(w.hw.files.contains_key("d/b.p4new"));
    assert!(w.hw.files.contains_key("user.new"));
}

// Jobs

struct Copy {
    seen: u64,
    stop_after: Option<u64>,
}
impl Job for Copy {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError> {
        let (src, size) = io.open("big.bin")?;
        let dst = io.create("copy.bin")?;
        loop {
            if self.stop_after.is_some_and(|n| self.seen >= n) {
                return Err(StorageError::Cancelled);
            }
            let part = io.read_next(src)?.to_vec();
            if part.is_empty() {
                break;
            }
            self.seen += part.len() as u64;
            io.write(dst, &part)?;
            io.progress(self.seen, size);
        }
        io.commit(dst)
    }
    fn into_any(self: Box<Self>) -> Box<dyn core::any::Any> {
        self
    }
}

#[test]
fn a_job_gets_the_lent_buffer_and_reports_progress() {
    let data = vec![7u8; 10_000];
    let mut w = worker(card_with(&[("big.bin", &data)]));
    let link = TestLink::new();
    let mut buf = vec![0u8; 4096];
    let reply = w.handle(
        Request::Job(Box::new(Copy {
            seen: 0,
            stop_after: None,
        })),
        0,
        &mut buf,
        &link,
    );
    assert!(matches!(reply, Ok(Reply::JobDone { result: Ok(()), .. })));
    assert_eq!(link.progress.get(), Some((10_000, 10_000)));
    assert_eq!(w.hw.files.get("copy.bin"), Some(&data));
}

#[test]
fn a_cancelled_job_stops_at_the_next_read() {
    let mut w = worker(card_with(&[("big.bin", &[1u8; 10_000])]));
    let link = TestLink::new();
    link.cancel.set(true);
    let mut buf = vec![0u8; 4096];
    let reply = w.handle(
        Request::Job(Box::new(Copy {
            seen: 0,
            stop_after: None,
        })),
        0,
        &mut buf,
        &link,
    );
    assert!(matches!(
        reply,
        Ok(Reply::JobDone {
            result: Err(StorageError::Cancelled),
            ..
        })
    ));
    assert!(!w.hw.files.contains_key("copy.bin.p4new"));
    assert!(!w.hw.files.contains_key("copy.bin"));
}

struct CardWord(Option<CardState>);
impl Job for CardWord {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError> {
        self.0 = Some(io.card());
        Ok(())
    }
    fn into_any(self: Box<Self>) -> Box<dyn core::any::Any> {
        self
    }
}

#[test]
fn a_job_runs_with_no_card_and_in_a_safe_boot() {
    let mut w = Worker::new(FakeCard::default(), Box::new(NoLog));
    w.start(true, 0);
    assert_eq!(*w.state(), CardState::Off(OffReason::SafeBoot));
    let reply = run(&mut w, Request::Job(Box::new(CardWord(None))));
    let Ok(Reply::JobDone {
        job,
        result: Ok(()),
    }) = reply
    else {
        panic!("job did not run")
    };
    let job = job.into_any().downcast::<CardWord>().ok().unwrap();
    assert_eq!(job.0, Some(CardState::Off(OffReason::SafeBoot)));
}

#[test]
fn a_finished_job_comes_back_with_its_result() {
    let mut w = worker(card_with(&[("big.bin", &[1u8; 100])]));
    let reply = run(
        &mut w,
        Request::Job(Box::new(Copy {
            seen: 0,
            stop_after: None,
        })),
    );
    let Ok(Reply::JobDone { job, result }) = reply else {
        panic!("no job")
    };
    assert!(result.is_ok());
    assert_eq!(
        job.into_any().downcast::<Copy>().ok().map(|c| c.seen),
        Some(100)
    );
}

// Pause

fn mounted_state() -> CardState {
    CardState::Mounted(CardInfo {
        size_mb: 1,
        clock_khz: 1,
    })
}

#[test]
fn a_pause_waits_for_the_request_in_flight() {
    let mut q = Queue::default();
    let first = q.submit(list_request()).unwrap();
    let pause = q.submit(Request::Pause).unwrap();
    let (t, _) = q.take_next(0).unwrap();
    assert_eq!(t, first);
    assert!(q.take_next(0).is_none());
    q.finish(t, Ok(Reply::Count(0)), mounted_state(), 1, 0);
    assert_eq!(q.take_next(0).map(|(t, _)| t), Some(pause));
}

#[test]
fn a_pause_is_refused_while_a_job_runs() {
    let mut q = Queue::default();
    q.submit(Request::Job(Box::new(Spin { limit: 30 })))
        .unwrap();
    q.take_next(0).unwrap();
    assert_eq!(q.submit(Request::Pause).err(), Some(StorageError::Busy));
}

#[test]
fn a_pause_is_refused_when_the_card_is_stuck() {
    let mut q = Queue::default();
    q.submit(list_request()).unwrap();
    q.take_next(0).unwrap();
    q.check(REQUEST_LIMIT_S as i64 * 1_000_000);
    assert_eq!(q.submit(Request::Pause).err(), Some(StorageError::Stuck));
}

#[test]
fn a_quiesce_cancels_the_job_and_unmounts() {
    let mut q = Queue::default();
    q.submit(Request::Job(Box::new(Spin { limit: 30 })))
        .unwrap();
    q.take_next(0).unwrap();
    assert!(q.submit(Request::Quiesce).is_ok());
    assert!(q.cancelled());
    let mut w = worker(FakeCard::default());
    assert!(matches!(run(&mut w, Request::Quiesce), Ok(Reply::Paused)));
    assert_eq!(*w.state(), CardState::Paused);
    assert!(!w.hw.mounted);
}

#[test]
fn a_resume_after_a_quiesce_mounts_again() {
    let mut w = worker(FakeCard::default());
    run(&mut w, Request::Quiesce).ok();
    assert!(matches!(
        run(&mut w, Request::Resume),
        Ok(Reply::State(CardState::Mounted(_)))
    ));
    assert!(w.hw.mounted);
}

#[test]
fn a_resume_mounts_again() {
    let mut w = worker(FakeCard::default());
    run(&mut w, Request::Pause).ok();
    assert!(matches!(
        run(&mut w, Request::Resume),
        Ok(Reply::State(CardState::Mounted(_)))
    ));
    assert!(w.hw.mounted);
}

// Quiesce wait

#[test]
fn a_quiesce_wait_goes_on_at_paused() {
    assert_eq!(quiesce_step(0, 1, false), QuiesceStep::Wait);
    assert_eq!(quiesce_step(0, 1, true), QuiesceStep::GoOn);
}

#[test]
fn a_quiesce_wait_goes_on_after_10_s_with_no_reply() {
    assert_eq!(
        quiesce_step(0, QUIESCE_WAIT_US - 1, false),
        QuiesceStep::Wait
    );
    assert_eq!(
        quiesce_step(0, QUIESCE_WAIT_US, false),
        QuiesceStep::GoOnNoReply
    );
}

// The inline service

static CLOCK: core::sync::atomic::AtomicI64 = core::sync::atomic::AtomicI64::new(0);
fn clock() -> i64 {
    CLOCK.load(core::sync::atomic::Ordering::Relaxed)
}

#[test]
fn the_local_service_answers_a_ticket_once() {
    let s = LocalStorage::new(card_with(&[("a", b"1")]), false, clock, Box::new(NoLog));
    assert!(matches!(s.state(), CardState::Mounted(_)));
    let t = s.submit(Request::Count { dir: "".into() }).unwrap();
    assert!(matches!(s.poll(t), Some(Ok(Reply::Count(1)))));
    assert!(s.poll(t).is_none());
}

#[test]
fn write_file_sends_one_safe_write() {
    let s = LocalStorage::new(FakeCard::default(), false, clock, Box::new(NoLog));
    let t = write_file(&s, "crash.txt", b"record").unwrap();
    assert!(matches!(s.poll(t), Some(Ok(Reply::Written { bytes: 6 }))));
    assert_eq!(
        s.worker().hw.files.get("crash.txt").map(Vec::as_slice),
        Some(&b"record"[..])
    );
}

// Code review fixes

#[test]
fn a_failed_sector_read_leaves_the_card_absent_not_unformatted() {
    let w = worker(FakeCard {
        sector_fails: true,
        ..FakeCard::default()
    });
    assert_eq!(*w.state(), CardState::Absent);
}

#[test]
fn a_failed_second_rename_puts_the_old_file_back() {
    let mut card = FakeCard::default();
    card.files.insert("a.txt".into(), b"old".to_vec());
    let mut w = worker(card);
    // The first rename (onto a.txt.p4old) works; the second (onto a.txt) fails.
    w.hw.rename_onto_fails = Some("a.txt".into());
    let wrote = run(
        &mut w,
        Request::WriteAtomic {
            path: "a.txt".into(),
            data: b"new".to_vec(),
        },
    );
    assert!(wrote.is_err());
    assert_eq!(
        w.hw.files.get("a.txt").map(Vec::as_slice),
        Some(&b"old"[..])
    );
}

#[test]
fn a_quiesce_passes_a_full_queue_and_cancels_queued_jobs() {
    let mut q = Queue::default();
    let job = q.submit(Request::Job(Box::new(Spin { limit: 1 }))).unwrap();
    for _ in 1..QUEUE_DEPTH {
        q.submit(list_request()).unwrap();
    }
    assert_eq!(q.submit(list_request()).err(), Some(StorageError::Busy));
    let quiesce = q.submit(Request::Quiesce).unwrap();
    assert!(matches!(q.poll(job), Some(Err(StorageError::Cancelled))));
    let (first, _) = q.take_next(0).unwrap();
    assert_eq!(first, quiesce);
}

#[test]
fn the_seq_rises_only_on_a_change_after_a_stuck_call() {
    let mut q = Queue::default();
    let t = q.submit(list_request()).unwrap();
    q.take_next(0).unwrap();
    q.check(31_000_000);
    let mounted = CardState::Mounted(CardInfo {
        size_mb: 1,
        clock_khz: 1,
    });
    q.finish(t, Ok(Reply::Count(0)), mounted.clone(), 1, 40_000_000);
    let seq = q.seq();
    q.publish(mounted.clone(), 1);
    q.publish(mounted, 1);
    assert_eq!(q.seq(), seq);
}

#[test]
fn a_job_without_a_buffer_is_refused() {
    let mut w = worker(FakeCard::default());
    let reply = w.handle(
        Request::Job(Box::new(Spin { limit: 1 })),
        0,
        &mut [],
        &TestLink::new(),
    );
    assert!(matches!(reply, Ok(Reply::JobDone { result: Err(_), .. })));
}

#[test]
fn a_new_mount_recovers_a_path_again() {
    let mut w = worker(FakeCard::default());
    w.hw.dirs.insert("d".into());
    w.hw.files.insert("d/a.txt".into(), b"one".to_vec());
    run(
        &mut w,
        Request::Stat {
            path: "d/a.txt".into(),
        },
    )
    .ok();
    run(&mut w, Request::Pause).ok();
    // Another card: a safe write cut between its two renames.
    w.hw.files.clear();
    w.hw.files.insert("d/a.txt.p4new".into(), b"two".to_vec());
    w.hw.files.insert("d/a.txt.p4old".into(), b"one".to_vec());
    run(&mut w, Request::Resume).ok();
    run(
        &mut w,
        Request::Stat {
            path: "d/a.txt".into(),
        },
    )
    .ok();
    assert_eq!(
        w.hw.files.get("d/a.txt").map(Vec::as_slice),
        Some(&b"two"[..])
    );
}
