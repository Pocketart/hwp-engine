//! Undo and redo with a snapshot compose only the sections that the snapshot changes. The
//! oracle for the pages is a full rebuild of the same document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_body_paragraphs_composed;
use rhwp::error::HwpError;
use rhwp::model::control::Control;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::wasm_api::HwpDocument;

const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";

/// Makes the styles, lines, measurements and pages of the full document again. A change of the
/// fonts does this. The second change gives the first fonts back.
fn rebuild(doc: &mut HwpDocument) {
    let fonts = FontEnvironment::from_json(r#"{"id":"other","substitutions":{}}"#).unwrap();
    assert!(doc.set_font_environment(Some(fonts)).unwrap());
    assert!(doc.set_font_environment(None).unwrap());
}

/// Two sections. The first has a table. The second has `paragraphs` paragraphs and a picture.
fn document(paragraphs: usize) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..8 + paragraphs {
        let text = WORDS.repeat(1 + para * 5 % 4);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    doc.split_section_native(0, 8, 0).unwrap();
    doc.create_table_ex_native(0, 4, 0, 3, 3, false, None, None)
        .unwrap();
    let host = table_of(&doc);
    for cell in 0..9 {
        doc.insert_text_in_cell_native(0, host, 0, cell, 0, 0, &WORDS.repeat(1 + cell % 3))
            .unwrap();
    }
    insert_picture(&mut doc, 1).unwrap();
    doc
}

fn table_of(doc: &HwpDocument) -> usize {
    doc.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
        .unwrap()
}

fn insert_picture(doc: &mut HwpDocument, section: usize) -> Result<String, HwpError> {
    doc.insert_picture_native(
        section,
        0,
        0,
        &[],
        include_bytes!("../../assets/logo/logo-16.png"),
        4000,
        3000,
        16,
        16,
        "png",
        "picture",
        None,
        None,
    )
}

fn pages(doc: &HwpDocument) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

/// The pages after `restore`, and the number of paragraphs that it composed. The pages must be
/// those of a full rebuild.
fn restore(doc: &mut HwpDocument, id: u32, name: &str) -> (Vec<String>, u64) {
    let before = thread_body_paragraphs_composed();
    doc.restore_snapshot_native(id).unwrap();
    let composed = thread_body_paragraphs_composed() - before;
    let restored = pages(doc);
    rebuild(doc);
    assert!(
        restored == pages(doc),
        "{name}: other pages after a rebuild"
    );
    (restored, composed)
}

type Edit = (
    &'static str,
    fn(&mut HwpDocument) -> Result<String, HwpError>,
);

const EDITS: [Edit; 8] = [
    ("Return", |doc| doc.split_paragraph_native(0, 2, 5, None)),
    ("paste", |doc| {
        doc.copy_selection_native(0, 0, 2, 2, 4)?;
        doc.paste_internal_native(0, 1, 3)
    }),
    ("delete a range", |doc| {
        doc.delete_range_native(0, 0, 2, 2, 4, None)
    }),
    ("insert a row", |doc| {
        let host = table_of(doc);
        doc.insert_table_row_native(0, host, 0, 1, true)
    }),
    ("delete a row", |doc| {
        let host = table_of(doc);
        doc.delete_table_row_native(0, host, 0, 1)
    }),
    ("insert a column", |doc| {
        let host = table_of(doc);
        doc.insert_table_column_native(0, host, 0, 1, true)
    }),
    ("merge cells", |doc| {
        let host = table_of(doc);
        doc.merge_table_cells_native(0, host, 0, 0, 0, 1, 1)
    }),
    // The edit adds a letter shape to the document.
    ("a new letter shape", |doc| {
        doc.apply_char_format_native(0, 1, 1, 6, r#"{"fontSize":2700}"#)
    }),
];

#[test]
fn undo_and_redo_compose_only_the_changed_section() {
    let work = |paragraphs: usize| -> Vec<(u64, u64)> {
        let mut doc = document(paragraphs);
        // The state after a full layout, as after the document is opened.
        rebuild(&mut doc);
        EDITS
            .iter()
            .map(|(name, edit)| {
                let before = doc.save_snapshot_native();
                let original = pages(&doc);
                edit(&mut doc).unwrap_or_else(|error| panic!("{name}: {error}"));
                let after = doc.save_snapshot_native();
                let edited = pages(&doc);
                assert!(original != edited, "{name}: no change");
                let (undone, undo) = restore(&mut doc, before, name);
                assert!(undone == original, "{name}: undo gives other pages");
                let (redone, redo) = restore(&mut doc, after, name);
                assert!(redone == edited, "{name}: redo gives other pages");
                doc.restore_snapshot_native(before).unwrap();
                (undo, redo)
            })
            .collect()
    };
    let (few, many) = std::thread::scope(|scope| {
        let few = scope.spawn(|| work(4));
        let many = scope.spawn(|| work(60));
        (few.join().unwrap(), many.join().unwrap())
    });
    assert_eq!(few, many, "work for the section that did not change");
}

/// The undo of a removed style, and then a new style with the same number.
#[test]
fn a_new_style_after_an_undo_has_its_own_lines() {
    let mut doc = document(10);
    rebuild(&mut doc);
    for size in [2700, 1500, 3300] {
        let before = doc.save_snapshot_native();
        let props = format!(r#"{{"fontSize":{size}}}"#);
        doc.apply_char_format_native(0, 1, 1, 6, &props).unwrap();
        let host = table_of(&doc);
        doc.apply_char_format_in_cell_native(0, host, 0, 2, 0, 0, 5, &props)
            .unwrap();
        let edited = pages(&doc);
        rebuild(&mut doc);
        assert!(edited == pages(&doc), "{size}: other pages after a rebuild");
        restore(&mut doc, before, "undo of a style");
    }
}

/// These edits change more than the text of a section.
#[test]
fn other_changes_do_the_full_work() {
    let edits: [Edit; 4] = [
        ("a changed style", |doc| {
            assert!(doc.update_style_shapes(0, r#"{"fontSize":1700}"#, "{}"));
            Ok(String::new())
        }),
        ("a picture", |doc| insert_picture(doc, 0)),
        ("a new section", |doc| doc.split_section_native(0, 2, 0)),
        ("page margins", |doc| {
            doc.set_page_def_native(0, r#"{"marginLeft":12000}"#)
        }),
    ];
    let mut doc = document(30);
    rebuild(&mut doc);
    for (name, edit) in edits {
        let all = |doc: &HwpDocument| -> u64 {
            let sections = &doc.document().sections;
            sections.iter().map(|s| s.paragraphs.len() as u64).sum()
        };
        let before = doc.save_snapshot_native();
        let original = pages(&doc);
        edit(&mut doc).unwrap_or_else(|error| panic!("{name}: {error}"));
        let after = doc.save_snapshot_native();
        assert!(original != pages(&doc), "{name}: no change");
        let (undone, undo) = restore(&mut doc, before, name);
        assert!(undo >= all(&doc), "{name}: undo composed {undo}");
        // The key of a picture has the count of full restores.
        if !undone.concat().contains("bin:") {
            assert!(undone == original, "{name}: undo gives other pages");
        }
        let (_, redo) = restore(&mut doc, after, name);
        assert!(redo >= all(&doc), "{name}: redo composed {redo}");
        doc.restore_snapshot_native(before).unwrap();
    }
}
