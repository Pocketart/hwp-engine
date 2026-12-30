//! Letter formats (`charPr`) that the text uses but the document does not define.
//!
//! Such a document opens, and a person can work in it. An HWPX file with an undefined number is damaged, so the
//! save replaces each of these numbers:
//!
//! - Text gets the letter format of its paragraph style. If the style has no defined format, it gets format 0.
//! - Numbers and bullets of lists, and letters over each other, get the value for "no format of its own". The engine
//!   draws an undefined number there in the same way.
//! - A document without a letter format gets the one that Hancom's program uses for it: 10 pt.
//!
//! The report of the save has the number of places in the text.

use std::borrow::Cow;

use crate::model::control::{CharOverlap, FormObject};
use crate::model::document::{DocInfo, Document};
use crate::model::style::{CharShape, Font};

use super::context::{context_error, SerializeContext};
use crate::serializer::SerializeError;
use crate::storage::Storage;

/// The value for "no letter format of its own" (`charPrIDRef="4294967295"`).
const NONE: u32 = u32::MAX;

impl SerializeContext {
    /// From now on, each undefined number gets a defined one.
    pub(super) fn define_letter_formats<S: Storage>(
        &mut self,
        doc: &Document,
        storage: &S,
    ) -> Result<(), SerializeError>
    where
        S::Error: std::fmt::Display,
    {
        self.char_shapes_are_missing =
            doc.doc_info.char_shapes.is_empty() && !doc.sections.is_empty();
        if self.char_shapes_are_missing {
            // `header_document` writes format 0.
            self.char_shape_ids.register(0);
        }
        let styles = doc.doc_info.styles.iter();
        self.style_char_shapes = storage
            .collect(styles.map(|style| u32::from(style.char_shape_id)))
            .map_err(context_error)?;
        self.defines_letter_formats = true;
        Ok(())
    }

    /// The defined letter format for `id` in a paragraph with the style `style_id`.
    pub(super) fn defined_char_shape(&self, id: u32, style_id: u8) -> u32 {
        if !self.defines_letter_formats || self.char_shape_ids.is_registered(&id) {
            return id;
        }
        self.style_char_shapes
            .get(style_id as usize)
            .copied()
            .filter(|shape| self.char_shape_ids.is_registered(shape))
            .unwrap_or(0)
    }

    /// As `defined_char_shape`, for text. It counts each place that gets another format.
    pub(super) fn text_char_shape(&mut self, id: u32, style_id: u8) -> u32 {
        let defined = self.defined_char_shape(id, style_id);
        if defined != id || self.char_shapes_are_missing {
            self.undefined_char_shapes += 1;
        }
        defined
    }

    /// Letters over each other without undefined numbers.
    pub(super) fn defined_overlap<'a>(&self, overlap: &'a CharOverlap) -> Cow<'a, CharOverlap> {
        let undefined = |id: &u32| {
            self.defines_letter_formats && *id != NONE && !self.char_shape_ids.is_registered(id)
        };
        if !overlap.char_shape_ids.iter().any(undefined) {
            return Cow::Borrowed(overlap);
        }
        let mut overlap = overlap.clone();
        for id in overlap.char_shape_ids.iter_mut().filter(|id| undefined(id)) {
            *id = NONE;
        }
        Cow::Owned(overlap)
    }

    /// A form object without an undefined number.
    pub(super) fn defined_form<'a>(&self, form: &'a FormObject) -> Cow<'a, FormObject> {
        let undefined = form
            .properties
            .get("CharShapeID")
            .and_then(|id| id.parse().ok())
            .is_some_and(|id| {
                self.defines_letter_formats && !self.char_shape_ids.is_registered(&id)
            });
        if !undefined {
            return Cow::Borrowed(form);
        }
        let mut form = form.clone();
        form.properties.insert("CharShapeID".into(), "0".into());
        Cow::Owned(form)
    }
}

/// The document whose `DocInfo` goes into `header.xml`. It is a copy without sections if a number is not defined.
pub(super) fn header_document(doc: &Document) -> Cow<'_, Document> {
    let info = &doc.doc_info;
    let count = info.char_shapes.len() as u32;
    let used_without_table = count == 0 && !doc.sections.is_empty();
    let undefined = |id: u32| id != NONE && id >= count;
    let in_table = count > 0
        && (info
            .styles
            .iter()
            .any(|s| u32::from(s.char_shape_id) >= count)
            || info.bullets.iter().any(|b| undefined(b.char_shape_id))
            || info.numberings.iter().any(|n| {
                n.heads.iter().any(|h| undefined(h.char_shape_id))
                    || n.raw_para_heads
                        .as_deref()
                        .is_some_and(|raw| defined_in_xml(raw, count).is_some())
            }));
    if !used_without_table && !in_table {
        return Cow::Borrowed(doc);
    }
    let mut info = info.clone();
    if used_without_table {
        add_default(&mut info);
    }
    let count = info.char_shapes.len() as u32;
    let undefined = |id: u32| id != NONE && id >= count;
    for style in &mut info.styles {
        if u32::from(style.char_shape_id) >= count {
            style.char_shape_id = 0;
        }
    }
    for bullet in &mut info.bullets {
        if undefined(bullet.char_shape_id) {
            bullet.char_shape_id = NONE;
        }
    }
    for numbering in &mut info.numberings {
        for head in &mut numbering.heads {
            if undefined(head.char_shape_id) {
                head.char_shape_id = NONE;
            }
        }
        if let Some(raw) = &numbering.raw_para_heads {
            if let Some(defined) = defined_in_xml(raw, count) {
                numbering.raw_para_heads = Some(defined);
            }
        }
    }
    Cow::Owned(Document {
        doc_info: info,
        doc_properties: doc.doc_properties.clone(),
        hwpx_aux_entries: doc.hwpx_aux_entries.clone(),
        sections: vec![Default::default(); doc.sections.len()],
        ..Default::default()
    })
}

/// The letter format that Hancom's program uses if a file has none. The layout uses the same one
/// (`style_resolver::missing_fonts`).
fn add_default(info: &mut DocInfo) {
    info.char_shapes.push(CharShape {
        base_size: 1000,
        ..Default::default()
    });
    if info.font_faces.len() < 7 {
        info.font_faces.resize_with(7, Vec::new);
    }
    for fonts in info.font_faces.iter_mut().filter(|fonts| fonts.is_empty()) {
        fonts.push(Font {
            name: "굴림".into(),
            alt_type: 1,
            default_name: Some("Gulim".into()),
            ..Default::default()
        });
    }
}

/// `raw` with "no format" for each undefined `charPrIDRef`. `None`: all numbers are defined.
fn defined_in_xml(raw: &str, count: u32) -> Option<String> {
    const NAME: &str = "charPrIDRef=\"";
    let mut out = String::new();
    let mut rest = raw;
    let mut changed = false;
    while let Some(at) = rest.find(NAME) {
        let (before, value) = rest.split_at(at + NAME.len());
        let end = value.find('"')?;
        out.push_str(before);
        match value[..end].parse::<u32>() {
            Ok(id) if id != NONE && id >= count => {
                out.push_str("4294967295");
                changed = true;
            }
            _ => out.push_str(&value[..end]),
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    changed.then_some(out)
}
