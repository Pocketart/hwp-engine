//! `문자열을 표로` and `표를 문자열로`. Hancom's program (HWP for Mac 12.30.0) made the files from the same text, and this
//! engine makes the same table and the same lines.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{Separator, TableToText, TextRange, TextToTable};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;
use serde_json::json;

mod outline_document {
    include!("../common/outline_document.rs");
}
use outline_document::{document, saved};

fn hancom(name: &str) -> HwpDocument {
    let path = format!("tests/fixtures/functions/{name}.hwpx");
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn paragraphs(doc: &HwpDocument) -> &[Paragraph] {
    &doc.document().sections[0].paragraphs
}

fn texts(paragraphs: &[Paragraph]) -> Vec<&str> {
    paragraphs.iter().map(|p| p.text.as_str()).collect()
}

fn table(doc: &HwpDocument, para: usize) -> &Table {
    let mut controls = paragraphs(doc)[para].controls.iter();
    controls
        .find_map(|control| match control {
            Control::Table(table) => Some(&**table),
            _ => None,
        })
        .unwrap()
}

fn range(start: (usize, usize), end: (usize, usize)) -> TextRange {
    serde_json::from_value(json!({
        "place": {"section": 0, "para": start.0}, "start": start.1, "endPara": end.0, "end": end.1,
    }))
    .unwrap()
}

/// `document` takes the spaces away from both ends of a line, and this function puts them back.
fn with_ends(lines: &[&str]) -> HwpDocument {
    let mut doc = document(lines);
    for (index, line) in lines.iter().enumerate() {
        let start = &line[..line.len() - line.trim_start().len()];
        let end = &line[line.trim_end().len()..];
        for (at, text) in [(0, start), (line.trim_end().chars().count(), end)] {
            if !text.is_empty() {
                doc.insert_text_native(0, index, at, text).unwrap();
            }
        }
    }
    doc
}

/// All paragraphs of the document.
fn whole(doc: &HwpDocument) -> TextRange {
    let last = paragraphs(doc).len() - 1;
    let end = paragraphs(doc)[last].text.chars().count();
    range((0, 0), (last, end))
}

fn to_table(doc: &mut HwpDocument, range: TextRange, separator: Separator, keep: bool) -> String {
    let command = TextToTable {
        range,
        separator,
        keep_separator: keep,
    };
    doc.text_to_table_native(&command).unwrap()
}

/// What a file says about a table and its cells.
fn form(table: &Table) -> serde_json::Value {
    let common = &table.common;
    json!({
        "size": [common.width, common.height],
        "place": [
            format!("{:?}", (common.text_wrap, common.vert_rel_to, common.vert_align, common.horz_rel_to, common.horz_align)),
            format!("{:?}", (common.treat_as_char, common.vertical_offset, common.horizontal_offset)),
        ],
        "margins": [table.outer_margin_left, table.outer_margin_right, table.outer_margin_top, table.outer_margin_bottom],
        "padding": [table.padding.left, table.padding.right, table.padding.top, table.padding.bottom],
        "split": format!("{:?} {}", table.page_break, table.repeat_header),
        "cells": table.cells.iter().map(|cell| json!([
            cell.row, cell.col, cell.width, cell.height, format!("{:?}", cell.vertical_align), texts(&cell.paragraphs),
        ])).collect::<Vec<_>>(),
    })
}

#[test]
fn a_table_from_text_is_the_table_of_hancom() {
    let word = Separator::Word("::".to_string());
    let cases: [(&str, &[&str], Separator, bool); 4] = [
        (
            "text-to-table",
            &[
                "품명\t수량\t단가",
                "사과   12   1,200원",
                "배\t7",
                "",
                "감 \t 3 \t 900원 \t 비고",
                "마지막  줄",
            ],
            Separator::Auto,
            false,
        ),
        (
            "text-to-table-comma",
            &["이름, 부서,전화", "가나, 개발,1,200", "다라,,333", "마바"],
            Separator::Comma,
            true,
        ),
        (
            "text-to-table-word",
            &["하나::둘::셋", "넷:다섯::여섯", "일곱/여덟;아홉/열"],
            word,
            false,
        ),
        // A separator at the end of a line starts no cell, and one at the start leaves an empty cell.
        (
            "text-to-table-edge",
            &[
                "\t가\t\t나\t",
                "다      라",
                "    마   바  사",
                "아\t\t",
                "뒤",
            ],
            Separator::Auto,
            false,
        ),
    ];
    for (name, lines, separator, keep) in cases {
        let mut doc = with_ends(lines);
        if name == "text-to-table" {
            let bold = r#"{"bold":true,"fontSize":1400}"#;
            doc.apply_char_format_native(0, 0, 0, 8, bold).unwrap();
            doc.apply_para_format_native(0, 0, r#"{"alignment":"center"}"#)
                .unwrap();
        }
        let all = whole(&doc);
        to_table(&mut doc, all, separator, keep);
        let wanted = hancom(name);
        assert_eq!(form(table(&doc, 0)), form(table(&wanted, 0)), "{name}");
        assert_eq!(paragraphs(&doc).len(), 1, "{name}");
        for again in saved(&doc) {
            assert_eq!(form(table(&again, 0)), form(table(&wanted, 0)), "{name}");
            assert_eq!(again.page_count(), 1);
        }
        // Each line keeps its format, and a cell without text has the plain format.
        let format = |doc: &HwpDocument, cell: usize| {
            let paragraph = &table(doc, 0).cells[cell].paragraphs[0];
            let info = &doc.document().doc_info;
            let shape = &info.char_shapes[paragraph.char_shapes[0].char_shape_id as usize];
            let alignment = info.para_shapes[usize::from(paragraph.para_shape_id)].alignment;
            (shape.bold, shape.base_size, format!("{alignment:?}"))
        };
        for cell in [0, 1, 4] {
            assert_eq!(
                format(&doc, cell),
                format(&wanted, cell),
                "{name}, cell {cell}"
            );
        }
    }
}

#[test]
fn the_text_around_the_selection_stays_in_the_paragraph_of_the_table() {
    let mut doc = document(&[
        "앞에 있는 문단",
        "머리 가\t나",
        "다\t라",
        "마\t바 꼬리",
        "뒤에 있는 문단",
    ]);
    let made = to_table(&mut doc, range((1, 3), (3, 3)), Separator::Auto, false);
    assert!(
        made.contains(r#""paraIdx":1,"controlIdx":0,"rows":3,"columns":2"#),
        "{made}"
    );
    let wanted = hancom("text-to-table-part");
    assert_eq!(
        texts(paragraphs(&doc)),
        ["앞에 있는 문단", "머리  꼬리", "뒤에 있는 문단"]
    );
    assert_eq!(texts(paragraphs(&doc)), texts(paragraphs(&wanted)));
    assert_eq!(form(table(&doc, 1)), form(table(&wanted, 1)));
    for again in saved(&doc) {
        assert_eq!(form(table(&again, 1)), form(table(&wanted, 1)));
        assert_eq!(
            paragraphs(&again)[1].control_text_positions(),
            paragraphs(&doc)[1].control_text_positions()
        );
    }
}

/// The lines of a diagram go away, but no letter and no object.
#[test]
fn a_diagram_becomes_a_table_with_all_its_objects() {
    let mut doc = with_ends(&[
        "┌────┬────┐",
        "│ 가 │ 나 │",
        "├────┼────┤",
        "│다│라│  ",
        "  │마│바",
        "",
        "└────┴────┘",
        "끝",
    ]);
    // A note before the first line of a row, one after the last line, one between two rows, and one in an empty line.
    for (para, offset) in [(5, 0), (3, 7), (2, 11), (1, 0)] {
        doc.insert_footnote_native(0, para, offset).unwrap();
    }
    to_table(&mut doc, range((0, 0), (7, 1)), Separator::Lines, false);
    let made = table(&doc, 0);
    let cells: Vec<(&str, usize)> = made
        .cells
        .iter()
        .map(|cell| {
            (
                cell.paragraphs[0].text.as_str(),
                cell.paragraphs[0].controls.len(),
            )
        })
        .collect();
    assert_eq!((made.row_count, made.col_count), (6, 2));
    assert_eq!(
        cells,
        [
            (" 가 ", 1),
            (" 나 ", 0),
            ("├────┼────┤", 1),
            ("", 0),
            ("다", 0),
            ("라  ", 1),
            ("마", 0),
            ("바", 0),
            ("", 1),
            ("", 0),
            ("끝", 0),
            ("", 0),
        ]
    );
}

fn to_text(doc: &mut HwpDocument, para: usize, separator: Separator) -> String {
    let place = serde_json::from_value(json!({"section": 0, "para": para})).unwrap();
    let command = TableToText {
        place,
        control: 0,
        separator,
    };
    doc.table_to_text_native(&command).unwrap()
}

#[test]
fn the_lines_of_a_table_are_those_of_hancom() {
    let lines = [
        "표 앞의 문단",
        "가\t나\t다",
        "라 첫째라 둘째\t마\t바",
        "사\t아\t자",
        "표 뒤의 문단",
    ];
    let mut doc = document(&lines);
    to_table(&mut doc, range((1, 0), (3, 5)), Separator::Tab, false);
    doc.split_paragraph_in_cell_native(0, 1, 0, 3, 0, 4, None)
        .unwrap();
    doc.merge_table_cells_native(0, 1, 0, 2, 0, 2, 1).unwrap();
    let made = to_text(&mut doc, 1, Separator::Word(" :: ".to_string()));
    assert!(made.contains(r#""paraIdx":1,"endParaIdx":5"#), "{made}");
    // The document of Hancom's program had an empty paragraph after the table.
    doc.insert_paragraph_native(0, 6).unwrap();
    let wanted = hancom("table-to-text");
    assert_eq!(texts(paragraphs(&doc)), texts(paragraphs(&wanted)));
    for again in saved(&doc) {
        assert_eq!(texts(paragraphs(&again)), texts(paragraphs(&wanted)));
    }
}

#[test]
fn a_table_from_text_gives_the_same_text_again() {
    let lines = ["시작", "가\t나", "다\t\t라", "끝"];
    let mut doc = document(&lines);
    to_table(&mut doc, range((1, 0), (2, 4)), Separator::Auto, false);
    to_text(&mut doc, 1, Separator::Tab);
    assert_eq!(
        texts(paragraphs(&doc)),
        ["시작", "가\t나\t", "다\t\t라", "끝"]
    );
    let last = doc.build_page_render_tree(0).unwrap();
    assert!(!last.root.children.is_empty());
}
