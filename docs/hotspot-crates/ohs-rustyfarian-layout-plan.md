# The rustyfarian layout for the ohs crates: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Reviewed: 2026-12-21, Claude: a self-review, a Fable review, a copy review, then two antagonistic Fable rounds. The first of those carried out Tasks 1 to 5 in a scratch copy. Approved by the owner on 2026-12-21. The family name stays `ohs`, a working name, to avoid churn.

**Goal:** the ohs crates (the offline hotspot crates, working name `ohs`) get the layout of the rustyfarian family. `hello-hotspot` becomes a small firmware project of its own in `examples/`, with no MeshCore dependency. The runtime crate takes its chip from a cargo feature. Behavior stays the same.

**Architecture:** `ohs-core` (`no_std`) holds the shared types and logic. One thin crate serves each runtime: `ohs-std` on the Mac, `ohs-esp-hal` (today `ohs-embassy`) on a board. `examples/hello-hotspot` is a Cargo workspace with its own lock file, and `ohs-esp-hal` is a member of it. The LoRa Hub firmware takes the crates as plain path dependencies.

**Tech Stack:** Rust 2024. Board: toolchain esp-1.97, esp-hal =1.2.3, esp-radio 1.0.0-beta.1, esp-rtos 0.4.0, embassy-net 0.9.1, rustyfarian-esp-hal-network =0.10.0. Host: Rust 1.100.1. Tools: just, cargo-nextest, cargo-deny, cargo-audit, cargo-fuzz (nightly), espflash.

**Spec:** the goal prompt `MAIN/local/goal-ohs-rustyfarian-layout.md` (git-ignored), and step 2 of the roadmap in [`docs/projects.md`](../projects.md).

## Branch and names

- `MAIN`: the main checkout of this repo.
- `W`: the sibling worktree `esp32-hub-wt-ohs-layout`, on branch `hotspot-crates/rustyfarian-layout`, made from `main` at `2b5204f`.
- `RF`: a read-only clone of rustyfarian-network at tag `v0.10.0`.
- `PORT`: the Heltec V4's serial port.

The plan commit lands on `main` after the owner's OK. Then W fast-forwards to it. Do not push the branch. The merge waits for the owner's choice in a dialog.

`local/` and `handoff/` are git-ignored, so W does not have them. Every path into them starts at `MAIN/`.

## Status

- [x] Task P: Plan, reviews and the owner's OK (committed on `main`)
- [x] Task 1: Rename the runtime crate to `ohs-esp-hal`
- [x] Task 2: The chip comes from a cargo feature
- [x] Task 3: `hello-hotspot` moves to `examples/`
- [x] Task 4: M-9 (LoRa Hub wording in the shared crates)
- [x] Task 5: One version for the family, and a fuzz target for DNS questions
- [x] Task 6: Docs
- [x] Task 7: Whole-branch review and final sizes

## The folders, before and after

Before:

```text
Cargo.toml                    root workspace: the hub crates, ohs-core, ohs-std, ohs-hello
crates/ohs-core/              README.md is the README of the whole family
crates/ohs-std/               examples/hello.rs: the hello app on a Mac
crates/ohs-hello/             the hello app: one page, one note
crates/ohs-embassy/           member of the firmware's workspace; sets esp32s3 itself
firmware/                     the LoRa Hub, and hello-hotspot as a second binary
  src/bin/hello-hotspot.rs
fuzz/fuzz_targets/            packet, http_head
```

After:

```text
Cargo.toml                    root workspace: no change in members
crates/ohs-core/              README.md is about this crate only
crates/ohs-std/               no change; gains a short README.md
crates/ohs-hello/             no change; gains a short README.md
crates/ohs-esp-hal/           was ohs-embassy; chip feature esp32s3; member of the example's workspace
examples/hello-hotspot/       the example firmware: its own project, lock file and README.md
  .cargo/  Cargo.toml  Cargo.lock  build.rs  rust-toolchain.toml  .clippy.toml  src/main.rs
firmware/                     the LoRa Hub only
fuzz/fuzz_targets/            packet, http_head, dns_question
docs/hotspot-crates/README.md the family README, with the support table and the release proof
```

Room for later parts:

| Later part | Where it goes |
|---|---|
| A hardware add-on crate (roadmap step 4, mesh) | `crates/ohs-NAME`. If it needs only `ohs-core` and the `embedded-hal` traits, it joins the root workspace and its tests run on the host. If it needs esp-hal, it joins the example's workspace beside `ohs-esp-hal`, and its dependencies go into that lock file. For the mesh, that would bring the MeshCore crates back into the example's lock file (not into its image), so step 4 first decides if it gets a workspace of its own. |
| A page bundle (VISION.md, "Optional add-ons") | `crates/ohs-NAME`, `no_std`, on `ohs-core` only, in the root workspace. |
| A second runtime | `crates/ohs-esp-idf` with `examples/hello-hotspot-esp-idf/`, a project of its own because ESP-IDF needs other build settings. |

## Checked against rustyfarian

| Point | In rustyfarian (RF, and the rustyfarian-ci conventions) | Here |
|---|---|---|
| One crate per runtime | `rustyfarian-esp-hal-network`, `rustyfarian-esp-idf-network` | `ohs-esp-hal`, `ohs-std`; ESP-IDF later |
| Examples | Cargo examples inside each runtime crate, `hal_CHIP_PURPOSE.rs`, with `required-features`. Not a folder at the root. | A project in `examples/`. This differs on purpose: see LD-1 (where `hello-hotspot` lives). |
| Examples link in CI | At least one per supported chip and runtime (check A21). `build-all-examples` links all of them before a release. | `just build-all-examples` in `just ci`; it also checks format, lints and embassy-net's `dns` feature |
| Chip choice | A cargo feature per chip on the runtime crate, `default = []` | The same, with `esp32s3` only |
| Versions | One `[workspace.package]` version | One version, held by a check: see LD-6 (one version for the family) |
| Fuzz targets | None in RF. The release template (`fable-review.md`, section 5) asks for one per parser that reads phone bytes. | HTTP head and form exist; Task 5 adds DNS questions |
| README support table | Not in RF. The release template asks for the wording of Rust's target tier policy. | Task 6 |

## Decisions

"Owner, 2026-12-21" marks a choice the owner made. The rest are made here.

### LD-1 (where `hello-hotspot` lives): `examples/hello-hotspot/`, a project of its own. Owner, 2026-12-21.

It uses the crates as any other firmware does, so it proves the public dependency and the chip feature. A maker can read one folder and see a whole firmware, and roadmap step 3 can add content files to it. A trial of the move built, and was then reverted ("the spike" below). It differs from RF, which keeps Cargo examples inside each runtime crate, and it copies five build files from `firmware/`.

### LD-2 (the runtime crate's name): rename to `ohs-esp-hal`. Owner, 2026-12-21.

embassy is the async library the crate uses. esp-hal is the hardware layer that makes it differ from a later ESP-IDF crate, and it is the name RF uses. Nothing is published, so the rename costs only edits in this repo.

### LD-3 (where the family README lives): `docs/hotspot-crates/README.md`. Owner, 2026-12-21.

It holds the crate list, "Start a hotspot", the support table and the release proof. It sits beside VISION.md, and becomes the root README when the crates get a repo of their own. Each crate gets a short README of its own, as in RF. The other option keeps the family README in `crates/ohs-core/README.md`, where a reader of one crate finds the text of four.

### LD-4 (workspace and lock file): the example's workspace also holds `ohs-esp-hal`

A crate that builds only for the board needs a workspace with the esp toolchain for its lock file and lints. Today that is the LoRa Hub's. After the move it is the example's, so the ohs crates do not depend on the LoRa Hub for their checks.

Not taken: one shared workspace at `examples/Cargo.toml`. Cargo merges `.cargo/config.toml` files from parent folders, so its esp-hal settings would also reach a later ESP-IDF example. If a second esp-hal example arrives, revisit this.

The new lock file starts as a copy of `firmware/Cargo.lock` that cargo prunes, so each shared dependency keeps its version. It builds with `--locked` in `just ci`. `just ohs-versions` also fails when both lock files hold a crate and the example has a version of it that the firmware does not. This catches a hand update that reaches only one of the two firmwares. A crate that only the example uses is fine, so roadmap step 3 can add one. Dependabot gets no entry for it: it has no esp toolchain, the same reason as for `firmware/`.

### LD-5 (the chip): a feature `esp32s3` on `ohs-esp-hal`, off by default

The feature turns on `esp32s3` in esp-hal, esp-radio and rustyfarian-esp-hal-network. rustyfarian's own feature already passes it to the first two; they are named because this crate uses them directly. The example and `hub-firmware` each turn it on. With no chip feature, rustyfarian swaps its Wi-Fi driver for an empty stand-in, and the build stops on missing names that do not say why. So the crate has a `compile_error!` that says to turn on a chip feature, as rustyfarian does for its own feature rules. Do not add a feature for a chip that CI does not build.

### LD-6 (one version for the family): a check in `just ci`

The root `[workspace.package]` version belongs to the hub crates, and `ohs-esp-hal` is in another workspace, so Cargo inheritance cannot give the ohs crates one version. `just ohs-versions` fails when the manifests in `crates/ohs-*` and `examples/*` do not all carry the same version. It stays `0.1.0`. When the crates get their own repo, `[workspace.package]` replaces the check.

### LD-7 (the Mac example): stays at `crates/ohs-std/examples/hello.rs`

It needs only `ohs-std`, Cargo finds it there, and RF also keeps an example beside its runtime. A move would add a package for 30 lines. The family README points to both examples.

### LD-8 (`ohs-hello`): stays a crate in `crates/`

The board example, the Mac example and the tests of `ohs-std` all use it, and its own tests run on the host. Inside the board example it would lose those.

### LD-9 (`ci-CHECK` recipes): not now

In rustyfarian-ci each `ci-JOB` recipe belongs to one workflow job. This repo has one job, `checks`, that runs `just ci`. Recipes per check would have no caller, and a `ci-checks` alias would only repeat `ci`. They come with split jobs, at the first publish. The new recipe takes the family's name, `build-all-examples`. There it only builds and links. Here it is also the one lint and format check of `ohs-esp-hal`, and its comment says so.

### LD-10 (docs that stay): VISION.md and the finished plans

They stay in `docs/hotspot-crates/`. Finished plans keep their old paths as history. The release proof table moves with the family README.

### LD-11 (the partition table of the example): none

The example has no `partitions.csv` and stores nothing in flash, so espflash's default table is enough on a new board. On the owner's Heltec V4, the bench recipes keep passing `firmware/partitions.csv`, so the LoRa Hub's saved data stays reachable. The copied runner opens `espflash monitor`, which hangs on the Heltec V4. The example's README says so, and that a plain `cargo run` or `espflash flash` replaces the board's partition table.

## Proof that behavior did not change

No board is used. Baseline release images at `2b5204f`, from `espflash save-image --chip esp32s3`, kept in `MAIN/local/ohs-layout-sizes/` (`hub-firmware-baseline.bin` and `hello-hotspot-baseline-default.bin`). Images hold source paths, so every image in the comparison is built in W:

| Image | Features | Baseline image | Baseline ELF text / data / bss | Expected after Task 3 | Final, after the reviews |
|---|---|---|---|---|---|
| `hub-firmware` | `teaching,board-heltec-v4` | 1,038,096 bytes | 1,018,193 / 19,796 / 592,292 | the same, within the rules below | 1,038,096 bytes, 1,018,193 / 19,796 / 592,292 |
| `hello-hotspot` | none | 540,320 bytes | 527,973 / 12,240 / 534,316 | 540,304 bytes; text 20 to 28 lower, data 12,248, bss 534,308. Measured at Task 3: 540,304 bytes, 527,945 / 12,248 / 534,308. | 540,304 bytes, 527,945 / 12,248 / 534,308 |

The ELF numbers come from `xtensa-esp32s3-elf-size` on the built file (on `PATH` after `. ~/export-esp-1.97.sh`). They are the measure, because they show a change that the padding of the image hides. Build in W each time: the folder path is part of the image, and a build in another folder was 208 bytes larger. Rules:

- `hub-firmware`: data and bss equal the baseline after every task, and text is within 32 bytes of it. A new feature or crate name changes the crate hashes, and that moves the padding: two rehearsal builds showed +4 bytes at Task 2, with every function the same size.
- `hello-hotspot`: the same margin against the baseline after Tasks 1 and 2. Task 3 records new numbers, and Tasks 4, 5 and 7 keep the same margin against those.
- A change beyond these is explained here before the work goes on. Do not compare file hashes: they differ on each clean build.

These sizes do not prove equal behavior: in a rehearsal, a wrong country and a smaller heap passed them. Task 3 retypes such values by hand, so its Step 6 also reads the source diff line by line and compares the features of every package.

Two feature differences are expected, from crates that the LoRa Hub uses more of: `esp-storage` loses `critical-section`, `default` and `embedded-storage`, and `digest` loses `mac`. The baseline of `hello-hotspot` holds no `esp_storage` symbol, so that one cannot matter.

To save an image: build it as "Global constraints" says, then `espflash save-image --chip esp32s3 ELF MAIN/local/ohs-layout-sizes/NAME-TASK.bin`. Until Task 3 moves it, `hello-hotspot` builds from `W/firmware` with `--bin hello-hotspot` and no `--features`.

Intended differences in the text of the images: the app descriptor (the name and version that the bootloader prints) changes from `hub-firmware 0.1.0-alpha.1` to `hello-hotspot 0.1.0`, and module and source paths follow the new names.

## Global constraints

- Behavior, log lines, the network name `ohs-hello`, the flash record format and the pages do not change. The bench check files match these lines: `country US, channels 1-11`, `hotspot "..." with a password (WPA2)`, `hotspot password read from flash`, `a phone joined the hotspot`, `a phone left the hotspot`. The heap line starts `[power ] heap free`.
- No fork of rustyfarian. Keep edge-dhcp and edge-captive. No new runtime or chip, and no new feature except the cargo feature `esp32s3`. `ohs-core` loses one public function (Task 4), and `just ci` gains two recipes (Tasks 3 and 5). No post to any rustyfarian repo.
- Nothing in either firmware's tree may turn on embassy-net's `dns` feature: its extra socket panics the board at start.
- Every lock file builds with `--locked`. Commit a changed lock file in the same commit. No dependency changes version.
- Paths: absolute in shell commands, `git -C`, and no `cd` chained to another command. Each Bash call that runs cargo starts with `export PATH="$HOME/.cargo/bin:$PATH"`; a firmware build also needs `. ~/export-esp-1.97.sh`.
- Checks: `just --justfile W/justfile --working-directory W ci`. Expected last line: "All checks passed." Run it before each commit.
- Format one firmware file with `rustfmt --edition 2024 FILE`.
- Release image from outside its folder: `cargo +esp-1.97 build --release --locked --manifest-path DIR/Cargo.toml --config DIR/.cargo/config.toml`, with DIR as `W/firmware` (plus `--bin hub-firmware --features teaching,board-heltec-v4`) or `W/examples/hello-hotspot`.
- Conventional commits, explicit paths only, `git mv` for moves, `git diff --cached --stat` before each commit, and a read of `git diff --cached` for private data. Do not change the author email. Each message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and has no session link.
- This repo is public. No password, serial log, flash image, port name, MAC address or private folder name in a commit.
- New ohs files are MIT OR Apache-2.0.
- The main session keeps `MAIN/handoff/2026-12-21-roadmap-review.md` current after each task, and reads it again just before each edit.
- After each code task (1 to 5): a fresh reviewer checks its commits against this plan, then its code quality. Fix the confirmed findings and review them again. Run `/simplify` on the task's commits. If it changes anything, run `just ci` and commit the change as `refactor(SCOPE): simplify ...`.

## Review focus

1. The example's features differ from the baseline because the LoRa Hub's dependencies no longer add theirs. The build passes, and the board behaves differently. Task 3, Step 6 compares them.
2. Cargo resolves the example's lock file again and changes the version of a dependency. Task 3, Step 3 copies the lock file, and Step 6 checks every version against `firmware/Cargo.lock`.
3. `just bench-build hello-hotspot` still passes the LoRa Hub's features, or `bench-flash` still looks in `firmware/target`. The board session then fails. Task 3, Step 7 runs the build recipe.
4. `ohs-esp-hal` leaves the firmware's workspace, and its lints and format check stop with no error. Task 3, Step 7 plants a lint and sees it fail.
5. A wording fix changes a log line or a flash format. Task 4 changes comments, test names and one function's home, and no string that a board prints or stores.

---

### Task P: Plan, reviews and the owner's OK

Main session. The search for the same work, the reviews and the copy review are done. After his OK:

1. Set the "Reviewed" line.
2. Tick Task P.
3. Commit on `main` as `docs: add the rustyfarian layout plan for the ohs crates`.
4. Fast-forward W.

---

### Task 1: Rename the runtime crate to `ohs-esp-hal`

**Files:**
- Move: `crates/ohs-embassy/` to `crates/ohs-esp-hal/`
- Modify: `crates/ohs-esp-hal/Cargo.toml` (name), root `Cargo.toml` (the comment and `exclude`), `firmware/Cargo.toml` (members, dependency, three comments), `firmware/Cargo.lock`, `firmware/src/bin/main.rs`, `firmware/src/bin/hello-hotspot.rs`, `firmware/src/heap.rs`, `firmware/src/lib.rs`, `firmware/src/web.rs`, `justfile` (`firmware` recipe)

**Interfaces:** the crate `ohs_embassy` becomes `ohs_esp_hal`. Its public items (`start`, `serve`, `HotspotConfig`, `SharedApp`, `WEB_TASKS`, `DNS_ANSWERS`, `Country`) do not change.

- [x] **Step 1:** Run `git -C W mv crates/ohs-embassy crates/ohs-esp-hal`. Then replace `ohs-embassy` with `ohs-esp-hal` and `ohs_embassy` with `ohs_esp_hal` in the files above.
- [x] **Step 2:** Build the `hub-firmware` release image once with `--offline` in place of `--locked`, so that cargo renames the entry in `firmware/Cargo.lock`. Expected: `git -C W diff firmware/Cargo.lock` shows only the renamed package.
- [x] **Step 3:** `git -C W grep -nE 'ohs[-_]embassy' -- ':!docs' ':!*.md'` prints nothing. Control: the same command on `main` lists `firmware/Cargo.toml`. Markdown files wait for Task 6.
- [x] **Step 4:** Build both release images. Expected: the ELF numbers meet the size rules.
- [x] **Step 5:** Run `just ci`. Then commit `refactor(ohs-esp-hal): rename ohs-embassy after its hardware layer`.

### Task 2: The chip comes from a cargo feature

**Files:**
- Modify: `crates/ohs-esp-hal/Cargo.toml`, `crates/ohs-esp-hal/src/lib.rs` (the first doc line, the chip guard), `firmware/Cargo.toml`

**Interfaces:** `ohs-esp-hal` gets `[features] default = []` and `esp32s3 = ["esp-hal/esp32s3", "esp-radio/esp32s3", "rustyfarian-esp-hal-network/esp32s3"]`.

- [x] **Step 1:** Add the feature. In `lib.rs`, add `#[cfg(not(feature = "esp32s3"))] compile_error!("ohs-esp-hal needs a chip feature: turn on `esp32s3`");`. Take `esp32s3` out of the `features` lists of esp-hal, esp-radio and rustyfarian-esp-hal-network in that manifest. Replace the "esp32s3 only for now" comment with one line above `[features]`: the application picks the chip, as esp-hal asks of a library.
- [x] **Step 2:** In `firmware/Cargo.toml`: `ohs-esp-hal = { path = "../crates/ohs-esp-hal", features = ["esp32s3"] }`.
- [x] **Step 3:** Change the manifest description and the first doc line of `lib.rs` from "on an ESP32-S3" to "on an ESP32 with esp-hal". Say that the ESP32-S3 is the one chip feature today.
- [x] **Step 4:** Prove the guard: take the feature out of `firmware/Cargo.toml` and build. Expected: a failure that shows the "needs a chip feature" text. Put the feature back.
- [x] **Step 5:** Build both release images. Expected: the ELF numbers meet the size rules. Run `just ci`. Then commit `feat(ohs-esp-hal): take the chip from a cargo feature`.

### Task 3: `hello-hotspot` moves to `examples/`

**Files:**
- Move: `firmware/src/bin/hello-hotspot.rs` to `examples/hello-hotspot/src/main.rs`
- Create: `examples/hello-hotspot/Cargo.toml`, `Cargo.lock`, `build.rs`, `rust-toolchain.toml`, `.clippy.toml`, `.cargo/config.toml`, `.cargo/esp-config.toml`, `LICENSE-MIT`, `LICENSE-APACHE` (all in that folder); `scripts/check-embassy-dns.sh`
- Modify: root `Cargo.toml` (`exclude`), `firmware/Cargo.toml`, `firmware/Cargo.lock`, `firmware/src/heap.rs` (comments), `crates/ohs-esp-hal/Cargo.toml` (`workspace` and its comment), `justfile`, `.github/workflows/ci.yml`, `.github/dependabot.yml` (comment), `deny.toml` (header comment), `crates/ohs-core/README.md` (the board steps)

**Interfaces:**
- `examples/hello-hotspot/Cargo.toml`:
  - Package `hello-hotspot`, version `0.1.0`, edition 2024, `rust-version = "1.95"`, `publish = false`, `license = "MIT OR Apache-2.0"`.
  - `[workspace] members = [".", "../../crates/ohs-esp-hal"]`.
  - The ohs crates by path, with `features = ["esp32s3"]` on `ohs-esp-hal`.
  - The version and feature lines of `firmware/Cargo.toml` for esp-hal, esp-rtos, esp-bootloader-esp-idf, esp-alloc, esp-backtrace, esp-println, embassy-executor, embassy-net, embassy-time and log.
  - The same `[profile.dev]` and `[profile.release]`.
- `scripts/check-embassy-dns.sh DIR`: the check that is now in the `firmware` recipe, for the project in `DIR`. It fails when `cargo tree` does not list embassy-net, and when embassy-net's `dns` feature is on.
- `just build-all-examples`: format check of the example and of `ohs-esp-hal`, `cargo clippy --locked --workspace` with `-D warnings`, `cargo build --locked --workspace`, and the `dns` check. Without `--locked`, clippy rewrites a stale lock file and the build after it passes. Without `--workspace`, cargo skips a member that the example does not use, such as a later add-on crate. It skips without the esp toolchain, and fails instead under `CI_NO_SKIP`, as `firmware` does. In the `ci:` line it goes before `firmware`.

- [x] **Step 1:** Before any change in this task, save the package and feature list of the firmware: `cargo +esp-1.97 tree --locked --target xtensa-esp32s3-none-elf -e normal --prefix none -f '{p} [{f}]'` on `W/firmware/Cargo.toml` with no `--features`, through `sed -e 's/ (\*)$//' -e 's| (/[^)]*)||' | sort -u`, to `MAIN/local/ohs-layout-sizes/features-before.txt`.
- [x] **Step 2:** `git -C W mv` the source file. Copy `build.rs`, `rust-toolchain.toml`, `.clippy.toml` and both `.cargo` files from `firmware/`, and the license files from `crates/ohs-core/`. Reword the comment in the copied `rust-toolchain.toml`, which cites the LoRa Hub's research; the new comment does not name the LoRa Hub. Write the manifest. Point `workspace` in `crates/ohs-esp-hal/Cargo.toml` at `../../examples/hello-hotspot`. Add `examples` to the root `exclude`.
- [x] **Step 3:** Copy `firmware/Cargo.lock` to the example and build once with `--offline`, so that cargo prunes it. Do not let cargo resolve from nothing. The build stops at `hub_firmware` errors until Step 4. Cargo writes the lock file first, and that is all this step needs.
- [x] **Step 4:** In `main.rs`, replace the three uses of `hub_firmware`: a `COUNTRY` constant built as in `firmware/src/web.rs`, the two heap sizes (72 KiB reclaimed, 64 KiB main), and a `log_heap` function with the same line as `firmware/src/heap.rs`. The comments in `main.rs` describe this example only: the two that name the LoRa Hub (the heap sizes, and the web task's lint) lose the name. In `firmware/src/heap.rs`, say that the sizes match `examples/hello-hotspot`, so the heap lines compare.
- [x] **Step 5:** In `firmware/Cargo.toml`, remove the second `[[bin]]`, `default-run`, the `ohs-hello` dependency and the workspace member. Remove `ohs-core` too if nothing in `firmware/src` uses it. Remove or correct the comments that described these lines. Rebuild once with `--offline`. Expected: `firmware/Cargo.lock` only loses entries.
- [x] **Step 6: Prove the example is the same firmware.**
  - Its dependency list (`cargo tree --prefix none -f '{p}'`, first column only, because the folder path also holds "hub") has no `meshcore` or `hub-` name. Control: the same list has `ohs-core`.
  - Every name and version in its lock file is in `firmware/Cargo.lock` on `main`, except `hello-hotspot` and the renamed `ohs-esp-hal`.
  - Take the list of Step 1 again on the example and run `comm -13 BEFORE AFTER`. Expected, apart from the ohs crates and `hello-hotspot`: only the `esp-storage` and `digest` differences named under "Proof that behavior did not change". Any other difference needs a reason in the task report, or the feature goes back into the manifest.
  - `git -C W diff -M main -- firmware/src/bin/hello-hotspot.rs examples/hello-hotspot/src/main.rs` (after `git add`) has only these changes: the `use` lines, `COUNTRY`, the two heap sizes, `log_heap`, the `country:` field, the renamed crate, and the two comments. Read each value against `firmware/src/web.rs` and `firmware/src/heap.rs`: country `US`, 72 KiB, 64 KiB, and the same heap line. The reviewer of this task repeats this step.
  - Record the image size and the ELF numbers in the table. Expected: the last column of the table.
  - `strings IMAGE | grep -cF TEXT` gives the same count above 0 in the baseline and the new image for: `with a password (WPA2)`, `a phone joined the hotspot`, `a phone left the hotspot`, `[power ] heap free`, `radio country after start`, `ohs-hello`. The line `country US, channels 1-11` is put together at run time, so an image does not hold it.
- [x] **Step 7: The recipes.** Move the `dns` check to the script and call it from both recipes. Write `build-all-examples`. Remove the `ohs-esp-hal` format line and its comment from `firmware`, and add `--locked` to its five `cargo clippy` lines. `bench-build` and `bench-flash` choose the folder and the features by example name (`hello-hotspot`: `examples/hello-hotspot`, no features; `hub-firmware`: `firmware`, `teaching,board-heltec-v4`) and refuse any other name. `bench-flash` passes `firmware/partitions.csv` for both. Then prove:
  - `just bench-build hello-hotspot`, `just bench-build hub-firmware` and `just bench-list` pass.
  - A dependency added to the example's manifest, with no lock file update, fails `just build-all-examples`. Undo it.
  - An unused function planted in `crates/ohs-esp-hal/src/dns.rs` fails the lints in `just build-all-examples`. A badly formatted line there fails its format check. Undo both.
  - edge-nal-embassy's `dns` feature turned on in `crates/ohs-esp-hal/Cargo.toml` fails both `build-all-examples` and `firmware` with the script's own message about the `dns` feature. Undo it.
- [x] **Step 8:** Add the example's manifest to the `deny` loop and its lock file to the `audit` list. In `ci.yml`, add `examples/hello-hotspot -> target` to the rust-cache list. In `dependabot.yml`, name the example in the comment about projects with no entry.
- [x] **Step 9:** In `crates/ohs-core/README.md`, correct what the move makes false: the two links to the old path (the second has line numbers), the sentence that calls it a binary of the LoRa Hub's crate, the folder to build from, `--bin hello-hotspot`, and the flash command (`--partition-table ../../firmware/partitions.csv`, run from `examples/hello-hotspot`). Task 6 moves the text.
- [x] **Step 10:** Run `just ci`. Then commit `refactor(examples): make hello-hotspot a firmware project of its own`.

### Task 4: M-9 (LoRa Hub wording in the shared crates)

**Files:**
- Create: `crates/hub-logic/src/hotspot.rs`
- Modify: `crates/hub-logic/src/lib.rs:33`; in `crates/ohs-core/src/`: `password.rs`, `flash.rs`, `request.rs`, `http.rs`, `html.rs`, `dns.rs`, `captive.rs`, `leases.rs`; in `crates/ohs-esp-hal/src/`: `lib.rs`, `dhcp.rs`, `web.rs`; `crates/ohs-std/examples/hello.rs`

**Interfaces:** `screen_with_password` leaves `ohs_core::password`: it writes one line of the LoRa Hub's 21-column screen. It moves to `hub_logic::hotspot`, which also re-exports `ohs_core::password::*`. `hub_logic::hotspot::screen_with_password` and the other callers keep their paths.

- [x] **Step 1:** Replace `pub use ohs_core::password as hotspot;` with `pub mod hotspot;`. Move the function and its two tests (`the_password_line_fits_the_screen`, `an_empty_screen_stays_empty`). The tests use a private helper of `password.rs`; in `hub-logic` they call `generate` with invented bytes. Remove the `alloc` imports that `password.rs` no longer needs; its tests still need `Vec`. Run `just test -p hub-logic -p ohs-core`. Expected: the same total number of tests as before.
- [x] **Step 2:** Reword the comments and test names.

  | Now | After |
  |---|---|
  | "the hub" | "the board" or "the hotspot" |
  | "the mesh" | "a phone or any other source" |
  | "the simulator" | "a Mac runtime" |
  | "the rate limit" | "an app that limits posts" |
  | "the screen" | cut, or "wherever the firmware shows it" |
  | the feature number LF-9 | cut |
  | "the log" in `flash.rs` | "a record keeper" |

  Change no string outside a test, and leave the `HPW1` flash marker.
- [x] **Step 3: Prove it.** This prints nothing: `git -C W grep -niE '([^t]|^)hub|lora|mesh|simulator|LF-[0-9]|PD-[0-9]' -- 'crates/ohs-*' examples ':!*.md' ':!*.lock'`. ("github" does not match.) Control: the same command on `main` lists `crates/ohs-core/src/password.rs`. Then the same pair of runs, over `'crates/ohs-*/src/*'`, with the pattern `screen|rate limit|the log sees`. On `main` it lists 14 lines.
- [x] **Step 4:** Build both images. Expected: the ELF numbers meet the size rules. Run `just ci`. Then commit `refactor(ohs-core): take the LoRa Hub's wording and screen line out of the shared crates`.

### Task 5: One version for the family, and a fuzz target for DNS questions

**Files:**
- Create: `fuzz/fuzz_targets/dns_question.rs`, `fuzz/seeds/dns_question/a-query`, `fuzz/seeds/dns_question/aaaa-query`
- Modify: `justfile` (`ohs-versions`, the `ci:` line, the `fuzz` comment), `fuzz/Cargo.toml`, `scripts/fuzz.sh`

**Interfaces:**
- `just ohs-versions` reads the line that starts with `version = "` in each `crates/ohs-*/Cargo.toml` and `examples/*/Cargo.toml`. It fails when a file has no such line, when fewer than five files match, or when the versions differ, and prints each file with its version. For each crate name that is in both `examples/hello-hotspot/Cargo.lock` and `firmware/Cargo.lock`, it also fails when the example has a version that the firmware does not. It runs after `lint`.
- `dns_question` calls `ohs_core::dns::answer(data, address, &mut out)` with a `MESSAGE_BYTES` buffer. When it answers, the target asserts that the length fits the buffer.

The bytes a phone sends reach two parsers of ours, the HTTP head and the form, and one DNS check. For DNS, our code checks the packet and edge-captive parses it, so the target covers both. DHCP packets go straight to edge-dhcp, whose server loop needs a socket; fuzzing it is under "Later".

- [x] **Step 1:** Write `ohs-versions`. Prove both parts: set one manifest to `0.1.1`, and in the example's lock file change the version of one shared crate. Expect a failure that names the file or the crate. Then prove that a crate which only the example has passes: add an invented entry. Undo all three with `git -C W checkout`. Run `just ci`. Then commit `ci: check that the ohs crates share one version`.
- [x] **Step 2:** Write the fuzz target. Take the seeds from the `query(1)` and `query(28)` bytes in the tests of `crates/ohs-core/src/dns.rs`. Add the target to `scripts/fuzz.sh` with `max_len=512`.
- [x] **Step 3:** `just fuzz 60 dns_question`. Expected: no crash. A crash is a bug in shipped code: stop and tell the main session.
- [x] **Step 4:** Run `just ci`. Then commit `test(fuzz): fuzz the captive-portal DNS answer`.

### Task 6: Docs

Main session writes and runs the copy-review pipeline.

**Files:**
- Create: `docs/hotspot-crates/README.md`, `examples/hello-hotspot/README.md`, `crates/ohs-std/README.md`, `crates/ohs-esp-hal/README.md`, `crates/ohs-hello/README.md`
- Modify: `crates/ohs-core/README.md`, `README.md`, `CHANGELOG.md`, `bench/README.md`, `docs/development.md`, `docs/projects.md`, `docs/lora-hub/lora-hub-tracker.md`, `docs/lora-hub/two-board-hub/two-board-hub-architecture.md`

- [x] **Step 1: The family README.** Move the family text from `crates/ohs-core/README.md`, with links and commands for the new paths. Add the support table:

  | Target | Crates | Support |
  |---|---|---|
  | Linux on x86-64 | `ohs-core`, `ohs-std`, `ohs-hello` | Guaranteed to work: the host tests run on each push |
  | ESP32-S3 with esp-hal | `ohs-esp-hal`, `hello-hotspot` | Guaranteed to build: CI links the example on each push |
  | macOS | `ohs-core`, `ohs-std`, `ohs-hello` | The same tests, run by hand before a commit |
  | Other ESP32 chips, ESP-IDF | | Not supported yet |

  Then the board record. The Heltec V4 run of 2026-12-20 gets its commit (`b219402`) and a sentence that `hello-hotspot` has not run on a board since it moved to `examples/`.
- [x] **Step 2: The crate READMEs.** A few lines each: what the crate is, its chip feature if it has one, and a link to the family README. The example's README has the build and flash steps and the partition table note of LD-11 (the partition table of the example).
- [x] **Step 3: The other files.** Update the crate tables, paths and names.
  - `docs/development.md`: the project count and table gain `examples/hello-hotspot/`, and the check list gains the new recipes. "Continuous integration" and "Dependency checks" name the new lock file and its hand update.
  - `bench/README.md`: the "Last full pass" row says that the pass came before the move.
  - `CHANGELOG.md`, under "Unreleased": the lines that name `ohs-embassy` take the new name, since no release had the old one. The links to the family README follow it.
  - `CHANGELOG.md`, under "Added": one line covers the example project, the new recipes and the fuzz target. Under "Changed": one line says that `screen_with_password` left `ohs-core` for `hub-logic`.
  - `README.md` and `docs/projects.md`: the folder tables and rules name `examples/`, `crates/ohs-*` and `docs/hotspot-crates/`.
  - `docs/projects.md`: roadmap step 2 is done, with no board run.
- [x] **Step 4:** `git -C W grep -nE 'ohs[-_]embassy|src/bin/hello-hotspot|--bin hello-hotspot|in .firmware.' -- ':!docs/hotspot-crates/*-plan.md'` lists nothing that means `hello-hotspot` or the old name. Control: the same command on `main` lists `README.md`. `git -C W grep -n 'ohs-core/README' -- ':!docs/hotspot-crates/*-plan.md'` lists only links that mean that one crate, and none that wants the family README. Search the changed files by eye for text the pattern misses, such as "both firmwares in `firmware`" and "six lock files". Check that each relative link in a changed file points to a file that exists.
- [x] **Step 5:** Run the copy-review pipeline, with the register of each path (`page` for a README outside `docs/`, `tech` for `docs/**`) and the slug `ohs-layout-docs`. Run `just ci`. Then commit `docs(ohs): add the family README and support table for the new layout`.

### Task 7: Whole-branch review and final sizes

- [x] **Step 1:** A fresh Fable reviewer over `git -C W diff main...hotspot-crates/rustyfarian-layout`, against this plan. Then `/code-review medium hotspot-crates/rustyfarian-layout`. Fix what they confirm.
- [x] **Step 2:** Build both release images again, check the ELF numbers against the rules, and write the final sizes in the table under "Proof that behavior did not change".
- [x] **Step 3:** `just ci`. Expected: "All checks passed." Tick the boxes and commit `docs: tick the layout tasks and record the image sizes`.

### After Task 7: the merge

- [ ] **Step 1:** Run ListAgents and `git -C MAIN status --short`. Ask the owner in a dialog, with the options "Merge and push main", "Merge locally only" and "Leave the branch until the board run". The dialog says that no board run was done and that the image sizes are the proof.
- [ ] **Step 2:** Merge as the goal prompt says: fast-forward `main` only when MAIN has no uncommitted change to a file that the merge touches, run `just ci` in MAIN, tell the sessions in that checkout, and remove the worktree. On a conflict, leave the branch and do not rebase. Nothing is published and no format changes, so reverting the merge restores the old layout.
- [ ] **Step 3:** In the session note (`MAIN/handoff/2026-12-21-roadmap-review.md`): name "Board run, deferred" of this plan, with the merged commit, as the next step of roadmap step 1, and set the Status line.

---

## Board run, deferred

This run belongs to roadmap step 1 (the board proofs), when the owner is at the Heltec V4 with the antenna on. It is the first run of the moved code on a board.

Bench check files: `bench/s3-heltec-v4/hello-hotspot.toml` and `hub-firmware.toml` need no change, because the names and the log lines stay. The build and flash recipes behind them change (Task 3, Step 7).

Before each timed step, wait for the owner's "Start" in a dialog. To capture a log, run these in order: `espflash reset --chip esp32s3 --port PORT --non-interactive`, `stty -f PORT 115200 raw -echo`, `timeout 70 cat PORT > LOG`. Do not use `espflash monitor`: it hangs on this board. Read a log only through `LC_ALL=C sed 's/\x1b\[[0-9;]*m//g' LOG | LC_ALL=C grep -a TEXT`: the log has color codes, and plain grep misses lines. Keep the logs in `MAIN/local/layout-board-run/`, out of git.

Steps, with `REPO` as the checkout that holds the merged code:

1. Back up the 16 MB flash twice with `espflash read-flash --chip esp32s3 --port PORT 0 0x1000000 FILE`. `shasum -a 256` of both files must match. Keep the files in `MAIN/local/`, never in git: they hold the hotspot password.
2. Capture 70 s of the start log of the image on the board. This is the `hub-firmware` baseline. It must show `Hub core board firmware` and `hotspot password read from flash`. If it does not, flash the baseline first and capture again: `espflash flash --chip esp32s3 --port PORT --partition-table REPO/firmware/partitions.csv MAIN/local/ohs-layout-sizes/hub-firmware-baseline.elf`.
3. `just --justfile REPO/justfile --working-directory REPO bench s3-heltec-v4 --unattended --port PORT`. Then the owner runs the same with `--attended`. While `hello-hotspot` is on the board, the owner also posts a note on its page and sees it there: the bench does not ask for this. The bench flashes `hello-hotspot`, then `hub-firmware`.
4. The bench decides the country line, the hotspot line, a minute with no reset, the join, the join page and the leave. Decide every other rule for `hello-hotspot` from the `hello-hotspot-*.log` files in `REPO/bench/s3-heltec-v4/logs/`. Use a log with two heap lines for the heap rule: an attended log can end before 60 s. If none has two, flash `hello-hotspot` by hand and capture 70 s.
5. The board now runs `hub-firmware`. Capture its start for 70 s, then capture again with `timeout 300` while the owner does the phone steps below. Decide the `hub-firmware` rules from these two logs.

To repeat one image by hand: run `just bench-build NAME`, then `just bench-flash NAME PORT` (it keeps the LoRa Hub's partition table). End on `hub-firmware` before Step 5.

Pass rules for `hello-hotspot`:

- The hotspot line names `ohs-hello` with WPA2.
- `[wifi] country US, channels 1-11, 802.11d on`, no line "requested, but the radio reports", then `[web   ] radio country after start: US, channels 1-11, 802.11d on`.
- `[wifi] softap tx power set to Low (34 quarter-dBm)`, and no line `esp_wifi_set_max_tx_power(`.
- No reset or panic in 70 s, and no "full SocketSet".
- The heap lines at the start and at 60 s are within 1,024 bytes of 88,812 bytes free, the figure of 2026-12-20 (the same source, built then with the LoRa Hub's features).
- A phone joins with the password from the log, the join page opens by itself, a note posts and shows, and the phone leaves. The log shows the join and the leave.

Pass rules for `hub-firmware`:

- The password is read from flash. The hotspot line names WPA2. The country and power lines are as above.
- The lines `[store ] restored N messages from flash` and the contacts line have the baseline's counts, and `[mesh  ] companion ready` shows.
- No reset or panic. The heap line at the start is within 1,024 bytes of the baseline's, and the line at 60 s is within 4,096 bytes. The mesh traffic it hears moves the second one: in four logs of 2026-12-20 it was between 56,668 and 59,916 bytes.
- A phone joins, the join page opens by itself, `/messages` shows the old messages, and the phone leaves. The log shows the join, a DNS answer count above 0, `GET /messages` answered 200, and the leave.
- If a second device is at hand: both join, both open the join page and both leave.

If a rule fails:

1. Write the backup with `espflash write-bin --chip esp32s3 --port PORT 0 FILE`.
2. Check that the baseline log returns.
3. Record the failure in the session note.

After a pass: date the board record in `docs/hotspot-crates/README.md` with the commit, and the "Last full pass" row in `bench/README.md`.

## Later

- An ESP-IDF crate and its example (VISION.md, "The ESP-IDF version").
- Chips other than the ESP32-S3. Each needs a feature, an example that CI links, and a board record.
- The first publish: crate names, `publish = true`, versions on the path dependencies, docs.rs settings, `rust-version` on each crate, cargo-semver-checks, and a release recipe.
- Split CI jobs with `ci-CHECK` recipes.
- A repo of its own, with one `[workspace.package]` version and its own fuzz project. Three things tie the ohs crates to the LoRa Hub until then: `ohs-versions` reads `firmware/Cargo.lock`, `bench-flash` uses `firmware/partitions.csv`, and `dns_question` is in the fuzz project of both.
- The features of roadmap steps 3 (the hub library and `hello-hotspot`) and 4 (mesh as an add-on crate).
- Two open items from the 0.1 reviews: the request body limit for non-Latin text, and a fuzz target for the whole request exchange (`read_request`).
- A fuzz target for the DHCP server.
