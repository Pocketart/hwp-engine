//! Undo and redo with a snapshot put back only the changed paragraphs, and make only these again.
//! The pages are those from before the edit and from after it.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    thread_body_paragraphs_composed, thread_paragraphs_normalized, thread_styles_resolved,
    thread_tables_measured,
};
use rhwp::error::HwpError;
use rhwp::model::control::Control;
use rhwp::DocumentCore;

/// The section and the paragraph for the edits. The last one with a cell of text in a table.
struct Place {
    section: usize,
    text: usize,
    table: Option<(usize, usize, usize)>,
}

fn open(path: &str) -> (DocumentCore, Place) {
    let doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&section| sections[section].paragraphs.len())
        .unwrap();
    let paragraphs = &sections[section].paragraphs;
    let text = (paragraphs.len() / 2..paragraphs.len())
        .find(|&p| paragraphs[p].controls.is_empty() && paragraphs[p].text.chars().count() > 4)
        .unwrap();
    let table = paragraphs.iter().enumerate().find_map(|(p, paragraph)| {
        let mut controls = paragraph.controls.iter().enumerate();
        controls.find_map(|(index, control)| {
            let Control::Table(table) = control else {
                return None;
            };
            let has_text = |text: &str| text.chars().count() > 2;
            let cell = (table.cells.iter()).position(|cell| has_text(&cell.paragraphs[0].text))?;
            Some((p, index, cell))
        })
    });
    let place = Place {
        section,
        text,
        table,
    };
    (doc, place)
}

type Edit = (
    &'static str,
    fn(&mut DocumentCore, &Place) -> Result<String, HwpError>,
);

const EDITS: [Edit; 7] = [
    ("a letter", |doc, at| {
        doc.insert_text_native(at.section, at.text, 2, "a")
    }),
    ("a Return", |doc, at| {
        doc.split_paragraph_native(at.section, at.text, 2, None)
    }),
    ("a paste", |doc, at| {
        let from = at.text / 2;
        doc.copy_selection_native(at.section, from, 0, from + 10, 0)?;
        doc.paste_internal_native(at.section, at.text, 2)
    }),
    ("a deleted range", |doc, at| {
        doc.delete_range_native(at.section, at.text, 2, at.text + 3, 0, None)
    }),
    ("a format", |doc, at| {
        doc.apply_char_format_native(at.section, at.text, 0, 3, r#"{"fontSize":2300}"#)
    }),
    ("a new table", |doc, at| {
        doc.create_table_native(at.section, at.text, 2, 3, 2)
    }),
    ("a letter in a cell", |doc, at| match at.table {
        Some((p, control, cell)) => {
            doc.insert_text_in_cell_native(at.section, p, control, cell, 0, 1, "a")
        }
        None => Ok(String::new()),
    }),
];

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.render_page_svg_native(page).unwrap())
        .collect()
}

/// The numbers of composed paragraphs, normalized paragraphs, measured tables and resolved styles.
fn restore(doc: &mut DocumentCore, id: u32) -> [u64; 4] {
    let work = || {
        [
            thread_body_paragraphs_composed(),
            thread_paragraphs_normalized(),
            thread_tables_measured(),
            thread_styles_resolved(),
        ]
    };
    let before = work();
    doc.restore_snapshot_native(id).unwrap();
    let after = work();
    std::array::from_fn(|index| after[index] - before[index])
}

/// The number in the caption of each table, one list for each paragraph.
fn numbers_of_tables(doc: &DocumentCore, section: usize) -> Vec<Vec<u16>> {
    let paragraphs = doc.document().sections[section].paragraphs.iter();
    let numbers = |controls: &[Control]| -> Vec<u16> {
        let captions = controls.iter().filter_map(|control| match control {
            Control::Table(table) => table.caption.as_ref(),
            _ => None,
        });
        let inside = captions.flat_map(|caption| &caption.paragraphs);
        (inside.flat_map(|paragraph| &paragraph.controls))
            .filter_map(|control| match control {
                Control::AutoNumber(number) => Some(number.assigned_number),
                _ => None,
            })
            .collect()
    };
    paragraphs.map(|p| numbers(&p.controls)).collect()
}

/// `window`: an edit normalizes only a part of the section.
fn check(path: &str, window: bool) {
    let (mut doc, place) = open(path);
    // The first table turns the rules for the saved layout off. The first letter gives the text
    // after it new positions.
    doc.create_table_native(place.section, place.text + 4, 0, 2, 2)
        .unwrap();
    doc.insert_text_native(place.section, place.text, 2, "a")
        .unwrap();
    let count = doc.document().sections[place.section].paragraphs.len() as u64;
    let before = doc.save_snapshot_native();
    // The layout keeps values in tables that it draws. They must not make an undo larger.
    let original = pages(&doc);
    let old_numbers = numbers_of_tables(&doc, place.section);
    for (name, edit) in EDITS {
        edit(&mut doc, &place).unwrap_or_else(|error| panic!("{path}, {name}: {error}"));
        let after = doc.save_snapshot_native();
        let edited = pages(&doc);
        // A caption with another number is another paragraph. A paste with tables gives them to all tables after it.
        let new_numbers = numbers_of_tables(&doc, place.section);
        let pairs = old_numbers.iter().rev().zip(new_numbers.iter().rev());
        let numbered = pairs.filter(|(old, new)| old != new).count() as u64;
        for round in 0..2 {
            let undo = restore(&mut doc, before);
            assert!(
                round == 1 || pages(&doc) == original,
                "{path}, {name}: undo"
            );
            let redo = restore(&mut doc, after);
            assert!(round == 1 || pages(&doc) == edited, "{path}, {name}: redo");
            let [composed, normalized, tables, styles] = undo;
            assert!(
                composed <= 5 + numbered,
                "{path}, {name}: undo composes {undo:?}"
            );
            assert!(
                redo[0] <= 15 + numbered,
                "{path}, {name}: redo composes {redo:?}"
            );
            assert_eq!(styles + redo[3], 0, "{path}, {name}: {undo:?}, {redo:?}");
            if window {
                let work = normalized <= count / 3 && tables <= 1 + numbered;
                assert!(round == 0 || work, "{path}, {name}: undo does {undo:?}");
            }
        }
        doc.restore_snapshot_native(before).unwrap();
        doc.discard_snapshot_native(after);
    }
}

#[test]
fn in_a_waste_plan_of_252_pages() {
    check("samples/issue10455/cheonan-waste-plan-full-252p.hwp", true);
}

#[test]
fn in_a_taxi_report_of_173_pages() {
    check("samples/issue10486/cheongju-taxi-report-173p.hwp", true);
}

/// The saved lines of this document do not start again on each page, so an edit normalizes all.
#[test]
fn in_a_document_without_saved_page_starts() {
    check("samples/76076_regulatory_analysis.hwp", false);
}

#[test]
fn in_shorter_documents() {
    check("samples/k-water-rfp-2024.hwp", true);
    check("samples/exam_kor.hwp", true);
}

/// The format keeps the rules for the saved layout, the paste turns them off, and the undo turns them on again. Each of
/// these rule sets has its own measurements of the tables.
#[test]
fn a_paste_after_a_format_measures_the_tables_one_time() {
    let path = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
    let (mut doc, at) = open(path);
    let (section, text) = (at.section, at.text);
    let underline = r#"{"underline":true,"underlineType":"Bottom"}"#;
    doc.apply_char_format_native(section, text, 0, 2, underline)
        .unwrap();
    let from = doc.document().sections[section].paragraphs.len() / 4;
    doc.copy_selection_native(section, from, 0, from + 20, 1)
        .unwrap();
    let before = doc.save_snapshot_native();
    let mut measured = Vec::new();
    for _ in 0..2 {
        for undo in [false, true] {
            let start = thread_tables_measured();
            if undo {
                doc.restore_snapshot_native(before).unwrap();
            } else {
                doc.paste_internal_native(section, text, 2).unwrap();
                assert!(doc.document().sections[section].layout_edited());
            }
            measured.push(thread_tables_measured() - start);
        }
    }
    assert!(!doc.document().sections[section].layout_edited());
    let [first, undo, second, undo_too] = measured[..] else {
        unreachable!()
    };
    assert!(first > 100, "{measured:?}");
    assert!(undo + second + undo_too < 10, "{measured:?}");
}
