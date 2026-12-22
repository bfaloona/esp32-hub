# What this repo holds

Status: a map of the repo and its rules, with the owner's split decisions of 2026-12-18. Each project's status, next steps and decisions are in its tracker. This file decides nothing that a project tracker lists as open.

The repo holds two projects of equal priority and one idea. The repo began as one product, a hub with two boards and a LoRa radio.

## The projects

| Project | Board | Where | Tracker | After the split |
|---|---|---|---|---|
| PRJ-1: P4 hub firmware (first named "display board base firmware") | Elecrow CrowPanel Advanced 7" (ESP32-P4) | `p4-hub/`, `crates/hub-link`, `docs/p4-hub/`, the RT files at the top of `research/` | [`p4-hub/p4-hub-tracker.md`](p4-hub/p4-hub-tracker.md); design in [`../p4-hub/README.md`](../p4-hub/README.md) | This repo, renamed `panel-hub` |
| PRJ-2: LoRa Hub | Heltec V4 and Elecrow ThinkNode M2 (ESP32-S3, LoRa), equal targets | `firmware/`, `crates/hub-logic`, `crates/hub-sim`, `crates/hub-meshcore-rs`, `fuzz/`, `scripts/sim.sh`, `docs/lora-hub/`, `research/lora-hub/` | [`lora-hub/lora-hub-tracker.md`](lora-hub/lora-hub-tracker.md) | A new repo, `lora-hub` |
| PRJ-3: two-board offline survival hub with mesh (an idea) | Both | `docs/lora-hub/two-board-hub/`, `research/lora-hub/two-board-hub/` | [`two-board-hub-roadmap.md`](lora-hub/two-board-hub/two-board-hub-roadmap.md) | Goes to `lora-hub` with PRJ-2 |

Shared until the split: `docs/projects.md`, `docs/development.md`, `research/topics.md`, the root `Cargo.toml` and `justfile` (`just ci`).

How they relate:

- PRJ-1 (the P4 hub firmware) and PRJ-2 (the LoRa Hub) each stand alone. Neither is forced to share firmware with the other.
- PRJ-3 (the two-board hub) joins them: PRJ-2 always on, PRJ-1 as its large screen, a serial link and a load switch between them, a shared power design, and the content. Its roadmap, its architecture document and most older research files describe it, and they stay valid for it.

## The split (owner, 2026-12-18)

These decisions replace the 2026-12-15 rule that no other repo is created now.

- **Two repos.** This repo is renamed `panel-hub` and keeps PRJ-1 (the P4 hub firmware). PRJ-2 (the LoRa Hub) moves to a new repo, `lora-hub`, and brings its own git history.
- **No MeshCore in panel-hub.** `crates/hub-link` (a serial line protocol with no MeshCore code) stays in panel-hub. PRJ-3 (the two-board hub) moves to `lora-hub` as a later idea there; if it is built, lora-hub takes `hub-link` as a git dependency.
- **Order.** The planning docs are thinned first, and each project folder is shaped as a future repo root. The split follows as a folder move. No date is set.
- **Doc shape.** One tracker per project holds status, next steps and decisions. The P4 hub tracker replaces the P4 hub roadmap. The lora-hub tracker merges the feature list and the path doc, with the board proof log as a section. A plan leaves `docs/` when its feature is finished. This file becomes a short map of the repos.

## Under all three (owner, 2026-12-19)

A set of Rust crates for embedded firmware that give an offline Wi-Fi hotspot with auth and sharing. The owner says it lies under every plan in this repo. Decided: the P4 hub's R3-1 (Wi-Fi hotspot) and R3-1a (the admin) are built on it. Decided (owner, 2026-12-21): `hello-hotspot` is the crates' example app, and the LoRa Hub firmware is a project of its own that takes the crates as a dependency. Their folders are `crates/ohs-*`, `examples/` (their example firmwares) and `docs/hotspot-crates/`, with the guide in [`hotspot-crates/README.md`](hotspot-crates/README.md). Open: when the crates get a repo of their own. Sketch: `local/offline-hotspot-auth/offline-hotspot-auth-sketch.md` (git-ignored). Vision: [`hotspot-crates/VISION.md`](hotspot-crates/VISION.md). First version, ohs 0.1: [`hotspot-crates/ohs-v0-1-plan.md`](hotspot-crates/ohs-v0-1-plan.md).

### Roadmap (owner, 2026-12-21, no dates)

1. **Proofs on today's code.** The LF-7 (post from a phone) board proof on the Heltec V4, over the companion that already runs in the LoRa Hub firmware, and the owner's open Heltec V4 checks. These give a baseline before the code moves. Partly done on 2026-12-21: the board run of the rustyfarian layout (step 2) and the first posts from a phone passed. The open checks are in the [LoRa Hub tracker](lora-hub/lora-hub-tracker.md); the owner wants the long ones combined in an overnight run that the Mac drives.
2. **The rustyfarian layout.** Shape the ohs crates to the rustyfarian family's layout: a `no_std` core, one crate per runtime, example firmwares in an examples folder, the VISION page, the hardware checks with rustyfarian-bench and their test levels. Done on 2026-12-21, and run on the Heltec V4 the same day: plan [`hotspot-crates/ohs-rustyfarian-layout-plan.md`](hotspot-crates/ohs-rustyfarian-layout-plan.md).
3. **The hub library and `hello-hotspot`.** Wi-Fi, captive portal, web pages, content libraries that need no firmware (a survival reference bundle, user uploads), who's connected, and admin basics at the device.
4. **Mesh as an add-on crate.** The LoRa Hub's mesh side becomes an ohs add-on crate.
5. **Later phase.** Messages without the mesh, a wiki or posts, apps, storage, fetching content when a network appears, and admin over Bluetooth LE.

## Priorities and where work goes

The owner asked on 2026-12-16 for rules that keep the three projects from being mixed up. Until the split, the repo is one repo.

- **Priority.** The owner set on 2026-12-18 that PRJ-1 (the P4 hub firmware) and PRJ-2 (the LoRa Hub) are equal. Neither is the default: a session works on the project the owner names. PRJ-3 (the two-board hub) gets work only when the owner asks for it by name.
- **Folders.** The root folder `firmware/` belongs to PRJ-2 (the LoRa Hub), not to PRJ-1 (the P4 hub firmware). The firmware of PRJ-1 is `p4-hub/firmware`. In `docs/` and `research/`, the files of PRJ-2 are in a `lora-hub/` folder, and the files of PRJ-3 are in `lora-hub/two-board-hub/`, because the two-board hub idea moves with the LoRa Hub (owner, 2026-12-18); the files of PRJ-1 are in `docs/p4-hub/` and at the top of `research/`, and the shared files stay at the top of each folder. The files of the offline hotspot crates are in `crates/ohs-*`, `examples/` and `docs/hotspot-crates/`. A new file for a project goes into that project's folder from the start, and a document name carries its project (`two-board-hub-roadmap.md`, not `roadmap.md`). The table in [`../README.md`](../README.md), "Where things are", maps each folder to its project.
- **Where decisions go (owner, 2026-12-18).** A decision about one project goes into that project's tracker ([`p4-hub/p4-hub-tracker.md`](p4-hub/p4-hub-tracker.md) or [`lora-hub/lora-hub-tracker.md`](lora-hub/lora-hub-tracker.md)) in the same piece of work as the task prompt or session note that records it. A decision about priority or the repos goes into this file. Where an older document differs from these files, these files are right.
- **Branches.** New work starts from `main`. A branch is named for its project and topic: `p4-hub/reader-view`, `lora-hub/battery-reading`, `docs/roadmap`. Do not put work for one project on a branch named for another. The branch `poc/core-esp-hal` holds work of both kinds from before this rule.
- **Research numbers.** A new research file takes the next free RT number in [`../research/topics.md`](../research/topics.md), and its row there is added in the same commit, so two sessions do not pick the same number. RT-21 to RT-26 are reserved for stage 2 of the P4 hub tracker; new research for PRJ-2 starts at RT-27.
- **A document from before 2026-12-15** that says "the hub" means PRJ-3 (the two-board hub).
- **The survival source program** (RT-16, research on survival content and its sources) will get a repo of its own at some point (owner, 2026-12-16). No date is set. Until then its file is in `research/lora-hub/two-board-hub/`, and it is not part of PRJ-1 (the P4 hub firmware). At the split it goes to `lora-hub` with PRJ-3.
