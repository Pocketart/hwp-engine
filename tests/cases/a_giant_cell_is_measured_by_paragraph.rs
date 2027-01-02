//! A cell of some 2,500 paragraphs over 115 pages. An edit measures the lines of the edited paragraph again, not those
//! of the others, and the height of a fragment does not need a scan of the full cell. The pages are the same as those
//! of a document that forgets every measurement before each edit.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{self, WorkCounters};
use rhwp::model::control::Control;
use rhwp::DocumentCore;

const SAMPLE: &str = "samples/issue1949_giant_cell_nested_tables_perf.hwp";

fn open() -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLE);
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn paragraphs_measured(work: impl FnOnce()) -> u64 {
    let before = WorkCounters::current();
    work();
    WorkCounters::current().since(before).cell_unit_paragraphs
}

fn letter(doc: &mut DocumentCore, paragraph: usize, text: &str) {
    doc.insert_text_in_cell_native(0, 0, 2, 2, paragraph, 0, text)
        .unwrap();
}

#[test]
fn a_letter_measures_only_its_own_paragraph() {
    let mut doc = open();
    letter(&mut doc, 5, "1");
    let near = paragraphs_measured(|| letter(&mut doc, 5, "2"));
    let far = paragraphs_measured(|| letter(&mut doc, 1800, "3"));
    // Letters outside of the table do not ask for the lines of the cell.
    let last = doc.document().sections[0].paragraphs.len() - 1;
    for _ in 0..4 {
        doc.insert_text_native(0, last, 0, "가").unwrap();
    }
    let later = paragraphs_measured(|| letter(&mut doc, 900, "4"));
    doc.clear_render_caches();
    let complete = paragraphs_measured(|| letter(&mut doc, 5, "5"));
    eprintln!("paragraphs measured: {near}, {far}, {later}, in a complete run: {complete}");
    assert!(complete >= 2507);
    for measured in [near, far, later] {
        assert!(measured <= 40, "{measured} of {complete}");
    }
}

/// The counter is for the full process, and nextest runs each test in its own process.
#[test]
fn a_layout_does_not_scan_the_cell_for_each_page() {
    perf_counters::reset();
    let doc = open();
    assert_eq!(doc.page_count(), 115);
    let scanned = perf_counters::mixed_nested_units_scanned();
    eprintln!("units scanned: {scanned}");
    assert!(scanned < 60_000, "{scanned}");
}

/// A Return moves all later parts of the cell. But only the two new paragraphs need new lines, and each of the 115 parts
/// reads its own units.
#[test]
fn a_return_does_not_measure_the_cell_for_each_page() {
    let mut doc = open();
    let Control::Table(table) = &doc.document().sections[0].paragraphs[0].controls[2] else {
        panic!("no table");
    };
    let texts = (table.cells[2].paragraphs.iter()).filter(|p| !p.text.is_empty());
    let texts = texts.count() as u64;
    letter(&mut doc, 1200, "1");
    for paragraph in [250, 1250, 2250] {
        perf_counters::reset();
        let before = perf_counters::thread_cell_paragraphs_filled();
        doc.split_paragraph_in_cell_native(0, 0, 2, 2, paragraph, 0, None)
            .unwrap();
        let filled = perf_counters::thread_cell_paragraphs_filled() - before;
        let scanned = perf_counters::mixed_nested_units_scanned();
        eprintln!("paragraphs filled: {filled} of {texts}, units read: {scanned}");
        assert!(texts > 1_000 && filled <= 40, "{filled} of {texts}");
        assert!(scanned <= 60_000, "{scanned}");
    }
}

#[test]
fn edits_give_the_pages_of_a_complete_run() {
    let (mut kept, mut complete) = (open(), open());
    let long = "긴 문장을 여러 번 넣어 줄을 늘린다. ".repeat(12);
    for (step, (paragraph, text)) in [
        (5, "가"),
        (5, long.as_str()),
        (1200, long.as_str()),
        (2400, "나"),
        (0, "다"),
    ]
    .into_iter()
    .enumerate()
    {
        letter(&mut kept, paragraph, text);
        complete.clear_render_caches();
        letter(&mut complete, paragraph, text);
        assert!(
            kept.dump_page_items(None) == complete.dump_page_items(None),
            "step {step}: other page breaks"
        );
        for page in (0..kept.page_count()).step_by(9) {
            assert!(
                kept.get_page_layer_tree_native(page).unwrap()
                    == complete.get_page_layer_tree_native(page).unwrap(),
                "step {step}: page {page}"
            );
        }
    }
}
