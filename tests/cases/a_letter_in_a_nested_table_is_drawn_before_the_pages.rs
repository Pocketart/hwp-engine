//! A letter in a table in a table is on its page before the pages are broken again. Relational:
//! while no line is added the page is the one of an ordinary edit, and once the pages are
//! settled all pages and files are. The document is made here.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::DocumentCore;

type Path = Vec<(usize, usize, usize)>;

/// Text around a table with a table in a table in it, which begins on the first page, and paths
/// to cells: first three with text alone, one at every depth, then the two that hold a table.
fn document() -> (DocumentCore, usize, Vec<Path>) {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..40 {
        doc.insert_text_native(0, para, 0, "가나다 라마바사 abc")
            .unwrap();
        doc.split_paragraph_native(0, para, 12, None).unwrap();
    }
    doc.create_table_ex_native(0, 12, 0, 3, 2, false, None, None)
        .unwrap();
    let host = doc.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| (para.controls.iter()).any(|control| matches!(control, Control::Table(_))))
        .unwrap();
    let mut paths = vec![vec![(0, 2, 0)]];
    for _ in 0..2 {
        let mut path = paths.last().unwrap().clone();
        doc.create_table_in_cell_by_path_native(0, host, &path, 0, 2, 2, None, None, true)
            .unwrap();
        path.push((0, 1, 0));
        paths.push(path);
    }
    let deepest = paths.pop().unwrap();
    let paths = [
        vec![vec![(0, 3, 0)], vec![(0, 2, 0), (0, 2, 0)], deepest],
        paths,
    ]
    .concat();
    for path in &paths {
        doc.insert_text_in_cell_by_path(0, host, path, 0, "나나 다")
            .unwrap();
    }
    (doc, host, paths)
}

fn draw(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

#[test]
fn the_page_shows_the_letter_at_once_at_every_depth() {
    let ((mut soon, host, paths), (mut full, ..)) = (document(), document());
    draw(&soon);
    for path in &paths[..3] {
        for (at, count, text) in [(1, 0, "ㅎ"), (1, 1, "하"), (1, 1, "한"), (2, 0, "x")] {
            let reply = soon
                .replace_text_in_cell_by_path_native_deferred_pagination(
                    0, host, path, at, count, text,
                )
                .unwrap();
            assert!(reply.contains(r#""cellFlowChanged":false"#), "{reply}");
            if count > 0 {
                full.delete_text_in_cell_by_path(0, host, path, at, count)
                    .unwrap();
            }
            full.insert_text_in_cell_by_path(0, host, path, at, text)
                .unwrap();
            assert!(draw(&soon) == draw(&full), "{path:?} {text}");
        }
    }
}

#[test]
fn settled_pages_are_those_of_ordinary_edits() {
    let ((mut soon, host, paths), (mut full, ..)) = (document(), document());
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    for step in 0..60 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let path = &paths[(seed >> 8) as usize % paths.len()];
        let long = "라마 바사 ".repeat(12);
        let text = ["가", "나 다", "", &long][(seed >> 16) as usize % 4];
        let count = (seed >> 24) as usize % 3 * usize::from(text.len() < 20);
        let done = soon
            .replace_text_in_cell_by_path_native_deferred_pagination(0, host, path, 1, count, text);
        // Drawn before the pages are settled, also when lines were added or taken away.
        draw(&soon);
        if done.is_ok() {
            if count > 0 {
                full.delete_text_in_cell_by_path(0, host, path, 1, count)
                    .unwrap();
            }
            if !text.is_empty() {
                full.insert_text_in_cell_by_path(0, host, path, 1, text)
                    .unwrap();
            }
        }
        // Other edits in between find an unsettled document.
        if step % 7 == 3 {
            for doc in [&mut soon, &mut full] {
                doc.insert_text_native(0, 2, 1, "바").unwrap();
            }
        }
        if step % 5 == 4 {
            soon.flush_deferred_pagination();
            assert!(draw(&soon) == draw(&full), "step {step}");
        }
    }
    soon.flush_deferred_pagination();
    assert!(draw(&soon) == draw(&full));
    assert!(soon.export_hwp_native().unwrap() == full.export_hwp_native().unwrap());
    assert!(soon.export_hwpx_native().unwrap() == full.export_hwpx_native().unwrap());
}

#[test]
fn an_opened_file_is_saved_with_the_letter() {
    let (mut made, host, paths) = document();
    let file = made.export_hwp_native().unwrap();
    for path in &paths[..3] {
        let mut soon = DocumentCore::from_bytes(&file).unwrap();
        let mut full = DocumentCore::from_bytes(&file).unwrap();
        // An unchanged section is written with the bytes that were read.
        assert!(soon.document().sections[0].raw_stream.is_some());
        soon.replace_text_in_cell_by_path_native_deferred_pagination(0, host, path, 1, 0, "ㅎ")
            .unwrap();
        full.insert_text_in_cell_by_path(0, host, path, 1, "ㅎ")
            .unwrap();
        let saved = soon.export_hwp_native().unwrap();
        assert!(
            saved
                != DocumentCore::from_bytes(&file)
                    .unwrap()
                    .export_hwp_native()
                    .unwrap(),
            "{path:?}"
        );
        assert!(saved == full.export_hwp_native().unwrap(), "{path:?}");
    }
}
