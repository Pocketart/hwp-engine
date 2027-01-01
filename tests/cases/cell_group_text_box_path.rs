//! 표 셀 안 묶음의 글상자 글은 표 셀 단계부터 시작하는 경로로 커서·선택·누르기를 낸다.
//! 시험 문서: 1×1 표의 둘째 셀 문단에 글상자 둘을 묶은 개체를 두고, 글상자마다 "첫 상자"·"둘째 상자"를 쓴 HWP.
//! 한/글 12.30 Mac에서 열면 두 글상자 안에 캐럿을 두고 글을 고칠 수 있다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::wasm_api::HwpDocument;

fn fixture() -> HwpDocument {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/group_textbox_cell/cell-group-textbox.hwp"
    ))
    .unwrap();
    HwpDocument::from_bytes(&bytes).unwrap()
}

#[test]
fn grouped_text_boxes_in_a_cell_have_full_path_carets() {
    let doc = fixture();
    // 본문 1문단의 표(컨트롤 0) 셀 0, 셀 문단 1의 묶음(컨트롤 0)의 자식 글상자 0·1.
    for (child, text) in [(0, "첫 상자"), (1, "둘째 상자")] {
        let path = format!(
            r#"[{{"controlIndex":0,"cellIndex":0,"cellParaIndex":1}},{{"controlIndex":0,"cellIndex":{child},"cellParaIndex":0}}]"#
        );
        let length = text.chars().count() as u32;
        assert_eq!(
            doc.get_text_in_cell_by_path(0, 1, &[(0, 0, 1), (0, child, 0)], 0, 100)
                .unwrap(),
            text
        );
        let caret: serde_json::Value = serde_json::from_str(
            &doc.get_cursor_rect_by_path(0, 1, &path, 1)
                .unwrap_or_else(|_| panic!("{text}: 커서")),
        )
        .unwrap();
        let hit: serde_json::Value = serde_json::from_str(
            &doc.hit_test_native(
                caret["pageIndex"].as_u64().unwrap() as u32,
                caret["x"].as_f64().unwrap() + 1.0,
                caret["y"].as_f64().unwrap() + caret["height"].as_f64().unwrap() / 2.0,
            )
            .unwrap(),
        )
        .unwrap();
        let expected: serde_json::Value = serde_json::from_str(&path).unwrap();
        assert_eq!(hit["cellPath"], expected, "{text}: 누르기 {hit}");
        let rects: serde_json::Value = serde_json::from_str(
            &doc.get_selection_rects_in_cell_by_path(0, 1, &path, 0, 0, 0, length)
                .unwrap(),
        )
        .unwrap();
        assert!(!rects.as_array().unwrap().is_empty(), "{text}: 선택");
    }
}

fn boxes(node: &RenderNode, found: &mut Vec<(String, f64, f64)>) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        // The number of a list has no place in the text.
        if (run.cell_context.as_ref()).is_some_and(|context| context.in_textbox)
            && run.char_start.is_some()
            && !run.text.trim().is_empty()
        {
            let area = node.bbox;
            found.push((
                run.text.clone(),
                area.x + area.width / 2.0,
                area.y + area.height / 2.0,
            ));
        }
    }
    node.children.iter().for_each(|child| boxes(child, found));
}

/// A click on each box of the document finds the text that the page shows at this place.
fn clicks_find_their_text(name: &str, doc: &mut HwpDocument) {
    let mut found = Vec::new();
    for page in 0..doc.page_count() {
        let first = found.len();
        boxes(&doc.build_page_render_tree(page).unwrap().root, &mut found);
        for (text, x, y) in &found[first..] {
            let hit: serde_json::Value =
                serde_json::from_str(&doc.hit_test_native(page, *x, *y).unwrap()).unwrap();
            let number = |value: &serde_json::Value| value.as_u64().unwrap() as usize;
            let steps = hit["cellPath"].as_array().unwrap();
            let path: Vec<_> = (steps.iter())
                .map(|step| {
                    (
                        number(&step["controlIndex"]),
                        number(&step["cellIndex"]),
                        number(&step["cellParaIndex"]),
                    )
                })
                .collect();
            let para = number(&hit["parentParaIndex"]);
            let all = doc
                .get_text_in_cell_by_path(0, para, &path, 0, 1000)
                .unwrap();
            assert!(
                all.contains(text.as_str()),
                "{name}: {text} is not in {all}: {hit}"
            );
        }
    }
    assert!(!found.is_empty(), "{name}");
}

/// The text of a box in a table in a table had a path without the outer table, and the paragraph of the cell and not of the
/// document. So a click selected a wrong cell.
#[test]
fn a_click_on_a_box_in_a_table_in_a_table_finds_its_text() {
    for name in [
        "samples/pk40991_cell_paper_shape/paper_square.hwp",
        "samples/pk40991_cell_paper_shape/paper_square.hwpx",
        "samples/pk40991_cell_paper_shape/paper_square_nested.hwpx",
        "samples/pk40991_cell_paper_shape/paper-split-front.hwpx",
        "samples/pr9349-cell-floats/paper_front-hancom.hwp",
        "tests/fixtures/group_textbox_cell/cell-group-textbox.hwp",
    ] {
        for first in [0, 1] {
            let mut doc = HwpDocument::from_bytes(&std::fs::read(name).unwrap()).unwrap();
            if first == 1 {
                doc.split_paragraph_native(0, 0, 0, None).unwrap();
            }
            let length = doc.document().sections[0].paragraphs[first + 1]
                .text
                .chars()
                .count();
            let command = serde_json::json!({
                "range": {"place": {"section": 0, "para": first}, "start": 0, "endPara": first + 1, "end": length},
                "separator": {"kind": "comma"},
            });
            doc.text_to_table_native(&serde_json::from_value(command).unwrap())
                .unwrap();
            clicks_find_their_text(&format!("{name} {first}"), &mut doc);
        }
    }
}

/// A press release with boxes in a table in a table, in two formats, and a plan for a year with a table in such a box.
#[test]
fn a_click_on_a_box_of_an_opened_document_finds_its_text() {
    for name in [
        "samples/issue3637/press_release_split_cell_nested_table.hwpx",
        "samples/issue7206/press_release_split_cell_nested_table_no_scripts.hwp",
        "samples/issue9795/2024work.hwpx",
    ] {
        let mut doc = HwpDocument::from_bytes(&std::fs::read(name).unwrap()).unwrap();
        clicks_find_their_text(name, &mut doc);
    }
}
