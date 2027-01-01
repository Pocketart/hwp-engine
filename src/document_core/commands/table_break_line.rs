//! `자동으로 나뉜 표의 경계선 설정`: the line that closes a table at the end of a page and opens it on the next one.
//! The border of the table holds it, not the borders of the cells.

use crate::document_core::helpers::{
    border_fills_equal, color_ref_to_css, json_color, json_object, json_u8,
};
use crate::document_core::DocumentCore;
use crate::model::style::{BorderFill, CenterLine};
use crate::model::table::Table;

/// The same value in the attributes of an HWP file. The writer of HWP sets it.
const SEPARATE_LINE: u16 = 1 << 10;
/// The line from the bottom left to the top right uses the same bit for its bend.
const BACKSLASH: u16 = 0x07 << 5;

impl DocumentCore {
    /// `,"breakLine":{"type":…,"width":…,"color":"#…"}`, or `null` if the cells keep their own line.
    pub(super) fn break_line_json(&self, table: &Table) -> String {
        let line = self
            .border_fill_of_table(table)
            .filter(|border| border.break_cell_separate_line)
            .map(|border| &border.diagonal);
        match line {
            Some(line) => format!(
                ",\"breakLine\":{{\"type\":{},\"width\":{},\"color\":\"{}\"}}",
                line.diagonal_type,
                line.width,
                color_ref_to_css(line.color)
            ),
            None => ",\"breakLine\":null".to_string(),
        }
    }

    /// Gives the table the line of `"breakLine"`. `null` takes it away. The cells do not change.
    pub(super) fn set_break_line(
        &mut self,
        (section, para, control): (usize, usize, usize),
        json: &str,
    ) -> Result<(), crate::error::HwpError> {
        let line = json_object(json, "breakLine");
        let table = self.get_table_mut(section, para, control)?.clone();
        let mut border = self
            .border_fill_of_table(&table)
            .cloned()
            .unwrap_or_default();
        let had_line = border.break_cell_separate_line;
        if line.is_none() && !had_line {
            return Ok(());
        }
        border.break_cell_separate_line = line.is_some();
        if let Some(line) = line {
            // A border has one kind of line for both, and a line through the middle uses the same bit.
            if border.center_line != CenterLine::None {
                border.attr &= !border.center_line.hwp_attr_bits();
                border.center_line = CenterLine::None;
            }
            let old = border.diagonal;
            border.diagonal.diagonal_type = json_u8(&line, "type").unwrap_or(old.diagonal_type);
            border.diagonal.width = json_u8(&line, "width").unwrap_or(old.width);
            border.diagonal.color = json_color(&line, "color").unwrap_or(old.color);
        } else if border.attr & BACKSLASH == 0 {
            border.attr &= !SEPARATE_LINE;
        }
        let id = self.take_border_fill(border);
        self.get_table_mut(section, para, control)?.border_fill_id = id;
        Ok(())
    }

    fn border_fill_of_table(&self, table: &Table) -> Option<&BorderFill> {
        let index = usize::from(table.border_fill_id).checked_sub(1)?;
        self.document.doc_info.border_fills.get(index)
    }

    /// The number of a border with these values. It adds one if the document has none.
    fn take_border_fill(&mut self, mut border: BorderFill) -> u16 {
        border.raw_data = None;
        let borders = &mut self.document.doc_info.border_fills;
        let same = |old: &BorderFill| {
            old.break_cell_separate_line == border.break_cell_separate_line
                && old.three_d == border.three_d
                && border_fills_equal(old, &border)
        };
        if let Some(index) = borders.iter().position(same) {
            return (index + 1) as u16;
        }
        borders.push(border);
        let id = borders.len() as u16;
        self.document.doc_info.raw_stream_dirty = true;
        self.take_added_styles();
        id
    }

    /// Takes styles that no paragraph used before. All other measurements stay.
    pub(super) fn take_added_styles(&mut self) {
        if !self.take_styles_of_format(&[]) {
            self.rebuild_resolved_styles();
        }
    }
}
