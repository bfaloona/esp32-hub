# ohs 0.1 (offline hotspot crates, first integration) implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Reviewed: 2026-12-19, Claude: a self-review, then the advisor's review, then a copy review. Later on 2026-12-19, a Fable review checked the plan against the code and the crate sources (`local/offline-hotspot-auth/ohs-plan-fable-review.md`, findings R-1 to R-23). This version applies all of its findings. The owner answered R-13 (security default) and R-6 (head limit on the Mac). The owner approved this version on 2026-12-19.

**Goal:** Version 0.1 of the offline hotspot crates proves that the layers fit together. A host-tested `no_std` core, a Mac runtime crate and an esp-hal runtime crate serve the same page code. The LoRa Hub, a hello app and the Mac simulator use them. The hello app runs both on the Mac and on the board, and the Heltec V4 passes one dated board run.

**Architecture:** The hotspot code moves out of `crates/hub-logic` and `firmware/src/{web,dns}.rs` without a rewrite. It goes into three new crates under `crates/`. `ohs-core` (`no_std`, alloc) holds the request and response types, the HTTP head parser, the form parser, an HTML escape, the captive-portal rules, the password, the DNS answer, the lease list and an async request exchange over `embedded-io-async` traits. `ohs-std` runs that exchange on tokio sockets on the Mac. `ohs-embassy` runs it on esp-radio and embassy-net. The page code implements an `App` trait. Three apps implement it: the hub's `Hub`, `Hello` in a small crate `ohs-hello`, and a test app. hub-logic re-exports every moved item at its old path, so the firmware, hub-sim and fuzz paths stay valid.

**Tech Stack:** Rust 2024. Host: Rust 1.100.1, tokio 1, embedded-io-adapters 0.7.0 (`tokio-1`), embassy-futures 0.1.2 (test executor). Board: toolchain esp-1.97, esp-hal =1.2.3, esp-radio 1.0.0-beta.1, esp-rtos 0.4.0, embassy-net 0.9, edge-dhcp 0.8, edge-captive 0.8.1, edge-nal 0.7, edge-nal-embassy 0.9, embedded-io-async 0.7.0. The board numbers are the manifest floors; `firmware/Cargo.lock` holds embassy-net 0.9.1, edge-dhcp 0.8.1 and edge-nal-embassy 0.9.1.

**Spec:** the vision page, `MAIN/local/offline-hotspot-auth/hub-vision.md` (git-ignored). Task 1 commits it as `docs/hotspot-crates/VISION.md`, and later tasks cite that path. Owner decisions: `MAIN/handoff/2026-12-19-offline-hotspot-auth.md`, sections "Owner answers to the Fable questions", "Vision answers" and "ohs 0.1 plan".

## Branch and merge

Two names stand for folders on the owner's Mac: `MAIN` is the main checkout of this repo, and `W` is the sibling worktree `esp32-hub-wt-ohs-0-1` next to it. `PORT` is the Heltec V4's serial port; the handoff note names it.

Task 0 commits this plan on `main` and makes the worktree `W` on the branch `hotspot-crates/ohs-0-1`. Every later task commits there. Merge to `main` (fast-forward) only after Task 12 passes, and follow the shared-checkout rules in `~/.claude/CLAUDE.md` first. If Task 12 fails, restore the board (Task 12, "Way back"), and leave the branch unmerged with a note in the handoff.

`local/` and `handoff/` are git-ignored, so the worktree does not have them. Every path into them in this plan starts at `MAIN/`. Board backups and logs stay there.

## Status

- [x] Task 0: Commit the plan and make the worktree
- [x] Task 1: Vision page in the repo
- [x] Task 2: `ohs-core` crate with the request types, HTTP head and form parsers
- [x] Task 3: Captive-portal rules, the HTML escape and the `App` trait
- [x] Task 4: Password and flash record
- [x] Task 5: DNS answer and lease list
- [x] Task 6: The request exchange over `embedded-io-async`
- [x] Task 7: `ohs-std` (the Mac runtime) and `ohs-hello` (the hello app)
- [x] Task 8: hub-sim on `ohs-std`
- [x] Task 9: `ohs-embassy`, the esp-hal runtime, and the LoRa Hub on it
- [x] Task 10: `hello-hotspot`, a second firmware with no radio
- [x] Task 11: README, release proof table, changelog, trackers, docs
- [ ] Task 12: Board run on the Heltec V4

## Scope of 0.1

In: the four crates (`ohs-core`, `ohs-std`, `ohs-embassy`, `ohs-hello`); the LoRa Hub firmware, hub-sim and a hello firmware as users; host tests, a fuzz target and one board run; the LoRa Hub's hotspot password on by default.

Out (later versions):
- The ESP-IDF crate and the P4 hub (VQ-3, ESP-IDF version: esp-hal first).
- Hardware add-on crates such as the radio and the screen (VQ-4, add-ons: hardware first, but after 0.1 shows the split between the core and the runtimes holds). Also page bundles.
- The page router, the posting rules and the message log. The vision puts them in the core, but in 0.1 they stay in hub-logic.
- WPA3, uploads and admin at the device.
- A repo of its own (Q-4, repo shape: the crates move out when a second firmware uses them), a crates.io release and a ThinkNode M2 run.
- The vision's heap-budget test (a test that fails when the core goes over the smallest board's heap). Task 12 records free heap by hand instead.
- `scripts/release.sh` stays unchanged: it checks only the root and firmware versions, and 0.1 makes no release.

## Global constraints

- The working name is `ohs` (offline hotspot). The owner chose a name of the crates' own (VQ-1, name), and none is picked yet. Renaming `ohs-` is the one open rename before any publish.
- Each new crate sets `version = "0.1.0"`, `publish = false`, `license = "MIT OR Apache-2.0"` and `edition = "2024"`, plus `[lints] workspace = true` where the crate is a root member. Do not inherit the workspace's `license = "MIT"` or `version = "0.1.0-alpha.1"`. Each crate folder holds `LICENSE-MIT` and `LICENSE-APACHE`. Copy the Apache-2.0 text from `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/embedded-io-adapters-0.7.0/LICENSE-APACHE`; it is the standard text with no project name. `LICENSE-MIT` is the repo's `LICENSE`, with the same copyright line.
- Every file that code moves from has only the owner's commits. This was checked on 2026-12-19 with `git log --format='%an' -- <file>` for `firmware/src/web.rs`, `firmware/src/dns.rs`, `firmware/src/bin/main.rs` and `crates/hub-logic/src/{http,form,hotspot,pages,send_rules,message_log}.rs`. Rerun the check for any other file before moving code from it (Q-8, license).
- `ohs-embassy` keeps the credit line "Built on the esp-radio access point example at tag `esp-radio-v1.0.0-beta.1` (esp-rs/esp-hal, `examples/wifi/embassy_access_point`, MIT or Apache-2.0)."
- Move the code, do not rewrite it: behavior stays the same. Moved tests move with their code and pass with only their paths changed. A task that changes behavior says so in its own text.
- hub-logic re-exports each moved item at its old path: `hub_logic::http`, `hub_logic::form`, `hub_logic::hotspot`, `hub_logic::{Method, Request, Response}`, `hub_logic::send_rules::PhoneKey`, `hub_logic::pages::HOTSPOT_ADDRESS`, and `hub_logic::message_log::{Flash, WRITE_BYTES, SECTOR_BYTES}`.
- **`ohs-core` is `#![no_std]` with `alloc`.** `just no-std` checks it for `thumbv7em-none-eabi`. It must not depend on embassy-time.
- **esp32s3 only** in 0.1. `ohs-embassy` sets the `esp32s3` features itself. esp-hal asks a library to leave the chip to the application; this is a known shortcut for 0.1.
- Keep these rules as named constants, with their comments: sockets = `WEB_TASKS + 3` (`WEB_TASKS = 2`); the DHCP `Server` is built outside its retry loop; DNS answers only questions (QR bit clear); `REQUEST_DEADLINE` 10 s; `FLUSH_DEADLINE` 5 s; `MAX_LEASES` 16; DNS `TTL` 30 s; DNS `MESSAGE_BYTES` 512; `MAX_HEAD_BYTES` 1024; `MAX_BODY_BYTES` 1024.
- Security (owner, 2026-12-19, R-13 (security default), from Q-9 (what auth covers): "secure WPA2 is the default"). `ohs-core`'s `Security` has no `Default`: each firmware chooses. The README and `hello-hotspot` show WPA2 first and call open "available". The LoRa Hub's build feature `hotspot-password` becomes a default feature (Task 9). An open LoRa Hub build needs `--no-default-features`.
- **Three lock files** build with `--locked`: root `Cargo.lock`, `firmware/Cargo.lock` and `fuzz/Cargo.lock`. Each task's file list names the lock files it changes; commit them in the same commit. `ohs-embassy` adds no fourth: it is a member of the firmware workspace (Task 9), which has no Dependabot entry (`.github/dependabot.yml`).
- Use the conventional commit format. Run `just ci` before each commit. Stage explicit paths only.
- Test fixtures use invented passwords. No real password, serial log or flash image in a commit.

## Review focus

1. **A request that arrives a few bytes at a time** (slow Wi-Fi): the exchange keeps reading until the head and body are in. Task 6 test `a_head_split_over_three_reads_is_read_whole`.
2. **A phone that sends a head with `Content-Length` and then closes:** the exchange ends with `Closed`, never a hang or a half request, and the board logs nothing for it. Task 6 test `a_body_cut_short_is_closed`.
3. **A 17th phone on a full lease list:** the new phone gets in, and the first entry in the list goes. That is the oldest only for the first drop, because the list's remove moves its last entry into the free place. Task 5 test `a_full_list_drops_the_first_entry_for_a_new_phone`.
4. **A DNS response, or a packet too short or too damaged to parse, on port 53:** no reply. A 12-byte packet of junk with the QR bit clear does get a reply, as today. Task 5 tests `a_response_gets_no_answer` and `a_packet_too_short_or_cut_gets_no_answer`.
5. **A `Host` header with a port, in upper case, or an IPv6 literal** (`192.168.4.1:80`, `EXAMPLE.COM`, `[::1]:80`): classified without a panic. The hub's own address with a port is not another host. Task 3 test `host_forms_are_classified`.

---

### Task 0: Commit the plan and make the worktree

**Files:**
- Add: `docs/hotspot-crates/ohs-v0-1-plan.md` (on `main`)

- [x] **Step 1:** Run ListAgents and `git -C MAIN status` (shared-checkout rules). Stage only this plan.
- [x] **Step 2: Commit** on `main`: `docs: add the ohs 0.1 implementation plan`.
- [x] **Step 3: Run** `git -C MAIN worktree add -b hotspot-crates/ohs-0-1 W main`. Expected: the worktree exists, and `git -C W log -1` shows the plan commit.
- [x] **Step 4:** Add the worktree path and the branch to the handoff note.

### Task 1: Vision page in the repo

**Files:**
- Create: `docs/hotspot-crates/VISION.md` (from `MAIN/local/offline-hotspot-auth/hub-vision.md`)
- Modify: `docs/projects.md` (the "Under all three" section links the vision and this plan)

- [x] **Step 1:** Copy the vision page. The repo is public, and the owner chose not to post the rustyfarian message (2026-12-19). So the name line in "Settled Questions" reads, in full: "**The name and the family (2026-12-19).** A name of its own; the working name is `ohs` (offline hotspot) until one is picked. `rustyfarian-hub` only if the rustyfarian maintainer welcomes it."
- [x] **Step 2:** Run the `copy-review` skill on `docs/hotspot-crates/VISION.md` with the register its path rule gives (`tech` for `docs/**`). Apply the clean fixes.
- [x] **Step 3:** Check that no line names a private folder, host or person (Private Data).
- [x] **Step 4:** Show the owner the page and get his OK on the text. A subagent stops the task here and hands it back: only the owner can give this OK.
- [x] **Step 5: Commit** `docs: add the vision of the offline hotspot crates`.

### Task 2: `ohs-core` with the request types, HTTP head and form parsers

**Files:**
- Create: `crates/ohs-core/{Cargo.toml,LICENSE-MIT,LICENSE-APACHE,src/lib.rs,src/request.rs}`
- Move: `crates/hub-logic/src/http.rs` to `crates/ohs-core/src/http.rs`; `crates/hub-logic/src/form.rs` to `crates/ohs-core/src/form.rs` (with their tests)
- Modify: root `Cargo.toml` (member `crates/ohs-core`); `crates/hub-logic/Cargo.toml` (dependency `ohs-core = { path = "../ohs-core" }`); `crates/hub-logic/src/lib.rs`, `pages.rs`, `send_rules.rs` (re-exports); `justfile` recipe `no-std` (add `-p ohs-core`); `Cargo.lock`, `fuzz/Cargo.lock`, `firmware/Cargo.lock`

**Interfaces:**
- Produces in `ohs_core` (crate root, from `request.rs`): `enum Method { Get, Post }`; `struct Request<'a> { method, path: &'a str, body: &'a str, host: Option<&'a str>, phone: PhoneKey }` with `Request::get(path)`; `struct Response { status: u16, content_type: &'static str, location: Option<&'static str>, body: String }`; `enum PhoneKey { Mac([u8; 6]), Ip([u8; 4]) }`. Same derives and doc comments as today.
- Produces `ohs_core::http::{Head, HeadError, parse_head, response_head, MAX_HEAD_BYTES, MAX_BODY_BYTES}` and `ohs_core::form::{field, FormError}`, unchanged. Update the module comment at the top of `http.rs` (lines 5-6 today), which names the hub.
- hub-logic: `pub use ohs_core::{http, form};` in `lib.rs`; `pub use ohs_core::{Method, Request, Response};` in `pages.rs` (and the crate root as today); `pub use ohs_core::PhoneKey;` in `send_rules.rs`.

- [x] **Step 1:** Create the crate with the Global Constraints manifest; `ohs-core` has no dependencies yet. Move the two files and the four types.
- [x] **Step 2: Run** `just test -p ohs-core`. Expected: the moved tests pass, among them `get_with_query_and_headers`, `refuses_what_the_hub_does_not_answer` and `form_plus_and_escapes_decode`.
- [x] **Step 3: Run** `just ci`. Expected: "All checks passed.", with the firmware and the fuzz target built on the old paths.
- [x] **Step 4: Commit** `refactor(ohs-core): move the request types, HTTP head and form parsers out of hub-logic`.

### Task 3: Captive-portal rules, the HTML escape and the `App` trait

**Files:**
- Create: `crates/ohs-core/src/captive.rs`, `crates/ohs-core/src/html.rs`, `crates/ohs-core/src/app.rs`
- Modify: `crates/ohs-core/Cargo.toml` (dev-dependency `rstest = { workspace = true }`), `crates/hub-logic/src/pages.rs` (`route` calls `captive`; `escape` calls `ohs_core::html::escape`), `crates/hub-logic/src/lib.rs` (`impl ohs_core::App for Hub`), `Cargo.lock`

**Interfaces:**
- Produces `ohs_core::captive`:
  - `pub const DEFAULT_ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);`
  - `pub const PROBE_PATHS: [&str; 7]`: the list in `pages.rs` today, with its comments.
  - `pub enum Captive { Probe, OtherHost }`
  - `pub fn classify(request: &Request, address: Ipv4Addr) -> Option<Captive>`: `Probe` for a GET of a probe path, checked first; `OtherHost` when `host` is set and its part before the first `:` does not parse as `address`; else `None`.
  - `pub fn redirect(location: &'static str) -> Response`: status 302, empty content type and body.
- Produces `ohs_core::html`: `pub fn escape(text: &str) -> String`, moved from `pages.rs` (`pub(crate) fn escape`, line 214 today) with its tests; and `pub fn see_other(location: &'static str) -> Response`, status 303 with an empty body, for the redirect after a POST, as the hub's `/post` answers (`pages.rs:558`).
- Produces `ohs_core::App`: `pub trait App { fn handle(&mut self, request: &Request) -> Response; }`
- hub-logic: `pages::HOTSPOT_ADDRESS` becomes `pub use ohs_core::captive::DEFAULT_ADDRESS as HOTSPOT_ADDRESS`. `route` keeps its "probe … redirected" log line, and `OtherHost` stays unlogged. `impl App for Hub` calls `Hub::handle`.

- [x] **Step 1: Write the failing tests** in `captive.rs`: `each_probe_path_is_a_probe` (rstest table over the seven paths); `a_post_to_a_probe_path_is_not_a_probe`; `host_forms_are_classified`: `192.168.4.1` gives `None`, `192.168.4.1:80` gives `None`, `EXAMPLE.COM` gives `OtherHost`, `[::1]:80` gives `OtherHost`, a missing host gives `None`; `redirect_has_no_body`. In `html.rs`: `see_other_is_a_303_with_no_body`.
- [x] **Step 2: Run** `just test -p ohs-core captive html`. Expected: FAIL to compile, because the modules do not exist yet.
- [x] **Step 3:** Move `PROBE_PATHS`, `is_probe` and `is_for_another_host` into `classify`, `to_start_page` onto `redirect`, and `escape` into `html`. Add `see_other`, the trait and the `Hub` impl.
- [x] **Step 4: Run** `just test`. Expected: PASS, with hub-logic's page tests unchanged.
- [x] **Step 5: Commit** `refactor(ohs-core): add the captive-portal rules, the HTML escape and the App trait`.

### Task 4: Password and flash record

**Files:**
- Move: `crates/hub-logic/src/hotspot.rs` to `crates/ohs-core/src/password.rs` (with its tests)
- Create: `crates/ohs-core/src/flash.rs`. It takes the `Flash` trait, `WRITE_BYTES`, `SECTOR_BYTES`, `crc32` and `crc32_parts` from `message_log.rs`, with the test `crc32_of_123456789_is_cbf43926` (`message_log.rs:324` today).
- Modify: `crates/hub-logic/src/lib.rs` (`pub use ohs_core::password as hotspot;`), `crates/hub-logic/src/message_log.rs` (uses and re-exports `ohs_core::flash::{Flash, WRITE_BYTES, SECTOR_BYTES}`, and calls `ohs_core::flash::{crc32, crc32_parts}`; `firmware/src/kept.rs:12` reads `SECTOR_BYTES` there)

**Interfaces:**
- Produces `ohs_core::password::{HotspotPassword, generate, Origin, load, screen_with_password}`, unchanged. `ohs_core::flash::{Flash, WRITE_BYTES, SECTOR_BYTES}` are public. `crc32` and `crc32_parts` are `pub` with `#[doc(hidden)]`, since hub-logic is their second user.
- Produces `ohs_core::Security<'a> { Open, Wpa2(&'a HotspotPassword) }` in `password.rs`, re-exported at the root. No `Default`.

- [x] **Step 1:** Move the code. The record format `HPW1` stays byte for byte: a board's kept password must still read.
- [x] **Step 2: Run** `just test`. Expected: PASS, among them `a_damaged_record_is_replaced_and_kept` (in ohs-core), `crc32_of_123456789_is_cbf43926` (in ohs-core) and `no_page_or_event_holds_the_hotspot_password` (stays in hub-logic).
- [x] **Step 3: Commit** `refactor(ohs-core): move the hotspot password and the flash record`.

### Task 5: DNS answer and lease list

**Files:**
- Create: `crates/ohs-core/src/dns.rs`, `crates/ohs-core/src/leases.rs`
- Modify: `crates/ohs-core/Cargo.toml` (`edge-captive = { version = "0.8.1", default-features = false }`, `edge-dhcp = { version = "0.8.0", default-features = false }`, `heapless = "0.9"`). edge-dhcp's default feature `io` pulls in embassy-time, which the core must not have. Also `Cargo.lock`, `firmware/Cargo.lock`, `fuzz/Cargo.lock`.

**Interfaces:**
- Produces `ohs_core::dns`: `pub const MESSAGE_BYTES: usize = 512;`, `pub const TTL: core::time::Duration` (30 s), `pub fn answer(query: &[u8], address: Ipv4Addr, out: &mut [u8; MESSAGE_BYTES]) -> Option<usize>`. It gives `None` when byte 2 is missing or has its top bit (QR) set, and `None` when `edge_captive::reply` fails. Both comments from `firmware/src/dns.rs` move with it.
- Produces `ohs_core::leases::Leases<const N: usize>` with `pub const fn new() -> Self`, `pub fn record(&mut self, ip: Ipv4Addr, mac: [u8; 6])` (the rules of `record_lease` today) and `pub fn phone_key(&self, ip: Ipv4Addr) -> PhoneKey` (`Mac` when leased, else `Ip`). Also `pub fn ack_lease(reply: &[u8]) -> Option<(Ipv4Addr, [u8; 6])>`, which reads a DHCP ACK with `edge_dhcp::Packet::decode`.

- [x] **Step 1: Write the failing tests.** In `dns.rs`, build the query bytes by hand, with a comment for each field. `an_a_question_gets_the_hub_address` (query `connectivitycheck.gstatic.com` A: the answer ends with `192.168.4.1`, TTL 30); `an_aaaa_question_gets_no_records`; `a_response_gets_no_answer` (same bytes, QR bit set); `a_packet_too_short_or_cut_gets_no_answer` (an empty slice, `[0; 3]`, and the A query cut in the middle of its name). In `leases.rs`: `a_leased_ip_gives_the_mac`; `an_unleased_ip_gives_the_ip`; `a_phone_with_a_new_ip_keeps_one_entry`; `a_full_list_drops_the_first_entry_for_a_new_phone` (`N = 16`, 17 phones); `ack_lease_reads_an_ack_and_skips_an_offer` (packets built with `edge_dhcp::Packet` and encoded).
- [x] **Step 2: Run** `just test -p ohs-core dns leases`. Expected: FAIL to compile.
- [x] **Step 3:** Implement `answer`, `Leases` and `ack_lease`.
- [x] **Step 4: Run** `just test -p ohs-core` and `just no-std`. Expected: PASS; `ohs-core` and hub-logic build for `thumbv7em-none-eabi`.
- [x] **Step 5: Commit** `feat(ohs-core): add the captive DNS answer and the lease list`.

### Task 6: The request exchange over `embedded-io-async`

**Files:**
- Create: `crates/ohs-core/src/exchange.rs`, `fuzz/fuzz_targets/http_head.rs`, `fuzz/seeds/http_head/` (two seeds: a GET and a POST with a form body)
- Modify: `crates/ohs-core/src/http.rs` (`parse_head_within`), `crates/ohs-core/Cargo.toml` (`embedded-io-async = "0.7.0"`; dev: `embassy-futures = "0.1.2"`), `fuzz/Cargo.toml` (`ohs-core` path dependency, a `[[bin]]` named `http_head`), `scripts/fuzz.sh` (a second argument names the target, default `packet`; the corpus and seed folders follow the target name; `-max_len` is 8192 for `packet` and 2048 for `http_head`), `justfile` recipe `fuzz` (a second argument, `target="packet"`, passed to the script), `Cargo.lock`, `firmware/Cargo.lock`, `fuzz/Cargo.lock`

**Interfaces:**
- Produces `ohs_core::http::parse_head_within(bytes: &[u8], max_head: usize) -> Result<Head<'_>, HeadError>`. `parse_head` calls it with `MAX_HEAD_BYTES`, so every caller of `parse_head` sees no change. This is the one new rule in the parser: the head limit is a parameter.
- Produces `ohs_core::exchange`:
  - `pub struct Received<'a> { pub method: Method, pub path: &'a str, pub body: &'a str, pub host: Option<&'a str> }` with `pub fn into_request(self, phone: PhoneKey) -> Request<'a>`.
  - `pub enum ExchangeError<E> { Closed, Io(E) }`. `Closed` means the phone closed the connection: the caller logs nothing for it, as today.
  - `pub const BUFFER_BYTES: usize = MAX_HEAD_BYTES + MAX_BODY_BYTES;`
  - `pub async fn read_request<'b, S: embedded_io_async::Read>(socket: &mut S, buf: &'b mut [u8], max_head: usize) -> Result<Result<Received<'b>, u16>, ExchangeError<S::Error>>`. It reads until `parse_head_within(.., max_head)` gives a head, then until the body is in. A read of 0 gives `Closed`. A head error gives `Ok(Err(status))`, and the caller answers it with `write_status`. A buffer that fills before the head ends, or a total larger than `buf`, gives `Ok(Err(413))`; it never reads into an empty slice. A body that is not UTF-8 reads as `""`, as today. The caller sizes `buf` as `max_head + MAX_BODY_BYTES`. The logic is `firmware/src/web.rs` `answer`, moved as it is.
  - `pub async fn write_response<S: embedded_io_async::Write>(socket: &mut S, response: &Response) -> Result<(), S::Error>`: `response_head`, then the body.
  - `pub async fn write_status<S: embedded_io_async::Write>(socket: &mut S, status: u16) -> Result<(), S::Error>`.
- Consumes: `http::parse_head`, `http::response_head` (Task 2).

- [x] **Step 1: Write the failing tests** with a test socket of the module's own: it reads from a list of byte chunks, one chunk per `read`, and it records writes. Run each test with `embassy_futures::block_on`, and pass `MAX_HEAD_BYTES` and a buffer of `BUFFER_BYTES` unless the test says otherwise. Tests:
  - `a_head_split_over_three_reads_is_read_whole`: `GET /messages HTTP/1.1\r\nHost: 192.168.4.1\r\n\r\n` in 3 chunks gives path `/messages` and host `192.168.4.1`.
  - `a_post_body_in_two_chunks_is_read_whole`: `Content-Length: 11`, body `name=a&x=bc`.
  - `a_body_cut_short_is_closed`.
  - `a_close_before_any_byte_is_closed`.
  - `a_put_gets_405`.
  - `a_head_longer_than_the_limit_gets_413`: 1100 bytes of head with no blank line.
  - `a_buffer_that_fills_gets_413`: a 64-byte buffer and a 100-byte head.
  - `a_long_head_within_the_set_limit_parses`: a 3000-byte head, `max_head` 8192, a buffer of `8192 + MAX_BODY_BYTES`.
  - `write_response_writes_head_then_body`: status line `HTTP/1.1 200`, `Content-Length` equal to the body length.
- [x] **Step 2: Run** `just test -p ohs-core exchange`. Expected: FAIL to compile.
- [x] **Step 3:** Implement `parse_head_within` and the three functions.
- [x] **Step 4:** Add the fuzz target `http_head`. It feeds the input to `parse_head`. When a head parses, it takes the body with `input.get(head.body_start..head.body_start + head.body_len)`, reads it with `from_utf8(..).unwrap_or("")`, and passes it to `form::field(body, "text")`. A plain slice could panic in the target itself.
- [x] **Step 5: Run** `just test -p ohs-core`, `just fuzz-build` and `just fuzz 60 http_head`. Expected: PASS; the fuzz run ends with no crash.
- [x] **Step 6: Commit** `feat(ohs-core): add the request exchange and an HTTP head fuzz target`.

### Task 7: `ohs-std` (the Mac runtime) and `ohs-hello` (the hello app)

**Files:**
- Create: `crates/ohs-std/{Cargo.toml,LICENSE-MIT,LICENSE-APACHE,src/lib.rs,tests/serve.rs,examples/hello.rs}`, `crates/ohs-hello/{Cargo.toml,LICENSE-MIT,LICENSE-APACHE,src/lib.rs}`
- Modify: root `Cargo.toml` (members `crates/ohs-std` and `crates/ohs-hello`), `justfile` recipe `no-std` (add `-p ohs-hello`), `Cargo.lock`

**Interfaces:**
- Consumes: `ohs_core::{App, Request, Response, PhoneKey, html, captive, form}`, `ohs_core::exchange::*` (Task 6).
- Produces `ohs_hello` (`#![no_std]`, alloc, depends only on `ohs-core`): `pub struct Hello { note: String }` with `Hello::new()` and `impl App for Hello`.
  - `/` (GET) shows the title "Hello from ohs", the last note and a form that posts to `/note`.
  - `/note` (POST) keeps the `text` field: cut to 80 characters first, then HTML-escaped with `html::escape`, so an escape is never cut in half. It answers `html::see_other("/")`.
  - A captive probe or another host gets `captive::redirect("http://192.168.4.1/")`.
  - Anything else gets 404.
- Produces `ohs_std`:
  - `pub struct ServeConfig { pub request_deadline: Duration, pub flush_deadline: Duration, pub max_head_bytes: usize }` with `Default` set to 10 s, 5 s and `MAX_HEAD_BYTES`.
  - `pub async fn serve<A: App + Send + 'static>(listener: tokio::net::TcpListener, app: Arc<std::sync::Mutex<A>>, config: ServeConfig) -> std::io::Result<()>`. It runs one tokio task per connection and answers one request per connection. It wraps the socket in `embedded_io_adapters::tokio_1::FromTokio`, sizes the buffer as `max_head_bytes + MAX_BODY_BYTES`, and holds the lock only for `App::handle`. A poisoned lock is taken back with `PoisonError::into_inner`, as hub-sim's `lock` does today. `Closed` is silent.
  - `pub fn phone_key(address: SocketAddr) -> PhoneKey`: `Ip` of an IPv4 peer, `Ip([0; 4])` otherwise.
- `ohs-std` dependencies: `ohs-core` path, `tokio = { version = "1", features = ["rt", "net", "time", "io-util", "macros"] }`, `embedded-io-adapters = { version = "0.7.0", features = ["tokio-1"] }` (`FromTokio` implements the 0.7 `Read` and `Write`, checked in its source). Dev-dependency: `ohs-hello` path.
- `examples/hello.rs`: serves `Hello` on `127.0.0.1:8091` with a `current_thread` runtime, for a look in a browser.

- [x] **Step 1: Write the failing tests.** In `ohs-hello`: `a_note_is_cut_then_escaped` (a note of 100 characters with `<` at place 79 shows 80 characters, and `&lt;` whole); `a_note_post_answers_303_to_the_start_page`; `a_probe_redirects_to_the_hotspot_address`. In `ohs-std/tests/serve.rs`, serve `Hello` on `127.0.0.1:0` and talk raw bytes over `tokio::net::TcpStream`. Every request carries the line `Host: 192.168.4.1`, except in the probe test, which sends `Host: connectivitycheck.gstatic.com`. Tests:
  - `a_get_gets_the_page`.
  - `a_probe_gets_a_302_to_the_start_page`.
  - `a_posted_note_shows_on_the_page`: `text=hi+there` gives 303, then `/` holds `hi there`.
  - `a_put_gets_405`.
  - `a_client_that_stalls_is_dropped_at_the_deadline`: `request_deadline` 200 ms; send half a head; the read sees the close within 1 s.
  - `two_phones_at_once_both_get_pages`.
- [x] **Step 2: Run** `just test -p ohs-hello -p ohs-std`. Expected: FAIL to compile.
- [x] **Step 3:** Implement `Hello`, `serve`, `phone_key` and the example.
- [x] **Step 4: Run** `just ci`. Expected: "All checks passed.", with `ohs-hello` in the no-std line.
- [x] **Step 5: Commit** `feat(ohs-std): serve an App on the Mac, with the hello app as its first user`.

### Task 8: hub-sim on `ohs-std`

**Files:**
- Modify: `crates/hub-sim/Cargo.toml` (drop `tiny_http`; add `ohs-std`; tokio gains `net` and `io-util`), `crates/hub-sim/src/main.rs`, `Cargo.lock`

**Interfaces:**
- Consumes: `ohs_std::{serve, ServeConfig, phone_key}` (Task 7). `Hub` implements `App` (Task 3).
- Produces in `main.rs`: `struct SimApp(Hub)` with `impl App for SimApp`. `handle` hands the hub the request with `host: None`, then calls `print_new(&mut self.0)`, as the tiny_http `serve` did after each request (`main.rs:143` today). A browser on the Mac sends `Host: 127.0.0.1:8090`, and the router would redirect it as another host, in a loop to `/`; tiny_http never passed the host. The traffic and node threads share `Arc<Mutex<SimApp>>` and reach the hub as `.0`; `lock` keeps its poison recovery.
- `main` stays synchronous. It binds a `std::net::TcpListener` on `127.0.0.1:{port}` first, so the port error and port 0 work as today. It reads the port from `local_addr()` for the start line, and sets the listener to non-blocking. Then it starts a thread that builds a `current_thread` tokio runtime and runs `serve` on `tokio::net::TcpListener::from_std(listener)`, with `ServeConfig { max_head_bytes: 8192, ..Default::default() }`. The owner chose 8192 on 2026-12-19 (R-6, head limit on the Mac): a desktop browser sends the cookies of every local dev server to `127.0.0.1`.

- [x] **Step 1: Write the failing test** `a_request_with_a_localhost_host_gets_the_page`: `SimApp` answers `GET /messages` with `host: Some("127.0.0.1:8090")` with status 200.
- [x] **Step 2:** Replace the tiny_http server as above. Keep the port error text: "Could not listen on port … Pick another port: scripts/sim.sh --port 8090". The traffic and node threads stay as they are. The simulator's body limit is now `MAX_BODY_BYTES` (1024, as on the board), not 4096. The `/board` and `/post` forms fit: the board already takes `/post` within this limit.
- [x] **Step 3: Run** `just test -p hub-sim` and `just ci`. Expected: PASS.
- [x] **Step 4: Check by hand:** run `just sim --port 8090` in the background, then `curl -si http://127.0.0.1:8090/generate_204` (expected `302` with `Location: /`) and `curl -s http://127.0.0.1:8090/messages` (expected the messages page).
- [x] **Step 5: Check in a browser** (Chrome DevTools tools): open `http://127.0.0.1:8090/`, `/messages` and `/post`, and post one message. Expected: each page loads, with no 413 and no redirect loop, and the terminal prints the event lines after each request.
- [x] **Step 6:** Stop the simulator by its process id.
- [x] **Step 7: Commit** `refactor(hub-sim): serve pages through ohs-std`.

### Task 9: `ohs-embassy`, the esp-hal runtime, and the LoRa Hub on it

**Files:**
- Create: `crates/ohs-embassy/{Cargo.toml,LICENSE-MIT,LICENSE-APACHE,src/lib.rs,src/dhcp.rs,src/dns.rs,src/web.rs}`. No lock file, toolchain file or `.cargo` folder.
- Modify:
  - root `Cargo.toml`: `exclude` adds `crates/ohs-embassy`.
  - `firmware/Cargo.toml`: `[workspace]` gets `members = [".", "../crates/ohs-embassy"]`; add the `ohs-embassy` path dependency; drop `edge-captive`, `edge-dhcp`, `edge-nal`, `edge-nal-embassy`, `static_cell`, `heapless` and `embedded-io-async`, which only `web.rs` and `dns.rs` use (keep `embassy-net` and `embassy-sync`); `[features]` gets `default = ["hotspot-password"]`.
  - `firmware/src/web.rs`: only the web task wrapper stays.
  - Delete `firmware/src/dns.rs`.
  - `firmware/src/lib.rs`, `firmware/src/bin/main.rs`: the start call, the spawns, and the heap log reads `ohs_embassy::DNS_ANSWERS`.
  - `firmware/Cargo.lock`.
  - `justfile` recipe `firmware`: add `cargo fmt --check --manifest-path ../crates/ohs-embassy/Cargo.toml`. The current lines that build or lint with no feature list now get `hotspot-password` by default. Add `cargo clippy --quiet --no-default-features --features teaching -- -D warnings` for the open build.
  - `docs/lora-hub/lora-hub-tracker.md` and `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`: PD-8 (hotspot password) records the owner's change of 2026-12-19, with the password now on by default.
- `crates/ohs-embassy/Cargo.toml`: under `[package]`, `workspace = "../../firmware"`. Dependencies, with the firmware's versions:
  - `ohs-core` (path).
  - `esp-hal = { version = "=1.2.3", features = ["esp32s3", "requires-unstable"] }`. The firmware turns on `unstable`.
  - `esp-radio = { version = "1.0.0-beta.1", features = ["esp32s3", "wifi", "unstable", "log-04"] }`.
  - `embassy-net = { version = "0.9.0", features = ["medium-ethernet", "proto-ipv4", "tcp", "udp"] }`.
  - `embassy-sync = "0.8.0"`, `embassy-time = "0.5.0"`, `embassy-executor = "0.10.0"`.
  - `edge-dhcp = "0.8.0"`, `edge-nal = "0.7.0"`, `edge-nal-embassy = "0.9.0"`.
  - `embedded-io-async = "0.7.0"`, `heapless = "0.9"`, `static_cell = "2.1.1"`, `log = "0.4.27"`.

**Interfaces:**
- Consumes: `ohs_core::{App, Security, captive::DEFAULT_ADDRESS, dns::answer, leases::{Leases, ack_lease}, exchange::*}`.
- Produces `ohs_embassy`:
  - `pub const WEB_TASKS: usize = 2;`
  - `pub type SharedApp<A> = embassy_sync::mutex::Mutex<CriticalSectionRawMutex, Option<A>>;`
  - `pub struct HotspotConfig<'a> { pub ssid: &'a str, pub security: Security<'a>, pub address: Ipv4Addr }`
  - `pub fn start(spawner: &Spawner, wifi: WIFI<'static>, seed: u64, config: &HotspotConfig) -> Stack<'static>`. It opens the hotspot and logs the start line, plus the password line for WPA2, as today. It spawns its own non-generic tasks: the net runner, the phone watcher, DHCP and DNS.
  - `pub async fn serve<A: App>(stack: Stack<'static>, app: &'static SharedApp<A>) -> !`. This is the accept loop of `firmware/src/web.rs` `serve`, using `exchange` with `MAX_HEAD_BYTES` and `LEASES`. `Closed` is silent and takes the abort path, as a read of 0 does today. An `Io` error logs the "connection error" warning. An empty `SharedApp` answers `write_status(503)`. Its doc comment says: "Spawn exactly `WEB_TASKS` tasks that run this: the socket set has room for `WEB_TASKS + 3`, and one more panics at start ('adding a socket to a full SocketSet')."
  - `pub static DNS_ANSWERS: AtomicU32`
  - Inside the crate: `const MAX_LEASES: usize = 16;` and `static LEASES: blocking_mutex::Mutex<CriticalSectionRawMutex, RefCell<Leases<MAX_LEASES>>>`, filled through `ack_lease` by the DHCP socket wrapper (`LeaseTap`, kept).
- The firmware keeps the generic part, because embassy tasks cannot be generic. In `firmware/src/web.rs`: `#[embassy_executor::task(pool_size = ohs_embassy::WEB_TASKS)] async fn web_task(stack, hub: &'static SharedHub) { ohs_embassy::serve(stack, hub).await }`. `SharedHub` becomes `ohs_embassy::SharedApp<Hub>`. `main.rs` calls `ohs_embassy::start`, then spawns exactly `WEB_TASKS` of `web::web_task`.

- [x] **Step 1:** Create the crate and move the code. Keep every comment on the kept rules (Global Constraints), and the credit line.
- [x] **Step 2:** Point the firmware at the crate. The SSID stays `esp32-hub`. The `hotspot-password` feature, now on by default, picks `Security::Wpa2`, and a build without it picks `Security::Open`.
- [x] **Step 3: Prove the lint reaches the crate:** add `let unused = 1;` to a function in `ohs-embassy`, then run `cargo clippy --quiet -- -D warnings` from `firmware/` with the esp exports loaded (as the `firmware` recipe does). Expected: FAIL on that line. Remove it.
- [x] **Step 4: Run** `just firmware`. Expected: each clippy and build line passes (the M2 build, the Heltec V4 build, the `hotspot-password` lint and the open lint), and the `ohs-embassy` format check passes. The RWX linker warning is old (seen 2026-12-12).
- [x] **Step 5: Run** `just ci`. Expected: "All checks passed."
- [x] **Step 6: Commit** `refactor(firmware): run the hotspot through ohs-embassy, password on by default`.

### Task 10: `hello-hotspot`, a second firmware with no radio

**Files:**
- Create: `firmware/src/bin/hello-hotspot.rs`
- Modify: `firmware/Cargo.toml` (a second `[[bin]]`; `default-run = "hub-firmware"` under `[package]`, so the `cargo run` of `docs/development.md:25` and `:205` still works; `ohs-hello` path dependency), `firmware/Cargo.lock`

**Interfaces:**
- Consumes: `ohs_embassy::{start, serve, HotspotConfig, SharedApp, WEB_TASKS}`, `ohs_core::{Security, password::generate}`, `ohs_hello::Hello` (Task 7).
- Produces: a binary that serves `Hello` on the SSID `ohs-hello` with WPA2. It makes a password at each start from the hardware random source, logs it on the serial port, and writes nothing to flash. Every 60 s, it logs free heap and `DNS_ANSWERS` in the format of the LoRa Hub's `log_heap`, plus one heap line at start.

- [x] **Step 1:** Write its `main`. Take these from `firmware/src/bin/main.rs`: the app descriptor `esp_bootloader_esp_idf::esp_app_desc!()` (line 50 today), `esp_backtrace`, the logger start (line 60), the heap setup, the `TrngSource` block and the esp-rtos start. Add its own `#[embassy_executor::task(pool_size = ohs_embassy::WEB_TASKS)]` wrapper over `serve` for `Hello`. It has no radio, screen, battery or flash code, and it needs no build features.
- [x] **Step 2: Run** `just firmware`. Expected: PASS; the existing `cargo build` and `cargo clippy` lines build and lint both binaries.
- [x] **Step 3: Commit** `feat(firmware): add hello-hotspot, an ohs firmware with no radio`.

### Task 11: README, release proof table, changelog, trackers, docs

**Files:**
- Create: `crates/ohs-core/README.md`
- Modify: `CHANGELOG.md`; `docs/lora-hub/lora-hub-tracker.md` (the backlog row of the hotspot crates); `docs/p4-hub/p4-hub-tracker.md` (the R3-1 (Wi-Fi hotspot) plan line names `ohs-core`); `docs/development.md:200` (names the moved code); `docs/lora-hub/two-board-hub/two-board-hub-architecture.md:73, 89, 136, 178` (lines 89, 136 and 178 name `tiny_http`)

- [x] **Step 1:** Write the README with these parts:
  - What the four crates are.
  - The `App` trait in five lines.
  - "Start a hotspot": the steps to serve one page, pointing at `firmware/src/bin/hello-hotspot.rs` for the board and `crates/ohs-std/examples/hello.rs` for the Mac. WPA2 is shown first, and open is "available".
  - How to run each check.
  - A "Release proof" table with the columns: check, command, result, date. It has one row per no-board check (`just ci` lines) and one board row per stack. The esp-hal row stays empty until Task 12, and the ESP-IDF row says "not in 0.1".
- [x] **Step 2:** Update the changelog (the crates, and the LoRa Hub password now on by default), the trackers and the two docs.
- [x] **Step 3:** Run the `copy-review` skill on the README, using its path register (`page`), and on the changed doc lines with theirs.
- [x] **Step 4: Commit** `docs: describe the ohs crates and their release proof`.

### Task 12: Board run on the Heltec V4

The owner watches this task. Follow the memories `wait-for-start-before-timed-bench-steps` (get ready, then ask the owner to type start), `native-usb-serial-log` (read the log with `stty` and `cat`) and `offline-on-node-hotspot` (Claude stops working while the Mac is on the board's network). The ThinkNode M2 run waits for its USB port (LQ-2, target board), and the tracker records it as pending.

Port: `PORT`. Folder for this run: `MAIN/local/ohs-0-1-test/` (main checkout, git-ignored). Images: `W/firmware/target/xtensa-esp32s3-none-elf/release/`.

**Way back (read before Step 3):** on any failed pass, run `espflash write-bin --chip esp32s3 --port PORT 0 MAIN/local/ohs-0-1-test/heltec-v4-before-ohs.bin`. Check that the baseline start log returns, record the failure in the handoff, and do not merge.

- [ ] **Step 1: Back up** the whole 16 MB flash (XR-7, save the image before each change): `espflash read-flash --chip esp32s3 --port PORT 0 0x1000000 MAIN/local/ohs-0-1-test/heltec-v4-before-ohs.bin`. Read it a second time to `...-check.bin`, and compare the two with `shasum -a 256`. Expected: equal hashes. Never commit the files: they hold the hotspot password.
- [ ] **Step 2: Baseline:** reset the board, which still runs `192a8fb`, and capture 70 s of log to `.../baseline-192a8fb.log`. Write down both heap lines: the start-up line and the 60 s line.
- [ ] **Step 3: Build** the release images from `firmware/` in the worktree: `cargo build --release --locked --bin hello-hotspot`, and `cargo build --release --locked --bin hub-firmware --features teaching,board-heltec-v4` (`hotspot-password` is on by default now).
- [ ] **Step 4:** With the antenna on and the owner's start, flash `hello-hotspot`, app only (no erase): `espflash flash --chip esp32s3 --port PORT --partition-table W/firmware/partitions.csv` with the `hello-hotspot` image. Capture 70 s of log. Pass: the start line names `ohs-hello` with WPA2, 0 resets or panics, and a heap line at start and at 60 s.
- [ ] **Step 5:** Owner's phone steps: join with the logged password; the join page opens by itself; post a note; reload and see it.
- [ ] **Step 6:** Flash `hub-firmware` with the same command and the `hub-firmware` image, app only (no erase): this step needs the password, messages and contacts kept in flash. Capture 70 s of log. Pass: the password is read from flash; the WPA2 hotspot opens; messages and contacts are restored; the companion is ready; 0 resets or panics. Each heap line must be within 2,048 bytes of the same line in the baseline: start-up with start-up, and 60 s with 60 s.
- [ ] **Step 7:** Owner's phone steps as in Q-6 (esp-hal version): the screen shows `Pass` and the message count; join with the password; the join page opens; the old messages are listed; leave.
- [ ] **Step 8:** Write the dated esp-hal row in the README's release proof table. Record the logs' paths in the handoff note (not in git).
- [ ] **Step 9: Commit** `docs(ohs-core): record the Heltec V4 run of 0.1`.
