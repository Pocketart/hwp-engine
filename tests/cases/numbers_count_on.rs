//! A new, moved or deleted object changes the numbers of the captions and the notes after it at once, and an undo brings
//! the old numbers back. They are always the ones that the file has after it is opened again.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::DocumentCore;
use rhwp::wasm_api::HwpDocument;
use std::collections::BTreeMap;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}
use nothing_lost::{numbers, rich, TABLE};

/// The places in the rich document: a paragraph of text before all objects, and the paragraphs of some objects.
const TEXT: usize = 40;
const FIRST_TABLE: usize = 41;
const LAST_TABLE: usize = 53;
const EQUATION: usize = 54;
const PICTURE: usize = 74;
const FOOTNOTE: usize = 48;
/// The random commands of one test.
const STEPS: usize = 24;

/// The numbers of the objects and of the notes, and the captions on the pages.
fn state(doc: &HwpDocument) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    let mut numbers = numbers(doc);
    numbers.retain(|kind, _| {
        ["Table", "Picture", "Equation", "Footnote", "Endnote"].contains(&kind.as_str())
    });
    let mut captions = Vec::new();
    for page in 0..doc.page_count() {
        let text = doc.extract_page_text_native(page).unwrap();
        let lines = text.lines().map(str::trim);
        let words = ["표 ", "그림 ", "수식 "];
        captions.extend(
            lines
                .filter(|line| words.iter().any(|word| line.starts_with(word)))
                .map(String::from),
        );
    }
    captions.sort();
    (numbers, captions)
}

/// The command changes numbers, and they are those of the opened file. Then the undo.
fn counts_on(name: &str, doc: &mut HwpDocument, act: impl FnOnce(&mut HwpDocument)) {
    let before = state(doc);
    let undo = doc.save_snapshot_native();
    act(doc);
    let after = state(doc);
    assert_ne!(after, before, "{name} changes no number");
    for bytes in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
        assert_eq!(
            after,
            state(&HwpDocument::from_bytes(&bytes).unwrap()),
            "{name}"
        );
    }
    doc.restore_snapshot_native(undo).unwrap();
    assert_eq!(state(doc), before, "{name}: undo");
}

fn png() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(4, 4)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

fn end_of(doc: &HwpDocument, para: usize) -> usize {
    doc.document().sections[0].paragraphs[para]
        .text
        .chars()
        .count()
}

#[test]
fn a_new_object_changes_the_numbers_after_it() {
    let mut doc = rich();
    counts_on("a table", &mut doc, |doc| {
        doc.create_table_native(0, TEXT, 0, 2, 2).unwrap();
    });
    counts_on("a table in the text", &mut doc, |doc| {
        doc.create_table_ex_native(0, TEXT, 0, 2, 2, true, None, None)
            .unwrap();
    });
    counts_on("a table in a cell", &mut doc, |doc| {
        doc.create_table_in_cell_by_path_native(0, TABLE, &[(0, 5, 0)], 0, 2, 2, None, None, true)
            .unwrap();
    });
    counts_on("a picture", &mut doc, |doc| {
        doc.insert_picture_native(
            0,
            TEXT,
            0,
            &[],
            &png(),
            3000,
            3000,
            4,
            4,
            "png",
            "",
            None,
            None,
        )
        .unwrap();
    });
    counts_on("a picture in the text", &mut doc, |doc| {
        doc.insert_picture_in_text_native(
            0,
            TEXT,
            &vec![],
            0,
            &png(),
            (900, 900),
            (4, 4),
            "png",
            "",
        )
        .unwrap();
    });
    counts_on("an equation", &mut doc, |doc| {
        doc.insert_equation_native(0, TEXT, 0, "a over b", 1000, 0)
            .unwrap();
    });
    counts_on("a table of a web page", &mut doc, |doc| {
        let html = "<p>one</p><table><tr><td>a</td><td>b</td></tr></table><p>two</p>";
        doc.paste_html_native(0, TEXT, 0, html).unwrap();
    });
}

#[test]
fn a_deleted_object_changes_the_numbers_after_it() {
    let mut doc = rich();
    counts_on("a table", &mut doc, |doc| {
        doc.delete_table_control_native(0, FIRST_TABLE, 0).unwrap();
    });
    counts_on("a picture", &mut doc, |doc| {
        doc.delete_picture_control_native(0, PICTURE, 0).unwrap();
    });
    counts_on("an equation", &mut doc, |doc| {
        doc.delete_equation_control_native(0, EQUATION, 0).unwrap();
    });
    counts_on("a selection", &mut doc, |doc| {
        let end = end_of(doc, FOOTNOTE);
        doc.delete_range_native(0, TEXT, 0, FOOTNOTE, end, None)
            .unwrap();
    });
    counts_on("a paragraph", &mut doc, |doc| {
        doc.delete_paragraph_native(0, LAST_TABLE).unwrap();
    });
    counts_on("a row with objects", &mut doc, |doc| {
        doc.delete_table_row_native(0, TABLE, 0, 0).unwrap();
    });
    counts_on("a column with objects", &mut doc, |doc| {
        doc.delete_table_column_native(0, TABLE, 0, 1).unwrap();
    });
    counts_on("the table in a cell", &mut doc, |doc| {
        let cells = DocumentCore::delete_range_in_cell_by_path_logical_native;
        cells(doc, 0, TABLE, &[(0, 1, 0)], 0, 0, 0, 1).unwrap();
    });
}

#[test]
fn a_divided_or_joined_table_changes_the_numbers_after_it() {
    let mut doc = rich();
    counts_on("a divided table", &mut doc, |doc| {
        doc.split_table_native(0, TABLE, 0, 1).unwrap();
    });
    doc.split_table_native(0, TABLE, 0, 1).unwrap();
    counts_on("a joined table", &mut doc, |doc| {
        doc.merge_table_with_next_native(0, TABLE, 0).unwrap();
    });
}

/// The editor keeps the text of a deletion in place of a copy of the document.
#[test]
fn the_undo_of_a_deletion_brings_the_numbers_back() {
    let mut doc = rich();
    let before = state(&doc);
    let end = end_of(&doc, FOOTNOTE);
    let kept = doc.capture_delete_range_native(0, TEXT, FOOTNOTE).unwrap();
    doc.delete_range_native(0, TEXT, 0, FOOTNOTE, end, None)
        .unwrap();
    assert_ne!(state(&doc), before);
    doc.restore_delete_fragment_native(kept).unwrap();
    assert_eq!(state(&doc), before);
}

/// Several commands in one step count one time at the end.
#[test]
fn several_commands_in_one_step_count_at_the_end() {
    let mut doc = rich();
    counts_on("a batch", &mut doc, |doc| {
        doc.begin_batch_native().unwrap();
        doc.delete_table_control_native(0, LAST_TABLE, 0).unwrap();
        doc.delete_table_control_native(0, FIRST_TABLE, 0).unwrap();
        doc.create_table_native(0, TEXT, 0, 2, 2).unwrap();
        doc.end_batch_native().unwrap();
    });
}

/// The numbers go on over the end of a section.
#[test]
fn the_next_section_counts_on() {
    let mut doc = rich();
    doc.split_section_native(0, EQUATION, 0).unwrap();
    counts_on("a table in the section before", &mut doc, |doc| {
        doc.delete_table_control_native(0, FIRST_TABLE, 0).unwrap();
    });
}

/// The numbers in all texts: of captions, notes and pages.
fn numbers_in_texts(doc: &HwpDocument) -> Vec<String> {
    let text = format!("{:?}", doc.document().sections);
    let parts = text.split("assigned_number: ").skip(1);
    parts
        .map(|part| part.chars().take_while(char::is_ascii_digit).collect())
        .collect()
}

/// A count gives the numbers that Hancom's program stored. One of these documents has a footnote in a caption, which the
/// next footnote does not count.
#[test]
fn an_object_at_the_end_changes_no_number_before_it() {
    let folder = std::path::Path::new("samples/contents_and_references");
    let files = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap());
    for path in files.map(|file| file.path()) {
        let mut doc = HwpDocument::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let before = (numbers(&doc), numbers_in_texts(&doc));
        assert!(!before.1.is_empty(), "{path:?}");
        let last = doc.document().sections[0].paragraphs.len() - 1;
        let end = end_of(&doc, last);
        doc.insert_equation_native(0, last, end, "a", 1000, 0)
            .unwrap();
        for bytes in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
            let opened = HwpDocument::from_bytes(&bytes).unwrap();
            assert_eq!(numbers_in_texts(&opened), before.1, "{path:?}");
        }
        let mut after = (numbers(&doc), numbers_in_texts(&doc));
        after.0.get_mut("Equation").unwrap().pop();
        after.0.retain(|_, list| !list.is_empty());
        assert_eq!(after, before, "{path:?}");
    }
}

/// A table in a line stands before the objects after it, and each letter keeps its look.
#[test]
fn a_new_table_in_a_line_moves_no_object_and_no_format() {
    use everything_in::letters_in;
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.insert_text_native(0, 0, 0, "one\ttwo").unwrap();
    doc.apply_char_format_native(0, 0, 0, 7, r#"{"bold":true}"#)
        .unwrap();
    doc.insert_text_native(0, 0, 7, "three").unwrap();
    doc.apply_char_format_native(0, 0, 7, 12, r#"{"bold":false}"#)
        .unwrap();
    doc.insert_equation_native(0, 0, 7, "a", 1000, 0).unwrap();
    let letters =
        |doc: &HwpDocument| letters_in(doc.document(), &doc.document().sections[0].paragraphs);
    let mut expected = letters(&doc);
    let at = expected
        .iter()
        .position(|one| one.starts_with('\t'))
        .unwrap();
    expected.insert(at, "{table}".into());
    doc.create_table_ex_native(0, 0, 3, 1, 1, true, None, None)
        .unwrap();
    assert_eq!(letters(&doc), expected);
}

/// A paragraph that keeps its number gets no new layout. The plan has 252 pages and 228 numbers.
#[test]
fn a_count_in_a_long_document_composes_only_the_changed_paragraphs() {
    use rhwp::diagnostics::perf_counters::thread_body_paragraphs_composed as composed;
    let path = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
    let mut doc = HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let paragraphs = &doc.document().sections[0].paragraphs;
    assert!(paragraphs.len() > 3000);
    let last = paragraphs
        .iter()
        .rposition(|para| para.controls.is_empty() && !para.text.is_empty())
        .unwrap();
    let before = (numbers(&doc), composed());
    doc.create_table_ex_native(0, last, 0, 2, 2, true, None, None)
        .unwrap();
    assert_ne!(numbers(&doc), before.0);
    doc.delete_table_control_native(0, last, 0).unwrap();
    assert_eq!(numbers(&doc), before.0);
    let count = composed() - before.1;
    assert!(count < 10, "{count} paragraphs");
}

/// The same row of random commands in each run. No letter and no object gets lost, the numbers are always those of the
/// opened file, and each undo brings back the document of before.
#[test]
fn random_commands_count_on_and_lose_nothing() {
    use everything_in::{difference, everything, letters_in};
    let letters =
        |doc: &HwpDocument| letters_in(doc.document(), &doc.document().sections[0].paragraphs);
    let mut doc = rich();
    let mut dice = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |limit: usize| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice >> 11) as usize % limit
    };
    for step in 0..STEPS {
        let before = (everything(doc.document()), state(&doc), letters(&doc));
        let count = doc.document().sections[0].paragraphs.len();
        // The first paragraph has the settings of the section.
        let para = 1 + below(count - 1);
        let offset = below(end_of(&doc, para) + 1);
        let undo = doc.save_snapshot_native();
        let (name, new) = match below(5) {
            0 => {
                doc.create_table_ex_native(0, para, offset, 2, 2, true, None, None)
                    .unwrap();
                (format!("a table at {para} {offset}"), Some("{table}"))
            }
            1 => {
                doc.insert_footnote_native(0, para, offset).unwrap();
                (format!("a note at {para} {offset}"), Some("{footnote}"))
            }
            2 => {
                let (png, size, pixels) = (png(), (900, 900), (4, 4));
                let in_text = DocumentCore::insert_picture_in_text_native;
                in_text(
                    &mut doc,
                    0,
                    para,
                    &vec![],
                    offset,
                    &png,
                    size,
                    pixels,
                    "png",
                    "",
                )
                .unwrap();
                (format!("a picture at {para} {offset}"), Some("{picture}"))
            }
            _ => {
                let last = (para + below(6)).min(count - 1);
                // The editor counts an object in the text as a letter.
                let end = doc.get_logical_length(0, last as u32).unwrap() as usize;
                doc.copy_selection_logical_native(0, para, 0, last, end)
                    .unwrap();
                let cut = doc.delete_range_logical_native(0, para, 0, last, end);
                if cut.is_err() {
                    // The engine refuses a part of a link. Then nothing changes.
                    assert!(everything(doc.document()) == before.0, "{step}");
                    continue;
                }
                let to = 1 + below(doc.document().sections[0].paragraphs.len() - 1);
                doc.paste_internal_native(0, to, 0).unwrap();
                (format!("{para} to {last} cut and pasted at {to}"), None)
            }
        };
        let name = format!("command {step}, {name}");
        let mut expected = before.2.clone();
        expected.extend(new.map(String::from));
        // A cut in a link makes two links of it, so there can be more objects than before.
        let missing = &difference(&expected, &letters(&doc))["only before"];
        assert_eq!(missing, &serde_json::json!([]), "{name}");
        let after = (everything(doc.document()), state(&doc));
        for bytes in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
            let opened = HwpDocument::from_bytes(&bytes).unwrap();
            assert_eq!(state(&opened), after.1, "{name}");
        }
        let redo = doc.save_snapshot_native();
        doc.restore_snapshot_native(undo).unwrap();
        assert_eq!(everything(doc.document()), before.0, "{name}: undo");
        assert_eq!(state(&doc), before.1, "{name}: undo");
        doc.restore_snapshot_native(redo).unwrap();
        assert_eq!(everything(doc.document()), after.0, "{name}: redo");
        assert_eq!(state(&doc), after.1, "{name}: redo");
    }
}
