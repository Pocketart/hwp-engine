//! An HWPX document has the same pages after a save without an edit.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::document::Document;

fn open(sample: &str) -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(sample);
    DocumentCore::from_bytes(&std::fs::read(path).expect("the sample is there")).expect("it opens")
}

fn reopen(core: &DocumentCore) -> DocumentCore {
    DocumentCore::from_bytes(&core.export_hwpx_native().unwrap()).unwrap()
}

fn reopen_as_hwp(core: &DocumentCore) -> DocumentCore {
    DocumentCore::from_bytes(&core.export_hwp_with_adapter().unwrap()).unwrap()
}

fn table_heights(document: &Document) -> Vec<u32> {
    let paragraphs = document.sections.iter().flat_map(|s| &s.paragraphs);
    paragraphs
        .flat_map(|para| &para.controls)
        .filter_map(|control| match control {
            Control::Table(table) => Some(table.common.height),
            _ => None,
        })
        .collect()
}

#[test]
fn lines_without_a_height_stay_in_the_file() {
    let source = open("samples/issue1891/80168_regulatory_analysis.hwpx");
    assert_eq!(source.page_count(), 156);
    assert_eq!(reopen(&source).page_count(), 156);
}

#[test]
fn the_margins_of_the_first_version_stay_in_an_hwp_file() {
    let source = open("samples/issue1891/80168_regulatory_analysis.hwpx");
    let hwp = reopen_as_hwp(&source);
    assert_eq!(hwp.page_count(), 156);
    assert_eq!(reopen(&hwp).page_count(), 156);
}

#[test]
fn a_table_that_got_its_lines_at_the_opening_keeps_its_height() {
    let source = open("samples/issue9026/press_release_orphan_hidden_end.hwpx");
    assert_eq!(source.page_count(), 8);
    assert_eq!(reopen_as_hwp(&source).page_count(), 8);
    let mut saved = reopen(&source);
    assert_eq!(saved.page_count(), 8);
    assert_eq!(
        table_heights(saved.document()),
        table_heights(source.document())
    );
    for _ in 0..2 {
        saved = reopen(&saved);
        assert_eq!(saved.page_count(), 8);
    }
}

#[test]
fn the_lines_of_the_first_version_keep_their_margins() {
    for (name, pages) in [
        ("insert_uniform_browser_export", 50),
        ("page4_row_insert_browser_export", 51),
        ("table_mixed_offset_browser_export", 52),
        ("table_mixed_offset_browser_export_fixed", 52),
    ] {
        let source = open(&format!("mydocs/pr/assets/pr_2095_issue1937_{name}.hwpx"));
        assert_eq!(source.page_count(), pages, "{name}");
        let saved = reopen(&source);
        assert_eq!(saved.page_count(), pages, "{name}");
        assert_eq!(reopen(&saved).page_count(), pages, "{name}, second save");
        let hwp = reopen_as_hwp(&source);
        assert_eq!(hwp.page_count(), pages, "{name}, HWP");
        assert_eq!(
            reopen_as_hwp(&hwp).page_count(),
            pages,
            "{name}, second HWP"
        );
        assert_eq!(reopen(&hwp).page_count(), pages, "{name}, HWP and HWPX");
    }
}
