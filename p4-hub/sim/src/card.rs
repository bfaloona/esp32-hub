//! The simulator's SD card: a folder on the Mac (`--card DIR`). A missing
//! folder is a missing card.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use p4_hub_base::storage::{CardHw, CardInfo, Entry, StorageError};

pub struct SimCard {
    root: Option<PathBuf>,
}

impl SimCard {
    pub fn new(root: Option<PathBuf>) -> Self {
        SimCard { root }
    }

    fn there(&self) -> bool {
        self.root.as_ref().is_some_and(|r| r.is_dir())
    }

    fn full(&self, rel: &str) -> Result<PathBuf, StorageError> {
        let root = self
            .root
            .as_ref()
            .filter(|r| r.is_dir())
            .ok_or(StorageError::Io(-1))?;
        Ok(if rel.is_empty() {
            root.clone()
        } else {
            root.join(rel)
        })
    }
}

fn io_error(err: std::io::Error) -> StorageError {
    match err.kind() {
        ErrorKind::NotFound => StorageError::NotFound,
        ErrorKind::AlreadyExists => StorageError::Exists,
        // ENOSPC, as on the board.
        _ if err.raw_os_error() == Some(28) => StorageError::Full,
        _ => StorageError::Io(err.raw_os_error().unwrap_or(-1)),
    }
}

const INFO: CardInfo = CardInfo {
    size_mb: 8192,
    clock_khz: 20_000,
};

impl CardHw for SimCard {
    type File = File;

    fn probe(&mut self) -> Result<(), i32> {
        if self.there() { Ok(()) } else { Err(-1) }
    }

    /// A FAT32 boot sector: the folder stands for a FAT32 card.
    fn read_sector(&mut self, _lba: u32) -> Result<[u8; 512], i32> {
        let mut s = [0u8; 512];
        s[82..90].copy_from_slice(b"FAT32   ");
        s[510] = 0x55;
        s[511] = 0xAA;
        Ok(s)
    }

    fn release(&mut self) {}

    fn mount(&mut self) -> Result<CardInfo, i32> {
        if self.there() { Ok(INFO) } else { Err(-1) }
    }

    fn unmount(&mut self) -> Result<(), i32> {
        Ok(())
    }

    fn status(&mut self) -> Result<(), i32> {
        if self.there() { Ok(()) } else { Err(-1) }
    }

    fn list(&mut self, dir: &str, skip: u32, max: u16) -> Result<(Vec<Entry>, bool), StorageError> {
        let mut all: Vec<Entry> = std::fs::read_dir(self.full(dir)?)
            .map_err(io_error)?
            .flatten()
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                Some(Entry {
                    name: e.file_name().to_string_lossy().into_owned(),
                    size: meta.len(),
                    is_dir: meta.is_dir(),
                })
            })
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        let page: Vec<Entry> = all
            .iter()
            .skip(skip as usize)
            .take(max as usize)
            .cloned()
            .collect();
        let more = skip as usize + page.len() < all.len();
        Ok((page, more))
    }

    fn count(&mut self, dir: &str) -> Result<u32, StorageError> {
        Ok(std::fs::read_dir(self.full(dir)?)
            .map_err(io_error)?
            .count() as u32)
    }

    fn stat(&mut self, path: &str) -> Result<Entry, StorageError> {
        let meta = std::fs::metadata(self.full(path)?).map_err(io_error)?;
        Ok(Entry {
            name: path.rsplit('/').next().unwrap_or("").into(),
            size: meta.len(),
            is_dir: meta.is_dir(),
        })
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, StorageError> {
        let mut file = File::open(self.full(path)?).map_err(io_error)?;
        file.seek(SeekFrom::Start(offset)).map_err(io_error)?;
        let mut got = 0;
        while got < buf.len() {
            let n = file.read(&mut buf[got..]).map_err(io_error)?;
            if n == 0 {
                break;
            }
            got += n;
        }
        Ok(got)
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), StorageError> {
        let to = self.full(to)?;
        // FAT's rename never replaces a file; the host's does.
        if to.exists() {
            return Err(StorageError::Exists);
        }
        std::fs::rename(self.full(from)?, to).map_err(io_error)
    }

    fn remove(&mut self, path: &str) -> Result<(), StorageError> {
        std::fs::remove_file(self.full(path)?).map_err(io_error)
    }

    fn space(&mut self) -> Result<(u32, u32), StorageError> {
        Ok((INFO.size_mb / 2, INFO.size_mb))
    }

    fn open(&mut self, path: &str) -> Result<(File, u64), StorageError> {
        let file = File::open(self.full(path)?).map_err(io_error)?;
        let size = file.metadata().map_err(io_error)?.len();
        Ok((file, size))
    }

    fn read_next(&mut self, file: &mut File, buf: &mut [u8]) -> Result<usize, StorageError> {
        file.read(buf).map_err(io_error)
    }

    fn create(&mut self, path: &str) -> Result<File, StorageError> {
        File::create(self.full(path)?).map_err(io_error)
    }

    fn write(&mut self, file: &mut File, bytes: &[u8]) -> Result<(), StorageError> {
        file.write_all(bytes).map_err(io_error)
    }

    fn finish(&mut self, file: File) -> Result<(), StorageError> {
        file.sync_all().map_err(io_error)
    }

    fn close(&mut self, file: File) {
        drop(file);
    }
}
