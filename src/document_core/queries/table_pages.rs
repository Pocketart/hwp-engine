//! Finds the pages of a table, and the page of a position in one of its cells, in the result of
//! the pagination.

use super::super::DocumentCore;
use crate::error::HwpError;
use crate::model::table::{Cell, Table};
use crate::renderer::pagination::PageItem;

/// Up to this number of parts, a look at each part is not slower than a search.
const FEW_PARTS: usize = 4;

/// How much of a control a caller needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pages {
    First,
    All,
}

/// Where a position of a cell is, compared with one part of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    Here,
    After,
}

/// The rows of a part, or `None` for a table that is not split.
fn rows_of(item: &PageItem) -> Option<(usize, usize)> {
    match item {
        PageItem::PartialTable {
            start_row, end_row, ..
        } => Some((*start_row, *end_row)),
        _ => None,
    }
}

fn rows_of_cell(cell: &Cell) -> (usize, usize) {
    let first = usize::from(cell.row);
    (first, first + usize::from(cell.row_span).max(1))
}

/// The parts that have a row of the cell. The parts must be in the order of their rows.
fn parts_of_cell(parts: &[&PageItem], cell: &Cell) -> std::ops::Range<usize> {
    let (first, end) = rows_of_cell(cell);
    let start = parts.partition_point(|part| rows_of(part).is_some_and(|rows| rows.1 <= first));
    let length =
        parts[start..].partition_point(|part| rows_of(part).is_some_and(|rows| rows.0 < end));
    start..start + length
}

impl DocumentCore {
    /// The pages of the document with this line of the cell. `line` has the paragraph in the
    /// cell, its line, and whether the position is the start of the line. `None` asks for each
    /// page that has a row of the cell. A position at the border of two pages is on both.
    pub(crate) fn pages_of_cell_line(
        &self,
        section: usize,
        (para, control): (usize, usize),
        table: &Table,
        cell: &Cell,
        line: Option<(usize, usize, bool)>,
    ) -> Vec<u32> {
        let Some(result) = self.pagination.get(section) else {
            return Vec::new();
        };
        let base = self.global_page_base_for_section(section);
        let record = result.control_pages.of(&result.pages);
        let mut found: Vec<u32> = record.beside_table(para).collect();
        let places = record.of_control(para, control);
        let parts: Vec<&PageItem> = places
            .iter()
            .map(|(_, place)| place.item(&result.pages))
            .collect();
        let page = |part: usize| places[part].1.page;

        let search = parts.len() > FEW_PARTS
            && record.in_order(para, control, table, || self.parts_in_order(table, &parts));
        if search {
            let range = parts_of_cell(&parts, cell);
            let range = match line {
                Some(line) => self.parts_with_line(table, cell, line, &parts, range),
                None => range,
            };
            found.extend(range.map(page));
        } else {
            for (part, item) in parts.iter().enumerate() {
                if matches!(item, PageItem::Table { .. })
                    || self.part_has_cell_line(table, cell, line, item)
                {
                    found.push(page(part));
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        for page in &mut found {
            *page += base;
        }
        found
    }

    fn part_has_cell_line(
        &self,
        table: &Table,
        cell: &Cell,
        line: Option<(usize, usize, bool)>,
        part: &PageItem,
    ) -> bool {
        let PageItem::PartialTable {
            start_row,
            end_row,
            start_cut,
            end_cut,
            is_block_split,
            start_cut_is_block,
            ..
        } = part
        else {
            return false;
        };
        crate::diagnostics::perf_counters::record_table_part_examined();
        self.layout_engine
            .partial_table_page_contains_cell_position(
                table,
                cell,
                *start_row,
                *end_row,
                start_cut,
                end_cut,
                *is_block_split,
                *start_cut_is_block,
                line,
                &self.styles,
            )
    }

    fn units_in_part(&self, table: &Table, cell: &Cell, part: &PageItem) -> Option<(usize, usize)> {
        let PageItem::PartialTable {
            start_row,
            end_row,
            start_cut,
            end_cut,
            is_block_split,
            start_cut_is_block,
            ..
        } = part
        else {
            return None;
        };
        self.layout_engine.partial_table_cell_window(
            table,
            cell,
            *start_row,
            *end_row,
            start_cut,
            end_cut,
            *is_block_split,
            *start_cut_is_block,
        )
    }

    /// True if each part starts and ends at or after the part before it, for the rows and also
    /// for the units of each cell. Only then a binary search gives the answer of a look at all
    /// parts.
    fn parts_in_order(&self, table: &Table, parts: &[&PageItem]) -> bool {
        let rows: Option<Vec<(usize, usize)>> = parts.iter().map(|part| rows_of(part)).collect();
        let Some(rows) = rows else {
            return false;
        };
        if rows
            .windows(2)
            .any(|pair| pair[0].0 > pair[1].0 || pair[0].1 > pair[1].1)
        {
            return false;
        }
        table.cells.iter().all(|cell| {
            let mut before = (0, 0);
            parts_of_cell(parts, cell).all(|part| {
                let Some(units) = self.units_in_part(table, cell, parts[part]) else {
                    return false;
                };
                let follows = before.0 <= units.0 && before.1 <= units.1;
                before = units;
                follows
            })
        })
    }

    /// The parts in `range` with this line. The parts must be in order.
    fn parts_with_line(
        &self,
        table: &Table,
        cell: &Cell,
        (cell_para, line, at_line_start): (usize, usize, bool),
        parts: &[&PageItem],
        range: std::ops::Range<usize>,
    ) -> std::ops::Range<usize> {
        if range.len() <= 1 {
            return range;
        }
        let Some((unit, units)) =
            self.layout_engine
                .cell_unit_of_line(table, cell, &self.styles, cell_para, line)
        else {
            // Without a unit, a look at each part accepts each part.
            return range;
        };
        let place = |part: &&PageItem| {
            crate::diagnostics::perf_counters::record_table_part_examined();
            let Some((start, end)) = self.units_in_part(table, cell, part) else {
                return Place::After;
            };
            let start = start.min(units);
            let end = end.clamp(start, units);
            if unit < start {
                Place::Before
            } else if unit < end || (unit == end && at_line_start) {
                Place::Here
            } else {
                Place::After
            }
        };
        let parts = &parts[range.clone()];
        let first = parts.partition_point(|part| place(part) == Place::After);
        let length = parts[first..].partition_point(|part| place(part) == Place::Here);
        range.start + first..range.start + first + length
    }

    /// The pages on which the pagination put a table or a shape. A control in the text of its
    /// paragraph has no item, so its pages are those of the paragraph.
    pub(crate) fn pages_of_control(&self, section: usize, para: usize, control: usize) -> Vec<u32> {
        let Some(result) = self.pagination.get(section) else {
            return Vec::new();
        };
        let base = self.global_page_base_for_section(section);
        let record = result.control_pages.of(&result.pages);
        let mut pages: Vec<u32> = record
            .of_control(para, control)
            .iter()
            .map(|(_, place)| place.page)
            .chain(record.rests_of(para, control))
            .map(|page| base + page)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        if pages.is_empty() {
            pages = self
                .find_pages_for_paragraph(section, para)
                .unwrap_or_default();
        }
        pages
    }

    /// Reads the pages of one control: the first page from `start` that has it, and the pages
    /// after it that also have it. If no page from `start` has it, the last page before `start`
    /// is the answer. `read` gives `None` for a page without the control. With `Pages::First`,
    /// the answer has only the first of these pages.
    ///
    /// This builds only pages on which the pagination put the control. If it is on none of
    /// them, this goes through all pages.
    pub(crate) fn read_pages_of_control<T>(
        &self,
        section: usize,
        para: usize,
        path: &[(usize, usize, usize)],
        start: u32,
        wanted: Pages,
        mut read: impl FnMut(&Self, u32) -> Result<Option<T>, HwpError>,
    ) -> Result<Vec<T>, HwpError> {
        let Some(&(control, cell, cell_para)) = path.first() else {
            return Ok(Vec::new());
        };
        let count = self.page_count();
        let mut expected = self.pages_of_control(section, para, control);
        expected.retain(|page| *page < count);
        let (before, after): (Vec<u32>, Vec<u32>) =
            expected.iter().partition(|page| **page < start);
        // A nested table starts near its paragraph in the cell of the outer table.
        let near = if path.len() > 1 {
            let line = Some((cell_para, 0));
            self.find_pages_for_cell_position(section, para, control, cell, line)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let near = near.into_iter().filter(|page| after.contains(page));
        let order: Vec<u32> = near
            .chain(after.iter().copied())
            .chain(before.iter().rev().copied())
            .collect();

        for page in order {
            let Some(here) = read(self, page)? else {
                continue;
            };
            let mut found = std::collections::VecDeque::from([here]);
            if page < start {
                return Ok(found.into());
            }
            for before in (start..page).rev() {
                if !expected.contains(&before) {
                    break;
                }
                let Some(here) = read(self, before)? else {
                    break;
                };
                found.push_front(here);
            }
            if wanted == Pages::First {
                found.truncate(1);
                return Ok(found.into());
            }
            for after in page + 1..count {
                if !expected.contains(&after) {
                    break;
                }
                let Some(here) = read(self, after)? else {
                    break;
                };
                found.push_back(here);
            }
            return Ok(found.into());
        }
        self.read_all_pages_from(count, start, wanted, read)
    }

    fn read_all_pages_from<T>(
        &self,
        count: u32,
        start: u32,
        wanted: Pages,
        mut read: impl FnMut(&Self, u32) -> Result<Option<T>, HwpError>,
    ) -> Result<Vec<T>, HwpError> {
        let mut found = Vec::new();
        for page in start..count {
            match read(self, page)? {
                Some(here) if wanted == Pages::First => return Ok(vec![here]),
                Some(here) => found.push(here),
                None if !found.is_empty() => return Ok(found),
                None => {}
            }
        }
        if found.is_empty() {
            for page in (0..start.min(count)).rev() {
                if let Some(here) = read(self, page)? {
                    found.push(here);
                    break;
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
