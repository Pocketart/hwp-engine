//! A page shows an equation and a form that float in a cell, at the place that Hancom's program gives them.
//!
//! The layout painted an equation in a cell only in a line of its text or without text, and a floating form never.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{hidden, make, Edit, Thing};
use nothing_lost::{lost_letters, open, proof, Pages};
use rhwp::model::control::Control;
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

/// A paragraph without text has a table and a form in its line. Only its line shows the form, and no page had an item for
/// this line. A HWPX file does not have the line.
#[test]
fn a_form_in_the_line_of_a_table() {
    for path in [
        "samples/form-01.hwp",
        "samples/hwpx/form-02.hwpx",
        "samples/issue8166/form_checkbox_width_3000.hwp",
    ] {
        for place in [
            r#"{"textWrap":"TopAndBottom"}"#,
            r#"{"textWrap":"Square"}"#,
            r#"{"textWrap":"InFrontOfText"}"#,
            r#"{"textWrap":"BehindText"}"#,
            r#"{"treatAsChar":true}"#,
        ] {
            let mut doc = open(path);
            let before: usize = (0..doc.page_count())
                .map(|page| on_page(&doc, page).len())
                .sum();
            proof(&format!("{path} {place}"), &mut doc, Pages::Text, |doc| {
                make(doc, Edit::Join, &(0, 1, Vec::new())).unwrap();
                make(doc, Edit::TextToTable, &(0, 0, Vec::new())).unwrap();
                let controls = &doc.document().sections[0].paragraphs[0].controls;
                let table = controls
                    .iter()
                    .position(|control| matches!(control, Control::Table(_)))
                    .unwrap();
                assert!(
                    controls[table + 1..]
                        .iter()
                        .any(|control| matches!(control, Control::Form(_))),
                    "{path}"
                );
                doc.set_table_properties_native(0, 0, table, place).unwrap();
            });
            let after: usize = (0..doc.page_count())
                .map(|page| on_page(&doc, page).len())
                .sum();
            assert_eq!(after, before, "{path}: {place}");
        }
    }
}

/// The line also shows the form if another object stands in it.
#[test]
fn a_form_beside_another_object_in_its_line() {
    for path in ["samples/form-01.hwp", "samples/hwpx/form-02.hwpx"] {
        for kind in ["equation", "rectangle", "ellipse"] {
            let mut doc = open(path);
            let before: usize = (0..doc.page_count())
                .map(|page| on_page(&doc, page).len())
                .sum();
            proof(&format!("{path} {kind}"), &mut doc, Pages::Text, |doc| {
                if kind == "equation" {
                    doc.insert_equation_native(0, 1, 0, "a over b", 1000, 0)
                        .unwrap();
                } else {
                    doc.create_shape_control_native(
                        0,
                        1,
                        0,
                        4000,
                        3000,
                        0,
                        0,
                        true,
                        "Square",
                        kind,
                        false,
                        false,
                        &[],
                    )
                    .unwrap();
                }
            });
            let after: usize = (0..doc.page_count())
                .map(|page| on_page(&doc, page).len())
                .sum();
            assert_eq!(
                after,
                before + usize::from(kind == "equation"),
                "{path}: {kind}"
            );
        }
    }
}
