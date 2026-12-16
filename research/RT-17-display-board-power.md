# RT-17: Display board power and control from the core board

Status: research and board runs done 2026-12-15. Wake figures changed on 2026-12-16: see "Wake after the boot work". No current was measured: every current figure here is an estimate, with its source. The measurements the owner can make are listed at the end.

## Wake after the boot work

2026-12-16. RT-19 (display firmware flash layout, fonts and boot time) took the PSRAM memory test and LVGL's info-level log lines out of the boot. Every figure of "about 4.6 s" in this file, for the wake from deep sleep and for a cold start, is from before that work. The figures now, with the default font set:

| Wake | Before | Now |
|---|---|---|
| Deep sleep, from the timer to a drawn screen (power test build) | 4662 ms | 3359 ms |
| Cold start, from reset to a drawn screen (normal build) | 4542 ms | 3264 ms |
| App start to a drawn screen (normal build) | 2898 ms | 2565 ms |

The wake times of the other states did not change (each within 1 ms).

## Question

How far can firmware bring down the display board's power use (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3), and can the core board's ESP32-S3 control it?

## Short answer

- Q1 (what the firmware switched): the firmware before this work switched one thing, the backlight brightness. Everything else stayed on.
- Q2 (power features to add): the firmware can now switch off the backlight driver, sleep the panel and the touch controller, hold the ESP32-C6 off, tear down the MIPI-DSI chain, let the CPU drop to 40 MHz while idle, and enter light or deep sleep. Every state ran on the board and came back to a drawn screen.
- Q3 (lowest idle draw): the board does not get near the chip's own sleep figures. Parts that no firmware can switch stay on: a 3.3 V buck, a 9.6 V panel boost, three LDOs, a power LED, the USB serial chip and a battery monitor chip. See "Power states".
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
| Touch asleep | `esp_lcd_touch_enter_sleep` / `esp_lcd_touch_exit_sleep` (GT911 register 0x8040) | Ran | GT911 scan current | Included above; first touch read after wake returned `ESP_OK` | No touch wake |
| C6 off | GPIO32 low (`gpio_config`, `gpio_set_level`) | Ran | The C6's idle draw, likely tens of mA (I18443) | Not timed: no firmware uses the C6 yet. With Wi-Fi in use, a C6 restart and Wi-Fi reconnect add seconds (not measured). | Wi-Fi link lost |
| DSI chain down | `esp_lcd_panel_del`, `esp_lcd_panel_io_del`, `esp_lcd_del_dsi_bus`, `esp_ldo_release_channel` | Ran | The video stream (PSRAM reads, DSI PHY), LDO3; frees the 1.2 MB frame buffer (PSRAM free 31,365 to 32,565 KB) | 183 to 234 ms (the rebuild takes 157 ms) | Needed before frequency scaling or automatic light sleep: the DSI drivers hold PM locks while they exist (IDF `esp_lcd/dsi/esp_lcd_mipi_dsi_bus.c:67`, `esp_lcd_panel_dpi.c:280`) |
| Frequency scaling | `CONFIG_PM_ENABLE`, `esp_pm_configure` (360 MHz max, 40 MHz min) | Ran (needs the DSI chain down) | Chip idle 35 mA at 360 MHz to 26 mA at 40 MHz (DS13) | 234 ms (as DSI chain down) | None while the screen is on: the DSI locks keep 360 MHz, and the boot frame rate was the same with and without the option (21.0 and 21.2 fps) |
| Light sleep, DSI kept | `esp_sleep_enable_timer_wakeup`, `gpio_wakeup_enable`, `esp_sleep_enable_gpio_wakeup`, `esp_sleep_enable_uart_wakeup`, `esp_light_sleep_start` | Ran (timer wake) | Chip to 0.2 to 3.5 mA (DS13), RAM kept | 145 to 178 ms after wake | One DSI underrun error logged at sleep entry, harmless with the panel asleep |
| Light sleep, DSI down | As above, plus DSI chain down | Ran (timer wake) | As above, plus the video stream | 183 to 216 ms | None beyond the wake time |
| Deep sleep | `esp_sleep_enable_ext1_wakeup_io` (GPIO9 low), timer, `esp_deep_sleep_start` | Ran (timer wake) | Chip to 25 µA (DS13), if the C6 stays off (see below) | 4.6 s from the timer to a drawn screen; 2.9 s of it from app start, and 2.2 s of that is the first frame (run 8; 7.6 s before the first frame fix) | RAM lost: a full restart |
| Automatic light sleep with the screen off | `CONFIG_FREERTOS_USE_TICKLESS_IDLE`, `esp_pm_configure` with `light_sleep_enable` | Not tried | Between the frequency scaling and the light sleep figures, with no command needed | Not measured | Console output breaks during sleep |
| Peripheral power-down in light sleep | `CONFIG_PM_POWER_DOWN_PERIPHERAL_IN_LIGHT_SLEEP` | Not tried. Experimental; on v1.x it is the only path to CPU power-down in light sleep (IDF `esp_pm/Kconfig`, PCN 3.5) | Down to the 0.2 mA chip figure (DS13) | Not measured | Turns off UART wake (SLP) |
| LP core runs the link | `ulp_lp_core_*`, `lp_core_uart_*` | Not tried | The HP cores sleep while the LP core waits for commands (LPC) | Not measured | The LP UART's default pins GPIO14/15 carry the C6 SDIO bus on this board; another LP GPIO needs the LP GPIO matrix (LPC) |
| C6 power save through esp-hosted | esp-hosted-mcu host power save | Not tried | C6 light sleep while the P4 sleeps (HPS) | Not measured | Needs esp-hosted on the P4 |

Two findings from the runs:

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

The M2's free header GPIOs are 2, 8, 18, 19, 20, 38, 39, 40 and 41 (`POC-1b-m2-pins-and-radio-preset.md`).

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

The plan for the core board firmware is MP-4 (the repo's Rust hub on the M2, `docs/plan-m2-path.md`). The link code is not written for it yet.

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
- That `SLEEP LIGHT` and `SLEEP DEEP` work over the link. The power test called the same sleep functions on a timer; the self-test sent no sleep command. Also, the firmware sends `OK SLEEP` before it sleeps, so a light sleep that the chip refuses still answers `OK SLEEP` (the refusal shows only in the P4's own log). Update 2026-12-16 (RT-18, display firmware fault recovery): both commands ran through the link's command handler on the board, and after such a refusal the screen now comes back on. No command has yet come over the wire from a second board.

## Measurements for the owner

A USB power meter between the 5 V supply and the board is enough for most of these. Run the power test (`P4_POWER_TEST_FROM=N p4-hub/scripts/build.sh --features power-test`, then flash) and read the meter in each state; each held state lasts 6 s, and each sleep 5 s.

| ID | Measure | Why |
|---|---|---|
| ME-1 | Current at the 5 V input in each state of the power test | Replaces every estimate in "Power states" |
| ME-2 | Current in deep sleep, and whether the C6 runs (its current, or a scope on its 3.3 V) | Shows whether the GPIO32 hold works on chip revision v1.3 |
| ME-3 | The LED string voltage between test pads P63 (LED+) and P64 (LED-) at full brightness | Fixes the backlight figure, the largest load |
| ME-4 | Current with USB data unplugged (power through J10 pin 3) against USB to a computer | The CH340K's share of the floor |
| ME-5 | The voltage on J10 pins 1 and 2 with nothing connected | Confirms the 5 V pull-ups that rule out J10 for the S3 |
| ME-6 | A wake by GPIO9 low (J11 pin 5 to ground) and by a byte on J2, in light sleep and in deep sleep | Proves the two wake paths that only the timer proved so far |
| ME-7 | Look at the screen through one power test run | Proves each return shows the picture, not only that the redraw finished |
| ME-8 | The voltage on `VDDPST_5` (capacitor C60) at power-on before the app starts, and in deep sleep | Shows when the link UART pins are at 3.3 V, and so when the S3 may drive its TX pin high |

## Features that remain

| ID | Feature | Cost | Gain |
|---|---|---|---|
| FT-1 | Automatic light sleep with the screen off (tickless idle) | A sdkconfig change with a measured reason; the console breaks during sleep; needs the DSI chain down | Light sleep between link polls with no command |
| FT-2 | Faster first frame after power-on or deep sleep. Part done: see "First frame fix" below. What remains is a smaller first screen, for example building the Read page's long text only when the page opens. | UI work in `ui.rs`, in RT-6 (GUI toolkit) territory | Most of the 2.2 s first frame that is left |
| FT-3 | Peripheral power-down in light sleep (`CONFIG_PM_POWER_DOWN_PERIPHERAL_IN_LIGHT_SLEEP`) | Experimental on v1.x; UART wake stops working | The P4 to 0.2 mA in light sleep |
| FT-4 | The link on the LP core | LP core firmware, and LP GPIO matrix routing away from GPIO14/15 | The HP cores sleep while waiting for commands |
| FT-5 | Panel reset on GPIO41 in the panel config | One line and a test | A hard reset path if the panel stops answering (DCS reads already hang) |
| FT-6 | `gpio_force_hold_all` before deep sleep (I18443) | One call; holds every pad | Keeps the C6 off in deep sleep if the single-pad hold fails (ME-2, the deep-sleep C6 check) |
| FT-7 | esp-hosted power save for the C6 | Needs esp-hosted on the P4 | The C6 sleeps with Wi-Fi kept |
| FT-8 | Overlap the 120 ms panel wake wait with the touch and C6 wake | Small code change | About 10 ms off the wake time |

## Open questions

- Which firmware does the C6 run as shipped, and what does it draw?
- Does the STC8 battery monitor sleep when no cell is fitted?
- Which LED string voltage does this panel use? ME-3 (the LED string voltage) answers it.
- Is Elecrow's 8 to 10 W right for this board, or for a board with the camera and speaker in use? ME-1 (current per state) answers it.

## Changes to other research

- RT-9 (power design) asked what the CrowPanel 430 mA figure means. It is the TP4059 charge current, set by the 2 kΩ PROG resistor (see "Board draw by part"). The note is added to `RT-9-battery-options.md`.
- RT-9 (power design) sizes the load switch at 2 A or more from 8 to 10 W. The parts sum here (2.6 to 4.7 W) is lower, but it is not measured, so the 2 A size stays.
- `crates/hub-logic/src/board.rs` (the board model): the display board's figure is now 735 mA, the middle of this file's full-brightness sum at 5 V, and its source text cites this file.
- RT-3 (Rust on the ESP32-P4): the 32 kHz crystal is fitted on board V1.2 (see "The board's power tree").
- RT-2 (serial link and load switch): the pattern holds. The P4 side of the link is built and tested here; the core board side waits for MP-4 (the Rust hub on the M2).
