//! The page layout knows the pages of a table. A question about a table builds only these pages,
//! and a question about a position in a cell examines only a few parts of the table.
//! The tests count this work. The full comparison with a look at all pages is a unit test in
//! `src/document_core/queries/table_pages/tests.rs`.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_page_tree_builds, thread_table_parts_examined};
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::Value;

fn open(name: &str) -> HwpDocument {
    let path = format!("{}/samples/{name}", env!("CARGO_MANIFEST_DIR"));
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// All tables of the body.
fn tables(doc: &HwpDocument) -> Vec<(usize, usize, usize)> {
    let mut tables = Vec::new();
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            for (control, kind) in paragraph.controls.iter().enumerate() {
                if matches!(kind, Control::Table(_)) {
                    tables.push((section, para, control));
                }
            }
        }
    }
    tables
}

fn cells(doc: &HwpDocument, (section, para, control): (usize, usize, usize)) -> Vec<Value> {
    let cells = doc
        .get_table_cell_bboxes(section as u32, para as u32, control as u32, None)
        .unwrap();
    serde_json::from_str(&cells).unwrap()
}

fn pages(cells: &[Value]) -> Vec<u32> {
    let mut pages: Vec<u32> = cells
        .iter()
        .map(|cell| cell["pageIndex"].as_u64().unwrap() as u32)
        .collect();
    pages.dedup();
    pages
}

fn builds<T>(work: impl FnOnce() -> T) -> (u64, T) {
    let before = thread_page_tree_builds();
    let result = work();
    (thread_page_tree_builds() - before, result)
}

/// The cells that each page has for itself are the oracle. This question builds one page.
#[test]
fn the_cells_of_each_table_are_those_of_all_pages() {
    for name in [
        "issue7336/stored_frame_page_larger_rowbreak.hwpx",
        "k-water-rfp-2024.hwp",
        "pic-in-head-01.hwp",
        // A table over the text. Its second page draws the rest without an item for it.
        "pk40991_overlay_nested/overlay_nested_grow_split-hancom.hwp",
        "pk40991_overlay_nested/grow-last-row-content-fit.hwpx",
        "pr9349-cell-floats/grow-declared-under.hwpx",
        "pr9349-cell-floats/grow-page-near-small.hwpx",
        "pr9349-cell-floats/paper-103900.hwpx",
    ] {
        let doc = open(name);
        let (mut over_pages, mut shared) = (0, 0);
        let tables = tables(&doc);
        for &(section, para, control) in &tables {
            let mut expected = Vec::new();
            for page in 0..doc.page_count() {
                let here = doc
                    .get_table_cell_bboxes_at_page_native(section, para, control, page)
                    .unwrap();
                expected.extend(serde_json::from_str::<Vec<Value>>(&here).unwrap());
            }
            let found = cells(&doc, (section, para, control));
            assert_eq!(found, expected, "{name}: {section}/{para}/{control}");
            over_pages += usize::from(pages(&found).len() > 1);
            shared += usize::from(control > 0 && tables.contains(&(section, para, 0)));
            // The answer for a page of the editor starts at this page.
            for hint in pages(&found) {
                let from: Vec<Value> = serde_json::from_str(
                    &doc.get_table_cell_bboxes(
                        section as u32,
                        para as u32,
                        control as u32,
                        Some(hint),
                    )
                    .unwrap(),
                )
                .unwrap();
                let expected: Vec<Value> = found
                    .iter()
                    .filter(|cell| cell["pageIndex"].as_u64() >= Some(u64::from(hint)))
                    .cloned()
                    .collect();
                assert_eq!(from, expected, "{name}: {section}/{para}/{control}, {hint}");
            }
        }
        eprintln!("{name}: {over_pages} tables over pages, {shared} in one paragraph");
    }
}

#[test]
fn a_table_near_the_end_builds_its_own_page() {
    let name = "issue10455/cheonan-waste-plan-full-252p.hwp";
    let doc = open(name);
    let last = *tables(&doc).last().unwrap();
    let (section, para, control) = last;
    let (built, found) = builds(|| cells(&doc, last));
    let pages = pages(&found);
    assert_eq!(pages.len(), 1);
    assert!(pages[0] > 200, "{pages:?}");
    assert_eq!(built, 1);

    let path = format!(r#"[{{"controlIndex":{control},"cellIndex":0,"cellParaIndex":0}}]"#);
    let questions: [&dyn Fn(&HwpDocument) -> String; 2] = [
        &|doc| {
            doc.get_table_cell_bboxes_by_path_native(section, para, &path)
                .unwrap()
        },
        &|doc| {
            doc.get_table_bbox(section as u32, para as u32, control as u32)
                .unwrap()
        },
    ];
    for question in questions {
        let doc = open(name);
        let (built, answer) = builds(|| question(&doc));
        assert!(answer.contains(&format!("\"pageIndex\":{}", pages[0])));
        assert_eq!(built, 1);
    }
}

/// A table of one cell with many paragraphs. More paragraphs give more pages.
fn long_cell(paragraphs: usize) -> (HwpDocument, usize, usize) {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.create_table_ex_native(0, 0, 0, 1, 1, false, None, None)
        .unwrap();
    let (_, para, control) = tables(&doc)[0];
    let text = vec!["가나다 라마바사"; paragraphs].join("\n");
    doc.paste_html_in_cell_native(
        0,
        para,
        control,
        0,
        0,
        0,
        &text
            .lines()
            .map(|line| format!("<p>{line}</p>"))
            .collect::<String>(),
    )
    .unwrap();
    doc.set_table_properties_native(0, para, control, r#"{"pageBreak":2}"#)
        .unwrap();
    (doc, para, control)
}

#[test]
fn a_position_in_a_long_cell_examines_a_few_parts() {
    let work = |paragraphs: usize| {
        let (doc, para, control) = long_cell(paragraphs);
        let pages = doc.page_count();
        let mut most = 0;
        for at in (0..paragraphs).step_by(paragraphs / 20) {
            let before = thread_table_parts_examined();
            doc.get_cursor_rect_in_cell_native(0, para, control, 0, at, 1)
                .unwrap();
            most = most.max(thread_table_parts_examined() - before);
        }
        (pages, most)
    };
    let (few_pages, few) = work(400);
    let (many_pages, many) = work(3200);
    assert!(
        few_pages >= 8 && many_pages >= 7 * few_pages,
        "{few_pages}, {many_pages}"
    );
    // One question does two searches, each for a first and a last part. Eight times as many pages
    // cost three parts more for each.
    assert!(
        many <= few + 12,
        "{few} of {few_pages}, {many} of {many_pages}"
    );
    assert!(many < u64::from(many_pages) / 2, "{many} of {many_pages}");
}
