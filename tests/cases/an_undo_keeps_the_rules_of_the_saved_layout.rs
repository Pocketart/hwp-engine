//! A section of an opened HWP file follows the rules for its saved layout until an edit moves
//! its text in a way that these rules do not know. An undo gives back the section with its old
//! mark. The restore itself is not an edit, so it must not change this mark.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::wasm_api::HwpDocument;

const FILES: [&str; 4] = [
    "samples/el-school-001.hwp",
    "samples/hwp-multi-001.hwp",
    "samples/issue1835_tac_stale_height.hwp",
    "samples/issue5866/memo_field_hwp5.hwp",
];

/// The pages without the count of full restores, which is in the keys of the pictures.
fn pages(doc: &HwpDocument) -> Vec<String> {
    let page = |page| {
        let tree = doc.get_page_layer_tree_native(page).unwrap();
        let mut parts = tree.split("bin:");
        let mut text = parts.next().unwrap().to_string();
        for part in parts {
            text.push_str("bin:");
            text.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
        }
        text
    };
    (0..doc.page_count()).map(page).collect()
}

fn marks(doc: &HwpDocument) -> Vec<bool> {
    let sections = doc.document().sections.iter();
    sections.map(|section| section.layout_edited()).collect()
}

#[test]
fn undo_and_redo_of_a_return_give_the_pages_from_before() {
    let mut saved_rules = 0;
    for file in FILES {
        let bytes = std::fs::read(format!("{}/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut doc = HwpDocument::from_bytes(&bytes).unwrap();
        let mut places = Vec::new();
        for (s, section) in doc.document().sections.iter().enumerate() {
            for (p, para) in section.paragraphs.iter().enumerate() {
                if para.text.chars().count() >= 8 && para.controls.is_empty() {
                    places.push((s, p));
                }
            }
        }
        // The first edit of a file always needs the full work.
        let (s, p) = places[0];
        doc.insert_text_native(s, p, 1, "가").unwrap();

        let (s, p) = places[places.len() / 2];
        let before = doc.save_snapshot_native();
        let (original, original_marks) = (pages(&doc), marks(&doc));
        doc.split_paragraph_native(s, p, 4, None).unwrap();
        let after = doc.save_snapshot_native();
        let (edited, edited_marks) = (pages(&doc), marks(&doc));
        assert!(original != edited, "{file}: no change");
        saved_rules += usize::from(!original_marks[s]);

        for round in 0..2 {
            doc.restore_snapshot_native(before).unwrap();
            assert_eq!(marks(&doc), original_marks, "{file}: undo {round}");
            assert!(pages(&doc) == original, "{file}: pages of undo {round}");
            doc.restore_snapshot_native(after).unwrap();
            assert_eq!(marks(&doc), edited_marks, "{file}: redo {round}");
            assert!(pages(&doc) == edited, "{file}: pages of redo {round}");
        }
    }
    assert!(saved_rules > 0, "no file tests the saved rules");
}
