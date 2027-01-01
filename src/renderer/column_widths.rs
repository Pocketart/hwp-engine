//! The lines of a paragraph in columns of different widths.
//!
//! A line has the width of its column. The page layout decides the column, so it also folds the lines that have the
//! width of another one. `DocumentCore::fit_columns` then gives the same lines to the paragraphs of the document.

use crate::model::paragraph::{LineSeg, Paragraph};
use crate::renderer::composer::{reflow_line_segs, reflow_line_segs_from};
use crate::renderer::layout_frame::ParagraphBox;
use crate::renderer::style_resolver::ResolvedStyleSet;
use std::ops::Range;

/// Two widths that differ less than this (HWPUNIT) are the same. The layout rounds a width down to 4.
const SAME_WIDTH: i32 = 8;

/// The widths (px) of all columns of a section. They are not all the same.
#[derive(Clone, Debug)]
pub(crate) struct ColumnWidths(Vec<f64>);

fn paragraph_box(
    para: &Paragraph,
    width: f64,
    styles: &ResolvedStyleSet,
    dpi: f64,
) -> ParagraphBox {
    let style = styles.para_styles.get(usize::from(para.para_shape_id));
    ParagraphBox::body_for_style(width, style, dpi)
}

impl ColumnWidths {
    /// `None`: all columns have the same width.
    pub(crate) fn new(all: impl IntoIterator<Item = f64>) -> Option<Self> {
        let mut widths: Vec<f64> = Vec::new();
        for new in all {
            if widths.iter().all(|width| (width - new).abs() > 0.1) {
                widths.push(new);
            }
        }
        (widths.len() > 1).then_some(Self(widths))
    }

    pub(crate) fn least(&self) -> f64 {
        self.0.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// The first of these lines that has the width of another column than this one of `width`. It is the first line
    /// too if the paragraph has text and no lines. A line beside a picture has the width of no column, so it stays.
    pub(crate) fn first_wrong_line(
        &self,
        para: &Paragraph,
        lines: Range<usize>,
        width: f64,
        styles: &ResolvedStyleSet,
        dpi: f64,
    ) -> Option<usize> {
        if para.line_segs.is_empty() {
            return (!para.text.is_empty()).then_some(lines.start);
        }
        let line_width = |width| paragraph_box(para, width, styles, dpi).width_hwp();
        let own = line_width(width);
        let end = lines.end.min(para.line_segs.len());
        (lines.start..end).find(|index| {
            let line = para.line_segs[*index].segment_width;
            let same = |width: i32| (line - width).abs() <= SAME_WIDTH;
            !same(own) && self.0.iter().any(|width| same(line_width(*width)))
        })
    }

    /// Folds the text from the line `start` on, for a column of this width that starts there. Returns false, and
    /// changes nothing, if no text is there.
    pub(crate) fn fold(
        para: &mut Paragraph,
        start: usize,
        width: f64,
        styles: &ResolvedStyleSet,
        dpi: f64,
    ) -> bool {
        let area = paragraph_box(para, width, styles, dpi);
        if start == 0 {
            para.line_segs.clear();
            reflow_line_segs(para, area, styles, dpi);
            return true;
        }
        let from = para.line_segs.get(start).map(|line| line.text_start);
        let folded =
            from.is_some_and(|from| reflow_line_segs_from(para, start, from, area, styles, dpi));
        if folded {
            // The page layout folds the lines of this engine at the width of one column. This mark says that another
            // column starts here. Unlike a place of 0, it does not start the column.
            para.line_segs[start].tag |= LineSeg::TAG_FIRST_LINE_OF_COLUMN;
        }
        folded
    }
}
