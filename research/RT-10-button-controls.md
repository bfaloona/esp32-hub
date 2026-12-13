# RT-10: Button controls on the core board
Status: research done 2026-12-12. Decided 2026-12-12 by the owner: option A, all four settings through the OLED menu on FUNCTION (the 3 s hold of option D is not taken). Option E and CHK-1 to CHK-6 are open.

## Question

How does the user reach four settings with the buttons on the core board (ThinkNode M2)? The four settings are hotspot on/off, LoRa radio on/off, OLED screen on/off, and wake the display board. A web page can switch the hotspot off after a confirm step that gives the menu steps to bring it back. Thus a button press must restore the hotspot even when the screen is off.

Source IDs (SRC-n) point to the table at the end. Text marked "Needs the core board (POC-1b)" is a claim that only a test on the real board can settle.

## Summary

| Item | Finding | Source |
|---|---|---|
| Buttons | Four: PWR (IO4), FUNCTION (IO47), RESET (EN pin), BOOT (IO0). | SRC-1, SRC-2, SRC-3 |
| Buttons the firmware can read | Two for normal use: FUNCTION (IO47) and PWR (IO4). Meshtastic reads both. BOOT (IO0) is readable too, but it is a strapping pin for flashing. | SRC-10, SRC-11, SRC-3 |
| MeshCore on the M2 | Reads FUNCTION only. Short press: next page. Long press (1 s): act on the page. Double press: previous page. Triple press: buzzer on/off. | SRC-5, SRC-7 |
| Meshtastic on the M2 | FUNCTION short: next screen. FUNCTION long (500 ms): menu for the current screen. FUNCTION held about 3.9 s: shut down. PWR short: previous screen. | SRC-11, SRC-12, SRC-13 |
| Free pins | IO2, IO8, IO18, IO19, IO20 are RTC pins (they can wake the chip from deep sleep). IO38 to IO41 are not. | SRC-1, SRC-14 |
| Feedback with the screen off | Buzzer (IO5) and red LED. The LED pin is in conflict between sources. | SRC-1, SRC-4, SRC-10 |

## Q1: Buttons on the ThinkNode M2

| Button | Pin | Active level | What Elecrow says it does | Source |
|---|---|---|---|---|
| PWR | IO4 | High. Meshtastic sets "active low" false and "pull-up" false. | Datasheet: "Short Press to Power On / Long Press for 3 Seconds to Power Off", and "After powering on, a short press turns off the screen." User manual: "Long press to power on or off". | SRC-1, SRC-3, SRC-10 |
| FUNCTION | IO47 | Low. MeshCore builds the button with "reverse" true (pressed = LOW) and no internal pull-up. Meshtastic uses its default, active low. | Single click: next screen page. Double click: send a position ping. Triple click: SOS alarm on the buzzer and LED. | SRC-1, SRC-5, SRC-6, SRC-11 |
| RESET | EN | Not given | "Restart ESP32-S3" | SRC-1 |
| BOOT | IO0 | Not given | Datasheet: hold with RESET to enter programming mode. User manual: "Switch screen display pages by single click." | SRC-1, SRC-3 |

Notes and conflicts:

- The datasheet and the user manual disagree on how to power on (short press against long press). Needs the core board (POC-1b).
- The datasheet gives 5 µA in the shutdown state with a battery connected. That suggests a hardware power switch that the PWR button controls. It is not known if the 3 s power-off is hardware or firmware. If it is hardware, no firmware can use a long PWR press. Needs the core board (POC-1b). (SRC-1)
- MeshCore `variant.h` defines `PIN_PWRBTN 4`. A GitHub code search found no other use of it in MeshCore. (SRC-4)
- The click actions (ping, SOS) come from Elecrow's documents. The Meshtastic `develop` code read for this note does not bind double or triple press when a screen is present (see Q2). Which firmware Elecrow describes is not known.
- LED pin: the datasheet gives IO1 for the red LED. MeshCore and Meshtastic both use IO6. Needs the core board (POC-1b). (SRC-1, SRC-4, SRC-10)
- The buzzer is on IO5 in both firmwares. (SRC-4, SRC-10)

## Q2: What the firmwares do with the buttons

### MeshCore (companion builds with the OLED)

The button exists only in builds that define `DISPLAY_CLASS`. On the M2 these are the companion builds (BLE, USB, Wi-Fi, serial). The repeater, room server and terminal chat builds have no button handler. (SRC-9, SRC-5)

| Press | Timing | Action | Source |
|---|---|---|---|
| Any press while the screen is off | | Turns the screen on. The press does nothing else. | SRC-7 (`checkDisplayOn`) |
| Short press | Release before 1000 ms | Next home page | SRC-5, SRC-7 |
| Double press | Second click within 280 ms | Previous home page | SRC-6, SRC-7 |
| Triple press (or more) | Clicks within 280 ms of each other | Buzzer on/off | SRC-6, SRC-7 |
| Long press | Held 1000 ms. The M2 sets 1000 ms in `target.cpp`. The 1200 ms constant in `UITask.cpp` is not used for this button. | In the first 8 s after start: enter the CLI rescue mode. After that: "Enter" on the current page. | SRC-5, SRC-7 |

Home pages: first (status), recent adverts, radio, Bluetooth (BLE build only), advert, and hibernate. GPS, sensor and discovery pages depend on build flags that this note did not check. Each page that has an action shows a hint line, for example "toggle: long press" on the Bluetooth page and "hibernate: long press" on the hibernate page. (SRC-7)

Other behavior:

- The screen turns off after a timeout (`AUTO_OFF_MILLIS` default 15 s; the running value comes from a saved preference). (SRC-7)
- Hibernate waits for the button release, then calls `powerOff()`. On ESP32 boards this turns off the screen and the radio, clears all wake sources, and enters deep sleep with no timer. (SRC-7, SRC-8)
- Feedback: short pop-up text on the OLED ("Advert sent!", "Recent adverts"). With the screen off there is no button feedback. (SRC-7)
- Boards with a joystick get a button lock (double press on the back button). The M2 build does not use the joystick path. (SRC-7)
- MeshCore light sleep on ESP32 wakes only on the LoRa interrupt pin (DIO1) and a timer. A button press does not wake it from light sleep. (SRC-8)

### Meshtastic (`develop` branch)

| Button | Press | Timing | Action | Source |
|---|---|---|---|---|
| FUNCTION (IO47) | Short | | Next screen frame | SRC-11, SRC-13 |
| FUNCTION | Long | 500 ms | Opens a menu for the current frame (for example home, system, position, LoRa, Wi-Fi, node list) | SRC-11, SRC-13 |
| FUNCTION | Long-long | 3900 ms default. Acts on release, with a lead-up tone. Ignored in the first 30 s after start "to avoid phantom shutdown from floating pins". | Shut down | SRC-11, SRC-12 |
| PWR (IO4) | Short | | Previous screen frame | SRC-11, SRC-13 |
| PWR | Long | 500 ms | `ALT_LONG` event | SRC-11 |

With no screen, Meshtastic binds double press to "send ping" and triple press to "GPS on/off". With a screen, as on the M2, it does not bind them. (SRC-11)

## Q3: One-button patterns and accessibility

| Pattern | Used by | Problem | Source |
|---|---|---|---|
| Short press cycles a list on the screen, long press acts | MeshCore and Meshtastic on the M2 | Needs the screen. Each setting takes several presses. | SRC-7, SRC-13 |
| Press counts (double, triple, "ten times") and long holds for rare actions | Consumer devices named in the article: a ZigBee light switch, a fitness band | The article warns that long lists of patterns look complex to users: "if it looks overly complicated in your documentation, how will this look to your customers?" It suggests long holds or several quick presses for rare actions. | SRC-15 |
| Add a second button | | "If it becomes clear that a single button isn't enough, add another with care." | SRC-15 |
| First press only wakes the screen | MeshCore | Prevents an action the user cannot see. Adds one press. | SRC-7 |
| Hold-off after start for destructive holds | Meshtastic (30 s) | Stops a floating pin or a held button at start from shutting the device down. | SRC-12 |
| Lead-up tone before a long-hold action | Meshtastic | Tells the user an action is about to happen, without the screen. | SRC-12 |

Accessibility reference. US Section 508 hardware rules are for federal information and communication technology (ICT) and do not apply to this hub. They are a useful checklist (SRC-16):

- 407.3.1: controls "tactilely discernible without activation" (the user can find the button by touch without pressing it).
- 407.5: for a timed response, alert the user "visually, as well as by touch or sound".
- 407.6: "operable with one hand", 5 lbf (22.2 N) maximum force.
- 302.1: "at least one mode of operation that does not require user vision". A hotspot restore that works with the screen off meets this idea.

Risks that follow from the sources:

| ID | Risk |
|---|---|
| RISK-1 | Users forget press patterns that have no label on the device. (SRC-15) |
| RISK-2 | A press in a pocket or bag triggers an action. An accidental "hotspot on" turns on the largest current draw on the core board (about 55 mA estimated, against 4.6 mA for the radio). (SRC-17) |
| RISK-3 | An accidental "radio off" loses messages without notice. "Off" actions are the costly direction. (SRC-17) |
| RISK-4 | Labels printed by Elecrow (double = ping, triple = SOS) do not match a new press map. |

## Q4: Extra buttons on the free pins

The datasheet shows a "12 pin GPIOS" block: IO2, IO8, IO18, IO19, IO20, IO38, IO39, IO40, IO41, 3V3, 5V (VBUS), GND. The connector type and pitch are not given. Needs the core board (POC-1b). (SRC-1, SRC-2)

| Pin | RTC pin (deep-sleep wake with ext0/ext1) | Light-sleep wake | Other functions and doubts | Source |
|---|---|---|---|---|
| IO2 | Yes | Yes | ADC1, touch | SRC-1, SRC-14 |
| IO8 | Yes | Yes | ADC1, touch | SRC-1, SRC-14 |
| IO18 | Yes | Yes | UART1 RX, ADC2 | SRC-1, SRC-14 |
| IO19 | Yes | Yes | USB D-. The datasheet shows the Type-C port on a USB-to-UART bridge (IO43, IO44), so IO19 is likely free. Needs the core board (POC-1b). | SRC-1, SRC-14 |
| IO20 | Yes | Yes | USB D+. Same note as IO19. | SRC-1, SRC-14 |
| IO38 | No | Yes | A MeshCore comment reads `DIO2 = 38`. The datasheet shows SX1262 DIO2 on the RF switch with no ESP32 pin. Needs the core board (POC-1b). | SRC-1, SRC-9 |
| IO39 | No | Yes | JTAG MTCK | SRC-1 |
| IO40 | No | Yes | JTAG MTDO | SRC-1 |
| IO41 | No | Yes | JTAG MTDI | SRC-1 |
| IO47 (FUNCTION, not free) | No | Yes | | SRC-14 |
| IO4 (PWR, not free) | Yes | Yes | | SRC-14 |

ESP32-S3 wake rules (SRC-14):

- ext0 and ext1 wake from deep sleep use RTC pins only, GPIO 0 to 21 on the ESP32-S3.
- ext1 wakes when any selected pin is low (`ANY_LOW`) or any is high (`ANY_HIGH`). All pins in one ext1 set use the same level.
- GPIO wake from light sleep works on any pin, RTC or digital.
- Internal pull-ups do not work when the RTC peripherals are powered down. Use external resistors, or keep the RTC peripheral domain on.

What this means for the hub:

- `board.rs` models the processor in light sleep, not deep sleep. In light sleep every candidate pin, IO47 included, can wake the chip. The firmware must add the button pin as a wake source, because MeshCore's sleep code wakes only on the radio pin. (SRC-17, SRC-8)
- If a later design uses deep sleep, the FUNCTION button (IO47) cannot wake the chip. The PWR button (IO4) and IO2, IO8, IO18, IO19 and IO20 can.
- A new button needs a wire to a pin, a wire to GND, and a pull-up (internal while awake; external for deep sleep). An active-low button fits ext1 `ANY_LOW` wake.
- Buttons outside the board need a place in the enclosure and a cable to the header. The enclosure is not designed yet.

## Q5: Options

All options assume light sleep or awake. All use the buzzer (IO5) and the LED for feedback when the screen is off.

| Option | How it works | How the user restores the hotspot with the screen off | Effort | Risks |
|---|---|---|---|---|
| A. Menu on the OLED | FUNCTION short press: next setting. FUNCTION long press (1 s): switch the shown setting. Same model as MeshCore and Meshtastic. | Press once to wake the screen, press until "Hotspot" shows, then hold 1 s. | Low. Firmware only. | Needs a working screen. Several presses. The web page must explain the steps, not "press the button". |
| B. Press patterns, no screen | For example: double press = hotspot, triple press = radio, long press = display board, PWR short = screen. | One fixed pattern (for example double press). Buzzer or LED confirms. | Low. Firmware only. | RISK-1 (users forget), RISK-2 and RISK-3 (pocket presses), RISK-4 (Elecrow labels). 280 ms multi-click windows are hard for some users. |
| C. Extra buttons on free pins | One button per setting, on IO2, IO8, IO18 and IO19 or IO20 (RTC pins). | Press the hotspot button. | High. Wiring, pull-ups, enclosure holes, a cable to the header. | Header type unknown. More parts. A labeled button per setting solves RISK-1. RISK-2 remains. |
| D. Hybrid | FUNCTION held about 3 s from any state: hotspot on, with a tone and LED blink, then the screen shows "Hotspot on". FUNCTION short and 1 s long: the menu of option A for the rest. "Off" actions only through the menu. | Hold FUNCTION about 3 s. Works with the screen off. | Low to medium. Firmware only. | The 1 s menu hold and the 3 s restore hold must not collide; a lead-up tone at 1 s helps. RISK-2 only turns things on, which costs battery but loses no data. The 3 s time conflicts with Meshtastic and Elecrow, where a 3 to 3.9 s hold means power off. |
| E. Use PWR as a second button | PWR short press: screen on/off (Elecrow's datasheet already describes this). FUNCTION: option A or D for the rest. | As in option A or D. | Low. Firmware only. | Works only if the firmware can read IO4 short presses while the board stays on. If the 3 s PWR hold is a hardware power-off, a long PWR press is not usable. Needs the core board (POC-1b). |

The options can combine. D and E together keep the restore on FUNCTION, put the screen on PWR (as printed by Elecrow), and leave the radio and the display board in the menu.

Fit (the decision is the owner's): D, with E added if POC-1b shows that IO4 is readable. D gives one gesture that works blind for the one action the web page promises. It also keeps every "off" action behind the screen, where the user can see what will change. It needs no hardware.

Owner's choice (2026-12-12): A. Option E (PWR for the screen) stays open until CHK-1. Risk of A: the hotspot restore needs a working OLED.

## Checks for POC-1b

| ID | Check |
|---|---|
| CHK-1 | Read IO4 in firmware: does a short PWR press reach the firmware? Does a 3 s hold cut power with no firmware help? |
| CHK-2 | Confirm the LED pin (IO1 or IO6). |
| CHK-3 | Measure FUNCTION (IO47) idle and pressed levels. Check for an external pull-up. |
| CHK-4 | Confirm that a FUNCTION press wakes the chip from light sleep with GPIO wake enabled. |
| CHK-5 | Identify the 12-pin header type and pitch. Check IO38 for a connection to the radio. Check that IO19 and IO20 are free. |
| CHK-6 | Confirm the power-on press (short or long). |

## Sources

MeshCore links use commit `0ec9083` (main, read 2026-12-12). Meshtastic links use commit `1620563` (develop, read 2026-12-12).

| ID | Source |
|---|---|
| SRC-1 | Elecrow, ThinkNode M2 datasheet V1.0, sections 4, 5.1 to 5.4 and 8: https://www.elecrow.com/download/product/CIL13002M/ThinkNode_M2_Meshtastic_Signal_Transceiver_DataSheet.pdf |
| SRC-2 | Elecrow wiki, ThinkNode M2 (the page URL names the NRF52840; the text describes the ESP32-S3 board): https://elecrow.com/wiki/ThinkNode-M2_Transceiver_Device%28Meshtastic%29_Power_By_NRF52840.html |
| SRC-3 | Elecrow, ThinkNode M2 user manual: https://elecrow.com/download/product/CIL13002M/ThinkNode-M2_User_Manual.pdf |
| SRC-4 | MeshCore `variants/thinknode_m2/variant.h`: https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/variants/thinknode_m2/variant.h |
| SRC-5 | MeshCore `variants/thinknode_m2/target.cpp`, line 21: https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/variants/thinknode_m2/target.cpp#L21 |
| SRC-6 | MeshCore `src/helpers/ui/MomentaryButton.cpp`: https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/src/helpers/ui/MomentaryButton.cpp |
| SRC-7 | MeshCore `src/helpers/ui/companion-new/UITask.cpp` (home pages lines 124-146 and 690-768, button loop lines 1114-1137, auto-off lines 1240-1260, helpers lines 1289-1341): https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/src/helpers/ui/companion-new/UITask.cpp |
| SRC-8 | MeshCore `src/helpers/ESP32Board.cpp` (power off, lines 52-94) and `ESP32Board.h` (light sleep, lines 78-112): https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/src/helpers/ESP32Board.cpp and https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/src/helpers/ESP32Board.h |
| SRC-9 | MeshCore `variants/thinknode_m2/platformio.ini`: https://github.com/meshcore-dev/MeshCore/blob/0ec908371c9e3e6c9244edff323990cfcf794a88/variants/thinknode_m2/platformio.ini |
| SRC-10 | Meshtastic `variants/esp32s3/ELECROW-ThinkNode-M2/variant.h`: https://github.com/meshtastic/firmware/blob/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/variants/esp32s3/ELECROW-ThinkNode-M2/variant.h |
| SRC-11 | Meshtastic `src/input/InputBroker.cpp` (alt button lines 328-347, user button lines 371-434): https://github.com/meshtastic/firmware/blob/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/src/input/InputBroker.cpp |
| SRC-12 | Meshtastic `src/input/ButtonThread.cpp` (shutdown on release, lines 278-291) and `ButtonThread.h` (timings): https://github.com/meshtastic/firmware/blob/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/src/input/ButtonThread.cpp and https://github.com/meshtastic/firmware/blob/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/src/input/ButtonThread.h |
| SRC-13 | Meshtastic `src/graphics/Screen.cpp` (frame and menu input, lines 2367-2466): https://github.com/meshtastic/firmware/blob/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/src/graphics/Screen.cpp |
| SRC-14 | Espressif, ESP-IDF sleep modes for ESP32-S3: https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-reference/system/sleep_modes.html |
| SRC-15 | IoT For All, "Building Better User Interfaces (UI) for IoT Devices": https://www.iotforall.com/building-better-user-interfaces-ui-iot-devices |
| SRC-16 | US Access Board, ICT standards (Section 508), sections 302.1 and 407: https://www.access-board.gov/ict/ |
| SRC-17 | This repo, `crates/hub-logic/src/board.rs` (current estimates and the light-sleep model) |
