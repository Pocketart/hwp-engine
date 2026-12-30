//! Removes the images and objects that a document no longer uses, before a save.
//!
//! `ImageAttr.bin_data_id` is a position in `bin_data_content` that starts with 1. If an item goes away, each
//! reference to an item after it must change too. If not, a picture shows the image of another picture.
//! `BinDataContent.id` is another number: it is in the name of the stream (`BIN%04X`) and never changes here.
//!
//! | Reference | Where |
//! | --- | --- |
//! | `Picture.image_attr.bin_data_id` | pictures in paragraphs, master pages and groups |
//! | `DrawingObjAttr.fill.image.bin_data_id` | the fill of all shapes |
//! | `BorderFill.fill.image.bin_data_id` | the styles. It is always in use, also if no paragraph has this border |
//! | `Bullet::image_reference()` | the styles. It is always in use |
//! | `OleShape.bin_data_id` | OLE objects, as `u32` |
//! | `OleShape.chart_switch_fallback` | the OLE object beside a chart of an HWPX file |
//!
//! A chart of an HWPX file has a storage id of 60000 or more as its `bin_data_id`. This number is no position. It
//! stays, and its item is in use.
//!
//! **An embedded font has a storage id, not a position.** `Font::resolved_bin_data_id` and
//! `SubstFont::resolved_bin_data_id` are equal to `BinDataContent.id`. These items stay, and these numbers do not
//! change.

use std::collections::BTreeSet;

use crate::model::control::Control;
use crate::model::document::Document;
use crate::model::paragraph::Paragraph;
use crate::model::shape::{Caption, DrawingObjAttr, OleShape, ShapeObject};
use crate::model::style::Bullet;

/// How many items there were and are.
///
/// It has no number of bytes: `BinDataBytes::len()` decompresses the item, only to delete it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BinDataPruneReport {
    /// Items before.
    pub before: usize,
    /// Items after.
    pub after: usize,
}

impl BinDataPruneReport {
    /// How many items went away.
    pub fn removed(&self) -> usize {
        self.before.saturating_sub(self.after)
    }
}

/// Makes a function that visits all `u16` references to an image or object in a document. The second argument says
/// that the save writes this reference as its original record, which is possible in a master page.
///
/// The search reads a document, and the change of the references writes it. Both come from this one text, so that they
/// always visit the same places.
macro_rules! visit_bin_data_refs {
    ($name:ident, $drawing:ident, $wide:ident, $bullet:ident, $($mutable:tt)?) => {
        fn $name(doc: &$($mutable)? Document, f: &mut dyn FnMut(&$($mutable)? u16, bool)) {
            type Found<'a> = &'a mut dyn FnMut(&$($mutable)? u16);

            fn visit_drawing(drawing: &$($mutable)? DrawingObjAttr, f: Found) {
                if let Some(image) = &$($mutable)? drawing.fill.image {
                    f(&$($mutable)? image.bin_data_id);
                }
                if let Some(text_box) = &$($mutable)? drawing.text_box {
                    visit_paragraphs(&$($mutable)? text_box.paragraphs, f);
                }
                visit_caption(&$($mutable)? drawing.caption, f);
            }

            fn visit_caption(caption: &$($mutable)? Option<Caption>, f: Found) {
                if let Some(caption) = caption {
                    visit_paragraphs(&$($mutable)? caption.paragraphs, f);
                }
            }

            fn visit_shape(shape: &$($mutable)? ShapeObject, f: Found) {
                match shape {
                    // These two have a caption, but no drawing.
                    ShapeObject::Picture(picture) => {
                        f(&$($mutable)? picture.image_attr.bin_data_id);
                        visit_caption(&$($mutable)? picture.caption, f);
                    }
                    ShapeObject::Group(group) => {
                        for child in &$($mutable)? group.children {
                            visit_shape(child, f);
                        }
                        visit_caption(&$($mutable)? group.caption, f);
                    }
                    ShapeObject::Chart(chart) => {
                        visit_drawing(&$($mutable)? chart.drawing, f);
                        visit_caption(&$($mutable)? chart.caption, f);
                    }
                    ShapeObject::Ole(ole) => visit_ole(ole, f),
                    _ => {
                        if let Some(drawing) = shape.$drawing() {
                            visit_drawing(drawing, f);
                        }
                    }
                }
            }

            fn visit_ole(ole: &$($mutable)? OleShape, f: Found) {
                visit_drawing(&$($mutable)? ole.drawing, f);
                visit_caption(&$($mutable)? ole.caption, f);
                $wide(&$($mutable)? ole.bin_data_id, f);
                // The save as HWPX writes this object beside its chart.
                if let Some(fallback) = &$($mutable)? ole.chart_switch_fallback {
                    visit_ole(fallback, f);
                }
            }

            fn visit_paragraphs(paragraphs: &$($mutable)? [Paragraph], f: Found) {
                for control in paragraphs
                    .into_iter()
                    .flat_map(|paragraph| &$($mutable)? paragraph.controls)
                {
                    match control {
                        Control::Picture(picture) => {
                            f(&$($mutable)? picture.image_attr.bin_data_id);
                            visit_caption(&$($mutable)? picture.caption, f);
                        }
                        Control::Equation(equation) => {
                            visit_caption(&$($mutable)? equation.caption, f);
                        }
                        Control::Shape(shape) => visit_shape(shape, f),
                        Control::Table(table) => {
                            for cell in &$($mutable)? table.cells {
                                visit_paragraphs(&$($mutable)? cell.paragraphs, f);
                            }
                            visit_caption(&$($mutable)? table.caption, f);
                        }
                        Control::Header(h) => visit_paragraphs(&$($mutable)? h.paragraphs, f),
                        Control::Footer(h) => visit_paragraphs(&$($mutable)? h.paragraphs, f),
                        Control::Footnote(n) => visit_paragraphs(&$($mutable)? n.paragraphs, f),
                        Control::Endnote(n) => visit_paragraphs(&$($mutable)? n.paragraphs, f),
                        Control::HiddenComment(c) => visit_paragraphs(&$($mutable)? c.paragraphs, f),
                        Control::Field(field) => {
                            visit_paragraphs(&$($mutable)? field.memo_paragraphs, f);
                        }
                        Control::SectionDef(section_def) => {
                            for master_page in &$($mutable)? section_def.master_pages {
                                visit_paragraphs(&$($mutable)? master_page.paragraphs, f);
                            }
                        }
                        _ => {}
                    }
                }
            }

            for section in &$($mutable)? doc.sections {
                visit_paragraphs(&$($mutable)? section.paragraphs, &mut |id| f(id, false));
                let raw_base = section
                    .section_def
                    .extra_child_records
                    .iter()
                    .any(|record| record.tag_id == crate::parser::tags::HWPTAG_LIST_HEADER);
                let raw_tail = section
                    .trailing_lists
                    .as_ref()
                    .is_some_and(crate::model::section_tail::holds_master_lists);
                for master in &$($mutable)? section.section_def.master_pages {
                    let raw = raw_base || (master.is_extension && raw_tail);
                    visit_paragraphs(&$($mutable)? master.paragraphs, &mut |id| f(id, raw));
                }
            }
            // The borders and the bullets are in no paragraph, so their images are always in use.
            for border_fill in &$($mutable)? doc.doc_info.border_fills {
                if let Some(image) = &$($mutable)? border_fill.fill.image {
                    f(&$($mutable)? image.bin_data_id, false);
                }
            }
            for bullet in &$($mutable)? doc.doc_info.bullets {
                $bullet(bullet, &mut |id| f(id, false));
            }
        }
    };
}

visit_bin_data_refs!(read_bin_data_refs, drawing, read_wide, read_bullet,);
visit_bin_data_refs!(
    change_bin_data_refs,
    drawing_mut,
    change_wide,
    change_bullet,
    mut
);

/// An OLE object has a `u32`. A number that does not fit into `u16` is no position in the list.
fn read_wide(id: &u32, f: &mut dyn FnMut(&u16)) {
    if let Ok(id) = u16::try_from(*id) {
        f(&id);
    }
}

fn change_wide(value: &mut u32, f: &mut dyn FnMut(&mut u16)) {
    if let Ok(mut id) = u16::try_from(*value) {
        f(&mut id);
        *value = u32::from(id);
    }
}

fn read_bullet(bullet: &Bullet, f: &mut dyn FnMut(&u16)) {
    if let Some(id) = bullet.image_reference() {
        f(&id);
    }
}

/// Writes into the field that `image_reference` reads. A number only becomes smaller, so it fits into `u8`.
fn change_bullet(bullet: &mut Bullet, f: &mut dyn FnMut(&mut u16)) {
    let Some(mut id) = bullet.image_reference() else {
        return;
    };
    f(&mut id);
    if bullet.raw_para_head.is_none() {
        bullet.image_data[3] = u8::try_from(id).unwrap_or(bullet.image_data[3]);
    } else {
        bullet.image_bullet = i32::from(id);
    }
}

/// Embedded resources retain their storage ID. Empty external links are tracked by
/// slot because an HWP Link record does not have an embedded storage ID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BinDataRetentionKey {
    Storage(u16),
    ExternalLink(usize),
}

pub(crate) fn retention_key(doc: &Document, index: usize) -> BinDataRetentionKey {
    let content = &doc.bin_data_content[index];
    if crate::model::bin_data::is_link_slot(content, doc.doc_info.bin_data_list.get(index)) {
        BinDataRetentionKey::ExternalLink(index)
    } else {
        BinDataRetentionKey::Storage(content.id)
    }
}

/// The positions in `bin_data_content` that are in use, from 0. An item with the storage id of an embedded font, or
/// with a key in `keep_loaded`, is in use too.
fn live_positions(
    doc: &Document,
    keep_loaded: &BTreeSet<BinDataRetentionKey>,
    preserve_hwp_raw: bool,
) -> BTreeSet<usize> {
    let before = doc.bin_data_content.len();

    // 1. The positions that the document uses. A number after the end of the list is no position.
    let mut referenced: BTreeSet<usize> = BTreeSet::new();
    let mut raw_end = 0;
    let mut storage_refs = BTreeSet::new();
    read_bin_data_refs(doc, &mut |id, raw| {
        if *id > 0 && (*id as usize) <= before {
            referenced.insert(*id as usize - 1);
            if preserve_hwp_raw && raw {
                raw_end = raw_end.max(usize::from(*id));
            }
        } else if usize::from(*id) > before {
            storage_refs.insert(*id);
        }
    });
    // An HWP file keeps the original records of a master page, with the old positions. So all items up to the last of
    // these positions stay.
    referenced.extend(0..raw_end);

    // 1a. A number after the end is a storage id, as for the painting of a page: a chart of an HWPX file.
    for id in storage_refs {
        if let Some(index) = crate::model::bin_data::content_index(&doc.bin_data_content, id) {
            referenced.insert(index);
        }
    }

    // 1b. The items of embedded fonts. Their numbers are storage ids too.
    let kept_storage: BTreeSet<u16> = doc
        .doc_info
        .font_faces
        .iter()
        .flatten()
        .flat_map(|font| {
            [
                font.is_embedded
                    .then_some(font.resolved_bin_data_id)
                    .flatten(),
                font.subst_font
                    .as_ref()
                    .and_then(|sf| sf.is_embedded.then_some(sf.resolved_bin_data_id).flatten()),
            ]
        })
        .flatten()
        .collect();
    if !kept_storage.is_empty() || !keep_loaded.is_empty() {
        for index in 0..before {
            let key = retention_key(doc, index);
            if keep_loaded.contains(&key)
                || matches!(key, BinDataRetentionKey::Storage(id) if kept_storage.contains(&id))
            {
                referenced.insert(index);
            }
        }
    }
    referenced
}

/// How many references go to this item. A reference is a position or a storage id, as `content_index` says.
pub(crate) fn count_slot_refs(doc: &Document, index: usize) -> usize {
    let mut ids = Vec::new();
    read_bin_data_refs(doc, &mut |id, _| ids.push(*id));
    ids.into_iter()
        .filter(|&id| {
            crate::model::bin_data::content_index(&doc.bin_data_content, id) == Some(index)
        })
        .count()
}

/// The keys of the items that nothing uses.
///
/// A document that is just open can have such items. A save keeps them. It removes only an item that an edit left
/// behind.
pub(crate) fn unreferenced_bin_data_retention_keys(
    doc: &Document,
) -> BTreeSet<BinDataRetentionKey> {
    let live = live_positions(doc, &BTreeSet::new(), false);
    doc.bin_data_content
        .iter()
        .enumerate()
        .filter(|(index, _)| !live.contains(index))
        .map(|(index, _)| retention_key(doc, index))
        .collect()
}

/// Whether [`prune_unreferenced_bin_data_except`] would remove an item. It changes nothing.
pub(crate) fn has_unreferenced_bin_data_except(
    doc: &Document,
    keep_loaded: &BTreeSet<BinDataRetentionKey>,
    preserve_hwp_raw: bool,
) -> bool {
    let count = doc.bin_data_content.len();
    count > 0 && live_positions(doc, keep_loaded, preserve_hwp_raw).len() < count
}

/// Removes the items that the document does not use, and changes the references to the other items. If all items are
/// in use, the document stays as it is.
pub(crate) fn prune_unreferenced_bin_data(doc: &mut Document) -> BinDataPruneReport {
    prune_unreferenced_bin_data_except(doc, &BTreeSet::new(), false)
}

/// As [`prune_unreferenced_bin_data`], but the items with a key in `keep_loaded` stay.
pub(crate) fn prune_unreferenced_bin_data_except(
    doc: &mut Document,
    keep_loaded: &BTreeSet<BinDataRetentionKey>,
    preserve_hwp_raw: bool,
) -> BinDataPruneReport {
    let before = doc.bin_data_content.len();
    if before == 0 {
        return BinDataPruneReport::default();
    }

    let referenced = live_positions(doc, keep_loaded, preserve_hwp_raw);

    if referenced.len() == before {
        return BinDataPruneReport {
            before,
            after: before,
        };
    }

    // 2. The new position of each item. The order stays.
    let mut new_index = vec![None; before];
    for (next, old) in referenced.iter().enumerate() {
        new_index[*old] = Some(next);
    }

    // 3. Each reference gets the new position of its item.
    change_bin_data_refs(doc, &mut |id, _| {
        if *id == 0 || (*id as usize) > before {
            return;
        }
        if let Some(next) = new_index[*id as usize - 1] {
            *id = (next + 1) as u16;
        }
    });

    // 4. The two lists lose the same items. If not, a picture shows the image of another picture.
    let dropped_storage: BTreeSet<u16> = doc
        .bin_data_content
        .iter()
        .enumerate()
        .filter(|(i, _)| new_index[*i].is_none())
        .map(|(_, c)| c.id)
        .collect();

    // All links have the id 0, so their records are found by position.
    let dropped_links: BTreeSet<usize> = doc
        .bin_data_content
        .iter()
        .enumerate()
        .filter_map(|(index, content)| {
            (new_index[index].is_none()
                && crate::model::bin_data::is_link_slot(
                    content,
                    doc.doc_info.bin_data_list.get(index),
                ))
            .then_some(index)
        })
        .collect();

    let mut i = 0usize;
    doc.bin_data_content.retain(|_| {
        let keep = new_index[i].is_some();
        i += 1;
        keep
    });

    // A record belongs to its item by the storage id. It goes away only if no other item has this id.
    let live_storage: BTreeSet<u16> = doc.bin_data_content.iter().map(|c| c.id).collect();
    let mut index = 0;
    doc.doc_info.bin_data_list.retain(|bd| {
        let keep = !dropped_links.contains(&index)
            && (!dropped_storage.contains(&bd.storage_id) || live_storage.contains(&bd.storage_id));
        index += 1;
        keep
    });

    BinDataPruneReport {
        before,
        after: doc.bin_data_content.len(),
    }
}
