# Speed compared with rhwp and HWP for Mac

This page compares three programs on one Mac: rhwp, this fork, and Hancom Office HWP for Mac. All times are medians in
milliseconds, and a smaller number is better. `A → B` means rhwp → this fork. A bold number is more than 5 % faster.
The numbers are targets for later work too, so the page also shows the cases that are slow, that fail or that are not supported.

For the changes that made this fork faster, see [FORK.md](../FORK.md#speed).

## Test conditions

| | |
| --- | --- |
| Date | 30 December 2026 |
| Computer | Apple M2 Max, 32 GB, macOS 27.3.1 |
| HWP | Hancom Office HWP for Mac 12.30.0 |
| rhwp | `915ddb6e8aebd2ff147a14e280b38646f4939141` |
| This fork | `7123cacfed` |
| Builds | WebAssembly packages for release, Rust 1.93.1, the same settings for both |
| Browser | Google Chrome 159.0.8154.113, without a window |

- The two versions of the engine take turns, so a slower moment of the computer reaches both.
- Programs of the desktop stayed open, also CleanMyMac, which used one processor core for a part of the time. No build and no test ran.
- [docs/BUILDING.md](BUILDING.md#measure) has the commands. `measure/results` has all single results. A script writes the
  tables and charts of this page from them.

## 1. Common edits in the three programs

The place is the middle of the document. After each edit all pages are correct and the page with the edit is painted.

**HWP was measured in another way, so only large differences mean something:**

- The engines ran in a browser. The time is from the start of the edit to the painted page. There is no editor around them.
- For HWP it is the processor time of the full program. It includes its window and its toolbar. HWP can draw several letters together, and
  it can do work of the pages later.
- "Save" in HWP also writes the file. The engines make the file in memory.

<!-- table program-exam -->
| Korean exam, 20 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 398 | 311 | 700 |
| A letter | 27 | 18 | 10 |
| A new paragraph | 26 | 17 | 13 |
| Undo the new paragraph | 27 | 17 | 19 |
| Bold, 3 letters | 43 | 18 | 14 |
| Paste about two pages | 39 | 28 | 30 |
| Undo the paste | 60 | 32 | 23 |
| Save as HWP | 18 | 13 | 850 |
| Save as HWPX | 421 | 21 | – |
| Draw all pages as SVG | 1,430 | 847 | – |
<!-- end -->

<!-- table program-water -->
| K-water request, 27 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 125 | 112 | 660 |
| A letter | 22 | 13 | 11 |
| A new paragraph | 21 | 12 | 11 |
| Undo the new paragraph | 22 | 12 | 18 |
| Bold, 3 letters | 38 | 12 | 13 |
| Paste about two pages | 28 | 15 | 30 |
| Undo the paste | 39 | 18 | 23 |
| Save as HWP | 11 | 11 | 260 |
| Save as HWPX | 87 | 24 | – |
| Draw all pages as SVG | 369 | 248 | – |
<!-- end -->

<!-- table program-taxi -->
| Taxi report, 173 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 403 | 315 | 930 |
| A letter | 34 | 15 | 11 |
| A new paragraph | 45 | 15 | 15 |
| Undo the new paragraph | 45 | 16 | 20 |
| Bold, 3 letters | 148 | 16 | 15 |
| Paste about two pages | 47 | 17 | 48 |
| Undo the paste | 141 | 45 | 31 |
| Save as HWP | 43 | 42 | 840 |
| Save as HWPX | 308 | 126 | – |
| Draw all pages as SVG | 1,610 | 1,256 | – |
<!-- end -->

<!-- table program-waste -->
| Waste plan, 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 400 | 315 | 1,080 |
| A letter | 51 | 26 | 11 |
| A new paragraph | 57 | 26 | 12 |
| Undo the new paragraph | 56 | 26 | 19 |
| Bold, 3 letters | 180 | 24 | 14 |
| Paste about two pages | 60 | 28 | 63 |
| Undo the paste | 182 | 71 | 43 |
| Save as HWP | 63 | 61 | 1,530 |
| Save as HWPX | 479 | 158 | – |
| Draw all pages as SVG | 2,424 | 1,831 | – |
<!-- end -->

<!-- table program-giant -->
| One giant table, 115 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| Open the document | 707 | 403 | 852 |
| A letter | 254 | 74 | 13 |
| A new paragraph | 253 | 73 | 31 |
| Undo the new paragraph | 252 | 73 | 37 |
| Bold, 3 letters | 251 | 72 | 30 |
| Paste about two pages | 263 | 81 | 151 |
| Undo the paste | 247 | 70 | 83 |
| Save as HWP | 83 | 34 | 114 |
| Save as HWPX | 92 | 42 | – |
| Draw all pages as SVG | 810 | 586 | – |
<!-- end -->

**What it shows.** - This fork is faster than rhwp in every row, except the save as HWP. It takes the same time in three documents.
- **HWP is faster for small edits in long documents.** A letter needs 11 ms in the waste plan, and 26 ms in this fork. In the giant table it needs 13 ms,
  and 74 ms in this fork. These are the most important targets.
- This fork is faster than HWP when it opens or saves a document, and when it pastes two pages.

## 2. One edit in the editor

An editor shows the changed line first and breaks the pages after it. "Visible" is the time until the new letter is on the screen. "With all
pages" is the time until all page breaks are correct too.

<!-- table speed -->
| ms | Exam paper, two columns, 20 pages | Analysis with long tables, 82 pages | Waste plan, 252 pages |
| --- | ---: | ---: | ---: |
| Open the document | 81 → **56** | 168 → **117** | 329 → **242** |
| Open it and show page 1 | 141 → **110** | 184 → **133** | 337 → **250** |
| A letter in plain text, visible | 17 → **16** | 1.2 → **1.0** | 6.4 → 6.4 |
| A letter in plain text, with all pages | 28 → **18** | 48 → **20** | 50 → **26** |
| A letter in a long table, visible | 23 → 22 | 7.6 → **7.1** | 9.9 → 9.5 |
| A letter in a long table, with all pages | 27 → **25** | 59 → **23** | 54 → **26** |
| A letter in a table in a table, visible | 53 → **46** | 52 → **8.7** | – |
| A letter in a table in a table, with all pages | 53 → **49** | 53 → **23** | – |
| A new row in a table | 18 → **10** | 150 → **30** | 178 → **47** |
| Paint a page | 11 → 11 | 0.6 → 0.6 | 3.6 → 3.5 |
| Paint one line of a page | 3.9 → 3.8 | 0.1 → 0.1 | 2.4 → 2.4 |
<!-- end -->

## 3. Formats of letters

Each format changes three letters, at five places near the middle of the document. All pages are correct after each format. The first row is a
separate case, because the first edit of an opened file does more work. The last row puts 1,000 formats of all types evenly in the document,
and makes the pages one time at the end. They were measured in Node.js.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="charts/formats-dark.svg">
  <img src="charts/formats-light.svg" alt="Times of 14 formats of letters in a plan with 252 pages: rhwp and rocket-hwp" width="100%">
</picture>

<!-- table formats-exam -->
<!-- end -->

<!-- table formats-analysis -->
<!-- end -->

<!-- table formats-waste -->
<!-- end -->

## 4. An agent that makes many edits

The edits lie evenly in the document. They were measured in Node.js, as on a server. "One edit" has correct pages after each edit. The batch
makes the pages one time at the end. Single edits stop after 5 seconds for each case.

<!-- table agent-exam -->
| Korean exam, 20 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 9.9 → **2.1** | 11 → **6.6** | 35 → **28** | 0.3 → **0.3** |
| 1,000 × a word in plain text | 11 → **2.1** | 34 → **9.8** | 201 → 193 | 0.2 → 0.2 |
| 10,000 × a word in plain text | 11 → **2.1** | 34 → **13** | 2,172 → 2,128 | 0.2 → 0.2 |
| 100 × a word in a table cell | 8.0 → **2.9** | 22 → **8.0** | 127 → **43** | 1.3 → **0.4** |
| 1,000 × a word in a table cell | 5.3 → **2.8** | 22 → **8.1** | 895 → **242** | 0.9 → **0.2** |
| 10,000 × a word in a table cell | 5.3 → **2.8** | 22 → **8.1** | 13,114 → **6,627** | 1.3 → **0.7** |
| 100 × bold letters | 26 → **2.7** | 27 → **22** | 94 → **43** | 0.9 → **0.4** |
| 1,000 × bold letters | 26 → **2.9** | 27 → **22** | 865 → **111** | 0.9 → **0.1** |
| 10,000 × bold letters | 26 → **2.8** | 28 → **22** | 8,795 → **507** | 0.9 → **0.1** |
<!-- end -->

<!-- table agent-analysis -->
| Analysis with long tables, 82 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 48 → **18** | 51 → **21** | 56 → **30** | 0.6 → **0.3** |
| 1,000 × a word in plain text | 47 → **18** | 48 → **21** | 120 → **87** | 0.1 → **0.1** |
| 10,000 × a word in plain text | 46 → **18** | 48 → **21** | 1,075 → **1,001** | 0.1 → **0.1** |
| 100 × a word in a table cell | 50 → **15** | 96 → **54** | 208 → **79** | 2.1 → **0.8** |
| 1,000 × a word in a table cell | 50 → **15** | 96 → **54** | 747 → **133** | 0.7 → **0.1** |
| 10,000 × a word in a table cell | 50 → **15** | 94 → **53** | 6,172 → **790** | 0.6 → **0.1** |
| 100 × bold letters | 138 → **14** | 142 → **90** | 117 → **62** | 1.2 → **0.6** |
| 1,000 × bold letters | 138 → **14** | 142 → **92** | 757 → **108** | 0.8 → **0.1** |
| 10,000 × bold letters | 138 → **14** | 142 → **89** | 6,954 → **443** | 0.7 → **0.0** |
<!-- end -->

<!-- table agent-waste -->
| Waste plan, 252 pages | One edit, all pages correct | Slowest edit | All edits in one batch | For each edit of the batch |
| --- | ---: | ---: | ---: | ---: |
| 100 × a word in plain text | 46 → **19** | 48 → **39** | 58 → **50** | 0.6 → **0.5** |
| 1,000 × a word in plain text | 46 → **19** | 48 → **40** | 142 → 136 | 0.1 → 0.1 |
| 10,000 × a word in plain text | 47 → **20** | 50 → **39** | 928 → 895 | 0.1 → 0.1 |
| 100 × a word in a table cell | 49 → **18** | 101 → **81** | 263 → **123** | 2.6 → **1.2** |
| 1,000 × a word in a table cell | 48 → **21** | 53 → 81 | 1,132 → **224** | 1.1 → **0.2** |
| 10,000 × a word in a table cell | 48 → **18** | 99 → 103 | 9,306 → **1,148** | 0.9 → **0.1** |
| 100 × bold letters | 178 → **18** | 183 → **153** | 172 → **82** | 1.7 → **0.8** |
| 1,000 × bold letters | 177 → **19** | 182 → **153** | 1,325 → **209** | 1.3 → **0.2** |
| 10,000 × bold letters | 177 → **19** | 185 → **155** | 13,735 → **1,050** | 1.4 → **0.1** |
<!-- end -->

**What it shows.** Words in cells and bold letters are 1.9 to 17 times faster in a batch. Words in plain text gain little in a large batch, because
rhwp already does them quickly. The first edit after the file is opened measures all tables, so the slowest edit is not much faster. For 1,000 words in cells of the waste plan, the slowest
edit is even slower: 53 → 81 ms.

## 5. Several people in one document

One engine holds the document, and the edits of the people arrive in turns. All pages are correct after each edit.

### People who type

<!-- table people-exam -->
| Korean exam, 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 9.9 → **1.4** | 9.6 → **2.2** | 9.8 → **2.0** | 9.7 → **2.0** |
| The slowest letter | 11 → **3.9** | 10 → **3.9** | 10 → **3.9** | 10 → **3.9** |
| One letter of each person in one batch | 9.9 → **1.3** | 14 → **4.1** | 17 → **7.0** | 20 → **9.8** |
<!-- end -->

<!-- table people-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **17** | 48 → **17** | 47 → **17** | 48 → **18** |
| The slowest letter | 49 → **22** | 50 → **21** | 49 → **22** | 49 → **21** |
| One letter of each person in one batch | 46 → **17** | 47 → **18** | 47 → **17** | 50 → **21** |
<!-- end -->

<!-- table people-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| A letter, all pages correct | 47 → **19** | 47 → **19** | 47 → **19** | 47 → **19** |
| The slowest letter | 51 → **40** | 49 → **40** | 49 → **39** | 49 → **39** |
| One letter of each person in one batch | 47 → **19** | 47 → **30** | 47 → **34** | 48 → **42** |
<!-- end -->

### Mixed work

Each person types and deletes text, makes a table, fills it, adds a row and deletes it, puts in a picture and deletes it, and pastes three pages of
the document with their tables and deletes them.

<!-- table mixed-exam -->
| Korean exam, 20 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 9.9 → **1.3** | 9.7 → **2.2** | 9.8 → **2.1** | 9.8 → **2.2** |
| Delete a letter | 9.8 → **1.3** | 9.9 → **2.2** | 9.8 → **2.0** | 9.7 → **2.0** |
| Bold letters | 26 → **22** | 27 → **22** | 26 → **3.9** | 26 → **2.9** |
| A new paragraph | 10 → **1.4** | 9.9 → **2.2** | 9.8 → **1.9** | 9.9 → **1.9** |
| Join two paragraphs | 9.8 → **1.3** | 9.8 → **2.1** | 9.8 → **1.7** | 10.0 → **1.7** |
| Make a table, 8 × 4 | 27 → **22** | 27 → **21** | 27 → **21** | 27 → **22** |
| A letter in the new table | 11 → **2.1** | 11 → **2.9** | 11 → **3.3** | 11 → **2.7** |
| Add a row | 26 → **5.6** | 26 → **7.6** | 27 → **5.6** | 28 → **6.2** |
| Delete the table | 26 → **11** | 26 → **11** | 26 → **11** | 27 → **11** |
| Put in a picture | 9.9 → **3.3** | 9.9 → **3.3** | 9.8 → **3.2** | 10 → **3.5** |
| Delete the picture | 26 → **11** | 26 → **11** | 26 → **11** | 28 → **12** |
| Copy three pages | 0.1 → 0.1 | 0.1 → 0.1 | 0.1 → 0.1 | 0.1 → 0.1 |
| Paste three pages | 25 → **15** | 25 → **16** | 25 → **14** | 32 → **16** |
| Delete the three pages | 10 → **1.5** | 10 → **2.6** | 10 → **1.9** | 18 → **4.8** |
| The slowest step | 27 → **22** | 27 → **22** | 28 → **22** | 50 → **23** |
| All steps, one after the other | 299 → **111** | 432 → **204** | 1,169 → **471** | 5,667 → **2,037** |
| All steps in one batch | 69 → **51** | 106 → **90** | 261 → **211** | 1,038 → **820** |
<!-- end -->

<!-- table mixed-analysis -->
| Analysis with long tables, 82 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 47 → **17** | 47 → **17** | 47 → **17** | 52 → **17** |
| Delete a letter | 47 → **17** | 47 → **18** | 47 → **17** | 47 → **17** |
| Bold letters | 138 → **92** | 138 → **93** | 139 → **14** | 138 → **14** |
| A new paragraph | 47 → **16** | 48 → **14** | 47 → **14** | 48 → **14** |
| Join two paragraphs | 48 → **14** | 47 → **14** | 47 → **14** | 51 → **15** |
| Make a table, 8 × 4 | 138 → **92** | 140 → **93** | 139 → **93** | 154 → **98** |
| A letter in the new table | 48 → **17** | 50 → **15** | 48 → **15** | 64 → **19** |
| Add a row | 139 → **22** | 144 → **23** | 139 → **21** | 153 → **24** |
| Delete the table | 138 → **24** | 138 → **23** | 134 → **22** | 144 → **24** |
| Put in a picture | 48 → **16** | 54 → **17** | 48 → **15** | 66 → **18** |
| Delete the picture | 139 → **25** | 144 → **26** | 135 → **22** | 156 → **26** |
| Copy three pages | 0.1 → **0.1** | 0.0 → **0.0** | 0.0 → **0.0** | 0.0 → **0.0** |
| Paste three pages | 52 → **18** | 52 → **18** | 53 → **19** | 68 → **23** |
| Delete the three pages | 48 → **14** | 54 → **16** | 50 → **15** | 65 → **21** |
| The slowest step | 139 → **93** | 147 → **96** | 149 → **96** | 165 → **108** |
| All steps, one after the other | 1,499 → **569** | 3,073 → **1,078** | 7,511 → **2,506** | 33,794 → **10,802** |
| All steps in one batch | 334 → **210** | 634 → **396** | 1,480 → **980** | 5,978 → **3,922** |
<!-- end -->

<!-- table mixed-waste -->
| Waste plan, 252 pages | 1 person | 2 people | 5 people | 20 people |
| --- | ---: | ---: | ---: | ---: |
| Type a letter | 47 → **17** | 47 → **17** | 47 → **17** | 47 → **18** |
| Delete a letter | 47 → **19** | 46 → **19** | 47 → **19** | 46 → **19** |
| Bold letters | 178 → **155** | 177 → **155** | 179 → **18** | 177 → **18** |
| A new paragraph | 47 → **17** | 46 → **17** | 48 → **17** | 47 → **17** |
| Join two paragraphs | 47 → **17** | 47 → **17** | 47 → **17** | 47 → **17** |
| Make a table, 8 × 4 | 179 → **154** | 178 → **155** | 181 → **155** | 181 → **157** |
| A letter in the new table | 48 → **18** | 48 → **18** | 48 → **18** | 49 → **19** |
| Add a row | 176 → **39** | 178 → **39** | 178 → **39** | 181 → **41** |
| Delete the table | 177 → **54** | 177 → **54** | 177 → **54** | 180 → **54** |
| Put in a picture | 46 → **22** | 47 → **22** | 47 → **22** | 49 → **23** |
| Delete the picture | 176 → **54** | 178 → **54** | 180 → **54** | 182 → **55** |
| Copy three pages | 0.1 → 0.1 | 0.0 → 0.0 | 0.0 → **0.0** | 0.0 → 0.0 |
| Paste three pages | 52 → **22** | 53 → **22** | 55 → **22** | 63 → **23** |
| Delete the three pages | 47 → **18** | 48 → **18** | 50 → **18** | 59 → **21** |
| The slowest step | 179 → **155** | 179 → **155** | 184 → **157** | 187 → **159** |
| All steps, one after the other | 1,594 → **751** | 3,188 → **1,222** | 8,102 → **2,862** | 33,170 → **11,462** |
| All steps in one batch | 280 → **217** | 518 → **409** | 1,214 → **986** | 4,774 → **3,883** |
<!-- end -->

**What it shows.** Twenty people who do all steps in the waste plan need 33 seconds in rhwp and 11 seconds in this fork. A new table is the slowest step,
because it lays out the full document again: 157 ms in the waste plan. In one batch, all steps of the 20 people take 3.9 seconds, so the edits themselves are the next target there.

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
| Waste plan: 1,000 × a word in plain text, saved and opened again | **failed**: 313 pages become 314 | **failed**: 298 pages become 309 |
| Waste plan: 10,000 × a word in plain text, saved and opened again | **failed**: 392 pages become 395 | **failed**: 342 pages become 362 |
| Waste plan: 100 × a word in a table cell, saved and opened again | **failed**: 257 pages become 252 | **failed**: 257 pages become 252 |
| Waste plan: 1,000 × a word in a table cell, saved and opened again | **failed**: 285 pages become 259 | **failed**: 285 pages become 259 |
| Waste plan: 10,000 × a word in a table cell, saved and opened again | **failed**: 323 pages become 268 | **failed**: 323 pages become 268 |
<!-- end -->

<!-- table batch-limits -->
| What a program for agents and groups needs | rhwp | rocket-hwp |
| --- | ---: | ---: |
| A batch with a wrong edit is taken back as a whole | **not supported**: the edits before the wrong one stay | **not supported**: the edits before the wrong one stay |
| A page can be drawn while a batch is open | yes, with the new text | yes, with the new text |
| Undo of one person keeps the later work of another person | **not supported**: a saved state restores the full document, so the later work is lost | **not supported**: a saved state restores the full document, so the later work is lost |
| Two different edits of the same place are merged | **not supported**: the engine has no function for it, the caller must put the edits in an order | **not supported**: the engine has no function for it, the caller must put the edits in an order |
<!-- end -->

**A check with HWP.** The file of the waste plan after 1,000 words in plain text was opened in HWP for Mac. It has 277 pages there, 298 in this fork and 313 in rhwp. So
this fork is nearer, but it is not correct.

## Files

| Name in the tables | File |
| --- | --- |
| Korean exam, exam paper | `samples/exam_kor.hwp` |
| K-water request | `samples/k-water-rfp-2024.hwp` |
| Analysis with long tables | `samples/76076_regulatory_analysis.hwp` |
| Taxi report | `samples/issue10486/cheongju-taxi-report-173p.hwp` |
| Waste plan | `samples/issue10455/cheonan-waste-plan-full-252p.hwp` |
| One giant table | `samples/issue1949_giant_cell_nested_tables_perf.hwp` |
