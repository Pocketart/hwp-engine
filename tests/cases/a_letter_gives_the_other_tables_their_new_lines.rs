//! A letter in a cell can make the engine normalize the lines of a complete section, also those of
//! tables that the edit does not change. The layout then measures these tables again.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;

/// After the letter, two empty lines in the title table are one line. Its rows are thus lower.
#[test]
fn in_a_table_above() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("samples/issue7626/end-run-two-lines.hwpx");
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    // The first edit leaves the saved layout, and measures all.
    doc.insert_text_native(0, 0, 0, "a").unwrap();
    doc.insert_text_in_cell_native(0, 3, 0, 0, 0, 1, "a")
        .unwrap();

    let mut full = DocumentCore::new_empty();
    full.set_document(doc.document().clone());
    assert_eq!(doc.page_count(), full.page_count());
    for page in 0..doc.page_count() {
        assert_eq!(
            doc.get_page_control_layout_native(page).unwrap(),
            full.get_page_control_layout_native(page).unwrap(),
            "page {page}"
        );
    }
}
