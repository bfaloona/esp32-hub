//! The command link from the core board (RT-2, serial link and load switch).
//!
//! One command per line, ASCII, ended by `\n` (a `\r` before it is ignored).
//! Words are case-insensitive. Every command gets one reply line.
//!
//! | Command            | Effect                                         | Reply                 |
//! |--------------------|------------------------------------------------|-----------------------|
//! | `PING`             | none                                           | `OK PING`             |
//! | `STATUS`           | none                                           | `STATUS screen=on ...`|
//! | `SCREEN ON`/`OFF`  | panel and backlight on, or both off            | `OK SCREEN`           |
//! | `BRIGHT n`         | backlight percent, 1 to 100, kept while off    | `OK BRIGHT`           |
//! | `SLEEP LIGHT`      | screen off, then light sleep until woken       | `OK SLEEP` (before)   |
//! | `SLEEP DEEP`       | screen off, then deep sleep until woken        | `OK SLEEP` (before)   |
//! | `WAKE`             | screen on (the wake line or byte did the rest) | `OK WAKE`             |
//!
//! Errors: `ERR unknown`, `ERR arg`, `ERR long` (line over `MAX_LINE` bytes),
//! and `ERR sleep`: the board could not arm its wake timer, so it did not
//! sleep and stays as it was.
//!
//! Every sleep also ends by a timer (10 minutes unless the firmware is built
//! with another time), so a board with nobody to wake it comes back by itself.
//!
//! The crate has no dependencies and no allocation, so the core board's
//! esp-hal firmware can use the same parser and the same reply format.

#![no_std]

/// Longest accepted line, without the line end.
pub const MAX_LINE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepKind {
    Light,
    Deep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Ping,
    Status,
    Screen(bool),
    Bright(u8),
    Sleep(SleepKind),
    Wake,
}

impl Command {
    fn word(self) -> &'static str {
        match self {
            Command::Ping => "PING",
            Command::Status => "STATUS",
            Command::Screen(_) => "SCREEN",
            Command::Bright(_) => "BRIGHT",
            Command::Sleep(_) => "SLEEP",
            Command::Wake => "WAKE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    Unknown,
    Arg,
    Long,
    /// Not a parse error: the board refused a sleep command.
    Sleep,
}

impl LinkError {
    fn word(self) -> &'static str {
        match self {
            LinkError::Unknown => "unknown",
            LinkError::Arg => "arg",
            LinkError::Long => "long",
            LinkError::Sleep => "sleep",
        }
    }
}

pub fn parse(line: &[u8]) -> Result<Command, LinkError> {
    let line = line.trim_ascii();
    if line.len() > MAX_LINE {
        return Err(LinkError::Long);
    }
    let mut words = line.split(|b| *b == b' ').filter(|w| !w.is_empty());
    let verb = words.next().ok_or(LinkError::Unknown)?;
    let arg = words.next();
    if words.next().is_some() {
        return Err(LinkError::Arg);
    }
    let is = |w: &[u8], s: &str| w.eq_ignore_ascii_case(s.as_bytes());
    let verbs = ["PING", "STATUS", "WAKE", "SCREEN", "BRIGHT", "SLEEP"];
    let Some(verb) = verbs.into_iter().find(|v| is(verb, v)) else {
        return Err(LinkError::Unknown);
    };
    match (verb, arg) {
        ("PING", None) => Ok(Command::Ping),
        ("STATUS", None) => Ok(Command::Status),
        ("WAKE", None) => Ok(Command::Wake),
        ("SCREEN", Some(a)) if is(a, "ON") => Ok(Command::Screen(true)),
        ("SCREEN", Some(a)) if is(a, "OFF") => Ok(Command::Screen(false)),
        ("BRIGHT", Some(a)) => parse_percent(a).map(Command::Bright).ok_or(LinkError::Arg),
        ("SLEEP", Some(a)) if is(a, "LIGHT") => Ok(Command::Sleep(SleepKind::Light)),
        ("SLEEP", Some(a)) if is(a, "DEEP") => Ok(Command::Sleep(SleepKind::Deep)),
        _ => Err(LinkError::Arg),
    }
}

fn parse_percent(s: &[u8]) -> Option<u8> {
    if s.is_empty() || s.len() > 3 || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = s.iter().fold(0u16, |n, d| n * 10 + u16::from(d - b'0'));
    (1..=100).contains(&n).then_some(n as u8)
}

/// What the STATUS reply reports. The firmware owns the hardware and fills it in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub screen_on: bool,
    pub brightness: u32,
    pub uptime_s: u32,
    pub internal_free_kb: u32,
    pub psram_free_kb: u32,
}

/// A fixed buffer that one reply line is written into.
pub struct Reply {
    buf: [u8; 96],
    len: usize,
}

impl core::fmt::Write for Reply {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

impl Reply {
    /// The reply, with its `\n`.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

/// The reply line for one parsed line. `status` is called only for STATUS.
pub fn reply(result: Result<Command, LinkError>, status: impl FnOnce() -> Status) -> Reply {
    use core::fmt::Write;
    let mut r = Reply {
        buf: [0; 96],
        len: 0,
    };
    let _ = match result {
        Err(e) => write!(r, "ERR {}", e.word()),
        Ok(Command::Status) => {
            let s = status();
            write!(
                r,
                "STATUS screen={} bright={} up={} int_kb={} psram_kb={}",
                if s.screen_on { "on" } else { "off" },
                s.brightness,
                s.uptime_s,
                s.internal_free_kb,
                s.psram_free_kb
            )
        }
        Ok(cmd) => write!(r, "OK {}", cmd.word()),
    };
    let _ = r.write_str("\n");
    r
}

/// Collects bytes from the UART into lines.
pub struct LineReader {
    buf: [u8; MAX_LINE + 1],
    len: usize,
    overflow: bool,
}

impl Default for LineReader {
    fn default() -> Self {
        LineReader {
            buf: [0; MAX_LINE + 1],
            len: 0,
            overflow: false,
        }
    }
}

impl LineReader {
    /// Feed one byte. Returns a parsed line when the byte ends one. An empty
    /// line returns nothing, so a bare `\n` (for example a wake byte) is harmless.
    pub fn push(&mut self, byte: u8) -> Option<Result<Command, LinkError>> {
        if byte != b'\n' {
            if self.len < self.buf.len() {
                self.buf[self.len] = byte;
                self.len += 1;
            } else {
                self.overflow = true;
            }
            return None;
        }
        let line = &self.buf[..self.len];
        let out = if self.overflow {
            Some(Err(LinkError::Long))
        } else if line.trim_ascii().is_empty() {
            None
        } else {
            Some(parse(line))
        };
        self.len = 0;
        self.overflow = false;
        out
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec;
    use std::vec::Vec;

    use super::*;

    #[test]
    fn parses_every_command() {
        assert_eq!(parse(b"PING"), Ok(Command::Ping));
        assert_eq!(parse(b"status"), Ok(Command::Status));
        assert_eq!(parse(b"SCREEN ON"), Ok(Command::Screen(true)));
        assert_eq!(parse(b"screen off\r"), Ok(Command::Screen(false)));
        assert_eq!(parse(b"BRIGHT 1"), Ok(Command::Bright(1)));
        assert_eq!(parse(b"BRIGHT 100"), Ok(Command::Bright(100)));
        assert_eq!(parse(b"SLEEP LIGHT"), Ok(Command::Sleep(SleepKind::Light)));
        assert_eq!(parse(b"Sleep Deep"), Ok(Command::Sleep(SleepKind::Deep)));
        assert_eq!(parse(b"  WAKE  "), Ok(Command::Wake));
    }

    #[test]
    fn rejects_bad_lines() {
        assert_eq!(parse(b""), Err(LinkError::Unknown));
        assert_eq!(parse(b"REBOOT"), Err(LinkError::Unknown));
        assert_eq!(parse(b"SCREEN"), Err(LinkError::Arg));
        assert_eq!(parse(b"SCREEN DIM"), Err(LinkError::Arg));
        assert_eq!(parse(b"BRIGHT 0"), Err(LinkError::Arg));
        assert_eq!(parse(b"BRIGHT 101"), Err(LinkError::Arg));
        assert_eq!(parse(b"BRIGHT -5"), Err(LinkError::Arg));
        assert_eq!(parse(b"BRIGHT 0050"), Err(LinkError::Arg));
        assert_eq!(parse(b"PING NOW"), Err(LinkError::Arg));
        assert_eq!(parse(b"SLEEP"), Err(LinkError::Arg));
        assert_eq!(parse(b"SCREEN ON NOW"), Err(LinkError::Arg));
        assert_eq!(parse(&[b'A'; MAX_LINE + 1]), Err(LinkError::Long));
    }

    #[test]
    fn replies() {
        let s = Status {
            screen_on: false,
            brightness: 7,
            uptime_s: 12,
            internal_free_kb: 400,
            psram_free_kb: 30000,
        };
        let never = || -> Status { panic!("status read for a reply that does not need it") };
        assert_eq!(reply(Ok(Command::Ping), never).as_str(), "OK PING\n");
        assert_eq!(reply(Ok(Command::Bright(7)), never).as_str(), "OK BRIGHT\n");
        assert_eq!(
            reply(Ok(Command::Sleep(SleepKind::Deep)), never).as_str(),
            "OK SLEEP\n"
        );
        assert_eq!(reply(Err(LinkError::Arg), never).as_str(), "ERR arg\n");
        assert_eq!(reply(Err(LinkError::Sleep), never).as_str(), "ERR sleep\n");
        assert_eq!(
            reply(Ok(Command::Status), || s).as_str(),
            "STATUS screen=off bright=7 up=12 int_kb=400 psram_kb=30000\n"
        );
        let big = Status {
            screen_on: true,
            brightness: 100,
            uptime_s: u32::MAX,
            internal_free_kb: u32::MAX,
            psram_free_kb: u32::MAX,
        };
        let r = reply(Ok(Command::Status), || big);
        assert!(r.as_str().ends_with('\n') && r.as_bytes().len() <= 96);
    }

    #[test]
    fn line_reader() {
        let mut r = LineReader::default();
        let mut out = Vec::new();
        for b in b"\nPING\r\nBRIGHT 5\nnope\n" {
            if let Some(x) = r.push(*b) {
                out.push(x);
            }
        }
        assert_eq!(
            out,
            vec![
                Ok(Command::Ping),
                Ok(Command::Bright(5)),
                Err(LinkError::Unknown)
            ]
        );

        for _ in 0..100 {
            assert_eq!(r.push(b'X'), None);
        }
        assert_eq!(r.push(b'\n'), Some(Err(LinkError::Long)));
        for b in b"PING" {
            r.push(*b);
        }
        assert_eq!(
            r.push(b'\n'),
            Some(Ok(Command::Ping)),
            "recovers after a long line"
        );
    }
}
