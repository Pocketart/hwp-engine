//! The alignment of the text in a new document, table, text box, header and footer.
//!
//! It is left, as in most word processors. Hancom's program takes the alignment of its blank document, which is
//! justified, or of the paragraph at the cursor. The text that a document has already does not change.

use crate::document_core::DocumentCore;
use crate::model::document::Document;
use crate::model::style::{Alignment, ParaShapeMods};

impl DocumentCore {
    /// `None` is the way of Hancom's program.
    pub fn set_new_text_alignment_native(&mut self, alignment: Option<Alignment>) {
        self.new_text_alignment = alignment;
    }

    /// The paragraph shape for the text of a new object. `base` is the shape of the paragraph at the cursor.
    pub(super) fn para_shape_of_new_text(&mut self, base: u16) -> u16 {
        let shapes = self.document.doc_info.para_shapes.len();
        // A damaged file can have a paragraph without its shape. There is nothing to copy then.
        if self.new_text_alignment.is_none() || usize::from(base) >= shapes {
            return base;
        }
        let mods = ParaShapeMods {
            alignment: self.new_text_alignment,
            ..Default::default()
        };
        let shape = self.document.find_or_create_para_shape(base, &mods);
        // No paragraph has the new shape yet, so all measurements of the document stay correct.
        if self.document.doc_info.para_shapes.len() > shapes && !self.take_styles_of_format(&[]) {
            self.rebuild_resolved_styles();
        }
        shape
    }

    /// Changes the justified shapes of the blank document. Its styles use them.
    pub(super) fn align_blank_document(&self, document: &mut Document) {
        let Some(alignment) = self.new_text_alignment else {
            return;
        };
        for shape in &mut document.doc_info.para_shapes {
            if shape.alignment == Alignment::Justify {
                shape.alignment = alignment;
                shape.raw_data = None;
            }
        }
        // The bytes of the template have the old shapes and the old place of the caret.
        document.doc_info.raw_stream = None;
        document.doc_properties.raw_data = None;
    }
}
