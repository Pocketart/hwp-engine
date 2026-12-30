//! HWP has no value for the wrap `THROUGH` or `TIGHT`. Hancom's program and this engine write "square".
//! This engine also writes a private stream, and it reads the first value from it.

use rhwp::document_core::DocumentCore;
use rhwp::model::document::Document;
use rhwp::parser::parse_document;

const FORM: &[u8] = include_bytes!("../../samples/hwpx/issue2019_floating_form_74312.hwpx");
/// Two files without such an object.
const OTHER: [&[u8]; 2] = [
    include_bytes!("../../samples/hwpx/143E433F503322BD33.hwpx"),
    include_bytes!("../../tests/fixtures/kli-tail-pagination/extracted.hwp"),
];

fn has_stream(hwp: &[u8]) -> bool {
    let name: Vec<u8> = ("RhwpObjectWrap".encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    hwp.windows(name.len()).any(|part| part == name)
}

/// The number of objects with this wrap, also in groups, cells and text boxes.
fn count(document: &Document, wrap: &str) -> usize {
    let name = format!("text_wrap: {wrap},");
    (document.sections.iter().flat_map(|part| &part.paragraphs))
        .map(|paragraph| format!("{paragraph:?}").matches(&name).count())
        .sum()
}

#[test]
fn each_object_of_the_form_is_through_after_saving_as_hwp() {
    let before = parse_document(FORM).unwrap();
    let through = count(&before, "Through");
    assert!(through > 300, "{through}");

    let form = DocumentCore::from_bytes(FORM).unwrap();
    let saved = form.export_hwp_with_adapter().unwrap();
    let after = parse_document(&saved).unwrap();
    assert_eq!(count(&after, "Through"), through);
    assert_eq!(count(&after, "Square"), count(&before, "Square"));
}

#[test]
fn only_a_file_with_such_an_object_gets_the_private_stream() {
    let form = DocumentCore::from_bytes(FORM).unwrap();
    assert!(has_stream(&form.export_hwp_with_adapter().unwrap()));
    for bytes in OTHER {
        let core = DocumentCore::from_bytes(bytes).unwrap();
        assert!(!has_stream(&core.export_hwp_with_adapter().unwrap()));
    }
}
