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

impl DocumentCore {
    /// The saved lines that `rebuild_formatted_paragraph` needs from before the format.
    pub(super) fn lines_before_format(&self, section: usize, para: usize) -> SavedLines {
        if self.batch_mode {
            // The end of the batch lays out the section, without a comparison.
            return SavedLines::new();
        }
        self.saved_lines_after(section, para)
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
        before: &SavedLines,
        resolved: Option<Arc<ResolvedStyleSet>>,
    ) {
        if !self.take_styles_of_format(shapes, resolved) {
            self.rebuild_section(section);
            return;
        }
        self.flush_cell_format_vpos();
        self.recompose_paragraph(section, para);
        self.compose_moved_paragraphs(section, para, before);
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
        self.recompose_paragraph(section, para);
        self.paginate();
    }

    /// Takes the new styles and keeps the measurements. False: the format can change something
    /// outside of its paragraph, and the caller must do the full work.
    fn take_styles_of_format(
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
        styles.supplemental_metrics = self.styles.supplemental_metrics.clone();
        let metrics = self
            .canvas_metrics
            .as_ref()
            .and_then(crate::document_core::canvas_metrics::CanvasMetricSession::active_snapshot);
        let same_metrics = match (&metrics, &styles.supplemental_metrics) {
            (None, None) => true,
            (Some(new), Some(old)) => Arc::ptr_eq(new, old),
            _ => false,
        };
        if !same_metrics || !styles.extends(&self.styles) {
            return false;
        }
        std::mem::swap(&mut styles.line_widths, &mut self.styles.line_widths);
        std::mem::swap(
            &mut styles.kept_paragraphs,
            &mut self.styles.kept_paragraphs,
        );
        self.styles = styles;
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
