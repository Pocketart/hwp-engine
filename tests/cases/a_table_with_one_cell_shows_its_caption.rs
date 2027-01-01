//! A table with one cell and no border, around another table, was not in the layout. So no page showed its caption.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{hidden, more, Thing};
use nothing_lost::{lost_letters, open, stays_visible};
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

/// The height of the table in paragraph 464, and that of the table in its cell.
fn heights(node: &RenderNode) -> Option<[f64; 2]> {
    let inner = |outer: &RenderNode| {
        let cell = outer
            .children
            .iter()
            .find(|child| matches!(child.node_type, RenderNodeType::TableCell(_)))?;
        let mut nodes: Vec<_> = cell.children.iter().collect();
        while let Some(node) = nodes.pop() {
            if matches!(node.node_type, RenderNodeType::Table(_)) {
                return Some(node.bbox.height);
            }
            nodes.extend(&node.children);
        }
        None
    };
    match &node.node_type {
        RenderNodeType::Table(table) if table.para_index == Some(464) => {
            Some([node.bbox.height, inner(node)?])
        }
        _ => node.children.iter().find_map(heights),
    }
}

/// A saved line does not know the new height of the table in it. The height of this table counted twice after the next opening,
/// and the text below it was below the paper.
#[test]
fn a_higher_table_in_the_cell_counts_once_after_a_save() {
    let mut doc = open(REPORT);
    let text = "Ελληνικά Ωμέγα ΐ ΰ αβγδε ".repeat(2);
    doc.insert_text_in_cell_by_path(0, 464, &[(0, 0, 0), (0, 83, 0)], 0, &text)
        .unwrap();
    let file = doc.export_hwpx_native().unwrap();
    let opened = HwpDocument::from_bytes(&file).unwrap();
    let pages = 0..opened.page_count();
    let [outer, inner] = pages
        .filter_map(|page| heights(&opened.build_page_render_tree(page).unwrap().root))
        .next()
        .unwrap();
    assert!(inner > 200.0, "{inner}");
    assert!((outer - inner).abs() < 12.0, "{outer} {inner}");
    assert_eq!(more(&hidden(&doc, true), &hidden(&opened, true)), 0);
}
