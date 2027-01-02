//! All paragraphs and objects of the body, in the order of the text: also those in tables, text boxes, captions, headers
//! and notes. `shared` reads them, and `exclusive` changes them. Both have the same order.

use super::control::Control;
use super::paragraph::Paragraph;
use super::shape::{Caption, CommonObjAttr, ShapeObject};
use super::table::Table;

macro_rules! each_part {
    ($name:ident, $drawing:ident, $common:ident $(, $exclusive:tt)?) => {
        pub(crate) mod $name {
            use super::*;

            /// A paragraph comes before the objects in it, and an object before its paragraphs.
            pub(crate) enum Part<'a> {
                Paragraph(&'a $($exclusive)? Paragraph),
                /// A table also comes as an object, after this.
                Table(&'a $($exclusive)? Table),
                Object(&'a $($exclusive)? CommonObjAttr),
            }

            type Visit<'a> = &'a mut dyn FnMut(Part<'_>);

            pub(crate) fn paragraphs(paragraphs: &$($exclusive)? [Paragraph], visit: Visit<'_>) {
                for paragraph in paragraphs {
                    visit(Part::Paragraph(paragraph));
                    for control in &$($exclusive)? paragraph.controls {
                        self::control(control, visit);
                    }
                }
            }

            fn caption(caption: &$($exclusive)? Option<Caption>, visit: Visit<'_>) {
                if let Some(caption) = caption {
                    paragraphs(&$($exclusive)? caption.paragraphs, visit);
                }
            }

            fn shape(shape: &$($exclusive)? ShapeObject, visit: Visit<'_>) {
                visit(Part::Object(shape.$common()));
                if let Some(drawing) = shape.$drawing() {
                    if let Some(text_box) = &$($exclusive)? drawing.text_box {
                        paragraphs(&$($exclusive)? text_box.paragraphs, visit);
                    }
                    caption(&$($exclusive)? drawing.caption, visit);
                }
                match shape {
                    ShapeObject::Group(group) => {
                        caption(&$($exclusive)? group.caption, visit);
                        for child in &$($exclusive)? group.children {
                            self::shape(child, visit);
                        }
                    }
                    ShapeObject::Picture(picture) => {
                        caption(&$($exclusive)? picture.caption, visit);
                    }
                    _ => {}
                }
            }

            fn control(control: &$($exclusive)? Control, visit: Visit<'_>) {
                match control {
                    Control::Table(table) => {
                        visit(Part::Table(table));
                        visit(Part::Object(&$($exclusive)? table.common));
                        for cell in &$($exclusive)? table.cells {
                            paragraphs(&$($exclusive)? cell.paragraphs, visit);
                        }
                        caption(&$($exclusive)? table.caption, visit);
                    }
                    Control::Picture(picture) => {
                        visit(Part::Object(&$($exclusive)? picture.common));
                        caption(&$($exclusive)? picture.caption, visit);
                    }
                    Control::Shape(shape) => self::shape(shape, visit),
                    Control::Equation(equation) => {
                        visit(Part::Object(&$($exclusive)? equation.common));
                        caption(&$($exclusive)? equation.caption, visit);
                    }
                    Control::Header(header) => paragraphs(&$($exclusive)? header.paragraphs, visit),
                    Control::Footer(footer) => paragraphs(&$($exclusive)? footer.paragraphs, visit),
                    Control::Footnote(note) => paragraphs(&$($exclusive)? note.paragraphs, visit),
                    Control::Endnote(note) => paragraphs(&$($exclusive)? note.paragraphs, visit),
                    Control::HiddenComment(comment) => {
                        paragraphs(&$($exclusive)? comment.paragraphs, visit);
                    }
                    _ => {}
                }
            }
        }
    };
}

each_part!(shared, drawing, common);
each_part!(exclusive, drawing_mut, common_mut, mut);
