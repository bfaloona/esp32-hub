# Plan: the LoRa Hub path

Date: 2026-12-14 (Pacific). The owner chose this path on 2026-12-13. The number of sessions is not known.

The path has four steps on one board, the ThinkNode M2 (the core board). The work happens in several repositories. The detail of each step is in [`research/lora-hub/RT-15-next-step-sketches.md`](../../research/lora-hub/RT-15-next-step-sketches.md) ("RT-15" below).

IDs in this file: MP-n (a step of the path), XR-n (a rule across the repositories), AP-n (an action that needs the owner's approval). EFF-n, SH-n, IMG-n, OWN-n and CHG-n come from RT-15. "The pins file" is [`research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`](../../research/lora-hub/POC-1b-m2-pins-and-radio-preset.md).

## The path

```mermaid
flowchart LR
    mp1["MP-1: the simulator takes live packets from the stock node"]
    mp2["MP-2: two existing forks on the M2"]
    mp3["MP-3: a Rust MeshCore port on the M2"]
    mp4["MP-4: the repo's Rust hub on the M2"]
    mp1 --> mp2 --> mp3 --> mp4
```

| ID | Step | RT-15 | Repository | Image on the board | New code |
|---|---|---|---|---|---|
| MP-1 | The Mac simulator takes live packets from the stock MeshCore node. | SH-6 | This repo | The stock Wi-Fi companion (IMG-1), no flash | Rust, in `crates/hub-sim` |
| MP-2 | Flash the two forks that serve a chat page from the M2, and report the results. | EFF-3 | Clones of the two forks; results in this repo | Each fork's M2 target (IMG-2) | None |
| MP-3 | Run the Rust MeshCore port oxymesh on the M2, then offer the board to that project. | EFF-4 | A fork of `tduh42/oxymesh` | The port with an M2 board file (IMG-5) | Rust, in the port |
| MP-4 | Run the repo's Rust hub on the M2, with a port's protocol crate in place of the hub's own parser. | EFF-2 | This repo | The repo's firmware (IMG-4) | Rust, in `firmware/` and `crates/hub-logic` |

The owner's reasons for the order are not recorded. What each step gives the next:

- MP-1 shows that the hub's pages work with live traffic before the board changes image.
- MP-2 answers "does available software do the job" for several readers on one M2, with no new code.
- MP-3 shows if a Rust port starts and receives on the M2. Its result also informs the choice of protocol crate for MP-4.

The owner's statement that opens MP-3 and MP-4: "client type" in the direction of 2026-12-13 means a mesh role (companion, repeater, bridge), not the stock C++ code base (owner, 2026-12-13). A Rust port of MeshCore is thus allowed.

## Rules across the repositories

| ID | Rule |
|---|---|
| XR-1 | A clone or a fork of another project lives in its own folder outside this repo. The first session that makes one writes its path in the handoff note. |
| XR-2 | This repo's handoff note is the one running note for the path. A session in another repository updates that note, and starts no second note. |
| XR-3 | The results of each step go into a file in this repo's `research/` folder. |
| XR-4 | Live frames, flash backups and Wi-Fi details stay outside git (PD-6 in the [roadmap](../two-board-hub/two-board-hub-roadmap.md)). A flash backup holds the node's private key. |
| XR-5 | The private data rules apply to each clone and each fork. A fixture or an example uses invented names. |
| XR-6 | Before the first push to a public fork, check that the commit author email is the GitHub noreply address. A parked branch of a public fork stays local. |
| XR-7 | Save the image on the board with its settings (SH-1) before each change away from an image worth keeping. |
| XR-8 | Each session ends with the handoff note updated: the step, the image on the board, the proof reached or the reason for a stop, and the next concrete step. |

Actions that need the owner's approval each time:

| ID | Action | Step |
|---|---|---|
| AP-1 | A test report to a fork's project, in the owner's name (CHG-5). | MP-2 |
| AP-2 | A public fork of oxymesh on the owner's account, and each push to it. | MP-3 |
| AP-3 | An issue or a pull request at the port that offers the M2 board. | MP-3 |
| AP-4 | The move of `firmware/` to the esp-hal 1.3.0 version set (OWN-1). Another session can own that folder. | MP-4 |

## MP-1: the simulator takes live packets from the stock node

Goal: the pages that run in the simulator show real mesh traffic. The stock companion pushes each raw packet that it hears to its client. A new node source in `crates/hub-sim` connects to the node over TCP port 5000 and gives each packet to `Hub::on_packet`. `crates/hub-logic` does not change.

| Field | Content |
|---|---|
| Repository | This repo: `crates/hub-sim`. The node source uses the client crate `meshcore-rs` 0.2.0 from `andrewdavidmackenzie/meshcore-rs`. This is not the archived port `cm4ker/meshcore-rs`. First check: which revision of the crate gives the raw packet push. RT-15 read its example `rf_packet_monitor` at commit `ef55714`, which is 143 commits after release 0.2.0. |
| Start conditions | The stock Wi-Fi companion is on the board and joined to a Wi-Fi network (true on 2026-12-13). The owner accepts that the phone app loses the node while the Mac holds it, because the node's TCP server holds one client (OWN-4, accepted by the owner on 2026-12-14). |
| Stopping point | A public channel message from the air shows on the simulator's `/messages` page. |
| Proof | A screenshot of the page, and the terminal line `[store ] kept message from`. `just ci` passes. |
| Stop rule (proposed) | The client crate does not connect, or it gives no raw packets, after one session. Record the reason and go to MP-2. |
| A session leaves | Commits in this repo. No live frame in a tracked file (XR-4): the tests use packets that the encoder builds. |
| Not part of this step | The later steps of EFF-6: channel message frames into the store, and a comparison with an existing web program. |
| Result, 2026-12-14 | Done. The owner sent a public channel message from a second radio. The simulator stored it and showed it on `/messages`, and the terminal printed `[store ] kept message from`. The proof is a saved copy of the page and the terminal log, not a screenshot. Both stay outside git (XR-4). First check: neither release 0.2.0 nor commit `ef55714` gives the raw packet. The crate gives the decoded header fields and the inner payload, so the node source builds the packet bytes again (`rebuild` in `crates/hub-sim/src/node.rs`). The live run shows this for a short public channel message, heard directly and with one hop. Unit tests cover the transport code and 2-byte path cases. |

## MP-2: two existing forks on the M2

Goal: find out if software that exists gives several readers on one M2. Two forks serve a chat page from the companion's own image, and each has an M2 target that its authors did not run. `Pietwars/DisAHRsterRadio-MeshCore` has an open network of the node's own for at most 4 phones, and each phone can send. `eastmesh/serenity` has a chat page behind a web password.

| Field | Content |
|---|---|
| Repository | A clone of each fork (XR-1). No change to either. The results go to this repo (XR-3). |
| Start conditions | SH-1 is done: the full 4 MB flash of the stock image is in a file outside git. The second MeshCore radio is on the US preset, to send a channel message. |
| Order | RT-15, EFF-3, steps 1 to 5: a second app on the stock image, both builds at the desk, the DisAHRsterRadio target on the board, then the serenity target. The stock room server (step 6) only if both forks fail. |
| Stopping point | Two phone browsers read the same new public channel message at one time from the M2's own network, on a fork's M2 target. |
| Proof | The RAM and flash lines of each build, a screenshot from each phone, and the free heap if the fork prints it. |
| Stop rule | Neither fork's image starts, fits and holds two browsers. The result is then "no available software gives several readers on one M2 today". |
| A session leaves | The results file. The SH-1 file, so that the stock image with its settings can come back. A draft of each test report (AP-1). |
| Not known | If a flash from the stock image to a fork keeps the node's settings and key pair. |
| Result, 2026-12-14 | Done with one fork. The serenity target served the same new public channel message to a phone browser and a Mac browser at one time, from the M2's own network. It kept the stock image's settings, name and contacts. The DisAHRsterRadio target served its page to two devices, but its radio was likely on a German 869 MHz profile and heard nothing. The owner has one phone, so the second browser was a Mac. The screenshots stay outside git (XR-4). The stock image is back on the board. Details: [`research/lora-hub/MP-2-two-forks-on-the-m2.md`](../../research/lora-hub/MP-2-two-forks-on-the-m2.md). No test report is sent (AP-1). |

## MP-3: a Rust MeshCore port on the M2

Goal: run `tduh42/oxymesh` on the M2, then offer the M2 board to that project. The port runs on the ThinkNode M5 today and has no M2 board. It locks esp-hal `~1.2.2`, and images on esp-hal 1.2.3 did not start on the M2 (BRD-11 in the pins file).

| Field | Content |
|---|---|
| Repository | A local clone of oxymesh first (XR-1). A public fork when a push is needed (AP-2, XR-6). |
| Start conditions | SH-1 is done for the image on the board. A Rust image in place of a MeshCore image can lose the node's settings and key pair. oxymesh keeps the key: it imports the stock node's key and name (result of 2026-12-14). Not shown: that the radio settings come from the import. |
| First step | Build the board test program on esp-hal 1.2.2 and on 1.1.2, and flash each. The program is in `local/m2-probe/` (git-ignored). The result says if the port needs a version move. This step can run before MP-2 ends, when the board is free. |
| Order | RT-15, EFF-4, steps 1 to 6. |
| Stopping point | The port's start-up line on the M2's serial port, then one received packet in the log on the US preset. |
| Proof | The two serial log lines. |
| Stop rule | The port does not build on the esp-hal 1.3.0 version set after a day, or the port's author declines the board. |
| A session leaves | Commits in the clone or the fork. The results file in this repo, with the esp-hal versions that start on the M2. The text of the issue (AP-3). |
| Result so far, 2026-12-14 | The first step is done. The board test program starts on esp-hal 1.2.2, 1.2.3 and 1.1.2 when the esp toolchain is version 1.97.0.0, the version that the port's CI pins. On toolchain 1.100.0.0 the 1.2.3 image does not start, and 1.2.2 does not link. So the port needs no version move, and the stop rule on the 1.3.0 version set does not apply. The port's default radio settings are the EU preset, and at its first start it likely imports the stock node's key and settings (read in source, not tested on the board). The first needs a patch in the clone, and the second needs the owner's decision, before a flash. Later on 2026-12-14, the stopping point was met: oxymesh starts on the M2 as a repeater with a new, local M2 board file, imports the stock node's key and name, receives mesh packets on the US preset, and a second radio decodes its advert. The stock image is back on the board. Open: the offer of the board file to the port (AP-2, AP-3). Details: [`research/lora-hub/MP-3-oxymesh-on-the-m2.md`](../../research/lora-hub/MP-3-oxymesh-on-the-m2.md). |

## MP-4: the repo's Rust hub on the M2

Goal: a phone on the M2's own hotspot opens `/messages` and reads a public channel message that the M2's radio heard. The firmware uses a protocol crate from a Rust port as a git dependency. The hub's own parser stays for the simulator and the tests, and does not run on the device.

| Field | Content |
|---|---|
| Repository | This repo: `firmware/` and `crates/hub-logic`. |
| Start conditions | (1) Met 2026-12-14: `firmware/` builds on esp-hal 1.2.2 with the esp toolchain 1.97.0.0 (OWN-1), and the unchanged firmware started on the M2. Wi-Fi for this set is `esp-radio` 1.0.0-beta.1. (2) The store takes "message heard" and "node heard" values, not the parser's types (SH-7). (3) A port's protocol crate passes a test on the Mac against the hub's test packets (TST-4 in the brief `research/lora-hub/RT-12-meshcore-path-decision-brief.md`). (4) The crate is chosen. The candidates are `ember-meshcore`, `mc-air` of oxymesh and `meshcore-wire` of FerrixCore. All are MIT, and none is on crates.io. |
| Desk work that can start early | Conditions 2 and 3 need no board. Condition 1 needs the board only for its last proof. |
| Order | RT-15, EFF-1 with EFF-2: SH-8, radio receive, the hotspot, the captive portal. |
| Stopping point | The goal above. |
| Proof | The serial line `[store ] kept message from` after the second radio sends, a screenshot of `/messages` on a phone that joined the M2's hotspot, and the free heap in the log. |
| Stop rule | The radio receive step or the hotspot step still fails after MP-1 and the pins file show that the board and the air are good (FLIP-2 in the brief). The alternatives are then the hub layer on a second chip (EFF-6) or in a fork of the stock companion (EFF-5). |
| A session leaves | Commits in this repo, with `just ci` passing. Current board figures in the pins file. |
| Decisions it forces | The hotspot password (PD-8 in the roadmap). |
| Result, 2026-12-15 | Stopping point met. Conditions 2 and 3 are met in `crates/hub-logic/src/heard.rs` and `crates/hub-mcair` (its tests give the same values as the hub's parser); condition 4: `mc-air` of oxymesh, the only candidate that had run on the M2. On the M2: an open hotspot with about 90 KB of heap free, the radio on the US preset (receive only, the driver has no transmit function), and a public channel message from a second node logged as `[store ] kept message from` and read on `/messages` by the owner's phone on the M2's hotspot. No screenshot was kept. The hotspot stays an open network (PD-8 default). Not built at that point: the captive portal, the screen, the battery reading. |
| Captive portal, 2026-12-15 | Built. The hub answers every DNS name with its own address, and DHCP names the hub as the DNS server. The check addresses of Apple, Android and Windows get a 302 redirect to `http://192.168.4.1/`. On the M2, an Android phone joined, the board logged `[web   ] probe /generate_204 redirected` and then `GET / -> 200`, and the owner saw the start page. Not tested: an iPhone. |
| Change, 2026-12-16 | The firmware now uses the port `cm4ker/meshcore-rs` (OWN-5). `crates/hub-meshcore-rs` reads packets with its `meshcore` crate, and `firmware/src/sx1262.rs` is its SX1262 driver with the TCXO at 3.3 V. They replace `mc-air` and the oxymesh driver. The build passes; the stopping point must be proved again on the M2 with the same serial line and a message on `/messages`. |
| Heltec V4, 2026-12-17 | The M2 did not show on USB with any cable or port, so the same firmware was built for a Heltec V4 (V4.3) with the `board-heltec-v4` feature: its pins, its TCXO at 1.8 V and its front-end module. On the Heltec, the radio listened on the US preset, a public channel message from a second node was logged as `[store ] kept message from`, and the owner's phone on the hotspot showed it on `/messages`. No screenshot was kept. This proves the meshcore-rs driver receives on a Heltec V4. The M2 (TCXO at 3.3 V, its own pins) is still to prove. |
| Change, 2026-12-17 (evening) | LF-7 (post from a phone) is built and tested on the Mac ([`lora-hub-lf-7-post-plan.md`](lora-hub-lf-7-post-plan.md), Tasks 1 to 13). meshcore-rs's companion loop now runs the radio, with transmit restored in `firmware/src/sx1262.rs` and a check that refuses any frequency outside 902 to 928 MHz. A bridge task feeds the pages from the companion and sends posts from `/post`. Nothing was flashed. The board proofs wait on the owner: Task 14 (Heltec V4) and Task 15 (M2, blocked on its USB port). |
| Heltec V4, LF-7, 2026-12-17 | Task 14 of [`lora-hub-lf-7-post-plan.md`](lora-hub-lf-7-post-plan.md): the LF-7 build was flashed to the Heltec V4 after a full backup. The hotspot opened, the front end started, and the radio heard local packets, but the companion's ready line read `Hub on 910524 kHz, SF 7, 62500 Hz, 10 dBm`, 1 kHz under the expected 910525. The proof stopped there by its own rule, before any post. The likely cause is rounding in the frequency the companion reports; not yet checked. Log: `local/lf-7-proof/serial-2026-12-17-lf7-start.log`. The Heltec still runs the hub firmware. |
| Change, 2026-12-17 (night) | LF-10 (messages kept over a restart) is built and tested on the Mac ([`lora-hub-lf-10-messages-kept-plan.md`](lora-hub-lf-10-messages-kept-plan.md), Tasks 1 to 4). The partition table gains a `hub` region at 0x380000 (512 KiB; its last sector is for LF-9, the hotspot password), and no other region moves, so the companion keeps its identity. Each kept message is one checksummed slot in a ring of flash sectors; a message restored at start shows "heard before the restart". Nothing was flashed. |
| Heltec V4, LF-10, 2026-12-17 | Task 5 of [`lora-hub-lf-10-messages-kept-plan.md`](lora-hub-lf-10-messages-kept-plan.md), with LF-7 Task 14's erase and ready-line check folded in at the owner's choice. After a backup, the build was flashed with the `meshcore`, `companion` and `hub` regions erased. The start logged `restored 0 messages from flash` and the companion's ready line (`910524 kHz`; it prints only after the US preset check passes). Messages from the owner's radio and from other nodes were kept; a reset restored 4, a 17 s power loss then a reset restored 5, and 15 resets in a row each restored 6, with no panic. The owner's phone showed the restored messages marked "heard before the restart". Not tested, paused by the owner: a write cut off on the board, and a repeater's late copy being skipped. Logs: `local/lf-10-proof/serial-2026-12-17-lf10-*.log`; screenshot `local/lf-10-proof/msg-before-restart.png`. The Heltec still runs the LF-10 hub build. |
| Change, 2026-12-17 (late night) | LF-11 (screen) and LF-12 (battery reading) are built and tested on the Mac ([`lora-hub-lf-11-12-screen-battery-plan.md`](lora-hub-lf-11-12-screen-battery-plan.md), Tasks 1 to 4). The OLED shows the hub's four status lines on both boards. The Heltec V4 reads its battery every 30 s, and the hub logs a change of two points or more; the M2 shows `Batt --`. Nothing was flashed. |
| Heltec V4, LF-11 and LF-12, 2026-12-17 | Task 5 of [`lora-hub-lf-11-12-screen-battery-plan.md`](lora-hub-lf-11-12-screen-battery-plan.md). After a backup, the build was flashed with no data region erased, so the start restored 25 kept messages. The log showed `OLED found (Ssd1306 at 0x3C)`, screen lines that followed the message count from 25 to 27 as the mesh delivered messages, and `battery 4068 mV (min 4047, max 4101), 92%` with a cell attached and charging. One screen write timed out right after the companion started. Not done, the owner was away from the board: reading the screen, a photo, a message from the owner's other radio, and a meter reading of the cell. Log: `local/lf-11-12-proof/serial-2026-12-17-lf1112-start.log`. The Heltec V4 still runs this build. |
| Fix, 2026-12-17 | The first LF-9 build panicked about 10 s after start: `memory allocation of 38016 bytes failed` in the companion's `allocate_contact_slot`. The companion had loaded 91 stored contacts into a list sized exactly for them, and the next new node doubled the list to 198 entries, one 38 KB block the heap did not have. The hub never reads that list, so at start it now turns the companion's auto-add off (`CMD_SET_OTHER_PARAMS` with manual add on, `CMD_SET_AUTOADD_CONFIG` 0). With the same 91 stored contacts the board then heard new adverts with no panic, and the companion still loaded 91 contacts at each of three starts over the next hour. Known limits (code review): the setting is sent only after the bridge's start-up commands, so on the first start of a build an advert in those 1 to 3 s can still add a contact (the companion saves the setting, so later starts are covered); and each advert from a node that is not a contact now reaches the bridge as a 148-byte frame, up to about 24 KB queued while the bridge is busy. LF-13 (a long run) logs the free heap every minute. |
| Heltec V4, LF-9, 2026-12-17 | LF-9 (hotspot password), [`lora-hub-lf-9-hotspot-password-plan.md`](lora-hub-lf-9-hotspot-password-plan.md). On the open build already on the board, the owner's phone opened the join page by itself. The `hotspot-password` build then started the hotspot with WPA2 and showed one password on the screen and the serial log. On the owner's phone a wrong password failed, the right one joined, the join page opened by itself and `/messages` loaded. The password stayed the same over a reset, and erasing its flash sector (`espflash erase-region 0x3FF000 0x1000`) gave a new one that replaced it. The kept messages and contacts stayed. |

## Not on the path

| Effort | State |
|---|---|
| EFF-1, the hub's own parser on the device | On hold. |
| EFF-5 and EFF-7, a fork of the stock companion with the hub layer in the image | Not on the path. EFF-5 is one alternative if MP-4 stops; EFF-6 is the other. |
| EFF-6 past its first proof, the hub layer on the Mac or on a second chip | Not on the path. MP-1 is its first proof. |
| EFF-8, a small change for upstream MeshCore | Not on the path. |

The closest existing projects, and how each differs from the hub, are in RT-15 section 3.

## Decisions that wait on the owner

| ID | Decision | Blocks |
|---|---|---|
| OWN-4 | Answered 2026-12-14: accepted. The phone app loses the node while the Mac holds it. | Nothing now. It blocked MP-1. |
| OWN-1 | Decided 2026-12-14: no move. `firmware/` stays on esp-hal 1.2.2 and builds with the esp toolchain 1.97.0.0, the set that oxymesh runs on the M2. The unchanged firmware started on the M2 with it. | Nothing now. It blocked MP-4, condition 1. |
| OWN-2 | What to send for the observed transmit: an advert or a test message on the public channel. | No step |
| OWN-3 | Is a USB power meter in hand? | No step |
| OWN-5 | Decided 2026-12-16: the LoRa Hub uses meshcore-rs (`cm4ker/meshcore-rs`), not oxymesh. That repository is archived on GitHub (read only since 2026-12-08), so the hub pins one commit and keeps its own copy of the radio driver. Changed 2026-12-17: the source is the owner's fork `bfaloona/meshcore-rs`, same commit. | Nothing now. |
