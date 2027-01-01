//! An empty field shows its guide text on the screen only. It pushes the text behind it to the right, and the end of this text
//! was outside the cell. This text goes to one more line now, and the row becomes higher. A print does not change.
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

/// The cell is 158 px wide. The guide text `피의/입건전조사` has 128 px, and the text `사실 요지` comes after it.
#[test]
fn a_label_after_its_guide_goes_to_the_next_lines() {
    let doc = open(FORM);
    assert!(hidden(&doc, true).is_empty(), "{:?}", hidden(&doc, true));
    let all = texts(&doc);
    let find = |text: &str| all.iter().find(|(found, _)| found == text).unwrap().1;
    let (guide, first, second) = (find("피의/입건전조사"), find("사실"), find("요지"));
    assert!(
        first[1] > guide[1] + 10.0 && second[1] > first[1] + 10.0,
        "{guide:?} {first:?} {second:?}"
    );
    for text in [first, second] {
        assert!(
            (text[0] - guide[0]).abs() < 20.0 && text[2] < 236.0,
            "{guide:?} {text:?}"
        );
    }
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
