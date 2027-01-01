//! The numbers of objects and notes after a command that added, moved or removed some of them.

use crate::document_core::commands::object_ops::NoteCount;
use crate::document_core::DocumentCore;

impl DocumentCore {
    /// Counts the objects and the notes again, and makes the pages. Only the paragraphs with a new number get a new
    /// composition. `section` is the first changed one.
    pub(crate) fn count_again_and_paginate(&mut self, section: usize) {
        let mut changed = crate::parser::assign_auto_numbers(&mut self.document);
        for (section, paragraphs) in self.number_footnotes(section, NoteCount::Numbers) {
            changed.extend(paragraphs.into_iter().map(|para| (section, para)));
        }
        changed.sort_unstable();
        changed.dedup();
        for part in changed.chunk_by(|a, b| a.0 == b.0) {
            let section = part[0].0;
            self.document.sections[section].raw_stream = None;
            self.recompose_paragraphs(section, part.iter().map(|&(_, para)| para));
        }
        for section in self.number_endnotes() {
            self.recompose_section(section);
        }
        self.paginate_if_needed();
        if !self.batch_mode {
            self.refresh_footnotes_of_pages(section, NoteCount::Numbers);
        }
    }
}
