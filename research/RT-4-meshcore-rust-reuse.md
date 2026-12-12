# RT-4: MeshCore Rust code reuse

Status: first check done (2026-12-12). The client-and-repeater question stays open.

## Question

Which MeshCore Rust code can the hub reuse, and can one node be a client and a repeater?

## Finding

Both Rust ports have the MIT license, so the license allows reuse with the copyright notice kept. POC-1 (the first proof of concept, for the core board) does not copy code from either port. The hub needs only two packet types (group text and advert), and the upstream documents describe both, with the cipher taken from upstream `src/Utils.cpp`. The hub's parser is about 200 lines written from those documents.

Both ports stay useful as references for POC-1b and later: the radio driver setup, the receive loop, and the repeater logic.

## The two ports

Read on 2026-12-12 from shallow clones.

| | cm4ker/meshcore-rs | neilalexander/mcrs |
|---|---|---|
| Commit read | `2d79a81` (2026-12-05) | `cb387e6` (2026-12-10) |
| License | MIT (`LICENSE`, and `license = "MIT"` in the crate manifest) | MIT text without the title line (`LICENSE`) |
| Roles | Repeater with room server, and companion radio | Repeater only |
| Protocol crate | `crates/meshcore`: `no_std` with `alloc`, no I/O. Holds packets, crypto, routing, repeater, companion. | `protocol`: `no_std` with `alloc`. Holds packet and payload decoders. The decoder is fuzzed. |
| Crypto | Its own AES-128 and HMAC code on top of `sha2` | `hmac` and `sha2` crates. The AES code is in the repeater crate, not the protocol crate. |
| Firmware stack | esp-hal `~1.2.2`, Embassy, ESP32-S3 and ESP32-C6, also nRF52840 | esp-hal `1.1.2`, Embassy, ESP32-S3, also nRF52840 |
| SX1262 driver | Not checked | `lora-phy` from the lora-rs repository, pinned to a git revision |
| Boards | Heltec V3 and V4, LilyGo T3-S3, XIAO ESP32-C6, T-Echo, Pro Micro. No ThinkNode M2. | Heltec V3, V4 and others, RAK4631, XIAO nRF52840. No ThinkNode M2. |
| README language | Russian | English |

## What is reusable

| Need | Source | Note |
|---|---|---|
| Packet header, path and payload layout | Upstream `docs/packet_format.md` | Used for the hub's parser |
| Group text and advert payload layout | Upstream `docs/payloads.md` | Used for the hub's parser |
| Group message cipher | Upstream `src/Utils.cpp` (`encryptThenMAC`, `MACThenDecrypt`) | AES-128 in ECB mode with zero padding, then the first 2 bytes of HMAC-SHA256 over the ciphertext |
| SX1262 setup on ESP32-S3 with esp-hal | mcrs `platform/esp32` and `platform/peripherals/sx1262` | Reference for POC-1b |
| Light sleep between packets | meshcore-rs (its README lists this for the T3-S3) | Reference for the later power work |
| Repeater logic | Both ports | Only needed if the hub also repeats |

## Client and repeater on one node

Open. Upstream MeshCore ships the repeater and the companion as separate firmware. meshcore-rs also builds them as separate images, and its README lists "several virtual nodes on one device" as a roadmap item. mcrs is a repeater only. The hub in POC-1 only listens, so the question does not block it.

## Packet format the hub uses

Source: upstream meshcore-dev/MeshCore at commit `0ec9083` (2026-12-10), files `docs/packet_format.md` and `docs/payloads.md`.

- Packet: header (1 byte), transport codes (4 bytes, only for the two transport route types), path length (1 byte), path, payload.
- Header bits: route type in bits 0-1, payload type in bits 2-5, payload version in bits 6-7.
- Path length byte: hop count in bits 0-5, hash size minus 1 in bits 6-7.
- Group text payload (type `0x05`): channel hash (1 byte, the first byte of SHA-256 of the channel key), MAC (2 bytes), ciphertext.
- Group text plaintext: timestamp (4 bytes, little endian, Unix time), flags (1 byte), then text in the form `sender name: message`. The sender name is not verified.
- Advert payload (type `0x04`): public key (32 bytes), timestamp (4 bytes), signature (64 bytes), then app data: a flags byte, optional location (8 bytes), two optional 2-byte fields, and the node name.

The channel key is 16 bytes. The AES key is those 16 bytes. The HMAC key is the same 16 bytes followed by 16 zero bytes (upstream stores channel secrets in a 32-byte field and uses all 32 bytes for the HMAC).

## Test data

A real group text packet for the public channel is published in the README of michaelhart/meshcore-decoder (MIT, commit `819242d`):

`150011C3C1354D619BAE9590E4D177DB7EEAF982F5BDCF78005D75157D9535FA90178F785D`

Checked on 2026-12-12 with Python and OpenSSL, independent of the hub's code: the channel hash matches the public channel key, the MAC matches, and the plaintext decodes to a timestamp of 1758484279 and a short text message. The hub's parser test uses this packet.

The same README publishes a real advert packet. The hub's parser read it correctly in a one-time check on 2026-12-12. That packet is not in this repo, because an advert carries its owner's node name and public key. The advert test in the repo uses a synthetic packet.

## Public channel key

- Hex: `8b3387e9c5cdea6ac9e5edbaa115cd72`
- Base64: `izOH6cXN6mrJ5e26oRXNcg==`
- Source: upstream `docs/companion_protocol.md` lines 259-260 and `examples/companion_radio/MyMesh.cpp` line 114 (`PUBLIC_GROUP_PSK`), commit `0ec9083`.

The key is public by design. Anyone can read and send on the public channel.

## Radio settings for the US

| Setting | Value | Source |
|---|---|---|
| Frequency | 910.525 MHz | MeshCore app preset "USA", fetched 2026-12-12 from `https://api.meshcore.nz/api/v1/config` (the address is given in upstream `docs/radio_presets.md`) |
| Spreading factor | 7 | Same preset |
| Bandwidth | 62.5 kHz | Same preset |
| Coding rate | 5 (4/5) | Same preset |
| Sync word | Private LoRa sync word (`RADIOLIB_SX126X_SYNC_WORD_PRIVATE`, `0x12` in RadioLib) | Upstream `src/helpers/radiolib/CustomSX1262.h` line 56 |
| Preamble | 16 symbols | Same line |

The presets are suggestions that the MeshCore project can change. The same list has a separate "USA - Southern California" preset (927.875 MHz). Check the preset again before POC-1b puts a radio on the air. The firmware's compiled-in defaults in upstream `platformio.ini` (869.618 MHz, SF8) are European and do not apply.

The simulator shows these values. It does not use a radio.
