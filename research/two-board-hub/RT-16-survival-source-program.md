# RT-16: A program to find, evaluate and track survival and first aid sources
Status: research done 2026-12-15. Decided 2026-12-15: ESD-1a (the light program), ESD-2: a new dedicated repo (2026-12-15, replaces ESD-2a), ESD-3b (a scheduled Claude task for all checks). The owner decides ESD-4 to ESD-7. SC-3 and SC-5 (RT-5) stay open.

## Question

How does the project find, evaluate and track sources of survival, first aid and emergency information that the hub can serve to phones? Is this worth running as ongoing work?

Source IDs (W-1, W-2, ...) point to section 10. Note: RT-14 also uses W-1 to W-4, for wiring options. In this file, W-n means a web source only. Old sources are cited by their file, for example "RT-5 S-8". Numbers marked "estimate" are arithmetic or judgment, not measurements. A fact marked "search summary" came from a search result, not an opened page, and does not score a source.

This file builds on RT-5 (sections 1.2, 3 to 6), RT-7 section 2, the RT-11 group report GRP4 (RQ-21, RQ-23) and RT-11 (L10N-10, TR-9).

## 1. Summary

- **What the program is.** A source register (one row per source), a scoring rubric (RUB-1 to RUB-11), and checks on a fixed cycle that detect changes at each source. Its outputs are the register, a "Sources and licenses" page for the hub (RT-5 SC-4b), and evidence for SC-3 and SC-5. It writes no medical text.
- **What the pilot found.** Of six scored sources, only the two US federal sources pass the flash-tier stop rules. ready.gov passes by law (17 USC 105): no reuse statement for ready.gov was found, and the contractor status of its text is not known. CDC passes for word-for-word copies only. WHO and IFRC allow non-commercial use only. Hesperian needs written permission for any digital use. The `zimgit-*` ZIM packages state no license.
- **What it costs to run.** About 10 to 15 owner hours in the first three months, then about 1 to 2 owner hours a month (estimate). A scheduled Claude task does the monthly change checks and a quarterly search and license recheck (ESD-3b).
- **The first decision for the owner.** ESD-1: run the program as light, ongoing work, or do a one-time source survey and stop.

## 2. Prior efforts (PE-1 to PE-5)

Search done 2026-12-15, with web searches for the last six months and GitHub searches. No effort found does all three jobs (find, evaluate with a rubric, track on a schedule) for a hub with no JavaScript. The closest five follow, closest first.

| ID | Effort | What it covers | How it chooses and checks sources | How it tracks updates | License | How it differs from this project |
|---|---|---|---|---|---|---|
| PE-1 | restock (W-1). One-person repo, created 2026-12-05. | A macOS app that collects maps, reference, medical and survival content and "shares them on your home network when the internet is down". | "a source is only in the catalog once someone has checked its URL, its licence and its size." Items with unclear terms carry `licence.review: true`. A review table records each item as Cleared or Flagged. It flags `zimgit-preparedness` and `medlineplus`. | One YAML file per item with a JSON Schema. CI checks each pull request. Each item has a check schedule (`check_every`, for example P1W, P1M). The client "checks for a new catalog once a day". Downloads have checksums. | Code Apache-2.0. Each item keeps its own license as an SPDX expression. | It checks license, size and checksum, not medical accuracy. It has no content rubric. **Better than this project's idea:** a register that a machine can check, with a schedule on each row. RUB and REG below take this pattern. |
| PE-2 | survival-essentials (W-2). One-person repo, last push 2026-10-21. | 11 guides and 116 structured entries (water, fire, shelter, food, first aid, navigation and more). | A tier rubric: "T1 Government / official health & safety: CDC, FEMA, Red Cross, EPA, USDA" for first aid, disease and water; T2 recognized authority (FM 21-76); T3 practitioner consensus. "Every entry with `hazard_severity: high\|lethal` cites a tier-appropriate source". "Only a human sets `reviewed`." The repo states: "No entry has had a human safety read." | Front matter fields `source_tier`, `sources`, `last_reviewed`, `review_status`. Dated review passes, a changelog and audit files. No recheck cadence. | CC0 1.0. | It writes its own guides and grades their sources. This project selects outside sources and writes no text. **Better:** a rule that ties severity to the source tier, and honest review labels. Its record also shows the risk: a second pass "found serious errors", and all first-pass `reviewed` labels were removed. |
| PE-3 | offline-emergency-library (W-3). Repo created 2026-11-01. | A USB library: Army manuals, FEMA, EPA, WHO, Hesperian, MedlinePlus, WikiMed, maps. | Issue #122 states the rule: everything is "free, openly licensed, or public domain". A license table for each source. Issue #122 audited the five `zimgit-*` ZIM files (155 items), found books with all rights reserved, and its decision was "remove all five `zimgit-*` ZIMs". | "CI re-checks the links weekly". A SHA-256 file for each file on the drive, and a changelog. | Code and docs MIT. "Downloaded content retains its original licenses." | It checks licenses and link health, not accuracy or evidence. **Better:** an item-level license audit of a package, and a weekly link check that costs nothing to run. |
| PE-4 | SurvivalRAG (W-4). Repo created 2026-02-28, last push 2026-04-05 (just outside six months). | 296 sources: 70 public domain PDFs (Army field manuals, FEMA, CDC) and 226 Wikipedia medical articles, for AI search. A bridge to Meshtastic. | "Every document has a YAML provenance manifest with source URL, license type, distribution statement, and verification date." It states: "Not guaranteed accurate." | 292 manifests. Wikipedia text carries its revision ID. No recheck cadence. | Content public domain or open licenses. Code GPL-3.0. | It feeds an AI model, not HTML pages. **Better:** a provenance record for each document, with the distribution statement and a verification date. |
| PE-5 | ILCOR First Aid Task Force (W-5, W-6). International committee. | First aid science, in yearly consensus statements (CoSTR). | Systematic reviews, scoping reviews and evidence updates. Certainty of evidence is graded with GRADE. Drafts are posted for public comment. | "the results of the searches are reviewed every 12 to 24 months". It publishes "more comprehensive reviews every 5 years" and yearly summaries. | © American Heart Association, European Resuscitation Council and ILCOR (2025 chapter). No open license found. | It sets the evidence that guideline writers use, and it publishes no pages for the public. **Better:** a stated evidence method and a stated recheck period. RUB-3 and the guideline cadence in section 5 take from it. |

Other efforts read, less close:

| Effort | Note |
|---|---|
| Project NOMAD (W-8) | Large offline-server project, Apache-2.0. Curated collections map to Kiwix names in tiers (Essential, Standard, Comprehensive), with a CI check of the URLs. Its Medicine Essential tier includes `zimgit-medicine_en`, which states no license (PIL-6). |
| MDWiki and WikiProject Medicine (W-7) | A mature sourcing rule for each claim: "reliable, independent, published secondary or tertiary sources". CC BY-SA. A complete encyclopedia, not a survival register. |
| Kiwix library (W-9, W-10, W-11) | A catalog that a program can read, with a `preppers` tag (27 entries). The catalog shows no selection criteria and no license field. |
| Internet-in-a-Box and RACHEL (W-12, W-13) | Module catalogs as JSON. Version fields are free text or almost always "1.0", so they do not show change. |
| The CYD Survival Wiki and xiaovault (RT-5 S-1, S-10) | Already in RT-5. No source fields on any of the 118 guides (checked in the owner's fork, 2026-12-14). |

## 3. Find

A source enters the register as a row with status `candidate` (REG-16). It needs only REG-1 to REG-5 to enter.

| Route | Class | Where to look | Search terms or query | Trigger | How often |
|---|---|---|---|---|---|
| FIND-1 | Packages | Kiwix catalog (W-9) | `library.kiwix.org/catalog/v2/entries?tag=preppers&count=200`, and `?tag=medical`. Compare the entry `name` list with the register. | A new `name` in the feed | Monthly, by the scheduled Claude task |
| FIND-2 | Packages | `download.kiwix.org/zim/other/` and `/zim/zimit/` (W-10) | File names with medicine, survival, disaster, water, prepper, first aid | A new file name | Monthly, by the scheduled Claude task |
| FIND-3 | Packages | Project NOMAD collections, IIAB and RACHEL catalogs (W-8, W-12, W-13) | Health, medicine and survival categories | A new module or collection entry | Quarterly, by the scheduled Claude task |
| FIND-4 | Both | GitHub | `gh search repos --topic prepping`, `--topic survival-guide`, "survival wiki offline", "offline first aid". The topic `survival` returns mostly games (W-33). | A new repo with a content set and a license | Quarterly, scheduled Claude task |
| FIND-5 | Publishers | US federal agencies: ready.gov, CDC emergency topics, FEMA, EPA, USDA, NIH MedlinePlus | Site sections for each GAP-1 subject | A subject in GAP-1 with no source | Quarterly, scheduled Claude task |
| FIND-6 | Publishers | First aid guideline bodies: ILCOR, IFRC Global First Aid Reference Centre, AHA and American Red Cross, ERC (W-5, W-19, W-30, W-31) | New guideline editions | A new CoSTR summary or a new edition | Yearly, after the ILCOR summary |
| FIND-7 | Publishers | State and county emergency offices for the hub's area | "emergency preparedness" plus the county name | A new hub area | Once per hub area, by the owner |
| FIND-8 | Both | References inside sources already in the register | The source lists of approved sources | A source reaches `approved` | At each approval |

Notes:

- FIND-4 needs a filter: one list found (W-33) links to pirated copies, and several new `survival` repos look like game lures (search agent's judgment, not checked).
- FIND-7 overlaps GRP4 RQ-20, which picks languages by county.

## 4. Evaluate

Each criterion has a scale from 0 to 3. "n.s." means not scored: the evidence was not on an opened page. The rubric below is the version after the pilot (section 6). Changes from the first draft are in the last table of this section.

| ID | Criterion | 3 | 2 | 1 | 0 |
|---|---|---|---|---|---|
| RUB-1 | Authority and named author | A named organization and a named group or named people who wrote it | A named organization only | A named person or project with no stated training | No author, or "Various" |
| RUB-2 | Review process stated by the publisher | The method is written: who reviews, and the steps | A general statement of review ("vetted by professionals") | A review date on the page only | Not stated |
| RUB-3 | Evidence base (medical and first aid claims only; "n/a" for practical steps such as how to store water) | Rests on a named evidence review (ILCOR, GRADE, systematic review), with a grade for each recommendation | Cites guidelines or sources | Expert opinion, stated as such | Not stated |
| RUB-4 | Date and review date | A content date and a review date on each page | One date on each page or edition, five years old or less | One date older than five years, or an edition year only | No date |
| RUB-5 | License to redistribute in public | Public domain, or an open license with no non-commercial term | Allowed with conditions (credit, a no-endorsement line), no non-commercial term | Non-commercial use only | Permission needed, all rights reserved, or not stated |
| RUB-6 | License to adapt or shorten | Allowed, with no share-alike term | Allowed with share-alike or a fixed disclaimer | Not addressed, or only "no substantive change" (copy word for word) | Not allowed, or permission needed |
| RUB-7 | License to translate | Allowed, with no share-alike term | Allowed with share-alike or a fixed disclaimer | Not addressed | Not allowed, or permission needed |
| RUB-8 | Languages from the publisher | Five or more parallel languages | Two to four | English only | No language that the hub plans to carry |
| RUB-9 | Format and size | HTML text, one subject per page | HTML that needs trimming to one subject | PDF, or a package that needs extraction | Video, images or a closed format only |
| RUB-10 | Fit to the hub | Fits the flash tier after conversion to the content format (RT-5 SC-7) | Fits the SD pack only (size or images) | Needs a reader the hub does not have (ZIM, PDF) | Fits neither tier |
| RUB-11 | Change signal | A list a machine can read with a date for each page (sitemap `lastmod`, catalog `updated`, an API date) | A date printed on each page | An edition year or a printing number only | None |

### 4.1 Scope rules for license criteria

- A US federal work with no agency condition scores 3 on RUB-5, RUB-6 and RUB-7 by law (17 USC 105, RT-5 S-7). Write "by law, no agency statement found" in REG-17. An agency condition lowers each score to what the condition allows.
- A license statement counts only for the site or work that it names. For example, FEMA's statement speaks of "FEMA.gov" (RT-5 S-8); it does not name ready.gov. In that case, score on the law (17 USC 105, RT-5 S-7) and write the gap in REG-17.
- A package scores as its weakest item. A ZIM with one book that has all rights reserved scores 0 on RUB-5.
- Third-party content inside a public domain site (licensed photos, contractor text) is excluded from the score. Mark it in REG-17.

### 4.2 Stop rules for the flash tier

The flash tier ships in this public MIT repository. Any person can copy the repository and sell a product made from it.

| Rule | Stops when | Why |
|---|---|---|
| STOP-1 | RUB-5 is 0 | No right to publish the text in a public repo. |
| STOP-2 | RUB-5 is 1 (non-commercial only), until ESD-4 decides | A non-commercial term does not match the MIT license of the code beside it (an inference, not legal advice). |
| STOP-3 | RUB-6 is 0 or 1, for a page that shortens or changes the text | No stated right to change. A word-for-word copy can still pass if RUB-5 allows it. |
| STOP-4 | RUB-1 is 0, for a medical or first aid page | No named authority (RT-5 SC-5b needs one). |
| STOP-5 | RUB-7 is 0 or 1, for a translated page that the project makes | No stated right to translate. The publisher's own translation can still pass. |

None of these stops a source from the register. A stopped source can stay as `watch` or go to the SD pack, under ESD-4.

### 4.3 Changes after the pilot

| Change | Reason (pilot row) |
|---|---|
| RUB-3 applies to medical and first aid claims only, with "n/a" for practical steps. | A water storage page has no evidence statement, and a 0 there says nothing about its quality (PIL-1). |
| RUB-11 added (change signal). | The sources differ most in how a change can be seen, and this sets the cost of tracking (PIL-1, PIL-2, PIL-6). |
| Rule 4.1: a statement counts only for what it names. | FEMA's reuse statement does not name ready.gov (PIL-1). |
| Rule 4.1: a package scores as its weakest item. | The ZIM catalog gives one author, "Various", for many books (PIL-6). |
| "n.s." (not scored) is allowed on any criterion. | WHO's languages and review statement were not on the opened page (PIL-3). |
| Rule 4.1: a US federal work with no agency condition scores on the law. | ready.gov states no condition, and CDC states one (PIL-1, PIL-2). Without the rule, the two rows scored "no statement" in different ways. |
| STOP-3 and STOP-5 fire at 1 as well as 0. | "Not addressed" gives no right to shorten or translate (PIL-2, PIL-5). |

## 5. Track

### 5.1 Register schema

One row per source. One file per source in YAML, checked against a schema, follows PE-1. A single table file is the simpler first step. ESD-2 decides where the register lives.

| ID | Field | Example |
|---|---|---|
| REG-1 | `id` | `readygov-water` |
| REG-2 | `name` | ready.gov, "Water" |
| REG-3 | `class` | `publisher` or `package` |
| REG-4 | `url` (page or file of record) | `https://www.ready.gov/water` |
| REG-5 | `terms_url` | the license or reuse page |
| REG-6 | `license` | SPDX ID if one exists (`CC-BY-NC-SA-3.0-IGO`), else `us-gov-17usc105`, `custom`, `none-stated` |
| REG-7 | `scores` | RUB-1 to RUB-11, each with the W-n evidence |
| REG-8 | `flash_stop` | The STOP rules that apply, or `none` |
| REG-9 | `languages` | BCP 47 tags |
| REG-10 | `subjects` | GAP-1 subject names, when GAP-1 is set |
| REG-11 | `change_signal` | `sitemap-lastmod`, `catalog-updated`, `api-date`, `page-date`, `edition`, `hash` |
| REG-12 | `last_seen` | The date, version, file name or text hash seen at the last check |
| REG-13 | `last_checked` | Date, Pacific time |
| REG-14 | `next_check` | Date, from the cadence in 5.2 |
| REG-15 | `checker` | `script`, `claude-scheduled`, `owner` |
| REG-16 | `status` | `candidate`, `scored`, `approved-flash`, `approved-sd`, `watch`, `rejected` |
| REG-17 | `notes` | Gaps, excluded parts, open questions to the publisher |
| REG-18 | `used_by` | Content files on the hub that come from this source |

### 5.2 Recheck cadence

| Source group | Content check | License page check | Reason |
|---|---|---|---|
| US federal pages (ready.gov, CDC) | Monthly | Every 6 months | Machine-readable dates exist (W-24, W-26). Pages change without notice. |
| First aid guideline bodies (ILCOR, IFRC, AHA and Red Cross, ERC) | Yearly, after the ILCOR yearly summary | Yearly | ILCOR reviews searches every 12 to 24 months and publishes yearly summaries (W-5, W-6). IFRC editions: 2011, 2016, 2020, 2025 (W-19; 2025 from search summary). |
| NGO publishers (WHO, Hesperian) | Every 6 months | Yearly | Dates on each page or a printing number (W-17, W-18). |
| Packages (ZIM, catalogs) | Monthly | At each new version | The catalog `updated` field is cheap to read (W-9). |
| Sources in `watch` or `rejected` | Yearly | Yearly | Terms can change. |

### 5.3 How a change is detected

| Method | Works for | Limits found |
|---|---|---|
| Sitemap `lastmod` | ready.gov: one sitemap, 371 URLs, ISO dates (W-26). CDC: a sitemap index with 918 child sitemaps (W-24). | CDC dates are not in ISO format ("2026-11-25 05:04:18 PM"). |
| API dates | CDC syndication API: `dateModified`, `dateContentUpdated`, `dateContentReviewed` for each record (W-23). WHO IRIS: OAI-PMH with a `from=` date (W-27; incremental harvest not tested). | The CDC API matched `topic=emergency preparedness` but returned 0 for `q=emergency`. |
| Catalog fields | Kiwix OPDS `updated` and `name` (W-9). | The file name holds `YYYY-MM` and sometimes a letter for a rebuild (`2026-12c`). Search summary: openZIM says programs must not depend on file names. Use `name` plus `updated`. |
| Page text hash | Any HTML page. Hash the main text, not the whole page. | HTTP headers do not work: ready.gov returned a `Last-Modified` equal to the time of the request (checked 2026-12-15, 12:36 AM Pacific). CDC pages return no `Last-Modified` or `ETag` (checked the same night). A plain `curl` request to a CDC page returned HTTP 200; a request with a browser user agent string returned HTTP 403. |
| Edition and printing numbers | IFRC guidelines, Hesperian books ("Updated twenty-second printing: March 2025", W-18). | Read by a person or a Claude task. |
| Item-level audit | Packages | Only a person or a Claude task can read the items. PE-3 shows the method. |

### 5.4 Who runs each check

| Runner | Does | Cost |
|---|---|---|
| Script (run from `just` or a cron job on the owner's Mac) | Reads sitemaps, the CDC API, the Kiwix catalog. Compares with REG-12. Writes a short change list. | About 1 to 2 days of agent time to build, and owner review (estimate). Runs at no cost after that. Breaks when a site changes its format. Cannot judge a license or a text change. |
| Scheduled Claude task (cloud, quarterly) | Runs FIND-4 and FIND-5, reads license pages again, scores new candidates, opens a change list for the owner. | Usage cost for each run (not estimated here). Results vary between runs, and some sites refuse its fetch tool (IFRC, American Red Cross, and a WHO IRIS record in this research). Needs a pushed branch to keep results. |
| The owner | Approves each status change to `approved-flash` or `approved-sd`, sends questions to publishers, decides ESD items. | About 1 to 2 hours a month (estimate). |

ESD-3b (decided 2026-12-15): the scheduled Claude task does all checks, the monthly ones included. No script is built. The owner still approves each status change.

## 6. Pilot (PIL-1 to PIL-6)

Scored 2026-12-15 from opened pages, with the rubric in section 4. Research agents opened the pages. Where an agent's tool gave a quote through a model, the key license lines for WHO, Hesperian and IFRC were checked again in the raw text (WHO page with `curl`; IFRC and Hesperian PDFs with `pdftotext`). PIL-3, PIL-4 and PIL-5 are rows that were "search summary" in GRP4 RQ-21.

| Criterion | PIL-1 ready.gov "Water" | PIL-2 CDC water emergency | PIL-3 WHO-ICRC "Basic Emergency Care" | PIL-4 Hesperian "New Where There Is No Doctor", First Aid chapter | PIL-5 IFRC first aid guidelines 2020 | PIL-6 Kiwix `zimgit-medicine_en` |
|---|---|---|---|---|---|---|
| Class | Publisher | Publisher | Publisher | Publisher | Publisher | Package |
| RUB-1 | 2 (US Department of Homeland Security site) | 2 ("Content Source: National Center for Environmental Health") | 2 (WHO and ICRC) | 2 (Hesperian Health Guides) | 3 (IFRC, "Coordinated by IFRC Global First Aid Reference Centre", a clinical working group) | 0 (author "Various") |
| RUB-2 | 0 | 0 | n.s. (only the landing page opened; the full record returned HTTP 403) | 2 ("vetted by professionals and tested by individuals in community settings") | 3 ("First aid topics were reviewed by the clinical working group", with reviewers "from high and low resource settings") | 0 |
| RUB-3 | n/a (practical steps) | n/a (practical steps) | n.s. (same) | 0 | 3 (2020 ILCOR review, CEBaP evidence summaries; recommendations graded strong, weak or good practice point) | 0 |
| RUB-4 | 1 ("Last Updated: 02/22/2021") | 2 ("Sept. 19, 2024") | 1 (published 30 October 2018) | 2 ("This page was updated:12 Oct 2026") | 1 (2020 edition; a 2025 edition exists, search summary) | 1 (catalog `updated` 2024-08-29; item dates not known) |
| RUB-5 | 3 (rule 4.1: by law; no ready.gov statement found; FEMA's statement names FEMA.gov only) | 2 (public domain with credit, no-endorsement and no-change conditions) | 1 (CC BY-NC-SA 3.0 IGO) | 0 ("contact Hesperian for written permission to use our materials in any digital format") | 1 ("Copies of all or part of this study may be made for non-commercial use") | 0 (no license in the catalog or the build recipe; PE-3 found books with all rights reserved in the zimgit set) |
| RUB-6 | 3 (rule 4.1) | 1 ("You may not change the substantive content of the materials", W-21, RT-5 S-9) | 2 (share-alike and a fixed disclaimer: "This adaptation was not created by WHO") | 0 (digital use needs permission) | 1 (not addressed) | 0 |
| RUB-7 | 3 (rule 4.1) | 1 (not addressed; the no-change condition may cover a translation, GRP4 RQ-21) | 2 (share-alike and "This translation was not created by the World Health Organization (WHO)") | 0 ("contact Hesperian for permission before beginning any translation") | 1 (not addressed) | 0 |
| RUB-8 | 3 (11 languages, GRP4 RQ-21) | 2 (fact sheet in English, Spanish, Vietnamese) | n.s. | 3 (chapter in 7 languages; the wiki lists 34) | 1 (English opened; others search summary) | 1 (English) |
| RUB-9 | 3 (HTML, one subject) | 3 (HTML, one subject) | 1 (PDF, 4.1 MB) | 2 (HTML chapter, needs trimming to one subject) | 1 (PDF, 476 pages, 4.43 MB) | 1 (ZIM, 70 MB, 369 media items) |
| RUB-10 | 3 | 3 (word-for-word copies; a shortened page waits on ESD-6) | 1 | 0 until permission | 1 | 0 |
| RUB-11 | 3 (sitemap `lastmod`) | 3 (API dates, sitemap); pages give no `Last-Modified` | 1 (publication date only) | 2 (date on each page) | 1 (edition year) | 3 (catalog `updated`) |
| Flash stop | None | STOP-3 for a shortened page, STOP-5 for a new translation | STOP-2 | STOP-1, STOP-3, STOP-5 | STOP-2, STOP-3, STOP-5 | STOP-1, STOP-3, STOP-4, STOP-5 |
| Status proposed | `scored`, flash candidate | `scored`, flash candidate for word-for-word copies | `watch` (scope: likely a course for health workers, not lay first aid; this review's judgment from the title) | `watch`, permission needed | `watch` (likely written for trainers and guideline writers, not lay readers; this review's judgment from the 476-page format) | `rejected` for both tiers until an item-level license audit |

Not scored:

| Source | Why |
|---|---|
| American Red Cross (GRP4 RQ-21 row) | Three pages failed: the terms page (HTTP 403), the guidelines terms page (TLS error), the Scientific Advisory Council page (HTTP 403) (W-20). Search summary: the 2024 first aid guidelines were written with the American Heart Association from ILCOR reviews (the abstract confirms this, W-30). No reuse terms were read. |
| US Army survival manual ATP 3-50.21 | No copy opened (an empty response and a truncated PDF). Search summary: "Approved for public release; distribution is unlimited." |

### 6.1 Where the rubric was hard to apply

| Problem | What was done |
|---|---|
| RUB-3 penalized practical pages that need no evidence review (PIL-1, PIL-2). | Added "n/a" for practical steps (4.3). |
| No license statement names ready.gov (PIL-1). | Scored on the law, with the gap in REG-17 (rule 4.1). Contractor status of ready.gov text is not known. |
| "No statement" first scored 3 for ready.gov and 1 for CDC and IFRC. | Rule 4.1 for US federal works; "not addressed" stays 1 for other publishers. |
| A package holds many works with one author field (PIL-6). | Rule 4.1: the package scores as its weakest item. |
| "Fit to the hub" depends on undecided items: SC-7 (format), the CDC change question, ESD-4. | RUB-10 is scored on today's facts and rescored when these change. |
| The best evidence (PIL-5) has the worst license fit. Strong evidence and an open license did not come together in any source read. | No change. This is a finding for SC-3 and SC-5, not a rubric flaw. |
| A score of 0 for "not stated" and a score of 0 for "forbidden" read the same on RUB-6 and RUB-7. | RUB-6 and RUB-7 put "not addressed" at 1, and "forbidden or permission needed" at 0. |

## 7. Project definition

### 7.1 Scope

- Sources of survival, first aid and emergency information in English, and in the languages RT-11 picks.
- Both classes: publishers and ready-made packages.
- Licenses, review statements, evidence statements, dates and change signals of each source.

### 7.2 Parts that run on a cycle

| Part | Cycle | Runner |
|---|---|---|
| Change check of registered sources | Monthly | Scheduled Claude task (ESD-3b) |
| Discovery (FIND-1, FIND-2) | Monthly | Scheduled Claude task (ESD-3b) |
| Discovery (FIND-3 to FIND-5), license page rechecks, scoring of new candidates | Quarterly | Scheduled Claude task |
| Guideline body check (FIND-6) | Yearly | Scheduled Claude task, then the owner |
| Status approvals | When a change list arrives | The owner |

### 7.3 Outputs

| Output | Use |
|---|---|
| The register (REG-1 to REG-18) | The record of every source and its score |
| A "Sources and licenses" page on the hub | RT-5 SC-4b. Built from REG rows with status `approved-flash` or `approved-sd` |
| A source list for each GAP-1 subject | Input to SC-3 |
| The evidence and review scores (RUB-1 to RUB-3) | Input to SC-5 |
| Questions sent to publishers, with answers | REG-17, and input to SC-3 |

### 7.4 First three months

| Month | Step |
|---|---|
| 1 | Decide ESD-1, ESD-2 and ESD-3. |
| 1 | Create the register with the six PIL rows and the two unscored rows. |
| 1 | Send the CDC question (does a shortened page count as a "substantive" change?) and the Hesperian request for digital use, if ESD-6 says yes. |
| 2 | Set up the monthly scheduled Claude task for ready.gov, CDC and the Kiwix catalog (ESD-3b). Run it once and compare with a manual check of three pages. |
| 2 | Run FIND-5 for the subjects in GAP-1, if GAP-1 is set; else for the two general placeholder subjects (water, shelter). "Meeting points" is household data (RT-5 FND-5). |
| 3 | Run the first quarterly Claude task. Score the new candidates. |
| 3 | Write the sources page for the hub from the register, as a placeholder until SC-3 is decided. |
| 3 | Review: is the monthly change list useful? Keep, cut or stop the program (ESD-1 again). |

### 7.5 What the program does not do

- It writes no new medical or first aid text. It selects sources only (RT-5 SC-5 options).
- It does not translate. Translation follows GRP4 RQ-23 and L10N-10.
- It does not decide SC-3 or SC-5. It gives evidence for them.
- It does not give legal advice. GAP-3 goes to ESD-5.
- It does not copy content into the repo. Content files are a separate step after SC-3.

## 8. Owner decisions (ESD-n)

Each decision stands alone. Each recommendation is a proposal.

### ESD-1: Run the program as ongoing work?

- **Decides:** if source work continues on a cycle, or stops after one survey.
- **Example:** in March, ready.gov changes its water page. With the program, the monthly script lists the change. Without it, the hub keeps the old text with no warning.
- **Result:** sets whether REG, the script and the scheduled task exist.
- **Cost:** about 10 to 15 owner hours in the first three months, then 1 to 2 hours a month (estimate).
- **Options:**
  - ESD-1a: Light program: the register, a monthly script, a quarterly Claude task (sections 5 and 7).
  - ESD-1b: A one-time survey for GAP-2, with no tracking.
  - ESD-1c: Stop. Keep the placeholders.
- **Recommendation:** ESD-1a, with the review in month 3. The pilot shows that terms differ a lot between sources, and dates on pages show that content changes.
- **Decided (owner, 2026-12-15):** ESD-1a, the light program. ESD-3b replaces its monthly script with a scheduled Claude task.

### ESD-2: Where does the register live?

- **Decides:** the file location of the register.
- **Example:** a register row says "Hesperian: permission needed for digital use".
- **Result:** sets who can read the register, and whether the build can read it.
- **Cost:** a public file publishes the project's scores of other organizations' terms. A git-ignored file is lost if the Mac is lost, and the build in CI cannot read it.
- **Options:**
  - ESD-2a: A file in this public repo, for example `content/sources/`.
  - ESD-2b: A git-ignored file (`local/` or `private/`).
  - ESD-2c: Elsewhere, for example a spreadsheet.
- **Recommendation:** ESD-2a. The register holds only public URLs and license facts, and the build can make the sources page from it. Write the scores in neutral words, as facts about terms.
- **Decided (owner, 2026-12-15):** a new repo dedicated to the source program, international in scope. This replaces ESD-2a. The repo name is open.

### ESD-3: Who runs each check?

- **Decides:** the runner for each part in 7.2.
- **Example:** the monthly change check runs as a script on the Mac, or as a scheduled Claude task.
- **Result:** sets build work now and usage cost later.
- **Cost:** see 5.4.
- **Options:**
  - ESD-3a: Script for monthly checks, scheduled Claude task each quarter, owner approvals (section 5.4).
  - ESD-3b: Scheduled Claude task for all checks.
  - ESD-3c: The owner checks by hand.
- **Recommendation:** ESD-3a. A script is repeatable and costs nothing per run. Claude reads license pages, where judgment is needed.
- **Decided (owner, 2026-12-15):** ESD-3b, a scheduled Claude task for all checks.

### ESD-4: Are non-commercial sources allowed?

- **Decides:** if text with a non-commercial license (WHO, IFRC) can go into either tier.
- **Example:** the hub copies a WHO page on safe water into the SD pack under CC BY-NC-SA 3.0 IGO.
- **Result:** opens or closes WHO and IFRC as sources.
- **Cost:** the code is MIT, so anyone can sell a product built from the repo. A non-commercial file inside it needs its own license notice and a build switch to leave it out. Share-alike makes the changed page carry the same license.
- **Options:**
  - ESD-4a: Never.
  - ESD-4b: SD pack only, never in the flash tier or the repo, with the license on each page.
  - ESD-4c: Both tiers, with a separate license notice.
- **Recommendation:** ESD-4b. The pack can stay out of the repo (RT-5 APR-2). Federal sources cover the flash tier today.

### ESD-5: Does GAP-3 (liability) need a lawyer before a medical source ships?

- **Decides:** if a lawyer reviews the project's position before the first medical or first aid page ships.
- **Example:** a "Severe bleeding" page copied from a federal source ships in a public release.
- **Result:** sets the gate between the source program and content that ships.
- **Cost:** a lawyer's fee (not estimated). Delay to medical pages.
- **Options:**
  - ESD-5a: A lawyer before the first medical page ships.
  - ESD-5b: A lawyer before the first public release that has medical pages. Medical pages can exist on a branch.
  - ESD-5c: No lawyer. A disclaimer only, as the CYD Survival Wiki does (RT-5 S-10).
- **Recommendation:** ESD-5b. This research opened no legal source on a publisher's liability for first aid text. One commercial case summary (W-32) says that "a publisher does not have a duty to act as a guarantor for the contents of all books that it publishes"; that is one case, read second hand. The program itself (a register of public sources) ships no medical text, so it can start before the lawyer.

### ESD-6: Ask publishers for answers?

- **Decides:** if the owner sends questions to publishers in the owner's name.
- **Example:** an email to CDC: does a shortened page count as a change of "substantive content"? A request to Hesperian for digital use.
- **Result:** turns open license points into answers in REG-17.
- **Cost:** owner time to send and follow up. Answers can take weeks or not come.
- **Options:**
  - ESD-6a: Ask CDC and Hesperian now.
  - ESD-6b: Ask CDC only, because CDC is a flash candidate.
  - ESD-6c: Ask no one. Copy CDC word for word only.
- **Recommendation:** ESD-6b. CDC decides how much of the flash tier can be shortened. Ask Hesperian if ESD-4 or the SD pack later needs it.

### ESD-7: Are ready-made packages in scope for use, or for tracking only?

- **Decides:** if ZIM packages can go on the SD card, or stay in the register as `watch`.
- **Example:** `ready.gov_en_all` (2026-10, about 2 GB, W-9) on the SD card, against the same pages from ready.gov through the register.
- **Result:** sets whether the program audits package items.
- **Cost:** an item-level license audit for each package (PE-3 shows this for 155 items). A ZIM reader or converter (RT-7, RT-5 SC-10).
- **Options:**
  - ESD-7a: Track only, until SC-10 is decided.
  - ESD-7b: Use packages whose items all pass rule 4.1.
  - ESD-7c: Use any package the catalog lists.
- **Recommendation:** ESD-7a. SC-10 recommends a later start, and PIL-6 shows the license risk.

## 9. Proposed `topics.md` row

For the owner to add:

| ID | Question | Decides | State |
|---|---|---|---|
| RT-16 | How does the project find, evaluate and track sources of survival, first aid and emergency information? | The source register, input to SC-3 and SC-5 | Research done 2026-12-15 (`RT-16-survival-source-program.md`). Rubric RUB-1 to RUB-11, register REG-1 to REG-18, pilot of six sources. Decided 2026-12-15: ESD-1a (the light program), ESD-2 (a new dedicated repo), ESD-3b (scheduled Claude task for all checks). Open: ESD-4 to ESD-7 wait for the owner. |

## 10. Sources (W-n)

All accessed 2026-12-15, Pacific time, by research agents (WebFetch, `curl`, the GitHub API) or by this session. "Raw" means the quoted text was read in the raw page or PDF, not through a model summary.

| ID | Source | Used for |
|---|---|---|
| W-1 | https://github.com/atiannicelli/restock (`docs/catalog.md`, issue #2) | PE-1 |
| W-2 | https://github.com/daharmattan1/survival-essentials (README, `CONVENTIONS.md`) | PE-2 |
| W-3 | https://github.com/elhajahmadj/offline-emergency-library (README, issue #122) | PE-3, the zimgit audit in PIL-6 |
| W-4 | https://github.com/bdkoeh/survivalRAG | PE-4 |
| W-5 | https://www.ilcor.org/uploads/Methodology-2025-COSTR.pdf; https://www.ilcor.org/about | PE-5, the review period, GRADE and PRISMA |
| W-6 | https://www.ilcor.org/uploads/FA-2025-COSTR-Full-Chapter.pdf; https://costr.ilcor.org/ | PE-5, continuous review, five-year reviews, copyright line |
| W-7 | https://mdwiki.org/wiki/WikiProjectMed:About; https://en.wikipedia.org/wiki/Wikipedia:Identifying_reliable_sources_(medicine) | Other efforts (MDWiki) |
| W-8 | https://github.com/Crosstalk-Solutions/project-nomad (`collections/`) | Other efforts, FIND-3 |
| W-9 | https://library.kiwix.org/catalog/v2/entries?tag=preppers&count=200; `?name=zimgit-medicine_en` | FIND-1, PIL-6, entry fields, no license field (27 entries and no "license" text, rechecked raw) |
| W-10 | https://download.kiwix.org/zim/other/; https://download.kiwix.org/zim/zimit/ | FIND-2, file names and sizes |
| W-11 | https://api.farm.openzim.org/v2/recipes/zimgit_en_medicine; https://github.com/openzim/zim-requests/issues/999; https://github.com/openzim/zim-requests/issues/669 | PIL-6 (build recipe, no license) |
| W-12 | https://github.com/iiab/iiab-admin-console/blob/master/docs/5.Content.md; https://raw.githubusercontent.com/iiab-share/iiab-content/main/catalogs/iiab-module-cat.json | Other efforts, FIND-3 |
| W-13 | https://rachel.worldpossible.org/cgi/json_api_v2.pl; https://rachel.worldpossible.org/content | Other efforts, FIND-3 |
| W-14 | https://www.who.int/about/policies/publishing/copyright | PIL-3 license, adaptation and translation terms (raw) |
| W-15 | https://www.who.int/publications/i/item/9789241513081 | PIL-3 author, date, license line, format |
| W-16 | https://hesperian.org/?p=37720 | PIL-4 open copyright policy, digital use, translation |
| W-17 | https://en.hesperian.org/hhg/New_Where_There_Is_No_Doctor:Chapter_3:_First_Aid; https://en.hesperian.org/ | PIL-4 date, languages, review statement |
| W-18 | https://hesperian.org/wp-content/uploads/pdf/en_wtnd_2025/en_wtnd_2025_fm.pdf | Front matter of the classic "Where There Is No Doctor" (2025 printing): the printing number and the digital-use line (raw). PIL-4 scores the "New" edition on the wiki; this file shows Hesperian's terms, with W-16. |
| W-19 | https://www.ifrc.org/sites/default/files/2022-02/EN_GFARC_GUIDELINES_2020.pdf | PIL-5 all rows (raw for the reuse line and the method lines) |
| W-20 | https://www.redcross.org/terms-of-use.html; https://guidelines.redcross.org/terms-of-use; https://www.redcross.org/take-a-class/scientific-advisory-council | American Red Cross: failed (HTTP 403, TLS error, HTTP 403) |
| W-21 | https://www.cdc.gov/other/agencymaterials.html | PIL-2 license conditions. The quoted sentence matches RT-5 S-9 and GRP4 RQ-21. |
| W-22 | https://www.cdc.gov/water-emergency/about/index.html | PIL-2 author, date, languages |
| W-23 | https://tools.cdc.gov/syndication/; https://tools.cdc.gov/api/v2/resources/media | 5.3 API dates; syndication terms |
| W-24 | https://www.cdc.gov/robots.txt; https://www.cdc.gov/wcms-auto-sitemap-index.xml | 5.3 CDC sitemaps |
| W-25 | https://www.ready.gov/water | PIL-1 date, author |
| W-26 | https://www.ready.gov/sitemap.xml; HTTP headers of https://www.ready.gov/water | 5.3 sitemap, headers |
| W-27 | https://iris.who.int/server/oai/request?verb=Identify; https://iris.who.int/server/opensearch/search?query=first%20aid&format=rss | 5.3 WHO change signals |
| W-28 | https://www.cdc.gov/acip-grade-handbook/hcp/chapter-7-grade-criteria-determining-certainty-of-evidence/ | GRADE certainty levels, a model for RUB-3 |
| W-29 | https://medlineplus.gov/webeval/EvaluatingInternetHealthInformationChecklist.pdf | Criteria model for RUB-1, RUB-2, RUB-4 ("Do experts review the information that goes on the site?", "Is it up-to-date?") |
| W-30 | Europe PMC record for doi 10.1161/CIR.0000000000001281 (2024 AHA and American Red Cross first aid guidelines) | FIND-6; ILCOR as the evidence base |
| W-31 | https://www.erc.edu/science-research/guidelines/guidelines-2025/guidelines-2025-english | FIND-6; ERC method and copyright line |
| W-32 | https://www.casebriefs.com/blog/law/torts/torts-keyed-to-epstein/misrepresentation/winter-v-g-p-putnams-sons/amp/ | ESD-5 (a commercial case summary, not the opinion) |
| W-33 | GitHub search API (`gh search repos --topic prepping`, `--topic survival`); https://github.com/alx-xlx/awesome-survival | FIND-4 and its filter note |
