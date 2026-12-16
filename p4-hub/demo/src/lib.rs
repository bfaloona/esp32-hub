//! The demo UI, shared by the board build and the Mac simulator.
//!
//! Pages: Controls (the touch demo), Read (RT-6 proofs P-2, P-3, P-5: a long
//! wrapped text with touch scroll and an auto-scroll timing test) and Scripts
//! (proof P-1: UTF-8 lines in many scripts with TrueType fonts).
//! Every control event is logged under the `ui` target; frame times and memory
//! under the `perf` and `mem` targets.

use core::cell::{Cell, RefCell};
use core::ffi::{CStr, c_void};
use core::ptr;
use std::ffi::CString;
use std::rc::Rc;

use lv_bevy_ecs::{
    events::EventCode,
    functions::*,
    support::Align,
    sys,
    widgets::{Button, Label, Obj, RawObj, Slider, Switch, Wdg},
};
use p4_hub_base::app::{App, Base};
use p4_hub_base::fonts::FontBlob;

const TEXT: u32 = 0xe8e8e8;

#[cfg(not(feature = "frame-test"))]
pub const PAGE_NAMES: &[&str] = &["Controls", "Read", "Scripts"];
/// The frame test build adds a measurement page: the Read page's text in a
/// TrueType font. It is built when it is first shown.
#[cfg(feature = "frame-test")]
pub const PAGE_NAMES: &[&str] = &["Controls", "Read", "Scripts", "TrueType"];
/// The index of the Read page in `PAGE_NAMES`.
const READ_PAGE: usize = 1;
#[cfg(feature = "frame-test")]
const TTF_PAGE: usize = 3;
/// The font size of the TrueType page: the size of the Read page's font.
#[cfg(feature = "frame-test")]
const TTF_PX: i32 = 24;

/// What the frame test build runs after start, from the build setting
/// `P4_FRAME_RUN`:
/// - `read` (the default): the auto-scroll on the Read page.
/// - `ttf`: the auto-scroll on the TrueType page.
/// - `ttf-mixed`: the same, with a line in each other script of the font set
///   between the sentences.
/// - `pages`: each page once, for the memory figures.
/// - `read-drag`, `ttf-drag`: the page only; the base then drags a stand-in
///   finger over it.
#[cfg(feature = "frame-test")]
const FRAME_RUN: &str = match option_env!("P4_FRAME_RUN") {
    Some(run) => run,
    None => "read",
};

/// Paragraphs in the Read page. 100 paragraphs of about 2 KB give the 200 KB
/// text that proof P-2 asks for.
pub const READ_PARAGRAPHS: usize = 100;

/// Space between paragraphs on the Read page.
const READ_ROW_GAP: i32 = 14;
const AUTOSCROLL_MS: i64 = 5_000;
const AUTOSCROLL_STEP_PX: i32 = 6;

struct Ui {
    base: Rc<dyn Base>,
    count: i32,
    last_drag_log_us: i64,
    /// True while the Read page holds the board awake.
    reading: bool,
    count_label: Wdg,
    switch_label: Wdg,
    slider_label: Wdg,
    pad_label: Wdg,
    pad_dot: Wdg,
    last_label: Wdg,
    read_status: Wdg,
    read_box: *mut sys::lv_obj_t,
    /// The Read page's text. The TrueType page shows the same bytes.
    #[cfg(feature = "frame-test")]
    read_text: &'static [u8],
    /// The TrueType page's text box. Null until the page is first shown.
    #[cfg(feature = "frame-test")]
    ttf_box: *mut sys::lv_obj_t,
    pages: Vec<*mut sys::lv_obj_t>,
    /// The page on show.
    page: usize,
    /// Which pages were shown at least once.
    shown: Vec<bool>,
    autoscroll_end_us: Option<i64>,
}

/// Frame timing from the display's render events.
#[derive(Default, Clone, Copy)]
struct FrameStats {
    render_start_us: i64,
    frames: u32,
    total_us: i64,
    max_us: i64,
}

thread_local! {
    // LVGL is single-threaded: setup and every callback run on one thread.
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    static SECOND: Cell<FrameStats> = Cell::new(FrameStats { render_start_us: 0, frames: 0, total_us: 0, max_us: 0 });
    static SCROLL_CALLS: Cell<(u32, i64, i64)> = const { Cell::new((0, 0, 0)) };
    static REFR: Cell<(i64, u32, i64, i64)> = const { Cell::new((0, 0, 0, 0)) };
    static RUN: Cell<FrameStats> = Cell::new(FrameStats { render_start_us: 0, frames: 0, total_us: 0, max_us: 0 });
    // A page's first show that waits for its first draw: the page, the time
    // of the request, and the time its build took.
    static FIRST_SHOW: Cell<Option<(usize, i64, i64)>> = const { Cell::new(None) };
}

fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> R {
    UI.with_borrow_mut(|ui| f(ui.as_mut().expect("UI not built")))
}

fn now_us() -> i64 {
    with_ui(|ui| ui.base.now_us())
}

fn set_text(w: &mut Wdg, text: &str) {
    let c = CString::new(text).unwrap();
    // lv_label_set_text copies the string.
    unsafe { sys::lv_label_set_text(w.raw_mut(), c.as_ptr()) };
}

fn symbol(bytes: &'static [u8]) -> &'static CStr {
    CStr::from_bytes_with_nul(bytes).unwrap()
}

fn label(parent: &mut Wdg, text: &str, f: &'static sys::lv_font_t) -> Wdg {
    let mut l = Label::new();
    l.set_parent(parent);
    let c = CString::new(text).unwrap();
    l.set_text(&c);
    l.set_style_text_font(f, 0);
    Label::leak(l)
}

fn panel(parent: &mut Wdg, x: i32, y: i32, w: i32, h: i32) -> Wdg {
    let mut o = Obj::new();
    o.set_parent(parent);
    o.set_size(w, h);
    o.set_pos(x, y);
    o.set_style_bg_opa(0, 0);
    o.set_style_border_width(0, 0);
    o.set_style_radius(0, 0);
    // The default theme gives plain containers dark text; this UI is light on dark.
    o.set_style_text_color(lv_color_hex(TEXT), 0);
    o.remove_flag(sys::lv_obj_flag_t_LV_OBJ_FLAG_SCROLLABLE);
    let mut o = Obj::leak(o);
    pad_all(&mut o, 0);
    o
}

/// lv_obj_set_style_pad_all is static inline, so the binding has no method for it.
fn pad_all(w: &mut Wdg, px: i32) {
    w.set_style_pad_left(px, 0);
    w.set_style_pad_right(px, 0);
    w.set_style_pad_top(px, 0);
    w.set_style_pad_bottom(px, 0);
}

fn f20() -> &'static sys::lv_font_t {
    unsafe { &sys::lv_font_montserrat_20 }
}
fn f24() -> &'static sys::lv_font_t {
    unsafe { &sys::lv_font_montserrat_24 }
}
fn f30() -> &'static sys::lv_font_t {
    unsafe { &sys::lv_font_montserrat_30 }
}

/// The demo app: three test pages. It is the fixed load for measurements.
pub struct Demo {
    title: String,
}

impl Demo {
    /// `title` is the line at the top of the screen.
    pub fn new(title: &str) -> Self {
        Demo {
            title: title.into(),
        }
    }
}

impl App for Demo {
    fn build(&mut self, base: Rc<dyn Base>) {
        build(base, &self.title);
        log::info!(target: "ui", "touch demo ready (Rust, LVGL 9.5 via lv_bevy_ecs)");
    }
}

/// Builds the whole UI on the active screen. Called once, after the display exists.
fn build(base: Rc<dyn Base>, title: &str) {
    let mut scr = Wdg::from_ptr(unsafe { sys::lv_screen_active() });
    scr.set_style_bg_color(lv_color_hex(0x15181d), 0);
    scr.set_style_text_color(lv_color_hex(TEXT), 0);

    let mut t = label(&mut scr, title, f24());
    t.set_pos(20, 10);
    let mut last_label = label(&mut scr, "Touch a control", f20());
    last_label.set_pos(20, 46);

    let mut pages = Vec::new();
    for _ in PAGE_NAMES {
        pages.push(panel(&mut scr, 0, 80, 1024, 520).raw_mut());
    }
    let last = PAGE_NAMES.len() as i32 - 1;
    // Four buttons (the frame test build) need a narrower button.
    let width = if last > 2 { 130 } else { 150 };
    for (i, name) in PAGE_NAMES.iter().enumerate() {
        let mut b = Button::new();
        b.set_parent(&mut scr);
        b.set_size(width, 60);
        b.align(
            Align::TopRight.into(),
            -20 - (last - i as i32) * (width + 10),
            10,
        );
        b.add_event_cb(EventCode::Clicked, move |_| {
            show_page(i);
            log::info!(target: "ui", "page {}", PAGE_NAMES[i]);
        });
        let mut b = Button::leak(b);
        let mut l = label(&mut b, name, f24());
        l.align(Align::Center.into(), 0, 0);
    }

    let mut controls = Wdg::from_ptr(pages[0]);
    let parts = build_controls(&mut controls);
    let mut read = Wdg::from_ptr(pages[1]);
    let text = read_text();
    let (read_status, read_box) = build_read(&mut read, text);
    let mut scripts = Wdg::from_ptr(pages[2]);
    build_scripts(&mut scripts, base.fonts());

    UI.set(Some(Ui {
        base: base.clone(),
        count: 0,
        last_drag_log_us: 0,
        reading: false,
        count_label: parts.0,
        switch_label: parts.1,
        slider_label: parts.2,
        pad_label: parts.3,
        pad_dot: parts.4,
        last_label,
        read_status,
        read_box,
        #[cfg(feature = "frame-test")]
        read_text: text,
        #[cfg(feature = "frame-test")]
        ttf_box: ptr::null_mut(),
        pages,
        page: 0,
        // The first page's first show is the first frame, which the base
        // times; a line here would add its console time to that figure.
        shown: PAGE_NAMES.iter().enumerate().map(|(i, _)| i == 0).collect(),
        autoscroll_end_us: None,
    }));
    show_page(0);

    unsafe {
        sys::lv_display_add_event_cb(
            sys::lv_display_get_default(),
            Some(display_event),
            sys::lv_event_code_t_LV_EVENT_ALL,
            ptr::null_mut(),
        );
        sys::lv_timer_create(Some(stats_tick), 1000, ptr::null_mut());
        // Run the frame test once after boot, so frame times need no tap.
        #[cfg(feature = "frame-test")]
        sys::lv_timer_create(Some(boot_run), 3000, ptr::null_mut());
    }
    log::info!(target: "mem", "after build: {}", base.mem_report());
}

/// Shows one page and hides the others.
pub fn show_page(index: usize) {
    let first = with_ui(|ui| !core::mem::replace(&mut ui.shown[index], true));
    if first {
        // The line with the time and the memory comes after the page's first
        // draw (`display_event`).
        let t0 = now_us();
        #[cfg(feature = "frame-test")]
        if index == TTF_PAGE {
            // Built in steps; its line comes when the last step is done.
            build_ttf(FRAME_RUN == "ttf-mixed");
        } else {
            FIRST_SHOW.set(Some((index, t0, now_us() - t0)));
        }
        #[cfg(not(feature = "frame-test"))]
        FIRST_SHOW.set(Some((index, t0, now_us() - t0)));
    }
    with_ui(|ui| {
        ui.page = index;
        for (i, &p) in ui.pages.iter().enumerate() {
            unsafe {
                if i == index {
                    sys::lv_obj_remove_flag(p, sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN);
                } else {
                    sys::lv_obj_add_flag(p, sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN);
                }
            }
        }
        // A page of text takes longer to read than the idle times allow.
        #[cfg(feature = "frame-test")]
        let reading = index == READ_PAGE || index == TTF_PAGE;
        #[cfg(not(feature = "frame-test"))]
        let reading = index == READ_PAGE;
        if reading != ui.reading {
            ui.reading = reading;
            if reading {
                ui.base.keep_awake();
            } else {
                ui.base.release_awake();
            }
        }
    });
}

/// Scrolls the text of the page on show by `dy` pixels (positive moves down
/// the text): the Read page's, or the TrueType page's in the frame test build.
/// Uses the raw scroll, as a finger drag does: `lv_obj_scroll_by` also sends
/// scroll begin and end events on every call.
pub fn scroll_read(dy: i32) {
    let b = with_ui(|ui| {
        #[cfg(feature = "frame-test")]
        if ui.page == TTF_PAGE && !ui.ttf_box.is_null() {
            return ui.ttf_box;
        }
        ui.read_box
    });
    unsafe { sys::lv_obj_scroll_by_raw(b, 0, -dy) };
}

fn make_button(parent: &mut Wdg, sym: &CStr, step: i32) -> Wdg {
    let mut btn = Button::new();
    btn.set_parent(parent);
    btn.set_size(130, 90);
    btn.add_event_cb(EventCode::Clicked, move |_| {
        with_ui(|ui| {
            ui.count += step;
            let count = ui.count;
            set_text(&mut ui.count_label, &count.to_string());
            let name = if step > 0 { "plus" } else { "minus" };
            log::info!(target: "ui", "button {name}, count={count}");
            set_text(
                &mut ui.last_label,
                if step > 0 {
                    "Last: plus"
                } else {
                    "Last: minus"
                },
            );
        });
    });
    let mut btn = Button::leak(btn);
    let mut l = label(&mut btn, sym.to_str().unwrap(), f30());
    l.align(Align::Center.into(), 0, 0);
    btn
}

fn build_controls(page: &mut Wdg) -> (Wdg, Wdg, Wdg, Wdg, Wdg) {
    // Left column: counter, switch, backlight slider.
    let mut minus = make_button(page, symbol(sys::LV_SYMBOL_MINUS), -1);
    minus.set_pos(30, 20);
    let mut count_label = label(page, "0", f30());
    count_label.set_width(140);
    count_label.set_style_text_align(sys::lv_text_align_t_LV_TEXT_ALIGN_CENTER, 0);
    count_label.set_pos(165, 48);
    let mut plus = make_button(page, symbol(sys::LV_SYMBOL_PLUS), 1);
    plus.set_pos(310, 20);

    let mut sw = Switch::new();
    sw.set_parent(page);
    sw.set_size(120, 60);
    sw.set_pos(30, 170);
    sw.add_event_cb(EventCode::ValueChanged, |mut e| {
        let target = unsafe { sys::lv_event_get_target_obj(e.raw_mut()) };
        let on = unsafe { sys::lv_obj_has_state(target, sys::lv_state_t_LV_STATE_CHECKED) };
        with_ui(|ui| {
            set_text(
                &mut ui.switch_label,
                if on { "Switch: on" } else { "Switch: off" },
            );
            log::info!(target: "ui", "switch {}", if on { "on" } else { "off" });
            set_text(&mut ui.last_label, "Last: switch");
        });
    });
    Switch::leak(sw);
    let mut switch_label = label(page, "Switch: off", f24());
    switch_label.set_pos(175, 185);

    let mut slider_label = label(page, "Backlight: 100%", f24());
    slider_label.set_pos(30, 290);
    let mut slider = Slider::new();
    slider.set_parent(page);
    slider.set_size(400, 30);
    slider.set_range(10, 100);
    slider.set_value(100, false);
    slider.set_pos(40, 350);
    for code in [EventCode::ValueChanged, EventCode::Released] {
        slider.add_event_cb(code, move |mut e| {
            let target = unsafe { sys::lv_event_get_target_obj(e.raw_mut()) };
            let value = unsafe { sys::lv_slider_get_value(target) };
            let released = unsafe { sys::lv_event_get_code(e.raw_mut()) }
                == sys::lv_event_code_t_LV_EVENT_RELEASED;
            with_ui(|ui| {
                set_text(&mut ui.slider_label, &format!("Backlight: {value}%"));
                if released {
                    let result = ui.base.set_brightness(value as u32);
                    log::info!(target: "ui", "backlight {value}% ({result})");
                    set_text(&mut ui.last_label, "Last: backlight");
                }
            });
        });
    }
    Slider::leak(slider);

    // Right side: a pad that shows where the finger is.
    let mut pad = Obj::new();
    pad.set_parent(page);
    pad.set_size(480, 430);
    pad.align(Align::TopRight.into(), -30, 20);
    pad.set_style_bg_color(lv_color_hex(0x232a33), 0);
    pad.set_style_border_color(lv_color_hex(0x4a5563), 0);
    pad.set_style_text_color(lv_color_hex(TEXT), 0);
    pad.remove_flag(sys::lv_obj_flag_t_LV_OBJ_FLAG_SCROLLABLE);
    for code in [EventCode::Pressed, EventCode::Pressing, EventCode::Released] {
        pad.add_event_cb(code, pad_event);
    }
    let mut pad = Obj::leak(pad);

    let mut pad_label = label(&mut pad, "Touch pad", f24());
    pad_label.align(Align::TopLeft.into(), 0, 0);

    let mut dot = Obj::new();
    dot.set_parent(&mut pad);
    dot.set_size(24, 24);
    dot.set_style_radius(sys::LV_RADIUS_CIRCLE as _, 0);
    dot.set_style_bg_color(lv_color_hex(0xf2a33a), 0);
    dot.set_style_border_width(0, 0);
    dot.add_flag(
        sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN | sys::lv_obj_flag_t_LV_OBJ_FLAG_IGNORE_LAYOUT,
    );
    dot.remove_flag(sys::lv_obj_flag_t_LV_OBJ_FLAG_CLICKABLE);
    let pad_dot = Obj::leak(dot);

    (count_label, switch_label, slider_label, pad_label, pad_dot)
}

fn pad_event(mut e: lv_bevy_ecs::events::Event) {
    let (code, pad) = unsafe {
        (
            sys::lv_event_get_code(e.raw_mut()),
            sys::lv_event_get_target_obj(e.raw_mut()),
        )
    };
    let mut p = sys::lv_point_t { x: 0, y: 0 };
    let mut area = sys::lv_area_t {
        x1: 0,
        y1: 0,
        x2: 0,
        y2: 0,
    };
    unsafe {
        sys::lv_indev_get_point(sys::lv_indev_active(), &mut p);
        sys::lv_obj_get_coords(pad, &mut area);
    }
    let now = now_us();
    with_ui(|ui| {
        ui.pad_dot.set_pos(p.x - area.x1 - 12, p.y - area.y1 - 12);
        ui.pad_dot
            .remove_flag(sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN);
        set_text(&mut ui.pad_label, &format!("x={}  y={}", p.x, p.y));
        if code == sys::lv_event_code_t_LV_EVENT_PRESSED {
            log::info!(target: "ui", "pad press x={} y={}", p.x, p.y);
            set_text(&mut ui.last_label, "Last: pad");
        } else if code == sys::lv_event_code_t_LV_EVENT_RELEASED {
            log::info!(target: "ui", "pad release x={} y={}", p.x, p.y);
        } else if now - ui.last_drag_log_us > 200_000 {
            log::info!(target: "ui", "pad drag x={} y={}", p.x, p.y);
            ui.last_drag_log_us = now;
        }
    });
}

const FILLER: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. ";

/// The 200 KB reading text: numbered paragraphs of filler, NUL-separated in
/// one allocation (large, so it lands in PSRAM on the board) and shown with
/// `lv_label_set_text_static`, the way a reader would show text loaded from SD.
fn read_text() -> &'static [u8] {
    let mut s = String::with_capacity(READ_PARAGRAPHS * 2100);
    for n in 1..=READ_PARAGRAPHS {
        let start = s.len();
        s.push_str(&format!("{n}. "));
        while s.len() - start < 1700 {
            s.push_str(FILLER);
        }
        s.push('\0');
    }
    Box::leak(s.into_bytes().into_boxed_slice())
}

fn build_read(page: &mut Wdg, text: &'static [u8]) -> (Wdg, *mut sys::lv_obj_t) {
    let mut btn = Button::new();
    btn.set_parent(page);
    btn.set_size(260, 54);
    btn.set_pos(20, 6);
    btn.add_event_cb(EventCode::Clicked, |_| start_autoscroll());
    let mut btn = Button::leak(btn);
    let mut l = label(&mut btn, "Auto-scroll test", f24());
    l.align(Align::Center.into(), 0, 0);

    let mut status = label(page, "", f20());
    status.set_pos(300, 22);
    set_text(
        &mut status,
        &format!(
            "{} paragraphs, {} KB. Drag to scroll.",
            READ_PARAGRAPHS,
            text.len() / 1024
        ),
    );

    let box_ptr = text_box(page, text, f24());
    (status, box_ptr)
}

/// A scrolling box with one label for each paragraph of `text` (paragraphs end
/// in a NUL), in `font`. The Read page and the TrueType page share it, so
/// the two differ in the font only.
fn text_box(
    page: &mut Wdg,
    text: &'static [u8],
    font: &'static sys::lv_font_t,
) -> *mut sys::lv_obj_t {
    let mut b = Obj::new();
    // No theme styles on the text box. With them, each drag on the P4 began
    // with a pause of about 1 s; the likely cause is that the theme styles the
    // pressed and scrolled states, and each state change refreshed the style
    // of every paragraph.
    unsafe { sys::lv_obj_remove_style_all(b.raw_mut()) };
    b.set_parent(page);
    b.set_size(984, 440);
    b.set_pos(20, 70);
    b.set_style_bg_opa(255, 0);
    b.set_style_radius(6, 0);
    let sb = sys::lv_part_t_LV_PART_SCROLLBAR;
    b.set_style_bg_color(lv_color_hex(0x6b7685), sb);
    b.set_style_bg_opa(255, sb);
    b.set_style_width(6, sb);
    b.set_style_radius(3, sb);
    b.set_style_pad_right(4, sb);
    b.set_style_bg_color(lv_color_hex(0x1d2229), 0);
    b.set_style_text_color(lv_color_hex(TEXT), 0);
    b.set_style_border_width(0, 0);
    b.set_style_pad_row(READ_ROW_GAP, 0);
    unsafe {
        sys::lv_obj_set_flex_flow(b.raw_mut(), sys::lv_flex_flow_t_LV_FLEX_FLOW_COLUMN);
        sys::lv_obj_set_scroll_dir(b.raw_mut(), sys::lv_dir_t_LV_DIR_VER);
    }
    let mut b = Obj::leak(b);
    pad_all(&mut b, 16);
    let box_ptr = b.raw_mut();
    unsafe {
        for code in [
            sys::lv_event_code_t_LV_EVENT_PRESSED,
            sys::lv_event_code_t_LV_EVENT_SCROLL_BEGIN,
            sys::lv_event_code_t_LV_EVENT_SCROLL,
            sys::lv_event_code_t_LV_EVENT_RELEASED,
        ] {
            sys::lv_obj_add_event_cb(box_ptr, Some(drag_event), code, ptr::null_mut());
        }
    }

    add_paragraphs(
        &mut b,
        text.split(|&c| c == 0).filter(|p| !p.is_empty()),
        font,
    );
    box_ptr
}

/// One label for each paragraph. A paragraph's bytes end in a NUL (the one
/// that `split` removed), so its pointer is a valid C string.
fn add_paragraphs(
    b: &mut Wdg,
    paragraphs: impl Iterator<Item = &'static [u8]>,
    font: &'static sys::lv_font_t,
) {
    for para in paragraphs {
        let mut l = Label::new();
        l.set_parent(b);
        l.set_width(950);
        l.set_style_text_font(font, 0);
        unsafe { sys::lv_label_set_text_static(l.raw_mut(), para.as_ptr().cast()) };
        Label::leak(l);
    }
}

/// The TrueType page while it is built.
#[cfg(feature = "frame-test")]
struct TtfBuild {
    paragraphs: Vec<&'static [u8]>,
    next: usize,
    font: &'static sys::lv_font_t,
    /// When the page was asked for.
    asked_us: i64,
    /// The time inside the build steps, and the longest step.
    build_us: i64,
    longest_us: i64,
}

#[cfg(feature = "frame-test")]
thread_local! {
    static TTF_BUILD: RefCell<Option<TtfBuild>> = const { RefCell::new(None) };
    static TTF_READY: Cell<bool> = const { Cell::new(false) };
}

/// Paragraphs for each build step of the TrueType page. LVGL lays a label's
/// text out when the label gets it, and with a TrueType font the whole text
/// in one step took more than the 5 s that the base's watchdog allows.
#[cfg(feature = "frame-test")]
const TTF_STEP_PARAGRAPHS: usize = 2;

#[cfg(feature = "frame-test")]
unsafe extern "C" fn ttf_build_step(t: *mut sys::lv_timer_t) {
    let t0 = now_us();
    let (mut b, range, font) = TTF_BUILD.with_borrow(|build| {
        let build = build.as_ref().expect("no TrueType build");
        let end = (build.next + TTF_STEP_PARAGRAPHS).min(build.paragraphs.len());
        (
            Wdg::from_ptr(with_ui(|ui| ui.ttf_box)),
            build.paragraphs[build.next..end].to_vec(),
            build.font,
        )
    });
    add_paragraphs(&mut b, range.iter().copied(), font);
    let took = now_us() - t0;
    let done = TTF_BUILD.with_borrow_mut(|build| {
        let build = build.as_mut().unwrap();
        build.next += range.len();
        build.build_us += took;
        build.longest_us = build.longest_us.max(took);
        build.next >= build.paragraphs.len()
    });
    if done {
        unsafe { sys::lv_timer_delete(t) };
        let build = TTF_BUILD.take().unwrap();
        // LVGL lays the new labels out at the start of its next refresh, so
        // the refresh time less the render time is the layout.
        let (_, refreshes, refresh_us, _) = REFR.get();
        let render = RUN.get();
        log::info!(
            target: "perf",
            "page TrueType built: {} paragraphs in steps of {TTF_STEP_PARAGRAPHS}, {} ms after the request: {} ms in the steps (longest {} ms), {} ms in {refreshes} refreshes, of which {} ms in {} renders",
            build.paragraphs.len(),
            (now_us() - build.asked_us) / 1000,
            build.build_us / 1000,
            build.longest_us / 1000,
            refresh_us / 1000,
            render.total_us / 1000,
            render.frames
        );
        // The line with the first draw of the whole page follows.
        FIRST_SHOW.set(Some((TTF_PAGE, build.asked_us, build.build_us)));
        TTF_READY.set(true);
    }
}

/// Builds the TrueType page: the Read page's box and text in the font set's
/// first font, with the other fonts of the set as its fallbacks. `mixed`
/// puts a line in each other script of the set between the sentences.
#[cfg(feature = "frame-test")]
fn build_ttf(mixed: bool) {
    let (page, text, fonts) = with_ui(|ui| {
        let fonts = ui.base.fonts().map(|f| ttf_chain(f, TTF_PX));
        (ui.pages[TTF_PAGE], ui.read_text, fonts)
    });
    let mut page = Wdg::from_ptr(page);
    let Some(Some(font)) = fonts else {
        let mut l = label(&mut page, "No font file: no TrueType page.", f24());
        l.set_pos(30, 30);
        return;
    };
    let text = if mixed { mixed_text() } else { text };
    let mut note = label(
        &mut page,
        &format!(
            "The Read page's text through Tiny TTF, {TTF_PX} px{}. Drag to scroll.",
            if mixed { ", mixed scripts" } else { "" }
        ),
        f20(),
    );
    note.set_pos(20, 22);
    let b = text_box(&mut page, &[], font);
    with_ui(|ui| ui.ttf_box = b);
    RUN.set(FrameStats::default());
    REFR.set((0, 0, 0, 0));
    TTF_BUILD.set(Some(TtfBuild {
        paragraphs: text.split(|&c| c == 0).filter(|p| !p.is_empty()).collect(),
        next: 0,
        font,
        asked_us: now_us(),
        build_us: 0,
        longest_us: 0,
    }));
    unsafe { sys::lv_timer_create(Some(ttf_build_step), 1, ptr::null_mut()) };
}

/// The reading text with a line in another script after each sentence group:
/// every script line of the Scripts page that the font set carries, in turn.
#[cfg(feature = "frame-test")]
fn mixed_text() -> &'static [u8] {
    let lines: Vec<&str> = with_ui(|ui| {
        SCRIPT_LINES
            .iter()
            .filter(|(_, _, script)| {
                script.is_some_and(|s| ui.base.fonts().is_some_and(|f| f.has(s)))
            })
            .map(|(_, text, _)| *text)
            .collect()
    });
    let mut s = String::with_capacity(READ_PARAGRAPHS * 2300);
    let mut next = 0;
    for n in 1..=READ_PARAGRAPHS {
        let start = s.len();
        s.push_str(&format!("{n}. "));
        while s.len() - start < 1700 {
            s.push_str(FILLER);
            if !lines.is_empty() {
                s.push_str(lines[next % lines.len()]);
                s.push(' ');
                next += 1;
            }
        }
        s.push('\0');
    }
    Box::leak(s.into_bytes().into_boxed_slice())
}

/// The frame test, 3 s after start: show the run's page, and start the run
/// 1 s later, so the page's first draw is not inside the run.
#[cfg(feature = "frame-test")]
unsafe extern "C" fn boot_run(t: *mut sys::lv_timer_t) {
    thread_local! { static STEP: Cell<usize> = const { Cell::new(0) }; }
    let step = STEP.replace(STEP.get() + 1);
    let done = || unsafe { sys::lv_timer_delete(t) };
    if FRAME_RUN == "pages" {
        // Each page once, the first page last, so every first show is logged.
        if step < PAGE_NAMES.len() {
            show_page((step + 1) % PAGE_NAMES.len());
            unsafe { sys::lv_timer_set_period(t, 1500) };
        } else {
            let mem = with_ui(|ui| ui.base.mem_report());
            log::info!(target: "mem", "after every page: {mem}");
            done();
        }
        return;
    }
    if step == 0 {
        log::info!(target: "perf", "frame run \"{FRAME_RUN}\"");
        show_page(if FRAME_RUN.starts_with("ttf") {
            TTF_PAGE
        } else {
            READ_PAGE
        });
        unsafe { sys::lv_timer_set_period(t, 1000) };
        return;
    }
    if FRAME_RUN.starts_with("ttf") && !TTF_READY.get() {
        // Still building: look again in 1 s.
        return;
    }
    done();
    if !FRAME_RUN.ends_with("-drag") {
        start_autoscroll();
    }
}

/// Logs the drag-start delay on the Read page: touch-down to scroll begin, and
/// scroll begin to the first scroll step.
unsafe extern "C" fn drag_event(e: *mut sys::lv_event_t) {
    thread_local! { static T: Cell<(i64, i64, bool)> = const { Cell::new((0, 0, false)) }; }
    let code = unsafe { sys::lv_event_get_code(e) };
    let now = now_us();
    let (pressed, begin, moved) = T.get();
    if code == sys::lv_event_code_t_LV_EVENT_PRESSED {
        T.set((now, 0, false));
    } else if code == sys::lv_event_code_t_LV_EVENT_SCROLL_BEGIN && pressed > 0 {
        T.set((pressed, now, false));
    } else if code == sys::lv_event_code_t_LV_EVENT_SCROLL && pressed > 0 && begin > 0 && !moved {
        T.set((pressed, begin, true));
        log::info!(
            target: "perf",
            "drag start: press to scroll begin {:.1} ms, scroll begin to first step {:.1} ms, first step at {:.1} ms",
            (begin - pressed) as f32 / 1000.0,
            (now - begin) as f32 / 1000.0,
            now as f32 / 1000.0
        );
    } else if code == sys::lv_event_code_t_LV_EVENT_RELEASED {
        T.set((0, 0, false));
    }
}

fn start_autoscroll() {
    let now = now_us();
    let started = with_ui(|ui| {
        if ui.autoscroll_end_us.is_some() {
            return false;
        }
        ui.autoscroll_end_us = Some(now + AUTOSCROLL_MS * 1000);
        set_text(&mut ui.read_status, "Auto-scroll running for 5 s...");
        true
    });
    if started {
        RUN.set(FrameStats::default());
        with_ui(|ui| ui.base.flush_report());
        SCROLL_CALLS.set((0, 0, 0));
        REFR.set((0, 0, 0, 0));
        log::info!(target: "perf", "autoscroll start, {AUTOSCROLL_STEP_PX} px per 10 ms tick");
        unsafe { sys::lv_timer_create(Some(autoscroll_tick), 10, ptr::null_mut()) };
    }
}

unsafe extern "C" fn autoscroll_tick(t: *mut sys::lv_timer_t) {
    let now = now_us();
    let end = with_ui(|ui| ui.autoscroll_end_us).unwrap_or(0);
    if now < end {
        scroll_read(AUTOSCROLL_STEP_PX);
        let d = now_us() - now;
        SCROLL_CALLS.with(|c| {
            let (n, t, m) = c.get();
            c.set((n + 1, t + d, m.max(d)));
        });
        return;
    }
    unsafe { sys::lv_timer_delete(t) };
    let run = RUN.get();
    let secs = AUTOSCROLL_MS as f32 / 1000.0;
    let fps = run.frames as f32 / secs;
    let avg_ms = if run.frames > 0 {
        run.total_us as f32 / run.frames as f32 / 1000.0
    } else {
        0.0
    };
    let mem = with_ui(|ui| ui.base.mem_report());
    log::info!(
        target: "perf",
        "autoscroll done: frames={} in {secs:.1} s, fps={fps:.1}, render_avg_ms={avg_ms:.1}, render_max_ms={:.1}",
        run.frames,
        run.max_us as f32 / 1000.0
    );
    log::info!(target: "mem", "after autoscroll: {mem}");
    log::info!(target: "perf", "autoscroll flush: {}", with_ui(|ui| ui.base.flush_report()));
    let (sn, st, sm) = SCROLL_CALLS.get();
    let (_, rn, rt, rm) = REFR.get();
    log::info!(
        target: "perf",
        "autoscroll detail: scroll_by calls={sn} avg_ms={:.1} max_ms={:.1}; refresh cycles={rn} avg_ms={:.1} max_ms={:.1}",
        if sn > 0 { st as f32 / sn as f32 / 1000.0 } else { 0.0 },
        sm as f32 / 1000.0,
        if rn > 0 { rt as f32 / rn as f32 / 1000.0 } else { 0.0 },
        rm as f32 / 1000.0
    );
    with_ui(|ui| {
        ui.autoscroll_end_us = None;
        set_text(
            &mut ui.read_status,
            &format!("Last run: {fps:.1} fps, {avg_ms:.1} ms per frame"),
        );
    });
}

unsafe extern "C" fn display_event(e: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(e) };
    if code == sys::lv_event_code_t_LV_EVENT_REFR_START {
        let now = now_us();
        REFR.with(|c| {
            let v = c.get();
            c.set((now, v.1, v.2, v.3));
        });
    } else if code == sys::lv_event_code_t_LV_EVENT_REFR_READY {
        let now = now_us();
        if let Some((page, t0, build_us)) = FIRST_SHOW.take() {
            let mem = with_ui(|ui| ui.base.mem_report());
            log::info!(
                target: "perf",
                "page {} first show: drawn {} ms after the request (build {} ms)",
                PAGE_NAMES[page],
                (now - t0) / 1000,
                build_us / 1000
            );
            log::info!(target: "mem", "after the first show of {}: {mem}", PAGE_NAMES[page]);
        }
        REFR.with(|c| {
            let (start, n, t, m) = c.get();
            if start > 0 {
                let d = now - start;
                c.set((0, n + 1, t + d, m.max(d)));
            }
        });
    }
    if code == sys::lv_event_code_t_LV_EVENT_RENDER_START {
        let now = now_us();
        for s in [&SECOND, &RUN] {
            s.with(|c| {
                c.set(FrameStats {
                    render_start_us: now,
                    ..c.get()
                })
            });
        }
    } else if code == sys::lv_event_code_t_LV_EVENT_RENDER_READY {
        let now = now_us();
        for s in [&SECOND, &RUN] {
            s.with(|c| {
                let mut v = c.get();
                if v.render_start_us > 0 {
                    let d = now - v.render_start_us;
                    v.frames += 1;
                    v.total_us += d;
                    v.max_us = v.max_us.max(d);
                    v.render_start_us = 0;
                    c.set(v);
                }
            });
        }
    }
}

unsafe extern "C" fn stats_tick(_t: *mut sys::lv_timer_t) {
    thread_local! { static TICKS: Cell<u32> = const { Cell::new(0) }; }
    let s = SECOND.replace(FrameStats::default());
    if s.frames > 0 {
        log::info!(
            target: "perf",
            "1 s: frames={}, render_avg_ms={:.1}, render_max_ms={:.1}",
            s.frames,
            s.total_us as f32 / s.frames as f32 / 1000.0,
            s.max_us as f32 / 1000.0
        );
    }
    let n = TICKS.get() + 1;
    TICKS.set(n);
    if n % 10 == 0 {
        let mem = with_ui(|ui| ui.base.mem_report());
        log::info!(target: "mem", "{mem}");
    }
}

/// The RT-6 proof P-1 lines, plus the RT-11 TR-5 lines (right to left, mixed,
/// combining scripts, and a name with U+202E).
///
/// Each line: its name, its text, and the script of the font set it needs. A
/// line shows only when the board's font file carries that script. The line
/// with no script shows always: no font set has Thai, so it shows what text in
/// an absent script looks like.
pub const SCRIPT_LINES: [(&str, &str, Option<&str>); 11] = [
    ("English", "The bridge is open again.", Some("latin")),
    (
        "Accented Latin",
        "Ça va? Señor Müller, Ångström, Dvořák",
        Some("latin"),
    ),
    ("Cyrillic", "Мост снова открыт.", Some("latin")),
    ("Chinese", "桥又开通了。", Some("cjk")),
    ("Emoji", "🌉 ✅ 📡 🔋", Some("emoji")),
    ("Hebrew", "הגשר פתוח שוב!", Some("hebrew")),
    ("Arabic", "مرحبا بكم 3", Some("arabic")),
    ("Mixed", "Robin: שלום 3 hops", Some("hebrew")),
    ("Devanagari", "नमस्ते", Some("devanagari")),
    ("Thai (no font)", "สวัสดี", None),
    ("U+202E name", "Eve\u{202E}lived", Some("latin")),
];

/// One TrueType font of `px` pixels per script of the font set, chained by
/// LVGL's glyph fallback in the set's order. Returns the first.
fn ttf_chain(fonts: &FontBlob, px: i32) -> Option<&'static sys::lv_font_t> {
    let mut chain: Vec<*mut sys::lv_font_t> = Vec::new();
    for (name, data) in fonts.iter() {
        let f = unsafe {
            sys::lv_tiny_ttf_create_data_ex(
                data.as_ptr().cast::<c_void>(),
                data.len(),
                px,
                sys::lv_font_kerning_t_LV_FONT_KERNING_NORMAL,
                128,
            )
        };
        if f.is_null() {
            log::error!(target: "ui", "tiny_ttf could not load font {name}");
            continue;
        }
        log::info!(target: "ui", "font {name}: {} bytes, {px} px", data.len());
        chain.push(f);
    }
    for pair in chain.windows(2) {
        unsafe { (*pair[0]).fallback = pair[1] };
    }
    chain.first().map(|&f| unsafe { &*f })
}

fn build_scripts(page: &mut Wdg, fonts: Option<&FontBlob>) {
    let Some(fonts) = fonts else {
        let mut l = label(
            page,
            "No font file found (see the README: scripts/flash-fonts.sh).",
            f24(),
        );
        l.set_pos(30, 30);
        log::warn!(target: "ui", "scripts page: no font data");
        return;
    };

    let Some(main_font) = ttf_chain(fonts, 28) else {
        return;
    };

    let mut note = label(
        page,
        &format!(
            "Noto fonts through Tiny TTF, 28 px, bidi and Arabic forms on; font set \"{}\"",
            fonts.set()
        ),
        f20(),
    );
    note.set_pos(30, 8);
    let lines = SCRIPT_LINES
        .iter()
        .filter(|(_, _, script)| script.is_none_or(|s| fonts.has(s)));
    for (i, (name, text, _)) in lines.enumerate() {
        let y = 44 + i as i32 * 42;
        let mut n = label(page, name, f20());
        n.set_pos(30, y + 6);
        n.set_style_text_color(lv_color_hex(0x9aa4b2), 0);
        let mut l = label(page, text, main_font);
        l.set_pos(250, y);
    }
}
