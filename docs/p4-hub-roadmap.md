# P4 hub firmware roadmap

Status: draft, 2026-12-16, for the owner's review. It covers PRJ-1 (the P4 hub firmware) only. [`two-board-hub-roadmap.md`](two-board-hub/two-board-hub-roadmap.md) is the roadmap of PRJ-3 (the two-board hub) and is not changed by this file.

The roadmap has no dates. The detail goes down from stage to stage: stage 1 lists steps and a check for each, stage 4 is a list of names. When a stage starts, its items get the detail that stage 1 has now.

## Decisions behind it (owner, 2026-12-16)

| Question | Answer |
|---|---|
| Power in normal use | Wall or USB power first. Battery work comes later. |
| The "connected" page | Both: the hub's screen shows how to join and who is connected, and a phone that joins gets a welcome page in its browser. |
| Files | Both directions: a phone downloads files from the hub and uploads files to it, and later the hub fetches files from the internet. |
| Wi-Fi role | The hub's own hotspot first. Joining an existing network comes later. |
| The hotspot's password | Secure from the start: the hotspot has a password from its first start. No open network and no password shared between devices. |
| Who may upload | The admin controls it. At first, only the admin uploads. |
| How the admin proves it | The admin gets the password from the hub's display. The hub makes the password and shows it on its screen, so the person at the screen is the admin. |
| Encryption between a phone and the hub | Plain HTTP for the first version. A hub with no internet cannot get a certificate that phones trust, so the hotspot's password is the cover for what phones send, the admin password included. |
| Which files the hub offers first | TBD, Brandon to fill. |

## Stage 1: finish what is nearly done

Each item is built or measured in part. None needs a new design.

| ID | Item | What is left | Done when | Status |
|---|---|---|---|---|
| R1-1 | Board checks of the render baseline | Three deferred board steps: the review fixes in the frame test code, the normal build's first frame with one power test run, and the normal build flashed back | RT-20 (display firmware render and touch baseline) holds the results, and the board runs the normal build | Done 2026-12-16: results in RT-20 (display firmware render and touch baseline); the board runs the normal build |
| R1-2 | The owner's two bench checks | A finger wakes the dark screen. A phone sees the test hotspot and the BLE test name. | The results are in RT-17 (display board power) and RT-3 (Rust on the ESP32-P4) | Done 2026-12-16: the finger wake in RT-17 (display board power), both radio names seen on a phone in RT-3 (Rust on the ESP32-P4) |
| R1-3 | Memory with everything on | Internal RAM was measured with every page shown (180 KB free) and with both radios up (159 KB free), never both together | One run with every page and both radios: free internal RAM and the largest free block are on record | Done 2026-12-16: 68 KB free and a largest block of 31 KB with the default fonts (RT-3 (Rust on the ESP32-P4) section 8, and RT-20 (display firmware render and touch baseline)) |
| R1-4 | Two cheap text speed trials | A larger kerning cache (a setting). One timed trial of a second LVGL draw unit, which needs LVGL's OS mode: moved by the owner on 2026-12-16 to the later render tuning goal. | Each trial has its frame time beside the baseline, kept or reverted | Done 2026-12-16 for the kerning cache: no gain, reverted to 256 (RT-20 (display firmware render and touch baseline), trial K). The draw unit trial moved |
| R1-5 | Recovery's open items | A pause between resets, so a dead panel does not loop fast. A time limit on the touch controller's bus, for the wake from deep sleep that hung once in nine. | The fault tests for both pass on the board | Done 2026-12-16: `panel-dead`, `touch-hang` and `deep-loop` pass (RT-18 (display fault recovery)) |
| R1-6 | A long run | No run so far is longer than minutes | The normal build runs 24 hours with its idle cycle and a wake each hour, and the log shows no reset | |

### Hardware checks taken out of stage 1

Nice to have, or in need of a USB power meter. None blocks a later stage. Each is done when someone has the time or the meter.

| Check | Why it is not in stage 1 |
|---|---|
| Current in each power state (RT-17, display board power, "Measurements for the owner") | Needs a USB power meter in line with the supply. It matters for the battery work of stage 4. |
| The hold-all-pads trial for deep sleep | Its real proof is the current, so it needs the meter too. Deep sleep is a timed state that no stage 1 to 3 item uses. |
| The touch read period table with the new drag period | The setting stays at 33 ms in both outcomes that the first table allows. |
| A finger drag on the TrueType test page | The reader of R3-6 (offline reader) gets its own finger test. |
| A look at each script on the glass | The simulator screenshots show each script. Worth a minute when the all-scripts font set is next on the board. |

## Stage 2: core utility

What every hub feature needs. In this order, because each item uses the one before it.

| ID | Item | Scope | Open point |
|---|---|---|---|
| R2-1 | SD card | Read first, then write. A file listing. A card that is missing or damaged leaves a running board. | Which file system the internal `storage` partition gets, if any |
| R2-2 | Settings store | Named values that survive a reset: brightness, idle times, the hotspot's name and password, the admin's secret | Done 2026-12-17, branch `p4-hub/r2-2-settings-store`: in flash, in ESP-IDF's key-value store (RT-22, settings store on the display board). Open: RT-22 OPEN-1 to OPEN-5. |
| R2-3 | UI kit | The pages and views that apps share: a page frame, a list, a text view that lays its text out in parts, a message box. Built from the demo's working code. | How much of LVGL the kit hides. It is also the list of calls an installed app would get later. |
| R2-4 | Update from the SD card | The firmware reads a new image from the card, checks it, writes the second app slot and restarts. A failed start returns to the old slot. | Whether an image must be signed from the start |
| R2-5 | Radio soak and memory budget | Both radios up for 24 hours with pages shown. A written budget for internal RAM, and the moves to PSRAM that it needs. | Which allocations move to PSRAM, and what each costs in speed |
| R2-6 | Crash record | The reason for the last abnormal reset is kept in flash and shown on a status page | None |

R2-1 (SD card) is partly done (2026-12-17). Done: the storage service with read, list, safe write and missing-card handling, and its host tests. Board runs covered read and list, write, no card, a card with no file system, the radio, and the unmount before a deep sleep. The owner cut the rest from this run; RT-21 (SD card on the display board, `research/RT-21-display-sd-card.md`) lists it as OPEN-1 to OPEN-7.

## Stage 3: hub features

The first things a person uses. Less detail: each item gets its steps when stage 2 ends.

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
- Battery: a current measurement, a battery and charging part, sleep with the radio on.
- Installable apps, after the app model is decided (roadmap item PD-10, app model).
- Signed images and secure boot, after a second board exists.
- The link to a LoRa board.
- A second board, or board version V2.0.

## Questions for the owner before stage 3

- Which files does the hub offer first? TBD, Brandon to fill.
- Does the admin password stay the same until the admin asks for a new one, or does the screen show a new one each time?

## Risks that shape the order

From the one-pager's risk list of 2026-12-16:

- Scope spread: stage 3 has one first app, the reader, and one way in, the hotspot.
- Text speed has no cheap fix: R1-4 (two cheap text speed trials) runs before the reader is designed.
- The radio link is unproved beyond 20 seconds: R2-5 (radio soak and memory budget) runs before any hub feature.
- Internal RAM: R1-3 (memory with everything on) and R2-5 give the budget before the web server is added.
