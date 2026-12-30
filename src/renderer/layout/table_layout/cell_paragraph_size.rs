//! What the rows and the page breaks of a table take from one paragraph of plain text in a cell.

use super::{hwpunit_to_px, LayoutEngine};
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::table::{Cell, Table, CELL_LINE_WRAP_SQUEEZE};
use crate::renderer::style_resolver::ResolvedStyleSet;

/// If this is equal before and after an edit of the text, the table keeps all its rows.
#[derive(PartialEq)]
pub(crate) struct CellParagraphSize {
    /// The saved lines, without the letters that start them.
    lines: Vec<LineSeg>,
    /// The lines that a measurement of the cell makes from the text: height, spacing and baseline.
    composed: Vec<(i32, i32, i32)>,
}

impl LayoutEngine {
    /// `None` for a paragraph without letters that a reader sees. Such a paragraph has other rules.
    pub(crate) fn cell_paragraph_size(
        &self,
        table: &Table,
        cell: &Cell,
        paragraph: &Paragraph,
        styles: &ResolvedStyleSet,
    ) -> Option<CellParagraphSize> {
        if paragraph.text.trim().is_empty() {
            return None;
        }
        // The memory of this cache is by address, and the text at the address is new.
        self.single_line_overflow_cache.clear();
        let composed = self.compose_cell_unit_paragraph(
            paragraph,
            cell.text_direction,
            cell.line_wrap == CELL_LINE_WRAP_SQUEEZE,
            self.cell_unit_inner_width(cell, table),
            styles,
        );
        self.single_line_overflow_cache.clear();
        let mut lines = paragraph.line_segs.clone();
        for line in &mut lines {
            line.text_start = 0;
        }
        Some(CellParagraphSize {
            lines,
            composed: composed
                .lines
                .iter()
                .map(|line| (line.line_height, line.line_spacing, line.baseline_distance))
                .collect(),
        })
    }

    /// The width for the text of a cell, as the units of the cell use it.
    pub(super) fn cell_unit_inner_width(&self, cell: &Cell, table: &Table) -> f64 {
        let (left, right, ..) = self.resolve_cell_padding(cell, table);
        let width = self
            .paragraph_frame_width_override(cell, table)
            .unwrap_or_else(|| {
                if cell.width < 0x8000_0000 {
                    hwpunit_to_px(cell.width as i32, self.dpi)
                        * self.render_table_width_scale(table)
                } else {
                    0.0
                }
            });
        // The measurement keeps the full padding, although the page can paint with a smaller one.
        crate::renderer::composer::cell_inner_text_width(width, left, right, self.dpi)
    }
}
