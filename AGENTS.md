# Working on this fork

This is a fork of [rhwp](https://github.com/edwardkim/rhwp), an engine for HWP and HWPX documents. One person maintains it.
Its aims are speed, and pages that look the same as in Hancom's program.

## Start here

1. [README.md](README.md): what the engine does, and how it compares with rhwp.
2. [FORK.md](FORK.md): each change of this fork, and the known faults.
3. [docs/BUILDING.md](docs/BUILDING.md): how to build, test and measure, and what is in each folder.
4. [docs/MERGING.md](docs/MERGING.md): how to take a new version of rhwp.

## Rules

- **Never lose text.** If a layout is not certain, a line in a wrong place is better than a line on no page.
- Each repair is one commit with a test that fails without it. Add a row to [FORK.md](FORK.md).
- Before you make the engine faster, measure. After it, prove that the pages are the same. Write both numbers down.
- After you change the layout, run `measure/layout.py` with the engine before and after. If a document is worse, find out
  why.
- Keep merges from rhwp easy. Do not translate, format or move code and comments of rhwp. Put new code into new files.
- Before you delete a sample, a PDF or a file in `mydocs`, look for tests that read it.
- Never add a private document or a font without a free licence, and no PDF or picture that contains one.
- Never rewrite the history of `main`, and never force-push.
- Do not discard work that is not committed. Another person or agent can have work in the same folder.
- A commit message is one plain sentence that says what changed. Do not name an issue of rhwp in it.
