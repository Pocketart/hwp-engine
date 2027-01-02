//! A page finds its numbers and its endnotes without the pages before it, and the queries about a page share its tree.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    thread_numbers_counted, thread_page_tree_builds, thread_paragraphs_joined_with_endnotes,
};
use rhwp::DocumentCore;

const PLAN: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
const EXAM: &str = "samples/3-11월_실전_통합_2024-구분선위9미주사이8구분선아래7.hwp";
const GIANT_CELL: &str = "samples/issue1949_giant_cell_nested_tables_perf.hwp";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn page(doc: &DocumentCore, page: u32) -> String {
    format!("{:?}", doc.build_page_render_tree(page).unwrap().root)
}

#[test]
fn no_page_counts_the_numbers_of_the_pages_before_it() {
    let doc = open(PLAN);
    let before = thread_numbers_counted();
    for index in 0..doc.page_count() {
        doc.build_page_render_tree(index).unwrap();
    }
    assert_eq!(thread_numbers_counted(), before);
}

#[test]
fn the_numbers_of_a_page_do_not_need_the_pages_before_it() {
    for path in [PLAN, EXAM] {
        let (forward, backward) = (open(path), open(path));
        let pages: Vec<u32> = (0..forward.page_count()).step_by(9).collect();
        let mut from_the_end: Vec<String> = pages
            .iter()
            .rev()
            .map(|&index| page(&backward, index))
            .collect();
        from_the_end.reverse();
        for (&index, other) in pages.iter().zip(&from_the_end) {
            assert!(page(&forward, index) == *other, "{path} page {index}");
        }
    }
}

#[test]
fn all_pages_of_a_section_share_its_endnotes() {
    let doc = open(EXAM);
    let before = thread_paragraphs_joined_with_endnotes();
    doc.build_page_render_tree(0).unwrap();
    let one = thread_paragraphs_joined_with_endnotes() - before;
    assert_ne!(one, 0, "the document has no endnotes");
    for index in 0..doc.page_count() {
        doc.build_page_render_tree(index).unwrap();
    }
    assert_eq!(thread_paragraphs_joined_with_endnotes() - before, one);
}

#[test]
fn a_click_after_the_caret_builds_no_page() {
    let doc = open(GIANT_CELL);
    let before = thread_page_tree_builds();
    let caret = doc.get_cursor_rect_native(0, 0, 0).unwrap();
    let caret: serde_json::Value = serde_json::from_str(&caret).unwrap();
    let at = |name: &str| caret[name].as_f64().unwrap();
    doc.hit_test_native(
        caret["pageIndex"].as_u64().unwrap() as u32,
        at("x"),
        at("y"),
    )
    .unwrap();
    assert_eq!(thread_page_tree_builds() - before, 1);
}

#[test]
fn the_queries_about_a_page_share_its_tree() {
    let doc = open(PLAN);
    let ask = || {
        (
            doc.extract_page_text_native(40).unwrap(),
            doc.get_page_text_layout_native(40).unwrap(),
            doc.extract_page_markdown_native(40).unwrap(),
        )
    };
    let before = thread_page_tree_builds();
    let first = ask();
    assert_eq!(ask(), first);
    assert_eq!(thread_page_tree_builds() - before, 1);
}
