//! A table over the text can continue on the next page. An edit in this part must be on the page at once.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;

/// The cell is on the second page.
const CELL: [(usize, usize, usize); 1] = [(0, 2, 0)];

fn open() -> DocumentCore {
    let path = "samples/pr9349-cell-floats/grow-inner-top0.hwpx";
    let doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(doc.page_count(), 2);
    doc
}

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.render_page_svg_native(page).unwrap())
        .collect()
}

/// The pages have the edit, and they are the pages of a full layout.
fn assert_shown(doc: &DocumentCore, before: &[String], edit: &str) {
    let mut full = DocumentCore::new_empty();
    full.set_document(doc.document().clone());
    let now = pages(doc);
    assert!(now[1] != before[1], "{edit}: the page does not show it");
    assert!(now == pages(&full), "{edit}: other pages in a full layout");
}

#[test]
fn a_letter_is_on_the_page() {
    let mut doc = open();
    for (index, letter) in ["가", "나", "다"].into_iter().enumerate() {
        let before = pages(&doc);
        doc.insert_text_in_cell_by_path(0, 1, &CELL, 1 + index, letter)
            .unwrap();
        assert_shown(&doc, &before, letter);
    }
}

#[test]
fn a_letter_in_the_cell_of_the_table_is_on_the_page() {
    let mut doc = open();
    for (index, letter) in ["가", "나", "다"].into_iter().enumerate() {
        let before = pages(&doc);
        doc.insert_text_in_cell_native(0, 1, 0, 2, 0, 1 + index, letter)
            .unwrap();
        assert_shown(&doc, &before, letter);
    }
}

#[test]
fn a_format_is_on_the_page() {
    let mut doc = open();
    for format in [
        r##"{"textColor":"#c00000"}"##,
        r##"{"shadeColor":"#ffff00"}"##,
        r#"{"strikethrough":true}"#,
    ] {
        let before = pages(&doc);
        doc.apply_char_format_in_cell_by_path(0, 1, &CELL, 1, 4, format)
            .unwrap();
        assert_shown(&doc, &before, format);
    }
}
