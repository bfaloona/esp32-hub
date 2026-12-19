# RT-17: Display board power and control from the core board

Status: research and board runs done 2026-12-15. On 2026-12-16 the wake figures changed (see "Wake after the boot work") and the board got its own idle policy (see "Stand-alone power"). Also on 2026-12-16, a finger woke the board from screen off and from the low state, both times seen by the interrupt line (ME-9, finger wake with the screen off). No current was measured: every current figure here is an estimate, with its source.The owner's measurements are in "Measurements for the owner".

## Wake after the boot work

2026-12-16. RT-19 (display firmware flash layout, fonts and boot time) took the PSRAM memory test and LVGL's info-level log lines out of the boot. Every figure of "about 4.6 s" in this file, for the wake from deep sleep and for a cold start, is from before that work. The figures now, with the default font set:

| Wake | Before | Now |
|---|---|---|
| Deep sleep, from the timer to a drawn screen (power test build) | 4662 ms | 3359 ms |
| Cold start, from reset to a drawn screen (normal build) | 4542 ms | 3264 ms |
| App start to a drawn screen (normal build) | 2898 ms | 2565 ms |

The wake times of the other states did not change (each within 1 ms).

## Stand-alone power

2026-12-16. The rest of this file was written for a display board that a core board controls through a link and a load switch. The owner's plan now is a display board that stands alone: no core board and no load switch can be assumed. The base firmware now manages its own power. Nobody touched the screen and nobody measured a current in these runs.

### The idle policy

The policy is base logic (`p4-hub/base/src/idle.rs`) with host tests. The main loop applies it.

| After | The board | Parts off or slowed | Back by |
|---|---|---|---|
| 30 s without a touch | Dims to 10 % | Backlight duty | A touch: full brightness, and the touch acts as normal |
| 2 min without a touch | Turns the screen off | Backlight, panel asleep. The touch controller stays awake. | A touch: the screen comes back, and the base swallows that touch |
| 10 s more with the screen off | Enters the low state | Also the DSI chain down, the CPU clock at 40 MHz while idle, and automatic light sleep | The same |

- The three times and the dim level are configuration (`IdleConfig`). An app sets them with `set_idle_config`.
- An app holds the board awake with `keep_awake` and lets go with `release_awake`. The demo's Read page does this. The test builds hold the board awake too, so the policy does not act in the middle of a measurement.
- The base tells the app about each state change (`App::power_changed`).
- Brightness returns to its value from before the dim.
- The swallowed touch: the touch that wakes the screen must not press a button that the user cannot see. The base drops that touch until the finger lifts.
- A board whose touch controller does not answer stops at the dimmed state. A dark screen would stay dark until a power cycle, because a touch is the only way back in a build without the link. A host test covers this; no board ran it.

### Why the touch controller stays awake

RT-17's first screen-off path put the touch controller (a GT911) into its commanded sleep. The GT911 data sheet (Rev.10, section 8.1 d) says the chip leaves that sleep only when the host drives the interrupt pin high for 2 to 5 ms. So a touch cannot wake it. In every state that a touch must end, the controller now stays out of commanded sleep. It has a slower mode of its own: after a set time with no touch (0 to 15 s) it enters Green mode, scans about every 40 ms, and returns to normal mode at a touch (section 8.1 a and b). The data sheet gives 8 mA for normal mode, 3.3 mA for Green mode and 70 to 120 µA for commanded sleep (section 10.4). The firmware does not set or read the Green mode time: the controller's stored configuration decides it.

### The touch interrupt line

The GT911's interrupt output is on GPIO42. Nothing used it before.

- Measured on the board: the line rests high, and it is low at start until the first read of the controller.
- The firmware sets a level interrupt on the line. The interrupt handler turns the interrupt off and wakes the main task. The next read of the controller turns it on again.
- With the screen on, LVGL asks for touch every 33 ms as before, but the firmware reads the controller only when the line has signaled, with one read every 500 ms as the fallback. The main loop now waits up to 50 ms between LVGL timers (it woke every 10 ms before). A build with the link keeps 10 ms.
- With the screen off, the main loop waits on the line and reads the controller every 250 ms as the fallback. In the low state that wait is the timer that ends each sleep of the chip, so no sleep is without a timer wake.
- The GT911 driver's wake call leaves GPIO42 as an output. The firmware sets the line up again 100 ms after each wake of the controller and after each new driver.
- ESP-IDF v5.5.2 keeps a pin's wake level and its interrupt type in one field (`gpio_wakeup_enable` overwrites the interrupt type). That is why the interrupt is a level interrupt and not an edge interrupt: the same setting is the wake source of light sleep.

### The low state

The DSI drivers hold locks that keep the CPU at full speed, so the low state first takes the DSI chain down. Then it lets ESP-IDF scale the clock and sleep by itself (`esp_pm_configure` with `light_sleep_enable`, which needs `CONFIG_FREERTOS_USE_TICKLESS_IDLE`). ESP-IDF arms a timer for each of these sleeps. The second wake source is the touch interrupt line.

- The proof that the chip sleeps is `CONFIG_PM_PROFILING`: ESP-IDF counts the time in each clock mode and the sleeps it took or refused. The firmware reads the counters at the start and at the end of the low state and logs the difference after the screen is back, because the console stops during the sleeps.
- The sleep-mode time includes sleeps that the chip refused, so the time proves a sleep only beside the two counts.
- With the cargo feature `link`, the low state does not sleep: a UART loses bytes while the chip sleeps. The clock still drops.
- While an app has the radio chip on, the low state keeps the clock up and does not sleep. Nobody has shown that the SDIO link to the radio chip survives either. This is the safe default, not a measured limit.

### The radio chip

The radio chip, the ESP32-C6, is off from boot (GPIO32 low). An app turns it on and off with `set_radio`. Every return to the full state keeps the app's last request. The proof that the radio chip answers is in RT-3 (Rust on the ESP32-P4), "Radio proof on the board".

### Deep sleep

The owner's answer to Q-P1 (the role of deep sleep): light sleep is the low state, and deep sleep stays a timed state that an app can ask for (`deep_sleep`). A touch cannot wake deep sleep on this board: the touch line is GPIO42, and only GPIO0 to 15 wake deep sleep. A deep sleep now keeps the brightness and the app's wanted radio state for the boot that wakes from it (brightness reset to 100 before).

Hold-all-pads (FT-6, `gpio_force_hold_all` before deep sleep): the code is in the firmware behind the build setting `P4_DEEP_HOLD_PADS`, off in a normal build. The board trial is the last board step of the run, because a board that does not come back needs a reflash. Its result goes in "Hold-all-pads trial" below.

### Runs on 2026-12-16

Logs: `local/display-fw-2-3-4/s3/` (not in git).

Normal build, nobody at the board (`normal-3-idle.log`):

```
touch: interrupt line on gpio42 armed, rest level 1
power: idle: dimmed to 10 after 30 s without a touch
power: idle: screen off after 120 s without a touch
power: idle: low state after 10 s with the screen off
pm: Frequency switching config: CPU_MAX: 360, APB_MAX: 90, APB_MIN: 40, Light sleep: ENABLED
```

The three lines came 31.0, 120.9 and 131.0 s after reset. No return is in this log: only a touch ends the low state in a normal build.

Power test build, one full run on the final code (`ptest-5.log`). Steps 9 to 11 run the idle policy with short times (dim after 2 s, off after 4 s, low after 2 s more) and end it with a stand-in for a touch.

```
power: test: step 9 (idle policy to screen off)
power: idle: dimmed to 10 after 2 s without a touch
power: idle: screen off after 4 s without a touch
power: test: state idle policy to screen off held for 6 s
power: returned from idle screen off: screen drawn 172 ms after wake (redraw 51 ms)
power: idle: a touch ended screen off, seen by the interrupt line
power: test: step 10 (idle policy to the low state)
power: idle: low state after 2 s with the screen off
power: test: state idle policy to the low state held for 6 s
power: dsi up in 157 ms
power: returned from idle low: screen drawn 213 ms after wake (redraw 53 ms)
power: low state for 6556 ms: 6534 ms in the sleep mode (27 sleeps, 0 refused), awake 4 ms at the idle clock and 16 ms at the full clock; sleep off: ESP_OK
power: idle: a touch ended low, seen by the interrupt line
power: test: step 11 (idle policy to the low state with the C6 on)
power: state=low (clock kept, no sleep) [...] c6_off: false, dfs: false, auto_sleep: false
power: returned from idle low: screen drawn 210 ms after wake (redraw 54 ms)
power: test: step 12 (low state with the touch line's wake level at rest)
power: low state for 5982 ms: 5320 ms in the sleep mode (0 sleeps, 1872 refused), awake 1 ms at the idle clock and 660 ms at the full clock; sleep off: ESP_OK
power: test: step 13 (deep sleep)
power: returned from deep sleep: screen drawn 3324 ms after the timer fired
power: deep sleep kept: brightness 40, radio wanted false
```

- Step 10: in 6.6 s the chip slept 27 times and was awake for 20 ms. That is one sleep for each 250 ms wait of the main loop.
- Step 12 is the control for the wake source. The test sets the touch line's wake level to the level the line rests at, so the wake is always there. The chip then refused all 1872 sleeps. This shows that the level on GPIO42 reaches the chip's wake logic. In this step the log's time stamps ran about 4 s ahead of the real time: ESP-IDF steps the tick count for each sleep it tries.
- The earlier states (the self-test wake, its return and steps 1 to 8) against the figures from before this work: 181, 50, 50, 171, 176, 176, 218, 231, 178 and 216 ms now; 181, 50, 50, 170, 176, 178, 220, 234, 178 and 215 ms before. The link self-test passed 9 of 9.
- The frame time did not change: `render_avg_ms` 45.1 in three runs (44.9 before), 107 frames in 5 s, and the flush total 230.8 ms in both.
- The boot did not get slower: app start to a drawn screen took 2547 to 2565 ms (2562 to 2567 ms before).

### What the stand-in for a touch skips

The stand-in is a timer in the test build. When it fires, it sets the interrupt on GPIO42 to the level the line rests at, so the interrupt handler runs as it does for a touch. The next touch read then reports one finger in the middle of the screen. From there the same code runs as for a finger: the handler wakes the main task, the gated read, the idle policy, the swallowed touch, the return of the parts, and the redraw.

It skips:
- The touch controller. Nothing shows that the GT911 finds a finger while the screen is off, or that it then moves its interrupt line.
- The pin as a wake source. In the low state the stand-in's timer wakes the chip, not the level on GPIO42. Step 12 shows the pin reaches the wake logic, but not that a touch drives it.
- The read of the controller. The test makes up the point.

A finger proved touch wake on 2026-12-16 (ME-9, finger wake with the screen off), on a normal build with a serial monitor:

- From the low state: `idle: a touch ended low, seen by the interrupt line`, and the screen was drawn 180 ms after the wake.
- From screen off: `idle: a touch ended screen off, seen by the interrupt line`, and the screen was drawn 139 ms after the wake.

So the GT911 finds a finger with the screen off and moves its line, and the line ends both states. A second finger run on 2026-12-16 proves the pin as a wake source of a sleeping chip. It used the fixed low-state line (see the next finding) and a build with the idle times cut to 5, 10 and 3 s; the code of the low state is the normal build's. Three touches ended the low state, each with the chip asleep and no sleep refused:

| Touch | Low state | Asleep | Sleeps | Screen drawn after the wake |
|---|---|---|---|---|
| 1 | 22,476 ms | 22,397 ms | 90 | 180 ms |
| 2 | 1,048 ms | 1,043 ms | 5 | 179 ms |
| 3 | 1,387 ms | 1,381 ms | 6 | 179 ms |

A fourth touch, before the low state began, ended screen off in 139 ms.

The 180 ms after a finger against 213 ms after the power test's stand-in is likely the redraw: the video chain came up in 155 to 157 ms in both, and the redraw took 21 ms after a finger and 53 ms in the power test. Why the power test's redraw is slower was not looked into.

Finding from the same run, and its likely cause: the normal build's low state seemed to hardly sleep. In 32.5 s ESP-IDF's mode table put 0.76 s in the sleep mode (130 sleeps of about 6 ms) and 31.7 s at the full clock, while the power test's step 10 sleeps for all but 20 ms. The table also showed the lock of core 1 held for the whole time while core 1 ran only its idle task.

The chip does sleep; the table's figure is wrong. A diagnostic build on 2026-12-16 counted the real tick interrupts of each core during a 12.07 s low state, in 3 boots. Each core took 221 or 222 of them, where an awake chip takes about 12,000. In the same 12.07 s the mode table again showed almost no sleep (under 7 ms) and the lock of core 1 held for 11.97 s, though it was taken only 125 times.

The likely mechanism, from the ESP-IDF v5.5.2 source (`components/esp_pm/pm_locks.c`, `pm_impl.c`): core 0 holds the mode switch lock for the whole light sleep. An interrupt on core 1 that lands between that lock and the stall of core 1 takes core 1's lock, reads the time, and then waits for the switch lock through the sleep. The table then books the whole sleep as full clock time held by core 1. The table's sleep row is time with no lock held, not time asleep.

Fixed in the firmware on 2026-12-16: the `power: low state for N ms` line no longer reads the table's times. It sums each sleep's own length from ESP-IDF's light sleep exit callback (`CONFIG_PM_LIGHT_SLEEP_CALLBACKS`) and takes only the two sleep counts from the table. The awake time is the rest of the low state, so the line no longer splits it by clock. In the case above, the new sum gave 11,958 ms asleep in a 12,081 ms low state, in 48 sleeps, in each of 2 boots. The power test's step 10 now reads:

```
power: low state for 6556 ms: asleep 6531 ms (27 sleeps, 0 refused), awake 24 ms; sleep off: ESP_OK
```

The callback cannot tell a refused sleep from a short one, and each refused call adds about 2 ms. So once a sleep is refused, the line names the time "in the sleep call" and gives no awake time, as in step 12:

```
power: low state for 5982 ms: 3914 ms in the sleep call, refused attempts included (0 sleeps, 1872 refused); sleep off: ESP_OK
```

Not measured: the current (ME-1, current per state).

### Proofs and their strength

| Claim | Proof | Strength |
|---|---|---|
| The policy's logic: times, keep-awake, the swallowed touch, brightness back | Host tests against the fake hardware (`idle.rs`, `power.rs`, `power_test.rs`) | Strong for the logic |
| The normal build dims, turns the screen off and enters the low state by itself | The three `idle:` lines at the three times, with nobody at the board | Strong that the firmware acts; the glass was not seen (ME-7, look at the screen) |
| The screen comes back from screen off | The return line after a stand-in touch, 172 ms | Medium: see "What the stand-in for a touch skips" |
| The screen comes back from the low state | The return line after a stand-in touch, 213 ms | Medium, for the same reason |
| The chip sleeps in the low state | The profiling counters: 6534 of 6556 ms in the sleep mode, 27 sleeps, 0 refused. Since the fix, the summed sleep lengths: 6531 of 6556 ms asleep. In the normal build, a tick count: 221 tick interrupts per core in 12.07 s | Strong that the chip entered light sleep; the current is not measured (ME-1, current per state) |
| The clock is at 40 MHz between the sleeps | The counters put the awake time at the idle clock (4 ms) and at the full clock (16 ms) | Medium: a counter, not a clock reading. The line no longer gives this split (see "What the stand-in for a touch skips") |
| The level on the touch line reaches the wake logic | Step 12: 0 sleeps, 1872 refused with the wake level at rest | Strong for the pin; says nothing about the controller |
| A finger wakes the board with the screen off | The `idle: a touch ended ...` line with a finger on the screen, 2026-12-16 | Strong for screen off and for the low state; in the second run the low-state line shows the chip asleep before each touch (see "What the stand-in for a touch skips") |
| The radio chip is off from boot | The parts list in each state line (`c6_off: true`); the enable pin read back low in the radio test | Weak: a pin level. The current is ME-1 (current per state) and ME-2 (deep sleep C6 check). |
| The low state keeps the clock with the radio chip on | Step 11: the state line `low (clock kept, no sleep)` | Medium: the line reports what the base chose; no esp-hosted link was up in that build |
| A deep sleep keeps the brightness | The line `deep sleep kept: brightness 40` on the wake boot | Strong |

### Where this changes the earlier ranking

- "On this board, deep sleep is worth using only if the load switch is missing" (Q4, control from the core board). The load switch is now missing by plan. Deep sleep is still not the idle end state, because a touch cannot wake it and its wake takes 3.4 s. It stays a timed state for an app that knows when it wants to be back.
- The idle end state of a board that stands alone is the low state: light sleep with the touch controller awake. Its estimate is about 4 to 13 mA at the 5 V input (see "Power states"), against about 1 to 7 mA for deep sleep with the radio chip held off. The parts no firmware can switch set most of both figures.
- "Touch asleep" (Q2, power features to add) is no longer part of the screen-off path. It saves about 2.5 to 6 mA and costs the touch wake. Only a commanded sleep (over the link, or a deep sleep) still uses it.
- A wake button on GPIO9 would let deep sleep be the idle end state (the owner's other option in Q-P1, the role of deep sleep). It is not planned.

### Hold-all-pads trial

Not run yet. The trial is the last board step of the run of 2026-12-16, after the captures for RT-20 (display firmware render and touch baseline). This section gets its result then.

## Question

How far can firmware bring down the display board's power use (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3), and can the core board's ESP32-S3 control it?

## Short answer

- Q1 (what the firmware switched): the firmware before this work switched one thing, the backlight brightness. Everything else stayed on.
- Q2 (power features to add): the firmware can now switch off the backlight driver, sleep the panel and the touch controller, hold the ESP32-C6 off, tear down the MIPI-DSI chain, let the CPU drop to 40 MHz while idle, and enter light or deep sleep. Every state ran on the board and came back to a drawn screen.
- Q3 (lowest idle draw): the board does not get near the chip's own sleep figures. Parts that no firmware can switch stay on: a 3.3 V buck, a 9.6 V panel boost, four LDOs, a power LED, the USB serial chip and a battery monitor chip. See "Power states".
- Stand-alone (2026-12-16): the board now dims, turns its screen off and enters a low state by itself, and a touch brings it back. See "Stand-alone power". The answers below were written for a board that a core board controls.
- Q4 (control from the core board): yes, over a 3.3 V UART and one wake line, with the load switch for full off. On this board, deep sleep wakes no faster than a cold boot after the load switch (both about 4.6 s to a drawn screen) and draws more. So the useful pair is light sleep (wake in about 0.2 s, RAM kept) and the load switch (off).

## Sources

| ID | Source |
|---|---|
| SCH | Elecrow's V1.2 schematic, `Eagle_SCH&PCB/1.2/ESP32-P4 Display 7.0 inch V1.2.sch` in https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen . Nets were traced from the Eagle XML with a script (part names below are the schematic's). |
| DS13 | ESP32-P4 Chip Revision v1.3 Datasheet (document v1.2), tables 5-7 and 5-8: https://documentation.espressif.com/esp32-p4-chip-revision-v1.3_datasheet_en.pdf |
| TRM | ESP32-P4 Technical Reference Manual v1.0, section 16.4 (low-power management): https://documentation.espressif.com/esp32-p4_technical_reference_manual_en.pdf |
| ERR | ESP32-P4 SoC Errata v1.6 (2026-12-11): https://docs.espressif.com/projects/esp-chip-errata/en/latest/esp32p4/esp-chip-errata-en-master-esp32p4.pdf |
| AR5 | Advisory AR2025-005 (DC-DC design and deep-sleep wake): https://documentation.espressif.com/AR2025-005_Bug_Advisory_Concerning_ESP32-P4_DC-DC_Design_and_Deep‑Sleep_Wake‑up_Stability.html |
| PCN | PCN202600801 v2 (v1.3 to v3.2 upgrade, v1.3 end of life), section 3.5: https://documentation.espressif.com/PCN202600801_ESP32-P4_Chip_Revision_v3.2_Upgrade_Chip_Revision_v1.3_Demand_Collection_and_EOL_Plan_Description.pdf |
| IDF | ESP-IDF v5.5.2 source, file paths given per row: https://github.com/espressif/esp-idf/tree/v5.5.2/components |
| SLP | ESP-IDF v5.5.2 sleep modes guide for the P4: https://docs.espressif.com/projects/esp-idf/en/v5.5.2/esp32p4/api-reference/system/sleep_modes.html |
| PM | ESP-IDF v5.5.2 power management guide for the P4: https://docs.espressif.com/projects/esp-idf/en/v5.5.2/esp32p4/api-reference/system/power_management.html |
| LPC | ESP-IDF v5.5.2 LP core guide: https://docs.espressif.com/projects/esp-idf/en/v5.5.2/esp32p4/api-reference/system/ulp-lp-core.html |
| HPS | esp-hosted-mcu power save: https://github.com/espressif/esp-hosted-mcu/blob/main/docs/features/power-save.md |
| I18443 | ESP-IDF issue 18443 (C6 enable pulled up keeps the C6 running): https://github.com/espressif/esp-idf/issues/18443 |
| HAL | esp-hal 1.3.0 source, `src/rtc_cntl/sleep/` and the generated ESP32-S3 metadata (esp-metadata-generated 0.7.0) |
| RUN | Serial logs of the board runs on 2026-12-15 (see "Board runs") |
| PARTS | Part datasheets, listed in "Board draw by part" |

## The board's power tree (SCH)

| Rail or part | Fed from | Firmware control |
|---|---|---|
| VCC5V (system input) | USB-C J1, USB-C J16, connector J10 pin 3 (`+5V_IN`), each through a Schottky diode; or the battery through the P-FET marked Q3 on the schematic when no 5 V is present | None |
| VDD5V (switched rail) | VCC5V through P-FET Q5, gated by the slide switch SW1 | None |
| STC8H1K08 battery monitor (U14), its LDO IC8, the charge LED D1, the battery divider (39 kΩ and 100 kΩ) | VCC5V, ahead of the slide switch | None. The STC8 also sits on I2C bus 1 (GPIO45/46), the touch bus. |
| TP4059 charger (U2) | The 5 V inputs | None |
| 3.3 V buck U9 (MT3406) | VDD5V, enable pulled up | None |
| 1.2 V buck U10 (MT3406), the P4 core supply | VDD5V, enable on the P4's `EN_DCDC` pin | The P4's power management unit |
| Panel analog supply, about 9.6 V, boost U16 (MT3608) | VDD5V, enable pulled up | None |
| Backlight LED driver U6 (MT9201) | VDD5V through a 0 Ω resistor (the P-FET Q11 on GPIO29 is not fitted) | Enable on GPIO31 (`LCD_BK_EN`, 10 kΩ pull-down). PWM at 0 % holds it off. |
| Camera LDOs IC2 (1.8 V) and IC3 (2.8 V), audio LDO IC7 (3.3 V) | VDD5V, enables pulled up | None |
| Red power LED D14 | VDD5V through 5.1 kΩ | None |
| CH340K USB serial chip (U1) | 3.3 V rail | None |
| ESP32-C6 module (IC1) | 3.3 V rail through a 0 Ω resistor | Enable on GPIO32, 10 kΩ pull-up: low holds the C6 off |
| Touch controller GT911 (FPC2) | 3.3 V rail | Sleep command over I2C; reset GPIO40, interrupt GPIO42 |
| microSD socket J5 | 3.3 V rail | None (pins GPIO39, 43, 44) |
| P4 on-chip LDO VO1 | Flash supply | Reserved by ESP-IDF: do not touch |
| P4 on-chip LDO VO2 | `VDDPST` pad supply (ESP-IDF reserves channel 2 for PSRAM) | Do not touch |
| P4 on-chip LDO VO3 | MIPI DSI PHY | Firmware: 2500 mV, released when the DSI chain is down |
| P4 on-chip LDO VO4 | `VDDPST_5`, the supply of the P4's `VDD_IO_5` pad bank (GPIO39 to 48: the link UART on GPIO47/48, the touch I2C, the panel reset) and of the 2 kΩ I2C pull-ups and the J10 level-shifter gates | Firmware sets 3300 mV at the start of board init and keeps it. Pin bank from the pin table of an earlier ESP32-P4 datasheet (pre-release v0.7, section 2), not DS13; the `VDDPST_5` to `VDD_IO_5` match is by name. |
| Amplifier enable | GPIO30 (`AUDIO_OUT_SD`) through P-FET Q10 | Firmware (not used) |
| Panel reset | GPIO41 (`LCD_RESET`) | Firmware passes no reset pin today |

Also from SCH: a 32.768 kHz crystal (Y4) fitted on GPIO0 and GPIO1, which answers an open question in RT-3 (Rust on the ESP32-P4) for this board version. The two 499 kΩ feedback resistors on the 1.2 V buck (R14, R21) are marked not fitted, which is the fix AR5 asks for.

## Q1: what the firmware switched before this work

Source: `display/firmware/src/board.rs` and `main.rs` at commit `0ba1862`.

| Part | State |
|---|---|
| Backlight | Switched: LEDC PWM on GPIO31 at 30 kHz, 11-bit duty, 0 to 100 % from the slider. Duty 0 also turns the MT9201 off (its enable is GPIO31). |
| Panel | Always on. MIPI-DSI video stream from a PSRAM frame buffer at all times. |
| DSI PHY (LDO3) and LDO4 | Always on (LDO handles leaked). |
| Touch | Always on, polled by LVGL. |
| ESP32-C6 | Left running: GPIO32 not driven, so the pull-up enables it. No firmware talks to it. |
| CPU | 360 MHz, no power management (`CONFIG_PM_ENABLE` off). |
| Sleep | None. |

## Q2: power features the firmware can add

All APIs are ESP-IDF v5.5.2. "Ran" means it ran on this board (chip revision v1.3) on 2026-12-15, proved by the serial log (RUN).

| Feature | API | On v1.3 | Saves (estimate) | Wake time (RUN) | UI cost |
|---|---|---|---|---|---|
| Dim | `ledc_set_duty` (existing) | Ran | Most of the backlight power, which is the largest single load (see "Board draw by part") | Instant | Dim screen |
| Backlight off and panel asleep | `ledc_set_duty` 0, then DCS 0x28 and 0x10 through `esp_lcd_panel_io_tx_param` | Ran | Backlight driver and LEDs; panel logic to its sleep current | 139 to 176 ms to a drawn screen (120 ms of it is the DCS sleep-out wait) | Screen dark; touch still works but nothing shows |
| Touch asleep | `esp_lcd_touch_enter_sleep` / `esp_lcd_touch_exit_sleep` (GT911 register 0x8040) | Ran | GT911 scan current | Included above; first touch read after wake returned `ESP_OK` | No touch wake. The idle policy does not use it for that reason (2026-12-16). |
| C6 off | GPIO32 low (`gpio_config`, `gpio_set_level`) | Ran. Since 2026-12-16 the C6 is off from boot, and an app turns it on. | The C6's idle draw, likely tens of mA (I18443) | Not timed in a power state. The radio test's link to the C6 came up 1.9 s after the enable pin went high (RT-3, Rust on the ESP32-P4). With Wi-Fi in use, a C6 restart and Wi-Fi reconnect add seconds (not measured). | Wi-Fi link lost |
| DSI chain down | `esp_lcd_panel_del`, `esp_lcd_panel_io_del`, `esp_lcd_del_dsi_bus`, `esp_ldo_release_channel` | Ran | The video stream (PSRAM reads, DSI PHY), LDO3; frees the 1.2 MB frame buffer (PSRAM free 31,365 to 32,565 KB) | 183 to 234 ms (the rebuild takes 157 ms) | Needed before frequency scaling or automatic light sleep: the DSI drivers hold PM locks while they exist (IDF `esp_lcd/dsi/esp_lcd_mipi_dsi_bus.c:67`, `esp_lcd_panel_dpi.c:280`) |
| Frequency scaling | `CONFIG_PM_ENABLE`, `esp_pm_configure` (360 MHz max, 40 MHz min) | Ran (needs the DSI chain down) | Chip idle 35 mA at 360 MHz to 26 mA at 40 MHz (DS13) | 234 ms (as DSI chain down) | None while the screen is on: the DSI locks keep 360 MHz, and the boot frame rate was the same with and without the option (21.0 and 21.2 fps) |
| Light sleep, DSI kept | `esp_sleep_enable_timer_wakeup`, `gpio_wakeup_enable`, `esp_sleep_enable_gpio_wakeup`, `esp_sleep_enable_uart_wakeup`, `esp_light_sleep_start` | Ran (timer wake) | Chip to 0.2 to 3.5 mA (DS13), RAM kept | 145 to 178 ms after wake | One DSI underrun error logged at sleep entry, harmless with the panel asleep |
| Light sleep, DSI down | As above, plus DSI chain down | Ran (timer wake) | As above, plus the video stream | 183 to 216 ms | None beyond the wake time |
| Deep sleep | `esp_sleep_enable_ext1_wakeup_io` (GPIO9 low), timer, `esp_deep_sleep_start` | Ran (timer wake). Since 2026-12-16 it keeps the brightness and the wanted radio state. | Chip to 25 µA (DS13), if the C6 stays off (see below) | 4.6 s from the timer to a drawn screen; 2.9 s of it from app start, and 2.2 s of that is the first frame (run 8; 7.6 s before the first frame fix) | RAM lost: a full restart |
| Automatic light sleep with the screen off | `CONFIG_FREERTOS_USE_TICKLESS_IDLE`, `esp_pm_configure` with `light_sleep_enable` | Ran 2026-12-16: the low state of the idle policy. 6534 of 6556 ms in the sleep mode, 27 sleeps. | Close to the light sleep figure, with no command needed; the touch controller stays awake | 213 ms after a stand-in touch | Console output stops during sleep. Not used with the link or while the radio chip is on. |
| Touch interrupt as the wake signal | A level interrupt on GPIO42, `gpio_wakeup_enable` | Ran 2026-12-16 with a stand-in for the touch | The main loop wakes 20 times a second at most with the screen on (100 before), and 4 times a second with the screen off | 172 ms from screen off | A finger proved it on 2026-12-16 (139 ms from screen off, 180 ms from the low state) |
| Peripheral power-down in light sleep | `CONFIG_PM_POWER_DOWN_PERIPHERAL_IN_LIGHT_SLEEP` | Not tried. Experimental; on v1.x it is the only path to CPU power-down in light sleep (IDF `esp_pm/Kconfig`, PCN 3.5) | Down to the 0.2 mA chip figure (DS13) | Not measured | Turns off UART wake (SLP) |
| LP core runs the link | `ulp_lp_core_*`, `lp_core_uart_*` | Not tried | The HP cores sleep while the LP core waits for commands (LPC) | Not measured | The LP UART's default pins GPIO14/15 carry the C6 SDIO bus on this board; another LP GPIO needs the LP GPIO matrix (LPC) |
| C6 power save through esp-hosted | esp-hosted-mcu host power save | Not tried | C6 light sleep while the P4 sleeps (HPS) | Not measured | Needs esp-hosted on the P4 |

From the runs:

- A DCS read (0x0A, power mode) hung the firmware: ESP-IDF's `mipi_dsi_hal_host_gen_read_short_packet` waits with no timeout, and this panel did not answer. The firmware does not read from the panel.
- Light sleep was refused (`ESP_ERR_INVALID_STATE`) until GPIO9 was set up as an input with its pull-up. Before that it read low, a pending wake.

## Q3: lowest idle draw

The P4's own figures come from DS13. The board figure adds the parts in "Board draw by part".

| Level | Lowest idle draw at the 5 V input (estimate) | What is left on |
|---|---|---|
| Screen off, chip awake | About 21 to 27 mA (CPU at 40 MHz while idle, DSI chain down, C6 off) | The P4 at its 40 MHz idle figure, the parts no firmware can switch |
| Light sleep | About 1.5 to 10 mA (DSI chain down, C6 off) | The P4 at 0.2 to 3.5 mA, PSRAM standby, the parts no firmware can switch |
| Deep sleep | About 1 to 7 mA if the C6 stays off; about 11 to 28 mA if it starts | The parts no firmware can switch |
| Load switch off | Leakage only | Nothing |

The parts no firmware can switch (about 1 to 7 mA) set the floor of both sleep levels. So light sleep with the C6 off comes close to deep sleep, keeps RAM, and wakes in 0.2 s. The width of the range is two unknowns: whether the STC8 battery monitor runs or sleeps, and what the CH340K draws with no USB host. Details are in "Power states" and "Board draw by part".

## Q4: control from the core board

### The P4 side (built)

`crates/hub-link` holds the protocol (first `display/firmware/src/link.rs`); `p4-hub/base/src/link.rs` runs it on UART1 when the firmware is built with the cargo feature `link`.

| Command | Effect | Reply |
|---|---|---|
| `PING` | None | `OK PING` |
| `STATUS` | None | `STATUS screen=on bright=100 up=6 int_kb=263 psram_kb=31365` |
| `SCREEN ON` or `SCREEN OFF` | Panel, touch and backlight on, or off | `OK SCREEN` |
| `BRIGHT n` | Backlight 1 to 100 %, kept while the screen is off | `OK BRIGHT` |
| `SLEEP LIGHT` | Screen off, then light sleep until the wake line, a UART byte or the wake timer (10 minutes) | `OK SLEEP`, sent before sleeping, or `ERR sleep` |
| `SLEEP DEEP` | Screen off, then deep sleep until the wake line or the wake timer (10 minutes) | `OK SLEEP`, sent before sleeping, or `ERR sleep` |
| `WAKE` | Screen on | `OK WAKE` |

Errors: `ERR unknown`, `ERR arg`, `ERR long` (over 32 bytes), and `ERR sleep` (the board could not arm its wake timer and did not sleep). The wake timer and `ERR sleep` came on 2026-12-16: see RT-18 (display firmware fault recovery). Lines are ASCII, end in `\n`, and are case-insensitive. The module has no dependencies and no allocation, so the core board's esp-hal firmware can share it.

Proof: five host tests (parsing, rejects, state changes, replies, the line reader) pass in `display/sim` (`cargo test`). On the board, the power test feeds nine lines through the same reader and handler: 9 of 9 passed, and `SCREEN OFF` and `WAKE` switched the real panel (RUN). No second device was wired.

### Pins on the display board (SCH)

| Use | Display board pin | Connector | Why this pin |
|---|---|---|---|
| Link UART TX | GPIO47 (`TXD1`) | J2 pin 2, 4-pin HY2.0 | 3.3 V, goes only to J2 and a test pad (RT-3, Rust on the ESP32-P4, conflict CON-3 on the UART pins) |
| Link UART RX | GPIO48 (`RXD1`) | J2 pin 1 | Same |
| Ground | GND | J2 pin 4 | |
| Wake line (low to wake) | GPIO9 (`IO9_W`) | J11 pin 5, the 7-pin wireless module socket | An LP GPIO: deep-sleep wake works on GPIO0 to 15 only (IDF `soc_caps.h`, TRM 16.4). Free GPIO2 to 5 on the 2x12 connector J7 are other choices. |
| 5 V from the load switch | `+5V_IN` | J10 pin 3 (the "UART3-IN" connector) or a USB-C port | Joins VCC5V through a Schottky diode |

Do not connect J2 pin 3: it is the display board's own 3.3 V output.

Not chosen:
- UART3 on J10 (GPIO33/34): its connector side has 4.7 kΩ pull-ups to `+5V_IN`, so the S3 would see 5 V, above its supply, and the S3's TX would feed `+5V_IN` when the load switch is off.
- UART2 on J9/J11 (GPIO27/28): split across two connectors of the wireless module socket.
- None of these UART pins is an LP GPIO, so a UART byte can wake the P4 from light sleep but not from deep sleep (SLP).

### Pins on the core board

The M2's free header GPIOs are 2, 8, 18, 19, 20, 38, 39, 40 and 41 (`lora-hub/POC-1b-m2-pins-and-radio-preset.md`).

| Use | Core board GPIO (suggested) | Note |
|---|---|---|
| UART TX to the display board | 39 | Any GPIO works through the GPIO matrix. 39 to 41 are the S3's JTAG pins; the M2 uses USB for JTAG. |
| UART RX | 40 | |
| Wake line, open drain, low to wake | 41 | Open drain needs the P4 pull-up, so the S3 never drives 3.3 V into an unpowered P4 |
| Load switch enable | 38 | Any output pin |
| Spare | 2 | Free for any use (the S3's strapping pins are GPIO0, 3, 45 and 46) |
| Spare | 8 | Free for any use |
| Spare | 18 | Free for any use |
| Not for the link | 19, 20 | The S3's native USB pins |

Levels:
- The link UART pins (GPIO47/48) are in the P4's `VDD_IO_5` bank, which only LDO4 feeds (the net match is by name, see "The board's power tree"). They run at 3.3 V once the firmware sets LDO4 to 3300 mV, the first step of board init. Before that, in the ROM and the bootloader, and in deep sleep, the bank voltage is not known (ME-8, the LDO4 voltage check, measures it).
- The wake line (GPIO9) is in the `VDD_LP` bank, which stays powered in deep sleep.
- The M2 header is 3.3 V (POC-1b, M2 pins and radio preset).
- A UART TX line idles high. So while the P4 is in deep sleep, starting up, or switched off, the S3 must set its TX pin low or high-impedance. A high pin would feed the `VDD_IO_5` bank, which may be unpowered, through the P4's pad protection diodes.
- The link above holds the RT-2 pattern (serial link and load switch) and PWR-3 (shared battery design) as decided. It adds one wire, the wake line, and one firmware rule for the S3's TX pin.

### The core board's firmware (HAL)

| Need | esp-hal 1.3.0 on the ESP32-S3 |
|---|---|
| UART | Yes (`Uart`, stable) |
| GPIO output, open drain | Yes (`Output`, `OutputConfig` with open drain) |
| Light and deep sleep with the link idle | Yes: light and deep sleep, timer, ext0, ext1 and pin wake sources in the S3 metadata; the sleep API is marked unstable |
| UART wake on the S3 | Not found in esp-hal 1.3.0. The core board sends, so it does not need one. |

The plan for the core board firmware is MP-4 (the repo's Rust hub on the M2, `docs/lora-hub/lora-hub-tracker.md`). The link code is not written for it yet.

### Load switch against deep sleep

| | Load switch off | P4 deep sleep | P4 light sleep, screen off |
|---|---|---|---|
| Display board draw | The switch's leakage only | The parts in "Board draw by part" that stay on, plus the C6 if its enable is not held | Same as deep sleep, plus the chip's light sleep figure |
| Wake to a drawn screen | About 4.6 s (estimate: the same cold boot as a deep-sleep wake, plus regulator start) | 4.6 s (RUN) | 0.15 to 0.22 s (RUN) |
| RAM and UI state | Lost | Lost | Kept |
| The C6's Wi-Fi link | Lost | Lost if the C6 is off; may keep running and drawing if not (see below) | Kept if the C6 stays on |

The wake time after power-on or deep sleep is mostly the first frame: 2.2 s in run 8. Most of it is likely the layout of the demo's long Read page (two `flex_update` steps of about 0.7 s each before the draw). That is a UI cost of the demo, and a smaller first screen can likely cut it. Deep sleep does not wake faster than the load switch, and it draws more. On this board, deep sleep is worth using only if the load switch is missing.

C6 during deep sleep: GPIO32 (C6 enable) is not an LP GPIO. ESP-IDF says holding a single pad through deep sleep needs chip revision v3.0 (IDF `soc/esp32p4/include/soc/soc_caps.h`, comment on `SOC_GPIO_SUPPORT_HOLD_SINGLE_IO_IN_DSLP`, "DIG-399"). The firmware tries `gpio_hold_en(32)`. If the hold fails, the 10 kΩ pull-up starts the C6 during deep sleep, and it draws tens of mA (I18443). Only a current measurement can tell.

## Power states

All draw figures are estimates at the board's 5 V input, summed from "Board draw by part". They leave out the DSI PHY and the PSRAM traffic of the video stream, which have no published figure ("not counted" below). Wake times are measured (RUN, runs 5 and 7 on 2026-12-15, the same within 10 ms; the ranges in Q2 (power features to add) also include the earlier runs).

| State | Draw (estimate) | Wake source | Wake to a drawn screen (RUN) | Source of the draw |
|---|---|---|---|---|
| Full on, backlight 100 % | About 0.52 to 0.95 A (2.6 to 4.7 W), plus the parts not counted | Not asleep | Not asleep | PARTS. Elecrow's wiki says 8 to 10 W "with screen"; this sum does not reach it, and only a measurement can settle which is right. |
| Dimmed to 10 % (LEDC duty 380 of 2047, about 19 %) | About 0.18 to 0.27 A | Not asleep | 50 ms (redraw only) | PARTS, with the backlight scaled by the PWM duty |
| Backlight off, panel asleep | About 43 to 60 mA, plus the parts not counted | Link command or timer | 170 ms | PARTS |
| Plus touch asleep | About 37 to 54 mA, plus the parts not counted | Link command or timer | 176 ms | PARTS |
| Plus C6 off | About 27 to 33 mA, plus the parts not counted | Link command or timer | 178 ms | PARTS |
| Plus DSI chain down | About 27 to 33 mA | Link command or timer | 220 ms | PARTS |
| Plus CPU 40 MHz while idle | About 21 to 27 mA | Link command or timer | 234 ms | DS13 (26 mA at 40 MHz) and PARTS |
| Light sleep, DSI kept | About 1.5 to 10 mA with the C6 off; add 10 to 21 mA with it on (as in the runs) | Timer (proved); GPIO9 low and a UART1 byte (armed, not proved) | 178 ms after the wake | DS13 (0.2 to 3.5 mA) and PARTS |
| Light sleep, DSI down | Same as above | Same as above | 216 ms after the wake | Same as above |
| Deep sleep | About 1 to 7 mA if the C6 stays held off; 11 to 28 mA if it starts | Timer (proved); GPIO9 low through ext1 (armed, not proved) | 4.6 s after the timer fired | DS13 (25 µA) and PARTS; I18443 for the C6 |
| Load switch off | Switch leakage | The core board, through the load switch | About 4.6 s (estimate: a cold boot) | Load switch datasheet, model not chosen |

The states of the idle policy (2026-12-16). In all of them the C6 is off and the touch controller is awake. The rows above count a running C6 until the row "Plus C6 off".

| State | Draw (estimate) | Wake source | Wake to a drawn screen | Source of the draw |
|---|---|---|---|---|
| Active, backlight 100 % | About 0.51 to 0.93 A, plus the parts not counted | Not asleep | Not asleep | The "Full on" row less the C6 (10 to 21 mA) |
| Dimmed to 10 % | About 0.17 to 0.25 A | A touch | No wait: brightness only | The "Dimmed" row less the C6 |
| Screen off | About 30 to 39 mA, plus the parts not counted | A touch (interrupt line, or the read every 250 ms) | 172 ms (stand-in touch) | The "Backlight off, panel asleep" row less the C6; the lower end has the GT911 in Green mode (3.3 mA) |
| Low state | About 4 to 13 mA | A touch, the same two ways; each sleep also ends by a timer after 250 ms at most | 213 ms (stand-in touch) | The light sleep row plus the GT911 in Green mode (about 2.5 mA at 5 V) or scanning (about 6 mA) |
| Low state with the radio chip on | About 43 to 60 mA, more while a radio is in use | The same | 210 ms (stand-in touch) | The "Backlight off, panel asleep" row: the clock stays at 360 MHz and the C6 runs |

## Board draw by part

Figures at 3.3 V are converted to the 5 V input with a buck efficiency of about 88 % (multiply by about 0.75). That efficiency is an assumption, not a datasheet figure for this board.

| Part | Draw | Condition | Source |
|---|---|---|---|
| Backlight LEDs through the MT9201 | 182 mA in the LEDs (176 to 187 mA): the 200 mV feedback voltage over the 1.1 Ω sense resistor R159 | Full brightness | MT9201 datasheet Rev1.0 p3 (https://wiki.adom.inc/api/pages/adom/mt9201/files/docs/mt9201-datasheet.pdf?v=01fe1309c1e2.b1); R159 from SCH |
| Backlight at the 5 V input | About 0.42 to 0.83 A | Full brightness, LED string at 9.6 to 19.2 V, 85 % driver efficiency (assumed) | The string voltage is not known for this panel: 7-inch 1024x600 panels list 9.6 V (Rocktech RK070CU05H, https://community.nxp.com/pwmxy87654/attachments/pwmxy87654/imxrt/29052/1/RK070CU05H_7display.pdf p6) and 19.2 V (Midas MDT0700JIHH-MIPI, https://www.farnell.com/datasheets/4321630.pdf p6) |
| MT9201 off | 1 µA max | Enable low (GPIO31 low) | MT9201 datasheet p3 |
| Panel logic and analog supplies | About 56 mA at 5 V (0.24 W at the panel) | Displaying | Midas MDT0700JIHH-MIPI p6, a 7-inch 1024x600 MIPI panel with the EK79007AD3 driver: 16 mA at 1.8 V, 19 mA at 9 V, 1.6 mA at 18 V, 0.6 mA. This board's panel is not named, so this is a like panel. |
| Panel asleep | 10 µA typical per supply | Sleep in, clock stopped | EK79007AD2 datasheet Rev 1.7 p39 (https://community.nxp.com/pwmxy87654/attachments/pwmxy87654/imx-processors/192302/5/EK79007AD2.pdf) |
| MT3608 panel boost | 0.1 mA not switching, 1.6 mA switching; 0.1 µA shut down (not possible here: enable pulled up) | | MT3608 datasheet p3 (https://atta.szlcsc.com/upload/public/pdf/source/20250821/8D1549802DC2303BE2CA526A4E3E08C6.pdf) |
| ESP32-P4 at 360 MHz | 35 mA (about 26 mA at 5 V); more while drawing | CPU idle (WAITI) | DS13 table 5-7 |
| ESP32-P4 at 40 MHz | 26 mA (about 20 mA at 5 V) | CPU idle | DS13 table 5-7 |
| ESP32-P4 light sleep | 0.2 to 3.5 mA, plus about 0.2 mA with PSRAM powered | Peripherals powered down (0.2 mA) to on (3.5 mA) | DS13 table 5-8 |
| ESP32-P4 deep sleep | 25 µA | | DS13 table 5-8 |
| PSRAM in the P4 package | 40 µA half sleep to 680 µA max standby | AP Memory APS256XXN-OBx9, a likely match (same voltage, width and clock) that Espressif does not name | https://www.apmemory.com/en/downloadFiles/0325021716tb786912 Rev 1.2 p28 |
| DSI PHY and PSRAM traffic of the video stream | Not counted | No published figure | None found |
| ESP32-C6 | 14 to 28 mA (about 10 to 21 mA at 5 V) with the CPU idle and the radio off; 78 mA with Wi-Fi receiving | Its firmware on this board is not known | ESP32-C6 datasheet v1.6, tables 5-7 to 5-10, p66 to 67 (https://www.espressif.com/sites/default/files/documentation/esp32-c6_datasheet_en.pdf) |
| ESP32-C6 off | 1 µA | Enable low | Same, table 5-11 |
| GT911 touch | 8 mA (about 6 mA at 5 V) scanning; 70 to 120 µA asleep | AVDD 2.8 V | GT911 datasheet Rev.10 section 10.4 p23 (https://files.waveshare.com/wiki/common/GT911_Datasheet.pdf) |
| Red power LED D14 | About 0.6 mA | 5.1 kΩ from 5 V, about 2 V across the LED (assumed) | SCH |
| STC8H1K08 battery monitor | 1.5 to 3.2 mA running (6 to 24 MHz); 0.4 µA in power-down | Its firmware and clock are not known | STC8H manual (2022-03-09) appendix S.2 (https://www.stcmicro.com/datasheet/STC8H-en.pdf) |
| TP4059 charger | 120 to 145 µA | 5 V present, no cell or cell full | TP4059 datasheet p3 (https://atta.szlcsc.com/upload/public/pdf/source/20161128/1480296095027.pdf) |
| CH340K USB serial chip | 4 mA at 3.3 V working, 0.08 mA suspended | With a USB host; no figure without one | WCH CH340DS1 V3D section 6.3 (https://www.hestore.hu/prod_getfile.php?id=21171) |
| ME6211 LDOs (camera 1.8 V and 2.8 V, audio 3.3 V, and IC8 for the STC8) | 30 µA each, typical | No load | ME6211 datasheet p9 to 11 (https://atta.szlcsc.com/upload/public/pdf/source/20250530/60CE153C45E33CC3B9EA78DF6714D2EA.pdf) |
| MT3406 bucks (3.3 V and 1.2 V) | 10 µA each, typical | No load | MT3406 datasheet p3 (https://dfsimg3.hqewimg.com/group6/M00/06/E0/wKhk6Gp5n2SAaqGtABKhlbP94-E873.pdf) |

The parts no firmware can switch sum to about 1 to 7 mA at 5 V: the LED (0.6 mA), the STC8 (0 to 3.2 mA), the charger (0.15 mA), the LDOs and bucks (0.2 mA), the idle boost (0.1 mA) and the CH340K (0.06 to 3 mA).

Also from SCH: R16 on the charger's PROG pin is 2 kΩ, which the TP4059 datasheet maps to a 430 mA charge current (410 to 450 mA, p3). That explains the "Maximum input current: 430mA" on Elecrow's wiki: it is the battery charge current. On battery, the P-FET marked Q3 on the schematic connects the cell straight to the board's 5 V net, so the whole board runs at the cell voltage (3.7 to 4.2 V) with no boost.

## Board runs (RUN)

Firmware: `display/firmware` with `--features power-test`, flashed to the board on 2026-12-15. The test steps through the states on a timer with no touch input. It logs each change with the CPU frequency and free memory, and each return with the time to a drawn screen ("drawn" means `lv_refr_now` finished: every flush of a full-screen redraw was copied to the frame buffer). Nobody watched the screen during these runs.

Run 7 (after the code cleanup, commit `75dd406`), the return lines:

```
power: test: step 0 (link self-test)
link: self-test: 9 of 9 passed
power: returned from backlight off, panel asleep: screen drawn 170 ms after wake (redraw 50 ms)
power: returned from plus touch asleep: screen drawn 176 ms after wake (redraw 50 ms)
power: returned from plus C6 off: screen drawn 178 ms after wake (redraw 50 ms)
power: dsi up in 157 ms
power: returned from plus DSI chain down (LDO3 off): screen drawn 220 ms after wake (redraw 54 ms)
power: dfs on: ESP_OK cpu_mhz=360
power: returned from plus DFS (CPU 40 MHz while idle): screen drawn 234 ms after wake (redraw 54 ms)
power: light sleep: ESP_OK slept 5000 ms, wake source timer
power: returned from light sleep, DSI kept: screen drawn 178 ms after wake (redraw 51 ms)
power: light sleep: ESP_OK slept 4999 ms, wake source timer
power: returned from light sleep, DSI down: screen drawn 216 ms after wake (redraw 54 ms)
power: test: step 9 (deep sleep)
power: boot: reset reason 8, wake source timer
power: returned from deep sleep: screen drawn 7606 ms after the timer fired; app start to drawn 5907 ms (redraw 5179 ms)
```

Other log facts:
- With the DSI chain down, free PSRAM rose from 31,365 KB to 32,565 KB: the frame buffer was freed.
- The PM lock dump with frequency scaling on listed only the running core's RTOS lock as held (`rtos0 CPU_FREQ_MAX`, runs 6 and 7), with the config line `CPU_MAX: 360, APB_MAX: 90, APB_MIN: 40`.
- Light sleep with the DSI chain kept logged one `lcd.dsi` "underrun happens" error at sleep entry (run 6).
- The link `STATUS` reply after `SCREEN OFF` read `screen=off bright=40` (run 7).

Run 8 (after the first frame fix, power-test build of the same code), the lines that changed:

```
perf: first frame: app start to drawn 2873 ms (draw 2186 ms)
power: test: step 9 (deep sleep)
perf: first frame: app start to drawn 2912 ms (draw 2184 ms)
power: returned from deep sleep: screen drawn 4610 ms after the timer fired
```

The other return lines of run 8 match run 7 within 1 ms, and the link self-test passed 9 of 9.

### First frame fix

The 645 `ttf_get_glyph_dsc_cb: cache not allocated` errors per boot were not a cache fault. In LVGL 9.5 (`src/libs/tiny_ttf/lv_tiny_ttf.c`, `ttf_get_glyph_dsc_cb`), Tiny TTF logs that text when the glyph is not in the font. The scripts page chains six fonts by fallback, so each glyph outside the first font logs one error per font that lacks it. Each line took about 6.3 ms on the 115200 baud console, and the main task waited for it. The lines ran from 3.3 s to 7.4 s after boot, and the task watchdog fired at 7.4 s.

The firmware now turns off that log target (`esp_log_level_set` in `main.rs`). The glyph cache was always in use.

| Figure | Before (run 7 and the normal boot of `75dd406`) | After (run 8 and the normal boot) |
|---|---|---|
| `cache not allocated` lines per boot | 645 | 0 |
| Task watchdog at boot | Fired | Did not fire |
| First full draw | 5.2 s | 2.2 s |
| App start to drawn | 5.9 s | 2.9 s |
| Deep sleep timer to drawn | 7.6 s | 4.6 s |
| Frame rate during the auto-scroll test | 21.2 fps | 21.2 fps |

## What the log cannot prove

- That the panel shows the picture after a return. The log proves the redraw reached the frame buffer, not the glass. Check by eye: run the power test and watch each return.
- That the CPU runs at 40 MHz while idle. The log shows the PM configuration (360 MHz max, 40 MHz min) and a lock list where no driver lock is held; any log line itself runs at 360 MHz.
- Wake by GPIO9 and by a UART1 byte. Both were armed and accepted, but only the timer woke the board: nothing is wired to J2 or J11.
- That the C6 stays off during deep sleep (see Q4, control from the core board).
- That the current drops in the low state. The counters prove the chip slept, not what the board draws.
- That the radio chip is off. The log has a pin level only.
- That `SLEEP LIGHT` and `SLEEP DEEP` work over the link. The power test called the same sleep functions on a timer; the self-test sent no sleep command. Also, the firmware sends `OK SLEEP` before it sleeps, so a light sleep that the chip refuses still answers `OK SLEEP` (the refusal shows only in the P4's own log). Update 2026-12-16 (RT-18, display firmware fault recovery): both commands ran through the link's command handler on the board, and after such a refusal the screen now comes back on. No command has yet come over the wire from a second board.

## Measurements for the owner

A USB power meter between the 5 V supply and the board is enough for most of these. Run the power test (`P4_POWER_TEST_FROM=N p4-hub/scripts/build.sh --features power-test`, then flash) and read the meter in each state; each held state lasts 6 s, and each sleep 5 s. For a slow meter, `P4_POWER_HOLD_S=30` in front of the build command holds each state and each sleep for 30 s. Each state logs `power: test: state X held for N s` when it ends, so a reading can be matched to its state. The test has 14 steps since 2026-12-16: steps 9 to 11 are the idle policy's screen off and low states, step 12 is a control, and step 13 is deep sleep.

| ID | Measure | Why |
|---|---|---|
| ME-1 | Current at the 5 V input in each state of the power test, the idle policy's states among them (steps 9 to 11) | Replaces every estimate in "Power states" |
| ME-2 | Current in deep sleep, and whether the C6 runs (its current, or a scope on its 3.3 V). Once with a normal power test build and once with `P4_DEEP_HOLD_PADS=1` in front of the build command. | Shows whether the GPIO32 hold works on chip revision v1.3, and whether hold-all-pads does better |
| ME-3 | The LED string voltage between test pads P63 (LED+) and P64 (LED-) at full brightness | Fixes the backlight figure, the largest load |
| ME-4 | Current with USB data unplugged (power through J10 pin 3) against USB to a computer | The CH340K's share of the floor |
| ME-5 | The voltage on J10 pins 1 and 2 with nothing connected | Confirms the 5 V pull-ups that rule out J10 for the S3 |
| ME-6 | A wake by GPIO9 low (J11 pin 5 to ground) and by a byte on J2, in light sleep and in deep sleep | Proves the two wake paths that only the timer proved so far |
| ME-7 | Look at the screen through one power test run, and leave a normal build alone for 3 minutes | Proves each return shows the picture, not only that the redraw finished, and that the screen dims at 30 s and goes dark at 2 min |
| ME-8 | The voltage on `VDDPST_5` (capacitor C60) at power-on before the app starts, and in deep sleep | Shows when the link UART pins are at 3.3 V, and so when the S3 may drive its TX pin high |
| ME-9 | Finger wake with the screen off, with a normal build and a serial monitor. Let the board idle for 2 min (screen off) and touch it. Let it idle for 2 min 15 s (low state) and touch it. Read the `idle: a touch ended ...` line each time. | `seen by the interrupt line` proves the GT911 moves its line with the screen off. `seen by a timed read` means only the 250 ms read found the finger. No line and a dark screen means touch wake does not work. Needs no meter. Done 2026-12-16: `seen by the interrupt line` both times. |

## Features that remain

| ID | Feature | Cost | Gain |
|---|---|---|---|
| FT-1 | Automatic light sleep with the screen off (tickless idle). Done 2026-12-16 for a board that stands alone: the low state. Not done with the link on: the UART would lose bytes. | A wake on a UART byte, or the link on the LP core (FT-4) | Light sleep between link polls with no command |
| FT-2 | Faster first frame after power-on or deep sleep. Part done: see "First frame fix" above. What remains is a smaller first screen, for example building the Read page's long text only when the page opens. | UI work in `ui.rs`, in RT-6 (GUI toolkit) territory | Most of the 2.2 s first frame that is left |
| FT-3 | Peripheral power-down in light sleep (`CONFIG_PM_POWER_DOWN_PERIPHERAL_IN_LIGHT_SLEEP`) | Experimental on v1.x; UART wake stops working | The P4 to 0.2 mA in light sleep |
| FT-4 | The link on the LP core | LP core firmware, and LP GPIO matrix routing away from GPIO14/15 | The HP cores sleep while waiting for commands |
| FT-5 | Panel reset on GPIO41 in the panel config | One line and a test | A hard reset path if the panel stops answering (DCS reads already hang) |
| FT-6 | `gpio_force_hold_all` before deep sleep (I18443). The code exists behind `P4_DEEP_HOLD_PADS`; see "Hold-all-pads trial". | A current reading to show what it gains (ME-2, the deep-sleep C6 check) | Keeps the C6 off in deep sleep if the single-pad hold fails |
| FT-7 | esp-hosted power save for the C6 | Needs esp-hosted on the P4, which so far only the radio test build has (RT-3, Rust on the ESP32-P4) | The C6 sleeps with Wi-Fi kept |
| FT-8 | Overlap the 120 ms panel wake wait with the touch and C6 wake | Small code change | About 10 ms off the wake time |
| FT-9 | The low state with the radio chip on: let the clock drop and the chip sleep | A test with a live esp-hosted link through a sleep, and likely FT-7 (esp-hosted power save) | The low state's saving for an app that uses Wi-Fi or BLE |
| FT-10 | Set the GT911's Green mode time from the firmware | A write to the controller's configuration, which the driver does not offer | A known scan current with the screen off |

## Open questions

- Which firmware does the C6 run as shipped, and what does it draw? Answered in part on 2026-12-16: esp-hosted 2.12.3 (RT-3, Rust on the ESP32-P4, "Radio proof on the board"). Its draw is not measured.
- After how long without a touch does this board's GT911 enter Green mode? Its stored configuration decides, and the firmware does not read it.
- Does the STC8 battery monitor sleep when no cell is fitted?
- Which LED string voltage does this panel use? ME-3 (the LED string voltage) answers it.
- Is Elecrow's 8 to 10 W right for this board, or for a board with the camera and speaker in use? ME-1 (current per state) answers it.

## Changes to other research

- RT-9 (power design) asked what the CrowPanel 430 mA figure means. It is the TP4059 charge current, set by the 2 kΩ PROG resistor (see "Board draw by part"). The note is added to `lora-hub/two-board-hub/RT-9-battery-options.md`.
- RT-9 (power design) sizes the load switch at 2 A or more from 8 to 10 W. The parts sum here (2.6 to 4.7 W) is lower, but it is not measured, so the 2 A size stays.
- `crates/hub-logic/src/board.rs` (the board model): the display board's figure is now 735 mA, the middle of this file's full-brightness sum at 5 V, and its source text cites this file.
- RT-3 (Rust on the ESP32-P4): the 32 kHz crystal is fitted on board V1.2 (see "The board's power tree").
- RT-2 (serial link and load switch): the pattern holds. The P4 side of the link is built and tested here; the core board side waits for MP-4 (the Rust hub on the M2).
