//! An edit of plain text in the body that keeps the place and the size of each line keeps all pages.

use super::super::queries::rendering::{FocusedPageTreePatch, PageBeforeEdit};
use super::text_editing::line_seg_metrics_match_ignoring_text_start;
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::paragraph::LineSeg;

/// The layout reads only the line and the page of this control. The new lines of the paragraph contain its width.
///
/// An equation, a picture or a shape can stand in the line like a letter. If not, it has its own place on the page, and
/// the text can go around it. This is also so for a table.
fn only_needs_its_line(control: &Control) -> bool {
    match control {
        Control::SectionDef(_)
        | Control::ColumnDef(_)
        | Control::Header(_)
        | Control::Footer(_)
        | Control::Footnote(_)
        | Control::Endnote(_)
        | Control::NewNumber(_)
        | Control::PageNumberPos(_)
        | Control::PageNumCtrl(_)
        | Control::PageHide(_)
        | Control::Bookmark(_)
        | Control::IndexMark(_)
        | Control::Field(_) => true,
        Control::Equation(_) | Control::Picture(_) | Control::Shape(_) => {
            control.stands_in_the_line()
        }
        Control::Table(_)
        | Control::AutoNumber(_)
        | Control::Ruby(_)
        | Control::CharOverlap(_)
        | Control::Hyperlink(_)
        | Control::HiddenComment(_)
        | Control::Form(_)
        | Control::Unknown(_) => false,
    }
}

/// The pages of a paragraph before an edit of its text. If the edit keeps the place and the size of
/// each line, and the place of the following paragraph, then all pages keep their breaks.
pub(super) struct BodyEditPages {
    pages: Vec<u32>,
    /// A changed profile can affect every page, even with equal lines.
    profile: crate::model::provenance::LayoutCompatibilityProfile,
    lines: Vec<LineSeg>,
    /// Removed text can contain controls.
    controls: usize,
    following: Option<(usize, i32)>,
    kept: Option<PageBeforeEdit>,
}

impl BodyEditPages {
    /// The letters can go to the next line, or come back from it.
    pub(super) fn lines_stay(
        &self,
        core: &DocumentCore,
        section_idx: usize,
        para_idx: usize,
    ) -> bool {
        let paragraphs = &core.document.sections[section_idx].paragraphs;
        let lines = &paragraphs[para_idx].line_segs;
        self.profile == core.effective_layout_profile()
            && paragraphs[para_idx].controls.len() == self.controls
            && lines.len() == self.lines.len()
            && lines
                .iter()
                .zip(&self.lines)
                .all(|(new, old)| line_seg_metrics_match_ignoring_text_start(new, old))
            && self.following.is_none_or(|(next, y)| {
                paragraphs[next]
                    .line_segs
                    .first()
                    .is_some_and(|line| line.vertical_pos == y)
            })
    }

    /// The page to paint again, if there is only one.
    pub(super) fn single_page(&self) -> Option<u32> {
        match self.pages.as_slice() {
            [page] => Some(*page),
            _ => None,
        }
    }
}

impl DocumentCore {
    /// Call this before an edit of text. `None` says that the edit needs new pages.
    pub(super) fn pages_for_plain_body_edit(
        &self,
        section_idx: usize,
        para_idx: usize,
        char_offset: usize,
        delete_count: usize,
        text: &str,
    ) -> Option<BodyEditPages> {
        use crate::renderer::pagination::PageItem;
        use crate::renderer::typeset::TypesetEngine;

        let section = &self.document.sections[section_idx];
        let para = &section.paragraphs[para_idx];
        let rendered_paragraphs = self.section_render_paragraphs(section_idx);
        let rendered = rendered_paragraphs.get(para_idx)?;
        if self.batch_mode
            || self.render_normalization.kept_measures.are_forgotten()
            || self.dirty_sections.iter().any(|&dirty| dirty)
            || self.pending_pagination_job.is_some()
            || self.deferred_pagination_descriptor.is_some()
            || section.section_def.cell_grid().is_some()
            || self
                .effective_layout_profile()
                .legacy_hwp3_stored_geometry()
            || para.line_segs.is_empty()
            || para.stored_text_partition_is_dirty()
            || !para.controls.iter().all(only_needs_its_line)
            || !para.title_marks.is_empty()
            || !para.orphan_field_ends.is_empty()
            || !para.layout_field_values.is_empty()
            || para.layout_only_fill_lines != 0
            || para.hwpx_axis_shift != 0
            || (delete_count == 0 && text.is_empty())
            || !para
                .text
                .chars()
                .take(char_offset)
                .any(|ch| !ch.is_whitespace())
            || char_offset.checked_add(delete_count)? > para.char_offsets.len()
            || text.chars().any(char::is_control)
            || rendered.line_segs != para.line_segs
            || rendered.text != para.text
            || rendered.layout_object_projection
            || rendered.layout_float_band
            || rendered.layout_stored_first_origin.is_some()
            || rendered.layout_rebased_body_axis
            || rendered.source_line_seg_vertical_pos.is_some()
        {
            return None;
        }

        let pages = self.find_pages_for_paragraph(section_idx, para_idx).ok()?;
        let page_start = self.pagination[..section_idx]
            .iter()
            .map(|result| result.pages.len())
            .sum::<usize>();
        let pagination = &self.pagination[section_idx];
        // A header, a note or a new page number belongs to the page of its line, and a letter can move it to the next line.
        if pages.is_empty()
            || (pages.len() > 1 && !para.controls.is_empty())
            || pagination.hidden_empty_paras.contains(&para_idx)
            || pagination.pre_emitted_host_paras.contains(&para_idx)
            || pagination
                .wrap_around_paras
                .iter()
                .any(|wrapped| wrapped.para_index == para_idx)
        {
            return None;
        }
        for page in &pages {
            let content = pagination
                .pages
                .get((*page as usize).checked_sub(page_start)?)?;
            for column in &content.column_contents {
                let mut owns = false;
                for item in &column.items {
                    match item {
                        PageItem::FullParagraph { para_index }
                        | PageItem::PartialParagraph { para_index, .. }
                            if *para_index == para_idx =>
                        {
                            owns = true;
                        }
                        // An object in the line gets its place when the page is drawn.
                        PageItem::Shape {
                            para_index,
                            control_index,
                        } if *para_index == para_idx
                            && para
                                .controls
                                .get(*control_index)
                                .is_some_and(Control::stands_in_the_line) => {}
                        item if item.para_index() == para_idx => return None,
                        _ => {}
                    }
                }
                let layout = column.zone_layout.as_ref().unwrap_or(&content.layout);
                if owns
                    && (column.endnote_flow
                        || column.computed_paragraphs.contains_key(&para_idx)
                        || column.host_compositions.contains_key(&para_idx)
                        || column.wrap_anchors.contains_key(&para_idx)
                        || column.page_band_flow_starts.contains_key(&para_idx)
                        || column.inline_flow_plans.contains_key(&para_idx)
                        || !TypesetEngine::plain_text_edit_keeps_heading_geometry(
                            rendered_paragraphs,
                            para_idx,
                            &column.items,
                            layout.body_area.height,
                            self.dpi,
                        ))
                {
                    return None;
                }
            }
        }
        let following = section.paragraphs[para_idx + 1..]
            .iter()
            .enumerate()
            .find_map(|(offset, p)| {
                p.line_segs
                    .first()
                    .map(|row| (para_idx + 1 + offset, row.vertical_pos))
            });
        let kept = match (pages.as_slice(), para.line_segs.len()) {
            ([page], 1) => self.page_before_edit(*page, section_idx, para_idx),
            _ => None,
        };
        Some(BodyEditPages {
            pages,
            profile: self.effective_layout_profile(),
            lines: para.line_segs.clone(),
            controls: para.controls.len(),
            following,
            kept,
        })
    }

    /// The edited paragraph has its new composed lines, and no line has a new place or size.
    pub(super) fn keep_pages_after_body_edit(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        before: BodyEditPages,
    ) -> Option<FocusedPageTreePatch> {
        self.refresh_render_normalized_body_paragraph_after_edit(section_idx, para_idx);
        self.render_normalization.edited.insert(section_idx);
        self.mark_paragraph_dirty(section_idx, para_idx);
        self.forget_kept_positions(section_idx);
        self.keep_saved_rules_after_text_edit(section_idx, para_idx..=para_idx, false);
        for page in &before.pages {
            self.invalidate_page_tree_cache_page(*page);
        }
        let page = before.single_page()?;
        self.keep_page_after_edit(page, section_idx, para_idx, before.kept?)
    }
}
