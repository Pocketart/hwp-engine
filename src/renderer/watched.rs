//! A list that notes which of its items the layout reads.
//!
//! The layout rules get the paragraphs of a section as `Body`, not as a slice. Thus the compiler
//! finds each rule that reads them, and no rule can read a paragraph in secret. `Watch` gives the
//! first and the last item that the rules read since the last question. `section_restart` uses
//! this: a kept page is good only if no rule that made it read a paragraph that changed.
//!
//! - A read past the last paragraph counts as a read of the place after it.
//! - A function that gets a plain slice from `all` can read each paragraph, and counts so.
//! - A list that is not the watched one, such as the paragraphs of a cell, notes nothing.
use super::composer::ComposedParagraph;
use crate::model::control::Control;
use crate::model::page::ColumnDef;
use crate::model::paragraph::{LineSeg, Paragraph};
use std::cell::Cell;
use std::ops::{Index, Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};
use std::thread::LocalKey;

pub(crate) type Body = Watched<Paragraph>;
pub(crate) type ComposedBody = Watched<ComposedParagraph>;

#[repr(transparent)]
pub(crate) struct Watched<T>([T]);

/// Addresses in the watched list, so that a part of the list notes the same places.
pub(crate) struct Notes {
    start: Cell<usize>,
    end: Cell<usize>,
    low: Cell<usize>,
    high: Cell<usize>,
    /// How far back each `Search` came.
    searches: [Cell<usize>; SEARCHES],
}

impl Notes {
    const fn new() -> Self {
        Self {
            start: Cell::new(0),
            end: Cell::new(0),
            low: Cell::new(usize::MAX),
            high: Cell::new(0),
            searches: [const { Cell::new(usize::MAX) }; SEARCHES],
        }
    }

    #[inline]
    fn note(&self, address: usize) {
        if address >= self.start.get() && address <= self.end.get() {
            if address < self.low.get() {
                self.low.set(address);
            }
            if address > self.high.get() {
                self.high.set(address);
            }
        }
    }
}

pub(crate) trait Noted: Sized + 'static {
    fn notes() -> &'static LocalKey<Notes>;
}

thread_local! {
    static PARAGRAPHS: Notes = const { Notes::new() };
    static COMPOSED: Notes = const { Notes::new() };
}

impl Noted for Paragraph {
    fn notes() -> &'static LocalKey<Notes> {
        &PARAGRAPHS
    }
}

impl Noted for ComposedParagraph {
    fn notes() -> &'static LocalKey<Notes> {
        &COMPOSED
    }
}

/// The places that the rules read: the first one, and the last one. The last one can be the place
/// after the last paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reads {
    pub first: usize,
    pub last: usize,
    /// The first place that each `Search` passed.
    pub searches: [usize; SEARCHES],
}

impl Reads {
    pub(crate) const NOTHING: Self = Self {
        first: usize::MAX,
        last: 0,
        searches: [usize::MAX; SEARCHES],
    };

    /// Moves the places from `end` on. A search can also come to a place before it.
    pub(crate) fn follow(&mut self, end: usize, by: isize) {
        let places = [&mut self.first, &mut self.last];
        for place in places.into_iter().chain(&mut self.searches) {
            if *place >= end && *place != usize::MAX {
                *place = place.saturating_add_signed(by);
            }
        }
    }

    pub(crate) fn and(self, other: Self) -> Self {
        let min = |search: usize| self.searches[search].min(other.searches[search]);
        Self {
            first: self.first.min(other.first),
            last: self.last.max(other.last),
            searches: std::array::from_fn(min),
        }
    }
}

/// While this lives, the thread notes the reads of these two lists.
pub(crate) struct Watch;

impl Watch {
    pub(crate) fn new(paragraphs: &[Paragraph], composed: &[ComposedParagraph]) -> Self {
        fn set<T: Noted>(list: &[T]) {
            T::notes().with(|notes| {
                let range = list.as_ptr_range();
                // An empty list has no address of its own.
                let range = if list.is_empty() {
                    (0, 0)
                } else {
                    (range.start as usize, range.end as usize)
                };
                notes.start.set(range.0);
                notes.end.set(range.1);
                notes.low.set(usize::MAX);
                notes.high.set(0);
                notes
                    .searches
                    .iter()
                    .for_each(|search| search.set(usize::MAX));
            });
        }
        set(paragraphs);
        set(composed);
        Self
    }

    /// The reads since the last call.
    pub(crate) fn take(&self) -> Reads {
        fn take<T: Noted>() -> Reads {
            T::notes().with(|notes| {
                let place = |note: &Cell<usize>, nothing: usize| match note.replace(nothing) {
                    address if address == nothing => nothing,
                    address => (address - notes.start.get()) / size_of::<T>(),
                };
                Reads {
                    first: place(&notes.low, usize::MAX),
                    last: place(&notes.high, 0),
                    searches: notes
                        .searches
                        .each_ref()
                        .map(|note| place(note, usize::MAX)),
                }
            })
        }
        take::<Paragraph>().and(take::<ComposedParagraph>())
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        for notes in [Paragraph::notes(), ComposedParagraph::notes()] {
            notes.with(|notes| {
                notes.start.set(0);
                notes.end.set(0);
            });
        }
    }
}

#[inline]
fn note<T: Noted>(address: usize) {
    T::notes().with(|notes| notes.note(address));
}

impl<T: Noted> Watched<T> {
    #[inline]
    pub(crate) fn new(list: &[T]) -> &Self {
        // SAFETY: `Watched` is `repr(transparent)` over `[T]`, so both have the same layout, and
        // the new reference has the lifetime of the old one.
        unsafe { &*(std::ptr::from_ref(list) as *const Self) }
    }

    /// The reader can read each item, so all of them count as read.
    pub(crate) fn all(&self) -> &[T] {
        let range = self.0.as_ptr_range();
        note::<T>(range.start as usize);
        note::<T>(range.end as usize);
        &self.0
    }

    /// The count changes with each new paragraph. To know if there is a next paragraph, use `has`.
    pub(crate) fn len(&self) -> usize {
        note::<T>(self.0.as_ptr_range().end as usize);
        self.0.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.first().is_none()
    }

    pub(crate) fn has(&self, index: usize) -> bool {
        self.get(index).is_some()
    }

    /// The count, or `limit` if there are more. The answer does not depend on the paragraphs after.
    pub(crate) fn count_to(&self, limit: usize) -> usize {
        if limit > 0 && self.has(limit - 1) {
            limit
        } else {
            self.0.len().min(limit)
        }
    }

    #[inline]
    pub(crate) fn get<P: Place<T>>(&self, place: P) -> Option<&P::Output> {
        place.read(self)
    }

    pub(crate) fn first(&self) -> Option<&T> {
        self.get(0)
    }

    pub(crate) fn last(&self) -> Option<&T> {
        note::<T>(self.0.as_ptr_range().end as usize);
        let last = self.0.last();
        if let Some(last) = last {
            note::<T>(std::ptr::from_ref(last) as usize);
        }
        last
    }

    #[inline]
    pub(crate) fn iter(&self) -> Iter<'_, T> {
        Iter(self.0.iter())
    }

    /// Notes a part that is missing: its end is after the last item.
    fn part<'a>(&self, part: Option<&'a [T]>) -> Option<&'a Self> {
        if part.is_none() {
            note::<T>(self.0.as_ptr_range().end as usize);
        }
        part.map(Self::new)
    }
}

/// A search that can go back to the start of the section. It notes how far it came, but not as a
/// read: its answer depends only on `Passed` for the paragraphs that it passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Search {
    /// For a paragraph with lines.
    Lines,
    /// For a paragraph with a line of the saved layout.
    SavedLines,
    /// For a definition of columns.
    Columns,
}

pub(crate) const SEARCHES: usize = 3;

/// What a search sees of a paragraph. `section_restart` keeps this for all paragraphs, to know if a
/// search that passes the edit has the same answer as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Passed {
    /// The searches that end at this paragraph.
    ends: [bool; SEARCHES],
    shows_text: bool,
}

impl Passed {
    pub(crate) fn of(paragraph: &Paragraph) -> Self {
        let mut ends = [false; SEARCHES];
        for search in [Search::Lines, Search::SavedLines, Search::Columns] {
            ends[search as usize] = search.ends_at(paragraph);
        }
        Self {
            ends,
            shows_text: super::typeset::para_has_visible_text(paragraph),
        }
    }

    /// For each search, if it passes the new paragraphs with the same answer as the old ones.
    pub(crate) fn same_answers(old: &[Self], new: &[Self]) -> [bool; SEARCHES] {
        let shows_text = |part: &[Self]| part.iter().any(|passed| passed.shows_text);
        std::array::from_fn(|search| {
            old.iter().chain(new).all(|passed| !passed.ends[search])
                && (search != Search::Lines as usize || shows_text(old) == shows_text(new))
        })
    }
}

fn columns_of(paragraph: &Paragraph) -> Option<&ColumnDef> {
    (paragraph.controls.iter()).find_map(|control| match control {
        Control::ColumnDef(columns) => Some(columns),
        _ => None,
    })
}

impl Search {
    fn ends_at(self, paragraph: &Paragraph) -> bool {
        match self {
            Self::Lines => !paragraph.line_segs.is_empty(),
            Self::SavedLines => (paragraph.line_segs.iter())
                .any(|line| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0),
            Self::Columns => columns_of(paragraph).is_some(),
        }
    }
}

impl Watched<Paragraph> {
    /// The last paragraph before `end` where the search ends.
    fn end_of(&self, search: Search, end: usize) -> Option<usize> {
        let before = &self.0[..end.min(self.0.len())];
        let found = (before.iter()).rposition(|paragraph| search.ends_at(paragraph));
        let passed = &before[found.unwrap_or(0)..];
        if let (Some(first), Some(last)) = (passed.first(), passed.last()) {
            Paragraph::notes().with(|notes| {
                let [first, last] = [first, last].map(|item| std::ptr::from_ref(item) as usize);
                if first >= notes.start.get() && last < notes.end.get() {
                    let place = &notes.searches[search as usize];
                    place.set(place.get().min(first));
                    notes.high.set(notes.high.get().max(last));
                }
            });
        }
        found
    }

    /// The last paragraph before `end` that has lines, and if a paragraph after it shows text.
    pub(crate) fn last_with_lines(&self, end: usize) -> Option<(usize, &Paragraph, bool)> {
        let index = self.end_of(Search::Lines, end)?;
        let mut passed = self.0[index + 1..end].iter();
        let shows_text = passed.any(super::typeset::para_has_visible_text);
        Some((index, &self.0[index], shows_text))
    }

    /// The last paragraph before `end` that has a line of the saved layout.
    pub(crate) fn last_with_saved_lines(&self, end: usize) -> Option<&Paragraph> {
        Some(&self.0[self.end_of(Search::SavedLines, end)?])
    }

    /// The last definition of columns before `end`.
    pub(crate) fn last_columns(&self, end: usize) -> Option<&ColumnDef> {
        columns_of(&self.0[self.end_of(Search::Columns, end)?])
    }
}

/// An index or a range.
pub(crate) trait Place<T: Noted> {
    type Output: ?Sized;
    fn read(self, list: &Watched<T>) -> Option<&Self::Output>;
}

impl<T: Noted> Place<T> for usize {
    type Output = T;
    #[inline]
    fn read(self, list: &Watched<T>) -> Option<&T> {
        let item = list.0.get(self);
        note::<T>(match item {
            Some(item) => std::ptr::from_ref(item) as usize,
            None => list.0.as_ptr_range().end as usize,
        });
        item
    }
}

macro_rules! ranges {
    ($($range:ty),+) => { $(
        impl<T: Noted> Place<T> for $range {
            type Output = Watched<T>;
            #[inline]
            fn read(self, list: &Watched<T>) -> Option<&Watched<T>> {
                list.part(list.0.get(self))
            }
        }
    )+ };
}

ranges!(
    Range<usize>,
    RangeFrom<usize>,
    RangeTo<usize>,
    RangeInclusive<usize>,
    RangeToInclusive<usize>
);

impl<T: Noted, P: Place<T>> Index<P> for Watched<T> {
    type Output = P::Output;
    #[inline]
    fn index(&self, place: P) -> &P::Output {
        place.read(self).expect("a place in the list")
    }
}

/// Notes an item when it gives it, so a search that stops early notes only what it saw.
pub(crate) struct Iter<'a, T>(std::slice::Iter<'a, T>);

impl<T> Clone for Iter<'_, T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<'a, T: Noted> Iter<'a, T> {
    #[inline]
    fn seen(&self, item: Option<&'a T>) -> Option<&'a T> {
        note::<T>(match item {
            Some(item) => std::ptr::from_ref(item) as usize,
            // The search came to the end of its part.
            None => self.0.as_slice().as_ptr_range().end as usize,
        });
        item
    }
}

impl<'a, T: Noted> Iterator for Iter<'a, T> {
    type Item = &'a T;
    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        let item = self.0.next();
        self.seen(item)
    }
    #[inline]
    fn nth(&mut self, count: usize) -> Option<&'a T> {
        let item = self.0.nth(count);
        self.seen(item)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<'a, T: Noted> DoubleEndedIterator for Iter<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a T> {
        // Without an item, the search came to the start of its part. Nothing can come before it.
        let item = self.0.next_back();
        item.and_then(|item| self.seen(Some(item)))
    }
    #[inline]
    fn nth_back(&mut self, count: usize) -> Option<&'a T> {
        let item = self.0.nth_back(count);
        item.and_then(|item| self.seen(Some(item)))
    }
}

impl<T: Noted> ExactSizeIterator for Iter<'_, T> {}

impl<'a, T: Noted> IntoIterator for &'a Watched<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(read: impl FnOnce(&Body)) -> Option<(usize, usize)> {
        let paragraphs = vec![Paragraph::default(); 10];
        let composed = Vec::new();
        let watch = Watch::new(&paragraphs, &composed);
        read(Body::new(&paragraphs));
        let reads = watch.take();
        assert_eq!(watch.take(), Reads::NOTHING, "each question starts again");
        (reads != Reads::NOTHING).then_some((reads.first, reads.last))
    }

    #[test]
    fn a_read_notes_its_place() {
        assert_eq!(reads(|_| ()), None);
        assert_eq!(reads(|body| assert!(body.get(3).is_some())), Some((3, 3)));
        let two = |body: &Body| (body[2].text.len(), body[5].text.len());
        assert_eq!(reads(|body| assert_eq!(two(body), (0, 0))), Some((2, 5)));
        assert_eq!(reads(|body| assert!(!body.has(12))), Some((10, 10)));
        assert_eq!(reads(|body| assert_eq!(body.len(), 10)), Some((10, 10)));
        assert_eq!(
            reads(|body| assert_eq!(body.all().len(), 10)),
            Some((0, 10))
        );
    }

    #[test]
    fn a_search_notes_only_what_it_saw() {
        let after = |body: &Body, count| body[4..].iter().take(count).count();
        assert_eq!(reads(|body| assert_eq!(after(body, 2), 2)), Some((4, 5)));
        assert_eq!(reads(|body| assert_eq!(after(body, 9), 6)), Some((4, 10)));
        let before = |body: &Body| body[..4].iter().rev().nth(1).is_some();
        assert_eq!(reads(|body| assert!(before(body))), Some((2, 2)));
        let skipped = |body: &Body| body.iter().enumerate().skip(6).map(|(at, _)| at).next();
        assert_eq!(
            reads(|body| assert_eq!(skipped(body), Some(6))),
            Some((6, 6))
        );
        assert_eq!(
            reads(|body| assert!(body.get(8..12).is_none())),
            Some((10, 10))
        );
    }

    #[test]
    fn another_list_notes_nothing() {
        let cell = vec![Paragraph::default(); 3];
        assert_eq!(reads(|_| assert!(Body::new(&cell).first().is_some())), None);
    }
}
