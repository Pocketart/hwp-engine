# Speed compared with rhwp and HWP for Mac

This page compares three programs on one Mac: rhwp, this fork, and Hancom Office HWP for Mac. The numbers are valid only
for the versions in the table of test conditions. For the changes that made this fork faster, see
[FORK.md](../FORK.md#speed).

**HWP and rhwp were measured in different ways.** The notes below each table give the limits of the comparison.

## Test conditions

| | |
| --- | --- |
| Date | 30 December 2026 |
| Computer | Apple M2 Max, 32 GB, macOS 27.3.1 |
| HWP | Hancom Office HWP for Mac 12.30.0 |
| rhwp | `915ddb6e8aebd2ff147a14e280b38646f4939141` |
| This fork | `8abfa5bc47bd39005a7a07fae578618b95624950` |
| rhwp builds | Native release builds (not the web build), Rust 1.93.1, same settings for both |

## Results

### 1. Typing one letter in the three programs

Milliseconds for each letter. Smaller is better.

| File | Pages | HWP for Mac | This fork | rhwp |
| --- | ---: | ---: | ---: | ---: |
| Business plan | 6 | 7.9 | 2.7 | 3.1 |
| Korean exam | 20 | 11.9 | 9.7 | 14.4 |
| K-water RFP | 27 | 8.2 | 6.8 | 13.1 |
| Giant table (in a cell) | 115 | 15.2 | 71.7 | 175.1 |
| Taxi report | 173 | 9.1 | 15.8 | 28.6 |
| Waste plan | 252 | 9.9 | 22.0 | 39.8 |
| Government manual | 383 | 9.1 | 16.2 | 28.0 |

**HWP and rhwp were measured in different ways. Small differences are not important.**

- **HWP:** processor time of the full program, divided by the number of letters. It includes the window and the toolbar. HWP can combine the drawing of several letters.
- **rhwp:** median time of the engine for one letter (200 letters), plus a new drawing of the page as SVG. It does not include an editor window.
- **These rhwp numbers use the plain insert functions** (`insert_text_native`, `insert_text_in_cell_native`), which do a full page layout for each letter. The Studio editor uses faster functions for most letters. See table 2.

### 2. This fork with the functions that the editor uses

Milliseconds for each letter: edit + drawing of the page. The position is the middle of the file. The number is the median of 25 letters.

| File | Body text | Table cell |
| --- | ---: | ---: |
| Business plan | 2.0 | 3.6 |
| Korean exam | 7.0 | 14.0 |
| K-water RFP | 3.7 | 6.8 |
| Giant table | — | 4.6 |
| Taxi report | 3.3 | 6.9 |
| Waste plan | 3.1 | 4.7 |
| Government manual | 2.2 | 9.0 |

- Functions: `replace_body_text_local_native` and `insert_text_in_cell_native_deferred_pagination`.
- For table cells, the page layout is completed later. This takes 0.5 to 47 ms more, one time after typing. It is not in the table.
- A letter that makes a new line needs a full layout, so it takes more time.
- This was a separate run, with a build without link-time optimization. Do not compare it exactly with table 1.

### 3. Raw values for HWP

| File | Letters | Processor time, total | For each letter |
| --- | ---: | ---: | ---: |
| Business plan | 240 | 1,889 ms | 7.9 ms |
| Korean exam | 400 | 4,761 ms | 11.9 ms |
| K-water RFP | 400 | 3,270 ms | 8.2 ms |
| Giant table | 400 | 6,070 ms | 15.2 ms |
| Taxi report | 400 | 3,650 ms | 9.1 ms |
| Waste plan | 400 | 3,966 ms | 9.9 ms |
| Government manual | 400 | 3,650 ms | 9.1 ms |

There was one run for each file. In an earlier short test with 40 letters, the government manual took about 35 ms for each letter while text moved to a new page.

### 4. Typing in body text and in table cells, rhwp and fork

Milliseconds for each letter, with the plain insert functions and the drawing of the page. The number is the median of 200 letters. Table 1 uses the same values.

| File | Body, rhwp | Body, fork | Cell, rhwp | Cell, fork |
| --- | ---: | ---: | ---: | ---: |
| Business plan | 3.1 | 2.7 | 4.1 | 3.3 |
| Korean exam | 14.4 | 9.7 | 19.5 | 16.6 |
| K-water RFP | 13.1 | 6.8 | 18.3 | 10.2 |
| Giant table | — | — | 175.1 | 71.7 |
| Taxi report | 28.6 | 15.8 | 33.9 | 20.3 |
| Waste plan | 39.8 | 22.0 | 42.3 | 24.1 |
| Government manual | 28.0 | 16.2 | 27.6 | 19.5 |

### 5. Work on a full file, rhwp and fork

Milliseconds, rhwp → fork.

| File | Read | Page layout | Draw all pages (SVG) | Save as HWPX |
| --- | ---: | ---: | ---: | ---: |
| Business plan | 1.0 → 1.0 | 3.3 → 2.7 | 13.2 → 12.3 | 2.0 → 2.1 |
| Korean exam | 7.1 → 7.1 | 47.8 → 40.2 | 371.3 → 363.8 | 266.6 → 269.5 |
| K-water RFP | 5.2 → 5.3 | 28.0 → 20.6 | 123.1 → 116.4 | 60.2 → 60.3 |
| Giant table | 8.8 → 8.6 | 298.7 → 177.2 | 650.3 → 432.9 | 19.5 → 19.6 |
| Taxi report | 34.7 → 34.7 | 145.6 → 117.0 | 822.1 → 775.5 | 209.5 → 210.1 |
| Waste plan | 44.3 → 44.5 | 189.2 → 162.9 | 1311.6 → 1270.0 | 337.4 → 338.2 |
| Government manual | 88.4 → 87.5 | 264.5 → 202.1 | 1774.4 → 1661.4 | 182.8 → 183.8 |

### 6. Correct output

| Check | rhwp | Fork |
| --- | ---: | ---: |
| Same page count as the reference PDF files in this repository (502 files) | 502 | 502 |
| Text found on the same page as in the PDF, average | 86.8% | 86.8% |

- The PDF and rhwp give tables and columns in a different order, and this makes the text value lower. Do not read it as "13% of the text is missing". The drawing (lines, fonts, pictures) was not compared.
- rhwp was developed with these PDF files, so the page count result is probably better than for unknown files.
- HWP for Mac showed 384 pages for the government manual. Both rhwp versions show 383. For the other six files, the page counts were the same.
- After one letter was typed in 400 sample files, rhwp and fork gave the same result in 393. In 6 files, one page was different. One file failed in both.

## Files

| Name in the tables | File |
| --- | --- |
| Business plan | `samples/biz_plan.hwp` |
| Korean exam | `samples/exam_kor.hwp` |
| K-water RFP | `samples/k-water-rfp-2024.hwp` |
| Giant table | `samples/issue1949_giant_cell_nested_tables_perf.hwp` |
| Taxi report | `samples/issue10486/cheongju-taxi-report-173p.hwp` |
| Waste plan | `samples/issue10455/cheonan-waste-plan-full-252p.hwp` |
| Government manual | `samples/2025 행정업무운영 편람(최종).hwpx` |
