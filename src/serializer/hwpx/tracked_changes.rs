//! Tracked changes in an HWPX file: the text that a change hides, the marks of each change, and the lists in the header.
//!
//! The model of a section has only the visible text. The source stream of an HWP section also has the hidden text.
//! A saved section comes from that stream while nobody edited the section. After an edit, the file has only the visible
//! text, and the report of the save tells this.

use std::borrow::Cow;
use std::fmt::Write as _;

use super::context::{context_error, SerializeContext};
use crate::model::control::Control;
use crate::model::document::{
    DocInfo, Document, Section, HWP5_ORIGIN_HWPX_MARKER_PATH, TRACKED_CHANGES_HWPX_PART,
};
use crate::model::paragraph::{MarkpenMark, Paragraph, RangeTag};
use crate::parser::hwpx::tracked_changes::Visibility;
use crate::parser::tags::{HWPTAG_TRACK_CHANGE, HWPTAG_TRACK_CHANGE_AUTHOR};
use crate::renderer::page_number::visit_child_paragraphs;
use crate::serializer::content_loss::{
    ContentLoss, ContentLossCode, ContentLossReason, ContentLossSubject,
};
use crate::serializer::SerializeError;

const INSERT: u32 = 0x10;
const DELETE: u32 = 0x11;
const LETTER_FORMAT: u32 = 0x12;
const PARAGRAPH_FORMAT: u32 = 0x13;

/// The hours between the local time of a record and the time in the file.
const HOURS_FROM_FILE_TIME: i64 = 9;

fn kind(tag: &RangeTag) -> u32 {
    tag.tag >> 24
}

fn change(tag: &RangeTag) -> u32 {
    tag.tag & 0x00ff_ffff
}

/// A mark in the text of a paragraph. It has no width.
pub(super) enum InlineMark<'a> {
    Markpen(&'a MarkpenMark),
    Change(String),
    /// The end of a change. It belongs to the run before it.
    ChangeEnd(String),
}

/// The kinds of the changes of a document, in the order of their numbers.
#[derive(Debug, Default)]
pub(super) struct Changes {
    kinds: Vec<u32>,
    /// The lists in the header come from the source file.
    source_lists: bool,
    ranges: u32,
    /// The length of the paragraphs that are joined to the next one to write. Its stored lines count through them.
    pub(super) joined_units: u32,
}

impl Changes {
    pub(super) fn of(doc: &Document) -> Self {
        Self {
            kinds: records(&doc.doc_info, HWPTAG_TRACK_CHANGE)
                .map(|data| number(data, 0).unwrap_or(0))
                .collect(),
            source_lists: doc.hwpx_aux_entry(TRACKED_CHANGES_HWPX_PART).is_some(),
            ranges: 0,
            joined_units: 0,
        }
    }

    /// Prepare the stored lines of the first paragraph in `paragraphs`. A change can delete the end of a paragraph and
    /// join the next ones to it. The first one then has the lines of all. No other paragraph gets a longer limit, because
    /// Hancom 2022 does not finish to open a file with a line after the end of its text.
    pub(super) fn prepare_lines(&mut self, paragraphs: &[Paragraph]) {
        self.joined_units = 0;
        let Some((para, next)) = paragraphs.split_first() else {
            return;
        };
        let has_lines_after_its_end = para
            .line_segs
            .iter()
            .any(|line| line.text_start > para.char_count);
        if has_lines_after_its_end && (self.source_lists || !self.kinds.is_empty()) {
            self.joined_units = next
                .iter()
                .take_while(|para| is_joined(para))
                .fold(0, |units, para| units.saturating_add(para.char_count));
        }
    }

    fn has(&self, tag: &RangeTag) -> bool {
        let index = change(tag).checked_sub(1);
        self.source_lists || index.and_then(|i| self.kinds.get(i as usize)) == Some(&kind(tag))
    }

    /// The marks of inserted and deleted text of one paragraph, with their positions.
    pub(super) fn marks(&mut self, para: &Paragraph) -> Vec<(u32, InlineMark<'static>)> {
        let mut marks = Vec::new();
        let mut tags = para.range_tags.clone();
        tags.retain(|tag| matches!(kind(tag), INSERT | DELETE) && self.has(tag));
        for tag in &tags {
            let name = if kind(tag) == INSERT {
                "insert"
            } else {
                "delete"
            };
            self.ranges += 1;
            let (id, change) = (self.ranges, change(tag));
            // Without this mark, Hancom's program shows an empty line for the end of a deleted paragraph.
            let whole = u8::from(tag.end >= para.char_count);
            // At one position, a range ends before the next one starts. A range without text ends after its start.
            let order = if tag.end > tag.start { 0 } else { 2 };
            marks.push((
                tag.start,
                1,
                format!(r#"<hp:{name}Begin Id="{id}" TcId="{change}"/>"#),
            ));
            marks.push((
                tag.end,
                order,
                format!(r#"<hp:{name}End Id="{id}" TcId="{change}" paraend="{whole}"/>"#),
            ));
        }
        marks.sort_by_key(|(position, order, _)| (*position, *order));
        marks
            .into_iter()
            .map(|(position, order, xml)| match order {
                1 => (position, InlineMark::Change(xml)),
                _ => (position, InlineMark::ChangeEnd(xml)),
            })
            .collect()
    }
}

/// True if a paragraph belongs to the one before it.
fn is_joined(para: &Paragraph) -> bool {
    para.raw_header_extra
        .get(10..12)
        .is_some_and(|flag| flag != [0, 0])
}

/// The attributes of `<hp:p>` for a tracked change: a paragraph that belongs to the one before it, and a new format.
pub(super) fn paragraph_attributes(para: &Paragraph) -> String {
    let mut out = format!(r#"merged="{}""#, u8::from(is_joined(para)));
    if let Some(tag) = para
        .range_tags
        .iter()
        .find(|tag| kind(tag) == PARAGRAPH_FORMAT)
    {
        let _ = write!(out, r#" paraTcId="{}""#, change(tag));
    }
    out
}

/// The ranges of a paragraph that got a new letter format.
pub(super) fn letter_format_changes(para: &Paragraph) -> Vec<RangeTag> {
    para.range_tags
        .iter()
        .filter(|tag| kind(tag) == LETTER_FORMAT)
        .cloned()
        .collect()
}

/// The attribute of a run. If it has text of more than one change, Hancom's program names the last one.
pub(super) fn run_attribute(changes: &[RangeTag], run: std::ops::Range<u32>) -> String {
    changes
        .iter()
        .rfind(|tag| tag.start < run.end && tag.end > run.start)
        .map_or_else(String::new, |tag| format!(r#" charTcId="{}""#, change(tag)))
}

fn records(info: &DocInfo, tag: u16) -> impl Iterator<Item = &[u8]> {
    info.extra_records
        .iter()
        .filter(move |record| record.tag_id == tag)
        .map(|record| record.data.as_slice())
}

fn number(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn short(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2)
        .map_or(0, |bytes| u16::from_le_bytes(bytes.try_into().unwrap()))
}

/// The time in the file for the local time of a record.
fn file_time(data: &[u8]) -> String {
    let [year, month, day, hour, minute] = [4, 6, 8, 10, 12].map(|at| i64::from(short(data, at)));
    // Days from the civil date, and back (the algorithms of H. Hinnant).
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = shifted.div_euclid(400);
    let of_era = shifted.rem_euclid(400);
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let minutes = days * 1440 + (hour - HOURS_FROM_FILE_TIME) * 60 + minute;

    let (days, minutes) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * years + years / 4 - years / 100);
    let part = (5 * of_year + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    let year = years + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:00Z",
        of_year - (153 * part + 2) / 5 + 1,
        minutes / 60,
        minutes % 60
    )
}

/// The lists of the changes and of their authors, for the end of `<hh:refList>`.
pub(super) fn header_lists(doc: &Document) -> Cow<'_, str> {
    if let Some(lists) = doc
        .hwpx_aux_entry(TRACKED_CHANGES_HWPX_PART)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
    {
        return Cow::Borrowed(lists);
    }
    let info = &doc.doc_info;
    let count = records(info, HWPTAG_TRACK_CHANGE).count();
    if count == 0 {
        return Cow::Borrowed("");
    }
    let mut out = format!(r#"<hh:trackChanges itemCnt="{count}">"#);
    for (index, data) in records(info, HWPTAG_TRACK_CHANGE).enumerate() {
        let kind = number(data, 0).unwrap_or(0);
        let format = matches!(kind, LETTER_FORMAT | PARAGRAPH_FORMAT);
        let name = match kind {
            INSERT => "Insert",
            DELETE => "Delete",
            LETTER_FORMAT => "CharShape",
            PARAGRAPH_FORMAT => "ParaShape",
            _ => "UnKnown",
        };
        let hide = number(data, if format { 26 } else { 22 }) == Some(1);
        let _ = write!(
            out,
            r#"<hh:trackChange type="{name}" date="{}" authorID="{}" hide="{}" id="{}""#,
            file_time(data),
            short(data, 14),
            u8::from(hide),
            index + 1
        );
        let shape = number(data, 22).unwrap_or(0);
        let _ = match kind {
            LETTER_FORMAT => write!(out, r#" charshapeID="{shape}""#),
            PARAGRAPH_FORMAT => write!(out, r#" parashapeID="{shape}""#),
            _ => Ok(()),
        };
        out.push_str("/>");
    }
    let authors = records(info, HWPTAG_TRACK_CHANGE_AUTHOR).count();
    let _ = write!(
        out,
        r#"</hh:trackChanges><hh:trackChangeAuthors itemCnt="{authors}">"#
    );
    for (index, data) in records(info, HWPTAG_TRACK_CHANGE_AUTHOR).enumerate() {
        let units = number(data, 0).unwrap_or(0) as usize;
        let end = units.saturating_mul(2).saturating_add(4).min(data.len());
        let name: Vec<u16> = data
            .get(4..end)
            .unwrap_or_default()
            .chunks_exact(2)
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect();
        let _ = write!(
            out,
            r#"<hh:trackChangeAuthor name="{}" mark="{}" id="{}"/>"#,
            super::utils::xml_escape(&String::from_utf16_lossy(&name)),
            u8::from(number(data, end) != Some(0)),
            index + 1
        );
    }
    out.push_str("</hh:trackChangeAuthors>");
    Cow::Owned(out)
}

/// The document to save, and the sections that cannot keep their hidden text.
///
/// A section that nobody edited gets the text that its changes hide, together with the marks of the changes.
pub(super) fn with_hidden_text(doc: &Document) -> (Cow<'_, Document>, Vec<usize>) {
    let mut out = Cow::Borrowed(doc);
    let mut lost = Vec::new();
    for (index, section) in doc.sections.iter().enumerate() {
        match full_section(doc, index) {
            FullSection::NothingHidden => {}
            FullSection::Full(full) => out.to_mut().sections[index] = *full,
            FullSection::Lost => lost.push(index),
        }
        if let Some(change) = section
            .section_def
            .tracked
            .hidden_by
            .filter(|_| section.raw_stream.is_none())
        {
            hide_body(&mut out.to_mut().sections[index], change);
        }
    }
    (out, lost)
}

/// Mark the empty body of a section as deleted, as it was in the source file. Its pages do not appear again then.
fn hide_body(section: &mut Section, change: u32) {
    if let [body] = section.paragraphs.as_mut_slice() {
        if body.text.is_empty() {
            body.range_tags.push(RangeTag {
                start: body.char_count.saturating_sub(1),
                end: body.char_count.max(1),
                tag: DELETE << 24 | change,
            });
        }
    }
}

enum FullSection {
    NothingHidden,
    Full(Box<Section>),
    Lost,
}

fn full_section(doc: &Document, index: usize) -> FullSection {
    let section = &doc.sections[index];
    let Some(raw) = section.raw_stream.as_deref() else {
        let from_viewtext = section
            .raw_provenance
            .as_ref()
            .is_some_and(|seal| seal.from_viewtext);
        return if from_viewtext || section.section_def.tracked.text_left_out {
            FullSection::Lost
        } else {
            FullSection::NothingHidden
        };
    };
    match crate::parser::tracked_viewtext::project(raw, &doc.doc_info) {
        Ok(None) => return FullSection::NothingHidden,
        Err(_) => return FullSection::Lost,
        Ok(Some(_)) => {}
    }
    if !section.raw_provenance_permits_reuse() {
        return FullSection::Lost;
    }
    let Ok(mut full) = crate::parser::body_text::parse_body_text_section(raw) else {
        return FullSection::Lost;
    };
    if doc.hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_some() {
        crate::document_core::DocumentCore::materialize_missing_lines_of_section(&mut full);
    }
    if shows_the_same_text(doc, index, &full) {
        FullSection::Full(Box::new(full))
    } else {
        FullSection::Lost
    }
}

/// True if a program that opens the saved section shows the visible text and no hidden text.
fn shows_the_same_text(doc: &Document, index: usize, full: &Section) -> bool {
    let text = |section: &Section| {
        let mut text = String::new();
        add_text(&section.paragraphs, &mut text);
        text
    };
    let mut copy = doc.clone();
    copy.sections[index] = full.clone();
    let shown = || -> Result<Section, SerializeError> {
        let mut ctx = SerializeContext::collect_from_document(&copy);
        let xml = super::section::write_section(full, &copy, index, &mut ctx)?;
        let xml = String::from_utf8(xml).map_err(context_error)?;
        let hidden = Visibility::from_header(&header_lists(doc)).map_err(context_error)?;
        let shown = hidden.project(&xml).map_err(context_error)?;
        crate::parser::hwpx::section::parse_hwpx_section(
            shown
                .as_ref()
                .map_or(xml.as_str(), |shown| shown.xml.as_str()),
        )
        .map_err(context_error)
    };
    shown().is_ok_and(|shown| text(&shown) == text(&doc.sections[index]))
}

fn add_text(paragraphs: &[Paragraph], out: &mut String) {
    for para in paragraphs {
        let shown = |c: &char| !c.is_whitespace() && *c != '\u{fffc}';
        out.extend(para.text.chars().filter(shown));
        for control in &para.controls {
            match control {
                Control::Footnote(note) => add_text(&note.paragraphs, out),
                Control::Endnote(note) => add_text(&note.paragraphs, out),
                Control::Header(header) => add_text(&header.paragraphs, out),
                Control::Footer(footer) => add_text(&footer.paragraphs, out),
                _ => {
                    let child = |_, _, para: &Paragraph| {
                        add_text(std::slice::from_ref(para), out);
                        Ok::<(), std::convert::Infallible>(())
                    };
                    let Ok(()) = visit_child_paragraphs(control, child);
                }
            }
        }
    }
}

/// The save leaves out the text that the changes of a section hide.
pub(super) fn hidden_text_loss(section: usize) -> ContentLoss {
    ContentLoss {
        code: ContentLossCode::MetadataReduced,
        subject: ContentLossSubject::ReviewHistory,
        path: format!("Contents/section{section}.xml"),
        reason: ContentLossReason::RawPassthroughUnavailable,
        resource_id: None,
        places: None,
    }
}
