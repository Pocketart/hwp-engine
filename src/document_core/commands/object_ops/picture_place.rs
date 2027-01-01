//! The saved places around a picture that changes its size or its place.
//!
//! A file of Hancom's program has a saved place for each line. If the layout forgets these places after an edit, a
//! picture above its text moves down by its own height. Thus a change of a picture keeps them, and the text below the
//! picture moves by the change in height.

use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::shape::{CommonObjAttr, TextWrap};
use crate::model::table::Cell;
use crate::renderer::composer::{control_slot_line_index, paragraph_flow_end};
use crate::renderer::float_placement::{is_para_topbottom_float, signed_hwpunit};

/// The styles round each distance to one unit.
const ROUNDING: u32 = 1;

/// A picture before its change.
pub(super) struct PictureFrame {
    common: CommonObjAttr,
    /// The line below the picture: its paragraph, and its number there. The picture alone sets its place.
    line_below: Option<(usize, usize)>,
}

/// Moves the lines of a paragraph from this one on. The answer says if a line starts a new page. It stays, and all after it.
fn move_lines(para: &mut Paragraph, from: usize, delta: i32) -> bool {
    for index in from..para.line_segs.len() {
        let starts_page = index > from
            && para.line_segs[index].vertical_pos
                < para.line_segs[index - 1].vertical_pos.saturating_sub(delta);
        if starts_page {
            return true;
        }
        let place = &mut para.line_segs[index].vertical_pos;
        *place = place.saturating_add(delta);
        // A file in HWPX gets this place if the paragraph has one.
        let source = para.source_line_seg_vertical_pos.as_mut();
        if let Some(place) = source.and_then(|places| places.get_mut(index)) {
            *place = place.saturating_add(delta);
        }
    }
    false
}

/// The height from the paragraph to the end of a picture with the wrap "top and bottom".
fn extent(common: &CommonObjAttr) -> i32 {
    signed_hwpunit(common.vertical_offset)
        .max(0)
        .saturating_add(common.height as i32)
        .saturating_add(i32::from(common.margin.top))
        .saturating_add(i32::from(common.margin.bottom))
}

/// A paragraph with saved lines, before the engine makes its lines again for a picture with another size.
pub(super) struct SavedLines(Paragraph);

impl SavedLines {
    /// The answer is `None` if the engine made these lines. Then nothing is worth keeping.
    pub(super) fn of(para: &Paragraph) -> Option<Self> {
        let is_saved = |line: &LineSeg| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0;
        (!para.line_segs.is_empty() && para.line_segs.iter().all(is_saved))
            .then(|| Self(para.clone()))
    }

    /// Puts the saved lines back if the new lines have the same text. Only the line of the picture gets its new height.
    ///
    /// A file does not get lines that the engine made. Thus the picture was at another place after a save, and a page
    /// could lose its saved start.
    pub(super) fn restore(self, para: &mut Paragraph, control_idx: usize) {
        let starts = |para: &Paragraph| -> Vec<u32> {
            para.line_segs.iter().map(|line| line.text_start).collect()
        };
        let Self(mut saved) = self;
        let Some(line) = control_slot_line_index(&saved, control_idx) else {
            return;
        };
        if starts(&saved) != starts(para) {
            return;
        }
        let new = &para.line_segs[line];
        let picture_line = &mut saved.line_segs[line];
        let delta = new.line_height.saturating_sub(picture_line.line_height);
        picture_line.line_height = new.line_height;
        picture_line.text_height = new.text_height;
        picture_line.baseline_distance = new.baseline_distance;
        move_lines(&mut saved, line + 1, delta);
        *para = saved;
    }
}

/// The heights around a picture in a table cell. See [`DocumentCore::picture_cell_heights`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct PictureCellHeights {
    /// The saved height of the cell. A row with higher lines is higher than that on the page.
    pub(crate) cell: u32,
    pub(crate) table: u32,
    /// The height that the content needs: all lines, or the picture if it is not in a line.
    pub(super) content: u32,
    /// The saved height of the cell without the picture. It is 0 if the picture sets it. A drag has the one of its start.
    pub(super) own: u32,
    /// The content up to this height does not change the saved height of the cell.
    pub(super) limit: u32,
    /// The saved position of the line that holds the table, without the part that the picture pushes it down.
    pub(super) line: i32,
}

impl PictureCellHeights {
    pub(super) fn new_cell_height(&self, content: u32) -> u32 {
        if self.own > 0 && content <= self.limit {
            self.own
        } else {
            content.max(self.own)
        }
    }
}

/// A table of the body and the saved line that holds it.
#[derive(Clone, Copy)]
pub(super) struct TableLine {
    height: u32,
    line_height: i32,
    is_line: bool,
    /// The table is above the text of its own paragraph.
    is_above_text: bool,
}

impl TableLine {
    /// The answer says if the saved places are right after a change of the table. If a table gets higher and its line
    /// does not, the table covers the text below it, or that text goes below the end of the page.
    pub(super) fn follows(&self, before: Option<Self>) -> bool {
        let Some(before) = before else {
            return true;
        };
        self.height <= before.height
            || if self.is_line {
                self.line_height > before.line_height
            } else {
                !self.is_above_text
            }
    }
}

/// The height that the content of a cell needs. `picture` is the need of the picture alone.
pub(super) fn content_height(cell: &Cell, picture: u32, is_line: bool) -> u32 {
    if is_line {
        picture.max(height_of_lines(cell))
    } else {
        picture
    }
}

/// The height of all lines of a cell, with its margins.
pub(crate) fn height_of_lines(cell: &Cell) -> u32 {
    let lines = || cell.paragraphs.iter().flat_map(|para| &para.line_segs);
    let last_space = lines().last().map_or(0, |line| line.line_spacing);
    let sum = lines().fold(0i32, |sum, line| {
        sum.saturating_add(line.line_height)
            .saturating_add(line.line_spacing)
    });
    let margins = u32::from(cell.padding.top.max(0) as u16 + cell.padding.bottom.max(0) as u16);
    (sum.saturating_sub(last_space).max(0) as u32).saturating_add(margins)
}

impl DocumentCore {
    pub(super) fn table_line(
        &self,
        section_idx: usize,
        (para_idx, control_idx): (usize, usize),
    ) -> Option<TableLine> {
        let para = (self.document.sections.get(section_idx)?.paragraphs).get(para_idx)?;
        let Control::Table(table) = para.controls.get(control_idx)? else {
            return None;
        };
        let line = control_slot_line_index(para, control_idx).unwrap_or(0);
        Some(TableLine {
            height: table.common.height,
            line_height: para.line_segs.get(line)?.line_height,
            is_line: table.common.treat_as_char,
            is_above_text: is_para_topbottom_float(&table.common) && !para.text.trim().is_empty(),
        })
    }

    pub(super) fn float_above_text(
        &self,
        section_idx: usize,
        para_idx: usize,
        control_idx: usize,
    ) -> Option<PictureFrame> {
        let paragraphs = &self.document.sections.get(section_idx)?.paragraphs;
        let Some(Control::Picture(picture)) = paragraphs.get(para_idx)?.controls.get(control_idx)
        else {
            return None;
        };
        let common = picture.common.clone();
        let mut frame = PictureFrame {
            line_below: None,
            common,
        };
        if is_para_topbottom_float(&frame.common) {
            let start = self.paragraph_flow_start(section_idx, para_idx)?;
            let end = start.saturating_add(extent(&frame.common));
            frame.line_below = (paragraphs.iter().enumerate())
                .skip(para_idx)
                .take(2)
                .flat_map(|(index, para)| {
                    (para.line_segs.iter().enumerate()).map(move |(line, seg)| (index, line, seg))
                })
                .find(|(.., seg)| seg.vertical_pos.abs_diff(end) <= ROUNDING)
                .map(|(index, line, _)| (index, line));
        }
        Some(frame)
    }

    /// The saved end of the paragraph before this one, with the space between them.
    fn paragraph_flow_start(&self, section_idx: usize, para_idx: usize) -> Option<i32> {
        let paragraphs = &self.document.sections[section_idx].paragraphs;
        let Some(before) = para_idx.checked_sub(1) else {
            return Some(0);
        };
        let space = |index: usize| {
            self.styles
                .para_styles
                .get(paragraphs[index].para_shape_id as usize)
                .map_or((0.0, 0.0), |style| {
                    (style.spacing_before, style.spacing_after)
                })
        };
        let gap = crate::renderer::px_to_hwpunit(space(before).1 + space(para_idx).0, self.dpi);
        Some(paragraph_flow_end(&paragraphs[before])?.saturating_add(gap))
    }

    /// Moves the text below the changed picture. The answer says if the saved places are right after that.
    pub(super) fn picture_keeps_saved_rules(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        control_idx: usize,
        before: Option<PictureFrame>,
        new_band: bool,
    ) -> bool {
        let Some(before) = before else {
            return false;
        };
        let Some(after) = self.float_above_text(section_idx, para_idx, control_idx) else {
            return false;
        };
        let (old, new) = (&before.common, &after.common);
        let same_kind = old.treat_as_char == new.treat_as_char
            && old.text_wrap == new.text_wrap
            && old.vert_rel_to == new.vert_rel_to
            && old.vert_align == new.vert_align;
        if !same_kind {
            return false;
        }
        if new.treat_as_char {
            return true;
        }
        match new.text_wrap {
            TextWrap::BehindText | TextWrap::InFrontOfText => true,
            // Then the text below the picture has its new places already.
            TextWrap::TopAndBottom if new_band || extent(old) == extent(new) => true,
            TextWrap::TopAndBottom => before.line_below.is_some_and(|line| {
                self.move_text_below(section_idx, line, extent(new).saturating_sub(extent(old)))
            }),
            _ => new_band,
        }
    }

    fn move_text_below(&mut self, section_idx: usize, line: (usize, usize), delta: i32) -> bool {
        let (para_idx, line) = line;
        let paragraphs = &mut self.document.sections[section_idx].paragraphs;
        let mut bound = paragraph_flow_end(&paragraphs[para_idx]);
        if move_lines(&mut paragraphs[para_idx], line, delta) {
            return true;
        }
        for para in &mut paragraphs[para_idx + 1..] {
            let Some(first) = para.line_segs.first() else {
                continue;
            };
            if first.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0
                && bound.is_some_and(|bound| first.vertical_pos < bound)
            {
                break;
            }
            bound = paragraph_flow_end(para);
            para.stored_flow_shifted = true;
            if move_lines(para, 0, delta) {
                return true;
            }
        }
        true
    }
}
