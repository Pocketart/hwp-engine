//! A cell can be narrower than one letter. Its text still gets lines, and each line has at least one letter.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{Separator, TextToTable};
use rhwp::model::control::Control;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;
use serde_json::json;
use std::sync::mpsc;
use std::time::Duration;

mod outline_document {
    include!("../common/outline_document.rs");
}
use outline_document::document;

/// Lines of text with this format become a table with so many columns. The text is in the first one.
fn narrow(lines: &[String], format: &str, columns: usize) -> HwpDocument {
    let lines: Vec<String> = lines
        .iter()
        .map(|line| format!("{line}{}끝", "|".repeat(columns - 1)))
        .collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut doc = document(&lines);
    for para in 0..lines.len() {
        doc.apply_para_format_native(0, para, format).unwrap();
    }
    let last = lines.len() - 1;
    let range = json!({"place": {"section": 0, "para": 0}, "start": 0, "endPara": last, "end": lines[last].chars().count()});
    let command = TextToTable {
        range: serde_json::from_value(range).unwrap(),
        separator: Separator::Characters("|".into()),
        keep_separator: false,
    };
    doc.text_to_table_native(&command).unwrap();
    doc
}

fn table(doc: &HwpDocument) -> &Table {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let mut controls = paragraphs.iter().flat_map(|paragraph| &paragraph.controls);
    controls
        .find_map(|control| match control {
            Control::Table(table) => Some(&**table),
            _ => None,
        })
        .unwrap()
}

/// Fails if the lines of a cell do not go forward. Without an end of the work, it fails after two minutes.
fn lines_go_forward(lines: Vec<String>, format: &'static str, columns: Vec<usize>) {
    let (send, result) = mpsc::channel();
    std::thread::spawn(move || {
        for columns in columns {
            let doc = narrow(&lines, format, columns);
            for (cell, line) in table(&doc).cells.iter().step_by(columns).zip(&lines) {
                let paragraph = &cell.paragraphs[0];
                let starts: Vec<u32> = paragraph
                    .line_segs
                    .iter()
                    .map(|seg| seg.text_start)
                    .collect();
                let forward = starts.windows(2).all(|pair| pair[0] < pair[1]);
                if paragraph.text != *line || starts.is_empty() || !forward {
                    let fault = format!("{columns} columns, {format}: {line:?} {starts:?}");
                    send.send(Some(fault)).unwrap();
                    return;
                }
            }
        }
        send.send(None).unwrap();
    });
    let fault = result.recv_timeout(Duration::from_secs(120));
    assert_eq!(fault.expect("the lines have no end"), None);
}

#[test]
fn a_mark_at_the_start_of_a_line_before_a_long_number() {
    lines_go_forward(vec!["6\u{2024}25전쟁".into()], "{}", vec![40]);
}

/// Letters and marks in an order that looks like chance, in cells of many widths.
#[test]
fn any_text_has_lines_in_a_cell_of_any_width() {
    let letters: Vec<char> = "가나다 가a1b2.,)(․·%“”<>*-  漢、".chars().collect();
    let mut number = 0x9E37_79B9_7F4A_7C15_u64;
    let mut below = |end: usize| {
        number ^= number << 13;
        number ^= number >> 7;
        number ^= number << 17;
        (number >> 11) as usize % end
    };
    let lines: Vec<String> = (0..6)
        .map(|_| {
            let middle: String = (0..600).map(|_| letters[below(letters.len())]).collect();
            format!("가{middle}나")
        })
        .collect();
    for format in [
        "{}",
        r#"{"indent":-3000}"#,
        r#"{"indent":2000,"marginLeft":1000}"#,
        r#"{"koreanBreakUnit":1}"#,
    ] {
        lines_go_forward(lines.clone(), format, vec![2, 9, 20, 45, 100]);
    }
}
