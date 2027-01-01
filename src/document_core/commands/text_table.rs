//! `문자열을 표로` and `표를 문자열로`: a table from paragraphs of text, and the text of a table as paragraphs.

use std::ops::Range;

use super::clipboard::text_to_split_logical_offset;
use super::field_ends;
use super::text_editing::shift_paragraph_vpos_origin;
use crate::document_core::helpers::logical_paragraph_length;
use crate::document_core::queries::bookmark_query::BookmarkPlace;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::event::DocumentEvent;
use crate::model::paragraph::{CharShapeRef, ColumnBreakType, Paragraph};
use crate::model::shape::CaptionDirection;
use crate::model::table::Table;
use crate::renderer::composer::auto_number_label;

/// The layout keeps one column for each character of a long line. Hancom's program makes no wider table either.
const MAX_COLUMNS: usize = 256;
/// Fewer spaces are spaces between words.
const MIN_SPACES: usize = 3;

/// A part of one list of paragraphs. The offsets are places of the caret: an object in the line counts as one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextRange {
    /// The first paragraph.
    pub place: BookmarkPlace,
    pub start: usize,
    /// The last paragraph, in the same list as the first one.
    pub end_para: usize,
    pub end: usize,
}

/// What divides the text of two cells.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "text")]
pub enum Separator {
    /// A tab, or three and more spaces.
    Auto,
    Tab,
    Comma,
    Space,
    /// Three and more spaces.
    Spaces,
    /// The lines of a diagram that is made of characters, for example `│` and `─`.
    Lines,
    /// Each one of these characters.
    Characters(String),
    /// This word.
    Word(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextToTable {
    pub range: TextRange,
    pub separator: Separator,
    /// The separator stays at the end of its cell.
    #[serde(default)]
    pub keep_separator: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableToText {
    /// The paragraph that contains the table.
    pub place: BookmarkPlace,
    pub control: usize,
    pub separator: Separator,
}

impl Separator {
    /// The separators in a line of text, as places of characters.
    pub(super) fn find(&self, text: &[char]) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let length = self.length_at(&text[at..]);
            if length > 0 {
                found.push(at..at + length);
            }
            at += length.max(1);
        }
        found
    }

    fn length_at(&self, text: &[char]) -> usize {
        let spaces = || {
            let count = text.iter().take_while(|&&c| c == ' ').count();
            if count >= MIN_SPACES {
                count
            } else {
                0
            }
        };
        match self {
            Self::Auto if text[0] == '\t' => 1,
            Self::Auto | Self::Spaces => spaces(),
            Self::Tab => usize::from(text[0] == '\t'),
            Self::Comma => usize::from(text[0] == ','),
            Self::Space => usize::from(text[0] == ' '),
            Self::Lines => usize::from(is_vertical_line(text[0])),
            Self::Characters(list) => usize::from(list.contains(text[0])),
            Self::Word(word) => {
                let length = word.chars().count();
                let same = text.len() >= length && word.chars().zip(text).all(|(a, b)| a == *b);
                if same {
                    length
                } else {
                    0
                }
            }
        }
    }

    /// The text between two cells of a row.
    fn text(&self) -> String {
        match self {
            Self::Auto | Self::Tab => "\t".to_string(),
            Self::Comma => ",".to_string(),
            Self::Space => " ".to_string(),
            Self::Spaces => " ".repeat(MIN_SPACES),
            Self::Lines => "│".to_string(),
            Self::Characters(text) | Self::Word(text) => text.clone(),
        }
    }
}

fn is_vertical_line(c: char) -> bool {
    matches!(c, '│' | '┃' | '║')
}

/// A character that draws a line, or a corner of a diagram.
fn is_line(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{257f}')
}

fn invalid(message: &str) -> HwpError {
    HwpError::RenderError(message.to_string())
}

/// Cuts a line of text into the contents of its cells.
fn cut_line(mut line: Paragraph, separator: &Separator, keep: bool) -> Vec<Paragraph> {
    let text: Vec<char> = line.text.chars().collect();
    let mut cells = Vec::new();
    for found in separator.find(&text).into_iter().rev() {
        let end = text_to_split_logical_offset(&line, found.end, false);
        cells.push(line.split_at_with_marks(end));
        if !keep {
            line.delete_text_at(found.start, found.len());
        }
    }
    // A separator at the end of the line starts no cell.
    if (cells.first()).is_some_and(|last| last.text.is_empty() && !has_objects(last)) {
        cells.remove(0);
    }
    cells.push(line);
    cells.reverse();
    cells
}

/// A paragraph without text can have an object, a setting or the end of a field.
pub(super) fn has_objects(paragraph: &Paragraph) -> bool {
    !paragraph.controls.is_empty() || !paragraph.orphan_field_ends.is_empty()
}

/// The lines of a diagram: the lines between the rows are gone, and the lines at both sides too. A paragraph with an
/// object is always a row. An object outside the lines goes into the cell beside it.
fn cut_diagram(lines: Vec<Paragraph>) -> Vec<Vec<Paragraph>> {
    let is_row =
        |line: &Paragraph| has_objects(line) || line.text.chars().any(|c| !is_line(c) && c != ' ');
    let mut rows = Vec::new();
    for line in lines.into_iter().filter(is_row) {
        let text: Vec<char> = line.text.chars().collect();
        let starts = text.iter().find(|c| **c != ' ').copied();
        let ends = text.iter().rev().find(|c| **c != ' ').copied();
        let count = Separator::Lines.find(&text).len();
        let mut cells = cut_line(line, &Separator::Lines, false);
        // A line directly at the end of the text has no cell after it.
        let has_end = cells.len() > count && ends.is_some_and(is_vertical_line);
        if cells.len() > 1 && starts.is_some_and(is_vertical_line) {
            let mut outside = cells.remove(0);
            if has_objects(&outside) {
                outside.merge_from(&cells[0]);
                cells[0] = outside;
            }
        }
        if cells.len() > 1 && has_end {
            let outside = cells.pop().unwrap_or_default();
            if let (Some(last), true) = (cells.last_mut(), has_objects(&outside)) {
                last.merge_from(&outside);
            }
        }
        rows.push(cells);
    }
    rows
}

/// A paragraph in its new list: no break before it, and the sign for the last paragraph of a list.
fn place_in_list(paragraph: &mut Paragraph, last: bool) {
    paragraph.column_type = ColumnBreakType::None;
    paragraph.raw_break_type = 0;
    paragraph.char_count_msb = last;
}

impl DocumentCore {
    /// Makes a table from a part of the text. Each paragraph is a row. The text before and after the part stays in the
    /// paragraph of the table, as in Hancom's program.
    ///
    /// Gives `{"ok":true,"paraIdx":<paragraph of the table>,"controlIdx":…,"rows":…,"columns":…}`.
    pub fn text_to_table_native(&mut self, command: &TextToTable) -> Result<String, HwpError> {
        let TextRange {
            place,
            start,
            end_para,
            end,
        } = &command.range;
        let (first, last) = (place_in(place), *end_para);
        let (mut before, lines, mut after) = self.cut_out(&command.range)?;
        // A field of a cell ends in this cell, and a field that began before the table ends before it.
        let begins = field_ends::begins_in(&lines);
        let ends = field_ends::ends_in(&lines);
        let mut rows = match &command.separator {
            Separator::Word(text) | Separator::Characters(text) if text.is_empty() => {
                return Err(invalid("The separator is empty"));
            }
            Separator::Lines => cut_diagram(lines),
            separator => lines
                .into_iter()
                .map(|line| cut_line(line, separator, command.keep_separator))
                .collect(),
        };
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if rows.is_empty() || columns == 0 || (first == last && start == end) {
            return Err(invalid("The selection has no text for a table"));
        }
        let count = u16::try_from(rows.len())
            .map_err(|_| invalid("The selection has too many lines for a table"))?;
        if columns > MAX_COLUMNS {
            return Err(invalid("The selection has too many columns for a table"));
        }
        if logical_paragraph_length(&before) + logical_paragraph_length(&after) == 0 {
            self.clear_format(&mut before);
        }
        let width = self.width_for_table(place)?;
        let (mut table, new_border) =
            self.build_text_table(width, count, columns as u16, before.para_shape_id)?;
        for (cell, content) in table
            .cells
            .chunks_mut(columns)
            .zip(&mut rows)
            .flat_map(|(cells, contents)| cells.iter_mut().zip(contents.drain(..)))
        {
            let mut content = content;
            place_in_list(&mut content, true);
            cell.paragraphs = vec![content];
            field_ends::close_fields(&mut cell.paragraphs);
        }
        if new_border {
            self.take_added_styles();
        }

        let mut host = before;
        if !ends.is_empty() {
            let (list, _) = self.bookmark_list_mut(place)?;
            let mut open = field_ends::begins_in(&list[..first]);
            if place.cell_path.is_empty() {
                let earlier = &self.document.sections[..place.section];
                open.extend(
                    earlier
                        .iter()
                        .flat_map(|one| field_ends::begins_in(&one.paragraphs)),
                );
            }
            let end = host.text.chars().count();
            field_ends::keep_ends(ends, |id| open.contains(&id), &mut host, end);
        }
        let control = push_table(&mut host, table);
        field_ends::remove_ends_of(&begins, std::slice::from_mut(&mut after));
        host.merge_from(&after);
        self.replace_list(place, first..last + 1, vec![host])?;
        let without_end = if begins.is_empty() {
            Vec::new()
        } else {
            self.remove_later_ends(place, first, &begins)?
        };
        self.lay_out_cells(place, first, control);
        self.settle_lines(
            place,
            first,
            &[first],
            Some((first + 1..last + 1, first + 1..first + 1)),
        );
        for (section, para) in without_end {
            self.recompose_paragraph(section, para);
        }
        self.count_again_and_paginate(place.section);
        self.event_log.push(DocumentEvent::ContentPasted {
            section: place.section,
            para: place.para,
        });
        Ok(crate::document_core::helpers::json_ok_with(&format!(
            "\"paraIdx\":{first},\"controlIdx\":{control},\"rows\":{count},\"columns\":{columns}"
        )))
    }

    /// Writes the text of a table in its place. A row becomes a line, and the separator is between its cells. A cell
    /// with more paragraphs keeps them. The text around the table stays in the first and the last line.
    /// A caption becomes a line above or below the rows. Hancom's program removes it.
    ///
    /// Gives `{"ok":true,"paraIdx":<first line>,"endParaIdx":<last line>}`.
    pub fn table_to_text_native(&mut self, command: &TableToText) -> Result<String, HwpError> {
        let place = &command.place;
        let (list, at) = self.bookmark_list_mut(place)?;
        let mut host = list[at].clone();
        let Some(Control::Table(table)) = host.controls.get_mut(command.control) else {
            return Err(invalid("There is no table at this place"));
        };
        let captions = (table.caption.iter_mut()).map(|caption| &mut caption.paragraphs);
        for list in (table.cells.iter_mut())
            .map(|cell| &mut cell.paragraphs)
            .chain(captions)
        {
            field_ends::close_fields(list);
        }
        let mut lines = lines_of_table(table, &command.separator.text());
        if lines.is_empty() {
            return Err(invalid("The table has no cells"));
        }
        if let Some(caption) = &table.caption {
            let text = caption.paragraphs.iter().map(with_plain_numbers);
            match caption.direction {
                CaptionDirection::Top | CaptionDirection::Left => {
                    lines.splice(0..0, text);
                }
                CaptionDirection::Bottom | CaptionDirection::Right => lines.extend(text),
            }
        }
        // The text before the table begins the first line.
        let position = host.control_text_positions()[command.control];
        host.remove_control(command.control);
        let cut = text_to_split_logical_offset(&host, position, false);
        let rest = host.split_at_with_marks(cut);
        let is_last = at + 1 == self.bookmark_list_mut(place)?.0.len();
        for line in &mut lines {
            place_in_list(line, false);
        }
        if host.text.is_empty() {
            let mut first = lines.remove(0);
            first.column_type = host.column_type;
            first.raw_break_type = host.raw_break_type;
            // The settings of a section or of columns, and the end of a field, stay before the text.
            if has_objects(&host) {
                host.para_shape_id = first.para_shape_id;
                host.style_id = first.style_id;
                host.merge_from(&first);
                first = host;
            }
            lines.insert(0, first);
        } else {
            host.merge_from(&lines[0]);
            lines[0] = host;
        }
        if let Some(line) = lines.last_mut() {
            line.merge_from(&rest);
            place_in_list(line, is_last);
        }
        let count = lines.len();
        let starts_page = lines[0].column_type != ColumnBreakType::None;
        self.replace_list(place, at..at + 1, lines)?;
        // A table that was too high for the rest of its page can be the first thing on the next page. Its text continues
        // after the paragraph before it, if the user made no break there.
        if starts_page {
            self.settle_lines(place, at, &[at], Some((at + 1..at + 1, at + 1..at + count)));
        } else {
            self.settle_lines(place, at, &[], Some((at..at + 1, at..at + count)));
        }
        self.count_again_and_paginate(place.section);
        self.event_log.push(DocumentEvent::ContentPasted {
            section: place.section,
            para: place.para,
        });
        Ok(crate::document_core::helpers::json_ok_with(&format!(
            "\"paraIdx\":{at},\"endParaIdx\":{}",
            at + count - 1
        )))
    }

    /// Removes the ends of these fields from the paragraphs after a place. Gives the changed paragraphs of the body. Compose
    /// them again when the composition of the section has all its paragraphs.
    fn remove_later_ends(
        &mut self,
        place: &BookmarkPlace,
        para: usize,
        fields: &[u32],
    ) -> Result<Vec<(usize, usize)>, HwpError> {
        let (list, _) = self.bookmark_list_mut(place)?;
        let changed = field_ends::remove_ends_of(fields, &mut list[para + 1..]);
        if !place.cell_path.is_empty() {
            return Ok(Vec::new());
        }
        let mut all: Vec<_> = (changed.into_iter())
            .map(|index| (place.section, index + para + 1))
            .collect();
        for section in place.section + 1..self.document.sections.len() {
            let content = &mut self.document.sections[section];
            let changed = field_ends::remove_ends_of(fields, &mut content.paragraphs);
            if !changed.is_empty() {
                content.raw_stream = None;
                self.mark_section_dirty(section);
                all.extend(changed.into_iter().map(|index| (section, index)));
            }
        }
        Ok(all)
    }

    /// A paragraph that had its format for the text that is gone.
    fn clear_format(&self, paragraph: &mut Paragraph) {
        if let Some(style) = self.document.doc_info.styles.first() {
            paragraph.style_id = 0;
            paragraph.para_shape_id = style.para_shape_id;
            paragraph.char_shapes = vec![CharShapeRef {
                start_pos: 0,
                char_shape_id: u32::from(style.char_shape_id),
            }];
        }
    }

    /// Copies a part of a list: the text before it, its paragraphs, and the text after it.
    pub(super) fn cut_out(
        &mut self,
        range: &TextRange,
    ) -> Result<(Paragraph, Vec<Paragraph>, Paragraph), HwpError> {
        let (list, first) = self.bookmark_list_mut(&range.place)?;
        let last = range.end_para;
        let good = first <= last
            && last < list.len()
            && range.start <= logical_paragraph_length(&list[first])
            && range.end <= logical_paragraph_length(&list[last])
            && (first < last || range.start <= range.end);
        if !good {
            return Err(invalid("The selection is not in this text"));
        }
        let mut before = list[first].clone();
        let mut line = before.split_at_with_marks(range.start);
        if first == last {
            let after = line.split_at_with_marks(range.end - range.start);
            return Ok((before, vec![line], after));
        }
        let mut lines = vec![line];
        lines.extend_from_slice(&list[first + 1..last]);
        let mut line = list[last].clone();
        // The caret at the start of a line selects nothing of it. A header or another setting there stays with the line.
        if range.end == 0 {
            return Ok((before, lines, line));
        }
        let after = line.split_at_with_marks(range.end);
        lines.push(line);
        Ok((before, lines, after))
    }

    /// The room for a table in its column or its cell, without the space around the table.
    fn width_for_table(&self, place: &BookmarkPlace) -> Result<u32, HwpError> {
        let width = if place.cell_path.is_empty() {
            self.column_width(place.section, place.para)
        } else {
            let metrics = self
                .resolve_innermost_cell_metrics(place.section, place.para, &place.cell_path)
                .ok_or_else(|| invalid("There is no text at this place"))?;
            u32::try_from(metrics.width - metrics.horizontal_padding).unwrap_or(0)
        };
        Ok(width)
    }

    /// Puts other paragraphs in the place of these ones. The caller makes the layout.
    pub(super) fn replace_list(
        &mut self,
        place: &BookmarkPlace,
        old: Range<usize>,
        new: Vec<Paragraph>,
    ) -> Result<(), HwpError> {
        if place.cell_path.is_empty() {
            for para in old.clone() {
                self.forget_text_reflowed_tables_in_paragraph_at(place.section, para);
            }
        }
        let (list, _) = self.bookmark_list_mut(place)?;
        list.splice(old, new);
        if !place.cell_path.is_empty() {
            let last = list.len() - 1;
            for (index, paragraph) in list.iter_mut().enumerate() {
                paragraph.char_count_msb = index == last;
            }
        }
        self.document.sections[place.section].raw_stream = None;
        Ok(())
    }

    /// Breaks the lines in all cells of a table, and gives the table the height of its rows.
    fn lay_out_cells(&mut self, place: &BookmarkPlace, para: usize, control: usize) {
        let mut path = place.cell_path.clone();
        let root = match path.last_mut() {
            Some(step) => {
                step.2 = para;
                place.para
            }
            None => para,
        };
        path.push((control, 0, 0));
        let depth = path.len() - 1;
        let cells = self
            .resolve_table_by_path(place.section, root, &path)
            .map_or(0, |table| table.cells.len());
        for cell in 0..cells {
            path[depth].1 = cell;
            let Ok(content) = self.get_cell_paragraphs_mut_by_path(place.section, root, &path)
            else {
                continue;
            };
            // The text comes from a list, where its lines had another vertical position.
            if let Some(first) = content.first_mut() {
                shift_paragraph_vpos_origin(first, 0);
            }
            let last = content.len().saturating_sub(1);
            for para in 0..=last {
                self.reflow_cell_paragraph_by_path(place.section, root, &path, para);
            }
            self.place_new_cell_paragraphs(place.section, root, &path, 0..=last);
        }
        path[depth].1 = 0;
        if let Ok(table) = self.resolve_table_mut_by_cell_path(place.section, root, &path) {
            let mut rows = vec![0u32; usize::from(table.row_count)];
            for cell in &table.cells {
                let row = &mut rows[usize::from(cell.row)];
                *row = (*row)
                    .max(cell.height)
                    .max(super::object_ops::height_of_lines(cell));
            }
            table.sync_ctrl_height(rows.iter().sum());
        }
    }
}

/// The paragraph of a place in its own list.
fn place_in(place: &BookmarkPlace) -> usize {
    place.cell_path.last().map_or(place.para, |step| step.2)
}

/// Puts a table at the end of a paragraph, and gives its number.
fn push_table(host: &mut Paragraph, table: Table) -> usize {
    host.align_ctrl_data_records();
    host.controls.push(Control::Table(Box::new(table)));
    host.ctrl_data_records.push(None);
    host.char_count += 8;
    host.control_mask |= 1 << 0x0B;
    host.has_para_text = true;
    host.controls.len() - 1
}

/// A caption as plain text. Its number belongs to a table, so it becomes the characters that the page showed.
fn with_plain_numbers(caption: &Paragraph) -> Paragraph {
    let mut line = caption.clone();
    for index in (0..line.controls.len()).rev() {
        let Control::AutoNumber(number) = &line.controls[index] else {
            continue;
        };
        let label = auto_number_label(number);
        let place = line.control_text_positions()[index];
        line.delete_text_at_removing_owned_controls(place, 1);
        line.insert_text_at(place, &label);
    }
    line
}

/// One paragraph or more for each row. A merged cell is in the row where it starts.
fn lines_of_table(table: &Table, separator: &str) -> Vec<Paragraph> {
    let mut cells: Vec<_> = table.cells.iter().collect();
    cells.sort_by_key(|cell| (cell.row, cell.col));
    let mut lines: Vec<Paragraph> = Vec::new();
    for row in cells.chunk_by(|a, b| a.row == b.row) {
        for (index, cell) in row.iter().enumerate() {
            let mut paragraphs = cell.paragraphs.iter();
            if index > 0 {
                if let (Some(line), Some(next)) = (lines.last_mut(), paragraphs.next()) {
                    let end = line.text.chars().count();
                    line.insert_text_at(end, separator);
                    line.merge_from(next);
                }
            }
            lines.extend(paragraphs.cloned());
        }
    }
    lines
}
