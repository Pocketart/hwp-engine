//! Random edits of all types with a fixed seed. The same seed makes the same edits in each build.

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const PICTURE: &str = "samples/images/san-serif.jpg";

/// Each format of letters that people use, with its name.
pub const FORMATS: [(&str, &str); 14] = [
    ("bold", r#"{"bold":true}"#),
    ("italic", r#"{"italic":true}"#),
    (
        "underline",
        r#"{"underline":true,"underlineType":"Bottom"}"#,
    ),
    ("strikethrough", r#"{"strikethrough":true}"#),
    ("highlight", r##"{"shadeColor":"#ffff00"}"##),
    ("color", r##"{"textColor":"#c00000"}"##),
    ("larger", r#"{"fontSize":2000}"#),
    ("smaller", r#"{"fontSize":700}"#),
    ("known font", r#"{"fontId":0}"#),
    ("new font", r#"{"fontName":"함초롬돋움"}"#),
    ("superscript", r#"{"superscript":true}"#),
    ("narrow", r#"{"ratios":[80,80,80,80,80,80,80]}"#),
    ("spaced", r#"{"spacings":[20,20,20,20,20,20,20]}"#),
    (
        "plain",
        r#"{"bold":false,"italic":false,"underline":false,"strikethrough":false}"#,
    ),
];

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
}

/// The types of an edit. A batch contains several edits of the other types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Letter,
    LocalLetter,
    Erase,
    Text,
    LessText,
    Return,
    Join,
    Format,
    Paragraph,
    Paste,
    DeleteRange,
    Table,
    Picture,
    CellLetter,
    LaterCellLetter,
    CellErase,
    CellText,
    CellReturn,
    CellJoin,
    CellFormat,
    NestedFormat,
    NestedLetter,
    Typing,
    CellTyping,
    NestedTyping,
    Row,
    Column,
    DeleteRow,
    DeleteTable,
    DeletePicture,
    Undo,
    Redo,
    Batch,
}

pub const ALL: [Kind; 33] = [
    Kind::Letter,
    Kind::LocalLetter,
    Kind::Erase,
    Kind::Text,
    Kind::LessText,
    Kind::Return,
    Kind::Join,
    Kind::Format,
    Kind::Paragraph,
    Kind::Paste,
    Kind::DeleteRange,
    Kind::Table,
    Kind::Picture,
    Kind::CellLetter,
    Kind::LaterCellLetter,
    Kind::CellErase,
    Kind::CellText,
    Kind::CellReturn,
    Kind::CellJoin,
    Kind::CellFormat,
    Kind::NestedFormat,
    Kind::NestedLetter,
    Kind::Typing,
    Kind::CellTyping,
    Kind::NestedTyping,
    Kind::Row,
    Kind::Column,
    Kind::DeleteRow,
    Kind::DeleteTable,
    Kind::DeletePicture,
    Kind::Undo,
    Kind::Redo,
    Kind::Batch,
];

/// The letters that a person types one after another.
const WORD: [&str; 6] = ["가", "나", " ", "a", ".", "다"];

/// Section, paragraph, control, cell and paragraph of the cell.
type CellPlace = (usize, usize, usize, usize, usize);

pub struct Editor {
    pub random: Random,
    /// The saved state before each edit, and the edits that were undone.
    undo: Vec<u32>,
    redo: Vec<u32>,
    in_batch: bool,
}

fn length(paragraph: &Paragraph) -> usize {
    paragraph.text.chars().count()
}

impl Editor {
    pub fn new(seed: u64) -> Self {
        Self {
            random: Random(seed),
            undo: Vec::new(),
            redo: Vec::new(),
            in_batch: false,
        }
    }

    /// Makes one edit of one of these types and returns what it did. `None`: the document has no place for them.
    pub fn edit(&mut self, doc: &mut DocumentCore, kinds: &[Kind]) -> Option<String> {
        for _ in 0..200 {
            let kind = kinds[self.random.below(kinds.len())];
            let saved = (!self.in_batch && !matches!(kind, Kind::Undo | Kind::Redo))
                .then(|| doc.save_snapshot_native());
            let done = self.try_edit(doc, kind, kinds);
            if let Some(id) = saved {
                if done.is_some() {
                    self.undo.push(id);
                    self.redo.clear();
                } else {
                    doc.discard_snapshot_native(id);
                }
            }
            if let Some(what) = done {
                return Some(format!("{kind:?} {what}"));
            }
        }
        None
    }

    fn body(&mut self, doc: &DocumentCore, plain: bool) -> Option<(usize, usize, usize)> {
        let sections = &doc.document().sections;
        for _ in 0..40 {
            let section = self.random.below(sections.len());
            let count = sections[section].paragraphs.len();
            if count == 0 {
                continue;
            }
            let paragraph = self.random.below(count);
            let para = &sections[section].paragraphs[paragraph];
            if length(para) > 1 && (!plain || para.controls.is_empty()) {
                return Some((section, paragraph, length(para)));
            }
        }
        None
    }

    fn table(&mut self, doc: &DocumentCore) -> Option<(usize, usize, usize)> {
        let sections = &doc.document().sections;
        let found: Vec<_> = sections
            .iter()
            .enumerate()
            .flat_map(|(s, section)| {
                section
                    .paragraphs
                    .iter()
                    .enumerate()
                    .flat_map(move |(p, para)| {
                        let tables = para.controls.iter().enumerate();
                        tables.filter_map(move |(c, control)| {
                            matches!(control, Control::Table(_)).then_some((s, p, c))
                        })
                    })
            })
            .collect();
        (!found.is_empty()).then(|| found[self.random.below(found.len())])
    }

    fn cell(&mut self, doc: &DocumentCore) -> Option<(CellPlace, usize)> {
        for _ in 0..20 {
            let (s, p, c) = self.table(doc)?;
            let Control::Table(table) = &doc.document().sections[s].paragraphs[p].controls[c]
            else {
                continue;
            };
            if table.cells.is_empty() {
                continue;
            }
            let cell = self.random.below(table.cells.len());
            let paragraphs = &table.cells[cell].paragraphs;
            if paragraphs.is_empty() {
                continue;
            }
            let paragraph = self.random.below(paragraphs.len());
            return Some(((s, p, c, cell, paragraph), length(&paragraphs[paragraph])));
        }
        None
    }

    /// A paragraph in a table in a cell.
    fn nested(
        &mut self,
        doc: &DocumentCore,
    ) -> Option<(usize, usize, Vec<(usize, usize, usize)>, usize)> {
        let mut found = Vec::new();
        for (s, section) in doc.document().sections.iter().enumerate() {
            for (p, para) in section.paragraphs.iter().enumerate() {
                for (c, control) in para.controls.iter().enumerate() {
                    let Control::Table(outer) = control else {
                        continue;
                    };
                    for (i, cell) in outer.cells.iter().enumerate() {
                        for (q, inner) in cell.paragraphs.iter().enumerate() {
                            for (d, control) in inner.controls.iter().enumerate() {
                                if let Control::Table(table) = control {
                                    for (j, cell) in table.cells.iter().enumerate() {
                                        if let Some(para) = cell.paragraphs.first() {
                                            let path = vec![(c, i, q), (d, j, 0)];
                                            found.push((s, p, path, length(para)));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        (!found.is_empty()).then(|| found.swap_remove(self.random.below(found.len())))
    }

    fn try_edit(&mut self, doc: &mut DocumentCore, kind: Kind, kinds: &[Kind]) -> Option<String> {
        match kind {
            Kind::Letter
            | Kind::LocalLetter
            | Kind::Typing
            | Kind::Erase
            | Kind::Text
            | Kind::LessText
            | Kind::Return
            | Kind::Join
            | Kind::Format
            | Kind::Paragraph
            | Kind::Paste
            | Kind::DeleteRange
            | Kind::Table
            | Kind::Picture => self.edit_body(doc, kind),
            Kind::CellLetter
            | Kind::LaterCellLetter
            | Kind::CellTyping
            | Kind::CellErase
            | Kind::CellText
            | Kind::CellReturn
            | Kind::CellJoin
            | Kind::CellFormat => self.edit_cell(doc, kind),
            Kind::NestedLetter => {
                let (s, p, path, length) = self.nested(doc)?;
                let at = self.random.below(length + 1);
                doc.insert_text_in_cell_by_path(s, p, &path, at, "가")
                    .ok()?;
                Some(format!("{s}/{p} {path:?} letter {at}"))
            }
            Kind::NestedTyping => {
                let (s, p, path, length) = self.nested(doc)?;
                let at = self.random.below(length + 1);
                for (index, letter) in WORD.into_iter().enumerate() {
                    if index % 2 == 0 {
                        doc.insert_text_in_cell_by_path(s, p, &path, at + index, letter)
                            .ok()?;
                    } else {
                        doc.replace_text_in_cell_by_path_native_deferred_pagination(
                            s,
                            p,
                            &path,
                            at + index,
                            0,
                            letter,
                        )
                        .ok()?;
                        doc.flush_deferred_pagination();
                    }
                }
                doc.delete_text_in_cell_by_path(s, p, &path, at + WORD.len() - 1, 1)
                    .ok()?;
                Some(format!("{s}/{p} {path:?} letter {at}"))
            }
            Kind::NestedFormat => {
                let (s, p, path, length) = self.nested(doc)?;
                let at = self.random.below(length.max(1));
                let (name, format) = FORMATS[self.random.below(FORMATS.len())];
                let end = (at + 5).min(length);
                doc.apply_char_format_in_cell_by_path(s, p, &path, at, end, format)
                    .ok()?;
                Some(format!("{s}/{p} {path:?} letter {at} {name}"))
            }
            Kind::Row | Kind::Column | Kind::DeleteRow | Kind::DeleteTable => {
                let (s, p, c) = self.table(doc)?;
                let Control::Table(table) = &doc.document().sections[s].paragraphs[p].controls[c]
                else {
                    return None;
                };
                let (rows, columns) = (table.row_count, table.col_count);
                if rows == 0 || columns == 0 || columns > 30 {
                    return None;
                }
                let row = self.random.below(usize::from(rows)) as u16;
                let column = self.random.below(usize::from(columns)) as u16;
                let after = self.random.below(2) == 0;
                match kind {
                    Kind::Row => doc.insert_table_row_native(s, p, c, row, after),
                    Kind::Column => doc.insert_table_column_native(s, p, c, column, after),
                    Kind::DeleteRow if rows > 1 => doc.delete_table_row_native(s, p, c, row),
                    Kind::DeleteTable => doc.delete_table_control_native(s, p, c),
                    _ => return None,
                }
                .ok()?;
                Some(format!("{s}/{p}/{c} row {row} column {column}"))
            }
            Kind::DeletePicture => {
                let sections = &doc.document().sections;
                let mut found = Vec::new();
                for (s, section) in sections.iter().enumerate() {
                    for (p, para) in section.paragraphs.iter().enumerate() {
                        for (c, control) in para.controls.iter().enumerate() {
                            if matches!(control, Control::Picture(_)) {
                                found.push((s, p, c));
                            }
                        }
                    }
                }
                if found.is_empty() {
                    return None;
                }
                let (s, p, c) = found[self.random.below(found.len())];
                doc.delete_picture_control_native(s, p, c).ok()?;
                Some(format!("{s}/{p}/{c}"))
            }
            Kind::Undo if !self.in_batch => {
                let id = self.undo.pop()?;
                let now = doc.save_snapshot_native();
                doc.restore_snapshot_native(id).ok()?;
                self.redo.push(now);
                Some(format!("{} more", self.undo.len()))
            }
            Kind::Redo if !self.in_batch => {
                let id = self.redo.pop()?;
                let now = doc.save_snapshot_native();
                doc.restore_snapshot_native(id).ok()?;
                self.undo.push(now);
                Some(format!("{} more", self.redo.len()))
            }
            Kind::Batch if !self.in_batch => {
                let count = 2 + self.random.below(8);
                doc.begin_batch_native().ok()?;
                self.in_batch = true;
                let done: Vec<_> = (0..count).filter_map(|_| self.edit(doc, kinds)).collect();
                self.in_batch = false;
                doc.end_batch_native().ok()?;
                Some(format!("[{}]", done.join("; ")))
            }
            _ => None,
        }
    }

    fn edit_body(&mut self, doc: &mut DocumentCore, kind: Kind) -> Option<String> {
        let plain = !matches!(kind, Kind::Letter | Kind::Format | Kind::Paragraph);
        let (s, p, length) = self.body(doc, plain)?;
        let at = self.random.below(length);
        let place = format!("{s}/{p} letter {at}");
        match kind {
            Kind::Letter => doc.insert_text_native(s, p, at, "가"),
            Kind::LocalLetter => {
                let answer = doc.replace_body_text_local_native(s, p, at, 0, "나");
                doc.flush_deferred_pagination();
                answer
            }
            Kind::Typing => {
                for (index, letter) in WORD.into_iter().enumerate() {
                    if index % 2 == 0 {
                        doc.insert_text_native(s, p, at + index, letter).ok()?;
                    } else {
                        doc.replace_body_text_local_native(s, p, at + index, 0, letter)
                            .ok()?;
                        doc.flush_deferred_pagination();
                    }
                }
                doc.delete_text_native(s, p, at + WORD.len() - 1, 1)
            }
            Kind::Erase => doc.delete_text_native(s, p, at, 1),
            Kind::Text => doc.insert_text_native(s, p, at, &"가나다 라마바 ".repeat(8)),
            Kind::LessText => doc.delete_text_native(s, p, at, (length - at).min(40)),
            Kind::Return => doc.split_paragraph_native(s, p, at, None),
            Kind::Join => {
                let before = &doc.document().sections[s].paragraphs[p.checked_sub(1)?];
                if !before.controls.is_empty() {
                    return None;
                }
                doc.merge_paragraph_native(s, p)
            }
            Kind::Format => {
                let end = (at + 1 + self.random.below(12)).min(length);
                let (name, format) = FORMATS[self.random.below(FORMATS.len())];
                doc.apply_char_format_native(s, p, at, end, format).ok()?;
                return Some(format!("{place} {name}"));
            }
            Kind::Paragraph => {
                let format = [
                    r#"{"alignment":"center"}"#,
                    r#"{"alignment":"left"}"#,
                    r#"{"lineSpacing":220}"#,
                ][self.random.below(3)];
                doc.apply_para_format_native(s, p, format)
            }
            Kind::Paste | Kind::DeleteRange => {
                let count = doc.document().sections[s].paragraphs.len();
                let end = (p + self.random.below(8)).min(count - 1);
                let last = self::length(&doc.document().sections[s].paragraphs[end]);
                let from = if end == p { at.min(last) } else { at };
                if kind == Kind::DeleteRange {
                    doc.delete_range_native(s, p, from, end, last, None)
                } else {
                    doc.copy_selection_native(s, p, from, end, last).ok()?;
                    let (s, p, length) = self.body(doc, true)?;
                    doc.paste_internal_native(s, p, self.random.below(length))
                }
            }
            Kind::Table => {
                let rows = 1 + self.random.below(8) as u16;
                doc.create_table_native(s, p, at, rows, 1 + self.random.below(4) as u16)
            }
            Kind::Picture => {
                let picture = std::fs::read(PICTURE).ok()?;
                let size = (14_000, 9_000, 700, 450);
                doc.insert_picture_native(
                    s,
                    p,
                    at,
                    &[],
                    &picture,
                    size.0,
                    size.1,
                    size.2,
                    size.3,
                    "jpg",
                    "",
                    None,
                    None,
                )
            }
            _ => return None,
        }
        .ok()?;
        Some(place)
    }

    fn edit_cell(&mut self, doc: &mut DocumentCore, kind: Kind) -> Option<String> {
        let ((s, p, c, cell, q), length) = self.cell(doc)?;
        let at = self.random.below(length + 1);
        match kind {
            Kind::CellLetter => doc.insert_text_in_cell_native(s, p, c, cell, q, at, "가"),
            Kind::LaterCellLetter => {
                let answer =
                    doc.insert_text_in_cell_native_deferred_pagination(s, p, c, cell, q, at, "나");
                doc.flush_deferred_pagination();
                answer
            }
            Kind::CellTyping => {
                for (index, letter) in WORD.into_iter().enumerate() {
                    let at = at + index;
                    if index % 2 == 0 {
                        doc.insert_text_in_cell_native(s, p, c, cell, q, at, letter)
                            .ok()?;
                    } else {
                        doc.insert_text_in_cell_native_deferred_pagination(
                            s, p, c, cell, q, at, letter,
                        )
                        .ok()?;
                        doc.flush_deferred_pagination();
                    }
                }
                doc.delete_text_in_cell_native(s, p, c, cell, q, at + WORD.len() - 1, 1)
            }
            Kind::CellErase if at < length => {
                doc.delete_text_in_cell_native(s, p, c, cell, q, at, 1)
            }
            Kind::CellText => {
                doc.insert_text_in_cell_native(s, p, c, cell, q, at, &"가나다 라마바 ".repeat(5))
            }
            Kind::CellReturn => doc.split_paragraph_in_cell_native(s, p, c, cell, q, at, None),
            Kind::CellJoin if q > 0 => doc.merge_paragraph_in_cell_native(s, p, c, cell, q),
            Kind::CellFormat if at < length => {
                let end = (at + 5).min(length);
                let (name, format) = FORMATS[self.random.below(FORMATS.len())];
                doc.apply_char_format_in_cell_native(s, p, c, cell, q, at, end, format)
                    .ok()?;
                return Some(format!("{s}/{p}/{c}/{cell}/{q} letter {at} {name}"));
            }
            _ => return None,
        }
        .ok()?;
        Some(format!("{s}/{p}/{c}/{cell}/{q} letter {at}"))
    }
}

/// Each box of a page, and each text.
fn boxes(node: &RenderNode, out: &mut String) {
    use std::fmt::Write;
    let b = &node.bbox;
    let kind = std::mem::discriminant(&node.node_type);
    write!(out, "{kind:?} {} {} {} {}", b.x, b.y, b.width, b.height).unwrap();
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(&run.text);
    }
    out.push('\n');
    for child in &node.children {
        boxes(child, out);
    }
}

pub fn page(doc: &DocumentCore, page: u32) -> String {
    let mut out = String::new();
    boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
    out
}

/// Two pages are the same if their numbers differ by less than a millionth of a pixel.
///
/// An edit can add the same heights in a different order. This changes only the last digits of a sum.
pub fn is_same(one: &str, other: &str) -> bool {
    let is_digit = |c: char| c.is_ascii_digit() || c == '.';
    let parts = |text: &str| -> Vec<String> {
        let mut parts = vec![String::new()];
        let mut digits = false;
        for c in text.chars() {
            if is_digit(c) != digits {
                parts.push(String::new());
                digits = !digits;
            }
            parts.last_mut().unwrap().push(c);
        }
        parts
    };
    if one == other {
        return true;
    }
    let (one, other) = (parts(one), parts(other));
    one.len() == other.len()
        && one.iter().zip(&other).all(|(one, other)| {
            let near = |one: f64, other: f64| (one - other).abs() < 1e-6;
            one == other
                || matches!((one.parse(), other.parse()), (Ok(one), Ok(other)) if near(one, other))
        })
}

/// The document after a full layout.
pub fn full(doc: &DocumentCore) -> DocumentCore {
    let mut out = DocumentCore::new_empty();
    out.set_document(doc.document().clone());
    out
}
