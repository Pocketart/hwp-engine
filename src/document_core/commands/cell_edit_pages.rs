//! An edit of plain text in a cell that keeps the place and the size of each line keeps all pages. The same is true for
//! a format that only paints.

use super::super::TableTextReflowKey;
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::same::Same;
use crate::model::table::{Cell, Table};
use crate::renderer::layout::table_layout::cell_paragraph_size::CellParagraphSize;
use std::sync::Arc;

type Path<'a> = &'a [(usize, usize, usize)];

/// The state before the edit.
pub(crate) struct CellEditPages {
    pages: Vec<u32>,
    profile: LayoutCompatibilityProfile,
    /// The revision of the normalized copy of the section.
    revision: u64,
    size: CellParagraphSize,
    /// The start of the next paragraph in the cell.
    following: Option<i32>,
    /// The layout knows that the lines of this table are not the saved ones.
    reflowed: bool,
    /// A format that only paints keeps the saved lines and their rules.
    only_paints: bool,
}

/// The state before a format of letters in a cell.
pub(crate) struct CellBeforeFormat {
    path: Vec<(usize, usize, usize)>,
    pages: CellEditPages,
    /// The section had the bytes of its file, thus the format is its first edit.
    saved_body: bool,
}

impl CellEditPages {
    /// The page to paint again, if there is only one.
    pub(crate) fn single_page(&self) -> Option<u32> {
        match self.pages.as_slice() {
            [page] => Some(*page),
            _ => None,
        }
    }
}

/// The innermost table, cell and paragraph. `None` if the path goes through a caption or a different object.
fn innermost<'a>(
    paragraphs: &'a [Paragraph],
    paragraph: usize,
    path: Path,
) -> Option<(&'a Table, &'a Cell, &'a Paragraph)> {
    let mut host = paragraphs.get(paragraph)?;
    let mut found = None;
    for &(control, cell, inner) in path {
        let Control::Table(table) = host.controls.get(control)? else {
            return None;
        };
        let cell = table.cells.get(cell)?;
        host = cell.paragraphs.get(inner)?;
        found = Some((table.as_ref(), cell, host));
    }
    found
}

fn innermost_mut<'a>(
    paragraphs: &'a mut [Paragraph],
    paragraph: usize,
    path: Path,
) -> Option<&'a mut Paragraph> {
    let mut host = paragraphs.get_mut(paragraph)?;
    for &(control, cell, inner) in path {
        let Control::Table(table) = host.controls.get_mut(control)? else {
            return None;
        };
        host = table.cells.get_mut(cell)?.paragraphs.get_mut(inner)?;
    }
    Some(host)
}

/// Text without objects and fields, with lines that this engine made. The first edit of a saved paragraph changes the
/// rules for its table.
fn is_plain(paragraph: &Paragraph) -> bool {
    can_be_painted(paragraph)
        && paragraph.cell_lines_edited
        && paragraph.controls.is_empty()
        && paragraph.field_ranges.is_empty()
        && paragraph.orphan_field_ends.is_empty()
}

/// The lines of the paragraph are ready. A format that only paints does not touch its objects and fields.
fn can_be_painted(paragraph: &Paragraph) -> bool {
    !paragraph.cell_format_vpos_dirty
        && !paragraph.stored_text_partition_is_dirty()
        && !paragraph.line_segs.is_empty()
        && paragraph.title_marks.is_empty()
        && paragraph.layout_only_fill_lines == 0
}

impl DocumentCore {
    /// Call this before an edit of text in a cell. `None` says that the edit needs new pages.
    pub(crate) fn pages_for_plain_cell_edit(
        &self,
        section_idx: usize,
        para_idx: usize,
        path: Path,
        text: &str,
    ) -> Option<CellEditPages> {
        let section = self.document.sections.get(section_idx)?;
        // A section that is not from a file has the same rules always.
        let saved_rules = section.raw_provenance.is_some()
            && (self.render_normalization.edits.get(section_idx))
                .is_none_or(|known| known.saved_rules);
        if saved_rules || section.raw_stream.is_some() || text.chars().any(char::is_control) {
            return None;
        }
        self.pages_for_cell_edit(section_idx, para_idx, path, false)
    }

    /// Call this before a format of letters in a cell. `None` says that the format needs new pages, or that a batch makes
    /// them later.
    pub(crate) fn cell_before_format(
        &self,
        section_idx: usize,
        para_idx: usize,
        path: Path,
    ) -> Option<CellBeforeFormat> {
        Some(CellBeforeFormat {
            path: path.to_vec(),
            pages: self.pages_for_cell_edit(section_idx, para_idx, path, true)?,
            saved_body: self.document.sections[section_idx].raw_stream.is_some(),
        })
    }

    /// Call this when the document has the new styles, before `end_paint_only_edit`. False: the pages need a new layout.
    pub(super) fn repaint_formatted_cell(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        before: CellBeforeFormat,
    ) -> bool {
        let CellBeforeFormat {
            path,
            pages,
            saved_body,
        } = before;
        let stay = self.paint_only_section == Some(section_idx)
            && self.pages_of_section_are_ready(section_idx, saved_body)
            && (self.keep_pages_if_lines_stay(Some(pages), section_idx, para_idx, &path)).is_some();
        if stay {
            self.forget_kept_layout();
        }
        stay
    }

    fn pages_for_cell_edit(
        &self,
        section_idx: usize,
        para_idx: usize,
        path: Path,
        only_paints: bool,
    ) -> Option<CellEditPages> {
        let section = self.document.sections.get(section_idx)?;
        if self.batch_mode
            || self.render_normalization.kept_measures.are_forgotten()
            || !self.pages_are_current()
            || section.section_def.cell_grid().is_some()
            || (self.effective_layout_profile()).legacy_hwp3_stored_geometry()
        {
            return None;
        }
        let fits = if only_paints {
            can_be_painted
        } else {
            is_plain
        };
        let (table, cell, paragraph) = innermost(&section.paragraphs, para_idx, path)?;
        let rendered = innermost(self.section_render_paragraphs(section_idx), para_idx, path)?;
        // The normalized copy has the same paragraph. Thus the edit can go into both.
        if !fits(paragraph) || !paragraph.same(rendered.2) {
            return None;
        }
        // A table over the text also draws its rest on pages that have no item for it.
        let pages = self.pages_of_control(section_idx, para_idx, path.first()?.0);
        if pages.is_empty() {
            return None;
        }
        let next = path.last()?.2 + 1;
        let outer = innermost(&section.paragraphs, para_idx, &path[..1])?.0;
        Some(CellEditPages {
            pages,
            profile: self.section_layout_profile(section_idx),
            revision: self.section_revision(section_idx),
            size: self.cell_size(section_idx, (table, cell, paragraph))?,
            following: (cell.paragraphs.get(next))
                .and_then(|paragraph| paragraph.line_segs.first())
                .map(|line| line.vertical_pos),
            reflowed: self.is_text_reflowed(outer),
            only_paints,
        })
    }

    /// Call this after the paragraph has its new lines.
    pub(crate) fn cell_lines_stay(
        &self,
        before: &CellEditPages,
        section_idx: usize,
        para_idx: usize,
        path: Path,
    ) -> bool {
        let section = &self.document.sections[section_idx];
        let Some((table, cell, paragraph)) = innermost(&section.paragraphs, para_idx, path) else {
            return false;
        };
        let next = path.last().map_or(0, |entry| entry.2 + 1);
        let following = (cell.paragraphs.get(next))
            .and_then(|paragraph| paragraph.line_segs.first())
            .map(|line| line.vertical_pos);
        let outer = innermost(&section.paragraphs, para_idx, &path[..1]);
        let fits = if before.only_paints {
            can_be_painted
        } else {
            is_plain
        };
        section.raw_stream.is_none()
            && fits(paragraph)
            && before.profile == self.section_layout_profile(section_idx)
            && before.revision == self.section_revision(section_idx)
            && before.following == following
            && outer.is_some_and(|outer| before.reflowed == self.is_text_reflowed(outer.0))
            && self
                .cell_size(section_idx, (table, cell, paragraph))
                .as_ref()
                == Some(&before.size)
    }

    /// Put the edited paragraph into the normalized copy. The next layout measures the table again.
    pub(crate) fn keep_pages_after_cell_edit(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        path: Path,
        only_paints: bool,
    ) {
        let source = &self.document.sections[section_idx].paragraphs;
        let edited = innermost(source, para_idx, path).map(|found| found.2);
        let copy = (self.render_normalization.sections.get_mut(section_idx))
            .and_then(Option::as_mut)
            .map(|section| Arc::make_mut(&mut section.paragraphs));
        if let (Some(edited), Some(copy)) = (edited, copy) {
            match innermost_mut(copy, para_idx, path) {
                // The layout knows the tables in the paragraph by their address, thus they stay.
                Some(paragraph) if only_paints => {
                    paragraph.char_shapes.clone_from(&edited.char_shapes);
                }
                Some(paragraph) => *paragraph = edited.clone(),
                None => {}
            }
        }
        self.render_normalization.edited.insert(section_idx);
        self.mark_paragraph_dirty(section_idx, para_idx);
        self.forget_kept_positions(section_idx);
        self.render_normalization
            .edits
            .known(section_idx)
            .changed_in_object(para_idx);
        self.layout_engine.forget_known_tables();
    }

    /// Keep the pages of an edit by path. The answer is `None` if the edit needs new pages.
    pub(crate) fn keep_pages_if_lines_stay(
        &mut self,
        before: Option<CellEditPages>,
        section_idx: usize,
        para_idx: usize,
        path: Path,
    ) -> Option<CellEditPages> {
        let before =
            before.filter(|before| self.cell_lines_stay(before, section_idx, para_idx, path))?;
        self.keep_pages_after_cell_edit(section_idx, para_idx, path, before.only_paints);
        // These caches know the tables around the cell only by their addresses.
        self.layout_engine.clear_layout_caches();
        self.invalidate_pages_of_cell_edit(&before);
        Some(before)
    }

    pub(crate) fn invalidate_pages_of_cell_edit(&self, before: &CellEditPages) {
        for page in &before.pages {
            self.invalidate_page_tree_cache_page(*page);
        }
    }

    fn cell_size(
        &self,
        section_idx: usize,
        (table, cell, paragraph): (&Table, &Cell, &Paragraph),
    ) -> Option<CellParagraphSize> {
        let spacing = self.document.sections[section_idx]
            .section_def
            .default_tab_spacing;
        let _tabs = self.styles.section_tab_scope(spacing, self.dpi);
        self.layout_engine
            .cell_paragraph_size(table, cell, paragraph, &self.styles)
    }

    fn section_revision(&self, section_idx: usize) -> u64 {
        (self.render_normalization.section_revisions)
            .get(section_idx)
            .copied()
            .unwrap_or(0)
    }

    fn is_text_reflowed(&self, table: &Table) -> bool {
        self.render_normalization
            .text_reflowed_tables
            .contains(&TableTextReflowKey::from_table(table))
    }
}
