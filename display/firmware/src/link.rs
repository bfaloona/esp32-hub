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
//! Errors: `ERR unknown`, `ERR arg`, `ERR long` (line over `MAX_LINE` bytes).
//!
//! The module has no dependencies and no allocation, so the core board's
//! esp-hal firmware can use the same parser and the same reply format.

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    Unknown,
    Arg,
    Long,
}

impl LinkError {
    pub fn word(self) -> &'static str {
        match self {
            LinkError::Unknown => "unknown",
            LinkError::Arg => "arg",
            LinkError::Long => "long",
        }
    }
}

pub fn parse(line: &[u8]) -> Result<Command, LinkError> {
    let line = trim(line);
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
    let cmd = match verb {
        v if is(v, "PING") => Command::Ping,
        v if is(v, "STATUS") => Command::Status,
        v if is(v, "WAKE") => Command::Wake,
        v if is(v, "SCREEN") => match arg {
            Some(a) if is(a, "ON") => Command::Screen(true),
            Some(a) if is(a, "OFF") => Command::Screen(false),
            _ => return Err(LinkError::Arg),
        },
        v if is(v, "BRIGHT") => match arg.and_then(parse_percent) {
            Some(p) => Command::Bright(p),
            None => return Err(LinkError::Arg),
        },
        v if is(v, "SLEEP") => match arg {
            Some(a) if is(a, "LIGHT") => Command::Sleep(SleepKind::Light),
            Some(a) if is(a, "DEEP") => Command::Sleep(SleepKind::Deep),
            _ => return Err(LinkError::Arg),
        },
        _ => return Err(LinkError::Unknown),
    };
    // Only SCREEN, BRIGHT and SLEEP take an argument.
    let takes_arg = matches!(cmd, Command::Screen(_) | Command::Bright(_) | Command::Sleep(_));
    if arg.is_some() != takes_arg {
        return Err(LinkError::Arg);
    }
    Ok(cmd)
}

fn trim(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\r', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\r'] = s {
        s = rest;
    }
    s
}

fn parse_percent(s: &[u8]) -> Option<u8> {
    if s.is_empty() || s.len() > 3 || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = s.iter().fold(0u16, |n, d| n * 10 + u16::from(d - b'0'));
    (1..=100).contains(&n).then_some(n as u8)
}

/// What the display board does for a command. The firmware carries it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    ScreenOn,
    ScreenOff,
    SetBrightness(u8),
    Sleep(SleepKind),
}

/// The state the core board can ask about. The firmware owns the hardware;
/// this records what the link last set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkState {
    pub screen_on: bool,
    pub brightness: u8,
}

impl Default for LinkState {
    fn default() -> Self {
        LinkState { screen_on: true, brightness: 100 }
    }
}

impl LinkState {
    /// Update the state for a command and say what the hardware must do.
    pub fn apply(&mut self, cmd: Command) -> Action {
        match cmd {
            Command::Ping | Command::Status => Action::None,
            Command::Screen(on) => self.set_screen(on),
            Command::Wake => self.set_screen(true),
            Command::Bright(p) => {
                self.brightness = p;
                if self.screen_on { Action::SetBrightness(p) } else { Action::None }
            }
            Command::Sleep(kind) => {
                self.screen_on = false;
                Action::Sleep(kind)
            }
        }
    }

    fn set_screen(&mut self, on: bool) -> Action {
        if on == self.screen_on {
            return Action::None;
        }
        self.screen_on = on;
        if on { Action::ScreenOn } else { Action::ScreenOff }
    }
}

/// A small fixed buffer that reply lines are written into.
pub struct Reply {
    buf: [u8; 96],
    len: usize,
}

impl Reply {
    fn new() -> Self {
        Reply { buf: [0; 96], len: 0 }
    }

    fn push(&mut self, s: &str) {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
    }

    fn push_u32(&mut self, mut v: u32) {
        let mut digits = [0u8; 10];
        let mut i = digits.len();
        loop {
            i -= 1;
            digits[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        // Digits are ASCII, so this cannot fail.
        self.push(core::str::from_utf8(&digits[i..]).unwrap_or("?"));
    }

    /// The reply, with its `\n`.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

/// Figures for the STATUS reply that only the firmware knows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Health {
    pub uptime_s: u32,
    pub psram_free_kb: u32,
    pub internal_free_kb: u32,
}

/// The reply line for one parsed line.
pub fn reply(result: Result<Command, LinkError>, state: &LinkState, health: Health) -> Reply {
    let mut r = Reply::new();
    match result {
        Err(e) => {
            r.push("ERR ");
            r.push(e.word());
        }
        Ok(Command::Status) => {
            r.push("STATUS screen=");
            r.push(if state.screen_on { "on" } else { "off" });
            r.push(" bright=");
            r.push_u32(state.brightness.into());
            r.push(" up=");
            r.push_u32(health.uptime_s);
            r.push(" int_kb=");
            r.push_u32(health.internal_free_kb);
            r.push(" psram_kb=");
            r.push_u32(health.psram_free_kb);
        }
        Ok(cmd) => {
            r.push("OK ");
            r.push(match cmd {
                Command::Ping => "PING",
                Command::Screen(_) => "SCREEN",
                Command::Bright(_) => "BRIGHT",
                Command::Sleep(_) => "SLEEP",
                Command::Wake => "WAKE",
                Command::Status => unreachable!(),
            });
        }
    }
    r.push("\n");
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
        LineReader { buf: [0; MAX_LINE + 1], len: 0, overflow: false }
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
        } else if trim(line).is_empty() {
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
    fn state_changes_and_actions() {
        let mut s = LinkState::default();
        assert_eq!(s.apply(Command::Screen(true)), Action::None, "already on");
        assert_eq!(s.apply(Command::Bright(40)), Action::SetBrightness(40));
        assert_eq!(s.apply(Command::Screen(false)), Action::ScreenOff);
        assert!(!s.screen_on);
        assert_eq!(s.apply(Command::Bright(70)), Action::None, "kept for the next screen on");
        assert_eq!(s.brightness, 70);
        assert_eq!(s.apply(Command::Screen(false)), Action::None, "already off");
        assert_eq!(s.apply(Command::Wake), Action::ScreenOn);
        assert_eq!(s.apply(Command::Sleep(SleepKind::Light)), Action::Sleep(SleepKind::Light));
        assert!(!s.screen_on);
        assert_eq!(s.apply(Command::Screen(true)), Action::ScreenOn);
        assert_eq!(s.apply(Command::Status), Action::None);
        assert_eq!(s.apply(Command::Ping), Action::None);
    }

    #[test]
    fn replies() {
        let s = LinkState { screen_on: false, brightness: 7 };
        let h = Health { uptime_s: 12, psram_free_kb: 30000, internal_free_kb: 400 };
        assert_eq!(reply(Ok(Command::Ping), &s, h).as_str(), "OK PING\n");
        assert_eq!(reply(Ok(Command::Bright(7)), &s, h).as_str(), "OK BRIGHT\n");
        assert_eq!(reply(Err(LinkError::Arg), &s, h).as_str(), "ERR arg\n");
        assert_eq!(
            reply(Ok(Command::Status), &s, h).as_str(),
            "STATUS screen=off bright=7 up=12 int_kb=400 psram_kb=30000\n"
        );
        let big = Health { uptime_s: u32::MAX, psram_free_kb: u32::MAX, internal_free_kb: u32::MAX };
        let r = reply(Ok(Command::Status), &LinkState::default(), big);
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
        assert_eq!(out, vec![Ok(Command::Ping), Ok(Command::Bright(5)), Err(LinkError::Unknown)]);

        for _ in 0..100 {
            assert_eq!(r.push(b'X'), None);
        }
        assert_eq!(r.push(b'\n'), Some(Err(LinkError::Long)));
        for b in b"PING" {
            r.push(*b);
        }
        assert_eq!(r.push(b'\n'), Some(Ok(Command::Ping)), "recovers after a long line");
    }
}
