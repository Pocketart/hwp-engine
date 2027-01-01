//! `자동으로 나뉜 표의 경계선 설정`: the line of a table where a page ends. The border of the table holds it, and the cells keep
//! their own borders.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::table::Table;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use serde_json::{json, Value};

/// A table with a cell that needs two pages. Its first cell has a background.
fn long_table() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.create_table_native(0, 0, 0, 3, 2).unwrap();
    let yellow = r##"{"fillType":"solid","fillColor":"#FFE699"}"##;
    let (para, control) = place(&core);
    let text = "긴 칸의 글 ".repeat(400);
    core.insert_text_in_cell_native(0, para, control, 2, 0, 0, &text)
        .unwrap();
    core.set_cell_properties_native(0, para, control, 0, yellow)
        .unwrap();
    assert!(core.page_count() > 1);
    core
}

fn place(core: &DocumentCore) -> (usize, usize) {
    for (para, paragraph) in core.document().sections[0].paragraphs.iter().enumerate() {
        for (control, one) in paragraph.controls.iter().enumerate() {
            if matches!(one, Control::Table(_)) {
                return (para, control);
            }
        }
    }
    panic!("no table");
}

fn table(core: &DocumentCore) -> &Table {
    let (para, control) = place(core);
    match &core.document().sections[0].paragraphs[para].controls[control] {
        Control::Table(table) => table,
        _ => unreachable!(),
    }
}

fn set(core: &mut DocumentCore, values: Value) {
    let (para, control) = place(core);
    core.set_table_properties_native(0, para, control, &values.to_string())
        .unwrap();
}

fn line(core: &DocumentCore) -> Value {
    let (para, control) = place(core);
    let json = core.get_table_properties_native(0, para, control).unwrap();
    serde_json::from_str::<Value>(&json).unwrap()["breakLine"].clone()
}

/// The color and the width of the lines at the lower end of the table on the first page.
fn lower_end(core: &DocumentCore) -> Vec<(u32, String)> {
    fn find(node: &RenderNode, found: &mut Vec<(u32, String)>) {
        if matches!(node.node_type, RenderNodeType::Table(_)) {
            let end = node.bbox.y + node.bbox.height;
            for child in &node.children {
                if let RenderNodeType::Line(line) = &child.node_type {
                    if (line.y1 - line.y2).abs() < 0.01 && (line.y1 - end).abs() < 3.0 {
                        let width = format!("{:.2}", line.style.width);
                        found.push((line.style.color, width));
                    }
                }
            }
        }
        for child in &node.children {
            find(child, found);
        }
    }
    let mut found = Vec::new();
    find(&core.build_page_render_tree(0).unwrap().root, &mut found);
    found.dedup();
    found
}

#[test]
fn the_line_at_a_page_break_has_its_own_kind_width_and_color() {
    let mut core = long_table();
    let cells: Vec<u16> = table(&core)
        .cells
        .iter()
        .map(|c| c.border_fill_id)
        .collect();
    let plain = lower_end(&core);
    assert_eq!(line(&core), Value::Null);

    let red = json!({"type": 1, "width": 7, "color": "#ff0000"});
    set(&mut core, json!({ "breakLine": red }));
    assert_eq!(line(&core), red);
    let drawn = lower_end(&core);
    assert!(
        !drawn.is_empty() && drawn.iter().all(|(color, _)| *color == 0x0000ff),
        "{drawn:?}"
    );
    assert_ne!(drawn, plain);
    let now: Vec<u16> = table(&core)
        .cells
        .iter()
        .map(|c| c.border_fill_id)
        .collect();
    assert_eq!(now, cells, "the cells keep their borders");

    for bytes in [
        core.export_hwp_native().unwrap(),
        core.export_hwpx_native().unwrap(),
    ] {
        let saved = DocumentCore::from_bytes(&bytes).unwrap();
        assert_eq!(line(&saved), red);
        assert_eq!(lower_end(&saved), drawn);
    }

    set(&mut core, json!({ "breakLine": Value::Null }));
    assert_eq!(line(&core), Value::Null);
    assert_eq!(lower_end(&core), plain);
    for bytes in [
        core.export_hwp_native().unwrap(),
        core.export_hwpx_native().unwrap(),
    ] {
        assert_eq!(
            line(&DocumentCore::from_bytes(&bytes).unwrap()),
            Value::Null
        );
    }
}

#[test]
fn new_borders_of_a_table_keep_the_background_of_a_cell_and_the_line_at_a_page_break() {
    let mut core = long_table();
    let red = json!({"type": 1, "width": 7, "color": "#ff0000"});
    set(&mut core, json!({ "breakLine": red }));
    let blue = json!({"type": 1, "width": 3, "color": "#0000ff"});
    set(
        &mut core,
        json!({"borderLeft": blue, "borderRight": blue, "borderTop": blue, "borderBottom": blue}),
    );
    assert_eq!(line(&core), red);
    let border = |id: u16| &core.document().doc_info.border_fills[usize::from(id) - 1];
    for (index, cell) in table(&core).cells.iter().enumerate() {
        let border = border(cell.border_fill_id);
        assert!(border.borders.iter().all(|one| one.color == 0xff0000));
        let background = border.fill.solid.map(|fill| fill.background_color);
        assert_eq!(background, (index == 0).then_some(0x99e6ff), "cell {index}");
        assert!(!border.break_cell_separate_line);
    }
}
