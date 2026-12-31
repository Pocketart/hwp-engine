//! The pages of a section while the layout makes them.
//!
//! A rule can read an older page, and it can add something to one. `section_restart` keeps pages
//! from the last layout, so it must know both. There is no way to get a page without a note, except
//! the ones that say why.
use crate::renderer::pagination::{ColumnContent, PageContent};
use crate::storage::Storage;
use std::cell::Cell;

#[derive(Clone)]
pub(in crate::renderer::typeset) struct Pages {
    list: Vec<PageContent>,
    /// The first page that a rule read, and the first one that it changed.
    read: Cell<usize>,
    changed: usize,
}

impl From<Vec<PageContent>> for Pages {
    fn from(list: Vec<PageContent>) -> Self {
        Self {
            list,
            read: Cell::new(usize::MAX),
            changed: usize::MAX,
        }
    }
}

impl Default for Pages {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl Pages {
    pub(in crate::renderer::typeset) fn len(&self) -> usize {
        self.list.len()
    }

    pub(in crate::renderer::typeset) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    fn note(&self, index: usize) {
        self.read.set(self.read.get().min(index));
    }

    pub(in crate::renderer::typeset) fn get(&self, index: usize) -> Option<&PageContent> {
        self.note(index);
        self.list.get(index)
    }

    pub(in crate::renderer::typeset) fn last(&self) -> Option<&PageContent> {
        self.get(self.list.len().checked_sub(1)?)
    }

    /// The current page, then the one before it, and so on. It notes only the pages that it gives.
    pub(in crate::renderer::typeset) fn newest_first(
        &self,
    ) -> impl Iterator<Item = &PageContent> + '_ {
        self.list.iter().enumerate().rev().map(|(index, page)| {
            self.note(index);
            page
        })
    }

    /// Only to find what the layout already placed of the paragraph that it places now, or of a
    /// paragraph that the state names. No note is necessary: the pages before this paragraph have
    /// nothing of it, and a kept page is not used if the state names a paragraph that changed.
    pub(in crate::renderer::typeset) fn in_search_of_a_placed_paragraph(&self) -> &[PageContent] {
        &self.list
    }

    /// Only for code that copies pages, and that decides nothing.
    pub(in crate::renderer::typeset) fn to_copy(&self) -> &[PageContent] {
        &self.list
    }

    /// Only for the end of the section. No layout starts again there.
    pub(in crate::renderer::typeset) fn at_the_end(&mut self) -> &mut Vec<PageContent> {
        self.changed = 0;
        &mut self.list
    }

    /// Only for a point that `section_restart` keeps. No layout runs with these pages.
    pub(super) fn of_a_kept_point(&mut self) -> &mut [PageContent] {
        &mut self.list
    }

    pub(in crate::renderer::typeset) fn into_vec(self) -> Vec<PageContent> {
        self.list
    }

    pub(super) fn push<S: Storage>(
        &mut self,
        page: PageContent,
        storage: &S,
    ) -> Result<(), S::Error> {
        storage.push(&mut self.list, page)
    }

    pub(super) fn get_mut(&mut self, index: usize) -> Option<&mut PageContent> {
        self.note(index);
        let page = self.list.get_mut(index)?;
        self.changed = self.changed.min(index);
        Some(page)
    }

    pub(super) fn last_mut(&mut self) -> Option<&mut PageContent> {
        self.get_mut(self.list.len().checked_sub(1)?)
    }

    /// The first column that holds this, to add something to it. See
    /// `in_search_of_a_placed_paragraph` for the reason that the search has no note.
    pub(super) fn first_column_mut(
        &mut self,
        holds: impl Fn(&ColumnContent) -> bool,
    ) -> Option<&mut ColumnContent> {
        let find = |page: &PageContent| page.column_contents.iter().position(&holds);
        let (page, column) = (self.list.iter().enumerate())
            .find_map(|(index, page)| find(page).map(|column| (index, column)))?;
        self.changed = self.changed.min(page);
        self.list[page].column_contents.get_mut(column)
    }

    /// The same, but it starts at the current page.
    pub(super) fn newest_column_mut(
        &mut self,
        holds: impl Fn(&ColumnContent) -> bool,
    ) -> Option<&mut ColumnContent> {
        let find = |page: &PageContent| page.column_contents.iter().position(&holds);
        let (page, column) = (self.list.iter().enumerate().rev())
            .find_map(|(index, page)| find(page).map(|column| (index, column)))?;
        self.changed = self.changed.min(page);
        self.list[page].column_contents.get_mut(column)
    }

    /// The first page that a rule read since the last question.
    pub(in crate::renderer::typeset) fn take_read(&self) -> usize {
        self.read.replace(usize::MAX)
    }

    /// The first page that a rule changed since the last question.
    pub(in crate::renderer::typeset) fn take_changed(&mut self) -> usize {
        std::mem::replace(&mut self.changed, usize::MAX)
    }
}
