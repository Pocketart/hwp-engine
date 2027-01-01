//! 자동 번호를 실제 note 소속과 원본 표제의 저장 번호에 따라 할당한다.

use crate::model::control::{AutoNumberType, NewNumber};
use crate::model::document::{Document, SectionDef};
use crate::model::shape::ObjectNumberingType;

fn counter_index_for_notes(t: AutoNumberType) -> Option<usize> {
    match t {
        AutoNumberType::Page => Some(0),
        AutoNumberType::Footnote => Some(1),
        AutoNumberType::Endnote => Some(2),
        AutoNumberType::Picture => Some(3),
        AutoNumberType::Table => Some(4),
        AutoNumberType::Equation => Some(5),
        // 총 쪽수는 페이지네이션이 끝난 뒤 결정되는 표시값이다. 일반 자동번호
        // 카운터를 증가시키거나 NewNumber로 재설정할 대상이 아니다.
        AutoNumberType::TotalPage => None,
    }
}

fn non_note_counter_index(kind: AutoNumberType) -> Option<usize> {
    match kind {
        AutoNumberType::Footnote | AutoNumberType::Endnote => None,
        _ => counter_index_for_notes(kind),
    }
}

fn footnote_counter_index(kind: AutoNumberType) -> Option<usize> {
    if kind == AutoNumberType::Endnote {
        None
    } else {
        counter_index_for_notes(kind)
    }
}

fn endnote_counter_index(kind: AutoNumberType) -> Option<usize> {
    if kind == AutoNumberType::Footnote {
        None
    } else {
        counter_index_for_notes(kind)
    }
}

/// Gives each number of an object and of a page its value. Returns the sections and the paragraphs with a new value.
pub(crate) fn assign_auto_numbers(doc: &mut Document) -> Vec<(usize, usize)> {
    let counters = AutoNumberCounters::new(doc, true, true);
    assign_auto_numbers_with_source(doc, counters)
}

/// As `assign_auto_numbers`, but the numbers in the texts of notes stay. The count of the notes gives them, and it does not
/// count a note in a caption, as Hancom's program.
pub(crate) fn count_object_numbers(doc: &mut Document) -> Vec<(usize, usize)> {
    let mut counters = AutoNumberCounters::new(doc, true, true);
    counters.keep_notes = true;
    assign_auto_numbers_with_source(doc, counters)
}

/// Gives the objects their numbers. The stored numbers of notes and pages of an HWPX file stay.
pub(crate) fn assign_object_numbers(doc: &mut Document) {
    let counters = AutoNumberCounters::new(doc, true, false);
    assign_auto_numbers_with_source(doc, counters);
}

/// Counts the number fields in the order of the document, for a file whose objects have no category. The parser of its
/// format gives the objects without a field their numbers.
pub(crate) fn assign_auto_numbers_from_fields(doc: &mut Document) {
    let counters = AutoNumberCounters::new(doc, false, true);
    assign_auto_numbers_with_source(doc, counters);
}

/// The numbers of the objects in the order of the document.
pub(crate) struct AutoNumberCounters {
    values: [u16; 6],
    current_objects: [Option<u16>; 3],
    use_object_categories: bool,
    assign_other_fields: bool,
    keep_notes: bool,
    in_caption: bool,
    /// A number is not the same as before.
    changed: bool,
}

/// The list of objects that a control belongs to. `None` for a control that is no object.
pub(crate) fn object_category(
    control: &crate::model::control::Control,
) -> Option<ObjectNumberingType> {
    use crate::model::control::Control;
    Some(match control {
        // The category 6 of HWP5 is not NONE (0). In a PDF of Hancom's program, a table with it takes the next number
        // of the tables, also if it has no caption. The model has no value for it, so the attribute decides.
        Control::Table(table)
            if table.common.numbering_type == ObjectNumberingType::None
                && (table.common.attr >> 26) & 7 == 6 =>
        {
            ObjectNumberingType::Table
        }
        Control::Table(table) => table.common.numbering_type,
        Control::Picture(picture) => picture.common.numbering_type,
        Control::Shape(shape) => shape.common().numbering_type,
        Control::Equation(equation) => equation.common.numbering_type,
        _ => return None,
    })
}

impl AutoNumberCounters {
    /// The counters at the start of a document, for objects only.
    pub(crate) fn of_objects(document: &Document) -> Self {
        Self::new(document, true, false)
    }

    fn new(document: &Document, use_object_categories: bool, assign_other_fields: bool) -> Self {
        let first = &document.doc_properties;
        Self {
            values: [
                first.page_start_num,
                first.footnote_start_num,
                first.endnote_start_num,
                first.picture_start_num,
                first.table_start_num,
                first.equation_start_num,
            ]
            .map(|number| number.saturating_sub(1)),
            current_objects: [None; 3],
            use_object_categories,
            assign_other_fields,
            keep_notes: false,
            in_caption: false,
            changed: false,
        }
    }

    /// A section can start with new numbers. 0 continues the numbers of the section before it.
    pub(crate) fn enter_section(&mut self, section: &SectionDef) {
        for (index, first) in [
            (0, section.page_num),
            (3, section.picture_num),
            (4, section.table_num),
            (5, section.equation_num),
        ] {
            if first > 0 {
                self.values[index] = first - 1;
            }
        }
    }

    pub(crate) fn restart(&mut self, new: &NewNumber) {
        if let Some(index) = counter_index_for_notes(new.number_type) {
            self.values[index] = new.number.saturating_sub(1);
        }
    }

    /// The number of an object. `None` for a control that is no object.
    pub(crate) fn enter_object(&mut self, control: &crate::model::control::Control) -> Option<u16> {
        if !self.use_object_categories {
            return None;
        }
        let index = match object_category(control)? {
            ObjectNumberingType::None => return Some(1),
            ObjectNumberingType::Picture => 3,
            ObjectNumberingType::Table => 4,
            ObjectNumberingType::Equation => 5,
        };
        self.values[index] = self.values[index].saturating_add(1);
        self.current_objects[index - 3] = Some(self.values[index]);
        Some(self.values[index])
    }
}

fn assign_auto_numbers_with_source(
    doc: &mut Document,
    mut counters: AutoNumberCounters,
) -> Vec<(usize, usize)> {
    let mut changed = Vec::new();
    for (section_index, section) in doc.sections.iter_mut().enumerate() {
        counters.enter_section(&section.section_def);
        for (index, para) in section.paragraphs.iter_mut().enumerate() {
            assign_auto_numbers_in_controls(
                &mut para.controls,
                &mut counters,
                non_note_counter_index,
                None,
            );
            if std::mem::take(&mut counters.changed) {
                changed.push((section_index, index));
            }
        }
    }
    changed
}

fn assign_auto_numbers_in_controls(
    controls: &mut [crate::model::control::Control],
    counters: &mut AutoNumberCounters,
    counter_index: fn(crate::model::control::AutoNumberType) -> Option<usize>,
    caption_number: Option<u16>,
) {
    use crate::model::control::Control;

    fn assign_caption_auto_numbers(
        caption: &mut Option<crate::model::shape::Caption>,
        counters: &mut AutoNumberCounters,
        counter_index: fn(crate::model::control::AutoNumberType) -> Option<usize>,
        object_number: u16,
    ) {
        if let Some(caption) = caption {
            let outside = std::mem::replace(&mut counters.in_caption, true);
            for para in &mut caption.paragraphs {
                assign_auto_numbers_in_controls(
                    &mut para.controls,
                    counters,
                    counter_index,
                    Some(object_number),
                );
            }
            counters.in_caption = outside;
        }
    }

    fn assign_text_box_auto_numbers(
        text_box: &mut Option<crate::model::shape::TextBox>,
        counters: &mut AutoNumberCounters,
        counter_index: fn(crate::model::control::AutoNumberType) -> Option<usize>,
    ) {
        if let Some(text_box) = text_box {
            for para in &mut text_box.paragraphs {
                assign_auto_numbers_in_controls(&mut para.controls, counters, counter_index, None);
            }
        }
    }

    for ctrl in controls.iter_mut() {
        let object_number = counters.enter_object(ctrl).unwrap_or(1);
        match ctrl {
            Control::AutoNumber(an) => {
                // As in the print of Hancom's program: a caption repeats the number of its object, and a field outside the
                // objects shows the number of the last one. A field does not count. The caption of an object without a
                // category shows 1, also if the numbers start with another one.
                if counters.use_object_categories
                    && matches!(
                        an.number_type,
                        AutoNumberType::Picture | AutoNumberType::Table | AutoNumberType::Equation
                    )
                {
                    let index = counter_index_for_notes(an.number_type).unwrap();
                    let number = caption_number
                        .or(counters.current_objects[index - 3])
                        .unwrap_or(1);
                    counters.changed |= an.assigned_number != number;
                    an.assigned_number = number;
                    // The file stores `number` only as a copy, so the shown number does not replace it.
                    continue;
                }
                let note = matches!(
                    an.number_type,
                    AutoNumberType::Footnote | AutoNumberType::Endnote
                );
                if !counters.assign_other_fields || (note && counters.keep_notes) {
                    continue;
                }
                // A heading outside the text of a note shows the number that the file stores, and a note in a caption too. The
                // text of each other note gets the next number.
                let counts = counter_index(an.number_type).is_some() && !counters.in_caption;
                if note && !counts && an.number > 0 {
                    counters.changed |= an.assigned_number != an.number;
                    an.assigned_number = an.number;
                    continue;
                }
                let index = counter_index(an.number_type).or_else(|| {
                    note.then(|| counter_index_for_notes(an.number_type))
                        .flatten()
                });
                if let Some(idx) = index {
                    counters.values[idx] += 1;
                    counters.changed |= an.assigned_number != counters.values[idx];
                    an.assigned_number = counters.values[idx];
                    an.number = counters.values[idx];
                }
            }
            Control::Table(table) => {
                for cell in &mut table.cells {
                    for para in &mut cell.paragraphs {
                        assign_auto_numbers_in_controls(
                            &mut para.controls,
                            counters,
                            counter_index,
                            None,
                        );
                    }
                }
                assign_caption_auto_numbers(
                    &mut table.caption,
                    counters,
                    counter_index,
                    object_number,
                );
            }
            Control::Picture(pic) => {
                assign_caption_auto_numbers(
                    &mut pic.caption,
                    counters,
                    counter_index,
                    object_number,
                );
            }
            Control::Equation(equation) => {
                assign_caption_auto_numbers(
                    &mut equation.caption,
                    counters,
                    counter_index,
                    object_number,
                );
            }
            Control::Shape(shape) => {
                use crate::model::shape::ShapeObject;

                match shape.as_mut() {
                    ShapeObject::Line(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Rectangle(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Ellipse(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Arc(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Polygon(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Curve(s) => {
                        assign_caption_auto_numbers(
                            &mut s.drawing.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Group(s) => {
                        assign_caption_auto_numbers(
                            &mut s.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                    }
                    ShapeObject::Picture(s) => {
                        assign_caption_auto_numbers(
                            &mut s.caption,
                            counters,
                            counter_index,
                            object_number,
                        );
                    }
                    ShapeObject::Chart(s) => {
                        if s.caption.is_some() {
                            assign_caption_auto_numbers(
                                &mut s.caption,
                                counters,
                                counter_index,
                                object_number,
                            );
                        } else {
                            assign_caption_auto_numbers(
                                &mut s.drawing.caption,
                                counters,
                                counter_index,
                                object_number,
                            );
                        }
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                    ShapeObject::Ole(s) => {
                        if s.caption.is_some() {
                            assign_caption_auto_numbers(
                                &mut s.caption,
                                counters,
                                counter_index,
                                object_number,
                            );
                        } else {
                            assign_caption_auto_numbers(
                                &mut s.drawing.caption,
                                counters,
                                counter_index,
                                object_number,
                            );
                        }
                        assign_text_box_auto_numbers(
                            &mut s.drawing.text_box,
                            counters,
                            counter_index,
                        );
                    }
                }
            }
            Control::Header(h) => {
                for para in &mut h.paragraphs {
                    assign_auto_numbers_in_controls(
                        &mut para.controls,
                        counters,
                        counter_index,
                        None,
                    );
                }
            }
            Control::Footer(f) => {
                for para in &mut f.paragraphs {
                    assign_auto_numbers_in_controls(
                        &mut para.controls,
                        counters,
                        counter_index,
                        None,
                    );
                }
            }
            Control::Footnote(fn_) => {
                for para in &mut fn_.paragraphs {
                    assign_auto_numbers_in_controls(
                        &mut para.controls,
                        counters,
                        footnote_counter_index,
                        None,
                    );
                }
            }
            Control::Endnote(en) => {
                for para in &mut en.paragraphs {
                    assign_auto_numbers_in_controls(
                        &mut para.controls,
                        counters,
                        endnote_counter_index,
                        None,
                    );
                }
            }
            Control::NewNumber(new) => counters.restart(new),
            _ => {}
        }
    }
}
