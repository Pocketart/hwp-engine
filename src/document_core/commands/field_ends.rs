//! The end of a field can be in a later paragraph than its begin. Hancom's program does not open a HWPX file with the
//! end of a field that is not open. A copy of the last paragraph of a field makes such an end, and a deletion of its
//! first paragraph leaves one.
use std::collections::{HashMap, HashSet};

use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::document::Document;
use crate::model::identity::walk::{walk, walk_ref, Node, RefNode};
use crate::model::paragraph::Paragraph;
use crate::storage::Unbounded;

/// How many fields with each number are open.
type OpenFields = HashMap<u32, usize>;

/// The ends in one list of paragraphs whose field is not open: the paragraph and the index of the end.
fn ends_without_begin(paragraphs: &[Paragraph], open: &mut OpenFields) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (at, paragraph) in paragraphs.iter().enumerate() {
        for (index, control) in paragraph.controls.iter().enumerate() {
            if let Control::Field(field) = control {
                let ends_here =
                    (paragraph.field_ranges.iter()).any(|range| range.control_idx == index);
                if !ends_here {
                    *open.entry(field.field_id).or_default() += 1;
                }
            }
        }
        for (index, end) in paragraph.orphan_field_ends.iter().enumerate() {
            // No format writes an end without a number.
            if end.begin_id_ref == 0 {
                continue;
            }
            match open.get_mut(&end.begin_id_ref) {
                Some(count) if *count > 0 => *count -= 1,
                _ => found.push((at, index)),
            }
        }
    }
    found
}

fn remove_from_list(paragraphs: &mut [Paragraph], open: &mut OpenFields) {
    for (at, index) in ends_without_begin(paragraphs, open).into_iter().rev() {
        paragraphs[at].remove_orphan_field_end(index);
    }
}

/// Removes the second end of a field from copied paragraphs, also in their objects. Cut paragraphs keep an end whose
/// begin stayed in the document.
pub(crate) fn remove_second_ends(
    document: &Document,
    copied: &mut [Paragraph],
) -> Result<(), HwpError> {
    let mut ends_of_document = None;
    walk(copied, |node| {
        let Node::Paragraphs(list) = node else {
            return Ok(());
        };
        for (at, index) in ends_without_begin(list, &mut OpenFields::new())
            .into_iter()
            .rev()
        {
            let ends = ends_of_document.get_or_insert_with(|| ends_of(document));
            if ends.contains(&list[at].orphan_field_ends[index].begin_id_ref) {
                list[at].remove_orphan_field_end(index);
            }
        }
        Ok(())
    })
}

/// The numbers of all fields that end in a later paragraph.
fn ends_of(document: &Document) -> HashSet<u32> {
    let mut ends = HashSet::new();
    for section in &document.sections {
        let Ok(()) = walk_ref(&section.paragraphs, &Unbounded, |node| {
            if let RefNode::Paragraph(paragraph) = node {
                ends.extend((paragraph.orphan_field_ends.iter()).map(|end| end.begin_id_ref));
            }
            Ok(())
        });
    }
    ends
}

/// A field of the body can go on into the next section. A field of a cell, a text box or a note ends there.
pub(crate) fn has_ends_without_begin(document: &Document) -> bool {
    let mut body = OpenFields::new();
    document.sections.iter().any(|section| {
        let mut found = false;
        let mut is_body = true;
        let Ok(()) = walk_ref(&section.paragraphs, &Unbounded, |node| {
            if let RefNode::Paragraphs(list) = node {
                let mut own = OpenFields::new();
                let open = if is_body { &mut body } else { &mut own };
                found |= !ends_without_begin(list, open).is_empty();
                is_body = false;
            }
            Ok(())
        });
        found
    })
}

pub(crate) fn remove_ends_without_begin_from(document: &mut Document) {
    let mut body = OpenFields::new();
    for section in &mut document.sections {
        let mut is_body = true;
        walk(&mut section.paragraphs, |node| {
            if let Node::Paragraphs(list) = node {
                let mut own = OpenFields::new();
                remove_from_list(list, if is_body { &mut body } else { &mut own });
                is_body = false;
            }
            Ok(())
        })
        .expect("the visitor has no error");
    }
}
