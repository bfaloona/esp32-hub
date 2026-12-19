# RT-9: Battery and charger options
Status: research done 2026-12-12. PWR-3 (an off-the-shelf solar power manager owns the main pack and feeds both boards) chosen by the owner 2026-12-12. Open: the Waveshare model, (B) or (C), and OQ-4 (whether the firmware needs the charge source and battery level).

This file supports `RT-9-power-design.md`. Requirement IDs (PR-1 to PR-6) and design IDs PWR-1 and PWR-2 come from that file.

Numbers marked "estimate" are our arithmetic, not measurements. Nothing here is measured by us.

## Facts this analysis depends on

| Fact | Source |
|---|---|
| ThinkNode M2: 1000 mAh cell, Type-C port rated 5 V / 1 A, charges the cell at 1 A. | https://elecrow.com/download/product/CIL13002M/ThinkNode-M2_User_Manual.pdf , https://www.elecrow.com/download/product/CIL13002M/ThinkNode_M2_Meshtastic_Signal_Transceiver_DataSheet.pdf |
| ThinkNode M2: the datasheet block diagram shows an IP2301 charger chip, 1 A from USB (block diagram only, not confirmed on the board; `../lora-hub/POC-1b-m2-pins-and-radio-preset.md`). Whether the board has a power path (load fed from USB while the cell charges) is not stated in the manual or datasheet found. | Same as above |
| CrowPanel Advanced 7": BAT port is PH2.0-2P, "with battery charging circuit", 3.7 to 4.2 V, "Maximum input current: 430mA". The charger chip is not named. | https://www.elecrow.com/wiki/CrowPanel_Advanced_7inch_ESP32-P4_HMI_AI_Display_1024x600_IPS_Touch_Screen_with_WiFi6_Compatible_with_ArduinoLVGL.html |
| CrowPanel Advanced 7": UART3-IN port takes 5 V ± 5 % (5.5 V max), 2 A max. "If the program utilizes screen functions, power consumption will reach 8-10 watts." | Same as above |
| CrowPanel Advanced 7": powered at 5 V 2 A through USB-C or the UART terminal, with a charge LED. | https://www.cnx-software.com/2025/12/23/crowpanel-advanced-7inch-review-part-1-esp32-p4-hmi-ai-display-hands-on-with-lvgl-factory-firmware/ |
| Waveshare Solar Power Manager (B): 3.7 V 10,000 mAh Li-Po on a PH2.0 socket, CN3791 solar charger with MPPT, SW6106 power-bank chip, 6 to 24 V solar, USB-C 5 V with PD input, 5 V / 3 A out on USB-A and USB-C, maximum charge current 4 A, about 4 h full charge at 9 V, metal case 108.0 × 71.0 × 25.2 mm. | https://www.waveshare.com/wiki/Solar_Power_Manager_(B) (wiki text, spec template and FAQ, read 2026-12-13) |
| Waveshare Solar Power Manager (B): $23.99, schema.org "InStock", 290 g. The page title and visible spec table say a 10,000 mAh Li-Po, but the visible features block says "Supports 18650 batt. x3 (NOT included)". | https://www.waveshare.com/solar-power-manager-b.htm (read 2026-12-13) |
| Waveshare Solar Power Manager (C): $19.99, schema.org "InStock", 190 g (no cells). | https://www.waveshare.com/solar-power-manager-c.htm (read 2026-12-13) |
| SW6106 (chip on (B); likely also on (C)): charge current 2.5 A from a 5 V input and 4 A from a fast-charge input above 5 V; boost output 5 V / 3 A, 18 W max; light-load threshold about 60 mA (with a 10 mΩ path switch); light-load shutoff after 32 s; NTC charge window 0 to 50 °C; charge and discharge at the same time, fast charge only when one port works. | https://files.waveshare.com/upload/0/05/SW6106_Datasheet_V1.0.pdf (Chinese, V1.0) |
| Example 1S 10,000 mAh pack (a laptop pack, 1S2P): has a protection circuit module (PCM), standard charge 0.2C, maximum continuous charge 0.5C (5 A), charge temperature 0 to 45 °C, discharge -20 to 60 °C. | https://files.pine64.org/doc/datasheet/pinebook/PL5267103P-3.7V-10000mAh-1S2P58-9-W101-7P%e6%ad%a3%e5%90%91-11.6.pdf |

### The CrowPanel battery port cannot be the display's main feed (unconfirmed)

430 mA at 3.7 V is about 1.6 W (estimate). The screen needs 8 to 10 W. Either the 430 mA figure is the charge current, or the board cannot run the screen at full power from its BAT port. The wiki does not say which. Check the board schematic (the wiki links it as "P4-7-sch") before any design feeds the display from a cell on BAT. Until then, this file assumes the display gets its power at 5 V through UART3-IN or USB.

## Energy and charge-time arithmetic (all estimates)

| Quantity | Value | How |
|---|---|---|
| Pack energy | About 37 Wh | 10 Ah × 3.7 V nominal |
| Core mode power | About 0.5 W | 136 mA (Elecrow figure, quoted in `RT-9-power-design.md`) × 3.7 V |
| Core mode runtime, 10,000 mAh | About 73 h | 10,000 / 136 |
| Display on, at 5 V | 1.6 to 2.0 A | 8 to 10 W / 5 V |
| Display-on runtime, shared pack | About 3.3 to 4.2 h | 37 Wh × 0.9 boost efficiency / 8 to 10 W |
| Charge at 1 A (M2 charger) | More than 10 h | 10 Ah / 1 A, plus the constant-voltage taper at the end |
| Charge from 5 V at 2 A (10 W) | About 4.5 to 5 h | About 8.8 W into the cell (88 % efficiency), 37 Wh / 8.8 W = 4.2 h, plus taper. Meets PR-3 only just, with no load. |
| Charge from 5 V at 3 A (15 W) | About 3.5 h | About 13 W into the cell |
| Charge from 9 V USB PD or QC (18 W) | About 2.5 to 3 h | About 16 W into the cell |
| Charge with the display on | Slow or none | 8 to 10 W of a 10 W input goes to the display |
| Charge from crank or small solar | Far over 5 h | Depends on the source. PR-3 cannot apply to these sources. |

Result: PR-3 (under 5 h) needs a charger that takes about 2.5 A or more into the cell. That means a 5 V source of 2 A or more, or a USB fast-charge source at 9 V. A plain 5 V / 2 A charger is at the limit.

## OQ-3: one shared battery (S) or separate batteries (D)

| Topic | (S) One shared 10,000 mAh pack | (D) Separate batteries |
|---|---|---|
| Wiring | External charger board owns the pack. Its 5 V output goes to the M2 USB-C port and, through a load switch that the M2 controls, to the CrowPanel 5 V input (UART3-IN or USB). The load switch must carry 2 A or more (estimate from 8 to 10 W). | D1: 10,000 mAh on the M2 battery connector, and a second cell on the CrowPanel BAT port. D2: external charger owns 10,000 mAh for the core board, and the display board has its own pack. |
| Charging both | One charger, one input. Both boards run from its 5 V output. | Two charge inputs (or a splitter), two chargers, two charge states to watch. |
| CrowPanel charger | Not physically bypassed. Leave the BAT port empty, so its charger has no cell to charge. | Used, if the CrowPanel keeps its own cell. Its charge current is not known (430 mA figure unclear). |
| Who owns the cell | The external charger board. The M2 charger only charges the M2's own 1000 mAh cell, if that cell stays (see OQ-1). | D1: M2 charger owns the big cell, at 1 A. D2: the external charger. The CrowPanel charger owns its own cell. |
| PR-3 (under 5 h) | Met if the charger board takes 2.5 A or more into the cell (see survey). | D1 fails: 1 A gives more than 10 h. D2 can meet it for the core pack. The display pack depends on the unknown CrowPanel charge current. |
| Runtime | Core mode about 73 h. Each hour of display use costs about 9 W (estimate), so about 18 h of core mode per display hour. | Core runtime does not drop when the display runs. Display runtime depends on its own cell and on the 430 mA question. |
| Part count | Charger board, pack, load switch. One charge input. | D1: two cells, no charger board, but fails PR-3. D2: charger board, two packs, two charge inputs. |
| Failure modes | One pack and one charger: if either fails, both boards stop (unless the M2 keeps its own cell, OQ-1 option a1). Display use drains the LoRa reserve. A low-load shutoff on the 5 V output can cut the core board (see below). | More points to fail, but the core board does not depend on the display pack. A user can forget to charge one pack. The display may not run at full power from its BAT port (unconfirmed). |
| Firmware | Drive the load switch (already in RT-2). Read pack level if the charger board reports it. | Same load switch question is gone, but firmware must report two battery levels. |

Summary: (S) has fewer parts and one charge input. Its main risk is that display use drains the same pack the LoRa node needs. (D) protects core runtime but doubles the charging work. D1 fails PR-3 and may not run the screen.

## OQ-1: the small battery

| Option | What it is | Added parts | What firmware must know | Complexity |
|---|---|---|---|---|
| a1. M2 keeps its own cell, fed at 5 V | The external charger's 5 V output feeds the M2 USB-C port. The M2 charger keeps its own 1000 mAh cell full. When the main pack's 5 V stops, the M2 runs from its cell. About 7 h at 136 mA (estimate). | None, if the M2 has a power path. Not confirmed: check the M2 schematic or test by pulling USB under load. | Whether 5 V is present (USB power detect, if the M2 exposes it), and the M2 cell voltage. Enter a low-power LoRa-only mode when 5 V is gone. | Lowest. Two chargers, but each owns its own cell. |
| a2. M2 cell behind an ideal diode | An ideal-diode part joins the main pack rail and the M2 cell, so the higher source feeds the M2. Example parts: TI LM66100 (integrated, includes reverse-polarity blocking), ADI LTC4412 (drives an external P-channel MOSFET). No ready-made breakout was found in these searches. | One or two ideal-diode parts on a small custom board. The 1000 mAh cell also needs its own charger. | Same as a1, plus which source is active. | Medium. Mostly repeats what a1 gets from the M2 for free. |
| b. Removable cell | A separate cell (for example an 18650 in a holder) that plugs into the M2 battery connector, charged by the M2 at 1 A. | Cell holder and connector. | Same as a1. Also whether the cell is present. | Low to medium. Gives a cell that runs the core board alone and can be swapped. |
| c. Drop it | No small battery. PR-2 is optional. | None. | Main pack level only. | None. When the main pack is empty, LoRa stops. |

Sources: LM66100 https://ti.com/product/LM66100 ; LTC4412 https://www.analog.com/en/products/ltc4412.html ; M2 manual and datasheet as above.

Note on a1 and (S): the 10,000 mAh pack first feeds both boards. The M2 cell is only touched after the pack stops, so it is a true reserve. Display use cannot drain it.

## Charger hardware survey

PR-3 needs about 2.5 A or more into the cell. "Power path" means the load runs from the input while the cell charges.

| Board | Chip | Charge current | Inputs | Power path | Low-load behavior | Price | PR-3 | Source |
|---|---|---|---|---|---|---|---|---|
| Waveshare Solar Power Manager (C) | Not named | 2.4 A max (wiki FAQ) | Solar 6 to 24 V with MPPT; USB-C 5 V with PD fast charge | Yes, charge and discharge at the same time (but not fast charge and fast discharge together) | "After 16 seconds of no load, it will turn off." Double-press BOOT for a low-current mode. | $19.99 | About 5 h at 2.4 A (estimate), at the limit | https://waveshare.com/wiki/Solar_Power_Manager_(C) , https://www.waveshare.com/solar-power-manager-c.htm |
| Waveshare Solar Power Manager (D) | Not named (wiki links SW6106 and CN3791 datasheets) | Not stated | Solar 6 to 24 V with MPPT; USB-C with PD | Not stated clearly | Not stated | Not checked | Unknown | https://waveshare.com/wiki/Solar_Power_Manager_(D) |
| BQ25895 board (ClimateGuard, Tindie) | TI BQ25895 | Up to 5 A | USB-C; chip input 3.9 to 14 V, 22 V absolute max; detects USB charger types and HVDCP | Yes, NVDC power path (chip) | Output 5 V / 3 A switched, 3.3 V / 500 mA always on. No auto-off stated. | $9.98, seller on a break | Yes, with 5 V / 3 A or 9 V input (estimate) | https://www.tindie.com/products/climateguard/battery-charge-board-with-i2c-control-on-the-bq258/ , https://www.ti.com/product/BQ25895 |
| TI BQ25798EVM | TI BQ25798 | Up to 5 A | 3.6 to 24 V (30 V absolute max), optional dual input, MPPT for solar | Yes, NVDC, plus a backup mode | Not applicable (I2C controlled) | Not checked; 12-week lead time at DigiKey | Yes (estimate) | https://www.ti.com/product/BQ25798 , https://www.ti.com/tool/BQ25798EVM , https://www.digikey.com.br/en/products/detail/texas-instruments/BQ25798EVM/15286863 |
| IP5328P power-bank modules | Injoinic IP5328P | Up to 5 A at the cell; 10 W max on 5 V input, 18 W on fast-charge input | 4.5 to 14 V, USB PD and other fast-charge inputs (QC input not supported) | Power-bank design | Output turns off when total power stays under 300 mW for about 32 s | Not checked | Yes on a fast-charge input; about 4.5 to 5 h on 5 V (estimate) | https://www.lcsc.com/product-detail/C188809.html , https://e2e.ti.com/cfs-file/__key/communityserver-discussions-components-files/138/IP5328-IC-CHARGER3.pdf |
| IP5306 power-bank modules | Injoinic IP5306 | Not checked | 5 V | Power-bank design | Output turns off when load stays under 45 mA for 32 s, unless an I2C version is set to stay on | Not checked | Not checked | https://electrokit.com/upload/quick/12/91/662c_IP5306.pdf , https://done.land/components/power/powersupplies/battery/chargers/charge-discharge/ip5306/ |
| CN3791 MPPT modules | Consonance CN3791 | 2 A (common 12 V module); up to 4 A (Soldered board) | Solar only. Common module needs a 12 V panel. Soldered board: 4.5 to 28 V. | No. The load sits on the cell. | Not applicable | Not checked | Solar only | https://docs.soldered.com/cn3791/overview/ , https://thepihut.com/products/mppt-li-ion-cn3791-charger-board |
| Adafruit BQ24074 (#4755) | TI BQ24074 | 1 A default, 1.5 A max by jumper | 5 to 10 V USB, DC or solar; input protected to 28 V; near-MPPT (cuts draw below 4.5 V) | Yes, load output up to 1.5 A, 4.4 V max | Not applicable | Not checked | No, about 7 h or more at 1.5 A (estimate) | https://learn.adafruit.com/adafruit-bq24074-universal-usb-dc-solar-charger-breakout.md?view=all |
| Adafruit BQ25185 boards | TI BQ25185 | 1 A max input | USB, DC, solar | Yes | Not applicable; fixed 6 h charge timeout | Not checked | No | https://learn.adafruit.com/adafruit-bq25185-usb-dc-solar-lithium-ion-polymer-charger/overview |
| DFRobot Solar Power Manager 5V (DFR0559) | CN3065 | 900 mA | Solar 4.5 to 6 V, USB | Yes, 5 V / 1 A output | Not stated | Not checked | No | https://wiki.dfrobot.com/Solar_Power_Manager_5V_SKU__DFR0559 , https://www.mouser.in/new/dfrobot/dfrobot-solar-power-manager-5v/ |
| Voltaic V50 "Always On" pack | Not named | Not checked | USB (do not use the USB-C PD port in Always On mode) | Pass-through charging | No low-current cutoff; about 7 mA own draw in this mode | Not checked | Not checked | https://voltaicsystems.com/always-on/ , https://www.voltaicsystems.com/v50 |
| Adafruit HUSB238 PD sink (#5807) | Hynetek HUSB238 | Not a charger | Asks a USB PD charger for a fixed voltage (for example 9 V) | Not applicable | Not applicable | $5.95 | Lets a 9 V-capable charger board get 18 W from a PD charger | https://www.adafruit.com/product/5807 |

Notes on the survey:

- Not found in these searches: a hobby breakout for the BQ25798 from Adafruit, SparkFun, DFRobot or Tindie. The BQ25895 board found has a seller on a break. Both chips need I2C setup for full use. On the BQ25798, MPPT is off at power-on and firmware must set the EN_MPPT bit (https://www.ti.com/document-viewer/lit/html/SLUAAI1).
- Waveshare (C): the wiki's Features list says built-in 10,000 mAh Li-Po with a PH2.0 connector; the product page and the wiki spec table say (C) takes three 18650 cells, not included. The product page wins (see the next note).
- Source check (2026-12-13): the wiki confirms 2.4 A maximum charge, the 16 s no-load shutoff with a double-press low-current mode, simultaneous charge and discharge (no fast charge and fast discharge together), 6 to 24 V solar with MPPT, and 5 V / 3 A out; the product page confirms $19.99. On the battery, the product page title is "Supports 3x 18650 Batteries", the wiki spec table puts "3x 18650 Li-ion battery 7800mAh (NOT included)" in the (C) column, and the product page names the 10,000 mAh Li-Po unit "Solar Power Manager (B)". Likely result: (C) holds three 18650 cells, about 7,800 mAh, bought separately. A 10,000 mAh pack means model (B), or a pack on the PH2.0 port, which is not confirmed for (C).
- No product from the last six months was confirmed in these searches. The BQ25798 datasheet has a June 2026 revision (https://www.ti.com/document-viewer/BQ25798/datasheet).

### The low-load shutoff problem

Core mode draws about 0.5 W at the cell, about 100 mA at 5 V, or more with converter loss (estimate). That is above the IP5306 limit (45 mA) and above the IP5328P limit (300 mW), but the margin is small. If the core board sleeps between LoRa receive windows, the average draw can fall under the limit and the pack turns off its 5 V output. The Waveshare (C) turns off after 16 s of no load and has a low-current mode; its threshold is not stated. Measure the core board's lowest draw (already in "Analysis to do") before choosing a power-bank chip. Option a1 for the small battery covers a shutoff: the M2 falls back to its own cell.

## Basic protections

| Protection | Why it matters here | Options found | Source |
|---|---|---|---|
| Reverse polarity | A crank generator's output polarity can depend on the turn direction. Solar leads can be swapped. | Bridge rectifier on the crank input. Charger boards with solar reverse protection (Waveshare C). Ideal-diode parts with reverse blocking (LM66100). | https://makezine.com/projects/hand-crank-usb-charger/ , https://waveshare.com/wiki/Solar_Power_Manager_(C) , https://ti.com/product/LM66100 |
| Overvoltage on crank input | The open-circuit voltage of a crank at high speed is not known: no source found. Chip input ratings: BQ25895 22 V absolute max; BQ25798 30 V absolute max (24 V operating); IP5328P input withstands 25 V; Adafruit BQ24074 board protected to 28 V; Waveshare (C) solar input 6 to 24 V. | Measure the crank's open-circuit voltage. If it can exceed the charger's rating, add a clamp (TVS diode) or a buck regulator ahead of the charger. | https://www.ti.com/product/BQ25895 , https://www.ti.com/product/BQ25798 , https://www.lcsc.com/product-detail/C188809.html , https://learn.adafruit.com/adafruit-bq24074-universal-usb-dc-solar-charger-breakout.md?view=all |
| Cell protection | Overcharge, overdischarge, overcurrent and short circuit on a 37 Wh cell. | Buy a pack with a protection circuit module (the example pack has one). Charger chips add their own limits (IP5328P lists battery overcharge, overdischarge and overcurrent). Keep charge current under the pack's maximum (0.5C = 5 A on the example pack). | https://files.pine64.org/doc/datasheet/pinebook/PL5267103P-3.7V-10000mAh-1S2P58-9-W101-7P%e6%ad%a3%e5%90%91-11.6.pdf , https://www.lcsc.com/product-detail/C188809.html |
| Temperature | Solar charging happens in the sun. The example pack allows charging only from 0 to 45 °C. | Use a pack with an NTC thermistor wired to the charger. BQ25895, BQ25798 and IP5328P support one; the Adafruit BQ24074 board supports an optional 10 kΩ NTC. Waveshare (C) lists over-temperature protection. | https://www.ti.com/product/BQ25895 , https://www.ti.com/product/BQ25798 , https://learn.adafruit.com/adafruit-bq24074-universal-usb-dc-solar-charger-breakout.md?view=all |

## Candidate designs

PWR-1 and PWR-2 are in `RT-9-power-design.md` and are not changed here.

| ID | Design | For | Against |
|---|---|---|---|
| PWR-3 | (S) with an off-the-shelf solar power manager (Waveshare C class). It owns the main pack ((B): 10,000 mAh Li-Po; (C): three 18650 cells, about 7,800 mAh). Its 5 V output feeds the M2 USB-C port and, through the load switch, the CrowPanel 5 V input. The M2 keeps its own 1000 mAh cell (OQ-1 a1). | One charger, one main pack, one load switch. Solar MPPT and USB-C PD input. No charger firmware. Reserve cell at no added parts (if the M2 has a power path). | 2.4 A charge gives about 5 h for 10,000 mAh, at the PR-3 limit (estimate). With (C) and three 18650 cells (about 7,800 mAh): about 4 h charge, about 57 h in core mode at 136 mA (estimates). 16 s no-load shutoff and an unclear low-load threshold. Charge level not readable by firmware. Crank may need its own regulator (6 V minimum on the solar input). Model choice, (B) or (C), open. |
| PWR-4 | Like PWR-1, but the source is an always-on power bank (Voltaic V50 class) that feeds both boards at 5 V. | Fewest custom parts. No low-current cutoff. A finished, enclosed product. | Charge time and inputs not checked. Solar and crank need their own conditioning. No charge data for firmware. USB-C PD port unusable in Always On mode. |
| PWR-5 | (S) with an I2C charger (BQ25798 class): dual input (USB and solar or crank), MPPT, 5 A, ADC, backup mode. Firmware on the M2 sets it up and reads charge source and level. | Meets PR-3 with margin (estimate). Wide input range (3.6 to 24 V). Answers OQ-4 fully: charge source, current and battery level. | No hobby breakout found; the TI EVM has a lead time. Firmware must configure it (MPPT off by default). Most firmware work of all designs. |
| PWR-6 | (D2) External charger owns 10,000 mAh for the core board; the CrowPanel keeps its own cell and charger. | Display use cannot drain the LoRa pack. | Two packs, two charge inputs. The CrowPanel BAT port may not run the screen at full power (430 mA figure, unconfirmed). More parts, against PR-6. |
| PWR-7 | (D1) 10,000 mAh on the M2 battery connector; the CrowPanel has its own cell. | No charger board. | Fails PR-3 (more than 10 h at 1 A). Same CrowPanel BAT question as PWR-6. |

### Fit with the owner's answers

PWR-3 with small-battery option a1 fits best. It has one main pack, one charger and one charge input (PR-6). It takes solar and USB-C PD (PR-4). It gives a LoRa reserve without added parts (PR-2). It meets PR-3 only at the limit, so PWR-5 is the next step if charge time or charge data (OQ-4) matter more than simplicity. Before either, three checks decide whether the fit holds:

| Check | Why |
|---|---|
| Does the M2 have a power path? | Option a1 depends on it. |
| What does the CrowPanel 430 mA figure mean? | Decides whether any design can feed the display from a cell on its BAT port. Answered 2026-12-15 in `../RT-17-display-board-power.md` (display board power): it is the TP4059 charge current, set by a 2 kΩ PROG resistor. On a cell, the board runs at the cell voltage through a P-FET. |
| What is the core board's lowest average draw? | Decides whether a power-bank style board turns off its 5 V output in core mode. |

## Model (B) survey (2026-12-13)

This section supports decision PD-3 in `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`. It does not record a decision. Sources are in "Facts this analysis depends on" at the top of this file.

### Which source to trust

- Battery: trust the wiki. On the (B) wiki, the overview, the features list, the spec table and the FAQ all say a built-in 10,000 mAh 3.7 V Li-Po on a PH2.0 socket. On the (B) product page, the title and the visible spec table say the same. The visible features block says "Supports 18650 batt. x3 (NOT included)", and the features list that says "embedded 10000mAh" is inside an HTML comment (hidden). The visible block is likely copied from the (C) page.
- The (B) wiki also has copy errors: its hardware overview uses the (C) picture.
- Charge current: the (B) wiki FAQ says 4 A maximum. The SW6106 datasheet agrees: 4 A from a fast-charge input above 5 V, 2.5 A from a 5 V input. The (C) wiki says 2.4 A for (C). The two wikis disagree, and the cause is not known.
- Chip: the (B) wiki names the SW6106 in its overview. The (C) wiki names it only in a hidden resources block, so the SW6106 on (C) is likely, not confirmed.
- Charge time: the (B) and (C) FAQs give the same times (about 4 h at 9 V, about 6 h from 18 V 10 W) for different capacities and charge currents. One of them is likely copied. Do not rely on "about 4 h" alone.
- Price and stock: trust the product pages (the page data says "InStock" for both on 2026-12-13). The listed weights may be shipping weights.
- The older PWR-3 figure "2.4 A, about 5 h for 10,000 mAh" came from the (C) wiki, before this (B) data.

### Model (B) facts

| Item | Model (B) | Source |
|---|---|---|
| Battery | One 3.7 V 10,000 mAh Li-Po pack, built in, on a PH2.0 socket | (B) wiki |
| Cell replaceability | Not stated. The pack plugs into a PH2.0 socket inside the metal case, so a matching 1S Li-Po pack with a PH2.0 plug likely fits (our inference). Not a field swap. | (B) wiki |
| Inputs | Solar 6 to 24 V with MPPT (DC-002 jack or screw terminal, MPPT SET switch). USB-C 5 V, with USB PD fast-charge input. | (B) wiki, product page |
| Charge current | 4 A maximum from a fast-charge input; 2.5 A from 5 V (chip figure) | (B) wiki FAQ, SW6106 datasheet |
| Charge time from empty | About 4 h at 9 V. About 6 h from an 18 V 10 W supply that simulates a panel. Same figures as the (C) FAQ (see above). | (B) wiki FAQ |
| Charge while the output runs | The chip does fast charge only when one port works. With a load on the output, charging falls back to 5 V, 2.5 A (chip figure). | SW6106 datasheet; (C) wiki precaution says the same |
| Output | 5 V / 3 A on USB-A (USB-OUT) and USB-C, with fast-charge output protocols. No 3.3 V rail. | (B) wiki spec table |
| Low-load shutoff | Not stated for (B). The chip turns off its output when the load stays under about 60 mA for 32 s. The (B) wiki calls the BOOT button "Reserved" and does not document the low-current mode that (C) has. | SW6106 datasheet, (B) wiki |
| Quiescent current | The spec table gives "<80mA" maximum for both (B) and (C). It does not say what state this is. The chip's own standby figure is 40 µA. | (B) wiki spec table, SW6106 datasheet |
| Protections | Overcharge, over-discharge (3.0 V), solar reverse polarity, over-temperature, overcurrent, short circuit. The chip has an NTC charge window of 0 to 50 °C; whether (B) wires an NTC to the pack is not stated. | (B) wiki, product page, SW6106 datasheet |
| Size, weight | Metal case, 108.0 × 71.0 × 25.2 mm. Listed weight 290 g. | (B) wiki spec table, product page |
| Price, stock | $23.99, in stock | Product page |

### Charge and runtime estimates

All numbers here are estimates. They use the same method as the (C) figures in PWR-3: capacity divided by 136 mA, with no converter loss.

| Quantity | (B) 10,000 mAh | (C) 7,800 mAh | How |
|---|---|---|---|
| Core mode runtime | About 73 h | About 57 h | Capacity / 136 mA |
| Core mode runtime with boost loss | About 66 h | About 52 h | Same, × 0.9 boost efficiency (Waveshare spec table) |
| Charge, 9 V PD charger, output idle | About 3 to 4 h | About 4 h | (B): 10 Ah / 4 A = 2.5 h, plus taper. (C): 7.8 Ah / 2.4 A = 3.3 h, plus taper. |
| Charge, 5 V charger, or any charger with the hub running | About 4.5 to 5 h | About 4 h | (B): the chip caps the cell current at 2.5 A, so 10 Ah / 2.5 A = 4 h, plus taper. A 5 V / 2 A charger gives about 9.3 W into the cell, about the same. (C): 2.4 A either way. The hub load also takes part of the input. |

In PWR-3 the M2 is always on the 5 V output, so the "hub running" row is the normal case.

If the "<80mA" quiescent figure is a real drain from the cell while the output is on, core mode runtime falls to about 46 h for (B) (10,000 / 216 mA) and about 36 h for (C) (7,800 / 216 mA). Measure it.

### Low-load shutoff on (B)

Core mode draws about 100 mA at 5 V (estimate, from "The low-load shutoff problem" above). That is above the chip's 60 mA threshold, but the margin is only about 40 mA. If the M2 sleeps between LoRa receive windows, the average draw can fall under the threshold, and (B) can turn off its 5 V output. On (C), the wiki documents a 16 s shutoff where the chip datasheet says 32 s, so the board does not always use the chip defaults. The 60 mA and 32 s figures for (B) are therefore a guess. On (C), the wiki also documents a low-current mode (double-press BOOT). On (B), no shutoff or low-current mode is documented. Option a1 (the M2 keeps its own cell) covers a shutoff on both models. Test (B) with the M2 in its lowest-draw mode before PH-5.

### (B) vs (C) against the requirements

| Requirement | (B) | (C) |
|---|---|---|
| PR-1: about 10,000 mAh, multi-day core mode | Meets: 10,000 mAh, about 73 h core mode (estimate) | Short: about 7,800 mAh, about 57 h core mode (estimate). Still multi-day. |
| PR-2: small reserve battery | Same for both: the M2 keeps its own cell (option a1). The low-load shutoff makes the reserve more important on (B), because (B) has no documented low-current mode. | Same for both. (C) has a documented low-current mode. |
| PR-3: full charge of 10,000 mAh in under 5 h | Output idle, 9 V PD charger: meets, about 3 to 4 h. Hub running or 5 V charger: about 4.5 to 5 h, at the limit (estimates). | Fills its 7,800 mAh in about 4 h. At 2.4 A, a 10,000 mAh equivalent needs about 5 h: at the limit (estimate). |
| PR-4: unsteady sources and several USB charger types, basic protections | Same as (C): 6 to 24 V solar with MPPT and reverse protection; USB-C 5 V and PD input; overcharge, over-discharge, overcurrent, short circuit, over-temperature. Crank needs 6 V minimum. | Same as (B). |
| PR-5: several inputs | Two inputs: solar and USB-C. Use of both at the same time is not stated. | Same as (B). |
| PR-6: simplicity | One unit, pack included, nothing to source. | Board plus three 18650 cells, bought separately. Cell quality depends on the seller. |
| Cell replacement | Pack inside the case, replace with a matching PH2.0 Li-Po pack | Standard 18650 cells, easy to swap and to find |
| Low-load behavior | Not documented. Chip default 60 mA / 32 s may not apply. No documented low-current mode. | 16 s shutoff, documented low-current mode |
| Size, listed weight | 108.0 × 71.0 × 25.2 mm, 290 g | 119.0 × 71.0 × 25.2 mm, 190 g (cells not included) |
| Price | $23.99 | $19.99 plus three cells (cell price not checked) |

### Recommendation

Recommended: model (B). It meets PR-1 (10,000 mAh, about 73 h core mode, estimate) and needs no cells to buy (PR-6). Inputs and protections are the same on both. On PR-3, (B) meets it only with the output idle and a 9 V PD charger; with the hub running, both models are at the limit. Three checks go with this recommendation:

- Test the (B) low-load behavior with the M2 in its lowest-draw mode, because the (B) wiki does not document a low-current mode.
- Measure the (B) idle drain against the "<80mA" spec table figure.
- Measure the (B) charge time from empty, with the output idle and with the hub running, on a 9 V PD charger.

Choose (C) instead if swappable, standard 18650 cells matter more than the 2,200 mAh of capacity and the cells to source.
