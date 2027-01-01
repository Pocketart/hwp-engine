//! Line composition after an edit of a table.

use crate::document_core::DocumentCore;
use crate::model::paragraph::LineSeg;

pub(super) type SavedLines = Vec<(Vec<LineSeg>, bool)>;

impl DocumentCore {
    /// Composes the body paragraph that contains an edited table.
    ///
    /// The result for a body paragraph depends only on this paragraph and on the styles. So
    /// the other paragraphs of the section keep their lines. If the edit adds, removes or
    /// swaps body paragraphs, use `recompose_section`.
    pub(super) fn recompose_table_paragraph(&mut self, section_idx: usize, para_idx: usize) {
        self.recompose_paragraph(section_idx, para_idx);
        self.mark_section_dirty_in_object(section_idx, para_idx);
        // The command already gave the table its height. A comparison with the height before would change it again.
        if let Some(measured) = self.measured_sections.get_mut(section_idx) {
            measured.forget_tables_of(para_idx);
        }
    }

    /// The saved lines of the body paragraphs after `para_idx`, before an edit that can move
    /// them. Give them to `compose_moved_paragraphs` after the edit.
    pub(super) fn saved_lines_after(&self, section_idx: usize, para_idx: usize) -> SavedLines {
        self.document
            .sections
            .get(section_idx)
            .and_then(|section| section.paragraphs.get(para_idx + 1..))
            .unwrap_or_default()
            .iter()
            .map(|para| (para.line_segs.clone(), para.stored_flow_shifted))
            .collect()
    }

    /// The end of a command that added, changed or removed an object of the body paragraph `para_idx`, or in a cell of
    /// it. Not for a paragraph that starts new columns, and not for a command that adds a paragraph.
    pub(super) fn compose_paragraph_of_object(&mut self, section_idx: usize, para_idx: usize) {
        let paragraphs = self.document.sections[section_idx].paragraphs.len();
        // Someone can put paragraphs directly into the document. They do not have a composition yet.
        let all_composed = self.composed.get(section_idx).map(Vec::len) == Some(paragraphs);
        if all_composed {
            self.recompose_paragraph(section_idx, para_idx);
        } else {
            self.recompose_section(section_idx);
        }
        self.mark_section_dirty_in_object(section_idx, para_idx);
    }

    /// The end of a command that changed the body paragraph `para_idx` and added paragraphs after it.
    ///
    /// `after` comes from `saved_lines_after`, before the command. `shapes` has the paragraph shapes of the new
    /// paragraphs. Only the changed, the new and the moved paragraphs get a new composition.
    pub(super) fn lay_out_changed_paragraphs(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        after: &SavedLines,
        shapes: &[u16],
    ) {
        let moved = self.document.sections[section_idx].paragraphs.len() - after.len();
        let keeps_styles = if self.batch_mode {
            self.refresh_styles_in_batch(Some(shapes));
            true
        } else {
            self.take_styles_of_format(shapes)
        };
        let all_composed =
            self.composed.get(section_idx).map(Vec::len) == Some(para_idx + 1 + after.len());
        if all_composed {
            for added in para_idx + 1..moved {
                self.insert_composed_paragraph(section_idx, added);
            }
        }
        if self.batch_mode && !all_composed {
            self.recompose_section(section_idx);
            return;
        }
        if !keeps_styles || !all_composed {
            self.rebuild_section(section_idx);
            return;
        }
        self.recompose_paragraph(section_idx, para_idx);
        self.compose_moved_paragraphs(section_idx, moved - 1, after);
        self.mark_section_dirty_in_object(section_idx, para_idx);
        if !self.batch_mode {
            self.flush_cell_format_vpos();
            self.paginate_if_needed();
        }
    }

    /// Composes each paragraph after `para_idx` with other saved lines again, because the
    /// composition can read the position of a line.
    pub(super) fn compose_moved_paragraphs(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        before: &SavedLines,
    ) {
        for (offset, (lines, shifted)) in before.iter().enumerate() {
            let moved = para_idx + 1 + offset;
            let para = &self.document.sections[section_idx].paragraphs[moved];
            if para.line_segs != *lines || para.stored_flow_shifted != *shifted {
                self.recompose_paragraph(section_idx, moved);
            }
        }
    }
}
