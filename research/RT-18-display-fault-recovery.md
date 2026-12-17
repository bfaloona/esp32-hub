# RT-18: Display firmware fault recovery

Status: code and board runs done 2026-12-16; the pause between resets and the touch bus limit added the same day (R1-5). Each fix ran on the display board (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3).

## Question

Which faults leave the display board dark or in a reset loop, and does the base firmware now recover from each of them by itself?

## Short answer

- A hang and an LVGL assert now reset the chip, as a panic did before, and the next boot logs the reason by name.
- The board counts abnormal resets in memory that a panic, a watchdog reset or a restart does not clear. After three in a row it starts without the optional parts (flash fonts, touch, link). When that boot has run 30 s, touch and the link come back.
- A missing touch controller, a corrupt font file and a link UART that does not open no longer stop the board. Each one is logged, and the board runs without that part.
- Every sleep has a wake timer. A sleep whose timer cannot be armed does not start, and the link answers `ERR sleep`.
- The touch controller lost its wake when the wake signal came 15 ms or less after the sleep command. The firmware now waits, checks the controller once a second, and resets it when it stops answering.
- A board with a dead panel still resets, because the panel is a required part. Since 2026-12-16 the resets slow down: once the safe boot has not helped, each boot waits 2 s, 4 s, 8 s and so on, up to 60 s (see "Pause between resets and the touch bus limit").
- Found in the last run: one wake from deep sleep in nine on this firmware hung in the touch driver at start. The watchdog reset the board after 5 s and the next boot was good (see "A hang at start after a deep sleep"). Since 2026-12-16 every transfer on the touch bus has a time limit of 50 ms.

## Method

Each fault has a build that makes it: the cargo feature `fault-test`, with the fault chosen at build time (`p4-hub/README.md`, "Fault test"). A fault at a set time happens 5 s after the first frame, on the first three boots after a power-on only. For each item the fault ran on the firmware before the fix where that was safe, and on the firmware after the fix. The serial logs are in `local/display-fw-1/` (not in git). The base's logic also has host tests that put the same failures into fake hardware: 65 tests, up from 26.

The serial adapter resets the chip by its reset pin at each flash and each capture. The chip reports that reset as a power-on.

## Results

IDs are those of the firmware survey of 2026-12-15 (`local/display-fw-survey-2026-12-15.md`).

| Item | Before | Now | Proof on the board | Stays open |
|---|---|---|---|---|
| RB-1 (a hang does not reset the board) | The task watchdog printed a warning every 5 s and did nothing. Only the idle tasks were watched. | The main task is watched. The main loop feeds the watchdog once each pass, and the flush feeds it once a second while a long draw runs. The watchdog resets the chip (`CONFIG_ESP_TASK_WDT_PANIC`). | Before, `g1/before-spin.log`: `Task watchdog got triggered` at 14.5 s, 19.5 s and 24.5 s, no reset. After, `g1/after-spin.log`: `task_wdt: Aborting.`, then `boot: reset reason 6 (task watchdog)`. A main task that waits forever, with both idle tasks running (`g1/after-block.log`): the same reset. | The watchdog's time is 5 s. A step at start with no flush in it that takes longer than 5 s would reset the board; the longest such step now is the app's build, 0.5 s. |
| RB-2 (an LVGL assert spins forever) | LVGL's assert handler was `while(1);`. With RB-1 open, the board hung. | The handler is `abort()`. | `g1/after-lv-assert.log`: `Asserted at expression: obj != NULL`, `abort() was called`, then `boot: reset reason 4 (panic)`. | The assert before the fix did not run on the board: the handler's source shows the loop. |
| Reset reason by name | `boot: reset reason 4` | `boot: reset reason 4 (panic)`. The platform layer also gives each reason a class: power-on, asked for, or abnormal. | Every log after the fix. | None. |
| MM-4 (main stack high-water mark) | Not logged. | Logged after the first frame and after 30 s. | `mem: main stack after the first frame: least free 12112 bytes`, `after 30 s: least free 11936 bytes`, of a 16384 byte stack. | None: about 4.4 KB of the stack is used. |
| Boot counter that survives a reset | None. | A record of four words in `.rtc_noinit` memory, with a magic number and a checksum: boots since power-on, and abnormal resets in a row. A run of 30 s clears the row, and so does the wake from a deep sleep. | `g2/resets.log`: after a panic the next boot found `1 0`, after a watchdog reset `2 1`, after a restart that the firmware asked for `3 2` (the row is kept, not raised). At 31.6 s: `healthy run, 2 abnormal in a row cleared`. | What the memory holds after a true power-on is not yet seen (see "For the owner"). After a pin reset it held four words of noise, which the checksum refused. |
| RB-3 (touch absent means a reboot loop) | No answer from the touch controller was a panic: a reset every 1.7 s. | The board runs without touch. It asks the bus for the controller every 10 s (about 1 ms), and does a full search with a reset once a minute. | Before, `g3/before-touch-absent.log`: a panic and a reset every 1.7 s. After, `s/touch-absent.log`: `GT911 not found`, first frame drawn, a full search at 54.7 s. `s/touch-late.log`: `GT911 at 0x14`, `touch: found` at 14.7 s. | The fault test acts an absent controller by asking two empty bus addresses. A controller with its cable pulled is not tested. |
| RB-5 (a corrupt font partition panics) | The parser checked the magic only. On the host, a file cut inside its table and a file with a wrong count both panicked. | The parser checks the count, the table, each offset and length, and the first bytes of each font. It returns the reason. The board logs it and runs with the fonts in the image. | `g3/after-font-cut.log`: `font blob in ota_1 refused: the table of 6 fonts does not fit`. `-count`: `font count 4294967295 is not 1 to 64`. `-offset`: `font 0 lies outside the blob`. Each boot drew its first frame. | The file has no checksum, so wrong bytes inside a font are not found here. LVGL's font engine reads them. The survey said that an offset plus a length could overflow. The old parser on the 64-bit host refused such an entry; on the 32-bit chip that case did not run before the fix. The new parser adds in 64 bits. |
| RB-4, part (init errors, and a safe boot) | Every failed step at start was a panic. | Touch, fonts and the link's UART return an error and the board runs without them. After three abnormal resets in a row, the next boot starts without all three. When it has run 30 s, it looks for the touch controller and opens the link again; the flash fonts come back at the next boot. | `r/panic-safe-boot.log`: three panics at 9.6 s, then `boot: 3 abnormal resets in a row: this boot starts without the flash fonts, touch and the link`, a first frame, and at 31.6 s `healthy run, 3 abnormal in a row cleared`, `GT911 at 0x5d`, `touch: found`. | The backlight, the panel and the draw buffer are required and still panic. A fault in them, or one that also happens in a safe boot, is a reset loop with no pause between resets. A crash that comes later than 30 s into each run is never counted as a row. |
| RB-7 (a sleep can have no wake source) | A light sleep could have no timer. The link's deep sleep had none. The results of the calls that arm the wake line and the deep sleep timer were ignored. | A sleep is armed first, and it starts only when its wake timer is armed. No call can ask for a sleep without a time: 0 means the longest time, 600 s. Each arm result is checked and logged. | `g4/sleep-no-timer.log`: `light sleep refused: the wake timer could not be armed`, and the same for deep sleep; the screen stayed on. `g4/sleep-no-line.log`: the wake line failed to arm, a warning, and the timer woke the board after 5000 ms. `g4/link-sleep.log`: see the next section. | A refusal by the chip at the moment of sleep (`esp_light_sleep_start` returns an error) comes after `OK SLEEP`; the screen then comes back on. A deep sleep has no such return. The 600 s time did not run on the board: the tests used 5, 8 and 12 s. |
| PW-5 (touch wake fails sometimes) | One read after the wake was the only check. A wake soon after a sleep lost the controller until the next reset. | The wake waits until the controller has slept 50 ms. A check reads the controller once a second while it must be awake. After 3 failed reads the wake signal goes out again; after 6 the controller is reset and looked for at both addresses. | Before, `g5/before-cycle-1.log` and `-2.log`: every wake 1 to 15 ms after the sleep command failed all 25 reads that followed (30 cycles of 100). At 20 ms and more, none failed. After, `g5/after-cycle.log`: `50 cycles, 0 with failed reads, 0 of 1250 reads failed`. `g5/after-stuck.log`: `3 reads failed, wake signal sent again`, `answers again`; then `6 reads failed, reset and looked for again: ESP_OK`. | The survey's cause (a wake 52 ms after the sleep) did not fail here: 56 ms passed 5 of 5. Why a wake inside 15 ms fails is not known; the limit is measured, and the data sheet was not checked. A finger on the glass was not part of any run. |
| Host tests and the fault test | 26 host tests. No way to make a fault on the board. | 65 host tests. The `fault-test` feature with 17 named runs. | `just p4-base` and `just ci` pass. | The platform layer has no host tests: it runs on the board only. |

## The link protocol changed

Changes to the display board's side of the link (`crates/hub-link`, and RT-17, display board power, for the full table):

1. `ERR sleep` is a new reply. `SLEEP LIGHT` and `SLEEP DEEP` now arm the wake sources first. When the wake timer does not arm, the board answers `ERR sleep`, does not sleep, and leaves the screen as it was. `OK SLEEP` goes out only after the arm step, and still before the sleep.
2. Every sleep ends by a timer after 10 minutes at most. When the timer ends a light sleep, nobody sent a wake, so the board turns the screen on again. When the wake line or a UART byte ends it, the screen stays off until a `WAKE` or `SCREEN ON` command, as before. After a deep sleep the board starts as from power-on, with the screen on.

A core board that wants the display to sleep longer than 10 minutes must send the sleep command again.

Proof, with the longest sleep set to 8 s at build time (`g4/link-sleep.log`): `SLEEP LIGHT` answered `OK SLEEP`, slept 8000 ms, woke by the timer, and drew the screen 179 ms after the wake. `SLEEP DEEP` answered `OK SLEEP`, and the board came back with `reset reason 8 (deep sleep wake), wake source timer`, with the screen drawn 4671 ms after the timer fired. With the timer made to fail (`g4/sleep-no-timer.log`), both commands answered `ERR sleep` and the screen stayed on.

The commands went into the link's command handler on the board. No command came over the wire from a second board.

## The watchdog and a long sleep

The task watchdog's time is 5 s, and a light sleep stops the main task for longer. Light sleeps of 8 s and 12 s returned with no watchdog reset (`g4/sleep-long.log`, `g4/link-sleep.log`). The watchdog's timer does not count while the chip sleeps. A sleep of 600 s did not run.

## A hang at start after a deep sleep

In the last run of the power test, the boot after the deep sleep stopped in the touch driver's start: the log ends at the driver's first line, the watchdog names the main task with both idle tasks running, and the chip resets 5 s later (`final/power-test.log`). The next boot was good. Ten other wakes from deep sleep were good: two on the firmware before this work (`baseline/power-test-1.log`, `-2.log`), and eight on this firmware (`g4/link-sleep.log`, `final/early-power-test.log`, and six in a row after the hang, `dw/deep-1.log` to `-6.log`).

Likely cause: the touch driver's first read waits on the I2C bus with no time limit. On each of the ten good wakes the first bus address fails and the second one answers, so the controller is in a different state there than after a power-on. The two wakes on the firmware before this work show the same pattern, so that state is not new. Whether that firmware also has the hang is not known: two wakes are too few to tell. A hang there now costs 5 s and one abnormal reset.

The wait is inside ESP-IDF's I2C panel IO (`local/display-fw-fork-items.md`, LIB-5). Since 2026-12-16 the firmware gives the touch driver its own IO with a time limit (see the next section).

## Pause between resets and the touch bus limit (2026-12-16)

R1-5 (recovery's open items) of the roadmap. Logs: `local/p4-hub-stage-1/r15/` (not in git).

### A pause between resets

The boot record now gives each boot a pause before the board starts (`BootRecord::pause_ms`, host tests): none for the first three abnormal resets in a row, so the safe boot comes as before; then 2 s after the fourth, 4 s, 8 s and so on, with 60 s as the longest. The pause is a delay, not a deep sleep, because a wake from a deep sleep ends the row. The main task feeds the watchdog once a second during it. The healthy run of 30 s counts from the end of the pause, so a long pause cannot clear the row by itself.

Proof: the fault `panel-dead` fails the panel's init step on boots 1 to 7 after a power-on, safe boots included. One capture of 4 minutes (`panel-dead-4min.log`):

| Boot | Abnormal in a row | Pause | Panel |
|---|---|---|---|
| 1 to 4 | 0 to 3 (boot 4 is the safe boot) | None | Fails, panic |
| 5 | 4 | 2 s | Fails, panic |
| 6 | 5 | 4 s | Fails, panic |
| 7 | 6 | 8 s | Fails, panic |
| 8 | 7 | 16 s | Works: first frame at 19.1 s |

Each pause has its line, for example `boot: 7 abnormal resets in a row, the safe boot did not end them: pause of 16 s before the board starts`. At 46.8 s, 30.0 s after the last pause ended: `boot record: healthy run, 7 abnormal in a row cleared`. On a boot with a pause, the first frame line's "app start to drawn" time counts from the end of the pause.

Still open: a real dead panel may hang and not fail, because the firmware never reads from the panel. The watchdog's reset would then count in the same row, but that case is not proved on a board.

### A time limit on the touch bus

The hung boot of `final/power-test.log` stops after the driver's line `I2C address initialization procedure skipped`. In the driver (`espressif/esp_lcd_touch_gt911` 1.1.3) that line comes before the controller's reset pulse and the first read of its config. Both cores ran their idle tasks, so the main task waited. ESP-IDF's I2C panel IO passes -1 to every transfer, which waits forever. A read before the driver is created could not cover this, because the driver resets the controller after it. So the firmware now gives the driver its own IO (`firmware/src/platform/touch_io.rs`): the same calls over ESP-IDF's I2C master, each with a time limit of 50 ms. It bounds every later read, sleep and wake too. A transfer that stops at the limit logs `touch bus: ... stopped at the time limit of 50 ms`.

Proof with the fault `touch-hang` (`touch-hang.log`): a deep sleep of 3 s on the first boot; at the start after the wake, every read is held to the limit. The log shows the limit line at both addresses, `GT911 not found at [5d, 14]`, the first frame drawn without touch (`returned from deep sleep: screen drawn 3494 ms after the timer fired`), the touch search finding the controller at 3.6 s (`GT911 at 0x14`, `touch: found`), and no watchdog reset.

Without the fault (`deep-loop-30.log`, the fault `deep-loop`): 30 timed deep sleeps of 3 s in a row, each with the touch controller asleep before the sleep, as in the hung run. 30 wakes, 0 watchdog resets, 0 transfers at the limit, the controller found at start each time, wake to a drawn screen 3320 to 3359 ms. At one hang in nine, 30 clean wakes would happen by chance about 3 % of the time without any fix. The run supports the fix but does not prove it, and no transfer met the limit.

What the fault test cannot show: that ESP-IDF's I2C master returns at its limit on a bus that is really stuck. The fault holds the read in the firmware's own IO. The I2C master's source (`i2c_master.c`) waits on a semaphore with the limit and resets the bus state on the next transfer; that path did not run on the board.

## The normal build against the baseline

Baseline: commit `2d6aa3e`, the firmware before this work. Final: the normal build at commit `fa7aa65`; the power test and the deep sleep wakes at commit `b70c80e`, one small change earlier. Logs: `local/display-fw-1/baseline/` and `final/`.

| Figure | Baseline | Final | Within the limit |
|---|---|---|---|
| First frame, normal build, 4 boots | 2873 to 2878 ms | 2893 to 2898 ms | Yes (25 ms): 20 ms slower |
| Autoscroll, normal build | 106 to 107 frames, render 45.1 ms | 106 frames, render 45.2 ms | Yes |
| Free internal memory after the app's build | 294 KB | 294 KB | Yes |
| Image size, normal build | 1,040,528 bytes | 1,046,544 bytes | (no limit) |
| Link self-test | 9 of 9 | 9 of 9 | Yes |
| `returned from link screen on` | 177 ms | 181 ms | No (3 ms): 4 ms slower |
| The other nine `returned from` lines | 50, 50, 170, 177, 179, 221, 234 ms; light sleep 178 and 216 ms | 50, 50, 171, 176, 179, 220, 234 ms; light sleep 179 and 215 ms | Yes: 1 ms at most |
| `dsi up in` | 158, 158, 156 ms | 157, 158, 155 ms | Yes |
| `light sleep:` slept | 5000 and 4999 ms | 5000 and 4999 ms | Yes |
| Deep sleep wake to a drawn screen | 4627 and 4632 ms | 4639 to 4644 ms (6 wakes) | (no limit): 12 ms slower |
| First frame, power test build | 2891 and 2897 ms | 2896 ms | Yes |

- FIND-1: the first frame is 20 ms slower. About 16 ms is before the draw: the new log lines at start (`build:`, `boot record:`, the reset reason's name) go out on a 115200 baud console that blocks. The draw itself is 4 ms slower. Moving the `build:` and `boot record:` lines to after the first frame would win the 16 ms back, at the cost of not seeing them when a boot dies early.
- FIND-2: `returned from link screen on` is 4 ms slower, in both runs after the change. Likely cause: the fix for PW-5 (touch wake fails sometimes). In this step the wake of the touch controller comes about 50 ms after its sleep, and the new wait holds it until 50 ms have passed: the log line `touch wake` comes 52 ms after `touch sleep` in the baseline and 56 ms after it now.

## Library items

The touch driver component (`espressif/esp_lcd_touch_gt911` 1.1.3) has three items that the firmware works around: the wake function has no minimum time after a sleep, each failed read prints an error line, and the reset function is not public. A fourth item, a read that waits on the bus with no time limit, is in ESP-IDF's I2C panel IO; since 2026-12-16 the firmware works around it with its own IO. All are recorded for the library goal in `local/display-fw-fork-items.md`.

## Still open

- OPEN-1: a required part that fails (panel, backlight, draw buffer) is a reset loop. Closed in part on 2026-12-16: the resets now come with a pause that grows to 60 s. Still open: a dead panel that hangs in place of failing, and a deep sleep between tries, which would save more battery but ends the row.
- OPEN-2: a crash that comes later than 30 s into every run is not counted as a row, so it never leads to a safe boot.
- OPEN-3: the font file has no checksum (a later goal changes the file's format).
- OPEN-4: the chip can refuse a light sleep after `OK SLEEP` went out.
- OPEN-5: the safe boot skips all three optional parts. It does not find which part is at fault. If touch or the link is the fault, it comes back after 30 s with the part, and the row starts again.
- OPEN-6: the hang at start after a deep sleep, one wake in nine on this firmware. Closed in part on 2026-12-16: every transfer on the touch bus has a time limit, and the fault test shows the board starts without touch and finds the controller later. Still open: the hang did not come back in 30 wakes, so the real stuck bus has not met the limit on the board, and its cause is not known.

## For the owner

- The boot record after a true power-on: disconnect USB (and a battery, if one is connected) for 10 s, connect, and read the line `power: boot record: found ...` on a serial monitor that does not reset the board.
- Touch with a finger on the normal build, after a screen off and on: done 2026-12-16 (ME-9, finger wake with the screen off, in RT-17, display board power). A finger ended screen off and the low state, both times seen by the interrupt line.
