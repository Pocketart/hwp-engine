# One function of Hancom's program in each document

These small documents show what HWP 12.30 for Mac writes for one function, and how it draws it. This engine made the text. HWP
got the function through its own menu, saved the document, and made the PDF in
[pdf/hancom-mac/functions](../../pdf/hancom-mac/functions).

- `columns-left`, `columns-right`: the two presets of `단 설정` with a narrow column
- `columns-own-widths`: columns of 40 mm and 98 mm with a gap of 12 mm
- `columns-from-right`, `columns-facing`: the first column is at the right, or at the outer side of each page
- `columns-balanced`, `columns-parallel`: the two other kinds of columns
- `columns-parallel-rows`, `columns-parallel-spacing`, `columns-parallel-long-word`, `columns-parallel-three`: words with their
  text beside them, in rows of `평행 단`. The second has space before and after each paragraph, the third has a word that is
  longer than a page, and the last has three columns
- `columns-balanced-rows`: `배분 단` with a column break after each paragraph
- `columns-dashes`, `columns-double-line`: a line between the columns
- `new-numbers`: `새 번호로 시작` for pages, pictures, footnotes, tables, endnotes and equations. `results.tsv` counts one page
  and three wrong lines, but the pages are correct: page 2 has only the numbers of the endnotes, and three lines of three
  letters have the number of a note between them

`tests/fixtures/functions` has more files of Hancom's program, without a PDF:

- bookmarks, the shape of comments, and codes for the date and the name of the file. `the_records_are_those_of_hancom` makes
  each function with this engine and compares the records
- `text-to-table*`, `table-to-text`, `sort-*`, `paste-cells-*` and `insert-document-*`: the same command on the same text. The
  tests `tables_from_text.rs`, `sorted_lines.rs`, `pasted_cells.rs` and `inserted_document.rs` compare them.
  `insert-document-differences.json` has each line that is different

[docs/BUILDING.md](../../docs/BUILDING.md#test) says how to add a document.
