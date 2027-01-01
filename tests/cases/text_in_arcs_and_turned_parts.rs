//! A drawing that is a group showed the text of its parts only if they were not turned. An arc never showed its text.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::hidden;
use nothing_lost::{lost_letters, open, proof, Pages};
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

const REPORT: &str = "samples/issue8483/research-613.hwp";

/// The part of the page that has this text as its own child.
fn part_with<'a>(node: &'a RenderNode, text: &str) -> Option<&'a RenderNode> {
    let has = |node: &RenderNode| text_in(node).is_some_and(|(found, _)| found.contains(text));
    let inner = node
        .children
        .iter()
        .find_map(|child| part_with(child, text));
    inner.or_else(|| {
        (matches!(node.node_type, RenderNodeType::Path(_)) && has(node)).then_some(node)
    })
}

fn text_in(node: &RenderNode) -> Option<(String, BoundingBox)> {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if !run.text.trim().is_empty() {
            return Some((run.text.clone(), node.bbox));
        }
    }
    node.children.iter().find_map(text_in)
}

/// The drawing on page 55 has an arc that is turned by 45 degrees. In `pdf/issue8483/research-613-2024.pdf`, its text is not
/// turned, with the middle 231 px from the left and 485 px from the top. The curve goes from 168 px to 294 px, and its ends
/// are 518 px from the top.
#[test]
fn a_turned_arc_of_a_group_shows_its_curve_and_its_text() {
    let doc = open(REPORT);
    let left = hidden(&doc, true);
    assert!(left.is_empty(), "{left:?}");
    let page = doc.build_page_render_tree(54).unwrap();
    let arc = part_with(&page.root, "이익집단").unwrap();
    let (_, text) = text_in(arc).unwrap();
    let (x, y) = (text.x + text.width / 2.0, text.y + text.height / 2.0);
    assert!(
        (x - 231.0).abs() < 4.0 && (y - 484.7).abs() < 4.0,
        "{text:?}"
    );
    let curve = arc.bbox;
    assert!(
        (curve.x - 168.0).abs() < 1.0 && (curve.x + curve.width - 294.0).abs() < 1.0,
        "{curve:?}"
    );
    assert!((curve.y + curve.height - 518.0).abs() < 1.0, "{curve:?}");
}

/// The text stays visible after new letters in the arc, in a file of each format.
#[test]
fn new_letters_in_a_turned_arc_are_visible() {
    let mut doc = open(REPORT);
    proof(REPORT, &mut doc, Pages::Count, |doc: &mut HwpDocument| {
        doc.insert_text_in_cell_by_path(0, 561, &[(0, 0, 0)], 0, "가1☎ ")
            .unwrap();
    });
}
