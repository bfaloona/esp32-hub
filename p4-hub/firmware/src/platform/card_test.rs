//! The card test (cargo feature `card-test`): one scripted run through the
//! storage service after start, each step logged under `card:`. Nobody needs
//! to be at the board. `P4_CARD_LOAD=clean` instead removes the test folder
//! `p4test/` and everything in it. `P4_CARD_LOAD=idle` lists the root every
//! 30 s, for a run left idle into the low state.

use core::any::Any;
use std::time::{Duration, Instant};

use p4_hub_base::fonts::crc32_update;
use p4_hub_base::storage::{
    CardState, Job, JobIo, READ_MAX, Reply, Request, Storage, StorageError,
};

use super::storage::{StorageHandle, handle};

const LOAD: &str = match option_env!("P4_CARD_LOAD") {
    Some(load) => load,
    None => "script",
};
const DIR: &str = "p4test";
const ONE_MB: &str = "p4test/one-mb.bin";

pub fn start() {
    let spawned = std::thread::Builder::new()
        .name("card-test".into())
        .stack_size(16 * 1024)
        .spawn(|| {
            std::thread::sleep(Duration::from_secs(5));
            let s = handle();
            if !wait_mounted(&s) {
                log::error!(target: "card", "test: no mounted card after 15 s: {}", s.state().log_word());
                return;
            }
            match LOAD {
                "clean" => clean(&s),
                "idle" => idle(&s),
                _ => script(&s),
            }
        });
    if spawned.is_err() {
        log::error!(target: "card", "test: no thread");
    }
}

/// `P4_CARD_LOAD=idle`: a listing of the root every 30 s, so a run left idle
/// shows whether the card still answers in and after the low state.
fn idle(s: &StorageHandle) {
    for round in 1u32.. {
        let t0 = Instant::now();
        let reply = ask(
            s,
            Request::List {
                dir: "/".into(),
                skip: 0,
                max: 200,
            },
        );
        let ms = t0.elapsed().as_millis();
        match reply {
            Ok(Reply::List { entries, .. }) => {
                log::info!(target: "card", "idle {round}: list /: {} entries in {ms} ms, state {}", entries.len(), s.state().log_word())
            }
            other => log::warn!(target: "card", "idle {round}: list /: {} in {ms} ms, state {}", ok_word(&other), s.state().log_word()),
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

fn wait_mounted(s: &StorageHandle) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if matches!(s.state(), CardState::Mounted(_)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Send a request and wait for its reply, as only a test thread may.
fn ask(s: &StorageHandle, request: Request) -> Result<Reply, StorageError> {
    let ticket = s.submit(request)?;
    s.wait(ticket, Instant::now() + Duration::from_secs(60))
}

/// Read a file through `Read` requests; its CRC-32 and size.
fn read_all(s: &StorageHandle, path: &str) -> Result<(u32, u64), StorageError> {
    let (mut crc, mut offset) = (0, 0u64);
    loop {
        match ask(
            s,
            Request::Read {
                path: path.into(),
                offset,
                len: READ_MAX,
            },
        )? {
            Reply::Data { bytes, eof } => {
                crc = crc32_update(crc, &bytes);
                offset += bytes.len() as u64;
                if eof {
                    return Ok((crc, offset));
                }
            }
            _ => return Err(StorageError::Io(-1)),
        }
    }
}

fn pattern(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect()
}

/// A streamed write of 1 MB in 32 KB parts, through the lent buffer's size.
struct Stream {
    written: u64,
}

impl Job for Stream {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError> {
        let file = io.create("p4test/stream.bin")?;
        let part = pattern(32 * 1024, 7);
        for _ in 0..32 {
            io.write(file, &part)?;
            self.written += part.len() as u64;
            io.progress(self.written, 1024 * 1024);
        }
        io.commit(file)
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

fn names(reply: Result<Reply, StorageError>) -> Vec<String> {
    match reply {
        Ok(Reply::List { entries, .. }) => entries.into_iter().map(|e| e.name).collect(),
        _ => Vec::new(),
    }
}

fn script(s: &StorageHandle) {
    // The test folder and a 1 MB file to read, written by this run.
    log::info!(target: "card", "test: make the test folder: {}", ok_word(&ask(s, Request::Job(Box::new(MakeDir)))));
    let one_mb = pattern(1024 * 1024, 3);
    let one_mb_crc = crc32_update(0, &one_mb);
    let wrote = ask(
        s,
        Request::WriteAtomic {
            path: ONE_MB.into(),
            data: one_mb,
        },
    );
    log::info!(target: "card", "test: write {ONE_MB}: {}", ok_word(&wrote));

    // P1 (read and list).
    let t0 = Instant::now();
    let root = names(ask(
        s,
        Request::List {
            dir: "/".into(),
            skip: 0,
            max: 200,
        },
    ));
    log::info!(target: "card", "list /: {} entries in {} ms", root.len(), t0.elapsed().as_millis());
    let t1 = Instant::now();
    match read_all(s, ONE_MB) {
        Ok((crc, size)) => log::info!(
            target: "card",
            "test: read {ONE_MB}: {size} bytes in {} ms, crc32 {crc:08x}, matches what was written: {}",
            t1.elapsed().as_millis(),
            crc == one_mb_crc
        ),
        Err(err) => log::error!(target: "card", "test: read {ONE_MB} failed: {err}"),
    }

    // P2 (write): a safe write over an existing name.
    let sw = "p4test/safe-write.bin";
    let _ = ask(
        s,
        Request::WriteAtomic {
            path: sw.into(),
            data: pattern(64 * 1024, 1),
        },
    );
    let data = pattern(64 * 1024, 2);
    let want = crc32_update(0, &data);
    let wrote = ask(
        s,
        Request::WriteAtomic {
            path: sw.into(),
            data,
        },
    );
    let back = read_all(s, sw);
    log::info!(target: "card", "test: safe write of 64 KB over an existing name: {}; read back matches: {}", ok_word(&wrote), back.map(|(c, _)| c) == Ok(want));

    // A streamed write through a job, read back.
    let t2 = Instant::now();
    let streamed = ask(s, Request::Job(Box::new(Stream { written: 0 })));
    let stream_ok = matches!(streamed, Ok(Reply::JobDone { result: Ok(()), .. }));
    let back = read_all(s, "p4test/stream.bin");
    let want: u32 = (0..32).fold(0, |c, _| crc32_update(c, &pattern(32 * 1024, 7)));
    log::info!(target: "card", "test: streamed 1 MB through a job: {stream_ok} in {} ms; read back matches: {}", t2.elapsed().as_millis(), back.map(|(c, _)| c) == Ok(want));

    // Names in UTF-8 and at the length limit.
    let cjk_80 = format!("{DIR}/{}", "日".repeat(80));
    let cjk_86 = format!("{DIR}/{}", "日".repeat(86));
    let utf8 = [
        format!("{DIR}/Привет.txt"),
        format!("{DIR}/テスト.txt"),
        format!("{DIR}/🙂 smile.txt"),
        cjk_80.clone(),
    ];
    for path in &utf8 {
        let wrote = ask(
            s,
            Request::WriteAtomic {
                path: path.clone(),
                data: path.as_bytes().to_vec(),
            },
        );
        log::info!(target: "card", "test: write a name of {} bytes: {}", path.len() - DIR.len() - 1, ok_word(&wrote));
    }
    let listed = names(ask(
        s,
        Request::List {
            dir: DIR.into(),
            skip: 0,
            max: 200,
        },
    ));
    let found = utf8
        .iter()
        .filter(|p| {
            listed
                .iter()
                .any(|n| p.ends_with(n.as_str()) && p.len() - n.len() == DIR.len() + 1)
        })
        .count();
    log::info!(target: "card", "test: {found} of {} UTF-8 names listed with the same bytes", utf8.len());
    let refused = ask(
        s,
        Request::WriteAtomic {
            path: cjk_86,
            data: vec![1],
        },
    );
    log::info!(target: "card", "test: a name of 258 bytes: {}", ok_word(&refused));

    // Remove each test file of this script.
    let mut removed = 0;
    for path in utf8
        .iter()
        .map(String::as_str)
        .chain([sw, "p4test/stream.bin", ONE_MB])
    {
        if matches!(
            ask(s, Request::Remove { path: path.into() }),
            Ok(Reply::Removed)
        ) {
            removed += 1;
        }
    }
    log::info!(target: "card", "test: removed {removed} of {} test files", utf8.len() + 3);
    log::info!(target: "card", "test: done");
}

fn ok_word(reply: &Result<Reply, StorageError>) -> String {
    match reply {
        Ok(_) => "ok".into(),
        Err(err) => format!("refused: {err}"),
    }
}

/// Makes `p4test/` on the storage task: the service has no request for a
/// folder.
struct MakeDir;

impl Job for MakeDir {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError> {
        if !matches!(io.card(), CardState::Mounted(_)) {
            return Err(StorageError::NoCard);
        }
        match std::fs::create_dir("/sd/p4test") {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(StorageError::Io(-1)),
            _ => Ok(()),
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

/// Removes `p4test/` and what it holds, on the storage task. The only code
/// that removes a folder.
struct Clean;

impl Job for Clean {
    fn run(&mut self, io: &mut dyn JobIo) -> Result<(), StorageError> {
        if !matches!(io.card(), CardState::Mounted(_)) {
            return Err(StorageError::NoCard);
        }
        let (mut files, mut dirs) = (0, 0);
        let result = remove_tree("/sd/p4test", &mut files, &mut dirs);
        match &result {
            Ok(()) => log::info!(target: "card", "clean: {files} files and {dirs} folders removed"),
            Err(at) => log::error!(target: "card", "clean: failed at {at}"),
        }
        io.progress(1, 1);
        result.map_err(|_| StorageError::Io(-1))
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

fn remove_tree(dir: &str, files: &mut u32, dirs: &mut u32) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{dir} ({e})"))?;
    for entry in entries.flatten() {
        let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.metadata().is_ok_and(|m| m.is_dir()) {
            remove_tree(&path, files, dirs)?;
        } else {
            std::fs::remove_file(&path).map_err(|e| format!("{path} ({e})"))?;
            *files += 1;
        }
    }
    std::fs::remove_dir(dir).map_err(|e| format!("{dir} ({e})"))?;
    *dirs += 1;
    Ok(())
}

fn clean(s: &StorageHandle) {
    let result = ask(s, Request::Job(Box::new(Clean)));
    log::info!(target: "card", "test: clean job: {}", ok_word(&result));
    let root = names(ask(
        s,
        Request::List {
            dir: "/".into(),
            skip: 0,
            max: 200,
        },
    ));
    log::info!(target: "card", "test: after the clean, p4test in the root: {}", root.iter().any(|n| n == DIR));
}
