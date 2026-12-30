//! A break that the program of the file saved between two paragraphs of a table in a cell.
//!
//! A table in a cell often starts in the middle of a page. The height of its first part then says
//! nothing about the end of the page, so only the saved positions can show the break.

use crate::model::control::Control;
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::table::{Cell, Table, TablePageBreak};
use crate::renderer::float_placement::source_line_position;
use crate::renderer::px_to_hwpunit;

use super::{LayoutEngine, ResolvedStyleSet};

impl LayoutEngine {
    /// Does paragraph `index` start a new page in the saved lines of this nested cell?
    ///
    /// Saved positions in a cell only go back at a new page, and there the first line has the space
    /// before its paragraph as its position. A line that goes back to another place proves nothing.
    /// A position of zero has its own rules, because each paragraph can count from zero.
    /// An edit in another place does not change the answer, so a typed letter keeps the pages.
    pub(super) fn stored_nested_paragraph_restarts_page(
        &self,
        table: &Table,
        cell: &Cell,
        index: usize,
        styles: &ResolvedStyleSet,
    ) -> bool {
        let profile = self.profile.get();
        if index == 0
            || cell.dirty_flag
            || !profile.hwpx_stored_layout()
            || profile.hwp5_origin_hwpx()
            || table.common.treat_as_char
            || table.layout_page_break() != TablePageBreak::RowBreak
            || !matches!(table.cells.as_slice(), [only] if std::ptr::eq(only, cell))
            || !self
                .nested_table_ptrs
                .borrow()
                .contains(&(table as *const Table as usize))
            || self
                .render_normalization
                .borrow()
                .cell_frame_reflowed(table, cell)
        {
            return false;
        }
        let Some([previous, current]) = cell.paragraphs.get(index - 1..=index) else {
            return false;
        };
        // An inline table is a part of its line. Another table can end on the next page by itself, and
        // the line below it then goes back without a new page.
        let has_own_flow = |control: &Control| matches!(control, Control::Table(inner) if !inner.common.treat_as_char);
        if [previous, current].iter().any(|paragraph| {
            paragraph.stored_text_partition_is_dirty()
                || paragraph.cell_format_vpos_dirty
                || paragraph.controls.iter().any(has_own_flow)
        }) {
            return false;
        }
        let (Some(before), Some(after)) = (previous.line_segs.last(), current.line_segs.first())
        else {
            return false;
        };
        let saved = |line: &LineSeg| {
            line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0 && line.line_height > 0
        };
        let starts_at_its_space_before = |paragraph: &Paragraph| {
            let space = styles
                .para_styles
                .get(paragraph.para_shape_id as usize)
                .map_or(0.0, |style| style.spacing_before);
            source_line_position(paragraph, 0)
                .is_some_and(|position| (position - px_to_hwpunit(space, self.dpi)).abs() <= 1)
        };
        saved(before)
            && saved(after)
            && after.vertical_pos > 0
            && after.vertical_pos < before.vertical_pos
            && starts_at_its_space_before(&cell.paragraphs[0])
            && starts_at_its_space_before(current)
    }

    /// The first unit of a paragraph that starts a new page, for the table around the nested one.
    pub(super) fn unit_starts_a_saved_page_of_a_nested_cell(
        &self,
        cell: &Cell,
        table: &Table,
        index: usize,
        styles: &ResolvedStyleSet,
    ) -> bool {
        let units = self.cell_units(cell, table, styles);
        let Some(unit) = units.get(index) else {
            return false;
        };
        let first_of_paragraph = index == 0 || units[index - 1].para_idx != unit.para_idx;
        first_of_paragraph
            && unit.stored_frame_break_before
            && self.stored_nested_paragraph_restarts_page(table, cell, unit.para_idx, styles)
    }
}
