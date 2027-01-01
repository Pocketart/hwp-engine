//! A page shows an equation and a form that float in a cell, at the place that Hancom's program gives them.
//!
//! The layout painted an equation in a cell only in a line of its text or without text, and a floating form never.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{hidden, make, Edit, Thing};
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

/// The places of the equations and forms on a page: left, top, right and bottom.
fn places(node: &RenderNode, found: &mut Vec<[f64; 4]>) {
    if matches!(
        node.node_type,
        RenderNodeType::Equation(_) | RenderNodeType::FormObject(_)
    ) {
        let area = node.bbox;
        found.push([area.x, area.y, area.x + area.width, area.y + area.height]);
    }
    node.children.iter().for_each(|child| places(child, found));
}

fn on_page(doc: &HwpDocument, page: u32) -> Vec<[f64; 4]> {
    let mut found = Vec::new();
    places(&doc.build_page_render_tree(page).unwrap().root, &mut found);
    found
}

/// The cell has `A/` and the equation `sqrt(B x C)` after it. In `pdf/issue5880/rowbreak_fragment_overfill-hwpx-2020.pdf`,
/// the equation starts 632 px from the left and has its middle 886 px from the top.
#[test]
fn an_equation_beside_the_text_of_a_cell() {
    for path in [
        "samples/issue5880/rowbreak_fragment_overfill.hwpx",
        "samples/issue6124/2737927_housing_evaluation_guideline.hwpx",
    ] {
        let doc = open(path);
        let found = on_page(&doc, 0);
        assert_eq!(found.len(), 1, "{path}: {found:?}");
        let [left, top, right, bottom] = found[0];
        assert!(
            (left - 631.0).abs() < 2.0 && right < 700.0,
            "{path}: {found:?}"
        );
        assert!(
            ((top + bottom) / 2.0 - 886.5).abs() < 2.0,
            "{path}: {found:?}"
        );
        assert_eq!(
            hidden(&doc, true).get(&Thing::Object("equation")),
            None,
            "{path}"
        );
    }
}

/// A new table takes the paragraph with its equation or form into a cell.
#[test]
fn a_new_table_keeps_the_equations_and_forms_of_its_text_on_the_page() {
    for path in [
        "samples/issue9670/equation-square.hwp",
        "samples/issue9670/equation-front.hwpx",
        "samples/issue9670/equation-behind.hwp",
        "samples/수식-문자처럼취급-아님.hwpx",
        "samples/hml/exambank_math_equations_min.hwp",
        "samples/hml/exambank_math_equations_min.hwpx",
        "samples/form-01.hwp",
        "samples/hwpx/form-02.hwpx",
        "samples/issue8166/form_checkbox_width_3000.hwp",
    ] {
        let mut doc = open(path);
        let before: usize = (0..doc.page_count())
            .map(|page| on_page(&doc, page).len())
            .sum();
        assert!(before > 0, "{path}");
        proof(path, &mut doc, Pages::Text, |doc| {
            make(doc, Edit::TextToTable, &(0, 0, Vec::new())).unwrap()
        });
        let after: usize = (0..doc.page_count())
            .map(|page| on_page(&doc, page).len())
            .sum();
        assert_eq!(after, before, "{path}");
    }
}
