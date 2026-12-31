//! A copy of a document for undo that uses the parts of the snapshot before it again.
//!
//! Almost all content is the same from one snapshot to the next. A comparison of all fields
//! proves this for each part. The document of the editor stays a normal document. It never
//! has a part of a snapshot, thus an edit cannot change a snapshot.

use crate::diagnostics::perf_counters::record_snapshot_paragraph_copied;
use crate::model::bin_data::BinDataContent;
use crate::model::document::{DocInfo, Document, Section};
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::same::Same;
use std::sync::Arc;

pub(super) struct SharedDocument {
    /// The document without the parts that the other fields have.
    pub(super) rest: Arc<Document>,
    /// Without its original bytes.
    pub(super) doc_info: Arc<DocInfo>,
    doc_info_bytes: Option<Arc<Vec<u8>>>,
    pub(super) bin_data: Vec<Arc<BinDataContent>>,
    pub(super) sections: Vec<SharedSection>,
}

pub(super) struct SharedSection {
    /// Without paragraphs and original bytes.
    pub(super) rest: Arc<Section>,
    bytes: Option<Arc<Vec<u8>>>,
    pub(super) paragraphs: Vec<SharedParagraph>,
}

/// How a paragraph of a snapshot compares with one of the document.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Like {
    Same,
    /// Only the line positions are different.
    Moved,
    Other,
}

#[derive(Clone)]
pub(super) struct SharedParagraph {
    /// Without the fields of `Flow`.
    content: Arc<Paragraph>,
    flow: Arc<Flow>,
}

/// The line positions. A new paragraph moves the lines of all paragraphs after it, but their
/// text and their tables stay the same.
struct Flow {
    lines: Vec<LineSeg>,
    source_positions: Option<Vec<i32>>,
    shifted: bool,
}

fn share<T: Same + Clone>(now: &T, before: Option<&Arc<T>>) -> Arc<T> {
    match before {
        Some(before) if (**before).same(now) => Arc::clone(before),
        _ => Arc::new(now.clone()),
    }
}

fn share_bytes(
    now: &Option<Vec<u8>>,
    before: Option<&Option<Arc<Vec<u8>>>>,
) -> Option<Arc<Vec<u8>>> {
    now.as_ref()
        .map(|now| share(now, before.and_then(Option::as_ref)))
}

fn owned_bytes(shared: &Option<Arc<Vec<u8>>>) -> Option<Vec<u8>> {
    shared.as_deref().cloned()
}

impl SharedDocument {
    pub(super) fn of(document: &Document, before: Option<&Self>) -> Self {
        let Document {
            header,
            doc_properties,
            doc_info,
            sections,
            preview,
            bin_data_content,
            extra_streams,
            hwpx_aux_entries,
            is_hwp3_variant,
            is_hwpx_variant,
            provenance,
            memo_parents,
        } = document;
        let same_rest = before.map(|before| &before.rest).filter(|rest| {
            rest.header.same(header)
                && rest.doc_properties.same(doc_properties)
                && rest.preview.same(preview)
                && rest.extra_streams.same(extra_streams)
                && rest.hwpx_aux_entries.same(hwpx_aux_entries)
                && rest.is_hwp3_variant.same(is_hwp3_variant)
                && rest.is_hwpx_variant.same(is_hwpx_variant)
                && rest.provenance.same(provenance)
                && rest.memo_parents.same(memo_parents)
        });
        let rest = same_rest.map_or_else(
            || {
                Arc::new(Document {
                    header: header.clone(),
                    doc_properties: doc_properties.clone(),
                    doc_info: DocInfo::default(),
                    sections: Vec::new(),
                    preview: preview.clone(),
                    bin_data_content: Vec::new(),
                    extra_streams: extra_streams.clone(),
                    hwpx_aux_entries: hwpx_aux_entries.clone(),
                    is_hwp3_variant: *is_hwp3_variant,
                    is_hwpx_variant: *is_hwpx_variant,
                    provenance: provenance.clone(),
                    memo_parents: memo_parents.clone(),
                })
            },
            Arc::clone,
        );
        let doc_info_before = before.map(|before| &before.doc_info);
        let shared_info = doc_info_before
            .filter(|before| before.same_without_bytes(doc_info))
            .map_or_else(
                || {
                    let mut info = doc_info.clone();
                    info.raw_stream = None;
                    Arc::new(info)
                },
                Arc::clone,
            );
        Self {
            rest,
            doc_info: shared_info,
            doc_info_bytes: share_bytes(
                &doc_info.raw_stream,
                before.map(|before| &before.doc_info_bytes),
            ),
            bin_data: bin_data_content
                .iter()
                .enumerate()
                .map(|(index, data)| {
                    share(data, before.and_then(|before| before.bin_data.get(index)))
                })
                .collect(),
            sections: sections
                .iter()
                .enumerate()
                .map(|(index, section)| {
                    SharedSection::of(
                        section,
                        before.and_then(|before| before.sections.get(index)),
                    )
                })
                .collect(),
        }
    }

    pub(super) fn to_document(&self) -> Document {
        let mut document = (*self.rest).clone();
        document.doc_info = (*self.doc_info).clone();
        document.doc_info.raw_stream = owned_bytes(&self.doc_info_bytes);
        document.bin_data_content = self.bin_data.iter().map(|data| (**data).clone()).collect();
        document.sections = self
            .sections
            .iter()
            .map(SharedSection::to_section)
            .collect();
        document
    }

    pub(super) fn section_count(&self) -> usize {
        self.sections.len()
    }

    /// Writes all into `document` that is different, but not the paragraphs.
    pub(super) fn write_without_paragraphs(&self, document: &mut Document) {
        fn write<T: Same + Clone>(new: &T, place: &mut T) {
            if !place.same(new) {
                place.clone_from(new);
            }
        }
        fn write_bytes(new: &Option<Arc<Vec<u8>>>, place: &mut Option<Vec<u8>>) {
            if place.as_ref() != new.as_deref() {
                *place = owned_bytes(new);
            }
        }
        let Document {
            header,
            doc_properties,
            doc_info,
            sections,
            preview,
            bin_data_content,
            extra_streams,
            hwpx_aux_entries,
            is_hwp3_variant,
            is_hwpx_variant,
            provenance,
            memo_parents,
        } = document;
        let rest = &self.rest;
        write(&rest.header, header);
        write(&rest.doc_properties, doc_properties);
        write(&rest.preview, preview);
        write(&rest.extra_streams, extra_streams);
        write(&rest.hwpx_aux_entries, hwpx_aux_entries);
        write(&rest.is_hwp3_variant, is_hwp3_variant);
        write(&rest.is_hwpx_variant, is_hwpx_variant);
        write(&rest.provenance, provenance);
        write(&rest.memo_parents, memo_parents);
        if !doc_info.same_without_bytes(&self.doc_info) {
            let bytes = doc_info.raw_stream.take();
            doc_info.clone_from(&self.doc_info);
            doc_info.raw_stream = bytes;
        }
        write_bytes(&self.doc_info_bytes, &mut doc_info.raw_stream);
        let shared = self.bin_data.iter().map(|data| &**data);
        if bin_data_content.len() != self.bin_data.len()
            || !(bin_data_content.iter().zip(shared.clone())).all(|(now, new)| now.same(new))
        {
            *bin_data_content = shared.cloned().collect();
        }
        debug_assert_eq!(sections.len(), self.sections.len());
        for (section, new) in sections.iter_mut().zip(&self.sections) {
            let Section {
                section_def,
                paragraphs: _,
                trailing_lists,
                raw_stream,
                raw_provenance,
            } = section;
            write(&new.rest.section_def, section_def);
            write(&new.rest.trailing_lists, trailing_lists);
            write(&new.rest.raw_provenance, raw_provenance);
            write_bytes(&new.bytes, raw_stream);
        }
    }
}

impl SharedSection {
    fn of(section: &Section, before: Option<&Self>) -> Self {
        let Section {
            section_def,
            paragraphs,
            trailing_lists,
            raw_stream,
            raw_provenance,
        } = section;
        let same_rest = before.map(|before| &before.rest).filter(|rest| {
            rest.section_def.same(section_def)
                && rest.trailing_lists.same(trailing_lists)
                && rest.raw_provenance.same(raw_provenance)
        });
        Self {
            rest: same_rest.map_or_else(
                || {
                    Arc::new(Section {
                        section_def: section_def.clone(),
                        paragraphs: Vec::new(),
                        trailing_lists: trailing_lists.clone(),
                        raw_stream: None,
                        raw_provenance: raw_provenance.clone(),
                    })
                },
                Arc::clone,
            ),
            bytes: share_bytes(raw_stream, before.map(|before| &before.bytes)),
            paragraphs: share_paragraphs(
                paragraphs,
                before.map_or(&[], |before| before.paragraphs.as_slice()),
            ),
        }
    }

    fn to_section(&self) -> Section {
        let mut section = (*self.rest).clone();
        section.raw_stream = owned_bytes(&self.bytes);
        section.paragraphs = self
            .paragraphs
            .iter()
            .map(SharedParagraph::to_paragraph)
            .collect();
        section
    }
}

/// An edit adds, removes or changes paragraphs at one place. Thus a paragraph is compared with
/// the one at the same distance from the start, and then with the one at the same distance from
/// the end. If both comparisons miss an equal paragraph, the snapshot is only larger.
fn share_paragraphs(now: &[Paragraph], before: &[SharedParagraph]) -> Vec<SharedParagraph> {
    let mut from_end = false;
    now.iter()
        .enumerate()
        .map(|(index, paragraph)| {
            let same_start = Some(index);
            let same_end = (index + before.len()).checked_sub(now.len());
            // After the changed place, all paragraphs have the same distance from the end.
            let mut candidates = [same_start, same_end];
            if from_end {
                candidates.reverse();
            }
            for (attempt, candidate) in candidates.into_iter().flatten().enumerate() {
                let Some(before) = before.get(candidate) else {
                    continue;
                };
                if before.content.same_content(paragraph) {
                    from_end ^= attempt == 1;
                    return SharedParagraph {
                        content: Arc::clone(&before.content),
                        flow: Flow::shared(paragraph, Some(&before.flow)),
                    };
                }
            }
            record_snapshot_paragraph_copied();
            let mut content = paragraph.clone();
            let flow = Flow {
                lines: std::mem::take(&mut content.line_segs),
                source_positions: content.source_line_seg_vertical_pos.take(),
                shifted: std::mem::take(&mut content.stored_flow_shifted),
            };
            SharedParagraph {
                content: Arc::new(content),
                flow: Arc::new(flow),
            }
        })
        .collect()
}

impl Flow {
    fn shared(paragraph: &Paragraph, before: Option<&Arc<Self>>) -> Arc<Self> {
        if let Some(before) = before.filter(|before| before.is_flow_of(paragraph)) {
            return Arc::clone(before);
        }
        Arc::new(Self {
            lines: paragraph.line_segs.clone(),
            source_positions: paragraph.source_line_seg_vertical_pos.clone(),
            shifted: paragraph.stored_flow_shifted,
        })
    }

    fn is_flow_of(&self, paragraph: &Paragraph) -> bool {
        self.lines.same(&paragraph.line_segs)
            && (self.source_positions).same(&paragraph.source_line_seg_vertical_pos)
            && self.shifted == paragraph.stored_flow_shifted
    }
}

impl SharedParagraph {
    pub(super) fn compare(&self, now: &Paragraph) -> Like {
        if !self.content.same_content(now) {
            Like::Other
        } else if self.flow.is_flow_of(now) {
            Like::Same
        } else {
            Like::Moved
        }
    }

    pub(super) fn lines(&self) -> &[LineSeg] {
        &self.flow.lines
    }

    pub(super) fn to_paragraph(&self) -> Paragraph {
        let mut paragraph = (*self.content).clone();
        self.write_flow(&mut paragraph);
        paragraph
    }

    /// Writes the line positions into a paragraph with the same content.
    pub(super) fn write_flow(&self, paragraph: &mut Paragraph) {
        paragraph.line_segs.clone_from(&self.flow.lines);
        paragraph
            .source_line_seg_vertical_pos
            .clone_from(&self.flow.source_positions);
        paragraph.stored_flow_shifted = self.flow.shifted;
    }
}
