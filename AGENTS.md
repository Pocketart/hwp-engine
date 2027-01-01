# Working on this fork

This is a fork of [rhwp](https://github.com/edwardkim/rhwp), an engine for HWP and HWPX documents. One person maintains it.
Its aims are security, speed, pages that look the same as in Hancom's program, and easy work for people and agents.
It does not take new versions of rhwp.

It is for very long proposals and reports with complex tables and a lot of formatting, and for many agents that edit them at the same time.
If you must choose between two tasks, take the one that helps these documents more. Measure with long documents, not only with short ones.

## Start here

1. [README.md](README.md): what the engine does, and how it compares with rhwp.
2. [FORK.md](FORK.md): each change of this fork, and the known faults.
3. [docs/BUILDING.md](docs/BUILDING.md): how to build, test and measure, and what is in each folder.

## How to write

**Write all documentation in English, in ASD-STE100 Simplified Technical English, at about 70 to 80 percent.** This is a
requirement of the owner. It applies to documents, new code comments, commit messages, pull requests and reports.
[docs/WRITING.md](docs/WRITING.md) has all rules and the word list. The most important ones:

- One idea in each sentence. An instruction has 20 words or fewer, a description 25 or fewer.
- Active voice and simple tenses. Start an instruction with the verb. Put the condition first.
- One word for one thing. No idioms, no contractions, no semicolons.
- Say what is true now. Leave out history, repetition and reasons that are clear.
- Korean text is only a quotation of document content, a menu item or the name of a font.

Run `node scripts/writing.mjs` before each push. It refuses documents that do not follow these rules, and Korean text. No
server checks this. `git config core.hooksPath .githooks` runs it for you at each push. It also refuses Rust code
without the standard format. `cargo fmt --all` repairs it.

## Work fast

- While you change the engine, run one test: `node scripts/run-rust-test.mjs NAME`. It takes about 15 seconds.
- While you change the editor, run one browser test: `cd rhwp-studio && npm run e2e -- NAME`. It starts all that it needs.
- Run all tests of [docs/BUILDING.md](docs/BUILDING.md#test) one time, before the push.

## Rules

- **Never lose text.** If a layout is not certain, a line in a wrong place is better than a line on no page.
- Each repair is one commit with a test that fails without it. Add a row to [FORK.md](FORK.md).
- **The test of a command looks at the pages, not only at the document.** A document can have all its text while no page shows
  it. The test proves three things, and `proof` in `tests/common/nothing_lost.rs` does all three:
  1. The document keeps its text, its objects and its numbers.
  2. Each thing is visible on a page with its format: letters of all languages, digits, signs, emojis, tables, pictures,
     equations and notes. The test looks for each one at its own place, and it counts whole numbers separately.
  3. After you save the file and open it again, the pages are the same, and each value is in its cell.
- **Use existing documents of different kinds in a test**, not only a new empty one. `samples` has notices, forms, exams, reports
  and press releases. `tests/common/characters.rs` writes texts of all kinds in their paragraphs, cells, captions and notes.
- Before you make the engine faster, measure. After it, prove that the pages are the same. Write both numbers down.
- After you change the layout, run `measure/layout.py` with the engine before and after. If a document is worse, find out
  why.
- You can change, move and delete code of rhwp, because this fork takes no new versions of it.
- **Never delete a test document, a PDF or a picture of one because no test reads it.** Write a test for it.
- Before you delete another file in `mydocs`, look for tests that read it.
- Never add a private document or a font without a free licence, and no PDF or picture that contains one.
  **One exception:** a PDF that Hancom's program exported from a document in `samples`, also after our edits, can contain
  commercial fonts.
- If a test needs a font and its licence permits copies, add it to `ttfs/redistributable` with its licence and source.
  `npm run e2e` shows these fonts to Chrome.
- Each release has `viewer.wasm.br`, `reader.wasm.br` and `LICENCES.txt`, as
  [docs/BUILDING.md](docs/BUILDING.md#release) says. Ntocc loads them.
- Never remove the copyright line of Edward Kim from a `LICENSE`, or the thanks to rhwp from the README. The licence
  requires the first one.
- Never remove or change the sentence `HANCOM_NOTICE`. Hancom requires it in the user interface, the manual, the help and the
  source. It can be small and quiet.
- Never rewrite the history of `main`, and never force-push.
- Do not discard work that is not committed. Another person or agent can have work in the same folder.
- A commit message is one plain sentence that says what changed. Do not name an issue of rhwp in it.
