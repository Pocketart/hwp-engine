//! The plain text of a copy has the text in tables, text boxes and captions. Other programs read this text, and so
//! does a paste without the format.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use serde_json::Value;

fn new_document() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core
}

/// The paragraph and the number of a new table with these texts in its cells.
fn table(core: &mut DocumentCore, para: usize, rows: u16, texts: &[&str]) -> (usize, usize) {
    let columns = texts.len() as u16 / rows;
    let made = core.create_table_native(0, para, 0, rows, columns).unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    let place = (
        made["paraIdx"].as_u64().unwrap() as usize,
        made["controlIdx"].as_u64().unwrap() as usize,
    );
    for (cell, text) in texts.iter().enumerate() {
        core.insert_text_in_cell_native(0, place.0, place.1, cell, 0, 0, text)
            .unwrap();
    }
    place
}

#[test]
fn text_with_a_table_keeps_the_text_of_the_cells() {
    let mut core = new_document();
    core.insert_text_native(0, 0, 0, "Before").unwrap();
    core.split_paragraph_native(0, 0, 6, None).unwrap();
    let (para, control) = table(&mut core, 1, 2, &["A", "B", "C", "D"]);
    let last = core.document().sections[0].paragraphs.len() - 1;
    core.insert_text_native(0, last, 0, "After").unwrap();
    // A table in a cell is a part of the text of this cell.
    core.create_table_in_cell_by_path_native(
        0,
        para,
        &[(control, 3, 0)],
        1,
        1,
        2,
        None,
        None,
        true,
    )
    .unwrap();
    for (cell, text) in ["x", "y"].iter().enumerate() {
        let path = [(control, 3, 1), (0, cell, 0)];
        core.insert_text_in_cell_by_path(0, para, &path, 0, text)
            .unwrap();
    }

    core.copy_selection_native(0, 0, 0, last, 5).unwrap();
    let text = core.get_clipboard_text_native();
    assert_eq!(
        text.lines()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>(),
        ["Before", "A\tB", "C\tD", "x\ty", "After"]
    );

    // The selected table alone. The last cell has an empty paragraph after its table.
    core.copy_control_native(0, para, &[], control).unwrap();
    assert_eq!(core.get_clipboard_text_native(), "A\tB\nC\tD\nx\ty\n");
}

#[test]
fn text_with_a_text_box_keeps_the_text_of_the_box() {
    let mut core = new_document();
    core.insert_text_native(0, 0, 0, "Body").unwrap();
    let made = core
        .create_shape_control_native(
            0,
            0,
            4,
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
    let made: Value = serde_json::from_str(&made).unwrap();
    let para = made["paraIdx"].as_u64().unwrap() as usize;
    let control = made["controlIdx"].as_u64().unwrap() as usize;
    core.insert_text_in_cell_native(0, para, control, 0, 0, 0, "In the box")
        .unwrap();

    let last = core.document().sections[0].paragraphs.len() - 1;
    let length = core.document().sections[0].paragraphs[last]
        .text
        .chars()
        .count();
    core.copy_selection_native(0, 0, 0, last, length).unwrap();
    let text = core.get_clipboard_text_native();
    assert!(text.contains("Body"), "{text:?}");
    assert!(text.contains("In the box"), "{text:?}");

    core.copy_control_native(0, para, &[], control).unwrap();
    assert_eq!(core.get_clipboard_text_native(), "In the box");
}
