//! The numbers of objects and notes after a command that added, moved or removed some of them.

use crate::document_core::commands::object_ops::NoteCount;
use crate::document_core::DocumentCore;
use crate::model::paragraph::Paragraph;

/// True if a part of the text can have a number, or can change the numbers after it.
pub(crate) fn can_count(paragraphs: &[Paragraph]) -> bool {
    paragraphs.iter().any(|para| !para.controls.is_empty())
}

impl DocumentCore {
    /// A command added, moved or removed objects or notes in `section`. The next layout gives the ones after them their
    /// new numbers. In a batch, this occurs one time at the end.
    pub(crate) fn objects_changed_in(&mut self, section: usize) {
        self.objects_changed = Some(self.objects_changed.map_or(section, |now| now.min(section)));
    }

    /// Counts the objects and the notes, without a layout. `section` is the first one with a change. Returns the
    /// paragraphs with a new number, and the sections with a new number of an endnote.
    pub(crate) fn count_objects(&mut self, section: usize) -> (Vec<(usize, usize)>, Vec<usize>) {
        let mut changed = crate::parser::count_object_numbers(&mut self.document);
        for (section, paragraphs) in self.number_footnotes(section, NoteCount::Numbers) {
            changed.extend(paragraphs.into_iter().map(|para| (section, para)));
        }
        changed.sort_unstable();
        changed.dedup();
        (changed, self.number_endnotes())
    }

    /// Counts the objects and the notes again after `objects_changed_in`. Only the paragraphs with a new number get a new
    /// composition. Returns the first section with a change.
    fn count_changed_objects(&mut self) -> Option<usize> {
        let first = self.objects_changed.take()?;
        let first = first.min(self.document.sections.len().saturating_sub(1));
        let (changed, endnotes) = self.count_objects(first);
        for part in changed.chunk_by(|a, b| a.0 == b.0) {
            let section = part[0].0;
            self.document.sections[section].raw_stream = None;
            self.recompose_paragraphs(section, part.iter().map(|&(_, para)| para));
        }
        for section in endnotes {
            self.recompose_section(section);
        }
        Some(first)
    }

    /// The pages, and before them the numbers if objects or notes changed.
    pub(crate) fn count_and_paginate(&mut self) {
        let section = self.count_changed_objects();
        self.paginate();
        if let Some(section) = section {
            self.refresh_footnotes_of_pages(section, NoteCount::Numbers);
        }
    }

    /// Counts the objects and the notes again from `section` on, and makes the pages.
    pub(crate) fn count_again_and_paginate(&mut self, section: usize) {
        self.objects_changed_in(section);
        if self.batch_mode {
            self.count_changed_objects();
        } else {
            self.count_and_paginate();
        }
    }
}
