//! A snapshot for undo copies only the paragraphs that changed after the snapshot before it.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_snapshot_paragraphs_copied;
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;

const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";

fn document(paragraphs: usize) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..paragraphs {
        let text = WORDS.repeat(1 + para * 5 % 4);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    doc.create_table_ex_native(0, 4, 0, 3, 3, false, None, None)
        .unwrap();
    doc
}

fn copies(doc: &mut HwpDocument) -> (u32, u64) {
    let before = thread_snapshot_paragraphs_copied();
    let id = doc.save_snapshot_native();
    (id, thread_snapshot_paragraphs_copied() - before)
}

fn bytes(doc: &HwpDocument) -> (Vec<u8>, Vec<u8>) {
    (
        doc.export_hwp_native().unwrap(),
        doc.export_hwpx_native().unwrap(),
    )
}

fn table_of(doc: &HwpDocument) -> usize {
    doc.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
        .unwrap()
}

#[test]
fn a_snapshot_copies_the_changed_paragraphs() {
    for paragraphs in [20, 80] {
        let mut doc = document(paragraphs);
        let all = doc.document().sections[0].paragraphs.len() as u64;
        assert_eq!(copies(&mut doc).1, all);
        assert_eq!(copies(&mut doc).1, 0);
        doc.insert_text_native(0, 2, 1, "x").unwrap();
        assert_eq!(copies(&mut doc).1, 1);
        // The two halves are new. All later paragraphs only move.
        doc.split_paragraph_native(0, 2, 5, None).unwrap();
        assert_eq!(copies(&mut doc).1, 2);
        doc.delete_range_native(0, 0, 2, 2, 1, None).unwrap();
        assert_eq!(copies(&mut doc).1, 1);
        let host = table_of(&doc);
        doc.insert_table_row_native(0, host, 0, 1, true).unwrap();
        assert_eq!(copies(&mut doc).1, 1);
        // Two places at the same time.
        let last = doc.document().sections[0].paragraphs.len() - 2;
        doc.insert_text_native(0, 0, 0, "y").unwrap();
        doc.insert_text_native(0, last, 0, "z").unwrap();
        assert_eq!(copies(&mut doc).1, 2);
    }
}

/// Each snapshot has its own content, also after more edits, undo, and the removal of others.
#[test]
fn a_restored_document_is_equal_to_the_original() {
    let mut doc = document(12);
    let mut saved = Vec::new();
    for step in 0..8 {
        let original = bytes(&doc);
        saved.push((doc.save_snapshot_native(), original));
        let host = table_of(&doc);
        match step % 4 {
            0 => doc.split_paragraph_native(0, 1, 3, None),
            1 => doc.insert_table_row_native(0, host, 0, 0, false),
            2 => doc.insert_text_in_cell_native(0, host, 0, 1, 0, 0, WORDS),
            _ => doc.apply_char_format_native(0, 0, 1, 5, r#"{"bold":true}"#),
        }
        .unwrap();
    }
    for index in [7, 0, 3, 3, 6, 1, 5] {
        let (id, original) = &saved[index];
        doc.restore_snapshot_native(*id).unwrap();
        assert!(bytes(&doc) == *original, "snapshot {index}");
        // An edit of the restored document does not change the snapshot.
        doc.split_paragraph_native(0, 0, 2, None).unwrap();
        doc.save_snapshot_native();
    }
    for index in [4, 0, 7] {
        doc.discard_snapshot_native(saved[index].0);
        assert!(doc.restore_snapshot_native(saved[index].0).is_err());
    }
    for index in [6, 1, 2, 3, 5] {
        let (id, original) = &saved[index];
        doc.restore_snapshot_native(*id).unwrap();
        assert!(bytes(&doc) == *original, "snapshot {index} after a removal");
    }
}

/// The same for documents of Hancom's program, which also have original bytes and pictures.
#[test]
fn a_restored_sample_is_equal_to_the_original() {
    std::thread::scope(|scope| {
        for name in [
            "samples/k-water-rfp-2024.hwp",
            "samples/issue1949_giant_cell_nested_tables_perf.hwp",
        ] {
            scope.spawn(move || {
                let data = std::fs::read(name).unwrap();
                let mut doc = HwpDocument::from_bytes(&data).unwrap();
                let mut saved = Vec::new();
                for step in 0..3 {
                    let original = doc.export_hwp_native().unwrap();
                    let (id, copied) = copies(&mut doc);
                    if step == 2 {
                        assert!(copied <= 2, "{name}: {copied} copies");
                    }
                    saved.push((id, original));
                    doc.split_paragraph_native(0, 0, 0, None).unwrap();
                }
                for (id, original) in saved.iter().rev() {
                    doc.restore_snapshot_native(*id).unwrap();
                    assert!(
                        doc.export_hwp_native().unwrap() == *original,
                        "{name}: {id}"
                    );
                }
            });
        }
    });
}
