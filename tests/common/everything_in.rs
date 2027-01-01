// Everything that a document has, as text: for the tests that a command loses nothing.
//
// One line for each paragraph, each object and each setting, in the order of the document. A line names no number of a
// style, a format, a picture or a target. It shows what a person sees of it: the look, the data and the text.
use rhwp::model::control::{Control, Field, FieldType};
use rhwp::model::cross_reference::{ReferenceCommand, ReferenceKey};
use rhwp::model::document::{Document, SectionDef};
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::{Caption, ShapeObject};
use rhwp::model::style::HeadType;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

pub struct Inventory<'a> {
    document: &'a Document,
    /// The text of each target of a link.
    targets: HashMap<u32, String>,
    depth: usize,
    lines: Vec<String>,
}

/// All sections, with their settings.
pub fn everything(document: &Document) -> Vec<String> {
    let mut inventory = Inventory::new(document);
    for section in &document.sections {
        for paragraph in &section.paragraphs {
            inventory.paragraph(paragraph);
        }
    }
    inventory.lines
}

/// Only these paragraphs. The links can have a target in all of the document.
pub fn everything_in(document: &Document, paragraphs: &[Paragraph]) -> Vec<String> {
    let mut inventory = Inventory::new(document);
    for paragraph in paragraphs {
        inventory.paragraph(paragraph);
    }
    inventory.lines
}

/// Each letter of the text with its look, and the name of each object at its place, in the order of the text. A command
/// that divides paragraphs or joins them keeps this row.
pub fn letters_in(document: &Document, paragraphs: &[Paragraph]) -> Vec<String> {
    let inventory = Inventory::new(document);
    let mut looks: HashMap<Option<u32>, String> = HashMap::new();
    let mut row = Vec::new();
    for paragraph in paragraphs {
        let positions = paragraph.control_text_positions();
        let mut objects = positions.iter().zip(&paragraph.controls).peekable();
        for (place, letter) in (paragraph.text.chars().map(Some).chain([None])).enumerate() {
            while let Some((_, control)) = objects.next_if(|(position, _)| letter.is_none() || **position <= place) {
                row.push(format!("{{{}}}", name(control)));
            }
            if let Some(letter) = letter {
                let id = paragraph.char_shape_id_at(place);
                let look = looks.entry(id).or_insert_with(|| id.map_or("no format".into(), |id| inventory.letters(id)));
                row.push(format!("{letter} {look}"));
            }
        }
    }
    row
}

/// The values of a format with their names. A plain value has no entry, so a line is short.
fn some(value: &Value, names: &[&str]) -> String {
    let mut shown = Vec::new();
    for name in names {
        let (value, plain) = match &value[name] {
            Value::String(text) => (text.clone(), text == "None"),
            Value::Array(values) => {
                let same = values.iter().all(|value| value == &values[0]);
                let shown = if same { values[0].to_string() } else { json!(values).to_string() };
                (shown, false)
            }
            Value::Bool(value) => (value.to_string(), !value),
            value => (value.to_string(), value == &json!(0) || value == &json!(u32::MAX)),
        };
        let usual = matches!(*name, "ratios" | "relative_sizes") && value == "100";
        let zero = matches!(*name, "spacings" | "char_offsets") && value == "0";
        if !plain && !usual && !zero {
            shown.push(format!("{name}={value}"));
        }
    }
    shown.join(" ")
}

impl<'a> Inventory<'a> {
    fn new(document: &'a Document) -> Self {
        let mut targets = HashMap::new();
        for section in &document.sections {
            for paragraph in &section.paragraphs {
                find_targets(paragraph, &mut targets);
            }
        }
        Self {
            document,
            targets,
            depth: 0,
            lines: Vec::new(),
        }
    }

    fn line(&mut self, text: String) {
        self.lines.push(format!("{}{text}", "  ".repeat(self.depth)));
    }

    fn border(&self, id: u16) -> String {
        let Some(fill) = (self.document.doc_info.border_fills).get(usize::from(id).wrapping_sub(1))
        else {
            return String::new();
        };
        let line = |line: &rhwp::model::style::BorderLine| {
            format!("{:?}{}#{:x}", line.line_type, line.width, line.color)
        };
        let lines: Vec<String> = fill.borders.iter().map(line).collect();
        let color = (fill.fill.solid.as_ref()).filter(|fill| fill.background_color != u32::MAX);
        let color = color.map(|fill| format!(" color {:x}", fill.background_color));
        let picture = fill.fill.image.as_ref().map(|image| self.picture(image.bin_data_id));
        if lines.iter().all(|line| line.starts_with("None")) && color.is_none() && picture.is_none() {
            return String::new();
        }
        format!(" border {}{}{}", lines.join(","), color.unwrap_or_default(), picture.unwrap_or_default())
    }

    /// The bytes of a picture, as a short number.
    fn picture(&self, id: u16) -> String {
        let data = &self.document.bin_data_content;
        let content = (data.get(usize::from(id).wrapping_sub(1))).or(data.iter().find(|data| data.id == id));
        let Some(bytes) = content.map(|content| content.data.load()) else {
            return " no picture".into();
        };
        let mut hash = DefaultHasher::new();
        bytes.hash(&mut hash);
        format!(" picture {} {:x}", bytes.len(), hash.finish())
    }

    pub fn letters(&self, id: u32) -> String {
        let info = &self.document.doc_info;
        let Some(shape) = info.char_shapes.get(id as usize) else {
            return "no format".into();
        };
        let value = serde_json::to_value(shape).unwrap();
        let fonts = (shape.font_ids.iter().enumerate()).map(|(script, id)| {
            let font = info.font_faces[script].get(usize::from(*id));
            font.map_or("?", |font| font.name.as_str())
        });
        let mut fonts: Vec<&str> = fonts.collect();
        fonts.dedup();
        let names = [
            "base_size", "text_color", "bold", "italic", "underline_type", "strikethrough", "superscript",
            "subscript", "shade_color", "ratios", "spacings", "relative_sizes", "char_offsets", "outline_type",
            "shadow_type", "emphasis_dot", "emboss", "engrave",
        ];
        format!("{} {}{}", fonts.join("+"), some(&value, &names), self.border(shape.border_fill_id))
    }

    pub fn look(&self, id: u16) -> String {
        let info = &self.document.doc_info;
        let Some(shape) = info.para_shapes.get(usize::from(id)) else {
            return "no format".into();
        };
        let value = serde_json::to_value(shape).unwrap();
        let names = [
            "alignment", "margin_left", "margin_right", "indent", "spacing_before", "spacing_after",
            "line_spacing_type", "line_spacing",
        ];
        let head = match shape.head_type {
            HeadType::Number => {
                let numbering = info.numberings.get(usize::from(shape.numbering_id).wrapping_sub(1));
                let level = usize::from(shape.para_level);
                format!("{:?}", numbering.map(|n| (&n.level_formats[level.min(9)], n.heads[level.min(9)].number_format)))
            }
            HeadType::Bullet => {
                let bullet = info.bullets.get(usize::from(shape.numbering_id).wrapping_sub(1));
                format!("{:?}", bullet.map(|bullet| bullet.bullet_char))
            }
            _ => String::new(),
        };
        let tabs = info.tab_defs.get(usize::from(shape.tab_def_id));
        let tabs = tabs.map(|tabs| tabs.tabs.iter().map(|tab| format!(" tab {}", tab.position)).collect::<String>());
        let level = match shape.head_type {
            HeadType::None => String::new(),
            kind => format!(" {kind:?} {}", shape.para_level),
        };
        format!(
            "{}{level}{head}{}{}", some(&value, &names), self.border(shape.border_fill_id), tabs.unwrap_or_default(),
        )
    }

    pub fn style(&self, id: u8) -> String {
        let Some(style) = self.document.doc_info.styles.get(usize::from(id)) else {
            return "no style".into();
        };
        style.local_name.clone()
    }

    fn paragraph(&mut self, paragraph: &Paragraph) {
        let positions = paragraph.control_text_positions();
        let mut text = String::new();
        let mut objects = positions.iter().zip(&paragraph.controls).peekable();
        for (place, letter) in (paragraph.text.chars().map(Some).chain([None])).enumerate() {
            while let Some((_, control)) = objects.next_if(|(position, _)| **position <= place) {
                text += &format!("{{{}}}", name(control));
            }
            text.extend(letter);
        }
        for (_, control) in objects {
            text += &format!("{{{}}}", name(control));
        }
        let count = paragraph.text.chars().count();
        let mut runs: Vec<(usize, String)> = Vec::new();
        let mut shown = None;
        for place in 0..count.max(1) {
            let id = paragraph.char_shape_id_at(place).or(paragraph.char_shapes.last().map(|s| s.char_shape_id));
            if shown == Some(id) {
                continue;
            }
            shown = Some(id);
            let look = id.map_or("no format".into(), |id| self.letters(id));
            if runs.last().is_none_or(|(_, last)| *last != look) {
                runs.push((place, look));
            }
        }
        let starts = match paragraph.column_type {
            rhwp::model::paragraph::ColumnBreakType::None => String::new(),
            kind => format!(" {kind:?}"),
        };
        self.line(format!(
            "P{starts} {text:?} [{}] {} | {}",
            self.style(paragraph.style_id), self.look(paragraph.para_shape_id),
            runs.iter().map(|(start, look)| format!("{start}: {look}")).collect::<Vec<_>>().join(" | "),
        ));
        self.depth += 1;
        for range in &paragraph.field_ranges {
            let shown: String = paragraph.text.chars().skip(range.start_char_idx)
                .take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect();
            let name = paragraph.controls.get(range.control_idx).map_or("?", name);
            self.line(format!("{name} shows {shown:?}"));
        }
        for control in &paragraph.controls {
            self.control(control);
        }
        self.depth -= 1;
    }

    fn list(&mut self, title: String, paragraphs: &[Paragraph]) {
        self.line(title);
        self.depth += 1;
        for paragraph in paragraphs {
            self.paragraph(paragraph);
        }
        self.depth -= 1;
    }

    fn caption(&mut self, caption: Option<&Caption>) {
        if let Some(caption) = caption {
            self.list(format!("caption {:?} {}", caption.direction, caption.spacing), &caption.paragraphs);
        }
    }

    fn control(&mut self, control: &Control) {
        match control {
            Control::SectionDef(section) => self.section(section),
            Control::ColumnDef(columns) => {
                self.line(format!("columns {} {} {:?}", columns.column_count.max(1), columns.spacing, columns.widths));
            }
            Control::Table(table) => {
                self.line(format!(
                    "table {}x{} width {} {} {:?} repeat {} in the line {}",
                    table.row_count, table.col_count, table.common.width, self.border(table.border_fill_id),
                    table.page_break, table.repeat_header, table.common.treat_as_char,
                ));
                self.depth += 1;
                for cell in &table.cells {
                    let margins = (cell.apply_inner_margin).then_some((cell.padding.left, cell.padding.right, cell.padding.top, cell.padding.bottom));
                    self.list(
                        format!(
                            "cell {},{} {}x{} width {} {} {:?} {margins:?} header {}",
                            cell.row, cell.col, cell.row_span, cell.col_span, cell.width,
                            self.border(cell.border_fill_id), cell.vertical_align, cell.is_header,
                        ),
                        &cell.paragraphs,
                    );
                }
                self.caption(table.caption.as_ref());
                self.depth -= 1;
            }
            Control::Shape(shape) => self.shape(shape, false),
            Control::Picture(picture) => {
                let common = &picture.common;
                self.line(format!(
                    "picture {}x{} in the line {}{}", common.width, common.height, common.treat_as_char,
                    self.picture(picture.image_attr.bin_data_id),
                ));
                self.caption(picture.caption.as_ref());
            }
            Control::Header(header) => self.list(format!("header {:?}", header.apply_to), &header.paragraphs),
            Control::Footer(footer) => self.list(format!("footer {:?}", footer.apply_to), &footer.paragraphs),
            Control::Footnote(note) => self.list("footnote".into(), &note.paragraphs),
            Control::Endnote(note) => self.list("endnote".into(), &note.paragraphs),
            Control::HiddenComment(comment) => self.list("hidden comment".into(), &comment.paragraphs),
            Control::AutoNumber(number) => self.line(format!("number of {:?} {}", number.number_type, number.format)),
            Control::NewNumber(number) => self.line(format!("new number of {:?} {}", number.number_type, number.number)),
            Control::PageNumberPos(number) => self.line(format!("page number {} {}", number.format, number.position)),
            Control::Bookmark(bookmark) => self.line(format!("bookmark {:?}", bookmark.name)),
            Control::Hyperlink(link) => self.line(format!("link {:?} {:?}", link.url, link.text)),
            Control::Ruby(ruby) => self.line(format!("ruby {:?} {:?}", ruby.main_text, ruby.ruby_text)),
            Control::CharOverlap(overlap) => self.line(format!("letters {:?}", overlap.chars)),
            Control::IndexMark(mark) => self.line(format!("index {:?} {:?}", mark.first_key, mark.second_key)),
            Control::PageHide(hide) => self.line(format!("page without {} {}", hide.hide_header, hide.hide_footer)),
            Control::PageNumCtrl(_) => self.line("page start".into()),
            Control::Equation(equation) => {
                self.line(format!("equation {:?}", equation.script));
                self.caption(equation.caption.as_ref());
            }
            Control::Field(field) => self.field(field),
            Control::Form(form) => self.line(format!("form {:?}", form.name)),
            Control::Unknown(_) => self.line("unknown".into()),
        }
    }

    fn field(&mut self, field: &Field) {
        let command = ReferenceCommand::parse(&field.command)
            .filter(|_| matches!(field.field_type, FieldType::CrossRef | FieldType::Hyperlink));
        let shown = match command {
            Some(command) => {
                let target = match &command.key {
                    ReferenceKey::Id(id) => self.targets.get(id).cloned().unwrap_or("no target".into()),
                    ReferenceKey::Bookmark(name) => format!("bookmark {name}"),
                };
                format!("{:?} {:?} of {target:?}", command.kind, command.content)
            }
            None => {
                // A line of a list of contents: `?#<number of its target>;0;1;0;`.
                let number = field.command.strip_prefix("?#").and_then(|rest| rest.split(';').next());
                match number.and_then(|number| number.parse().ok()) {
                    Some(id) => format!("to {:?}", self.targets.get(&id).map_or("no target", |text| text)),
                    None => format!("{:?}", field.command),
                }
            }
        };
        let shown = if field.memo_paragraphs.is_empty() { shown } else { String::new() };
        let name = field.ctrl_data_name.clone().unwrap_or_default();
        self.list(format!("field {:?} {name:?} {shown}", field.field_type), &field.memo_paragraphs);
    }

    fn shape(&mut self, shape: &ShapeObject, in_group: bool) {
        let common = shape.common();
        let kind = match shape {
            ShapeObject::Line(_) => "line",
            ShapeObject::Rectangle(_) => "rectangle",
            ShapeObject::Ellipse(_) => "ellipse",
            ShapeObject::Arc(_) => "arc",
            ShapeObject::Polygon(_) => "polygon",
            ShapeObject::Curve(_) => "curve",
            ShapeObject::Group(_) => "group",
            ShapeObject::Picture(_) => "picture",
            ShapeObject::Chart(_) => "chart",
            ShapeObject::Ole(_) => "OLE object",
        };
        self.line(match in_group {
            // A HWP file has no size of its own here.
            true => format!("{kind} in the group"),
            false => format!("{kind} {}x{} in the line {}", common.width, common.height, common.treat_as_char),
        });
        self.depth += 1;
        if let ShapeObject::Group(group) = shape {
            for child in &group.children {
                self.shape(child, true);
            }
        }
        if let ShapeObject::Picture(picture) = shape {
            let data = self.picture(picture.image_attr.bin_data_id);
            self.line(data);
        }
        if let Some(text) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
            self.list("text box".into(), &text.paragraphs);
        }
        if let Some(caption) = shape.drawing().and_then(|drawing| drawing.caption.as_ref()) {
            self.caption(Some(caption));
        }
        self.depth -= 1;
    }

    fn section(&mut self, section: &SectionDef) {
        let page = &section.page_def;
        self.line(format!(
            "section {}x{} landscape {} margins {:?} border {} start {} {} {} {}",
            page.width, page.height, page.landscape,
            (page.margin_left, page.margin_right, page.margin_top, page.margin_bottom, page.margin_header, page.margin_footer),
            self.border(section.page_border_fill.border_fill_id), section.page_num, section.picture_num, section.table_num,
            section.equation_num,
        ));
        for master in &section.master_pages {
            self.list(format!("master page {:?}", master.apply_to), &master.paragraphs);
        }
    }
}

/// The name of an object in the text.
fn name(control: &Control) -> &'static str {
    match control {
        Control::SectionDef(_) => "section",
        Control::ColumnDef(_) => "columns",
        Control::Table(_) => "table",
        Control::Shape(_) => "shape",
        Control::Picture(_) => "picture",
        Control::Header(_) => "header",
        Control::Footer(_) => "footer",
        Control::Footnote(_) => "footnote",
        Control::Endnote(_) => "endnote",
        Control::AutoNumber(_) => "number",
        Control::NewNumber(_) => "new number",
        Control::PageNumberPos(_) => "page number",
        Control::Bookmark(_) => "bookmark",
        Control::IndexMark(_) => "index",
        Control::PageNumCtrl(_) => "page start",
        Control::Hyperlink(_) => "link",
        Control::Ruby(_) => "ruby",
        Control::CharOverlap(_) => "letters",
        Control::PageHide(_) => "page without",
        Control::HiddenComment(_) => "hidden comment",
        Control::Equation(_) => "equation",
        Control::Field(field) => match field.field_type {
            FieldType::CrossRef => "reference",
            FieldType::Hyperlink => "link",
            FieldType::Memo => "comment",
            FieldType::Bookmark => "bookmark",
            FieldType::TableOfContents => "contents",
            _ => "field",
        },
        Control::Form(_) => "form",
        Control::Unknown(_) => "unknown",
    }
}

/// The text of a paragraph or an object for each number that a link can have.
fn find_targets(paragraph: &Paragraph, targets: &mut HashMap<u32, String>) {
    if let Some(id) = paragraph.instance_id().filter(|id| *id != 0) {
        targets.insert(id, paragraph.text.clone());
    }
    fn all(paragraphs: &[Paragraph], targets: &mut HashMap<u32, String>) -> String {
        for paragraph in paragraphs {
            find_targets(paragraph, targets);
        }
        paragraphs.first().map(|p| p.text.clone()).unwrap_or_default()
    }
    let caption = |caption: &Option<Caption>, targets: &mut HashMap<u32, String>| {
        caption.as_ref().map(|caption| all(&caption.paragraphs, targets))
    };
    for control in &paragraph.controls {
        let (id, text) = match control {
            Control::Table(table) => {
                let cells: Vec<String> = table.cells.iter().map(|cell| all(&cell.paragraphs, targets)).collect();
                (table.common.instance_id, caption(&table.caption, targets).unwrap_or(cells[0].clone()))
            }
            Control::Picture(picture) => (picture.common.instance_id, caption(&picture.caption, targets).unwrap_or("picture".into())),
            Control::Equation(equation) => (equation.common.instance_id, equation.script.clone()),
            Control::Footnote(note) => (note.instance_id, all(&note.paragraphs, targets)),
            Control::Endnote(note) => (note.instance_id, all(&note.paragraphs, targets)),
            Control::Header(header) => (0, all(&header.paragraphs, targets)),
            Control::Footer(footer) => (0, all(&footer.paragraphs, targets)),
            Control::Shape(shape) => {
                let text = shape.drawing().and_then(|drawing| drawing.text_box.as_ref());
                let own = text.map(|text| all(&text.paragraphs, targets)).unwrap_or_default();
                let caption = shape.drawing().and_then(|d| caption(&d.caption, targets));
                (shape.common().instance_id, caption.unwrap_or(own))
            }
            _ => continue,
        };
        if id != 0 {
            targets.insert(id, text);
        }
    }
}

/// What the first list has and the second one does not have, and the other way round.
pub fn difference(before: &[String], after: &[String]) -> Value {
    let missing = |of: &[String], from: &[String]| -> Vec<String> {
        let mut left: HashMap<&String, usize> = HashMap::new();
        for line in from {
            *left.entry(line).or_default() += 1;
        }
        (of.iter())
            .filter(|line| match left.get_mut(line) {
                Some(count) if *count > 0 => {
                    *count -= 1;
                    false
                }
                _ => true,
            })
            .cloned()
            .collect()
    };
    json!({"only before": missing(before, after), "only after": missing(after, before)})
}

/// What a saved file changed: as `difference`, and the lines that both lists have at different places. `difference` only
/// counts lines. So two amounts that change their cells are a difference here, and not there.
pub fn changes(before: &[String], after: &[String]) -> Value {
    let mut answer = difference(before, after);
    let rest: Vec<&String> = not_in_order(before, after);
    let mut new: HashMap<&str, usize> = HashMap::new();
    for line in answer["only after"].as_array().unwrap() {
        *new.entry(line.as_str().unwrap()).or_default() += 1;
    }
    let is_new = |line: &&String| match new.get_mut(line.as_str()) {
        Some(count) if *count > 0 => {
            *count -= 1;
            true
        }
        _ => false,
    };
    let moved: Vec<&String> = filter_out(rest, is_new);
    answer["at another place"] = json!(moved);
    answer
}

fn filter_out<T>(list: Vec<T>, mut out: impl FnMut(&T) -> bool) -> Vec<T> {
    list.into_iter().filter(|one| !out(one)).collect()
}

/// The lines of `after` that are not in the longest row of lines that both lists have in the same order. This is the
/// algorithm of Myers, which `diff` also uses.
fn not_in_order<'a>(before: &[String], after: &'a [String]) -> Vec<&'a String> {
    let same = |one: &[String], two: &[String]| one.iter().zip(two).take_while(|(a, b)| a == b).count();
    let start = same(before, after);
    let (before, after) = (&before[start..], &after[start..]);
    let end = (before.iter().rev().zip(after.iter().rev())).take_while(|(a, b)| a == b).count();
    let (before, after) = (&before[..before.len() - end], &after[..after.len() - end]);
    // `far[middle + k]` is the farthest place in `before` on the diagonal `k`, after this number of changes.
    let middle = before.len() + after.len() + 1;
    let mut far = vec![0usize; 2 * middle + 1];
    let mut steps: Vec<Vec<usize>> = Vec::new();
    'search: for changes in 0..middle {
        if changes > 5_000 {
            // Two other documents. The search would need too much memory.
            return after.iter().collect();
        }
        steps.push(far[middle - changes..=middle + changes].to_vec());
        for at in (middle - changes..=middle + changes).step_by(2) {
            let down = at == middle - changes || at != middle + changes && far[at - 1] < far[at + 1];
            let mut x = if down { far[at + 1] } else { far[at - 1] + 1 };
            let mut y = x + middle - at;
            while x < before.len() && y < after.len() && before[x] == after[y] {
                (x, y) = (x + 1, y + 1);
            }
            far[at] = x;
            if x >= before.len() && y >= after.len() {
                break 'search;
            }
        }
    }
    // The way back, from the end to the start.
    let (mut x, mut y, mut found) = (before.len(), after.len(), Vec::new());
    for (changes, far) in steps.iter().enumerate().skip(1).rev() {
        let at = x + changes - y;
        let value = |at: usize| far.get(at).copied().unwrap_or(0);
        let down = at == 0 || at != 2 * changes && value(at - 1) < value(at + 1);
        if down {
            x = value(at + 1);
            y = x + changes - (at + 1);
            found.push(&after[y]);
        } else {
            x = value(at - 1);
            y = x + changes - (at - 1);
        }
    }
    found.reverse();
    found
}

/// Nothing is lost, new or at another place.
pub fn no_changes() -> Value {
    json!({"only before": [], "only after": [], "at another place": []})
}
