//! The end of a field can be in a later paragraph than its begin, but always in the same list of paragraphs: a field of a
//! cell ends in this cell. Hancom's program does not open a HWPX file with the end of a field that is not open. A command
//! that takes paragraphs out of a list, or puts them into another one, can separate the two. Then the field ends where its
//! begin is.
use std::collections::{HashMap, HashSet};

use crate::model::control::{Control, Field};
use crate::model::document::{Document, Section};
use crate::model::identity::walk::{walk, walk_ref, Node, RefNode};
use crate::model::paragraph::{FieldRange, OrphanFieldEnd, Paragraph};
use crate::parser::body_text::{field_is_memo, memo_field_number};
use crate::parser::tags::FIELD_MEMO;
use crate::storage::Unbounded;

/// How many fields with each number are open.
type OpenFields = HashMap<u32, usize>;

/// The fields that begin in this paragraph and do not end in it, with the index of their control.
fn open_fields(paragraph: &Paragraph) -> impl Iterator<Item = (usize, &Field)> {
    let controls = paragraph.controls.iter().enumerate();
    controls.filter_map(|(index, control)| match control {
        Control::Field(field) => {
            let mut ranges = paragraph.field_ranges.iter();
            (!ranges.any(|range| range.control_idx == index)).then_some((index, field))
        }
        _ => None,
    })
}

/// The ends in one list of paragraphs whose field is not open: the paragraph and the index of the end.
fn ends_without_begin(paragraphs: &[Paragraph], open: &mut OpenFields) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (at, paragraph) in paragraphs.iter().enumerate() {
        for (_, field) in open_fields(paragraph) {
            *open.entry(field.field_id).or_default() += 1;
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

/// Puts the end of a field before the character `at`.
fn add_end(paragraph: &mut Paragraph, at: usize, end: OrphanFieldEnd) {
    let begin = open_fields(paragraph).find(|(_, field)| field.field_id == end.begin_id_ref);
    let range = begin.map(|(control_idx, _)| {
        let positions = paragraph.control_text_positions();
        let start = positions[control_idx].min(at);
        // The objects between the begin and the end. Without a letter between them, all objects after the begin are inside.
        let inside = |place: &&usize| **place < at || start == at;
        FieldRange {
            start_char_idx: start,
            end_char_idx: at,
            control_idx,
            end_field_id: end.field_id,
            inner_slot_count: positions[control_idx + 1..].iter().filter(inside).count(),
        }
    });
    paragraph.shift_for_control_slot_insert(at);
    paragraph.char_count += 8;
    paragraph.has_para_text = true;
    match range {
        Some(range) => {
            paragraph.field_ranges.push(range);
            (paragraph.field_ranges).sort_by_key(|range| (range.start_char_idx, range.control_idx));
        }
        None => {
            let ends = &mut paragraph.orphan_field_ends;
            let place = ends.partition_point(|other| other.char_idx <= at);
            ends.insert(
                place,
                OrphanFieldEnd {
                    char_idx: at,
                    ..end
                },
            );
        }
    }
    paragraph.invalidate_layout_inputs();
}

/// The end of a field that has none.
fn end_of(field: &Field) -> OrphanFieldEnd {
    let is_memo = field_is_memo(field);
    OrphanFieldEnd {
        char_idx: 0,
        begin_id_ref: field.field_id,
        field_id: field.instance_id.unwrap_or(0),
        begin_ctrl_id: if is_memo { FIELD_MEMO } else { field.ctrl_id },
        memo_index: if is_memo { memo_field_number(field) } else { 0 },
    }
}

/// For paragraphs in a new list. An end without a begin goes away. A field without an end gets one after the last
/// character of the list.
pub(crate) fn close_fields(paragraphs: &mut [Paragraph]) {
    remove_from_list(paragraphs, &mut OpenFields::new());
    let ends: HashSet<u32> = (paragraphs.iter())
        .flat_map(|paragraph| &paragraph.orphan_field_ends)
        .map(|end| end.begin_id_ref)
        .collect();
    let without_end: Vec<OrphanFieldEnd> = (paragraphs.iter())
        .flat_map(|paragraph| open_fields(paragraph).map(|(_, field)| field))
        .filter(|field| !ends.contains(&field.field_id))
        .map(end_of)
        .collect();
    let Some(last) = paragraphs.last_mut() else {
        return;
    };
    // The field that began last ends first.
    for end in without_end.into_iter().rev() {
        add_end(last, last.text.chars().count(), end);
    }
}

/// Closes the fields of copied paragraphs, also in their objects.
pub(crate) fn close_copied_fields(copied: &mut [Paragraph]) {
    walk(copied, |node| {
        if let Node::Paragraphs(list) = node {
            close_fields(list);
        }
        Ok(())
    })
    .expect("the visitor has no error");
}

/// The ends in these paragraphs of fields that began in an earlier one. Call it before a command removes a part of them.
pub(crate) fn ends_in(paragraphs: &[Paragraph]) -> Vec<OrphanFieldEnd> {
    (paragraphs.iter())
        .flat_map(|paragraph| &paragraph.orphan_field_ends)
        .filter(|end| end.begin_id_ref != 0)
        .cloned()
        .collect()
}

/// The numbers of the fields that begin in these paragraphs and do not end in the paragraph of their begin.
pub(crate) fn begins_in(paragraphs: &[Paragraph]) -> Vec<u32> {
    (paragraphs.iter())
        .flat_map(|paragraph| open_fields(paragraph).map(|(_, field)| field.field_id))
        .filter(|id| *id != 0)
        .collect()
}

/// Removes the ends of these fields, and gives the paragraphs that had one.
pub(crate) fn remove_ends_of(fields: &[u32], paragraphs: &mut [Paragraph]) -> Vec<usize> {
    let mut changed = Vec::new();
    for (at, paragraph) in paragraphs.iter_mut().enumerate() {
        let ends = &paragraph.orphan_field_ends;
        let ends: Vec<usize> = (0..ends.len())
            .filter(|&index| fields.contains(&ends[index].begin_id_ref))
            .collect();
        for &index in ends.iter().rev() {
            paragraph.remove_orphan_field_end(index);
        }
        if !ends.is_empty() {
            changed.push(at);
        }
    }
    changed
}

/// Gives an open field its end again after a command removed it. `is_open` tells if a field is open before `paragraph`.
pub(crate) fn keep_ends(
    ends: Vec<OrphanFieldEnd>,
    is_open: impl Fn(u32) -> bool,
    paragraph: &mut Paragraph,
    at: usize,
) {
    for end in ends {
        let id = end.begin_id_ref;
        let has_end = (paragraph.orphan_field_ends.iter()).any(|end| end.begin_id_ref == id);
        let begins_here = begins_in(std::slice::from_ref(paragraph)).contains(&id);
        if !has_end && (begins_here || is_open(id)) {
            let at = at.min(paragraph.text.chars().count());
            add_end(paragraph, at, end);
        }
    }
}

/// The same for a place in a list: the paragraph and the character.
pub(crate) fn keep_ends_at(
    ends: Vec<OrphanFieldEnd>,
    list: &mut [Paragraph],
    (para, at): (usize, usize),
) {
    if ends.is_empty() {
        return;
    }
    let (before, rest) = list.split_at_mut(para);
    if let Some(paragraph) = rest.first_mut() {
        keep_ends(ends, |id| begins_in(before).contains(&id), paragraph, at);
    }
}

/// The same for the body. A field of the body can begin in an earlier section.
pub(crate) fn keep_ends_in_body(
    ends: Vec<OrphanFieldEnd>,
    sections: &mut [Section],
    (section, para, at): (usize, usize, usize),
) {
    if ends.is_empty() {
        return;
    }
    let (earlier, rest) = sections.split_at_mut(section);
    let (before, rest) = rest[0].paragraphs.split_at_mut(para);
    let is_open = |id: u32| {
        let mut earlier = earlier.iter();
        begins_in(before).contains(&id)
            || earlier.any(|section| begins_in(&section.paragraphs).contains(&id))
    };
    if let Some(paragraph) = rest.first_mut() {
        keep_ends(ends, is_open, paragraph, at);
    }
}

/// For paragraphs in another order. If the end of a field is now before its begin, the field ends with the paragraph of
/// its begin.
pub(crate) fn order_ends(paragraphs: &mut [Paragraph]) {
    for (at, index) in ends_without_begin(paragraphs, &mut OpenFields::new())
        .into_iter()
        .rev()
    {
        let end = paragraphs[at].orphan_field_ends[index].clone();
        let begin = paragraphs[at..].iter().position(|paragraph| {
            begins_in(std::slice::from_ref(paragraph)).contains(&end.begin_id_ref)
        });
        if let Some(begin) = begin {
            paragraphs[at].remove_orphan_field_end(index);
            let paragraph = &mut paragraphs[at + begin];
            add_end(paragraph, paragraph.text.chars().count(), end);
        }
    }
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

/// After a deletion of the begin of a field, its end can stay in a later paragraph. A file has no such end.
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
