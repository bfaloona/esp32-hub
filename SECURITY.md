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
| A name or a message from the mesh | The pages escape it for HTML, and the event log replaces control characters. Nobody checks a sender name: group messages carry no signature, and the hub does not check advert signatures. The hub keeps at most 32 bytes of a name and 160 bytes of text, and each page that shows mesh text stays under 24 KB. |
| A page request from a phone | The router answers a fixed set of paths. The forms are on the `/post` page (a message to the mesh) and the `/board` page, which is in the simulator only. The board and the simulator read at most 1,024 bytes of a form body. `just fuzz 60 http_head` fuzzes the HTTP head and form parsers, and `just fuzz 60 dns_question` fuzzes the answer to a phone's DNS question. The `/debug` page shows the hub state and the event log to any phone when the teaching output is on. The firmware turns it on only in a build with `--features teaching`. |
| Frames from a MeshCore node (simulator with `--node` only) | The simulator connects to the node over plain TCP: no encryption, and nothing proves that the answering host is the node. The client crate `meshcore-rs` parses the frames, and `scripts/fuzz.sh` does not cover that parser. Each packet then goes through the radio parser above. Use `--node` only on a network that you trust. A short self-info frame can stop the client crate's read task (an index past the end of the frame in release 0.2.0); the simulator then reconnects, and no packet arrives while the host keeps sending that frame. |

| Topic | State |
|---|---|
| The hotspot: open network or password | WPA2 with a password by default (owner, 2026-12-19, PD-8 (hotspot password)). The LoRa Hub firmware makes the password at its first start and keeps it in flash when the flash allows. An open network needs a build with `--no-default-features`. |
| Behavior on the real board | Needs the core board (POC-1b) |
