//! A long table with merged cells in a cell, below visible text. The page break cut it each 16 px and not between its rows.
//! So a line at the end of a page was half above and half below the cut, and no page showed it.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::hidden;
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

/// The list of 117 events is a table in paragraph 2 of cell 4 of the table in paragraph 375.
const CALL: &str = "samples/public/24_K_수출스타500_모집공고문_27년_1228_(산업부)";

#[test]
fn each_row_of_the_list_is_on_a_page() {
    for format in ["hwp", "hwpx"] {
        let doc = open(&format!("{CALL}.{format}"));
        let left = hidden(&doc, true);
        assert!(left.is_empty(), "{format}: {left:?}");
    }
}

/// `pdf/hancom-mac/public/24_K_수출스타500_모집공고문_27년_1228_(산업부).pdf` has these first and last events on each page. Each row
/// has the padding of the table, also in the HWPX, where the cells of the table have no height for it.
#[test]
fn the_rows_divide_where_hancom_divides_them() {
    fn numbers(node: &RenderNode, all: &mut Vec<(String, f64)>) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            let text = run.text.trim();
            let digits = |part: &str| part.parse::<u8>().is_ok();
            if (text.split_once('-')).is_some_and(|(one, two)| digits(one) && digits(two)) {
                all.push((text.to_string(), node.bbox.y));
            }
        }
        node.children.iter().for_each(|child| numbers(child, all));
    }
    for format in ["hwp", "hwpx"] {
        let doc = open(&format!("{CALL}.{format}"));
        for (page, first, last) in [
            (21, "1-1", "1-19"),
            (22, "1-20", "2-10"),
            (23, "2-11", "3-13"),
            (24, "3-14", "6-5"),
        ] {
            let mut all = Vec::new();
            numbers(&doc.build_page_render_tree(page).unwrap().root, &mut all);
            let ends = all.first().zip(all.last()).unwrap();
            assert_eq!(
                (ends.0 .0.as_str(), ends.1 .0.as_str()),
                (first, last),
                "{format}, page {page}"
            );
            // The end of the paper is at 1122 px, and the end of the body at 1028 px.
            assert!(ends.1 .1 < 1028.0, "{format}, page {page}: {all:?}");
        }
    }
}

/// New letters before the list and in it move all rows after them.
#[test]
fn each_row_stays_on_a_page_after_an_edit() {
    for format in ["hwp", "hwpx"] {
        let text = "가나다 Abc 123 ☎ ".repeat(6);
        for path in [
            vec![(0, 2, 0)],
            vec![(0, 4, 2), (0, 3, 0)],
            vec![(0, 4, 2), (0, 117, 0)],
        ] {
            let mut doc = open(&format!("{CALL}.{format}"));
            stays_visible(&format!("{format} {path:?}"), &mut doc, |doc| {
                doc.insert_text_in_cell_by_path(0, 375, &path, 0, &text)
                    .unwrap();
            });
        }
    }
}
