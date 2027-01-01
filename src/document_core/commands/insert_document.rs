//! 입력 > 문서 끼워 넣기: the content of another document at the caret.
//!
//! The rules are those of HWP 12.30 for Mac:
//!
//! - The first line of the other document goes into the paragraph of the caret, and the last one takes the text after it.
//! - The text follows the styles of this document with the same names. Only what was different from its own style stays.
//!   A style that this document does not have comes with the text.
//! - Each step keeps more: the format of the letters, of the paragraphs, the styles, and the pages.
//! - A list starts with its own first number. A heading counts on.
//! - The second section of the other document and the ones after it stay sections, with their own pages.
//!
//! Different from it: the text after the new part keeps its own page setup, its header and its footer. Comments stay. An
//! empty paragraph at the caret does not become a page of its own.

mod layout;
mod styles;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use self::styles::{follow_styles, own_numberings, take_styles};
use super::foreign_paste::{merge_foreign_formats, merge_memo_shapes, BinPool, RemapCtx};
use super::section_ops::{insert_leading_control_at, unsupported_tail, SECTION_START_BREAK};
use crate::document_core::helpers::{
    json_ok_with, logical_paragraph_length, logical_to_text_offset,
};
use crate::document_core::queries::bookmark_query::{
    bookmark_name, set_bookmark_name, BookmarkPlace,
};
use crate::document_core::queries::memo_query;
use crate::document_core::{DocumentCore, FirstLayout};
use crate::error::HwpError;
use crate::model::control::{Control, FieldType, Parameter, ParameterList};
use crate::model::cross_reference::{command_with_target, ReferenceKey};
use crate::model::document::{Document, Section};
use crate::model::event::DocumentEvent;
use crate::model::header_footer::HeaderFooterApply;
use crate::model::identity::walk::{walk, Node};
use crate::model::identity::{paragraph_ids, used_instance_ids, Allocator};
use crate::model::page::ColumnDef;
use crate::model::paragraph::{ColumnBreakType, Paragraph};
use crate::model::section_tail::validate_preservation;
use crate::parser::{FileFormat, ParseError};

/// What the text keeps. Each one includes the ones before it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum Keep {
    Nothing,
    Letters,
    Paragraphs,
    Styles,
    Pages,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InsertDocument {
    /// The paragraph of the caret, in the body, in a cell or in a text box.
    pub place: BookmarkPlace,
    /// The place of the caret. An object in the line counts as one.
    pub offset: usize,
    pub keep: Keep,
}

/// The step from a paragraph into one of its lists, for example into a cell: control, list and paragraph.
type Step = (usize, usize, usize);

/// Where the new part is now.
struct NewPart {
    /// The new paragraphs of the body, for each section that has some.
    body: Vec<(usize, Range<usize>)>,
    /// The first ones are in a section of this document, with its pages.
    joined: bool,
    /// The last paragraph of the new part, in its section.
    last: (usize, usize),
    /// The text after the caret in this paragraph.
    after: usize,
}

/// The text after the caret.
#[derive(Default)]
struct Rest {
    /// The header, the footer and the page number of this document, if the new part has other ones.
    headers: Vec<Control>,
    /// The columns of this document, if the new part ends with other ones.
    columns: Option<ColumnDef>,
    /// It goes into the last line of the new part.
    joins: bool,
}

/// What the new part must know about the paragraph of the caret.
struct Caret {
    /// The first line goes into a paragraph that has a text before the caret. This is its letter shape.
    letters: Option<u32>,
    /// The number of this paragraph, for the first line or for the last one.
    first_id: Option<u32>,
    last_id: Option<u32>,
}

/// The layout of the new part does not fit here: another page width, or the rules of HWP 3.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Fit,
    OtherWidth,
    OtherRules,
}

fn invalid(message: &str) -> HwpError {
    HwpError::RenderError(message.to_string())
}

impl DocumentCore {
    /// Puts the document of a HWP, HWPX or HWPML file at the caret.
    ///
    /// Gives `{"ok":true,"section":<section>,"paraIdx":<paragraph in its list>,"charOffset":<offset>}`, the end of the new
    /// part. Or `{"ok":false,"problem":"password"|"protected"}`: a person must open such a file first.
    pub fn insert_document_native(
        &mut self,
        command: &InsertDocument,
        data: &[u8],
    ) -> Result<String, HwpError> {
        let problem = |name: &str| Ok(format!("{{\"ok\":false,\"problem\":\"{name}\"}}"));
        let format = crate::parser::detect_format(data);
        if !matches!(
            format,
            FileFormat::Hwp | FileFormat::Hwpx | FileFormat::Hwp3 | FileFormat::Hml
        ) {
            return Err(HwpError::InvalidFile("The file is no document".into()));
        }
        let parsed = match crate::parser::parse_document_for_core(data, None, false) {
            Ok(parsed) => parsed,
            Err(ParseError::EncryptedDocument | ParseError::CryptoError(_)) => {
                return problem("password")
            }
            Err(ParseError::UnsupportedFormat { code, .. })
                if code == crate::parser::HWPX_DISTRIBUTION_CODE =>
            {
                return problem("protected")
            }
            Err(error) => return Err(HwpError::InvalidFile(error.to_string())),
        };
        if parsed.document.header.encrypted {
            return problem("password");
        }
        if parsed.document.header.distribution {
            return problem("protected");
        }
        let part = Self::initialize_parsed_document(
            parsed,
            format,
            FirstLayout::Waits,
            &crate::storage::Unbounded,
        )?;
        self.insert_part(command, part)
    }

    fn insert_part(
        &mut self,
        command: &InsertDocument,
        mut part: DocumentCore,
    ) -> Result<String, HwpError> {
        let place = &command.place;
        let in_body = place.cell_path.is_empty();
        if place.header_footer.is_some() {
            return Err(invalid("A header cannot contain a document"));
        }
        let (list, at) = self.bookmark_list_mut(place)?;
        let caret = list
            .get(at)
            .ok_or_else(|| invalid("There is no text at this place"))?;
        if command.offset > logical_paragraph_length(caret) {
            return Err(invalid("The caret is not in this text"));
        }
        for section in 0..part.document.sections.len() {
            part.release_raw_master_pages(section)?;
            // The comments of a HWP file are in the model. The writer makes their list again.
            let tail = part.document.sections[section].trailing_lists.take();
            if tail.is_some_and(|tail| tail.record_groups().any(|(memo, _)| !memo)) {
                return Err(unsupported_tail());
            }
        }
        let sections = &mut part.document.sections;
        sections.retain(|section| !section.paragraphs.is_empty());
        let Some(last) = sections.last() else {
            return Err(invalid("The document has no text"));
        };
        let own_pages = in_body && command.keep == Keep::Pages;
        let new_sections = own_pages || (in_body && sections.len() > 1);
        let last_is_empty = last.paragraphs.last().is_none_or(is_empty);
        let caret = caret.clone();
        let caret = &caret;
        let after = if in_body {
            self.rest_after(command, sections, new_sections)?
        } else {
            Rest {
                joins: true,
                ..Rest::default()
            }
        };
        let caret = {
            let mut head = caret.clone();
            let rest = head.split_at_with_marks(command.offset);
            let (text, _) = logical_to_text_offset(caret, command.offset);
            let id = caret.instance_id();
            let own_head = !is_blank(&head);
            Caret {
                letters: own_head
                    .then(|| caret.char_shape_id_at(text.saturating_sub(1)))
                    .flatten(),
                first_id: id.filter(|_| own_head && !own_pages),
                last_id: id
                    .filter(|_| !own_head && after.joins && !is_empty(&rest) && !last_is_empty),
            }
        };
        if new_sections
            && self.document.sections[place.section]
                .trailing_lists
                .is_some()
        {
            self.release_raw_master_pages(place.section)?;
            let section = &mut self.document.sections[place.section];
            if let Some(tail) = section.trailing_lists.take() {
                if tail.record_groups().any(|(memo, _)| !memo) {
                    section.trailing_lists = Some(tail);
                    return Err(unsupported_tail());
                }
            }
        }

        self.flush_cell_format_vpos();
        self.active_field = None;
        let lines = self.fit_of(&part, place);
        let loaded = std::mem::take(&mut part.render_normalization.loaded_table_lines);
        (self.render_normalization.loaded_table_lines).take_from(loaded);
        self.take_file_form(&mut part.document, part.source_format);
        let sections = self.take_over(part.document, command.keep, in_body, &caret)?;
        let new = if in_body {
            self.insert_into_body(command, sections, after)?
        } else {
            self.insert_into_list(command, sections)?
        };
        self.lay_out_new_part(place, &new, lines);
        self.update_cross_references_native()?;
        self.event_log.push(DocumentEvent::ContentPasted {
            section: place.section,
            para: place.para,
        });
        let (section, para) = new.last;
        let paragraph = if in_body {
            &self.document.sections[section].paragraphs[para]
        } else {
            &self.bookmark_list_mut(place)?.0[para]
        };
        let offset = logical_paragraph_length(paragraph).saturating_sub(new.after);
        Ok(json_ok_with(&format!(
            "\"section\":{section},\"paraIdx\":{para},\"charOffset\":{offset}"
        )))
    }

    /// Gives the other document the formats, styles, pictures and numbers that it has in this one.
    fn take_over(
        &mut self,
        mut part: Document,
        keep: Keep,
        in_body: bool,
        caret: &Caret,
    ) -> Result<Vec<Section>, HwpError> {
        let mut sections = std::mem::take(&mut part.sections);
        for section in &mut sections {
            // The definition in the first paragraph is the one that a file gets.
            let definition = section.paragraphs[0].controls.iter().find_map(|control| {
                let Control::SectionDef(definition) = control else {
                    return None;
                };
                Some((**definition).clone())
            });
            if definition.is_none() {
                let definition = Control::SectionDef(Box::new(section.section_def.clone()));
                insert_leading_control_at(&mut section.paragraphs[0], 0, definition);
            }
        }
        let first_kept = if !in_body {
            sections.len()
        } else if keep == Keep::Pages {
            0
        } else {
            1
        };
        let own_numberings = own_numberings(&mut sections, &part, first_kept)?;

        let mut pool = BinPool::take(&mut self.document);
        let mut map = merge_foreign_formats(&mut self.document, &part, &mut pool, &own_numberings);
        if in_body {
            merge_memo_shapes(&mut self.document, &part, &mut map);
        }
        let lost = take_styles(
            &mut self.document.doc_info,
            &part.doc_info.styles,
            &mut map,
            keep >= Keep::Styles,
        );
        let first_line = if keep < Keep::Paragraphs {
            follow_styles(
                &mut self.document.doc_info,
                &part.doc_info.styles,
                &mut sections,
                &lost,
                keep,
                caret.letters,
                &mut map,
            )
        } else {
            Ok(Vec::new())
        };
        let mut context = RemapCtx {
            map: &map,
            foreign: &part,
            pool: &mut pool,
            next_field_id: None,
        };
        for section in &mut sections {
            context.paragraphs(&mut section.paragraphs);
        }
        let new_pictures = pool.imported();
        // The pool has the pictures of this document too, so it goes back before an error can end this.
        pool.restore(&mut self.document);
        for (shape, letters) in (sections[0].paragraphs[0].char_shapes.iter_mut()).zip(first_line?)
        {
            shape.char_shape_id = letters;
        }
        self.document.doc_info.raw_stream_dirty = true;
        if new_pictures {
            self.bump_bin_data_epoch();
        }

        // One list for all sections: a link can go from one section to another.
        let counts: Vec<usize> = sections.iter().map(|s| s.paragraphs.len()).collect();
        let mut paragraphs: Vec<Paragraph> = sections
            .iter_mut()
            .flat_map(|section| std::mem::take(&mut section.paragraphs))
            .collect();
        self.give_own_numbers(&mut paragraphs, caret)?;
        let mut rest = paragraphs.into_iter();
        for (section, count) in sections.iter_mut().zip(counts) {
            section.paragraphs = rest.by_ref().take(count).collect();
            section.raw_stream = None;
            section.raw_provenance = section
                .raw_provenance
                .take()
                .filter(|seal| seal.preserves_source_line_cache);
            if let Some(Control::SectionDef(definition)) = section.paragraphs[0]
                .controls
                .iter()
                .find(|control| matches!(control, Control::SectionDef(_)))
            {
                section.section_def = (**definition).clone();
            }
        }
        Ok(sections)
    }

    /// New numbers for paragraphs, objects, fields and comments, and new names for bookmarks that this document has too.
    /// Each link and reference of the new part still names its own target.
    fn give_own_numbers(
        &self,
        paragraphs: &mut [Paragraph],
        caret: &Caret,
    ) -> Result<(), HwpError> {
        let old = target_numbers(paragraphs)?;
        let mut used = used_instance_ids(&self.document);
        used.extend(paragraph_ids(paragraphs));
        super::clone_identity::reidentify_with_allocator(paragraphs, &mut Allocator::new(used))?;
        if let (Some(id), Some(first)) = (caret.first_id, paragraphs.first_mut()) {
            first.set_instance_id(id);
        }
        if let (Some(id), Some(last)) = (caret.last_id, paragraphs.last_mut()) {
            last.set_instance_id(id);
        }
        let new = target_numbers(paragraphs)?;
        let mut numbers: HashMap<u32, u32> = HashMap::new();
        for (old, new) in old.into_iter().zip(new) {
            if old != 0 {
                numbers.entry(old).or_insert(new);
            }
        }
        let first_comment = memo_query::max_memo_number(&self.document).saturating_add(1);
        memo_query::renumber_memos(paragraphs, first_comment.max(1));
        memo_query::prune_incomplete_memos(paragraphs)
            .map_err(|error| HwpError::RenderError(error.message))?;

        let names = self.rename_bookmarks(paragraphs)?;
        walk(paragraphs, |node| {
            let Node::Control(Control::Field(field)) = node else {
                return Ok(());
            };
            if !matches!(field.field_type, FieldType::CrossRef | FieldType::Hyperlink) {
                return Ok(());
            }
            let command = command_with_target(&field.command, |key| match key {
                ReferenceKey::Id(id) => numbers.get(id).map(|id| ReferenceKey::Id(*id)),
                ReferenceKey::Bookmark(name) => {
                    names.get(name).cloned().map(ReferenceKey::Bookmark)
                }
            });
            if let Some(command) = command {
                change_target(&mut field.parameters, &field.command, &command);
                field.raw_parameters_xml = None;
                field.command = command;
            }
            Ok(())
        })
    }

    /// Gives the new name of each bookmark that has one.
    fn rename_bookmarks(
        &self,
        paragraphs: &mut [Paragraph],
    ) -> Result<BTreeMap<String, String>, HwpError> {
        let mut used = BTreeSet::new();
        self.visit_places(&mut |visit| {
            let control = visit
                .control
                .map(|control| &visit.paragraphs[visit.para].controls[control]);
            used.extend(control.and_then(bookmark_name).cloned());
        });
        let mut names = BTreeMap::new();
        let mut own = BTreeSet::new();
        walk(paragraphs, |node| {
            if let Node::Paragraph(paragraph) = node {
                own.extend(paragraph.controls.iter().filter_map(bookmark_name).cloned());
            }
            Ok(())
        })?;
        for name in own {
            if !used.contains(&name) {
                continue;
            }
            let new = (2..)
                .map(|number| format!("{name} ({number})"))
                .find(|new| !used.contains(new))
                .unwrap_or_default();
            used.insert(new.clone());
            names.insert(name, new);
        }
        walk(paragraphs, |node| {
            if let Node::Paragraph(paragraph) = node {
                for index in 0..paragraph.controls.len() {
                    let name = bookmark_name(&paragraph.controls[index]);
                    if let Some(new) = name.and_then(|name| names.get(name)) {
                        set_bookmark_name(paragraph, index, new);
                    }
                }
            }
            Ok(())
        })?;
        Ok(names)
    }

    fn insert_into_body(
        &mut self,
        command: &InsertDocument,
        mut sections: Vec<Section>,
        after: Rest,
    ) -> Result<NewPart, HwpError> {
        let (section, at) = (command.place.section, command.place.para);
        let own_pages = command.keep == Keep::Pages;
        let tail_sealed = validate_preservation(&self.document).is_ok();
        let paragraphs = &mut self.document.sections[section].paragraphs;
        let id = paragraphs[at].instance_id();
        let mut rest = paragraphs[at].split_at_with_marks(command.offset);
        drop_break(&mut rest);
        let head_is_blank = is_blank(&paragraphs[at]);
        if let (Some(id), true) = (id, head_is_blank) {
            rest.set_instance_id(id);
        }
        self.document.sections[section].raw_stream = None;

        if own_pages || sections.len() > 1 {
            // The text after the caret gets a section of its own.
            if !is_empty(&rest) {
                self.document.sections[section]
                    .paragraphs
                    .insert(at + 1, rest);
            }
            let has_rest = self.document.sections[section].paragraphs.len() > at + 1;
            if has_rest {
                self.move_to_new_section(section, at + 1);
                let first = &mut self.document.sections[section + 1].paragraphs[0];
                add_headers(first, after.headers);
            }
            let mut body = Vec::new();
            let mut next = section + 1;
            if own_pages {
                let paragraphs = &mut self.document.sections[section].paragraphs;
                if is_empty(&paragraphs[at]) || (has_rest && head_is_blank) {
                    // The paragraph was only the place for the new part.
                    paragraphs.remove(at);
                    if paragraphs.is_empty() {
                        self.document.sections.remove(section);
                        next = section;
                    }
                }
            } else {
                let lines = lines_of(sections.remove(0), false);
                body.push((section, self.append_lines(section, at, lines, has_rest)));
            }
            let last = next + sections.len() - 1;
            for (index, mut new) in (next..).zip(sections) {
                let first = &mut new.paragraphs[0];
                first.column_type = ColumnBreakType::Section;
                first.raw_break_type = SECTION_START_BREAK;
                body.push((index, 0..new.paragraphs.len()));
                self.document.sections.insert(index, new);
            }
            if tail_sealed {
                self.document.seal_section_tail_provenance();
            }
            let para = self.document.sections[last].paragraphs.len() - 1;
            if has_rest {
                body.push((last + 1, 0..1));
            }
            return Ok(NewPart {
                body,
                joined: !own_pages,
                last: (last, para),
                after: 0,
            });
        }

        let lines = lines_of(sections.remove(0), false);
        let has_rest =
            !is_empty(&rest) || self.document.sections[section].paragraphs.len() > at + 1;
        let mut range = self.append_lines(section, at, lines, has_rest);
        let (next, last) = (range.end, range.end - 1);
        let paragraphs = &mut self.document.sections[section].paragraphs;
        let mut in_last = 0;
        if !is_empty(&rest) {
            if after.joins {
                in_last = logical_paragraph_length(&rest);
                join(&mut paragraphs[last], rest);
            } else {
                paragraphs.insert(next, rest);
                range.end += 1;
            }
        }
        if let Some(next) = paragraphs.get_mut(next) {
            if let Some(columns) = (after.columns).filter(|_| last_columns_of(next).is_none()) {
                insert_leading_control_at(next, 0, Control::ColumnDef(columns));
                next.column_type = ColumnBreakType::MultiColumn;
                next.raw_break_type = MULTI_COLUMN_BREAK;
            }
            add_headers(next, after.headers);
        }
        Ok(NewPart {
            body: vec![(section, range)],
            joined: true,
            last: (section, last),
            after: in_last,
        })
    }

    /// What the text after the caret must have again, because the new part has other settings.
    fn rest_after(
        &self,
        command: &InsertDocument,
        part: &[Section],
        new_sections: bool,
    ) -> Result<Rest, HwpError> {
        let (section, at) = (command.place.section, command.place.para);
        let paragraphs = &self.document.sections[section].paragraphs;
        let mut headers = self.headers_at(section, at)?;
        let mut head = paragraphs[at].clone();
        head.split_at_with_marks(command.offset);
        // Without this paragraph, its headers go too.
        if command.keep < Keep::Pages || !is_blank(&head) {
            let mut kinds = Vec::new();
            for section in part {
                let controls = section.paragraphs.iter().flat_map(|p| &p.controls);
                kinds.extend(controls.filter_map(header_kind));
            }
            headers.retain(|own| {
                let own = header_kind(own);
                own.is_some_and(|own| kinds.iter().any(|new| own.meets(*new)))
            });
        }
        let own = Self::find_column_def_for_paragraph(paragraphs, at);
        // The first line loses its columns.
        let lines = part[0].paragraphs.iter().skip(1);
        let columns = (lines.rev().find_map(last_columns_of))
            .filter(|last| !new_sections && !same_columns(last, &own))
            .map(|_| ColumnDef {
                column_count: own.column_count.max(1),
                same_width: own.same_width || own.column_count <= 1,
                ..own.clone()
            });
        Ok(Rest {
            joins: !new_sections && headers.is_empty() && columns.is_none(),
            headers,
            columns,
        })
    }

    /// The paragraphs of all sections go into a cell or a text box. It has no pages and no columns.
    fn insert_into_list(
        &mut self,
        command: &InsertDocument,
        sections: Vec<Section>,
    ) -> Result<NewPart, HwpError> {
        let place = &command.place;
        let mut lines: Vec<Paragraph> = (sections.into_iter())
            .flat_map(|section| lines_of(section, true))
            .collect();
        for line in &mut lines {
            // The list has another width.
            line.invalidate_layout_inputs();
        }
        let (list, at) = self.bookmark_list_mut(place)?;
        let mut head = list[at].clone();
        let mut rest = head.split_at_with_marks(command.offset);
        drop_break(&mut rest);
        if let (Some(id), true) = (head.instance_id(), is_blank(&head)) {
            rest.set_instance_id(id);
        }
        begin_with(&mut head, lines.remove(0));
        lines.insert(0, head);
        let count = lines.len();
        let after = logical_paragraph_length(&rest);
        if !is_empty(&rest) {
            join(&mut lines[count - 1], rest);
        }
        self.replace_list(place, at..at + 1, lines)?;
        Ok(NewPart {
            body: Vec::new(),
            joined: true,
            last: (place.section, at + count - 1),
            after,
        })
    }

    /// The first line goes to the end of the paragraph `at`, and the others after it. Returns all of them.
    ///
    /// `has_rest`: the text after them has its own copies of the headers. So a header that the first line replaces can go.
    fn append_lines(
        &mut self,
        section: usize,
        at: usize,
        mut lines: Vec<Paragraph>,
        has_rest: bool,
    ) -> Range<usize> {
        let count = lines.len();
        let paragraphs = &mut self.document.sections[section].paragraphs;
        let first = lines.remove(0);
        if has_rest {
            let new: Vec<HeaderKind> = first.controls.iter().filter_map(header_kind).collect();
            for control in (0..paragraphs[at].controls.len()).rev() {
                let old = header_kind(&paragraphs[at].controls[control]);
                if old.is_some_and(|old| new.iter().any(|new| new.replaces(old))) {
                    paragraphs[at].remove_control(control);
                }
            }
        }
        begin_with(&mut paragraphs[at], first);
        paragraphs.splice(at + 1..at + 1, lines);
        at..at + count
    }

    /// Copies of the headers, the footers and the page number that the text at this place has.
    fn headers_at(&self, section: usize, para: usize) -> Result<Vec<Control>, HwpError> {
        let mut found: Vec<&Control> = Vec::new();
        let sections = &self.document.sections;
        let before = sections[..section].iter().flat_map(|s| &s.paragraphs);
        for paragraph in before.chain(&sections[section].paragraphs[..=para]) {
            for control in &paragraph.controls {
                if let Some(new) = header_kind(control) {
                    found.retain(|own| !header_kind(own).is_some_and(|own| new.replaces(own)));
                    found.push(control);
                }
            }
        }
        let mut holder = [Paragraph {
            controls: found.into_iter().cloned().collect(),
            ..Paragraph::new_empty()
        }];
        super::clone_identity::reidentify_clipboard(&self.document, &mut holder)?;
        let [Paragraph { controls, .. }] = holder;
        Ok(controls)
    }
}

/// The break before a paragraph that starts new columns.
const MULTI_COLUMN_BREAK: u8 = 0x02;

#[derive(Clone, Copy, PartialEq)]
enum HeaderKind {
    Header(HeaderFooterApply),
    Footer(HeaderFooterApply),
    PageNumber,
}

impl HeaderKind {
    /// A header for both pages takes the place of the ones for odd and even pages.
    fn replaces(self, old: Self) -> bool {
        use HeaderFooterApply::Both;
        self == old
            || matches!(
                (self, old),
                (Self::Header(Both), Self::Header(_)) | (Self::Footer(Both), Self::Footer(_))
            )
    }

    /// Both can be for the same page.
    fn meets(self, other: Self) -> bool {
        self.replaces(other) || other.replaces(self)
    }
}

fn header_kind(control: &Control) -> Option<HeaderKind> {
    Some(match control {
        Control::Header(header) => HeaderKind::Header(header.apply_to),
        Control::Footer(footer) => HeaderKind::Footer(footer.apply_to),
        Control::PageNumberPos(_) => HeaderKind::PageNumber,
        _ => return None,
    })
}

fn is_setting(control: &Control) -> bool {
    matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
}

/// The paragraph has no text and no object. The settings of a section or of columns do not count.
fn is_empty(paragraph: &Paragraph) -> bool {
    paragraph.text.is_empty()
        && paragraph.controls.iter().all(is_setting)
        && paragraph.orphan_field_ends.is_empty()
}

/// The same, where headers and footers do not count either.
fn is_blank(paragraph: &Paragraph) -> bool {
    paragraph.text.is_empty()
        && paragraph.orphan_field_ends.is_empty()
        && (paragraph.controls.iter())
            .all(|control| is_setting(control) || header_kind(control).is_some())
}

fn last_columns_of(paragraph: &Paragraph) -> Option<&ColumnDef> {
    paragraph
        .controls
        .iter()
        .rev()
        .find_map(|control| match control {
            Control::ColumnDef(columns) => Some(columns),
            _ => None,
        })
}

fn same_columns(a: &ColumnDef, b: &ColumnDef) -> bool {
    let plain = |columns: &ColumnDef| ColumnDef {
        raw_attr: 0,
        ..columns.clone()
    };
    (a.column_count <= 1 && b.column_count <= 1) || plain(a) == plain(b)
}

/// The own headers of the paragraph come after these ones, so they stay.
fn add_headers(paragraph: &mut Paragraph, headers: Vec<Control>) {
    let settings = paragraph.controls.iter().take_while(|c| is_setting(c));
    for (index, header) in (settings.count()..).zip(headers) {
        paragraph.insert_control(index, 0, header, None);
    }
}

fn drop_break(paragraph: &mut Paragraph) {
    paragraph.column_type = ColumnBreakType::None;
    paragraph.raw_break_type = 0;
    paragraph.page_break_synthesized = false;
}

/// The paragraphs of a section for a place in another section. In a list, for example a cell, no break stays.
fn lines_of(section: Section, in_list: bool) -> Vec<Paragraph> {
    let mut lines = section.paragraphs;
    for (index, line) in lines.iter_mut().enumerate() {
        for control in (0..line.controls.len()).rev() {
            let drop = match &line.controls[control] {
                Control::SectionDef(_) => true,
                Control::ColumnDef(_) => in_list || index == 0,
                _ => false,
            };
            if drop {
                line.remove_control(control);
            }
        }
        if index == 0 || in_list {
            drop_break(line);
        }
        line.char_count_msb = false;
    }
    lines
}

/// Puts a line at the end of the paragraph of the caret. If this paragraph has no text, it becomes the line.
fn begin_with(paragraph: &mut Paragraph, line: Paragraph) {
    if is_blank(paragraph) {
        paragraph.para_shape_id = line.para_shape_id;
        paragraph.style_id = line.style_id;
        paragraph.numbering_restart = line.numbering_restart;
        paragraph.char_shapes = (line.char_shapes.first())
            .map(|first| crate::model::paragraph::CharShapeRef {
                start_pos: 0,
                ..first.clone()
            })
            .into_iter()
            .collect();
        if let Some(id) = line.instance_id() {
            paragraph.set_instance_id(id);
        }
    }
    paragraph.merge_from(&line);
    paragraph.invalidate_layout_inputs();
}

/// Joins the last line and the text after the caret. An empty line gives its place to this text.
fn join(line: &mut Paragraph, mut rest: Paragraph) {
    if is_empty(line) {
        rest.take_section_start_from(line);
        rest.char_count_msb = line.char_count_msb;
        *line = rest;
    } else {
        line.merge_from(&rest);
    }
    line.invalidate_layout_inputs();
}

/// The numbers of all paragraphs, objects and notes, always in the same order.
fn target_numbers(paragraphs: &mut [Paragraph]) -> Result<Vec<u32>, HwpError> {
    let mut numbers = Vec::new();
    walk(paragraphs, |node| {
        numbers.push(match node {
            Node::Paragraphs(_) => return Ok(()),
            Node::Paragraph(paragraph) => paragraph.instance_id().unwrap_or(0),
            Node::Shape(shape) => shape.common().instance_id,
            Node::Control(control) => match control {
                Control::Table(table) => table.common.instance_id,
                Control::Picture(picture) => picture.common.instance_id,
                Control::Equation(equation) => equation.common.instance_id,
                Control::Footnote(note) => note.instance_id,
                Control::Endnote(note) => note.instance_id,
                _ => 0,
            },
        });
        Ok(())
    })?;
    Ok(numbers)
}

/// A HWPX file has the command of a field also in its parameters, and the part before the first semicolon.
fn change_target(parameters: &mut ParameterList, old: &str, new: &str) {
    let length = |command: &str, rest: usize| command.len() - rest;
    let rest = old.bytes().rev().zip(new.bytes().rev());
    let same_end = rest.take_while(|(old, new)| old == new).count();
    for item in &mut parameters.items {
        match item {
            Parameter::List(list) => change_target(list, old, new),
            Parameter::String { value, .. } if value == old => *value = new.to_string(),
            Parameter::String { value, .. } if !value.is_empty() && old.starts_with(&*value) => {
                // The address ends somewhere in the part that both commands have.
                let rest = length(old, value.len());
                if rest <= same_end && new.is_char_boundary(length(new, rest)) {
                    *value = new[..length(new, rest)].to_string();
                }
            }
            _ => {}
        }
    }
}
