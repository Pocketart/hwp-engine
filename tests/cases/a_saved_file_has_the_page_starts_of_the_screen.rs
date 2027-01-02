//! After an edit, the saved file says where each page starts, as the files of Hancom's program do.
//!
//! The first line of a page has the place 0, or the space before its paragraph. A divided table has the height of its first
//! part. Before, the file had the page starts of the time before the edit, and the opened document had other pages.
//!
//! This engine also saves its own places in a private part of the file. These tests remove that part, so they read the same
//! as another program.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::of_each_page;
use rhwp::model::control::Control;
use rhwp::DocumentCore;

mod another_program {
    include!("../common/another_program.rs");
}

#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

/// A report whose text moves down by 14 lines.
fn moved(name: &str) -> DocumentCore {
    let mut doc = DocumentCore::from_bytes(&std::fs::read(name).unwrap()).unwrap();
    let paragraphs = &doc.document().sections[0].paragraphs;
    let first = (paragraphs.iter().position(|para| para.controls.is_empty())).unwrap();
    doc.begin_batch_native().unwrap();
    for _ in 0..14 {
        doc.split_paragraph_native(0, first, 0, None).unwrap();
    }
    doc.end_batch_native().unwrap();
    doc
}

/// The saved file as another program reads it.
fn for_another_program(doc: &DocumentCore) -> DocumentCore {
    let file = doc.export_hwp_with_adapter_snapshot().unwrap();
    DocumentCore::from_bytes(&another_program::without_our_part(file)).unwrap()
}

fn other_pages(one: &DocumentCore, two: &DocumentCore) -> Vec<usize> {
    let (one, two) = (of_each_page(one, true), of_each_page(two, true));
    let most = one.len().max(two.len());
    (0..most)
        .filter(|&page| one.get(page).map(|page| &page.all) != two.get(page).map(|page| &page.all))
        .collect()
}

/// For each page that starts with the first line of a paragraph: the section and the paragraph.
fn paragraphs_at_page_starts(doc: &DocumentCore) -> Vec<(usize, usize)> {
    let pages = doc.dump_page_items_json(None);
    let first = |page: &serde_json::Value| {
        let item = &page["columns"][0]["items"][0];
        let number = |value: &serde_json::Value| value.as_u64().unwrap() as usize;
        (item["kind"] == "fullParagraph")
            .then(|| (number(&page["section"]), number(&item["paraIndex"])))
    };
    (pages.as_array().unwrap().iter())
        .filter_map(first)
        .collect()
}

/// A letter in a cell in the middle of the report. After it, the layout of the screen has other rules than that of the file.
fn with_a_text_in_a_cell(doc: &mut DocumentCore) {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let half = paragraphs.len() / 2;
    let (table, control) = (half..paragraphs.len())
        .find_map(|para| {
            let is_table = |control: &Control| matches!(control, Control::Table(_));
            Some((para, paragraphs[para].controls.iter().position(is_table)?))
        })
        .unwrap();
    let text =
        "가나다라마바사아자차카타파하 가나다라마바사아자차카타파하 가나다라마바사아자차카타파하";
    doc.insert_text_in_cell_native(0, table, control, 0, 0, 0, text)
        .unwrap();
}

#[test]
fn a_long_report_keeps_all_its_pages() {
    let doc = moved("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    assert_eq!(doc.page_count(), 252);
    let opened = for_another_program(&doc);
    assert_eq!(other_pages(&doc, &opened), [] as [usize; 0]);
}

#[test]
fn each_page_of_a_long_report_starts_at_the_top() {
    let mut doc = moved("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    with_a_text_in_a_cell(&mut doc);
    let opened = for_another_program(&doc);
    // From the table on, the screen still ends a page where a page of the opened file ended, and it leaves out the space
    // above the first line of a page. The saved file has neither of these two faults.
    let other = other_pages(&doc, &opened);
    assert!(other.iter().all(|&page| page > 130), "{other:?}");
    assert_eq!(opened.page_count(), doc.page_count());

    let starts = paragraphs_at_page_starts(&doc);
    assert!(starts.len() > 100, "{}", starts.len());
    for (section, para) in starts {
        let para = &opened.document().sections[section].paragraphs[para];
        let shape = &opened.document().doc_info.para_shapes[usize::from(para.para_shape_id)];
        let place = para.line_segs[0].vertical_pos;
        // The file has two times the space.
        assert!(
            place == 0 || (place - shape.spacing_before / 2).abs() <= 2,
            "{place}: {}",
            para.text
        );
    }
}

#[test]
fn a_divided_table_has_the_height_of_its_first_part() {
    let doc = moved("samples/hwpctl_ParameterSetID_Item_v1.2.hwp");
    let opened = for_another_program(&doc);
    // The next table begins at page 54. It has a fault of its own.
    let wrong = other_pages(&doc, &opened);
    assert!(wrong.iter().all(|&page| page > 50), "{wrong:?}");

    // Paragraph 19 has a table with 28 rows. Its first 18 rows are on page 2, and the last of them only in part.
    let Control::Table(table) = &opened.document().sections[0].paragraphs[19].controls[0] else {
        panic!("no table");
    };
    let rows = table.get_row_heights();
    let first_part = table.common.height;
    assert!(rows[..17].iter().sum::<u32>() < first_part);
    assert!(first_part < rows[..18].iter().sum());
}
