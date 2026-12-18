# LoRa Hub feature list

Status: draft, 2026-12-17, for the owner's review. It covers PRJ-2 (the LoRa Hub) only. It takes the staged tables of [`../p4-hub-roadmap.md`](../p4-hub-roadmap.md) as its model.

Scope (owner, 2026-12-16, in [`../projects.md`](../projects.md)): a firmware for a LoRa board that serves MeshCore messages as web pages over its own Wi-Fi hotspot, so phones can read messages and post them. No platform, no apps.

## How to read the columns

- **% complete** is for the Heltec V4 build (`board-heltec-v4`), on this scale: 0 not started; 25 a stub or a design; 50 built and tested on the Mac; 75 runs on the board; 100 proved on the board with a log line and, for a page, the owner's phone.
- **Effort left** is in sessions (one Claude working session of a few hours). A figure with a source cites it. Every other figure is Claude's estimate [E].
- **Strengths and weaknesses** cite their source: [M] seen on a board, on 2026-12-17 unless the cell gives another date, [R] read in source, [E] estimate. "meshcore-rs" means the pinned commit `2d79a81` of `bfaloona/meshcore-rs` (a fork of `cm4ker/meshcore-rs`), and "Heltec pin map" its file `firmware/models/heltec/shared/src/lib.rs`.

## Built

| ID | Feature | % complete | Effort left | Heltec V4 strengths | Heltec V4 weaknesses |
|---|---|---|---|---|---|
| LF-1 | Radio receive on the US preset | 100 | None | Received a public channel message in the log [M]. With the antenna on, it heard 44 mesh packets at -82 to -89 dBm in a few minutes [M]. The front end's low-noise amplifier stays bypassed, the meshcore-rs default [R]. | Only the V4.3 front end (KCT8103L) ran; the V4.2 path (GC1109) is in code but never ran [M]. |
| LF-2 | Public channel decode, the message store and the copy check | 100 | None | Kept a message, then skipped a copy that came 1 hop later by another path [M]. | None found. |
| LF-3 | Open Wi-Fi hotspot with DHCP | 100 | None | A phone joined and loaded pages [M]. | None found. |
| LF-4 | Captive portal (the join page opens by itself) | 75 | Under 0.5 [E]: one iPhone check | Proved on the M2 with an Android phone on 2026-12-15 ([`lora-hub-path.md`](lora-hub-path.md)). On the Heltec V4 on 2026-12-17 the owner's phone opened the join page by itself, on the open network and on the WPA2 network of LF-9 (hotspot password) [M]. | No log line was captured during a join on the Heltec V4 [M]. Not tested on any board: an iPhone. |
| LF-5 | Phone pages: home, messages, status, debug | 75 | Under 0.5 [E]: one phone check | `/messages` showed the message on the owner's phone [M]. | Home, status and debug were not opened on the Heltec [M]. |
| LF-6 | The Heltec V4 board build | 100 | None | Pins, the 1.8 V TCXO and the front end come from meshcore-rs's own Heltec V4 code [R]. `just ci` builds it [M]. 16 MB of flash [M], four times the M2's 4 MB. | `espflash monitor` does not connect to it; read the log with `stty` and `cat` (the board uses the chip's own USB) [M]. The same board is the second radio for tests, so it cannot be the hub and the sender at one time [M]. |

## Not built

| ID | Feature | % complete | Effort left | Heltec V4 strengths | Heltec V4 weaknesses |
|---|---|---|---|---|---|
| LF-7 | Post from a phone (the hub transmits) | 50 | 1 flash session per board (Tasks 14 and 15 of [`lora-hub-lf-7-post-plan.md`](lora-hub-lf-7-post-plan.md)) | Built and tested on the Mac: meshcore-rs's companion runs the radio, `/post` queues a post, and the simulator shows it on `/messages` [M, simulator]. The driver refuses any frequency outside 902 to 928 MHz [R]. The front end turns the radio's 10 dBm into about 22 dBm [R meshcore-rs]. | Flashed to the Heltec V4 on 2026-12-17, but the ready line read 910524 kHz, not 910525, so the proof stopped before any post: no transmit has been seen [M]. A transmit with no antenna can damage the front end [E]. |
| LF-8 | Send rules: post names and a rate limit | 50 | With LF-7 (post from a phone): the board check of the rate limit | Built and tested on the Mac: one post per phone every 30 s, ten per hub every 10 minutes, keyed by the phone's MAC from its DHCP lease [R]; host tests cover the limits and the byte limit on post text [M, tests]. | Not yet run on a board [M]. |
| LF-9 | Hotspot password | 100 | None on the Heltec V4; the M2 proof waits on its USB port | A build with the `hotspot-password` feature makes a random password at first start, keeps it in flash and shows it on the screen and the serial log; a build without it stays open, as PD-8 (hotspot password) keeps the open network as the default ([`lora-hub-lf-9-hotspot-password-plan.md`](lora-hub-lf-9-hotspot-password-plan.md)) [R]. On the Heltec V4 on 2026-12-17: the hotspot started with WPA2; the screen and the log showed the same password; a wrong password failed and the right one joined on the owner's phone, which loaded `/messages`; the password stayed the same over a reset; erasing its flash sector gave a new one, and the old one no longer joined [M]. | The owner skipped the check that a saved phone rejoins after a restart; the log shows the same password [M]. A record cut off mid-write is tested on the Mac only [R, tests]. Free heap with a phone joined on WPA2 was not measured; 58,600 bytes were free 60 s after start with no phone [M]. |
| LF-10 | Messages kept over a restart | 75 | The rest of the Heltec V4 proof (a write cut off on the board, a repeater's late copy skipped) and the M2 proof | Built and tested on the Mac: each kept message goes to a 512 KiB `hub` flash region at 0x380000, which fits both boards' flash, and the newest 50 come back at start; host tests cut a write off at every byte and find the earlier messages intact [M, tests]. On the Heltec V4 on 2026-12-17 the messages came back after a reset, a 17 s power loss and 15 resets in a row, and the owner's phone showed them ([`lora-hub-path.md`](lora-hub-path.md)) [M]. | A write cut off on the board and a late copy of a kept message were not tested; the owner paused the proof [M]. How long a sector erase pauses the radio and the hotspot is not measured: no erase happened yet [E]. |
| LF-11 | Screen | 75 | Under 0.5 [E]: 1 flash session on the M2 | Built and tested on the Mac ([`lora-hub-lf-11-12-screen-battery-plan.md`](lora-hub-lf-11-12-screen-battery-plan.md)): one small driver draws the hub's four status lines on both boards' OLEDs (SSD1306 on the Heltec V4, SH1106 on the M2), only when the lines change, after the hub lock is released [R]. A screen that does not answer logs one line and the hub runs on [R]. On the Heltec V4 on 2026-12-17 the log showed `OLED found` and the screen lines following the message count from 25 to 27 [M]. The owner's photo later that night showed the four lines on the screen [M]. | One write timed out right after the companion started; later frames went through: the owner's photo showed the four lines [M]. The M2's OLED type (SH1106) comes from MeshCore's target, not from a log [R]. |
| LF-12 | Battery reading | 75 | Under 0.5 [E]: a meter reading of the cell to compare | Built and tested on the Mac: the Heltec V4 reads its cell every 30 s through the switched divider on GPIO1; the percent comes from a common LiPo curve, and a reading that is out of range or jumpy counts as no battery [R, tests]. MeshCore apps get the same millivolts [R]. On the Heltec V4 on 2026-12-17, with a cell attached and charging, it read 4068 mV (eight samples within 54 mV), 92% [M]. | Not compared with a meter yet [M]. What the Heltec V4 reads with no cell is not known [M]. The M2 does not read its battery and always shows `Batt --`: its pin is on ADC2, which Wi-Fi also uses, and the owner's M2 has no cell [R]. |
| LF-13 | A 24 hour run | 0 | 1 unattended run plus 0.5 [E] | The free heap held at 90,436 bytes over the minutes measured [M]. | The log needs the Mac awake and the port held by `cat` [M]. |
| LF-14 | The M2 board build | 50 | 1 flash session [E] | Not about the Heltec. | Not about the Heltec. The M2 build of meshcore-rs has never run on the M2: the M2 did not show on USB on 2026-12-16 [M]. |

Proposed by Claude, not asked for by the owner: LF-10 (messages kept over a restart), LF-11 (screen), LF-12 (battery reading) and LF-13 (a 24 hour run). LF-11 and LF-12 replace the stubs in `firmware/src/bin/main.rs`.

## Out of scope or undecided

| Item | State |
|---|---|
| Other channels than Public | The owner's first test message on 2026-12-17 went to a channel the hub has no key for, and the hub dropped it [M]. Whether the hub reads more channels is not decided. |
| The survival pages (`/info`) and the board model in the simulator | Q-ARCH-2 in `local/lora-hub-architecture-review-2026-12-16.md`: remove them now, or leave them frozen. |

## Decisions (owner, 2026-12-17)

| ID | Question | Answer |
|---|---|---|
| LQ-1 (StoopNet or the Rust hub) | Post from a phone through StoopNet (an existing project) or through this repo's Rust hub? | The Rust hub. StoopNet is not tested first. |
| LQ-2 (target board) | Is the LoRa Hub's board the M2, the Heltec V4, or both? | Both equally: each feature is proved on both boards. |
| LQ-3 (rate limit) | Which rate limit comes before posting goes live? Post names are decided (`HubName: TypedName: text`, CF-3). | One post per 30 seconds for each phone, and at most 10 posts in 10 minutes for the whole hub. A phone is told apart by its Wi-Fi address. |
| LQ-4 (how the Rust hub joins the mesh) | Run meshcore-rs's companion as the mesh side, or add transmit to the hub's own driver and send channel text only? | meshcore-rs's companion: the hub is a normal MeshCore node. This is SCOPE-B in `local/lora-hub-port-to-meshcore-rs-estimate.md`, the effort in LF-7 (post from a phone). |
