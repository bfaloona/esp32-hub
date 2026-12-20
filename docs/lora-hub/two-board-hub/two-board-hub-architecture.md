# Architecture

> **Scope, 2026-12-15, updated 2026-12-18.** This document describes the two-board offline survival hub (PRJ-3 in [`projects.md`](../../projects.md)), an idea that moves to the `lora-hub` repo with the LoRa Hub. It does not cover the P4 hub firmware (PRJ-1). It stays as written until that move.

For the terms (core board, display board, core mode, expanded mode, standby), see [`research/topics.md`](../../../research/topics.md).

Each diagram marks the state of a part with a label and a line style:

| Label | Line style | Meaning |
|---|---|---|
| BUILT | Solid border | The code exists and the checks cover it. |
| STUB | Dashed border | The code has a placeholder. POC-1b fills it in on the core board. |
| PLANNED | Dotted border | No code yet. |

These markers show where this document is not complete:

- `TBD (Brandon to fill)`: a decision or a fact that has no source yet.
- `Needs the core board (POC-1b)`: a fact that only the hardware can give.

## The direction of 2026-12-13

This document shows the code as built. The simulator parses MeshCore packets with the hub's own Rust code; the core board reads them with the protocol crate of the Rust port meshcore-rs (`crates/hub-meshcore-rs`). The owner's direction of 2026-12-13 changes the mesh side. The hub does not create a new MeshCore client type. It runs an existing client type and adds its features on top (RT-12 in [`research/topics.md`](../../../research/topics.md)).

The owner answered the first question about that direction on 2026-12-13: "client type" means a mesh role (companion, repeater, bridge), not the stock C++ code base (ND-1 in [`docs/lora-hub/two-board-hub/two-board-hub-scope-analysis.md`](two-board-hub-scope-analysis.md)). A Rust port of MeshCore is thus allowed. The hub's own parser stays for the simulator and the tests. The work on the core board follows the four steps in [`docs/lora-hub/lora-hub-tracker.md`](../../lora-hub/lora-hub-tracker.md).

The diagrams below do not show a design for that direction, because its main parts are not decided:

| Open question | Decision | Where |
|---|---|---|
| Is the hotspot always on, or is very low power a core offering? | ARD-1 | [`research/lora-hub/RT-14-cortex-m-core-and-rust.md`](../../../research/lora-hub/RT-14-cortex-m-core-and-rust.md) |
| One board or two for the mesh node and the hub's code? | PCD-1, ARD-2 | [`research/lora-hub/RT-13-poc-starting-constraints.md`](../../../research/lora-hub/RT-13-poc-starting-constraints.md), RT-14 |
| Which language is the hub's own code in? | PCD-3, ARD-3 | RT-13, RT-14 |

RT-13 advises that stock MeshCore code replaces the `meshcore` parser, and that the page designs, the tests and the research stay. The scope analysis gives the order for these decisions. The LoRa Hub path does not wait for them: its last step puts a protocol crate from a Rust port in the place of the parser on the device.

## The hardware

The hub has two boards. The core board is always on. The display board is off most of the time, and the core board switches it on.

```mermaid
flowchart TB
    mesh["Other MeshCore nodes"]
    phones["Phones, in a browser"]

    subgraph core["Core board"]
        lora["SX1262 LoRa radio<br/>BUILT: receive and send<br/>(send not yet run on a board)"]
        s3["ESP32-S3 processor<br/>(Elecrow ThinkNode M2)<br/>runs the firmware<br/>BUILT: runs on the M2"]
        wifi["Wi-Fi hotspot<br/>BUILT: WPA2 by default"]
        oled["1.3 inch OLED<br/>STUB"]:::stub
        batt["Battery reading<br/>STUB"]:::stub
    end

    subgraph display["Display board"]
        p4["7 inch touchscreen, ESP32-P4<br/>apps, large content<br/>POC-2: test firmware exists"]:::planned
    end

    mesh <-- "LoRa" --> lora
    lora --> s3
    batt --> s3
    s3 --> oled
    s3 --> wifi
    wifi -- "Wi-Fi, HTTP" --> phones
    s3 -- "serial link, load switch<br/>PLANNED: display side coded" --> p4

    classDef stub stroke-dasharray: 6 4
    classDef planned stroke-dasharray: 2 3
```

| Part | State | Note |
|---|---|---|
| Processor | BUILT | The firmware runs on the ESP32-S3 of the ThinkNode M2. |
| LoRa radio | BUILT | `firmware/src/mesh.rs` runs meshcore-rs's companion as the mesh side, on the SX1262 driver from meshcore-rs in `firmware/src/sx1262.rs`. The driver sends and receives, and refuses any frequency outside 902 to 928 MHz. Sending is built and tested on the Mac, not yet on a board. This driver has not run on the M2 yet; the driver before it, from oxymesh, did. |
| Wi-Fi hotspot | BUILT, with a captive portal | `crates/ohs-embassy`: a WPA2 network with the hotspot password (LF-9) by default (open with `--no-default-features`), DHCP that names the hub as the DNS server, and the pages on port 80 through the web task in `firmware/src/web.rs`. The DNS answers every name with 192.168.4.1 (`ohs_core::dns`). The phones' check addresses and any other host name get a redirect to the start page, `/` (`ohs_core::captive`, called from `crates/hub-logic/src/pages.rs`). |
| OLED | STUB | `draw_screen`. |
| Battery reading | STUB | `battery_percent`. |
| Pin numbers for each part | Needs the core board (POC-1b) | Desk research gives each pin with a confidence level: [`research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`](../../../research/lora-hub/POC-1b-m2-pins-and-radio-preset.md). |
| Display board | Firmware exists in `p4-hub/` (a test screen, power states, and its side of the link); `just ci` runs the host tests of its base and does not build the firmware | POC-2. Research topics RT-3, RT-6 and RT-17. See [`p4-hub/README.md`](../../../p4-hub/README.md). |
| Serial link and power switch between the boards | Display board side: code exists (the protocol in `crates/hub-link`, the command handling in `p4-hub/base/src/link.rs`, behind the cargo feature `link`), tested on the host and by a self-test on the board. Core board side and the wiring: PLANNED | Research topic RT-2. The pattern is chosen (serial link and a load switch). The control commands (screen, brightness, sleep, wake, status) are in [`research/RT-17-display-board-power.md`](../../../research/RT-17-display-board-power.md). The content protocol is PD-13 (serial protocol between the boards): TBD (Brandon to fill). No second device was wired. |
| Battery and charger hardware | PLANNED | Design PWR-3 chosen 2026-12-12: an external solar power manager feeds both boards, and the M2 cell is the reserve. The model, (B) or (C), is open. Research topic RT-9, [`research/lora-hub/two-board-hub/RT-9-power-design.md`](../../../research/lora-hub/two-board-hub/RT-9-power-design.md) and [`research/lora-hub/two-board-hub/RT-9-battery-options.md`](../../../research/lora-hub/two-board-hub/RT-9-battery-options.md). |

## The software

One crate, `hub-logic`, holds everything the hub decides. Two programs use it: the simulator on a Mac (`hub-sim`) and the firmware on the core board (`firmware`). The two programs only move bytes and time into the `Hub` type and show what comes back.

```mermaid
flowchart TB
    subgraph sim["hub-sim (BUILT)"]
        traffic["traffic<br/>scripted fake packets"]
        http["ohs-std server<br/>on localhost"]
        term["terminal"]
    end

    subgraph logic["hub-logic (BUILT)"]
        hub["Hub<br/>on_packet, tick, handle,<br/>screen_lines, take_new_events"]
        meshcore["meshcore<br/>packet parsing, public channel key,<br/>radio settings"]
        store["store<br/>last 50 messages,<br/>32 nodes heard"]
        pages["pages<br/>router, HTML, stylesheet,<br/>survival info files"]
        board["board<br/>parts on or off, estimated current,<br/>mode"]
        events["events<br/>event log"]
        hub --> meshcore
        hub --> store
        hub --> pages
        hub --> board
        hub --> events
    end

    subgraph fw["firmware"]
        mainloop["main loop<br/>BUILT"]
        radio["bridge::run<br/>(companion frames)<br/>BUILT"]
        web["ohs_embassy::serve<br/>BUILT"]
        screen["draw_screen<br/>STUB"]:::stub
        battery["battery_percent<br/>STUB"]:::stub
        serial["serial port<br/>BUILT"]
    end

    traffic -- "on_packet" --> hub
    http -- "handle" --> hub
    hub -- "event lines, screen lines" --> term

    radio -- "on_heard (read by meshcore-rs)" --> hub
    web -- "handle" --> hub
    battery -- "set_battery_percent" --> hub
    hub -- "screen_lines" --> screen
    hub -- "event lines" --> serial
    mainloop -- "tick" --> hub

    classDef stub stroke-dasharray: 6 4
```

### What each program gives the hub

| Input or output | `Hub` method | Simulator | Firmware |
|---|---|---|---|
| A LoRa packet arrives | `on_packet(bytes)`, or `on_heard(size, hops, heard)` after another parser | Scripted fake packets on a timer (`traffic.rs`), or live packets from a stock node | the companion's raw packet push in `bridge::run`, read by `hub_meshcore_rs::heard`, then `on_heard` |
| Time passes | `tick(uptime_s)` | The Mac clock, one time each second | Embassy timer, one time each second |
| A phone asks for a page | `handle(request)` returns a response | `ohs_std::serve` on localhost | `ohs_embassy::serve`, with `ohs_core::exchange::read_request` |
| The battery level | `set_battery_percent(percent)` | A fixed fake value, 87 | `battery_percent` (STUB) |
| A part switches on or off | `switch_part(part, on)` | The form on the `/board` page | PLANNED: the firmware's power logic |
| Small-screen text | `screen_lines()` | Printed in the terminal and on `/debug` | `draw_screen` (STUB) |
| Teaching output | `take_new_events()` | Printed in the terminal | Written to the serial port |

### The modules of `hub-logic`

| Module | File | Content |
|---|---|---|
| `Hub` | `crates/hub-logic/src/lib.rs` | The one type that holds all state. Also builds the small-screen text. |
| `meshcore` | `crates/hub-logic/src/meshcore.rs` | Parses group text and advert packets from real MeshCore bytes. Holds the public channel key and the US radio settings. An encoder for the simulator is behind the `sim` feature. |
| `heard` | `crates/hub-logic/src/heard.rs` | What the hub heard in one packet: a message, a node, another packet type, or a dropped packet. Both parsers build these values with the same cleanup of names and texts. |
| `http` | `crates/ohs-core/src/http.rs` (`ohs_core::http`, re-exported here) | Reads the head of an HTTP request (method, path, body length) for the firmware's web server. |
| `store` | `crates/hub-logic/src/store.rs` | The last 50 public channel messages and up to 32 nodes heard. In memory: a restart clears it. |
| `pages` | `crates/hub-logic/src/pages.rs` | The page router and the HTML for each page. Plain HTML, one stylesheet, no JavaScript. |
| `board` | `crates/hub-logic/src/board.rs` | The board state model: parts, on or off, estimated current with a source, and the mode. |
| `events` | `crates/hub-logic/src/events.rs` | The event log: one short line for each event, with an area label. |

### Pages

| Path | Page | Core feature | Where |
|---|---|---|---|
| `/` | Landing page | CF-2 | Both programs |
| `/messages` | Public channel messages, newest first, read-only | CF-1, CF-3 | Both programs |
| `/info`, `/info/{name}` | Survival info index and placeholder pages | CF-4 | Both programs |
| `/status` | Battery, nodes heard, last message, uptime, mode | CF-5 | Both programs |
| `/debug` | State, recent events, small-screen text, radio settings, glossary | Teaching output | Both programs, when the teaching output is on. The firmware turns it on only when built with `--features teaching` (owner, 2026-12-13); otherwise phones do not see it. |
| `/board` | Board state panel with on and off forms | Learning tool | Simulator only |
| `/style.css` | The one stylesheet | | Both programs |

## From a radio packet to a page on a phone

The simulator runs this path with fake packets, or with live packets from a stock node. The core board runs it with packets from its own radio, read by `crates/hub-meshcore-rs` in place of the hub's parser.

```mermaid
sequenceDiagram
    participant N as MeshCore node
    participant R as Radio input<br/>(traffic in the simulator,<br/>the companion on the board)
    participant H as Hub
    participant M as meshcore
    participant S as store
    participant W as Web server<br/>(ohs-std in the simulator,<br/>ohs-embassy on the board)
    participant P as Phone browser

    N->>R: LoRa packet
    R->>H: on_packet(bytes)<br/>(on the board: on_heard, read by meshcore-rs)
    H->>M: parse(bytes, public channel key)
    M-->>H: group text: sender, text, hops
    H->>S: add_message
    S-->>H: kept, or a copy of a stored message
    Note over H: Logs a radio line and a store line.<br/>The small-screen text changes.

    P->>W: GET /messages
    W->>H: handle(request)
    H->>S: messages, newest first
    Note over H: pages builds the HTML and escapes<br/>all text from the mesh.
    H-->>W: response: 200, HTML
    W-->>P: the messages page
    Note over P: The page loads again every 5 seconds.
```

A packet that the hub does not keep ends at the parser. The hub logs why:

- The packet is cut short.
- The packet is longer than MeshCore allows.
- It is for a channel the hub has no key for.
- Its check code does not match.
- Its encrypted part has the wrong length.
- It is not a plain text message.
- It uses a packet format the hub does not know.

Other paths stop a packet:

- A packet of another payload type is logged as "not used by the hub" and ignored.
- A copy of a stored message stops at the store, with a log line.
- With the radio switched off on `/board`, the hub drops each packet and logs nothing.

## Not decided or not built

| Topic | State |
|---|---|
| Posting from the messages page (CF-3) | PLANNED. Decided 2026-12-12: a post goes out as `HubName: TypedName: text` ([`research/lora-hub/CF-3-post-names.md`](../../../research/lora-hub/CF-3-post-names.md)). Rate limit and channels: TBD (Brandon to fill). |
| The hub as a repeater for other mesh nodes | Client only for now (owner, 2026-12-12). Decide after POC-1b measures power. Research topic RT-4. |
| Wake the display board (CF-7) | PLANNED. POC-2. |
| Standby with real sleep and power control | PLANNED. The `board` module is the model for it. |
| Settings: which ones are essential, and which control changes each one | PLANNED. Decided 2026-12-12: the four settings (hotspot, radio, screen, wake the display board) go through a menu on the OLED, driven by the FUNCTION button. A page may switch the hotspot off after a confirm step that gives the menu steps to bring it back. Today no page on the core board switches a part: `/board` is in the simulator only. Research topic RT-10. |
| A clock (CF-5) | Needs the core board (POC-1b). The board has no time source; pages show times as "N min ago" from uptime. |
| Measured current for each part | Needs the core board (POC-1b). All figures are estimates from datasheets. |
| Storage that survives a restart | Not in POC-1b (PD-5 in the roadmap, decided 2026-12-13). The store stays in RAM. Storage that survives a restart waits for a later phase. |
| Offline content format and source (RT-5) | Two tiers from one source folder (SC-1c, owner, 2026-12-13): a text set in core board flash and a larger pack on the display board's SD card. Placeholder text stays until real content exists. Sources and format are open decisions SC-2 to SC-12 in [`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md`](../../../research/lora-hub/two-board-hub/RT-5-survival-content-integration.md). |
| Display board software (RT-3, RT-6, RT-7) | Started. POC-2: Rust `std` on ESP-IDF with LVGL 9.5 (PD-2, display board stack and GUI toolkit, decided 2026-12-15) runs a test screen on the board; see [`p4-hub/README.md`](../../../p4-hub/README.md). The app model is PD-10 (open). |

## More detail

- The design decisions for POC-1: [`docs/lora-hub/2026-12-12-poc-1-core-board-design.md`](../../lora-hub/2026-12-12-poc-1-core-board-design.md)
- The MeshCore packet format, key and test packets: [`research/lora-hub/RT-4-meshcore-rust-reuse.md`](../../../research/lora-hub/RT-4-meshcore-rust-reuse.md)
- How to build, test and change the code: [`docs/development.md`](../../development.md)
- Phases, next steps and pending decisions: [`docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`](two-board-hub-roadmap.md)
