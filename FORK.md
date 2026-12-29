# What this fork changes

A fork of [rhwp](https://github.com/edwardkim/rhwp) (MIT). Compatibility work, so that Hancom documents can be shown and
edited in AI workflows. Everything rhwp can do is described in its own [README](README_EN.md).

Based on rhwp `915ddb6e8` of 25 December 2026 (v0.9.3 and later repairs).

Each change is one commit with a test that fails without it, so that it can be offered to rhwp. Once rhwp has it, it
leaves this list.

## Repairs

| What was wrong | State | Commit and test | In rhwp |
| --- | --- | --- | --- |
| Lines at the end of a long table cell are not drawn where the cell goes on to the next page | In progress | | No |
| A long table ends one page later than in Hancom's program | In progress | | No |
| Text of a merged cell that is longer than the page is not drawn on the next page | In progress | | No, reported by somebody as [#10904](https://github.com/edwardkim/rhwp/issues/10904) |
| Adding lines to an inline table that is as long as the page ends in a crash | In progress | | No |
| Text from `.hwp` stands too close with some TrueType fonts, and is right from `.hwpx` | Known | | No |
| A bracket lies on the next letter in vertical text of a narrow cell | Known | | No |
| Inline pictures stand about 2 mm too high | Known | | No |
| A table placed slightly above the text area is drawn there. Hancom's program keeps it inside | Known | | No |

## Speed

| What was slow | State | Before and after | Commit and test | In rhwp |
| --- | --- | --- | --- | --- |
| Every letter measured all lines and cells of the document again | Done | A letter, 72 pages made by a script: 266 → 67 ms | `f681fa73d9` `2530b89b2b` `48f73b1414` `b5322124ae`: `kept_measures_match_a_complete_run`, `a_letter_does_not_measure_the_other_tables_again` | No |
| Every letter broke the lines of all paragraphs again | Done | In the line above. A new row: 591 → 141 ms | `0e49f7b2e6` `358b459385`: `a_letter_keeps_the_lines_of_other_paragraphs` | No |
| Every letter copied all paragraphs of a section to look for formulas | Done | In the line above | `bb76fa009b`: `a_letter_copies_no_section_for_unchanged_formulas` | No |
| A letter in a cell resolved all styles several times | Done | Less than the noise | `ec2912aaeb` | No |
| A letter in a plain line drew its whole page again | Done | 78 pages: letter 3.4 ms, caret 0.2 ms | `d004ad3fbf`: `an_edited_line_keeps_the_tree_of_its_page` | No |
| A letter in a table in a table was shown only after all page breaks | Done | 457 → 133 ms | `39b126d9a0`: `a_letter_in_a_nested_table_is_drawn_before_the_pages` | No |
| A part of a page was painted on fractions of pixels | Done | 37 → 11 ms | `6034e0c62c`: `a_part_of_a_page_is_painted_on_whole_pixels` | No |
| A picture was copied whole before it reached the canvas | Done | Memory for a photo of 7,000 × 4,500 pixels: 231 → 106 MB | `65ae7afcb2` | No |

## Additions

| What | State | Commit | In rhwp |
| --- | --- | --- | --- |
| [Description of the HFT font format](mydocs/eng/tech/hft_font_format.md) | Done | `263e0950` | No |

## New versions of rhwp

Merged, never rebased, and only when no document gets worse.

| Date | rhwp |
| --- | --- |
| 29 December 2026 | `915ddb6e8` |
