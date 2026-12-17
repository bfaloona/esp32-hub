//! The shell (cargo feature `lvgl`): it starts LVGL on the board's screen, hands
//! the screen to one app, and runs the main loop.
//!
//! The shell calls LVGL, which runs on other systems too. It reaches the chip
//! only through the platform interface: `Sys`, `ScreenPort`, `TouchPort`,
//! `PowerHw` and, with the `link` feature, `LinkPort`.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::{Cell, RefCell};
use core::ffi::CStr;
use core::marker::PhantomData;
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};

use embedded_graphics::prelude::Point;
use lv_bevy_ecs::{
    display::{Display, RenderMode},
    functions::*,
    input::{BufferStatus, InputDevice, InputEvent, InputState, Pointer},
    support::LvRgb565,
    sys as lv,
};

use crate::app::{App, Base};
use crate::board::BOARD;
use crate::boot::{self, BootRecord};
use crate::fonts::FontBlob;
use crate::hal::{BootInfo, PowerHw, TouchSignal};
use crate::idle::{Idle, IdleConfig, IdleState, TouchGate};
use crate::power::{self, Power};
use crate::settings::{Batch, SettingsApi, SettingsSink, SharedSettings, StoreParts};
use crate::storage::{QuiesceStep, Reply, Request, Storage, quiesce_step};

// Draw buffer under test; set P4_DRAW_LINES and P4_DRAW_PSRAM=1 at build time to compare.
const LINES_PER_FLUSH: usize = match option_env!("P4_DRAW_LINES") {
    Some(s) => crate::parse_usize(s),
    None => 100,
};
const DRAW_BUFFER_INTERNAL: bool = option_env!("P4_DRAW_PSRAM").is_none();
/// How often LVGL reads the touch input, in ms, from the build setting
/// `P4_TOUCH_READ_MS`. None: LVGL's own period (`LV_DEF_REFR_PERIOD`).
const TOUCH_READ_MS: Option<u32> = match option_env!("P4_TOUCH_READ_MS") {
    Some(s) => Some(crate::parse_usize(s) as u32),
    None => None,
};
#[cfg(feature = "frame-test")]
use crate::drag_test::FRAME_RUN;
/// The scripted finger starts this long after the first frame: the run's
/// page is on show and drawn by then. The TrueType page needs about 12 s.
#[cfg(feature = "frame-test")]
const DRAG_START_US: i64 = 14_000_000;

/// Functions of the platform that need no state. A trait with no `self`, so
/// each call compiles to a direct call: LVGL reads the time so often during a
/// draw that a call through a pointer made the first frame about 30 ms slower.
pub trait Sys: 'static {
    /// Monotonic time since start, in microseconds.
    fn now_us() -> i64;
    fn delay_ms(ms: u32);
    /// Wait until the touch controller's interrupt line signals, `ms` at most.
    fn wait_touch(ms: u32);
    /// One line of free-memory figures.
    fn mem_report() -> String;
    /// Turn off one target of the platform's logger.
    fn mute_log(target: &'static CStr);
    /// Tell the watchdog that the main task is alive. The platform resets the
    /// board when the main task does not call this for a few seconds.
    fn feed_watchdog();
    /// The least free stack the main task has had, in bytes.
    fn main_stack_min_free() -> u32;
    /// Keep the boot record where the next boot finds it, whatever the reset.
    fn store_boot_record(record: BootRecord);
    /// Restart the chip now. Only `Stop::restart` calls it, which first
    /// unmounts the card and writes the settings.
    fn restart() -> !;
}

/// `save_now` writes at most this often.
const SAVE_NOW_GAP_US: i64 = 1_000_000;

/// The longest time between two feeds of the watchdog from the flush.
const WATCHDOG_FEED_US: i64 = 1_000_000;

/// The longest wait of the main loop while the screen is on. LVGL names the
/// time until its next timer, and the loop waits that long: a fixed 10 ms woke
/// the CPU 100 times a second for nothing. The link has no interrupt, so a
/// build with it keeps the short wait for its commands.
const LOOP_WAIT_MAX_MS: u32 = if cfg!(feature = "link") { 10 } else { 50 };

/// How often the main loop asks the touch controller while the idle policy
/// has the screen off. The interrupt line ends the wait at once; this read
/// finds the finger when the line does not work. The wait is also the timer
/// that ends each sleep of the chip in the low state.
const OFF_POLL_MS: u32 = 250;

/// Which cargo features this build has. Every build writes the same output
/// file, so this log line is the proof of which one runs.
fn build_variant() -> String {
    #[allow(unused_mut)]
    let mut name = String::from("default");
    #[cfg(feature = "link")]
    name.push_str(" +link");
    #[cfg(feature = "frame-test")]
    name.push_str(&format!(" +frame-test({FRAME_RUN})"));
    #[cfg(feature = "power-test")]
    name.push_str(" +power-test");
    #[cfg(feature = "radio-test")]
    name.push_str(&format!(" +radio-test({} s)", crate::radio_test::WINDOW_S));
    #[cfg(feature = "fault-test")]
    name.push_str(&format!(" +fault-test({:?})", crate::fault_test::FAULT));
    #[cfg(feature = "settings-test")]
    name.push_str(&format!(" +settings-test({})", crate::settings_test::RUN));
    if let Some(value) = crate::power::DEEP_HOLD_PADS {
        name.push_str(&format!(" +deep-hold-pads({value})"));
    }
    name
}

/// Make the fault that this build was given (cargo feature `fault-test`).
#[cfg(feature = "fault-test")]
fn make_fault<P: Sys, H: PowerHw>(
    fault: crate::fault_test::Fault,
    power: &mut Power<H>,
    stop: &Stop,
    #[cfg(feature = "link")] boots: u32,
    #[cfg(feature = "link")] link: &mut crate::link::Link<
        alloc::boxed::Box<dyn crate::link::LinkPort>,
    >,
) {
    use crate::fault_test::{self as ft, Fault};
    match fault {
        Fault::SleepNoTimer => {
            let light = power.light_sleep(5, true);
            log::info!(target: "fault", "sleep-no-timer: light sleep gave {light:?}, screen_live={}", power.screen_live());
            let deep = power.deep_sleep(5, 0);
            log::info!(target: "fault", "sleep-no-timer: deep sleep gave {deep:?}, screen_live={}", power.screen_live());
            #[cfg(feature = "link")]
            for kind in [hub_link::SleepKind::Light, hub_link::SleepKind::Deep] {
                let reply = link.handle_line(Ok(hub_link::Command::Sleep(kind)), power);
                log::info!(target: "fault", "sleep-no-timer: link sleep {kind:?} answered {:?}, screen_live={}", reply.as_str().trim_end(), power.screen_live());
            }
        }
        Fault::SleepNoLine | Fault::SleepLong => {
            let secs = if fault == Fault::SleepLong { 12 } else { 5 };
            P::feed_watchdog();
            match power.light_sleep(secs, true) {
                Ok(wake) => {
                    power.restore("fault test sleep", wake.woke_at_us);
                    log::info!(target: "fault", "{fault:?}: {wake:?}");
                }
                Err(refused) => log::info!(target: "fault", "{fault:?}: {refused:?}"),
            }
        }
        #[cfg(feature = "link")]
        Fault::LinkSleep => {
            use hub_link::{Command, SleepKind};
            P::feed_watchdog();
            let reply = link.handle_line(Ok(Command::Sleep(SleepKind::Light)), power);
            log::info!(target: "fault", "link-sleep: SLEEP LIGHT answered {:?}, screen_live={} after it", reply.as_str().trim_end(), power.screen_live());
            // Once: the wake from the deep sleep is a boot that would run this again.
            if boots == 1 {
                link.handle_line(Ok(Command::Sleep(SleepKind::Deep)), power);
            }
        }
        Fault::TouchStuck => {
            for round in 1..=2 {
                log::info!(target: "fault", "touch stuck: round {round}");
                power.touch_sleep();
                P::delay_ms(100);
                power.touch_wake();
                for _ in 0..100 {
                    P::delay_ms(20);
                    P::feed_watchdog();
                    power.poll(P::now_us());
                }
            }
            log::info!(target: "fault", "touch stuck: done");
        }
        Fault::TouchCycle => {
            // The driver prints one error line for each failed read, and the
            // console is slow: count here and keep it quiet.
            for target in BOARD.touch.log_targets {
                P::mute_log(target);
            }
            let (mut failed_reads, mut bad_cycles) = (0, 0);
            for (cycle, gap_ms) in ft::TOUCH_GAPS_MS
                .iter()
                .cycle()
                .take(ft::TOUCH_CYCLES)
                .enumerate()
            {
                P::feed_watchdog();
                let failed = power.touch_cycle(*gap_ms, ft::TOUCH_READS, ft::TOUCH_READ_GAP_MS);
                if failed > 0 {
                    bad_cycles += 1;
                    log::warn!(target: "fault", "touch cycle {cycle}: asleep {gap_ms} ms, {failed} of {} reads failed", ft::TOUCH_READS);
                }
                failed_reads += failed;
            }
            log::info!(
                target: "fault",
                "touch cycle: {} cycles, {bad_cycles} with failed reads, {failed_reads} of {} reads failed",
                ft::TOUCH_CYCLES,
                ft::TOUCH_CYCLES as u32 * ft::TOUCH_READS
            );
        }
        Fault::TouchHang | Fault::DeepLoop => {
            let refused = power.deep_sleep(ft::DEEP_SLEEP_S, 0);
            log::warn!(target: "fault", "{fault:?}: deep sleep refused: {refused:?}");
        }
        Fault::Restart => stop.restart::<P>("restart"),
        Fault::SettingsBad => {
            log::info!(target: "fault", "settings-bad: values read, factory reset next");
            stop.factory_reset::<P>();
        }
        Fault::NvsFull => {
            use crate::settings::Key;
            stop.settings.set(Key::Brightness, 60);
            stop.flush::<P>("the full-store check");
            let kept = stop.settings.get(Key::Brightness);
            log::info!(target: "fault", "nvs-full: brightness in RAM {kept}");
        }
        Fault::SettingsNewer => {
            use crate::settings::Key;
            stop.sink.borrow_mut().log_stats();
            let kept = stop.settings.set(Key::Brightness, 60);
            log::info!(target: "fault", "settings-newer: set brightness 60, in RAM {kept}");
            stop.flush::<P>("the newer-store check");
            stop.sink.borrow_mut().log_stats();
            P::delay_ms(200);
            stop.factory_reset::<P>();
        }
        Fault::Spin => loop {
            core::hint::spin_loop();
        },
        Fault::Block => loop {
            P::delay_ms(60_000);
        },
        // `lv_obj_add_event_cb` checks its object with LV_ASSERT_NULL.
        Fault::LvAssert => unsafe {
            lv::lv_obj_add_event_cb(ptr::null_mut(), None, 0, ptr::null_mut());
        },
        Fault::Panic => panic!("fault test: panic on purpose"),
        // The other faults change what a part does for the whole run.
        _ => {}
    }
}

/// Check and read the font file. None, with the reason logged: the board runs
/// without the flash fonts.
fn load_fonts<P: Sys>(source: FontSource) -> Option<FontBlob> {
    let Some(bytes) = source.bytes else {
        log::warn!(target: "ui", "no font file: the partition {} is not there", source.place);
        return None;
    };
    #[cfg(feature = "fault-test")]
    let bytes = crate::fault_test::corrupt(crate::fault_test::FAULT, bytes);
    let t0 = P::now_us();
    match FontBlob::parse(bytes) {
        Ok(fonts) => {
            let scripts: alloc::vec::Vec<_> = fonts.iter().map(|(script, _)| script).collect();
            let total: usize = fonts.iter().map(|(_, font)| font.len()).sum();
            log::info!(
                target: "ui",
                "fonts: set \"{}\" from the partition {}: {} ({} KB, checked in {} ms)",
                fonts.set(),
                source.place,
                scripts.join(", "),
                total / 1024,
                (P::now_us() - t0) / 1000
            );
            Some(fonts)
        }
        Err(why) => {
            log::warn!(target: "ui", "font file in the partition {} refused: {why}; running without the flash fonts", source.place);
            None
        }
    }
}

/// Open the link's port. The board runs without the link when the port does
/// not open, or when this boot skips the optional parts.
#[cfg(feature = "link")]
fn open_link(
    open: fn() -> Result<alloc::boxed::Box<dyn crate::link::LinkPort>, &'static str>,
    skip: bool,
) -> alloc::boxed::Box<dyn crate::link::LinkPort> {
    if skip {
        return alloc::boxed::Box::new(crate::link::NoPort);
    }
    open().unwrap_or_else(|step| {
        log::error!(target: "link", "not open ({step} failed): running without the link");
        alloc::boxed::Box::new(crate::link::NoPort)
    })
}

/// Log the main task's stack high-water mark.
fn log_stack<P: Sys>(when: &str) {
    log::info!(target: "mem", "main stack {when}: least free {} bytes", P::main_stack_min_free());
}

/// The panel, as the display glue sees it.
pub trait ScreenPort: 'static {
    /// A draw buffer of `len` bytes that the panel can copy from, kept for the
    /// whole run. `internal` asks for fast internal RAM.
    fn draw_buffer(&mut self, len: usize, internal: bool) -> &'static mut [u8];
    /// Copy RGB565 pixels to the area from (`x1`, `y1`) to (`x2`, `y2`), end
    /// excluded, and return when the copy is done. False: there is no panel
    /// now, and nothing was copied.
    fn flush(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, pixels: *const u8) -> bool;
}

/// What one read of the touch controller gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchRead {
    /// A finger at this point.
    Pressed(u16, u16),
    Released,
    /// The controller did not answer, or the board runs without it.
    Failed,
}

/// The touch controller, as the input glue sees it.
pub trait TouchPort: 'static {
    fn read(&mut self) -> TouchRead;
    /// Whether the controller's interrupt line has signaled since the last
    /// call. The line signals again only after the next `read`.
    fn signal(&mut self) -> TouchSignal;
}

/// The touch controller with the rule for when to read it. The input glue
/// (inside LVGL's handler) and the main loop share it.
struct TouchInput<T: TouchPort> {
    port: T,
    gate: TouchGate,
    /// Whether the controller answered the reads since the main loop last
    /// asked. None: no read since then.
    answered: Option<bool>,
}

impl<T: TouchPort> TouchInput<T> {
    /// Read the controller if the gate says so (`always`: read anyway).
    /// Returns the line's signal and the point of a finger.
    fn read(&mut self, always: bool, now_us: i64) -> (TouchSignal, Option<(u16, u16)>) {
        let signal = self.port.signal();
        if !always && !self.gate.should_read(signal, now_us) {
            return (signal, None);
        }
        let read = self.port.read();
        let point = match read {
            TouchRead::Pressed(x, y) => Some((x, y)),
            _ => None,
        };
        let ok = read != TouchRead::Failed;
        self.answered = Some(self.answered.unwrap_or(true) && ok);
        if self.gate.read_done(signal, point.is_some(), now_us) {
            log::warn!(target: "ui", "touch: the interrupt line missed touches; reading on a timer from now on");
        }
        (signal, point)
    }
}

/// What an app asked for that the main loop does after the app's code returns.
#[derive(Default)]
struct Requests {
    radio: Cell<Option<bool>>,
    /// Seconds and the app's word.
    deep_sleep: Cell<Option<(u32, u32)>>,
}

/// The bytes of the font file, and the name of the place they come from.
pub struct FontSource {
    pub bytes: Option<&'static [u8]>,
    pub place: &'static str,
}

/// The board after bring-up, as the platform layer hands it to the shell.
pub struct Hardware<H: PowerHw, S: ScreenPort, T: TouchPort> {
    pub power: H,
    pub screen: S,
    pub touch: T,
    /// Finds the font file. Called once.
    pub fonts: fn() -> FontSource,
    /// Starts the SD card service. Called once; `true` in a safe start, where
    /// the card waits for the healthy mark.
    pub storage: fn(bool) -> Rc<dyn Storage>,
    /// Opens the link's UART. Called once, after the first frame. Err: the
    /// name of the step that failed.
    #[cfg(feature = "link")]
    pub link: fn() -> Result<alloc::boxed::Box<dyn crate::link::LinkPort>, &'static str>,
}

// Flush timing: calls and microseconds inside the flush callback.
static FLUSH_CALLS: AtomicU32 = AtomicU32::new(0);
static FLUSH_US: AtomicU32 = AtomicU32::new(0);

// The frame test build also times LVGL's handler and the input read, so a
// run's time splits into draw, flush, input and the rest.
#[cfg(feature = "frame-test")]
static HANDLER_CALLS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "frame-test")]
static HANDLER_US: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "frame-test")]
static INPUT_CALLS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "frame-test")]
static INPUT_US: AtomicU32 = AtomicU32::new(0);

fn flush_report() -> String {
    let n = FLUSH_CALLS.swap(0, Ordering::Relaxed);
    let us = FLUSH_US.swap(0, Ordering::Relaxed);
    #[allow(unused_mut)]
    let mut report = format!("calls={n}, total_ms={:.1}", us as f32 / 1000.0);
    #[cfg(feature = "frame-test")]
    report.push_str(&format!(
        "; handler calls={}, total_ms={:.1}; input reads={}, total_ms={:.1}",
        HANDLER_CALLS.swap(0, Ordering::Relaxed),
        HANDLER_US.swap(0, Ordering::Relaxed) as f32 / 1000.0,
        INPUT_CALLS.swap(0, Ordering::Relaxed),
        INPUT_US.swap(0, Ordering::Relaxed) as f32 / 1000.0
    ));
    report
}

/// Invalidate the whole screen and draw it now. The platform's `PowerHw::redraw`
/// calls this.
pub fn redraw() {
    unsafe {
        lv::lv_obj_invalidate(lv::lv_screen_active());
        lv::lv_refr_now(ptr::null_mut());
    }
}

/// Before a deep sleep or a planned restart: the card service finishes its
/// call, syncs and unmounts. A stuck card never blocks the sleep: after 10 s
/// the shell goes on.
fn quiesce<P: Sys>(storage: &dyn Storage, why: &str) {
    let sent = P::now_us();
    let ticket = match storage.submit(Request::Quiesce) {
        Ok(ticket) => ticket,
        Err(err) => {
            log::warn!(target: "card", "quiesce before {why} refused: {err}");
            return;
        }
    };
    loop {
        P::feed_watchdog();
        let paused = matches!(storage.poll(ticket), Some(Ok(Reply::Paused) | Err(_)));
        match quiesce_step(sent, P::now_us(), paused) {
            QuiesceStep::Wait => P::delay_ms(10),
            QuiesceStep::GoOn => {
                log::info!(target: "card", "quiesced before {why}");
                return;
            }
            QuiesceStep::GoOnNoReply => {
                log::warn!(target: "card", "quiesce gave no reply in 10 s");
                return;
            }
        }
    }
}

/// What must finish before a deep sleep or a restart: the card service
/// unmounts (design rule 13 of R2-1, SD card), then the settings are written.
struct Stop {
    storage: Rc<dyn Storage>,
    settings: Rc<SharedSettings>,
    sink: Rc<RefCell<alloc::boxed::Box<dyn SettingsSink>>>,
}

impl Stop {
    /// Send `batch`, wait up to `wait_ms` while feeding the watchdog, and read
    /// the reports. False: a write did not finish in time.
    /// Send `batch`, wait up to `wait_ms` for every write, and take the
    /// reports. `Some(true)`: all writes finished and worked. `None`: not
    /// finished in time.
    fn send_and_wait<P: Sys>(&self, batch: Option<Batch>, wait_ms: u32) -> Option<bool> {
        let mut sink = self.sink.borrow_mut();
        if let Some(batch) = batch {
            sink.send(batch);
        }
        let mut done = false;
        for _ in 0..wait_ms.div_ceil(100) {
            P::feed_watchdog();
            if sink.drain(100) {
                done = true;
                break;
            }
        }
        let mut ok = true;
        while let Some(report) = sink.poll() {
            ok &= report.ok();
            self.settings.inner.borrow_mut().report(&report);
        }
        done.then_some(ok)
    }

    /// Write every unsaved change now, and wait up to 1 s.
    fn flush<P: Sys>(&self, why: &str) {
        let batch = self.settings.inner.borrow_mut().take_all();
        if self.send_and_wait::<P>(batch, 1000).is_none() {
            log::warn!(target: "settings", "writes before {why} not finished in 1 s");
        }
    }

    fn before_deep_sleep<P: Sys>(&self) {
        quiesce::<P>(&*self.storage, "deep sleep");
        self.flush::<P>("deep sleep");
    }

    /// The one restart path.
    fn restart<P: Sys>(&self, why: &str) -> ! {
        quiesce::<P>(&*self.storage, why);
        self.flush::<P>(why);
        P::restart()
    }

    /// Erase the settings and the secrets, never the crash record, and
    /// restart. Returns only when there is no store to erase.
    fn factory_reset<P: Sys>(&self) {
        if !self.settings.status().state.usable() {
            log::warn!(target: "settings", "factory reset not possible, no store");
            return;
        }
        self.settings.inner.borrow_mut().discard();
        match self.send_and_wait::<P>(Some(Batch::factory_reset()), 2000) {
            Some(true) => log::info!(target: "settings", "factory reset done, restarting"),
            Some(false) => log::warn!(target: "settings", "factory reset failed, restarting"),
            None => log::warn!(target: "settings", "factory reset not finished in 2 s, restarting"),
        }
        self.restart::<P>("factory reset")
    }
}

/// What the scripted settings test reaches in the shell.
#[cfg(feature = "settings-test")]
struct TestHost<'a, P: Sys> {
    sys: PhantomData<P>,
    stop: &'a Stop,
    secrets: &'a dyn crate::settings::SecretStore,
}

#[cfg(feature = "settings-test")]
impl<P: Sys> crate::settings_test::Host for TestHost<'_, P> {
    fn settings(&self) -> &dyn SettingsApi {
        &*self.stop.settings
    }

    fn secrets(&self) -> &dyn crate::settings::SecretStore {
        self.secrets
    }

    fn save_and_wait(&self) -> crate::settings::WriteReport {
        let batch = self.stop.settings.inner.borrow_mut().take_all();
        let mut sink = self.stop.sink.borrow_mut();
        let mut report = crate::settings::WriteReport::default();
        if let Some(batch) = batch {
            sink.send(batch);
            for _ in 0..20 {
                P::feed_watchdog();
                if sink.drain(100) {
                    break;
                }
            }
        }
        while let Some(one) = sink.poll() {
            self.stop.settings.inner.borrow_mut().report(&one);
            report.writes += one.writes;
            report.failed.extend(one.failed);
        }
        report
    }

    fn factory_reset(&self) {
        self.stop.factory_reset::<P>()
    }

    fn restart(&self) -> ! {
        self.stop.restart::<P>("settings test")
    }
}

/// The notice of the settings store: one label on LVGL's top layer, with the
/// built-in font, so it also shows in a safe boot. A tap removes it.
pub fn show_notice(text: &str) {
    unsafe extern "C" fn tapped(event: *mut lv::lv_event_t) {
        unsafe { lv::lv_obj_delete_async(lv::lv_event_get_target(event).cast()) };
    }
    let Ok(c_text) = alloc::ffi::CString::new(text) else {
        return;
    };
    unsafe {
        let label = lv::lv_label_create(lv::lv_layer_top());
        lv::lv_label_set_text(label, c_text.as_ptr());
        lv::lv_obj_set_width(label, (BOARD.panel.width as i32) * 2 / 3);
        lv::lv_label_set_long_mode(label, lv::lv_label_long_mode_t_LV_LABEL_LONG_MODE_WRAP);
        lv::lv_obj_set_style_bg_color(label, lv::lv_color_hex(0x30_3030), 0);
        lv::lv_obj_set_style_bg_opa(label, lv::_lv_opacity_level_t_LV_OPA_COVER as u8, 0);
        lv::lv_obj_set_style_text_color(label, lv::lv_color_hex(0xFF_FFFF), 0);
        for pad in [
            lv::lv_obj_set_style_pad_left,
            lv::lv_obj_set_style_pad_right,
            lv::lv_obj_set_style_pad_top,
            lv::lv_obj_set_style_pad_bottom,
        ] {
            pad(label, 24, 0);
        }
        lv::lv_obj_center(label);
        lv::lv_obj_add_flag(label, lv::lv_obj_flag_t_LV_OBJ_FLAG_CLICKABLE);
        lv::lv_obj_add_event_cb(
            label,
            Some(tapped),
            lv::lv_event_code_t_LV_EVENT_CLICKED,
            ptr::null_mut(),
        );
    }
    log::info!(target: "settings", "notice shown: {text}");
}

/// What the shell gives the app.
struct ShellBase<H: PowerHw, P: Sys> {
    sys: PhantomData<P>,
    power: Rc<RefCell<Power<H>>>,
    fonts: Option<FontBlob>,
    idle: Rc<RefCell<Idle>>,
    requests: Rc<Requests>,
    deep_wake: Option<u32>,
    storage: Rc<dyn Storage>,
    settings: Rc<SharedSettings>,
}

impl<H: PowerHw, P: Sys> Base for ShellBase<H, P> {
    fn fonts(&self) -> Option<&FontBlob> {
        self.fonts.as_ref()
    }

    fn now_us(&self) -> i64 {
        P::now_us()
    }

    fn mem_report(&self) -> String {
        P::mem_report()
    }

    fn flush_report(&self) -> String {
        flush_report()
    }

    /// Goes through the power state, so the link's STATUS reports the value and
    /// a screen-on restores it.
    fn set_brightness(&self, percent: u32) -> &'static str {
        // An app calls this from an LVGL event. The main loop holds the power
        // state only outside LVGL's handler, except during a forced redraw.
        let Ok(mut power) = self.power.try_borrow_mut() else {
            return "busy";
        };
        // One call per slider release: saved at once.
        self.settings.set(crate::settings::Key::Brightness, percent);
        self.settings.save_now();
        match power.set_brightness(percent) {
            Some(outcome) => outcome.name,
            None => "kept for screen on",
        }
    }

    fn keep_awake(&self) {
        self.idle.borrow_mut().keep_awake();
    }

    fn release_awake(&self) {
        self.idle.borrow_mut().release(P::now_us());
    }

    fn idle_config(&self) -> IdleConfig {
        self.idle.borrow().config()
    }

    /// The times are held to the stored ranges, applied, and saved at once.
    fn set_idle_config(&self, config: IdleConfig) {
        use crate::settings::Key;
        let config = IdleConfig {
            dim_after_s: Key::DimAfterS.limit(config.dim_after_s),
            off_after_s: Key::OffAfterS.limit(config.off_after_s),
            low_after_s: Key::LowAfterS.limit(config.low_after_s),
            dim_percent: Key::DimPercent.limit(config.dim_percent),
        };
        self.idle.borrow_mut().set_config(config);
        for (key, value) in [
            (Key::DimAfterS, config.dim_after_s),
            (Key::OffAfterS, config.off_after_s),
            (Key::LowAfterS, config.low_after_s),
            (Key::DimPercent, config.dim_percent),
        ] {
            self.settings.set(key, value);
        }
        self.settings.save_now();
    }

    fn set_radio(&self, on: bool) {
        self.requests.radio.set(Some(on));
    }

    fn deep_sleep(&self, secs: u32, word: u32) {
        self.requests.deep_sleep.set(Some((secs, word)));
    }

    fn deep_wake(&self) -> Option<u32> {
        self.deep_wake
    }

    fn storage(&self) -> &dyn Storage {
        &*self.storage
    }

    fn settings(&self) -> &dyn SettingsApi {
        &*self.settings
    }
}

/// The start of a run. `start` comes before board bring-up, `run` after it.
pub struct Shell<P: Sys> {
    sys: PhantomData<P>,
    boot: BootInfo,
    boot_us: i64,
    record: BootRecord,
}

impl<P: Sys> Shell<P> {
    /// Note the start time and log what the chip reported at start.
    pub fn start(boot: BootInfo) -> Self {
        let boot_us = P::now_us();
        log::info!(target: "power", "build: {}", build_variant());
        power::log_boot(&boot);
        let prior = boot.prior_record;
        let record = BootRecord::next(prior, boot.reset_class);
        P::store_boot_record(record);
        log::info!(
            target: "power",
            "boot record: found {:08x} {} {} {:08x} ({}); now boot {} since power-on, {} abnormal in a row",
            prior.magic,
            prior.boots,
            prior.abnormal,
            prior.check,
            if prior.valid() { "valid" } else { "not valid" },
            record.boots,
            record.abnormal
        );
        #[cfg(feature = "fault-test")]
        crate::fault_test::note_boot(&record, boot.reset_class);
        Shell {
            sys: PhantomData,
            boot,
            boot_us,
            record,
        }
    }

    /// Wait before the board starts when the safe boot has not ended a row of
    /// abnormal resets (`BootRecord::pause_ms`). It is a delay, not a deep
    /// sleep: a wake from a deep sleep would end the row. The wait does not
    /// count toward the healthy run.
    pub fn pause_after_resets(&mut self) {
        let pause_ms = self.record.pause_ms();
        if pause_ms == 0 {
            return;
        }
        log::warn!(
            target: "power",
            "boot: {} abnormal resets in a row, the safe boot did not end them: pause of {} s before the board starts",
            self.record.abnormal,
            pause_ms / 1000
        );
        let mut left = pause_ms;
        while left > 0 {
            let step = left.min(1000);
            P::delay_ms(step);
            P::feed_watchdog();
            left -= step;
        }
        self.boot_us = P::now_us();
    }

    /// True: so many resets in a row were abnormal that this boot runs
    /// without the parts the board can run without.
    pub fn skip_optional(&self) -> bool {
        self.record.skip_optional()
    }

    /// True: the reset before this boot was a panic, a watchdog or another
    /// abnormal cause.
    pub fn last_reset_abnormal(&self) -> bool {
        self.boot.reset_class == crate::hal::ResetClass::Abnormal
    }

    /// Boots since the last power-on, this one included.
    pub fn boots(&self) -> u32 {
        self.record.boots
    }

    /// Start LVGL on the board, let `app` build its UI, draw the first frame,
    /// and run the main loop.
    pub fn run<H, S, T>(self, hw: Hardware<H, S, T>, store: StoreParts, app: &mut dyn App) -> !
    where
        H: PowerHw + 'static,
        S: ScreenPort,
        T: TouchPort,
    {
        let Shell {
            boot,
            boot_us,
            record,
            ..
        } = self;
        let now_us = P::now_us;
        log::info!(target: "ui", "board up: panel, touch, backlight");
        log::info!(target: "mem", "after board init: {}", P::mem_report());

        lv_init();
        lv_bevy_ecs::logging::connect();
        // Tiny TTF logs "cache not allocated" for each glyph that one font in the
        // fallback chain lacks (lv_tiny_ttf.c, LVGL 9.5); the cache is fine. On a
        // 115200 baud console, 645 such lines held the first frame back by about 4 s.
        P::mute_log(c"ttf_get_glyph_dsc_cb");
        lv_tick_set_cb(|| (P::now_us() / 1000) as u32);

        let (hor_res, ver_res) = (BOARD.panel.width as usize, BOARD.panel.height as usize);
        let mut display = Display::new(hor_res, ver_res);
        let mut screen = hw.screen;
        let buffer = screen.draw_buffer(hor_res * LINES_PER_FLUSH * 2, DRAW_BUFFER_INTERNAL);
        let fed_us = core::cell::Cell::new(0i64);
        display.register_raw::<_, LvRgb565>(buffer, RenderMode::Partial, move |refresh| {
            let t0 = now_us();
            // A flush is progress of the main task, and the first frame has
            // hundreds of them with no pass of the main loop. Once a second
            // is enough, and a feed in every flush cost about 4 ms of the
            // first frame.
            if t0 - fed_us.get() > WATCHDOG_FEED_US {
                fed_us.set(t0);
                P::feed_watchdog();
            }
            let start = refresh.rectangle.top_left;
            let end = refresh.rectangle.bottom_right().unwrap();
            if !screen.flush(
                start.x,
                start.y,
                end.x + 1,
                end.y + 1,
                refresh.colors.as_ptr().cast(),
            ) {
                return;
            }
            FLUSH_CALLS.fetch_add(1, Ordering::Relaxed);
            FLUSH_US.fetch_add((now_us() - t0) as u32, Ordering::Relaxed);
        });

        let power = Rc::new(RefCell::new(Power::new(hw.power)));
        // The radio chip is off until an app asks for it.
        power.borrow_mut().start_with_radio_off();
        let StoreParts {
            settings,
            sink,
            #[cfg(feature = "settings-test")]
            secrets,
            #[cfg(not(feature = "settings-test"))]
                secrets: _,
        } = store;
        // The test builds keep the default idle times, so their figures stay
        // comparable with the stage 1 baselines.
        let test_build = cfg!(any(
            feature = "frame-test",
            feature = "power-test",
            feature = "radio-test",
            feature = "fault-test"
        ));
        let idle_config = if test_build {
            IdleConfig::DEFAULT
        } else {
            settings.idle_config()
        };
        let settings = Rc::new(SharedSettings::new(settings, P::now_us));
        let sink = Rc::new(RefCell::new(sink));
        let idle = Rc::new(RefCell::new(Idle::new(idle_config, now_us())));
        // A test steps through the power states by itself.
        if cfg!(any(feature = "power-test", feature = "fault-test")) {
            idle.borrow_mut().keep_awake();
        }
        let input = Rc::new(RefCell::new(TouchInput {
            port: hw.touch,
            gate: TouchGate::default(),
            answered: None,
        }));
        let mut last = Point::new(0, 0);
        let (glue_input, glue_idle) = (input.clone(), idle.clone());
        #[cfg(feature = "frame-test")]
        let drag: Rc<Cell<Option<crate::drag_test::DragScript>>> = Rc::new(Cell::new(None));
        #[cfg(feature = "frame-test")]
        let glue_drag = drag.clone();
        let mut touch_dev = InputDevice::<Pointer>::new(move || {
            let now = now_us();
            #[cfg(feature = "frame-test")]
            let script = glue_drag.get().and_then(|s| {
                if s.done(now) {
                    s.log_done();
                    glue_drag.set(None);
                }
                s.point(now)
            });
            #[cfg(not(feature = "frame-test"))]
            let script: Option<Option<(u16, u16)>> = None;
            let point = match script {
                Some(point) => point,
                None => {
                    let point = glue_input.borrow_mut().read(false, now).1;
                    #[cfg(feature = "frame-test")]
                    {
                        INPUT_CALLS.fetch_add(1, Ordering::Relaxed);
                        INPUT_US.fetch_add((now_us() - now) as u32, Ordering::Relaxed);
                    }
                    point
                }
            };
            let mut idle = glue_idle.borrow_mut();
            if let Some((x, y)) = point {
                last = Point::new(x as i32, y as i32);
                idle.touch(now);
            }
            // The touch that woke the screen is not for the UI.
            let hidden = idle.swallows(point.is_some());
            let state = if point.is_some() && !hidden {
                InputState::Pressed
            } else {
                InputState::Released
            };
            InputEvent {
                status: BufferStatus::Once,
                state,
                data: last,
            }
        });

        if let Some(ms) = TOUCH_READ_MS {
            // LVGL reads each input device from a timer of its own.
            unsafe {
                lv::lv_timer_set_period(lv::lv_indev_get_read_timer(touch_dev.raw_mut()), ms);
            }
            log::info!(target: "perf", "touch read period: {ms} ms");
        }
        if record.skip_optional() {
            log::warn!(
                target: "power",
                "boot: {} abnormal resets in a row: this boot starts without the flash fonts, touch and the link",
                record.abnormal
            );
        }
        let fonts = if record.skip_optional() {
            None
        } else {
            load_fonts::<P>((hw.fonts)())
        };
        // Logged after the first frame, so the line's console time is not
        // inside the first frame figure.
        let fonts_mem = P::mem_report();
        let requests = Rc::new(Requests::default());
        let storage = (hw.storage)(record.skip_optional());
        let stop = Rc::new(Stop {
            storage: storage.clone(),
            settings: settings.clone(),
            sink: sink.clone(),
        });
        let sleep_stop = stop.clone();
        power
            .borrow_mut()
            .set_before_deep_sleep(alloc::boxed::Box::new(move || {
                sleep_stop.before_deep_sleep::<P>()
            }));
        app.build(Rc::new(ShellBase::<H, P> {
            sys: PhantomData,
            power: power.clone(),
            fonts,
            idle: idle.clone(),
            requests: requests.clone(),
            deep_wake: boot.deep_wake.map(|wake| wake.keep.tag),
            storage: storage.clone(),
            settings: settings.clone(),
        }));
        P::feed_watchdog();
        // A deep sleep keeps the brightness; every other start takes the
        // stored one.
        let brightness = settings
            .inner
            .borrow()
            .start_brightness(boot.deep_wake.map(|wake| wake.keep.brightness));
        power.borrow_mut().set_brightness(brightness.0);
        log::info!(target: "settings", "{}", settings.inner.borrow().start_line(brightness));
        if let Some(text) = settings.status().notice() {
            show_notice(text);
        }
        log::info!(target: "perf", "draw buffer: {LINES_PER_FLUSH} lines, internal={DRAW_BUFFER_INTERNAL}");
        let draw_us = power.borrow_mut().draw_now();
        log::info!(target: "perf", "first frame: app start to drawn {} ms (draw {} ms)", (now_us() - boot_us) / 1000, draw_us / 1000);
        if let Some(wake) = boot.deep_wake {
            power.borrow().report_deep_wake(wake.wake_at_us);
            log::info!(target: "power", "deep sleep kept: brightness {}, radio wanted {}", wake.keep.brightness, wake.keep.radio_on);
            if wake.keep.radio_on {
                power.borrow_mut().set_radio(true);
            }
        }
        log::info!(target: "mem", "after the fonts: {fonts_mem}");
        power.borrow_mut().set_touch_search(!record.skip_optional());
        power.borrow().log_state("full");
        P::feed_watchdog();
        log_stack::<P>("after the first frame");
        #[cfg(feature = "frame-test")]
        if FRAME_RUN.ends_with("-drag") {
            drag.set(Some(crate::drag_test::DragScript::new(
                now_us() + DRAG_START_US,
            )));
        }
        let mut healthy = false;
        let mut last_save_us = i64::MIN / 2;
        // The idle state that the hardware is in. `idle` holds the wanted one.
        let mut applied = IdleState::Active;

        #[cfg(feature = "link")]
        let mut link = crate::link::Link::new(open_link(hw.link, record.skip_optional()));
        #[cfg(feature = "power-test")]
        let mut test =
            crate::power_test::PowerTest::new(now_us(), boot.deep_wake.map(|wake| wake.keep.tag));
        #[cfg(feature = "radio-test")]
        let mut radio_test = crate::radio_test::RadioTest::new(now_us());
        #[cfg(feature = "fault-test")]
        let mut fault_test = crate::fault_test::FaultTest::new(now_us(), &record);
        #[cfg(feature = "settings-test")]
        let mut settings_script = crate::settings_test::Script::new(record.boots, now_us());

        loop {
            P::feed_watchdog();
            let now = now_us();
            if !healthy && now - boot_us > boot::HEALTHY_AFTER_US {
                healthy = true;
                // The first frame is not the deepest call path.
                log_stack::<P>("after 30 s");
                settings.inner.borrow_mut().healthy();
                if record.abnormal > 0 {
                    P::store_boot_record(record.healthy());
                    log::info!(target: "power", "boot record: healthy run, {} abnormal in a row cleared", record.abnormal);
                }
                if record.skip_optional() {
                    // The fault did not come back without the optional parts.
                    // Touch is how a user wakes the screen, and the link is
                    // how the core board reaches this one: both come back now.
                    // If one of them is the fault, the count starts again.
                    log::info!(target: "power", "boot: touch and the link come back; the flash fonts come back at the next boot");
                    power.borrow_mut().set_touch_search(true);
                    if let Err(err) = storage.submit(Request::Remount) {
                        log::warn!(target: "card", "remount after a safe start refused: {err}");
                    }
                    #[cfg(feature = "link")]
                    {
                        link = crate::link::Link::new(open_link(hw.link, false));
                    }
                }
            }
            if let Some(answered) = input.borrow_mut().answered.take() {
                power.borrow_mut().touch_seen(answered, now);
            }
            power.borrow_mut().poll(now);
            storage.check();
            #[cfg(feature = "link")]
            link.poll(&mut power.borrow_mut());
            #[cfg(feature = "power-test")]
            test.tick(
                now_us(),
                &mut power.borrow_mut(),
                &mut link,
                &mut idle.borrow_mut(),
            );
            #[cfg(feature = "radio-test")]
            radio_test.tick(now_us(), &mut power.borrow_mut(), &mut idle.borrow_mut());
            #[cfg(feature = "fault-test")]
            if let Some(fault) = fault_test.due(now_us()) {
                make_fault::<P, H>(
                    fault,
                    &mut power.borrow_mut(),
                    &stop,
                    #[cfg(feature = "link")]
                    record.boots,
                    #[cfg(feature = "link")]
                    &mut link,
                );
            }
            if let Some(on) = requests.radio.take() {
                power.borrow_mut().set_radio(on);
            }
            #[cfg(feature = "settings-test")]
            settings_script.tick(
                now_us(),
                &TestHost::<P> {
                    sys: PhantomData,
                    stop: &stop,
                    secrets: &*secrets,
                },
            );
            if settings.take_factory_reset() {
                stop.factory_reset::<P>();
            }
            {
                let now = now_us();
                let screen_on = power.borrow().screen_live();
                let mut inner = settings.inner.borrow_mut();
                // `save_now` writes at most once a second; a later call waits.
                let save = now - last_save_us >= SAVE_NOW_GAP_US && settings.take_save_now();
                let batch = if save {
                    last_save_us = now;
                    inner.take_all()
                } else {
                    inner.due(now, screen_on)
                };
                drop(inner);
                let mut sink = sink.borrow_mut();
                if let Some(batch) = batch {
                    sink.send(batch);
                }
                while let Some(report) = sink.poll() {
                    settings.inner.borrow_mut().report(&report);
                }
            }
            if let Some((secs, word)) = requests.deep_sleep.take() {
                // Returns only when the sleep is refused.
                power.borrow_mut().deep_sleep(secs, word);
            }

            let now = now_us();
            let live = power.borrow().screen_live();
            if applied.screen_is_off() == live {
                // Something else than the idle policy changed the screen (the
                // link, a test). The policy starts again when the screen is on.
                idle.borrow_mut().reset(now);
                if applied != IdleState::Active {
                    if applied.screen_is_off() {
                        storage.set_polling(true);
                    }
                    applied = IdleState::Active;
                    app.power_changed(applied);
                }
            } else {
                // The policy has the screen off: LVGL does not run, so the
                // loop asks the touch controller.
                let mut woke = None;
                if applied.screen_is_off() {
                    let (signal, point) = input.borrow_mut().read(true, now);
                    if point.is_some() {
                        idle.borrow_mut().touch(now);
                        woke = Some(match signal {
                            TouchSignal::At(at) => (at, "the interrupt line"),
                            _ => (now, "a timed read"),
                        });
                    }
                }
                let (wanted, config) = {
                    let mut idle = idle.borrow_mut();
                    idle.set_wake_works(power.borrow().hw().touch_present());
                    idle.tick(now);
                    (idle.state(), idle.config())
                };
                if wanted != applied {
                    let mut power = power.borrow_mut();
                    // Every way out of a screen-off state turns the screen
                    // on first, also a change of the idle times that asks
                    // for the dimmed state: `dim` does nothing to a panel
                    // that sleeps, and nothing would read a touch after it.
                    let back = applied.screen_is_off() && !wanted.screen_is_off();
                    if back {
                        let (at, how) = woke.unwrap_or((now, "a request"));
                        power.restore(&alloc::format!("idle {}", applied.name()), at);
                        storage.set_polling(true);
                        // After the screen is back: a line before it
                        // would add its console time to the wake.
                        log::info!(target: "power", "idle: a touch ended {}, seen by {how}", applied.name());
                        power.log_state("full");
                    }
                    match wanted {
                        IdleState::Active if back => {}
                        IdleState::Active => {
                            power.undim();
                            log::info!(target: "power", "idle: active again, brightness {}", power.brightness());
                        }
                        IdleState::Dimmed => {
                            let percent = config.dim_percent.min(power.brightness());
                            power.dim(percent);
                            log::info!(target: "power", "idle: dimmed to {percent} after {} s without a touch", config.dim_after_s);
                        }
                        IdleState::ScreenOff => {
                            log::info!(target: "power", "idle: screen off after {} s without a touch", config.off_after_s);
                            power.panel_sleep();
                            power.log_state("idle screen off");
                            // No card traffic while the screen is off, so the
                            // low state can sleep.
                            storage.set_polling(false);
                            stop.flush::<P>("screen off");
                        }
                        IdleState::Low => {
                            log::info!(target: "power", "idle: low state after {} s with the screen off", config.low_after_s);
                            power.low_enter();
                        }
                    }
                    drop(power);
                    applied = wanted;
                    app.power_changed(applied);
                }
            }

            if power.borrow().screen_live() {
                #[cfg(feature = "frame-test")]
                let t0 = now_us();
                let next = lv_timer_handler();
                #[cfg(feature = "frame-test")]
                {
                    HANDLER_CALLS.fetch_add(1, Ordering::Relaxed);
                    HANDLER_US.fetch_add((now_us() - t0) as u32, Ordering::Relaxed);
                }
                let ms = match next {
                    NextTimerPeriod::Ready => 1,
                    NextTimerPeriod::AfterMs(ms) => ms.get().min(LOOP_WAIT_MAX_MS),
                    NextTimerPeriod::Never => LOOP_WAIT_MAX_MS,
                };
                P::delay_ms(ms);
            } else if applied.screen_is_off() {
                P::wait_touch(OFF_POLL_MS);
            } else {
                // While the panel is off, LVGL does not run: there is nothing
                // to show, and a flush to a sleeping panel would only wait.
                P::delay_ms(50);
            }
        }
    }
}
