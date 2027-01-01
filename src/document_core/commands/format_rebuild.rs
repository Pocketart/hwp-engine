//! The page layout after a format of one paragraph.
//!
//! A format adds an entry to a style table or uses a known one. If all earlier entries stay
//! the same, the measurements of the tables and lines stay correct, and only the formatted
//! paragraph needs a new line composition. A comparison of the styles proves this each time.

use super::cell_edit_pages::CellBeforeFormat;
use crate::document_core::DocumentCore;
use crate::model::style::HeadType;

/// What a format of one body paragraph changes around it.
pub(super) struct FormatChange {
    /// The section had the bytes of its file, thus the format is its first edit.
    saved_body: bool,
    /// The later paragraphs that moved. It comes from `recalculate_section_vpos`.
    pub(super) moved: Vec<usize>,
}

impl DocumentCore {
    /// Call this before the format changes `raw_stream`.
    pub(super) fn before_format(&self, section: usize) -> FormatChange {
        FormatChange {
            saved_body: (self.document.sections.get(section))
                .is_some_and(|section| section.raw_stream.is_some()),
            moved: Vec::new(),
        }
    }

    /// Makes the pages correct after a format of one body paragraph, outside of a batch.
    ///
    /// `shapes` has the paragraph shapes before and after the format. It is empty for a format
    /// of letters.
    pub(super) fn rebuild_formatted_paragraph(
        &mut self,
        section: usize,
        para: usize,
        shapes: &[u16],
        change: &FormatChange,
    ) {
        if !self.take_styles_of_format(shapes) {
            self.rebuild_section(section);
            return;
        }
        self.flush_cell_format_vpos();
        if self.repaint_formatted_paragraph(section, para, change.saved_body) {
            return;
        }
        // The composition can read the position of a line.
        for &moved in &change.moved {
            self.compose_edited_paragraph(section, moved);
            self.mark_paragraph_dirty(section, moved);
        }
        self.recompose_formatted_paragraph(section, para, !change.moved.is_empty());
        self.paginate_if_needed();
    }

    /// The same for a paragraph in a cell or in a text box. `control` is the outermost control,
    /// in the body paragraph `para`.
    pub(super) fn rebuild_formatted_cell(
        &mut self,
        section: usize,
        para: usize,
        control: usize,
        shapes: &[u16],
    ) {
        self.rebuild_cell_after_format(section, para, control, shapes, None);
    }

    /// The same for a format of letters. `before` comes from `cell_before_format`.
    pub(super) fn rebuild_cell_with_formatted_letters(
        &mut self,
        section: usize,
        para: usize,
        control: usize,
        before: Option<CellBeforeFormat>,
    ) {
        self.rebuild_cell_after_format(section, para, control, &[], before);
    }

    fn rebuild_cell_after_format(
        &mut self,
        section: usize,
        para: usize,
        control: usize,
        shapes: &[u16],
        before: Option<CellBeforeFormat>,
    ) {
        // Other sections can show the same header.
        if self.is_header_footer_control(section, para, control) {
            self.rebuild_section_deferred_in_batch(section, Some(shapes));
            return;
        }
        if self.batch_mode {
            self.refresh_styles_in_batch(Some(shapes));
            self.invalidate_page_tree_cache();
            self.mark_section_dirty_in_object(section, para);
            self.mark_paragraph_dirty(section, para);
            return;
        }
        if !self.take_styles_of_format(shapes) {
            self.rebuild_section(section);
            return;
        }
        if before.is_some_and(|before| self.repaint_formatted_cell(section, para, before)) {
            return;
        }
        self.flush_cell_format_vpos();
        self.recompose_formatted_paragraph(section, para, false);
        self.paginate_if_needed();
    }

    /// `recompose_paragraph` for a format. `moves`: the text after the paragraph moves.
    ///
    /// The rules for the saved layout stay or go as after an edit of text. The saved document opens with these rules
    /// again, and the pages on the screen must be the same as its pages. A format that only paints always keeps them.
    pub(super) fn recompose_formatted_paragraph(
        &mut self,
        section: usize,
        para: usize,
        moves: bool,
    ) {
        let only_paints = self.paint_only_section == Some(section);
        let saved = (self.document.sections.get(section))
            .and_then(|section| section.raw_provenance.as_ref())
            .map(|seal| seal.positions_kept)
            .filter(|_| only_paints);
        let moves = self.compose_edited_paragraph(section, para) || moves;
        self.mark_composed_paragraph_dirty(section, para, moves);
        let seal = (self.document.sections.get_mut(section))
            .and_then(|section| section.raw_provenance.as_mut());
        if let (Some(saved), Some(seal)) = (saved, seal) {
            seal.positions_kept = saved;
        }
    }

    /// Takes the new styles and keeps the measurements. False: the format can change something
    /// outside of its paragraph, and the caller must do the full work.
    pub(crate) fn take_styles_of_format(&mut self, shapes: &[u16]) -> bool {
        // A layout for a viewport composes its paragraphs again when it comes to them.
        if self.viewport_layout.is_some()
            || self.format_changes_numbers(shapes)
            || !self.metrics_are_current()
        {
            return false;
        }
        self.take_styles_that_only_add()
    }

    /// The number of a paragraph depends on the paragraphs before it.
    pub(super) fn format_changes_numbers(&self, shapes: &[u16]) -> bool {
        shapes.iter().any(|&id| {
            self.document
                .doc_info
                .para_shapes
                .get(usize::from(id))
                .is_none_or(|shape| shape.head_type != HeadType::None)
        })
    }
}
