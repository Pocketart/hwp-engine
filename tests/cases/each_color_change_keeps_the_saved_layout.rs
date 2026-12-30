//! A color of a paragraph with an object is not an edit of its text. Thus the section keeps the
//! rules for its saved layout, also at the second color and in a batch.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;

const FILE: &str = "samples/issue10019_franchise_survey.hwp";
const COLORS: [&str; 3] = [
    r##"{"textColor":"#ff0000"}"##,
    r##"{"textColor":"#00aa00"}"##,
    r##"{"shadeColor":"#88ff88"}"##,
];

fn open() -> HwpDocument {
    let path = format!("{}/{FILE}", env!("CARGO_MANIFEST_DIR"));
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The place of the first cell with some text.
fn cell(doc: &HwpDocument) -> (usize, usize, usize, usize) {
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            for (c, control) in para.controls.iter().enumerate() {
                let Control::Table(table) = control else {
                    continue;
                };
                let long = (table.cells.iter())
                    .position(|cell| cell.paragraphs[0].text.chars().count() >= 4);
                if let Some(index) = long {
                    return (s, p, c, index);
                }
            }
        }
    }
    panic!("no cell with text");
}

/// The place of a body paragraph with letters and an object.
fn host(doc: &HwpDocument) -> (usize, usize) {
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            let object = |control: &Control| {
                matches!(
                    control,
                    Control::Table(_) | Control::Shape(_) | Control::Picture(_)
                )
            };
            if para.text.chars().count() >= 2 && para.controls.iter().any(object) {
                return (s, p);
            }
        }
    }
    panic!("no text beside an object");
}

fn assert_kept(doc: &HwpDocument, section: usize, pages: u32, case: &str) {
    assert!(
        !doc.document().sections[section].layout_edited(),
        "{case}: the section lost the rules for its saved layout"
    );
    assert_eq!(doc.page_count(), pages, "{case}");
}

#[test]
fn colors_in_a_cell_keep_the_saved_layout() {
    let mut doc = open();
    let pages = doc.page_count();
    let (s, p, c, index) = cell(&doc);
    for color in COLORS {
        doc.apply_char_format_in_cell_native(s, p, c, index, 0, 0, 2, color)
            .unwrap();
        assert_kept(&doc, s, pages, color);
    }
}

#[test]
fn colors_beside_an_object_keep_the_saved_layout() {
    let mut doc = open();
    let pages = doc.page_count();
    let (s, p) = host(&doc);
    for color in COLORS {
        doc.apply_char_format_native(s, p, 0, 1, color).unwrap();
        assert_kept(&doc, s, pages, color);
    }
}

#[test]
fn a_batch_of_colors_keeps_the_saved_layout() {
    let mut doc = open();
    let pages = doc.page_count();
    let (s, p) = host(&doc);
    doc.begin_batch_native().unwrap();
    for color in COLORS {
        doc.apply_char_format_native(s, p, 0, 1, color).unwrap();
    }
    doc.end_batch_native().unwrap();
    assert_kept(&doc, s, pages, "batch");
}
