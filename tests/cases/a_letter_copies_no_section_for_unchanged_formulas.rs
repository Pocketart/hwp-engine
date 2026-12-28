//! Inline tables with a formula and inline text boxes can get another height when the lines of
//! their formulas are formatted. Only when one of them does are the paragraphs copied, not for
//! each letter that somebody types in a document that has such objects.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_section_copies_for_formulas;
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::DocumentCore;

/// A blank document with a paragraph of text before and after the one with the object.
fn document_with(insert: impl FnOnce(&mut DocumentCore)) -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc.insert_text_native(0, 0, 0, "가나다").unwrap();
    doc.split_paragraph_native(0, 0, 3, None).unwrap();
    doc.split_paragraph_native(0, 1, 0, None).unwrap();
    insert(&mut doc);
    doc
}

fn copies_for_a_letter(doc: &mut DocumentCore) -> u64 {
    let last = doc.document().sections[0].paragraphs.len() - 1;
    let before = thread_section_copies_for_formulas();
    doc.insert_text_native(0, last, 0, "라").unwrap();
    thread_section_copies_for_formulas() - before
}

fn paragraph_with_formula() -> Paragraph {
    let doc = document_with(|doc| {
        doc.insert_equation_native(0, 1, 0, "a over b", 1000, 0)
            .unwrap();
    });
    let paragraphs = &doc.document().sections[0].paragraphs;
    let is_formula = |control: &Control| matches!(control, Control::Equation(_));
    paragraphs
        .iter()
        .find(|paragraph| paragraph.controls.iter().any(is_formula))
        .unwrap()
        .clone()
}

fn first_table(document: &mut Document) -> &mut rhwp::model::table::Table {
    let paragraphs = &mut document.sections[0].paragraphs;
    let mut controls = paragraphs.iter_mut().flat_map(|p| &mut p.controls);
    controls
        .find_map(|control| match control {
            Control::Table(table) => Some(table.as_mut()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_letter_beside_an_inline_table_with_a_formula_copies_nothing() {
    let mut doc = document_with(|doc| {
        doc.create_table_ex_native(0, 1, 0, 2, 2, true, None, None)
            .unwrap();
    });
    let mut document = doc.document().clone();
    let table = first_table(&mut document);
    assert!(table.common.treat_as_char);
    table.cells[1].paragraphs = vec![paragraph_with_formula()];
    doc.set_document(document);
    assert_eq!(copies_for_a_letter(&mut doc), 0);
}

#[test]
fn a_letter_beside_an_inline_text_box_copies_nothing() {
    let mut doc = document_with(|doc| {
        doc.create_shape_control_native(
            0,
            1,
            0,
            20000,
            5000,
            0,
            0,
            true,
            "Square",
            "textbox",
            false,
            false,
            &[],
        )
        .unwrap();
    });
    assert_eq!(copies_for_a_letter(&mut doc), 0);
}
