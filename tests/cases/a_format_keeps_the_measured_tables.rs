//! A format of one paragraph keeps what the engine measured of all other content.
//! The test counts the measured tables and composed paragraphs. The oracle for the pages is a
//! full rebuild of the same document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_body_paragraphs_composed, thread_tables_measured};
use rhwp::model::control::Control;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::wasm_api::HwpDocument;

const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";
const NUMBERED: usize = 6;
const FORMULA: usize = 9;

/// Makes the styles, lines, measurements and pages of the full document again. A change of the
/// fonts does this. The second change gives the first fonts back.
fn rebuild(doc: &mut HwpDocument) {
    let fonts = FontEnvironment::from_json(r#"{"id":"other","substitutions":{}}"#).unwrap();
    assert!(doc.set_font_environment(Some(fonts)).unwrap());
    assert!(doc.set_font_environment(None).unwrap());
}

/// Text with a numbered paragraph, a paragraph with a formula and `tables` tables after it.
fn document(tables: usize) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..14 {
        let text = WORDS.repeat(2 + para * 5 % 4);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    let number = r#"{"headType":"Number","numberingId":1,"paraLevel":0}"#;
    for para in [NUMBERED, NUMBERED + 1, 12] {
        doc.apply_para_format_native(0, para, number).unwrap();
    }
    doc.insert_equation_native(0, FORMULA, 5, "{a over b} + sqrt x", 1000, 0)
        .unwrap();
    for table in 0..tables {
        let last = doc.document().sections[0].paragraphs.len() - 1;
        doc.create_table_ex_native(0, last, 0, 3, 2, false, None, None)
            .unwrap();
        let host = doc.document().sections[0]
            .paragraphs
            .iter()
            .rposition(|para| {
                para.controls
                    .iter()
                    .any(|control| matches!(control, Control::Table(_)))
            })
            .unwrap();
        for cell in 0..6 {
            let text = WORDS.repeat(1 + (table + cell) % 4);
            doc.insert_text_in_cell_native(0, host, 0, cell, 0, 0, &text)
                .unwrap();
        }
    }
    doc
}

fn pages(doc: &HwpDocument) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

fn letters(doc: &mut HwpDocument, para: usize, props: &str) {
    let end = doc.document().sections[0].paragraphs[para]
        .text
        .chars()
        .count();
    doc.apply_char_format_native(0, para, 2, end, props)
        .unwrap();
}

#[test]
fn bold_does_not_measure_the_tables_again() {
    let work = |tables: usize| {
        let mut doc = document(tables);
        let before = (thread_tables_measured(), thread_body_paragraphs_composed());
        letters(&mut doc, 3, r#"{"bold":true}"#);
        (
            thread_tables_measured() - before.0,
            thread_body_paragraphs_composed() - before.1,
        )
    };
    let (few, many) = (work(3), work(30));
    assert_eq!(few, many);
    assert_eq!(many.0, 0);
}

/// Bold keeps the width of the letters of some fonts, thus the lines stay where they are.
#[test]
fn a_format_in_a_cell_measures_one_table() {
    let work = |tables: usize| {
        let mut doc = document(tables);
        let host = doc.document().sections[0]
            .paragraphs
            .iter()
            .position(|para| {
                para.controls
                    .iter()
                    .any(|control| matches!(control, Control::Table(_)))
            })
            .unwrap();
        let before = thread_tables_measured();
        doc.apply_char_format_in_cell_native(0, host, 0, 1, 0, 0, 5, r#"{"fontSize":2600}"#)
            .unwrap();
        thread_tables_measured() - before
    };
    let (few, many) = (work(3), work(30));
    assert_eq!(few, many);
    assert!(many <= 2, "{many}");
}

const LETTER_FORMATS: [&str; 7] = [
    r#"{"bold":true}"#,
    r#"{"italic":true}"#,
    r#"{"fontName":"궁서"}"#,
    r#"{"fontSize":2300}"#,
    r#"{"spacings":[20,20,20,20,20,20,20]}"#,
    r##"{"textColor":"#ff0000"}"##,
    r#"{"superscript":true}"#,
];

const PARAGRAPH_FORMATS: [&str; 6] = [
    r#"{"alignment":"right"}"#,
    r#"{"indent":3000}"#,
    r#"{"marginLeft":5000}"#,
    r#"{"lineSpacing":260,"lineSpacingType":"Percent"}"#,
    r#"{"spacingBefore":4000,"spacingAfter":4000}"#,
    r#"{"headType":"None"}"#,
];

/// Gives the pages after each format, and compares them with a full rebuild.
#[test]
fn each_format_gives_the_pages_of_a_full_rebuild() {
    std::thread::scope(|scope| {
        for para in [3, NUMBERED, FORMULA] {
            scope.spawn(move || {
                let mut doc = document(5);
                let formats = LETTER_FORMATS
                    .iter()
                    .map(|props| (true, props))
                    .chain(PARAGRAPH_FORMATS.iter().map(|props| (false, props)));
                for (of_letters, props) in formats {
                    let before = pages(&doc);
                    if of_letters {
                        letters(&mut doc, para, props);
                    } else {
                        doc.apply_para_format_native(0, para, props).unwrap();
                    }
                    let after = pages(&doc);
                    if para == NUMBERED || !props.contains("None") {
                        assert!(after != before, "paragraph {para}, {props}: no change");
                    }
                    rebuild(&mut doc);
                    assert!(
                        after == pages(&doc),
                        "paragraph {para}, {props}: other pages after a rebuild"
                    );
                }
            });
        }
    });
}

/// The same for a paragraph in a cell, with each format on the result of the one before.
#[test]
fn each_format_in_a_cell_gives_the_pages_of_a_full_rebuild() {
    let mut doc = document(5);
    let host = doc.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
        .unwrap();
    for props in LETTER_FORMATS {
        let before = pages(&doc);
        doc.apply_char_format_in_cell_native(0, host, 0, 2, 0, 1, 12, props)
            .unwrap();
        let after = pages(&doc);
        assert!(after != before, "{props}: no change");
        rebuild(&mut doc);
        assert!(after == pages(&doc), "{props}: other pages after a rebuild");
    }
    for props in PARAGRAPH_FORMATS {
        doc.apply_para_format_in_cell_native(0, host, 0, 2, 0, props)
            .unwrap();
        let after = pages(&doc);
        rebuild(&mut doc);
        assert!(after == pages(&doc), "{props}: other pages after a rebuild");
    }
}

/// The editor puts back the numbers of the shapes.
#[test]
fn undo_of_a_format_gives_the_original_pages() {
    let mut doc = document(5);
    for para in [3, NUMBERED, FORMULA] {
        let paragraph = &doc.document().sections[0].paragraphs[para];
        let (letter_shape, paragraph_shape) = (
            paragraph.char_shapes[0].char_shape_id,
            paragraph.para_shape_id,
        );
        // The first format makes the saved lines of the paragraph new.
        doc.set_char_shape_id_native(0, para, 0, 4, letter_shape)
            .unwrap();
        doc.set_para_shape_id_native(0, para, paragraph_shape)
            .unwrap();
        let original = pages(&doc);
        for props in LETTER_FORMATS {
            let end = doc.document().sections[0].paragraphs[para]
                .text
                .chars()
                .count();
            letters(&mut doc, para, props);
            doc.set_char_shape_id_native(0, para, 2, end, letter_shape)
                .unwrap();
            assert!(pages(&doc) == original, "paragraph {para}, {props}");
        }
        for props in PARAGRAPH_FORMATS {
            doc.apply_para_format_native(0, para, props).unwrap();
            doc.set_para_shape_id_native(0, para, paragraph_shape)
                .unwrap();
            assert!(pages(&doc) == original, "paragraph {para}, {props}");
        }
    }
}
