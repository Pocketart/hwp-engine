//! The saved line of an edited paragraph that owns a table above its text.
//!
//! A table of the type "top and bottom" at its paragraph takes the full width of the column. Text of the paragraph
//! is below it. A paragraph without text has its saved line at one of two places:
//!
//! - below the table, the same as text. The next paragraph comes after this line.
//! - at the top of the table with the width 0, where it takes no space. The next paragraph comes after the table.
//!   A letter does not fit there. Hancom's program puts it below the table.
//!
//! New lines after an edit know nothing about the table. Without these rules, the saved positions lose its height, and
//! the opened document puts the text and the tables after it too high.

use crate::model::control::Control;
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::renderer::float_placement::{is_para_topbottom_float, signed_hwpunit};

/// The styles round each distance to one unit.
const ROUNDING: i32 = 1;

/// How an edit moves the line of the paragraph with the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FloatHostMove {
    /// The distance from the present place of the line to the new one.
    pub(super) line: i32,
    /// The end of the table, if the line takes no space. The next paragraph starts there.
    pub(super) table_end: Option<i32>,
}

/// The height of the table with its margins and its distance from the paragraph.
/// `None` if the paragraph has another object, or if the table has a caption.
fn table_extent(para: &Paragraph) -> Option<i32> {
    let mut found = None;
    for control in &para.controls {
        match control {
            Control::Table(table)
                if found.is_none()
                    && table.caption.is_none()
                    && table.common.height > 0
                    && is_para_topbottom_float(&table.common) =>
            {
                found = Some(
                    i64::from(signed_hwpunit(table.common.vertical_offset).max(0))
                        + i64::from(table.outer_margin_top)
                        + i64::from(table.common.height)
                        + i64::from(table.outer_margin_bottom),
                );
            }
            Control::Table(_) | Control::Picture(_) | Control::Shape(_) | Control::Equation(_) => {
                return None;
            }
            _ => {}
        }
    }
    found.and_then(|extent| i32::try_from(extent).ok())
}

/// Call this before an edit of the text of `para`. New lines do not show if the old line had a place for text.
pub(crate) fn remember_blank_line(para: &mut Paragraph) {
    if para.text.is_empty() {
        para.blank_line_in_float =
            matches!(para.line_segs.as_slice(), [line] if line.segment_width == 0);
    }
}

/// The new place of the first line of the edited paragraph `index`, or `None` if the saved positions do not show that
/// its table is above its text. `flow_start` is the end of the paragraph before it with the space between them. The
/// first paragraph has none. `gap_after` is the space between this paragraph and the next one.
pub(super) fn move_after_edit(
    paragraphs: &mut [Paragraph],
    index: usize,
    flow_start: Option<i32>,
    gap_after: i32,
) -> Option<FloatHostMove> {
    let is_near = |left: i32, right: i32| left.saturating_sub(right).abs() <= ROUNDING;
    let next_start = paragraphs
        .get(index + 1)
        .and_then(|next| next.line_segs.first())
        .filter(|line| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0)
        .map(|line| line.vertical_pos.saturating_sub(gap_after));
    let para = &mut paragraphs[index];
    let extent = table_extent(para)?;
    let start = para.line_segs.first()?.vertical_pos;
    let is_blank = para.text.is_empty();
    let was_in_table = para.blank_line_in_float;

    let is_below = match flow_start {
        Some(flow_start) => is_near(start, flow_start.saturating_add(extent)),
        None => was_in_table && start >= extent && !is_start_of_table(start, extent, next_start),
    };
    if is_below {
        if !(is_blank && was_in_table) {
            return Some(FloatHostMove {
                line: 0,
                table_end: None,
            });
        }
        // The text went away, so the line goes back to the top of the table.
        para.blank_line_in_float = false;
        para.line_segs[0].segment_width = 0;
        return Some(FloatHostMove {
            line: flow_start.map_or(-extent, |flow_start| flow_start - start),
            table_end: Some(start),
        });
    }
    if flow_start.is_some_and(|flow_start| !is_near(start, flow_start))
        || !is_start_of_table(start, extent, next_start)
    {
        return None;
    }
    if is_blank {
        if std::mem::take(&mut para.blank_line_in_float) {
            para.line_segs[0].segment_width = 0;
        }
        return Some(FloatHostMove {
            line: 0,
            table_end: Some(start.saturating_add(extent)),
        });
    }
    // Without `blank_line_in_float`, the line had a place above its table and stays there.
    was_in_table.then_some(FloatHostMove {
        line: extent,
        table_end: None,
    })
}

/// The next paragraph comes after the table, and the table comes after `start`.
fn is_start_of_table(start: i32, extent: i32, next_start: Option<i32>) -> bool {
    next_start.is_some_and(|next| (next - start.saturating_add(extent)).abs() <= ROUNDING)
}
