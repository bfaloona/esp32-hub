# RT-6: GUI toolkit for the display board
Status: research done 2026-12-12. Decided 2026-12-15 from runs on the board: LVGL 9.5 through `lv_bevy_ecs` (see "POC-2 proof results").

## Question

Which GUI toolkit runs the display board (Elecrow CrowPanel Advanced 7", ESP32-P4, 1024x600 MIPI-DSI, GT911 touch) for three jobs: read stored mesh messages, read large offline content, and run simple apps?

## Short answer

The two best fits are LVGL through Rust bindings and Slint. LVGL has the most evidence on this exact board and runtime TrueType text. Slint is the most mature Rust-native toolkit, but its free license for embedded use is GPLv3 only, and in `no_std` it shows only the characters that the build embeds. Both depend on the RT-3 answer: the LVGL-on-P4 Rust evidence uses `std` with ESP-IDF, and Slint draws arbitrary Unicode text only with `std`. The decision is the owner's.

All sources are in the Sources table at the end (IDs S1 to S39). Pages and repositories were read on 2026-12-12 unless a row gives another date. Dates are Pacific.

## Board facts that set the limits

| Fact | Value | Source |
|---|---|---|
| PSRAM | 32 MB (vendor README figure, not measured) | S1 |
| Flash | 16 MB | S1, S3 |
| Touch | GT911, I2C address 0x5D or 0x14 | S1 |
| Panel driver chip | EK79007 (`espressif/esp_lcd_ek79007` 1.0.2 in the vendor display lesson) | S3 |
| DSI link | 2 data lanes at 900 Mbps, DPI clock 51 MHz | S4 |
| Vendor stack, hardware V2.0 | ESP-IDF 5.5.4, LVGL 9.1.0, `esp_lvgl_port` 2.6.0, chip revision 3.0 or later | S2, S3 |
| PSRAM setting in the vendor lesson | Hex mode, 250 MHz | S3 |
| One 16-bit frame | 1024 x 600 x 2 = 1,228,800 bytes (about 1.2 MB) | Calculation |

### Memory: what partial rendering saves on this board

The panel runs in MIPI-DSI video mode. The ESP-IDF DSI driver allocates screen-sized frame buffers itself (`num_fbs`, default one) and sends them to the panel (S28). esp-hal's `no_std` DSI driver also supports "multiple frame buffers" (S26). So every toolkit needs at least one full 1.2 MB frame in PSRAM. Partial-buffer or line-by-line rendering only shrinks the toolkit's own draw buffers.

The vendor lesson uses one driver frame (`num_fbs = 1`) plus two full-screen LVGL draw buffers in PSRAM (`double_buffer = true`, `buff_spiram = true`) (S4). By my calculation that is 3 x 1.2 MB = about 3.7 MB of 32 MB. The source file has code paths for both values of `full_refresh`, `direct_mode` and `avoid_tearing`; I did not check which path is active (S4).

Conclusion: PSRAM size does not limit the toolkit choice. PSRAM bandwidth can limit frame rate, and the PPA is also limited by PSRAM bandwidth (S29).

### The P4 2D accelerators

| Accelerator | What it does | Source |
|---|---|---|
| PPA (Pixel Processing Accelerator) | Scale, rotate and mirror; alpha blend two blocks; fill a block. RGB565 is supported for all three. | S29 |
| DMA2D | ESP-IDF DSI driver has a built-in DMA2D copy hook (`esp_lcd_dpi_panel_enable_dma2d()`) for draw-buffer to frame copies | S28 |
| esp-hal (`no_std`) | PPA scale, rotate and mirror driver exists; a pull request to complete it is open (2026-12-03) | S27 |

## Main candidates

| | Slint | LVGL via Rust bindings | embedded-graphics plus widget crate | egui | Iced |
|---|---|---|---|---|---|
| `no_std` | Yes, with an allocator and `unsafe-single-threaded` (S9) | Yes for `lv_bevy_ecs` and oxivgl (S22, S23). The only P4 Rust demo uses `std` on ESP-IDF (S24). | Yes (S30, S31, S32) | No. Request open since 2025 (S33). | No. Maintainers called it out of scope in 2021 (S34). |
| Needs ESP-IDF (`std`) | Only for runtime fonts (see text row) | No, but the P4 evidence is `std` | No | Yes | Yes |
| Memory (beyond the 1.2 MB DSI frame) | Full frame buffer or a single line buffer (S9) | Full or partial draw buffers, set in `esp_lvgl_port` (S4) | Draws straight to a frame; some crates add a small scratch buffer (S31, S32) | Not checked | Not checked |
| Touch | Yes; 1.16 added multi-touch gestures (S7b) | Yes; vendor lessons use GT911 with LVGL (S2) | Pointer or touch input in kolibri, buoyant and embedded-gui (S30, S31, S32) | Not checked on MCU | Not checked on MCU |
| Text for long reading | Wrap, scroll and `ListView` exist. In `no_std`, glyphs are pre-rendered at build time at the sizes the UI uses (S10), for ASCII, a few symbols and the characters in `.slint` string literals only (S11). Runtime TrueType needs the `systemfonts` feature, which pulls in `std` (S12). | UTF-8 (S20), runtime TrueType through Tiny TTF from memory or a file (S19), bidirectional text (S20), label word wrap (S20), built-in scrolling | Bitmap fonts. `embedded-text` adds a wrapped, justified text box (S35). Large Unicode bitmap fonts exist (`u8g2-fonts`, not checked). | Good desktop text; not relevant on MCU | Good desktop text; not relevant on MCU |
| PPA or DMA2D use | None found | LVGL PPA draw unit since 9.4, "experimental"; gains on fill and rectangle copy, "no significant gain" on image blend (S17, S18). Port option for PPA rotation (S17). | embedded-gui lists hardware 2D blitter hooks, with an ESP32 backend named (S32, not checked on P4) | No | No |
| License | GPLv3, or commercial for embedded. The free royalty-free license excludes embedded systems (S6, S7). | LVGL: MIT (S16). Bindings: MIT or MIT/Apache (S22, S23). oxivgl `build.rs` carries a `GPL-3.0-only` header (S22). | MIT or Apache-2.0 | MIT or Apache-2.0 | MIT |
| Latest release | 1.19.1, 2026-11-24 (S8) | LVGL 9.6.0, 2026-09-16 (S16). `lv_bevy_ecs` 0.12.0, 2026-10-17; oxivgl 0.9.2, 2026-09-12 (S25) | embedded-graphics 0.8.2, 2026-02-15; buoyant 0.7.1, 2026-10-10; embedded-gui 0.2.7, 2026-09-23; kolibri 0.1.0, 2025-02-25 (S25) | 0.38.0, 2026-12-01 (S25) | 0.14.0, 2025-12-07 (S25) |
| Maturity | 1.x, stable API | LVGL mature. Rust bindings pre-1.0, "under heavy development" (S23), "not guaranteed to be API-stable" (S22) | Pre-1.0. buoyant: "better suited for hobby projects" (S30). kolibri: "still in alpha" (S31). | Mature on desktop | Mature on desktop |
| Mac simulator | Desktop backend and live preview of `.slint` files (S15) | SDL2 window on the Mac for both binding crates (S22, S23) | `embedded-graphics-simulator`, SDL2 through Homebrew (S36) | Native | Native |
| ESP32-P4 evidence | Slint home-automation demo on the ESP32-P4 Function EV board, C++ on ESP-IDF 5.4 (S13). A third-party P4 Slint example (S39). Slint's embedded guide lists no P4 board (S14). No P4 Rust example found. | Vendor LVGL C demos on this board (S2). `lvgl-bevy-demo-dsi`: Rust, `std`, ESP-IDF, P4 DSI with the EK79007 driver component (S24). | None found | None found | None found |

### Rust LVGL binding crates

| Crate | LVGL | Targets stated | Activity | Note | Source |
|---|---|---|---|---|---|
| `lvgl/lv_binding_rust` (crate `lvgl`) | LVGL 8.3.7 (vendored submodule; LVGL 9.2 port is draft PR 206, checked 2026-12-13) | `no_std` | Last push 2025-01-22; crate 0.6.2 from 2023-04-02 | "still in development"; 43 open issues | S21, S25 |
| `lv_bevy_ecs` on `lightvgl-sys` | 9.5 | ESP32 and ESP32-P4 demos with `std` | 0.12.0, 2026-10-17 | Bevy ECS style API; needs `alloc` | S23, S24, S25 |
| `oxivgl` | 9.5 | ESP32 and ESP32-S3 with esp-hal; host SDL2. P4 not listed. | 0.9.2, 2026-09-12; last push 2026-12-06 | Needs nightly Rust. License text mismatch (MIT/Apache files, GPL header in `build.rs`). README says the code is AI-assisted. | S22, S25 |

## Elecrow examples for this board

| Item | Detail | Source |
|---|---|---|
| Repository | `Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen`, last push 2026-12-11 | S1 |
| Hardware versions with examples | V1.0, V1.1, V1.2, V2.0 | S2 |
| Example kinds (V2.0) | `idf-code`, `Arduino_Code`, `Micropython_Code`, `ESPHome`, `Squareline_Studio` | S2 |
| ESP-IDF lessons (V2.0) | 18 lessons, including touch (05), screen on (07), SD card read (08), LVGL light control (09), SX1262 send and receive (14), Wi-Fi (17) | S2 |
| LVGL setup | LVGL 9.1.0, 16-bit color, Montserrat 24, 30, 42 and 48 bitmap fonts, PPA port option off | S3 |

Version note: the vendor V2.0 code uses ESP-IDF 5.5.4 and chip revision 3.0 or later (S2, S3). The Rust P4 LVGL demo pins ESP-IDF v5.3.3 and calls it "the highest that works" (S24). If this board has a revision 3 chip, that mismatch is a POC-2 risk. RT-3 covers the Rust toolchain question.

## Also seen (not checked in depth)

| Project | What it is | `no_std` | Latest release | Source |
|---|---|---|---|---|
| mirui | ECS-based UI with a software rasterizer, MCU and desktop | Yes | 0.61.2, 2026-12-11 | S37, S25 |
| matrix-gui | Immediate-mode UI on embedded-graphics, touch | Not checked | 0.3.1, 2026-07-22 | S25 |
| rust_widgets | Large widget set with an embedded profile | Not checked | 4.5.0, 2026-12-06 | S25 |
| mousefood | Ratatui backend for embedded-graphics; ESP32, ESP32-S3, ESP32-C6 listed; simulator | Yes | 0.5.3, 2026-10-27 | S38, S25 |
| egui_software_backend | CPU renderer for egui | Not checked | 0.0.3, 2026-03-28 | S25 |
| guillotine, iris-ui | Small `no_std` UI crates (search result only) | Not checked | Not checked | Not verified |
| `bugadani/embedded-gui` | Older project with the same name as the crate; the crate `embedded-gui` now points to `leftger/embedded-gui` | Not checked | Last push 2023-03-19 | S32 |

## Assessment



| Criterion | Slint | LVGL via Rust | embedded-graphics stack |
|---|---|---|---|
| License fits an MIT repo | Partly. Slint's license file says "your own files can stay MIT or Apache-2.0" under GPLv3 (S6), but the firmware that links Slint is GPLv3. | Yes | Yes |
| Arbitrary message text (accents, other scripts) | Only with `std` (`systemfonts`) | Yes (Tiny TTF) | Only the glyphs in the bitmap fonts you include |
| P4 at 1024x600 shown | Yes, in C++ | Yes, in C (vendor) and in Rust with `std` | No |
| Mac simulator | Yes | Yes | Yes |
| Rust-native API | Yes | No (C library under bindings) | Yes |
| Widget set for apps | Full | Full | Small |

### Best fits

| Rank | Toolkit | Why | Main risk |
|---|---|---|---|
| 1 | LVGL through `lv_bevy_ecs` or `oxivgl` | Runs on this board today (vendor C). A Rust P4 DSI demo exists. Runtime TrueType, UTF-8, word wrap, scrolling, PPA draw unit. MIT, except a GPL header in oxivgl's `build.rs`. SDL simulator on the Mac. | Young bindings with breaking changes in each 0.x release. A C build inside the Rust build. The P4 Rust evidence is `std` on an older ESP-IDF. |
| 2 | Slint | Mature Rust API, declarative UI files, live preview on the Mac, a P4 demo at this class of screen. | GPLv3 for the firmware unless the owner buys a commercial license. In `no_std`, mesh messages with characters outside the embedded set do not render. No PPA use found. No P4 Rust example. |

If RT-3 finds that only `no_std` (esp-hal) works on the P4, LVGL with `oxivgl` (esp-hal, `no_std`) is the first path to try, and embedded-graphics with `embedded-text` and one widget crate is the fallback. That fallback gives up runtime TrueType text. Two risks for the `oxivgl` path: it does not list the P4, and it needs nightly Rust (the table above), while esp-hal on the P4 needs only stable Rust (RT-3).

## What to prove first in POC-2

| ID | Proof | Pass when |
|---|---|---|
| P-1 | Show UTF-8 text read from the SD card: English, accented Latin, Cyrillic, one CJK line, one emoji | Each line renders, or shows a known fallback glyph, at a reading size (for example 20 to 28 px) |
| P-2 | Word wrap and touch scroll through a long text file (for example 200 KB) | Scroll follows a GT911 drag with no visible tear |
| P-3 | Frame time for a full-screen scroll with buffers in PSRAM | Frame time measured, with and without the PPA option (LVGL) |
| P-4 | The same UI code runs in the Mac simulator | One screenshot from the Mac and one photo from the board of the same screen |
| P-5 | Memory use with the DSI frame and the toolkit buffers | PSRAM and internal RAM use logged at idle and during scroll |

The Slint license question (GPLv3 firmware or a commercial license) is a decision for the owner before any Slint proof.

## POC-2 proof results (2026-12-15)

The owner decided PD-2 (display board stack and GUI toolkit) on 2026-12-15 from these runs: LVGL 9.5 through `lv_bevy_ecs`, in Rust with `std` on ESP-IDF v5.5.2. Slint and `oxivgl` were not tried on the board. Build A's code is in `display/`.

Two builds ran the same test screen (buttons, a switch, a backlight slider, a touch pad, a long-text page and a scripts page) on the board in hand (V1.2, chip revision v1.3):

| Build | Stack |
|---|---|
| A | Rust `std` on ESP-IDF v5.5.2. LVGL 9.5 through `lv_bevy_ecs` 0.12.0 (`lightvgl-sys` 9.5.5). Board init in Rust. Espressif's EK79007 panel and GT911 touch components in C. Draw buffer: 100 lines in internal RAM (200 KB), partial rendering. |
| B | Rust `std` on ESP-IDF v5.5.2, calling Elecrow's C board files, `esp_lvgl_port` 2.6.0 and LVGL 8.4.0. Elecrow's buffer setup: two full-screen buffers in PSRAM. |

| ID | Result |
|---|---|
| P-1 | Ran on build A, with the text built into the firmware, not read from the SD card. Noto fonts through Tiny TTF at 28 px, from a 2.8 MB font file in the `ota_1` partition. Correct on the board: English, accented Latin, Cyrillic, Chinese, emoji (one color), Hebrew, Arabic with joined letters, and a line that mixes Latin, Hebrew and digits. Devanagari shows the virama instead of a conjunct. Thai has no font and shows boxes. The U+202E override character has no effect. |
| P-2 | Ran on both builds, with 196 KB of wrapped text in 100 paragraphs. Build A: the text follows a drag, and the owner saw no tear. A first version paused about 1 s at the start of each drag. Likely cause: the theme's pressed and scrolled styles on the text box made LVGL refresh the style of every paragraph. A text box without theme styles fixed it. Build B: under 2 frames a second (P-3). |
| P-3 | Ran without the PPA option only. Table below. |
| P-4 | Pass. The Mac simulator runs build A's UI file unchanged (LVGL 9.5, the same LVGL config and fonts, an SDL window). The simulator screenshots and the board photos of the three pages match. |
| P-5 | Ran on build A. Internal RAM free: 546 KB after board init, 498 KB after the UI is built, 279 KB after the scroll test. PSRAM free: about 31 MB. |

P-3: a 5-second automatic scroll of the 196 KB text, 6 px every 10 ms.

| Build | Draw buffer | Frames a second | Render time, average | Render time, longest |
|---|---|---|---|---|
| A | 100 lines, internal RAM | 21.2 | 45.3 ms | 49.3 ms |
| A | 60 lines, PSRAM | 10.8 | 89.4 ms | Not logged |
| B | Two full screens, PSRAM | 1.4 to 1.8 | 556 to 715 ms | 4.3 to 4.5 s |

Update 2026-12-16, from RT-20 (display firmware render and touch baseline), on today's base firmware:

- P-3 (frame time): 44.8 ms a frame with the bitmap font (107 to 108 frames in 5 s). The same text in a TrueType font (Noto Sans through Tiny TTF, 24 px) takes 68.5 ms a frame, and 48.5 ms without kerning. The letters take about 37 of the 45 ms, the copy to the panel 2 ms.
- P-5 (memory), internal RAM free: 531 KB after board init, 284 KB after the UI is built, 270 KB after the scroll test, and 180 KB with every page shown, the TrueType page included (161 KB with the font set that has every script). PSRAM free: about 31 MB.

On build A, software text drawing takes most of each frame. The DMA2D copy to the panel took 228 ms of the 5 s. On build B the cause of the slow frames was not found. Layout after each scroll step took 0 ms, so the time goes to drawing. The two builds use different buffer setups, so the table compares the two stacks as built, not LVGL 8 against LVGL 9.

Costs of build A:

- `lv_bevy_ecs` is a 0.x crate, and each release can break the API.
- The draw buffer takes 200 KB of internal RAM. A 60-line buffer in PSRAM gave half the frame rate.
- The font file fills the `ota_1` partition, so that partition is not free for an update image.
- ESP-IDF stopped at boot with an I2C driver conflict message, although the image holds no legacy I2C driver. `CONFIG_I2C_SKIP_LEGACY_CONFLICT_CHECK=y` turns the check off.
- Long text needs a text box without theme styles (P-2).
- The LVGL C build inside the Rust build needs a compiler sysroot path and `-fno-pic`.

## Sources

Read 2026-12-12 unless a row gives another date.

| ID | Source | URL |
|---|---|---|
| S1 | Elecrow board repository README | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen |
| S2 | Elecrow example folder and V2.0 README | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/V2.0 |
| S3 | Elecrow Lesson07 `sdkconfig.defaults`, `sdkconfig`, `dependencies.lock` | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/V2.0/idf-code/Lesson07-Turn_on_the_screen |
| S4 | Elecrow Lesson07 `bsp_illuminate.c` | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/V2.0/idf-code/Lesson07-Turn_on_the_screen/peripheral/bsp_illuminate |
| S6 | Slint `LICENSE.md` | https://github.com/slint-ui/slint/blob/master/LICENSE.md |
| S7 | Slint pricing page | https://slint.dev/pricing |
| S7b | Slint 1.16 release post (search result summary, not verified) | https://slint.dev/blog/slint-1.16-released |
| S8 | Slint releases | https://github.com/slint-ui/slint/releases |
| S9 | Slint MCU guide (1.19.1) | https://docs.rs/slint/latest/slint/docs/mcu |
| S10 | Slint fonts guide (`SLINT_FONT_SIZES`, SDF fonts) | https://github.com/slint-ui/slint/blob/master/docs/astro/src/content/docs/guide/development/fonts.mdx |
| S11 | Slint `embed_glyphs.rs` (default character set) | https://github.com/slint-ui/slint/blob/master/internal/compiler/passes/embed_glyphs.rs |
| S12 | Slint software renderer `Cargo.toml` (`systemfonts` needs `std`) | https://github.com/slint-ui/slint/blob/master/internal/renderers/software/Cargo.toml |
| S13 | Slint home-automation demo on ESP32-P4 (1.16.0) | https://cdn.jsdelivr.net/gh/slint-ui/slint@1.16.0/demos/home-automation/esp-idf/README.md |
| S14 | Slint embedded platforms guide (boards listed: ESP32-S3-Box-3, STM32, Pico; no P4) | https://docs.slint.dev/latest/docs/slint/guide/platforms/embedded/ |
| S15 | Slint live preview guide (search result summary, not verified) | https://docs.slint.dev/latest/docs/slint/guide/tooling/live-preview/ |
| S16 | LVGL repository and releases | https://github.com/lvgl/lvgl/releases |
| S17 | LVGL PPA support page | https://lvgl.io/docs/open/integration/chip_vendors/espressif/hardware_accelerator_ppa.mdx |
| S18 | LVGL PPA draw unit history (first commit 2025-06-11; 9.3.0 released 2025-06-03, 9.4.0 on 2025-10-16) | https://github.com/lvgl/lvgl/commits/master/src/draw/espressif/ppa |
| S19 | LVGL Tiny TTF page | https://lvgl.io/docs/open/libs/font_support/tiny_ttf.mdx |
| S20 | LVGL bidirectional text and label wrap pages (search result summary, not verified) | https://docs.lvgl.io/9.5/main-modules/fonts/rtl.html and https://docs.lvgl.io/9.1/widgets/label.html |
| S21 | `lvgl/lv_binding_rust` | https://github.com/lvgl/lv_binding_rust |
| S22 | `emobotics-dev/oxivgl` and its `build.rs` | https://github.com/emobotics-dev/oxivgl |
| S23 | `SakiiCode/lv_bevy_ecs` | https://github.com/SakiiCode/lv_bevy_ecs |
| S24 | `SakiiCode/lvgl-bevy-demo-dsi` (`Cargo.toml`, `.cargo/config.toml`), last push 2026-10-18 | https://github.com/SakiiCode/lvgl-bevy-demo-dsi |
| S25 | crates.io pages for each crate named (version, date, license) | https://crates.io/crates/slint (same pattern for each crate name) |
| S26 | esp-hal issue "MIPI-DSI: feature completeness" | https://github.com/esp-rs/esp-hal/issues/6769 |
| S27 | esp-hal pull request "ppa: complete blocking SRM features" | https://github.com/esp-rs/esp-hal/pull/7032 |
| S28 | ESP-IDF MIPI DSI LCD guide (v6.1.1) | https://docs.espressif.com/projects/esp-idf/en/stable/esp32p4/api-reference/peripherals/lcd/dsi_lcd.html |
| S29 | ESP-IDF PPA guide (v6.1.1) | https://docs.espressif.com/projects/esp-idf/en/stable/esp32p4/api-reference/peripherals/ppa.html |
| S30 | `riley-williams/buoyant` | https://github.com/riley-williams/buoyant |
| S31 | `Yandrik/kolibri` | https://github.com/Yandrik/kolibri |
| S32 | `leftger/embedded-gui` and `bugadani/embedded-gui` | https://github.com/leftger/embedded-gui and https://github.com/bugadani/embedded-gui |
| S33 | egui issue "no std support" (open) | https://github.com/emilk/egui/issues/5735 |
| S34 | iced issue "Is no-std in-scope of this project?" (closed 2021) | https://github.com/iced-rs/iced/issues/20 |
| S35 | `embedded-graphics/embedded-text` README | https://github.com/embedded-graphics/embedded-text |
| S36 | `embedded-graphics-simulator` docs (search result summary, not verified) | https://docs.rs/crate/embedded-graphics-simulator/latest |
| S37 | `W-Mai/mirui` | https://github.com/W-Mai/mirui |
| S38 | `ratatui/mousefood` README | https://github.com/ratatui/mousefood |
| S39 | Third-party Slint P4 example (search result summary, not verified) | https://components.espressif.com/components/esope-gmbh/esopublic/examples/sld_demo_p4_slint |
