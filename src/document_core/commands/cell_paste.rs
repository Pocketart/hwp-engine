//! `셀 붙이기`: copied cells beside, above, below or over the cells of another table.

use std::collections::{BTreeMap, VecDeque};

use crate::document_core::queries::bookmark_query::BookmarkPlace;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::event::DocumentEvent;
use crate::model::table::{Cell, Table};

const MAX_COLUMNS: usize = 256;

/// Two borders with a smaller distance (about 0.2 mm) are one border of the columns.
const SAME_BORDER: u32 = 57;

/// Where the copied cells go. The cell with the caret is the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CellsPlace {
    /// New columns on the left. The first copied row goes into the first row.
    Left,
    Right,
    /// New rows above. The first copied column starts at the left border of the table.
    Above,
    Below,
    /// The copied cells take the place of the cells from the caret to the right and down.
    Over,
    /// As `Over`, but the cells keep their borders, their background and their margins.
    Contents,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasteCells {
    /// The paragraph that contains the table.
    pub place: BookmarkPlace,
    pub control: usize,
    /// The cell with the caret.
    pub cell: usize,
    pub how: CellsPlace,
    /// The selected cells. `Over` and `Contents` change no other cell.
    #[serde(default)]
    pub only: Option<Vec<usize>>,
}

/// The pasted block in the table, and the number of copied cells without a place in it.
struct Pasted {
    block: [u16; 4],
    outside: usize,
    changed: Vec<usize>,
}

/// Why copied cells cannot go to a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    /// The border for the new cells goes through a merged cell. Hancom's program does nothing in this case too.
    Merged,
    /// The table would have too many rows or columns.
    Size,
}

/// Where the cells of a block go.
enum Target {
    Over { first: (u16, u16), format: bool },
    Columns(u16),
    Rows(u16),
}

fn invalid(message: &str) -> HwpError {
    HwpError::RenderError(message.to_string())
}

impl DocumentCore {
    /// True if the clipboard has a block of cells, and not a complete table as an object.
    pub fn clipboard_has_cells_native(&self) -> bool {
        self.copied_cells().is_some()
    }

    fn copied_cells(&self) -> Option<&Table> {
        let clipboard = self.clipboard.as_ref().filter(|data| data.cells)?;
        match clipboard.paragraphs.first()?.controls.first()? {
            Control::Table(table) => Some(table),
            _ => None,
        }
    }

    /// Puts the copied cells into a table.
    ///
    /// Gives `{"ok":true,"cell":…,"block":[<first row>,<first column>,<last row>,<last column>],"outside":…}`. `cell` is
    /// the first pasted cell, and `outside` is the number of copied cells that have no place in the table.
    /// `{"ok":false,"problem":"merged"}` or `"size"` changes nothing.
    pub fn paste_cells_native(&mut self, command: &PasteCells) -> Result<String, HwpError> {
        let (place, control) = (&command.place, command.control);
        let Some(copied) = self.copied_cells() else {
            return Err(invalid("The clipboard has no cells"));
        };
        let (rows, columns) = (copied.row_count, copied.col_count);
        let table = self.table_of_place(place, control)?;
        let at = table
            .cells
            .get(command.cell)
            .ok_or_else(|| invalid("There is no cell at this place"))?;
        let target = target_of(at, command.how);
        if let Some(problem) = problem_of(table, &target, (rows, columns)) {
            let problem = match problem {
                Problem::Merged => "merged",
                Problem::Size => "size",
            };
            return Ok(serde_json::json!({ "ok": false, "problem": problem }).to_string());
        }

        let clipboard = self.clipboard.as_ref().expect("it has cells");
        let mut copied = clipboard.paragraphs.clone();
        super::clone_identity::reidentify_clipboard(&self.document, &mut copied)?;
        let Some(Control::Table(block)) = copied.remove(0).controls.pop() else {
            return Err(invalid("The clipboard has no cells"));
        };
        let mut result = None;
        self.change_cells(place, control, |table| {
            let pasted = match target {
                Target::Over { first, format } => {
                    put_over(table, *block, first, format, command.only.as_deref())
                }
                Target::Columns(at) => add_columns(table, *block, at),
                Target::Rows(at) => add_rows(table, *block, at),
            };
            let changed = pasted.changed.clone();
            let first = table.cell_index_at(pasted.block[0], pasted.block[1]);
            result = Some((first, pasted));
            Ok(changed)
        })?;
        let (first, pasted) = result.expect("the edit ran");
        Ok(crate::document_core::helpers::json_ok_with(&format!(
            "\"cell\":{},\"block\":{:?},\"outside\":{}",
            first.unwrap_or(0),
            pasted.block,
            pasted.outside
        )))
    }

    /// The table `control` in the paragraph of `place`.
    pub(super) fn table_of_place(
        &self,
        place: &BookmarkPlace,
        control: usize,
    ) -> Result<&Table, HwpError> {
        let host = self.resolve_control_para(place.section, place.para, &place.cell_path)?;
        match host.controls.get(control) {
            Some(Control::Table(table)) => Ok(table),
            _ => Err(invalid("There is no table at this place")),
        }
    }

    /// Changes the cells of a table. `edit` gives the cells with other paragraphs or another width. Their lines are
    /// broken again, and the table takes the height of its rows.
    pub(super) fn change_cells(
        &mut self,
        place: &BookmarkPlace,
        control: usize,
        edit: impl FnOnce(&mut Table) -> Result<Vec<usize>, HwpError>,
    ) -> Result<(), HwpError> {
        let (section, root) = (place.section, place.para);
        let mut path = place.cell_path.clone();
        path.push((control, 0, 0));
        let depth = path.len() - 1;
        let host = self.resolve_control_para(section, root, &place.cell_path)?;
        if super::border_paint_structure::table_has_border_paint(host, control) {
            return Err(invalid("The borders of this table are drawn objects"));
        }
        self.with_path_heights(section, root, &path.clone(), |doc| {
            let table = doc.resolve_table_mut_by_cell_path(section, root, &path)?;
            let changed = edit(table)?;
            table.rows_have_other_content();
            let counts: Vec<(usize, usize)> = changed
                .iter()
                .map(|&cell| (cell, table.cells[cell].paragraphs.len()))
                .collect();
            let measurer = doc.table_content_measurer();
            for (cell, count) in counts {
                path[depth].1 = cell;
                // A row needs the height of the tables in its cells.
                let table = doc.resolve_table_mut_by_cell_path(section, root, &path)?;
                let mut content = std::mem::take(&mut table.cells[cell].paragraphs);
                doc.grow_tables(&mut content, &measurer);
                let table = doc.resolve_table_mut_by_cell_path(section, root, &path)?;
                table.cells[cell].paragraphs = content;
                for para in 0..count {
                    doc.reflow_cell_paragraph_by_path(section, root, &path, para);
                }
                doc.recalculate_cell_paragraph_vpos_by_path(section, root, &path, 0, None);
            }
            Ok(())
        })?;
        self.document.sections[section].raw_stream = None;
        let (outer, outer_cell, _) = path_to(place, control)[0];
        self.mark_cell_control_dirty(section, root, outer);
        self.recompose_table_paragraph(section, root);
        self.count_again_and_paginate(section);
        self.event_log.push(DocumentEvent::CellTextChanged {
            section,
            para: root,
            ctrl: outer,
            cell: outer_cell,
        });
        Ok(())
    }
}

fn path_to(place: &BookmarkPlace, control: usize) -> Vec<(usize, usize, usize)> {
    let mut path = place.cell_path.clone();
    path.push((control, 0, 0));
    path
}

fn target_of(at: &Cell, how: CellsPlace) -> Target {
    let first = (at.row, at.col);
    match how {
        CellsPlace::Over => Target::Over {
            first,
            format: true,
        },
        CellsPlace::Contents => Target::Over {
            first,
            format: false,
        },
        CellsPlace::Left => Target::Columns(at.col),
        CellsPlace::Right => Target::Columns(at.col + at.col_span),
        CellsPlace::Above => Target::Rows(at.row),
        CellsPlace::Below => Target::Rows(at.row + at.row_span),
    }
}

fn problem_of(table: &Table, target: &Target, (rows, columns): (u16, u16)) -> Option<Problem> {
    let inside = |first: u16, span: u16, at: u16| first < at && at < first + span;
    let size = (usize::from(table.row_count), usize::from(table.col_count));
    let new = (usize::from(rows), usize::from(columns));
    let (merged, high, wide) = match *target {
        Target::Over { .. } => return None,
        Target::Columns(at) => (
            (table.cells.iter()).any(|cell| inside(cell.col, cell.col_span, at)),
            size.0.max(new.0),
            size.1 + new.1,
        ),
        Target::Rows(at) => (
            (table.cells.iter()).any(|cell| inside(cell.row, cell.row_span, at)),
            size.0 + new.0,
            size.1 + new.1,
        ),
    };
    if merged {
        Some(Problem::Merged)
    } else if high > usize::from(u16::MAX) || wide > MAX_COLUMNS {
        Some(Problem::Size)
    } else {
        None
    }
}

/// Puts the cells of each copied row into the cells of a row of the table, one after the other from the first one. Merged
/// cells stay merged.
fn put_over(
    table: &mut Table,
    block: Table,
    (row, col): (u16, u16),
    format: bool,
    only: Option<&[usize]>,
) -> Pasted {
    let mut pasted = Pasted {
        block: [row, col, row, col],
        outside: 0,
        changed: Vec::new(),
    };
    let mut free: BTreeMap<u16, VecDeque<usize>> = BTreeMap::new();
    let mut targets: Vec<usize> = (0..table.cells.len()).collect();
    targets.sort_by_key(|&index| table.cells[index].col);
    for index in targets {
        let cell = &table.cells[index];
        let chosen = only.is_none_or(|only| only.contains(&index));
        if chosen && cell.row >= row && cell.col >= col {
            free.entry(cell.row - row).or_default().push_back(index);
        }
    }
    let mut copied = block.cells;
    copied.sort_by_key(|cell| (cell.row, cell.col));
    for copied in copied {
        let next = free.get_mut(&copied.row).and_then(VecDeque::pop_front);
        let Some(index) = next else {
            pasted.outside += 1;
            continue;
        };
        let cell = &mut table.cells[index];
        if format {
            take_format(cell, &copied);
        }
        cell.paragraphs = copied.paragraphs;
        pasted.block[2] = pasted.block[2].max(cell.row + cell.row_span - 1);
        pasted.block[3] = pasted.block[3].max(cell.col + cell.col_span - 1);
        pasted.changed.push(index);
    }
    table.invalidate_layout_page_break();
    pasted
}

/// The look of a copied cell. The place and the size stay.
fn take_format(cell: &mut Cell, copied: &Cell) {
    cell.border_fill_id = copied.border_fill_id;
    cell.padding = copied.padding;
    cell.set_apply_inner_margin(copied.apply_inner_margin);
    cell.vertical_align = copied.vertical_align;
    cell.text_direction = copied.text_direction;
    cell.line_wrap = copied.line_wrap;
}

/// New columns from the border `at`. The lower one of the two gets higher cells in its last row, so that both end at the
/// same border.
fn add_columns(table: &mut Table, mut block: Table, at: u16) -> Pasted {
    let (height, width) = (table.common.height, block.col_count);
    let rows = table.row_count.max(block.row_count);
    let end_at = |cells: &mut [Cell], old: u16| {
        for cell in cells {
            if cell.row + cell.row_span == old {
                cell.row_span += rows - old;
            }
        }
    };
    end_at(&mut table.cells, table.row_count);
    end_at(&mut block.cells, block.row_count);
    let header: Vec<bool> = (0..rows)
        .map(|row| (table.cells.iter()).any(|cell| cell.row == row && cell.is_header))
        .collect();
    for cell in &mut table.cells {
        if cell.col >= at {
            cell.col += width;
        }
    }
    for cell in &mut block.cells {
        cell.col += at;
        cell.set_header(header[usize::from(cell.row)]);
    }
    for zone in &mut table.zones {
        if zone.start_col >= at {
            zone.start_col += width;
        }
        if zone.end_col >= at {
            zone.end_col += width;
        }
    }
    for zone in &mut block.zones {
        zone.start_col += at;
        zone.end_col += at;
    }
    table.row_count = rows;
    table.col_count += width;
    finish(table, block, height, [0, at, rows - 1, at + width - 1])
}

/// New rows from the border `at`. A border between two columns of one part also divides the columns of the other one, and
/// the last column of the narrower part goes to the end of the table.
fn add_rows(table: &mut Table, mut block: Table, at: u16) -> Pasted {
    let (height, rows) = (table.common.height, block.row_count);
    let (old, new) = (borders_of(table), borders_of(&block));
    let end = old[old.len() - 1].max(new[new.len() - 1]);
    let mut all: Vec<u32> = Vec::new();
    for &border in &old[..old.len() - 1] {
        all.push(border);
    }
    for &border in &new[..new.len() - 1] {
        if !all.iter().any(|one| one.abs_diff(border) < SAME_BORDER) {
            all.push(border);
        }
    }
    all.sort_unstable();
    // The last border of the narrower part can be before this one.
    all.retain(|&border| border + SAME_BORDER <= end);
    all.push(end);
    spread_columns(table, &old, &all);
    spread_columns(&mut block, &new, &all);
    for cell in &mut table.cells {
        if cell.row >= at {
            cell.row += rows;
        }
    }
    for cell in &mut block.cells {
        cell.row += at;
        cell.set_header(false);
    }
    for zone in &mut table.zones {
        if zone.start_row >= at {
            zone.start_row += rows;
        }
        if zone.end_row >= at {
            zone.end_row += rows;
        }
    }
    for zone in &mut block.zones {
        zone.start_row += at;
        zone.end_row += at;
    }
    table.row_count += rows;
    table.col_count = (all.len() - 1) as u16;
    let last = table.col_count - 1;
    finish(table, block, height, [at, 0, at + rows - 1, last])
}

/// The borders of the columns, from the left side of the table.
fn borders_of(table: &Table) -> Vec<u32> {
    let mut borders = vec![0];
    let mut end = 0u32;
    for width in table.base_grid_column_widths() {
        end = end.saturating_add(width);
        borders.push(end);
    }
    borders
}

/// Gives each cell its columns between the borders `all`. `old` has the borders of the table now.
fn spread_columns(table: &mut Table, old: &[u32], all: &[u32]) {
    let last = old.len() - 1;
    let new_border = |index: usize| {
        if index >= last {
            return all.len() - 1;
        }
        let near = all.iter().enumerate();
        near.min_by_key(|(_, border)| border.abs_diff(old[index]))
            .map_or(0, |(new, _)| new)
    };
    let width = |first: usize, end: usize| all[end] - all[first];
    for cell in &mut table.cells {
        let first = new_border(usize::from(cell.col));
        let end = new_border(usize::from(cell.col + cell.col_span));
        let change = i64::from(width(first, end)) - i64::from(cell.width);
        cell.col = first as u16;
        cell.col_span = (end - first) as u16;
        // A rounding of the borders changes no width.
        if change.unsigned_abs() >= u64::from(SAME_BORDER) {
            cell.width = width(first, end);
            cell.shift_text_area_width(change);
        }
    }
    for zone in &mut table.zones {
        let end = new_border(usize::from(zone.end_col) + 1);
        zone.start_col = new_border(usize::from(zone.start_col)) as u16;
        zone.end_col = end as u16 - 1;
    }
}

/// Puts the cells of the block into the table. Both have their last places.
fn finish(table: &mut Table, block: Table, height: u32, area: [u16; 4]) -> Pasted {
    table.zones.extend(block.zones);
    table.cells.extend(block.cells);
    table.cells.sort_by_key(|cell| (cell.row, cell.col));
    table.rebuild_row_sizes();
    table.rebuild_grid();
    table.update_ctrl_dimensions();
    // The caller adds what the rows need.
    table.sync_ctrl_height(height);
    table.invalidate_layout_page_break();
    let [top, left, bottom, right] = area;
    let changed = (0..table.cells.len())
        .filter(|&index| {
            let cell = &table.cells[index];
            // A wider cell breaks its lines in other places.
            (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.col)
        })
        .collect();
    Pasted {
        block: area,
        outside: 0,
        changed,
    }
}
