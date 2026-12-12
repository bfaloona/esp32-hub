# Changelog

A change goes here when a user or a developer can see it. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

The hub has no releases. Version numbers and release steps: TBD (Brandon to fill).

## Unreleased

### Added

- The logic crate (`hub-logic`): MeshCore packet parsing for public channel messages and adverts, the message store, the pages, the board state model, the small-screen text and the event log.
- The simulator (`hub-sim`): the hub's pages on a Mac, with scripted fake radio traffic.
- Pages: landing, messages (read-only), survival info (placeholders), status, debug, and board (simulator only).
- The core board firmware (`firmware`): compiles for the ESP32-S3. The radio, the hotspot, the OLED and the battery reading are stubs.
- The checks (`scripts/ci.sh`), the GitHub Actions workflow, and Dependabot.
- A fuzz target for the packet parser (`scripts/fuzz.sh`).
- The MIT license.
- Documents: user manual, architecture, development guide, and the files `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `SECURITY.md`.
