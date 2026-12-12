# Security policy

## Report a vulnerability

Report a vulnerability in private, not in a public issue.

1. Open https://github.com/bfaloona/esp32-hub/security/advisories/new, or select "Report a vulnerability" on the Security tab of the repo.
2. Say what you found, how to reproduce it, and which commit you tested.

GitHub shows the report only to the maintainer.

| Topic | State |
|---|---|
| How fast a report gets an answer | TBD (Brandon to fill) |
| How and when a fix is disclosed | TBD (Brandon to fill) |

## Supported versions

The hub is a proof of concept. Its releases are pre-releases (see [Release](docs/development.md#release) in the development guide). A fix goes to the newest commit only.

## What the hub trusts

The hub is built to read bytes from two places: the LoRa radio, which anyone in range can send to, and the Wi-Fi hotspot.

| Input | What the code does today |
|---|---|
| A packet from the radio | The parser in `crates/hub-logic/src/meshcore.rs` returns an error for bytes that do not fit. `scripts/fuzz.sh` fuzzes it. |
| A name or a message from the mesh | The pages escape it for HTML, and the event log replaces control characters. Nobody checks a sender name: group messages carry no signature, and the hub does not check advert signatures. |
| A page request from a phone | The router answers a fixed set of paths. The only form is on the `/board` page, which is in the simulator only. |

| Topic | State |
|---|---|
| The hotspot: open network or password | TBD (Brandon to fill) |
| Behavior on the real board | Needs the core board (POC-1b) |
