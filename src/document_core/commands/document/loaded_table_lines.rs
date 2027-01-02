//! The tables that got new lines in their cells when the document was opened.
//!
//! A file can have cells without stored lines. The reader then makes the lines. This is not an edit, so a save must keep
//! the height of such a table in the file.
use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::model::raw_provenance::record_digest;
use crate::model::table::Table;
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct LoadedTableLines(HashSet<[u8; 32]>);

impl LoadedTableLines {
    pub(super) fn of(document: &crate::model::document::Document) -> Self {
        let mut tables = Self::default();
        for section in &document.sections {
            tables.add(&section.paragraphs);
        }
        tables
    }

    fn add(&mut self, paragraphs: &[Paragraph]) {
        for control in paragraphs.iter().flat_map(|para| &para.controls) {
            let Control::Table(table) = control else {
                continue;
            };
            if super::grown_table_heights::has_reflowed_cell_text(table) {
                self.0.insert(lines(table));
            }
            for cell in &table.cells {
                self.add(&cell.paragraphs);
            }
        }
    }

    /// An edit before the save of this file made the lines of this table.
    pub(crate) fn remove(&mut self, table: &Table) {
        self.0.remove(&lines(table));
    }

    /// Adds the tables of a document that this one takes over.
    pub(crate) fn take_from(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    /// True if the text, the lines and the sizes of the table are those of the opened document.
    pub(super) fn has(&self, table: &Table) -> bool {
        !self.0.is_empty() && self.0.contains(&lines(table))
    }
}

fn lines(table: &Table) -> [u8; 32] {
    let cells: Vec<_> = table
        .cells
        .iter()
        .map(|cell| {
            let text: Vec<_> = cell
                .paragraphs
                .iter()
                .map(|para| (&para.text, &para.line_segs, para.controls.len()))
                .collect();
            (cell.row, cell.col, cell.width, cell.height, text)
        })
        .collect();
    record_digest(&(table.common.width, table.common.height, cells))
}
