# RT-20: Display firmware render and touch baseline

Status: board runs done 2026-12-16, on the display board (Elecrow CrowPanel Advanced 7", board V1.2, 1024x600, ESP32-P4 at chip revision v1.3). This is a baseline, not a tuning: the owner's answer to Q-R1 (the stop line for the frame rate) was to record it and take only settings-level gains.

## Question

How fast does the base firmware draw a scrolling text, with a bitmap font and with a TrueType font? Where does the frame time go? How fast does a drag start? What does the text cost in memory?

## Short answer

- A fast scroll of a long text takes 44.8 ms a frame with the bitmap font (21 frames a second) and 68.5 ms with a TrueType font (14 frames a second).
- Kerning is most of the difference. Without kerning, the TrueType frame takes 48.5 ms.
- Drawing the letters takes 37 of the 45 ms. The copy to the panel takes 2 ms. Bidirectional text support takes 3 ms.
- LVGL needs about 6 s to lay out 196 KB of TrueType text before the first draw, and about 3 s without kerning. Done in one step, that work ran past the 5 s watchdog and reset the board.
- A drag starts to scroll 24 to 36 ms after the finger's first move, on average. A shorter touch read period gave no clear gain. The period stays at 33 ms.
- A larger draw buffer gains about 3.3 ms a frame. That is below the 5 ms the owner set for Q-R2 (draw buffer size). The buffer stays at 100 lines.
- Each TrueType font in use costs internal RAM for its caches. With every page shown, 180 KB of internal RAM is free with the default font set and 161 KB with every script.
- No setting changed. The work added a test page, a scripted drag, timers and memory lines.

Nobody touched the screen in these runs. The finger drag on the TrueType page is on the owner's list.

## What ran

The test is the frame time run of the cargo feature `frame-test`: 3 s after start the demo shows a page, and 1 s later it scrolls the page's text for 5 s, 6 px every 10 ms. The firmware then logs `perf: autoscroll done` with the frame count and the render times. The render time (`render_avg_ms`) is the figure to read. The frame rate is capped at 30 by LVGL's 33 ms refresh period.

The text is the Read page's: 196 KB in 100 paragraphs, in a box of 984 by 440 pixels without theme styles. The Read page draws it with a bitmap font (Montserrat, 24 px). The new TrueType page draws the same text in the font set's first font (Noto Sans through Tiny TTF, 24 px), with the set's other fonts as fallbacks, kerning on, and a cache of 128 glyphs for each font. The two pages share the code that builds the box, so they differ in the font only. The two fonts do not have the same letter widths, so the line breaks differ.

The build setting `P4_FRAME_RUN` picks the run:

| Value | Run |
|---|---|
| `read` (the default) | The scroll on the Read page |
| `ttf` | The scroll on the TrueType page |
| `ttf-mixed` | The same, with one line in another script after each group of sentences: each script line of the Scripts page that the font set carries, in turn |
| `pages` | Each page shown once, for the memory figures |
| `read-drag`, `ttf-drag` | The page, then a scripted drag (see "The start of a drag") |

Each figure below is from three runs of one image, unless its row or note gives another count, and the first boot after a flash is left out. The three runs of an image agree within 0.1 ms. Logs: `local/display-fw-2-3-4/s4/` (not in git).

## Bitmap and TrueType

| Run | Render time, average | Longest | Frames in 5 s | Flush calls and time |
|---|---|---|---|---|
| Before this work (stage 3's code), Read page | 44.8 ms | 48.9 ms | 108 | 541, 233 ms |
| After this work, Read page | 44.8 ms | 49.4 ms | 107 | 531, 228 ms |
| TrueType page | 68.5 ms | 78.7 ms | 71 | 355, 152 ms |
| TrueType page, mixed scripts (Hebrew and emoji lines) | 69.3 ms | 81.2 ms | 70 | 350, 151 ms |
| TrueType page, mixed scripts, font set with every script | 73.8 ms | 88.7 ms | 66 | 330, 142 ms |

- The TrueType frame got slower during each run: 60.8, 67.1, 72.9 and 76.5 ms in the four full seconds of one run. The bitmap frame stays level, and so does the run without kerning. A larger kerning cache does not change it (see "Trial K").
- The mixed-scripts run with every script adds Arabic, Devanagari and Chinese lines. It was run once, not three times.

### The first show of the TrueType page

LVGL lays a label's text out before it draws it: it measures each letter to find the line breaks and the height.

| | Read page (bitmap) | TrueType page | TrueType, kerning off |
|---|---|---|---|
| Layout of the 196 KB text | About 2.2 s, inside the first frame of the boot | About 6.1 s | About 3.2 s |
| For each paragraph (about 1.7 KB) | About 22 ms | About 61 ms | About 32 ms |

- The Read page's figure is a difference: the first frame of the boot takes 2571 ms with 100 paragraphs and 585 ms with 8, so 92 paragraphs take 1986 ms.
- The TrueType page is built when it is first shown. The first version gave LVGL all 100 paragraphs in one step. The layout then ran for more than 5 s with no pass of the main loop, and the base's watchdog reset the board. The page now adds two paragraphs in each step of an LVGL timer, and the main loop runs between the steps.
- Built in steps while on show, the page is complete 8.9 s after the request: 8751 ms inside 49 refreshes, of which 2693 ms is drawing the part on the screen again after each step. Built while another page is on show, it takes 6.3 s (`pages` run: 6162 ms in refreshes, 150 ms of it drawing).

## Where the frame time goes

LVGL's own profiler cannot give the split, and timers inside LVGL would be a library patch. So the split comes from builds that each differ in one thing. None of them is committed; each one's edit is saved as a patch beside its logs.

| Difference build | Read page | TrueType page | What it shows | What it cannot show |
|---|---|---|---|---|
| None (the baseline) | 44.6 to 44.8 ms | 68.5 ms | | |
| The same page height with no letters (17 empty lines in each paragraph) | 7.2 ms | Not run | Everything but the letters costs 7.2 ms: the box, the scroll bar, the copy to the panel, LVGL's own work for each frame | Which part of the letter work costs most: finding the line breaks, reading each glyph, or blending it |
| Bidirectional text off (`LV_USE_BIDI 0`) | 41.8 ms | 65.7 ms | The bidi work costs 2.8 ms a frame on a text with no right-to-left letters | The cost on a text that has them |
| One paragraph of 196 KB (one label) | 45.6 ms, longest 52.2 | Not run | The count of labels does not matter: one long label is 1.0 ms slower than 100 short ones | |
| A short page (8 paragraphs) | 43.4 ms | 66.8 ms | The length of the text costs 1.2 to 1.7 ms a frame. The time goes to what is on the screen | |
| Kerning off | Does not apply | 48.5 ms, longest 54.8 | Kerning costs 20.0 ms a frame. Without it, the TrueType font costs 3.9 ms more than the bitmap font | Which part of the kerning work costs it. A larger kerning cache does not win it back (see "Trial K") |

The firmware's own timers (in the `frame-test` build) add figures for the Read page's run:

| Timer | In the 5 s run | For each frame |
|---|---|---|
| The flush callback (the copy to the panel, DMA2D) | 228 to 233 ms in 531 to 541 calls | 2.1 ms, in 5 calls of 0.43 ms |
| LVGL's handler, all of it | 4817 to 4839 ms in 110 calls | The loop is inside LVGL 97 % of the time |
| The touch input read | 4.0 ms in 106 reads | 0.04 ms |

The split of the bitmap frame, from these figures:

| Part | Time | Source |
|---|---|---|
| The letters | About 37.4 ms | Baseline less the build with no letters |
| Of that: bidi work | 2.8 ms | The bidi-off build |
| Of that: the text beyond the screen | About 1.2 ms | The short page |
| The copy to the panel | 2.1 ms | The flush timer |
| The box, the scroll bar and the rest | About 5.1 ms | The build with no letters, less the flush |

Without letters the board draws 148 frames in 5 s, which is the 30 a second that the refresh period allows.

## Two settings

### RN-2 (draw buffer line count)

LVGL draws a frame in chunks of the draw buffer's height, and each chunk walks the text again. The scrolled box is 440 lines high.

| Lines | Buffer | Chunks for the box | Render time | Free internal RAM after the run |
|---|---|---|---|---|
| 88 | 176 KB | 5 | 45.0 ms | 294 KB |
| 100 (today) | 200 KB | 5 | 44.8 ms | 270 KB |
| 110 | 220 KB | 4 | 41.4 ms | 250 KB |
| 120 | 240 KB | 4 | 41.3 ms | 230 KB |

- One chunk fewer gains 3.2 to 3.4 ms a frame: the 100-line figure was 44.6 ms and 44.8 ms in two images. The owner's answer to Q-R2 (draw buffer size) allows a buffer above 200 KB only for a gain of 5 ms or more. Not kept.
- Three chunks need 147 lines (294 KB), which is over the 290 KB of Q-R2 (draw buffer size).
- 88 lines free 24 KB for 0.2 to 0.4 ms a frame. That count fits this demo's box of 440 lines and no other. Not kept.
- The setting stays a build variable (`P4_DRAW_LINES`). A reader view can choose a text area whose height is a multiple of the buffer's line count.

### TC-1 (touch read period)

LVGL reads the touch input from a timer, every 33 ms by default. The new build setting `P4_TOUCH_READ_MS` changes the period.

The test is a scripted drag in the `frame-test` build. It stands in for the touch controller: the finger goes down, rests for 100 ms, then moves up 8 px every 16 ms for about 1 s, ten times in a boot. Everything after the read is the code a finger uses. The figure is the time from the finger's first move to LVGL's first scroll step. The drawn frame follows one render time later.

| Read period | First move to first scroll step: average of 10 drags, two boots | Range | Render time during the drags |
|---|---|---|---|
| 33 ms (today), Read page | 29.0 and 30.8 ms | 16.6 to 49.6 ms | 44.8 ms |
| 16 ms, Read page | 22.3 and 24.2 ms | 16.7 to 32.7 ms | 44.3 to 44.4 ms |
| 10 ms, Read page | 21.5 and 19.9 ms | 17.6 to 27.6 ms | 44.3 to 44.4 ms |
| 33 ms, TrueType page (earlier run, see below) | 36.4 and 33.4 ms | 19.6 to 48.6 ms | 66.6 to 66.7 ms |

- LVGL needs a move of 10 px before it scrolls, which is the script's second step, 16 ms after the first move. So 16 ms of each figure is the script.
- A shorter period lowers the worst case by 17 to 22 ms and the average by 5 to 11 ms. The render time during the drags does not rise.
- The period is not kept shorter. One frame takes 45 ms, and LVGL reads the input once between two frames whatever the period. With no finger on the screen, a shorter period wakes the main loop two or three times as often, which works against the idle savings of RT-17 (display board power). The owner can decide after a finger drag.
- The simulator's scripted drag (`--drag-test`) runs the same UI: press to scroll begin 117 ms, of which 100 ms is its script's rest, and the slowest LVGL handler call 41 ms. It proves the drag path, not board timing.
- The script puts the finger down every 1373 ms, which spreads the ten drags of a boot over the read timer's cycle at 10, 16 and 33 ms. The three Read page rows are from that script. The TrueType row is from an earlier script with a period of 1370 ms: its drags fell in two bands of the 33 ms cycle, so its two boots can differ for that reason alone. In that earlier script the two Read page boots at 33 ms differed by 13 ms; they differ by 2 ms now.
- The stand-in skips the touch controller, its interrupt line and the I2C read. The read itself takes 0.04 ms in the timer above, so the I2C time is not in these figures.

## Memory

Free internal RAM at fixed points (`mem:` lines; the `pages` run shows each page once). PSRAM stays at 31.4 MB free in every run but the mixed-scripts ones, where the emoji glyphs take about 0.2 MB.

| Point | Default font set (Latin, Hebrew, emoji) | Every script |
|---|---|---|
| After board init | 531 KB | 531 KB |
| After the fonts are checked (the 200 KB draw buffer is allocated by then) | 325 KB | 325 KB |
| After the UI is built | 284 KB | 281 KB |
| After the Read page's first show | 270 KB | 263 KB |
| After the Scripts page's first show | 241 KB | 223 KB |
| After the TrueType page's first show | 180 KB | 161 KB |
| After the TrueType scroll (`ttf` run: the Read and Scripts pages were not shown) | 208 KB | Not run |
| After the mixed-scripts TrueType scroll | 184 KB, lowest 177 KB | 175 KB, lowest 161 KB |
| Every page shown and both radios up (radio test build, R1-3, memory with everything on; RT-3 section 8) | 68 KB, lowest 66 KB, largest block 31 KB | 49 KB, lowest 42 KB, largest block 31 KB |

- The largest free block of internal RAM is 180 KB after the UI is built and 90 to 110 KB with every page shown.
- MM-3 (Tiny TTF caches): the TrueType page costs about 61 KB of internal RAM (its three fonts at 24 px and 100 labels), and the Scripts page 29 KB with the default set and 40 KB with every script. Tiny TTF bounds its caches by count, not by bytes: 128 glyph entries and 128 glyph bitmaps for each font (the last argument of `lv_tiny_ttf_create_data_ex`), and 256 kerning pairs (`LV_TINY_TTF_CACHE_KERNING_CNT`). An app bounds the cost by the count it asks for and by the number of fonts it creates: each size of each script is one font.
- The firmware now logs `mem: after the fonts`, and for each page but the first `perf: page NAME first show` and `mem: after the first show of NAME`. Logged before the first frame, the line at boot cost about 10 ms (first frame 2573 to 2576 ms, against 2565 ms before). The firmware now takes the figures at that point and logs the line after the first frame. The normal build then draws its first frame after 2562 to 2568 ms.

## Checks against the baseline

| Figure | Before (stage 3's final code) | After |
|---|---|---|
| Render time, Read page | 44.8 ms | 44.8 ms |
| Flush time for each call | 0.431 ms | 0.429 to 0.431 ms |
| First frame, normal build | 2565 ms | 2562 to 2568 ms (three boots, with the memory line logged after the first frame) |
| Power test: link self-test | 9 of 9 | 9 of 9 |
| Power test: the ten wake times of the earlier states | 181, 50, 50, 171, 176, 176, 218, 231, 178, 216 ms | 183, 52, 53, 173, 178, 178, 220, 233, 180, 218 ms |
| Power test: idle screen off, idle low, low with the radio chip on | 172, 213, 210 ms | 174, 215, 213 ms |
| Power test: the low state | 27 sleeps, 0 refused | 27 sleeps, 0 refused |
| Deep sleep wake to a drawn screen | 3324 ms (3379 and 3381 ms in two earlier runs) | 3384 ms |
| Simulator screenshots of the three pages, normal build | | Byte-equal to stage 2's |

A second power test run, on an image with the review fixes of the frame test code (`local/display-fw-2-3-4/bd/bd3-ptest.log`, 2026-12-16, image 1,139,408 bytes), matches that run within 1 ms on every wake line, and its deep sleep wake is 4 ms slower: self-test 9 of 9; the ten wake times 183, 52, 52, 173, 178, 178, 220, 233, 181, 218 ms; idle screen off 174 ms, idle low 215 ms, low with the radio chip on 213 ms; 27 sleeps, 0 refused; deep sleep wake to a drawn screen 3388 ms.

Each wake of the power test is 2 to 3 ms slower, inside the 3 ms limit. The redraw part of each line grew by the same 2 to 3 ms. A likely cause: the power test build includes the frame test, and its screen now has a fourth page button to draw. The normal build has three buttons, and its wake times were not measured again.

## Trial K: a larger kerning cache (2026-12-16)

R1-4 (two cheap text speed trials), trial K. The setting is `LV_TINY_TTF_CACHE_KERNING_CNT` in `lv_conf.h`, the count of letter pairs that each TrueType font keeps. Each run is the `ttf` run of the `frame-test` build, three boots after the flash boot. Logs: `local/p4-hub-stage-1/r14/` (not in git).

| Kerning pairs | Render time, average | Longest | Frames in 5 s | Layout of the page | Internal free after the TrueType first show and after the scroll (`ttf` run) | The four full seconds of the scroll |
|---|---|---|---|---|---|---|
| 256 (today; baseline on this branch, `base-ttf`) | 68.3 ms | 78.4 to 78.6 ms | 71 | 8745 ms in refreshes, 2688 ms of it drawing | 208 KB | 60.6, 67.0, 72.8, 76.3 ms |
| 1024 (`k1024`) | 68.3 ms | 78.4 to 78.5 ms | 71 | 8745 ms, 2688 ms | 208 KB | 60.6, 67.0, 72.8, 76.3 ms |
| 4096 (`k4096`) | 68.0 ms | 78.1 to 78.2 ms | 72 | 8700 ms, 2670 ms | 208 KB | 60.3, 66.6, 72.4, 75.9 ms |

The Read page's baseline on this branch (`base-read`): 44.5 ms, longest 49.0 to 49.1 ms, 108 frames.

- The new count reached the build: the compiled Tiny TTF code passes 1024, and then 4096, to the cache's create call.
- The test text has 264 distinct letter pairs (counted on the Mac), so 256 already holds nearly all of them. Free internal RAM did not move, which fits: LVGL's memory comes from the internal RAM that the `mem:` lines count, and each cache entry is allocated when it is first used. The cache size is not what slows the frame.
- Kept: 256. The gain is 0.3 ms at most, far from the 5 ms the owner set for Q-R2 (draw buffer size).
- Trial D (a second LVGL draw unit, RN-5, the second core is idle while LVGL draws) is not part of stage 1 of the P4 hub roadmap. The owner moved it to the later render tuning goal on 2026-12-16.

## What this means for a reader view

- **The budget.** The refresh period is 33 ms. A full text area of 984 by 440 px in 24 px letters costs 45 ms with a bitmap font, so a fast scroll runs at about 21 frames a second. Everything but the letters costs 7 ms.
- **The letters cost the most.** They are 84 % of the bitmap frame. A view is faster when it draws fewer letters for each frame: a smaller text area, larger letters, or a scroll that moves less of the screen. The length of the whole text costs almost nothing.
- **TrueType is close to the bitmap font without kerning, and far from it with kerning.** The TrueType frame takes 48.5 ms without kerning, 3.9 ms more than the bitmap font, and 68.5 ms with it. A reader view should start without kerning. A larger kerning cache does not help (see "Trial K").
- **Lay the text out in parts.** A 196 KB text takes 3 to 6 s to lay out with a TrueType font. A view that gives LVGL the whole text at once blocks the screen for that time, and past 5 s the watchdog resets the board. A view should add text in steps, or only the part near the screen.
- **One label or many makes little difference.** One long label is 1.0 ms slower than 100 short ones. Paragraph labels are fine.
- **The draw buffer.** Each chunk costs about 3 ms. A text area whose height is a multiple of the buffer's lines wastes none.
- **Bidi costs 2.8 ms a frame** on text with no right-to-left letters. It must stay on for Hebrew and Arabic. A skip for lines without such letters belongs in LVGL.
- **Memory.** Each font size of each script is a font with its own caches. Three fonts at one size cost about 60 KB of internal RAM. With every page of the demo shown and every script loaded, 161 KB is free and the largest block is 90 KB.

## What stays open

- OPEN-1: the TrueType frame gets slower during a scroll (61 to 77 ms in 5 s). The size of the kerning cache is not the cause: at 1024 and 4096 pairs the slowdown is the same (see "Trial K"). The run without kerning is level, so the cost is still in the kerning work, likely the lookup of each pair. Timers inside Tiny TTF would show it (a library patch, so a later goal).
- OPEN-2: which part of the letter work costs most (line breaks, glyph lookup, blending). It needs timers inside LVGL.
- OPEN-3: a finger drag on the TrueType page. The scripted drag does not show how the scroll feels at 14 frames a second.
- OPEN-4: the touch read period with a finger, and the wake count of the idle loop at each period.
- OPEN-5: the wake times of a normal build after this work. Only the power test build ran.
- OPEN-6: two runs on the board that the 1373 ms drag period and the review fixes of the frame test code still lack. The TrueType row of the touch read table is from the earlier script. A frame run without a font file should stop with an error line: no board run has shown it. The other fixes ran on the board: in the `pages` run the `mem: after every page` line comes after the TrueType page's first show (180 KB free, as in the table above), and the `ttf` run gives 68.3 ms a frame and 71 frames in each of three boots.

The tuning items that this run left out (compiler and cache trials, a second draw unit, direct mode, an async flush) are in the owner's list for a later goal.
