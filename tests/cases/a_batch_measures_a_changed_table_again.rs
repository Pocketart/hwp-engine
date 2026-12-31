//! A batch changes the rows of a table, and then splits a paragraph. The table has its new height after the batch.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;

const SAMPLE: &str = "samples/hwpx/korean-public-institutions/nias-hanwoo-evaluation-2026.hwpx";

#[test]
fn a_paragraph_after_a_row_in_one_batch() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLE);
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    // The first edit leaves the saved layout, and measures all.
    doc.insert_table_row_native(0, 27, 0, 0, true).unwrap();

    doc.begin_batch_native().unwrap();
    doc.insert_table_row_native(0, 27, 0, 0, true).unwrap();
    doc.split_paragraph_native(0, 7, 3, None).unwrap();
    doc.end_batch_native().unwrap();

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
