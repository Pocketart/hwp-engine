//! The saved lines hold the height of a floating picture as a gap between two lines of one page. A page
//! can start at another line than in the saved layout, for example after an edit of the text before
//! it. The gap must stay, or the pictures of many pages are on each other.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

fn count(node: &RenderNode) -> usize {
    usize::from(matches!(node.node_type, RenderNodeType::Image(_)))
        + node.children.iter().map(count).sum::<usize>()
}

/// How many pictures each page has.
fn pictures(doc: &DocumentCore) -> Vec<usize> {
    (0..doc.page_count())
        .map(|page| count(&doc.build_page_render_tree(page).unwrap().root))
        .collect()
}

/// The letter gives the first paragraph one more line. Page 3 then starts one line before the saved
/// place. In Hancom's program each of the five pictures still has its own page.
#[test]
fn one_more_line_before_a_page_start_puts_no_pictures_on_each_other() {
    let bytes = std::fs::read("samples/issue10404/donghae-report-p17-22.hwp").unwrap();
    let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
    let opened = pictures(&doc);
    let lines = |doc: &DocumentCore| doc.document().sections[0].paragraphs[0].line_segs.len();
    let before = lines(&doc);
    doc.insert_text_native(0, 0, 0, "X").unwrap();
    assert_eq!(lines(&doc), before + 1);
    assert_eq!(pictures(&doc), opened, "after a letter");
    let saved = doc.export_hwp_with_adapter_snapshot().unwrap();
    let again = DocumentCore::from_bytes(&saved).unwrap();
    assert_eq!(pictures(&again), opened, "opened again");
}
