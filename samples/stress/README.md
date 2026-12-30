# Large documents for load tests

The owner of this repository made these documents to load the engine. All companies, people, signatures and numbers in them
are invented. HWP for Mac saved each document as HWP and as HWPX, and made the PDF in
[pdf/hancom-mac/stress](../../pdf/hancom-mac/stress).

`CottonCandy-NNN` is a project report with NNN pages: 25, 50, 100, 150, 200, 250, 300 and 350. The larger ones repeat the
same kinds of pages with other content. So they show how the time grows with the size of a document. Each one has:

- long tables that continue on the next pages, with merged cells, repeated heads and a picture in most rows
- photos of up to 540 kB, a chart, signatures and colored cells
- in the document of 350 pages: 499 tables

`IceRD-NNN` is a research report with 25, 50, 100, 150 or 200 pages. Each one has:

- many sections, 40 in the document of 200 pages, with upright and wide pages
- photos beside the text and photos that lie on each other
- charts, wide tables, and tables with long text in their cells that continue on the next pages
- in the document of 200 pages: 215 tables

`tests/fixtures/stress/results.tsv` has the pages and the wrong lines of each file.
[docs/BUILDING.md](../../docs/BUILDING.md#test) says how to add a document.
