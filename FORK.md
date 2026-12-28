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
| Each letter typed breaks all pages of the document anew | In progress | | | No |

## Additions

| What | State | Commit | In rhwp |
| --- | --- | --- | --- |
| [Description of the HFT font format](mydocs/eng/tech/hft_font_format.md) | Done | `263e0950` | No |

## New versions of rhwp

Merged, never rebased, and only when no document gets worse.

| Date | rhwp |
| --- | --- |
| 29 December 2026 | `915ddb6e8` |
