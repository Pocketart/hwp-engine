//! A paste shows a long table of another document or of another program on as many pages as it needs.
//!
//! The editor gives the clipboard HTML, and a paste into another document reads it. CSS has no words for the place of a table.
//! So each table became a letter of a line. Such a table does not divide, and no page showed its rows below the paper.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{hidden, more};
use nothing_lost::{lost_letters, open, proof, stays_visible, Pages};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::{Table, TablePageBreak};
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

fn table(doc: &HwpDocument, para: usize) -> &Table {
    let controls = &doc.document().sections[0].paragraphs[para].controls;
    let mut tables = controls.iter().filter_map(|control| match control {
        Control::Table(table) => Some(&**table),
        _ => None,
    });
    tables.next().unwrap()
}

/// All that says where a table is, and if it divides at the end of a page.
fn place(table: &Table) -> String {
    let common = &table.common;
    format!(
        "{} {:?} {:?} {:?} {:?} {:?} {} {} {} {} {:?} {:?}",
        common.treat_as_char,
        common.text_wrap,
        common.vert_rel_to,
        common.vert_align,
        common.horz_rel_to,
        common.horz_align,
        common.vertical_offset,
        common.horizontal_offset,
        common.flow_with_text,
        common.allow_overlap,
        [
            table.outer_margin_left,
            table.outer_margin_right,
            table.outer_margin_top,
            table.outer_margin_bottom
        ],
        table.page_break,
    )
}

/// A report with tables of 3 pages, a report of a year, a list of examples, a rule of a city with text beside the table, and
/// a table in a line.
const TABLES: [(&str, usize); 6] = [
    ("samples/stress/CottonCandy-025.hwp", 43),
    ("samples/stress/CottonCandy-025.hwpx", 48),
    (
        "samples/2025년 기부·답례품 실적 지자체 보고서_양식.hwpx",
        226,
    ),
    ("samples/issue6035/2804253_cosmetics_gmp_checklist.hwpx", 13),
    (
        "samples/issue6854/22037757-chuncheon-personnel-rule-annex13.hwpx",
        4,
    ),
    ("samples/stress/CottonCandy-025.hwp", 59),
];

/// After a save and a new opening, this table needs one page more. FORK.md has a row for such documents.
const ONE_PAGE_MORE: &str = "22037757-chuncheon-personnel-rule-annex13.hwpx";

/// A press release, an announcement of an office, a plan for a year and a report with references.
const TEXTS: [&str; 4] = [
    "samples/20250130-hongbo.hwp",
    "samples/issue8864/36338125-bottom-fixed-table-margin.hwpx",
    "samples/2022년 국립국어원 업무계획.hwp",
    nothing_lost::RICH,
];

/// A paragraph with text and without an object. The paste goes to its end.
fn with_text(doc: &HwpDocument) -> usize {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let plain = |paragraph: &Paragraph| {
        paragraph.controls.is_empty() && paragraph.text.trim().chars().count() > 3
    };
    paragraphs.iter().position(plain).unwrap()
}

fn html_of(file: &str, para: usize) -> (HwpDocument, String) {
    let mut doc = open(file);
    let control = doc.document().sections[0].paragraphs[para]
        .controls
        .iter()
        .position(|control| matches!(control, Control::Table(_)))
        .unwrap();
    doc.copy_control_native(0, para, &[], control).unwrap();
    let html = doc.get_clipboard_html_native();
    (doc, html)
}

/// The paragraph of the new table.
fn paste(doc: &mut HwpDocument, html: &str) -> usize {
    let para = with_text(doc);
    paste_at(doc, para, html)
}

fn paste_at(doc: &mut HwpDocument, para: usize, html: &str) -> usize {
    // A paste can move the other tables to another paragraph, so their content tells which one is new.
    let tables = |doc: &HwpDocument| -> Vec<(usize, String)> {
        let paragraphs = doc.document().sections[0].paragraphs.iter().enumerate();
        let of_each = paragraphs.filter_map(|(number, paragraph)| {
            paragraph.controls.iter().find_map(|control| match control {
                Control::Table(table) => {
                    let cells = table.cells.iter().flat_map(|cell| &cell.paragraphs);
                    let text: String = cells.map(|one| one.text.as_str()).collect();
                    Some((number, format!("{} {text}", table.row_count)))
                }
                _ => None,
            })
        });
        of_each.collect()
    };
    let mut before = tables(doc);
    let end = doc.document().sections[0].paragraphs[para]
        .text
        .chars()
        .count();
    let done = doc.paste_html_native(0, para, end, html).unwrap();
    assert!(done.contains("\"ok\":true"), "{done}");
    let after = tables(doc);
    assert_eq!(after.len(), before.len() + 1);
    for (number, content) in after {
        match before.iter().position(|(_, old)| *old == content) {
            Some(old) => drop(before.remove(old)),
            None => return number,
        }
    }
    panic!("no new table")
}

#[test]
fn a_table_of_another_document_keeps_its_place_and_shows_all_rows() {
    for (number, (file, para)) in TABLES.into_iter().enumerate() {
        let (source, html) = html_of(file, para);
        let into = TEXTS[number % TEXTS.len()];
        let mut doc = open(into);
        let name = format!("{file} {para} into {into}");
        let same_place = |doc: &HwpDocument, new: usize| {
            let (found, wanted) = (place(table(doc, new)), place(table(&source, para)));
            assert_eq!(found, wanted, "{name}");
        };
        stays_visible(&name, &mut doc, |doc| {
            let new = paste(doc, &html);
            same_place(doc, new);
        });
        // At the end of the document, no saved page starts come after the table. So all pages must be the same.
        let mut doc = open(into);
        let name = format!("{name}, end");
        let at_the_end = |doc: &mut HwpDocument| {
            let last = doc.document().sections[0].paragraphs.len() - 1;
            let new = paste_at(doc, last, &html);
            same_place(doc, new);
        };
        if file.ends_with(ONE_PAGE_MORE) {
            stays_visible(&name, &mut doc, at_the_end);
        } else {
            proof(&name, &mut doc, Pages::Text, at_the_end);
        }
    }
}

/// The same, in a report of 252 pages.
#[test]
fn a_long_report_gets_a_long_table_of_another_report() {
    let (_, html) = html_of("samples/stress/CottonCandy-025.hwp", 43);
    let mut doc = open("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    let (before, pages) = (hidden(&doc, true), doc.page_count());
    paste(&mut doc, &html);
    assert_eq!(more(&before, &hidden(&doc, true)), 0);
    assert!(doc.page_count() > pages + 1);
}

/// A table of a browser, of Word or of a spreadsheet has no place for this engine. It gets that of a new table of the editor.
#[test]
fn a_long_table_of_another_program_shows_all_rows() {
    let row = |row: usize| {
        let cells =
            (0..4).map(|column| format!("<td>row {row} 칸 {column} ☎ {}.5%</td>", row * column));
        format!("<tr>{}</tr>", cells.collect::<String>())
    };
    let rows: String = (1..=130).map(row).collect();
    let html = format!("<table border=\"1\">{rows}</table>");
    for file in TEXTS {
        let mut doc = open(file);
        let pages = doc.page_count();
        stays_visible(&format!("another program into {file}"), &mut doc, |doc| {
            let new = paste(doc, &html);
            let table = table(doc, new);
            assert!(
                !table.common.treat_as_char && table.page_break == TablePageBreak::RowBreak,
                "{file}"
            );
        });
        assert!(doc.page_count() > pages + 1, "{file}: {pages}");
    }
}

/// The size of each visible letter of a table, and its fonts of Korean letters, Latin letters and signs.
fn formats(doc: &HwpDocument, table: &Table) -> Vec<String> {
    let info = &doc.document().doc_info;
    let mut all = Vec::new();
    for paragraph in table.cells.iter().flat_map(|cell| &cell.paragraphs) {
        for (place, letter) in paragraph.text.chars().enumerate() {
            if letter.is_whitespace() || letter.is_control() {
                continue;
            }
            let shape = &info.char_shapes[paragraph.char_shape_id_at(place).unwrap() as usize];
            let font = |slot: usize| &info.font_faces[slot][usize::from(shape.font_ids[slot])].name;
            let (korean, latin, signs) = (font(0), font(1), font(5));
            all.push(format!(
                "{letter} {} {korean} {latin} {signs}",
                shape.base_size
            ));
        }
    }
    all
}

/// The font of Korean letters was also that of the Latin letters, and a size of 8.15 points was 8.2.
#[test]
fn a_table_of_another_document_keeps_its_fonts_and_sizes() {
    for (number, (file, para)) in TABLES.into_iter().enumerate() {
        let (source, html) = html_of(file, para);
        let into = TEXTS[number % TEXTS.len()];
        let mut doc = open(into);
        let new = paste(&mut doc, &html);
        let (before, after) = (
            formats(&source, table(&source, para)),
            formats(&doc, table(&doc, new)),
        );
        assert!(before.len() > 20, "{file}");
        for (before, after) in before.iter().zip(&after) {
            assert_eq!(after, before, "{file} {para} into {into}");
        }
        assert_eq!(after.len(), before.len(), "{file} {para}");
    }
}

/// In a HWPX document, a save wrote these margins as if they were two times as large.
#[test]
fn the_margins_of_a_pasted_paragraph_stay_after_a_save() {
    // The first pasted paragraph gets the format of the paragraph with the cursor, so the second one has the margins.
    let html = "<p>하나</p><p style=\"margin-left:12pt;margin-right:6pt;margin-top:4pt;margin-bottom:3pt\">가나다 Abc 123</p><p>셋</p>";
    for file in TEXTS {
        let mut doc = open(file);
        let para = with_text(&doc);
        let end = doc.document().sections[0].paragraphs[para]
            .text
            .chars()
            .count();
        doc.split_paragraph_native(0, para, end, None).unwrap();
        doc.paste_html_native(0, para + 1, 0, html).unwrap();
        let margins = |doc: &HwpDocument| {
            let shape = doc.document().sections[0].paragraphs[para + 2].para_shape_id;
            let shape = &doc.document().doc_info.para_shapes[usize::from(shape)];
            [
                shape.margin_left,
                shape.margin_right,
                shape.spacing_before,
                shape.spacing_after,
            ]
        };
        assert_eq!(margins(&doc), [2400, 1200, 800, 600], "{file}");
        for bytes in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
            let opened = HwpDocument::from_bytes(&bytes).unwrap();
            assert_eq!(margins(&opened), [2400, 1200, 800, 600], "{file}");
        }
    }
}
