//! Random edits of all types with fixed seeds: text, formats, tables, pictures, a paste, undo, and batches of them.
//! After the edits, each page is the same as after a full layout of the same document.
#![cfg(not(target_arch = "wasm32"))]

use random_edits::{full, is_same, page, Editor, Kind, ALL};
use rhwp::DocumentCore;

#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

fn check(path: &str, seeds: std::ops::Range<u64>, steps: usize, kinds: &[Kind]) {
    for seed in seeds {
        let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let mut editor = Editor::new(0x5eed_2026 + 7919 * seed);
        let mut history = Vec::new();
        for step in 1..=steps {
            history.push(editor.edit(&mut doc, kinds));
            // A fault can also need more than one edit.
            if step % 3 != 0 {
                continue;
            }
            let all = full(&doc);
            assert_eq!(doc.page_count(), all.page_count(), "{path}: {history:#?}");
            for number in 0..doc.page_count() {
                let same = is_same(&page(&doc, number), &page(&all, number));
                assert!(same, "{path}: page {number} after {history:#?}");
            }
        }
    }
}

#[test]
fn in_text_with_two_columns() {
    check("samples/exam_kor.hwp", 0..4, 12, &ALL);
}

#[test]
fn in_a_report_with_tables_and_pictures() {
    check("samples/k-water-rfp-2024.hwp", 2..5, 12, &ALL);
}

#[test]
fn in_forms_with_tables_in_cells() {
    check("samples/issue6442/access_pass_form.hwp", 0..8, 12, &ALL);
    check(
        "samples/issue6776/36367506-water-facility-approval.hwpx",
        0..8,
        12,
        &ALL,
    );
}

#[test]
fn near_footnotes() {
    check("samples/hwpx/footnote-01.hwpx", 2..12, 12, &ALL);
}
