//! Each amount stays in its cell: in the saved file, on the pages, and after new and deleted rows and columns.
//!
//! A document can have all its amounts, and each of them can be visible, while two of them are in the wrong cells. Then a
//! budget is wrong, and a check that only counts finds nothing. So these tests write another amount into each cell of real
//! documents and look for each one in its row and its column.
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};

use amounts::{rows_and_columns, values_of, with_amounts, Value, BYTES};
use everything_in::{changes, difference, everything, no_changes};
use lost_letters::{elsewhere, of_each_page};
use rhwp::DocumentCore;
use serde_json::json;

#[allow(dead_code)]
mod amounts {
    include!("../common/amounts.rs");
}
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
            let same =
                |one: &Value, other: &Value| one.place() == other.place() && one.text == other.text;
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
        for fault in rows_and_columns(&mut doc).1 {
            faults.push(format!("{name}, {fault}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

tests_of_parts!(part);
