# RT-22: settings store on the display board

Status: board runs done 2026-12-17, on the display board (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3). Logs are under `local/p4-hub-stage-2/r2-2/` in the main checkout (not in git).

## Question

Can the display firmware keep named values across a reset (brightness, the four idle values, the hotspot's name and two secrets) in ESP-IDF's key-value store (NVS), without a stall on the screen, without losing a value to a reset in a write, and without harm to a store that a newer firmware wrote?

## Short answer

- Yes. NVS starts in 4 to 7 ms (`s1-a.log`, `script.log`) and costs about 2 KB of internal RAM. Values written in one boot read back in the next, through a reset and a deep sleep, and a factory reset returns them to the defaults.
- A write takes 1.1 to 1.5 ms on average, 0.6 ms at least, but about every 126th write erases a page, and that takes 39 to 47 ms. With 212 live entries it still took 45 ms at most. During a scroll that is a frame of 91 to 93 ms against 49 ms, so the firmware writes nothing while the screen is on, except when a slider is released or an idle time changes.
- A reset in the middle of a write left one of the two values every time: 20 of 20 boots for a number, and 20 of 20 for a number, a string and a blob together.
- esp-idf-svc 0.54.2 erases a string or blob key before it sets the new value, which loses the value to a reset between the two calls. The firmware calls NVS's own set for these.
- A store from a newer firmware is left as it is: the hub runs on defaults, shows a notice and writes nothing.

## What ran

| Run | Build | Result | Log |
|---|---|---|---|
| S1 (start-up) | test | `nvs: start: good in 4 ms`; `stats: used=0 free=504 available=378 total=504`; internal RAM 529 KB free before, 527 KB after. A cable flash keeps the store. | `s1-a.log`, `s1-b.log` |
| S2 (writer's stack) | test | The writer thread's stack is in internal RAM (`internal=true`), least free 2,656 of 4,096 bytes. | `s2.log` |
| S4 (budget) | test | 3,000 rewrites, 0 "full", in 3.1 s. The first "full" came at 378 live entries. | `s4.log` |
| S3 (write time and frames) | test, frame run `read` | 300 writes: average 1.3 to 1.5 ms, longest 42 to 47 ms. Frames with the writes: `render_avg_ms` 47.1 to 47.3, `render_max_ms` 91 to 93; without: 44.5 and 49. | `s3-1..3.log`, `before-read-1..3.log` |
| Full-store write time | test | With 212 live entries: 300 writes, average 1.1 ms, longest 45 ms, 3 over 5 ms, 0 errors. | `fulltime.log` |
| S5 (a reset in a write) | test | 20 resets inside a loop of number writes: 20 boots good, all values valid. | `s5-all.log` |
| S5b (a reset in a write, three types) | test | 20 resets inside a loop that writes a number, a string and a blob in turn: 20 boots good, all three values valid, no boot skipped the store. | `s5b-all.log` |
| Scripted test | test | Five boots: factory reset; set every value and both test secrets, and a probe key in `crash`; check every value; factory reset; check the defaults and the probe. `settings-test: PASS 5 of 5 boots`, five `power: build:` lines. No test secret value in the log (control: 15 `settings-test:` lines). | `script.log` |
| Faults | fault test | Seven store faults, each with its expected lines (table below). | `f-*.log`, `f2-*.log` |
| Kept values | test, then normal | After brightness 70 and a dim time of 45 s were stored: `brightness 70 (stored)`, then `idle: dimmed to 10 after 45 s`. | `keep.log`, `normal-1.log` |
| Deep sleep | power test, then normal | The wake logs `brightness 40 (deep sleep)`; the next normal boot logs `brightness 70 (stored)`. | `ptest2.log`, `normal-5.log` |

| Fault | What it does | What the log showed | Boots |
|---|---|---|---|
| `nvs-no-pages` | The start reports no free pages once. | The one allowed erase (189 ms), `state erased at start`, the "erased" notice, first frame. | 1 |
| `nvs-no-mem` | The start reports no memory. | `store not used this boot`, no erase, the notice, first frame. | 1 |
| `nvs-newer` | The start reports a store format from another ESP-IDF. | `store format is from another ESP-IDF, not used`, no erase, the notice, first frame. | 1 |
| `nvs-start-hang` | The main task spins inside the start. | Watchdog reset, then `the last start did not finish, store skipped`, first frame. | 2 |
| `nvs-full` | Every write reports no space. | `store full, bright not saved`, the value 60 still in RAM, no erase. | 1 |
| `settings-bad` | Stores a brightness of 5000, a dim time as a string and the hotspot password as a number. | `limited`, `wrong type, default used`, `secret hotspot-password unreadable`, then a factory reset and a first start. | 3 |
| `settings-newer` | Stores brightness 40 and a schema of 2. | `schema 2 is newer`, `brightness 100 (default)`, the notice, a set logs `not saved`, `used=4` in both stats lines, then a factory reset. | 3 |

## Budget and wear

The `nvs` partition holds 504 entries, 378 of them usable (one page stays empty). The ceiling for live entries is 378, less one page (126), less the largest value (18 entries for a 512-byte blob): 234.

| User | Namespace | Live entries allowed | Used by this item |
|---|---|---|---|
| Settings | `hub` | 48 | 9 |
| Secrets | `hubsec` | 12 | 6 |
| Crash record (R2-6) | `crash` | 48, no value over 512 bytes | 0 |
| Wi-Fi or BLE data (stage 3) | ESP-IDF's own names | 96 (a guess) | 0 |
| Namespace list | | 6 | 3 |
| Total | | 210 (ceiling 234) | 18 |

Wear, estimated and not measured: one page erase (one flash sector) for about every 126 entry writes. At an assumed 100,000 erases a sector (not from a data sheet), the store lasts about 15 to 37 million entry writes. This run used, by estimate, about 110,000 writes (most in the two loops of S5 and S5b) and about 900 erases, about 225 for each of the four sectors.

Lines of the normal build at the end (`normal-5.log`):

- `nvs: start: good in 5 ms`
- `nvs: stats: used=5 free=499 available=373 total=504 namespaces=2`
- `settings: start: brightness 70 (stored), dim 45 s, off 120 s, low 10 s, state good, schema 1`
- `mem: after build: internal free=256 KB (min 256 KB, largest 180 KB), psram free=31309 KB`

## Findings

- esp-idf-svc 0.54.2: `EspNvs::set_str` and `set_blob` erase the key before the set. NVS's own set writes the new item first. The firmware calls `nvs_set_str` and `nvs_set_blob` directly; run S5b checks it.
- A page erase blocks the flash for 39 to 47 ms, with 1 or 212 live entries. A frame during a scroll grows to 91 to 93 ms then.
- With the store's start before the board's bring-up, the touch controller was not found at either address in 2 of 3 power-on boots of the normal build, and on every boot whose store wrote before the bring-up. With the start after the bring-up, it was found at its first address on every boot measured (4 of 4, then every later run). The cause is not known.
- The first frame, by uptime, is drawn at 3,340 to 3,384 ms, against 3,336 ms before this item. The `first frame:` figure grew from 2,559 to 2,578 ms to 2,595 to 2,600 ms because the app starts earlier (`power: build:` at 745 to 785 ms against 777 ms), not because the screen is drawn later.
- Frame runs at the end: `ttf` 68.2 ms (`render_avg_ms`, 71 frames) against 68.3 ms. `read` 45.1 ms (107 frames) against 44.5 ms (108 frames): 0.6 ms more, 0.1 ms past the 0.5 ms limit of this comparison. The run writes nothing while the screen is on; the cause is not known.

## What changed in the firmware

- `base/src/settings.rs`: the key table with defaults and limits, the type check, the schema rule, the rest rule (a change waits 2 s without a new change, at most 10 s), batches with a write report, and the secret type, which never prints its value. 35 host tests.
- `firmware/src/platform/nvs.rs`: the start without the automatic erase, the start guard in RTC memory, one writer thread with a 6 KB stack in internal RAM, and the secret store. Strings and blobs go through NVS's own calls.
- The shell writes when the screen is off, before a deep sleep and before a restart. A slider release and an idle-time change are saved at once, at most once a second.
- The simulator keeps its settings in a text file (`--settings FILE`, `--set KEY=VALUE`).
- The demo's backlight slider starts at the stored value.

## What stays open

- OPEN-1: why the store's work before the board's bring-up made the touch controller go missing.
- OPEN-2: the 0.6 ms in the `read` frame run.
- OPEN-3: a power loss inside a factory reset (between the two namespace erases) or inside the start's erase. Neither was tested. A cut factory reset should leave the settings; the owner runs it again.
- OPEN-4: a start that hangs on every boot gives a working board every second boot, because the skip lasts one boot.
- OPEN-5: the `crash` namespace has no version key yet. R2-6 (crash record) adds one before it stores records.
