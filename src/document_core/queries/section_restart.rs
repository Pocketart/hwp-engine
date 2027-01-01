//! After an edit, the layout of a section takes the pages before the edit and most of the pages
//! after it from the last layout.
//!
//! The layout keeps points at the ends of pages, and what the rules read between two points.
//!
//! - It starts again at the last point before the edit, if no rule before that point read a
//!   paragraph that changed.
//! - It stops at the first point after the edit where its state is the same as the old one, if no
//!   rule after that point read a paragraph or a page that changed. The old pages after the point
//!   move to their new places.
//!
//! The compiler finds each rule that reads a paragraph (`Watched`) or an older page (`Pages`), and
//! each field of the state (`Moved`). A rule reads the measured height of a table only for a table
//! that it has from its paragraph, or that the state names. In all other cases the layout goes on
//! to the end of the section.
use super::section_edits::Change;
use crate::model::control::Control;
use crate::model::page::{ColumnDef, ColumnDirection, PageAreas};
use crate::renderer::pagination::{EndnoteDeferral, PaginationResult};
use crate::renderer::typeset::{
    same_pages, Moved, SectionLayoutCheckpoint, SectionLayoutCursor, SectionLayoutInput,
    SharedCount, SharedLayout, StateNotes, TypesetEngine,
};
use crate::renderer::watched::{Passed, Reads, Watch, SEARCHES};
use crate::storage::Storage;
use std::num::NonZeroUsize;

/// More points use more memory, and fewer points repeat more pages.
const MAX_POINTS: usize = 32;
const FIRST_INTERVAL: usize = 4;

/// What the rules used from one point to the next.
#[derive(Clone, Copy, Debug)]
struct Notes {
    paragraphs: Reads,
    state: StateNotes,
}

impl Notes {
    const NOTHING: Self = Self {
        paragraphs: Reads::NOTHING,
        state: StateNotes::NOTHING,
    };

    fn take(watch: &Watch, cursor: &mut SectionLayoutCursor) -> Self {
        Self {
            paragraphs: watch.take(),
            state: cursor.take_notes(),
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            paragraphs: self.paragraphs.and(other.paragraphs),
            state: self.state.and(other.state),
        }
    }

    /// For notes from after the edit.
    fn follow(&mut self, moved: &Moved) {
        self.paragraphs.follow(moved.end, moved.paragraphs);
        self.state.follow(moved);
    }
}

struct Point {
    at: SectionLayoutCheckpoint,
    /// From the point before this one, or from the start of the section.
    before: Notes,
}

struct SectionPoints {
    points: Vec<Point>,
    /// The state after the last paragraph.
    end: Option<Point>,
    shared: SharedLayout,
    passed: Vec<Passed>,
    interval: usize,
    columns: ColumnDef,
    projected: bool,
    balanced: Option<(usize, f64)>,
}

impl SectionPoints {
    fn new(input: &SectionLayoutInput<'_>, projected: bool) -> Self {
        Self {
            points: Vec::new(),
            end: None,
            shared: SharedLayout::default(),
            passed: input.paragraphs.iter().map(Passed::of).collect(),
            interval: FIRST_INTERVAL,
            columns: input.column_def.clone(),
            projected,
            balanced: None,
        }
    }

    /// What the last point has of `shared`.
    fn count(&self) -> SharedCount {
        (self.points.last()).map_or(SharedCount::default(), |point| point.at.shared())
    }

    /// The last point before the edit, and the layout after the edit.
    fn start_again(
        mut self,
        engine: &TypesetEngine,
        input: &SectionLayoutInput<'_>,
        fresh: &SectionLayoutCursor,
        change: Change,
    ) -> (Self, Option<SectionLayoutCursor>, Option<Rest>) {
        let reads_change = |point: &Point| point.before.paragraphs.last >= change.first;
        let usable = self.points.iter().position(reads_change);
        let (start, resumed) = (self.points[..usable.unwrap_or(self.points.len())].iter())
            .enumerate()
            .rev()
            .filter(|(_, point)| change.same_count || !point.at.has_endnotes())
            .find_map(|(index, point)| {
                let resumed = point.at.restore(engine, fresh, &self.shared)?;
                Some((index + 1, resumed))
            })
            .unzip();
        let after = self.points.split_off(start.unwrap_or(0));
        let common = self.count();
        let shared = self.shared.split_off(common);
        let passed: Vec<_> = input.paragraphs.iter().map(Passed::of).collect();
        let old_passed = std::mem::replace(&mut self.passed, passed);
        // The height of the balanced columns belongs to a page after the edit.
        let same_balance = self.balanced == engine.balanced_page();
        let rest = self.end.take().filter(|_| same_balance).and_then(|end| {
            let (count, old_count) = (input.paragraphs.len(), end.at.next_paragraph());
            let old_end = old_count.checked_sub(count.checked_sub(change.end)?)?;
            let mut points = after;
            points.retain(|point| point.at.next_paragraph() >= old_end);
            points.reverse();
            Some(Rest {
                same_answers: Passed::same_answers(
                    old_passed.get(change.first..old_end)?,
                    self.passed.get(change.first..change.end)?,
                ),
                points,
                end,
                shared,
                common,
                change,
                old_end,
                paragraphs: count as isize - old_count as isize,
            })
        });
        (self, resumed, rest)
    }

    /// Puts the old layout after `point` behind the new pages. The answer is the end of it.
    fn append(
        &mut self,
        mut rest: Rest,
        mut point: Point,
        moved: &Moved,
        engine: &TypesetEngine,
        cursor: &SectionLayoutCursor,
    ) -> Option<SectionLayoutCursor> {
        let mut shared = (rest.shared).split_off(point.at.shared().after(rest.common));
        let mut end = rest.end;
        if !end.at.follow(moved, cursor) || !point.at.follow(moved, cursor) || !shared.follow(moved)
        {
            return None;
        }
        end.before.follow(moved);
        self.shared.append(shared);
        let resumed = end.at.restore(engine, cursor, &self.shared)?;
        self.points.push(point);
        let mut skipped = Notes::NOTHING;
        for mut point in rest.points.into_iter().rev() {
            point.before.follow(moved);
            point.before = point
                .before
                .and(std::mem::replace(&mut skipped, Notes::NOTHING));
            if point.at.follow(moved, cursor) {
                self.points.push(point);
            } else {
                skipped = point.before;
            }
        }
        end.before = end.before.and(skipped);
        self.end = Some(end);
        self.limit();
        Some(resumed)
    }

    /// Takes away each second point if there are too many.
    fn limit(&mut self) {
        while self.points.len() > MAX_POINTS {
            let mut skipped = None;
            let mut index = 0;
            self.points.retain_mut(|point| {
                index += 1;
                if index % 2 == 0 {
                    skipped = Some(point.before);
                    return false;
                }
                if let Some(skipped) = skipped.take() {
                    point.before = point.before.and(skipped);
                }
                true
            });
            if let (Some(skipped), Some(end)) = (skipped, &mut self.end) {
                end.before = end.before.and(skipped);
            }
            self.interval *= 2;
        }
    }
}

/// The last layout after the edit.
struct Rest {
    /// The first point after the edit is the last in the list.
    points: Vec<Point>,
    end: Point,
    /// The two layouts have this in common, and `shared` is the rest of the old one.
    common: SharedCount,
    shared: SharedLayout,
    change: Change,
    /// The end of the change in the old section.
    old_end: usize,
    paragraphs: isize,
    /// The searches that pass the edit with the same answer as before.
    same_answers: [bool; SEARCHES],
}

impl Rest {
    /// The place of the next point in the new section.
    fn next_stop(&self) -> usize {
        self.points.last().map_or(usize::MAX, |point| {
            (point.at.next_paragraph()).saturating_add_signed(self.paragraphs)
        })
    }

    /// Takes the next point from the list. It is the answer if the old layout goes on from it as
    /// the new one does.
    fn take_same_point(
        &mut self,
        engine: &TypesetEngine,
        input: &SectionLayoutInput<'_>,
        cursor: &SectionLayoutCursor,
        new: &SharedLayout,
    ) -> Option<(Point, Moved)> {
        let point = self.points.pop()?;
        let (old_count, new_count) = (point.at.shared(), new.count());
        let moved = Moved {
            first: self.change.first,
            end: self.old_end,
            paragraphs: self.paragraphs,
            common_pages: self.common.pages,
            old: old_count,
            new: new_count,
        };
        let after = (self.points.iter()).fold(self.end.before, |all, point| all.and(point.before));
        let Notes {
            paragraphs,
            state: used,
        } = after;
        let mut searches = paragraphs.searches.iter().zip(self.same_answers);
        // A rule can ask if this is the first page.
        if new_count.pages == 0
            || (engine.balanced_page().is_some() && moved.pages() != 0)
            || paragraphs.first < self.old_end
            || searches.any(|(first, same)| *first < self.old_end && !same)
            || used.changed < old_count.pages
            || used.read < self.common.pages
            || !point.at.goes_on_as(cursor, engine, &moved)
        {
            return None;
        }
        let here = old_count.after(self.common);
        let read = used.read.min(old_count.pages);
        let old_pages = (self.shared.pages).get(read - self.common.pages..here.pages)?;
        let new_pages = new.pages.get(read.checked_add_signed(moved.pages())?..)?;
        let same_sides = moved.pages() % 2 == 0 || !has_mirrored_pages(input);
        let used_from = used.paragraph.min(point.at.next_paragraph());
        (same_sides
            && same_pages(old_pages, new_pages, &moved)
            && SharedLayout::same_paragraphs(
                (&self.shared, here),
                (new, self.common),
                used_from,
                &moved,
            ))
        .then_some((point, moved))
    }
}

/// If the place of the text or the order of the columns is different on each second page.
fn has_mirrored_pages(input: &SectionLayoutInput<'_>) -> bool {
    let left = |page| {
        let areas = PageAreas::from_page_def_for_page(input.page_def, page);
        areas.body_area.left
    };
    let is_mirrored = |columns: &ColumnDef| columns.direction == ColumnDirection::Mirror;
    let mut controls = input.paragraphs.iter().flat_map(|para| &para.controls);
    left(1) != left(2)
        || is_mirrored(input.column_def)
        || controls
            .any(|control| matches!(control, Control::ColumnDef(columns) if is_mirrored(columns)))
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
        storage: &S,
    ) -> Result<PaginationResult, S::Error> {
        let section = input.section_index;
        if self.0.len() <= section {
            self.0.resize_with(section + 1, Kept::default);
        }
        if !std::mem::replace(&mut self.0[section].laid_out, true) {
            return engine.run_layout_input_with_storage(input, notes, storage);
        }
        let (kept, cursor) = self.lay_out_with_points(engine, input, change, projected, storage)?;
        let result = engine.finish_section_layout(cursor, input, notes, storage)?;
        self.0[section].points = Some(kept);
        Ok(result)
    }

    /// The pages of the section are ready, but the next layout can start only at its top.
    pub(crate) fn need_points(&self, section: usize) -> bool {
        (self.0.get(section)).is_some_and(|kept| kept.laid_out && kept.points.is_none())
    }

    /// Makes the points for the next layout. The input is that of the last layout.
    pub(crate) fn prepare<S: Storage>(
        &mut self,
        engine: &TypesetEngine,
        input: &SectionLayoutInput<'_>,
        projected: bool,
        storage: &S,
    ) -> Result<(), S::Error> {
        let (kept, _) = self.lay_out_with_points(engine, input, None, projected, storage)?;
        self.0[input.section_index].points = Some(kept);
        Ok(())
    }

    fn lay_out_with_points<S: Storage>(
        &mut self,
        engine: &TypesetEngine,
        input: &SectionLayoutInput<'_>,
        change: Option<Change>,
        projected: bool,
        storage: &S,
    ) -> Result<(SectionPoints, SectionLayoutCursor), S::Error> {
        let old = (self.0[input.section_index].points.take())
            .filter(|kept| kept.projected == projected && kept.columns == *input.column_def)
            .filter(|_| !engine.balances_bands());
        let mut cursor = engine.begin_section_layout(input, storage)?;
        let (mut kept, resumed, mut rest) = match (old, change) {
            (Some(old), Some(change)) => old.start_again(engine, input, &cursor, change),
            _ => (SectionPoints::new(input, projected), None, None),
        };
        kept.balanced = engine.balanced_page();
        if let Some(resumed) = resumed {
            cursor = resumed;
        }
        let watch = Watch::new(input.paragraphs, input.composed);
        // What the rules did since the last point.
        let mut before = Notes::NOTHING;
        loop {
            cursor.stop_before = rest.as_ref().map_or(usize::MAX, Rest::next_stop);
            let wanted = kept.count().pages.saturating_add(kept.interval);
            let done = engine.advance_section_layout_until(
                &mut cursor,
                input,
                NonZeroUsize::MAX,
                wanted,
                storage,
            )?;
            before = before.and(Notes::take(&watch, &mut cursor));
            // A rule can add something to a page that a point already has.
            while before.state.changed < kept.count().pages {
                before = before.and(
                    kept.points
                        .pop()
                        .map_or(Notes::NOTHING, |point| point.before),
                );
                kept.shared.truncate(kept.count());
            }
            if (rest.as_ref()).is_some_and(|rest| before.state.changed < rest.common.pages) {
                rest = None;
            }
            if done {
                let at = cursor.snapshot(engine, &mut kept.shared);
                kept.end = at.map(|at| Point { at, before });
                break;
            }
            if cursor.next_paragraph() == cursor.stop_before {
                cursor.copy_shared(&mut kept.shared);
                let same = (rest.as_mut())
                    .and_then(|rest| rest.take_same_point(engine, input, &cursor, &kept.shared));
                if let Some((mut point, moved)) = same {
                    point.before = before;
                    let end = (rest.take())
                        .and_then(|rest| kept.append(rest, point, &moved, engine, &cursor));
                    if let Some(end) = end {
                        cursor = end;
                        break;
                    }
                }
                kept.shared.truncate(kept.count());
                continue;
            }
            let Some(at) = cursor.checkpoint(engine, &mut kept.shared) else {
                // The pages can still change. Do the rest without a point.
                engine.advance_section_layout(&mut cursor, input, NonZeroUsize::MAX, storage)?;
                break;
            };
            kept.points.push(Point { at, before });
            before = Notes::NOTHING;
            kept.limit();
        }
        drop(watch);
        Ok((kept, cursor))
    }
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
