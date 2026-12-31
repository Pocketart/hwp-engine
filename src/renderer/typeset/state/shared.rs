//! The two lists of the state that grow with the section: the ends of the paragraph fragments that
//! the layout placed, and the empty paragraphs that it hides.
//!
//! A rule asks only for a paragraph near the current page. So each list notes the first paragraph
//! that a rule asks for, and `section_restart` compares the lists only from there on. Its points
//! share one copy of the lists, as they share the pages.
use super::moved::Moved;
use super::paragraph_fragment::ParagraphFragmentBounds;
use crate::model::same::Same;
use crate::renderer::pagination::{Hidden, PageContent};
use crate::storage::Storage;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// A paragraph and the line after the fragment.
type Place = (usize, usize);
type Fragment = (Place, ParagraphFragmentBounds);

#[derive(Clone)]
pub(in crate::renderer::typeset) struct Fragments {
    newest: HashMap<Place, ParagraphFragmentBounds>,
    /// In the order of the layout. A place can be here more than once.
    all: Vec<Fragment>,
    /// The first paragraph of which a rule read or wrote a fragment.
    touched: Cell<usize>,
}

impl Default for Fragments {
    fn default() -> Self {
        Self::from(&[][..])
    }
}

impl From<&[Fragment]> for Fragments {
    fn from(all: &[Fragment]) -> Self {
        Self {
            newest: all.iter().copied().collect(),
            all: all.to_vec(),
            touched: Cell::new(usize::MAX),
        }
    }
}

impl Fragments {
    fn touch(&self, paragraph: usize) {
        self.touched.set(self.touched.get().min(paragraph));
    }

    pub(in crate::renderer::typeset) fn get(
        &self,
        place: &Place,
    ) -> Option<&ParagraphFragmentBounds> {
        self.touch(place.0);
        self.newest.get(place)
    }

    /// The fragments of these paragraphs, in no order.
    pub(in crate::renderer::typeset) fn of<'a>(
        &'a self,
        paragraphs: impl Iterator<Item = usize> + Clone + 'a,
    ) -> impl Iterator<Item = &'a ParagraphFragmentBounds> + 'a {
        paragraphs
            .clone()
            .for_each(|paragraph| self.touch(paragraph));
        (self.newest.iter())
            .filter(move |((index, _), _)| paragraphs.clone().any(|paragraph| paragraph == *index))
            .map(|(_, bounds)| bounds)
    }

    pub(super) fn insert<S: Storage>(
        &mut self,
        place: Place,
        bounds: ParagraphFragmentBounds,
        storage: &S,
    ) -> Result<(), S::Error> {
        self.touch(place.0);
        storage.insert_map(&mut self.newest, place, bounds)?;
        storage.push(&mut self.all, (place, bounds))
    }

    pub(super) fn take_touched(&self) -> usize {
        self.touched.replace(usize::MAX)
    }
}

/// The empty paragraphs that the layout hides. This is a list of the same kind.
#[derive(Clone)]
pub(in crate::renderer::typeset) struct HiddenParagraphs {
    all: Vec<usize>,
    known: HashSet<usize>,
    touched: Cell<usize>,
}

impl Default for HiddenParagraphs {
    fn default() -> Self {
        Self::from(&[][..])
    }
}

impl From<&[usize]> for HiddenParagraphs {
    fn from(all: &[usize]) -> Self {
        Self {
            all: all.to_vec(),
            known: all.iter().copied().collect(),
            touched: Cell::new(usize::MAX),
        }
    }
}

impl HiddenParagraphs {
    fn touch(&self, paragraph: usize) {
        self.touched.set(self.touched.get().min(paragraph));
    }

    pub(in crate::renderer::typeset) fn contains(&self, paragraph: &usize) -> bool {
        self.touch(*paragraph);
        self.known.contains(paragraph)
    }

    pub(super) fn insert<S: Storage>(
        &mut self,
        paragraph: usize,
        storage: &S,
    ) -> Result<(), S::Error> {
        self.touch(paragraph);
        if storage.insert_set(&mut self.known, paragraph)? {
            storage.push(&mut self.all, paragraph)?;
        }
        Ok(())
    }

    pub(super) fn take_touched(&self) -> usize {
        self.touched.replace(usize::MAX)
    }

    /// For the result of the layout.
    pub(in crate::renderer::typeset) fn into_set(self) -> HashSet<usize> {
        self.known
    }

    pub(in crate::renderer::typeset) fn set(&self) -> &HashSet<usize> {
        &self.known
    }
}

impl Hidden for HiddenParagraphs {
    fn hides(&self, paragraph: usize) -> bool {
        self.contains(&paragraph)
    }
}

/// What the kept points of a section have in common: the closed pages, the fragments and the
/// hidden paragraphs.
#[derive(Default)]
pub(crate) struct SharedLayout {
    pub(crate) pages: Vec<PageContent>,
    fragments: Vec<Fragment>,
    hidden: Vec<usize>,
}

/// How much of a `SharedLayout` a point has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SharedCount {
    pub(crate) pages: usize,
    fragments: usize,
    hidden: usize,
}

impl SharedCount {
    /// What comes after `start`.
    pub(crate) fn after(self, start: Self) -> Self {
        Self {
            pages: self.pages - start.pages,
            fragments: self.fragments - start.fragments,
            hidden: self.hidden - start.hidden,
        }
    }

    /// The place of this in a layout where `from` is at the place `to`.
    fn moved(self, from: Self, to: Self) -> Self {
        let place = |place: usize, from: usize, to: usize| place - from + to;
        Self {
            pages: place(self.pages, from.pages, to.pages),
            fragments: place(self.fragments, from.fragments, to.fragments),
            hidden: place(self.hidden, from.hidden, to.hidden),
        }
    }

    pub(in crate::renderer::typeset) fn follow(&mut self, moved: &Moved) {
        *self = self.moved(moved.old, moved.new);
    }
}

impl SharedLayout {
    pub(crate) fn count(&self) -> SharedCount {
        SharedCount {
            pages: self.pages.len(),
            fragments: self.fragments.len(),
            hidden: self.hidden.len(),
        }
    }

    pub(crate) fn truncate(&mut self, count: SharedCount) {
        self.pages.truncate(count.pages);
        self.fragments.truncate(count.fragments);
        self.hidden.truncate(count.hidden);
    }

    pub(crate) fn split_off(&mut self, count: SharedCount) -> Self {
        Self {
            pages: self.pages.split_off(count.pages),
            fragments: self.fragments.split_off(count.fragments),
            hidden: self.hidden.split_off(count.hidden),
        }
    }

    pub(crate) fn append(&mut self, mut other: Self) {
        self.pages.append(&mut other.pages);
        self.fragments.append(&mut other.fragments);
        self.hidden.append(&mut other.hidden);
    }

    /// Adds what a layout made since the last call.
    pub(super) fn extend(
        &mut self,
        pages: &[PageContent],
        fragments: &Fragments,
        hidden: &HiddenParagraphs,
    ) {
        fn add<T: Clone>(all: &mut Vec<T>, more: &[T]) {
            if let Some(more) = more.get(all.len()..) {
                all.extend_from_slice(more);
            }
        }
        add(&mut self.pages, pages);
        add(&mut self.fragments, &fragments.all);
        add(&mut self.hidden, &hidden.all);
    }

    pub(super) fn get(
        &self,
        count: SharedCount,
    ) -> Option<(&[PageContent], Fragments, HiddenParagraphs)> {
        Some((
            self.pages.get(..count.pages)?,
            self.fragments.get(..count.fragments)?.into(),
            self.hidden.get(..count.hidden)?.into(),
        ))
    }

    /// True if the old and the new layout have the same for the old paragraph `from` and for the
    /// ones after it. `old` and `new` have only what comes after the common part.
    pub(crate) fn same_paragraphs(
        old: (&Self, SharedCount),
        new: (&Self, SharedCount),
        from: usize,
        moved: &Moved,
    ) -> bool {
        let Some(new_from) = moved.paragraph(from) else {
            return false;
        };
        let (Some(old), Some(new)) = (
            Newest::of(
                old.0.fragments.get(..old.1.fragments),
                old.0.hidden.get(..old.1.hidden),
                from,
            ),
            Newest::of(
                new.0.fragments.get(new.1.fragments..),
                new.0.hidden.get(new.1.hidden..),
                new_from,
            ),
        ) else {
            return false;
        };
        old.fragments.len() == new.fragments.len()
            && old.fragments.iter().all(|((paragraph, line), old)| {
                let place = moved.paragraph(*paragraph).map(|place| (place, *line));
                let new = place.and_then(|place| new.fragments.get(&place));
                new.is_some_and(|new| old.same(new))
            })
            && old.hidden.len() == new.hidden.len()
            && (old.hidden.iter()).all(|old| {
                moved
                    .paragraph(*old)
                    .is_some_and(|old| new.hidden.contains(&old))
            })
    }

    /// Moves all of this to its place after the edit. After `false`, nobody can use it.
    pub(crate) fn follow(&mut self, moved: &Moved) -> bool {
        let paragraphs = (self.fragments.iter_mut())
            .map(|((paragraph, _), _)| paragraph)
            .chain(&mut self.hidden);
        for paragraph in paragraphs {
            match moved.paragraph(*paragraph) {
                Some(place) => *paragraph = place,
                None => return false,
            }
        }
        super::moved::follow_pages(&mut self.pages, moved)
    }
}

struct Newest {
    fragments: HashMap<Place, ParagraphFragmentBounds>,
    hidden: HashSet<usize>,
}

impl Newest {
    fn of(fragments: Option<&[Fragment]>, hidden: Option<&[usize]>, from: usize) -> Option<Self> {
        let fragments = fragments?.iter().filter(|((index, _), _)| *index >= from);
        let hidden = hidden?.iter().filter(|index| **index >= from);
        Some(Self {
            fragments: fragments.copied().collect(),
            hidden: hidden.copied().collect(),
        })
    }
}
