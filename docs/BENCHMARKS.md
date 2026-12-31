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
| This fork | `5e7cb7f3c1` |
| Builds | WebAssembly packages for release. rhwp uses Rust 1.93.1, and this fork uses Rust 1.101.0 |
| Browser | Google Chrome 159.0.8154.113, without a window |

- The two versions of the engine take turns, so a slower moment of the computer reaches both.
- In sections 4 and 5, the times of rhwp are from an earlier run of the same day. rhwp does not change, so nobody measures it again.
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
| Open the document | 401 | 300 | 473 |
| A letter | 27 | 17 | 11 |
| A new paragraph | 26 | 17 | 14 |
| Undo the new paragraph | 26 | 16 | 23 |
| Bold, 3 letters | 43 | 17 | 14 |
| Paste about two pages | 39 | 21 | 38 |
| Undo the paste | 60 | 17 | 45 |
| A letter in a table | 27 | 17 | 12 |
| Bold in a table, 3 letters | 42 | 17 | 16 |
| Underline in a table, 3 letters | 42 | 15 | 15 |
| Larger letters in a table, 3 letters | 41 | 15 | 23 |
| A new row | 39 | 14 | 32 |
| Delete the row | 39 | 13 | 29 |
| A new table, 8 × 4 | 39 | 14 | 124 |
| Undo the new table | 56 | 13 | 103 |
| Save as HWP | 18 | 10 | 791 |
| Save as HWPX | 422 | 22 | – |
| Draw all pages as SVG | 1,432 | 822 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-water-faster-dark.svg">
  <img src="charts/program-water-faster-light.svg" alt="How many times faster than rhwp this fork is in the K-water request" width="100%">
</picture>

<!-- table program-water -->
| K-water request, 27 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 125 | 106 | 384 |
| A letter | 8.5 | 7.1 | 11 |
| A new paragraph | 17 | 8.0 | 13 |
| Undo the new paragraph | 20 | 11 | 21 |
| Bold, 3 letters | 37 | 11 | 13 |
| Paste about two pages | 21 | 13 | 51 |
| Undo the paste | 37 | 13 | 38 |
| A letter in a table | 26 | 9.1 | 12 |
| Bold in a table, 3 letters | 39 | 13 | 16 |
| Underline in a table, 3 letters | 39 | 8.9 | 16 |
| Larger letters in a table, 3 letters | 40 | 13 | 25 |
| A new row | 42 | 13 | 31 |
| Delete the row | 42 | 13 | 28 |
| A new table, 8 × 4 | 34 | 7.8 | 114 |
| Undo the new table | 37 | 10 | 94 |
| Save as HWP | 11 | 7.8 | 324 |
| Save as HWPX | 87 | 17 | – |
| Draw all pages as SVG | 334 | 237 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-taxi-faster-dark.svg">
  <img src="charts/program-taxi-faster-light.svg" alt="How many times faster than rhwp this fork is in the taxi report" width="100%">
</picture>

<!-- table program-taxi -->
| Taxi report, 173 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 404 | 290 | 633 |
| A letter | 34 | 4.3 | 12 |
| A new paragraph | 45 | 9.0 | 14 |
| Undo the new paragraph | 44 | 9.0 | 23 |
| Bold, 3 letters | 149 | 8.5 | 14 |
| Paste about two pages | 49 | 34 | 53 |
| Undo the paste | 143 | 47 | 46 |
| A letter in a table | 39 | 7.4 | 12 |
| Bold in a table, 3 letters | 152 | 12 | 16 |
| Underline in a table, 3 letters | 153 | 7.3 | 16 |
| Larger letters in a table, 3 letters | 153 | 11 | 26 |
| A new row | 150 | 9.8 | 34 |
| Delete the row | 149 | 10 | 31 |
| A new table, 8 × 4 | 147 | 7.7 | 124 |
| Undo the new table | 152 | 8.0 | 123 |
| Save as HWP | 43 | 36 | 771 |
| Save as HWPX | 308 | 97 | – |
| Draw all pages as SVG | 1,619 | 1,262 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-waste-faster-dark.svg">
  <img src="charts/program-waste-faster-light.svg" alt="How many times faster than rhwp this fork is in the waste plan" width="100%">
</picture>

<!-- table program-waste -->
| Waste plan, 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 401 | 285 | 749 |
| A letter | 50 | 4.1 | 11 |
| A new paragraph | 55 | 10 | 14 |
| Undo the new paragraph | 55 | 10 | 26 |
| Bold, 3 letters | 179 | 10 | 16 |
| Paste about two pages | 58 | 48 | 53 |
| Undo the paste | 183 | 67 | 48 |
| A letter in a table | 51 | 5.5 | 13 |
| Bold in a table, 3 letters | 180 | 9.9 | 15 |
| Underline in a table, 3 letters | 181 | 5.4 | 15 |
| Larger letters in a table, 3 letters | 180 | 10 | 25 |
| A new row | 179 | 9.3 | 34 |
| Delete the row | 179 | 8.9 | 29 |
| A new table, 8 × 4 | 179 | 9.9 | 124 |
| Undo the new table | 189 | 11 | 114 |
| Save as HWP | 63 | 52 | 1,395 |
| Save as HWPX | 481 | 167 | – |
| Draw all pages as SVG | 2,428 | 1,808 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-giant-faster-dark.svg">
  <img src="charts/program-giant-faster-light.svg" alt="How many times faster than rhwp this fork is in the giant table" width="100%">
</picture>

<!-- table program-giant -->
| One giant table, 115 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 706 | 386 | 543 |
| A letter | 254 | 6.1 | 20 |
| A new paragraph | 254 | 70 | 27 |
| Undo the new paragraph | 252 | 70 | 93 |
| Bold, 3 letters | 252 | 69 | 27 |
| Paste about two pages | 266 | 70 | 115 |
| Undo the paste | 247 | 67 | 105 |
| Save as HWP | 84 | 31 | 124 |
| Save as HWPX | 92 | 40 | – |
| Draw all pages as SVG | 814 | 555 | – |
<!-- end -->

**What it shows.**

- This fork is faster than rhwp in every row.
- It is faster than HWP when it opens or saves a document, and when it changes a table. In the waste plan, a new table is about 12 times
  faster, a letter 2 times or more, an underline in a table 2.8 times and a new row 3.7 times.
- In the taxi report and the waste plan, it is also faster than HWP for a new paragraph and bold letters.
- HWP is faster for these edits in the giant table: 27 ms, and about 70 ms here. This is the next target.
- HWP is also faster for a letter in the exam paper. The page is full of small letters, and most of the time is for the paint.
- HWP is faster for the undo of a large paste in the waste plan: 48 ms, and 67 ms here.
- The first paste after a format measures all tables again: 48 ms in the waste plan.

**The time of a letter depends on its place.** If the letter moves no line, this fork keeps all pages. It makes the pages of the section again
if a line moves, or if the paragraph has a table, a picture or another object. This table has the first plain text on 40 pages from the start to the end of each document, or on all pages of a shorter one:

<!-- table letters -->
| A letter on many pages | Median | 90 % take less than | Slowest | Pages with more than 16.7 ms |
| --- | ---: | ---: | ---: | ---: |
| Korean exam, 20 pages | 25 → **18** | 55 → **48** | 169 → **154** | 19 of 20 → 11 of 20 |
| K-water request, 27 pages | 17 → **5.8** | 22 → **8.4** | 26 → **8.8** | 12 of 24 → 0 of 24 |
| Taxi report, 173 pages | 36 → **5.6** | 40 → **6.5** | 42 → **9.9** | 25 of 27 → 0 of 29 |
| Waste plan, 252 pages | 15 → **5.6** | 54 → **8.3** | 57 → **27** | 14 of 34 → 1 of 33 |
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
| Open the document | 81 → **48** | 167 → **89** | 329 → **209** |
| Open it and show page 1 | 141 → **102** | 184 → **105** | 338 → **217** |
| A letter in plain text, visible | 17 → **16** | 1.1 → **0.5** | 6.3 → 6.2 |
| A letter in plain text, with all pages | 27 → **18** | 48 → **0.5** | 50 → **6.2** |
| A letter in a long table, visible | 23 → **22** | 7.6 → **6.2** | 9.9 → **8.4** |
| A letter in a long table, with all pages | 27 → **22** | 59 → **6.2** | 54 → **13** |
| A letter in a table in a table, visible | 53 → **44** | 52 → **3.7** | – |
| A letter in a table in a table, with all pages | 53 → **46** | 53 → **3.7** | – |
| A new row in a table | 17 → **9.0** | 151 → **12** | 178 → **14** |
| Paint a page | 11 → 11 | 0.6 → 0.7 | 3.5 → 3.5 |
| Paint one line of a page | 4.0 → 4.0 | 0.2 → **0.1** | 2.5 → **2.3** |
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
| Bold, the first edit after the file is opened | 26 → **4.4** | 10 → **4.3** | – |
| Bold | 26 → **1.3** | 10.0 → **1.3** | 14 |
| Italic | 27 → **1.3** | 10 → **1.3** | 14 |
| Underline | 27 → **0.1** | 10.0 → **0.1** | 13 |
| Strikethrough | 27 → **0.1** | 10 → **0.09** | – |
| Highlight | 27 → **0.1** | 10 → **0.09** | – |
| Color of the text | 27 → **0.1** | 10 → **0.09** | 16 |
| Larger letters | 28 → **1.5** | 11 → **2.7** | 15 |
| Smaller letters | 28 → **1.4** | 11 → **2.6** | 14 |
| A font of the document | 27 → **1.3** | 10 → **1.3** | – |
| A new font | 28 → **1.4** | 11 → **1.5** | 13 |
| Superscript | 27 → **1.3** | 10 → **1.3** | 14 |
| Narrow letters | 28 → **1.3** | 11 → **1.4** | 13 |
| More space between letters | 28 → **1.4** | 11 → **1.3** | 12 |
| Plain letters again | 27 → **1.3** | 10 → **1.3** | – |
| 1,000 formats of all types in one batch | 2,076 → **82** | 2,136 → **63** | – |
<!-- end -->

<!-- table formats-analysis -->
| Analysis with long tables, 82 pages | In plain text | In a table cell |
| --- | ---: | ---: |
| Bold, the first edit after the file is opened | 139 → **20** | 140 → **48** |
| Bold | 138 → **1.3** | 139 → **1.8** |
| Italic | 138 → **1.0** | 139 → **3.4** |
| Underline | 139 → **1.0** | 139 → **3.3** |
| Strikethrough | 139 → **1.1** | 139 → **3.4** |
| Highlight | 139 → **1.0** | 139 → **3.4** |
| Color of the text | 139 → **1.0** | 139 → **3.4** |
| Larger letters | 139 → **1.1** | 139 → **3.4** |
| Smaller letters | 139 → **1.9** | 139 → **3.5** |
| A font of the document | 139 → **1.0** | 139 → **3.4** |
| A new font | 139 → **1.1** | 140 → **3.6** |
| Superscript | 139 → **1.0** | 140 → **3.5** |
| Narrow letters | 139 → **1.1** | 140 → **3.5** |
| More space between letters | 140 → **1.1** | 140 → **3.6** |
| Plain letters again | 139 → **1.0** | 139 → **3.5** |
| 1,000 formats of all types in one batch | 1,550 → **78** | 1,835 → **106** |
<!-- end -->

<!-- table formats-waste -->
| Waste plan, 252 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 180 → **40** | 177 → **80** | – |
| Bold | 181 → **4.5** | 181 → **4.6** | 16 |
| Italic | 180 → **4.5** | 181 → **4.6** | 15 |
| Underline | 181 → **0.2** | 180 → **0.2** | 15 |
| Strikethrough | 181 → **0.2** | 179 → **0.1** | – |
| Highlight | 180 → **0.2** | 180 → **0.1** | – |
| Color of the text | 180 → **0.2** | 180 → **0.1** | 18 |
| Larger letters | 180 → **4.7** | 180 → **4.9** | 18 |
| Smaller letters | 180 → **4.8** | 180 → **4.9** | 17 |
| A font of the document | 180 → **4.5** | 179 → **4.8** | – |
| A new font | 182 → **4.6** | 180 → **5.1** | 14 |
| Superscript | 179 → **4.6** | 179 → **4.9** | 16 |
| Narrow letters | 180 → **4.6** | 180 → **5.0** | 14 |
| More space between letters | 179 → **4.6** | 180 → **5.0** | 15 |
| Plain letters again | 179 → **4.5** | 179 → **4.8** | – |
| 1,000 formats of all types in one batch | 2,115 → **174** | 2,027 → **207** | – |
<!-- end -->

**What it shows.** In the waste plan, a format takes about 5 ms, and about 180 ms in rhwp. An underline, a strikethrough, a highlight or a color
moves no letter, so it takes 0.2 ms in plain text and in a cell. In the analysis, it still lays out the pages near it, because the engine
rounds the width of each group of letters. HWP takes 14 to 18 ms for each format in the waste plan, so this fork is faster for all of them.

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
| 100 × a word in plain text | 9.9 → **1.3** | 11 → **6.5** | 35 → **17** | 0.4 → **0.2** |
| 1,000 × a word in plain text | 11 → **0.6** | 34 → **6.5** | 202 → **72** | 0.2 → **0.07** |
| 10,000 × a word in plain text | 11 → **0.05** | 34 → **6.5** | 2,176 → **551** | 0.2 → **0.06** |
| 100 × a word in a table cell | 8.1 → **1.4** | 22 → **7.8** | 129 → **28** | 1.3 → **0.3** |
| 1,000 × a word in a table cell | 5.4 → **0.2** | 23 → **7.9** | 907 → **68** | 0.9 → **0.07** |
| 10,000 × a word in a table cell | 5.4 → **0.2** | 23 → **7.6** | 13,238 → **1,027** | 1.3 → **0.1** |
| 100 × bold letters | 26 → **1.3** | 28 → **6.5** | 94 → **16** | 0.9 → **0.2** |
| 1,000 × bold letters | 27 → **1.3** | 28 → **7.0** | 874 → **54** | 0.9 → **0.05** |
| 10,000 × bold letters | 27 → **1.3** | 28 → **7.0** | 8,891 → **430** | 0.9 → **0.04** |
| 100 × formats of all types | 27 → **1.4** | 29 → **4.7** | 137 → **21** | 1.4 → **0.2** |
| 1,000 × formats of all types | 27 → **1.3** | 30 → **7.0** | 2,080 → **86** | 2.1 → **0.09** |
| 10,000 × formats of all types | 27 → **1.2** | 30 → **7.1** | 55,753 → **809** | 5.6 → **0.08** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-analysis-faster-dark.svg">
  <img src="charts/agent-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the analysis with long tables" width="100%">
</picture>

<!-- table agent-analysis -->
| Analysis with long tables, 82 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 49 → **1.4** | 50 → **20** | 57 → **26** | 0.6 → **0.3** |
| 1,000 × a word in plain text | 48 → **0.04** | 50 → **26** | 121 → **49** | 0.1 → **0.05** |
| 10,000 × a word in plain text | 47 → **0.03** | 50 → **29** | 1,093 → **333** | 0.1 → **0.03** |
| 100 × a word in a table cell | 50 → **2.5** | 95 → **49** | 221 → **74** | 2.2 → **0.7** |
| 1,000 × a word in a table cell | 50 → **2.0** | 97 → **51** | 750 → **107** | 0.8 → **0.1** |
| 10,000 × a word in a table cell | 51 → **1.6** | 97 → **49** | 6,135 → **450** | 0.6 → **0.04** |
| 100 × bold letters | 140 → **1.4** | 144 → **21** | 118 → **26** | 1.2 → **0.3** |
| 1,000 × bold letters | 141 → **1.4** | 145 → **21** | 761 → **57** | 0.8 → **0.06** |
| 10,000 × bold letters | 141 → **1.4** | 159 → **21** | 7,027 → **370** | 0.7 → **0.04** |
| 100 × formats of all types | 141 → **1.5** | 150 → **21** | 149 → **30** | 1.5 → **0.3** |
| 1,000 × formats of all types | 143 → **1.6** | 146 → **27** | 1,347 → **79** | 1.3 → **0.08** |
| 10,000 × formats of all types | 142 → **1.5** | 161 → **26** | 13,761 → **521** | 1.4 → **0.05** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-waste-faster-dark.svg">
  <img src="charts/agent-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the waste plan" width="100%">
</picture>

<!-- table agent-waste -->
| Waste plan, 252 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 46 → **0.06** | 49 → **42** | 58 → **49** | 0.6 → **0.5** |
| 1,000 × a word in plain text | 46 → **0.06** | 49 → **42** | 143 → **97** | 0.1 → **0.1** |
| 10,000 × a word in plain text | 47 → **0.03** | 51 → **47** | 927 → **404** | 0.09 → **0.04** |
| 100 × a word in a table cell | 49 → **5.2** | 102 → **84** | 267 → **124** | 2.7 → **1.2** |
| 1,000 × a word in a table cell | 49 → **5.2** | 53 → 84 | 1,142 → **209** | 1.1 → **0.2** |
| 10,000 × a word in a table cell | 48 → **5.4** | 97 → 108 | 9,567 → **948** | 1.0 → **0.09** |
| 100 × bold letters | 182 → **4.8** | 186 → **42** | 174 → **56** | 1.7 → **0.6** |
| 1,000 × bold letters | 183 → **4.7** | 190 → **42** | 1,349 → **132** | 1.3 → **0.1** |
| 10,000 × bold letters | 181 → **4.7** | 186 → **42** | 14,214 → **869** | 1.4 → **0.09** |
| 100 × formats of all types | 182 → **4.8** | 189 → **42** | 220 → **63** | 2.2 → **0.6** |
| 1,000 × formats of all types | 179 → **4.7** | 215 → **42** | 2,155 → **180** | 2.2 → **0.2** |
| 10,000 × formats of all types | 180 → **4.7** | 185 → **43** | 49,052 → **1,384** | 4.9 → **0.1** |
<!-- end -->

**What it shows.** A batch of 1,000 formats is 12 to 24 times faster than in rhwp. One format takes about 5 ms in the waste plan, and about 180 ms in rhwp. A batch of words in plain text gains least in the waste plan:
143 → 97 ms. The first edit after the file is opened still measures all tables. So the slowest edit in a cell of the waste plan is not faster.

## 5. Several people in one document

One engine holds the document, and the edits of the people arrive in turns. All pages are correct after each edit.

### People who type

<!-- table people-exam -->
| Korean exam, 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 10.0 → **0.06** | 9.6 → **1.2** | 9.8 → **0.04** | 9.8 → **0.04** |
| The slowest letter | 11 → **4.1** | 11 → **3.9** | 10 → **4.0** | 10 → **4.2** |
| One letter of each person in one batch | 9.8 → **1.3** | 14 → **2.4** | 17 → **6.0** | 20 → **7.2** |
<!-- end -->

<!-- table people-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 48 → **0.03** | 48 → **0.06** | 48 → **0.01** | 48 → **0.01** |
| The slowest letter | 53 → **21** | 51 → **21** | 61 → **20** | 53 → **23** |
| One letter of each person in one batch | 47 → **1.0** | 49 → **12** | 47 → **15** | 52 → **17** |
<!-- end -->

<!-- table people-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **0.07** | 47 → **0.03** | 48 → **0.03** | 48 → **0.02** |
| The slowest letter | 50 → **42** | 57 → **42** | 61 → **42** | 57 → **41** |
| One letter of each person in one batch | 47 → **4.6** | 47 → **26** | 47 → **34** | 50 → **43** |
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
| Type a letter | 10 → **0.07** | 9.7 → **1.2** | 9.8 → **0.05** | 9.9 → **0.05** |
| Delete a letter | 10 → **0.1** | 9.7 → **1.2** | 9.8 → **0.05** | 9.8 → **0.04** |
| Bold letters | 27 → **1.9** | 26 → **3.9** | 26 → **1.3** | 27 → **1.3** |
| Italic, size, font and others | 26 → **1.3** | 27 → **1.4** | 27 → **0.1** | 27 → **1.3** |
| A new paragraph | 11 → **1.4** | 9.9 → **1.3** | 9.9 → **1.3** | 10 → **1.3** |
| Join two paragraphs | 10 → **1.3** | 9.9 → **1.2** | 9.8 → **1.0** | 10 → **1.0** |
| Make a table, 8 × 4 | 28 → **7.1** | 27 → **6.6** | 27 → **1.9** | 28 → **1.7** |
| A letter in the new table | 11 → **2.1** | 11 → **1.4** | 11 → **1.2** | 11 → **0.8** |
| Add a row | 28 → **1.7** | 27 → **1.8** | 27 → **1.5** | 29 → **1.5** |
| Delete the table | 26 → **1.2** | 26 → **1.2** | 26 → **1.1** | 27 → **0.9** |
| Put in a picture | 10 → **3.4** | 9.9 → **3.3** | 10.0 → **1.2** | 10 → **1.1** |
| Delete the picture | 26 → **3.3** | 26 → **3.3** | 27 → **1.2** | 29 → **1.1** |
| Copy three pages | 0.2 → **0.1** | 0.1 → **0.09** | 0.09 → 0.09 | 0.1 → 0.1 |
| Paste three pages | 26 → **9.0** | 25 → **8.7** | 25 → **6.0** | 32 → **7.6** |
| Delete the three pages | 11 → **1.5** | 10 → **1.5** | 11 → **1.4** | 18 → **2.7** |
| The slowest step | 29 → **9.0** | 27 → **8.7** | 29 → **9.1** | 50 → **9.7** |
| All steps, one after the other | 335 → **41** | 473 → **73** | 1,279 → **152** | 6,145 → **569** |
| All steps in one batch | 69 → **14** | 108 → **20** | 266 → **37** | 1,071 → **137** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-analysis-faster-dark.svg">
  <img src="charts/people-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the analysis with long tables" width="100%">
</picture>

<!-- table mixed-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 48 → **0.05** | 49 → **0.05** | 48 → **0.02** | 54 → **0.02** |
| Delete a letter | 47 → **0.06** | 48 → **0.06** | 48 → **0.02** | 49 → **0.01** |
| Bold letters | 140 → **1.6** | 141 → **17** | 136 → **1.2** | 141 → **1.5** |
| Italic, size, font and others | 143 → **1.3** | 140 → **1.5** | 135 → **1.1** | 142 → **1.5** |
| A new paragraph | 49 → **1.1** | 50 → **16** | 47 → **8.3** | 51 → **9.1** |
| Join two paragraphs | 48 → **1.1** | 48 → **13** | 48 → **6.6** | 53 → **7.7** |
| Make a table, 8 × 4 | 141 → **50** | 147 → **49** | 139 → **7.0** | 157 → **9.3** |
| A letter in the new table | 49 → **1.8** | 51 → **1.5** | 49 → **1.2** | 66 → **1.4** |
| Add a row | 141 → **1.7** | 146 → **15** | 138 → **1.5** | 159 → **2.3** |
| Delete the table | 142 → **1.0** | 140 → **1.3** | 141 → **1.0** | 151 → **2.4** |
| Put in a picture | 48 → **17** | 54 → **20** | 49 → **1.2** | 67 → **1.9** |
| Delete the picture | 143 → **15** | 148 → **17** | 142 → **4.9** | 159 → **2.6** |
| Copy three pages | 0.1 → **0.08** | 0.04 → **0.03** | 0.04 → **0.03** | 0.03 → **0.03** |
| Paste three pages | 54 → **3.6** | 53 → **12** | 55 → **9.2** | 69 → **11** |
| Delete the three pages | 49 → **1.7** | 55 → **15** | 50 → **7.6** | 67 → **10** |
| The slowest step | 143 → **50** | 150 → **49** | 145 → **50** | 174 → **52** |
| All steps, one after the other | 1,670 → **126** | 3,439 → **251** | 8,368 → **446** | 37,810 → **1,647** |
| All steps in one batch | 343 → **52** | 659 → **54** | 1,529 → **60** | 6,282 → **94** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-waste-faster-dark.svg">
  <img src="charts/people-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the waste plan" width="100%">
</picture>

<!-- table mixed-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 49 → **0.09** | 47 → **0.05** | 48 → **0.04** | 48 → **0.03** |
| Delete a letter | 48 → **0.1** | 47 → **0.03** | 48 → **0.06** | 47 → **0.03** |
| Bold letters | 181 → **5.6** | 182 → **27** | 184 → **5.1** | 180 → **4.9** |
| Italic, size, font and others | 180 → **4.7** | 181 → **4.3** | 185 → **0.2** | 183 → **4.8** |
| A new paragraph | 51 → **4.9** | 48 → **26** | 48 → **5.0** | 47 → **5.1** |
| Join two paragraphs | 48 → **5.1** | 47 → **4.7** | 48 → **4.7** | 48 → **4.8** |
| Make a table, 8 × 4 | 182 → **84** | 185 → **84** | 182 → **6.3** | 182 → **6.6** |
| A letter in the new table | 48 → **5.7** | 49 → **4.8** | 49 → **5.1** | 49 → **5.4** |
| Add a row | 183 → **5.1** | 184 → **5.0** | 184 → **5.5** | 186 → **5.7** |
| Delete the table | 184 → **5.0** | 183 → **4.9** | 185 → **4.8** | 183 → **5.1** |
| Put in a picture | 49 → **19** | 46 → **20** | 49 → **9.4** | 49 → **9.0** |
| Delete the picture | 184 → **19** | 182 → **19** | 184 → **7.9** | 184 → **6.2** |
| Copy three pages | 0.1 → **0.1** | 0.05 → **0.05** | 0.04 → **0.04** | 0.03 → 0.02 |
| Paste three pages | 55 → **9.0** | 54 → **8.9** | 55 → **8.2** | 64 → **8.6** |
| Delete the three pages | 49 → **5.7** | 49 → **15** | 50 → **5.9** | 59 → **6.4** |
| The slowest step | 184 → **84** | 185 → **84** | 190 → **85** | 208 → **87** |
| All steps, one after the other | 1,820 → **235** | 3,641 → **369** | 9,262 → **690** | 37,446 → **1,908** |
| All steps in one batch | 293 → **92** | 531 → **96** | 1,258 → **112** | 4,805 → **189** |
<!-- end -->

**What it shows.** Twenty people who do all steps in the waste plan need 37 seconds in rhwp and 1.9 seconds in this fork. In one batch, the same
steps take 4.8 seconds in rhwp and 0.19 seconds in this fork. The first new table is the slowest step: about 85 ms.

Most letters add no line. They keep all pages, so the median of a letter is below 0.1 ms. A letter that adds a line takes about 5 ms.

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
