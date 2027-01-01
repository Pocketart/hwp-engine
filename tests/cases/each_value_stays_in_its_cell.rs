//! Each amount stays in its cell: in the saved file, on the pages, and after new and deleted rows and columns.
//!
//! A document can have all its amounts, and each of them can be visible, while two of them are in the wrong cells. Then a
//! budget is wrong, and a check that only counts finds nothing. So these tests write another amount into each cell of real
//! documents and look for each one in its row and its column.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use everything_in::{changes, difference, everything, no_changes};
use lost_letters::{elsewhere, of_each_page};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::DocumentCore;
use serde_json::json;

mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}
#[macro_use]
mod parts {
    include!("../common/parts.rs");
}

/// A cell of any table: the place of the paragraph with the outer table, the way to the first paragraph of the cell, the
/// row, the column and the text.
#[derive(Clone, Debug, PartialEq)]
struct Value {
    section: usize,
    para: usize,
    path: Vec<(usize, usize, usize)>,
    row: u16,
    column: u16,
    text: String,
}

fn values_of(doc: &DocumentCore) -> Vec<Value> {
    fn table(table: &Table, outer: &Value, control: usize, found: &mut Vec<Value>) {
        for (index, cell) in table.cells.iter().enumerate() {
            let mut value = outer.clone();
            value.path.push((control, index, 0));
            (value.row, value.column) = (cell.row, cell.col);
            value.text = cell.paragraphs.iter().map(|para| &*para.text).collect();
            value.text.retain(|letter| letter != '\u{fffc}');
            found.push(value.clone());
            paragraphs(&cell.paragraphs, &value, found);
        }
    }
    fn paragraphs(all: &[Paragraph], outer: &Value, found: &mut Vec<Value>) {
        for (index, para) in all.iter().enumerate() {
            let mut outer = outer.clone();
            match outer.path.last_mut() {
                Some(last) => last.2 = index,
                None => outer.para = index,
            }
            for (control, object) in para.controls.iter().enumerate() {
                if let Control::Table(one) = object {
                    table(one, &outer, control, found);
                }
            }
        }
    }
    let mut found = Vec::new();
    for (section, content) in doc.document().sections.iter().enumerate() {
        let outer = Value {
            section,
            para: 0,
            path: Vec::new(),
            row: 0,
            column: 0,
            text: String::new(),
        };
        paragraphs(&content.paragraphs, &outer, &mut found);
    }
    found
}

/// The file in each format, opened again.
fn saved(doc: &DocumentCore) -> [(&'static str, DocumentCore); 2] {
    let open = |bytes: Vec<u8>| DocumentCore::from_bytes(&bytes).unwrap();
    [
        ("HWPX", open(doc.export_hwpx_native().unwrap())),
        ("HWP", open(doc.export_hwp_with_adapter_snapshot().unwrap())),
    ]
}

const BUDGET: [[&str; 3]; 3] = [
    ["항목", "변경 전", "변경 후"],
    ["인건비", "₩170,000,000", "₩30,000,000"],
    ["장비비", "₩30,000,000", "₩170,000,000"],
];

/// A real notice with this table at its start.
fn budget(rows: [[&str; 3]; 3]) -> (DocumentCore, usize) {
    let notice = "samples/public/06_2027년_글로벌_강소기업_1,000+_프로젝트_모집공고.hwpx";
    let mut doc = DocumentCore::from_bytes(&std::fs::read(notice).unwrap()).unwrap();
    let made = doc.create_table_native(0, 3, 0, 3, 3).unwrap();
    let made: serde_json::Value = serde_json::from_str(&made).unwrap();
    let para = made["paraIdx"].as_u64().unwrap() as usize;
    for (cell, text) in rows.concat().iter().enumerate() {
        doc.insert_text_in_cell_native(0, para, 0, cell, 0, 0, text)
            .unwrap();
    }
    (doc, para)
}

fn rows_of(doc: &DocumentCore, para: usize) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new(); 3]; 3];
    for value in values_of(doc) {
        if (value.section, value.para, value.path.len()) == (0, para, 1) {
            rows[value.row as usize][value.column as usize] = value.text;
        }
    }
    rows
}

#[test]
fn a_saved_budget_has_each_amount_in_its_row_and_its_column() {
    let (doc, para) = budget(BUDGET);
    for (format, opened) in saved(&doc) {
        assert_eq!(rows_of(&opened, para), BUDGET, "{format}");
        let changed = changes(&everything(doc.document()), &everything(opened.document()));
        assert_eq!(changed["at another place"], json!([]), "{format}");
    }
    assert_eq!(elsewhere(&doc), [] as [String; 0]);
}

/// One line that is not there does not move the same lines after it.
#[test]
fn a_lost_line_is_not_a_line_at_another_place() {
    let lines = |text: &str| -> Vec<String> { text.chars().map(String::from).collect() };
    for (before, after, lost, new, moved) in [
        ("aebecede", "abecede", "e", "", ""),
        ("abecede", "aebecede", "", "e", ""),
        ("abcdef", "abdecf", "", "", "c"),
        ("abcdef", "fbcdea", "", "", "af"),
        ("abc", "xyz", "abc", "xyz", ""),
        ("", "ab", "", "ab", ""),
        ("abcabba", "abcabba", "", "", ""),
    ] {
        let found = changes(&lines(before), &lines(after));
        let side = |name: &str| -> String {
            let side = found[name].as_array().unwrap().iter();
            let mut letters: Vec<&str> = side.map(|line| line.as_str().unwrap()).collect();
            letters.sort();
            letters.concat()
        };
        let sides = ["only before", "only after", "at another place"].map(side);
        assert_eq!(sides, [lost, new, moved], "{before} {after}");
    }
}

/// Both documents have the same letters, the same numbers and the same lines. Only the places are different.
#[test]
fn the_checks_find_two_amounts_that_change_their_cells() {
    let mut wrong = BUDGET;
    (wrong[1][1], wrong[2][1]) = (BUDGET[2][1], BUDGET[1][1]);
    (wrong[1][2], wrong[2][2]) = (BUDGET[2][2], BUDGET[1][2]);
    let ((right, _), (wrong, _)) = (budget(BUDGET), budget(wrong));
    let lines = [&right, &wrong].map(|doc| everything(doc.document()));
    let counted = difference(&lines[0], &lines[1]);
    assert_eq!(counted, json!({"only before": [], "only after": []}));
    assert_ne!(changes(&lines[0], &lines[1]), no_changes());

    let pages = [&right, &wrong].map(|doc| of_each_page(doc, true));
    let same = |what: &dyn Fn(usize, usize) -> bool| (0..pages[0].len()).all(|page| what(0, page));
    assert!(same(&|_, page| pages[0][page].all == pages[1][page].all));
    assert!(!same(
        &|_, page| pages[0][page].places() == pages[1][page].places()
    ));
}

/// Longer documents need too much time here. `the_pages_after_edits_of_all_types` also compares their places.
const PAGES: u32 = 8;
const BYTES: u64 = 600_000;

fn documents(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            documents(&path, found);
        } else if matches!(path.extension(), Some(kind) if kind == "hwp" || kind == "hwpx")
            && path.metadata().unwrap().len() < BYTES
        {
            found.push(path);
        }
    }
}

/// Writes another amount into each cell of a document. Gives none for a document without a table.
fn with_amounts(path: &Path) -> Option<DocumentCore> {
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).ok()?;
    let values = values_of(&doc);
    if doc.page_count() > PAGES || values.is_empty() {
        return None;
    }
    doc.begin_batch_native().unwrap();
    for (number, value) in values.iter().enumerate() {
        let amount = format!("₩{},{:03}", number / 1000 + 1, number % 1000);
        doc.insert_text_in_cell_by_path(value.section, value.para, &value.path, 0, &amount)
            .unwrap();
    }
    doc.end_batch_native().unwrap();
    Some(doc)
}

/// The amounts of a table in the order of its rows and in the order of its columns, and the amounts beside each other.
fn order(doc: &DocumentCore, section: usize, para: usize, control: usize) -> [Vec<String>; 2] {
    let mut cells: Vec<Value> = values_of(doc);
    cells.retain(|value| {
        (value.section, value.para, value.path.len()) == (section, para, 1)
            && value.path[0].0 == control
            && !value.text.is_empty()
    });
    let text = |cells: &[Value]| cells.iter().map(|value| value.text.clone()).collect();
    cells.sort_by_key(|value| (value.row, value.column));
    let rows = text(&cells);
    cells.sort_by_key(|value| (value.column, value.row));
    [rows, text(&cells)]
}

/// A new row or column has no amount, and a deleted one takes its amounts with it. All others stay in order.
fn rows_and_columns(name: &str, doc: &mut DocumentCore, faults: &mut Vec<String>) {
    let sections = doc.document().sections.iter().enumerate();
    let first = sections
        .flat_map(|(s, section)| {
            let paragraphs = section.paragraphs.iter().enumerate();
            paragraphs.flat_map(move |(p, para)| {
                let controls = para.controls.iter().enumerate();
                controls.filter_map(move |(c, control)| match control {
                    Control::Table(table) if table.row_count > 2 && table.col_count > 2 => {
                        Some((s, p, c, table.row_count / 2, table.col_count / 2))
                    }
                    _ => None,
                })
            })
        })
        .next();
    let Some((s, p, c, row, column)) = first else {
        return;
    };
    for command in ["new row", "new column", "deleted row", "deleted column"] {
        let before = order(doc, s, p, c);
        let done = match command {
            "new row" => doc.insert_table_row_native(s, p, c, row, true),
            "new column" => doc.insert_table_column_native(s, p, c, column, true),
            "deleted row" => doc.delete_table_row_native(s, p, c, row),
            _ => doc.delete_table_column_native(s, p, c, column),
        };
        if done.is_err() {
            continue;
        }
        let after = order(doc, s, p, c);
        let stays: BTreeSet<&String> = after[0].iter().collect();
        for (before, after) in before.iter().zip(&after) {
            let wanted = before.iter().filter(|text| stays.contains(text));
            if !wanted.eq(after) || command.starts_with("new") && before.len() != after.len() {
                faults.push(format!("{name}, {command}: {before:?}, then {after:?}"));
            }
        }
    }
}

fn part(number: usize) {
    let mut found = Vec::new();
    documents(Path::new("samples"), &mut found);
    let mut faults = Vec::new();
    for path in parts::files_of_part(number, found, |path| path) {
        let Some(mut doc) = with_amounts(&path) else {
            continue;
        };
        let name = path.display().to_string();
        let values = values_of(&doc);
        for text in elsewhere(&doc).iter().take(3) {
            faults.push(format!("{name}, on a page: {text}"));
        }
        for (format, opened) in saved(&doc) {
            let after = values_of(&opened);
            // A file can have the controls of a paragraph in another order. The tables stay in order.
            let place = |value: &Value| {
                let path = value.path.iter().map(|(_, cell, para)| (*cell, *para));
                let path: Vec<(usize, usize)> = path.collect();
                (value.section, value.para, path, value.row, value.column)
            };
            let same =
                |one: &Value, other: &Value| place(one) == place(other) && one.text == other.text;
            let other = values
                .iter()
                .zip(&after)
                .find(|(one, other)| !same(one, other));
            if values.len() != after.len() || other.is_some() {
                let count = (values.len(), after.len());
                faults.push(format!(
                    "{name}, a {format} file: {count:?} cells, {other:?}"
                ));
            }
            for text in elsewhere(&opened).iter().take(3) {
                faults.push(format!("{name}, on a page of a {format} file: {text}"));
            }
        }
        rows_and_columns(&name, &mut doc, &mut faults);
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

tests_of_parts!(part);
