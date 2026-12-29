//! A letter composes and breaks its own paragraph, not the others of the section. Relational:
//! what is kept is compared with a second document that forgets everything before each change.
//! The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_paragraphs_broken, thread_paragraphs_composed};
use rhwp::DocumentCore;

const PARAGRAPHS: usize = 80;

/// Paragraphs with numbers and bullets, whose stored lines are compared with new ones.
fn document() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..PARAGRAPHS {
        let text = "가나다 라마바사 abc 12 ".repeat(3 + para * 5 % 11);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
        let head = ["None", "Outline", "Number"][para % 3];
        let format = format!(r#"{{"headType":"{head}","paraLevel":0}}"#);
        doc.apply_para_format_native(0, para, &format).unwrap();
    }
    doc
}

fn work(doc: &mut DocumentCore, para: usize) -> u64 {
    let count = || thread_paragraphs_broken() + thread_paragraphs_composed();
    let before = count();
    doc.insert_text_native(0, para, 3, "가").unwrap();
    count() - before
}

#[test]
fn a_letter_composes_and_breaks_only_its_own_paragraph() {
    let mut doc = document();
    work(&mut doc, 40);
    let kept = work(&mut doc, 40);
    doc.clear_render_caches();
    let complete = work(&mut doc, 40);
    eprintln!("paragraphs for a letter: {kept}, in a complete run: {complete}");
    assert!(complete >= PARAGRAPHS as u64 / 2, "{complete}");
    assert!(kept <= 8, "{kept} of {complete}");
}

#[test]
fn kept_paragraphs_are_those_of_a_complete_run() {
    let (mut kept, mut complete) = (document(), document());
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    for step in 0..60 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let (para, kind) = ((seed >> 20) as usize % 60, (seed >> 40) % 8);
        let change = |doc: &mut DocumentCore| match kind {
            0 => doc.split_paragraph_native(0, para, 5, None).is_ok(),
            1 => doc.merge_paragraph_native(0, para + 1).is_ok(),
            2 => doc.delete_text_native(0, para, 1, 2).is_ok(),
            3 => doc
                .apply_char_format_native(0, para, 0, 4, r#"{"fontSize":1500}"#)
                .is_ok(),
            4 => doc
                .apply_para_format_native(0, para, r#"{"marginLeft":3000}"#)
                .is_ok(),
            _ => doc.insert_text_native(0, para, 2, "라 a").is_ok(),
        };
        complete.clear_render_caches();
        assert_eq!(change(&mut kept), change(&mut complete));
        assert_eq!(kept.page_count(), complete.page_count(), "step {step}");
        for page in 0..kept.page_count() {
            assert!(
                kept.get_page_layer_tree_native(page).unwrap()
                    == complete.get_page_layer_tree_native(page).unwrap(),
                "step {step}: another page {page} after change {kind} at {para}"
            );
        }
    }
}
