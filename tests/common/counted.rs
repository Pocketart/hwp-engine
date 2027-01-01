// How many letters and objects of each kind a document has: for the tests that a command loses nothing.
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::ShapeObject;
use std::collections::BTreeMap;

/// How many times a document has each letter and each kind of object.
pub type Count = BTreeMap<String, usize>;

fn add(count: &mut Count, name: &str, more: usize) {
    *count.entry(name.to_string()).or_default() += more;
}

pub fn count_list(count: &mut Count, paragraphs: &[Paragraph]) {
    for paragraph in paragraphs {
        // U+FFFC is the place of an object in the text of an old file, not a letter.
        let letters = paragraph.text.chars();
        for letter in letters.filter(|letter| ![' ', '\u{fffc}'].contains(letter)) {
            add(count, &letter.to_string(), 1);
        }
        let ends = paragraph.field_ranges.len() + paragraph.orphan_field_ends.len();
        add(count, "{end of a field}", ends);
        for control in &paragraph.controls {
            count_control(count, control);
        }
    }
}

fn count_shape(count: &mut Count, shape: &ShapeObject) {
    let drawing = shape.drawing();
    if let Some(text) = drawing.and_then(|drawing| drawing.text_box.as_ref()) {
        count_list(count, &text.paragraphs);
    }
    if let Some(caption) = drawing.and_then(|drawing| drawing.caption.as_ref()) {
        count_list(count, &caption.paragraphs);
    }
    if let ShapeObject::Group(group) = shape {
        for child in &group.children {
            count_shape(count, child);
        }
    }
}

fn count_control(count: &mut Count, control: &Control) {
    let name = format!("{control:?}");
    let name = name.split(['(', ' ', '{']).next().unwrap();
    add(count, &format!("{{{name}}}"), 1);
    match control {
        Control::Table(table) => {
            for cell in &table.cells {
                count_list(count, &cell.paragraphs);
            }
            if let Some(caption) = &table.caption {
                count_list(count, &caption.paragraphs);
            }
        }
        Control::Picture(picture) => {
            if let Some(caption) = &picture.caption {
                count_list(count, &caption.paragraphs);
            }
        }
        Control::Shape(shape) => count_shape(count, shape),
        Control::Header(one) => count_list(count, &one.paragraphs),
        Control::Footer(one) => count_list(count, &one.paragraphs),
        Control::Footnote(one) => count_list(count, &one.paragraphs),
        Control::Endnote(one) => count_list(count, &one.paragraphs),
        Control::HiddenComment(one) => count_list(count, &one.paragraphs),
        Control::Field(one) => count_list(count, &one.memo_paragraphs),
        _ => {}
    }
}

pub fn count(document: &Document) -> Count {
    let mut count = Count::new();
    for section in &document.sections {
        count_list(&mut count, &section.paragraphs);
    }
    count
}

/// What is there more often in the first document, and how many times more.
pub fn less(a: &Count, b: &Count) -> Count {
    let more = |(name, count): (&String, &usize)| {
        let more = count.saturating_sub(b.get(name).copied().unwrap_or(0));
        (more > 0).then(|| (name.clone(), more))
    };
    a.iter().filter_map(more).collect()
}
