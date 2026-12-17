# RT-9: Power design

Status: requirements recorded, owner answers for OQ-1, OQ-2, OQ-3 and OQ-5 recorded (2026-12-12). Analysis in `RT-9-battery-options.md`. PWR-3 (a Waveshare solar power manager feeds both boards) chosen 2026-12-12. Open: the Waveshare model, (B) or (C), and OQ-4 (whether the firmware needs the charge source and battery level).

## Question

How does the hub store energy, take charge from several sources, and feed both boards?

The answer decides the battery, the charger hardware, and how much power-state logic the firmware needs.

## Requirements (from the project owner, 2026-12-12)

| ID | Requirement | Note |
|---|---|---|
| PR-1 | Large capacity | About 10,000 mAh built in. Core mode must run multiple days on it. |
| PR-2 | Small battery for an emergency mode | Optional. Use: a reserve that keeps LoRa alive after the main battery is empty, a cell that runs the core board alone, or both, only if it adds little complexity. Dropping PR-2 is acceptable. See OQ-1. |
| PR-3 | Fast charging | A full charge of 10,000 mAh in under 5 hours. |
| PR-4 | "Good support for various levels of quality types of charge" (owner's words) | Named sources: hand crank, solar, 5 V USB. The owner's answer to OQ-5: both unsteady input and several USB charger types, with basic protections only. |
| PR-5 | Several power inputs in the long run | More than one source can be connected. |
| PR-6 | Simplicity | The owner ranks this beside flexibility. Prefer fewer parts and less firmware. |

## Open questions

| ID | Question |
|---|---|
| OQ-1 | What is the small battery for? Answered: either use, or both, if simple; dropping it is acceptable. Analysis: compare the complexity of each option. |
| OQ-2 | What charge time counts as fast for 10,000 mAh? Answered: under 5 hours. |
| OQ-3 | Does one battery feed both boards, or does the display board keep its own? Owner's answer: research both. Both are compared in `RT-9-battery-options.md`. PWR-3, chosen 2026-12-12, is the shared battery design (S). |
| OQ-4 | Does the firmware need to know the charge source and battery level, or only the battery voltage? |
| OQ-5 | Does PR-4 mean unsteady sources, several charger types (for example USB fast-charge standards), or both? Answered: both, with basic protections only. |

## Facts so far

- The core board (ThinkNode M2) has one battery connector and charges at 1 A over USB-C (Elecrow wiki). At 1 A, 10,000 mAh takes about 10 hours.
- The M2 datasheet block diagram shows an IP2301 charger chip, 1 A from USB (block diagram only, not confirmed on the board; `../lora-hub/POC-1b-m2-pins-and-radio-preset.md`). Whether the M2 has a power path is not stated.
- Elecrow's wiki gives 136 mA for the M2 with the screen off. That is about 73 hours on 10,000 mAh. Not measured by us.
- The display board (CrowPanel Advanced 7") has its own battery connector and charging circuit. Its current draw is not known yet.
- Many consumer USB power banks switch off at low current draw. Core mode may fall under that limit.
- Two chargers on one battery is poor practice: each can misjudge when the battery is full.
- Two matched cells wired permanently in parallel act as one battery. Two independent batteries need a power-switching circuit.

## Candidate designs

| ID | Design | For | Against |
|---|---|---|---|
| PWR-1 | All sources combine into one 5 V line that feeds the M2 USB port | Fewest parts, no firmware work | Limited to 1 A charging. Unsteady sources (crank, solar) reach the charger without conditioning. |
| PWR-2 | An external charger board with solar and USB inputs owns the battery and feeds both boards | Faster charging, proper solar handling | One more part. The M2 USB port becomes data only. |

POC-1 uses PWR-1 (plain USB power). For the finished hub, the owner chose PWR-3 on 2026-12-12: a Waveshare solar power manager owns the main pack and feeds both boards, and the M2 keeps its own 1000 mAh cell as the reserve (option a1). Open: model (B) with its built-in 10,000 mAh Li-Po, or model (C) with three 18650 cells (about 7,800 mAh, bought separately). PR-1 asks for about 10,000 mAh. Details and the checks still to run are in `RT-9-battery-options.md`.

## Analysis to do

- Measure core board current in core mode and standby.
- Measure display board current in expanded mode.
- Survey charger boards that take solar, crank and USB input, and their behavior on weak input. Done 2026-12-12 (`RT-9-battery-options.md`). Waveshare model (B) is not in the survey yet.
- Compare the small battery options (OQ-1) by complexity. Done 2026-12-12 (`RT-9-battery-options.md`).
- Compare one shared battery with one battery per board (OQ-3). Done 2026-12-12 (`RT-9-battery-options.md`).
- Run the three PWR-3 checks in `RT-9-battery-options.md`: the M2 power path, the meaning of the CrowPanel 430 mA figure, and the core board's lowest average draw.
- Answer OQ-4 with the owner.
