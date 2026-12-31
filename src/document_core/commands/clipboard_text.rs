//! The plain text of copied paragraphs, for other programs and for a copy without the format.

use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::model::shape::{Caption, CaptionDirection, ShapeObject};
use crate::model::table::Table;
use crate::renderer::composer::auto_number_label;

/// One line for each paragraph. A table, a text box and a caption have lines of their own at their place in the text.
pub(super) fn plain_text(paragraphs: &[Paragraph]) -> String {
    let lines: Vec<String> = paragraphs.iter().flat_map(paragraph_lines).collect();
    lines.join("\n")
}

/// One line for each row, with a tab between the cells.
pub(super) fn table_text(table: &Table) -> String {
    let row_text = |row: u16| -> String {
        let columns = (0..table.col_count).map(|col| {
            table
                .cell_index_at(row, col)
                .and_then(|index| table.cells.get(index))
                .filter(|cell| cell.row == row && cell.col == col)
                .map_or_else(String::new, |cell| plain_text(&cell.paragraphs))
        });
        columns.collect::<Vec<_>>().join("\t")
    };
    let rows: Vec<String> = (0..table.row_count).map(row_text).collect();
    rows.join("\n")
}

/// The text in an object and in its caption. `None` for an object without text.
pub(super) fn object_text(control: &Control) -> Option<String> {
    let text = match control {
        Control::Table(table) => with_caption(table_text(table), table.caption.as_ref()),
        Control::Shape(shape) => shape_text(shape),
        Control::Picture(picture) => with_caption(String::new(), picture.caption.as_ref()),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

fn shape_text(shape: &ShapeObject) -> String {
    match shape {
        ShapeObject::Group(group) => {
            let children: Vec<String> = group
                .children
                .iter()
                .map(shape_text)
                .filter(|text| !text.trim().is_empty())
                .collect();
            with_caption(children.join("\n"), group.caption.as_ref())
        }
        ShapeObject::Picture(picture) => with_caption(String::new(), picture.caption.as_ref()),
        ShapeObject::Chart(chart) => with_caption(String::new(), chart.caption.as_ref()),
        ShapeObject::Ole(ole) => with_caption(String::new(), ole.caption.as_ref()),
        _ => shape.drawing().map_or_else(String::new, |drawing| {
            let text = drawing.text_box.as_ref();
            let text = text.map_or_else(String::new, |text| plain_text(&text.paragraphs));
            with_caption(text, drawing.caption.as_ref())
        }),
    }
}

fn with_caption(text: String, caption: Option<&Caption>) -> String {
    let Some(caption) = caption else {
        return text;
    };
    let caption_text = plain_text(&caption.paragraphs);
    if caption_text.trim().is_empty() {
        return text;
    }
    if text.is_empty() {
        return caption_text;
    }
    match caption.direction {
        CaptionDirection::Top | CaptionDirection::Left => format!("{caption_text}\n{text}"),
        CaptionDirection::Bottom | CaptionDirection::Right => format!("{text}\n{caption_text}"),
    }
}

fn paragraph_lines(para: &Paragraph) -> Vec<String> {
    let chars: Vec<char> = para.text.chars().collect();
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut start = 0;
    for (control, position) in para.controls.iter().zip(para.control_text_positions()) {
        let position = position.clamp(start, chars.len());
        line.extend(&chars[start..position]);
        start = position;
        if let Control::AutoNumber(number) = control {
            // The text has one character in the place of the number.
            if number.assigned_number != 0
                && matches!(chars.get(position), Some(' ' | '\u{0012}' | '\u{FFFC}'))
            {
                line.push_str(&auto_number_label(number));
                start += 1;
            }
        } else if let Some(text) = object_text(control) {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            lines.push(text);
        }
    }
    line.extend(&chars[start..]);
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}
