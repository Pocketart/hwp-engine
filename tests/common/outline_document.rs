// A new document with headings, for the tests of the table of contents and the cross references.
use rhwp::wasm_api::HwpDocument;

/// One paragraph for each line. `#` gives the first outline level, `##` the second.
pub fn document(lines: &[&str]) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    let mut end = 0;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            doc.split_paragraph_native(0, index - 1, end, None).unwrap();
        }
        let level = line.chars().take_while(|ch| *ch == '#').count();
        let text = line[level..].trim();
        end = text.chars().count();
        if !text.is_empty() {
            doc.insert_text_native(0, index, 0, text).unwrap();
        }
        let name = match level {
            0 => "바탕글".to_string(),
            level => format!("개요 {level}"),
        };
        let style = style(&doc, &name);
        doc.apply_style_native(0, index, style).unwrap();
    }
    doc
}

pub fn style(doc: &HwpDocument, name: &str) -> usize {
    doc.document()
        .doc_info
        .styles
        .iter()
        .position(|style| style.local_name == name)
        .unwrap()
}

/// The document after a save in each format.
pub fn saved(doc: &HwpDocument) -> [HwpDocument; 2] {
    [
        doc.export_hwpx_native().unwrap(),
        doc.export_hwp_native().unwrap(),
    ]
    .map(|bytes| HwpDocument::from_bytes(&bytes).unwrap())
}
