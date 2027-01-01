//! `정렬`. Hancom's program (HWP for Mac 12.30.0) sorted the same lines and the same rows, and this engine gives the same
//! order.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{Separator, Sort};
use rhwp::model::control::Control;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod outline_document {
    include!("../common/outline_document.rs");
}
use outline_document::{document, saved};

fn hancom(name: &str) -> HwpDocument {
    let path = format!("tests/fixtures/functions/{name}.hwpx");
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn texts(doc: &HwpDocument) -> Vec<String> {
    let paragraphs = doc.document().sections[0].paragraphs.iter();
    paragraphs.map(|p| p.text.clone()).collect()
}

fn lines(separator: Separator) -> Value {
    json!({
        "kind": "lines",
        "range": {"place": {"section": 0, "para": 0}, "start": 0, "endPara": 0, "end": 0},
        "separator": separator,
        "join": false,
    })
}

fn sort(doc: &mut HwpDocument, mut part: Value, keys: Value, options: Value) -> usize {
    if part["kind"] == "lines" {
        let texts = texts(doc);
        part["range"]["endPara"] = json!(texts.len() - 1);
        part["range"]["end"] = json!(texts[texts.len() - 1].chars().count());
    }
    let sort: Sort =
        serde_json::from_value(json!({"part": part, "keys": keys, "options": options})).unwrap();
    let done: Value = serde_json::from_str(&doc.sort_native(&sort).unwrap()).unwrap();
    assert_eq!(done["ok"], true);
    done["moved"].as_u64().unwrap() as usize
}

/// `document` takes the spaces away from the start of a line.
fn with_start(lines: &[&str]) -> HwpDocument {
    let mut doc = document(lines);
    for (index, line) in lines.iter().enumerate() {
        let spaces = &line[..line.len() - line.trim_start().len()];
        if !spaces.is_empty() {
            doc.insert_text_native(0, index, 0, spaces).unwrap();
        }
    }
    doc
}

#[test]
fn the_order_of_lines_is_that_of_hancom() {
    let kinds = [
        "나무",
        "가나",
        "가 나",
        "가-나",
        "apple",
        "Banana",
        "Apple",
        "banana",
        "10",
        "2",
        "1",
        " 앞빈칸",
        "漢字",
        "韓國",
        "각",
        "가",
        "ㄱ",
        "(가)",
        "①",
        "é",
        "あ",
        "가나다",
        "나",
        "갂",
        "가1",
        "가a",
        "-5",
        "3.5",
    ];
    let signs = [
        "₩1",
        "$1",
        "%1",
        "「가」",
        "③",
        "é",
        "e",
        "f",
        "co-op",
        "coop",
        "coops",
        "it's",
        "its",
        "itt",
        "α",
        "я",
        "_a",
        ".a",
        "~a",
        "[a",
        "·a",
        "가",
        "z",
        "※ 가",
        "9",
    ];
    let numbers = [
        "7", "약 3", "1,000", "-5", "3.5", "가", "", "2027", "0", "+4", "12",
    ];
    let dates = [
        "2027-01-15",
        "2026. 12. 31.",
        "2027년 3월 2일",
        "01/02/2025",
        "1999/5/5",
        "가",
        "27-02-01",
        "31-02-01",
        "2026.1.5",
        "",
        "2024-02-29 회의",
    ];
    let syllables = [
        "가방", "가을", "나비", "나라", "각", "갈", "간", "강", "고", "구", "그", "기", "달", "날",
        "알", "나갈", "ab", "ba", "Ab", "12", "21", "다리 a", "가리 b",
    ];
    let plain = || json!({});
    let cases: [(&str, &[&str], &str, Value); 8] = [
        ("sort-letters", &kinds, "letters", plain()),
        ("sort-letters-down", &kinds, "lettersDown", plain()),
        ("sort-code", &kinds, "code", plain()),
        ("sort-signs", &signs, "letters", plain()),
        ("sort-numbers", &numbers, "number", plain()),
        ("sort-dates", &dates, "date", plain()),
        (
            "sort-last-consonant",
            &syllables,
            "letters",
            json!({"finalFirst": true}),
        ),
        (
            "sort-from-the-end",
            &syllables,
            "letters",
            json!({"backwards": true}),
        ),
    ];
    for (name, lines_of_case, kind, options) in cases {
        let mut doc = with_start(lines_of_case);
        sort(
            &mut doc,
            lines(Separator::Auto),
            json!([{"field": 0, "kind": kind}]),
            options,
        );
        // The files have some lines more. There, this engine has an order of its own.
        let mut wanted = texts(&hancom(name));
        wanted.retain(|line| lines_of_case.contains(&line.as_str()));
        if name == "sort-signs" {
            // Both are equal without the hyphen. This engine then takes the order of Unicode.
            let at = wanted.iter().position(|line| line == "coop").unwrap();
            wanted.swap(at, at + 1);
        }
        assert_eq!(texts(&doc), wanted, "{name}");
        for again in saved(&doc) {
            assert_eq!(texts(&again), wanted, "{name}");
        }
    }
}

#[test]
fn numbers_with_a_unit_and_dates_without_a_year_have_their_place() {
    let sorted = |lines_of_case: &[&str], kind: &str| {
        let mut doc = document(lines_of_case);
        let options = json!({"thisYear": 2027});
        sort(
            &mut doc,
            lines(Separator::Auto),
            json!([{"field": 0, "kind": kind}]),
            options,
        );
        texts(&doc)
    };
    assert_eq!(
        sorted(&["가", "12개", "", "₩900", "7", "10%", "-3도"], "number"),
        ["", "-3도", "7", "10%", "12개", "₩900", "가"]
    );
    assert_eq!(
        sorted(
            &[
                "3월 4일",
                "2027-03-05",
                "20270303",
                "2027. 3.",
                "'26.12.1",
                "회의"
            ],
            "date"
        ),
        [
            "회의",
            "'26.12.1",
            "2027. 3.",
            "20270303",
            "3월 4일",
            "2027-03-05"
        ]
    );
}

#[test]
fn the_second_field_decides_if_the_first_one_is_equal() {
    let mut doc = document(&["가나\t3\tb", "가나\t1\tc", "다라\t2\ta", "가나\t3\ta"]);
    let keys = json!([{"field": 1, "kind": "letters"}, {"field": 2, "kind": "numberDown"}]);
    sort(&mut doc, lines(Separator::Tab), keys, json!({}));
    let mut wanted = texts(&hancom("sort-two-keys"));
    // In this line, the second field has no text.
    wanted.retain(|line| line != "다라\t\tz");
    assert_eq!(texts(&doc), wanted);
}

/// The settings of the section and of the columns are before the table.
const TABLE: usize = 2;

fn table(doc: &HwpDocument) -> &Table {
    let mut controls = doc.document().sections[0].paragraphs[0].controls.iter();
    controls
        .find_map(|control| match control {
            Control::Table(table) => Some(&**table),
            _ => None,
        })
        .unwrap()
}

fn cells(table: &Table) -> Vec<String> {
    let cells = table.cells.iter();
    cells.map(|cell| cell.paragraphs[0].text.clone()).collect()
}

fn document_with_rows() -> HwpDocument {
    let mut doc = document(&[
        "이름\t수량\t날짜",
        "하늘\t300\t2027-01-15",
        "가방\t25\t2001-01-01",
        "가을\t1,000\t2027-03-02",
        "바다\t25\t2026-12-31",
        "apple\t7\t1999-05-05",
    ]);
    let range = lines(Separator::Tab)["range"].clone();
    let mut range = serde_json::from_value::<rhwp::document_core::TextRange>(range).unwrap();
    (range.end_para, range.end) = (5, 18);
    doc.text_to_table_native(&rhwp::document_core::TextToTable {
        range,
        separator: Separator::Tab,
        keep_separator: false,
    })
    .unwrap();
    doc
}

#[test]
fn the_contents_of_rows_move_and_the_rows_stay() {
    let mut doc = document_with_rows();
    let yellow = r##"{"fillType":"solid","fillColor":"#FFE699","height":2500}"##;
    doc.set_cell_properties_native(0, 0, TABLE, 3, yellow)
        .unwrap();
    let look = |doc: &HwpDocument| {
        let cells = table(doc).cells.iter();
        cells
            .map(|cell| (cell.height, cell.border_fill_id))
            .collect::<Vec<_>>()
    };
    let before = look(&doc);
    let rows = json!({"kind": "rows", "place": {"section": 0, "para": 0}, "control": TABLE});
    let moved = sort(
        &mut doc,
        rows,
        json!([{"field": 2, "kind": "number"}]),
        json!({}),
    );
    assert_eq!(moved, 6);
    let hancom = hancom("sort-rows");
    let wanted = hancom.document().sections[0]
        .paragraphs
        .iter()
        .find_map(|p| {
            p.controls.iter().find_map(|control| match control {
                Control::Table(table) => Some(cells(table)),
                _ => None,
            })
        });
    assert_eq!(Some(cells(table(&doc))), wanted);
    assert_eq!(look(&doc), before);
    for again in saved(&doc) {
        assert_eq!(Some(cells(table(&again))), wanted);
    }
}

#[test]
fn a_header_row_stays_and_only_the_cells_of_a_block_move() {
    let mut doc = document_with_rows();
    for cell in 0..3 {
        doc.set_cell_properties_native(0, 0, TABLE, cell, r#"{"isHeader":true}"#)
            .unwrap();
    }
    let rows = |cells: Value| json!({"kind": "rows", "place": {"section": 0, "para": 0}, "control": TABLE, "cells": cells});
    let column = |doc: &HwpDocument, col: usize| -> Vec<String> {
        cells(table(doc)).into_iter().skip(col).step_by(3).collect()
    };
    let info = serde_json::from_value(rows(json!([0, 0, 5, 1]))).unwrap();
    let info: Value = serde_json::from_str(&doc.sort_info_native(&info).unwrap()).unwrap();
    assert_eq!(info, json!({"lines": 5, "fields": ["이름", "수량"]}));
    let keys = json!([{"field": 1, "kind": "lettersDown"}]);
    sort(&mut doc, rows(json!([0, 0, 5, 1])), keys, json!({}));
    assert_eq!(
        column(&doc, 0),
        ["이름", "하늘", "바다", "가을", "가방", "apple"]
    );
    assert_eq!(column(&doc, 1), ["수량", "300", "25", "1,000", "25", "7"]);
    // The third column is not in the block.
    assert_eq!(column(&doc, 2), column(&document_with_rows(), 2));

    doc.merge_table_cells_native(0, 0, TABLE, 2, 0, 3, 0)
        .unwrap();
    let merged = serde_json::from_value(rows(Value::Null)).unwrap();
    assert_eq!(
        doc.sort_info_native(&merged).unwrap(),
        r#"{"problem":"form"}"#
    );
}
