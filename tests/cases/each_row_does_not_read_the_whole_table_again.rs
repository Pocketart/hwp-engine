//! The saved frame of the first rows is a fact of the table. The layout asks for it in each row, and reads the table one time.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_opening_row_frames;
use rhwp::DocumentCore;

#[test]
fn a_document_with_long_tables_reads_each_table_a_few_times() {
    let bytes = std::fs::read("samples/76076_regulatory_analysis.hwp").unwrap();
    let before = thread_opening_row_frames();
    let doc = DocumentCore::from_bytes(&bytes).unwrap();
    let reads = thread_opening_row_frames() - before;
    assert!(doc.page_count() > 80);
    // Before the index of the rows kept it: 366.
    assert!(reads < 250, "{reads}");
}
