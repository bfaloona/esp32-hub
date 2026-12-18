# LF-10 (messages kept over a restart) implementation plan

> **For agentic workers:** this plan runs inside the goal `local/goal-lora-hub-lf-10-messages-kept.md`, executed natively in one session (superpowers:executing-plans), test-first. Steps use checkbox (`- [ ]`) syntax for tracking. Tasks 1 to 4 are desk tasks. Tasks 5 and 6 are board tasks and need the owner.

**Goal:** After a reset or a power loss, the hub's `/messages` page still shows the messages it held, and a power loss in the middle of a write loses at most the message being written.

**Architecture:** A message log in `hub-logic` (no_std) writes each kept message as one fixed-size slot in a ring of flash sectors, behind a small `Flash` trait, and reads the newest 50 back at start. The firmware gives it a new 512 KiB partition `hub` at 0x380000, reached through the companion store's `flash()` method. The hub queues each newly kept message; the bridge task drains the queue and saves it with a short, synchronous borrow of the store.

**Tech stack:** Rust, `hub-logic` (no_std, host tests with `cargo nextest`), esp-hal `=1.2.2`, esp-storage 0.10.0 through meshcore-fw-core's `Store::flash()` (`bfaloona/meshcore-rs` at `2d79a81`), toolchain `esp-1.97`, `just ci`.

**Spec:** the goal prompt `local/goal-lora-hub-lf-10-messages-kept.md` (git-ignored, on this Mac only), and the LF-10 row of `docs/lora-hub/lora-hub-feature-list.md`.

## Global constraints

- Flash layout: one partition table for both boards, `firmware/partitions.csv`. Existing regions do not move or change size, so the companion's identity survives the reflash. Everything stays below 0x400000 (the M2 has 4 MB).
- The last 4 KiB sector of the new region stays free for LF-9 (hotspot password).
- Flash access only through `meshcore_fw_core::storage::Store::flash()`. No `RefCell` borrow is held over an `.await`.
- `MAX_MESSAGES` stays 50. Limits from `heard.rs`: `MAX_NAME_BYTES` 32, `MAX_TEXT_BYTES` 160.
- Safety: no flash without the owner's "go" in chat; the owner confirms the antenna is on before each flash or power-up of this build, because it can transmit.
- No push. Public repo: fixtures use invented names (`Robin`, `TrailHub`).

## Existing crates looked at (goal step 6)

| Crate | What it is | Why not used |
|---|---|---|
| `sequential-storage` 8.0.2 (tweedegolf) | Power-fail-safe queue and map on NOR flash; closest match | Async only (`embedded-storage-async`, `async fn push`). The hub's flash is blocking `FlashStorage` inside a `RefCell`, and `hub-logic` is sync. Using it needs an async adapter, `block_on` in firmware and tests, a version byte of our own, and proof that a torn item is skipped rather than returned as an error. That wrapper is about as large as the log itself. |
| `sensor-db` 0.1.0 | Append-only sensor records on NOR flash | Defaults to `std`; fixed numeric sensor rows, not variable text; version 0.1.0 with little use. |
| `tickv` 2.0.0 (Tock) | Small key-value store in flash | Keys hashed to values; a message history is a ring, not a key-value set. Garbage collection must be called by hand. |

Decision: write a fixed-slot log in `hub-logic` (about 200 lines with tests).

## Decisions made in this plan

| ID | Decision | Reason |
|---|---|---|
| DEC-1 (region) | Add `hub, data, undefined, 0x380000, 0x80000` to `firmware/partitions.csv`. The message log uses its first 127 sectors (0x7F000 bytes); the last sector, 0x3FF000 to 0x400000, stays free for LF-9 (hotspot password). | 0x380000 to 0x400000 is free on both boards and inside the M2's 4 MB. No existing region moves, so the `meshcore` and `companion` regions (the node's identity) survive. One partition for both hub features keeps the table short. |
| DEC-2 (flash access) | `storage::open` also returns the `hub` partition's offset and length. A firmware wrapper implements `hub_logic::message_log::Flash` over `&mut Store`, using `store.flash()` with absolute addresses. The wrapper lives only inside one synchronous call (`try_borrow_mut`, no `.await` inside). A busy store (borrow held elsewhere) leaves the message queued for the next pass. | The one `FLASH` peripheral is already inside the companion's store (`firmware/src/mesh.rs`). `flash()` is public, so no meshcore-rs change is needed (DEC-2 of the LF-7 plan stays unused). |
| DEC-3 (record format) | Fixed 256-byte slots, 16 per 4 KiB sector; no slot crosses a sector. Slot: byte 0 magic `0xA5`, byte 1 format version `1`, bytes 2 to 3 payload length (LE u16), bytes 4 to 7 sequence number (LE u32), bytes 8 to 11 CRC-32 (IEEE) over bytes 0 to 7 and the payload, then the payload: sender length (u8), sender, text length (u8), text, `sent_unix` (LE u32), hops (u8). A slot counts only if magic, version, length bound and CRC all match. | A torn record or a torn erase fails the CRC and costs one slot; the scan never depends on a length read from a damaged record. The largest payload is 1+32+1+160+4+1 = 199 bytes, so 12 + 199 fits in 256. |
| DEC-4 (free slots and reclaim) | A slot is free only if all 256 bytes are 0xFF. The next write goes after the slot with the highest sequence number (slot 0 when none is valid). At a sector's first slot, the log erases the sector unless it is all 0xFF; a slot that is not free in the middle of a sector is skipped. The ring wraps after sector 126. | One erase reclaims 16 slots; the ring holds 2,032 slots, so the newest 50 always survive an erase. An erased region (all 0xFF), a region of garbage and a region of wrong-version records all read as empty, and the first save erases sector 0 before writing. |
| DEC-5 (when to write) | Once per newly kept message (heard or own post), in the bridge task, right after the hub keeps it. Never on a timer. A copy that the copy check skips is not written. A restore writes nothing. | Each write is one message; nothing is lost between writes. |
| DEC-6 (wear) | Worst case per day: own posts at the LQ-3 (rate limit) ceiling, 10 in 10 min, are 1,440 a day; received traffic is taken as 1 message a minute all day, another 1,440 (an estimate for a busy Public channel). 2,880 slots a day is 180 sector erases a day, spread over 127 sectors: about 1.4 erases per sector a day. SPI NOR flash is commonly rated for 100,000 erase cycles per sector (estimate: the usual figure in SPI NOR data sheets; the exact flash chip of each board was not checked). That is about 70,000 days. | Wear is not a limit for this feature. |
| DEC-7 (what is kept) | Messages only: sender, text, `sent_unix`, hops. Nodes stay in memory: they come back from adverts within minutes, and saving them would add a second record type. The hub's own posts are kept (DEC-8 of the LF-7 plan). | Smallest change that meets LF-10. |
| DEC-8 (after a restore) | Restored messages enter the store through `Store::restore`, which runs the same copy check, does not change the unread count, logs no "kept message" line and queues nothing to save. The unread count after a start is 0. | The hub cannot know whether someone read them before the restart; 0 avoids a false "new" count after every power cycle. |
| DEC-9 (age) | `Message::heard_uptime_s` becomes `Option<u32>`; `None` marks a restored message. The page shows "heard before the restart" in place of "N min ago". | Uptime restarts at 0, so an uptime age would be false. The sender's clock is not verified (`store.rs`). The owner's open question (original age or sender time) is asked at the board proof; this default is honest and short. |
| DEC-10 (format version) | Version byte `1` in every slot. A slot with another version is not valid, so a later layout reads as empty and its first save erases sector 0. | A layout change never shows garbage. |
| DEC-11 (failures) | Missing `hub` partition: one warning line, the hub runs from memory. A flash read or write error: one warning line, saving stops until the next start, the hub keeps running. | The feature must not stop the hub. |
| DEC-12 (erase stall) | The firmware logs the milliseconds of each sector erase: `[store ] erased a flash sector in N ms`. | How long an erase stalls the radio and the hotspot on the ESP32-S3 is not verified; the board proof reads it from the log. |

## Review focus

| Input or condition | Expected behavior | Pinned by |
|---|---|---|
| The `hub` region holds bytes from earlier firmware (MeshCore, random data) | Reads as empty; the first save erases sector 0, and the saved message reads back | Task 1, `a_garbage_region_reads_as_empty_and_the_next_save_reads_back` |
| A power loss in the middle of a sector erase (some bits set, some not) | Records in that sector are skipped; records in other sectors survive | Task 1, `a_half_erased_sector_is_skipped` |
| A largest message: 32-byte sender, 160-byte text with multibyte characters | Round-trips exactly | Task 1, `a_largest_message_round_trips` |
| Thousands of saves, so the ring wraps several times | The newest 50 come back, oldest first | Task 1, `the_ring_wraps_and_keeps_the_newest` |
| A torn record followed by a good one written after the restart | The good record reads back | Task 1, `a_record_written_after_a_torn_one_reads_back` |

---

## Status

- [x] Task 1: The message log in hub-logic
- [x] Task 2: Restore and the save queue in the store and the hub
- [x] Task 3: Firmware: the partition and the wiring
- [x] Task 4: CI, reviews and docs
- [ ] Task 5: Heltec V4 board proof (needs the owner)
- [ ] Task 6: M2 board proof (blocked: the M2 does not show on USB)

### Task 1: The message log in hub-logic

**Files:**
- Create: `crates/hub-logic/src/message_log.rs`
- Modify: `crates/hub-logic/src/lib.rs` (add `pub mod message_log;`)

**Interfaces:**
- Produces:
  - `pub trait Flash { type Error: core::fmt::Debug; fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>; fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Self::Error>; fn erase_sector(&mut self, offset: u32) -> Result<(), Self::Error>; }`. Offsets are relative to the log's start; `erase_sector` takes a sector-aligned offset.
  - `pub const SECTOR_BYTES: u32 = 4096; pub const SLOT_BYTES: u32 = 256; pub const LOG_SECTORS: u32 = 127;`
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub struct SavedMessage { pub sender: String, pub text: String, pub sent_unix: u32, pub hops: u8 }`
  - `pub struct MessageLog { /* next slot, next sequence number */ }`
  - `impl MessageLog { pub fn open<F: Flash>(flash: &mut F) -> Result<(MessageLog, Vec<SavedMessage>), F::Error>; pub fn append<F: Flash>(&mut self, flash: &mut F, message: &SavedMessage) -> Result<Appended, F::Error>; }`. `open` returns at most `MAX_MESSAGES` messages, oldest first.
  - `#[derive(Debug, PartialEq, Eq)] pub enum Appended { Written, ErasedFirst }`
  - `#[cfg(test)] pub(crate) struct RamFlash` with `LOG_SECTORS * SECTOR_BYTES` bytes, all 0xFF at start; `erase_sector` sets a sector to 0xFF; `write` ANDs bytes in (a write only clears bits); a `writes_left: Option<usize>` byte budget makes `write` stop after that many bytes and return an error (a torn write).

- [ ] **Step 1: Write the failing tests** in `message_log.rs`, with `SavedMessage`s from senders `Robin` and `TrailHub`:
  - `an_erased_region_is_empty`: `open` on a fresh `RamFlash` gives no messages.
  - `messages_read_back_in_order`: append 3, `open` again, get the 3 oldest first.
  - `a_record_cut_off_at_each_byte_is_skipped`: for every byte count from 0 to the record's length minus 1: append 2 good messages, set `writes_left`, append a third (fails), `open` gives exactly the 2 good ones.
  - `a_record_written_after_a_torn_one_reads_back`: tear a record, `open`, append a good one, `open` gives the earlier ones plus the new one.
  - `a_bad_checksum_is_skipped`: flip one payload bit of a written record in the `RamFlash` bytes (clear a set bit); that record is gone, the others stay.
  - `a_wrong_format_version_reads_as_empty`: write slots with version byte `2` and a correct CRC; `open` gives none.
  - `a_garbage_region_reads_as_empty_and_the_next_save_reads_back`: fill every byte with a pseudo-random pattern; `open` gives none; `append` returns `Appended::ErasedFirst`; `open` gives that one message.
  - `a_half_erased_sector_is_skipped`: fill sector 1 of a full log with `0xF0`-style partial bits; records of other sectors survive.
  - `a_full_region_keeps_the_newest_50`: append `LOG_SECTORS * 16 + 40` messages; `open` gives exactly 50, the newest, oldest first.
  - `the_ring_wraps_and_keeps_the_newest`: as above with `3 * LOG_SECTORS * 16 + 7` messages, reopening the log every 500 appends.
  - `a_largest_message_round_trips`: sender of 32 bytes, text of 160 bytes with `é` and `🙂` characters.
- [ ] **Step 2: Run** `cargo nextest run -p hub-logic message_log`. Expected: fails to compile (module missing).
- [ ] **Step 3: Implement** `message_log.rs` to DEC-3 (record format), DEC-4 (free slots and reclaim) and DEC-10 (format version). CRC-32 is a private bitwise function (polynomial 0xEDB88320); add a test `crc32_of_123456789_is_cbf43926`. `open` reads each slot whole, keeps valid records with their sequence numbers, sorts by sequence number, keeps the last `MAX_MESSAGES`, and sets the next slot after the highest sequence number. An encode refuses (debug assert) a sender or text over the limits; `MessageHeard` already enforces them.
- [ ] **Step 4: Run** `cargo nextest run -p hub-logic message_log`. Expected: all pass.
- [ ] **Step 5: Commit** `crates/hub-logic/src/message_log.rs crates/hub-logic/src/lib.rs`: `feat(lora-hub): add the message log for flash`.

### Task 2: Restore and the save queue in the store and the hub

**Files:**
- Modify: `crates/hub-logic/src/store.rs`, `crates/hub-logic/src/lib.rs`, `crates/hub-logic/src/pages.rs`

**Interfaces:**
- Consumes: `SavedMessage` (Task 1).
- Produces:
  - `Message::heard_uptime_s: Option<u32>` (`None` for a restored message).
  - `Store::restore(&mut self, message: SavedMessage) -> bool` (copy check, no unread change).
  - `Hub::restore_messages(&mut self, saved: Vec<SavedMessage>)`: restores and logs one event, area `Store`: `restored {n} messages from flash`.
  - `Hub::take_unsaved(&mut self) -> Vec<SavedMessage>`: newly kept messages (heard and own posts) since the last call, at most `MAX_MESSAGES` (the oldest is dropped beyond that, for the simulator, which never drains it).

- [ ] **Step 1: Write the failing tests:**
  - store: `a_restored_message_is_not_unread`; `a_copy_of_a_restored_message_is_skipped` (restore one, `add_message` of the same sender, text and `sent_unix` returns false); `message_51_pushes_out_message_1_after_a_restore` (restore 50, add 1 new, the oldest restored is gone, count 50).
  - hub: `restore_logs_one_line_and_queues_nothing` (event text `restored 2 messages from flash`, `take_unsaved()` empty, no "kept message" event); `a_kept_message_is_queued_once` (`on_channel_message` twice with the same message: `take_unsaved()` has one, then empty); `an_own_post_is_queued` (via `on_post_result(id, true)`).
  - pages: `a_restored_message_shows_heard_before_the_restart` (the `/messages` body contains `heard before the restart` and no `ago` for it).
- [ ] **Step 2: Run** `cargo nextest run -p hub-logic`. Expected: the new tests fail to compile.
- [ ] **Step 3: Implement.** In `pages.rs`, `ago` takes `Option<u32>` for the past time and returns `heard before the restart` for `None`; check that `ITEM_MARKUP_BYTES` still covers the longer text. Update the store's module comment: messages are kept in flash by the firmware, nodes are not.
- [ ] **Step 4: Run** `cargo nextest run --workspace`. Expected: all pass (the simulator builds unchanged apart from the `Option`).
- [ ] **Step 5: Commit** the three files: `feat(lora-hub): restore kept messages and queue new ones for saving`.

### Task 3: Firmware: the partition and the wiring

**Files:**
- Modify: `firmware/partitions.csv`, `firmware/src/storage.rs`, `firmware/src/mesh.rs`, `firmware/src/bridge.rs`, `firmware/src/bin/main.rs`, `firmware/src/lib.rs`
- Create: `firmware/src/kept.rs`

**Interfaces:**
- Consumes: `MessageLog`, `Flash`, `SavedMessage`, `Appended` (Task 1); `Hub::restore_messages`, `Hub::take_unsaved` (Task 2).
- Produces:
  - `storage::open(flash) -> Option<(Store<FlashStorage>, Option<(u32, u32)>)>`: the second value is the `hub` partition.
  - `kept::Kept` with `pub fn open(store: SharedStore<FlashStorage<'static>>, region: (u32, u32)) -> (Option<Kept>, Vec<SavedMessage>)` and `pub fn save_all(&mut self, messages: Vec<SavedMessage>) -> Vec<SavedMessage>` (returns what it could not save because the store was busy).
  - `mesh::start(...) -> (Option<Kept>, Vec<SavedMessage>)`: loads before it spawns the companion task.
  - `bridge::run(hub, kept: Option<Kept>)`.

- [ ] **Step 1: Partition.** Add `hub,       data, undefined, 0x380000, 0x80000,` with a comment line that the last sector is for LF-9.
- [ ] **Step 2: Check fw-core for a store borrow held over an `.await`.** Run `grep -n "borrow_mut" -A6` over `firmware/fw-core/src/companion.rs` and `companion/` at `2d79a81`. Record the result in the handoff note. `Kept` uses `try_borrow_mut` either way (DEC-2).
- [ ] **Step 3: Implement `kept.rs`.** A private `Region<'a> { store: &'a mut Store<FlashStorage<'static>>, base: u32, len: u32 }` implements `Flash` with `embedded_storage::nor_flash::{ReadNorFlash, NorFlash}` on `store.flash()`, adding `base`; offsets past `LOG_SECTORS * SECTOR_BYTES` are an error. `open` logs nothing itself; the hub logs the restore line. A read error logs `[store ] flash not readable ({e:?}); messages stay in memory only`. A write error logs `[store ] a message was not saved ({e:?}); saving stops until the next start`. `Appended::ErasedFirst` logs `[store ] erased a flash sector in {ms} ms` (DEC-12), timed with `embassy_time::Instant`.
- [ ] **Step 4: Wire.** `mesh::start` opens the store, loads, then spawns the companion. `main.rs` calls `restore_messages` on `HUB` before it spawns the bridge (with an empty list when there is no `hub` partition, so `restored 0 messages` still logs). The bridge calls `take_unsaved` after each `on_channel_message` and `on_post_result` and saves; a busy store puts messages back for the next pass. Missing partition: `[store ] no hub partition: flash the partition table (espflash.toml); messages stay in memory only`.
- [ ] **Step 5: Build both boards.** `. ~/export-esp-1.97.sh`, then `just ci`. Expected: `All checks passed.`, neither firmware build SKIPPED.
- [ ] **Step 6: Commit** the firmware files: `feat(lora-hub): keep messages in flash over a restart`.

### Task 4: CI, reviews and docs

- [ ] **Step 1:** Run `/simplify`; apply what holds up; run `just ci`.
- [ ] **Step 2:** Run `/code-review` at medium effort on `main...goal/lf-10-messages-kept`; fix the findings; run `just ci`; record the two image sizes in the handoff note.
- [ ] **Step 3: Docs.** LF-10 row in `docs/lora-hub/lora-hub-feature-list.md` to 50; a row in `docs/lora-hub/lora-hub-path.md`; `CHANGELOG.md`. Generic terms for the owner's radios.
- [ ] **Step 4: Commit** each in a small conventional commit, explicit paths, staged diff read for private data first.

### Task 5: Heltec V4 board proof (needs the owner)

Follows goal steps 13 to 20. Expected log lines, in order:
1. `companion ready: Hub on 910524 kHz` or `910525 kHz` (LF-7's ready line truncates 910524.96 kHz; see the handoff note) and `[store ] restored 0 messages from flash` on the first start after the erase.
2. Two `kept message from` lines for two Public messages from the sender radio.
3. After `espflash reset`: `restored 2 messages from flash`, no new `kept message` line for them.
4. A third message, then a 10 s unplug: `restored 3 messages from flash`.
5. Phone on the hotspot, `http://192.168.4.1/messages`: three messages, each "heard before the restart" (DEC-9 (age)) unless heard since the start.
6. Several resets right after a send: every start logs a `restored` line and no panic.
7. The `erased a flash sector in N ms` lines give the stall (DEC-12), if an erase happened.

### Task 6: M2 board proof

Blocked: the M2 does not show on USB. When it does, repeat Task 5 on `/dev/cu.wchusbserial*` with feature `teaching`, USB power only.

---

Reviewed: 2026-12-17, by Claude (self-review against the goal prompt's step 7 list; spec coverage, step scan, type consistency, review focus and proportion checked).
