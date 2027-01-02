//! The layout rules for a section after an edit.
//!
//! A saved file has corrections for its saved layout. An edit that can move text turns them off for
//! its section. An edit that only paints differently, for example a text color, keeps them, and so
//! does an edit in a different section. `Section::raw_stream` is `None` after each edit, because
//! the save code needs that. The seal of the section keeps the difference.
//!
//! An edit of plain body text keeps the saved rules too. The edited paragraph gets new lines, and
//! each rule checks the lines that it uses. A file with this edit has the same paragraphs, and it
//! opens with the saved rules. Without them here, the page count on the screen was a different one.
//! An edit in a table or in a paragraph with an object still turns the rules off.
//!
//! If the edit adds or removes height, the text moves until the next paragraph that starts a saved page.
//! If a paragraph with an object stands on two saved pages there, the rules go off too.

use super::DocumentCore;
use crate::model::control::Control;
use crate::model::document::Section;
use crate::model::paragraph::{CharShapeRef, ColumnBreakType, LineSeg, Paragraph};
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::style::{CharShape, CharShapeMods};
use crate::renderer::height_cursor::{last_stored_restart, paragraph_origin_rewinds};

/// Bold, italic and an emphasis mark are not here. They select a different table of widths, or can
/// change the height of a line.
pub(crate) fn char_shape_mods_only_paint(mods: &CharShapeMods) -> bool {
    let painted = CharShapeMods {
        underline: mods.underline,
        strikethrough: mods.strikethrough,
        text_color: mods.text_color,
        shade_color: mods.shade_color,
        underline_type: mods.underline_type.clone(),
        underline_color: mods.underline_color,
        shadow_color: mods.shadow_color,
        strike_color: mods.strike_color,
        underline_shape: mods.underline_shape,
        strike_shape: mods.strike_shape,
        ..Default::default()
    };
    painted == *mods
}

/// The shapes of a range of text, each with its start. `None` if the paragraph has no lines with a size: then its text
/// has no places that an edit can keep.
pub(crate) fn shapes_in_lines(
    paragraph: &Paragraph,
    start: usize,
    end: usize,
) -> Option<Vec<CharShapeRef>> {
    let lines = &paragraph.line_segs;
    let sized = |line: &LineSeg| line.line_height > 0 && line.segment_width > 0;
    (!lines.is_empty() && lines.iter().all(sized))
        .then(|| paragraph.char_shapes_in_range(start, end))
}

/// The two shapes give each letter the same place.
fn same_positions(a: &CharShape, b: &CharShape) -> bool {
    a.font_ids == b.font_ids
        && a.ratios == b.ratios
        && a.spacings == b.spacings
        && a.relative_sizes == b.relative_sizes
        && a.char_offsets == b.char_offsets
        && a.base_size == b.base_size
        && a.italic == b.italic
        && a.bold == b.bold
        && a.outline_type == b.outline_type
        && a.shadow_type == b.shadow_type
        && a.shadow_offset_x == b.shadow_offset_x
        && a.shadow_offset_y == b.shadow_offset_y
        && a.border_fill_id == b.border_fill_id
        && a.subscript == b.subscript
        && a.superscript == b.superscript
        && a.emboss == b.emboss
        && a.engrave == b.engrave
        && a.emphasis_dot == b.emphasis_dot
        && a.kerning == b.kerning
        && a.use_font_space == b.use_font_space
}

fn is_object(control: &Control) -> bool {
    matches!(
        control,
        Control::Table(_)
            | Control::Shape(_)
            | Control::Picture(_)
            | Control::Equation(_)
            | Control::Form(_)
    )
}

/// `after` starts with the last edited paragraph. Is there a paragraph with an object in its lines that
/// has the end of one saved page and the start of the next one? Its lines have the places of two
/// pages. If the text before it moves, all of them can come to one page, and the objects are then on
/// each other.
fn a_moved_object_has_places_on_two_pages(after: &[Paragraph]) -> bool {
    for (index, paragraph) in after.iter().enumerate().skip(1) {
        // The place of the edited paragraph is not known yet.
        let starts_page = paragraph.column_type != ColumnBreakType::None
            || (index > 1 && paragraph_origin_rewinds(&after[index - 1], paragraph));
        if starts_page {
            return false;
        }
        if last_stored_restart(paragraph).is_some() {
            return paragraph.controls.iter().any(is_object);
        }
    }
    false
}

impl DocumentCore {
    /// [`Self::effective_layout_profile`] for the layout of one section.
    pub(crate) fn section_layout_profile(&self, section: usize) -> LayoutCompatibilityProfile {
        self.document
            .section_layout_profile(section)
            .with_hangul2024_layout(self.hangul2024_compat)
    }

    /// The rules for the section that owns a page.
    pub(crate) fn page_layout_profile(&self, page: u32) -> LayoutCompatibilityProfile {
        self.find_page(page).map_or_else(
            |_| self.effective_layout_profile(),
            |(content, _, _)| self.section_layout_profile(content.section_index),
        )
    }

    /// The new shapes put each letter at the place that the old shapes gave it. `old` comes from
    /// [`shapes_in_lines`].
    pub(crate) fn char_shapes_only_paint(
        &self,
        old: &Option<Vec<CharShapeRef>>,
        new: &[CharShapeRef],
    ) -> bool {
        let Some(old) = old else {
            return false;
        };
        let shapes = &self.document.doc_info.char_shapes;
        let at = |list: &[CharShapeRef], place: u32| {
            let next = list.partition_point(|shape| shape.start_pos <= place);
            let shape = list.get(next.saturating_sub(1))?;
            shapes.get(shape.char_shape_id as usize)
        };
        !old.is_empty() && old.iter().chain(new).all(|shape| {
            let place = shape.start_pos;
            matches!((at(old, place), at(new, place)), (Some(a), Some(b)) if same_positions(a, b))
        })
    }

    /// The same for one new shape in the full range.
    pub(crate) fn char_shape_only_paints(
        &self,
        old: &Option<Vec<CharShapeRef>>,
        char_shape_id: u32,
    ) -> bool {
        let start_pos = 0;
        let new = CharShapeRef {
            start_pos,
            char_shape_id,
        };
        self.char_shapes_only_paint(old, &[new])
    }

    /// Call this before `raw_stream` of the section becomes `None`. Until
    /// [`Self::end_paint_only_edit`], a mark for a new layout does not turn off the saved rules.
    pub(crate) fn begin_paint_only_edit(&mut self, section: usize, only_paint: bool) {
        if !only_paint {
            return;
        }
        self.paint_only_section = Some(section);
        if let Some(section) = self.document.sections.get_mut(section) {
            let unedited = section.raw_stream.is_some() && !section.opened_after_edit();
            if let Some(seal) = &mut section.raw_provenance {
                seal.positions_kept |= unedited;
            }
        }
    }

    /// Call this after an edit of body text, a Return or a join. `paragraphs` have the text now.
    /// `moves` says that the text after them moves up or down.
    pub(crate) fn keep_saved_rules_after_text_edit(
        &mut self,
        section: usize,
        paragraphs: std::ops::RangeInclusive<usize>,
        moves: bool,
    ) {
        if !self.render_normalization.edits.known(section).saved_rules {
            return;
        }
        let Some(section_ref) = self.document.sections.get_mut(section) else {
            return;
        };
        let (first, last) = paragraphs.into_inner();
        let all = &section_ref.paragraphs;
        // A picture in the text is one large letter. If the lines keep their heights, nothing moves.
        let stays = |control: &Control| {
            !moves && matches!(control, Control::Picture(_)) && control.is_treat_as_char_object()
        };
        let has_object = (all.iter().take(last + 1).skip(first))
            .flat_map(|paragraph| &paragraph.controls)
            .any(|control| is_object(control) && !stays(control));
        let keep = !has_object
            && !(moves && a_moved_object_has_places_on_two_pages(&all[last.min(all.len())..]));
        if let Some(seal) = &mut section_ref.raw_provenance {
            seal.positions_kept = keep;
        }
        if !keep {
            self.leave_saved_rules(section);
        }
    }

    /// The next layout of the section can not use the saved rules. If the last one used them, nothing
    /// that it measured is valid now. A section that is not from a file has the same rules always.
    pub(crate) fn leave_saved_rules(&mut self, section: usize) {
        let from_file =
            (self.document.sections.get(section)).is_some_and(Section::saved_rules_can_end);
        if !from_file
            || self.paint_only_section == Some(section)
            || !self.render_normalization.edits.known(section).saved_rules
        {
            return;
        }
        // `dirty_paragraphs` still says which paragraph the edit changed.
        self.render_normalization.edits.forget(section);
        self.render_normalization.edits.known(section).measure_all = true;
    }

    pub(crate) fn end_paint_only_edit(&mut self) {
        self.paint_only_section = None;
    }

    /// An edit that can move text starts a new layout of this section.
    pub(crate) fn forget_kept_positions(&mut self, section: usize) {
        if self.paint_only_section == Some(section) {
            return;
        }
        if let Some(seal) = self
            .document
            .sections
            .get_mut(section)
            .filter(|section| section.raw_stream.is_none())
            .and_then(|section| section.raw_provenance.as_mut())
        {
            seal.positions_kept = false;
        }
    }
}
