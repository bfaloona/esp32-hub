# RT-11: Localization research, recommendations
Status: research done 2026-12-13 (Pacific). No decision is made. Decisions L10N-1 to L10N-12 wait for the owner.

This report combines four group reports on the research questions in `research/lora-hub/two-board-hub/RT-11-localization.md` (the topic file).

## How to read this report

| Item | Meaning |
|---|---|
| GRP1 to GRP4 | The four group reports: GRP1 mesh text in and out (RQ-1 to RQ-7), GRP2 drawing text on three screens (RQ-8 to RQ-12), GRP3 UI strings, language choice and formats (RQ-13 to RQ-19), GRP4 survival content (RQ-20 to RQ-25). They are working files in the git-ignored `local/` folder (`local/rt11-grp1-findings.md` to `local/rt11-grp4-findings.md`). This report carries the evidence that matters from them: numbers, test results, and sources. |
| Citations | "GRP1 RQ-3" is a question answer in a group report. "GRP2 T-1" is a test in that group's report. Test IDs, gap IDs and option IDs repeat across groups, so each carries its group. |
| Source IDs | Always qualified: "topic S-2" (topic file section 6), "GRP1 S-101" (S-101 to S-121), "GRP2 S-50" (S-50 to S-64), "GRP3 G-4" (G-1 to G-14), "GRP4 S-2" (GRP4's own S-1 to S-36, which collide with the topic IDs), "RT-5 S-9" (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md`). Section 7 lists them all. |
| IDs new in this file | TR-n top recommendations, CON-n conflicts, COR-n corrections, HW-n POC-1b measurements, OG-n open gaps. Options for a decision take the decision ID and a letter (L10N-2-a). |
| Other decision IDs | SC-n: RT-5. MC-n: `research/lora-hub/RT-12-meshcore-deployment-models.md`. PD-n and PH-n: `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`. DEC-4 is the display board stack and toolkit (PD-2). |
| Examples | Names (`TrailHub`, `Robin`, `Ann`) are invented. Language names describe what a source publishes or what a test used. No source in the repo sets the hub's languages (topic F-26). Translations in the samples are unreviewed drafts by a research agent, for length only. |
| Repo lines | From commit `a39c1d8` or the working copy on 2026-12-13. |

### Test record

All tests ran on copies of the repo in a session scratch folder.The test copies, screenshots and logs are not copied to the repo (OG-1), so the results below are the record.

| Group test | What ran | Key result |
|---|---|---|
| GRP1 T-1, T-2 | Test strings through the hub's real `parse` (feature `sim`), against a grapheme cut with `unicode-segmentation` 1.14.0 and `icu_segmenter` 2.4.0 (the two must agree). An emulation of the upstream MeshCore channel cut. | Code point cuts change 11 of 11 test clusters (RQ-1 table in L10N-2). An upstream cut always shows as an incomplete UTF-8 sequence at the very end of the text. |
| GRP1 T-3 | Firmware copy with a probe function, one build for each crate, `xtensa-esp32s3-none-elf`, profile `release` from `firmware/Cargo.toml` (opt-level `s`, fat LTO, codegen-units 1), each crate with `default-features = false`. Sizes from `llvm-size`. | Flash deltas for segmenters, normalizers and `unicode-security` (L10N-2, L10N-3). |
| GRP1 T-4 | `maxlength` in headless Chrome 159.0.8154.59, text typed with DevTools `Input.insertText`. | `maxlength` counts UTF-16 code units and splits clusters (L10N-2). |
| GRP1 T-5 | Grep of 4 MeshCore client clones (meshcore-web `e9b3268`, meshcore.js `35646c1`, meshcore-decoder `819242d`, MeshCore `0ec9083`) for normalization, confusable and control filters, with a known-positive control query (`Segmenter`, `utf8`). | No normalization or look-alike check in any of them. |
| GRP2 T-1 to T-4 | A static bidi test page and the simulator copy with the new markup, in Chrome 159.0.8154.59 and Playwright WebKit 26.6. The 72 `hub-logic` tests on the changed copy. | Markup variant B holds an override inside a name, except after a stray U+2069 (L10N-5). All 72 tests pass. |
| GRP2 font builds | Firmware copy with `embedded-graphics` 0.8.2 and `u8g2-fonts` 0.9.1, one font for each Cargo feature, `cargo +esp build --release` for `xtensa-esp32s3-none-elf`. Cost is the growth of `.text` plus `.rodata` over the same build with no font (97,437 bytes). | Font flash table in L10N-8. |
| GRP2 T-5 | Host program that draws 9 test strings with both OLED renderers, with and without `unicode-bidi` 0.3.18 and `ar-reshaper` 1.5.0. | Renderer behavior table in L10N-8. |
| GRP3 T-1 | One `#![no_std]` + `alloc` library for each candidate crate, `cargo +esp build --release -Zbuild-std=core,alloc`, for `xtensa-esp32s3-none-elf` and `riscv32imafc-unknown-none-elf`. rustc 1.100.0-nightly (860c29730 2026-11-16). | Pass or fail table in L10N-6. Both targets gave the same results. |
| GRP3 T-2 | Firmware copy with a probe module that takes a run-time value, so LTO cannot fold it. Sizes from `xtensa-esp32s3-elf-size -A` and `espflash save-image --chip esp32s3`. | Catalog and ICU4X flash deltas (L10N-6, L10N-11). |
| GRP3 T-3, T-4 | A script that counts the string literals in `pages.rs`, `meshcore.rs`, `lib.rs`, `board.rs`, `events.rs`. A host test that prints real frame and page sizes. | String inventory and page budget figures (L10N-6, L10N-12). |
| GRP3 T-5, T-6 | MessageFormat 2 end to end with `mf2-runtime` 3.0.0 (host test and firmware link). ICU4X trimmed data with `icu4x-datagen` 2.4.0. | T-5 passes. T-6 did not finish (OG-4). |
| GRP4 measure | `curl` of the ready.gov "water" page in 11 languages, then the UTF-8 bytes of the main article text. GitHub API file sizes for the 118 English and Thai guides of the sibling project. | Translation size ratios (L10N-10). |

### Firmware size baselines

The groups measured four different baselines. Each is a stub build with no Wi-Fi and no radio code. Compare deltas within one group only; do not add deltas from different groups (CON-6).

| Who | Build | Figure |
|---|---|---|
| RT-5 (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:44`) | Dev profile | 221,717 bytes code, 4,820 bytes data |
| GRP1 T-3 | Release, fat LTO, with an empty probe | 108,253 bytes `text` + 4,420 bytes `data` |
| GRP2 font builds | Release, fat LTO, OLED draw code with no font | 97,437 bytes `.text` + `.rodata` |
| GRP3 T-2 | Release, fat LTO | Image 126,896 bytes (`espflash save-image`); sections `.text` 61,289, `.rodata` 35,720, `.data` 4,420, `.rwtext` 9,700 |

## 1. Top recommendations, in the order to do them

TR-1 to TR-3, TR-5 and TR-6 do not depend on any language choice. TR-1 and TR-2 are security fixes for the pages and the event log as they are today, with English as the only UI language. TR-4 runs in POC-1b, and TR-6 must be done before posting (PH-4).

| ID | Recommendation | Why now | Decision | Evidence |
|---|---|---|---|---|
| TR-1 | Done 2026-12-13 (`crates/hub-logic/src/text.rs`; the future post form must use it too). Add one `hub-logic` function that neutralizes characters in mesh names, mesh text and log lines. Replace with U+FFFD: C0 and C1 controls (except tab, LF and CR in text), the bidirectional embeddings and overrides U+202A to U+202E, the isolates U+2066 to U+2069, and noncharacters. Use the same function on the receive path, the log and the future post form. | Today a name with U+202E reverses the rest of an event row on `/debug` ("Ann3) hello (daernu 1 ,derots", GRP2 T-1 case E2). The log filter replaces category Cc only, so it passes U+202E, U+2066, U+2028 and U+200B (GRP1 T-2). This must land before or with TR-2: a stray U+2069 in a name ends the isolation of `bdi` in both engines tested (GRP2 T-1 case E3). | L10N-3 | GRP1 RQ-3, GRP2 RQ-8 |
| TR-2 | Mark mesh text for direction on the pages: `bdi` around each name, `dir="auto"` on the element that holds a message, `.msg p{text-align:start}`, and logical properties in `crates/hub-logic/src/style.css:27`. | A right-to-left message shows today with its punctuation on the wrong side, aligned left (GRP2 T-1 case M2). The change costs 11 bytes for each node item, 22 bytes for each message item, and about 40 bytes of CSS. All 72 `hub-logic` tests pass with it. Recompute the item budget first (CON-2). | L10N-5 | GRP2 RQ-8, RQ-9 |
| TR-3 | Two small fixes. (a) When a message ends in an incomplete UTF-8 sequence, drop those 1 to 3 bytes and mark the message as cut, in place of a trailing U+FFFD. (b) Make the OLED width test count display cells, not bytes (`crates/hub-logic/src/lib.rs:273`). | (a) Stock MeshCore cuts channel text at a byte count with no character check, and the hub can detect this case exactly with `Utf8Error::error_len() == None` (GRP1 T-2). (b) The test fails on correct Cyrillic text that fits 21 cells (GRP3 RQ-19). | L10N-2, L10N-8 | GRP1 RQ-2, GRP3 RQ-19 |
| TR-4 | In POC-1b, log the request headers from one iPhone and one Android phone, and measure the finished firmware image with Wi-Fi and the radio. Set a partition table on purpose. | Language choice (L10N-7) waits on what the captive portal browsers send and keep. The flash budget (L10N-12) waits on the finished image. With no flash size given, the espflash default table gives the app 1 MiB, not 4 MB (GRP2 RQ-10). | L10N-7, L10N-12 | Section 5 |
| TR-5 | Add the right-to-left, mixed-direction, combining-script and override lines to RT-6 proof P-1 now. | Cheap, and it gives PD-2 (DEC-4) script evidence for each toolkit. | L10N-9 | GRP2 RQ-12 |
| TR-6 | Before posting (PH-4): decode the form body in the URL Standard order, check the text limit in bytes on the hub, and reject text that is too long with a message that gives the limit in the reader's terms. Remove `:`, `[`, `]` and a short list of look-alikes from typed names. | `maxlength` counts UTF-16 code units, so it cannot hold a byte limit (GRP1 T-4). The form parser today does not decode percent-encoding (topic F-12). | L10N-2, L10N-3, L10N-4 | GRP1 RQ-4, RQ-6 |
| TR-7 | Choose the first languages with the ACS method in L10N-1. Keep English in every build as the fallback. | Fonts, catalog size and content sources all follow from this choice. | L10N-1 | GRP4 RQ-20, RQ-21 |
| TR-8 | When a second UI language is chosen: `.po` files compiled to a plain Rust table, hand-written CLDR plural rules, new `hops`, `ago`, `duration`, `milliamps` and `run_time` functions, no `to_lowercase()` on labels, and a page size test for each shipped language. | About 2 to 4 KB of flash for each language on the public pages, against 32 to 58 KB for ICU4X parts with all-locale data. | L10N-6, L10N-11 | GRP3 RQ-13, RQ-14, RQ-17 |
| TR-9 | When SC-7 is chosen: add language and review fields to the content format, and the review rule for translated safety text. | A translated agency page changed a unit (quart to liter) and kept the number (GRP4 RQ-23). | L10N-10 | GRP4 RQ-22 to RQ-24 |

## 2. Decisions

Each section stands alone. The options are from the group reports unless the text marks them as proposed here.

### L10N-1: Which languages first, and is English always present?

- **Decides:** the languages for UI strings and for survival content in the first build, and whether English is in every build as the fallback.
- **Example:** the owner opens ACS 5-year table C16001 for the hub's county and the tracts in radio range, lists the language groups by "Speak English less than very well", and marks which of them have an FCC alert template and a ready.gov translation.
- **Result:** sets the fonts (L10N-8, L10N-9), the catalog size (L10N-6), and which content sources can be used as published (L10N-10).
- **Cost (measured or calculated):**
  - UI strings: about 2 to 4 KB of flash for each language on the public pages and the OLED (GRP3 RQ-14).
  - OLED font: about 3 KB for a Latin-script ISO 8859 set, 6 to 12 KB for a Unifont subset of an alphabetic script, 19 to 48 KB for a CJK subset (GRP2 RQ-10).
  - Content: 0.84 to 2.65 times the English bytes for each language (GRP4 RQ-22).
  - Translation and review work for each page (L10N-10).
- **Options:**
  - L10N-1-a: English only for now. Do the language-independent work (TR-1 to TR-3, TR-5, TR-6).
  - L10N-1-b: English plus one language, chosen with the ACS method. A hub-wide default can serve it (L10N-7 option L10N-7-e).
  - L10N-1-c: English plus several languages.
  - L10N-1-d: The languages in which an agency already publishes the same pages. ready.gov has 11 versions of "water", "kit" and "plan": `en`, `es`, `fr`, `ar`, `zh-hans`, `ht`, `ja`, `ko`, `ru`, `tl`, `vi` (GRP4 S-2, S-3).
- **Recommendation:** use the ACS 5-year county and tract data as the main input. Use the FCC alert list (topic STD-27) and the availability of agency translations (L10N-1-d) as tie-breakers. Keep English in every build.
- **Reason:** the ACS 5-year estimates cover small areas; 1-year data covers only areas of 65,000 people or more (GRP4 S-22). FEMA uses Census language data at county level for its own assessments (GRP4 S-23). A language with no agency translation costs a full translation and review.
- **Confidence:** medium. Only table C16001 was read (GRP4 S-21). The household tables (C16002, B16002, S1602) are from a search summary only. Federal language access guidance is in flux: the DOJ page says lep.gov is suspended pending review (GRP4 S-25), so this report gives no threshold numbers.
- **Depends on:** SC-3 (sources), SC-5 (review), PD-14 (survival content and localization). Feeds L10N-6, L10N-8, L10N-9, L10N-10, L10N-12.

### L10N-2: The unit of a text cut and of a limit shown to people

- **Decides:** how the hub counts and cuts text: bytes, code points or grapheme clusters (user-perceived characters, topic STD-2). Also what happens to a message that arrives cut inside a character, and to post text that is too long.
- **Example:** a family emoji (U+1F468 U+200D U+1F469 U+200D U+1F467, 18 bytes) falls on the 160-byte limit. A code point cut keeps U+1F468: the reader sees one man in place of a family.
- **Result:** fixes the cut code in the receive cap, the log clip, the path clip and the post form, and the text of the "too long" message.
- **Where the hub cuts today (GRP1 RQ-1):** the receive cap (`crates/hub-logic/src/meshcore.rs:79-83`) rarely fires with stock senders, because stock MeshCore holds `name: text` to 160 bytes (topic S-21 `BaseChatMesh.cpp` L544). The log clip (`crates/hub-logic/src/lib.rs:218-220`) fires on each logged name or text. The post form (not built) will fire on every long post.
- **Evidence, cuts (GRP1 T-1):** in every test cluster, a code point cut keeps the first code point and changes the meaning; a grapheme cut drops the whole cluster.

| Test string | Code point cut keeps | Reader sees |
|---|---|---|
| Family emoji (ZWJ sequence) | U+1F468 | One man |
| Flag, two regional indicators | U+1F1FA | A lone letter symbol |
| Flag, tag sequence (England) | U+1F3F4 | A plain black flag |
| Emoji with skin tone | U+1F44B | Default-color hand |
| Keycap one | U+0031 | The digit "1" |
| Emoji with VS16 | U+2601 | Text-style cloud |
| Devanagari conjunct (ksi) | U+0915 | A different syllable (ka) |
| Arabic letter with two marks | U+0628 | The letter without its marks |
| Latin e with combining acute | U+0065 | "e" in place of "é" |
| Hangul conjoining jamo | U+1112 | A lone jamo |
| Thai consonant with tone mark | U+0E19 | The consonant without its tone |

A single cluster longer than the limit ("a" with 80 combining marks, 161 bytes) gives empty text with a pure grapheme cut, so a grapheme rule needs a code point fallback (GRP1 T-2).

- **Evidence, upstream cut (GRP1 RQ-2, T-2):** MeshCore `sendGroupMessage` cuts `name: text` at 160 bytes with no character check (topic S-21 `BaseChatMesh.cpp` L530-L554). The companion send command passes the app's bytes with no length or UTF-8 check (topic S-21 `examples/companion_radio/MyMesh.cpp` L1167-L1189). With 1, 2 or 3 bytes of a 4-byte emoji kept, the hub shows exactly one U+FFFD at the end, and `error_len()` returns `None`. An invalid byte inside the text returns `Some(1)`, so the two cases can be told apart with no tables. meshcorejs/meshcore.js cuts on grapheme boundaries (GRP1 S-103); meshcore-web counts bytes and disables Send when over (GRP1 S-104); the older meshcore-dev/meshcore.js cuts at a raw byte count (GRP1 S-105, read by subagent). So a broken tail likely comes from an older library, a bot or a script.
- **Evidence, `maxlength` (GRP1 T-4, Chrome 159 only):** `maxlength` counts UTF-16 code units (GRP1 S-112, Infra 4.7). `maxlength=4` kept 2 emoji (8 bytes); `maxlength=5` kept 5 Chinese characters (15 bytes); `maxlength=4` split a family emoji after U+200D; `maxlength=160` kept 80 emoji (320 bytes) or 160 Cyrillic letters (320 bytes). `validity.tooLong` was false in every row. WebKit source does the same and steps back over a surrogate pair (GRP1 S-113, source read, no Safari test).
- **Evidence, form decoding (GRP1 RQ-4, from the URL Standard section 5.1, topic S-16, and the Encoding Standard, GRP1 S-114):** the hub must do these steps in this order.
  1. Split the body on `&`. Skip empty parts.
  2. Split each part at its first `=` into name and value. With no `=`, the value is empty.
  3. Replace each `+` with a space in name and value. This comes before step 4, so that `%2B` stays a plus sign.
  4. Percent-decode as bytes: `%` and two hex digits become one byte; a `%` not followed by two hex digits stays a `%` byte.
  5. UTF-8 decode without BOM: invalid bytes become U+FFFD. One invalid byte becomes 3 bytes, so the text can grow.
  6. Apply the L10N-3 character rules, then count the limit in bytes.

  The simulator reads at most 4,096 bytes of body (`crates/hub-sim/src/main.rs:17`). Fully percent-encoded, a 124-unit text field and a 16-unit name field are about 1.3 KB.
- **Cost (GRP1 T-3, flash delta on the core board):**

| Option | Flash | Covers |
|---|---|---|
| Code point cut (today) | 0 | Valid UTF-8 only |
| Code point cut plus a hand-written back-off over marks, U+200C, U+200D, variation selectors, tag characters and one unpaired regional indicator | Likely under 1 KB (not measured) | Emoji, flags, keycaps, Latin and Arabic marks. Not Devanagari conjuncts or Hangul jamo. |
| `icu_segmenter` 2.4.0, grapheme cut, compiled data | +11,756 bytes | All test rows, Unicode 18 rules |
| `unicode-segmentation` 1.14.0, grapheme cut | +25,440 bytes | Same |

- **Options:**
  - L10N-2-a: bytes for limits, code point cuts (today).
  - L10N-2-b: bytes for limits; no cut on the send path (reject); code point cut plus back-off for the log and display; drop and mark an incomplete UTF-8 tail.
  - L10N-2-c: as L10N-2-b, with `icu_segmenter` for all cuts.
  - For text that is too long on the post form: reject with a message (R-1 in GRP1), cut on a cluster and confirm (R-2), or cut and send (R-3).
- **Recommendation:** L10N-2-b. Show "too long by N bytes", with what fits in plain words (for example about 124 Latin letters, 62 Cyrillic letters or 41 Chinese characters under name limit option N-1). Set `maxlength` to the text byte budget of the chosen name option as a soft ceiling (124 under N-1), and keep the byte check on the hub.
- **Reason:** the MeshCore protocol counts bytes (topic S-21 `BaseChatMesh.h` L8), and every open client read counts bytes (GRP1 RQ-7). If the hub never cuts what it sends, the person sees what goes out. A log line is for the owner, so the back-off rule is enough there.
- **Confidence:** high that a byte check on the hub is needed and for the tail detection. Medium for R-1 over R-2, and for the back-off rule (not measured).
- **Depends on:** L10N-4 (the byte budget), PD-11 (CF-3 follow-ups), PH-4. MC-1: under PATH-B, the stock companion makes the on-air cut, so the hub controls only its own form check (inference from RT-12 PATH-B). Feeds L10N-12 if L10N-2-c is chosen.

### L10N-3: Which characters the hub removes or neutralizes

- **Decides:** the character rules for mesh names, mesh text, typed names on the post form, and log lines.
- **Example:** a node advertises the name `Ann` + U+202E + `olleh`. Today the event row on `/debug` reads "Ann3) hello (daernu 1 ,derots" (GRP2 T-1 case E2).
- **Result:** one function in `hub-logic` used by the receive path, the log and the post form.
- **Evidence:** the page escape changes 5 HTML characters only (`crates/hub-logic/src/pages.rs:129-155`). The log filter uses `char::is_control` (`crates/hub-logic/src/lib.rs:211`), which is true for U+0007, U+001B, U+0085 and false for U+2028, U+2029, U+202E, U+2066, U+200B, U+200D, U+FE0F, U+E0067, U+061C, U+FEFF, U+3164 and U+FFFD (GRP1 T-2). No MeshCore client read filters bidi or zero-width characters; meshcore-decoder strips U+0000 to U+001F and U+007F from advert names (GRP1 S-111, T-5).
- **Base list (GRP1 RQ-3, with the CON-1 change for isolates):**

| Characters | Code points | Text | Names from the mesh | Typed names (post form) | Log |
|---|---|---|---|---|---|
| C0 and C1 controls, DEL | U+0000 to U+0008, U+000B, U+000C, U+000E to U+001F, U+007F to U+009F | U+FFFD | U+FFFD | Reject | U+FFFD |
| Tab, LF, CR | U+0009, U+000A, U+000D | Keep | U+FFFD | Reject | Visible mark |
| Embeddings and overrides | U+202A to U+202E | U+FFFD | U+FFFD | Reject | U+FFFD |
| Isolates | U+2066 to U+2069 | U+FFFD | U+FFFD | Reject | U+FFFD |
| Direction marks | U+200E, U+200F, U+061C | Keep | Keep | Keep; ignore for comparison | Keep |
| Line and paragraph separators | U+2028, U+2029 | Keep or space | U+FFFD | Reject | Replace |
| Zero-width space, word joiner, BOM | U+200B, U+2060, U+FEFF | Keep (Thai, Khmer, Burmese line-break hints) | Keep | Reject | Escape |
| Joiners | U+200C, U+200D | Keep (emoji sequences, Persian and Indic text) | Keep | Keep; ignore for comparison | Keep |
| Variation selectors | U+FE00 to U+FE0F, U+E0100 to U+E01EF, U+180B to U+180D, U+180F | Keep | Keep | Keep; ignore for comparison | Keep |
| Tag characters | U+E0001, U+E0020 to U+E007F | Keep only after U+1F3F4 (flag sequences); else U+FFFD | Same | Reject | Escape |
| Fillers and invisible format characters | U+00AD, U+034F, U+115F, U+1160, U+17B4, U+17B5, U+180E, U+2061 to U+2064, U+206A to U+206F, U+3164, U+FFA0, U+1BCA0 to U+1BCA3, U+1D173 to U+1D17A | Keep | Keep | Reject | Escape |
| Noncharacters | U+FDD0 to U+FDEF, each U+xFFFE and U+xFFFF | U+FFFD | U+FFFD | Reject | U+FFFD |
| Private use | U+E000 to U+F8FF, planes 15 and 16 | Keep | Keep | Keep | Keep |
| Name separators (CF-3) | `:`, `[`, `]` and the look-alikes U+FF1A, U+FE55, U+FE13, U+FF3B, U+FF3D, U+2236, U+A789, U+02F8, U+205A | n/a | n/a | Remove, or reject the name | n/a |

GRP1 gives one column for names. The split into names from the mesh (replace, because the hub cannot reject them) and typed names (reject) is this report's reading of GRP1's rules. Replace, do not delete: Unicode TR36 says deletion "joins characters that would have been separate" (GRP1 S-109 section 3.1.2). TR36 is stabilized, and its notice says newer standards may conflict with it (GRP1 S-109). For a typed name the hub rejects with a message, so the hub never sends a name the person did not type.

- **Cost (GRP1 T-3, flash delta on the core board):**

| Option | Flash | RAM | Gives |
|---|---|---|---|
| Base list as range checks, and the separator list (M-1 in GRP1) | Near 0 (range checks; the default ignorable list is 27 ranges, GRP1 S-110) | 0 | Closes the override and separator forgeries |
| NFC with `icu_normalizer` 2.4.0 | +59,876 bytes | +24 bytes | Stable bytes for names that look equal |
| NFKC with `icu_normalizer` | +83,100 bytes | +24 bytes | Also folds full-width forms; changes what people typed |
| NFC with `unicode-normalization` 0.1.26 | +120,408 bytes | 0 | As NFC above |
| UTS #39 `skeleton` with `unicode-security` 0.1.3 | +216,956 bytes | +15,344 bytes | Look-alike detection against a list of names; the hub has no such list |

- **Options:**
  - L10N-3-a: today: HTML escape on pages, Cc filter in the log.
  - L10N-3-b: the base list above, plus the separator list.
  - L10N-3-c: L10N-3-b plus NFC on typed names.
  - L10N-3-d: L10N-3-b plus UTS #39 checks.
- **Recommendation:** L10N-3-b now, as TR-1. Revisit L10N-3-c only if a later decision makes the hub compare or store names (for example a per-name rate limit under PD-11).
- **Reason:** it closes the reorder attack shown in GRP2 T-1 and the separator forgery (`Robin: Alice:`) in CF-3 for near zero flash. No MeshCore client normalizes names (GRP1 T-5). L10N-3-d does not fit the core board: its 15 KB of static RAM is 21 percent of the 73,744-byte heap (`firmware/src/bin/main.rs:45`).
- **Confidence:** medium for the list. High that U+202A to U+202E and U+2066 to U+2069 must go (two browser engines, GRP2 T-1).
- **Depends on:** L10N-5 needs it first. CF-3 and PD-11 for the typed name rules. MC-3: if the hub gets an identity, its own advert name follows the same rules (inference). Applies under every MC-1 path, because the pages show names from the mesh on every path.

### L10N-4: Byte limits for the hub name and the typed name on a post

- **Decides:** the byte limits for the hub name and the typed name in the CF-3 format `HubName: TypedName: text`, all inside 160 bytes.
- **Example:** hub name `TrailHub` (8 bytes) and typed name `Robin` (5 bytes) leave 143 bytes of text. A Chinese typed name of 5 characters (15 bytes) leaves 133.
- **Result:** fixes the form limits, the "too long" message, and the room for text in each script.
- **Cost (calculated, GRP1 RQ-5 Table B):** text room = 160 - hub name - 2 - typed name - 2.

| ID | Hub name | Typed name | Text bytes | 1-byte (Latin) | 2-byte (Cyrillic, Greek, Hebrew, Arabic) | 3-byte (CJK, Devanagari, Thai) | 4-byte (most emoji) |
|---|---|---|---|---|---|---|---|
| N-1 | 16 | 16 | 124 | 124 | 62 | 41 | 31 |
| N-2 | 16 | 24 | 116 | 116 | 58 | 38 | 29 |
| N-3 | 24 | 24 | 108 | 108 | 54 | 36 | 27 |
| N-4 | The node name, up to 31 bytes (topic S-21 `docs/cli_commands.md` L360) | 16 | 109 at worst | 109 | 54 | 36 | 27 |

A 16-byte typed name holds 16 Latin letters, 8 Cyrillic letters, 5 Chinese characters or 4 emoji. A character with marks or joiners uses more bytes than its row shows.

- **Other limits:** the hub keeps at most 32 bytes of a sender name (`crates/hub-logic/src/meshcore.rs:74`). meshcore-decoder takes a sender only if the first `": "` is within 50 characters (`research/lora-hub/CF-3-post-names.md:39`). An open MeshCore issue reports usable channel text of 121 to 153 bytes (GRP1 S-102, title read, body read by subagent). Meshtastic apps allow 200 bytes (GRP1 S-107, S-108).
- **Options:** N-1, N-2, N-3, N-4 as above.
- **Recommendation:** N-1 or N-2. This is the owner's trade-off between name length and text length.
- **Reason:** both keep 116 bytes or more of text and give a 2-byte script at least 8 characters for a name (N-2: 12 Cyrillic or 8 Chinese characters).
- **Confidence:** medium.
- **Depends on:** CF-3, PD-11 (Q4, a warning against real names). MC-1 and MC-3: under PATH-B or PATH-C the companion puts its node name in front, so the hub name is the node name (N-4); with an identity (MC-3) the node name is also the advert name (inference from RT-12). Feeds L10N-2 (the byte budget).

### L10N-5: Direction and language markup on the pages

- **Decides:** how pages mark direction and language for mesh text, for a translated UI, and for content in another language.
- **Example:** a message `הגשר פתוח שוב!` from a node named `ממסר הגבעה 3`, next to "5 min ago · 3 hops".
- **Result:** the markup for message items, node items, event rows, the `html` element and content blocks.
- **Markup (GRP2 RQ-8):**
  - Message item: `<li class="item msg"><b><bdi>NAME</bdi></b><p dir="auto">TEXT</p><span>5 min ago · 3 hops</span></li>`
  - Node item: `<li class="item"><b><bdi>NAME</bdi></b><span>Repeater · 5 min ago</span></li>`
  - CSS: `.msg p{text-align:start}`. Without it, WebKit leaves a right-to-left message aligned left (GRP2 T-3; likely cause the WebKit default `li { text-align: match-parent }`, GRP2 S-64).
  - `crates/hub-logic/src/style.css:27`: `text-align:start; padding-block:.45rem; padding-inline:0 .5rem` in place of `text-align:left` and the one-sided padding (GRP2 S-50, S-51). It is the only rule with a physical direction (GRP2 RQ-9).
  - For a right-to-left UI language: `lang` and `dir="rtl"` on `html` in `open_page` (`crates/hub-logic/src/pages.rs:235`), and `dir="ltr"` on the "Small screen" `pre` block (`pages.rs:564`), which copies the OLED.
  - A content block in another language carries its own `lang`, and `dir` when it differs: `<section lang="en" dir="ltr">` inside `<html lang="ar" dir="rtl">` (GRP4 RQ-24).
- **Evidence (GRP2 T-1, T-2, T-4; Chrome 159 and Playwright WebKit 26.6 agree):**

| Case | Today (A) | `bdi` + `dir="auto"` (B) | `bdi` + U+2068/U+2069 in event text (C) |
|---|---|---|---|
| Hebrew message that ends with "!" | "!" on the wrong side, aligned left | Correct, aligned right (WebKit after the CSS fix) | Order correct, aligned left |
| "OK, " then Hebrew | Left to right | Left to right: the first strong character is Latin | Same |
| Name with U+202E in an event row | Override runs to the end of the row | Held inside the name | Held |
| Name with U+2069 then U+202E | Leaks | Leaks | Leaks |
| Name with U+202C then U+202E | Leaks | Held | Held |

With `dir="rtl"` on `/debug` (GRP2 T-4), table cells stay aligned left with today's stylesheet and align right with the line 27 fix.

Limits: `bdi` holds an override inside the name, but the name itself still reads reversed ("Annhello"); only L10N-3 removes this. `dir="auto"` uses the first strong character, which the HTML standard calls "very crude" (topic S-12); with no metadata in a mesh message (topic F-11), no better source exists.

- **Cost:** +11 bytes for each node item, +22 bytes for each message item, about 15 bytes for the line 27 fix and 24 bytes for `.msg p`. The 72 `hub-logic` tests pass with variant B. The item budget needs a new check (CON-2).
- **Options:**
  - L10N-5-a: no markup (today).
  - L10N-5-b: variant B, the two CSS fixes, and names in event rows as a separate field wrapped in `bdi` on the page.
  - L10N-5-c: variant C: `bdi` on names, and U+2068/U+2069 around names inside the event text.
- **Recommendation:** L10N-5-b, after or with L10N-3. Change line 27 now; it is correct in both directions. Add `dir` on `html` only with a translated UI (L10N-7): in GRP2 T-4, English sentences under `dir="rtl"` got their period on the left.
- **Reason:** the two engines agree on every ordering result. A separate name field keeps markup out of log text and avoids a clash with the log escape rule (CON-4). W3C prefers markup to control characters where markup is available (topic STD-10).
- **Confidence:** high for ordering and leaks. Medium for alignment in iOS Safari (not tested, HW-4).
- **Depends on:** L10N-3 (first), L10N-7 (`lang` and `dir` on `html`), L10N-10 (content blocks), the item budget (CON-2).

### L10N-6: The string catalog for `hub-logic`

- **Decides:** how UI strings are stored and translated in `hub-logic`, which is `no_std` with `alloc` and shared by the simulator and the firmware.
- **Example:** "3 hops" in a language with 3 plural forms needs three catalog entries and a rule that picks one.
- **Result:** the catalog format, the plural code, and the scope of what gets translated.
- **Evidence, `no_std` builds (GRP3 T-1, both hub targets):**

| Crate | Result |
|---|---|
| `icu_plurals`, `icu_decimal`, `icu_datetime` 2.4.0; `icu_locale_core` 2.4.0 (feature `alloc`); `mf2-runtime` 3.0.0; `unicode-width` 0.2.3 | Pass |
| `fluent-bundle` 0.16.0, `fluent-syntax` 0.12.0, `fluent-langneg` 0.14.2 | Fail; no feature removes `std`. Issue 395 "`no_std` support" is open with 0 comments (GRP3 G-3). |
| `rust-i18n` 4.2.4, `gettext` 0.4.0, `tr` 0.1.11, `formatjs_icu_messageformat` 0.3.4, `accept-language` 3.1.0 | Fail (`std` in the crate or a dependency) |

- **Evidence, strings today (GRP3 T-3):** public pages (landing, messages, info frame, status, nav, node types, time and count words): 44 literals, 1,146 bytes of visible text. OLED: 6 literals, 39 bytes. Teaching and simulator text (debug page, board page, glossary): 81 literals, 4,185 bytes. Event log lines: 23 literals, 1,335 bytes.
- **Cost (GRP3 T-2, section sum delta on the core board):**

| Option | Flash |
|---|---|
| Plain table, 50 public and OLED messages, English only | +1,428 bytes (table overhead) |
| Same, English + 4 languages (pseudo-text in 4 scripts) | +10,260 bytes over English only |
| Plain table, all 154 messages, English + 4 | +53,428 bytes over English only |
| Hand-written CLDR plural rules for 5 languages (integers) | +604 bytes |
| `icu_plurals`, locale fixed at build time | +32,284 bytes |
| `icu_plurals`, locale at run time | +47,976 bytes |
| `icu_plurals` + `icu_decimal`, locale at run time | +57,804 bytes |
| `mf2-runtime`, one plural message | +40,860 bytes (catalog for that message: 183 bytes) |

ICU4X compiled data holds every CLDR locale, so the cost is the same for 1 and 5 languages. Trimmed data was not measured (OG-4).

- **Evidence, page size (GRP3 T-4, host test):** real frame bytes (`open_page` + `close_page`) against `FRAME_BYTES` = 2,048 (`crates/hub-logic/src/pages.rs:122`):

| Config | Frame bytes | Largest page with an empty store |
|---|---|---|
| Firmware, teaching off | 427 | 900 (`/info`) |
| Firmware, teaching on | 453 | 3,705 (`/debug`) |
| Simulator, hotspot down (banner shown) | 809 | 4,056 (`/debug`) |

  The translatable part of the frame is about 270 bytes. At 3 times the bytes (a 3-byte script) the frame is about 1,350 bytes, inside 2,048. The status summary uses about 200 of its 1,024 bytes. The English debug page is about 3.2 KB without its frame, so a 2-byte translation (about 1.8 times the bytes) would exceed `DEBUG_FIXED_BYTES` = 4 KB (`pages.rs:514`): keep `/debug` in English, or make the budget depend on the language. For the item budget, see CON-2.

- **Options:**
  - L10N-6-a: plain Rust table with a `Msg` enum key, numbered holes, hand-written plural rules.
  - L10N-6-b: gettext `.po` files as the translator's format, compiled on the host into the L10N-6-a table.
  - L10N-6-c: Fluent. Fails `no_std`.
  - L10N-6-d: MessageFormat 2 through `mf2-runtime`. Builds, but the crate has 1 contributor and 0 stars, created 2026-09-27, last push 2026-10-08 (GRP3 G-2).
  - L10N-6-e: L10N-6-a or -b for strings, with `icu_plurals` and `icu_decimal`.
- **Recommendation:** L10N-6-b. Translate the public pages and the OLED first. Keep the teaching pages, the board page and the log lines in English. Move to L10N-6-e if the language count passes about 5, after trimmed ICU4X data is measured.
- **Reason:** it builds for `no_std`, costs about 0.6 KB of code plus string bytes, and gives translators a standard format. The public scope keeps the catalog near 1.2 KB of English and 2 to 4 KB for each other language.
- **Confidence:** medium.
- **Depends on:** PD-2 (DEC-4): GRP3 counts the match with Slint's `.po` format (topic STD-18) as a reason; that reason holds only if RT-6 picks Slint. LVGL has its own translation modules (topic STD-17). PD-17: if `/debug` stays on for every phone, decide whether it stays English. L10N-1, L10N-11, L10N-12.

### L10N-7: How the hub picks the language for a request, and where a person changes it

- **Decides:** the input for the language of each page and the switch a person uses.
- **Example:** a phone set to Spanish joins the hotspot. The captive portal opens `/`. The hub sends Spanish if it can, and every page shows a short list of languages to switch.
- **Result:** changes to `Request` and `Response` (topic F-21), the router, and every link builder.
- **Evidence, code (GRP3 RQ-15):** `Request` has method, path and body only (`crates/hub-logic/src/pages.rs:33-39`). `Response.location` is `Option<&'static str>` (`pages.rs:55`), so a redirect that keeps a language prefix needs an owned string. Nav and in-page links are absolute paths. The 5-second reload has no URL (`pages.rs:240`), so a language in the path or the query survives it.
- **Evidence, captive portal browsers (GRP3 RQ-16):**

| Question | iOS captive sheet | Android `CaptivePortalLogin` |
|---|---|---|
| Browser | A separate sheet; Apple documents little (GRP3 G-8) | A WebView in the app, because Custom Tabs need the Captive Portal API and "a valid HTTPS certificate" (GRP3 G-4, G-5) |
| Accept-Language sent | Unknown | Likely, from the system locale list (GRP3 G-9, search summary only) |
| Cookies kept | Possibly not after the sheet closes: one developer report, no reply from Apple (GRP3 G-6) | Within a session yes; the app calls `clearCache(true)` at start (GRP3 G-5) |
| Link opens the full browser | No documented way (GRP3 G-8) | No for `http:` and `https:` (GRP3 G-5) |

- **Options (GRP3 RQ-15):**
  - L10N-7-a: Accept-Language with RFC 4647 lookup only. No override; W3C advises against it alone (topic STD-14).
  - L10N-7-b: language in the path (`/es/info/water`).
  - L10N-7-c: query (`?lang=es`); the simulator must stop dropping the query.
  - L10N-7-d: cookie. Unreliable in the iOS sheet.
  - L10N-7-e: one hub-wide default set by the owner.
  - L10N-7-f: a mix: the path prefix is the choice, Accept-Language is the first guess on the unprefixed landing page, the hub default is next, and English is last.
- **Recommendation:** L10N-7-f. Start with L10N-7-e alone if L10N-1 adds only one language. Write the RFC 4647 lookup by hand (a few lines); no Accept-Language parser checked builds for `no_std`.
- **Reason:** the path is the only choice that the evidence says survives in both sheets. Each part fails safe: a missing header gives the default, and a chosen prefix wins over the header. This follows the W3C pattern: guess, then let the person change it (topic STD-14).
- **Cost:** a `languages` field on `Request`, `content_language` on `Response` plus `Vary: Accept-Language` on the landing redirect (topic STD-13), an owned `location`, a prefix in every link, and a language list in the nav. Not measured.
- **Fallback order:** the path language; each Accept-Language range in weight order, shortened from the end (`zh-Hant-TW`, `zh-Hant`, `zh`); the hub default; English. Tags are BCP 47, lowercase in paths and file names (`/zh-hans/`), canonical case in `lang` (`zh-Hans`), matched without regard to case (topic STD-12).
- **Confidence:** medium. The captive sheet rows are mostly unknown until HW-1.
- **Depends on:** PD-5: a hub default setting needs storage that survives a restart, and no settings store exists. L10N-10 (content addresses share the prefix). HW-1.

### L10N-8: What the OLED shows

- **Decides:** the OLED text in other languages, the font, and whether mesh text appears on the OLED.
- **Example:** a Russian message arrives. Stock MeshCore shows a row of blocks (topic F-37). The hub can show nothing, a fallback glyph, or a "text on phone" marker.
- **Result:** the OLED font, the status line design, the menu labels (RT-10), and the width test.
- **Evidence, fonts (GRP2 RQ-10, measured flash on the core board):**

| Font | Cell | Covers | Flash | Lines x cells on 128 x 64 |
|---|---|---|---|---|
| e-g `ascii::FONT_6X10` | 6 x 10 | ASCII | 2,188 bytes (code and font) | 6 x 21 |
| e-g `iso_8859_1`, `_5`, `_7` `FONT_6X10` (each) | 6 x 10 | Western Latin, Cyrillic, Greek | 2,904 to 2,968 bytes | 6 x 21 |
| e-g ISO 8859-1, -2, -5, -7 together | 6 x 10 | Latin, Cyrillic, Greek | 8,072 bytes | 6 x 21 |
| u8g2 `6x13_t_hebrew` | 6 x 13 | Hebrew | 5,684 bytes | 4 x 21 |
| u8g2 `unifont_t_latin` | 8 x 16 | U+0020 to U+00FF | 7,092 bytes (about 3,300 is the renderer) | 4 x 16 |
| u8g2 `unifont_t_cyrillic` | 8 x 16 | Latin-1 and Cyrillic | 9,988 bytes | 4 x 16 |
| u8g2 `unifont_t_arabic` | 8 x 16 | Arabic with presentation forms | 12,228 bytes | 4 x 16 |
| u8g2 `unifont_t_korean1` | 16 x 16 | Hangul subset | 19,228 bytes | 4 x 8 |
| u8g2 `unifont_t_chinese3` | 16 x 16 | Common Chinese subset | 39,928 bytes | 4 x 8 |
| u8g2 `unifont_t_japanese1` | 16 x 16 | Kana and a kanji subset | 48,136 bytes | 4 x 8 |
| u8g2 `unifont_t_gb2312` | 16 x 16 | GB 2312 | 308,320 bytes | 4 x 8 |
| Full GNU Unifont 18.0.02, plane 0 | 8 or 16 x 16 | Every printable BMP code point | 1,938,388 bytes (data only) | 4 x 16 Latin |

The e-g fonts are public domain (xorg misc-misc). The Unifont fonts are OFL-1.1 and GPL-2.0+ with the font embedding exception (topic S-32). `u8g2-fonts` stores code points in 16 bits, so it can never draw a character above U+FFFF (most emoji, flags).

- **Evidence, renderers (GRP2 T-5):** neither renderer runs the bidi algorithm or shaping. `embedded-graphics` draws `?` for a missing glyph. `u8g2-fonts` `render` stops at the first missing glyph and returns `GlyphNotFound`; with unknown characters ignored, it skips them with no mark. Hebrew draws backward until reordered with `unicode-bidi`; Arabic draws correctly after `ar-reshaper` and `unicode-bidi` with `unifont_t_arabic`; Devanagari is not readable (marks in empty cells, no conjuncts), and no crate for Indic shaping on a bitmap font was found. The flash cost of `unicode-bidi` and `ar-reshaper` was not measured.
- **Evidence, lengths (GRP3 RQ-19, unreviewed drafts):** the 4 status lines and 4 assumed menu labels fit 21 cells in Spanish, Russian and Chinese drafts. Spanish comes within 1 to 2 cells. Several Russian lines exceed 21 bytes, so the test at `crates/hub-logic/src/lib.rs:273` fails on correct text. The Spanish draft "Punto de acceso: sí" is 19 cells: it does not fit a 16-cell Unifont line (CON-5).
- **Options:**
  - Mesh text: L10N-8-a none on the OLED (today); L10N-8-b fallback glyph; L10N-8-c bidi reorder and Arabic reshaping for the scripts the font holds; L10N-8-d a "text on phone" marker when a character is not in the font or needs shaping.
  - UI text: L10N-8-e English only; L10N-8-f translated text in 21 cells; L10N-8-g icons with digits; L10N-8-h icons and digits for the 4 status lines, short translated labels for the 4 menu items, English where the font lacks a glyph.
- **Cost:** L10N-8-a and L10N-8-e: no font beyond ASCII (2,188 bytes). L10N-8-h: an icon set (not measured) plus about 3 KB for each Latin, Cyrillic or Greek ISO 8859 font, or a glyph subset for another script. L10N-8-c: fonts plus `unicode-bidi` and `ar-reshaper` (not measured). L10N-8-d: a lookup of each character in the font.
- **Recommendation:** L10N-8-a and L10N-8-h. Use the e-g 6x10 ISO 8859 fonts for Latin, Cyrillic and Greek labels (about 3 KB each), and add a glyph subset for another script only for the characters in its menu labels. If mesh text must reach the OLED later, combine L10N-8-c with L10N-8-d. Fix the width test now (TR-3).
- **Reason:** the OLED is the restore path for the hotspot (RT-10), so the menu must be readable in the shipped languages. Icons need no font per script. L10N-8-d never shows wrong text.
- **Width test fix (GRP3 RQ-19):** count cells, 1 for a half-width glyph and 2 for a full-width one, with `unicode-width` 0.2.3 (passes `no_std`) or the chosen font's own widths. Run it over every shipped catalog with the longest numbers.
- **Digits:** CLDR gives Latin digits for base `ar` and Arabic-Indic digits for `ar-EG` and `ar-SA` (GRP3 G-10). The OLED digits must follow the locale, or the hub uses Latin digits on purpose.
- **Confidence:** high for the measured font sizes and renderer behavior. Medium for the design.
- **Depends on:** PD-7 (menu scope in POC-1b), RT-10, L10N-1, L10N-12. MC-1: under PATH-B or PATH-C with C-1, the stock companion owns the OLED and shows non-ASCII as blocks (topic F-37), so this decision reopens (inference from RT-12).

### L10N-9: Which scripts the display board must draw

- **Decides:** the scripts the display board must draw correctly. This is an input to PD-2 (DEC-4) and to RT-6 proof P-1.
- **Example:** a Hindi survival page on the 7-inch screen. LVGL 9.6 has "limited support" for Devanagari (topic STD-16), so the conjuncts may not form.
- **Result:** narrows the toolkit choice and sets which fonts go on the SD card.
- **Evidence (GRP2 RQ-12; code read at LVGL `v9.6.0`, Slint `v1.19.1`, parley `v0.12.0`; most of it read by a subagent, 4 claims checked again at the source):**

| Script group | LVGL 9.6 | Slint `no_std` | Slint `std` | embedded-graphics + `u8g2-fonts` |
|---|---|---|---|---|
| Latin, Cyrillic, Greek | Yes | Only characters in `.slint` string literals | Yes | Yes (bitmap) |
| Hebrew | Yes, `LV_USE_BIDI` (off by default) | No (bidi TODO in the code) | Yes | Letters only, no bidi |
| Arabic, Persian | Yes, bidi plus `LV_USE_ARABIC_PERSIAN_CHARS`; the font must hold U+FE70 to U+FEFF | No | Yes (harfrust shaping) | Own code (L10N-8) |
| Devanagari, Thai | No for Devanagari; Thai not verified. A HarfBuzz PR was closed without merge (GRP2 S-57). | No | Yes, plus dictionary line breaks that a Slint comment says "cost several MB" | No |
| CJK | Yes, TTF or OTF on the SD card | No | Yes | 16 px subsets |
| Color emoji | Not verified | No | Yes (COLR v0, CBDT, sbix) | No |
| Stack | C library under ESP-IDF | `no_std` | `std` only; fontique has no `espidf` font backend; no report found of this path on ESP-IDF | `no_std` |
| Fonts from | Memory or a file on the SD card (tiny_ttf, FreeType, binfont) | Flash, built in | Memory, or a file read whole into RAM | Flash only |
| RAM for glyph caches | tiny_ttf: 128 glyph and 256 kerning entries for each font; FreeType: 256 glyph entries; bytes for each entry not found | None (glyphs in flash) | Glyph cache up to 1 MiB, plus a cache of shaped paragraphs | None |

Rust access to LVGL: `lv_binding_rust` pins LVGL 8.3.7, and its LVGL 9 work is a draft PR (GRP2 S-61, read by helper agent). `lv_bevy_ecs` and `oxivgl` use LVGL 9.5 (`research/RT-6-gui-toolkit.md:64-65`); script support in 9.5 was not compared with 9.6.

- **Font file sizes (GRP2 S-62):** NotoSans (Latin, Greek, Cyrillic) 431,364 bytes; NotoSansArabic 142,140; NotoSansHebrew 16,836; NotoSansDevanagari 184,228; NotoSansThai 20,960; NotoSansSC region subset 8,331,336; full NotoSansCJKsc 16,437,364; NotoColorEmoji (CBDT) 10,673,480; NotoEmoji (one color) 1,982,596.
- **Options:**
  - L10N-9-a: Latin, Cyrillic and Greek only.
  - L10N-9-b: L10N-9-a plus right-to-left scripts (Hebrew, Arabic) and CJK.
  - L10N-9-c: L10N-9-b plus shaped scripts (Devanagari, Thai and others).
- **Cost:** font files on the SD card or in the 16 MB flash (sizes above). Slint `std` adds line-break dictionaries that a Slint comment says "cost several MB", and up to 1 MiB of glyph cache. LVGL needs `LV_USE_BIDI` and `LV_USE_ARABIC_PERSIAN_CHARS` on (both off by default in `lv_conf_template.h`).
- **Recommendation:** pick from L10N-1. If L10N-9-c is needed, only Slint with `std` draws those scripts, and that path is not shown on ESP-IDF. Otherwise LVGL with bidi and Arabic forms on covers the most scripts of the other candidates, with CJK and emoji fonts on the SD card. Add these lines to proof P-1 whichever toolkit goes first (TR-5): `הגשר פתוח שוב!` and `مرحبا بكم 3` (right to left), `Robin: שלום 3 hops` (mixed), `नमस्ते` or `สวัสดี` (combining script), and a name with U+202E.
- **Reason:** LVGL 9.6 has bidi, Arabic joining, font fallback and fonts from files in one C library (GRP2 S-56). Slint `no_std` draws only the characters that appear in its source strings, so it cannot draw mesh text in other scripts (GRP2 S-59).
- **Confidence:** medium. The code was read at tags; nothing ran on the board.
- **Depends on:** PD-1 (keep or exchange the display board), PD-2 (DEC-4), L10N-1, SC-1 (fonts on the SD card), PD-10 (RT-7 app model).

### L10N-10: Translated survival pages

- **Decides:** how translated pages fit the storage (SC-1) and format (SC-7) that the owner picks in RT-5, who reviews a translation (extends SC-5), and what shows when a translation is missing.
- **Example:** a reader picks Arabic and opens "Water". The hub has a reviewed Arabic copy, an unreviewed one, or none.
- **Result:** front matter fields, file layout, the review rule, and the missing-translation display.
- **Evidence, sources (GRP4 RQ-21):**

| Source | Same text in several languages | New translation allowed |
|---|---|---|
| ready.gov (SC-3a) | 11 versions each of "water", "kit", "plan" (GRP4 S-2, S-3) | Not addressed. Who translated (agency or contractor) not verified. |
| CDC (SC-3a) | Some pages in 2, 3 or 9 languages (GRP4 S-6, S-7) | CDC forbids changes to "substantive content" (GRP4 S-5); whether a new translation is one is not verified. Ask CDC. |
| Wikipedia (SC-3b) | Many editions; parallel text not verified | Yes: CC BY-SA 4.0 counts a translation as Adapted Material (GRP4 S-15) |
| xiaovault (SC-3c) | English only (GRP4 S-17) | Not stated |
| Sibling project esp32-cyd-survival-wiki (RT-5 S-10) | English and Thai, all 118 guides (GRP4 S-16) | Not verified |
| WHO | Not verified for one title | Yes, non-commercial only, with a fixed disclaimer and the same or similar license (GRP4 S-10) |
| Hesperian | Over 70 or over 90 languages (two search summaries disagree, GRP4 S-12) | Print, non-profit: yes. Digital: written permission (GRP4 S-11) |
| IFRC, American Red Cross | Not verified (search summary only, GRP4 S-13, S-14) | Not verified |

- **Evidence, layout precedents (GRP4 RQ-22):** ready.gov uses a language prefix (`/es/agua`, `/ar/water`), `hreflang` links, and `<html lang="ar" dir="rtl">` on the Arabic page (GRP4 S-2). The sibling project uses a parallel folder `l10n/th/sdcard/` and one build for each language (GRP4 S-16). MediaWiki shows the source language when a translation is missing and marks out-of-date translations (GRP4 S-35).
- **Evidence, sizes (GRP4 RQ-22, measured):** ready.gov "water" body, 4,880 English bytes; translated bytes over English: `zh-hans` 0.84, `ht` 0.93, `es` 1.14, `ko` 1.17, `ja` 1.20, `fr` 1.26, `tl` 1.26, `vi` 1.36, `ar` 1.60, `ru` 1.98 (one page). Sibling project, 118 guides, 200,106 English bytes: Thai 2.65.

| Flash set | 1 language | 3 languages (low / mid / high ratio) | 5 languages (low / mid / high) |
|---|---|---|---|
| Today's placeholders | 581 B | 1.6 / 2.9 / 3.7 KB | 2.5 / 5.2 / 6.7 KB |
| 5 guides of average size | 8.5 KB | 22.7 / 42.1 / 53.4 KB | 37.0 / 75.6 / 98.4 KB |
| 5 guides of the largest size | 14.7 KB | 39.3 / 72.8 / 92.5 KB | 64.0 / 130.9 / 170.3 KB |
| Full 118 guides | 200 KB | 536 / 993 / 1,261 KB | 872 / 1,785 / 2,321 KB |

KB is 1,000 bytes. The largest guide in Thai with its English text below it is about 10.7 KB, under the 24 KB page limit.

- **Evidence, translation risk (GRP4 RQ-23):** Google Translate of 647 discharge-instruction sentences: 92 percent of Spanish and 81 percent of Chinese sentences accurate; potential for significant harm in 2 percent (Spanish) and 8 percent (Chinese) (GRP4 S-31). Twenty instructions in 7 languages: 55 to 94 percent accurate (GRP4 S-32). FEMA housing inspectors may not use automated translation except in exigent circumstances, and then with human review (GRP4 S-24). On ready.gov, the English page says one teaspoon of bleach "to a quart"; the Vietnamese, Russian and Tagalog pages say one teaspoon to one liter (GRP4 S-2): a published translation changed a unit and kept the number. ready.gov and CDC also give different bleach amounts for the same task (GRP4 S-2, S-6).
- **Options:**
  - Where the language goes: L10N-10-a a front matter field (with SC-7b); L10N-10-b a file suffix (`water.es.md`); L10N-10-c a language folder (`es/water.md`); or a field plus a suffix or folder.
  - Review: L10N-10-d agency translations as published only; L10N-10-e agency translations, plus human translations checked by a second fluent reader (and a subject expert for medical steps); L10N-10-f machine drafts allowed with English beside them.
  - Missing or unreviewed translation (GRP4 RQ-24): O1 English with a note in the reader's language; O2 both languages, translation first; O3 hide the page; O4 an index marker ("Water (English)"); O5 an out-of-date marker from `source_date`.
- **Recommendation:**
  - With SC-7b, front matter fields `lang`, `dir` (optional), `translation_of`, `source_date`, `translator`, `review` (`agency`, `reviewed`, `unreviewed`, `machine`), `reviewer`, `review_date`, plus a language folder or suffix so a person can see the language. One page name in all languages (`water`, not `agua`).
  - Review: L10N-10-e, with GRP4's process: plain English source; one named source for each page (do not mix numbers from two agencies); agency translation first; a human translator otherwise; a second reader compares every number, unit, dose and time with the English. The build refuses a medical page with `review: machine`, or shows it only with the English text.
  - Display: O2 for an unreviewed safety page, O1 when no translation exists, O4 and O5 on all pages, never O3 for safety pages.
  - Under SC-1c, choose the languages of the flash set apart from those of the SD pack.
- **Cost:** flash or SD bytes as in the size table; eight front matter fields; one note string and one marker label for each UI language; and translator and reviewer time for each page and each update. O2 makes a page 1.8 to 3.7 times the English bytes (GRP4 RQ-24), still under 24 KB.
- **Reason:** three precedents use the same layout rules. Two studies read at the source (GRP4 S-31, S-32), FEMA (GRP4 S-24) and the FCC (topic STD-27) measured errors in machine-translated instructions (the studies) or do not rely on machine translation without human review (FEMA, the FCC). One search summary reports that newer tools matched professional translation for Spanish and Portuguese, and did worse for Haitian Creole (GRP4 S-33, search summary only).
- **Confidence:** high for the layout and for the need for human review. Medium for the review process (proposed by GRP4, not from one source) and for the sizes (ratios from one page and one corpus).
- **Depends on:** SC-1, SC-3, SC-4 (attribution text in each language; WHO needs its disclaimer), SC-5 (extend SC-5b: the authority must also be the source of the translation, or a person reviews it), SC-7, SC-8 (`source_date`), PD-10, PD-14, L10N-7 (address prefix and fallback order).

### L10N-11: Time, numbers and units

- **Decides:** how the hub writes durations, counts, numbers, units, and (later) times of day, and how content shows quantities.
- **Example:** "2 h 5 min ago" is English word order. CLDR gives "hace {0} min" in Spanish and "{0}分钟前" in Chinese, and 6 plural forms in Arabic (GRP3 G-10).
- **Result:** new formatting functions and catalog entries, and a content rule for units.
- **Evidence (GRP3 RQ-17, CLDR 49 JSON, GRP3 G-10):** `hops` treats 0 as "heard directly", an exact-value case, not the CLDR `zero` category (`crates/hub-logic/src/pages.rs:190`). Decimal separator "," for es, de, ru; group separator "." for es and de and U+00A0 for ru. "4.5 days" needs the visible-fraction operands: English `one` is `i = 1 and v = 0`. Percent spacing differs ("100 %" in es, de, ru).
- **Replacement design (GRP3 RQ-17):** `hops`: 0 is a fixed message, else a plural category. `ago`: "just now" under 60 s, else one unit with a pattern for each plural category. `duration`: one message for each unit pair with holes in the translator's order. `milliamps` and `run_time`: a `format_decimal` with the language's separators. Keep SI symbols (mA, mAh, %, MHz, kHz, V, µA); translate time units, counted nouns and "ago". Remove `to_lowercase()` on labels (topic F-17).
- **Cost (GRP3 T-2):** hand-written plural rules for 5 languages +604 bytes; a separator table about 10 bytes for each language; `icu_plurals` + `icu_decimal` with all-locale data +57,804 bytes (section sum) or +43,440 bytes (image). `icu_datetime` builds for `no_std`; its cost was not measured.
- **Clock options (GRP3 RQ-18):** durations only (today); the phone's clock (needs JavaScript, which `pages.rs:2` rules out); the phone sets the hub clock (needs a trust rule); time from the mesh, for example the median `sent_unix` of several nodes (forgeable); an owner time zone setting with a clock; UTC. If the hub shows `sent_unix`, label it as the sender's clock and never sort or expire by it.
- **Content units (GRP4 RQ-25):** ready.gov uses US units only, and all 10 translations keep gallons (GRP4 S-2). CDC gives both systems for bleach (GRP4 S-6). Values that need two systems: volume, temperature, distance and height, small sizes. Local facts (meeting points, phone numbers, altitude rules, local hazards, bleach strength on sale) are fields that the owner fills in once and translators do not touch (the FCC pattern, topic STD-27).
- **Options:**
  - Formats: L10N-11-a hand-written CLDR rules and separators for each language; L10N-11-b `icu_plurals` and `icu_decimal`.
  - Time: L10N-11-c durations only; L10N-11-d a clock from several mesh nodes and an owner time zone, shown as "about" with hour and minute.
  - Content units: L10N-11-e both systems always ("1 gallon (about 4 liters)"); L10N-11-f the system that the language or a hub setting picks.
- **Recommendation:** L10N-11-a with a table test from the CLDR sample numbers for every category; L10N-11-b if the count passes about 5 languages. L10N-11-c until a feature needs a time of day. For content units the group gave no single recommendation; L10N-11-e avoids a wrong guess about the reader. The content author, not the translator, writes and checks each converted value, from a cited reference (none was read, OG-9).
- **Reason:** hand-written rules cost about 1 percent of the ICU4X flash for the same few languages, and CLDR sample numbers give a test for each rule. A clock from the mesh can be forged, and no feature in the repo needs a time of day yet.
- **Confidence:** medium.
- **Depends on:** PD-9 (clock source), MC-4 (a room server needs a correct clock), SC-6 (local facts), SC-7 (quantity fields), L10N-6.

### L10N-12: How much core board flash fonts and translations may use

- **Decides:** a flash budget on the core board for fonts, strings, text libraries and translated content.
- **Example:** the owner wants Chinese on the OLED. The `unifont_t_chinese3` subset costs 39,928 bytes; full GB 2312 costs 308,320 bytes; full plane-0 Unifont costs 1.9 MB.
- **Result:** a limit that rules options in or out in L10N-3, L10N-6, L10N-8, L10N-10 and L10N-11.
- **Cost catalog (measured unless marked):**

| Item | Flash | Source |
|---|---|---|
| UI strings, public pages and OLED, each extra language | About 2 to 4 KB; budget about 5 KB | GRP3 RQ-14 |
| Hand-written plural rules, 5 languages | +604 B | GRP3 T-2 |
| `icu_plurals` + `icu_decimal`, all locales | +57.8 KB | GRP3 T-2 |
| `mf2-runtime` | +40.9 KB | GRP3 T-2 |
| `icu_segmenter` grapheme cut | +11.8 KB | GRP1 T-3 |
| `icu_normalizer` NFC | +59.9 KB | GRP1 T-3 |
| `unicode-security` skeleton | +217 KB flash, +15.3 KB RAM | GRP1 T-3 |
| OLED fonts | 2.2 KB (ASCII) to 48 KB (Japanese subset); 308 KB GB 2312; 1.9 MB full plane 0 | GRP2 RQ-10 |
| `unicode-bidi`, `ar-reshaper` | Not measured | GRP2 GAP-2 |
| Survival content | 0.6 KB to 2.3 MB (table in L10N-10) | GRP4 RQ-22 |

- **Room:** today's stub builds are about 100 to 127 KB with no Wi-Fi and no radio (baselines above). The finished image is not measured (RT-5 GAP-4). With no flash size given, the espflash default table gives the app 1 MiB (0x100000); with the size given, the app gets the flash size minus 64 KB (GRP2 S-55, espflash main at `ae4a595`; installed 4.7.0). The repo sets no partition table (topic F-30).
- **Options (proposed here, as tiers by what each buys; the sizes are rough sums of deltas from different groups, see CON-6):**
  - L10N-12-a: strings and plural rules for a few languages, Latin-script ISO 8859 fonts, and the L10N-3-b filter. Under about 30 KB by the figures above.
  - L10N-12-b: L10N-12-a plus one or two Unifont subsets and `icu_segmenter`. Under about 100 KB.
  - L10N-12-c: L10N-12-b plus ICU4X parts and a CJK subset. About 150 to 200 KB.
  - L10N-12-d: a full-coverage font (1.9 MB). Needs a 4 MB partition table and a finished image under about 2 MB.
- **Recommendation:** set the number after POC-1b measures the finished image and a partition table is chosen (TR-4, HW-2). Until then, plan within L10N-12-b, and rule out L10N-12-d and UTS #39.
- **Reason:** strings are not the limit; fonts, ICU code and translated content are (GRP3 RQ-14). Content and fonts compete for the same flash (CON-3).
- **Confidence:** high for the measured items. Low for the room left.
- **Depends on:** SC-1 (a flash content set shares the space), RT-5 GAP-4, MC-1 (PATH-C replaces the firmware, so every figure changes), L10N-1.

## 3. Conflicts between the group reports

| ID | Conflict | Resolution |
|---|---|---|
| CON-1 | Isolates U+2066 to U+2069. GRP1 CH-4 keeps them in text when each item sits in `bdi`. GRP2 T-1 case E3 shows that a stray U+2069 ends `bdi` isolation in both engines, and recommends removal. GRP1 says replace with U+FFFD, not delete (TR36). | Resolved here for GRP2's evidence, with GRP1's method: replace U+2066 to U+2069 with U+FFFD in names, text and log. GRP2 tested with no filter in place, and "reject" applies only to typed names, not to names that arrive from the mesh. Inference from GRP2 cases M5 and N2 (an override, not an isolate, in a name on its own line): a stray isolate in a block `p` likely cannot leak past the block, so the owner can keep isolates in message text if a later test shows a need. |
| CON-2 | Item budget. `ITEM_MARKUP_BYTES` is 128 (`crates/hub-logic/src/pages.rs:126`). GRP2 counts the longest message item at about 87 bytes today and 109 with `bdi`. GRP3 counts about 54 bytes of markup plus up to 27 bytes of time and hop text, and a Russian draft of that text at about 51 bytes. Each group checked its own change alone. | Left open, with a calculation. Both changes together give about 127 bytes (GRP3's count) to 133 bytes (GRP2's count) against 128. Recompute the budget from the longest translated "ago" and "hops" forms with the new markup, in a test that runs each page in each shipped language with the hostile store (`pages.rs:762-779`, `:787-791`). |
| CON-3 | Flash room. GRP3 and GRP4 reason against 4 MB. GRP2 found that the espflash default gives the app 1 MiB when no flash size is given, and the repo sets no partition table. GRP4's full guide set in 3 to 5 languages is 536 to 2,321 KB. | Left for the owner under L10N-12 and SC-1. The partition table is a POC-1b task (HW-2). |
| CON-4 | Event log. GRP1 escapes all non-printing characters in the log. GRP2 L10N-5 variant C puts U+2068 and U+2069 around names inside log text, which that escape would remove. | Resolved here: use GRP2's other option, a separate name field on each event, wrapped in `bdi` on the page. Log text stays plain and escaped. |
| CON-5 | OLED. GRP2 recommends 6x10 fonts and no mesh text. GRP3 recommends icons plus translated menu labels, and checked its drafts at 21 cells. A Unifont line holds 16 cells. | Compatible: the two cover mesh text and UI text. Combined in L10N-8. A label in a script that needs a Unifont subset must fit 16 cells; the 19-cell Spanish draft would not. Spanish can use the 6x10 ISO 8859-1 font. |
| CON-6 | Baselines. Four different stub figures (table in "Firmware size baselines"). | Not a conflict in the data: different profiles and probes. Compare deltas within one group only. |
| CON-7 | Name limit arithmetic. GRP1's summary row says 16 + 16 bytes of names leave 132 bytes of text; its own Table B gives 124. The 132 figure is for the 8-byte example hub name. | Resolved here: use Table B. The `maxlength` advice is the text budget of the chosen option (124 under N-1). |
| CON-8 | Catalog reason. GRP3 counts the match with Slint `.po` files as a reason for L10N-6-b. GRP2 and PD-2 rank LVGL first, which has its own translation modules. | Left for the owner. L10N-6-b stands on its other reasons (`no_std`, flash, a standard translator format). |
| CON-9 | Translation size units. GRP3 uses the W3C expansion table in characters (1.3 to 3 times). GRP4 measured byte ratios on real pages (0.84 to 2.65). | Not a conflict: UI estimates use characters, content estimates use bytes. Measure real catalog bytes when L10N-1 picks languages. |
| CON-10 | Joiners and variation selectors in typed names. GRP1 CH-8 and CH-9 keep them everywhere (they are needed in emoji and in Persian and Indic names). GRP1's hand-off table rejects a typed name with any default ignorable character, which includes them. | Resolved here for CH-8 and CH-9: keep U+200C, U+200D and variation selectors in typed names, and ignore them for comparison (UAX #31, GRP1 S-116). Reject the other default ignorable characters. The owner can choose the stricter rule. |

## 4. Corrections found in the topic file and other repo files

COR-1 to COR-8 applied 2026-12-13 as notes in the cited files (COR-8 checked at the source first). COR-9 is a code change, left open. Each line was checked with `grep` or `sed` against the working copy on 2026-12-13.

| ID | File:line | What it says | Correction | From |
|---|---|---|---|---|
| COR-1 | `research/lora-hub/two-board-hub/RT-11-localization.md:58` (F-7) | "(The callers were not read.)" | Read now: the companion send command passes app bytes to `sendGroupMessage` with no length or UTF-8 check (topic S-21 `examples/companion_radio/MyMesh.cpp` L1167-L1189). | GRP1 |
| COR-2 | `research/lora-hub/two-board-hub/RT-11-localization.md:102` (F-30) | 221,717 bytes of code, with no profile named | RT-5 measured the dev profile (`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md:44`). A release build with fat LTO is about 127 KB as an image (GRP3 T-2). | GRP3 |
| COR-3 | `research/lora-hub/two-board-hub/RT-11-localization.md:155` (STD-15) and `:335` (S-16) | URL parser section not read; "likely counts code units" | Parser section 5.1 read; decode steps in GRP1 RQ-4. `maxlength` counts code units (Infra 4.7, GRP1 S-112; Chrome test GRP1 T-4). | GRP1 |
| COR-4 | `research/lora-hub/two-board-hub/RT-11-localization.md:175` (STD-25) | "The pages read name no Rust implementation" | `mf2-runtime` 3.0.0 exists and builds for both `no_std` targets (GRP3 T-1, T-5). | GRP3 |
| COR-5 | `research/lora-hub/two-board-hub/RT-11-localization.md:190`, `:192`, `:194` (section 3.5) | `unicode-segmentation`, `unicode-normalization`, `unicode-security` "Not listed" as no-std | Each builds for `xtensa-esp32s3-none-elf` with `default-features = false` (GRP1 T-3). The label is still accurate as a crates.io label. | GRP1 |
| COR-6 | `research/lora-hub/two-board-hub/RT-11-localization.md:195` to `:198` (section 3.5) | `fluent-bundle`, `fluent-syntax`, `fluent-langneg`, `rust-i18n`, `gettext` "Not listed" | Each fails a `no_std` build, and no feature removes `std` (GRP3 T-1). | GRP3 |
| COR-7 | `research/lora-hub/two-board-hub/RT-11-localization.md:216` | CSS logical properties not checked | Read (GRP2 S-50, S-51). Captive portal RFCs 8908 and 8910 are still not read (OG-5). | GRP2 |
| COR-8 | `research/RT-6-gui-toolkit.md:63` | `lv_binding_rust`: LVGL version "Not stated" | Pins LVGL 8.3.7; LVGL 9 work is draft PR 206 (GRP2 S-61, read by helper agent; check before you edit). | GRP2 |
| COR-9 | `crates/hub-logic/src/lib.rs:84` | Comment: "21 characters at most" | The test at `:273` counts bytes; the screen needs display cells (topic F-28, GRP3 RQ-19). A code change, not a doc fix. | GRP3 |

Checked and rejected:

| Claim | Check |
|---|---|
| GRP1: the simulator body limit is at `crates/hub-sim/src/main.rs:16`, not `:17` (topic F-12) | `MAX_BODY` is at `:17`. The topic is correct. |
| GRP2: `ITEM_MARKUP_BYTES` at `crates/hub-logic/src/pages.rs:125` | It is at `:126` (GRP3 has it right). |

## 5. What to measure on real hardware in POC-1b

In PH-1 (POC-1b on the core board) the CF-3 page is read-only. The post form checks wait for PH-4 (posting from phones).

Needs the core board:

| ID | Measurement | Feeds |
|---|---|---|
| HW-1 | Log the raw request headers from the captive portal on one iPhone and one Android phone: the Accept-Language value, and the User-Agent of the sheet. Set a cookie with an expiry, close and reopen the sheet, and check it. Follow one link from the sheet. Record whether the phone shows the portal at all when the hub has no internet. | L10N-7 |
| HW-2 | Choose a partition table, and measure the finished image with Wi-Fi and the radio. Record the free app space. | L10N-12, SC-1, RT-5 GAP-4 |
| HW-3 | The heap left after Wi-Fi, for `MAX_PAGE_BYTES` (roadmap PH-1) and for the RAM cost of any text library. Flash the GRP3 `p_mf2` and `p_icu_*` probe builds and log heap use if L10N-6-d or L10N-6-e stays open. | L10N-6, L10N-12 |
| HW-4 | Open the messages and status pages with the L10N-5-b markup in Safari on iOS and Chrome on Android over the hotspot: a right-to-left name, a right-to-left message, a mixed message. | L10N-5 |
| HW-5 | Draw the 6x10 ISO 8859 font and one Unifont subset on the SH1106. Check that the text is readable at arm's length, and that 21 cells fit. | L10N-8 |
| HW-6 | If MC-5 runs a stock MeshCore build: send a Cyrillic, an emoji and a right-to-left message, and record what the stock OLED and the hub show. | L10N-8, RT-12 MC-5 |

Needs only a phone, a computer or a build:

| ID | Measurement | Feeds |
|---|---|---|
| HW-7 | Build `unicode-bidi` and `ar-reshaper` for `xtensa-esp32s3-none-elf` and measure their flash. | L10N-8 |
| HW-8 | ICU4X trimmed data for 1 and 5 locales (finish GRP3 T-6). | L10N-6, L10N-11 |
| HW-9 | MF2 catalog bytes for the 50 public messages in 1 and 5 languages. | L10N-6 |
| HW-10 | At PH-4: the post form with `maxlength` in iOS Safari and Android Chrome, with a 4-byte emoji and a 3-byte character. | L10N-2 |

## 6. Open gaps

| ID | Gap | From |
|---|---|---|
| OG-1 | The test copies, probe builds, screenshots and logs of all four groups are in a session scratch folder, not in the repo. A reboot or cleanup can delete them. Copy out the GRP2 screenshots (T-1, T-2, T-4, T-5) and the GRP3 probe builds (for HW-3) if they must stay; otherwise run the tests again. | All |
| OG-2 | iOS Safari and Android Chrome not tested for markup; WebKit was the Playwright build 26.6. The WebKit cause of the alignment problem was read from WebKit main, not from the build that ran. | GRP2 GAP-1, GAP-7 |
| OG-3 | Flash cost of `unicode-bidi` and `ar-reshaper`, and of the hand-written cut back-off rule. | GRP2 GAP-2; GRP1 RQ-1 |
| OG-4 | ICU4X trimmed data not measured: the build failed because the generated macros name the `icu_locale` crate. | GRP3 GAP-1 |
| OG-5 | Captive portal RFCs 8908, 8910 and 8952 not read. Captive sheet headers, cookies and links unknown (HW-1). | GRP3 GAP-3, GAP-4 |
| OG-6 | The official MeshCore phone app: no source code and no public tracker; its cut, count and right-to-left behavior unknown. Right-to-left in the native Meshtastic apps not checked. No right-to-left issue found in any tracker searched (read by subagent); zero results do not show that no one has the problem. | GRP1 RQ-7 |
| OG-7 | LVGL: bytes for each glyph cache entry; Thai mark placement with no shaping engine; whether FreeType scales color emoji bitmaps; whether NotoSansArabic holds the presentation forms. Slint `std`: font fallback with no system font backend. | GRP2 GAP-5, GAP-6, GAP-8 to GAP-10 |
| OG-8 | Licenses of the X11 misc-fixed 6x13 (u8g2 copy) and WenQuanYi fonts not read. | GRP2 GAP-4 |
| OG-9 | No cited reference for unit conversion (for example NIST). | GRP4 section 8 |
| OG-10 | Who translated the ready.gov and CDC pages, and whether contractor terms apply. CDC's position on a new translation. Red Cross, IFRC and Hesperian terms (search summaries only). | GRP4 section 8 |
| OG-11 | ACS table IDs other than C16001, and the 2024 FEMA language access plan (HTTP 404). | GRP4 RQ-20 |
| OG-12 | All sample translations in GRP3 RQ-14 and RQ-19 are unreviewed drafts; byte counts for real translations are estimates. | GRP3 GAP-5 |
| OG-13 | RT-10 gives no menu label text, so the menu lengths in L10N-8 use assumed labels. | GRP3 RQ-19 |

## 7. Sources

All read on 2026-12-13 unless the note says otherwise. "Search summary only" means the page was not opened. "Read by subagent" or "read by the helper agent" means a delegated reader read it and the group did not check it again. RT-5 sources (RT-5 S-5 to S-10) are in section 6 of `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md`. Sources cited here through a topic STD-n row (for example STD-13, STD-16, STD-17, STD-27) are in section 6 of the topic file.

| Group | ID | Source | URL | Note |
|---|---|---|---|---|
| Topic | S-2 | Unicode Standard Annex #9, Unicode Bidirectional Algorithm, revision 52 | https://www.unicode.org/reports/tr9/ | First 100,000 characters read |
| Topic | S-3 | RFC 3629, UTF-8 | https://www.rfc-editor.org/rfc/rfc3629.html | |
| Topic | S-4 | Unicode Standard Annex #15, Normalization Forms, revision 58 | https://www.unicode.org/reports/tr15/ | Read again by GRP1 |
| Topic | S-5 | Unicode Technical Standard #39, Security Mechanisms, revision 34 | https://www.unicode.org/reports/tr39/ | Read again by GRP1 |
| Topic | S-6 | Unicode Technical Standard #51, Emoji | https://www.unicode.org/reports/tr51/ | First 100,000 characters read |
| Topic | S-10 | RFC 4647, Matching of Language Tags | https://www.rfc-editor.org/rfc/rfc4647.html | |
| Topic | S-11 | RFC 9110, HTTP Semantics | https://www.rfc-editor.org/rfc/rfc9110.txt | |
| Topic | S-12 | HTML Standard: `lang`, `dir`, `maxlength` | https://html.spec.whatwg.org/multipage/dom.html and https://html.spec.whatwg.org/multipage/form-control-infrastructure.html | |
| Topic | S-15 | W3C, Strings on the Web (draft, 2026-07-16) | https://www.w3.org/TR/string-meta/ | First 100,000 characters read |
| Topic | S-16 | URL Standard, `application/x-www-form-urlencoded` | https://url.spec.whatwg.org/ | Parser section 5.1 read by GRP1 |
| Topic | S-17 | Rust `char` and `Utf8Error` documentation | https://doc.rust-lang.org/std/primitive.char.html | |
| Topic | S-18 | W3C, Accept-Language used for locale setting | https://www.w3.org/International/questions/qa-accept-lang-locales | |
| Topic | S-20 | crates.io API records | https://crates.io/api/v1/crates/icu_plurals | GRP2 also read `ar-reshaper`, `unicode-bidi` |
| Topic | S-21 | MeshCore at `0ec9083` | https://github.com/meshcore-dev/MeshCore/tree/0ec908371c9e3e6c9244edff323990cfcf794a88 | GRP1 also read `examples/companion_radio/MyMesh.cpp`, `src/MeshCore.h`, `src/helpers/AdvertDataHelpers.cpp`, `src/helpers/BaseSerialInterface.h` |
| Topic | S-32 | U8g2 wiki, Unifont font group | https://github.com/olikraus/u8g2/wiki/fntgrpunifont | License lines read by GRP2 |
| Topic | S-42 | Federal Register, 2025-12-10, 90 FR 57288 (multilingual WEA) | https://www.govinfo.gov/content/pkg/FR-2025-12-10/html/2025-22434.htm | First 100,000 characters read |
| GRP1 | S-101 | MeshCore PR #3553, companion UTF-8 cut fix | https://github.com/meshcore-dev/MeshCore/pull/3553 | Read with `gh api` |
| GRP1 | S-102 | MeshCore issue #2583, lengths of GRP_TXT messages | https://github.com/meshcore-dev/MeshCore/issues/2583 | Title read; body read by subagent |
| GRP1 | S-103 | meshcorejs/meshcore.js at `35646c1`, `text.ts` | https://github.com/meshcorejs/meshcore.js/blob/35646c13bfdb11c734afd71afc0734c2aace7416/packages/client/src/messages/text.ts | Read |
| GRP1 | S-104 | RByers/meshcore-web at `e9b3268` | https://github.com/RByers/meshcore-web/tree/e9b3268783072b89e52a6dbb7f9c61d9ad0c33ed | Read (clone) |
| GRP1 | S-105 | meshcore-dev/meshcore.js at `af77cb0` | https://github.com/meshcore-dev/meshcore.js/tree/af77cb02e7e089ec0ac9258a069a8fa2457b2255 | Read by subagent |
| GRP1 | S-106 | Meshtastic protobufs at `c850826`, `mesh.proto` L2143 | https://github.com/meshtastic/protobufs/blob/c8508268472f083a155b939e6babc9f7c49f8306/meshtastic/mesh.proto | Read |
| GRP1 | S-107 | Meshtastic-Android at `fa27286`, messaging components; issue #4491 | https://github.com/meshtastic/Meshtastic-Android/tree/fa27286084305e660f3e3fe0917ead66b1eadc35 | Read by subagent; file path checked |
| GRP1 | S-108 | Meshtastic-Apple at `29c0d59`, `TextMessageField.swift` | https://github.com/meshtastic/Meshtastic-Apple/blob/29c0d59cc7faf2e9f91ce864e6debd59e40d35a6/Meshtastic/Views/Messages/TextMessageField/TextMessageField.swift | Read |
| GRP1 | S-109 | Unicode TR36, Security Considerations, revision 15 (stabilized), and its stabilization notice | https://www.unicode.org/reports/tr36/tr36-15.html and https://www.unicode.org/reports/tr36/ | Sections 3.1.2 and 3.5 read |
| GRP1 | S-110 | Unicode `DerivedCoreProperties-18.0.0.txt` | https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt | Read (download) |
| GRP1 | S-111 | meshcore-decoder at `819242d`, `advert.ts` L268 | https://github.com/michaelhart/meshcore-decoder/tree/819242d | Read (clone) |
| GRP1 | S-112 | Infra Standard, sections 4.6 and 4.7 | https://infra.spec.whatwg.org/ | Read through a page reader |
| GRP1 | S-113 | WebKit at `dd7a9ea`, `TextFieldInputType.cpp` | https://github.com/WebKit/WebKit/blob/dd7a9ead4080ace80af12e293b87616b6b3eae36/Source/WebCore/html/TextFieldInputType.cpp | Read |
| GRP1 | S-114 | Encoding Standard, UTF-8 decode without BOM | https://encoding.spec.whatwg.org/ | Read through a page reader |
| GRP1 | S-115 | Unicode `confusables.txt` 18.0.0 | https://www.unicode.org/Public/security/latest/confusables.txt | Read (download) |
| GRP1 | S-116 | UAX #31, Identifiers and Syntax, revision 45, section 2.3 | https://www.unicode.org/reports/tr31/ | First 100,000 characters read |
| GRP1 | S-117 | Meshtastic-Android issue #1429 | https://github.com/meshtastic/Meshtastic-Android/issues/1429 | Read by subagent |
| GRP1 | S-118 | Meshtastic-Apple PR #3069 and PR #1687 | https://github.com/meshtastic/Meshtastic-Apple/pull/3069 and https://github.com/meshtastic/Meshtastic-Apple/pull/1687 | Read by subagent (#1687 title only) |
| GRP1 | S-119 | Meshtastic firmware issue #8806 | https://github.com/meshtastic/firmware/issues/8806 | Read by subagent |
| GRP1 | S-120 | MeshCore issues #2422, #2481, #2551 | https://github.com/meshcore-dev/MeshCore/issues/2422 | Read by subagent |
| GRP1 | S-121 | MeshCore phone app 1.31.0 release page on APKMirror | https://www.apkmirror.com/ | Read by subagent; exact URL not recorded |
| GRP2 | S-50 | CSS Logical Properties and Values Level 1, WD 2025-12-04 | https://www.w3.org/TR/css-logical-1/ | First 100,000 characters read |
| GRP2 | S-51 | CSS Text Module Level 3, CRD 2026-08-14, `text-align` | https://www.w3.org/TR/css-text-3/ | First 100,000 characters read |
| GRP2 | S-52 | `embedded-graphics` 0.8.2 source, `mono_font/mapping.rs` | https://crates.io/crates/embedded-graphics/0.8.2 | Registry copy read |
| GRP2 | S-53 | `u8g2-fonts` 0.9.1 source | https://github.com/Finomnis/u8g2-fonts/tree/0.9.1 | Registry copy read |
| GRP2 | S-54 | GNU Unifont 18.0.02 hex files | https://unifoundry.com/pub/unifont/unifont-18.0.02/font-builds/ | Downloaded and counted |
| GRP2 | S-55 | espflash `src/image_format/idf.rs`, main at `ae4a595` | https://github.com/esp-rs/espflash/blob/main/espflash/src/image_format/idf.rs | Read through `gh api` |
| GRP2 | S-56 | LVGL v9.6.0 config template, font headers, Arabic and font modules | https://github.com/lvgl/lvgl/tree/v9.6.0 | Template lines checked by GRP2; the rest read by the helper agent |
| GRP2 | S-57 | LVGL PR 9756 (HarfBuzz), issues 10960 and 10370 | https://github.com/lvgl/lvgl/pull/9756 | PR state checked by GRP2; issues read by the helper agent |
| GRP2 | S-58 | Slint v1.19.1, ESP-IDF CMake, software renderer, text layout | https://github.com/slint-ui/slint/tree/v1.19.1 | CMake and Cargo lines checked by GRP2; the rest read by the helper agent |
| GRP2 | S-59 | Slint issues 2294, 4956, 9307, 15113; PRs 14567, 14595 | https://github.com/slint-ui/slint/issues/9307 | Read by the helper agent |
| GRP2 | S-60 | parley v0.12.0 | https://github.com/linebender/parley/tree/v0.12.0 | Read by the helper agent |
| GRP2 | S-61 | `lvgl/lv_binding_rust` and draft PR 206 | https://github.com/lvgl/lv_binding_rust/pull/206 | Read by the helper agent |
| GRP2 | S-62 | Noto font files (notofonts, noto-cjk, noto-emoji v2.051, google/fonts) | https://github.com/notofonts/notofonts.github.io | Sizes from the GitHub contents API, read by the helper agent |
| GRP2 | S-63 | `embedded-text` and `embedded-ttf` READMEs | https://github.com/embedded-graphics/embedded-text | Read by the helper agent |
| GRP2 | S-64 | WebKit `Source/WebCore/css/html.css`, main at `dd7a9ead` | https://github.com/WebKit/WebKit/blob/main/Source/WebCore/css/html.css | Read through `gh api` |
| GRP3 | G-1 | crates.io API records for the catalog and ICU crates | https://crates.io/api/v1/crates/mf2-runtime | |
| GRP3 | G-2 | GitHub API, `EvanCarroll/rust-mf2` | https://github.com/EvanCarroll/rust-mf2 | `gh api` |
| GRP3 | G-3 | GitHub API, `projectfluent/fluent-rs` issue 395 | https://github.com/projectfluent/fluent-rs/issues/395 | Body read |
| GRP3 | G-4 | AOSP, Android Custom Tabs for Captive Portal Login | https://source.android.com/docs/core/connect/android-custom-tabs-captive-portal | Page reader (extracts) |
| GRP3 | G-5 | AOSP `CaptivePortalLoginActivity.java`, `main` | https://android.googlesource.com/platform/packages/modules/CaptivePortalLogin/+/refs/heads/main/src/com/android/captiveportallogin/CaptivePortalLoginActivity.java | Raw source, lines 565-575, 640-700, 1285-1320 |
| GRP3 | G-6 | Apple Developer Forums, "Cookies with captive portal (CNA)" | https://developer.apple.com/forums/thread/698264 | One developer report, no replies |
| GRP3 | G-7 | Apple, "How to modernize your captive network" | https://developer.apple.com/news/?id=q78sq5rv | Search summary only |
| GRP3 | G-8 | Apple Developer Forums, open Safari from the captive sheet, June 2026 | https://developer.apple.com/forums/thread/834869 | Page reader (extracts) |
| GRP3 | G-9 | Chromium code review 2496183002, WebView accept-language | https://codereview.chromium.org/2496183002/ | Search summary only |
| GRP3 | G-10 | Unicode CLDR JSON, CLDR 49 | https://github.com/unicode-org/cldr-json | Raw files read with a script |
| GRP3 | G-11 | W3C, Text size in translation | https://www.w3.org/International/articles/article-text-size | Page reader |
| GRP3 | G-12 | `mf2-runtime` 3.0.0 crate source | https://crates.io/api/v1/crates/mf2-runtime/3.0.0/download | Downloaded and read |
| GRP3 | G-13 | `icu4x-datagen` 2.4.0 help; `icu_plurals_data` 2.4.0 | https://docs.rs/icu_provider_export/2.4.0 | Local copies read |
| GRP3 | G-14 | `fluent-bundle` 0.16.0 manifest and source | https://crates.io/crates/fluent-bundle/0.16.0 | Read |
| GRP4 | S-1 | ready.gov, Ready in your language | https://www.ready.gov/ready-your-language | Read |
| GRP4 | S-2 | ready.gov, Water, in 11 languages | https://www.ready.gov/water | Downloaded with `curl`; measured |
| GRP4 | S-3 | ready.gov, Kit and Plan | https://www.ready.gov/kit and https://www.ready.gov/plan | `hreflang` links only |
| GRP4 | S-4 | FEMA, Website information | https://www.fema.gov/about/website-information | Read |
| GRP4 | S-5 | CDC, Using CDC materials | https://www.cdc.gov/other/agencymaterials.html | Page reader only |
| GRP4 | S-6 | CDC, How to make water safe in an emergency | https://www.cdc.gov/water-emergency/about/index.html | Read |
| GRP4 | S-7 | CDC, Communication resources for safe water use | https://www.cdc.gov/water-emergency/communication-resources/index.html | Read |
| GRP4 | S-8 | CDC, Preventing hypothermia | https://www.cdc.gov/winter-weather/prevention/index.html | Read |
| GRP4 | S-9 | ready.gov, Tsunamis | https://www.ready.gov/tsunamis | Read |
| GRP4 | S-10 | WHO, Copyright | https://www.who.int/about/policies/publishing/copyright | Read; raw text confirmed |
| GRP4 | S-11 | Hesperian, Open copyright policy | https://hesperian.org/?p=37720 | Read; raw text confirmed |
| GRP4 | S-12 | Hesperian, "Where There Is No Doctor" front matter and language counts | https://hesperian.org/wp-content/uploads/pdf/en_wtnd_2020/en_wtnd_2020_fm.pdf and https://en.wikipedia.org/wiki/Where_There_Is_No_Doctor | Search summary only |
| GRP4 | S-13 | American Red Cross, Terms of use | https://guidelines.redcross.org/terms-of-use and https://www.redcross.org/terms-of-use.html | Search summary only (fetch failed) |
| GRP4 | S-14 | IFRC first aid guidelines | https://www.ifrc.org/document/international-first-aid-resuscitation-and-education-guidelines | Search summary only |
| GRP4 | S-15 | CC BY-SA 4.0 legal code | https://creativecommons.org/licenses/by-sa/4.0/legalcode.en | Raw text confirmed |
| GRP4 | S-16 | everyday3d/esp32-cyd-survival-wiki, tree and `l10n/th/README.md` | https://github.com/everyday3d/esp32-cyd-survival-wiki | GitHub API |
| GRP4 | S-17 | everyday3d/xiaovault-survival-wiki, tree | https://github.com/everyday3d/xiaovault-survival-wiki | GitHub API |
| GRP4 | S-18 | WikiProject Medicine Translation Task Force; Wiki Project Med | https://en.wikipedia.org/wiki/Wikipedia:WikiProject_Medicine/Translation_task_force and https://meta.wikimedia.org/wiki/Wiki_Project_Med | Search summary only |
| GRP4 | S-19 | US Census Bureau, About language use | https://www.census.gov/topics/population/language-use/about.html | Read |
| GRP4 | S-20 | US Census Bureau, Language use FAQs | https://www.census.gov/topics/population/language-use/about/faqs.html | Read |
| GRP4 | S-21 | Census Reporter, Table C16001 | https://censusreporter.org/tables/C16001/ | Read |
| GRP4 | S-22 | US Census Bureau, 1-year or 5-year estimates | https://www.census.gov/programs-surveys/acs/guidance/estimates.html | Read |
| GRP4 | S-23 | FEMA Language Access Plan, Update 2020 | https://fema.gov/sites/default/files/documents/fema_language-access-plan_12-2020.pdf | Read with `pdftotext` |
| GRP4 | S-24 | FEMA OCR, Language Access: Guidance for Housing Inspectors (2024) | https://fema.gov/sites/default/files/documents/fema_ocr-language-access-housing-inspection.pdf | Read with `pdftotext` |
| GRP4 | S-25 | US DOJ, Limited English Proficiency page | https://www.justice.gov/crt/limited-english-proficiency | Read |
| GRP4 | S-26 | 2024 FEMA Language Access Plan | https://dhs.gov/sites/default/files/2025-01/25_0114_fema-language-access-plan.pdf | HTTP 404; search summary only |
| GRP4 | S-27 | CDC CERC, Messages and Audiences (2018) | https://www.cdc.gov/cerc/media/pdfs/CERC_Messages_and_Audiences.pdf | Read with `pdftotext` |
| GRP4 | S-28 | CDC CERC, Psychology of a Crisis (2019) | https://www.cdc.gov/cerc/media/pdfs/CERC_Psychology_of_a_Crisis.pdf | Read with `pdftotext` |
| GRP4 | S-29 | Digital.gov, Writing for understanding | https://digital.gov/guides/plain-language/writing | Read |
| GRP4 | S-30 | CLEAR Global, Language and communication services | https://clearglobal.org/language-and-communication-services/ | Read |
| GRP4 | S-31 | Khoong et al., Google Translate for ED discharge instructions, JAMA Intern Med 2019 | https://pmc.ncbi.nlm.nih.gov/articles/PMC6450297/ | Read |
| GRP4 | S-32 | Taira et al., Google Translate for ED instructions, J Gen Intern Med 2021 | https://pmc.ncbi.nlm.nih.gov/articles/PMC8606479/ | Read |
| GRP4 | S-33 | AAP news release on machine translation of pediatric instructions (2024) | https://www.aap.org/en/news-room/news-releases/pediatrics2/2024/research-evaluates-use-of-machine-language-translation-platforms-for-pediatric-discharge-instructions | Search summary only |
| GRP4 | S-34 | howto.gov, Automated translation (archived 2012) | https://webarchive.library.unt.edu/web/20121006184744/http://www.howto.gov/web-content/multilingual/automated-translation | Search summary only |
| GRP4 | S-35 | MediaWiki, Translate extension, page translation administration | https://www.mediawiki.org/wiki/Help:Extension:Translate/Page_translation_administration | Read |
| GRP4 | S-36 | W3C, Why use the language attribute? | https://www.w3.org/International/questions/qa-lang-why | Read |
