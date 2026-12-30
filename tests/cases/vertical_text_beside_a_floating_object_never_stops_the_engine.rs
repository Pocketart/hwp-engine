//! Vertical text in a cell that holds a floating picture or shape. The columns of vertical text
//! stand side by side, so the empty paragraph of the object adds no height of its own. The checks
//! compare heights with each other, and pin no coordinate of a printed page.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::shape::TextWrap;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const OBJECT_HEIGHT: u32 = 12_000;

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

/// The heights of the cells with vertical text.
fn vertical_cells(node: &RenderNode, out: &mut Vec<f64>) {
    if let RenderNodeType::TableCell(cell) = &node.node_type {
        if cell.text_direction != 0 {
            out.push(node.bbox.height);
        }
    }
    for child in &node.children {
        vertical_cells(child, out);
    }
}

/// The engine draws no floating object in a cell with vertical text. The cell has its space.
fn check_height(doc: &DocumentCore, object: u32, label: &str) -> f64 {
    let mut cells = Vec::new();
    for page in 0..doc.page_count() {
        vertical_cells(&doc.build_page_render_tree(page).unwrap().root, &mut cells);
    }
    assert_eq!(cells.len(), 1, "{label}");
    let object = f64::from(object) * 96.0 / 7200.0;
    assert!(
        cells[0] + 0.5 >= object,
        "{label}: cell {} for an object of {object}",
        cells[0]
    );
    cells[0] - object
}

/// The largest floating object of the first cell.
fn object_height(doc: &DocumentCore, para: usize, control: usize) -> u32 {
    let Control::Table(table) = &doc.document().sections[0].paragraphs[para].controls[control]
    else {
        unreachable!()
    };
    table.cells[0]
        .paragraphs
        .iter()
        .flat_map(|p| &p.controls)
        .filter_map(|control| match control {
            Control::Picture(picture) => Some(&picture.common),
            Control::Shape(shape) => Some(shape.common()),
            _ => None,
        })
        .filter(|common| !common.treat_as_char)
        .map(|common| common.height)
        .max()
        .unwrap()
}

fn direction(doc: &mut DocumentCore, para: usize, control: usize, direction: u8) {
    doc.set_cell_properties_native(
        0,
        para,
        control,
        0,
        &format!(r#"{{"textDirection":{direction}}}"#),
    )
    .unwrap();
}

#[test]
fn vertical_text_in_the_picture_cell_of_a_file() {
    let bytes = std::fs::read("samples/issue8971/36400701-picture-cell-empty-line.hwpx").unwrap();
    for kind in [1, 2] {
        let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
        let before = pages(&doc);
        direction(&mut doc, 73, 0, kind);
        let object = object_height(&doc, 73, 0);
        check_height(&doc, object, &format!("file, direction {kind}"));
        direction(&mut doc, 73, 0, 0);
        assert!(pages(&doc) == before, "horizontal text gives other pages");
    }
}

/// A new table. Its first cell has a floating object in a paragraph without saved lines.
fn made(shape: bool, text: &str) -> (DocumentCore, usize, usize) {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc.create_table_ex_native(0, 0, 0, 2, 2, false, None, None)
        .unwrap();
    if !text.is_empty() {
        let (para, control) = table(&doc);
        doc.insert_text_in_cell_native(0, para, control, 0, 0, 0, text)
            .unwrap();
        doc.split_paragraph_in_cell_native(0, para, control, 0, 0, text.chars().count(), None)
            .unwrap();
    }
    let last = doc.document().sections[0].paragraphs.len() - 1;
    if shape {
        doc.create_shape_control_native(
            0,
            last,
            0,
            9_000,
            OBJECT_HEIGHT,
            0,
            0,
            false,
            "TopAndBottom",
            "rectangle",
            false,
            false,
            &[],
        )
        .unwrap();
    } else {
        doc.insert_picture_native(
            0,
            last,
            0,
            &[],
            PNG,
            9_000,
            OBJECT_HEIGHT,
            1,
            1,
            "png",
            "",
            None,
            None,
        )
        .unwrap();
    }
    let mut model = doc.document().clone();
    let paragraphs = &mut model.sections[0].paragraphs;
    let (host, index) = paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, p)| {
            p.controls
                .iter()
                .position(|c| matches!(c, Control::Picture(_) | Control::Shape(_)))
                .map(|index| (para, index))
        })
        .unwrap();
    let mut object = paragraphs[host].controls.remove(index);
    let common = match &mut object {
        Control::Picture(picture) => &mut picture.common,
        Control::Shape(shape) => shape.common_mut(),
        _ => unreachable!(),
    };
    common.treat_as_char = false;
    common.text_wrap = TextWrap::TopAndBottom;
    let (para, control) = table(&doc);
    let Control::Table(table) = &mut paragraphs[para].controls[control] else {
        unreachable!()
    };
    let owner = table.cells[0].paragraphs.last_mut().unwrap();
    owner.controls.push(object);
    owner.line_segs.clear();
    doc.set_document(model);
    (doc, para, control)
}

fn table(doc: &DocumentCore) -> (usize, usize) {
    doc.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, p)| {
            p.controls
                .iter()
                .position(|c| matches!(c, Control::Table(_)))
                .map(|control| (para, control))
        })
        .unwrap()
}

#[test]
fn vertical_text_in_a_new_cell_with_a_picture_or_a_shape() {
    for shape in [false, true] {
        for text in ["", "가나다"] {
            for kind in [1, 2] {
                let label = format!("shape {shape}, text {text:?}, direction {kind}");
                let (mut doc, para, control) = made(shape, text);
                let before = pages(&doc);
                direction(&mut doc, para, control, kind);
                let rest = check_height(&doc, object_height(&doc, para, control), &label);
                if text.is_empty() {
                    // The empty paragraph of the object puts no line below it.
                    assert!(rest < 10.0, "{label}: {rest} more than the object");
                }
                direction(&mut doc, para, control, 0);
                assert!(pages(&doc) == before, "{label}: horizontal text");
            }
        }
    }
}
