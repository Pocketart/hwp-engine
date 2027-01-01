//! A table with one cell and no border, around another table, was not in the layout. So no page showed its caption.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{hidden, Thing};
use nothing_lost::{lost_letters, open, stays_visible};
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

const REPORT: &str = "samples/issue6284/child_policy_top_caption_charts.hwpx";

/// The left side and the top of a text.
fn place(node: &RenderNode, text: &str) -> Option<[f64; 2]> {
    match &node.node_type {
        RenderNodeType::TextRun(run) if run.text.contains(text) => Some([node.bbox.x, node.bbox.y]),
        _ => node.children.iter().find_map(|child| place(child, text)),
    }
}

/// In `pr6295_issue6284_child_policy_top_caption_charts-2020.pdf`, the caption is on page 22, 513 px from the top.
#[test]
fn the_caption_is_above_the_table_as_in_hancom() {
    let doc = open(REPORT);
    let mut left = hidden(&doc, true);
    // One cell of 4 px has a letter of 1 px that holds its height. It is beside the cell.
    left.remove(&Thing::Letter('ㅣ'));
    assert!(left.is_empty(), "{left:?}");
    let page = doc.build_page_render_tree(21).unwrap();
    let [x, y] = place(&page.root, "입양절차 개편방향").unwrap();
    assert!(
        (y - 513.0).abs() < 4.0 && (200.0..336.0).contains(&x),
        "{x} {y}"
    );
}

/// The same after an edit of the table, in a file of each format.
#[test]
fn the_caption_stays_after_an_edit() {
    let mut doc = open(REPORT);
    stays_visible(REPORT, &mut doc, |doc| {
        doc.insert_text_in_cell_native(0, 464, 0, 0, 0, 0, "가1☎")
            .unwrap();
    });
}
