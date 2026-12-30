//! Removes the marks of earlier changes from a section that is again as in its file.

use super::{DocumentCore, TableTextReflowKey};
use crate::model::control::Control;
use crate::model::document::{Document, Section};
use crate::model::paragraph::Paragraph;
use crate::model::raw_provenance::{
    bytes_digest, doc_info_model_digest, record_digest, section_model_digest,
};
use crate::model::shape::{Caption, ShapeObject};

struct LoadedSection {
    model: [u8; 32],
    persistence: [u8; 32],
    characters: usize,
    text_fingerprint: [u8; 32],
    // Only to exclude most edits. An equal number does not prove that the text is that of the file.
    cell_text_delta: Option<i128>,
    text_delta: [u8; 32],
    /// An undo changed the text. The two differences above do not have this change.
    text_restored: bool,
    source_stream: Option<(Vec<u8>, [u8; 32])>,
    restore_pending: bool,
}

pub(crate) struct LoadedFrames {
    doc_info: [u8; 32],
    sections: Vec<LoadedSection>,
}

#[derive(Default)]
struct PersistenceInputs<'a> {
    paragraphs: Vec<(bool, bool, Option<&'a [i32]>)>,
    characters: usize,
    text_fingerprint: [u8; 32],
}

fn mix_text_fingerprint(target: &mut [u8; 32], value: &[u8; 32]) {
    for (target, value) in target.iter_mut().zip(value) {
        *target ^= value;
    }
}

impl<'a> PersistenceInputs<'a> {
    fn visit_with_storage<S: crate::storage::Storage>(
        &mut self,
        paragraphs: &'a [Paragraph],
        storage: &S,
    ) -> Result<(), S::Error> {
        for paragraph in paragraphs {
            storage.push(
                &mut self.paragraphs,
                (
                    paragraph.stored_text_partition_dirty,
                    paragraph.cell_format_vpos_dirty,
                    paragraph.source_line_seg_vertical_pos.as_deref(),
                ),
            )?;
            self.characters += paragraph.text.chars().count();
            mix_text_fingerprint(
                &mut self.text_fingerprint,
                &bytes_digest(paragraph.text.as_bytes()),
            );
            for control in &paragraph.controls {
                match control {
                    Control::Table(table) => {
                        for cell in &table.cells {
                            self.visit_with_storage(&cell.paragraphs, storage)?;
                        }
                        self.caption_with_storage(table.caption.as_ref(), storage)?;
                    }
                    Control::Picture(picture) => {
                        self.caption_with_storage(picture.caption.as_ref(), storage)?
                    }
                    Control::Shape(shape) => self.shape_with_storage(shape, storage)?,
                    Control::Header(header) => {
                        self.visit_with_storage(&header.paragraphs, storage)?
                    }
                    Control::Footer(footer) => {
                        self.visit_with_storage(&footer.paragraphs, storage)?
                    }
                    Control::Footnote(note) => {
                        self.visit_with_storage(&note.paragraphs, storage)?
                    }
                    Control::Endnote(note) => self.visit_with_storage(&note.paragraphs, storage)?,
                    Control::HiddenComment(comment) => {
                        self.visit_with_storage(&comment.paragraphs, storage)?
                    }
                    Control::Field(field) => {
                        self.visit_with_storage(&field.memo_paragraphs, storage)?
                    }
                    Control::SectionDef(definition) => {
                        for master in &definition.master_pages {
                            self.visit_with_storage(&master.paragraphs, storage)?;
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn caption_with_storage<S: crate::storage::Storage>(
        &mut self,
        caption: Option<&'a Caption>,
        storage: &S,
    ) -> Result<(), S::Error> {
        if let Some(caption) = caption {
            self.visit_with_storage(&caption.paragraphs, storage)?;
        }
        Ok(())
    }

    fn shape_with_storage<S: crate::storage::Storage>(
        &mut self,
        shape: &'a ShapeObject,
        storage: &S,
    ) -> Result<(), S::Error> {
        if let Some(drawing) = shape.drawing() {
            if let Some(textbox) = &drawing.text_box {
                self.visit_with_storage(&textbox.paragraphs, storage)?;
            }
            self.caption_with_storage(drawing.caption.as_ref(), storage)?;
        }
        match shape {
            ShapeObject::Picture(picture) => {
                self.caption_with_storage(picture.caption.as_ref(), storage)?
            }
            ShapeObject::Group(group) => {
                for child in &group.children {
                    self.shape_with_storage(child, storage)?;
                }
                self.caption_with_storage(group.caption.as_ref(), storage)?;
            }
            ShapeObject::Chart(chart) => {
                self.caption_with_storage(chart.caption.as_ref(), storage)?
            }
            ShapeObject::Ole(ole) => self.caption_with_storage(ole.caption.as_ref(), storage)?,
            _ => {}
        }
        Ok(())
    }

    fn section(section: &'a Section) -> Self {
        match Self::section_with_storage(section, &crate::storage::Unbounded) {
            Ok(value) => value,
            Err(never) => match never {},
        }
    }
    fn section_with_storage<S: crate::storage::Storage>(
        section: &'a Section,
        storage: &S,
    ) -> Result<Self, S::Error> {
        let mut inputs = Self::default();
        inputs.visit_with_storage(&section.paragraphs, storage)?;
        for master in &section.section_def.master_pages {
            inputs.visit_with_storage(&master.paragraphs, storage)?;
        }
        Ok(inputs)
    }
}

impl LoadedSection {
    /// Compares the text of the section with the text of the file.
    fn read_text(&mut self, current: &Section) {
        let inputs = PersistenceInputs::section(current);
        self.cell_text_delta = Some(inputs.characters as i128 - self.characters as i128);
        self.text_delta = inputs.text_fingerprint;
        mix_text_fingerprint(&mut self.text_delta, &self.text_fingerprint);
        self.text_restored = false;
    }

    fn has_text_of_file(&self) -> bool {
        self.cell_text_delta == Some(0) && self.text_delta == [0; 32]
    }
}

impl LoadedFrames {
    fn capture(document: &Document) -> Self {
        match Self::capture_with_storage(document, false, &crate::storage::Unbounded) {
            Ok(value) => value,
            Err(never) => match never {},
        }
    }
    /// `just_sealed`: `seal_body_raw_provenance` ran and nothing changed the sections after it, so
    /// its hash of each section is the hash of the current model.
    fn capture_with_storage<S: crate::storage::Storage>(
        document: &Document,
        just_sealed: bool,
        storage: &S,
    ) -> Result<Self, S::Error> {
        Ok(Self {
            doc_info: doc_info_model_digest(&document.doc_info, &document.doc_properties),
            sections: storage.try_collect(document.sections.iter().map(|section| {
                let inputs = PersistenceInputs::section_with_storage(section, storage)?;
                Ok(LoadedSection {
                    model: section
                        .raw_provenance
                        .as_ref()
                        .filter(|_| just_sealed)
                        .map_or_else(|| section_model_digest(section), |seal| seal.model_digest),
                    persistence: record_digest(&inputs.paragraphs),
                    characters: inputs.characters,
                    text_fingerprint: inputs.text_fingerprint,
                    cell_text_delta: Some(0),
                    text_delta: [0; 32],
                    text_restored: false,
                    source_stream: None,
                    restore_pending: false,
                })
            }))?,
        })
    }

    /// `document` already has the edit. True if the section can have the text of the file again.
    fn note_cell_edit(
        &mut self,
        document: &Document,
        section: usize,
        old_chars: usize,
        new_chars: usize,
        old_text: &[u8; 32],
        new_text: &[u8; 32],
    ) -> bool {
        let Some(source) = self.sections.get_mut(section) else {
            return false;
        };
        if source.text_restored {
            source.restore_pending = false;
            if new_chars > old_chars {
                return false;
            }
            source.read_text(&document.sections[section]);
            return source.has_text_of_file();
        }
        source.cell_text_delta = source
            .cell_text_delta
            .and_then(|delta| delta.checked_add(new_chars as i128 - old_chars as i128));
        source.restore_pending = false;
        mix_text_fingerprint(&mut source.text_delta, old_text);
        mix_text_fingerprint(&mut source.text_delta, new_text);
        // An input method can replace a letter with one of the same length. This also changes the
        // sum. The sum does not tell the order of the paragraphs, so `matches` compares the model.
        new_chars <= old_chars && source.has_text_of_file()
    }

    fn matches(&self, document: &Document, section: usize) -> bool {
        let Some(source) = self.sections.get(section) else {
            return false;
        };
        let Some(current) = document.sections.get(section) else {
            return false;
        };
        source.model == section_model_digest(current)
            && self.doc_info == doc_info_model_digest(&document.doc_info, &document.doc_properties)
            && source.persistence == record_digest(&PersistenceInputs::section(current).paragraphs)
    }
}

impl DocumentCore {
    /// Call this only after a document was opened or replaced and has its first pages.
    pub(crate) fn capture_loaded_source_frames(&mut self) {
        match self.capture_source_frames(false, &crate::storage::Unbounded) {
            Ok(()) => (),
            Err(never) => match never {},
        }
    }

    /// Seals the sections of an opened document, then captures them. Each section is hashed one
    /// time.
    pub(crate) fn seal_and_capture_loaded_source_frames<S: crate::storage::Storage>(
        &mut self,
        storage: &S,
    ) -> Result<(), S::Error> {
        self.document.seal_body_raw_provenance();
        self.capture_source_frames(true, storage)
    }

    fn capture_source_frames<S: crate::storage::Storage>(
        &mut self,
        just_sealed: bool,
        storage: &S,
    ) -> Result<(), S::Error> {
        self.render_normalization.loaded_frames = Some(LoadedFrames::capture_with_storage(
            &self.document,
            just_sealed,
            storage,
        )?);
        // The images that nothing uses are recorded at the same time.
        self.loaded_unreferenced_bin_data =
            crate::document_core::commands::bin_data_prune::unreferenced_bin_data_retention_keys(
                &self.document,
            )
            .into();
        Ok(())
    }

    /// Call this after an undo or a full layout. The next edit in a cell that can restore the
    /// text of the file reads the text again.
    pub(crate) fn forget_loaded_frame_text_balance(&mut self) {
        let frames = &mut self.render_normalization.loaded_frames;
        for source in frames.iter_mut().flat_map(|frames| &mut frames.sections) {
            source.text_restored = true;
            source.restore_pending = false;
        }
    }

    pub(crate) fn restore_loaded_frames_after_cell_text_edit(
        &mut self,
        section: usize,
        old_chars: usize,
        new_chars: usize,
        old_text: [u8; 32],
        new_text: [u8; 32],
    ) -> bool {
        let Some(frames) = &mut self.render_normalization.loaded_frames else {
            return false;
        };
        let candidate = frames.note_cell_edit(
            &self.document,
            section,
            old_chars,
            new_chars,
            &old_text,
            &new_text,
        );
        let saved_stream = frames
            .sections
            .get(section)
            .is_some_and(|source| source.source_stream.is_some());
        if !candidate
            || !(saved_stream
                || self.document.sections[section].raw_stream.is_some()
                || self
                    .render_normalization
                    .text_reflowed_tables
                    .has_cell_text())
        {
            return false;
        }
        if !frames.matches(&self.document, section) {
            return false;
        }
        frames.sections[section].restore_pending = true;
        // The complete section is as in the file, with its styles. Other sections keep their marks.
        let mut changed = false;
        for paragraph in &self.document.sections[section].paragraphs {
            for control in &paragraph.controls {
                if let Control::Table(table) = control {
                    changed |= self
                        .render_normalization
                        .text_reflowed_tables
                        .restore_cell_text(&TableTextReflowKey::from_table(table));
                }
            }
        }
        // The bytes of the file can be back although no line moved. The caller then does not make
        // the complete table again.
        changed
    }

    /// For an edit of an object. If the section is as in the file again, it gets the state of an
    /// opened section. If not, other tables would lose their saved heights after an undo.
    pub(crate) fn finish_loaded_source_cache_after_object_edit(&mut self, section: usize) {
        let restored = self
            .render_normalization
            .loaded_frames
            .as_ref()
            .is_some_and(|frames| frames.matches(&self.document, section));
        if let Some(source) = self
            .render_normalization
            .loaded_frames
            .as_mut()
            .and_then(|frames| frames.sections.get_mut(section))
        {
            source.restore_pending = restored;
        }
        self.finish_loaded_source_cache_after_cell_edit(section, true);
    }

    /// The first edit moves the bytes of the file to `source_stream` without a copy. They go back
    /// only if this edit makes the section as in the file, and if their seal is correct.
    pub(crate) fn finish_loaded_source_cache_after_cell_edit(
        &mut self,
        section: usize,
        render_reset: bool,
    ) -> bool {
        let current = &mut self.document.sections[section];
        let had_source_cache = current.raw_stream.is_some();
        if let Some(source) = self
            .render_normalization
            .loaded_frames
            .as_mut()
            .and_then(|frames| frames.sections.get_mut(section))
        {
            if source.restore_pending {
                source.restore_pending = false;
                let valid_current = current.raw_stream.as_ref().is_some_and(|raw| {
                    current.raw_provenance.as_ref().is_some_and(|seal| {
                        seal.model_digest == source.model && bytes_digest(raw) == seal.raw_digest
                    })
                });
                if valid_current {
                    source.source_stream = None;
                } else {
                    current.raw_stream = None;
                    let valid_saved = source.source_stream.as_ref().is_some_and(|(_, digest)| {
                        current.raw_provenance.as_ref().is_some_and(|seal| {
                            seal.model_digest == source.model && seal.raw_digest == *digest
                        })
                    });
                    if valid_saved {
                        current.raw_stream = source.source_stream.take().map(|(bytes, _)| bytes);
                    }
                }
            } else if let Some(raw) = current.raw_stream.take() {
                if source.source_stream.is_none() {
                    if let Some(seal) = &current.raw_provenance {
                        if seal.model_digest == source.model
                            && bytes_digest(&raw) == seal.raw_digest
                        {
                            source.source_stream = Some((raw, seal.raw_digest));
                        }
                    }
                }
            }
        } else {
            current.raw_stream = None;
        }
        let source_cache_restored = !had_source_cache && current.raw_stream.is_some();
        if render_reset {
            self.layout_engine.clear_layout_caches();
            self.recompose_section(section);
        }
        source_cache_restored
    }
}
