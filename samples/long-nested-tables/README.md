# Nested tables that are higher than a page

The editor of this fork and `measure/tables.mjs` made these documents. They have no private content. The marks L0001,
L0002 and so on number the lines. The number at the end of a name is the number of lines.

## Compared with Hancom's program

HWP 12.30 for Mac made the PDFs in [pdf/long-nested-tables](../../pdf/long-nested-tables). The HWP document and the HWPX
document give the same pages. The outer table can divide in a cell.

| Document | Nested table | Lines on no page in Hancom's program |
| --- | --- | --- |
| `inline-long-row-87` | inline, one row with 70 lines | L0054 to L0086 |
| `inline-long-merged-cell-90` | inline, a merged cell with 70 lines | L0054 to L0077, L0084 to L0089 |
| `floating-long-row-87` | not inline, one row with 70 lines | none |
| `floating-long-merged-cell-90` | not inline, a merged cell with 70 lines | none |

Hancom's program puts an inline table on one page and cuts it at the end of the paper. This engine never loses text, so
the table continues on the next pages. This difference is intended.

The text of a PDF also has the lines below the end of the paper, up to L0083.

## Without a PDF

| Document | What it shows |
| --- | --- |
| `centered-cell-78` | A centered cell with a nested table. The text started too low, and the cell cut its last line. |
| `centered-merged-cell-43` | The same in a merged cell. |
| `merged-rows-329` | The first two rows have only merged cells, and they end before the table ends. |
| `low-declared-height-87` | The nested table declares less height than its text needs. It has the lines L0001 to L0030 and L0081 to L0087. |
| `stretched-rows-254` | The declared height of the table is more than its text needs, so the first row is painted higher. |
| `stretched-last-row-93` | The same for the last row, which went over the line below the table. |
| `nested-table-at-page-end-56` | The first row starts with a nested table that is higher than the rest of the page. |
| `merged-rows-at-page-end-354` | The same for rows of a merged cell in the middle of the table. |
| `merged-cells-divided-by-height-62` | A row that has only merged cells is the last row of the page, and the page has space for a part of it. |
| `rest-of-merged-rows-552` | Such a row continues on the next page with the rest of its height. |
| `nested-rest-of-merged-cell-297` | The rest of a merged cell of a nested table is higher than the last row of this cell. |
| `high-declared-height-60` | Only the declared height of the table goes below the page. The line below the table was lost. |
| `row-on-three-pages-297` | One row starts before a page and ends after it. |
| `row-of-nested-tables-213` | A row with short text beside nested tables that are higher than a page. |
| `stretched-whole-table-49` | A table fits on the page with the height of its text, but not with its declared height. |
| `merged-cell-beside-rows-156` | A merged cell needs more height than its rows, and each of them has text of its own. |
| `merged-cells-with-one-end-338` | Two merged cells end in the same row. One of them starts lower. |
| `merged-cell-before-divided-rows-319` | A merged cell continues on a page where other rows divide after it. |
| `ended-rows-98` | Rows that ended on page 2 took a part of the height of a merged cell on page 3. |
| `row-without-own-cells-503` | A row that has only merged cells is higher than the space at the end of the page. |
| `whole-merged-cell-151` | A whole merged cell is on one page with a divided row, and it is higher than its rows. |
| `nested-table-without-saved-line-32` | The file has no saved line for the nested table, and it has saved lines before it. |
