//! The lines, the numbers and the pages after the insert.

use std::ops::Range;

use super::{Lines, NewPart, Step};
use crate::document_core::commands::object_ops::NoteCount;
use crate::document_core::queries::bookmark_query::{child_lists, BookmarkPlace};
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::document::Section;
use crate::model::footnote::FootnoteNumbering;
use crate::model::identity::walk::{walk, Node};
use crate::model::paragraph::{ColumnBreakType, LineSeg, Paragraph};
use crate::serializer::line_cache::{
    body_uses_source_line_frames, can_serialize_hwpx_line_partition, source_vertical_positions,
};

/// The lines as the file will have them. From `first` on, a saved start of a page is not one any more, up to the next page
/// that the user started. Such a paragraph gets new lines.
fn show_lines_of_file(paragraphs: &mut [Paragraph], first: usize, source_frames: bool) {
    let mut last = i32::MIN;
    let mut moved = false;
    for (index, paragraph) in paragraphs.iter_mut().enumerate() {
        if !can_serialize_hwpx_line_partition(paragraph, source_frames) {
            paragraph.replace_line_segs(Vec::new());
        }
        if let Some(saved) = source_vertical_positions(paragraph).map(<[i32]>::to_vec) {
            for (line, saved) in paragraph.line_segs.iter_mut().zip(saved) {
                line.vertical_pos = saved;
            }
        }
        let mut starts_page = false;
        for line in &paragraph.line_segs {
            starts_page |= line.vertical_pos < last;
            last = line.vertical_pos;
        }
        moved = index == first || (moved && paragraph.column_type == ColumnBreakType::None);
        if moved && index > first && starts_page {
            paragraph.replace_line_segs(Vec::new());
        }
    }
}

/// The loader does the same where a file has only some of the lines.
fn note_saved_position(paragraph: &mut Paragraph) {
    let lines = &paragraph.line_segs;
    let own = |line: &LineSeg| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0;
    if !lines.is_empty() && !lines.iter().any(own) {
        let saved = lines.iter().map(|line| line.vertical_pos).collect();
        paragraph.source_line_seg_vertical_pos.get_or_insert(saved);
    }
}

/// Moves the lines up to the next saved start of a page.
fn move_lines(paragraphs: &mut [Paragraph], distance: i32) {
    let mut last = i32::MIN;
    for line in paragraphs
        .iter_mut()
        .flat_map(|paragraph| &mut paragraph.line_segs)
    {
        if line.vertical_pos < last {
            return;
        }
        last = line.vertical_pos;
        line.vertical_pos += distance;
    }
}

impl DocumentCore {
    pub(super) fn fit_of(&self, part: &DocumentCore, place: &BookmarkPlace) -> Lines {
        let rules = |core: &DocumentCore| core.document.layout_profile().hwp3_layout();
        if rules(self) != rules(part) {
            return Lines::OtherRules;
        }
        let same_column = self.column_width(place.section, place.para) == part.column_width(0, 0);
        let page = |core: &DocumentCore, section: usize| {
            let page = &core.document.sections[section].section_def.page_def;
            page.layout_stored_body_width()
        };
        if same_column && page(self, place.section) == page(part, 0) {
            Lines::Fit
        } else {
            Lines::OtherWidth
        }
    }

    /// Numbers, lines and pages. New styles, sections and numbers can change each page of the document, so all of them
    /// are made again.
    pub(super) fn lay_out_new_part(&mut self, place: &BookmarkPlace, new: &NewPart, lines: Lines) {
        // This also gives the lists and the headings their numbers, which the lines need.
        self.rebuild_resolved_styles();
        self.para_column_map.clear();
        crate::parser::assign_auto_numbers(&mut self.document);
        self.number_endnotes();
        let changed = place.section..(new.last.0 + 2).min(self.document.sections.len());
        for section in changed.clone() {
            let notes = &self.document.sections[section].section_def.footnote_shape;
            if section == place.section || notes.numbering != FootnoteNumbering::Continue {
                self.number_footnotes(section, NoteCount::Numbers);
            }
        }

        // The lines need the new numbers in the references too.
        let in_body = place.cell_path.is_empty();
        self.write_references_before_layout(|reference| match in_body {
            true => (new.body.iter()).any(|(section, range)| {
                reference.section == *section && range.contains(&reference.para)
            }),
            false => (reference.section, reference.para) == (place.section, place.para),
        });

        if in_body {
            for (index, (section, range)) in new.body.iter().enumerate() {
                let joined = new.joined && index == 0;
                let is_new = |para: &usize| *section < new.last.0 || *para <= new.last.1;
                if lines == Lines::OtherRules || (joined && lines == Lines::OtherWidth) {
                    for para in range.clone().filter(is_new) {
                        let paragraph = &mut self.document.sections[*section].paragraphs[para];
                        forget_lines(paragraph, lines);
                    }
                }
                let is_rest = *section > new.last.0;
                self.lay_out_lines(*section, range.clone(), joined || is_rest);
            }
        } else {
            self.lay_out_lists(place.section, place.para, &mut Vec::new());
            let end = new.last.1;
            for para in place.cell_path[place.cell_path.len() - 1].2..=end + 1 {
                self.recalculate_cell_paragraph_vpos_by_path(
                    place.section,
                    place.para,
                    &place.cell_path,
                    para.saturating_sub(1),
                    Some(para),
                );
            }
        }
        self.rebuild_derived_state();
        for section in changed {
            self.refresh_footnotes_of_pages(section, NoteCount::Numbers);
        }
    }

    /// Breaks the lines of these paragraphs where necessary, and puts them and the text after them one after the other.
    ///
    /// The function of the loader does this. So the pages are the same after the file is saved and opened again.
    ///
    /// `linked`: the text continues in the section. Otherwise a saved start of a page stays.
    fn lay_out_lines(&mut self, section: usize, range: Range<usize>, linked: bool) {
        for para in range.clone() {
            self.lay_out_lists(section, para, &mut Vec::new());
            let paragraph = &mut self.document.sections[section].paragraphs[para];
            if paragraph.stored_text_partition_is_dirty() {
                paragraph.replace_line_segs(Vec::new());
            }
        }
        self.grow_tables_in(section, range.clone());
        let source_frames =
            body_uses_source_line_frames(&self.document.sections[section].paragraphs);
        if !linked || self.document.layout_profile().hwpx_container() {
            let mut own = self.document.sections.swap_remove(section);
            if linked {
                show_lines_of_file(&mut own.paragraphs, range.start, source_frames);
            }
            let own = self.with_missing_lines(own);
            self.document.sections.push(own);
            let last = self.document.sections.len() - 1;
            self.document.sections.swap(section, last);
        } else {
            self.lay_out_lines_of_hwp(section, range, source_frames);
        }
    }

    /// A HWP file has all lines, and the loader changes none of them. So the other paragraphs keep their lines.
    fn lay_out_lines_of_hwp(&mut self, section: usize, range: Range<usize>, source_frames: bool) {
        let paragraphs = &self.document.sections[section].paragraphs;
        let has_own_page = |paragraph: &Paragraph| paragraph.column_type != ColumnBreakType::None;
        let rest = paragraphs[range.end..].iter().position(has_own_page);
        let end = rest.map_or(paragraphs.len(), |rest| range.end + rest);
        // The lines continue after the paragraph before.
        let before = (range.start.checked_sub(1))
            .filter(|_| !has_own_page(&paragraphs[range.start]))
            .map(|before| &paragraphs[before])
            .filter(|before| !before.line_segs.is_empty());
        let fixed = usize::from(before.is_some());
        let place = |list: &[Paragraph]| {
            let lines = &list[0].line_segs;
            let line = if fixed == 0 {
                lines.first()
            } else {
                lines.last()
            };
            line.map_or(0, |line| line.vertical_pos)
        };
        let start = place(&paragraphs[range.start - fixed..]);
        let columns = Self::find_column_def_for_paragraph(paragraphs, range.start);
        let columns = Paragraph {
            controls: vec![Control::ColumnDef(columns)],
            ..Paragraph::new_empty()
        };
        let mut work: Vec<Paragraph> = before.into_iter().cloned().collect();
        let paragraphs = &mut self.document.sections[section].paragraphs;
        work.extend(paragraphs.drain(range.start..end));
        show_lines_of_file(&mut work, fixed, source_frames);
        work.insert(0, columns);
        let part = self.with_missing_lines(Section {
            section_def: self.document.sections[section].section_def.clone(),
            paragraphs: work,
            ..Section::default()
        });
        let mut work = part.paragraphs;
        work.remove(0);
        let distance = start - place(&work);
        work.drain(..fixed);
        move_lines(&mut work, distance);
        let paragraphs = &mut self.document.sections[section].paragraphs;
        if !source_frames && body_uses_source_line_frames(&work) {
            // The writer leaves out lines without a saved position if other lines of the section have one.
            paragraphs.iter_mut().for_each(note_saved_position);
        }
        paragraphs.splice(range.start..range.start, work);
    }

    fn with_missing_lines(&mut self, section: Section) -> Section {
        let all = std::mem::replace(&mut self.document.sections, vec![section]);
        Self::make_missing_lines(&mut self.document, &self.styles, self.dpi);
        let mut made = std::mem::replace(&mut self.document.sections, all);
        made.remove(0)
    }

    /// Breaks the lines in the cells, the text boxes, the notes and the headers of a paragraph, where the text has
    /// another look now.
    fn lay_out_lists(&mut self, section: usize, para: usize, path: &mut Vec<Step>) {
        let root = &self.document.sections[section].paragraphs[para];
        let paragraph = match path.is_empty() {
            true => Some(root),
            false => self.resolve_paragraph_by_path(section, para, path).ok(),
        };
        let Some(paragraph) = paragraph else {
            return;
        };
        let mut work = Vec::new();
        for (control, content) in paragraph.controls.iter().enumerate() {
            let is_note = matches!(content, Control::Footnote(_) | Control::Endnote(_));
            for (list, _, paragraphs) in child_lists(content) {
                for (index, inner) in paragraphs.iter().enumerate() {
                    let changed = inner.stored_text_partition_is_dirty();
                    if changed || !inner.controls.is_empty() {
                        work.push(((control, list, index), changed, is_note));
                    }
                }
            }
        }
        for (step, changed, is_note) in work {
            path.push(step);
            self.lay_out_lists(section, para, path);
            if changed && is_note {
                // The page that gets the note decides about its width. The layout makes these lines.
                if let Ok(note) = self.get_cell_paragraphs_mut_by_path(section, para, path) {
                    note[step.2].replace_line_segs(Vec::new());
                }
            } else if changed {
                self.reflow_cell_paragraph_by_path(section, para, path, step.2);
                self.recalculate_cell_paragraph_vpos_by_path(section, para, path, step.2, None);
            }
            path.pop();
        }
    }
}

/// The saved lines are for another width, or for other rules. A cell and a text box have their own width.
fn forget_lines(paragraph: &mut Paragraph, lines: Lines) {
    if lines == Lines::OtherRules {
        let all = walk(std::slice::from_mut(paragraph), |node| {
            if let Node::Paragraph(paragraph) = node {
                paragraph.invalidate_layout_inputs();
            }
            Ok(())
        });
        debug_assert!(all.is_ok());
        return;
    }
    paragraph.invalidate_layout_inputs();
    for control in &mut paragraph.controls {
        let list = match control {
            Control::Footnote(note) => &mut note.paragraphs,
            Control::Endnote(note) => &mut note.paragraphs,
            Control::Header(header) => &mut header.paragraphs,
            Control::Footer(footer) => &mut footer.paragraphs,
            _ => continue,
        };
        for paragraph in list {
            paragraph.invalidate_layout_inputs();
        }
    }
}
