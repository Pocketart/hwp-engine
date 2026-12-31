//! A new table continues on the next page, as in Hancom's program. If it does not, its last rows are on no page.
use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::table::{Table, TablePageBreak};

const ROWS: usize = 80;

fn blank() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

fn table(doc: &DocumentCore) -> &Table {
    (doc.document().sections[0].paragraphs.iter())
        .flat_map(|para| &para.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table.as_ref()),
            _ => None,
        })
        .unwrap()
}

/// The rows that no page shows. A row that starts below the end of the page counts too.
fn lost_rows(doc: &DocumentCore) -> Vec<usize> {
    let pages: Vec<String> = (0..doc.page_count())
        .map(|page| doc.get_page_text_layout_native(page).unwrap())
        .collect();
    let height = f64::from(doc.document().sections[0].section_def.page_def.height) / 75.0;
    (0..ROWS)
        .filter(|row| {
            let text = format!("row{row}.");
            !pages.iter().any(|page| {
                let page: serde_json::Value = serde_json::from_str(page).unwrap();
                (page["runs"].as_array().unwrap().iter())
                    .any(|run| run["text"] == text.as_str() && run["y"].as_f64().unwrap() < height)
            })
        })
        .collect()
}

fn check(doc: &DocumentCore) {
    let saved = [
        doc.export_hwp_native().unwrap(),
        doc.export_hwpx_native().unwrap(),
    ];
    let reopened = saved.map(|bytes| DocumentCore::from_bytes(&bytes).unwrap());
    for doc in std::iter::once(doc).chain(&reopened) {
        assert_eq!(lost_rows(doc), [0; 0], "rows on no page");
        assert!(doc.page_count() > 1);
        assert_eq!(table(doc).page_break, TablePageBreak::RowBreak);
        assert!(table(doc).repeat_header);
    }
}

#[test]
fn a_new_long_table_continues_on_the_next_page() {
    let mut doc = blank();
    doc.create_table_native(0, 0, 0, ROWS as u16, 1).unwrap();
    let para = (doc.document().sections[0].paragraphs.iter())
        .position(|para| (para.controls.iter()).any(|control| matches!(control, Control::Table(_))))
        .unwrap();
    let control = (doc.document().sections[0].paragraphs[para].controls.iter())
        .position(|control| matches!(control, Control::Table(_)))
        .unwrap();
    for row in 0..ROWS {
        doc.insert_text_in_cell_native(0, para, control, row, 0, 0, &format!("row{row}."))
            .unwrap();
    }
    check(&doc);
}
