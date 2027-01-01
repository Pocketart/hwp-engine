//! Text that the vertical alignment puts below the end of its cell moves up.
//!
//! Text in the middle or at the end of a cell starts lower than the cell. If the cell also has a
//! nested table, the height for the alignment can be too small, and the end of the text would be
//! below the cell. The cell cuts this text, so a line would be on no page.
//!
//! Text at the top of a cell has the place that the file saved. Hancom's program keeps this place and
//! draws the text over the end of the cell.

use super::LayoutEngine;
use crate::renderer::render_tree::{RenderNode, RenderNodeType};

/// The lowest baseline of text that the reader can see, in this part of the tree.
fn last_baseline(node: &RenderNode) -> f64 {
    let own = match &node.node_type {
        RenderNodeType::TextRun(run) if !run.text.trim().is_empty() => node.bbox.y + run.baseline,
        _ => f64::NEG_INFINITY,
    };
    (node.children.iter()).fold(own, |last, child| last.max(last_baseline(child)))
}

fn end(node: &RenderNode) -> f64 {
    let own = node.bbox.y + node.bbox.height;
    (node.children.iter()).fold(own, |last, child| last.max(end(child)))
}

/// If the print has text below `bottom`. The print does not have the guide of an empty field.
fn prints_text_below(node: &RenderNode, bottom: f64) -> bool {
    !node.editor_only
        && (matches!(&node.node_type, RenderNodeType::TextRun(run)
            if !run.text.trim().is_empty() && node.bbox.y + run.baseline > bottom)
            || (node.children.iter()).any(|child| prints_text_below(child, bottom)))
}

impl LayoutEngine {
    /// No other page shows the text below the end of this cell. The text stays, and the cell does not cut it.
    pub(in crate::renderer::layout) fn show_text_below_its_cell(
        cell: &mut RenderNode,
        bottom: f64,
    ) {
        if (cell.children.iter()).any(|child| prints_text_below(child, bottom)) {
            if let RenderNodeType::TableCell(meta) = &mut cell.node_type {
                meta.clip = false;
            }
        }
    }

    /// The same for a part of a cell. The first `complete` nodes have no text on a later page. If a later page shows
    /// more of the cell, the cell becomes longer, because it must still cut the text of that page.
    pub(in crate::renderer::layout) fn show_complete_text(
        cell: &mut RenderNode,
        complete: usize,
        goes_on: bool,
    ) {
        let bottom = cell.bbox.y + cell.bbox.height;
        if !goes_on {
            Self::show_text_below_its_cell(cell, bottom);
            return;
        }
        let complete = complete.min(cell.children.len());
        let last = (cell.children[..complete].iter()).fold(bottom, |last, child| {
            last.max(if last_baseline(child) > bottom {
                end(child)
            } else {
                bottom
            })
        });
        cell.bbox.height = last - cell.bbox.y;
    }

    /// `space` is the space that the alignment put above the text. `bottom` is the end of the cell.
    pub(super) fn lift_clipped_cell_text(cell: &mut RenderNode, space: f64, bottom: f64) {
        if space <= 0.0 || (cell.children.iter()).all(|child| last_baseline(child) <= bottom) {
            return;
        }
        let low = (cell.children.iter())
            .filter(|child| last_baseline(child) > f64::NEG_INFINITY)
            .fold(bottom, |last, child| last.max(end(child)));
        let lift = (low - bottom).min(space);
        for child in &mut cell.children {
            Self::translate_subtree_y(child, -lift);
        }
    }
}
