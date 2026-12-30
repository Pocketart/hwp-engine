//! The first format after a document is opened does no more work than the next one, and it moves no other text.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    thread_body_paragraphs_composed, thread_styles_resolved, thread_tables_measured, WorkCounters,
};
use rhwp::DocumentCore;

/// Makes three letters bold in the middle of the longest section.
fn first_bold(path: &str) -> (DocumentCore, [u64; 4]) {
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap();
    let paragraphs = &sections[section].paragraphs;
    let paragraph = (paragraphs.len() / 2..paragraphs.len())
        .find(|&index| {
            let paragraph = &paragraphs[index];
            paragraph.controls.is_empty() && paragraph.text.chars().count() > 12
        })
        .unwrap();
    let work = || {
        [
            thread_tables_measured(),
            thread_body_paragraphs_composed(),
            thread_styles_resolved(),
            WorkCounters::current().cell_unit_paragraphs,
        ]
    };
    let before = work();
    doc.apply_char_format_native(section, paragraph, 1, 4, r#"{"bold":true}"#)
        .unwrap();
    let after = work();
    (
        doc,
        std::array::from_fn(|index| after[index] - before[index]),
    )
}

#[test]
fn the_first_bold_word_measures_no_table_and_composes_one_paragraph() {
    for path in [
        "samples/issue10455/cheonan-waste-plan-full-252p.hwp",
        "samples/issue10486/cheongju-taxi-report-173p.hwp",
        "samples/k-water-rfp-2024.hwp",
    ] {
        let [tables, paragraphs, styles, cell_paragraphs] = first_bold(path).1;
        assert_eq!((tables, paragraphs, styles), (0, 1, 1), "{path}");
        assert!(cell_paragraphs <= 1, "{path}: {cell_paragraphs}");
    }
}

/// HWP for Mac 12.30.0 keeps 173 pages after a bold word in the middle of this document. Its PDF is different only on
/// the page of this word.
#[test]
fn the_first_bold_word_keeps_the_number_of_pages() {
    let (doc, _) = first_bold("samples/issue10486/cheongju-taxi-report-173p.hwp");
    assert_eq!(doc.page_count(), 173);
}
