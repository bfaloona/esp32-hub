# Project Vision (offline hotspot crates, working name `ohs`)

Draft, 2026-12-19. The crates take a name of their own: see Settled questions.

## North star

Any ESP32 firmware starts an offline Wi-Fi hotspot that serves its own pages to the phones that join, with a few lines of setup, on bare-metal esp-hal or on ESP-IDF.

## Long-term goals

- **A library first.** Makers add crates to their own firmware. A flashable firmware base can come later.
- **A host-tested core.** A pure `no_std` crate holds the page router, the forms, the posting rules, the message log and the hotspot settings. Host tests cover it, and fuzz tests cover the HTTP parser and the form parser.
- **One crate per runtime.** An esp-hal crate, an ESP-IDF crate, and a std crate for the Mac. The std crate runs the same pages on a Mac, for tests and for a look at the pages on a phone without a board.
- **As much auth as the boards give, with no large work.** An open hotspot is an option. WPA2 with a password made by the board is the default. WPA3 comes when esp-radio supports it. Steps that need no cryptography are welcome, such as a password shown on the screen or a hotspot that starts on a button press.
- **Control at the device.** The person at the board opens uploads or changes settings at its screen or button, for a short time. No admin password crosses the network. A later goal: admin from a phone over a Bluetooth LE link, paired at the device (owner, 2026-12-21).
- **Fits a small heap.** A test holds the core to the heap of the smallest reference board.
- **Driven by two real firmwares.** The LoRa Hub (esp-hal, Heltec V4 and ThinkNode M2) and the P4 hub (ESP-IDF, CrowPanel P4) are the reference applications. A new feature comes when one of them needs it.

## Target beneficiaries

- The two reference firmwares first.
- Makers who want offline pages on an ESP32 board, on either runtime.

## Non-goals

- **Guest privacy from other guests, at first.** Over WPA2 with one shared password, a joined guest can likely read other phones' traffic. WPA3 or per-guest keys may change this later.
- **Accounts, roles and admin logins over the network.**
- **Cloud or app-store features.** The hotspot works with no internet. A later phase may fetch content when a network appears, such as a list of pages to keep for offline use (owner, 2026-12-21).
- **A mesh client.** MeshCore stays in its own crates; the ohs crates only show and post messages that a firmware hands them.
- **A general-purpose HTTP library.** The HTTP code serves the firmware's own pages and forms.
- **BLE for guests.** Guests join over Wi-Fi only. The later admin link is the one BLE use.

## Success signals

- Both reference firmwares build on the crates without a fork or a patch.
- The same page code runs on the Mac and on both runtimes.
- The host tests and the fuzz tests find parser and form bugs before a board does.
- Each release passes the checks that need no board, and has one dated run on one board for each runtime.
- A new firmware gets a hotspot with one page by following the README, with no reverse engineering.

## Open questions

None at present.

## Settled questions

- **The name and the family (2026-12-19).** A name of its own; the working name is `ohs` (offline hotspot) until one is picked. `rustyfarian-hub` only if the rustyfarian maintainer welcomes it.
- **The Wi-Fi side (2026-12-19).** Keep the edge-net crates (`edge-dhcp`, `edge-captive`, `edge-nal-embassy`) that the LoRa Hub uses today. Look at rustyfarian-network again when the crates move to their own repo.
- **The ESP-IDF version (2026-12-19).** The esp-hal crate comes first. The ESP-IDF crate, and the choice between v5.5.2 and v6.1, wait until then.
- **"Optional add-ons" (2026-12-19).** Both, hardware first. Hardware add-on crates (a LoRa radio, a screen) connect one piece of hardware to the hub's pages. Page bundles (such as a file share) come later.
- **A simulator tier (2026-12-19).** No Wokwi tier: no source shows Wokwi simulates a hotspot or the SX1262. The std crate on the Mac covers the pages without a board.

## Vision history

- 2026-12-21: Owner set the roadmap order (see `docs/projects.md`, "Roadmap"), allowed a later phase that fetches content when a network appears, and named admin over Bluetooth LE as a later goal.
- 2026-12-19: Owner answered the five open questions in an interview: own name, keep edge-net, esp-hal first, add-ons are hardware first and page bundles later, no Wokwi tier.
- 2026-12-19: First draft, from the owner's answers to the Fable review questions (library first, copy the rustyfarian layering, uploads opened at the device, crates start inside esp32-hub, release proof, dual license MIT OR Apache-2.0, auth as strong as feasible without large work, guest privacy out of scope at first).
