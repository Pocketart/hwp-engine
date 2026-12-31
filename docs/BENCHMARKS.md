# Speed compared with rhwp and HWP for Mac

This page compares three programs on one Mac: rhwp, this fork, and Hancom Office HWP for Mac. All times are medians in
milliseconds, and a smaller number is better. `A → B` means rhwp → this fork. A bold number is more than 5 % faster.
The numbers are targets for later work too, so the page also shows the cases that are slow, that fail or that are not supported.

For the changes that made this fork faster, see [FORK.md](../FORK.md#speed).

## Test conditions

| | |
| --- | --- |
| Date | 31 December 2026 |
| Computer | Apple M2 Max, 32 GB, macOS 27.3.1 |
| HWP | Hancom Office HWP for Mac 12.30.0, started again before each of 3 rounds. The window has 1510 × 984 points |
| rhwp | `915ddb6e8aebd2ff147a14e280b38646f4939141` |
| This fork | `69396ef40b` |
| Builds | WebAssembly packages for release. rhwp uses Rust 1.93.1, and this fork uses Rust 1.101.0 |
| Browser | Google Chrome 159.0.8154.113, without a window |

- The two versions of the engine take turns, so a slower moment of the computer reaches both.
- All charts have a logarithmic scale with labels: the same distance is always the same factor. In "2.8x faster", the scale starts at rhwp (1x). The
  bars of the times make large differences look smaller than they are, so read the numbers beside them.
- Programs of the desktop stayed open. No build and no test ran.
- [docs/BUILDING.md](BUILDING.md#measure) has the commands. `measure/results` has all single results. A script writes the
  tables and charts of this page from them.

## 1. Common edits in the three programs

The place is near the middle of the document, on the same page in all three programs: page 11, 16, 87, 146 and 58. The table steps use the
next table of more than one row, and in HWP the table before the place. After each edit all pages are correct and the page with the edit is painted.

**HWP was measured in another way, so only large differences mean something:**

- The engines ran in a browser. The time is from the start of the edit to the painted page. There is no editor around them.
- For HWP it is the processor time of the full program. It includes its window and its toolbar. HWP can draw several letters together, and
  it can do work of the pages later.
- "Save" in HWP also writes the file. The engines make the file in memory.
- "A new table" in HWP includes the work to close its dialog, but not to open it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-exam-faster-dark.svg">
  <img src="charts/program-exam-faster-light.svg" alt="How many times faster than rhwp this fork is in the Korean exam" width="100%">
</picture>

<!-- table program-exam -->
| Korean exam, 20 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 405 | 302 | 473 |
| A letter | 28 | 18 | 11 |
| A new paragraph | 27 | 17 | 14 |
| Undo the new paragraph | 26 | 17 | 23 |
| Bold, 3 letters | 44 | 17 | 14 |
| Paste about two pages | 39 | 21 | 38 |
| Undo the paste | 61 | 17 | 45 |
| A letter in a table | 27 | 17 | 12 |
| Bold in a table, 3 letters | 43 | 17 | 16 |
| Underline in a table, 3 letters | 43 | 17 | 15 |
| Larger letters in a table, 3 letters | 42 | 16 | 23 |
| A new row | 39 | 13 | 32 |
| Delete the row | 39 | 13 | 29 |
| A new table, 8 × 4 | 40 | 14 | 124 |
| Undo the new table | 57 | 13 | 103 |
| Save as HWP | 18 | 10 | 791 |
| Save as HWPX | 423 | 22 | – |
| Draw all pages as SVG | 1,446 | 839 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-water-faster-dark.svg">
  <img src="charts/program-water-faster-light.svg" alt="How many times faster than rhwp this fork is in the K-water request" width="100%">
</picture>

<!-- table program-water -->
| K-water request, 27 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 125 | 107 | 384 |
| A letter | 8.6 | 7.2 | 11 |
| A new paragraph | 17 | 7.4 | 13 |
| Undo the new paragraph | 20 | 9.9 | 21 |
| Bold, 3 letters | 37 | 10 | 13 |
| Paste about two pages | 21 | 13 | 51 |
| Undo the paste | 37 | 15 | 38 |
| A letter in a table | 26 | 9.3 | 12 |
| Bold in a table, 3 letters | 39 | 12 | 16 |
| Underline in a table, 3 letters | 39 | 12 | 16 |
| Larger letters in a table, 3 letters | 40 | 13 | 25 |
| A new row | 43 | 12 | 31 |
| Delete the row | 43 | 12 | 28 |
| A new table, 8 × 4 | 35 | 7.2 | 114 |
| Undo the new table | 38 | 9.8 | 94 |
| Save as HWP | 11 | 8.0 | 324 |
| Save as HWPX | 87 | 17 | – |
| Draw all pages as SVG | 336 | 238 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-taxi-faster-dark.svg">
  <img src="charts/program-taxi-faster-light.svg" alt="How many times faster than rhwp this fork is in the taxi report" width="100%">
</picture>

<!-- table program-taxi -->
| Taxi report, 173 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 402 | 293 | 633 |
| A letter | 34 | 4.2 | 12 |
| A new paragraph | 46 | 15 | 14 |
| Undo the new paragraph | 46 | 15 | 23 |
| Bold, 3 letters | 150 | 14 | 14 |
| Paste about two pages | 48 | 34 | 53 |
| Undo the paste | 143 | 49 | 46 |
| A letter in a table | 39 | 7.2 | 12 |
| Bold in a table, 3 letters | 153 | 17 | 16 |
| Underline in a table, 3 letters | 153 | 17 | 16 |
| Larger letters in a table, 3 letters | 155 | 19 | 26 |
| A new row | 151 | 16 | 34 |
| Delete the row | 151 | 16 | 31 |
| A new table, 8 × 4 | 148 | 13 | 124 |
| Undo the new table | 152 | 13 | 123 |
| Save as HWP | 43 | 37 | 771 |
| Save as HWPX | 310 | 97 | – |
| Draw all pages as SVG | 1,628 | 1,267 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-waste-faster-dark.svg">
  <img src="charts/program-waste-faster-light.svg" alt="How many times faster than rhwp this fork is in the waste plan" width="100%">
</picture>

<!-- table program-waste -->
| Waste plan, 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 403 | 285 | 749 |
| A letter | 51 | 24 | 11 |
| A new paragraph | 55 | 24 | 14 |
| Undo the new paragraph | 55 | 24 | 26 |
| Bold, 3 letters | 180 | 24 | 16 |
| Paste about two pages | 59 | 49 | 53 |
| Undo the paste | 183 | 65 | 48 |
| A letter in a table | 51 | 5.9 | 13 |
| Bold in a table, 3 letters | 180 | 23 | 15 |
| Underline in a table, 3 letters | 181 | 22 | 15 |
| Larger letters in a table, 3 letters | 182 | 22 | 25 |
| A new row | 180 | 21 | 34 |
| Delete the row | 179 | 20 | 29 |
| A new table, 8 × 4 | 181 | 21 | 124 |
| Undo the new table | 190 | 22 | 114 |
| Save as HWP | 62 | 53 | 1,395 |
| Save as HWPX | 484 | 168 | – |
| Draw all pages as SVG | 2,467 | 1,834 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-giant-faster-dark.svg">
  <img src="charts/program-giant-faster-light.svg" alt="How many times faster than rhwp this fork is in the giant table" width="100%">
</picture>

<!-- table program-giant -->
| One giant table, 115 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 712 | 391 | 543 |
| A letter | 256 | 6.1 | 20 |
| A new paragraph | 256 | 70 | 27 |
| Undo the new paragraph | 254 | 71 | 93 |
| Bold, 3 letters | 255 | 70 | 27 |
| Paste about two pages | 267 | 70 | 115 |
| Undo the paste | 249 | 68 | 105 |
| Save as HWP | 84 | 32 | 124 |
| Save as HWPX | 92 | 41 | – |
| Draw all pages as SVG | 818 | 558 | – |
<!-- end -->

**What it shows.**

- This fork is faster than rhwp in every row.
- It is faster than HWP when it opens or saves a document, and when it changes a table. In the waste plan, a new table is about 6 times
  faster, a letter in a table 2 times and a new row 1.6 times.
- HWP is faster for a letter, a new paragraph and bold letters on this page of the waste plan, and for the last two in the giant table. These
  are the next targets.
- The first paste after a format measures all tables again: 49 ms in the waste plan.

**The time of a letter depends on its place.** If the letter moves no line, this fork keeps all pages. It makes the pages of the section again
if a line moves, or if the paragraph has an object or a page break. The line on page 146 of the waste plan has a page break. This table has the
first plain text on 40 pages from the start to the end of each document, or on all pages of a shorter one:

<!-- table letters -->
| A letter on many pages | Median | 90 % take less than | Slowest | Pages with more than 16.7 ms |
| --- | ---: | ---: | ---: | ---: |
| Korean exam, 20 pages | 26 → **19** | 56 → **48** | 170 → **157** | 18 of 20 → 14 of 20 |
| K-water request, 27 pages | 17 → **6.8** | 22 → **10** | 29 → **15** | 12 of 24 → 0 of 24 |
| Taxi report, 173 pages | 36 → **6.6** | 40 → **19** | 41 → **20** | 25 of 27 → 6 of 29 |
| Waste plan, 252 pages | 16 → **6.1** | 53 → **26** | 57 → **29** | 15 of 34 → 5 of 33 |
<!-- end -->

## 2. One edit in the editor

An editor shows the changed line first and breaks the pages after it. "Visible" is the time until the new letter is on the screen. "With all
pages" is the time until all page breaks are correct too.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/speed-waste-faster-dark.svg">
  <img src="charts/speed-waste-faster-light.svg" alt="How many times faster than rhwp this fork shows an edit in the waste plan" width="100%">
</picture>

<!-- table speed -->
| ms | Exam paper, two columns, 20 pages | Analysis with long tables, 82 pages | Waste plan, 252 pages |
| --- | ---: | ---: | ---: |
| Open the document | 80 → **48** | 168 → **88** | 327 → **208** |
| Open it and show page 1 | 139 → **101** | 184 → **105** | 336 → **215** |
| A letter in plain text, visible | 17 → **16** | 1.2 → **1.0** | 6.2 → 6.4 |
| A letter in plain text, with all pages | 27 → **18** | 47 → **19** | 50 → **6.4** |
| A letter in a long table, visible | 22 → 21 | 7.7 → **6.3** | 9.8 → **8.4** |
| A letter in a long table, with all pages | 27 → **21** | 59 → **6.3** | 54 → **25** |
| A letter in a table in a table, visible | 52 → **44** | 52 → **3.9** | – |
| A letter in a table in a table, with all pages | 53 → **46** | 52 → **3.9** | – |
| A new row in a table | 17 → **8.6** | 149 → **23** | 176 → **25** |
| Paint a page | 11 → 11 | 0.6 → **0.5** | 3.3 → 3.4 |
| Paint one line of a page | 3.8 → 3.7 | 0.1 → 0.1 | 2.2 → 2.3 |
<!-- end -->

## 3. Formats of letters

Each format changes three letters, at five places near the middle of the document. All pages are correct after each format. The first row is a
separate case, because the first edit of an opened file does more work. The last row puts 1,000 formats of all types evenly in the document,
and makes the pages one time at the end. They were measured in Node.js.

The times of HWP are for three letters on one page, as in [section 1](#1-common-edits-in-the-three-programs). They include its window, and the
times of the engines have no painting. HWP has no key for the formats without a time.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/formats-dark.svg">
  <img src="charts/formats-light.svg" alt="Times of 14 formats of letters in a plan with 252 pages: rhwp, rocket-hwp and HWP for Mac" width="100%">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/formats-faster-dark.svg">
  <img src="charts/formats-faster-light.svg" alt="How many times faster than rhwp this fork is for 14 formats of letters in a plan with 252 pages" width="100%">
</picture>

<!-- table formats-exam -->
| Korean exam, 20 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 27 → **4.2** | 10 → **3.6** | – |
| Bold | 27 → **1.3** | 10 → **1.3** | 14 |
| Italic | 27 → **1.3** | 10 → **1.3** | 14 |
| Underline | 27 → **0.1** | 10 → **1.3** | 13 |
| Strikethrough | 27 → **0.1** | 10 → **1.3** | – |
| Highlight | 27 → **0.1** | 10 → **1.3** | – |
| Color of the text | 27 → **0.1** | 10 → **1.3** | 16 |
| Larger letters | 28 → **1.5** | 11 → **2.7** | 15 |
| Smaller letters | 28 → **1.4** | 11 → **2.6** | 14 |
| A font of the document | 27 → **1.3** | 10 → **1.3** | – |
| A new font | 28 → **1.3** | 11 → **1.4** | 13 |
| Superscript | 27 → **1.2** | 10 → **1.3** | 14 |
| Narrow letters | 28 → **1.3** | 11 → **1.3** | 13 |
| More space between letters | 28 → **1.3** | 11 → **1.3** | 12 |
| Plain letters again | 27 → **1.3** | 11 → **1.3** | – |
| 1,000 formats of all types in one batch | 2,110 → **84** | 2,173 → **64** | – |
<!-- end -->

<!-- table formats-analysis -->
| Analysis with long tables, 82 pages | In plain text | In a table cell |
| --- | ---: | ---: |
| Bold, the first edit after the file is opened | 144 → **22** | 139 → **49** |
| Bold | 145 → **17** | 139 → **13** |
| Italic | 140 → **17** | 141 → **15** |
| Underline | 140 → **17** | 142 → **15** |
| Strikethrough | 140 → **17** | 142 → **15** |
| Highlight | 139 → **17** | 142 → **15** |
| Color of the text | 139 → **17** | 140 → **15** |
| Larger letters | 140 → **17** | 141 → **15** |
| Smaller letters | 140 → **17** | 143 → **15** |
| A font of the document | 142 → **17** | 139 → **15** |
| A new font | 143 → **17** | 141 → **15** |
| Superscript | 139 → **17** | 140 → **15** |
| Narrow letters | 141 → **17** | 140 → **15** |
| More space between letters | 140 → **16** | 140 → **15** |
| Plain letters again | 140 → **16** | 139 → **15** |
| 1,000 formats of all types in one batch | 1,570 → **81** | 1,849 → **107** |
<!-- end -->

<!-- table formats-waste -->
| Waste plan, 252 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 179 → **40** | 178 → **80** | – |
| Bold | 181 → **19** | 181 → **17** | 16 |
| Italic | 184 → **19** | 180 → **17** | 15 |
| Underline | 185 → **0.2** | 193 → **17** | 15 |
| Strikethrough | 182 → **0.2** | 183 → **17** | – |
| Highlight | 187 → **0.2** | 186 → **17** | – |
| Color of the text | 185 → **0.2** | 184 → **17** | 18 |
| Larger letters | 182 → **19** | 183 → **17** | 18 |
| Smaller letters | 188 → **19** | 183 → **19** | 17 |
| A font of the document | 182 → **19** | 179 → **18** | – |
| A new font | 191 → **19** | 181 → **18** | 14 |
| Superscript | 186 → **19** | 179 → **17** | 16 |
| Narrow letters | 181 → **19** | 181 → **17** | 14 |
| More space between letters | 181 → **20** | 179 → **17** | 15 |
| Plain letters again | 180 → **19** | 180 → **18** | – |
| 1,000 formats of all types in one batch | 2,136 → **175** | 2,070 → **215** | – |
<!-- end -->

**What it shows.** In the waste plan, a format takes 17 to 20 ms, and about 180 ms in rhwp. An underline, a strikethrough, a highlight or a color moves
no letter, so it takes 0.2 ms in plain text. In a cell it still lays out the section again. HWP takes 14 to 18 ms for each format, so it is
faster for bold, size and font, and slower for an underline or a color.

## 4. An agent that makes many edits

The edits lie evenly in the document. They were measured in Node.js, as on a server. "One edit" has correct pages after each edit. The batch
makes the pages one time at the end. Single edits stop after 5 seconds for each case.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-exam-faster-dark.svg">
  <img src="charts/agent-exam-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the Korean exam" width="100%">
</picture>

<!-- table agent-exam -->
| Korean exam, 20 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 9.9 → **1.3** | 11 → **6.4** | 35 → **17** | 0.4 → **0.2** |
| 1,000 × a word in plain text | 11 → **1.1** | 34 → **8.3** | 202 → **68** | 0.2 → **0.07** |
| 10,000 × a word in plain text | 11 → **0.04** | 34 → **12** | 2,176 → **493** | 0.2 → **0.05** |
| 100 × a word in a table cell | 8.1 → **1.7** | 22 → **7.5** | 129 → **27** | 1.3 → **0.3** |
| 1,000 × a word in a table cell | 5.4 → **0.2** | 23 → **7.3** | 907 → **64** | 0.9 → **0.06** |
| 10,000 × a word in a table cell | 5.4 → **0.2** | 23 → **7.4** | 13,238 → **839** | 1.3 → **0.08** |
| 100 × bold letters | 26 → **1.3** | 28 → **6.4** | 94 → **15** | 0.9 → **0.2** |
| 1,000 × bold letters | 27 → **2.1** | 28 → **6.7** | 874 → **52** | 0.9 → **0.05** |
| 10,000 × bold letters | 27 → **1.2** | 28 → **6.7** | 8,891 → **407** | 0.9 → **0.04** |
| 100 × formats of all types | 27 → **1.4** | 29 → **4.3** | 137 → **20** | 1.4 → **0.2** |
| 1,000 × formats of all types | 27 → **1.4** | 30 → **6.8** | 2,080 → **82** | 2.1 → **0.08** |
| 10,000 × formats of all types | 27 → **1.4** | 30 → **6.7** | 55,753 → **769** | 5.6 → **0.08** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-analysis-faster-dark.svg">
  <img src="charts/agent-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the analysis with long tables" width="100%">
</picture>

<!-- table agent-analysis -->
| Analysis with long tables, 82 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 49 → **17** | 50 → **20** | 57 → **25** | 0.6 → **0.3** |
| 1,000 × a word in plain text | 48 → **17** | 50 → **20** | 121 → **46** | 0.1 → **0.05** |
| 10,000 × a word in plain text | 47 → **17** | 50 → **20** | 1,093 → **309** | 0.1 → **0.03** |
| 100 × a word in a table cell | 50 → **13** | 95 → **47** | 221 → **70** | 2.2 → **0.7** |
| 1,000 × a word in a table cell | 50 → **13** | 97 → **50** | 750 → **102** | 0.8 → **0.1** |
| 10,000 × a word in a table cell | 51 → **13** | 97 → **47** | 6,135 → **422** | 0.6 → **0.04** |
| 100 × bold letters | 140 → **16** | 144 → **20** | 118 → **26** | 1.2 → **0.3** |
| 1,000 × bold letters | 141 → **16** | 145 → **21** | 761 → **54** | 0.8 → **0.05** |
| 10,000 × bold letters | 141 → **16** | 159 → **20** | 7,027 → **347** | 0.7 → **0.03** |
| 100 × formats of all types | 141 → **17** | 150 → **20** | 149 → **29** | 1.5 → **0.3** |
| 1,000 × formats of all types | 143 → **17** | 146 → **21** | 1,347 → **75** | 1.3 → **0.07** |
| 10,000 × formats of all types | 142 → **17** | 161 → **21** | 13,761 → **484** | 1.4 → **0.05** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-waste-faster-dark.svg">
  <img src="charts/agent-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the waste plan" width="100%">
</picture>

<!-- table agent-waste -->
| Waste plan, 252 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 46 → **0.07** | 49 → **39** | 58 → **47** | 0.6 → **0.5** |
| 1,000 × a word in plain text | 46 → **0.06** | 49 → **39** | 143 → **97** | 0.1 → **0.1** |
| 10,000 × a word in plain text | 47 → **0.04** | 51 → **39** | 927 → **383** | 0.09 → **0.04** |
| 100 × a word in a table cell | 49 → **17** | 102 → **80** | 267 → **120** | 2.7 → **1.2** |
| 1,000 × a word in a table cell | 49 → **20** | 53 → 80 | 1,142 → **201** | 1.1 → **0.2** |
| 10,000 × a word in a table cell | 48 → **17** | 97 → 105 | 9,567 → **936** | 1.0 → **0.09** |
| 100 × bold letters | 182 → **18** | 186 → **40** | 174 → **54** | 1.7 → **0.5** |
| 1,000 × bold letters | 183 → **20** | 190 → **40** | 1,349 → **132** | 1.3 → **0.1** |
| 10,000 × bold letters | 181 → **20** | 186 → **43** | 14,214 → **842** | 1.4 → **0.08** |
| 100 × formats of all types | 182 → **19** | 189 → **40** | 220 → **62** | 2.2 → **0.6** |
| 1,000 × formats of all types | 179 → **19** | 215 → **40** | 2,155 → **179** | 2.2 → **0.2** |
| 10,000 × formats of all types | 180 → **19** | 185 → **41** | 49,052 → **1,346** | 4.9 → **0.1** |
<!-- end -->

**What it shows.** A batch of 1,000 formats is 12 to 25 times faster than in rhwp. A batch of words in plain text gains least in the waste plan:
143 → 97 ms. The first edit after the file is opened still measures all tables. So the slowest edit in a cell of the waste plan is not faster.

## 5. Several people in one document

One engine holds the document, and the edits of the people arrive in turns. All pages are correct after each edit.

### People who type

<!-- table people-exam -->
| Korean exam, 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 10.0 → **0.05** | 9.6 → **1.1** | 9.8 → **0.04** | 9.8 → **0.04** |
| The slowest letter | 11 → **3.9** | 11 → **3.7** | 10 → **3.8** | 10 → **4.0** |
| One letter of each person in one batch | 9.8 → **1.2** | 14 → **3.2** | 17 → **5.8** | 20 → **6.8** |
<!-- end -->

<!-- table people-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 48 → **0.03** | 48 → **0.05** | 48 → **0.01** | 48 → **0.06** |
| The slowest letter | 53 → **20** | 51 → **20** | 61 → **21** | 53 → **20** |
| One letter of each person in one batch | 47 → **16** | 49 → **16** | 47 → **16** | 52 → **18** |
<!-- end -->

<!-- table people-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **0.07** | 47 → **0.03** | 48 → **0.03** | 48 → **0.02** |
| The slowest letter | 50 → **39** | 57 → **40** | 61 → **41** | 57 → **39** |
| One letter of each person in one batch | 47 → **20** | 47 → **30** | 47 → **33** | 50 → **41** |
<!-- end -->

### Mixed work

Each person types and deletes text, makes a table, fills it, adds a row and deletes it, puts in a picture and deletes it, and pastes three pages of
the document with their tables and deletes them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-exam-faster-dark.svg">
  <img src="charts/people-exam-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the Korean exam" width="100%">
</picture>

<!-- table mixed-exam -->
| Korean exam, 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 10 → **0.06** | 9.7 → **1.2** | 9.8 → **0.05** | 9.9 → **0.05** |
| Delete a letter | 10 → **0.09** | 9.7 → **1.1** | 9.8 → **0.05** | 9.8 → **0.04** |
| Bold letters | 27 → **1.7** | 26 → **3.7** | 26 → **1.3** | 27 → **1.2** |
| Italic, size, font and others | 26 → **1.3** | 27 → **2.2** | 27 → **0.1** | 27 → **1.2** |
| A new paragraph | 11 → **1.3** | 9.9 → **2.2** | 9.9 → **1.2** | 10 → **1.3** |
| Join two paragraphs | 10 → **1.2** | 9.9 → **2.1** | 9.8 → **1.2** | 10 → **1.4** |
| Make a table, 8 × 4 | 28 → **6.6** | 27 → **6.2** | 27 → **2.8** | 28 → **2.1** |
| A letter in the new table | 11 → **1.9** | 11 → **1.3** | 11 → **1.1** | 11 → **1.2** |
| Add a row | 28 → **1.6** | 27 → **2.6** | 27 → **1.9** | 29 → **2.0** |
| Delete the table | 26 → **1.2** | 26 → **2.1** | 26 → **1.2** | 27 → **1.5** |
| Put in a picture | 10 → **3.2** | 9.9 → **3.3** | 10.0 → **1.6** | 10 → **1.6** |
| Delete the picture | 26 → **3.2** | 26 → **3.1** | 27 → **2.5** | 29 → **1.7** |
| Copy three pages | 0.2 → **0.1** | 0.1 → **0.09** | 0.09 → **0.09** | 0.1 → 0.1 |
| Paste three pages | 26 → **8.5** | 25 → **9.6** | 25 → **6.4** | 32 → **8.3** |
| Delete the three pages | 11 → **1.4** | 10 → **2.6** | 11 → **1.8** | 18 → **4.5** |
| The slowest step | 29 → **8.5** | 27 → **9.6** | 29 → **11** | 50 → **14** |
| All steps, one after the other | 335 → **39** | 473 → **80** | 1,279 → **180** | 6,145 → **836** |
| All steps in one batch | 69 → **13** | 108 → **19** | 266 → **36** | 1,071 → **129** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-analysis-faster-dark.svg">
  <img src="charts/people-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the analysis with long tables" width="100%">
</picture>

<!-- table mixed-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 48 → **0.06** | 49 → **0.06** | 48 → **0.02** | 54 → **0.07** |
| Delete a letter | 47 → **0.07** | 48 → **0.05** | 48 → **0.02** | 49 → **0.04** |
| Bold letters | 140 → **17** | 141 → **17** | 136 → **17** | 141 → **16** |
| Italic, size, font and others | 143 → **16** | 140 → **16** | 135 → **16** | 142 → **17** |
| A new paragraph | 49 → **17** | 50 → **16** | 47 → **17** | 51 → **17** |
| Join two paragraphs | 48 → **13** | 48 → **13** | 48 → **13** | 53 → **15** |
| Make a table, 8 × 4 | 141 → **48** | 147 → **49** | 139 → **14** | 157 → **17** |
| A letter in the new table | 49 → **16** | 51 → **14** | 49 → **13** | 66 → **16** |
| Add a row | 141 → **13** | 146 → **15** | 138 → **14** | 159 → **16** |
| Delete the table | 142 → **13** | 140 → **13** | 141 → **13** | 151 → **15** |
| Put in a picture | 48 → **15** | 54 → **16** | 49 → **14** | 67 → **17** |
| Delete the picture | 143 → **15** | 148 → **15** | 142 → **13** | 159 → **16** |
| Copy three pages | 0.1 → **0.09** | 0.04 → **0.03** | 0.04 → 0.04 | 0.03 → **0.02** |
| Paste three pages | 54 → **16** | 53 → **15** | 55 → **16** | 69 → **21** |
| Delete the three pages | 49 → **13** | 55 → **15** | 50 → **14** | 67 → **20** |
| The slowest step | 143 → **48** | 150 → **49** | 145 → **47** | 174 → **50** |
| All steps, one after the other | 1,670 → **244** | 3,439 → **455** | 8,368 → **1,105** | 37,810 → **5,249** |
| All steps in one batch | 343 → **51** | 659 → **53** | 1,529 → **58** | 6,282 → **92** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-waste-faster-dark.svg">
  <img src="charts/people-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the waste plan" width="100%">
</picture>

<!-- table mixed-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 49 → **0.1** | 47 → **0.06** | 48 → **0.06** | 48 → **0.03** |
| Delete a letter | 48 → **0.1** | 47 → **0.03** | 48 → **0.06** | 47 → **0.02** |
| Bold letters | 181 → **20** | 182 → **30** | 184 → **19** | 180 → **19** |
| Italic, size, font and others | 180 → **19** | 181 → **19** | 185 → **0.2** | 183 → **17** |
| A new paragraph | 51 → **18** | 48 → **30** | 48 → **19** | 47 → **19** |
| Join two paragraphs | 48 → **17** | 47 → **17** | 48 → **17** | 48 → **17** |
| Make a table, 8 × 4 | 182 → **81** | 185 → **82** | 182 → **18** | 182 → **18** |
| A letter in the new table | 48 → **18** | 49 → **17** | 49 → **9.2** | 49 → **9.8** |
| Add a row | 183 → **17** | 184 → **18** | 184 → **17** | 186 → **18** |
| Delete the table | 184 → **17** | 183 → **17** | 185 → **17** | 183 → **17** |
| Put in a picture | 49 → **18** | 46 → **19** | 49 → **17** | 49 → **17** |
| Delete the picture | 184 → **18** | 182 → **18** | 184 → **17** | 184 → **17** |
| Copy three pages | 0.1 → **0.1** | 0.05 → **0.05** | 0.04 → **0.04** | 0.03 → **0.02** |
| Paste three pages | 55 → **20** | 54 → **21** | 55 → **20** | 64 → **21** |
| Delete the three pages | 49 → **17** | 49 → **19** | 50 → **18** | 59 → **21** |
| The slowest step | 184 → **81** | 185 → **82** | 190 → **81** | 208 → **81** |
| All steps, one after the other | 1,820 → **356** | 3,641 → **521** | 9,262 → **1,109** | 37,446 → **4,258** |
| All steps in one batch | 293 → **88** | 531 → **92** | 1,258 → **112** | 4,805 → **182** |
<!-- end -->

**What it shows.** Twenty people who do all steps in the waste plan need 37 seconds in rhwp and 4.3 seconds in this fork. In one batch, the same
steps take 4.8 seconds in rhwp and 0.18 seconds in this fork. The first new table is the slowest step: 81 ms.

Most letters add no line. They keep all pages, so the median of a letter is below 0.1 ms. A letter that adds a line takes about 20 ms.

## 6. What fails, and what is not supported

These are the faults that the measurements of sections 4 and 5 found. "Saved and opened again" compares the number of pages before saving
with the number after the file was opened again.

<!-- table batch-failed -->
| Case | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Korean exam: 100 × a word in plain text, saved and opened again | **failed**: 21 pages become 22 | **failed**: 21 pages become 22 |
| Korean exam: 10,000 × a word in a table cell, saved and opened again | **failed**: 33 pages become 35 | **failed**: 33 pages become 35 |
| Korean exam: a word in a table cell, pages that a batch makes different | **failed**: 3 of 23 | **failed**: 3 of 23 |
| Analysis with long tables: 10,000 × a word in plain text, saved and opened again | **failed**: 109 pages become 110 | correct |
| Analysis with long tables: 10,000 × a word in a table cell, saved and opened again | **failed**: 128 pages become 127 | **failed**: 130 pages become 129 |
| Waste plan: 100 × a word in plain text, saved and opened again | **failed**: 255 pages become 256 | correct |
| Waste plan: 1,000 × a word in plain text, saved and opened again | **failed**: 313 pages become 314 | **failed**: 276 pages become 288 |
| Waste plan: 10,000 × a word in plain text, saved and opened again | **failed**: 392 pages become 395 | **failed**: 323 pages become 346 |
| Waste plan: 100 × a word in a table cell, saved and opened again | **failed**: 257 pages become 252 | **failed**: 257 pages become 252 |
| Waste plan: 1,000 × a word in a table cell, saved and opened again | **failed**: 285 pages become 259 | **failed**: 283 pages become 257 |
| Waste plan: 10,000 × a word in a table cell, saved and opened again | **failed**: 323 pages become 268 | **failed**: 321 pages become 266 |
| Waste plan: 100 × formats of all types, saved and opened again | **failed**: 255 pages become 254 | correct |
| Waste plan: 1,000 × formats of all types, saved and opened again | **failed**: 290 pages become 281 | **failed**: 268 pages become 272 |
| Waste plan: 10,000 × formats of all types, saved and opened again | **failed**: 363 pages become 348 | **failed**: 298 pages become 321 |
<!-- end -->

<!-- table batch-limits -->
| What a program for agents and groups needs | rhwp | rocket-hwp |
| --- | ---: | ---: |
| A batch with a wrong edit is taken back as a whole | **not supported**: the edits before the wrong one stay | **not supported**: the edits before the wrong one stay |
| A page can be drawn while a batch is open | yes, with the new text | yes, with the new text |
| Undo of one person keeps the later work of another person | **not supported**: a saved state restores the full document, so the later work is lost | **not supported**: a saved state restores the full document, so the later work is lost |
| Two different edits of the same place are merged | **not supported**: the engine has no function for it, the caller must put the edits in an order | **not supported**: the engine has no function for it, the caller must put the edits in an order |
<!-- end -->

**A check with HWP.** On 30 December 2026, HWP for Mac opened the waste plan with 1,000 more words in plain text. It has 277 pages there. This fork
shows 276 pages after the edits and 288 after the file is opened again. rhwp shows 313 and 314.

## Files

| Name in the tables | File |
| --- | --- |
| Korean exam, exam paper | `samples/exam_kor.hwp` |
| K-water request | `samples/k-water-rfp-2024.hwp` |
| Analysis with long tables | `samples/76076_regulatory_analysis.hwp` |
| Taxi report | `samples/issue10486/cheongju-taxi-report-173p.hwp` |
| Waste plan | `samples/issue10455/cheonan-waste-plan-full-252p.hwp` |
| One giant table | `samples/issue1949_giant_cell_nested_tables_perf.hwp` |
