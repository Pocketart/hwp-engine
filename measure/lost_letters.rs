// Looks for the things of a document that no page shows: letters, numbers, objects and the look of the letters. Makes
// simple edits at some places, and looks again.
//
// It looks for each letter at its own place. So a number that the program adds cannot hide a number that is lost.
//
// `tests/common/nothing_lost.rs` uses it after each command.

use std::collections::{BTreeMap, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};

use rhwp::document_core::TextToTable;
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::{CharShapeRef, Paragraph};
use rhwp::model::shape::ShapeObject;
use rhwp::model::style::{CharShape, UnderlineType};
use rhwp::renderer::layout::CellContext;
use rhwp::renderer::render_tree::{
    BoundingBox, RenderNode, RenderNodeType, TableCellNode, TextRunNode,
};
use rhwp::renderer::TextStyle;
use rhwp::DocumentCore;

/// One of the things that a person sees.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    /// Each character that has ink: all languages, digits, punctuation, symbols and emojis.
    Letter(char),
    /// A whole number, for example `1,234.5`.
    Number(String),
    /// `picture`, `table`, `cell`, `equation`, `note mark` and so on.
    Object(&'static str),
    /// A property of a character, for example `bold`, and its value.
    Look(&'static str, i64),
}

/// How many times each thing occurs.
pub type Things = BTreeMap<Thing, i64>;

/// A paragraph: the section, the paragraph, and then the control, the cell and the paragraph for each level below it.
/// For an object, the last level is the control, `OBJECT` and 0.
type Paragraphs = Vec<(usize, usize, usize)>;
type Spot = (usize, usize, Paragraphs);
/// A cell: the place of the paragraph with its table, and then the control and the cell.
type Cell = (Spot, (usize, usize));

const CAPTION: usize = 65534;
const NOTE: usize = 70_000;
const OBJECT: usize = 80_000;
const CELL: usize = 90_000;
/// The most letters that the number of a note needs, for example `문12） `.
const LONGEST_NUMBER: usize = 12;
const ON_EACH_OTHER: &str = "letters on each other";
/// The sign that fills a line, and the sign for a seal in such a line.
const FILL: char = '\u{f081c}';
const SEAL: char = '\u{f012b}';

/// White space has no ink, and the other signs here show nothing by themselves. Some of them join the parts of an emoji.
fn has_ink(letter: char) -> bool {
    !(letter.is_whitespace()
        || letter.is_control()
        || matches!(
            letter,
            '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ad}' | '\u{fffc}'
        ))
}

/// Signs, and their forms in vertical text.
const SIGNS: [&str; 2] = [
    "(){}[]【】〈〉《》「」『』—―–…~_─",
    "︵︶︷︸︹︺︻︼︿﹀︽︾﹁﹂﹃﹄︱︱︲︙︴︳│",
];

/// Hancom's fonts have some signs at two codes. A page or a file can use the other one. Gives the same code for both.
pub fn one_code(letter: char) -> char {
    let code = match letter as u32 {
        code @ 0xf_0000..=0xf_0fff => code - 0xf_0000 + 0xa000,
        code => code,
    };
    char::from_u32(code).unwrap_or(letter)
}

/// Whether both are the same sign. A page can also show a wide letter with its narrow code.
fn is_same(own: char, shown: char) -> bool {
    let plain = |letter: char| match one_code(letter) as u32 {
        code @ 0xff01..=0xff5e => code - 0xfee0,
        code => code,
    };
    let is_vertical = || {
        (SIGNS[0].chars().zip(SIGNS[1].chars()))
            .any(|(sign, vertical)| vertical == shown && plain(sign) == plain(own))
    };
    own == shown || plain(own) == plain(shown) || !has_ink(own) && !has_ink(shown) || is_vertical()
}

/// The numbers in a text, with their places. A comma, a point or a colon between two digits belongs to the number.
fn numbers_in(text: &[char]) -> Vec<std::ops::Range<usize>> {
    // Unicode has numbers at some codes of the signs in Hancom's fonts.
    let is_sign = |letter: char| matches!(one_code(letter) as u32, 0xa000..=0xafff);
    let digit = |at: usize| (text.get(at)).is_some_and(|one| one.is_numeric() && !is_sign(*one));
    let mut found: Vec<std::ops::Range<usize>> = Vec::new();
    for at in (0..text.len()).filter(|&at| digit(at)) {
        match found.last_mut() {
            Some(last) if last.end == at => last.end = at + 1,
            Some(last) if last.end + 1 == at && matches!(text[last.end], ',' | '.' | ':') => {
                last.end = at + 1
            }
            _ => found.push(at..at + 1),
        }
    }
    found
}

fn add(things: &mut Things, thing: Thing) {
    *things.entry(thing).or_default() += 1;
}

/// The properties of a character that a person sees.
fn looks_of_style(style: &TextStyle) -> [(&'static str, i64); 6] {
    [
        ("bold", i64::from(style.bold)),
        ("italic", i64::from(style.italic)),
        ("underline", style.underline as i64),
        ("strike", i64::from(style.strikethrough)),
        ("color", i64::from(style.color)),
        ("size", (style.font_size * 75.0).round() as i64),
    ]
}

fn looks_of_shape(shape: &CharShape) -> [(&'static str, i64); 6] {
    // A page shows a line through the middle of the letters in the same way as a deleted text.
    let (underline, strike) = match shape.underline_type {
        UnderlineType::Center => (UnderlineType::None, true),
        underline => (underline, shape.strikethrough),
    };
    [
        ("bold", i64::from(shape.bold)),
        ("italic", i64::from(shape.italic)),
        ("underline", underline as i64),
        ("strike", i64::from(strike)),
        ("color", i64::from(shape.text_color)),
        ("size", i64::from(shape.base_size)),
    ]
}

/// A paragraph of the document, or an object in it.
struct Wanted<'a> {
    paragraph: Option<&'a Paragraph>,
    letters: Vec<char>,
    object: &'static str,
    /// The rows and columns of a table, or the row and the column of a cell.
    size: (u16, u16),
    /// The rows of a cell.
    rows: u16,
    /// How many times the pages show each letter, or the object.
    shown: Vec<u32>,
    /// The letters that a page shows with other properties.
    other_look: Vec<&'static str>,
    /// How many objects before the last text the page does not count.
    left_out: usize,
    /// The place after the last text. Pages show a paragraph in its order.
    next: usize,
}

/// The places in the document that the pages must show: all but headers, footers, comments and memos.
struct Places<'a> {
    document: &'a Document,
    wanted: BTreeMap<Spot, Wanted<'a>>,
    elsewhere: Vec<String>,
}

impl<'a> Places<'a> {
    fn of(document: &'a Document) -> Self {
        let mut places = Places {
            document,
            wanted: BTreeMap::new(),
            elsewhere: Vec::new(),
        };
        for (index, section) in document.sections.iter().enumerate() {
            places.paragraphs((index, 0, Vec::new()), &section.paragraphs);
        }
        places
    }

    fn object(&mut self, paragraph: &Spot, control: usize, cell: usize, object: &'static str) {
        let (section, para, mut path) = paragraph.clone();
        path.push((control, OBJECT + cell, 0));
        let wanted = Wanted {
            paragraph: None,
            letters: Vec::new(),
            object,
            size: (0, 0),
            rows: 1,
            shown: vec![0],
            other_look: Vec::new(),
            left_out: 0,
            next: 0,
        };
        self.wanted.insert((section, para, path), wanted);
    }

    fn paragraphs(&mut self, mut spot: Spot, paragraphs: &'a [Paragraph]) {
        for (index, paragraph) in paragraphs.iter().enumerate() {
            match spot.2.last_mut() {
                Some(last) => last.2 = index,
                None => spot.1 = index,
            }
            let letters: Vec<char> = paragraph.text.chars().collect();
            let wanted = Wanted {
                paragraph: Some(paragraph),
                shown: vec![0; letters.len()],
                letters,
                object: "",
                size: (0, 0),
                rows: 1,
                other_look: Vec::new(),
                left_out: 0,
                next: 0,
            };
            self.wanted.insert(spot.clone(), wanted);
            let inner = |control: usize, cell: usize| {
                let mut inner = spot.clone();
                inner.2.push((control, cell, 0));
                inner
            };
            for (number, control) in paragraph.controls.iter().enumerate() {
                let caption = match control {
                    Control::Table(table) => {
                        self.object(&spot, number, 0, "table");
                        let mut itself = spot.clone();
                        itself.2.push((number, OBJECT, 0));
                        self.wanted.get_mut(&itself).unwrap().size =
                            (table.row_count, table.col_count);
                        for (cell, content) in table.cells.iter().enumerate() {
                            self.object(&spot, number, CELL + cell, "cell");
                            let mut itself = spot.clone();
                            itself.2.push((number, OBJECT + CELL + cell, 0));
                            let wanted = self.wanted.get_mut(&itself).unwrap();
                            (wanted.size, wanted.rows) =
                                ((content.row, content.col), content.row_span);
                            self.paragraphs(inner(number, cell), &content.paragraphs);
                        }
                        &table.caption
                    }
                    Control::Picture(picture) => {
                        self.object(&spot, number, 0, "picture");
                        &picture.caption
                    }
                    Control::Shape(shape) => {
                        self.object(&spot, number, 0, name_of_shape(shape));
                        self.shape(shape, &mut 0, &inner, number);
                        &None
                    }
                    Control::Footnote(note) => {
                        self.object(&spot, number, 0, "note mark");
                        self.paragraphs(inner(number, NOTE), &note.paragraphs);
                        &None
                    }
                    Control::Endnote(note) => {
                        self.object(&spot, number, 0, "note mark");
                        self.paragraphs(inner(number, NOTE), &note.paragraphs);
                        &None
                    }
                    Control::Equation(_) => {
                        self.object(&spot, number, 0, "equation");
                        &None
                    }
                    Control::Form(_) => {
                        self.object(&spot, number, 0, "form");
                        &None
                    }
                    Control::CharOverlap(_) => {
                        self.object(&spot, number, 0, ON_EACH_OTHER);
                        &None
                    }
                    _ => &None,
                };
                if let Some(caption) = caption {
                    self.paragraphs(inner(number, CAPTION), &caption.paragraphs);
                }
            }
        }
    }

    fn shape(
        &mut self,
        shape: &'a ShapeObject,
        boxes: &mut usize,
        inner: &impl Fn(usize, usize) -> Spot,
        number: usize,
    ) {
        if let Some(drawing) = shape.drawing() {
            if let Some(text) = &drawing.text_box {
                self.paragraphs(inner(number, *boxes), &text.paragraphs);
                *boxes += 1;
            }
            if let Some(caption) = &drawing.caption {
                self.paragraphs(inner(number, CAPTION), &caption.paragraphs);
            }
        }
        match shape {
            ShapeObject::Group(group) => {
                for child in &group.children {
                    self.shape(child, boxes, inner, number);
                }
            }
            ShapeObject::Picture(picture) => {
                if let Some(caption) = &picture.caption {
                    self.paragraphs(inner(number, CAPTION), &caption.paragraphs);
                }
            }
            _ => {}
        }
    }

    /// The format of the letters of a paragraph, with the first letter of each part.
    fn shapes_of(&self, paragraph: &Paragraph) -> Vec<(usize, &'a CharShape)> {
        let all = &self.document.doc_info.char_shapes;
        let part = |one: &CharShapeRef| {
            let at = (paragraph.char_offsets).partition_point(|&offset| offset < one.start_pos);
            Some((at, all.get(one.char_shape_id as usize)?))
        };
        paragraph.char_shapes.iter().filter_map(part).collect()
    }

    /// Takes one text of a page out of the list of things that the pages must still show. Gives `false` if the text is in the
    /// frame of another cell.
    fn see_text(&mut self, text: &Text, frame: Option<Cell>) -> bool {
        let is_in_frame = |spot: &Spot| {
            frame.as_ref().is_none_or(|((section, para, outer), cell)| {
                let own = spot.2.get(outer.len()).map(|own| (own.0, own.1));
                (spot.0, spot.1) == (*section, *para)
                    && spot.2.starts_with(outer)
                    && own == Some(*cell)
            })
        };
        let is_in_its_cell = is_in_frame(&text.spot);
        let own = (self.real_spot(&text.spot)).filter(|_| is_in_its_cell);
        if own.is_some_and(|spot| self.see_text_at(spot, text)) {
            return true;
        }
        let inner = self.spots_in_cells(&text.spot, |wanted| wanted.paragraph.is_some());
        let mut inner = inner.into_iter().filter(is_in_frame);
        inner.any(|spot| self.see_text_at(spot, text)) || is_in_its_cell
    }

    /// The page tree does not name each table around a thing. The text box of a nested table knows its paragraph in the outer
    /// cell, but not the outer cell. A table with one cell, and a table in it, count as one. Gives all places that fit.
    fn spots_in_cells(&self, spot: &Spot, is_kind: impl Fn(&Wanted) -> bool) -> Vec<Spot> {
        let (section, para, path) = spot;
        // The object, and the cell and the paragraph that it is in.
        let end = |path: &Paragraphs| {
            let object = path.last().copied().filter(|step| step.1 >= OBJECT);
            let cell = path.iter().rev().nth(usize::from(object.is_some()));
            cell.map(|cell| (object, cell.1, cell.2))
        };
        let fits = |other: &Spot| {
            let outer = other.2.len().checked_sub(path.len() + 1);
            let is_in_cell = |outer: usize| other.2[outer].2 == *para && other.2.ends_with(path);
            outer.is_some_and(is_in_cell) || other.1 == *para && end(&other.2) == end(path)
        };
        let all = (*section, 0, Vec::new())..(*section + 1, 0, Vec::new());
        let found = (self.wanted.range(all))
            .filter(|(other, wanted)| end(path).is_some() && is_kind(wanted) && fits(other));
        found.map(|(other, _)| other.clone()).collect()
    }

    /// Whether the paragraph at this place has the text.
    fn see_text_at(&mut self, spot: Spot, text: &Text) -> bool {
        let paragraph = self.wanted[&spot].paragraph.unwrap();
        let shapes = self.shapes_of(paragraph);
        let wanted = self.wanted.get_mut(&spot).unwrap();
        if text.start.is_none() && text.letters.contains(&(SEAL, true)) {
            // The program makes such a line as long as the column.
            for (letter, shown) in wanted.letters.iter().zip(&mut wanted.shown) {
                *shown += u32::from(matches!(*letter, FILL | SEAL));
            }
            return true;
        }
        // An object in the line also has a place in the line.
        let mut slots: Vec<usize> = (paragraph.controls.iter())
            .zip(paragraph.control_text_positions())
            .filter(|(control, _)| control.is_logical_inline())
            .map(|(_, at)| at)
            .collect();
        slots.sort_unstable();
        let before = |start: usize| {
            let objects = slots.iter().enumerate();
            objects.filter(|(index, at)| *at + index < start).count()
        };
        let fits = |start: usize, letters: &[(char, bool)]| {
            (letters.iter().enumerate()).all(|(index, (letter, _))| {
                (wanted.letters.get(start + index)).is_some_and(|&own| is_same(own, *letter))
            })
        };
        // The number of a note is in its text, and it can be longer than its place. So the text after it has a later start.
        let numbered = (paragraph.controls.iter()).any(|one| matches!(one, Control::AutoNumber(_)));
        let number = if numbered { LONGEST_NUMBER } else { 0 };
        let near = |start: usize, letters: &[(char, bool)]| {
            let all = ([before(start).saturating_sub(wanted.left_out), before(start)].into_iter())
                .chain(0..=paragraph.controls.len().max(number))
                .filter_map(|objects| start.checked_sub(objects))
                // A line without the white space at its start has an earlier place.
                .chain([start + 1, start + 2])
                .filter(|&start| fits(start, letters));
            // The repeated header row of a table shows a text for the second time.
            let new = |&start: &usize| wanted.shown[start..start + letters.len()].contains(&0);
            all.clone().find(new).or_else(|| all.clone().next())
        };
        let length = text.letters.len();
        let mut letters = &text.letters[..];
        let start = match text.start {
            Some(start) => near(start, letters).or_else(|| {
                // An object in the line can have a letter without ink in the text.
                let skips =
                    (1..length).take_while(|&skip| numbered || !has_ink(letters[skip - 1].0));
                let skip = skips.into_iter().find(|&skip| {
                    let rest = &text.letters[skip..];
                    rest.iter().any(|(letter, _)| has_ink(*letter))
                        && near(start + skip, rest).is_some()
                })?;
                letters = &text.letters[skip..];
                // A note can have a sign after its number, and that sign can be a part of its text.
                let is_number = letters[0].0.is_ascii_punctuation() && letters.len() == 1;
                near(start + skip, letters).filter(|&found| !is_number || found <= start + 1)
            }),
            // The text of a table in a note has no place in its paragraph.
            None => (0..(wanted.letters.len() + 1).saturating_sub(length))
                .find(|&start| wanted.shown[start] == 0 && fits(start, letters)),
        };
        // The numbers of some lines count an object two times. Then the text is the one after the last text, or the first one of
        // its paragraph that no page shows.
        let blank = (text.letters.iter()).take_while(|(letter, _)| !has_ink(*letter));
        let rest = &text.letters[blank.count()..];
        let is_new = |start: usize, length: usize| wanted.shown[start..start + length].contains(&0);
        let first = |mut all: std::ops::Range<usize>| {
            all.find(|&start| fits(start, rest) && !rest.is_empty() && is_new(start, rest.len()))
        };
        let next = (!slots.is_empty())
            .then(|| first(wanted.next..wanted.next + 3))
            .flatten();
        let is_certain = |start: &usize| slots.is_empty() || is_new(*start, letters.len());
        let own = start.filter(is_certain).filter(|_| next.is_none());
        let other = next.or_else(|| {
            own.is_none()
                .then(|| first(0..wanted.letters.len()))
                .flatten()
        });
        let start = if other.is_some() {
            letters = rest;
            other
        } else {
            own.or(start)
        };
        let Some(start) = start else { return false };
        wanted.next = start + letters.len();
        if let Some(own) = text.start.map(|own| own + length - letters.len()) {
            wanted.left_out = before(own).saturating_sub(own.saturating_sub(start));
        }
        for (index, (letter, visible)) in letters.iter().enumerate() {
            if !visible || !has_ink(*letter) {
                continue;
            }
            let at = start + index;
            wanted.shown[at] += 1;
            let Some((_, shape)) = shapes.iter().rev().find(|(from, _)| *from <= at) else {
                continue;
            };
            for (&(look, shown), (_, own)) in text.looks.iter().zip(looks_of_shape(shape)) {
                // Each script can have its own part of the size.
                let part = |part: &u8| (own * i64::from(*part) / 100 - shown).abs() < 2;
                if shown != own && !(look == "size" && shape.relative_sizes.iter().any(part)) {
                    wanted.other_look.push(look);
                }
            }
        }
        true
    }

    /// A caption of a picture has the place of a text box.
    fn real_spot(&self, spot: &Spot) -> Option<Spot> {
        if self.wanted.contains_key(spot) {
            return Some(spot.clone());
        }
        let mut spot = spot.clone();
        spot.2.last_mut()?.1 = CAPTION;
        self.wanted.contains_key(&spot).then_some(spot)
    }

    /// Takes one object of a page out of the list, and gives its place. Some objects on a page know their paragraph and their
    /// control, but not each table around them. Then the first one of this kind counts that no page shows yet.
    fn see_object(&mut self, seen: &Seen, tables: &[Option<Spot>]) -> Option<Spot> {
        let is_kind = |wanted: &Wanted| {
            // A page can show only the last rows of a cell.
            let (row, column) = seen.size;
            let rows = wanted.size.0..wanted.size.0.saturating_add(wanted.rows);
            let same = wanted.object == seen.object
                && (seen.table.is_none() || wanted.size.1 == column && rows.contains(&row));
            // The program can show an old object with an equation in it as an equation.
            let equation = (wanted.object, seen.object) == ("chart", "equation");
            same || equation || is_drawn(wanted.object) && is_drawn(seen.object)
        };
        let mut spot = seen.spot.clone();
        if let Some(table) = seen.table {
            // A cell has the place of its table.
            let (section, para, mut path) = tables[table].clone()?;
            path.last_mut()?.1 = spot.2.last()?.1;
            spot = (section, para, path);
        }
        let control = spot.2.last().map(|last| last.0);
        // A drawn object in a text box can have the paragraph of the box.
        let own = self.wanted.get(&spot);
        let is_other = own.is_none_or(|own| own.shown[0] > 0 || !is_kind(own));
        if spot.2.len() == 1 && is_drawn(seen.object) && is_other {
            let paragraph = (spot.0, spot.1, Vec::new())..(spot.0, spot.1 + 1, Vec::new());
            let inner = (self.wanted.range_mut(paragraph)).find(|(other, wanted)| {
                other.2.len() > 1
                    && other.2.last().map(|last| last.0) == control
                    && wanted.object == seen.object
                    && wanted.shown[0] == 0
            });
            if let Some((found, wanted)) = inner {
                wanted.shown[0] += 1;
                return Some(found.clone());
            }
        }
        // All equations of a text box have the number of the first one.
        let again = |wanted: &Wanted| seen.object == "equation" && wanted.shown[0] > 0;
        if let Some(wanted) = (self.wanted.get_mut(&spot)).filter(|one| is_kind(one) && !again(one))
        {
            wanted.shown[0] += 1;
            if seen.object != "table" || wanted.size == seen.size {
                return Some(spot);
            }
            // A table with one cell shows the tables in its cell, and they have the place of the outer one.
            let mut cell = spot.clone();
            cell.2.last_mut()?.1 = OBJECT + CELL;
            if let Some(cell) = self.wanted.get_mut(&cell) {
                cell.shown[0] += 1;
            }
            let level = spot.2.len() - 1;
            let control = spot.2[level].0;
            spot.2.truncate(level);
            let inner = (self.wanted.range_mut(spot.clone()..))
                .take_while(|(other, _)| {
                    (other.0, other.1) == (spot.0, spot.1) && other.2.starts_with(&spot.2)
                })
                .filter(|(other, wanted)| {
                    wanted.object == "table"
                        && wanted.size == seen.size
                        && other.2[level].0 == control
                })
                .min_by_key(|(_, wanted)| wanted.shown[0] > 0);
            let (found, wanted) = inner?;
            wanted.shown[0] += 1;
            return Some(found.clone());
        }
        if seen.table.is_some() {
            return None;
        }
        let is_new = |wanted: &Wanted| is_kind(wanted) && wanted.shown[0] == 0;
        if let Some(found) = self.spots_in_cells(&spot, is_new).into_iter().next() {
            self.wanted.get_mut(&found)?.shown[0] += 1;
            return Some(found);
        }
        let around = &spot.2[..spot.2.len() - 1];
        let first = (spot.0, spot.1, Vec::new());
        let end = (spot.0, spot.1 + 1, Vec::new());
        let found = (self.wanted.range_mut(first..end))
            .filter(|(_, wanted)| is_kind(wanted) && wanted.shown[0] == 0)
            .min_by_key(|(other, wanted)| {
                let (last, inner) = other.2.split_last().unwrap();
                (
                    wanted.size != seen.size,
                    inner != around,
                    !inner.starts_with(around),
                    Some(last.0) != control,
                )
            });
        let found = match found {
            None if seen.object == "note mark" => {
                // In a cell, the mark of a note has only the number of the paragraph in the cell.
                let section = (spot.0, 0, Vec::new())..(spot.0 + 1, 0, Vec::new());
                (self.wanted.range_mut(section)).find(|(other, wanted)| {
                    let (last, inner) = other.2.split_last().unwrap_or((&(0, 0, 0), &[]));
                    wanted.object == "note mark"
                        && wanted.shown[0] == 0
                        && Some(last.0) == control
                        && inner.last().is_some_and(|step| step.2 == spot.1)
                })
            }
            None if seen.object == "table" => {
                // A table in a text box can have the place of the box.
                let section = (spot.0, 0, Vec::new())..(spot.0 + 1, 0, Vec::new());
                (self.wanted.range_mut(section)).find(|(other, wanted)| {
                    let Some(outer) = other.2.len().checked_sub(2) else {
                        return false;
                    };
                    is_kind(wanted)
                        && wanted.size == seen.size
                        && wanted.shown[0] == 0
                        && Some(other.2[outer].0) == control
                        && other.2[..outer].ends_with(around)
                })
            }
            found => found,
        };
        let (found, wanted) = found?;
        wanted.shown[0] += 1;
        Some(found.clone())
    }

    /// A table with one cell, in a table with one cell, has no place of its own on a page. It is there if a page shows a thing in it.
    fn see_tables_in_one_cell(&mut self) {
        let mut found = Vec::new();
        for ((section, para, path), _) in
            (self.wanted.iter()).filter(|(_, wanted)| wanted.shown.iter().any(|shown| *shown > 0))
        {
            for depth in 1..path.len() {
                let place = |depth: usize, thing: usize| {
                    let path = [&path[..depth], &[(path[depth].0, thing, 0)]].concat();
                    (*section, *para, path)
                };
                let has_one_cell = |depth: usize, is_shown: bool| {
                    let table = self.wanted.get(&place(depth, OBJECT));
                    table.is_some_and(|one| one.size == (1, 1) && (one.shown[0] > 0) == is_shown)
                };
                if has_one_cell(depth - 1, true) && has_one_cell(depth, false) {
                    found.extend([place(depth, OBJECT), place(depth, OBJECT + CELL)]);
                }
            }
        }
        for spot in found {
            self.wanted.get_mut(&spot).unwrap().shown[0] += 1;
        }
    }

    /// What the document has and the pages do not show.
    fn hidden(&self) -> Things {
        let mut hidden = Things::new();
        for wanted in self.wanted.values() {
            if wanted.paragraph.is_none() {
                if wanted.shown[0] == 0 {
                    add(&mut hidden, Thing::Object(wanted.object));
                }
                continue;
            }
            for (letter, shown) in wanted.letters.iter().zip(&wanted.shown) {
                if *shown == 0 && has_ink(*letter) {
                    add(&mut hidden, Thing::Letter(one_code(*letter)));
                }
            }
            for range in numbers_in(&wanted.letters) {
                let mut shown = range.clone().map(|at| wanted.shown[at]);
                if shown.any(|shown| shown == 0) {
                    add(
                        &mut hidden,
                        Thing::Number(wanted.letters[range].iter().collect()),
                    );
                }
            }
            for look in &wanted.other_look {
                add(&mut hidden, Thing::Look(look, 0));
            }
        }
        hidden
    }
}

fn is_drawn(object: &str) -> bool {
    matches!(object, "picture" | "shape" | "group" | "chart")
}

fn name_of_shape(shape: &ShapeObject) -> &'static str {
    match shape {
        ShapeObject::Group(_) => "group",
        ShapeObject::Picture(_) => "picture",
        ShapeObject::Ole(_) | ShapeObject::Chart(_) => "chart",
        _ => "shape",
    }
}

/// A text on a page, with its place in the document.
struct Text {
    spot: Spot,
    /// The cell around it: the number of its table in the list of the page, and the number of the cell.
    frame: Option<(usize, usize)>,
    /// The place in the line, where an object in the line counts as one letter.
    start: Option<usize>,
    /// The letters, and whether a person can see them.
    letters: Vec<(char, bool)>,
    looks: [(&'static str, i64); 6],
}

/// An object on a page, with its place in the document.
struct Seen {
    spot: Spot,
    object: &'static str,
    /// For a cell: the number of its table in the list of the page.
    table: Option<usize>,
    /// The rows and columns of a table, or the row and the column of a cell.
    size: (u16, u16),
}

/// What a page shows.
#[derive(Default)]
pub struct Page {
    texts: Vec<Text>,
    objects: Vec<Seen>,
    /// All things on it, also those that the program adds: numbers of pages and lists, headers and footers.
    pub all: Things,
}

impl Page {
    /// Each text that a person sees, with its place in the document. So an amount in another cell is another row. The place
    /// has no numbers of controls, because a file can have the controls of a paragraph in another order.
    pub fn places(&self) -> Vec<String> {
        let mut places: BTreeMap<(&Spot, Option<usize>), String> = BTreeMap::new();
        for text in &self.texts {
            let seen = text.letters.iter().filter(|(_, visible)| *visible);
            (places.entry((&text.spot, text.start)).or_default())
                .extend(seen.map(|(letter, _)| one_code(*letter)));
        }
        let mut rows: Vec<(&Spot, String)> = Vec::new();
        for ((spot, _), text) in places {
            match rows.last_mut().filter(|(last, _)| *last == spot) {
                Some((_, row)) => *row += &text,
                None => rows.push((spot, text)),
            }
        }
        rows.retain(|(_, text)| text.chars().any(has_ink));
        let row = |(spot, text): (&Spot, String)| {
            let (section, para, path) = spot;
            let cells: Vec<_> = path.iter().map(|(_, cell, para)| (cell, para)).collect();
            format!("{section}/{para} {cells:?}: {text}")
        };
        rows.into_iter().map(row).collect()
    }
}

/// The part of a page where a person sees something.
#[derive(Clone, Copy)]
struct Window {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl Window {
    const ALL: Window = Window {
        left: f64::NEG_INFINITY,
        right: f64::INFINITY,
        top: f64::NEG_INFINITY,
        bottom: f64::INFINITY,
    };

    fn inside(self, area: &BoundingBox) -> Self {
        Window {
            left: self.left.max(area.x),
            right: self.right.min(area.x + area.width),
            top: self.top.max(area.y),
            bottom: self.bottom.min(area.y + area.height),
        }
    }

    fn has(&self, x: f64, y: f64) -> bool {
        x > self.left - 1.0 && x < self.right + 1.0 && y > self.top - 1.0 && y < self.bottom + 1.0
    }

    /// Whether a person sees a part of this area. A line has no height.
    fn touches(&self, area: &BoundingBox) -> bool {
        area.x < self.right + 1.0
            && area.x + area.width > self.left - 1.0
            && area.y < self.bottom + 1.0
            && area.y + area.height > self.top - 1.0
    }
}

/// What is around a part of a page.
#[derive(Clone)]
struct Around {
    window: Window,
    /// This part of the page shows the document, and not a header, a footer or the master page.
    own: bool,
    /// The number of the table in the list of the page.
    table: Option<usize>,
    /// The number of this table, and the number of the cell.
    cell: Option<(usize, usize)>,
    /// The cells of the table that are on the wrong side of another cell.
    not_in_order: Vec<(u16, u16)>,
    /// The place of the group around it.
    group: Option<Spot>,
}

/// The cells of a table whose middle is not before the next columns and the next rows.
fn cells_not_in_order(table: &RenderNode) -> Vec<(u16, u16)> {
    let cells = || {
        (table.children.iter()).filter_map(|child| match &child.node_type {
            RenderNodeType::TableCell(cell) => Some((cell, &child.bbox)),
            _ => None,
        })
    };
    // Where the first of the columns, or rows, from this one on starts.
    let first = |start: &dyn Fn(&TableCellNode, &BoundingBox) -> (u16, f64)| {
        let all: Vec<(u16, f64)> = cells().map(|(cell, area)| start(cell, area)).collect();
        let count = all
            .iter()
            .map(|(at, _)| *at as usize + 1)
            .max()
            .unwrap_or(0);
        let mut first = vec![f64::INFINITY; count + 1];
        for (at, edge) in all {
            first[at as usize] = first[at as usize].min(edge);
        }
        for at in (0..count).rev() {
            first[at] = first[at].min(first[at + 1]);
        }
        first
    };
    let (left, top) = (
        first(&|cell, area| (cell.col, area.x)),
        first(&|cell, area| (cell.row, area.y)),
    );
    let after = |first: &[f64], at: u16| first.get(at as usize).copied().unwrap_or(f64::INFINITY);
    let wrong = |(cell, area): &(&TableCellNode, &BoundingBox)| {
        after(&left, cell.col + cell.col_span) < area.x + area.width / 2.0 - 1.0
            || after(&top, cell.row + cell.row_span) < area.y + area.height / 2.0 - 1.0
    };
    cells()
        .filter(wrong)
        .map(|(cell, _)| (cell.row, cell.col))
        .collect()
}

struct Reader<'a> {
    doc: &'a DocumentCore,
    number: u32,
    visible: bool,
    page: Page,
    /// The places of the notes that this page has.
    notes: HashMap<(usize, usize), Option<Spot>>,
}

impl Reader<'_> {
    /// The place of a paragraph. The paragraphs of notes have numbers that no paragraph of the body has.
    fn spot(&mut self, section: usize, para: usize, path: Paragraphs) -> Option<Spot> {
        let body = self.doc.document().sections.get(section);
        if para < body.map_or(0, |section| section.paragraphs.len()) {
            return Some((section, para, path));
        }
        let doc = self.doc;
        let number = self.number;
        let note = self.notes.entry((section, para)).or_insert_with(|| {
            let (answer, inner) = if para > usize::MAX / 2 {
                let answer = doc.get_page_footnote_info_native(number, section).ok()?;
                (answer, Some(usize::MAX - 2000 - para))
            } else {
                (doc.get_endnote_source_at_native(section, para).ok()?, None)
            };
            let answer: serde_json::Value = serde_json::from_str(&answer).ok()?;
            let read = |value: &serde_json::Value, name: &str| Some(value[name].as_u64()? as usize);
            let mut path = Vec::new();
            for step in answer["notePath"].as_array()? {
                let control = read(step, "controlIndex")?;
                path.push((
                    control,
                    read(step, "cellIndex")?,
                    read(step, "cellParaIndex")?,
                ));
            }
            let inner = inner.or_else(|| read(&answer, "noteParaIdx"))?;
            path.push((read(&answer, "noteControlIdx")?, NOTE, inner));
            Some((
                read(&answer, "sectionIdx")?,
                read(&answer, "paraIdx")?,
                path,
            ))
        });
        let Some((section, para, mut all)) = note.clone() else {
            // In a nested table, a text box can have the number of its paragraph in the outer cell.
            return Some((section, para, path));
        };
        all.extend(path);
        Some((section, para, all))
    }

    fn object(
        &mut self,
        object: &'static str,
        place: (Option<usize>, Option<usize>, Option<usize>),
        path: Paragraphs,
        cell: usize,
    ) {
        let (Some(section), Some(para), Some(control)) = place else {
            return;
        };
        if let Some(mut spot) = self.spot(section, para, path) {
            spot.2.push((control, OBJECT + cell, 0));
            self.page.objects.push(Seen {
                spot,
                object,
                table: None,
                size: (0, 0),
            });
        }
    }

    fn text(&mut self, run: &TextRunNode, area: &BoundingBox, around: &Around) {
        let (window, own) = (around.window, around.own);
        let count = run.text.chars().count();
        let middle = area.y + area.height / 2.0;
        let edges = run
            .layout_positions
            .as_ref()
            .filter(|edges| edges.len() == count + 1);
        let letters = run.text.chars().enumerate().map(|(index, letter)| {
            let x = match edges {
                _ if run.is_vertical || run.rotation != 0.0 => area.x + area.width / 2.0,
                Some(edges) => area.x + (edges[index] + edges[index + 1]) / 2.0,
                None => {
                    // The space between two letters comes after the letter.
                    let step = area.width / count as f64;
                    area.x + step * index as f64 + step.min(run.style.font_size) / 2.0
                }
            };
            (letter, window.has(x, middle))
        });
        let letters: Vec<(char, bool)> = letters.collect();
        let looks = looks_of_style(&run.style);
        for (letter, _) in letters
            .iter()
            .filter(|(letter, visible)| *visible && has_ink(*letter))
        {
            add(&mut self.page.all, Thing::Letter(one_code(*letter)));
            for (look, value) in looks {
                add(&mut self.page.all, Thing::Look(look, value));
            }
        }
        if !own {
            return;
        }
        let path = path_of(&run.cell_context);
        let para =
            (run.cell_context.as_ref()).map_or(run.para_index, |cell| Some(cell.parent_para_index));
        let (Some(section), Some(para)) = (run.section_index, para) else {
            return;
        };
        let in_note_table = para > usize::MAX / 2 && !path.is_empty();
        let is_fill = letters.contains(&(SEAL, true));
        if run.char_start.is_none() && !in_note_table && !is_fill {
            return;
        }
        let spot = self.spot(section, para, path);
        let Some(spot) = spot.filter(|_| !letters.is_empty()) else {
            return;
        };
        self.page.texts.push(Text {
            spot,
            frame: around.cell,
            start: run.char_start,
            letters,
            looks,
        });
    }

    fn read(&mut self, node: &RenderNode, mut around: Around) {
        let (area, window, own) = (&node.bbox, around.window, around.own);
        let seen = window.touches(area);
        let place = |section, para, control| (section, para, control);
        let count = self.page.objects.len();
        if let RenderNodeType::Table(_) = &node.node_type {
            // The cells of a table that no person sees are not cells of the table around it.
            (around.table, around.cell) = (None, None);
        }
        match &node.node_type {
            RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage => {
                around.own = false
            }
            RenderNodeType::TextLine(_) => self.numbers(node, window),
            RenderNodeType::TextRun(run) => {
                self.text(run, area, &around);
                if run.char_overlap.is_some() && own && seen {
                    self.overlap(run);
                }
            }
            RenderNodeType::TableCell(cell) => {
                let at = (cell.row, cell.col);
                let index = cell.model_cell_index.map(|index| index as usize);
                if let (Some(table), Some(index)) = (around.table, index) {
                    around.cell = Some((table, index));
                    if seen && !around.not_in_order.contains(&at) {
                        self.page.objects.push(Seen {
                            spot: (0, 0, vec![(0, OBJECT + CELL + index, 0)]),
                            object: "cell",
                            table: Some(table),
                            size: at,
                        });
                    }
                }
                if cell.clip && self.visible {
                    around.window = window.inside(area);
                }
            }
            _ if !own || !seen => {}
            RenderNodeType::Table(table) => {
                // The place of a table in a cell has the table itself as its last level.
                let (mut path, mut control) = (path_of(&table.cell_context), table.control_index);
                let cell = table.cell_context.as_ref();
                let para = cell.map_or(table.para_index, |cell| Some(cell.parent_para_index));
                if let Some(last) = path.pop() {
                    control = Some(last.0);
                }
                self.object("table", place(table.section_index, para, control), path, 0);
                if let Some(seen) = self.page.objects.get_mut(count) {
                    seen.size = (table.row_count, table.col_count);
                    around.table = Some(count);
                    around.not_in_order = cells_not_in_order(node);
                }
            }
            RenderNodeType::Image(node) => {
                let path = match node.cell_context {
                    Some(_) => path_of(&node.cell_context),
                    None => one_level(
                        node.outer_table_control_index,
                        node.cell_index,
                        node.cell_para_index,
                    ),
                };
                let place = place(node.section_index, node.para_index, node.control_index);
                self.object("picture", place, path, 0);
            }
            RenderNodeType::Equation(node) => {
                let path = one_level(Some(0), node.cell_index, node.cell_para_index);
                let place = place(node.section_index, node.para_index, node.control_index);
                self.object("equation", place, path, 0);
            }
            RenderNodeType::FormObject(node) => {
                let (para, path) = match node.cell_location {
                    Some((para, control, cell, inner)) => (para, vec![(control, cell, inner)]),
                    None => (node.para_index, Vec::new()),
                };
                let place = place(
                    Some(node.section_index),
                    Some(para),
                    Some(node.control_index),
                );
                self.object("form", place, path, 0);
            }
            RenderNodeType::FootnoteMarker(node) => {
                let path = node
                    .source_run
                    .as_ref()
                    .map(|run| path_of(&run.cell_context));
                let place = place(
                    Some(node.section_index),
                    Some(node.para_index),
                    Some(node.control_index),
                );
                self.object("note mark", place, path.unwrap_or_default(), 0);
            }
            RenderNodeType::Group(node) => {
                let place = place(node.section_index, node.para_index, node.control_index);
                self.object("group", place, path_of(&node.cell_context), 0);
            }
            RenderNodeType::Line(node) => {
                let path = one_level(
                    node.outer_table_control_index,
                    node.cell_index,
                    node.cell_para_index,
                );
                self.object(
                    "shape",
                    place(node.section_index, node.para_index, node.control_index),
                    path,
                    0,
                );
            }
            RenderNodeType::Rectangle(node) => {
                let path = one_level(
                    node.outer_table_control_index,
                    node.cell_index,
                    node.cell_para_index,
                );
                self.object(
                    "shape",
                    place(node.section_index, node.para_index, node.control_index),
                    path,
                    0,
                );
            }
            RenderNodeType::Ellipse(node) => {
                let path = one_level(
                    node.outer_table_control_index,
                    node.cell_index,
                    node.cell_para_index,
                );
                self.object(
                    "shape",
                    place(node.section_index, node.para_index, node.control_index),
                    path,
                    0,
                );
            }
            RenderNodeType::Path(node) => {
                let path = one_level(
                    node.outer_table_control_index,
                    node.cell_index,
                    node.cell_para_index,
                );
                self.object(
                    "shape",
                    place(node.section_index, node.para_index, node.control_index),
                    path,
                    0,
                );
            }
            RenderNodeType::Placeholder(node) => {
                if let Some(one) = &node.control_ref {
                    let place = place(
                        Some(one.section_index),
                        Some(one.para_index),
                        Some(one.control_index),
                    );
                    self.object("chart", place, path_of(&node.cell_context), 0);
                }
            }
            RenderNodeType::RawSvg(node) => {
                if let Some(one) = &node.control_ref {
                    let place = place(
                        Some(one.section_index),
                        Some(one.para_index),
                        Some(one.control_index),
                    );
                    self.object("chart", place, path_of(&node.cell_context), 0);
                }
            }
            _ => {}
        }
        // The parts of a group have the place of the group.
        if let Some(one) = self
            .page
            .objects
            .get(count)
            .filter(|one| is_drawn(one.object))
        {
            if around.group.as_ref() == Some(&one.spot) {
                self.page.objects.pop();
            } else if let RenderNodeType::Group(_) = &node.node_type {
                around.group = Some(one.spot.clone());
            }
        }
        for child in &node.children {
            self.read(child, around.clone());
        }
    }

    /// The letters on each other have the place of their object in the line.
    fn overlap(&mut self, run: &TextRunNode) {
        let para =
            (run.cell_context.as_ref()).map_or(run.para_index, |cell| Some(cell.parent_para_index));
        let (Some(section), Some(para)) = (run.section_index, para) else {
            return;
        };
        if let Some(mut spot) = self.spot(section, para, path_of(&run.cell_context)) {
            spot.2.push((usize::MAX, OBJECT, 0));
            self.page.objects.push(Seen {
                spot,
                object: ON_EACH_OTHER,
                table: None,
                size: (0, 0),
            });
        }
    }

    /// The whole numbers of a line, also those that the program adds.
    fn numbers(&mut self, line: &RenderNode, window: Window) {
        fn letters(out: &mut Vec<char>, node: &RenderNode, window: &Window) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if window.touches(&node.bbox) {
                    out.extend(run.display_or_text().chars());
                }
            }
            node.children
                .iter()
                .for_each(|child| letters(out, child, window));
        }
        let mut text = Vec::new();
        line.children
            .iter()
            .for_each(|child| letters(&mut text, child, &window));
        for range in numbers_in(&text) {
            add(
                &mut self.page.all,
                Thing::Number(text[range].iter().collect()),
            );
        }
    }
}

fn path_of(cell: &Option<CellContext>) -> Paragraphs {
    let steps = cell.iter().flat_map(|cell| &cell.path);
    steps
        .map(|step| (step.control_index, step.cell_index, step.cell_para_index))
        .collect()
}

fn one_level(control: Option<usize>, cell: Option<usize>, para: Option<usize>) -> Paragraphs {
    match (control, cell, para) {
        (Some(control), Some(cell), Some(para)) => vec![(control, cell, para)],
        _ => Vec::new(),
    }
}

/// What each page shows. With `visible`, a thing outside the paper or outside its cell does not count.
pub fn of_each_page(doc: &DocumentCore, visible: bool) -> Vec<Page> {
    let page = |number| {
        let mut reader = Reader {
            doc,
            number,
            visible,
            page: Page::default(),
            notes: HashMap::new(),
        };
        if let Ok(tree) = doc.build_page_render_tree(number) {
            let all = Window::ALL;
            let window = if visible {
                all.inside(&tree.root.bbox)
            } else {
                all
            };
            let around = Around {
                window,
                own: true,
                table: None,
                cell: None,
                not_in_order: Vec::new(),
                group: None,
            };
            reader.read(&tree.root, around);
        }
        reader.page
    };
    (0..doc.page_count()).map(page).collect()
}

fn places_on<'a>(doc: &'a DocumentCore, pages: &[Page]) -> Places<'a> {
    let mut places = Places::of(doc.document());
    for (number, page) in pages.iter().enumerate() {
        let mut tables = Vec::new();
        for object in &page.objects {
            let spot = places.see_object(object, &tables);
            if spot.is_none() && object.object == "cell" {
                let (cell, table) = (object.size, &tables[object.table.unwrap()]);
                let text = format!("page {number}: the cell {cell:?} of the table {table:?}");
                places.elsewhere.push(text);
            }
            tables.push(spot);
        }
        for text in &page.texts {
            let frame = text.frame.and_then(|(table, cell)| {
                let (section, para, mut path) = tables[table].clone()?;
                let control = path.pop()?.0;
                Some(((section, para, path), (control, cell)))
            });
            if !places.see_text(text, frame) {
                let letters: String = text.letters.iter().map(|(letter, _)| letter).collect();
                let (spot, frame) = (&text.spot, text.frame.unwrap());
                let table = &tables[frame.0];
                let text = format!(
                    "page {number}: {spot:?} {letters:?} is in cell {} of {table:?}",
                    frame.1
                );
                places.elsewhere.push(text);
            }
        }
    }
    places.see_tables_in_one_cell();
    places
}

/// The texts in the frame of another cell, and the cells that are not in the order of the rows and columns.
pub fn elsewhere(doc: &DocumentCore) -> Vec<String> {
    elsewhere_on(doc, &of_each_page(doc, true))
}

/// The same, for pages that are already there.
pub fn elsewhere_on(doc: &DocumentCore, pages: &[Page]) -> Vec<String> {
    places_on(doc, pages).elsewhere
}

/// What the document has and no page shows, and the letters that a page shows with another look.
pub fn hidden(doc: &DocumentCore, visible: bool) -> Things {
    hidden_from(doc, &of_each_page(doc, visible))
}

/// The same, for pages that are already there.
pub fn hidden_from(doc: &DocumentCore, pages: &[Page]) -> Things {
    places_on(doc, pages).hidden()
}

/// All that the document has: letters, numbers, objects, and the look of each letter.
pub fn of_document(doc: &DocumentCore) -> Things {
    let places = Places::of(doc.document());
    let mut things = places.hidden();
    for wanted in places.wanted.values() {
        let Some(paragraph) = wanted.paragraph else {
            continue;
        };
        let shapes = places.shapes_of(paragraph);
        for (at, _) in (wanted.letters.iter().enumerate()).filter(|(_, letter)| has_ink(**letter)) {
            let shape = shapes.iter().rev().find(|(from, _)| *from <= at);
            for (look, value) in shape
                .map(|(_, shape)| looks_of_shape(shape))
                .into_iter()
                .flatten()
            {
                add(&mut things, Thing::Look(look, value));
            }
        }
    }
    things
}

/// The letters that the pages show too many times, for example in the repeated header row of a table.
pub fn twice(doc: &DocumentCore) -> Things {
    let mut twice = Things::new();
    for wanted in places_on(doc, &of_each_page(doc, false)).wanted.values() {
        for (letter, shown) in wanted.letters.iter().zip(&wanted.shown) {
            if *shown > 1 {
                *twice.entry(Thing::Letter(*letter)).or_default() += i64::from(shown - 1);
            }
        }
    }
    twice
}

/// The characters that have ink, and how many times each one occurs.
fn characters_of_pdf(text: &str) -> Things {
    let mut found = Things::new();
    for letter in text.chars() {
        // Hancom writes some signs with a private code of its fonts, and the dots of a tab as letters.
        let other = matches!(letter as u32, 0xb7 | 0xe000..=0xf8ff | 0xfffe | 0xf_0000..);
        if has_ink(letter) && !other {
            *found.entry(Thing::Letter(letter)).or_default() += 1;
        }
    }
    found
}

/// The text of a PDF of Hancom's program, and where the pages have it.
pub struct Pdf {
    pub pages: usize,
    pub all: i64,
    /// The characters that are on no page.
    pub missing: Things,
    pub on_another_page: i64,
}

/// `text` has the number of the page and a tab at the start of each line.
pub fn compare_with_pdf(pages: &[Page], text: &str) -> Pdf {
    let add_all = |sum: &mut Things, things: &Things| {
        for (thing, count) in things {
            *sum.entry(thing.clone()).or_default() += count;
        }
    };
    let mut pdf: Vec<Things> = Vec::new();
    for line in text.lines() {
        let (page, line) = line.split_once('\t').unwrap();
        pdf.resize(page.parse().unwrap(), Things::new());
        add_all(pdf.last_mut().unwrap(), &characters_of_pdf(line));
    }
    let (mut ours, mut theirs) = (Things::new(), Things::new());
    pages.iter().for_each(|page| add_all(&mut ours, &page.all));
    pdf.iter().for_each(|page| add_all(&mut theirs, page));
    let none = Things::new();
    let on_their_page = pdf.iter().enumerate();
    let not_there: i64 = on_their_page
        .map(|(page, things)| more(pages.get(page).map_or(&none, |page| &page.all), things))
        .sum();
    let missing = rest(&ours, &theirs);
    Pdf {
        pages: pdf.len(),
        all: theirs.values().sum(),
        on_another_page: not_there - missing.values().sum::<i64>(),
        missing,
    }
}

/// How many things of `after` are not in `before`.
pub fn more(before: &Things, after: &Things) -> i64 {
    rest(before, after).values().sum()
}

/// The things of `after` that are not in `before`.
pub fn rest(before: &Things, after: &Things) -> Things {
    let mut rest = after.clone();
    rest.retain(|thing, count| {
        *count -= before.get(thing).copied().unwrap_or(0);
        *count > 0
    });
    rest
}

/// How many of these things are whole numbers.
pub fn numbers(things: &Things) -> i64 {
    let numbers = things
        .iter()
        .filter(|(thing, _)| matches!(thing, Thing::Number(_)));
    numbers.map(|(_, count)| count).sum()
}

/// The paragraphs and objects of which a part is on no page, with their places.
pub fn where_hidden(doc: &DocumentCore) -> Vec<String> {
    let places = places_on(doc, &of_each_page(doc, true));
    let mut found = Vec::new();
    for ((section, para, path), wanted) in &places.wanted {
        let missing = |at: &usize| {
            wanted.shown[*at] == 0
                && wanted
                    .letters
                    .get(*at)
                    .is_none_or(|&letter| has_ink(letter))
        };
        let missing: Vec<usize> = (0..wanted.shown.len()).filter(missing).collect();
        let text: String = match missing.first() {
            Some(_) if wanted.paragraph.is_none() => wanted.object.into(),
            Some(&first) => wanted.letters[first..].iter().take(24).collect(),
            None if wanted.other_look.is_empty() => continue,
            None => format!("other {}", wanted.other_look[0]),
        };
        found.push(format!(
            "{section}/{para} {path:?}: {} of {}, {text}",
            missing.len(),
            wanted.shown.len()
        ));
    }
    found
}

/// The simple edits that each person makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// One letter at the start of a paragraph.
    Letter,
    /// Some words in the middle of a paragraph.
    Words,
    Return,
    /// Backspace at the start of a paragraph.
    Join,
    DeleteParagraph,
    CellLetter,
    CellWords,
    CellReturn,
    CellErase,
    NestedLetter,
    /// This paragraph and the three after it become a table.
    TextToTable,
}

pub const ALL: [Edit; 11] = [
    Edit::Letter,
    Edit::Words,
    Edit::Return,
    Edit::Join,
    Edit::DeleteParagraph,
    Edit::CellLetter,
    Edit::CellWords,
    Edit::CellReturn,
    Edit::CellErase,
    Edit::NestedLetter,
    Edit::TextToTable,
];

const WORDS: &str = "새 글을 여기에 더 씁니다 ";

/// Section, paragraph, and then control, cell and paragraph for each table around the place.
pub type Place = (usize, usize, Vec<(usize, usize, usize)>);

/// All paragraphs in which `edit` is possible.
fn all_places(document: &Document, edit: Edit) -> Vec<Place> {
    let depth = match edit {
        Edit::CellLetter | Edit::CellWords | Edit::CellReturn | Edit::CellErase => 1,
        Edit::NestedLetter => 2,
        _ => 0,
    };
    let mut places = Vec::new();
    for (s, section) in document.sections.iter().enumerate() {
        for (p, paragraph) in section.paragraphs.iter().enumerate() {
            if depth > 0 {
                in_cells(paragraph, depth, &mut Vec::new(), &mut |path| {
                    places.push((s, p, path.to_vec()))
                });
            } else if (edit != Edit::Join || p > 0)
                && (edit != Edit::DeleteParagraph || section.paragraphs.len() > 1)
            {
                places.push((s, p, Vec::new()));
            }
        }
    }
    places
}

fn in_cells(
    paragraph: &Paragraph,
    depth: usize,
    path: &mut Vec<(usize, usize, usize)>,
    found: &mut impl FnMut(&[(usize, usize, usize)]),
) {
    for (c, control) in paragraph.controls.iter().enumerate() {
        let Control::Table(table) = control else {
            continue;
        };
        for (i, cell) in table.cells.iter().enumerate() {
            for (q, inner) in cell.paragraphs.iter().enumerate() {
                path.push((c, i, q));
                if depth == 1 {
                    found(path);
                } else {
                    in_cells(inner, depth - 1, path, found);
                }
                path.pop();
            }
        }
    }
}

/// `count` places, evenly over the document, and the first one.
pub fn places(document: &Document, edit: Edit, count: usize) -> Vec<Place> {
    let all = all_places(document, edit);
    let count = count.min(all.len());
    (0..count)
        .map(|index| all[index * all.len() / count].clone())
        .collect()
}

/// Makes the edit. `None`: the engine does not permit it.
pub fn make(doc: &mut DocumentCore, edit: Edit, (s, p, path): &Place) -> Option<()> {
    let (s, p) = (*s, *p);
    let mut paragraph = doc.document().sections.get(s)?.paragraphs.get(p)?;
    for &(c, i, q) in path {
        let Control::Table(table) = paragraph.controls.get(c)? else {
            return None;
        };
        paragraph = table.cells.get(i)?.paragraphs.get(q)?;
    }
    let length = paragraph.text.chars().count();
    let middle = length / 2;
    if edit == Edit::TextToTable {
        let list = &doc.document().sections[s].paragraphs;
        let last = (p + 3).min(list.len() - 1);
        let command = serde_json::json!({
            "range": {"place": {"section": s, "para": p}, "start": 0, "endPara": last,
                "end": list[last].text.chars().count()},
            "separator": {"kind": "comma"},
        });
        let command: TextToTable = serde_json::from_value(command).ok()?;
        let answer = doc.text_to_table_native(&command).ok()?;
        return answer.contains("\"ok\":true").then_some(());
    }
    if let &[(c, i, q)] = path.as_slice() {
        return match edit {
            Edit::CellLetter => doc.insert_text_in_cell_native(s, p, c, i, q, 0, "가"),
            Edit::CellWords => doc.insert_text_in_cell_native(s, p, c, i, q, middle, WORDS),
            Edit::CellReturn => doc.split_paragraph_in_cell_native(s, p, c, i, q, middle, None),
            Edit::CellErase if length > 0 => {
                doc.delete_text_in_cell_native(s, p, c, i, q, middle, length - middle)
            }
            _ => return None,
        }
        .ok()
        .map(|_| ());
    }
    match edit {
        Edit::Letter => doc.insert_text_native(s, p, 0, "가"),
        Edit::Words => doc.insert_text_native(s, p, middle, WORDS),
        Edit::Return => doc.split_paragraph_native(s, p, middle, None),
        Edit::Join => doc.merge_paragraph_native(s, p),
        Edit::DeleteParagraph => doc.delete_paragraph_native(s, p),
        _ => doc.insert_text_in_cell_by_path(s, p, path, 0, "가"),
    }
    .ok()
    .map(|_| ())
}

pub struct Options {
    pub count: usize,
    pub pages: u32,
    pub visible: bool,
    pub twice: bool,
    pub edits: Vec<Edit>,
}

pub fn check(name: &str, bytes: &[u8], options: &Options, out: &mut Vec<String>) {
    let open = || {
        catch_unwind(|| DocumentCore::from_bytes(bytes).ok())
            .ok()
            .flatten()
    };
    let Some(opened) = open().filter(|doc| doc.page_count() <= options.pages) else {
        return;
    };
    let before = hidden(&opened, options.visible);
    let twice_before = twice(&opened);
    let mut doc = Some(opened);
    for &edit in &options.edits {
        let places = places(
            doc.get_or_insert_with(|| open().unwrap()).document(),
            edit,
            options.count,
        );
        for place in places {
            // Each edit needs the opened document.
            let mut now = doc.take().unwrap_or_else(|| open().unwrap());
            let done = catch_unwind(AssertUnwindSafe(|| {
                if make(&mut now, edit, &place).is_none() {
                    return None;
                }
                let lost = more(&before, &hidden(&now, options.visible));
                let double = more(&twice_before, &twice(&now));
                if lost == 0 {
                    return Some(if double > 0 && options.twice {
                        format!("twice {double} on {} pages", now.page_count())
                    } else {
                        String::new()
                    });
                }
                let again = |bytes: Option<Vec<u8>>| -> String {
                    let Some(doc) = bytes.and_then(|b| DocumentCore::from_bytes(&b).ok()) else {
                        return "no file".into();
                    };
                    format!(
                        "{} on {}",
                        more(&before, &hidden(&doc, options.visible)),
                        doc.page_count()
                    )
                };
                let places = where_hidden(&now);
                Some(format!(
                    "{lost} on {} pages, hwpx {}, hwp {}, {} places {:?}",
                    now.page_count(),
                    again(now.export_hwpx_native().ok()),
                    again(now.export_hwp_with_adapter_snapshot().ok()),
                    places.len(),
                    &places[..places.len().min(3)]
                ))
            }));
            let text = match done {
                Ok(None) => {
                    doc = Some(now);
                    continue;
                }
                Ok(Some(text)) => text,
                Err(_) => "panic".to_string(),
            };
            out.push(if text.is_empty() {
                "ok".to_string()
            } else {
                format!("{name}\t{edit:?} {place:?}\t{text}")
            });
        }
    }
}
