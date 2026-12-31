//! The headings and the numbered objects that a table of contents or a cross reference can name.

use std::collections::HashMap;

use crate::document_core::queries::bookmark_query::{BookmarkHeaderFooter, BookmarkPlace};
use crate::document_core::DocumentCore;
use crate::model::control::{AutoNumberType, Control, FieldType};
use crate::model::paragraph::Paragraph;
use crate::model::shape::{Caption, ObjectNumberingType};
use crate::model::style::HeadType;
use crate::parser::{object_category, AutoNumberCounters, FileFormat};
use crate::renderer::pagination::{FootnoteSource, PageItem};

/// The two special spaces of Hancom's program, as the text of a paragraph contains them.
const NO_BREAK_SPACE: char = '\u{a0}';
const FIXED_SPACE: char = '\u{2007}';

/// The deepest table in a table that this looks at. The outline navigation uses the same number.
const MAX_NEST_DEPTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TargetKind {
    Heading,
    Table,
    Picture,
    Equation,
}

/// A heading, or an object with a number.
#[derive(Debug, Clone)]
pub struct ContentsTarget {
    pub kind: TargetKind,
    /// The level of a heading, from 1. It is 1 for objects.
    pub level: u8,
    /// The style of the paragraph of a heading. It is 0 for objects.
    pub style: u8,
    /// The number in front of a heading. It is empty if the paragraph has none, and for objects.
    pub marker: String,
    /// The text of the heading, or of the caption with its number. For an object without a caption, its name and number.
    pub text: String,
    /// The number of an object. An object without a category has none.
    pub number: Option<u16>,
    /// [`Self::text`] with the spaces around it. Hancom's program writes them into a line too.
    pub(crate) raw: String,
    /// A line can link to it. Hancom's program makes no link to a heading without an outline level, and none to a
    /// heading that is in the list because of its code.
    pub linked: bool,
    /// The paragraph of the heading, or the paragraph that contains the object.
    pub place: BookmarkPlace,
    /// The object in that paragraph.
    pub control: Option<usize>,
    /// The number that a link uses. `None` if the paragraph or the object has none.
    pub id: Option<u32>,
    /// The number that the page shows. 0 if the target is on no page.
    pub page: u32,
}

impl ContentsTarget {
    /// The text of a line in the table of contents: the number, a space and the text.
    pub fn line(&self) -> String {
        if self.marker.is_empty() {
            self.text.clone()
        } else {
            format!("{} {}", self.marker, self.text)
        }
    }

    /// The text before the tab of a line.
    pub(crate) fn line_before_tab(&self) -> String {
        if self.marker.is_empty() {
            self.raw.clone()
        } else {
            format!("{} {}", self.marker, self.raw)
        }
    }
}

/// Which headings to collect.
#[derive(Debug, Clone, Default)]
pub struct HeadingFilter {
    /// The number of outline levels. 0 collects no outline headings.
    pub outline_levels: u8,
    /// The numbers of the styles whose paragraphs are headings.
    pub styles: Vec<u8>,
    /// Paragraphs with the code "show in the table of contents".
    pub title_marks: bool,
}

/// The pages of paragraphs, table rows and objects, with the numbers that the pages show.
pub(crate) struct ShownPages {
    paragraphs: HashMap<(usize, usize), u32>,
    rows: HashMap<(usize, usize, usize), Vec<(usize, usize, u32)>>,
    /// The first page of each footnote of the body: section, paragraph and control.
    notes: HashMap<(usize, usize, usize), u32>,
    numbers: Vec<u32>,
}

impl ShownPages {
    fn number(&self, page: Option<u32>) -> u32 {
        page.and_then(|page| self.numbers.get(page as usize).copied())
            .unwrap_or(0)
    }
}

impl DocumentCore {
    pub(crate) fn shown_pages(&self) -> ShownPages {
        let mut notes = HashMap::new();
        for (section, result) in self.pagination.iter().enumerate() {
            let base = self.global_page_base_for_section(section);
            for (page, content) in result.pages.iter().enumerate() {
                for note in &content.footnotes {
                    if let FootnoteSource::Body {
                        para_index,
                        control_index,
                    } = note.source
                    {
                        notes
                            .entry((section, para_index, control_index))
                            .or_insert(base + page as u32);
                    }
                }
            }
        }
        ShownPages {
            notes,
            paragraphs: self.build_paragraph_page_index(),
            rows: self.build_table_row_page_index(),
            numbers: self
                .pagination
                .iter()
                .flat_map(|section| section.pages.iter().map(|page| page.page_number))
                .collect(),
        }
    }

    /// The number that the first page of a paragraph or an object shows.
    pub(crate) fn shown_page_of(
        &self,
        pages: &ShownPages,
        place: &BookmarkPlace,
        control: Option<usize>,
    ) -> u32 {
        let section = place.section;
        if let Some(header) = place.header_footer {
            // As in Hancom's program: the page of the paragraph that contains the header.
            let host = self.header_footer_path(place, header).ok();
            let page = host.and_then(|(host, _)| pages.paragraphs.get(&(section, host)));
            return pages.number(page.copied());
        }
        let para = place.para;
        let host = pages.paragraphs.get(&(section, para)).copied();
        let Some(&(outer, cell, cell_para)) = place.cell_path.first() else {
            let own = control.and_then(|control| {
                self.pages_of_control(section, para, control)
                    .first()
                    .copied()
            });
            return pages.number(own.or(host));
        };
        // A footnote can be on the page after its mark.
        if let Some(page) = pages.notes.get(&(section, para, outer)) {
            return pages.number(Some(*page));
        }
        let row = match self.document.sections[section].paragraphs[para]
            .controls
            .get(outer)
        {
            Some(Control::Table(table)) => table.cells.get(cell).map(|cell| cell.row as usize),
            _ => None,
        };
        let parts = pages.rows.get(&(section, para, outer));
        let mut here = row.into_iter().flat_map(|row| {
            parts
                .into_iter()
                .flatten()
                .filter(move |(start, end, _)| (*start..*end).contains(&row))
                .map(|(_, _, page)| *page)
        });
        let first = here.next();
        // A row on two pages: find the page of the paragraph.
        let exact = here.next().and_then(|_| {
            let line = Some((cell_para, 0));
            self.find_pages_for_cell_position(section, para, outer, cell, line)
                .ok()?
                .first()
                .copied()
        });
        pages.number(exact.or(first).or(host))
    }

    /// The number of the page that shows a character of a paragraph. 0 if it is not known.
    pub(crate) fn shown_page_of_text(
        &self,
        pages: &ShownPages,
        place: &BookmarkPlace,
        offset: usize,
    ) -> u32 {
        let first = self.shown_page_of(pages, place, None);
        if place.header_footer.is_some() {
            return first;
        }
        let (section, para) = (place.section, place.para);
        if let Some(&(control, cell, inner)) = place.cell_path.first() {
            if place.cell_path.len() > 1 {
                return first;
            }
            let found = self
                .find_pages_for_cell_position(section, para, control, cell, Some((inner, offset)))
                .ok()
                .and_then(|found| found.first().copied());
            let table = matches!(
                self.document.sections[section].paragraphs[para]
                    .controls
                    .get(control),
                Some(Control::Table(_))
            );
            return match found.filter(|_| table) {
                Some(page) => pages.number(Some(page)),
                None => first,
            };
        }
        let paragraph = &self.document.sections[section].paragraphs[para];
        let at = match paragraph.char_offsets.get(offset) {
            Some(at) => *at,
            None => paragraph.char_count.saturating_sub(1),
        };
        let line = paragraph
            .line_segs
            .partition_point(|line| line.text_start <= at)
            .saturating_sub(1);
        let base = self.global_page_base_for_section(section);
        let page = self.pagination.get(section).and_then(|result| {
            result.pages.iter().position(|page| {
                page.column_contents.iter().flat_map(|column| &column.items).any(|item| {
                    matches!(item, PageItem::PartialParagraph { para_index, start_line, end_line }
                        if *para_index == para && (*start_line..*end_line).contains(&line))
                })
            })
        });
        page.map_or(first, |page| pages.number(Some(base + page as u32)))
    }

    /// Collects the headings and the objects with a number, in the order of the document. It leaves out the lines of
    /// each table of contents, empty headings, and paragraphs with the code "hide in the table of contents".
    ///
    /// As in Hancom's program, the category of an object decides its list, and an object without a caption is in the
    /// list too. Headings and objects in text boxes, headers, footers and notes are in the lists.
    pub(crate) fn contents_targets(&self, filter: &HeadingFilter) -> Vec<ContentsTarget> {
        let mut found = self.collect_targets(filter);
        let pages = self.shown_pages();
        for target in &mut found {
            target.page = self.shown_page_of(&pages, &target.place, target.control);
        }
        found
    }

    /// The targets of [`Self::contents_targets`] without their pages.
    pub(crate) fn collect_targets(&self, filter: &HeadingFilter) -> Vec<ContentsTarget> {
        let mut walk = Walk {
            core: self,
            filter,
            numbers: AutoNumberCounters::of_objects(&self.document),
            found: Vec::new(),
        };
        for (section, content) in self.document.sections.iter().enumerate() {
            walk.numbers.enter_section(&content.section_def);
            let first = BookmarkPlace {
                section,
                para: 0,
                cell_path: Vec::new(),
                header_footer: None,
            };
            walk.list(&content.paragraphs, &first);
        }
        walk.found
    }
}

struct Walk<'a> {
    core: &'a DocumentCore,
    filter: &'a HeadingFilter,
    numbers: AutoNumberCounters,
    found: Vec<ContentsTarget>,
}

impl Walk<'_> {
    fn list(&mut self, paragraphs: &[Paragraph], first: &BookmarkPlace) {
        let inside = lines_of_contents(paragraphs);
        for (index, paragraph) in paragraphs.iter().enumerate() {
            let mut place = first.clone();
            match place.cell_path.last_mut() {
                Some(entry) => entry.2 = index,
                None => place.para = index,
            }
            if !inside[index] {
                self.heading(paragraph, &place);
            }
            for (control_index, control) in paragraph.controls.iter().enumerate() {
                self.control(control, &place, control_index);
            }
        }
    }

    fn heading(&mut self, paragraph: &Paragraph, place: &BookmarkPlace) {
        let shape = self
            .core
            .document
            .doc_info
            .para_shapes
            .get(paragraph.para_shape_id as usize);
        let outline = shape
            .filter(|shape| shape.head_type == HeadType::Outline)
            .map(|shape| shape.para_level.saturating_add(1));
        // `ignore` is true for the code "show" and false for the code "hide".
        let hidden = paragraph.title_marks.iter().any(|mark| !mark.ignore);
        let marked =
            self.filter.title_marks && paragraph.title_marks.iter().any(|mark| mark.ignore);
        let wanted = outline.is_some_and(|level| level <= self.filter.outline_levels)
            || self.filter.styles.contains(&paragraph.style_id)
            || marked;
        if hidden || !wanted {
            return;
        }
        let raw = heading_text(paragraph);
        let text = raw.trim().to_string();
        if text.is_empty() {
            return;
        }
        let numbered = shape
            .is_some_and(|shape| matches!(shape.head_type, HeadType::Outline | HeadType::Number));
        let marker = numbered
            .then(|| paragraph.numbering_marker.text())
            .flatten()
            .unwrap_or_default();
        self.found.push(ContentsTarget {
            kind: TargetKind::Heading,
            level: outline.unwrap_or(1),
            style: paragraph.style_id,
            marker: marker.trim().to_string(),
            text,
            number: None,
            raw,
            linked: outline.is_some() && !marked,
            place: place.clone(),
            control: None,
            id: paragraph.instance_id(),
            page: 0,
        });
    }

    fn control(&mut self, control: &Control, place: &BookmarkPlace, control_index: usize) {
        let number = self.numbers.enter_object(control);
        self.object(control, number, place, control_index);
        if place.cell_path.len() >= MAX_NEST_DEPTH {
            return self.count_inside(control);
        }
        let inside = |cell: usize| {
            let mut inner = place.clone();
            inner.cell_path.push((control_index, cell, 0));
            inner
        };
        match control {
            Control::Table(table) => {
                for (cell, content) in table.cells.iter().enumerate() {
                    self.list(&content.paragraphs, &inside(cell));
                }
                self.count_caption(control);
            }
            Control::Shape(shape) => {
                self.count_caption(control);
                for index in 0..shape.textbox_shape_count() {
                    let text_box = crate::document_core::helpers::get_textbox_at(shape, index);
                    if let Some(text_box) = text_box {
                        self.list(&text_box.paragraphs, &inside(index));
                    }
                }
            }
            Control::Footnote(note) => self.list(&note.paragraphs, &inside(0)),
            Control::Endnote(note) => self.list(&note.paragraphs, &inside(0)),
            Control::Header(_) | Control::Footer(_) => {
                let (is_header, apply_to, paragraphs) = match control {
                    Control::Header(header) => (true, header.apply_to, &header.paragraphs),
                    Control::Footer(footer) => (false, footer.apply_to, &footer.paragraphs),
                    _ => unreachable!(),
                };
                let own = (place.para, control_index);
                let found =
                    self.core
                        .find_header_footer_control(place.section, is_header, apply_to);
                // The first header of each type has its own address.
                let first = if place.cell_path.is_empty() && found == Some(own) {
                    BookmarkPlace {
                        header_footer: Some(BookmarkHeaderFooter {
                            is_header,
                            apply_to: crate::document_core::header_footer_apply_to_u8(apply_to),
                        }),
                        ..place.clone()
                    }
                } else {
                    inside(0)
                };
                self.list(paragraphs, &first);
            }
            _ => self.count_inside(control),
        }
    }

    fn object(
        &mut self,
        control: &Control,
        number: Option<u16>,
        place: &BookmarkPlace,
        control_index: usize,
    ) {
        let Some((own, caption, id)) = object_parts(control) else {
            return;
        };
        let raw = caption
            .into_iter()
            .flat_map(|caption| &caption.paragraphs)
            .map(|paragraph| one_line(paragraph, true))
            .find(|text| !text.trim().is_empty());
        let kind = match object_category(control) {
            Some(ObjectNumberingType::Table) => TargetKind::Table,
            Some(ObjectNumberingType::Picture) => TargetKind::Picture,
            Some(ObjectNumberingType::Equation) => TargetKind::Equation,
            // An object of an HWP 3 document has no category. The number in its caption decides.
            _ if raw.is_some() && self.core.source_format == FileFormat::Hwp3 => {
                caption.and_then(number_kind).unwrap_or(own)
            }
            _ => return,
        };
        let raw = raw.unwrap_or_else(|| {
            let name = match kind {
                TargetKind::Equation => "수식",
                TargetKind::Picture => "그림",
                _ => "표",
            };
            format!("{name} {} ", number.unwrap_or(1))
        });
        self.found.push(ContentsTarget {
            kind,
            level: 1,
            style: 0,
            marker: String::new(),
            text: raw.trim().to_string(),
            number: number.filter(|_| object_category(control) != Some(ObjectNumberingType::None)),
            raw,
            linked: true,
            place: place.clone(),
            control: Some(control_index),
            id: (id != 0).then_some(id),
            page: 0,
        });
    }

    /// Counts the objects in a control that this does not look into, because the numbers go on after them.
    fn count_inside(&mut self, control: &Control) {
        match control {
            Control::Table(table) => {
                for cell in &table.cells {
                    self.count(&cell.paragraphs);
                }
                self.count_caption(control);
            }
            Control::Shape(shape) => {
                self.count_caption(control);
                for index in 0..shape.textbox_shape_count() {
                    if let Some(text_box) =
                        crate::document_core::helpers::get_textbox_at(shape, index)
                    {
                        self.count(&text_box.paragraphs);
                    }
                }
            }
            Control::Header(part) => self.count(&part.paragraphs),
            Control::Footer(part) => self.count(&part.paragraphs),
            Control::Footnote(note) => self.count(&note.paragraphs),
            Control::Endnote(note) => self.count(&note.paragraphs),
            Control::NewNumber(new) => self.numbers.restart(new),
            _ => self.count_caption(control),
        }
    }

    fn count_caption(&mut self, control: &Control) {
        if let Some((_, Some(caption), _)) = object_parts(control) {
            self.count(&caption.paragraphs);
        }
    }

    fn count(&mut self, paragraphs: &[Paragraph]) {
        for control in paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
            self.numbers.enter_object(control);
            self.count_inside(control);
        }
    }
}

/// The type of an object, its caption and its identity number.
fn object_parts(control: &Control) -> Option<(TargetKind, Option<&Caption>, u32)> {
    Some(match control {
        Control::Table(table) => (
            TargetKind::Table,
            table.caption.as_ref(),
            table.common.instance_id,
        ),
        Control::Picture(picture) => (
            TargetKind::Picture,
            picture.caption.as_ref(),
            picture.common.instance_id,
        ),
        Control::Equation(equation) => (
            TargetKind::Equation,
            equation.caption.as_ref(),
            equation.common.instance_id,
        ),
        Control::Shape(shape) => (
            TargetKind::Picture,
            DocumentCore::shape_caption_ref(shape),
            shape.common().instance_id,
        ),
        _ => return None,
    })
}

/// The type of the number in a caption.
fn number_kind(caption: &Caption) -> Option<TargetKind> {
    caption
        .paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.controls)
        .find_map(|control| match control {
            Control::AutoNumber(number) => match number.number_type {
                AutoNumberType::Table => Some(TargetKind::Table),
                AutoNumberType::Picture => Some(TargetKind::Picture),
                AutoNumberType::Equation => Some(TargetKind::Equation),
                _ => None,
            },
            _ => None,
        })
}

/// For each paragraph: it is a line of a table of contents.
fn lines_of_contents(paragraphs: &[Paragraph]) -> Vec<bool> {
    let mut open: Option<u32> = None;
    paragraphs
        .iter()
        .map(|paragraph| {
            let mut inside = open.is_some();
            for (index, control) in paragraph.controls.iter().enumerate() {
                if let Control::Field(field) = control {
                    if field.field_type == FieldType::TableOfContents {
                        inside = true;
                        let closed = paragraph
                            .field_ranges
                            .iter()
                            .any(|range| range.control_idx == index);
                        if !closed {
                            open = Some(field.field_id);
                        }
                    }
                }
            }
            let end = paragraph
                .orphan_field_ends
                .iter()
                .find(|end| Some(end.begin_id_ref) == open);
            if let Some(end) = end {
                open = None;
                // The text after the end mark belongs to the document.
                inside = end.char_idx > 0 || paragraph.text.is_empty();
            }
            inside
        })
        .collect()
}

/// The text of a heading as Hancom's program writes it into a line or a reference, without automatic numbers.
pub(crate) fn heading_text(paragraph: &Paragraph) -> String {
    one_line(paragraph, false)
}

/// The text of a caption as Hancom's program writes it into a reference: all paragraphs without a space between them.
pub(crate) fn caption_text(caption: &Caption) -> String {
    let paragraphs = caption.paragraphs.iter();
    paragraphs.map(|p| letters(p, true, "")).collect()
}

/// The text of a paragraph with its automatic numbers.
pub(crate) fn line_text(paragraph: &Paragraph) -> String {
    one_line(paragraph, true)
}

/// The text of a paragraph on one line, with the text of its equations, and with its automatic numbers if `numbers` is
/// true. As in Hancom's program, a line break becomes a space. Tabs and special spaces go away.
fn one_line(paragraph: &Paragraph, numbers: bool) -> String {
    letters(paragraph, numbers, " ")
}

fn letters(paragraph: &Paragraph, numbers: bool, line_break: &str) -> String {
    let mut chars: Vec<String> = paragraph.text.chars().map(String::from).collect();
    chars.push(String::new());
    let mut before = vec![String::new(); chars.len()];
    for (control, source) in paragraph
        .controls
        .iter()
        .zip(paragraph.control_source_positions())
    {
        let text = match control {
            Control::AutoNumber(number) => {
                if numbers {
                    crate::renderer::composer::auto_number_projection::label(number)
                } else {
                    String::new()
                }
            }
            Control::Equation(equation) => format!(" {} ", equation.script.trim()),
            _ => continue,
        };
        let at = source.char_index.min(chars.len() - 1);
        if source.owns_char {
            chars[at] = text;
        } else {
            before[at].push_str(&text);
        }
    }
    before
        .iter()
        .zip(&chars)
        .flat_map(|(before, ch)| before.chars().chain(ch.chars()))
        .filter(|ch| !matches!(*ch, '\u{fffc}' | NO_BREAK_SPACE | FIXED_SPACE))
        .filter(|ch| *ch == '\n' || !ch.is_control())
        .collect::<String>()
        .replace('\n', line_break)
}
