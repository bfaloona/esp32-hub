# MP-2: two existing forks on the M2

Date: 2026-12-14 (Pacific). Results of step MP-2 in [`docs/lora-hub/lora-hub-tracker.md`](../../docs/lora-hub/lora-hub-tracker.md) (EFF-3, an existing fork for several readers, in [RT-15, the next-step sketches](RT-15-next-step-sketches.md)).

## Result

One fork reaches the stopping point of MP-2. The M2 target of `eastmesh/serenity` served the same new public channel message to two browsers at one time, from the M2's own network. The M2 target of `Pietwars/DisAHRsterRadio-MeshCore` served its page to two devices, but its radio was likely on a German 869 MHz profile and heard nothing here.

So software that exists gives two readers on one M2 today. The two browsers were a phone and a Mac, not two phones.

How each claim is marked: a fact from a fork's source has a path in that fork. **[O]** is the owner's observation at the board. **[I]** is an inference of this file.

## What was tested

| Item | Content |
|---|---|
| Board | ThinkNode M2 (ESP32-S3, 4 MB flash), with the stock MeshCore Wi-Fi companion before and after the test. |
| Backup (SH-1) | The full 4 MB flash, read twice with the same hash, in a file outside git (XR-4). |
| Sender | The owner's second radio (a BLE LoRa device with the MeshCore phone app), on the Public channel, US preset. |
| DisAHRsterRadio | Commit `ff24a10f` (2026-10-31), target `dar_ThinkNode_M2_wifi`. |
| serenity | Commit `6e0fb1d` (2026-12-14), target `ThinkNode_M2_companion_radio_web`. |
| Local edit | Each clone had one edit: the US preset in the root `platformio.ini` (910.525 MHz, 62.5 kHz, SF 7). Both forks have the EU preset 869.618 MHz as the default build flag. |

## Build figures

| Fork and target | RAM | Flash |
|---|---|---|
| DisAHRsterRadio, `dar_ThinkNode_M2_wifi` | 159,876 bytes | 1,929,669 of 3,145,728 bytes (61.3%) |
| serenity, `ThinkNode_M2_companion_radio_web` | 173,840 bytes | 1,198,625 of 1,310,720 bytes (91.4%) |

DisAHRsterRadio uses a partition table with one large application partition. Serenity uses the default table with two application partitions, the same table as the stock image. Neither fork printed its free heap in the output that was read.

## DisAHRsterRadio

| Check | Result |
|---|---|
| Starts on the M2 | Yes. |
| Its own network | Yes, with no password, for at most 4 phones (`examples/companion_radio/DisasterPortal.h:342`). |
| Page on two devices at one time | Yes: a phone and a Mac **[O]**. |
| A public channel message from the air | No. The page showed no message **[O]**. |
| Stock settings carried over | No. The serial output said that the preference keys were not found. |

Likely cause of the missing message: the fork does not take the radio settings from the build flags. `examples/companion_radio/DarRadioPolicy.h` holds a fixed table of German 869 MHz profiles, and `MyMesh.cpp:1031-1036` sets fresh preferences to profile 3 (869.618 MHz, 62.5 kHz, SF 8, CR 8). The US preset in `platformio.ini` thus had no effect **[I]**.

Risk that was taken: the image ran for about 10 minutes, with two starts. Its build flags include an advert at start and a power of up to 22 dBm, so the board may have transmitted on 869.618 MHz. That frequency is not in a US band for this use. No transmit was shown, and none was ruled out.

The lesson for every later flash of other people's firmware: read in source how the radio gets its settings at start. The build flags do not prove the band.

Not checked: the project's issues, its contributors, and how active it is. The page text is German.

## Serenity

| Check before the flash | Result |
|---|---|
| Where the radio gets its settings at start | Two places. `std_init` starts the radio on the build values (`src/helpers/radiolib/CustomSX1262.h:56`). `MyMesh::begin()` then sets the radio from the saved settings (`examples/companion_radio/MyMesh.cpp:1019`). |
| The fork's 869 MHz preset table | It is compiled only for the T-Deck screen (`TDECK_DEVICE_UI`). The M2 target does not define that flag. |
| The built image | It holds the value 910.525 as a 32-bit float one time, and the value 869.618 zero times. |
| The stock image's saved settings | The flash keeps them: the partition table is the same. The stock image saved `/prefs.json`, and serenity reads that file with the same key names (`examples/companion_radio/DataStore.cpp:193`, `src/helpers/CompanionNodePrefs.h:107-110`). The backup holds the US preset. |

RadioLib itself was not read.

| Check on the board | Result |
|---|---|
| Starts on the M2 | Yes. The serial output had no restart in the time it was read. |
| Stock settings and key carried over | Yes. The page showed the node's name from the stock image, the US preset (910.525 MHz, SF 7, 62.5 kHz, CR 5), and the stock image's contacts (the owner's observation for the name and the preset, a screenshot for the contacts). This answers the "Not known" line of MP-2. The key itself was not compared. |
| Its own network | Yes. The saved settings held no Wi-Fi name, so the node opened its network at once, with no password. |
| Sign-in | The page asks for a web password. A new install has the fork's public default. |
| A password on the node's network | Yes. The setting "Keep it on, even when Wi-Fi works" took a password, and both devices joined again with it **[O]**. |
| A public channel message, two browsers at one time | Yes. The phone's page and the Mac's page both showed the same new message with the same time **[O]**. A screenshot of each is kept outside git. |
| The plain page `/eink` | Yes, it showed the message **[O]**, and a screenshot is kept outside git. The page gives its times in UTC until a time zone is set. |

Problems found:

| ID | Problem |
|---|---|
| SER-1 | On the phone, the page did not render while cellular data was on. The node's network has no internet, and the phone likely sent the requests over cellular. With cellular data off, the page loaded. |
| SER-2 | `pio run -t nobuild -t upload` fails in this fork: its `merge-bin.py` reads a variable that does not exist in that mode. The image was written with esptool in its place. |
| SER-3 | The node's network is open until the owner sets a password, and the MeshCore app connection on port 5000 has no password of its own. The fork's guide says so. |
| SER-4 | The flash figure is 91.4% of the application partition. |
| SER-5 | The serial line does not answer commands by default, so the radio settings were read from the page. |

Not shown:

- A second client that a script runs. A recorder on the Mac did not sign in, and its error was not kept. The two-browser result is the owner's observation and the two screenshots. The Mac's screenshot was taken after the Mac left the node's network: it shows the message that the page got earlier, with the page's "Device unreachable" label.
- More than two readers, a send from the page, a long run, and the free heap with clients connected.
- The node on a home Wi-Fi network and its own network at the same time.

## After the test

The stock image is back on the board, restored from the SH-1 backup file. The serial output after the restore shows the stock image's heap lines and no line of either fork.

## What this means for the path

- MP-2's question has the answer "yes, with serenity", for two readers and one message.
- Serenity keeps the stock settings and the node's name and contacts across a flash from the stock image, so a trial of it costs one flash and one restore.
- The hub layer that this repo plans now has an existing project to compare with. That comparison is not made here.
- A test report to each fork is the owner's decision each time. No report is sent.
