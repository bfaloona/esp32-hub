# P4 hub firmware: issues to investigate

Status: started 2026-12-17. It covers PRJ-1 (the P4 hub firmware) only. Each entry points to the research file that holds the evidence. The research file stays the record; this file is the list.

Order: what blocks planned work first, then faults with no known cause, then speed questions, then library faults that have a workaround.

| ID | Issue | Blocks | Source |
|---|---|---|---|
| BUG-1 | Both cores lock up in the low state with card traffic | Card work while the screen is off | RT-21 OPEN-9 |
| BUG-2 | Touch bus crash at the start: the fix is likely, not proved | Nothing; watch long runs | RT-21 OPEN-8 |
| BUG-3 | Hang at the start after a deep sleep, one wake in nine | Nothing now; a battery build that sleeps deep | RT-18 OPEN-6 |
| BUG-4 | The chip can refuse a light sleep after `OK SLEEP` went out | The link to a core board | RT-18 OPEN-4 |
| BUG-5 | A crash later than 30 s into each run never leads to a safe boot | Nothing; a reboot loop is possible | RT-18 OPEN-2 |
| BUG-6 | Card read speed differs from run to run (362 to 793 KB/s) | The reader's load time budget | RT-21 OPEN-3 |
| BUG-7 | The TrueType frame gets slower during a scroll (61 to 77 ms in 5 s) | R3-6 (offline reader) | RT-20 OPEN-1 |
| BUG-8 | The redraw after a wake takes 53 ms in the power test and 21 ms after a finger | Nothing | RT-17, "Stand-alone power" |
| BUG-9 | Stopping esp-hosted stops the whole SD controller and leaves a stale slot count | Nothing; worked around | `local/display-fw-fork-items.md` LIB-HOSTED-1, LIB-HOSTED-2 |
| BUG-10 | Dropping the Wi-Fi object after a radio stop panics in esp-idf-svc | Nothing; worked around | RT-21 (S1b, route A) |
| BUG-11 | A pin field of -1 on SD slot 0 routes pins wrong with no error | Nothing while no code sets -1 | RT-21 facts, F5 |
| BUG-12 | Settings store work before the board comes up loses the touch controller | Any new start-up work placed before `board_up` | RT-22 OPEN-1 |

## BUG-1: both cores lock up in the low state with card traffic

- Seen: the card test `P4_CARD_LOAD=idle` lists the root every 30 s. In the low state, two listings ran, then the interrupt watchdog reset the board. It happened again on the next boot (`local/p4-hub-touch-bus-crash/proof/idle-list.log`).
- Backtrace: core 0 in `mspi_timing_change_speed_mode_cache_safe`, waiting for core 1 to stop. Core 1 in `do_switch` of ESP-IDF's power manager.
- Likely cause, not checked: the storage task on core 1 starts a clock change while core 0 runs one.
- Not affected: the normal build. Its card polling stops with the screen, and it ran 470 s in the low state with no reset.
- Next step: hold a power management lock during each card operation, or move the storage task to core 0. Run the `idle` card test again. Search the ESP-IDF issues for `do_switch` with `mspi_timing_change_speed_mode_cache_safe`.

## BUG-2: touch bus crash at the start

- Seen once: a store access fault in `i2c_isr_receive_handler` after the touch bus stayed busy (`local/p4-hub-stage-2/r2-1/proof/open4-idle.log`).
- Fixed in `9d9000a`: the quick touch search reads 1 byte through a device handle in place of `i2c_master_probe`.
- Open: the crash was never reproduced on purpose, so the fix is likely, not proved.
- Next step: search the logs of each long run (R1-6, R2-5) for `i2c_isr_receive_handler` and for a touch search that fails at the start.

## BUG-3: hang at the start after a deep sleep

- Seen: one wake in nine hung at the start (RT-18, 2026-12-16).
- Done: every transfer on the touch bus has a time limit, and the board starts without touch and finds the controller later.
- Open: the hang did not come back in 30 wakes, so a real stuck bus has not met the limit on the board. The cause is not known.
- Next step: a long `deep-loop` fault run (hundreds of wakes) with a capture.

## BUG-4: light sleep refused after `OK SLEEP`

- Seen: the chip can refuse a light sleep after the board sent `OK SLEEP` on the link.
- Next step: find which wake source or lock refuses the sleep. The low-state line counts refused sleeps.

## BUG-5: a late crash never leads to a safe boot

- Seen in design: the boot record counts a crash as abnormal only in the first 30 s of a run. A crash at, for example, 45 s into every run resets forever and never starts the safe boot.
- Next step: decide a rule for a repeated late crash. R2-6 (crash record) is the natural place.

## BUG-6: card read speed differs from run to run

- Seen: 508 KB/s in the spike (32 KB buffer), then 793 KB/s and 362 KB/s in two runs of the service's 16 KB reads.
- Changed between the two service runs: the file, the test's poll period (5 ms, then 10 ms), and FatFs's file lock (off, then on for 4 files).
- Next step: change one of the three at a time. Measure at 40 MHz and 4 bits too.

## BUG-7: the TrueType frame slows during a scroll

- Seen: 61 to 77 ms a frame in 5 s of scroll. The run without kerning stays level, and the kerning cache size does not change it.
- Likely cause: the lookup of each kerning pair.
- Next step: timers inside Tiny TTF (a library patch).

## BUG-8: slower redraw after a wake in the power test

- Seen: the video chain comes up in 155 to 157 ms in both cases. The redraw takes 21 ms after a finger and 53 ms after the power test's touch stand-in.
- Cause: not looked into.
- Next step: compare what each build draws on its first frame after the wake.

## BUG-9: stopping esp-hosted stops the whole SD controller

- Seen: esp-hosted's shutdown calls `sdmmc_host_deinit()`, which stops every slot, slot 0 of the card too. After it, the controller reads "not up" but still counts one slot in use.
- Workaround: `hosted_stop` in `p4-hub/firmware/src/platform/storage.rs` unmounts the card first and refuses while the card holds slot 0. A later mount and a later esp-hosted start both work.
- Next step: a fork that calls `sdmmc_host_deinit_slot(1)`, if the workaround costs too much.

## BUG-10: Wi-Fi object drop panics after a radio stop

- Seen: with the Wi-Fi object kept across a radio stop and start, `start` gave `ESP_ERR_WIFI_NOT_INIT`. The object's drop then panicked in esp-idf-svc (`wifi.rs:1764`), a reset loop.
- Workaround: drop the Wi-Fi object before `hosted_stop`, and make a new one on the kept modem after `hosted_start` (route B).
- Next step: none, unless code needs to keep the object. Then report it to esp-idf-svc.

## BUG-11: a -1 pin field on SD slot 0 is not refused

- Seen in the source: the refusal at `sdmmc_host.c:690` (ESP-IDF 5.5.2) is in a branch that cannot run. A -1 in a pin field routes pins through the GPIO matrix to wrong pins with no error.
- Today: the code takes ESP-IDF's slot 0 default and sets no -1.
- Next step: a host test or an assert that fails if a slot 0 pin field is -1.

## BUG-12: start-up work before the board comes up loses the touch controller

- Seen on 2026-12-17 in R2-2 (settings store). With the store's start and load before `board_up`, the touch controller was not found at either address in 2 of 3 power-on boots of the normal build (`normal-2..4.log`). It was also lost on every boot whose store wrote before `board_up` (the first boots of `settings-bad` and `settings-newer`, and the full-time run).
- With the store's start after `board_up`, the controller was found at its first address in 4 of 4 power-on boots (`moved-1..4.log`) and in every later run.
- Nothing in `platform::start` touches the touch controller, so the cause is not known. It may be in the same family as BUG-2 (touch bus crash).
- Today: `main.rs` starts the store after `board_up` (commit `6e38b03` on `p4-hub/r2-2-settings-store`). Logs are in `local/p4-hub-stage-2/r2-2/`.
- Next step: add a fixed delay of 25 ms, then 500 ms, before `board_up`, with no flash work, to tell timing from flash activity.
