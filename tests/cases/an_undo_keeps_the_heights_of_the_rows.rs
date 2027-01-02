//! After an undo, the pages are those of before the edit, also if the edit deleted a table.
//!
//! After an edit in a cell, a row keeps at least the height that it had in the opened file. Only the layout knew this
//! height, and it forgot the table together with its heights.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::of_each_page;
use rhwp::DocumentCore;

#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

#[test]
fn the_undo_of_a_deleted_table_gives_the_same_pages() {
    for (name, para, control) in [
        ("samples/issue8627/row461.hwp", 6, 0),
        ("samples/issue8627/row462.hwp", 6, 0),
        ("samples/issue8472/cell_picture_row_split.hwp", 6, 0),
        // The undo made the line of the other object in this paragraph as high as the line of the table.
        (
            "samples/issue3738/tac_sibling_shape_line_advance.hwpx",
            0,
            2,
        ),
    ] {
        let mut doc = DocumentCore::from_bytes(&std::fs::read(name).unwrap()).unwrap();
        doc.insert_text_in_cell_native(0, para, control, 0, 0, 0, "가")
            .unwrap();
        let pages = |doc: &DocumentCore| -> Vec<_> {
            let pages = of_each_page(doc, true);
            pages.into_iter().map(|page| page.all).collect()
        };
        let before = pages(&doc);
        let saved = doc.save_snapshot_native();
        doc.delete_table_control_native(0, para, control).unwrap();
        assert!(pages(&doc) != before, "{name}");
        doc.restore_snapshot_native(saved).unwrap();
        assert!(pages(&doc) == before, "{name}");
    }
}
