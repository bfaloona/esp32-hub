# Scope analysis

Date: 2026-12-13. Analysis, not a decision.

Update 2026-12-14, for the owner's statements of 2026-12-13. The text below is not changed. The owner answered ND-1: "client type" in the direction means a mesh role (companion, repeater, bridge), not the stock C++ code base **[O]**. A Rust port of MeshCore is thus allowed (W-3), and the hub's own parser on the device stays on hold. ARD-1 (is the hotspot always on), PCD-1 (one board or two) and PCD-3 (the language of the hub layer) stay open. The owner chose a path that does not wait for them: [`docs/lora-hub/lora-hub-tracker.md`](../../lora-hub/lora-hub-tracker.md). One of the tests in CHK-7 is done and one is in that path: TST-3 ran with a flash (BRD-12 in `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`), and TST-6 is the path's first step. The lines "no project found" (PCD-1-a, and section 6) are out of date: see COR-6 in `research/lora-hub/RT-15-next-step-sketches.md`.

How each claim is marked:

- A repo fact has a path, and a line where one line carries it.
- **[O]** is the owner's intent or statement. No repo file holds it unless a path follows.
- **[I]** is an inference of this analysis.

Short names for files: "RT-13" is `research/lora-hub/RT-13-poc-starting-constraints.md`, "RT-12" is `research/lora-hub/RT-12-meshcore-deployment-models.md`, and "the brief" is `research/lora-hub/RT-12-meshcore-path-decision-brief.md`. "RT-14" is `research/lora-hub/RT-14-cortex-m-core-and-rust.md`.

## 1. Summary

- The repo is a proof of concept for one hub. The page logic and a Mac simulator are built in Rust. The firmware is a stub, and nothing has run on a board (`README.md:10`).
- The docs describe one product with two boards. The owner's intent is a platform of parts that other projects can adopt **[O]**. No tracked file states that intent.
- The owner's direction of 2026-12-13 puts stock MeshCore code on the mesh side. RT-13 reads it as one board, one C++ image and the end of most Rust code. The direction does not require that reading (CHK-1).
- RT-13's 16 items: 4 hold, 9 hold with a condition, 3 are weak, none is contradicted. The 3 weak items are the ones that retire the Rust code: PC-5 (upstream's build), PCD-1-a (one board) and PCD-3-a (port the pages to C++).
- RT-14: an nRF52 node listens at about 5 to 8 mA, not at microamps. The gain is real only while the hotspot is off. An nRF52 core also needs a second chip for the hotspot.
- The three conflicts that matter most: a hotspot that is always reachable against a low-power core (TEN-9); the wish for Rust against a mesh field that is C++ (TEN-8, with TEN-2 and TEN-7); one repo now against parts for others (TEN-1).
- First decisions, in order: ND-1 (what "client type" means in the direction), ARD-1 (is the hotspot always on), then PCD-1 (one board or two), then PCD-3 (the language of the hub layer).
- About one day of tests on the M2 informs the last three (CHK-7): a stock build on the board with its current measured (TST-1), the memory check on a flashed board (TST-3), and the simulator fed by a stock node (TST-6).

## 2. Scope: the repo docs and the owner's intent

| Topic | What the repo docs say | The owner's intent **[O]** | Difference |
|---|---|---|---|
| What it is | "Firmware in Rust for a small Wi-Fi hub that works with no internet" (`README.md:6`): one product | A flexible platform that other projects can adopt | No tracked file has the platform intent. |
| Maturity | A proof of concept; the firmware "has not run on one yet" (`README.md:10`) | New, and mostly theory | Same. The repo has 3,430 lines of Rust and shell, and 17 files in `research/`. |
| Ambition | PH-1 and PH-2 come from the repo. PH-3 to PH-9 are marked proposed (`docs/lora-hub/two-board-hub/two-board-hub-roadmap.md:16`) | Something ambitious | The docs plan one unit up to a field test. They plan nothing beyond one unit. |
| Shape | One repo, one hub with two boards (`README.md:8`) | Several repos that interoperate or stack, later. A POC in one repo for now. | Same for now. The docs have no later shape. |
| What others adopt | Nothing | Not known. It must come from an architecture process and from community need. One firm view: parts that others can take are more useful than one large fixed solution. | Section 11 is a plan to find out. |
| The mesh side | The direction is on record: run an existing client type and add features on top (`research/topics.md:30`, RT-13:5). `README.md` and `docs/lora-hub/two-board-hub/two-board-hub-architecture.md:69` describe the hub's own receive path as built, and each has a note on the direction since 2026-12-13. | No new client type. Custom firmware is acceptable. A one-off design is not, where available software does the job. | The record adds "stock companion code" and "C-1" (CHK-1). |
| Rust | A fact of the product: "Firmware in Rust" (`README.md:6`) | A motive and a judgment, not a requirement | The docs treat Rust as fixed. RT-13 treats it as free to drop. Neither weighs it (CHK-8). |

## 3. Parts

States: built (code runs on a computer), stub (a placeholder in code), planned (in a phase or a research file), intent only (the owner's statement).

| Part | State | Depends on |
|---|---|---|
| `hub-logic`: MeshCore packet parser (`crates/hub-logic/src/meshcore.rs`) | Built. It retires under the direction (PC-1). | Nothing |
| `hub-logic`: message store, pages, board model, events, text filter | Built, with tests | Nothing. It builds with no `std` (`justfile`, recipe `no-std`). |
| `hub-sim`: the Mac simulator (`crates/hub-sim/`) | Built | `hub-logic` |
| Fuzz target, `just ci`, the CI workflow | Built | `hub-logic`, `hub-sim` |
| `firmware`: core board image (`firmware/src/bin/main.rs`) | Stub: radio, hotspot, OLED and battery (`docs/lora-hub/two-board-hub/two-board-hub-architecture.md:69-72`). Not flashed. | `hub-logic`, `esp-hal`, the M2 in hand |
| Stock MeshCore companion on the M2 | Planned (TST-1; `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`, NS-15) | The M2 in hand |
| The hub layer on top of a stock node | Planned. Its chip, language and repo are open (PCD-1 to PCD-3). | The companion protocol |
| Posting from phones (CF-3) | Planned (PH-4) | The rule of no transmit lifted; PD-11 |
| OLED menu on the FUNCTION button | Planned and decided (the RT-10 control scheme); reopened by PCD-4 | Who owns the OLED |
| Survival content in two tiers (SC-1c) | Stub pages now; real content planned (PH-6) | SC-3, SC-5, SC-7; the flash budget |
| Localization | The text filter is built (TR-1). The rest is planned (L10N-1 to L10N-12). | L10N-1; the hub layer's language |
| Display board firmware and GUI | Planned (PH-2) | PD-1, PD-2 |
| Link between the boards, and power switching (RT-2) | Planned | PD-13 |
| Power hardware (PWR-3) | Planned; the design is decided | PD-3; measured currents |
| Enclosure, field test | Planned as stubs (PH-8, PH-9) | Requirements not written |
| A low-power core on a Cortex-M chip | Intent only; researched in RT-14 | ARD-1, ARD-2 |
| Parts that other projects adopt; several repos | Intent only **[O]** | Sections 10 and 11 |

```mermaid
flowchart TB
    phone["Phone browser, no app"]
    mesh["MeshCore radio network"]
    subgraph core["Core board"]
        node["Mesh node: stock MeshCore companion - PLANNED"]
        proto["Companion protocol: the proposed boundary"]
        layer["Hub layer: hotspot, pages, store - STUB in firmware"]
        logic["hub-logic crate - BUILT"]
    end
    sim["hub-sim, the Mac simulator - BUILT"]
    disp["Display board: touchscreen, SD content - PLANNED"]
    power["Power: PWR-3 pack and charger - PLANNED"]
    lowp["Low-power core on a second chip - INTENT ONLY"]
    mesh --- node
    node --- proto
    proto --- layer
    layer --> logic
    sim --> logic
    phone -- "Wi-Fi hotspot" --> layer
    phone -. "on a Mac" .-> sim
    layer -- "serial link, RT-2" --- disp
    power --> core
    power --> disp
    lowp -. "would hold the mesh node" .-> node
```

## 4. The four focus areas

This analysis did no web research for this section. Open questions are in section 12.

| Area | What the research settled | What it left open | What it means for the platform intent **[I]** |
|---|---|---|---|
| Rust localization crates | Build tests for the hub's targets: the `unicode-*` crates build with no `std`; `fluent`, `rust-i18n` and `gettext` fail (`research/lora-hub/two-board-hub/RT-11-localization.md:178-205`). Recommended: `.po` files compiled to a plain Rust table, about 2 to 4 KB for each language against 32 to 58 KB for ICU4X parts (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:61`). | L10N-6 is not decided. Trimmed ICU4X data was not measured (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:34`). | A string table in `hub-logic` is a part that another Rust project could take. Each figure is from a Rust build and changes if the hub layer is C++ (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:489`). |
| Localization on small devices | Measured: about 3 KB for each Latin, Cyrillic or Greek OLED font (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:357`). A full guide set is 200 KB of English text (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:82`) and 536 to 2,321 KB in 3 to 5 languages (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:497`). | L10N-1, L10N-8, L10N-9, L10N-10, L10N-12. The repo sets no partition table (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:497`). | The flash budget is a fact of each board. A platform needs it as a setting of the content build, not one fixed number. |
| MeshCore and text in other languages | Protocol strings are UTF-8. The channel path has no UTF-8 check. The stock OLED draws non-ASCII text as blocks (`research/lora-hub/two-board-hub/RT-11-localization.md:119-121`). No client read has a control or look-alike filter (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:27`). The hub's filter is built (`crates/hub-logic/src/text.rs`). | How the MeshCore phone app is translated (`research/lora-hub/two-board-hub/RT-11-localization.md:124`). Right-to-left behavior in the phone apps (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:562`). L10N-2 to L10N-5. | Each design needs the filter, and the clients read do not have one. It is a small part that others could use. |
| MeshCore node roles | The roles are companion, repeater and room server (RT-12:22-35). The hub fits the companion role. The owner's direction rules out a new role. | MC-2 to MC-5; PD-12 (repeater); the state of room server code in the Rust ports (RT-12:73). | On the mesh side, the stock roles are the units that others already adopt. The hub's own contribution is the layer on top. |

## 5. A core on a Cortex-M chip, and Rust

The full file is [`research/lora-hub/RT-14-cortex-m-core-and-rust.md`](../../../research/lora-hub/RT-14-cortex-m-core-and-rust.md). It has each figure with its source, date and how it was read. Nothing in it was measured here.

- **Rust share.** In the Eclipse 2025 survey, 7% of respondents use Rust on constrained devices, against 59% for C and 42% for C++. MeshCore, Meshtastic and the radio library have no Rust. Five Rust ports of MeshCore exist.
- **Crates.** Espressif maintains `esp-hal` (1.3.0), and its basic drivers are stable. Its Wi-Fi and Bluetooth crate is not. The Cortex-M crates are community work below version 1.0.
- **The gain.** Stock MeshCore on an nRF52 listens at about 5 mA as a repeater and about 8 mA as a Bluetooth companion (figures from pull requests). The radio's receive current of 4.6 mA is the floor on each chip. An ESP32-S3 draws about 10.5 mA as a repeater with power saving, and about 113 to 136 mA with Bluetooth or the M2's default state.
- **Two figures checked.** The M1's 5.8 µA is correct as a datasheet sleep current, with no listening. Its 320 µA was misread: it is a shutdown current from an open pull request.
- **Run time, as estimates.** 136 mA gives about 73 hours on 10,000 mAh. A node at 8.2 mA with a hotspot on for one hour each day gives about 30 days.
- **Wi-Fi.** The nRF52 has no Wi-Fi, and an iPhone browser has no Bluetooth access. So a core on an nRF52 is two chips, with a hotspot that is off most of the time. A person then presses a button or waits for a window. "Standby" becomes the normal state, and "core board" becomes two parts.
- **A weaker case for a second chip.** The ESP32-S3 has a light sleep of 240 µA. The M2 alone with its hotspot off could come near the same floor, but no code found does it.
- **"Wrap the C drivers with Rust".** The code is C++ on the Arduino core, and it expects to own the chip. Four forms: Rust as a library inside the C++ image (W-1, small examples exist); Rust as the host of the C++ (W-2, no example); Rust all the way (W-3, fails the direction as recorded); no wrapping, with a stock node and Rust on a second chip (W-4). W-4 keeps the simulator and `just ci` as they are.
- **A finding for W-4.** Upstream has no wired serial companion build for an nRF52. The link is USB, Bluetooth, or a wire with one small change to stock code.
- **Chips and boards.** Upstream has 42 nRF52 variants, 45 for ESP32 chips, 6 for STM32, 4 for RP2040, and none for nRF54 or RP2350. RT-14 lists eight nRF52 boards with an SX1262 and the prices found. It recommends no chip and no purchase.
- **Effect on other decisions.** If the owner chooses an nRF52 node, PCD-1 reverses: two chips become the design. If the M2 alone turns its hotspot off, PCD-1 does not change. Each form reopens RT-1 (the decision that the core board hosts the hotspot). The chosen power manager turns its output off under about 60 mA, and a low-power core is under that.
- **Decisions.** ARD-1: is very low power a core offering? ARD-2: one chip or two? ARD-3: where does Rust run? ARD-3 is the same question as PCD-3.

## 6. RT-13 challenged

RT-13 is advice from 2026-12-13. Nothing in it is decided, and nothing in it was built or run (RT-13:9, RT-13:225).

### 6.1 Two constraint lists

This analysis wrote its own list (MY-n) before it read RT-13. The list was not blind: `research/topics.md:30-31` and `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md` (NS-15, NS-16) state RT-13's main recommendation, and they come earlier in the reading order.

| ID | Constraint of this analysis | RT-13 | Difference |
|---|---|---|---|
| MY-1 | One repo while the idea is unproven **[O]** | PCD-2: a fork of upstream holds the firmware, and this repo keeps research and docs (RT-13:184) | RT-13 splits the project in two repositories at the start. |
| MY-2 | On the air the hub is an existing client type (the companion) **[O]** | PC-1 | Same. |
| MY-3 | One documented boundary between the mesh node and the hub features: the companion protocol. Do not fix which chip, language or repo is on each side. | PC-3 sets the boundary. PC-5 and PCD-1-a then fix one chip, C++ and one image. | RT-13 sets the boundary and then closes most of what it allows (CHK-4). |
| MY-4 | What a phone sees must run on a computer with no board **[O]** | PC-9: host tests that write HTML files (RT-13:191) | RT-13 keeps tests and ends the live simulator (RT-13:165). |
| MY-5 | Phones need no app. How long the hotspot stays up is not fixed before a current is measured. | Hotspot on the M2, always on (PC-10) | RT-13 does not treat hotspot time as open. RT-14 does. |
| MY-6 | Measure on the board before a stack decision | PC-6: TST-3 first | Same aim. RT-13's test is a build, not a board measurement (CHK-7). |
| MY-7 | Rust is a priority to weigh for each part **[O]** | PC-5 rules out Rust in the firmware image | RT-13 does not weigh the owner's motive (CHK-8). |
| MY-8 | The hub writes only what no existing software has | Sections 1 and 3 | Same. |
| MY-9 | A fork needs a written gap and must stay able to merge | PC-2, PC-4 | Same. |
| MY-10 | The code that builds pages keeps the filters for mesh text | PC-7 | Same aim. RT-13 adds the closed protocol. This list did not have it. |
| MY-11 | Check each license against MIT before code links into one image | Named in section 2 (RT-13:104), no constraint | RT-13 has no license constraint and no license decision. |
| MY-12 | The POC must not close off a part that others could adopt **[O]** | None | RT-13 was not given the platform intent (RT-13:5). |
| None | | PC-8 region preset, PC-10 one proof first | This list did not have them. Both are sound. |

### 6.2 Verdicts

Verdicts: holds, holds with a condition, weak, contradicted.

| ID | Verdict | Strongest case for | Strongest case against | Evidence |
|---|---|---|---|---|
| PC-1 stock mesh code | Holds with a condition | It is the owner's direction, and stock code is what the mesh runs. The M2 has an upstream variant and build targets. Upstream changes fast, and stock code takes those changes for free. | "Changed only where the GAP list says" assumes a fork. Two chips meet the direction with no change to stock code. Condition: read it as "the mesh node runs stock code". | For: RT-13:5, RT-12:26, the brief:107. Against: RT-13:174. |
| PC-2 written gaps | Holds | The direction asks for a written gap before a fork. | Three of the four starting gaps cannot go upstream, so the list records a lasting difference. The direction asks for a fork that can send changes upstream. | For: RT-12:225. Against: RT-13:137-139, RT-13:86. |
| PC-3 protocol boundary | Holds with a condition | The protocol is published, has a version number, and three client libraries follow it. The boundary keeps one board and two boards open. | The in-process form stands on two internal classes with 4 commits and 1 commit, and open pull requests change them. One reader's "next message" removes the message for all readers. No repo file records a full read of the protocol document. Condition: prove the in-process form with a small build before any page work. | For: RT-13:74. Against: RT-13:77-78, RT-13:253, RT-12:282. |
| PC-4 new files, new targets | Holds with a condition | Merges stay cheap. | It applies only if a fork is chosen. The one upstream attempt at this feature touched 35 files. | For: RT-13:84. Against: RT-13:26, RT-13:140. |
| PC-5 upstream's build | Weak | One toolchain, and two commands for build and test. | The direction does not ask for it (CHK-1). RT-13's description of the frameworks is "general knowledge, not read". "No new license" compares with upstream, not with this MIT repo: the Arduino core is LGPL-2.1. It rules out Rust and does not weigh the owner's motive. | For: RT-13:122. Against: RT-13:249, RT-13:104, `README.md:69`. |
| PC-6 memory first | Holds with a condition | The Bluetooth build fills 93% of the app slot, and the free RAM is not known. The check is cheap. | The scheduled check is a build of a target that joins a network. It gives static RAM and flash only. It has no hotspot, no DNS server and no pages. Condition: use it to rule one board out, not in. | For: the brief:156, RT-13:123. Against: the brief:224, the brief:293. |
| PC-7 closed protocol, open pages | Holds | The hotspot is open, and the protocol has commands for a factory reset and key export. It applies to each design. | The claim that the stock TCP server would serve each phone on a hotspot is an inference, not a run. | RT-13:79, RT-13:124. |
| PC-8 region preset, no intended transmit | Holds with a condition | The compiled default is European. | "No intended transmit" is weaker than the owner's rule of no transmit: three transmit paths stay, and stock code has no receive-only build. Condition: the owner accepts the three paths, or each gets a GAP row. | For: `research/lora-hub/RT-4-meshcore-rust-reuse.md:88`. Against: RT-13:100, RT-13:125. |
| PC-9 host tests | Holds with a condition | Tests on a computer with synthetic data match upstream's pattern and decision PD-6. | "Plain C++" is PC-5 again. Upstream's host tests cover helpers only, with no simulator and no fuzz target. The repo's Rust tests already meet the aim. Condition: the tests use the language of the hub layer, whichever it is. | For: RT-13:91. Against: RT-13:93, `justfile`, recipe `ci`. |
| PC-10 one proof first | Holds with a condition | A small first proof with a stop rule. | The proof named (a phone on the M2's own hotspot) assumes one board. A stock build that hears the public channel on the M2 is a first proof that each design needs. Condition: start with that proof (TST-1). | For: RT-13:127. Against: the brief:222. |
| PCD-1-a one board, two as the fallback | Weak | It matches the recorded picture of the owner, it has fewer parts (PR-6), and PC-3 keeps a fallback. | The memory fit is not checked. No project found does this on one board, and upstream did not merge the nearest attempt. The fallback is not neutral: a one-board start writes the hub layer in C++, and the brief rates a later move from C++ to a Rust path as large. | For: RT-12:225, `research/lora-hub/two-board-hub/RT-9-power-design.md:20`. Against: RT-13:13, RT-13:225, the brief:199. |
| PCD-2-c local clone, then a fork | Holds with a condition | A fork is the normal route to upstream pull requests. | It applies only under PCD-1-a. The library form, which needs no fork, was not tried. | RT-13:185, RT-13:228. |
| PCD-3-a port the pages to C++ | Weak | One language in the image. | It ends the live simulator, which the owner asked for as a first-class path **[O]**. Its claim to be "the one option with no snowflake part" fails CHK-3. The option list leaves out a Rust hub layer on its own chip (CHK-4). | For: RT-13:194. Against: RT-13:165, RT-13:192. |
| PCD-4-a stock OLED pages | Holds with a condition | No change to upstream screen code. | It reopens the decided menu (the RT-10 control scheme). The advert page transmits on a button press. Stock code draws non-ASCII text as blocks. Condition: the owner reopens that scheme. | `research/lora-hub/RT-10-button-controls.md:2`, RT-13:201, `research/lora-hub/two-board-hub/RT-11-localization.md:121`. |
| PCD-5-a no adverts, no direct messages on pages | Holds | Many strangers share one identity, and no path solves that. It costs nothing now. | Stock code acknowledges a direct message from a known contact by itself. | The brief:67, RT-13:100. |
| PCD-6-a read only in the POC | Holds | It is the standing rule of no transmit. | The clock problem and the FCC bandwidth question wait behind it. The rule text was not read. | RT-13:219, RT-13:233. |

### 6.3 Evidence grades

Grades, best first: built or measured, read in code, read in a README or a document, a search summary, an inference.

| Main claim in RT-13 | Grade | What stands on it |
|---|---|---|
| The repo's line counts and parts (RT-13:153-163) | Read in code | Section 4 of RT-13 |
| The M2 has an upstream variant and companion targets (RT-13:63) | Read in code | PC-1 |
| A hub layer can register as one more interface (RT-13:76) | Read in code, not built | PC-3 in-process form, PC-4, GAP-4 |
| Upstream's contribution rules and merge rates (RT-13:85) | Read in a document, in full | PC-2, PC-4 |
| TastyPiece works with MeshCore on hardware (RT-13:23) | Read in a README; the author's own claim | "Read first" and reuse of XP-1 |
| Pull request #2623 and what it adds (RT-13:26) | Read in a description | GAP-2, the reading that upstream will not take the feature |
| Licenses (RT-13:104) | An API field only (RT-13:259) | No constraint; PC-5's "no new license" |
| The three frameworks and which is normal (RT-13:57) | General knowledge, not read (RT-13:249) | PC-5, PCD-3-a |
| The hub fits on one M2 (RT-13:176) | Inference; not verified (RT-13:225) | PCD-1-a |
| The two one-board options differ little in power (RT-13:111) | Inference | PCD-1-a |
| The FCC bandwidth rule (RT-13:98) | An issue's first text and part of an article; the rule was not opened (RT-13:258) | PCD-6 |

The recommendations that stand on an inference or on general knowledge that was not read: PCD-1-a (one board), PCD-3-a (port to C++), and PC-5 (upstream's build). They are also the three that retire the Rust code.

### 6.4 The checks

**CHK-1: does the direction require PC-1 and PC-5?** PC-1 in part. PC-5 no.

- The direction has three tracked records: RT-13:5, RT-12:225 and `research/topics.md:30`. The words "stock MeshCore companion code" and "which is C-1" are the recorder's reading. A record outside git has "an existing client type (stock firmware)" and first read the direction as the two-chip form **[O]**.
- "Client type" can mean a role (RT-12:22-35 lists roles) or a code base. As a role, a Rust port of the companion is an existing type. With "stock firmware", it is not. Both readings rule out the hub's own parser.
- "Adds its features on top" names a layer. It names no chip, image or language.
- "Custom firmware is acceptable" allows a custom hub layer. "Where available software does the job" limits the snowflake test to parts that existing software covers. No existing software serves pages for visitors on one board (RT-13:13), so the hub layer is custom in each design.
- Designs that meet the direction **[I]**:

| ID | Design | Stock code changed | Hub layer language |
|---|---|---|---|
| DSN-1 | One board: a fork of the stock companion with the hub layer in the same image (RT-13) | Yes, GAP-1 to GAP-4 | C++ |
| DSN-2 | Two chips: an unchanged stock companion on one, the hub layer on the other, joined by the companion protocol (RT-12 B-1; XP-1 does this in C++) | No | Free: Rust keeps `hub-logic` and the simulator |
| DSN-3 | One board: the stock image with `hub-logic` linked in as a Rust library (PCD-3-b) | Yes | Rust inside a C++ build |
| DSN-4 | A computer beside a stock node (PCD-1-c) | No | Free |

**CHK-2: RT-12's reasons and RT-13's reasons under the direction.**

| Reason | Still holds? |
|---|---|
| RT-12: the scope needs two protocol items, and no role supplies the hub's own parts (RT-12:207) | True as a fact. It no longer decides, because the owner chose reuse. |
| RT-12: C-1 gives up the simulator, the fuzz target and CI (RT-12:208) | Yes, as a cost. RT-13:165 agrees. |
| RT-12: PATH-B adds a board and a second processor that stays awake (RT-12:209) | Yes, as a cost, on an estimate (the brief:146). RT-14 changes the figures if the mesh chip is an nRF52. |
| RT-12: PATH-A keeps each later choice open (RT-12:210) | No. The direction rules PATH-A out. |
| The brief: PATH-A's largest risk is Rust radio and Wi-Fi drivers that have not run on the board (the brief:26) | Yes. It supports RT-13. |
| RT-13: the hub's parser, encoder and radio driver retire (RT-13:118) | Yes. The direction asks for it. |
| RT-13: the pages, the store and the simulator move to C++ (RT-13:157-159) | Not from the direction. It follows from PCD-1-a and PC-5, which are RT-13's own choices. |
| RT-13: the Rust ports are weeks old (RT-13:59) | Yes (the brief:187). |

**CHK-3: is the snowflake test applied the same way?** No.

- RT-13 draws six "snowflake lines", each on another option (RT-13:59, 64, 70, 80, 93, 112). It draws none on its own design.
- Its own design, by the same test:
  - A fork whose main feature upstream will not take (RT-13:86).
  - A layer on internal classes with 4 commits and 1 commit (RT-13:77), with the line drawn one step past them (RT-13:80).
  - A hotspot for visitors on the mesh board, which no project found has (RT-13:13).
  - A build with Bluetooth off and perhaps one large app slot with no update over Wi-Fi (RT-13:69, RT-13:123).
- By the same test, DSN-2 leaves the M2 on an unchanged stock build and uses the published interface, and an existing project already has that form (RT-13:174). Its one-off part is a Rust client for the protocol, which does not exist in `no_std` form (the brief:135).
- RT-13 prefers one board because it "matches the owner's picture" (RT-13:176), not because of the test.

**CHK-4: what the protocol boundary allows, and what it costs.**

- It allows, and RT-13 does not weigh:
  - A hub layer in a language other than C++.
  - A hub layer on another chip.
  - A mesh node on any of upstream's 97 board variants, with or without Wi-Fi (the brief:95).
  - A hub layer in its own repository.
  - A simulator fed with real frames from a stock node over USB (TST-6, the brief:227).
- RT-13 weighs one use: a later move from one board to two (RT-13:120).
- Costs:
  - The protocol expects one app (RT-13:35).
  - The message queue is in memory, 16 entries in the serial build (RT-12:30).
  - The client must set the node's clock (the brief:74).
  - The protocol version code went from 8 to 14 in ten months (the brief:106).
  - A second chip adds about a third to the current, as an estimate (the brief:146).
  - The stock code owns the OLED and the button (RT-12:171).

**CHK-5: what RT-13 changes without saying so.** RT-13 has no mention of RT-3, RT-5, RT-6, RT-7, RT-11, DEC-4 or any L10N or SC decision (a search of the file; "RT-10" and "RT-9" match as controls).

| Area | What changes under RT-13 | Said in RT-13? |
|---|---|---|
| Localization | L10N-6 and TR-8 recommend a Rust table in `hub-logic`. Each flash figure is a Rust build. The crates tested are Rust crates. L10N-12 notes that PATH-C changes each figure (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:293`, `:61`, `:25-34`, `:489`). The text filter TR-1 is Rust code that exists (`crates/hub-logic/src/text.rs`). | "Text filter: port" only (RT-13:157) |
| OLED text | Stock code owns the OLED and draws non-ASCII as blocks, so L10N-8 reopens (`research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:362`). | No |
| Display board stack | RT-3 recommends `esp-hal` because it is the "same stack as the core board" (`research/RT-3-rust-on-esp32-p4.md:192`). Under RT-13 the core board is Arduino C++, so that reason is gone and DEC-4 has new inputs. | No |
| Simulator | The live simulator ends. | Yes (RT-13:165, PCD-3) |
| Survival content tiers | SC-1c puts a text set in core board flash. The default app slot is 1.25 MB and the fork is estimated at 1.0 to 1.2 MB (the brief:160). One large slot gives room and ends updates over Wi-Fi (RT-13:69). | No |
| No dynamic memory after setup | RT-13 uses the rule to show that the feature cannot go upstream (RT-13:85-86). It does not weigh the other side: a web server that allocates for each request shares one heap with mesh code written for no allocation **[I]**. | In part |
| License | The Arduino core is LGPL-2.1 and links into each image (RT-13:104). This repo is MIT (`README.md:69`). RT-13 has no license constraint or decision. | In part |
| Decided menu, mesh identity | The RT-10 control scheme and MC-3 reopen. | Yes (PCD-4, PCD-5) |

**CHK-6: RT-13 and the platform intent.** RT-13 was written for one hub. Its text does not hold the platform intent (RT-13:5).

- Reading as a platform: PC-3 gives a boundary that others can build on. A fork inherits upstream's ESP32 variants (the brief:96). One companion fork has 107 stars (RT-13:25), so a fork can find users.
- Reading as one fixed solution: the hub is one image in a fork. Another project takes all of it or none. Upstream did not merge the nearest feature (RT-13:26). The one part with the shape of a reusable crate, `hub-logic`, retires (RT-13:157; RT-12:73 notes the same shape in another project).
- **[I]** PC-2, PC-3 and PC-7 serve the platform intent. PC-4, PC-5, PCD-1-a and PCD-3-a lead to one image.

**CHK-7: the cheapest tests.**

- Against RT-13: TST-3. As scheduled it is a build with no flash (`docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`, NS-15). It builds a target that joins a Wi-Fi network (RT-12:41), so it gives static RAM and flash for a different feature set. The brief says the heap figure needs a flash (the brief:224) and that a build gives static RAM only (the brief:293). A bad figure can rule one board out. A good figure cannot rule it in. The first real answer is step 3 of RT-13's own order (RT-13:146), after the fork and the hotspot code exist.
- Against a Rust hub layer: TST-6, half a day (the brief:227). It connects the simulator to a stock M2 over USB through a Rust client crate. If `hub-logic` cannot take its messages from companion frames, or the one-app queue blocks it, the Rust layer is wrong before any firmware work. It does not test Rust Wi-Fi on a chip.
- One test is not enough. TST-1 (a stock build hears the channel; a current baseline) serves each design. TST-3 with a flash can rule out DSN-1. TST-6 can rule out a Rust layer. **[I]** The three take about one day of work.

**CHK-8: the owner's reason for Rust.** The owner's judgment is that Rust is "a modern language with modern CI/CD tooling and growing support" **[O]**. RT-14 section 1 has the figures.

- It holds for tooling. `just ci` runs tests, a fuzz build and a no-`std` check on a computer (`justfile`, recipes `ci` and `no-std`). Upstream's tests on a computer cover helpers only (RT-13:93).
- It holds for growth. The embedded share in the Rust survey rose from 14.6% to 16.3% in one year, and Espressif ships a stable Rust crate for the M2's chip.
- One point against the tooling: the M2's chip needs Espressif's fork of the Rust compiler (`cargo +esp`, `research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:31`), not the standard toolchain.
- It does not hold for the mesh field. MeshCore, Meshtastic and the radio library have no Rust. In the Eclipse survey, 7% use Rust on constrained devices against 59% for C.
- It is thin where the hub needs it most. The Wi-Fi and Bluetooth crate for the ESP32 is not stable, and the Cortex-M crates are below version 1.0 with no vendor behind them.
- RT-13 weighs none of this. PC-5 rules Rust out of the image on a claim that it grades "general knowledge, not read" (RT-13:249).
- **[I]** The judgment supports Rust for the hub layer and its tests. It does not support Rust for the mesh node.

### 6.5 What survives

Survives:

- The mesh node runs stock MeshCore companion code. The hub's own parser, encoder and radio driver do not run on the device (PC-1).
- The upstream M2 variant replaces the pin map from desk research (RT-13:64).
- Each change to an upstream file has a written gap (PC-2).
- The companion protocol is the boundary between the mesh node and the hub layer (PC-3).
- Phones reach pages only, never protocol frames (PC-7).
- No adverts and no direct messages on pages in the POC (PCD-5-a). Read only in the POC (PCD-6-a).
- A stock build on the M2 comes first (TST-1), with the region preset as a build flag (PC-8).

Survives with a condition:

- The in-process form of PC-3: after a small build proves it.
- PC-4 and PCD-2: if the owner chooses a fork.
- PC-6: as a check that can rule one board out.
- PC-8: if the owner accepts the three transmit paths that stay.
- PC-9: host tests with synthetic data, in the language of the hub layer.
- PC-10: with TST-1 as the first proof.
- PCD-4-a: if the owner reopens the RT-10 control scheme.

Does not survive:

- PC-5 as a consequence of the direction.
- "The pages, the store and the simulator retire" as a consequence of the direction. It is a consequence of PCD-1-a.
- PCD-1-a as a recommendation before a measurement.
- PCD-3-a's claim to be the one option with no snowflake part.
- "TST-3 decides one board or two" (`docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`, NS-15).

### 6.6 Five claims in RT-13 to check at the source

This analysis did not check RT-13's sources on the web.

| ID | Claim | Why it matters | RT-13's own read |
|---|---|---|---|
| SRC-1 | TastyPiece works with a MeshCore node on hardware (RT-13:23) | It is the only example of the two-chip form with a captive portal. | The README and part of one file (RT-13:227) |
| SRC-2 | A hub layer can register as one more interface with no call into the mesh classes (RT-13:76) | PC-3's one-board form and PC-4 stand on it. | Code read, not built (RT-13:226) |
| SRC-3 | The M2 image sizes, and the free RAM with a hotspot on (the brief:156-163) | PCD-1 stands on it. | Release file sizes; RAM from another board's CI log |
| SRC-4 | The Arduino core is LGPL-2.1 and links into each image; the web server libraries' licenses (RT-13:104) | It sets what a release of the fork must carry, beside this MIT repo. | An API field; no license file opened (RT-13:259) |
| SRC-5 | The 500 kHz reading of FCC rule 15.247 (RT-13:98) | It decides if the hub may post on the US preset. | The rule page was not opened (RT-13:258) |

## 7. Priorities that support each other

Each row is an inference of this analysis.

| ID | Priorities | How they support each other |
|---|---|---|
| SUP-1 | Stock MeshCore code, the protocol boundary (PC-3), parts for others | One published boundary lets the mesh node stay stock and makes the hub layer a part that stands alone. |
| SUP-2 | The simulator, tests on a computer (PD-6, PC-9), TST-6 | The simulator already runs the page logic with synthetic data. TST-6 feeds it real frames from a stock node. |
| SUP-3 | A low-power core, Rust for the hub layer, an unchanged stock node | If the owner chooses an nRF52 node, a split in two chips serves the three at once (W-4 in RT-14). |
| SUP-4 | Two content tiers (SC-1c), content in core mode, small text | The text of a full guide set is 200 KB (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:82`), so a flash tier keeps content available when the display board is off. |
| SUP-5 | The text filter (TR-1), pages only for phones (PC-7) | Both keep data from the mesh away from a phone's browser. Each design needs both. |
| SUP-6 | `hub-logic` with no `std`, more than one chip family | One crate builds for the Mac, the ESP32-S3 and a Cortex-M target (`justfile`, recipe `no-std`). |
| SUP-7 | Measure first (PC-6), the power design, the repeater decision | One stock flash with a current reading (TST-1) serves PCD-1, ARD-1, PD-12 and PH-5. |

## 8. Priorities that conflict

| ID | One side | The other side | Evidence | What forces the choice, and when |
|---|---|---|---|---|
| TEN-9 | A hotspot that each phone can reach at any time (CF-2, RT-1) | A core that listens for weeks on one charge | `research/topics.md:19`, `:48`; RT-14 sections 2 and 3 | ARD-1. It can wait for one measured current (TST-1). It must come before the power hardware (PH-5) and before any nRF52 purchase. |
| TEN-4 | Multiple days in core mode on about 10,000 mAh (PR-1) | The hotspot on all the time | `research/lora-hub/two-board-hub/RT-9-power-design.md:15`, `:36`: about 73 hours at the maker's figure | The first measured current on the M2. If it is near 136 mA, PR-1 is met with no margin. |
| TEN-2 | The hub's own Rust MeshCore client (RT-12's recommendation) | Stock C++ code with a hub layer on top (the direction) | RT-12:205-212; RT-13:5 | The owner chose the second side for the mesh node. What stays open is the hub layer's language and chip (PCD-1, PCD-3). RT-12 and RT-13 disagree on what retires; that is an open decision. |
| TEN-8 | The wish for Rust **[O]** | A mesh field that is C and C++ | RT-14 section 1; RT-13:122 | PCD-3 and ARD-3, before any firmware work after TST-1. |
| TEN-7 | The live simulator, a first-class path for the owner **[O]** | A port of the pages to C++ (PCD-3-a) | RT-13:165; `README.md:10` | PCD-3. The simulator ends on the day the pages move to C++. |
| TEN-1 | One repo while the idea is unproven **[O]** | Several repos of parts that others adopt **[O]** | Need, by candidate. `hub-logic`: one other project has a crate of the same shape (RT-12:73); that shows the shape, not a need for this crate. Simulator: no evidence in the repo. Firmware: one companion fork has 107 stars (RT-13:25), and upstream did not merge the nearest feature (RT-13:26). Content format: two projects by one author use a similar guide format (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:27-28`). Two-chip form (mesh node and hub layer on separate chips): one project has it (RT-13:23). Two-board pattern (a core board that switches a display board): no evidence in the repo. | Nothing forces it before POC-1b and POC-2, with one exception: PCD-2 makes a fork, and a fork is a second repo at once. |
| TEN-3 | Fonts, translations and a content set in core board flash | A 4 MB flash that the firmware image shares | `research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:497`; the brief:156-163 | The partition table, a POC-1b task. Then L10N-12 and SC-1c. A fork with a hotspot may need one large app slot (RT-13:69). |
| TEN-5 | One Rust stack on both boards (`research/RT-3-rust-on-esp32-p4.md:192`) | The stack that works on the display board today: Wi-Fi through the second chip is not ready in `esp-hal` (`research/RT-3-rust-on-esp32-p4.md:118`) | RT-3; `research/RT-6-gui-toolkit.md:97` (a GPL toolkit in an MIT repo) | PD-1 and PD-2, before POC-2. If the core board is C++ (RT-13), "the same stack" has no meaning. |
| TEN-6 | Two content tiers from one source folder (SC-1c) | Translation with human review for each page and each update | `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:105-106`; `research/lora-hub/two-board-hub/RT-11-localization-recommendations.md:412-438` | L10N-1 and L10N-10, at PH-6. Each language multiplies the bytes of the flash tier and the review work. |
| TEN-10 | The rule of no transmit | Stock code that transmits on three paths and has no receive-only build | RT-13:100, RT-13:125 | The first stock flash (TST-1). The owner accepts the three paths or asks for a change first. |
| TEN-11 | A fork that can send changes upstream (RT-12:225) | Three of four starting gaps cannot go upstream | RT-13:86, RT-13:137-139 | PCD-1 and PCD-2. It does not arise with an unchanged stock node. |
| TEN-12 | Fewer parts and less firmware (PR-6) | Two chips for the core, and three roles that stack | `research/lora-hub/two-board-hub/RT-9-power-design.md:20`; RT-14 section 7 | ARD-2 |
| TEN-13 | An MIT repo (`README.md:69`) | A fork image that links the LGPL-2.1 Arduino core (RT-13:104) | SRC-4 | Before the first release of a fork image. No decision ID covers it (ND-2). |
| TEN-14 | The decided OLED menu (the RT-10 control scheme) | Stock code owns the OLED and the button | `research/lora-hub/RT-10-button-controls.md:2`; RT-12:171 | PCD-4, with L10N-8 |
| TEN-15 | A core that draws 5 to 14 mA | A power manager that turns off under about 60 mA | `research/lora-hub/two-board-hub/RT-9-battery-options.md:20` | PD-3, after ARD-1 |

## 9. Decisions

Open decisions, in the order that the conflicts suggest. A new ID (ND-n) appears only where no existing ID covers the question. This section recommends no answer.

| Order | Decision | Why here | Waits for |
|---|---|---|---|
| 1 | Answered 2026-12-13: a role **[O]**. ND-1: does "client type" in the direction mean a role, or the stock code base? (CHK-1) | It sets which designs are allowed (W-3, DSN-1 to DSN-4) before PCD-1 to PCD-3. MC-1 records the direction and not this reading. | Nothing |
| 2 | ARD-1: is very low power a core offering, or does the hotspot stay on? It reopens RT-1. | TEN-9 and TEN-4. It decides if the hotspot may be off, which each low-power form needs. | TST-1 gives the first measured current. |
| 3 | PCD-1 with ARD-2: one board or two | TEN-11, TEN-12. RT-13 and RT-14 point in opposite directions. | ARD-1; the memory check with a flash (TST-3) |
| 4 | PCD-3 with ARD-3: the language of the hub layer, and what happens to the pages and the simulator | TEN-2, TEN-7, TEN-8. RT-12 and RT-13 disagree. | PCD-1; TST-6 |
| 5 | PCD-2: where the firmware lives | TEN-1. It applies only if PCD-1 chooses a fork. | PCD-1 |
| 6 | PCD-4 with the RT-10 control scheme and L10N-8: the OLED and the button | TEN-14 | PCD-1 |
| 7 | L10N-12 with the partition table: flash for fonts, translations and content | TEN-3 | PCD-1 (the image size) |
| 8 | PD-1 and PD-2 (DEC-4): the display board and its stack | TEN-5. PCD-3 changes the "same stack" reason. | The board version in hand; PCD-3 |
| 9 | PD-3: the power manager model, with a check of its low-load cutoff | TEN-15 | ARD-1; measured currents |
| 10 | L10N-1, L10N-10, SC-3, SC-5: languages, translated pages, sources and review | TEN-6 | PH-6 |
| 11 | PCD-5, PCD-6, MC-3, PD-11, PD-12: identity, posting, repeater | They can wait: the POC is read only. | PH-4 |
| 12 | ND-2: the license terms of a fork image beside this MIT repo | TEN-13 | PCD-1 chooses a fork |
| 13 | ND-3: write the platform intent in a tracked file, or keep the docs on one hub until the POC is proven | Section 2. Today the docs and the intent differ. | Nothing |

MC-2 (own protocol code or the `meshcore-rs` crate) loses its first meaning under the direction. It returns as "which code is the Rust protocol client" if PCD-3 keeps a Rust hub layer. This analysis does not change MC-4 (room server support) and MC-5 (a stock MeshCore build on the M2 as a hardware check).

## 10. Structure options

This section does not pick an option. "The Rust path" is DSN-2 or W-4: an unchanged stock node and a Rust hub layer. "The RT-13 path" is DSN-1: a fork with the hub layer in C++.

| | STR-1: change nothing until POC-1b and POC-2 are proven | STR-2: two repos, split at the protocol boundary | STR-3: a repo for each part |
|---|---|---|---|
| What each repo holds | One repo: `hub-logic`, the simulator, the firmware, research and docs | (1) The mesh node: stock upstream, or a fork with the GAP changes. (2) This repo: the hub layer, the simulator, research and docs. | The `hub-logic` crate; the simulator; firmware for each board; the content format and its build tool; research and docs |
| How they interoperate | Inside one Cargo workspace | The companion protocol, by its version number | Crate versions; the companion protocol; the content format; the serial link between the boards (RT-2) |
| What another project could adopt | The whole repo, or a file copied by hand | The hub layer beside its own stock node; or the fork | One part: the crate, the content tool, or one board's firmware |
| Cost to the POC now | None | Under the RT-13 path: a fork to keep merged. Under the Rust path: none, because the node takes a stock release. | High: versions, releases and CI for each repo, before any part is proven |
| Evidence that supports it | The owner's "a POC in one repo for now" **[O]**. No need is shown for any part (TEN-1). | PC-3 sets this boundary. One project has the two-chip form (RT-13:23). | The owner's firm view on parts **[O]**. One other project has a crate of the same shape as `hub-logic` (RT-12:73). No evidence of need for the other parts. |
| Under the Rust path | It works as it is. The node is a stock release, so no mesh firmware enters the repo. | The same as STR-1 in practice: the second repo is upstream itself. | Possible later. `hub-logic` is the first candidate. |
| Under the RT-13 path | It does not hold: PCD-2-c puts the firmware in a fork, and this repo keeps research and docs (RT-13:184). | It is what RT-13 proposes. The hub layer is in the fork, so this repo holds no code that runs. | Hard: the hub layer is C++ files inside a fork of upstream, and a fork is one unit. |
| Under a Cortex-M core (RT-14) | It works with W-4. | The boundary is also the line between the two chips. | The node, the hotspot part and the display board become three firmware parts. |

## 11. How to find out what others would adopt

A plan for later research. None of it is done.

1. **Name the candidates.** Write one page for each candidate part: what it does, its interface, and who could use it. The candidates today: the `hub-logic` crate, the text filter alone, the simulator, a Rust client for the companion protocol, the content format and its build tool, the two-chip form, the two-board pattern (a core board that switches a display board).
2. **Look for a stated need.** Search the issues, discussions and forums of MeshCore, Meshtastic and their forks for requests that match each candidate. Record the count, the dates and the links. Search the web for the last six months, and include small and new projects.
3. **Read what the closest projects reuse.** For the five projects in RT-13 and the two content projects in RT-5, list which outside code each one takes and which it writes again. A part that each project writes again is a candidate.
4. **Ask.** Draft a short question for the MeshCore community about the candidates. The owner decides if it is posted, where, and in whose name.
5. **Publish the smallest part and watch.** Release one small part with a version and a README. Set a review date. Count downloads, issues and forks on that date.
6. **Record each boundary as a decision.** For each boundary between parts, write who uses it. A boundary with no named user stays inside one repo.
7. **Set the signals in advance.** Before step 5, write which result would move a part to its own repo and which would not.

## 12. Gaps

| ID | Gap |
|---|---|
| UNK-1 | No tracked file holds the platform intent (section 2). |
| UNK-2 | Nothing is measured on a board: no current, no free RAM, no flash figure. The M2 is not yet in hand **[O]**. |
| UNK-3 | The free RAM of a stock companion with a hotspot on (SRC-3). PCD-1 stands on it. |
| UNK-4 | Community need for each candidate part. The repo has thin evidence for four, and none for the simulator or the two-board pattern (TEN-1). |
| UNK-5 | RT-13's sources were not checked at the source (SRC-1 to SRC-5). |
| UNK-6 | No repo file records a full read of the companion protocol document (RT-12:282). PC-3 and W-4 stand on it. |
| UNK-7 | How a second chip links to a stock nRF52 node: USB, Bluetooth, or a wire with a change to stock code (RT-14 section 4). Not tested. |
| UNK-8 | How long a hotspot takes to start, and what a person at the hub will accept (ARD-1). |
| UNK-9 | The power manager's behavior under a load of a few milliamps (TEN-15). |
| UNK-10 | The share of firmware projects in Rust. The figures found are shares of survey respondents (RT-14 section 1). |
| UNK-11 | The license terms of a fork image, and the licenses of the web server libraries (SRC-4). |
| UNK-12 | How the MeshCore phone app is translated, and right-to-left text in the phone apps (section 4). |
| UNK-13 | Trimmed ICU4X data was not measured, so the choice for more than about 5 languages has no figure (section 4). |
| UNK-14 | The display board version and chip revision (`research/topics.md:38`). PD-1 and PD-2 wait for it. |
| UNK-15 | Closed 2026-12-13: `README.md` and `docs/lora-hub/two-board-hub/two-board-hub-architecture.md` each have a note on the direction of 2026-12-13. Their diagrams still show the hub's own receive path. |
| UNK-16 | Closed 2026-12-13: `research/topics.md` has a row for RT-14. |
| UNK-17 | Limits of this analysis: its own constraint list was not blind (section 6.1); it did no web research outside RT-14; its verdicts are one reader's. |
