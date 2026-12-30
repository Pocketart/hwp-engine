# Files from Hancom Office HWP for Mac

Hancom Office HWP for Mac 12.30.0 made these files on 30 December 2026. The source of each file is the document in `samples`
with the same folder and name.

| File | Content |
| --- | --- |
| `pages.tsv` | The page count of each document in Hancom's program, before and after one letter at the start |
| `known_faults.tsv` | Each page count of the engine that is not equal to Hancom's |
| `NAME.typed.hwp`, `NAME.typed.hwpx` | The document as Hancom's program saved it after the letter |

The PDFs are in [`pdf/hancom-mac`](../../../pdf/hancom-mac): `NAME.pdf` is the document without a change, and
`NAME.typed.pdf` has the letter. A file of more than 1 MB is not in the repository.

`tests/cases/the_page_counts_of_hancom_for_mac.rs` reads these files. It needs no Hancom program. To make more files on a Mac,
use `tools/hancom_mac/export.sh`.

This version for the Mac can use other fonts than the versions 2020 to 2024 for Windows. Thus a line can end at another
letter.

The saved files had the login name of the computer as their last author. It is replaced by `rhwptest`.
