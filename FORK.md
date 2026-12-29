# What this fork changes

A high-performance fork of [rhwp](https://github.com/edwardkim/rhwp) (MIT). [README.md](README.md) compares both versions in
numbers. This page lists each change.

Based on rhwp `915ddb6e8` of 25 December 2026 (v0.9.3 and later repairs).

Each change of the engine is one commit with a test that fails without it, so that rhwp can take it. If rhwp has it, it
leaves this list.

## Repairs

| What was wrong | State | Commit and test | In rhwp |
| --- | --- | --- | --- |
| Text of a merged cell that is longer than the page was not drawn on the next page | Done | `112e1e3e96` `0bcc751279`: `merged_cell_at_the_end_of_a_table_continues_on_the_next_page`, `merged_cell_beside_rows_of_several_lines_continues_on_every_page` | No, reported by somebody as [#10904](https://github.com/edwardkim/rhwp/issues/10904) |
| A row higher than a page was not divided: beside a merged cell, inside an inner table, or when only a group of joined rows is higher | Done | `fa894c9ee0` `bb4adc0b08` `d6cefd26c8` `6ba7459456`: `a_row_higher_than_a_page_is_split_inside_the_table_that_fills_it` | No |
| Joined rows were cut below the edge of the page | Done | `2a9e70c3da`: `a_long_row_joined_to_the_row_above_it_is_cut_at_the_edge_of_the_page` | No |
| A row of merged cells only got no height, so its text was not drawn | Done | `cde3eb37e3`: `a_row_of_merged_cells_only_keeps_its_height_where_the_page_cuts_it` | No |
| The last lines of a page in a long cell were hidden, because a blank line before a box was not counted | Done | `b40bc76e86`: `blank_lines_before_boxes_count_in_every_part_of_a_long_cell` | No |
| An inner table without stored lines lost one line at each page border, only from `.hwpx` | Done | `21c59a7db2`: `an_opened_inner_table_without_stored_lines_keeps_the_line_at_each_page_border` | No |
| An inner table that is not kept inside the page got one line on each page | Done | `efd7748e70`: `an_inner_table_that_is_not_kept_inside_the_page_fills_each_page` | No |
| Lines below an inner table that crossed the page got a page of their own | Done | `440a4334c2`: `lines_below_an_inner_table_that_crossed_the_page_stay_on_its_page` | No |
| The last row of a table slipped to a page of its own, only from `.hwpx` | Done | `7e06098b55`: `a_table_breaks_at_the_same_rows_in_both_formats` | No |
| Typing in an inline table that is as long as the page stopped the engine | Done | `6f6a5bf794`: `typing_into_an_inline_table_as_long_as_the_page_never_stops_the_engine` | No |
| An inline picture was drawn on two pages | Done | `c2717390a8`: `two_inline_pictures_on_two_lines_are_drawn_once_each` | No |
| A picture moved to the next page because only the space below it did not fit | Done | `e442797d8c`: `an_inline_object_that_closes_a_page_leaves_its_line_spacing_behind` | No |
| Text is still lost in some long cells: a merged cell longer than a page in a table inside another cell, a long inner table in a cell that is divided between cells, some tables three deep, and merged cells that overlap over more than two pages | Known | | No |
| A bracket lies on the next letter in vertical text of a narrow cell | Known | | No |
| Inline pictures stand about 2 mm too high | Known | | No |
| A table placed slightly above the text area is drawn there. Hancom's program keeps it inside | Known | | No |

`random_tables_keep_every_line_on_a_page` (`a4fd8e3f94`) checks that every line of 399 random tables is on a page.

## Speed

[docs/BENCHMARKS.md](docs/BENCHMARKS.md) compares rhwp, this fork and HWP for Mac.

| What was slow | State | Before and after | Commit and test | In rhwp |
| --- | --- | --- | --- | --- |
| Every letter measured all lines and cells of the document again | Done | A letter, 72 pages made by a script: 266 → 67 ms | `f681fa73d9` `2530b89b2b` `48f73b1414` `b5322124ae`: `kept_measures_match_a_complete_run`, `a_letter_does_not_measure_the_other_tables_again` | No |
| Every letter broke the lines of all paragraphs again | Done | In the line above. A new row: 921 → 133 ms | `0e49f7b2e6` `358b459385`: `a_letter_keeps_the_lines_of_other_paragraphs` | No |
| Every letter copied all paragraphs of a section to look for formulas | Done | In the line above | `bb76fa009b`: `a_letter_copies_no_section_for_unchanged_formulas` | No |
| A letter in a cell resolved all styles several times | Done | Less than the noise | `ec2912aaeb` | No |
| A letter in a plain line drew its whole page again | Done | 78 pages: letter 3.4 ms, caret 0.2 ms | `d004ad3fbf`: `an_edited_line_keeps_the_tree_of_its_page` | No |
| A letter in a table in a table was shown only after all page breaks | Done | 457 → 133 ms | `39b126d9a0`: `a_letter_in_a_nested_table_is_drawn_before_the_pages` | No |
| A part of a page was painted on fractions of pixels | Done | A thin line no longer stays beside the part. It is not faster | `6034e0c62c`: `a_part_of_a_page_is_painted_on_whole_pixels` | No |
| A picture was copied whole before it reached the canvas | Done | Memory for a photo of 7,000 × 4,500 pixels: 231 → 106 MB | `65ae7afcb2` | No |

## Additions

| What | State | Commit | In rhwp |
| --- | --- | --- | --- |
| [Description of the HFT font format](docs/HFT-FONT-FORMAT.md) | Done | `263e0950` | No |
| Help and error texts of the command line in English. `RHWP_LANG=ko` prints the Korean texts | Done | `src/english.txt`: `the_help_of_each_command_is_in_english` | No |
| Measurements of speed and layout: [measure](measure) | Done | `measure/speed.mjs`, `measure/layout.py`, `measure/tables.mjs` | No |

## What this fork does not have

The fork keeps the engine, its WebAssembly package, its command line, the editor in the browser and all tests of them. It
also keeps all test documents and PDFs. It does not have these parts of rhwp:

- The extensions for browsers and VS Code, the apps for the desktop and phones, and the packages for Flutter, Swift and C#.
- The skills and settings for coding agents, and the exercises and checkers for language models.
- Work diaries, plans, reports, news, material for releases, and rules for contributors.
- Scripts that no test, no other script and no measurement uses.

If you need one of these, use [rhwp](https://github.com/edwardkim/rhwp). `scripts/not-from-rhwp.txt` has the exact list.

## New versions of rhwp

Merged, never rebased, and only when no document gets worse. [docs/MERGING.md](docs/MERGING.md) explains the steps.

| Date | rhwp |
| --- | --- |
| 29 December 2026 | `915ddb6e8` |
