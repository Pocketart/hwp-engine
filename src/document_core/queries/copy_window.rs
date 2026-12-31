//! The normalized copy of a section after an edit: only a window around the edit is made again.
//!
//! The steps of `compute_render_normalized_range_with_storage`, what they read and what they change:
//!
//! | Step | Reads | Changes |
//! | --- | --- | --- |
//! | `paper_relative_tables` | the paragraph before | its paragraph, and lines and breaks after it |
//! | `cached_frame_owner` | its paragraph | its paragraph |
//! | `stored_equation_ladder` | the full section | the full section |
//! | `math_table`, `math_textbox` | its paragraph | its paragraph, and later lines of the frame |
//! | `stored_text_metrics` | its paragraph | its paragraph |
//! | `stored_word_tail` | its paragraph and the columns before it | its paragraph, and later lines of the frame |
//! | widthless rows | the full section | its paragraph |
//! | `pushed_square_host` | the paragraph before | its paragraph |
//! | inline frames | its paragraph | its paragraph, and later lines of the frame |
//! | `stored_band_crossing_line` | the paragraph after | its paragraph, and later lines of the frame |
//! | stacks of pictures | its paragraph | its paragraph |
//! | `long_nested_tables` | its paragraph | its paragraph |
//! | cell grid | the full section | the full section |
//! | composition | whether one paragraph of the section has a new geometry | its paragraph |
//!
//! A frame is a part of the section in which the saved lines go down. No step moves lines past the
//! end of a frame, and a step moves lines only after a paragraph that it changed. Thus the window
//! can start and end at the start of a frame. It can also do this where no step changed the height of
//! an earlier paragraph of the frame. It has one paragraph more on each side for the steps that
//! read a neighbour.
//!
//! The full section is done again if a step that reads or changes the full section has an effect, if
//! an answer for the full section can be a different one, or if nobody knows the place of the edit.
//!
//! The paragraphs outside of the window stay where they are. Nothing copies them, so they need no
//! `Arc` of their own.
use super::section_edits::fingerprint;
use crate::document_core::{DocumentCore, RenderNormalizedSection};
use crate::model::control::Control;
use crate::model::document::Section;
use crate::model::page::ColumnDef;
use crate::model::paragraph::Paragraph;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::same::Same;
use crate::renderer::composer::ComposedParagraph;
use std::ops::Range;
use std::sync::Arc;

/// What the steps read outside of the paragraphs. A different value changes the full section.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CopyRules {
    pub section: LayoutCompatibilityProfile,
    pub document: LayoutCompatibilityProfile,
    pub owns_line_cache: bool,
}

#[derive(Clone, Copy, Default)]
struct ParagraphFacts {
    /// In the input of each step, the first line is above the last line of the paragraph before.
    starts_frame: bool,
    /// This paragraph alone is a reason for the copy.
    needs_copy: bool,
    /// A step can move the lines after this paragraph, up to the end of the frame.
    moves_lines: bool,
    /// This paragraph alone makes the geometry of the section new.
    new_geometry: bool,
}

/// What the last run of the steps found, for one section.
pub(crate) struct CopyFacts {
    rules: CopyRules,
    unplaced_rows: bool,
    new_geometry: bool,
    /// The next edit can use a window.
    complete: bool,
    paragraphs: Vec<ParagraphFacts>,
    fingerprints: Vec<u64>,
}

impl CopyFacts {
    /// `inputs` are the paragraphs before each step that moves lines.
    pub(crate) fn new(
        rules: CopyRules,
        unplaced_rows: bool,
        new_geometry: bool,
        complete: bool,
        inputs: &[&[Paragraph]],
    ) -> Self {
        let count = inputs.first().map_or(0, |input| input.len());
        let paragraphs = (0..count)
            .map(|index| ParagraphFacts {
                starts_frame: index > 0
                    && inputs.iter().all(|input| {
                        let (before, here) = (&input[index - 1], &input[index]);
                        (before.line_segs.last().zip(here.line_segs.first()))
                            .is_some_and(|(last, first)| first.vertical_pos < last.vertical_pos)
                    }),
                ..ParagraphFacts::default()
            })
            .collect();
        Self {
            rules,
            unplaced_rows,
            new_geometry,
            complete,
            paragraphs,
            fingerprints: Vec::new(),
        }
    }

    pub(crate) fn needs_copy(&mut self, paragraphs: impl IntoIterator<Item = usize>) {
        for index in paragraphs {
            self.paragraphs[index].needs_copy = true;
        }
    }

    /// The same, for the steps that then move the later lines of the frame.
    pub(crate) fn moves_lines(&mut self, paragraphs: impl IntoIterator<Item = usize>) {
        for index in paragraphs {
            self.paragraphs[index].needs_copy = true;
            self.paragraphs[index].moves_lines = true;
        }
    }

    /// For each paragraph: no step moves its lines because of a paragraph before it.
    fn starts_unmoved(&self) -> impl Iterator<Item = bool> + '_ {
        let mut moved = false;
        self.paragraphs.iter().map(move |facts| {
            moved &= !facts.starts_frame;
            let unmoved = !moved;
            moved |= facts.moves_lines;
            unmoved
        })
    }

    /// Call this for each step that can make a new geometry, if it changed something.
    pub(crate) fn new_geometry(&mut self, before: &[Paragraph], after: &[Paragraph]) {
        for (facts, (before, after)) in self.paragraphs.iter_mut().zip(before.iter().zip(after)) {
            if before.line_segs != after.line_segs {
                facts.new_geometry = true;
                facts.needs_copy = true;
                facts.moves_lines = true;
            }
        }
    }

    /// `source` are the paragraphs of the full section.
    pub(crate) fn of(mut self, source: &[Paragraph]) -> Option<Self> {
        if !self.complete {
            return None;
        }
        self.fingerprints = source.iter().map(fingerprint).collect();
        Some(self)
    }

    /// The copy has the source of this paragraph, and no step saw it.
    pub(crate) fn not_normalized(&mut self, paragraph: usize) {
        if let Some(print) = self.fingerprints.get_mut(paragraph) {
            *print = 0;
        }
        if let Some(facts) = self.paragraphs.get_mut(paragraph) {
            // The later lines of the copy are still where the last run of the steps put them.
            *facts = ParagraphFacts {
                moves_lines: facts.moves_lines,
                ..ParagraphFacts::default()
            };
        }
    }
}

pub(crate) struct CopyWindow {
    /// The steps get these paragraphs of the section.
    pub given: Range<usize>,
    /// Their results replace these paragraphs. The others are neighbours.
    kept: Range<usize>,
    /// The place of `kept` in the old copy.
    old: Range<usize>,
    /// The paragraphs of the source that are different.
    edited: Range<usize>,
    /// Columns at the start of `given`.
    pub columns: ColumnDef,
    /// A paragraph outside of the window needs the copy.
    needs_copy: bool,
    /// The geometry of the section was new, and a paragraph outside of the window makes it new.
    geometry: (bool, bool),
    unplaced_rows: bool,
    pub has_copy: bool,
}

impl CopyWindow {
    /// `None` says that the steps must have the full section.
    pub(crate) fn around_edit(
        facts: &CopyFacts,
        rules: CopyRules,
        section: &Section,
        initial_columns: impl FnOnce(&[Paragraph]) -> ColumnDef,
        dirty: Option<&[bool]>,
        copy: Option<&mut RenderNormalizedSection>,
    ) -> Option<Self> {
        let paragraphs = section.paragraphs.as_slice();
        let (count, old_count) = (paragraphs.len(), facts.paragraphs.len());
        let dirty = dirty.filter(|dirty| dirty.len() == count)?;
        if facts.rules != rules
            || facts.fingerprints.len() != old_count
            || section.section_def.cell_grid().is_some()
        {
            return None;
        }
        let has_copy = copy.is_some();
        if let Some(copy) = copy {
            // Someone else still reads the old copy, so its paragraphs must stay.
            if Arc::get_mut(&mut copy.paragraphs)?.len() != old_count
                || Arc::get_mut(&mut copy.composed)?.len() != old_count
            {
                return None;
            }
        }
        let common = count.min(old_count);
        let same = |new: usize, old: usize| {
            !dirty[new] && facts.fingerprints[old] == fingerprint(&paragraphs[new])
        };
        let first = (0..common).position(|index| !same(index, index));
        let first = first.unwrap_or(common);
        let after = (0..common - first)
            .position(|index| !same(count - 1 - index, old_count - 1 - index))
            .unwrap_or(common - first);
        let (end, old_end) = (count - after, old_count - after);

        // The paragraph before the edit reads the first line of the edited one, and the paragraph
        // after it reads the last line.
        let (mut start, mut old_stop) = (0, old_count);
        for (index, unmoved) in facts.starts_unmoved().enumerate() {
            if unmoved && index < first {
                start = index;
            }
            if unmoved && index > old_end {
                old_stop = index;
                break;
            }
        }
        let stop = old_stop - old_end + end;
        if start == 0 && stop == count {
            return None;
        }
        let given = start.saturating_sub(1)..(stop + 1).min(count);
        let last_columns = |paragraph: &Paragraph| {
            paragraph
                .controls
                .iter()
                .rev()
                .find_map(|control| match control {
                    Control::ColumnDef(columns) => Some(columns.clone()),
                    _ => None,
                })
        };
        let columns = paragraphs[..given.start]
            .iter()
            .rev()
            .find_map(last_columns);
        let outside = |wanted: fn(&ParagraphFacts) -> bool| {
            facts.paragraphs[..start].iter().any(wanted)
                || facts.paragraphs[old_stop..].iter().any(wanted)
        };
        Some(Self {
            given,
            kept: start..stop,
            old: start..old_stop,
            edited: first..end,
            columns: columns.unwrap_or_else(|| initial_columns(paragraphs)),
            needs_copy: outside(|facts| facts.needs_copy),
            geometry: (facts.new_geometry, outside(|facts| facts.new_geometry)),
            unplaced_rows: facts.unplaced_rows,
            has_copy,
        })
    }

    /// The paragraphs that are different for the layout, and how many more there are than before.
    /// The steps can also change paragraphs of the copy near the edited one.
    pub(crate) fn change(&self) -> (Range<usize>, isize) {
        let more = self.kept.len() as isize - self.old.len() as isize;
        match self.has_copy {
            true => (self.kept.clone(), more),
            false => (self.edited.clone(), more),
        }
    }

    /// The answer for the full section, if the window has this answer. `None`: not known.
    pub(crate) fn new_geometry(&self, in_window: bool) -> Option<bool> {
        match self.geometry {
            (true, outside) => (outside || in_window).then_some(true),
            (false, _) => (!in_window).then_some(false),
        }
    }

    /// The section still has a copy, or it still has none, and no step moves lines into the window
    /// or out of it.
    pub(crate) fn holds(&self, facts: &CopyFacts, in_window: bool) -> bool {
        let lead = self.kept.start - self.given.start;
        let end = self.kept.end - self.given.start;
        self.has_copy == (in_window || self.needs_copy)
            && facts.unplaced_rows == self.unplaced_rows
            && (facts.starts_unmoved().enumerate())
                .all(|(index, unmoved)| unmoved || (index != lead && index != end))
    }

    /// Puts the results of the window into the kept copy.
    pub(crate) fn replace(
        &self,
        copy: &mut RenderNormalizedSection,
        paragraphs: Vec<Paragraph>,
        composed: Vec<ComposedParagraph>,
    ) {
        fn put<T: Clone>(window: &CopyWindow, all: &mut Arc<Vec<T>>, new: Vec<T>) {
            Arc::make_mut(all).splice(window.old.clone(), window.own(new));
        }
        put(self, &mut copy.paragraphs, paragraphs);
        put(self, &mut copy.composed, composed);
    }

    pub(crate) fn replace_facts(&self, all: &mut CopyFacts, new: CopyFacts, source: &[Paragraph]) {
        all.new_geometry = new.new_geometry;
        (all.paragraphs).splice(self.old.clone(), self.own(new.paragraphs));
        let prints = source[self.kept.clone()].iter().map(fingerprint);
        all.fingerprints.splice(self.old.clone(), prints);
    }

    /// The results without those of the neighbours.
    fn own<T>(&self, results: Vec<T>) -> impl Iterator<Item = T> {
        (results.into_iter())
            .skip(self.kept.start - self.given.start)
            .take(self.kept.len())
    }
}

/// An edit in one paragraph can add or remove the copy of its section. The tables of other
/// paragraphs then have other lines, and the next layout must measure them. `before` and `after`
/// are the paragraphs that the layouts read.
pub(crate) fn mark_other_tables(
    dirty: &mut Option<Vec<bool>>,
    before: &[Paragraph],
    after: &[Paragraph],
) {
    for (index, (dirty, paragraph)) in dirty.iter_mut().flatten().zip(after).enumerate() {
        let has_table = |control: &Control| matches!(control, Control::Table(_));
        if *dirty || !paragraph.controls.iter().any(has_table) {
            continue;
        }
        // An edit can also add or remove paragraphs before this one.
        let from_end = (index + before.len()).checked_sub(after.len());
        let same = |place: usize| {
            let before = before.get(place);
            before.is_some_and(|before| before.controls.same(&paragraph.controls))
        };
        *dirty = !same(index) && !from_end.is_some_and(same);
    }
}

impl DocumentCore {
    /// An edit can change the number of a later paragraph, also in a table and in a later section.
    /// The kept copy of such a paragraph has the old number.
    pub(crate) fn normalize_new_markers(&mut self, changed: &[(usize, usize)]) {
        let state = &mut self.render_normalization;
        let mut last = None;
        for &(section, paragraph) in changed {
            let count = self.document.sections[section].paragraphs.len();
            state.edits.known(section).no_copy = None;
            if let Some(facts) = &mut state.edits.known(section).copy {
                // The facts can still have the places from before a Return or a join.
                let old = (paragraph + facts.paragraphs.len()).saturating_sub(count);
                for index in old.min(paragraph)..=old.max(paragraph) {
                    facts.not_normalized(index);
                }
            }
            let has_copy = state.sections.get(section).is_some_and(Option::is_some);
            if last.replace(section) != Some(section) && has_copy {
                if let Some(revision) = state.section_revisions.get_mut(section) {
                    *revision = revision.wrapping_add(1);
                }
            }
        }
    }
}

/// For tests, which compare the kept copy with a new one.
impl DocumentCore {
    /// One number for each paragraph of the copy, or `None` for a section without a copy.
    #[doc(hidden)]
    pub fn normalized_copies(&self) -> Vec<Option<Vec<u64>>> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let number = |value: &dyn std::fmt::Debug| {
            let mut hasher = DefaultHasher::new();
            format!("{value:?}").hash(&mut hasher);
            hasher.finish()
        };
        (self.render_normalization.sections.iter())
            .map(|copy| {
                copy.as_ref().map(|copy| {
                    (copy.paragraphs.iter().zip(copy.composed.iter()))
                        .map(|(paragraph, composed)| {
                            // `Debug` does not show the number of a paragraph.
                            let mut markers = Vec::new();
                            crate::renderer::layout::numbering_flow::walk(
                                paragraph,
                                &mut |inner| {
                                    markers.push(inner.numbering_marker.text().map(String::from))
                                },
                            );
                            number(&(markers, paragraph, composed))
                        })
                        .collect()
                })
            })
            .collect()
    }

    /// Makes the copies of all sections again, each from the full section.
    #[doc(hidden)]
    pub fn normalize_all_sections_again(&mut self) {
        self.render_normalization.sections.fill_with(|| None);
        for section in 0..self.document.sections.len() {
            self.render_normalization.edits.forget(section);
        }
        self.compute_render_normalized();
    }
}
