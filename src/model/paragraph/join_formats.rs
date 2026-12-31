//! Letter formats that a join of two paragraphs loses, and that undo must bring back.
//!
//! After a join, no letter has the format of an empty paragraph or of the end of a paragraph. The
//! division of undo cannot find these formats, so the join saves them.

use super::{CharShapeRef, ParaMeta, Paragraph};
use serde::{Deserialize, Serialize};

/// The letter formats of both paragraphs before the join.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinFormats {
    previous: SavedFormats,
    removed: SavedFormats,
}

/// `char_shapes` of one paragraph, and the values that identify its content.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct SavedFormats {
    /// Place of the first letter, place of the last letter, number of controls.
    content: (Option<u32>, Option<u32>, usize),
    /// Start position and id of each format.
    shapes: Vec<(u32, u32)>,
}

impl SavedFormats {
    fn of(para: &Paragraph) -> Self {
        Self {
            content: Self::content(para),
            shapes: para
                .char_shapes
                .iter()
                .map(|shape| (shape.start_pos, shape.char_shape_id))
                .collect(),
        }
    }

    fn content(para: &Paragraph) -> (Option<u32>, Option<u32>, usize) {
        (
            para.char_offsets.first().copied(),
            para.char_offsets.last().copied(),
            para.controls.len(),
        )
    }

    /// The positions are correct only for the same content. For other content, nothing changes.
    fn restore(self, para: &mut Paragraph) {
        if self.shapes.is_empty() || self.content != Self::content(para) {
            return;
        }
        para.char_shapes = self
            .shapes
            .into_iter()
            .map(|(start_pos, char_shape_id)| CharShapeRef {
                start_pos,
                char_shape_id,
            })
            .collect();
    }
}

/// If all letters of both paragraphs have one format, a division gives the same formats again.
fn have_one_equal_format(a: &Paragraph, b: &Paragraph) -> bool {
    match (a.char_shapes.as_slice(), b.char_shapes.as_slice()) {
        ([a], [b]) => a.start_pos == 0 && b.start_pos == 0 && a.char_shape_id == b.char_shape_id,
        _ => false,
    }
}

impl Paragraph {
    /// Data of this paragraph before `previous` takes its content. Undo needs it.
    pub(crate) fn capture_join_meta(&self, previous: &Paragraph) -> ParaMeta {
        ParaMeta {
            join_formats: (!have_one_equal_format(previous, self)).then(|| JoinFormats {
                previous: SavedFormats::of(previous),
                removed: SavedFormats::of(self),
            }),
            previous_number: previous.replaced_number(self),
            ..self.capture_meta()
        }
    }

    /// `split_at` for undo of a join. This paragraph gets its former formats again. `apply_meta`
    /// does the same for the new paragraph. Without `meta`, it is an Enter from the user.
    pub(crate) fn split_at_join(
        &mut self,
        char_offset: usize,
        meta: Option<&ParaMeta>,
    ) -> Paragraph {
        let number = self.instance_id();
        let mut new_para = self.split_at(char_offset);
        self.give_number_with_text(number, &mut new_para);
        if let Some(previous) = meta.and_then(|meta| meta.previous_number) {
            self.set_instance_id(previous);
        }
        if let Some(formats) = meta.and_then(|meta| meta.join_formats.as_ref()) {
            formats.previous.clone().restore(self);
        }
        new_para
    }

    pub(super) fn restore_removed_formats(&mut self, formats: Option<JoinFormats>) {
        if let Some(formats) = formats {
            formats.removed.restore(self);
        }
    }
}
