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
        // The table can move all that comes after it.
        if let Some(dirty) = self.dirty_paragraphs.get_mut(section_idx) {
            *dirty = None;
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
