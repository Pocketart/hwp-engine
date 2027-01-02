<p align="center"><img src="brand/hero.svg" alt="rocket-hwp, 로켓문서: a rocket with the letter ㅎ as its window comes out of an egg" width="100%"></p>

# rocket-hwp

**A solo-maintained fork of [rhwp](https://github.com/edwardkim/rhwp), built for speed in very long, complex HWP and HWPX documents.** Its Korean
name is `로켓문서`.

It opens, lays out, edits and saves the documents of Hancom's program: as a Rust library, in the browser and on the command line. Its editor has
[more functions](#features) than the one of rhwp, and edits in long documents are [many times faster](#speed).

## Why this fork exists

This fork came out of frustration with very long government R&D proposals and reports, full of complex tables and formatting. rhwp opens and
edits such files without Hancom's program, but in the long ones each edit was slow.

Work with AI agents needs even more speed. Several agents edit one document at the same time, and one batch can have thousands of edits. The
engine must be fast after each edit, not only when it opens a file.

So these are the rules here:

- **Long documents come first.** Speed is measured on reports with hundreds of pages and complex tables.
- **Never lose text.** A line in a wrong place is better than a line on no page.
- **No number, no speedup.** Each faster step has a measurement, and its pages are compared with the pages before.
- **Agents are users.** A batch of 1,000 edits and 20 people in one document are normal cases, with their own benchmarks.
- **No new versions of rhwp.** This fork goes its own way.

## How it is developed

rocket-hwp is a solo project. The work is shared: use it, copy it and change it, as the [licence](LICENSE) permits. The direction is not shared. One
maintainer decides what goes in, so that the code stays consistent. **External pull requests are not accepted.**

These are welcome as an [issue](https://github.com/Pocketart/rocket-hwp/issues):

- **Bug reports**, with the smallest document that shows the fault.
- **Compatibility problems**: a document that looks different in Hancom's program.
- **Benchmark results** from other computers and other documents.
- **Use cases**: what you build with it, and what is too slow.

Issues are public, so do not attach a private document. For your own changes, make a fork.

See also [what is not supported yet](#many-edits-and-several-people) and [what is known to be wrong](#what-is-known-to-be-wrong).

## Features

<!-- features total -->
Of the 257 functions of HWP for Mac that we examined, **130** work fully in this editor, and 75 in the editor of rhwp:
<!-- end -->

<!-- features summary -->
| Group | Functions | rhwp | rocket-hwp |
| --- | ---: | ---: | ---: |
| File | 24 | 8 | **11** |
| Edit | 23 | 7 | **13** |
| View | 23 | 9 | **15** |
| Insert | 23 | 4 | **7** |
| Format | 23 | 10 | **14** |
| Page | 16 | 3 | **10** |
| Table | 29 | 11 | **16** |
| Picture and shape | 32 | 11 | **15** |
| Review | 10 | 3 | **4** |
| Tools | 7 | 1 | 1 |
| Reference | 16 | 4 | **9** |
| Print and export | 11 | 2 | **3** |
| Side panels | 12 | 0 | **7** |
| Status bar | 8 | 2 | **5** |
| **All** | 257 | 75 | **130** |
<!-- end -->

[docs/FEATURES.md](docs/FEATURES.md) compares each function, and names what rhwp has and this fork does not have.

## Speed

Common edits in the middle of a [plan with 252 pages](samples/issue10455/cheonan-waste-plan-full-252p.hwp):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/program-waste-faster-dark.svg">
  <img src="docs/charts/program-waste-faster-light.svg" alt="How many times faster than rhwp this fork is for common edits in a plan with 252 pages" width="100%">
</picture>

The same edits in milliseconds, also in Hancom's own program:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/program-waste-dark.svg">
  <img src="docs/charts/program-waste-light.svg" alt="Times of common edits in a plan with 252 pages: rhwp, rocket-hwp and HWP for Mac" width="100%">
</picture>

A letter takes less than half the time that HWP needs, in plain text and in a table. A new row takes less than a third, and a new table less
than a tenth. A new paragraph and bold letters take about 10 ms, and 14 to 16 ms in HWP. HWP is still faster in [one giant table](samples/issue1949_giant_cell_nested_tables_perf.hwp), and for the undo of a large paste.

The time of a letter depends on its place. The median of the pages of this plan is 15 ms in rhwp and about 6 ms here.

The engines ran in a browser, and all pages are correct after each edit. For HWP it is the processor time of the full program, so compare
only large differences.

Three samples of this repository in the browser, rhwp → rocket-hwp. "Visible" is the time until the letter is on the screen:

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

### Formats of letters

Bold, italic, underline, strikethrough, highlight, color, size, font and more, in the same [plan](samples/issue10455/cheonan-waste-plan-full-252p.hwp):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/formats-faster-dark.svg">
  <img src="docs/charts/formats-faster-light.svg" alt="How many times faster than rhwp this fork is for 14 formats of letters in a plan with 252 pages" width="100%">
</picture>

A format that moves no letter takes 0.2 ms, also in a table cell: underline, strikethrough, highlight and color. All others take about 5 ms, and
about 180 ms in rhwp. HWP takes 14 to 18 ms. [docs/BENCHMARKS.md](docs/BENCHMARKS.md#3-formats-of-letters) has the times for three documents.

### Many edits, and several people

An agent can make 1,000 edits in one batch, and the pages follow one time at the end:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/agent-waste-dark.svg">
  <img src="docs/charts/agent-waste-light.svg" alt="Times for 1,000 edits in one batch in a plan with 252 pages: rhwp and rocket-hwp" width="100%">
</picture>

Twenty people edit the same [plan](samples/issue10455/cheonan-waste-plan-full-252p.hwp) in turns. They type, make tables and pictures, and paste three pages with their tables:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/people-waste-dark.svg">
  <img src="docs/charts/people-waste-light.svg" alt="Times of each step when 20 people edit a plan with 252 pages: rhwp and rocket-hwp" width="100%">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/people-waste-faster-dark.svg">
  <img src="docs/charts/people-waste-faster-light.svg" alt="How many times faster than rhwp this fork is when 20 people edit a plan with 252 pages" width="100%">
</picture>

The full work of these 20 people takes 1.9 seconds, and 37 seconds in rhwp. In one batch it takes 0.19 seconds, and 4.8 seconds in rhwp. Words in
plain text gain least in a batch: 143 → 97 ms. A letter takes less than 0.1 ms if it adds no line, and about 5 ms if it adds one.

**These parts fail or are not supported.** They are targets for later work, not promises:

- **Failed: the number of pages after a save.** After many edits, a file can have another number of pages when it is opened again. After 1,000 words in
  plain text, the [waste plan](samples/issue10455/cheonan-waste-plan-full-252p.hwp) has 276 pages before and 288 after. rhwp has 313 and 314, and HWP has 277.
- **Failed: the same pages from a batch and from single edits.** In the [Korean exam](samples/exam_kor.hwp), 3 of 23 pages are different after words in table cells.
- **Not supported:** a batch with a wrong edit is not taken back as a whole. The edits before the wrong one stay.
- **Not supported:** undo for one person. A saved state restores the full document, so it also removes the later work of others.
- **Not supported:** two different edits of the same place are not merged. The program around the engine must put them in an order.

All values are medians, measured on 31 December 2026 on an Apple M2 Max with 32 GB. rhwp is `915ddb6e8`, and this fork is `5e7cb7f3c`.
[docs/BENCHMARKS.md](docs/BENCHMARKS.md) has all documents, all numbers and the test conditions.

## Layout

The pages beside the PDFs that Hancom's program made from the same files. The documents are all samples that have such a PDF:
1,540 files, chosen by a rule before the first result.

| | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Documents with the correct number of pages | 1,534 (99.6 %) | 1,534 (99.6 %) |
| Lines on the correct page, of 656,859 | 641,818 (97.71 %) | 641,819 (97.71 %) |
| Lines within 1 mm of their place | 616,424 (93.84 %) | 616,524 (93.86 %) |
| Lines not found | 7,913 | 7,912 |
| Distance of a line from its place, median | 0.04 mm | 0.04 mm |

**Here both versions are almost the same.** Six documents have another layout, and none of them is worse. The fork repairs tables that
are longer than a page, and the samples have almost none of the difficult ones.

So a script makes 100 documents with random long tables, with merged cells and tables in cells. This table counts only text
that is on no page. There is no PDF of Hancom's program for it:

| | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Documents that show all their text | 60 of 100 | **100 of 100** |
| Lines that are on no page, of 17,323 | 4,101 | **0** |

In 5,000 such documents, this fork loses 6 of 848,729 lines (31 December 2026).

A nested table can be longer than its page. This fork continues it on the next page, and Hancom's program cuts it at the end of the paper.

Measured on 30 December 2026: rhwp `915ddb6e8` against this fork `7123cacfe`. Both used the same fonts, all of them free. The
fonts of Hancom were not installed.

## Correctness

Both engines made the same edits at the same places in all samples. Simple edits are letters, words, Return and Backspace. Edits of
all types write numbers, signs, emojis and 16 languages into paragraphs, cells, captions and notes, and change formats.

<!-- table correctness-short -->
|  | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Letters that nobody can see after simple edits, of 17,077,994 | 11,866 | **2,332** |
| Letters that nobody can see after edits of all types, of 18,912,740 | 162,210 | **130,326** |
| Whole numbers that nobody can see after them, of 935,425 | 10,173 | **8,310** |
| Pages that show something else after a save as HWPX, of 29,442 | 14,570 | **11,930** |
| Amounts in a wrong cell after a save, of 75,651 | 0 | 0 |
<!-- end -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/correctness-dark.svg">
  <img src="docs/charts/correctness-light.svg" alt="What nobody can see after the same edits in rhwp and in rocket-hwp" width="100%">
</picture>

[docs/BENCHMARKS.md](docs/BENCHMARKS.md#7-correctness) has the saves, the undos, the amounts in cells, and the
comparison with Hancom's program. Measured on 2 January 2027: rhwp `915ddb6e8` against this fork `807cc59cb`.

## Repeat the measurements

Build this fork as in [docs/BUILDING.md](docs/BUILDING.md). Then run:

```bash
# Speed, beside the saved times of rhwp and HWP for Mac. It takes about 4 minutes, and with --quick less than one
node measure/run.mjs pkg
# Layout: the programs. Leave out --all for a result in about a minute
python3 measure/layout.py --engine rhwp=OLD/target/release/rhwp --engine rocket-hwp=target/release/rhwp --all
# Long tables: make the documents, then count the lines
node measure/tables.mjs pkg output/tables
python3 measure/layout.py --engine rhwp=OLD/target/release/rhwp --engine rocket-hwp=target/release/rhwp --made output/tables
```

[FORK.md](FORK.md) lists each change, with its commit and its test.

## Use it

**Get it.** You need [Rust](https://rustup.rs). These commands leave out the history and the test documents, which are large:

```bash
git clone --depth 1 --filter=blob:none --no-checkout https://github.com/Pocketart/rocket-hwp
cd rocket-hwp
git sparse-checkout set --no-cone '/*' '!/samples/' '!/pdf/' '!/tests/'
git switch main
```

**On the command line:**

```bash
cargo install --path . --bin rhwp
rhwp info letter.hwp
rhwp export-pdf letter.hwp -o letter.pdf
rhwp export-text letter.hwp --json
rhwp convert letter.hwpx letter.hwp
rhwp edit replace-text letter.hwp --find 2025 --replace 2026 -o new.hwp
rhwp --help
```

`rhwp mcp-serve` gives the same commands to an agent through MCP. `rhwp capabilities` describes them as JSON.

**In Rust:**

```toml
[dependencies]
rhwp = { path = "../rocket-hwp" }
```

```rust
let bytes = std::fs::read("letter.hwp")?;
let document = rhwp::document_core::DocumentCore::from_bytes(&bytes)?;
for page in 0..document.page_count() {
    std::fs::write(format!("{page}.svg"), document.render_page_svg_native(page)?)?;
}
```

**In the browser.** Build the WebAssembly package into `pkg/`:

```bash
scripts/wasm-pack-locked.sh --target web --out-dir pkg
```

```js
import init, { HwpDocument } from './pkg/rhwp.js'

const context = document.createElement('canvas').getContext('2d')
globalThis.measureTextWidth = (font, text) => {
  context.font = font
  return context.measureText(text).width
}
await init()
const file = new HwpDocument(new Uint8Array(await (await fetch('letter.hwp')).arrayBuffer()))
document.body.innerHTML = file.renderPageSvg(0)
```

`rhwp-studio` is a complete editor on top of this package. Its interface has 17 languages. [npm/editor](npm/editor/README.md) puts it into another page.
The npm packages `@rhwp/core` and `@rhwp/editor` come from rhwp and do not have the changes of this fork.

## What it reads and writes

| Format | Read | Write |
| --- | --- | --- |
| HWP 5 (`.hwp`), also with a password | Yes | Yes |
| HWPX (`.hwpx`) | Yes | Yes |
| HWP 3 (`.hwp`) | Yes | As HWP 5 or HWPX |
| HWPML (`.hml`) | Yes | Yes, if the document was opened from HWPML |
| PDF | Import as HWPX or HWP | Yes |
| SVG, Markdown, plain text, DocLang | No | Yes |
| PNG | No | Yes, with the feature `native-skia` |
| CSV | Into a table or chart | From a table or chart |

It lays out tables with merged and nested cells, text boxes, pictures, equations, charts, columns, footnotes, endnotes,
headers, footers, master pages and vertical text.

## What is known to be wrong

- In 2 of 5,000 documents with random long tables, 6 lines are on no page. In 138 of them, some lines are on two pages.
- After an edit, some documents have one page more than in Hancom's program. After many edits, some have another number of pages when they are opened
  again.
- Inline pictures stand about 2 mm too high.
- In vertical text of a narrow cell, a bracket lies on the next letter.
- Hancom's program moves a table into the text area if it starts slightly above it. This engine does not.
- The line breaks come from tables of widths for the fonts of Hancom. For other fonts they can differ.

## Licence and thanks

The licence is [MIT](LICENSE), the same as the licence of rhwp.

| Part | Authors |
| --- | --- |
| [rhwp](https://github.com/edwardkim/rhwp), the original engine and editor | Edward Kim and the [contributors of rhwp](https://github.com/edwardkim/rhwp/graphs/contributors) |
| The changes of rocket-hwp, listed in [FORK.md](FORK.md) | Shaun "Hoseong" Cheon ([Pocketart](https://github.com/Pocketart)) |

Most of the code comes from rhwp. Thank you for this work, and for making it free for everybody. If you do not need the changes
of this fork, use rhwp. It also has browser extensions and apps.

If you copy this software or a large part of it, keep both copyright lines and the text of the licence.

[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) lists the other software and the fonts in this repository.

This fork is not the original, and it has no connection with Hancom. "Hancom", "Hangul", "HWP" and "HWPX" are names of Hancom
Inc. The engine follows the format documents that Hancom publishes: "본 제품은 한글과컴퓨터의 한글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다."
