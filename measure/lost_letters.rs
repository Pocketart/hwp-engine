// Makes simple edits at some places of a document, and looks for letters that leave the pages.
//
// `tests/common/nothing_lost.rs` uses it after each command.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use rhwp::document_core::TextToTable;
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::ShapeObject;
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use rhwp::DocumentCore;

/// How many times each letter occurs.
pub type Letters = BTreeMap<char, i64>;

/// Only Hangul counts. Numbers and signs can also come from the program, and a page shows some signs as other ones.
fn is_hangul(letter: char) -> bool {
    ('가'..='힣').contains(&letter)
}

fn add(letters: &mut Letters, text: &str) {
    for letter in text.chars().filter(|&c| is_hangul(c)) {
        *letters.entry(letter).or_default() += 1;
    }
}

/// The letters that the pages must show: all but headers, footers, comments and memos.
pub fn of_document(document: &Document) -> Letters {
    let mut letters = Letters::new();
    for section in &document.sections {
        of_paragraphs(&mut letters, &section.paragraphs);
    }
    letters
}

fn of_paragraphs(letters: &mut Letters, paragraphs: &[Paragraph]) {
    for paragraph in paragraphs {
        add(letters, &paragraph.text);
        for control in &paragraph.controls {
            match control {
                Control::Table(table) => {
                    for cell in &table.cells {
                        of_paragraphs(letters, &cell.paragraphs);
                    }
                    if let Some(caption) = &table.caption {
                        of_paragraphs(letters, &caption.paragraphs);
                    }
                }
                Control::Shape(shape) => of_shape(letters, shape),
                Control::Picture(picture) => {
                    if let Some(caption) = &picture.caption {
                        of_paragraphs(letters, &caption.paragraphs);
                    }
                }
                Control::Footnote(note) => of_paragraphs(letters, &note.paragraphs),
                Control::Endnote(note) => of_paragraphs(letters, &note.paragraphs),
                _ => {}
            }
        }
    }
}

fn of_shape(letters: &mut Letters, shape: &ShapeObject) {
    if let Some(drawing) = shape.drawing() {
        if let Some(text) = &drawing.text_box {
            of_paragraphs(letters, &text.paragraphs);
        }
        if let Some(caption) = &drawing.caption {
            of_paragraphs(letters, &caption.paragraphs);
        }
    }
    match shape {
        ShapeObject::Group(group) => {
            for child in &group.children {
                of_shape(letters, child);
            }
        }
        ShapeObject::Picture(picture) => {
            if let Some(caption) = &picture.caption {
                of_paragraphs(letters, &caption.paragraphs);
            }
        }
        _ => {}
    }
}

/// The letters that the pages show. With `visible`, a line below the paper or outside its cell does not count.
pub fn of_pages(doc: &DocumentCore, visible: bool) -> Letters {
    sum(&of_each_page(doc, visible))
}

/// The same for each page.
pub fn of_each_page(doc: &DocumentCore, visible: bool) -> Vec<Letters> {
    let letters = |page| {
        let mut letters = Letters::new();
        if let Ok(tree) = doc.build_page_render_tree(page) {
            let BoundingBox { y, height, .. } = tree.root.bbox;
            let mut texts = Vec::new();
            runs(&mut texts, &tree.root, visible.then_some((y, y + height)));
            for (_, text) in texts {
                add(&mut letters, &text);
            }
        }
        letters
    };
    (0..doc.page_count()).map(letters).collect()
}

fn sum(pages: &[Letters]) -> Letters {
    let mut all = Letters::new();
    for (letter, count) in pages.iter().flatten() {
        *all.entry(*letter).or_default() += count;
    }
    all
}

/// The texts of a page with the number of their node. With `shown`, only those between these heights and inside their cell.
fn runs(out: &mut Vec<(u32, String)>, node: &RenderNode, mut shown: Option<(f64, f64)>) {
    let BoundingBox { y, height, .. } = node.bbox;
    match &node.node_type {
        RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage => return,
        RenderNodeType::TableCell(cell) if cell.clip => {
            if let Some((top, bottom)) = &mut shown {
                (*top, *bottom) = (top.max(y), bottom.min(y + height));
            }
        }
        RenderNodeType::TextRun(run) => {
            let middle = y + height / 2.0;
            if shown.is_none_or(|(top, bottom)| middle > top - 1.0 && middle < bottom + 1.0) {
                out.push((node.id, run.text.clone()));
            }
        }
        _ => {}
    }
    for child in &node.children {
        runs(out, child, shown);
    }
}

/// The lines that a page has, but below the paper or outside their cell, with the number of the page.
pub fn out_of_sight(doc: &DocumentCore) -> Vec<String> {
    let mut lines = Vec::new();
    for page in 0..doc.page_count() {
        if let Ok(tree) = doc.build_page_render_tree(page) {
            let (all, seen) = (&mut Vec::new(), &mut Vec::new());
            let paper = tree.root.bbox;
            runs(all, &tree.root, None);
            runs(seen, &tree.root, Some((paper.y, paper.y + paper.height)));
            let mut seen = seen.iter().peekable();
            for run in all {
                if seen.next_if_eq(&&*run).is_none() && run.1.chars().any(is_hangul) {
                    lines.push(format!("page {}: {}", page + 1, run.1));
                }
            }
        }
    }
    lines
}

/// The letters of the document that are on no page.
pub fn hidden(doc: &DocumentCore, visible: bool) -> Letters {
    hidden_from(doc, &of_each_page(doc, visible))
}

/// The same, for pages that are already there.
pub fn hidden_from(doc: &DocumentCore, pages: &[Letters]) -> Letters {
    let shown = sum(pages);
    let mut hidden = of_document(doc.document());
    hidden.retain(|letter, count| {
        *count -= shown.get(letter).copied().unwrap_or(0);
        *count > 0
    });
    hidden
}

/// The letters that the pages show too many times, for example in the repeated header row of a table.
pub fn twice(doc: &DocumentCore) -> Letters {
    let document = of_document(doc.document());
    let mut shown = of_pages(doc, false);
    shown.retain(|letter, count| {
        *count -= document.get(letter).copied().unwrap_or(0);
        *count > 0
    });
    shown
}

/// How many letters of `after` are not in `before`.
pub fn more(before: &Letters, after: &Letters) -> i64 {
    (after.iter())
        .map(|(letter, count)| (count - before.get(letter).copied().unwrap_or(0)).max(0))
        .sum()
}

/// The first paragraphs whose start is on no page, with their places.
pub fn where_hidden(doc: &DocumentCore) -> Vec<String> {
    fn lines(node: &RenderNode, out: &mut String) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            out.extend(run.text.chars().filter(|c| ('가'..='힣').contains(c)));
        }
        node.children.iter().for_each(|child| lines(child, out));
    }
    fn list(out: &mut Vec<(String, String)>, path: &str, paragraphs: &[Paragraph]) {
        for (index, paragraph) in paragraphs.iter().enumerate() {
            let here = format!("{path}/{index}");
            out.push((here.clone(), paragraph.text.clone()));
            for (number, control) in paragraph.controls.iter().enumerate() {
                match control {
                    Control::Table(table) => {
                        for (cell, content) in table.cells.iter().enumerate() {
                            list(
                                out,
                                &format!(
                                    "{here}.table{number}[{}x{}{} {:?}]cell{cell}",
                                    table.row_count,
                                    table.col_count,
                                    if table.common.treat_as_char {
                                        " in text"
                                    } else {
                                        ""
                                    },
                                    table.common.text_wrap
                                ),
                                &content.paragraphs,
                            );
                        }
                        if let Some(caption) = &table.caption {
                            list(out, &format!("{here}.caption{number}"), &caption.paragraphs);
                        }
                    }
                    Control::Picture(picture) => {
                        if let Some(caption) = &picture.caption {
                            list(out, &format!("{here}.caption{number}"), &caption.paragraphs);
                        }
                    }
                    Control::Shape(shape) => {
                        if let Some(text) = shape.drawing().and_then(|d| d.text_box.as_ref()) {
                            list(out, &format!("{here}.shape{number}"), &text.paragraphs);
                        }
                    }
                    Control::Footnote(note) => {
                        list(out, &format!("{here}.note{number}"), &note.paragraphs)
                    }
                    Control::Endnote(note) => {
                        list(out, &format!("{here}.endnote{number}"), &note.paragraphs)
                    }
                    _ => {}
                }
            }
        }
    }
    let mut shown = String::new();
    for page in 0..doc.page_count() {
        if let Ok(tree) = doc.build_page_render_tree(page) {
            lines(&tree.root, &mut shown);
        }
        shown.push('|');
    }
    let mut all = Vec::new();
    for (index, section) in doc.document().sections.iter().enumerate() {
        list(&mut all, &index.to_string(), &section.paragraphs);
    }
    all.retain(|(_, text)| {
        let text: String = text.chars().filter(|c| ('가'..='힣').contains(c)).collect();
        let start: String = text.chars().take(8).collect();
        let end: String = text
            .chars()
            .skip(text.chars().count().saturating_sub(8))
            .collect();
        !shown.contains(&start) || !shown.contains(&end)
    });
    all.into_iter()
        .map(|(path, text)| {
            let start = text.chars().take(24).collect::<String>();
            format!("{path} {}{start}", items_of(doc, &path))
        })
        .collect()
}

/// The parts of a paragraph of the body that the pages have.
fn items_of(doc: &DocumentCore, path: &str) -> String {
    let mut path = path.split('/');
    let section: u64 = path.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let paragraph = path
        .next()
        .and_then(|p| p.split('.').next()?.parse::<u64>().ok());
    let pages = doc.dump_page_items_json(None);
    let mut out = Vec::new();
    for (number, page) in pages.as_array().into_iter().flatten().enumerate() {
        if page["section"].as_u64() != Some(section) {
            continue;
        }
        for column in page["columns"].as_array().into_iter().flatten() {
            for item in column["items"].as_array().into_iter().flatten() {
                if item["paraIndex"].as_u64() == paragraph {
                    let kind = item["kind"].as_str().unwrap_or("?");
                    out.push(format!("{number}:{kind}"));
                }
            }
        }
    }
    format!("{out:?} ")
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
