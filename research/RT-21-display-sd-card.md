# RT-21: SD card on the display board

Status: board runs done 2026-12-17, on the display board (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3), with one 8 GB FAT32 card. The owner cut the scope of R2-1 (SD card) to a minimal service: read, list, safe write and missing-card handling, with host tests and a few board proofs. "What stays open" lists the rest.

## Question

Can the display firmware use the SD card on SDMMC slot 0 while the radio link uses slot 1 of the same controller? How fast is it, and what does it cost? What does the firmware do when no card answers?

## Short answer

- The card works on slot 0 at 1 bit and 20 MHz while the radio link runs on slot 1. A card mount takes 41 to 49 ms, or 202 ms on the first mount after a power-on. 72 mounts during 80 Wi-Fi scans had no failure.
- esp-hosted 2.12.3 takes the whole SD controller down when it stops. The firmware's radio stop unmounts the card first and mounts it again after. It refuses to stop while the card still holds slot 0.
- Reads run at 362 to 793 KB/s and writes at 101 to 124 KB/s. A mount costs 0 to 2 KB of internal RAM.
- With no card, the board starts, draws its first frame and logs `card: state absent`. A card with no file system gives `card: state unreadable (no FAT file system)`, and the firmware does not format it.
- Long file names in UTF-8 work: Cyrillic, Japanese, an emoji and a 240-byte name list back with the same bytes. A 258-byte name is refused.

## What ran

The spike code ran first. It was a cargo feature, `sd-spike`, that is not in the final code. Then six board proofs ran with the storage service.

| Run | Build | Result |
|---|---|---|
| S0 (host struct shim) | normal and radio | A small C component, `p4_sdhost`, copies ESP-IDF's two default macros for the host and slot structs. Both builds pass. |
| S1w (test file) | normal | Mount 202 ms, 7460 MB. Sector 0 holds an MBR with a FAT32 partition (type 0x0b) at sector 8192. A 1 MB pattern file is written at 101 KB/s and read back at 508 KB/s with the same CRC-32. |
| S1a (card with the link up) | radio | Two mounts with the radio link up (42 and 49 ms), with an access point and a BLE advertisement up. Three reads of the 1 MB file match. |
| S1b (radio twice, no card) | radio | First try: a Wi-Fi object kept across a radio stop panicked when it was dropped. See "Findings". S1d (guarded radio stop) and S1f (mount with the radio off) cover the second radio start. |
| S1d (guarded radio stop) | radio | A radio stop with the card mounted is refused with `ESP_ERR_INVALID_STATE` and stops nothing. Unmount, stop, start, mount: three reads match. |
| S1e (card init under radio traffic) | radio | 8 minutes: a Wi-Fi scan every 2 s, and after 2 minutes a mount and unmount every 5 s. 27 baseline scans and 80 scans during the card phase, 72 mounts, no failure. |
| S1f (mount with the radio off) | radio | Mount with esp-hosted down, then a radio start with the card mounted. Listings before and after match; the scan works. |
| P1 (read and list) | `card-test` | `card: state mounted` 89 ms after the storage task starts. List of the root: 25 entries in 53 ms. The 1 MB file: 1291 ms, CRC-32 matches. In the rerun after the code review fixes, the run writes its own 1 MB file and reads it in 2826 ms, CRC-32 matches. |
| P2 (write) | `card-test` | A safe write of 64 KB over an existing name reads back the same. A streamed 1 MB write through a job: 8258 ms, reads back the same. The UTF-8 names above. All test files removed (six, then seven in the rerun with the 1 MB file). |
| P3 (`card-absent`) | `fault-test` | `card: state absent`, the first frame drawn, no fault for 30 s. |
| P4 (`card-corrupt`) | `fault-test` | `card: state unreadable (no FAT file system)` 44 ms after the storage task starts, then the first frame. The card was not changed: the fault zeroes only the copy of sector 0 in memory. |
| P15 (unmount before a deep sleep) | `fault-test`, `touch-hang` | After the wake sources are armed: `card: paused`, `card: quiesced before deep sleep`, then `deep-sleep-entry`. After the wake, `card: state mounted`. |
| P8 (radio) | `radio-test` | The card mounts at start, and the radio link comes up beside it. Both radios send for 20 s. At the stop: `card: paused`, `bus: esp-hosted down`, `card: resumed`, `card: state mounted`. |

In every proof run, the touch controller starts as before (its interrupt line is armed).

## Findings

- esp-hosted 2.12.3 calls ESP-IDF's `sdmmc_host_deinit()` when it stops, and that function takes down every slot. A mounted card would lose its controller. `platform/storage.rs` owns the only calls that start and stop esp-hosted. `hosted_stop` unmounts the card first and mounts it again after. It refuses a stop while the card still holds slot 0, and one lock covers every card init, every unmount and every esp-hosted start or stop.
- After esp-hosted stops, the controller reads "not up" but still counts one slot in use. A later card mount and a later esp-hosted start both work.
- A second radio start in one boot works: `esp_hosted_init`, then `esp_hosted_connect_to_slave`. A Wi-Fi object must be dropped before the stop and made again after the start. One kept across the stop gave `ESP_ERR_WIFI_NOT_INIT`, and its drop panicked in esp-idf-svc. The final firmware starts the radio once a boot.
- A slot 0 config with a pin field set to -1 is accepted without an error. It routes that pin through the GPIO matrix to the wrong pad. The firmware never sets a pin field; it keeps ESP-IDF's defaults for slot 0.
- Read speeds differ: 508 KB/s for the spike's reads with a 32 KB buffer, and 793 KB/s and 362 KB/s in two runs of the service's 16 KB reads. OPEN-3 lists what changed between the two runs.
- The spike measured 2 KB of internal RAM for the first mount and 0 to 1 KB for later ones. The service's own before and after lines are not a mount cost: the screen's start allocates at the same time.

## What changed in the firmware

- `base/src/storage.rs`: the storage service. It defines the trait `Storage` that apps use, with no call that waits, and the trait `CardHw` for the card itself. `Worker` runs the requests, `Queue` holds them and finds a stuck request, and `LocalStorage` runs both in one thread for the simulator and the tests. 41 host tests cover it.
- The safe write: the data goes to `NAME.p4new` and is synced. Then the old file becomes `NAME.p4old`, the new file becomes `NAME`, and the old one is removed. At mount, and before the first use of a path, the service cleans up a leftover `.p4new` or `.p4old`.
- `platform/storage.rs`: the real card, through ESP-IDF's FAT mount and `std::fs`. It runs on its own task: 12 KB stack in internal RAM, priority 1, core 1.
- The shell: a safe boot mounts the card only after the healthy run of 30 s. The card's removal check stops while the screen is off, and its task then sleeps until a request comes. The power layer unmounts the card on every path into a deep sleep, the `SLEEP DEEP` command of the link to the LoRa Hub included, once the sleep is sure to start. A planned restart unmounts it too.
- `sdkconfig.defaults`: long file names, up to 255 bytes, UTF-8, with the name buffer on the heap. FatFs's file lock is on for 4 files, so a job cannot rename or remove a file that it still has open.
- The simulator: `--card DIR` uses a folder as the card.

## What stays open

The owner's scope cut (2026-12-17) left these for later:

- OPEN-1: a second review of the design by another model.
- OPEN-2: a card page in the UI.
- OPEN-3: the speed at 40 MHz and 4 bits, and why the read speeds differ. Between the 1291 ms read and the 2826 ms read of P1 (read and list), three things changed: the file (the spike's, against one the service wrote just before the read), the test's poll period (5 ms, then 10 ms) and FatFs's file lock (off, then on for 4 files). The cause is not known.
- OPEN-4: a listing after the low state, and how much of the low state the board spends asleep with a card mounted. A 10-minute idle run of the normal build (`open4-idle.log`, 2026-12-17) entered the low state 131 s after the start with the card mounted, then ran 470 s more with no reset. The serial log is silent in the low state, so the time asleep is not known. No touch woke it, so no listing ran.
- OPEN-9: a lock-up of both cores in the low state with card traffic. The card test with `P4_CARD_LOAD=idle` lists the root every 30 s (`idle-list.log`, 2026-12-17). In the low state, two listings ran in 63 and 65 ms, then the interrupt watchdog reset the board; on the next boot it reset again within 25 s of the low state. Both times, core 0 was in a clock change (`mspi_timing_change_speed_mode_cache_safe`), waiting for core 1 to stop, and core 1 was in its own clock change (`do_switch` in ESP-IDF's power manager). Likely cause, not checked: the storage task on core 1 starts a clock change while core 0 runs one. The normal build has no card traffic in the low state (polling stops with the screen) and ran 470 s there without a reset. Card work in the low state must wait for a fix.
- OPEN-8 (closed): a crash in the touch bus at the start. On the first boot of the 10-minute idle run, the touch bus stayed busy, both touch controller addresses failed, and 2.5 s later the I2C driver's interrupt handler (`i2c_isr_receive_handler`) wrote to a flash address: a store access fault and a reset. The next boot found the controller at its second address and ran. Likely cause, read from the ESP-IDF 5.5.2 driver: a read cut short by its time limit leaves its place in the driver's op list, and `i2c_master_probe`, which the quick touch search used, does not reset it, so its interrupt reads past its own 2-op list. The fault test `touch-stale-read` (20 cut reads, each followed by the quick search) did not crash, but the probe missed the present controller in 9 of 20 searches. The quick search now reads 1 byte through a device handle, which resets that place first: 20 of 20 searches found the controller, and with `touch-absent` the quick searches stay silent and the full search still runs every sixth time. The crash itself was not reproduced, so the fix of the crash is likely, not proved.
- OPEN-5: board runs of the other card faults: a pulled card, a stuck card, a write cut at each step of the safe write, an exFAT card and a damaged card. The host tests cover each case in code.
- OPEN-6: a write during a scroll, and the frame times with a card mounted.
- OPEN-7: R2-1's open point: which file system the internal `storage` partition gets, if any.
