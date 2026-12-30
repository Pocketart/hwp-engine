//! A nested table that is higher than the page gets a form that can divide.
//!
//! An inline table is one letter of its line. It cannot divide, and all that is below the paper would
//! be on no page. The copy for the layout has a table that floats in the same place. Its rows and
//! lines continue on the next pages.
//!
//! The document stays as it is, and so does the saved file. The step reads only the paragraph of
//! the outer table, and it decides again after each edit of this paragraph. A table that fits on a
//! page stays as it is. So does a table in a table that must not divide.
use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::model::shape::{HorzAlign, HorzRelTo, TextWrap, VertAlign, VertRelTo};
use crate::model::table::{Table, TablePageBreak};
use crate::renderer::height_measurer::HeightMeasurer;
use crate::renderer::hwpunit_to_px;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::storage::Storage;

/// The page and the measures that decide.
pub(crate) struct Page<'a, S> {
    /// Height of the area for the text, in HWPUNIT.
    pub body_height: i32,
    pub styles: &'a ResolvedStyleSet,
    pub dpi: f64,
    pub storage: &'a S,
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
                if divides(table) && page.has_long(table)? {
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
    for control in &mut paragraph.controls {
        if let Control::Table(table) = control {
            if divides(table) {
                page.divide_in(table)?;
            }
        }
    }
    Ok(())
}

fn divides(table: &Table) -> bool {
    !table.common.treat_as_char && table.layout_page_break() != TablePageBreak::None
}

impl<S: Storage> Page<'_, S> {
    fn has_long(&self, outer: &Table) -> Result<bool, S::Error> {
        for paragraph in outer.cells.iter().flat_map(|cell| &cell.paragraphs) {
            for control in &paragraph.controls {
                let Control::Table(table) = control else {
                    continue;
                };
                // A table is lower than the table that has it.
                if !self.is_long(table)? {
                    continue;
                }
                if table.common.treat_as_char || (divides(table) && self.has_long(table)?) {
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
                if !self.is_long(table)? {
                    continue;
                }
                if table.common.treat_as_char {
                    float(table);
                    new_line = true;
                }
                if divides(table) {
                    self.divide_in(table)?;
                }
            }
            if new_line {
                // The saved line has the height of the full table.
                paragraph.line_segs.clear();
            }
        }
        Ok(())
    }

    fn is_long(&self, table: &Table) -> Result<bool, S::Error> {
        let margins =
            i32::from(table.outer_margin_top).saturating_add(i32::from(table.outer_margin_bottom));
        let room = self.body_height.saturating_sub(margins);
        // A table far below the height of the page needs no measuring.
        if highest(table) <= i64::from(room) / 2 {
            return Ok(false);
        }
        let measured = HeightMeasurer::new(self.dpi)
            .with_session_edited(true)
            .measure_table_with_storage(table, 0, 0, self.styles, self.storage)?;
        Ok(measured.total_height > hwpunit_to_px(room, self.dpi) + 0.5)
    }
}

fn float(table: &mut Table) {
    table.attr &= !1;
    table.page_break = TablePageBreak::RowBreak;
    let common = &mut table.common;
    common.attr &= !1;
    common.treat_as_char = false;
    common.text_wrap = TextWrap::TopAndBottom;
    common.vert_rel_to = VertRelTo::Para;
    common.vert_align = VertAlign::Top;
    common.vertical_offset = 0;
    common.horz_rel_to = HorzRelTo::Para;
    common.horz_align = HorzAlign::Left;
    common.horizontal_offset = 0;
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
