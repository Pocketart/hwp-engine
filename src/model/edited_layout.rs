//! The layout of an edited section in a saved file.
//!
//! The layout uses other rules for a section after an edit in a table or beside an object: see `Section::layout_edited`.
//! It also counts the places of the lines on from the opened file. A file for Hancom's program has the places of the
//! lines on their pages, and nothing in it names the rules. So a new opening gave other pages than the screen.
//!
//! This private part of the file names the edited sections, and it has the count of the screen. Each section has the
//! digest of its bytes here. If another program changed the section, this part has no effect on it.

use super::document::{Document, Section};
use super::paragraph::{ColumnBreakType, LineSeg, Paragraph, SpaceMetric};
use super::provenance::{LayoutCompatibilityProfile, SourceFormat};
use super::raw_provenance::{record_digest, SectionSeal};
use super::table::Table;
use super::walk::{exclusive, shared};
use crate::serializer::hwpx::roundtrip::project_exported_body_line_caches;
use serde::{Deserialize, Serialize};

pub(crate) const HWP_STREAM: &str = "/RhwpEditedLayout";
pub(crate) const HWPX_ENTRY: &str = "META-INF/rhwp-edited-layout";
pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
/// No section is as long as this, so each sum of two places is a valid number.
const MOST_PLACE: i32 = 1 << 30;

/// Paragraphs after each other that have the same distance between the place on the screen and the place in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct MovedParagraphs {
    pub(super) first: usize,
    pub(super) paragraphs: usize,
    pub(super) by: i32,
}

/// The place of the first letter, or of the end of a paragraph without letters. A saved file can have a definition of the
/// section or of the columns more than the document, and then all lines but the first start later.
fn first_letter(para: &Paragraph) -> u32 {
    let first = para.char_offsets.first();
    first.copied().unwrap_or(para.char_count)
}

/// The start of a line in a paragraph whose first letter was at the place `first` before.
fn start_in(para: &Paragraph, first: u32, start: u32) -> u32 {
    match start {
        0 => 0,
        _ => start
            .saturating_add(first_letter(para))
            .saturating_sub(first),
    }
}

/// A document of HWP 3 has the letter U+FFFC at the place of an object. A file of HWP does not have it.
const OBJECT: char = '\u{FFFC}';

/// The letters for objects in the text of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ObjectLetters {
    pub(super) paragraph: usize,
    /// The number of letters before it, and its distance to the end of the paragraph. See `first_letter`.
    pub(super) letters: Vec<(usize, u32)>,
}

impl ObjectLetters {
    fn of(paragraph: usize, para: &Paragraph) -> Option<Self> {
        if !para.text.contains(OBJECT) {
            return None;
        }
        let letters = para.text.chars().zip(&para.char_offsets).enumerate();
        let letters = letters.filter(|(_, (letter, _))| *letter == OBJECT);
        let letters = letters
            .map(|(before, (_, start))| Some((before, para.char_count.checked_sub(*start)?)));
        let letters = letters.collect::<Option<_>>()?;
        Some(Self { paragraph, letters })
    }

    /// Nothing changes if the letters do not fit the paragraph.
    fn put_into(&self, para: &mut Paragraph) {
        if para.text.chars().count() != para.char_offsets.len() {
            return;
        }
        let length = para.char_offsets.len() + self.letters.len();
        let (mut text, mut offsets) = (String::new(), Vec::with_capacity(length));
        let mut objects = self.letters.iter().peekable();
        let mut old = para.text.chars().zip(para.char_offsets.iter().copied());
        loop {
            let object = objects.next_if(|(before, _)| *before == offsets.len());
            let next = match object {
                Some((_, to_end)) => {
                    let Some(start) = para.char_count.checked_sub(*to_end) else {
                        return;
                    };
                    Some((OBJECT, start))
                }
                None => old.next(),
            };
            let Some((letter, start)) = next else {
                break;
            };
            if offsets.last().is_some_and(|last| *last >= start) {
                return;
            }
            text.push(letter);
            offsets.push(start);
        }
        if objects.next().is_none() {
            para.text = text;
            para.char_offsets = offsets;
        }
    }
}

/// A paragraph with other lines in the file, or with none there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct OwnLines {
    pub(super) paragraph: usize,
    /// See `first_letter`.
    pub(super) first_letter: u32,
    /// The values of each line, in the order of an HWP file.
    pub(super) lines: Vec<Line>,
}

/// The places of the lines in the file before the edits, if they differ from the new places by more than one distance.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct OldPlaces {
    pub(super) paragraph: usize,
    pub(super) places: Vec<i32>,
}

/// Paragraphs after each other whose lines this engine made, all with the same rule for the width of a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FoldedParagraphs {
    pub(super) first: usize,
    pub(super) paragraphs: usize,
    pub(super) spaces: u8,
}

/// A paragraph with more than one rule for its lines. 0 is a line of the file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FoldedLines {
    pub(super) paragraph: usize,
    pub(super) spaces: Vec<u8>,
}

fn number_of_spaces(metric: SpaceMetric) -> u8 {
    match metric {
        SpaceMetric::Stored => 1,
        SpaceMetric::HancomRegenerated => 2,
        SpaceMetric::HalfCell => 3,
        SpaceMetric::KoPubJustified => 4,
        SpaceMetric::Word { latin, reduced } => 5 + u8::from(latin) + 2 * u8::from(reduced),
    }
}

fn spaces(number: u8) -> Option<SpaceMetric> {
    Some(match number {
        1 => SpaceMetric::Stored,
        2 => SpaceMetric::HancomRegenerated,
        3 => SpaceMetric::HalfCell,
        4 => SpaceMetric::KoPubJustified,
        5..=8 => SpaceMetric::Word {
            latin: (number - 5) & 1 != 0,
            reduced: (number - 5) & 2 != 0,
        },
        _ => return None,
    })
}

/// The rule of each line of the paragraph. Empty if all lines are those of the file.
fn spaces_of_lines(para: &Paragraph) -> Vec<u8> {
    if para.layout_space_metrics.is_empty() {
        return Vec::new();
    }
    let of_line = |line: &LineSeg| {
        let found = para.layout_space_metrics.iter();
        let found = found.rev().find(|(start, _)| *start == line.text_start);
        found.map_or(0, |(_, metric)| number_of_spaces(*metric))
    };
    para.line_segs.iter().map(of_line).collect()
}

/// A paragraph with marks that only the layout of the screen has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct MarkedParagraph {
    pub(super) paragraph: usize,
    pub(super) marks: u16,
}

/// The marks of a paragraph, one bit each.
fn marks(para: &Paragraph) -> u16 {
    let all = [
        para.cell_lines_edited,
        para.cell_vpos_reset == Some(false),
        para.cell_vpos_reset == Some(true),
        para.stored_text_partition_dirty,
        para.stored_flow_shifted,
        para.blank_line_in_float,
        para.created_table_cell,
        para.rebuilt_source_line_frame,
        para.layout_object_projection,
        para.layout_float_band,
        para.cell_format_vpos_dirty,
        para.layout_rebased_body_axis,
        para.page_break_synthesized,
        has_saved_spaces(para),
    ];
    let bits = all.iter().enumerate();
    bits.fold(0, |sum, (bit, mark)| sum | u16::from(*mark) << bit)
}

fn mark(para: &mut Paragraph, marks: u16) {
    let has = |bit: u8| marks & 1 << bit != 0;
    para.cell_lines_edited = has(0);
    para.cell_vpos_reset = match (has(1), has(2)) {
        (false, false) => None,
        (_, reset) => Some(reset),
    };
    para.stored_text_partition_dirty = has(3);
    para.stored_flow_shifted = has(4);
    para.blank_line_in_float = has(5);
    para.created_table_cell = has(6);
    para.rebuilt_source_line_frame = has(7);
    para.layout_object_projection = has(8);
    para.layout_float_band = has(9);
    para.cell_format_vpos_dirty = has(10);
    para.layout_rebased_body_axis = has(11);
    if has(12) {
        // A file of HWP 3 says where each page starts. The saved file does not get these as page breaks of the person.
        para.page_break_synthesized = true;
        para.column_type = ColumnBreakType::Page;
    }
    if has(13) {
        let lines = para.line_segs.iter().map(|line| (line.text_start, 0));
        para.hwp3_saved_space_corrections = lines.collect();
    }
}

/// A table of the body whose saved height is no longer valid, because its text changed. The layout measures it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RemeasuredTable {
    pub(crate) paragraph: usize,
    pub(crate) control: usize,
    /// See `TableReflowOwners`.
    pub(crate) cell_text: bool,
    pub(crate) body_shift: bool,
}

/// The heights of the rows of a table when the document was opened. Each row keeps at least this height after an edit.
/// The numbers are the bits of the heights in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptRows {
    pub(crate) paragraph: usize,
    pub(crate) control: usize,
    pub(crate) heights: Vec<u64>,
    /// The heights that the cells had in the file then.
    pub(crate) declared: Vec<u64>,
}

/// A table with other heights in the file. The height of a divided table in a file is that of its first part.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct OwnHeights {
    pub(super) table: usize,
    pub(super) height: u32,
    /// The cells with another height, and this height.
    pub(super) cells: Vec<(usize, u32)>,
}

/// The heights of all tables of a section and of their cells.
fn heights_of_tables(section: &Section) -> Vec<(u32, Vec<u32>)> {
    let mut heights = Vec::new();
    shared::paragraphs(&section.paragraphs, &mut |part| {
        if let shared::Part::Table(table) = part {
            let cells = table.cells.iter().map(|cell| cell.height).collect();
            heights.push((table.common.height, cells));
        }
    });
    heights
}

fn other_heights(screen: &Section, file: &Section) -> Vec<OwnHeights> {
    let (screen, file) = (heights_of_tables(screen), heights_of_tables(file));
    if screen.len() != file.len() {
        return Vec::new();
    }
    let tables = screen.into_iter().zip(file).enumerate();
    let tables = tables.filter(|(_, (screen, file))| screen != file);
    tables
        .map(|(table, ((height, screen), (_, file)))| OwnHeights {
            table,
            height,
            cells: (screen.into_iter().zip(file).enumerate())
                .filter(|(_, (screen, file))| screen != file)
                .map(|(cell, (height, _))| (cell, height))
                .collect(),
        })
        .collect()
}

fn is_sealed(table: &Table) -> bool {
    let seal = table.raw_ctrl_seal;
    seal.is_some_and(|seal| seal == record_digest(&table.common))
}

fn other_seals(screen: &Section, hwpx: bool) -> Vec<usize> {
    let (mut other, mut number) = (Vec::new(), 0);
    shared::paragraphs(&screen.paragraphs, &mut |part| {
        if let shared::Part::Table(table) = part {
            if is_sealed(table) == hwpx {
                other.push(number);
            }
            number += 1;
        }
    });
    other
}

/// The saved spaces of a paragraph of HWP 3, if a line has a correction.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CorrectedSpaces {
    pub(super) paragraph: usize,
    /// See `first_letter`.
    pub(super) first_letter: u32,
    pub(super) lines: Vec<(u32, i16)>,
}

/// Each line has saved spaces without a correction.
fn has_saved_spaces(para: &Paragraph) -> bool {
    let saved = &para.hwp3_saved_space_corrections;
    let same = |((start, by), line): (&(u32, i16), &LineSeg)| *by == 0 && *start == line.text_start;
    !saved.is_empty()
        && saved.len() == para.line_segs.len()
        && saved.iter().zip(&para.line_segs).all(same)
}

/// What the layout of the screen knows and the sections of the file do not say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct StateOfScreen {
    /// The layout rules of the screen, if the document came from a file of another format.
    pub(super) rules: Option<u16>,
    /// How the lines differ from those of the file. The numbers count through all paragraphs of the section, also those
    /// in tables and notes.
    pub(super) moved: Vec<MovedParagraphs>,
    pub(super) own: Vec<OwnLines>,
    pub(super) marked: Vec<MarkedParagraph>,
    /// Paragraphs that keep the places from before the edits: see `Paragraph::source_line_seg_vertical_pos`.
    pub(super) old_moved: Vec<MovedParagraphs>,
    pub(super) old: Vec<OldPlaces>,
    pub(super) folded: Vec<FoldedParagraphs>,
    pub(super) folded_lines: Vec<FoldedLines>,
    pub(super) corrected: Vec<CorrectedSpaces>,
    pub(super) object_letters: Vec<ObjectLetters>,
    /// The numbers count through all tables of the section.
    pub(super) heights: Vec<OwnHeights>,
    /// The tables whose `Table::raw_ctrl_seal` says something else on the screen than after the opening of a file: there
    /// each table of HWP has a valid one, and no table of HWPX has one.
    pub(super) other_seals: Vec<usize>,
    /// The tables with the text of an edit. The numbers count through all tables of the section, also those in cells.
    pub(crate) edited_tables: Vec<usize>,
    pub(crate) measured: Vec<RemeasuredTable>,
    pub(crate) rows: Vec<KeptRows>,
}

#[derive(Deserialize, Serialize)]
struct EditedSection {
    /// The number of the section in the file, and the digest of its bytes.
    section: usize,
    digest: [u8; 32],
    /// The number of all paragraphs, as a second check.
    paragraphs: usize,
    /// The layout did not use the rules for a saved layout: see `Section::layout_edited`.
    rules_off: bool,
    always_saved_rules: bool,
    preserves_source_line_cache: bool,
    screen: StateOfScreen,
}

/// The edited sections of a file.
#[derive(Default)]
pub(crate) struct Sections(Vec<EditedSection>);

#[derive(Deserialize, Serialize)]
struct Envelope {
    version: u8,
    sections: Vec<EditedSection>,
}

fn each_paragraph(paragraphs: &[Paragraph], visit: &mut dyn FnMut(&Paragraph)) {
    shared::paragraphs(paragraphs, &mut |part| {
        if let shared::Part::Paragraph(paragraph) = part {
            visit(paragraph);
        }
    });
}

fn each_paragraph_mut(paragraphs: &mut [Paragraph], visit: &mut dyn FnMut(&mut Paragraph)) {
    exclusive::paragraphs(paragraphs, &mut |part| {
        if let exclusive::Part::Paragraph(paragraph) = part {
            visit(paragraph);
        }
    });
}

/// The start of a line, its places and sizes in the order of `LineSeg`, and its tag.
type Line = (u32, [i32; 7], u32);

fn values(line: &LineSeg) -> Line {
    let places = [
        line.vertical_pos,
        line.line_height,
        line.text_height,
        line.baseline_distance,
        line.line_spacing,
        line.column_start,
        line.segment_width,
    ];
    (line.text_start, places, line.tag)
}

fn line(&(text_start, places, tag): &Line) -> LineSeg {
    let [vertical_pos, line_height, text_height, baseline_distance, line_spacing, column_start, segment_width] =
        places;
    LineSeg {
        text_start,
        vertical_pos,
        line_height,
        text_height,
        baseline_distance,
        line_spacing,
        column_start,
        segment_width,
        tag,
    }
}

/// How far the lines are from those of the file. `None` if they are other lines.
fn distance(screen: &[LineSeg], file: &[LineSeg]) -> Option<i32> {
    let by = match (screen.first(), file.first()) {
        (Some(screen), Some(file)) => screen.vertical_pos.checked_sub(file.vertical_pos)?,
        (None, None) => 0,
        _ => return None,
    };
    let same = |(screen, file): (&LineSeg, &LineSeg)| {
        let place = file.vertical_pos.checked_add(by);
        place.is_some_and(|vertical_pos| {
            *screen
                == LineSeg {
                    vertical_pos,
                    ..file.clone()
                }
        })
    };
    (screen.len() == file.len() && screen.iter().zip(file).all(same)).then_some(by)
}

/// A file does not get lines without text, and no lines of a text that changed after them.
fn has_all_lines_in_file(para: &Paragraph) -> bool {
    let has_text = |line: &LineSeg| line.text_start < para.char_count.max(1);
    crate::serializer::line_cache::can_serialize_line_partition(para)
        && para.layout_only_fill_lines == 0
        && para.line_segs.iter().all(has_text)
}

fn push_moved(runs: &mut Vec<MovedParagraphs>, paragraph: usize, by: i32) {
    match runs.last_mut() {
        Some(last) if last.by == by && last.first + last.paragraphs == paragraph => {
            last.paragraphs += 1;
        }
        _ => runs.push(MovedParagraphs {
            first: paragraph,
            paragraphs: 1,
            by,
        }),
    }
}

impl StateOfScreen {
    fn of_lines(screen: &Section, file: &Section) -> Self {
        let mut found = Self {
            heights: other_heights(screen, file),
            ..Self::default()
        };
        let mut of_screen = Vec::new();
        each_paragraph(&screen.paragraphs, &mut |paragraph| {
            let folded = spaces_of_lines(paragraph);
            let old = paragraph.source_line_seg_vertical_pos.clone();
            if !paragraph.hwp3_saved_space_corrections.is_empty() && !has_saved_spaces(paragraph) {
                found.corrected.push(CorrectedSpaces {
                    paragraph: of_screen.len(),
                    first_letter: first_letter(paragraph),
                    lines: paragraph.hwp3_saved_space_corrections.clone(),
                });
            }
            let lines = (first_letter(paragraph), paragraph.line_segs.clone());
            of_screen.push((lines, marks(paragraph), folded, old));
        });
        let mut number = 0;
        each_paragraph(&file.paragraphs, &mut |paragraph| {
            if let Some((screen, marks, folded, old)) = of_screen.get_mut(number) {
                if *marks != 0 {
                    found.marked.push(MarkedParagraph {
                        paragraph: number,
                        marks: *marks,
                    });
                }
                let distance = (has_all_lines_in_file(paragraph))
                    .then(|| distance(&screen.1, &paragraph.line_segs))
                    .flatten();
                found.push(number, screen, distance);
                found.push_folded(number, std::mem::take(folded));
                if let Some(old) = old.take() {
                    found.push_old(number, old, &paragraph.line_segs);
                }
            }
            number += 1;
        });
        match number == of_screen.len() {
            true => found,
            false => Self::default(),
        }
    }

    fn push(&mut self, paragraph: usize, screen: &(u32, Vec<LineSeg>), distance: Option<i32>) {
        match distance {
            Some(0) => {}
            Some(by) => push_moved(&mut self.moved, paragraph, by),
            None => self.own.push(OwnLines {
                paragraph,
                first_letter: screen.0,
                lines: screen.1.iter().map(values).collect(),
            }),
        }
    }

    fn push_old(&mut self, paragraph: usize, old: Vec<i32>, file: &[LineSeg]) {
        let by = (old.first().zip(file.first()))
            .and_then(|(old, line)| old.checked_sub(line.vertical_pos));
        let same = |by: i32| {
            let lines = file.iter().map(|line| line.vertical_pos.checked_add(by));
            old.len() == file.len() && lines.zip(&old).all(|(place, old)| place == Some(*old))
        };
        match by.filter(|by| same(*by)) {
            Some(by) => push_moved(&mut self.old_moved, paragraph, by),
            None => self.old.push(OldPlaces {
                paragraph,
                places: old,
            }),
        }
    }

    fn push_folded(&mut self, paragraph: usize, lines: Vec<u8>) {
        let Some(&spaces) = lines.first() else {
            return;
        };
        if lines.iter().any(|other| *other != spaces) {
            return self.folded_lines.push(FoldedLines {
                paragraph,
                spaces: lines,
            });
        }
        match self.folded.last_mut() {
            _ if spaces == 0 => {}
            Some(last) if last.spaces == spaces && last.first + last.paragraphs == paragraph => {
                last.paragraphs += 1;
            }
            _ => self.folded.push(FoldedParagraphs {
                first: paragraph,
                paragraphs: 1,
                spaces,
            }),
        }
    }

    /// False if a number or a place cannot be one of this section. Then the part is damaged.
    fn fits(&self, section: &Section, paragraphs: usize) -> bool {
        let moved = || self.moved.iter().chain(&self.old_moved);
        let folded = self.folded.iter().map(|run| (run.first, run.paragraphs));
        let mut runs = moved().map(|run| (run.first, run.paragraphs)).chain(folded);
        let mut numbers = (self.own.iter().map(|one| one.paragraph))
            .chain(self.marked.iter().map(|one| one.paragraph))
            .chain(self.old.iter().map(|one| one.paragraph))
            .chain(self.folded_lines.iter().map(|one| one.paragraph))
            .chain(self.corrected.iter().map(|one| one.paragraph))
            .chain(self.object_letters.iter().map(|one| one.paragraph));
        let all = heights_of_tables(section).len();
        let mut tables = (self.heights.iter().map(|own| own.table))
            .chain(self.other_seals.iter().copied())
            .chain(self.edited_tables.iter().copied());
        let mut in_body = (self.measured.iter().map(|table| table.paragraph))
            .chain(self.rows.iter().map(|table| table.paragraph));
        let mut places = (self.own.iter())
            .flat_map(|own| own.lines.iter().flat_map(|line| line.1))
            .chain(self.old.iter().flat_map(|old| old.places.iter().copied()))
            .chain(moved().map(|run| run.by));
        runs.all(|(first, run)| first.checked_add(run).is_some_and(|end| end <= paragraphs))
            && numbers.all(|number| number < paragraphs)
            && tables.all(|number| number < all)
            && in_body.all(|number| number < section.paragraphs.len())
            && places.all(|place| (-MOST_PLACE..=MOST_PLACE).contains(&place))
    }

    fn restore(&self, section: &mut Section) {
        self.restore_heights(section);
        let mut moved = self.moved.iter().peekable();
        let mut own = self.own.iter().peekable();
        let mut marked = self.marked.iter().peekable();
        let mut folded = self.folded.iter().peekable();
        let mut folded_lines = self.folded_lines.iter().peekable();
        let mut old_moved = self.old_moved.iter().peekable();
        let mut old = self.old.iter().peekable();
        let mut corrected = self.corrected.iter().peekable();
        let mut object_letters = self.object_letters.iter().peekable();
        let mut number = 0;
        each_paragraph_mut(&mut section.paragraphs, &mut |paragraph| {
            let ended = |run: &&MovedParagraphs| run.first.saturating_add(run.paragraphs) <= number;
            if let Some(letters) = object_letters.next_if(|one| one.paragraph == number) {
                letters.put_into(paragraph);
            }
            while old_moved.next_if(ended).is_some() {}
            if let Some(old) = old.next_if(|old| old.paragraph == number) {
                paragraph.source_line_seg_vertical_pos = Some(old.places.clone());
            } else if let Some(run) = old_moved.peek().filter(|run| run.first <= number) {
                let lines = paragraph.line_segs.iter();
                let places = lines.map(|line| line.vertical_pos.saturating_add(run.by));
                paragraph.source_line_seg_vertical_pos = Some(places.collect());
            }
            while moved.next_if(ended).is_some() {}
            if let Some(run) = moved.peek().filter(|run| run.first <= number) {
                for line in &mut paragraph.line_segs {
                    line.vertical_pos = line.vertical_pos.saturating_add(run.by);
                }
            }
            if let Some(own) = own.next_if(|own| own.paragraph == number) {
                let mut lines: Vec<_> = own.lines.iter().map(line).collect();
                for line in &mut lines {
                    line.text_start = start_in(paragraph, own.first_letter, line.text_start);
                }
                paragraph.line_segs = lines;
            }
            if let Some(marked) = marked.next_if(|marked| marked.paragraph == number) {
                mark(paragraph, marked.marks);
            }
            if let Some(corrected) = corrected.next_if(|lines| lines.paragraph == number) {
                let lines = corrected.lines.iter();
                let of_line =
                    |&(start, by)| (start_in(paragraph, corrected.first_letter, start), by);
                paragraph.hwp3_saved_space_corrections = lines.map(of_line).collect();
            }
            let ended =
                |run: &&FoldedParagraphs| run.first.saturating_add(run.paragraphs) <= number;
            while folded.next_if(ended).is_some() {}
            let starts = paragraph.line_segs.iter().map(|line| line.text_start);
            if let Some(lines) = folded_lines.next_if(|lines| lines.paragraph == number) {
                let of_lines = starts.zip(&lines.spaces);
                let of_lines =
                    of_lines.filter_map(|(start, number)| Some((start, spaces(*number)?)));
                paragraph.layout_space_metrics = of_lines.collect();
            } else if let Some(run) = folded.peek().filter(|run| run.first <= number) {
                if let Some(metric) = spaces(run.spaces) {
                    paragraph.layout_space_metrics = starts.map(|start| (start, metric)).collect();
                }
            }
            number += 1;
        });
    }
}

impl StateOfScreen {
    fn restore_heights(&self, section: &mut Section) {
        let mut heights = self.heights.iter().peekable();
        let mut number = 0;
        exclusive::paragraphs(&mut section.paragraphs, &mut |part| {
            let exclusive::Part::Table(table) = part else {
                return;
            };
            if let Some(own) = heights.next_if(|own| own.table == number) {
                table.sync_ctrl_height(own.height);
                for &(cell, height) in &own.cells {
                    if let Some(cell) = table.cells.get_mut(cell) {
                        cell.height = height;
                    }
                }
            }
            number += 1;
        });
    }
}

fn number_of_paragraphs(section: &Section) -> usize {
    let mut number = 0;
    each_paragraph(&section.paragraphs, &mut |_| number += 1);
    number
}

/// What the layout of the screen says about the lines of one paragraph.
struct LinesOfParagraph {
    lines: Vec<LineSeg>,
    marks: u16,
    old: Option<Vec<i32>>,
    spaces: Vec<(u32, SpaceMetric)>,
    corrected: Vec<(u32, i16)>,
}

struct LinesOfSection {
    section: usize,
    other_seals: Vec<usize>,
    paragraphs: Vec<LinesOfParagraph>,
    heights: Vec<(u32, Vec<u32>)>,
}

/// The lines and the heights of the sections with a state of the screen. The load of a file corrects the lines and the
/// heights of other programs, but each such correction of these sections gives other pages than the screen had.
pub(crate) struct LinesOfScreen(Vec<LinesOfSection>);

impl LinesOfScreen {
    pub(crate) fn of(document: &Document) -> Self {
        let sections = document.sections.iter().enumerate();
        let of_section = |(section, content): (usize, &Section)| {
            let mut paragraphs = Vec::new();
            each_paragraph(&content.paragraphs, &mut |para| {
                // Such a line in a HWPX file says that the paragraph has no lines.
                let without_lines =
                    matches!(&para.line_segs[..], [line] if line.is_missing_lineseg_placeholder());
                let lines = (!without_lines).then(|| para.line_segs.clone());
                paragraphs.push(LinesOfParagraph {
                    lines: lines.unwrap_or_default(),
                    marks: marks(para),
                    old: para.source_line_seg_vertical_pos.clone(),
                    spaces: para.layout_space_metrics.clone(),
                    corrected: para.hwp3_saved_space_corrections.clone(),
                });
            });
            let seal = content.raw_provenance.as_ref();
            let state = seal.and_then(|seal| seal.state_of_screen.as_ref());
            LinesOfSection {
                section,
                other_seals: state.map_or_else(Vec::new, |state| state.other_seals.clone()),
                paragraphs,
                heights: heights_of_tables(content),
            }
        };
        let edited = sections.filter(|(_, section)| section.opened_after_edit());
        Self(edited.map(of_section).collect())
    }

    pub(crate) fn put_back(self, document: &mut Document) {
        let hwpx = document.provenance.format == SourceFormat::Hwpx;
        for kept in self.0 {
            let Some(section) = document.sections.get_mut(kept.section) else {
                continue;
            };
            if number_of_paragraphs(section) != kept.paragraphs.len() {
                continue;
            }
            let (mut paragraphs, mut heights) =
                (kept.paragraphs.into_iter(), kept.heights.into_iter());
            let mut other_seals = kept.other_seals.iter().peekable();
            let mut number = 0;
            exclusive::paragraphs(&mut section.paragraphs, &mut |part| match part {
                exclusive::Part::Paragraph(para) => {
                    if let Some(kept) = paragraphs.next() {
                        para.line_segs = kept.lines;
                        mark(para, kept.marks);
                        para.source_line_seg_vertical_pos = kept.old;
                        para.layout_space_metrics = kept.spaces;
                        para.hwp3_saved_space_corrections = kept.corrected;
                    }
                }
                exclusive::Part::Table(table) => {
                    if let Some((height, cells)) = heights.next() {
                        if table.common.height != height {
                            table.sync_ctrl_height(height);
                        }
                        for (cell, height) in table.cells.iter_mut().zip(cells) {
                            cell.height = height;
                        }
                    }
                    let other = other_seals.next_if_eq(&&number).is_some();
                    number += 1;
                    // Nothing has the digest 0. So a later save does not write the old bytes of this table.
                    table.raw_ctrl_seal = Some(match other == hwpx {
                        true => record_digest(&table.common),
                        false => [0; 32],
                    });
                }
                exclusive::Part::Object(_) => {}
            });
        }
    }
}

/// Call this with the copy to save, after the last change of its lines. `edited` has the sections that this session changed.
/// `states` has the tables of each section.
pub(crate) fn keep_state_of_screen(
    screen: &Document,
    file: &mut Document,
    edited: &std::collections::BTreeSet<usize>,
    hwpx: bool,
    states: Vec<StateOfScreen>,
) {
    // Such a file does not get all lines of the copy, and some get the places from the opened file.
    let source_lines = hwpx || file.hwpx_origin_keeps_source_lines();
    let format = if hwpx {
        SourceFormat::Hwpx
    } else {
        SourceFormat::Hwp5
    };
    let other = screen.provenance.format != format || screen.rules_of_screen().is_some();
    let rules = other.then(|| screen.layout_profile().to_bits());
    let sections = screen.sections.iter().zip(&mut file.sections);
    for (number, ((screen, file), state)) in sections.zip(states).enumerate() {
        // A section of a HWP file without an edit of this session has its bytes, and the state from its file.
        let opened_after_edit = screen.opened_after_edit();
        if screen.raw_stream.is_some() && !hwpx {
            if opened_after_edit {
                *file = screen.clone();
            }
            continue;
        }
        let changed = edited.contains(&number) || screen.layout_edited();
        if !(opened_after_edit || changed && screen.raw_stream.is_none()) {
            continue;
        }
        let lines = if source_lines {
            let mut written = file.clone();
            project_exported_body_line_caches(&mut written.paragraphs);
            StateOfScreen::of_lines(screen, &written)
        } else {
            StateOfScreen::of_lines(screen, file)
        };
        // A new document and one of HWPX have no seal.
        let seal = file.raw_provenance.get_or_insert_with(|| SectionSeal {
            always_saved_rules: true,
            ..SectionSeal::default()
        });
        let mut object_letters = Vec::new();
        if !hwpx {
            let mut number = 0;
            each_paragraph(&screen.paragraphs, &mut |paragraph| {
                object_letters.extend(ObjectLetters::of(number, paragraph));
                number += 1;
            });
        }
        seal.state_of_screen = Some(StateOfScreen {
            object_letters,
            rules,
            other_seals: other_seals(screen, hwpx),
            edited_tables: state.edited_tables,
            measured: state.measured,
            rows: state.rows,
            ..lines
        });
    }
}

impl Document {
    /// The layout rules of the screen, if this engine saved the document as a file of another format after an edit.
    pub(super) fn rules_of_screen(&self) -> Option<LayoutCompatibilityProfile> {
        let mut seals =
            (self.sections.iter()).filter_map(|section| section.raw_provenance.as_ref());
        let bits = seals.find_map(|seal| {
            let state = seal.state_of_screen.as_ref()?;
            state.rules.filter(|_| seal.opened_after_edit)
        });
        bits.map(LayoutCompatibilityProfile::from_bits)
    }

    /// Gives this copy, from which a file was written, the same state of the screen as the opened file has. A check after
    /// the save compares the two.
    pub(crate) fn restore_state_as_in(&mut self, opened: &Document) {
        for (section, opened) in self.sections.iter_mut().zip(&opened.sections) {
            // A section with its bytes has the state since it was opened.
            if !opened.opened_after_edit() || section.raw_stream.is_some() {
                continue;
            }
            let seal = section.raw_provenance.as_ref();
            if let Some(state) = seal.and_then(|seal| seal.state_of_screen.clone()) {
                state.restore(section);
            }
        }
    }
}

impl Sections {
    pub(crate) fn decode(bytes: &[u8]) -> Self {
        if bytes.len() > MAX_BYTES {
            return Self::default();
        }
        match serde_json::from_slice::<Envelope>(bytes) {
            Ok(Envelope {
                version: 1,
                sections,
            }) => Self(sections),
            _ => Self::default(),
        }
    }

    /// `None` says that the file needs no such part.
    pub(crate) fn encode(self) -> Result<Option<Vec<u8>>, String> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let envelope = Envelope {
            version: 1,
            sections: self.0,
        };
        let bytes = serde_json::to_vec(&envelope).map_err(|error| error.to_string())?;
        // The document is complete without this part.
        Ok((bytes.len() <= MAX_BYTES).then_some(bytes))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Call this with the number that the section gets in the file, and with its bytes.
    pub(crate) fn keep(
        &mut self,
        document: &Document,
        section: &Section,
        number: usize,
        bytes: &[u8],
    ) {
        let Some(seal) = &section.raw_provenance else {
            return;
        };
        // A section that no screen had gets no part.
        let Some(screen) = seal.state_of_screen.clone() else {
            return;
        };
        let rules_off = section.layout_edited() && document.layout_profile().session_edited();
        if !rules_off && screen == StateOfScreen::default() {
            return;
        }
        self.0.push(EditedSection {
            section: number,
            digest: super::line_seg_tags::section_digest(bytes),
            paragraphs: number_of_paragraphs(section),
            rules_off,
            always_saved_rules: seal.always_saved_rules,
            preserves_source_line_cache: seal.preserves_source_line_cache,
            screen,
        });
    }

    /// Gives a section of a file the state that it had on the screen. `digest` is that of its bytes in the file.
    pub(crate) fn restore(&self, section: &mut Section, number: usize, digest: [u8; 32]) {
        let Some(kept) = self.0.iter().find(|kept| kept.section == number) else {
            return;
        };
        if kept.digest != digest
            || number_of_paragraphs(section) != kept.paragraphs
            || !kept.screen.fits(section, kept.paragraphs)
        {
            return;
        }
        kept.screen.restore(section);
        section.raw_provenance = Some(SectionSeal {
            preserves_source_line_cache: kept.preserves_source_line_cache,
            positions_kept: !kept.rules_off,
            always_saved_rules: kept.always_saved_rules,
            opened_after_edit: true,
            state_of_screen: Some(kept.screen.clone()),
            ..SectionSeal::default()
        });
    }

    /// The same for all sections of a HWP file.
    pub(crate) fn restore_all(&self, sections: &mut [Section]) {
        if self.is_empty() {
            return;
        }
        for (number, section) in sections.iter_mut().enumerate() {
            // The bytes of a section with a history of changes are not the bytes of its text.
            if section.raw_provenance.is_some() {
                continue;
            }
            if let Some(bytes) = &section.raw_stream {
                let digest = super::line_seg_tags::section_digest(bytes);
                self.restore(section, number, digest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each letter for an object uses eight places in the file.
    fn paragraph(text: &str) -> Paragraph {
        let mut place = 0;
        let mut char_offsets = Vec::new();
        for letter in text.chars() {
            char_offsets.push(place);
            place += if letter == OBJECT { 8 } else { 1 };
        }
        Paragraph {
            text: text.into(),
            char_offsets,
            char_count: place + 1,
            ..Paragraph::default()
        }
    }

    /// The paragraph as a file of HWP has it.
    fn without_objects(para: &Paragraph) -> Paragraph {
        let letters = para.text.chars().zip(para.char_offsets.iter().copied());
        let (text, char_offsets) = letters.filter(|(letter, _)| *letter != OBJECT).unzip();
        Paragraph {
            text,
            char_offsets,
            ..para.clone()
        }
    }

    fn restored(letters: &ObjectLetters, file: &Paragraph) -> (String, Vec<u32>) {
        let mut para = file.clone();
        letters.put_into(&mut para);
        (para.text, para.char_offsets)
    }

    #[test]
    fn the_letters_of_objects_return_to_their_places() {
        for text in [
            "\u{FFFC}가나",
            "가\u{FFFC}나",
            "가나\u{FFFC}",
            "\u{FFFC}\u{FFFC}가\u{FFFC}\u{FFFC}나\u{FFFC}",
            "\u{FFFC}",
        ] {
            let screen = paragraph(text);
            let letters = ObjectLetters::of(0, &screen).unwrap();
            let file = without_objects(&screen);
            assert!(!file.text.contains(OBJECT));
            let wanted = (screen.text, screen.char_offsets);
            assert_eq!(restored(&letters, &file), wanted, "{text:?}");
        }
        assert!(ObjectLetters::of(0, &paragraph("가나")).is_none());
    }

    #[test]
    fn wrong_letters_of_objects_change_nothing() {
        let screen = paragraph("가\u{FFFC}나\u{FFFC}다");
        let right = ObjectLetters::of(0, &screen).unwrap();
        let file = without_objects(&screen);
        let same = (file.text.clone(), file.char_offsets.clone());
        let [first, second] = right.letters[..] else {
            panic!("two letters")
        };
        for letters in [
            vec![second, first],
            vec![first, first],
            vec![first, (second.0, first.1)],
            vec![first, (9, second.1)],
            vec![(first.0, file.char_count + 1)],
            vec![(first.0, 0)],
        ] {
            let wrong = ObjectLetters {
                paragraph: 0,
                letters,
            };
            assert_eq!(restored(&wrong, &file), same, "{wrong:?}");
        }
        let mut short = file.clone();
        short.char_offsets.pop();
        let same = (short.text.clone(), short.char_offsets.clone());
        assert_eq!(restored(&right, &short), same);
    }
}
