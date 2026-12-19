# RT-5: Survival content, findings and integration decisions
Status: review done 2026-12-13. Decided 2026-12-13: SC-1c (two tiers). The owner decides the other SC items.

## Question

Which survival and emergency content does the hub carry, where does the content live, and how do the two boards share it?

Source IDs (S-1, S-2, ...) point to the Sources table at the end. Numbers marked "estimate" are arithmetic, not measurements. This review built no code and tested no hardware.

## 1. What exists

### 1.1 Research

No research topic has studied survival content itself: which subjects, which sources, how accurate, for which reader.

| File | What it covers | What it does not cover |
|---|---|---|
| `research/topics.md`, RT-5 row | The core features CF-1 to CF-7. It records that the content source is open. | No RT-5 research file existed before this one. |
| `research/RT-7-apps-and-content-from-sd.md` | Storage formats, the SD card, ZIM on a chip, the serial link speed, options OPT-1 to OPT-7. | Content subjects, sources, licenses, accuracy. |
| `docs/lora-hub/two-board-hub/two-board-hub-architecture.md` | "Offline content format and source (RT-5): TBD (Brandon to fill)". | |
| `docs/lora-hub/two-board-hub/two-board-hub-user-manual.md` | The pages are placeholders. "The content of each page" and "How the owner changes the pages" are TBD. | |

### 1.2 Prior art already found

| Project | What the project files show | Limits of what is known |
|---|---|---|
| xiaovault survival wiki (S-1) | 118 Markdown guides in 15 categories. Each guide has front matter: title, category, tags, summary. A Python tool builds one data file and a sorted index for the SD card. Five guides are also in flash for use with no card. Phones read over an open hotspot. Keyword search runs on the board for up to 4,000 guides. | The README does not say who wrote the guide text, from which sources, or if a person with medical training reviewed it. The repository license is MIT. No separate content license is stated. |
| ESP32 CYD Survival Wiki, by the same author (S-10) | The same 118 guides, plus the US Army manual FM 21-76. A Thai edition by a community translator. A "Save to My Phone" button downloads one file with all guides, pictures and search, which opens on the phone away from the board. A notice says the content is not a substitute for medical advice, training or emergency services. | README only. It does not state the origin or review of the guide text. This review did not check the copyright status of FM 21-76. |
| Offline Wikipedia projects on ESP32 (RT-7, section 2.1) | Each project converts ZIM on a computer first. | None reads ZIM on the chip. |
| The_Beacon (RT-7, section 2.1) | Its README claims ZIM databases on an ESP32-P4. | README claim only. The code was not read. |
| "wikibox" | Named in the first prior art list. | RT-7 could not locate the repository. |

Measured for this review (S-2): the 118 xiaovault guides total 200,106 bytes of Markdown. The largest guide is 2,936 bytes. The 22 images total 565,564 bytes.

### 1.3 Current code

| Item | State |
|---|---|
| Content files | `crates/hub-logic/content/water.txt`, `shelter.txt`, `meeting-points.txt`. Each is about 200 bytes of placeholder text. The code holds no medical content. |
| File format | Line 1 is the title. Line 2 is a summary for the index. Paragraphs follow. There are no headings, lists, links, images, source fields or language fields. |
| How content loads | `include_str!` in `crates/hub-logic/src/pages.rs` builds the files into the binary. A content change needs a new firmware build. |
| Pages | `/info` (index) and `/info/{name}`. Plain HTML, one stylesheet, no JavaScript. A banner says that the pages are placeholders. |
| Page limit | `MAX_PAGE_BYTES` is 24 KB for every page. This number is a placeholder that an earlier Claude session set. It waits on measurements from the core board. |
| Flash | The Elecrow module name gives 4 MB flash (not checked on a board). A search outside `target` found no `.csv` file and no `espflash` config file, so the repo sets no partition table. The stub firmware (dev profile; the hotspot and the radio are stubs, and `firmware/Cargo.toml` lists no Wi-Fi or radio crate) has 221,717 bytes of code and 4,820 bytes of data. The size of the finished image is not measured. |

### 1.4 Owner decisions that apply

| Decision | Source |
|---|---|
| CF-4: survival info is static text pages stored on the core board. | `research/topics.md` |
| The pages keep placeholder text until the SD card on the display board (RT-7) can hold larger content. | `research/topics.md`, RT-5 row |
| Pages are plain HTML with one small stylesheet and no JavaScript. | POC-1 design, `docs/lora-hub/two-board-hub/two-board-hub-architecture.md` |
| The core board hosts the hotspot, so phones reach the pages in core mode. | `research/topics.md`, RT-1 |
| The code has no transmit path today. A post from a phone (CF-3) is decided to go out on the mesh later as `HubName: TypedName: text`. | `docs/lora-hub/two-board-hub/two-board-hub-architecture.md`, `research/topics.md` CF-3 |

## 2. Approaches

| ID | Approach | Where content lives | Who can read it | Power cost | Size | Update path | Source licensing |
|---|---|---|---|---|---|---|---|
| APR-1 | Small curated text in core board flash | Core board flash, built into the firmware (today's method) | Phones in core mode. The OLED could show only a few lines. | None above core mode | Limited by the 4 MB flash and the unmeasured firmware image. A corpus the size of xiaovault's text (200 KB) is about 5 % of 4 MB (estimate). | New firmware build and flash | The text ships inside a public repo, so each source must permit public redistribution |
| APR-2 | Pre-processed pack on the SD card, read on the display screen | SD card on the display board: a data file and an index (RT-7 OPT-1) | The touchscreen only | The display board must be on. Elecrow gives 8 to 10 W with the screen in use. RT-9 estimates that 1 hour of display use costs about 18 hours of core mode. | Limited by the card. Images are possible. | Copy a new pack to the card from a computer | The pack can stay out of the repo. The license still applies when the owner shares a pack. |
| APR-3 | The SD pack relayed to phones through the serial link | The same SD pack | Phones, through the core board | The display board must be on. Its power with the screen dark is not known. | Text pages are practical. RT-7 estimates 0.22 s for a 20 KB page at 921,600 baud. Images are slow. | The same as APR-2 | The same as APR-2 |
| APR-4 | Large ZIM corpora converted on a computer | SD card, in the pack format | The touchscreen, and phones through APR-3 | The same as APR-2 and APR-3 | Large. Examples (S-3, S-4): `wikipedia_en_medicine_mini_2026-10.zim` is 166 MB, `wikipedia_en_medicine_nopic_2026-10.zim` is 1.0 GB, `mdwiki_en_all_maxi_2025-11.zim` is 2.1 GB, `wikipedia_en_all_maxi_2026-08.zim` is 119 GB. A converted pack is larger than its ZIM (RT-7, section 2.3). | Run the converter again for each new ZIM | Wikipedia text is CC BY-SA 4.0 (S-5, S-6). The licenses of the other ZIM files were not checked. |
| APR-5 | Tiered: a flash set and an SD pack built from one source folder | Both | Phones in core mode read the flash set. Expanded mode adds the pack. | None for the flash set. The APR-2 or APR-3 cost for the pack. | Both limits apply | Firmware flash for the flash set, card copy for the pack | Both rules apply |
| APR-6 | Content received over the mesh | Core board memory | Phones, on a page | LoRa listen only | Very small. A group text holds 160 bytes in this code. A 2,936-byte guide is about 19 messages, and the store keeps 50 (estimate). | Another node sends the content | The public channel is not authenticated. The sender of a text cannot be proved. |
| APR-7 | One file saved to the phone | The phone, after one download from the hub | The phone, with the hub off or out of range | None after the download | xiaovault's text class is 200 KB, more than the 24 KB page limit, so the file needs a streamed response | Download again after a content update | The same as the content's source. The copy leaves the hub, so attribution must be inside the file. |

Notes:

- APR-7 comes from the CYD Survival Wiki (S-10). A no-JavaScript version is one long HTML file with links inside the page; that version is an idea, not a tested design.

- APR-2 and APR-3 depend on POC-2. No display board code exists.
- APR-3 needs a wake step. The cold boot time of the display board is not measured.
- APR-6 is different from the others: the hub has no control over when the content arrives or who sent it.

## 3. High-level findings

| ID | Finding |
|---|---|
| FND-1 | Survival content research is thin. The project knows how content can be stored. It does not know which content to carry, from which source, or who checks it. |
| FND-2 | CF-4 and the later owner answer point in different directions. CF-4 puts the pages on the core board. The later answer waits for the SD card, which is on the display board. The display board is off in core mode, so content that lives only on the card is not available when the hub runs to save power. |
| FND-3 | Text is small. The complete text of the closest precedent is 200 KB, and its largest guide is 2.9 KB. A text corpus of that class likely fits in core board flash and under the 24 KB page limit. The SD card is necessary for images and for corpora of the Wikipedia class, not for a text guide set. The finished firmware image is not measured. |
| FND-4 | The current file format is too thin for real content. It has no lists, headings, links between pages, source fields or language fields. Emergency steps need numbered lists at the minimum. |
| FND-5 | One placeholder page, "Meeting points", is household data and not general reference. The current method builds the page text into a public repo. Real meeting places must not go into a tracked file. |
| FND-6 | The no-JavaScript rule means that search must run on the hub, as a form that returns a result page. xiaovault shows that keyword search on a small chip is practical for up to 4,000 guides (S-1). |
| FND-7 | Licensing separates the sources. US federal government works have no US copyright (S-7), but agencies add conditions and exceptions (S-8, S-9). Wikipedia text needs attribution and the same license on changed versions (S-5, S-6). The xiaovault guide text has no stated origin. |
| FND-8 | The offline hub cannot follow a link to a source or a license. Attribution must be on the hub itself. This is an inference from the license terms, not legal advice. |
| FND-9 | No file states who is responsible when a page gives wrong first aid advice. xiaovault uses one disclaimer line (S-1). The project has no position yet. |
| FND-10 | Content over the mesh does not fit reference content today: the code has no transmit path today, the public channel has no sender check, and a text is at most 160 bytes. |

## 4. Decisions required

Each decision stands alone.Each recommendation is a proposal for the owner.

### SC-1: Where does survival content live?

- **Decides:** if CF-4 stays as written (core board flash), moves to the SD card, or becomes two tiers.
- **Example:** a person joins the hotspot in core mode and opens "Water". With flash content, the page opens. With SD-only content, the page cannot open until the display board is on.
- **Result:** fixes the storage design for RT-5 and the scope of the first real content.
- **Cost:** flash content uses core board flash and needs a firmware flash to change. SD content needs POC-2 first.
- **Options:**
  - SC-1a: Core board flash only (APR-1).
  - SC-1b: SD card only (APR-2, APR-3). Placeholders stay in flash.
  - SC-1c: Two tiers from one source folder (APR-5).
- **Recommendation:** SC-1c. Text is small (FND-3), and the flash set keeps content available in core mode. This changes the owner's earlier answer, so it needs an explicit yes.
- **Decided (owner, 2026-12-13):** SC-1c, two tiers from one source folder.

### SC-2: What does a phone read when the display board is off?

- **Decides:** the reading path in core mode for content that is only on the card.
- **Example:** a phone asks for a pack page while the display board is off.
- **Result:** fixes whether the core board wakes the display board for a page request.
- **Cost:** a wake costs battery (8 to 10 W with the screen in use, Elecrow figure) and time (boot time not measured). A copy to core board flash needs storage that survives a restart, which is not designed yet.
- **Options:**
  - SC-2a: Core mode serves the flash set only. Pack pages show "available in expanded mode".
  - SC-2b: A page request wakes the display board, and the core board relays the page (APR-3).
  - SC-2c: In expanded mode, the display board copies a chosen set of pack pages to core board flash. Core mode serves the copy.
  - SC-2d: A person presses the button to enter expanded mode, then phones read through the relay.
  - SC-2e: The hub offers one file to save on the phone (APR-7), so reading needs no hub at all.
- **Recommendation:** SC-2a now, and SC-2d when the serial link exists. A phone must not be able to drain the battery with page requests. Look at SC-2c again after POC-1b measures free flash. SC-2e can be added to any option; it needs a response larger than the page limit (SC-12).

### SC-3: Which sources supply the content?

- **Decides:** where the words come from.
- **Example:** the "Water" page is copied from a US federal page, or adapted from a xiaovault guide, or written new.
- **Result:** sets the license duties (SC-4) and the review work (SC-5).
- **Cost:** federal text needs selection and trimming. Adopted community text has no stated origin. New text needs an author and a reviewer.
- **Options:**
  - SC-3a: US federal government works. They have no US copyright (S-7). FEMA says that most material on its site may be copied, and asks for a citation (S-8). CDC asks for a credit, a no-endorsement statement and no substantive change, and says that contractor, licensed and state material can be restricted (S-9).
  - SC-3b: Wikipedia-derived text, CC BY-SA 4.0 (S-5, S-6). Changed versions carry the same license.
  - SC-3c: The xiaovault guides (S-1). The repository is MIT. Text origin and review are not stated. Ask the author before use.
  - SC-3d: Text written for this project.
  - SC-3e: A mix, with the source recorded for each page.
- **Recommendation:** SC-3a for general subjects and SC-3d for household pages (SC-6), recorded for each page as in SC-3e. Federal works have the fewest license duties and a named authority. One open point: CDC's "no substantive change" condition may conflict with text that is shortened for a phone page. That needs a check before use.

### SC-4: How does the hub show the source and license of each page?

- **Decides:** the attribution method on an offline device.
- **Example:** the bottom of the "Water" page reads "Source: (agency), (page title), retrieved (date). License: public domain (US)."
- **Result:** every page can show where its text came from with no internet.
- **Cost:** three or four more fields in each content file, and some bytes on each page.
- **Options:**
  - SC-4a: A source line on each page, from fields in the content file.
  - SC-4b: One "Sources and licenses" page for the complete set.
  - SC-4c: Both.
- **Recommendation:** SC-4c. A reader sees the source on the page, and the full license text has one place. If SC-3b is chosen, the pack and its source folder must also carry the CC BY-SA license.

### SC-5: Who checks accuracy, and what does the hub say about its limits?

- **Decides:** the review rule for content and the wording of a disclaimer.
- **Example:** a first aid page gives the steps for severe bleeding. Before it ships, a named person compares it with the source.
- **Result:** a written rule for what may ship, and a visible statement on the pages.
- **Cost:** review time for each page and each update. A strict rule can delay medical subjects.
- **Options:**
  - SC-5a: No medical content. Only checklists and household notes.
  - SC-5b: Medical and safety steps only as text taken from a named authority, with the source and date shown, and a disclaimer on each page.
  - SC-5c: New or AI-drafted medical text, reviewed by a qualified person before it ships.
  - SC-5d: New or AI-drafted text with a disclaimer and no review.
- **Recommendation:** SC-5b. The text has a named authority and a date, and the project does not author medical advice. This review does not recommend SC-5d. The legal side of liability is a research gap (GAP-3).

### SC-6: How do household pages load without going into the public repo?

- **Decides:** the load path for private content such as meeting points.
- **Example:** the owner writes the household's meeting places. The text reaches the hub, and no tracked file holds it.
- **Result:** private content has one defined path. The repo keeps only a placeholder.
- **Cost:** a second load path beside `include_str!`. Also, any phone that joins the hotspot can read the page. The manual lists the hotspot password as TBD.
- **Options:**
  - SC-6a: The build reads a git-ignored folder when it exists, and uses the placeholder when it does not.
  - SC-6b: A file on the SD card (display board only, so not available in core mode).
  - SC-6c: A settings page on the hub stores the text in flash. This needs storage that survives a restart and some access control.
  - SC-6d: No household pages on the hub.
- **Recommendation:** SC-6a for now. It needs no new hardware or storage design. Decide at the same time who may read household pages on the hotspot.

### SC-7: One content format for both boards?

- **Decides:** the source format for content, and whether one host tool builds the flash set and the SD pack.
- **Example:** `water.md` has front matter (title, category, summary, source, license, date, language) and a Markdown body. A host tool writes the core board's flash set and the card's data file and index.
- **Result:** one host tool builds both outputs from one source folder. Both boards show the same text.
- **Cost:** a host tool to write and test, and a small Markdown renderer or a build-time conversion to HTML. The three current files change format.
- **Options:**
  - SC-7a: Keep the current two-line text format and extend it.
  - SC-7b: A limited Markdown with front matter, as xiaovault uses (S-1). The host tool converts it at build time, so the boards do not parse Markdown.
  - SC-7c: HTML fragments as the source.
- **Recommendation:** SC-7b. It matches the closest precedent and the RT-7 OPT-1 pattern, and people can write it by hand. The language field depends on RT-11.

### SC-8: How are content versions and updates handled?

- **Decides:** the version scheme for content and how a reader sees how old a page is.
- **Example:** the info index shows "Content pack 2027-01, built (date)". An old card with a newer firmware shows a clear message, not a broken page.
- **Result:** the owner can tell which content a hub carries. Old advice is visible as old.
- **Cost:** a manifest file, a format version number, and a check at mount time. xiaovault had this problem: after an index format change, an old card shows only the flash guides (S-1).
- **Options:**
  - SC-8a: Content has the firmware's version. No separate number.
  - SC-8b: The flash set and the SD pack each carry a content version, a build date and a format version in a manifest.
  - SC-8c: SC-8b, and each page also shows its own source date (from SC-4).
- **Recommendation:** SC-8c. Content and firmware change at different speeds, and a page's source date tells the reader the most.

### SC-9: Search and index

- **Decides:** how a reader finds a page.
- **Example:** a reader types "burn" in a box on `/info` and gets a list of matching pages.
- **Result:** fixes the index files and the search code on each board.
- **Cost:** a search form and code on the board. With no JavaScript, each search is a page request.
- **Options:**
  - SC-9a: A category index only. No search.
  - SC-9b: Title and keyword search on the board, from an index that the host tool builds.
  - SC-9c: Full-text search.
- **Recommendation:** SC-9a for the flash set while it has tens of pages, and SC-9b for the SD pack. Full-text search has no precedent in the projects read.

### SC-10: Are large corpora (ZIM, Wikipedia class) in scope?

- **Decides:** if the project plans for offline Wikipedia or medical encyclopedias, and by which method.
- **Example:** the owner wants the Wikipedia medicine set on the card (166 MB to 1.0 GB as ZIM, S-4).
- **Result:** sets how general the pack format and the reader must be (HTML, images, tables).
- **Cost:** a converter, an HTML renderer on the display board, and CC BY-SA duties. ZIM read on the chip has no working precedent (RT-7, OPT-7).
- **Options:**
  - SC-10a: Out of scope. The hub carries a curated guide set only.
  - SC-10b: Later, converted on a computer into the pack format (APR-4).
  - SC-10c: Later, ZIM read on the display board.
- **Recommendation:** SC-10b, deferred until APR-2 works. Keep the pack format open to it, and spend no build time on it now.

### SC-11: Does any content arrive over the mesh?

- **Decides:** if the mesh carries reference content or content updates.
- **Example:** a neighbor node sends a "boil water" notice, or sends a new guide in parts.
- **Result:** keeps reference content and mesh messages apart, or joins them.
- **Cost:** a mesh path needs the transmit work of CF-3, a sender check, and a way to join parts.
- **Options:**
  - SC-11a: No. Mesh text stays on the messages page (CF-1, CF-3).
  - SC-11b: Short notices from a trusted sender get a special place on the landing page.
  - SC-11c: Guides or updates arrive in parts over the mesh.
- **Recommendation:** SC-11a. See FND-10 (no transmit path and no sender check today). SC-11b can come back when the hub can check a sender.

### SC-12: Page size and images

- **Decides:** the size rule for a content page on the core board, and where images are allowed.
- **Example:** a guide of 30 KB with two diagrams.
- **Result:** the host tool can reject or split a page at build time.
- **Cost:** long pages get split. Core mode has no diagrams.
- **Options:**
  - SC-12a: Text only on the core board, each page under the page limit, checked at build time. Images only in the SD pack.
  - SC-12b: Small images on the core board too.
  - SC-12c: Streamed pages with no size limit on the core board.
- **Recommendation:** SC-12a. The largest xiaovault guide is 2.9 KB, so the limit is not close. The 24 KB number itself still waits on POC-1b.

### How the decisions connect

| First | Then |
|---|---|
| SC-1 | SC-2, SC-12 |
| SC-3 | SC-4, SC-5 |
| SC-7 | SC-8, SC-9, and the language field (RT-11) |
| SC-10 and SC-11 | Can wait |

## 5. Research gaps, proposed as topics

| ID | Proposed topic | Why |
|---|---|---|
| GAP-1 | Which subjects does the hub carry, and for which reader and which events? | No file defines the content scope. Only three placeholder names exist. |
| GAP-2 | A source survey: which public sources cover each subject, with the license and reuse conditions read in full? | This review checked only a few license statements. It did not survey content. |
| GAP-3 | Accuracy, review and liability: what do comparable projects and first aid publishers require, and what does a disclaimer do in law? | No source was read on this. It may need a lawyer, not more web research. |
| GAP-4 | The core board flash budget: partition layout, the finished image size, and free space for content. | Only the stub build was measured. This is part of POC-1b. |
| GAP-5 | Wake time and power of the display board for a relayed page, with the screen dark. | APR-3 and SC-2 depend on it. This is part of POC-2 and RT-9. |
| GAP-6 | How do people read under stress on a phone: page length, step format, type size? | The shelter and water placeholders promise "a short checklist". No source supports a format yet. |
| GAP-7 | Access control for household pages on an open hotspot. | See SC-6. The hotspot password is TBD. |
| GAP-8 | The origin and review of the xiaovault guide text. | The answer decides if SC-3c is usable. The READMEs of both of the author's repositories do not state it. Ask the author. |

Cross-dependency: localization is a separate topic, RT-11. One precedent has a translated edition (S-10). The content format (SC-7), the source choice (SC-3) and the pack layout (SC-8) each need a language field or a folder for each language. This file does not research that.

## 6. Sources

All accessed 2026-12-13. This review opened each page in the table. Facts that came only from search summaries (other publishers' licenses, the MeshCore payload limit) are left out of this file.

| ID | Source | Used for |
|---|---|---|
| S-1 | https://github.com/everyday3d/xiaovault-survival-wiki (README) | Guide count, format, flash guides, search, license, disclaimer, update note |
| S-2 | GitHub API, recursive file tree of the same repository | Byte totals for `guides/*.md` and `guides/img/` |
| S-3 | https://lb.download.kiwix.org/zim/other/ (directory listing, checked with a text search of the full listing) | `mdwiki` file sizes. The listing also shows `zimgit-*` and other files; their content and licenses were not checked. |
| S-4 | https://lb.download.kiwix.org/zim/wikipedia/ (directory listing, checked with a text search of the full listing) | Wikipedia ZIM file sizes |
| S-5 | https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use (section 7) | Wikipedia text license and the attribution methods |
| S-6 | https://creativecommons.org/licenses/by-sa/4.0/deed.en | Attribution and ShareAlike conditions |
| S-7 | https://www.law.cornell.edu/uscode/text/17/105 | 17 USC 105(a): no copyright for US Government works. The notes say that contractor works are decided case by case. |
| S-8 | https://www.fema.gov/about/website-information | FEMA reuse statement and the third-party exception. No policy specific to ready.gov was found. |
| S-9 | https://www.cdc.gov/other/agencymaterials.html | CDC public domain statement, conditions and exceptions |
| S-10 | https://github.com/everyday3d/esp32-cyd-survival-wiki (README) | The sibling project: FM 21-76, the Thai edition, "Save to My Phone", the notice |

Project files used: `research/topics.md`, `research/RT-7-apps-and-content-from-sd.md`, `research/lora-hub/two-board-hub/RT-9-battery-options.md`, `docs/lora-hub/two-board-hub/two-board-hub-architecture.md`, `docs/lora-hub/two-board-hub/two-board-hub-user-manual.md`, `docs/development.md`, `crates/hub-logic/src/pages.rs`, `crates/hub-logic/src/meshcore.rs`, `crates/hub-logic/content/`.
