//! A batch with many edits resolves only the new styles and measures each letter of a style one time.
//! After the batch, the lines and the pages are the same as after the same edits without a batch.
#![cfg(not(target_arch = "wasm32"))]

use random_edits::{full, is_same, page, Editor, Kind, FORMATS};
use rhwp::diagnostics::perf_counters::{thread_letters_measured, thread_styles_resolved};
use rhwp::model::control::Control;
use rhwp::DocumentCore;

#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

const EXAM: &str = "samples/exam_kor.hwp";
const WASTE: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The body paragraphs with more than two letters.
fn places(doc: &DocumentCore) -> Vec<(usize, usize)> {
    let sections = doc.document().sections.iter().enumerate();
    sections
        .flat_map(|(s, section)| {
            let paragraphs = section.paragraphs.iter().enumerate();
            let good = paragraphs.filter(|(_, para)| para.text.chars().count() > 2);
            good.map(move |(p, _)| (s, p))
        })
        .collect()
}

fn assert_full_layout(doc: &DocumentCore, what: &str) {
    let all = full(doc);
    assert_eq!(doc.page_count(), all.page_count(), "{what}");
    for number in 0..doc.page_count() {
        assert!(
            is_same(&page(doc, number), &page(&all, number)),
            "{what}: page {number}"
        );
    }
}

#[test]
fn a_batch_of_formats_does_not_resolve_the_styles_for_each_new_shape() {
    for path in [EXAM, WASTE] {
        let mut doc = open(path);
        let places = places(&doc);
        doc.begin_batch_native().unwrap();
        let before = thread_styles_resolved();
        for step in 0..10 * FORMATS.len() {
            let (s, p) = places[step * 7919 % places.len()];
            let (_, format) = FORMATS[step % FORMATS.len()];
            doc.apply_char_format_native(s, p, 0, 2, format).unwrap();
        }
        let in_the_batch = thread_styles_resolved() - before;
        doc.end_batch_native().unwrap();
        let after_the_batch = thread_styles_resolved() - before - in_the_batch;
        // A new font, and a section that leaves the rules of its saved layout, change the input of all styles.
        assert!(in_the_batch <= 5, "{path}: {in_the_batch}");
        assert!(after_the_batch <= 1, "{path}: {after_the_batch}");
        assert_full_layout(&doc, path);
    }
}

#[test]
fn a_batch_of_words_measures_each_letter_one_time() {
    let mut doc = open(EXAM);
    let places = places(&doc);
    doc.begin_batch_native().unwrap();
    let mut add = |count: usize| {
        let before = thread_letters_measured();
        for step in 0..count {
            let (s, p) = places[step * 7919 % places.len()];
            doc.insert_text_native(s, p, 1, "낱말 ").unwrap();
        }
        thread_letters_measured() - before
    };
    // Each paragraph gets a word. After that, the engine knows all letters.
    let first = add(places.len());
    let second = add(places.len());
    doc.end_batch_native().unwrap();
    assert!(first > 0 && first < 20_000, "{first}");
    assert_eq!(second, 0);
    assert_full_layout(&doc, EXAM);
}

#[test]
fn an_open_batch_draws_the_new_text() {
    let mut doc = open(EXAM);
    let (s, p) = places(&doc)[5];
    doc.begin_batch_native().unwrap();
    doc.insert_text_native(s, p, 1, "뷁").unwrap();
    let number = (0..doc.page_count())
        .find(|&number| doc.render_page_svg_native(number).unwrap().contains('뷁'));
    assert!(number.is_some());
    doc.end_batch_native().unwrap();
    assert_full_layout(&doc, "after the batch");
}

/// The saved lines of all paragraphs, also in the cells.
fn lines(doc: &DocumentCore) -> Vec<String> {
    let mut out = Vec::new();
    for section in &doc.document().sections {
        for para in &section.paragraphs {
            out.push(format!("{} {:?}", para.text, para.line_segs));
            for control in &para.controls {
                let Control::Table(table) = control else {
                    continue;
                };
                for para in table.cells.iter().flat_map(|cell| &cell.paragraphs) {
                    out.push(format!("{} {:?}", para.text, para.line_segs));
                }
            }
        }
    }
    out
}

fn assert_same_document(alone: &DocumentCore, batch: &DocumentCore, what: &str) {
    assert_eq!(lines(alone), lines(batch), "{what}");
    assert_eq!(alone.page_count(), batch.page_count(), "{what}");
    for number in 0..alone.page_count() {
        assert!(
            is_same(&page(alone, number), &page(batch, number)),
            "page {number} of {what}"
        );
    }
}

/// A format that moves the lines below it turned the rules for the saved layout off, but only outside of a batch.
#[test]
fn a_batch_of_all_formats_gives_the_same_pages_as_single_formats() {
    let edit = |doc: &mut DocumentCore, place: (usize, usize), step: usize| {
        let (s, p) = place;
        let (_, format) = FORMATS[step % FORMATS.len()];
        let end = doc.document().sections[s].paragraphs[p]
            .text
            .chars()
            .count();
        doc.apply_char_format_native(s, p, 0, end.min(3), format)
            .unwrap();
        if step % 10 == 0 {
            let space = r#"{"spacingAfter":600}"#;
            doc.apply_para_format_native(s, p, space).unwrap();
        }
    };
    for path in [EXAM, "samples/issue8470/42565_입법예고문.hwp"] {
        let (mut alone, mut batch) = (open(path), open(path));
        let places = places(&alone);
        batch.begin_batch_native().unwrap();
        for step in 0..60 {
            let place = places[step * places.len() / 60];
            edit(&mut alone, place, step);
            edit(&mut batch, place, step);
        }
        batch.end_batch_native().unwrap();
        assert_same_document(&alone, &batch, path);
        assert_full_layout(&batch, path);
    }
}

#[test]
fn a_style_in_a_batch_gives_the_same_pages_as_a_single_style() {
    let (mut alone, mut batch) = (open(EXAM), open(EXAM));
    let places = places(&alone);
    batch.begin_batch_native().unwrap();
    for (step, &(s, p)) in places.iter().step_by(places.len() / 6).enumerate() {
        let style = step % alone.document().doc_info.styles.len();
        alone.apply_style_native(s, p, style).unwrap();
        batch.apply_style_native(s, p, style).unwrap();
    }
    batch.end_batch_native().unwrap();
    assert_same_document(&alone, &batch, EXAM);
}

/// Text and formats in the body and in cells, and new paragraphs in cells.
const MIXED: [Kind; 8] = [
    Kind::Letter,
    Kind::Text,
    Kind::Erase,
    Kind::Format,
    Kind::CellText,
    Kind::CellFormat,
    Kind::CellReturn,
    Kind::CellErase,
];

#[test]
fn a_mixed_batch_gives_the_same_lines_and_pages() {
    for path in [
        "samples/issue8435/156618114-logo-textbox-offset.hwpx",
        "samples/issue10224/industrial_safety_education_guide.hwp",
        "samples/issue10166/square_ole_right_lane.hwp",
    ] {
        for seed in 1..=3 {
            let edit = |doc: &mut DocumentCore| {
                let mut editor = Editor::new(seed);
                (0..12)
                    .filter_map(|_| editor.edit(doc, &MIXED))
                    .collect::<Vec<_>>()
            };
            let (mut alone, mut batch) = (open(path), open(path));
            let edits = edit(&mut alone);
            batch.begin_batch_native().unwrap();
            assert_eq!(edits, edit(&mut batch), "{path}");
            batch.end_batch_native().unwrap();

            let what = format!("{path}, seed {seed}: {edits:#?}");
            assert_same_document(&alone, &batch, &what);
            assert_full_layout(&batch, &what);
        }
    }
}
