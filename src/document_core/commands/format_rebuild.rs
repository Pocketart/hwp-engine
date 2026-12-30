//! The page layout after a format of one paragraph.
//!
//! A format adds an entry to a style table or uses a known one. If all earlier entries stay
//! the same, the measurements of the tables and lines stay correct, and only the formatted
//! paragraph needs a new line composition. A comparison of the styles proves this each time.

use super::table_compose::SavedLines;
use crate::document_core::DocumentCore;
use crate::model::style::HeadType;
use crate::renderer::style_resolver::ResolvedStyleSet;
use std::sync::Arc;

/// What `rebuild_formatted_paragraph` needs from before the format.
#[derive(Default)]
pub(super) struct BeforeFormat {
    lines: SavedLines,
    /// The section has the bytes of its file, thus the format is its first edit.
    saved_body: bool,
}

impl DocumentCore {
    /// Call this before the format changes the paragraph or `raw_stream`.
    pub(super) fn lines_before_format(&self, section: usize, para: usize) -> BeforeFormat {
        if self.batch_mode {
            // The end of the batch lays out the section, without a comparison.
            return BeforeFormat::default();
        }
        BeforeFormat {
            lines: self.saved_lines_after(section, para),
            saved_body: (self.document.sections.get(section))
                .is_some_and(|section| section.raw_stream.is_some()),
        }
    }

    /// Makes the pages correct after a format of one body paragraph, outside of a batch.
    ///
    /// `shapes` has the paragraph shapes before and after the format. It is empty for a format
    /// of letters. `resolved` has the styles of the document as it is now, if the caller has
    /// them.
    pub(super) fn rebuild_formatted_paragraph(
        &mut self,
        section: usize,
        para: usize,
        shapes: &[u16],
        before: &BeforeFormat,
        resolved: Option<Arc<ResolvedStyleSet>>,
    ) {
        if !self.take_styles_of_format(shapes, resolved) {
            self.rebuild_section(section);
            return;
        }
        self.flush_cell_format_vpos();
        if self.repaint_formatted_paragraph(section, para, before.saved_body) {
            return;
        }
        self.recompose_formatted_paragraph(section, para);
        self.compose_moved_paragraphs(section, para, &before.lines);
        self.paginate();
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
        if self.batch_mode {
            self.rebuild_section_deferred_in_batch(section, Some(shapes));
            return;
        }
        // Other sections can show the same header.
        if self.is_header_footer_control(section, para, control)
            || !self.take_styles_of_format(shapes, None)
        {
            self.rebuild_section(section);
            return;
        }
        self.flush_cell_format_vpos();
        self.recompose_formatted_paragraph(section, para);
        self.paginate();
    }

    /// `recompose_paragraph` for a format. It handles each call as an edit of text, and an edit of
    /// a paragraph with an object turns the rules for the saved layout off. A format that only
    /// paints must keep them.
    pub(super) fn recompose_formatted_paragraph(&mut self, section: usize, para: usize) {
        let only_paints = self.paint_only_section == Some(section);
        let saved = (self.document.sections.get(section))
            .and_then(|section| section.raw_provenance.as_ref())
            .map(|seal| seal.positions_kept)
            .filter(|_| only_paints);
        self.recompose_paragraph(section, para);
        let seal = (self.document.sections.get_mut(section))
            .and_then(|section| section.raw_provenance.as_mut());
        if let (Some(saved), Some(seal)) = (saved, seal) {
            seal.positions_kept = saved;
        }
    }

    /// Takes the new styles and keeps the measurements. False: the format can change something
    /// outside of its paragraph, and the caller must do the full work.
    pub(super) fn take_styles_of_format(
        &mut self,
        shapes: &[u16],
        resolved: Option<Arc<ResolvedStyleSet>>,
    ) -> bool {
        // A layout for a viewport composes its paragraphs again when it comes to them.
        if self.viewport_layout.is_some() || self.format_changes_numbers(shapes) {
            return false;
        }
        let mut styles = resolved
            .and_then(|styles| Arc::try_unwrap(styles).ok())
            .unwrap_or_else(|| self.resolve_render_styles());
        if !self.metrics_are_current() {
            return false;
        }
        styles.supplemental_metrics = self.styles.supplemental_metrics.clone();
        if !styles.extends(&self.styles) {
            return false;
        }
        self.take_styles_with_measures(styles);
        true
    }

    /// The number of a paragraph depends on the paragraphs before it.
    fn format_changes_numbers(&self, shapes: &[u16]) -> bool {
        shapes.iter().any(|&id| {
            self.document
                .doc_info
                .para_shapes
                .get(usize::from(id))
                .is_none_or(|shape| shape.head_type != HeadType::None)
        })
    }
}
