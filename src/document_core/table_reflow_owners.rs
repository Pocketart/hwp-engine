//! 재조판 표식의 수명과 셀 텍스트 편집에서 얻은 복원 권한을 함께 관리한다.

use super::{DocumentCore, TableTextReflowKey};
use crate::model::control::Control;
use crate::model::edited_layout::{KeptRows, RemeasuredTable, StateOfScreen};
use crate::model::paragraph::Paragraph;
use crate::model::table::Table;
use crate::renderer::height_measurer::{MeasuredSection, MeasuredTable, RowsOfMeasure};
use crate::renderer::render_normalization::RenderPath;
use std::{
    collections::{HashMap, HashSet},
    ops::Deref,
};

/// No row of a file can be higher (px).
const MOST_HEIGHT: f64 = 1e9;

/// Why the saved rows of a table are not valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReflowOfTable {
    /// Only an edit of the text in its cells. If the old text comes back, the saved rows are valid again.
    cell_text: bool,
    /// The paragraph of the table moved.
    body_shift: bool,
}

/// The tables whose saved rows are not valid, by their place in the document.
pub(crate) type TableReflowSnapshot = HashMap<RenderPath, ReflowOfTable>;

#[derive(Default)]
pub(crate) struct TableReflowOwners {
    active: HashSet<TableTextReflowKey>,
    cell_text: HashSet<TableTextReflowKey>,
    body_shift: HashSet<TableTextReflowKey>,
}

impl Deref for TableReflowOwners {
    type Target = HashSet<TableTextReflowKey>;

    fn deref(&self) -> &Self::Target {
        &self.active
    }
}

impl TableReflowOwners {
    /// 상속·구조 변경의 권위는 셀 텍스트 복원으로 해제할 수 없다.
    pub(crate) fn insert(&mut self, key: TableTextReflowKey) -> bool {
        self.cell_text.remove(&key);
        self.active.insert(key)
    }

    pub(crate) fn insert_cell_text(&mut self, key: TableTextReflowKey) {
        if !self.active.contains(&key) || self.cell_text.contains(&key) {
            self.cell_text.insert(key);
        }
        self.active.insert(key);
    }

    pub(crate) fn remove(&mut self, key: &TableTextReflowKey) -> bool {
        self.cell_text.remove(key);
        self.body_shift.remove(key);
        self.active.remove(key)
    }

    pub(crate) fn insert_body_shift(&mut self, key: TableTextReflowKey) {
        self.insert(key);
        self.body_shift.insert(key);
    }

    pub(crate) fn reflow_of(&self, key: &TableTextReflowKey) -> Option<ReflowOfTable> {
        self.active.contains(key).then(|| ReflowOfTable {
            cell_text: self.cell_text.contains(key),
            body_shift: self.body_shift.contains(key),
        })
    }

    pub(crate) fn insert_reflow(&mut self, key: TableTextReflowKey, reflow: ReflowOfTable) {
        if reflow.body_shift {
            self.insert_body_shift(key);
        } else if reflow.cell_text {
            self.insert_cell_text(key);
        } else {
            self.insert(key);
        }
    }

    pub(crate) fn owns_body_shift(&self, key: &TableTextReflowKey) -> bool {
        self.body_shift.contains(key)
    }

    pub(crate) fn restore_cell_text(&mut self, key: &TableTextReflowKey) -> bool {
        if !self.cell_text.contains(key) {
            return false;
        }
        self.remove(key)
    }

    pub(crate) fn owns_cell_text_reflow(&self, key: &TableTextReflowKey) -> bool {
        self.cell_text.contains(key)
    }

    pub(crate) fn has_cell_text(&self) -> bool {
        !self.cell_text.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.cell_text.clear();
        self.body_shift.clear();
        self.active.clear();
    }

    pub(crate) fn try_reserve(
        &mut self,
        additional: usize,
    ) -> Result<(), std::collections::TryReserveError> {
        self.active.try_reserve(additional)?;
        self.body_shift.try_reserve(additional)?;
        self.cell_text.try_reserve(additional)
    }
}

impl Extend<TableTextReflowKey> for TableReflowOwners {
    fn extend<T: IntoIterator<Item = TableTextReflowKey>>(&mut self, iter: T) {
        for key in iter {
            self.insert(key);
        }
    }
}

/// Visits each table, also those in cells.
fn each_table(paragraphs: &[Paragraph], visit: &mut dyn FnMut(&Table)) {
    for control in paragraphs.iter().flat_map(|para| &para.controls) {
        if let Control::Table(table) = control {
            visit(table);
            for cell in &table.cells {
                each_table(&cell.paragraphs, visit);
            }
        }
    }
}

impl DocumentCore {
    /// For each section, what the layout knows about its tables after the edits. A saved file keeps it.
    pub(crate) fn states_of_tables(&self) -> Vec<StateOfScreen> {
        let owners = &self.render_normalization.text_reflowed_tables;
        let sections = self.document.sections.iter().enumerate();
        let states = sections.map(|(index, section)| {
            let mut state = StateOfScreen::default();
            let mut number = 0;
            each_table(&section.paragraphs, &mut |table| {
                if self.has_cell_text_of_an_edit(table) {
                    state.edited_tables.push(number);
                }
                number += 1;
            });
            for (paragraph, para) in section.paragraphs.iter().enumerate() {
                for (control, kind) in para.controls.iter().enumerate() {
                    let Control::Table(table) = kind else {
                        continue;
                    };
                    let key = TableTextReflowKey::from_table(table);
                    if let Some(reflow) = owners.reflow_of(&key) {
                        state.measured.push(RemeasuredTable {
                            paragraph,
                            control,
                            cell_text: reflow.cell_text,
                            body_shift: reflow.body_shift,
                        });
                    }
                }
            }
            state.rows = self.kept_rows_of(index);
            state
        });
        states.collect()
    }

    /// Call this before the first layout of an opened file, and after the last step that replaces tables.
    pub(crate) fn restore_states_of_tables(&mut self) {
        for (index, section) in self.document.sections.iter().enumerate() {
            let seal = section.raw_provenance.as_ref();
            let Some(state) = seal.and_then(|seal| seal.state_of_screen.as_ref()) else {
                continue;
            };
            let mut edited = state.edited_tables.iter().peekable();
            let mut number = 0;
            each_table(&section.paragraphs, &mut |table| {
                if edited.next_if_eq(&&number).is_some() {
                    self.render_normalization.loaded_table_lines.remove(table);
                }
                number += 1;
            });
            let owners = &mut self.render_normalization.text_reflowed_tables;
            let table = |paragraph: usize, control: usize| match section
                .paragraphs
                .get(paragraph)?
                .controls
                .get(control)?
            {
                Control::Table(table) => Some(table),
                _ => None,
            };
            for &measured in &state.measured {
                let Some(table) = table(measured.paragraph, measured.control) else {
                    continue;
                };
                let reflow = ReflowOfTable {
                    cell_text: measured.cell_text,
                    body_shift: measured.body_shift,
                };
                owners.insert_reflow(TableTextReflowKey::from_table(table), reflow);
            }
        }
        let sections = self.document.sections.iter();
        let rows = sections.map(|section| {
            let state = section.raw_provenance.as_ref()?.state_of_screen.as_ref()?;
            Some(state.rows.clone())
        });
        let rows = rows.map(Option::unwrap_or_default).collect();
        self.give_kept_rows(rows);
    }

    /// The tables of a section whose rows keep a height from before the edits.
    pub(crate) fn kept_rows_of(&self, section: usize) -> Vec<KeptRows> {
        let tables = self.measured_sections.get(section).map(|it| &it.tables);
        let kept = tables.into_iter().flatten().filter_map(|table| {
            let heights = table.baseline_row_heights.as_ref()?;
            let bits = |heights: &[f64]| heights.iter().map(|height| height.to_bits()).collect();
            table.rows.kept_height.then(|| KeptRows {
                paragraph: table.para_index,
                control: table.control_index,
                heights: bits(heights),
                declared: bits(&table.baseline_declared_row_heights),
            })
        });
        kept.collect()
    }

    /// Gives these heights to the tables. The next layout takes them for each table that it measures.
    pub(crate) fn give_kept_rows(&mut self, rows: Vec<Vec<KeptRows>>) {
        for (index, rows) in rows.into_iter().enumerate() {
            let Some(section) = self.document.sections.get(index) else {
                break;
            };
            if rows.is_empty() {
                continue;
            }
            if self.measured_sections.len() <= index {
                self.measured_sections
                    .resize_with(index + 1, MeasuredSection::default);
            }
            let tables = &mut self.measured_sections[index].tables;
            let places = tables.iter().enumerate();
            let places: HashMap<(usize, usize), usize> = places
                .map(|(place, table)| ((table.para_index, table.control_index), place))
                .collect();
            for kept in rows {
                let para = section.paragraphs.get(kept.paragraph);
                let Some(Control::Table(table)) =
                    para.and_then(|para| para.controls.get(kept.control))
                else {
                    continue;
                };
                let heights = |bits: &[u64]| -> Option<Vec<f64>> {
                    let heights = bits.iter().copied().map(f64::from_bits);
                    let valid =
                        |height: f64| (0.0..=MOST_HEIGHT).contains(&height).then_some(height);
                    heights.map(valid).collect()
                };
                let (Some(rows), Some(declared)) =
                    (heights(&kept.heights), heights(&kept.declared))
                else {
                    continue;
                };
                let place = places.get(&(kept.paragraph, kept.control));
                let place = place.copied().unwrap_or_else(|| {
                    tables.push(MeasuredTable {
                        para_index: kept.paragraph,
                        control_index: kept.control,
                        ..MeasuredTable::default()
                    });
                    tables.len() - 1
                });
                let measured = &mut tables[place];
                measured.baseline_row_heights = Some(rows);
                measured.baseline_declared_row_heights = declared;
                measured.rows.version = table.rows_version;
            }
        }
    }
}
