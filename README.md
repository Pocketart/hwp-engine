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

A person types 200 words in a minute, starts paragraphs, formats selections, moves text, and pastes tables and photos. All three programs do the
same work in the same documents, for example in a [plan with 252 pages](samples/issue10455/cheonan-waste-plan-full-252p.hwp) and in an
[exam with two columns](samples/exam_math.hwp):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/work-dark.svg">
  <img src="docs/charts/work-light.svg" alt="The time from the key to the screen for eight kinds of work at 200 words in a minute: rhwp, rocket-hwp and HWP for Mac" width="100%">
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

- In three minutes of mixed work, rhwp does not answer for up to 3.9 seconds, and this fork for 0.26 seconds.
- On a processor that is four times slower, half of the letters need more than 15 seconds in rhwp, and 30 ms here.
- HWP is still faster for three things: to open the plan, to move text, and to paste a table.

### Each kind of work in numbers

One number for each kind of work in the [plan with 252 pages](samples/issue10455/cheonan-waste-plan-full-252p.hwp):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/overview-faster-dark.svg">
  <img src="docs/charts/overview-faster-light.svg" alt="How many times faster than rhwp this fork is for eight kinds of work in a plan with 252 pages" width="100%">
</picture>

The same work in milliseconds, also in Hancom's own program. Each number is the geometric mean of the named steps:

<!-- table overview -->
| [Waste plan](/samples/issue10455/cheonan-waste-plan-full-252p.hwp), 252 pages | rhwp | rocket-hwp | HWP for Mac |
| --- | ---: | ---: | ---: |
| **Open the document.** Open it with all its pages | 401 | 296 | 749 |
| **Type.** A letter and a new paragraph in text, and a letter in a table | 52 | 5.5 | 13 |
| **Format text.** Bold, color, size, font and more | 180 | 2.6 | 16 |
| **Edit tables.** A new table, a new row, a deleted row, and the undo of the table | 182 | 10 | 61 |
| **Paste and undo.** About two pages of text and tables | 103 | 58 | 50 |
| **Save.** Save it as HWP | 63 | 62 | 1,395 |
| **1,000 edits in one batch.** Words in text, words in cells, bold letters, and formats of all types | 831 | 159 | – |
| **20 people in one document.** All steps, one after the other | 37,450 | 2,177 | – |
<!-- end -->

The engines ran in a browser or in Node.js, and all pages are correct after each step. For HWP it is the processor time of the full program, so
compare only large differences. HWP is still faster for a new paragraph and for bold letters in
[one giant table](samples/issue1949_giant_cell_nested_tables_perf.hwp): 27 ms, and 34 ms here.

[docs/BENCHMARKS.md](docs/BENCHMARKS.md) has each step in five documents, and the test conditions. The
computer is an Apple M2 Max with 32 GB. rhwp is `915ddb6e8`, and this fork is `9c40f9254e` of 2 January 2027.

### Many edits, and several people

An agent can make 1,000 edits in one batch, and the pages follow one time at the end. Twenty people can edit one document in turns: they type,
make tables and pictures, and paste three pages with their tables. In the plan with 252 pages, all their work takes 2.2 seconds, and 37 seconds in rhwp.

**These parts fail or are not supported.** They are targets for later work, not promises:

- **Failed: the same pages from a batch and from single edits.** In the [Korean exam](samples/exam_kor.hwp), 3 of 26 pages are different after 1,000 words in table cells.
- **Not supported:** a batch with a wrong edit is not taken back as a whole. The edits before the wrong one stay.
- **Not supported:** undo for one person. A saved state restores the full document, so it also removes the later work of others.
- **Not supported:** two different edits of the same place are not merged. The program around the engine must put them in an order.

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

[docs/BENCHMARKS.md](docs/BENCHMARKS.md#8-correctness) has the saves, the undos, the amounts in cells, and the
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
