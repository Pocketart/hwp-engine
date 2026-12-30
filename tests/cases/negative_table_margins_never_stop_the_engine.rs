//! A table can have outer margins that are less than zero. New lines for such a table must not stop
//! the engine. The checks compare text, and pin no coordinate of a printed page.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::HashSet;

use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const LARGE: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";

/// The address of each drawn letter in the source. A repeated table header has the same addresses.
type Letters = HashSet<(usize, usize, String, usize)>;

fn letters(node: &RenderNode, out: &mut Letters) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if let (Some(section), Some(para), Some(start)) =
            (run.section_index, run.para_index, run.char_start)
        {
            let cell = format!("{:?}", run.cell_context);
            for (index, letter) in run.text.chars().enumerate() {
                if !letter.is_whitespace() {
                    out.insert((section, para, cell.clone(), start + index));
                }
            }
        }
    }
    for child in &node.children {
        letters(child, out);
    }
}

fn drawn_letters(doc: &DocumentCore) -> Letters {
    let mut out = Letters::new();
    for page in 0..doc.page_count() {
        letters(&doc.build_page_render_tree(page).unwrap().root, &mut out);
    }
    out
}

#[test]
fn new_page_settings_keep_the_text_of_a_document_with_negative_margins() {
    let bytes = std::fs::read(LARGE).unwrap();
    let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
    let before = drawn_letters(&doc);
    doc.set_page_def_native(0, r#"{"marginLeft":7000}"#)
        .unwrap();
    let narrow = drawn_letters(&doc);
    assert!(before.len() > 100_000);
    let lost: Vec<_> = before.difference(&narrow).take(5).collect();
    assert!(lost.is_empty(), "narrow page: {lost:?}");

    let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
    doc.set_column_def_native(0, 2, 0, true, 1000).unwrap();
    let columns = drawn_letters(&doc);
    let lost: Vec<_> = before.difference(&columns).collect();
    eprintln!(
        "{} of {}, {:?}",
        lost.len(),
        before.len(),
        &lost[..lost.len().min(20)]
    );
    assert!(lost.is_empty(), "two columns: {} letters", lost.len());
}

/// A table that is one letter of its line, without saved lines and with these margins.
fn small(margin: i16) -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc.create_table_ex_native(0, 0, 0, 2, 2, true, None, None)
        .unwrap();
    let host = |doc: &DocumentCore| {
        doc.document().sections[0]
            .paragraphs
            .iter()
            .position(|p| p.controls.iter().any(|c| matches!(c, Control::Table(_))))
            .unwrap()
    };
    let para = host(&doc);
    let control = doc.document().sections[0].paragraphs[para]
        .controls
        .iter()
        .position(|c| matches!(c, Control::Table(_)))
        .unwrap();
    doc.insert_text_in_cell_native(0, para, control, 0, 0, 0, "가나다")
        .unwrap();
    let mut model = doc.document().clone();
    let host = &mut model.sections[0].paragraphs[para];
    host.line_segs.clear();
    for control in &mut host.controls {
        if let Control::Table(table) = control {
            assert!(table.common.treat_as_char);
            table.common.margin.top = margin;
            table.common.margin.bottom = margin;
            table.outer_margin_top = margin;
            table.outer_margin_bottom = margin;
        }
    }
    doc.set_document(model);
    doc
}

#[test]
fn a_table_with_negative_margins_and_no_saved_lines_is_laid_out() {
    for margin in [-1, -300] {
        let doc = small(margin);
        assert_eq!(doc.page_count(), 1);
        assert_eq!(drawn_letters(&doc).len(), 3, "margin {margin}");
    }
}
