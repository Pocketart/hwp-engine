# Speed compared with rhwp and HWP for Mac

This page compares three programs on one Mac: rhwp, this fork, and Hancom Office HWP for Mac. All times are medians in
milliseconds, and a smaller number is better. `A → B` means rhwp → this fork. A bold number is more than 5 % faster.
The numbers are targets for later work too, so the page also shows the cases that are slow, that fail or that are not supported.

For the changes that made this fork faster, see [FORK.md](../FORK.md#speed).

## Test conditions

| | |
| --- | --- |
| Date | 2 January 2027. The times of rhwp and HWP in the sections 2 to 7 are from 31 December 2026 |
| Computer | Apple M2 Max, 32 GB, macOS 27.3.1 |
| HWP | Hancom Office HWP for Mac 12.30.0, started again before each of 3 rounds in section 2. The window has 1510 × 984 points |
| rhwp | `915ddb6e8aebd2ff147a14e280b38646f4939141` |
| This fork | `9c40f9254e` |
| Builds | WebAssembly packages for release. rhwp uses Rust 1.93.1, and this fork uses Rust 1.101.0 |
| Browser | Google Chrome 159.0.8154.113, without a window |

- The times of rhwp and HWP are saved from earlier runs on the same computer. Those programs do not change, so nobody measures them again.
- Each time is the median of three rounds or more. Each round starts the engine again. The work of section 1 has many steps, so one round is enough.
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
| **Open the document.** Open it with all its pages | 401 | 292 | 749 |
| **Type.** A letter and a new paragraph in text, and a letter in a table | 52 | 5.6 | 13 |
| **Format text.** Bold, color, size, font and more | 180 | 2.6 | 16 |
| **Edit tables.** A new table, a new row, a deleted row, and the undo of the table | 182 | 10 | 61 |
| **Paste and undo.** About two pages of text and tables | 103 | 59 | 50 |
| **Save.** Save it as HWP | 63 | 64 | 1,395 |
| **1,000 edits in one batch.** Words in text, words in cells, bold letters, and formats of all types | 831 | 159 | – |
| **20 people in one document.** All steps, one after the other | 37,450 | 2,177 | – |
<!-- end -->

## 1. A person at work

A person works in the finished editor, and types 200 words in a minute: 1,000 keys, in English and Korean, with mistakes and Return between
the paragraphs. All programs get the same keys at the same places. The work is in a new document and in existing ones:
a [plan with 252 pages](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), a [report with 214 pages](/samples/issue8480/prism-1130000-201100021.hwp), a [study](/samples/issue2559/1341000_research_report_footnotes.hwp), a [public notice](/samples/public/26_2027%EB%85%84%20%EA%B7%B8%EB%A6%B0%EB%B0%94%EC%9D%B4%EC%98%A4%20%EC%84%A0%EB%8F%84%EA%B8%B0%EC%97%85%20%EC%9C%A1%EC%84%B1%EC%A7%80%EC%9B%90%20%EA%B3%B5%EA%B3%A0%EB%AC%B8.hwp), an [exam with two columns](/samples/exam_math.hwp), a [press release](/samples/issue6797/156160455-social-pig-farm-income.hwp), a [form](/samples/public/11_%EB%B3%84%EC%B2%A81_2027%EB%85%84_%EB%AA%A8%EB%91%90%EC%9D%98_%EC%B0%BD%EC%97%85_%ED%94%84%EB%A1%9C%EC%A0%9D%ED%8A%B8_%EB%A9%98%ED%86%A0%EA%B8%B0%EA%B4%80_%EC%A6%9D%EB%B9%99%EC%84%9C%EB%A5%98%EC%96%91%EC%8B%9D.hwp), and four others.
`measure/work/scenes.mjs` has all texts and places.

The time is from the key or the click to the first picture on the screen that shows the result. For the editors, Chrome gives this time. For HWP,
macOS gives it with each picture of the window.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/work-faster-dark.svg">
  <img src="charts/work-faster-light.svg" alt="How many times faster than rhwp this fork is for a person who types 200 words in a minute" width="100%">
</picture>

Half of the steps take less than the first number, and 95 % take less than the number in parentheses:

<!-- table work -->
| ms | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Type a letter | 26 (224) | 15 (22) | 21 (33) |
| Start a paragraph | 41 (2,742) | 19 (44) | 25 (203) |
| Format a selection | 58 (118) | 26 (41) | 41 (61) |
| Move or change text | 221 (654) | 40 (88) | 30 (64) |
| Mixed work, 3 minutes | 21 (704) | 14 (22) | 20 (35) |
| Paste a table | 98 (548) | 69 (168) | 52 (69) |
| Paste a photo in a cell | **failed** | 61 (75) | 229 (405) |
| Open, go to page 146, type | 3,069 (5,204) | 1,594 (2,120) | 1,201 (1,201) |
<!-- end -->

- A short time is not enough at this speed. The next key comes after 60 ms, so letters wait if one of them needs more. In rhwp, 276 of 3,599
  letters needed more than 100 ms, and 3 here.
- HWP is faster to open the plan, to move text, and to paste a table. It opened the plan one time, and the editors did it three times.
- If a program cannot do a step, it has no time.

**On a processor that is four times slower**, rhwp falls behind and does not recover before the person stops. HWP has no such number, because
nobody can make its processor slower.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/work-slow-dark.svg">
  <img src="charts/work-slow-light.svg" alt="The same work on a processor that is four times slower: rhwp and rocket-hwp" width="100%">
</picture>

<!-- table work-slow -->
| ms | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Type a letter | 15,840 (21,180) | 30 (597) |
| Start a paragraph | 12,250 (14,520) | 607 (983) |
| Format a selection | 361 (398) | 72 (158) |
| Move or change text | 789 (2,575) | 98 (288) |
| Mixed work, 3 minutes | 5,865 (8,647) | 40 (128) |
| Paste a table | 213 (213) | 101 (101) |
| Paste a photo in a cell | **failed** | 121 (177) |
| Open, go to page 146, type | 18,580 (18,580) | 6,621 (6,621) |
<!-- end -->

**The longest time without an answer.** In this time, the page takes no key and no click:

<!-- table work-pauses -->
| ms | Normal | Slow processor |
| --- | ---: | ---: |
| Write paragraphs | 2,935 → **70** | 22,180 → **1,657** |
| Format a selection | 246 → **89** | 974 → **229** |
| Move and change text | 10,030 → **89** | 40,270 → **353** |
| Three minutes of mixed work | 3,928 → **257** | 8,990 → **974** |
| Open, go to page 146, type | 1,519 → **532** | 6,098 → **2,096** |
| Copy and paste tables | 782 → **180** | 224 → **115** |
| A table of 40 photos | 983 → **525** | 850 → **470** |
<!-- end -->

**Return in an [exam with two columns](/samples/exam_math.hwp).** Each Return moves the equations and the other column:

<!-- table work-returns -->
| Return in the exam with two columns, ms | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| English text, Return 1 | 39 | 19 | 26 |
| English text, Return 2 | 35 | 15 | 24 |
| English text, Return 3 | 37 | 19 | 25 |
| Korean text, Return 1 | 41 | 18 | 25 |
| Korean text, Return 2 | 41 | 17 | 26 |
| Korean text, Return 3 | 46 | 22 | 32 |
<!-- end -->

**What the editors cannot do.** The work also looks at the result of each step, and at the saved file. "–" means that the work did not find this
fault. Because rhwp cannot paste a photo into a cell, the work stops there and finds no later fault.

<!-- table work-failed -->
| What the program cannot do | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Select a word with a double click | **failed** | **failed** |
| Use the keys after a choice in the list of the line spacing | **failed** | **failed** |
| Select a paragraph with a triple click | **failed** | **failed** |
| Place the text from top to bottom in all cells of a block, only in the cell with the caret | **failed** | **failed** |
| Keep the notes of a text that comes from another document. Each note becomes a new line | **failed** | **failed** |
| Keep superscript letters of a table that comes from another document | **failed** | **failed** |
| Keep the lines, widths, fills and places of the cells of a table that comes from another document | – | **failed** |
| Leave the caret in the cell after Delete removes a photo. The caret goes below the table | – | **failed** |
| Go to the next cell with Tab directly after a Korean syllable. The caret goes over one cell | **failed** | – |
| Move the text below a table in a cell when this table grows. Both texts are at the same place | **failed** | – |
| Format a block of cells with the keys | **failed** | – |
| Add a row with Control and Return | **failed** | – |
| Paste cells over other cells. They become a table in one cell | **failed** | – |
| Set the caret in a large table that it pasted into a cell. The click goes to the text below the table | **failed** | – |
| Show all of a table of a full page in a cell. Its end is below the paper | **failed** | – |
| Keep the exact size and the font of the Latin letters of a table that comes from another document | **failed** | – |
| Divide a table of three pages that comes from another document. Its end is below the paper | **failed** | – |
| Paste a table into a cell. The cell does not grow, and the table covers its text | **failed** | – |
| Paste a photo into a cell. The photo is as wide as the page and lies over the table, and the caret leaves the cell | **failed** | – |
<!-- end -->

<details>
<summary>All steps, and each format</summary>

<!-- table work-formats -->
| Median, ms | rhwp | rocket-hwp |
| --- | ---: | ---: |
| bold | 104 | 35 |
| italic | 92 | 26 |
| underline | 86 | 26 |
| strikethrough | 94 | 26 |
| color | 51 | 24 |
| highlight | 88 | 25 |
| larger | 95 | 28 |
| larger again | 102 | 27 |
| smaller | 94 | 26 |
| font | 96 | 29 |
| left | 97 | 23 |
| justify | 98 | 23 |
| center | 90 | 26 |
| right | 86 | 27 |
| line spacing | 88 | 23 |
| cells | 224 | 55 |
<!-- end -->

<!-- table work-kinds -->
| ms | Steps | Median | 95 % take less than | Slowest |
| --- | ---: | ---: | ---: | ---: |
| Write paragraphs: letter | 3599 → 3599 | 26 → **15** | 224 → **22** | 2,967 → **106** |
| Write paragraphs: new paragraph | 36 → 35 | 41 → **19** | 2,742 → **44** | 2,789 → **48** |
| Write paragraphs: new table | 1 → 1 | 127 → **52** | 127 → **52** | 127 → **52** |
| Write paragraphs: click | 5 → 5 | 40 → 45 | 57 → **51** | 57 → **51** |
| Write paragraphs: fast letter | 176 → 176 | 19 → **13** | 1,917 → **21** | 2,265 → **23** |
| Format a selection: select | 16 → 14 | 16 → **13** | 35 → 35 | 35 → 35 |
| Format a selection: format | 171 → 171 | 90 → **26** | 121 → **43** | 233 → **72** |
| Format a selection: take back | 50 → 50 | 48 → **23** | 78 → **39** | 80 → **41** |
| Format a selection: click | 1 → 1 | 16 → 16 | 16 → 16 | 16 → 16 |
| Format a selection: undo | 96 → 96 | 105 → **26** | 158 → **36** | 161 → **62** |
| Move and change text: select | 2 → 2 | 32 → 34 | 32 → 34 | 32 → 34 |
| Move and change text: edit | 12 → 11 | 221 → **40** | 654 → **88** | 654 → **88** |
| Move and change text: click | 5 → 5 | 16 → 16 | 17 → 516 | 17 → 516 |
| Move and change text: letter | 81 → 81 | 7,722 → **16** | 9,806 → **21** | 10,030 → **90** |
| Move and change text: undo | 10 → 10 | 209 → **32** | 214 → **40** | 214 → **40** |
| Move and change text: redo | 10 → 10 | 212 → **31** | 213 → **45** | 213 → **45** |
| Three minutes of mixed work: click | 18 → 21 | 17 → 17 | 45 → 51 | 45 → 518 |
| Three minutes of mixed work: new paragraph | 25 → 32 | 737 → **38** | 2,017 → **78** | 2,065 → **79** |
| Three minutes of mixed work: letter | 1838 → 2274 | 21 → **14** | 704 → **21** | 3,921 → **87** |
| Three minutes of mixed work: format | 13 → 16 | 593 → **47** | 790 → **246** | 790 → **246** |
| Three minutes of mixed work: edit | 12 → 16 | 587 → **43** | 592 → **51** | 592 → **51** |
| Open, go to page 146, type: open | 3 → 3 | 2,579 → **1,165** | 4,773 → **1,685** | 4,773 → **1,685** |
| Open, go to page 146, type: go to the page | 3 → 3 | 26 → **19** | 58 → **50** | 58 → **50** |
| Open, go to page 146, type: click | 3 → 3 | 433 → **386** | 434 → **402** | 434 → **402** |
| Open, go to page 146, type: first letter | 3 → 3 | 31 → **25** | 38 → **35** | 38 → **35** |
| Open, go to page 146, type: all | 3 → 3 | 3,069 → **1,594** | 5,204 → **2,120** | 5,204 → **2,120** |
| Open, go to page 146, type: letter | 39 → 39 | 22 → **14** | 40 → **20** | 66 → **38** |
| Copy and paste tables: paste | 10 → 11 | 98 → **69** | 548 → **168** | 548 → **168** |
| Copy and paste tables: undo | 20 → 21 | 73 → **27** | 764 → **167** | 764 → **175** |
| Copy and paste tables: redo | 20 → 21 | 75 → **27** | 780 → **98** | 780 → **109** |
| Copy and paste tables: select | 1 → 1 | 17 → 16 | 17 → 16 | 17 → 16 |
| Copy and paste tables: paste: text with notes, two tables and two pictures | 1 → 1 | 175 → **120** | 175 → **120** | 175 → **120** |
| Copy and paste tables: click | 5 → 5 | 18 → **17** | 34 → **19** | 34 → **19** |
| Copy and paste tables: letter in the new table | 9 → 10 | 60 → **28** | 428 → **37** | 428 → **37** |
| Copy and paste tables: paste: a table with a picture and tables in it below itself | 1 → 1 | 69 → **36** | 69 → **36** | 69 → **36** |
| Copy and paste tables: paste: a table with a picture and tables in it into a cell | 1 → 1 | 98 → 106 | 98 → 106 | 98 → 106 |
| Copy and paste tables: paste: a table with a picture and tables in it into the press release | 1 → 1 | 103 → **92** | 103 → **92** | 103 → **92** |
| Copy and paste tables: paste: a table of three pages below itself | 1 → 1 | 145 → **69** | 145 → **69** | 145 → **69** |
| Copy and paste tables: paste: a table of three pages into the report of 252 pages | 1 → 1 | 548 → **168** | 548 → **168** | 548 → **168** |
| Copy and paste tables: paste: a table of 5 x 8 cells below itself | 1 → 1 | 63 → **26** | 63 → **26** | 63 → **26** |
| Copy and paste tables: paste: a table of 5 x 8 cells into a cell | 1 → 1 | 64 → **40** | 64 → **40** | 64 → **40** |
| Copy and paste tables: paste: a table of 5 x 8 cells into the press release | 1 → 1 | 61 → **43** | 61 → **43** | 61 → **43** |
| Copy and paste tables: paste: a table of 5 x 8 cells into the report of 214 pages | 1 → 1 | 240 → **150** | 240 → **150** | 240 → **150** |
| Copy and paste tables: paste: a block of cells | – → 1 | **failed** → 47 | **failed** → 47 | **failed** → 47 |
| A table of 40 photos: click | 1 → 13 | 51 → **17** | 51 → 53 | 51 → 53 |
| A table of 40 photos: new table | 1 → 1 | 696 → **128** | 696 → **128** | 696 → **128** |
| A table of 40 photos: photo | – → 53 | **failed** → 61 | **failed** → 75 | **failed** → 81 |
| A table of 40 photos: new paragraph | – → 50 | **failed** → 40 | **failed** → 54 | **failed** → 76 |
| A table of 40 photos: caption letter | – → 1930 | **failed** → 14 | **failed** → 23 | **failed** → 34 |
| A table of 40 photos: save | – → 2 | **failed** → 495 | **failed** → 495 | **failed** → 495 |
| A table of 40 photos: save as HWPX | – → 2 | **failed** → 453 | **failed** → 453 | **failed** → 453 |
| A table of 40 photos: open | – → 2 | **failed** → 1,120 | **failed** → 1,120 | **failed** → 1,120 |
| A table of 40 photos: select | – → 3 | **failed** → 9.7 | **failed** → 16 | **failed** → 16 |
| A table of 40 photos: format | – → 6 | **failed** → 51 | **failed** → 235 | **failed** → 235 |
| A table of 40 photos: edit | – → 3 | **failed** → 120 | **failed** → 125 | **failed** → 125 |
| A table of 40 photos: undo | – → 17 | **failed** → 48 | **failed** → 425 | **failed** → 425 |
| A table of 40 photos: redo | – → 17 | **failed** → 39 | **failed** → 437 | **failed** → 437 |
| A table of 40 photos: paste | – → 2 | **failed** → 169 | **failed** → 169 | **failed** → 169 |
| A table of 40 photos: paste: the table of photos below itself | – → 2 | **failed** → 169 | **failed** → 169 | **failed** → 169 |
<!-- end -->

</details>

## 2. Common edits in the three programs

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
| Open the document | 401 | 301 | 473 |
| A letter | 27 | 12 | 11 |
| A new paragraph | 26 | 16 | 14 |
| Undo the new paragraph | 26 | 16 | 23 |
| Bold, 3 letters | 43 | 16 | 14 |
| Paste about two pages | 39 | 19 | 38 |
| Undo the paste | 60 | 16 | 45 |
| A letter in a table | 27 | 16 | 12 |
| Bold in a table, 3 letters | 42 | 15 | 16 |
| Underline in a table, 3 letters | 42 | 14 | 15 |
| Larger letters in a table, 3 letters | 41 | 15 | 23 |
| A new row | 39 | 11 | 32 |
| Delete the row | 39 | 12 | 29 |
| A new table, 8 × 4 | 39 | 13 | 124 |
| Undo the new table | 56 | 12 | 103 |
| Save as HWP | 18 | 11 | 791 |
| Save as HWPX | 422 | 24 | – |
| Draw all pages as SVG | 1,432 | 808 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-water-faster-dark.svg">
  <img src="charts/program-water-faster-light.svg" alt="How many times faster than rhwp this fork is in the K-water request" width="100%">
</picture>

<!-- table program-water -->
| [K-water request](/samples/k-water-rfp-2024.hwp), 27 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 125 | 112 | 384 |
| A letter | 8.5 | 3.9 | 11 |
| A new paragraph | 17 | 7.4 | 13 |
| Undo the new paragraph | 20 | 7.4 | 21 |
| Bold, 3 letters | 37 | 7.3 | 13 |
| Paste about two pages | 21 | 9.7 | 51 |
| Undo the paste | 37 | 11 | 38 |
| A letter in a table | 26 | 8.0 | 12 |
| Bold in a table, 3 letters | 39 | 11 | 16 |
| Underline in a table, 3 letters | 39 | 7.8 | 16 |
| Larger letters in a table, 3 letters | 40 | 12 | 25 |
| A new row | 42 | 11 | 31 |
| Delete the row | 42 | 11 | 28 |
| A new table, 8 × 4 | 34 | 7.7 | 114 |
| Undo the new table | 37 | 6.8 | 94 |
| Save as HWP | 11 | 17 | 324 |
| Save as HWPX | 87 | 28 | – |
| Draw all pages as SVG | 334 | 211 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-taxi-faster-dark.svg">
  <img src="charts/program-taxi-faster-light.svg" alt="How many times faster than rhwp this fork is in the taxi report" width="100%">
</picture>

<!-- table program-taxi -->
| [Taxi report](/samples/issue10486/cheongju-taxi-report-173p.hwp), 173 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 404 | 298 | 633 |
| A letter | 34 | 4.0 | 12 |
| A new paragraph | 45 | 8.8 | 14 |
| Undo the new paragraph | 44 | 9.0 | 23 |
| Bold, 3 letters | 149 | 8.4 | 14 |
| Paste about two pages | 49 | 37 | 53 |
| Undo the paste | 143 | 51 | 46 |
| A letter in a table | 39 | 6.1 | 12 |
| Bold in a table, 3 letters | 152 | 11 | 16 |
| Underline in a table, 3 letters | 153 | 6.3 | 16 |
| Larger letters in a table, 3 letters | 153 | 11 | 26 |
| A new row | 150 | 9.6 | 34 |
| Delete the row | 149 | 9.9 | 31 |
| A new table, 8 × 4 | 147 | 9.0 | 124 |
| Undo the new table | 152 | 9.4 | 123 |
| Save as HWP | 43 | 44 | 771 |
| Save as HWPX | 308 | 128 | – |
| Draw all pages as SVG | 1,619 | 1,116 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-waste-faster-dark.svg">
  <img src="charts/program-waste-faster-light.svg" alt="How many times faster than rhwp this fork is in the waste plan" width="100%">
</picture>

<!-- table program-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 401 | 292 | 749 |
| A letter | 50 | 3.5 | 11 |
| A new paragraph | 55 | 10 | 14 |
| Undo the new paragraph | 55 | 10 | 26 |
| Bold, 3 letters | 179 | 9.8 | 16 |
| Paste about two pages | 58 | 52 | 53 |
| Undo the paste | 183 | 68 | 48 |
| A letter in a table | 51 | 4.9 | 13 |
| Bold in a table, 3 letters | 180 | 9.8 | 15 |
| Underline in a table, 3 letters | 181 | 5.0 | 15 |
| Larger letters in a table, 3 letters | 180 | 9.7 | 25 |
| A new row | 179 | 9.7 | 34 |
| Delete the row | 179 | 9.0 | 29 |
| A new table, 8 × 4 | 179 | 11 | 124 |
| Undo the new table | 189 | 12 | 114 |
| Save as HWP | 63 | 64 | 1,395 |
| Save as HWPX | 481 | 194 | – |
| Draw all pages as SVG | 2,428 | 1,766 | – |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/program-giant-faster-dark.svg">
  <img src="charts/program-giant-faster-light.svg" alt="How many times faster than rhwp this fork is in the giant table" width="100%">
</picture>

<!-- table program-giant -->
| [One giant table](/samples/issue1949_giant_cell_nested_tables_perf.hwp), 115 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 706 | 309 | 543 |
| A letter | 254 | 5.6 | 20 |
| A new paragraph | 254 | 34 | 27 |
| Undo the new paragraph | 252 | 34 | 93 |
| Bold, 3 letters | 252 | 33 | 27 |
| Paste about two pages | 266 | 31 | 115 |
| Undo the paste | 247 | 28 | 105 |
| Save as HWP | 84 | 32 | 124 |
| Save as HWPX | 92 | 45 | – |
| Draw all pages as SVG | 814 | 552 | – |
<!-- end -->

**What it shows.**

- This fork is faster than rhwp in every row but one. To save as HWP takes the same time in the long documents, and longer in the K-water
  request: 11 ms in rhwp, and 17 ms here.
- It is faster than HWP when it opens or saves a document, and when it changes a table. In the waste plan, a new table is more than
  10 times faster, a letter and an underline in a table more than 2 times, and a new row more than 3 times.
- In the taxi report and the waste plan, it is also faster than HWP for a new paragraph and bold letters.
- HWP is faster for a new paragraph and for bold letters in the giant table: 27 ms, and 34 ms here.
- It is also a little faster in the exam paper, for example 11 ms for a letter, and 12 ms here. The page is full of small letters.
- HWP is faster for the undo of a large paste in the waste plan: 48 ms, and 68 ms here.
- The first paste after a format measures all tables again: about 50 ms in the waste plan.

**The time of a letter depends on its place.** If the letter moves no line, this fork keeps all pages. It makes the pages of the section again
if a line moves, or if the paragraph has a table, or an object that does not stand in the line. This table has the first plain text on 40 pages from the start to the end of each document, or on all pages of a shorter one:

<!-- table letters -->
| A letter on many pages | Median | 90 % take less than | Slowest | Pages with more than 16.7 ms |
| --- | ---: | ---: | ---: | ---: |
| [Korean exam](/samples/exam_kor.hwp), 20 pages | 25 → **9.7** | 55 → **18** | 169 → **24** | 19 of 20 → 2 of 20 |
| [K-water request](/samples/k-water-rfp-2024.hwp), 27 pages | 17 → **4.2** | 22 → **7.5** | 26 → **8.0** | 11 of 24 → 0 of 24 |
| [Taxi report](/samples/issue10486/cheongju-taxi-report-173p.hwp), 173 pages | 36 → **4.4** | 40 → **5.9** | 42 → **9.6** | 25 of 27 → 0 of 29 |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 15 → **5.1** | 54 → **7.1** | 57 → **10** | 14 of 34 → 0 of 33 |
<!-- end -->

## 3. One edit in the editor

An editor shows the changed line first and breaks the pages after it. "Visible" is the time until the new letter is on the screen. "With all
pages" is the time until all page breaks are correct too.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/speed-waste-faster-dark.svg">
  <img src="charts/speed-waste-faster-light.svg" alt="How many times faster than rhwp this fork shows an edit in the waste plan" width="100%">
</picture>

<!-- table speed -->
| ms | [Exam paper, two columns](/samples/exam_kor.hwp), 20 pages | [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages |
| --- | ---: | ---: | ---: |
| Open the document | 81 → **50** | 167 → **79** | 329 → **221** |
| Open it and show page 1 | 141 → **88** | 184 → **91** | 338 → **231** |
| A letter in plain text, visible | 17 → **13** | 1.1 → **0.5** | 6.3 → 6.1 |
| A letter in plain text, with all pages | 27 → **13** | 48 → **0.5** | 50 → **6.1** |
| A letter in a long table, visible | 23 → **19** | 7.6 → **6.1** | 9.9 → **7.7** |
| A letter in a long table, with all pages | 27 → **19** | 59 → **6.1** | 54 → **13** |
| A letter in a table in a table, visible | 53 → **20** | 52 → **3.6** | – |
| A letter in a table in a table, with all pages | 53 → **22** | 53 → **3.6** | – |
| A new row in a table | 17 → **8.8** | 151 → **9.9** | 178 → **14** |
| Paint a page | 11 → **9.3** | 0.6 → 0.6 | 3.5 → **3.3** |
| Paint one line of a page | 4.0 → **0.4** | 0.2 → **0.1** | 2.5 → **0.3** |
<!-- end -->

## 4. Formats of letters

Each format changes three letters, at five places near the middle of the document. All pages are correct after each format. The first row is a
separate case, because the first edit of an opened file does more work. The last row puts 1,000 formats of all types evenly in the document,
and makes the pages one time at the end. They were measured in Node.js.

The times of HWP are for three letters on one page, as in [section 2](#2-common-edits-in-the-three-programs). They include its window, and the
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
| Bold, the first edit after the file is opened | 26 → **4.5** | 10 → **3.7** | – |
| Bold | 26 → **1.3** | 10.0 → **1.3** | 14 |
| Italic | 27 → **1.3** | 10 → **1.3** | 14 |
| Underline | 27 → **0.1** | 10.0 → **0.1** | 13 |
| Strikethrough | 27 → **0.1** | 10 → **0.09** | – |
| Highlight | 27 → **0.1** | 10 → **0.08** | – |
| Color of the text | 27 → **0.1** | 10 → **0.08** | 16 |
| Larger letters | 28 → **1.5** | 11 → **2.7** | 15 |
| Smaller letters | 28 → **1.5** | 11 → **2.6** | 14 |
| A font of the document | 27 → **1.3** | 10 → **1.3** | – |
| A new font | 28 → **1.4** | 11 → **1.5** | 13 |
| Superscript | 27 → **1.4** | 10 → **1.3** | 14 |
| Narrow letters | 28 → **1.4** | 11 → **1.3** | 13 |
| More space between letters | 28 → **1.3** | 11 → **1.3** | 12 |
| Plain letters again | 27 → **1.3** | 10 → **1.3** | – |
| 1,000 formats of all types in one batch | 2,076 → **85** | 2,136 → **64** | – |
<!-- end -->

<!-- table formats-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | In plain text | In a table cell |
| --- | ---: | ---: |
| Bold, the first edit after the file is opened | 139 → **19** | 140 → **31** |
| Bold | 138 → **1.4** | 139 → **1.8** |
| Italic | 138 → **1.0** | 139 → **2.4** |
| Underline | 139 → **1.0** | 139 → **2.4** |
| Strikethrough | 139 → **1.1** | 139 → **2.3** |
| Highlight | 139 → **1.1** | 139 → **2.3** |
| Color of the text | 139 → **1.0** | 139 → **2.4** |
| Larger letters | 139 → **1.1** | 139 → **2.5** |
| Smaller letters | 139 → **1.9** | 139 → **2.6** |
| A font of the document | 139 → **1.1** | 139 → **2.4** |
| A new font | 140 → **1.1** | 140 → **2.9** |
| Superscript | 139 → **1.1** | 140 → **2.5** |
| Narrow letters | 139 → **1.1** | 140 → **2.6** |
| More space between letters | 140 → **1.1** | 140 → **2.5** |
| Plain letters again | 139 → **1.1** | 139 → **2.4** |
| 1,000 formats of all types in one batch | 1,550 → **80** | 1,835 → **111** |
<!-- end -->

<!-- table formats-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | In plain text | In a table cell | HWP for Mac, in plain text |
| --- | ---: | ---: | ---: |
| Bold, the first edit after the file is opened | 181 → **43** | 177 → **74** | – |
| Bold | 181 → **4.6** | 181 → **4.6** | 16 |
| Italic | 181 → **4.7** | 181 → **4.8** | 15 |
| Underline | 181 → **0.2** | 180 → **0.2** | 15 |
| Strikethrough | 181 → **0.2** | 179 → **0.1** | – |
| Highlight | 180 → **0.2** | 180 → **0.2** | – |
| Color of the text | 180 → **0.2** | 180 → **0.1** | 18 |
| Larger letters | 181 → **5.0** | 180 → **5.1** | 18 |
| Smaller letters | 180 → **4.9** | 180 → **5.0** | 17 |
| A font of the document | 180 → **4.8** | 179 → **4.7** | – |
| A new font | 182 → **5.0** | 180 → **5.1** | 14 |
| Superscript | 179 → **4.7** | 179 → **4.8** | 16 |
| Narrow letters | 180 → **4.9** | 180 → **5.0** | 14 |
| More space between letters | 179 → **4.9** | 180 → **5.0** | 15 |
| Plain letters again | 179 → **4.7** | 179 → **4.9** | – |
| 1,000 formats of all types in one batch | 2,115 → **180** | 2,027 → **256** | – |
<!-- end -->

**What it shows.** In the waste plan, a format takes about 5 ms, and about 180 ms in rhwp. An underline, a strikethrough, a highlight or a color
moves no letter, so it takes 0.2 ms in plain text and in a cell. In the analysis, it takes 1 to 2.4 ms, because the engine
rounds the width of each group of letters. HWP takes 14 to 18 ms for each format in the waste plan, so this fork is faster for all of them.

## 5. An agent that makes many edits

The edits lie evenly in the document. They were measured in Node.js, as on a server. "One edit" has correct pages after each of 100 edits. The
batch makes the pages one time at the end.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-exam-faster-dark.svg">
  <img src="charts/agent-exam-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the Korean exam" width="100%">
</picture>

<!-- table agent-exam -->
| [Korean exam](/samples/exam_kor.hwp), 20 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 9.9 → **1.1** | 11 → **6.4** | 35 → **17** | 202 → **66** | 2,176 → **511** |
| A word in a table cell | 8.1 → **1.3** | 22 → **7.6** | 129 → **27** | 908 → **65** | 13,240 → **873** |
| Bold letters | 26 → **1.3** | 28 → **4.4** | 94 → **15** | 874 → **52** | 8,891 → **408** |
| Formats of all types | 27 → **1.1** | 29 → **4.6** | 137 → **21** | 2,080 → **84** | 55,750 → **772** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-analysis-faster-dark.svg">
  <img src="charts/agent-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the analysis with long tables" width="100%">
</picture>

<!-- table agent-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 49 → **1.5** | 50 → **18** | 57 → **22** | 121 → **46** | 1,093 → **318** |
| A word in a table cell | 50 → **2.1** | 95 → **31** | 221 → **54** | 751 → **95** | 6,135 → **421** |
| Bold letters | 140 → **1.4** | 144 → **18** | 118 → **24** | 761 → **53** | 7,027 → **341** |
| Formats of all types | 141 → **1.5** | 150 → **18** | 149 → **26** | 1,347 → **73** | 13,760 → **484** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/agent-waste-faster-dark.svg">
  <img src="charts/agent-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for 1,000 edits in one batch in the waste plan" width="100%">
</picture>

<!-- table agent-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | One edit, all pages correct | The slowest of 100 edits | 100 edits in one batch | 1,000 edits in one batch | 10,000 edits in one batch |
| --- | ---: | ---: | ---: | ---: | ---: |
| A word in plain text | 46 → **0.06** | 49 → **43** | 58 → **50** | 143 → **96** | 928 → **388** |
| A word in a table cell | 49 → **5.4** | 102 → **76** | 267 → **170** | 1,142 → **283** | 9,567 → **1,094** |
| Bold letters | 182 → **4.8** | 186 → **43** | 174 → **57** | 1,349 → **129** | 14,210 → **808** |
| Formats of all types | 182 → **4.9** | 189 → **44** | 220 → **62** | 2,155 → **180** | 49,050 → **1,308** |
<!-- end -->

**What it shows.** A batch of 1,000 formats is 12 to 25 times faster than in rhwp. One format takes about 5 ms in the waste plan, and about 180 ms in rhwp. A batch of words in plain text gains least in the waste plan:
143 → 98 ms. The first edit after the file is opened still measures all tables. So the slowest edit in a cell of the waste plan gains less than the others: 102 → 75 ms.

## 6. Several people in one document

One engine holds the document, and the edits of the people arrive in turns. All pages are correct after each edit.

### People who type

<!-- table people-exam -->
| [Korean exam](/samples/exam_kor.hwp), 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 10.0 → **0.05** | 9.6 → **0.05** | 9.8 → **0.04** | 9.8 → **0.04** |
| The slowest letter | 11 → **4.0** | 11 → **3.9** | 10 → **4.0** | 10 → **4.2** |
| One letter of each person in one batch | 9.8 → **1.3** | 14 → **2.5** | 18 → **5.8** | 20 → **7.2** |
<!-- end -->

<!-- table people-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 48 → **0.03** | 48 → **0.05** | 48 → **0.01** | 48 → **0.02** |
| The slowest letter | 53 → **17** | 51 → **18** | 61 → **18** | 53 → **20** |
| One letter of each person in one batch | 47 → **1.0** | 49 → **10** | 47 → **13** | 52 → **15** |
<!-- end -->

<!-- table people-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **0.07** | 47 → **0.03** | 48 → **0.03** | 48 → **0.02** |
| The slowest letter | 50 → **43** | 57 → **42** | 61 → **43** | 57 → **42** |
| One letter of each person in one batch | 47 → **4.4** | 47 → **27** | 47 → **36** | 50 → **44** |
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
| Type a letter | 10 → **0.06** | 9.7 → **0.05** | 9.8 → **0.05** | 9.9 → **0.05** |
| Delete a letter | 10 → **0.09** | 9.8 → **0.05** | 9.8 → **0.04** | 9.8 → **0.04** |
| Bold letters | 27 → **1.8** | 26 → **3.8** | 26 → **1.3** | 27 → **1.3** |
| Italic, size, font and others | 26 → **1.3** | 27 → **1.3** | 27 → **0.1** | 27 → **1.1** |
| A new paragraph | 11 → **1.4** | 9.9 → **1.4** | 9.9 → **1.3** | 10 → **1.3** |
| Join two paragraphs | 10 → **1.3** | 9.9 → **1.1** | 9.8 → **1.1** | 10 → **1.0** |
| Make a table, 8 × 4 | 28 → **6.7** | 27 → **6.3** | 27 → **2.7** | 28 → **1.6** |
| A letter in the new table | 11 → **2.1** | 11 → **1.2** | 11 → **0.9** | 11 → **0.8** |
| Add a row | 28 → **1.8** | 27 → **1.6** | 27 → **1.4** | 29 → **1.5** |
| Delete the table | 26 → **1.3** | 26 → **1.1** | 26 → **1.1** | 27 → **1.0** |
| Put in a picture | 10 → **1.7** | 9.9 → **1.5** | 10.0 → **1.6** | 10 → **1.5** |
| Delete the picture | 26 → **1.3** | 26 → **1.2** | 27 → **1.1** | 29 → **1.2** |
| Copy three pages | 0.2 → **0.2** | 0.1 → 0.2 | 0.09 → 0.2 | 0.1 → 0.2 |
| Paste three pages | 26 → **9.1** | 25 → **9.1** | 25 → **6.1** | 32 → **8.0** |
| Delete the three pages | 11 → **1.6** | 10 → **1.6** | 11 → **1.7** | 18 → **3.0** |
| The slowest step | 29 → **9.1** | 27 → **9.1** | 29 → **9.1** | 50 → **9.8** |
| All steps, one after the other | 335 → **37** | 473 → **61** | 1,279 → **152** | 6,145 → **593** |
| All steps in one batch | 69 → **14** | 108 → **20** | 266 → **38** | 1,071 → **137** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-analysis-faster-dark.svg">
  <img src="charts/people-analysis-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the analysis with long tables" width="100%">
</picture>

<!-- table mixed-analysis -->
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp), 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 48 → **0.05** | 49 → **0.06** | 48 → **0.02** | 54 → **0.02** |
| Delete a letter | 47 → **0.08** | 48 → **0.05** | 48 → **0.02** | 49 → **0.02** |
| Bold letters | 140 → **1.6** | 141 → **15** | 136 → **1.2** | 141 → **1.5** |
| Italic, size, font and others | 143 → **1.3** | 140 → **1.6** | 135 → **1.1** | 142 → **1.7** |
| A new paragraph | 49 → **1.1** | 50 → **14** | 47 → **7.4** | 51 → **8.2** |
| Join two paragraphs | 48 → **1.0** | 48 → **13** | 48 → **5.6** | 53 → **6.7** |
| Make a table, 8 × 4 | 141 → **32** | 147 → **32** | 139 → **6.1** | 157 → **8.3** |
| A letter in the new table | 50 → **1.9** | 51 → **1.5** | 49 → **1.2** | 66 → **1.4** |
| Add a row | 141 → **1.7** | 146 → **15** | 138 → **1.7** | 159 → **2.3** |
| Delete the table | 142 → **1.0** | 140 → **1.5** | 141 → **1.0** | 151 → **2.4** |
| Put in a picture | 48 → **1.3** | 54 → **13** | 49 → **6.0** | 67 → **7.7** |
| Delete the picture | 143 → **1.0** | 148 → **2.5** | 142 → **1.1** | 159 → **2.0** |
| Copy three pages | 0.1 → **0.09** | 0.04 → 0.05 | 0.04 → 0.05 | 0.03 → 0.04 |
| Paste three pages | 54 → **3.4** | 53 → **14** | 55 → **8.1** | 69 → **9.5** |
| Delete the three pages | 49 → **1.4** | 55 → **14** | 50 → **6.6** | 67 → **12** |
| The slowest step | 143 → **32** | 150 → **32** | 145 → **32** | 174 → **33** |
| All steps, one after the other | 1,670 → **68** | 3,439 → **182** | 8,368 → **352** | 37,810 → **1,539** |
| All steps in one batch | 343 → **34** | 659 → **36** | 1,529 → **41** | 6,282 → **83** |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/people-waste-faster-dark.svg">
  <img src="charts/people-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for the steps of 20 people in the waste plan" width="100%">
</picture>

<!-- table mixed-waste -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 49 → **0.1** | 47 → **0.06** | 48 → **0.06** | 48 → **0.03** |
| Delete a letter | 48 → **0.1** | 47 → **0.03** | 48 → **0.07** | 47 → **0.03** |
| Bold letters | 181 → **5.6** | 182 → **28** | 184 → **5.1** | 180 → **5.1** |
| Italic, size, font and others | 180 → **4.6** | 181 → **4.1** | 185 → **0.2** | 183 → **4.7** |
| A new paragraph | 51 → **5.8** | 48 → **26** | 48 → **5.2** | 47 → **5.4** |
| Join two paragraphs | 48 → **4.6** | 47 → **5.2** | 49 → **5.3** | 48 → **5.3** |
| Make a table, 8 × 4 | 182 → **77** | 185 → **76** | 182 → **18** | 182 → **11** |
| A letter in the new table | 48 → **6.2** | 49 → **4.8** | 49 → **5.5** | 49 → **5.3** |
| Add a row | 183 → **5.2** | 184 → **4.8** | 184 → **6.0** | 186 → **6.0** |
| Delete the table | 185 → **9.2** | 183 → **23** | 185 → **11** | 183 → **9.4** |
| Put in a picture | 49 → **8.4** | 46 → **16** | 49 → **11** | 49 → **8.7** |
| Delete the picture | 184 → **7.2** | 182 → **8.3** | 184 → **8.8** | 185 → **7.1** |
| Copy three pages | 0.1 → **0.1** | 0.05 → 0.09 | 0.04 → 0.06 | 0.03 → 0.04 |
| Paste three pages | 55 → **15** | 54 → **9.4** | 55 → **19** | 64 → **9.0** |
| Delete the three pages | 49 → **9.2** | 49 → **17** | 50 → **12** | 59 → **7.2** |
| The slowest step | 185 → **77** | 185 → **76** | 190 → **76** | 208 → **75** |
| All steps, one after the other | 1,820 → **210** | 3,641 → **381** | 9,262 → **879** | 37,450 → **2,177** |
| All steps in one batch | 293 → **81** | 532 → **87** | 1,258 → **110** | 4,805 → **200** |
<!-- end -->

**What it shows.** Twenty people who do all steps in the waste plan need 37 seconds in rhwp and 2.2 seconds in this fork. In one batch, the same
steps take 4.8 seconds in rhwp and 0.2 seconds in this fork. The first new table is the slowest step: about 75 ms.

Most letters add no line. They keep all pages, so the median of a letter is below 0.1 ms. A letter that adds a line takes about 5 ms.

## 7. What fails, and what is not supported

These are the faults that the measurements of sections 5 and 6 found. "Saved and opened again" compares the number of pages before saving
with the number after the file was opened again.

<!-- table batch-failed -->
| Case | rhwp | rocket-hwp |
| --- | ---: | ---: |
| [Korean exam](/samples/exam_kor.hwp): 100 × a word in plain text, saved and opened again | **failed**: 21 pages become 22 | correct |
| [Korean exam](/samples/exam_kor.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 33 pages become 35 | correct |
| [Korean exam](/samples/exam_kor.hwp): a word in a table cell, pages that a batch makes different | **failed**: 3 of 23 | **failed**: 3 of 26 |
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp): 10,000 × a word in plain text, saved and opened again | **failed**: 109 pages become 110 | correct |
| [Analysis with long tables](/samples/76076_regulatory_analysis.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 128 pages become 127 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × a word in plain text, saved and opened again | **failed**: 255 pages become 256 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × a word in plain text, saved and opened again | **failed**: 313 pages become 314 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × a word in plain text, saved and opened again | **failed**: 392 pages become 395 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × a word in a table cell, saved and opened again | **failed**: 257 pages become 252 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × a word in a table cell, saved and opened again | **failed**: 285 pages become 259 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × a word in a table cell, saved and opened again | **failed**: 323 pages become 268 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 100 × formats of all types, saved and opened again | **failed**: 255 pages become 254 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 1,000 × formats of all types, saved and opened again | **failed**: 290 pages become 281 | correct |
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp): 10,000 × formats of all types, saved and opened again | **failed**: 363 pages become 348 | correct |
<!-- end -->

<!-- table batch-limits -->
| What a program for agents and groups needs | rhwp | rocket-hwp |
| --- | ---: | ---: |
| A batch with a wrong edit is taken back as a whole | **not supported**: the edits before the wrong one stay | **not supported**: the edits before the wrong one stay |
| A page can be drawn while a batch is open | yes, with the new text | yes, with the new text |
| Undo of one person keeps the later work of another person | **not supported**: a saved state restores the full document, so the later work is lost | **not supported**: a saved state restores the full document, so the later work is lost |
| Two different edits of the same place are merged | **not supported**: the engine has no function for it, the caller must put the edits in an order | **not supported**: the engine has no function for it, the caller must put the edits in an order |
<!-- end -->

## 8. Correctness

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
