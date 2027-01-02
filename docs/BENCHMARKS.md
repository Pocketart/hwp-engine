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

- The times of rhwp and HWP are saved from earlier runs on the same computer. Those programs do not change, so nobody measures them again.
- Each time is the median of three rounds or more. Each round starts the engine again.
- The charts have a logarithmic scale, so a large difference looks smaller than it is. Read the numbers beside the bars.
- Programs of the desktop stayed open. No build and no test ran.
- [docs/BUILDING.md](BUILDING.md#measure) has the commands. `measure/results` has all single results. A script writes the
  tables and charts of this page from them.

## One number for each kind of work

Each number is the geometric mean of the named steps, so a step that is two times faster counts the same in a short step and in a long one.
The sections below have the single steps. If HWP has no time for a step, the mean of all three programs leaves this step out.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/overview-dark.svg">
  <img src="charts/overview-light.svg" alt="Times of eight kinds of work in a plan with 252 pages: rhwp, rocket-hwp and HWP for Mac" width="100%">
</picture>

<!-- table overview -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| **Open the document.** Open it with all its pages | 401 | 291 | 749 |
| **Type.** A letter and a new paragraph in text, and a letter in a table | 52 | 6.5 | 13 |
| **Format text.** Bold, color, size, font and more | 180 | 2.6 | 16 |
| **Edit tables.** A new table, a new row, a deleted row, and the undo of the table | 182 | 10 | 61 |
| **Paste and undo.** About two pages of text and tables | 103 | 57 | 50 |
| **Save.** Save it as HWP | 63 | 53 | 1,395 |
| **1,000 edits in one batch.** Words in text, words in cells, bold letters, and formats of all types | 831 | 146 | – |
| **20 people in one document.** All steps, one after the other | 37,450 | 1,861 | – |
<!-- end -->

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
| [Korean exam](/samples/exam_kor.hwp), 20 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 401 | 305 | 473 |
| A letter | 27 | 18 | 11 |
| A new paragraph | 26 | 17 | 14 |
| Undo the new paragraph | 26 | 17 | 23 |
| Bold, 3 letters | 43 | 17 | 14 |
| Paste about two pages | 39 | 22 | 38 |
| Undo the paste | 60 | 19 | 45 |
| A letter in a table | 27 | 17 | 12 |
| Bold in a table, 3 letters | 42 | 17 | 16 |
| Underline in a table, 3 letters | 42 | 16 | 15 |
| Larger letters in a table, 3 letters | 41 | 16 | 23 |
| A new row | 39 | 13 | 32 |
| Delete the row | 39 | 14 | 29 |
| A new table, 8 × 4 | 39 | 14 | 124 |
| Undo the new table | 56 | 13 | 103 |
| Save as HWP | 18 | 10 | 791 |
| Save as HWPX | 422 | 22 | – |
| Draw all pages as SVG | 1,432 | 841 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-water-faster-dark.svg">
  <img src="charts/program-water-faster-light.svg" alt="How many times faster than rhwp this fork is in the K-water request" width="100%">
</picture>

<!-- table program-water -->
| [K-water request](/samples/k-water-rfp-2024.hwp), 27 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 125 | 111 | 384 |
| A letter | 8.5 | 7.3 | 11 |
| A new paragraph | 17 | 8.3 | 13 |
| Undo the new paragraph | 20 | 11 | 21 |
| Bold, 3 letters | 37 | 11 | 13 |
| Paste about two pages | 21 | 13 | 51 |
| Undo the paste | 37 | 14 | 38 |
| A letter in a table | 26 | 9.2 | 12 |
| Bold in a table, 3 letters | 39 | 13 | 16 |
| Underline in a table, 3 letters | 39 | 9.0 | 16 |
| Larger letters in a table, 3 letters | 40 | 13 | 25 |
| A new row | 42 | 13 | 31 |
| Delete the row | 42 | 13 | 28 |
| A new table, 8 × 4 | 34 | 8.1 | 114 |
| Undo the new table | 37 | 10 | 94 |
| Save as HWP | 11 | 7.7 | 324 |
| Save as HWPX | 87 | 17 | – |
| Draw all pages as SVG | 334 | 239 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-taxi-faster-dark.svg">
  <img src="charts/program-taxi-faster-light.svg" alt="How many times faster than rhwp this fork is in the taxi report" width="100%">
</picture>

<!-- table program-taxi -->
| [Taxi report](/samples/issue10486/cheongju-taxi-report-173p.hwp), 173 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 404 | 296 | 633 |
| A letter | 34 | 4.4 | 12 |
| A new paragraph | 45 | 9.2 | 14 |
| Undo the new paragraph | 44 | 9.2 | 23 |
| Bold, 3 letters | 149 | 8.7 | 14 |
| Paste about two pages | 49 | 34 | 53 |
| Undo the paste | 143 | 49 | 46 |
| A letter in a table | 39 | 7.4 | 12 |
| Bold in a table, 3 letters | 152 | 12 | 16 |
| Underline in a table, 3 letters | 153 | 7.6 | 16 |
| Larger letters in a table, 3 letters | 153 | 12 | 26 |
| A new row | 150 | 11 | 34 |
| Delete the row | 149 | 10 | 31 |
| A new table, 8 × 4 | 147 | 7.9 | 124 |
| Undo the new table | 152 | 9.0 | 123 |
| Save as HWP | 43 | 37 | 771 |
| Save as HWPX | 308 | 99 | – |
| Draw all pages as SVG | 1,619 | 1,282 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-waste-faster-dark.svg">
  <img src="charts/program-waste-faster-light.svg" alt="How many times faster than rhwp this fork is in the waste plan" width="100%">
</picture>

<!-- table program-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 401 | 291 | 749 |
| A letter | 50 | 4.1 | 11 |
| A new paragraph | 55 | 11 | 14 |
| Undo the new paragraph | 55 | 11 | 26 |
| Bold, 3 letters | 179 | 11 | 16 |
| Paste about two pages | 58 | 49 | 53 |
| Undo the paste | 183 | 67 | 48 |
| A letter in a table | 51 | 6.1 | 13 |
| Bold in a table, 3 letters | 180 | 10 | 15 |
| Underline in a table, 3 letters | 181 | 5.7 | 15 |
| Larger letters in a table, 3 letters | 180 | 11 | 25 |
| A new row | 179 | 10 | 34 |
| Delete the row | 179 | 9.5 | 29 |
| A new table, 8 × 4 | 179 | 11 | 124 |
| Undo the new table | 189 | 11 | 114 |
| Save as HWP | 63 | 53 | 1,395 |
| Save as HWPX | 481 | 200 | – |
| Draw all pages as SVG | 2,428 | 1,887 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-giant-faster-dark.svg">
  <img src="charts/program-giant-faster-light.svg" alt="How many times faster than rhwp this fork is in the giant table" width="100%">
</picture>

<!-- table program-giant -->
| [One giant table](/samples/issue1949_giant_cell_nested_tables_perf.hwp), 115 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 706 | 389 | 543 |
| A letter | 254 | 6.6 | 20 |
| A new paragraph | 254 | 72 | 27 |
| Undo the new paragraph | 252 | 73 | 93 |
| Bold, 3 letters | 252 | 72 | 27 |
| Paste about two pages | 266 | 72 | 115 |
| Undo the paste | 247 | 69 | 105 |
| Save as HWP | 84 | 32 | 124 |
| Save as HWPX | 92 | 41 | – |
| Draw all pages as SVG | 814 | 573 | – |
<!-- end -->

**What it shows.**

- This fork is faster than rhwp in every row.
- It is faster than HWP when it opens or saves a document, and when it changes a table. In the waste plan, a new table is more than
  10 times faster, a letter and an underline in a table more than 2 times, and a new row more than 3 times.
- In the taxi report and the waste plan, it is also faster than HWP for a new paragraph and bold letters.
- HWP is faster for these edits in the giant table: 27 ms, and about 70 ms here. This is the next target.
- HWP is also faster for a letter in the exam paper. The page is full of small letters, and most of the time is for the paint.
- HWP is faster for the undo of a large paste in the waste plan: 48 ms, and 67 ms here.
- The first paste after a format measures all tables again: about 50 ms in the waste plan.

**The time of a letter depends on its place.** If the letter moves no line, this fork keeps all pages. It makes the pages of the section again
if a line moves, or if the paragraph has a table, a picture or another object. This table has the first plain text on 40 pages from the start to the end of each document, or on all pages of a shorter one:

<!-- table letters -->
| A letter on many pages | Median | 90 % take less than | Slowest | Pages with more than 16.7 ms |
| --- | ---: | ---: | ---: | ---: |
| [Korean exam](/samples/exam_kor.hwp), 20 pages | 25 → **18** | 55 → **50** | 169 → **158** | 19 of 20 → 11 of 20 |
| [K-water request](/samples/k-water-rfp-2024.hwp), 27 pages | 17 → **6.0** | 22 → **8.5** | 26 → **9.4** | 11 of 24 → 0 of 24 |
| [Taxi report](/samples/issue10486/cheongju-taxi-report-173p.hwp), 173 pages | 36 → **5.6** | 40 → **7.0** | 42 → **10** | 25 of 27 → 0 of 29 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 15 → **6.0** | 54 → **8.8** | 57 → **28** | 14 of 34 → 1 of 33 |
<!-- end -->

## 2. One edit in the editor

An editor shows the changed line first and breaks the pages after it. "Visible" is the time until the new letter is on the screen. "With all
pages" is the time until all page breaks are correct too.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/speed-waste-faster-dark.svg">
  <img src="charts/speed-waste-faster-light.svg" alt="How many times faster than rhwp this fork shows an edit in the waste plan" width="100%">
</picture>

<!-- table speed -->
| ms | [Exam paper, two columns](/samples/exam_kor.hwp), 20 pages | [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages |
| --- | ---: | ---: | ---: |
| Open the document | 81 → **48** | 167 → **88** | 329 → **215** |
| Open it and show page 1 | 141 → **88** | 184 → **102** | 338 → **225** |
| A letter in plain text, visible | 17 → 16 | 1.1 → **0.5** | 6.3 → 6.6 |
| A letter in plain text, with all pages | 27 → **18** | 48 → **0.5** | 50 → **6.6** |
| A letter in a long table, visible | 23 → **22** | 7.6 → **6.1** | 9.9 → **8.6** |
| A letter in a long table, with all pages | 27 → **22** | 59 → **6.1** | 54 → **14** |
| A letter in a table in a table, visible | 53 → **45** | 52 → **3.9** | – |
| A letter in a table in a table, with all pages | 53 → **47** | 53 → **3.9** | – |
| A new row in a table | 17 → **9.3** | 151 → **12** | 178 → **15** |
| Paint a page | 11 → 11 | 0.6 → 0.6 | 3.5 → 3.6 |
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
| [Korean exam](/samples/exam_kor.hwp), 20 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 26 → **4.5** | 10 → **3.9** | – |
| Bold | 26 → **1.4** | 10.0 → **1.4** | 14 |
| Italic | 27 → **1.3** | 10 → **1.4** | 14 |
| Underline | 27 → **0.1** | 10.0 → **0.1** | 13 |
| Strikethrough | 27 → **0.1** | 10 → **0.09** | – |
| Highlight | 27 → **0.1** | 10 → **0.09** | – |
| Color of the text | 27 → **0.1** | 10 → **0.09** | 16 |
| Larger letters | 28 → **1.5** | 11 → **2.8** | 15 |
| Smaller letters | 28 → **1.5** | 11 → **2.7** | 14 |
| A font of the document | 27 → **1.4** | 10 → **1.3** | – |
| A new font | 28 → **1.4** | 11 → **1.5** | 13 |
| Superscript | 27 → **1.4** | 10 → **1.3** | 14 |
| Narrow letters | 28 → **1.4** | 11 → **1.4** | 13 |
| More space between letters | 28 → **1.4** | 11 → **1.4** | 12 |
| Plain letters again | 27 → **1.4** | 10 → **1.3** | – |
| 1,000 formats of all types in one batch | 2,076 → **93** | 2,136 → **64** | – |
<!-- end -->

<!-- table formats-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | In plain text | In a table cell |
| --- | ---: | ---: |
| Bold, the first edit after the file is opened | 139 → **22** | 140 → **51** |
| Bold | 138 → **1.3** | 139 → **2.0** |
| Italic | 138 → **1.1** | 139 → **3.7** |
| Underline | 139 → **1.2** | 139 → **3.4** |
| Strikethrough | 139 → **1.2** | 139 → **3.6** |
| Highlight | 139 → **1.1** | 139 → **3.6** |
| Color of the text | 139 → **1.1** | 139 → **3.5** |
| Larger letters | 139 → **1.1** | 139 → **3.7** |
| Smaller letters | 139 → **2.0** | 139 → **3.8** |
| A font of the document | 139 → **1.1** | 139 → **3.7** |
| A new font | 140 → **1.2** | 140 → **3.9** |
| Superscript | 139 → **1.2** | 140 → **3.8** |
| Narrow letters | 139 → **1.1** | 140 → **3.9** |
| More space between letters | 140 → **1.1** | 140 → **3.7** |
| Plain letters again | 139 → **1.1** | 139 → **3.6** |
| 1,000 formats of all types in one batch | 1,550 → **84** | 1,835 → **115** |
<!-- end -->

<!-- table formats-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 181 → **44** | 177 → **85** | – |
| Bold | 181 → **5.1** | 181 → **5.1** | 16 |
| Italic | 181 → **4.8** | 181 → **4.9** | 15 |
| Underline | 181 → **0.2** | 180 → **0.2** | 15 |
| Strikethrough | 181 → **0.2** | 179 → **0.2** | – |
| Highlight | 180 → **0.2** | 180 → **0.2** | – |
| Color of the text | 180 → **0.2** | 180 → **0.2** | 18 |
| Larger letters | 181 → **5.1** | 180 → **5.1** | 18 |
| Smaller letters | 180 → **4.8** | 180 → **5.0** | 17 |
| A font of the document | 180 → **4.9** | 179 → **5.1** | – |
| A new font | 182 → **4.9** | 180 → **5.6** | 14 |
| Superscript | 179 → **4.8** | 179 → **5.3** | 16 |
| Narrow letters | 180 → **5.1** | 180 → **5.3** | 14 |
| More space between letters | 179 → **5.0** | 180 → **5.0** | 15 |
| Plain letters again | 179 → **4.9** | 179 → **5.1** | – |
| 1,000 formats of all types in one batch | 2,115 → **187** | 2,027 → **222** | – |
<!-- end -->

**What it shows.** In the waste plan, a format takes about 5 ms, and about 180 ms in rhwp. An underline, a strikethrough, a highlight or a color
moves no letter, so it takes 0.2 ms in plain text and in a cell. In the analysis, it still lays out the pages near it, because the engine
rounds the width of each group of letters. HWP takes 14 to 18 ms for each format in the waste plan, so this fork is faster for all of them.

## 4. An agent that makes many edits

The edits lie evenly in the document. They were measured in Node.js, as on a server. "One edit" has correct pages after each of 100 edits. The
batch makes the pages one time at the end.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-exam-faster-dark.svg">
  <img src="charts/agent-exam-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the Korean exam" width="100%">
</picture>

<!-- table agent-exam -->
| [Korean exam](/samples/exam_kor.hwp), 20 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 9.9 → **1.3** | 11 → **6.8** | 35 → **17** | 202 → **70** | 2,176 → **515** |
| A word in a table cell | 8.1 → **1.4** | 22 → **7.7** | 129 → **29** | 908 → **65** | 13,240 → **858** |
| Bold letters | 26 → **1.2** | 28 → **6.4** | 94 → **16** | 874 → **53** | 8,891 → **414** |
| Formats of all types | 27 → **1.3** | 29 → **4.5** | 137 → **21** | 2,080 → **84** | 55,750 → **776** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-analysis-faster-dark.svg">
  <img src="charts/agent-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the analysis with long tables" width="100%">
</picture>

<!-- table agent-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 49 → **1.4** | 50 → **20** | 57 → **24** | 121 → **48** | 1,093 → **318** |
| A word in a table cell | 50 → **2.4** | 95 → **50** | 221 → **72** | 751 → **106** | 6,135 → **427** |
| Bold letters | 140 → **1.5** | 144 → **20** | 118 → **27** | 761 → **56** | 7,027 → **344** |
| Formats of all types | 141 → **1.5** | 150 → **21** | 149 → **29** | 1,347 → **75** | 13,760 → **483** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-waste-faster-dark.svg">
  <img src="charts/agent-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the waste plan" width="100%">
</picture>

<!-- table agent-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 46 → **0.06** | 49 → **43** | 58 → **49** | 143 → **97** | 928 → **384** |
| A word in a table cell | 49 → **5.2** | 102 → **83** | 267 → **124** | 1,142 → **206** | 9,567 → **907** |
| Bold letters | 182 → **4.8** | 186 → **41** | 174 → **56** | 1,349 → **130** | 14,210 → **807** |
| Formats of all types | 182 → **4.8** | 189 → **42** | 220 → **63** | 2,155 → **176** | 49,050 → **1,317** |
<!-- end -->

**What it shows.** A batch of 1,000 formats is 12 to 25 times faster than in rhwp. One format takes about 5 ms in the waste plan, and about 180 ms in rhwp. A batch of words in plain text gains least in the waste plan:
143 → 97 ms. The first edit after the file is opened still measures all tables. So the slowest edit in a cell of the waste plan is not faster.

## 5. Several people in one document

One engine holds the document, and the edits of the people arrive in turns. All pages are correct after each edit.

### People who type

<!-- table people-exam -->
| [Korean exam](/samples/exam_kor.hwp), 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 10.0 → **0.05** | 9.6 → **1.1** | 9.8 → **0.04** | 9.8 → **0.04** |
| The slowest letter | 11 → **4.1** | 11 → **3.9** | 10 → **3.9** | 10 → **4.1** |
| One letter of each person in one batch | 9.8 → **1.3** | 14 → **2.4** | 18 → **5.9** | 20 → **7.1** |
<!-- end -->

<!-- table people-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 48 → **0.03** | 48 → **0.05** | 48 → **0.01** | 48 → **0.02** |
| The slowest letter | 53 → **20** | 51 → **20** | 61 → **20** | 53 → **24** |
| One letter of each person in one batch | 47 → **1.1** | 49 → **12** | 47 → **15** | 52 → **17** |
<!-- end -->

<!-- table people-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **0.07** | 47 → **0.03** | 48 → **0.03** | 48 → **0.02** |
| The slowest letter | 50 → **42** | 57 → **41** | 61 → **41** | 57 → **40** |
| One letter of each person in one batch | 47 → **4.5** | 47 → **27** | 47 → **35** | 50 → **43** |
<!-- end -->

### Mixed work

Each person types and deletes text, makes a table, fills it, adds a row and deletes it, puts in a picture and deletes it, and pastes three pages of
the document with their tables and deletes them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-exam-faster-dark.svg">
  <img src="charts/people-exam-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the Korean exam" width="100%">
</picture>

<!-- table mixed-exam -->
| [Korean exam](/samples/exam_kor.hwp), 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 10 → **0.06** | 9.7 → **1.1** | 9.8 → **0.05** | 9.9 → **0.05** |
| Delete a letter | 10 → **0.08** | 9.8 → **1.2** | 9.8 → **0.04** | 9.8 → **0.04** |
| Bold letters | 27 → **1.8** | 26 → **3.7** | 26 → **1.3** | 27 → **1.3** |
| Italic, size, font and others | 26 → **1.3** | 27 → **1.4** | 27 → **0.1** | 27 → **1.2** |
| A new paragraph | 11 → **1.3** | 9.9 → **1.3** | 9.9 → **1.3** | 10 → **1.3** |
| Join two paragraphs | 10 → **1.3** | 9.9 → **1.1** | 9.8 → **1.0** | 10 → **1.0** |
| Make a table, 8 × 4 | 28 → **7.0** | 27 → **6.4** | 27 → **1.9** | 28 → **1.7** |
| A letter in the new table | 11 → **2.0** | 11 → **1.3** | 11 → **1.1** | 11 → **0.8** |
| Add a row | 28 → **1.7** | 27 → **1.7** | 27 → **1.4** | 29 → **1.5** |
| Delete the table | 26 → **1.3** | 26 → **1.2** | 26 → **1.1** | 27 → **0.9** |
| Put in a picture | 10 → **3.3** | 9.9 → **3.3** | 10.0 → **1.2** | 10 → **1.1** |
| Delete the picture | 26 → **3.2** | 26 → **3.2** | 27 → **1.2** | 29 → **1.1** |
| Copy three pages | 0.2 → **0.1** | 0.1 → **0.09** | 0.09 → 0.09 | 0.1 → 0.1 |
| Paste three pages | 26 → **8.9** | 25 → **8.6** | 25 → **6.0** | 32 → **7.6** |
| Delete the three pages | 11 → **1.5** | 10 → **1.5** | 11 → **1.4** | 18 → **2.7** |
| The slowest step | 29 → **8.9** | 27 → **8.6** | 29 → **9.1** | 50 → **9.9** |
| All steps, one after the other | 335 → **40** | 473 → **72** | 1,279 → **150** | 6,145 → **570** |
| All steps in one batch | 69 → **14** | 108 → **20** | 266 → **37** | 1,071 → **129** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-analysis-faster-dark.svg">
  <img src="charts/people-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the analysis with long tables" width="100%">
</picture>

<!-- table mixed-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 48 → **0.05** | 49 → **0.06** | 48 → **0.02** | 54 → **0.03** |
| Delete a letter | 47 → **0.07** | 48 → **0.05** | 48 → **0.02** | 49 → **0.02** |
| Bold letters | 140 → **1.6** | 141 → **16** | 136 → **1.1** | 141 → **1.5** |
| Italic, size, font and others | 143 → **1.3** | 140 → **1.5** | 135 → **1.1** | 142 → **1.6** |
| A new paragraph | 49 → **1.1** | 50 → **16** | 47 → **8.1** | 51 → **8.8** |
| Join two paragraphs | 48 → **1.1** | 48 → **15** | 48 → **6.7** | 53 → **7.5** |
| Make a table, 8 × 4 | 141 → **50** | 147 → **50** | 139 → **6.9** | 157 → **9.4** |
| A letter in the new table | 50 → **1.9** | 51 → **1.4** | 49 → **1.2** | 66 → **1.4** |
| Add a row | 141 → **1.7** | 146 → **16** | 138 → **1.5** | 159 → **2.2** |
| Delete the table | 142 → **1.0** | 140 → **1.4** | 141 → **1.0** | 151 → **2.3** |
| Put in a picture | 48 → **17** | 54 → **20** | 49 → **1.1** | 67 → **2.0** |
| Delete the picture | 143 → **15** | 148 → **16** | 142 → **4.7** | 159 → **2.5** |
| Copy three pages | 0.1 → **0.09** | 0.04 → **0.03** | 0.04 → **0.03** | 0.03 → **0.02** |
| Paste three pages | 54 → **3.6** | 53 → **13** | 55 → **9.1** | 69 → **11** |
| Delete the three pages | 49 → **1.6** | 55 → **15** | 50 → **7.3** | 67 → **9.9** |
| The slowest step | 143 → **50** | 150 → **50** | 145 → **49** | 174 → **51** |
| All steps, one after the other | 1,670 → **124** | 3,439 → **250** | 8,368 → **441** | 37,810 → **1,631** |
| All steps in one batch | 343 → **52** | 659 → **54** | 1,529 → **60** | 6,282 → **97** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-waste-faster-dark.svg">
  <img src="charts/people-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the waste plan" width="100%">
</picture>

<!-- table mixed-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 49 → **0.1** | 47 → **0.06** | 48 → **0.05** | 48 → **0.03** |
| Delete a letter | 48 → **0.1** | 47 → **0.03** | 48 → **0.07** | 47 → **0.02** |
| Bold letters | 181 → **5.6** | 182 → **26** | 184 → **5.1** | 180 → **4.7** |
| Italic, size, font and others | 180 → **4.5** | 181 → **4.2** | 185 → **0.2** | 183 → **4.7** |
| A new paragraph | 51 → **4.7** | 48 → **26** | 48 → **5.1** | 47 → **5.0** |
| Join two paragraphs | 48 → **4.6** | 47 → **4.5** | 49 → **5.1** | 48 → **4.8** |
| Make a table, 8 × 4 | 182 → **83** | 185 → **81** | 182 → **6.4** | 182 → **6.5** |
| A letter in the new table | 48 → **5.7** | 49 → **4.5** | 49 → **5.0** | 49 → **5.2** |
| Add a row | 183 → **4.7** | 184 → **4.9** | 184 → **5.5** | 186 → **5.7** |
| Delete the table | 185 → **4.7** | 183 → **4.7** | 185 → **4.8** | 183 → **4.9** |
| Put in a picture | 49 → **18** | 46 → **20** | 49 → **9.6** | 49 → **8.5** |
| Delete the picture | 184 → **19** | 182 → **19** | 184 → **7.8** | 185 → **6.0** |
| Copy three pages | 0.1 → **0.1** | 0.05 → **0.05** | 0.04 → **0.04** | 0.03 → **0.02** |
| Paste three pages | 55 → **9.8** | 54 → **8.9** | 55 → **8.3** | 64 → **8.5** |
| Delete the three pages | 49 → **5.5** | 49 → **15** | 50 → **6.0** | 59 → **6.3** |
| The slowest step | 185 → **83** | 185 → **81** | 190 → **84** | 208 → **84** |
| All steps, one after the other | 1,820 → **227** | 3,641 → **361** | 9,262 → **687** | 37,450 → **1,861** |
| All steps in one batch | 293 → **89** | 532 → **98** | 1,258 → **111** | 4,805 → **186** |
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
| [Korean exam](/samples/exam_kor.hwp): 100 × a word in plain text, saved and opened again | **failed**: 21 pages become 22 | **failed**: 21 pages become 22 |
| [Korean exam](/samples/exam_kor.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 33 pages become 35 | **failed**: 33 pages become 35 |
| [Korean exam](/samples/exam_kor.hwp): a word in a table cell, pages that a batch makes different | **failed**: 3 of 23 | **failed**: 3 of 23 |
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp): 10,000 × a word in plain text, saved and opened again | **failed**: 109 pages become 110 | correct |
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 128 pages become 127 | **failed**: 130 pages become 129 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × a word in plain text, saved and opened again | **failed**: 255 pages become 256 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × a word in plain text, saved and opened again | **failed**: 313 pages become 314 | **failed**: 276 pages become 288 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × a word in plain text, saved and opened again | **failed**: 392 pages become 395 | **failed**: 323 pages become 346 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × a word in a table cell, saved and opened again | **failed**: 257 pages become 252 | **failed**: 257 pages become 252 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × a word in a table cell, saved and opened again | **failed**: 285 pages become 259 | **failed**: 283 pages become 257 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 323 pages become 268 | **failed**: 321 pages become 266 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × formats of all types, saved and opened again | **failed**: 255 pages become 254 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × formats of all types, saved and opened again | **failed**: 290 pages become 281 | **failed**: 268 pages become 272 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × formats of all types, saved and opened again | **failed**: 363 pages become 348 | **failed**: 298 pages become 321 |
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

## 7. Correctness

Both engines open all documents of `samples`, and a program makes the same edits at the same places in both. It uses the checks of
the tests of this fork. For each document it does these steps:

1. It opens the document.
2. It makes the edits. In the row "text of all types", these are 33 texts with numbers, signs, emojis and 16 languages in paragraphs,
   cells, captions and notes, and 14 formats. Before them, a document of up to 12 pages gets six random edits, and a longer one gets
   14 empty lines. In the row "simple edits", these are letters, words, Return, Backspace and a deleted paragraph.
3. It saves the document as HWPX and as HWP, and opens both files again.

"Nobody can see" means that a thing is on no page, below the paper or outside its cell. Each row counts only the new faults of its
step. A number counts also as letters.

**The comparison is fair.** Both engines use the same documents, edits, places, free fonts and limits. Commands that rhwp does not
have, for example text to table, are not in it. Pictures of 120 random faults, 60 of each engine, show 118 real ones. The
other two are the same strikethrough, and it is not certain.

<!-- table correctness-documents -->
| Documents | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Finished with the same edits. The other tables count only these | 2,603 | 2,603 |
| Finished, but the other engine made other edits or did not finish | 7 | 8 |
| Needed more than 120 seconds of processor time | 3 | 2 |
| Stopped the engine | 0 | 0 |
| Not opened, because they have a password | 3 | 3 |
<!-- end -->

<!-- table correctness-pages -->
| What nobody can see | Letters | Numbers | Objects | Formats | Documents |
| --- | ---: | ---: | ---: | ---: | ---: |
| Right after the opening | 22,666 → **14,245** | 2,316 → **674** | 923 → **819** | 0 → 0 | 98 → **66** |
| The same, only in the 2,462 samples that rhwp has | 14,390 → 14,128 | 693 → 668 | 852 → 819 | 0 → 0 | 61 → 58 |
| After edits with text of all types | 162,210 → **130,326** | 10,173 → **8,310** | 16,321 → **15,259** | 6 → 6 | 902 → **728** |
| The same, only in the samples that rhwp has | 145,547 → **125,551** | 8,904 → **7,843** | 15,866 → **14,968** | 6 → 6 | 822 → **689** |
| After simple edits | 11,866 → **2,332** | 584 → **93** | 696 → **263** | 0 → 0 | 127 → **68** |
| After these edits of all types, a save as HWPX and a new opening | 12,755 → 13,174 | 568 → **423** | 283 → **189** | 10 → 10 | 142 → **114** |
| The same with HWP | 12,511 → **9,534** | 602 → **390** | 337 → **207** | 0 → 0 | 136 → **104** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/correctness-faster-dark.svg">
  <img src="charts/correctness-faster-light.svg" alt="What nobody can see after the same edits in rhwp and in rocket-hwp" width="100%">
</picture>

<!-- table correctness-saves -->
| After a save and a new opening | HWPX | HWP |
| --- | ---: | ---: |
| Pages that show something else, of 29,442 | 14,570 → **11,930** | 15,412 → **12,982** |
| Documents with such a page | 830 → **769** | 806 → **747** |
| Letters that the file does not have | 0 → 0 | 0 → 0 |
| Objects that the file does not have | 0 → 0 | 0 → 0 |
| Parts of a document at another place | 8 → 8 | 7 → 7 |
| Documents with another property of a paragraph, a cell or an object | 131 → **120** | 77 → 76 |
<!-- end -->

In documents of up to 8 pages, each cell gets another amount. The program looks for each one in its row and its column:

<!-- table correctness-cells -->
| Another amount in each of 75,651 cells of 1,229 documents | rhwp | rocket-hwp |
| --- | ---: | ---: |
| On a page in another cell | 0 | 0 |
| In another cell after a save as HWPX | 0 | 0 |
| In another cell after a save as HWP | 0 | 0 |
| Wrong after a new or deleted row or column | 0 of 2,364 | 0 of 2,364 |
<!-- end -->

In documents of up to 12 pages, a person makes one edit of each type and takes it back:

<!-- table correctness-undo -->
| One undo after each of 37,899 edits | rhwp | rocket-hwp |
| --- | ---: | ---: |
| The pages are not those of before | 0 | 2 |
| The document is not that of before | 0 | 0 |
<!-- end -->

Hancom's program is the reference for these documents. Each of them has its PDF or its number of pages. The documents with edits
have text of all types, and HWP for Mac opened them and made the PDFs:

<!-- table correctness-hancom -->
| The same as Hancom's program | Documents | rhwp | rocket-hwp |
| --- | ---: | ---: | ---: |
| Number of pages, samples with a PDF | 812 | 810 (99.8 %) | 810 (99.8 %) |
| Number of pages, in HWP for Mac | 89 | 87 (97.8 %) | 87 (97.8 %) |
| The same after one letter at the start | 89 | 32 (36.0 %) | 48 (53.9 %) |
| Number of pages, public documents, large documents and all functions | 108 | 85 (78.7 %) | 104 (96.3 %) |
| The same after a save as HWP | 108 | 87 (80.6 %) | 104 (96.3 %) |
| The same after a save as HWPX | 108 | 87 (80.6 %) | 104 (96.3 %) |
| Lines on the correct page, of 376,458 | – | 370,161 (98.3 %) | 373,215 (99.1 %) |
| Number of pages, documents with edits | 14 | 9 (64.3 %) | 9 (64.3 %) |
| Characters on no page, of 90,897 in these documents | – | 296 | 259 |
| Characters on another page, of 90,897 | – | 21,418 | 15,053 |
<!-- end -->

[The README](../README.md#layout) compares the place of each line with the PDFs of Hancom's program.

## Files

| Name in the tables | File |
| --- | --- |
| Korean exam, exam paper | `samples/exam_kor.hwp` |
| K-water request | `samples/k-water-rfp-2024.hwp` |
| Analysis with long tables | `samples/76076_regulatory_analysis.hwp` |
| Taxi report | `samples/issue10486/cheongju-taxi-report-173p.hwp` |
| Waste plan | `samples/issue10455/cheonan-waste-plan-full-252p.hwp` |
| One giant table | `samples/issue1949_giant_cell_nested_tables_perf.hwp` |
