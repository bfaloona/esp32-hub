# LF-9 (hotspot password) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Reviewed: 2026-12-17, Claude, one critical re-read against the goal file (`local/goal-lora-hub-lf-9-hotspot-password.md`, steps 7 (the OPT-1 blockers), 9 (the owner's answers) and 10 (the plan's rules)) and the advisor's review.

**Goal:** A build with the `hotspot-password` feature makes a random hotspot password at first start, keeps it in flash, shows it on the OLED and the serial log, and opens the `esp32-hub` network with WPA2 Personal.

**Architecture:** The rules (password generation, the stored record, what to do with a blank, damaged or unreadable record, the screen line) live in a new `hub_logic::hotspot` module with host tests. The firmware opens the flash store before the hotspot, reads or writes the record in the `hub` region's last 4 KiB sector (set aside for LF-9 by LF-10 (messages kept over a restart)), and passes the password to `web::start`. The password never enters `Hub`.

**Tech Stack:** Rust, esp-hal 1.2.2, esp-radio 1.0.0-beta.1 (`AccessPointConfig::with_authentication`, `AuthenticationMethodConfig::Wpa2Personal`), esp-storage 0.10 (`read_nor`, `write_nor`, `erase`).

**Spec:** the goal file above and the LF-9 (hotspot password) row of `docs/lora-hub/lora-hub-feature-list.md`.

## Owner's answers (delegated to Claude on 2026-12-17: "You choose answers")

| Question | Answer |
|---|---|
| Q1 (what turns the password on) | The build feature `hotspot-password`. A build without it is open, as before. PD-8 (hotspot password) keeps the open network as the planning default. |
| Q2 (a lost password) | The screen and the serial log show it at every start. Erasing the setting's sector at flash time makes a new one: `espflash erase-region --chip esp32s3 --port PORT 0x3FF000 0x1000` (the `hub` region's last sector; the kept messages stay). No reset button. |
| Q3 (a board with no working screen) | The serial log shows the password; the build still works. |

Option chosen: OPT-1 (random password at first start, kept in flash, shown on the screen). No blocker from goal step 7 (the checks before OPT-1): the Heltec V4's screen draws (owner's photo, 2026-12-17); the `hub` region's last sector is free (`LOG_SECTORS` 127 of the 128 sectors in 0x80000); and the store can open before the hotspot: moving `storage::open` from `mesh::start` into `main` changes no part of the companion's store.

## Global constraints

- Random bytes come from the hardware random source inside the `TrngSource` block in `firmware/src/bin/main.rs`, never from the network `seed`.
- Password: 13 characters from a 30-symbol alphabet, `abdefghjkmnpqrstuvwxyz23456789` (no c, i, l, o, 0, 1: the 6x10 font draws c like o). 13 x log2(30) = 63.8 bits. Fits one screen line: `Pass ` + 13 = 18 of 21 characters.
- With the feature on, the hotspot never opens without a password. An error changes only where the password comes from.
- No phone page and no event line holds the password. `Debug` of the password type prints `HotspotPassword(..)`.
- The serial log shows the password once per start; the hotspot start line says `open` or `with a password (WPA2)`.
- Flash writes use `write_nor`, `read_nor`, `erase` (esp-storage's plain `write` rewrites the whole sector).
- Test fixtures use invented passwords. No real password, serial log or screen photo in a commit.

## Review focus

1. A record cut off mid-write (power loss at first start): the next start finds it damaged, erases the sector, writes a new password and keeps it. Test: `a_damaged_record_is_replaced_and_kept`.
2. Stale bytes from older firmware in the sector: same path as 1. Same test, with random bytes.
3. A write that reads back different (worn flash): the password is used for this start only, the network still has it. Test: `a_write_that_reads_back_wrong_is_for_this_start_only`.
4. A screen that is off (empty lines): stays off; the password does not turn it on. Test: `an_empty_screen_stays_empty`.
5. A board without the `hub` partition (old partition table): password for this start only, one log line. Firmware path, proved by reading the code in review.

---

### Task 1: `hub_logic::hotspot`: password, record, load rules, screen line

**Files:**
- Create: `crates/hub-logic/src/hotspot.rs`
- Modify: `crates/hub-logic/src/lib.rs` (`pub mod hotspot;`, one leak test), `crates/hub-logic/src/message_log.rs` (`crc32_parts` becomes `pub(crate)`)

**Interfaces (produces):**
- `pub struct HotspotPassword([u8; 13])`; `impl Debug` prints `HotspotPassword(..)`; `pub fn reveal(&self) -> &str`.
- `pub fn generate(random: [u8; 16]) -> HotspotPassword`: reads the bytes as a little-endian `u128` and writes 13 base-30 digits.
- `pub const RECORD_BYTES: usize = 24`: `b"HPW1"`, 13 password bytes, 3 zero bytes, CRC-32 of the first 20 bytes (little-endian).
- `pub enum Origin { Kept, Made, Replaced, ThisStartOnly(&'static str) }`.
- `pub fn load<F: Flash>(flash: &mut F, fresh: HotspotPassword) -> (HotspotPassword, Origin)` at offset 0 of a one-sector region: blank (all 0xFF) writes `fresh` and reads it back (`Made`); a valid record gives it (`Kept`); anything else erases the sector, writes `fresh` and reads it back (`Replaced`); a read error, or a write or read-back that fails, gives `fresh` with `ThisStartOnly(reason)`.
- `pub fn screen_with_password(lines: Vec<String>, password: &HotspotPassword) -> Vec<String>`: line 0 becomes `Pass ` and the password; an empty list stays empty.

- [x] **Step 1: Write the failing tests** in `hotspot.rs` with a one-sector RAM flash of its own (NOR rules: a write only clears bits; a switch makes reads fail; a switch makes writes store other bytes): `generate_uses_only_the_alphabet_and_13_characters`, `generate_differs_for_different_bytes`, `debug_does_not_show_the_password`, `a_blank_sector_gets_the_fresh_password_and_keeps_it` (second `load` with another fresh password gives the first, `Kept`), `a_damaged_record_is_replaced_and_kept` (one bit flipped, and random bytes), `a_write_that_reads_back_wrong_is_for_this_start_only`, `a_read_error_is_for_this_start_only_and_writes_nothing`, `the_password_line_fits_the_screen`, `an_empty_screen_stays_empty`. In `lib.rs`: `no_page_or_event_holds_the_hotspot_password` (a busy hub; call `screen_with_password(hub.screen_lines(), &pw)`; tick; request `/`, `/messages`, `/post`, `/info`, `/status`, `/debug`, `/generate_204`, `/hotspot-detect.html`; no body and no event text contains `pw.reveal()`).
- [x] **Step 2: Run** `just test -p hub-logic hotspot`. Expected: FAIL, module not found.
- [x] **Step 3: Implement** the interfaces above.
- [x] **Step 4: Run** `just test -p hub-logic`. Expected: PASS.
- [x] **Step 5: Commit** `feat(lora-hub): add hotspot password rules in hub-logic`.

### Task 2: Firmware: store before the hotspot, WPA2, screen and log

**Files:**
- Modify: `firmware/Cargo.toml` (feature `hotspot-password = []`), `firmware/src/bin/main.rs`, `firmware/src/mesh.rs` (`start` takes the opened store, not `FLASH`), `firmware/src/kept.rs` (`Region` becomes `pub(crate)`), `firmware/src/web.rs`, `justfile` (`firmware` recipe: clippy and build with `hotspot-password`)
- Create: `firmware/src/settings.rs`: `pub fn hotspot_password(store: Option<&SharedStore<..>>, hub: Option<(u32, u32)>, fresh: HotspotPassword) -> HotspotPassword`; uses the region's last sector; logs one line per `Origin` (`ThisStartOnly` and no `hub` partition log the reason with `warn!`).

Changed by /simplify (`7a5b07d`): `hotspot_password` lives in `firmware/src/kept.rs` beside the message log's region, and the store opens in `storage::open_shared`; `settings.rs` is gone.

**Interfaces (consumes):** Task 1's `generate`, `load`, `screen_with_password`, `reveal`.

- [x] **Step 1: Read 16 more random bytes** inside the `TrngSource` block. `generate` the fresh password there.
- [x] **Step 2: Open the store in `main`** before `web::start` (`storage::open(FlashStorage::new(peripherals.FLASH))`, wrapped in `Rc<RefCell<_>>`); `mesh::start` takes `Option<(SharedStore, Option<(u32, u32)>)>` and keeps its log lines and `Kept::open`.
- [x] **Step 3: Choose the security** with `cfg!(feature = "hotspot-password")` (so `just ci` compiles both paths); `web::start` takes `Option<&HotspotPassword>` and sets `with_authentication(AuthenticationMethodConfig::Wpa2Personal(..))`. Start line: `[web   ] hotspot "esp32-hub" with a password (WPA2); pages at http://192.168.4.1/` or `... open; ...`. Password line once: `[web   ] hotspot password: ...`. Fix the `SSID` comment.
- [x] **Step 4: Screen:** in the main loop, `screen_with_password(lines, pw)` when the password is on.
- [x] **Step 5: Run** `just --justfile W/justfile --working-directory W ci`. Expected: `All checks passed.`, no SKIPPED.
- [x] **Step 6: Commit** `feat(lora-hub): hotspot password with WPA2 (hotspot-password feature)`.

### Task 3: Reviews, board proof, docs

- [x] Run /simplify, then /code-review at medium effort. Fix the findings. Run `just ci` again.
- [x] Heltec V4 proof: backup, dump `0x3FF000` before the first flash, open build first (LF-4 (captive portal) check), then the password build, phone steps, reset, Q2 (a lost password) recovery with `erase-region`.
- [ ] M2 proof: blocked on its USB port. Without the M2's screen proved, only the M2's serial log is sure to show the password (Q3 (a board with no working screen)).
- [x] Docs: feature list LF-9 row (50 after reviews, 100 after the Heltec V4 proof with phone), LF-4 row if proved, `docs/lora-hub/lora-hub-path.md` row, `CHANGELOG.md` line; /copy-review.
