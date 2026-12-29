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

use super::DocumentCore;
use crate::model::control::Control;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::style::{CharShape, CharShapeMods};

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

    /// The new shape puts each letter at the place that the old shapes gave it.
    pub(crate) fn char_shapes_only_paint(&self, old: &[u32], new: &[u32]) -> bool {
        let shapes = &self.document.doc_info.char_shapes;
        let get = |id: &u32| shapes.get(*id as usize);
        let Some(first) = new.first().and_then(get) else {
            return false;
        };
        old.iter()
            .chain(new)
            .all(|id| get(id).is_some_and(|shape| same_positions(first, shape)))
    }

    /// Call this before `raw_stream` of the section becomes `None`. Until
    /// [`Self::end_paint_only_edit`], a mark for a new layout does not turn off the saved rules.
    pub(crate) fn begin_paint_only_edit(&mut self, section: usize, only_paint: bool) {
        if !only_paint {
            return;
        }
        self.paint_only_section = Some(section);
        if let Some(section) = self.document.sections.get_mut(section) {
            let unedited = section.raw_stream.is_some();
            if let Some(seal) = &mut section.raw_provenance {
                seal.positions_kept |= unedited;
            }
        }
    }

    /// Call this after an edit of body text, a Return or a join. `paragraphs` have the text now.
    pub(crate) fn keep_saved_rules_after_text_edit(
        &mut self,
        section: usize,
        paragraphs: std::ops::RangeInclusive<usize>,
    ) {
        if !self.render_normalization.edits.uses_saved_rules(section) {
            return;
        }
        let Some(section_ref) = self.document.sections.get_mut(section) else {
            return;
        };
        let has_object = section_ref
            .paragraphs
            .iter()
            .enumerate()
            .filter(|(index, _)| paragraphs.contains(index))
            .flat_map(|(_, paragraph)| &paragraph.controls)
            .any(|control| {
                matches!(
                    control,
                    Control::Table(_)
                        | Control::Shape(_)
                        | Control::Picture(_)
                        | Control::Equation(_)
                        | Control::Form(_)
                )
            });
        if has_object {
            self.render_normalization.edits.forget(section);
        } else if let Some(seal) = &mut section_ref.raw_provenance {
            seal.positions_kept = true;
        }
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
