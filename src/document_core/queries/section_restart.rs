//! Points in the layout of a section where a layout can start again after an edit.
//!
//! The pages before the edit do not change. But the layout of a paragraph also reads paragraphs
//! after it, so a point is safe only if no paragraph before it can read the edited one.
//!
//! Most rules read a fixed number of paragraphs. The others read on until the saved layout starts a
//! new page. `ends_each_scan` says where all of them stop. If there is no such paragraph between a
//! point and the edit, the point is not used. Without a safe point, the layout starts at the top.
use super::section_edits::Change;
use crate::model::page::ColumnDef;
use crate::model::paragraph::{ColumnBreakType, LineSeg, Paragraph};
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::pagination::{EndnoteDeferral, PageContent, PaginationResult};
use crate::renderer::px_to_hwpunit;
use crate::renderer::typeset::{SectionLayoutCheckpoint, SectionLayoutInput, TypesetEngine};
use crate::storage::Storage;
use std::num::NonZeroUsize;

/// The rules with a limit read 8 paragraphs or fewer, or 32 if they have no saved lines.
const READ_AHEAD: usize = 8;
const READ_AHEAD_WITHOUT_LINES: usize = 32;

/// More points use more memory, and fewer points repeat more pages.
const MAX_POINTS: usize = 32;
const FIRST_INTERVAL: usize = 4;

struct SectionPoints {
    points: Vec<SectionLayoutCheckpoint>,
    pages: Vec<PageContent>,
    interval: usize,
    columns: ColumnDef,
    projected: bool,
}

#[derive(Default)]
struct Kept {
    /// The first layout keeps nothing, so that a document opens as fast as before.
    laid_out: bool,
    points: Option<SectionPoints>,
}

#[derive(Default)]
pub(crate) struct SectionRestarts(Vec<Kept>);

impl SectionRestarts {
    /// For a layout that does not use `lay_out`.
    pub(crate) fn forget(&mut self, section: usize) {
        if let Some(kept) = self.0.get_mut(section) {
            kept.points = None;
        }
    }

    /// Without a known change, the layout starts at the top. The pages are the same in each case.
    /// `projected` says that the paragraphs are the normalized copy.
    pub(crate) fn lay_out<S: Storage>(
        &mut self,
        engine: &TypesetEngine,
        input: &SectionLayoutInput<'_>,
        change: Option<Change>,
        projected: bool,
        notes: EndnoteDeferral<'_>,
        dpi: f64,
        storage: &S,
    ) -> Result<PaginationResult, S::Error> {
        let section = input.section_index;
        if self.0.len() <= section {
            self.0.resize_with(section + 1, Kept::default);
        }
        if !std::mem::replace(&mut self.0[section].laid_out, true) {
            return engine.run_layout_input_with_storage(input, notes, storage);
        }
        let kept = self.0[section].points.take();
        let mut cursor = engine.begin_section_layout(input, storage)?;
        let mut kept = kept
            .filter(|kept| kept.projected == projected && kept.columns == *input.column_def)
            .unwrap_or_else(|| SectionPoints {
                points: Vec::new(),
                pages: Vec::new(),
                interval: FIRST_INTERVAL,
                columns: input.column_def.clone(),
                projected,
            });
        let resumed = change.and_then(|change| {
            let safe = last_safe_start(input, change.first, dpi)?;
            loop {
                let point = kept.points.last()?;
                if point.next_paragraph() <= safe && (change.same_count || !point.has_endnotes()) {
                    if let Some(resumed) = point.restore(engine, &cursor, &kept.pages) {
                        return Some(resumed);
                    }
                }
                kept.points.pop();
            }
        });
        match resumed {
            Some(resumed) => cursor = resumed,
            None => kept.points.clear(),
        }
        let closed = |kept: &SectionPoints| {
            kept.points
                .last()
                .map_or(0, SectionLayoutCheckpoint::closed_page_count)
        };
        kept.pages.truncate(closed(&kept));
        loop {
            let wanted = closed(&kept) + kept.interval;
            if engine.advance_section_layout_until(
                &mut cursor,
                input,
                NonZeroUsize::MAX,
                wanted,
                storage,
            )? {
                break;
            }
            let Some(point) = cursor.checkpoint(engine, &mut kept.pages) else {
                // The pages can still change. Do the rest without a point.
                engine.advance_section_layout(&mut cursor, input, NonZeroUsize::MAX, storage)?;
                break;
            };
            kept.points.push(point);
            if kept.points.len() > MAX_POINTS {
                let mut index = 0;
                kept.points.retain(|_| {
                    index += 1;
                    index % 2 == 1
                });
                kept.interval *= 2;
            }
        }
        let result = engine.finish_section_layout(cursor, input, notes, storage)?;
        self.0[section].points = Some(kept);
        Ok(result)
    }
}

/// No paragraph before this one can read the paragraph `changed`.
fn last_safe_start(input: &SectionLayoutInput<'_>, changed: usize, dpi: f64) -> Option<usize> {
    let paragraphs = input.paragraphs;
    let frame = PageLayoutInfo::from_page_def(input.page_def, input.column_def, dpi);
    let width = px_to_hwpunit(
        frame.column_areas.first().map_or(0.0, |area| area.width),
        dpi,
    );
    let needs_break = input.column_def.column_count > 1
        || paragraphs.iter().any(|paragraph| {
            paragraph.column_type == ColumnBreakType::Column
                || paragraph.controls.iter().any(|control| {
                    matches!(control, crate::model::control::Control::ColumnDef(columns)
                        if columns.column_count > 1)
                })
        });
    (1..changed.min(paragraphs.len()))
        .rev()
        .find(|&index| ends_each_scan(paragraphs, index, changed, width, needs_break))
}

/// The saved layout starts a page with this paragraph, and the paragraph is plain text in lines of
/// the full width. Such a paragraph stops each rule that reads on without a limit:
///
/// - The search for the next saved line, the next text or the next object stops at its text.
/// - The search on the same saved page stops, because its first line is above the lines before it.
/// - The search along a band beside a picture stops, because its lines are not narrow.
/// - The search in a band of columns stops only at a break.
fn ends_each_scan(
    paragraphs: &[Paragraph],
    index: usize,
    changed: usize,
    width: i32,
    needs_break: bool,
) -> bool {
    let paragraph = &paragraphs[index];
    let (Some(first), Some(before)) = (
        paragraph.line_segs.first(),
        paragraphs[index - 1].line_segs.first(),
    ) else {
        return false;
    };
    let saved = first.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0;
    let page = matches!(
        paragraph.column_type,
        ColumnBreakType::Page | ColumnBreakType::Section
    );
    let read_ahead = if saved {
        READ_AHEAD
    } else {
        READ_AHEAD_WITHOUT_LINES
    };
    index + read_ahead < changed
        && (page || (saved && !needs_break))
        && first.vertical_pos < before.vertical_pos
        && paragraph.controls.is_empty()
        && !paragraph.text.trim().is_empty()
        && paragraph
            .line_segs
            .iter()
            .all(|line| line.column_start == 0 && line.segment_width >= width - 200)
}

/// For tests, which compare the kept pages with new ones.
impl crate::document_core::DocumentCore {
    #[doc(hidden)]
    pub fn lay_out_all_sections_again(&mut self) {
        for section in 0..self.document.sections.len() {
            self.mark_section_pagination_dirty(section);
        }
        self.normalize_all_sections_again();
        self.paginate();
    }
}
