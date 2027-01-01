//! An empty field shows its guide text on the screen only. It pushes the text behind it to the right, and the end of this text
//! was outside the cell. Now the end of the guide gives way. The lines, the rows and the pages are those of a print.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::hidden;
use nothing_lost::{lost_letters, open, proof, Pages};
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

const FORM: &str = "samples/issue1893_clickhere_field_roundtrip.hwpx";

/// Each text of the first page with its left, its top and its right side.
fn texts(doc: &HwpDocument) -> Vec<(String, [f64; 3])> {
    fn add(node: &RenderNode, all: &mut Vec<(String, [f64; 3])>) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            let area = node.bbox;
            all.push((
                run.text.trim().to_string(),
                [area.x, area.y, area.x + area.width],
            ));
        }
        node.children.iter().for_each(|child| add(child, all));
    }
    let mut all = Vec::new();
    add(&doc.build_page_render_tree(0).unwrap().root, &mut all);
    all
}

/// The cell ends at 236 px and has space for the text `사실 요지`, but not for the guide text `피의/입건전조사` before it.
#[test]
fn a_guide_gives_way_to_the_label_behind_it() {
    let doc = open(FORM);
    assert!(hidden(&doc, true).is_empty(), "{:?}", hidden(&doc, true));
    let all = texts(&doc);
    let (_, label) = all.iter().find(|(text, _)| text == "사실 요지").unwrap();
    assert!(label[2] < 236.0, "{label:?}");
}

/// The third row of the receipt has four fields and a text behind each of them. In the print of Hancom's program it has one
/// line, as the row above it.
#[test]
fn a_guide_does_not_make_its_row_higher() {
    let doc = open("samples/issue-986-receipt.hwp");
    let all = texts(&doc);
    let top = |word: &str| all.iter().find(|(text, _)| text == word).unwrap().1[1];
    let tops = ["부터", "까지", "야간", "공휴일"].map(top);
    assert!(tops.iter().all(|y| (y - tops[0]).abs() < 0.5), "{tops:?}");
    assert!(hidden(&doc, true).is_empty(), "{:?}", hidden(&doc, true));
}

/// Forms with many fields: a form of the police, a form about ships, a receipt, a plan and an announcement.
#[test]
fn text_in_a_form_stays_visible_after_an_edit() {
    for path in [
        FORM,
        "samples/issue6862/2249811-vessel-collision-analysis-form.hwp",
        "samples/issue-986-receipt.hwp",
        "samples/biz_plan.hwp",
        "samples/issue8864/36338125-bottom-fixed-table-margin.hwpx",
    ] {
        let mut doc = open(path);
        let paragraphs = &doc.document().sections[0].paragraphs;
        let is_table = |control: &_| matches!(control, rhwp::model::control::Control::Table(_));
        let place = paragraphs.iter().enumerate().find_map(|(para, paragraph)| {
            Some((para, paragraph.controls.iter().position(is_table)?))
        });
        let (para, table) = place.unwrap();
        proof(path, &mut doc, Pages::Count, |doc| {
            doc.insert_text_in_cell_native(0, para, table, 0, 0, 0, "가1☎")
                .unwrap();
        });
    }
}
