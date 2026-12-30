//! An edit that cannot move text keeps the saved layout. Relational: the place of each letter
//! after the edit is compared with the opened file, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const FILES: [&str; 4] = [
    "samples/issue10486/cheongju-taxi-report-173p.hwp",
    "samples/issue10455/cheonan-waste-plan-full-252p.hwp",
    "samples/k-water-rfp-2024.hwp",
    "samples/exam_kor.hwp",
];
const PAINT: [&str; 4] = [
    r##"{"textColor":"#ff0000"}"##,
    r#"{"underline":true}"#,
    r#"{"strikethrough":true}"#,
    r##"{"shadeColor":"#88ff88"}"##,
];

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// A new format divides a run of letters, so each letter is noted with the end of its run.
fn letters(node: &RenderNode, section: Option<usize>, out: &mut Vec<(char, i64, i64)>) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if section.is_some() && run.section_index != section {
            return;
        }
        let y = ((node.bbox.y + run.baseline) * 100.0).round() as i64;
        let x = (node.bbox.x * 100.0).round() as i64;
        for (index, letter) in run.text.chars().enumerate() {
            out.push((letter, y, if index == 0 { x } else { i64::MIN }));
        }
    }
    for child in &node.children {
        letters(child, section, out);
    }
}

/// The letters of each page with their lines, and the places where runs start.
fn places(doc: &DocumentCore) -> Vec<Vec<(char, i64, i64)>> {
    places_of(doc, None)
}

/// The same, only for the text of one section.
fn places_of(doc: &DocumentCore, section: Option<usize>) -> Vec<Vec<(char, i64, i64)>> {
    (0..doc.page_count())
        .map(|page| {
            let mut out = Vec::new();
            letters(
                &doc.build_page_render_tree(page).unwrap().root,
                section,
                &mut out,
            );
            out
        })
        .collect()
}

fn moved(before: &[Vec<(char, i64, i64)>], after: &[Vec<(char, i64, i64)>]) -> Vec<usize> {
    (0..before.len().max(after.len()))
        .filter(|&page| {
            let (Some(a), Some(b)) = (before.get(page), after.get(page)) else {
                return true;
            };
            a.len() != b.len()
                || a.iter().zip(b).any(|(a, b)| {
                    a.0 != b.0
                        || (a.1 - b.1).abs() > 1
                        || (a.2 != i64::MIN && b.2 != i64::MIN && (a.2 - b.2).abs() > 1)
                })
        })
        .collect()
}

/// A body paragraph with 8 letters, near the middle of the section.
fn middle(doc: &DocumentCore, section: usize) -> usize {
    middle_with(doc, section, 8).unwrap()
}

/// The same for a different number of letters.
fn middle_with(doc: &DocumentCore, section: usize, letters: usize) -> Option<usize> {
    let paragraphs = &doc.document().sections[section].paragraphs;
    (paragraphs.len() / 2..paragraphs.len())
        .chain(0..paragraphs.len() / 2)
        .find(|&para| paragraphs[para].text.chars().count() >= letters)
}

/// The longest section.
fn body(doc: &DocumentCore) -> usize {
    let sections = &doc.document().sections;
    (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap()
}

#[test]
fn paint_formats_keep_every_letter_in_its_place() {
    for path in FILES {
        let mut doc = open(path);
        let before = places(&doc);
        let section = body(&doc);
        let para = middle(&doc, section);
        for format in PAINT {
            doc.apply_char_format_native(section, para, 0, 8, format)
                .unwrap();
            assert!(doc.document().sections[section].raw_stream.is_none());
            let moved = moved(&before, &places(&doc));
            assert!(
                moved.is_empty(),
                "{path} {format}: moved on pages {moved:?}"
            );
        }
        // The file that is saved has the edit and opens again.
        let saved = doc.export_hwp_with_adapter_snapshot().unwrap();
        let again = DocumentCore::from_bytes(&saved).unwrap();
        let shape = |doc: &DocumentCore| {
            let id = doc.document().sections[section].paragraphs[para]
                .char_shape_id_at(3)
                .unwrap();
            let shape = &doc.document().doc_info.char_shapes[id as usize];
            (shape.text_color, shape.strikethrough, shape.shade_color)
        };
        assert_eq!(shape(&doc), shape(&again), "{path}");
        assert_eq!(again.page_count() as usize, before.len(), "{path}");
    }
}

#[test]
fn a_paint_format_in_a_cell_and_its_undo_keep_every_letter_in_its_place() {
    let mut doc = open(FILES[0]);
    let before = places(&doc);
    let (section, para, control, cell) = doc
        .document()
        .sections
        .iter()
        .enumerate()
        .find_map(|(section, content)| {
            content.paragraphs.iter().enumerate().find_map(|(para, p)| {
                p.controls.iter().enumerate().find_map(|(index, control)| {
                    let Control::Table(table) = control else {
                        return None;
                    };
                    let cell = table
                        .cells
                        .iter()
                        .position(|cell| cell.paragraphs[0].text.chars().count() >= 4)?;
                    Some((section, para, index, cell))
                })
            })
        })
        .unwrap();
    let id = |doc: &DocumentCore| {
        let Control::Table(table) =
            &doc.document().sections[section].paragraphs[para].controls[control]
        else {
            unreachable!()
        };
        table.cells[cell].paragraphs[0].char_shape_id_at(0).unwrap()
    };
    let old = id(&doc);
    doc.apply_char_format_in_cell_native(section, para, control, cell, 0, 0, 1, PAINT[0])
        .unwrap();
    assert_ne!(id(&doc), old);
    let after = moved(&before, &places(&doc));
    assert!(after.is_empty(), "moved on pages {after:?}");
    doc.set_char_shape_id_in_cell_native(section, para, control, cell, 0, 0, 1, old)
        .unwrap();
    let after = moved(&before, &places(&doc));
    assert!(after.is_empty(), "undo: moved on pages {after:?}");
}

/// The body of the pages of this section. Headers can come from another section.
fn pages_with(doc: &DocumentCore, section: usize) -> Vec<Vec<(char, i64, i64)>> {
    fn body(node: &RenderNode, section: usize, out: &mut Vec<(char, i64, i64)>) {
        match node.node_type {
            RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage => {}
            RenderNodeType::Body { .. } => letters(node, Some(section), out),
            _ => {
                for child in &node.children {
                    body(child, section, out);
                }
            }
        }
    }
    (0..doc.page_count())
        .map(|page| {
            let mut out = Vec::new();
            let tree = doc.build_page_render_tree(page).unwrap();
            body(&tree.root, section, &mut out);
            out
        })
        .filter(|page| !page.is_empty())
        .collect()
}

#[test]
fn a_letter_in_one_section_keeps_the_pages_of_the_others() {
    for path in [FILES[0], FILES[3]] {
        let opened = open(path);
        let sections = opened.document().sections.len();
        assert!(sections > 1);
        let mut edits = 0;
        for edited in 0..sections {
            let mut doc = open(path);
            let Some(para) = middle_with(&doc, edited, 2) else {
                continue;
            };
            edits += 1;
            doc.insert_text_native(edited, para, 1, "가").unwrap();
            for section in (0..sections).filter(|&section| section != edited) {
                let moved = moved(&pages_with(&opened, section), &pages_with(&doc, section));
                assert!(
                    moved.is_empty(),
                    "{path}, edit in section {edited}: moved in section {section} on {moved:?}"
                );
            }
        }
        assert!(edits > 0, "{path}");
    }
}

#[test]
fn a_letter_after_a_color_change_is_laid_out_as_an_edit() {
    let mut painted = open(FILES[2]);
    let mut plain = open(FILES[2]);
    let section = body(&plain);
    let para = middle(&plain, section);
    painted
        .apply_char_format_native(section, para, 0, 8, PAINT[0])
        .unwrap();
    for doc in [&mut painted, &mut plain] {
        doc.insert_text_native(section, para, 1, "가나다라마바사 ")
            .unwrap();
    }
    let moved = moved(&places(&plain), &places(&painted));
    assert!(moved.is_empty(), "moved on pages {moved:?}");
}
