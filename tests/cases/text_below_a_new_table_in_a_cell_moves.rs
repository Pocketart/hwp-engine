//! A paste into a cell can put an inline table or more lines above the text of this cell. The text moves down. Before, the
//! table lay on that text, and the saved file had the old places of it.
#![cfg(not(target_arch = "wasm32"))]

use nothing_lost::{lost_letters, open, stays_visible};
use rhwp::diagnostics::layout_anomaly::{scan_document, AnomalyOptions};
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// Documents with a cell of some paragraphs: a notice, a press release, a report of an office and a form.
const FILES: [&str; 4] = [
    "samples/public/24_K_수출스타500_모집공고문_27년_1228_(산업부).hwpx",
    "samples/issue3637/press_release_split_cell_nested_table.hwpx",
    "samples/issue9795/2024work.hwpx",
    "samples/public/11_별첨1_2027년_모두의_창업_프로젝트_멘토기관_증빙서류양식.hwp",
];

fn tables(paragraph: &Paragraph) -> impl Iterator<Item = (usize, &Table)> {
    let controls = paragraph.controls.iter().enumerate();
    controls.filter_map(|(number, control)| match control {
        Control::Table(table) => Some((number, &**table)),
        _ => None,
    })
}

/// A wide cell. The new table is narrower, so all its cells are visible in it.
const WIDTH: u32 = 40_000;

/// A wide cell with texts below a text without an object: its table, and the cell and the paragraph.
fn wide_cell(doc: &HwpDocument) -> (usize, (usize, usize, usize)) {
    for (root, paragraph) in doc.document().sections[0].paragraphs.iter().enumerate() {
        for (control, table) in tables(paragraph) {
            for (number, cell) in table.cells.iter().enumerate() {
                let text = |paragraph: &Paragraph| {
                    paragraph.controls.is_empty() && paragraph.text.trim().chars().count() > 5
                };
                let first = cell.paragraphs.iter().position(text);
                let Some(para) = first.filter(|_| cell.width > WIDTH) else {
                    continue;
                };
                let below = cell.paragraphs[para + 1..].iter();
                if below.filter(|one| text(one)).count() > 1 {
                    return (root, (control, number, para));
                }
            }
        }
    }
    panic!("no such cell")
}

/// The same with a new empty line above the text. The table goes into this line.
fn place(doc: &mut HwpDocument) -> (usize, (usize, usize, usize)) {
    let (root, path) = wide_cell(doc);
    doc.split_paragraph_in_cell_by_path(0, root, &[path], 0, None)
        .unwrap();
    (root, path)
}

fn text_on_text(doc: &HwpDocument) -> usize {
    let found = scan_document(doc, &AnomalyOptions::default()).unwrap();
    found.text_overlap_count()
}

/// The document in a HWPX file, as another program writes it.
fn reopened(mut content: Document) -> HwpDocument {
    for section in &mut content.sections {
        section.raw_stream = None;
    }
    let bytes = rhwp::serializer::hwpx::serialize_hwpx(&content).unwrap();
    HwpDocument::from_bytes(&bytes).unwrap()
}

/// Copies a table of two rows and three columns of the same document. The table is a letter of its line.
fn copy_a_table(doc: &mut HwpDocument) {
    let last = doc.document().sections[0].paragraphs.len() - 1;
    let length = doc.document().sections[0].paragraphs[last]
        .text
        .chars()
        .count();
    let widths = Some(&[WIDTH / 4; 3][..]);
    let made = doc.create_table_ex_native(0, last, length, 2, 3, true, widths, None);
    let place: serde_json::Value = serde_json::from_str(&made.unwrap()).unwrap();
    let para = place["paraIdx"].as_u64().unwrap() as usize;
    let control = place["controlIdx"].as_u64().unwrap() as usize;
    for cell in 0..6 {
        doc.insert_text_in_cell_native(0, para, control, cell, 0, 0, "1,234원 ☎ 값")
            .unwrap();
    }
    doc.copy_control_native(0, para, &[], control).unwrap();
}

#[test]
fn the_text_moves_down_below_a_pasted_table() {
    for file in FILES {
        let mut doc = open(file);
        copy_a_table(&mut doc);
        let (root, path) = place(&mut doc);
        let before = text_on_text(&doc);
        stays_visible(file, &mut doc, |doc| {
            doc.paste_internal_in_cell_by_path_native(0, root, &[path], 0)
                .unwrap();
        });
        assert!(text_on_text(&doc) <= before, "{file} {root} {path:?}");
    }
}

/// The saved file has the new places too. `HWP for Mac 12.30.0` moves the text of an older file when it opens it.
#[test]
fn a_file_with_old_places_opens_without_text_on_text() {
    for file in FILES {
        let mut doc = open(file);
        copy_a_table(&mut doc);
        let (root, (control, cell, para)) = place(&mut doc);
        let places = |doc: &HwpDocument| -> Vec<Vec<i32>> {
            let (_, table) = tables(&doc.document().sections[0].paragraphs[root])
                .find(|(number, _)| *number == control)
                .unwrap();
            let mut places = Vec::new();
            for paragraph in &table.cells[cell].paragraphs {
                let lines = paragraph.line_segs.iter();
                places.push(lines.map(|line| line.vertical_pos).collect());
            }
            places
        };
        let old = places(&doc);
        doc.paste_internal_in_cell_by_path_native(0, root, &[(control, cell, para)], 0)
            .unwrap();
        let new = places(&doc);
        let below = para + 1 + new.len() - old.len();
        assert!(new[below][0] > old[para + 1][0], "{file}");

        // The same file with the old places below the new table.
        let mut content = doc.document().clone();
        let Control::Table(table) = &mut content.sections[0].paragraphs[root].controls[control]
        else {
            unreachable!()
        };
        let paragraphs = &mut table.cells[cell].paragraphs;
        let line = &paragraphs[para].line_segs[0];
        let table_end = line.vertical_pos + line.line_height;
        let added = paragraphs.len() - old.len();
        for (number, lines) in old.iter().enumerate().skip(para + 1) {
            for (line, place) in paragraphs[number + added].line_segs.iter_mut().zip(lines) {
                line.vertical_pos = *place;
            }
        }
        let (opened, right) = (reopened(content), reopened(doc.document().clone()));
        assert!(text_on_text(&opened) <= text_on_text(&right), "{file}");
        // A text with a large space above it can be below the table already.
        let covered = old[para + 1][0] < table_end;
        let place = if covered {
            new[below][0]
        } else {
            old[para + 1][0]
        };
        assert!((places(&opened)[below][0] - place).abs() < 10, "{file}");
    }
}

/// Each line with a table in a cell gets a height that is too low, as if only the table became higher. Returns their number.
fn give_old_heights(table: &mut Table) -> usize {
    const MISSING: i32 = 2_500;
    let mut changed = 0;
    for cell in &mut table.cells {
        let mut moved = 0;
        for paragraph in &mut cell.paragraphs {
            for line in &mut paragraph.line_segs {
                line.vertical_pos -= moved;
            }
            let inline = matches!(&paragraph.controls[..], [Control::Table(table)] if table.common.treat_as_char);
            if let ([line], true) = (&mut paragraph.line_segs[..], inline) {
                if line.line_height > 2 * MISSING {
                    line.line_height -= MISSING;
                    line.text_height -= MISSING;
                    line.baseline_distance -= MISSING;
                    moved += MISSING;
                    changed += 1;
                }
            }
        }
    }
    changed
}

fn heights_in_cells(doc: &HwpDocument) -> Vec<i32> {
    let paragraphs = doc.document().sections[0].paragraphs.iter();
    let cells =
        paragraphs.flat_map(|paragraph| tables(paragraph).flat_map(|(_, table)| &table.cells));
    let lines = cells.flat_map(|cell| {
        cell.paragraphs
            .iter()
            .flat_map(|paragraph| &paragraph.line_segs)
    });
    lines.map(|line| line.line_height).collect()
}

/// An editor can make a table in a cell higher and leave the old height of its line in the file. Then the text below it was on
/// its last rows.
#[test]
fn a_line_with_an_old_height_gets_the_height_of_its_table() {
    for file in [
        "samples/public/11_별첨1_2027년_모두의_창업_프로젝트_멘토기관_증빙서류양식.hwp",
        "samples/hwpx/korean-public-institutions/chungbuk-childcare-schedule-2026.hwpx",
    ] {
        let doc = open(file);
        let mut content = doc.document().clone();
        let mut changed = 0;
        for section in &mut content.sections {
            for control in section
                .paragraphs
                .iter_mut()
                .flat_map(|paragraph| &mut paragraph.controls)
            {
                if let Control::Table(table) = control {
                    changed += give_old_heights(table);
                }
            }
        }
        assert!(changed > 0, "{file}");
        let opened = reopened(content);
        assert_eq!(heights_in_cells(&opened), heights_in_cells(&doc), "{file}");
        assert!(text_on_text(&opened) <= text_on_text(&doc), "{file}");
        assert_eq!(opened.page_count(), doc.page_count(), "{file}");
    }
}

/// `pdf/hancom-mac/work/write-cell-form.pdf` has 7 pages. Before, this form had 6, and 8 texts were on other text.
#[test]
fn a_form_with_an_old_height_has_the_pages_of_hancom() {
    for file in [
        "samples/work/write-cell-form.hwp",
        "samples/work/write-cell-form.hwpx",
    ] {
        let doc = open(file);
        assert_eq!(text_on_text(&doc), 0, "{file}");
        assert_eq!(doc.page_count(), 7, "{file}");
    }
}
