# RT-11: Internationalization and localization
Status: topic defined 2026-12-13, research open.

The research report goes in `research/lora-hub/two-board-hub/RT-11-localization-recommendations.md`.

Two terms:

| Term | Meaning in this file |
|---|---|
| Internationalization (i18n) | Work in the code so that the hub can handle any language: text storage, text limits, fonts, direction, formats. |
| Localization (l10n) | Work for one language: translated strings, translated survival pages, local formats. |

ID prefixes: F-n findings, STD-n standards, RQ-n research questions, GRP-n question groups, L10N-n decisions, S-n sources.

Code line numbers are from commit `a39c1d8`. Lines in `docs/lora-hub/two-board-hub/two-board-hub-architecture.md` and `research/` files are from the working copy on 2026-12-13. Example names (`TrailHub`, `Robin`) are invented. Dates are Pacific.

## 1. Question and scope

How does the hub show and accept text in more than one language, on three screens, inside its byte and memory limits?

The three screens are different problems:

| Screen | Who draws the text | Limit that matters |
|---|---|---|
| Phone browser (pages over the hotspot) | The phone. It has the fonts, the shaping and the direction logic. | The page must send correct markup and the correct bytes. Page size limit 24 KB (`crates/hub-logic/src/pages.rs:118`). |
| OLED on the core board (128 x 64, one color) | The firmware. It needs a bitmap font for each character it shows. | 4 MB flash on the core board (`research/lora-hub/POC-1b-m2-pins-and-radio-preset.md:167`). No font is chosen yet. |
| Display board (7 inch, 1024 x 600) | The GUI toolkit (RT-6, not chosen). | Font and shaping support of the toolkit. 16 MB flash, 32 MB PSRAM, SD card (`research/RT-6-gui-toolkit.md:18-19`). |

In scope:

| Area | Content |
|---|---|
| UI strings | Fixed text on the pages, on the OLED status screen and button menu (RT-10), and on the display board. |
| Message text from the mesh | Any script, emoji, right-to-left text, invalid bytes. Text limits in bytes. Names on posts from phones (CF-3). |
| Survival content | The same pages in several languages (CF-4, RT-5, RT-7). |
| Language choice | The browser's Accept-Language header, a setting on the hub, a choice per page, or a mix. |
| Formats | Dates, times, durations, numbers, units, plurals. |

Out of scope: speech, sign language video, machine translation on the device, and translation of the project documents.

## 2. Initial findings from the code and docs

### 2.1 What works today

| ID | Finding | Where |
|---|---|---|
| F-1 | Pages declare UTF-8 in the HTTP header and in the page head. | `crates/hub-logic/src/pages.rs:14`, `:235` |
| F-2 | Bytes from the radio that are not valid UTF-8 become U+FFFD. The hub does not drop the message. | `crates/hub-logic/src/meshcore.rs:85-89` |
| F-3 | The hub cuts a name at 32 bytes and a message at 160 bytes, on a code point boundary. The stored text is always valid UTF-8. A test covers a 2-byte character. | `crates/hub-logic/src/meshcore.rs:74`, `:77`, `:79-83`, `:257-259`, `:492-495` |
| F-4 | The HTML escape function passes every non-ASCII character through unchanged, so a phone receives the original characters. | `crates/hub-logic/src/pages.rs:129-155` |
| F-5 | The stylesheet uses the phone's system font (`system-ui`). The phone supplies glyphs, shaping and emoji for the pages. | `crates/hub-logic/src/style.css:4` |

### 2.2 Mesh text: bytes, cuts and direction

| ID | Finding | Where |
|---|---|---|
| F-6 | A cut on a code point boundary can still split one visible character. An emoji with a joiner, a flag (two code points), or a letter with a combining mark can lose its tail. STD-2 calls the visible unit a grapheme cluster. | `crates/hub-logic/src/meshcore.rs:81-83`; also `crates/hub-logic/src/lib.rs:218-220` and `crates/hub-logic/src/pages.rs:94`, which count code points |
| F-7 | Upstream MeshCore cuts a channel message at a byte count when name plus text is too long. The send function has no check for a character boundary. (Read later, COR-1 in `RT-11-localization-recommendations.md`: the companion send command passes app bytes to `sendGroupMessage` with no length or UTF-8 check.) A message cut inside a character likely arrives at the hub with U+FFFD at its end. | `research/lora-hub/CF-3-post-names.md:29`; upstream `src/helpers/BaseChatMesh.cpp` L530-L546 at `0ec9083` (S-21) |
| F-8 | The 160-byte limit holds fewer characters in other scripts. By calculation, with the decided post format `TrailHub: Robin: text` (17 bytes of prefix, 143 bytes left): 143 ASCII characters, 71 characters at 2 bytes each (for example Cyrillic, Greek, Hebrew, Arabic), 47 at 3 bytes (for example Chinese, Japanese, Korean, Devanagari, Thai), or 35 code points at 4 bytes (most emoji). A longer hub name or typed name in a 2-byte or 3-byte script reduces the room more. | `research/topics.md:36`, `research/lora-hub/CF-3-post-names.md:95`; UTF-8 byte lengths from S-3 |
| F-9 | Pages always say `lang="en"` and set no direction. A right-to-left name or message sits beside left-to-right text such as "· 3 hops" with no isolation. The browser can then reorder the punctuation and the numbers around it (STD-9 shows this problem with user names). | `crates/hub-logic/src/pages.rs:235`, `:347-356`, `:466-473` |
| F-10 | Direction control characters pass through to pages and to the event log. The escape function changes 5 HTML characters only. The log filter replaces control characters with `char::is_control`, which is true for category Cc only (S-17). U+202E (right-to-left override) and the other characters in STD-4 are not in Cc. A name can thus use them to change how a line reads. This adds to the impersonation risk in CF-3. | `crates/hub-logic/src/pages.rs:129-138`, `crates/hub-logic/src/lib.rs:209-212` |
| F-11 | A mesh message carries no language tag and no direction. The plaintext is a timestamp, a flags byte and the text. Any direction or language for a message must come from the text itself. | `crates/hub-logic/src/meshcore.rs:251-258` |
| F-12 | The form parser does not decode percent-encoding or `+`. Browsers send non-ASCII form text as percent-encoded UTF-8 (S-16). The planned post form (CF-3) needs a decoder, and its limits must count bytes after decoding. | `crates/hub-logic/src/pages.rs:710-715`; simulator body limit `crates/hub-sim/src/main.rs:17` |

### 2.3 UI strings and formats

| ID | Finding | Where |
|---|---|---|
| F-13 | All UI text is English string literals inside the page code: navigation labels, headings, the landing page, notes, the glossary, node type labels and parser error text. There is no string table. | `crates/hub-logic/src/pages.rs:243-250`, `:294-300`, `:315-317`, `:377-378`, `:480-509`; `crates/hub-logic/src/meshcore.rs:125-133`, `:161-170` |
| F-14 | The plural rule is English: 0, 1 and "n hops". STD-7 and STD-23 show languages with one form and with up to six forms. | `crates/hub-logic/src/pages.rs:188-194` |
| F-15 | Durations and "ago" text fix English unit words and word order ("5 min ago", "2 h 5 min", "just now"). | `crates/hub-logic/src/pages.rs:170-186` |
| F-16 | Numbers fix the English decimal point ("4.6 mA") and group separator ("10,000 mAh"). | `crates/hub-logic/src/pages.rs:197-199`, `:202-212`, `:636` |
| F-17 | Some sentences are built from parts, and some labels are changed with `to_lowercase()`. Rust documents that this conversion is "independent of context and language" (S-17). Sentences built from parts do not survive translation, because word order and word forms change. | `crates/hub-logic/src/pages.rs:558`, `:641-648`, `:664`, `:673` |
| F-18 | The page size budgets assume English: 2,048 bytes for the frame, 128 bytes of markup for each item, 1 KB for the status summary, 4 KB for the fixed part of the debug page. Translated UI text in a 2-byte or 3-byte script, or in a language with longer words, changes these numbers. A test and the fuzz target hold every mesh-text page to 24 KB. | `crates/hub-logic/src/pages.rs:116-126`, `:439-440`, `:514`, `:786-788`; `fuzz/fuzz_targets` |
| F-19 | The hub has no clock. Pages show times as durations from uptime. Each message stores the sender's Unix time (`sent_unix`), which is not verified and not shown. Thus no date, time of day or time zone format is in the code today. | `docs/lora-hub/two-board-hub/two-board-hub-architecture.md:196`, `docs/lora-hub/two-board-hub/two-board-hub-user-manual.md:83`, `crates/hub-logic/src/store.rs:17-18` |
| F-20 | The stylesheet uses a physical direction in one rule (`text-align:left` and padding on one side for table cells). In a right-to-left page this rule stays left-aligned. | `crates/hub-logic/src/style.css:27` |

### 2.4 Language choice

| ID | Finding | Where |
|---|---|---|
| F-21 | A request to the hub logic has a method, a path and a body. It has no headers. The simulator removes the query string before the call. A response has a status, a content type, an optional redirect and a body. It has no other header. So the Accept-Language header, a `?lang=` query, a cookie, and the `Content-Language` and `Vary` response headers have no way in or out today. | `crates/hub-logic/src/pages.rs:33-39`, `:51-57`; `crates/hub-sim/src/main.rs:108-116` |
| F-22 | The firmware web server is a stub. The header and cookie behavior of the captive portal browser on each phone system is not known. | `firmware/src/bin/main.rs:103-106` |
| F-23 | The messages, status and debug pages reload every 5 seconds with a `meta` refresh of the same address. A language that is part of the address survives the reload with no cookie. | `crates/hub-logic/src/pages.rs:239-241` |

### 2.5 Survival content

| ID | Finding | Where |
|---|---|---|
| F-24 | Three survival pages are compiled into the binary, in one language, as placeholders of 184 to 205 bytes each. The address has no language part (`/info/water`). | `crates/hub-logic/src/pages.rs:18-25`, `:77`; `crates/hub-logic/content/` |
| F-25 | The file format is a title line, a summary line, then paragraphs. It has no field for language or direction. RT-5 finding FND-4 says the same about language fields. | `crates/hub-logic/src/pages.rs:16-17`, `:397-405`; `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md` (FND-4) |
| F-26 | Real survival content waits for the display board's SD card (RT-7). The content source is open (RT-5). No source in this repo names the languages the hub must serve. | `research/topics.md:23` |
| F-26a | RT-5 lists the open decisions for survival content. Three of them touch this topic: where content lives (SC-1), which sources supply it (SC-3), and the content format (SC-7), whose proposed front matter has a language field that "depends on RT-11". RT-5 also notes one precedent with a translated edition (a Thai edition by a community translator). This topic does not reopen those decisions. It adds the language questions to them. | `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md` (SC-1, SC-3, SC-7, section 5, its source S-10) |

### 2.6 The OLED on the core board

| ID | Finding | Where |
|---|---|---|
| F-27 | The OLED draw function is a stub. No font and no text renderer is chosen. The driver chip is an SH1106 at 128 x 64, and `oled_async` is the candidate driver crate. | `firmware/src/bin/main.rs:108-110`; `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md:81`, `:177` |
| F-28 | The screen text is 4 English lines of ASCII. The code comment promises "21 characters at most", but the test counts bytes (`line.len()`). The two are equal only for ASCII. | `crates/hub-logic/src/lib.rs:84-103`, `:236-237`, `:273` |
| F-29 | No mesh text (names or messages) reaches the OLED today. The decided button menu (RT-10) adds more fixed strings to this screen. | `crates/hub-logic/src/lib.rs:94-103`; `research/topics.md:27` |
| F-30 | The core board has 4 MB of flash and 8 MB of PSRAM. The firmware heap is 73,744 bytes. RT-5 measured the stub firmware (dev profile) at 221,717 bytes of code and 4,820 bytes of data, with no Wi-Fi or radio code in it. A release build is about 127 KB as an image (COR-2). The size of the finished image is not measured (RT-5 gap GAP-4), and the repo sets no partition table. So the room for fonts and translated strings on the core board is not known. | `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md:167`; `firmware/src/bin/main.rs:45`; `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md` (section 1.3, GAP-4) |

### 2.7 The display board

| ID | Finding | Where |
|---|---|---|
| F-31 | RT-6 already separates the toolkits by text support. LVGL: UTF-8, TrueType fonts at run time, bidirectional text. Slint in `no_std`: only the glyphs that the build embeds (ASCII, a few symbols, and the characters in the UI source strings). embedded-graphics: only the glyphs in the bitmap fonts in the build. | `research/RT-6-gui-toolkit.md:51`, `:98` |
| F-32 | The RT-6 source for LVGL bidirectional text was a search summary. This topic read the LVGL 9.6 pages (STD-16). They confirm bidirectional text and Arabic and Persian letter forms for display, and state "limited support" for scripts where characters combine into one glyph, such as Devanagari. | `research/RT-6-gui-toolkit.md:150` (S20 there); S-26, S-27 here |
| F-33 | The RT-6 proof P-1 tests English, accented Latin, Cyrillic, one CJK line and one emoji. It has no right-to-left line and no combining-script line. | `research/RT-6-gui-toolkit.md:117` |
| F-34 | The vendor LVGL setup for this board, as RT-6 records it, has Montserrat fonts at 4 sizes. | `research/RT-6-gui-toolkit.md:75` |

### 2.8 What other mesh firmware does

Read from the commits this repo already uses: MeshCore `0ec9083`, Meshtastic firmware `1620563`.

| ID | Finding | Source |
|---|---|---|
| F-35 | MeshCore's companion protocol document says "All strings: UTF-8 encoding". Advert names that are too long are "truncated at a valid UTF-8 code point boundary". | S-21 (`docs/companion_protocol.md` L150, `docs/cli_commands.md` L360) |
| F-36 | MeshCore checks direct messages for valid UTF-8 and does not pass on text that fails. The channel message path has no such check in the code read. So a channel message with invalid bytes can reach the hub. | S-21 (`src/helpers/BaseChatMesh.cpp` L247, L424-L442; `src/helpers/UTF8Helpers.h`) |
| F-37 | MeshCore's small-screen code replaces each non-ASCII character with one block character before it draws a name or a message. The SH1106 driver uses a code page 437 font. So a Cyrillic or Chinese message on a stock MeshCore OLED is a row of blocks. | S-21 (`src/helpers/ui/DisplayDriver.h` L59-L72, `src/helpers/ui/SH1106Display.cpp` L68, `src/helpers/ui/companion-new/UITask.cpp` L833-L839) |
| F-38 | Meshtastic firmware picks one extra OLED font set at build time: Polish, Russian, Ukrainian, Czech or Greek (`OLED_PL`, `OLED_RU`, `OLED_UA`, `OLED_CS`, `OLED_GR`). A lookup function maps UTF-8 bytes to slots in a 256-glyph font. The Greek build reuses Latin-1 slots, so those Latin characters show as `¿`. A separate emote renderer exists for emoji; its glyph set was not read. | S-22 (`src/graphics/ScreenFonts.h` L3-L21, `src/graphics/Screen.h` L440-L490, `src/graphics/fonts/`, `src/graphics/EmoteRenderer.h`) |
| F-39 | Meshtastic translates its Android app through Crowdin and its Apple app through pull requests. Search summary only. | S-23 |
| F-40 | No source was found for how the MeshCore phone app is translated, or for a list of its languages. | None |

## 3. Standards and conventions that can apply

Each row was checked at the source on 2026-12-13, unless the row says "not read" or "search summary only". "Checked" means the cited page was opened and the stated point was read there. It does not mean that the hub meets the standard.

Limit of the check: most pages were read through a page reader that returns extracts. The quoted words for S-11, S-12 and S-13 were compared with the raw page text. The other quotes were not compared a second time, so confirm a quote at its source before you copy it into another document.

### 3.1 Text encoding and structure

| ID | Standard | What the source says | Why it matters for the hub | Source |
|---|---|---|---|---|
| STD-1 | UTF-8 (RFC 3629, STD 63) | 1 to 4 bytes for each code point. Decoders "MUST protect against decoding invalid sequences". | The byte limits (F-3, F-8). The lossy decode (F-2). | S-3 |
| STD-2 | Unicode Text Segmentation (UAX #29, Unicode 18.0) | A user-perceived character can be several code points. "Each emoji sequence in the RGI emoji set is a single grapheme cluster." A limit that counts grapheme clusters "is a user-perceived limit", and the annex advises a byte limit beside it. | Where to cut text (F-6). What a character counter on the post form shows. | S-1 |
| STD-3 | Unicode Normalization Forms (UAX #15) | The same visible text can have different code point sequences. The annex notes that W3C specifications recommend Normalization Form C for content. | Name matching and byte counts for typed names. | S-4 |
| STD-4 | Unicode Bidirectional Algorithm (UAX #9, Unicode 18.0) | Defines embeddings (U+202A, U+202B), overrides (U+202D, U+202E), isolates (U+2066 to U+2068) and their end marks (U+202C, U+2069). Isolates are "encouraged in new documents". Overrides "are to be avoided wherever possible, because of security concerns". The first strong character sets the paragraph direction (rules P2, P3). A higher-level protocol can set the direction (HL1). | Direction on all three screens (F-9). Which characters to filter or keep (F-10). | S-2 |
| STD-5 | Unicode Security Mechanisms (UTS #39) | Gives data and methods to find strings that look alike ("visually confusable"), mixed-script strings, and restriction levels for identifiers. | Names on posts (CF-3 impersonation risk). | S-5 |
| STD-6 | Unicode Emoji (UTS #51) | A flag is two code points. A family emoji can be 7 code points joined by U+200D. When a joined sequence has no glyph, "a fallback sequence of separate emoji is displayed". | Emoji in the 160 bytes (F-8). Emoji on the OLED and display board. | S-6 |
| STD-7 | Unicode CLDR (release 49, 2026-10-22) | Plural rules with six categories (zero, one, two, few, many, other); "other" is required. The release page was read for the version only. The CLDR number, date and unit data were not read. | F-14, F-15, F-16. | S-7, S-8 |
| STD-8 | East Asian Width (UAX #11) | Not read. The `unicode-width` crate states that it follows this annex (S-20). | Line width on the OLED when a glyph is two cells wide. | Not read |

### 3.2 Web pages and language choice

| ID | Standard | What the source says | Why it matters for the hub | Source |
|---|---|---|---|---|
| STD-9 | HTML `lang`, `dir` and `bdi` (WHATWG HTML) | The `lang` value "must be a valid BCP 47 language tag". `dir` takes `ltr`, `rtl` or `auto`. `auto` looks at the first strong character; the standard calls this "very crude" and a "last resort". The `bdi` element isolates a span and "is especially useful when embedding user-generated content with an unknown directionality". Authors should use `dir`, not CSS, for direction. | F-9. Each mesh name and message is text of unknown direction. | S-12, S-13 |
| STD-10 | W3C guidance on inline bidirectional text | "If there is no markup, wrap the location with a bdi element." Use markup in place of invisible control characters where markup is available. | F-9, F-10. | S-14 |
| STD-11 | W3C "Strings on the Web: Language and Direction Metadata" (First Public Working Draft, 2026-07-16) | With no metadata, direction and language are unknown. First-strong detection is "NOT recommended when used alone, but IS recommended as a fallback". A consumer "SHOULD isolate" an inserted string from the text around it. Specifications "MUST NOT require the production or use of paired bidi controls". A draft: it can change. | F-11. Mesh messages have no metadata. | S-15 |
| STD-12 | BCP 47 language tags (RFC 5646) and matching (RFC 4647) | A tag is language, then optional script, region and variant subtags (`es-419`, `zh-Hant`, `sr-Latn`). Tags are case-insensitive. Lookup shortens the requested tag from the end (`zh-Hant-CN`, `zh-Hant`, `zh`) and returns a default when nothing matches; the application "MUST define the defaulting behavior". | Names for the hub's languages, in addresses, files and the `lang` attribute. The fallback order. | S-9, S-10 |
| STD-13 | HTTP Accept-Language, Content-Language, Vary (RFC 9110, sections 12.5.4, 8.5, 12.5.5) | The browser lists language ranges with weights (`da, en-gb;q=0.8, en;q=0.7`). Order alone "cannot be relied upon". Sending the full list in every request "might be contrary to the privacy expectations of the user". `Content-Language` names the audience language of a response. `Vary` names the request fields that changed the response. | Language choice (F-21). | S-11 |
| STD-14 | W3C guidance on Accept-Language | "It is not a good idea to use the HTTP Accept-Language header alone to determine the locale of the user." It is a good first guess; let the user change the language and save the choice. | Language choice (F-21, F-23). | S-18 |
| STD-15 | Form submission (WHATWG URL Standard and HTML) | Form values are UTF-8 bytes that are percent-encoded, with a space sent as `+` (serializer read; the parser section was read later, and `maxlength` counts UTF-16 code units: COR-3). The HTML `maxlength` attribute limits the length of the field's value. A compatibility note on the standard's page calls this a "maximum code-unit length"; the normative definition of "length" was not read. So the limit likely counts code units, not bytes and not visible characters. | The post form (F-12). A `maxlength` of 160 does not match 160 bytes. | S-16, S-12 |

### 3.3 Fonts and rendering on the device screens

| ID | Convention | What the source says | Why it matters for the hub | Source |
|---|---|---|---|---|
| STD-16 | LVGL 9.6 text support | UTF-8 by default. A font can name a fallback font, and fallbacks chain. `LV_USE_BIDI` enables bidirectional text, with base directions LTR, RTL and AUTO, and right-to-left widget layout. `LV_USE_ARABIC_PERSIAN_CHARS` enables Arabic and Persian letter forms for display only, not for text input. Scripts where characters combine into one glyph (the page names Devanagari) "have limited support in LVGL". | The display board, if RT-6 chooses LVGL. | S-26, S-27 |
| STD-17 | LVGL translation | Two options: the built-in `lv_translation` module (language tables, static or built at run time; a missing translation returns the tag; no plural support stated) and the separate `lv_i18n` tool ("also supports plural forms"). | UI strings on the display board. | S-28 |
| STD-18 | Slint translation and fonts | Strings are marked with `@tr` and translated in gettext `.po` files, with plural and context support. "Bundled translations embed the translated strings directly into your application binary", which the page calls "ideal for platforms like WASM or microcontrollers". With no operating system, "you must embed every font your application uses". The pages read do not say which glyphs the build embeds for bundled translations, and do not cover right-to-left text or shaping. | The display board, if RT-6 chooses Slint. See also F-31. | S-29, S-30 |
| STD-19 | embedded-graphics built-in fonts (0.8.2) | Each built-in font comes in ASCII, ISO 8859 (1 to 5, 7, 9, 10, 13 to 16) and JIS X0201 subsets, in sizes from 4x6 to 10x20. No Arabic, Hebrew, Thai, Chinese or Korean subset is in the list. | The OLED, if the firmware uses this crate with `oled_async`. | S-31 |
| STD-20 | U8g2 fonts and the `u8g2-fonts` crate (0.9.1) | U8g2 has Unifont-based fonts in subsets by script: Latin, Greek, Cyrillic, Hebrew, Arabic, Urdu, Bengali, Devanagari, Malayalam, Tibetan, Polish, Vietnamese, Chinese (3 subsets and GB2312), Japanese, Korean, symbols and emoticons. The Rust crate is a "pure Rust reimplementation of the font subsystem of U8g2" for embedded-graphics. The crate is MIT or Apache-2.0, but "the fonts themselves are not". The pages read give no byte sizes and say nothing about right-to-left text or shaping. | The OLED. Font size on a 4 MB flash. | S-32, S-33 |
| STD-21 | GNU Unifont (18.0.02, November 2026) | Has "glyphs for every printable code point in the Unicode Basic Multilingual Plane". Glyphs are 8 or 16 pixels wide and 16 pixels tall. Dual license since 13.0.04: GPL 2 or later with the font embedding exception, and SIL OFL 1.1. The compressed bitmap source files are about 1 MB each. | A full-coverage bitmap font for the OLED. By calculation, a 16-pixel-wide glyph gives 8 characters on a line and 4 lines on 128 x 64. | S-34 |
| STD-22 | Noto fonts | A font family that covers most Unicode scripts, one family for each script, with CJK and emoji in separate repositories. "All Noto fonts ... are licensed under the SIL Open Font License." Coverage counts come from Wikipedia: 162 of 168 scripts in Unicode 16.0. File sizes were not read. | TrueType fonts on the display board's SD card or flash. | S-35, S-36 |

### 3.4 String catalogs and formatting

| ID | Convention | What the source says | Why it matters for the hub | Source |
|---|---|---|---|---|
| STD-23 | gettext | Source strings are the keys. `ngettext` picks a plural form with a rule in the catalog header, for example 1 form for Japanese, 3 for Russian and Polish, 6 for Arabic. | The catalog model that Slint uses. A reference for plural handling. | S-37 |
| STD-24 | Fluent (Project Fluent, Mozilla) | A translation can be more complex than the English source ("asymmetric localization"). Variants use the CLDR plural category names. Rust implementation: `fluent-rs`. | A catalog option. Its `no_std` status is in section 3.5. | S-38 |
| STD-25 | Unicode MessageFormat 2 | "A Unicode standard for localizable dynamic message strings", a "stable part of CLDR", built into ICU4C and ICU4J. Some default functions are still drafts. The pages read name no Rust implementation; `mf2-runtime` 3.0.0 exists and builds for both `no_std` targets (COR-4). | A catalog format option. | S-39, S-40 |
| STD-26 | ICU4X (the `icu` crates, 2.4.0) | Components include plurals, decimal, datetime, list, locale, normalizer and segmenter. Data can be compiled in, and "dead-code elimination can optimize away unused compiled data". The module list has no message formatting and no bidirectional component. | Plural rules, number formats and grapheme segmentation without a full ICU. | S-41 |

### 3.5 Rust crates: `no_std` status as listed on crates.io

Read from the crates.io API on 2026-12-13 (S-20). The "no-std" category is a label that the crate author sets. It is not a build test for the hub's targets.

| Crate | Version (updated) | License | "no-std" category | Purpose |
|---|---|---|---|---|
| `icu_plurals` | 2.4.0 (2026-10-22) | Unicode-3.0 | Yes, also "embedded" | CLDR plural category for a number |
| `icu_decimal`, `fixed_decimal` | 2.4.0, 0.7.3 (2026-10-22) | Unicode-3.0 | Yes | Number formats for a locale |
| `icu_datetime` | 2.4.0 (2026-10-22) | Unicode-3.0 | Yes | Date and time formats |
| `icu_locale_core` | 2.4.0 (2026-10-22) | Unicode-3.0 | Yes | Language tag parsing |
| `icu_segmenter` | 2.4.0 (2026-10-22) | Unicode-3.0 | Yes | Grapheme, word and line breaks |
| `icu_normalizer` | 2.4.0 (2026-10-22) | Unicode-3.0 | Yes | Normalization forms |
| `unicode-segmentation` | 1.14.0 (2026-12-08) | MIT or Apache-2.0 | Not listed; builds for `xtensa-esp32s3-none-elf` with `default-features = false` (COR-5) | Grapheme clusters (UAX #29) |
| `unicode-bidi` | 0.3.18 (2024-12-16) | MIT or Apache-2.0 | Yes | The bidirectional algorithm |
| `unicode-normalization` | 0.1.26 (2026-10-16) | MIT or Apache-2.0, and Unicode-3.0 | Not listed; builds for xtensa `no_std` (COR-5) | Normalization forms |
| `unicode-width` | 0.2.3 (2026-10-28) | MIT or Apache-2.0 | Yes ("no-alloc") | Display width (UAX #11) |
| `unicode-security` | 0.1.3 (2026-11-02) | MIT or Apache-2.0 | Not listed; builds for xtensa `no_std` (COR-5) | UTS #39 checks |
| `fluent-bundle`, `fluent-syntax` | 0.16.0, 0.12.0 (2025-05-22) | Apache-2.0 or MIT | Not listed; fails a `no_std` build (COR-6). An issue titled "`no_std` support" is open (number 395, opened 2025-11-26; S-24). | Fluent run time and parser |
| `fluent-langneg` | 0.14.2 (2025-10-24) | Apache-2.0 or MIT | Not listed; fails a `no_std` build (COR-6) | Language negotiation |
| `rust-i18n` | 4.2.4 (2026-09-29) | MIT | Not listed; fails a `no_std` build (COR-6) | YAML catalogs compiled in, `t!` macro |
| `gettext` | 0.4.0 (2019-06-04) | MIT | Not listed; fails a `no_std` build (COR-6) | Reads gettext catalogs |
| `u8g2-fonts` | 0.9.1 (2026-11-22) | "non-standard" (see STD-20) | Yes | U8g2 fonts for embedded-graphics |
| `embedded-graphics` | 0.8.2 (2026-02-15) | MIT or Apache-2.0 | Yes | Drawing and built-in fonts |
| `embedded-text` | 0.7.3 (2025-10-10) | MIT | Yes | Wrapped text box |
| `fontdue` | 0.9.5 (2026-10-19) | MIT, Apache-2.0 or Zlib | Yes | TrueType parser and rasterizer, no shaping stated |
| `rustybuzz` | 0.20.1 (2024-11-12) | MIT | Not listed | Port of the HarfBuzz shaping engine |

"Not listed" does not mean the crate needs `std`. The research must check each crate it proposes (RQ-1, RQ-6, RQ-10, RQ-13, RQ-17).

### 3.6 Emergency messages in more than one language

| ID | Convention | What the source says | Why it matters for the hub | Source |
|---|---|---|---|---|
| STD-27 | FCC multilingual Wireless Emergency Alerts (Federal Register, 2025-12-10, 90 FR 57288) | Templates for 18 alert types in English plus Arabic, Chinese (Simplified and Traditional), French, German, Haitian Creole, Hindi, Italian, Korean, Portuguese, Russian, Spanish, Tagalog and Vietnamese, and American Sign Language video. The templates are stored on the phone. The phone shows the template in its default language first, then the English text. Four fields are filled in and not translated: agency, location, time and a link. The Bureau did not adopt machine translation; commenters said an inaccurate translation "may seriously misinform" people. Compliance date from the FCC notices: 2028-06-12 (search summary only). | A model for fixed, human-translated text stored on the device, shown with the English text, with untranslated fill-in fields. A US list of languages with a public source. | S-42, S-43 |
| STD-28 | Common Alerting Protocol 1.2 (OASIS, 2010-07-01) | One alert can hold several `info` blocks "to provide the information in multiple languages". Each block has a `language` code (RFC 3066 form, default `en-US`), a `headline` (the standard suggests 160 characters as a target), a `description` and an `instruction`. | A model for one item of content in several languages with a language code on each copy. | S-44 |
| STD-29 | US plain language guides (Digital.gov, from PlainLanguage.gov) | Guides on writing for a specific audience, under the Plain Writing Act of 2010. The page read does not cover translation. | The English source text for survival pages. | S-45 |
| STD-30 | ISO 24495-1:2023, Plain language, part 1 | Search summary only: governing principles and guidelines for plain language documents; one summary says it applies to most written languages, with examples in English only. The ISO page returned HTTP 403. | A possible quality standard for source text and translations. | S-46 |

Not checked in this pass, and left for the research: guidance from FEMA, the Red Cross or Red Crescent, and Translators without Borders on multilingual emergency text; controlled-language standards for text that will be translated; the captive portal standards (RFC 8908, RFC 8910). CSS logical properties were read later (COR-7).

## 4. Research questions

Each question group has its own source set. Four agents can work on them at the same time. Group GRP-4 can merge into GRP-3 if only three agents run.

Rules for every answer:

- Cite a source for each fact. Mark a search summary as such.
- Give `path:line` for each claim about this repo.
- Give options with costs. Do not decide. The decisions in section 5 are the owner's.
- Do not name target languages as a fact. No source in this repo sets them (F-26, L10N-1).
- Use invented names in examples.
- Write only the report file, `research/lora-hub/two-board-hub/RT-11-localization-recommendations.md`. Do not edit code or other files in the repo. Run tests, builds and screenshots on a copy in a scratch folder, and put the commands and results in the report.

### GRP-1: Mesh text in and out

Inputs: F-2, F-3, F-6 to F-12, F-35, F-36; `crates/hub-logic/src/meshcore.rs`; `research/lora-hub/CF-3-post-names.md`. Out of scope: fonts and drawing.

| ID | Question | A good answer has |
|---|---|---|
| RQ-1 | Where must the hub cut text: code point (today) or grapheme cluster? What does each cost in code size on the core board? | A table of 5 or more test strings (emoji with a joiner, flag, Devanagari syllable, Arabic with marks, Latin with a combining accent) with the result of each rule. The flash cost of `unicode-segmentation` or `icu_segmenter` in a `no_std` build, measured or sourced. |
| RQ-2 | What does a message look like at the hub when the sender's firmware or app cut it inside a character? Do the MeshCore phone apps cut on a character boundary before they send? | Evidence from the upstream code or app behavior. A rule for U+FFFD at the end of a message (show, remove, or mark). |
| RQ-3 | Which characters must the hub remove or neutralize in names and text, on pages and in logs? | A list by code point or category (controls, bidirectional controls from STD-4, zero-width characters, variation selectors, tag characters), with what breaks if each is removed. Example: U+200D is needed inside emoji and in some scripts. |
| RQ-4 | How does the post form (CF-3) count and limit input in the browser with no JavaScript, when the limit is bytes? | The behavior of `maxlength` for a 4-byte emoji and a 3-byte character, from the HTML standard and a browser test. A server-side rule for text that is too long (reject with a message, or cut and show the cut). The exact percent-decoding steps from the URL Standard parser section. |
| RQ-5 | How many characters does a phone user get in each script with the format `HubName: TypedName: text`, and what name limits keep a useful message length? | A table for 1-byte to 4-byte scripts with 3 name lengths. A proposed byte limit for the typed name and for the hub name, as options. |
| RQ-6 | Do typed names need normalization (NFC) or a check for look-alike names? | What UAX #15 and UTS #39 give, what each costs in flash, and whether any MeshCore client does this. A note on the characters CF-3 removes (`:`, `[`, `]`) and their full-width forms. |
| RQ-7 | How do MeshCore and Meshtastic clients show non-ASCII text, emoji and right-to-left text today, and do they have known problems? | Findings from client code, issues or documents for at least the MeshCore phone app, one MeshCore web client and the Meshtastic apps. The Meshtastic text limit in bytes. Gaps stated. |

### GRP-2: Drawing text on three screens

Inputs: F-5, F-9, F-20, F-27 to F-34, F-37, F-38; `crates/hub-logic/src/lib.rs:84-103`; `research/RT-6-gui-toolkit.md`; `research/lora-hub/RT-10-button-controls.md`. Out of scope: string catalogs, language choice. Depends on: RQ-3 for the list of characters that arrive.

| ID | Question | A good answer has |
|---|---|---|
| RQ-8 | What markup makes mesh names and messages display correctly in any direction on the pages? | The exact markup for one message item and one node item (`bdi`, `dir="auto"`, or both), tested in the simulator with a right-to-left name, a right-to-left message and a mixed message. Screenshots from one WebKit and one Chromium browser. |
| RQ-9 | What must change for a right-to-left UI language on the pages? | A list of CSS rules that use a physical direction (`crates/hub-logic/src/style.css`), the logical-property replacement for each with a source, and a screenshot of one page with `dir="rtl"`. |
| RQ-10 | Which bitmap fonts can the OLED use, what does each cover, and what does each cost in flash? | A table: font, glyph size, scripts covered, bytes in the firmware image (measured in a test build for `xtensa-esp32s3-none-elf`, or sourced), license. It must include the embedded-graphics ISO 8859 sets, 2 or more `u8g2-fonts` Unifont subsets, and one full-coverage option. Lines and characters per line on 128 x 64 for each. |
| RQ-11 | What does the OLED show for a character it has no glyph for, for a right-to-left string, and for a string that needs shaping (Arabic, Devanagari)? | The behavior of each candidate renderer, from its code or a test in the simulator. Options: fallback glyph, transliteration, a "text on phone" marker, or no mesh text on the OLED. |
| RQ-12 | For each RT-6 toolkit candidate, which scripts display correctly on the display board, and what does that need? | A table for LVGL and Slint (and the embedded-graphics fallback): font fallback, bidirectional text, Arabic forms, combining scripts, CJK, emoji. For each: `std` or `no_std`, fonts in flash or on the SD card, font file sizes, RAM for glyph caches. Extra lines for RT-6 proof P-1 (a right-to-left line, a Devanagari or Thai line). |

### GRP-3: UI strings, language choice and formats

Inputs: F-13 to F-19, F-21 to F-23, F-30; `crates/hub-logic/src/pages.rs`; section 3.4 and 3.5. Out of scope: mesh text, fonts. Depends on: RQ-10 for OLED limits.

| ID | Question | A good answer has |
|---|---|---|
| RQ-13 | Which string catalog approach fits `hub-logic` (`no_std` with `alloc`, shared by the simulator and the firmware)? | A comparison of 4 or more options: a plain Rust table of strings by language, gettext-style catalogs compiled in, Fluent, MessageFormat 2, ICU4X parts for plurals. For each: `no_std` proof (a build for the target, or the crate's manifest), added flash for 1 and for 5 languages, how plurals and word order work, how a translator edits the text. |
| RQ-14 | How much flash and page size does each extra UI language cost? | A count of the UI strings and bytes today (from `pages.rs`, `meshcore.rs`, `lib.rs`, `board.rs`). The size of the firmware flash image today. An estimate for one 2-byte and one 3-byte script. The effect on the 24 KB page limit and the frame budgets (F-18). |
| RQ-15 | How can the hub choose the language for a request? | Options with trade-offs: Accept-Language with RFC 4647 lookup; a language in the address (`/es/info/water`); a query; a cookie; a hub-wide default set by the owner; a mix. For each: what `Request` and `Response` must carry (F-21), behavior with the 5-second reload (F-23), and what a language switch on every page looks like. |
| RQ-16 | What do captive portal browsers on iOS and Android send and keep? | For each: is Accept-Language sent, are cookies kept, does a link open the full browser. From platform documents or a test on a real phone with the POC-1b hotspot. Mark what stays unknown until the board runs. |
| RQ-17 | How should durations, counts, numbers and units be formatted for each language? | A replacement design for `ago`, `duration`, `hops`, `milliamps` and `run_time` (F-14 to F-16) with CLDR plural categories. The options for data: hand-written rules for each language, or `icu_plurals` and `icu_decimal` with measured flash cost. Which units need local forms (hours, days) and which stay as symbols (mA, mAh, %). |
| RQ-18 | If the hub gets a clock, how does it show dates and times with no time zone source? | Options: durations only (today), the phone's own clock in the page, a hub time zone setting, UTC. What each needs and how each fails. A note on `sent_unix`, which the sender sets and nobody checks. |
| RQ-19 | How do the OLED status lines and the button menu work in other languages? | Options: translated text in 21 cells, icons with numbers, English only on the OLED. Text length for the 4 status lines and the 4 menu items in 3 sample languages. A fix for the byte count in the width test (F-28). |

### GRP-4: Survival content and the people who read it

Inputs: F-24 to F-26a; `research/lora-hub/two-board-hub/RT-5-survival-content-integration.md` (decisions SC-1, SC-3, SC-5, SC-7); `research/RT-7-apps-and-content-from-sd.md`; STD-27 to STD-30. Out of scope: UI string catalogs.

| ID | Question | A good answer has |
|---|---|---|
| RQ-20 | Which sources can the owner use to choose the hub's languages? | Public data sources (for example census language tables, the FCC list in STD-27) and how to read them for one place. No choice made. |
| RQ-21 | Which of the content sources in RT-5 (decision SC-3, gap GAP-2) publish the same text in several languages, and does each license allow translated and offline copies? | Start from the RT-5 source list; do not repeat its license survey. Add for each source: languages, who translated (people or machine), and whether the license allows a new translation. Add sources that RT-5 does not have only when they exist in 3 or more languages. |
| RQ-22 | How do languages fit into each storage option and content format that RT-5 lists? | For each RT-5 option under SC-1 (flash, SD card, two tiers) and SC-7 (format): where the language goes (a front matter field, a file name, a folder), the direction field, and the address of a page. The fallback when a page has no copy in the chosen language. Size estimates for the flash set in 1, 3 and 5 languages, from the RT-5 byte counts. Do not choose between the SC-1 options. |
| RQ-23 | What rules keep safety text correct in translation? | Sourced guidance on plain language and on translation of emergency text (STD-27 to STD-30 and the sources named under 3.6). A review process: who checks a translation before it ships, and how a page shows that it is not reviewed. The risk of machine-translated safety text, with sources. |
| RQ-24 | How should a page show content that exists only in another language? | Options from the sources: show the other language with a note, show both languages (the STD-27 pattern), or hide the page. Markup for a block in another language (`lang` and `dir` on the block). |
| RQ-25 | How do units and local facts change in survival content? | Which values need two unit systems (volume, temperature, distance), from the content found in RQ-21. Which content is local and not translatable (meeting points, phone numbers). |

### Dependencies between groups

| From | To | What passes |
|---|---|---|
| RQ-3 (GRP-1) | RQ-8, RQ-11 (GRP-2) | The list of characters that reach the screens |
| RQ-10 (GRP-2) | RQ-19 (GRP-3) | Characters per line on the OLED |
| RQ-13, RQ-15 (GRP-3) | RQ-22 (GRP-4) | Language codes and the fallback order |
| RQ-12 (GRP-2) | The RT-6 decision | Script coverage for each toolkit |

Each group can start without the other groups. Where an input is missing, state the assumption.

## 5. Decisions this topic feeds

Not decided here. Each one is the owner's.

| ID | Decision | Fed by |
|---|---|---|
| L10N-1 | Which languages does the hub support first, for UI and for survival content? Is English always present as the fallback? | RQ-20, RQ-21, RQ-14 |
| L10N-2 | What is the unit of a text cut and of a limit shown to people: bytes, code points or grapheme clusters? | RQ-1, RQ-2, RQ-4 |
| L10N-3 | Which characters does the hub remove or neutralize in mesh names and text? | RQ-3, RQ-6 |
| L10N-4 | What are the byte limits for the hub name and the typed name on a post, given other scripts? (Extends CF-3.) | RQ-5 |
| L10N-5 | How do pages mark direction and language for mesh text and for translated UI? | RQ-8, RQ-9, RQ-24 |
| L10N-6 | Which string catalog approach does `hub-logic` use? | RQ-13, RQ-14, RQ-17 |
| L10N-7 | How does the hub choose the language for a request, and where does a person change it? | RQ-15, RQ-16 |
| L10N-8 | What does the OLED show: English only, translated text, or icons? Which font, and does mesh text appear on it? | RQ-10, RQ-11, RQ-19 |
| L10N-9 | Which scripts must the display board draw correctly? This is an input to the RT-6 toolkit decision and to proof P-1. | RQ-12 |
| L10N-10 | How do translated survival pages fit the storage and format that the owner chooses in RT-5 (SC-1, SC-7)? Who reviews a translation (extends SC-5), and what shows when a translation is missing? | RQ-21 to RQ-24 |
| L10N-11 | How does the hub show time, numbers and units? | RQ-17, RQ-18, RQ-25 |
| L10N-12 | How much flash on the core board may fonts and translations use? | RQ-10, RQ-14 |

## 6. Sources

All read on 2026-12-13 unless the row says otherwise. "Search summary only" means the page was not opened and the text comes from a search result.

| ID | Source | URL | Note |
|---|---|---|---|
| S-1 | Unicode Standard Annex #29, Unicode Text Segmentation, revision 49 (Unicode 18.0.0) | https://www.unicode.org/reports/tr29/ | |
| S-2 | Unicode Standard Annex #9, Unicode Bidirectional Algorithm, revision 52 (Unicode 18.0.0) | https://www.unicode.org/reports/tr9/ | First 100,000 characters read (through rule HL3) |
| S-3 | RFC 3629, UTF-8 (STD 63) | https://www.rfc-editor.org/rfc/rfc3629.html | |
| S-4 | Unicode Standard Annex #15, Unicode Normalization Forms, revision 58 | https://www.unicode.org/reports/tr15/ | |
| S-5 | Unicode Technical Standard #39, Unicode Security Mechanisms, revision 34 | https://www.unicode.org/reports/tr39/ | First 100,000 characters read |
| S-6 | Unicode Technical Standard #51, Unicode Emoji, version 18.0 | https://www.unicode.org/reports/tr51/ | First 100,000 characters read |
| S-7 | CLDR releases and downloads | https://cldr.unicode.org/index/downloads | |
| S-8 | CLDR plural rules | https://cldr.unicode.org/index/cldr-spec/plural-rules | |
| S-9 | RFC 5646, Tags for Identifying Languages (BCP 47) | https://www.rfc-editor.org/rfc/rfc5646.html | First 100,000 characters read |
| S-10 | RFC 4647, Matching of Language Tags (BCP 47) | https://www.rfc-editor.org/rfc/rfc4647.html | |
| S-11 | RFC 9110, HTTP Semantics, sections 8.5, 12.5.4, 12.5.5 | https://www.rfc-editor.org/rfc/rfc9110.txt | |
| S-12 | HTML Standard: `lang` and `dir` attributes; `maxlength` | https://html.spec.whatwg.org/multipage/dom.html and https://html.spec.whatwg.org/multipage/form-control-infrastructure.html | |
| S-13 | HTML Standard: the `bdi` element | https://html.spec.whatwg.org/multipage/text-level-semantics.html | |
| S-14 | W3C, Inline markup and bidirectional text in HTML | https://www.w3.org/International/articles/inline-bidi-markup/ | |
| S-15 | W3C, Strings on the Web: Language and Direction Metadata (First Public Working Draft, 2026-07-16) | https://www.w3.org/TR/string-meta/ | First 100,000 characters read |
| S-16 | URL Standard: `application/x-www-form-urlencoded` | https://url.spec.whatwg.org/ | Serializer parts read; parser section read later (COR-3) |
| S-17 | Rust `char` documentation: `is_control`, `to_lowercase` | https://doc.rust-lang.org/std/primitive.char.html | |
| S-18 | W3C, Accept-Language used for locale setting | https://www.w3.org/International/questions/qa-accept-lang-locales | |
| S-20 | crates.io API records for each crate in section 3.5 | https://crates.io/api/v1/crates/icu_plurals (same pattern for each crate name) | |
| S-21 | MeshCore at commit `0ec9083`: `src/helpers/BaseChatMesh.cpp`, `src/helpers/UTF8Helpers.h`, `src/helpers/ui/DisplayDriver.h`, `src/helpers/ui/SH1106Display.cpp`, `src/helpers/ui/companion-new/UITask.cpp`, `docs/companion_protocol.md`, `docs/cli_commands.md` | https://github.com/meshcore-dev/MeshCore/tree/0ec908371c9e3e6c9244edff323990cfcf794a88 | |
| S-22 | Meshtastic firmware at commit `1620563`: `src/graphics/ScreenFonts.h`, `src/graphics/Screen.h`, `src/graphics/fonts/`, `src/graphics/EmoteRenderer.h` | https://github.com/meshtastic/firmware/tree/1620563e4b0a7fe2ebd6faee95794dd816c82c9f/src/graphics | |
| S-23 | Meshtastic app translation pages | https://meshtastic.org/docs/software/android/user/translate/ and https://meshtastic.org/docs/software/apple/user/translate/ | Search summary only |
| S-24 | `projectfluent/fluent-rs` repository and issue 395 | https://github.com/projectfluent/fluent-rs and https://github.com/projectfluent/fluent-rs/issues/395 | Issue title and date from the GitHub search API; issue text not read |
| S-26 | LVGL 9.6, bidirectional support | https://lvgl.io/docs/open/main-modules/fonts/rtl | |
| S-27 | LVGL 9.6, fonts overview | https://lvgl.io/docs/open/main-modules/fonts/overview | |
| S-28 | LVGL 9.6, translation | https://lvgl.io/docs/open/main-modules/translation | |
| S-29 | Slint, translations guide | https://docs.slint.dev/latest/docs/slint/guide/development/translations/ | |
| S-30 | Slint, fonts guide | https://docs.slint.dev/latest/docs/slint/guide/development/fonts/ | The page is marked as documentation for the next release |
| S-31 | embedded-graphics 0.8.2, `mono_font` module | https://docs.rs/embedded-graphics/latest/embedded_graphics/mono_font/index.html | |
| S-32 | U8g2 wiki, Unifont font group | https://github.com/olikraus/u8g2/wiki/fntgrpunifont | |
| S-33 | `u8g2-fonts` 0.9.1 documentation | https://docs.rs/u8g2-fonts/latest/u8g2_fonts/ | |
| S-34 | GNU Unifont | https://unifoundry.com/unifont/index.html | First 100,000 characters read |
| S-35 | Noto fonts distribution repository | https://github.com/notofonts/notofonts.github.io | |
| S-36 | Wikipedia, Noto fonts | https://en.wikipedia.org/wiki/Noto_fonts | Used for script counts only |
| S-37 | GNU gettext manual, Plural forms | https://www.gnu.org/software/gettext/manual/html_node/Plural-forms.html | |
| S-38 | Project Fluent | https://projectfluent.org/ | |
| S-39 | Unicode MessageFormat site | https://messageformat.unicode.org/ | |
| S-40 | Unicode MessageFormat working group repository | https://github.com/unicode-org/message-format-wg | |
| S-41 | ICU4X: `icu` 2.4.0 documentation and repository | https://docs.rs/icu/latest/icu/ and https://github.com/unicode-org/icu4x | |
| S-42 | Federal Register, 2025-12-10, Wireless Emergency Alerts and the Emergency Alert System (90 FR 57288) | https://www.govinfo.gov/content/pkg/FR-2025-12-10/html/2025-22434.htm | First 100,000 characters read |
| S-43 | FCC public notices DA 25-1078 and DA 26-78 (compliance date) | https://docs.fcc.gov/public/attachments/DA-25-1078A1.txt and https://docs.fcc.gov/public/attachments/DA-26-78A1.txt | Search summary only |
| S-44 | OASIS Common Alerting Protocol 1.2 | https://docs.oasis-open.org/emergency/cap/v1.2/CAP-v1.2-os.html | |
| S-45 | Digital.gov, Plain language guide series | https://digital.gov/guides/plain-language | |
| S-46 | ISO 24495-1:2023, Plain language, part 1 | https://www.iso.org/standard/78907.html | Search summary only (the page returned HTTP 403) |

Source IDs S-19 and S-25 are not used.
