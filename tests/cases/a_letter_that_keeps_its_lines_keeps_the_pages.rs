//! A letter that keeps the place and the size of all lines of its paragraph needs no new page layout.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    mixed_nested_units_scanned, thread_paragraphs_normalized, thread_styles_resolved,
    thread_tables_measured, WorkCounters,
};
use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;
use std::mem::{discriminant, Discriminant};

const WASTE: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
const TAXI: &str = "samples/issue10486/cheongju-taxi-report-173p.hwp";
const GIANT_CELL: &str = "samples/issue1949_giant_cell_nested_tables_perf.hwp";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Paragraphs that the page layout places, paragraphs that it copies, tables that it measures and sets of styles.
fn work(edit: impl FnOnce()) -> [u64; 4] {
    let now = || {
        [
            WorkCounters::current().typeset_paragraphs,
            thread_paragraphs_normalized(),
            thread_tables_measured(),
            thread_styles_resolved(),
        ]
    };
    let before = now();
    edit();
    let after = now();
    std::array::from_fn(|index| after[index] - before[index])
}

/// Each box of a page, and each text.
fn boxes(node: &RenderNode, out: &mut Vec<(Discriminant<RenderNodeType>, [f64; 4], String)>) {
    let b = &node.bbox;
    let text = match &node.node_type {
        RenderNodeType::TextRun(run) => run.text.clone(),
        _ => String::new(),
    };
    out.push((
        discriminant(&node.node_type),
        [b.x, b.y, b.width, b.height],
        text,
    ));
    for child in &node.children {
        boxes(child, out);
    }
}

fn assert_pages_of_a_full_layout(doc: &DocumentCore, name: &str) {
    let mut full = DocumentCore::new_empty();
    full.set_document(doc.document().clone());
    assert_eq!(doc.page_count(), full.page_count(), "{name}");
    for page in 0..doc.page_count() {
        let [new, all] = [doc, &full].map(|doc| {
            let mut out = Vec::new();
            boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
            out
        });
        assert!(new == all, "{name}: page {}", page + 1);
    }
}

/// A paragraph of plain text with this number of lines, near the middle of the longest section. Its last line has
/// space, and it does not start a page in the saved file.
fn body_place(doc: &DocumentCore, lines: usize) -> (usize, usize) {
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap();
    let paragraphs = &sections[section].paragraphs;
    let paragraph = (paragraphs.len() / 2..paragraphs.len())
        .find(|&index| {
            let paragraph = &paragraphs[index];
            let length = paragraph.text.chars().count() as u32;
            paragraph.controls.is_empty()
                && paragraph.line_segs.len() == lines
                && paragraph.line_segs[0].vertical_pos != 0
                && length > 12
                && length - paragraph.line_segs[lines - 1].text_start < 20
        })
        .unwrap();
    (section, paragraph)
}

fn letters_in_the_text(path: &str) {
    for lines in [1, 2] {
        let mut doc = open(path);
        let (section, paragraph) = body_place(&doc, lines);
        let end = |doc: &DocumentCore| {
            (doc.document().sections[section].paragraphs[paragraph].text)
                .chars()
                .count()
        };
        // The first edit after a document is opened makes the lines of the paragraph again.
        let at = end(&doc);
        doc.insert_text_native(section, paragraph, at, "가")
            .unwrap();
        let name = format!("{path}: {lines} lines");
        let at = end(&doc);
        let local = work(|| {
            doc.replace_body_text_local_native(section, paragraph, at, 0, "나")
                .unwrap();
            doc.flush_deferred_pagination();
        });
        assert_eq!(local, [0; 4], "{name}: a letter in the editor");
        let letter = work(|| {
            doc.insert_text_native(section, paragraph, at, "다")
                .unwrap();
        });
        assert_eq!(letter, [0; 4], "{name}: a letter");
        let erase = work(|| {
            doc.delete_text_native(section, paragraph, at, 1).unwrap();
        });
        assert_eq!(erase, [0; 4], "{name}: a removed letter");
        assert_pages_of_a_full_layout(&doc, &name);
    }
}

#[test]
fn a_letter_in_the_text_of_a_long_plan_makes_no_page_layout() {
    letters_in_the_text(WASTE);
}

#[test]
fn a_letter_in_the_text_of_a_long_report_makes_no_page_layout() {
    letters_in_the_text(TAXI);
}

/// Section, paragraph, control and cell of a cell with short text, near the middle of the document.
fn cell_place(doc: &DocumentCore) -> (usize, usize, usize, usize) {
    let mut places = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, paragraph) in section.paragraphs.iter().enumerate() {
            for (c, control) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = control else {
                    continue;
                };
                for (i, cell) in table.cells.iter().enumerate() {
                    let text = &cell.paragraphs[0];
                    let length = text.text.chars().count();
                    if text.controls.is_empty()
                        && text.line_segs.len() == 1
                        && (2..6).contains(&length)
                    {
                        places.push((s, p, c, i));
                    }
                }
            }
        }
    }
    places[places.len() / 2]
}

fn letters_in_a_cell(path: &str) {
    let mut doc = open(path);
    let (s, p, c, i) = cell_place(&doc);
    // The first edits after a document is opened change the rules for its saved lines.
    for letter in ["가", "나"] {
        doc.insert_text_in_cell_native(s, p, c, i, 0, 1, letter)
            .unwrap();
    }
    let scanned = mixed_nested_units_scanned();
    let local = work(|| {
        doc.insert_text_in_cell_native_deferred_pagination(s, p, c, i, 0, 1, " ")
            .unwrap();
        doc.flush_deferred_pagination();
    });
    assert_eq!(local, [0; 4], "{path}: a letter in the editor");
    let letter = work(|| {
        doc.insert_text_in_cell_native(s, p, c, i, 0, 1, ".")
            .unwrap();
    });
    assert_eq!(letter, [0; 4], "{path}: a letter");
    let erase = work(|| {
        doc.delete_text_in_cell_native(s, p, c, i, 0, 1, 1).unwrap();
    });
    assert_eq!(erase, [0; 4], "{path}: a removed letter");
    assert_eq!(mixed_nested_units_scanned(), scanned, "{path}");
    assert_pages_of_a_full_layout(&doc, path);
}

#[test]
fn a_letter_in_a_cell_of_a_long_plan_makes_no_page_layout() {
    letters_in_a_cell(WASTE);
}

#[test]
fn a_letter_in_a_cell_of_a_long_report_makes_no_page_layout() {
    letters_in_a_cell(TAXI);
}

#[test]
fn a_letter_in_a_giant_cell_makes_no_page_layout() {
    letters_in_a_cell(GIANT_CELL);
}

#[test]
fn a_letter_that_starts_a_new_line_moves_the_text_after_it() {
    let mut doc = open(TAXI);
    let (section, paragraph) = body_place(&doc, 1);
    let lines = |doc: &DocumentCore| {
        doc.document().sections[section].paragraphs[paragraph]
            .line_segs
            .len()
    };
    let mut placed = 0;
    while lines(&doc) == 1 {
        let [typeset, ..] = work(|| {
            doc.replace_body_text_local_native(section, paragraph, 2, 0, "가")
                .unwrap();
            doc.flush_deferred_pagination();
        });
        placed = typeset;
    }
    assert!(placed > 0);
    assert_pages_of_a_full_layout(&doc, TAXI);
}

#[test]
fn a_letter_beside_an_object_in_the_right_column_gives_three_pages() {
    let path = "samples/issue10166/square_ole_right_lane.hwp";
    let mut doc = open(path);
    assert_eq!(doc.page_count(), 2);
    for letter in ["가", "나"] {
        doc.insert_text_native(0, 32, 2, letter).unwrap();
        assert_eq!(doc.page_count(), 3);
        assert_pages_of_a_full_layout(&doc, path);
    }
}
