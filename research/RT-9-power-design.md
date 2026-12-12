# RT-9: Power design

Status: requirements recorded, analysis not started.

## Question

How does the hub store energy, take charge from several sources, and feed both boards?

The answer decides the battery, the charger hardware, and how much power-state logic the firmware needs.

## Requirements (from the project owner, 2026-12-12)

| ID | Requirement | Note |
|---|---|---|
| PR-1 | Large capacity | About 10,000 mAh built in. Core mode must run multiple days on it. |
| PR-2 | Small battery for an emergency mode | Open. The owner marked this with question marks. See OQ-1. |
| PR-3 | Fast charging | No target rate set yet. See OQ-2. |
| PR-4 | "Good support for various levels of quality types of charge" (owner's words) | Named sources: hand crank, solar, 5 V USB. Claude's reading: the charger must cope with weak and unsteady input, not only a clean wall supply. It could also mean support for several charger types. See OQ-5. |
| PR-5 | Several power inputs in the long run | More than one source can be connected. |
| PR-6 | Simplicity | The owner ranks this beside flexibility. Prefer fewer parts and less firmware. |

## Open questions

| ID | Question |
|---|---|
| OQ-1 | What is the small battery for? Possible readings (Claude's, not the owner's): a reserve that keeps LoRa alive after the main battery is empty, or a removable cell that runs the core board alone. |
| OQ-2 | What charge time counts as fast for 10,000 mAh? |
| OQ-3 | Does one battery feed both boards, or does the display board keep its own? |
| OQ-4 | Does the firmware need to know the charge source and battery level, or only the battery voltage? |
| OQ-5 | Does PR-4 mean unsteady sources, several charger types (for example USB fast-charge standards), or both? |

## Facts so far

- The core board (ThinkNode M2) has one battery connector and charges at 1 A over USB-C (Elecrow wiki). At 1 A, 10,000 mAh takes about 10 hours.
- The charger chip on the M2 is not identified.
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

POC-1 uses PWR-1 (plain USB power). Neither design is chosen for the finished hub.

## Analysis to do

- Measure core board current in core mode and standby.
- Measure display board current in expanded mode.
- Survey charger boards that take solar, crank and USB input, and their behavior on weak input.
- Answer OQ-1 to OQ-5 with the owner.
