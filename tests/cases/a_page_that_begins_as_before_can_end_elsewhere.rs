//! After Enter a later page can begin with the same table as before and still hold other
//! paragraphs, because the table was cut in another row. Whoever stops breaking pages at the
//! first page that begins as before loses the end of the document. Relational: a new document
//! with the same content gives the same pages.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::table::TablePageBreak;
use rhwp::DocumentCore;

/// The paragraphs on a page, in order, from the public dump of its items.
fn paragraphs(doc: &DocumentCore, page: u32) -> Vec<usize> {
    let items = doc.dump_page_items(Some(page));
    let mut found: Vec<usize> = (items.split("pi=").skip(1))
        .filter_map(|rest| {
            let digits = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            rest[..digits].parse().ok()
        })
        .collect();
    found.dedup();
    found
}

fn document(lines_before: usize) -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..lines_before + 60 {
        doc.insert_text_native(0, para, 0, "가나다 라마바사")
            .unwrap();
        doc.split_paragraph_native(0, para, 8, None).unwrap();
    }
    doc.create_table_ex_native(0, lines_before, 0, 30, 2, false, None, None)
        .unwrap();
    let host = doc.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| (para.controls.iter()).any(|control| matches!(control, Control::Table(_))))
        .unwrap();
    for row in 0..30 {
        let text = "가나다 라마바사 아자차카 타파하 ".repeat(1 + row * 7 % 9);
        doc.insert_text_in_cell_by_path(0, host, &[(0, row * 2, 0)], 0, &text)
            .unwrap();
    }
    // Rows are cut at the end of a page, as in most documents.
    let mut model = doc.document().clone();
    for control in &mut model.sections[0].paragraphs[host].controls {
        if let Control::Table(table) = control {
            table.page_break = TablePageBreak::RowBreak;
        }
    }
    doc.set_document(model);
    doc
}

#[test]
fn enter_before_a_long_table_moves_everything_behind_it() {
    let mut proved = 0;
    for lines_before in 4..16 {
        let mut doc = document(lines_before);
        let before: Vec<_> = (0..doc.page_count()).map(|p| paragraphs(&doc, p)).collect();
        doc.split_paragraph_native(0, 1, 3, None).unwrap();
        let after: Vec<_> = (0..doc.page_count()).map(|p| paragraphs(&doc, p)).collect();
        let first = |page: &[Vec<usize>], p: usize| page.get(p)?.first().copied();
        let begins_as_before =
            (1..after.len()).find(|&p| first(&before, p).map(|para| para + 1) == first(&after, p));
        let moved = |page: &Vec<usize>| page.iter().map(|para| para + 1).collect::<Vec<_>>();
        if let Some(stop) = begins_as_before {
            let kept: Vec<_> = before[stop..].iter().map(moved).collect();
            proved += usize::from(kept != after[stop..]);
        }

        let mut new = DocumentCore::new_empty();
        new.set_document(doc.document().clone());
        assert_eq!(doc.page_count(), new.page_count(), "{lines_before}");
        for page in 0..doc.page_count() {
            assert!(
                doc.get_page_layer_tree_native(page).unwrap()
                    == new.get_page_layer_tree_native(page).unwrap(),
                "page {page} with {lines_before} lines before the table"
            );
        }
    }
    eprintln!("documents in which stopping there would be wrong: {proved}");
    assert!(proved > 0);
}
