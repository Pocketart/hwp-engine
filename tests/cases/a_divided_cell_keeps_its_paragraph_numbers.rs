//! If a cell of a table in a cell goes over two pages, the second page starts with a later paragraph of it. Before, the numbers
//! of the paragraphs started at 0 again there, so a click selected a wrong paragraph.
#![cfg(not(target_arch = "wasm32"))]

use nothing_lost::{lost_letters, open, stays_visible};
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use serde_json::{json, Value};

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// On page 65, cell 39 of the table shows `3. 민간` and `소프트웨어`. On page 66, it shows `시장침해` and `가능성`.
const PLAN: &str = "samples/kps-ai.hwp";

fn text_area(node: &RenderNode, text: &str) -> Option<BoundingBox> {
    match &node.node_type {
        RenderNodeType::TextRun(run) if run.text.trim() == text => Some(node.bbox),
        _ => node
            .children
            .iter()
            .find_map(|child| text_area(child, text)),
    }
}

#[test]
fn a_click_on_the_second_part_finds_its_paragraph() {
    let mut doc = open(PLAN);
    for (page, text, para) in [
        (64, "소프트웨어", 1),
        (65, "시장침해", 3),
        (65, "가능성", 4),
    ] {
        let tree = doc.build_page_render_tree(page).unwrap();
        let area = text_area(&tree.root, text).unwrap();
        let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
        let found: Value = serde_json::from_str(&doc.hit_test_native(page, x, y).unwrap()).unwrap();
        let path = json!([
            {"controlIndex": 0, "cellIndex": 2, "cellParaIndex": 0},
            {"controlIndex": 1, "cellIndex": 39, "cellParaIndex": para},
        ]);
        let steps = found["cellPath"].as_array().unwrap();
        for (step, wanted) in steps.iter().zip(path.as_array().unwrap()) {
            for key in ["controlIndex", "cellIndex", "cellParaIndex"] {
                assert_eq!(step[key], wanted[key], "{text}: {found}");
            }
        }
        assert_eq!(steps.len(), 2, "{text}: {found}");
    }
    stays_visible(PLAN, &mut doc, |doc| {
        doc.insert_text_in_cell_by_path(0, 674, &[(0, 2, 0), (1, 39, 3)], 0, "가1☎")
            .unwrap();
    });
}
