//! Balanced columns (`배분 단`) with column breaks. Each break ends a band, and the text of a band has the same height in
//! all columns. Only the last column can be shorter. `DocumentCore::balance_columns` does this for a section without
//! breaks, because there only the last page has such columns.
use crate::model::page::ColumnType;
use crate::renderer::column_widths::ColumnWidths;
use crate::renderer::typeset::{
    hwpunit_to_px, ColumnBreakType, Control, Paragraph, ResolvedStyleSet, TypesetEngine,
    TypesetState,
};
use crate::renderer::watched::Body;
use std::borrow::Cow;

/// The layout adds the heights of the lines in another order.
const ROUNDING: f64 = 0.05;

/// The text of a band from one line on.
struct BandText<'a> {
    paragraphs: Vec<&'a Paragraph>,
    first_line: usize,
    widths: Vec<f64>,
}

impl TypesetEngine {
    /// Call this before the line `line` of a paragraph goes into a column. On each page, the first call for a band gives
    /// its columns their height. A band that fills the page keeps the whole height.
    pub(in crate::renderer::typeset) fn balance_band(
        &self,
        st: &mut TypesetState,
        para_idx: usize,
        line: usize,
        paragraphs: &Body,
        styles: &ResolvedStyleSet,
    ) {
        if !self.balances_bands
            || st.current_zone_column_type != ColumnType::Distribute
            || st.col_count < 2
            || st.current_column != 0
            || !st.enter_balanced_band()
        {
            return;
        }
        let room = st.available_height();
        let widths = (st.layout.column_areas.iter()).map(|area| area.width);
        let band = BandText {
            paragraphs: band_at(para_idx, paragraphs),
            first_line: line,
            widths: widths.collect(),
        };
        if let Some(height) = self.height_of_band(&band, room, styles) {
            st.balance_columns_of_band(height + ROUNDING);
        }
    }

    /// The least height of the columns that holds all text. `None`: the text needs more than `room`, or it has more than
    /// text.
    fn height_of_band(
        &self,
        band: &BandText<'_>,
        room: f64,
        styles: &ResolvedStyleSet,
    ) -> Option<f64> {
        let only_text = |para: &&Paragraph| {
            !para.line_segs.is_empty()
                && !para.controls.iter().any(|control| {
                    matches!(
                        control,
                        Control::Table(_) | Control::Picture(_) | Control::Shape(_)
                    )
                })
        };
        if !band.paragraphs.iter().all(only_text) {
            return None;
        }
        self.fill_columns(band, room, styles).ok()?;
        let mut height = 0.0;
        // Each round makes the columns higher by the least height that moves a line to an earlier column.
        while let Err(next) = self.fill_columns(band, height, styles) {
            height = next;
        }
        Some(height)
    }

    /// Puts the text into columns of this height. The error is the least height at which one of them holds one more line.
    fn fill_columns(
        &self,
        band: &BandText<'_>,
        height: f64,
        styles: &ResolvedStyleSet,
    ) -> Result<(), f64> {
        let px = |hwpunit: i32| hwpunit_to_px(hwpunit, self.dpi);
        let mut next_height = f64::INFINITY;
        let mut texts = band.paragraphs.iter();
        let mut para = texts.next().map(|para| Cow::Borrowed(*para));
        let mut line = band.first_line;
        for width in &band.widths {
            let mut y = 0.0;
            while let Some(here) = &mut para {
                self.fold_at(here, line, *width, styles);
                let style = styles.para_styles.get(usize::from(here.para_shape_id));
                if line == 0 {
                    y += style.map_or(0.0, |style| style.spacing_before);
                }
                while let Some(segment) = here.line_segs.get(line) {
                    let bottom = y + px(segment.line_height);
                    if bottom > height + ROUNDING {
                        next_height = next_height.min(bottom);
                        break;
                    }
                    y = bottom + px(segment.line_spacing);
                    line += 1;
                }
                if line < here.line_segs.len() {
                    break;
                }
                y += style.map_or(0.0, |style| style.spacing_after);
                line = 0;
                para = texts.next().map(|para| Cow::Borrowed(*para));
            }
            if para.is_none() {
                return Ok(());
            }
        }
        Err(next_height)
    }

    /// Gives the lines from `line` on the width of this column.
    fn fold_at(
        &self,
        para: &mut Cow<'_, Paragraph>,
        line: usize,
        width: f64,
        styles: &ResolvedStyleSet,
    ) {
        let Some(widths) = &self.column_widths else {
            return;
        };
        let wrong = widths.first_wrong_line(para, line..usize::MAX, width, styles, self.dpi);
        if wrong.is_some() {
            ColumnWidths::fold(para.to_mut(), line, width, styles, self.dpi);
        }
    }
}

/// The paragraphs from this one to the next break.
fn band_at(para_idx: usize, paragraphs: &Body) -> Vec<&Paragraph> {
    let starts_other = |para: &Paragraph| {
        para.column_type != ColumnBreakType::None
            || (para.controls.iter()).any(|control| matches!(control, Control::ColumnDef(_)))
    };
    let after = (para_idx + 1..).map_while(|index| paragraphs.get(index));
    (paragraphs.get(para_idx).into_iter())
        .chain(after.take_while(|para| !starts_other(para)))
        .collect()
}
