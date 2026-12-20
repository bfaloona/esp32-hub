# rustyfarian access point start, Wi-Fi country, cargo-deny and cargo-audit: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Reviewed: 2026-12-20, Claude: a self-review, the advisor's review, a Fable review against the code and the crate sources (2 blocking findings: the firmware crates with no SPDX license, and the merge order of the deny.toml), then a copy review. The owner approved this version on 2026-12-20.

**Goal:** `ohs-embassy` starts its access point with the public `rustyfarian-esp-hal-network` 0.10.0 from crates.io and sets the Wi-Fi country to `US`; `just ci` runs cargo-deny and cargo-audit; and a `bench/` folder tries rustyfarian-bench on the two hotspot firmwares.

**Architecture:** Only the access point start and the network stack build in `crates/ohs-embassy/src/lib.rs` move to rustyfarian (`WiFiManager::init_softap_async`). DHCP (edge-dhcp), the captive DNS (`ohs_core::dns::answer`) and the web server stay in `ohs-embassy`. rustyfarian's access point stack has room for 4 sockets; `ohs-embassy` uses 5 today, the fifth being embassy-net's own DNS client socket that edge-nal-embassy's default features turn on. With those default features off, `ohs-embassy` needs 4: two web tasks, DHCP and DNS. cargo-deny and cargo-audit go on a second, independent branch.

**Tech Stack:** Rust 2024. Board: toolchain esp-1.97, esp-hal =1.2.3, esp-radio 1.0.0-beta.1, esp-rtos 0.4.0, embassy-net 0.9.1, embassy-sync 0.8.0, edge-dhcp 0.8, edge-nal 0.7, edge-nal-embassy 0.9.1, rustyfarian-esp-hal-network =0.10.0 (MIT OR Apache-2.0) with its `juggler` 0.10.0. Host: Rust 1.100.1. Tools: cargo-deny, cargo-audit (Homebrew locally, `taiki-e/install-action` in CI), rustyfarian-bench through `uvx`.

**Spec:** the goal prompt `MAIN/local/goal-rustyfarian-ap.md` and the handoff note `MAIN/handoff/2026-12-19-offline-hotspot-auth.md`, sections "rustyfarian fit study" and "Goal prompt for the fork" (both git-ignored). Owner decision of 2026-12-20, not reopened: no fork. The upstream crate starts the access point; edge-dhcp, edge-captive and the web server stay ours.

## Branch and merge

Names for folders and ports on the owner's Mac:

- `MAIN`: the main checkout of this repo.
- `W1`: the sibling worktree `esp32-hub-wt-rustyfarian-ap` on the branch `hotspot-crates/rustyfarian-ap`.
- `W2`: the sibling worktree `esp32-hub-wt-deny-audit` on the branch `ci/deny-audit`.
- `PORT`: the Heltec V4's serial port; the handoff note names it.
- `RF`: a read-only clone of rustyfarian-network at tag `v0.10.0`.

Both worktrees start at `42deec8`. The plan commit lands on `main` after the owner's OK; then run `git -C W1 merge --ff-only main` and `git -C W2 merge --ff-only main`. After that, `main` does not move until the merges.

Push each branch to `origin` when its last task passes review, so GitHub CI runs on it. Merge order: `ci/deny-audit` when its CI run passes; `hotspot-crates/rustyfarian-ap` after the board run and its CI run pass. W1 branches before `deny.toml` exists, and W1 adds rustyfarian and its dependencies to `firmware/Cargo.lock`. So after `ci/deny-audit` merges, W1 takes in `main` and passes `just ci` with `deny` and `audit` before its own merge (Task D1, Step 6). W1 then holds all of `main`, so its merge is a fast-forward. Each merge waits for the owner's choice in a dialog. A merge that conflicts leaves the branch unmerged.

Files both branches touch, and who changes which part:

| File | W1 changes | W2 changes |
|---|---|---|
| `justfile` | the `firmware` recipe (one check), new bench recipes at the end of the file | the `ci:` line, new `deny` and `audit` recipes after `fuzz-build` |
| `CHANGELOG.md` | one line at the end of `### Changed` | one line at the end of `### Added` |
| `crates/ohs-core/README.md` | the `ohs-embassy` row (line 13), "Start a hotspot" step 3 (line 38), the esp-hal row of "Release proof" (Task 3) | two rows after `just fuzz-build` in the checks table (line 82) |
| this plan | the "Status, branch W1" list and W1 task boxes | the "Status, branch W2" list and W2 task boxes |

`local/` and `handoff/` are git-ignored, so the worktrees do not have them. Every path into them starts at `MAIN/`. Board backups and logs stay in `MAIN/local/rustyfarian-ap-test/`.

## Status

- [x] Task P: Plan, reviews and the owner's OK (committed on `main`)

### Status, branch W1 (`hotspot-crates/rustyfarian-ap`)

- [x] Task 1: Spike, then the access point start through rustyfarian with the country
- [x] Task 2: Docs for the change
- [x] Task 3: Board run on the Heltec V4
- [x] Task 4: Bench trial with rustyfarian-bench

### Status, branch W2 (`ci/deny-audit`)

- [x] Task D1: cargo-deny and cargo-audit in `just ci` and in CI
- [x] Task D2: Docs for the checks

## What moves, what stays

| Code | Today | After |
|---|---|---|
| Access point config, `WifiController::new`, the static address and `embassy_net::new` with `StackResources` | `ohs-embassy/src/lib.rs:64-107` (44 lines) | `WiFiManager::init_softap_async` in rustyfarian; about 20 lines of `ohs-embassy` map `HotspotConfig` to `ApConfig` and log the start lines |
| The socket comment (`lib.rs:97-100`) and `RESOURCES` | `WEB_TASKS + 3` | a compile-time check `WEB_TASKS + 2 <= SUBSTRATE_SOCKET_COUNT` with a rewritten comment |
| `watch_phones`, `run_net`, the task spawns | `lib.rs:109-134` | stay |
| DHCP with `LeaseTap` | `dhcp.rs` (80 lines) | stays |
| Captive DNS and `DNS_ANSWERS` | `dns.rs` (51 lines) | stays |
| The accept loop `serve` | `web.rs` (85 lines) | stays; its doc comment (line 22) says `WEB_TASKS + 2` |
| The Wi-Fi country | not set (esp-radio applies `CN`) | `US`, from a new `HotspotConfig` field |

## Values against today's hotspot

| Setting | Today | After | Why |
|---|---|---|---|
| Station cap | 255 asked, clipped by esp-radio to 10 (17 key slots minus 7 for ESP-NOW) | `with_max_connections(10)` | The same cap as today; rustyfarian's default of 4 would turn away a fifth phone. |
| TX power | 20 quarter-dBm (5 dBm), set by `WifiController::new` | `TxPowerLevel::Low` (34 quarter-dBm, 8.5 dBm) | `Lowest` (2 dBm) is 3 dB below today and `Low` 3.5 dB above; `Low` keeps at least today's range and is rustyfarian's validated station default. `Medium` (13 dBm) is a change a desk-side run cannot judge, and esp-radio reports auth failures above about 16 dBm on some boards. |
| Country | `CN`, channels 1-13 | `US`, channels 1-11, 802.11d on | The owner's region. Channel 1 is in both. 802.11d stays at rustyfarian's default (on), so the beacon carries the country. |
| Channel | 1 | 1 (the `ApConfig` default) | Unchanged. |
| Start sequence | `WifiController::new` with the access point config: the radio starts once, as an access point | `WifiController::new` with esp-radio's default config starts the radio as a station; rustyfarian's `set_config` then stops it and restarts it as an access point, and sets the TX power after that restart | The country line prints before the restart, so ohs-embassy reads the country back after it, and Task 3 makes that line a pass rule. rustyfarian's TX power call is the only one after the restart, and its failure is only a warning, so Task 3 makes the TX power line a pass rule. Heap may move either way. |
| embassy-net features | edge-nal-embassy's `all`: also `proto-ipv6`, `medium-ip`, `multicast`, `icmp`, `dhcpv4-hostname`, `dns` | off; rustyfarian's `embassy` feature adds `auto-icmp-echo-reply` (and `dhcpv4`, which opens no socket with a static address) | The board now answers pings. IPv6 goes off; phones get no IPv6 address on this network today, so their captive check runs over IPv4 as before. Task 3's captive-page step proves it. |
| Network seed | the caller's TRNG value | rustyfarian's: microseconds since start | `init_softap_async` takes no seed. The seed feeds TCP sequence numbers and port choice. A guest who can predict them can inject into another phone's connection, but every guest holds the WPA2 key and can already read and inject (handoff note, "Key finding"), so this adds no new exposure on this network. Recorded as a risk. |
| Address | the caller's `address` (192.168.4.1 for both firmwares) | rustyfarian's `AP_IP` (192.168.4.1) | Fixed by the crate; a compile-time check holds it equal to `ohs_core::captive::DEFAULT_ADDRESS`. |
| Start log | the `ohs-embassy` hotspot line and password line | rustyfarian adds `[wifi] country US, channels 1-11, 802.11d on`, `[wifi] softap tx power set to Low (34 quarter-dBm)` and `[wifi] softap configured`, then the same two `ohs-embassy` lines | An open build also gets rustyfarian's open-network warning. |

## Global constraints

- No fork. `rustyfarian-esp-hal-network = { version = "=0.10.0", default-features = false, features = ["wifi", "esp32s3"] }` from crates.io, in `crates/ohs-embassy/Cargo.toml` only. Do not use, clone or push to https://github.com/bfaloona/rustyfarian-network.
- Never open an issue, pull request, discussion or comment on any rustyfarian repo.
- `ohs-embassy` keeps its public items `serve`, `SharedApp`, `WEB_TASKS`, `DNS_ANSWERS` and `HotspotConfig`. `start` and `HotspotConfig` change as Task 1 says; no other public item changes.
- edge-nal-embassy gets `default-features = false` with only the features `ohs-embassy` uses (`proto-ipv4`, `medium-ethernet`, `udp`). Nothing in the firmware's tree may turn on `embassy-net/dns`: an extra socket panics the board at start ("adding a socket to a full SocketSet").
- Pins: rustyfarian pins exact versions (`=`): esp-hal =1.2.3, esp-radio =1.0.0-beta.1, esp-rtos =0.4.0, esp-alloc =0.11.0, esp-bootloader-esp-idf =0.6.0, embassy-executor =0.10.0, embassy-net =0.9.1, embassy-time =0.5.1, embassy-sync =0.8.0. A comment beside the new dependency says so, and the esp-hal comment in `firmware/Cargo.toml` says that the next esp-hal move waits for a rustyfarian release that moves it.
- `ohs-embassy` keeps its credit line for the esp-radio access point example and adds one for rustyfarian-esp-hal-network (MIT OR Apache-2.0). No rustyfarian code is copied, so no license file is added.
- Three lock files build with `--locked`: root `Cargo.lock`, `firmware/Cargo.lock`, `fuzz/Cargo.lock`. Commit a changed lock file in the same commit.
- Conventional commits, explicit paths only, `git diff --cached --stat` before each commit, `just ci` before each commit. Each message ends with the `Co-Authored-By` line and has no session link.
- This repo is public. No real password, serial log, flash image, MAC address, port name or private folder name in a commit. Bench logs and results stay out of git (Task 4, Step 1).
- Firmware commands from outside `firmware/`: `cargo +esp-1.97 build --release --locked --manifest-path W1/firmware/Cargo.toml --config W1/firmware/.cargo/config.toml` with `--bin` and `--features`, after `. ~/export-esp-1.97.sh`. `espflash flash` always gets `--partition-table W1/firmware/partitions.csv`.

## Review focus

1. If a dependency change turns on `embassy-net/dns` (a hand update of meshcore-rs or the edge crates; Dependabot does not cover the firmware), the build passes and the board panics at start. Task 1, Step 6 adds a check to the `firmware` recipe that fails on it.
2. If rustyfarian lowers `SUBSTRATE_SOCKET_COUNT` or `ohs-embassy` adds a socket task, the build must fail, not the board. Task 1, Step 4 adds the compile-time check.
3. The open build (`--no-default-features`) uses `ApConfig::open` and gets rustyfarian's open-network warning; the start line says "open". The `firmware` recipe's open clippy line builds it; Task 3 does not flash it.
4. With a password shorter than 8 bytes, rustyfarian rejects it (`WifiError::ConfigureFailed`) and `start` panics. Both firmwares make 13-character passwords (`ohs_core::password`), so it cannot happen today; the `# Panics` doc of `start` names it.
5. With a fifth to tenth phone at once, the cap of 10 lets them join and the DHCP server (16 leases) gives each an address. Task 3 tries two phones only if a second device exists.

---

### Task P: Plan, reviews and the owner's OK

Main session. Write this plan; self-review it against the goal prompt; give it to a fresh Fable reviewer with the prompt and source paths; apply what it confirms; run the copy-review pipeline (register `tech`). Ask the owner in a dialog. After his OK, set line 5 to the review record and his approval, tick Task P, commit on `main` as `docs: add the rustyfarian access point plan`, and fast-forward W1 and W2.

---

## Branch W1: `hotspot-crates/rustyfarian-ap`

### Task 1: Spike, then the access point start through rustyfarian with the country

**Files:**
- Modify: `crates/ohs-embassy/Cargo.toml`, `crates/ohs-embassy/src/lib.rs`, `crates/ohs-embassy/src/web.rs:21-22` (doc comment), `firmware/Cargo.toml` (esp-hal comment only), `firmware/Cargo.lock`, `firmware/src/web.rs` (a `COUNTRY` constant), `firmware/src/bin/main.rs:45` (unused `HOTSPOT_ADDRESS` import), `:85-110` and the comment at `:215` ("the seed above"), `firmware/src/bin/hello-hotspot.rs:28` (unused `DEFAULT_ADDRESS` import) and `:63-79`, `justfile` (`firmware` recipe)

**Interfaces:**
- Consumes from rustyfarian (`rustyfarian_esp_hal_network::wifi`): `WiFiManager::init_softap_async(HalApConfig) -> Result<SoftApHandle, WifiError>`, `SoftApHandle { controller, stack, runner }`, `ApConfig::{wpa2, open}`, `ApConfig::{with_max_connections, with_tx_power, with_country}`, `ApConfigExt::with_ap_wifi_scheduler_running(WIFI<'static>)`, `TxPowerLevel::Low`, `Country`, `AP_IP`, `SUBSTRATE_SOCKET_COUNT`.
- Produces in `ohs_embassy`:
  - `pub use rustyfarian_esp_hal_network::wifi::Country;` so the firmware needs no direct rustyfarian dependency.
  - `pub struct HotspotConfig<'a> { pub ssid: &'a str, pub security: Security<'a>, pub country: Country }`. The `address` field goes: the stack's address is now `AP_IP`.
  - `pub fn start(spawner: &Spawner, wifi: WIFI<'static>, config: &HotspotConfig) -> Stack<'static>`. The `seed` parameter goes: rustyfarian seeds the stack itself, and an unused parameter fails clippy. `# Panics` adds: a WPA2 password under 8 bytes, and a country that does not allow channel 1.
  - The firmware: `pub const COUNTRY: ohs_embassy::Country` in `firmware/src/web.rs`, built with `Country::parse("US")` in a `const` `match` that panics at build time on an unsupported code; `hello-hotspot.rs` uses `hub_firmware::web::COUNTRY` by its full path (it has a `mod web` of its own).

- [x] **Step 1: Positive control on `main`.** In MAIN, with `. ~/export-esp-1.97.sh`: `cargo +esp-1.97 tree -e features -i embassy-net --manifest-path MAIN/firmware/Cargo.toml --config MAIN/firmware/.cargo/config.toml --features teaching,board-heltec-v4 --target xtensa-esp32s3-none-elf`. Expected: the output lists `embassy-net feature "dns"`. Save it to `MAIN/local/rustyfarian-ap-test/tree-main.txt`.
- [x] **Step 2: Spike: the dependency and the features.** Add the rustyfarian dependency with its pin comment. Set `edge-nal-embassy = { version = "0.9.0", default-features = false, features = ["proto-ipv4", "medium-ethernet", "udp"] }`. If that does not compile, add back other features one at a time, never `dns`, before you call the spike failed.
- [x] **Step 3: Spike: the start.** In `start`, replace the access point config, the controller and the stack build (`lib.rs:64-107`) with `init_softap_async`, mapping `Security::Wpa2(p)` to `ApConfig::wpa2(ssid, p.reveal())` and `Security::Open` to `ApConfig::open(ssid)`, then `.with_max_connections(10).with_tx_power(TxPowerLevel::Low).with_country(config.country).with_ap_wifi_scheduler_running(wifi)`, and `.expect("Wi-Fi starts")`. Keep the hotspot line (with "WPA2" for a password) and the password line, now with `AP_IP` in "pages at". Pass the handle's `controller` to `watch_phones` and its `runner` to `run_net`; DHCP and DNS get `AP_IP`. Make the API changes above. Update both callers: drop their seed values, drop `address` and add `country: COUNTRY`. Remove any import or dependency left unused (likely `static_cell`).
- [x] **Step 4: The compile-time checks** in `lib.rs`, each with a one-line comment: `const _: () = assert!(WEB_TASKS + 2 <= SUBSTRATE_SOCKET_COUNT, "...")` (two web tasks, DHCP and DNS; the comment says that embassy-net's `dns` feature would add a fifth socket at start, and that the board would panic) and `const _: () = assert!(AP_IP.to_bits() == ohs_core::captive::DEFAULT_ADDRESS.to_bits(), "...")`. Prove the first fires: set `WEB_TASKS` to 3, run `cargo +esp-1.97 build` for `hub-firmware`, expect a compile error naming the assert, then set it back to 2.
- [x] **Step 5: Spike gate.** Build both release images (Global constraints: `--bin hub-firmware --features teaching,board-heltec-v4`, and `--bin hello-hotspot`). Rerun Step 1's command on W1 and save it to `MAIN/local/rustyfarian-ap-test/tree-w1.txt`. Expected: both builds pass, and the tree has no `embassy-net feature "dns"`. If a build fails for a reason other than a typo, or `dns` is still on, stop: the main session asks the owner in a dialog. Do not add a fork.
- [x] **Step 6: The `dns` check in `just firmware`.** After the existing build lines, run `cargo tree --locked -e features -i embassy-net` for the default feature set into a shell variable (the recipe is `/bin/sh` with no `pipefail`, so a pipe would hide a failed `cargo tree`). Fail unless the output contains `embassy-net v`, then fail with a clear message when it contains `embassy-net feature "dns"`. Prove it: on a scratch edit that turns edge-nal-embassy's `dns` feature back on, `just --justfile W1/justfile --working-directory W1 firmware` fails with that message; undo the edit.
- [x] **Step 7: Sizes.** Record the app image size of both release images on W1 and on `main` (`espflash save-image --chip esp32s3` to `MAIN/local/rustyfarian-ap-test/`, then `ls -l`). Write the four sizes into the handoff note.
- [x] **Step 8: Run** `just --justfile W1/justfile --working-directory W1 ci`. Expected: "All checks passed."
- [x] **Step 9: Commit** `feat(ohs-embassy): start the access point with rustyfarian-esp-hal-network and set the country`, with the file list above.

The board proves the socket count, not the build. If the first flash in Task 3 logs "adding a socket to a full SocketSet", that is the stop-and-ask case: run "Way back", then ask the owner.

### Task 2: Docs for the change

**Files:**
- Modify: `crates/ohs-core/README.md:13` (the `ohs-embassy` row names rustyfarian-esp-hal-network for the access point start and the country), `crates/ohs-core/README.md:38-39` ("Start a hotspot" step 3: a `HotspotConfig` with the name, `Security::Wpa2(&password)` and a `Country`; the address is fixed at 192.168.4.1; line 39's "a random seed" goes, since `start` takes none), `CHANGELOG.md` (one line at the end of `### Changed`: the hotspot starts through rustyfarian-esp-hal-network, sets the country `US`, sends at 8.5 dBm, and takes up to 10 phones; "not yet tried" on a board, which Task 3, Step 9 replaces)

- [x] **Step 1:** Write the changes.
- [x] **Step 2:** The main session runs the copy-review pipeline on the changed lines, with the register its path rule gives, its own slug.
- [x] **Step 3: Run** `just ci` in W1. Expected: "All checks passed."
- [x] **Step 4: Commit** `docs(ohs-core): name rustyfarian for the access point start`.

After each code task: its reviews and `/simplify` on its commits, as the goal prompt says. After Task 2: the whole-branch Fable review, `/code-review high hotspot-crates/rustyfarian-ap`, fixes, `just ci`, then push W1's branch and watch its CI run.

### Task 3: Board run on the Heltec V4

Main session, with the owner present. Follow the memories `wait-for-start-before-timed-bench-steps`, `native-usb-serial-log` and `offline-on-node-hotspot`. The ThinkNode M2 is on hold: no M2 run.

Folder: `MAIN/local/rustyfarian-ap-test/` (git-ignored). Images: `W1/firmware/target/xtensa-esp32s3-none-elf/release/`. Log capture: `espflash reset --chip esp32s3 --port PORT --non-interactive`, then `stty -f PORT 115200 raw -echo` and `timeout 70 cat PORT > LOG`; strip colors with `LC_ALL=C sed 's/\x1b\[[0-9;]*m//g'` and search with `LC_ALL=C grep -a`.

The board runs `hub-firmware` built from `2240b6e`'s tree, and `git diff 7071fc2 main -- firmware crates` changes only `crates/ohs-core/README.md`. So the image on the board is `main`'s image, and its start log is the fresh baseline with no extra flash. The `hello-hotspot` heap baseline is `MAIN/local/ohs-0-1-test/hello-hotspot-7071fc2.log` (same code).

**Way back (read before Step 3):** on any failed pass rule, run `espflash write-bin --chip esp32s3 --port PORT 0 MAIN/local/rustyfarian-ap-test/heltec-v4-before-rustyfarian.bin`. Check that the baseline start log returns, record the failure in the handoff note, and do not merge.

- [x] **Step 1: Ask** in one dialog: is the Heltec V4 on PORT free, and is the LoRa antenna on. Wait for both answers.
- [x] **Step 2: Back up** the whole 16 MB flash: `espflash read-flash --chip esp32s3 --port PORT 0 0x1000000 MAIN/local/rustyfarian-ap-test/heltec-v4-before-rustyfarian.bin`, then a second read to `...-check.bin`; `shasum -a 256` both. Expected: equal hashes. Never commit them: they hold the hotspot password.
- [x] **Step 3: Baseline:** capture 70 s of the board's start log to `baseline-main.log`. Write down the password-from-flash line, the message and contact counts, and both heap lines (start and 60 s).
- [x] **Step 4:** After "Start" in the dialog "I'm ready. Start when you are watching the board.", flash `hello-hotspot` (app only, no erase) and capture 70 s to `hello-hotspot-w1.log`. Pass: the hotspot line names `ohs-hello` with WPA2; the line `[wifi] country US, channels 1-11, 802.11d on`, and no line "requested, but the radio reports"; after the restart, the line `[web   ] radio country after start: US, channels 1-11, 802.11d on`; the line `[wifi] softap tx power set to Low (34 quarter-dBm)`, and no line `esp_wifi_set_max_tx_power(`; 0 resets or panics (no "full SocketSet"); heap lines at start and at 60 s within 1,024 bytes of the `hello-hotspot` baseline.
- [x] **Step 5:** After "Start", flash `hub-firmware` (app only) and capture 70 s to `hub-firmware-w1.log`. Pass: the password is read from flash; the hotspot line names WPA2; the country and TX power lines as in Step 4; messages and contacts restored to the baseline counts; the companion is ready; 0 resets or panics; each heap line within 1,024 bytes of the same line in `baseline-main.log`.
- [x] **Step 6:** Phone steps, all in one message, with log capture started first (`timeout 300 cat PORT > hub-firmware-phone.log` in the background). Steps: join `esp32-hub` with the password on the screen; the join page opens by itself; open `/messages` and see the old messages; leave the hotspot. Then a dialog "Tell me when you are back on your own network" with each step as pass or fail. Pass in the log: "a phone joined the hotspot", a DNS answer count above 0 in the heap line, `GET /messages` answered 200 (the `teaching` event lines), "a phone left the hotspot", 0 panics.
- [x] **Step 7: Two phones.** Ask in a dialog whether a second device (a tablet or another phone) is at hand. If yes: both join, both open the join page, both leave; the log shows two join lines and two leave lines. If no: record "two-phone test not run" in the handoff note.
- [x] **Step 8:** Record the log paths, the heap figures and the result in the handoff note (not in git).
- [x] **Step 9 (on a pass):** In W1, set the `CHANGELOG.md` line's "not yet tried" to "Seen on the Heltec V4", and date the esp-hal row of the "Release proof" table in `crates/ohs-core/README.md`. Run `just ci`, then **commit** `docs(ohs-core): record the Heltec V4 run of the rustyfarian access point start`.

### Task 4: Bench trial with rustyfarian-bench

After Task 3 passes. The `stty` and `cat` run of Task 3 stays the proof; this task tries the tool. Record a bench-tool failure, but do not run "Way back" or hold the merge for it.

**Files:**
- Create: `bench/bench.toml`, `bench/README.md`, `bench/s3-heltec-v4/hello-hotspot.toml`, `bench/s3-heltec-v4/hub-firmware.toml`
- Modify: `.gitignore`, `justfile` (new recipes at the end)

**Interfaces:**
- The board key `s3-heltec-v4` is a local key: the rustyfarian-bench family catalog has no Heltec V4 (its `s3-heltec` is the V3).
- `bench/bench.toml`: `[commands]` `build = ["just", "bench-build", "{example}"]`, `flash = ["just", "bench-flash", "{example}", "{port}"]`; `[boards.s3-heltec-v4]` with `chip = "esp32s3"`, `name = "Heltec WiFi LoRa 32 V4"`, `checks = ["hello-hotspot", "hub-firmware"]` (in that order, so the board ends on `hub-firmware`). No `mac` in the file.
- `justfile`: `bench target *args` runs `uvx --from git+https://github.com/datenkollektiv/rustyfarian-bench@5173217539ca7ecdf04533473aa98a97d54c6959 rustyfarian-bench --repo . run "{{ target }}" {{ args }}` (commit of tag `v0.9.0`, the pin of rustyfarian-network v0.10.0; a comment names the tag); `bench-list`; `bench-detect`; `bench-build example` builds the release image (`hub-firmware` with `teaching,board-heltec-v4`); `bench-flash example port` runs `espflash flash --chip esp32s3 --port {{ port }} --partition-table firmware/partitions.csv` with that image and no monitor.
- Each check file: `examples = ["hello-hotspot"]` (or `hub-firmware`). Steps, each `arm = false`, each `reject` holding `PANIC|panicked|Guru Meditation|abort\(\)|WDT|full SocketSet`, and duration windows also `ESP-ROM:|rst:0x`: the country line; the hotspot line with `WPA2`; for `hub-firmware`, the password-from-flash line; a 60 s duration window; an attended step "Join the hotspot from a phone" expecting `a phone joined the hotspot`; a `confirm` "Did the join page open by itself?"; an attended step "Leave the hotspot" expecting `a phone left the hotspot`. The join and leave steps set `timeout = 240`: the default is 30 s, and `hello-hotspot` makes a new password at each flash.

- [x] **Step 1: The ignore lines first.** Add `bench/*/logs/`, `bench/*/results.jsonl` and `bench/bench.local.toml` to `.gitignore` and commit them as `chore: keep bench logs and results out of git` before any run: the logs hold the hotspot password line and the board's MAC. Prove it with `git -C W1 check-ignore -v bench/s3-heltec-v4/logs/x.log`.
- [x] **Step 2:** Write the four files and the recipes. Run `just --justfile W1/justfile --working-directory W1 bench-list`. Expected: both checks load with no hardware.
- [x] **Step 3:** Ask the owner in a dialog for his go on board detection (`espflash board-info` on each port resets whatever is on it). After his go, run `just bench-detect`.
- [x] **Step 4:** After "Start" in the ready dialog, run `just bench s3-heltec-v4 --unattended --port PORT`. Then the owner runs the attended half himself with `! just --justfile W1/justfile --working-directory W1 bench s3-heltec-v4 --attended --port PORT`, because its `confirm` steps read his keyboard. Record each verdict.
- [x] **Step 5:** Check `git -C W1 status --short` shows no log or results file. Copy `W1/bench/s3-heltec-v4/logs/` to `MAIN/local/rustyfarian-ap-test/bench-logs/`.
- [x] **Step 6:** The board now runs W1's `hub-firmware` image. Re-prove it with one 70 s `stty` and `cat` start log (`hub-firmware-after-bench.log`), with the pass rules of Task 3, Step 5.
- [x] **Step 7:** `bench/README.md` gets usage, the git-ignore note and a "Last full pass" table with one row for `s3-heltec-v4`: the date only if both halves passed, otherwise `open`.
- [x] **Step 8: Run** `just ci` in W1, then **commit** `test(bench): try rustyfarian-bench on the two hotspot firmwares`. Push W1's branch again and watch its CI run.

---

## Branch W2: `ci/deny-audit`

### Task D1: cargo-deny and cargo-audit in `just ci` and in CI

**Files:**
- Create: `deny.toml`
- Modify: `justfile` (the `ci:` line; `deny` and `audit` recipes after `fuzz-build`), `.github/workflows/ci.yml` (the `taiki-e/install-action` step's `tool:` list)

**Interfaces:**
- `deny.toml` modeled on `RF/deny.toml`:
  - `[licenses] allow` lists exactly the licenses in the current root and firmware dependency trees (build the list from `cargo deny list` on each).
  - `[licenses.private] ignore = true` for this repo's unpublished crates.
  - `[[licenses.clarify]]` for the three crates with no SPDX license: `meshcore-fw-core` and `meshcore-ui` (git, no `license` field; their repo, the owner's `bfaloona/meshcore-rs`, is MIT, so `MIT` with the repo's `LICENSE` file at the pinned rev) and `u8g2-fonts` 0.8.0 (`license-file = LICENSE`; read the whole file, including any font licenses it names, and clarify with what it says). Any other crate with no license is a stop-and-ask case.
  - `[bans] multiple-versions = "warn"`.
  - `[sources] allow-registry` crates.io, `allow-git = ["https://github.com/bfaloona/meshcore-rs"]`, unknown registry and git `deny`.
  - `[advisories] ignore` holds an ID only when no fixed version exists, each with a comment naming the dependency chain (from `cargo tree -i`) and when to review it (rustyfarian-ci `conventions/ci.md`).
- `just deny`: `cargo deny check --config deny.toml` for the root workspace, then `cargo deny --manifest-path firmware/Cargo.toml check --config deny.toml`. `cargo metadata` on the firmware manifest works with the host toolchain (`--locked --offline` ran from the root), so add an esp-toolchain skip only if the run proves one is needed. When cargo-deny itself is missing, print SKIPPED with the install command, and fail under `CI_NO_SKIP`.
- `just audit`: `cargo audit -f` on each of the six tracked lock files (`Cargo.lock`, `firmware/`, `fuzz/`, `p4-hub/base/`, `p4-hub/firmware/`, `p4-hub/sim/`), with the same `--ignore` IDs as `deny.toml` and the same reasons in comments; the same SKIPPED rule when cargo-audit is missing. `deny` covers the root and firmware workspaces only, as the goal asks; the P4 projects are a later step.
- `justfile:2`'s install line adds `cargo-deny cargo-audit`.
- `ci: fmt lint test sim-build no-std p4-base firmware fuzz-build deny audit`. Both need the network for the advisory database; offline, `just ci` fails at `deny`, and the docs say so.
- Expect on the first run: RUSTSEC-2024-0436 (`paste` 1.0.15) and RUSTSEC-2024-0449 (`unsafe-libyaml` 0.2.11), both unmaintained, through `esp-backtrace` 0.20.0 in `firmware/Cargo.lock` (`RF/deny.toml` ignores both with the same chain).
- `ci.yml`: `tool: just,cargo-nextest,cargo-deny,cargo-audit` in the pinned `taiki-e/install-action` step. No other workflow change.

- [x] **Step 1:** `brew install cargo-deny cargo-audit`; check with `command -v cargo-deny cargo-audit`.
- [x] **Step 2:** Write `deny.toml` and the two recipes. Run `just --justfile W2/justfile --working-directory W2 deny` and `... audit`. Record each advisory they report, with its chain, in the handoff note. Ignore one only as the Interfaces say; otherwise update the crate if a fixed version exists within the pins, or stop and ask the owner.
- [x] **Step 3: Prove each check bites:** remove `MIT` from the allow list; expect `just deny` to fail on a license; restore it. Write a scratch lock file in the session scratchpad (outside the repo) that names a crate version with a known advisory (for example `smallvec` 0.6.9, RUSTSEC-2019-0009), run `cargo audit -f` on it, and expect a failure naming that ID.
- [x] **Step 4:** Update `ci.yml` and the `ci:` line.
- [x] **Step 5: Run** `just --justfile W2/justfile --working-directory W2 ci`. Expected: "All checks passed." **Commit** `ci: check licenses, sources and advisories with cargo-deny and cargo-audit`.
- [x] **Step 6 (after `ci/deny-audit` merges, before W1's merge):** `git -C W1 merge main` (a merge commit), then `just --justfile W1/justfile --working-directory W1 ci`. A new license (rustyfarian and juggler are `MIT OR Apache-2.0`) or advisory goes into `deny.toml` on W1 as a `fix(ci):` commit. Push W1 and watch its CI run.

### Task D2: Docs for the checks

**Files:**
- Modify: `docs/development.md` ("Continuous integration": cargo-deny and cargo-audit run in `just ci`, need the network, and are installed with `brew install cargo-deny cargo-audit`; the rustyfarian-ci rules this repo follows), `crates/ohs-core/README.md` (two rows after `just fuzz-build` in the checks table), `CHANGELOG.md` (one line at the end of `### Added`)

The rustyfarian-ci rules taken (`conventions/ci.md`, read 2026-12-20):

- Every workflow sets `permissions: contents: read` and a canceling `concurrency` group (already true).
- Every job sets `timeout-minutes` (already true).
- No `curl | sh` installs; tools come from `taiki-e/install-action`.
- An advisory is ignored only with its chain and a review point.

Not taken, each with its reason in the docs:

- The reusable `host-checks.yml` workflows and the moving `@v1` tag (actions here stay pinned by commit hash).
- The four-workflow split and the weekly audit schedule (each costs Actions minutes; one `just ci` run per push stays).
- Weekly Dependabot (stays monthly).

- [x] **Step 1:** Write the changes.
- [x] **Step 2:** The main session runs the copy-review pipeline on the changed lines (`tech` for `docs/**`, the path rule's register for the others), its own slug.
- [x] **Step 3: Run** `just ci` in W2, then **commit** `docs: describe the cargo-deny and cargo-audit checks`.

After Task D2: the whole-branch review, `/code-review medium ci/deny-audit`, fixes, `just ci`, then push W2's branch and watch its CI run.

---

## Risks

- **Pins tie our versions to rustyfarian's releases.** Its exact pins (Global constraints) mean our next esp-hal or embassy move waits for, and comes with, a rustyfarian release that makes the same move.
- **Release pace.** rustyfarian-network makes breaking releases every one to three weeks. Each one is a deliberate update here: read its changelog for `init_softap_async`, `ApConfig`, `Country` and `SUBSTRATE_SOCKET_COUNT`, then rerun Task 3's pass rules.
- **Code we do not own.** The access point start is now rustyfarian's. To swap back, restore `crates/ohs-embassy/src/lib.rs` and `Cargo.toml` from the commit before Task 1 (`git show main:crates/ohs-embassy/src/lib.rs`), put `seed` and `address` back in the two callers, and drop the dependency.
- **Clock seed.** The network seed is now predictable from the start time (Values table). The risk is acceptable on a WPA2 network whose guests share the key; revisit it if WPA3 or a per-guest key arrives.
- **Heap and image size.** Task 1, Step 7 measures the image; Task 3 holds heap within 1,024 bytes of the fresh baseline.
- **The socket count is proved on the board only.** The compile-time check covers rustyfarian's constant; the `just firmware` check covers `embassy-net/dns`; a socket opened some other way would show only on the board.
