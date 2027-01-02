//! After an edit of body text, the pages on the screen are the pages of the saved file when it is
//! opened again. Relational: no page count of a document is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::table::Cell;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const FILES: [&str; 3] = [
    "samples/issue10187/pps_design_eval_guideline_comparison.hwp",
    "samples/issue8470/42565_입법예고문.hwp",
    "samples/issue8686/cell_float_offset_space.hwp",
];

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn open_again(doc: &mut DocumentCore) -> DocumentCore {
    let saved = doc.export_hwp_with_adapter_snapshot().unwrap();
    DocumentCore::from_bytes(&saved).unwrap()
}

/// The first paragraph of the section with 3 letters or more and no object.
fn plain(doc: &DocumentCore, section: usize) -> Option<usize> {
    doc.document().sections[section]
        .paragraphs
        .iter()
        .position(|para| {
            let plain = |control: &Control| {
                matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
            };
            para.controls.iter().all(plain) && para.text.chars().count() >= 3
        })
}

fn text(node: &RenderNode, out: &mut Vec<(String, i64)>) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push((run.text.clone(), node.bbox.y.round() as i64));
    }
    for child in &node.children {
        text(child, out);
    }
}

fn pages(doc: &DocumentCore) -> Vec<Vec<(String, i64)>> {
    (0..doc.page_count())
        .map(|page| {
            let mut out = Vec::new();
            text(&doc.build_page_render_tree(page).unwrap().root, &mut out);
            out
        })
        .collect()
}

fn assert_same_pages(path: &str, edit: &str, screen: &DocumentCore, file: &DocumentCore) {
    assert_eq!(
        screen.page_count(),
        file.page_count(),
        "{path}: pages after {edit}, and pages of the saved file"
    );
    let different: Vec<usize> = pages(screen)
        .iter()
        .zip(&pages(file))
        .enumerate()
        .filter(|(_, (screen, file))| screen != file)
        .map(|(page, _)| page)
        .collect();
    assert!(
        different.is_empty(),
        "{path}: after {edit}, pages {different:?} are different in the saved file"
    );
}

#[test]
fn a_letter_gives_the_pages_of_the_saved_file() {
    for path in FILES {
        let mut doc = open(path);
        let opened = doc.page_count();
        let mut edits = 0;
        for section in 0..doc.document().sections.len() {
            if let Some(para) = plain(&doc, section) {
                doc.insert_text_native(section, para, 1, "가").unwrap();
                edits += 1;
            }
        }
        assert!(edits > 0, "{path}: no plain paragraph");
        let file = open_again(&mut doc);
        assert_same_pages(path, "a letter", &doc, &file);
        assert_eq!(doc.page_count(), opened, "{path}: one letter adds no page");
    }
}

#[test]
fn a_letter_a_return_and_a_join_give_the_first_pages_back() {
    for path in FILES {
        let mut doc = open(path);
        let before = pages(&doc);
        let section = 0;
        let Some(para) = plain(&doc, section) else {
            continue;
        };
        doc.insert_text_native(section, para, 1, "가").unwrap();
        doc.delete_text_native(section, para, 1, 1).unwrap();
        assert_eq!(pages(&doc).len(), before.len(), "{path}: a letter");
        doc.split_paragraph_native(section, para, 1, None).unwrap();
        doc.merge_paragraph_native(section, para + 1).unwrap();
        assert_eq!(pages(&doc).len(), before.len(), "{path}: a Return");
    }
}

/// The first paragraph has the picture of the cover in its text. Hancom's program also keeps the pages
/// after this letter. The saved file has the same pages when it is opened again.
#[test]
fn a_letter_beside_a_picture_in_the_text_keeps_the_pages() {
    let path = "samples/issue9233/high-school-transfer-plan-cover-band.hwp";
    let mut doc = open(path);
    let before = doc.page_count();
    doc.insert_text_native(0, 0, 0, "X").unwrap();
    assert_eq!(doc.page_count(), before);
    let again = open_again(&mut doc);
    assert_same_pages(path, "a letter beside a picture", &doc, &again);
}

/// An equation and a shape in the line are also letters. A letter beside one of them moved tables on other pages.
#[test]
fn a_letter_beside_an_equation_or_a_shape_in_the_line_keeps_the_other_pages() {
    for (path, para) in [
        ("samples/exam_math.hwp", 143),
        ("samples/exam_science.hwp", 67),
        ("samples/issue6797/156160455-social-pig-farm-income.hwp", 54),
    ] {
        let mut doc = open(path);
        let before = pages(&doc);
        doc.insert_text_native(0, para, 1, ".").unwrap();
        let after = pages(&doc);
        assert_eq!(after.len(), before.len(), "{path}");
        let other: Vec<usize> = (0..before.len())
            .filter(|&page| after[page] != before[page])
            .collect();
        assert_eq!(other.len(), 1, "{path}: other pages {other:?}");
        let again = open_again(&mut doc);
        assert_same_pages(path, "a letter beside an object", &doc, &again);
    }
}

/// The format moves the lines of the paragraphs after it, and one of them has an object.
#[test]
fn a_format_that_moves_lines_gives_the_pages_of_the_saved_file() {
    let path = "samples/exam_kor.hwp";
    for format in [r#"{"fontSize":700}"#, r#"{"fontSize":2000}"#] {
        let mut doc = open(path);
        for (section, para) in [(0, 60), (2, 55)] {
            doc.apply_char_format_native(section, para, 4, 7, format)
                .unwrap();
        }
        let file = open_again(&mut doc);
        assert_same_pages(path, format, &doc, &file);
    }
}

/// The first letter in a cell turns the rules for the saved layout off. The heights that the engine
/// measured with these rules were still in use for the other tables of the section.
#[test]
fn a_letter_in_a_cell_measures_the_section_again() {
    let path = "samples/issue9233/high-school-transfer-plan-cover-band.hwp";
    let mut doc = open(path);
    pages(&doc);
    let mut cells = Vec::new();
    for (para, paragraph) in doc.document().sections[0].paragraphs.iter().enumerate() {
        for (control, object) in paragraph.controls.iter().enumerate() {
            let Control::Table(table) = object else {
                continue;
            };
            let plain = |content: &Cell| {
                (content.paragraphs.iter())
                    .position(|inner| inner.controls.is_empty() && inner.text.chars().count() >= 2)
            };
            let text = (table.cells.iter().enumerate())
                .find_map(|(cell, content)| Some((para, control, cell, plain(content)?)));
            cells.extend(text);
        }
    }
    let (para, control, cell, inner) = cells[cells.len() / 2];
    doc.insert_text_in_cell_native(0, para, control, cell, inner, 1, "가")
        .unwrap();
    let mut again = DocumentCore::new_empty();
    again.set_document(doc.document().clone());
    assert_same_pages(path, "a letter in a cell", &doc, &again);
}
