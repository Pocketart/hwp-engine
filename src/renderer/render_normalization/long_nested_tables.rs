//! A table that is higher than the page gets a form that can divide.
//!
//! Three forms cannot divide, and all that is outside of the paper would be on no page:
//!
//! - An inline table is one letter of its line. The copy for the layout has a table that floats in
//!   the same place. Its rows and lines continue on the next pages.
//! - A merged cell gives the space that it needs to its last row. The other cells of this row are
//!   short, so the row has no line at which the page can end. In the copy, the cell is only in its
//!   last row, and this row divides at the lines of the cell. In Hancom's program the last row is
//!   also the long one, but the merged cell starts at its first row.
//! - An inline table in the body, a table with the setting `쪽 경계에서: 나누지 않음`, and a table with a
//!   place on the page. Hancom's program cuts such a table, and so does the engine after the opening.
//!   After an edit in the table, the copy has a table that floats. An inline table in the body can
//!   stand on the bottom margin. It stays as it is until it is too high for the paper.
//!
//! The document stays as it is, and so does the saved file. The step reads only the paragraph of
//! the outer table, and it decides again after each edit of this paragraph. A table that fits on a
//! page stays as it is. So does a table in a table that must not divide and that fits on the page.
use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::model::shape::{HorzAlign, HorzRelTo, TextWrap, VertAlign, VertRelTo};
use crate::model::style::Alignment;
use crate::model::table::{Cell, Table, TablePageBreak};
use crate::renderer::height_measurer::HeightMeasurer;
use crate::renderer::hwpunit_to_px;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::storage::Storage;

/// The page and the measures that decide.
pub(crate) struct Page<'a, S> {
    /// Height of the area for the text, in HWPUNIT.
    pub body_height: i32,
    /// From the start of the text area to the end of the paper.
    pub paper_height: i32,
    pub styles: &'a ResolvedStyleSet,
    pub dpi: f64,
    pub storage: &'a S,
    /// If the cells of a table have the text of an edit.
    pub edited: &'a dyn Fn(&Table) -> bool,
}

/// The paragraphs that have such a table, at any depth.
pub(crate) fn hosts<S: Storage>(
    paragraphs: &[Paragraph],
    page: &Page<S>,
) -> Result<Vec<usize>, S::Error> {
    let mut found = page.storage.vec(0)?;
    for (index, paragraph) in paragraphs.iter().enumerate() {
        for control in &paragraph.controls {
            if let Control::Table(table) = control {
                if divides(table) && page.has_long(table)? || page.outgrew_the_page(table)? {
                    page.storage.push(&mut found, index)?;
                    break;
                }
            }
        }
    }
    Ok(found)
}

/// Changes each such table in a paragraph of [`hosts`].
pub(crate) fn divide<S: Storage>(
    paragraph: &mut Paragraph,
    page: &Page<S>,
) -> Result<(), S::Error> {
    let mut new_line = false;
    for control in &mut paragraph.controls {
        if let Control::Table(table) = control {
            if page.outgrew_the_page(table)? {
                let inline = table.common.treat_as_char;
                float(table);
                if inline {
                    let style = (page.styles.para_styles).get(usize::from(paragraph.para_shape_id));
                    table.common.horz_align = match style.map(|style| style.alignment) {
                        Some(Alignment::Center) => HorzAlign::Center,
                        Some(Alignment::Right) => HorzAlign::Right,
                        _ => HorzAlign::Left,
                    };
                    new_line = true;
                }
            }
            if divides(table) {
                page.divide_in(table)?;
            }
        }
    }
    if new_line {
        paragraph.line_segs.clear();
    }
    Ok(())
}

fn divides(table: &Table) -> bool {
    !table.common.treat_as_char && table.layout_page_break() != TablePageBreak::None
}

impl<S: Storage> Page<'_, S> {
    /// An edit made a table in a cell higher than the page, and the table cannot divide.
    fn outgrew(&self, table: &Table) -> Result<bool, S::Error> {
        let in_the_flow = divides(table) && matches!(table.common.vert_rel_to, VertRelTo::Para);
        Ok(!in_the_flow
            && !table.common.size_protect
            && (table.common.treat_as_char
                || matches!(table.common.text_wrap, TextWrap::TopAndBottom))
            && self.edited_inside(table)
            && self.long_rows(table)?.is_some())
    }

    /// The same for a table in the body.
    fn outgrew_the_page(&self, table: &Table) -> Result<bool, S::Error> {
        let body_height = if table.common.treat_as_char {
            self.paper_height.max(self.body_height)
        } else {
            self.body_height
        };
        Page {
            body_height,
            ..*self
        }
        .outgrew(table)
    }

    /// If the cells of a table, or of a table in them, have the text of an edit.
    fn edited_inside(&self, table: &Table) -> bool {
        let mut inner = (table.cells.iter().flat_map(|cell| &cell.paragraphs))
            .flat_map(|paragraph| &paragraph.controls);
        (self.edited)(table)
            || inner.any(
                |control| matches!(control, Control::Table(table) if self.edited_inside(table)),
            )
    }

    fn has_long(&self, outer: &Table) -> Result<bool, S::Error> {
        for paragraph in outer.cells.iter().flat_map(|cell| &cell.paragraphs) {
            for control in &paragraph.controls {
                let Control::Table(table) = control else {
                    continue;
                };
                // A table is lower than the table that has it.
                let Some(rows) = self.long_rows(table)? else {
                    continue;
                };
                if table.common.treat_as_char
                    || self.outgrew(table)?
                    || (divides(table)
                        && (self.long_merged_cell(table, &rows)?.is_some()
                            || self.has_long(table)?))
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn divide_in(&self, outer: &mut Table) -> Result<(), S::Error> {
        for paragraph in outer.cells.iter_mut().flat_map(|cell| &mut cell.paragraphs) {
            let mut new_line = false;
            for control in &mut paragraph.controls {
                let Control::Table(table) = control else {
                    continue;
                };
                if self.long_rows(table)?.is_none() {
                    continue;
                }
                if table.common.treat_as_char || self.outgrew(table)? {
                    new_line |= table.common.treat_as_char;
                    float(table);
                }
                if !divides(table) {
                    continue;
                }
                // Each turn has one merged cell less.
                while let Some(rows) = self.long_rows(table)? {
                    let Some(cell) = self.long_merged_cell(table, &rows)? else {
                        break;
                    };
                    let last = last_row(&table.cells[cell]);
                    table.cells[cell].row = last as u16;
                    table.cells[cell].row_span = 1;
                    // A repeated row must stay lower than the page.
                    table.repeat_header &= !table.cells[cell].is_header;
                    table.rebuild_grid_with_storage(self.storage)?;
                }
                self.divide_in(table)?;
            }
            if new_line {
                // The saved line has the height of the full table.
                paragraph.line_segs.clear();
            }
        }
        Ok(())
    }

    /// The heights of the rows, if the table is higher than the page.
    fn long_rows(&self, table: &Table) -> Result<Option<Vec<f64>>, S::Error> {
        let margins =
            i32::from(table.outer_margin_top).saturating_add(i32::from(table.outer_margin_bottom));
        let room = self.body_height.saturating_sub(margins);
        // A table far below the height of the page needs no measuring.
        if highest(table) <= i64::from(room) / 2 {
            return Ok(None);
        }
        let (height, rows) = self.measure(table)?;
        Ok((height > hwpunit_to_px(room, self.dpi) + 0.5).then_some(rows))
    }

    fn measure(&self, table: &Table) -> Result<(f64, Vec<f64>), S::Error> {
        let measured = HeightMeasurer::new(self.dpi)
            .with_session_edited(true)
            .measure_table_with_storage(table, 0, 0, self.styles, self.storage)?;
        Ok((measured.total_height, measured.row_heights))
    }

    /// A merged cell that makes its last row higher than the page.
    fn long_merged_cell(&self, table: &Table, rows: &[f64]) -> Result<Option<usize>, S::Error> {
        let body = hwpunit_to_px(self.body_height, self.dpi);
        for (index, cell) in table.cells.iter().enumerate() {
            let last = last_row(cell);
            if cell.row_span < 2 || rows.get(last).is_none_or(|&height| height <= body) {
                continue;
            }
            let mut other = self.storage.clone_table(table)?;
            other.cells[index].row_span = 1;
            let (_, without) = self.measure(&other)?;
            if without
                .get(last)
                .is_some_and(|&height| height < rows[last] - 0.5)
            {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }
}

fn last_row(cell: &Cell) -> usize {
    usize::from(cell.row) + usize::from(cell.row_span.max(1)) - 1
}

fn float(table: &mut Table) {
    table.attr &= !1;
    table.page_break = TablePageBreak::RowBreak;
    let common = &mut table.common;
    common.attr &= !1;
    if common.treat_as_char {
        common.horz_rel_to = HorzRelTo::Para;
        common.horz_align = HorzAlign::Left;
        common.horizontal_offset = 0;
    }
    common.treat_as_char = false;
    common.text_wrap = TextWrap::TopAndBottom;
    common.vert_rel_to = VertRelTo::Para;
    common.vert_align = VertAlign::Top;
    common.vertical_offset = 0;
    common.flow_with_text = true;
}

/// A rough height from the saved sizes, without the spaces between paragraphs. A paragraph without
/// saved lines counts as one line for each letter, thus the height is never far too low.
fn highest(table: &Table) -> i64 {
    const LINE: i64 = 4000;
    let mut rows = std::collections::BTreeMap::<u16, i64>::new();
    for cell in &table.cells {
        let mut height = 0i64;
        for paragraph in &cell.paragraphs {
            let nested = paragraph.controls.iter().map(|control| match control {
                Control::Table(table) => highest(table),
                _ => 0,
            });
            let lines: i64 = if paragraph.line_segs.is_empty() {
                LINE * (1 + paragraph.text.chars().count() as i64)
            } else {
                (paragraph.line_segs.iter())
                    .map(|line| i64::from(line.line_height) + i64::from(line.line_spacing.max(0)))
                    .sum()
            };
            height += lines.max(nested.sum());
        }
        let row = rows.entry(cell.row).or_default();
        *row = (*row).max(height).max(i64::from(cell.height));
    }
    rows.values()
        .sum::<i64>()
        .max(i64::from(table.common.height))
}
