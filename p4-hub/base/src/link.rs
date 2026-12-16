//! The optional link to the LoRa add-on, the core board (cargo feature `link`).
//!
//! It reads command lines from a UART, replies to each, and carries the
//! command out on the power state machine. The protocol itself (parser,
//! replies, line reader) is the crate `hub-link`.

use alloc::boxed::Box;

use hub_link::{Command, LineReader, LinkError, Reply, SleepKind, Status};

use crate::hal::PowerHw;
use crate::power::{self, Power};

/// The UART under the link.
pub trait LinkPort {
    /// Read the bytes that have arrived, without waiting. Returns how many.
    fn read(&mut self, buf: &mut [u8]) -> usize;
    fn write(&mut self, bytes: &[u8]);
    /// Wait, for a short time at most, until every written byte is on the wire.
    fn wait_sent(&mut self);
}

impl<P: LinkPort + ?Sized> LinkPort for Box<P> {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        (**self).read(buf)
    }

    fn write(&mut self, bytes: &[u8]) {
        (**self).write(bytes)
    }

    fn wait_sent(&mut self) {
        (**self).wait_sent()
    }
}

/// A port with nothing behind it, for a board that runs without its link.
pub struct NoPort;

impl LinkPort for NoPort {
    fn read(&mut self, _buf: &mut [u8]) -> usize {
        0
    }

    fn write(&mut self, _bytes: &[u8]) {}

    fn wait_sent(&mut self) {}
}

pub struct Link<P: LinkPort> {
    port: P,
    reader: LineReader,
}

fn status<H: PowerHw>(power: &Power<H>) -> Status {
    let (internal_free_kb, psram_free_kb) = power.hw().free_kb();
    Status {
        screen_on: power.screen_live(),
        brightness: power.brightness(),
        uptime_s: (power.hw().now_us() / 1_000_000) as u32,
        internal_free_kb,
        psram_free_kb,
    }
}

impl<P: LinkPort> Link<P> {
    pub fn new(port: P) -> Self {
        Link {
            port,
            reader: LineReader::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn port(&self) -> &P {
        &self.port
    }

    #[cfg(test)]
    pub(crate) fn port_mut(&mut self) -> &mut P {
        &mut self.port
    }

    /// Read what has arrived and handle each complete line.
    pub fn poll<H: PowerHw>(&mut self, power: &mut Power<H>) {
        let mut buf = [0u8; 64];
        let n = self.port.read(&mut buf);
        for b in &buf[..n] {
            if let Some(result) = self.reader.push(*b) {
                self.handle_line(result, power);
            }
        }
    }

    /// Reply to one line and carry it out. `Power` owns the screen state; each
    /// of its calls does nothing when the part is already in that state.
    ///
    /// A sleep command arms the wake sources first. If the wake timer does not
    /// arm, the reply is `ERR sleep` and the board stays as it is. Else
    /// `OK SLEEP` goes out before the board sleeps. Every sleep has the timer:
    /// when it ends a light sleep, nobody woke the board, so the screen comes
    /// back on by itself.
    pub fn handle_line<H: PowerHw>(
        &mut self,
        result: Result<Command, LinkError>,
        power: &mut Power<H>,
    ) -> Reply {
        let mut armed = None;
        let mut answer = result;
        if let Ok(Command::Sleep(kind)) = result {
            let kind = match kind {
                SleepKind::Light => power::SleepKind::Light { keep_dsi: true },
                SleepKind::Deep => power::SleepKind::Deep { tag: 0 },
            };
            match power.arm_sleep(kind, 0) {
                Ok(sleep) => armed = Some(sleep),
                Err(_) => answer = Err(LinkError::Sleep),
            }
        }
        let reply = hub_link::reply(answer, || status(power));
        self.port.write(reply.as_bytes());
        log::info!(target: "link", "{:?} -> {:?}", result, reply.as_str().trim_end());
        match result {
            Ok(Command::Screen(true) | Command::Wake) if !power.screen_live() => {
                let now = power.hw().now_us();
                power.restore("link screen on", now)
            }
            Ok(Command::Screen(false)) => {
                power.panel_sleep();
                power.touch_sleep();
            }
            Ok(Command::Bright(p)) => {
                power.set_brightness(p.into());
            }
            _ => {}
        }
        if let Some(armed) = armed {
            self.port.wait_sent();
            let wake = power.sleep(armed);
            if wake.by_timer || !wake.outcome.ok {
                power.restore("link sleep with no wake command", wake.woke_at_us);
            }
        }
        reply
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::string::String;
    use alloc::vec;
    use alloc::vec::Vec;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;
    use crate::fake::{Call, FakeHw, FakePort};
    use crate::hal::PanelCmd;

    const SCREEN_OFF: [Call; 5] = [
        Call::Backlight(0),
        Call::Panel(PanelCmd::DisplayOff),
        Call::Panel(PanelCmd::SleepIn),
        Call::Delay(5),
        Call::TouchSleep,
    ];

    struct Rig {
        link: Link<FakePort>,
        power: Power<FakeHw>,
    }

    impl Rig {
        fn new() -> Self {
            Rig {
                link: Link::new(FakePort::default()),
                power: Power::new(FakeHw::default()),
            }
        }

        /// Send bytes over the UART, poll until they are read, and return the
        /// replies and the hardware calls they caused.
        fn send(&mut self, bytes: &[u8]) -> (String, Vec<Call>) {
            self.link.port_mut().rx.extend(bytes);
            while !self.link.port().rx.is_empty() {
                self.link.poll(&mut self.power);
            }
            let replies = String::from_utf8(core::mem::take(&mut self.link.port_mut().tx)).unwrap();
            (replies, core::mem::take(&mut self.power.hw_mut().calls))
        }
    }

    #[test]
    fn ping_and_bad_lines_reply_and_touch_no_hardware() {
        let mut rig = Rig::new();
        assert_eq!(rig.send(b"PING\n"), (String::from("OK PING\n"), vec![]));
        assert_eq!(
            rig.send(b"REBOOT\n"),
            (String::from("ERR unknown\n"), vec![])
        );
        assert_eq!(rig.send(b"BRIGHT 0\n"), (String::from("ERR arg\n"), vec![]));
        assert_eq!(
            rig.send(&[b'X'; 40]),
            (String::new(), vec![]),
            "no reply before the line ends"
        );
        assert_eq!(rig.send(b"\n"), (String::from("ERR long\n"), vec![]));
    }

    #[test]
    fn screen_off_sleeps_the_panel_and_the_touch() {
        let mut rig = Rig::new();
        assert_eq!(
            rig.send(b"SCREEN OFF\n"),
            (String::from("OK SCREEN\n"), SCREEN_OFF.to_vec())
        );
        assert!(!rig.power.screen_live());
        assert_eq!(
            rig.send(b"SCREEN OFF\n"),
            (String::from("OK SCREEN\n"), vec![]),
            "already off"
        );
    }

    #[test]
    fn screen_on_and_wake_restore_only_a_screen_that_is_off() {
        for command in [&b"SCREEN ON\n"[..], b"WAKE\n"] {
            let mut rig = Rig::new();
            let (reply, calls) = rig.send(command);
            assert!(reply.starts_with("OK "));
            assert_eq!(calls, vec![], "the screen is on: nothing to do");

            rig.send(b"SCREEN OFF\n");
            let (_, calls) = rig.send(command);
            assert_eq!(
                calls,
                vec![
                    Call::Delay(crate::board::BOARD.touch.min_asleep_ms),
                    Call::TouchWake,
                    Call::TouchRead,
                    Call::Panel(PanelCmd::SleepOut),
                    Call::Delay(120),
                    Call::Panel(PanelCmd::DisplayOn),
                    Call::Redraw,
                    Call::Backlight(100),
                ]
            );
            assert!(rig.power.screen_live());
        }
    }

    #[test]
    fn bright_sets_the_backlight_and_is_kept_while_the_screen_is_off() {
        let mut rig = Rig::new();
        assert_eq!(
            rig.send(b"BRIGHT 40\n"),
            (String::from("OK BRIGHT\n"), vec![Call::Backlight(40)])
        );
        rig.send(b"SCREEN OFF\n");
        assert_eq!(
            rig.send(b"BRIGHT 7\n"),
            (String::from("OK BRIGHT\n"), vec![])
        );
        let (_, calls) = rig.send(b"WAKE\n");
        assert_eq!(calls.last(), Some(&Call::Backlight(7)));
    }

    #[test]
    fn status_reports_a_brightness_that_the_app_set() {
        let mut rig = Rig::new();
        assert!(
            rig.power
                .set_brightness(35)
                .is_some_and(|outcome| outcome.ok)
        );
        let (reply, _) = rig.send(b"STATUS\n");
        assert!(reply.starts_with("STATUS screen=on bright=35 "), "{reply}");
    }

    #[test]
    fn status_reports_the_power_state_the_uptime_and_free_memory() {
        let mut rig = Rig::new();
        rig.power.hw_mut().now_us = 12_500_000;
        rig.send(b"BRIGHT 40\nSCREEN OFF\n");
        let (reply, calls) = rig.send(b"STATUS\n");
        assert_eq!(
            reply,
            "STATUS screen=off bright=40 up=12 int_kb=400 psram_kb=30000\n"
        );
        assert_eq!(calls, vec![]);
    }

    #[test]
    fn sleep_light_arms_the_timer_replies_then_sleeps_and_a_wake_by_the_line_leaves_the_screen_off()
    {
        let mut rig = Rig::new();
        rig.power.hw_mut().woken_by_line = true;
        let (reply, calls) = rig.send(b"SLEEP LIGHT\n");
        assert_eq!(reply, "OK SLEEP\n");
        assert_eq!(
            rig.link.port().waits,
            1,
            "the reply is on the wire before the sleep"
        );
        let mut want = vec![Call::ArmLightSleep(power::SLEEP_MAX_S)];
        want.extend(SCREEN_OFF);
        want.extend([Call::FlushConsole, Call::LightSleep]);
        assert_eq!(calls, want);
        assert!(
            !rig.power.screen_live(),
            "a WAKE command turns the screen on"
        );
    }

    #[test]
    fn a_light_sleep_that_only_the_timer_ends_turns_the_screen_back_on() {
        let mut rig = Rig::new();
        let (reply, calls) = rig.send(b"SLEEP LIGHT\n");
        assert_eq!(reply, "OK SLEEP\n");
        assert!(calls.contains(&Call::LightSleep));
        assert_eq!(calls.last(), Some(&Call::Backlight(100)));
        assert!(rig.power.screen_live());
    }

    #[test]
    fn a_light_sleep_that_the_chip_refuses_turns_the_screen_back_on() {
        let mut rig = Rig::new();
        rig.power.hw_mut().woken_by_line = true;
        rig.power.hw_mut().fail.push(Call::LightSleep);
        rig.send(b"SLEEP LIGHT\n");
        assert!(rig.power.screen_live());
    }

    #[test]
    fn a_sleep_whose_timer_does_not_arm_answers_err_sleep_and_changes_nothing() {
        for (command, arm) in [
            (
                &b"SLEEP LIGHT\n"[..],
                Call::ArmLightSleep(power::SLEEP_MAX_S),
            ),
            (
                b"SLEEP DEEP\n",
                Call::ArmDeepSleep {
                    secs: power::SLEEP_MAX_S,
                    keep: crate::hal::DeepKeep {
                        tag: 0,
                        brightness: 100,
                        radio_on: true,
                    },
                },
            ),
        ] {
            let mut rig = Rig::new();
            rig.power.hw_mut().fail.push(arm);
            let (reply, calls) = rig.send(command);
            assert_eq!(reply, "ERR sleep\n");
            assert_eq!(calls, vec![arm, Call::DisarmSleep]);
            assert!(rig.power.screen_live());
            assert_eq!(rig.link.port().waits, 0);
            assert_eq!(rig.send(b"PING\n").0, "OK PING\n", "the link goes on");
        }
    }

    #[test]
    fn sleep_deep_arms_the_timer_replies_then_sleeps() {
        let mut rig = Rig::new();
        rig.link.port_mut().rx.extend(b"SLEEP DEEP\n");
        let slept = catch_unwind(AssertUnwindSafe(|| rig.link.poll(&mut rig.power)));
        assert!(
            slept.is_err(),
            "the fake's deep sleep panics in place of the reset"
        );
        assert_eq!(rig.link.port().tx, b"OK SLEEP\n");
        assert_eq!(rig.link.port().waits, 1);
        assert_eq!(rig.power.hw().calls.last(), Some(&Call::FlushConsole));
        assert_eq!(
            rig.power.hw().calls[0],
            Call::ArmDeepSleep {
                secs: power::SLEEP_MAX_S,
                keep: crate::hal::DeepKeep {
                    tag: 0,
                    brightness: 100,
                    radio_on: true
                }
            }
        );
    }

    #[test]
    fn a_line_split_over_two_reads_is_one_command() {
        let mut rig = Rig::new();
        assert_eq!(rig.send(b"PI"), (String::new(), vec![]));
        assert_eq!(rig.send(b"NG\r\n"), (String::from("OK PING\n"), vec![]));
    }

    #[test]
    fn many_lines_in_one_read_are_handled_in_order() {
        let mut rig = Rig::new();
        let (reply, _) = rig.send(b"PING\nSTATUS\nWAKE\n");
        let lines: Vec<&str> = reply.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "OK PING");
        assert!(lines[1].starts_with("STATUS screen=on bright=100"));
        assert_eq!(lines[2], "OK WAKE");
    }
}
