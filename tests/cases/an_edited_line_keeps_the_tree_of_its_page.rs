//! A letter in a plain line of the body puts its line into the tree that the page has. Relational:
//! a second document without a tree, which has to lay the page out, gives the same pages, carets,
//! selections and files. The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_page_tree_builds, thread_page_tree_lines_replaced};
use rhwp::document_core::native_interaction::{NativeTextPosition, NativeTextSelection};
use rhwp::DocumentCore;

const LINE: &str = "가나다 라마바 abc 사아자";

/// Lines of many kinds on the first page, with a table, a note and a header around them.
fn document() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..60 {
        doc.insert_text_native(0, para, 0, LINE).unwrap();
        doc.split_paragraph_native(0, para, LINE.chars().count(), None)
            .unwrap();
    }
    let paragraph = |doc: &mut DocumentCore, para, format: &str| {
        doc.apply_para_format_native(0, para, format).unwrap();
    };
    paragraph(&mut doc, 2, r#"{"alignment":"center"}"#);
    paragraph(&mut doc, 3, r#"{"alignment":"right"}"#);
    paragraph(&mut doc, 4, r#"{"alignment":"distribute"}"#);
    paragraph(&mut doc, 5, r#"{"marginLeft":2000,"indent":1500}"#);
    paragraph(&mut doc, 6, r#"{"headType":"Outline","paraLevel":0}"#);
    paragraph(
        &mut doc,
        7,
        r##"{"fillType":"solid","fillColor":"#ffee88"}"##,
    );
    let letters = |doc: &mut DocumentCore, para, from, to, format: &str| {
        doc.apply_char_format_native(0, para, from, to, format)
            .unwrap();
    };
    letters(&mut doc, 8, 2, 6, r#"{"bold":true}"#);
    letters(&mut doc, 9, 0, 9, r#"{"fontSize":2000}"#);
    letters(&mut doc, 10, 4, 9, r#"{"fontSize":1600,"italic":true}"#);
    letters(&mut doc, 11, 0, 15, r#"{"underlineType":"Bottom"}"#);
    letters(&mut doc, 12, 3, 8, r##"{"shadeColor":"#88ff88"}"##);
    letters(&mut doc, 13, 1, 9, r#"{"strikethrough":true}"#);
    letters(&mut doc, 14, 1, 9, r#"{"superscript":true}"#);
    doc.insert_footnote_native(0, 20, 2).unwrap();
    doc.create_table_ex_native(0, 16, 0, 3, 2, false, None, None)
        .unwrap();
    doc
}

fn draw(doc: &DocumentCore) -> Vec<(String, String)> {
    (0..doc.page_count())
        .map(|page| {
            (
                doc.get_page_layer_tree_native(page).unwrap(),
                doc.render_page_svg_native(page).unwrap(),
            )
        })
        .collect()
}

/// The caret at every place of a paragraph, and the marks of a selection up to there.
fn carets(doc: &DocumentCore, paragraph: usize) -> Vec<String> {
    let text = &doc.document().sections[0].paragraphs[paragraph].text;
    let place = |scalar_offset| NativeTextPosition {
        section: 0,
        paragraph: paragraph as u32,
        scalar_offset,
        cell_path: vec![],
    };
    (0..=text.chars().count() as u32)
        .map(|at| {
            let selection = NativeTextSelection {
                anchor: place(0),
                focus: place(at),
            };
            format!(
                "{:?} {:?}",
                doc.native_caret_rect(&place(at)),
                doc.native_selection_rects(&selection)
            )
        })
        .collect()
}

/// The two documents: one draws after every change, the other forgets what it has drawn.
struct Pair(DocumentCore, DocumentCore);

impl Pair {
    fn new() -> Self {
        let pair = Self(document(), document());
        assert!(pair.0.page_count() > 1);
        assert!(draw(&pair.0) == draw(&pair.1));
        pair
    }

    /// Returns whether the tree of the page was kept.
    fn replace(&mut self, para: usize, at: usize, count: usize, text: &str) -> bool {
        self.1.clear_render_caches();
        let (kept, builds) = (thread_page_tree_lines_replaced(), thread_page_tree_builds());
        let reply = self
            .0
            .replace_body_text_local_native(0, para, at, count, text)
            .unwrap();
        let caret = self.0.get_cursor_rect_native(0, para, at).unwrap();
        let kept = thread_page_tree_lines_replaced() > kept;
        if kept {
            assert_eq!(thread_page_tree_builds(), builds, "{para}: {reply}");
        }
        let without = thread_page_tree_lines_replaced();
        let full = self
            .1
            .replace_body_text_local_native(0, para, at, count, text)
            .unwrap();
        assert_eq!(thread_page_tree_lines_replaced(), without);
        assert!(!full.contains("focusedPagePatch"));
        assert!(kept || !reply.contains("focusedPagePatch"));
        assert_eq!(caret, self.1.get_cursor_rect_native(0, para, at).unwrap());
        // An edit that moves others leaves the breaking of pages to its caller.
        self.0.repaginate_if_needed();
        self.1.repaginate_if_needed();
        self.compare(&format!("{para}:{at} -{count} {text:?}, {reply}"), para);
        kept
    }

    fn compare(&self, change: &str, para: usize) {
        for (page, (kept, full)) in draw(&self.0).iter().zip(&draw(&self.1)).enumerate() {
            assert!(kept.0 == full.0, "layers of page {page} after {change}");
            assert!(kept.1 == full.1, "page {page} after {change}");
        }
        for para in [para, para + 1] {
            assert_eq!(carets(&self.0, para), carets(&self.1, para), "{change}");
        }
    }

    fn compare_files(&self) {
        assert!(self.0.export_hwp_native().unwrap() == self.1.export_hwp_native().unwrap());
        assert!(self.0.export_hwpx_native().unwrap() == self.1.export_hwpx_native().unwrap());
    }
}

#[test]
fn letters_in_lines_of_every_kind_give_the_page_of_a_new_tree() {
    let mut pair = Pair::new();
    let mut kept = [0; 24];
    for (para, kept) in kept.iter_mut().enumerate() {
        // In the middle, another script, at a change of style, the end, and away again.
        for (at, count, text) in [
            (2, 0, "하"),
            (3, 0, "x"),
            (3, 1, ""),
            (6, 2, "1 나"),
            (LINE.chars().count(), 0, "."),
            (4, 0, "👍"),
            (5, 0, "e\u{301}"),
        ] {
            let text_before = &pair.0.document().sections[0].paragraphs[para].text;
            if at + count <= text_before.chars().count() {
                *kept += usize::from(pair.replace(para, at, count, text));
            }
        }
    }
    eprintln!("edits of each line that kept the page: {kept:?}");
    assert!([1, 2, 3, 8].iter().all(|&para| kept[para] >= 5), "{kept:?}");
    pair.compare_files();
}

#[test]
fn a_korean_letter_that_is_being_composed_keeps_the_page() {
    let mut pair = Pair::new();
    for (count, text) in [
        (0, "ㅎ"),
        (1, "하"),
        (1, "한"),
        (1, "하"),
        (1, "하느"),
        (2, "하늘"),
    ] {
        assert!(pair.replace(1, 4, count, text), "{text}");
    }
    pair.compare_files();
}

#[test]
fn a_kept_page_is_right_after_undo_redo_and_changes_of_structure() {
    let mut pair = Pair::new();
    let before = (pair.0.save_snapshot_native(), pair.1.save_snapshot_native());
    assert!(pair.replace(1, 4, 0, "abc"));
    let after = (pair.0.save_snapshot_native(), pair.1.save_snapshot_native());
    let both = |pair: &mut Pair, name: &str, change: &dyn Fn(&mut DocumentCore, bool)| {
        change(&mut pair.0, false);
        pair.1.clear_render_caches();
        change(&mut pair.1, true);
        pair.compare(name, 1);
        assert!(pair.replace(1, 5, 0, "가"), "{name}");
        assert!(pair.replace(1, 5, 1, ""), "{name}");
    };
    both(&mut pair, "undo", &|doc, second| {
        doc.restore_snapshot_native(if second { before.1 } else { before.0 })
            .unwrap();
    });
    both(&mut pair, "redo", &|doc, second| {
        doc.restore_snapshot_native(if second { after.1 } else { after.0 })
            .unwrap();
    });
    both(&mut pair, "a new paragraph", &|doc, _| {
        doc.split_paragraph_native(0, 3, 5, None).unwrap();
    });
    both(&mut pair, "a row", &|doc, _| {
        let paragraphs = &doc.document().sections[0].paragraphs;
        let host = paragraphs
            .iter()
            .rposition(|para| {
                (para.controls.iter())
                    .any(|control| matches!(control, rhwp::model::control::Control::Table(_)))
            })
            .unwrap();
        doc.insert_table_row_native(0, host, 0, 0, true).unwrap();
    });
    both(&mut pair, "another font size", &|doc, _| {
        doc.apply_char_format_native(0, 1, 2, 4, r#"{"fontSize":1400}"#)
            .unwrap();
    });
    pair.compare_files();
}
