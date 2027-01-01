//! `셀 붙이기`, `문자열을 표로`, `표를 문자열로` and `정렬` lose no text, no format, no number, no picture, no comment and no
//! reference. Only the cells that a person chose lose their content.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{PasteCells, Sort, TableToText, TextToTable};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod everything_in {
    include!("../common/everything_in.rs");
}
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}
use everything_in::{difference, everything_in, letters_in};
use nothing_lost::{numbers, open, proof, rich, Pages, REPORT, TABLE};

/// The objects that count on.
const COUNTED: [&str; 5] = ["Table", "Picture", "Equation", "Footnote", "Endnote"];

fn table(doc: &HwpDocument, [section, para, control]: [usize; 3]) -> &Table {
    match &doc.document().sections[section].paragraphs[para].controls[control] {
        Control::Table(table) => table,
        _ => panic!("There is no table in {section} {para} {control}"),
    }
}

fn place([section, para, control]: [usize; 3]) -> Value {
    json!({"place": {"section": section, "para": para}, "control": control})
}

/// The lines of each cell, in the order of the rows.
fn contents(doc: &HwpDocument, at: [usize; 3]) -> Vec<Vec<String>> {
    let cells = table(doc, at).cells.iter();
    cells
        .map(|cell| everything_in(doc.document(), &cell.paragraphs))
        .collect()
}

/// Without the lines of tables and cells: their places and sizes can change.
fn without_cells(lines: &[String]) -> Vec<String> {
    let lines = lines.iter().map(|line| line.trim_start().to_string());
    lines
        .filter(|line| !line.starts_with("cell ") && !line.starts_with("table "))
        .collect()
}

fn answer(text: String) -> Value {
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    answer
}

/// Copies cells, pastes them, and compares each cell. Gives the answer of the command.
fn paste(
    name: &str,
    doc: &mut HwpDocument,
    pages: Pages,
    (source, block): ([usize; 3], [u16; 4]),
    (target, cell): ([usize; 3], usize),
    how: &str,
    only: Option<Vec<usize>>,
) -> Value {
    let copied: Vec<Vec<String>> = {
        let [top, left, bottom, right] = block;
        let cells = table(doc, source).cells.iter();
        let cells = cells.filter(|cell| {
            (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.col)
        });
        cells
            .map(|cell| everything_in(doc.document(), &cell.paragraphs))
            .collect()
    };
    let old = contents(doc, target);
    let counts = |doc: &HwpDocument| {
        let numbers = numbers(doc);
        COUNTED.map(|kind| numbers.get(kind).cloned().unwrap_or_default())
    };
    let before_numbers = counts(doc);
    doc.copy_table_cell_range_native(source[0], source[1], &[(source[2], 0, 0)], block)
        .unwrap();

    let mut done = Value::Null;
    let [before, after] = proof(name, doc, pages, |doc| {
        done = answer(if how == "nested" {
            doc.paste_internal_in_cell_native(target[0], target[1], target[2], cell, 0, 0)
                .unwrap()
        } else {
            let mut command = place(target);
            command["cell"] = json!(cell);
            command["how"] = json!(how);
            command["only"] = json!(only);
            let command: PasteCells = serde_json::from_value(command).unwrap();
            doc.paste_cells_native(&command).unwrap()
        });
    });

    let new = contents(doc, target);
    let outside = done["outside"].as_u64().unwrap_or(0) as usize;
    let mut lost: Vec<String> = Vec::new();
    let mut added: Vec<String> = copied.concat();
    match how {
        "over" | "contents" => {
            assert_eq!(new.len(), old.len(), "{name}");
            let changed: Vec<usize> = (0..new.len())
                .filter(|&cell| new[cell] != old[cell])
                .collect();
            assert_eq!(changed.len() + outside, copied.len(), "{name}: {changed:?}");
            if let Some(only) = &only {
                assert!(
                    changed.iter().all(|cell| only.contains(cell)),
                    "{name}: {changed:?}"
                );
            }
            lost = changed.iter().flat_map(|&cell| old[cell].clone()).collect();
            added = changed.iter().flat_map(|&cell| new[cell].clone()).collect();
            // Each changed cell has the content of one copied cell.
            for &cell in &changed {
                assert!(
                    copied.contains(&new[cell]),
                    "{name}: cell {cell}: {:#?}",
                    new[cell]
                );
            }
            if outside == 0 {
                let rest = difference(&copied.concat(), &added);
                assert_eq!(rest, json!({"only before": [], "only after": []}), "{name}");
            }
        }
        "nested" => assert_eq!(new.len(), old.len(), "{name}"),
        _ => {
            let mut wanted = [old, copied].concat();
            let mut new = new;
            wanted.sort();
            new.sort();
            assert_eq!(new, wanted, "{name}");
        }
    }
    // The other parts of the document are as before.
    let mut wanted = [without_cells(&before), without_cells(&added)].concat();
    let mut found = [without_cells(&after), without_cells(&lost)].concat();
    if how == "nested" {
        // The text of the cell has one object more.
        for line in wanted.iter_mut().chain(&mut found) {
            *line = line.replace("P \"{table}", "P \"");
        }
    }
    let rest = difference(&wanted, &found);
    assert_eq!(rest, json!({"only before": [], "only after": []}), "{name}");
    // All of them count on, without a gap. The same note is there as often as its text.
    let notes = |lines: &[String]| {
        lines
            .iter()
            .filter(|line| line.trim_start() == "footnote")
            .count()
    };
    let after_numbers = counts(doc);
    for (kind, numbers) in COUNTED.iter().zip(&after_numbers) {
        let wanted: Vec<String> = (1..=numbers.len())
            .map(|number| number.to_string())
            .collect();
        assert_eq!(*numbers, wanted, "{name}: {kind}");
    }
    let change = after_numbers[3].len() as i64 - before_numbers[3].len() as i64;
    assert_eq!(change, notes(&added) as i64 - notes(&lost) as i64, "{name}");
    done
}

/// The rich document with a table of four rows and four columns after its tables. Two of its cells have a picture and a
/// note too.
fn rich_with_target() -> (HwpDocument, [usize; 3]) {
    let mut doc = rich();
    let made = answer(doc.create_table_native(0, TABLE + 3, 0, 4, 4).unwrap());
    let number = |key: &str| made[key].as_u64().unwrap() as usize;
    let at = [0, number("paraIdx"), number("controlIdx")];
    for cell in 0..16 {
        let text = format!("대상 {}{}", cell / 4 + 1, cell % 4 + 1);
        doc.insert_text_in_cell_native(0, at[1], at[2], cell, 0, 0, &text)
            .unwrap();
    }
    for cell in [0, 5, 15] {
        doc.copy_selection_in_cell_native(0, TABLE, 0, 0, 0, 0, 0, 10)
            .unwrap();
        doc.paste_internal_in_cell_native(0, at[1], at[2], cell, 0, 2)
            .unwrap();
    }
    (
        HwpDocument::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap(),
        at,
    )
}

/// The same document, as a file of the other format.
fn as_hwp(doc: &HwpDocument) -> HwpDocument {
    HwpDocument::from_bytes(&doc.export_hwp().unwrap()).unwrap()
}

fn each_way(
    name: &str,
    doc: HwpDocument,
    source: ([usize; 3], [u16; 4]),
    target: ([usize; 3], usize),
) {
    let data = doc.export_hwpx_native().unwrap();
    for how in [
        "left", "right", "above", "below", "over", "contents", "nested",
    ] {
        let mut doc = match name {
            "HWP" => as_hwp(&doc),
            _ => HwpDocument::from_bytes(&data).unwrap(),
        };
        let name = format!("{how}, {name}");
        let done = paste(
            &name,
            &mut doc,
            Pages::AfterAnEdit(target.0),
            source,
            target,
            how,
            None,
        );
        assert_eq!(done["outside"].as_u64().unwrap_or(0), 0, "{name}");
    }
}

#[test]
fn each_way_to_paste_cells_keeps_everything() {
    let (doc, target) = rich_with_target();
    each_way("HWPX", doc, ([0, TABLE, 0], [0, 0, 1, 2]), (target, 5));
}

#[test]
fn each_way_to_paste_cells_keeps_everything_in_a_hwp_file() {
    let (doc, target) = rich_with_target();
    each_way("HWP", doc, ([0, TABLE, 0], [0, 0, 1, 2]), (target, 5));
}

/// What does not fit into the table or into the selection stays outside, and the answer says how many cells.
#[test]
fn only_the_chosen_cells_lose_their_content() {
    let (doc, target) = rich_with_target();
    let source = ([0, TABLE, 0], [0, 0, 1, 2]);
    for how in ["over", "contents"] {
        for (cell, only, outside) in [
            (15, None, 5),
            (6, None, 2),
            (5, Some(vec![5, 6, 9, 10]), 2),
            (0, Some(vec![0]), 5),
            (5, Some(vec![5, 7]), 4),
        ] {
            let name = format!("{how} at {cell}, only {only:?}");
            let data = doc.export_hwpx_native().unwrap();
            let mut doc = HwpDocument::from_bytes(&data).unwrap();
            let pages = Pages::AfterAnEdit(target);
            let done = paste(&name, &mut doc, pages, source, (target, cell), how, only);
            assert_eq!(done["outside"], outside, "{name}");
        }
    }
}

/// A table with 18 notes goes into another one. Then two cells with pictures.
fn in_a_report(ways: &[&str]) {
    for how in ways {
        let mut doc = open(REPORT);
        let (notes, target) = (([0, 885, 0], [0, 0, 2, 1]), [0, 1136, 0]);
        let name = format!("notes, {how}");
        paste(&name, &mut doc, Pages::Count, notes, (target, 4), how, None);
        let (pictures, target) = (([0, 222, 0], [0, 0, 1, 1]), [0, 866, 0]);
        let name = format!("pictures, {how}");
        paste(
            &name,
            &mut doc,
            Pages::Count,
            pictures,
            (target, 3),
            how,
            None,
        );
    }
}

#[test]
fn a_long_report_gets_columns() {
    in_a_report(&["left", "right"]);
}

#[test]
fn a_long_report_gets_rows() {
    in_a_report(&["above", "below"]);
}

#[test]
fn a_long_report_gets_cells_over_other_ones() {
    in_a_report(&["over", "contents"]);
}

#[test]
fn a_long_report_gets_a_table_in_a_cell() {
    in_a_report(&["nested"]);
}

/// The letters with their look and the objects, in the order of the text.
fn row_of(doc: &HwpDocument, paragraphs: std::ops::Range<usize>) -> Vec<String> {
    letters_in(
        doc.document(),
        &doc.document().sections[0].paragraphs[paragraphs],
    )
}

/// The letters and the objects of a table, one cell after the other.
fn row_of_table(doc: &HwpDocument, at: [usize; 3]) -> Vec<String> {
    let cells = table(doc, at).cells.iter();
    cells
        .flat_map(|cell| letters_in(doc.document(), &cell.paragraphs))
        .collect()
}

/// The objects in these paragraphs with all of their content.
fn objects(lines: Vec<String>) -> Vec<String> {
    let objects = lines.iter().filter(|line| !line.starts_with('P'));
    let lines = objects.map(|line| line.trim_start().to_string());
    // A field can go over two cells.
    lines.filter(|line| !line.contains(" shows ")).collect()
}

fn without(row: &[String], letters: &str) -> Vec<String> {
    let found = |item: &String| {
        letters
            .chars()
            .any(|letter| item.starts_with(&format!("{letter} ")))
    };
    row.iter().filter(|item| !found(item)).cloned().collect()
}

/// A part of the text becomes a table, and this table becomes text again.
fn to_a_table_and_back(
    name: &str,
    doc: &mut HwpDocument,
    pages: Pages,
    lines: std::ops::Range<usize>,
    separator: Value,
) {
    let paragraphs = |doc: &HwpDocument, lines: std::ops::Range<usize>| {
        objects(everything_in(
            doc.document(),
            &doc.document().sections[0].paragraphs[lines],
        ))
    };
    let count = doc.document().sections[0].paragraphs.len();
    let (row, things) = (row_of(doc, lines.clone()), paragraphs(doc, lines.clone()));
    let last = lines.end - 1;
    let end = doc.get_logical_length(0, last as u32).unwrap();
    let command = json!({
        "range": {"place": {"section": 0, "para": lines.start}, "start": 0, "endPara": last, "end": end},
        "separator": separator, "keepSeparator": true,
    });
    let command: TextToTable = serde_json::from_value(command).unwrap();
    let mut done = Value::Null;
    proof(&format!("{name}: to a table"), doc, pages, |doc| {
        done = answer(doc.text_to_table_native(&command).unwrap());
    });
    let at = [
        0,
        lines.start,
        done["controlIdx"].as_u64().unwrap() as usize,
    ];
    assert_eq!(row_of_table(doc, at), row, "{name}");
    let made = table(doc, at);
    assert_eq!(usize::from(made.row_count), lines.len(), "{name}");
    let cells = made
        .cells
        .iter()
        .flat_map(|cell| everything_in(doc.document(), &cell.paragraphs));
    let lost = difference(&things, &objects(cells.collect()));
    assert_eq!(lost, json!({"only before": [], "only after": []}), "{name}");

    let command = json!({"place": {"section": 0, "para": lines.start}, "control": at[2], "separator": {"kind": "word", "text": "‖"}});
    let command: TableToText = serde_json::from_value(command).unwrap();
    proof(&format!("{name}: to text"), doc, pages, |doc| {
        answer(doc.table_to_text_native(&command).unwrap());
    });
    assert_eq!(doc.document().sections[0].paragraphs.len(), count, "{name}");
    assert_eq!(without(&row_of(doc, lines.clone()), "‖"), row, "{name}");
    let lost = difference(&things, &paragraphs(doc, lines));
    assert_eq!(lost, json!({"only before": [], "only after": []}), "{name}");
}

#[test]
fn text_with_objects_becomes_a_table_and_text_again() {
    for hwp in [false, true] {
        let mut doc = rich();
        if hwp {
            doc = as_hwp(&doc);
        }
        // Pictures, equations, notes, a comment, a bookmark and headings.
        to_a_table_and_back(
            "rich",
            &mut doc,
            Pages::Count,
            74..87,
            json!({"kind": "space"}),
        );
    }
}

#[test]
fn the_text_of_a_report_becomes_a_table_and_text_again() {
    let mut doc = open(REPORT);
    to_a_table_and_back(
        "report",
        &mut doc,
        Pages::Count,
        596..613,
        json!({"kind": "comma"}),
    );
}

/// The cells of a table become lines. Its caption becomes a line too.
fn to_text(name: &str, doc: &mut HwpDocument, pages: Pages, [section, para, control]: [usize; 3]) {
    let at = [section, para, control];
    let row = row_of_table(doc, at);
    // A reference to the table itself has no target after it.
    let other_target = |line: &String| !line.ends_with("of \"no target\"");
    let mut things = objects(contents(doc, at).concat());
    let caption = table(doc, at)
        .caption
        .as_ref()
        .map(|caption| caption.paragraphs.clone())
        .unwrap_or_default();
    let around = &doc.document().sections[section].paragraphs[para];
    let shown = [around]
        .into_iter()
        .chain(&caption)
        .map(|line| line.text.replace('\u{12}', ""));
    let shown: String = shown.collect();
    if let Some(caption) = caption.first() {
        let itself = format!("of {:?}", caption.text);
        things.retain(|line| !line.ends_with(&itself));
    }
    let command = json!({"place": {"section": section, "para": para}, "control": control, "separator": {"kind": "word", "text": "‖"}});
    let command: TableToText = serde_json::from_value(command).unwrap();
    let mut done = Value::Null;
    proof(name, doc, pages, |doc| {
        done = answer(doc.table_to_text_native(&command).unwrap())
    });
    let lines = para..done["endParaIdx"].as_u64().unwrap() as usize + 1;
    let found = without(&row_of(doc, lines.clone()), "‖");
    let start = found.windows(row.len().max(1)).position(|part| part == row);
    let start = start.unwrap_or_else(|| panic!("{name}: {found:#?}\n{row:#?}"));
    // The other text is that around the table, and the caption with its number.
    let rest = [&found[..start], &found[start + row.len()..]].concat();
    let letters = |text: String| {
        let mut letters: Vec<char> = text
            .chars()
            .filter(|letter| !letter.is_ascii_digit() && *letter != ' ')
            .collect();
        letters.sort_unstable();
        letters.into_iter().collect::<String>()
    };
    let rest = rest
        .iter()
        .filter(|item| !item.starts_with('{'))
        .filter_map(|item| item.chars().next());
    assert_eq!(letters(rest.collect()), letters(shown), "{name}");
    let lines = &doc.document().sections[0].paragraphs[lines];
    let mut left = objects(everything_in(doc.document(), lines));
    left.retain(other_target);
    let lost = difference(&things, &left);
    assert_eq!(lost, json!({"only before": [], "only after": []}), "{name}");
}

#[test]
fn a_table_with_objects_becomes_text() {
    for hwp in [false, true] {
        for para in [TABLE, 52, 56] {
            let mut doc = rich();
            if hwp {
                doc = as_hwp(&doc);
            }
            to_text(
                &format!("table {para}"),
                &mut doc,
                Pages::Count,
                [0, para, 0],
            );
        }
    }
}

#[test]
fn a_table_of_a_report_becomes_text() {
    // Notes and pictures.
    for para in [885, 222] {
        to_text(
            &format!("table {para}"),
            &mut open(REPORT),
            Pages::Count,
            [0, para, 0],
        );
    }
}

fn sort(doc: &mut HwpDocument, part: Value) {
    let sort = json!({"part": part, "keys": [{"field": 0, "kind": "lettersDown"}], "options": {}});
    let sort: Sort = serde_json::from_value(sort).unwrap();
    let done = answer(doc.sort_native(&sort).unwrap());
    assert!(done["moved"].as_u64().unwrap() > 0, "{done}");
}

/// Each line has its format and its objects at another place. The break before the first line stays there.
fn sort_lines(name: &str, doc: &mut HwpDocument, pages: Pages, lines: std::ops::Range<usize>) {
    let count = doc.document().sections[0].paragraphs.len();
    let range = json!({"place": {"section": 0, "para": lines.start}, "start": 0, "endPara": lines.end - 1, "end": 1000});
    let part =
        json!({"kind": "lines", "range": range, "separator": {"kind": "space"}, "join": true});
    let [before, after] = proof(name, doc, pages, |doc| sort(doc, part));
    let plain = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .map(|line| line.replacen("P Page ", "P ", 1))
            .collect()
    };
    let lost = difference(&plain(&before), &plain(&after));
    assert_eq!(lost, json!({"only before": [], "only after": []}), "{name}");
    assert_eq!(doc.document().sections[0].paragraphs.len(), count, "{name}");
}

#[test]
fn sorted_lines_keep_everything() {
    for hwp in [false, true] {
        let mut doc = rich();
        if hwp {
            doc = as_hwp(&doc);
        }
        sort_lines("rich", &mut doc, Pages::Count, 39..87);
    }
    sort_lines("report", &mut open(REPORT), Pages::Count, 530..620);
}

#[test]
fn sorted_rows_keep_everything() {
    for (name, mut doc, para) in [
        ("rich", rich(), TABLE),
        ("rich, HWP", as_hwp(&rich()), TABLE),
        ("report, notes", open(REPORT), 885),
        ("report, pictures", open(REPORT), 222),
    ] {
        let part = json!({"kind": "rows", "place": {"section": 0, "para": para}, "control": 0, "cells": null});
        let at = [0, para, 0];
        let mut old = contents(&doc, at);
        let [before, after] = proof(name, &mut doc, Pages::Count, |doc| sort(doc, part));
        let mut new = contents(&doc, at);
        assert_ne!(new, old, "{name}");
        old.sort();
        new.sort();
        assert_eq!(new, old, "{name}");
        let lost = difference(&without_cells(&before), &without_cells(&after));
        assert_eq!(lost, json!({"only before": [], "only after": []}), "{name}");
    }
}

/// An edited table keeps the heights that its rows had in the file. After a sort, a row has the text of another one.
#[test]
fn a_sorted_row_has_the_height_of_its_own_text() {
    let mut doc = as_hwp(&rich());
    let at = [0, TABLE, 0];
    let height = |doc: &HwpDocument| {
        let file = HwpDocument::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap();
        table(&file, at).common.height
    };
    let before = height(&doc);
    // The layout of an edited document.
    doc.insert_text_in_cell_native(0, TABLE, 0, 5, 0, 0, "x")
        .unwrap();
    assert_eq!(height(&doc), before);
    let part = json!({"kind": "rows", "place": {"section": 0, "para": TABLE}, "control": 0, "cells": null});
    let undo = doc.save_snapshot_native();
    sort(&mut doc, part);
    assert_eq!(height(&doc), before, "sorted");
    let redo = doc.save_snapshot_native();
    doc.restore_snapshot_native(undo).unwrap();
    assert_eq!(height(&doc), before, "undo");
    doc.restore_snapshot_native(redo).unwrap();
    assert_eq!(height(&doc), before, "redo");
}

/// Also after a usual paste into the text, without a new opening of the file.
#[test]
fn pasted_objects_and_notes_count_on() {
    let mut doc = rich();
    let old = numbers(&doc);
    // A paragraph with a note. Then three tables: one counts as a table, one as a picture and one has no number.
    for (from, to) in [(78, 78), (41, 43)] {
        let end = doc.get_logical_length(0, to).unwrap() as usize;
        doc.copy_selection_native(0, from, 0, to as usize, end)
            .unwrap();
        answer(doc.paste_internal_native(0, 59, 0).unwrap());
    }
    let new = numbers(&doc);
    for (kind, more) in [("Table", 1), ("Picture", 1), ("Footnote", 1)] {
        let wanted: Vec<String> = (1..=old[kind].len() + more)
            .map(|number| number.to_string())
            .collect();
        assert_eq!(new[kind], wanted, "{kind}");
    }
    // The page shows these numbers. They are the ones after a new opening.
    let text = |doc: &HwpDocument| {
        (0..doc.page_count())
            .map(|page| doc.extract_page_text_native(page).unwrap())
            .collect::<String>()
    };
    let opened = HwpDocument::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap();
    let captions = |text: String| -> Vec<String> {
        let lines = text
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("표 ") || line.starts_with("그림 "));
        lines.map(String::from).collect()
    };
    assert_eq!(captions(text(&doc)), captions(text(&opened)));
}
