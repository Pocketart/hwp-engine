<p align="center"><img src="brand/hero.svg" alt="rocket-hwp, 로켓문서: a rocket with the letter ㅎ as its window comes out of an egg" width="100%"></p>

# rocket-hwp

**The high-performance fork of [rhwp](https://github.com/edwardkim/rhwp)**, in Korean `로켓문서`. An engine for HWP and
HWPX, the document formats of Hancom. It opens, lays out, edits and saves documents, as a Rust library, in the browser and on
the command line. It is for people and programs that need fast editing, and pages that look the same as in Hancom's program.

## Speed

Common edits in the middle of a plan with 252 pages, in rhwp, in this fork and in Hancom's own program:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/program-waste-dark.svg">
  <img src="docs/charts/program-waste-light.svg" alt="Times of common edits in a plan with 252 pages: rhwp, rocket-hwp and HWP for Mac" width="100%">
</picture>

This fork needs about half the time of rhwp for a letter, a new paragraph and a paste, and about one seventh for bold letters. In this long
plan, HWP is still more than two times faster for letters and new paragraphs. This is the next target. This fork opens the plan in 315 ms, rhwp in 400 ms and HWP in
1,080 ms.

The engines ran in a browser, and all pages are correct after each edit. For HWP it is the processor time of the full program, so compare
only large differences.

Three samples of this repository in the browser, rhwp → rocket-hwp. "Visible" is the time until the letter is on the screen:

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

### Many edits, and several people

An agent can make 1,000 edits in one batch, and the pages follow one time at the end:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/agent-waste-dark.svg">
  <img src="docs/charts/agent-waste-light.svg" alt="Times for 1,000 edits in one batch in a plan with 252 pages: rhwp and rocket-hwp" width="100%">
</picture>

Twenty people edit the same document in turns. They type, make tables and pictures, and paste three pages with their tables:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/charts/people-waste-dark.svg">
  <img src="docs/charts/people-waste-light.svg" alt="Times of each step when 20 people edit a plan with 252 pages: rhwp and rocket-hwp" width="100%">
</picture>

A letter takes 18 ms with all pages correct, and 47 ms in rhwp. All 1,000 bold edits of the agent take 209 ms, and 1,325 ms in rhwp.
Words in plain text are not much faster in a batch: 142 → 136 ms. A new table is the slowest step: 181 → 157 ms.

**These parts fail or are not supported.** They are targets for later work, not promises:

- **Failed: the number of pages after a save.** After many edits, a file can have another number of pages when it is opened again. After 1,000 words in
  table cells, the waste plan has 285 pages before and 259 after. rhwp has the same fault.
- **Failed: the same pages from a batch and from single edits.** In the Korean exam, 3 of 23 pages are different.
- **Not supported:** a batch with a wrong edit is not taken back as a whole. The edits before the wrong one stay.
- **Not supported:** undo for one person. A saved state restores the full document, so it also removes the later work of others.
- **Not supported:** two different edits of the same place are not merged. The program around the engine must put them in an order.

All values are medians, measured on 30 December 2026 on an Apple M2 Max with 32 GB. rhwp is `915ddb6e8`, and this fork is `7123cacfe`.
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
| Documents that show all their text | 60 of 100 | **99 of 100** |
| Lines that are on no page, of 17,323 | 4,101 | **1** |

A nested table can be longer than its page. This fork continues it on the next page, and Hancom's program cuts it at the end of the paper.

Measured on 30 December 2026: rhwp `915ddb6e8` against this fork `7123cacfe`. Both used the same fonts, all of them free. The
fonts of Hancom were not installed.

## Repeat the measurements

Build both versions as in [docs/BUILDING.md](docs/BUILDING.md). Then run:

```bash
# Speed: the WebAssembly packages, in Chromium
CHROME=/usr/bin/chromium node measure/speed.mjs rhwp=OLD/pkg rocket-hwp=pkg --rounds 5
# Common edits, beside the saved times of HWP for Mac
CHROME=/usr/bin/chromium node measure/program.mjs rhwp=OLD/pkg rocket-hwp=pkg
# Many edits in one batch, and several people
node measure/batch.mjs rhwp=OLD/pkg rocket-hwp=pkg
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

`rhwp-studio` is a complete editor on top of this package. [npm/editor](npm/editor/README.md) puts it into another page.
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

- One of the 100 documents with random long tables still loses one line, in a cell with several long nested tables.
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
| The changes of rocket-hwp, listed in [FORK.md](FORK.md) | Shaun "Hoseong" Cheon ([Pocketart](https://github.com/Pocketart)) and the contributors of this repository |

Most of the code comes from rhwp. Thank you for this work, and for making it free for everybody. If you do not need the changes
of this fork, use rhwp. It also has browser extensions and apps.

If you copy this software or a large part of it, keep both copyright lines and the text of the licence.

[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) lists the other software and the fonts in this repository.

This fork is not the original, and it has no connection with Hancom. "Hancom", "Hangul", "HWP" and "HWPX" are names of Hancom
Inc.
