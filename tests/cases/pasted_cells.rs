//! `셀 붙이기`. Hancom's program (HWP for Mac 12.30.0) pasted the same cells into the same tables, and this engine makes the
//! same table.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::model::style::ShapeBorderLine;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod outline_document {
    include!("../common/outline_document.rs");
}
use outline_document::{document, saved};

fn hancom(name: &str) -> HwpDocument {
    let path = format!("tests/fixtures/functions/paste-cells-{name}.hwpx");
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn tables(doc: &HwpDocument) -> Vec<&Table> {
    let paragraphs = doc.document().sections[0].paragraphs.iter();
    let controls = paragraphs.flat_map(|p| &p.controls);
    controls
        .filter_map(|control| match control {
            Control::Table(table) => Some(&**table),
            _ => None,
        })
        .collect()
}

/// A table with the texts `<name><row><column>`. Gives the paragraph and the control.
fn add_table(
    doc: &mut HwpDocument,
    para: usize,
    name: &str,
    (rows, columns): (u16, u16),
) -> (usize, usize) {
    let made = doc.create_table_native(0, para, 0, rows, columns).unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    let number = |key: &str| made[key].as_u64().unwrap() as usize;
    let (para, control) = (number("paraIdx"), number("controlIdx"));
    for row in 0..rows {
        for column in 0..columns {
            let text = format!("{name}{}{}", row + 1, column + 1);
            let cell = usize::from(row * columns + column);
            doc.insert_text_in_cell_native(0, para, control, cell, 0, 0, &text)
                .unwrap();
        }
    }
    (para, control)
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// Another background, border, margin and letter format, and a cell with two paragraphs.
    Formats,
    /// A high cell with a background.
    High,
    /// The first two cells are one cell.
    Merged,
    Large,
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    /// Its letters are italic, and its lines are on the right.
    Formats,
    Plain,
    /// The four cells in the middle are one cell.
    Merged,
    Narrow,
}

/// A document with the table of the target, and the copied cells of the source on the clipboard.
fn prepared(source: Source, target: Target, copied: [u16; 4]) -> HwpDocument {
    let mut doc = document(&["첫 표", "", "끝", "복사할 표", ""]);
    let size = if source == Source::Large {
        (6, 5)
    } else {
        (3, 3)
    };
    let (para, control) = add_table(&mut doc, 4, "가", size);
    let yellow = |more: Value| {
        let mut cell = json!({"fillType": "solid", "fillColor": "#FFE699", "height": 3000});
        for (key, value) in more.as_object().unwrap() {
            cell[key] = value.clone();
        }
        cell.to_string()
    };
    match source {
        Source::Formats => {
            doc.insert_text_in_cell_native(0, para, control, 1, 0, 3, " 첫째")
                .unwrap();
            doc.split_paragraph_in_cell_native(0, para, control, 1, 0, 6, None)
                .unwrap();
            doc.insert_text_in_cell_native(0, para, control, 1, 1, 0, "가12 둘째")
                .unwrap();
            let first = yellow(json!({
                "verticalAlign": 0, "applyInnerMargin": true, "paddingLeft": 1500, "paddingRight": 1500,
                "paddingTop": 700, "paddingBottom": 700,
            }));
            doc.set_cell_properties_native(0, para, control, 0, &first)
                .unwrap();
            let red = json!({"isHeader": true, "cellProtect": true, "borderTop": {"type": 1, "width": 7, "color": "#ff0000"}});
            doc.set_cell_properties_native(0, para, control, 1, &red.to_string())
                .unwrap();
            doc.apply_char_format_in_cell_native(0, para, control, 0, 0, 0, 3, r#"{"bold":true}"#)
                .unwrap();
            doc.apply_para_format_in_cell_native(
                0,
                para,
                control,
                0,
                0,
                r#"{"alignment":"center"}"#,
            )
            .unwrap();
        }
        Source::High => {
            let first = yellow(json!({}));
            doc.set_cell_properties_native(0, para, control, 0, &first)
                .unwrap();
        }
        Source::Merged => {
            doc.merge_table_cells_native(0, para, control, 0, 0, 0, 1)
                .unwrap();
        }
        Source::Large => {}
    }
    doc.copy_table_cell_range_native(0, para, &[(control, 0, 0)], copied)
        .unwrap();

    let size = if target == Target::Narrow {
        (2, 2)
    } else {
        (4, 4)
    };
    let (para, control) = add_table(&mut doc, 1, "나", size);
    match target {
        Target::Formats => {
            for cell in 0..16 {
                doc.apply_char_format_in_cell_native(
                    0,
                    para,
                    control,
                    cell,
                    0,
                    0,
                    3,
                    r#"{"italic":true}"#,
                )
                .unwrap();
                doc.apply_para_format_in_cell_native(
                    0,
                    para,
                    control,
                    cell,
                    0,
                    r#"{"alignment":"right"}"#,
                )
                .unwrap();
            }
        }
        Target::Merged => {
            doc.merge_table_cells_native(0, para, control, 1, 1, 2, 2)
                .unwrap();
        }
        Target::Narrow => {
            for cell in 0..4 {
                doc.set_cell_properties_native(0, para, control, cell, r#"{"width":6000}"#)
                    .unwrap();
            }
        }
        Target::Plain => {}
    }
    doc
}

fn paste(doc: &mut HwpDocument, how: &str, text: &str, only: Value) -> Value {
    let table = tables(doc)[0];
    let cell = table
        .cells
        .iter()
        .position(|cell| cell.paragraphs[0].text == text);
    let paragraphs = doc.document().sections[0].paragraphs.iter();
    let (para, control) = paragraphs
        .enumerate()
        .find_map(|(para, p)| {
            let table = p
                .controls
                .iter()
                .position(|c| matches!(c, Control::Table(_)));
            table.map(|control| (para, control))
        })
        .unwrap();
    let command = json!({
        "place": {"section": 0, "para": para}, "control": control, "cell": cell.unwrap(), "how": how, "only": only,
    });
    let command = serde_json::from_value(command).unwrap();
    serde_json::from_str(&doc.paste_cells_native(&command).unwrap()).unwrap()
}

/// The cells of a table, with what a person sees of them.
fn form(doc: &HwpDocument, table: &Table) -> Value {
    let info = &doc.document().doc_info;
    let border = |line: &rhwp::model::style::BorderLine| {
        format!("{:?} {} {}", line.line_type, line.width, line.color)
    };
    let cells = table.cells.iter().map(|cell| {
        let look = &info.border_fills[usize::from(cell.border_fill_id) - 1];
        let text = cell.paragraphs.iter().map(|p| {
            let shape = &info.char_shapes[p.char_shapes[0].char_shape_id as usize];
            let alignment = info.para_shapes[usize::from(p.para_shape_id)].alignment;
            json!([p.text, shape.bold, shape.italic, format!("{alignment:?}")])
        });
        json!({
            "place": [cell.row, cell.col, cell.row_span, cell.col_span],
            "size": [cell.width, cell.height],
            "margins": cell.apply_inner_margin.then(|| json!([cell.padding.left, cell.padding.top])),
            "align": format!("{:?}", cell.vertical_align),
            "borders": look.borders.iter().map(border).collect::<Vec<_>>(),
            "background": look.fill.solid.as_ref().map(|fill| fill.background_color),
            "text": text.collect::<Vec<_>>(),
        })
    });
    json!({"size": [table.row_count, table.col_count], "width": table.common.width, "cells": cells.collect::<Vec<_>>()})
}

const BLOCK: [u16; 4] = [0, 0, 1, 1];
const LOWER: [u16; 4] = [1, 0, 2, 1];
const WIDE: [u16; 4] = [0, 0, 1, 2];
const LARGE: [u16; 4] = [0, 0, 5, 4];

/// The name of the file of Hancom's program, the choice, the two tables, the copied cells, the cell with the caret, and the
/// number of copied cells that have no place.
type Case = (
    &'static str,
    &'static str,
    Source,
    Target,
    [u16; 4],
    &'static str,
    u64,
);

const CASES: [Case; 18] = [
    (
        "left",
        "left",
        Source::Formats,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "right",
        "right",
        Source::High,
        Target::Plain,
        BLOCK,
        "나22",
        0,
    ),
    (
        "above",
        "above",
        Source::High,
        Target::Plain,
        BLOCK,
        "나22",
        0,
    ),
    (
        "below",
        "below",
        Source::Formats,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "over",
        "over",
        Source::Formats,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "contents",
        "contents",
        Source::Formats,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "over-merged",
        "over",
        Source::Merged,
        Target::Formats,
        WIDE,
        "나22",
        0,
    ),
    (
        "over-into",
        "over",
        Source::Formats,
        Target::Merged,
        LOWER,
        "나22",
        1,
    ),
    (
        "over-across",
        "over",
        Source::Formats,
        Target::Merged,
        LOWER,
        "나12",
        0,
    ),
    (
        "over-large",
        "over",
        Source::Large,
        Target::Formats,
        LARGE,
        "나22",
        21,
    ),
    (
        "left-large",
        "left",
        Source::Large,
        Target::Formats,
        LARGE,
        "나22",
        0,
    ),
    (
        "above-large",
        "above",
        Source::Large,
        Target::Formats,
        LARGE,
        "나22",
        0,
    ),
    (
        "left-narrow",
        "left",
        Source::Large,
        Target::Narrow,
        LARGE,
        "나12",
        0,
    ),
    (
        "above-narrow",
        "above",
        Source::Large,
        Target::Narrow,
        LARGE,
        "나12",
        0,
    ),
    (
        "left-merged",
        "left",
        Source::Merged,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "above-merged",
        "above",
        Source::Merged,
        Target::Formats,
        BLOCK,
        "나22",
        0,
    ),
    (
        "below-into",
        "below",
        Source::Formats,
        Target::Merged,
        LOWER,
        "나22",
        0,
    ),
    (
        "right-into",
        "right",
        Source::Formats,
        Target::Merged,
        LOWER,
        "나22",
        0,
    ),
];

#[test]
fn a_table_with_pasted_cells_is_the_table_of_hancom() {
    for (name, how, source, target, copied, cell, outside) in CASES {
        let mut doc = prepared(source, target, copied);
        let pasted = paste(&mut doc, how, cell, Value::Null);
        assert_eq!(
            (&pasted["ok"], &pasted["outside"]),
            (&json!(true), &json!(outside)),
            "{name}"
        );
        let wanted = hancom(name);
        let wanted = form(&wanted, tables(&wanted)[0]);
        same(&form(&doc, tables(&doc)[0]), &wanted, name);
        for again in saved(&doc) {
            same(&form(&again, tables(&again)[0]), &wanted, name);
        }
    }
}

fn same(found: &Value, wanted: &Value, name: &str) {
    assert_eq!(found["size"], wanted["size"], "{name}");
    let number = |value: &Value| value.as_i64().unwrap();
    // The program gives the rest of a division to another column.
    let near = |a: &Value, b: &Value| (number(a) - number(b)).abs() <= 2;
    assert!(near(&found["width"], &wanted["width"]), "{name}");
    let cells = |table: &Value| table["cells"].as_array().unwrap().clone();
    let (found, wanted) = (cells(found), cells(wanted));
    assert_eq!(found.len(), wanted.len(), "{name}");
    for (mut found, wanted) in found.into_iter().zip(wanted) {
        if near(&found["size"][0], &wanted["size"][0]) {
            found["size"][0] = wanted["size"][0].clone();
        }
        assert_eq!(found, wanted, "{name}");
    }
}

/// The texts of the cells of the first table.
fn texts(doc: &HwpDocument) -> Vec<String> {
    let cells = tables(doc)[0].cells.iter();
    cells.map(|cell| cell.paragraphs[0].text.clone()).collect()
}

#[test]
fn a_paste_changes_only_the_selected_cells() {
    let mut doc = prepared(Source::Large, Target::Plain, LARGE);
    let before = texts(&doc);
    // The cells 나22, 나23, 나32 and 나33, but not 나23.
    let pasted = paste(&mut doc, "over", "나22", json!([5, 9, 10]));
    assert_eq!(
        (&pasted["block"], &pasted["outside"]),
        (&json!([1, 1, 2, 2]), &json!(27))
    );
    let mut wanted = before;
    for (cell, text) in [(5, "가11"), (9, "가21"), (10, "가22")] {
        wanted[cell] = text.to_string();
    }
    assert_eq!(texts(&doc), wanted);
}

#[test]
fn a_border_through_a_merged_cell_and_too_many_columns_change_nothing() {
    for (how, cell) in [
        ("right", "나12"),
        ("left", "나13"),
        ("below", "나21"),
        ("above", "나31"),
    ] {
        let mut doc = prepared(Source::Formats, Target::Merged, BLOCK);
        let before = doc.export_hwpx_native().unwrap();
        let pasted = paste(&mut doc, how, cell, Value::Null);
        assert_eq!(pasted, json!({"ok": false, "problem": "merged"}), "{how}");
        assert_eq!(doc.export_hwpx_native().unwrap(), before, "{how}");
    }
    let mut doc = document(&["첫 표", "", "끝", "복사할 표", ""]);
    let (para, control) = add_table(&mut doc, 4, "가", (1, 200));
    let all = [0, 0, 0, 199];
    doc.copy_table_cell_range_native(0, para, &[(control, 0, 0)], all)
        .unwrap();
    add_table(&mut doc, 1, "나", (1, 57));
    let pasted = paste(&mut doc, "right", "나11", Value::Null);
    assert_eq!(pasted, json!({"ok": false, "problem": "size"}));
    assert_eq!(tables(&doc)[0].col_count, 57);
}

#[test]
fn copied_cells_can_be_a_table_in_a_cell() {
    let mut doc = prepared(Source::Formats, Target::Formats, BLOCK);
    let table = tables(&doc)[0];
    let cell = table
        .cells
        .iter()
        .position(|cell| cell.paragraphs[0].text == "나22")
        .unwrap();
    doc.paste_internal_in_cell_native(0, 1, 0, cell, 0, 0)
        .unwrap();
    let inner = |doc: &HwpDocument| {
        let table = tables(doc)[0];
        let paragraph = &table.cells[cell].paragraphs[0];
        let Control::Table(inner) = &paragraph.controls[0] else {
            panic!("no table in the cell")
        };
        (paragraph.text.clone(), form(doc, inner))
    };
    let wanted = inner(&hancom("nested"));
    assert_eq!(inner(&doc), wanted);
    for again in saved(&doc) {
        assert_eq!(inner(&again), wanted);
    }
}
