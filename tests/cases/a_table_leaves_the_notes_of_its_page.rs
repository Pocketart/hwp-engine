//! An edit can move an inline table to the end of a page with footnotes. If the table has no space above the notes, it goes to
//! the next page. Before, it covered a note.
#![cfg(not(target_arch = "wasm32"))]

use nothing_lost::{lost_letters, open, stays_visible};
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// Paragraphs 13 to 15 of page 2 have footnotes. Paragraph 27 is a table in a line at the end of page 3.
const PRESS: &str = "samples/issue6797/156160455-social-pig-farm-income.hwp";

/// The top of the notes, and the bottom of each table of the page.
fn places(node: &RenderNode, notes: &mut f64, tables: &mut Vec<(Option<usize>, f64)>) {
    match &node.node_type {
        RenderNodeType::FootnoteArea if node.bbox.height > 0.0 => *notes = node.bbox.y,
        RenderNodeType::Table(table) => {
            tables.push((table.para_index, node.bbox.y + node.bbox.height));
        }
        _ => {}
    }
    for child in &node.children {
        places(child, notes, tables);
    }
}

/// The tables that go over the notes of their page.
fn on_notes(doc: &HwpDocument) -> Vec<String> {
    let mut found = Vec::new();
    for page in 0..doc.page_count() {
        let (mut notes, mut tables) = (f64::INFINITY, Vec::new());
        places(
            &doc.build_page_render_tree(page).unwrap().root,
            &mut notes,
            &mut tables,
        );
        for (para, bottom) in tables {
            if bottom > notes + 1.0 {
                found.push(format!(
                    "page {page}, table {para:?}: {bottom:.1} over {notes:.1}"
                ));
            }
        }
    }
    found
}

#[test]
fn a_table_does_not_cover_a_note() {
    let first = on_notes(&open(PRESS));
    assert!(first.is_empty(), "{first:?}");
    let mut wrong = Vec::new();
    for size in [1500, 1600, 1700, 1800, 2000, 2200, 2400] {
        for spacing in [160, 180, 200, 240, 300] {
            let mut doc = open(PRESS);
            for para in 13..=15 {
                let length = doc.document().sections[0].paragraphs[para]
                    .text
                    .chars()
                    .count();
                doc.apply_char_format_native(
                    0,
                    para,
                    0,
                    length,
                    &format!("{{\"fontSize\":{size}}}"),
                )
                .unwrap();
                let spacing =
                    format!("{{\"lineSpacing\":{spacing},\"lineSpacingType\":\"Percent\"}}");
                doc.apply_para_format_native(0, para, &spacing).unwrap();
            }
            let found = on_notes(&doc);
            if !found.is_empty() {
                wrong.push(format!(
                    "{size} {spacing}, {} pages: {found:?}",
                    doc.page_count()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_notes_and_the_table_stay_visible() {
    let mut doc = open(PRESS);
    stays_visible(PRESS, &mut doc, |doc| {
        for para in 13..=15 {
            let length = doc.document().sections[0].paragraphs[para]
                .text
                .chars()
                .count();
            doc.apply_char_format_native(0, para, 0, length, "{\"fontSize\":1800}")
                .unwrap();
        }
    });
    assert!(on_notes(&doc).is_empty());
}
