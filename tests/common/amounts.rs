// Writes another amount into each cell of a document, and finds each amount again.

use std::collections::BTreeSet;
use std::path::Path;

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::DocumentCore;

/// A cell of any table: the place of the paragraph with the outer table, the way to the first paragraph of the cell, the
/// row, the column and the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub section: usize,
    pub para: usize,
    pub path: Vec<(usize, usize, usize)>,
    pub row: u16,
    pub column: u16,
    pub text: String,
}

pub fn values_of(doc: &DocumentCore) -> Vec<Value> {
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

/// The place of a cell in its document. A file can have the controls of a paragraph in another order. The tables stay in order.
pub type Place = (usize, usize, Vec<(usize, usize)>, u16, u16);

impl Value {
    pub fn place(&self) -> Place {
        let path = self.path.iter().map(|(_, cell, para)| (*cell, *para));
        (
            self.section,
            self.para,
            path.collect(),
            self.row,
            self.column,
        )
    }
}

/// Longer documents need too much time here. `the_pages_after_edits_of_all_types` also compares their places.
pub const PAGES: u32 = 8;
pub const BYTES: u64 = 600_000;

/// Writes another amount into each cell of a document. Gives none for a document without a table.
pub fn with_amounts(path: &Path) -> Option<DocumentCore> {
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
/// Gives the number of commands that the engine did, and their faults.
pub fn rows_and_columns(doc: &mut DocumentCore) -> (usize, Vec<String>) {
    let (mut made, mut faults) = (0, Vec::new());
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
        return (0, faults);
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
        made += 1;
        let after = order(doc, s, p, c);
        let stays: BTreeSet<&String> = after[0].iter().collect();
        let wrong = before.iter().zip(&after).find(|(before, after)| {
            let wanted = before.iter().filter(|text| stays.contains(text));
            !wanted.eq(after.iter()) || command.starts_with("new") && before.len() != after.len()
        });
        faults
            .extend(wrong.map(|(before, after)| format!("{command}: {before:?}, then {after:?}")));
    }
    (made, faults)
}
