//! A paste returns the place after its content. To delete from the caret to this place brings the paragraph back, also
//! with a note or a picture beside the caret.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::DocumentCore;
use serde_json::Value;

fn blank(text: &str) -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_text_native(0, 0, 0, text).unwrap();
    core
}

fn put_picture(core: &mut DocumentCore, para: usize, at: usize) {
    let picture = include_bytes!("../../assets/logo/logo-16.png");
    core.insert_picture_native(
        0,
        para,
        at,
        &[],
        picture,
        4000,
        3000,
        16,
        16,
        "png",
        "",
        None,
        None,
    )
    .unwrap();
}

/// The text and the objects of each paragraph, with their places.
fn content(core: &DocumentCore) -> Vec<(String, Vec<(&'static str, usize)>)> {
    (core.document().sections[0].paragraphs.iter())
        .map(|para| {
            let length = para.text.chars().count();
            let positions = para.control_text_positions();
            let objects = (para
                .controls
                .iter()
                .zip(positions.iter().map(|at| *at.min(&length))))
            .filter_map(|(control, at)| match control {
                Control::Picture(_) => Some(("picture", at)),
                Control::Table(_) => Some(("table", at)),
                Control::Footnote(_) => Some(("note", at)),
                _ => None,
            })
            .collect();
            (para.text.clone(), objects)
        })
        .collect()
}

fn paste(core: &mut DocumentCore, para: usize, at: usize) -> [usize; 3] {
    let end: Value =
        serde_json::from_str(&core.paste_internal_native(0, para, at).unwrap()).unwrap();
    ["paraIdx", "charOffset", "objectsAfter"].map(|key| end[key].as_u64().unwrap() as usize)
}

#[test]
fn a_paste_after_an_object_in_the_line_goes_to_the_caret() {
    let mut core = blank("가나다라마");
    core.insert_footnote_native(0, 0, 1).unwrap();
    core.split_paragraph_native(0, 0, 6, None).unwrap();
    core.insert_text_native(0, 1, 0, "첫째").unwrap();
    core.split_paragraph_native(0, 1, 2, None).unwrap();
    core.insert_text_native(0, 2, 0, "둘째").unwrap();
    let before = content(&core);
    core.copy_selection_native(0, 1, 0, 2, 2).unwrap();

    let [para, at, objects] = paste(&mut core, 0, 3);
    assert_eq!((para, at, objects), (1, 2, 0));
    assert_eq!(content(&core)[0], ("가나다첫째".into(), vec![("note", 1)]));
    assert_eq!(content(&core)[1], ("둘째라마".into(), vec![]));
    core.delete_range_native(0, 0, 3, para, at, None).unwrap();
    assert_eq!(content(&core), before);
}

/// This paragraph has a control in front of the caret, and its paste is forty paragraphs long.
#[test]
fn forty_pasted_paragraphs_go_away_again() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/exam_kor.hwp");
    let mut core = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let paragraphs = &core.document().sections[0].paragraphs;
    let para = (40..paragraphs.len())
        .find(|&para| {
            let host = &paragraphs[para];
            host.text.chars().count() > 12
                && (host.controls.iter().zip(host.control_text_positions()))
                    .any(|(control, at)| control.is_logical_inline() && at < 8)
        })
        .expect("a paragraph with an object in the line");
    let last = paragraphs[para - 1].text.chars().count();
    let before = content(&core);
    core.copy_selection_native(0, para - 40, 0, para - 1, last)
        .unwrap();
    let [end, at, _] = paste(&mut core, para, 9);
    assert_eq!(end, para + 39);
    core.delete_range_native(0, para, 9, end, at, None).unwrap();
    assert_eq!(content(&core), before);
}

/// The copied parts: text, several paragraphs, a table in the middle, a table at the end, and only a table.
#[test]
fn a_picture_behind_the_pasted_content_stays() {
    let mut source = blank("");
    source.split_paragraph_native(0, 0, 0, None).unwrap();
    source.insert_text_native(0, 1, 0, "첫째").unwrap();
    source.split_paragraph_native(0, 1, 2, None).unwrap();
    source.create_table_native(0, 2, 0, 2, 2).unwrap();
    source.insert_text_native(0, 3, 0, "셋째").unwrap();
    assert_eq!(content(&source)[2].1, [("table", 0)]);
    let ranges = [
        (1, 0, 1, 2),
        (1, 1, 3, 1),
        (1, 0, 3, 2),
        (1, 0, 2, 0),
        (2, 0, 2, 0),
    ];
    let bytes = source.export_hwp_native().unwrap();
    let mut broken = Vec::new();
    for (first, from, last, to) in ranges {
        for picture_at in [2, 4] {
            let mut core = DocumentCore::from_bytes(&bytes).unwrap();
            core.insert_text_native(0, 0, 0, "가나다라").unwrap();
            put_picture(&mut core, 0, picture_at);
            let before = content(&core);
            assert_eq!(before[0].1, [("picture", picture_at)]);

            core.copy_selection_native(0, first, from, last, to)
                .unwrap();
            let [para, at, objects] = paste(&mut core, 0, picture_at);
            let pasted = content(&core);
            assert_ne!(pasted, before);
            let result = core.delete_pasted_range_native(0, 0, picture_at, para, at, objects);
            let after = content(&core);
            // The layout after the edits is the layout of a new document.
            let new = DocumentCore::from_bytes(&core.export_hwp_native().unwrap()).unwrap();
            if objects != 1
                || pasted[para].1.last() != Some(&("picture", at))
                || after != before
                || content(&new) != before
                || new.page_count() != core.page_count()
            {
                let range = (first, from, last, to, picture_at);
                broken.push((range, para, at, objects, pasted, result.err(), after));
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn a_wrong_range_changes_nothing() {
    let mut core = blank("가나다");
    let before = content(&core);
    for (start, from, end, to) in [(0, 2, 0, 1), (0, 0, 0, 4), (0, 0, 1, 0), (1, 0, 1, 0)] {
        assert!(core
            .delete_pasted_range_native(0, start, from, end, to, 0)
            .is_err());
    }
    assert_eq!(content(&core), before);
}
