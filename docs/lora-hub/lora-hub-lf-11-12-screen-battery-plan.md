# LF-11 (screen) and LF-12 (battery reading) implementation plan

> **For agentic workers:** this plan runs inside the goal `local/goal-lora-hub-lf-11-12-screen-battery.md`, executed in one session (superpowers:executing-plans), test-first where no hardware is needed. Steps use checkbox (`- [ ]`) syntax for tracking. Tasks 1 to 4 are desk tasks. Task 5 is the board task and needs the owner.

**Goal:** The board's OLED shows the hub's four status lines, and the battery level on that screen and on the pages comes from a real reading.

**Architecture:** `hub-logic` gets a `battery` module: millivolts to percent, and the rule that turns a set of samples into "no battery". The firmware gets a small page-mode OLED driver (`firmware/src/screen.rs`) that draws the lines with `embedded-graphics` into a 1 KiB frame and sends it over async I2C, and a battery reader (`firmware/src/battery.rs`, Heltec V4 only) on ADC1. A Heltec V4 task (`hub_firmware::battery::run`) reads the battery every 30 s and stores the millivolts in `LAST_MV`, an atomic value that `HubBoard::battery_mv` also returns with no lock. The main loop copies the screen lines under the hub lock and draws after the lock is released.

**Tech stack:** Rust, `hub-logic` (no_std, host tests with `cargo nextest`), esp-hal `=1.2.2` (`I2c` async, `Adc` with `AdcCalCurve`), `embedded-graphics` 0.8 (already 0.8.2 in `firmware/Cargo.lock`), toolchain `esp-1.97`, `just ci`.

**Spec:** the goal prompt `local/goal-lora-hub-lf-11-12-screen-battery.md` (git-ignored, on this Mac only), and the LF-11 and LF-12 rows of `docs/lora-hub/lora-hub-feature-list.md`.

## Global constraints

- esp-hal stays `=1.2.2`. No change to `firmware/partitions.csv`.
- Screen and battery pins live in the per-board blocks of `firmware/src/bin/main.rs`. Heltec V4: OLED SDA 17, SCL 18, reset GPIO21, Vext GPIO36 (LOW = on); battery GPIO1 on ADC1, divider switch GPIO37 (HIGH = on), divider 4.9. M2: OLED SDA 16, SCL 15, power GPIO46 (HIGH = on); battery GPIO17 on ADC2.
- OLED address 0x3C on both boards, 128 x 64.
- No hub lock is held while drawing or reading the battery. A battery read holds the executor for no more than the 10 ms settle time plus 8 conversions.
- Out of scope: buttons, a screen timeout, charging state, sleep modes, and changes to the text of `screen_lines()`.
- Safety: no flash without the owner's "go" in chat; the owner confirms the antenna is on before each flash, because this build can transmit.
- Do not push. Tracked files call the radios "the Heltec V4" and "the owner's other radio".

## Decisions made in this plan

| ID | Decision | Reason |
|---|---|---|
| DEC-1 (screen driver) | One small driver of our own in `firmware/src/screen.rs` drives both boards, in page addressing mode, with a per-board controller value: SSD1306 (Heltec V4, column offset 0) or SH1106 (M2, column offset 2). Text is drawn with `embedded-graphics` `FONT_6X10` into a 1,024-byte frame. No `ssd1306` or `oled_async` crate. | Page mode and the page and column commands are the same on both chips; only the init list and the SH1106's 2-column offset differ. One driver of about 120 lines replaces two crates, one of them (`oled_async`) never compiled here. `embedded-graphics` is already in the firmware's lock. |
| DEC-2 (where the battery is read) | In a Heltec V4 task (`hub_firmware::battery::run`), at start and every 30 s (changed by the /simplify pass from the main loop). The millivolts go into `hub_firmware::battery::LAST_MV` (an `AtomicU16`, 0 = no reading); the `hub_logic::battery::Reading` goes to `Hub::set_battery`. `HubBoard::battery_mv` returns `LAST_MV`, so MeshCore apps get the same value. | The ADC needs one owner. The companion owns `HubBoard` and only asks when an app asks; the hub needs the value on its own clock. An atomic shares it with no lock. |
| DEC-3 (millivolts to percent) | Linear steps between 11 points, 100% to 0% in 10% steps: 4190, 4050, 3990, 3890, 3800, 3720, 3630, 3530, 3420, 3300, 3100 mV. At or above 4190 mV: 100. At or below 3100 mV: 0. | Meshtastic's default `OCV_ARRAY` (`src/power.h`, checked 2026-12-17), a common open-circuit curve for one LiPo cell. These are measured chemistry values, not code. |
| DEC-4 (no battery) | `hub_logic::battery::level(samples_mv: &[u16]) -> Option<u8>` gives `None` when there are no samples, when the mean is below 2500 mV or above 4400 mV, or when the samples spread (max minus min) by more than 200 mV. Otherwise `Some(percent(mean))`. | A floating pin moved between about 1.0 V and 2.8 V on the M2 (BRD-7, the battery pin test in `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`): out of range or a wide spread. A real cell reads steady and inside 2.5 to 4.4 V. |
| DEC-5 (the M2 battery) | The M2 build does not read GPIO17 and always reports `None` (`Batt --`). | The owner's M2 has no battery, the pin is on ADC2, which Wi-Fi also uses (PROB-7, not checked), and the multiplier is not checked (PROB-3). Reading it would add risk with no proof possible. |
| DEC-6 (how often) | Every 30 s. The hub logs one power event `battery N mV (min A, max B), P%` (or `no battery: ...`) when the level changes by 2 points or more, or to or from no battery (the 2-point rule came from /code-review: ADC noise is about 1%). | The spread rule (DEC-4) is not proved on this ADC; min and max on the first flash settle it without another flash. A cell changes slowly; 30 s keeps the screen current with about 1 ms of ADC work a minute. |
| DEC-7 (screen faults) | At start the driver sends its init list; a failed write logs `[screen] OLED not found (...)` once, and the hub runs with no screen. Later write errors are counted and logged once (`[screen] OLED stopped answering`); each later change tries again. I2C at 400 kHz; each write runs under `embassy_time::with_timeout` of 20 ms (esp-hal 1.2.2 splits a long write into FIFO-sized chunks itself, `i2c/master/low_level/mod.rs`). The lines count as drawn only after the whole frame went through, so a broken frame is redrawn on the next pass. | A missing or broken screen must not stop the hub (goal step 11). |

## Review focus

1. Battery unplugged while running: the next read's samples fall out of range or spread, and the screen goes back to `Batt --`. Covered by `level_is_none_*` tests. Not known: what the Heltec V4's charger puts on the divider with no cell. If it holds a steady 4.2 V, the rule reads 100%; the board proof runs with a cell, so this stays open.
2. A cell above 4190 mV while charging: 100%, not over 100. Covered by `percent_above_full_is_100`.
3. The screen list goes empty (screen part switched off on `/board`): the driver sends display off and draws nothing. Covered on the board by switching the part off, if the owner has time; the driver code checks `lines.is_empty()` first.
4. The same lines twice: no I2C traffic. The driver keeps the last lines drawn and returns early.
5. A line longer than 21 characters: `screen_lines()` already caps them (existing test `screen_lines_fit_the_screen_width`); the frame clips anything past 128 px.

## Status

- [x] Task 1: Battery rules in hub-logic
- [x] Task 2: The OLED driver
- [x] Task 3: The battery reader and the main loop
- [x] Task 4: CI, reviews and docs
- [ ] Task 5: Heltec V4 board proof (needs the owner): flashed and logged on 2026-12-17; the screen read, photo, message from the other radio and meter reading wait for the owner

---

### Task 1: Battery rules in hub-logic

**Files:** Create `crates/hub-logic/src/battery.rs`; modify `crates/hub-logic/src/lib.rs` (add `pub mod battery;`).

**Interfaces:** Produces `pub fn percent(mv: u16) -> u8` and `pub fn level(samples_mv: &[u16]) -> Option<u8>`.

- [x] **Step 1:** Write failing tests: `percent_at_full_is_100` (4190 to 100), `percent_above_full_is_100` (4300 to 100), `percent_at_empty_is_0` (3100 to 0), `percent_at_zero_is_0` (0 to 0), `percent_between_points_is_linear` (3995 to 80 or 81; assert 80 <= p <= 81, and 3800 to 60), `level_of_steady_samples_is_their_percent` ([3800; 8] to Some(60)), `level_is_none_with_no_samples`, `level_is_none_below_range` ([1000; 8]), `level_is_none_above_range` ([4500; 8]), `level_is_none_when_samples_spread` ([3000, 3800, 3600, ...] spread 800).
- [x] **Step 2:** Run `just test -p hub-logic battery`; expect failures (module missing).
- [x] **Step 3:** Implement with the DEC-3 table and DEC-4 bounds as named constants.
- [x] **Step 4:** Run the tests; expect pass.
- [x] **Step 5:** Commit `feat(lora-hub): add battery level rules`.

### Task 2: The OLED driver

**Files:** Create `firmware/src/screen.rs`; modify `firmware/src/lib.rs`, `firmware/Cargo.toml` (`embedded-graphics = "0.8"`).

**Interfaces:** Produces `pub enum Controller { Ssd1306, Sh1106 }`, `pub struct Screen`, `pub async fn Screen::start(i2c: I2c<'static, Async>, controller: Controller) -> Option<Screen>`, `pub async fn Screen::show(&mut self, lines: &[String])`.

- [x] **Step 1:** Write the frame type: 1,024 bytes, `DrawTarget<Color = BinaryColor>` and `OriginDimensions` 128 x 64; pixel (x, y) sets bit `y % 8` of byte `(y / 8) * 128 + x`.
- [x] **Step 2:** Init lists. SSD1306: `AE D5 80 A8 3F D3 00 40 8D 14 20 02 A1 C8 DA 12 81 CF D9 F1 DB 40 A4 A6 AF`. SH1106: `AE D5 80 A8 3F D3 00 40 AD 8B A1 C8 DA 12 81 80 D9 22 DB 35 A4 A6 AF`. Commands go with control byte 0x00, data with 0x40.
- [x] **Step 3:** `show`: return if the lines equal the last lines drawn; empty list sends `AE`; otherwise clear the frame, draw each line at y = 16 × index with `Baseline::Top`, send each of the 8 pages (`B0+page`, low and high column nibbles of the offset, then 128 data bytes), then `AF`. Apply DEC-7 for errors.
- [x] **Step 4:** Run `just firmware` and expect both boards to build (the driver is not called yet; `#[allow(dead_code)]` not needed since it is `pub`).
- [x] **Step 5:** Commit `feat(lora-hub): add the OLED driver for both boards`.

### Task 3: The battery reader and the main loop

**Files:** Create `firmware/src/battery.rs`; modify `firmware/src/lib.rs`, `firmware/src/board.rs`, `firmware/src/bin/main.rs`.

**Interfaces:** Consumes Task 1 `level`, Task 2 `Screen`. Produces `pub static LAST_MV: AtomicU16`, Heltec V4 only: `pub struct Battery`, `pub fn Battery::new(adc1, gpio1, gpio37) -> Battery`, `pub async fn Battery::read(&mut self) -> [u16; 8]` (battery millivolts per sample, divider applied).

- [x] **Step 1:** `Battery::read`: GPIO37 high, wait 10 ms, 8 calibrated reads (`AdcCalCurve`, 11 dB), GPIO37 low, each × 4.9. Copy note in the style of `firmware/src/fem.rs` (meshcore-rs, MIT).
- [x] **Step 2:** `HubBoard::battery_mv` returns `LAST_MV`.
- [x] **Step 3:** `main.rs`: per-board blocks build the screen (power and reset sequences from the global constraints) and, on the Heltec V4, the battery after the TRNG block gives ADC1 back. Log the screen start line. In the loop: every 30 s read, `level`, store the mean in `LAST_MV`, log on change; under the lock set the percent, tick, copy `screen_lines()` and the events; after the lock, `screen.show(&lines)`. Remove the two stubs, update the header comment and the start line.
- [x] **Step 4:** Run `just ci` and expect `All checks passed.` with no SKIPPED firmware line.
- [x] **Step 5:** Commit `feat(lora-hub): show the hub on the OLED and read the battery`.

### Task 4: CI, reviews and docs

- [x] **Step 1:** Run `/simplify`, fix what it finds, then run `just ci`.
- [x] **Step 2:** Run `/code-review` at medium effort, fix what it finds, then run `just ci`. Record both image sizes in the handoff note.
- [x] **Step 3:** Update the feature list rows LF-11 and LF-12, `docs/lora-hub/lora-hub-path.md`, `CHANGELOG.md`; run copy-review; commit.

### Task 5: Heltec V4 board proof (needs the owner)

Goal steps 18 to 27: owner questions, backup, flash with a "go", start log (`[screen] OLED found`), the four lines on the OLED match the `[screen]` log line (photo), one Public message raises the count on both, battery millivolts within 0.1 V of the owner's meter, restore question.

Reviewed: 2026-12-17, by Claude (self-review against the goal prompt's steps 7 to 14: spec coverage, step scan, type consistency, review focus and proportion checked).
