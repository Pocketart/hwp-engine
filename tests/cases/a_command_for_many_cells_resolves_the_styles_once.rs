//! A command that changes many paragraphs in cells resolves the styles of the document once.
//! The test counts this work. The number of paragraphs must not change it.
//! The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_styles_resolved;
use rhwp::DocumentCore;

const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";

fn styles_resolved<T>(work: impl FnOnce() -> T) -> (u64, T) {
    let before = thread_styles_resolved();
    let result = work();
    (thread_styles_resolved() - before, result)
}

/// Text, a table with text in all cells and tables in some of them, and a text box.
/// A batch lays out the pages one time at the end. The document is the same, in 2 seconds and not in 106.
fn document() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc.begin_batch_native().unwrap();
    for para in 0..6 {
        let text = WORDS.repeat(1 + para * 5 % 7);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    doc.create_shape_control_native(
        0,
        1,
        0,
        12_000,
        6_000,
        0,
        0,
        false,
        "TopAndBottom",
        "textbox",
        false,
        false,
        &[],
    )
    .unwrap();
    doc.create_table_ex_native(0, 4, 0, 8, 3, false, None, None)
        .unwrap();
    for host in 0..doc.document().sections[0].paragraphs.len() {
        for control in 0..doc.document().sections[0].paragraphs[host].controls.len() {
            for cell in 0..24 {
                fill(&mut doc, host, vec![(control, cell, 0)]);
            }
        }
    }
    doc.end_batch_native().unwrap();
    doc
}

/// Writes text into a cell. A fourth of the cells get a table with text.
fn fill(doc: &mut DocumentCore, host: usize, path: Vec<(usize, usize, usize)>) {
    let number = path[path.len() - 1].1;
    let text = WORDS.repeat(1 + number * 5 % 7);
    if doc
        .insert_text_in_cell_by_path(0, host, &path, 0, &text)
        .is_err()
    {
        return;
    }
    if path.len() < 3 && number % 4 == 1 {
        doc.create_table_in_cell_by_path_native(0, host, &path, 0, 2, 2, None, None, true)
            .unwrap();
        for cell in 0..4 {
            let mut inner = path.clone();
            inner.push((0, cell, 0));
            fill(doc, host, inner);
        }
    }
}

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

fn assert_same(left: &DocumentCore, right: &DocumentCore, what: &str) {
    assert!(pages(left) == pages(right), "{what}: other pages");
    assert!(
        left.export_hwp_native().unwrap() == right.export_hwp_native().unwrap(),
        "{what}: another HWP file"
    );
    assert!(
        left.export_hwpx_native().unwrap() == right.export_hwpx_native().unwrap(),
        "{what}: another HWPX file"
    );
}

fn count(json: &str) -> usize {
    serde_json::from_str::<serde_json::Value>(json).unwrap()["count"]
        .as_u64()
        .unwrap() as usize
}

#[test]
fn replace_all_resolves_the_styles_once() {
    let mut doc = document();
    let (resolved, result) =
        styles_resolved(|| doc.replace_all_native("나", "너희", true).unwrap());
    assert!(count(&result) > 100, "{result}");
    assert!(resolved <= 1, "{resolved}");
}

/// `replace_nth_native` lays out one cell paragraph, with styles that it resolves for it.
#[test]
fn replace_all_gives_the_result_of_the_replacements_one_by_one() {
    for (query, new_text) in [("나", "너희"), ("라마바사 ", ""), ("abc", "a\nb")] {
        let mut together = document();
        let mut one_by_one = document();
        let matches = count(&together.replace_all_native(query, new_text, true).unwrap());
        for hit in (0..matches).rev() {
            one_by_one
                .replace_nth_native(query, new_text, true, hit)
                .unwrap();
        }
        if query == "나" {
            assert_same(&together, &one_by_one, query);
        }
        // If a paragraph of the body gets fewer or more lines, the two commands give other
        // positions to the lines of the body after it. The cells and text boxes are the same.
        let body = |doc: &DocumentCore| -> Vec<(String, String)> {
            let paragraphs = &doc.document().sections[0].paragraphs;
            let paragraphs = paragraphs.iter();
            paragraphs
                .map(|para| (para.text.clone(), format!("{:?}", para.controls)))
                .collect()
        };
        assert!(body(&together) == body(&one_by_one), "{query}: other cells");
    }
}

#[test]
fn undo_of_replace_all_gives_the_original_document() {
    let original = document();
    let mut doc = document();
    let snapshot = doc.save_snapshot_native();
    doc.replace_all_native("나", "너희", true).unwrap();
    assert!(pages(&doc) != pages(&original));
    doc.restore_snapshot_native(snapshot).unwrap();
    assert_same(&doc, &original, "undo");
}

#[test]
fn a_paste_into_a_cell_resolves_the_styles_a_fixed_number_of_times() {
    let work = |paragraphs: usize| {
        let mut doc = DocumentCore::new_empty();
        doc.create_blank_document_native().unwrap();
        for para in 0..paragraphs {
            doc.insert_text_native(0, para, 0, WORDS).unwrap();
            doc.split_paragraph_native(0, para, WORDS.chars().count(), None)
                .unwrap();
        }
        doc.create_table_ex_native(0, paragraphs, 0, 2, 2, false, None, None)
            .unwrap();
        let host = (0..doc.document().sections[0].paragraphs.len())
            .find(|&para| {
                !doc.document().sections[0].paragraphs[para]
                    .controls
                    .is_empty()
                    && para >= paragraphs
            })
            .unwrap();
        let html = format!("<p>{WORDS}</p>").repeat(paragraphs);
        doc.copy_selection_native(0, 0, 0, paragraphs - 1, 3)
            .unwrap();
        let flat = styles_resolved(|| doc.paste_internal_in_cell_native(0, host, 0, 0, 0, 0));
        let path =
            styles_resolved(|| doc.paste_internal_in_cell_by_path_native(0, host, &[(0, 1, 0)], 0));
        let html = [
            styles_resolved(|| doc.paste_html_in_cell_native(0, host, 0, 2, 0, 0, &html)),
            styles_resolved(|| {
                doc.paste_html_in_cell_by_path_native(0, host, &[(0, 3, 0)], 0, &html)
            }),
        ];
        let mut counts = Vec::new();
        for (cell, (resolved, result)) in [flat, path].into_iter().chain(html).enumerate() {
            assert!(result.unwrap().contains("\"ok\":true"));
            let text: String = doc.document().sections[0].paragraphs[host]
                .controls
                .iter()
                .find_map(|control| match control {
                    rhwp::model::control::Control::Table(table) => Some(
                        table.cells[cell]
                            .paragraphs
                            .iter()
                            .map(|para| para.text.as_str())
                            .collect(),
                    ),
                    _ => None,
                })
                .unwrap();
            assert_eq!(text.matches("가나다").count(), paragraphs, "cell {cell}");
            counts.push(resolved);
        }
        counts
    };
    let (few, many) = (work(3), work(40));
    eprintln!("styles resolved for a paste: {few:?} and {many:?}");
    assert_eq!(few, many);
}
