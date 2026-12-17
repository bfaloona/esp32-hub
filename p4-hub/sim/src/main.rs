//! Mac simulator for the display board UI (RT-6 proof P-4). It runs the same
//! demo app as the board build, on LVGL 9.5 through lv_bevy_ecs, at the board's screen size.
//!
//! Usage:
//!   p4-hub-sim                 open a window; the mouse is the finger
//!   p4-hub-sim --shots DIR     write one PNG per page to DIR and exit
//!   p4-hub-sim --drag-test     time a scripted drag on the Read page
//!   --font-set NAME            with any of the above: the font set to load (default: default)
//!   --card DIR                 with any of the above: a folder that stands for the SD card
//!   --settings FILE            with any of the above: the settings file (default: target/sim-settings.txt)
//!   --set KEY=VALUE            with any of the above: change one setting and save it (repeatable)
//! Fonts for the Scripts page come from `p4-hub/fonts/fonts-NAME.bin` (see ../README.md).

use p4_hub_base::app::{App, Base};
use p4_hub_base::board::BOARD;
use p4_hub_base::fonts::FontBlob;
use p4_hub_base::idle::IdleConfig;
use p4_hub_base::settings::{
    InlineSink, Key, NS_SECRETS, NS_SETTINGS, Settings, SettingsApi, SettingsSink, SharedSettings,
    StoreState,
};
use p4_hub_base::storage::{CardLog, LocalStorage, Storage};
use p4_hub_demo as ui;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565, prelude::*};
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use std::cell::Cell;

use lv_bevy_ecs::input::{BufferStatus, InputDevice, InputEvent, InputState, Pointer};
use lv_bevy_ecs::{
    display::{Display, DrawBuffer},
    functions::*,
    support::LvRgb565,
};

mod card;
mod settings_file;

use settings_file::{FileSecrets, FileStore, SettingsFile};

const HOR_RES: usize = BOARD.panel.width as usize;
const VER_RES: usize = BOARD.panel.height as usize;

static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn now_us() -> i64 {
    START.get_or_init(Instant::now).elapsed().as_micros() as i64
}

/// The simulator's side of the base and app interface.
struct SimBase {
    fonts: Option<FontBlob>,
    storage: LocalStorage<card::SimCard>,
    settings: SharedSettings,
    sink: RefCell<InlineSink<FileStore>>,
    #[allow(dead_code)]
    secrets: FileSecrets,
}

impl SimBase {
    /// Write what is due. The simulator has no frame cost for a write, so it
    /// takes the rest rule with the screen counted as off.
    fn pump(&self) {
        let batch = if self.settings.take_save_now() {
            self.settings.inner.borrow_mut().take_all()
        } else {
            self.settings.inner.borrow_mut().due(now_us(), false)
        };
        let mut sink = self.sink.borrow_mut();
        if let Some(batch) = batch {
            sink.send(batch);
        }
        while let Some(report) = sink.poll() {
            self.settings.inner.borrow_mut().report(&report);
        }
    }
}

impl Base for SimBase {
    fn fonts(&self) -> Option<&FontBlob> {
        self.fonts.as_ref()
    }

    fn now_us(&self) -> i64 {
        now_us()
    }

    fn mem_report(&self) -> String {
        "not measured in the simulator".into()
    }

    fn flush_report(&self) -> String {
        String::new()
    }

    fn set_brightness(&self, percent: u32) -> &'static str {
        self.settings.set(Key::Brightness, percent);
        self.settings.save_now();
        "simulated"
    }

    // The simulator has no idle policy, no radio and no sleep.
    fn keep_awake(&self) {}

    fn release_awake(&self) {}

    fn idle_config(&self) -> IdleConfig {
        self.settings.inner.borrow().idle_config()
    }

    fn set_idle_config(&self, config: IdleConfig) {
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

    fn set_radio(&self, _on: bool) {}

    fn deep_sleep(&self, _secs: u32, _word: u32) {}

    fn deep_wake(&self) -> Option<u32> {
        None
    }

    fn storage(&self) -> &dyn Storage {
        &self.storage
    }

    fn settings(&self) -> &dyn SettingsApi {
        &self.settings
    }
}

/// The latest mouse state, read by LVGL's pointer callback.
#[derive(Default, Clone)]
pub struct Input(Rc<Cell<(bool, Point)>>);

impl Input {
    pub fn register(&self) -> InputDevice<Pointer> {
        let state = self.0.clone();
        InputDevice::<Pointer>::new(move || {
            let (down, p) = state.get();
            InputEvent {
                status: BufferStatus::Once,
                state: if down {
                    InputState::Pressed
                } else {
                    InputState::Released
                },
                data: p,
            }
        })
    }
}

struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("{} {}: {}", r.level(), r.target(), r.args());
        }
    }
    fn flush(&self) {}
}

fn fonts(set: &str) -> Option<FontBlob> {
    let path = format!("{}/../fonts/fonts-{set}.bin", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&path)
        .inspect_err(|why| eprintln!("no font file {path}: {why}"))
        .ok()?;
    FontBlob::parse(Box::leak(bytes.into_boxed_slice()))
        .inspect_err(|why| eprintln!("font file {path} refused: {why}"))
        .ok()
}

/// Runs LVGL timers for `ms` of wall time.
fn run_for(ms: u64, base: &SimBase) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        base.pump();
        lv_timer_handler();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn main() {
    log::set_logger(&StderrLogger).unwrap();
    log::set_max_level(log::LevelFilter::Info);
    let args: Vec<String> = std::env::args().collect();
    // The value after the option `name`.
    let arg_value = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        Some(
            args.get(at + 1)
                .unwrap_or_else(|| panic!("{name} needs a value"))
                .as_str(),
        )
    };
    let shots = arg_value("--shots").map(PathBuf::from);

    lv_init();
    lv_tick_set_cb(|| (now_us() / 1000) as u32);

    let sim = Rc::new(RefCell::new(SimulatorDisplay::<Rgb565>::new(Size::new(
        HOR_RES as u32,
        VER_RES as u32,
    ))));
    let mut display = Display::new(HOR_RES, VER_RES);
    let sim_flush = sim.clone();
    display.register(DrawBuffer::<LvRgb565>::new(HOR_RES, 100), move |refresh| {
        sim_flush
            .borrow_mut()
            .fill_contiguous(
                &refresh.rectangle,
                refresh.colors.iter().map(|px| (*px).into()),
            )
            .unwrap();
    });

    let input = Input::default();
    let _touch = input.register();

    let font_set = arg_value("--font-set").unwrap_or("default");
    let card = arg_value("--card").map(PathBuf::from);
    let settings_path = arg_value("--settings")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/target/sim-settings.txt"
            ))
        });
    let file = SettingsFile::open(settings_path);
    let hub = FileStore::new(file.clone(), NS_SETTINGS);
    let settings = Settings::load(Some(&hub), StoreState::Good);
    let readable = !settings.status().read_only;
    let base = Rc::new(SimBase {
        fonts: fonts(font_set),
        storage: LocalStorage::new(card::SimCard::new(card), false, now_us, Box::new(CardLog)),
        settings: SharedSettings::new(settings, now_us),
        sink: RefCell::new(InlineSink::new(
            hub,
            FileStore::new(file.clone(), NS_SECRETS),
        )),
        secrets: FileSecrets::new(FileStore::new(file, NS_SECRETS), readable),
    });
    let brightness = base.settings.inner.borrow().start_brightness(None);
    log::info!(target: "settings", "{}", base.settings.inner.borrow().start_line(brightness));
    for change in args
        .windows(2)
        .filter(|w| w[0] == "--set")
        .map(|w| w[1].as_str())
    {
        set_one(&base.settings, change);
    }
    base.pump();
    ui::Demo::new("esp32-hub (Rust, lv_bevy_ecs, simulator)").build(base.clone());
    if let Some(text) = base.settings.status().notice() {
        p4_hub_base::shell::show_notice(text);
    }
    // The board writes the schema after 30 s of health, to keep it from an
    // image that may roll back. The simulator has no rollback.
    base.settings.inner.borrow_mut().healthy();

    if args.iter().any(|a| a == "--drag-test") {
        drag_test(&input, &base);
        return;
    }

    if let Some(dir) = shots {
        std::fs::create_dir_all(&dir).unwrap();
        let settings = OutputSettingsBuilder::new().scale(1).build();
        for (i, name) in ui::PAGE_NAMES.iter().enumerate() {
            ui::show_page(i);
            if *name == "Read" {
                ui::scroll_read(1500);
            }
            run_for(400, &base);
            let path = dir.join(format!("sim-{}-{}.png", i + 1, name.to_lowercase()));
            sim.borrow()
                .to_rgb_output_image(&settings)
                .save_png(&path)
                .unwrap();
            println!("wrote {}", path.display());
        }
        return;
    }

    #[cfg(feature = "window")]
    window::run(sim, input, &base);
    #[cfg(not(feature = "window"))]
    eprintln!("built without the window feature; use --shots DIR");
}

/// Scripted finger drag on the Read page: press, hold 100 ms, then move up
/// 8 px every 16 ms for 1 s. Logs the slowest LVGL handler calls.
fn drag_test(input: &Input, base: &SimBase) {
    ui::show_page(1);
    run_for(500, base);
    let mut y = 450;
    let mut slow = Vec::new();
    let t0 = Instant::now();
    input.0.set((true, Point::new(500, y)));
    for step in 0..70 {
        if step >= 6 {
            y -= 8;
            input.0.set((true, Point::new(500, y)));
        }
        let t = Instant::now();
        lv_timer_handler();
        let d = t.elapsed();
        slow.push((d, step, t0.elapsed()));
        std::thread::sleep(Duration::from_millis(16));
    }
    input.0.set((false, Point::new(500, y)));
    run_for(100, base);
    slow.sort_by(|a, b| b.0.cmp(&a.0));
    for (d, step, at) in slow.iter().take(5) {
        println!(
            "handler {:.1} ms at step {step} ({:.0} ms after press)",
            d.as_secs_f64() * 1000.0,
            at.as_secs_f64() * 1000.0
        );
    }
}

#[cfg(feature = "window")]
mod window {
    use super::*;
    use embedded_graphics_simulator::{SimulatorEvent, Window};

    pub fn run(sim: Rc<RefCell<SimulatorDisplay<Rgb565>>>, input: Input, base: &SimBase) {
        let settings = OutputSettingsBuilder::new().scale(1).build();
        let mut window = Window::new("esp32-hub display board (simulator)", &settings);
        loop {
            base.pump();
            lv_timer_handler();
            window.update(&sim.borrow());
            for event in window.events() {
                let (down, p) = input.0.get();
                match event {
                    SimulatorEvent::MouseButtonDown { point, .. } => input.0.set((true, point)),
                    SimulatorEvent::MouseButtonUp { point, .. } => input.0.set((false, point)),
                    SimulatorEvent::MouseMove { point } if down => input.0.set((true, point)),
                    SimulatorEvent::MouseMove { .. } => input.0.set((false, p)),
                    SimulatorEvent::Quit => {
                        let batch = base.settings.inner.borrow_mut().take_all();
                        if let Some(batch) = batch {
                            base.sink.borrow_mut().send(batch);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// `--set KEY=VALUE`: change one setting by its stored key name and save it.
fn set_one(settings: &SharedSettings, change: &str) {
    let Some((name, value)) = change.split_once('=') else {
        eprintln!("--set needs KEY=VALUE, got {change}");
        return;
    };
    let alias = match name {
        "brightness" => "bright",
        other => other,
    };
    let Some(key) = Key::ALL.iter().copied().find(|key| key.name() == alias) else {
        eprintln!("--set: unknown key {name}");
        return;
    };
    let Ok(value) = value.parse::<u32>() else {
        eprintln!("--set: {value} is not a number");
        return;
    };
    let kept = settings.set(key, value);
    settings.save_now();
    log::info!(target: "settings", "set {} = {kept}", key.name());
}
