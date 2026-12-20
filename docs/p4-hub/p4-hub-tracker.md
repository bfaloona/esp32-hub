# P4 hub tracker

Status: 2026-12-18. The one planning file of PRJ-1 (the P4 hub firmware): status, next steps and decisions. It replaces the P4 hub roadmap of 2026-12-16 (in git history as `docs/p4-hub-roadmap.md`). This project becomes the `panel-hub` repo; it has no MeshCore code (owner, 2026-12-18, [`../projects.md`](../projects.md) "The split").

Issues to investigate are in [`BUGS.md`](BUGS.md). The evidence for each result is in the research file that the row names.

## Now

| What | State |
|---|---|
| Next work | R2-3 (UI kit) starts from `main`, which holds R2-2 (settings store) since `b2c6526`. Goal prompt: `local/goal-p4-hub-r2-3-ui-kit.md`. |
| Waiting on the owner | The current readings with the inline USB meter (2026-12-17) are done but not recorded. Choice pending in `handoff/2026-12-17-p4-current-measurements.md`: A (try holding the radio chip off in deep sleep), B (record the readings in RT-17 (display board power) and flash the normal build back) or C (flash the normal build back only). The board still ran the power-test build on 2026-12-17 in the evening. |
| Not started | R1-6 (a 24 hour run). Goal prompt: `local/goal-p4-hub-r1-6-overnight-run.md`. |

## The plan (owner, 2026-12-15)

- Go forward with the display board in hand (Elecrow CrowPanel Advanced 7", ESP32-P4), on ESP-IDF.
- The firmware stays in Rust with its own base. Tactility and p4os are code to read, not a base.
- Abstract the board, so that other boards can be added.
- Take reasonable measures to isolate the base from ESP-IDF, so that a later move to esp-hal or another Rust system stays possible.

## Decisions (owner, 2026-12-16)

| Question | Answer |
|---|---|
| Power in normal use | Wall or USB power first. Battery work comes later. |
| The "connected" page | Both: the hub's screen shows how to join and who is connected, and a phone that joins gets a welcome page in its browser. |
| Files | Both directions: a phone downloads files from the hub and uploads files to it, and later the hub fetches files from the internet. |
| Wi-Fi role | The hub's own hotspot first. Joining an existing network comes later. |
| The hotspot's password | Secure from the start: the hotspot has a password from its first start. No open network and no password shared between devices. |
| Who may upload | The admin controls it. At first, only the admin uploads. |
| How the admin proves it | The admin gets the password from the hub's screen. The hub makes the password and shows it on its screen, so the person at the screen is the admin. |
| Encryption between a phone and the hub | Plain HTTP for the first version. A hub with no internet cannot get a certificate that phones trust, so the hotspot's password is the cover for what phones send, the admin password included. |
| Which files the hub offers first | TBD, Brandon to fill. |

## Hardware needs (owner, 2026-12-15)

The owner's list of 2026-12-15 for a hub project that is not tied to one board. The owner added the battery and the microphone on a proposal from Claude. The level of those two items is proposed, not decided.

| Need | Level |
|---|---|
| Touchscreen | Required |
| BLE | Required |
| Wi-Fi | Required |
| SD card | Required |
| Medium or more RAM and flash | Required |
| Decent processor speed | Required |
| Battery with charging | Required (proposed) |
| LoRa | Ideal |
| Good power management | Ideal |
| Speakers | Ideal |
| Microphone | Ideal (proposed) |

## Stage 1: finish what is nearly done

| ID | Item | Status |
|---|---|---|
| R1-1 | Board checks of the render baseline | Done 2026-12-16: results in RT-20 (display firmware render and touch baseline). |
| R1-2 | The owner's two bench checks: a finger wakes the dark screen; a phone sees the test hotspot and the BLE test name | Done 2026-12-16: RT-17 (display board power) and RT-3 (Rust on the ESP32-P4). |
| R1-3 | Memory with every page and both radios | Done 2026-12-16: 68 KB internal RAM free, largest block 31 KB, default fonts (RT-3 (Rust on the ESP32-P4) section 8, RT-20 (display firmware render and touch baseline)). |
| R1-4 | Two cheap text speed trials | Done 2026-12-16 for the kerning cache: no gain, kept at 256 (RT-20 (display firmware render and touch baseline), trial K). The second LVGL draw unit moved to the later render tuning work (owner, 2026-12-16). |
| R1-5 | Recovery's open items: a pause between resets, a time limit on the touch bus | Done 2026-12-16: `panel-dead`, `touch-hang` and `deep-loop` pass (RT-18 (display fault recovery)). |
| R1-6 | A 24 hour run | Not started. Done when the normal build runs 24 hours with its idle cycle and a wake each hour, and the log shows no reset. |

### Hardware checks outside stage 1

None blocks a later stage.

| Check | State |
|---|---|
| Current in each power state (RT-17 (display board power), "Measurements for the owner") | Readings taken 2026-12-17 with an inline USB meter; not yet in RT-17. See "Now". |
| The trial that holds the radio chip off in deep sleep | Option A of the pending choice in "Now". |
| The touch read period table with the new drag period | Not done. The setting stays at 33 ms in both outcomes that the first table allows. |
| A finger drag on the TrueType test page | Not done. The reader of R3-6 (offline reader) gets its own finger test. |
| A look at each writing system on the board's screen | Not done. The simulator screenshots show each script. |

## Stage 2: core utility

In this order, because each item uses the one before it.

| ID | Item | Scope | Status |
|---|---|---|---|
| R2-1 | SD card | Read first, then write. A file listing. A card that is missing or damaged leaves a running board. | Partly done 2026-12-17 (RT-21 (SD card on the display board)): read, list, safe write, missing card, the radio beside it, and the unmount before a deep sleep. The owner cut the rest: RT-21 OPEN-1 to OPEN-7. Open point: which file system the internal `storage` partition gets, if any. |
| R2-2 | Settings store | Named values that survive a reset: brightness, idle times, the hotspot's name and password, the admin's secret | Done 2026-12-17, on `main` since 2026-12-18: ESP-IDF's key-value store in flash (RT-22 (settings store on the display board)). Open: RT-22 OPEN-1 to OPEN-5. |
| R2-3 | UI kit | The pages and views that apps share: a page frame, a list, a text view that lays its text out in parts, a message box. Built from the demo's working code. | Next. Open point: how much of LVGL the kit hides; it is also the list of calls an installed app would get later. |
| R2-4 | Update from the SD card | The firmware reads a new image from the card, checks it, writes the second app slot and restarts. A failed start returns to the old slot. | Not started. Open point: whether an image must be signed from the start. |
| R2-5 | Radio soak and memory budget | Wi-Fi and BLE up for 24 hours with pages shown. A written budget for internal RAM, and the moves to PSRAM that it needs. | Not started. Open point: which allocations move to PSRAM, and what each costs in speed. |
| R2-6 | Crash record | The reason for the last abnormal reset is kept in flash and shown on a status page | Not started. |

RT-23 to RT-26 are kept for the research of R2-3 to R2-6.

## Stage 3: hub features

Each item gets its steps when stage 2 ends.

Plan (owner, 2026-12-19): R3-1 (Wi-Fi hotspot) and R3-1a (the admin) are built on a shared set of crates for an offline hotspot with auth and sharing, so that the LoRa Hub can use the same crates. The crates are meant for a repo of their own; when it is created is open. This project is the second user of those crates, after the LoRa Hub's hotspot code. The crates have the working name `ohs`; R3-1 starts from `ohs-core`, with an ESP-IDF crate that ohs 0.1 does not have yet ([`../hotspot-crates/VISION.md`](../hotspot-crates/VISION.md)). Sketch, threat model and the WPA3 check: `local/offline-hotspot-auth/offline-hotspot-auth-sketch.md` (git-ignored).

- **R3-1, Wi-Fi hotspot.** The hub starts its own network with the name and password from the settings store. At the first start the hub makes a random password of its own. The radio code moves from the test build into the normal build.
- **R3-1a, the admin.** One person controls the hub: the hotspot's password, who may upload, the settings. The hub makes an admin password and shows it on its screen on request; a phone that gives it gets the admin pages.
- **R3-2, the "connected" page on the hub's screen.** The network's name, a QR code to join, and the devices that are connected.
- **R3-3, the welcome page on the phone.** A small web server on the hub. A phone that joins is sent to a page that lists what the hub offers.
- **R3-4, files from the hub to a phone.** The welcome page lists the files on the SD card, and a tap downloads one.
- **R3-5, files from a phone to the hub.** An upload form for the admin only at first, with a size limit and a fixed folder on the card. The admin can open it to others later.
- **R3-6, offline reader.** The hub's own screen opens a text file from the SD card in the text view of the UI kit. This is the first real app.
- **R3-7, time from a phone.** The board has no clock chip. The welcome page sets the hub's clock from the phone, so files and logs get a date.
- **R3-8, status and settings page.** On the hub's screen: storage used, free memory, the last crash record, brightness, idle times, the hotspot's name and password.

Proposed by Claude, not asked for by the owner: R3-1a (the admin, which follows from the owner's answer on uploads), R3-6 (offline reader), R3-7 (time from a phone) and R3-8 (status and settings page).

## Stage 4: later

Names only, in a likely order.

- Join an existing Wi-Fi network.
- Update over the air.
- The hub fetches files from the internet.
- BLE link to a phone.
- Battery: a battery and charging part, sleep with the radio on.
- Installable apps, after the app model is decided.
- Signed images and secure boot, after a second board exists.
- The serial link to another board, over `crates/hub-link` (the serial line protocol; `p4-hub/base/src/link.rs` uses it today). BUG-4 (light sleep refused after `OK SLEEP`) blocks it. The two-board hub idea that would use it moves with the LoRa Hub (owner, 2026-12-18).
- A second board, or board version V2.0.

## Questions for the owner before stage 3

- Admin over the network, or at the hub's screen only? Over WPA2 and plain HTTP, any guest who knows the hotspot password can likely read another phone's traffic, so an admin password or cookie sent that way can be stolen. The 2026-12-16 decision on encryption assumed the hotspot's password covers this. A WPA3 hotspot (esp-hosted 2.12.3 passes the settings to the C6; not tested) stops a guest who only listens, but not one who changes the page in transit or runs a second hotspot with the same password.
- Which files does the hub offer first? TBD, Brandon to fill.
- Does the admin password stay the same until the admin asks for a new one, or does the screen show a new one each time?
- Decisions of the two-board hub roadmap ([`../lora-hub/two-board-hub/two-board-hub-roadmap.md`](../lora-hub/two-board-hub/two-board-hub-roadmap.md)) that touch this project: PD-10 (app model), PD-13 (serial protocol between the boards, content part) and PD-9 (clock source).

## Risks that shape the order

From the risk list of the P4 hub one-pager of 2026-12-16 (`local/p4-hub-one-pager/`, git-ignored, on this Mac only):

- Scope spread: stage 3 has one first app, the reader, and one way in, the hotspot.
- Text speed has no cheap fix: R1-4 (two cheap text speed trials) ran its kerning cache trial before the reader is designed, and it gave no gain; the second trial moved to later render tuning work.
- The radio link is unproved beyond 20 seconds: R2-5 (radio soak and memory budget) runs before any hub feature.
- Internal RAM: R1-3 (memory with every page and both radios) and R2-5 (radio soak and memory budget) give the budget before the web server is added.
