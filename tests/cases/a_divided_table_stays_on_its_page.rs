//! An older layout can have saved a place for a table that is lower than its place today. A table at the end of a page
//! keeps the place that the count of the pages gives it. If not, its last lines are below the paper.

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

/// The saved place of table 145 is 259 px below the paragraph above it. Nothing is between them.
const RULES: &str = "samples/issue1891_external_bindata_link.hwpx";

fn top(node: &RenderNode, text: &str) -> Option<f64> {
    match &node.node_type {
        RenderNodeType::TextRun(run) if run.text.contains(text) => Some(node.bbox.y),
        _ => node.children.iter().find_map(|child| top(child, text)),
    }
}

/// `pdf/issue7382-regression-review/issue1891_external_bindata_link-2020.pdf` shows these lines on page 27.
#[test]
fn the_first_rows_of_the_table_are_where_hancom_shows_them() {
    let doc = open(RULES);
    let mut left = hidden(&doc, true);
    left.retain(|thing, _| matches!(thing, Thing::Letter(_)));
    assert!(left.is_empty(), "{left:?}");
    let page = doc.build_page_render_tree(26).unwrap();
    for (text, hancom) in [
        ("주거약자에게 임대할 목적으로", 721.6),
        ("바에 따른다.", 865.5),
        ("한 사유가 있는 경우에는", 1009.3),
    ] {
        let y = top(&page.root, text).unwrap_or_else(|| panic!("{text} is on no page"));
        assert!(
            (y - hancom).abs() < 4.0,
            "{text} is at {y}, not at {hancom}"
        );
    }
}

/// The same after an edit of the first row, in a file of each format.
#[test]
fn the_lines_stay_visible_after_an_edit() {
    let mut doc = open(RULES);
    stays_visible(RULES, &mut doc, |doc| {
        doc.insert_text_in_cell_native(0, 145, 0, 0, 0, 0, "가1☎")
            .unwrap();
    });
}
