# LF-7 (post from a phone) implementation plan

> **For agentic workers:** run this plan with `/implement-plan docs/lora-hub/lora-hub-lf-7-post-plan.md` (the executor named in the LoRa Hub handoff note). Steps use checkbox (`- [ ]`) syntax for tracking. Tasks 1 to 13 are desk tasks. Tasks 14 and 15 are board tasks and need the owner.

**Goal:** A phone on the hub's hotspot posts a message to the MeshCore Public channel through the hub, as `HubName: TypedName: text`, within the LQ-3 (rate limit) limits.

**Architecture:** meshcore-rs's companion loop (`meshcore_fw_core::companion::run`) becomes the hub's mesh side and owns the radio (LQ-4, how the Rust hub joins the mesh; SCOPE-B, the read-and-post hub). A bridge task inside the chip acts as the companion's TCP app: it sends companion command frames into `FRAMES_IN` and reads replies and pushes from `TCP_OUT`. `hub-logic` keeps every decision (post rules, rate limit, clock, pages) and stays host-tested. The hub's own SX1262 driver copy gets transmit back and implements fw-core's `LoraRadio` trait.

**Tech stack:** Rust, esp-hal `=1.2.2`, embassy, toolchain `esp-1.97`; meshcore-rs crates `meshcore` and `meshcore-fw-core` from `bfaloona/meshcore-rs` at `2d79a81`; `cargo nextest` for host tests; `just ci`.

**Spec:** there is no single spec document. The plan draws on these sources; the second is on this Mac only:
- `docs/lora-hub/lora-hub-tracker.md` (then the feature list): LF-7 (post from a phone), LF-8 (send rules), decisions LQ-1 to LQ-4.
- `local/lora-hub-port-to-meshcore-rs-estimate.md`, section "SCOPE-B: the read-and-post hub" (git-ignored, on this Mac only).
- `research/lora-hub/CF-3-post-names.md`: option D1 (`HubName: TypedName: text`).

## Global constraints

- Commands in this plan run from the repo root.
- Radio: the US preset only, 910.525 MHz, 62.5 kHz, SF 7, CR 5, sync word 0x12 (`hub_logic::meshcore::US_PRESET`).
- Rate limit (LQ-3): 1 post per 30 s for each phone; at most 10 posts in 10 min for the whole hub; the hub tells phones apart by their Wi-Fi address.
- Post format (CF-3, option D1): `HubName: TypedName: text`. The companion's `send_group_message` writes `node_name + ": "` itself (`crates/meshcore/src/companion/cmd.rs:1049-1056` at `2d79a81`); the hub sends `TypedName: text`.
- Text limit: `MAX_TEXT_LEN = 160` bytes, counted after the timestamp and type byte, and it includes the node name prefix. The companion cuts a longer text at a byte index with no error, which can split a UTF-8 character. The hub enforces the limit itself and refuses a post that is too long.
- Versions: esp-hal stays `=1.2.2` (MP-3: 1.2.3 images did not start on the M2). Toolchain `esp-1.97`.
- meshcore-rs source: `https://github.com/bfaloona/meshcore-rs`, rev `2d79a81da68c9eb8d3942514e62d400af358b275`, for every meshcore-rs crate.
- Pages: plain HTML with the one stylesheet. The `/post` page is the only exception, with one inline script line (see Q2, the script on the post page).
- Safety: no flash without the owner's go in chat. The owner confirms the antenna is on before every flash or power-up of a build with the companion loop, because that build can transmit at any time after it starts. No push without the owner's go.
- Public repo: examples use invented names (`Robin`, `TrailHub`) and invented Wi-Fi addresses (`02:00:00:00:00:01`, a locally administered address).

## Decisions made in this plan

| ID | Decision | Reason |
|---|---|---|
| DEC-1 (driver home) | The SX1262 driver stays a local copy, `firmware/src/sx1262.rs`. Restore the removed parts from fw-core at `2d79a81` and implement fw-core's `LoraRadio` trait on it. | The desk tasks need no push. The copy already holds the M2's 3.3 V TCXO setting and the header-error fix, both code-reviewed. |
| DEC-2 (meshcore-rs changes) | Any change to a meshcore-rs crate goes on a branch `hub-lf-7` in a local clone of `bfaloona/meshcore-rs`. Desk builds point at that clone with a `[patch]` path in `firmware/Cargo.toml`. A push needs the owner's go; after the push, pin the new rev and remove the `[patch]`. No change is expected. | The fork is the owner's chosen source; a branch keeps a change ready for upstream. |
| DEC-3 (read feed) | Channel messages come from `CMD_SYNC_NEXT_MESSAGE` after `PUSH_CODE_MSG_WAITING`. The raw push `PUSH_CODE_LOG_RX_DATA` (0x88) still feeds `Hub::on_heard` for the counters, the node list and the debug page. | `write_frame` drops frames over `MAX_FRAME_SIZE` (176 bytes), so the raw push loses packets over 173 bytes. A 160-byte Public message is about 181 bytes on air (CF-3 airtime table). |
| DEC-4 (storage) | One partition table for both boards, `firmware/partitions.csv`, with `meshcore` and `companion` data regions. The first flash erases both. | With no store, the companion makes a new identity and a new hex node name at each start. Stored settings override `Config.radio`, so an erase also proves the US preset comes from this build. |
| DEC-5 (node name) | The bridge sets the node name to `HUB_NODE_NAME` (`"Hub"`, the owner's answer to Q1 (the hub's mesh name)) with `CMD_SET_ADVERT_NAME` at each start. The text budget is computed from this constant. | The default name is 8 hex digits of the key. See Q1 (the hub's mesh name). |
| DEC-6 (posting gate) | Posting stays off until the companion's self-info reply shows the US preset and the board's transmit power. A mismatch logs one line and keeps posting off. The driver refuses any frequency outside 902 to 928 MHz. | MeshCore's default is 869.618 MHz (memory rule: prove the band in source before a flash). |
| DEC-7 (transmit power) | M2: 22 dBm set on the SX1262 (MeshCore's M2 build). Heltec V4: 10 dBm set on the SX1262, which the front end's amplifier raises to about 22 dBm (meshcore-rs `models/heltec/v4/src/lib.rs:26`). `Board::max_tx_power_dbm` returns the same value, so no setting can raise it. | meshcore-rs's shared Heltec `MAX_TX_POWER_DBM = 22` is the SX1262 limit, not a safe value behind the V4's amplifier. |
| DEC-8 (own posts) | After the companion answers OK, the hub stores the post with sender `HUB_NODE_NAME`, text `TypedName: text` and the timestamp it sent. | The companion does not hear its own packet. A repeater's copy then matches the store's copy check (sender, text, timestamp) and is skipped. |
| DEC-9 (phone key) | The DHCP loop keeps the lease table (IP to Wi-Fi address) where the web tasks can read it. A request from an IP with no lease is keyed by its IP. | `io::server::run` owns a `Server` built inside the call, so its `leases` field is out of reach today. A phone with a fixed IP is still limited. |
| DEC-10 (clock) | The hub reads the companion's clock at start. A phone's time sets the clock once per start, and only if it is later than the companion's clock and no later than `LATEST_PHONE_UNIX`. Phones never move the clock after that. | `CMD_SET_DEVICE_TIME` moves the clock forward only, and the companion saves its clock to flash. One phone with a wrong clock can push it ahead by up to 5 years, and the companion saves that to flash: only an erase of the `companion` region undoes it. The `/status` page shows the clock so the owner can see it. |
| DEC-11 (post page) | The form is its own page, `/post`, linked from `/messages` and the home page. | `/messages` reloads every 5 s and would wipe a half-typed post. |

## Questions for the owner (all answered 2026-12-17)

| ID | Question | Answer |
|---|---|---|
| Q1 (the hub's mesh name) | Which node name do posts carry, in front of every typed name? | Answered 2026-12-17: `Hub`. |
| Q2 (the script on the post page) | The pages have no JavaScript. The post page needs one inline line that copies the phone's clock into a hidden field. Is that line acceptable? | Answered 2026-12-17: use it. Without it a post still goes out, with the hub's clock. |
| Q3 (channels, CF-3 Q3) | Which channels may phones post to? | Answered 2026-12-17: Public only (companion channel index 0). |
| Q4 (real-name warning, CF-3 Q4) | Should the form warn people not to type their real name? | Answered 2026-12-17: yes, a one-line hint under the name field: "A nickname is safer than your real name." |

## Review focus

| Input or condition | Expected behavior | Pinned by |
|---|---|---|
| A post whose text has multibyte characters (emoji, accents) near the byte limit | Refused as too long with the limit in bytes; never cut inside a character | Task 6, `multibyte_text_over_the_budget_is_refused` |
| A form body with `+`, `%XX`, a bad `%` escape, or a missing field | `+` and `%XX` decode; a bad escape or a missing field is a 400 with the form refilled | Task 6, `form_*` tests; Task 9, `a_malformed_post_is_a_400` |
| A repeater's copy of the hub's own post | Not stored twice | Task 9, `a_repeated_copy_of_our_own_post_is_skipped` |
| The same phone posting at 29 s and at 30 s; the 10th and 11th post in 600 s | 29 s refused, 30 s accepted; 10th accepted, 11th refused until the oldest post is 600 s old | Task 7 boundary tests |
| A phone clock far in the future, or a second phone with another time | Far future refused; only the first plausible time is used | Task 8 tests |

---

## Status

- [x] Task 1: Link meshcore-fw-core and measure the build (spike, with a stop condition)
- [x] Task 2: Band checks in hub-logic
- [x] Task 3: Transmit in the driver
- [x] Task 4: The Heltec V4 front end's transmit switching and the board's transmit power
- [x] Task 5: Storage, the platform and the companion task
- [x] Task 6: Post rules: form fields, typed names and the text budget
- [x] Task 7: The LQ-3 rate limit
- [x] Task 8: The clock
- [x] Task 9: The post flow in the hub and the `/post` page
- [x] Task 10: Companion frames
- [x] Task 11: The bridge task and the phone key
- [x] Task 12: Posting in the simulator
- [x] Task 13: Desk checks, band proof in source, reviews and docs
- [ ] Task 14: Heltec V4 board proof (needs the owner)
- [ ] Task 15: M2 board proof (needs the owner; blocked on the M2's USB port)

---

### Task 1: Link meshcore-fw-core and measure the build

A spike: prove the companion crate compiles for both boards on `esp-1.97`. Task 5 measures the image, once code calls the crate.

**Files:**
- Modify: `firmware/Cargo.toml`
- Create: `local/lf-7-build-spike.md` (git-ignored notes)

**Interfaces:**
- Produces: the dependency `meshcore-fw-core = { git = "https://github.com/bfaloona/meshcore-rs", rev = "2d79a81da68c9eb8d3942514e62d400af358b275" }` (no `net` feature: the hub runs no TCP server for the companion), plus `esp-storage = { version = "0.10.0", features = ["esp32s3"] }` and `embedded-storage = "0.3"`.

- [ ] **Step 1: Add the dependencies** to `firmware/Cargo.toml` with a comment on each, in the file's style.
- [ ] **Step 2: Build both boards.** Run `. ~/export-esp-1.97.sh`, then `cargo +esp-1.97 -Z unstable-options -C firmware build --release` and the same with `--features board-heltec-v4`. Expected: both finish.
- [ ] **Step 3: Check for duplicate crates.** Run `cargo +esp-1.97 -Z unstable-options -C firmware tree -d --target xtensa-esp32s3-none-elf`. Expected: no second esp-hal, embassy-executor or embassy-time version. A second `meshcore` version is a fail.
- [ ] **Step 4: Stop condition.** Stop and report to the owner if the build fails in a meshcore-rs crate (the fix goes on the fork branch, DEC-2 (meshcore-rs changes)). Nothing calls fw-core yet, so the linker drops it: the size check waits for Task 5. Note what you found in `local/lf-7-build-spike.md`.
- [ ] **Step 5: Commit** `firmware/Cargo.toml` and `firmware/Cargo.lock`: `build(lora-hub): add meshcore-fw-core for the companion loop`.

### Task 2: Band checks in hub-logic

**Files:**
- Modify: `crates/hub-logic/src/meshcore.rs`

**Interfaces:**
- Produces: `pub fn in_us_band(freq_hz: u32) -> bool` (902,000,000 to 928,000,000 Hz inclusive) and `pub fn matches_us_preset(freq_hz: u32, bw_hz: u32, sf: u8, cr: u8) -> bool` (equal to `US_PRESET`, frequency within 1 kHz because the driver's f32 rounding is 36 Hz).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_us_band_edges_are_inside() {
    assert!(in_us_band(902_000_000));
    assert!(in_us_band(928_000_000));
    assert!(!in_us_band(901_999_999));
    assert!(!in_us_band(869_618_000));
}

#[test]
fn only_the_us_preset_matches() {
    assert!(matches_us_preset(910_525_000, 62_500, 7, 5));
    assert!(matches_us_preset(910_524_964, 62_500, 7, 5));
    assert!(!matches_us_preset(869_618_000, 62_500, 8, 8));
    assert!(!matches_us_preset(910_525_000, 250_000, 7, 5));
}
```

- [ ] **Step 2: Run** `just test -p hub-logic the_us_band only_the_us_preset`. Expected: FAIL, functions not defined.
- [ ] **Step 3: Implement** both functions next to `US_PRESET`.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat(lora-hub): add US band checks`.

### Task 3: Transmit in the driver

**Files:**
- Modify: `firmware/src/sx1262.rs`
- Modify: `firmware/src/radio.rs` (remove the `listen` task; keep `us_params()` and `Pins`)

**Interfaces:**
- Consumes: `meshcore_fw_core::radio::{LoraRadio, Error, RxEvent, RxFrame, IrqPin, WaitIrq, with_tx_watchdog}`; `hub_logic::meshcore::in_us_band` (Task 2).
- Produces: `impl LoraRadio for Sx1262<SPI, OUT, IN, IRQ>`. The local copies of `Error`, `RxEvent`, `RxFrame`, `IrqPin` and `WaitIrq` go; the file uses fw-core's.

- [ ] **Step 1: Restore** from `firmware/fw-core/src/sx1262.rs` at `2d79a81`, unchanged: `transmit`, `channel_activity`, `set_tx_power`, `set_frame_cr`, `reset_agc`, `sleep`, `random_bytes`, `rssi_inst`, `is_receiving`, `arm_wake`, `resume_rx_after_tx`, and the helpers `cad_timeout_ms`, `cad_busy` and `tx_timeout_ticks` with their unit tests. `init` takes `tx_power` again.
- [ ] **Step 2: Keep** the hub's two changes: `with_tcxo_voltage` (a TCXO that does not start is an error) and the header-error handling in `read_rx`. Update the file's header list of changes: transmit is back; the band guard is new.
- [ ] **Step 3: Add the band guard.** `init` and `apply_params` return `Err(Error::Command)` when `in_us_band((params.freq_mhz * 1_000_000.0) as u32)` is false, before any SPI command. The companion's init loop then retries and logs `radio init failed: Command` every 5 s, and never transmits.
- [ ] **Step 4: Build and lint both boards.** Run the two builds from Task 1 Step 2, then `just firmware` (the `just ci` part that lints the firmware). Expected: no errors or warnings. The firmware crate has no host tests; the restored helper tests run only inside meshcore-rs, so this task's proof is the build and Task 14.
- [ ] **Step 5: Commit** `feat(lora-hub): bring transmit back to the SX1262 driver`.

### Task 4: The Heltec V4 front end's transmit switching and the board's transmit power

**Files:**
- Modify: `firmware/src/fem.rs`
- Create: `firmware/src/board.rs`
- Modify: `firmware/src/lib.rs`

**Interfaces:**
- Produces: `Fem::receive(...)` keeps its signature; new `pub fn tx_mode(&mut self)` and `pub fn rx_mode(&mut self)` on `Fem`, copied from meshcore-rs `models/heltec/v4/src/fem.rs:75-86` (transmit: CSD high, control pin high; receive: CSD high, GC1109 CPS low, KCT8103L CTX high so the low-noise amplifier stays bypassed). The struct keeps its pins as named fields, not `_` fields.
- Produces: `pub struct HubBoard` implementing `meshcore_fw_core::companion::Board`: `manufacturer()` returns `"Elecrow ThinkNode M2"` or `"Heltec V4"`; `release_board()` returns 0; `max_tx_power_dbm()` returns `TX_POWER_DBM`; `has_led()` false; on the Heltec V4, `on_tx_start` calls `fem.tx_mode()` and `on_tx_end` calls `fem.rx_mode()`. The M2 needs neither: DIO2 drives its RF switch.
- Produces: `pub const TX_POWER_DBM: i8` = 22 for the M2 and 10 for `board-heltec-v4` (DEC-7 (transmit power)).

- [ ] **Step 1: Add** `tx_mode` and `rx_mode` to `fem.rs`, and change the module comment from "receive side only" to say it switches for transmit.
- [ ] **Step 2: Write** `board.rs` with `HubBoard` and `TX_POWER_DBM`, one `cfg` block per board.
- [ ] **Step 3: Build and lint both boards** as in Task 3 Step 4. Expected: clean.
- [ ] **Step 4: Commit** `feat(lora-hub): switch the Heltec V4 front end for transmit`.

### Task 5: Storage, the platform and the companion task

**Files:**
- Create: `firmware/partitions.csv`
- Create: `firmware/src/storage.rs` (a copy of meshcore-rs `firmware/common/src/storage.rs` `open`, with the MIT note in the style of `fem.rs`)
- Create: `firmware/src/mesh.rs`
- Modify: `firmware/src/bin/main.rs`, `firmware/src/lib.rs`, `firmware/espflash.toml` (create: `[idf_format_args]` with `partition_table = "partitions.csv"`, the format of meshcore-rs `firmware/models/heltec/v4/espflash.toml`)

**Interfaces:**
- Consumes: `HubBoard`, `TX_POWER_DBM` (Task 4); `Sx1262` with `LoraRadio` (Task 3); `radio::{Pins, us_params}`.
- Produces: `pub fn start(spawner: &Spawner, pins: radio::Pins<'static>, board: HubBoard, flash: esp_hal::peripherals::FLASH<'static>, trng: [u8; 32])`, which spawns one task that runs `companion::run(spawner, HubPlatform, radio, store, trng, board, Config { radio: us_params(), tx_power_dbm: TX_POWER_DBM, build_epoch: hub_logic::clock::EARLIEST_UNIX, build_date: "" })`.
- Produces: `struct HubPlatform` implementing `Platform`: `type Flash = FlashStorage<'static>`; `reboot` calls `esp_hal::system::software_reset()`; `random` uses `esp_hal::rng::Rng`; `start_links` spawns nothing and returns `Links { ble: false, tcp: true }`; `usb_write` drops the frame (the serial port carries the log). All other methods keep their defaults.

Partition table (both boards; 4 MB is the M2's flash):

```
# Name,    Type, SubType,   Offset,   Size,     Flags
nvs,       data, nvs,       0x9000,   0x6000,
factory,   app,  factory,   0x10000,  0x300000,
meshcore,  data, undefined, 0x310000, 0x10000,
companion, data, undefined, 0x320000, 0x60000,
```

- [ ] **Step 1: Write** `partitions.csv`, `espflash.toml` and `storage.rs`.
- [ ] **Step 2: Write** `mesh.rs` with `HubPlatform` and `start`. The radio's `init` and its band guard now run inside `companion::run`.
- [ ] **Step 3: Rewire** `main.rs`: build `HubBoard` (on the Heltec V4 it takes the `Fem`), read 32 bytes for `trng` while the `TrngSource` runs, call `mesh::start` in place of spawning `radio::listen`. Change the start line to `Hub core board firmware: companion (mesh), hotspot and pages; no screen or battery yet`.
- [ ] **Step 4: Heap.** Keep the two heaps (72 KiB reclaimed, 64 KiB). If the build or a start in Task 14 shows the heap too small, raise the second heap first; PSRAM is the next option (8 MB on the M2, BRD-3 (the M2 has 8 MB of PSRAM) in `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`).
- [ ] **Step 5: Build, lint and measure both boards.** Expected: clean. In `local/lf-7-build-spike.md`, record the image size (`espflash save-image --chip esp32s3`) and the `.data` and `.bss` sizes (`~/.rustup/toolchains/esp-1.97/xtensa-esp-elf/esp-16.1.0_20260609/xtensa-esp-elf/bin/xtensa-esp32s3-elf-size -A` on the ELF; the companion task's future is static RAM). Stop and report to the owner if either image is over 0x300000 (3 MB, the app region) or the build fails in a meshcore-rs crate.
- [ ] **Step 6: Commit** `feat(lora-hub): run the meshcore-rs companion as the mesh side`.

### Task 6: Post rules: form fields, typed names and the text budget

**Files:**
- Create: `crates/hub-logic/src/form.rs`
- Create: `crates/hub-logic/src/send_rules.rs`
- Modify: `crates/hub-logic/src/lib.rs` (modules)

**Interfaces:**
- Produces in `form.rs`: `pub fn field(body: &str, name: &str) -> Result<Option<String>, FormError>` (`+` is a space, `%XX` is a byte, the result must be UTF-8); `pub enum FormError { BadEscape, NotUtf8 }`.
- Produces in `send_rules.rs`:
  - `pub const HUB_NODE_NAME: &str = "Hub";`
  - `pub const MAX_TEXT_LEN: usize = 160;`
  - `pub const MAX_TYPED_NAME_BYTES: usize = 16;`
  - `pub fn text_budget(node_name: &str, typed_name: &str) -> usize`: `MAX_TEXT_LEN` less `node_name.len() + 2` less `typed_name.len() + 2`, saturating.
  - `pub struct Post { pub typed_name: String, pub text: String }` with `pub fn on_air_text(&self) -> String` returning `"{typed_name}: {text}"`.
  - `pub enum PostError { NameEmpty, NameTooLong, NameReserved(char), TextEmpty, TextTooLong { max_bytes: usize }, ControlCharacter }`
  - `pub fn check_post(node_name: &str, typed_name: &str, text: &str) -> Result<Post, PostError>`: trims both; a name may not hold `:`, `[` or `]` (meshcore-decoder rejects them, CF-3 section 1); `\r\n` and `\n` in the text become one space; any other control character is refused.

- [ ] **Step 1: Write the failing tests** (in each file's `#[cfg(test)]` module)

```rust
// form.rs
#[test]
fn form_plus_and_escapes_decode() {
    assert_eq!(field("name=Robin+B&text=caf%C3%A9", "text"), Ok(Some("café".into())));
    assert_eq!(field("name=Robin+B", "name"), Ok(Some("Robin B".into())));
}
#[test]
fn form_bad_input_is_an_error() {
    assert_eq!(field("text=%E", "text"), Err(FormError::BadEscape));
    assert_eq!(field("text=%FF", "text"), Err(FormError::NotUtf8));
    assert_eq!(field("name=Robin", "text"), Ok(None));
}

// send_rules.rs
#[test]
fn the_budget_counts_both_prefixes() {
    assert_eq!(text_budget("Hub", "Robin"), 160 - 5 - 7);
    assert_eq!(text_budget("Hub", "0123456789abcdef"), 137);
}
#[test]
fn a_post_at_the_budget_passes_and_one_byte_more_is_refused() {
    let max = text_budget(HUB_NODE_NAME, "Robin");
    assert!(check_post(HUB_NODE_NAME, "Robin", &"a".repeat(max)).is_ok());
    assert_eq!(
        check_post(HUB_NODE_NAME, "Robin", &"a".repeat(max + 1)),
        Err(PostError::TextTooLong { max_bytes: max })
    );
}
#[test]
fn multibyte_text_over_the_budget_is_refused() {
    let max = text_budget(HUB_NODE_NAME, "Robin");
    // 4 bytes per character: one more character crosses the budget.
    let text = "🌲".repeat(max / 4 + 1);
    assert_eq!(check_post(HUB_NODE_NAME, "Robin", &text), Err(PostError::TextTooLong { max_bytes: max }));
}
#[test]
fn names_are_checked() {
    assert_eq!(check_post(HUB_NODE_NAME, "  ", "hi"), Err(PostError::NameEmpty));
    assert_eq!(check_post(HUB_NODE_NAME, "Rob:in", "hi"), Err(PostError::NameReserved(':')));
    assert_eq!(check_post(HUB_NODE_NAME, "[TH]", "hi"), Err(PostError::NameReserved('[')));
    assert_eq!(check_post(HUB_NODE_NAME, &"r".repeat(17), "hi"), Err(PostError::NameTooLong));
}
#[test]
fn text_is_trimmed_and_line_breaks_become_spaces() {
    let post = check_post(HUB_NODE_NAME, " Robin ", " water\r\nat the gate ").unwrap();
    assert_eq!(post.on_air_text(), "Robin: water at the gate");
    assert_eq!(check_post(HUB_NODE_NAME, "Robin", "   "), Err(PostError::TextEmpty));
    assert_eq!(check_post(HUB_NODE_NAME, "Robin", "a\u{7}b"), Err(PostError::ControlCharacter));
}
```

- [ ] **Step 2: Run** `just test -p hub-logic form_ send_rules`. Expected: FAIL, not defined.
- [ ] **Step 3: Implement** `form.rs` and `send_rules.rs` to the interfaces above.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat(lora-hub): add post rules for names and the text budget`.

### Task 7: The LQ-3 rate limit

**Files:**
- Modify: `crates/hub-logic/src/send_rules.rs`

**Interfaces:**
- Produces: `pub enum PhoneKey { Mac([u8; 6]), Ip([u8; 4]) }` (`Clone, Copy, PartialEq, Eq, Debug`).
- Produces: `pub struct RateLimit` (`Default`) with `pub fn check(&mut self, phone: PhoneKey, now_s: u32) -> Result<(), Refusal>`. It records the post only on `Ok`. Constants: `PER_PHONE_S = 30`, `HUB_WINDOW_S = 600`, `HUB_MAX_POSTS = 10`, `MAX_PHONES = 32`.
- Produces: `pub enum Refusal { PhoneTooSoon { wait_s: u32 }, HubBusy { wait_s: u32 } }`. `wait_s` is the time until the post would pass.
- Rules: the phone check comes first. Entries older than 30 s are dropped on each check. The hub limit lets at most 10 phones post inside any 30 s, so the table never holds more than 10 live entries; `MAX_PHONES` is a debug assertion, not a rule.

- [ ] **Step 1: Write the failing tests**

```rust
const A: PhoneKey = PhoneKey::Mac([2, 0, 0, 0, 0, 1]);
const B: PhoneKey = PhoneKey::Mac([2, 0, 0, 0, 0, 2]);

#[test]
fn one_phone_waits_30_seconds() {
    let mut limit = RateLimit::default();
    assert_eq!(limit.check(A, 100), Ok(()));
    assert_eq!(limit.check(A, 129), Err(Refusal::PhoneTooSoon { wait_s: 1 }));
    assert_eq!(limit.check(A, 130), Ok(()));
}
#[test]
fn a_refused_post_does_not_restart_the_wait() {
    let mut limit = RateLimit::default();
    limit.check(A, 0).unwrap();
    let _ = limit.check(A, 20);
    assert_eq!(limit.check(A, 30), Ok(()));
}
#[test]
fn the_hub_takes_10_posts_in_10_minutes() {
    let mut limit = RateLimit::default();
    for i in 0..10u8 {
        assert_eq!(limit.check(PhoneKey::Ip([192, 168, 4, 10 + i]), u32::from(i) * 40), Ok(()));
    }
    // first post at 0 s: the 11th passes at 600 s
    assert_eq!(limit.check(B, 599), Err(Refusal::HubBusy { wait_s: 1 }));
    assert_eq!(limit.check(B, 600), Ok(()));
}
#[test]
fn a_phone_refused_by_the_hub_limit_is_not_recorded() {
    let mut limit = RateLimit::default();
    for i in 0..10u8 {
        limit.check(PhoneKey::Ip([10, 0, 0, i]), 0).unwrap();
    }
    assert!(matches!(limit.check(A, 0), Err(Refusal::HubBusy { .. })));
    assert_eq!(limit.check(A, 600), Ok(()));
}
```

- [ ] **Step 2: Run** `just test -p hub-logic one_phone a_refused the_hub a_phone_refused`. Expected: FAIL.
- [ ] **Step 3: Implement** `RateLimit` with a small `Vec` of `(PhoneKey, u32)` and a `VecDeque<u32>` of the hub's last post times.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat(lora-hub): add the LQ-3 rate limit`.

### Task 8: The clock

**Files:**
- Create: `crates/hub-logic/src/clock.rs`

**Interfaces:**
- Produces: `pub const EARLIEST_UNIX: u32 = 1_796_083_200;` (2026-12-01 00:00 UTC; the firmware passes it as the companion's `build_epoch`, so the companion's clock never starts lower). `pub const LATEST_PHONE_UNIX: u32 = EARLIEST_UNIX + 5 * 365 * 86_400;`
- Produces: `pub struct WallClock` (`Default`) with `pub fn now(&self, uptime_s: u32) -> Option<u32>`, `pub fn set_from_companion(&mut self, unix: u32, uptime_s: u32)`, and `pub fn offer_phone_time(&mut self, unix: u32, uptime_s: u32) -> Option<u32>`. `offer_phone_time` returns the time to send with `CMD_SET_DEVICE_TIME`, or `None`. It accepts once per start, only after `set_from_companion`, and only when `now < unix <= LATEST_PHONE_UNIX` (DEC-10 (clock)).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_clock_runs_from_the_companion_time() {
    let mut clock = WallClock::default();
    assert_eq!(clock.now(5), None);
    clock.set_from_companion(EARLIEST_UNIX, 10);
    assert_eq!(clock.now(70), Some(EARLIEST_UNIX + 60));
}
#[test]
fn a_phone_sets_the_clock_once() {
    let mut clock = WallClock::default();
    clock.set_from_companion(EARLIEST_UNIX, 0);
    let real = EARLIEST_UNIX + 86_400;
    assert_eq!(clock.offer_phone_time(real, 0), Some(real));
    assert_eq!(clock.now(10), Some(real + 10));
    assert_eq!(clock.offer_phone_time(real + 3_600, 20), None);
}
#[test]
fn implausible_phone_times_are_ignored() {
    let mut clock = WallClock::default();
    assert_eq!(clock.offer_phone_time(EARLIEST_UNIX + 10, 0), None); // companion time not read yet
    clock.set_from_companion(EARLIEST_UNIX + 100, 0);
    assert_eq!(clock.offer_phone_time(EARLIEST_UNIX + 50, 0), None); // backward
    assert_eq!(clock.offer_phone_time(LATEST_PHONE_UNIX + 1, 0), None); // far future
    assert_eq!(clock.offer_phone_time(LATEST_PHONE_UNIX, 0), Some(LATEST_PHONE_UNIX));
}
```

- [ ] **Step 2: Run** `just test -p hub-logic clock`. Expected: FAIL.
- [ ] **Step 3: Implement** `WallClock` as a `(unix, uptime_s)` base plus a `phone_set: bool`.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat(lora-hub): add the hub clock`.

### Task 9: The post flow in the hub and the `/post` page

**Files:**
- Modify: `crates/hub-logic/src/lib.rs`, `crates/hub-logic/src/pages.rs`, `crates/hub-logic/src/store.rs`, `crates/hub-logic/src/events.rs`
- Modify: `crates/hub-logic/tests/router.rs`; every `Request { .. }` literal in `crates/hub-sim/src/main.rs` and the tests

**Interfaces:**
- Consumes: Tasks 6, 7 and 8.
- Produces on `Request`: `pub phone: PhoneKey`. `Request::get` sets `PhoneKey::Ip([0, 0, 0, 0])`.
- Produces on `Hub`:
  - `pub fn set_mesh_ready(&mut self, ready: bool)`: posting is off until `true` (DEC-6 (posting gate)).
  - `pub fn on_companion_clock(&mut self, unix: u32)` → `WallClock::set_from_companion`.
  - `pub fn take_clock_set(&mut self) -> Option<u32>`: a phone time accepted by `offer_phone_time`, for the bridge to send.
  - `pub fn take_outgoing(&mut self) -> Option<Outgoing>` with `pub struct Outgoing { pub id: u32, pub text: String, pub sent_unix: u32 }`; `text` is `Post::on_air_text()`.
  - `pub fn on_post_result(&mut self, id: u32, ok: bool)`: on `ok`, store the post as DEC-8 (own posts) says, not counted as unread; log an event either way.
  - `pub fn on_channel_message(&mut self, hops: u8, sent_unix: u32, plain_text: &[u8])`: `MessageHeard::from_plain` into the store. Its event line is `kept message from {sender} (from the companion)`.
  - `pub fn set_companion_messages(&mut self, on: bool)`: when on, `on_heard` still counts packets and records nodes but stores no channel text, so on the board every stored message came through `on_channel_message`. The bridge turns it on; the simulator leaves it off.
- Produces: `Area::Mesh`, label `mesh`, explained as "The companion: the MeshCore node that sends posts and hands over messages."
- Routes: `GET /post` (no reload) shows the form. `POST /post` reads `name`, `text` and `t` (the phone's unix time; optional). The order: form decode (400) → `check_post` (400) → mesh ready (503) → `RateLimit::check` with `phone` and `uptime_s` (429) → `offer_phone_time` when `t` is present → queue `Outgoing` with `sent_unix` from the clock (503 when the clock is unknown) → 303 to `/messages`. A refusal page keeps the typed name and text in the form. The outgoing queue holds at most 10 posts; a post that finds it full gets the "Mesh not ready" page with status 503.

Page copy (reader-facing; Q4 (real-name warning) may change the hint):

| Place | Copy |
|---|---|
| `/post` heading | `Post to the mesh` |
| `/post` intro | `Your post goes out on the Public channel as "Hub: your name: your message". Anyone in radio range can read it.` (the node name comes from `HUB_NODE_NAME`) |
| Name field label and hint | `Your name`; `A nickname is safer than your real name.` |
| Text field label | `Message` (`maxlength` set to the budget for a 16-byte name) |
| Button | `Post` |
| Too soon | `You can post again in {wait_s} s.` |
| Hub busy | `The hub has sent 10 posts in the last 10 minutes. Try again in {wait} min.` |
| Mesh not ready | `The radio is not ready to send yet. Try again in a minute.` |
| Too long | `That message is {n} bytes; the limit is {max} with your name.` |
| `/messages` intro | Replace `You can read here but not post yet.` with a link: `<a href="/post">Post a message</a>.` |
| Script line on `/post` (Q2) | `<script>document.getElementById('t').value=Math.floor(Date.now()/1000)</script>` |

- [ ] **Step 1: Write the failing tests** in `tests/router.rs`, with a helper `post(hub, body, phone, uptime)` that calls `hub.tick(uptime)` then `hub.handle`:

```rust
#[case::post("/post", 200, "<h1>Post to the mesh</h1>")] // new row in every_page_answers_with_its_heading

#[test]
fn a_post_is_queued_with_the_typed_name() {
    let mut hub = ready_hub(); // set_mesh_ready(true), on_companion_clock(EARLIEST_UNIX)
    let r = post(&mut hub, "name=Robin&text=water+at+the+gate", PHONE_A, 100);
    assert_eq!((r.status, r.location), (303, Some("/messages")));
    let out = hub.take_outgoing().unwrap();
    assert_eq!(out.text, "Robin: water at the gate");
    assert_eq!(out.sent_unix, EARLIEST_UNIX + 100);
}
#[test]
fn the_same_phone_is_refused_for_30_seconds() {
    let mut hub = ready_hub();
    post(&mut hub, "name=Robin&text=one", PHONE_A, 100);
    let r = post(&mut hub, "name=Robin&text=two", PHONE_A, 129);
    assert_eq!(r.status, 429);
    assert!(r.body.contains("You can post again in 1 s."));
    assert!(r.body.contains("value=\"two\"") || r.body.contains(">two</textarea>"));
}
#[test]
fn a_malformed_post_is_a_400() {
    let mut hub = ready_hub();
    assert_eq!(post(&mut hub, "name=Robin&text=%E", PHONE_A, 100).status, 400);
    assert_eq!(post(&mut hub, "name=Robin", PHONE_A, 100).status, 400);
    assert!(hub.take_outgoing().is_none());
}
#[test]
fn posting_waits_for_the_mesh() {
    let mut hub = hub(false);
    assert_eq!(post(&mut hub, "name=Robin&text=hi", PHONE_A, 100).status, 503);
}
#[test]
fn a_repeated_copy_of_our_own_post_is_skipped() {
    let mut hub = ready_hub();
    post(&mut hub, "name=Robin&text=hi", PHONE_A, 100);
    let out = hub.take_outgoing().unwrap();
    hub.on_post_result(out.id, true);
    hub.on_channel_message(1, out.sent_unix, b"Hub: Robin: hi");
    let page = hub.handle(&Request::get("/messages")).body;
    assert_eq!(page.matches("Robin: hi").count(), 1);
}
#[test]
fn with_companion_messages_on_heard_stores_no_channel_text() {
    let mut hub = ready_hub();
    hub.set_companion_messages(true);
    let packet = hub_logic::meshcore::encode_group_text(
        &hub_logic::meshcore::PUBLIC_CHANNEL_KEY, EARLIEST_UNIX, "Robin", "hi", &[],
    ); // `encode_group_text` is test-only: put this test in `lib.rs`'s `#[cfg(test)]` module
    let (hops, heard) = hub_logic::meshcore::heard(&packet);
    hub.on_heard(packet.len(), hops, heard);
    assert!(!hub.handle(&Request::get("/messages")).body.contains("Robin"));
}
#[test]
fn the_first_phone_time_sets_the_clock() {
    let mut hub = ready_hub();
    let t = EARLIEST_UNIX + 86_400;
    post(&mut hub, &format!("name=Robin&text=hi&t={t}"), PHONE_A, 100);
    assert_eq!(hub.take_clock_set(), Some(t));
    assert_eq!(hub.take_outgoing().unwrap().sent_unix, t);
}
```

- [ ] **Step 2: Run** `just test -p hub-logic`. Expected: the new tests FAIL; the old tests still compile once `Request` literals get `phone`.
- [ ] **Step 3: Implement** the `Hub` methods, `Area::Mesh`, the routes and the `/post` page in `pages.rs`, using the existing `layout`, `escape` and stylesheet classes. Measure the page as `messages` does, so it stays within `MAX_PAGE_BYTES`.
- [ ] **Step 4: Run** `just test`. Expected: PASS, including the old page tests.
- [ ] **Step 5: Commit** `feat(lora-hub): add the post page and the post flow`.

### Task 10: Companion frames

**Files:**
- Create: `crates/hub-meshcore-rs/src/companion.rs`
- Modify: `crates/hub-meshcore-rs/src/lib.rs`

**Interfaces:**
- Consumes: constants from `meshcore::companion` (`CMD_APP_START`, `CMD_SEND_CHANNEL_TXT_MSG`, `CMD_GET_DEVICE_TIME`, `CMD_SET_DEVICE_TIME`, `CMD_SET_ADVERT_NAME`, `CMD_SYNC_NEXT_MESSAGE`, the `RESP_CODE_*` and `PUSH_CODE_*` codes, `MAX_TEXT_LEN`). Use the crate's constants, never copied numbers.
- Produces, each returning `Vec<u8>`: `app_start()`, `send_channel_text(channel: u8, sent_unix: u32, text: &str)` (`[3, TXT_TYPE_PLAIN, channel, ts LE ×4, text]`), `get_device_time()`, `set_device_time(unix: u32)`, `set_advert_name(name: &str)`, `sync_next_message()`.
- Produces: `pub fn parse(frame: &[u8]) -> FromCompanion` with `pub enum FromCompanion { Ok, Err(u8), SelfInfo(SelfInfo), CurrentTime(u32), ChannelMessage { channel: u8, hops: u8, sent_unix: u32, text: Vec<u8> }, NoMoreMessages, MessageWaiting, RawPacket { snr_x4: i8, rssi: i8, bytes: Vec<u8> }, Other(u8) }` and `pub struct SelfInfo { pub tx_power_dbm: i8, pub max_tx_power_dbm: i8, pub freq_hz: u32, pub bw_hz: u32, pub sf: u8, pub cr: u8, pub name: String }`. Byte layouts: self-info at `crates/meshcore/src/companion/cmd.rs:95` and after; channel messages, both `RESP_CODE_CHANNEL_MSG_RECV` and `_V3`, at `crates/meshcore/src/companion.rs:2050-2065` (all at `2d79a81`). A frame too short for its code is `Other(code)`, never a panic.

- [ ] **Step 1: Write the failing tests**: `hub_text_limit_matches_meshcore` (`hub_logic::send_rules::MAX_TEXT_LEN == meshcore::companion::MAX_TEXT_LEN`); `channel_text_frame_layout` (`send_channel_text(0, 0x0102_0304, "Robin: hi")` equals `[3, 0, 0, 4, 3, 2, 1]` followed by the text bytes); `parses_both_channel_message_versions` (one frame of each code built from the layout above, same `channel`, `hops`, `sent_unix` and `text`); `parses_self_info_radio_fields` (a frame with 910 525 kHz, 62.5 kHz, SF 7, CR 5, 10 dBm); `parses_raw_packet_push`; `short_frames_are_other` (every code with a 1-byte frame).
- [ ] **Step 2: Run** `just test -p hub-meshcore-rs companion`. Expected: FAIL.
- [ ] **Step 3: Implement** `companion.rs`.
- [ ] **Step 4: Run** the same command, then `just no-std`. Expected: PASS; the crate still builds without std.
- [ ] **Step 5: Commit** `feat(lora-hub): encode and read companion frames`.

### Task 11: The bridge task and the phone key

**Files:**
- Create: `firmware/src/bridge.rs`
- Modify: `firmware/src/web.rs`, `firmware/src/bin/main.rs`, `firmware/src/lib.rs`

**Interfaces:**
- Consumes: Task 10's frames and `parse`; Task 9's `Hub` methods; `meshcore_fw_core::frames::{FRAMES_IN, TCP_OUT, TCP_CONNECTED, Link}`; `hub_logic::meshcore::matches_us_preset`; `TX_POWER_DBM`.
- Produces: `#[embassy_executor::task] pub async fn run(hub: &'static SharedHub)`.
- Bridge rules:
  - Set `TCP_CONNECTED` to true and call `hub.set_companion_messages(true)` first. Send one command at a time as `(Link::Tcp, frame)` into `FRAMES_IN`, then wait up to 5 s for its reply (`Ok`, `Err`, `SelfInfo` or `CurrentTime`). Handle pushes that arrive in between.
  - Start: `app_start()`. Check the `SelfInfo` with `matches_us_preset` and `tx_power_dbm == TX_POWER_DBM`. On a match, log `[mesh  ] companion ready: {name} on {freq_khz} kHz, SF {sf}, {bw_hz} Hz, {tx_power_dbm} dBm`. On a mismatch, log `[mesh  ] the companion's radio is not the US preset ({freq_khz} kHz, SF {sf}, {bw_hz} Hz); posting stays off`, and stop posting for this start. If the name is not `HUB_NODE_NAME`, send `set_advert_name`. Then `get_device_time()` → `hub.on_companion_clock`. Then `hub.set_mesh_ready(true)`.
  - Loop, about once a second and on each push: `RawPacket` → `hub_meshcore_rs::heard` → `hub.on_heard`. `MessageWaiting` → `sync_next_message()` until `NoMoreMessages`, each `ChannelMessage` on channel 0 → `hub.on_channel_message`. `take_clock_set` → `set_device_time`. `take_outgoing` → `send_channel_text(0, sent_unix, text)` → `hub.on_post_result(id, reply == Ok)`; log `[mesh  ] post sent: {n} bytes` or `[mesh  ] post failed: {reply:?}`.
  - Hold the hub lock only for one call, as the radio task did.
- `web.rs` changes: replace `io::server::run` with a loop of its own over `Server::handle_request` (copy the receive and reply steps of `edge_dhcp::io::server::run` 0.8.1). Keep the `Server` outside the loop so leases live across errors. `Lease` keeps its address private (`edge-dhcp` 0.8.1 `server.rs:7-10`), so take it from the request: when the reply is an ACK, record the reply's `yiaddr` with the first 6 bytes of the request's `chaddr` in `pub static LEASES: Mutex<CriticalSectionRawMutex, RefCell<heapless::LinearMap<Ipv4Addr, [u8; 6], 16>>>`. Add `heapless = "0.9"` to `firmware/Cargo.toml` (the version meshcore-rs's `common` crate uses). In `answer`, read the remote IP with `socket.remote_endpoint()` and set `Request.phone` to `PhoneKey::Mac` from `LEASES`, or `PhoneKey::Ip` when there is no lease (DEC-9 (phone key)).

- [ ] **Step 1: Write** `bridge.rs` and spawn it from `main.rs` after `mesh::start`.
- [ ] **Step 2: Change** the DHCP loop and `answer` in `web.rs`.
- [ ] **Step 3: Build and lint both boards.** Expected: clean.
- [ ] **Step 4: Commit** `feat(lora-hub): bridge the pages to the companion`.

### Task 12: Posting in the simulator

**Files:**
- Modify: `crates/hub-sim/src/main.rs`

**Interfaces:**
- Consumes: `Hub::set_mesh_ready`, `on_companion_clock`, `take_outgoing`, `on_post_result`, `take_clock_set`.
- Produces: the simulator starts with the mesh ready and the clock at the Mac's time. Each second it takes outgoing posts, prints `[mesh  ] would send: Hub: {text}` and reports them sent. Requests carry `PhoneKey::Ip` of the browser's address.

- [ ] **Step 1: Implement** the above in the simulator's loop.
- [ ] **Step 2: Check by hand:** run `just sim`, open `/post` in a browser, post twice in 30 s. Expected: the first shows on `/messages` as `Hub` with `Robin: ...`; the second shows the wait message. Save a screenshot to `local/lf-7-proof/sim-post.png`.
- [ ] **Step 3: Commit** `feat(lora-hub): simulate posting`.

### Task 13: Desk checks, band proof in source, reviews and docs

**Files:**
- Modify: `docs/lora-hub/lora-hub-tracker.md` (LF-7 and LF-8 rows: 50, "built and tested on the Mac"; a row for the change), `CHANGELOG.md`
- Create: `local/lf-7-proof/band-proof.md`

- [ ] **Step 1: Run** `just ci`. Expected: `All checks passed.`
- [ ] **Step 2: Band proof in source** (memory rule: prove the start-up frequency before a flash). In `local/lf-7-proof/band-proof.md`, record each of these with file and line:
  - `Config.radio` is `us_params()`.
  - Stored settings override it (`fw-core/src/companion.rs:466-482` at `2d79a81`), and Task 14 erases them.
  - The driver's band guard.
  - The posting gate.

  Then run `grep -rnE "86[89]\.|433\." firmware/src` and record the result with a positive control (the same grep on the meshcore-rs checkout's `crates/meshcore/src/radio.rs` finds 869).
- [ ] **Step 3: Unasked transmits.** Record in the same file what the companion can send with no post: ACKs to direct messages sent to the hub, path returns, and replies to discovery requests (`crates/meshcore/src/companion.rs:1195-1340`). Adverts (`advert_interval: 0`) and forwarding (`disable_fwd: true`) are off by default. These need someone to address the hub.
- [ ] **Step 4: Run** `/simplify`, then `/code-review` at high effort (network code: the DHCP loop and the post route). Fix what they find.
- [ ] **Step 5: Update** the docs listed above. Run `/copy-review` on the changed docs.
- [ ] **Step 6: Commit** the docs: `docs(lora-hub): record LF-7 built and tested on the Mac`.

### Task 14: Heltec V4 board proof (needs the owner)

The owner's Heltec V4, which runs MeshCore as a test sender today, is the hub for this task. The receiver is the owner's other radio with the MeshCore app on the owner's phone over BLE. The phone can join the hub's hotspot and stay on BLE at the same time. The Mac stays on its own network and logs over USB. Use `stty` and `cat` for the log (memory: `espflash monitor` does not connect to this board).

- [x] **Step 1 (owner): Go for the flash.** Ask in chat. No flash without it.
- [x] **Step 2: Back up the Heltec V4.** Run `espflash read-flash --port PORT 0 0x1000000 local/lf-7-proof/heltec-v4-backup-DATE.bin`. Expected: a 16 MB file.
- [x] **Step 3 (owner): Antenna.** The owner confirms the LoRa antenna is on the Heltec V4, and on the other radio, which answers and sends. Stop if not.
- [x] **Step 4: Flash** the release build with `teaching` and `board-heltec-v4`: `espflash flash --chip esp32s3 --port PORT --partition-table firmware/partitions.csv --erase-parts meshcore,companion --non-interactive FIRMWARE`.
- [x] **Step 5: Start lines.** Expected: `[mesh  ] companion ready: Hub on 910525 kHz, SF 7, 62500 Hz, 10 dBm` and the hotspot line. `910524 kHz` passes too, because the log cuts Hz to kHz. A fail: the "not the US preset" line, or `radio init failed`. On a fail, stop and restore the Heltec V4 from the backup (with the owner's go; MeshCore transmits, so the antenna stays on). **Failed 2026-12-17:** the ready line read `910524 kHz` (SF 7, 62500 Hz and 10 dBm as expected); log `local/lf-7-proof/serial-2026-12-17-lf7-start.log`. Stopped before any post; Steps 6 to 10 not run. **Passed 2026-12-21** with the same `910524 kHz`: the line prints only after the US preset check.
- [ ] **Step 6 (owner): Receive proof.** The owner sends two messages on the Public channel from the other radio: a short one, and one of at least 150 characters. Only the companion's message path can deliver the long one, because its packet is over the raw push's 173 bytes. Expected in the log, for each: `kept message from ... (from the companion)`. **2026-12-21:** the short message passed. The long one had about 100 characters.
- [x] **Step 7 (owner): Antenna, again.** Confirm before the first post.
- [x] **Step 8 (owner): Post.** On the phone, join `esp32-hub`. Open `http://192.168.4.1/post`. Post as a nickname. Expected: the log shows `[mesh  ] post sent:`; the app shows `Hub` with `Nickname: text` on Public; the owner keeps a screenshot. Give all phone steps in one message.
- [x] **Step 9 (owner): Rate limit.** Post again within 30 s. Expected: the wait message on the page, and no second `post sent` line.
- [ ] **Step 10: Record** a "Heltec V4, LF-7" row in the board proof log of `docs/lora-hub/lora-hub-tracker.md` with the log file names; set LF-7 to Proved for the Heltec V4 in its feature table only if both proofs passed.
- [ ] **Step 11 (owner): Restore the Heltec V4** to MeshCore from the backup when the owner wants it back as the test sender (a flash: the owner's go first, and the antenna on, because MeshCore transmits). Check with the serial tool in `local/` (`info`).

### Task 15: M2 board proof (needs the owner; blocked on the M2's USB port)

Blocked: the M2 does not show on USB (handoff note, 2026-12-16). Start when the owner reports the port fixed. The receiver and sender is the Heltec V4, back on MeshCore (Task 14 Step 11), driven by the serial tool in `local/` (`send`, `read`) or the phone app.

- [ ] **Step 1 (owner): Go for the flash**, and the antenna on the M2 and on the Heltec V4.
- [ ] **Step 2: Flash** the release build with `teaching` (no board feature) with the same `--partition-table` and `--erase-parts` options, on the CH340K port (`/dev/cu.wchusbserial*`). The M2 has no battery: keep it on USB power. Log with `espflash monitor`.
- [ ] **Step 3: Start lines.** Expected: `companion ready: Hub on 910525 kHz, SF 7, 62500 Hz, 22 dBm`. A TCXO fail shows as `radio init failed: Tcxo` repeating.
- [ ] **Step 4 (owner): Receive proof** from the Heltec V4 on Public, a short message and one of at least 150 characters, as in Task 14 Step 6. Expected: `kept message from ... (from the companion)` for each.
- [ ] **Step 5 (owner): Antenna, again, then post** from the phone as in Task 14 Step 8. Expected: `post sent` in the log and the post in the serial tool's `read` or the app.
- [ ] **Step 6: Record** the M2 row and update LF-7, LF-8 (send rules) and LF-14 (the M2 board build) in the tracker's feature table.

## Edit history

| Date | Type | By | Note |
|---|---|---|---|
| 2026-12-17 | created | Claude | Written with the writing-plans skill from the feature list, SCOPE-B and CF-3. |
| 2026-12-17 | reviewed | Claude | Self-review against the sources and a critical re-read (one test that proved nothing was replaced). Copy-review, register `tech`: 11 of 11 applied; Claude chose the wording for the 6 flagged rows. Report: `.claude/archive/copy-review/2026-12-17_lora-hub-lf-7-post-plan_copy_review/`; reverse with `/copy-review undo` on that folder. |
| 2026-12-17 | revised | Claude | Advisor review: device name replaced with generic terms; antenna checks for every sending board; a long-message receive proof; `set_companion_messages`; `channel` in `ChannelMessage`; DHCP addresses from requests; size check moved to Task 5; small fixes. |
| 2026-12-17 | revised | Claude | The owner's answers to Q1 to Q4; the node name is `Hub`, so the budget figures in Task 6 changed. |
| 2026-12-17 | revised | Claude | Task 13 `/code-review` fixes. DEC-10 changed: a phone's time moves only the hub's own clock and is never sent with `CMD_SET_DEVICE_TIME`, because the companion saves its clock to flash and refuses an earlier time, so one wrong phone time would stay for good. Each post still carries the hub's time in its channel frame. `take_clock_set` is gone and `offer_phone_time` returns a bool. Also: the self-info frequency is in kHz, and `HubPlatform` keeps the log on after the companion starts. |

Reviewed: 2026-12-17 by Claude (self-review and copy-review). Not yet reviewed by the owner.
