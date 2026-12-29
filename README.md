<p align="center"><img src="brand/hero.svg" alt="rocket-hwp, 로켓문서: a rocket with the letter ㅎ as its window comes out of an egg" width="100%"></p>

# rocket-hwp

**The high-performance fork of [rhwp](https://github.com/edwardkim/rhwp)**, in Korean `로켓문서`. An engine for HWP and
HWPX, the document formats of Hancom. It opens, lays out, edits and saves documents, as a Rust library, in the browser and on
the command line. It is for people and programs that need fast editing, and pages that look the same as in Hancom's program.

## Speed

A long document that a script made: 72 pages with tables in tables. The time for the change and the new page:

| | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Open the document | 1,060 ms | **634 ms** |
| A letter in plain text, with all page breaks | 289 ms | **91 ms** |
| A letter in a table in a table, with all page breaks | 383 ms | **162 ms** |
| A new paragraph | 387 ms | **160 ms** |
| A new row in a table | 1,031 ms | **225 ms** |
| A letter in plain text, with the page breaks later | 25 ms | 24 ms |

In a browser, a letter in a table in a table of this document is visible after 133 ms. In rhwp it takes 457 ms.

Not every step is faster, and a few are slower. These are three samples of this repository in a browser, rhwp → rocket-hwp:

| ms | Exam paper | Analysis, 82 pages | Handbook, 383 pages |
| --- | ---: | ---: | ---: |
| Open the document | 371 → 276 | 943 → 545 | 2,086 → 2,016 |
| A letter in plain text, visible | 66 → 65 | 5.5 → 7.2 | 77 → 8.5 |
| A letter in plain text, with all page breaks | 124 → 85 | 225 → 65 | 138 → 60 |
| A letter in a long table, visible | 114 → 92 | 40 → 43 | 80 → 56 |
| A letter in a table in a table, visible | 227 → 188 | 264 → 28 | 215 → 158 |
| A new row in a table | 65 → 56 | 845 → 155 | 572 → 200 |
| Paint a page | 40 → 41 | 3.0 → 4.3 | 43 → 50 |
| Paint one line of a page | 3.9 → 5.1 | 0.8 → 1.2 | 3.5 → 4.9 |

**These are first numbers from a busy computer.** Other work ran beside them, so small differences mean nothing. The version of
rhwp is always `915ddb6e8`. The long document was measured on 29 December 2026, with the changes for speed but before the repairs
of tables. The samples were measured on 30 December 2026, with both, in one round. All values are medians. Both computers have
an Intel Xeon E5-2683 v4 (2.10 GHz, 64 threads), the first with 125 GB of memory, the second with 91 GB.

## Layout

The pages beside the PDFs that Hancom's program made from the same files. The documents are all samples that have such a PDF:
1,540 files, chosen by a rule before the first result.

| | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Documents with the correct number of pages | 1,534 (99.6 %) | 1,534 (99.6 %) |
| Lines on the correct page, of 656,859 | 641,818 (97.71 %) | 641,818 (97.71 %) |
| Lines within 1 mm of their place | 616,423 (93.84 %) | 616,423 (93.84 %) |
| Lines not found | 7,913 | 7,913 |
| Distance of a line from its place, median | 0.04 mm | 0.04 mm |

**Here both versions are the same, line for line.** The fork repairs tables that are longer than a page, and the samples have
almost none of the difficult ones.

So a script makes 100 documents with random long tables, with merged cells and tables in cells. This table counts only text
that is on no page. There is no PDF of Hancom's program for it:

| | rhwp | rocket-hwp |
| --- | ---: | ---: |
| Documents that show all their text | 60 of 100 | **68 of 100** |
| Lines that are on no page, of 17,323 | 4,101 | **3,799** |

The rest is lost in both versions, in the cases that [the list below](#what-is-known-to-be-wrong) names. No document shows less
text than in rhwp.

Measured on 30 December 2026: rhwp `915ddb6e8` against this fork `8abfa5bc4`. Both used the same fonts, all of them free. The
fonts of Hancom were not installed.

## Repeat the measurements

Build both versions as in [docs/BUILDING.md](docs/BUILDING.md). Then run:

```bash
# Speed: the WebAssembly packages, in Chromium
CHROME=/usr/bin/chromium node measure/speed.mjs rhwp=OLD/pkg rocket-hwp=pkg --rounds 5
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

- Text can be missing in some long table cells: a cell that is longer than a page, inside a table in
  another cell. A long table in a cell that is divided between cells. Some tables three deep. Merged cells that overlap over
  more than two pages.
- Inline pictures stand about 2 mm too high.
- In vertical text of a narrow cell, a bracket lies on the next letter.
- Hancom's program moves a table into the text area if it starts slightly above it. This engine does not.
- The line breaks come from tables of widths for the fonts of Hancom. For other fonts they can differ.

## Licence and thanks

[MIT](LICENSE), as rhwp. The engine is the work of Edward Kim and the
[contributors of rhwp](https://github.com/edwardkim/rhwp/graphs/contributors). This fork is a small set of changes on top of
it. Thank you for this work, and for making it free for everybody. If you do not need these changes, use
[rhwp](https://github.com/edwardkim/rhwp): it is the original, and it also has browser extensions and apps.

[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) lists the other software and the fonts in this repository.

This fork is not the original, and it has no connection with Hancom. "Hancom", "Hangul", "HWP" and "HWPX" are names of Hancom
Inc.
