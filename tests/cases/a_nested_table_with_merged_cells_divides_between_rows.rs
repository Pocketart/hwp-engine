//! A long table with merged cells in a cell, below visible text. The page break cut it each 16 px and not between its rows.
//! So a line at the end of a page was half above and half below the cut, and no page showed it.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::hidden;
use nothing_lost::{lost_letters, open, stays_visible};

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
