//! The text in new documents, tables, text boxes, headers and footers is left-aligned. The way of Hancom's program is an option.
use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::ShapeObject;
use rhwp::model::style::Alignment;

fn alignment(doc: &DocumentCore, paragraph: &Paragraph) -> Alignment {
    doc.document().doc_info.para_shapes[usize::from(paragraph.para_shape_id)].alignment
}

fn blank() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

fn blank_of_hancom() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.set_new_text_alignment_native(None);
    doc.create_blank_document_native().unwrap();
    doc
}

/// All alignments of the text in the objects of the body, also in nested tables.
fn in_objects(doc: &DocumentCore, paragraphs: &[Paragraph]) -> Vec<Alignment> {
    let mut found = Vec::new();
    for control in paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
        let inner: Vec<&[Paragraph]> = match control {
            Control::Table(table) => (table.cells.iter())
                .map(|cell| &cell.paragraphs[..])
                .collect(),
            Control::Shape(shape) => match shape.as_ref() {
                ShapeObject::Rectangle(shape) => (shape.drawing.text_box.iter())
                    .map(|text| &text.paragraphs[..])
                    .collect(),
                _ => Vec::new(),
            },
            Control::Header(header) => vec![&header.paragraphs],
            Control::Footer(footer) => vec![&footer.paragraphs],
            _ => Vec::new(),
        };
        for paragraphs in inner {
            found.extend(paragraphs.iter().map(|paragraph| alignment(doc, paragraph)));
            found.extend(in_objects(doc, paragraphs));
        }
    }
    found
}

/// A table of each kind, a text box, a header and a footer.
fn add_objects(doc: &mut DocumentCore) {
    doc.create_table_native(0, 0, 0, 2, 2).unwrap();
    let last = doc.document().sections[0].paragraphs.len() - 1;
    doc.create_table_ex_native(0, last, 0, 1, 2, true, None, None)
        .unwrap();
    let is_table =
        |paragraph: &Paragraph| matches!(paragraph.controls.last(), Some(Control::Table(_)));
    let first = doc.document().sections[0]
        .paragraphs
        .iter()
        .position(is_table)
        .unwrap();
    let control = doc.document().sections[0].paragraphs[first].controls.len() - 1;
    let path = [(control, 0, 0)];
    doc.create_table_in_cell_by_path_native(0, first, &path, 0, 1, 1, None, None, true)
        .unwrap();
    doc.create_shape_control_native(
        0,
        last,
        0,
        9000,
        5000,
        0,
        0,
        false,
        "InFrontOfText",
        "textbox",
        false,
        false,
        &[],
    )
    .unwrap();
    doc.create_header_footer_native(0, true, 0).unwrap();
    doc.create_header_footer_native(0, false, 0).unwrap();
}

#[test]
fn a_new_document_and_its_new_objects_are_left_aligned() {
    let mut doc = blank();
    add_objects(&mut doc);
    let is_left = |doc: &DocumentCore| {
        let shapes = &doc.document().doc_info.para_shapes;
        assert!(shapes
            .iter()
            .all(|shape| shape.alignment != Alignment::Justify));
        let found = in_objects(doc, &doc.document().sections[0].paragraphs);
        assert!(found.len() >= 10, "{found:?}");
        assert!(
            found.iter().all(|alignment| *alignment == Alignment::Left),
            "{found:?}"
        );
    };
    is_left(&doc);
    is_left(&DocumentCore::from_bytes(&doc.export_hwp_native().unwrap()).unwrap());
    is_left(&DocumentCore::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap());
}

#[test]
fn an_existing_document_keeps_its_text_and_gets_left_aligned_objects() {
    let mut doc =
        DocumentCore::from_bytes(&blank_of_hancom().export_hwp_native().unwrap()).unwrap();
    add_objects(&mut doc);
    let paragraphs = &doc.document().sections[0].paragraphs;
    assert_eq!(alignment(&doc, &paragraphs[0]), Alignment::Justify);
    let found = in_objects(&doc, paragraphs);
    assert!(
        found.iter().all(|alignment| *alignment == Alignment::Left),
        "{found:?}"
    );
}

#[test]
fn the_way_of_hancoms_program_is_an_option() {
    let mut doc = blank_of_hancom();
    add_objects(&mut doc);
    let found = in_objects(&doc, &doc.document().sections[0].paragraphs);
    assert!(
        found
            .iter()
            .all(|alignment| *alignment == Alignment::Justify),
        "{found:?}"
    );
}
