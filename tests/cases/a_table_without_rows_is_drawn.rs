//! A damaged file can have cells in a table that says it has no rows or no columns. The engine
//! draws the rest of the document then, and does not stop.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;

/// A table of 2 × 2 cells between two lines of text. The table says that it has this size.
fn damaged(inline: bool, rows: u16, columns: u16) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.insert_text_native(0, 0, 0, "가나다").unwrap();
    doc.split_paragraph_native(0, 0, 3, None).unwrap();
    doc.split_paragraph_native(0, 1, 0, None).unwrap();
    doc.insert_text_native(0, 2, 0, "라마바").unwrap();
    doc.create_table_ex_native(0, 1, 0, 2, 2, inline, None, None)
        .unwrap();
    let mut document = doc.document().clone();
    let controls = document.sections[0].paragraphs.iter_mut();
    let table = controls
        .flat_map(|paragraph| &mut paragraph.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table),
            _ => None,
        })
        .unwrap();
    assert_eq!(table.cells.len(), 4);
    table.row_count = rows;
    table.col_count = columns;
    doc.set_document(document);
    doc
}

fn check(transparent_borders: bool) {
    for inline in [true, false] {
        for (rows, columns) in [(0, 2), (2, 0), (0, 0)] {
            let mut doc = damaged(inline, rows, columns);
            doc.set_show_transparent_borders(transparent_borders);
            let drawn: String = (0..doc.page_count())
                .map(|page| doc.render_page_svg_native(page).unwrap())
                .collect();
            for letter in "가나다라마바".chars() {
                let shown = drawn.contains(&format!(">{letter}<"));
                assert!(shown, "{letter}, inline {inline}, {rows} × {columns}");
            }
        }
    }
}

#[test]
fn a_table_that_says_it_has_no_rows_or_columns_does_not_stop_the_engine() {
    check(false);
}

/// The editor can show the borders that a print does not have. This is the same calculation in a second function.
#[test]
fn its_transparent_borders_do_not_stop_the_engine() {
    check(true);
}
