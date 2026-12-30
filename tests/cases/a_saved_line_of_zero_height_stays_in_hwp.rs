//! Many paragraphs of this form hold only an object, and their saved line has no height. The HWPX
//! reader keeps such a line, because other lines of the section have a height. The HWP reader must do
//! the same. If not, the engine makes a line with a height, and all text below it moves down.

use rhwp::document_core::DocumentCore;
use rhwp::model::document::Document;
use rhwp::parser::parse_document;

const FORM: &[u8] = include_bytes!("../../samples/hwpx/issue2019_floating_form_74312.hwpx");

/// The number of lines of each body paragraph that has only lines of zero height.
fn flat_paragraphs(document: &Document) -> Vec<usize> {
    let paragraphs = document.sections.iter().flat_map(|part| &part.paragraphs);
    paragraphs
        .map(|paragraph| &paragraph.line_segs)
        .filter(|lines| {
            !lines.is_empty()
                && (lines.iter()).all(|line| line.line_height == 0 && line.text_height == 0)
        })
        .map(Vec::len)
        .collect()
}

#[test]
fn the_hwp_reader_keeps_the_lines_that_the_hwpx_reader_keeps() {
    let before = flat_paragraphs(&parse_document(FORM).unwrap());
    assert!(!before.is_empty());

    let form = DocumentCore::from_bytes(FORM).unwrap();
    let saved = form.export_hwp_with_adapter().unwrap();
    assert_eq!(flat_paragraphs(&parse_document(&saved).unwrap()), before);
}
