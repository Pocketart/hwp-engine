//! Whole rows give up the height that pushes text off the page or over the lines below the table.
use super::super::super::style_resolver::ResolvedStyleSet;
use super::LayoutEngine;
use crate::model::table::Table;

impl LayoutEngine {
    /// The painting stretches the rows to the declared height of the table. The page division counts
    /// the text of a whole row only. Thus a row that divides at the end of the page can start too
    /// low, and its last lines are below the paper. The last row of the table can go over the lines
    /// that follow the table.
    ///
    /// The rows of `whole` have no cut. They give up `over`, but keep the height of their text. Rows
    /// of merged cells have the same height in both, and they stay.
    pub(super) fn lower_whole_rows(
        &self,
        table: &Table,
        rows: &mut [f64],
        whole: std::ops::Range<usize>,
        mut over: f64,
        styles: &ResolvedStyleSet,
    ) {
        for row in whole {
            let merged = table.cells.iter().any(|cell| {
                let first = usize::from(cell.row);
                cell.row_span > 1 && (first..first + usize::from(cell.row_span)).contains(&row)
            });
            if merged {
                continue;
            }
            let text = self.row_cut_content_height(table, row, &[], &[], styles);
            if text > 0.0 && over > 0.0 {
                let less = (rows[row] - text).clamp(0.0, over);
                rows[row] -= less;
                over -= less;
            }
        }
    }
}
