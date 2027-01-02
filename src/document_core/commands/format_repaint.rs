//! New paint for one body paragraph, without a new page layout. `cell_edit_pages.rs` has the same for a cell.
//!
//! A text color moves no letter, thus the pages stay the same. The paragraph gets new runs, and
//! each page that is shown is drawn from them. `kept_positions.rs` decides if a format only paints.
//!
//! The layout code reads more than the places of letters. It also reads the number of runs, the
//! width of a run and the origin of the saved file. This file compares these values. If one of them
//! is different or not known, the answer is `false`, and the caller makes a new page layout.

use crate::document_core::DocumentCore;
use crate::model::line_seg_tags;
use crate::model::paragraph::Paragraph;
use crate::model::same::Same;
use crate::renderer::composer::{
    compose_paragraph_with_horizontal_shaping, estimate_composed_line_width, ComposedParagraph,
};
use crate::renderer::para_has_no_stored_line_segs;
use crate::renderer::style_resolver::ResolvedStyleSet;
use std::sync::Arc;

/// A sum of the same widths in other groups can have a different last digit.
const SAME_WIDTH: f64 = 1e-6;

/// The paragraph has only text, and its lines come from the file. The engine breaks other lines
/// again in each layout, and a run can end there at a different place.
fn has_only_saved_text(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty()
        && paragraph.title_marks.is_empty()
        && paragraph.orphan_field_ends.is_empty()
        && paragraph.layout_field_values.is_empty()
        && !paragraph.char_shapes.is_empty()
        && paragraph.char_offsets.len() == paragraph.text.chars().count()
        && !para_has_no_stored_line_segs(paragraph)
        && (paragraph.line_segs.iter()).all(|line| line.line_height > 0 && line.segment_width > 0)
}

/// The two compositions have the same lines, with the same text and the same width.
///
/// The engine rounds the width of each run. Thus a color of some letters of a run can make the line
/// one pixel wider, and the layout can then decide in a different way.
fn same_lines(a: &ComposedParagraph, b: &ComposedParagraph, styles: &ResolvedStyleSet) -> bool {
    let other_owner = |composed: &ComposedParagraph| {
        composed.frame_geometry.is_some() || composed.horizontal_shaping.is_some()
    };
    if other_owner(a)
        || other_owner(b)
        || a.para_style_id != b.para_style_id
        || a.tab_extended != b.tab_extended
        || format!("{:?}", a.numbering_text) != format!("{:?}", b.numbering_text)
        || a.lines.len() != b.lines.len()
    {
        return false;
    }
    a.lines.iter().zip(&b.lines).all(|(a, b)| {
        let width = |line| estimate_composed_line_width(line, styles);
        a.line_height == b.line_height
            && a.baseline_distance == b.baseline_distance
            && a.segment_width == b.segment_width
            && a.column_start == b.column_start
            && a.line_spacing == b.line_spacing
            && a.has_line_break == b.has_line_break
            && a.char_start == b.char_start
            && (a.runs.iter().flat_map(|run| run.text.chars()))
                .eq(b.runs.iter().flat_map(|run| run.text.chars()))
            && (width(a) - width(b)).abs() < SAME_WIDTH
    })
}

impl DocumentCore {
    /// Call this between `begin_paint_only_edit` and `end_paint_only_edit`, when the document has
    /// the new styles. `had_saved_body` says that this is the first edit of the section.
    ///
    /// False: nothing changed here, and the pages need a new layout.
    pub(super) fn repaint_formatted_paragraph(
        &mut self,
        section: usize,
        para: usize,
        had_saved_body: bool,
    ) -> bool {
        if self.paint_only_section != Some(section)
            || !has_only_saved_text(&self.document.sections[section].paragraphs[para])
            || !self.pages_of_section_are_ready(section, had_saved_body)
            || self.a_page_has_its_own_lines_of(section, para)
        {
            return false;
        }
        let spacing = (self.document.sections[section].section_def).default_tab_spacing;
        let _tabs = self.styles.section_tab_scope(spacing, self.dpi);
        let source = &self.document.sections[section].paragraphs[para];
        let new = compose_paragraph_with_horizontal_shaping(source, &self.styles);
        let Some(old) = self.composed[section].get(para) else {
            return false;
        };
        if !same_lines(old, &new, &self.styles) {
            return false;
        }
        if let Some(Some(rendered)) = self.render_normalization.sections.get_mut(section) {
            // The pages are drawn from a copy. It must not have a repair for this paragraph.
            let revision = self.render_normalization.section_revisions.get(section);
            if revision != Some(&rendered.source_revision) {
                return false;
            }
            // The layout knows the paragraphs of the copy by their address.
            let (Some(paragraphs), Some(composed)) = (
                Arc::get_mut(&mut rendered.paragraphs),
                Arc::get_mut(&mut rendered.composed),
            ) else {
                return false;
            };
            let (Some(paragraph), Some(lines)) = (paragraphs.get_mut(para), composed.get_mut(para))
            else {
                return false;
            };
            let mut painted = paragraph.clone();
            painted.char_shapes.clone_from(&source.char_shapes);
            if !painted.same(source) || format!("{lines:?}") != format!("{old:?}") {
                return false;
            }
            *paragraph = painted;
            *lines = new.clone();
        }
        self.composed[section][para] = new;
        self.render_normalization.edited.insert(section);
        // The next layout for a different reason measures the new runs, and it starts at them.
        self.mark_paragraph_dirty(section, para);
        if let Some(change) = &mut self.render_normalization.edits.known(section).change {
            change.also(para, true);
        }
        self.forget_kept_layout();
        self.invalidate_page_tree_cache();
        true
    }

    /// No edit waits for its layout, and a new layout of the section has the same rules.
    pub(super) fn pages_of_section_are_ready(
        &mut self,
        section: usize,
        had_saved_body: bool,
    ) -> bool {
        let sections = self.document.sections.len();
        let profile = self.effective_layout_profile();
        let saved_rules = !self.document.sections[section].layout_edited();
        // The mark for lines from this engine is only valid for the bytes of the opened file.
        let loses_owner_of_lines = had_saved_body
            && (self.document.extra_streams.iter())
                .any(|(path, _)| path == line_seg_tags::HWP_STREAM);
        !self.batch_mode
            && self.viewport_layout.is_none()
            && !self.first_layout_waits()
            && !self.pending_cell_format_vpos
            && self.deferred_pagination_descriptor.is_none()
            && self.pending_pagination_job.is_none()
            && self.body_page_field_error.is_none()
            && self.composed.len() == sections
            && self.pagination.len() == sections
            && self.dirty_sections.len() == sections
            && self.dirty_sections.iter().all(|dirty| !dirty)
            && (0..sections).all(|section| self.pages_have_profile_of_section(section))
            && self.render_normalization.edits.known(section).saved_rules == saved_rules
            && !loses_owner_of_lines
            && !profile.legacy_hwp3_stored_geometry()
            && self.document.sections[section]
                .section_def
                .cell_grid()
                .is_none()
            && self.layout_engine.exact_font_source_registry_counts().0 == 0
    }

    /// The page layout can keep a different composition of a paragraph. It has the old runs.
    fn a_page_has_its_own_lines_of(&self, section: usize, para: usize) -> bool {
        (self.pagination[section].pages.iter())
            .flat_map(|page| &page.column_contents)
            .any(|column| {
                column.computed_paragraphs.contains_key(&para)
                    || column.host_compositions.contains_key(&para)
                    || column.inline_flow_plans.contains_key(&para)
            })
    }
}
