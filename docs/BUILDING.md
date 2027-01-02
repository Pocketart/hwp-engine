# How to build, test and measure

## What you need

| For | Program |
| --- | --- |
| The engine and the command line | Rust 1.101.0. `rustup` installs it from `rust-toolchain.toml` |
| The WebAssembly package | The target `wasm32-unknown-unknown` and [wasm-pack](https://github.com/drager/wasm-pack) |
| The tests | [cargo-nextest](https://nexte.st) and Node.js 22 or later |
| The editor | Node.js 22 or later |
| The tests of the editor in the browser | Chrome or Chromium. One of them needs Python 3 with `pypdf` |
| The measurements | Python 3 with `pypdfium2`, and Chromium |

## Build

```bash
cargo build --release                                  # target/release/rhwp, rhwp-q and rhwp-agent
cargo build --release --features native-skia           # also writes PNG, and PDF without SVG
scripts/wasm-pack-locked.sh --target web --out-dir pkg # the WebAssembly package in pkg/
```

A build shows no warning. If you see one for code that nothing uses, delete this code.

The WebAssembly package uses the SIMD instructions of the browser. Chrome 91, Firefox 89, Safari 16.4 and all later
versions have them. An older browser cannot open the package. To make a package for it, set `RHWP_WASM_SIMD=0`:

```bash
RHWP_WASM_SIMD=0 scripts/wasm-pack-locked.sh --target web --out-dir pkg
```

The editor in `rhwp-studio` uses the package in `pkg/`:

```bash
cd rhwp-studio
npm ci
npm run dev            # opens the editor on http://localhost:7700
npm run build          # writes it into rhwp-studio/dist
```

## Test

Run all of this before a push of changed code:

```bash
node scripts/rust-test-suite-manifest.mjs --prepare    # writes tests/generated from tests/cases
cargo nextest run --cargo-profile release-test --tests --no-fail-fast
(cd rhwp-studio && npm test && npm run build)          # needs pkg/
(cd rhwp-studio && npm run e2e)                        # the editor in Chrome without a window, needs pkg/
(cd npm/hwpctrl-ocx && npm run test:contract)
cargo fmt --all                                        # the format of the Rust code
node scripts/writing.mjs                               # the documents, see WRITING.md
```

- After a changed line, the engine tests build in 22 seconds and run in 215, with 12 processors. A first build takes 271 seconds. The
  folder `target/release-test` needs about 9 GB.
- nextest starts as many tests as the computer has processors. A test must not start threads of its own. If a test needs more
  than 10 seconds, divide it. `tests/common/parts.rs` divides a check of many files into 48 tests. If you cannot divide a
  test, add it to `.config/nextest.toml`, so that it starts first.
- A large engine test needs 0.8 GB of memory, and one needs 1.7 GB. If a computer has many processors and less than 1 GB for each,
  add `--test-threads NUMBER`.
- `page_limits_of_all_samples` opens each sample one time and examines each page for four faults. Add a new check of all
  samples there. A new test that opens all samples again needs about 14 seconds more.
- The test of a command uses `proof` in `tests/common/nothing_lost.rs`. Give it the document and the command. It looks for
  lost content, for things that no page shows, and for other pages after a save. Then it does an undo and a redo.
- `hidden` in `measure/lost_letters.rs` finds each letter, number, sign, emoji, table, cell, picture, equation, form and note that
  no page shows, and each letter with another look: bold, italic, underline, strikethrough, color or size. It looks for each one at
  its own place. So a number that the program adds cannot hide a number that is lost.
- `the_pages_after_edits_of_all_types` uses it with all samples: after the opening, after edits, and after a save. It writes numbers,
  signs, emojis and the letters of 16 languages in the paragraphs, cells, captions, text boxes and notes of each document. It also
  compares whole numbers and all parts of the document. Its list of known faults can only become shorter. If a new command can move
  text, add it to `random_edits.rs`. If a new kind of text is important, add it to `tests/common/characters.rs`.
- `each_value_stays_in_its_cell` writes another amount into each cell of real documents. It looks for each amount in its row and its
  column: in the saved files, on the pages, and after new and deleted rows and columns. A check that only counts does not
  find two amounts that change their cells. So compare documents with `changes` in `tests/common/everything_in.rs`, and pages
  with `places` in `measure/lost_letters.rs`.
- A new test is a file in `tests/cases`. After you add or remove one, run the first command again.
- `node scripts/run-rust-test.mjs NAME` runs one file of `tests/cases`. **Use it while you work.** After a changed line it
  takes about 15 seconds.
- `npm run e2e` runs all browser tests in 329 seconds on a Mac with 12 processors and 32 GB. The processors and the memory of the
  computer decide how many tests run at the same time. The second run is faster, because it starts the longest tests first.
- `npm run e2e -- NAME` in `rhwp-studio` runs only the browser tests with this text in their file name. It starts the server.
  The output of each test is in `output/e2e/logs`.
- The browser tests can use the fonts of `ttfs/redistributable`. On a Mac, `npm run e2e` shows them to Chrome and hides them
  at the end. On another system, install them. If a test needs one more font, add it there in its own folder, with a
  README, its source and its licence. The licence must permit copies.
- `npm run e2e -- work-` does the work of a person: paragraphs, formats, tables and photos in existing documents of `samples`. It uses the
  scenes of the benchmark, but shorter. It compares each saved document with what it must be, looks for hidden texts and for texts on
  other texts, and counts the calls to the engine for each key. `the_work_of_a_person_loses_nothing` does the same work in the engine. If you change a text or a place in
  `measure/work/scenes.mjs`, run `node measure/work/scenes.mjs --json > tests/fixtures/work/scenes.json`.
- `rhwp-studio/e2e/known-failures.txt` has the browser tests that failed before, with the reason. The command fails for each
  other failure.
- `the_page_counts_of_hancom_for_mac` compares page counts with files that HWP for Mac made. If a repair changes a count, the
  test shows the lines to change in `tests/fixtures/hancom_mac/known_faults.tsv`. `tools/hancom_mac/export.sh` makes more files on a
  Mac. They contain the login name of the person who made them, so replace it before you commit them.
- `the_public_documents_match_hancom` compares the documents of `samples/public`, `samples/stress`, `samples/functions` and
  `samples/work` with PDFs that HWP for Mac made: the pages, the lines on each page, and the pages after a save. The first command below
  adds the documents of a folder to `samples/public`. With `--stress` it adds them to `samples/stress`, which is for
  documents that load the engine. With `--functions` it adds them to `samples/functions`, for documents that show one function.
  `samples/work` has documents after the work of a person in the editor, and its README says how to make them again. `--work` adds them.
  The tool corrects Korean file names from a Mac and removes your login name from the files. Then run the test, and copy the new rows:

  ```bash
  .venv/bin/python measure/add_document.py FOLDER         # or DOCUMENT.hwpx DOCUMENT.pdf
  node scripts/run-rust-test.mjs the_public_documents_match_hancom
  cp output/public-results.tsv tests/fixtures/public/results.tsv
  ```

- `the_edited_documents_match_hancom` compares 14 real documents that our engine edited with what HWP for Mac made from them: the
  text of the PDF, and the saved file. Each one has numbers, signs, emojis and 16 languages in its text, cells, captions and notes.
  The comment in `measure/edited_documents.rs` has the commands that make more of them.
- `cargo test` and `cargo run` print the Korean texts of the command line, because the tests of rhwp read them.
  `.cargo/config.toml` sets `RHWP_LANG=ko` for this. The program that you build prints English.
- `cargo +nightly fuzz run TARGET` in `fuzz` looks for input that stops the engine.

**What the saved lists compare with.** No test compares with rhwp. Only the benchmarks do.

| List in `tests/fixtures` | The engine must be |
|---|---|
| `public`, `stress`, `functions`, `work`, `edited`, `hancom_mac`, `oracle_page_count_baseline.tsv` | the same as Hancom's program. Each number that is different has a row |
| `pages_after_edits.tsv`, `text_stays_on_the_pages.tsv` | the same after an edit or a save as before it. The rows have the faults of the last version, and they can only become fewer |
| `body_overflow_baseline.tsv`, `off_canvas_baseline.tsv`, `text_overlap_baseline.tsv`, `overflow_cell_baseline.tsv` | not worse than the last version: the number of layout faults in each document |

This repository has no server that runs the checks. The person or agent who pushes must run them.

## Texts of the editor

The interface has 17 languages. `rhwp-studio/src/i18n/locales` has one file for each language. The editor loads only the file of the
language in use. The English file decides the keys, and English shows where a language has no text.

1. Add the key to `en.ts` and `ko.ts`. In the code, `t('key')` gives the text. In `index.html`, `data-i18n="key"` does this.
2. Print the missing texts of each language, translate them, and add them. A unit test refuses a missing text:

   ```bash
   cd rhwp-studio
   npm run texts                      # the missing and the faulty texts of each language
   node texts.mjs ja > new.json       # the missing texts of one language, in English
   node texts.mjs ja new.json         # adds the translated texts to the language
   ```

- Use the words of Word and Google Docs in the language. For a feature that only Hancom has, translate the English text.
- Start a command or a title with one capital letter: `Select all`, not `Select All`. German keeps the capital letters of its nouns.
- Delete a text that the code does not use. `tests/i18n-keys.test.ts` finds it.
- Keep the names in braces, for example `{p1}`, and the space at the start and the end. The last command refuses other texts.
- The unit tests refuse a Korean text in the code outside the language files. `tests/korean-texts-in-code.test.ts` has the exceptions.
- If an action does not work, use `showFailure()` or `describeFailure()`. They tell the user which action failed, and write the text
  of the engine to the console. Throw a `UserError` only for a text that helps the user.
- The browser tests have a Korean system. For another language, use `{ languages: ['ja-JP'] }`. A unit test that reads Korean texts
  imports `support/korean-system.ts` first.
- Arabic and Urdu go from right to left. In CSS, use `margin-inline-start` instead of `margin-left`. `src/styles/direction.css`
  has the exceptions.

## Measure

[measure](../measure) has the scripts. Stop other work on the computer first, because it changes the times.

**Speed.** One command measures the WebAssembly packages, in Node.js and in Chromium:

```bash
node measure/run.mjs pkg --quick                  # 25 seconds: one round with the longest document
node measure/run.mjs before=OLD/pkg pkg --quick   # 50 seconds: two builds, and only what changed
node measure/run.mjs pkg --save                   # 4 minutes: everything, with the results, tables and charts
```

- While you make the engine faster, use the second command. Before a merge, use the third one.
- The files of `measure/cases` have the cases: `speed` for the editor, `program` for common edits, `formats` for formats of letters, and
  `batch` for agents and several people. `--case batch` runs one of them, and `--only waste` one document.
- `--public` measures the documents of `samples/public` instead, and `--stress` the large ones of `samples/stress`.
- `CHROME` is the program of Chromium or Chrome, if it is not in a usual place.
- The times of rhwp and HWP for Mac are saved, because those programs do not change. Do not measure them again. For a new case, measure
  rhwp one time with `rhwp=OLD/pkg --case NAME --save`.

**The work of a person** in the finished editor, from the key to the screen. It needs `npm run build` in `rhwp-studio`. The folder
`../rhwp-studio/dist` beside the package must have the editor of this package:

```bash
node measure/run.mjs pkg --case work --quick      # the short form, 84 seconds
WORK_KEEP=FOLDER WORK_MINUTES=5 node measure/run.mjs rhwp=OLD/pkg pkg --case work   # everything, in turns of five minutes
WORK_PARTS=rework node measure/run.mjs pkg --case work --quick   # one part. The names are in measure/work/scenes.mjs
```

The person types 200 words in a minute, in all programs and in the browser tests. Return between two paragraphs is one of the keys, and
it has its own row in the results: "new paragraph". `WORDS` in `measure/work/person.mjs` is the only place for the speed. A part does not
count if its real speed is more than 5 percent lower.

The complete case uses one browser, and nothing else can work on the computer. Each part waits until the other programs use less than half a
processor for ten seconds. If they use more while the part runs, the case measures the part again. The programs take turns with each
part. It needs about 20 minutes for each program. The checks of the saved files come after the last part, and the computer can be busy then.

`WORK_KEEP=FOLDER` keeps the result of each part, and the next run does not measure it again. With `WORK_MINUTES`, the run ends before a part
that needs more time, and its exit code is 3. Run the same command again until the exit code is 0. Then add `--save` one time, to write the
results, the tables and the charts. To measure one part of one program again, delete its file in the folder, and run the command again.

**One edit at a time**: `edits` measures each type of edit: letters, Return, tables, pictures, pastes, undo, and the same 14 formats.
It uses the engine without a browser. It also makes random edits, and compares the pages with a full layout. `check` writes one line
for each edit. To prove that a change keeps the pages, compare the lines of two builds. `undo` does an undo and a redo after
each random edit, and prints those with other pages. `saved` types a letter in some paragraphs of each document. It prints the
lines that a save moves, that an undo leaves moved, and that the letter moves above itself. `lost` makes simple edits, for example
Return or text to table, at some places of each document. It prints each edit that takes letters from all pages, and the same after a
save. With `--visible`, a letter below the paper or outside its cell also counts:

```bash
cargo run --profile release-test --example edits -- time 5 samples/issue10455/cheonan-waste-plan-full-252p.hwp
cargo run --profile release-test --example edits -- check 4 12 samples --pages 12 > new.txt
cargo run --profile release-test --example edits -- show 3 7 samples/exam_kor.hwp
cargo run --profile release-test --example edits -- undo 2 12 samples --pages 12
cargo run --profile release-test --example edits -- saved 6 samples --pages 12
cargo run --profile release-test --example edits -- lost 3 samples --pages 8 --visible --kinds Return,TextToTable
```

**HWP for Mac.** `tools/hancom_mac/times.py` measures common edits in Hancom's program on a Mac, and `measure/results/hancom-mac.json`
has the results. They are a fixed baseline for HWP 12.30.0. Repeat them only for a new version of HWP or a new edit, and then with `--only`.
The script needs the screen and the keyboard for about 25 minutes. The case `program` does the same edits with the engine.
`tools/hancom_mac/work.py measure/results/hancom-mac-work.json` does the work of a person in the same way, and it can do single parts.

**Tables and charts** of README.md and docs/BENCHMARKS.md. `--save` makes them from the saved results. Never change them by hand. Each result
has two charts: the times in ms, and `NAME-faster` with bars such as "2.8x faster". Both have a logarithmic scale with labels, also when all
values are near each other. A page that shows new results has both. These commands make them again, or find one that does not show the results:

```bash
node measure/charts.mjs && node measure/report.mjs
node measure/charts.mjs --check && node measure/report.mjs --check
```

**Functions.** [FEATURES.md](FEATURES.md) compares the functions of the editor with those of rhwp. After you add one, change `docs/features.tsv`
and run `node scripts/features.mjs`. With `--check` it finds a table that does not show the data.

**Correctness.** `correctness` counts what the pages do not show, and what a save or an undo changes, in all documents of `samples`. It uses
the checks and the edits of the tests. This measures this fork again, beside the saved values of rhwp:

```bash
cargo build --profile release-test --example correctness
node measure/correctness.mjs --engine rocket-hwp=target/release-test/examples/correctness --save
node measure/charts.mjs && node measure/report.mjs
```

- **The values of rhwp are fixed.** rhwp does not change, so nobody measures it again. `measure/results/correctness-rhwp.tsv` has them for
  each document. The differences in `correctness-rocket-hwp.tsv` show which documents are better or worse than before.
- The tables count only documents that both engines finished with the same edits. If you change an edit in `random_edits.rs` or
  `characters.rs`, or add a document, the tables leave out the documents that rhwp did not measure in this way.
- All runs need about 4 hours of one processor. `--jobs N` sets the number of processes, and `--kind undo,hancom` leaves the long ones out.
- `measure/correctness-rhwp.patch` has the few lines that the check needed in rhwp. The top of `measure/correctness.rs` says how to use it.

**Layout**, against PDFs that Hancom's program made. It takes about 30 seconds, and with `--all` about
3 minutes. A second run is faster, because it compares only the pages that changed:

```bash
python3 measure/layout.py --engine rhwp=OLD/target/release/rhwp --engine fork=target/release/rhwp
```

The top of the script says how it selects the documents. All builds use the fonts of the computer. `--public` measures the
documents of `samples/public` instead, and shows a row for each document. `--stress` does this with `samples/stress`, and
`--functions` with `samples/functions`.

**Files**: this tool opens each document, saves it as HWP and as HWPX, and opens the saved files again. `check` writes one line for
each document, with a hash of its pages, its content and each part of the saved files. Two builds that write the same lines open
and save the same documents. `time` measures each step:

```bash
cargo run --profile release-test --example files -- check samples > new.txt
cargo run --profile release-test --example files -- time 5 samples/hwpx/exam_kor.hwpx
```

**Long tables** without a PDF. The first command makes documents with random tables. The second one counts the lines that
are on no page:

```bash
node measure/tables.mjs pkg output/tables 100
python3 measure/layout.py --engine rhwp=OLD/target/release/rhwp --engine fork=target/release/rhwp --made output/tables
```

## Release

Each release has three files. Ntocc loads the first two, so a release without them does not work for it:

| File | What it does |
| --- | --- |
| `viewer.wasm.br` | Opens a document, lays out its pages in pieces and paints them on a canvas |
| `reader.wasm.br` | Reads only the text and the tables |
| `LICENCES.txt` | The licences of all parts |

1. Run all tests, and push the commit to `main`.
2. Build the files. The two programs are in the folder `apps/web/engines/hwp` of Ntocc, which is private. Do not copy them into
   this repository.

   ```bash
   node scripts/release.mjs NTOCC/apps/web/engines/hwp COMMIT    # writes output/release
   ```

3. Load the files of the last release into a folder, with `viewer.js` and `reader.js` of Ntocc. Then open documents with both:

   ```bash
   node scripts/release-check.mjs --old LAST_RELEASE --every 12
   ```

   `--only TEXT` opens all documents with this text in their name. Use it for a document that must change.

4. Look at each difference. Then publish the three files as the next `viewer-N`, with the same text as the last release.
5. Give Ntocc the files in `output/release/ntocc`. Its JavaScript must come from the same build as the two files.

The numbers go up by one: `viewer-1`, `viewer-2`. Never change the files of a release, because Ntocc knows their SHA-256.

## Folders

| Folder | Content |
| --- | --- |
| `src` | The engine: `parser`, `model`, `document_core`, `renderer`, `serializer`, `wasm_api`. The command line is in `src/cli` |
| `crates`, `vendor` | Parts of the engine, and changed copies of other libraries |
| `tests` | Tests. `tests/cases` has one file for each subject, `tests/fixtures` has their data |
| `samples`, `pdf`, `saved`, `template` | Documents, and PDFs that Hancom's program made from them |
| `mydocs` | Documents and data that tests of rhwp read at this path. It has no pages for people |
| `rhwp-studio` | The editor in the browser |
| `npm` | The packages `@rhwp/editor` and `@rhwp/hwpctrl` |
| `bindings/Native`, `rhwp-shared` | A C interface of the engine, and code that several parts use |
| `assets`, `ttfs`, `data` | Free fonts and tables of widths, with their licences |
| `scripts`, `tools` | Programs that make tables, fonts or test data |
| `fuzz` | Programs that try random input |
| `measure` | The measurements of speed and layout |
| `brand` | The logo, the icons and the script that draws them |
