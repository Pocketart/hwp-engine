//! After an edit, each letter, number and object of the document is on a page.
//!
//! `tests/fixtures/text_stays_on_the_pages.tsv` has the faults of today. This list can only become shorter.
//!
//! `cargo run --release --example edits -- lost 5 samples` makes more edits at more places.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lost_letters::{elsewhere, hidden, make, more, places, where_hidden, Edit};
use rhwp::DocumentCore;

#[path = "../../measure/lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;
#[macro_use]
mod parts {
    include!("../common/parts.rs");
}

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn check(path: &str, edit: Edit, (s, p): (usize, usize), cells: &[(usize, usize, usize)]) {
    let mut doc = open(path);
    let before = hidden(&doc, true);
    make(&mut doc, edit, &(s, p, cells.to_vec())).unwrap();
    let lost = more(&before, &hidden(&doc, true));
    let places = where_hidden(&doc);
    assert_eq!(lost, 0, "{path} {edit:?} {s} {p} {cells:?}: {places:?}");
}

/// The same, with empty lines before the first paragraph without an object. They move all text below them.
fn check_below_empty_lines(path: &str, lines: usize) {
    let mut doc = open(path);
    let before = hidden(&doc, true);
    let paragraphs = &doc.document().sections[0].paragraphs;
    let first = paragraphs
        .iter()
        .position(|para| para.controls.is_empty())
        .unwrap();
    for _ in 0..lines {
        doc.split_paragraph_native(0, first, 0, None).unwrap();
    }
    let lost = more(&before, &hidden(&doc, true));
    assert_eq!(lost, 0, "{path}: {:?}", where_hidden(&doc));
}

/// The layout gave no place to the text of a paragraph with a table, when the paragraph got other lines.
#[test]
fn text_of_the_paragraph_of_a_table() {
    let summary = "samples/issue8652/1740000-201700020_legislation_interim_summary.hwp";
    check(summary, Edit::Letter, (0, 66), &[]);
    let in_the_line = "samples/issue7344/36312980_broken_cell_ladder_center.hwpx";
    check(in_the_line, Edit::Letter, (0, 4), &[]);
}

/// The last part of a cell did not show the end of a table in it: "the next page shows the rest", but no page did.
#[test]
fn the_last_part_of_a_table_in_a_cell() {
    let tables = "samples/table-complex.hwp";
    check(tables, Edit::TextToTable, (1, 0), &[]);
    check(tables, Edit::TextToTable, (2, 0), &[]);
}

/// The last part of a form in a cell went past the text below its inline table.
#[test]
fn the_text_below_an_inline_table_in_a_divided_form() {
    let form = "samples/hwpx/hcar-001.hwpx";
    check(form, Edit::TextToTable, (2, 1), &[]);
}

/// The last line of a divided paragraph lost its text.
#[test]
fn the_last_line_of_a_divided_paragraph() {
    check("samples/추진일정.hwpx", Edit::Return, (0, 0), &[]);
}

/// A page showed fewer lines of a paragraph than the layout gave to it. The column is narrower than a letter, so its
/// letters are on the page but not visible.
#[test]
fn a_paragraph_beside_an_object_of_the_page_before() {
    let mut doc = open("samples/issue10166/square_ole_right_lane.hwp");
    let before = hidden(&doc, false);
    make(&mut doc, Edit::CellWords, &(0, 7, vec![(0, 1, 0)])).unwrap();
    assert_eq!(more(&before, &hidden(&doc, false)), 0);
}

/// The layout did not look for footnotes in a text box that is in a cell.
#[test]
fn a_footnote_of_a_text_box_in_a_cell() {
    let note = "samples/footnote-tbox-01.hwp";
    check(note, Edit::TextToTable, (0, 0), &[]);
    check(note, Edit::TextToTable, (0, 1), &[]);
}

/// A footnote in a cell that is longer than a page went on no page.
#[test]
fn a_footnote_in_a_cell_that_is_longer_than_a_page() {
    for lines in [45, 60, 100] {
        let note = format!("samples/issue9014/footnote-{lines}-lines.hwpx");
        check(&note, Edit::TextToTable, (0, 24), &[]);
    }
}

/// The saved place of the last line, on the next page, gave the full paragraph a place on this page.
#[test]
fn a_paragraph_that_starts_on_another_page_than_it_ends() {
    let long = "samples/continuation_reset/cont_reset_F20_L70_N0.hwp";
    check(long, Edit::TextToTable, (0, 0), &[]);
}

/// The lines of moved paragraphs kept their distance from the top of the page, so they were below their new cell.
#[test]
fn text_that_moves_into_a_cell() {
    let spacing = "samples/issue7418/condense_letter_spacing_m6.hwpx";
    check(spacing, Edit::TextToTable, (0, 4), &[]);
    let mut doc = open("samples/continuation_reset/cont_reset_F20_L70_N0.hwp");
    make(&mut doc, Edit::TextToTable, &(0, 0, Vec::new())).unwrap();
    let before = hidden(&doc, true);
    doc.copy_selection_native(0, 10, 0, 13, 2).unwrap();
    doc.paste_internal_in_cell_native(0, 0, 2, 1, 0, 0).unwrap();
    assert_eq!(more(&before, &hidden(&doc, true)), 0);
}

/// A row with 142 px stayed on a landscape page that had space for 6 px.
#[test]
fn a_row_at_the_end_of_a_landscape_page() {
    check_below_empty_lines("samples/hwpctl_ParameterSetID_Item_v1.2.hwp", 14);
}

/// The page count left out the line spacing between the paragraphs of a column, and the pages did not.
#[test]
fn lines_at_the_end_of_a_column() {
    check_below_empty_lines("samples/3-09월_교육_통합_2022.hwp", 14);
    check_below_empty_lines("samples/3-11월_실전_통합_2022.hwp", 14);
}

/// The saved end of a page kept a long paragraph whole, also when it started 170 px lower than in the file.
#[test]
fn a_long_paragraph_that_ends_a_saved_page() {
    check_below_empty_lines("samples/para-001.hwp", 14);
}

/// A table in front of the text went to the next page only if its first row had space on this page.
#[test]
fn the_only_row_of_a_table_in_front_of_the_text() {
    let mut doc = open("samples/pr9349-cell-floats/grow-parent-padding0.hwpx");
    let before = hidden(&doc, true);
    doc.delete_table_row_native(0, 1, 0, 0).unwrap();
    doc.insert_text_in_cell_native(0, 1, 0, 1, 0, 0, &WORDS.repeat(12))
        .unwrap();
    assert_eq!(more(&before, &hidden(&doc, true)), 0);
}

/// The rest of a table in front of the text went on no page if the next page has a table at its top.
#[test]
fn the_rest_of_a_table_in_front_of_a_table_of_the_next_page() {
    let mut doc = open("samples/issue6969/synth_decoration_host_title.hwp");
    let before = hidden(&doc, true);
    doc.delete_table_row_native(0, 0, 2, 0).unwrap();
    doc.insert_text_in_cell_native(0, 0, 2, 0, 0, 0, &WORDS.repeat(5))
        .unwrap();
    doc.insert_text_native(0, 0, 0, &WORDS.repeat(12)).unwrap();
    assert_eq!(doc.page_count(), 2);
    assert_eq!(more(&before, &hidden(&doc, true)), 0);
}

const WORDS: &str = "가나다라마바사아자차카타파하 ";

/// The wide table got a line below the letter, and the object letter of HWP 3 got a third line. The table started there, below
/// the page.
#[test]
fn a_letter_before_a_wide_table_of_hwp_3() {
    let receipt = "samples/hwp3-table-cell-order.hwp";
    check(receipt, Edit::Letter, (0, 1), &[]);
    check(receipt, Edit::Words, (0, 1), &[]);
}

/// A new line in a cell makes the inline table higher. In a HWPX file, the layout trusted the saved height of its line, and the
/// table went below the page.
#[test]
fn an_inline_table_that_an_edit_makes_higher() {
    let mut doc = open("samples/issue7535/g3_05.hwpx");
    let before = hidden(&doc, true);
    let text = "Đề xuất dự án: Việt Nam, Nguyễn, ữ ợ ẵ";
    doc.insert_text_in_cell_by_path(0, 51, &[(0, 0, 0)], 0, text)
        .unwrap();
    let lost = more(&before, &hidden(&doc, true));
    assert_eq!(lost, 0, "{:?}", where_hidden(&doc));
}

/// Longer documents need too much time. `edits lost` also reads them.
const PAGES: u32 = 3;
const BYTES: u64 = 300_000;

/// A document, the things that nobody can see after the edits, and the things that are on no page after text to table.
/// FORK.md tells why.
const KNOWN: &str = "tests/fixtures/text_stays_on_the_pages.tsv";

fn documents(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            documents(&path, found);
        } else if matches!(path.extension(), Some(kind) if kind == "hwp" || kind == "hwpx")
            && path.metadata().unwrap().len() < BYTES
        {
            found.push(path);
        }
    }
}

/// The edits that each person makes, one after the other in one document.
const EDITS: [(Edit, usize); 8] = [
    (Edit::Letter, 3),
    (Edit::CellLetter, 3),
    (Edit::NestedLetter, 1),
    (Edit::Words, 2),
    (Edit::CellReturn, 2),
    (Edit::Return, 2),
    (Edit::Join, 1),
    (Edit::DeleteParagraph, 1),
];

fn part(number: usize) {
    let mut found = Vec::new();
    documents(Path::new("samples"), &mut found);
    let known: BTreeMap<String, [i64; 2]> = std::fs::read_to_string(KNOWN)
        .unwrap()
        .lines()
        .map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            let number = |at: usize| parts[at].parse().unwrap();
            (parts[0].into(), [number(1), number(2)])
        })
        .collect();
    let (mut rows, mut faults) = (String::new(), Vec::new());
    for path in parts::files_of_part(number, found, |path| path) {
        let Ok(mut doc) = DocumentCore::from_bytes(&std::fs::read(&path).unwrap()) else {
            continue;
        };
        if doc.page_count() > PAGES {
            continue;
        }
        let name = path.to_str().unwrap();
        let limit = known.get(name).copied().unwrap_or_default();
        let (seen, on_a_page) = (hidden(&doc, true), hidden(&doc, false));
        let mut made = Vec::new();
        let mut all = |doc: &mut DocumentCore, edit, count| {
            for place in places(doc.document(), edit, count) {
                if make(doc, edit, &place).is_some() {
                    made.push((edit, place));
                }
            }
        };
        for (edit, count) in EDITS {
            all(&mut doc, edit, count);
        }
        let edited = more(&seen, &hidden(&doc, true));
        let mut places = Vec::new();
        if edited > limit[0] {
            places = where_hidden(&doc);
        }
        // A table in a table can still hide text that is on the page. FORK.md has the cases.
        all(&mut doc, Edit::TextToTable, 1);
        let found = [edited, more(&on_a_page, &hidden(&doc, false))];
        if found[1] > limit[1] {
            places.extend(where_hidden(&doc));
            places.extend(elsewhere(&doc));
            places.push(format!("on no page: {:?}", hidden(&doc, false)));
        }
        if found != [0; 2] {
            rows += &format!("{name}\t{}\t{}\n", found[0], found[1]);
        }
        if found[0] > limit[0] || found[1] > limit[1] {
            faults.push(format!(
                "{name}: {found:?}, before {limit:?}, after {made:?}: {places:?}"
            ));
        } else if limit != [0; 2] && found == [0; 2] {
            faults.push(format!("{name}: repaired, take its row out of the list"));
        }
    }
    let folder = Path::new("output/text-stays-on-the-pages");
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join(format!("{number:02}.tsv")), rows).unwrap();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

tests_of_parts!(part);
