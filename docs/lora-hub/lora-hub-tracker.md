# LoRa Hub tracker

Status: 2026-12-21. The one planning file of PRJ-2 (the LoRa Hub): status, next steps, decisions and the board proof log. It replaces the feature list and the path doc (in git history as `docs/lora-hub/lora-hub-feature-list.md` and `docs/lora-hub/lora-hub-path.md`). This project becomes the `lora-hub` repo, and the two-board hub idea moves with it (owner, 2026-12-18, [`../projects.md`](../projects.md) "The split").

Scope (owner, 2026-12-16): a firmware for a LoRa board that serves MeshCore messages as web pages over its own Wi-Fi hotspot, so phones can read messages and post them. No platform, no apps.

Boards: the Elecrow ThinkNode M2 and the Heltec V4 (V4.3) are equal targets, and each feature must be proved on both (LQ-2, target board). The owner's M2 has no battery attached, and it has not shown on USB since 2026-12-16. Since 2026-12-20 the M2 is on hold indefinitely (owner), so the Heltec V4 is the only board for proofs.

## Now

| What | State |
|---|---|
| On hold | Every M2 proof: the owner put the M2 on hold indefinitely on 2026-12-20. It also does not show on USB with any cable or port. This holds LF-14 (the M2 board build) and the M2 column below. |
| Waiting on the owner | LF-13 (a 24 hour run): the owner stopped the run before its flash on 2026-12-18. Its four start questions are in `handoff/2026-12-18-lora-hub-lf-13-long-run.md`: the go for the flash with the antennas on, how to treat posting while LF-7 (post from a phone) Task 14 is not done, which radio sends and whether the Mac may send 12 messages, and what the board holds after the run. |
| Next | An overnight run that combines the open Heltec V4 checks and that the Mac drives (owner, 2026-12-21: run the tests less often, with more automation, and the long ones overnight). Not designed yet. It covers a 6 hour LF-13 (the long run), the open parts of LF-7 (post from a phone) and LF-8 (rate limit), and both LF-10 (messages kept) checks. Not tested: that the Mac can drive the phone and the other radio over USB. |
| Owner checks left on the Heltec V4 | LF-4 (captive portal): an iPhone. LF-12 (battery reading): a meter reading of the cell. |

## How to read the feature table

- **State, per board:** Not started; Design (a stub or a design); Mac (built and tested on the Mac, in host tests or the simulator); Runs (runs on the board); Proved (proved on the board with a log line and, for a page, the owner's phone). These are the levels of the 0 to 100 scale used before 2026-12-18 (0, 25, 50, 75, 100).
- **Sources:** [M] seen on a board, [R] read in source, [E] Claude's estimate. "meshcore-rs" means the pinned commit `2d79a81` of `bfaloona/meshcore-rs`, a fork of `cm4ker/meshcore-rs`.
- **M2 column:** derived by Claude on 2026-12-18 from the proof log below. On 2026-12-15 the repo's hub on the older firmware (the oxymesh radio driver and `mc-air`) received on the M2, kept a message, ran the open hotspot and the captive portal. The firmware has used meshcore-rs since 2026-12-16, so those proofs must run again on the M2.

## Features

| ID | Feature | Heltec V4 | M2 | Left |
|---|---|---|---|---|
| LF-1 | Radio receive on the US preset | Proved | Mac (proved on the older firmware) | M2 proof on meshcore-rs. The V4.2 front end path (GC1109) is in code but never ran [M]. |
| LF-2 | Public channel decode, the message store and the copy check | Proved | Mac (a message kept on the older firmware; the copy check was seen only on the Heltec V4) | M2 proof. |
| LF-3 | Open Wi-Fi hotspot with DHCP | Proved | Mac (proved on the older firmware) | M2 proof. |
| LF-4 | Captive portal (the join page opens by itself) | Runs | Mac (proved on the older firmware, Android) | An iPhone on any board. On the Heltec V4 an Android phone got the join page by itself, with the join and its probes in the log [M]. |
| LF-5 | Phone pages: home, messages, status, debug | Proved | Mac | M2 proof. The owner wants larger text and wider boxes for the name and the message on `/post` (2026-12-21). |
| LF-6 | The Heltec V4 board build | Proved | Not about the M2 | None. `espflash monitor` does not connect to it; read the log with `stty` and `cat` [M]. |
| LF-7 | Post from a phone (the hub transmits) | Runs (two posts sent and shown in the MeshCore app) | Mac | Task 14 (Heltec V4) step 6: a received message of 150 characters or more. Then Task 15 (M2) of [`lora-hub-lf-7-post-plan.md`](lora-hub-lf-7-post-plan.md). The driver refuses any frequency outside 902 to 928 MHz [R]. A transmit with no antenna can damage the front end [E]. |
| LF-8 | Send rules: post names and a rate limit | Runs (a post 6 s after another was refused) | Mac | On the Heltec V4: a post right after the wait goes out. M2 proof. |
| LF-9 | Hotspot password (build feature `hotspot-password`) | Proved | Mac | M2 proof. On the Heltec V4: the owner skipped the check that a saved phone rejoins after a restart; a record cut off mid-write is tested on the Mac only; free heap with a phone joined on WPA2 was not measured (58,600 bytes free 60 s after start with no phone) [M]. Plan: [`lora-hub-lf-9-hotspot-password-plan.md`](lora-hub-lf-9-hotspot-password-plan.md). |
| LF-10 | Messages kept over a restart | Runs | Mac | On the Heltec V4: a write cut off on the board, and a late copy of a kept message. How long a sector erase pauses the radio and the hotspot is not measured [E]. M2 proof. Plan: [`lora-hub-lf-10-messages-kept-plan.md`](lora-hub-lf-10-messages-kept-plan.md). |
| LF-11 | Screen | Runs (the owner's photo shows the four lines) | Mac | M2 proof. One write timed out right after the companion started [M]. The M2's OLED type (SH1106) comes from MeshCore's target, not from a log [R]. Plan: [`lora-hub-lf-11-12-screen-battery-plan.md`](lora-hub-lf-11-12-screen-battery-plan.md). |
| LF-12 | Battery reading | Runs | Not built: always `Batt --` | On the Heltec V4: a meter reading of the cell (it read 4068 mV, 92%, charging [M]); what it reads with no cell. The M2's battery pin is on ADC2, which Wi-Fi also uses, and the owner's M2 has no cell [R]. |
| LF-13 | A 24 hour run | Not started | Not started | The run, after the owner's start answers. Desk checks and pass rules are done. The log needs the Mac awake and the port held by `cat` [M]. |
| LF-14 | The M2 board build | Not about the Heltec | Mac | On hold with the M2 (owner, 2026-12-20). Then one flash session [E], once the M2 shows on USB. The M2 build of meshcore-rs has never run on the M2 [M]. |

Proposed by Claude, not asked for by the owner: LF-10 (messages kept over a restart), LF-11 (screen), LF-12 (battery reading) and LF-13 (a 24 hour run).

## Backlog (owner, 2026-12-18)

Not started. Start one only when the owner names it.

| Item | State |
|---|---|
| Crate swap A: the simulator reads packets with the `meshcore` crate | Likely. `crates/hub-sim` moves to the crate that the firmware already uses through `crates/hub-meshcore-rs`, and `crates/hub-logic/src/meshcore.rs` shrinks to the US preset and band constants. `crates/hub-meshcore-rs/tests/same_as_hub_parser.rs` guards it. |
| Crate swap B: the radio driver changes go into the fork | Likely. The changes in `firmware/src/sx1262.rs` (band guard, TCXO voltage, header-error fix) and `firmware/src/fem.rs` move into `bfaloona/meshcore-rs`, and the firmware depends on its `fw-core` and `models/heltec/v4`. Needs a push to the fork (the owner's go). Not checked: that `models/heltec/v4` builds as a library. |
| `ssd1306` or `sh1106` crate for `firmware/src/screen.rs` | Under consideration. |
| `edge-http` for `crates/ohs-core/src/http.rs` | Under consideration; heap is tight. |
| `crc` crate for `crc32` in `message_log.rs` | Under consideration; judged not worth a dependency. |
| The hotspot code moves to shared crates for an offline hotspot with auth and sharing (owner, 2026-12-19) | Built in this repo as ohs 0.1 (working name `ohs`): `crates/ohs-core`, `ohs-std`, `ohs-esp-hal` and `ohs-hello`, with the example firmware in `examples/hello-hotspot`. The hotspot password (LF-9), the HTTP limits, the captive DNS, DHCP and the web server moved. The pages, the posting rules (the per-phone rate limit), the message log and MeshCore stay in `hub-logic` and the firmware. The firmware's hotspot password is on by default. The Heltec V4 run passed on 2026-12-20; the M2 run is on hold. The code moved to its present folders on 2026-12-21, and both firmwares ran on the Heltec V4 the same day. A repo of their own comes when a second firmware uses them. esp-radio 1.0.0-beta.1 has no WPA3 for a hotspot. Vision: [`../hotspot-crates/VISION.md`](../hotspot-crates/VISION.md). Plan: [`../hotspot-crates/ohs-v0-1-plan.md`](../hotspot-crates/ohs-v0-1-plan.md). Sketch: `local/offline-hotspot-auth/offline-hotspot-auth-sketch.md` (git-ignored). |

None of these crates was checked against esp-hal 1.2.2.

## Out of scope or undecided

| Item | State |
|---|---|
| Other channels than Public | The owner's first test message on 2026-12-17 went to a channel the hub has no key for, and the hub dropped it [M]. Not decided. |
| The survival pages (`/info`) and the board model in the simulator | Q-ARCH-2 in `local/lora-hub-architecture-review-2026-12-16.md`: remove them now, or leave them frozen. |

## Decisions

| ID | Question | Answer |
|---|---|---|
| OWN-1 (esp-hal version) | Move `firmware/` to the esp-hal 1.3.0 version set? | Owner, 2026-12-14: no. `firmware/` stays on esp-hal 1.2.x with the esp toolchain 1.97.0.0. 2026-12-19: moved to 1.2.3 (owner chose the test); proved on the Heltec V4, M2 not yet tried. |
| OWN-2 (the observed transmit) | What to send for the first observed transmit: an advert or a test message on the Public channel? | Owner, 2026-12-21: a short test post on Public. Sent the same day. |
| OWN-3 (USB power meter) | Is a USB power meter in hand? | Yes: an inline USB meter, first used on 2026-12-17 on the P4 display board. |
| OWN-4 (the stock node and the Mac) | Accept that the phone app loses the node while the Mac holds it? | Owner, 2026-12-14: accepted. |
| OWN-5 (which Rust MeshCore port) | oxymesh or meshcore-rs? | Owner, 2026-12-16: meshcore-rs. `cm4ker/meshcore-rs` is archived, so the hub pins one commit and keeps its own copy of the radio driver. Since 2026-12-17 the source is the owner's fork `bfaloona/meshcore-rs`, same commit. |
| LQ-1 (StoopNet or the Rust hub) | Post from a phone through StoopNet (an existing project) or through this repo's Rust hub? | Owner, 2026-12-17: the Rust hub. StoopNet is not tested first. |
| LQ-2 (target board) | Is the LoRa Hub's board the M2, the Heltec V4, or both? | Owner, 2026-12-17: both equally; each feature is proved on both boards. |
| LQ-3 (rate limit) | Which rate limit comes before posting goes live? Post names are decided (`HubName: TypedName: text`, CF-3 (post names)). | Owner, 2026-12-17: one post per 30 seconds for each phone, and at most 10 posts in 10 minutes for the whole hub. A phone is told apart by its Wi-Fi address. |
| LQ-4 (how the Rust hub joins the mesh) | Run meshcore-rs's companion as the mesh side, or add transmit to the hub's own driver and send channel text only? | Owner, 2026-12-17: meshcore-rs's companion, so the hub is a normal MeshCore node. This is SCOPE-B in `local/lora-hub-port-to-meshcore-rs-estimate.md`. |
| LF-9 Q1 (what turns the hotspot password on) | | Delegated to Claude by the owner on 2026-12-17 ("You choose answers"): the build feature `hotspot-password`. A build without it has an open hotspot. Owner, 2026-12-19, PD-8 (hotspot password, two-board hub roadmap): "secure WPA2 is the default", so `hotspot-password` is a default feature; an open build needs `--no-default-features`. |
| LF-9 Q2 (a lost hotspot password) | | Delegated to Claude: the screen and the serial log show it at every start. Erasing its sector makes a new one: `espflash erase-region --chip esp32s3 --port PORT 0x3FF000 0x1000` (the kept messages stay). No reset button. |
| LF-9 Q3 (a board with no working screen) | | Delegated to Claude: the serial log shows the password; the build still works. |
| RM-Q1 (the LoRa Hub and the ohs crates) | Is the LoRa Hub firmware the crates' sample app? | Owner, 2026-12-21: no. The LoRa Hub firmware is a project that uses the ohs crates as a dependency. `hello-hotspot` is the crates' example app. |
| RM-Q2 (mesh shape) | Prove posting on today's companion, or reshape the mesh side first? | Owner, 2026-12-21: posting first. Later, the mesh side becomes an ohs add-on crate (roadmap step 4 in [`../projects.md`](../projects.md)). |
| RM-Q4 (proofs before the restructure) | Run the LF-7 (post from a phone) proof and the open Heltec V4 checks before the rustyfarian restructure? | Owner, 2026-12-21: yes, first. Later the same day the owner deferred them, because they need the board; the rustyfarian layout (roadmap step 2) starts first. |

## Rules across the repositories

| ID | Rule |
|---|---|
| XR-1 | A clone or a fork of another project lives in its own folder outside this repo. The first session that makes one writes its path in the handoff note. |
| XR-2 | One handoff note is the running note for a piece of work. A session in another repository updates that note, and starts no second note. |
| XR-3 | The results of each board step go into a file in `research/lora-hub/` or into the proof log below. |
| XR-4 | Live frames, flash backups and Wi-Fi details stay outside git (PD-6 (live packets as test data), two-board hub roadmap). A flash backup holds the node's private key. |
| XR-5 | The private data rules apply to each clone and each fork. A fixture or an example uses invented names. |
| XR-6 | Before the first push to a public fork, check that the commit author email is the GitHub noreply address. A parked branch of a public fork stays local. |
| XR-7 | Save the image on the board with its settings before each change away from an image worth keeping. |
| XR-8 | Each session ends with the handoff note updated: the step, the image on the board, the proof reached or the reason for a stop, and the next concrete step. |

Actions that need the owner's approval each time:

- A test report to another project in the owner's name.
- Each push or comment at a fork or upstream project. Oxymesh pull requests 13 and 14 have been open since 2026-12-14; whether to keep them is the owner's call.
- Each push to `bfaloona/meshcore-rs`.

## The path to the first board proof (done)

The owner chose this path on 2026-12-13. Each step's detail is in `research/lora-hub/RT-15-next-step-sketches.md`.

| ID | Step | Result |
|---|---|---|
| MP-1 | The Mac simulator takes live packets from the stock MeshCore node | Done 2026-12-14: a public channel message from a second radio showed on the simulator's `/messages`. |
| MP-2 | Two existing forks on the M2 | Done 2026-12-14 with one fork (serenity): two browsers read the same message from the M2's own network. Details: [`MP-2-two-forks-on-the-m2.md`](../../research/lora-hub/MP-2-two-forks-on-the-m2.md). |
| MP-3 | The Rust MeshCore port oxymesh on the M2 | Done 2026-12-14: it starts as a repeater with a local M2 board file and receives on the US preset. Details: [`MP-3-oxymesh-on-the-m2.md`](../../research/lora-hub/MP-3-oxymesh-on-the-m2.md). |
| MP-4 | The repo's Rust hub on the M2 | Done 2026-12-15 on the older firmware: a phone on the M2's hotspot read a public channel message on `/messages`. Since 2026-12-16 the feature table above tracks this work. |

## Board proof log

Logs and screenshots stay outside git, in `local/` (XR-4).

| Date | Board | Build | Result |
|---|---|---|---|
| 2026-12-15 | M2 | Older firmware (`mc-air`) | MP-4: an open hotspot with about 90 KB of heap free, receive only, and `[store ] kept message from` after a second node sent. Captive portal: an Android phone joined, `[web   ] probe /generate_204 redirected`, and the start page showed. |
| 2026-12-16 | M2 | meshcore-rs | Not run: the M2 did not show on USB. |
| 2026-12-17 | Heltec V4 | Receive on meshcore-rs | `[store ] kept message from`, and the owner's phone showed it on `/messages`. With the antenna on it heard 44 packets at -82 to -89 dBm. |
| 2026-12-17 | Heltec V4 | LF-7 (post from a phone), Task 14 | After a full backup: the hotspot opened, the front end started, local packets heard. The ready line read `910524 kHz`; the proof stopped by its own rule before any post. Log: `local/lf-7-proof/serial-2026-12-17-lf7-start.log`. |
| 2026-12-17 | Heltec V4 | LF-10 (messages kept over a restart), Task 5 | Flashed with the `meshcore`, `companion` and `hub` regions erased. A reset restored 4 messages, a 17 s power loss then a reset restored 5, and 15 resets in a row each restored 6, with no panic. The phone showed them marked "heard before the restart". Logs: `local/lf-10-proof/`. |
| 2026-12-17 | Heltec V4 | LF-11 (screen) and LF-12 (battery reading), Task 5 | 25 kept messages restored. `OLED found (Ssd1306 at 0x3C)`, screen lines following the count from 25 to 27, `battery 4068 mV (min 4047, max 4101), 92%` charging. Log: `local/lf-11-12-proof/serial-2026-12-17-lf1112-start.log`. |
| 2026-12-17 | Heltec V4 | Contact list fix | The first LF-9 build panicked 10 s after start: `memory allocation of 38016 bytes failed` in the companion's `allocate_contact_slot`. The hub now turns the companion's auto-add off at start. With the same 91 stored contacts, no panic over an hour and three starts. Known limits: an advert in the first 1 to 3 s of a build's first start can still add a contact; each advert from a node that is not a contact reaches the bridge as a 148-byte frame, up to about 24 KB queued while the bridge is busy. |
| 2026-12-17 | Heltec V4 | LF-9 (hotspot password) | The open build: the join page opened by itself. The `hotspot-password` build: WPA2, one password on the screen and the log, a wrong password failed, the right one joined and `/messages` loaded. The password held over a reset; erasing its sector gave a new one. The kept messages and contacts stayed. |
| 2026-12-21 | Heltec V4 | Board run of the rustyfarian layout at `374a676` | `hello-hotspot` passed every rule in [the layout plan](../hotspot-crates/ohs-rustyfarian-layout-plan.md): a phone joined, the join page opened by itself, a posted note showed, and the free heap was 88,812 bytes at the start and at 60 s. `hub-firmware` kept its password, 50 messages and 91 contacts. Its heap was within 28 bytes of the replaced image's at the start and within 1,708 bytes at 60 s. A phone joined, the join page opened by itself, and `/messages` showed the old messages. Not run: two devices at once. Logs in `local/board-proofs/`: `baseline-start.log`, `hello-hotspot-20261221-215431.log`, `hello-hotspot-20261221-215948.log`, `hello-note.log`, `hub-firmware-20261221-215542.log`, `hub-firmware-20261221-220336.log`. |
| 2026-12-21 | Heltec V4 | LF-7 (post from a phone), Task 14, at `374a676` | The first transmit seen. The ready line read `910524 kHz`, which passes: the line cuts Hz to kHz. Two posts gave `post sent`, the hub heard each one repeated by another node within 5 s, and the owner saw both in the MeshCore app. A short message was received. Open: a received message of 150 characters or more. The one sent had about 100. Log: `local/board-proofs/hub-post.log`. |
| 2026-12-21 | Heltec V4 | LF-8 (rate limit) at `374a676` | A post 6 s after another got the page "You can post again in N s." and a 429 in the log, with no `post sent`. Open: the post after the wait. Log: `local/board-proofs/hub-post.log`. |
| 2026-12-21 | Heltec V4 | LF-5 (phone pages) at `374a676` | Home, `/messages`, `/status` and `/debug` each gave a 200 in the log, and the owner could read them on an Android phone. Log: `local/board-proofs/hub-post.log`. |
| 2026-12-21 | Heltec V4 | LF-4 (captive portal), LF-10 (messages kept) and LF-12 (battery reading) at `374a676` | Not run as checks. No iPhone was at hand for LF-4 (captive portal); an Android phone got the join page by itself. The owner deferred LF-10 (messages kept) to an automated run, and LF-12 (battery reading) was put off with it: it needs a meter reading by the owner. No log of the day has a late copy of a kept message. |
